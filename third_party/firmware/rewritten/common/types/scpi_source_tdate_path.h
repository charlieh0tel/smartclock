/* scpi_source_tdate_path, as the images' smartclock.h declare it (each
 * includes this header where it stands): docs/firmware/rewrite.md,
 * "Shared C". */

/* :SOURce:PTIMe:TDATe's path words, which :TDATe:DEFault?'s handler is
 * given: :GPS's and :UTC's (:DEFault's is the clock's own timescale). */
typedef enum __attribute__((packed)) scpi_source_tdate_path {
  SCPI_SOURCE_PTIME_TDATE_GPS = 1,
  SCPI_SOURCE_PTIME_TDATE_UTC = 2,
} scpi_source_tdate_path;
