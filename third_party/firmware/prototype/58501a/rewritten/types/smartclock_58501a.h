/* The 58501A prototype's own structures, read from its code; the rest of
 * its types are the Z3801A 3543's smartclock.h, which the export parses
 * first (tools/export.py).  Packed, as the original compiler lays
 * structures out: 2-byte alignment at most. */

/* What the loop is doing, loop_state.stage: pllp_task's switch (0x43d28),
 * named as diag_pr_pll prints it. */
typedef enum loop_stage {
  LOOP_INVALID = 0,
  LOOP_POWERUP = 1,
  LOOP_POWERUP_RECOVERY = 2,
  LOOP_HOLDOVER = 3,
  LOOP_HOLDOVER_RECOVERY = 4,
  LOOP_STARTUP = 5,
  LOOP_NORMAL = 6,
  LOOP_DIAGNOSTIC = 7,
  LOOP_IDLE = 8,
  LOOP_FATAL_ERROR = 9
} __attribute__((packed)) loop_stage;

/* Where the start-up conversation with the GPS engine is,
 * loop_state.gps_stage, named as diag_pr_gpll prints it. */
typedef enum gps_setup_stage {
  GPS_SETUP_START = 0,
  GPS_SETUP_INIT_ACK = 1,
  GPS_SETUP_MASK_ANGLE_SEND = 2,
  GPS_SETUP_MASK_ANGLE_ACK = 3,
  GPS_SETUP_ANTENNA_DELAY_SEND = 4,
  GPS_SETUP_ANTENNA_DELAY_ACK = 5,
  GPS_SETUP_IGNORE_SEND = 6,
  GPS_SETUP_IGNORE_ACK = 7,
  GPS_SETUP_LOCATION_SEND = 8,
  GPS_SETUP_LOCATION_ACK = 9,
  GPS_SETUP_HOLD_SEND = 10,
  GPS_SETUP_HOLD_ACK = 11,
  GPS_SETUP_SURVEY_START_SEND = 12,
  GPS_SETUP_SURVEY_START_ACK = 13,
  GPS_SETUP_SURVEY = 14,
  GPS_SETUP_SURVEY_STOP_SEND = 15,
  GPS_SETUP_SURVEY_STOP_ACK = 16,
  GPS_SETUP_LEAP_SEND = 17,
  GPS_SETUP_LEAP_ACK = 18,
  GPS_SETUP_LEAP_WAIT = 19,
  GPS_SETUP_DONE = 20
} __attribute__((packed)) gps_setup_stage;

/* The loop's state, 0x10137c to 0x1014e0, the 0x164 bytes pll_init
 * clears and pllp_task keeps a copy of at 0x10039e for a warm start.
 * The interval readings are in seconds, the EFC in the DAC's steps, 0 to
 * 1048560. */
