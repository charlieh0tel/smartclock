/* status_snapshot_choice, as the smartclock.h of the four images with two
 * status snapshots, the 58503B 1.01.04, the Z3815A 4010, the Z3816A 4001
 * and the Z3817A 3752, declare it (each includes this header where it
 * stands): docs/firmware/rewrite.md, "Shared C", "A type header for some
 * images". */

/* Which status snapshot status_screen_print prints, by its first
 * argument: the print's for STATUS_SNAPSHOT_PRINT, the screen's for any
 * other.  The Z3815A 4010's :SYSTem:PRINt? passes STATUS_SNAPSHOT_SCREEN
 * too, for a query of source 0, and prints that snapshot to DUART
 * channel B. */
typedef enum __attribute__((packed)) status_snapshot_choice {
  STATUS_SNAPSHOT_SCREEN = 0, /* status_screen_snapshot, or
                                 status_screen_snapshots[0]: the status
                                 step's */
  STATUS_SNAPSHOT_PRINT = 1,  /* status_print_snapshot, or
                                 status_screen_snapshots[1]:
                                 :SYSTem:PRINt?'s */
} status_snapshot_choice;
