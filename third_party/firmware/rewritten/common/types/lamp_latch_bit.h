/* lamp_latch_bit, as the smartclock.h of the Z3801A 3543 and the Z3805A
 * 3543B declare it (each includes this header where it stands):
 * docs/firmware/rewrite.md, "Shared C", "A type header for some images".
 * The 58503A 3704's latch at the same address is another's, its own
 * latch_bit's. */

/* The front-panel lamps' latch's bits, output_latch's, at 0x300000
 * (docs/firmware/outputs.md, "The Z3805A's lamps"): leds_update writes
 * the lamps lit, whole; bits 3, 6 and 7 drive nothing the firmware
 * names. */
typedef enum __attribute__((packed)) lamp_latch_bit {
  LAMP_LATCH_ENABLED = 0x01,  /* led_enabled */
  LAMP_LATCH_ACTIVE = 0x02,   /* led_active */
  LAMP_LATCH_ALARM = 0x04,    /* led_alarm */
  LAMP_LATCH_GPS_LOCK = 0x10, /* pll.led_gps_lock */
  LAMP_LATCH_HOLDOVER = 0x20, /* pll.led_holdover */
  LAMP_LATCH_ALL = 0xff,      /* every bit, lamp_test's first step */
} lamp_latch_bit;
