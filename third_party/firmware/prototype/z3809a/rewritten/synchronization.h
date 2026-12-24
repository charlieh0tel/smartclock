/* The Z3809A prototype's own code: its four-second mark, the FPGA's flags
 * it drives and its alarm output (docs/firmware/z3809a.md, "What the
 * Z3809A adds").  Addresses are the Z3809A's. */

#ifndef SYNCHRONIZATION_H
#define SYNCHRONIZATION_H

#include <stdbool.h>
#include <stdint.h>

/* A time of day as a long holds it, hour << 16 | minute << 8 | second. */
typedef uint32_t packed_time;

/* The FPGA's fields, by their entry in fpga_bit_table (0x4137c), whose
 * twelve entries are a register and a mask each.  5 to 10 are register 2's
 * bits 0 to 5, which the production images' designs do not decode. */
typedef enum fpga_field {
  FPGA_FIELD_MODE = 0,           /* register 0, 0x03 */
  FPGA_FIELD_PRESET = 1,         /* register 0, 0x40 */
  FPGA_FIELD_START = 2,          /* register 1, 0x01 */
  FPGA_FIELD_REFERENCE = 3,      /* register 1, 0x02 */
  FPGA_FIELD_ADDRESS = 4,        /* register 1, 0xf8 */
  FPGA_FIELD_MARK = 5,           /* clears the count of four seconds */
  FPGA_FIELD_ALARM = 6,          /* reaches no logic */
  FPGA_FIELD_HARDWARE_FAULT = 7, /* P37's level */
  FPGA_FIELD_GPS_FAULT = 8,      /* P38's level */
  FPGA_FIELD_RUNNING = 9,        /* P39's level */
  FPGA_FIELD_OUTPUT_ENABLE = 10, /* gates P41 and P45 */
  FPGA_FIELD_SYNC = 11,          /* register 3, 0x03 */
} fpga_field;

/* Whether this window of the four seconds has had its mark. */
typedef enum mark_state {
  MARK_READY = 1, /* outside a window, or in one before its mark */
  MARK_DONE = 2,  /* the window's mark is made */
} mark_state;

/* Whether the outputs have been enabled since the counter started; 0,
 * neither, until it has. */
typedef enum output_state {
  OUTPUT_RUNNING = 1, /* the alarm alone turns them off and on */
  OUTPUT_WAITING = 2, /* the next capture enables them */
} output_state;

enum { MILLISECOND_LOG_LENGTH = 1000 };

/* What the code keeps, 0x102444 to 0x102c31. */
typedef struct synchronization_state {
  uint16_t log[MILLISECOND_LOG_LENGTH]; /* the first captures; unread */
  uint8_t unknown[0x102c1e - 0x102c14]; /* named by none of this code */
  int32_t log_count;                    /* 0x102c1e */
  uint32_t short_minute_date;           /* 0x102c22: no writer found */
  int32_t short_minute_length;          /* 0x102c26 */
  packed_time short_minute_time;        /* 0x102c2a */
  uint8_t short_minute_pending;         /* 0x102c2e */
  uint8_t reserved;
  uint8_t mark;   /* 0x102c30: a mark_state */
  uint8_t output; /* 0x102c31: an output_state */
} synchronization_state;

/* nv_settings' leap second, 0x101d7a: the shared field names. */
typedef struct leap_settings {
  uint32_t leap_date;
  int32_t leap_minute_length; /* 59, 60 or 61 */
  uint8_t leap_pending;
} leap_settings;

extern synchronization_state synchronization; /* 0x102444 */
extern const leap_settings nv_leap_settings;  /* 0x101d7a */
extern volatile uint8_t sim_portf0;           /* 0xfffa19 */
extern volatile uint16_t gpt_tmsk;            /* 0xfff920 */
extern volatile uint16_t gpt_tflg;            /* 0xfff922 */

/* The routines it calls, whose code is the Z3801A 3543's. */
uint8_t fpga_read(uint8_t reg);                           /* 0x4076a */
void fpga_set_bit(uint8_t field, uint8_t on);             /* 0x409ec */
bool get_gps_datetime(uint32_t* date, packed_time* time); /* 0x136de */
uint16_t status_hardware_condition(void);                 /* 0x2e062 */
uint16_t enter_supervisor_mode(void);                     /* 0x13306 */
uint16_t set_interrupt_mask(uint16_t sr);                 /* 0x13316 */

uint16_t second_milliseconds_read(void);
void capture_handle(void);
bool leap_second_begins(uint32_t date, packed_time time);
void outputs_arm(void);
void alarm_flag_set(uint8_t on);
void hardware_fault_flag_set(uint8_t on);
void gps_fault_flag_set(uint8_t on);
void running_flag_set(uint8_t on);
void output_enable_flag_set(uint8_t on);
void alarm_flags_update(uint8_t alarm);
void gps_fault_update(uint8_t failed);
void hardware_fault_update(void);
bool mark_is_due(uint32_t date, packed_time time);
void mark_update(uint16_t milliseconds);
void alarm_output_set(uint8_t alarm);
void input_capture_2_enable(void);

#endif
