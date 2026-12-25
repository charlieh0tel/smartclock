/* calendar.c's functions that are this image's own: the rest are
 * common/calendar.c's, the same in every image (docs/firmware/rewrite.md,
 * "Shared C").  Written by hand in place of the decompiler's
 * (docs/firmware/rewrite.md, "Hand-written C"); each keeps its generated
 * prototype. */

/* A day count as a date, none before 1901-01-01 (0x10e72).  A leap year's
 * December 31 comes out as the next year's January 0: the year is the
 * count's quarter-days over 1461, which reaches the next year a day
 * early. */
uint32_t days_to_date(uint32_t days) {
  /* The Modified Julian Day of 1900-12-31; days_to_date counts its
   * years from it and makes no date before 1901-01-01. */
  static const uint32_t MJD_1900_12_31 = 15384;
  static const uint16_t YEAR_1901 = 1901;
  static const uint32_t DAYS_PER_4_YEARS = 4 * 365 + 1;
  uint8_t month;
  uint32_t left = days > MJD_1900_12_31 + 1 ? days : MJD_1900_12_31 + 1;
  uint16_t year;
  uint8_t day;

  left -= MJD_1900_12_31;
  year = left * CLOCK_YEARS_PER_LEAP / DAYS_PER_4_YEARS;
  left -= year * CLOCK_DAYS_PER_YEAR + year / CLOCK_YEARS_PER_LEAP;
  year += YEAR_1901;
  month = 1;
  if (is_leap_year(year)) {
    calendar_find_month(days_before_month_leap, &month, left);
    day = left - (uint16_t)days_before_month_leap[month - 1];
  } else {
    calendar_find_month(days_before_month, &month, left);
    day = left - (uint16_t)days_before_month[month - 1];
  }
  return clock_pack(year, month, day);
}

/* Takes the GPS-UTC offset from a GPS date and time.  The image takes it
 * as 0 while get_gps_utc_offset says it is valid, the other way round from
 * utc_to_gps, so that it uses the offset only while not valid (0x11580; the
 * test at 0x115a6). */
void gps_to_utc(uint32_t* date, time_of_day* time) {
  packed_datetime value;
  clock_datetime change;
  int16_t offset;

  value.date = *date;
  value.time = *time;
  change.bits.date = 0;
  if (get_gps_utc_offset(&offset)) {
    offset = 0;
  }
  if (offset > 0) {
    change.bits.time = seconds_to_hms(offset);
    datetime_subtract(&change.fields, &value);
  } else {
    change.bits.time = seconds_to_hms(-offset);
    datetime_add(&change.fields, &value);
  }
  *date = value.date;
  *time = value.time;
}

/* nv_settings.time_zone, hours and minutes, as a change to a date and time,
 * and -1 when it is negative, else 0: div's quotient and remainder of its
 * minutes, each made positive, with either's sign the change's. */
static int8_t clock_time_zone_change(clock_datetime* change) {
  clock_long shift = {.bits = 0};
  const uint64_t split = div(nv_settings.time_zone[0] * CLOCK_MINUTES_PER_HOUR +
                                 nv_settings.time_zone[1],
                             CLOCK_MINUTES_PER_HOUR);
  int8_t sign = 0;

  if (clock_quotient(split) < 0) {
    sign = -1;
    shift.time.hour = -clock_quotient(split);
  } else {
    shift.time.hour = clock_quotient(split);
  }
  if (clock_remainder(split) < 0) {
    sign = -1;
    shift.time.minute = -clock_remainder(split);
  } else {
    shift.time.minute = clock_remainder(split);
  }
  change->bits.time = shift.bits;
  return sign;
}

/* Applies nv_settings.time_zone to a UTC date and time (0x11700). */
void utc_to_local(uint32_t* date, time_of_day* time) {
  packed_datetime value;
  clock_datetime change;

  value.date = *date;
  value.time = *time;
  change.bits.date = 0;
  if (clock_time_zone_change(&change) == 0) {
    datetime_add(&change.fields, &value);
  } else {
    datetime_subtract(&change.fields, &value);
  }
  *date = value.date;
  *time = value.time;
}

/* Takes nv_settings.time_zone off a local date and time; nothing calls it
 * (0x117b6). */
void local_to_utc(uint32_t* date, time_of_day* time) {
  packed_datetime value;
  clock_datetime change;

  value.date = *date;
  value.time = *time;
  change.bits.date = 0;
  if (clock_time_zone_change(&change) == 0) {
    datetime_subtract(&change.fields, &value);
  } else {
    datetime_add(&change.fields, &value);
  }
  *date = value.date;
  *time = value.time;
}
