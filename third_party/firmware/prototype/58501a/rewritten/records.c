/* The 58501A prototype's identification and lifetime records in the
 * EEPROM, 0x15df4 to 0x15f26 and 0x17796 to 0x178b6. */
#include "firmware.h"

extern identification_record_58501a eeprom_identification; /* 0x400020 */
extern uint8_t eeprom_lifetime[0x40];                      /* 0x400040 */
extern lifetime_state lifetime;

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
