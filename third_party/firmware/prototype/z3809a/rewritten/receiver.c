/* The Z3809A prototype's GPS receiver state where it differs from the Z3801A
 * 3543's: the receiver's status, by which the loop takes the reference as
 * good, the decoder of @@Ba that keeps it up, and the monitors that find an
 * engine that has stopped answering, written by hand from the image
 * (docs/firmware/z3809a.md, "The GPS receiver").  Each is checked against
 * the image's by check_modules.py.  Addresses are the Z3809A's. */

#include "firmware.h"

/* The engine's channels, numbered from 1. */
enum { CHANNELS = sizeof gps.status.channels / sizeof gps.status.channels[0] };

/* Sets the receiver's status to not tracking, the reference not good
 * (0x4a864). */
void gps_receiver_status_reset(void) {
  gps.status_code = GPS_SYNC_NOT_TRACKING;
  gps.reference_qualified = 0;
}

/* The status of a receiver that tracks and holds its position, or surveys:
 * assessed for 30 s, then valid; whether it is. */
static bool status_assess(void) {
  static const uint32_t ASSESSMENT_SECONDS = 30;
  uint32_t elapsed;

  switch (gps.status_code) {
    case GPS_SYNC_NOT_TRACKING:
    case GPS_SYNC_INACCURATE_POSITION:
    case GPS_SYNC_ABSENT:
      gps.validation_start = get_uptime();
      gps.status_code = GPS_SYNC_ASSESSING;
      return false;
    case GPS_SYNC_ASSESSING:
    case GPS_SYNC_ASSESSING_27:
    case GPS_SYNC_ASSESSING_53:
    case GPS_SYNC_ASSESSING_77:
      if (!uptime_elapsed(&gps.validation_start, &elapsed)) {
        gps.status_code = GPS_SYNC_ASSESSING;
        return false;
      }
      if (elapsed >= ASSESSMENT_SECONDS) {
        gps.status_code = GPS_SYNC_VALID;
        return true;
      }
      if (elapsed >= (uint32_t)((double)ASSESSMENT_SECONDS * 0.77)) {
        gps.status_code = GPS_SYNC_ASSESSING_77;
      } else if (elapsed >= (uint32_t)((double)ASSESSMENT_SECONDS * 0.53)) {
        gps.status_code = GPS_SYNC_ASSESSING_53;
      } else if (elapsed >= (uint32_t)((double)ASSESSMENT_SECONDS * 0.27)) {
        gps.status_code = GPS_SYNC_ASSESSING_27;
      }
      return false;
    case GPS_SYNC_VALID:
      return true;
    default:
      gps.status_code = GPS_SYNC_NOT_TRACKING;
      return false;
  }
}

/* Updates the receiver's status and whether the reference is good: a
 * satellite used for position, and position hold or a survey, for 30 s
 * (0x4a872).  The image has a branch for another receiver's status, its
 * first argument, but never takes it: a constant is tested, not the second
 * argument.  Neither the fix mode, nor Time RAIM, nor the monitors' failure
 * counts, as they do in the 3543; and a dead 1PPS leaves the reference
 * good, which pllp_task and the screen take into account themselves. */
void gps_receiver_status_update(uint8_t alternate_status,
                                gps_receiver_number receiver) {
  bool position_satellite = false;
  bool good = false;

  (void)alternate_status;
  (void)receiver;
  for (uint8_t channel = 1; !position_satellite && channel <= CHANNELS;
       channel++) {
    position_satellite = channel_position_satellite(channel) != 0;
  }
  bool holding = gps.position_hold == 1 || gps.surveying == 1;

  gps.pps_dead = gps_pps_dead;
  if (position_satellite && holding) {
    good = status_assess();
  } else {
    gps.status_code = position_satellite ? GPS_SYNC_INACCURATE_POSITION
                                         : GPS_SYNC_NOT_TRACKING;
  }
  if (gps.reference_valid_override == GPS_REFERENCE_OVERRIDE_VALID) {
    good = true;
  } else if (gps.reference_valid_override == GPS_REFERENCE_OVERRIDE_INVALID) {
    good = false;
  }
  gps.reference_qualified = good;
}

/* Clears the monitors' failures and enables the command monitor at the head
 * of its queries (0x4aa2a).  Beside the status bit it lowers the flag of a
 * failed receiver, which the 3543 has not. */
