/* The 58501A prototype's SCPI handlers, 0x15588 to 0x15db4: those of
 * :SOURce and :SYSTem and the common commands that are not a production
 * image's.  Each takes its parsed parameters, the response to fill and
 * its call, whose long at +0x1a is the status model, and returns 0 or an
 * SCPI error. */
#include "firmware.h"

enum {
  SCPI_OUT_OF_RANGE = -11,
  SCPI_BAD_LANGUAGE = -32,
  SCPI_ENTER_PFORTH = -60,
  SCPI_NOT_ALLOWED = -27
};

typedef struct __attribute__((packed)) handler_call {
  uint8_t unknown_00[0x1a];
  void* status;
} handler_call;

/* A parameter: how it was given, then its value. */
typedef struct __attribute__((packed)) word_parameter {
  int16_t kind;
  int16_t value;
} word_parameter;
typedef struct __attribute__((packed)) real_parameter {
  int16_t kind;
  float value;
} real_parameter;
typedef struct __attribute__((packed)) long_parameter {
  int16_t kind;
  uint32_t value;
} long_parameter;
typedef struct __attribute__((packed)) text_parameter {
  int16_t kind;
  const char* value;
} text_parameter;

/* An angle's four parameters, and its answer. */
typedef struct __attribute__((packed)) angle_parameters {
  uint16_t kind;
  int16_t negative; /* S or W */
  uint16_t degrees_kind;
  int16_t degrees; /* +0x06 */
  uint8_t unknown_08[4];
  int16_t minutes; /* +0x0c */
  uint8_t unknown_0e[4];
  float seconds; /* +0x12 */
  uint8_t unknown_16[2];
} angle_parameters;
typedef struct __attribute__((packed)) angle_response {
  int16_t negative;
  int16_t degrees;
  uint8_t unknown_04[2];
  int16_t minutes; /* +0x06 */
  uint8_t unknown_08[2];
  float seconds; /* +0x0a */
  uint8_t unknown_0e[2];
} angle_response;
typedef struct __attribute__((packed)) location_parameters {
  angle_parameters latitude;
  angle_parameters longitude;
  uint8_t unknown_30[2];
  float height; /* +0x32: meters */
} location_parameters;
typedef struct __attribute__((packed)) location_response {
  angle_response latitude;
  angle_response longitude;
  float height; /* +0x20 */
} location_response;

enum { SCPI_LINE_LIMIT = 255, SCPI_END_OF_LINE = 0x101 };

extern int16_t scpi_input_repeat;
extern int32_t scpi_input_last;
extern char scpi_input_line[256];
extern char* scpi_input_next;
extern char* scpi_input_end;
extern char scpi_prompt_text[10];
extern const char* const status_texts[4];
extern void* status_model_handle;
extern void console_put_string(char* text);
extern uint32_t console_read(char* buffer, uint32_t length);
extern void status_register_get_enable(void* model, int32_t reg,
                                       void* response);
extern void status_set_bit(void* model, int32_t bit, const char* text);
extern uint8_t setting_frequency[], setting_position_hold[],
    setting_holdover_automatic[], setting_output_delay[],
    setting_elevation_mask[], setting_antenna_delay[], setting_position[],
    setting_recovery[], setting_holdover[], setting_position_send[];
extern char identification_text[];
extern const char revision_text[];
extern const char error_message_none[]; /* "" */

extern void pllc_request_a(void* setting, uint8_t index, uint8_t value);
extern void pllc_request_b(void* setting, uint8_t index);
extern void pllc_request_c(void* setting, uint8_t index, int32_t integer,
                           float* real);
extern void scpi_numeric_set(void* setting, int32_t index, int16_t kind,
                             int16_t bound, float real, int32_t integer);
extern void status_clear_events(void* status);
extern int32_t error_queue_clear(void* status, int32_t* left);
extern uint32_t error_queue_read(void* status, int32_t* error,
                                 const char** text);
extern const char* error_message_lookup(int32_t error);
extern void mas_to_dms(uint32_t angle, int16_t* degrees, uint8_t* minutes,
                       float* seconds);
