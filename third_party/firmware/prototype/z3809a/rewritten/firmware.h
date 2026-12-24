/* What the loop's, the receiver's and the screen's files share: the
 * image's globals and the routines they call, under the names
 * analysis/names.tsv gives them.  The records are smartclock.h's, which
 * build.py makes of the Z3801A 3543's and types/records.h.  Floating
 * arithmetic is C's own here; check_modules.py has the compiler's calls for
 * it run the image's routines. */

#ifndef FIRMWARE_H
#define FIRMWARE_H

#include <stdbool.h>
#include <stddef.h>

#include "smartclock.h"

/* smartclock.h leaves its records packed; these files' own are not. */
#pragma pack()

/* The state the files read and write. */
extern gps_state gps;
extern pll_state pll;
extern nv_settings_fields nv_settings;
extern lifetime_state lifetime;
extern preserved_region_fields preserved_region;
extern uint8_t retained_block[0x19];
extern efc_gain_values efc_gains;
extern holdover_steering_state holdover_steering;
extern loop_steering_state loop_steering;
extern interval_reading_fields interval_reading;
extern gps_command_mailbox gps_command;
extern gps_statistics gps_counts;
extern float scpi_value_DIAGnostic_ROSCillator_TCOefficient;
extern float max_loop_time;
extern float ti_setpoint;
extern float interval_mean;
extern uint8_t interval_mean_flag;
extern uint8_t interval_tick_wait;
extern float fine_readings[50];
extern float fine_sum_i;
extern float fine_sum_i_squared;
extern float fine_sum_ti;
extern float fine_sum_i_ti;
extern float fine_y0;
extern float fine_x0;
extern uint8_t first_satellite_logged;
extern uint8_t gps_reference_good;
extern uint8_t gps_pps_dead;
extern uint8_t internal_pps_dead;
extern uint8_t outer_oven_enabled;
extern uint8_t clock_gps_mismatch;
extern uint8_t holdover_duration_exceeded;
extern uint8_t holdover_recovery_auto;
extern uint8_t debug_enabled;
extern uint8_t pll_debug_enabled;
extern int32_t pll_lock;
extern uint8_t watchdog_pll;
extern uint8_t pll_unread_flag_1;
extern uint8_t pll_unread_flag_2;
extern uint8_t pll_restart_requested;
extern uint8_t pll_scpi_reply_pending;
extern uint8_t pll_scpi_signal_delay;
extern uint16_t gps_ack_wait_count;
extern int8_t gps_ack_code;
extern uint8_t gps_ack_ready;
extern gps_ack_awaited_kind gps_ack_awaited;
extern uint8_t gps_ack_abandoned;
extern uint8_t douglas_start_requested;
extern uint8_t douglas_stop_requested;
extern uint8_t douglas_finish_requested;
extern request_source douglas_finish_nv_argument;
extern uint8_t selftest_requested;
extern uint8_t leap_recheck_requested;
extern uint8_t clock_change_applied;
extern uint8_t clock_change_armed;
extern uint8_t restart_reference_seconds;
extern uint32_t restart_reference_uptime;
extern uint32_t gpsx_sent_count;
extern uint32_t plla_received_count;
extern uint32_t plla_unknown_count;
extern uint32_t plla_unexpected_count;
extern uint32_t plla_failed_count;
extern uint32_t plla_exchange;
/* GPT port GP's data, whose bit 5 enables the outer oven. */
extern volatile uint8_t gpt_portgp;

/* The kernel and the library. */
uint16_t set_interrupt_mask(uint16_t mask);
uint32_t psos_request_x(uint32_t exchange, void* message, uint32_t no_wait,
                        uint32_t ticks);
void psos_pause(uint32_t ticks);
void* memset(void* target, int value, size_t size);
void* memcpy(void* target, const void* source, size_t size);
double log(double x);
void debug_sprintf(char* text, const char* format, ...);
void task_dmessage(const char* text);
uint16_t record_checksum(const void* record, int16_t size);

