/* The Z3809A prototype's own code, written by hand from the image: at each
 * edge on input capture 2 it reads how far the FPGA's second has run, and
 * in the second before each GPS time that is a multiple of four seconds
 * clears the FPGA's count of four, so that P45 passes that second's 1 PPS
 * and each fourth after it (docs/firmware/z3809a.md, "The four-second
 * output").  Beside it, the flags of the alarm, the hardware and the GPS
 * receiver, and the outputs' enable.  Each is checked against the image's
 * by check_rewritten.py.  Addresses are the Z3809A's. */

#include "synchronization.h"

/* The FPGA's registers holding the milliseconds of its second, a decimal
 * digit in each one's high nibble. */
enum {
  FPGA_REGISTER_UNITS = 0x11,
  FPGA_REGISTER_TENS = 0x12,
  FPGA_REGISTER_HUNDREDS = 0x13,
  DIGIT_SHIFT = 4,
  DIGIT_MASK = 0xf,
};

enum {
  MARK_PERIOD = 4,          /* seconds */
  MARK_PHASE = 3,           /* the second before the period's start */
  MARK_MILLISECONDS = 500,  /* no mark before this in the second */
  SHORT_MINUTE_LENGTH = 59, /* seconds, a leap second removed */
  LONG_MINUTE_LENGTH = 61,  /* seconds, a leap second added */
};

/* 23:59:59, the last second of a day of the usual length. */
static const packed_time LAST_SECOND = 23 << 16 | 59 << 8 | 59;

/* PF5, Low for the alarm; PF3, kept Low when the port is written. */
static const uint8_t PORTF_ALARM_N = 0x20;
static const uint8_t PORTF_PF3 = 0x08;
/* TMSK1's IC2I and TFLG1's IC2F, in the words the two begin. */
static const uint16_t TMSK_IC2I = 0x0200;
static const uint16_t TFLG_IC2F = 0x0200;

static uint16_t digit_read(uint8_t reg) {
  return fpga_read(reg) >> DIGIT_SHIFT & DIGIT_MASK;
}

/* The milliseconds since the FPGA's second began (0x479b0). */
uint16_t second_milliseconds_read(void) {
  const uint16_t units = digit_read(FPGA_REGISTER_UNITS);
  const uint16_t tens = digit_read(FPGA_REGISTER_TENS);
  const uint16_t hundreds = digit_read(FPGA_REGISTER_HUNDREDS);

  return units + 10 * tens + 100 * hundreds;
}

/* The work of an input capture 2 interrupt (0x47a12). */
void capture_handle(void) { mark_update(second_milliseconds_read()); }

/* Whether the second after this one is a leap second the settings have
 * pending (0x47a22).  Nothing read calls it. */
bool leap_second_begins(uint32_t date, packed_time time) {
  return time == LAST_SECOND && nv_leap_settings.leap_pending &&
         nv_leap_settings.leap_minute_length == LONG_MINUTE_LENGTH &&
         nv_leap_settings.leap_date == date;
}

/* Has the next capture enable the outputs (0x47a54). */
void outputs_arm(void) {
  synchronization.mark = MARK_READY;
  synchronization.output = OUTPUT_WAITING;
}

/* 0x47a66 */
void alarm_flag_set(uint8_t on) { fpga_set_bit(FPGA_FIELD_ALARM, on); }

/* 0x47a78 */
void hardware_fault_flag_set(uint8_t on) {
  fpga_set_bit(FPGA_FIELD_HARDWARE_FAULT, on);
}

/* 0x47a8a */
void gps_fault_flag_set(uint8_t on) { fpga_set_bit(FPGA_FIELD_GPS_FAULT, on); }

/* 0x47a9c */
void running_flag_set(uint8_t on) { fpga_set_bit(FPGA_FIELD_RUNNING, on); }

/* 0x47aae */
void output_enable_flag_set(uint8_t on) {
  fpga_set_bit(FPGA_FIELD_OUTPUT_ENABLE, on);
}

/* Turns the outputs off under an alarm, and on again when it clears, but
 * not before a first capture has enabled them; the alarm's own flag stays
 * set until then too (0x47ac0). */
void alarm_flags_update(uint8_t alarm) {
  if (alarm) {
    alarm_flag_set(1);
    running_flag_set(0);
    output_enable_flag_set(0);
  } else if (synchronization.output == OUTPUT_RUNNING) {
    alarm_flag_set(0);
    running_flag_set(1);
    output_enable_flag_set(1);
  }
}

/* 0x47b00 */
void gps_fault_update(uint8_t failed) { gps_fault_flag_set(failed != 0); }

/* Follows the :STATus:OPERation:HARDware condition, any bit (0x47b16). */
void hardware_fault_update(void) {
  hardware_fault_flag_set(status_hardware_condition() != 0);
}

/* Whether the next second is a multiple of four: by this one's, or at the
 * end of a 59-second minute (0x47b34).  The image takes the second as it
 * stands, so that the seconds of a minute, 60 a multiple of 4, need no
 * count of their own. */
bool mark_is_due(uint32_t date, packed_time time) {
  if ((uint8_t)time % MARK_PERIOD == MARK_PHASE) {
    return true;
  }
  return time == synchronization.short_minute_time &&
         synchronization.short_minute_pending &&
         synchronization.short_minute_length == SHORT_MINUTE_LENGTH &&
         synchronization.short_minute_date == date;
}

/* Takes a capture's milliseconds (0x47b7c): nothing until the clock is
 * set; then enables the outputs if they wait for it, logs the number
 * while there is room, and makes the mark, once in each due second, at a
 * capture in its second half. */
void mark_update(uint16_t milliseconds) {
  uint32_t date;
  packed_time time;

  /* The result is true while the clock is not set. */
  if (get_gps_datetime(&date, &time)) {
    return;
  }
  if (synchronization.output == OUTPUT_WAITING) {
    output_enable_flag_set(1);
    running_flag_set(1);
    synchronization.output = OUTPUT_RUNNING;
  }
  if (synchronization.log_count < MILLISECOND_LOG_LENGTH) {
    synchronization.log[synchronization.log_count++] = milliseconds;
  }
  if (!mark_is_due(date, time)) {
    synchronization.mark = MARK_READY;
  } else if (synchronization.mark == MARK_READY &&
             milliseconds >= MARK_MILLISECONDS) {
    fpga_set_bit(FPGA_FIELD_MARK, 1);
    fpga_set_bit(FPGA_FIELD_MARK, 0);
    synchronization.mark = MARK_DONE;
  }
}

/* Drives the alarm output, PF5 Low for an alarm of 1 alone, and the FPGA's
 * flags, for any but 0 (0x407fa). */
void alarm_output_set(uint8_t alarm) {
  const uint16_t sr = enter_supervisor_mode();
  uint8_t port = sim_portf0 & ~PORTF_PF3;

  if (alarm == 1) {
    port &= ~PORTF_ALARM_N;
  } else {
    port |= PORTF_ALARM_N;
  }
  sim_portf0 = port;
  set_interrupt_mask(sr);
  alarm_flags_update(alarm);
}

/* Clears a capture held and enables the interrupt, vector 82's, whose
 * handler (0x458de) clears it again, calls capture_handle and ends in the
 * kernel's trap #5 (0x458f6). */
void input_capture_2_enable(void) {
  gpt_tflg &= ~TFLG_IC2F;
  gpt_tmsk |= TMSK_IC2I;
}