extern void dms_to_mas(int32_t* angle, int16_t degrees, uint8_t minutes,
                       float seconds);
extern uint32_t labs(int32_t value);

/* 0x15588 */
int32_t scpi_set_common_CLS(void* parameters, void* response,
                            handler_call* call) {
  int32_t left;
  status_clear_events(call->status);
  do {
    error_queue_clear(call->status, &left);
  } while (left != 0);
  return 0;
}

/* 0x15644 */
int32_t scpi_query_common_IDN(void* parameters, void* response, void* call) {
  sprintf(identification_text, "HEWLETT-PACKARD,%s,%s,%s", unit.model,
          unit.serial, revision_text);
  *(char**)((uint8_t*)response + 2) = identification_text;
  int16_t length = 0;
  while (identification_text[length] != 0) {
    length++;
  }
  *(int16_t*)response = length;
  return 0;
}

/* 0x156be: nothing. */
int32_t scpi_set_common_RST(void* parameters, void* response, void* call) {
  return 0;
}

/* 0x15742: always 1, failed, and nothing is tested. */
int32_t scpi_query_common_TST(void* parameters, void* response, void* call) {
  *(int16_t*)response = 1;
  return 0;
}

/* 0x157f4: the nearest of 100, 300 and 600 Hz, halfway at 150 and 450. */
int32_t scpi_set_SOURce_FREQuency_FIXed(real_parameter* parameters,
                                        void* response, void* call) {
  uint8_t frequency;
  if (150.0f >= parameters->value) {
    frequency = OUTPUT_FREQUENCY_100_HZ;
  } else if (450.0f >= parameters->value) {
    frequency = OUTPUT_FREQUENCY_300_HZ;
  } else {
    frequency = OUTPUT_FREQUENCY_600_HZ;
  }
  pllc_request_a(setting_frequency, 0, frequency);
  return 0;
}

/* 0x15848 */
int32_t scpi_query_SOURce_FREQuency_FIXed(void* parameters, float* response,
                                          void* call) {
  switch (nv_settings.frequency) {
    case OUTPUT_FREQUENCY_100_HZ:
      *response = 100.0f;
      break;
    case OUTPUT_FREQUENCY_300_HZ:
      *response = 300.0f;
      break;
    case OUTPUT_FREQUENCY_600_HZ:
      *response = 600.0f;
      break;
  }
  return 0;
}

/* 0x15884: seconds. */
int32_t scpi_set_SOURce_FREQuency_DELay(real_parameter* parameters,
                                        void* response, void* call) {
  scpi_numeric_set(setting_output_delay, 0, parameters->kind,
                   ((word_parameter*)parameters)->value, parameters->value, 0);
  return 0;
}

/* 0x158aa */
int32_t scpi_query_SOURce_FREQuency_DELay(void* parameters, float* response,
                                          void* call) {
  *response = nv_settings.output_delay;
  return 0;
}

/* 0x158b8 */
int32_t scpi_query_SOURce_PTIMe_DATE(void* parameters, int16_t* response,
                                     void* call) {
  uint32_t date;
  psos_get_time(&date, 0, 0);
  response[0] = date >> 16;
  response[2] = (uint8_t)(date >> 8);
  response[4] = (uint8_t)date;
  return 0;
}

/* 0x15900 */
int32_t scpi_set_SOURce_PTIMe_GPSystem_ADELay(long_parameter* parameters,
                                              void* response, void* call) {
  pllc_request_c(setting_antenna_delay, 0, parameters->value, 0);
  return 0;
}

/* 0x15920 */
int32_t scpi_query_SOURce_PTIMe_GPSystem_ADELay(void* parameters,
                                                uint32_t* response,
                                                void* call) {
  *response = nv_settings.antenna_delay;
  return 0;
}

/* 0x1592e */
int32_t scpi_set_SOURce_PTIMe_GPSystem_EMANgle(word_parameter* parameters,
                                               void* response, void* call) {
  scpi_numeric_set(setting_elevation_mask, 0, parameters->kind,
                   parameters->value, 0.0f, parameters->value);
  return 0;
}

