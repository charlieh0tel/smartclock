/* From the 58503B 1.01.04's rewritten/scpi_status.c, the Z3805A 1.01.03's
 * own beside common/'s: of its functions, those the Z3805A 1.01.03's code
 * carries identical or relocated
 * (docs/records/firmware-z3805a-1.01.03-waves.md, "The link list").  Its
 * comments' addresses are the Z3805A 1.01.03's, but where they name another
 * image.  Each keeps its generated prototype. */

/* The first register with transition filters, :OPERation
 * (status_register_index STATUS_OPERATION); nv_settings' filters start
 * with it. */
static const int16_t SCPI_STATUS_FIRST_FILTERED = 2;

/* A mask or filter value as the parser leaves it: its kind, then a
 * decimal number as a short or a non-decimal one (#H, #Q, #B) as a
 * long. */
typedef struct scpi_status_number {
  int16_t kind; /* +0x00: SCPI_PARAMETER_DECIMAL or _NON_DECIMAL */
  union {
    int16_t decimal;      /* +0x02 */
    uint32_t non_decimal; /* +0x02 */
  };
} scpi_status_number;

/* A register's setter's parameters: its index and the value. */
typedef struct scpi_status_setting {
  int16_t index;             /* +0x00 */
  scpi_status_number number; /* +0x02 */
} scpi_status_setting;

/* :OPERation:HARDware's setter's parameters. */
typedef struct scpi_status_hardware_setting {
  int16_t operation;           /* +0x00 */
  scpi_status_setting setting; /* +0x02 */
} scpi_status_hardware_setting;

/* The value of a mask or filter; one of another kind leaves *value, the
 * setter's entry D2. */
static void scpi_status_value(const scpi_status_setting* given,
                              int16_t* value) {
  if (given->number.kind == SCPI_PARAMETER_NON_DECIMAL) {
    *value = (int16_t)given->number.non_decimal;
  } else if (given->number.kind == SCPI_PARAMETER_DECIMAL) {
    *value = given->number.decimal;
  }
}

/* Whether a register's value is within its bounds, reporting -222 when
 * it is not. */
static bool scpi_status_in_range(const scpi_status_setting* given,
                                 int16_t value, const scpi_call* call) {
  return scpi_check_range(status_register_layouts[given->index].minimum, value,
                          status_register_layouts[given->index].maximum,
                          scpi_input_source(call->input));
}

/* Reports a device-specific error where a register's word read back
 * differs from nv_settings'. */
static void scpi_status_verify(uint16_t word, uint32_t saved,
                               const scpi_call* call) {
  if (word != saved) {
    status_report_from(STATUS_DEVICE_SPECIFIC_ERROR,
                       scpi_input_source(call->input));
  }
}

/* Sets a register's enable, through pllc, as nv_settings keeps it. */
static void scpi_status_enable_set(const scpi_status_setting* given,
                                   int16_t value, const scpi_call* call) {
  scpi_status_value(given, &value);
  if (scpi_status_in_range(given, value, call)) {
    pllc_request_c(&scpi_param_STATus_ENABle, given->index, value, 0,
                   scpi_input_source(call->input));
    status_register_set_enable(status_object, given->index,
                               nv_settings.status_enable[given->index]);
  }
}

/* A register's enable, checked against nv_settings'. */
static void scpi_status_enable_query(const scpi_status_query* given,
                                     uint16_t* enable, const scpi_call* call) {
  status_register_get_enable(status_object, given->index, enable);
  scpi_status_verify(*enable, nv_settings.status_enable[given->index], call);
}

/* Sets a register's positive transition filter. */
static void scpi_status_positive_set(const scpi_status_setting* given,
                                     int16_t value, const scpi_call* call) {
  scpi_status_value(given, &value);
  if (scpi_status_in_range(given, value, call)) {
    pllc_request_c(&scpi_param_STATus_PTRansition,
                   given->index - SCPI_STATUS_FIRST_FILTERED, value, 0,
                   scpi_input_source(call->input));
    status_register_set_ptr(
        status_object, given->index,
        nv_settings.status_positive_transition[given->index -
                                               SCPI_STATUS_FIRST_FILTERED]);
  }
}

/* A register's positive transition filter, checked against
 * nv_settings'. */
static void scpi_status_positive_query(const scpi_status_query* given,
                                       uint16_t* filter,
                                       const scpi_call* call) {
  status_register_get_ptr(status_object, given->index, filter);
  scpi_status_verify(
      *filter,
      nv_settings.status_positive_transition[given->index -
                                             SCPI_STATUS_FIRST_FILTERED],
      call);
}

/* Sets a register's negative transition filter. */
static void scpi_status_negative_set(const scpi_status_setting* given,
                                     int16_t value, const scpi_call* call) {
  scpi_status_value(given, &value);
  if (scpi_status_in_range(given, value, call)) {
    pllc_request_c(&scpi_param_STATus_NTRansition,
                   given->index - SCPI_STATUS_FIRST_FILTERED, value, 0,
                   scpi_input_source(call->input));
    status_register_set_ntr(
        status_object, given->index,
        nv_settings.status_negative_transition[given->index -
                                               SCPI_STATUS_FIRST_FILTERED]);
  }
}

/* A register's negative transition filter, checked against
 * nv_settings'. */
static void scpi_status_negative_query(const scpi_status_query* given,
                                       uint16_t* filter,
                                       const scpi_call* call) {
  status_register_get_ntr(status_object, given->index, filter);
  scpi_status_verify(
      *filter,
      nv_settings.status_negative_transition[given->index -
                                             SCPI_STATUS_FIRST_FILTERED],
      call);
}

