/* The descriptors of the 58501A prototype's settings, at 0x17bb8 to
 * 0x17f50, which the settings' server and the EEPROM's block share. */
#ifndef SETTINGS_58501A_H
#define SETTINGS_58501A_H
#include "firmware.h"

/* A descriptor's first byte. */
enum { SETTING_NUMBER = 1, SETTING_CHOICE = 2, SETTING_ACTION = 3 };
/* Its flags. */
enum { SETTING_TELL_GPS = 1, SETTING_SAVE = 2 };
/* A number's descriptor, 0x2a bytes, those of nv_numeric_fields. */
typedef struct __attribute__((packed)) number_setting {
  uint8_t type;
  int8_t last_index;
  int8_t width; /* its bits in the EEPROM's block, negative if signed */
  uint8_t unused;
  uint32_t* minimum;
  uint32_t* maximum;
  /* checks the value, clamping it, and returns what to store */
  uint32_t (*check)(uint32_t* value, int32_t index, uint32_t* minimum,
                    uint32_t* maximum, void* scale, int32_t source);
  void (*changed)(int32_t unset, int32_t index, int32_t source); /* +0x10 */
  uint32_t* value;                                               /* +0x14 */
  void (*done)(void);                                            /* +0x18 */
  uint16_t flags;                                                /* +0x1c */
  int8_t gps_code;                                               /* +0x1e */
  uint8_t unused_1f[5];
  uint8_t is_integer; /* +0x24: takes the request's integer, not its real */
  uint8_t unused_25;
  uint8_t* scale; /* +0x26: eight bytes an index */
} number_setting;

/* A choice's, 0x18 bytes, those of nv_choice_fields. */
typedef struct __attribute__((packed)) choice_setting {
  uint8_t type;
  int8_t last_index;
  int8_t width;
  int8_t maximum;
  void (*changed)(void);                       /* +0x04 */
  int8_t* value;                               /* +0x08 */
  void (*done)(int32_t index, int32_t source); /* +0x0c */
  uint16_t flags;                              /* +0x10 */
  int8_t gps_code;                             /* +0x12 */
  uint8_t unused[5];
} choice_setting;

#endif
