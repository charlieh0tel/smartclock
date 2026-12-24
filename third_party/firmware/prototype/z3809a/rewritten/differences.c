/* The Z3809A prototype's routines that differ a little from the Z3801A
 * 3543's of the same name, written by hand from the image; what each does
 * otherwise is said at each.  Each is checked against the image's by
 * check_rewritten.py.  Addresses are the Z3809A's. */

#include "differences.h"

/* The registers of a port's status model these use. */
enum { STATUS_REGISTER_BYTE = 0, STATUS_REGISTER_STANDARD_EVENT = 1 };

/* The greatest *ESE or *SRE mask. */
static const int32_t COMMON_MASK_MAXIMUM = 0xff;
/* The status byte's request for service, bit 6. */
static const uint8_t STATUS_BYTE_RQS = 0x40;
/* scpi_action_STATus_PRESet's two actions, :PRESet and :PRESet:ALARm. */
enum { PRESET_ALL = 0, PRESET_ALARM = 1 };
static const uint8_t CHANNEL_USED_FOR_POSITION = 0x80;

/* The status byte's RQS and the alarm lamp from its enabled bits; here the
 * alarm output is driven too (0x28a74). */
void status_update_rqs(void) {
  const uint8_t alarm =
      (status_byte & service_request_enable & ~STATUS_BYTE_RQS) != 0;

  if (alarm) {
    status_byte |= STATUS_BYTE_RQS;
  } else {
    status_byte &= ~STATUS_BYTE_RQS;
  }
  status_request_service = alarm;
  led_alarm = alarm;
  alarm_output_set(alarm);
}

/* Empties an early buffer (0x2e086).  A fault of the image, which the
 * 3543 has not: nothing sets the loop's index, D1, so that it clears the
 * events from wherever the caller's D1 says, and none from 5 up. */
void happening_buffer_clear(early_status_events* buffer) {
  register uint32_t callers_d1 __asm__("d1");
  __asm__("" : "=d"(callers_d1));
  uint8_t index = callers_d1;

  buffer->count = 0;
  buffer->next = 0;
  for (; index < EARLY_EVENTS; index++) {
    buffer->events[index] = 0;
  }
}

/* The common commands act on the calling port's own status model, where
 * the 3543's act on one, status_object, for every port. */

/* *CLS (0x28e78). */
int32_t scpi_set_common_CLS(void* parameters, void* response, scpi_call* call) {
  int32_t code;

  (void)parameters, (void)response;
  status_clear_events(call->status);
  do {
    error_queue_clear(call->status, &code);
  } while (code != 0);
  return 0;
}

/* Sets a register's enable for the console's port, and does nothing for
 * another; the 3543 does it for any. */
static void common_enable_set(int32_t index, const scpi_word_parameter* mask,
                              const scpi_call* call) {
  if (scpi_console_port() == call->input &&
      scpi_check_range(0, mask->value, COMMON_MASK_MAXIMUM,
                       scpi_input_source(call->input))) {
    pllc_request_c(scpi_param_STATus_ENABle, index, mask->value, 0,
                   scpi_input_source(call->input));
    status_register_set_enable(call->status, index, status_enable[index]);
  }
}

/* A register's enable; for the console's port, an error where it is not
 * the settings'.  Called from another port it returns, where the 3543
 * returns 0, the console port's address, which D0 still holds. */
static int32_t common_enable_query(int32_t index, int16_t* enable,
                                   const scpi_call* call) {
  status_register_get_enable(call->status, index, enable);
  scpi_port* const console = scpi_console_port();

  if (console != call->input) {
    return (int32_t)console;
  }
  if (status_enable[index] != *enable) {
    status_report_from(STATUS_DEVICE_SPECIFIC_ERROR,
                       scpi_input_source(call->input));
  }
  return 0;
}

/* *ESE (0x28ed0). */
int32_t scpi_set_common_ESE(void* parameters, void* response, scpi_call* call) {
  (void)response;
  common_enable_set(STATUS_REGISTER_STANDARD_EVENT, parameters, call);
  return 0;
}

/* *ESE? (0x28f62). */
int32_t scpi_query_common_ESE(void* parameters, void* response,
                              scpi_call* call) {
  (void)parameters;
  return common_enable_query(STATUS_REGISTER_STANDARD_EVENT, response, call);
}

/* *ESR? (0x28fb6). */
int32_t scpi_query_common_ESR(void* parameters, void* response,
                              scpi_call* call) {
  (void)parameters;
  status_read_event(call->status, STATUS_REGISTER_STANDARD_EVENT, response);
  return 0;
}

/* *SRE (0x29076). */
int32_t scpi_set_common_SRE(void* parameters, void* response, scpi_call* call) {
  (void)response;
  common_enable_set(STATUS_REGISTER_BYTE, parameters, call);
  return 0;
}

