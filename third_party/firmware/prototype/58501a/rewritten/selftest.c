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

extern uint16_t selftest_failures; /* 0x1007b8 */
extern uint8_t selftest_abort;
extern uint8_t selftest_known; /* 0x1007f6 */
extern uint32_t selftest_result_code, selftest_result_data,
    selftest_result_address;
extern uint8_t interpolator_tries;
extern uint16_t interpolator_low, interpolator_high;
extern volatile uint8_t output_latch;
extern void (*const selftest_table[])(uint8_t run, uint8_t unused);
extern void (*const selftest_table_functions[])(void);

/* selftest_failures' first bit, and lamp_test's third of a second. */
enum { SUMMARY_FIRST = 2, LAMP_TICKS = 307 };

extern uint8_t selftest_may_report(uint8_t run);
extern uint8_t debug_is_enabled(void);
extern void selftest_report_fail(uint32_t failed, const char* text,
                                 uint8_t aborts);
extern void selftest_run_all(void), selftest_run_all_counted(void);
extern void selftest_end(void);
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

/* 0x56a0's result is in cpu_failure.  A test's report, for the console:
 * the test itself on its run 1, then a line for each failure's bit. */
static int test_begun(uint8_t run) {
  return run == 1 && selftest_aborted() == 0;
}

static int failures_wanted(uint8_t run, uint16_t failure) {
  return selftest_may_report(run) != 0 && run == 1 && failure != 0 &&
         debug_is_enabled() != 0;
}

static void failure_report(uint16_t failure, uint16_t bit, const char* text) {
  selftest_report_fail(failure & bit, text, 0);
}

/* 0x5b28: test 3. */
void selftest_rom(uint8_t run) {
  if (test_begun(run)) {
    rom_test();
  }
  if (failures_wanted(run, rom_failure)) {
    failure_report(rom_failure, 1, "ROM: bank 1: U17");
    failure_report(rom_failure, 2, "ROM: bank 1: U2");
    failure_report(rom_failure, 4, "ROM: bank 2: U16");
    failure_report(rom_failure, 8, "ROM: bank 2: U1");
  }
}

/* 0x5dba: test 7. */
void selftest_qspi(uint8_t run) {
  if (test_begun(run)) {
    qspi_test();
  }
  if (failures_wanted(run, qspi_failure)) {
    failure_report(qspi_failure, FAILED_HEX_DAC, "QSPI: Hex DAC");
    failure_report(qspi_failure, FAILED_ADC, "QSPI: ADC");
    failure_report(qspi_failure, FAILED_FPGA_LOAD, "QSPI: FPGA");
  }
}

/* 0x5e4e: test 8. */
void selftest_fpga_count(uint8_t run) {
  if (test_begun(run)) {
    counter_selftest();
  }
  if (failures_wanted(run, counter_failure)) {
    failure_report(counter_failure, 1, "FPGA: count < minimum");
    failure_report(counter_failure, 2, "FPGA: count > maximum");
  }
}

/* 0x6048: test 12. */
void selftest_interpolator_only(uint8_t run) {
  if (run == 1) {
    interpolator_selftest();
  }
}

/* 0x59c0: the failures as one word's bits. */
void selftest_summary(void) {
  static const uint16_t* const FAILURES[] = {
      &cpu_failure,  &rom_failure,     &ram_failure,     &eeprom_failure,
      &uart_failure, &qspi_failure,    &counter_failure, &interpolator_failure,
      &gps_failure,  &supplies_failure};
  selftest_failures = 0;
  for (uint32_t i = 0; i < sizeof FAILURES / sizeof FAILURES[0]; i++) {
    if (*FAILURES[i] != 0) {
      selftest_failures |= SUMMARY_FIRST << i;
    }
  }
}

/* 0x5a42: test 0, every one of them: run 0 without counting for the
 * watchdog. */
void selftest_every(uint8_t run) {
  if (run == 0) {
    selftest_run_all();
    return;
  }
  selftest_run_all_counted();
  selftest_summary();
  if (selftest_aborted() == 0 && selftest_failures != 0 &&
      debug_is_enabled() != 0) {
    selftest_report_fail(selftest_failures, "ALL:", 0);
  }
}

/* 0x5a90: every test at start-up, then its table's again. */
void selftest_all(void) {
  selftest_abort = 0;
  selftest_run_all();
  watchdog_pll++;
  for (void (*const* test)(void) = selftest_table_functions; *test != 0;
       test++) {
    (*test)();
    watchdog_pll++;
  }
  selftest_summary();
}

