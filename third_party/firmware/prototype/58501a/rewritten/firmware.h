/* What the 58501A prototype's hand-written C shares: the image's globals
 * and the routines it calls that are not written here, each at its own
 * address (tools/check_c.py links them there).  A routine's address is
 * in analysis/names.tsv. */
#ifndef FIRMWARE_58501A_H
#define FIRMWARE_58501A_H

#include "../../frozen/rewritten/z3801a-3543/types/smartclock.h"
#include "../../frozen/include/mc68331.h"
#include "../../frozen/include/mc68681.h"
#include "types/smartclock_58501a.h"
/* the registers' headers leave it at 1, which would put locals at odd
 * addresses */
#pragma pack()

/* A stage's or a step's result. */
enum { STAGE_RUNNING = 0, STAGE_DONE = 1, STAGE_FAILED = 2 };
/* interval_next_reading's first argument. */
enum { READING_CALIBRATED = 0, READING_PLAIN = 1, READING_SYNC = 2 };
/* What the loop's task waits for from the GPS engine, gps_ack_awaited. */
enum { ACK_NONE = 0, ACK_SETUP = 1, ACK_CONSOLE = 2, ACK_SEQUENCE = 3 };
/* gps_message.sender. */
enum { SENDER_SETTINGS = 1, SENDER_LOOP = 2 };
/* The signal the SCPI task waits on for a setting's answer. */
enum { SIGNAL_SETTING_DONE = 0x20 };
enum { WARM_START_BYTES = 0x516 };

/* A request to the settings' server on pllc_exchange: the kernel's six
 * longs. */
typedef struct __attribute__((packed)) settings_request {
  uint32_t kernel[2];
  uint8_t* setting; /* its descriptor, in ROM */
  int8_t index;     /* +0x0c */
  int8_t source;    /* +0x0d: always 0 */
  uint8_t form;     /* +0x0e: 1, a number */
  int8_t choice;    /* +0x0f: a choice's new value */
  uint32_t integer; /* +0x10 */
  uint32_t real;    /* +0x14: a float's bits */
} settings_request;

extern loop_state loop;
extern front_settings front;
extern nv_settings_58501a nv_settings;
extern unit_identification unit;
extern warm_start warm;
extern gps_task_counts gps_counts;
extern uint32_t holdover_uncertainty;
extern uint8_t loop_print;
extern uint8_t interval_keep_outliers;
extern float loop_phase_offset;
extern interval_reading_fields interval;
extern counter_configuration_58501a counter_configuration;
extern uint8_t fconf_regs[4];
extern interpolator_calibration_58501a interpolator_calibration_state;
extern uint8_t counter_enabled;

extern uint8_t* settings_current;
extern uint32_t settings_error;
extern uint8_t settings_awaiting_gps;
extern uint32_t settings_gps_arguments[4];
extern uint8_t settings_request_outstanding;
extern uint32_t gpsx_exchange;
extern uint32_t plla_exchange;
extern uint32_t pllc_exchange;
extern uint32_t task_scpi;
extern uint8_t gps_ack_awaited;
extern int8_t gps_ack_code;
extern uint8_t gps_ack_ready;
extern uint16_t output_frequency_requested;
extern uint8_t output_delay_requested;
extern int8_t output_delay_wanted;
extern uint8_t survey_requested;
extern uint8_t survey_start_requested;
extern uint8_t survey_stop_requested;
extern uint8_t loop_restart_requested;
extern uint8_t leap_done;
extern uint32_t loop_flag_1014ea;
extern int32_t selftest_requested;
extern uint8_t gps_command;
extern uint8_t watchdog_pll;
extern uint8_t watchdog_hmon;
extern uint16_t watchdog_margin;
extern uint32_t loop_message_error;     /* 0x10150e: the exchanges' last */
extern uint32_t loop_messages_sent;     /* 0x101512 */
extern uint32_t loop_messages_received; /* 0x101516 */
extern uint32_t loop_messages_unknown;  /* 0x10151a: from no sender known */
extern uint32_t loop_messages_unasked;  /* 0x10151e */
extern uint32_t loop_messages_failed;   /* 0x101522 */
extern gps_state_58501a gps;
extern last_second pps_last;
extern char time_message[20];
extern uint8_t time_message_length;
extern int16_t timecode_compare_wraps;
extern duartb_applied_settings duartb_applied;
extern volatile gpt_registers gpt;

extern uint32_t psos_send_x(uint32_t exchange, void* message);
extern uint32_t psos_request_x(uint32_t exchange, void* message,
                               uint32_t no_wait, uint32_t timeout);
