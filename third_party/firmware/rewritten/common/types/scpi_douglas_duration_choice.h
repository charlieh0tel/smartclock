/* scpi_douglas_duration_choice, as the images' smartclock.h declare it
 * (each includes this header where it stands): docs/firmware/rewrite.md,
 * "Shared C". */

/* :DOUGlas:DURation's keywords, by their values in its list: MAX, MIN
 * and INF, which a character parameter's keyword is compared with. */
typedef enum __attribute__((packed)) scpi_douglas_duration_choice {
  SCPI_DOUGLAS_MAXIMUM = 0,
  SCPI_DOUGLAS_MINIMUM = 1,
  SCPI_DOUGLAS_INFINITY = 2,
} scpi_douglas_duration_choice;
