/* The Z3809A prototype's Oncore message routines that differ from the
 * Z3801A 3543's, written by hand from the image: a simpler field decoder, a
 * builder that asks no engine whether it has the message and pads no
 * @@Bn, and a matcher of fewer kinds.  Each is checked against the image's
 * by check_rewritten.py.  Addresses are the Z3809A's. */

#include "gps_messages.h"

#include <stdbool.h>

/* A message's first two bytes (0x4fc97). */
static const char MESSAGE_START[] = "@@";
/* A query form's stand-in for a zero byte, which would end it. */
static const uint8_t QUERY_ZERO = 0xee;

static uint8_t text_length(const char* text) {
  uint8_t length = 0;

  while (text[length]) {
    length++;
  }
  return length;
}

static uint8_t* text_append(uint8_t* to, const char* from) {
  while (*from) {
    *to++ = *from++;
  }
  return to;
}

/* Lays a message's fields out as a record by a program, and returns where
 * it stopped reading (0x4e078). */
const uint8_t* oncore_decode_fields(const uint8_t* source, uint8_t* destination,
                                    const int8_t* program) {
  const int8_t* group = program;
  const int8_t* op = program;
  int8_t repeats = 1;

  while (*op != ONCORE_FIELD_END) {
    if (*op == ONCORE_FIELD_GROUP_END && --repeats > 0) {
      op = group;
      continue;
    }
    if (*op > ONCORE_FIELD_SKIP_DESTINATION) {
      /* The count is read again for each byte, as the image does. */
      for (uint8_t i = 1; i <= *op; i++) {
        *destination++ = *source++;
      }
    } else if (*op == ONCORE_FIELD_SKIP_DESTINATION) {
      destination++;
    } else if (*op == ONCORE_FIELD_SKIP_ZERO) {
      source++;
      *destination++ = 0;
    } else if (*op == ONCORE_FIELD_SKIP_SOURCE) {
      source++;
    } else if (*op >= ONCORE_FIELD_GROUP_FIRST) {
      repeats = -*op;
      group = op + 1;
    }
    op++;
  }
  return source;
}

/* Builds a request in out, checksum and line end after it, and returns its
 * length; 0 for a message not sent or a query it has no form of
 * (0x4e704). */
int16_t gps_request_build(int16_t message, uint8_t mode,
                          const int32_t* arguments, uint8_t* out) {
  const oncore_message_entry* const entry = &oncore_messages[message];

  *out = 0;
  if (entry->kind != ONCORE_KIND_SENT && entry->kind != ONCORE_KIND_EXCHANGED) {
    return 0;
  }
  uint8_t* const id = text_append(out, MESSAGE_START);
  uint8_t* next = text_append(id, entry->id);

  *next = 0;
  if (mode == GPS_ARGUMENTS_SET) {
    for (uint8_t i = 0; i < ONCORE_ENCODERS && entry->encoders[i]; i++) {
      next = entry->encoders[i](arguments, i, next);
    }
    if (message == GPS_REQUEST_POSITION_STATUS) {
      /* The rate asked for, @@Ba's first argument, as it is sent. */
      uint8_t rate[2];

      entry->encoders[0](arguments, 0, rate);
      gps_status_rate = rate[0];
    }
  } else {
    const uint8_t* form = entry->query;

    if (form == NULL) {
      *out = 0;
      return 0;
    }
    if (message == GPS_REQUEST_MANUAL_SATELLITE_SELECT) {
      /* @@Ai's query names its channel. */
      next = long_array_get_byte(arguments, 0, next);
    }
    for (; *form; form++) {
      *next++ = *form == QUERY_ZERO ? 0 : *form;
    }
  }
  /* The checksum covers the ID on. */
  *next = oncore_checksum(id, next);
  next++;
  *next++ = '\r';
  *next++ = '\n';
  return next - out;
}

/* Whether a response, by its message's index, answers the request sent
 * (0x4e91a). */
