/* The 58501A prototype's loop, 0x417d4 to 0x42ea8: its stages, each
 * called every pass of pllp_task, a second apart, with 0 on the stage's
 * first call.  It is unlike every production image's: a proportional and
 * integral loop on the mean of ten interval readings, its gains set by
 * one time constant that grows at start-up, with the oscillator's drift
 * learned from the EFC's history. */
#include "firmware.h"

/* The loop's gains for a time constant T: the EFC steps to a second of
 * interval, LOOP_GAIN / T, and to a second of interval each ten seconds,
 * LOOP_GAIN / T / T / 4 * 10; the readings' filter takes FILTER_GAIN / T
 * of each mean. */
#define LOOP_GAIN 1.6e12f
#define FILTER_GAIN 29.75f
/* Those of loop_normal, where T is LONGEST_TIME_CONSTANT. */
#define NORMAL_PROPORTIONAL 752941200.0f
#define NORMAL_INTEGRAL 885813.1f
#define NORMAL_FILTER 0.014f
#define NORMAL_FILTER_KEPT 0.986f
#define LONGEST_TIME_CONSTANT 2125.0f
#define TIME_CONSTANT_GROWN 2120.0f
#define TIME_CONSTANT_STEP 5.0f
#define RECOVERY_TIME_CONSTANT 150.0f
/* Means at the first time constant before it grows: 450 s. */
#define SETTLING_AVERAGES 45
#define READINGS_AVERAGED 10
#define NANOSECONDS 1e9f
/* A reading further than this from the filtered interval is left out. */
#define OUTLIER 1e-6f
/* loop_holdover's interval that ends it, and its share a second in it. */
#define HOLDOVER_INTERVAL 2e-7f
#define HOLDOVER_DRIFT 1e-9f
/* The drift's history: a mean of 270 updates, of ten seconds, a place. */
#define DRIFT_UPDATES 270
#define DRIFT_UPDATES_F 270.0f
#define DRIFT_MASK 63
#define DRIFT_HALF 32
#define DRIFT_SETTLE 10
/* NORMAL_INTEGRAL / 10: the drift as an interval. */
#define DRIFT_GAIN 88581.31f

static int stage_lost(void) {
  return gps.tracking == 0 || loop.holdover_requested != 0;
}

/* 0x42916: called with each update of the EFC.  After ten updates it
 * takes their means over 270 updates, 45 minutes, into a ring; the drift
 * is the newer half's sum less the older half's, a mean's step an update,
 * as the interval whose integral would make it. */
void loop_drift_update(void) {
  char text[80];
  switch (loop.drift_step) {
    case 0:
      loop.drift_step = 1;
      loop.drift_settle = 0;
      return;
    case 1:
      if ((uint16_t)loop.drift_settle++ == DRIFT_SETTLE) {
        loop.drift_step = 2;
      }
      return;
    case 2:
      break;
    default:
      return;
  }
  loop.drift_sum += loop.efc / DRIFT_UPDATES_F;
  if (++loop.drift_count < DRIFT_UPDATES) {
    return;
  }
  loop.drift_ring[loop.drift_head & DRIFT_MASK] = loop.drift_sum;
  loop.drift_head = (loop.drift_head + 1) & DRIFT_MASK;
  int32_t half;
  if (loop.drift_head == loop.drift_tail) {
    loop.drift_tail = (loop.drift_tail + 1) & DRIFT_MASK;
    half = DRIFT_HALF;
  } else {
    half = ((int32_t)loop.drift_head - loop.drift_tail) / 2;
  }
  float slope;
  if (half == 0) {
    /* the image prints what D4 held, slope being unset */
    loop.drift = 0.0f;
    slope = 0.0f;
  } else {
    float difference = 0.0f;
    uint32_t at = (loop.drift_head - 1) & DRIFT_MASK;
    for (; at != ((loop.drift_head - half - 1) & DRIFT_MASK);
         at = (at - 1) & DRIFT_MASK) {
      difference += loop.drift_ring[at];
    }
    for (; at != ((loop.drift_head - 2 * half - 1) & DRIFT_MASK);
         at = (at - 1) & DRIFT_MASK) {
      difference -= loop.drift_ring[at];
    }
    slope = difference / DRIFT_UPDATES_F / (float)READINGS_AVERAGED /
            (float)half / (float)half;
    loop.drift = -(slope / DRIFT_GAIN);
  }
  debug_sprintf(text,
                "%d, %d, %d, drift = %.1e, acc = %.1f, delta_d = %.1e\r\n",
                loop.drift_tail, loop.drift_head, half, (double)slope,
                (double)loop.drift_sum, (double)loop.drift);
  task_dmessage(text);
  loop.drift_count = 0;
  loop.drift_sum = 0.0f;
}

