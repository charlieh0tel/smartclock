/* log.c's functions that are this image's own: the rest are
 * common/log.c's, the same in every image (docs/firmware/rewrite.md,
 * "Shared C").  Written by hand in place of the decompiler's
 * (docs/firmware/rewrite.md, "Hand-written C"); each keeps its generated
 * prototype. */

/* A log entry's heading, its number and its date and time. */
static void records_log_heading(char* heading, int32_t number,
                                calendar_date date, time_of_day time) {
  sprintf(heading, "Log %03d:%04d%02d%02d.%02d:%02d:%02d", number, date.year,
          date.month, date.day, time.hour, time.minute, time.second);
}

/* An unused log entry's text, the pointer 0 for none. */
static void records_log_unused_text(char* text) {
  if (text != 0) {
    libc_copy(text, "Unused");
  }
}

/* An unused reset-cause entry's text and heading, either pointer 0 for
 * none. */
static void records_log_unused(char* text, char* heading, int32_t number) {
  records_log_unused_text(text);
  if (heading != 0) {
    sprintf(heading, "Log %03d:00000000.00:00:00", number);
  }
}

/* The event log: LOG_PAGES pages of three entries, 64 bytes each,
 * in the EEPROM from 0x400d40 (log_page_read). */
static const uint8_t LOG_PAGES = 75;

/* Past this many entries log_init and log_append report the log almost
 * full. */
static const uint8_t LOG_ENTRIES_REPORTED = 180;

/* An entry keeps its format by address, in the EEPROM, where the log
 * outlives a restart and the code that wrote it: every format the C
 * logs is the image's own text, at its own address, so that an entry
 * the image wrote reads back as it does and one the C writes is the
 * image's, byte for byte.
 * log_read knows by that address the one format whose arguments are a
 * date and a time, not two longs:
 * log_text_first_satellite_tracked_at. */

/* The event log's pages in the EEPROM, at 0x400d40, which the export
 * declares no object for. */
static log_page* const LOG_EEPROM_PAGES = (log_page*)0x400d40;

/* log_page_write's result when the EEPROM write fails. */
static const uint32_t LOG_PAGE_WRITE_FAILED = 0xfffffffe;

/* Reads an event log page from the EEPROM; 0xff if its checksum fails,
 * else 0 (0x302a2). */
uint32_t log_page_read(uint8_t page, log_page* destination) {
  static const uint32_t CHECKSUM_FAILS = 0xff;
  uint32_t status = 0;

  *destination = LOG_EEPROM_PAGES[page];
  if (log_page_checksum(destination) != destination->checksum) {
    status = CHECKSUM_FAILS;
  }
  return status;
}

/* Writes an event log page to the EEPROM if its entries have changed,
 * its write count one past the EEPROM's and its checksum made;
 * LOG_PAGE_WRITE_FAILED if the write fails, else 0 (0x3022c). */
uint8_t log_page_write(uint8_t page, log_page* source) {
  if (memcmp(LOG_EEPROM_PAGES[page].entries, source->entries,
             sizeof source->entries) == 0) {
    return 0;
  }
  source->write_count = LOG_EEPROM_PAGES[page].write_count + 1;
  source->checksum = log_page_checksum(source);
  if (!eeprom_write((char*)&LOG_EEPROM_PAGES[page], (char*)source,
                    sizeof *source)) {
    return LOG_PAGE_WRITE_FAILED;
  }
  return 0;
}

/* Empties the event log, every page in the EEPROM, reporting a memory
 * error for source if a write fails, and logs "Log cleared" if none
 * did; returns the first failure's low byte, or 0 (0x303be). */
int32_t log_erase(request_source source) {
  uint32_t status = 0;

  log_page_clear(&log_write_page);
  log_page_clear(&log_page_buffer);
  for (int32_t page = 0; page < LOG_PAGES; page++) {
    status = log_page_write(page, &log_write_page);
    if (status != 0) {
      if (status == (uint8_t)LOG_PAGE_WRITE_FAILED) {
        status_report_from(STATUS_MEMORY_ERROR, source);
      }
      break;
    }
  }
  log_page_number = log_write_page_number = 0;
  log_cursor = log_write_page.entries;
  log_full = log_write_page_open = log_entries = 0;
  status_happening(STATUS_LOG_ALMOST_FULL_CLEARED);
  if (status == 0) {
    log_append(log_text_log_cleared, 0, 0);
  }
  return status;
}

/* Creates log_mutex and finds the event log's page to write next, the
 * first with a free entry or whose checksum fails (0x30504). */
