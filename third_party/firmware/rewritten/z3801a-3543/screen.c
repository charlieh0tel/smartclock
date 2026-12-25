/* The receiver status screen, :SYSTem:STATus? (097-z3801-01 and
 * 097-59551-02 show its layout; docs/screen-format-strings.md has its
 * strings): the snapshot status_snapshot takes of the loop and the GPS
 * engine, and the lines status_screen prints from it.  Written by hand
 * in place of the decompiler's (docs/firmware/rewrite.md, "Hand-written
 * C"; docs/firmware/modules.md, `applications/screen`).  The exported C
 * includes this file after its own, so the types and prototypes it
 * declares are in scope; each function here keeps its generated
 * prototype.  The floating arithmetic is calls to the
 * image's soft-float routines (docs/firmware/softfloat.md):
 * double_divide_reversed(a, b) is b / a, float_compare(a, b) is
 * positive when b < a and double_compare(a, b) negative when b < a. */

/* The unit format_si appends for seconds. */
static char* const SCREEN_SECONDS = "s";

/* The tracking bands a channel's mode puts a satellite in: acquiring
 * below 5, synchronized below 7, then ephemeris, compared signed
 * (0x494ae to 0x494d8). */
static void screen_band_add(satellite_kind kind, uint8_t id,
                            const oncore_channel_status* channel,
                            void* acquiring, void* synchronized,
                            void* ephemeris) {
  static const int8_t SYNCHRONIZED_FIRST = ONCORE_MESSAGE_SYNC_DETECT;
  static const int8_t EPHEMERIS_FIRST = ONCORE_EPHEMERIS_ACQUIRE;

  if ((int8_t)channel->mode <= 0) {
    return;
  }
  if ((int8_t)channel->mode < SYNCHRONIZED_FIRST) {
    satellite_add_to_set(kind, id, acquiring);
  } else if ((int8_t)channel->mode < EPHEMERIS_FIRST) {
    satellite_add_to_set(kind, id, synchronized);
  } else {
    satellite_add_to_set(kind, id, ephemeris);
  }
}

/* For status_snapshot: the sets of satellites visible, used and
 * tracked, the tracked by their channels' modes, and those not used;
 * all empty unless both the visible and the used sets are known
 * (0x49432). */
void satellite_sets_build(oncore_channel_status* channels,
                          satellite_sets* sets) {
  bool visible_known;
  bool used_known;
  const oncore_channel_status* channel;

  memset(sets, 0, sizeof *sets);
  visible_known = visible_satellites(&sets->visible_count, &sets->visible);
  used_known =
      satellites_in_use(&sets->used_count, &sets->pseudolites_used_count,
                        &sets->used, &sets->pseudolites_used);
  if (!visible_known || !used_known) {
    return;
  }
  for (channel = channels; channel < channels + GPS_CHANNELS; channel++) {
    uint8_t id = channel->satellite;

    if (satellite_id_valid(SATELLITE_GPS, id) != 0) {
      satellite_add_to_set(SATELLITE_GPS, id, &sets->tracked);
      screen_band_add(SATELLITE_GPS, id, channel, &sets->acquiring,
                      &sets->synchronized, &sets->ephemeris);
    } else if (satellite_id_valid(SATELLITE_PSEUDOLITE, id) != 0) {
      satellite_add_to_set(SATELLITE_PSEUDOLITE, id,
                           &sets->pseudolites_tracked);
      screen_band_add(
          SATELLITE_PSEUDOLITE, id, channel, &sets->pseudolites_acquiring,
          &sets->pseudolites_synchronized, &sets->pseudolites_ephemeris);
    }
  }
  sets->tracked_unused = sets->tracked & ~sets->used;
  sets->acquiring &= sets->tracked_unused;
  sets->synchronized &= sets->tracked_unused;
  sets->ephemeris &= sets->tracked_unused;
  sets->unused = (sets->visible | sets->tracked) & ~sets->used;
  sets->pseudolites_tracked_unused =
      sets->pseudolites_tracked & ~sets->pseudolites_used;
  sets->pseudolites_acquiring &= sets->pseudolites_tracked_unused;
  sets->pseudolites_synchronized &= sets->pseudolites_tracked_unused;
  sets->pseudolites_ephemeris &= sets->pseudolites_tracked_unused;
}

/* The screen's list of satellites, tracked (those used) or not (the
 * rest, visible or tracked), by number, the GPS satellites first, each
 * with its cell, then blank entries to the list's end; count the
 * satellites listed.  When more than SHOWN are not tracked, those on a
 * channel are kept, then the highest of the rest (0x49786). */
void satellite_status_list(uint8_t tracked, uint8_t entries,
                           satellite_sets* sets,
                           oncore_channel_status* channels,
                           gps_visibility_record* visibility,
                           satellite_list_entry* list, uint8_t* count) {
  /* The not-tracked list's length, status_snapshot's. */
  static const int32_t SHOWN = 12;
  const satellite_list_entry* end = list + entries;
  const satellite_list_entry blank = satellite_status_blank_entry;
  uint32_t set;
  uint8_t pseudolites;

  if (tracked == 1) {
    set = sets->used;
    pseudolites = sets->pseudolites_used;
  } else {
    set = sets->unused;
    pseudolites = sets->pseudolites_tracked_unused;
    if ((uint8_t)count_bits(pseudolites) + (uint8_t)count_bits(set) > SHOWN) {
      const oncore_visibility_fields* visible = &visibility->visibility;
      screen_satellite_elevation others[12];
      screen_satellite_elevation* next = others;
      int8_t room;

      set &= sets->tracked;
      for (const oncore_visible_satellite* satellite = visible->satellites;
           satellite < visible->satellites + visible->count; satellite++) {
        if (satellite_in_set(SATELLITE_GPS, satellite->satellite, set) == 0) {
          next->satellite = satellite->satellite;
          next->elevation = satellite->elevation;
          next++;
        }
      }
      qsort(others, next - others, sizeof others[0], satellite_compare);
      /* Byte arithmetic, as the image's. */
      room = (int8_t)(SHOWN -
                      (uint8_t)(count_bits(pseudolites) + count_bits(set)));
      while (room-- != 0) {
        next--;
        satellite_add_to_set(SATELLITE_GPS, next->satellite, &set);
      }
    }
  }
  *count = 0;
  for (uint8_t id = GPS_FIRST_SATELLITE;
       list < end && (set != 0 || pseudolites != 0); id++, set >>= 1) {
    if (id == GPS_FIRST_PSEUDOLITE) {
      set = pseudolites;
      pseudolites = 0;
    }
    if ((set & 1) == 0) {
      continue;
    }
    list->satellite = id;
    if (tracked == 1) {
      for (const oncore_channel_status* channel = channels;
           channel < channels + GPS_CHANNELS; channel++) {
        if (id == channel->satellite) {
          list->level = channel->signal_strength;
          break;
        }
      }
    } else {
      list->attempting =
          satellite_in_set(SATELLITE_GPS, id, sets->tracked_unused) != 0 ||
          satellite_in_set(SATELLITE_PSEUDOLITE, id,
                           sets->pseudolites_tracked_unused) != 0;
    }
    satellite_status(tracked, id, sets, visibility, &list->cell);
    (*count)++;
    list++;
  }
  for (; list < end; list++) {
    *list = blank;
  }
}

