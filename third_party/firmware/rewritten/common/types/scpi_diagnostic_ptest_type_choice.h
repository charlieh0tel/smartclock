/* scpi_diagnostic_ptest_type_choice, as the smartclock.h of the four
 * images with the time uncertainty test's :PTESt:TYPE, the 58503B
 * 1.01.04, the Z3805A 1.01.03, the Z3815A 4010 and the Z3817A 3752,
 * declare it (each includes this header where it stands):
 * docs/firmware/rewrite.md, "Shared C", "A type header for some
 * images". */

/* :DIAGnostic:ROSCillator:PTESt:TYPE's choices, the node's list, which
 * its handlers map to and from ptest_uncertainty_type, and which its
 * query's response, a short, holds. */
typedef enum __attribute__((packed)) scpi_diagnostic_ptest_type_choice {
  SCPI_DIAGNOSTIC_PTEST_MEAS = 0,
  SCPI_DIAGNOSTIC_PTEST_PRED = 1,
  SCPI_DIAGNOSTIC_PTEST_TYPE_CHOICE_MAX = 0xffff,
} scpi_diagnostic_ptest_type_choice;
