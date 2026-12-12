/* scpi_diagnostic_acurrent_state_choice, as the smartclock.h of the four
 * images with :DIAGnostic:GPSystem:ACURrent:STATe?, the 58503B 1.01.04,
 * the Z3805A 1.01.03, the Z3815A 4010 and the Z3817A 3752, declare it
 * (each includes this header where it stands): docs/firmware/rewrite.md,
 * "Shared C", "A type header for some images". */

/* :DIAGnostic:GPSystem:ACURrent:STATe?'s choices, its response's list,
 * which the response, a short, holds: the words the query answers for
 * an antenna_current_state, ERR for none of them. */
typedef enum __attribute__((packed)) scpi_diagnostic_acurrent_state_choice {
  SCPI_DIAGNOSTIC_ACURRENT_MAX = 0,
  SCPI_DIAGNOSTIC_ACURRENT_MIN = 1,
  SCPI_DIAGNOSTIC_ACURRENT_NORM = 2,
  SCPI_DIAGNOSTIC_ACURRENT_ERR = 3,
  SCPI_DIAGNOSTIC_ACURRENT_STATE_CHOICE_MAX = 0xffff,
} scpi_diagnostic_acurrent_state_choice;
