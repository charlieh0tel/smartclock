/* The 58501A prototype's Oncore messages, 0x4535a to 0x453f8 and 0x469f4
 * to 0x47044: a request's bytes from its entry of oncore_messages, whether
 * a reply answers it, and the decoders the production images lack or have
 * otherwise. */
#include "firmware.h"

enum { MESSAGES = 45, ENCODERS = 4, DECODERS = 3, CHANNELS = 6 };
/* oncore_message_58501a.reply_kind: what a reply to one must be. */
enum {
  REPLY_ECHO = 2, /* the command itself, or for a query its message */
  REPLY_SAME = 3, /* the same message */
  REPLY_AP = 4    /* @@Ap, as to @@Ao */
};
enum {
  MESSAGE_AP = 0x0f,
  MESSAGE_BA = 0x1e, /* those sent every second or so, unasked */
  MESSAGE_BB = 0x1f,
  MESSAGE_BC = 0x20,
  MESSAGE_BK = 0x26
};
/* gps_receive's state after the first @, as gps_framing_state has it. */
enum { FRAMING_SECOND_AT = 1 };
/* A query's byte that stands for a zero. */
enum { QUERY_ZERO = 0xee };
/* oncore_decode_fields' table: a count to copy, 0 to skip a byte of the
 * target, a negative count to repeat what follows to a FIELDS_AGAIN. */
enum { FIELDS_END = -128, FIELDS_AGAIN = -127, FIELDS_REPEATED = 63 };
enum { TASK_NO_PREEMPTION = 0x80 };
enum { MISMATCH_BYTES = 20, MISMATCH_LAST = 9 };
enum { CHANNEL_USED = 0x80, AVERAGE_CHANNELS = 4 };

typedef uint8_t* encoder(int32_t* arguments, uint8_t index, uint8_t* output);
typedef uint8_t* decoder(uint8_t* source, void* destination);

extern const oncore_message_58501a oncore_messages[];
extern const char oncore_status_field_codes[];
extern const char oncore_visibility_field_codes[];
extern uint8_t gps_status_print_interval;
extern uint8_t gps_status_print_count;
extern gps_mismatches gps_unpaired;
extern uint8_t gps_reply_buffer[];
extern uint8_t* gps_response_buffer;
extern uint8_t gps_receive_state;

extern void gps_response_reset(void);
extern void gps_debug_status(void);
extern int32_t long_array_get(int32_t* arguments, uint8_t index);
extern int32_t abs(int32_t value);
extern uint8_t oncore_checksum(uint8_t* start, uint8_t* end);
extern void running_average_update(int32_t value, double* average,
                                   uint32_t count);
extern char* strcat(char* to, const char* from);
extern uint32_t psos_mode(uint32_t mode, uint32_t mask, uint8_t* previous);

/* 0x4535a: the code and the length of the message a reply's two letters
 * name.  It tries a 46th entry, past the table's end, which names none. */
uint8_t gps_response_lookup(uint8_t first, uint8_t second, uint16_t* length,
                            int8_t* code) {
  for (int8_t i = 0; i <= MESSAGES; i++) {
    const oncore_message_58501a* message = &oncore_messages[i];
    if ((uint8_t)message->name[0] == first &&
        (uint8_t)message->name[1] == second) {
      *code = i;
      *length = message->reply_length;
      return 1;
    }
  }
  gps_counts.unknown_response++;
  return 0;
}

/* 0x453b2: takes a byte that must be the one expected; another @ starts
 * a message afresh. */
void gps_receive_expect(uint8_t received, uint8_t expected) {
  if (received == expected) {
    *gps_response_buffer++ = received;
    gps_receive_state++;
    return;
  }
  gps_counts.frame_errors++;
  if (received == '@') {
    gps_response_buffer = gps_reply_buffer;
    *gps_response_buffer++ = received;
    gps_receive_state = FRAMING_SECOND_AT;
  } else {
    gps_response_reset();
  }
}

