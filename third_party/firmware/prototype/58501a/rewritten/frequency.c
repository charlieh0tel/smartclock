/* The 58501A prototype's steering of the frequency at start-up and after
 * a long holdover, 0x4224e to 0x42916: coarse, from two readings a few
 * seconds apart, then fine, from two 100 seconds apart, which also brings
 * the counter's 1PPS to the engine's. */
#include "firmware.h"

/* The loop's proportional gain at a time constant of 1. */
#define EFC_STEPS 1.6e12f
#define NANOSECONDS 1e9f
#define COARSE_DONE 1e-7f
/* The mean change a second over the 100 that ends fine. */
#define FINE_DONE 2e-9f
#define FINE_SECONDS 100
#define FINE_SECOND_SHARE 0.01f
/* An interval further out than this is synced away. */
#define SYNC_INTERVAL 0.001f
/* fine_sync_adjust's answer for 300 ns or more. */
#define SLEW_CHECKED 4
#define ERRORS_ALLOWED 10

extern void sync_request(counter_sync_kind kind, int32_t count);
extern uint8_t fine_sync_adjust(float interval);

/* 0x4224e: whether the interval asked for a sync. */
uint8_t sync_perform(float interval) {
  if (SYNC_INTERVAL >= interval && -SYNC_INTERVAL <= interval) {
    return 0;
  }
  sync_request(COUNTER_SYNC_FULL, 1);
  return 1;
}

/* Arms the counter for the next second, calibrating the interpolator or
 * syncing first, as how says. */
static void rearm(uint8_t how) {
  counter_enabled = 1;
  interval.errors = 0;
  if (how == READING_CALIBRATED) {
    counter_calibrate(&interval, &counter_configuration);
  } else if (how == READING_SYNC) {
    sync_request(COUNTER_SYNC_FULL, 1);
  }
  counter_arm(&interval, &counter_configuration);
}

/* 0x4231a */
void interval_rearm(uint8_t how) { rearm(how); }

/* 0x42294: the reading made, to reading unless it is NULL, and whether it
 * is valid; then as interval_rearm. */
uint8_t interval_next_reading(uint8_t how, float* reading) {
  counter_read(&interval, &counter_configuration);
  uint8_t valid = interval.valid;
  if (reading != 0) {
    *reading = (float)interval.value;
  }
  rearm(how);
  return valid;
}

/* A reading failed: whether it was one too many in a row. */
static int reading_failed(const char* text) {
  task_dmessage(text);
  return (uint16_t)++loop.fine_errors >= ERRORS_ALLOWED;
}

/* Steers out a frequency error, a change of the interval a second. */
static void efc_correct(void) {
  char text[80];
  loop.efc = efc_clamp(loop.efc - loop.fine_interval * EFC_STEPS);
  debug_sprintf(text, "d = %f, efc =  %d\r\n",
                (double)(loop.fine_interval * NANOSECONDS), (int32_t)loop.efc);
  task_dmessage(text);
}

static uint8_t unless_lost(uint8_t result) {
  return gps.tracking == 0 || loop.holdover_requested != 0 ? STAGE_FAILED
                                                           : result;
}

/* 0x42372: syncs, then takes two readings a second apart and steers their
 * difference out, until it is under 100 ns. */
uint8_t coarse(void) {
  uint8_t result = STAGE_RUNNING;
  switch (loop.coarse_step) {
    default:
      loop.coarse_step = 0;
      /* fall through */
    case 0:
      interval_next_reading(READING_SYNC, 0);
      loop.coarse_step = 1;
      break;
    case 1:
      interval_next_reading(READING_PLAIN, 0);
      loop.coarse_step = 2;
      break;
    case 2:
      interval_next_reading(READING_CALIBRATED, 0);
      loop.coarse_step = 3;
      loop.fine_errors = 0;
      break;
    case 3:
      if (interval_next_reading(READING_CALIBRATED, &loop.fine_interval) != 0) {
        loop.coarse_step = 4;
      } else if (reading_failed("coarse - Error with measurement 1\r\n")) {
        result = STAGE_FAILED;
      }
      break;
    case 4:
      counter_read(&interval, &counter_configuration);
      if (interval.valid == 0) {
        if (reading_failed("coarse - Error with measurement 2\r\n")) {
          result = STAGE_FAILED;
        } else {
          loop.coarse_step = 3;
        }
        interval_rearm(READING_CALIBRATED);
        break;
      }
      loop.fine_interval -= (float)interval.value;
      if (COARSE_DONE > loop.fine_interval &&
          loop.fine_interval > -COARSE_DONE) {
        result = STAGE_DONE;
        interval_rearm(READING_CALIBRATED);
      } else {
        efc_correct();
        interval_rearm(READING_SYNC);
        loop.coarse_step = 1;
      }
      break;
  }
  return unless_lost(result);
}

