/* The 58503B 1.01.04's exception_name, from its debug.c, copied for the
 * Z3805A 1.01.03, whose code is the same but for its addresses: it names
 * a vector past the table's last as "unknown vector " and its offset in
 * hexadecimal, where common/'s gives "Oooh! That tickles."; the
 * decompiler took its table for a string before it
 * (docs/records/firmware-z3805a-1.01.03-waves.md, "What failed").  Written by
 * hand in place of the decompiler's (docs/firmware/rewrite.md, "Hand-written
 * C"); it keeps its generated prototype. With them, from the 58503B 1.01.04's
 * C, the functions this image's code carries identical or relocated
 * (docs/records/firmware-z3805a-1.01.03-waves.md, "The link list"), their
 * comments' addresses this image's but where they name another image. */

/* An exception's name, from its frame's format and vector word: the
 * vector's offset, 4 times its number, indexes exception_names as bytes
 * from vector 2's, the first named, unchecked below it and unaligned as
 * the image's is (0x11bd8); past the last named, "unknown vector " and
 * the offset as four hexadecimal digits in exception_unknown_name
 * (0x11b9c to 0x11bce). */
char* exception_name(uint16_t vector) {
  static const uint16_t UNKNOWN_BASE = 16;
  static const uint16_t UNKNOWN_DIGITS = 4;
  uint16_t offset = vector & CPU_VECTOR_OFFSET_MASK;

  if (offset > CPU_VECTOR_OFFSET_LAST_NAMED) {
    libc_copy(exception_unknown_name, "unknown vector ");
    unsigned_to_digits(
        exception_unknown_name + libc_length(exception_unknown_name), offset,
        UNKNOWN_BASE, UNKNOWN_DIGITS);
    return exception_unknown_name;
  }
  return *(char**)((char*)exception_names + offset -
                   CPU_VECTOR_OFFSET_FIRST_NAMED);
}

/* Keeps the message, and the task's name, at crash_message; prints
 * them and "RESET to recover." while debug output is on; then spins
 * until the watchdog restarts the processor (0x1f3e8). */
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
      printf_polled("%s: %s", task_name((void*)task), "FATAL ERROR: ");
      printf_polled("%s\r\nRESET to recover.\r\n", message);
      psos_pause(FATAL_PAUSES);
    }
    set_interrupt_mask(CPU_IPL_4);
  }
  for (;;) {
  }
}

/* Records an exception in last_exception, with the running task's name
 * while the kernel runs; prints it to the SCI while debug_enabled; and
 * stops with the interrupts masked.  The fault address is kept and
 * printed only for a frame whose format is not 0.  The Z3815A's, but that
 * the two lines without arguments go out through sci_puts_polled
 * (0x11a88). */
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
    console_write_polled("\r\n");
    printf_polled("%s: %s", last_exception.name, exception_name(vector));
    printf_polled(": PC = %#8x, SR = %#04x", pc, (uint32_t)sr);
    if (has_address) {
      printf_polled(", address = %#8x", address);
    }
    console_write_polled("\r\nRESET to recover.");
    if (kernel_running) {
      psos_pause(1);
    }
  }
  set_interrupt_mask(CPU_IPL_7);
  for (;;) {
  }
}

/* Prints "task: message" with the calling task's name, while debug
 * output and the task's dmes_ flag are on (0x1f2c8). */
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
