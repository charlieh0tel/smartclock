/* The 58501A prototype's SCPI handlers, 0x15588 to 0x15db4: those of
 * :SOURce and :SYSTem and the common commands that are not a production
 * image's.  Each takes its parsed parameters, the response to fill and
 * its call, whose long at +0x1a is the status model, and returns 0 or an
 * SCPI error. */
#include "settings.h"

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

/* A numeric parameter given as a word, and which. */
enum { PARAMETER_BOUND = 2, BOUND_MINIMUM = 1, ARENA_BYTES = 2000 };

typedef struct __attribute__((packed)) text_response {
  int16_t length;
  const char* text;
} text_response;

extern scpi_port console_port;
extern uint8_t status_byte, service_request_enable;
extern scpi_child_list* const scpi_trees[2];
extern status_condition status_conditions[];
extern void scpi_port_open(void);
extern void port_update_rqs(void);
extern void request_and_wait(uint32_t exchange, settings_request* request);
void pllc_request_a(const void* setting, uint8_t index, uint8_t choice);
void pllc_request_b(const void* setting, uint8_t index);
void pllc_request_c(const void* setting, uint8_t index, int32_t integer,
                    const float* real);
void scpi_numeric_set(const void* descriptor, int32_t index, int16_t kind,
                      int16_t bound, float real, int32_t integer);
extern void status_read_event(void* model, int32_t reg, void* response);
extern uint32_t status_create(void** model, int32_t registers, int32_t bits,
                              status_condition* conditions, int32_t unused);
extern void status_register_setup(void* model, int32_t reg, int32_t a,
                                  int32_t b, int32_t c, int32_t summary,
                                  void* port);
extern void status_register_set_enable(void* model, int32_t reg, int32_t bits);
extern void status_clear_bit(void* model, int32_t bit);
extern void status_clear_events(void* model);
extern void* console_port_get(void);
extern uint32_t psos_service_8(uint32_t bytes, uint32_t a, uint32_t b,
                               uint32_t c, uint32_t* segment);
extern uint32_t psos_free_segment(void* segment);
extern uint32_t psos_delete(uint32_t task);
extern uint32_t scpi_interpret(scpi_port* input, scpi_port* output, void* arena,
                               uint32_t size, scpi_child_list* main,
                               scpi_child_list* common, void* status,
                               uint32_t unused);
extern void spoo_run(void (*task)(void), uint32_t a, uint32_t b, uint32_t c);
extern void console_init(void);
extern void console_printf(char* format, ...);
extern const char scpi_one_text[2]; /* 0x1576b: "1" */
extern uint8_t sample_boolean;      /* 0x1017ce */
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

/* 0x15626 */
int32_t scpi_query_common_ESR(void* parameters, void* response,
                              handler_call* call) {
  status_read_event(call->status, 1, response);
  return 0;
}

/* 0x156a6: always "1"; its length counts the NUL too. */
int32_t scpi_query_common_OPC(void* parameters, void* response,
                              handler_call* call) {
  text_response* text = response;
  text->text = scpi_one_text;
  text->length = sizeof scpi_one_text;
  return 0;
}

/* 0x1570a */
int32_t scpi_query_common_SRE(void* parameters, void* response,
                              handler_call* call) {
  status_register_get_enable(call->status, 0, response);
  return 0;
}

/* 0x15726 */
int32_t scpi_query_common_STB(void* parameters, void* response,
                              handler_call* call) {
  status_read_event(call->status, 0, response);
  return 0;
}

/* 0x14c2e: a query's answer, an item at a time with commas between. */
int32_t scpi_format_response(scpi_port* output, scpi_response_item* item,
                             scpi_call* call) {
  int16_t offset = 0;
  for (;;) {
    int32_t error =
        item->format(output, call->response + offset, item->choices, call);
    if (error != 0) {
      return error;
    }
    offset += item->size;
    item++;
    if (item->format == 0) {
      return 0;
    }
    output->methods->put(output, ',');
  }
}

/* 0x14e0c: the prompt, with the last error where there is one; its first
 * argument is not used. */
void scpi_prompt(int32_t unused, int32_t error) {
  if (error != 0) {
    sprintf(scpi_prompt_text, "E%+04d> ", error);
    return;
  }
  const char* from = "scpi > ";
  char* to = scpi_prompt_text;
  while ((*to++ = *from++) != 0) {
  }
}

/* 0x14e40 */
scpi_port* scpi_session_init(void) {
  scpi_input_repeat = 0;
  scpi_input_end = scpi_input_line;
  scpi_input_next = scpi_input_line;
  scpi_input_line[0] = 0;
  scpi_port_open();
  scpi_prompt(0, 0);
  port_update_rqs();
  return &console_port;
}

/* 0x14ff2: the status byte's bit 6, by its others that are enabled; the
 * two are widened with their signs, so that bit 7 set in both counts. */
