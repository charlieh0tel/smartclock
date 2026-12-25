/* From the 58503A 3704's rewritten/gps_reports.c, the Z3817A 3752's own beside
 * common/'s: command_log_add, whose code is the 58503A's but that its entry's
 * sender and code change places (gps_command_log_entry), and whose entry the
 * decompiler copies field by field where the image copies it whole
 * (docs/records/firmware-z3817a-3752-waves.md, "The function check"); the
 * console's GPS printouts, those the Z3817A's code carries relocated and those
 * it changes; and, last, the command log's line, the status's debug lines, the
 * Time RAIM page and the GPS Process Monitor; each written as this image's
 * where its code differs ("The export and the checks").  Its comments'
 * addresses are the Z3817A's.  Each keeps its generated prototype. */

/* Whether a place is past a command log's last entry. */
static bool gps_reports_log_past_last(const gps_command_log* log,
                                      const gps_command_log_entry* entry) {
  static const uint32_t ENTRIES = sizeof log->entries / sizeof log->entries[0];

  return entry >= log->entries + ENTRIES;
}

/* Takes a command log's oldest entry out of it. */
static void gps_reports_log_drop(gps_command_log* log) {
  if (gps_reports_log_past_last(log, ++log->read)) {
    log->read = log->entries;
  }
}

/* Logs a command gpsm_task sends, with the first byte after its ID as
 * the message text gives it in hex, and @@Ba's time made local, or the
 * clock's while it is not set; the oldest entry goes once the log is
 * full; 1 (0x5325e). */
int32_t command_log_add(gps_running_command* command, char* text) {
  /* the hex digits' place in gps_message_to_text's text, after "@@" and
   * the ID */
  static const uint8_t ARGUMENT_TEXT = 4;
  gps_command_log_entry entry;
  uint32_t date;
  time_of_day time;

  entry.sender = command->request.sender;
  entry.code = command->request.code;
  entry.message = command->message;
  entry.argument_text[0] = text[ARGUMENT_TEXT];
  entry.argument_text[1] = text[ARGUMENT_TEXT + 1];
  entry.argument_text[2] = 0;
  entry.query = command->query;
  if (get_date_time(&date, &time)) {
    entry.from_clock = 0;
    date = oncore_date_pack(gps.status.date);
    time = gps.status.time;
    utc_to_local(&date, &time);
  } else {
    entry.from_clock = 1;
  }
  entry.date = date;
  entry.time = time;

  gps_command_log_entry* next = command_log.write + 1;

  if (gps_reports_log_past_last(&command_log, next)) {
    next = command_log.entries;
  }
  if (next == command_log.read) {
    gps_reports_log_drop(&command_log);
  }
  /* The whole entry, its two bytes never set as the image's frame
   * leaves them. */
  *command_log.write = entry;
  command_log.write = next;
  return 1;
}

/* Prints the status snapshots frozen at a GPS receiver error, the
 * latest and the flagged one, and the command log copied with them,
 * leaving the copy to print again (0x535dc). */
void gps_print_1pps(void) {
  psos_pause(1);
  console_write("\r\n");
  if (status_snapshots_frozen != 0) {
    status_screen(&status_snapshot_latest, false, console_write,
                  (printf_function*)printf);
    console_write("\r\n\r\n");
    status_screen(&status_snapshot_flagged, false, console_write,
                  (printf_function*)printf);
    console_write("\r\n\r\n");
    gps_command_log_entry* read = command_log_snapshot.read;

    gps_print_command_log(&command_log_snapshot);
    command_log_snapshot.read = read;
  } else {
    console_write("(no GPS receiver errors were logged)\r\n");
  }
}

/* Prints the command log. */
void gps_print_commands(void) { gps_print_command_log(&command_log); }

/* Prints tst's receiver identification (0x4f770). */
void gps_print_id(void) {
  psos_pause(1);
  console_write("\r\n\r\nGPS Receiver Identification\r\n");
  console_write("-----------------------------------------------------\r\n");
  printf("Model Number:       %s\r\n", gps.receiver_id.model_number);
  printf("Serial Number:      %s\r\n", gps.receiver_id.serial_number);
  printf("Manufacture Date:   %s\r\n", gps.receiver_id.manufacture_date);
  printf("Installed Options:  %s\r\n\r\n", gps.receiver_id.options);
  printf("Hardware P/N:       %s\r\n", gps.receiver_id.hardware_part_number);
  printf("Software P/N:       %s\r\n", gps.receiver_id.software_part_number);
  printf("Software Version:   %s\r\n", gps.receiver_id.software_version);
  printf("Software Revision:  %s\r\n", gps.receiver_id.software_revision);
  printf("Software Date:      %s\r\n\r\n", gps.receiver_id.software_date);
  printf("Copyright Notice:   %s\r\n", gps.receiver_id.copyright);
}

/* Prints @@Bb, the satellites predicted visible (0x4f334). */
void gps_print_visibility(void) {
  psos_pause(1);
  printf("Visible Sats: %2d\r\n", (uint32_t)gps.visibility.count);
  console_write("\r\n");
  console_write("PN Code ID    Doppler    Elevation     Azimuth    Health\r\n");
  for (int32_t index = 0; index < gps.visibility.count; index++) {
    /* The health sign-extended, as the image passes it. */
    printf("   %2d          %5d         %2d          %3d        %02X\r\n",
           (uint32_t)gps.visibility.satellites[index].satellite,
           (int32_t)gps.visibility.satellites[index].doppler,
           (uint32_t)gps.visibility.satellites[index].elevation,
           (uint32_t)gps.visibility.satellites[index].azimuth,
           (int32_t)(int8_t)gps.visibility.satellites[index].health);
  }
}

