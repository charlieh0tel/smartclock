/* scpi_diagnostic_ptest_state_choice, as the smartclock.h of the four
 * images with the time uncertainty test's :PTESt:STATe?, the 58503B
 * 1.01.04, the Z3805A 1.01.03, the Z3815A 4010 and the Z3817A 3752,
 * declare it (each includes this header where it stands):
 * docs/firmware/rewrite.md, "Shared C", "A type header for some
 * images". */

/* :DIAGnostic:ROSCillator:PTESt:STATe?'s first item's choices, its
 * response's list, which the response's state, a short, holds. */
typedef enum __attribute__((packed)) scpi_diagnostic_ptest_state_choice {
  SCPI_DIAGNOSTIC_PTEST_ARM = 0,
  SCPI_DIAGNOSTIC_PTEST_FAIL = 1,
  SCPI_DIAGNOSTIC_PTEST_OFF = 2,
  SCPI_DIAGNOSTIC_PTEST_PASS = 3,
  SCPI_DIAGNOSTIC_PTEST_RUN = 4,
  SCPI_DIAGNOSTIC_PTEST_STATE_CHOICE_MAX = 0xffff,
} scpi_diagnostic_ptest_state_choice;
