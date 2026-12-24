/* The 58501A prototype's settings in its EEPROM, 0x1724c to 0x17718: a
 * block of 64 bytes in each of two slots.  The production images' blocks
 * are longer and sum otherwise (docs/firmware/58501a.md, "The
 * configuration block"). */
#include "settings.h"

enum { NV_TAG = 0x5313, NV_BYTES = 64, NV_SUMMED_FROM = 8, NV_SLOTS = 2 };
enum { NV_WORDS = 12, WORD_BITS = 32, REVISION_BYTES = 8 };
enum { NUMBERS = 8, CHOICES = 6 };
enum { ERASED_BYTE = 0xff };
#define ERASED 0xffffffffu

typedef struct __attribute__((packed, aligned(2))) nv_block {
  uint16_t tag;
  uint16_t checksum;
  uint32_t sequence; /* the slot's last, plus one */
  char revision[REVISION_BYTES];
  uint32_t words[NV_WORDS]; /* the fields, the first at the top bit */
} nv_block;

extern nv_block nv_records[NV_SLOTS]; /* the EEPROM's, 0x400080 */
extern uint8_t nv_slot;
extern const number_setting* const nv_numeric_fields[NUMBERS];
extern const choice_setting* const nv_choice_fields[CHOICES];
extern const uint32_t low_bit_masks[WORD_BITS + 1];
extern const char revision_text[];
extern const nv_settings_58501a nv_settings_defaults;
extern uint8_t kernel_running;
extern uint16_t eeprom_failure;
extern int16_t nv_numeric_bytes_loaded, nv_bytes_loaded;

extern uint8_t eeprom_write_byte(volatile uint8_t* to, uint8_t byte);
extern uint32_t rotate_left(uint32_t value, uint8_t bits);
extern int32_t sign_extend_bits(uint32_t value, uint8_t bits);
extern int32_t abs(int32_t value);
extern char* strncpy(char* to, const char* from, uint32_t length);
extern int32_t strncmp(const char* a, const char* b, uint32_t length);
extern void task_debug_message(const char* text);

/* 0x1724c: refuses a slot, by its tag's first byte. */
void nv_slot_erase(uint8_t slot) {
  nv_block* block = &nv_records[slot];
  if (block->tag == NV_TAG) {
    eeprom_write_byte((uint8_t*)block, ERASED_BYTE);
  }
}

/* 0x17324: its low 16 bits are the block's. */
uint32_t nv_checksum(const uint8_t* block) {
  uint32_t sum = 0;
  for (uint32_t i = NV_SUMMED_FROM; i < NV_BYTES; i++) {
    sum += block[i];
  }
  return sum;
}

/* 0x1754a: 0 if the slot is this firmware's and whole. */
uint8_t nv_slot_valid(void) {
  const nv_block* block = &nv_records[nv_slot];
  return block->tag != NV_TAG ||
         (uint16_t)nv_checksum((const uint8_t*)block) != block->checksum ||
         strncmp(block->revision, revision_text, REVISION_BYTES) != 0;
}

/* The word being filled or emptied, and the bits of it done with. */
typedef struct packing {
  uint32_t* next;
  uint32_t word;
  uint8_t bits;
} packing;

/* Ends a word, its free bits the low ones, 0. */
static void word_end(packing* pack) {
  while (pack->bits < WORD_BITS) {
    pack->word <<= 1;
    pack->bits++;
  }
  *pack->next++ = pack->word;
  pack->bits = 0;
  pack->word = 0;
}

static void field_pack(packing* pack, uint32_t value, uint8_t width) {
  if (pack->bits + width > WORD_BITS) {
    word_end(pack);
  }
  pack->bits += width;
  if (width == WORD_BITS) {
    pack->word = value;
  } else {
    pack->word = pack->word << width | (value & low_bit_masks[width]);
  }
}

/* 0x1734a: writes the settings over the slot in use, so that a loss of
 * power while it does leaves no good block: the other slot was refused
 * when this one was taken.  Whether the EEPROM took it. */
