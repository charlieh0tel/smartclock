/* scpi_system_parity_choice, as the images' smartclock.h declare it
 * (each includes this header where it stands): docs/firmware/rewrite.md,
 * "Shared C". */

/* :SYSTem:COMMunicate's :RECeive:PARity:TYPE choices, the node's list,
 * which its handlers map to and from serial_parity, and which its
 * query's response, a short, holds. */
typedef enum __attribute__((packed)) scpi_system_parity_choice {
  SCPI_SYSTEM_PARITY_EVEN = 0,
  SCPI_SYSTEM_PARITY_NONE = 1,
  SCPI_SYSTEM_PARITY_ODD = 2,
  SCPI_SYSTEM_PARITY_ONE = 3,
  SCPI_SYSTEM_PARITY_CHOICE_MAX = 0xffff,
} scpi_system_parity_choice;