static void readings_restart(void) {
  loop.interval_sum = 0.0f;
  loop.valid_readings = 0;
  loop.readings = 0;
}

/* One of a mean's ten readings, for loop_startup and loop_normal. */
static void reading_add(const char* failed) {
  char text[80];
  float reading;
  if (interval_next_reading(READING_CALIBRATED, &reading) == 0) {
    task_dmessage(failed);
  } else if (float_absolute_on_stack(reading - loop.interval_filtered) >=
                 OUTLIER &&
             interval_keep_outliers == 0) {
    debug_sprintf(text, "TI result: %.1fns\r\n",
                  (double)(reading * NANOSECONDS));
    task_dmessage(text);
  } else {
    loop.interval_sum += reading;
    loop.valid_readings++;
  }
  loop.readings++;
}

/* The ten readings' mean into interval_sum; whether there was one. */
static int readings_mean(void) {
  if (loop.valid_readings == 0) {
    loop.interval_sum = 0.0f;
    return 0;
  }
  loop.interval_sum /= (float)(uint32_t)loop.valid_readings;
  return 1;
}

static void update_print(double time_constant) {
  char text[80];
  if (loop_print == 0) {
    return;
  }
  debug_sprintf(text, "efc =  %d, ti = %.1f, loop = %.1f\r\n",
                (int32_t)loop.efc, (double)(loop.interval_sum * NANOSECONDS),
                time_constant);
  task_dmessage(text);
}

/* 0x41ed0: LOOP_NORMAL. */
uint8_t loop_normal(uint8_t again) {
  uint8_t result = STAGE_RUNNING;
  if (again == 0 || loop.normal_step > 1) {
    readings_restart();
    interval_next_reading(READING_CALIBRATED, 0);
    loop.normal_step = 1;
  } else {
    reading_add("pll_normal - Error with measurement\r\n");
    if (loop.readings >= READINGS_AVERAGED) {
      result = readings_mean() ? STAGE_RUNNING : STAGE_FAILED;
      float error = loop.interval_sum - loop_phase_offset;
      loop.interval_filtered =
          loop.interval_filtered * NORMAL_FILTER_KEPT + error * NORMAL_FILTER;
      loop.efc_integral +=
          (loop.interval_filtered - loop.drift) * NORMAL_INTEGRAL;
      loop.efc = efc_clamp(loop.interval_filtered * NORMAL_PROPORTIONAL +
                           loop.efc_start + loop.efc_integral);
      loop_drift_update();
      update_print(2125.0);
      readings_restart();
    }
  }
  if (stage_lost()) {
    result = STAGE_FAILED;
  }
  return result;
}

/* 0x41bfa: LOOP_STARTUP: loop_normal with the gains of time_constant,
 * which after 45 updates grows by 5 an update to 2125, when it is done. */
uint8_t loop_startup(uint8_t again) {
  uint8_t result = STAGE_RUNNING;
  if (again == 0 || loop.startup_step > 1) {
    loop.interval_filtered = 0.0f;
    loop.efc_integral = 0.0f;
    loop.efc_start = loop.efc;
    readings_restart();
    loop.startup_averages = 0;
    interval_next_reading(READING_CALIBRATED, 0);
    loop.startup_step = 1;
  } else {
    reading_add("startup_pll - Error with measurement\r\n");
    if (loop.readings >= READINGS_AVERAGED) {
      if (!readings_mean()) {
        result = STAGE_FAILED;
      }
      if (loop.startup_averages < SETTLING_AVERAGES) {
        loop.startup_averages++;
      } else if (TIME_CONSTANT_GROWN > loop.time_constant) {
        loop.time_constant += TIME_CONSTANT_STEP;
      } else if (result != STAGE_FAILED) {
        result = STAGE_DONE;
      }
      float proportional = LOOP_GAIN / loop.time_constant;
      float integral =
          LOOP_GAIN / loop.time_constant / loop.time_constant / 4.0f;
      float filter = FILTER_GAIN / loop.time_constant;
      float error = loop.interval_sum - loop_phase_offset;
      loop.interval_filtered =
          (1.0f - filter) * loop.interval_filtered + filter * error;
      loop.efc_integral += (loop.interval_filtered - loop.drift) * integral *
                           (float)READINGS_AVERAGED;
      loop.efc = efc_clamp(proportional * loop.interval_filtered +
                           loop.efc_start + loop.efc_integral);
      loop_drift_update();
      update_print((double)loop.time_constant);
      readings_restart();
    }
  }
  if (stage_lost()) {
    result = STAGE_FAILED;
  }
  return result;
}