/* 0x469f4: @@Ab's hours: a sign byte and a magnitude. */
uint8_t* oncore_sign_magnitude_encode(int32_t* arguments, uint8_t index,
                                      uint8_t* output) {
  int16_t value = long_array_get(arguments, index);
  *output++ = value < 0 ? 0xff : 0;
  *output++ = abs(value);
  return output;
}

/* 0x46aa6 */
uint8_t* oncore_sign_magnitude_decode(uint8_t* source, int16_t* value) {
  *value = source[0] == 0 ? source[1] : -source[1];
  return source + 2;
}

/* 0x46aee: @@Ca's failed tests. */
uint8_t* word_copy_14_bits(uint8_t* source, uint16_t* value) {
  *value = (source[0] << 8 | source[1]) & 0x3fff;
  return source + 2;
}

/* 0x46b10: a reply's bytes, padded as a table says, with the kernel kept
 * from switching tasks. */
uint8_t* oncore_decode_fields(uint8_t* source, uint8_t* target,
                              const char* table) {
  const signed char* at = (const signed char*)table;
  const signed char* repeated = at;
  int8_t times = 1;
  psos_mode(TASK_NO_PREEMPTION, TASK_NO_PREEMPTION, 0);
  while (*at != FIELDS_END) {
    if (*at == FIELDS_AGAIN && --times > 0) {
      at = repeated;
      continue;
    }
    if (*at > 0) {
      for (uint8_t i = 1; i <= *at; i++) {
        *target++ = *source++;
      }
    } else if (*at == 0) {
      target++;
    } else if (-*at <= FIELDS_REPEATED) {
      repeated = at + 1;
      times = -*at;
    }
    at++;
  }
  psos_mode(0, TASK_NO_PREEMPTION, 0);
  return source;
}

/* 0x46baa: @@Ba.  The position's average takes it where four satellites
 * or more are used; the loop may track it in position hold with one used,
 * or with a 3D fix. */
uint8_t* oncore_position_message(uint8_t* source, uint8_t* target) {
  uint8_t any = 0;
  uint8_t used = 0;
  uint8_t* next =
      oncore_decode_fields(source, target, oncore_status_field_codes);
  for (uint8_t i = 0; i < CHANNELS; i++) {
    any |= gps.status.channels[i].status;
    if (gps.status.channels[i].status & CHANNEL_USED) {
      used++;
    }
  }
  if (used >= AVERAGE_CHANNELS && gps.average_running != 0) {
    running_average_update(gps.status.latitude, &gps.average[0],
                           gps.average_count);
    running_average_update(gps.status.longitude, &gps.average[1],
                           gps.average_count);
    running_average_update(gps.status.height_gps, &gps.average[2],
                           gps.average_count);
    gps.average_count++;
  }
  gps.tracking = (gps.position_hold != 0 && (any & CHANNEL_USED)) ||
                 (gps.status.receiver_status & ONCORE_STATUS_3D_FIX);
  if (gps_status_print_interval != 0 &&
      ++gps_status_print_count >= gps_status_print_interval) {
    gps_status_print_count = 0;
    gps_debug_status();
  }
  return next;
}

/* 0x46c8a: @@Bb. */
uint8_t* oncore_visibility_message(uint8_t* cursor, uint8_t* record) {
  return oncore_decode_fields(cursor, record, oncore_visibility_field_codes);
}

/* 0x46cee: a message to send, from "@@" to its CR and LF: the setting's,
 * or the bytes that ask for it.  Its length; 0 for an unused code, or a
 * query of a message without one. */
