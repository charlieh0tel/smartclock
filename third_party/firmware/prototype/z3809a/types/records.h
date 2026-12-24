/* The records the Z3809A prototype lays out otherwise than the Z3801A
 * 3543, each under the 3543's name: build.py puts them in the place of
 * the definitions in the 3543's smartclock.h, whose other types serve
 * as they are.  A field keeps the 3543's name where the kept code that
 * reads it is the 3543's own, by which its place was found, and the message
 * and settings tables; what only the left out code reads is field_N, by
 * its offset.  check-layout.c holds the offsets.  The numbered codes that
 * differ, for want of the RAIM ones, follow. */

/* The GPS task's state, at 0x100bc8, 0x4c0 bytes; the 3543's is 0x55a. */
typedef struct gps_state {
  uint8_t field_000;
  oncore_time_fields time;             /* @@Aa */
  oncore_gmt_offset_fields gmt_offset; /* @@Ab */
  uint8_t field_007;
  oncore_date_fields date;                  /* @@Ac */
  oncore_position_fields position;          /* @@Ad, @@Ae, @@Af */
  uint8_t mask_angle;                       /* @@Ag */
  oncore_satellite_select satellite_select; /* @@Ah */
  uint8_t manual_satellites[6];             /* @@Ai, by channel */
  oncore_xdop_type xdop_type;               /* @@Aj */
  uint8_t field_025;
  uint16_t xdop_hysteresis;    /* @@Ak */
  uint16_t xdop_threshold;     /* @@Al, 3D to 2D */
  uint16_t hdop_threshold;     /* @@AC, 2D to 0D */
  uint32_t ignored_satellites; /* @@Am */
  uint8_t field_030[0x8e - 0x30];
  uint8_t almanac_update; /* @@An */
  uint8_t field_08f[0xa4 - 0x8f];
  oncore_atmosphere_correction ionospheric_correction; /* @@Aq */
  oncore_fix_algorithm fix_algorithm;                  /* @@Ar */
  oncore_hold_position_fields hold_position;           /* @@As */
  oncore_height_type hold_height_type;                 /* @@As */
  uint8_t field_0b3;
  uint8_t position_hold; /* @@At */
  uint8_t field_0b5[0xbb - 0xb5];
  uint8_t altitude_hold;     /* @@Av */
  oncore_time_mode utc_time; /* @@Aw */
  uint8_t field_0bd;
  int16_t epoch_offset;    /* @@Ax, ms */
  int32_t pps_offset;      /* @@Ay */
  int32_t pps_cable_delay; /* @@Az */
  uint8_t field_0c8;
  oncore_application_type application_type; /* @@AB */
  uint8_t position_fix_threshold;           /* @@AD, s */
  uint8_t differential_output_threshold;    /* @@AD, s */
  gps_status_arrival status_received;       /* the status monitor sets it */
  uint8_t status_rate;         /* s between @@Ba, as last requested */
  oncore_status_fields status; /* @@Ba */
  uint8_t field_10d;
  uint8_t reference_qualified;     /* reference_valid before the PPS check */
  gps_sync_status status_reported; /* status_code, held while it is 5 to 8 */
  uint8_t visibility_received;     /* set by @@Bb's decoder */
  uint8_t field_111;
  oncore_visibility_fields visibility; /* @@Bb */
  uint8_t field_18c;
  oncore_xdop_table_fields xdop_table; /* @@Bc */
  uint8_t field_1d8[2];
  oncore_almanac_status_fields almanac; /* @@Bd */
  uint8_t field_1ea[0x2aa - 0x1ea];
  /* The 3543 has @@Ce's corrections, their averages and @@Bn's T-RAIM
   * record here, 144 bytes more; the message table decodes neither. */
  oncore_leap_pending leap_second_pending; /* @@Bj */
  uint8_t field_2ab;
  uint16_t self_test; /* @@Ca, failed tests */
  uint8_t field_2ae[0x2b4 - 0x2ae];
  oncore_extension_fields extension; /* @@Bk */
  uint8_t field_2f2[0x35c - 0x2f2];
  oncore_fix_mode fix_mode;       /* @@Cg */
  uint8_t field_35d;              /* one byte where the 3543 has two */
  oncore_receiver_id receiver_id; /* @@Cj */
  uint8_t field_473[3];
  uint32_t average_count;           /* +0x476: positions averaged */
  uint8_t field_47a[0x4a0 - 0x47a]; /* not read here from its code */
  uint8_t pps_dead;                 /* +0x4a0: :GPS:REF:VALid? wants it 0 */
  uint8_t field_4a1;
  uint8_t surveying;                /* +0x4a2: position_settable's */
  uint8_t pps_check_disabled;       /* +0x4a3: gps_pps_check skips while set */
  uint8_t field_4a4[0x4b0 - 0x4a4]; /* the monitors', whose code is left out */
  uint8_t command_monitor_error;    /* +0x4b0: gpsm_task's */
  uint8_t field_4b1;
  uint8_t status_monitor_enabled; /* +0x4b2: GPS_STEP_STATUS_MONITOR's */
  uint8_t field_4b3[0x4c0 - 0x4b3];
} gps_state;

