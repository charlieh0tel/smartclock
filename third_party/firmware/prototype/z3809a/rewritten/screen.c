/* The Z3809A prototype's receiver status screen where it differs from the
 * Z3801A 3543's: the snapshot it prints, the synchronization line, the
 * reference outputs' column and the screen itself, written by hand from the
 * image (docs/firmware/z3809a.md, "The status screen").  Each is checked
 * against the image's by check_modules.py.  Addresses are the Z3809A's. */

#include "firmware.h"

enum { CPU_INTERRUPT_LEVEL_1 = 0x100 };

/* The engine's tracking channels' rows, and the visible satellites' two
 * columns of as many. */
enum { SATELLITE_ROWS = 6, NOT_TRACKED_ENTRIES = 2 * SATELLITE_ROWS };

/* status_satellite_list's lists. */
enum { LIST_NOT_TRACKED = 0, LIST_TRACKED = 1 };

static void copy(char* text, const char* from) {
  while ((*text++ = *from++) != 0) {
  }
}

static uint8_t length(const char* text) {
  uint8_t count = 0;

  while (text[count] != 0) {
    count++;
  }
  return count;
}

/* Takes what the screen prints, the loop's and the clock's state together
 * under an interrupt mask (0x49f28), the receiver's status updated first. */
void status_snapshot(status_snapshot_record* snapshot) {
  uint32_t date;
  time_of_day time;
  uint8_t holding;
  uint16_t mask = set_interrupt_mask(CPU_INTERRUPT_LEVEL_1);

  snapshot->stage = pll.stage;
  snapshot->mode = pll_mode();
  snapshot->powerup_suffix = pll_powerup_suffix_index();
  snapshot->recovery_suffix = recovery_suffix_index();
  snapshot->interval = interval_reading.value;
  snapshot->interval_valid = interval_reading.valid;
  snapshot->interval_errors = interval_reading.errors;
  snapshot->interval_tag = interval_reading.tag;
  snapshot->interval_mean = interval_mean;
  snapshot->interval_mean_flag = *(const uint16_t*)&interval_mean_flag;
  snapshot->tfom = pll.tfom;
  snapshot->ffom_valid = get_ffom(&snapshot->ffom);
  snapshot->kenneth_present_valid = kenneth_present_get(
      &snapshot->kenneth_present, &snapshot->kenneth_present_resolution);
  snapshot->kenneth_predicted_valid =
      kenneth_predicted_get(&snapshot->kenneth_predicted,
                            &snapshot->kenneth_predicted_resolution, &holding);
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
  snapshot->external_reference = 0;
  gps_receiver_status_update(gps_status_alternate(), GPS_RECEIVER_ALTERNATE);
  snapshot->douglas_duration_infinite = nv_settings.douglas_duration_infinite;
  snapshot->hardware_condition = status_hardware_condition();
  set_interrupt_mask(mask);

  snapshot->fix_mode = gps.fix_mode;
  snapshot->reference_valid = gps.reference_qualified;
  snapshot->status_code = gps.status_code;
  snapshot->pps_dead = gps.pps_dead;
  snapshot->leap_second_pending = gps.leap_second_pending;
  snapshot->receiver_status = gps.status.receiver_status;
  snapshot->utc_time = gps.utc_time;
  snapshot->pps_cable_delay = gps.pps_cable_delay;
  snapshot->mask_angle = gps.mask_angle;
  snapshot->position_hold = gps.position_hold;
  snapshot->average_count = gps.average_count;
  snapshot->douglas_duration = nv_settings.douglas_duration;
  satellite_sets_build(gps.status.channels, &snapshot->satellites);
  satellite_status_list(LIST_NOT_TRACKED, NOT_TRACKED_ENTRIES,
                        &snapshot->satellites, gps.status.channels,
                        &gps.visibility_received, snapshot->not_tracked,
                        &snapshot->not_tracked_count);
  satellite_status_list(LIST_TRACKED, SATELLITE_ROWS, &snapshot->satellites,
                        gps.status.channels, &gps.visibility_received,
                        snapshot->tracked, &snapshot->tracked_count);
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
    snapshot->position[0] = (int32_t)gps.average_latitude;
    snapshot->position[1] = (int32_t)gps.average_longitude;
    snapshot->position[2] = (int32_t)gps.average_height_msl;
  }
}

/* The synchronization line's words for the receiver's status (0x496bc).
 * The status is not changed by a dead 1PPS: a valid one then prints as an
 * absent one does, and one being assessed goes on. */
void status_screen_sync(const status_snapshot_record* snapshot, char* line) {
  const char* words;

  switch (snapshot->status_code) {
    case GPS_SYNC_NOT_TRACKING:
      words = snapshot->status_received == GPS_STATUS_ABSENT
                  ? "Invalid: no track data"
                  : "Invalid: not tracking";
      break;
    case GPS_SYNC_INACCURATE_POSITION:
      words = "Invalid: inacc position";
      break;
    case GPS_SYNC_ABSENT:
      words = "Absent or freq error";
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
      if (snapshot->pps_dead != 0) {
        words = "Absent or freq error";
      } else if (snapshot->utc_time == ONCORE_TIME_UTC) {
        words = "Synchronized to UTC";
      } else {
        words = "Synchronized to GPS Time";
      }
      break;
    default:
      words = "";
      break;
  }
  copy(line, words);
}

