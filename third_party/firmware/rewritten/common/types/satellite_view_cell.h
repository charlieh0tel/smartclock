/* satellite_view_cell, as the images' smartclock.h declare it (each
 * includes this header where it stands): docs/firmware/rewrite.md,
 * "Shared C". */

/* What a cell of the Sat View page's grid shows, a nibble of
 * satellite_view.cells: the index of its character in
 * satellite_view_characters, " 123456789*.^-v+", as satellite_view_gather
 * leaves it.  The grid's byte holds two, so no field is of this type. */
typedef enum __attribute__((packed)) satellite_view_cell {
  SATELLITE_VIEW_NONE = 0,
  SATELLITE_VIEW_LEVEL_LOWEST = 1, /* used: its signal level, 1 to 9 */
  SATELLITE_VIEW_LEVEL_HIGHEST = 9,
  SATELLITE_VIEW_USED = 10,    /* used, its level unknown: '*' */
  SATELLITE_VIEW_TRACKED = 11, /* tracked, not used, its Doppler unknown:
                                  '.' */
  SATELLITE_VIEW_ASCENT = 12,  /* tracked, its Doppler above 100 Hz: '^' */
  SATELLITE_VIEW_APEX = 13,    /* within 100 Hz: '-' */
  SATELLITE_VIEW_DESCENT = 14, /* below: 'v' */
  SATELLITE_VIEW_MIXED = 15,   /* seen two of those ways: '+' */
} satellite_view_cell;
