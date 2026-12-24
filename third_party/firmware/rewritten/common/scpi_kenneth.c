/* The SCPI :KENneth tree (docs/scpi/README.md): its handlers, written by
 * hand in place of the decompiler's (docs/firmware/rewrite.md,
 * "Hand-written C"; docs/firmware/modules.md,
 * `applications/scpi/handlers/kenneth`).  The exported C includes this
 * file after its own, so the types and prototypes it declares are in
 * scope; each function here keeps its generated prototype.  :KENneth is
 * the holdover time uncertainty's (docs/scpi/undocumented.md,
 * ":KENneth"), the Z3801A's :ROSCillator:HOLDover:TUNCertainty
 * (097-z3801-01, table 4-2, page 4-9). */

/* :KENneth:PREDicted?'s response: the time error a day's holdover is
 * expected to bring, and whether in holdover (its node's items at
 * scpi_node_KENneth_PREDicted). */
typedef struct scpi_kenneth_predicted {
  scpi_float_resolution error; /* +0x00 */
  int16_t holdover;            /* +0x06 */
} scpi_kenneth_predicted;

/* :KENneth:PREDicted?: from startup PLL on; -230, Data corrupt or stale,
 * before.  The image tests the result's low byte
 * (scpi_query_KENneth_PREDicted+0x36). */
int32_t scpi_query_KENneth_PREDicted(void* parameters, void* response,
                                     scpi_call* call) {
  scpi_kenneth_predicted* predicted = response;
  int8_t resolution;
  uint8_t holdover;
  uint16_t sr = set_interrupt_mask(CPU_IPL_1);
  uint8_t known =
      kenneth_predicted_get(&predicted->error.value, &resolution, &holdover);

  set_interrupt_mask(sr);
  if (known != 0) {
    /* A power of ten, signed (scpi_query_KENneth_PREDicted+0x3e). */
    predicted->error.resolution = resolution;
    predicted->holdover = holdover;
    return 0;
  }
  return scpi_query_failed(STATUS_DATA_CORRUPT_OR_STALE, call);
}

/* :KENneth:PREDicted:DURation: the number, or MAX or MIN, to pllc. */
int32_t scpi_set_KENneth_PREDicted_DURation(void* parameters, void* response,
                                            scpi_call* call) {
  scpi_long_parameter* duration = parameters;

  scpi_numeric_set(&scpi_param_KENneth_PREDicted_DURation, 0, duration->kind,
                   duration->keyword, 0, duration->value,
                   scpi_input_source(call->input));
  return 0;
}

/* :KENneth:PREDicted:DURation?: the duration, or its MAX or MIN, as a
 * long. */
int32_t scpi_query_KENneth_PREDicted_DURation(void* parameters, void* response,
                                              scpi_call* call) {
  scpi_long_parameter* bound = parameters;
  int32_t* duration = response;

  *duration = float_to_integer(scpi_numeric_get(
      &scpi_param_KENneth_PREDicted_DURation, 0, bound->kind, bound->keyword));
  return 0;
}

/* :KENneth:PRESent?: the time error in holdover or its recovery; -221,
 * Settings conflict, else.  The image tests the result's low
 * byte (scpi_query_KENneth_PRESent+0x30). */
int32_t scpi_query_KENneth_PRESent(void* parameters, void* response,
                                   scpi_call* call) {
  scpi_float_resolution* error = response;
  int8_t resolution;
  uint16_t sr = set_interrupt_mask(CPU_IPL_1);
  bool in_holdover = kenneth_present_get(&error->value, &resolution);

  set_interrupt_mask(sr);
  if (in_holdover) {
    /* A power of ten, signed. */
    error->resolution = resolution;
    return 0;
  }
  return scpi_query_failed(STATUS_SETTINGS_CONFLICT, call);
}