/* satellite_status_list's first argument: 1 for the tracked, those
 * used for the fix; 0 for those visible or tracked and not used
 * (0x497c0). */
static const char SCREEN_LIST_NOT_TRACKED = 0;

static const char SCREEN_LIST_TRACKED = 1;

/* Takes the snapshot status_screen prints: the loop's state under a
 * raised interrupt mask, then the GPS engine's, its satellites and its
 * position, held, averaged by the survey or as the engine reports it
 * (0x4a5f4).  The satellite lists' prototype takes the sets and the
 * visibility record as int32_t. */
void status_snapshot(status_snapshot_record* snapshot) {
  static const uint8_t NOT_TRACKED_ENTRIES = 12;
  static const uint8_t TRACKED_ENTRIES = 6;
  uint32_t date;
  time_of_day time;
  uint8_t holdover; /* kenneth_predicted_get's third output, unused */
  uint16_t sr = set_interrupt_mask(CPU_IPL_1);

  snapshot->stage = pll.stage;
  snapshot->mode = pll_mode();
  snapshot->powerup_suffix = pll_powerup_suffix_index();
  snapshot->recovery_suffix = recovery_suffix_index();
  snapshot->interval = interval_reading.value;
  snapshot->interval_valid = interval_reading.valid;
  snapshot->interval_errors = interval_reading.errors;
  snapshot->interval_tag = interval_reading.tag;
  snapshot->interval_mean = interval_mean;
  /* The flag and the byte after it, as a word (0x4a656). */
  snapshot->interval_mean_flag = *(const uint16_t*)&interval_mean_flag;
  snapshot->tfom = pll.tfom;
  snapshot->ffom_valid = get_ffom((frequency_figure_of_merit*)&snapshot->ffom);
  snapshot->kenneth_present_valid = kenneth_present_get(
      &snapshot->kenneth_present, &snapshot->kenneth_present_resolution);
  snapshot->kenneth_predicted_valid =
      kenneth_predicted_get(&snapshot->kenneth_predicted,
                            &snapshot->kenneth_predicted_resolution, &holdover);
  snapshot->holdover_waiting_reason = holdover_waiting_reason();
  snapshot->holdover_duration = pll.holdover_duration;
  snapshot->holdover_limit_state = nv_settings.holdover_limit_state;
  snapshot->holdover_limit_threshold = nv_settings.holdover_limit_threshold;
  snapshot->time_zone[0] = nv_settings.time_zone[0];
  snapshot->time_zone[1] = nv_settings.time_zone[1];
  if (get_date_time(&date, &time)) {
    snapshot->from_clock = 0;
    snapshot->time = gps.status.time;
    snapshot->date = oncore_date_pack(gps.status.date);
    utc_to_local(&snapshot->date, &snapshot->time);
  } else {
    snapshot->from_clock = 1;
    snapshot->time = time;
    snapshot->date = date;
  }
  snapshot->external_reference = pll.field_3d5;
  gps_receiver_status_update(GPS_RECEIVER_ONCORE, 0);
  gps_receiver_status_update(GPS_RECEIVER_ALTERNATE, gps_status_alternate());
  snapshot->douglas_duration_infinite = nv_settings.douglas_duration_infinite;
  snapshot->hardware_condition = status_hardware_condition();
  set_interrupt_mask(sr);

  snapshot->fix_mode = gps.fix_mode;
  snapshot->reference_valid = gps.reference_valid;
  snapshot->pps_dead = gps.pps_dead;
  snapshot->status_code = gps.status_code;
  snapshot->gps_field_532[0] = gps.field_532[0];
  snapshot->gps_field_532[1] = gps.field_532[1];
  snapshot->status_code_reset = gps.status_code_reset;
  /* @@Bj's answer as the Oncore last gave it, not
   * nv_settings.leap_pending, which :PTIMe:LEAPsecond:STATe? gives
   * (097-59551-02, page 5-63) and the clock clears as it applies the
   * leap second (leap_settings_clear): the screen's "leap second
   * pending" outlives the query's 1 until an @@Bj says none is
   * (0x4a780). */
  snapshot->leap_second_pending = gps.leap_second_pending;
  snapshot->receiver_status = gps.status.receiver_status;
  snapshot->utc_time = gps.utc_time;
  snapshot->pps_cable_delay = gps.pps_cable_delay;
  snapshot->mask_angle = gps.mask_angle;
  snapshot->position_hold = gps.position_hold;
  snapshot->average_count = gps.average_count;
  snapshot->douglas_duration = nv_settings.douglas_duration;
  satellite_sets_build(gps.status.channels, &snapshot->satellites);
  satellite_status_list(
      SCREEN_LIST_NOT_TRACKED, NOT_TRACKED_ENTRIES,
      (int32_t)&snapshot->satellites, &gps.status.channels[0].satellite,
      (int32_t)&gps.visibility_received, (uint8_t*)snapshot->not_tracked,
      (char*)&snapshot->not_tracked_count);
  satellite_status_list(
      SCREEN_LIST_TRACKED, TRACKED_ENTRIES, (int32_t)&snapshot->satellites,
      &gps.status.channels[0].satellite, (int32_t)&gps.visibility_received,
      (uint8_t*)snapshot->tracked, (char*)&snapshot->tracked_count);
  snapshot->status_received = gps.status_received;

  if (snapshot->position_hold != 0) {
    snapshot->position_source = "";
    snapshot->position[0] = gps.hold_position.latitude;
    snapshot->position[1] = gps.hold_position.longitude;
    snapshot->position[2] = gps.hold_position.height;
  } else if (snapshot->average_count == 0 ||
             snapshot->douglas_duration_infinite == 1) {
    snapshot->position_source =
        snapshot->douglas_duration_infinite == 0 ? "INIT " : "";
    snapshot->position[0] = gps.status.latitude;
    snapshot->position[1] = gps.status.longitude;
    snapshot->position[2] = gps.status.height_msl;
  } else {
    snapshot->position_source = "AVG ";
    snapshot->position[0] = double_to_integer(gps.average_latitude);
    snapshot->position[1] = double_to_integer(gps.average_longitude);
    snapshot->position[2] = double_to_integer(gps.average_height_msl);
  }
}