/* 0x15956 */
int32_t scpi_query_SOURce_PTIMe_GPSystem_EMANgle(void* parameters,
                                                 int16_t* response,
                                                 void* call) {
  *response = nv_settings.elevation_mask;
  return 0;
}

/* 0x15966: refuses negative numbers, an S or W having its own
 * parameter, but no angle too large; saves the position, then has it sent
 * to the engine. */
int32_t scpi_set_SOURce_PTIMe_GPSystem_POSition_HOLD_LOCation(
    location_parameters* parameters, void* response, void* call) {
  int32_t latitude, longitude;
  const angle_parameters *north = &parameters->latitude,
                         *east = &parameters->longitude;
  if (north->degrees < 0 || north->minutes < 0 || north->seconds < 0.0f ||
      east->degrees < 0 || east->minutes < 0 || east->seconds < 0.0f) {
    return SCPI_OUT_OF_RANGE;
  }
  dms_to_mas(&latitude, north->degrees, north->minutes, north->seconds);
  dms_to_mas(&longitude, east->degrees, east->minutes, east->seconds);
  int32_t height = (int32_t)(parameters->height * 100.0f);
  if (north->negative == 1) {
    latitude = -latitude;
  }
  if (east->negative == 1) {
    longitude = -longitude;
  }
  pllc_request_c(setting_position, 0, latitude, 0);
  pllc_request_c(setting_position, 1, longitude, 0);
  pllc_request_c(setting_position, 2, height, 0);
  pllc_request_b(setting_position_send, 0);
  return 0;
}

static void angle_answer(angle_response* response, int32_t angle) {
  int16_t degrees;
  uint8_t minutes;
  float seconds;
  mas_to_dms(labs(angle), &degrees, &minutes, &seconds);
  response->negative = angle < 0;
  response->degrees = degrees;
  response->minutes = minutes;
  response->seconds = seconds;
}

static void location_answer(location_response* response,
                            const int32_t* position) {
  angle_answer(&response->latitude, position[0]);
  angle_answer(&response->longitude, position[1]);
  response->height = (float)((double)position[2] / 100.0);
}

/* 0x15a72 */
int32_t scpi_query_SOURce_PTIMe_GPSystem_POSition_HOLD_LOCation(
    void* parameters, location_response* response, void* call) {
  location_answer(response, nv_settings.position);
  return 0;
}

/* 0x15b44 */
int32_t scpi_set_SOURce_PTIMe_GPSystem_POSition_HOLD_STATe(
    word_parameter* parameters, void* response, void* call) {
  pllc_request_a(setting_position_hold, 0, parameters->value);
  return 0;
}

/* 0x15b62 */
int32_t scpi_query_SOURce_PTIMe_GPSystem_POSition_HOLD_STATe(void* parameters,
                                                             int16_t* response,
                                                             void* call) {
  *response = (int8_t)nv_settings.position_hold;
  return 0;
}

/* 0x15b74 */
int32_t scpi_query_SOURce_PTIMe_GPSystem_POSition_SURVey_LOCation(
    void* parameters, location_response* response, void* call) {
  location_answer(response, front.survey_position);
  return 0;
}

/* 0x15c46 */
int32_t scpi_query_SOURce_PTIMe_TIME(void* parameters, int16_t* response,
                                     void* call) {
  time_of_day time;
  psos_get_time(0, (uint32_t*)&time, 0);
  response[0] = (int8_t)time.hour;
  response[2] = (int8_t)time.minute;
  response[4] = (int8_t)time.second;
  return 0;
}

/* 0x15c86 */
int32_t scpi_set_SOURce_ROSCillator_HOLDover_AUTO(word_parameter* parameters,
                                                  void* response, void* call) {
  pllc_request_a(setting_holdover_automatic, 0, parameters->value);
  return 0;
}

/* 0x15ca4 */
int32_t scpi_query_SOURce_ROSCillator_HOLDover_AUTO(void* parameters,
                                                    int16_t* response,
                                                    void* call) {
  *response = (int8_t)front.holdover_automatic;
  return 0;
}

