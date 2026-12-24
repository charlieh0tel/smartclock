/* The 58501A prototype's reports on the GPS engine, 0x446e4 to 0x45012,
 * 0x45bf8 to 0x45e28 and 0x47044: the production images', printed
 * otherwise, and one they lack, the GPS task's counts. */
#include "firmware.h"

enum { CHANNELS = 6, CHANNEL_USED = 0x80 };
/* The satellites ignored are written as one text over four columns of 31
 * characters, each then ended by a NUL. */
enum { COLUMNS = 4, COLUMN_SIZE = 32, SATELLITES = 32 };
enum { HEADER_BYTES = 4, HEX_BYTES = 61 };

extern int printf(const char* format, ...);
extern uint32_t console_write(const char* text);
extern char* strcat(char* to, const char* from);
extern void enabled_string(uint8_t on, char* text);
extern void format_angle(char* text, int32_t angle, uint8_t latitude);
extern void format_dms_precise(char* text, double angle, uint8_t latitude);

/* 0x446e4: @@Bc.  The xDOP is printed in tenths, as it came. */
void gps_print_best_combinations(void) {
  psos_pause(1);
  console_write("\r\n");
  printf("xDOP TYPE: %1d  VALID COMBOS: %1d  BEST-4 or N-IN-VIEW: %1d\r\n",
         (int8_t)gps.xdop_table.type, gps.xdop_table.count,
         (int8_t)gps.xdop_table.mode);
  console_write("xDOP VALUE      SAT COMBO ID's\r\n");
  for (int8_t i = 0; i < gps.xdop_table.count; i++) {
    const oncore_xdop_combination* combination =
        &gps.xdop_table.combinations[i];
    printf("  %2d     ", (int16_t)combination->xdop);
    for (int8_t j = 0; j < CHANNELS; j++) {
      printf("  %2d", combination->satellites[j]);
    }
    console_write("\r\n");
  }
  console_write("\r\n");
}

/* 0x447a2: @@Bk.  The DOPs too are printed in tenths. */
void gps_print_extension(void) {
  const oncore_extension_fields* extension = &gps.extension;
  const int16_t* matrix = extension->least_squares_inverse;
  psos_pause(1);
  console_write("\r\n");
  printf("GDOP: %5d  PDOP: %5d  HDOP: %5d VDOP: %5d TDOP: %5d\r\n",
         extension->gdop, extension->pdop, extension->hdop, extension->vdop,
         extension->tdop);
  printf("MAG VAR: %4d VEL: n %5d e %5d u %5d AGE: %5d\r\n",
         extension->magnetic_variation, extension->velocity_north,
         extension->velocity_east, extension->velocity_up,
         extension->correction_age);
  printf("ECEF POSITION: x %11d y %11d z %11d\r\n", extension->ecef_x,
         extension->ecef_y, extension->ecef_z);
  printf("URA PER CHANNEL: 1= %2d  2= %2d  3= %2d  4= %2d  5= %2d  6= %2d\r\n",
         extension->ura[0], extension->ura[1], extension->ura[2],
         extension->ura[3], extension->ura[4], extension->ura[5]);
  console_write("Least Squares Sym Matrix elements\r\n");
  printf("  %2d  %2d  %2d  %2d\r\n", matrix[0], matrix[1], matrix[2],
         matrix[3]);
  printf("   X  %2d  %2d  %2d\r\n", matrix[4], matrix[5], matrix[6]);
  printf("   X   X  %2d  %2d\r\n", matrix[7], matrix[8]);
  printf("   X   X   X  %2d\r\n", matrix[9]);
  printf("RECEIVER CLOCK BIAS: %6d  RECEIVER OSC OFFSET: %5d\r\n",
         extension->clock_bias, extension->oscillator_offset);
  console_write("\r\n");
}

static uint8_t text_length(const char* text) {
  uint8_t length = 0;
  while (text[length] != 0) {
    length++;
  }
  return length;
}

static void ignored_list(char* text) {
  char number[16];
  for (int32_t i = 0; i < COLUMNS; i++) {
    text[i * COLUMN_SIZE] = 0;
  }
  uint32_t mask = gps.ignored_satellites;
  for (int8_t i = 1; mask != 0 && i <= SATELLITES; i++, mask >>= 1) {
    if (mask & 1) {
      debug_sprintf(number, "%2d, ", i);
      strcat(text, number);
    }
  }
  uint8_t length = text_length(text);
  if (length == 0) {
    const char* from = "(none ignored)";
    while ((*text++ = *from++) != 0) {
    }
    return;
  }
  text[length - 2] = 0;
}

static double tenths(uint16_t value) { return (float)(uint32_t)value / 10.0f; }

/* 0x44938.  debug_sprintf makes the held height and the satellites
 * ignored, and gives an empty text while debug messages are off: the
 * height is then missing, and the list says none. */
