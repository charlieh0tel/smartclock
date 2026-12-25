#pragma pack(1)
typedef unsigned char uint8_t;
typedef signed char int8_t;
typedef unsigned short uint16_t;
typedef short int16_t;
typedef unsigned long uint32_t;
typedef long int32_t;
typedef unsigned long long uint64_t;
typedef long long int64_t;
typedef enum __attribute__((packed)) task_debug_flag {
  DMES_GPSM = 0,
  DMES_HMON = 1,
  DMES_KLOK = 2,
  DMES_PLLP = 3,
  DMES_ROOT = 4,
  DMES_SCPI = 5,
  DMES_SPOO = 6,
  DMES_CURV = 7,
  DMES_UNNAMED = 8,
} task_debug_flag;
typedef enum __attribute__((packed)) preserved_region_restore {
  PRESERVED_REGION_DISCARD = 0,
  PRESERVED_REGION_RESTORE = 1,
  PRESERVED_REGION_RESTORE_MAX = 0xffff,
} preserved_region_restore;
typedef enum __attribute__((packed)) gps_framing_state {
  GPS_FRAMING_FIRST_AT = 0,
  GPS_FRAMING_SECOND_AT = 1,
  GPS_FRAMING_ID_FIRST = 2,
  GPS_FRAMING_ID_SECOND = 3,
  GPS_FRAMING_BODY = 4,
  GPS_FRAMING_CR = 5,
  GPS_FRAMING_LF = 6,
  GPS_FRAMING_COMPLETE = 7,
} gps_framing_state;
typedef enum __attribute__((packed)) gps_request_result {
  GPS_RESULT_SUCCESS = 0,
  GPS_RESULT_REJECT = 1,
  GPS_RESULT_ABORT = 2,
  GPS_RESULT_UNKNOWN_SENDER = 3,
  GPS_RESULT_UNKNOWN_COMMAND = 4,
  GPS_RESULT_BUSY = 5,
  GPS_RESULT_NO_COMMAND = 6,
  GPS_RESULT_NO_QUERY = 7,
  GPS_RESULT_TIMEOUT = 8,
  GPS_RESULT_PENDING = 9,
} gps_request_result;
typedef enum __attribute__((packed)) gps_code_class {
  GPS_CLASS_MESSAGE = 0,
  GPS_CLASS_SCRIPT = 1,
  GPS_CLASS_STEP = 2,
  GPS_CLASS_INVALID = 3,
} gps_code_class;
typedef enum __attribute__((packed)) oncore_field_code {
  ONCORE_FIELD_SKIP_DESTINATION = 0x00,
  ONCORE_FIELD_END = 0x80,
  ONCORE_FIELD_GROUP_END = 0x81,
  ONCORE_FIELD_SKIP_SOURCE = 0x82,
  ONCORE_FIELD_SKIP_ZERO = 0x83,
  ONCORE_FIELD_ZERO = 0x84,
  ONCORE_FIELD_SIGN = 0x85,
  ONCORE_FIELD_GROUP_FIRST = 0xc1,
} oncore_field_code;
typedef enum __attribute__((packed)) oncore_receiver_status {
  ONCORE_STATUS_BAD_ALMANAC = 0x01,
  ONCORE_STATUS_INSUFFICIENT_SATELLITES = 0x02,
  ONCORE_STATUS_DIFFERENTIAL = 0x04,
  ONCORE_STATUS_ACQUIRING = 0x08,
  ONCORE_STATUS_2D_FIX = 0x10,
  ONCORE_STATUS_3D_FIX = 0x20,
  ONCORE_STATUS_POOR_GEOMETRY = 0x40,
  ONCORE_STATUS_PROPAGATE = 0x80,
} oncore_receiver_status;
typedef enum __attribute__((packed)) pll_fine_state {
  PLL_FINE_START = 0,
  PLL_FINE_SYNC_MEASURE = 1,
  PLL_FINE_SYNC_1 = 2,
  PLL_FINE_SYNC_2 = 3,
  PLL_FINE_MEASURE_1 = 4,
  PLL_FINE_MEASURE_DELAY = 5,
  PLL_FINE_MEASURE_2 = 6,
  PLL_FINE_SLEW = 7,
  PLL_FINE_SLEW_MEASURE = 8,
  PLL_FINE_FINE_SLEW = 9,
} pll_fine_state;
typedef enum __attribute__((packed)) gps_console_command {
  GPS_CONSOLE_NONE = 0x00,
  GPS_CONSOLE_PRINT_STATUS = 0x01,
  GPS_CONSOLE_STATUS_RATE = 0x02,
  GPS_CONSOLE_TIME = 0x03,
  GPS_CONSOLE_DATE = 0x04,
  GPS_CONSOLE_HOLD_POSITION = 0x05,
  GPS_CONSOLE_POSITION_HOLD = 0x06,
  GPS_CONSOLE_STATUS_INTERVAL = 0x07,
  GPS_CONSOLE_MASK_ANGLE = 0x08,
  GPS_CONSOLE_MASK_ANGLE_QUERY = 0x09,
  GPS_CONSOLE_HOLD_POSITION_QUERY = 0x0a,
  GPS_CONSOLE_CABLE_DELAY = 0x0b,
  GPS_CONSOLE_CABLE_DELAY_QUERY = 0x0c,
  GPS_CONSOLE_VISIBILITY_RATE = 0x0d,
  GPS_CONSOLE_DOP_RATE = 0x0e,
  GPS_CONSOLE_PRINT_VISIBILITY = 0x0f,
  GPS_CONSOLE_PRINT_BEST_COMBINATIONS = 0x10,
  GPS_CONSOLE_EXTENSION_RATE = 0x11,
  GPS_CONSOLE_PRINT_EXTENSION = 0x12,
  GPS_CONSOLE_PRINT_ID = 0x13,
  GPS_CONSOLE_PRINT_PPS = 0x14,
  GPS_CONSOLE_PRINT_TIME_RAIM = 0x15,
  GPS_CONSOLE_AVERAGE = 0x16,
  GPS_CONSOLE_CLEAR_AVERAGE = 0x17,
  GPS_CONSOLE_INIT = 0x18,
  GPS_CONSOLE_MASTER_RESET = 0x19,
  GPS_CONSOLE_SELFTEST = 0x1a,
  GPS_CONSOLE_QUERY_ALL = 0x1b,
  GPS_CONSOLE_QUIET_STATUS = 0x1c,
  GPS_CONSOLE_PRINT_AVERAGE = 0x1d,
  GPS_CONSOLE_PRINT_INSTRUMENT_STATE = 0x1e,
  GPS_CONSOLE_CHANGE = 0x1f,
  GPS_CONSOLE_QUERY = 0x20,
} gps_console_command;
typedef enum __attribute__((packed)) gps_receiver_number {
  GPS_RECEIVER_ONCORE = 0,
  GPS_RECEIVER_ALTERNATE = 1,
} gps_receiver_number;
typedef enum __attribute__((packed)) gps_reference_override {
  GPS_REFERENCE_OVERRIDE_NONE = 0x00,
  GPS_REFERENCE_OVERRIDE_VALID = 0x01,
  GPS_REFERENCE_OVERRIDE_INVALID = 0xff,
} gps_reference_override;
typedef enum __attribute__((packed)) counter_sync_kind {
  COUNTER_SYNC_POSITIVE = 1,
  COUNTER_SYNC_NEGATIVE = 2,
  COUNTER_SYNC_FULL = 3,
} counter_sync_kind;
typedef enum __attribute__((packed)) console_crash_kind {
  CONSOLE_CRASH_BUS_ERROR = 0,
  CONSOLE_CRASH_ADDRESS_ERROR = 1,
  CONSOLE_CRASH_ZERO_DIVIDE = 2,
  CONSOLE_CRASH_FLOAT_DIVIDE = 3,
  CONSOLE_CRASH_FATAL_ERROR = 4,
} console_crash_kind;
typedef enum __attribute__((packed)) satellite_cell_status {
  SATELLITE_CELL_NONE = 0,
  SATELLITE_CELL_POSITION = 1,
  SATELLITE_CELL_NO_POSITION = 2,
  SATELLITE_CELL_IGNORED = 3,
  SATELLITE_CELL_UNHEALTHY = 4,
  SATELLITE_CELL_ACQUIRING = 5,
  SATELLITE_CELL_SYNCHRONIZED = 6,
  SATELLITE_CELL_EPHEMERIS = 7
} satellite_cell_status;
typedef enum __attribute__((packed)) satellite_health_class {
  SATELLITE_CLASS_UNKNOWN = 0,
  SATELLITE_CLASS_HEALTHY = 1,
  SATELLITE_CLASS_UNHEALTHY = 2,
  SATELLITE_CLASS_REMOVED = 3,
} satellite_health_class;
typedef enum __attribute__((packed)) status_screen_line {
  STATUS_SCREEN_LINE_POWERUP = 0,
  STATUS_SCREEN_LINE_HOLDOVER = 1,
  STATUS_SCREEN_LINE_RECOVERY = 2,
  STATUS_SCREEN_LINE_LOCKED = 3,
  STATUS_SCREEN_LINE_NONE = 4
} status_screen_line;
typedef enum __attribute__((packed)) gps_sync_status {
  GPS_SYNC_RECEIVER_FAILED = 0,
  GPS_SYNC_ABSENT = 1,
  GPS_SYNC_NOT_TRACKING = 2,
  GPS_SYNC_INACCURATE_POSITION = 3,
  GPS_SYNC_RAIM_ERROR = 4,
  GPS_SYNC_ASSESSING = 5,
  GPS_SYNC_ASSESSING_27 = 6,
  GPS_SYNC_ASSESSING_53 = 7,
  GPS_SYNC_ASSESSING_77 = 8,
  GPS_SYNC_VALID = 9,
} gps_sync_status;
typedef enum __attribute__((packed)) gps_raim_assessment {
  GPS_RAIM_INACTIVE = 0,
  GPS_RAIM_OK = 1,
  GPS_RAIM_ALARM_DETECTED = 2,
  GPS_RAIM_ALARM = 3,
} gps_raim_assessment;
typedef enum __attribute__((packed)) gps_command_monitor_state {
  GPS_COMMAND_MONITOR_DISABLED = 0,
  GPS_COMMAND_MONITOR_STANDBY = 1,
  GPS_COMMAND_MONITOR_QUERY = 2,
  GPS_COMMAND_MONITOR_QUERY_ACK = 3,
} gps_command_monitor_state;
typedef enum __attribute__((packed)) gps_status_monitor_state {
  GPS_STATUS_MONITOR_DISABLED = 0,
  GPS_STATUS_MONITOR_STANDBY = 1,
  GPS_STATUS_MONITOR_RECOVERY = 2,
} gps_status_monitor_state;
typedef enum __attribute__((packed)) gps_status_arrival {
  GPS_STATUS_ABSENT = 0,
  GPS_STATUS_ARRIVED = 1,
} gps_status_arrival;
typedef enum __attribute__((packed)) oncore_application_type {
  ONCORE_APPLICATION_AIR = 0,
  ONCORE_APPLICATION_HANDHELD = 1,
  ONCORE_APPLICATION_LAND = 2,
  ONCORE_APPLICATION_MARINE = 3,
  ONCORE_APPLICATION_STATIC = 4,
} oncore_application_type;
typedef enum __attribute__((packed)) oncore_satellite_select {
  ONCORE_SELECT_AUTOMATIC = 0,
  ONCORE_SELECT_MANUAL = 1,
  ONCORE_SELECT_HIGHEST_IN_SKY = 2,
} oncore_satellite_select;
typedef enum __attribute__((packed)) oncore_atmosphere_correction {
  ONCORE_ATMOSPHERE_NONE = 0,
  ONCORE_ATMOSPHERE_IONOSPHERIC = 1,
  ONCORE_ATMOSPHERE_TROPOSPHERIC = 2,
  ONCORE_ATMOSPHERE_BOTH = 3,
} oncore_atmosphere_correction;
typedef enum __attribute__((packed)) oncore_fix_algorithm {
  ONCORE_FIX_BEST_FOUR = 0,
  ONCORE_FIX_ALL_IN_VIEW = 1,
} oncore_fix_algorithm;
typedef enum __attribute__((packed)) pll_stage {
  PLL_STAGE_INVALID = 0,
  PLL_STAGE_POWERUP = 1,
  PLL_STAGE_POWERUP_RECOVERY = 2,
  PLL_STAGE_HOLDOVER = 3,
  PLL_STAGE_HOLDOVER_RECOVERY = 4,
  PLL_STAGE_STARTUP_PLL = 5,
  PLL_STAGE_NORMAL_PLL = 6,
  PLL_STAGE_DIAG = 7,
  PLL_STAGE_IDLE = 8,
  PLL_STAGE_FATAL_ERROR = 9
} pll_stage;
typedef enum __attribute__((packed)) pll_hold_cause {
  HOLD_CAUSE_NONE = 0x00,
  HOLD_CAUSE_MANUAL = 0x01,
  HOLD_CAUSE_GPS = 0x02,
  HOLD_CAUSE_TI_ERROR = 0x04,
  HOLD_CAUSE_TI_LIMIT_EXCEEDED = 0x08,
  HOLD_CAUSE_HARDWARE_FAILURE = 0x10,
  HOLD_CAUSE_TEMPORARY_MODE = 0x20,
  HOLD_CAUSE_1PPS_SELECTION = 0x40,
  HOLD_CAUSE_GPS_COMMAND_MONITOR =
      0x80
} pll_hold_cause;
typedef enum __attribute__((packed)) adc_channel {
  ADC_TEMPERATURE = 0,
  ADC_DOUBLE_OVEN = 1,
  ADC_PLUS_15V = 2,
  ADC_CURRENT = 3,
  ADC_5V = 4,
  ADC_OVEN = 5,
  ADC_MINUS_15V = 6
} adc_channel;
typedef enum __attribute__((packed)) satellite_kind {
  SATELLITE_GPS = 0,
  SATELLITE_PSEUDOLITE = 1,
  SATELLITE_ANY = 2
} satellite_kind;
typedef enum __attribute__((packed)) satellite_list {
  SATELLITE_LIST_TRACKING = 0,
  SATELLITE_LIST_TRACKING_PSEUDOLITES = 1,
  SATELLITE_LIST_VISIBLE = 2,
  SATELLITE_LIST_ALL = 3
} satellite_list;
typedef enum __attribute__((packed)) counter_error {
  COUNTER_GATE_FAILURE = 0x01,
  COUNTER_RESULT_UNCOMPUTABLE = 0x04,
  COUNTER_MEASUREMENT_ABORTED = 0x08,
  COUNTER_CALIBRATION_FAILURE = 0x10
} counter_error;
typedef enum __attribute__((packed)) scpi_param_type {
  SCPI_PARAM_NUMERIC = 0,
  SCPI_PARAM_SETTING = 1,
  SCPI_PARAM_ACTION = 2,
  SCPI_PARAM_DOUBLE =
      3
} scpi_param_type;
typedef enum __attribute__((packed)) oncore_channel_mode {
  ONCORE_CODE_SEARCH = 0,
  ONCORE_CODE_ACQUIRE = 1,
  ONCORE_AGC_SET = 2,
  ONCORE_FREQUENCY_ACQUIRE = 3,
  ONCORE_BIT_SYNC_DETECT = 4,
  ONCORE_MESSAGE_SYNC_DETECT = 5,
  ONCORE_SATELLITE_TIME_AVAILABLE = 6,
  ONCORE_EPHEMERIS_ACQUIRE = 7,
  ONCORE_AVAILABLE_FOR_POSITION = 8
} oncore_channel_mode;
typedef enum __attribute__((packed)) oncore_dop_type {
  ONCORE_DOP_PDOP = 0,
  ONCORE_DOP_HDOP = 1
} oncore_dop_type;
typedef enum __attribute__((packed)) oncore_xdop_type {
  ONCORE_XDOP_GDOP = 0,
  ONCORE_XDOP_PDOP = 1,
  ONCORE_XDOP_HDOP = 2,
  ONCORE_XDOP_VDOP = 3,
  ONCORE_XDOP_TDOP = 4
} oncore_xdop_type;
typedef enum __attribute__((packed)) oncore_health {
  ONCORE_HEALTHY = 0,
  ONCORE_HEALTHY_REMOVED = 1,
  ONCORE_UNHEALTHY = 2,
  ONCORE_UNHEALTHY_REMOVED = 3
} oncore_health;
typedef enum __attribute__((packed)) oncore_time_mode {
  ONCORE_TIME_GPS = 0,
  ONCORE_TIME_UTC = 1
} oncore_time_mode;
typedef enum __attribute__((packed)) oncore_fix_mode {
  ONCORE_IDLE = 0,
  ONCORE_POSITION_FIX = 1,
  ONCORE_FIX_MODE_QUERY = 2
} oncore_fix_mode;
typedef enum __attribute__((packed)) oncore_height_type {
  ONCORE_HEIGHT_GPS = 0,
  ONCORE_HEIGHT_MSL = 1
} oncore_height_type;
typedef enum __attribute__((packed)) oncore_leap_pending {
  ONCORE_NO_LEAP_SECOND = 0,
  ONCORE_LEAP_SECOND_ADD = 1,
  ONCORE_LEAP_SECOND_SUBTRACT = 2
} oncore_leap_pending;
typedef enum __attribute__((packed)) oncore_pps_mode {
  ONCORE_PPS_OFF = 0,
  ONCORE_PPS_ON = 1,
  ONCORE_PPS_WHEN_TRACKING = 2,
  ONCORE_PPS_WHEN_RAIM_OK = 3
} oncore_pps_mode;
typedef enum __attribute__((packed)) oncore_pulse_sync {
  ONCORE_PULSE_UTC = 0,
  ONCORE_PULSE_GPS = 1
} oncore_pulse_sync;
typedef enum __attribute__((packed)) oncore_raim_solution {
  ONCORE_RAIM_OK = 0,
  ONCORE_RAIM_ALARM = 1,
  ONCORE_RAIM_UNKNOWN = 2
} oncore_raim_solution;
typedef enum __attribute__((packed)) oncore_raim_status {
  ONCORE_RAIM_DETECT_AND_ISOLATE = 0,
  ONCORE_RAIM_DETECT_ONLY = 1,
  ONCORE_RAIM_NEITHER = 2
} oncore_raim_status;
typedef long scpi_validate_function(void* value, int index, void* minimum,
                                    void* maximum, void* step, int source);