void port_update_rqs(void) {
  if (((int8_t)status_byte & (int8_t)service_request_enable & ~0x40) != 0) {
    status_byte |= 0x40;
  } else {
    status_byte &= ~0x40;
  }
}

/* 0x14d8a: asks the settings' server for a number: the one given, or, for
 * a parameter that was a word, MINimum or MAXimum, the setting's. */
void scpi_numeric_set(const void* descriptor, int32_t index, int16_t kind,
                      int16_t bound, float real, int32_t integer) {
  const number_setting* setting = descriptor;
  if (kind == PARAMETER_BOUND) {
    const uint32_t* limits =
        bound == BOUND_MINIMUM ? setting->minimum : setting->maximum;
    if (setting->is_integer != 0) {
      pllc_request_c(setting, index, limits[index], 0);
    } else {
      pllc_request_c(setting, index, 0, (const float*)&limits[index]);
    }
  } else if (setting->is_integer != 0) {
    pllc_request_c(setting, index, integer, 0);
  } else {
    pllc_request_c(setting, index, 0, &real);
  }
}

/* 0x150f4: a choice's request. */
void pllc_request_a(const void* setting, uint8_t index, uint8_t choice) {
  settings_request request;
  request.kernel[1] = 0;
  request.setting = (uint8_t*)setting;
  request.index = index;
  request.source = 0;
  request.choice = choice;
  request_and_wait(pllc_exchange, &request);
}

/* 0x15126: an action's. */
void pllc_request_b(const void* setting, uint8_t index) {
  settings_request request;
  request.kernel[1] = 0;
  request.setting = (uint8_t*)setting;
  request.index = index;
  request.source = 0;
  request_and_wait(pllc_exchange, &request);
}

/* 0x15152: a number's.  Of an integer the real is read from address 0. */
void pllc_request_c(const void* setting, uint8_t index, int32_t integer,
                    const float* real) {
  settings_request request;
  request.kernel[1] = 0;
  request.setting = (uint8_t*)setting;
  request.index = index;
  request.source = 0;
  request.form = 1;
  request.integer = integer;
  request.real = *(const volatile uint32_t*)real;
  request_and_wait(pllc_exchange, &request);
}

/* 0x15216: the SCPI task, until :SYSTem:LANGuage ends it for pForth. */
void scpi_task_run(void) {
  void* arena;
  uint8_t error = psos_service_8(ARENA_BYTES, 0, 1, 0, (uint32_t*)&arena);
  if (error != 0) {
    console_printf("scpi: alloc_seg error %#0x\n", error);
    return;
  }
  scpi_port* port = scpi_session_init();
  if (port == 0) {
    console_put_string("scpi: error opening stream\n");
    return;
  }
  scpi_interpret(port, port, arena, ARENA_BYTES, scpi_trees[1], scpi_trees[0],
                 status_model_handle, 0);
  psos_free_segment(arena);
  port->methods->close(port);
  spoo_run(console_init, 0, 0, 0);
  psos_delete(0);
}

/* 0x15314 */
uint32_t status_clear(void) {
  status_clear_events(status_model_handle);
  return 0;
}

/* 0x15326: the bits of a value that a register of the model has, for *ESE
 * and *SRE. */
uint32_t status_enable_mask(uint32_t reg, uint32_t value) {
  uint32_t bits = 0;
  switch (reg) {
    case 0:
      bits = 0xbf;
      break;
    case 1:
      bits = 0xff;
      break;
    case 2:
    case 3:
      bits = 0x7fff;
      break;
  }
  return bits & value;
}

/* 0x15362: the status model: the status byte, and under it the event
 * register, one whose condition bit 10 is kept, and one more. */
uint32_t status_init(void) {
  uint32_t error =
      status_create(&status_model_handle, 4, 8, status_conditions, 0);
  if (error != 0) {
    return error;
  }
  status_register_setup(status_model_handle, 0, 0, 0, 0, 0, console_port_get());
  status_register_setup(status_model_handle, 1, 0x7fff, 0, 0, 0x20, 0);
  status_register_setup(status_model_handle, 2, 0, 0x400, 0, 0x80, 0);
  status_register_setup(status_model_handle, 3, 0x7fff, 0, 0, 4, 0);
  status_register_set_enable(status_model_handle, 0, 0x80);
  status_register_set_enable(status_model_handle, 2, 0x400);
  status_clear_bit(status_model_handle, 7);
  status_clear_bit(status_model_handle, 8);
  return 0;
}

/* 0x15780: the switch's sample, as :SAMPle:BOOLean set it. */
int32_t scpi_query_SAMPle_BOOLean(void* parameters, void* response,
                                  void* call) {
  *(uint16_t*)response = sample_boolean;
  return 0;
}
