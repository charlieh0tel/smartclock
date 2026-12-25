/* timecode.c's functions that are this image's own: the rest are
 * common/timecode.c's, the same in every image (docs/firmware/rewrite.md,
 * "Shared C").  From the 58503A 3704's rewritten/timecode.c: of its functions,
 * those the Z3816A's code carries (identical or relocated by image_diff, or
 * changed with the same instructions), with the static helpers they use, each
 * the same here but where its comment says otherwise
 * (docs/firmware/z3816a-4001.md, "The link check").  Its comments' addresses
 * are the Z3816A's.  Written by hand in place of the decompiler's
 * (docs/firmware/rewrite.md, "Hand-written C"); each keeps its generated
 * prototype. */

/* The free-running count, a wrap on if it is behind the 1PPS capture, input
 * capture 1. */
static uint32_t timecode_count(void) {
  static const uint32_t TIMER_WRAP = 0x10000;
  uint32_t now = gpt.tcnt;

  if (now < gpt.tic[0]) {
    now += TIMER_WRAP;
  }
  return now;
}

/* Asks for a time code of a format, 0 to 2, unless one is pending: the
 * format is kept, tcode_send set to sci_send_async and tcode_pending set
 * once sci_release_for_timecode frees the port; its result, 0 for a
 * request refused (0x23b3c).  sci_port, which the Z3815A 4010's chooses the
 * port by, is not read. */
char tcode_request(timecode_format format, char sci_port) {
  char released = 1;

  if (tcode_pending == 0) {
    switch (format) {
      case TIMECODE_T1:
      case TIMECODE_T2_TEST:
      case TIMECODE_T2:
        tcode_format = format;
        break;
      default:
        released = 0;
        break;
    }
  } else {
    released = 0;
  }
  if (released != 0) {
    released = sci_release_for_timecode();
    tcode_send = sci_send_async;
    if (released != 0) {
      tcode_pending = 1;
    }
  }
  return released;
}

/* Sets output compare 3 to send the time code a delay, in GPT ticks, after
 * the 1PPS capture: the delay's high word the compare's wraps to let pass
 * (timecode_compare_wraps), which its interrupt counts down.  A compare
 * already past sends it at once, through tcode_send, or takes one wrap off
 * (0x24146). */
void timecode_schedule(uint32_t delay) {
  timecode_compare_wraps = delay >> 16;
  uint32_t compare = gpt.tic[0] + (delay & 0xffff);

  gpt.toc[2] = compare;
  gpt.tflg &= ~TFLG_OCF3;
  if (timecode_count() >= compare) {
    if (timecode_compare_wraps == 0) {
      if (tcode_length != 0) {
        tcode_send(tcode_message, tcode_length);
      }
      return;
    }
    timecode_compare_wraps--;
    gpt.tflg &= ~TFLG_OCF3;
  }
  gpt.tmsk |= TMSK_OCI3;
}

/* The done hook of :SOURce:PTIMe:TCODe:CONTinuous's descriptor: the SCI's
 * asynchronous sends allowed or not by it, where the Z3815A's updates
 * channel B's (0x24090). */
void tcode_continuous_done(void) { sci_async_allowed_update(); }

/* The same for the ES message, output compare 4 and es_compare_wraps
 * (0x2420e).  The Z3805A 3543B's. */
void es_schedule(uint32_t delay) {
  es_compare_wraps = delay >> 16;
  uint32_t compare = gpt.tic[0] + (delay & 0xffff);

  gpt.toc[3] = compare;
  gpt.tflg &= ~TFLG_OCF4;
  if (timecode_count() >= compare) {
    if (es_compare_wraps == 0) {
      if (es_length != 0) {
        sci_send_async(es_message, es_length);
      }
      return;
    }
    es_compare_wraps--;
    gpt.tflg &= ~TFLG_OCF4;
  }
  gpt.tmsk |= TMSK_OCI4;
}

/* The delay after the 1PPS capture, in GPT ticks, at which
 * timecode_update and es_build send their messages (0x23dc6,
 * 0x24056). */
static const uint32_t TIMECODE_DELAY = 0x28f5;

/* An array size, so #define: two hex digits, CR, LF and the NUL. */
#define TIMECODE_CHECKSUM_SIZE 5

