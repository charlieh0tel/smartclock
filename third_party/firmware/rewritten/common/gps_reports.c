/* The functions of gps_reports.c the images share, the same in each
 * (docs/firmware/rewrite.md, "Shared C"); each image's own
 * rewritten/gps_reports.c describes the module and holds the rest.  Written by
 * hand in place of the decompiler's (docs/firmware/rewrite.md,
 * "Hand-written C"); each keeps its generated prototype. */

/* An angle in milliarcseconds as "%c%4d:%02d:%06.3f": its hemisphere,
 * N or S for a latitude, E or W for a longitude, and its degrees,
 * minutes and seconds, each of the first two taken as a byte. */
void format_angle(char* text, int32_t mas, uint8_t latitude) {
  char hemisphere;

  if (mas >= 0) {
    hemisphere = latitude != 0 ? 'N' : 'E';
  } else {
    hemisphere = latitude != 0 ? 'S' : 'W';
    mas = -mas;
  }
  uint8_t degrees = mas / GPS_MAS_PER_DEGREE;

  mas -= degrees * GPS_MAS_PER_DEGREE;
  uint8_t minutes = mas / GPS_MAS_PER_MINUTE;

  mas -= minutes * GPS_MAS_PER_MINUTE;
  sprintf(text, "%c%4d:%02d:%06.3f", hemisphere, degrees, minutes,
          float_to_double(
              float_divide(integer_to_float(mas), GPS_REPORTS_THOUSANDTHS)));
}

/* A time of the week in seconds as "%02d:%02d:%04.1f [%s]", its hours,
 * minutes and seconds and its day's name.  The names are the
 * image's table, indexed unchecked by the day plus one: "---" and "Sun"
 * to "Sat". */
void format_duration(double time, char* text) {
  int64_t division = ldiv(double_to_integer(time), CLOCK_SECONDS_PER_DAY);
  uint8_t day = (uint8_t)libc_quotient(division) + 1;

  division = ldiv(libc_remainder(division), CLOCK_SECONDS_PER_HOUR);
  uint8_t hours = libc_quotient(division);

  division = ldiv(libc_remainder(division), CLOCK_SECONDS_PER_MINUTE);
  uint8_t minutes = libc_quotient(division);
  float seconds = integer_to_float(libc_remainder(division));

  sprintf(text, "%02d:%02d:%04.1f [%s]", hours, minutes,
          float_to_double(seconds), day_names[day]);
}

/* Copies "Enabled" for 1, "Disabled" for 0, else "?". */
void enabled_string(uint8_t enabled, char* text) {
  const char* name;

  switch (enabled) {
    case 0:
      name = "Disabled";
      break;
    case 1:
      name = "Enabled";
      break;
    default:
      name = "?";
      break;
  }
  libc_copy(text, name);
}
