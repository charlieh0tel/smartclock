/* gps_receiver.c's functions that are this image's own: the rest are
 * common/gps_receiver.c's, the same in every image (docs/firmware/rewrite.md,
 * "Shared C").  From the 58503A 3704's and the Z3815A 4010's
 * rewritten/gps_receiver.c: of its functions, those the Z3816A's code carries
 * (identical or relocated by image_diff, or changed with the same
 * instructions), with the static helpers they use, each the same here but
 * where its comment says otherwise (docs/firmware/z3816a-4001.md, "The link
 * check").  Its comments' addresses are the Z3816A's.  Written by hand in
 * place of the decompiler's (docs/firmware/rewrite.md, "Hand-written C"); each
 * keeps its generated prototype. */

/* The satellite a channel, 1 to gps.channel_count, tracks, when @@Ba
 * has come fresh and the channel's satellite is available for position;
 * else 0 (0x550c6). */
uint8_t channel_position_satellite(uint8_t channel) {
  oncore_channel_status* status = &gps.status.channels[channel - 1];

  if (gps.status_received == GPS_STATUS_FRESH &&
      (satellite_id_valid(SATELLITE_GPS, status->satellite) ||
       satellite_id_valid(SATELLITE_PSEUDOLITE, status->satellite)) &&
      status->mode == ONCORE_AVAILABLE_FOR_POSITION) {
    return status->satellite;
  }
  return 0;
}

/* Whether a channel uses the satellite for position (0x55112). */
bool satellite_used_for_position(uint8_t satellite) {
  if (satellite != 0) {
    for (uint8_t channel = 1; channel <= gps.channel_count; channel++) {
      if (channel_position_satellite(channel) == satellite) {
        return 1;
      }
    }
  }
  return 0;
}

/* The GPS satellites, and the pseudolites, the channels use for
 * position, counted and as sets if asked; false before @@Ba has come
 * (0x5524c). */
bool satellites_in_use(uint8_t* count, uint8_t* pseudolite_count, uint32_t* set,
                       uint8_t* pseudolite_set) {
  if (gps.status_received == GPS_STATUS_NONE) {
    return false;
  }
  uint8_t channel = 1;
  uint32_t used = 0;
  uint8_t pseudolites_used = 0;

  for (; channel <= gps.channel_count; channel++) {
    const uint8_t satellite = channel_position_satellite(channel);

    if (satellite == 0) {
      continue;
    }
    if (satellite <= GPS_LAST_SATELLITE) {
      satellite_add_to_set(SATELLITE_GPS, satellite, &used);
    } else {
      satellite_add_to_set(SATELLITE_PSEUDOLITE, satellite, &pseudolites_used);
    }
  }
  *count = count_bits(used);
  *pseudolite_count = count_bits(pseudolites_used);
  if (set != NULL) {
    *set = used;
  }
  if (pseudolite_set != NULL) {
    *pseudolite_set = pseudolites_used;
  }
  return true;
}

/* Sets a reference, the GPS's or the external 1PPS's, to not tracking,
 * valid only as its override forces (0x4f8c6). */
void gps_reference_reset(bool external) {
  gps_reference_record* reference =
      !external ? &gps.references[GPS_RECEIVER_ONCORE]
                : &gps.references[GPS_RECEIVER_ALTERNATE];

  reference->valid = reference->override == GPS_REFERENCE_OVERRIDE_VALID
                         ? GPS_REFERENCE_VALID
                         : GPS_REFERENCE_INVALID;
  reference->state = GPS_SYNC_NOT_TRACKING;
}

/* The GPS reference's questionable hysteresis, in seconds, and its
 * margin, at most 1 (0x4f8f4). */
void gps_reference_hysteresis_set(int32_t hysteresis) {
  gps.references[GPS_RECEIVER_ONCORE].hysteresis = hysteresis;
  gps.references[GPS_RECEIVER_ONCORE].hysteresis_margin =
      gps_receiver_margin(hysteresis, 1);
}

/* The external 1PPS reference's, its margin at most 0, so always 0
 * (0x4f91e). */
void ext_reference_hysteresis_set(int32_t hysteresis) {
  gps.references[GPS_RECEIVER_ALTERNATE].hysteresis = hysteresis;
  gps.references[GPS_RECEIVER_ALTERNATE].hysteresis_margin =
      gps_receiver_margin(hysteresis, 0);
}

/* A channel's mode in two bits: 0 searching, 1 acquiring to bit sync,
 * 2 at message sync, 3 beyond. */
static uint8_t gps_receiver_mode_bits(uint8_t mode) {
  if (mode >= ONCORE_SATELLITE_TIME_AVAILABLE) {
    mode = 3;
  } else if (mode == ONCORE_MESSAGE_SYNC_DETECT) {
    mode = 2;
  } else if (mode >= ONCORE_CODE_ACQUIRE) {
    mode = 1;
  }
  return mode;
}

/* Lowers each channel's two bits of gps.channel_word_lowest, from the
 * top of the word, to its mode's, when that is less (0x51d96). */