/* 0x417d4: LOOP_HOLDOVER.  The EFC follows the drift alone.  It is done,
 * for recovery, when the engine tracks, recovery is automatic, and the
 * mean interval is under 1 ns a reading taken or 200 ns, or it was asked
 * for. */
uint8_t loop_holdover(uint8_t again) {
  char text[80];
  float reading;
  uint8_t result = STAGE_RUNNING;
  if (again == 0 || loop.holdover_step > 1) {
    loop.holdover_step = 0;
  }
  if (loop.holdover_step != 1) {
    holdover_uncertainty = 0;
    interval_next_reading(READING_CALIBRATED, 0);
    psos_get_time(&loop.holdover_date, &loop.holdover_time, 0);
    log_write("Holdover started");
    loop.holdover_seconds = 0;
    loop.holdover_step = 1;
    readings_restart();
    loop.efc_integral = 0.0f;
    loop.efc_start = loop.efc;
  } else {
    loop.holdover_seconds++;
    if (interval_next_reading(READING_CALIBRATED, &reading) != 0) {
      loop.interval_sum += reading / (float)READINGS_AVERAGED;
      holdover_uncertainty++;
    } else {
      task_dmessage("holdover - Error with measurement\r\n");
    }
    if (++loop.readings >= READINGS_AVERAGED) {
      loop.efc_integral += loop.drift * -NORMAL_INTEGRAL;
      loop.efc = loop.efc_start + loop.efc_integral;
      loop_drift_update();
      /* the image passes an integer to %.1f, as here: the last figure is
       * not the count */
      debug_sprintf(text, "efc =  %.1f, ti = %.1f, hold = %.1f\r\n",
                    (double)loop.efc, (double)(loop.interval_sum * NANOSECONDS),
                    holdover_uncertainty);
      task_dmessage(text);
      if (gps.tracking != 0 && front.holdover_automatic != 0) {
        float allowed = (float)holdover_uncertainty * HOLDOVER_DRIFT;
        if (float_absolute_on_stack(loop.interval_sum) < allowed ||
            float_absolute_on_stack(loop.interval_sum) < HOLDOVER_INTERVAL ||
            loop.recovery_requested == 1) {
          result = STAGE_DONE;
          loop.recovery_requested = 0;
        }
      }
      readings_restart();
    }
  }
  if (loop.holdover_requested != 0) {
    loop.holdover_requested = 0;
  }
  return result;
}

/* 0x419cc: LOOP_HOLDOVER_RECOVERY.  After under 3000 readings of holdover
 * and within 300 ns the loop goes on as it was, step 2 where its time
 * constant had grown; after under 10,000 and within 1 us, or once fine
 * has steered the frequency, it starts again from 150. */
uint8_t loop_holdover_recovery(uint8_t again) {
  float reading;
  uint8_t result = STAGE_RUNNING;
  if (again == 0 || loop.holdover_recovery_step > 2) {
    loop.holdover_recovery_step = 0;
  }
  if (loop.holdover_recovery_step == 1) {
    loop.time_constant = RECOVERY_TIME_CONSTANT;
    result = fine();
  } else {
    if (interval_next_reading(READING_CALIBRATED, &reading) == 0) {
      task_dmessage("holdover recovery - Error with measurement\r\n");
    }
    if (holdover_uncertainty < 3000 && (double)reading < 3e-7 &&
        (double)reading > -3e-7) {
      if (loop.time_constant >= LONGEST_TIME_CONSTANT) {
        loop.efc_integral = 0.0f;
        loop.efc_start = loop.efc;
        loop.holdover_recovery_step = 2;
      }
      result = STAGE_DONE;
    } else if (holdover_uncertainty < 10000 && (double)reading < 1e-6 &&
               (double)reading > -1e-6) {
      loop.time_constant = RECOVERY_TIME_CONSTANT;
      result = STAGE_DONE;
    } else {
      loop.fine_step = 0;
      result = fine();
      loop.holdover_recovery_step = 1;
    }
  }
  loop.holdover_seconds++;
  if (stage_lost() || front.holdover_automatic == 0) {
    result = STAGE_FAILED;
  }
  if (result == STAGE_DONE && gps.tracking != 0) {
    clock_set_from_gps();
  }
  return result;
}