typedef int printf_function(char* format, ...);
typedef unsigned long write_function(char* s);
typedef int qsort_compare_function(void* a, void* b);
typedef void atexit_function(void);
typedef struct holdover_steering_state {
  float ti_mean;
  uint8_t readings;
  uint8_t seconds;
  uint8_t field_06;
  uint8_t field_07;
  float aging_limit;
  float ti_sum;
  float ti_weighted_sum;
  float ti_largest;
  int32_t ti_count;
} holdover_steering_state;
typedef struct loop_steering_state {
  float integral;
  float ti_sum;
  int32_t settled_blocks;
  uint8_t seconds;
  uint8_t readings;
  uint8_t
      measurement_failed;
  uint8_t field_0f;
  float
      proportional_gain;
  float integral_gain;
  float filter_weight;
} loop_steering_state;
typedef struct serial_ring {
  uint8_t write;
  uint8_t read;
  uint8_t data[256];
} serial_ring;
typedef struct duarta_driver {
  uint8_t* transmit_next;
  int16_t transmit_count;
  uint8_t overrun;
  uint8_t loopback_test;
  uint8_t held;
  uint8_t least_free;
} duarta_driver;
typedef enum __attribute__((packed)) serial_baud {
  SERIAL_BAUD_1200 = 0,
  SERIAL_BAUD_2400 = 1,
  SERIAL_BAUD_9600 = 2,
  SERIAL_BAUD_19200 = 3,
} serial_baud;
typedef enum __attribute__((packed)) serial_parity {
  SERIAL_PARITY_NONE = 0,
  SERIAL_PARITY_EVEN = 1,
  SERIAL_PARITY_ODD = 2,
  SERIAL_PARITY_ONE = 3,
} serial_parity;
typedef enum __attribute__((packed)) board_led {
  BOARD_LED_HEARTBEAT = 0x04,
  BOARD_LED_INSTALLER = 0x08,
  BOARD_LED_CPU = 0x10,
  BOARD_LED_RAM = 0x20,
  BOARD_LED_DUART = 0x40,
  BOARD_LED_SELFTEST = 0x80,
} board_led;
typedef enum __attribute__((packed)) lamp_latch_bit {
  LAMP_LATCH_ENABLED = 0x01,
  LAMP_LATCH_ACTIVE = 0x02,
  LAMP_LATCH_ALARM = 0x04,
  LAMP_LATCH_GPS_LOCK = 0x10,
  LAMP_LATCH_HOLDOVER = 0x20,
  LAMP_LATCH_ALL = 0xff,
} lamp_latch_bit;
typedef enum io_device {
  IO_DEVICE_DUART_B = 0x000,
  IO_DEVICE_QSPI = 0x100,
  IO_DEVICE_CONSOLE_STRING = 0x200,
  IO_DEVICE_SCI = 0x300,
} io_device;
typedef enum __attribute__((packed)) data_format {
  FORMAT_ASCII = 0,
  FORMAT_INTEGER = 1,
} data_format;
typedef enum __attribute__((packed)) timecode_format {
  TIMECODE_T1 = 0,
  TIMECODE_T2_TEST = 1,
  TIMECODE_T2 = 2,
} timecode_format;
typedef enum __attribute__((packed)) klok_event_class {
  KLOK_EVENT_LEAP = 1,
  KLOK_EVENT_LIFETIME = 2,
} klok_event_class;
typedef struct duartb_settings_record {
  uint8_t field_00[2];
  serial_baud baud;
  serial_parity parity;
  uint8_t xon_xoff;
  uint8_t field_05;
  uint8_t eight_bits;
  uint8_t two_stop_bits;
  uint8_t echo;
} duartb_settings_record;
typedef struct duartb_applied_settings {
  uint8_t baud;
  uint8_t parity;
  uint8_t eight_bits;
  uint8_t two_stop_bits;
} duartb_applied_settings;
typedef struct duart_shadow_registers {
  uint8_t mr1a;
  uint8_t mr2a;
  uint8_t csra;
  uint8_t acr;
  uint8_t imr;
  uint8_t ctur;
  uint8_t ctlr;
  uint8_t mr1b;
  uint8_t mr2b;
  uint8_t csrb;
  uint8_t opcr;
  uint8_t output_reset;
  uint8_t field_0c;
} duart_shadow_registers;
typedef void putc_function(char c);
typedef struct char_slot {
  uint8_t value;
  uint8_t field_01;
  uint8_t next;
  uint8_t field_03;
} char_slot;
typedef void selftest_test(char_slot run);
typedef selftest_test* selftest_entry;
typedef uint8_t dac_measure(char_slot dac);
typedef struct exchange_token {
  uint32_t status;
  uint32_t exchange;
  uint32_t task;
  uint32_t field_0c;
} exchange_token;
typedef enum __attribute__((packed)) serial_flow_bit {
  DUART_FLOW_XOFF_SENT = 0x20,
  DUART_FLOW_XOFF_RECEIVED = 0x80,
} serial_flow_bit;
typedef struct duartb_driver {
  char* transmit_next;
  char* async_next;
  int16_t transmit_count;
  uint8_t async_count;
  uint8_t async_pending;
  serial_flow_bit flow;
  uint8_t receive_errors;
  uint8_t read_errors;
  uint8_t loopback_test;
  uint8_t xon_xoff;
  uint8_t least_free;
  uint8_t parity;
  uint8_t reconfiguring;
  uint8_t in_transmit_interrupt;
  uint8_t field_15;
  uint32_t read_exchange;
  uint32_t write_exchange;
  exchange_token read_token;
  uint8_t field_2e[8];
  exchange_token write_token;
  uint8_t field_46[8];
  uint8_t async_allowed;
  uint8_t field_4f;
  putc_function* echo;
  uint8_t last_terminator;
  uint8_t field_55;
} duartb_driver;
typedef struct qspi_state {
  uint8_t field_00;
  uint8_t write;
  uint8_t read;
  uint8_t field_03;
  uint32_t waiting[16];
  uint8_t busy;
  uint8_t field_45;
  uint16_t*
      receive_buffer;
  uint16_t receive_count;
  uint8_t copy_pending;
  uint8_t running;
} qspi_state;
typedef enum __attribute__((packed)) qspi_device {
  QSPI_UNUSED_36_BIT = 0,
  QSPI_ADC = 1,
  QSPI_HDAC = 2,
  QSPI_UNUSED_WORD = 4,
  QSPI_UNUSED_TWO_WORDS = 5,
  QSPI_FPGA_BLOCK = 6,
  QSPI_EFC = 7,
  QSPI_FPGA_TAIL = 9,
  QSPI_FPGA_WORD = 0xa,
  QSPI_FPGA_BYTE = 0xb,
  QSPI_FPGA_READBACK = 0xc,
} qspi_device;
typedef struct qspi_buffers {
  uint16_t* transmit;
  uint16_t* receive;
} qspi_buffers;
typedef struct eeprom_lock_token {
  uint32_t status;
  uint32_t exchange;
  uint32_t owner;
  int32_t depth;
} eeprom_lock_token;
typedef struct efc_gain_values {
  float gain;
  float reciprocal_fine;
  float reciprocal_ti;
  float reciprocal_tau;
  float step_limit;
  float aging_per_day;
} efc_gain_values;
typedef struct efc_range_state {
  uint8_t clamped;
  uint8_t near_end;
  uint8_t near_end_checks;
} efc_range_state;
typedef struct gps_command_mailbox {
  gps_console_command code;
  uint8_t field_01;
  int32_t arguments[4];
  int32_t request;
} gps_command_mailbox;
typedef struct adc_monitor {
  float
      samples[10];
  float value;
  uint8_t valid;
  uint8_t sample_index;
  uint8_t out_of_tolerance;
  uint8_t out_of_range_count;
} adc_monitor;
typedef enum __attribute__((packed)) gps_argument_mode {
  GPS_ARGUMENTS_SET = 0,
  GPS_ARGUMENTS_QUERY = 1,
  GPS_ARGUMENTS_FROM_REQUEST = 2,
} gps_argument_mode;
typedef enum __attribute__((packed)) gps_request_code_word {
  GPS_REQUEST_CODE_WORD_MIN = -0x8000,
} gps_request_code_word;
typedef struct gps_script_step {
  gps_request_code_word code;
  gps_argument_mode argument_mode;
  uint8_t field_03;
  int32_t arguments[4];
} gps_script_step;
typedef struct gps_script_query_step {
  gps_request_code_word code;
  gps_argument_mode argument_mode;
  uint8_t field_03;
} gps_script_query_step;
typedef struct gps_script_step_1_argument {
  gps_request_code_word code;
  gps_argument_mode argument_mode;
  uint8_t field_03;
  int32_t arguments[1];
} gps_script_step_1_argument;
typedef struct gps_script_step_2_arguments {
  gps_request_code_word code;
  gps_argument_mode argument_mode;
  uint8_t field_03;
  int32_t arguments[2];
} gps_script_step_2_arguments;
typedef struct gps_script_step_3_arguments {
  gps_request_code_word code;
  gps_argument_mode argument_mode;
  uint8_t field_03;
  int32_t arguments[3];
} gps_script_step_3_arguments;
typedef enum __attribute__((packed)) selftest_test_number {
  SELFTEST_TEST_ALL = 0,
  SELFTEST_TEST_DISPLAY = 1,
  SELFTEST_TEST_PROCESSOR = 2,
  SELFTEST_TEST_RAM = 3,
  SELFTEST_TEST_EEPROM = 4,
  SELFTEST_TEST_UART = 5,
  SELFTEST_TEST_QSPI = 6,
  SELFTEST_TEST_FPGA = 7,
  SELFTEST_TEST_INTERPOLATOR = 8,
  SELFTEST_TEST_INTERNAL_REFERENCE = 9,
  SELFTEST_TEST_GPS = 10,
  SELFTEST_TEST_POWER = 11,
  SELFTEST_TEST_INTERPOLATOR_CALIBRATION = 12,
  SELFTEST_TEST_INTERPOLATOR_SAMPLE = 13,
} selftest_test_number;
typedef enum __attribute__((packed)) selftest_summary_bit {
  SELFTEST_SUMMARY_CPU = 0x002,
  SELFTEST_SUMMARY_RAM = 0x004,
  SELFTEST_SUMMARY_EEPROM = 0x008,
  SELFTEST_SUMMARY_UART = 0x010,
  SELFTEST_SUMMARY_QSPI = 0x020,
  SELFTEST_SUMMARY_FPGA = 0x040,
  SELFTEST_SUMMARY_INTERPOLATOR = 0x080,
  SELFTEST_SUMMARY_INTERNAL_REFERENCE = 0x100,
  SELFTEST_SUMMARY_GPS = 0x200,
  SELFTEST_SUMMARY_POWER = 0x400,
} selftest_summary_bit;
typedef enum __attribute__((packed)) selftest_failure {
  SELFTEST_FAILED = 0x01,
  SELFTEST_FAILURE_MIN = -0x8000,
} selftest_failure;
typedef enum __attribute__((packed)) selftest_ram_failure {
  SELFTEST_RAM_PATTERN = 0x01,
  SELFTEST_RAM_ADDRESS_LINE = 0x02,
  SELFTEST_RAM_FAILURE_MAX = 0xffff,
} selftest_ram_failure;
typedef enum __attribute__((packed)) selftest_uart_failure {
  SELFTEST_UART_REGISTER = 0x01,
  SELFTEST_UART_COUNTER = 0x02,
  SELFTEST_UART_CHANNEL_A_DATA = 0x04,
  SELFTEST_UART_CHANNEL_A_TIMEOUT = 0x08,
  SELFTEST_UART_CHANNEL_B_DATA = 0x10,
  SELFTEST_UART_CHANNEL_B_TIMEOUT = 0x20,
  SELFTEST_UART_FAILURE_MIN = -0x8000,
} selftest_uart_failure;
typedef enum __attribute__((packed)) selftest_qspi_failure {
  SELFTEST_QSPI_ADC = 0x02,
  SELFTEST_QSPI_HEX_DAC = 0x04,
  SELFTEST_QSPI_FPGA = 0x40,
  SELFTEST_QSPI_EFC = 0x80,
  SELFTEST_QSPI_FAILURE_MIN = -0x8000,
} selftest_qspi_failure;
typedef enum __attribute__((packed)) selftest_gps_failure {
  SELFTEST_GPS_CHANNEL_1 = 0x0001,
  SELFTEST_GPS_CHANNEL_2 = 0x0002,
  SELFTEST_GPS_CHANNEL_3 = 0x0004,
  SELFTEST_GPS_CHANNEL_4 = 0x0008,
  SELFTEST_GPS_CHANNEL_5 = 0x0010,
  SELFTEST_GPS_CHANNEL_6 = 0x0020,
  SELFTEST_GPS_1_KHZ = 0x0040,
  SELFTEST_GPS_ROM_LOW_BYTE = 0x0080,
  SELFTEST_GPS_ROM_HIGH_BYTE = 0x0100,
  SELFTEST_GPS_RAM_LOW_BYTE = 0x0200,
  SELFTEST_GPS_RAM_HIGH_BYTE = 0x0400,
  SELFTEST_GPS_EEPROM = 0x0800,
  SELFTEST_GPS_DCXO = 0x1000,
  SELFTEST_GPS_RTC = 0x2000,
  SELFTEST_GPS_NO_ANSWER = 0x4000,
  SELFTEST_GPS_TIMED_OUT = 0x8000,
} selftest_gps_failure;
typedef enum __attribute__((packed)) selftest_power_failure {
  SELFTEST_POWER_5V = 0x01,
  SELFTEST_POWER_P15V = 0x02,
  SELFTEST_POWER_M15V = 0x04,
  SELFTEST_POWER_FAILURE_MIN = -0x8000,
} selftest_power_failure;
typedef struct selftest_results {
  selftest_failure cpu;
  selftest_ram_failure ram;
  uint16_t ram_data_bits;
  uint32_t ram_address_lines;
  selftest_uart_failure
      uart;
  uint8_t lamp_mask;
  uint8_t field_0d;
  selftest_summary_bit summary;
  selftest_failure eeprom;
  selftest_failure
      fpga;
  selftest_gps_failure
      gps;
  selftest_failure interpolator;
  uint8_t interpolator_calibrated;
  uint8_t interpolator_tries;
  uint16_t interpolator_readings[2];
  uint8_t abort;
  uint8_t running;
  selftest_power_failure power;
  selftest_failure
      internal_reference;
  selftest_qspi_failure
      qspi;
  uint8_t field_26[14];
  uint8_t passed;
  uint8_t field_35;
  uint32_t result;
  uint32_t details[2];
  selftest_test_number test;
  uint8_t in_run;
} selftest_results;
typedef enum __attribute__((packed)) gps_request_sender {
  GPS_SENDER_NONE = 0,
  GPS_SENDER_SEQUENCE = 1,
  GPS_SENDER_SETTING = 2,
  GPS_SENDER_COMMAND_MONITOR = 3,
  GPS_SENDER_STATUS_MONITOR = 4,
} gps_request_sender;
typedef enum __attribute__((packed)) gps_request_code {
  GPS_REQUEST_TIME_OF_DAY = 0x00,
  GPS_REQUEST_GMT_CORRECTION = 0x01,
  GPS_REQUEST_DATE = 0x02,
  GPS_REQUEST_LATITUDE = 0x03,
  GPS_REQUEST_LONGITUDE = 0x04,
  GPS_REQUEST_HEIGHT = 0x05,
  GPS_REQUEST_MASK_ANGLE = 0x06,
  GPS_REQUEST_SATELLITE_SELECT_OPTIONS = 0x07,
  GPS_REQUEST_MANUAL_SATELLITE_SELECT = 0x08,
  GPS_REQUEST_DOP_TYPE = 0x09,
  GPS_REQUEST_DOP_HYSTERESIS = 0x0a,
  GPS_REQUEST_DOP_THRESHOLD = 0x0b,
  GPS_REQUEST_IGNORE_LIST = 0x0c,
  GPS_REQUEST_ALMANAC_UPDATE = 0x0d,
  GPS_REQUEST_DATUM = 0x0e,
  GPS_REQUEST_USER_DATUM = 0x0f,
  GPS_REQUEST_IONOSPHERIC_CORRECTION = 0x10,
  GPS_REQUEST_FIX_ALGORITHM = 0x11,
  GPS_REQUEST_POSITION_HOLD_POSITION = 0x12,
  GPS_REQUEST_POSITION_HOLD = 0x13,
  GPS_REQUEST_ALTITUDE_HOLD = 0x15,
  GPS_REQUEST_UTC_SELECT = 0x16,
  GPS_REQUEST_EPOCH_OFFSET = 0x17,
  GPS_REQUEST_PPS_OFFSET = 0x18,
  GPS_REQUEST_CABLE_DELAY = 0x19,
  GPS_REQUEST_APPLICATION_TYPE = 0x1b,
  GPS_REQUEST_HDOP_THRESHOLD = 0x1c,
  GPS_REQUEST_CORRECTION_THRESHOLDS = 0x1d,
  GPS_REQUEST_POSITION_STATUS = 0x1e,
  GPS_REQUEST_VISIBILITY = 0x1f,
  GPS_REQUEST_DOP_TABLE = 0x20,
  GPS_REQUEST_ALMANAC_STATUS = 0x21,
  GPS_REQUEST_CORRECTION_OUTPUT = 0x24,
  GPS_REQUEST_LEAP_SECOND_PENDING = 0x26,
  GPS_REQUEST_POSITION_EXTENSION = 0x27,
  GPS_REQUEST_TRAIM = 0x28,
  GPS_REQUEST_SELFTEST = 0x29,
  GPS_REQUEST_CORRECTION_INPUT = 0x2c,
  GPS_REQUEST_DEFAULTS = 0x2d,
  GPS_REQUEST_FIX_MODE = 0x2e,
  GPS_REQUEST_IO_FORMAT = 0x2f,
  GPS_REQUEST_RECEIVER_ID = 0x30,
  GPS_STEP_STATUS_SNAPSHOT = 0x31,
  GPS_STEP_PRINT_STATUS = 0x32,
  GPS_STEP_PRINT_VISIBILITY = 0x33,
  GPS_STEP_PRINT_EXTENSION = 0x34,
  GPS_STEP_PRINT_BEST_COMBINATIONS = 0x35,
  GPS_STEP_PRINT_ID = 0x36,
  GPS_STEP_PRINT_PPS = 0x37,
  GPS_STEP_PRINT_INSTRUMENT_STATE = 0x38,
  GPS_STEP_PRINT_TIME_RAIM = 0x39,
  GPS_STEP_PRINT_AVERAGE = 0x3a,
  GPS_STEP_AVERAGE_RESET = 0x3b,
  GPS_STEP_AVERAGE = 0x3c,
  GPS_STEP_SURVEY_START = 0x3d,
  GPS_STEP_SURVEY_STOP = 0x3e,
  GPS_STEP_PPS_CHECK = 0x3f,
  GPS_STEP_RAIM_ARGUMENTS = 0x40,
  GPS_STEP_PARSE_OPTIONS = 0x43,
  GPS_STEP_STATUS_MONITOR = 0x44,
  GPS_STEP_LINK_RESET = 0x45,
  GPS_SCRIPT_INIT_DEFAULTS = 0x47,
  GPS_SCRIPT_INIT = 0x48,
  GPS_SCRIPT_FIX_RESTART = 0x49,
  GPS_SCRIPT_ENGINE_SELFTEST = 0x4a,
  GPS_SCRIPT_OUTPUTS_ON = 0x4b,
  GPS_SCRIPT_OUTPUTS_OFF = 0x4c,
  GPS_SCRIPT_QUERY_SETTINGS = 0x4d,
  GPS_SCRIPT_UTC_SET = 0x4e,
  GPS_SCRIPT_HOLD_AT =
      0x4f,
  GPS_SCRIPT_POSITION_SET = 0x50,
  GPS_SCRIPT_HOLD_RELEASE = 0x51,
  GPS_SCRIPT_SURVEY_FROM = 0x52,
  GPS_SCRIPT_HOLD_OFF = 0x53,
  GPS_SCRIPT_HOLD_AT_QUIET = 0x54,
  GPS_SCRIPT_HOLD_SELECT = 0x55,
  GPS_SCRIPT_HOLD_POSITION = 0x56,
  GPS_SCRIPT_TIME_SET = 0x57,
  GPS_SCRIPT_DATE_SET = 0x58,
  GPS_SCRIPT_SATELLITE_SELECT = 0x59,
  GPS_REQUEST_NONE = 0xff,
} gps_request_code;
typedef struct gps_request_entry {
  uint32_t
      field_00;
  uint32_t field_04;
  gps_request_sender
      sender;
  gps_request_result result;
  gps_request_code_word
      code;
  gps_argument_mode argument_mode;
  uint8_t field_0d;
  int32_t* arguments;
  uint8_t sent;
  uint8_t field_13[7];
} gps_request_entry;
typedef struct gps_request_ring {
  gps_request_entry entries[5];
  gps_request_entry* read;
  gps_request_entry* write;
} gps_request_ring;
typedef struct gps_running_command {
  gps_request_entry request;
  gps_script_step** script;
  gps_request_code_word message;
  gps_argument_mode query;
  uint8_t length;
  uint8_t sent[80];
} gps_running_command;
typedef struct time_of_day {
  uint8_t reserved;
  uint8_t hour;
  uint8_t minute;
  uint8_t second;
} time_of_day;
typedef struct calendar_date {
  uint16_t year;
  uint8_t month;
  uint8_t day;
} calendar_date;
typedef struct gps_command_log_entry {
  gps_request_code_word code;
  gps_request_sender sender;
  uint8_t field_03;
  gps_request_code_word message;
  char argument_text[3];
  gps_argument_mode query;
  uint8_t from_clock;
  uint8_t field_0b;
  uint32_t date;
  time_of_day
      time;
} gps_command_log_entry;
typedef struct gps_command_log {
  gps_command_log_entry entries[21];
  gps_command_log_entry* read;
  gps_command_log_entry* write;
} gps_command_log;
typedef struct packed_datetime {
  time_of_day time;
  uint32_t date;
} packed_datetime;
typedef struct lifetime_state {
  float efc;
  uint32_t date;
  int32_t count;
} lifetime_state;
typedef struct parameter_record {
  uint16_t checksum;
  uint8_t duartb_baud;
  uint8_t duartb_parity;
  uint8_t duartb_xon_xoff;
  uint8_t duartb_field_05;
  uint8_t duartb_eight_bits;
  uint8_t duartb_two_stop_bits;
  uint8_t duartb_echo;
  uint8_t sci_baud;
  uint8_t sci_parity;
  uint8_t sci_xon_xoff;
  uint8_t sci_echo;
  uint8_t unused[3];
} parameter_record;
typedef struct identification_record {
  uint16_t checksum;
  char model[18];
  char serial[18];
  char suffix;
  char tag[3];
  uint8_t unused[6];
} identification_record;
typedef struct lifetime_record {
  uint16_t checksum;
  uint32_t date;
  int32_t count;
  float efc;
  uint8_t unused[18];
} lifetime_record;
typedef struct calibration_block {
  uint16_t checksum;
  float tc_coefficient;
  float time_offset;
  uint8_t unused[54];
} calibration_block;
typedef struct nv_record {
  char tag[2];
  uint16_t checksum;
  int32_t sequence;
  char revision[8];
  uint32_t packed[28];
} nv_record;
typedef struct reset_record {
  int16_t sequence;
  uint16_t checksum;
  time_of_day time;
  uint32_t date;
  char text[80];
} reset_record;
typedef struct sprintf_output {
  uint32_t unused;
  char* cursor;
} sprintf_output;
typedef int32_t sprintf_put_function(char* text, int32_t size, int32_t count,
                                     sprintf_output* output);
