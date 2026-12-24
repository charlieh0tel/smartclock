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

/* A field of the FPGA's registers, by its place in fpga_bit_table, which
 * has the output's frequency where no production image's table does. */
typedef enum fpga_field_58501a {
  FPGA_FIELD_MODE = 0,             /* register 0, 0x03 */
  FPGA_FIELD_OUTPUT_FREQUENCY = 1, /* register 0, 0x0c */
  FPGA_FIELD_PRESET = 2,           /* register 0, 0x40, a flag */
  FPGA_FIELD_START = 3,            /* register 1, 0x01, a flag */
  FPGA_FIELD_REFERENCE = 4,        /* register 1, 0x02, a flag */
  FPGA_FIELD_ADDRESS = 5,          /* register 1, 0xf8 */
  FPGA_FIELD_OUTPUT_DELAY = 6,     /* register 2 */
  FPGA_FIELD_SYNC = 7              /* register 3, 0x03 */
} __attribute__((packed)) fpga_field_58501a;

/* The interval counter's configuration, counter_configuration: the
 * production images' counter_configuration_fields without its
 * registers_mode, registers_state and interpolator_scale, and 2-byte
 * aligned.  0x1a bytes. */
typedef struct __attribute__((packed)) counter_configuration_58501a {
  uint8_t fpga_registers[4]; /* counter_arm copies them to fconf_regs */
  double calibration;        /* seconds, taken off a reading */
  counter_calibrate_mode calibrate_mode; /* +0x0c */
  counter_work_state calibrate_state;
  counter_sync_mode sync_mode; /* +0x0e */
  counter_work_state sync_state;
  counter_sync_kind sync_kind; /* +0x10 */
  uint8_t unused;
  int32_t sync_count;          /* +0x12: counter_arms still to sync */
  int32_t interpolator_offset; /* +0x16: reading_low */
} counter_configuration_58501a;

/* The interpolator's calibration, interpolator_calibration_state: the
 * production images' without the last calibration's two DAC values, and
 * with FPGA registers of its own.  0x0a bytes. */
typedef struct __attribute__((packed)) interpolator_calibration_58501a {
  uint8_t initialized;
  uint8_t calibrated;
  uint8_t hdac_2;
  uint8_t hdac_3;
  uint8_t reading_low;       /* +0x04: wanted 1 to 25 */
  uint8_t reading_high;      /* +0x05: wanted 201 to 225, 200 above it */
  uint8_t fpga_registers[4]; /* +0x06: counter_load_registers loads them */
} interpolator_calibration_58501a;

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
  int32_t time_zone_hours;     /* +0x22: -12 to 12; only its descriptor refers
                                  to it */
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

/* The GPS task's state, 0x100804 to 0x100ba0: what the decoders of
 * oncore_messages store of each message, then the position's average.
 * As far as the status it is the production images' gps_state but for
 * the four bytes of a message this table lacks, @@Ai. */
typedef struct __attribute__((packed)) gps_state_58501a {
  uint8_t field_000;
  oncore_time_fields time;             /* +0x01: @@Aa */
  oncore_gmt_offset_fields gmt_offset; /* +0x04: @@Ab */
  uint8_t field_007;
  oncore_date_fields date;                  /* +0x08: @@Ac */
  oncore_position_fields position;          /* +0x0c: @@Ad, @@Ae, @@Af */
  uint8_t mask_angle;                       /* +0x1c: @@Ag */
  oncore_satellite_select satellite_select; /* +0x1d: @@Ah */
  uint8_t field_01e[2];
  oncore_xdop_type xdop_type; /* +0x20: @@Aj */
  uint8_t field_021;
  uint16_t xdop_hysteresis; /* +0x22: @@Ak */
  uint16_t xdop_threshold;  /* +0x24: @@Al */
  uint8_t field_026[2];
  uint32_t ignored_satellites; /* +0x28: @@Am */
  uint8_t field_02c[0x74];
  oncore_atmosphere_correction ionospheric_correction; /* +0xa0: @@Aq */
  oncore_fix_algorithm fix_algorithm;                  /* +0xa1: @@Ar */
  oncore_hold_position_fields hold_position;           /* +0xa2: @@As */
  oncore_height_type hold_height_type;                 /* +0xae */
  uint8_t field_0af;
  uint8_t position_hold; /* +0xb0: @@At */
  uint8_t field_0b1[7];
  oncore_time_mode utc_time; /* +0xb8: @@Aw */
  uint8_t field_0b9[3];
  int32_t pps_offset;      /* +0xbc: @@Ay */
  int32_t pps_cable_delay; /* +0xc0: @@Az */
  uint8_t field_0c4;
  oncore_application_type application_type; /* +0xc5: @@AB */
  uint8_t position_fix_threshold;           /* +0xc6: @@AD */
  uint8_t differential_output_threshold;    /* +0xc7 */
  uint8_t field_0c8[2];
  oncore_status_fields status; /* +0xca: @@Ba */
  uint8_t field_109;
  uint8_t tracking; /* +0x10a: a 3D fix, or position hold with a
                       satellite used */
  uint8_t field_10b[2];
  oncore_visibility_fields visibility; /* +0x10d: @@Bb */
  oncore_xdop_table_fields xdop_table; /* +0x187: @@Bc */
  uint8_t field_1d2[0xd2];
  oncore_leap_pending leap_second_pending; /* +0x2a4: @@Bj */
  uint8_t field_2a5;
  uint16_t self_test; /* +0x2a6: @@Ca */
  uint8_t field_2a8[6];
  oncore_extension_fields extension; /* +0x2ae: @@Bk */
  uint8_t field_2ec[0x6a];
  oncore_fix_mode fix_mode; /* +0x356: @@Cg */
  uint8_t field_357[0x27];
  uint8_t average_running; /* +0x37e */
  uint8_t field_37f;
  uint32_t average_count; /* +0x380 */
  double average[3];      /* +0x384: latitude, longitude and height */
} gps_state_58501a;