/* Empties the command log. */
void command_log_clear(void) {
  command_log.write = command_log.entries;
  command_log.read = command_log.entries;
}

/* The divisors that make an Oncore's integer units printable: tenths
 * (DOPs), hundredths (cm to m) and thousandths (mm/s to m/s, ms to s). */
static const float GPS_REPORTS_TENTHS = 10.0f;

static const float GPS_REPORTS_HUNDREDTHS = 100.0f;

/* The ignored PRNs' list of the Instrument State Settings: four
 * columns of 31 characters and a NUL. */
#define GPS_REPORTS_IGNORED_COLUMNS 4

#define GPS_REPORTS_IGNORED_COLUMN_SIZE 32

/* A signed count of units, divided, for a "%f". */
static double gps_reports_scaled(int32_t value, float divisor) {
  return float_to_double(float_divide(integer_to_float(value), divisor));
}

/* An unsigned count of units, divided, for a "%f". */
static double gps_reports_scaled_unsigned(uint32_t value, float divisor) {
  return float_to_double(float_divide(unsigned_to_float(value), divisor));
}

/* Prints an @@Ba record: time, position, heights, DOP and the channels
 * (0x4f3dc). */
void gps_print_status(oncore_status_fields* status) {
  char text[80];

  psos_pause(1);
  printf("TIME %2d:%02d:%02d.%09d\tDATE  %2d/%02d/%04d\r\n",
         (uint32_t)status->time.hour, (uint32_t)status->time.minute,
         (uint32_t)status->time.second, status->fraction,
         (uint32_t)status->date.month, (uint32_t)status->date.day,
         (uint32_t)status->date.year);
  format_angle(text, status->latitude, 1);
  printf("LAT  %s\r\n", text);
  format_angle(text, status->longitude, 0);
  printf("LON  %s\t\tVIS SATS   %d\r\n", text, (uint32_t)status->visible_count);
  printf("HGT (msl)%18.2f\tTRACK SATS   %d\r\n",
         gps_reports_scaled(status->height_msl, GPS_REPORTS_HUNDREDTHS),
         (uint32_t)status->tracked_count);
  printf("HGT (gps)%18.2f\tRX STATUS   %02X\r\n",
         gps_reports_scaled(status->height_gps, GPS_REPORTS_HUNDREDTHS),
         (uint32_t)status->receiver_status);
  /* The image tests the pad before the DOP type (0x4f4dc), which the
   * decoders leave as it is, not the type, as the 58503A's does. */
  if (status->pad_22 == ONCORE_DOP_PDOP) {
    printf("PDOP%23.1f\r\n",
           gps_reports_scaled_unsigned(status->dop, GPS_REPORTS_TENTHS));
  } else {
    printf("HDOP%23.1f\r\n",
           gps_reports_scaled_unsigned(status->dop, GPS_REPORTS_TENTHS));
  }
  console_write("\r\n");
  console_write("CHN      SVID      MODE       SS      STATUS\r\n");
  for (int32_t channel = 0; channel < gps.channel_count; channel++) {
    /* The mode sign-extended, as the image passes it. */
    printf("%2d%10d%10d%10d        %02X\r\n", channel + 1,
           (uint32_t)status->channels[channel].satellite,
           (int32_t)(int8_t)status->channels[channel].mode,
           (uint32_t)status->channels[channel].signal_strength,
           (uint32_t)status->channels[channel].status);
  }
}

/* Prints the Instrument State Settings: the receiver's time, date,
 * settings, hold and initial positions, ignored satellites, DOP and
 * correction settings (0x4ecc4). */
