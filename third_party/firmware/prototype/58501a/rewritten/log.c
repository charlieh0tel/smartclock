/* The 58501A prototype's event log and reset records, 0x166b4 to
 * 0x16b5a and 0x17924 to 0x17ab0, and the EEPROM's writers, 0x162ce and
 * 0x163d4.  They are the production images' but that entries are numbered
 * from 0, the log has 78 pages where theirs have 75 or fewer, dates are
 * written out, and nothing is reported to a status model. */
#include "firmware.h"

enum { LOG_PAGES = 78, PAGE_ENTRIES = 3, PAGE_BAD = 0xff, LOG_FULL = 1 };
enum { WRITE_FAILED = 1, RESET_RECORDS = 32 };
enum { EEPROM_PAGE = 64, WRITE_TRIES = 5, WRITE_POLLS = 5000 };

extern mutex log_mutex;
extern log_page log_write_page, log_page_buffer;
extern log_entry* log_cursor;
extern int16_t log_write_page_number, log_page_number, log_entries;
extern uint8_t log_full, log_write_page_open;
extern int16_t log_entry_count;
extern log_page eeprom_log[LOG_PAGES]; /* 0x400c80 */
extern reset_record eeprom_reset_records[RESET_RECORDS];
extern volatile uint8_t eeprom_writing;

typedef struct long_division {
  int32_t quotient;
  int32_t remainder;
} long_division;

extern uint32_t mutex_create(const char* name, mutex* lock);
extern uint32_t mutex_lock(mutex* lock);
extern uint32_t mutex_unlock(mutex* lock);
extern uint32_t log_page_read(uint8_t page, log_page* destination);
extern void log_page_clear(log_page* page);
extern log_entry* log_page_free_entry(log_page* page);
extern uint16_t log_page_checksum(log_page* page);
extern uint8_t log_flush(void);
extern uint8_t reset_record_valid(uint8_t number);
extern int32_t memcmp(const void* a, const void* b, uint32_t length);
extern uint8_t eeprom_lock(void);
extern void eeprom_unlock(void);
extern uint8_t eeprom_write_page(uint8_t* to, const uint8_t* from,
                                 uint16_t length);

/* 0x162ce: whether the byte was written, in five tries. */
uint8_t eeprom_write_byte(volatile uint8_t* to, uint8_t byte) {
  uint8_t written = 0;
  if (eeprom_lock() != 0) {
    return 0;
  }
  eeprom_writing = 1;
  for (int32_t tries = WRITE_TRIES; written == 0 && tries > 0; tries--) {
    *to = byte;
    for (int16_t polls = WRITE_POLLS; *to != byte && polls > 0; polls--) {
    }
    if (*to == byte) {
      written = 1;
    }
  }
  eeprom_writing = 0;
  eeprom_unlock();
  return written;
}

/* 0x163d4: a page of the part at a time. */
uint8_t eeprom_write(void* to, const void* from, uint32_t length) {
  uint8_t* at = to;
  const uint8_t* bytes = from;
  while ((int32_t)length > 0) {
    uint32_t chunk = EEPROM_PAGE - ((uint32_t)at & (EEPROM_PAGE - 1));
    if (length < chunk) {
      chunk = length;
    }
    if (eeprom_write_page(at, bytes, chunk) == 0) {
      return 0;
    }
    length -= chunk;
    at += chunk;
    bytes += chunk;
  }
  return 1;
}

/* 0x16522: writes a page whose entries have changed; 1 if that failed. */
uint32_t log_page_write(uint8_t page, log_page* source) {
  log_page* stored = &eeprom_log[page];
  if (memcmp(stored->entries, source->entries, sizeof source->entries) == 0) {
    return 0;
  }
  source->write_count = stored->write_count + 1;
  source->checksum = log_page_checksum(source);
  return eeprom_write(stored, source, sizeof *source) == 0 ? WRITE_FAILED : 0;
}

/* 0x166b4 */
void log_erase(void) {
  if (mutex_lock(&log_mutex) != 0) {
    return;
  }
  log_page_clear(&log_write_page);
  log_page_clear(&log_page_buffer);
  for (int32_t i = 0; i < LOG_PAGES; i++) {
    if ((uint8_t)log_page_write(i, &log_write_page) != 0) {
      break;
    }
  }
  log_write_page_number = 0;
  log_page_number = 0;
  log_cursor = log_write_page.entries;
  log_entries = 0;
  log_write_page_open = 0;
  log_full = 0;
  mutex_unlock(&log_mutex);
}

/* 0x16762: finds the page to write next, the first with room or a bad
 * checksum.  Of a full log it makes the count 237, three over: it adds a
 * page's entries to all 78 pages'. */