/* An angle in mas, a double, as its hemisphere, N or S for a latitude,
 * E or W, then "%4d:%02d:%06.7f" degrees, minutes and seconds
 * (0x47f74). */
void format_dms_precise(char* text, double mas, bool latitude) {
  char hemisphere;
  uint8_t degrees;
  uint8_t minutes;
  double seconds;

  if (double_compare(0.0, mas) >= 0) {
    hemisphere = latitude ? 'N' : 'E';
  } else {
    hemisphere = latitude ? 'S' : 'W';
    mas = -mas;
  }
  degrees = double_to_unsigned(
      double_divide_reversed_pointer((double)GPS_MAS_PER_DEGREE, &mas));
  double_subtract_in_place(&mas,
                           integer_to_double(degrees * GPS_MAS_PER_DEGREE));
  minutes = double_to_unsigned(
      double_divide_reversed_pointer((double)GPS_MAS_PER_MINUTE, &mas));
  double_subtract_in_place(&mas,
                           integer_to_double(minutes * GPS_MAS_PER_MINUTE));
  seconds = double_divide_reversed_pointer(GPS_MAS_PER_SECOND, &mas);
  sprintf(text, "%c%4d:%02d:%06.7f", hemisphere, degrees, minutes, seconds);
}

/* format_si's digits for every digit a double has. */
static const uint8_t SCREEN_EVERY_DIGIT = 0;

/* A satellite's cell: "%2d %3d" elevation and azimuth, or what its
 * status says (0x49a6e). */
void format_satellite_cell(satellite_cell cell, char* text) {
  char* words;

  if (cell.status == SATELLITE_CELL_POSITION) {
    sprintf(text, "%2d %3d", cell.elevation, cell.azimuth);
    return;
  }
  switch (cell.status) {
    case SATELLITE_CELL_NONE:
    default:
      words = "      ";
      break;
    case SATELLITE_CELL_NO_POSITION:
      words = "-- ---";
      break;
    case SATELLITE_CELL_IGNORED:
      words = "Ignore";
      break;
    case SATELLITE_CELL_UNHEALTHY:
      words = "Not OK";
      break;
    case SATELLITE_CELL_ACQUIRING:
      words = "Acq   ";
      break;
    case SATELLITE_CELL_SYNCHRONIZED:
      words = "Acq . ";
      break;
    case SATELLITE_CELL_EPHEMERIS:
      words = "Acq ..";
      break;
  }
  libc_copy(text, words);
}

/* The screen's synchronization status, by the receiver's status code
 * (0x49d6e). */
void status_screen_sync(status_snapshot_record* snapshot, char* line) {
  char* words;

  switch (snapshot->status_code) {
    case GPS_SYNC_RECEIVER_FAILED:
      words = "Invalid: GPS rcvr err";
      break;
    case GPS_SYNC_ABSENT:
      words = "Absent or freq error";
      break;
    case GPS_SYNC_NOT_TRACKING:
      words = "Invalid: not tracking";
      break;
    case GPS_SYNC_INACCURATE_POSITION:
      words = "Invalid: inacc position";
      break;
    case GPS_SYNC_RAIM_ERROR:
      words = "Invalid: Time RAIM error";
      break;
    case GPS_SYNC_ASSESSING:
      words = "Assessing stability";
      break;
    case GPS_SYNC_ASSESSING_27:
      words = "Assessing stability .";
      break;
    case GPS_SYNC_ASSESSING_53:
      words = "Assessing stability ..";
      break;
    case GPS_SYNC_ASSESSING_77:
      words = "Assessing stability ...";
      break;
    case GPS_SYNC_VALID:
      words = snapshot->utc_time == ONCORE_TIME_UTC
                  ? "Synchronized to UTC"
                  : "Synchronized to GPS Time";
      break;
    default:
      words = "";
      break;
  }
  libc_copy(line, words);
}

/* The screen's time line: the time's scale, GPS or UTC, local with a
 * time zone, the time, "[?]" while the clock is not set, and the date
 * (0x49eee). */
void status_screen_time(status_snapshot_record* snapshot, char* line) {
  char* scale;
  char time_text[9];
  char date_text[13];

  if (snapshot->time_zone[0] == 0 && snapshot->time_zone[1] == 0) {
    scale = snapshot->utc_time == ONCORE_TIME_GPS ? "GPS" : "UTC";
  } else {
    scale = snapshot->utc_time == ONCORE_TIME_GPS ? "LOCL GPS" : "LOCAL";
  }
  format_time(snapshot->time, time_text);
  format_date(clock_date_of(snapshot->date), date_text);
  sprintf(line, "%-9.9s%8s %3s %11s", scale, time_text,
          snapshot->from_clock != 0 ? "" : "[?]", date_text);
}

/* The rows of the position column status_screen_position fills, beside
 * the satellites. */
#define SCREEN_ROW_ANTENNA_DELAY 1

#define SCREEN_ROW_POSITION 2