void gps_print_instrument_state(void) {
  /* The ignored PRNs' list, built as one text across four columns of
   * 31 characters and split by a NUL at each column's end, as the
   * image's adjacent buffers are; the columns go on the four lines
   * after.  Until then it holds the other lines' texts. */
  static const uint8_t LAST_GPS = 32;
  /* @@Ar's fix algorithm in its low six bits, and the two option bits
   * above, each set for an option off. */
  static const uint8_t FIX_ALGORITHM_MASK = 0x3f;
  static const uint8_t FIX_AFC_TRACK_OFF = 0x40;
  static const uint8_t FIX_POSITION_FILTER_OFF = 0x80;
  char ignored[GPS_REPORTS_IGNORED_COLUMNS * GPS_REPORTS_IGNORED_COLUMN_SIZE +
               1];
  char other[16];
  const char* name;
  const char* operation;
  char sign;
  int8_t minutes;

  psos_pause(1);
  console_write(
      "\r\n------------------------- Instrument State Settings "
      "--------------------------\r\n");
  if (gps.gmt_offset.minutes < 0) {
    sign = '-';
    minutes = -gps.gmt_offset.minutes;
  } else {
    minutes = gps.gmt_offset.minutes;
    sign = gps.gmt_offset.sign == 0 ? '+' : '-';
  }
  printf("TIME   %02d:%02d:%02d    GMT CORR  %c%02dh:%02dm%24s",
         (uint32_t)gps.time.hour, (uint32_t)gps.time.minute,
         (uint32_t)gps.time.second, sign, (uint32_t)gps.gmt_offset.hours,
         (int32_t)minutes, "");
  printf("DATE   %02d/%02d/%04d\r\n", (uint32_t)gps.date.month,
         (uint32_t)gps.date.day, (uint32_t)gps.date.year);

  enabled_string(gps.position_hold, ignored);
  switch (gps.application_type) {
    case ONCORE_APPLICATION_AIR:
      name = "Air";
      break;
    case ONCORE_APPLICATION_HANDHELD:
      name = "Handheld";
      break;
    case ONCORE_APPLICATION_LAND:
      name = "Land";
      break;
    case ONCORE_APPLICATION_MARINE:
      name = "Marine";
      break;
    case ONCORE_APPLICATION_STATIC:
      name = "Static";
      break;
    default:
      name = "?";
      break;
  }
  printf("\r\nPOS HOLD   %-8s%42sAPPL   %s\r\n", ignored, "", name);
  const uint8_t options = gps.fix_algorithm & ~FIX_ALGORITHM_MASK;

  switch (gps.fix_algorithm & FIX_ALGORITHM_MASK) {
    case ONCORE_FIX_BEST_FOUR:
      name = "Best 4 satellites";
      break;
    case ONCORE_FIX_ALL_IN_VIEW:
      libc_copy(ignored, "N-in-view");
      if ((options & FIX_AFC_TRACK_OFF) != 0) {
        strcat(ignored, " / AFC Track Off");
      }
      if ((options & FIX_POSITION_FILTER_OFF) != 0) {
        strcat(ignored, " / Pos Filter Off");
      }
      name = ignored;
      break;
    default:
      name = "?";
      break;
  }
  switch (gps.fix_mode) {
    case ONCORE_IDLE:
      operation = "Idle";
      break;
    case ONCORE_POSITION_FIX:
      operation = "Pos Fix";
      break;
    default:
      operation = "?";
      break;
  }
  printf("FIX ALG    %-50sOPER   %s\r\n", name, operation);

  console_write("\r\nHold Position _____________________________   ");
  console_write("Initial Position _______________\r\n");
  format_angle(ignored, gps.hold_position.latitude, 1);
  format_angle(other, gps.position.latitude, 1);
  printf("LAT        %s  = %+10d ms   %s  = %+10d ms\r\n", ignored,
         gps.hold_position.latitude, other, gps.position.latitude);
  format_angle(ignored, gps.hold_position.longitude, 0);
  format_angle(other, gps.position.longitude, 0);
  printf("LON        %s  = %+10d ms   %s  = %+10d ms\r\n", ignored,
         gps.hold_position.longitude, other, gps.position.longitude);
  /* the held height in the column of its type, the ellipsoid's or mean
   * sea level's */
  if (gps.hold_height_type == ONCORE_HEIGHT_GPS) {
    sprintf(ignored, "%+8d cm", gps.hold_position.height);
    other[0] = 0;
  } else {
    ignored[0] = 0;
    sprintf(other, "%+8d cm", gps.hold_position.height);
  }
  printf("GPS HGT           %11s%24s%+8d cm\r\n", ignored, "",
         gps.position.height_gps);
  printf("MSL HGT           %11s%24s%+8d cm\r\n", other, "",
         gps.position.height_msl);

  console_write("\r\nSatellite Options _________________________   ");
  console_write("PRNs Ignored ___________________\r\n");
  for (uint8_t column = 0; column < GPS_REPORTS_IGNORED_COLUMNS; column++) {
    ignored[column * GPS_REPORTS_IGNORED_COLUMN_SIZE] = 0;
  }
  uint32_t mask = gps.ignored_satellites;

  for (uint8_t prn = 1; mask != 0 && prn <= LAST_GPS; prn++) {
    if ((mask & 1) != 0) {
      sprintf(other, "%2d, ", (uint32_t)prn);
      strcat(ignored, other);
    }
    mask >>= 1;
  }
  uint8_t length = libc_length(ignored);

  if (length == 0) {
    libc_copy(ignored, "(none ignored)");
  } else {
    ignored[length - 2] = 0; /* the last ", " */
  }
  for (uint8_t column = 1; column < GPS_REPORTS_IGNORED_COLUMNS; column++) {
    ignored[column * GPS_REPORTS_IGNORED_COLUMN_SIZE - 1] = 0;
  }
  printf("ELEV MASK  %-2d%33s%s\r\n", (uint32_t)gps.mask_angle, "", ignored);
  switch (gps.satellite_select) {
    case ONCORE_SELECT_AUTOMATIC:
      name = "Automatic";
      break;
    case ONCORE_SELECT_MANUAL:
      name = "Manual";
      break;
    case ONCORE_SELECT_HIGHEST_IN_SKY:
      name = "Highest-in-sky";
      break;
    default:
      name = "?";
      break;
  }
  printf("SELECTION  %-14s%21s%s\r\n", name, "",
         &ignored[1 * GPS_REPORTS_IGNORED_COLUMN_SIZE]);
  switch (gps.xdop_type) {
    case ONCORE_XDOP_GDOP:
      name = "GDOP";
      break;
    case ONCORE_XDOP_PDOP:
      name = "PDOP";
      break;
    case ONCORE_XDOP_HDOP:
      name = "HDOP";
      break;
    case ONCORE_XDOP_VDOP:
      name = "VDOP";
      break;
    case ONCORE_XDOP_TDOP:
      name = "TDOP";
      break;
    default:
      name = "?";
      break;
  }
  printf("DOP TYPE   %-4s           DOP HYST     %4.1f   %s\r\n", name,
         gps_reports_scaled_unsigned(gps.xdop_hysteresis, GPS_REPORTS_TENTHS),
         &ignored[2 * GPS_REPORTS_IGNORED_COLUMN_SIZE]);
  enabled_string(gps.ionospheric_correction, ignored);
  printf("ION CORR   %-8s       DOP 3D/2D    %4.1f   %s\r\n", ignored,
         gps_reports_scaled_unsigned(gps.xdop_threshold, GPS_REPORTS_TENTHS),
         &ignored[3 * GPS_REPORTS_IGNORED_COLUMN_SIZE]);

  console_write("\r\nCorrection Factors and Thresholds _________   ");
  console_write("General Status _________________\r\n");
  enabled_string(gps.utc_time, ignored);
  if (gps.utc_time == ONCORE_TIME_GPS) {
    strcat(ignored, " (GPS Time)");
  }
  switch (gps.leap_second_pending) {
    case ONCORE_NO_LEAP_SECOND:
      name = "None pending";
      break;
    case ONCORE_LEAP_SECOND_ADD:
      name = "+1 pending";
      break;
    case ONCORE_LEAP_SECOND_SUBTRACT:
      name = "-1 pending";
      break;
    default:
      name = "?";
      break;
  }
  printf("UTC CORR   %-19s                LEAP SEC  %-12s\r\n", ignored, name);
  printf("1PPS OFFS  %9d ns   POS FIX THR %3d\r\n", gps.pps_offset,
         (uint32_t)gps.position_fix_threshold);
  /* the delay as the engine gives it, not less the long at 0x10221e
   * (0x4f200) */
  printf("CABLE DLY     %6d ns   DIF OUT THR %3d s\r\n",
         gps.pps_cable_delay_given,
         (uint32_t)gps.differential_output_threshold);
}

