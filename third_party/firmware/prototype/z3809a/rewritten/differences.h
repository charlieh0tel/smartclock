/* What differences.c reads and calls: the Z3801A 3543's records and
 * routines, cut to the fields it uses, at the Z3809A's addresses. */

#ifndef DIFFERENCES_H
#define DIFFERENCES_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct scpi_port scpi_port;
typedef struct status_model status_model;

/* A SCPI call as a handler gets it. */
typedef struct __attribute__((packed)) scpi_call {
  uint8_t unknown_00[0x12];
  scpi_port* input; /* +0x12 */
  uint8_t unknown_16[4];
  status_model* status; /* +0x1a: the port's own status registers */
} scpi_call;

/* A parsed word parameter. */
typedef struct __attribute__((packed)) scpi_word_parameter {
  int16_t unknown_00;
  int16_t value; /* +0x02 */
} scpi_word_parameter;

/* A status register's entry in status_register_layouts, 22 bytes. */
typedef struct __attribute__((packed)) status_register_layout {
  uint8_t unknown_00[4];
  uint16_t maximum; /* +0x04: the greatest enable or filter */
  uint16_t minimum; /* +0x06 */
  uint8_t unknown_08[0x0e];
} status_register_layout;

/* The status codes these give status_report_from. */
enum { STATUS_DEVICE_SPECIFIC_ERROR = 14 };

/* A ring of five status events kept until the status system runs. */
enum { EARLY_EVENTS = 5 };
typedef struct early_status_events {
  uint8_t count;
  uint8_t next;
  uint8_t events[EARLY_EVENTS];
} early_status_events;

/* A log entry, 20 bytes; a format of 0 is an unused one. */
typedef struct log_entry {
  uint8_t reserved;
  uint8_t hour;
  uint8_t minute;
  uint8_t second;
  uint16_t year;
  uint8_t month;
  uint8_t day;
  const char* format;
  uint32_t argument_1;
  uint32_t argument_2;
} log_entry;

enum { LOG_PAGE_ENTRIES = 3, LOG_PAGES = 75 };

typedef struct log_page {
  uint32_t header;
  log_entry entries[LOG_PAGE_ENTRIES];
} log_page;

/* A channel of the Oncore's @@Ba, and a satellite of its @@Bb. */
typedef struct oncore_channel_status {
  uint8_t satellite;
  uint8_t mode;
  uint8_t signal;
  uint8_t flags; /* +0x03: bit 7, used for position */
} oncore_channel_status;

typedef struct __attribute__((packed)) oncore_visible_satellite {
  uint8_t satellite;
  uint8_t unknown_01[9];
} oncore_visible_satellite;

enum { VISIBLE_SATELLITES = 12 };

typedef struct __attribute__((packed)) oncore_visibility {
  uint8_t received; /* 0x100cd8, gps + 0x110 */
  uint8_t unknown_01;
  uint8_t count; /* +0x02 */
  uint8_t unknown_03;
  oncore_visible_satellite satellites[VISIBLE_SATELLITES]; /* +0x04 */
} oncore_visibility;

typedef enum satellite_kind {
  SATELLITE_GPS = 0,
  SATELLITE_PSEUDOLITE = 1,
} satellite_kind;

/* A health monitor channel's readings, 48 bytes. */
typedef struct adc_monitor {
  uint8_t unknown_00[0x2e];
  uint8_t out_of_range; /* +0x2e: reported out of its tolerance */
  uint8_t unknown_2f;
} adc_monitor;

/* The health monitor's channels, in the order it takes them. */
typedef enum monitor_step {
  MONITOR_TEMPERATURE = 0,
  MONITOR_DOUBLE_OVEN = 1,
  MONITOR_PLUS_15V = 2,
  MONITOR_OSCILLATOR_CURRENT = 3,
  MONITOR_5V = 4,
  MONITOR_OVEN = 5,
  MONITOR_MINUS_15V = 6,
  MONITOR_ANTENNA_CURRENT = 7,
  MONITOR_STEPS = 8,
} monitor_step;

extern adc_monitor adc_monitors[MONITOR_STEPS]; /* 0x101a26 */
extern uint8_t hmon_supply_step;                /* 0x101ba6 */
extern uint8_t status_byte;                     /* 0x10319e */
extern const uint8_t service_request_enable;    /* 0x10319f */
extern uint8_t status_request_service;          /* 0x105bc8 */
extern uint8_t led_alarm;                       /* 0x101d26 */
extern const int32_t status_enable[2];          /* 0x101d84, in nv_settings */
extern log_page log_page_buffer;                /* 0x101c48 */
extern int16_t log_page_number;                 /* 0x101c88 */
extern const int16_t log_write_page_number;     /* 0x101c42 */
extern const uint8_t log_write_page_open;       /* 0x101c8b */
extern uint8_t log_mutex[];                     /* 0x101bea */
extern const uint8_t gps_status_received;       /* 0x100c94, gps + 0xcc */
extern const oncore_channel_status gps_channels[]; /* 0x100cbc: channel 1's */
extern const oncore_visibility gps_visibility;     /* 0x100cd8 */
extern const uint8_t scpi_param_STATus_ENABle[];   /* 0x32280 */
extern const uint8_t scpi_action_STATus_PRESet[];  /* 0x413f0 */