int32_t log_init(void) {
  uint32_t error = mutex_create("logr", &log_mutex);
  if (error != 0) {
    return error;
  }
  error = mutex_lock(&log_mutex);
  if (error != 0) {
    return error;
  }
  log_write_page_open = 0;
  log_entries = -1;
  log_page_number = log_entries;
  int32_t page = 0;
  do {
    error = log_page_read(page, &log_write_page);
    if (error == PAGE_BAD) {
      log_cursor = log_write_page.entries;
      break;
    }
    if (error != 0) {
      return error;
    }
    log_cursor = log_page_free_entry(&log_write_page);
    if (log_cursor != 0) {
      break;
    }
  } while (++page < LOG_PAGES);
  log_write_page_number = page;
  log_full = log_cursor == 0;
  log_entries = page * PAGE_ENTRIES;
  log_entries +=
      log_full != 0 ? PAGE_ENTRIES : log_cursor - log_write_page.entries;
  return mutex_unlock(&log_mutex);
}

/* 0x16840: entry number, from 0 and held to the log, its text and its
 * heading, either to nowhere where NULL. */
int32_t log_read(int32_t number, char* text, char* heading) {
  uint32_t error = mutex_lock(&log_mutex);
  if (error != 0) {
    return error;
  }
  int32_t page = number / PAGE_ENTRIES;
  int32_t entry = number % PAGE_ENTRIES;
  if (page >= LOG_PAGES) {
    page = LOG_PAGES - 1;
    entry = PAGE_ENTRIES - 1;
    number = LOG_PAGES * PAGE_ENTRIES - 1;
  }
  if (page < 0 || entry < 0) {
    page = 0;
    entry = 0;
    number = 0;
  }
  if (page == log_write_page_number && log_write_page_open != 0) {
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
  const log_entry* found = &log_page_buffer.entries[entry];
  if (status != 0 || found->format == 0) {
    if (text != 0) {
      text[0] = 0;
    }
    if (heading != 0) {
      sprintf(heading, "Log %03d is unused", number);
    }
  } else {
    if (text != 0) {
      sprintf(text, found->format, found->argument_1, found->argument_2);
    }
    if (heading != 0) {
      uint32_t date = found->date, time = found->time;
      sprintf(heading, "Log %03d of %02d/%02d/%04d %02d:%02d:%02d", number,
              date >> 8 & 0xff, date & 0xff, date >> 16, time >> 16 & 0xff,
              time >> 8 & 0xff, time & 0xff);
    }
  }
  mutex_unlock(&log_mutex);
  return 0;
}

/* 0x169ca: an entry keeps its format's address and two longs after it. */
int32_t log_write(const char* format, ...) {
  __builtin_va_list list;
  __builtin_va_start(list, format);
  int32_t first = __builtin_va_arg(list, int32_t);
  int32_t second = __builtin_va_arg(list, int32_t);
  __builtin_va_end(list);
  uint32_t error = mutex_lock(&log_mutex);
  if (error == 0) {
    log_append(format, first, second);
    error = mutex_unlock(&log_mutex);
  }
  return error;
}

/* 0x16a96 */
uint8_t log_append(const char* format, int32_t first, int32_t second) {
  if (log_full != 0) {
    return LOG_FULL;
  }
  log_cursor->format = (char*)format;
  log_cursor->argument_1 = first;
  log_cursor->argument_2 = second;
  psos_get_time(&log_cursor->date, &log_cursor->time, 0);
  uint8_t status = log_flush();
  if (log_cursor == &log_write_page.entries[PAGE_ENTRIES - 1]) {
    log_write_page_number++;
    log_full = log_write_page_number >= LOG_PAGES;
    log_cursor = log_write_page.entries;
    log_page_clear(&log_write_page);
  } else {
    log_write_page_open = 1;
    log_cursor++;
  }
  log_entries++;
  return status;
}

/* 0x17924: spoils the good reset records' checksums. */
void log_clear(void) {
  uint16_t none = 0;
  for (int32_t i = 0; i < RESET_RECORDS; i++) {
    if (reset_record_valid(i) != 0) {
      eeprom_write(&eeprom_reset_records[i].checksum, &none, sizeof none);
    }
  }
  log_entry_count = 0;
}

/* 0x179d8: reset record number, from 0, as log_read; 1 where the number
 * was held to them or the record is not good. */
uint32_t log_entry_text(int32_t number, char* text, char* heading) {
  uint32_t held = 0;
  if (number >= RESET_RECORDS) {
    number = RESET_RECORDS - 1;
    held = 1;
  } else if (number < 0) {
    number = 0;
    held = 1;
  }
  if (reset_record_valid(number) == 0) {
    if (text != 0) {
      text[0] = 0;
    }
    if (heading != 0) {
      sprintf(heading, "Log %03d is unused", number);
    }
    return 1;
  }
  const reset_record* record = &eeprom_reset_records[number];
  if (text != 0) {
    const char* from = record->text;
    while ((*text++ = *from++) != 0) {
    }
  }
  uint32_t date = record->date;
  uint32_t time = *(const uint32_t*)&record->time;
  if (heading != 0) {
    sprintf(heading, "Log %03d of %02d/%02d/%04d %02d:%02d:%02d", number,
            date >> 8 & 0xff, date & 0xff, date >> 16, time >> 16 & 0xff,
            time >> 8 & 0xff, time & 0xff);
  }
  return held;
}
