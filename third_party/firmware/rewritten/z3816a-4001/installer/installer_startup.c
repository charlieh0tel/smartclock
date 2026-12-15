/* installer_startup.c's functions that are this image's own: the rest are
 * common/installer/installer_startup.c's, the same in every image
 * (docs/firmware/rewrite.md, "Shared C").  From the Z3815A 4010's
 * rewritten/installer/installer_startup.c: installer_gpt_init, which the
 * Z3816A's code carries identical, its body the Z3815A's
 * startup_gpt_init_both_pwm_gp_inputs, where the primary's gpt_init makes some
 * of port GP outputs (startup.h) (docs/firmware/z3816a-4001.md, "The link
 * check").  Written by hand in place of the decompiler's
 * (docs/firmware/rewrite.md, "Hand-written C"); each keeps its generated
 * prototype. */

/* Sets the GPT up (MC68331UM D.2): its interrupt arbitration, level and
 * vectors, PWMA and PWMB forced, port GP all inputs and clear, the output
 * compares off, input capture 4, captures 1 and 2 on rising edges, the
 * prescaler and its interrupts, and the flags cleared
 * (installer::0x100c1e). */
void installer_gpt_init(void) {
  static const uint16_t GPTMCR_ARBITRATION = 0xc;
  /* IPL 6 in bits 10 to 8, IVBA 5, vectors 0x50 to 0x5f (D.2.3). */
  static const uint16_t ICR_LEVEL_6_VECTORS_0X50 = 0x650;
  /* I4/O5, bit 10 of the PACTL and PACNT word (D.2.7). */
  static const uint8_t PACTL_INPUT_CAPTURE_4 = 0x04;
  /* EDGE2 and EDGE1 01, rising edges (D.2.11). */
  static const uint8_t TCTL2_CAPTURES_1_2_RISING = 0x05;
  /* CPR 3, TMSK2's prescaler select (D.2.12). */
  static const uint16_t TMSK_PRESCALER = 3;

  gpt.gptmcr = GPTMCR_ARBITRATION;
  gpt.icr = ICR_LEVEL_6_VECTORS_0X50;
  gpt.cforc |= CFORC_FPWMA | CFORC_FPWMB;
  gpt.ddrgp = 0;
  gpt.portgp = 0;
  gpt.oc1m = 0;
  gpt.tctl1 = 0;
  gpt.pactl = PACTL_INPUT_CAPTURE_4;
  gpt.tctl2 = TCTL2_CAPTURES_1_2_RISING;
  gpt.tmsk = TMSK_PRESCALER;
  (void)gpt.tflg;
  gpt.tflg = 0;
}
