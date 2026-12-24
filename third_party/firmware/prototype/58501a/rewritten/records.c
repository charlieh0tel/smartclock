/* The 58501A prototype's identification and lifetime records in the
 * EEPROM, 0x15df4 to 0x1606a and 0x17796 to 0x178b6. */
#include "firmware.h"

extern identification_record_58501a eeprom_identification; /* 0x400020 */
extern uint8_t eeprom_lifetime[0x40];                      /* 0x400040 */
extern lifetime_58501a lifetime;
extern klok_entry* lifetime_event;

enum { EVENT_LIFETIME = 2, SIX_HOURS = 6 << 16, TIME_BITS = 0xffffff };

extern klok_entry* klok_find(int16_t event_class);
extern int32_t klok_cancel(klok_entry* entry);
extern klok_entry* clk_do(klok_entry* entry);
extern void datetime_add(packed_datetime* change, packed_datetime* value);

enum { LIFETIME_BYTES = 0x3e, LIFETIME_FIRST_DATE = 0x07ca0101 };

static inline uint8_t sum_of(const uint8_t* bytes, uint32_t length) {
  uint8_t sum = 0;
  for (uint32_t i = 0; i < length; i++) {
    sum += bytes[i];
  }
  return sum;
}

/* 0x15df4 */
uint8_t byte_sum(const uint8_t* bytes, uint32_t length) {
  return sum_of(bytes, length);
}

static uint16_t sum_and_complement(uint8_t sum) {
  return sum << 8 | (uint8_t)~sum;
}

/* 0x15eba */
uint16_t lifetime_checksum(const uint8_t* record) {
  return sum_and_complement(sum_of(record + 2, LIFETIME_BYTES));
}

/* 0x15ee6: whether the record is good; the count is 0 and the date
 * 1994-01-01 otherwise. */
uint8_t lifetime_load(void) {
  uint16_t checksum = lifetime_checksum(eeprom_lifetime);
  uint8_t good = checksum == *(volatile uint16_t*)eeprom_lifetime;
  if (good) {
    lifetime.date = *(uint32_t*)(eeprom_lifetime + 2);
    lifetime.count = *(uint32_t*)(eeprom_lifetime + 6);
  } else {
    lifetime.date = LIFETIME_FIRST_DATE;
    lifetime.count = 0;
  }
  return good;
}

/* 0x15f26: writes the record where it differs. */
uint8_t lifetime_record_write(void) {
  uint8_t record[0x40] __attribute__((aligned(2)));
  if (*(uint32_t*)(eeprom_lifetime + 6) == lifetime.count &&
      *(uint32_t*)(eeprom_lifetime + 2) == lifetime.date) {
    return 1;
  }
  memset(record, 0xff, sizeof record);
  *(uint32_t*)(record + 6) = lifetime.count;
  *(uint32_t*)(record + 2) = lifetime.date;
  *(uint16_t*)record = lifetime_checksum(record);
  return eeprom_write(eeprom_lifetime, record, sizeof record);
}

/* 0x15f96: the date is the last 1PPS's where the clock is not set, and
 * 1994-01-01 where it is: the image's test is the wrong way round. */
void lifetime_event_run(void) {
  lifetime.date = pps_last.error != 0 ? pps_last.date : LIFETIME_FIRST_DATE;
  lifetime.count++;
  lifetime_record_write();
}

/* 0x15fbe: the clock has been set to a date: it is counted if it is not
 * the record's, and lifetime_event_run is queued for each six hours from
 * then, in place of what was queued. */
void lifetime_update(uint32_t date) {
  klok_entry event = {.event_class = EVENT_LIFETIME};
  if (lifetime.date != date) {
    lifetime.date = date;
    lifetime.count++;
    lifetime_record_write();
  }
  klok_entry* queued = klok_find(EVENT_LIFETIME);
  if (queued != 0 && klok_cancel(queued) != 0) {
    task_dmessage("Error in deleting old lifetime event\r\n");
  }
  psos_get_time(&event.date, &event.time, 0);
  event.time &= TIME_BITS;
  event.period_time = SIX_HOURS;
  datetime_add((packed_datetime*)&event.period_time,
               (packed_datetime*)&event.time);
  event.function = (spoo_function*)lifetime_event_run;
  lifetime_event = clk_do(&event);
}

/* 0x17796 */
uint16_t identification_checksum(const identification_record_58501a* record) {
  const uint8_t* bytes = (const uint8_t*)&record->unit;
  uint8_t sum = 0;
  for (int i = 0; i < (int)sizeof record->unit; i++) {
    sum += bytes[i];
  }
  return sum_and_complement(sum);
}

static void copy_text(char* to, const char* from) {
  while ((*to++ = *from++) != 0) {
  }
}

static int same_text(const char* a, const char* b) {
  for (; *a != 0 || *b != 0; a++, b++) {
    if (*a != *b) {
      return 0;
    }
  }
  return 1;
}

/* 0x177c2: the unit's model and serial number, as *IDN? gives them:
 * "58501A" and "0" without a good record, as this unit's EEPROM has
 * none.  Whether there was one. */
uint8_t identification_load(void) {
  if (identification_checksum(&eeprom_identification) !=
      eeprom_identification.checksum) {
    copy_text(unit.model, "58501A");
    copy_text(unit.serial, "0");
    return 0;
  }
  copy_text(unit.model, eeprom_identification.unit.model);
  copy_text(unit.serial, eeprom_identification.unit.serial);
  return 1;
}

/* 0x17822: writes the record where it differs; nothing in the image
 * calls it. */
uint8_t identification_save(void) {
  identification_record_58501a record;
  if (same_text(eeprom_identification.unit.model, unit.model) &&
      same_text(eeprom_identification.unit.serial, unit.serial)) {
    return 1;
  }
  memset(&record, 0xff, sizeof record);
  copy_text(record.unit.model, unit.model);
  copy_text(record.unit.serial, unit.serial);
  record.checksum = identification_checksum(&record);
  return eeprom_write(&eeprom_identification, &record, sizeof record);
}