typedef struct __attribute__((packed)) loop_state {
  loop_stage stage;
  loop_stage previous_stage;    /* +0x01: at the last reset */
  int8_t leap_step;             /* +0x02: gps_leap_sequence's */
  int8_t powerup_step;          /* +0x03: loop_powerup's */
  int8_t powerup_recovery_step; /* +0x04 */
  uint8_t unknown_05[5];
  int32_t startup_averages; /* +0x0a: loop_startup's tens of readings
                               before the time constant grows */
  int8_t startup_step;      /* +0x0e */
  uint8_t unknown_0f;
  int8_t normal_step; /* +0x10 */
  uint8_t unknown_11;
  int8_t holdover_step;       /* +0x12 */
  uint8_t recovery_requested; /* +0x13: leave holdover whatever the
                                 interval */
  uint8_t holdover_requested; /* +0x14 */
  uint8_t unknown_15;
  int8_t holdover_recovery_step; /* +0x16 */
  uint8_t unknown_17;
  uint8_t coarse_step;  /* +0x18 */
  uint8_t fine_step;    /* +0x19 */
  uint8_t fine_seconds; /* +0x1a */
  uint8_t unknown_1b;
  int16_t fine_errors; /* +0x1c: readings failed, in a row */
  float fine_interval; /* +0x1e: the first of fine's two readings */
  int8_t drift_step;   /* +0x22: loop_drift_update's */
  uint8_t unknown_23;
  int16_t drift_settle;   /* +0x24 */
  int8_t diagnostic_step; /* +0x26: gps_diag_sequence's */
  uint8_t unknown_27;
  int16_t leap_wait;         /* +0x28: passes to the next check for a leap
                                second, on wrapping to 0 */
  gps_setup_stage gps_stage; /* +0x2a */
  uint8_t unknown_2b;
  uint8_t fpga_seconds; /* +0x2c: fpga_read_seconds' each pass */
  uint8_t unknown_2d;
  float efc;               /* +0x2e: what the DAC is given */
  uint8_t drift_tail;      /* +0x32: drift_ring's oldest */
  uint8_t drift_head;      /* +0x33: where the next goes */
  float drift_ring[64];    /* +0x34: means of the EFC over 270 updates */
  float drift_sum;         /* +0x134 */
  uint16_t drift_count;    /* +0x138 */
  float drift;             /* +0x13a: the oscillator's drift, as the
                              interval that would steer it out */
  float interval_filtered; /* +0x13e */
  float efc_start;         /* +0x142: efc when the stage began */
  float efc_integral;      /* +0x146 */
  float interval_sum;      /* +0x14a: readings', then their mean */
  float time_constant;     /* +0x14e: 50 to 2125 */
  uint8_t readings;        /* +0x152: of ten */
  uint8_t valid_readings;  /* +0x153 */
  int16_t leap_seconds;    /* +0x154: GPS less UTC */
  uint8_t leap_known;      /* +0x156 */
  uint8_t unknown_157;
  uint32_t holdover_time;    /* +0x158: when holdover began */
  uint32_t holdover_date;    /* +0x15c */
  uint32_t holdover_seconds; /* +0x160: passes in holdover */
} loop_state;

/* A choice of :SOURce:FREQuency:FIXed, the output's frequency; bits 3
 * and 2 of the FPGA's register 0. */
typedef enum output_frequency {
  OUTPUT_FREQUENCY_100_HZ = 0,
  OUTPUT_FREQUENCY_300_HZ = 1,
  OUTPUT_FREQUENCY_600_HZ = 2
} __attribute__((packed)) output_frequency;

/* 0x1012b4 to 0x1012c6, the 18 bytes loaded from 0x15e74 on a cold
 * start, else kept over a reset. */
typedef struct __attribute__((packed)) front_settings {
  uint8_t unknown_00;
  uint8_t lamp_active; /* +0x01: LAMP_LATCH_ACTIVE */
  uint8_t lamp_alarm;  /* +0x02: LAMP_LATCH_ALARM */
  uint8_t unknown_03;
  uint8_t lamp_bit_0;         /* +0x04 */
  uint8_t holdover_automatic; /* +0x05: :SOURce:ROSCillator:HOLDover:AUTO */
  int32_t survey_position[3]; /* +0x06: the survey's mean so far, as
                                 nv_settings_58501a.position */
} front_settings;

/* The settings the EEPROM's configuration block holds, 0x1012c8 to
 * 0x1012f9, defaults at 0x15e88; nv_numeric_fields (0x17718) and
 * nv_choice_fields (0x17738) give each one's width in the block. */
typedef struct __attribute__((packed)) nv_settings_58501a {
  uint8_t unknown_00[2];
  int32_t elevation_mask;     /* +0x02: degrees, 0 to 89 */
  uint32_t antenna_delay;     /* +0x06: 0 to 999999 */
  float output_delay;         /* +0x0a: :SOURce:FREQuency:DELay, seconds */
  output_frequency frequency; /* +0x0e */
  uint8_t unknown_0f;
  uint8_t position_hold; /* +0x10 */
  uint8_t unknown_11;
  int32_t position[3];         /* +0x12: latitude and longitude in
                                  milliarcseconds, height in centimeters */
  uint32_t satellites_ignored; /* +0x1e: request 12's argument */
  int32_t time_zone_hours;  /* +0x22: -12 to 12 (inferred: the bounds only) */
  uint32_t leap_date;       /* +0x26 */
  int32_t leap_last_second; /* +0x2a: 59, 60 or 61 */
  uint8_t leap_pending;     /* +0x2e */
  uint8_t console;          /* +0x2f: start pForth in the SCPI task's place */
  uint8_t debug;            /* +0x30: psos_debug_enabled at start-up */
} nv_settings_58501a;

