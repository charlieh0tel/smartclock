/* The time code's checksum and TFOM digit, written by hand in place of
 * the decompiler's (docs/firmware/rewrite.md, "Hand-written C";
 * docs/firmware/structures.md, "The time code").  At each 1PPS
 * timecode_update (0x13da8) builds the :PTIMe:TCODe? message
 * (097-z3801-01, "Detailed Description of the Two Time Code Formats") in
 * tcode_message, which timecode_schedule (0x140d0) sends a delay after
 * the 1PPS's capture, output compare 3 counting it off, through the
 * routine tcode_request leaves in tcode_send, drtb_send_async (0x13d6a);
 * the 58503A has no ES message, which the Z3805A's sends so.  The
 * exported C
 * includes this file after its own, so the types and prototypes it
 * declares are in scope; each function here keeps its generated
 * prototype. */

/* The delay after the 1PPS capture, in GPT ticks, at which
 * timecode_update sends the time code (0x13ff6), as the Z3805A's es_build
 * does its ES message. */
static const uint32_t TIMECODE_DELAY = 0x28f5;

/* An array size, so #define: the checksum's two digits, CR, LF and NUL. */
#define TIMECODE_CHECKSUM_SIZE 5

/* The digits of a byte's tens and ones. */
static uint8_t timecode_tens(uint32_t value) { return value / 10; }

static uint8_t timecode_ones(uint32_t value) {
  return value - timecode_tens(value) * 10;
}

/* The time code's length, and its checksum and CR LF appended (0x14068);
 * the Z3805A's appends the checksum alone. */
static uint32_t timecode_finish(void) {
  char checksum[TIMECODE_CHECKSUM_SIZE];

  sprintf(checksum, "%02X\r\n", (uint8_t)tcode_checksum(tcode_message));
  strcat(tcode_message, checksum);
  return libc_length(tcode_message);
}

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
 * format is kept, tcode_send set to drtb_send_async and tcode_pending set
 * once drtb_release_for_timecode frees the port; its result, 0 for a
 * request refused (0x13d28).  sci_port, which the Z3815A 4010's chooses the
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
    released = drtb_release_for_timecode();
    tcode_send = drtb_send_async;
    if (released != 0) {
      tcode_pending = 1;
    }
  }
  return released;
}

/* At each 1PPS, the time code asked for: T1 of the GPS seconds at the next
 * 1PPS or T2 of the clock's next second, with its t, f, l, r and v and
 * checksum (0x13da8).  The 58503A has no ES message. */
void timecode_update(void) {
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

/* Clears the time code's state, the Z3805A's ES message's remnants, and
 * sets the :DIAGnostic:TCODe masks, which only their SCPI handlers read,
 * to 0xff and 0 (0x14010). */
void timecode_init(void) {
  static const uint8_t TCODE_AND_MASK_ALL = 0xff;

  tcode_length = 0;
  tcode_pending = 0;
  es_length = 0;
  es_ascii = 0;
  es_enabled = 0;
  tcode_error_and_mask = TCODE_AND_MASK_ALL;
  tcode_error_or_mask = 0;
  tcode_status_and_mask = TCODE_AND_MASK_ALL;
  tcode_status_or_mask = 0;
}

/* Sets output compare 3 to send the time code a delay, in GPT ticks, after
 * the 1PPS capture: the delay's high word the compare's wraps to let pass
 * (timecode_compare_wraps), which its interrupt counts down.  A compare
 * already past sends it at once, through tcode_send, or takes one wrap off
 * (0x140d0). */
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
