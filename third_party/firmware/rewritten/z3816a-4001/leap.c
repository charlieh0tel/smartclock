/* leap.c's functions that are this image's own: the rest are common/leap.c's,
 * the same in every image (docs/firmware/rewrite.md, "Shared C").  From the
 * 58503A 3704's rewritten/leap.c: of its functions, those the Z3816A's code
 * carries (identical or relocated by image_diff, or changed with the same
 * instructions), with the static helpers they use, each the same here but
 * where its comment says otherwise (docs/firmware/z3816a-4001.md, "The link
 * check").  Its comments' addresses are the Z3816A's.  Written by hand in
 * place of the decompiler's (docs/firmware/rewrite.md, "Hand-written C"); each
 * keeps its generated prototype. */

/* The pending leap second's GPS seconds, at the end of its date's last
 * minute, for :PTIM:LEAP:GPST?; 0 with none pending (0x21290). */
int32_t leap_gps_time(void) {
  uint16_t sr = set_interrupt_mask(CPU_IPL_7);
  uint8_t pending = nv_settings.leap_pending;
  uint32_t date = nv_settings.leap_date;
  int32_t minute_length = nv_settings.leap_minute_length;
  int32_t seconds;

  set_interrupt_mask(sr);
  if (pending) {
    int16_t offset;

    seconds = gps_seconds(date, 0);
    if (!get_gps_utc_offset(&offset)) {
      offset = 0;
    }
    seconds += offset;
    if (minute_length == CLOCK_LEAP_MINUTE_LONG) {
      seconds += CLOCK_SECONDS_PER_DAY;
    } else {
      seconds += CLOCK_SECONDS_PER_DAY - 1;
    }
  } else {
    seconds = 0;
  }
  return seconds;
}

/* Advances a date and time by a second, the minute 59 or 61 seconds long at
 * a pending leap second's 23:59 when the clock keeps UTC (0x2130c). */
void time_next_second(uint32_t* date, time_of_day* value) {
  time_of_day time = *value;
  uint8_t minute_length;
  if (nv_settings.gps_utc && nv_settings.leap_pending &&
      nv_settings.leap_date == *date && time.hour == CLOCK_LAST_HOUR &&
      time.minute == CLOCK_LAST_MINUTE) {
    minute_length = nv_settings.leap_minute_length;
  } else {
    minute_length = CLOCK_SECONDS_PER_MINUTE;
  }
  time.second++;
  if (time.second >= minute_length) {
    time.second -= minute_length;
    time.minute++;
  }
  if (time.minute > CLOCK_LAST_MINUTE) {
    time.minute -= CLOCK_MINUTES_PER_HOUR;
    time.hour++;
  }
  if (time.hour > CLOCK_LAST_HOUR) {
    time.hour -= CLOCK_HOURS_PER_DAY;
    *date = date_normalize(*date + 1);
  }
  *value = time;
}

/* Whether the GPS clock, as UTC unless the clock keeps GPS time, is past
 * 23:59:45 on the last day of a quarter (0x21748). */
uint8_t leap_second_near(void) {
  /* leap_second_near is true past 23:59:45. */
  static const uint8_t LEAP_NEAR_SECOND = 45;
  static const uint32_t MONTH_AND_DAY = 0xffff;
  uint32_t date;
  time_of_day time;
  uint8_t near = 0;

  get_gps_datetime(&date, &time);
  if (nv_settings.gps_utc == 0) {
    gps_to_utc(&date, &time);
  }
  date &= MONTH_AND_DAY;
  if ((date == (CLOCK_MARCH << CLOCK_FIELD_BITS | 31) ||
       date == (CLOCK_JUNE << CLOCK_FIELD_BITS | 30) ||
       date == (CLOCK_SEPTEMBER << CLOCK_FIELD_BITS | 30) ||
       date == (CLOCK_DECEMBER << CLOCK_FIELD_BITS | 31)) &&
      time.hour == CLOCK_LAST_HOUR && time.minute == CLOCK_LAST_MINUTE &&
      time.second > LEAP_NEAR_SECOND) {
    near = 1;
  }
  return near;
}

/* The last day of a date's quarter, when a leap second may come: March
 * 31, June 30, September 30 or December 31; March 31 for a month not 1 to
 * 12 (0x216d2).  The 58503A's takes the date, where the Z3805A's reads
 * get_gps_date. */
