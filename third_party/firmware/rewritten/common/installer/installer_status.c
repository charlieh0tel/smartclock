/* The installer's copies of the status system's routines
 * (`services/status`; status.c has the primary's), on the installer's
 * status model, through status.h's bodies where they read nothing of the
 * installer's own.  Written by hand in place of the decompiler's
 * (docs/firmware/rewrite.md, "Hand-written C"); each keeps its generated
 * prototype. */

/* ORs bits into a register's event word and propagates.
 */
void installer_status_event_set(status_model* status, status_register* reg,
                                uint32_t bits) {
  status_model_event_set(status, reg, bits);
}

/* Sets condition bits; those rising through the positive transition
 * filter become events. */
void installer_status_condition_set(status_model* status, status_register* reg,
                                    int32_t bits) {
  status_model_condition_set(status, reg, bits);
}

/* Clears condition bits; those falling through the negative transition
 * filter become events. */
void installer_status_condition_clear(status_model* status,
                                      status_register* reg, int32_t bits) {
  status_model_condition_clear(status, reg, bits);
}

/* Sets or clears a register's summary bit in its parent.
 */
void installer_status_propagate(status_model* status, status_register* reg) {
  status_model_propagate(status, reg);
}

/* The entry of a condition: a negative one in the installer's
 * status_negative_conditions, the rest in the model's table. */
static status_condition* installer_status_condition_entry(status_model* status,
                                                          int32_t condition) {
  if (condition < 0) {
    return &installer_status_negative_conditions[-condition];
  }
  return &status->conditions[condition];
}

/* Applies a condition by its kind; 1, or installer_error_queue_push's
 * result for an error. */
int16_t installer_status_set_bit(status_model* status, int32_t condition,
                                 int32_t value) {
  int16_t result = 1;
  status_condition* entry = installer_status_condition_entry(status, condition);
  const int16_t index = entry->register_index;
  const int16_t bit = entry->bit;

  switch (entry->kind) {
    case STATUS_KIND_EVENT_SET:
      installer_status_event_set(status, status->registers[index],
                                 cpu_long_bit(bit));
      break;
    case STATUS_KIND_SET:
      installer_status_condition_set(status, status->registers[index],
                                     cpu_long_bit(bit));
      break;
    case STATUS_KIND_CLEAR:
      installer_status_condition_clear(status, status->registers[index],
                                       cpu_long_bit(bit));
      break;
    case STATUS_KIND_ERROR:
      result = installer_error_queue_push(status->queue, index, value);
      break;
    case STATUS_KIND_NOTHING:
    default:
      break;
  }
  return result;
}

/* The same, its result dropped. */
void installer_status_apply_condition(status_model* status, int32_t condition,
                                      int32_t value) {
  installer_status_set_bit(status, condition, value);
}

/* A register's event word, cleared as it is read. */
void installer_status_read_event(status_model* status, int32_t index,
                                 uint16_t* event) {
  status_model_read_event(status, index, event);
}

/* Reads every register's event word but the top one's, clearing them,
 * for *CLS. */
uint32_t installer_status_clear_events(status_model* status) {
  return status_model_clear_events(status);
}

/* Takes the oldest error from the queue, its value dropped, for *CLS. */
void installer_error_queue_clear(status_model* status, int32_t* code) {
  uint32_t discarded;

  installer_error_queue_pop(status->queue, code, &discarded);
}

/* Takes the oldest error and its value from the queue. */
void installer_error_queue_read(status_model* status, int32_t* code,
                                uint32_t* message) {
  installer_error_queue_pop(status->queue, code, message);
}

/* Adds an error to the queue and reports its class; its last free entry
 * takes -350, Queue overflow, in its place.  1 when the queue is full or
 * overflows, else 0. */
int16_t installer_error_queue_push(status_error_queue* queue, int32_t code,
                                   uint32_t value) {
  status_model* status = queue->status;
  int16_t error = code;
  int16_t full = 0;
  int16_t room = queue->tail - queue->head;

  if (room <= 0) {
    room += queue->size;
  }
  if (room == 1) {
    full = 1;
  } else {
    if (room == 2) {
      error = STATUS_ERROR_QUEUE_OVERFLOW;
      value = 0;
      full = 1;
    }
    queue->head++;
    if (queue->head == queue->size) {
      queue->head = 0;
    }
    queue->entries[queue->head].code = error;
    queue->entries[queue->head].value = value;
  }
  int32_t condition = status_model_error_class(error);

  if (condition != 0) {
    installer_status_apply_condition(status, condition, 0);
  }
  installer_status_prompt_refresh(status, error, status->field_0e);
  return full;
}

/* Takes the oldest error and its value, 0 and 0 when the queue is
 * empty, and prompts again once it empties. */
void installer_error_queue_pop(status_error_queue* queue, int32_t* code,
                               uint32_t* value) {
  if (queue->head == queue->tail) {
    *code = 0;
    *value = 0;
    return;
  }
  queue->tail++;
  if (queue->tail == queue->size) {
    queue->tail = 0;
  }
  *code = queue->entries[queue->tail].code;
  *value = queue->entries[queue->tail].value;
  if (queue->head == queue->tail) {
    installer_status_prompt_refresh(queue->status, 0, queue->status->field_0e);
  }
}

