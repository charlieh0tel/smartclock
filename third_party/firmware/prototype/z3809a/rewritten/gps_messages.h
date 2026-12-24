/* What gps_messages.c reads and calls: the Oncore message table and the
 * routines beside it, at the Z3809A's addresses. */

#ifndef GPS_MESSAGES_H
#define GPS_MESSAGES_H

#include <stddef.h>
#include <stdint.h>

/* The codes of a field program, a signed byte each; a positive one copies
 * as many bytes, and one from GROUP_FIRST to -1 starts a group done as many
 * times as it is below 0.  The 3543 has two more, a sign and a zero. */
enum oncore_field {
  ONCORE_FIELD_END = -128,
  ONCORE_FIELD_GROUP_END = -127,
  ONCORE_FIELD_SKIP_SOURCE = -126,
  ONCORE_FIELD_SKIP_ZERO = -125,
  ONCORE_FIELD_GROUP_FIRST = -63,
  ONCORE_FIELD_SKIP_DESTINATION = 0,
};

/* How a response is matched to the request sent. */
typedef enum __attribute__((packed)) oncore_match_kind {
  ONCORE_MATCH_ANY = 0,
  ONCORE_MATCH_ECHO = 1,
  ONCORE_MATCH_GMT_OFFSET = 2,
  ONCORE_MATCH_HEIGHT = 3,
  ONCORE_MATCH_HOLD_POSITION = 4,
  ONCORE_MATCH_FIX_MODE = 5,
  ONCORE_MATCH_SAME = 6,
  ONCORE_MATCH_USER_DATUM = 7, /* the last; the 3543 has more */
} oncore_match_kind;

/* Which way a message goes. */
typedef enum __attribute__((packed)) oncore_message_kind {
  ONCORE_KIND_SENT = 1,
  ONCORE_KIND_EXCHANGED = 3,
} oncore_message_kind;

/* A message's index in oncore_messages. */
typedef enum gps_request_code {
  GPS_REQUEST_MANUAL_SATELLITE_SELECT = 0x08, /* @@Ai */
  GPS_REQUEST_USER_DATUM = 0x0f,              /* @@Ap */
  GPS_REQUEST_POSITION_STATUS = 0x1e,         /* @@Ba */
} gps_request_code;

/* Whether a request's arguments are sent or asked for. */
typedef enum gps_argument_mode {
  GPS_ARGUMENTS_SET = 0,
  GPS_ARGUMENTS_QUERY = 1,
} gps_argument_mode;

typedef enum gps_match_result {
  GPS_MATCH_OTHER = 0,    /* another message */
  GPS_MATCH_DIFFERS = 1,  /* the message, with other values */
  GPS_MATCH_ANSWERED = 2, /* the request's answer */
} gps_match_result;

typedef uint8_t* oncore_encoder(const int32_t* arguments, uint8_t index,
                                uint8_t* out);

enum { ONCORE_ENCODERS = 4 };

/* A message's entry in the table, 56 bytes. */
typedef struct __attribute__((packed)) oncore_message_entry {
  const char* id;
  oncore_message_kind kind;
  uint8_t field_05;
  oncore_encoder* encoders[ONCORE_ENCODERS]; /* +0x06: to the first zero */
  const uint8_t* query;                      /* +0x16: 0xee for a zero byte */
  uint8_t timeout;
  uint8_t field_1b;
  uint16_t length;
  oncore_match_kind match_kind; /* +0x1e */
  uint8_t field_1f;
  void* decoders[6];
} oncore_message_entry;

_Static_assert(sizeof(oncore_message_entry) == 56, "oncore_messages' stride");
_Static_assert(offsetof(oncore_message_entry, query) == 0x16, "query");
_Static_assert(offsetof(oncore_message_entry, match_kind) == 0x1e, "kind");

extern const oncore_message_entry oncore_messages[]; /* 0x4ec4e */
extern uint8_t gps_status_rate;                      /* 0x100c95 */

uint8_t* long_array_get_byte(const int32_t* array, uint8_t index,
                             uint8_t* out);                      /* 0x4df10 */
uint8_t oncore_checksum(const uint8_t* from, const uint8_t* to); /* 0x4e6ee */
uint8_t bytes_equal_n(const uint8_t* a, int16_t a_length, const uint8_t* b,
                      int16_t b_length);                  /* 0x4e8e8 */
void bytes_to_long(const uint8_t* bytes, int32_t* value); /* 0x4dfdc */

const uint8_t* oncore_decode_fields(const uint8_t* source, uint8_t* destination,
                                    const int8_t* program);
int16_t gps_request_build(int16_t message, uint8_t mode,
                          const int32_t* arguments, uint8_t* out);
uint8_t gps_response_match(int16_t message, const uint8_t* sent, uint8_t length,
                           uint8_t mode, int16_t index, const uint8_t* response,
                           int16_t response_length);

#endif
