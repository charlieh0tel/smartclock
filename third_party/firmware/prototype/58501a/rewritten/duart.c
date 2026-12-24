/* The 58501A prototype's DUART, 0xafea to 0xbb3a, where it is unlike the
 * production images': one interrupt for both channels, no flow control,
 * and a switch on the input port that gives channel B to the console or
 * to the time message. */
#include "firmware.h"

/* pSOS signals. */
enum {
  SIGNAL_INTERRUPT = 0x800, /* a ctrl-C; for the GPS task, its send done */
  SIGNAL_SENT = 0x1000,     /* "SIG_SOQ" */
  SIGNAL_RECEIVED = 0x4000  /* "SIG_SIQ" */
};
enum { CONTROL_C = 3, BACKSPACE = 8, CANCEL = 24, PRINTABLE = 32 };
/* console_selection's. */
enum { SELECT_TIME_MESSAGE = 0, SELECT_CONSOLE = 1, SELECT_UNREACHED = 2 };
/* The input port's bit, and the output port's two that follow it. */
enum { SWITCH_INPUT = 0x01, SELECTION_OUTPUTS = 0x03 };
enum { IPL_2 = 0x200, IPL_6 = 0x600 };
enum { DRAIN_TICKS = 100, SETTLE_LOOPS = 100000 };
enum { DUART_VECTOR = 67 };

extern volatile duart_registers duart;
extern duart_shadow_registers duart_shadow;
extern serial_ring duarta_ring, duartb_ring;
extern duarta_driver_58501a duarta;
extern duartb_driver_58501a duartb;
extern uint8_t console_selection;
extern uint8_t duartb_echo_setting, duartb_baud_setting;
extern uint32_t task_gpsm;
extern char duart_text_none[];

extern uint32_t psos_create_x(const char* name, uint32_t limit, uint32_t flags,
                              uint32_t* exchange);
extern uint32_t psos_io_write(uint32_t device, void* arguments,
                              uint32_t* result);
extern uint32_t psos_io_read(uint32_t device, void* arguments,
                             uint32_t* result);

extern int32_t gp_port_select(char selection);
extern void duartb_mode_from_settings(void);
extern uint32_t psos_my_pid(void);
extern uint16_t set_interrupt_mask(uint16_t mask);
void duartb_baud_from_settings(void);
extern void duartb_echo_none(char c);
extern void drtb_putc(char c);
extern void task_debug_message(const char* text);

static void interrupts_set(uint8_t clear, uint8_t set) {
  duart_shadow.imr = (duart_shadow.imr & ~clear) | set;
  duart.isr_imr = duart_shadow.imr;
}

static int interrupt_pending(uint8_t cause) {
  return (duart.isr_imr & duart_shadow.imr & cause) != 0;
}

/* Every byte of the engine's signals its task. */
static void channel_a_receive(void) {
  while (duart.a.sr_csr & SR_RXRDY) {
    uint8_t at = duarta_ring.write++;
    duarta_ring.data[at] = duart.a.rb_tb;
    if (task_gpsm != 0 &&
        (uint8_t)psos_signal_v(task_gpsm, SIGNAL_RECEIVED) != 0) {
      fatal_error("DUARTA isr signaling SIG_SIQ");
    }
  }
  uint8_t free = duarta_ring.read - duarta_ring.write;
  if (free < duarta.least_free) {
    duarta.least_free = free;
  }
  if (duart.a.sr_csr & SR_OVERRUN) {
    duarta.overrun = 1;
    duart.a.cr = CR_RESET_ERROR;
  }
}

/* What the console receives; nothing, while the time message has the
 * port. */
static void channel_b_receive(void) {
  uint8_t received = 0;
  while (duart.b.sr_csr & SR_RXRDY) {
    uint8_t character = duart.b.rb_tb;
    if (duartb.selecting != 0 || console_selection == SELECT_TIME_MESSAGE) {
      continue;
    }
    if (duartb.parity != 0 && duartb_applied.eight_bits == 0) {
      character &= 0x7f;
    }
    if (character == CONTROL_C) {
      if (duartb.read_token.task != 0 &&
          (uint8_t)psos_signal_v(duartb.read_token.task, SIGNAL_INTERRUPT) !=
              0) {
        fatal_error("DUARTB isr signaling SIGINTR");
      }
      if (duartb.reconfiguring == 0) {
        interrupts_set(0, ISR_TXRDYB);
      }
    } else if (duartb.read_token.task != 0) {
      uint8_t at = duartb_ring.write++;
      duartb_ring.data[at] = character;
      received = 1;
      uint8_t free = duartb_ring.read - duartb_ring.write;
      if (free < duartb.least_free) {
        duartb.least_free = free;
      }
    }
  }
  if (received != 0 &&
      (uint8_t)psos_signal_v(duartb.read_token.task, SIGNAL_RECEIVED) != 0) {
    fatal_error("DUARTB isr signaling SIG_SIQ");
  }
  if (duart.b.sr_csr & SR_OVERRUN) {
    duartb.overrun = 1;
    duart.b.cr = CR_RESET_ERROR;
  }
}

