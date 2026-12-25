/* Date and time arithmetic: packed dates and times, day counts and the
 * Modified Julian Day, local and GPS time, written by hand in place of
 * the decompiler's (docs/firmware/rewrite.md, "Hand-written C";
 * docs/firmware/modules.md, `services/calendar`).  The exported C
 * includes this file after its own, so the types and prototypes it
 * declares are in scope; each function here keeps its generated
 * prototype. */

/* The Modified Julian Day of 1899-12-31. */
static const uint16_t CLOCK_MJD_1899_12_31 = 15019;

static const uint16_t CLOCK_YEAR_1904 = 1904;

/* A time of day as seconds since midnight. */
int32_t hms_to_seconds(uint32_t time) {
  clock_long value = {.bits = time};

  return clock_time_seconds(value.time);
}

/* The same, a second copy in the image. */
int32_t time_to_seconds(uint32_t time) {
  clock_long value = {.bits = time};

  return clock_time_seconds(value.time);
}

/* The same, a third copy, which nothing calls. */
int32_t time_packed_to_seconds(uint32_t time) {
  uint32_t seconds = (uint8_t)time;
  uint32_t minute = (uint8_t)(time >> CLOCK_FIELD_BITS);
  uint32_t hour = (uint8_t)(time >> CLOCK_HIGH_SHIFT);

  seconds += minute * CLOCK_SECONDS_PER_MINUTE;
  seconds += hour * CLOCK_SECONDS_PER_HOUR;
  return seconds;
}

/* The days from an epoch's year's start to a date, the date's own day
 * counted: the date_to_days arithmetic, its epoch year and first leap year
 * the caller's.  The leap years before the date's are counted as C divides,
 * toward zero, and kept to a word, as the image keeps them.  The month is
 * unchecked, as in the image, whose table this reads: 0 reads the word before
 * days_before_month, past 12 those after it.  An offset is added to the
 * day. */
static uint32_t clock_days_since(uint16_t year, uint8_t month, uint8_t day,
                                 uint16_t epoch_year, uint16_t first_leap_year,
                                 int32_t offset) {
  uint16_t leap_years = (year - first_leap_year + CLOCK_YEARS_PER_LEAP - 1) /
                        CLOCK_YEARS_PER_LEAP;
  uint32_t days = (uint32_t)year * CLOCK_DAYS_PER_YEAR + leap_years -
                  (uint32_t)epoch_year * CLOCK_DAYS_PER_YEAR;

  days += (uint16_t)days_before_month[month - 1] + day + offset;
  if (is_leap_year(year) && month > CLOCK_FEBRUARY) {
    days++;
  }
  return days;
}

/* 1 for a leap year, by the Gregorian rule. */
uint32_t is_leap_year(uint16_t year) {
  return year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
}

/* A date's day of the year, the es message's %03d. */
int16_t day_of_year(uint32_t date) {
  uint16_t year = clock_year(date);
  uint16_t month = (uint8_t)(date >> CLOCK_FIELD_BITS);
  uint16_t day = clock_low(date);

  if (is_leap_year(year)) {
    day += days_before_month_leap[month - 1];
  } else {
    day += days_before_month[month - 1];
  }
  return day;
}

/* A date as a day count, for datetime_add. */
int32_t date_to_days(uint32_t date) {
  const uint32_t days =
      clock_days_since(clock_year(date), clock_middle(date), clock_low(date),
                       CLOCK_YEAR_1900, CLOCK_YEAR_1904, CLOCK_MJD_1899_12_31);

  return days;
}

/* The same of an Oncore date, month << 24 | day << 16 | year
 * (oncore_date_fields), which nothing calls. */
int32_t date_to_mjd(uint32_t date) {
  uint16_t year = date;
  uint8_t month = date >> (3 * CLOCK_FIELD_BITS) & CLOCK_FIELD_MASK;
  uint8_t day = date >> CLOCK_HIGH_SHIFT;

  return clock_days_since(year, month, day, CLOCK_YEAR_1900, CLOCK_YEAR_1904,
                          CLOCK_MJD_1899_12_31);
}

/* The days in a month, 28 or 29 for February; January's for a month not 1
 * to 12. */
uint8_t days_in_month(uint16_t year, uint8_t month) {
  static const uint8_t FEBRUARY_DAYS = 28;
  /* The image's table at month_lengths, month_lengths. */
  static const uint8_t MONTH_LENGTHS[] = {31, 28, 31, 30, 31, 30,
                                          31, 31, 30, 31, 30, 31};

  if (month == CLOCK_FEBRUARY) {
    return is_leap_year(year) ? FEBRUARY_DAYS + 1 : FEBRUARY_DAYS;
  }
  uint8_t index;

  if (month == 0 || month > CLOCK_MONTHS_PER_YEAR) {
    index = 0;
  } else {
    index = month - 1;
  }
  return MONTH_LENGTHS[index];
}

/* A date with its overflowing months and days carried into the next. */
uint32_t date_normalize(uint32_t date) {
  uint16_t year = clock_year(date);
  uint8_t month = clock_middle(date);
  uint8_t day = clock_low(date);
  uint8_t length;

  while (month > CLOCK_MONTHS_PER_YEAR) {
    month -= CLOCK_MONTHS_PER_YEAR;
    year++;
  }
  while (day > (length = days_in_month(year, month))) {
    day -= length;
    month++;
    if (month > CLOCK_MONTHS_PER_YEAR) {
      month -= CLOCK_MONTHS_PER_YEAR;
      year++;
    }
  }
  return clock_pack(year, month, day);
}

/* A date as an Oncore date, month << 24 | day << 16 | year, the inverse of
 * oncore_date_pack; nothing calls it. */
