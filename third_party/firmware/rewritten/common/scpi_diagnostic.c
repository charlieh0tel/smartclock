/* The SCPI :DIAGnostic tree (docs/scpi/README.md): its handlers, and the
 * hooks and actions pllc runs for its settings, written by hand in place
 * of the decompiler's (docs/firmware/rewrite.md, "Hand-written C";
 * docs/firmware/modules.md, `applications/scpi/handlers/diagnostic`).
 * 097-z3801-01, table 4-2, documents :IDENtification:GPSystem?,
 * :LIFetime:COUNt?, :LOG, :ROSCillator:EFControl and :QUERy:RESPonse?;
 * the rest are undocumented.  The exported C includes this file after
 * its own, so the types and prototypes it declares are in scope; each
 * function here keeps its generated prototype. */

/* A string parameter: its kind, then as scpi_parse_string gives it. */
typedef struct scpi_diagnostic_string {
  int16_t kind;                   /* +0x00 */
  scpi_engine_string_value value; /* +0x02 */
} scpi_diagnostic_string;

/* :DIAGnostic:GPSystem:POSition:DEGRees? LATitude|LONGitude, mas: the
 * angle as hemisphere, degrees, minutes and seconds. */
int32_t scpi_query_DIAGnostic_GPSystem_POSition_DEGRees(void* parameters,
                                                        void* response,
                                                        scpi_call* call) {
  /* The axis's choice
   * (scpi_choices_query_DIAGnostic_GPSystem_POSition_DEGRees_1) and the
   * hemisphere's
   * (scpi_choices_response_DIAGnostic_GPSystem_POSition_DEGRees_1). */
  enum { LATITUDE = 0 };
  enum { NORTH = 0, SOUTH = 1, EAST = 2, WEST = 3 };
  const struct {
    int16_t axis_kind; /* +0x00 */
    int16_t axis;      /* +0x02 */
    int16_t mas_kind;  /* +0x04 */
    int32_t mas;       /* +0x06 */
  }* given = parameters;
  struct {
    int16_t hemisphere;            /* +0x00 */
    scpi_short_item degrees;       /* +0x02 */
    scpi_short_item minutes;       /* +0x06 */
    scpi_diagnostic_float seconds; /* +0x0a */
  }* angle = response;
  uint16_t degrees;
  uint8_t minutes;
  double seconds;

  if (given->mas < 0) {
    if (given->axis == LATITUDE) {
      angle->hemisphere = SOUTH;
    } else {
      angle->hemisphere = WEST;
    }
  } else {
    if (given->axis == LATITUDE) {
      angle->hemisphere = NORTH;
    } else {
      angle->hemisphere = EAST;
    }
  }
  mas_to_dms(labs(given->mas), &degrees, &minutes, &seconds);
  angle->degrees.value = degrees;
  angle->minutes.value = minutes;
  angle->seconds.value = double_to_float(seconds);
  return 0;
}

/* :DIAGnostic:GPSystem:POSition:MSEConds? hemisphere, degrees, minutes,
 * seconds: the angle in milliarcseconds, negative south and west;
 * -222 for a negative part. */
int32_t scpi_query_DIAGnostic_GPSystem_POSition_MSEConds(void* parameters,
                                                         void* response,
                                                         scpi_call* call) {
  /* The hemisphere's choice
   * (scpi_choices_response_DIAGnostic_GPSystem_POSition_DEGRees_1). */
  enum { SOUTH = 1, WEST = 3 };
  const struct {
    int16_t hemisphere_kind; /* +0x00 */
    int16_t hemisphere;      /* +0x02 */
    int16_t degrees_kind;    /* +0x04 */
    int16_t degrees;         /* +0x06 */
    int16_t degrees_unit;    /* +0x08 */
    int16_t minutes_kind;    /* +0x0a */
    int16_t minutes;         /* +0x0c */
    int16_t minutes_unit;    /* +0x0e */
    int16_t seconds_kind;    /* +0x10 */
    double seconds;          /* +0x12 */
  }* given = parameters;
  scpi_diagnostic_long* angle = response;
  int32_t mas;

  /* double_compare(0, x) is negative when x < 0. */
  if (given->degrees < 0 || given->minutes < 0 ||
      double_compare(0.0, given->seconds) < 0) {
    return scpi_query_failed(STATUS_DATA_OUT_OF_RANGE, call);
  }
  dms_to_mas(&mas, given->degrees, given->minutes, given->seconds);
  if (given->hemisphere == SOUTH || given->hemisphere == WEST) {
    mas = -mas;
  }
  angle->value = mas;
  return 0;
}