void gps_channel_word_lowest(void) {
  static const uint8_t HALF_WORD_BITS = 16;
  static const uint16_t TWO_BITS = 3;
  const oncore_channel_status* status = gps.status.channels;
  uint16_t* lowest = &gps.channel_word_lowest;

  for (uint8_t channel = 1, shift = HALF_WORD_BITS;
       channel <= gps.channel_count; channel++, status++) {
    uint8_t bits = gps_receiver_mode_bits(status->mode);

    shift -= 2;
    if ((int32_t)(*lowest >> shift & TWO_BITS) > (int32_t)bits) {
      *lowest &= ~(TWO_BITS << shift);
      *lowest |= bits << shift;
    }
  }
}

/* The number of GPS satellites @@Bb predicts visible, at most twelve,
 * and their set if asked; false before @@Bb has come (0x551b6). */
bool visible_satellites(uint8_t* count, uint32_t* set) {
  static const uint8_t MOST_VISIBLE =
      sizeof gps.visibility.satellites / sizeof gps.visibility.satellites[0];

  if (gps.visibility_received != 0) {
    uint8_t index = 0;
    uint32_t visible = 0;
    uint8_t listed = gps.visibility.count < MOST_VISIBLE ? gps.visibility.count
                                                         : MOST_VISIBLE;

    for (; index < listed; index++) {
      uint8_t satellite = gps.visibility.satellites[index].satellite;

      if (satellite_id_valid(SATELLITE_GPS, satellite)) {
        satellite_add_to_set(SATELLITE_GPS, satellite, &visible);
      }
    }
    *count = count_bits(visible);
    if (set != NULL) {
      *set = visible;
    }
    return true;
  }
  return false;
}

/* Whether the position may be set: neither held nor fixed yet since
 * gps.fix_seen was last cleared, which it tests (0x5536a) where the other
 * images test gps.surveying, the byte after (0x55362). */
bool position_settable(void) {
  if (gps.position_hold == 0 && gps.fix_seen == 0) {
    return true;
  }
  return false;
}

/* Whether a survey of finite duration is running, without position
 * hold. */
static bool gps_receiver_surveying(void) {
  return gps.position_hold == 0 && nv_settings.douglas_duration_infinite == 0;
}

/* The positions the survey has averaged, at most its duration. */
static uint32_t gps_receiver_survey_count(void) {
  return gps.average_count < (uint32_t)nv_settings.douglas_duration
             ? gps.average_count
             : nv_settings.douglas_duration;
}

/* The percentage of the survey's duration a count of positions is. */
static float gps_receiver_survey_percent(uint32_t count) {
  return float_multiply(
      float_divide(unsigned_to_float(count),
                   integer_to_float(nv_settings.douglas_duration)),
      GPS_SURVEY_PERCENT);
}

/* The survey's progress in whole percent, 1 for any start and 100 only
 * once complete, when a finite survey runs (0x55428).  The image
 * divides before checking for no positions. */
uint32_t survey_progress_percent(uint16_t* percent) {
  static const float ONE = 1.0f;
  static const uint16_t COMPLETE = 100;

  if (gps_receiver_surveying()) {
    uint32_t count = gps_receiver_survey_count();
    float progress = gps_receiver_survey_percent(count);

    if (count == 0) {
      *percent = 0;
    } else if (float_compare(ONE, progress) > 0) {
      *percent = 1;
    } else if (count == (uint32_t)nv_settings.douglas_duration) {
      *percent = COMPLETE;
    } else {
      *percent = float_to_integer(progress);
    }
    return 1;
  }
  return 0;
}

/* The survey's progress as text, "%+.1f", at least 0.1 once started and
 * at most 99.9 until complete, when a finite survey runs; else empty
 * (0x554c4). */
bool survey_progress_text(char* text) {
  if (gps_receiver_surveying()) {
    uint32_t count = gps_receiver_survey_count();
    float progress;

    if (count == 0) {
      progress = 0.0f;
    } else {
      progress = gps_receiver_survey_percent(count);
      if (float_compare(GPS_SURVEY_LEAST, progress) > 0) {
        progress = GPS_SURVEY_LEAST;
      } else if (float_compare(progress, GPS_SURVEY_MOST_UNFINISHED) > 0 &&
                 count < (uint32_t)nv_settings.douglas_duration) {
        progress = GPS_SURVEY_MOST_UNFINISHED;
      }
    }
    sprintf(text, "%+.1f", float_to_double(progress));
    return true;
  }
  *text = 0;
  return false;
}

/* The bits of a long the channels are packed into. */
static const uint8_t GPS_RECEIVER_WORD_BITS = 32;

/* Packs each channel's satellite, mode and strength into gps.track_words
 * for the tracking log, three channels a long from the top, 10 bits each,
 * satellite 32 as 12, then moves the longs' unused bits out, so that the
 * channels run on as 80 bits and [2]'s low half is free (0x51c52). */
