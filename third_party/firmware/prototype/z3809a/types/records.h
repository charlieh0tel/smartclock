/* The records the Z3809A prototype lays out otherwise than the Z3801A
 * 3543, each under the 3543's name: build.py puts them in the place of
 * the definitions in the 3543's smartclock.h, whose other types serve
 * as they are.  A field keeps the 3543's name where the code that reads it
 * does the same work, by which its place was found, and the message and
 * settings tables; one that nothing refers to is field_N, by its offset.
 * check-layout.c holds the offsets.  The numbered codes that differ
 * follow. */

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
  uint8_t reference_qualified; /* :GPS:REF:VALid?'s and the loop's */
  uint8_t field_10f;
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
  double average_latitude;          /* +0x47a: of @@Ba's, while surveying */
  double average_longitude;         /* +0x482 */
  double average_height_gps;        /* +0x48a */
  double average_height_msl;        /* +0x492 */
  gps_sync_status status_code;      /* +0x49a: gps_receiver_status_update's */
  gps_reference_override reference_valid_override; /* +0x49b: 1 forces
                                       reference_qualified, 0xff clears it */
  uint32_t validation_start;        /* +0x49c: uptime as the assessing began */
  uint8_t pps_dead;                 /* +0x4a0: gps_pps_dead's copy */
  uint8_t field_4a1;
  uint8_t surveying;                /* +0x4a2: averaging @@Ba's position */
  uint8_t pps_check_disabled;       /* +0x4a3: gps_pps_check skips while set */
  uint8_t receiver_health_failed;   /* +0x4a4: either monitor's failure */
  uint8_t field_4a5;
  uint8_t command_monitor_enabled;  /* +0x4a6 */
  gps_command_monitor_state command_monitor_state; /* +0x4a7 */
  gps_script_step** command_monitor_query; /* +0x4a8: its next query, a place
                                              in command_monitor_queries */
  uint32_t command_monitor_time;    /* +0x4ac: uptime of its last change */
  uint8_t command_monitor_error;    /* +0x4b0: gpsm_task's, a command gone
                                       unanswered */
  uint8_t command_monitor_failed;   /* +0x4b1 */
  uint8_t status_monitor_enabled;   /* +0x4b2: GPS_STEP_STATUS_MONITOR's */
  gps_status_monitor_state status_monitor_state; /* +0x4b3 */
  uint32_t status_monitor_time;     /* +0x4b4: uptime of the last @@Ba */
  uint32_t status_last_time;        /* +0x4b8: that @@Ba's time bytes */
  uint8_t status_repeat_count;      /* +0x4bc: @@Ba of one time in a row */
  uint8_t status_monitor_timed_out; /* +0x4bd */
  uint8_t status_monitor_failed;    /* +0x4be */
  uint8_t field_4bf;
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
  uint8_t limit_applies;             /* +0x12: this holdover began at the TI limit;
                                        holdover then holds until the TI is within
                                        it.  The 3543 has no such byte */
  uint8_t manual;                    /* +0x13 */
  uint8_t ti_limit_override; /* +0x14: holdover checks the TI limit while 0;
                                holdover_recovery_limit_ignore sets it */
  uint8_t field_015;
  uint8_t recovery_countdown; /* +0x16: holdover_recovery's, as
                                 powerup_countdown */
  pll_recovery_state recovery_state; /* +0x17 */
  pll_coarse_state coarse_state;     /* +0x18 */
  pll_fine_state fine_state;         /* +0x19 */
  uint8_t fine_index;                /* +0x1a: fine's reading, or steps left */
  uint8_t field_01b;                 /* the 3543's is frequency_adjusted,
                                        before fine_index */
  uint16_t fine_retries; /* +0x1c: coarse's and fine's failed readings */
  float fine_d;          /* +0x1e: their TI, or its change */
  pll_aging_state aging_state; /* +0x22: efc_history_update's */
  uint8_t field_023[3];
  pll_gps_diag_state gps_diag_state; /* +0x26: gps_diag_sequence's */
  uint8_t gps_diag_substate;         /* +0x27 */
  pll_gps_init_state gps_init_state; /* +0x28: gps_init_sequence's */
  uint8_t field_029;
  uint16_t leap_check_timer;    /* +0x2a: gps_leap_sequence checks again when it
                                   wraps */
  uint8_t leap_check_requested; /* +0x2c: pll_stage_status sets it */
  pll_leap_check_state leap_check_state; /* +0x2d: gps_leap_sequence's */
  pll_leap_ack_state leap_ack_state; /* +0x2e: gps_leap_ack's, which powerup and
                                        holdover_recovery step; the 3543's
                                        request, done and again bytes are not
                                        here */
  uint8_t field_02f;
  float efc;                             /* pr_efc's efc */
  float tfom;                            /* pll_rep's tfom, s */
  float predicted_uncertainty; /* +0x38: the curv fit's, :KENneth:PREDicted? */
  uint8_t field_03c[8];        /* the 3543's frequency tolerance, after these,
                                  is not here */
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
  uint8_t field_3cf;      /* only the block copies touch it */
} pll_state;