/* The loop's state, at 0x102008, 0x3d0 bytes; the 3543's is 0x3d6. */
typedef struct pll_state {
  pll_stage stage;
  pll_stage previous_stage;  /* +0x01: pllp_task's copy of stage */
  uint8_t powerup_countdown; /* +0x02: readings left before powerup checks the
                                clock against GPS, 25 then 2 */
  pll_powerup_state powerup_state; /* +0x03: powerup's sub-state,
                            screen-format-strings.md's ladder */
  uint8_t powerup_reference_lost;  /* +0x04: GPS or its PPS went, or temporary
                                      mode; powerup goes back to state 3 */
  uint8_t field_005;
  pll_reference_check_state
      reference_check_state; /* +0x06: pll_reference_check's */
  uint8_t field_007[5];
  pll_startup_state startup_state; /* +0x0c: startup_pll's */
  uint8_t field_00d;
  pll_normal_state normal_state; /* +0x0e: pll_normal's */
  uint8_t field_00f;
  pll_holdover_state holdover_state; /* +0x10: holdover's */
  pll_hold_cause hold_causes;        /* +0x11: a set of pll_hold_cause bits */
  uint8_t field_012;                 /* a byte the 3543 has not */
  uint8_t manual;                    /* +0x13 */
  uint8_t ti_limit_override; /* +0x14: holdover checks the TI limit while 0;
                                holdover_recovery_limit_ignore sets it */
  uint8_t field_015[0x22 - 0x15]; /* the stages' states, whose code is left
                                     out; two bytes more than the 3543's */
  pll_aging_state aging_state;    /* +0x22: efc_history_update's */
  uint8_t field_023[5];
  pll_gps_init_state gps_init_state; /* +0x28: gps_init_sequence's */
  uint8_t field_029[4];
  pll_leap_check_state leap_check_state; /* +0x2d: gps_leap_sequence's */
  uint8_t field_02e[2];                  /* the 3543 has six: no leap_ack's */
  float efc;                             /* pr_efc's efc */
  float tfom;                            /* pll_rep's tfom, s */
  float predicted_uncertainty; /* +0x38: the curv fit's, :KENneth:PREDicted? */
  uint8_t field_03c[8];        /* the 3543 has twelve to here */
  efc_ring efc_history;
  float ti_filtered; /* +0x3aa: the TI, filtered with weight 29.75 / tau */
  float efc_base;    /* +0x3ae: the EFC less the current term, TC times the
                        current */
  float loop_time_constant; /* +0x3b2: 150 s at first, at most max_loop_time */
  uint32_t holdover_start_time; /* +0x3b6: get_date_time's as holdover starts */
  uint32_t holdover_start_date; /* +0x3ba */
  uint8_t led_gps_lock;         /* +0x3be: :LED:GPSLock? */
  uint8_t led_holdover;         /* +0x3bf: :LED:HOLDover? */
  uint8_t led_tmh_valid;        /* +0x3c0: :LED:TMHValid? */
  uint8_t field_3c1;
  uint32_t holdover_duration; /* +0x3c2: :ROSCillator:HOLDover:DURation? */
  uint32_t reference_uptime;  /* +0x3c6: the uptime clock_set_from_reference
                                 counts from */
  uint8_t reference_seconds;  /* +0x3ca: the FPGA's seconds count with it */
  fpga_configuration_index
      fpga_configuration; /* +0x3cb: the configuration fpga_setup loaded and
                             fpga_load_test loads again; pll_init starts it at
                             fpga_configurations.last */
  uint8_t fpga_loaded;    /* +0x3cc: the PPS checks wait for it */
  uint8_t loop_running;   /* +0x3cd: 0 in diagnostic mode; nothing reads it */
  uint8_t sync_requested; /* +0x3ce: sync_perform syncs whatever the TI, then
                             clears it */
  uint8_t field_3cf; /* read by the GPS status code, never written but by the
                        block copy */
} pll_state;