void gps_track_words_pack(void) {
  static const uint8_t SATELLITE_32 = 32;
  static const uint8_t SATELLITE_32_PACKED = 12;
  const oncore_channel_status* status = gps.status.channels;
  uint32_t* word = gps.track_words;

  word[0] = 0;
  word[1] = 0;
  word[2] = 0;
  for (uint8_t channel = 1, shift = GPS_RECEIVER_WORD_BITS;
       channel <= gps.channel_count; channel++, status++) {
    uint8_t satellite = status->satellite;

    if (satellite == SATELLITE_32) {
      satellite = SATELLITE_32_PACKED;
    }
    uint8_t mode = status->mode;

    if (mode >= ONCORE_FREQUENCY_ACQUIRE) {
      mode--;
    } else if (mode >= ONCORE_CODE_ACQUIRE) {
      mode = ONCORE_CODE_ACQUIRE;
    }
    uint8_t strength = gps_strength_bits(status->signal_strength);

    if (channel == 4 || channel == 7) {
      word++;
      shift = GPS_RECEIVER_WORD_BITS;
    }
    shift -= 5;
    *word |= (uint32_t)satellite << shift;
    shift -= 3;
    *word |= (uint32_t)mode << shift;
    shift -= 2;
    *word |= (uint32_t)strength << shift;
  }
  word = gps.track_words;
  word[0] |= word[1] >> 30;
  word[1] <<= 2;
  word[1] |= word[2] >> 28;
  word[2] <<= 4;
}

/* Packs each channel's mode and strength, two bits each, into
 * gps.channel_word from the top, and starts gps.channel_word_lowest, the
 * lowest mode each channel has had, at all ones (0x51d18). */
void gps_channel_word_pack(void) {
  static const uint16_t ALL_HIGH = 0xffff;
  uint32_t packed = 0;
  const oncore_channel_status* status = gps.status.channels;

  for (uint8_t channel = 1, shift = GPS_RECEIVER_WORD_BITS;
       channel <= gps.channel_count; channel++, status++) {
    uint8_t mode = gps_receiver_mode_bits(status->mode);
    uint8_t strength = gps_strength_bits(status->signal_strength);

    shift -= 2;
    packed |= (uint32_t)mode << shift;
    shift -= 2;
    packed |= (uint32_t)strength << shift;
  }
  gps.channel_word = packed;
  gps.channel_word_lowest = ALL_HIGH;
}

/* Logs the GPS reference losing track, from valid, assessing or
 * clearing, or resuming it, from another state, with the state it left
 * and the two channel words (0x51e0a).  This image's reference states
 * are one more than the 58503A's, the new 5 logged "OT". */
void gps_log_track_change(bool lost, char reason, uint32_t first,
                          uint32_t second) {
  char* format;

  if (lost) {
    switch (reason) {
      case GPS_SYNC_VALID:
        format = "Track lost    [SY] %08X %08X";
        break;
      case GPS_SYNC_ASSESSING:
        format = "Track lost    [CK] %08X %08X";
        break;
      case GPS_SYNC_QUESTIONABLE_CLEARING:
        format = "Track lost    [QR] %08X %08X";
        break;
      default:
        format = "Track lost    [??] %08X %08X";
        break;
    }
  } else {
    switch (reason) {
      case GPS_SYNC_QUESTIONABLE:
        format = "Track resumed [QS] %08X %08X";
        break;
      case GPS_SYNC_QUESTIONABLE_CLEARING:
        format = "Track resumed [QR] %08X %08X";
        break;
      case GPS_SYNC_NOT_TRACKING:
        format = "Track resumed [NT] %08X %08X";
        break;
      case GPS_SYNC_INACCURATE_POSITION:
        format = "Track resumed [NP] %08X %08X";
        break;
      case GPS_SYNC_READING_NAVIGATION:
        format = "Track resumed [NU] %08X %08X";
        break;
      case GPS_SYNC_RAIM_ERROR:
        format = "Track resumed [TR] %08X %08X";
        break;
      case GPS_SYNC_INVALID:
        format = "Track resumed [OT] %08X %08X";
        break;
      case GPS_SYNC_RECEIVER_FAILED:
        format = "Track resumed [ER] %08X %08X";
        break;
      default:
        format = "Track resumed [??] %08X %08X";
        break;
    }
  }
  log_write(format, first, second);
}

/* @@Ba's time and date as local time, and its fraction of a second, which
 * the 58503A's does not give; false before it has come (0x553cc). */
bool gps_time_local_get(time_of_day* time, uint32_t* fraction, uint32_t* date) {
  if (gps.status_received == GPS_STATUS_NONE) {
    return false;
  }
  time_of_day local_time = gps.status.time;
  uint32_t local_date = oncore_date_pack(gps.status.date);

  utc_to_local(&local_date, &local_time);
  *time = local_time;
  *fraction = gps.status.fraction;
  *date = local_date;
  return true;
}

/* Sets every channel to code search and clears the antenna's sense
 * (0x55140). */
