"""pyserial's RFC 2217 server (`serial.rfc2217.PortManager`) in front of
a serial device, for the interop test: the loop of pyserial's
`examples/rfc2217_server.py`, cut to what the test needs.

Usage: pyserial_server.py DEVICE.  Listens on a free port of 127.0.0.1,
one connection at a time, and prints `listening PORT` once it is: a port
chosen by the test and freed for the server to take could be taken by
another process first.
"""

import socket
import sys
import threading

import serial
import serial.rfc2217

POLL = 0.05


class Terminal(serial.Serial):
    """A pseudo-terminal: no modem lines, where pyserial would ask the
    kernel for them and fail."""

    cts = dsr = ri = cd = property(lambda self: False)


class Connection:
    """The socket as PortManager writes to it."""

    def __init__(self, sock):
        self.sock = sock

    def write(self, data):
        self.sock.sendall(data)


def serve(port, sock):
    """Pass bytes both ways until the client goes."""
    manager = serial.rfc2217.PortManager(port, Connection(sock))
    alive = threading.Event()
    alive.set()

    def from_device():
        while alive.is_set():
            data = port.read(port.in_waiting or 1)
            if data:
                sock.sendall(b"".join(manager.escape(data)))
            manager.check_modem_lines()

    reader = threading.Thread(target=from_device, daemon=True)
    reader.start()
    while True:
        data = sock.recv(1024)
        if not data:
            break
        port.write(b"".join(manager.filter(data)))
    alive.clear()
    reader.join()


def main():
    device = sys.argv[1]
    port = Terminal(device, timeout=POLL)
    listener = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    listener.bind(("127.0.0.1", 0))
    listener.listen(1)
    print("listening", listener.getsockname()[1], flush=True)
    while True:
        sock, _ = listener.accept()
        sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        serve(port, sock)
        sock.close()


if __name__ == "__main__":
    main()
