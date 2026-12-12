/* scpi_system_communicate_choice, as the smartclock.h of the four images
 * whose :SYSTem:COMMunicate? names both ports by these members, the
 * 58503B 1.01.04, the Z3805A 1.01.03, the Z3815A 4010 and the Z3817A
 * 3752, declare it (each includes this header where it stands):
 * docs/firmware/rewrite.md, "Shared C", "A type header for some
 * images". */

/* :SYSTem:COMMunicate?'s choices, its response's list, which the
 * response, a short, holds: SERial1 and SERial2, and the same for the
 * port :COMMunicate:ALARm? names where an image has that query. */
typedef enum __attribute__((packed)) scpi_system_communicate_choice {
  SCPI_SYSTEM_SERIAL1 = 0,
  SCPI_SYSTEM_SERIAL2 = 1,
  SCPI_SYSTEM_COMMUNICATE_CHOICE_MAX = 0xffff,
} scpi_system_communicate_choice;
