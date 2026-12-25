/* From the 58503B 1.01.04's rewritten/nv.c and the Z3815A 4010's
 * rewritten/nv.c, the Z3805A 1.01.03's own beside common/'s: of its
 * functions, those the Z3805A 1.01.03's code carries identical or
 * relocated (docs/records/firmware-z3805a-1.01.03-waves.md, "The link list").
 * Its comments' addresses are the Z3805A 1.01.03's, but where they name another
 * image.  Each keeps its generated prototype. */

/* The sum and its complement of an NV register record's bytes from its
 * revision on (0x347c8). */
uint16_t nv_checksum(nv_record* record) {
  return records_sum_and_complement(records_byte_sum(
      (const uint8_t*)record->revision,
      sizeof *record - __builtin_offsetof(nv_record, revision)));
}

/* Nonzero when two NV register records, taken as longs, differ other than
 * in their sequence numbers (0x347f6). */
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

/* Erases an NV register slot's tag, if it is not erased (0x346be). */
void nv_slot_erase(uint8_t slot) {
  if ((uint8_t)nv_records[slot].tag[0] != RECORDS_ERASED) {
    eeprom_write_byte(nv_records[slot].tag, (char)RECORDS_ERASED);
  }
}

/* 0 when slot nv_slot holds the tag, a good checksum and this firmware's
 * revision, else 1 (0x34a5a). */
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

/* Whether either NV register slot holds the tag and a good checksum,
 * whatever its revision (0x34ac8). */
uint8_t nv_records_valid(void) {
  static const uint8_t SLOTS = sizeof nv_records / sizeof nv_records[0];
  uint8_t valid = 0;

  for (uint8_t slot = 0; valid == 0 && slot < SLOTS; slot++) {
    nv_record* record = &nv_records[slot];

    if (strncmp(record->tag, (char*)RECORDS_TAG, sizeof record->tag) == 0 &&
        nv_checksum(record) == record->checksum) {
      valid = 1;
    }
  }
  return valid;
}

/* Clears the NV settings, makes the battery-backed RAM's checksum good
 * with its restore flag clear, so that system_init does not restore it,
 * and restarts through trap #12 (docs/firmware/restart.md); the Z3817A
 * 3752's over this image's preserved_region (0x46730). */
void nv_clear_and_reset(void) {
  clear_nv();
  enter_supervisor_mode();
  preserved_region.restore = PRESERVED_REGION_DISCARD;
  preserved_region.checksum =
      record_checksum(&preserved_region, sizeof preserved_region);
  __m68k_trap(12);
}

static const uint32_t RECORDS_ERASED_LONG = 0xffffffffu;

/* Loads the settings from slot 0, else slot 1; else takes their defaults,
 * nv_settings_defaults, sets nv_settings_defaulted, fails the EEPROM's
 * self-test when neither slot holds a record, saves the defaults to slot
 * 0 when it is erased or no newer than slot 1, else to slot 1, erasing
 * the other, and reports the configuration lost (0x346fc).  The 58503A
 * 3704's, whose defaults are its C's; this image copies its ROM's
 * (0x3475c to 0x34776). */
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

/* The NV register's settings, packed into longs most significant bit
 * first; a value that would cross a long's end starts the next. */
typedef struct records_bit_stream {
  uint32_t* next; /* the long to store or load next */
  uint32_t bits;  /* the long being filled or emptied */
  uint8_t used;   /* its bits filled or emptied */
} records_bit_stream;

/* Stores the long being filled, its bits moved to the top. */
static void records_pack_flush(records_bit_stream* stream) {
  if (stream->used > 0 && stream->used < CPU_LONG_BITS) {
    stream->bits <<= CPU_LONG_BITS - stream->used;
  }
  *stream->next++ = stream->bits;
  stream->bits = 0;
  stream->used = 0;
}

/* Packs a value's low bits, by low_bit_masks (0x348e8, 0x34970). */
static void records_pack(records_bit_stream* stream, uint32_t value,
                         uint8_t width) {
  if ((uint8_t)(width + stream->used) > CPU_LONG_BITS) {
    records_pack_flush(stream);
  }
  stream->bits = (width >= CPU_LONG_BITS ? 0 : stream->bits << width) |
                 (value & low_bit_masks[width]);
  stream->used += width;
}

/* Unpacks a value of so many bits.  For 32 the image takes the long as it
 * is; rotating it a whole turn is the same. */