typedef struct scpi_decimal {
  int16_t sign;
  char digits[16];
  int16_t exponent;
} scpi_decimal;
typedef struct scpi_multiplier {
  uint16_t name;
  int8_t exponent;
  uint8_t unused;
} scpi_multiplier;
typedef struct scpi_unit {
  char* name;
  int16_t exponent;
} scpi_unit;
typedef struct scpi_error_message {
  int16_t code;
  char* text;
} scpi_error_message;
typedef enum __attribute__((packed)) pllc_value_kind {
  PLLC_VALUE_FLOAT = 0,
  PLLC_VALUE_INTEGER = 1,
  PLLC_VALUE_LIST = 2,
  PLLC_VALUE_PAIR = 3
} pllc_value_kind;
typedef struct scpi_numeric_param {
  scpi_param_type type;
  uint8_t last_index;
  int8_t* nv_widths;
  void* minimum;
  void* maximum;
  scpi_validate_function*
      validate;
  void* changed;
  void* value;
  void* done;
  uint16_t flags;
  gps_request_code gps_request;
  uint8_t field_21;
  void* group_cell;
  pllc_value_kind is_integer;
  uint8_t field_27;
  void* steps;
} scpi_numeric_param;
typedef struct scpi_keyword {
  int16_t length;
  char text[18];
} scpi_keyword;
typedef struct scpi_number {
  int16_t negative;
  int8_t digits[16];
  int16_t exponent;
  int16_t suffix_length;
  char suffix[12];
  int16_t scale;
  int16_t
      unit;
} scpi_number;
typedef struct scpi_token_non_decimal {
  uint16_t base;
  uint32_t value;
} scpi_token_non_decimal;
typedef struct scpi_token_string {
  uint16_t length;
  char* text;
} scpi_token_string;
typedef struct scpi_token_block {
  uint32_t length;
  uint16_t indefinite;
} scpi_token_block;
typedef enum __attribute__((packed)) scpi_char_class {
  SCPI_CLASS_LETTER = 0,
  SCPI_CLASS_DIGIT = 1,
  SCPI_CLASS_UNDERSCORE = 2,
  SCPI_CLASS_WHITE = 3,
  SCPI_CLASS_HASH = 4,
  SCPI_CLASS_QUOTE = 5,
  SCPI_CLASS_OTHER = 6,
  SCPI_CLASS_COLON = 7,
  SCPI_CLASS_SEMICOLON = 8,
  SCPI_CLASS_QUESTION = 9,
  SCPI_CLASS_OPEN = 10,
  SCPI_CLASS_CLOSE = 11,
  SCPI_CLASS_STAR = 15,
  SCPI_CLASS_PLUS = 16,
  SCPI_CLASS_MINUS = 17,
  SCPI_CLASS_POINT = 18,
  SCPI_CLASS_SLASH = 19,
  SCPI_CLASS_COMMA = 20,
  SCPI_CLASS_NEWLINE = 25,
  SCPI_CLASS_END = 26,
  SCPI_CLASS_PORT_ERROR = 27,
  SCPI_CLASS_SKIPPED_END =
      28,
  SCPI_CLASS_DOLLAR = 30,
  SCPI_CLASS_AT = 31,
} scpi_char_class;
typedef union scpi_token {
  scpi_number number;
  scpi_keyword keyword;
  scpi_token_non_decimal non_decimal;
  scpi_token_string string;
  scpi_token_block block;
  int16_t digit;
} scpi_token;
struct scpi_port;
typedef int32_t scpi_port_read_function(struct scpi_port* port);
typedef void scpi_port_unread_function(struct scpi_port* port);
typedef void scpi_port_put_function(struct scpi_port* port, int character);
typedef void scpi_port_write_function(struct scpi_port* port, char* text,
                                      int length);