/* The settings kept in the EEPROM, at 0x101d3e, 0xb7 bytes, settings.py's:
 * the 3543's less its RAIM settings and its second holdover threshold. */
typedef struct nv_settings_fields {
  uint8_t field_00[2];               /* no code refers to them */
  int32_t elevation_mask;            /* :GPS:EMANgle */
  int32_t antenna_delay;             /* :GPS:ADELay */
  int32_t douglas_duration;          /* :DOUGlas:DURation */
  uint8_t douglas_duration_infinite; /* :DOUGlas:DURation INFinity */
  uint8_t pad_0f;
  int32_t holdover_status_threshold;           /* :ROSC:HOLD:DUR:THR */
  float limit_threshold;                       /* :ROSC:LIMit:THReshold */
  float holdover_limit_threshold;              /* :ROSC:HOLD:LIMit:THReshold */
  holdover_limit_setting holdover_limit_state; /* :ROSC:HOLD:LIMit:STATe */
  uint8_t douglas_state;                       /* :DOUGlas:STATe */
  uint8_t field_1e; /* only its descriptor refers to it */
  uint8_t pad_1f;
  int32_t position[3];         /* :GPS:POSition, mas, mas, cm */
  uint32_t ignored_satellites; /* :GPS:SAT:TRAC:IGNore */
  int32_t time_zone[2];        /* :PTIMe:TZONe, hours, minutes */
  int32_t prediction_duration; /* :KENneth:PREDicted:DURation */
  uint32_t leap_date;          /* a packed date */
  int32_t leap_minute_length;  /* 59 for a second removed */
  uint8_t leap_pending;
  uint8_t pad_45;
  uint32_t status_enable[7];              /* *ESE, *SRE, :STATus ENABle */
  uint32_t status_positive_transition[5]; /* :STATus PTRansition */
  uint32_t status_negative_transition[5]; /* :STATus NTRansition */
  uint8_t questionable_user;              /* :STAT:QUES:...:USER */
  uint8_t serial_restricted;              /* :DIAG:SER1:RESTricted */
  uint8_t pulse_state;                    /* :PULSe:CONTinuous:STATe */
  uint8_t pad_8d;
  int32_t pulse_period;          /* :PULSe:CONTinuous:PERiod */
  int32_t pulse_start_time[3];   /* :PULSe:STARt:TIME */
  int32_t pulse_start_date[3];   /* :PULSe:STARt:DATE */
  int32_t field_aa;              /* 0 to 50000; only its descriptor */
  uint8_t field_ae;              /* only its descriptor refers to it */
  uint8_t output_state;          /* :OUTPut:STATe */
  data_format format_data;       /* :FORMat:DATA */
  uint8_t memory_save;           /* :ROBin:MEMory:SAVE */
  uint8_t douglas_state_powerup; /* :DOUGlas:STATe:POWerup */
  timecode_format tcode_format;  /* :PTIMe:TCODe:FORMat */
  uint8_t gps_utc;               /* :DIAG:GPS:UTC */
  uint8_t pforth_at_startup;     /* :DIAG:SYSTem:PSTartup */
  uint8_t debug_output;          /* :DIAG:SYSTem:DOUTput */
} nv_settings_fields;

