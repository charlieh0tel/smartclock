/* From the 58503A 3704's rewritten/calendar.c and the Z3815A 4010's
 * rewritten/calendar.c, the Z3817A 3752's own beside common/'s: of its
 * functions, those the Z3817A's code carries identical or relocated
 * (docs/records/firmware-z3817a-3752-waves.md, "The function check").  Its
 * comments' addresses are the Z3817A's, but where they name another image. Each
 * keeps its generated prototype. */

/* The quarters' first and last days, a date's month and day, its low word,
 * month << 8 | day. */
enum {
  CALENDAR_JANUARY_1 = 1 << 8 | 1,
  CALENDAR_MARCH_31 = 3 << 8 | 31,
  CALENDAR_APRIL_1 = 4 << 8 | 1,
  CALENDAR_JUNE_30 = 6 << 8 | 30,
  CALENDAR_JULY_1 = 7 << 8 | 1,
  CALENDAR_SEPTEMBER_30 = 9 << 8 | 30,
  CALENDAR_OCTOBER_1 = 10 << 8 | 1,
  CALENDAR_DECEMBER_31 = 12 << 8 | 31,
};

/* A day count as a date, none before 1901-01-01 (0x20e98).  The year is
 * the count's quarter-days over 1461, which reaches the next year a day
 * early on a leap year's December 31; the 58503A takes that day's 0 as
 * the year before's December 31 (0x20ee2), where the Z3805A's makes it
 * January 0. */
uint32_t days_to_date(uint32_t days) {
  /* The Modified Julian Day of 1900-12-31; days_to_date counts its
   * years from it and makes no date before 1901-01-01. */
  static const uint32_t MJD_1900_12_31 = 15384;
  static const uint16_t YEAR_1901 = 1901;
  static const uint32_t DAYS_PER_4_YEARS = 4 * 365 + 1;
  static const uint8_t LAST_DAY_OF_DECEMBER = 31;
  uint8_t month;
  uint32_t left = days > MJD_1900_12_31 + 1 ? days : MJD_1900_12_31 + 1;
  uint16_t year;
  uint8_t day;

  left -= MJD_1900_12_31;
  year = left * CLOCK_YEARS_PER_LEAP / DAYS_PER_4_YEARS;
  left -= year * CLOCK_DAYS_PER_YEAR + year / CLOCK_YEARS_PER_LEAP;
  year += YEAR_1901;
  if (left == 0) {
    year--;
    month = CLOCK_DECEMBER;
    day = LAST_DAY_OF_DECEMBER;
  } else {
    month = 1;
    if (is_leap_year(year)) {
      calendar_find_month(days_before_month_leap, &month, left);
      day = left - (uint16_t)days_before_month_leap[month - 1];
    } else {
      calendar_find_month(days_before_month, &month, left);
      day = left - (uint16_t)days_before_month[month - 1];
    }
  }
  return clock_pack(year, month, day);
}

/* Takes the GPS-UTC offset from a GPS date and time, as 0 while
 * get_gps_utc_offset says it is not valid (0x2160a).  The 58503A tests
 * the offset's validity the right way round (0x21630), where the
 * Z3805A's uses it only while not valid. */
void gps_to_utc(uint32_t* date, time_of_day* time) {
  packed_datetime value;
  clock_datetime change;
  int16_t offset;

  value.date = *date;
  value.time = *time;
  change.bits.date = 0;
  if (!get_gps_utc_offset(&offset)) {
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

/* The date and time of a count of seconds from the GPS epoch, 1980-01-06
 * (0x212b6). */
void gps_seconds_to_date_time(uint32_t seconds, uint32_t* date,
                              uint32_t* time) {
  /* The Modified Julian Day of the GPS epoch, 1980-01-06. */
  static const uint32_t MJD_GPS_EPOCH = 44244;

  *time = seconds % CLOCK_SECONDS_PER_MINUTE;
  seconds /= CLOCK_SECONDS_PER_MINUTE;
  *time += seconds % CLOCK_MINUTES_PER_HOUR << CLOCK_FIELD_BITS;
  seconds /= CLOCK_MINUTES_PER_HOUR;
  *time += seconds % CLOCK_HOURS_PER_DAY << CLOCK_HIGH_SHIFT;
  seconds /= CLOCK_HOURS_PER_DAY;
  *date = days_to_date(seconds + MJD_GPS_EPOCH);
}

/* Whether a date is the first or the last day of a quarter: a leap
 * second's day or the day after it (0x21690). */
uint8_t date_at_quarter_edge(uint32_t date) {
  const uint32_t month_day = (uint16_t)date;
  uint8_t at_edge;

  switch (month_day) {
    case CALENDAR_JANUARY_1:
    case CALENDAR_MARCH_31:
    case CALENDAR_APRIL_1:
    case CALENDAR_JUNE_30:
    case CALENDAR_JULY_1:
    case CALENDAR_SEPTEMBER_30:
    case CALENDAR_OCTOBER_1:
    case CALENDAR_DECEMBER_31:
      at_edge = 1;
      break;
    default:
      at_edge = 0;
      break;
  }
  return at_edge;
}

/* Whether a date is the first day of a quarter (0x2170a). */
uint8_t date_starts_quarter(uint32_t date) {
  const uint32_t month_day = (uint16_t)date;
  uint8_t starts;

  switch (month_day) {
    case CALENDAR_JANUARY_1:
    case CALENDAR_APRIL_1:
    case CALENDAR_JULY_1:
    case CALENDAR_OCTOBER_1:
      starts = 1;
      break;
    default:
      starts = 0;
      break;
  }
  return starts;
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

/* Applies nv_settings.time_zone to a UTC date and time (0x21846). */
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
 * (0x218fc). */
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