void gps_print_instrument_state(void) {
  char ignored[COLUMNS * COLUMN_SIZE];
  char text[COLUMN_SIZE];
  char other[16];
  const char* name;
  const char* operation;
  psos_pause(1);
  console_write(
      "\r\n------------------------- Instrument State Settings "
      "--------------------------\r\n");
  printf("TIME   %02d:%02d:%02d          GMT CORR  %+03dh:%02dm%18s",
         gps.time.hour, gps.time.minute, gps.time.second,
         *(const int16_t*)&gps.gmt_offset, (uint8_t)gps.gmt_offset.minutes, "");
  printf("DATE   %02d/%02d/%04d\r\n", gps.date.month, gps.date.day,
         gps.date.year);
  enabled_string(gps.position_hold, text);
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
  printf("\r\nPOS HOLD   %-8s%42sAPPL   %s\r\n", text, "", name);
  name = gps.fix_algorithm == ONCORE_FIX_ALL_IN_VIEW ? "N-in-view"
         : gps.fix_algorithm == ONCORE_FIX_BEST_FOUR ? "Best 4 satellites"
                                                     : "?";
  switch (gps.fix_mode) {
    case ONCORE_POSITION_FIX:
      operation = "Pos Fix";
      break;
    case ONCORE_IDLE:
      operation = "Idle";
      break;
    default:
      /* the image sets the algorithm's name here, and prints an operation
       * it never set */
      name = "?";
      operation = "?";
      break;
  }
  printf("FIX ALG    %-17s%33sOPER   %s\r\n", name, "", operation);
  console_write("\r\nHold Position _____________________________   ");
  console_write("Initial Position _______________\r\n");
  format_angle(text, gps.hold_position.latitude, 1);
  format_angle(other, gps.position.latitude, 1);
  printf("LAT        %s  = %+10d ms   %s  = %+10d ms\r\n", text,
         gps.hold_position.latitude, other, gps.position.latitude);
  format_angle(text, gps.hold_position.longitude, 0);
  format_angle(other, gps.position.longitude, 0);
  printf("LON        %s  = %+10d ms   %s  = %+10d ms\r\n", text,
         gps.hold_position.longitude, other, gps.position.longitude);
  if (gps.hold_height_type == ONCORE_HEIGHT_GPS) {
    debug_sprintf(text, "%+8d cm", gps.hold_position.height);
    other[0] = 0;
  } else {
    text[0] = 0;
    debug_sprintf(other, "%+8d cm", gps.hold_position.height);
  }
  printf("GPS HGT           %11s%24s%+8d cm\r\n", text, "",
         gps.position.height_gps);
  printf("MSL HGT           %11s%24s%+8d cm\r\n", other, "",
         gps.position.height_msl);
  console_write("\r\nSatellite Options _________________________   ");
  console_write("SVIDs Ignored __________________\r\n");
  ignored_list(ignored);
  for (int32_t i = 1; i < COLUMNS; i++) {
    ignored[i * COLUMN_SIZE - 1] = 0;
  }
  printf("MASK ANG   %-2d%33s%s\r\n", gps.mask_angle, "", ignored);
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
  printf("SELECTION  %-14s%21s%s\r\n", name, "", ignored + COLUMN_SIZE);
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
  printf("DOP TYPE   %-4s           XDOP HYST    %4.1f   %s\r\n", name,
         tenths(gps.xdop_hysteresis), ignored + 2 * COLUMN_SIZE);
  enabled_string(gps.ionospheric_correction, text);
  printf("ION CORR   %-8s       XDOP 3D/2D   %4.1f   %s\r\n", text,
         tenths(gps.xdop_threshold), ignored + 3 * COLUMN_SIZE);
  console_write("\r\nCorrection Factors and Thresholds _________   ");
  console_write("General Information ____________\r\n");
  enabled_string(gps.utc_time, text);
  if (gps.utc_time == ONCORE_TIME_GPS) {
    strcat(text, " (GPS time)");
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
  printf("UTC CORR   %-19s                LEAP SEC  %-12s\r\n", text, name);
  printf("1PPS OFFS  %9d ns   POS FIX THR %3d s\r\n", gps.pps_offset,
         gps.position_fix_threshold);
  printf("CABLE DLY     %6d ns   DIF OUT THR %3d s\r\n", gps.pps_cable_delay,
         gps.differential_output_threshold);
}

/* 0x44e0c: the position's average, which a word turns on and off here,
 * where position hold does in the production images. */
void gps_print_average(void) {
  char text[80];
  uint8_t used = 0;
  psos_pause(1);
  console_write("\r\n");
  format_dms_precise(text, gps.average[0], 1);
  printf("AVG LAT  %+3.6f = %s\r\n", gps.average[0], text);
  format_dms_precise(text, gps.average[1], 0);
  printf("AVG LON  %+3.6f = %s\r\n", gps.average[1], text);
  printf("AVG HGT  %+3.6f\r\n", gps.average[2] / 100.0);
  if (gps.average_running != 0) {
    printf("N %11d\r\n", gps.average_count);
  }
  printf(gps.average_running != 0 ? "Averaging: ON " : "Averaging: OFF");
  for (uint8_t i = 0; i < CHANNELS; i++) {
    if (gps.status.channels[i].status & CHANNEL_USED) {
      used++;
    }
  }
  printf("  Sats with bit 7: %2d\r\n", used);
}

/* 0x45bf8: the state as one, without the task's own after it, and a byte
 * inside it again. */
void clear_gps_debug(void) {
  memset(&gps, 0, sizeof gps);
  gps.field_357[0x25] = 0;
}

/* 0x45c16: only a title. */
void gps_print_id(void) {
  psos_pause(1);
  console_write("Receiver ID\r\n");
}

/* 0x45c30: only a title. */
void gps_print_survey(void) {
  psos_pause(1);
  console_write("Survey Position\r\n");
}

static void count_print(const char* name, uint16_t count) {
  printf("%-9s  %5d\r\n", name, count);
}

static void counts_print(const char* name, uint16_t count, const char* second,
                         uint16_t second_count) {
  printf("%-9s  %5d%25s%-9s  %5d\r\n", name, count, "", second, second_count);
}

/* 0x45c4a: the word gps_ppm's, the GPS task's counts. */
void gps_print_process_monitor(void) {
  psos_pause(1);
  console_write("\r\n");
  console_write(
      "\r\nGPS Process Status ______________________________________\r\n");
  printf("\r\npSOS Messages       Net:  %+6d         PVT6 Messages\r\n",
         gps_counts.received - gps_counts.sent);
  console_write("--------------------------------");
  console_write("         ----------------\r\n");
  printf("%-9s  %5d   %6s  %5d%9s%-9s  %5d\r\n", "Msgs Rcvd",
         gps_counts.received, "Errors", gps_counts.receive_errors, "",
         "Resp Read", gps_counts.responses_read);
  printf("%-9s  %5d   %6s  %5d%9s%-9s  %5d\r\n", "Msgs Sent", gps_counts.sent,
         "Errors", gps_counts.send_errors, "", "Cmds Sent",
         gps_counts.commands_sent);
  printf("%-9s  %5d   %6s  %5d\r\n", "Msgs Jam", gps_counts.jammed, "Errors",
         gps_counts.jam_errors);
  console_write(
      "\r\nExecution Status:                        Response Errors:\r\n");
  count_print("Success", gps_counts.success);
  counts_print("Valid Err", gps_counts.validation, "? Resp",
               gps_counts.unknown_response);
  counts_print("Timeout", gps_counts.timeouts, "Frame",
               gps_counts.frame_errors);
  counts_print("Busy", gps_counts.busy, "Cksum", gps_counts.checksum_errors);
  count_print("? Cmd", gps_counts.unknown_command);
  count_print("? Sndr", gps_counts.unknown_sender);
  count_print("No Cmd", gps_counts.no_command);
  count_print("No Qry", gps_counts.no_query);
  console_write("\r\n");
}

/* 0x45e12 */
void gps_counts_clear(void) { memset(&gps_counts, 0, sizeof gps_counts); }

/* A byte as two hexadecimal digits. */
static void hex_add(char* hex, uint8_t byte) {
  char digits[5];
  char* shown = digits;
  sprintf(digits, "%hx", byte);
  if (text_length(digits) < 2) {
    digits[2] = 0;
    digits[1] = digits[0];
    digits[0] = '0';
  } else {
    while (text_length(shown) >= 3 && (*shown == '0' || *shown == 'f')) {
      shown++;
    }
  }
  strcat(hex, shown);
  strcat(hex, " ");
}

/* 0x47044: a message as text, or why not; the text's length. */
int32_t gps_message_to_text(uint8_t* message, uint8_t length, char* text) {
  char header[HEADER_BYTES + 1];
  char hex[HEX_BYTES];
  const uint8_t* end = message + (length - 2);
  if (message[0] == 0) {
    return sprintf(text, "** command not implemented **\n");
  }
  if (end[0] != '\r' || end[1] != '\n') {
    return sprintf(text, "** invalid terminator **\n");
  }
  for (int32_t i = 0; i < HEADER_BYTES; i++) {
    header[i] = message[i];
  }
  header[HEADER_BYTES] = 0;
  hex[0] = 0;
  for (const uint8_t* byte = message + HEADER_BYTES; byte < end; byte++) {
    hex_add(hex, *byte);
  }
  return sprintf(text, "%s %s<cr> <lf>\n", header, hex);
}