/* *SRE? (0x29102). */
int32_t scpi_query_common_SRE(void* parameters, void* response,
                              scpi_call* call) {
  (void)parameters;
  return common_enable_query(STATUS_REGISTER_BYTE, response, call);
}

/* *STB? (0x29154). */
int32_t scpi_query_common_STB(void* parameters, void* response,
                              scpi_call* call) {
  (void)parameters;
  status_read_event(call->status, STATUS_REGISTER_BYTE, response);
  return 0;
}

/* Presets the status registers for the SCPI port, source 0; for another
 * source reports an error, where the 3543 presets them for any. */
static int32_t status_preset(uint8_t which, const scpi_call* call) {
  const uint8_t source = scpi_input_source(call->input);

  if (source == 0) {
    pllc_request_b(scpi_action_STATus_PRESet, which, source);
  } else {
    status_report_from(STATUS_DEVICE_SPECIFIC_ERROR, source);
  }
  return 0;
}

/* :STATus:PRESet (0x29970). */
int32_t scpi_set_STATus_PRESet(void* parameters, void* response,
                               scpi_call* call) {
  (void)parameters, (void)response;
  return status_preset(PRESET_ALL, call);
}

/* :STATus:PRESet:ALARm (0x299ae). */
int32_t scpi_set_STATus_PRESet_ALARm(void* parameters, void* response,
                                     scpi_call* call) {
  (void)parameters, (void)response;
  return status_preset(PRESET_ALARM, call);
}

static void text_copy(char* to, const char* from) {
  while ((*to++ = *from++)) {
  }
}

/* A log entry's text and heading, by its number from 1, either pointer 0
 * for none; 0, or mutex_lock's error.  The heading is a date and a time,
 * as the Z3805A 3543B's, where the Z3801A 3543's is GPS seconds in
 * hexadecimal (0x300ac). */
int32_t log_read(int32_t number, char* text, char* heading) {
  int32_t index = number - 1;
  const int32_t error = mutex_lock(log_mutex);

  if (error != 0) {
    return error;
  }
  int32_t page = index / LOG_PAGE_ENTRIES;
  int32_t slot = index % LOG_PAGE_ENTRIES;
  if (page >= LOG_PAGES) {
    page = LOG_PAGES - 1;
    slot = LOG_PAGE_ENTRIES - 1;
    index = LOG_PAGES * LOG_PAGE_ENTRIES - 1;
  }
  if (page < 0 || slot < 0) {
    page = 0;
    slot = 0;
    index = 0;
  }
  if (page == log_write_page_number && log_write_page_open) {
    log_flush();
  }

  uint32_t status = 0;
  if (page != log_page_number) {
    status = log_page_read(page, &log_page_buffer);
    log_page_number = page;
    if (status != 0) {
      log_page_clear(&log_page_buffer);
    }
  }

  const log_entry* const entry = &log_page_buffer.entries[slot];
  if (status != 0 || entry->format == NULL) {
    if (text) {
      text_copy(text, "Unused");
    }
    if (heading) {
      sprintf(heading, "Log %03d:00000000.00:00:00", (int)index + 1);
    }
  } else {
    if (text) {
      sprintf(text, entry->format, entry->argument_1, entry->argument_2);
    }
    if (heading) {
      sprintf(heading, "Log %03d:%04d%02d%02d.%02d:%02d:%02d", (int)index + 1,
              entry->year, entry->month, entry->day, entry->hour, entry->minute,
              entry->second);
    }
  }
  mutex_unlock(log_mutex);
  return 0;
}

/* The satellite a channel, from 1, has used for position, or 0: by the
 * channel's flag, where the 3543 asks for tracking mode 8 (0x4e140). */
uint8_t channel_position_satellite(uint8_t channel) {
  const oncore_channel_status* const status = &gps_channels[channel - 1];

  if (gps_status_received &&
      (satellite_id_valid(SATELLITE_GPS, status->satellite) ||
       satellite_id_valid(SATELLITE_PSEUDOLITE, status->satellite)) &&
      (status->flags & CHANNEL_USED_FOR_POSITION)) {
    return status->satellite;
  }
  return 0;
}

/* How many satellites are visible, and which; false without a visibility
 * message, or, unlike the 3543, a position status one (0x4e1de). */
bool visible_satellites(uint8_t* count, uint32_t* set) {
  uint32_t visible = 0;

  if (!gps_visibility.received || !gps_status_received) {
    return false;
  }
  const uint8_t listed = gps_visibility.count < VISIBLE_SATELLITES
                             ? gps_visibility.count
                             : VISIBLE_SATELLITES;
  for (uint8_t index = 0; index < listed; index++) {
    const uint8_t satellite = gps_visibility.satellites[index].satellite;

    if (satellite_id_valid(SATELLITE_GPS, satellite)) {
      satellite_add_to_set(SATELLITE_GPS, satellite, &visible);
    }
  }
  *count = count_bits(visible);
  if (set) {
    *set = visible;
  }
  return true;
}

