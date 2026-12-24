/* Routines of the 58501A prototype that are a production image's but for
 * a step or two: the clock's, 0x540, 0x8d6, 0x922 and 0xbe0 to 0xccc, the
 * reset's path, 0x1890 and 0x1cec, the debugging text and the two ends a
 * fault comes to, 0x11d6 and 0xbf8a to 0xc152, and angles, 0x44450. */
#include "firmware.h"

enum { TEXT_BYTES = 80, NAME_ROOM = 74, FATAL_TICKS = 10 };
enum { MASK_CLOCK = 0x400, MASK_ALL = 0x700, FRAME_FORMAT = 0xf000 };
enum { SERVICE_FIRST = 0x55, SERVICE_SECOND = 0xaa };
enum { MAS_DEGREE = 3600000, MAS_MINUTE = 60000 };
/* date_to_days': the days from 1858-11-17, a modified Julian date. */
enum { LEAP_YEARS_FROM = 1901, YEAR_DAYS = 365, DAYS_OFFSET = -678481 };
enum { TASKS_FLAGGED = 7 };

enum { STACK_FILL = 0xabcd, KERNEL_STACK = 200 };
#define REPORT_RULE \
  "=================================================================\r\n"
#define REPORT_ROW "$%08X %4s $%08X $%-5X %3u%% $%08X $%-5X %3u%%\r\n"
#define REPORT_TOPS "               $%08X (TOS)       $%08X (TOS)\r\n"

extern volatile sim_registers sim;
extern psos_configuration psos_config;
extern task_table_entry task_table[];
extern int32_t task_count;
extern int32_t task_table_build(void);
extern void task_stack_info(uint32_t task, uint32_t* user_top,
                            uint32_t* user_pointer, uint32_t* user_size,
                            uint32_t* supervisor_top,
                            uint32_t* supervisor_pointer,
                            uint32_t* supervisor_size);
extern mutex klok_mutex;
extern klok_entry* klok_free;
extern klok_entry* klok_entries;
extern uint32_t klok_now[2];
extern uint8_t watchdog_klok;
extern uint8_t kernel_running, debug_enabled;
extern exception_note exception_last;
extern char fatal_text[TEXT_BYTES];
extern uint32_t dmes[];
extern uint32_t task_gpsm, task_hmon, task_klok, task_pllp, task_root,
    task_spoo;
extern const int16_t days_before_month[];
extern uint16_t hdac_shadow[3];

extern uint32_t mutex_lock(mutex* lock);
extern uint32_t mutex_unlock(mutex* lock);
extern void klok_insert_sorted(klok_entry** list, klok_entry* entry);
extern void klok_run_due(void);
extern void pps_wait_time(uint32_t* time, uint32_t* date, int32_t wait);
extern uint32_t psos_set_time(uint32_t date, uint32_t time, uint32_t ticks);
extern uint32_t psos_supervisor(void);
extern uint32_t psos_my_pid(void);
extern uint32_t psos_ident(const char* name, uint32_t* task, uint8_t* node);
extern void lifetime_update(uint32_t date);
extern void exception_hook_reset(void), qsm_init(void), start_nothing(void);
extern void system_init(void), psos_config_init(void), primary_trap_6(void);
extern uint32_t ram_test_result(void);
extern char* task_name(uint32_t task);
extern const char* exception_name(uint16_t vector);
extern int printf_polled(const char* format, ...);
extern uint16_t set_interrupt_mask(uint16_t mask);
extern char* strcat(char* to, const char* from);
extern char* strncpy(char* to, const char* from, uint32_t length);
extern int printf(const char* format, ...);
extern int32_t doprnt(const char* format, void* arguments,
                      int32_t (*put)(const char*, int32_t, int32_t, char*),
                      char* output);
extern uint8_t is_leap_year(uint16_t year);
extern int32_t labs(int32_t value);
extern double fabs(double value);
extern void qspi_send(qspi_device device, const uint16_t* words,
                      uint16_t count);

