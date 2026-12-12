/* From the Z3815A 4010's rewritten/duart.h, the Z3817A 3752's own beside
 * common/'s: what the SCI's driver and the installer's copy share beside
 * common/duart.h (docs/firmware/rewrite.md, "Shared C"): the flow byte, the
 * echo's slot and the line reader duart_gets, which sci_gets and
 * installer_sci_gets share, and the loopback test's receive and the test
 * itself, which the two channels' share.  The exported C includes the
 * hand-written headers after its own declarations and before the hand-written
 * .c files, so every one of them can use it. */

/* A copy of DUART_FLOW_XOFF_SENT, which nothing uses: kept, since
 * removing a constant object changes the compiled data. */
static const serial_flow_bit DUART_FLOW_BYTE_XOFF_SENT = DUART_FLOW_XOFF_SENT;

/* The counter's clock from TxCB, as the reset leaves it and
 * duart_early_init sets it (MC68681 Table 4-4; 0x2dc6c). */
static const uint8_t DUART_ACR_COUNTER_TXCB = 0x20;

/* A character as either copy of an echo routine reads it: the image's
 * at the start of a 2-byte slot (sci_putc, 0x2f27e; installer_sci_putc,
 * installer::0x103c4e), gcc's at the end of its 4-byte one.  A port's
 * echo holds the image's routine where the
 * image's reconfiguration stored it (0x2f096, 0x2f0a2), gcc's where the
 * C's did. */
typedef struct duart_echo_slot {
  char image;       /* +0x00: where the image's routines read it */
  uint8_t field_01; /* unread: the rest of the 2-byte slot */
  uint8_t field_02; /* unread */
  char gcc;         /* +0x03: where gcc's read it */
} duart_echo_slot;

/* Echoes a character through a port's echo, whichever copy it is. */
static void duart_echo(putc_function* echo, char character) {
  typedef void echo_either(duart_echo_slot slot);

  ((echo_either*)echo)((duart_echo_slot){.image = character, .gcc = character});
}

/* A port's line reader, which sci_gets and installer_sci_gets share:
 * reads into a buffer of length bytes until CR
 * or LF, or until it is full, echoing through the port's echo; backspace takes
 * back a character, ctrl-X the line, and the CR or LF that is the other half of
 * the last line's end is skipped.  Returns the characters read, and
 * moves the port's receive errors to its read errors, with
 * error_message, unless it is NULL.  Both take a character with its top
 * bit set as printable (0x2e8dc), where the Z3805A's SCI reader takes it
 * as a control character: top_bit_control. */
static int32_t duart_gets(char* buffer, int32_t length, uint8_t (*getc)(void),
                          putc_function* const* echo, uint8_t* last_terminator,
                          uint8_t* receive_errors, uint8_t* read_errors,
                          char* error_message, bool top_bit_control) {
  static const uint8_t FIRST_PRINTABLE = 0x20;
  static const char CARET =
      '^'; /* echoes a control character as ^ and its letter */
  static const uint8_t CONTROL_TO_LETTER = 0x40;
  int32_t left = length - 1;
  int32_t count = left;
  char* next = buffer;

  while (left != 0) {
    uint8_t character = getc();
    bool printable = top_bit_control ? (int8_t)character >= FIRST_PRINTABLE
                                     : character >= FIRST_PRINTABLE;

    if (printable || character == DUART_TAB) {
      *last_terminator = character;
      *next++ = character;
      left--;
      duart_echo(*echo, character);
      continue;
    }
    switch (character) {
      case DUART_BACKSPACE:
        if (count != left) {
          next--;
          left++;
          duart_echo(*echo, character);
        }
        break;
      case DUART_LF:
      case DUART_CR:
        if ((*last_terminator == DUART_CR && character == DUART_LF) ||
            (*last_terminator == DUART_LF && character == DUART_CR)) {
          *last_terminator = 0;
        } else {
          duart_echo(*echo, DUART_CR);
          duart_echo(*echo, DUART_LF);
          count -= left;
          left = 0;
          *last_terminator = character;
        }
        break;
      case DUART_CTRL_X:
        if (count != left) {
          next = buffer;
          left = count;
          duart_echo(*echo, DUART_CR);
          duart_echo(*echo, DUART_LF);
        }
        break;
      default:
        duart_echo(*echo, CARET);
        duart_echo(*echo, character + CONTROL_TO_LETTER);
        break;
    }
  }
  *next = 0;
  if (*receive_errors != 0) {
    if (error_message != NULL) {
      task_debug_message(error_message);
    }
    *read_errors = *receive_errors;
    *receive_errors = 0;
  } else {
    *read_errors = 0;
  }
  return count;
}

