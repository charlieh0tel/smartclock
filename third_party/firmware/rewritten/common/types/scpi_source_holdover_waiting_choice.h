/* scpi_source_holdover_waiting_choice, as the images' smartclock.h
 * declare it (each includes this header where it stands):
 * docs/firmware/rewrite.md, "Shared C". */

/* :SOURce:ROSCillator:HOLDover:WAITing?'s choices, the node's list,
 * which the response, a short, holds. */
typedef enum __attribute__((packed)) scpi_source_holdover_waiting_choice {
  SCPI_SOURCE_ROSCILLATOR_WAITING_ERR = 0,
  SCPI_SOURCE_ROSCILLATOR_WAITING_GPS = 1,
  SCPI_SOURCE_ROSCILLATOR_WAITING_HARD = 2,
  SCPI_SOURCE_ROSCILLATOR_WAITING_LIM = 3,
  SCPI_SOURCE_ROSCILLATOR_WAITING_NONE = 4,
  SCPI_SOURCE_HOLDOVER_WAITING_CHOICE_MAX = 0xffff,
} scpi_source_holdover_waiting_choice;