typedef void scpi_port_bits_function(struct scpi_port* port, int bits);
typedef uint8_t scpi_port_byte_function(struct scpi_port* port);
typedef void scpi_port_close_function(struct scpi_port* port);
typedef int32_t scpi_port_signal_function(struct scpi_port* port,
                                          uint32_t* code);
typedef struct scpi_port_methods {
  void* open;
  scpi_port_close_function*
      close;
  scpi_port_read_function*
      read;
  scpi_port_unread_function*
      unread;
  void* read_text;
  scpi_port_put_function* put;
  scpi_port_write_function*
      write;
  scpi_port_write_function*
      write_block;
  void* field_20;
  void* field_24;
  scpi_port_signal_function*
      signal;
  void* field_2c;
  scpi_port_bits_function*
      status_set_bits;
  scpi_port_bits_function* status_clear_bits;
  scpi_port_byte_function* status_byte_get;
  scpi_port_bits_function* sre_set;
  scpi_port_byte_function* sre_get;
} scpi_port_methods;
typedef struct scpi_port {
  scpi_port_read_function* read;
  scpi_port_methods* methods;
} scpi_port;
struct scpi_step;
typedef int32_t scpi_step_function(struct scpi_step* step, void* value,
                                   int32_t index);
typedef struct scpi_step {
  uint32_t value;
  scpi_step_function* function;
} scpi_step;
struct scpi_double_step;
typedef double scpi_double_step_function(struct scpi_double_step* step,
                                         double* value, int32_t index);
typedef struct scpi_double_step {
  double value;
  scpi_double_step_function* function;
} scpi_double_step;
typedef struct scpi_bcd {
  int16_t negative;
  uint8_t digits[8];
  int16_t exponent;
} scpi_bcd;
typedef struct scpi_arena {
  uint8_t* next;
  uint8_t* last;
} scpi_arena;
typedef struct scpi_choices {
  char** keywords;
  int16_t* values;
} scpi_choices;
struct scpi_call;
typedef int32_t scpi_handler_function(void* parameters, void* response,
                                      struct scpi_call* call);
typedef int32_t scpi_format_function(struct scpi_port* output, void* value,
                                     scpi_choices* choices,
                                     struct scpi_call* call);