extern uint32_t psos_signal_v(uint32_t task, uint32_t signals);
extern uint32_t psos_wait_v(uint32_t signals, uint32_t a, uint32_t b,
                            uint32_t* c);
extern uint32_t psos_get_v(uint32_t signals, uint32_t a, uint32_t* b);
extern uint32_t psos_pause(uint32_t ticks);
extern uint32_t trap_never(void);
extern void fatal_error(const char* message);
extern uint16_t record_checksum(const void* record, uint16_t length);
extern void pll_init(void);
void log_reset_cause(void);
extern void selftest_print_failures(void);
extern uint8_t gps_diag_sequence(uint8_t again);
extern void gps_init_sequence(void);
extern void gps_command_send(void);
extern uint8_t leds_update(void);
extern void efc_write_dithered(void);
extern void watchdog_report(void);
extern void hmon_check_supplies(void);
extern void adc_monitors_clear(void);
extern void efc_monitor_clear(void);
extern void duart_output_bit_set(uint16_t clear, uint16_t set);
extern uint8_t eeprom_write(void* to, const void* from, uint32_t length);
extern void* boot_memcpy(void* to, const void* from, uint32_t length);
extern void* memset(void* to, int32_t value, uint32_t length);
extern int sprintf(char* output, const char* format, ...);
extern int vsprintf(char* output, const char* format, __builtin_va_list list);
extern uint32_t oncore_date_pack(uint32_t date_fields);
extern void clock_set(uint32_t time, uint32_t date);
extern uint32_t psos_get_time(uint32_t* date, uint32_t* time, uint16_t* ticks);
extern void task_dmessage(const char* text);
extern int debug_sprintf(char* output, const char* format, ...);
extern int debug_printf(const char* format, ...);
extern int32_t log_write(const char* format, ...);
extern uint8_t log_append(const char* format, int32_t first, int32_t second);
extern float float_absolute_on_stack(float value);
extern float efc_clamp(float efc);
extern void counter_reset(void);
extern uint8_t oven_warmed_up(void);
extern uint8_t gps_leap_sequence(int8_t* step);
extern uint8_t nv_save(void);
extern void fpga_write(uint8_t reg, uint8_t value);

/* loop.c */
void loop_drift_update(void);
uint8_t loop_normal(uint8_t again);
uint8_t loop_startup(uint8_t again);
uint8_t loop_holdover(uint8_t again);
uint8_t loop_holdover_recovery(uint8_t again);
uint8_t loop_powerup(uint8_t again);
uint8_t loop_powerup_recovery(uint8_t again);
/* frequency.c */
uint8_t sync_perform(float interval);
uint8_t interval_next_reading(uint8_t how, float* reading);
void interval_rearm(uint8_t how);
uint8_t coarse(void);
uint8_t fine(void);
/* counter.c */
uint8_t fpga_select_read(uint8_t select);
uint8_t fpga_read_seconds(void);
void counter_init(void);
void counter_calibrate(interval_reading_fields* reading,
                       counter_configuration_58501a* configuration);
void counter_arm(interval_reading_fields* reading,
                 counter_configuration_58501a* configuration);
void counter_read(interval_reading_fields* reading,
                  counter_configuration_58501a* configuration);
/* sequences.c */
uint8_t gpsx_send(int8_t code, uint8_t query, int32_t* arguments,
                  uint8_t awaited);
/* output.c */
void output_frequency_write(int8_t frequency);
void output_delay_write(int8_t delay);
void output_frequency_changed(void);
void output_delay_changed(void);
void output_frequency_command(void);
/* settings.c */
void settings_send_to_gps(int8_t code);
void settings_serve(uint8_t* awaiting_gps);
/* pllp.c */
void leap_done_save(void);

/* The status register, with the interrupt mask raised by level's bits;
 * interrupts_restore puts it back. */
#define interrupts_raise(level)                      \
  ({                                                 \
    uint16_t before_;                                \
    __asm__ volatile("move.w %%sr,%0\n\tori %1,%%sr" \
                     : "=d"(before_)                 \
                     : "i"(level)                    \
                     : "memory");                    \
    before_;                                         \
  })

static inline void interrupts_restore(uint16_t before) {
  __asm__ volatile("move.w %0,%%sr" : : "d"(before) : "memory");
}

/* The engine's date and time, its status's first two longs. */
static inline void clock_set_from_gps(void) {
  const uint32_t* status = (const uint32_t*)&gps.status;
  clock_set(status[1], oncore_date_pack(status[0]));
}
#endif
