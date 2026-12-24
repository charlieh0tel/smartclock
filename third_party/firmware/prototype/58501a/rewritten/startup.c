/* The 58501A prototype's start-up, 0x1bb6 to 0x2120 and 0x102a0, and its
 * interrupts that are unlike the production images': the kernel's tick,
 * the 1PPS and the output compare that sends the time message. */
#include "firmware.h"

enum { PRIORITY_KLOK = 150, PRIORITY_SPOO = 50, PRIORITY_CONSOLE = 75 };
enum { PRIORITY_GPSM = 100, PRIORITY_HMON = 200, PRIORITY_PLLP = 175 };
enum { TASK_STACK = 0x400 };
enum { TASKS_NAMED = 7, HMON_TICKS = 10, SIGNAL_TICK = 1 };
/* The words' dictionary, and their console's device and stacks. */
enum { DICTIONARY_BYTES = 0x1000, STRING_DEVICE = 0x200 };
enum { CONSOLE_USER_STACK = 0x180, CONSOLE_STACK = 0x200 };
/* pSOS services that are called without their wrappers. */
enum { SERVICE_BROADCAST_X = 18, SERVICE_GET_TIME = 30, SERVICE_ADVANCE = 39 };
enum { RESET_TEXT = 80, FRAME_FORMAT = 0xf000 };
#define CLOCK_UNSET_DATE 0x07ca0101 /* 1994-01-01 */
enum { LEAP_SHORT = 59, LEAP_LONG = 61 };

extern uint8_t kernel_running, warm_started, tick_countdown;
extern uint8_t debug_enabled, psos_debug_enabled;
extern uint32_t dmes[TASKS_NAMED];
extern uint8_t port_settings[0x63];
extern const uint8_t port_settings_defaults[0x63];
extern const front_settings front_settings_defaults;
extern pps_exchange_message pps_message;
extern uint32_t pps_exchange;
extern char fatal_text[RESET_TEXT];
extern exception_note exception_last;
extern uint8_t watchdog_klok, watchdog_gps, watchdog_spoo;
extern uint16_t eeprom_failure;
extern uint32_t task_root, task_gpsm, task_hmon, task_pllp, console_task;

extern void eeprom_writing_clear(void), nv_restore(void);
extern void identification_load(void), lifetime_load(void);
extern void fpga_registers_init(void), clear_gps_debug(void);
extern void time_message_clear(void), selftest_results_pass(void);
extern void reset_record_count(void);
extern uint32_t reset_record_write(uint32_t date, uint32_t time, char* text);
extern char* strncpy(char* to, const char* from, uint32_t length);
extern void spoo_run(void (*task)(void), uint32_t priority, uint32_t a,
                     uint32_t b);
extern void scpi_task_create(void);
extern uint32_t psos_delete(uint32_t task);
extern uint32_t psos_create(const char* name, uint32_t group, uint32_t priority,
                            uint32_t user_stack, uint32_t stack, uint32_t mode,
                            uint32_t* task);
extern uint32_t psos_start(uint32_t task, void (*entry)(void));
extern uint32_t psos_create_x(const char* name, uint32_t limit, uint32_t flags,
                              uint32_t* exchange);
extern uint32_t psos_io_control(uint32_t device, void* arguments, uint32_t a);
extern uint32_t psos_my_pid(void);
extern uint32_t psos_announce_tick(void);
extern uint32_t psos_set_time(uint32_t date, uint32_t time, uint32_t ticks);
extern void psos_debug_output(uint8_t on);
extern void psos_call(void);
extern uint16_t enter_supervisor(void);
extern void periodic_interrupt_enable(uint8_t on);
extern int32_t log_init(void);
extern void eeprom_init(void), log_erase(void), log_clear(void),
    status_init(void);
extern void spoo_task_create(uint32_t priority);
extern void klok_task_create(uint32_t priority);
extern void gpsm_task(void), hmon_task(void), pllp_task(void);
extern void pforth_dictionary_init(uint32_t bytes);
extern void console_set_halt_hook(void (*hook)(void));
extern void pforth_define_word(const char* name, void (*word)(void), uint32_t a,
                               uint32_t b);
extern void diag_words_define(void);
extern void console_set_device(uint32_t device);
extern uint32_t console_task_create(uint32_t a, uint32_t b, uint32_t c,
                                    uint32_t priority);
extern void os_process_report(void), os_memory_report(void),
    task_stack_report(void);
extern uint32_t clock_leap_trap(uint32_t last_second);
extern void time_message_schedule(uint32_t date, uint32_t time);
extern void console_switches_poll(void);
extern void drtb_send_async(char* text, uint8_t length);

