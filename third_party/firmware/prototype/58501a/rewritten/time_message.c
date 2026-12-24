/* The 58501A prototype's time message, 0x23ae to 0x24a2: the 1PPS
 * interrupt has "@T", the date and the time, six hexadecimal digits each,
 * sent from the console port so that it ends just before the next second.
 * No production image sends it. */
#include "firmware.h"

/* The GPT's counts from a 1PPS to 6 ms before the next, at 524288 Hz. */
enum { MESSAGE_END = 0x7f3b6, MESSAGE_CHARACTERS = 16 };
/* serial_baud's codes. */
enum { BAUD_1200 = 1, BAUD_2400 = 2, BAUD_4800 = 3, BAUD_19200 = 5 };

extern void primary_user_86(void);

/* 0x24a2: output compare 3 at ticks past the 1PPS's capture, its wraps
 * of the 16-bit counter counted by its interrupt, which sends the
 * message. */
void time_message_arm(uint32_t ticks) {
  timecode_compare_wraps = ticks >> 16;
  uint32_t compare = gpt.tic[0] + (ticks & 0xffff);
  gpt.toc[2] = compare;
  gpt.tflg &= ~TFLG_OCF3;
  uint32_t now = gpt.tcnt;
  if (now < gpt.tic[0]) {
    now += 0x10000;
  }
  if (compare <= now) {
    if (timecode_compare_wraps == 0) {
      primary_user_86();
      return;
    }
    timecode_compare_wraps--;
    gpt.tflg &= ~TFLG_OCF3;
  }
  gpt.tmsk |= TMSK_OCI3;
}

/* 0x23ae: a character is a start bit, 7 or 8, a parity bit if there is
 * one and one or two stop bits, each some counts of the timer. */
void time_message_schedule(uint32_t date, uint32_t time) {
  time_message_length = 0;
  sprintf(time_message, "@T%06X%06X\r\n", date, time);
  uint32_t bits = duartb_applied.eight_bits == 0 ? 7 : 8;
  if (duartb_applied.parity != 0) {
    bits++;
  }
  bits += duartb_applied.two_stop_bits == 0 ? 2 : 3;
  bits *= MESSAGE_CHARACTERS;
  uint32_t counts;
  switch ((int8_t)duartb_applied.baud) {
    case BAUD_1200:
      counts = 437;
      break;
    case BAUD_2400:
      counts = 218;
      break;
    case BAUD_4800:
      counts = 109;
      break;
    case BAUD_19200:
      counts = 27;
      break;
    default: /* 9600 */
      counts = 55;
      break;
  }
  time_message_length = MESSAGE_CHARACTERS;
  time_message_arm(MESSAGE_END - bits * counts);
}

/* 0x248c */
void time_message_clear(void) { time_message_length = 0; }