void channels_reset(void) {
  for (uint8_t channel = 1; channel <= gps.channel_count; channel++) {
    gps.status.channels[channel - 1].mode = ONCORE_CODE_SEARCH;
  }
  gps.antenna_sense = GPS_ANTENNA_NORMAL;
}

/* Starts the command monitor enabled and the status monitor disabled,
 * neither failed, and the receiver's health cleared; the 58503A 3704's
 * but for its count of fixes without Time RAIM, which the Z3816A does
 * not keep (0x4fd62). */
void command_monitor_init(void) {
  gps.command_monitor_state = GPS_COMMAND_MONITOR_DISABLED;
  gps.status_monitor_state = GPS_STATUS_MONITOR_DISABLED;
  gps.receiver_health_failed = 0;
  gps.command_monitor_failed = 0;
  gps.status_monitor_failed = 0;
  status_happening(STATUS_GPS_FAILURE_CLEARED);
  gps.command_monitor_enabled = 1;
  gps.command_monitor_error = 0;
  gps.command_monitor_query = command_monitor_queries;
  gps.status_monitor_enabled = 0;
}

/* The poll monitor: while enabled and the command monitor has not
 * failed, posts the steps of poll_monitor_queries by turns, each its
 * send filter passes, after a wait, 30 s, or 756 s once a UT Plus has
 * given its UTC offset, and waits for its result (0x50102). */
void poll_monitor(void) {
  static const uint32_t WAIT = 30;
  static const uint32_t UT_PLUS_UTC_WAIT = 756;
  const bool active =
      gps.poll_monitor_enabled != 0 && gps.command_monitor_failed == 0;
  int32_t elapsed;

  switch (gps.poll_monitor_state) {
    case GPS_POLL_MONITOR_IDLE:
      if (!active) {
        return;
      }
      break;
    case GPS_POLL_MONITOR_WAITING: {
      if (!active) {
        gps.poll_monitor_state = GPS_POLL_MONITOR_IDLE;
        return;
      }
      const bool reached =
          uptime_elapsed(&gps.poll_monitor_time, true, &elapsed);

      if (reached) {
        const uint32_t wait =
            (gps.engine & GPS_ENGINE_UT_PLUS) != 0 && gps.utc_offset != 0
                ? UT_PLUS_UTC_WAIT
                : WAIT;

        if (wait < (uint32_t)elapsed) {
          gps_request_post(GPS_SENDER_POLL_MONITOR, GPS_POST_STEP, NULL,
                           gps.poll_monitor_query, 1);
          gps.poll_monitor_state = GPS_POLL_MONITOR_POSTED;
          return;
        }
      }
      if (!reached) {
        gps.poll_monitor_time = get_uptime();
      }
      return;
    }
    case GPS_POLL_MONITOR_POSTED:
      if (poll_monitor_result == GPS_RESULT_PENDING) {
        return;
      }
      if (poll_monitor_result == GPS_RESULT_SUCCESS) {
        gps.poll_monitor_query =
            monitor_query_next(gps.poll_monitor_query, poll_monitor_queries);
      }
      break;
    default:
      return;
  }
  gps.poll_monitor_time = get_uptime();
  gps.poll_monitor_state = GPS_POLL_MONITOR_WAITING;
}

/* Assesses @@Bn's Time RAIM: inactive unless it is on, has come and its
 * status and solution are known; else, its sigma kept while the solution
 * is OK, an alarm detected noted with its time, the sigma before it and
 * the channels' estimates, and called an alarm once it has lasted 4 s
 * (0x4f7a6).  The Z3815A 4010's but for that record. */
void raim_monitor(void) {
  static const uint32_t RAIM_ALARM_SECONDS = 4;
  const oncore_raim_fields* raim = &gps.raim;
  uint8_t from_clock;
  int32_t elapsed;

  const bool active = raim->raim_on == 1 && gps.raim_received != 0 &&
                      raim->raim_status != ONCORE_RAIM_NEITHER &&
                      raim->solution_status != ONCORE_RAIM_UNKNOWN;

  if (active) {
    if (raim->solution_status == ONCORE_RAIM_OK) {
      gps.raim_sigma = raim->sigma;
    }
    switch (gps.raim_assessment) {
      case GPS_RAIM_INACTIVE:
      case GPS_RAIM_OK:
        if (raim->solution_status == ONCORE_RAIM_ALARM) {
          gps.raim_assessment = GPS_RAIM_ALARM_DETECTED;
          raim_suspect_time = get_uptime();
          gps_counts.raim_detected++;
          gps_date_time_local(&gps.raim_alarm_date, &gps.raim_alarm_time,
                              &from_clock);
          gps.raim_alarm_sigma = gps.raim_sigma;
          memcpy(gps.raim_alarm_channels, raim->channels,
                 sizeof gps.raim_alarm_channels);
        } else {
          gps.raim_assessment = GPS_RAIM_OK;
        }
        break;
      case GPS_RAIM_ALARM_DETECTED:
        if (raim->solution_status == ONCORE_RAIM_OK) {
          gps.raim_assessment = GPS_RAIM_OK;
        } else if (uptime_elapsed(&raim_suspect_time, true, &elapsed)) {
          if ((uint32_t)elapsed >= RAIM_ALARM_SECONDS) {
            gps.raim_assessment = GPS_RAIM_ALARM;
            gps_counts.raim_alarms++;
          }
        } else {
          raim_suspect_time = get_uptime();
        }
        break;
      case GPS_RAIM_ALARM:
        if (raim->solution_status == ONCORE_RAIM_OK) {
          gps.raim_assessment = GPS_RAIM_OK;
        }
        break;
      default:
        gps.raim_assessment = GPS_RAIM_INACTIVE;
        break;
    }
  } else {
    gps.raim_assessment = GPS_RAIM_INACTIVE;
  }
}