/* 0x8ac */
void clock_date_set(uint32_t date) {
  uint32_t time;
  psos_get_time(0, &time, 0);
  psos_set_time(date, time, 0);
}

/* 0x8f6: klok entries' routines, which make this the leap second's
 * minute.  Only the console's word leapsec queues them:
 * leap_event_schedule_gps (0x5f0), which would for the leap second
 * nv_settings holds, is called by nothing. */
void clock_leap_insert(void) {
  clock_leap_trap(LEAP_LONG);
  leap_done = 1;
}

/* 0x90c */
void clock_leap_delete(void) {
  clock_leap_trap(LEAP_SHORT);
  leap_done = 1;
}

/* 0x1bb6: before the kernel starts.  The loop's and the engine's state
 * are taken up again where the copy at the bottom of RAM is whole. */
void system_init(void) {
  kernel_running = 0;
  eeprom_writing_clear();
  tick_countdown = 0;
  boot_memcpy(port_settings, port_settings_defaults, sizeof port_settings);
  nv_restore();
  debug_enabled = nv_settings.debug;
  psos_debug_enabled = debug_enabled;
  identification_load();
  lifetime_load();
  fpga_registers_init();
  for (int8_t i = 0; i < TASKS_NAMED; i++) {
    dmes[i] = 1;
  }
  uint8_t checksum = record_checksum(&warm, WARM_START_BYTES);
  if (checksum == warm.checksum &&
      (uint8_t)~checksum == warm.checksum_complement) {
    boot_memcpy(&front, &warm.front, sizeof front);
    const uint32_t* from = (const uint32_t*)&warm.gps;
    uint32_t* to = (uint32_t*)&gps;
    for (uint32_t i = 0; i < sizeof gps / sizeof *to; i++) {
      to[i] = from[i];
    }
    from = (const uint32_t*)&warm.loop;
    to = (uint32_t*)&loop;
    for (uint32_t i = 0; i < sizeof loop / sizeof *to; i++) {
      to[i] = from[i];
    }
    warm_started = 1;
  } else {
    boot_memcpy(&front, &front_settings_defaults, sizeof front);
    clear_gps_debug();
    pll_init();
    warm_started = 0;
  }
  log_reset_cause();
  time_message_clear();
  selftest_results_pass();
}

/* 0x1ec2: the word halt goes back to SCPI. */
void console_halt_hook(void) {
  spoo_run(scpi_task_create, PRIORITY_CONSOLE, 0, 0);
  psos_delete(0);
}

/* 0x1ee4: the pForth console, its first line "1 efc_output". */
void console_init(void) {
  pforth_dictionary_init(DICTIONARY_BYTES);
  console_set_halt_hook(console_halt_hook);
  pforth_define_word("ps", os_process_report, 0, 0);
  pforth_define_word("mem_rep", os_memory_report, 0, 0);
  pforth_define_word("s_rep", task_stack_report, 0, 0);
  diag_words_define();
  psos_io_control(STRING_DEVICE, "1 efc_output", 0);
  console_set_device(STRING_DEVICE);
  console_task = console_task_create(CONSOLE_STACK, CONSOLE_STACK,
                                     CONSOLE_USER_STACK, PRIORITY_CONSOLE);
}

/* 0x1f7c: the kernel's first task, which then only fills the time no
 * other wants. */
void root_task(void) {
  psos_debug_output(psos_debug_enabled);
  task_root = psos_my_pid();
  uint16_t sr = enter_supervisor();
  periodic_interrupt_enable(1);
  __asm__ volatile("move.w %0,%%sr" : : "d"(sr));
  kernel_running = 1;
  eeprom_init();
  log_init();
  if (eeprom_failure != 0) {
    log_erase();
    log_clear();
  }
  status_init();
  psos_create_x("gpsx", 0, 0, &gpsx_exchange);
  psos_create_x("plla", 0, 0, &plla_exchange);
  psos_create_x("pllc", 0, 0, &pllc_exchange);
  psos_create("gpsm", 0, PRIORITY_GPSM, 0, TASK_STACK, 0, &task_gpsm);
  psos_create("hmon", 0, PRIORITY_HMON, 0, TASK_STACK, 0, &task_hmon);
  psos_create("pllp", 0, PRIORITY_PLLP, 0, TASK_STACK, 0, &task_pllp);
  spoo_task_create(PRIORITY_SPOO);
  klok_task_create(PRIORITY_KLOK);
  if (nv_settings.console != 0) {
    console_init();
  } else {
    spoo_run(scpi_task_create, PRIORITY_CONSOLE, 0, 0);
  }
  psos_start(task_gpsm, gpsm_task);
  psos_start(task_hmon, hmon_task);
  psos_start(task_pllp, pllp_task);
  for (;;) {
  }
}

