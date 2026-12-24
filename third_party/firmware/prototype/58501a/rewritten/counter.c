/* The 58501A prototype's interval counter, 0x40012 to 0x40246, 0x404b6
 * and 0x40786 to 0x41046, where it differs from the production images':
 * its configuration has no mode for loading the FPGA's registers, which
 * counter_arm always loads, and its interpolator is divided by 200, not
 * by the spread the last calibration measured. */
#include "firmware.h"

enum { FPGA_REGISTERS = 4, FPGA_FIELDS = 8 };
/* counter_wait_ready's bits. */
enum { READY_STOP = 1, READY_START = 2 };
enum { READY_TRIES = 512, READY_TICKS = 10 };
enum { CALIBRATION_TRIES = 20, SECONDS_TRIES = 20 };
enum { HDAC_MIDDLE = 31 };
/* A count of the counter, and a step of the interpolator, 200 to one. */
#define COUNT_SECONDS 1e-7
#define INTERPOLATOR_STEPS 200.0
/* What the counter reads with the two 1PPS together, in seconds. */
#define COUNTER_CALIBRATION 0.4000002
/* SCPI's not a number. */
#define READING_NONE 9.91e37

extern volatile uint8_t fpga_port[];
extern const fpga_bit fpga_bit_table[];
extern const uint16_t counter_reading_tag; /* 0x41086: 0xfff6 */

extern void fpga_fields_to_registers(uint8_t* fields, uint8_t* registers);
extern uint8_t interpolator_calibrate(interpolator_calibration_58501a* state);
extern uint8_t interpolator_read(void);
uint8_t counter_wait_ready(uint8_t mask);
extern int64_t counter_read_raw(void);
extern double int64_to_double(int64_t count);
extern void counter_set_sync(uint8_t kind);
extern void fpga_set_bit(fpga_field_58501a field, uint8_t on);

/* The registers from the eight fields, preset and at the interpolator's
 * high reference, the output's frequency and delay 0. */
static void registers_set(uint8_t mode, uint8_t* registers) {
  uint8_t fields[FPGA_FIELDS];
  for (int32_t i = 0; i < FPGA_FIELDS; i++) {
    fields[i] = 0;
  }
  fields[FPGA_FIELD_MODE] = mode;
  fields[FPGA_FIELD_PRESET] = 8;
  fields[FPGA_FIELD_REFERENCE] = 1;
  fpga_fields_to_registers(fields, registers);
}

/* 0x40012: the interpolator's calibration, not yet made. */
void counter_configuration_reset(interpolator_calibration_58501a* state) {
  registers_set(3, state->fpga_registers);
  state->initialized = 0;
  state->calibrated = 0;
  state->hdac_2 = HDAC_MIDDLE;
  state->hdac_3 = HDAC_MIDDLE;
  state->reading_low = 0;
  state->reading_high = 0;
}

static void registers_load(const uint8_t* registers) {
  for (uint8_t i = 0; i < FPGA_REGISTERS; i++) {
    fconf_regs[i] = registers[i];
    fpga_write(i, fconf_regs[i]);
  }
}

/* 0x40214 */
uint32_t counter_load_registers(interpolator_calibration_58501a* state) {
  registers_load(state->fpga_registers);
  return 1;
}

/* A reading not to be made since the counter was given up on. */
static void enabled_check(interval_reading_fields* reading) {
  if (counter_enabled == 0) {
    reading->errors |= COUNTER_MEASUREMENT_ABORTED;
  }
}

/* 0x404b6 */
void counter_calibrate(interval_reading_fields* reading,
                       counter_configuration_58501a* configuration) {
  enabled_check(reading);
  if (reading->errors != 0) {
    return;
  }
  if (configuration->calibrate_mode != COUNTER_CALIBRATE_ALWAYS &&
      (configuration->calibrate_mode != COUNTER_CALIBRATE_WHEN_WANTED ||
       configuration->calibrate_state != COUNTER_WORK_WANTED)) {
    return;
  }
  uint8_t calibrated = 0;
  for (int32_t i = 0;
       i < CALIBRATION_TRIES && counter_enabled != 0 && calibrated == 0; i++) {
    calibrated = interpolator_calibrate(&interpolator_calibration_state);
  }
  if (interpolator_calibration_state.calibrated == 1) {
    configuration->interpolator_offset =
        interpolator_calibration_state.reading_low;
    configuration->calibrate_state = COUNTER_WORK_DONE;
  } else {
    configuration->interpolator_offset = 0;
    reading->errors |= COUNTER_CALIBRATION_FAILURE;
  }
}

/* 0x4061e: the FPGA's readback byte of a selection, the field register 1
 * holds. */
uint8_t fpga_select_read(uint8_t select) {
  const fpga_bit* field = &fpga_bit_table[FPGA_FIELD_ADDRESS];
  fconf_regs[field->reg] &= ~field->mask;
  fconf_regs[field->reg] |= select << 3;
  fpga_write(field->reg, fconf_regs[field->reg]);
  return fpga_port[0];
}

/* 0x40786: called by nothing, and out of date: it would have register 2
 * hold the ones' complement of a negative delay's size, where
 * output_delay_write gives it the two's, so that it could only fail. */