/* :STATus:OPERation:ENABle and its kind (0x2b32c). */
int32_t scpi_set_STATus_OPERation_ENABle(void* parameters, void* response,
                                         scpi_call* call) {
  /* The caller's D2: the value for a kind neither decimal nor
   * non-decimal, which the parser never gives (0x2b334 to 0x2b34e). */
  int16_t entry_d2 = (int16_t)CPU_CALLERS_REGISTER(int32_t, "d2");
  const scpi_status_setting* given = parameters;

  scpi_status_enable_set(given, entry_d2, call);
  return 0;
}

/* :STATus:OPERation:ENABle? and its kind (0x2b3e6). */
int32_t scpi_query_STATus_OPERation_ENABle(void* parameters, void* response,
                                           scpi_call* call) {
  const scpi_status_query* given = parameters;

  scpi_status_enable_query(given, response, call);
  return 0;
}

/* :STATus:OPERation:PTRansition and its kind (0x2b43a). */
int32_t scpi_set_STATus_OPERation_PTRansition(void* parameters, void* response,
                                              scpi_call* call) {
  /* The caller's D2: the value for a kind neither decimal nor
   * non-decimal, which the parser never gives (0x2b334 to 0x2b34e). */
  int16_t entry_d2 = (int16_t)CPU_CALLERS_REGISTER(int32_t, "d2");
  const scpi_status_setting* given = parameters;

  scpi_status_positive_set(given, entry_d2, call);
  return 0;
}

/* :STATus:OPERation:PTRansition? and its kind (0x2b4f8). */
int32_t scpi_query_STATus_OPERation_PTRansition(void* parameters,
                                                void* response,
                                                scpi_call* call) {
  const scpi_status_query* given = parameters;

  scpi_status_positive_query(given, response, call);
  return 0;
}

/* :STATus:OPERation:NTRansition and its kind (0x2b54c). */
int32_t scpi_set_STATus_OPERation_NTRansition(void* parameters, void* response,
                                              scpi_call* call) {
  /* The caller's D2: the value for a kind neither decimal nor
   * non-decimal, which the parser never gives (0x2b334 to 0x2b34e). */
  int16_t entry_d2 = (int16_t)CPU_CALLERS_REGISTER(int32_t, "d2");
  const scpi_status_setting* given = parameters;

  scpi_status_negative_set(given, entry_d2, call);
  return 0;
}

/* :STATus:OPERation:NTRansition? and its kind (0x2b60a). */
int32_t scpi_query_STATus_OPERation_NTRansition(void* parameters,
                                                void* response,
                                                scpi_call* call) {
  const scpi_status_query* given = parameters;

  scpi_status_negative_query(given, response, call);
  return 0;
}

/* :STATus:OPERation:HARDware:ENABle (0x2b6a2). */
int32_t scpi_set_STATus_OPERation_HARDware_ENABle(void* parameters,
                                                  void* response,
                                                  scpi_call* call) {
  /* The caller's D2: the value for a kind neither decimal nor
   * non-decimal, which the parser never gives (0x2b334 to 0x2b34e). */
  int16_t entry_d2 = (int16_t)CPU_CALLERS_REGISTER(int32_t, "d2");
  const scpi_status_hardware_setting* given = parameters;

  scpi_status_enable_set(&given->setting, entry_d2, call);
  return 0;
}

/* :STATus:OPERation:HARDware:ENABle? (0x2b764). */
int32_t scpi_query_STATus_OPERation_HARDware_ENABle(void* parameters,
                                                    void* response,
                                                    scpi_call* call) {
  const scpi_status_hardware_query* given = parameters;

  scpi_status_enable_query(&given->query, response, call);
  return 0;
}

/* :STATus:OPERation:HARDware:PTRansition (0x2b7bc). */
int32_t scpi_set_STATus_OPERation_HARDware_PTRansition(void* parameters,
                                                       void* response,
                                                       scpi_call* call) {
  /* The caller's D2: the value for a kind neither decimal nor
   * non-decimal, which the parser never gives (0x2b334 to 0x2b34e). */
  int16_t entry_d2 = (int16_t)CPU_CALLERS_REGISTER(int32_t, "d2");
  const scpi_status_hardware_setting* given = parameters;

  scpi_status_positive_set(&given->setting, entry_d2, call);
  return 0;
}

/* :STATus:OPERation:HARDware:PTRansition? (0x2b882). */
int32_t scpi_query_STATus_OPERation_HARDware_PTRansition(void* parameters,
                                                         void* response,
                                                         scpi_call* call) {
  const scpi_status_hardware_query* given = parameters;

  scpi_status_positive_query(&given->query, response, call);
  return 0;
}

/* :STATus:OPERation:HARDware:NTRansition (0x2b8da). */
int32_t scpi_set_STATus_OPERation_HARDware_NTRansition(void* parameters,
                                                       void* response,
                                                       scpi_call* call) {
  /* The caller's D2: the value for a kind neither decimal nor
   * non-decimal, which the parser never gives (0x2b918 to 0x2b932). */
  int16_t entry_d2 = (int16_t)CPU_CALLERS_REGISTER(int32_t, "d2");
  const scpi_status_hardware_setting* given = parameters;

  scpi_status_negative_set(&given->setting, entry_d2, call);
  return 0;
}

/* :STATus:OPERation:HARDware:NTRansition? (0x2b9a0). */
int32_t scpi_query_STATus_OPERation_HARDware_NTRansition(void* parameters,
                                                         void* response,
                                                         scpi_call* call) {
  const scpi_status_hardware_query* given = parameters;

  scpi_status_negative_query(&given->query, response, call);
  return 0;
}