/* The loopback test's receive: stores the character read through
 * loopback_receive_next, the pointer advanced in RAM before the store
 * (0x2d7ba), so that a pointer at its own bytes ends as the image's
 * does, and checks the character against the next expected, byte
 * against byte (0x2d7ce), setting the channel's failure bit if they
 * differ (duart_test_rx_a and duart_test_rx_b). */
static void duart_test_receive(volatile duart_channel* channel,
                               int16_t mismatch_bit) {
  char* const receive = loopback_receive_next;

  loopback_receive_next = receive + 1;
  const char received = channel->rb_tb;

  *receive = received;
  char* const expected = loopback_expect_next;

  loopback_expect_next = expected + 1;
  if (received != *expected) {
    selftest.uart |= mismatch_bit;
  }
}

/* Puts a channel in local loopback and has the interrupt routines send
 * "DUART test string" through it, checking each character back and
 * storing it in received; sets the channel's failure bit if it does not
 * all come back (duart_loopback_test_a and duart_loopback_test_b, 0x2d2e0,
 * 0x2d450).  The Z3815A 4010's but for received. */
static void duart_loopback_test(const duart_loopback_channel* channel,
                                char* received) {
  /* How many ticks the loopback test waits for its string to come back,
   * a pause each. */
  static const int32_t LOOPBACK_PAUSES = 1000;
  uint16_t sr = set_interrupt_mask(CPU_IPL_7);
  int32_t pauses;

  *channel->held = 1;
  duart_shadow.imr &= ~channel->interrupts;
  duart.isr_imr = duart_shadow.imr;
  channel->registers->cr = CR_RX_DISABLE;
  set_interrupt_mask(sr);
  for (int32_t drain = DUART_DRAIN_PAUSES;
       drain > 0 && (channel->registers->sr_csr & SR_TXEMT) == 0; drain--) {
    psos_pause(1);
  }
  sr = set_interrupt_mask(CPU_IPL_7);
  channel->registers->cr = CR_RESET_RECEIVER;
  channel->registers->cr = CR_RESET_TRANSMITTER;
  *channel->loopback_test = 1;
  /* reading MR1 moves the pointer on to MR2; the image starts its count
   * from what the read gives (0x2d366, 0x2d4d6) */
  pauses = channel->registers->mr;
  *channel->mr2 = (*channel->mr2 & ~MR2_MODE_MASK) | MR2_MODE_LOCAL_LOOPBACK;
  channel->registers->mr = *channel->mr2;
  loopback_receive_next = received;
  loopback_send_next = loopback_test_text;
  loopback_expect_next = loopback_test_text;
  duart_shadow.imr |= channel->interrupts;
  duart.isr_imr = duart_shadow.imr;
  channel->registers->cr = CR_TX_ENABLE | CR_RX_ENABLE;
  set_interrupt_mask(sr);
  /* The receive interrupt moves it on (0x2d3ce and 0x2d53e read it each
   * time round). */
  char* volatile* const expect_next = &loopback_expect_next;
  while (pauses < LOOPBACK_PAUSES && **expect_next != 0) {
    psos_pause(1);
    pauses++;
  }
  sr = set_interrupt_mask(CPU_IPL_7);
  if (*loopback_expect_next != 0) {
    selftest.uart |= channel->timeout_bit;
  }
  loopback_send_next = loopback_idle_text;
  loopback_expect_next = loopback_idle_text;
  channel->registers->cr = CR_RESET_RECEIVER;
  channel->registers->cr = CR_RESET_TRANSMITTER;
  (void)channel->registers->mr;
  *channel->mr2 &= ~MR2_MODE_MASK;
  channel->registers->mr = *channel->mr2;
  duart_shadow.imr |= channel->interrupts;
  duart.isr_imr = duart_shadow.imr;
  channel->registers->cr = CR_TX_ENABLE | CR_RX_ENABLE;
  *channel->held = 0;
  *channel->loopback_test = 0;
  set_interrupt_mask(sr);
}
