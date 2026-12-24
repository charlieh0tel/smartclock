/* The 58501A prototype's health monitors, 0xfcca, 0xfdbc to 0x1018c, the
 * lamps, 0x43048, and the average each reading's word prints, 0x90ba.  Five
 * of the eight steps read a supply or a sensor; the production images read
 * more, and report to a status model what these only log. */
#include "firmware.h"

/* hmon_supply_step's, each its monitor's place too. */
enum {
  STEP_TEMPERATURE = 0,
  STEP_PLUS_15V = 2,
  STEP_5V = 4,
  STEP_OVEN = 5,
  STEP_MINUS_15V = 6,
  STEPS = 8
};
enum { TOLERANCE_LIMIT = 5, EFC_CHECKS = 5 };
#define EFC_NEAR_LOW 52428.0f /* 5% and 95% of the DAC's range */
#define EFC_NEAR_HIGH 996132.0f
#define EFC_LIMIT 1048560.0f
enum { LAMP_LOCKED = 0x08 };

extern adc_monitor adc_monitors[STEPS];
extern uint8_t hmon_supply_step;
extern uint8_t efc_near_end_told, efc_near_end_checks;
extern volatile uint8_t output_latch;

extern float read_adc_temp(void), read_adc_5v(void), read_adc_oven(void),
    read_adc_p15v(void), read_adc_m15v(void);
extern float adc_average(adc_channel channel);
extern void monitor_average_add(adc_monitor* monitor, float reading);
extern uint8_t monitor_out_of_range(adc_monitor* monitor, float low, float high,
                                    uint8_t limit);
extern void task_debug_message(const char* text);

/* 0xfcca */
void adc_monitors_clear(void) {
  for (int32_t i = 0; i < STEPS; i++) {
    adc_monitors[i].valid = 0;
    adc_monitors[i].sample_index = 0;
    adc_monitors[i].out_of_range_count = 0;
    adc_monitors[i].out_of_tolerance = 0;
  }
  hmon_supply_step = 0;
}

/* A supply's reading: a run of five out of its limits is logged, and its
 * end is only a debug message. */
static void supply_check(adc_monitor* monitor, float reading, float low,
                         float high, adc_channel channel, const char* logged,
                         const char* told, const char* ended) {
  char text[80];
  monitor_average_add(monitor, reading);
  if (monitor_out_of_range(monitor, low, high, TOLERANCE_LIMIT) != 0) {
    if (monitor->out_of_tolerance == 0) {
      double average = adc_average(channel);
      log_write(logged, average);
      debug_sprintf(text, told, average);
      task_debug_message(text);
      monitor->out_of_tolerance = 1;
    }
  } else if (monitor->out_of_tolerance != 0) {
    task_debug_message(ended);
    monitor->out_of_tolerance = 0;
  }
}

/* 0xfdbc: one reading a call. */
void hmon_check_supplies(void) {
  adc_monitor* monitor = &adc_monitors[hmon_supply_step];
  switch (hmon_supply_step) {
    case STEP_TEMPERATURE:
      monitor_average_add(monitor, read_adc_temp());
      break;
    case STEP_5V:
      supply_check(monitor, read_adc_5v(), 4.5f, 5.5f, ADC_5V,
                   "5V is out of tolerance, value: %.2f",
                   "5V is out of tolerance, value: %.2f\r\n",
                   "5V is now within tolerance\r\n");
      break;
    case STEP_OVEN:
      monitor_average_add(monitor, read_adc_oven());
      break;
    case STEP_PLUS_15V:
      supply_check(monitor, read_adc_p15v(), 14.0f, 16.0f, ADC_PLUS_15V,
                   "15V is out of tolerance, value: %.2f",
                   "15V is out of tolerance, value: %.2f\r\n",
                   "15V is now within tolerance\r\n");
      break;
    case STEP_MINUS_15V:
      supply_check(monitor, read_adc_m15v(), -16.0f, -14.0f, ADC_MINUS_15V,
                   "-15V is out of tolerance, value: %.2f",
                   "-15V is out of tolerance, value: %.2f\r\n",
                   "-15V is now within tolerance\r\n");
      break;
  }
  if (++hmon_supply_step >= STEPS) {
    hmon_supply_step = 0;
  }
}

/* 0x10148 */
float efc_clamp(float efc) {
  if (0.0f > efc) {
    return 0.0f;
  }
  return efc > EFC_LIMIT ? EFC_LIMIT : efc;
}

/* 0x1017e */
void efc_monitor_clear(void) {
  efc_near_end_told = 0;
  efc_near_end_checks = 0;
}

/* 0x1018c: from the sixth check in a row near an end, a message.  Nothing
 * sets efc_near_end_told, so it comes at every check after. */
void hmon_check_efc(void) {
  if (loop.efc >= EFC_NEAR_LOW && loop.efc <= EFC_NEAR_HIGH) {
    efc_near_end_checks = 0;
    return;
  }
  if (++efc_near_end_checks > EFC_CHECKS) {
    efc_near_end_checks = EFC_CHECKS;
    if (efc_near_end_told == 0) {
      task_debug_message("EFC near end of range\r\n");
    }
  }
}

/* 0x43048: the lamps, by front's flags and the loop's stage. */
uint8_t leds_update(void) {
  uint8_t lamps = front.lamp_bit_0 != 0;
  if (front.lamp_active != 0) {
    lamps |= LAMP_LATCH_ACTIVE;
  }
  if (front.lamp_alarm != 0) {
    lamps |= LAMP_LATCH_ALARM;
  }
  if (loop.stage == LOOP_STARTUP || loop.stage == LOOP_NORMAL) {
    lamps |= LAMP_LOCKED;
  }
  output_latch = lamps;
  return lamps;
}

static void average_print(const char* format, adc_channel channel) {
  debug_printf(format, (double)adc_average(channel));
}

/* 0x90ba */
void diag_pr_adc_avg(void) {
  average_print("Temperature: %.2f\r\n", ADC_TEMPERATURE);
  average_print("5V: %.2f\r\n", ADC_5V);
  average_print("+15V: %.2f\r\n", ADC_PLUS_15V);
  average_print("-15V: %.2f\r\n", ADC_MINUS_15V);
  average_print("Oven: %.2f\r\n", ADC_OVEN);
  average_print("Double oven: %.2f\r\n", ADC_DOUBLE_OVEN);
}