#define SCREEN_ROW_MODE 3

#define SCREEN_ROW_SUSPENDED 4

#define SCREEN_ROW_LATITUDE 5

#define SCREEN_ROW_LONGITUDE 6

/* The survey's progress: the positions averaged, at most the survey's
 * length (0x4a030, 0x4a15c). */
static uint32_t screen_survey_done(const status_snapshot_record* snapshot) {
  return snapshot->average_count < (uint32_t)snapshot->douglas_duration
             ? snapshot->average_count
             : (uint32_t)snapshot->douglas_duration;
}

/* The mode row's survey: "Survey:  ", the percent done, "% complete"
 * (0x4a024). */
static void screen_survey_line(status_snapshot_record* snapshot, char* line) {
  uint32_t done = screen_survey_done(snapshot);
  char percent[16];

  strcat(line, "Survey:  ");
  if (done == 0) {
    strcat(line, "    0");
  } else {
    float fraction = float_multiply(
        float_divide(unsigned_to_float(done),
                     integer_to_float(snapshot->douglas_duration)),
        GPS_SURVEY_PERCENT);

    if (float_compare(GPS_SURVEY_LEAST, fraction) > 0) {
      strcat(line, " <0.1");
    } else if (float_compare(fraction, GPS_SURVEY_MOST_UNFINISHED) > 0 &&
               done < (uint32_t)snapshot->douglas_duration) {
      strcat(line, ">99.9");
    } else {
      sprintf(percent, "%5.1f", float_to_double(fraction));
      strcat(line, percent);
    }
  }
  strcat(line, "% complete");
}

/* Why the survey is suspended, or NULL: no @@Ba yet, fewer than four
 * satellites used, or no 3D fix, bit 5 of the receiver status
 * (0x4a182). */
static char* screen_survey_suspended(const status_snapshot_record* snapshot) {
  static const uint8_t FIX_SATELLITES = 4;
  static const uint8_t RECEIVER_3D_FIX = 0x20;

  if (snapshot->status_received == GPS_STATUS_ABSENT) {
    return "no track data";
  }
  if (count_bits(snapshot->satellites.used) < FIX_SATELLITES) {
    return "track <4 sats";
  }
  if ((snapshot->receiver_status & RECEIVER_3D_FIX) == 0) {
    return "poor geometry";
  }
  return NULL;
}

/* A latitude or longitude row: the position's source and its axis, then
 * the angle (0x4a1b2, 0x4a1f6). */
static void screen_angle_line(status_snapshot_record* snapshot, int32_t mas,
                              bool longitude, char* axis, char* line) {
  char angle[16];
  char label[10];

  format_dms(mas, longitude, angle);
  libc_copy(label, snapshot->position_source);
  strcat(label, axis);
  sprintf(line, "%-8s %s", label, angle);
}

/* The screen's position column by row: the antenna delay, the
 * position's heading, the survey's mode and why it is suspended, the
 * latitude and the longitude; no other row writes the line
 * (0x49f8a). */
void status_screen_position(uint8_t row, status_snapshot_record* snapshot,
                            char* line) {
  static const double NANOSECONDS = 1e9;
  static const char NANOSECOND_RESOLUTION = -9;
  char delay[16];
  char* reason;

  switch (row) {
    case SCREEN_ROW_ANTENNA_DELAY:
      format_si(double_divide_reversed(
                    NANOSECONDS, unsigned_to_double(snapshot->pps_cable_delay)),
                NANOSECOND_RESOLUTION, SCREEN_EVERY_DIGIT, SCREEN_SECONDS,
                delay);
      sprintf(line, "ANT DLY  %s", delay + 1);
      break;
    case SCREEN_ROW_POSITION:
      libc_copy(line, "Position ________________________");
      break;
    case SCREEN_ROW_MODE:
      libc_copy(line, "MODE     ");
      if (snapshot->position_hold == 0) {
        if (snapshot->douglas_duration_infinite == 1) {
          strcat(line, "Navigation");
        } else {
          screen_survey_line(snapshot, line);
        }
      } else {
        strcat(line, "Hold");
      }
      break;
    case SCREEN_ROW_SUSPENDED:
      reason = NULL;
      if (snapshot->position_hold == 0 &&
          screen_survey_done(snapshot) < (uint32_t)snapshot->douglas_duration) {
        reason = screen_survey_suspended(snapshot);
      }
      if (reason != NULL) {
        sprintf(line, "%9sSuspended: %13.13s", "", reason);
      } else {
        libc_copy(line, "");
      }
      break;
    case SCREEN_ROW_LATITUDE:
      screen_angle_line(snapshot, snapshot->position[0], false, "LAT", line);
      break;
    case SCREEN_ROW_LONGITUDE:
      screen_angle_line(snapshot, snapshot->position[1], true, "LON", line);
      break;
    default:
      break;
  }
}

/* The rows of the column beside the mode lines status_screen_tfom
 * fills. */
#define SCREEN_ROW_TFOM 1

#define SCREEN_ROW_INTERVAL 2

#define SCREEN_ROW_HOLD_THRESHOLD 3

#define SCREEN_ROW_UNCERTAINTY 4

/* The TFOM's code, which tfom_code takes from the float's bits
 * (0x4a2ca). */
static int16_t screen_tfom_code(const status_snapshot_record* snapshot) {
  union libc_float tfom = {.value = snapshot->tfom};

  return tfom_code(tfom.bits);
}

/* The screen's column beside the mode lines by row: TFOM and FFOM, the
 * 1 PPS TI, the holdover threshold and the uncertainty's heading; no
 * other row writes the line (0x4a25a). */