uint8_t gps_response_match(int16_t message, const uint8_t* sent, uint8_t length,
                           uint8_t mode, int16_t index, const uint8_t* response,
                           int16_t response_length) {
  enum {
    OFFSET_LENGTH = 3, /* @@Ab's sign, hours and minutes */
    OFFSET_NEGATIVE = 0xff,
    HEIGHT_LENGTH = 4, /* @@Af's height, before its type */
    HEIGHT_MSL = 1,
    HOLD_HEIGHT = 8,              /* @@As's height and type, after a latitude */
    HOLD_TYPE = 12,               /* and a longitude */
    HOLD_HEIGHT_LOWEST = -100000, /* cm */
    HOLD_HEIGHT_HIGHEST = 1800000,
    HOLD_HEIGHT_TOLERANCE = 2,
    FIX_MODE_QUERY = 2, /* @@Cg's argument asking for the mode */
  };
  const oncore_message_entry* const entry = &oncore_messages[message];
  uint8_t offset[OFFSET_LENGTH];

  switch (entry->match_kind) {
    case ONCORE_MATCH_ANY:
      return GPS_MATCH_ANSWERED;
    case ONCORE_MATCH_SAME:
      return index == message ? GPS_MATCH_ANSWERED : GPS_MATCH_OTHER;
    case ONCORE_MATCH_USER_DATUM:
      return index == GPS_REQUEST_USER_DATUM ? GPS_MATCH_ANSWERED
                                             : GPS_MATCH_OTHER;
    case ONCORE_MATCH_ECHO:
    case ONCORE_MATCH_GMT_OFFSET:
    case ONCORE_MATCH_HEIGHT:
    case ONCORE_MATCH_HOLD_POSITION:
    case ONCORE_MATCH_FIX_MODE:
      break;
    default:
      return GPS_MATCH_OTHER;
  }
  if (index != message) {
    return GPS_MATCH_OTHER;
  }

  const uint8_t start = text_length(MESSAGE_START) + text_length(entry->id);
  const uint8_t* given = sent + start;
  const uint8_t* had = response + start;
  uint8_t given_length = length - start;
  int16_t had_length = response_length - start;

  if (mode == GPS_ARGUMENTS_QUERY ||
      (entry->match_kind == ONCORE_MATCH_FIX_MODE &&
       given[0] == FIX_MODE_QUERY)) {
    return GPS_MATCH_ANSWERED;
  }
  if (entry->match_kind == ONCORE_MATCH_GMT_OFFSET) {
    /* An offset under an hour below 0 comes back with a sign of 0 and its
     * minutes negated. */
    if (given[0] == OFFSET_NEGATIVE && given[1] == 0) {
      offset[0] = 0;
      offset[1] = given[1];
      offset[2] = -given[2];
      given = offset;
      given_length = OFFSET_LENGTH;
      had_length = OFFSET_LENGTH;
    }
  } else if (entry->match_kind == ONCORE_MATCH_HEIGHT) {
    /* The response has the GPS height, then the one above sea level. */
    if (given[HEIGHT_LENGTH] == HEIGHT_MSL) {
      had += HEIGHT_LENGTH;
    }
    given_length = HEIGHT_LENGTH;
    had_length = HEIGHT_LENGTH;
  } else if (entry->match_kind == ONCORE_MATCH_HOLD_POSITION &&
             given[HOLD_TYPE] == had[HOLD_TYPE]) {
    int32_t given_height;
    int32_t had_height;

    bytes_to_long(&given[HOLD_HEIGHT], &given_height);
    bytes_to_long(&had[HOLD_HEIGHT], &had_height);
    /* The image's subtraction wraps, and labs leaves the least long. */
    const int32_t apart = (uint32_t)given_height - (uint32_t)had_height;
    const int32_t distance = apart < 0 ? (int32_t)-(uint32_t)apart : apart;

    if (given_height >= HOLD_HEIGHT_LOWEST &&
        given_height <= HOLD_HEIGHT_HIGHEST &&
        distance <= HOLD_HEIGHT_TOLERANCE) {
      given_length = HOLD_HEIGHT;
      had_length = HOLD_HEIGHT;
    }
  }
  return bytes_equal_n(given, given_length, had, had_length) == 1
             ? GPS_MATCH_ANSWERED
             : GPS_MATCH_DIFFERS;
}
