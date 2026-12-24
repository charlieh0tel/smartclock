/* The 58501A prototype's loop task's sequences with the GPS engine: the
 * offset of GPS from UTC, 0x436d6 to 0x43846, and the self-test,
 * 0x439f4; and the loop's cold start, 0x43b12. */
#include "firmware.h"

enum { REQUEST_TIME_MODE = 0x16 /* @@Aw */, REQUEST_SELFTEST = 0x3c };
enum { DAY_SECONDS = 86400, TIME_BITS = 0xffffff };
/* The self-test numbers that include the engine's. */
enum { SELFTEST_ALL = 0, SELFTEST_GPS = 10 };
enum { EFC_MIDDLE = 524288, FIRST_TIME_CONSTANT = 50 };

extern uint16_t gps_failure;
extern uint32_t selftest_result_code, selftest_result_data,
    selftest_result_address;

extern uint32_t gpsx_arguments[4];

extern uint8_t gps_ack_received(void);
extern int32_t date_to_mjd(uint32_t date_fields);
extern int32_t date_to_days(uint32_t date);
extern int32_t hms_to_seconds(uint32_t time);
extern int32_t time_to_seconds(uint32_t time);
extern void selftest_run(int32_t test);

/* 0x430a4: sends the GPS task a request, with a copy of its arguments,
 * unless one is unanswered. */
uint8_t gpsx_send(int8_t code, uint8_t query, int32_t* arguments,
                  uint8_t awaited) {
  if (gps_ack_awaited != ACK_NONE) {
    return 0;
  }
  for (int32_t i = 0; i < 4; i++) {
    gpsx_arguments[i] = arguments[i];
  }
  gps_message message = {.code = code,
                         .query = query,
                         .result = GPS_ANSWER_VALIDATION,
                         .sender = SENDER_LOOP,
                         .arguments = gpsx_arguments};
  loop_message_error = psos_send_x(gpsx_exchange, &message) & 0xff;
  if (loop_message_error != 0) {
    return 0;
  }
  gps_ack_awaited = awaited;
  gps_ack_ready = 0;
  gps_ack_code = 1;
  loop_messages_sent++;
  return 1;
}

/* 0x436d6 */
void leap_seconds_forget(void) {
  loop.leap_seconds = 0;
  loop.leap_known = 0;
}

/* Has the engine give its time in the mode it is not in. */
static uint8_t time_mode_change(void) {
  int32_t arguments[4];
  arguments[0] = gps.utc_time == 0;
  return gpsx_send(REQUEST_TIME_MODE, 0, arguments, ACK_SEQUENCE);
}

/* 0x436e4: learns the offset by changing the engine's time mode and
 * comparing its time with the kernel's clock, set from it before; then
 * changes the mode back.  Nothing uses what it learns: utc_to_gps (0xfca)
 * and gps_to_utc (0x1024), which would, are called by nothing. */
uint8_t gps_leap_sequence(int8_t* step) {
  switch (*step) {
    default:
      *step = 0;
      /* fall through */
    case 0:
      if (time_mode_change() != 0) {
        *step = 1;
      }
      return STAGE_RUNNING;
    case 1: {
      uint32_t date, time;
      if (gps_ack_received() == 0) {
        return STAGE_RUNNING;
      }
      if (gps_ack_code != 0) {
        *step = 0;
        task_dmessage("Error in GPS leapsecond ack\r\n");
        return STAGE_RUNNING;
      }
      const uint32_t* status = (const uint32_t*)&gps.status;
      psos_get_time(&date, &time, 0);
      time &= TIME_BITS;
      int32_t days = date_to_mjd(status[0]);
      days -= date_to_days(date);
      int32_t seconds = hms_to_seconds(status[1]);
      seconds -= time_to_seconds(time);
      seconds += days * DAY_SECONDS;
      if (gps.utc_time == 1) {
        seconds = -seconds;
      }
      loop.leap_seconds = seconds;
      loop.leap_known = 1;
      *step = 2;
      return STAGE_RUNNING;
    }
    case 2:
      if (time_mode_change() != 0) {
        *step = 3;
      }
      return STAGE_RUNNING;
    case 3:
      if (gps_ack_received() == 0) {
        return STAGE_RUNNING;
      }
      if (gps_ack_code == 0) {
        return STAGE_DONE;
      }
      *step = 2;
      task_dmessage("Error in UTC leapsecond ack\r\n");
      return STAGE_RUNNING;
  }
}

/* 0x439f4: LOOP_DIAGNOSTIC: the self-test selftest_requested names, the
 * engine's own first if it is one of the test's. */
uint8_t gps_diag_sequence(uint8_t again) {
  if (again == 0 || loop.diagnostic_step > 3) {
    loop.diagnostic_step = 0;
  }
  switch (loop.diagnostic_step) {
    case 1:
      interval_next_reading(READING_PLAIN, 0);
      if (gps_ack_received() == 0) {
        break;
      }
      if (gps_ack_code == 0) {
        gps_failure = gps.self_test;
      } else {
        task_dmessage("Error in DIAG GPS ack\r\n");
        gps_failure = 0xffff;
      }
      loop.diagnostic_step = 2;
      break;
    case 2:
      counter_read(&interval, &counter_configuration);
      loop.diagnostic_step = 3;
      break;
    case 3:
      selftest_run(selftest_requested);
      debug_printf("diag: result: %08X data: %08X adr: %08X\r\n",
                   selftest_result_code, selftest_result_data,
                   selftest_result_address);
      selftest_requested = -1;
      return STAGE_DONE;
    default:
      if (selftest_requested == SELFTEST_ALL ||
          selftest_requested == SELFTEST_GPS) {
        /* the script takes no argument: these are unset */
        int32_t arguments[4];
        interval_next_reading(READING_PLAIN, 0);
        if (gpsx_send(REQUEST_SELFTEST, 0, arguments, ACK_SEQUENCE) != 0) {
          loop.diagnostic_step = 1;
        }
      } else {
        loop.diagnostic_step = 2;
      }
      break;
  }
  return STAGE_RUNNING;
}

/* 0x43b12: the EFC at the middle of its range, recovery automatic. */
void pll_init(void) {
  memset(&loop, 0, sizeof loop);
  loop.stage = LOOP_INVALID;
  loop.gps_stage = GPS_SETUP_START;
  loop.drift_step = 0;
  loop.efc = efc_clamp((float)EFC_MIDDLE);
  loop.time_constant = (float)FIRST_TIME_CONSTANT;
  front.holdover_automatic = 1;
  loop.recovery_requested = 0;
  loop.holdover_requested = 0;
  leap_seconds_forget();
  interval_keep_outliers = 0;
}
