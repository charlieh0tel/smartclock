/* From the 58503A 3704's rewritten/klok.c and the Z3816A 4001's
 * rewritten/klok.c, the 58503B 1.01.04's own beside common/'s: of its
 * functions, those the 58503B's code carries identical or relocated
 * (docs/firmware/58503b-1.01.04.md, "The link list").  Its comments'
 * addresses are the 58503B's, but where they name another image.  Each keeps
 * its generated prototype. */

/* Queues a copy of an event on the clock list from the free list; NULL
 * with none free or the mutex not taken (0x20540). */
klok_entry* clk_do(klok_entry* event) {
  char message[KLOK_MESSAGE_SIZE];
  uint32_t status = mutex_lock(&klok_mutex);

  if (status != 0) {
    debug_sprintf(message, "Clk_do: error %#04x\r\n", status);
    task_dmessage(message);
    return NULL;
  }
  klok_entry* entry;

  if (klok_free == NULL) {
    task_dmessage("Clk_do: out of event buffers");
    log_event(LOG_OUT_OF_EVENT_BUFFERS);
    entry = NULL;
  } else {
    entry = klok_free;
    klok_free = entry->next;
    *entry = *event;
    klok_insert_sorted(&klok_entries, entry);
  }
  mutex_unlock(&klok_mutex);
  return entry;
}

/* A clock entry's time and date, laid out as a packed_datetime is, which
 * datetime_add and datetime_subtract take; the image passes the entry's
 * +4 (0x20b88, 0x20bf0) as one. */
static packed_datetime* klok_when(uint32_t* time) {
  return (packed_datetime*)time;
}

/* Runs the clock list's entries due now, under klok_mutex: an entry's
 * function runs, through spoo, at its very second, and so does a periodic
 * one's that is past, moved to now first (0x20baa), where the Z3805A's
 * drops it unrun as it does a one-shot entry past; a periodic entry goes
 * back on the list a period on, the rest on the free list (0x20b64). */
void klok_run_due(void) {
  klok_entry* entry = klok_entries;

  mutex_lock(&klok_mutex);
  while (entry != NULL) {
    int32_t order = datetime_compare(&entry->time, klok_now);

    if (order > 0) {
      break;
    }
    if (order < 0 && (entry->period_time != 0 || entry->period_date != 0)) {
      *klok_when(&entry->time) = *klok_when(klok_now);
      order = 0;
    }
    if (order == 0 && entry->function != NULL) {
      spoo_run(entry->function, 0, 0, 0);
    }
    list_unlink(&klok_entries, entry);
    if (entry->period_time != 0 || entry->period_date != 0) {
      datetime_add(klok_when(&entry->period_time), klok_when(&entry->time));
      klok_insert_sorted(&klok_entries, entry);
    } else {
      list_push(&klok_free, entry);
    }
    entry = klok_entries;
  }
  mutex_unlock(&klok_mutex);
}
