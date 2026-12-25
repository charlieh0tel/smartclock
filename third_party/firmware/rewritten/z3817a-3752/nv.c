/* From the Z3815A 4010's rewritten/nv.c, the Z3817A 3752's own beside
 * common/'s: of its functions, those the Z3817A's code carries identical or
 * relocated, or changed only in the addresses and strings they take:
 * nv_save, nv_load_slot and nv_clear_and_reset
 * (docs/records/firmware-z3817a-3752-waves.md, "The function check").  Its
 * comments' addresses are the Z3817A's, but where they name another image.
 * Each keeps its generated prototype. */

/* Erases an NV register slot's tag, if it is not erased (0x435d0). */
void nv_slot_erase(uint8_t slot) {
  char* tag = nv_records[slot].tag;

  if ((uint8_t)*tag != RECORDS_ERASED) {
    eeprom_write_byte(tag, (char)RECORDS_ERASED);
  }
}

/* The sum and its complement of an NV register record's bytes from its
 * revision on (0x436da). */
uint16_t nv_checksum(nv_record* record) {
  uint8_t sum = 0;
  const uint8_t* bytes = (const uint8_t*)record->revision;

  for (uint32_t i = __builtin_offsetof(nv_record, revision); i < sizeof *record;
       i++) {
    sum += *bytes++;
  }
  return records_sum_and_complement(sum);
}

/* Nonzero when two NV register records, taken as longs, differ other than
 * in their sequence numbers (0x43708). */
bool nv_record_differs(int32_t* first, int32_t* second) {
  /* The tag and checksum, a long, and the sequence number, the next. */
  static const int32_t NV_AFTER_SEQUENCE = 2;
  static const int32_t NV_LONGS =
      (int32_t)(sizeof(nv_record) / sizeof(int32_t));
  const int32_t* one = first;
  const int32_t* end = one + NV_LONGS;
  const int32_t* other = second;

  if (*one != *other) {
    return true;
  }
  one += NV_AFTER_SEQUENCE;
  other += NV_AFTER_SEQUENCE;
  while (one < end) {
    if (*one++ != *other++) {
      return true;
    }
  }
  return false;
}

static const uint32_t RECORDS_ERASED_LONG = 0xffffffffu;

/* Loads the settings from slot 0, else slot 1; else takes their defaults,
 * nv_settings_defaults, sets nv_settings_defaulted, fails the EEPROM's
 * self-test when neither slot holds a record, saves the defaults to slot
 * 0 when it is erased or no newer than slot 1, else to slot 1, erasing
 * the other, and reports the configuration lost (0x4360e).  The 58503A
 * 3704's, whose defaults are its C's; this image copies its ROM's
 * (0x4366e to 0x43688). */
void nv_restore(void) {
  selftest.eeprom = 0;
  nv_settings_defaulted = 0;
  nv_slot = 0;
  if (nv_load_slot()) {
    return;
  }
  nv_slot = 1;
  if (nv_load_slot()) {
    nv_slot_erase(0);
    return;
  }

  nv_settings_defaulted = 1;
  if (!nv_records_valid()) {
    selftest.eeprom = SELFTEST_FAILED;
  }
  memcpy(&nv_settings, &nv_settings_defaults, sizeof nv_settings);
  uint32_t sequence_0 = (uint32_t)nv_records[0].sequence;
  uint32_t sequence_1 = (uint32_t)nv_records[1].sequence;
  if (sequence_0 == RECORDS_ERASED_LONG ||
      (sequence_0 <= sequence_1 && sequence_1 != RECORDS_ERASED_LONG)) {
    nv_slot = 0;
  } else {
    nv_slot = 1;
  }
  nv_slot_erase(1 - nv_slot);
  nv_save(REQUEST_SOURCE_STARTUP);
  status_report_from(STATUS_CONFIGURATION_LOST, REQUEST_SOURCE_STARTUP);
}

/* Whether either NV register slot holds the tag and a good checksum,
 * whatever its revision (0x439da). */
uint8_t nv_records_valid(void) {
  static const uint8_t LAST_SLOT = sizeof nv_records / sizeof nv_records[0] - 1;
  uint8_t valid = 0;

  for (uint8_t slot = 0; valid == 0 && slot <= LAST_SLOT; slot++) {
    nv_record* record = &nv_records[slot];

    if (strncmp(record->tag, (char*)RECORDS_TAG, sizeof record->tag) == 0 &&
        nv_checksum(record) == record->checksum) {
      valid = 1;
    }
  }
  return valid;
}

