/* What the calendar, the clock record, the klok task, the leap second,
 * the time code and the status screen share (calendar.c, clock.c,
 * klok.c, leap.c, timecode.c, screen.c): a time's and a date's fields,
 * their packing and the units between them, the months, the calendar's
 * days before a month and the GPS-UTC offset as a change, and the klok
 * task's message size. The exported C
 * includes the hand-written headers after its own declarations and
 * before the hand-written .c files, so every one of them can use it.
 *
 * A time is a long, hour << 16 | minute << 8 | second, or a time_of_day
 * where the code works on it byte by byte; a date year << 16 | month <<
 * 8 | day, or a calendar_date (docs/firmware/structures.md, "A date and
 * time").  A day count is a Modified Julian Day: date_to_days of
 * 1901-01-01 is 15385. */

#include <stddef.h>

/* A const object is not a constant expression in C17, so the derived
 * constants spell out their values. */
static const uint8_t CLOCK_SECONDS_PER_MINUTE = 60;

static const uint8_t CLOCK_MINUTES_PER_HOUR = 60;

static const int32_t CLOCK_SECONDS_PER_HOUR = 60 * 60;

static const uint8_t CLOCK_HOURS_PER_DAY = 24;

static const int32_t CLOCK_SECONDS_PER_DAY = 60 * 60 * 24;

static const uint8_t CLOCK_LAST_HOUR = 24 - 1;

static const uint8_t CLOCK_LAST_MINUTE = 60 - 1;

static const uint8_t CLOCK_FIELD_BITS = 8;

static const uint8_t CLOCK_FIELD_MASK = 0xff;

static const uint8_t CLOCK_HIGH_SHIFT = 2 * 8;

/* A minute 59 or 61 seconds long, nv_settings.leap_minute_length. */
static const uint8_t CLOCK_LEAP_MINUTE_SHORT = 60 - 1;

static const uint8_t CLOCK_LEAP_MINUTE_LONG = 60 + 1;

static uint32_t clock_pack(uint16_t high, uint8_t middle, uint8_t low) {
  return (uint32_t)high << CLOCK_HIGH_SHIFT |
         (uint32_t)middle << CLOCK_FIELD_BITS | low;
}

static uint16_t clock_year(uint32_t date) { return date >> CLOCK_HIGH_SHIFT; }

static uint8_t clock_middle(uint32_t packed) {
  return packed >> CLOCK_FIELD_BITS & CLOCK_FIELD_MASK;
}

static uint8_t clock_low(uint32_t packed) { return packed; }

/* A time or a date as the long that holds it, and by its fields. */
typedef union clock_long {
  uint32_t bits;
  time_of_day time;
  calendar_date date;
} clock_long;

/* A time_of_day as the long its bytes make, and back. */
static uint32_t clock_time_bits(time_of_day time) {
  return (uint32_t)time.reserved << (3 * CLOCK_FIELD_BITS) |
         clock_pack(time.hour, time.minute, time.second);
}

/* A long as the calendar_date it holds, year << 16 | month << 8 | day. */
static calendar_date clock_date_of(uint32_t packed) {
  clock_long value = {.bits = packed};

  return value.date;
}

static time_of_day clock_time_of(uint32_t bits) {
  clock_long value = {.bits = bits};

  return value.time;
}

/* A time of day's seconds since midnight. */
static int32_t clock_time_seconds(time_of_day time) {
  return time.hour * CLOCK_SECONDS_PER_HOUR +
         time.minute * CLOCK_SECONDS_PER_MINUTE + time.second;
}

/* The months, 1 to 12, as a date holds them. */
enum {
  CLOCK_JANUARY = 1,
  CLOCK_FEBRUARY,
  CLOCK_MARCH,
  CLOCK_APRIL,
  CLOCK_MAY,
  CLOCK_JUNE,
  CLOCK_JULY,
  CLOCK_AUGUST,
  CLOCK_SEPTEMBER,
  CLOCK_OCTOBER,
  CLOCK_NOVEMBER,
  CLOCK_DECEMBER,
};

static const uint8_t CLOCK_MONTHS_PER_YEAR = 12;

static const uint16_t CLOCK_DAYS_PER_YEAR = 365;

static const uint8_t CLOCK_YEARS_PER_LEAP = 4;

static const uint16_t CLOCK_YEAR_1900 = 1900;

/* Moves a month on from January to the one that holds a day of the year, by
 * a table of the days before each (days_to_date). */
static void calendar_find_month(const int16_t* before, uint8_t* month,
                                uint32_t day) {
  while (*month <= CLOCK_NOVEMBER && (uint16_t)before[*month] < day) {
    (*month)++;
  }
}

/* A date and time by its fields and as its two longs. */
typedef union clock_datetime {
  packed_datetime fields;
  struct {
    uint32_t time;
    uint32_t date;
  } bits;
} clock_datetime;

/* div's result: the quotient its high long, the remainder its low. */
static int32_t clock_quotient(uint64_t divided) {
  return divided >> (4 * CLOCK_FIELD_BITS);
}

static int32_t clock_remainder(uint64_t divided) { return divided; }

/* The klok task's error messages' text, which klok_task_create and
 * clk_do format: an array size, so #define. */
#define KLOK_MESSAGE_SIZE 80