/* 0x540: queues a copy of an event; NULL where none is free. */
klok_entry* clk_do(klok_entry* event) {
  char text[TEXT_BYTES];
  uint32_t error = mutex_lock(&klok_mutex);
  if (error != 0) {
    debug_sprintf(text, "Clk_do: error %#04x\r\n", error);
    task_dmessage(text);
    return 0;
  }
  klok_entry* entry = klok_free;
  if (entry == 0) {
    task_dmessage("Clk_do: out of event buffers");
    log_write("Clk_do: out of event buffers");
  } else {
    klok_free = entry->next;
    entry->next = event->next;
    entry->time = event->time;
    entry->date = event->date;
    entry->period_time = event->period_time;
    entry->period_date = event->period_date;
    entry->function = event->function;
    entry->event_class = event->event_class;
    klok_insert_sorted(&klok_entries, entry);
  }
  mutex_unlock(&klok_mutex);
  return entry;
}

/* 0x8d6 */
void clock_set(uint32_t time, uint32_t date) {
  psos_set_time(date, time, 0);
  lifetime_update(date);
}

/* 0x922: the task klok. */
void klok_task(void) {
  psos_supervisor();
  for (;;) {
    pps_wait_time(&klok_now[0], &klok_now[1], 1);
    if (klok_entries != 0) {
      klok_run_due();
    }
    watchdog_klok++;
  }
}

static int32_t days_from(uint16_t year, uint8_t month, uint8_t day) {
  int32_t leaps = ((int32_t)year - LEAP_YEARS_FROM) / 4;
  int32_t days = year * YEAR_DAYS + (uint16_t)leaps + DAYS_OFFSET +
                 (uint16_t)days_before_month[month - 1] + day;
  if (is_leap_year(year) != 0 && month > 2) {
    days++;
  }
  return days;
}

/* 0xbe0: of a date packed as the kernel packs it. */
int32_t date_to_days(uint32_t date) {
  return days_from(date >> 16, date >> 8, date);
}

/* 0xc56: of the engine's month, day and year. */
int32_t date_to_mjd(uint32_t date) {
  return days_from(date, date >> 24, date >> 16);
}

/* 0x11d6: leaves word of an exception for the reset record, says so while
 * debug messages are on, and stops.  The address is kept whether the frame
 * has one or not. */
void print_exception(uint16_t sr, uint32_t pc, uint16_t vector,
                     uint32_t address) {
  exception_last.set = 1;
  exception_last.task[0] = 0;
  exception_last.sr = sr;
  exception_last.pc = pc;
  exception_last.frame_vector = vector;
  exception_last.address = address;
  if (kernel_running != 0) {
    const char* from = task_name(psos_my_pid());
    char* to = exception_last.task;
    while ((*to++ = *from++) != 0) {
    }
  }
  if (debug_enabled != 0) {
    printf_polled("\r\n");
    printf_polled("%s: %s", exception_last.task, exception_name(vector));
    printf_polled(": PC = %#8x, SR = %#04x", pc, sr);
    if ((vector & FRAME_FORMAT) != 0) {
      printf_polled(", address = %#8x", address);
    }
    printf_polled("\r\nRESET to recover.");
    if (kernel_running != 0) {
      psos_pause(1);
    }
  }
  set_interrupt_mask(MASK_ALL);
  for (;;) {
  }
}

/* 0x1890 */
void gpt_init(void) {
  gpt.gptmcr = 0x000c;
  gpt.icr = 0x0650;
  gpt.ddrgp = 0xbc;
  gpt.portgp = 0x80;
  gpt.oc1m = 0;
  gpt.tctl1 = 0;
  gpt.pactl = 4;
  gpt.tctl2 = 5;
  gpt.tmsk = 3;
  (void)gpt.tflg;
  gpt.tflg = 0;
}

/* 0x1cec: from the reset code to the kernel; it tests RAM here, which no
 * production image does. */
