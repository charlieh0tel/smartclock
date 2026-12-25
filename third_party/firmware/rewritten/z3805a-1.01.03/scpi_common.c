/* From the 58503B 1.01.04's rewritten/scpi_common.c, the Z3805A 1.01.03's
 * own beside common/'s: of its functions, those the Z3805A 1.01.03's code
 * carries identical or relocated
 * (docs/records/firmware-z3805a-1.01.03-waves.md, "The link list").  Its
 * comments' addresses are the Z3805A 1.01.03's, but where they name another
 * image.  Each keeps its generated prototype. */

/* Sets a register's enable, through pllc, from a mask within the
 * register's bounds, else reports -222. */
static void scpi_common_enable_set(int16_t index,
                                   const scpi_word_parameter* mask,
                                   const scpi_call* call) {
  if (scpi_check_range(status_register_layouts[index].minimum, mask->value,
                       status_register_layouts[index].maximum,
                       scpi_input_source(call->input)) != 0) {
    pllc_request_c(&scpi_param_STATus_ENABle, index, mask->value, 0,
                   scpi_input_source(call->input));
    status_register_set_enable(status_object, index,
                               nv_settings.status_enable[index]);
  }
}

/* A register's enable, reporting a device-specific error where it
 * differs from nv_settings'. */
static void scpi_common_enable_query(int16_t index, int16_t* enable,
                                     scpi_port* input) {
  status_register_get_enable(status_object, index, (uint16_t*)enable);
  if (*enable != nv_settings.status_enable[index]) {
    status_report_from(STATUS_DEVICE_SPECIFIC_ERROR, scpi_input_source(input));
  }
}

/* *ESE: the Standard Event register's enable (0x2afb2). */
int32_t scpi_set_common_ESE(void* parameters, void* response, scpi_call* call) {
  scpi_common_enable_set(SCPI_COMMON_STANDARD_EVENT, parameters, call);
  return 0;
}

/* *ESE? (0x2b038). */
int32_t scpi_query_common_ESE(void* parameters, void* response,
                              scpi_call* call) {
  scpi_common_enable_query(SCPI_COMMON_STANDARD_EVENT, response, call->input);
  return 0;
}

/* *SRE: the service request enable (0x2b12a). */
int32_t scpi_set_common_SRE(void* parameters, void* response, scpi_call* call) {
  scpi_common_enable_set(SCPI_COMMON_STATUS_BYTE, parameters, call);
  return 0;
}

/* *SRE? (0x2b1ac). */
int32_t scpi_query_common_SRE(void* parameters, void* response,
                              scpi_call* call) {
  scpi_common_enable_query(SCPI_COMMON_STATUS_BYTE, response, call->input);
  return 0;
}

/* *TST?: runs the self-tests, test 0, through pllc; their result, 0
 * for passed (0x2b20a). */
int32_t scpi_query_common_TST(void* parameters, void* response,
                              scpi_call* call) {
  static const uint8_t ALL_TESTS = 0;

  pllc_request_b(&scpi_action_self_test, ALL_TESTS,
                 scpi_input_source(call->input));
  *(uint32_t*)response = selftest.result;
  return 0;
}

/* *OPC?: "1"; the 58503B's own, common/'s C, which its code pairs
 * changed (0x2b118). */
int32_t scpi_query_common_OPC(void* parameters, void* response,
                              scpi_call* call) {
  const char** text = response;

  *text = "1";
  return 0;
}

/* *IDN?: the maker, model, serial number and firmware revision with the
 * hardware suffix, in the source's text buffer, as counted text
 * (0x2b09a). */
int32_t scpi_query_common_IDN(void* parameters, void* response,
                              scpi_call* call) {
  scpi_token_string* identification = response;
  const uint8_t source = scpi_input_source(call->input);

  sprintf(scpi_response_texts[source], "SYMMETRICOM,%s,%s,%s-%c", idn_model,
          idn_serial, RECORDS_FIRMWARE_REVISION, idn_suffix);
  identification->text = scpi_response_texts[source];
  identification->length = scpi_engine_length(scpi_response_texts[source]);
  return 0;
}
