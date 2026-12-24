/* The 58501A prototype's setting up of the GPS engine, 0x43140 to
 * 0x436e4, with its survey, and the leap second it announces, 0x42f8e. */
#include "firmware.h"

/* The requests it makes: the engine's messages and the task's own. */
enum {
  REQUEST_MASK_ANGLE = 6,       /* @@Ag */
  REQUEST_IGNORE = 0x0c,        /* @@Am */
  REQUEST_POSITION = 0x12,      /* @@As */
  REQUEST_POSITION_HOLD = 0x13, /* @@At */
  REQUEST_ANTENNA_DELAY = 0x19, /* @@Az */
  REQUEST_LEAP_PENDING = 0x25,  /* @@Bj */
  REQUEST_AVERAGE = 0x36,
  REQUEST_CLEAR_AND_AVERAGE = 0x38,
  REQUEST_START = 0x3b
};
/* The survey is done when it has averaged more positions than this. */
enum { SURVEY_POSITIONS = 1200 };
/* gps_leap_pending's. */
enum { LEAP_INSERT = 1, LEAP_DELETE = 2 };

extern uint8_t gps_leap_pending;
extern double gps_average[3];
extern uint32_t gps_average_count;

extern uint8_t gpsx_send(int8_t code, uint8_t query, int32_t* arguments,
                         uint8_t awaited);
extern uint8_t gps_ack_received(void);
extern uint32_t leap_opportunity_date(void);

/* 0x42f8e: keeps the leap second the engine announces, for the end of
 * the month leap_opportunity_date gives. */
void leap_pending_save(void) {
  if (gps_leap_pending == 0) {
    return;
  }
  int32_t last_second = gps_leap_pending == LEAP_INSERT   ? 61
                        : gps_leap_pending == LEAP_DELETE ? 59
                                                          : 60;
  uint32_t date = leap_opportunity_date();
  if (nv_settings.leap_pending == 1 &&
      last_second == nv_settings.leap_last_second &&
      date == nv_settings.leap_date) {
    return;
  }
  nv_settings.leap_date = date;
  nv_settings.leap_last_second = last_second;
  nv_settings.leap_pending = 1;
  if (nv_save() == 0) {
    log_write("EEPROM save of set leapsecond failed");
  }
}

/* Sends a request; the stage goes on once the GPS task has it. */
static void send(int8_t code, int32_t* arguments, gps_setup_stage next) {
  if (gpsx_send(code, 0, arguments, ACK_SETUP) != 0) {
    loop.gps_stage = next;
  }
}

/* A failed answer: the request again. */
static void retry(gps_setup_stage stage, const char* format) {
  char text[80];
  loop.gps_stage = stage;
  debug_sprintf(text, format, gps_ack_code);
  task_dmessage(text);
}

/* The answer to a request of the plain settings. */
static void acknowledge(gps_setup_stage next, gps_setup_stage again,
                        const char* format) {
  if (gps_ack_received() == 0) {
    return;
  }
  if (gps_ack_code == 0) {
    loop.gps_stage = next;
  } else {
    retry(again, format);
  }
}

/* Position hold turned off, or a survey asked for. */
static void survey_again(void) {
  loop.gps_stage = GPS_SETUP_HOLD_SEND;
  survey_start_requested = 0;
}

static void survey_stopped(void) {
  loop.gps_stage = GPS_SETUP_LEAP_SEND;
  survey_stop_requested = 0;
}

/* 0x43140: a step a pass.  With position hold saved it sends the
 * position, holds it and goes on to the leap seconds; without, it surveys,
 * saves the mean and goes back to hold it.  It ends in GPS_SETUP_LEAP_WAIT,
 * asking for a leap second again each 65536 passes: nothing sets
 * GPS_SETUP_DONE. */