/* Has the FPGA step its 1PPS toward the engine's, 100 ns a step: done if
 * the interval is under one; one or two steps end fine after as many
 * seconds; a step made from 300 ns or more is followed by a reading. */
static uint8_t slew_start(void) {
  loop.fine_seconds = fine_sync_adjust((float)interval.value);
  if (loop.fine_seconds == 0) {
    return STAGE_DONE;
  }
  if (loop.fine_seconds < SLEW_CHECKED) {
    loop.fine_step = 9;
  } else {
    loop.fine_errors = 0;
    loop.fine_step = 7;
  }
  return STAGE_RUNNING;
}

/* 0x42544: syncs where the interval is over 1 ms, then takes two readings
 * 100 seconds apart and steers their difference out, until it is under 2
 * ns a second; then slews. */
uint8_t fine(void) {
  char text[80];
  uint8_t result = STAGE_RUNNING;
  switch (loop.fine_step) {
    default:
      loop.fine_step = 0;
      /* fall through */
    case 0:
      interval_next_reading(READING_CALIBRATED, 0);
      loop.fine_errors = 0;
      loop.fine_step = 1;
      break;
    case 1:
      counter_read(&interval, &counter_configuration);
      if (interval.valid != 0) {
        loop.fine_errors = 0;
        if (sync_perform((float)interval.value) != 0) {
          loop.fine_step = 2;
          task_dmessage("Peforming sync in match freq fine\r\n");
        } else {
          loop.fine_step = 4;
        }
      } else if (reading_failed("fine-sync - Error with measurement\r\n")) {
        result = STAGE_FAILED;
      }
      interval_rearm(READING_CALIBRATED);
      break;
    case 2:
      interval_next_reading(READING_PLAIN, 0);
      loop.fine_step = 3;
      break;
    case 3:
      interval_next_reading(READING_CALIBRATED, 0);
      loop.fine_step = 4;
      loop.fine_errors = 0;
      break;
    case 4:
      if (interval_next_reading(READING_CALIBRATED, &loop.fine_interval) != 0) {
        loop.fine_seconds = 0;
        loop.fine_step = 5;
      } else if (reading_failed("fine - Error with measurement 1\r\n")) {
        result = STAGE_FAILED;
      }
      break;
    case 5:
      if (loop.fine_seconds % 10 == 0) {
        debug_sprintf(text, "i = %d\r\n", loop.fine_seconds);
        task_dmessage(text);
      }
      if (++loop.fine_seconds < FINE_SECONDS) {
        interval_next_reading(READING_PLAIN, 0);
      } else {
        interval_next_reading(READING_CALIBRATED, 0);
        loop.fine_step = 6;
      }
      break;
    case 6:
      counter_read(&interval, &counter_configuration);
      if (interval.valid == 0) {
        if (reading_failed("fine - Error with measurement 2\r\n")) {
          result = STAGE_FAILED;
        } else {
          loop.fine_step = 4;
        }
        interval_rearm(READING_CALIBRATED);
        break;
      }
      loop.fine_interval -= (float)interval.value;
      loop.fine_interval *= FINE_SECOND_SHARE;
      if (FINE_DONE > loop.fine_interval && loop.fine_interval > -FINE_DONE) {
        result = slew_start();
      } else {
        efc_correct();
        loop.fine_step = sync_perform((float)interval.value) != 0 ? 2 : 3;
      }
      interval_rearm(READING_PLAIN);
      break;
    case 7:
      interval_next_reading(READING_CALIBRATED, 0);
      loop.fine_errors = 0;
      loop.fine_step = 8;
      break;
    case 8:
      counter_read(&interval, &counter_configuration);
      if (interval.valid != 0) {
        result = slew_start();
      } else if (reading_failed("fine-slew - Error with measurement\r\n")) {
        result = STAGE_FAILED;
      }
      interval_rearm(READING_CALIBRATED);
      break;
    case 9:
      interval_next_reading(READING_PLAIN, 0);
      if (--loop.fine_seconds == 0) {
        result = STAGE_DONE;
      }
      break;
  }
  return unless_lost(result);
}