/* The last commands and replies that gps_reply_matches could not pair,
 * each cut to 20 bytes: 0x100e54, printed by gps_debug_status. */
typedef struct __attribute__((packed)) gps_mismatches {
  uint8_t count; /* the next, staying at the last */
  uint8_t field_01;
  struct __attribute__((packed)) {
    uint8_t command[20];
    uint8_t command_length;
    uint8_t reply[20];
    uint8_t reply_length;
  } mismatch[10];
} gps_mismatches;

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
  gps_state_58501a gps;
  loop_state loop;
  front_settings front;
} warm_start;

/* DUART channel A's driver, the GPS engine's link, at duarta. */
typedef struct __attribute__((packed)) duarta_driver_58501a {
  uint8_t* transmit_next;
  int16_t transmit_count; /* +0x04: at 0 the GPS task is signaled */
  uint8_t overrun;        /* +0x06 */
  uint8_t least_free;     /* +0x07: of the receive ring */
} duarta_driver_58501a;

/* DUART channel B's driver, at duartb: the port that a switch gives to
 * the console or to the time message. */
typedef struct __attribute__((packed)) duartb_driver_58501a {
  char* transmit_next;           /* +0x00: drtb_puts's */
  char* async_next;              /* +0x04: drtb_send_async's */
  int16_t transmit_count;        /* +0x08 */
  uint8_t async_count;           /* +0x0a */
  uint8_t field_0b;              /* only duart_init's */
  uint8_t overrun;               /* +0x0c */
  uint8_t field_0d;              /* only duart_init's */
  uint8_t least_free;            /* +0x0e */
  uint8_t parity;                /* +0x0f: from the serial settings */
  uint8_t reconfiguring;         /* +0x10: its interrupts are off */
  uint8_t in_transmit_interrupt; /* +0x11 */
  uint32_t read_exchange;        /* +0x12: drtR */
  uint32_t write_exchange;       /* +0x16: drtW */
  exchange_token read_token;     /* +0x1a */
  uint8_t field_2a[8];
  exchange_token write_token; /* +0x32 */
  uint8_t field_42[8];
  uint8_t selection_wanted; /* +0x4a: console_selection's next */
  uint8_t selecting;        /* +0x4b: until what is being sent is out */
  uint8_t switch_before;    /* +0x4c: the switch at the last poll */
  uint8_t switch_now;       /* +0x4d */
  putc_function* echo;      /* +0x4e: drtb_putc or a bare rts */
  uint8_t last_terminator;  /* +0x52 */
  uint8_t field_53;
} duartb_driver_58501a;

/* The date and time at the last 1PPS, just past warm_start, for the reset
 * records and the lifetime. */
typedef struct __attribute__((packed)) last_second {
  uint32_t date;
  uint32_t time;
  uint8_t error; /* psos_get_time's: the clock is not set */
} last_second;

/* The lifetime record's, in RAM. */
typedef struct __attribute__((packed)) lifetime_58501a {
  uint32_t date;
  uint32_t count;
} lifetime_58501a;

/* What print_exception leaves of an exception for log_reset_cause. */
typedef struct __attribute__((packed)) exception_note {
  uint8_t set;
  char task[5];
  uint16_t sr;           /* +0x06 */
  uint32_t pc;           /* +0x08 */
  uint16_t frame_vector; /* +0x0c: the frame's format in its top 4 bits */
  uint32_t address;      /* +0x0e: of a frame that has one */
} exception_note;

/* A line of selftest_print_failure's table, 0x6c96. */
typedef struct __attribute__((packed)) selftest_result_line {
  void* result; /* its failure code, 0 passed */
  char* name;
  uint8_t code; /* +0x08 */
  uint8_t unused;
  uint8_t* passed; /* +0x0a */
} selftest_result_line;
