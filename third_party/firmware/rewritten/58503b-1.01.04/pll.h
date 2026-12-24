/* From the Z3816A 4001's rewritten/pll.h, the 58503B 1.01.04's own beside
 * common/'s: the EFC history's size, the 58503A's, and the PLL's static
 * helpers that read pll_state, laid out differently in each image;
 * common/pll.h has the PLL's shared constants. */

/* The EFC history's entries, a ring of 64 indexed modulo its size, as
 * the 58503A's (docs/firmware/58503b-1.01.04.md, "Types", efc_ring). */
#define PLL_AGING_ENTRIES 64

static const uint32_t PLL_AGING_INDEX_MASK = PLL_AGING_ENTRIES - 1;

/* An entry's span, 2700 s of the loop's (measured_uncertainty_compute,
 * 0x45cd4). */
static const float PLL_EFC_HISTORY_ENTRY_SECONDS = 2700.0f;

/* The EFC less its current term, the TC times the oscillator
 * current. */
static float pll_efc_less_current_term(float current) {
  return float_subtract_reversed(
      float_multiply(scpi_value_DIAGnostic_ROSCillator_TCOefficient, current),
      pll.efc);
}

/* The hold causes a missing GPS reference or a dead internal 1PPS add,
 * and a stage's result with any cause: failed. */
static pll_stage_result pll_stages_check_causes(pll_stage_result result) {
  if (gps_reference_good == 0) {
    pll.hold_causes |= HOLD_CAUSE_GPS;
  }
  if (internal_pps_dead != 0) {
    pll.hold_causes |= HOLD_CAUSE_HARDWARE_FAILURE;
  }
  if (pll.hold_causes != HOLD_CAUSE_NONE) {
    result = PLL_STAGE_RESULT_FAILED;
  }
  return result;
}