/* 0x61ee */
void selftest_begin(void) { selftest_abort = 0; }

/* 0x6216: a test's two runs, 0 and 1. */
void selftest_execute(int8_t test) {
  watchdog_pll++;
  void (*run)(uint8_t run, uint8_t unused) = selftest_table[test];
  selftest_begin();
  run(0, 0);
  run(1, 0);
  selftest_end();
  watchdog_pll++;
}

/* 0x6320 */
void selftest_results_pass(void) {
  selftest_abort = 0;
  selftest_passed = 1;
  for (const selftest_result_line* line = selftest_result_lines;
       line->result != 0; line++) {
    *line->passed = 1;
  }
}

/* 0x65f4 */
void selftest_all_run(void) { selftest_all(); }

/* 0x65fc: a test by number, for the word run_diag, and what it found.
 * Its results and selftest_table's order do not agree for three: 9 runs
 * the GPS engine's and gives the interpolator's result, 10 runs the
 * supplies' and gives the engine's, and 11 runs the interpolator's and
 * gives the supplies'. */
void selftest_run(int32_t test) {
  selftest_known = 1;
  selftest_result_code = 0;
  selftest_result_data = 0;
  selftest_result_address = 0;
  switch ((uint8_t)test) {
    case 0:
      selftest_execute(0);
      selftest_result_code = selftest_failures;
      break;
    case 1:
      selftest_execute(1);
      selftest_result_code = 0;
      break;
    case 2:
      selftest_execute(2);
      selftest_result_code = cpu_failure;
      break;
    case 3:
      selftest_execute(3);
      selftest_result_code = rom_failure;
      break;
    case 4:
      selftest_execute(4);
      selftest_result_code = ram_failure;
      selftest_result_data = ram_failed_bits;
      selftest_result_address = ram_failed_address;
      break;
    case 5:
      selftest_execute(5);
      selftest_result_code = eeprom_failure;
      break;
    case 6:
      selftest_execute(6);
      selftest_result_code = uart_failure;
      break;
    case 7:
      selftest_execute(7);
      selftest_result_code = qspi_failure;
      break;
    case 8:
      selftest_execute(8);
      selftest_result_code = counter_failure;
      break;
    case 9:
      selftest_execute(9);
      selftest_result_code = interpolator_failure;
      break;
    case 10:
      selftest_execute(10);
      selftest_result_code = gps_failure;
      break;
    case 11:
      selftest_execute(11);
      selftest_result_code = supplies_failure;
      break;
    case 12:
      selftest_execute(12);
      selftest_result_code = interpolator_failure;
      selftest_result_data = interpolator_tries;
      break;
    case 13:
      selftest_execute(13);
      selftest_result_code = interpolator_failure;
      selftest_result_data = interpolator_low;
      selftest_result_address = interpolator_high;
      break;
    default:
      selftest_known = 0;
      break;
  }
}

/* 0x67bc: every lamp, none, then each alone, a third of a second each. */
void lamp_test(void) {
  output_latch = 0xff;
  psos_pause(LAMP_TICKS);
  output_latch = 0;
  psos_pause(LAMP_TICKS);
  for (uint16_t lamp = 1; lamp < 0x100; lamp <<= 1) {
    output_latch = lamp;
    psos_pause(LAMP_TICKS);
  }
  leds_update();
}

/* 0x58bc: RAM's address lines, by a word at 0x100000 and one at each
 * power of two above it. */
void ram_address_test(void) {
  volatile uint16_t* first = (volatile uint16_t*)RAM_BASE;
  volatile uint8_t* other = (volatile uint8_t*)RAM_BASE + 2;
  uint32_t failed = 0;
  for (uint32_t line = 2; line < RAM_END - RAM_BASE; line <<= 1) {
    volatile uint16_t* second = (volatile uint16_t*)other;
    uint16_t kept = *second;
    uint16_t first_kept = *first;
    *first = 0xaaaa;
    *second = 0x5555;
    if (*first == 0x5555) {
      ram_failure |= 2;
      failed |= line;
    }
    *first = first_kept;
    *second = kept;
    other += line;
  }
  ram_failed_address |= failed >> 1;
}

/* 0x6982: with interrupts held off; it does not look for an abort. */
void ram_pattern_test_locked(void) {
  uint16_t mask = set_interrupt_mask(INTERRUPTS_OFF);
  ram_address_test();
  set_interrupt_mask(mask);
}
