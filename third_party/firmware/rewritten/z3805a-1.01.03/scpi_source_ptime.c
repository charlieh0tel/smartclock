/* scpi_source_ptime.c's function the function check finds the
 * decompiler's reading wrong for in the Z3805A 1.01.03, the Z3815A
 * 4010's C, whose code this image's is but for its addresses
 * (docs/records/firmware-z3805a-1.01.03-waves.md, "What failed").  Written by
 * hand in place of the decompiler's (docs/firmware/rewrite.md, "Hand-written
 * C"); it keeps its generated prototype. With them, from the 58503B 1.01.04's
 * and the Z3815A 4010's C, the functions this image's code carries identical or
 * relocated (docs/records/firmware-z3805a-1.01.03-waves.md, "The link list"),
 * their comments' addresses this image's but where they name another image. */

/* :PTIMe:TDATe:DEFault?, :TDATe:GPS? and :TDATe:UTC?: the clock's year,
 * month, day, hour, minute and second, in the clock's timescale, or
 * converted to GPS or UTC, by the node's path word, from the one the
 * clock keeps, UTC while nv_settings.gps_utc is set; as :PTIMe:DATE?,
 * -230, Data corrupt or stale, while get_date_time gives 1 (0x2f76a). */
int32_t scpi_query_SOURce_PTIMe_TDATe_DEFault(void* parameters, void* response,
                                              scpi_call* call) {
  const int16_t* path = parameters;
  scpi_source_ptime_fields* fields = response;
  clock_long date;
  time_of_day time;

  if ((uint8_t)get_date_time(&date.bits, &time) != 0) {
    return scpi_query_failed(STATUS_DATA_CORRUPT_OR_STALE, call);
  }
  if (*path == SCPI_SOURCE_PTIME_TDATE_GPS && nv_settings.gps_utc != 0) {
    utc_to_gps(&date.bits, &time);
  } else if (*path == SCPI_SOURCE_PTIME_TDATE_UTC && nv_settings.gps_utc == 0) {
    gps_to_utc(&date.bits, &time);
  }
  scpi_source_ptime_date_items(&date.date, &fields[0]);
  fields[1].first.value = time.hour;
  fields[1].second.value = time.minute;
  fields[1].third.value = time.second;
  return 0;
}

/* The SCPI task's event the SCI's transmit interrupt signals at the end
 * of the time code, as pllc does when a request is done (0x2fa9e). */
static const uint32_t SCPI_SOURCE_PTIME_SENT_EVENT = 0x20;

/* :PTIMe:LEAPsecond:DATE?: the pending leap second's year, month and
 * day; -230, Data corrupt or stale, with none pending (0x2f8e2). */
int32_t scpi_query_SOURce_PTIMe_LEAPsecond_DATE(void* parameters,
                                                void* response,
                                                scpi_call* call) {
  uint16_t sr = enter_supervisor_mode();
  uint8_t pending = nv_settings.leap_pending;
  clock_long date = {.bits = nv_settings.leap_date};

  set_interrupt_mask(sr);
  if (pending != 0) {
    scpi_source_ptime_date_items(&date.date, response);
  } else {
    return scpi_query_failed(STATUS_DATA_CORRUPT_OR_STALE, call);
  }
  return 0;
}

/* :PTIMe:LEAPsecond:DURation?: the seconds in the pending leap second's
 * minute; -230, Data corrupt or stale, with none pending (0x2f94a). */
int32_t scpi_query_SOURce_PTIMe_LEAPsecond_DURation(void* parameters,
                                                    void* response,
                                                    scpi_call* call) {
  int16_t* duration = response;
  uint16_t sr = enter_supervisor_mode();
  uint8_t pending = nv_settings.leap_pending;
  int16_t seconds = (int16_t)nv_settings.leap_minute_length;

  set_interrupt_mask(sr);
  if (pending != 0) {
    *duration = seconds;
  } else {
    return scpi_query_failed(STATUS_DATA_CORRUPT_OR_STALE, call);
  }
  return 0;
}