int32_t log_init(void) {
  /* log_page_read's result for a page whose checksum fails. */
  static const uint8_t LOG_PAGE_BAD = 0xff;
  int32_t page;
  int32_t status = mutex_create("logr", &log_mutex);

  if (status != 0) {
    return status;
  }
  status = mutex_lock(&log_mutex);
  if (status != 0) {
    return status;
  }
  log_write_page_open = 0;
  log_entries = -1;
  log_page_number = log_entries;
  for (page = 0; page < LOG_PAGES; page++) {
    status = log_page_read(page, &log_write_page);
    if (status == LOG_PAGE_BAD) {
      log_cursor = log_write_page.entries;
      break;
    }
    if (status != 0) {
      return status;
    }
    log_cursor = log_page_free_entry(&log_write_page);
    if (log_cursor != 0) {
      break;
    }
  }
  log_write_page_number = page;
  log_full = log_cursor == 0;
  log_entries = page * RECORDS_LOG_PAGE_ENTRIES;
  if (!log_full) {
    log_entries += log_cursor - log_write_page.entries;
  }
  if (log_entries > LOG_ENTRIES_REPORTED) {
    status_happening(STATUS_LOG_ALMOST_FULL_SET);
  }
  status = mutex_unlock(&log_mutex);
  return status;
}

/* Event log entry number (from 1, clamped to the log): its text and a
 * "Log NNN:HXXXXXXXX" heading, the entry's time as GPS seconds in hex,
 * either pointer 0 for none; 0, or mutex_lock's error.  The first
 * satellite's entry prints its time so too.  The Z3805A's heading and
 * that entry give a date and a time, YYYYMMDD.HH:MM:SS (0x305ea). */
int32_t log_read(int32_t number, char* text, char* heading) {
  int32_t status;

  number--; /* from 0, as the entries are */
  status = mutex_lock(&log_mutex);
  if (status != 0) {
    return status;
  }
  records_log_place place = {.bits = div(number, RECORDS_LOG_PAGE_ENTRIES)};
  if (place.at.page > LOG_PAGES - 1) {
    place.at.page = LOG_PAGES - 1;
    place.at.entry = RECORDS_LOG_PAGE_ENTRIES - 1;
    number = LOG_PAGES * RECORDS_LOG_PAGE_ENTRIES - 1;
  }
  if (place.at.page < 0 || place.at.entry < 0) {
    place.at.page = 0;
    place.at.entry = 0;
    number = 0;
  }
  if (place.at.page == log_write_page_number && log_write_page_open) {
    log_flush();
  }

  log_entry* entry = &log_page_buffer.entries[place.at.entry];
  if (place.at.page != log_page_number) {
    status = log_page_read(place.at.page, &log_page_buffer);
    log_page_number = place.at.page;
    if (status != 0) {
      log_page_clear(&log_page_buffer);
    }
  }
  if (status == 0 && entry->format != 0) {
    if (text != 0) {
      if (entry->format == log_text_first_satellite_tracked_at) {
        sprintf(text, log_text_first_satellite_tracked_at,
                gps_seconds(entry->argument_1, entry->argument_2));
      } else {
        sprintf(text, entry->format, entry->argument_1, entry->argument_2);
      }
    }
    if (heading != 0) {
      sprintf(heading, "Log %03d:H%08X", number + 1,
              gps_seconds(entry->date, entry->time));
    }
  } else {
    records_log_unused_text(text);
    if (heading != 0) {
      sprintf(heading, "Log %03d:H00000000", number + 1);
    }
  }
  mutex_unlock(&log_mutex);
  return 0;
}

/* Logs when the first satellite was tracked, a date and a time
 * (0x309da). */
void log_first_satellite(uint32_t date, uint32_t time) {
  log_write(log_text_first_satellite_tracked_at, date, time);
}

/* log_event's messages, by code: the image's texts. */
static char* const records_log_events[] = {
    log_text_log_cleared,
    log_text_power_on,
    log_text_re_boot,
    log_text_survey_mode_started,
    log_text_position_hold_mode_started,
    log_text_ext_lock_started,
    log_text_gps_lock_started,
    log_text_holdover_started_manual,
    log_text_holdover_started_ext,
    log_text_holdover_started_invalid_ext_1pps,
    log_text_holdover_started_gps,
    log_text_holdover_started_invalid_gps_1pps,
    log_text_holdover_started_not_tracking_gps,
    log_text_holdover_started_gps_raim_alarm,
    log_text_holdover_started_gps_alarm,
    log_text_holdover_started_hw_error,
    log_text_holdover_started_ti_error,
    log_text_holdover_started_ti_limit_exceeded,
    log_text_holdover_started_temporary,
    log_text_holdover_started_selecting_1pps,
    log_text_holdover_started,
    log_text_output_specifications_exceeded,
    log_text_hardware_failure,
    log_text_self_test_failed,
    log_text_eeprom_save_failed,
    log_text_clk_do_out_of_event_buffers,
    log_text_system_preset,
};

