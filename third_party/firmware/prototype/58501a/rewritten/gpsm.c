/* The 58501A prototype's GPS task, gpsm, 0x45558 to 0x45c16.  It runs one
 * request at a time, a message or a script of them, sends each step once
 * and gives it 20 seconds; the production images' task resends and logs
 * what this one only counts. */
#include "firmware.h"

/* What gpsm_task is doing. */
enum { GPSM_IDLE = 0, GPSM_SEND = 1, GPSM_AWAIT_REPLY = 2 };
/* gps_request_class's answers. */
enum {
  REQUEST_MESSAGE = 0,
  REQUEST_SCRIPT = 1,
  REQUEST_CONSOLE = 2,
  REQUEST_UNKNOWN = 3
};
/* The scripts' and the console's request codes. */
enum {
  SCRIPT_RESET = 0x3a,
  SCRIPT_START,
  SCRIPT_SELFTEST,
  SCRIPT_QUIET,
  SCRIPT_QUERY
};
enum {
  CONSOLE_PRINT_STATUS = 0x2e,
  CONSOLE_PRINT_VISIBILITY = 0x2f,
  CONSOLE_PRINT_EXTENSION = 0x30,
  CONSOLE_PRINT_BEST_COMBINATIONS = 0x31,
  CONSOLE_PRINT_INSTRUMENT_STATE = 0x34,
  CONSOLE_PRINT_AVERAGE = 0x35,
  CONSOLE_AVERAGE = 0x36,
  CONSOLE_CLEAR_AVERAGE = 0x37,
  CONSOLE_CLEAR_AND_AVERAGE = 0x38
};
enum {
  TIMEOUT_SECONDS = 20,
  DAY_SECONDS = 86400,
  REQUEST_WAIT = 10,
  KERNEL_TIMED_OUT = 0x81
};
/* gps_receive's state once a reply is whole. */
enum { REPLY_COMPLETE = 7 };

extern gps_message gps_request_new, gps_request_held, gps_request_running;
extern gps_script_step_58501a** gps_script_next;
extern int8_t gps_command_code;
extern uint8_t gps_command_query;
extern uint8_t gps_command_sent[80];
extern uint8_t gps_command_length;
extern int32_t gps_command_time;
extern uint8_t gps_command_buffer[80];
extern char gps_command_text[80];
extern struct __attribute__((packed)) {
  int8_t code;
  uint8_t query;
  int32_t arguments[4];
} gps_single_step;
extern gps_script_step_58501a *gps_single_script[], *gps_script_reset[],
    *gps_script_start[], *gps_script_quiet[], *gps_script_query[],
    *gps_script_selftest[];
extern uint8_t gps_reply_buffer[];
extern uint8_t* gps_response_buffer;
extern uint8_t gps_receive_state;
extern int8_t gps_reply_code;
extern uint16_t gps_reply_length;
extern uint8_t gps_average_running;
extern uint32_t gps_average_count;
extern uint32_t gps_average[6];
extern uint8_t watchdog_gps;
extern time_of_day gps_time_now;
extern oncore_message_58501a oncore_messages[];

extern uint32_t psos_jam_x(uint32_t exchange, void* message);
extern uint8_t gps_receive(void);
extern void gps_response_reset(void);
extern uint8_t* gps_response_decode(int8_t code, uint8_t* reply);
extern uint8_t gps_request_build(int8_t code, uint8_t query, int32_t* arguments,
                                 uint8_t* output);
extern void gps_message_to_text(uint8_t* message, uint8_t length, char* text);
extern void drta_send_message(uint8_t* message, uint16_t length);
extern uint8_t gps_reply_matches(int8_t sent, uint8_t* command,
                                 uint8_t command_length, uint8_t query,
                                 int8_t received, uint8_t* reply,
                                 uint8_t reply_length);
extern void gps_print_average(void), gps_print_visibility(void),
    gps_print_extension(void), gps_print_best_combinations(void),
    gps_print_instrument_state(void);
extern void gps_print_status(oncore_status_fields* status);

/* 0x45558: every answer goes to the loop's task, which passes a
 * setting's on. */