/* Prints a command log, taking its entries, under this image's heading
 * and columns, a CID's among them, where the 58503A's prints "GPS
 * Receiver Command Log" (0x5353a). */
void gps_print_command_log(gps_command_log* log) {
  /* the most a log holds, one entry short of its ring */
  static const uint8_t MOST_COMMANDS = 20;
  char line[50];
  uint8_t printed;

  psos_pause(1);
  console_write("\r\n");
  console_write("VP Oncore Command Log __________________");
  printf(" [last %2d]\r\n", MOST_COMMANDS);
  console_write("Task   ID CID  Command     Date and Time Issued\r\n");
  console_write("--------------------------------------------------\r\n");
  for (printed = 0;
       printed < MOST_COMMANDS && gps_print_command(log, line) == 1;
       printed++) {
    printf("%s\r\n", line);
  }
  if (printed == 0) {
    console_write("(no commands issued since last queried)\r\n\r\n");
  }
}

/* Prints @@Bc, the best satellite combinations by xDOP (0x4e534).  Its
 * count is taken against a signed byte, as the image's loop does. */
void gps_print_best_combinations(void) {
  static const int8_t COMBINATION_SATELLITES =
      sizeof gps.xdop_table.combinations[0].satellites /
      sizeof gps.xdop_table.combinations[0].satellites[0];
  psos_pause(1);
  console_write("\r\n");
  printf("xDOP TYPE: %1d  VALID COMBOS: %1d  BEST-4 or N-IN-VIEW: %1d\r\n",
         (int32_t)(int8_t)gps.xdop_table.type, (uint32_t)gps.xdop_table.count,
         (int32_t)(int8_t)gps.xdop_table.mode);
  console_write("\r\nxDOP VALUE      SAT COMBO IDs\r\n");
  for (int8_t index = 0; index < gps.xdop_table.count; index++) {
    oncore_xdop_combination* combination = &gps.xdop_table.combinations[index];

    /* The xDOP sign-extended, as the image converts it. */
    printf(" %4.1f    ",
           gps_reports_scaled((int16_t)combination->xdop, GPS_REPORTS_TENTHS));
    for (int8_t satellite = 0; satellite < COMBINATION_SATELLITES;
         satellite++) {
      printf("  %2d", (uint32_t)combination->satellites[satellite]);
    }
    console_write("\r\n");
  }
  console_write("\r\n");
}

/* Prints @@Bk, the extended navigation data: DOPs, velocity, the ECEF
 * position, each channel's URA and the least squares matrix's triangle
 * (0x4e610). */