void primary_start(uint32_t a, uint32_t b, uint32_t c) {
  exception_hook_reset();
  sim.swsr = SERVICE_FIRST;
  sim.swsr = SERVICE_SECOND;
  ram_test_result();
  qsm_init();
  gpt_init();
  start_nothing();
  system_init();
  psos_config_init();
  sim.swsr = SERVICE_FIRST;
  sim.swsr = SERVICE_SECOND;
  primary_trap_6();
}

/* 0xbf8a: a message with its task's name, while debug messages and the
 * task's flag are on. */
void task_dmessage(const char* text) {
  static const uint32_t* const TASKS[TASKS_FLAGGED] = {
      &task_gpsm, &task_hmon, &task_klok, &task_pllp,
      &task_root, &task_scpi, &task_spoo};
  uint32_t task;
  uint8_t node;
  if (debug_enabled == 0) {
    return;
  }
  if ((psos_ident(0, &task, &node) & 0xff) != 0) {
    fatal_error("dmessage");
  }
  for (int32_t i = 0; i < TASKS_FLAGGED; i++) {
    if (task == *TASKS[i] && dmes[i] != 0) {
      debug_printf("%s: %s", task_name(task), text);
      return;
    }
  }
}

/* 0xc08e: keeps the message for the reset record, and stops; the watchdog
 * then resets the unit.  noipa: its callers here are compiled as if it came
 * back, as the image's were. */
__attribute__((noipa)) void fatal_error(const char* message) {
  uint32_t task;
  strncpy(fatal_text, message, TEXT_BYTES);
  fatal_text[TEXT_BYTES - 1] = 0;
  if ((uint8_t)psos_ident(0, &task, 0) == 0) {
    uint32_t length = 0;
    while (fatal_text[length] != 0) {
      length++;
    }
    if (length < NAME_ROOM) {
      strcat(fatal_text, ", ");
      strcat(fatal_text, task_name(task));
    }
    if (debug_enabled != 0) {
      printf_polled("%s: %s", task_name(task), "FATAL ERROR: ");
      printf_polled("%s\r\nRESET to recover.\r\n", message);
      psos_pause(FATAL_TICKS);
    }
    set_interrupt_mask(MASK_CLOCK);
  }
  for (;;) {
  }
}

/* 0xc4d0 */
void hdac_update(void) {
  qspi_send(QSPI_HDAC, hdac_shadow, 3);
  if (kernel_running != 0) {
    psos_pause(1);
  }
}

/* 0x44450: an angle's magnitude; the seconds are a float, a double in the
 * production images. */
void mas_to_dms(int32_t mas, uint16_t* degrees, uint8_t* minutes,
                float* seconds) {
  int32_t rest = labs(mas);
  *degrees = rest / MAS_DEGREE;
  rest %= MAS_DEGREE;
  *minutes = rest / MAS_MINUTE;
  *seconds = (float)(rest % MAS_MINUTE) / 1000.0f;
}

/* 0x444c6 */
void dms_to_mas(int32_t* mas, uint16_t degrees, uint8_t minutes,
                float seconds) {
  double fraction = 1000.0 * fabs(seconds);
  *mas = (double)(minutes * MAS_MINUTE + degrees * MAS_DEGREE) + fraction;
}

/* 0x15dc4: the bytes after a record's first two, summed; the complement
 * the production images' has too is the caller's to make. */
uint16_t record_checksum(const void* record, uint16_t length) {
  const uint8_t* bytes = record;
  uint8_t sum = 0;
  for (uint16_t i = 2; i < length; i++) {
    sum += bytes[i];
  }
  return sum;
}

/* 0x4ce7e: doprnt's output, added at the end of the text so far, which it
 * looks for each time. */
int32_t sprintf_put(const char* text, int32_t size, int32_t count,
                    char* output) {
  if (size != 1) {
    return 0;
  }
  while (*output != 0) {
    output++;
  }
  for (int32_t i = 0; i < count; i++) {
    *output++ = *text++;
  }
  *output = 0;
  return count;
}