typedef struct scpi_parameter_kinds {
  int16_t size;
  int16_t optional;
  scpi_unit* units;
  scpi_choices* choices;
  void* converters[6];
} scpi_parameter_kinds;
typedef struct scpi_parameter {
  struct scpi_parameter* next;
  scpi_parameter_kinds* kinds;
} scpi_parameter;
typedef struct scpi_handler {
  scpi_handler_function* function;
  scpi_parameter* parameters;
  int16_t parameters_size;
} scpi_handler;
typedef struct scpi_response_item {
  scpi_format_function* format;
  int16_t size;
  scpi_choices* choices;
} scpi_response_item;
typedef struct scpi_node {
  char* keywords;
  struct scpi_child_list* children;
  scpi_handler handlers[2];
  scpi_response_item*
      response_items;
  int16_t response_size;
  int16_t path_word;
  uint8_t unused[14];
} scpi_node;
typedef struct scpi_child_list {
  uint16_t id;
  int16_t count;
  int16_t default_child;
  scpi_node* children[];
} scpi_child_list;
typedef struct scpi_tree_pair {
  scpi_child_list* common;
  scpi_child_list* main;
} scpi_tree_pair;
typedef enum __attribute__((packed)) scpi_language_choice {
  SCPI_LANGUAGE_PFORTH = 0,
  SCPI_LANGUAGE_INSTALL = 1,
} scpi_language_choice;
typedef enum __attribute__((packed)) scpi_douglas_duration_choice {
  SCPI_DOUGLAS_MAXIMUM = 0,
  SCPI_DOUGLAS_MINIMUM = 1,
  SCPI_DOUGLAS_INFINITY = 2,
} scpi_douglas_duration_choice;
typedef enum __attribute__((packed)) scpi_source_holdover_waiting_choice {
  SCPI_SOURCE_ROSCILLATOR_WAITING_ERR = 0,
  SCPI_SOURCE_ROSCILLATOR_WAITING_GPS = 1,
  SCPI_SOURCE_ROSCILLATOR_WAITING_HARD = 2,
  SCPI_SOURCE_ROSCILLATOR_WAITING_LIM = 3,
  SCPI_SOURCE_ROSCILLATOR_WAITING_NONE = 4,
  SCPI_SOURCE_HOLDOVER_WAITING_CHOICE_MAX = 0xffff,
} scpi_source_holdover_waiting_choice;
typedef enum __attribute__((packed)) scpi_system_parity_choice {
  SCPI_SYSTEM_PARITY_EVEN = 0,
  SCPI_SYSTEM_PARITY_NONE = 1,
  SCPI_SYSTEM_PARITY_ODD = 2,
  SCPI_SYSTEM_PARITY_ONE = 3,
  SCPI_SYSTEM_PARITY_CHOICE_MAX = 0xffff,
} scpi_system_parity_choice;
typedef enum __attribute__((packed)) scpi_tcode_format_choice {
  SCPI_SOURCE_PTIME_F1 = 0,
  SCPI_SOURCE_PTIME_F2 = 1,
} scpi_tcode_format_choice;
typedef struct scpi_path {
  scpi_child_list* list;
  int16_t count;
  uint16_t words[7];
} scpi_path;
struct status_model;
typedef enum __attribute__((packed)) scpi_call_responding {
  SCPI_CALL_NO_RESPONSE = 0,
  SCPI_CALL_RESPONDING = 1,
  SCPI_CALL_INDEFINITE = 2,
} scpi_call_responding;
typedef enum __attribute__((packed)) scpi_message_unit_result {
  SCPI_STATUS_NO_PARAMETERS = -100,
  SCPI_STATUS_SKIPPED_END = -101,
} scpi_message_unit_result;
typedef enum __attribute__((packed)) scpi_handler_action {
  SCPI_HANDLER_CALL_TRIGGER = -62,
  SCPI_HANDLER_RESET_PATH = -61,
  SCPI_HANDLER_SESSION_END = -60,
} scpi_handler_action;
typedef struct scpi_call {
  scpi_node* node;
  uint16_t query;
  scpi_arena* arena;
  uint8_t* parameters;
  uint8_t* response;
  struct scpi_port* input;
  struct scpi_port* output;
  struct status_model* status;
  uint32_t
      result;
  scpi_child_list*
      main_tree;
  scpi_child_list*
      common_list;
  scpi_call_responding responding;
  uint8_t field_2b[9];
  uint16_t field_34;
  uint32_t
      last_argument;
} scpi_call;
typedef char scpi_response_text[0x11a];
typedef int16_t scpi_response_list[32];
typedef double robin_overflow_counts[3];
typedef int32_t scpi_staged_values[3];
typedef int16_t robin_point_record[80];
typedef struct scpi_context {
  struct scpi_port* input;
  uint16_t word;
  scpi_path* path;
  scpi_call* call;
  scpi_arena* arena;
  scpi_child_list* main_tree;
  scpi_child_list* common_list;
  uint8_t field_1a[4];
  uint32_t field_1e;
} scpi_context;
typedef struct scpi_array {
  int32_t count;
  void* values;
} scpi_array;
typedef struct scpi_resolution_array {
  int32_t count;
  double* values;
  int16_t* resolutions;
} scpi_resolution_array;
typedef struct scpi_block {
  uint32_t length;
  void* data;
} scpi_block;
typedef enum __attribute__((packed)) scpi_array_kind {
  SCPI_ARRAY_BLOCK = 0,
  SCPI_ARRAY_DOUBLES = 1,
  SCPI_ARRAY_SHORTS = 2
} scpi_array_kind;
typedef struct scpi_array_record {
  scpi_array_kind kind;
  uint8_t unused;
  void* array;
} scpi_array_record;
typedef struct scpi_precise_double {
  double value;
  char
      to_digits;
  uint8_t unused;
  int16_t precision;
} scpi_precise_double;
typedef struct scpi_float_resolution {
  float value;
  int16_t resolution;
} scpi_float_resolution;
typedef struct status_register {
  uint16_t condition;
  uint16_t
      negative_transition;
  uint16_t positive_transition;
  uint16_t enable;
  uint16_t event;
  struct status_register* parent;
  int16_t parent_bit;
} status_register;
typedef enum __attribute__((packed)) installer_status_condition {
  INSTALLER_STATUS_NONE = 0,
  INSTALLER_STATUS_COMMUNICATION_ERROR = 1,
  INSTALLER_STATUS_PARITY_ERROR = 2,
  INSTALLER_STATUS_FRAMING_ERROR = 3,
  INSTALLER_STATUS_INPUT_OVERRUN = 4,
} installer_status_condition;
typedef enum __attribute__((packed)) status_condition_kind {
  STATUS_KIND_EVENT_SET = 0,
  STATUS_KIND_SET = 1,
  STATUS_KIND_CLEAR = 2,
  STATUS_KIND_ERROR = 3,
  STATUS_KIND_NOTHING = 4,
  STATUS_CONDITION_KIND_MIN = -0x8000,
} status_condition_kind;
typedef struct status_condition {
  status_condition_kind kind;
  int16_t register_index;
  int16_t bit;
} status_condition;
typedef enum __attribute__((packed)) status_condition_code {
  STATUS_SCPI_NO_MEMORY = -56,
  STATUS_SCPI_NUMERIC_DATA_ERROR = -55,
  STATUS_SCPI_GET_NOT_ALLOWED =
      -54,
  STATUS_SCPI_SUFFIX_TOO_LONG = -53,
  STATUS_SCPI_TOO_MUCH_DATA = -52,
  STATUS_SCPI_DATA_TYPE_ERROR = -51,
  STATUS_SCPI_EXPRESSION_NOT_ALLOWED =
      -50,
  STATUS_SCPI_BLOCK_NOT_ALLOWED = -49,
  STATUS_SCPI_STRING_NOT_ALLOWED = -48,
  STATUS_SCPI_CHARACTER_NOT_ALLOWED = -47,
  STATUS_SCPI_NUMERIC_NOT_ALLOWED = -46,
  STATUS_SCPI_EXPONENT_TOO_LARGE = -45,
  STATUS_SCPI_MACRO_EXECUTION_ERROR = -44,
  STATUS_SCPI_INVALID_SEPARATOR = -43,
  STATUS_SCPI_MACRO_RECURSION = -42,
  STATUS_SCPI_INSIDE_MACRO = -41,
  STATUS_SCPI_FORMAT_FAILED =
      -40,
  STATUS_SCPI_INVALID_CHARACTER = -39,
  STATUS_SCPI_EXTRA_PARAMETER = -38,
  STATUS_SCPI_MISSING_PARAMETER = -37,
  STATUS_SCPI_MACRO_HEADER_NOT_FOUND = -36,
  STATUS_SCPI_ILLEGAL_MACRO_LABEL = -35,
  STATUS_SCPI_MACRO_REDEFINITION =
      -34,
  STATUS_SCPI_HEADER_LEAF =
      -33,
  STATUS_SCPI_UNDEFINED_HEADER = -32,
  STATUS_SCPI_INVALID_SUFFIX = -31,
  STATUS_SCPI_PARAMETER_DOLLAR =
      -30,
  STATUS_SCPI_NO_LIST =
      -28,
  STATUS_SCPI_ILLEGAL_PARAMETER_VALUE = -27,
  STATUS_SCPI_EXPRESSION_ERROR = -24,
  STATUS_SCPI_TOO_MANY_DIGITS = -23,
  STATUS_SCPI_STRING_ERROR = -22,
  STATUS_SCPI_INVALID_STRING = -21,
  STATUS_SCPI_INVALID_DIGIT = -20,
  STATUS_SCPI_INVALID_RADIX = -19,
  STATUS_SCPI_INVALID_BLOCK = -18,
  STATUS_SCPI_INVALID_NUMBER = -17,
  STATUS_SCPI_MNEMONIC_TOO_LONG = -16,
  STATUS_SCPI_QUERY_AFTER_INDEFINITE =
      -15,
  STATUS_SCPI_QUERY_DEADLOCKED = -14,
  STATUS_SCPI_QUERY_INTERRUPTED = -13,
  STATUS_SCPI_QUERY_UNTERMINATED = -12,
  STATUS_SCPI_DATA_OUT_OF_RANGE = -11,
  STATUS_SCPI_QUERY_ERROR = -10,
  STATUS_SCPI_SUFFIX_NOT_ALLOWED = -9,
  STATUS_SCPI_EXECUTION_ERROR = -8,
  STATUS_SCPI_COMMAND_ERROR = -7,
  STATUS_SCPI_SYNTAX_ERROR = -6,
  STATUS_SCPI_OUT_OF_MEMORY = -5,
  STATUS_ESR_QUERY_ERROR = -4,
  STATUS_ESR_DEVICE_ERROR = -3,
  STATUS_ESR_EXECUTION_ERROR = -2,
  STATUS_ESR_COMMAND_ERROR = -1,
  STATUS_NO_CONDITION = 0,
  STATUS_PARAMETER_NOT_ALLOWED = 0x01,
  STATUS_MISSING_PARAMETER = 0x02,
  STATUS_UNDEFINED_HEADER = 0x03,
  STATUS_INVALID_SUFFIX = 0x04,
  STATUS_INVALID_STRING_DATA = 0x05,
  STATUS_EXECUTION_ERROR = 0x06,
  STATUS_PARAMETER_ERROR = 0x07,
  STATUS_SETTINGS_CONFLICT = 0x08,
  STATUS_DATA_OUT_OF_RANGE = 0x09,
  STATUS_TOO_MUCH_DATA = 0x0a,
  STATUS_ILLEGAL_PARAMETER_VALUE = 0x0b,
  STATUS_DATA_CORRUPT_OR_STALE = 0x0c,
  STATUS_HARDWARE_MISSING = 0x0d,
  STATUS_DEVICE_SPECIFIC_ERROR = 0x0e,
  STATUS_SYSTEM_ERROR = 0x0f,
  STATUS_MEMORY_ERROR = 0x10,
  STATUS_CONFIGURATION_LOST = 0x11,
  STATUS_SELFTEST_FAILED = 0x12,
  STATUS_COMMUNICATION_ERROR = 0x13,
  STATUS_PARITY_ERROR = 0x14,
  STATUS_FRAMING_ERROR = 0x15,
  STATUS_INPUT_OVERRUN = 0x16,
  STATUS_POWER_ON = 0x19,
  STATUS_LOCKED_SET = 0x1a,
  STATUS_LOCKED_CLEARED = 0x1b,
  STATUS_POSITION_HOLD_SET =
      0x1c,
  STATUS_POSITION_HOLD_CLEARED = 0x1d,
  STATUS_SATELLITES_SUFFICIENT_SET =
      0x1e,
  STATUS_SATELLITES_SUFFICIENT_CLEARED = 0x1f,
  STATUS_LOG_ALMOST_FULL_SET = 0x20,
  STATUS_LOG_ALMOST_FULL_CLEARED = 0x21,
  STATUS_FIRST_SATELLITE_SET =
      0x22,
  STATUS_FIRST_SATELLITE_CLEARED = 0x23,
  STATUS_OVEN_WARMED_SET = 0x24,
  STATUS_OVEN_WARMED_CLEARED = 0x25,
  STATUS_DATE_TIME_VALID_SET = 0x26,
  STATUS_DATE_TIME_VALID_CLEARED = 0x27,
  STATUS_HOLDING_SET = 0x28,
  STATUS_HOLDING_CLEARED = 0x29,
  STATUS_WAITING_SET = 0x2a,
  STATUS_WAITING_CLEARED = 0x2b,
  STATUS_RECOVERING_SET = 0x2c,
  STATUS_RECOVERING_CLEARED = 0x2d,
  STATUS_HOLDOVER_THRESHOLD_SET =
      0x2e,
  STATUS_HOLDOVER_THRESHOLD_CLEARED = 0x2f,
  STATUS_SELFTEST_FAILURE_SET = 0x34,
  STATUS_SELFTEST_FAILURE_CLEARED = 0x35,
  STATUS_PLUS_15V_SET = 0x36,
  STATUS_PLUS_15V_CLEARED = 0x37,
  STATUS_MINUS_15V_SET = 0x38,
  STATUS_MINUS_15V_CLEARED = 0x39,
  STATUS_PLUS_5V_SET = 0x3a,
  STATUS_PLUS_5V_CLEARED = 0x3b,
  STATUS_PRIMARY_OVEN_SET =
      0x3c,
  STATUS_PRIMARY_OVEN_CLEARED = 0x3d,
  STATUS_SECONDARY_OVEN_SET =
      0x3e,
  STATUS_SECONDARY_OVEN_CLEARED = 0x3f,
  STATUS_EFC_NEAR_LIMIT_SET =
      0x40,
  STATUS_EFC_NEAR_LIMIT_CLEARED = 0x41,
  STATUS_EFC_AT_LIMIT_SET = 0x42,
  STATUS_EFC_AT_LIMIT_CLEARED = 0x43,
  STATUS_GPS_PPS_FAILURE_SET = 0x44,
  STATUS_GPS_PPS_FAILURE_CLEARED = 0x45,
  STATUS_GPS_FAILURE_SET = 0x46,
  STATUS_GPS_FAILURE_CLEARED = 0x47,
  STATUS_TIME_INTERVAL_ERROR = 0x48,
  STATUS_EEPROM_WRITE_FAILURE = 0x49,
  STATUS_INTERNAL_REFERENCE_SET =
      0x4a,
  STATUS_INTERNAL_REFERENCE_CLEARED = 0x4b,
  STATUS_TIME_SET = 0x4c,
  STATUS_USER_REPORTED_SET = 0x4d,
  STATUS_USER_REPORTED_CLEARED = 0x4e,
} status_condition_code;
typedef enum __attribute__((packed)) status_byte_bit {
  STATUS_BYTE_REQUEST_SERVICE = 0x40,
} status_byte_bit;
typedef struct status_error_entry {
  int16_t code;
  uint32_t value;
} status_error_entry;
typedef struct status_error_queue {
  int16_t head;
  int16_t tail;
  struct status_model* status;
  int16_t size;
  status_error_entry entries[];
} status_error_queue;
typedef struct status_register_layout {
  uint8_t parent_index;
  uint8_t unused;
  uint16_t parent_bit;
  uint16_t maximum;
  uint16_t minimum;
  uint16_t defined_bits;
  uint32_t* enable;
  uint32_t* positive;
  uint32_t* negative;
} status_register_layout;
typedef struct installer_status_register_layout {
  uint8_t parent_index;
  uint8_t unused;
  uint16_t parent_bit;
  uint16_t maximum;
  uint16_t minimum;
  uint16_t defined_bits;
} installer_status_register_layout;
typedef enum __attribute__((packed)) status_register_mask {
  STATUS_MASK_ENABLE = 0,
  STATUS_MASK_POSITIVE_TRANSITION = 1,
  STATUS_MASK_NEGATIVE_TRANSITION = 2,
} status_register_mask;
typedef enum __attribute__((packed)) status_preset_form {
  STATUS_PRESET_SCPI = 0,
  STATUS_PRESET_ALARM = 1,
} status_preset_form;
typedef struct status_model {
  int16_t register_count;
  scpi_port* output;
  status_error_queue* queue;
  status_condition* conditions;
  int32_t
      field_0e;
  status_register* registers[7];
} status_model;
typedef struct oncore_time_fields {
  uint8_t hour;
  uint8_t minute;
  uint8_t second;
} oncore_time_fields;
typedef struct oncore_gmt_offset_fields {
  uint8_t sign;
  uint8_t hours;
  int8_t minutes;
} oncore_gmt_offset_fields;
typedef struct oncore_date_fields {
  uint8_t month;
  uint8_t day;
  uint16_t year;
} oncore_date_fields;
typedef struct oncore_position_fields {
  int32_t latitude;
  int32_t longitude;
  int32_t height_gps;
  int32_t height_msl;
} oncore_position_fields;
typedef struct oncore_hold_position_fields {
  int32_t latitude;
  int32_t longitude;
  int32_t height;
} oncore_hold_position_fields;
typedef struct oncore_extension_fields {
  uint16_t gdop;
  uint16_t pdop;
  uint16_t hdop;
  uint16_t vdop;
  uint16_t tdop;
  int16_t magnetic_variation;
  int16_t velocity_north;
  int16_t velocity_east;
  int16_t velocity_up;
  uint16_t correction_age;
  int32_t ecef_x;
  int32_t ecef_y;
  int32_t ecef_z;
  uint8_t ura[6];
  int16_t least_squares_inverse[10];
  int16_t clock_bias;
  uint16_t oscillator_offset;
} oncore_extension_fields;
typedef struct efc_ring {
  uint8_t start_ptr;
  uint8_t stop_ptr;
  uint8_t loop_settled;
  uint8_t field_003;
  uint16_t sample_count;
  int16_t field_006;
  uint16_t summed_count;
  float averages[64];
  uint8_t weights[64];
  float times[64];
  float logs[64];
  float efc_sum;
  int32_t field_34e;
  float drift;
  int32_t field_356;
  float fit_a;
  float fit_b;
  float fit_c;
} efc_ring;
typedef enum __attribute__((packed)) aging_fit_mode {
  AGING_FIT_CONSTANT = 0,
  AGING_FIT_FEW = 1,
  AGING_FIT_LOG = 2,
  AGING_FIT_LINE = 3,
  AGING_FIT_HALVES = 4,
} aging_fit_mode;
typedef struct aging_curve_state {
  aging_fit_mode mode;
  uint8_t minimum_weight;
  uint32_t oldest_time;
  uint32_t newest_time;
  int32_t oldest_index;
  int32_t newest_index;
  float a;
  float b;
  float c;
  float c_step;
  float rms;
  float predicted_uncertainty;
} aging_curve_state;
typedef struct regression_record {
  uint8_t minimum_weight;
  uint8_t field_01;
  float* x;
  float* y;
  uint8_t* weights;
  float slope;
  float intercept;
  float rms;
} regression_record;
typedef struct three_point_fit {
  float* x;
  float* y;
  float vertex_x;
  float vertex_y;
} three_point_fit;
typedef struct oncore_channel_status {
  uint8_t satellite;
  oncore_channel_mode mode;
  uint8_t signal_strength;
  uint8_t status;
} oncore_channel_status;
typedef struct oncore_status_fields {
  oncore_date_fields date;
  time_of_day time;
  uint32_t fraction;
  int32_t latitude;
  int32_t longitude;
  int32_t height_gps;
  int32_t height_msl;
  uint16_t velocity;
  uint16_t heading;
  uint16_t dop;
  uint8_t pad_22;
  oncore_dop_type dop_type;
  uint8_t visible_count;
  uint8_t tracked_count;
  oncore_channel_status channels[6];
  oncore_receiver_status receiver_status;
} oncore_status_fields;
typedef struct oncore_visible_satellite {
  uint8_t satellite;
  uint8_t pad_1;
  int16_t doppler;
  uint8_t elevation;
  uint8_t pad_5;
  uint16_t azimuth;
  oncore_health health;
  uint8_t pad_9;
} oncore_visible_satellite;
typedef struct oncore_visibility_fields {
  uint8_t count;
  uint8_t pad_1;
  oncore_visible_satellite satellites[12];
} oncore_visibility_fields;
typedef struct oncore_xdop_combination {
  uint16_t xdop;
  uint8_t satellites[6];
} oncore_xdop_combination;
typedef struct oncore_xdop_table_fields {
  oncore_xdop_type type;
  uint8_t count;
  uint8_t mode;
  oncore_xdop_combination combinations[9];
} oncore_xdop_table_fields;
typedef struct oncore_almanac {
  uint8_t valid;
  uint8_t week;
  uint8_t time;
  uint8_t satellite_count;
  uint32_t satellites;
} oncore_almanac;
typedef struct oncore_almanac_status_fields {
  oncore_almanac ram;
  oncore_almanac eeprom;
} oncore_almanac_status_fields;
typedef struct oncore_correction_channel {
  uint8_t satellite;
  uint8_t pad_1;
  int32_t range_correction;
  int16_t rate_correction;
  uint8_t issue_of_data;
  uint8_t pad_9;
} oncore_correction_channel;
typedef struct oncore_corrections_fields {
  int32_t time;
  oncore_correction_channel channels[6];
} oncore_corrections_fields;
typedef struct oncore_raim_channel {
  uint8_t satellite;
  uint8_t pad_1;
  uint32_t time_estimate;
} oncore_raim_channel;
typedef struct oncore_raim_fields {
  uint8_t rate;
  uint8_t raim_on;
  uint8_t pad_02;
  uint16_t alarm_limit;
  oncore_pps_mode pps_mode;
  uint8_t pad_06;
  int32_t pps_rate;
  uint8_t next_month;
  uint8_t next_day;
  uint16_t next_year;
  uint8_t pad_0f;
  uint8_t next_hour;
  uint8_t next_minute;
  uint8_t next_second;
  uint8_t pulse_status;
  oncore_pulse_sync pulse_sync;
  oncore_raim_solution solution_status;
  oncore_raim_status raim_status;
  uint16_t sigma;
  int8_t sawtooth;
  uint8_t pad_1a;
  oncore_raim_channel channels[6];
} oncore_raim_fields;
typedef struct oncore_receiver_id {
  char copyright[34];
  char software_part_number[27];
  char software_version[27];
  char software_revision[27];
  char software_date[27];
  char model_number[27];
  char hardware_part_number[27];
  char serial_number[27];
  char manufacture_date[27];
  char options[27];
} oncore_receiver_id;
typedef struct gps_state {
  uint8_t field_000;
  oncore_time_fields time;
  oncore_gmt_offset_fields gmt_offset;
  uint8_t field_007;
  oncore_date_fields date;
  oncore_position_fields position;
  uint8_t mask_angle;
  oncore_satellite_select satellite_select;
  uint8_t manual_satellites[6];
  oncore_xdop_type xdop_type;
  uint8_t field_025;
  uint16_t xdop_hysteresis;
  uint16_t xdop_threshold;
  uint16_t hdop_threshold;
  uint32_t ignored_satellites;
  uint8_t field_030[0x8e - 0x30];
  uint8_t almanac_update;
  uint8_t field_08f[0xa4 - 0x8f];
  oncore_atmosphere_correction ionospheric_correction;
  oncore_fix_algorithm fix_algorithm;
  oncore_hold_position_fields hold_position;
  oncore_height_type hold_height_type;
  uint8_t field_0b3;
  uint8_t position_hold;
  uint8_t field_0b5[0xbb - 0xb5];
  uint8_t altitude_hold;
  oncore_time_mode utc_time;
  uint8_t field_0bd;
  int16_t epoch_offset;
  int32_t pps_offset;
  int32_t pps_cable_delay;
  uint8_t field_0c8;
  oncore_application_type application_type;
  uint8_t position_fix_threshold;
  uint8_t differential_output_threshold;
  gps_status_arrival status_received;
  uint8_t status_rate;
  oncore_status_fields status;
  uint8_t field_10d;
  uint8_t reference_qualified;
  gps_sync_status status_reported;
  uint8_t visibility_received;
  uint8_t field_111;
  oncore_visibility_fields visibility;
  uint8_t field_18c;
  oncore_xdop_table_fields xdop_table;
  uint8_t field_1d8[2];
  oncore_almanac_status_fields almanac;
  uint8_t field_1ea[0x2a8 - 0x1ea];
  oncore_corrections_fields corrections;
  double correction_average;
  double correction_deviation;
  uint8_t field_2f8[2];
  uint8_t raim_received;
  oncore_raim_fields raim;
  oncore_leap_pending leap_second_pending;
  uint8_t field_33b;
  uint16_t self_test;
  uint8_t field_33e[0x344 - 0x33e];
  oncore_extension_fields extension;
  uint8_t field_382[0x3ec - 0x382];
  oncore_fix_mode fix_mode;
  uint8_t field_3ed;
  uint8_t receiver_id_received;
  oncore_receiver_id receiver_id;
  uint8_t field_504[2];
  uint32_t average_count;
  double average_latitude;
  double average_longitude;
  double average_height_gps;
  double average_height_msl;
  uint8_t reference_valid;
  uint8_t pps_dead;
  gps_sync_status status_code;
  gps_reference_override reference_valid_override;
  uint32_t validation_start;
  uint8_t field_532[2];
  gps_sync_status status_code_reset;
  uint8_t field_535[5];
  uint8_t surveying;
  gps_raim_assessment
      raim_assessment;
  uint8_t pps_check_disabled;
  uint8_t receiver_health_failed;
  uint8_t command_monitor_enabled;
  gps_command_monitor_state command_monitor_state;
  gps_script_step** command_monitor_query;
  uint32_t command_monitor_time;
  uint8_t command_monitor_error;
  uint8_t command_monitor_failed;
  uint8_t status_monitor_enabled;
  gps_status_monitor_state
      status_monitor_state;
  uint32_t status_monitor_time;
  uint32_t status_last_time;
  uint8_t status_repeat_count;
  uint8_t status_monitor_timed_out;
  uint8_t status_monitor_failed;
  uint8_t field_557;
  uint8_t raim_option;
  uint8_t field_559;
} gps_state;
typedef enum __attribute__((packed)) fpga_bit_index {
  FPGA_BIT_MODE = 0,
  FPGA_BIT_PRESET = 1,
  FPGA_BIT_START = 2,
  FPGA_BIT_REFERENCE = 3,
  FPGA_BIT_ADDRESS = 4,
  FPGA_BIT_REGISTER_2_BIT_0 = 5,
  FPGA_BIT_REGISTER_2_BIT_1 = 6,
  FPGA_BIT_REGISTER_2_BIT_2 = 7,
  FPGA_BIT_REGISTER_2_BIT_3 = 8,
  FPGA_BIT_SYNC = 9,
} fpga_bit_index;
typedef enum __attribute__((packed)) fpga_mode {
  FPGA_MODE_COUNT = 0,
  FPGA_MODE_REFERENCES = 3,
} fpga_mode;
typedef enum __attribute__((packed)) fpga_register {
  FPGA_REGISTER_STATUS = 0x00,
  FPGA_REGISTER_INTERPOLATOR = 0x10,
  FPGA_REGISTER_COUNT_LOW = 0x12,
  FPGA_REGISTER_COUNT_MIDDLE = 0x14,
  FPGA_REGISTER_COUNT_HIGH = 0x16,
} fpga_register;
typedef enum __attribute__((packed)) interpolator_reference {
  INTERPOLATOR_REFERENCE_LOW = 0,
  INTERPOLATOR_REFERENCE_HIGH = 1,
} interpolator_reference;
typedef enum __attribute__((packed)) interval_arm_mode {
  INTERVAL_ARM_CALIBRATE = 0,
  INTERVAL_ARM_PLAIN = 1,
  INTERVAL_ARM_SYNC = 2,
} interval_arm_mode;
typedef enum __attribute__((packed)) fpga_configuration_index {
  FPGA_CONFIGURATION_COUNTER = 0,
  FPGA_CONFIGURATION_LAST = 1,
} fpga_configuration_index;
typedef enum __attribute__((packed)) fpga_chip {
  FPGA_CHIP_FIRST = 1,
  FPGA_CHIP_SECOND = 2,
} fpga_chip;
typedef struct fpga_configuration_entry {
  uint8_t* start;
  uint8_t* end;
} fpga_configuration_entry;
typedef struct fpga_configuration_table {
  uint8_t last;
  uint8_t field_01;
  fpga_configuration_entry entries[1];
} fpga_configuration_table;
typedef enum __attribute__((packed)) pll_stage_result {
  PLL_STAGE_RESULT_RUNNING = 0,
  PLL_STAGE_RESULT_DONE = 1,
  PLL_STAGE_RESULT_FAILED = 2,
} pll_stage_result;
typedef enum __attribute__((packed)) pll_powerup_state {
  PLL_POWERUP_START = 0,
  PLL_POWERUP_INNER_OVEN = 1,
  PLL_POWERUP_OUTER_OVEN = 2,
  PLL_POWERUP_WAITING_FOR_GPS = 3,
  PLL_POWERUP_COARSE = 4,
  PLL_POWERUP_FINE = 5,
  PLL_POWERUP_WAITING = 6,
  PLL_POWERUP_LEAP_SECONDS = 7,
} pll_powerup_state;
typedef enum __attribute__((packed)) pll_reference_check_state {
  PLL_REFERENCE_START = 0,
  PLL_REFERENCE_FIRST = 1,
  PLL_REFERENCE_AGAIN = 2,
} pll_reference_check_state;
typedef enum __attribute__((packed)) pll_startup_state {
  PLL_STARTUP_SETTLING = 1,
  PLL_STARTUP_WAITING_FOR_HISTORY = 2,
  PLL_STARTUP_LENGTHENING = 3,
} pll_startup_state;
typedef enum __attribute__((packed)) pll_normal_state {
  PLL_NORMAL_RUNNING = 1,
} pll_normal_state;
typedef enum __attribute__((packed)) pll_holdover_state {
  PLL_HOLDOVER_START = 0,
  PLL_HOLDOVER_HOLDING = 1,
} pll_holdover_state;
typedef enum __attribute__((packed)) pll_recovery_state {
  PLL_RECOVERY_WAITING = 0,
  PLL_RECOVERY_FINE = 1,
  PLL_RECOVERY_CHECK_DELAY = 3,
  PLL_RECOVERY_LEAP_ACK = 4,
  PLL_RECOVERY_CLOCK_CHECK = 5,
} pll_recovery_state;
typedef enum __attribute__((packed)) pll_coarse_state {
  PLL_COARSE_SYNC = 0,
  PLL_COARSE_SETTLE = 1,
  PLL_COARSE_CALIBRATE = 2,
  PLL_COARSE_FIRST = 3,
  PLL_COARSE_SECOND = 4,
} pll_coarse_state;
typedef enum __attribute__((packed)) pll_aging_state {
  PLL_AGING_START = 0,
  PLL_AGING_SETTLING = 1,
  PLL_AGING_IDLE = 2,
  PLL_AGING_COLLECTING = 3,
} pll_aging_state;
typedef enum __attribute__((packed)) pll_gps_diag_state {
  PLL_GPS_DIAG_RESET_SEND = 0,
  PLL_GPS_DIAG_RESET_ACK = 1,
  PLL_GPS_DIAG_TEST_SEND = 2,
  PLL_GPS_DIAG_TEST_ACK = 3,
  PLL_GPS_DIAG_SETTLE = 4,
  PLL_GPS_DIAG_RUN = 5,
} pll_gps_diag_state;
typedef enum __attribute__((packed)) pll_gps_init_state {
  PLL_GPS_INIT_START = 0x00,
  PLL_GPS_INIT_ACK = 0x01,
  PLL_GPS_INIT_UTC_SEND = 0x02,
  PLL_GPS_INIT_UTC_ACK = 0x03,
  PLL_GPS_INIT_MASK_ANGLE_SEND = 0x04,
  PLL_GPS_INIT_MASK_ANGLE_ACK = 0x05,
  PLL_GPS_INIT_ANTENNA_DELAY_SEND = 0x06,
  PLL_GPS_INIT_ANTENNA_DELAY_ACK = 0x07,
  PLL_GPS_INIT_IGNORE_SEND = 0x08,
  PLL_GPS_INIT_IGNORE_ACK = 0x09,
  PLL_GPS_INIT_POSITION_SEND = 0x0a,
  PLL_GPS_INIT_POSITION_ACK = 0x0b,
  PLL_GPS_INIT_HOLD_OFF_SEND = 0x0c,
  PLL_GPS_INIT_HOLD_OFF_ACK = 0x0d,
  PLL_GPS_INIT_SURVEY = 0x0e,
  PLL_GPS_INIT_SURVEY_POSITION_SEND = 0x0f,
  PLL_GPS_INIT_SURVEY_POSITION_ACK = 0x10,
  PLL_GPS_INIT_DONE = 0x11,
} pll_gps_init_state;
typedef enum __attribute__((packed)) pll_leap_check_state {
  PLL_LEAP_CHECK_START = 0,
  PLL_LEAP_CHECK_PENDING_SEND = 1,
  PLL_LEAP_CHECK_PENDING_ACK = 2,
  PLL_LEAP_CHECK_WAIT = 3,
} pll_leap_check_state;
typedef enum __attribute__((packed)) pll_leap_ack_state {
  PLL_LEAP_ACK_IDLE = 0,
  PLL_LEAP_ACK_CHECK = 1,
  PLL_LEAP_ACK_MODE_SEND = 2,
  PLL_LEAP_ACK_MODE_ACK = 3,
  PLL_LEAP_ACK_SWITCH_SEND = 4,
  PLL_LEAP_ACK_SWITCH_ACK = 5,
  PLL_LEAP_ACK_BACK_SEND = 6,
  PLL_LEAP_ACK_BACK_ACK = 7,
} pll_leap_ack_state;
typedef enum __attribute__((packed)) pll_screen_mode {
  PLL_MODE_NONE = 0,
  PLL_MODE_HOLDOVER_MANUAL = 1,
  PLL_MODE_HOLDOVER = 2,
  PLL_MODE_RECOVERY = 3,
  PLL_MODE_POWERUP = 4,
  PLL_MODE_LOCKED = 5,
} pll_screen_mode;
typedef enum __attribute__((packed)) pll_powerup_suffix {
  PLL_POWERUP_SUFFIX_NONE = 0,
  PLL_POWERUP_SUFFIX_WARM_UP = 1,
  PLL_POWERUP_SUFFIX_GPS_ACQUISITION = 2,
  PLL_POWERUP_SUFFIX_COARSE = 3,
  PLL_POWERUP_SUFFIX_FINE_FREQUENCY = 4,
  PLL_POWERUP_SUFFIX_PHASE_ALIGNMENT = 5,
  PLL_POWERUP_SUFFIX_LEAP_SECOND = 6,
} pll_powerup_suffix;
typedef enum __attribute__((packed)) pll_recovery_suffix {
  PLL_RECOVERY_SUFFIX_NONE = 0,
  PLL_RECOVERY_SUFFIX_FINE_FREQUENCY = 1,
  PLL_RECOVERY_SUFFIX_PHASE_ALIGNMENT = 2,
} pll_recovery_suffix;
typedef enum __attribute__((packed)) frequency_figure_of_merit {
  FFOM_STABILIZED = 0,
  FFOM_STABILIZING = 1,
  FFOM_HOLDOVER = 2,
  FFOM_UNLOCKED = 3,
} frequency_figure_of_merit;
typedef enum __attribute__((packed)) gps_ack_awaited_kind {
  GPS_ACK_NONE = 0,
  GPS_ACK_INIT = 1,
  GPS_ACK_LEAP_ACK = 2,
  GPS_ACK_LEAP_CHECK = 3,
  GPS_ACK_COMMAND = 4,
  GPS_ACK_SELFTEST = 5,
} gps_ack_awaited_kind;
typedef struct pll_state {
  pll_stage stage;
  pll_stage previous_stage;
  uint8_t powerup_countdown;
  pll_powerup_state powerup_state;
  uint8_t powerup_reference_lost;
  uint8_t field_005;
  pll_reference_check_state
      reference_check_state;
  uint8_t field_007[5];
  pll_startup_state startup_state;
  uint8_t field_00d;
  pll_normal_state normal_state;
  uint8_t field_00f;
  pll_holdover_state holdover_state;
  pll_hold_cause hold_causes;
  uint8_t manual;
  uint8_t ti_limit_override;
  uint8_t
      recovery_countdown;
  pll_recovery_state recovery_state;
  pll_coarse_state coarse_state;
  pll_fine_state fine_state;
  uint8_t frequency_adjusted;
  uint8_t fine_index;
  uint16_t fine_retries;
  float fine_d;
  pll_aging_state
      aging_state;
  uint8_t field_021[3];
  pll_gps_diag_state gps_diag_state;
  uint8_t gps_diag_substate;
  pll_gps_init_state
      gps_init_state;
  uint8_t field_027;
  uint16_t leap_check_timer;
  uint8_t leap_check_requested;
  pll_leap_check_state leap_check_state;
  pll_leap_ack_state leap_ack_state;
  uint8_t leap_ack_requested;
  uint8_t leap_ack_done;
  uint8_t field_02f;
  uint8_t
      leap_ack_again;
  uint8_t field_031;
  float efc;
  float tfom;
  float predicted_uncertainty;
  uint8_t field_03e[8];
  float frequency_tolerance;
  efc_ring efc_history;
  float ti_filtered;
  float efc_base;
  float loop_time_constant;
  uint32_t holdover_start_time;
  uint32_t holdover_start_date;
  uint8_t led_gps_lock;
  uint8_t led_holdover;
  uint8_t led_tmh_valid;
  uint8_t field_3c7;
  uint32_t holdover_duration;
  uint32_t reference_uptime;
  uint8_t reference_seconds;
  fpga_configuration_index
      fpga_configuration;
  uint8_t fpga_loaded;
  uint8_t loop_running;
  uint8_t sync_requested;
  uint8_t field_3d5;
} pll_state;
typedef struct gps_statistics {
  uint16_t received;
  uint16_t sent;
  uint16_t jammed;
  uint16_t sent_errors;
  uint16_t received_errors;
  uint16_t jam_errors;
  uint16_t successes;
  uint16_t field_0e;
  uint16_t rejects;
  uint16_t timeouts;
  uint16_t busy;
  uint16_t aborts;
  uint16_t no_command;
  uint16_t no_query;
  uint16_t unknown_command;
  uint16_t unknown_sender;
  uint16_t commands_sent;
  uint16_t responses_read;
  uint16_t e_retries;
  uint16_t t_retries;
  uint16_t raim_detected;
  uint16_t raim_alarms;
  uint16_t unknown_response;
  uint16_t frame_errors;
  uint16_t checksum_errors;
  uint16_t command_monitor_failures;
  uint16_t status_monitor_failures;
} gps_statistics;
typedef struct exception_record {
  uint8_t pending;
  char name[5];
  uint16_t sr;
  uint32_t pc;
  uint16_t vector;
  uint32_t address;
} exception_record;
typedef struct mutex {
  uint32_t field_00;
  uint32_t exchange;
  uint32_t owner;
  int32_t holds;
  uint32_t field_10;
  uint32_t field_14;
} mutex;
typedef void spoo_function(uint32_t a, uint32_t b, uint32_t c);
typedef struct klok_entry {
  struct klok_entry* next;
  uint32_t time;
  uint32_t date;
  uint32_t period_time;
  uint32_t period_date;
  spoo_function* function;
  int16_t event_class;
} klok_entry;
typedef enum __attribute__((packed)) log_event_code {
  LOG_CLEARED = 0x00,
  LOG_POWER_ON = 0x01,
  LOG_REBOOT = 0x02,
  LOG_SURVEY_STARTED = 0x03,
  LOG_POSITION_HOLD_STARTED = 0x04,
  LOG_EXT_LOCK_STARTED = 0x05,
  LOG_GPS_LOCK_STARTED = 0x06,
  LOG_HOLDOVER_MANUAL = 0x07,
  LOG_HOLDOVER_EXT = 0x08,
  LOG_HOLDOVER_INVALID_EXT_PPS = 0x09,
  LOG_HOLDOVER_GPS = 0x0a,
  LOG_HOLDOVER_INVALID_GPS_PPS = 0x0b,
  LOG_HOLDOVER_NOT_TRACKING = 0x0c,
  LOG_HOLDOVER_RAIM_ALARM = 0x0d,
  LOG_HOLDOVER_GPS_ALARM = 0x0e,
  LOG_HOLDOVER_HW_ERROR = 0x0f,
  LOG_HOLDOVER_TI_ERROR = 0x10,
  LOG_HOLDOVER_TI_LIMIT = 0x11,
  LOG_HOLDOVER_TEMPORARY = 0x12,
  LOG_HOLDOVER_SELECTING_PPS = 0x13,
  LOG_HOLDOVER_STARTED = 0x14,
  LOG_SPECIFICATIONS_EXCEEDED = 0x15,
  LOG_HARDWARE_FAILURE = 0x16,
  LOG_SELFTEST_FAILED = 0x17,
  LOG_EEPROM_SAVE_FAILED = 0x18,
  LOG_OUT_OF_EVENT_BUFFERS = 0x19,
  LOG_SYSTEM_PRESET = 0x1a,
} log_event_code;
typedef struct log_entry {
  uint32_t time;
  uint32_t date;
  char* format;
  int32_t argument_1;
  int32_t argument_2;
} log_entry;
typedef struct log_page {
  uint16_t write_count;
  uint16_t
      checksum;
  log_entry entries[3];
} log_page;
typedef struct fpga_bit {
  uint8_t reg;
  uint8_t mask;
  uint8_t is_flag;
  uint8_t field_3;
} fpga_bit;
typedef struct interpolator_calibration {
  uint8_t initialized;
  uint8_t calibrated;
  uint8_t hdac_2;
  uint8_t hdac_3;
  uint8_t result_valid;
  uint8_t result_hdac_2;
  uint8_t result_hdac_3;
  uint8_t reading_low;
  uint8_t reading_high;
} interpolator_calibration;
typedef struct scpi_setting_param {
  scpi_param_type type;
  uint8_t last_index;
  int8_t* nv_widths;
  int8_t maximum;
  uint8_t field_07;
  void* changed;
  uint8_t* value;
  void* done;
  uint16_t flags;
  gps_request_code gps_request;
  uint8_t field_17;
  void* group_cell;
} scpi_setting_param;
typedef struct scpi_group_cells_fields {
  uint16_t sample;
  uint16_t pulse;
  uint16_t serial_2;
  uint16_t status;
  uint16_t rest;
} scpi_group_cells_fields;
typedef struct scpi_action_param {
  scpi_param_type type;
  uint8_t last_index;
  void* action;
} scpi_action_param;
typedef enum __attribute__((packed)) request_source {
  REQUEST_SOURCE_SCPI = 0,
  REQUEST_SOURCE_SILENT_1 = 1,
  REQUEST_SOURCE_STARTUP = 2,
  REQUEST_SOURCE_SILENT_3 = 3,
  REQUEST_SOURCE_INTERNAL = 4,
  REQUEST_SOURCE_SILENT_TO_GPS = 5,
} request_source;
typedef struct pllc_request {
  uint32_t field_00;
  uint32_t field_04;
  void* param;
  uint8_t index;
  request_source source;
  uint8_t field_0e;
  uint8_t setting;
  uint32_t values[2];
} pllc_request;
typedef uint8_t* oncore_encoder(int32_t* arguments, uint8_t index,
                                uint8_t* out);