/* holdover_recovery's states, pll.recovery_state.  Any but 1, 3, 4 and 5
 * waits. */
typedef enum __attribute__((packed)) pll_recovery_state {
  PLL_RECOVERY_WAITING = 0,
  PLL_RECOVERY_FINE = 1,
  PLL_RECOVERY_DIRECT = 2, /* pllp_task goes to the normal loop if recovery
                              ends in it, but holdover_recovery sets it and at
                              once sets 5 over it (0x43d4a, 0x43d50) */
  PLL_RECOVERY_CHECK_DELAY = 3,
  PLL_RECOVERY_LEAP_ACK = 4,
  PLL_RECOVERY_CLOCK_CHECK = 5,
} pll_recovery_state;

/* gps_leap_ack's states, by its argument, pll.leap_ack_state: the engine's
 * time mode switched with @@Aw to measure the GPS-UTC offset, then switched
 * back.  0 and any past 6 start it. */
typedef enum __attribute__((packed)) pll_leap_ack_state {
  PLL_LEAP_ACK_START = 0,
  PLL_LEAP_ACK_MODE_SEND = 1,
  PLL_LEAP_ACK_MODE_ACK = 2,
  PLL_LEAP_ACK_SWITCH_SEND = 3,
  PLL_LEAP_ACK_SWITCH_ACK = 4,
  PLL_LEAP_ACK_BACK_SEND = 5,
  PLL_LEAP_ACK_BACK_ACK = 6,
  PLL_LEAP_ACK_DONE = 7,
} pll_leap_ack_state;

/* What waits for the acknowledgment of the request it sent, gps_ack_awaited:
 * the 3543 tells the leap second's from the self-test's. */
typedef enum __attribute__((packed)) gps_ack_awaited_kind {
  GPS_ACK_NONE = 0,
  GPS_ACK_INIT = 1,
  GPS_ACK_LEAP_CHECK = 2,
  GPS_ACK_COMMAND = 3,
  GPS_ACK_STAGE = 4, /* gps_leap_ack's, gps_diag_sequence's and the
                        self-test's: given up as the stage changes */
} gps_ack_awaited_kind;

/* The holdover stage's blocks, at 0x101ee2, 16 bytes: the 3543's has the
 * TI's sums and largest after these. */
typedef struct holdover_steering_state {
  float ti_mean;    /* +0x00: the block's valid readings' sum over 10, scaled
                       up at its end if some failed */
  uint8_t readings; /* +0x04: the block's valid readings */
  uint8_t seconds;  /* +0x05: the block's seconds, to 10; holdover_recovery's
                       failed readings */
  uint8_t field_06; /* +0x06: zeroed with the block; nothing reads it */
  uint8_t field_07;
  uint32_t valid_seconds; /* +0x08: the holdover's seconds with a valid TI, by
                             which holdover_recovery takes it as short */
  float aging_limit; /* +0x0c: 2e-9, or 2e-9 a day as a rate a second once the
                        EFC history is full; nothing reads it */
} holdover_steering_state;

/* The receiver status, gps.status_code, as status_screen_sync's texts have
 * it (0x496bc).  The 3543 has a failed receiver and a Time RAIM alarm
 * too, and its codes are others. */
typedef enum __attribute__((packed)) gps_sync_status {
  GPS_SYNC_NOT_TRACKING = 0,        /* "Invalid: not tracking" or "no track
                                       data" */
  GPS_SYNC_INACCURATE_POSITION = 1, /* "Invalid: inacc position": neither
                                       holding nor surveying */
  GPS_SYNC_ABSENT = 2,              /* "Absent or freq error"; nothing sets
                                       it: a valid status with the 1PPS dead
                                       prints the same */
  GPS_SYNC_ASSESSING = 3,           /* "Assessing stability" */
  GPS_SYNC_ASSESSING_27 = 4,        /* " .": 27 % of 30 s */
  GPS_SYNC_ASSESSING_53 = 5,        /* " ..": 53 % */
  GPS_SYNC_ASSESSING_77 = 6,        /* " ...": 77 % */
  GPS_SYNC_VALID = 7,               /* "Synchronized to UTC" or "GPS Time" */
} gps_sync_status;

/* The GPS link's counters, at 0x101678, 0x32 bytes: the 3543's less its two
 * of Time RAIM. */