/* The command monitor's step: after a command fails it queries the
 * engine every QUERY_INTERVAL seconds, the next query of
 * command_monitor_queries its send filter passes, until one is answered
 * (0x4fdc6 to 0x4fef8).  The 58503A 3704's but for the filter. */
static void gps_receiver_command_monitor(void) {
  static const uint32_t QUERY_INTERVAL = 20; /* s */
  int32_t elapsed;

  switch (gps.command_monitor_state) {
    case GPS_COMMAND_MONITOR_DISABLED:
      if (gps.command_monitor_enabled == 1) {
        gps.command_monitor_state = GPS_COMMAND_MONITOR_STANDBY;
      }
      break;
    case GPS_COMMAND_MONITOR_STANDBY:
      if (gps.command_monitor_enabled == 0) {
        gps.command_monitor_state = GPS_COMMAND_MONITOR_DISABLED;
      } else if (gps.command_monitor_error != 0) {
        gps.command_monitor_failed = 1;
        gps_counts.command_monitor_failures++;
        gps.command_monitor_time = get_uptime();
        gps.command_monitor_state = GPS_COMMAND_MONITOR_QUERY;
      }
      break;
    case GPS_COMMAND_MONITOR_QUERY: {
      if (gps.command_monitor_error == 0) {
        gps.command_monitor_failed = 0;
        gps.command_monitor_state = GPS_COMMAND_MONITOR_STANDBY;
        break;
      }
      if (gps.command_monitor_enabled == 0) {
        gps.command_monitor_state = GPS_COMMAND_MONITOR_DISABLED;
        break;
      }
      const bool reached =
          uptime_elapsed(&gps.command_monitor_time, true, &elapsed);

      if (reached && (uint32_t)elapsed > QUERY_INTERVAL) {
        gps_request_post(GPS_SENDER_COMMAND_MONITOR, GPS_POST_STEP, NULL,
                         gps.command_monitor_query, 0);
        gps.command_monitor_state = GPS_COMMAND_MONITOR_QUERY_ACK;
      } else if (!reached) {
        gps.command_monitor_time = get_uptime();
      }
      break;
    }
    case GPS_COMMAND_MONITOR_QUERY_ACK:
      if (command_monitor_result == GPS_RESULT_PENDING) {
        if (gps.command_monitor_error == 0) {
          gps.command_monitor_failed = 0;
        }
        break;
      }
      switch (command_monitor_result) {
        case GPS_RESULT_SUCCESS:
        case GPS_RESULT_REJECT:
        case GPS_RESULT_TIMEOUT:
          gps.command_monitor_query = monitor_query_next(
              gps.command_monitor_query, command_monitor_queries);
          break;
        default:
          break;
      }
      gps.command_monitor_time = get_uptime();
      gps.command_monitor_state = GPS_COMMAND_MONITOR_QUERY;
      break;
    default:
      break;
  }
}

/* Starts the status monitor watching @@Ba afresh, in the state given. */
static void gps_receiver_status_watch(gps_status_monitor_state state) {
  /* a time no @@Ba has, so that the next is new */
  static const uint32_t NO_TIME = 0xffffff;

  gps.status_last_time = NO_TIME;
  gps.status_repeat_count = 0;
  gps.status_monitor_time = get_uptime();
  gps.status_monitor_state = state;
}

/* The status monitor's step, while enabled with @@Ba requested: @@Ba,
 * and @@Bn while Time RAIM runs, must have come within 36 s, or the
 * monitor within 36 s of its start, and @@Ba's time not repeat 46
 * times, else it requests the outputs again, failing on a second miss;
 * @@Ba is fresh while both came within 4 s with its time repeated at
 * most 4 times, else stale (0x4ff1a to 0x500c0).  The Z3816A's own: the
 * 58503A 3704's times @@Ba by its own period and counts @@Ba without
 * @@Bn. */
