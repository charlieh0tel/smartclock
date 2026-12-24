/* The 58501A prototype's self-tests that are not a production image's:
 * the ROM's and RAM's, 0x68ae to 0x6b34, the routines giving each test's
 * failures, 0x6b40 to 0x6c14, and the printing of them, 0x6c16. */
#include "firmware.h"

enum {
  INTERRUPTS_OFF = 0x700,
  RAM_TEST_BYTES = 0x60,
  RAM_BASE = 0x100000,
  RAM_END = 0x110000
};
enum { FAILED_HEX_DAC = 0x04, FAILED_ADC = 0x08, FAILED_FPGA_LOAD = 0x40 };

extern uint8_t qspi_hex_dac_test(void), qspi_adc_test(void);
extern uint8_t fpga_load_test(void);
extern uint16_t rom_failure, ram_failure, qspi_failure, uart_failure,
    supplies_failure, gps_failure, eeprom_failure, counter_failure,
    interpolator_failure, cpu_failure;
extern uint16_t ram_failed_bits;    /* 0x1007d2 */
extern uint32_t ram_failed_address; /* 0x1007d4 */
extern uint8_t selftest_passed;
extern selftest_result_line selftest_result_lines[];

extern int32_t selftest_aborted(void);
extern uint16_t set_interrupt_mask(uint16_t mask);
extern uint32_t rom_lane_checksum(uint8_t* bytes, uint32_t longs);
extern void ram_block_test(void* block, void* save);
extern void ram_pattern_test_locked(void);
extern void qspi_tests_run(void);
extern void counter_selftest(void);
extern void interpolator_selftest(void);
extern void lamp_test(void);
extern void cpu_test(void);
extern void supplies_test(void);
extern char* strcat(char* to, const char* from);

/* 0x69a4, 0x69c2: the two lanes' sums of a bank's last long. */
static uint16_t even_sum(uint32_t sums) {
  return (sums >> 24) << 8 | (uint8_t)(sums >> 8);
}
static uint16_t odd_sum(uint32_t sums) {
  return (uint8_t)(sums >> 16) << 8 | (uint8_t)sums;
}
uint32_t odd_bytes_high(uint32_t sums) { return even_sum(sums); }
uint32_t odd_bytes_low(uint32_t sums) { return odd_sum(sums); }

/* 0x68ae: ram_block_test over all RAM, a block of 48 bytes each 192, the
 * last at 0x10ff40, unless aborted: a quarter of it. */
void ram_data_test(void) {
  uint8_t save[48];
  uint16_t mask = set_interrupt_mask(INTERRUPTS_OFF);
  uint32_t block = RAM_BASE;
  while (selftest_aborted() == 0 && block + 2 * RAM_TEST_BYTES <= RAM_END) {
    ram_block_test((void*)block, save);
    block += 2 * RAM_TEST_BYTES;
  }
  if (selftest_aborted() == 0) {
    ram_block_test((void*)(RAM_END - 2 * RAM_TEST_BYTES), save);
  }
  set_interrupt_mask(mask);
}

/* 0x6922 */
void ram_data_test_at_start(void) {
  uint8_t save[48];
  uint16_t mask = set_interrupt_mask(INTERRUPTS_OFF);
  for (uint32_t block = RAM_BASE; block + 2 * RAM_TEST_BYTES <= RAM_END;
       block += 2 * RAM_TEST_BYTES) {
    ram_block_test((void*)block, save);
  }
  ram_block_test((void*)(RAM_END - 2 * RAM_TEST_BYTES), save);
  set_interrupt_mask(mask);
}

/* 0x6a9a */
void rom_test(void) {
  extern void rom_bank_1_test(void), rom_bank_2_test(void);
  rom_failure = 0;
  if (selftest_aborted() == 0) {
    rom_bank_1_test();
  }
  if (selftest_aborted() == 0) {
    rom_bank_2_test();
  }
}

/* 0x6abe */
void ram_test(void) {
  ram_failure = 0;
  ram_failed_bits = 0;
  ram_failed_address = 0;
  if (selftest_aborted() == 0) {
    ram_data_test();
  }
  if (selftest_aborted() == 0) {
    ram_pattern_test_locked();
  }
}

/* 0x6b08 */
void qspi_test(void) {
  qspi_failure = 0;
  uint16_t mask = set_interrupt_mask(INTERRUPTS_OFF);
  qspi_tests_run();
  set_interrupt_mask(mask);
}

/* 0x6808 */
void uart_test(void) { uart_failure = 0; }

/* 0x6b40 to 0x6c14: what selftest_result_lines calls: run the test, or
 * for RAM, ROM and EEPROM give what start-up found. */
uint32_t ram_test_result(void) {
  ram_failure = 0;
  ram_data_test_at_start();
  ram_pattern_test_locked();
  return ram_failure;
}

/* 0x6b30 */
uint32_t cpu_test_result(void) {
  cpu_test();
  return cpu_failure;
}

uint32_t qspi_test_result(void) {
  qspi_failure = 0;
  uint16_t mask = set_interrupt_mask(INTERRUPTS_OFF);
  qspi_tests_run();
  set_interrupt_mask(mask);
  return qspi_failure;
}

uint32_t fpga_test_result(void) {
  counter_selftest();
  return counter_failure;
}

uint32_t interpolator_test_result(void) {
  interpolator_failure = 0;
  interpolator_selftest();
  return interpolator_failure;
}

uint32_t lamp_test_result(void) {
  lamp_test();
  return 0;
}

uint32_t uart_test_result(void) {
  uart_test();
  return uart_failure;
}

uint32_t supplies_test_result(void) {
  supplies_test();
  return supplies_failure;
}

uint32_t ram_start_result(void) { return ram_failure; }

/* 0x6c08: so a ROM checksum that fails is not reported at start-up. */
uint32_t rom_start_result(void) { return 0; }

uint32_t eeprom_start_result(void) { return eeprom_failure; }

/* 0x6c16 */
void selftest_print_failures(void) {
  char text[14];
  selftest_passed = 1;
  for (selftest_result_line* line = selftest_result_lines; line->result != 0;
       line++) {
    uint32_t failure = ((uint32_t (*)(void))line->result)();
    if (failure == 0) {
      *line->passed = 1;
    } else {
      selftest_passed = 0;
      *line->passed = 0;
      static const char prefix[] = "FAIL: ";
      for (int i = 0; i < (int)sizeof prefix; i++) {
        text[i] = prefix[i];
      }
      strcat(text, line->name);
      debug_printf("%s, error code: %02X\r\n", text, failure);
    }
    watchdog_pll++;
  }
}

/* 0x65c4: the tests over the QSPI, each with a bit of qspi_failure. */
void qspi_tests_run(void) {
  if (qspi_hex_dac_test() == 0) {
    qspi_failure |= FAILED_HEX_DAC;
  }
  if (qspi_adc_test() == 0) {
    qspi_failure |= FAILED_ADC;
  }
  if (fpga_load_test() == 0) {
    qspi_failure |= FAILED_FPGA_LOAD;
  }
}
