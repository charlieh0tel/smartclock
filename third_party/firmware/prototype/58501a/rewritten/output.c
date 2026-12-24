/* The 58501A prototype's programmable output, 0x40694 to 0x40796,
 * 0x42b7a to 0x42bd8 and 0x43998: 100, 300 or 600 Hz and a delay, both
 * made by its FPGA, in registers no production image writes so. */
#include "firmware.h"

/* Register 0's bits 3 and 2. */
enum {
  OUTPUT_BITS = 0x0c,
  OUTPUT_300_HZ_BITS = 0x04,
  OUTPUT_600_HZ_BITS = 0x08
};
enum { DELAY_LIMIT = 127 };

/* 0x40694: into the register's shadow and the two copies of it that the
 * counter's routines write it back from. */
void output_frequency_write(int8_t frequency) {
  uint8_t bits;
  switch (frequency) {
    case OUTPUT_FREQUENCY_300_HZ:
      bits = OUTPUT_300_HZ_BITS;
      break;
    case OUTPUT_FREQUENCY_600_HZ:
      bits = OUTPUT_600_HZ_BITS;
      break;
    default:
      bits = 0;
      break;
  }
  fconf_regs[0] = (fconf_regs[0] & ~OUTPUT_BITS) | bits;
  counter_configuration.fpga_registers[0] =
      (counter_configuration.fpga_registers[0] & ~OUTPUT_BITS) | bits;
  interpolator_calibration_state.fpga_registers[0] =
      (interpolator_calibration_state.fpga_registers[0] & ~OUTPUT_BITS) | bits;
  fpga_write(0, fconf_regs[0]);
}

/* 0x40716: register 2, a signed byte. */
void output_delay_write(int8_t delay) {
  if (delay > DELAY_LIMIT) {
    delay = DELAY_LIMIT;
  }
  if (delay < -DELAY_LIMIT) {
    delay = -DELAY_LIMIT;
  }
  fconf_regs[2] = delay;
  counter_configuration.fpga_registers[2] = delay;
  interpolator_calibration_state.fpga_registers[2] = delay;
  fpga_write(2, fconf_regs[2]);
}

/* 0x42b7a */
void output_frequency_changed(void) {
  output_frequency_write(nv_settings.frequency);
}

/* 0x42b8a: a step of register 2 a microsecond. */
void output_delay_changed(void) {
  float steps = nv_settings.output_delay * 1e6f;
  if (steps > (float)DELAY_LIMIT) {
    steps = (float)DELAY_LIMIT;
  } else if ((float)-DELAY_LIMIT > steps) {
    steps = (float)-DELAY_LIMIT;
  }
  output_delay_write((int8_t)(int32_t)steps);
}

/* 0x43998: what the console's prog_freq_out asked for. */
void output_frequency_command(void) {
  int known = 1;
  if (output_frequency_requested == 100) {
    nv_settings.frequency = OUTPUT_FREQUENCY_100_HZ;
  } else if (output_frequency_requested == 300) {
    nv_settings.frequency = OUTPUT_FREQUENCY_300_HZ;
  } else if (output_frequency_requested == 600) {
    nv_settings.frequency = OUTPUT_FREQUENCY_600_HZ;
  } else {
    known = 0;
  }
  if (known) {
    if (nv_save() == 0) {
      log_write("EEPROM save of output freq failed");
    }
    output_frequency_changed();
  }
  output_frequency_requested = 0;
}
