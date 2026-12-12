/* scpi_diagnostic_efc_mode_choice, as the smartclock.h of the five
 * images with :DIAGnostic:ROSCillator:EFControl:MODE, the 58503A 3704,
 * the 58503B 1.01.04, the Z3805A 1.01.03, the Z3815A 4010 and the Z3817A
 * 3752, declare it (each includes this header where it stands):
 * docs/firmware/rewrite.md, "Shared C", "A type header for some
 * images". */

/* :DIAGnostic:ROSCillator:EFControl:MODE's choices, the node's list,
 * which its handlers map to and from efc_mode, and which its query's
 * response, a short, holds. */
typedef enum __attribute__((packed)) scpi_diagnostic_efc_mode_choice {
  SCPI_DIAGNOSTIC_EFC_NORMAL = 0,
  SCPI_DIAGNOSTIC_EFC_TIMED = 1,
  SCPI_DIAGNOSTIC_EFC_USER = 2,
  SCPI_DIAGNOSTIC_EFC_MODE_CHOICE_MAX = 0xffff,
} scpi_diagnostic_efc_mode_choice;