void output_delay_test(void) {
  static const int8_t DELAYS[11] = {-128, -127, -126, -2,  -1, 0,
                                    0,    1,    2,    126, 127};
  static const uint8_t REGISTERS[11] = {0x80, 0x80, 0x81, 0xfd, 0xfe, 0,
                                        0,    1,    2,    126,  127};
  char text[80];
  int passed = 1;
  for (int32_t i = 0; i < 11; i++) {
    output_delay_write(DELAYS[i]);
    if (fconf_regs[2] != REGISTERS[i]) {
      task_dmessage("Delay setting test FAILED. \r\n");
      /* the image gives it REGISTERS[i] too, which the format leaves out */
      debug_sprintf(text,
                    "delay_time, fconf_regs[2], result[index] = %x %x \r\n",
                    DELAYS[i], fconf_regs[2], REGISTERS[i]);
      task_dmessage(text);
      task_dmessage(" \r\n");
      passed = 0;
    }
  }
  if (passed) {
    task_dmessage("Delay setting test PASSED. \r\n");
  }
}

/* 0x4083a: called by nothing. */
void output_frequency_test(void) {
  static const int8_t FREQUENCIES[4] = {5, OUTPUT_FREQUENCY_100_HZ,
                                        OUTPUT_FREQUENCY_300_HZ,
                                        OUTPUT_FREQUENCY_600_HZ};
  char text[80];
  for (int32_t i = 0; i < 4; i++) {
    output_frequency_write(FREQUENCIES[i]);
    debug_sprintf(text, "out_freq, fconf_regs[0] = %x %x \r\n", FREQUENCIES[i],
                  fconf_regs[0]);
    task_dmessage(text);
  }
  task_dmessage(" \r\n");
}

/* 0x408f0 */
void fpga_registers_init(void) { registers_set(0, fconf_regs); }

/* 0x4093c: the FPGA's count of seconds, four bits, read until two
 * readings agree; register 1 is put back. */
uint8_t fpga_read_seconds(void) {
  uint8_t reg = fpga_bit_table[FPGA_FIELD_ADDRESS].reg;
  uint8_t kept = fconf_regs[reg];
  uint8_t first = fpga_select_read(0) >> 4;
  uint8_t second = fpga_select_read(0) >> 4;
  for (int32_t tries = SECONDS_TRIES; first != second && tries > 0; tries--) {
    first = fpga_select_read(0) >> 4;
    second = fpga_select_read(0) >> 4;
  }
  fconf_regs[reg] = kept;
  fpga_write(reg, kept);
  return first;
}

/* 0x40dca */
void counter_arm(interval_reading_fields* reading,
                 counter_configuration_58501a* configuration) {
  enabled_check(reading);
  if (reading->errors != 0) {
    return;
  }
  registers_load(configuration->fpga_registers);
  if (configuration->sync_mode == COUNTER_SYNC_WHEN_WANTED &&
      configuration->sync_state == COUNTER_WORK_WANTED) {
    counter_set_sync(configuration->sync_kind);
    if (--configuration->sync_count <= 0) {
      configuration->sync_state = COUNTER_WORK_DONE;
    }
  }
  fpga_set_bit(FPGA_FIELD_PRESET, 0);
}

/* 0x40a9a: whether the counter became ready, looked for 512 times ten
 * ticks apart; when it does not, the counter is given up on. */
uint8_t counter_wait_ready(uint8_t mask) {
  int16_t tries = READY_TRIES;
  uint8_t ready = 0;
  uint8_t status = fpga_select_read(0);
  while (ready == 0 && counter_enabled != 0 && tries != 0) {
    if ((status & mask) != 0) {
      ready = 1;
    } else {
      psos_pause(READY_TICKS);
      tries--;
      status = fpga_select_read(0);
    }
  }
  if (tries == 0) {
    counter_enabled = 0;
  }
  return ready;
}

static void gate_wait(interval_reading_fields* reading, uint8_t mask) {
  if (counter_wait_ready(mask) == 0) {
    reading->errors |= COUNTER_GATE_FAILURE;
    reading->errors |= COUNTER_MEASUREMENT_ABORTED;
  }
}

/* 0x40e4e: the reading, in seconds: the count and the interpolator's part
 * of one, less the configuration's calibration.  A gate that failed
 * leaves the reading valid, with its errors set. */
void counter_read(interval_reading_fields* reading,
                  counter_configuration_58501a* configuration) {
  enabled_check(reading);
  if (reading->errors == 0) {
    gate_wait(reading, READY_START);
    gate_wait(reading, READY_STOP);
    reading->value = int64_to_double(counter_read_raw());
    int32_t steps = interpolator_read();
    steps -= configuration->interpolator_offset;
    reading->value += (double)steps / INTERPOLATOR_STEPS;
    reading->value *= COUNT_SECONDS;
    reading->value -= configuration->calibration;
    reading->tag = counter_reading_tag;
    reading->valid = 1;
    return;
  }
  reading->value = READING_NONE;
  reading->valid = 0;
  if (reading->errors & COUNTER_GATE_FAILURE) {
    task_dmessage("Gate failure\r\n");
  }
  if (reading->errors & COUNTER_RESULT_UNCOMPUTABLE) {
    task_dmessage("Result uncomputable\r\n");
  }
  if (reading->errors & COUNTER_MEASUREMENT_ABORTED) {
    task_dmessage("Measurement aborted\r\n");
  }
  if (reading->errors & COUNTER_CALIBRATION_FAILURE) {
    task_dmessage("Interpolator calibration failure\r\n");
  }
}

/* 0x40fa4 */
void counter_configuration_init(counter_configuration_58501a* configuration) {
  registers_set(0, configuration->fpga_registers);
  configuration->calibration = COUNTER_CALIBRATION;
  configuration->calibrate_mode = COUNTER_CALIBRATE_ALWAYS;
  configuration->calibrate_state = COUNTER_WORK_WANTED;
  interval.value = READING_NONE;
  interval.valid = 0;
}

/* 0x41026 */
void counter_init(void) {
  counter_configuration_reset(&interpolator_calibration_state);
  counter_configuration_init(&counter_configuration);
  counter_enabled = 1;
}
