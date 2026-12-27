/* The functions of duarta.c the images that include this file share, the
 * same in each (docs/firmware/rewrite.md, "Shared C"); each image's own
 * rewritten/duarta.c describes the module and holds the rest.  Written by
 * hand in place of the decompiler's (docs/firmware/rewrite.md,
 * "Hand-written C"); each keeps its generated prototype. */

/* The loopback test's transmit on channel A. */
void duart_test_tx_a(void) { duart_test_transmit(&duart.a, IMR_TXRDYA); }

/* Sends a message to the GPS receiver on DUART channel A by interrupt,
 * waiting until it is out; only the GPS task may, and another gets 1
 * back. */
uint8_t drta_send_message(uint8_t* message, int16_t length) {
  uint8_t refused = 0;
  uint16_t sr;

  if (psos_my_pid() == task_gpsm) {
    psos_get_v(SIG_SOQA, 0, 0);
    duarta.transmit_next = message;
    duarta.transmit_count = length;
    sr = set_interrupt_mask(CPU_IPL_6);
    if (!duarta.held) {
      duart_shadow.imr |= IMR_TXRDYA;
      duart.isr_imr = duart_shadow.imr;
    }
    set_interrupt_mask(sr);
    if (psos_wait_v(SIG_SOQA, 0, 0, 0) != 0) {
      fatal_error("wait_v SIG_SOQA error in drta_send_message");
    }
  } else {
    refused = 1;
  }
  return refused;
}

/* Whether DUART channel A's receive ring holds a byte. */
bool duarta_rx_pending(void) {
  if (duarta_ring.write == duarta_ring.read) {
    return 0;
  }
  return 1;
}

/* Channel A's receive interrupt: takes each byte the GPS receiver sent
 * into the ring, signaling the GPS task for each, and notes the ring's
 * least room and an overrun. */
void duarta_isr(void) {
  uint8_t free_bytes;

  while ((duart.a.sr_csr & SR_RXRDY) != 0) {
    duarta_ring.data[duarta_ring.write++] = duart.a.rb_tb;
    if (task_gpsm != 0 && psos_signal_v(task_gpsm, SIG_SIQ) != 0) {
      fatal_error("DUARTA isr signaling SIG_SIQ");
    }
  }
  free_bytes = duarta_ring.read - duarta_ring.write;
  if (free_bytes < duarta.least_free) {
    duarta.least_free = free_bytes;
  }
  if ((duart.a.sr_csr & SR_OVERRUN) != 0) {
    duarta.overrun = 1;
    duart.a.cr = CR_RESET_ERROR;
  }
}

/* Channel A's transmit interrupt: sends the message's next byte, or at
 * its end turns the interrupt off and signals the GPS task. */
void duarta_tx_interrupt(void) {
  if (duarta.transmit_count != 0) {
    duart.a.rb_tb = *duarta.transmit_next++;
    duarta.transmit_count--;
  } else {
    duart_shadow.imr &= ~IMR_TXRDYA;
    duart.isr_imr = duart_shadow.imr;
    psos_signal_v(task_gpsm, SIG_SOQA);
  }
}