/* Logs one of log_event's messages by its code (0x307da). */
int32_t log_event(log_event_code code) {
  /* The result for a code it has no message for. */
  static const uint8_t LOG_EVENT_UNKNOWN = 0xfd;

  if (code >= sizeof records_log_events / sizeof records_log_events[0]) {
    return LOG_EVENT_UNKNOWN;
  }
  return log_write(records_log_events[code]);
}

/* Adds an entry, its format, arguments, date and time, to the event log
 * and writes its page, moving to the next page after its last entry
 * (0x30a7a). */
uint32_t log_append(char* format, int32_t argument_1, int32_t argument_2) {
  uint32_t status;

  if (!log_full) {
    log_cursor->format = format;
    log_cursor->argument_1 = argument_1;
    log_cursor->argument_2 = argument_2;
    /* log_entry's time is a time_of_day, which smartclock.h does not say. */
    get_date_time(&log_cursor->date, (time_of_day*)&log_cursor->time);
    status = log_flush();
    if (log_cursor == &log_write_page.entries[RECORDS_LOG_PAGE_ENTRIES - 1]) {
      log_full = ++log_write_page_number > LOG_PAGES - 1;
      log_cursor = log_write_page.entries;
      log_page_clear(&log_write_page);
    } else {
      log_write_page_open = 1;
      log_cursor++;
    }
    log_entries++;
    if (log_entries > LOG_ENTRIES_REPORTED) {
      status_happening(STATUS_LOG_ALMOST_FULL_SET);
    }
  } else {
    status = RECORDS_LOG_FULL;
  }
  return status;
}

/* "Log status: ...", the event log's (reset_causes false) or the
 * reset-cause log's entries, into text (0x2a386). */
void log_status(char* text, int32_t unread, char reset_causes) {
  uint8_t event_log_full = 0;
  uint8_t reset_log_full = 0;
  int16_t count = !reset_causes ? log_entry_total(&event_log_full)
                                : log_count(&reset_log_full);

  if (event_log_full || reset_log_full) {
    sprintf(text, "Log status: Full");
    return;
  }
  switch (count) {
    case -1:
      /* The image falls through, so that "Empty" replaces it. */
      sprintf(text, "Log status: Error");
      /* fall through */
    case 0:
      sprintf(text, "Log status: Empty");
      break;
    case 1:
      sprintf(text, "Log status: One entry");
      break;
    default:
      sprintf(text, "Log status: %-3d entries", count);
      break;
  }
}

/* 1 when a reset-cause record's checksum holds (0x31e2c). */
uint8_t reset_record_valid(uint8_t index) {
  reset_record* record = &eeprom_reset_records[index];
  uint8_t valid;

  if (reset_record_checksum(record) == record->checksum) {
    valid = 1;
  } else {
    valid = 0;
  }
  return valid;
}

/* Clears the reset-cause log, zeroing each valid record's checksum, and
 * logs "Log cleared" when every write took; 1 when one failed (0x31e62). */
int32_t log_clear(void) {
  int32_t failed = 0;
  char zero_checksum[sizeof eeprom_reset_records[0].checksum];

  zero_checksum[0] = 0;
  zero_checksum[1] = 0;
  for (int32_t i = 0; i < RECORDS_RESET_RECORDS; i++) {
    if (reset_record_valid(i) &&
        !eeprom_write((char*)&eeprom_reset_records[i].checksum, zero_checksum,
                      sizeof zero_checksum)) {
      failed = 1;
    }
  }
  log_entry_count = 0;
  if (!failed) {
    uint32_t date;
    time_of_day time;
    get_date_time(&date, &time);
    reset_record_write(date, time, "Log cleared");
  }
  return failed;
}

/* Reset-cause log entry number (from 1, clamped to 1 to 32): its text and
 * a "Log NNN:YYYYMMDD.HH:MM:SS" heading, either pointer 0 for none; 1
 * when the number was clamped or the entry is unused (0x31f40). */