static void gps_receiver_status_monitor(void) {
  static const uint32_t MOST_SECONDS = 36;
  static const uint32_t FRESH_SECONDS = 4;
  static const uint8_t MOST_REPEATS = 45;
  static const uint8_t FRESH_REPEATS = 4;
  static const uint8_t MOST_RAIM_RATE = 36;
  const uint32_t now = get_uptime();

  if (now < gps.status_monitor_time || now < gps.status_message_time ||
      now < gps.raim_message_time) {
    gps.status_monitor_time = now;
    gps.status_message_time = 0;
    gps.raim_message_time = 0;
  }
  const bool watching = gps.status_monitor_enabled == 1 && gps.status_rate != 0;

  switch (gps.status_monitor_state) {
    case GPS_STATUS_MONITOR_DISABLED:
      if (watching) {
        gps_receiver_status_watch(GPS_STATUS_MONITOR_STANDBY);
      }
      break;
    case GPS_STATUS_MONITOR_STANDBY:
    case GPS_STATUS_MONITOR_WAIT_RECOVER: {
      if (!watching) {
        gps.status_monitor_state = GPS_STATUS_MONITOR_DISABLED;
        break;
      }
      const bool raim = (gps.engine & GPS_ENGINE_TRAIM) != 0 &&
                        gps.raim_received != 0 && gps.raim.raim_on == 1 &&
                        gps.raim.rate != 0 && gps.raim.rate <= MOST_RAIM_RATE;

      if (gps.status_message_time == 0) {
        gps.status_received = GPS_STATUS_NONE;
        gps.antenna_sense = GPS_ANTENNA_NORMAL;
        break;
      }
      if (((now - gps.status_message_time > MOST_SECONDS ||
            (raim && now - gps.raim_message_time > MOST_SECONDS)) &&
           now - gps.status_monitor_time > MOST_SECONDS) ||
          gps.status_repeat_count > MOST_REPEATS) {
        if (gps.status_monitor_state == GPS_STATUS_MONITOR_STANDBY) {
          gps_request_post(GPS_SENDER_STATUS_MONITOR, GPS_SCRIPT_OUTPUTS_ON,
                           NULL, NULL, 1);
          gps.status_monitor_state = GPS_STATUS_MONITOR_RECOVERY;
        } else {
          gps.status_monitor_failed = 1;
          gps_counts.status_monitor_failures++;
          gps.status_received = GPS_STATUS_NONE;
          gps.visibility_received = 0;
          gps.raim_received = 0;
          gps.antenna_sense = GPS_ANTENNA_NORMAL;
          gps.status_monitor_state = GPS_STATUS_MONITOR_STANDBY;
        }
      } else if (now - gps.status_message_time <= FRESH_SECONDS &&
                 (!raim || now - gps.raim_message_time <= FRESH_SECONDS) &&
                 gps.status_repeat_count <= FRESH_REPEATS) {
        gps.status_received = GPS_STATUS_FRESH;
        gps.status_monitor_failed = 0;
        gps.status_monitor_state = GPS_STATUS_MONITOR_STANDBY;
      } else if (gps.status_received == GPS_STATUS_FRESH) {
        gps.status_received = GPS_STATUS_STALE;
        gps.status_monitor_failed = 0;
      }
      break;
    }
    case GPS_STATUS_MONITOR_RECOVERY:
      if (status_monitor_result != GPS_RESULT_PENDING) {
        gps_receiver_status_watch(GPS_STATUS_MONITOR_WAIT_RECOVER);
      }
      break;
    default:
      break;
  }
}

/* The GPS task's monitors: the command monitor, the channels marked
 * searching while the engine is not fixing or @@Ba is not fresh, the
 * status monitor, and the receiver's health, failed while either
 * monitor is, reported as it changes (0x4fda4). */
void command_monitor(void) {
  gps_receiver_command_monitor();
  if (gps.pps_check_disabled != 0 || gps.fix_mode == ONCORE_IDLE ||
      gps.status_received != GPS_STATUS_FRESH) {
    channels_reset();
  }
  gps_receiver_status_monitor();
  const bool failed =
      gps.command_monitor_failed != 0 || gps.status_monitor_failed != 0;

  if (failed == (gps.receiver_health_failed != 0)) {
    return;
  }
  gps.receiver_health_failed = failed;
  status_happening(failed ? STATUS_GPS_FAILURE_SET
                          : STATUS_GPS_FAILURE_CLEARED);
}

/* A channel's signal level in two bits, 0 to 3: a UT Plus's C/N by the
 * Z3815A 4010's thresholds, 43, 47 and 51; a VP's signal strength by the
 * 58503A 3704's, 30, 60 and 120 in line (0x51c0a). */
uint8_t gps_strength_bits(uint8_t strength) {
  static const uint8_t CN_WEAK = 42;
  static const uint8_t CN_FAIR = 46;
  static const uint8_t CN_GOOD = 50;
  static const uint8_t SS_WEAK = 30;
  static const uint8_t SS_FAIR = 60;
  static const uint8_t SS_GOOD = 120;
  uint8_t bits;

  if ((gps.engine & GPS_ENGINE_UT_PLUS) != 0) {
    if (strength <= CN_WEAK) {
      bits = 0;
    } else if (strength <= CN_FAIR) {
      bits = 1;
    } else if (strength <= CN_GOOD) {
      bits = 2;
    } else {
      bits = 3;
    }
  } else if (strength <= SS_WEAK) {
    bits = 0;
  } else if (strength <= SS_FAIR) {
    bits = 1;
  } else if (strength <= SS_GOOD) {
    bits = 2;
  } else {
    bits = 3;
  }
  return bits;
}