void gps_print_extension(void) {
  psos_pause(1);
  console_write("\r\n");
  printf("GDOP: %6.1f  PDOP: %6.1f  HDOP: %6.1f VDOP: %6.1f TDOP: %6.1f\r\n",
         gps_reports_scaled_unsigned(gps.extension.gdop, GPS_REPORTS_TENTHS),
         gps_reports_scaled_unsigned(gps.extension.pdop, GPS_REPORTS_TENTHS),
         gps_reports_scaled_unsigned(gps.extension.hdop, GPS_REPORTS_TENTHS),
         gps_reports_scaled_unsigned(gps.extension.vdop, GPS_REPORTS_TENTHS),
         gps_reports_scaled_unsigned(gps.extension.tdop, GPS_REPORTS_TENTHS));
  printf("MAG VAR: %4d VEL: n %5d e %5d u %5d AGE: %5d\r\n",
         (int32_t)gps.extension.magnetic_variation,
         (int32_t)gps.extension.velocity_north,
         (int32_t)gps.extension.velocity_east,
         (int32_t)gps.extension.velocity_up,
         (uint32_t)gps.extension.correction_age);
  printf("ECEF POSITION: x %11d y %11d z %11d\r\n", gps.extension.ecef_x,
         gps.extension.ecef_y, gps.extension.ecef_z);
  printf("URA PER CHANNEL: 1= %2d  2= %2d  3= %2d  4= %2d  5= %2d  6= %2d\r\n",
         (uint32_t)gps.extension.ura[0], (uint32_t)gps.extension.ura[1],
         (uint32_t)gps.extension.ura[2], (uint32_t)gps.extension.ura[3],
         (uint32_t)gps.extension.ura[4], (uint32_t)gps.extension.ura[5]);
  console_write("Least Squares Sym Matrix elements\r\n");
  printf("  %2d  %2d  %2d  %2d\r\n",
         (int32_t)gps.extension.least_squares_inverse[0],
         (int32_t)gps.extension.least_squares_inverse[1],
         (int32_t)gps.extension.least_squares_inverse[2],
         (int32_t)gps.extension.least_squares_inverse[3]);
  printf("   X  %2d  %2d  %2d\r\n",
         (int32_t)gps.extension.least_squares_inverse[4],
         (int32_t)gps.extension.least_squares_inverse[5],
         (int32_t)gps.extension.least_squares_inverse[6]);
  printf("   X   X  %2d  %2d\r\n",
         (int32_t)gps.extension.least_squares_inverse[7],
         (int32_t)gps.extension.least_squares_inverse[8]);
  printf("   X   X   X  %2d\r\n",
         (int32_t)gps.extension.least_squares_inverse[9]);
  printf("RECEIVER CLOCK BIAS: %6d  RECEIVER OSC OFFSET: %5d\r\n",
         (int32_t)gps.extension.clock_bias,
         (uint32_t)gps.extension.oscillator_offset);
  console_write("\r\n");
}

/* Prints @@Ce, the pseudorange corrections, and their average and
 * deviation (0x4eb16). */
void gps_print_pseudorange_corrections(void) {
  static const double TENTHS = 10.0;
  /* The image reads past @@Ce's six channels with eight. */
  oncore_corrections_fields* corrections = &gps.corrections;
  char week_time[18];

  psos_pause(1);
  console_write("\r\n");
  console_write("Pseudorange Correction Status ________________\r\n");
  /* the time, in tenths of a second of the week, in seconds */
  double time =
      double_divide_reversed(TENTHS, unsigned_to_double(corrections->time));

  format_duration(time, week_time);
  printf("\r\nGPS TIME    %8.1f / %s\r\n", time, week_time);
  console_write("----------------------------------------------\r\n");
  console_write("Ch     PRN    Range (m)     Rate (m/s)   Eph #\r\n");
  console_write("----------------------------------------------\r\n");
  for (uint8_t channel = 0; channel < gps.channel_count; channel++) {
    uint8_t satellite = corrections->channels[channel].satellite;

    if (satellite != 0) {
      printf(" %d      %2d    %9.2f       %6.3f      %3d\r\n", channel + 1,
             (uint32_t)satellite,
             gps_reports_scaled(corrections->channels[channel].range_correction,
                                GPS_REPORTS_HUNDREDTHS),
             gps_reports_scaled(corrections->channels[channel].rate_correction,
                                GPS_REPORTS_THOUSANDTHS),
             (uint32_t)corrections->channels[channel].issue_of_data);
    }
  }
  console_write("\r\nDerived Statistics ___________________________\r\n");
  printf("AVG  %.2f m    STD DEV  %.2f m\r\n", gps.correction_average,
         gps.correction_deviation);
}

/* Prints the survey's averaged position and height, the MSL one while
 * gps.engine's bit 6 is set, else the GPS one, its count while averaging,
 * and how many channels' status has bit 7 (0x4f218). */
void gps_print_average(void) {
  static const double HUNDREDTHS = 100.0;
  static const uint8_t CHANNEL_BIT_7 = 0x80;
  char text[80];
  uint8_t used = 0;

  psos_pause(1);
  console_write("\r\n");
  format_dms_precise(text, gps.average_latitude, true);
  printf("AVG LAT  %+3.6f = %s\r\n", gps.average_latitude, text);
  format_dms_precise(text, gps.average_longitude, false);
  printf("AVG LON  %+3.6f = %s\r\n", gps.average_longitude, text);
  double* height = (gps.engine & GPS_ENGINE_HEIGHT_MSL) != 0
                       ? &gps.average_height_msl
                       : &gps.average_height_gps;

  printf("AVG HGT  %+3.6f\r\n",
         double_divide_reversed_pointer(HUNDREDTHS, height));
  if (gps.position_hold == 0) {
    printf("N %11d\r\n", gps.average_count);
    printf("Averaging: ON ");
  } else {
    printf("Averaging: OFF");
  }
  for (uint8_t channel = 0; channel < gps.channel_count; channel++) {
    if ((gps.status.channels[channel].status & CHANNEL_BIT_7) != 0) {
      used++;
    }
  }
  printf("  Sats with bit 7: %2d\r\n", (uint32_t)used);
}