typedef uint8_t* oncore_decode_function(uint8_t* cursor, uint8_t* record);
typedef struct oncore_decoder {
  oncore_decode_function* decode;
  uint8_t* record;
} oncore_decoder;
typedef enum __attribute__((packed)) oncore_match_kind {
  ONCORE_MATCH_ANY = 0,
  ONCORE_MATCH_ECHO = 1,
  ONCORE_MATCH_GMT_OFFSET = 2,
  ONCORE_MATCH_HEIGHT = 3,
  ONCORE_MATCH_HOLD_POSITION = 4,
  ONCORE_MATCH_FIX_MODE = 5,
  ONCORE_MATCH_SAME = 6,
  ONCORE_MATCH_USER_DATUM = 7,
  ONCORE_MATCH_NEVER = 8,
  ONCORE_MATCH_CORRECTIONS = 9,
} oncore_match_kind;
typedef enum __attribute__((packed)) gps_match_result {
  GPS_MATCH_OTHER = 0,
  GPS_MATCH_DIFFERS = 1,
  GPS_MATCH_ANSWERED = 2,
} gps_match_result;
typedef enum __attribute__((packed)) oncore_message_kind {
  ONCORE_KIND_EMPTY = 0,
  ONCORE_KIND_SENT = 1,
  ONCORE_KIND_RECEIVED = 2,
  ONCORE_KIND_EXCHANGED = 3,
} oncore_message_kind;
typedef struct oncore_message_entry {
  char* id;
  oncore_message_kind kind;
  uint8_t field_05;
  oncore_encoder* encoders[4];
  uint8_t* query;
  uint8_t
      timeout;
  uint8_t field_1b;
  uint16_t length;
  oncore_match_kind match_kind;
  uint8_t field_1f;
  oncore_decoder
      decoders[3];
} oncore_message_entry;
typedef enum __attribute__((packed)) holdover_limit_setting {
  HOLDOVER_LIMIT_ON = 0,
  HOLDOVER_LIMIT_OFF = 1,
} holdover_limit_setting;
typedef struct nv_settings_fields {
  uint8_t field_00[2];
  int32_t elevation_mask;
  int32_t antenna_delay;
  int32_t douglas_duration;
  uint8_t douglas_duration_infinite;
  uint8_t pad_0f;
  int32_t holdover_status_threshold;
  float limit_threshold;
  float holdover_limit_threshold;
  holdover_limit_setting holdover_limit_state;
  uint8_t douglas_state;
  uint8_t field_1e;
  uint8_t pad_1f;
  int32_t position[3];
  uint32_t ignored_satellites;
  int32_t time_zone[2];
  int32_t prediction_duration;
  uint32_t leap_date;
  int32_t leap_minute_length;
  uint8_t leap_pending;
  uint8_t raim_state[2];
  uint8_t pad_47;
  int32_t raim_threshold[2];
  int32_t holdover_measurement_threshold;
  uint32_t status_enable[7];
  uint32_t status_positive_transition[5];
  uint32_t status_negative_transition[5];
  uint8_t questionable_user;
  uint8_t serial_restricted;
  uint8_t pulse_state;
  uint8_t pad_9b;
  int32_t pulse_period;
  int32_t pulse_start_time[3];
  int32_t pulse_start_date[3];
  int32_t field_b8;
  uint8_t field_bc;
  uint8_t output_state;
  data_format format_data;
  uint8_t memory_save;
  uint8_t douglas_state_powerup;
  timecode_format tcode_format;
  uint8_t gps_utc;
  uint8_t pforth_at_startup;
  uint8_t debug_output;
} nv_settings_fields;
typedef struct interval_reading_fields {
  double value;
  uint8_t valid;
  counter_error errors;
  uint16_t tag;
  uint8_t armed;
} interval_reading_fields;
typedef enum __attribute__((packed)) counter_work_state {
  COUNTER_WORK_DONE = 1,
  COUNTER_WORK_WANTED = 2,
} counter_work_state;
typedef enum __attribute__((packed)) counter_registers_mode {
  COUNTER_REGISTERS_WHEN_WANTED = 1,
} counter_registers_mode;
typedef enum __attribute__((packed)) counter_calibrate_mode {
  COUNTER_CALIBRATE_WHEN_WANTED = 1,
  COUNTER_CALIBRATE_ALWAYS = 3,
} counter_calibrate_mode;
typedef enum __attribute__((packed)) counter_sync_mode {
  COUNTER_SYNC_WHEN_WANTED = 2,
} counter_sync_mode;
typedef struct counter_configuration_fields {
  uint8_t fpga_registers[4];
  double calibration;
  counter_registers_mode registers_mode;
  counter_work_state registers_state;
  counter_calibrate_mode calibrate_mode;
  counter_work_state calibrate_state;
  counter_sync_mode sync_mode;
  counter_work_state sync_state;
  counter_sync_kind sync_kind;
  uint8_t pad_13;
  int32_t sync_count;
  int32_t interpolator_offset;
  int32_t interpolator_scale;
} counter_configuration_fields;
typedef struct preserved_region_fields {
  uint16_t
      checksum;
  preserved_region_restore restore;
  gps_state gps;
  pll_state pll;
  uint8_t values[0x19];
  uint8_t field_94d;
} preserved_region_fields;
typedef struct clock_record {
  uint16_t checksum;
  uint32_t uptime;
  time_of_day time;
  uint32_t date;
  uint8_t month_days[12];
  time_of_day gps_time;
  uint32_t gps_date;
  uint8_t gps_month_days[12];
  uint8_t minute_length;
  uint8_t set;
  int16_t gps_utc_offset;
  uint8_t gps_utc_offset_valid;
} clock_record;
typedef struct pps_exchange_message {
  uint32_t field_00[2];
  uint32_t gps_time;
  uint32_t gps_date;
  uint32_t field_10[2];
} pps_exchange_message;
typedef enum __attribute__((packed)) gps_process_state {
  GPS_PROCESS_TASK_IDLE = 0,
  GPS_PROCESS_SEND_COMMAND = 1,
  GPS_PROCESS_WAIT_FOR_RESPONSE =
      2
} gps_process_state;
typedef struct satellite_sets {
  uint32_t visible;
  uint32_t
      used;
  uint32_t tracked;
  uint8_t pseudolites_used;
  uint8_t pseudolites_tracked;
  uint32_t unused;
  uint32_t tracked_unused;
  uint32_t acquiring;
  uint32_t synchronized;
  uint32_t ephemeris;
  uint8_t pseudolites_tracked_unused;
  uint8_t pseudolites_acquiring;
  uint8_t pseudolites_synchronized;
  uint8_t pseudolites_ephemeris;
  uint8_t visible_count;
  uint8_t used_count;
  uint8_t pseudolites_used_count;
  uint8_t field_29;
} satellite_sets;
typedef struct gps_visibility_record {
  uint8_t received;
  uint8_t field_01;
  oncore_visibility_fields visibility;
} gps_visibility_record;
typedef struct satellite_cell {
  satellite_cell_status status;
  uint8_t elevation;
  uint16_t azimuth;
} satellite_cell;
typedef struct satellite_list_entry {
  uint8_t satellite;
  uint8_t attempting;
  int16_t level;
  satellite_cell cell;
} satellite_list_entry;
typedef struct status_snapshot_record {
  pll_stage stage;
  uint8_t mode;
  uint8_t powerup_suffix;
  uint8_t recovery_suffix;
  float tfom;
  uint8_t ffom;
  uint8_t ffom_valid;
  double interval;
  uint8_t
      interval_valid;
  counter_error interval_errors;
  uint16_t interval_tag;
  float interval_mean;
  uint16_t interval_mean_flag;
  uint8_t holdover_waiting_reason;
  holdover_limit_setting holdover_limit_state;
  float holdover_limit_threshold;
  uint32_t holdover_duration;
  float kenneth_present;
  uint8_t kenneth_present_valid;
  int8_t kenneth_present_resolution;
  float kenneth_predicted;
  uint8_t kenneth_predicted_valid;
  int8_t kenneth_predicted_resolution;
  satellite_sets satellites;
  satellite_list_entry not_tracked[12];
  satellite_list_entry tracked[6];
  gps_status_arrival status_received;
  uint8_t not_tracked_count;
  uint8_t tracked_count;
  uint8_t external_reference;
  uint8_t reference_valid;
  uint8_t pps_dead;
  gps_sync_status status_code;
  uint8_t gps_field_532[2];
  gps_sync_status status_code_reset;
  uint8_t fix_mode;
  oncore_receiver_status receiver_status;
  time_of_day time;
  uint32_t date;
  int32_t time_zone[2];
  uint8_t from_clock;
  uint8_t utc_time;
  oncore_leap_pending leap_second_pending;
  uint8_t field_10b;
  int32_t pps_cable_delay;
  uint8_t mask_angle;
  uint8_t position_hold;
  uint8_t douglas_duration_infinite;
  uint8_t field_113;
  char* position_source;
  int32_t position[3];
  uint32_t average_count;
  int32_t douglas_duration;
  uint16_t hardware_condition;
} status_snapshot_record;
typedef struct status_screen_mode_line {
  status_screen_line
      mode;
  uint8_t field_01;
  char* text;
} status_screen_mode_line;
typedef struct io_jump {
  uint16_t opcode;
  void* routine;
} io_jump;
typedef struct io_device_jumps {
  io_jump function[6];
} io_device_jumps;
typedef struct io_stub {
  uint16_t opcode;
  uint16_t nops[2];
} io_stub;
typedef struct io_device_stubs {
  io_stub function[6];
} io_device_stubs;
typedef enum __attribute__((packed)) pforth_word_flag {
  PFORTH_WORD_COMPILE_ONLY =
      0x01,
  PFORTH_WORD_HIDDEN =
      0x02,
  PFORTH_WORD_IMMEDIATE =
      0x04,
  PFORTH_WORD_INLINE = 0x08,
  PFORTH_WORD_FLAG_MAX = 0xffff,
} pforth_word_flag;
typedef struct pforth_word_header {
  struct pforth_word_header* link;
  void* code;
  uint16_t inline_size;
  pforth_word_flag flags;
  char name[];
} pforth_word_header;
typedef struct diag_word_entry {
  void* code;
  char name[26];
  int32_t argument_count;
  uint32_t result_count;
} diag_word_entry;
typedef enum __attribute__((packed)) psos_task_status {
  PSOS_TASK_READY = 0x00,
  PSOS_TASK_SUSPENDED = 0x04,
  PSOS_TASK_PAUSED = 0x08,
  PSOS_TASK_VARIABLE_WAIT = 0x10,
  PSOS_TASK_EXCHANGE_WAIT = 0x20,
  PSOS_TASK_MEMORY_WAIT = 0x40,
  PSOS_TASK_SPAWNING = 0x80,
} psos_task_status;
typedef enum __attribute__((packed)) psos_error {
  PSOS_ERROR_NONE = 0,
  PSOS_ERROR_NO_MESSAGE =
      0x80,
  PSOS_ERROR_TIMEOUT =
      0x81,
  PSOS_ERROR_MAX = 0xffffffff,
} psos_error;
typedef enum __attribute__((packed)) psos_task_mode {
  PSOS_MODE_TIME_SLICE = 0x40,
  PSOS_MODE_NO_PREEMPTION = 0x80,
} psos_task_mode;
typedef enum __attribute__((packed)) psos_table_state {
  PSOS_TABLE_READY = 0,
  PSOS_TABLE_PAUSED = 1,
  PSOS_TABLE_BLOCKED = 2,
  PSOS_TABLE_EMPTY = 0xff,
} psos_table_state;
typedef enum __attribute__((packed)) psos_service {
  PSOS_SERVICE_VERSION = 0,
  PSOS_SERVICE_SPAWN = 1,
  PSOS_SERVICE_START = 2,
  PSOS_SERVICE_IDENT = 3,
  PSOS_SERVICE_DELETE = 4,
  PSOS_SERVICE_SUSPEND = 5,
  PSOS_SERVICE_RESUME = 6,
  PSOS_SERVICE_PRIORITY = 7,
  PSOS_SERVICE_ALLOCATE_SEGMENT = 8,
  PSOS_SERVICE_FREE_SEGMENT = 9,
  PSOS_SERVICE_ASSIGN_SEGMENT = 10,
  PSOS_SERVICE_RECLAIM_SEGMENT = 16,
  PSOS_SERVICE_BROADCAST_X = 18,
  PSOS_SERVICE_JAM_X = 19,
  PSOS_SERVICE_CREATE_X = 20,
  PSOS_SERVICE_ATTACH_X = 21,
  PSOS_SERVICE_DELETE_X = 22,
  PSOS_SERVICE_SEND_X = 23,
  PSOS_SERVICE_REQUEST_X = 24,
  PSOS_SERVICE_SIGNAL_V = 25,
  PSOS_SERVICE_WAIT_V = 26,
  PSOS_SERVICE_GET_V = 27,
  PSOS_SERVICE_PAUSE = 28,
  PSOS_SERVICE_ANNOUNCE_TICK = 29,
  PSOS_SERVICE_GET_TIME = 30,
  PSOS_SERVICE_SET_TIME = 31,
  PSOS_SERVICE_MODE = 32,
  PSOS_SERVICE_CREATE_PARTITION = 35,
  PSOS_SERVICE_DELETE_PARTITION = 36,
  PSOS_SERVICE_GET_BLOCK = 37,
  PSOS_SERVICE_RETURN_BLOCK = 38,
} psos_service;
typedef enum __attribute__((packed)) psos_io_function {
  PSOS_IO_INIT = 0,
  PSOS_IO_OPEN = 1,
  PSOS_IO_CLOSE = 2,
  PSOS_IO_READ = 3,
  PSOS_IO_WRITE = 4,
  PSOS_IO_CONTROL = 5,
} psos_io_function;
typedef struct psos_task psos_task;
typedef struct psos_segment {
  struct psos_segment* next;
  uint32_t field_04;
  uint32_t field_08;
  uint32_t size;
  uint16_t flags;
} psos_segment;
typedef struct psos_resource {
  struct psos_resource* next;
  void* object;
} psos_resource;
struct psos_task {
  psos_task* next;
  uint32_t field_04;
  psos_task* timer_next;
  uint32_t field_0c;
  uint8_t priority;
  psos_task_mode mode;
  uint8_t delay;
  psos_task_status status;
  uint8_t group;
  uint8_t field_15;
  uint16_t events_waited;
  uint16_t events_pending;
  uint16_t slice_ticks;
  psos_resource* resources;
  psos_segment* segments;
  char name[4];
  uint32_t id_check;
  uint32_t field_2c;
  psos_task* list_next;
  uint16_t field_34;
  uint32_t supervisor_pointer;
  uint32_t user_pointer;
  uint8_t field_3e[0xc];
  int32_t timer_ticks;
  uint32_t field_4e;
  uint32_t region_request;
  uint32_t region_wait;
  uint8_t field_5a[0x28];
  void* exception_hook;
  uint32_t field_86;
  uint32_t user_top;
  uint32_t supervisor_top;
  uint32_t stack_bottom;
  uint8_t field_96[0x18];
  uint32_t ticks;
};
typedef struct psos_exchange {
  psos_task* waiting;
  uint8_t field_04[0xc];
  uint8_t by_priority;
  uint8_t group_only;
  uint8_t limited;
  uint8_t field_13;
  char name[4];
  uint32_t id_check;
  struct psos_exchange* next;
  uint8_t queue_limit;
  uint8_t queued;
} psos_exchange;
typedef struct psos_message {
  struct psos_message* next;
} psos_message;
typedef struct psos_kernel {
  psos_task* running;
  psos_task* ready;
  psos_task* timers;
  psos_task* tasks;
  psos_task* free_tasks;
  psos_exchange* exchanges;
  psos_exchange* free_exchanges;
  psos_message* free_messages;
  uint8_t field_20[0x10];
  void* debug_hooks;
  uint32_t region_minimum[2];
  uint32_t region_maximum[2];
  uint32_t region_pending[2];
  uint32_t region_end[2];
  psos_segment* region_free[2];
  uint8_t field_5c[8];
  psos_task* region_waiting;
} psos_kernel;
typedef struct psos_configuration {
  struct psos_kernel* data_area;
  uint32_t data_end;
  uint32_t region_1_minimum;
  uint32_t region_2_start;
  uint32_t region_2_end;
  uint32_t region_2_minimum;
  uint16_t task_records;
  uint16_t exchange_records;
  uint16_t
      message_buffers;
  uint32_t field_1e;
  uint16_t last_device;
  io_device_jumps* io_table;
  uint32_t supervisor_stack_size;
  void* root_entry;
  uint16_t
      root_stack_sizes[2];
  uint16_t root_priority;
  void* start_hook;
  void* delete_hook;
  uint32_t field_3e;
  void** debug_hooks;
  void** task_hooks;
  uint8_t field_4a[24];
} psos_configuration;
typedef struct task_table_entry {
  psos_table_state state;
  uint8_t field_01;
  struct psos_task* task;
} task_table_entry;
typedef struct spoo_request {
  uint32_t field_00;
  uint32_t field_04;
  spoo_function* function;
  uint32_t arguments[3];
} spoo_request;
typedef struct early_status_events {
  int8_t count;
  uint8_t next;
  int8_t events[5];
  uint8_t field_07;
} early_status_events;
typedef enum __attribute__((packed)) status_replay_mode {
  STATUS_REPLAY_REPORTS = 0,
  STATUS_REPLAY_HAPPENINGS = 1,
} status_replay_mode;
typedef enum __attribute__((packed)) installer_test_choice {
  INSTALLER_TEST_SUMMARY = 0,
  INSTALLER_TEST_CHECKSUM = 1,
  INSTALLER_TEST_CPU = 2,
  INSTALLER_TEST_RAM = 3,
  INSTALLER_TEST_UART = 4,
} installer_test_choice;
typedef struct boot_selftest_results {
  int16_t checksum;
  int16_t cpu;
  uint16_t
      ram;
  uint16_t ram_data_bits;
  uint32_t ram_address_lines;
  selftest_uart_failure uart;
  uint8_t lamp_mask;
  uint8_t field_0f;
} boot_selftest_results;