void status_screen_tfom(uint8_t row, status_snapshot_record* snapshot,
                        char* line) {
  static const char TI_RESOLUTION = -10;
  static const char THRESHOLD_RESOLUTION = -9;
  static const uint8_t ROOMY = 10; /* TI texts that fit the long name */
  static const uint8_t CLOSE = 15; /* the short */
  char text[34];
  uint8_t length;

  switch (row) {
    case SCREEN_ROW_TFOM:
      if (snapshot->ffom_valid != 0) {
        sprintf(text, "%d", snapshot->ffom);
      } else {
        libc_copy(text, "--");
      }
      sprintf(line, "TFOM     %d%13sFFOM    %2s", screen_tfom_code(snapshot),
              "", text);
      break;
    case SCREEN_ROW_INTERVAL:
      /* The flag is interval_mean_flag's first byte (0x4a2ee). */
      if (snapshot->interval_mean_flag >> 8 != 0) {
        format_si(float_to_double(snapshot->interval_mean), TI_RESOLUTION,
                  SCREEN_EVERY_DIGIT, "s ", text);
        length = libc_length(text);
        if (length <= ROOMY) {
          strcat(text, "relative to GPS");
        } else if (length <= CLOSE) {
          strcat(text, "rel to GPS");
        } else {
          strcat(text, "rel GPS");
        }
      } else {
        libc_copy(text, " --");
      }
      sprintf(line, "1PPS TI %s", text);
      break;
    case SCREEN_ROW_HOLD_THRESHOLD:
      if (snapshot->holdover_limit_state == HOLDOVER_LIMIT_OFF) {
        libc_copy(text, " Off");
      } else {
        format_si(float_to_double(snapshot->holdover_limit_threshold),
                  THRESHOLD_RESOLUTION, SCREEN_EVERY_DIGIT, SCREEN_SECONDS,
                  text);
      }
      sprintf(line, "HOLD THR %s", text + 1);
      break;
    case SCREEN_ROW_UNCERTAINTY:
      libc_copy(line, "Holdover Uncertainty ____________");
      break;
    default:
      break;
  }
}

/* The screen's height line: the position's source, HGT, and the height
 * in m above mean sea level (0x49ac4). */
void status_screen_height(status_snapshot_record* snapshot, char* line) {
  static const float CENTIMETERS_PER_METER = 100.0f;
  float height = float_divide(integer_to_float(snapshot->position[2]),
                              CENTIMETERS_PER_METER);
  char value[21];
  char label[9];

  libc_copy(label, snapshot->position_source);
  strcat(label, "HGT");
  sprintf(value, "%+9.2f m  (MSL)", float_to_double(height));
  sprintf(line, "%-15s%s", label, value);
}

/* The suffix of the power-up line, or of the recovery line by its own
 * index, power-up's fine frequency or phase alignment; with the TI
 * reading for those that settle it (0x4a4d6). */
void status_screen_mode_suffix(status_screen_line line,
                               status_snapshot_record* snapshot, char* text) {
  static const uint8_t TI_DIGITS = 4;
  pll_powerup_suffix suffix;
  char* words;
  bool with_interval = false;
  char reading[10];
  char bracketed[16];

  if (line == STATUS_SCREEN_LINE_POWERUP) {
    suffix = snapshot->powerup_suffix;
  } else if (snapshot->recovery_suffix == PLL_RECOVERY_SUFFIX_FINE_FREQUENCY) {
    suffix = PLL_POWERUP_SUFFIX_FINE_FREQUENCY;
  } else if (snapshot->recovery_suffix == PLL_RECOVERY_SUFFIX_PHASE_ALIGNMENT) {
    suffix = PLL_POWERUP_SUFFIX_PHASE_ALIGNMENT;
  } else {
    suffix = PLL_POWERUP_SUFFIX_NONE;
  }
  switch (suffix) {
    case PLL_POWERUP_SUFFIX_WARM_UP:
      words = ": OCXO warm-up";
      break;
    case PLL_POWERUP_SUFFIX_GPS_ACQUISITION:
      words = ": GPS acquisition";
      break;
    case PLL_POWERUP_SUFFIX_COARSE:
      if (snapshot->interval_valid != 0) {
        words = ": coarse freq adj";
        with_interval = true;
      } else {
        words = ": coarse frequency adjustment";
      }
      break;
    case PLL_POWERUP_SUFFIX_FINE_FREQUENCY:
      if (snapshot->interval_valid != 0) {
        words = ": fine freq adj";
        with_interval = true;
      } else {
        words = ": fine frequency adjustment";
      }
      break;
    case PLL_POWERUP_SUFFIX_PHASE_ALIGNMENT:
      words = ": phase alignment";
      with_interval = true;
      break;
    case PLL_POWERUP_SUFFIX_LEAP_SECOND:
      words = ": leap second determination";
      break;
    case PLL_POWERUP_SUFFIX_NONE:
    default:
      words = "";
      break;
  }
  if (with_interval && snapshot->interval_valid != 0) {
    format_si(snapshot->interval, (char)snapshot->interval_tag, TI_DIGITS,
              SCREEN_SECONDS, reading);
    sprintf(bracketed, "[TI %9.9s]", reading);
    sprintf(text, "%-18.18s%14s", words, bracketed);
  } else {
    libc_copy(text, words);
  }
}

/* Whether bit bit of a value is set, the value sign-extended
 * (0x4a3ea). */
bool bit_is_set(int16_t value, int16_t bit) {
  if ((cpu_long_bit(bit) & value) != 0) {
    return true;
  }
  return false;
}

/* 1 if any of bits 1 to 3 is set: the internal power supplies'
 * (0x4a406). */
uint8_t bits_1_to_3_any(int16_t value) {
  const uint8_t failed =
      bit_is_set(value, 1) | bit_is_set(value, 2) | bit_is_set(value, 3);

  return failed;
}

/* 1 if bit 4 or 5 is set: the oven's power (0x4a452). */
uint8_t bits_4_5_any(int16_t value) {
  const uint8_t failed = bit_is_set(value, 4) | bit_is_set(value, 5);

  return failed;
}

/* 1 if bit 6 or 7 is set: the EFC's (0x4a47e). */
uint8_t bits_6_7_any(int16_t value) {
  const uint8_t failed = bit_is_set(value, 6) | bit_is_set(value, 7);

  return failed;
}

/* 1 if bit 8 or 9 is set: the GPS receiver's (0x4a4aa). */
uint8_t bits_8_9_any(int16_t value) {
  const uint8_t failed =
      bit_is_set(value, STATUS_HARDWARE_BIT_GPS_PPS_FAILURE) |
      bit_is_set(value, STATUS_HARDWARE_BIT_GPS_FAILURE);

  return failed;
}

