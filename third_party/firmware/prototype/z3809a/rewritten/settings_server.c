/* The Z3809A prototype's settings server, status presets, lamps and
 * GPS-UTC conversions where they differ from the Z3801A 3543's, written by
 * hand from the image (docs/firmware/z3809a.md, "The settings server").  Each
 * is checked against the image's by check_modules.py.  Addresses are the
 * Z3809A's. */

#include "firmware.h"

/* The settings with a transition filter follow the first two registers. */
enum { REGISTERS = 7, FIRST_FILTERED = 2 };

/* Sends gpsx_exchange the request the current setting's descriptor names,
 * its arguments from the validated values; whether it was sent (0x42dca).
 * The 3543's also gives a status to report; and it has the T-RAIM
 * settings' request. */
uint32_t pll_scpi_send_to_loop(gps_request_sender sender) {
  gps_request_entry request;
  const uint32_t* validated = pll_scpi_validated;
  uint32_t* arguments = pll_scpi_gps_arguments;
  int16_t code =
      *(uint8_t*)pll_scpi_param == SCPI_PARAM_SETTING
          ? (int8_t)((scpi_setting_param*)pll_scpi_param)->gps_request
          : (int8_t)((scpi_numeric_param*)pll_scpi_param)->gps_request;

  switch (code) {
    case GPS_REQUEST_TIME_OF_DAY:
      arguments[0] = validated[0];
      arguments[1] = validated[1];
      arguments[2] = validated[2];
      break;
    case GPS_REQUEST_DATE:
      /* Month, day and year from year, month and day. */
      arguments[0] = validated[1];
      arguments[1] = validated[2];
      arguments[2] = validated[0];
      break;
    case GPS_REQUEST_LATITUDE:
    case GPS_REQUEST_LONGITUDE:
    case GPS_REQUEST_MASK_ANGLE:
    case GPS_REQUEST_IGNORE_LIST:
    case GPS_REQUEST_PPS_OFFSET:
    case GPS_REQUEST_CABLE_DELAY:
      arguments[0] = validated[0];
      break;
    case GPS_REQUEST_HEIGHT:
      arguments[0] = validated[0];
      arguments[1] = 1;
      break;
    case GPS_REQUEST_POSITION_HOLD_POSITION:
    case GPS_SCRIPT_HOLD_AT:
    case GPS_SCRIPT_HOLD_POSITION:
      arguments[0] = validated[0];
      arguments[1] = validated[1];
      arguments[2] = validated[2];
      arguments[3] = 1;
      break;
    case GPS_REQUEST_POSITION_HOLD:
    case GPS_SCRIPT_HOLD_RELEASE:
    case GPS_SCRIPT_HOLD_SELECT:
      arguments[0] = pll_scpi_setting;
      if (nv_settings.douglas_state != 0 && pll_scpi_setting == 0) {
        douglas_log_event = LOG_SURVEY_STARTED;
      } else if (nv_settings.douglas_state == 0 && pll_scpi_setting != 0) {
        douglas_log_event = LOG_POSITION_HOLD_STARTED;
      }
      break;
    case GPS_STEP_STATUS_SNAPSHOT:
    case GPS_SCRIPT_AVERAGE_RESET:
      break;
    default:
      return 0;
  }
  request.field_00 = 0;
  request.field_04 = 0;
  request.code = code;
  request.argument_mode = GPS_ARGUMENTS_SET;
  request.result = GPS_RESULT_REJECT;
  request.sender = sender;
  request.arguments = (int32_t*)arguments;
  return (uint8_t)psos_send_x(gpsx_exchange, &request) == 0;
}

/* Handles one request: validates it, sends what the GPS must hear, and
 * stores and saves the others (0x4323e).  A setting the GPS must hear that
 * cannot be sent, the exchange full or its source neither the SCPI port nor
 * the silent one, is neither stored nor reported; the 3543 reports the one
 * and stores both. */
void pll_scpi_command(pllc_request* request, uint8_t* reply_pending) {
  uint8_t needs_loop;

  get_setup_vars(request);
  validate_or_doaction(&needs_loop, reply_pending);
  if (needs_loop == 0) {
    return;
  }
  douglas_log_event = LOG_CLEARED;
  if (pll_scpi_needs_loop() == 0) {
    finish_scpi_cmd();
  } else if (pll_scpi_source == REQUEST_SOURCE_SCPI ||
             pll_scpi_source == REQUEST_SOURCE_SILENT_TO_GPS) {
    *reply_pending = pll_scpi_send_to_loop(GPS_SENDER_SETTING);
  }
}

/* The GPS has answered a setting's request: stores and saves it and lets the
 * waiting task go on, or counts an answer nothing waits for (0x43314).  What
 * the answer was is not looked at: a setting the GPS refused is stored too.
 * The 3543 stores it as well, but reports it. */
void pll_scpi_complete(uint32_t* unexpected) {
  enum { SETTING_DONE = 0x20 };

  if (pll_scpi_reply_pending == 0) {
    (*unexpected)++;
    return;
  }
  pll_scpi_reply_pending = 0;
  finish_scpi_cmd();
  psos_signal_v(pll_scpi_waiting_task, SETTING_DONE);
}

/* Sets a status register's enable from the settings (0x433dc).  The 3543
 * reports a register that refuses it, here and in the next two. */