/* 0x15cb6: seconds, of the holdover now or last. */
int32_t scpi_query_SOURce_ROSCillator_HOLDover_DURation(void* parameters,
                                                        float* response,
                                                        void* call) {
  *response = (float)loop.holdover_seconds;
  return 0;
}

/* 0x15ccc */
int32_t scpi_set_SOURce_ROSCillator_HOLDover_RECovery_INITiate(void* parameters,
                                                               void* response,
                                                               void* call) {
  pllc_request_b(setting_recovery, 0);
  return 0;
}

/* 0x15ce0 */
int32_t scpi_query_SOURce_ROSCillator_HOLDover_RECovery_STATe(void* parameters,
                                                              int16_t* response,
                                                              void* call) {
  extern uint8_t holdover_recovering(void);
  *response = holdover_recovering();
  return 0;
}

/* 0x15cf6: holdover can be asked for, not left: that is
 * :RECovery:INITiate. */
int32_t scpi_set_SOURce_ROSCillator_HOLDover_STATe(word_parameter* parameters,
                                                   void* response, void* call) {
  if (parameters->value == 0) {
    return SCPI_NOT_ALLOWED;
  }
  pllc_request_b(setting_holdover, 0);
  return 0;
}

/* 0x15d18 */
int32_t scpi_query_SOURce_ROSCillator_HOLDover_STATe(void* parameters,
                                                     int16_t* response,
                                                     void* call) {
  extern uint8_t holdover_active(void);
  *response = holdover_active();
  return 0;
}

/* 0x15d2e: "pforth", as the parser gives it, alone. */
int32_t scpi_set_SYSTem_LANGuage(text_parameter* parameters, void* response,
                                 void* call) {
  if (parameters->kind == 1) {
    const char *wanted = "pforth", *given = parameters->value;
    for (;; wanted++, given++) {
      if (*wanted == 0 && *given == 0) {
        return SCPI_ENTER_PFORTH;
      }
      if (*wanted != *given) {
        break;
      }
    }
  }
  return SCPI_BAD_LANGUAGE;
}

/* 0x15d5c */
int32_t scpi_query_SYSTem_ERRor(void* parameters, void* response,
                                handler_call* call) {
  int32_t error;
  const char* text = 0;
  error_queue_read(call->status, &error, &text);
  *(int16_t*)response = error;
  if (text == 0) {
    text = error_message_lookup(error);
  }
  if (text == 0) {
    text = error_message_none;
  }
  *(const char**)((uint8_t*)response + 4) = text;
  return 0;
}

/* 0x14ec8: the parser's next character, from a line read under the
 * prompt; 0x101 at the line's end. */
int16_t console_port_read(void) {
  if (scpi_input_repeat != 0) {
    scpi_input_repeat = 0;
    return scpi_input_last;
  }
  if (scpi_input_next > scpi_input_end) {
    console_put_string(scpi_prompt_text);
    scpi_input_next = scpi_input_line;
    scpi_input_end =
        scpi_input_line + console_read(scpi_input_line, SCPI_LINE_LIMIT);
  }
  int16_t c = (signed char)*scpi_input_next++;
  if (c == 0) {
    c = SCPI_END_OF_LINE;
  }
  scpi_input_last = c;
  return scpi_input_last;
}

/* 0x14f4a: a character of an answer, or a line's end for a code over
 * 255. */
void scpi_console_putc(uint32_t port, int32_t c) {
  char text[2];
  if (c > 0xff) {
    console_put_string("\r\n");
    return;
  }
  text[0] = c;
  text[1] = 0;
  console_put_string(text);
}

/* 0x152d2: an error, or a happening of 1 to 4, to the status model. */
uint32_t status_report(int32_t code) {
  const char* text = code <= 0  ? error_message_lookup(code)
                     : code > 4 ? 0
                                : status_texts[code - 1];
  status_set_bit(status_model_handle, code, text);
  return 0;
}

/* 0x15608 */
int32_t scpi_query_common_ESE(void* parameters, void* response,
                              handler_call* call) {
  status_register_get_enable(call->status, 1, response);
  return 0;
}