/* 0x102a0: a reset record of what stopped the firmware, if it left word:
 * an exception, a message or hmon_task's watchdog.  Its date is the last
 * second's before the reset. */
void log_reset_cause(void) {
  char text[RESET_TEXT];
  uint32_t date, time;
  reset_record_count();
  if (pps_last.error != 0) {
    date = CLOCK_UNSET_DATE;
    time = 0;
  } else {
    date = pps_last.date;
    time = pps_last.time & 0xffffff;
  }
  text[0] = 0;
  if (exception_last.set != 0) {
    if ((exception_last.frame_vector & FRAME_FORMAT) != 0) {
      sprintf(text,
              "Exception: %s, vector %04X, PC = %08X, SR = %04X, addr = %08X",
              exception_last.task, exception_last.frame_vector,
              exception_last.pc, exception_last.sr, exception_last.address);
    } else {
      sprintf(text, "Exception: %s, vector %04X, PC = %08X, SR = %04X",
              exception_last.task, exception_last.frame_vector,
              exception_last.pc, exception_last.sr);
    }
  } else if (fatal_text[0] != 0) {
    strncpy(text, fatal_text, RESET_TEXT);
    fatal_text[RESET_TEXT - 1] = 0;
  } else if (watchdog_margin == 0) {
    /* "$1d" is the image's: pll's place prints the spooler's count */
    sprintf(text, "Watchdog timeout: clk %1d gps %4d mon %4d pll $1d spl %1d",
            watchdog_klok, watchdog_gps, watchdog_hmon, watchdog_pll,
            watchdog_spoo);
  }
  if (text[0] != 0) {
    reset_record_write(date, time, text);
  }
  exception_last.set = 0;
  fatal_text[0] = 0;
}

/* A kernel service by number, D7, and its first registers. */
static uint32_t kernel_call(uint32_t service, uint32_t* d0, uint32_t* d1,
                            void* a0, const void* a1) {
  register uint32_t d7 __asm__("d7") = service;
  register uint32_t first __asm__("d0") = *d0;
  register uint32_t second __asm__("d1") = *d1;
  register void* to __asm__("a0") = a0;
  register const void* from __asm__("a1") = a1;
  __asm__ volatile("jsr psos_call"
                   : "+d"(d7), "+d"(first), "+d"(second), "+a"(to), "+a"(from)
                   :
                   : "d2", "memory", "cc");
  *d0 = first;
  *d1 = second;
  return d7;
}

/* 0x1d3a: input capture 1.  The pulse, not the tick, counts the kernel's
 * seconds: service 39 moves its clock on, 59, 60 or 61 seconds to the
 * minute.  Then the time message, and the tasks that wait for the pulse. */
void pps_interrupt(void) {
  uint32_t date = 0, time = 0;
  gpt.tflg &= ~TFLG_ICF1;
  kernel_call(SERVICE_ADVANCE, &date, &time, 0, 0);
  uint8_t error = kernel_call(SERVICE_GET_TIME, &date, &time, 0, 0);
  pps_message.gps_time = time;
  pps_message.gps_date = date;
  pps_last.time = time;
  pps_last.date = date;
  pps_last.error = error;
  time_message_schedule(date, time);
  if (pps_exchange != 0) {
    uint32_t first = pps_exchange & 0xffffff00;
    kernel_call(SERVICE_BROADCAST_X, &first, &time, (void*)pps_exchange,
                &pps_message);
  }
  __asm__ volatile("trap #5");
}

/* 0x1808: the periodic interrupt. */
void primary_user_66(void) {
  psos_announce_tick();
  if (tick_countdown == 0) {
    psos_signal_v(task_hmon, SIGNAL_TICK);
    tick_countdown = HMON_TICKS;
  }
  tick_countdown--;
  console_switches_poll();
  __asm__ volatile("trap #5");
}

/* 0x2504: output compare 3, for the time message's place in the second,
 * after as many wraps of the counter as it waits. */
void __attribute__((interrupt_handler)) primary_user_86(void) {
  if (timecode_compare_wraps != 0) {
    timecode_compare_wraps--;
    gpt.tflg &= ~TFLG_OCF3;
    return;
  }
  if (time_message_length != 0) {
    drtb_send_async(time_message, time_message_length);
  }
  gpt.tflg &= ~TFLG_OCF3;
  gpt.tmsk &= ~TMSK_OCI3;
}