/* Writes the identification record, reporting a memory error if the
 * write fails. */
static void scpi_diagnostic_identification_write(scpi_port* input) {
  if (identification_record_write() == 0) {
    status_report_from(STATUS_MEMORY_ERROR, scpi_input_source(input));
  }
}

/* Copies a text that fits, with its NUL. */
static void scpi_diagnostic_copy(char* destination, const char* text) {
  uint8_t index;

  for (index = 0; text[index] != 0; index++) {
    destination[index] = text[index];
  }
  destination[index] = 0;
}

/* :DIAGnostic:IDENtification:HARDware: the hardware suffix, a character
 * or none; -223 for more. */
int32_t scpi_set_DIAGnostic_IDENtification_HARDware(void* parameters,
                                                    void* response,
                                                    scpi_call* call) {
  static const int32_t SUFFIX_LONGEST = 1;
  const scpi_diagnostic_string* given = parameters;

  if (scpi_engine_length(given->value.text) > SUFFIX_LONGEST) {
    status_report_from(STATUS_TOO_MUCH_DATA, scpi_input_source(call->input));
    return 0;
  }
  idn_suffix = given->value.text[0];
  scpi_diagnostic_identification_write(call->input);
  return 0;
}

/* :DIAGnostic:IDENtification:MODel: the model, up to 17 characters;
 * -223 for more. */
int32_t scpi_set_DIAGnostic_IDENtification_MODel(void* parameters,
                                                 void* response,
                                                 scpi_call* call) {
  const scpi_diagnostic_string* given = parameters;

  if (scpi_engine_length(given->value.text) >= (int32_t)sizeof idn_model) {
    status_report_from(STATUS_TOO_MUCH_DATA, scpi_input_source(call->input));
    return 0;
  }
  scpi_diagnostic_copy(idn_model, given->value.text);
  scpi_diagnostic_identification_write(call->input);
  return 0;
}

/* :DIAGnostic:IDENtification:SERial: the serial number, up to 17
 * characters; -223 for more. */
int32_t scpi_set_DIAGnostic_IDENtification_SERial(void* parameters,
                                                  void* response,
                                                  scpi_call* call) {
  const scpi_diagnostic_string* given = parameters;

  if (scpi_engine_length(given->value.text) >= (int32_t)sizeof idn_serial) {
    status_report_from(STATUS_TOO_MUCH_DATA, scpi_input_source(call->input));
    return 0;
  }
  scpi_diagnostic_copy(idn_serial, given->value.text);
  scpi_diagnostic_identification_write(call->input);
  return 0;
}

/* :DIAGnostic:LIFetime:COUNt?: the days the receiver has run. */
int32_t scpi_query_DIAGnostic_LIFetime_COUNt(void* parameters, void* response,
                                             scpi_call* call) {
  scpi_diagnostic_long* count = response;

  count->value = lifetime.count;
  return 0;
}

/* :DIAGnostic:LOG:CLEar [count]: empties the event log, given its count
 * if one is given; -222 for a count not the log's, -300 for another
 * failure. */
