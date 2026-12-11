/* antenna_current_state, as the smartclock.h of five of the six images
 * with hmon_check_antenna_current, the 58503A 3704, the Z3805A 1.01.03,
 * the Z3815A 4010, the Z3816A 4001 and the Z3817A 3752, declare it (each
 * includes this header where it stands): docs/firmware/rewrite.md,
 * "Shared C", "A type header for some images".  The 58503B 1.01.04's
 * returns a uint8_t, 0xff for low: its code returns the alarm setting's
 * byte, read as 0, for no fault, which gcc gives only for an unsigned
 * result. */

/* What hmon_check_antenna_current finds of the antenna current while
 * :DIAGnostic:GPSystem:ACURrent's alarm is enabled, which
 * :DIAGnostic:GPSystem:ACURrent:STATe? answers as NORM, MAX or MIN.
 * The 58503A 3704's, the Z3815A 4010's and the Z3817A 3752's give
 * ANTENNA_CURRENT_NORMAL or ANTENNA_CURRENT_FAULT alone. */
typedef enum __attribute__((packed)) antenna_current_state {
  ANTENNA_CURRENT_NORMAL = 0, /* no fault, or the alarm disabled */
  ANTENNA_CURRENT_FAULT = 1,  /* above the range, or over current; any
                                 fault for the three with no low */
  ANTENNA_CURRENT_LOW = -1,   /* below the range, or under current */
} antenna_current_state;