/* 0x42d34: LOOP_POWERUP: the counter reset, the oven warm, a step that
 * waits for nothing ("external oven warmup"), the engine tracking, the
 * frequency coarse then fine, the clock set, then the leap seconds. */
uint8_t loop_powerup(uint8_t again) {
  uint8_t result = STAGE_RUNNING;
  if (again == 0 || loop.powerup_step > 6) {
    loop.powerup_step = 0;
  }
  switch (loop.powerup_step) {
    case 1:
      interval_next_reading(READING_PLAIN, 0);
      if (oven_warmed_up() != 0) {
        loop.powerup_step = 2;
      }
      break;
    case 2:
      interval_next_reading(READING_PLAIN, 0);
      loop.powerup_step = 3;
      break;
    case 3:
      interval_next_reading(READING_PLAIN, 0);
      if (gps.tracking != 0) {
        loop.powerup_step = 4;
        loop.coarse_step = 0;
      }
      break;
    case 4: {
      uint8_t stage = coarse();
      if (stage == STAGE_DONE) {
        loop.powerup_step = 5;
        loop.fine_step = 0;
      } else if (stage == STAGE_FAILED) {
        result = STAGE_FAILED;
      }
      break;
    }
    case 5: {
      uint8_t stage = fine();
      if (stage == STAGE_DONE) {
        loop.powerup_step = 6;
        loop.leap_step = 0;
        if (gps.tracking != 0) {
          clock_set_from_gps();
        }
      } else if (stage == STAGE_FAILED) {
        result = STAGE_FAILED;
      }
      break;
    }
    case 6:
      interval_next_reading(READING_PLAIN, 0);
      if ((int8_t)loop.gps_stage >= GPS_SETUP_SURVEY_START_SEND &&
          gps_leap_sequence(&loop.leap_step) == STAGE_DONE) {
        result = STAGE_DONE;
      }
      break;
    default:
      counter_reset();
      interval_rearm(INTERVAL_ARM_PLAIN);
      loop.powerup_step = 1;
      break;
  }
  if (loop.powerup_step > 3 && gps.tracking == 0) {
    loop.powerup_step = 3;
    result = STAGE_RUNNING;
  }
  return result;
}

/* 0x42ea8: LOOP_POWERUP_RECOVERY, after a warm start: a good reading
 * goes to holdover's recovery, a bad one to holdover. */
uint8_t loop_powerup_recovery(uint8_t again) {
  uint8_t result = STAGE_RUNNING;
  if (again == 0 || loop.powerup_recovery_step > 2) {
    loop.powerup_recovery_step = 0;
  }
  switch (loop.powerup_recovery_step) {
    case 1:
      counter_read(&interval, &counter_configuration);
      if (interval.valid == 0) {
        counter_reset();
      } else {
        result = stage_lost() ? STAGE_FAILED : STAGE_DONE;
      }
      interval_rearm(INTERVAL_ARM_CALIBRATE);
      loop.powerup_recovery_step = 2;
      break;
    case 2:
      result = interval_next_reading(READING_CALIBRATED, 0) == 0 || stage_lost()
                   ? STAGE_FAILED
                   : STAGE_DONE;
      break;
    default:
      interval_rearm(INTERVAL_ARM_CALIBRATE);
      loop.powerup_recovery_step = 1;
      break;
  }
  return result;
}

/* 0x42b14: :SOURce:ROSCillator:HOLDover:RECovery:INITiate's. */
void holdover_recovery_request(void) {
  if (loop.stage == LOOP_HOLDOVER && front.holdover_automatic != 0) {
    loop.recovery_requested = 1;
  }
}

/* 0x42b30 */
uint8_t holdover_recovering(void) {
  return loop.stage == LOOP_HOLDOVER_RECOVERY;
}

/* 0x42b42: :SOURce:ROSCillator:HOLDover:STATe's. */
void holdover_request(void) {
  if (loop.stage != LOOP_HOLDOVER) {
    front.holdover_automatic = 0;
    loop.holdover_requested = 1;
  }
}

/* 0x42b5c */
uint8_t holdover_active(void) {
  return loop.stage == LOOP_HOLDOVER_RECOVERY || loop.stage == LOOP_HOLDOVER;
}