int32_t scpi_set_DIAGnostic_LOG_CLEar(void* parameters, void* response,
                                      scpi_call* call) {
  const scpi_diagnostic_indexed_word* given = parameters;
  int16_t result;

  if (given->given.kind == SCPI_NONE) {
    result = log_erase_locked(scpi_input_source(call->input));
  } else {
    result =
        log_erase_checked(given->given.value, scpi_input_source(call->input));
  }
  switch (result) {
    case 0:
    case RECORDS_LOG_WRITE_FAILED:
      break;
    case RECORDS_LOG_COUNT_DIFFERS:
      status_report_from(STATUS_DATA_OUT_OF_RANGE,
                         scpi_input_source(call->input));
      break;
    default:
      status_report_from(STATUS_DEVICE_SPECIFIC_ERROR,
                         scpi_input_source(call->input));
      break;
  }
  return 0;
}

/* log_read's and log_entry_text's text and heading: array sizes, so
 * #define. */
#define SCPI_DIAGNOSTIC_LOG_TEXT_SIZE 255

#define SCPI_DIAGNOSTIC_LOG_HEADING_SIZE 27

/* :DIAGnostic:LOG:READ? [number] and :SLOG's: an entry, the newest when
 * none is given, as its heading, ": " and its text, in the source's
 * text buffer; -222 for a number outside the log. */
int32_t scpi_query_DIAGnostic_LOG_READ(void* parameters, void* response,
                                       scpi_call* call) {
  const scpi_diagnostic_indexed_word* given = parameters;
  char** entry = response;
  const uint8_t source = scpi_input_source(call->input);
  char text[SCPI_DIAGNOSTIC_LOG_TEXT_SIZE];
  char heading[SCPI_DIAGNOSTIC_LOG_HEADING_SIZE];

  scpi_response_texts[source][0] = heading[0] = text[0] = 0;
  int16_t entries = scpi_diagnostic_log_entries(given->index);

  if (entries > 0) {
    int16_t number;
    int16_t error;

    if (given->given.kind == SCPI_NONE) {
      number = entries;
    } else if (given->given.value < 1 || given->given.value > entries) {
      return scpi_query_failed(STATUS_DATA_OUT_OF_RANGE, call);
    } else {
      number = given->given.value;
    }
    if (given->index == SCPI_DIAGNOSTIC_EVENT_LOG) {
      error = log_read(number, text, heading);
    } else {
      error = log_entry_text(number, text, heading);
    }
    if (error == 0) {
      strcat(scpi_response_texts[source], heading);
      strcat(scpi_response_texts[source], ": ");
      strcat(scpi_response_texts[source], text);
      *entry = scpi_response_texts[source];
      return 0;
    }
  }
  return scpi_query_failed(STATUS_DEVICE_SPECIFIC_ERROR, call);
}

/* :DIAGnostic:OS:MEMory?: prints the kernel's memory report; an empty
 * response. */
int32_t scpi_query_DIAGnostic_OS_MEMory(void* parameters, void* response,
                                        scpi_call* call) {
  scpi_token_string* text = response;

  text->length = 0;
  os_memory_report(scpi_input_source(call->input));
  return 0;
}

/* :DIAGnostic:OS:PROCess?: prints the kernel's tasks; an empty response. */
int32_t scpi_query_DIAGnostic_OS_PROCess(void* parameters, void* response,
                                         scpi_call* call) {
  scpi_token_string* text = response;

  text->length = 0;
  os_process_report(scpi_input_source(call->input));
  return 0;
}

/* :DIAGnostic:OS:STACk?: prints the tasks' stacks; an empty response. */
int32_t scpi_query_DIAGnostic_OS_STACk(void* parameters, void* response,
                                       scpi_call* call) {
  scpi_token_string* text = response;

  text->length = 0;
  task_stack_report(scpi_input_source(call->input));
  return 0;
}

/* :DIAGnostic:PTIMe:TINTerval?: a time-interval reading, through pllc,
 * and its tag; -230 when it is not valid. */