/* The RAM a warm restart restores, at 0x100000, 0x8ae bytes. */
typedef struct preserved_region_fields {
  uint16_t
      checksum; /* +0x000: record_checksum's sum and complement of the rest */
  preserved_region_restore restore; /* +0x002: a preserved_region_restore */
  gps_state gps;                    /* +0x004 */
  pll_state pll;                    /* +0x4c4 */
  uint8_t values[0x19];             /* +0x894: 0x101d24 to 0x101d3c */
  uint8_t field_8ad; /* in the checksum; nothing else refers to it */
} preserved_region_fields;

/* A request's code: a message's index in oncore_messages, by its ID; a step
 * gps_console_request (0x4ba9e) takes; or a script.  The 3543 has @@Bh and
 * @@Ce too, the steps and T-RAIM messages of its scripts that set RAIM up,
 * and a script that sets UTC. */
typedef enum __attribute__((packed)) gps_request_code {
  GPS_REQUEST_TIME_OF_DAY = 0x00,              /* @@Aa */
  GPS_REQUEST_GMT_CORRECTION = 0x01,           /* @@Ab */
  GPS_REQUEST_DATE = 0x02,                     /* @@Ac */
  GPS_REQUEST_LATITUDE = 0x03,                 /* @@Ad */
  GPS_REQUEST_LONGITUDE = 0x04,                /* @@Ae */
  GPS_REQUEST_HEIGHT = 0x05,                   /* @@Af */
  GPS_REQUEST_MASK_ANGLE = 0x06,               /* @@Ag */
  GPS_REQUEST_SATELLITE_SELECT_OPTIONS = 0x07, /* @@Ah */
  GPS_REQUEST_MANUAL_SATELLITE_SELECT = 0x08,  /* @@Ai */
  GPS_REQUEST_DOP_TYPE = 0x09,                 /* @@Aj */
  GPS_REQUEST_DOP_HYSTERESIS = 0x0a,           /* @@Ak */
  GPS_REQUEST_DOP_THRESHOLD = 0x0b,            /* @@Al */
  GPS_REQUEST_IGNORE_LIST = 0x0c,              /* @@Am */
  GPS_REQUEST_ALMANAC_UPDATE = 0x0d,           /* @@An */
  GPS_REQUEST_DATUM = 0x0e,                    /* @@Ao */
  GPS_REQUEST_USER_DATUM = 0x0f,               /* @@Ap */
  GPS_REQUEST_IONOSPHERIC_CORRECTION = 0x10,   /* @@Aq */
  GPS_REQUEST_FIX_ALGORITHM = 0x11,            /* @@Ar */
  GPS_REQUEST_POSITION_HOLD_POSITION = 0x12,   /* @@As */
  GPS_REQUEST_POSITION_HOLD = 0x13,            /* @@At */
  GPS_REQUEST_ALTITUDE_HOLD = 0x15,            /* @@Av */
  GPS_REQUEST_UTC_SELECT = 0x16,               /* @@Aw */
  GPS_REQUEST_EPOCH_OFFSET = 0x17,             /* @@Ax */
  GPS_REQUEST_PPS_OFFSET = 0x18,               /* @@Ay */
  GPS_REQUEST_CABLE_DELAY = 0x19,              /* @@Az */
  GPS_REQUEST_APPLICATION_TYPE = 0x1b,         /* @@AB */
  GPS_REQUEST_HDOP_THRESHOLD = 0x1c,           /* @@AC */
  GPS_REQUEST_CORRECTION_THRESHOLDS = 0x1d,    /* @@AD */
  GPS_REQUEST_POSITION_STATUS = 0x1e,          /* @@Ba */
  GPS_REQUEST_VISIBILITY = 0x1f,               /* @@Bb */
  GPS_REQUEST_DOP_TABLE = 0x20,                /* @@Bc */
  GPS_REQUEST_ALMANAC_STATUS = 0x21,           /* @@Bd */
  GPS_REQUEST_LEAP_SECOND_PENDING = 0x25,      /* @@Bj */
  GPS_REQUEST_POSITION_EXTENSION = 0x26,       /* @@Bk */
  GPS_REQUEST_TRAIM = 0x27,                    /* @@Bn */
  GPS_REQUEST_SELFTEST = 0x28,                 /* @@Ca */
  GPS_REQUEST_DEFAULTS = 0x2b,                 /* @@Cf */
  GPS_REQUEST_FIX_MODE = 0x2c,                 /* @@Cg */
  GPS_REQUEST_IO_FORMAT = 0x2d,                /* @@Ci */
  GPS_REQUEST_RECEIVER_ID = 0x2e,              /* @@Cj */
  GPS_STEP_STATUS_SNAPSHOT = 0x2f,
  GPS_STEP_PRINT_STATUS = 0x30,
  GPS_STEP_PRINT_VISIBILITY = 0x31,
  GPS_STEP_PRINT_EXTENSION = 0x32,
  GPS_STEP_PRINT_BEST_COMBINATIONS = 0x33,
  GPS_STEP_PRINT_ID = 0x34,
  GPS_STEP_PRINT_PPS = 0x35,
  GPS_STEP_PRINT_INSTRUMENT_STATE = 0x36,
  GPS_STEP_PRINT_AVERAGE = 0x37,
  GPS_STEP_AVERAGE_RESET = 0x38,
  GPS_STEP_AVERAGE = 0x39,
  GPS_STEP_SURVEY_START = 0x3a,
  GPS_STEP_SURVEY_STOP = 0x3b,
  GPS_STEP_PPS_CHECK = 0x3c,
  GPS_STEP_STATUS_MONITOR = 0x3d,
  GPS_STEP_LINK_RESET = 0x3e,
  GPS_SCRIPT_INIT_DEFAULTS = 0x40,
  GPS_SCRIPT_INIT = 0x41,
  GPS_SCRIPT_FIX_RESTART = 0x42,
  GPS_SCRIPT_ENGINE_SELFTEST = 0x43,
  GPS_SCRIPT_OUTPUTS_ON = 0x44,
  GPS_SCRIPT_OUTPUTS_OFF = 0x45,
  GPS_SCRIPT_QUERY_SETTINGS = 0x46,
  GPS_SCRIPT_HOLD_AT = 0x47,
  GPS_SCRIPT_POSITION_SET = 0x48,
  GPS_SCRIPT_HOLD_RELEASE = 0x49,
  GPS_SCRIPT_SURVEY_FROM = 0x4a,
  GPS_SCRIPT_AVERAGE_RESET =
      0x4b, /* that step alone, where the 3543 turns the hold off first */
  GPS_SCRIPT_HOLD_AT_QUIET = 0x4c,
  GPS_SCRIPT_HOLD_SELECT = 0x4d,
  GPS_SCRIPT_HOLD_POSITION = 0x4e,
  GPS_SCRIPT_TIME_SET = 0x4f,
  GPS_SCRIPT_DATE_SET = 0x50,
  GPS_SCRIPT_SATELLITE_SELECT = 0x51,
  GPS_REQUEST_NONE = 0xff,
} gps_request_code;

