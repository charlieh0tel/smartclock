/* serial_flow_bit, as the images' smartclock.h declare it (each includes
 * this header where it stands): docs/firmware/rewrite.md, "Shared C". */

/* A serial driver's flow byte's bits, DUART channel B's, the SCI's and
 * the installer's copies of either: XON/XOFF flow control's state, each
 * set or cleared alone. */
typedef enum __attribute__((packed)) serial_flow_bit {
  DUART_FLOW_XOFF_SENT = 0x20,     /* an XOFF sent */
  DUART_FLOW_XOFF_RECEIVED = 0x80, /* an XOFF received, holding
                                      transmission */
} serial_flow_bit;