/* The name of a GPS request's sender, as the command log and the GPS
 * Process Monitor print it (their jump tables at 0x533be and
 * 0x538fc). */
static const char* gps_reports_sender_name(gps_request_sender sender) {
  switch (sender) {
    case GPS_SENDER_SETTING:
      return "SCPI1";
    case GPS_SENDER_SETTING_OTHER:
      return "SCPI2";
    case GPS_SENDER_SEQUENCE:
      return "PLL";
    case GPS_SENDER_COMMAND_MONITOR:
      return "GPSc";
    case GPS_SENDER_STATUS_MONITOR:
      return "GPSs";
    default:
      return "?";
  }
}

/* "OK" or "Fail" for a monitor's failed flag. */
static const char* gps_reports_failed(uint8_t failed) {
  return failed != 0 ? "Fail" : "OK";
}

/* Takes a command log's oldest entry and prints it into a line: its
 * sender, the request's code, the message's index and ID, the argument's
 * text, q or c, the date and time, and e for a time not the clock's; 0
 * when the log is empty, else 1 (0x53344).  The 58503A 3704's prints the
 * code alone. */
bool gps_print_command(gps_command_log* log, char* line) {
  if (log->read == log->write) {
    return 0;
  }
  gps_command_log_entry entry = *log->read;
  char date[12];
  char time[10];

  gps_reports_log_drop(log);
  format_date(clock_date_of(entry.date), date);
  format_time(entry.time, time);
  const char* sender = gps_reports_sender_name(entry.sender);

  sprintf(line, "%-5s %3d %3d  %-2.2s %-2s [%s]   %11s  %8s %s", sender,
          (int32_t)entry.code, (int32_t)entry.message,
          oncore_message_entry_at(entry.message)->id, entry.argument_text,
          entry.query == GPS_ARGUMENTS_SET ? "c" : "q", date, time,
          entry.from_clock != 0 ? " " : "e");
  return 1;
}

/* Prints gps.status as three "gs: " lines, for the console word
 * abr_stat (0x4f5a0), its height the GPS one or, for an engine of
 * GPS_ENGINE_HEIGHT_MSL, the MSL one, where the 58503A 3704's prints the
 * MSL one.  It drops the sixth channel's comma, the last of six, so that
 * of eight the sixth has none and the eighth keeps its own; and eight
 * overrun its line of 80. */
void gps_debug_status(void) {
  char part[80];
  char line[80];

  debug_sprintf(line, "gs: %02d:%02d:%02d.%09d,%2d/%02d/%04d,",
                (uint32_t)gps.status.time.hour,
                (uint32_t)gps.status.time.minute,
                (uint32_t)gps.status.time.second, gps.status.fraction,
                (uint32_t)gps.status.date.month, (uint32_t)gps.status.date.day,
                (uint32_t)gps.status.date.year);
  format_angle(part, gps.status.latitude, 1);
  strcat(line, part);
  format_angle(part, gps.status.longitude, 0);
  strcat(line, part);
  printf("%s,%4.2f\r\n", line,
         gps_reports_scaled((gps.engine & GPS_ENGINE_HEIGHT_MSL) != 0
                                ? gps.status.height_msl
                                : gps.status.height_gps,
                            GPS_REPORTS_HUNDREDTHS));
  debug_sprintf(line, "gs: %d,%d,%02X,", (uint32_t)gps.status.visible_count,
                (uint32_t)gps.status.tracked_count,
                (uint32_t)gps.status.receiver_status);
  printf("%s%2.1f\r\n", line,
         gps_reports_scaled_unsigned(gps.status.dop, GPS_REPORTS_TENTHS));
  libc_copy(line, "gs: ");
  for (int32_t channel = 0; channel < gps.channel_count; channel++) {
    oncore_channel_status* tracked = &gps.status.channels[channel];

    debug_sprintf(part, "%02d,%1d,%03d,%02X,", (uint32_t)tracked->satellite,
                  (int32_t)(int8_t)tracked->mode,
                  (uint32_t)tracked->signal_strength,
                  (uint32_t)tracked->status);
    if (channel == GPS_SIX_CHANNELS - 1) {
      part[libc_length(part) - 1] = 0; /* the last comma */
    }
    strcat(line, part);
  }
  strcat(line, "\r\n");
  console_write(line);
}

/* Prints @@Bn's or @@En's Time RAIM status, and each channel's time
 * estimate, starred when the channel is used for position; or that Time
 * RAIM is not installed (0x4e7ee).  The 58503A 3704's with this image's
 * texts and the alarm limit in 10 ns. */