static uint32_t records_unpack(records_bit_stream* stream, uint8_t width) {
  if ((uint8_t)(width + stream->used) > CPU_LONG_BITS) {
    stream->used = 0;
    stream->bits = *stream->next++;
  }
  stream->bits = rotate_left(stream->bits, width);
  stream->used += width;
  return stream->bits & low_bit_masks[width];
}

/* A value's bits in the NV register, from a descriptor's widths. */
static uint8_t records_nv_width(const int8_t* widths, int32_t index) {
  return (uint8_t)abs(widths[index]);
}

/* The descriptors whose values the NV register keeps, in its order, are
 * the image's own nv_numeric_params and nv_setting_params, 23 and 19,
 * its loops' bounds (0x3490a, 0x34984), read in place. */
static const uint32_t RECORDS_NV_NUMERIC_PARAMS =
    (uint32_t)(sizeof nv_numeric_params / sizeof nv_numeric_params[0]);

static const uint32_t RECORDS_NV_SETTING_PARAMS =
    (uint32_t)(sizeof nv_setting_params / sizeof nv_setting_params[0]);

/* Packs the settings into an NV register record and writes it to slot
 * nv_slot when it differs; a memory error for the source when the write
 * fails (0x34822). */
char nv_save(request_source source) {
  static const uint32_t NV_PACKED_LONGS =
      (uint32_t)(sizeof nv_records[0].packed / sizeof nv_records[0].packed[0]);
  nv_record record;
  records_bit_stream stream = {.next = record.packed};

  strncpy(record.tag, (char*)RECORDS_TAG, sizeof record.tag);
  record.sequence = nv_records[nv_slot].sequence + 1;
  strncpy(record.revision, (char*)RECORDS_FIRMWARE_REVISION,
          sizeof record.revision);
  for (uint32_t i = 0; i < RECORDS_NV_NUMERIC_PARAMS; i++) {
    scpi_numeric_param* param = nv_numeric_params[i];
    uint32_t* values = param->value;
    for (int32_t v = 0; v <= (int8_t)param->last_index; v++) {
      records_pack(&stream, values[v], records_nv_width(param->nv_widths, v));
    }
  }
  for (uint32_t i = 0; i < RECORDS_NV_SETTING_PARAMS; i++) {
    scpi_setting_param* param = nv_setting_params[i];
    for (int32_t v = 0; v <= (int8_t)param->last_index; v++) {
      records_pack(&stream, (uint32_t)(int8_t)param->value[v],
                   records_nv_width(param->nv_widths, v));
    }
  }
  if (stream.used != 0) {
    records_pack_flush(&stream);
  }

  uint32_t* end = record.packed + NV_PACKED_LONGS;
  if (stream.next >= end && kernel_running) {
    task_debug_message("Warning: Entire nv register is being used\r\n");
  }
  while (stream.next < end) {
    *stream.next++ = RECORDS_ERASED_LONG;
  }
  record.checksum = nv_checksum(&record);

  /* nv_record_differs takes the records as longs. */
  char saved = 1;
  if (nv_record_differs((int32_t*)&nv_records[nv_slot], (int32_t*)&record)) {
    saved = eeprom_write(nv_records[nv_slot].tag, record.tag, sizeof record);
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
 * is (0x34b26). */
bool nv_load_slot(void) {
  if (nv_slot_valid() != 0) {
    return false;
  }

  nv_record record;
  memcpy(&record, &nv_records[nv_slot], sizeof record);
  records_bit_stream stream = {.next = record.packed + 1,
                               .bits = record.packed[0]};

  for (uint32_t i = 0; i < RECORDS_NV_NUMERIC_PARAMS; i++) {
    scpi_numeric_param* param = nv_numeric_params[i];
    uint32_t* values = param->value;
    for (int32_t v = 0; v <= (int8_t)param->last_index; v++) {
      uint8_t width = records_nv_width(param->nv_widths, v);
      uint32_t value = records_unpack(&stream, width);
      values[v] =
          param->nv_widths[v] < 0 ? sign_extend_bits(value, width) : value;
    }
  }
  nv_numeric_bytes_loaded =
      (int16_t)((stream.next - record.packed) * sizeof *record.packed);
  for (uint32_t i = 0; i < RECORDS_NV_SETTING_PARAMS; i++) {
    scpi_setting_param* param = nv_setting_params[i];
    for (int32_t v = 0; v <= (int8_t)param->last_index; v++) {
      param->value[v] = (uint8_t)records_unpack(
          &stream, records_nv_width(param->nv_widths, v));
    }
  }
  nv_bytes_loaded =
      (int16_t)((stream.next - record.packed) * sizeof *record.packed);
  return true;
}