/* log_event's codes (0x30292); differences.c has the texts. */
typedef enum __attribute__((packed)) log_event_code {
  LOG_CLEARED = 0x00,
  LOG_POWER_ON = 0x01,
  LOG_REBOOT = 0x02,
  LOG_SURVEY_STARTED = 0x03,
  LOG_POSITION_HOLD_STARTED = 0x04,
  LOG_GPS_LOCK_STARTED = 0x05,
  LOG_HOLDOVER_MANUAL = 0x06,
  LOG_HOLDOVER_GPS = 0x07,
  LOG_HOLDOVER_HW_ERROR = 0x08,
  LOG_HOLDOVER_TI_ERROR = 0x09,
  LOG_HOLDOVER_TI_LIMIT = 0x0a,
  LOG_HOLDOVER_TEMPORARY = 0x0b,
  LOG_HOLDOVER_SELECTING_PPS = 0x0c,
  LOG_HOLDOVER_STARTED = 0x0d,
  LOG_SPECIFICATIONS_EXCEEDED = 0x0e,
  LOG_HARDWARE_FAILURE = 0x0f,
  LOG_SELFTEST_FAILED = 0x10,
  LOG_EEPROM_SAVE_FAILED = 0x11,
  LOG_OUT_OF_EVENT_BUFFERS = 0x12,
  LOG_SYSTEM_PRESET = 0x13,
} log_event_code;