/* A health monitor test: nonzero when the hardware condition's bits say
 * the part failed.  status_screen passes it the condition and the
 * entry's bit (0x4aed2), which only bit_is_set reads. */
typedef uint8_t screen_health_test(int16_t condition, int16_t bit);

/* One of the health monitor's parts, which status_screen prints as
 * "%s: %-3s%s", name, OK or Err, suffix. */
typedef struct screen_health_part {
  char* name; /* NULL ends the table */
  screen_health_test* test;
  int16_t bit;
  char* suffix; /* the space before the next */
} screen_health_part;

/* The health monitor's parts, by status_hardware_condition's bits
 * (0x4d034, 14 bytes each, a NULL name its end). */
static const screen_health_part SCREEN_HEALTH_PARTS[] = {
    {"Self Test", (screen_health_test*)bit_is_set, 0, "   "},
    {"Int Pwr", (screen_health_test*)bits_1_to_3_any, 1, "  "},
    {"Oven Pwr", (screen_health_test*)bits_4_5_any, 4, "  "},
    {"OCXO", (screen_health_test*)bit_is_set, 12, "  "},
    {"EFC", (screen_health_test*)bits_6_7_any, 6, "  "},
    {"GPS Rcv", (screen_health_test*)bits_8_9_any, 9, ""},
    {NULL, NULL, 0, NULL},
};

/* The mode lines, Locked, Recovery, Holdover and Power-up, the snapshot's
 * marked, and the null text that ends them (status_screen_mode_lines, 0x4cff0).
 * Aligned to 2, as its type, which smartclock.h packs, is not: gcc
 * reads the text pointers with long accesses, which the CPU32 faults
 * on at an odd address. */
static const status_screen_mode_line
    __attribute__((aligned(2))) SCREEN_MODE_LINES[] = {
        {STATUS_SCREEN_LINE_LOCKED, 0, "Locked to "},
        {STATUS_SCREEN_LINE_RECOVERY, 0, "Recovery"},
        {STATUS_SCREEN_LINE_HOLDOVER, 0, "Holdover"},
        {STATUS_SCREEN_LINE_POWERUP, 0, "Power-up"},
        {STATUS_SCREEN_LINE_NONE, 0, NULL},
};

/* The mode line the snapshot's mode marks (0x4a97c). */
static status_screen_line screen_mode_line(pll_screen_mode mode) {
  switch (mode) {
    case PLL_MODE_HOLDOVER_MANUAL:
    case PLL_MODE_HOLDOVER:
      return STATUS_SCREEN_LINE_HOLDOVER;
    case PLL_MODE_RECOVERY:
      return STATUS_SCREEN_LINE_RECOVERY;
    case PLL_MODE_POWERUP:
      return STATUS_SCREEN_LINE_POWERUP;
    case PLL_MODE_LOCKED:
      return STATUS_SCREEN_LINE_LOCKED;
    default:
      return STATUS_SCREEN_LINE_NONE;
  }
}

/* The holdover line's suffix: manual, or why it waits (0x4aa46). */
static char* screen_holdover_suffix(const status_snapshot_record* snapshot) {
  if (snapshot->mode == PLL_MODE_HOLDOVER_MANUAL) {
    return ": manually initiated";
  }
  switch (snapshot->holdover_waiting_reason) {
    case HOLD_CAUSE_MANUAL:
      return ": manually initiated";
    case HOLD_CAUSE_GPS:
      return snapshot->external_reference == 0 ? ": GPS 1PPS CLK invalid"
                                               : ": EXT 1PPS CLK invalid";
    case HOLD_CAUSE_TI_ERROR:
    case HOLD_CAUSE_HARDWARE_FAILURE:
      return ": internal hardware problem";
    case HOLD_CAUSE_TI_LIMIT_EXCEEDED:
      return ": 1PPS TI exceeds hold threshold";
    default:
      return "";
  }
}

/* The marked mode line's suffix, into text where it builds one
 * (0x4a9cc). */
static char* screen_mode_suffix(status_screen_line line, bool locked,
                                status_snapshot_record* snapshot, char* text) {
  switch (line) {
    case STATUS_SCREEN_LINE_LOCKED:
      libc_copy(text, snapshot->external_reference == 0 ? "GPS" : "Ext");
      strcat(text, locked ? "" : ": stabilizing frequency");
      return text;
    case STATUS_SCREEN_LINE_RECOVERY:
    case STATUS_SCREEN_LINE_POWERUP:
      status_screen_mode_suffix(line, snapshot, text);
      return text;
    case STATUS_SCREEN_LINE_HOLDOVER:
      return screen_holdover_suffix(snapshot);
    default:
      return "";
  }
}

/* The satellite columns' rows, beside the position column. */
static const uint8_t SCREEN_SATELLITE_ROWS = 6;

/* Prints the receiver status screen from a snapshot through write and
 * print, after clearing the terminal for clear 1: synchronization, the
 * mode lines with TFOM, FFOM, the TI and holdover beside them,
 * acquisition with the satellites and the position, and the health
 * monitor (0x4a8a8). */