uint8_t nv_save(void) {
  nv_block block;
  packing pack = {block.words, 0, 0};
  block.tag = NV_TAG;
  block.sequence = nv_records[nv_slot].sequence + 1;
  strncpy(block.revision, revision_text, REVISION_BYTES);
  for (uint32_t i = 0; i < NUMBERS; i++) {
    const number_setting* setting = nv_numeric_fields[i];
    uint8_t width = abs(setting->width);
    for (int8_t j = 0; j <= setting->last_index; j++) {
      field_pack(&pack, setting->value[j], width);
    }
  }
  for (uint32_t i = 0; i < CHOICES; i++) {
    const choice_setting* setting = nv_choice_fields[i];
    uint8_t width = abs(setting->width);
    for (int8_t j = 0; j <= setting->last_index; j++) {
      field_pack(&pack, setting->value[j], width);
    }
  }
  if (pack.bits != 0) {
    word_end(&pack);
  }
  uint32_t* end = block.words + NV_WORDS;
  if (pack.next >= end && kernel_running != 0) {
    task_debug_message("Warning: Entire nv register is being used\r\n");
  }
  while (pack.next < end) {
    *pack.next++ = ERASED;
  }
  block.checksum = nv_checksum((const uint8_t*)&block);
  if (kernel_running != 0) {
    return eeprom_write(&nv_records[nv_slot], &block, NV_BYTES);
  }
  uint8_t* to = (uint8_t*)&nv_records[nv_slot];
  const uint8_t* from = (const uint8_t*)&block;
  uint8_t written = 1;
  for (int32_t i = 0; written != 0 && i < NV_BYTES; i++) {
    written = eeprom_write_byte(to++, *from++);
  }
  return written;
}

static uint32_t field_unpack(packing* pack, uint8_t width) {
  if (pack->bits + width > WORD_BITS) {
    pack->bits = 0;
    pack->word = *pack->next++;
  }
  pack->bits += width;
  if (width == WORD_BITS) {
    return pack->word;
  }
  pack->word = rotate_left(pack->word, width);
  return pack->word & low_bit_masks[width];
}

/* 0x1759a: the settings from the slot in use, unless it is refused. */
uint8_t nv_load_slot(void) {
  nv_block block;
  if (nv_slot_valid() != 0) {
    return 0;
  }
  boot_memcpy(&block, &nv_records[nv_slot], NV_BYTES);
  packing pack = {block.words, 0, 0};
  pack.word = *pack.next++;
  for (uint32_t i = 0; i < NUMBERS; i++) {
    const number_setting* setting = nv_numeric_fields[i];
    uint8_t width = abs(setting->width);
    for (int8_t j = 0; j <= setting->last_index; j++) {
      uint32_t value = field_unpack(&pack, width);
      if (width != WORD_BITS && setting->width < 0) {
        value = sign_extend_bits(value, width);
      }
      setting->value[j] = value;
    }
  }
  nv_numeric_bytes_loaded = (uint8_t*)pack.next - (uint8_t*)block.words;
  for (uint32_t i = 0; i < CHOICES; i++) {
    const choice_setting* setting = nv_choice_fields[i];
    uint8_t width = abs(setting->width);
    for (int8_t j = 0; j <= setting->last_index; j++) {
      setting->value[j] = field_unpack(&pack, width);
    }
  }
  nv_bytes_loaded = (uint8_t*)pack.next - (uint8_t*)block.words;
  return 1;
}

/* 0x17284: slot 0's settings, or slot 1's, slot 0 then being refused; or
 * the defaults, written over the older of the two.  eeprom_failure is
 * then set, and root_task erases the log and the reset records too. */
void nv_restore(void) {
  eeprom_failure = 0;
  nv_slot = 0;
  if (nv_load_slot() != 0) {
    return;
  }
  nv_slot = 1;
  if (nv_load_slot() != 0) {
    nv_slot_erase(0);
    return;
  }
  eeprom_failure = 1;
  boot_memcpy(&nv_settings, &nv_settings_defaults, sizeof nv_settings);
  if (nv_records[0].sequence == ERASED ||
      (nv_records[1].sequence >= nv_records[0].sequence &&
       nv_records[1].sequence != ERASED)) {
    nv_slot = 0;
    nv_slot_erase(1);
  } else {
    nv_slot = 1;
    nv_slot_erase(0);
  }
  nv_save();
}