/* :PTIMe:LEAPsecond:STATe? (0x2fa06). */
int32_t scpi_query_SOURce_PTIMe_LEAPsecond_STATe(void* parameters,
                                                 void* response,
                                                 scpi_call* call) {
  *(int16_t*)response = return_byte(nv_settings.leap_pending);
  return 0;
}

/* :PTIMe:FFOMerit? and :TFOMerit?, by the path word their nodes add, 0
 * and 1: the frequency figure of merit, -230, Data corrupt or stale,
 * while it is unknown; or the time figure of merit from pll.tfom
 * (0x31854; 097-z3801-01, table 4-2, page 4-6). */
int32_t scpi_query_SOURce_PTIMe_FFOMerit(void* parameters, void* response,
                                         scpi_call* call) {
  static const int16_t FREQUENCY = 0;
  int16_t* path_word = parameters;
  uint16_t* merit = response;

  if (*path_word == FREQUENCY) {
    frequency_figure_of_merit ffom;
    const uint8_t known = get_ffom(&ffom);

    if (known != 0) {
      *merit = (uint8_t)ffom;
    } else {
      return scpi_query_failed(STATUS_DATA_CORRUPT_OR_STALE, call);
    }
    return 0;
  }
  *merit = tfom_code(pll.tfom);
  return 0;
}

/* :PTIMe:TCODe:CONTinuous? (0x2fbcc). */
int32_t scpi_query_SOURce_PTIMe_TCODe_CONTinuous(void* parameters,
                                                 void* response,
                                                 scpi_call* call) {
  *(int16_t*)response = return_byte(tcode_continuous);
  return 0;
}

/* :PTIMe:TCODe:CONTinuous: whether the time code is sent each second, by
 * pllc (0x2fb9c). */
int32_t scpi_set_SOURce_PTIMe_TCODe_CONTinuous(void* parameters, void* response,
                                               scpi_call* call) {
  pllc_request_a(&scpi_param_SOURce_PTIMe_TCODe_CONTinuous, 0,
                 ((const scpi_word_parameter*)parameters)->value,
                 scpi_input_source(call->input));
  return 0;
}

/* Requests a sync in power-up or holdover recovery, else reports a
 * settings conflict (0x465de). */
void sync_immediate_request(int32_t index, int32_t source) {
  if (pll.stage == PLL_STAGE_POWERUP ||
      pll.stage == PLL_STAGE_HOLDOVER_RECOVERY) {
    pll.sync_requested = 1;
  } else {
    status_report_from(STATUS_SETTINGS_CONFLICT, source);
  }
}

/* :PTIMe:TZONe?: the time zone's hours and minutes, both negative west
 * of Greenwich (0x2fd60). */
int32_t scpi_query_SOURce_PTIMe_TZONe(void* parameters, void* response,
                                      scpi_call* call) {
  scpi_short_item* items = response;
  int8_t hours;
  int8_t minutes;
  int8_t sign =
      time_zone_split((int8_t)nv_settings.time_zone[0],
                      (int8_t)nv_settings.time_zone[1], &hours, &minutes);

  if (sign > 0) {
    items[0].value = hours;
    items[1].value = minutes;
  } else {
    items[0].value = -hours;
    items[1].value = -minutes;
  }
  return 0;
}

/* :PTIMe:TCODe:FORMat F1 or F2: T1 or T2, to pllc; another keyword
 * nothing (0x2fafc, its jump table at 0x2fb18). */
int32_t scpi_set_SOURce_PTIMe_TCODe_FORMat(void* parameters, void* response,
                                           scpi_call* call) {
  /* The image's mark for a keyword that has no format. */
  enum { NO_FORMAT = 7 };
  const scpi_word_parameter* format = parameters;
  timecode_format chosen;

  switch (format->value) {
    case SCPI_SOURCE_PTIME_F1:
      chosen = TIMECODE_T1;
      break;
    case SCPI_SOURCE_PTIME_F2:
      chosen = TIMECODE_T2;
      break;
    default:
      chosen = NO_FORMAT;
      break;
  }
  if (chosen != NO_FORMAT) {
    pllc_request_a(&scpi_param_SOURce_PTIMe_TCODe_FORMat, 0, chosen,
                   scpi_input_source(call->input));
  }
  return 0;
}