void command_monitor_init(void) {
  gps.command_monitor_state = GPS_COMMAND_MONITOR_DISABLED;
  gps.status_monitor_state = GPS_STATUS_MONITOR_DISABLED;
  gps.receiver_health_failed = 0;
  gps.command_monitor_failed = 0;
  gps.status_monitor_failed = 0;
  status_happening(STATUS_GPS_FAILURE_CLEARED);
  gps_fault_update(0);
  gps.command_monitor_enabled = 1;
  gps.command_monitor_error = 0;
  gps.command_monitor_query = command_monitor_queries;
  gps.status_monitor_enabled = 0;
}

/* The command monitor's step: on a command gone unanswered it fails and,
 * every 20 s while the error stands, posts its next query. */
static void command_step(void) {
  static const uint32_t QUERY_INTERVAL = 20;
  /* The request whose arguments are a script step. */
  enum { POST_STEP = 4 };
  uint32_t elapsed;

  switch (gps.command_monitor_state) {
    case GPS_COMMAND_MONITOR_DISABLED:
      if (gps.command_monitor_enabled == 1) {
        gps.command_monitor_state = GPS_COMMAND_MONITOR_STANDBY;
      }
      break;
    case GPS_COMMAND_MONITOR_STANDBY:
      if (gps.command_monitor_enabled == 0) {
        gps.command_monitor_state = GPS_COMMAND_MONITOR_DISABLED;
      } else if (gps.command_monitor_error != 0) {
        gps.command_monitor_failed = 1;
        gps_counts.command_monitor_failures++;
        gps.command_monitor_time = get_uptime();
        gps.command_monitor_state = GPS_COMMAND_MONITOR_QUERY;
      }
      break;
    case GPS_COMMAND_MONITOR_QUERY:
      if (gps.command_monitor_error == 0) {
        gps.command_monitor_failed = 0;
        gps.command_monitor_state = GPS_COMMAND_MONITOR_STANDBY;
      } else if (gps.command_monitor_enabled == 0) {
        gps.command_monitor_state = GPS_COMMAND_MONITOR_DISABLED;
      } else if (uptime_elapsed(&gps.command_monitor_time, &elapsed) &&
                 elapsed > QUERY_INTERVAL) {
        gps_request_post(GPS_SENDER_COMMAND_MONITOR, POST_STEP,
                         (int32_t*)gps.command_monitor_query, 0);
        gps.command_monitor_state = GPS_COMMAND_MONITOR_QUERY_ACK;
      }
      break;
    case GPS_COMMAND_MONITOR_QUERY_ACK:
      if (command_monitor_result == GPS_RESULT_PENDING) {
        if (gps.command_monitor_error == 0) {
          gps.command_monitor_failed = 0;
        }
        break;
      }
      if (command_monitor_result == GPS_RESULT_SUCCESS ||
          command_monitor_result == GPS_RESULT_REJECT ||
          command_monitor_result == GPS_RESULT_TIMEOUT) {
        gps.command_monitor_query++;
        if (*gps.command_monitor_query == NULL) {
          gps.command_monitor_query = command_monitor_queries;
        }
      }
      gps.command_monitor_time = get_uptime();
      gps.command_monitor_state = GPS_COMMAND_MONITOR_QUERY;
      break;
    default:
      break;
  }
}

/* Starts the status monitor watching @@Ba afresh. */
static void status_watch(void) {
  /* A time no @@Ba has, so that the next is new. */
  static const uint32_t NO_TIME = 0xffffff;

  gps.status_last_time = NO_TIME;
  gps.status_repeat_count = 0;
  gps_status_fresh = 0;
  gps.status_monitor_time = get_uptime();
}

/* The status monitor's step, while enabled in fix mode with @@Ba asked for:
 * a @@Ba must come at most 15 times its rate after the last, and not 45 in a
 * row with one time; else it asks for the outputs again, and fails on a
 * second miss. */