/* 0 when slot nv_slot holds the tag, a good checksum and this firmware's
 * revision, else 1 (0x4396c). */
uint8_t nv_slot_valid(void) {
  nv_record* record = &nv_records[nv_slot];

  uint8_t invalid;

  if (strncmp(record->tag, (char*)RECORDS_TAG, sizeof record->tag) != 0 ||
      nv_checksum(record) != record->checksum ||
      strncmp(record->revision, (char*)RECORDS_FIRMWARE_REVISION,
              sizeof record->revision) != 0) {
    invalid = 1;
  } else {
    invalid = 0;
  }
  return invalid;
}

/* Clears the NV settings, makes the battery-backed RAM's checksum good
 * with its restore flag clear, so that system_init does not restore it,
 * and restarts through trap #12 (docs/firmware/restart.md); the 58503A
 * 3704's over this image's preserved_region (0x4b1d2). */
void nv_clear_and_reset(void) {
  clear_nv();
  enter_supervisor_mode();
  preserved_region.restore = PRESERVED_REGION_DISCARD;
  preserved_region.checksum =
      record_checksum(&preserved_region, sizeof preserved_region);
  __m68k_trap(12);
}

/* Fills the long being packed with zero bits at the bottom and stores it. */
static void records_pack_flush(uint32_t** next, uint32_t* bits, uint8_t* used) {
  while (*used < CPU_LONG_BITS) {
    *bits <<= 1;
    (*used)++;
  }
  *(*next)++ = *bits;
}

/* The low n bits, n 0 to 32: the image's low_bit_masks (0x42172). */
static const uint32_t records_low_bit_masks[] = {
    0x0,        0x1,        0x3,        0x7,       0xf,       0x1f,
    0x3f,       0x7f,       0xff,       0x1ff,     0x3ff,     0x7ff,
    0xfff,      0x1fff,     0x3fff,     0x7fff,    0xffff,    0x1ffff,
    0x3ffff,    0x7ffff,    0xfffff,    0x1fffff,  0x3fffff,  0x7fffff,
    0xffffff,   0x1ffffff,  0x3ffffff,  0x7ffffff, 0xfffffff, 0x1fffffff,
    0x3fffffff, 0x7fffffff, 0xffffffff,
};

/* A value's bits in the NV register, from a descriptor's widths. */
static uint8_t records_nv_width(const int8_t* widths, int32_t index) {
  return (uint8_t)abs(widths[index]);
}

/* The descriptors whose values the NV register keeps, in its order, are
 * the image's own nv_numeric_params and nv_setting_params, 23 and 19,
 * its loops' bounds (0x4381c, 0x43896), read in place. */
/* An NV record's longs before its packed settings: its tag, checksum,
 * sequence number and revision. */
static const uint32_t NV_HEAD_LONGS =
    __builtin_offsetof(nv_record, packed) / sizeof(uint32_t);

static const uint32_t RECORDS_NV_NUMERIC_PARAMS =
    (uint32_t)(sizeof nv_numeric_params / sizeof nv_numeric_params[0]);

static const uint32_t RECORDS_NV_SETTING_PARAMS =
    (uint32_t)(sizeof nv_setting_params / sizeof nv_setting_params[0]);

/* Packs the settings into an NV register record and writes it to slot
 * nv_slot when it differs; a memory error for the source when the write
 * fails (0x43734). */
