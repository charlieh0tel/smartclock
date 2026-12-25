/* klok.c's functions that are this image's own: the rest are common/klok.c's,
 * the same in every image (docs/firmware/rewrite.md, "Shared C").  From the
 * 58503A 3704's and the Z3805A 3543B's rewritten/klok.c: of its functions,
 * those the Z3816A's code carries (identical or relocated by image_diff, or
 * changed with the same instructions), with the static helpers they use, each
 * the same here but where its comment says otherwise
 * (docs/firmware/z3816a-4001.md, "The link check").  Its comments' addresses
 * are the Z3816A's.  Written by hand in place of the decompiler's
 * (docs/firmware/rewrite.md, "Hand-written C"); each keeps its generated
 * prototype. */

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
 * +4 (0x20bca) as one. */
static packed_datetime* klok_when(uint32_t* time) {
  return (packed_datetime*)time;
}

/* Runs the clock list's entries due now, under klok_mutex: an entry's
 * function runs, through spoo, only at its very second, and one past is
 * dropped unrun; a periodic one goes back on the list a period on, the
 * rest on the free list (0x20b62). */
void klok_run_due(void) {
  klok_entry* entry = klok_entries;

  mutex_lock(&klok_mutex);
  while (entry != NULL) {
    const int32_t order = datetime_compare(&entry->time, klok_now);

    if (order > 0) {
      break;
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
