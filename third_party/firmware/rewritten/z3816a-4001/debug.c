/* debug.c's functions that are this image's own: the rest are
 * common/debug.c's, the same in every image (docs/firmware/rewrite.md, "Shared
 * C").  From the 58503A 3704's rewritten/debug.c, of its functions, those the
 * Z3816A's code carries (identical or relocated by image_diff, or changed with
 * the same instructions), with the static helpers they use, each the same here
 * but where its comment says otherwise (docs/firmware/z3816a-4001.md, "The
 * link check").  Its comments' addresses are the Z3816A's.  Each keeps its
 * generated prototype. */

/* Records an exception in last_exception, with the running task's name
 * while the kernel runs; prints it while debug_enabled; and stops with the
 * interrupts masked.  The fault address is kept and printed only
 * for a frame whose format is not 0 (0x21a0a). */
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

/* Keeps the message, and the task's name, at crash_message; prints
 * them and "RESET to recover." while debug output is on; then spins
 * until the watchdog restarts the processor (0x2e266). */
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
 * output and the task's dmes_ flag are on (0x2e146).  For the scpi task it
 * checks a slot nothing writes, task_scpi_unset (0x2e1ec), where the other
 * images check task_scpi, so that dmes_scpi turns nothing on. */
void task_dmessage(char* message) {
  /* The tasks it prints for, each with its flag, in the order checked. */
  static const struct {
    uint32_t* task;
    uint32_t* enabled;
  } FLAGS[] = {
      {&task_gpsm, &dmes[DMES_GPSM]}, {&task_hmon, &dmes[DMES_HMON]},
      {&task_klok, &dmes[DMES_KLOK]}, {&task_pllp, &dmes[DMES_PLLP]},
      {&task_root, &dmes[DMES_ROOT]}, {&task_scpi_unset, &dmes[DMES_SCPI]},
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
