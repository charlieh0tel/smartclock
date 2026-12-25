/* scpi_source_pulse.c's functions that are this image's own: the rest are
 * common/scpi_source_pulse.c's, the same in every image
 * (docs/firmware/rewrite.md, "Shared C").  From the 58503A 3704's
 * rewritten/scpi_source_pulse.c: of its functions, those the Z3816A's code
 * carries (identical or relocated by image_diff, or changed with the same
 * instructions), with the static helpers they use, each the same here but
 * where its comment says otherwise (docs/firmware/z3816a-4001.md, "The link
 * check").  Its comments' addresses are the Z3816A's.  Written by hand in
 * place of the decompiler's (docs/firmware/rewrite.md, "Hand-written C"); each
 * keeps its generated prototype. */

/* :PULSe's done hook: programs the pulse from its settings, the start's
 * time and date each kept as three longs (0x4646c). */
void pulse_settings_done(void) {
  time_of_day start_time;
  calendar_date start_date;

  start_time.hour = (uint8_t)nv_settings.pulse_start_time[0];
  start_time.minute = (uint8_t)nv_settings.pulse_start_time[1];
  start_time.second = (uint8_t)nv_settings.pulse_start_time[2];
  start_time.reserved = 0;
  start_date.year = (uint16_t)nv_settings.pulse_start_date[0];
  start_date.month = (uint8_t)nv_settings.pulse_start_date[1];
  start_date.day = (uint8_t)nv_settings.pulse_start_date[2];
  pulse_program(start_time, start_date, nv_settings.pulse_state,
                nv_settings.pulse_period);
}

/* :PULSe:CONTinuous:STATe? (0x3d57e). */
int32_t scpi_query_SOURce_PULSe_CONTinuous_STATe(void* parameters,
                                                 void* response,
                                                 scpi_call* call) {
  int16_t* state = response;

  /* Sign-extended (0x3d584). */
  *state = (int8_t)nv_settings.pulse_state;
  return 0;
}

/* The start's date or time as response items, each long truncated to a
 * short. */
static void scpi_source_pulse_start_get(scpi_short_item* items,
                                        const int32_t* start) {
  items[0].value = (int16_t)start[0];
  items[1].value = (int16_t)start[1];
  items[2].value = (int16_t)start[2];
}

/* :PULSe:STARt:DATE? (0x3d612). */
int32_t scpi_query_SOURce_PULSe_STARt_DATE(void* parameters, void* response,
                                           scpi_call* call) {
  scpi_source_pulse_start_get(response, nv_settings.pulse_start_date);
  return 0;
}

/* :PULSe:STARt:TIME? (0x3d6b6). */
int32_t scpi_query_SOURce_PULSe_STARt_TIME(void* parameters, void* response,
                                           scpi_call* call) {
  scpi_source_pulse_start_get(response, nv_settings.pulse_start_time);
  return 0;
}