static void channel_a_send(void) {
  if (duarta.transmit_count != 0) {
    duart.a.rb_tb = *duarta.transmit_next++;
    duarta.transmit_count--;
  } else {
    interrupts_set(ISR_TXRDYA, 0);
    psos_signal_v(task_gpsm, SIGNAL_INTERRUPT);
  }
}

/* The time message goes before a string's rest. */
static void channel_b_send(void) {
  duartb.in_transmit_interrupt = 1;
  if (duartb.async_count != 0) {
    duart.b.rb_tb = *duartb.async_next++;
    duartb.async_count--;
  } else if (duartb.transmit_count != 0) {
    duart.b.rb_tb = *duartb.transmit_next++;
    duartb.transmit_count--;
  } else {
    interrupts_set(ISR_TXRDYB, 0);
    if (duartb.write_token.task != 0 &&
        (uint8_t)psos_signal_v(duartb.write_token.task, SIGNAL_SENT) != 0) {
      fatal_error("DUARTB isr signaling SIG_SOQ");
    }
  }
  duartb.in_transmit_interrupt = 0;
}

/* 0xb15a: vector 67.  The image saves D0 to D6 and A0 to A6 before it. */
void duart_interrupt(void) {
  if (interrupt_pending(ISR_RXRDYA)) {
    channel_a_receive();
  }
  if (interrupt_pending(ISR_RXRDYB)) {
    channel_b_receive();
  }
  if (interrupt_pending(ISR_TXRDYA)) {
    channel_a_send();
  }
  if (interrupt_pending(ISR_TXRDYB)) {
    channel_b_send();
  }
  /* the kernel's return from an interrupt */
  __asm__ volatile("trap #5");
}

/* 0xafea */
char drtb_getc(void) {
  psos_get_v(SIGNAL_RECEIVED, 0, 0);
  if (duartb_ring.write == duartb_ring.read &&
      (uint8_t)psos_wait_v(SIGNAL_RECEIVED, 0, 0, 0) != 0) {
    fatal_error("wait_v SIG_SIQ error in getc");
  }
  uint8_t at = duartb_ring.read++;
  return duartb_ring.data[at];
}

/* 0xb048: a line, echoed: a backspace takes back a character, a ctrl-X
 * the line, a CR or an LF ends it, the other of the pair after it being
 * skipped.  Its length; it is cut at length less one. */
int32_t drtb_gets(char* buffer, int32_t length) {
  char* at = buffer;
  int32_t left = length - 1;
  int32_t result = left;
  while (left != 0) {
    uint8_t c = drtb_getc();
    switch (c) {
      case BACKSPACE:
        if (result != left) {
          at--;
          left++;
          duartb.echo(c);
        }
        break;
      case CANCEL:
        if (result != left) {
          at = buffer;
          left = result;
          duartb.echo('\r');
          duartb.echo('\n');
        }
        break;
      case '\r':
      case '\n':
        if ((duartb.last_terminator == '\r' && c == '\n') ||
            (duartb.last_terminator == '\n' && c == '\r')) {
          duartb.last_terminator = 0;
          break;
        }
        duartb.echo('\r');
        duartb.echo('\n');
        result -= left;
        left = 0;
        duartb.last_terminator = c;
        break;
      default:
        if (c < PRINTABLE && c != '\t') {
          duartb.echo('^');
          duartb.echo(c + '@');
          break;
        }
        duartb.last_terminator = c;
        *at++ = c;
        left--;
        duartb.echo(c);
        break;
    }
  }
  *at = 0;
  if (duartb.overrun != 0) {
    task_debug_message("DRTB receiver overrun ocurred\r\n");
    duartb.overrun = 0;
  }
  return result;
}

static void echo_from_settings(void) {
  duartb.echo = duartb_echo_setting != 0 ? drtb_putc : duartb_echo_none;
}

static void token_make(const char* name, uint32_t* exchange,
                       exchange_token* token, const char* uncreated,
                       const char* unsent) {
  char text[80];
  uint8_t error = psos_create_x(name, 0, 0, exchange);
  if (error != 0) {
    sprintf(text, uncreated, (uint32_t)error);
    fatal_error(text);
  }
  token->status = 0;
  token->exchange = *exchange;
  token->task = 0;
  token->field_0c = 0;
  error = psos_send_x(*exchange, token);
  if (error != 0) {
    sprintf(text, unsent, (uint32_t)error);
    fatal_error(text);
  }
}