/* The digits' base, and the years and days the ES message takes the last
 * two digits by. */
static const uint32_t ES_DIGIT_BASE = 10;
static const int32_t ES_HUNDRED = 100;

/* Writes a value's tens and ones digits, one a byte, from an index of the
 * text. */
static void es_digit_pair(char* text, uint8_t index, uint32_t value) {
  const uint32_t tens = value / ES_DIGIT_BASE;

  text[index] = tens;
  text[index + 1] = value - tens * ES_DIGIT_BASE;
}

/* Builds es_message for a date and time and schedules it: the year, day
 * of the year, time, GPS-UTC offset and time zone, as one digit a byte
 * or, while es_ascii, as text; the status bits; and status_summary.  The
 * offset's tens are taken of it as unsigned, as the image takes them
 * (0x23bbc).  The Z3805A 3543B's but for the time zone, the status bits
 * of an unknown offset, a time zone and UTC, and the message's lengths. */
void es_build(uint32_t date, uint32_t time) {
  /* The ES message's status bits; the time invalid for the clock or the
   * offset. */
  static const uint16_t ES_STATUS_TIME_INVALID = 0x01;
  static const uint16_t ES_LEAP_ADD = 0x02;
  static const uint16_t ES_LEAP_TODAY = 0x04;
  static const uint16_t ES_HOLDOVER = 0x10;
  static const uint16_t ES_TIME_ZONE = 0x20;
  static const uint16_t ES_UTC = 0x40;
  /* The ES message as digits, one a byte, and as ASCII. */
  static const uint8_t ES_DIGITS_LENGTH = 18;
  static const uint8_t ES_ASCII_LENGTH = 24;
  const clock_long clock_date = {.bits = date};
  const clock_long clock_time = {.bits = time};
  int16_t offset;
  uint16_t status = 0;

  es_length = 0;
  if (!get_gps_utc_offset(&offset)) {
    offset = 0;
    status |= ES_STATUS_TIME_INVALID;
  }
  uint16_t day = day_of_year(clock_date.bits);

  if (!time_valid()) {
    status |= ES_STATUS_TIME_INVALID;
  }
  if (nv_settings.leap_pending && nv_settings.leap_date == date) {
    status |= ES_LEAP_TODAY;
    if (nv_settings.leap_minute_length > CLOCK_SECONDS_PER_MINUTE) {
      status |= ES_LEAP_ADD;
    }
  }
  if (pll.stage == PLL_STAGE_HOLDOVER ||
      pll.stage == PLL_STAGE_HOLDOVER_RECOVERY) {
    status |= ES_HOLDOVER;
  }
  if (nv_settings.time_zone[0] != 0 || nv_settings.time_zone[1] != 0) {
    status |= ES_TIME_ZONE;
  }
  if (nv_settings.gps_utc != 0) {
    status |= ES_UTC;
  }
  const uint8_t summary = status_summary;

  if (es_ascii != 0) {
    sprintf(es_message, "%02d%03d%02d%02d%02d%02d% 03d% 03d%02X%02X\r",
            (int32_t)clock_date.date.year % ES_HUNDRED, (uint32_t)day,
            (uint32_t)clock_time.time.hour, (uint32_t)clock_time.time.minute,
            (uint32_t)clock_time.time.second, (int32_t)offset,
            nv_settings.time_zone[0], nv_settings.time_zone[1],
            (uint32_t)status, (uint32_t)summary);
    es_length = ES_ASCII_LENGTH;
  } else {
    es_digit_pair(es_message, 0, (int32_t)clock_date.date.year % ES_HUNDRED);
    const uint32_t hundreds = (uint32_t)day / ES_HUNDRED;

    es_message[2] = hundreds;
    es_digit_pair(es_message, 3, day - hundreds * ES_HUNDRED);
    es_digit_pair(es_message, 5, clock_time.time.hour);
    es_digit_pair(es_message, 7, clock_time.time.minute);
    es_digit_pair(es_message, 9, clock_time.time.second);
    es_digit_pair(es_message, 11, offset);
    es_message[13] = nv_settings.time_zone[0];
    es_message[14] = nv_settings.time_zone[1];
    es_message[15] = status;
    es_message[16] = summary;
    es_message[17] = '\r';
    es_length = ES_DIGITS_LENGTH;
  }
  es_schedule(TIMECODE_DELAY);
}

