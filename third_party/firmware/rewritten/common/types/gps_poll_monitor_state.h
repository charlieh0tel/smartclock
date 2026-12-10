/* gps_poll_monitor_state, as the smartclock.h of the three images with a
 * poll monitor, the 58503B 1.01.04, the Z3805A 1.01.03 and the Z3816A
 * 4001, declare it (each includes this header where it stands):
 * docs/firmware/rewrite.md, "Shared C", "A type header for some images". */

/* The poll monitor's state, gps.poll_monitor_state: poll_monitor's
 * switch.  The names are inferred from what each state does. */
typedef enum __attribute__((packed)) gps_poll_monitor_state {
  GPS_POLL_MONITOR_IDLE = 0,    /* waits for the monitor to be enabled */
  GPS_POLL_MONITOR_WAITING = 1, /* waits out the interval, then queries */
  GPS_POLL_MONITOR_POSTED = 2,  /* waits for the query's result */
} gps_poll_monitor_state;
