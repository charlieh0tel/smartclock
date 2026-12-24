/* The 58501A prototype's routines for GPS time, UTC and leap seconds,
 * 0x5f0 to 0x656 and 0xfca to 0x1100.  Only leap_opportunity_date is
 * called. */
#include "firmware.h"

enum { MARCH = 3, JUNE = 6, SEPTEMBER = 9, DECEMBER = 12 };
enum { LEAP_SHORT = 59, LEAP_LONG = 61 };
enum { EVENT_LEAP = 1, LEAP_EVENT_TIME = 23 << 16 | 59 << 8 | 57 };

extern klok_entry* clk_do(klok_entry* entry);
extern void clock_leap_insert(void), clock_leap_delete(void);
extern uint32_t seconds_to_hms(int32_t seconds);
extern void datetime_add(packed_datetime* change, packed_datetime* value);
extern void datetime_subtract(packed_datetime* change, packed_datetime* value);

/* 0x5f0: would make the last minute of a date 59 or 61 seconds long, the
 * date and the length those of nv_settings' leap second; called by
 * nothing. */
klok_entry* leap_event_schedule_gps(uint32_t date, int32_t last_second) {
  klok_entry event = {.time = LEAP_EVENT_TIME, .event_class = EVENT_LEAP};
  event.date = date;
  if (last_second == LEAP_SHORT) {
    event.function = (spoo_function*)clock_leap_delete;
  } else if (last_second == LEAP_LONG) {
    event.function = (spoo_function*)clock_leap_insert;
  } else {
    return 0;
  }
  return clk_do(&event);
}

/* The offset of GPS from UTC, 0 while it is not known. */
static void offset_get(packed_datetime* offset) {
  offset->date = 0;
  *(uint32_t*)&offset->time =
      loop.leap_known != 0 ? seconds_to_hms(loop.leap_seconds) : 0;
}

/* 0xfca: called by nothing. */
void utc_to_gps(uint32_t* date, uint32_t* time) {
  packed_datetime value, offset;
  value.date = *date;
  *(uint32_t*)&value.time = *time;
  offset_get(&offset);
  datetime_add(&offset, &value);
  *date = value.date;
  *time = *(uint32_t*)&value.time;
}

/* 0x1024: called by nothing. */
void gps_to_utc(uint32_t* date, uint32_t* time) {
  packed_datetime value, offset;
  value.date = *date;
  *(uint32_t*)&value.time = *time;
  offset_get(&offset);
  datetime_subtract(&offset, &value);
  *date = value.date;
  *time = *(uint32_t*)&value.time;
}

/* 0x107e: the last day of the quarter the kernel's clock is in; March 31
 * for a month that is not one. */
uint32_t leap_opportunity_date(void) {
  uint32_t date;
  psos_get_time(&date, 0, 0);
  uint8_t month = date >> 8;
  uint32_t last_day = MARCH << 8 | 31;
  if (month > MARCH && month <= JUNE) {
    last_day = JUNE << 8 | 30;
  } else if (month > JUNE && month <= SEPTEMBER) {
    last_day = SEPTEMBER << 8 | 30;
  } else if (month > SEPTEMBER && month <= DECEMBER) {
    last_day = DECEMBER << 8 | 31;
  }
  return (date & 0xffff0000) | last_day;
}