/* The status' latitude, longitude and height, MSL for an engine that
 * gives MSL heights, else GPS; false before the status has come, or
 * without position hold, a survey or gps.field_5c0 (0x5537a).  The
 * Z3815A 4010's but for field_5c0. */
bool gps_position_get(int32_t* latitude, int32_t* longitude, int32_t* height) {
  if (gps.status_received != GPS_STATUS_NONE &&
      (gps.position_hold == 1 || gps.surveying != 0 || gps.field_5c0 != 0)) {
    *latitude = gps.status.latitude;
    *longitude = gps.status.longitude;
    if ((gps.engine & GPS_ENGINE_HEIGHT_MSL) != 0) {
      *height = gps.status.height_msl;
    } else {
      *height = gps.status.height_gps;
    }
    return true;
  }
  return false;
}

/* The receiver state a GPS reference that is not qualified takes: failed
 * without the status monitor, not tracking without a satellite for
 * position, else an inaccurate position without position hold, a
 * survey or field_5c0, reading the navigation message while the UTC
 * offset is wanted and has not come, a Time RAIM error with its alarm,
 * else invalid (0x4fbe8 to 0x4fc18). */
static gps_sync_status gps_receiver_unqualified(bool monitor_ok, bool tracking,
                                                bool held, bool offset_known,
                                                bool alarm) {
  if (!monitor_ok) {
    return GPS_SYNC_RECEIVER_FAILED;
  }
  if (!tracking) {
    return GPS_SYNC_NOT_TRACKING;
  }
  if (!held) {
    return GPS_SYNC_INACCURATE_POSITION;
  }
  if (!offset_known) {
    return GPS_SYNC_READING_NAVIGATION;
  }
  return alarm ? GPS_SYNC_RAIM_ERROR : GPS_SYNC_INVALID;
}

/* Whether a receiver state is an invalid one, GPS_SYNC_RECEIVER_FAILED
 * to GPS_SYNC_INVALID, as a signed byte. */
static bool gps_receiver_invalid(gps_sync_status state) {
  return (int8_t)state >= 0 && state <= GPS_SYNC_INVALID;
}

/* Logs the GPS reference's track lost or resumed as its state changes,
 * while the tracking log is on, with the channels' words packed: lost
 * going from valid, assessing or clearing to questionable or invalid,
 * resumed going from those to valid or assessing (0x4fc1a to 0x4fcda),
 * the Z3815A 4010's. */
static void gps_receiver_track_log(gps_sync_status previous,
                                   gps_sync_status next) {
  if (next == GPS_SYNC_ASSESSING || next == GPS_SYNC_QUESTIONABLE_CLEARING ||
      next == GPS_SYNC_VALID) {
    gps_track_words_pack();
  } else {
    gps_channel_word_lowest();
  }
  if ((previous == GPS_SYNC_VALID || previous == GPS_SYNC_ASSESSING ||
       previous == GPS_SYNC_QUESTIONABLE_CLEARING) &&
      (next == GPS_SYNC_QUESTIONABLE || gps_receiver_invalid(next))) {
    gps_log_track_change(true, previous, gps.track_words[0],
                         gps.track_words[1]);
    gps_channel_word_pack();
    gps_channel_word_lowest();
  } else if ((previous == GPS_SYNC_QUESTIONABLE ||
              previous == GPS_SYNC_QUESTIONABLE_CLEARING ||
              gps_receiver_invalid(previous)) &&
             (next == GPS_SYNC_VALID || next == GPS_SYNC_ASSESSING)) {
    gps.track_words[2] |= gps.channel_word_lowest;
    gps_log_track_change(false, previous, gps.track_words[2], gps.channel_word);
  }
}

/* Qualifies the GPS reference from the Oncore's status, receiver 0; the
 * alternate receiver's, 1, it ignores (0x4f93e).  With the status fresh,
 * a satellite for position, position hold, a survey or field_5c0, the
 * UTC offset come where the time is UTC, and no Time RAIM alarm, the
 * reference is assessed for 35 seconds and then valid; a fault after
 * that makes it questionable for its hysteresis, while the status is
 * merely stale or there is no such satellite; else it is invalid, with
 * the reason; its 1PPS dead while the hardware condition's bit 8 is set
 * and the engine fixes.  The Z3815A 4010's GPS reference but for what
 * holds the position and the UTC offset in place of tps' date. */