static void status_step(void) {
  enum { RATE_PERIODS = 15, MOST_REPEATS = 45 };
  bool watching = gps.status_monitor_enabled == 1 &&
                  gps.fix_mode == ONCORE_POSITION_FIX && gps.status_rate != 0;
  uint32_t elapsed;

  switch (gps.status_monitor_state) {
    case GPS_STATUS_MONITOR_DISABLED:
      if (watching) {
        status_watch();
        gps.status_monitor_timed_out = 0;
        gps.status_monitor_state = GPS_STATUS_MONITOR_STANDBY;
      }
      break;
    case GPS_STATUS_MONITOR_STANDBY: {
      if (!watching) {
        gps.status_monitor_state = GPS_STATUS_MONITOR_DISABLED;
        break;
      }
      bool reached = uptime_elapsed(&gps.status_monitor_time, &elapsed);

      if ((reached && elapsed > (uint32_t)gps.status_rate * RATE_PERIODS) ||
          gps.status_repeat_count >= MOST_REPEATS) {
        if (gps.status_monitor_timed_out != 0) {
          gps.status_monitor_failed = 1;
          gps_counts.status_monitor_failures++;
          gps.status_monitor_timed_out = 0;
          gps.status_received = GPS_STATUS_ABSENT;
          gps.visibility_received = 0;
        }
        gps_request_post(GPS_SENDER_STATUS_MONITOR, GPS_SCRIPT_OUTPUTS_ON, NULL,
                         1);
        gps.status_monitor_state = GPS_STATUS_MONITOR_RECOVERY;
        break;
      }
      if (gps_status_fresh == 1) {
        uint32_t time;

        gps.status_monitor_failed = 0;
        gps.status_received = GPS_STATUS_ARRIVED;
        gps_status_fresh = 0;
        gps.status_monitor_time = get_uptime();
        gps.status_monitor_timed_out = 0;
        memcpy(&time, &gps.status.time, sizeof time);
        if (time == gps.status_last_time) {
          gps.status_repeat_count++;
        } else {
          gps.status_repeat_count = 0;
          gps.status_last_time = time;
        }
      } else if (!reached) {
        gps_status_fresh = 0;
        gps.status_monitor_time = get_uptime();
      }
      break;
    }
    case GPS_STATUS_MONITOR_RECOVERY:
      if (status_monitor_result != GPS_RESULT_PENDING) {
        gps.status_monitor_timed_out = 1;
        status_watch();
        gps.status_monitor_state = GPS_STATUS_MONITOR_STANDBY;
      }
      break;
    default:
      break;
  }
}

/* Runs the two monitors and reports the receiver's health, failed when
 * either has, on the status bit and the flag of a failed receiver
 * (0x4aa74). */
void command_monitor(void) {
  command_step();
  status_step();
  gps.receiver_health_failed =
      gps.command_monitor_failed != 0 || gps.status_monitor_failed != 0;
  if (gps.receiver_health_failed != 0) {
    status_happening(STATUS_GPS_FAILURE_SET);
    gps_fault_update(1);
  } else {
    status_happening(STATUS_GPS_FAILURE_CLEARED);
    gps_fault_update(0);
  }
}

/* Decodes a @@Ba: updates the receiver's status, adds the position to the
 * survey's averages with each 3D fix outside position hold, prints the
 * status at its interval, and says to the status monitor that one came; the
 * source's end (0x4e586). */
uint8_t* oncore_position_message(uint8_t* source,
                                 oncore_status_fields* target) {
  uint8_t* end =
      oncore_decode_fields(source, target, oncore_status_field_codes);

  gps_receiver_status_update(0, GPS_RECEIVER_ONCORE);
  if (gps.status_received != GPS_STATUS_ABSENT && gps.position_hold == 0 &&
      (nv_settings.douglas_duration_infinite == 1 ||
       (uint32_t)nv_settings.douglas_duration > gps.average_count) &&
      (gps.status.receiver_status & ONCORE_STATUS_3D_FIX) != 0) {
    running_average_update(gps.status.latitude, &gps.average_latitude,
                           gps.average_count);
    running_average_update(gps.status.longitude, &gps.average_longitude,
                           gps.average_count);
    running_average_update(gps.status.height_gps, &gps.average_height_gps,
                           gps.average_count);
    running_average_update(gps.status.height_msl, &gps.average_height_msl,
                           gps.average_count);
    gps.average_count++;
    gps.surveying = 1;
  }
  if (gps_status_print_interval != 0) {
    gps_status_print_count++;
    if (gps_status_print_count >= gps_status_print_interval) {
      gps_status_print_count = 0;
      gps_debug_status();
    }
  }
  gps_status_fresh = 1;
  return end;
}