typedef struct gps_statistics {
  uint16_t received; /* Msgs Rcvd */
  uint16_t sent;     /* Msgs Sent */
  uint16_t jammed;   /* Msgs Jam */
  uint16_t sent_errors;
  uint16_t received_errors;
  uint16_t jam_errors;
  uint16_t successes;        /* Success */
  uint16_t field_0e;         /* nothing counts or prints it */
  uint16_t rejects;          /* Reject */
  uint16_t timeouts;         /* Timeout */
  uint16_t busy;             /* Busy */
  uint16_t aborts;           /* Abort */
  uint16_t no_command;       /* No Cmd */
  uint16_t no_query;         /* No Qry */
  uint16_t unknown_command;  /* ? Cmd */
  uint16_t unknown_sender;   /* ? Sndr */
  uint16_t commands_sent;    /* Cmds Sent */
  uint16_t responses_read;   /* Resp Read */
  uint16_t e_retries;        /* E Retry */
  uint16_t t_retries;        /* T Retry */
  uint16_t unknown_response; /* ? Resp */
  uint16_t frame_errors;     /* Frame */
  uint16_t checksum_errors;  /* Cksum */
  uint16_t command_monitor_failures;
  uint16_t status_monitor_failures;
} gps_statistics;

/* A status snapshot, status_snapshot's record, which status_screen prints:
 * 0x12c bytes, the 3543's less its reserved bytes and reset status. */
typedef struct status_snapshot_record {
  pll_stage stage;         /* +0x000: pll.stage */
  uint8_t mode;            /* +0x001: pll_mode's */
  uint8_t powerup_suffix;  /* +0x002: pll_powerup_suffix_index's */
  uint8_t recovery_suffix; /* +0x003: recovery_suffix_index's */
  float tfom;              /* +0x004: pll.tfom */
  uint8_t ffom;            /* +0x008: get_ffom's */
  uint8_t ffom_valid;      /* +0x009: get_ffom's result */
  double interval;         /* +0x00a: interval_reading.value */
  uint8_t interval_valid;  /* +0x012: interval_reading.valid */
  counter_error interval_errors;               /* +0x013 */
  uint16_t interval_tag;                       /* +0x014 */
  float interval_mean;                         /* +0x016 */
  uint16_t interval_mean_flag;                 /* +0x01a: the word there */
  uint8_t holdover_waiting_reason;             /* +0x01c */
  holdover_limit_setting holdover_limit_state; /* +0x01d: nv_settings' */
  float holdover_limit_threshold;              /* +0x01e: nv_settings' */
  uint32_t holdover_duration;                  /* +0x022: pll's */
  float kenneth_present;                /* +0x026: kenneth_present_get's */
  uint8_t kenneth_present_valid;        /* +0x02a: its result */
  int8_t kenneth_present_resolution;    /* its resolution, a power of ten */
  float kenneth_predicted;              /* +0x02c: kenneth_predicted_get's */
  uint8_t kenneth_predicted_valid;      /* +0x030: its result */
  int8_t kenneth_predicted_resolution;  /* its resolution, a power of ten */
  satellite_sets satellites;            /* +0x032: satellite_sets_build's */
  satellite_list_entry not_tracked[12]; /* +0x05c */
  satellite_list_entry tracked[6];      /* +0x0bc */
  gps_status_arrival status_received;   /* +0x0ec: gps' */
  uint8_t not_tracked_count;            /* +0x0ed */
  uint8_t tracked_count;                /* +0x0ee */
  uint8_t external_reference;           /* +0x0ef: 0; the screen has the texts
                                           for 1 */
  uint8_t reference_valid;              /* +0x0f0: gps.reference_qualified */
  uint8_t pps_dead;                     /* +0x0f1: gps' */
  gps_sync_status status_code;          /* +0x0f2: gps' */
  uint8_t fix_mode;                     /* +0x0f3: gps' */
  oncore_receiver_status receiver_status; /* +0x0f4: gps.status' */
  uint8_t field_0f5;
  time_of_day time;                    /* +0x0f6: local */
  uint32_t date;                       /* +0x0fa */
  int32_t time_zone[2];                /* +0x0fe: nv_settings' */
  uint8_t from_clock;                  /* +0x106: 1 for the clock's time, 0 for
                                          @@Ba's, the clock not set */
  uint8_t utc_time;                    /* +0x107: gps' */
  oncore_leap_pending leap_second_pending; /* +0x108: gps' */
  uint8_t field_109;
  int32_t pps_cable_delay;           /* +0x10a: gps' */
  uint8_t mask_angle;                /* +0x10e: gps' */
  uint8_t position_hold;             /* +0x10f: gps' */
  uint8_t douglas_duration_infinite; /* +0x110: nv_settings' */
  uint8_t field_111;
  char* position_source;       /* +0x112: "INIT ", "AVG " or "" */
  int32_t position[3];         /* +0x116: latitude, longitude, height */
  uint32_t average_count;      /* +0x122: gps' */
  int32_t douglas_duration;    /* +0x126: nv_settings' */
  uint16_t hardware_condition; /* +0x12a: status_hardware_condition's */
} status_snapshot_record;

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
 * pr_time_raim, each after it one lower.  0x18's word is not given here. */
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
