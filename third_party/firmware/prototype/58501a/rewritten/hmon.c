/* The 58501A prototype's health monitor task, 0x103e6. */
#include "firmware.h"

enum {
  TICK_SIGNAL = 1,
  SUPPLIES_PASSES = 10,
  WATCHDOG_PASSES = 112,
  WATCHDOG_MARGIN = 8,
  OUTPUT_BIT = 4
};

/* The periodic interrupt signals it each tenth tick (0x1808); every
 * pass dithers the EFC DAC.  An output bit of the DUART goes up and down
 * with each watchdog report. */
void hmon_task(void) {
  uint8_t raised = 0;
  uint16_t passes = 0;
  int8_t supplies = 0;
  watchdog_margin = WATCHDOG_MARGIN;
  adc_monitors_clear();
  efc_monitor_clear();
  psos_get_v(TICK_SIGNAL, 0, 0);
  for (;;) {
    uint8_t error = psos_wait_v(TICK_SIGNAL, 0, 0, 0);
    efc_write_dithered();
    if (error == 0) {
      watchdog_hmon++;
    }
    if (++passes >= WATCHDOG_PASSES) {
      watchdog_report();
      passes = 0;
      raised = !raised;
      if (raised) {
        duart_output_bit_set(OUTPUT_BIT, 0);
      } else {
        duart_output_bit_set(0, OUTPUT_BIT);
      }
    }
    if (supplies == 0) {
      hmon_check_supplies();
      supplies = SUPPLIES_PASSES;
    }
    supplies--;
  }
}