/* The clock. */
uint32_t get_uptime(void);
uint32_t get_gps_time(void);
bool get_date_time(uint32_t* date, time_of_day* time);
bool get_gps_datetime(uint32_t* date, time_of_day* time);
void clock_set(time_of_day time, uint32_t date);
uint32_t oncore_date_pack(oncore_date_fields date);
uint8_t leap_second_near(void);
uint8_t get_gps_utc_offset(int16_t* offset);
void set_gps_utc_offset(int16_t offset);
int32_t date_to_mjd(oncore_date_fields date);
int32_t date_to_days(uint32_t date);
int32_t hms_to_seconds(time_of_day time);
int32_t time_to_seconds(time_of_day time);

/* Events, settings and lamps. */
void status_happening(status_condition_code condition);
int32_t log_event(log_event_code event);
void nv_save(request_source source);
void pwma_force_level(uint8_t level);
void input_capture_2_enable(void);
void gps_fault_update(uint8_t failed);

/* The readings and the loop's own. */
float adc_average(uint8_t channel);
bool oven_warmed_up(void);
float efc_clamp(float efc);
void efc_gain_set(float gain);
uint8_t interval_next_reading(interval_arm_mode arm_mode, float* reading);
void interval_wait_reading(void);
void interval_rearm(interval_arm_mode arm_mode);
void sync_request(uint8_t mode, int32_t steps);
void counter_init(void);
void counter_reset(void);
uint8_t fpga_read_seconds(void);
uint8_t fine_sync_adjust(float ti);
pll_stage_result coarse(void);
pll_stage_result pll_reference_check(bool same_stage);
void pll_restart(void);
void selftest_print_failure(bool system_preset);
void pllp_start_nothing_a(void);
void pllp_start_nothing_b(void);
void pll_scpi_receive(void);
bool gps_diag_sequence(bool same_stage);
void gps_init_sequence(void);
void gps_leap_sequence(void);
void gps_command_send(void);
uint8_t gps_ack_received(void);
uint8_t gpsx_send(int16_t code, gps_argument_mode argument_mode,
                  int32_t* arguments, gps_ack_awaited_kind ack_awaited);
bool satellites_in_use(uint8_t* count, uint8_t* pseudolite_count, uint32_t* set,
                       uint8_t* pseudolite_set);

/* The status screen's own. */
typedef uint32_t write_text(const char* text);
typedef int print_text(const char* format, ...);
char* strcat(char* text, const char* more);
int sprintf(char* text, const char* format, ...);
int16_t tfom_code(float tfom);
void format_si(double value, int8_t resolution, uint8_t digits,
               const char* unit, char* text);
void format_duration_short(uint32_t seconds, char* text);
void format_satellite_number(uint8_t satellite, char* text);
void format_level(int16_t level, char* text);
void format_satellite_cell(satellite_cell cell, char* text);
bool mark_flag(uint8_t flag, char* text);
void status_screen_mode_suffix(status_screen_line line,
                               const status_snapshot_record* snapshot,
                               char* text);
void status_screen_time(const status_snapshot_record* snapshot, char* line);
void status_screen_position(uint8_t row, const status_snapshot_record* snapshot,
                            char* line);
void status_screen_height(const status_snapshot_record* snapshot, char* line);
uint8_t bit_is_set(int16_t value, int16_t bit);
uint8_t bits_1_to_3_any(int16_t value, int16_t bit);
uint8_t bits_4_5_any(int16_t value, int16_t bit);
uint8_t bits_6_7_any(int16_t value, int16_t bit);
uint8_t bits_8_9_any(int16_t value, int16_t bit);
pll_screen_mode pll_mode(void);
pll_powerup_suffix pll_powerup_suffix_index(void);
pll_recovery_suffix recovery_suffix_index(void);
bool get_ffom(uint8_t* ffom);
bool kenneth_present_get(float* value, int8_t* resolution);
bool kenneth_predicted_get(float* value, int8_t* resolution, uint8_t* holding);
uint8_t holdover_waiting_reason(void);
uint16_t status_hardware_condition(void);
void utc_to_local(uint32_t* date, time_of_day* time);
void satellite_sets_build(const oncore_channel_status* channels,
                          satellite_sets* sets);
void satellite_status_list(uint8_t tracked, uint8_t entries,
                           const satellite_sets* sets,
                           const oncore_channel_status* channels,
                           const uint8_t* visibility,
                           satellite_list_entry* list, uint8_t* count);