uint32_t oncore_date_unpack(uint32_t date) {
  clock_long from = {.bits = date};
  union {
    uint32_t bits;
    oncore_date_fields fields;
  } oncore;

  oncore.fields.year = from.date.year;
  oncore.fields.month = from.date.month;
  oncore.fields.day = from.date.day;
  return oncore.bits;
}

/* @@Ba's month, day and year as a date. */
uint32_t oncore_date_pack(oncore_date_fields fields) {
  return clock_pack(fields.year, fields.month, fields.day);
}

/* Seconds as a time of day, the hours not wrapped past 24 but kept to a
 * byte. */
uint32_t seconds_to_hms(uint32_t seconds) {
  clock_long value;

  value.time.reserved = 0;
  value.time.hour = seconds / CLOCK_SECONDS_PER_HOUR;
  seconds %= CLOCK_SECONDS_PER_HOUR;
  value.time.minute = seconds / CLOCK_SECONDS_PER_MINUTE;
  seconds %= CLOCK_SECONDS_PER_MINUTE;
  value.time.second = seconds;
  return value.bits;
}

/* The seconds from the GPS epoch, 1980-01-06, to a date and time, 0 before
 * 1980; the T1 time code's #H%08X. */
int32_t gps_seconds(uint32_t date, uint32_t time) {
  /* The GPS epoch, 1980-01-06, and the first year whose seconds
   * gps_seconds counts. */
  static const uint16_t GPS_EPOCH_YEAR = 1980;
  static const int32_t GPS_EPOCH_DAY = 6;
  clock_long from = {.bits = date};
  clock_long at;
  int32_t days;

  if (from.date.year < GPS_EPOCH_YEAR) {
    return 0;
  }
  days = clock_days_since(from.date.year, from.date.month, from.date.day,
                          GPS_EPOCH_YEAR, GPS_EPOCH_YEAR, -GPS_EPOCH_DAY);
  at.bits = time;
  return days * CLOCK_SECONDS_PER_DAY +
         (at.time.hour * CLOCK_MINUTES_PER_HOUR + at.time.minute) *
             CLOCK_SECONDS_PER_MINUTE +
         at.time.second;
}

/* Adds the first date and time to the second, the first's date a count of
 * days, carrying seconds into minutes, hours and days. */
void datetime_add(packed_datetime* change, packed_datetime* value) {
  time_of_day by = change->time;
  time_of_day time = value->time;
  uint32_t days = date_to_days(value->date) + change->date;

  for (time.second += by.second; time.second > CLOCK_SECONDS_PER_MINUTE - 1;) {
    time.second -= CLOCK_SECONDS_PER_MINUTE;
    time.minute++;
  }
  for (time.minute += by.minute; time.minute > CLOCK_LAST_MINUTE;) {
    time.minute -= CLOCK_MINUTES_PER_HOUR;
    time.hour++;
  }
  for (time.hour += by.hour; time.hour > CLOCK_LAST_HOUR;) {
    time.hour -= CLOCK_HOURS_PER_DAY;
    days++;
  }
  value->date = days_to_date(days);
  value->time = time;
}

/* Takes the first date and time from the second, borrowing through the
 * date; each field's borrow is taken while it is negative as a signed
 * byte. */
void datetime_subtract(packed_datetime* change, packed_datetime* value) {
  time_of_day by = change->time;
  time_of_day time = value->time;
  uint32_t days = date_to_days(value->date) - change->date;

  for (time.second -= by.second; (int8_t)time.second < 0;) {
    time.second += CLOCK_SECONDS_PER_MINUTE;
    time.minute--;
  }
  for (time.minute -= by.minute; (int8_t)time.minute < 0;) {
    time.minute += CLOCK_MINUTES_PER_HOUR;
    time.hour--;
  }
  for (time.hour -= by.hour; (int8_t)time.hour < 0;) {
    time.hour += CLOCK_HOURS_PER_DAY;
    days--;
  }
  value->date = days_to_date(days);
  value->time = time;
}

/* Compares two times and dates, each a time then its date: by days, then
 * by seconds. */
int32_t datetime_compare(uint32_t* first, uint32_t* second) {
  int32_t difference = date_to_days(first[1]) - date_to_days(second[1]);

  if (difference == 0) {
    difference = time_to_seconds(first[0]) - time_to_seconds(second[0]);
  }
  return difference;
}

/* Adds the GPS-UTC offset to a UTC date and time; nothing calls it. */
void utc_to_gps(uint32_t* date, time_of_day* time) {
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
    datetime_add(&change.fields, &value);
  } else {
    change.bits.time = seconds_to_hms(-offset);
    datetime_subtract(&change.fields, &value);
  }
  *date = value.date;
  *time = value.time;
}

/* A time zone's hours and minutes as a magnitude and a sign, for
 * :PTIMe:TZONe?: div's quotient and remainder of its minutes, each made
 * positive; -1 if either was negative, else 1. */
int8_t time_zone_split(int8_t hours, int8_t minutes, int8_t* hours_out,
                       int8_t* minutes_out) {
  const uint64_t split =
      div(hours * CLOCK_MINUTES_PER_HOUR + minutes, CLOCK_MINUTES_PER_HOUR);
  int8_t sign = 1;

  *hours_out = clock_quotient(split);
  *minutes_out = clock_remainder(split);
  if (clock_quotient(split) < 0) {
    sign = -1;
    *hours_out = -clock_quotient(split);
  }
  if (clock_remainder(split) < 0) {
    sign = -1;
    *minutes_out = -clock_remainder(split);
  }
  return sign;
}