uint32_t leap_opportunity_date(uint32_t from) {
  static const uint8_t LONG_MONTH_DAYS = 31;
  static const uint8_t SHORT_MONTH_DAYS = 30;
  clock_long last = {.bits = from};

  switch (last.date.month) {
    default:
    case CLOCK_JANUARY:
    case CLOCK_FEBRUARY:
    case CLOCK_MARCH:
      last.date.month = CLOCK_MARCH;
      last.date.day = LONG_MONTH_DAYS;
      break;
    case CLOCK_APRIL:
    case CLOCK_MAY:
    case CLOCK_JUNE:
      last.date.month = CLOCK_JUNE;
      last.date.day = SHORT_MONTH_DAYS;
      break;
    case CLOCK_JULY:
    case CLOCK_AUGUST:
    case CLOCK_SEPTEMBER:
      last.date.month = CLOCK_SEPTEMBER;
      last.date.day = SHORT_MONTH_DAYS;
      break;
    case CLOCK_OCTOBER:
    case CLOCK_NOVEMBER:
    case CLOCK_DECEMBER:
      last.date.month = CLOCK_DECEMBER;
      last.date.day = LONG_MONTH_DAYS;
      break;
  }
  return last.bits;
}

/* Queues the clock event that makes the leap date's last minute 59 or 61
 * seconds, in GPS time; NULL for a 60-second minute or any other
 * (0x205ee). */
klok_entry* leap_event_schedule_gps(uint32_t date, int32_t minute_length) {
  /* At 23:59:55, the image's leap_event_gps_template (0x20cb0). */
  klok_entry event = {.time = 23 << 16 | 59 << 8 | 55,
                      .event_class = KLOK_EVENT_LEAP};

  event.date = date;
  if (minute_length == CLOCK_LEAP_MINUTE_SHORT) {
    event.function = leap_minute_59_arm;
  } else if (minute_length == CLOCK_LEAP_MINUTE_LONG) {
    event.function = leap_minute_61_arm;
  } else {
    return NULL;
  }
  return clk_do(&event);
}

/* Queues the leap minute's clock event in UTC or GPS time, as
 * :DIAG:GPS:UTC says (0x2075a). */
klok_entry* leap_event_schedule(uint32_t date, int32_t minute_length) {
  if (nv_settings.gps_utc) {
    return leap_event_schedule_gps(date, minute_length);
  }
  return leap_event_schedule_utc(date, minute_length);
}

/* Clears the pending leap second from the NV settings: a 60-second
 * minute on 1994-01-01 (0x49db4). */
void leap_settings_clear(void) {
  static const uint16_t NO_LEAP_YEAR = 1994;

  nv_settings.leap_pending = 0;
  nv_settings.leap_minute_length = CLOCK_SECONDS_PER_MINUTE;
  nv_settings.leap_date = clock_pack(NO_LEAP_YEAR, 1, 1);
}

/* Follows the GPS receiver's leap second, on the GPS date, as UTC unless
 * the clock keeps GPS time (0x49dfc): with none pending, clears the NV
 * settings' and its event, but only off a quarter's first and last days,
 * so that the receiver's dropping it as it passes keeps it; with one,
 * but not on a quarter's first day, saves its minute and date to the NV
 * settings when they change and queues its event afresh. */
void leap_event_create(void) {
  int32_t minute_length;
  uint32_t date;
  time_of_day time;

  get_gps_datetime(&date, &time);
  if (nv_settings.gps_utc == 0) {
    gps_to_utc(&date, &time);
  }
  if (gps.leap_second_pending == ONCORE_NO_LEAP_SECOND) {
    if (nv_settings.leap_pending && !date_at_quarter_edge(date)) {
      leap_settings_clear();
      nv_save(REQUEST_SOURCE_INTERNAL);
      leap_event_delete();
    }
    return;
  }
  if (date_starts_quarter(date)) {
    return;
  }
  if (gps.leap_second_pending == ONCORE_LEAP_SECOND_ADD) {
    minute_length = CLOCK_LEAP_MINUTE_LONG;
  } else if (gps.leap_second_pending == ONCORE_LEAP_SECOND_SUBTRACT) {
    minute_length = CLOCK_LEAP_MINUTE_SHORT;
  } else {
    minute_length = CLOCK_SECONDS_PER_MINUTE;
  }
  uint32_t leap_date = leap_opportunity_date(date);

  if (!nv_settings.leap_pending ||
      minute_length != nv_settings.leap_minute_length ||
      leap_date != nv_settings.leap_date) {
    nv_settings.leap_date = leap_date;
    nv_settings.leap_minute_length = minute_length;
    nv_settings.leap_pending = 1;
    nv_save(REQUEST_SOURCE_INTERNAL);
  }
  leap_event_delete();
  if (leap_event_schedule(leap_date, minute_length) == NULL) {
    task_debug_message("Error in creating leapsecond event\r\n");
  }
}
