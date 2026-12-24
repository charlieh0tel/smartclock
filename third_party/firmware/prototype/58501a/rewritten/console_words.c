/* The 58501A prototype's own diagnostic words, 0x9178 to 0x9c96, and
 * those that differ from the production images'.  Each takes the data
 * stack's longs. */
#include "firmware.h"

/* gps_command's codes, which gps_command_send turns into requests. */
enum {
  COMMAND_PRINT_SURVEY = 20,
  COMMAND_AVERAGE = 21,
  COMMAND_CLEAR_AVERAGE = 22,
  COMMAND_CLEAR_AND_AVERAGE = 23
};

enum { EVENT_LEAP = 1, LEAP_SHORT = 59 };

enum { TASKS_FLAGGED = 7 };

extern int32_t gps_command_argument; /* 0x1014f4 */
extern uint32_t dmes[];
extern uint8_t debug_enabled;
extern klok_entry* clk_do(klok_entry* entry);
extern void clock_leap_insert(void), clock_leap_delete(void);
extern int printf(const char* format, ...);
extern uint32_t console_write(const char* text);
extern uint32_t psos_set_time(uint32_t date, uint32_t time, uint32_t ticks);
extern void gps_print_process_monitor(void);
extern void gps_counts_clear(void);
extern void log_erase(void);
extern void log_clear(void);
extern int32_t log_read(int32_t entry, char* text, char* when);
extern int32_t log_entry_total(uint8_t* full);

/* 0x9178: pllp_task runs self-test number test in LOOP_DIAGNOSTIC. */
void diag_run_diag(int32_t test) { selftest_requested = test; }

/* 0x91ec */
void diag_prog_freq_out(int32_t frequency) {
  if (frequency == 100 || frequency == 300 || frequency == 600) {
    output_frequency_requested = frequency;
  }
}

/* 0x920e: microseconds. */
void diag_delay_freq_out(int32_t delay) {
  if (delay > 127) {
    output_delay_wanted = 127;
  } else if (delay < -127) {
    output_delay_wanted = -127;
  } else {
    output_delay_wanted = delay;
  }
  output_delay_requested = 1;
}

/* 0x923c: 1 has the loop keep readings over 1 us from its filtered
 * interval. */
void diag_johann(int32_t keep) { interval_keep_outliers = keep; }

/* 0x9248: the kernel's clock, month and day first. */
void diag_get_t(void) {
  struct {
    uint16_t year;
    uint8_t month, day;
  } date;
  time_of_day time;
  uint16_t ticks;
  psos_get_time((uint32_t*)&date, (uint32_t*)&time, &ticks);
  printf("%02d/%02d/%04d\t%2d:%2d:%2d.%4X\r\n", date.month, date.day, date.year,
         time.hour, time.minute, time.second, ticks);
}

/* 0x92aa */
void diag_set_t(uint32_t date, uint32_t time, uint32_t ticks) {
  psos_set_time(date, time, ticks);
}

/* 0x934a */
void diag_clr_and_start_avg(void) { gps_command = COMMAND_CLEAR_AND_AVERAGE; }

/* 0x9354 */
void diag_clr_avg(void) { gps_command = COMMAND_CLEAR_AVERAGE; }

/* 0x94b8 */
void diag_pr_gps_survey(void) { gps_command = COMMAND_PRINT_SURVEY; }

/* 0x94c2 */
void diag_pr_gps_debug(void) { gps_print_process_monitor(); }

/* 0x94ca */
void diag_clr_gps_debug(void) { gps_counts_clear(); }

/* 0x9526: pllp_task leaves position hold for a survey, if it was held. */
void diag_start_survey(void) { survey_requested = 1; }

/* 0x9530: saves position hold on or off; the engine hears of it at the
 * next start. */
void diag_vt_pos_hold(int32_t hold) {
  nv_settings.position_hold = hold;
  nv_save();
}

/* 0x9542: has the loop print each update; console_init runs "1
 * efc_output". */
void diag_efc_output(int32_t print) { loop_print = print; }

/* 0x9a22 */
void diag_log_clear(void) { log_erase(); }

/* 0x9a2a */
void diag_log_rd(int32_t entry) {
  char text[80], when[80];
  log_read(entry, text, when);
  printf("%s\r\n", when);
  printf("%s\r\n", text);
}

/* 0x9a7c */
int32_t diag_log_get_count(void) {
  uint8_t full;
  int32_t count = log_entry_total(&full);
  if (full != 0) {
    console_write("log is full\r\n");
  }
  return count;
}

/* 0x9aac: the reset records'. */
void diag_sh_log_clear(void) { log_clear(); }

/* 0x9bc0 */
void diag_debug_out(int32_t on) { debug_enabled = on != 0; }

/* 0x9c96: has the kernel's clock make a minute of today 59 or 61 seconds
 * long; time, packed, is when to tell it, before that minute's end. */
void diag_leapsec(int32_t last_second, uint32_t time) {
  klok_entry event = {.event_class = EVENT_LEAP};
  event.date = pps_last.date;
  event.time = time;
  event.function =
      (spoo_function*)(last_second == LEAP_SHORT ? clock_leap_delete
                                                 : clock_leap_insert);
  debug_printf("ep: %08X\r\n", (uint32_t)clk_do(&event));
}

/* 0x9310: the position's average, on or off. */
void diag_avg(int32_t on) {
  gps_command_argument = on;
  gps_command = COMMAND_AVERAGE;
}

/* 0x9b82: every task's debug messages, on or off. */
void diag_dmes_all(int32_t on) {
  for (int8_t i = 0; i < TASKS_FLAGGED; i++) {
    dmes[i] = on;
  }
}