uint32_t log_entry_text(int32_t number, char* text, char* heading) {
  /* The text each reset-cause record keeps. */
  static const int32_t RESET_TEXT_SIZE =
      (int32_t)sizeof eeprom_reset_records[0].text;
  uint32_t clamped = 0;

  number--; /* from 0, as the records are */
  if (number >= RECORDS_RESET_RECORDS) {
    number = RECORDS_RESET_RECORDS - 1;
    clamped = 1;
  } else if (number < 0) {
    number = 0;
    clamped = 1;
  }
  if (reset_record_valid(number)) {
    reset_record* record = &eeprom_reset_records[number];

    if (text != 0) {
      strncpy(text, record->text, RESET_TEXT_SIZE);
      text[RESET_TEXT_SIZE - 1] = '\0';
    }
    if (heading != 0) {
      clock_long date = {.bits = record->date};
      time_of_day time = record->time;
      records_log_heading(heading, number + 1, date.date, time);
    }
  } else {
    clamped = 1;
    records_log_unused(text, heading, number + 1);
  }
  return clamped;
}

/* Writes the next reset-cause record, its date, time and text, unless the
 * log is full; 0 when written (0x3203c).  The
 * image also clears the byte past the record (0x32078): the top one of
 * the frame pointer it saved, always 0. */
uint32_t reset_record_write(uint32_t date, time_of_day time, char* text) {
  uint32_t failed = 0;
  uint8_t full;
  uint8_t index = (uint8_t)log_count(&full);

  if (!full) {
    /* Even, since gcc writes its words and longs as such, misaligned at an
     * odd address (MC68331UM, 4.4.4): smartclock.h packs it, and beside
     * full it lies at one. */
    reset_record __attribute__((aligned(2))) record;
    record.date = date;
    record.time = time;
    strncpy(record.text, text, sizeof record.text);
    record.checksum = reset_record_checksum(&record);
    record.sequence = eeprom_reset_records[index].sequence + 1;
    if (eeprom_write((char*)&eeprom_reset_records[index], (char*)&record,
                     sizeof record)) {
      log_entry_count++;
    } else {
      failed = 1;
    }
  } else {
    failed = 1;
  }
  return failed;
}

/* Logs why the last reset happened, with the time: the exception, the
 * fatal message, or, with neither and the watchdog's grace run out,
 * the watchdog counts; then clears both. */
void log_reset_cause(void) {
  char text[MONITORS_CRASH_MESSAGE_SIZE];
  uint32_t date;
  time_of_day time;

  reset_record_count();
  get_date_time(&date, &time);
  text[0] = 0;
  if (last_exception.pending) {
    if ((last_exception.vector & CPU_VECTOR_FORMAT_MASK) == 0) {
      sprintf(text, "Exception: %s, vector %04X, PC = %08X, SR = %04X",
              last_exception.name, last_exception.vector, last_exception.pc,
              last_exception.sr);
    } else {
      sprintf(text,
              "Exception: %s, vector %04X, PC = %08X, SR = %04X, addr = %08X",
              last_exception.name, last_exception.vector, last_exception.pc,
              last_exception.sr, last_exception.address);
    }
    reset_record_write(date, time, text);
  }
  if (crash_message[0] != 0) {
    strncpy(text, crash_message, MONITORS_CRASH_MESSAGE_SIZE);
    text[MONITORS_CRASH_MESSAGE_SIZE - 1] = 0;
    reset_record_write(date, time, text);
  }
  if (watchdog_countdown == 0 && crash_message[0] == 0 &&
      !last_exception.pending) {
    sprintf(text, "Watchdog timeout: clk %1d gps %4d mon %4d pll %1d spl %1d",
            watchdog_clock, watchdog_gps, watchdog_monitor, watchdog_pll,
            watchdog_spool);
    reset_record_write(date, time, text);
  }
  last_exception.pending = 0;
  crash_message[0] = 0;
}

/* The first entry of a page with no format, or 0. */
log_entry* log_page_free_entry(log_page* page) {
  for (log_entry* entry = page->entries;
       entry < page->entries + RECORDS_LOG_PAGE_ENTRIES; entry++) {
    if (entry->format == 0) {
      return entry;
    }
  }
  return 0;
}

/* Writes the page being filled, and copies it to log_page_buffer when that
 * holds the same page. */
uint32_t log_flush(void) {
  log_write_page_open = 0;
  if (log_page_number == log_write_page_number) {
    memcpy(&log_page_buffer, &log_write_page, sizeof log_page_buffer);
  }

  uint8_t status = log_page_write(log_write_page_number, &log_write_page);
  return status;
}