/* Logs an event by its code, and returns log_write's result, or 0xfd for a
 * code it has no text for.  It has 20 where the 3543 has 27: none for an
 * external reference, nor the 3543's four that say what of the GPS started
 * holdover (0x30292). */
uint32_t log_event(int8_t code) {
  static const uint8_t LOG_EVENT_UNKNOWN = 0xfd;
  static const char* const EVENTS[] = {
      "Log cleared",
      "Power on",
      "Re-boot",
      "Survey mode started",
      "Position hold mode started",
      "GPS lock started",
      "Holdover started, manual",
      "Holdover started, GPS",
      "Holdover started, HW error",
      "Holdover started, TI error",
      "Holdover started, TI limit exceeded",
      "Holdover started, temporary",
      "Holdover started, selecting 1PPS",
      "Holdover started",
      "Output specifications exceeded",
      "Hardware failure",
      "Self-test failed",
      "EEPROM save failed",
      "Clk_do: out of event buffers",
      "System preset",
  };

  if ((uint8_t)code >= sizeof EVENTS / sizeof EVENTS[0]) {
    return LOG_EVENT_UNKNOWN;
  }
  return log_write(EVENTS[code]);
}

/* A supply the health monitor reports: its texts and its happenings. */
typedef struct supply_report {
  const char* log_text;
  const char* out_text;
  const char* within_text;
  uint8_t out_happening;
  uint8_t within_happening;
} supply_report;

static const supply_report SUPPLY_PLUS_15V = {
    "15V is out of tolerance, value: %.2f",
    "15V is out of tolerance, value: %.2f\r\n",
    "15V is now within tolerance\r\n", 0x36, 0x37};
static const supply_report SUPPLY_MINUS_15V = {
    "-15V is out of tolerance, value: %.2f",
    "-15V is out of tolerance, value: %.2f\r\n",
    "-15V is now within tolerance\r\n", 0x38, 0x39};
static const supply_report SUPPLY_5V = {
    "5V is out of tolerance, value: %.2f",
    "5V is out of tolerance, value: %.2f\r\n", "5V is now within tolerance\r\n",
    0x3a, 0x3b};

/* A float as a double, by the image's routine, from D0 to D0:D1
 * (0x5c246). */
static double double_of(float value) {
  register union {
    float in;
    double out;
  } both __asm__("d0");

  both.in = value;
  __asm__("jsr float_to_double" : "+d"(both) : : "a0", "a1", "cc", "memory");
  return both.out;
}

/* Reports a supply once as it leaves its range and once as it returns. */
static void supply_check(const supply_report* report, monitor_step step,
                         float reading, float least, float most) {
  /* The readings outside the range that count as leaving it. */
  static const uint8_t LIMIT = 5;
  adc_monitor* const monitor = &adc_monitors[step];

  monitor_average_add(monitor, reading);
  if (monitor_out_of_range(monitor, least, most, LIMIT)) {
    if (!monitor->out_of_range) {
      char text[80];
      const double average = double_of(adc_average(step));

      log_write(report->log_text, average);
      debug_sprintf(text, report->out_text, average);
      task_debug_message(text);
      status_happening(report->out_happening);
      monitor->out_of_range = 1;
    }
  } else if (monitor->out_of_range) {
    task_debug_message(report->within_text);
    status_happening(report->within_happening);
    monitor->out_of_range = 0;
  }
}

/* Takes the health monitor's next channel.  The double oven's is only
 * averaged, where the 3543 reports it out of range too (0x22bb2). */
void hmon_check_supplies(void) {
  const monitor_step step = hmon_supply_step;

  switch (step) {
    case MONITOR_TEMPERATURE:
      monitor_average_add(&adc_monitors[step], read_adc_temp());
      break;
    case MONITOR_DOUBLE_OVEN:
      monitor_average_add(&adc_monitors[step], read_adc_doven());
      break;
    case MONITOR_PLUS_15V:
      supply_check(&SUPPLY_PLUS_15V, step, read_adc_p15v(), 14.0f, 16.0f);
      break;
    case MONITOR_OSCILLATOR_CURRENT:
      monitor_filter_add(&adc_monitors[step], read_adc_osc_curr());
      break;
    case MONITOR_5V:
      supply_check(&SUPPLY_5V, step, read_adc_5v(), 4.5f, 5.5f);
      break;
    case MONITOR_OVEN:
      monitor_average_add(&adc_monitors[step], read_adc_oven());
      break;
    case MONITOR_MINUS_15V:
      supply_check(&SUPPLY_MINUS_15V, step, read_adc_m15v(), -16.0f, -14.0f);
      break;
    case MONITOR_ANTENNA_CURRENT:
      monitor_average_add(&adc_monitors[step], read_adc_ant_curr());
      break;
    default:
      break;
  }
  hmon_supply_step++;
  if (hmon_supply_step >= MONITOR_STEPS) {
    hmon_supply_step = 0;
  }
}