/* The reference outputs' column, a line for each mode's: the TFOM and FFOM,
 * the 1PPS's TI, the hold threshold and the uncertainty's heading
 * (0x49ba4).  The 3543's has a third, shorter name for a long TI. */
void status_screen_tfom(uint8_t row, const status_snapshot_record* snapshot,
                        char* line) {
  enum { ROW_TFOM = 1, ROW_INTERVAL, ROW_THRESHOLD, ROW_UNCERTAINTY };
  enum { INTERVAL_RESOLUTION = -10, THRESHOLD_RESOLUTION = -9 };
  /* The longest TI that leaves room for the long name. */
  enum { ROOMY = 10 };
  char text[34];

  switch (row) {
    case ROW_TFOM:
      if (snapshot->ffom_valid == 0) {
        copy(text, "--");
      } else {
        sprintf(text, "%d", snapshot->ffom);
      }
      sprintf(line, "TFOM     %d%13sFFOM    %2s", tfom_code(snapshot->tfom), "",
              text);
      break;
    case ROW_INTERVAL:
      if (snapshot->interval_mean_flag >> 8 == 0) {
        copy(text, " --");
      } else {
        format_si((double)snapshot->interval_mean, INTERVAL_RESOLUTION, 0, "s ",
                  text);
        strcat(text, length(text) <= ROOMY ? "relative to GPS" : "rel to GPS");
      }
      sprintf(line, "1PPS TI %s", text);
      break;
    case ROW_THRESHOLD:
      if (snapshot->holdover_limit_state == HOLDOVER_LIMIT_OFF) {
        copy(text, " Off");
      } else {
        format_si((double)snapshot->holdover_limit_threshold,
                  THRESHOLD_RESOLUTION, 0, "s", text);
      }
      sprintf(line, "HOLD THR %s", text + 1);
      break;
    case ROW_UNCERTAINTY:
      copy(line, "Holdover Uncertainty ____________");
      break;
    default:
      break;
  }
}