void gps_receiver_status_update(gps_receiver_number receiver,
                                uint8_t alternate_status) {
  static const uint16_t VALIDATION_SECONDS = 35;
  gps_reference_record* reference = &gps.references[GPS_RECEIVER_ONCORE];
  const gps_status_freshness received = gps.status_received;
  bool tracking = false;

  if (receiver != GPS_RECEIVER_ONCORE) {
    return;
  }
  const bool monitor_ok = gps.status_monitor_failed == 0;
  const bool fixing =
      gps.pps_check_disabled == 0 && gps.fix_mode == ONCORE_POSITION_FIX;

  if (fixing && received == GPS_STATUS_FRESH) {
    for (uint8_t channel = 1; !tracking && channel <= gps.channel_count;
         channel++) {
      tracking = channel_position_satellite(channel) != 0;
    }
  }
  const bool held =
      gps.position_hold == 1 || gps.surveying != 0 || gps.field_5c0 != 0;
  const bool offset_known =
      nv_settings.gps_utc == 0 || gps.utc_offset_received != 0;

  raim_monitor();
  const bool alarm = gps.raim_assessment == GPS_RAIM_ALARM;
  const bool good = monitor_ok && held && offset_known && !alarm;

  reference->validation_time = VALIDATION_SECONDS;
  reference->pps_dead = bit_is_set(status_hardware_condition(),
                                   STATUS_HARDWARE_BIT_GPS_PPS_FAILURE) &&
                        fixing;
  const gps_sync_status previous = reference->state;
  gps_sync_status next = previous;

  if (previous == GPS_SYNC_ASSESSING || previous == GPS_SYNC_QUESTIONABLE ||
      previous == GPS_SYNC_QUESTIONABLE_CLEARING) {
    uptime_elapsed(&reference->validation_start, true,
                   (int32_t*)&reference->elapsed);
  }
  if (tracking && good) {
    switch (previous) {
      case GPS_SYNC_RECEIVER_FAILED:
      case GPS_SYNC_NOT_TRACKING:
      case GPS_SYNC_INACCURATE_POSITION:
      case GPS_SYNC_READING_NAVIGATION:
      case GPS_SYNC_RAIM_ERROR:
      case GPS_SYNC_INVALID:
        reference->validation_start = get_uptime();
        reference->elapsed = 0;
        next = GPS_SYNC_ASSESSING;
        break;
      case GPS_SYNC_ASSESSING:
        if (reference->validation_time <= reference->elapsed) {
          next = GPS_SYNC_VALID;
        }
        break;
      case GPS_SYNC_QUESTIONABLE:
        if (reference->hysteresis_margin == 0) {
          next = GPS_SYNC_VALID;
        } else {
          reference->field_0c = reference->elapsed;
          next = GPS_SYNC_QUESTIONABLE_CLEARING;
        }
        break;
      case GPS_SYNC_QUESTIONABLE_CLEARING:
        if (reference->field_0c + reference->hysteresis_margin <=
            reference->elapsed) {
          next = GPS_SYNC_VALID;
        }
        break;
      case GPS_SYNC_VALID:
        gps.tracking_log_active = gps.tracking_log;
        break;
      default:
        next = GPS_SYNC_NOT_TRACKING;
        break;
    }
  } else {
    /* A fault the hysteresis rides out: the status stale, or fresh
     * without a satellite for position. */
    const bool passing = good && fixing &&
                         ((!tracking && received == GPS_STATUS_FRESH) ||
                          received == GPS_STATUS_STALE);

    if (previous == GPS_SYNC_VALID && passing && reference->hysteresis != 0) {
      reference->validation_start = get_uptime();
      reference->elapsed = 0;
      next = GPS_SYNC_QUESTIONABLE;
    } else if ((previous == GPS_SYNC_QUESTIONABLE ||
                previous == GPS_SYNC_QUESTIONABLE_CLEARING) &&
               passing &&
               (uint32_t)(reference->hysteresis -
                          reference->hysteresis_margin) > reference->elapsed) {
      next = GPS_SYNC_QUESTIONABLE;
    } else {
      next = gps_receiver_unqualified(monitor_ok, tracking, held, offset_known,
                                      alarm);
    }
  }
  if (gps.tracking_log_active != 0) {
    gps_receiver_track_log(previous, next);
  }
  const uint16_t sr = set_interrupt_mask(CPU_IPL_1);

  if (reference->override == GPS_REFERENCE_OVERRIDE_NONE) {
    if (next == GPS_SYNC_VALID) {
      reference->valid = GPS_REFERENCE_VALID;
    } else if (next == GPS_SYNC_QUESTIONABLE ||
               next == GPS_SYNC_QUESTIONABLE_CLEARING) {
      reference->valid = GPS_REFERENCE_QUESTIONABLE;
    } else {
      reference->valid = GPS_REFERENCE_INVALID;
    }
  } else {
    reference->valid = reference->override == GPS_REFERENCE_OVERRIDE_VALID;
  }
  reference->state = next;
  set_interrupt_mask(sr);
  if (next != gps_reference_last_state) {
    gps_reference_last_state = next;
  }
}