/* 0xb44a: channel A at 9600 baud, 8 bits, no parity, for the engine;
 * channel B by the settings, the time message's until the switch says. */
void duart_init(void) {
  uint8_t* shadow = (uint8_t*)&duart_shadow;
  for (int32_t i = 0; i < 12; i++) {
    shadow[i] = 0;
  }
  duart_shadow.ctur = 0xff;
  duart_shadow.ctlr = 0xff;
  (void)duart.stop_ropbc;
  duart.cur_ctur = duart_shadow.ctur;
  duart.clr_ctlr = duart_shadow.ctlr;
  duart_shadow.field_0c = 0;
  duart_shadow.mr1a = MR1_PARITY_NONE | 3;
  duart_shadow.mr2a = 7;
  duart.a.cr = CR_RESET_MR_POINTER;
  duart.a.mr = duart_shadow.mr1a;
  duart.a.mr = duart_shadow.mr2a;
  duart_shadow.mr1b = 0;
  duart_shadow.mr2b = 0;
  duartb_mode_from_settings();
  duart_shadow.csra = 0xbb;
  duart.a.sr_csr = duart_shadow.csra;
  duartb_baud_from_settings();
  duart_shadow.acr = ACR_BRG_SET_2;
  duart.ipcr_acr = duart_shadow.acr;
  duart.ivr = DUART_VECTOR;
  duart_shadow.opcr = 0;
  duart.ip_opcr = duart_shadow.opcr;
  duart_shadow.output_reset = 0;
  duart.start_sopbc = 0xff;
  gp_port_select(0);
  duart_shadow.imr = ISR_RXRDYA | ISR_RXRDYB;
  duart.isr_imr = duart_shadow.imr;
  duart.a.cr = CR_TX_ENABLE | CR_RX_ENABLE;
  duart.b.cr = CR_TX_ENABLE | CR_RX_ENABLE;
  for (uint32_t i = 1; i < SETTLE_LOOPS; i++) {
    __asm__ volatile("");
  }
  while (duart.a.sr_csr & SR_RXRDY) {
    (void)duart.a.rb_tb;
  }
  while (duart.b.sr_csr & SR_RXRDY) {
    (void)duart.b.rb_tb;
  }
  token_make("drtR", &duartb.read_exchange, &duartb.read_token,
             "Unable to create drtR: %X", "Unable to initialize drtR: %X");
  token_make("drtW", &duartb.write_exchange, &duartb.write_token,
             "Unable to create drtW: %X", "Unable to initialize drtW: %X");
  duarta.transmit_next = (uint8_t*)duart_text_none;
  duarta.transmit_count = 0;
  duarta_ring.write = 0;
  duarta_ring.read = 0;
  duarta.overrun = 0;
  duarta.least_free = 0xff;
  duartb.async_next = duart_text_none;
  duartb.async_count = 0;
  duartb.transmit_next = duart_text_none;
  duartb.transmit_count = 0;
  duartb_ring.write = 0;
  duartb_ring.read = 0;
  duartb.field_0b = 0;
  duartb.overrun = 0;
  duartb.least_free = 0xff;
  duartb.field_0d = 0;
  duartb.reconfiguring = 0;
  duartb.in_transmit_interrupt = 0;
  console_selection = SELECT_TIME_MESSAGE;
  duartb.selection_wanted = SELECT_TIME_MESSAGE;
  duartb.selecting = 0;
  duartb.switch_before = 0;
  duartb.switch_now = 0;
  echo_from_settings();
}

/* 0xb74a: channel B's settings changed, once what it was sending is out
 * or a second has gone by. */
void duartb_reconfigure(void) {
  uint16_t sr = interrupts_raise(IPL_2);
  duartb.reconfiguring = 1;
  interrupts_set(ISR_TXRDYB | ISR_RXRDYB, 0);
  duart.b.cr = CR_RX_DISABLE;
  interrupts_restore(sr);
  for (int32_t i = DRAIN_TICKS; i > 0 && !(duart.b.sr_csr & SR_TXEMT); i--) {
    psos_pause(1);
  }
  duart.b.cr = CR_TX_DISABLE;
  sr = interrupts_raise(IPL_2);
  duartb_mode_from_settings();
  duartb_baud_from_settings();
  echo_from_settings();
  interrupts_set(0, ISR_TXRDYB | ISR_RXRDYB);
  duart.b.cr = CR_TX_ENABLE | CR_RX_ENABLE;
  duartb.reconfiguring = 0;
  interrupts_restore(sr);
}

/* 0xb890: sends text from an interrupt: the time message, while the
 * switch gives it the port and nothing else is going out. */
