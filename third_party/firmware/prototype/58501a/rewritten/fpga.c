/* The 58501A prototype's loading of its FPGA, 0x10476 and 0xede2 to
 * 0xf066, and the calibration of the interval counter's interpolator,
 * 0x40080 and 0x40246 to 0x4060a. */
#include "firmware.h"

/* Port E's line to the FPGA's PROGRAM and port F's to its DONE; INIT comes
 * back on the pulse accumulator's pin. */
enum { PROGRAM = 0x40, DONE = 0x08, READBACK_LINES = 0xc0, INIT = 0x08 };
enum { INIT_POLLS = 1000, BLOCK_WORDS = 16, TAIL_WORDS = 2 };
enum { HDAC_LOW = 2, HDAC_HIGH = 3, HDAC_MIDDLE = 31, HDAC_MOST = 63 };
enum { LOW_LEAST = 1, LOW_MOST = 25, HIGH_LEAST = 201, HIGH_MOST = 225 };
enum { PRESET_ON = 8, SPREAD = 200, NUDGES = 20, READY_STOP = 1 };

extern volatile sim_registers sim;
extern const fpga_configuration_table fpga_configurations;
extern uint8_t fpga_mask;

extern void debug_message(const char* text, uint8_t with_task_name);
extern void busy_wait(uint32_t ticks);
extern void qspi_write(qspi_device device, const void* words, uint32_t count);
extern void qspi_send(qspi_device device, const uint16_t* words,
                      uint16_t count);
extern void hdac_set(uint8_t value, uint8_t channel);
extern void fpga_set_bit(fpga_field_58501a field, uint8_t on);
extern uint8_t counter_wait_ready(uint8_t mask);
extern uint8_t interpolator_read(void);
extern uint8_t interpolator_measure_low(uint8_t value);
extern uint8_t interpolator_measure_high(uint8_t value);
extern uint8_t dac_search_bisect(uint8_t start, uint8_t least, uint8_t most,
                                 uint8_t low, uint8_t high,
                                 uint8_t (*measure)(uint8_t value));
extern uint8_t dac_search_step(uint8_t start, uint8_t least, uint8_t most,
                               uint8_t low, uint8_t high,
                               uint8_t (*measure)(uint8_t value));
extern uint8_t hdac_nudge(int32_t error, uint8_t value);
extern uint32_t counter_load_registers(interpolator_calibration_58501a* state);
extern void counter_configuration_reset(interpolator_calibration_58501a* state);
extern uint8_t interpolator_tries; /* 0x1007c2 */
extern uint16_t interpolator_failure, interpolator_low, interpolator_high;

static int init_wait(uint8_t level) {
  for (int32_t i = 0; i < INIT_POLLS; i++) {
    if ((gpt.pactl & INIT) == level) {
      return 1;
    }
  }
  return 0;
}

static void ticks_wait(uint32_t ticks, uint8_t in_task) {
  if (in_task != 0) {
    psos_pause(ticks);
  } else {
    busy_wait(ticks);
  }
}

/* 0xee46: sends a bitstream over the QSPI; whether DONE rose. */
uint8_t fpga_program(uint8_t configuration, uint8_t in_task) {
  uint8_t programmed = 1;
  if (configuration > fpga_configurations.last) {
    return 0;
  }
  sim.porte0 &= ~PROGRAM;
  sim.portf0 |= READBACK_LINES;
  sim.portf0 &= ~DONE;
  sim.ddrf |= DONE;
  if (!init_wait(0)) {
    debug_message("ERROR: FPGA INIT did not go low\r\n", in_task);
    return 0;
  }
  sim.porte0 |= PROGRAM;
  int high = init_wait(INIT);
  sim.ddrf &= ~DONE;
  if (!high) {
    debug_message("ERROR: FPGA INIT did not go high\r\n", in_task);
    return 0;
  }
  ticks_wait(1, in_task);
  if (sim.portf0 & DONE) {
    debug_message("ERROR: FPGA done line went high early\r\n", in_task);
  }
  const uint16_t* next =
      (const uint16_t*)fpga_configurations.entries[configuration].start;
  const uint16_t* end =
      (const uint16_t*)fpga_configurations.entries[configuration].end;
  if (in_task != 0) {
    for (; next + BLOCK_WORDS < end; next += BLOCK_WORDS) {
      qspi_write(QSPI_FPGA_BLOCK, next, BLOCK_WORDS);
    }
    for (; next < end; next += TAIL_WORDS) {
      qspi_write(QSPI_FPGA_TAIL, next, TAIL_WORDS);
    }
  } else {
    for (; next + BLOCK_WORDS < end; next += BLOCK_WORDS) {
      qspi_send(QSPI_FPGA_BLOCK, next, BLOCK_WORDS);
    }
    for (; next < end; next += TAIL_WORDS) {
      qspi_send(QSPI_FPGA_TAIL, next, TAIL_WORDS);
    }
  }
  ticks_wait(2, in_task);
  if ((sim.portf0 & DONE) == 0) {
    debug_message("ERROR: FPGA programming failed\r\n", in_task);
    programmed = 0;
  } else if (in_task != 0) {
    task_dmessage("FPGA programmed\r\n");
  }
  sim.porte0 &= ~PROGRAM;
  sim.porte0 |= PROGRAM;
  return programmed;
}

/* 0xede2: whether it took is not kept, as the production images keep it. */
void fpga_setup(void) {
  task_dmessage("setup fpga\r\n");
  fpga_program(0, 1);
  fpga_mask = 0;
}