/* The unit's identification, in RAM and in its EEPROM record. */
typedef struct __attribute__((packed)) unit_identification {
  char model[15];
  char serial[15];
} unit_identification;

/* The identification record, in the EEPROM at 0x400020. */
typedef struct __attribute__((packed)) identification_record_58501a {
  uint16_t checksum; /* record_checksum's rule, over the rest */
  unit_identification unit;
} identification_record_58501a;

/* gps_message.result, named as gps_print_process_monitor counts them. */
typedef enum gps_answer {
  GPS_ANSWER_SUCCESS = 0,
  GPS_ANSWER_VALIDATION = 1,
  GPS_ANSWER_UNKNOWN_SENDER = 2,
  GPS_ANSWER_UNKNOWN_COMMAND = 3,
  GPS_ANSWER_BUSY = 4,
  GPS_ANSWER_NO_COMMAND = 5,
  GPS_ANSWER_NO_QUERY = 6,
  GPS_ANSWER_TIMEOUT = 7
} __attribute__((packed)) gps_answer;

/* A request to the GPS task on gpsx_exchange, and its answer: the
 * kernel's six longs. */
typedef struct __attribute__((packed)) gps_message {
  uint32_t kernel[2];
  int8_t code;         /* +0x08: a message, a script or a console word */
  uint8_t query;       /* +0x09: ask for the setting instead */
  gps_answer result;   /* +0x0a */
  int8_t sender;       /* +0x0b: 1 the settings' server, 2 the loop */
  uint32_t* arguments; /* +0x0c */
  uint32_t unused[2];
} gps_message;

/* The GPS task's counts, 0x100e18, 0x26 bytes, named as
 * gps_print_process_monitor prints them. */
typedef struct __attribute__((packed)) gps_task_counts {
  uint16_t received;
  uint16_t sent;
  uint16_t jammed;
  uint16_t send_errors;
  uint16_t receive_errors;
  uint16_t jam_errors;
  uint16_t success;
  uint16_t validation;
  uint16_t timeouts;
  uint16_t busy;
  uint16_t no_command;
  uint16_t no_query;
  uint16_t unknown_command;
  uint16_t unknown_sender;
  uint16_t commands_sent;
  uint16_t responses_read;
  uint16_t unknown_response;
  uint16_t frame_errors;
  uint16_t checksum_errors;
} gps_task_counts;

/* A step of a script: a message, whether to ask or set, and the
 * setting's arguments, as many as its message has. */
typedef struct __attribute__((packed)) gps_script_step_58501a {
  int8_t code;
  uint8_t query;
  int32_t argument[1];
} gps_script_step_58501a;

/* A decoder of part of a reply and where it leaves it. */
typedef struct __attribute__((packed)) oncore_decoder_58501a {
  void* decode;
  void* destination;
} oncore_decoder_58501a;

/* One Oncore message of the 45 at 0x47162, by request code. */
typedef struct __attribute__((packed)) oncore_message_58501a {
  char* name;            /* the two letters; NULL for a code unused */
  void* encode[4];       /* +0x04: the arguments' encoders, to a NULL */
  uint8_t* query;        /* +0x14: the bytes that ask for the setting,
                            0xee standing for a zero */
  uint16_t reply_length; /* +0x18: with the @@, checksum and CR LF */
  uint8_t reply_kind;    /* +0x1a: which reply gps_reply_matches takes */
  uint8_t unused;
  oncore_decoder_58501a decode[3]; /* +0x1c: to a NULL */
} oncore_message_58501a;

/* A warm start's copy of the state, kept at the bottom of RAM, which the
 * start-up code does not clear: 0x100000 to 0x100514. */
typedef struct __attribute__((packed)) warm_start {
  uint8_t checksum;
  uint8_t checksum_complement;
  uint8_t gps[0x39c];
  loop_state loop;
  front_settings front;
} warm_start;

/* A line of selftest_print_failure's table, 0x6c96. */
typedef struct __attribute__((packed)) selftest_result_line {
  void* result; /* its failure code, 0 passed */
  char* name;
  uint8_t code; /* +0x08 */
  uint8_t unused;
  uint8_t* passed; /* +0x0a */
} selftest_result_line;