/* The time code's length, with its checksum, CR and LF appended. */
static uint32_t timecode_finish(void) {
  char checksum[TIMECODE_CHECKSUM_SIZE];

  sprintf(checksum, "%02X\r\n", (uint8_t)tcode_checksum(tcode_message));
  strcat(tcode_message, checksum);
  return libc_length(tcode_message);
}

/* At each 1PPS: the ES message while the time code is sent continuously
 * and es_enabled, and the time code asked for, T1 of the GPS seconds at
 * the next 1PPS or T2 of the clock's next second, with its t, f, l, r
 * and v and checksum (0x23dda).  The Z3805A 3543B's but that the ES
 * message waits on :PTIMe:TCODe:CONTinuous, not an even second, and the
 * checksum is followed by CR LF. */
void timecode_update(void) {
  if (tcode_continuous != 0) {
    uint32_t date = get_clock_date();
    uint32_t time = get_clock_time();

    if (es_enabled != 0) {
      es_build(date, time);
    }
  }
  if (tcode_pending == 0) {
    return;
  }
  tcode_length = 0;
  uint8_t tfom_digit = tfom_code(pll.tfom);
  frequency_figure_of_merit ffom;
  uint8_t length;

  get_ffom(&ffom);
  char leap;
  char request;
  char valid;

  if (nv_settings.leap_pending) {
    if (nv_settings.leap_minute_length == CLOCK_LEAP_MINUTE_SHORT) {
      leap = '-';
    } else {
      leap = '+';
    }
  } else {
    leap = '0';
  }
  if (status_request_service) {
    request = '1';
  } else {
    request = '0';
  }
  if (time_valid()) {
    valid = '0';
  } else {
    valid = '1';
  }

  switch (tcode_format) {
    case TIMECODE_T1: {
      uint32_t gps_date = get_gps_date();
      uint32_t gps_time = get_gps_time();

      sprintf(tcode_message, "T1#H%08X%01d%01d%1c%1c%1c",
              gps_seconds(gps_date, gps_time) + 1, (uint32_t)tfom_digit,
              (uint8_t)ffom, (int32_t)leap, (int32_t)request, (int32_t)valid);
      length = timecode_finish();
      break;
    }
    case TIMECODE_T2_TEST:
    case TIMECODE_T2: {
      clock_long date = {.bits = get_clock_date()};
      clock_long time = {.bits = get_clock_time()};

      time_next_second(&date.bits, &time.time);

      if (tcode_format == TIMECODE_T2_TEST) {
        sprintf(tcode_message,
                "rtcm? %u,T2%04d%02d%02d%02d%02d%02d%01d%01d%1c%1c%1c",
                0xffffffff, (uint32_t)date.date.year, (uint32_t)date.date.month,
                (uint32_t)date.date.day, (uint32_t)time.time.hour,
                (uint32_t)time.time.minute, (uint32_t)time.time.second,
                (uint32_t)tfom_digit, (uint8_t)ffom, (int32_t)leap,
                (int32_t)request, (int32_t)valid);
      } else {
        sprintf(tcode_message, "T2%04d%02d%02d%02d%02d%02d%01d%01d%1c%1c%1c",
                (uint32_t)date.date.year, (uint32_t)date.date.month,
                (uint32_t)date.date.day, (uint32_t)time.time.hour,
                (uint32_t)time.time.minute, (uint32_t)time.time.second,
                (uint32_t)tfom_digit, (uint8_t)ffom, (int32_t)leap,
                (int32_t)request, (int32_t)valid);
      }
      length = timecode_finish();
      break;
    }
    default:
      length = 0;
      break;
  }
  tcode_length = length;
  if (length != 0) {
    timecode_schedule(TIMECODE_DELAY);
  }
  tcode_pending = 0;
}

/* Clears the time code's and the ES message's state (0x24070).  The
 * Z3805A 3543B's. */
void timecode_init(void) {
  tcode_length = 0;
  tcode_pending = 0;
  es_length = 0;
  es_ascii = 0;
  es_enabled = 0;
}