void gps_init_sequence(void) {
  int32_t arguments[4];
  switch (loop.gps_stage) {
    default: /* GPS_SETUP_START */
      arguments[0] = 0;
      send(REQUEST_START, arguments, GPS_SETUP_INIT_ACK);
      break;
    case GPS_SETUP_INIT_ACK:
      acknowledge(GPS_SETUP_MASK_ANGLE_SEND, GPS_SETUP_START,
                  "fix/idle ack failure: %02X\r\n");
      break;
    case GPS_SETUP_MASK_ANGLE_SEND:
      arguments[0] = nv_settings.elevation_mask;
      send(REQUEST_MASK_ANGLE, arguments, GPS_SETUP_MASK_ANGLE_ACK);
      break;
    case GPS_SETUP_MASK_ANGLE_ACK:
      acknowledge(GPS_SETUP_ANTENNA_DELAY_SEND, GPS_SETUP_MASK_ANGLE_SEND,
                  "mask angle ack failure: %02X\r\n");
      break;
    case GPS_SETUP_ANTENNA_DELAY_SEND:
      arguments[0] = nv_settings.antenna_delay;
      send(REQUEST_ANTENNA_DELAY, arguments, GPS_SETUP_ANTENNA_DELAY_ACK);
      break;
    case GPS_SETUP_ANTENNA_DELAY_ACK:
      acknowledge(GPS_SETUP_IGNORE_SEND, GPS_SETUP_ANTENNA_DELAY_SEND,
                  "ant delay ack failure: %02X\r\n");
      break;
    case GPS_SETUP_IGNORE_SEND:
      arguments[0] = nv_settings.satellites_ignored;
      send(REQUEST_IGNORE, arguments, GPS_SETUP_IGNORE_ACK);
      break;
    case GPS_SETUP_IGNORE_ACK:
      acknowledge(nv_settings.position_hold != 0 ? GPS_SETUP_LOCATION_SEND
                                                 : GPS_SETUP_HOLD_SEND,
                  GPS_SETUP_IGNORE_SEND, "sat ign ack failure: %02X\r\n");
      break;
    case GPS_SETUP_LOCATION_SEND:
      for (int i = 0; i < 3; i++) {
        arguments[i] = nv_settings.position[i];
      }
      arguments[3] = 0;
      send(REQUEST_POSITION, arguments, GPS_SETUP_LOCATION_ACK);
      break;
    case GPS_SETUP_LOCATION_ACK:
      acknowledge(GPS_SETUP_HOLD_SEND, GPS_SETUP_LOCATION_SEND,
                  "pos location ack failure: %02X\r\n");
      break;
    case GPS_SETUP_HOLD_SEND:
      arguments[0] = (int8_t)nv_settings.position_hold;
      send(REQUEST_POSITION_HOLD, arguments, GPS_SETUP_HOLD_ACK);
      break;
    case GPS_SETUP_HOLD_ACK:
      if (gps_ack_received() == 0) {
        break;
      }
      if (survey_start_requested != 0) {
        survey_again();
      } else if (gps_ack_code != 0) {
        retry(GPS_SETUP_HOLD_SEND, "pos hold mode ack failure: %02X\r\n");
      } else {
        loop.gps_stage = nv_settings.position_hold != 0
                             ? GPS_SETUP_LEAP_SEND
                             : GPS_SETUP_SURVEY_START_SEND;
      }
      break;
    case GPS_SETUP_SURVEY_START_SEND:
      if (survey_stop_requested != 0) {
        survey_stopped();
        break;
      }
      /* its arguments are whatever the stack held: it takes none */
      send(REQUEST_CLEAR_AND_AVERAGE, arguments, GPS_SETUP_SURVEY_START_ACK);
      survey_start_requested = 0;
      break;
    case GPS_SETUP_SURVEY_START_ACK:
      acknowledge(GPS_SETUP_SURVEY, GPS_SETUP_SURVEY_START_SEND,
                  "survey start ack failure: %02X\r\n");
      survey_start_requested = 0;
      break;
    case GPS_SETUP_SURVEY:
      if (survey_stop_requested != 0) {
        loop.gps_stage = GPS_SETUP_SURVEY_STOP_SEND;
        break;
      }
      for (int i = 0; i < 3; i++) {
        front.survey_position[i] = (int32_t)gps_average[i];
      }
      if (gps_average_count > SURVEY_POSITIONS) {
        for (int i = 0; i < 3; i++) {
          nv_settings.position[i] = front.survey_position[i];
        }
        nv_settings.position_hold = 1;
        task_dmessage("Saving position location\r\n");
        if (nv_save() == 0) {
          log_write("EEPROM save of position hold location failed");
        }
        loop.gps_stage = GPS_SETUP_SURVEY_STOP_SEND;
      }
      survey_start_requested = 0;
      break;
    case GPS_SETUP_SURVEY_STOP_SEND:
      if (survey_start_requested != 0) {
        survey_again();
        break;
      }
      arguments[0] = 0;
      send(REQUEST_AVERAGE, arguments, GPS_SETUP_SURVEY_STOP_ACK);
      break;
    case GPS_SETUP_SURVEY_STOP_ACK:
      if (gps_ack_received() == 0) {
        break;
      }
      if (survey_start_requested != 0) {
        survey_again();
      } else if (gps_ack_code != 0) {
        retry(GPS_SETUP_SURVEY_STOP_SEND, "survey stop ack failure: %02X\r\n");
      } else if (survey_stop_requested != 0) {
        survey_stopped();
      } else {
        loop.gps_stage = GPS_SETUP_LOCATION_SEND;
      }
      break;
    case GPS_SETUP_LEAP_SEND:
      log_write("Sending leap second pending command\r\n");
      if (survey_start_requested != 0) {
        survey_again();
        break;
      }
      arguments[0] = 0;
      send(REQUEST_LEAP_PENDING, arguments, GPS_SETUP_LEAP_ACK);
      break;
    case GPS_SETUP_LEAP_ACK:
      if (gps_ack_received() == 0) {
        break;
      }
      if (survey_start_requested != 0) {
        survey_again();
      } else if (gps_ack_code == 0) {
        loop.gps_stage = GPS_SETUP_LEAP_WAIT;
        leap_pending_save();
      } else {
        retry(GPS_SETUP_LEAP_SEND, "leap pending ack failure: %02X\r\n");
      }
      break;
    case GPS_SETUP_LEAP_WAIT:
      if (survey_start_requested != 0) {
        survey_again();
      } else if (++loop.leap_wait == 0) {
        loop.gps_stage = GPS_SETUP_LEAP_SEND;
      }
      break;
    case GPS_SETUP_DONE:
      break;
  }
}