/* :PTIMe:TCODe? [F1|...]: the time code, sent in T1 for F1, T2 for
 * another choice, or with none in nv_settings.tcode_format, for a source
 * that may ask for it, waiting until the SCI's transmit interrupt signals
 * it gone and answering an empty text with the query word cleared, so
 * that scpi_interpret formats no response; else, or when tcode_request
 * refuses, -221, Settings conflict (0x2fa38, its jump table at 0x2fa80).
 * The Z3815A 4010's takes FL1 and FL2 too; tcode_request is passed the
 * source as well, which it does not read (0x2faa8). */
int32_t scpi_query_SOURce_PTIMe_TCODe(void* parameters, void* response,
                                      scpi_call* call) {
  const scpi_word_parameter* given = parameters;
  scpi_token_string* code = response;
  const request_source source = scpi_input_source(call->input);
  timecode_format format;
  uint32_t events;

  if (given->kind == SCPI_NONE) {
    format = nv_settings.tcode_format;
  } else if (given->value == SCPI_SOURCE_PTIME_F1) {
    format = TIMECODE_T1;
  } else {
    format = TIMECODE_T2;
  }
  if (tcode_query_allowed(source) != 0) {
    /* get_v's 1 and wait_v's 0s are as the image passes them. */
    psos_get_v(SCPI_SOURCE_PTIME_SENT_EVENT, 1, &events);
    if (tcode_request(format, source) != 0) {
      psos_wait_v(SCPI_SOURCE_PTIME_SENT_EVENT, 0, 0, &events);
      code->length = 0;
      call->query = 0;
      return 0;
    }
  }
  return scpi_query_failed(STATUS_SETTINGS_CONFLICT, call);
}

/* :PTIMe:TCODe:FORMat?: F1 for T1, and for T2 with its test prefix or a
 * format past FL3; F2, FL1, FL2 or FL3 for theirs (0x2fb56, its
 * jump table at 0x2fb72).  The 58503A's leaves the response for any
 * but T1 and T2. */
int32_t scpi_query_SOURce_PTIMe_TCODe_FORMat(void* parameters, void* response,
                                             scpi_call* call) {
  int16_t* format = response;

  switch (nv_settings.tcode_format) {
    case TIMECODE_T1:
    case TIMECODE_T2_TEST:
    default:
      *format = SCPI_SOURCE_PTIME_F1;
      break;
    case TIMECODE_T2:
      *format = SCPI_SOURCE_PTIME_F2;
      break;
    case TIMECODE_FL1:
      *format = SCPI_SOURCE_PTIME_FL1;
      break;
    case TIMECODE_FL2:
      *format = SCPI_SOURCE_PTIME_FL2;
      break;
    case TIMECODE_FL3:
      *format = SCPI_SOURCE_PTIME_FL3;
      break;
  }
  return 0;
}

/* :PTIMe:UTC: whether the time given is UTC or GPS time, by pllc, then
 * :SYSTem:PON's action (0x2fdc2). */
int32_t scpi_set_SOURce_PTIMe_UTC(void* parameters, void* response,
                                  scpi_call* call) {
  pllc_request_a(&scpi_param_DIAGnostic_GPSystem_UTC, 0,
                 ((const scpi_word_parameter*)parameters)->value,
                 scpi_input_source(call->input));
  pllc_request_b(&scpi_action_SYSTem_PON, 0, scpi_input_source(call->input));
  return 0;
}

/* Whether a source may ask for a time code: always while it is not sent
 * continuously, else from source 0 alone (0x2fa20). */
uint8_t tcode_query_allowed(request_source source) {
  uint8_t allowed;

  if (tcode_continuous == 0 || source == REQUEST_SOURCE_SCPI) {
    allowed = 1;
  } else {
    allowed = 0;
  }
  return allowed;
}

/* Acknowledges a leap second, from holdover to normal PLL (0x47a90). */
void leap_ack_request(int32_t index, int32_t source) {
  if (pll.stage >= PLL_STAGE_HOLDOVER && pll.stage <= PLL_STAGE_NORMAL_PLL) {
    pll.leap_ack_requested = 1;
  }
}