/* The mode line the snapshot's mode marks. */
static status_screen_line mode_line_of(uint8_t mode) {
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

/* Why holdover goes on, by holdover_waiting_reason's hold cause. */
static const char* holdover_suffix(const status_snapshot_record* snapshot) {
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

/* The marked mode line's suffix, in text if it is made there. */
static const char* mode_suffix(status_screen_line line, bool locked,
                               const status_snapshot_record* snapshot,
                               char* text) {
  switch (line) {
    case STATUS_SCREEN_LINE_LOCKED:
      return locked ? ": frequency is stable" : ": stabilizing frequency";
    case STATUS_SCREEN_LINE_HOLDOVER:
      return holdover_suffix(snapshot);
    case STATUS_SCREEN_LINE_RECOVERY:
    case STATUS_SCREEN_LINE_POWERUP:
      status_screen_mode_suffix(line, snapshot, text);
      return text;
    default:
      return "";
  }
}

/* A part of the health line: its name, its test of the hardware condition,
 * that test's bit, and the space before the next. */
typedef struct health_part {
  const char* name;
  uint8_t (*test)(int16_t value, int16_t bit);
  int16_t bit;
  const char* suffix;
} health_part;

static const health_part HEALTH_PARTS[] = {
    {"Self Test", bit_is_set, 0, " | "}, {"Int Pwr", bits_1_to_3_any, 1, "  "},
    {"Oven Pwr", bits_4_5_any, 4, "  "}, {"OCXO", bit_is_set, 12, "  "},
    {"EFC", bits_6_7_any, 6, "  "},      {"GPS Rcv", bits_8_9_any, 9, ""},
};

/* Prints the screen, clearing the terminal first if asked, a text at a time
 * through write and print (0x4a1be).  Against the 3543's: the locked line
 * names GPS alone and says when the frequency is stable, the 1PPS has one
 * name, and the health line has the mark the 3543's gives a receiver
 * without Time RAIM. */
void status_screen(const status_snapshot_record* snapshot, bool clear,
                   write_text* write, print_text* print) {
  static const struct {
    status_screen_line line;
    const char* text;
  } MODE_LINES[] = {
      {STATUS_SCREEN_LINE_LOCKED, "Locked to GPS"},
      {STATUS_SCREEN_LINE_RECOVERY, "Recovery"},
      {STATUS_SCREEN_LINE_HOLDOVER, "Holdover"},
      {STATUS_SCREEN_LINE_POWERUP, "Power-up"},
  };
  enum { ESCAPE = 0x1b, UNCERTAINTY_DIGITS = 4 };
  const char* words;
  bool locked = false;
  char line[80];
  char text[40];

  if (clear) {
    print("%c%c%c%c%c%c%c", ESCAPE, '[', '2', 'J', ESCAPE, '[', 'H');
  }
  write(
      "------------------------------- Receiver Status "
      "-------------------------------\r\n");
  write(" \r\n");
  write("SYNCHRONIZATION ............................");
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
  status_screen_line current = mode_line_of(snapshot->mode);

  for (uint8_t row = 0; row < sizeof MODE_LINES / sizeof MODE_LINES[0]; row++) {
    bool marked = current == MODE_LINES[row].line;
    const char* suffix =
        marked ? mode_suffix(current, locked, snapshot, text) : "";

    copy(line, marked ? ">> " : "   ");
    strcat(line, MODE_LINES[row].text);
    strcat(line, suffix);
    print("%-46.46s", line);
    status_screen_tfom(row + 1, snapshot, line);
    print("%s\r\n", line);
  }

  if (snapshot->kenneth_predicted_valid == 0) {
    copy(text, " --");
  } else {
    format_si((double)snapshot->kenneth_predicted,
              snapshot->kenneth_predicted_resolution, UNCERTAINTY_DIGITS, "s",
              text);
    strcat(text, "/initial 24 hrs");
  }
  print("%43s   Predict  %s\r\n", "", text + 1);
  if (current == STATUS_SCREEN_LINE_HOLDOVER ||
      current == STATUS_SCREEN_LINE_RECOVERY) {
    copy(line, "Holdover Duration:");
    format_duration_short(snapshot->holdover_duration, text);
    strcat(line, text);
  } else {
    copy(line, " ");
  }
  if (snapshot->kenneth_present_valid == 0) {
    words = "";
    copy(text, " ");
  } else {
    words = "Present";
    format_si((double)snapshot->kenneth_present,
              snapshot->kenneth_present_resolution, UNCERTAINTY_DIGITS, "s",
              text);
  }
  print("%43s   %s  %s\r\n", line, words, text + 1);

  write("ACQUISITION ..........................................");
  print("%s\r\n", snapshot->reference_valid != 0 && snapshot->pps_dead == 0
                      ? ".. [ GPS 1PPS CLK Valid ]"
                      : " [ GPS 1PPS CLK Invalid ]");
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
  print("%-16.16s   %-11.11s  %-11.11s%3s",
        snapshot->tracked_count == 0 ? "" : "PRN  El  Az   SS",
        snapshot->not_tracked_count == 0 ? "" : "PRN  El  Az",
        snapshot->not_tracked_count <= SATELLITE_ROWS ? "" : "PRN  El  Az", "");
  status_screen_sync(snapshot, text);
  print("1PPS CLK %s\r\n", text);

  bool attempting = false;

  for (uint8_t row = 0; row < SATELLITE_ROWS; row++) {
    const satellite_list_entry* tracked = &snapshot->tracked[row];
    const satellite_list_entry* first = &snapshot->not_tracked[row];
    const satellite_list_entry* second = first + SATELLITE_ROWS;
    char tracked_number[5];
    char tracked_level[4];
    char tracked_cell[7];
    char first_number[5];
    char first_cell[7];
    char second_number[5];
    char second_cell[8];

    format_satellite_number(tracked->satellite, tracked_number);
    format_level(tracked->level, tracked_level);
    format_satellite_cell(tracked->cell, tracked_cell);
    format_satellite_number(first->satellite, first_number);
    attempting |= mark_flag(first->attempting, first_number);
    format_satellite_cell(first->cell, first_cell);
    format_satellite_number(second->satellite, second_number);
    attempting |= mark_flag(second->attempting, second_number);
    format_satellite_cell(second->cell, second_cell);
    status_screen_position(row + 1, snapshot, line);
    print("%3.3s  %6.6s  %3.3s   %3.3s  %6.6s  %3.3s  %6.6s%3s%s\r\n",
          tracked_number, tracked_cell, tracked_level, first_number, first_cell,
          second_number, second_cell, "", line);
  }
  print("ELEV MASK %2d deg%3s%-25.25s%2s", snapshot->mask_angle, "",
        attempting ? "*attempting to track" : "", "");
  status_screen_height(snapshot, line);
  print("%s\r\n", line);

  bool failed = false;

  line[0] = 0;
  for (uint8_t part = 0; part < sizeof HEALTH_PARTS / sizeof HEALTH_PARTS[0];
       part++) {
    const health_part* health = &HEALTH_PARTS[part];
    bool bad = health->test(snapshot->hardware_condition, health->bit) != 0;

    failed |= bad;
    sprintf(text, "%s: %-3s%s", health->name, bad ? "Err" : "OK",
            health->suffix);
    strcat(line, text);
  }
  write(
      "HEALTH MONITOR ......................................................");
  print("%s\r\n", failed ? " [ ERROR ]" : "... [ OK ]");
  print("%s", line);
}