/* An error code's message, NULL for none. */
char* installer_error_message_lookup(int32_t code) {
  return status_model_error_message(code);
}

/* Allocates the status model, its registers and its error queue, the
 * model into its slot; -56 for no memory. */
uint32_t installer_status_create(status_model** slot, int32_t register_count,
                                 int32_t queue_capacity,
                                 status_condition* conditions,
                                 uint32_t reserved) {
  /* Room for one register pointer more than it keeps. */
  const int32_t size = register_count * sizeof(status_register*) +
                       __builtin_offsetof(status_model, registers) +
                       sizeof(status_register*);

  *slot = installer_memory_allocate(size);
  if (*slot == 0) {
    return STATUS_SCPI_NO_MEMORY;
  }
  (*slot)->register_count = register_count;
  (*slot)->field_0e = reserved;
  (*slot)->conditions = conditions;
  for (int16_t index = 0; index < register_count; index++) {
    status_register* reg = installer_memory_allocate(sizeof(status_register));

    (*slot)->registers[index] = reg;
    if (reg == 0) {
      return STATUS_SCPI_NO_MEMORY;
    }
  }
  return installer_error_queue_create(&(*slot)->queue, queue_capacity, *slot);
}

/* Allocates the error queue, with room for capacity entries, into its
 * slot, reporting into a status model; -56 for no memory. */
uint32_t installer_error_queue_create(status_error_queue** slot,
                                      int32_t capacity, status_model* status) {
  /* A spare entry's room beyond the ring's. */
  const int32_t size = capacity * sizeof(status_error_entry) +
                       sizeof(status_error_queue) + sizeof(status_error_entry);

  *slot = installer_memory_allocate(size);
  if (*slot == 0) {
    return STATUS_SCPI_NO_MEMORY;
  }
  (*slot)->status = status;
  (*slot)->head = capacity;
  (*slot)->tail = capacity;
  (*slot)->size = capacity + 1;
  return 0;
}

/* Sets a register up: its words cleared, its filters and its parent;
 * the Status Byte, with no parent, the port's. */
void installer_status_register_setup(int32_t model, int32_t index,
                                     uint32_t positive, uint32_t negative,
                                     int32_t parent_index, uint32_t parent_bit,
                                     int32_t port) {
  status_model_register_setup((status_model*)model, index, positive, negative,
                              parent_index, parent_bit, (scpi_port*)port);
}

/* Puts a code into the status system once it is ready, with its
 * message: SCPI's for 0 and a negative code, its own four errors' from
 * 1 to 4; 0.  Unlike status_report it keeps
 * nothing reported before. */
uint32_t installer_status_report(int16_t code) {
  static const int16_t REPORT_MESSAGE_LAST =
      sizeof installer_status_report_messages /
          sizeof installer_status_report_messages[0] -
      1;
  char* message;

  if (installer_status_ready == 0) {
    return 0;
  }
  if (code > 0) {
    if (code > REPORT_MESSAGE_LAST) {
      message = 0;
    } else {
      message = installer_status_report_messages[code];
    }
  } else {
    message = installer_error_message_lookup(code);
  }
  /* The message is the error queue entry's value. */
  installer_status_set_bit(installer_status_object, code, (int32_t)message);
  return 0;
}

/* installer_status_set_bit with 0. */
int16_t installer_status_clear_bit(status_model* status, int32_t condition) {
  return installer_status_set_bit(status, condition, 0);
}

/* 1 for a negative condition that queues a command error, -100 to -199. */
uint32_t installer_condition_is_command_error(int32_t condition) {
  return status_model_command_error(installer_status_negative_conditions,
                                    condition);
}

/* Frees the status model's queue and registers; called by nothing. */
void installer_status_destroy(status_model* status) {
  installer_error_queue_destroy(status->queue);
  for (int32_t index = 0; index < status->register_count; index++) {
    installer_memory_free(status->registers[index]);
  }
  installer_memory_free(status);
}

/* A condition's bit in its register's condition word, inverted for one
 * that clears it. */
void installer_status_condition_bit_get(status_model* status, int32_t condition,
                                        uint32_t* bit) {
  status_model_condition_bit_get(status, condition, bit);
}

/* Sets a register's enable word; the top register's is the port's
 * service request enable, without RQS. */
void installer_status_register_set_enable(status_model* status, int32_t index,
                                          int32_t enable) {
  status_model_register_set_enable(status, index, enable);
}

/* A register's enable word. */
void installer_status_register_get_enable(status_model* status, int32_t index,
                                          uint16_t* enable) {
  status_model_register_get_enable(status, index, enable);
}

/* A register's condition word. */
void installer_status_read_condition(status_model* status, int32_t index,
                                     uint16_t* condition) {
  status_model_read_condition(status, index, condition);
}

/* Frees the error queue. */
void installer_error_queue_destroy(status_error_queue* queue) {
  installer_memory_free(queue);
}