void gps_print_time_raim(void) {
  /* @@Bn's pulse reference past oncore_pulse_sync's two */
  static const uint8_t PULSE_EPOCH = 2;
  /* alarm_limit's unit, ns */
  static const int32_t ALARM_LIMIT_NS = 10;
  oncore_raim_fields* raim = &gps.raim;
  const char* text;
  const char* output;
  char limit[10];
  bool listed = false;

  psos_pause(1);
  console_write("\r\n\r\n");
  if ((gps.engine & GPS_ENGINE_TRAIM) == 0) {
    console_write("Time RAIM capability is not installed.\r\n");
    return;
  }
  printf(
      "------------------------ Time RAIM Status "
      "------------------------\r\n");
  printf("MODE       %-16s", raim->raim_on == 1 ? "On" : "Off");
  switch (gps.raim_assessment) {
    case GPS_RAIM_INACTIVE:
      text = "Inactive";
      break;
    case GPS_RAIM_OK:
      text = "OK";
      break;
    case GPS_RAIM_ALARM_DETECTED:
      text = "Alarm Detected";
      break;
    case GPS_RAIM_ALARM:
      text = "Alarm";
      break;
    default:
      text = "?";
      break;
  }
  printf("%11sAssessment: %-14s\r\n", "", text);
  printf("%38s# Alarms:   %d   (%d detected)\r\n", "",
         (uint32_t)gps_counts.raim_alarms, (uint32_t)gps_counts.raim_detected);
  console_write(
      "\r\nTime Solution _____________________   1PPS Pulse "
      "_________________\r\n");
  switch (raim->solution_status) {
    case ONCORE_RAIM_OK:
      text = "OK";
      break;
    case ONCORE_RAIM_ALARM:
      text = "** ALARM **";
      break;
    case ONCORE_RAIM_UNKNOWN:
      text = "Unknown";
      break;
    default:
      text = "?";
      break;
  }
  printf("RAIM STAT  %-24s   STATUS    %s\r\n", text,
         raim->pulse_status != 0 ? "On" : "Off");
  switch (raim->raim_status) {
    case ONCORE_RAIM_DETECT_AND_ISOLATE:
      text = "Detection/Isolation";
      break;
    case ONCORE_RAIM_DETECT_ONLY:
      text = "Detection Only";
      break;
    case ONCORE_RAIM_NEITHER:
      text = "Neither";
      break;
    default:
      text = "?";
      break;
  }
  switch (raim->pps_mode) {
    case ONCORE_PPS_OFF:
      output = "Always Off";
      break;
    case ONCORE_PPS_ON:
      output = "Always On";
      break;
    case ONCORE_PPS_WHEN_TRACKING:
      output = "When Tracking";
      break;
    case ONCORE_PPS_WHEN_RAIM_OK:
      output = "When Time RAIM OK";
      break;
    default:
      output = "?";
      break;
  }
  printf("\r\nISOL/DET   %-24s   OUTPUT    %s\r\n", text, output);
  /* An unknown reference leaves the isolation's text: the image's
   * default sets another register (0x4e9fc). */
  if (raim->pulse_sync == ONCORE_PULSE_UTC) {
    text = "UTC";
  } else if (raim->pulse_sync == ONCORE_PULSE_GPS) {
    text = "GPS";
  } else if (raim->pulse_sync == PULSE_EPOCH) {
    text = "Epoch";
  }
  sprintf(limit, "%d ns", raim->alarm_limit * ALARM_LIMIT_NS);
  printf("ALARM LIM  %-24s   TIME REF  %s\r\n", limit, text);
  sprintf(limit, "%d ns", (uint32_t)raim->sigma);
  printf("SIGMA EST  %-24s   SAWT ERR  %+d ns\r\n", limit,
         (int32_t)raim->sawtooth);
  console_write(
      "\r\nFractional Time Estimates "
      "_______________________________________\r\n");
  console_write("\r\nCh    PRN    Time (ns)\r\n");
  console_write("----------------------\r\n");
  for (uint8_t channel = 0; channel < gps.channel_count; channel++) {
    uint8_t satellite = raim->channels[channel].satellite;

    if (satellite != 0) {
      printf(" %d     %2d%s   %9d\r\n", channel + 1, (uint32_t)satellite,
             satellite_used_for_position(satellite) != 0 ? "*" : " ",
             raim->channels[channel].time_estimate);
      listed = true;
    }
  }
  if (listed) {
    console_write("\r\n* tracking/used in time solution\r\n");
  }
}

/* Prints the "GPS Process Monitor" page: the task's state, gps_counts,
 * the last request and message, the response buffer's first bytes and
 * the receiver's health with its two monitors (0x53666).  The 58503A
 * 3704's with this image's texts and monitor states. */