char nv_save(request_source source) {
  nv_record record;
  char saved = 1;
  uint32_t* next = (uint32_t*)&record;
  uint32_t bits;
  uint8_t used;

  strncpy((char*)next, (char*)RECORDS_TAG, sizeof record.tag);
  next++;
  *next++ = nv_records[nv_slot].sequence + 1;
  strncpy((char*)next, (char*)RECORDS_FIRMWARE_REVISION,
          sizeof record.revision);
  next += sizeof record.revision / sizeof *next;
  used = 0;
  bits = 0;
  for (int32_t i = 0; i < RECORDS_NV_NUMERIC_PARAMS; i++) {
    scpi_numeric_param* param = nv_numeric_params[i];

    for (int8_t v = 0; v <= (int8_t)param->last_index; v++) {
      const uint8_t width = records_nv_width(param->nv_widths, v);

      if ((uint8_t)(used + width) > CPU_LONG_BITS) {
        records_pack_flush(&next, &bits, &used);
        used = 0;
        bits = 0;
      }
      if (width == CPU_LONG_BITS) {
        used += width;
        bits = ((uint32_t*)param->value)[v];
      } else {
        used += width;
        bits <<= width;
        bits |= records_low_bit_masks[width] & ((uint32_t*)param->value)[v];
      }
    }
  }
  for (int32_t i = 0; i < RECORDS_NV_SETTING_PARAMS; i++) {
    scpi_setting_param* param = nv_setting_params[i];

    for (int8_t v = 0; v <= (int8_t)param->last_index; v++) {
      const uint8_t width = records_nv_width(param->nv_widths, v);

      if ((uint8_t)(used + width) > CPU_LONG_BITS) {
        records_pack_flush(&next, &bits, &used);
        used = 0;
        bits = 0;
      }
      used += width;
      bits <<= width;
      bits |= (int8_t)param->value[v] & records_low_bit_masks[width];
    }
  }
  if (used != 0) {
    records_pack_flush(&next, &bits, &used);
  }
  if (next >= (uint32_t*)(&record + 1) && kernel_running) {
    task_debug_message("Warning: Entire nv register is being used\r\n");
  }
  while (next < (uint32_t*)(&record + 1)) {
    *next++ = RECORDS_ERASED_LONG;
  }
  record.checksum = nv_checksum(&record);

  /* nv_record_differs takes the records as longs. */
  if (!nv_record_differs((int32_t*)&nv_records[nv_slot], (int32_t*)&record)) {
    saved = 1;
  } else {
    saved = eeprom_write((char*)&nv_records[nv_slot], (char*)&record,
                         sizeof record);
  }
  if (!saved) {
    if (kernel_running) {
      log_event(LOG_EEPROM_SAVE_FAILED);
    }
    status_report_from(STATUS_MEMORY_ERROR, source);
  }
  return saved;
}

/* Loads the settings from slot nv_slot when its record is good; 1 when it
 * is (0x43a38). */
bool nv_load_slot(void) {
  nv_record record;
  uint32_t* next;
  uint32_t* packed;
  uint32_t bits;
  int32_t i;
  uint8_t used;

  if (nv_slot_valid() != 0) {
    return false;
  }
  next = (uint32_t*)&record;
  memcpy(next, &nv_records[nv_slot], sizeof record);
  next += NV_HEAD_LONGS;
  packed = next;
  used = 0;
  bits = *next++;
  for (i = 0; i < RECORDS_NV_NUMERIC_PARAMS; i++) {
    scpi_numeric_param* param = nv_numeric_params[i];

    for (int8_t v = 0; v <= (int8_t)param->last_index; v++) {
      const uint8_t width = records_nv_width(param->nv_widths, v);

      if ((uint8_t)(used + width) > CPU_LONG_BITS) {
        used = 0;
        bits = *next++;
      }
      if (width == CPU_LONG_BITS) {
        used += width;
        ((uint32_t*)param->value)[v] = bits;
      } else {
        used += width;
        bits = rotate_left(bits, width);
        if (param->nv_widths[v] < 0) {
          ((uint32_t*)param->value)[v] =
              sign_extend_bits(bits & records_low_bit_masks[width], width);
        } else {
          ((uint32_t*)param->value)[v] = bits & records_low_bit_masks[width];
        }
      }
    }
  }
  nv_numeric_bytes_loaded = (char*)next - (char*)packed;
  for (i = 0; i < RECORDS_NV_SETTING_PARAMS; i++) {
    scpi_setting_param* param = nv_setting_params[i];

    for (int8_t v = 0; v <= (int8_t)param->last_index; v++) {
      const uint8_t width = records_nv_width(param->nv_widths, v);

      if ((uint8_t)(used + width) > CPU_LONG_BITS) {
        bits = *next++;
        used = 0;
      }
      used += width;
      bits = rotate_left(bits, width);
      param->value[v] = bits & records_low_bit_masks[width];
    }
  }
  nv_bytes_loaded = (char*)next - (char*)packed;
  return true;
}