void gps_message_answer(int8_t result, gps_message* message) {
  message->result = result;
  uint8_t error = psos_send_x(plla_exchange, message);
  switch (result) {
    case GPS_ANSWER_SUCCESS:
      gps_counts.success++;
      break;
    case GPS_ANSWER_VALIDATION:
      gps_counts.validation++;
      break;
    case GPS_ANSWER_UNKNOWN_SENDER:
      gps_counts.unknown_sender++;
      break;
    case GPS_ANSWER_UNKNOWN_COMMAND:
      gps_counts.unknown_command++;
      break;
    case GPS_ANSWER_BUSY:
      gps_counts.busy++;
      break;
    case GPS_ANSWER_NO_COMMAND:
      gps_counts.no_command++;
      break;
    case GPS_ANSWER_NO_QUERY:
      gps_counts.no_query++;
      break;
    case GPS_ANSWER_TIMEOUT:
      gps_counts.timeouts++;
      break;
  }
  if (error == 0) {
    gps_counts.sent++;
  } else {
    gps_counts.send_errors++;
  }
}

/* 0x455e8 */
int32_t time_seconds(void) {
  uint32_t date;
  uint16_t ticks;
  psos_get_time(&date, (uint32_t*)&gps_time_now, &ticks);
  return gps_time_now.hour * 3600 + gps_time_now.minute * 60 +
         gps_time_now.second;
}

/* 0x45634 */
uint8_t time_past_20_seconds(int32_t since) {
  int32_t now = time_seconds();
  if (now < since) {
    now += DAY_SECONDS;
  }
  return now - since > TIMEOUT_SECONDS;
}

/* 0x45658 */
uint8_t request_kind_valid(int8_t sender) {
  return sender == SENDER_SETTINGS || sender == SENDER_LOOP;
}

/* 0x45670 */
uint8_t gps_request_class(int8_t code) {
  if (code >= 0 && code <= 0x2d) {
    return REQUEST_MESSAGE;
  }
  if (code >= SCRIPT_RESET && code <= SCRIPT_QUERY) {
    return REQUEST_SCRIPT;
  }
  if (code >= CONSOLE_PRINT_STATUS && code <= 0x39) {
    return REQUEST_CONSOLE;
  }
  return REQUEST_UNKNOWN;
}

/* 0x456aa */
gps_script_step_58501a** gps_script(int8_t code) {
  switch (code) {
    case SCRIPT_RESET:
      return gps_script_reset;
    case SCRIPT_START:
      return gps_script_start;
    case SCRIPT_QUIET:
      return gps_script_quiet;
    case SCRIPT_QUERY:
      return gps_script_query;
    case SCRIPT_SELFTEST:
      return gps_script_selftest;
    default:
      return 0;
  }
}

/* 0x45700 */
void gps_console_request(gps_message* message) {
  switch (message->code) {
    case CONSOLE_PRINT_STATUS:
      gps_print_status(&gps_status);
      break;
    case CONSOLE_PRINT_VISIBILITY:
      gps_print_visibility();
      break;
    case CONSOLE_PRINT_EXTENSION:
      gps_print_extension();
      break;
    case CONSOLE_PRINT_BEST_COMBINATIONS:
      gps_print_best_combinations();
      break;
    case CONSOLE_PRINT_INSTRUMENT_STATE:
      gps_print_instrument_state();
      break;
    case CONSOLE_PRINT_AVERAGE:
      gps_print_average();
      break;
    case CONSOLE_AVERAGE:
      gps_average_running = message->arguments[0] != 0;
      break;
    case CONSOLE_CLEAR_AVERAGE:
      gps_average_count = 0;
      break;
    case CONSOLE_CLEAR_AND_AVERAGE:
      gps_average_count = 0;
      gps_average_running = 1;
      break;
    default:
      break;
  }
}

/* 0x45794: the request held back goes to the head of the exchange. */
void gps_queued_restore(gps_message* message) {
  if (message->sender == 0) {
    return;
  }
  uint8_t error = psos_jam_x(gpsx_exchange, message);
  message->sender = 0;
  if (error == 0) {
    gps_counts.jammed++;
  } else {
    gps_message_answer(GPS_ANSWER_BUSY, message);
    gps_counts.jam_errors++;
  }
}

static void copy_message(gps_message* to, const gps_message* from) {
  const uint32_t* source = (const uint32_t*)from;
  uint32_t* target = (uint32_t*)to;
  for (int i = 0; i < (int)(sizeof *to / sizeof *target); i++) {
    target[i] = source[i];
  }
}

static void reply_decode(void) {
  gps_response_decode(gps_reply_code, gps_reply_buffer);
}

/* A reply no command waits for. */
static void reply_take(void) {
  reply_decode();
  gps_response_reset();
  gps_counts.responses_read++;
}

/* A request that comes while another runs: one is held, if it is from
 * the other sender, and the rest are answered busy. */
static void request_hold(void) {
  if (gps_request_new.sender != gps_request_running.sender &&
      gps_request_held.sender == 0) {
    copy_message(&gps_request_held, &gps_request_new);
  } else {
    gps_message_answer(GPS_ANSWER_BUSY, &gps_request_new);
  }
}