/* The receiver's. */
extern uint8_t gps_commands_blocked;
extern int8_t status_screen_print_interval;
extern uint8_t gps_status_fresh;
extern uint8_t gps_status_print_interval;
extern uint8_t gps_status_print_count;
extern gps_reference_override reference_valid_override_request;
extern gps_request_result command_monitor_result;
extern gps_request_result status_monitor_result;
extern gps_script_step* command_monitor_queries[];
extern uint8_t oncore_status_field_codes[];
uint8_t channel_position_satellite(uint8_t channel);
bool uptime_elapsed(uint32_t* start, uint32_t* elapsed);
uint8_t gps_status_alternate(void);
uint8_t gps_request_post(gps_request_sender sender, int16_t code,
                         int32_t* arguments, uint8_t sent);
uint8_t* oncore_decode_fields(uint8_t* source, void* target, uint8_t* codes);
void running_average_update(int32_t value, double* average, uint32_t count);
void gps_debug_status(void);

/* The settings server's and the calendar's. */
extern uint8_t led_alarm;
extern volatile uint8_t output_latch;
extern void* pll_scpi_param;
extern int8_t pll_scpi_setting;
extern request_source pll_scpi_source;
extern uint32_t pll_scpi_waiting_task;
extern uint32_t pll_scpi_validated[4];
extern uint32_t pll_scpi_gps_arguments[4];
extern log_event_code douglas_log_event;
extern uint32_t gpsx_exchange;
uint32_t psos_send_x(uint32_t exchange, void* message);
uint32_t psos_signal_v(uint32_t task, uint32_t events);
void get_setup_vars(pllc_request* request);
void validate_or_doaction(uint8_t* needs_loop, uint8_t* reply_pending);
uint8_t pll_scpi_needs_loop(void);
void finish_scpi_cmd(void);
uint32_t status_preset_register(uint8_t mask, request_source source,
                                int16_t index, uint16_t value);
void questionable_user_done(void);
time_of_day seconds_to_hms(int32_t seconds);
void datetime_add(const packed_datetime* added, packed_datetime* to);
void datetime_subtract(const packed_datetime* taken, packed_datetime* from);

/* screen.c's. */
void status_snapshot(status_snapshot_record* snapshot);
void status_screen_sync(const status_snapshot_record* snapshot, char* line);
void status_screen_tfom(uint8_t row, const status_snapshot_record* snapshot,
                        char* line);
void status_screen(const status_snapshot_record* snapshot, bool clear,
                   write_text* write, print_text* print);

/* receiver.c's. */
void gps_receiver_status_reset(void);
void gps_receiver_status_update(uint8_t alternate_status,
                                gps_receiver_number receiver);
uint8_t* oncore_position_message(uint8_t* source, oncore_status_fields* target);
void command_monitor_init(void);
void command_monitor(void);

/* settings_server.c's. */
uint32_t pll_scpi_send_to_loop(gps_request_sender sender);
void pll_scpi_command(pllc_request* request, uint8_t* reply_pending);
void pll_scpi_complete(uint32_t* unexpected);
void status_enable_restore(int32_t index, int32_t source);
void status_ptr_restore(int32_t index, int32_t source);
void status_ntr_restore(int32_t index, int32_t source);
void status_preset_done(int32_t form, int32_t source);
void leds_update(void);
void utc_to_gps(uint32_t* date, time_of_day* time);
void gps_to_utc(uint32_t* date, time_of_day* time);

/* loop.c's. */
void enter_holdover(void);
pll_stage_result holdover(bool same_stage);
uint8_t clock_check_against_gps(void);
pll_stage_result holdover_recovery(bool same_stage);
pll_stage_result startup_pll(bool same_stage);
pll_stage_result pll_normal(bool same_stage);
uint8_t sync_perform(float ti);
pll_stage_result fine(void);
void aging_history_fill(void);
pll_stage_result powerup(bool same_stage);
void pll_stage_status(void);
pll_stage_result gps_leap_ack(pll_leap_ack_state* state);
void pllp_task(void);

#endif