uint8_t gps_request_build(int8_t code, uint8_t query, int32_t* arguments,
                          uint8_t* output) {
  const oncore_message_58501a* message = &oncore_messages[code];
  output[0] = 0;
  if (message->name == 0) {
    return 0;
  }
  strcat((char*)output, "@@");
  strcat((char*)output, message->name);
  uint8_t* at = output;
  while (*at != 0) {
    at++;
  }
  if (query == 0) {
    for (uint8_t i = 0; message->encode[i] != 0 && i < ENCODERS; i++) {
      at = ((encoder*)message->encode[i])(arguments, i, at);
    }
  } else {
    if (message->query == 0) {
      output[0] = 0;
      return 0;
    }
    for (const uint8_t* byte = message->query; *byte != 0; byte++) {
      *at++ = *byte == QUERY_ZERO ? 0 : *byte;
    }
  }
  *at = oncore_checksum(output + 2, at);
  at++;
  *at++ = '\r';
  *at++ = '\n';
  return at - output;
}

/* 0x46dda: a reply's fields, after its @@ and letters, to where its
 * message's decoders leave them. */
uint8_t* gps_response_decode(int8_t code, uint8_t* reply) {
  const oncore_message_58501a* message = &oncore_messages[code];
  uint8_t* at = reply + 2;
  for (const char* letter = message->name; *letter != 0; letter++) {
    at++;
  }
  for (uint8_t i = 0; message->decode[i].decode != 0 && i < DECODERS; i++) {
    at = ((decoder*)message->decode[i].decode)(at,
                                               message->decode[i].destination);
  }
  return at;
}

/* 0x46e52: whether two runs of bytes are the same, and not empty. */
uint32_t bytes_equal_n(uint8_t* a, uint8_t a_length, uint8_t* b,
                       uint8_t b_length) {
  if (a_length != b_length || a_length == 0) {
    return 0;
  }
  while (*a == *b) {
    if (--a_length == 0) {
      return 1;
    }
    a++;
    b++;
  }
  return 0;
}

/* A message cut to a mismatch's bytes, in place, its end marked. */
static uint8_t mismatch_cut(uint8_t* message, uint8_t length) {
  if (length <= MISMATCH_BYTES) {
    return length;
  }
  message[MISMATCH_BYTES - 3] = 0xff;
  message[MISMATCH_BYTES - 2] = '\r';
  message[MISMATCH_BYTES - 1] = '\n';
  return MISMATCH_BYTES;
}

/* 0x46e84: whether a reply answers the command sent.  One that does not,
 * and is not one that comes unasked, is kept with the command: the first
 * nine, and the last. */
uint8_t gps_reply_matches(int8_t sent, uint8_t* command, uint8_t command_length,
                          uint8_t query, int8_t received, uint8_t* reply,
                          uint8_t reply_length) {
  uint8_t matches = 1;
  switch (oncore_messages[sent].reply_kind) {
    case REPLY_ECHO:
      matches = query == 0 ? bytes_equal_n(command, command_length, reply,
                                           reply_length)
                           : received == sent;
      break;
    case REPLY_SAME:
      matches = received == sent;
      break;
    case REPLY_AP:
      matches = received == MESSAGE_AP;
      break;
  }
  if (matches != 0) {
    return matches;
  }
  switch (received) {
    case MESSAGE_BA:
    case MESSAGE_BB:
    case MESSAGE_BC:
    case MESSAGE_BK:
      return matches;
  }
  uint8_t kept = mismatch_cut(command, command_length);
  for (uint8_t i = 0; i < kept; i++) {
    gps_unpaired.mismatch[gps_unpaired.count].command[i] = command[i];
  }
  gps_unpaired.mismatch[gps_unpaired.count].command_length = command_length;
  kept = mismatch_cut(reply, reply_length);
  for (uint8_t i = 0; i < kept; i++) {
    gps_unpaired.mismatch[gps_unpaired.count].reply[i] = reply[i];
  }
  gps_unpaired.mismatch[gps_unpaired.count].reply_length = reply_length;
  if (gps_unpaired.count < MISMATCH_LAST) {
    gps_unpaired.count++;
  }
  return matches;
}