/* 0xee0a: keeps a mask, and loads the FPGA again as it is cleared. */
void fpga_mask_set(uint8_t mask) {
  task_dmessage("set fpga mask\r\n");
  if (mask != fpga_mask && mask == 0) {
    fpga_program(0, 1);
  }
  fpga_mask = mask;
}

/* 0x10476 */
void counter_reset(void) { fpga_setup(); }

/* 0x40080: a reading of one of the interpolator's two references. */
uint8_t interpolator_measure(uint8_t reference) {
  fpga_set_bit(FPGA_FIELD_REFERENCE, reference);
  fpga_set_bit(FPGA_FIELD_PRESET, PRESET_ON);
  fpga_set_bit(FPGA_FIELD_START, 1);
  fpga_set_bit(FPGA_FIELD_PRESET, 0);
  fpga_set_bit(FPGA_FIELD_START, 0);
  counter_wait_ready(READY_STOP);
  return interpolator_read();
}

static int low_good(uint8_t reading) {
  return reading >= LOW_LEAST && reading <= LOW_MOST;
}

static int high_good(uint8_t reading) {
  return reading >= HIGH_LEAST && reading <= HIGH_MOST;
}

/* 0x40246: the production images' but for its record and its registers:
 * sets the two DACs so that the references read 200 apart. */
uint8_t interpolator_calibrate(interpolator_calibration_58501a* state) {
  uint8_t done = 0;
  counter_load_registers(state);
  if (state->initialized == 0) {
    state->initialized = 1;
    state->hdac_2 = HDAC_MIDDLE;
    state->hdac_3 = HDAC_MIDDLE;
  }
  hdac_set(state->hdac_2, HDAC_LOW);
  hdac_set(state->hdac_3, HDAC_HIGH);
  state->reading_low = interpolator_measure(0);
  state->reading_high = interpolator_measure(1);
  int32_t spread = state->reading_high - state->reading_low;
  if (spread == SPREAD && low_good(state->reading_low) &&
      high_good(state->reading_high)) {
    state->calibrated = 1;
    return 1;
  }
  if (!high_good(state->reading_high)) {
    state->hdac_3 = dac_search_bisect(state->hdac_3, 0, HDAC_MOST, HIGH_LEAST,
                                      HIGH_MOST, interpolator_measure_high);
  }
  state->reading_low = interpolator_measure(0);
  if (!low_good(state->reading_low)) {
    state->hdac_2 = dac_search_bisect(state->hdac_2, 0, HDAC_MOST, LOW_LEAST,
                                      LOW_MOST, interpolator_measure_low);
  }
  state->reading_low = interpolator_measure(0);
  state->hdac_3 =
      dac_search_step(state->hdac_3, 0, HDAC_MOST, state->reading_low - 60,
                      state->reading_low - 52, interpolator_measure_high);
  state->reading_high = interpolator_measure(1);
  state->reading_low = interpolator_measure(0);
  for (int32_t i = 0; i < NUDGES && done == 0; i++) {
    state->hdac_2 = hdac_nudge(
        state->reading_high - state->reading_low - SPREAD, state->hdac_2);
    if (!high_good(state->reading_high)) {
      state->hdac_3 = dac_search_step(state->hdac_3, 0, HDAC_MOST, HIGH_LEAST,
                                      HIGH_MOST, interpolator_measure_high);
    }
    state->reading_high = interpolator_measure(1);
    state->reading_low = interpolator_measure(0);
    spread = state->reading_high - state->reading_low;
    done = spread == SPREAD;
  }
  if (done == 0) {
    done = spread == SPREAD - 1 || spread == SPREAD + 1;
  }
  if (done == 0) {
    state->initialized = 0;
  }
  state->calibrated = done;
  return done;
}

/* 0x40450: the two references' readings as the DACs stand. */
void interpolator_sample(interpolator_calibration_58501a* state) {
  counter_load_registers(state);
  if (state->initialized == 0) {
    state->hdac_2 = HDAC_MIDDLE;
    state->hdac_3 = HDAC_MIDDLE;
    task_dmessage("First-time interp test. \r\n");
  }
  hdac_set(state->hdac_2, HDAC_LOW);
  hdac_set(state->hdac_3, HDAC_HIGH);
  state->reading_low = interpolator_measure(0);
  state->reading_high = interpolator_measure(1);
}

/* 0x40542: up to 20 calibrations from the start; the tries are kept. */
uint8_t interpolator_selftest_calibrate(void) {
  interpolator_calibration_58501a state;
  uint8_t calibrated;
  int32_t tries = 0;
  do {
    counter_configuration_reset(&state);
    calibrated = interpolator_calibrate(&state);
    tries++;
  } while (calibrated == 0 && tries < 20);
  interpolator_tries = tries;
  return calibrated;
}

/* 0x40596: the sample test, 13, from the calibration in use. */
void interpolator_sample_test(void) {
  interpolator_calibration_58501a state;
  counter_configuration_reset(&state);
  state.initialized = interpolator_calibration_state.initialized;
  if (state.initialized != 0) {
    state.hdac_2 = interpolator_calibration_state.hdac_2;
    state.hdac_3 = interpolator_calibration_state.hdac_3;
  }
  interpolator_sample(&state);
  interpolator_failure = 0;
  interpolator_low = state.reading_low;
  interpolator_high = state.reading_high;
}