void gps_print_process_monitor(void) {
  const char* text;
  const char* detail;

  psos_pause(1);
  console_write("\r\n");
  switch (gps_task_state) {
    case GPS_PROCESS_TASK_IDLE:
      text = "________ State: Task Idle";
      break;
    case GPS_PROCESS_SEND_COMMAND:
      text = "_____ State: Send Command";
      break;
    case GPS_PROCESS_WAIT_FOR_RESPONSE:
      text = " State: Wait for Response";
      break;
    default:
      text = "________________ State: ?";
      break;
  }
  printf("GPS Process Monitor _________________%s\r\n", text);
  printf("\r\nProcess Messages   Net:   %+6d%14s",
         gps_counts.received + (gps_counts.jam_errors - gps_counts.jammed) -
             gps_counts.sent,
         "");
  console_write("ONCORE Messages\r\n");
  console_write("--------------------------------");
  console_write("              ----------------\r\n");
  printf("%-9s  %5d   %6s  %5d%14s%-4s  %10d\r\n", "Msgs Rcvd",
         (uint32_t)gps_counts.received, "Errors",
         (uint32_t)gps_counts.received_errors, "", "Resp",
         gps_counts.responses_read);
  printf("%-9s  %5d   %6s  %5d%14s%-9s  %5d\r\n", "Msgs Sent",
         (uint32_t)gps_counts.sent, "Errors", (uint32_t)gps_counts.sent_errors,
         "", "Cmds Sent", (uint32_t)gps_counts.commands_sent);
  printf("%-9s  %5d   %6s  %5d%16s%-7s  %5d\r\n", "Msgs Jam",
         (uint32_t)gps_counts.jammed, "Errors", (uint32_t)gps_counts.jam_errors,
         "", "E Retry", (uint32_t)gps_counts.e_retries);
  printf("%48s%-7s  %5d\r\n", "", "T Retry", (uint32_t)gps_counts.t_retries);
  console_write(
      "Execution Status:                             Response Errors:\r\n");
  printf("%-9s  %5d   %-3s     %5d%14s%-9s  %5d\r\n", "Success",
         (uint32_t)gps_counts.successes, "NOP", (uint32_t)gps_counts.field_0e,
         "", "? Resp", (uint32_t)gps_counts.unknown_response);
  printf("%-9s  %5d   %-6s  %5d%14s%-9s  %5d\r\n", "Reject",
         (uint32_t)gps_counts.rejects, "? Cmd",
         (uint32_t)gps_counts.unknown_command, "", "Frame",
         (uint32_t)gps_counts.frame_errors);
  printf("%-9s  %5d   %-6s  %5d%14s%-9s  %5d\r\n", "Timeout",
         (uint32_t)gps_counts.timeouts, "? Sndr",
         (uint32_t)gps_counts.unknown_sender, "", "Cksum",
         (uint32_t)gps_counts.checksum_errors);
  printf("%-9s  %5d   %-6s  %5d\r\n", "Busy", (uint32_t)gps_counts.busy,
         "No Cmd", (uint32_t)gps_counts.no_command);
  printf("%-9s  %5d   %-6s  %5d\r\n", "Abort", (uint32_t)gps_counts.aborts,
         "No Qry", (uint32_t)gps_counts.no_query);

  console_write("\r\nLast Valid pSOS Msg: ");
  if (gps_last_command != NULL) {
    text = gps_reports_sender_name(gps_last_command->request.sender);
    switch (gps_last_command->request.argument_mode) {
      case GPS_ARGUMENTS_SET:
        detail = "change/execute";
        break;
      case GPS_ARGUMENTS_QUERY:
        detail = "query setting";
        break;
      default:
        detail = "? action";
        break;
    }
    printf("Sender: %-5s Cmd #: %-3d (%s)\r\n", text,
           (int32_t)gps_last_command->request.code, detail);
  } else {
    console_write("(none received)\r\n");
  }
  console_write("Last Rcvr Prgm Msg:  ");
  if (gps_last_program_message[0] != 0) {
    printf("%s\r\n", gps_last_program_message);
  } else {
    console_write("(none sent)\r\n");
  }

  /* The buffer's first 20 bytes, two digits each. */
  static const uint32_t SHOWN = 20;
  char bytes[2 * 20 + 1];
  /* Each byte as two hex digits; the loop that would strip a third
   * digit's leading 0 or f never finds one. */
  char hex[5];

  console_write("Response Buffer:  ");
  uint8_t* cursor = gps_response_buffer;

  bytes[0] = 0;
  while (cursor < gps_response_buffer + SHOWN) {
    sprintf(hex, "%hx", (uint16_t)*cursor);
    char* digits = hex;

    if (libc_length(hex) < 2) {
      digits[2] = 0;
      digits[1] = digits[0];
      digits[0] = '0';
    } else {
      while (libc_length(digits) > 2 && (*digits == '0' || *digits == 'f')) {
        digits++;
      }
    }
    strcat(bytes, digits);
    cursor++;
  }
  printf("%s\r\n", bytes);
  if (gps_commands_blocked != 0) {
    console_write("\r\n** GPS receiver commands are blocked **\r\n");
  }

  if (gps.receiver_health_failed != 0) {
    text = " Fail";
  } else {
    text = "__ OK";
  }
  printf("\r\nGPS Receiver Health _____________________________________%s\r\n",
         text);
  switch (gps.command_monitor_state) {
    case GPS_COMMAND_MONITOR_DISABLED:
      text = "disabled";
      break;
    case GPS_COMMAND_MONITOR_STANDBY:
      text = "monitoring";
      break;
    case GPS_COMMAND_MONITOR_QUERY:
      text = "querying";
      break;
    case GPS_COMMAND_MONITOR_QUERY_ACK:
      text = "wait for ack";
      break;
    default:
      text = "? state";
      break;
  }
  printf("Command Monitor   %-12s %-7s          %5d failures\r\n", text,
         gps_reports_failed(gps.command_monitor_failed),
         (uint32_t)gps_counts.command_monitor_failures);
  switch (gps.status_monitor_state) {
    case GPS_STATUS_MONITOR_DISABLED:
      text = "disabled";
      break;
    case GPS_STATUS_MONITOR_STANDBY:
      text = "monitoring";
      break;
    case GPS_STATUS_MONITOR_RECOVERY:
      text = "recovering";
      break;
    case GPS_STATUS_MONITOR_WAIT_RECOVER:
      text = "wait-recover";
      break;
    default:
      text = "? state";
      break;
  }
  printf("Status Monitor    %-12s %-7s          %5d failures\r\n", text,
         gps_reports_failed(gps.status_monitor_failed),
         (uint32_t)gps_counts.status_monitor_failures);
}
