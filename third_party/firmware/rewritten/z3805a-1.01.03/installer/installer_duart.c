/* The Z3805A 3543B's installer/installer_duart.c, copied for the
 * Z3805A 1.01.03, whose installer is the 3543B's byte for byte
 * (docs/records/firmware-z3805a-1.01.03-waves.md, "The export and the checks"):
 * the 3543B's own rewritten/z3805a-3543b/installer/installer_duart.c. Each
 * part's first comment is its source's.  Its comments' installer addresses are
 * the 3543B's, which are this image's; a primary address is moved to this
 * image's.  Each keeps its generated prototype. */

/* The installer's copies of the DUART's shared routine (`devices/duart`;
 * duart.c has the primary's), which keep the installer's driver records and
 * call its routines. Written by hand in place of the decompiler's
 * (docs/firmware/rewrite.md, "Hand-written C"); each keeps its generated
 * prototype. */

/* Sets the GP port's bits 2 to 4 to a selection, 0 to 6, and returns
 * it shifted there (installer::0x102ff4). */
int32_t installer_gp_port_select(char selection) {
  return duart_gp_port_select(selection);
}

/* Resets the output port's bits 2 to 7 in reset and sets those in set,
 * as duart_output_bits does (installer::0x1039e0). */
void installer_duart_output_bits(board_led reset, board_led set) {
  const uint16_t sr = installer_set_interrupt_mask(CPU_IPL_6_UNSHIFTED);
  uint8_t bits;

  bits = reset & DUART_OP_BITS;
  installer_duart_shadow.output_reset |= bits;
  duart.stop_ropbc = installer_duart_shadow.output_reset & DUART_OP_BITS;
  bits = set & DUART_OP_BITS;
  installer_duart_shadow.output_reset &= ~bits;
  duart.start_sopbc = ~installer_duart_shadow.output_reset & DUART_OP_BITS;
  installer_set_interrupt_mask(sr);
}