/* Sends the running script's next step, or answers the request where
 * there is none; the task's next state. */
static uint8_t step_send(void) {
  gps_script_step_58501a* step = *gps_script_next;
  if (step == 0) {
    gps_message_answer(GPS_ANSWER_SUCCESS, &gps_request_running);
  } else {
    int8_t code = step->code;
    uint8_t query = step->query;
    uint8_t length =
        gps_request_build(code, query, step->argument, gps_command_buffer);
    if (length != 0) {
      gps_message_to_text(gps_command_buffer, length, gps_command_text);
      gps_command_code = code;
      gps_command_query = query;
      boot_memcpy(gps_command_sent, gps_command_buffer, length);
      gps_command_length = length;
      gps_command_time = time_seconds();
      drta_send_message(gps_command_buffer, length);
      gps_counts.commands_sent++;
      if (oncore_messages[code].reply_kind != 0) {
        return GPSM_AWAIT_REPLY;
      }
      gps_script_next++;
      return GPSM_SEND;
    }
    if (gps_request_running.query == 0) {
      gps_message_answer(GPS_ANSWER_NO_COMMAND, &gps_request_running);
      sprintf(gps_command_text, "// command not implemented //\n");
    } else {
      gps_message_answer(GPS_ANSWER_NO_QUERY, &gps_request_running);
      sprintf(gps_command_text, "[ query form not supported ]\n");
    }
  }
  gps_queued_restore(&gps_request_held);
  return GPSM_IDLE;
}

/* 0x457dc */
void gpsm_task(void) {
  uint8_t state = GPSM_IDLE;
  uint8_t kind = 0;
  gps_request_held.sender = 0;
  gps_receive_state = 0;
  gps_response_buffer = gps_reply_buffer;
  gps_average_running = 0;
  gps_average_count = 0;
  for (int i = 0; i < 6; i++) {
    gps_average[i] = 0;
  }
  for (;;) {
    int requested = 0;
    watchdog_gps++;
    uint8_t error =
        psos_request_x(gpsx_exchange, &gps_request_new, 0, REQUEST_WAIT);
    if (error == 0) {
      gps_counts.received++;
      if (request_kind_valid(gps_request_new.sender) == 0) {
        gps_message_answer(GPS_ANSWER_UNKNOWN_SENDER, &gps_request_new);
      } else {
        kind = gps_request_class(gps_request_new.code);
        if (kind == REQUEST_UNKNOWN) {
          gps_message_answer(GPS_ANSWER_UNKNOWN_COMMAND, &gps_request_new);
        } else {
          requested = 1;
        }
      }
    } else if (error != KERNEL_TIMED_OUT) {
      gps_counts.receive_errors++;
    }
    int replied = gps_receive() == REPLY_COMPLETE;
    switch (state) {
      case GPSM_IDLE:
        if (replied) {
          reply_take();
        }
        if (!requested) {
          break;
        }
        copy_message(&gps_request_running, &gps_request_new);
        switch (kind) {
          case REQUEST_MESSAGE:
            gps_single_step.code = gps_request_running.code;
            gps_single_step.query = gps_request_running.query;
            for (int i = 0; i < 4; i++) {
              gps_single_step.arguments[i] = gps_request_running.arguments[i];
            }
            gps_script_next = gps_single_script;
            state = GPSM_SEND;
            break;
          case REQUEST_SCRIPT:
            gps_script_next = gps_script(gps_request_running.code);
            state = GPSM_SEND;
            break;
          case REQUEST_CONSOLE:
            gps_console_request(&gps_request_new);
            gps_message_answer(GPS_ANSWER_SUCCESS, &gps_request_running);
            break;
        }
        break;
      case GPSM_SEND:
        if (replied) {
          reply_take();
        }
        state = step_send();
        if (requested) {
          request_hold();
        }
        break;
      case GPSM_AWAIT_REPLY: {
        uint8_t late = time_past_20_seconds(gps_command_time);
        if (late == 1) {
          gps_message_answer(GPS_ANSWER_TIMEOUT, &gps_request_running);
          gps_queued_restore(&gps_request_held);
          state = GPSM_IDLE;
        }
        if (replied) {
          reply_decode();
          gps_counts.responses_read++;
          if (!late && gps_reply_matches(gps_command_code, gps_command_sent,
                                         gps_command_length, gps_command_query,
                                         gps_reply_code, gps_reply_buffer,
                                         gps_reply_length) == 1) {
            gps_script_next++;
            state = GPSM_SEND;
          }
          gps_response_reset();
        }
        if (requested) {
          request_hold();
        }
        break;
      }
    }
  }
}
