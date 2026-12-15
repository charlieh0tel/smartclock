"""The serial side of an RFC 2217 interop test: a pseudo-terminal that
echoes what it is sent, and reports the line settings a server set.

Prints the terminal's path, then echoes every byte written to the
terminal back to it.  Each line on stdin asks for the terminal's
settings, which it prints as `RATE DATABITS PARITY`, such as
`19200 8 N`.  It exits when stdin closes.
"""

import os
import pty
import select
import sys
import termios
import tty

RATES = {
    termios.B2400: 2400,
    termios.B4800: 4800,
    termios.B9600: 9600,
    termios.B19200: 19200,
    termios.B38400: 38400,
}
DATA_BITS = {termios.CS5: 5, termios.CS6: 6, termios.CS7: 7, termios.CS8: 8}
CFLAG = 2
OSPEED = 5


def settings(fd):
    """The terminal's rate, data bits and parity, as one line."""
    attributes = termios.tcgetattr(fd)
    cflag = attributes[CFLAG]
    if not cflag & termios.PARENB:
        parity = "N"
    elif cflag & termios.PARODD:
        parity = "O"
    else:
        parity = "E"
    rate = RATES.get(attributes[OSPEED], attributes[OSPEED])
    return f"{rate} {DATA_BITS[cflag & termios.CSIZE]} {parity}"


def main():
    controller, terminal = pty.openpty()
    tty.setraw(terminal)
    print(os.ttyname(terminal), flush=True)
    stdin = sys.stdin.fileno()
    while True:
        ready, _, _ = select.select([controller, stdin], [], [])
        if controller in ready:
            # Never EIO: this end holds the terminal open too.
            os.write(controller, os.read(controller, 4096))
        if stdin in ready:
            if not os.read(stdin, 4096):
                return
            print(settings(terminal), flush=True)


if __name__ == "__main__":
    main()