void drtb_send_async(char* text, uint8_t length) {
  if (duartb.selecting != 0 || console_selection != SELECT_TIME_MESSAGE ||
      duartb.reconfiguring != 0 || duartb.in_transmit_interrupt != 0) {
    return;
  }
  duartb.async_next = text;
  duartb.async_count = length;
  interrupts_set(0, ISR_TXRDYB);
}

/* 0xaeca: 19200 for a code past 5; 4800, code 3, is a rate the production
 * images have not. */
void duartb_baud_from_settings(void) {
  uint8_t clock;
  switch ((int8_t)duartb_baud_setting) {
    case 1:
      clock = 6;
      break;
    case 2:
      clock = 8;
      break;
    case 3:
      clock = 9;
      break;
    case 4:
      clock = 11;
      break;
    default:
      clock = 12;
      break;
  }
  clock += clock << 4;
  duart_shadow.csrb = clock;
  duart.b.sr_csr = clock;
  duartb_applied.baud = duartb_baud_setting;
}

/* 0xbb3a: sets output port bits 2 to 7, some low and some high; it raises
 * the interrupt mask by 6, no level, so to none. */
void duart_output_bit_set(uint16_t high, uint16_t low) {
  uint16_t sr = set_interrupt_mask(6);
  uint8_t bits = (uint8_t)high & ~SELECTION_OUTPUTS;
  duart_shadow.output_reset |= bits;
  duart.stop_ropbc = bits;
  bits = (uint8_t)low & ~SELECTION_OUTPUTS;
  duart_shadow.output_reset &= ~bits;
  duart.start_sopbc = bits;
  set_interrupt_mask(sr);
}

/* 0xbb84: the GPS task's message to the engine, by interrupt; 1 for any
 * other task. */
uint8_t drta_send_message(uint8_t* message, int16_t length) {
  if (psos_my_pid() != task_gpsm) {
    return 1;
  }
  psos_get_v(SIGNAL_INTERRUPT, 0, 0);
  duarta.transmit_next = message;
  duarta.transmit_count = length;
  uint16_t sr = set_interrupt_mask(IPL_6);
  interrupts_set(0, ISR_TXRDYA);
  set_interrupt_mask(sr);
  if ((uint8_t)psos_wait_v(SIGNAL_INTERRUPT, 0, 0, 0) != 0) {
    fatal_error("wait_v SIG_SOQA error in drta_send_message");
  }
  return 0;
}

/* 0xb8d4: the characters written, whoever has the port. */
uint32_t console_write(char* text) {
  uint32_t written = 0;
  if (duartb.selecting == 0) {
    psos_io_write(0, text, &written);
  }
  return written;
}

/* 0xb928: only while the console has the port. */
void console_put_string(char* text) {
  uint32_t written = 0;
  if (duartb.selecting == 0 && console_selection != SELECT_TIME_MESSAGE) {
    psos_io_write(0, text, &written);
  }
}

/* 0xb95e */
void console_printf(char* format, ...) {
  char text[160];
  __builtin_va_list list;
  __builtin_va_start(list, format);
  vsprintf(text, format, list);
  __builtin_va_end(list);
  console_put_string(text);
}

/* 0xb984: the length goes in, and the characters read come back, in the
 * same long. */
uint32_t console_read(char* buffer, uint32_t length) {
  psos_io_read(0, buffer, &length);
  return length;
}

/* 0xba26 */
void console_port_select(uint8_t selection) {
  uint8_t port = selection == SELECT_UNREACHED ? 4 : 0;
  duart.b.cr = CR_RESET_RECEIVER;
  gp_port_select(port);
  duart.b.cr = CR_RX_ENABLE;
}

/* 0xba64: called each tick.  The switch the same at two polls and not as
 * console_selection has it is followed, once nothing is being sent; the
 * DUART's output 0 follows it, high for the console, and output 1 stays
 * low.  The switch is one bit, so the image's third selection, on its
 * second bit, is never made. */
void console_switches_poll(void) {
  duartb.switch_now = duart.ip_opcr & SWITCH_INPUT;
  if (duartb.switch_now != duartb.switch_before) {
    duartb.switch_before = duartb.switch_now;
  } else if (duartb.switch_now != console_selection) {
    duartb.selection_wanted = duartb.switch_now;
    duartb.selecting = 1;
  }
  uint16_t sr = interrupts_raise(IPL_6);
  if (duartb.selecting != 0 && duartb.async_count == 0 &&
      duartb.transmit_count == 0) {
    console_selection = duartb.selection_wanted;
    duart.start_sopbc = SELECTION_OUTPUTS;
    console_port_select(console_selection);
    duart_shadow.output_reset = console_selection & SELECTION_OUTPUTS;
    duart.stop_ropbc = duart_shadow.output_reset;
    duartb.selecting = 0;
  }
  interrupts_restore(sr);
}