void status_screen(status_snapshot_record* snapshot, bool clear,
                   write_function* write, printf_function* print) {
  static const char ESCAPE = 0x1b;
  static const uint8_t PREDICTION_DIGITS = 4;
  static const uint8_t RAIM_MARK = 15; /* where the health line shows it */
  const satellite_list_entry* tracked = snapshot->tracked;
  const satellite_list_entry* not_tracked = snapshot->not_tracked;
  const screen_health_part* part;
  const status_screen_mode_line* mode_line;
  status_screen_line current;
  bool locked;
  bool attempting;
  bool failed;
  uint8_t raim_option = 0;
  uint8_t row;
  char* words;
  char* suffix;
  char* label;
  char tracked_number[5];
  char tracked_level[4];
  char tracked_cell[7];
  char first_number[5];
  char first_cell[7];
  char second_number[5];
  char second_cell[8];
  char line[80];
  char text[41];

  if (clear) {
    print("%c%c%c%c%c%c%c", ESCAPE, '[', '2', 'J', ESCAPE, '[', 'H');
  }
  write(
      "------------------------------- Receiver Status "
      "-------------------------------\r\n");
  write(" \r\n");
  write("SYNCHRONIZATION ............................");
  locked = false;
  switch (snapshot->stage) {
    case PLL_STAGE_POWERUP:
    case PLL_STAGE_DIAG:
    case PLL_STAGE_FATAL_ERROR:
      words = "............... [ Outputs Invalid ]";
      break;
    case PLL_STAGE_NORMAL_PLL:
      locked = true;
      words = "................. [ Outputs Valid ]";
      break;
    default:
      words = " [ Outputs Valid/Reduced Accuracy ]";
      break;
  }
  print("%s\r\n", words);

  write(
      "SmartClock Mode ___________________________   Reference Outputs "
      "_______________\r\n");
  current = screen_mode_line(snapshot->mode);
  row = 1;
  for (mode_line = SCREEN_MODE_LINES; mode_line->text != NULL; mode_line++) {
    if (current == mode_line->mode) {
      suffix = screen_mode_suffix(current, locked, snapshot, text);
      libc_copy(line, ">> ");
    } else {
      suffix = "";
      libc_copy(line, "   ");
    }
    strcat(line, mode_line->text);
    strcat(line, suffix);
    print("%-46.46s", line);
    status_screen_tfom(row, snapshot, line);
    print("%s\r\n", line);
    row++;
  }

  if (snapshot->kenneth_predicted_valid == 0) {
    libc_copy(text, " --");
  } else {
    format_si(float_to_double(snapshot->kenneth_predicted),
              snapshot->kenneth_predicted_resolution, PREDICTION_DIGITS,
              SCREEN_SECONDS, text);
    strcat(text, "/initial 24 hrs");
  }
  print("%43s   Predict  %s\r\n", "", text + 1);
  if (current == STATUS_SCREEN_LINE_HOLDOVER ||
      current == STATUS_SCREEN_LINE_RECOVERY) {
    libc_copy(line, "Holdover Duration:");
    format_duration_short(snapshot->holdover_duration, text);
    strcat(line, text);
  } else {
    libc_copy(line, " ");
  }
  if (snapshot->kenneth_present_valid == 0) {
    label = "";
    libc_copy(text, " ");
  } else {
    label = "Present";
    format_si(float_to_double(snapshot->kenneth_present),
              snapshot->kenneth_present_resolution, PREDICTION_DIGITS,
              SCREEN_SECONDS, text);
  }
  print("%43s   %s  %s\r\n", line, label, text + 1);

  write("ACQUISITION ..........................................");
  if (snapshot->external_reference == 0) {
    words = snapshot->reference_valid != 0 && snapshot->pps_dead == 0
                ? ".. [ GPS 1PPS CLK Valid ]"
                : " [ GPS 1PPS CLK Invalid ]";
  } else {
    words = snapshot->gps_field_532[0] != 0 && snapshot->gps_field_532[1] == 0
                ? ".. [ EXT 1PPS CLK Valid ]"
                : " [ EXT 1PPS CLK Invalid ]";
  }
  print("%s\r\n", words);
  switch (snapshot->leap_second_pending) {
    case ONCORE_LEAP_SECOND_ADD:
      words = " +1 leap second pending";
      break;
    case ONCORE_LEAP_SECOND_SUBTRACT:
      words = " -1 leap second pending";
      break;
    default:
      words = "_______________________";
      break;
  }
  write("Satellite Status __________________________   ");
  print("Time _____%s\r\n", words);
  print("Tracking: %d        Not Tracking: %-2d%11s", snapshot->tracked_count,
        snapshot->not_tracked_count, "");
  status_screen_time(snapshot, line);
  print("%s\r\n", line);
  print(
      "%-16.16s   %-11.11s  %-11.11s%3s",
      snapshot->tracked_count == 0 ? "" : "PRN  El  Az   SS",
      snapshot->not_tracked_count == 0 ? "" : "PRN  El  Az",
      snapshot->not_tracked_count <= SCREEN_SATELLITE_ROWS ? "" : "PRN  El  Az",
      "");
  status_screen_sync(snapshot, text);
  print("%s %s\r\n",
        snapshot->external_reference == 0 ? "1PPS CLK" : "GPS 1PPS", text);

  attempting = false;
  for (row = 1; row <= SCREEN_SATELLITE_ROWS; row++) {
    const satellite_list_entry* first = not_tracked;
    const satellite_list_entry* second = not_tracked + SCREEN_SATELLITE_ROWS;

    format_satellite_number(tracked->satellite, tracked_number);
    format_level(tracked->level, tracked_level);
    format_satellite_cell(tracked->cell, tracked_cell);
    format_satellite_number(first->satellite, first_number);
    attempting |= mark_flag(first->attempting, (uint8_t*)first_number);
    format_satellite_cell(first->cell, first_cell);
    format_satellite_number(second->satellite, second_number);
    attempting |= mark_flag(second->attempting, (uint8_t*)second_number);
    format_satellite_cell(second->cell, second_cell);
    status_screen_position(row, snapshot, line);
    print("%3.3s  %6.6s  %3.3s   %3.3s  %6.6s  %3.3s  %6.6s%3s%s\r\n",
          tracked_number, tracked_cell, tracked_level, first_number, first_cell,
          second_number, second_cell, "", line);
    tracked++;
    not_tracked++;
  }
  print("ELEV MASK %2d deg%3s%-25.25s%2s", snapshot->mask_angle, "",
        attempting ? "*attempting to track" : "", "");
  status_screen_height(snapshot, line);
  print("%s\r\n", line);

  line[0] = '\0';
  failed = false;
  for (part = SCREEN_HEALTH_PARTS; part->name != NULL; part++) {
    char* result = "OK";

    if (part->test(snapshot->hardware_condition, part->bit) != 0) {
      result = "Err";
      failed = true;
    }
    sprintf(text, "%s: %-3s%s", part->name, result, part->suffix);
    strcat(line, text);
  }
  if (gps_message_supported(GPS_REQUEST_TRAIM, &raim_option) == 0 ||
      raim_option == 0) {
    line[RAIM_MARK] = '|';
  }
  write(
      "HEALTH MONITOR ......................................................");
  print("%s\r\n", failed ? " [ ERROR ]" : "... [ OK ]");
  print("%s", line);
}