extern const status_register_layout status_register_layouts[]; /* 0x2e1da */

void alarm_output_set(uint8_t alarm);        /* 0x407fa */
uint8_t scpi_input_source(scpi_port* input); /* 0x287b6 */
scpi_port* scpi_console_port(void);          /* 0x2885e */
uint8_t scpi_check_range(int32_t low, int32_t value, int32_t high,
                         uint8_t source); /* 0x28478 */
void pllc_request_b(const void* action, uint8_t index,
                    uint8_t source); /* 0x28be2 */
void pllc_request_c(const void* parameter, uint8_t index, int32_t first,
                    int32_t second, uint8_t source);         /* 0x28c10 */
void status_report_from(int16_t code, uint8_t source);       /* 0x2aa0e */
void status_clear_events(status_model* status);              /* 0x271f6 */
void error_queue_clear(status_model* status, int32_t* code); /* 0x27226 */
void status_register_set_enable(status_model* status, int32_t index,
                                int32_t enable); /* 0x27108 */
void status_register_get_enable(status_model* status, int32_t index,
                                int16_t* enable); /* 0x27150 */
void status_read_event(status_model* status, int32_t index,
                       int16_t* value);                      /* 0x27192 */
uint32_t mutex_lock(void* lock);                             /* 0x10502 */
uint32_t mutex_unlock(void* lock);                           /* 0x10518 */
uint32_t log_page_read(uint8_t page, log_page* destination); /* 0x2fd64 */
void log_page_clear(log_page* page);                         /* 0x30414 */
void log_flush(void);                                        /* 0x30450 */
int sprintf(char* text, const char* format, ...);            /* 0x5ebb8 */
uint8_t satellite_id_valid(uint8_t kind, uint8_t id);        /* 0x4e0fe */
void satellite_add_to_set(uint8_t kind, uint8_t id,
                          uint32_t* set); /* 0x4e18c */
uint8_t count_bits(uint32_t set);         /* 0x4e1c0 */

uint32_t log_write(const char* format, ...);                   /* 0x3024a */
void debug_sprintf(char* text, const char* format, ...);       /* 0x1ebbc */
void task_debug_message(const char* text);                     /* 0x1ec6c */
void status_happening(uint8_t happening);                      /* 0x2df78 */
float adc_average(uint8_t channel);                            /* 0x22e8e */
void monitor_average_add(adc_monitor* monitor, float reading); /* 0x22a8c */
void monitor_filter_add(adc_monitor* monitor, float reading);  /* 0x22af6 */
uint8_t monitor_out_of_range(adc_monitor* monitor, float minimum, float maximum,
                             uint8_t limit); /* 0x22b5a */
float read_adc_temp(void);                   /* 0x1ef7e */
float read_adc_doven(void);                  /* 0x1efcc */
float read_adc_p15v(void);                   /* 0x1f07c */
float read_adc_osc_curr(void);               /* 0x1f0fc */
float read_adc_5v(void);                     /* 0x1efa4 */
float read_adc_oven(void);                   /* 0x1f024 */
float read_adc_m15v(void);                   /* 0x1f0a4 */
float read_adc_ant_curr(void);               /* 0x1f130 */

uint32_t log_event(int8_t code);
void hmon_check_supplies(void);
void status_update_rqs(void);
void happening_buffer_clear(early_status_events* buffer);
int32_t scpi_set_common_CLS(void* parameters, void* response, scpi_call* call);
int32_t scpi_set_common_ESE(void* parameters, void* response, scpi_call* call);
int32_t scpi_query_common_ESE(void* parameters, void* response,
                              scpi_call* call);
int32_t scpi_query_common_ESR(void* parameters, void* response,
                              scpi_call* call);
int32_t scpi_set_common_SRE(void* parameters, void* response, scpi_call* call);
int32_t scpi_query_common_SRE(void* parameters, void* response,
                              scpi_call* call);
int32_t scpi_query_common_STB(void* parameters, void* response,
                              scpi_call* call);
int32_t scpi_set_STATus_PRESet(void* parameters, void* response,
                               scpi_call* call);
int32_t scpi_set_STATus_PRESet_ALARm(void* parameters, void* response,
                                     scpi_call* call);
int32_t log_read(int32_t number, char* text, char* heading);
uint8_t channel_position_satellite(uint8_t channel);
bool visible_satellites(uint8_t* count, uint32_t* set);

#endif