/* gps_command.code, by the console word that posts it: the 3543's less
 * pr_time_raim, each after it one lower.  0x18's word is left out. */
typedef enum __attribute__((packed)) gps_console_command {
  GPS_CONSOLE_NONE = 0x00,
  GPS_CONSOLE_PRINT_STATUS = 0x01,            /* print_stat */
  GPS_CONSOLE_STATUS_RATE = 0x02,             /* stat_rate */
  GPS_CONSOLE_TIME = 0x03,                    /* gps_time */
  GPS_CONSOLE_DATE = 0x04,                    /* gps_date */
  GPS_CONSOLE_HOLD_POSITION = 0x05,           /* gps_php */
  GPS_CONSOLE_POSITION_HOLD = 0x06,           /* gps_ph */
  GPS_CONSOLE_STATUS_INTERVAL = 0x07,         /* abr_stat */
  GPS_CONSOLE_MASK_ANGLE = 0x08,              /* eman */
  GPS_CONSOLE_MASK_ANGLE_QUERY = 0x09,        /* q_eman */
  GPS_CONSOLE_HOLD_POSITION_QUERY = 0x0a,     /* q_gps_php */
  GPS_CONSOLE_CABLE_DELAY = 0x0b,             /* gps_cable_dly */
  GPS_CONSOLE_CABLE_DELAY_QUERY = 0x0c,       /* q_gps_cable_dly */
  GPS_CONSOLE_VISIBILITY_RATE = 0x0d,         /* vis_stat_rate */
  GPS_CONSOLE_DOP_RATE = 0x0e,                /* xdop_stat_rate */
  GPS_CONSOLE_PRINT_VISIBILITY = 0x0f,        /* print_vis */
  GPS_CONSOLE_PRINT_BEST_COMBINATIONS = 0x10, /* print_bc */
  GPS_CONSOLE_EXTENSION_RATE = 0x11,          /* ext_msg_rate */
  GPS_CONSOLE_PRINT_EXTENSION = 0x12,         /* print_ext_msg */
  GPS_CONSOLE_PRINT_ID = 0x13,                /* pr_gps_id */
  GPS_CONSOLE_PRINT_PPS = 0x14,               /* pr_1pps */
  GPS_CONSOLE_AVERAGE = 0x15,                 /* avg */
  GPS_CONSOLE_CLEAR_AVERAGE = 0x16,           /* clr_avg */
  GPS_CONSOLE_INIT = 0x17,                    /* init_gps */
  GPS_CONSOLE_SELFTEST = 0x19,
  GPS_CONSOLE_QUERY_ALL = 0x1a,              /* gps_query_all */
  GPS_CONSOLE_QUIET_STATUS = 0x1b,           /* quiet_status */
  GPS_CONSOLE_PRINT_AVERAGE = 0x1c,          /* pr_avg */
  GPS_CONSOLE_PRINT_INSTRUMENT_STATE = 0x1d, /* pr_gps_istate */
  GPS_CONSOLE_CHANGE = 0x1e,                 /* gps_change */
  GPS_CONSOLE_QUERY = 0x1f,                  /* gps_query */
} gps_console_command;