/* Prints the status screen from status_screen_snapshot, for
 * :SYSTem:PRINt?; its first argument unread (0x4af94). */
void status_screen_print(uint8_t unread, write_function* write,
                         printf_function* print) {
  status_snapshot_record* snapshot = &status_screen_snapshot;

  status_screen(snapshot, false, write, print);
}

/* A @@Bb record's class by its health, none for no record. */
satellite_health_class satellite_track_class(
    oncore_visible_satellite* satellite) {
  satellite_health_class health;

  if (satellite != NULL) {
    switch (satellite->health) {
      case ONCORE_HEALTHY:
        health = SATELLITE_CLASS_HEALTHY;
        break;
      case ONCORE_HEALTHY_REMOVED:
      case ONCORE_UNHEALTHY_REMOVED:
        health = SATELLITE_CLASS_REMOVED;
        break;
      case ONCORE_UNHEALTHY:
        health = SATELLITE_CLASS_UNHEALTHY;
        break;
      default:
        health = SATELLITE_CLASS_UNKNOWN;
        break;
    }
  } else {
    health = SATELLITE_CLASS_UNKNOWN;
  }
  return health;
}
/* The @@Bb record of a satellite, by bisection of the records, which
 * the receiver sends sorted by number; NULL if none. */
oncore_visible_satellite* satellite_find(uint8_t id,
                                         gps_visibility_record* record) {
  oncore_visible_satellite* low = record->visibility.satellites;
  oncore_visible_satellite* high =
      &record->visibility.satellites[record->visibility.count];

  while (low < high) {
    oncore_visible_satellite* middle = low + (high - low) / 2;
    const uint8_t number = middle->satellite;

    if (number > id) {
      high = middle;
    } else if (number < id) {
      low = middle + 1;
    } else {
      return middle;
    }
  }
  return NULL;
}
/* A satellite's cell: none for an ID not a satellite's; for one not
 * tracked, ignored, unhealthy or acquiring, by its health and its
 * channel's band, if any; else its elevation and azimuth. */
void satellite_status(uint8_t tracked, uint8_t id, satellite_sets* sets,
                      gps_visibility_record* visibility, satellite_cell* cell) {
  oncore_visible_satellite* satellite;
  satellite_health_class health;

  if (satellite_id_valid(SATELLITE_ANY, id) != 0) {
    if (id <= GPS_LAST_SATELLITE) {
      satellite = satellite_find(id, visibility);
    } else {
      satellite = NULL;
    }
    if (tracked != 1) {
      health = satellite_track_class(satellite);
      if (health == SATELLITE_CLASS_REMOVED) {
        cell->status = SATELLITE_CELL_IGNORED;
        return;
      }
      if (health == SATELLITE_CLASS_UNHEALTHY) {
        cell->status = SATELLITE_CELL_UNHEALTHY;
        return;
      }
      if (satellite_in_set(SATELLITE_GPS, id, sets->acquiring) != 0 ||
          satellite_in_set(SATELLITE_PSEUDOLITE, id,
                           sets->pseudolites_acquiring) != 0) {
        cell->status = SATELLITE_CELL_ACQUIRING;
        return;
      }
      if (satellite_in_set(SATELLITE_GPS, id, sets->synchronized) != 0 ||
          satellite_in_set(SATELLITE_PSEUDOLITE, id,
                           sets->pseudolites_synchronized) != 0) {
        cell->status = SATELLITE_CELL_SYNCHRONIZED;
        return;
      }
      if (satellite_in_set(SATELLITE_GPS, id, sets->ephemeris) != 0 ||
          satellite_in_set(SATELLITE_PSEUDOLITE, id,
                           sets->pseudolites_ephemeris) != 0) {
        cell->status = SATELLITE_CELL_EPHEMERIS;
        return;
      }
    }
    satellite_elevation_azimuth(satellite, cell);
  } else {
    cell->status = SATELLITE_CELL_NONE;
  }
}
/* An angle in mas as its hemisphere, N or S, E or W by longitude, then
 * "%4d:%02d:%06.3f" degrees, minutes and seconds; a blank hemisphere for
 * zero or what rounds to it. */
void format_dms(int32_t mas, bool longitude, char* text) {
  uint16_t degrees;
  uint8_t minutes;
  double seconds;
  char hemisphere;

  if (mas > 0) {
    hemisphere = !longitude ? 'N' : 'E';
  } else if (mas < 0) {
    hemisphere = !longitude ? 'S' : 'W';
  } else {
    hemisphere = ' ';
  }
  mas_to_dms(mas, &degrees, &minutes, &seconds);
  sprintf(text, "%c%4d:%02d:%06.3f", hemisphere, degrees, minutes, seconds);
  if (screen_equal(text + 1, "   0:00:00.000")) {
    text[0] = ' ';
  }
}
/* :SYSTem:PRINt:LENGth?'s answer, the screen's lines. */
uint8_t status_screen_length(void) {
  static const uint8_t LINES = 23;

  return LINES;
}

/* A satellite's cell: its elevation and azimuth while the record holds
 * them, below 91 and 360 degrees; else no position. */
void satellite_elevation_azimuth(oncore_visible_satellite* satellite,
                                 satellite_cell* cell) {
  static const uint8_t ELEVATION_MOST = 90;
  static const uint16_t AZIMUTH_MOST = 359;

  if (satellite != NULL) {
    const uint8_t elevation = satellite->elevation;
    const uint16_t azimuth = satellite->azimuth;

    if (elevation <= ELEVATION_MOST && azimuth <= AZIMUTH_MOST) {
      cell->status = SATELLITE_CELL_POSITION;
      cell->elevation = elevation;
      cell->azimuth = azimuth;
      return;
    }
  }
  cell->status = SATELLITE_CELL_NO_POSITION;
}

/* A signal level as "%3d", or blanks when negative. */
void format_level(int16_t level, char* text) {
  if (level >= 0) {
    sprintf(text, "%3d", level);
  } else {
    libc_copy(text, "   ");
  }
}