int32_t scpi_query_DIAGnostic_PTIMe_TINTerval(void* parameters, void* response,
                                              scpi_call* call) {
  scpi_float_resolution* interval = response;

  pllc_request_b(&scpi_action_DIAGnostic_PTIMe_TINTerval, 0,
                 scpi_input_source(call->input));
  uint16_t sr = set_interrupt_mask(CPU_IPL_1);

  if (interval_reading.valid != 0) {
    interval->value = double_to_float(interval_reading.value);
    interval->resolution = interval_reading.tag;
  } else {
    set_interrupt_mask(sr);
    return scpi_query_failed(STATUS_DATA_CORRUPT_OR_STALE, call);
  }
  set_interrupt_mask(sr);
  return 0;
}

/* :DIAGnostic:SER1:RESTricted, by pllc. */
int32_t scpi_set_DIAGnostic_SER1_RESTricted(void* parameters, void* response,
                                            scpi_call* call) {
  const scpi_diagnostic_indexed_word* given = parameters;

  pllc_request_a(&scpi_param_DIAGnostic_SER1_RESTricted, 0, given->given.value,
                 scpi_input_source(call->input));
  return 0;
}

/* :DIAGnostic:SLOG:CLEar: empties the reset-cause log; -311 if it fails. */
int32_t scpi_set_DIAGnostic_SLOG_CLEar(void* parameters, void* response,
                                       scpi_call* call) {
  int16_t result = log_clear();

  if (result != 0) {
    status_report_from(STATUS_MEMORY_ERROR, scpi_input_source(call->input));
  }
  return 0;
}

/* :DIAGnostic:STATus:ERRor code: reports an error condition, 1 to
 * STATUS_INPUT_OVERRUN; -222 for another. */
int32_t scpi_set_DIAGnostic_STATus_ERRor(void* parameters, void* response,
                                         scpi_call* call) {
  const scpi_diagnostic_word* given = parameters;

  if (given->value > STATUS_NO_CONDITION &&
      given->value <= STATUS_INPUT_OVERRUN) {
    status_report_from(given->value, scpi_input_source(call->input));
  } else {
    status_report_from(STATUS_DATA_OUT_OF_RANGE,
                       scpi_input_source(call->input));
  }
  return 0;
}

/* :DIAGnostic:SYSTem:DOUTput: the kernel's debug output, at once and by
 * pllc. */
int32_t scpi_set_DIAGnostic_SYSTem_DOUTput(void* parameters, void* response,
                                           scpi_call* call) {
  const scpi_diagnostic_word* given = parameters;

  debug_enabled = given->value;
  pllc_request_a(&scpi_param_DIAGnostic_SYSTem_DOUTput, 0, given->value,
                 scpi_input_source(call->input));
  psos_debug_enabled = debug_enabled;
  psos_debug_output(psos_debug_enabled);
  return 0;
}

/* :DIAGnostic:SYSTem:PSTartup: pForth at start-up, by pllc. */
int32_t scpi_set_DIAGnostic_SYSTem_PSTartup(void* parameters, void* response,
                                            scpi_call* call) {
  const scpi_diagnostic_word* given = parameters;

  pllc_request_a(&scpi_param_DIAGnostic_SYSTem_PSTartup, 0, given->value,
                 scpi_input_source(call->input));
  return 0;
}

/* :DIAGnostic:TOFFset: a temporary hold, then the offset by pllc. */
int32_t scpi_set_DIAGnostic_TOFFset(void* parameters, void* response,
                                    scpi_call* call) {
  const scpi_diagnostic_numeric* given = parameters;

  pllc_request_b(&scpi_action_temporary_hold, 0,
                 scpi_input_source(call->input));
  scpi_numeric_set(&scpi_param_DIAGnostic_TOFFset, 0, given->kind, given->bound,
                   given->real_bits, 0, scpi_input_source(call->input));
  return 0;
}
