/* debug.c's functions that are this image's own: the rest are
 * common/debug.c's, the same in every image (docs/firmware/rewrite.md,
 * "Shared C").  Written by hand in place of the decompiler's
 * (docs/firmware/rewrite.md, "Hand-written C"); each keeps its generated
 * prototype. */

/* Formats into a buffer of LIBC_PRINTF_LENGTH through vsprintf and
 * writes it to DUART channel B, the SCPI port, by polling, where the
 * other images' write the console; nothing calls it (0x2e61e). */
void printf_polled(char* format, ...) {
  char text[LIBC_PRINTF_LENGTH];
  va_list arguments;

  va_start(arguments, format);
  vsprintf(text, format, arguments);
  va_end(arguments);
  duartb_puts_polled(text);
}

/* Keeps the message, and the task's name, at crash_message; prints
 * them and "RESET to recover." while debug output is on; then spins
 * until the watchdog restarts the processor.  It prints through
 * sci_printf_polled, to the console, where the other images' print through
 * printf_polled (0x2f8c4). */
void fatal_error(char* message) {
  /* The length below which crash_message takes ", " and a task's name. */
  static const uint32_t CRASH_ROOM_FOR_NAME = 74;
  static const uint32_t FATAL_PAUSES = 10;
  uint32_t task;

  strncpy(crash_message, message, MONITORS_CRASH_MESSAGE_SIZE);
  crash_message[MONITORS_CRASH_MESSAGE_SIZE - 1] = 0;
  if (kernel_running && (uint8_t)psos_ident(0, &task, 0) == 0) {
    uint32_t length = 0;

    while (crash_message[length] != 0) {
      length++;
    }
    if (length < CRASH_ROOM_FOR_NAME) {
      strcat(crash_message, ", ");
      strcat(crash_message, task_name((void*)task));
    }
    if (debug_enabled) {
      sci_printf_polled("%s: %s", task_name((void*)task), "FATAL ERROR: ");
      sci_printf_polled("%s\r\nRESET to recover.\r\n", message);
      psos_pause(FATAL_PAUSES);
    }
    set_interrupt_mask(CPU_IPL_4);
  }
  for (;;) {
  }
}

/* Records an exception in last_exception, with the running task's name
 * while the kernel runs; prints it while debug_enabled; and stops with the
 * interrupts masked.  The fault address is kept and printed only
 * for a frame whose format is not 0.  It prints through
 * sci_printf_polled, to the console, as fatal_error does, where the
 * other images' print through printf_polled (0x21a7c). */
void print_exception(uint16_t sr, uint32_t pc, uint16_t vector,
                     uint32_t address) {
  bool has_address = (vector & CPU_VECTOR_FORMAT_MASK) != 0;

  last_exception.pending = 1;
  last_exception.name[0] = 0;
  last_exception.sr = sr;
  last_exception.pc = pc;
  last_exception.vector = vector;
  last_exception.address = has_address ? address : 0;
  if (kernel_running) {
    const char* name = task_name((void*)psos_my_pid());
    char* to = last_exception.name;

    while ((*to++ = *name++) != 0) {
    }
  }
  if (debug_enabled) {
    sci_printf_polled("\r\n");
    sci_printf_polled("%s: %s", last_exception.name, exception_name(vector));
    sci_printf_polled(": PC = %#8x, SR = %#04x", pc, (uint32_t)sr);
    if (has_address) {
      sci_printf_polled(", address = %#8x", address);
    }
    sci_printf_polled("\r\nRESET to recover.");
    if (kernel_running) {
      psos_pause(1);
    }
  }
  set_interrupt_mask(CPU_IPL_7);
  for (;;) {
  }
}

/* An exception's name, from its frame's format and vector word: the
 * vector's offset, 4 times its number, indexes exception_names as bytes
 * from vector 2's, the first named, unchecked below it and unaligned as
 * the image's is. */
char* exception_name(uint16_t vector) {
  uint16_t offset = vector & CPU_VECTOR_OFFSET_MASK;

  if (offset > CPU_VECTOR_OFFSET_LAST_NAMED) {
    return "Oooh! That tickles. I don't know that vector.";
  }
  return *(char**)((char*)exception_names + offset -
                   CPU_VECTOR_OFFSET_FIRST_NAMED);
}

/* Prints "task: message" with the calling task's name, while debug
 * output and the task's dmes_ flag are on (0x2f7a4). */
void task_dmessage(char* message) {
  /* The tasks it prints for, each with its flag, in the order checked. */
  static const struct {
    uint32_t* task;
    uint32_t* enabled;
  } FLAGS[] = {
      {&task_gpsm, &dmes[DMES_GPSM]}, {&task_hmon, &dmes[DMES_HMON]},
      {&task_klok, &dmes[DMES_KLOK]}, {&task_pllp, &dmes[DMES_PLLP]},
      {&task_root, &dmes[DMES_ROOT]}, {&task_scpi, &dmes[DMES_SCPI]},
      {&task_spoo, &dmes[DMES_SPOO]}, {&task_curv, &dmes[DMES_CURV]},
  };
  uint32_t task;
  uint8_t error;
  bool enabled = false;

  if (!debug_enabled) {
    return;
  }
  if ((uint8_t)psos_ident(0, &task, &error) != 0) {
    fatal_error("dmessage");
  }
  for (uint32_t i = 0; i < sizeof FLAGS / sizeof FLAGS[0]; i++) {
    if (task == *FLAGS[i].task && *FLAGS[i].enabled != 0) {
      enabled = true;
      break;
    }
  }
  if (enabled) {
    debug_printf("%s: %s", task_name((void*)task), message);
  }
}