/* 0x4ceb4 */
int vsprintf(char* output, const char* format, __builtin_va_list list) {
  output[0] = 0;
  return doprnt(format, *(void**)&list, sprintf_put, output);
}

/* 0x44400: a mean, with one more value taken in. */
void running_average_update(int32_t value, double* average, uint32_t count) {
  *average = ((double)value + (double)count * *average) / (double)(count + 1);
}

/* 0x4bb0: a long of a task's record, IDLE's where no task has the name:
 * its saved program counter. */
static uint32_t field_by_name(const char* name, uint32_t offset) {
  uint32_t task;
  if ((uint8_t)psos_ident(name, &task, 0) != 0) {
    printf("process %s not found\r\n", name);
    psos_ident("IDLE", &task, 0);
  }
  return *(const uint32_t*)(task + offset);
}

uint32_t task_field_3e_by_name(const char* name) {
  return field_by_name(name, 0x3e);
}

/* 0x4bfe: its frame pointer. */
uint32_t task_field_46_by_name(const char* name) {
  return field_by_name(name, 0x46);
}

/* The part of a stack in use: up from its bottom, to the first word that
 * is not the fill. */
static uint16_t stack_use(uint32_t top, uint32_t size, uint32_t pointer) {
  uint32_t word = top - size;
  while (word < pointer) {
    word += 2;
    if (*(const uint16_t*)word != STACK_FILL) {
      return (top - word) * 100 / size;
    }
  }
  return 0;
}

/* 0x4e24: the word s_rep.  Of the kernel's own stack the production images
 * look for the first word that is not 0, up to its top; this one looks for
 * one that is not the fill, and goes on to twice the stack's size, which
 * it prints as the top. */
void task_stack_report(void) {
  uint16_t supervisor_use = 0;
  printf("%s", "\r\n");
  printf("%s", REPORT_RULE);
  printf("%s", "\r\n");
  task_count = task_table_build();
  printf("%s", "    pid   name     USP   size            SSP   size\r\n");
  for (int16_t i = 0; i < task_count; i++) {
    uint32_t task = (uint32_t)task_table[i].task;
    uint32_t user_top, user_pointer, user_size;
    uint32_t supervisor_top, supervisor_pointer, supervisor_size;
    task_stack_info(task, &user_top, &user_pointer, &user_size, &supervisor_top,
                    &supervisor_pointer, &supervisor_size);
    if (user_size == 0 && supervisor_size == 0) {
      continue;
    }
    uint16_t user_use =
        user_size != 0 ? stack_use(user_top, user_size, user_pointer) : 0;
    supervisor_use =
        supervisor_size != 0
            ? stack_use(supervisor_top, supervisor_size, supervisor_pointer)
            : 0;
    printf(REPORT_ROW, task, task_name(task), user_pointer, user_size + 4,
           user_use, supervisor_pointer, supervisor_size, supervisor_use);
    printf(REPORT_TOPS, user_top, supervisor_top);
  }
  uint32_t size = psos_config.supervisor_stack_size;
  if (size != 0) {
    uint32_t bottom = (uint32_t)psos_config.data_area + KERNEL_STACK;
    uint32_t end = bottom + 2 * size;
    for (uint32_t word = bottom; word < end; word += 2) {
      if (*(const uint16_t*)word != STACK_FILL) {
        supervisor_use = 100 - (word - bottom) * 100 / size;
        break;
      }
    }
    printf("\r\n>> pSOS system supervisor stack:\r\n");
    printf(REPORT_ROW, 0, "pSOS", 0, 0, 0, bottom, size, supervisor_use);
    printf(REPORT_TOPS, 0, end);
  }
  printf("%s", "\r\n");
  printf("%s", "\r\n");
  printf("%s", REPORT_RULE);
}