void status_enable_restore(int32_t index, int32_t source) {
  index = (int8_t)index;
  status_preset_register(STATUS_MASK_ENABLE, source, index,
                         nv_settings.status_enable[index]);
}

/* Sets a status register's positive transition filter (0x43404). */
void status_ptr_restore(int32_t index, int32_t source) {
  index = (int8_t)index;
  status_preset_register(STATUS_MASK_POSITIVE_TRANSITION, source, index,
                         nv_settings.status_positive_transition[index]);
}

/* Sets a status register's negative transition filter (0x4342e). */
void status_ntr_restore(int32_t index, int32_t source) {
  index = (int8_t)index;
  status_preset_register(STATUS_MASK_NEGATIVE_TRANSITION, source, index,
                         nv_settings.status_negative_transition[index]);
}

/* :STATus:PRESet's hook: the enables its form gives and the filters, set for
 * the source that asked, and saved (0x43458).  The 3543's sets them for the
 * SCPI port whoever asked, and leaves out :QUEStionable's bit 1, the user's,
 * here enabled for the alarm and passed as it is set. */
void status_preset_done(int32_t form, int32_t source) {
  static const uint16_t SCPI_ENABLES[REGISTERS] = {0, 0, 0, 0, 7, 0xf, 0x1fff};
  static const uint16_t ALARM_ENABLES[REGISTERS] = {0x88, 0, 0x24,  3,
                                                    7,    8, 0x1fff};
  static const uint16_t POSITIVE_FILTERS[] = {0x7f, 2, 7, 0xf, 0x13ff};
  static const uint16_t NEGATIVE_FILTERS[] = {0, 0, 0, 0, 0};

  source = (int8_t)source;
  if ((int8_t)form == STATUS_PRESET_SCPI) {
    for (uint8_t index = FIRST_FILTERED; index < REGISTERS; index++) {
      nv_settings.status_enable[index] = SCPI_ENABLES[index];
      status_enable_restore(index, source);
    }
  } else if ((int8_t)form == STATUS_PRESET_ALARM) {
    for (uint8_t index = 0; index < REGISTERS; index++) {
      nv_settings.status_enable[index] = ALARM_ENABLES[index];
      status_enable_restore(index, source);
    }
    nv_settings.questionable_user = 0;
    questionable_user_done();
  }
  for (uint8_t filter = 0; filter < REGISTERS - FIRST_FILTERED; filter++) {
    nv_settings.status_positive_transition[filter] = POSITIVE_FILTERS[filter];
    status_ptr_restore(filter, source);
    nv_settings.status_negative_transition[filter] = NEGATIVE_FILTERS[filter];
    status_ntr_restore(filter, source);
  }
  nv_save(source);
}

/* The output latch's lamps.  The 3543's GPS lock and holdover are bits 4
 * and 5, its bits 0 and 1 for two flags of its own, led_enabled's and
 * led_active's. */
enum { LAMP_GPS_LOCK = 0x01, LAMP_HOLDOVER = 0x02, LAMP_ALARM = 0x04 };

/* Lights the lamps on the output latch from the loop's flags and the alarm's
 * (0x4603e). */
void leds_update(void) {
  uint8_t lamps = 0;

  if (pll.led_gps_lock != 0) {
    lamps |= LAMP_GPS_LOCK;
  }
  if (pll.led_holdover != 0) {
    lamps |= LAMP_HOLDOVER;
  }
  if (led_alarm != 0) {
    lamps |= LAMP_ALARM;
  }
  output_latch = lamps;
}

/* The GPS-UTC offset as datetime_add takes it, none while it is not known.
 * An offset below zero is not allowed for, as the 3543's is. */
static packed_datetime utc_offset(void) {
  packed_datetime offset = {.date = 0};
  int16_t seconds;

  if (get_gps_utc_offset(&seconds) != 0) {
    offset.time = seconds_to_hms(seconds);
  }
  return offset;
}

/* A UTC date and time made GPS's (0x114fa). */
void utc_to_gps(uint32_t* date, time_of_day* time) {
  packed_datetime at = {.time = *time, .date = *date};
  packed_datetime offset = utc_offset();

  datetime_add(&offset, &at);
  *date = at.date;
  *time = at.time;
}

/* A GPS date and time made UTC's (0x1155a). */
void gps_to_utc(uint32_t* date, time_of_day* time) {
  packed_datetime at = {.time = *time, .date = *date};
  packed_datetime offset = utc_offset();

  datetime_subtract(&offset, &at);
  *date = at.date;
  *time = at.time;
}

/* Whether a leap second may be near: from 23:59:46 on of the last day of a
 * quarter, by the clock's time as it is (0x11634).  The 3543's makes it UTC
 * first if :DIAGnostic:GPSystem:UTC is off. */
uint8_t leap_second_near(void) {
  enum { MONTH_AND_DAY = 0xffff, NEAR_SECOND = 46 };
  uint32_t date;
  time_of_day time;

  get_gps_datetime(&date, &time);
  date &= MONTH_AND_DAY;
  return (date == (3 << 8 | 31) || date == (6 << 8 | 30) ||
          date == (9 << 8 | 30) || date == (12 << 8 | 31)) &&
         time.hour == 23 && time.minute == 59 && time.second >= NEAR_SECOND;
}
