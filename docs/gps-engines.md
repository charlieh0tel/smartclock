# GPS

The GPS engines inside the receivers, what their firmware asks of
them, and the crates and programs that stand in for one.  Each line
links the page or document that describes it.

- [GPS support architecture](https://charlieh0tel.github.io/smartclock/gps-architecture.html):
  how the GPS crates fit together, who acts on each setting the
  receiver sends, and who makes the 1 PPS.
- [`firmware/gps.md`](firmware/gps.md): how the images talk to their
  VP Oncore engine, and so what an engine in its place must do.
- [`motorola-oncore`](https://github.com/charlieh0tel/gps-wire): the
  Oncore binary messages' IDs, lengths and checksums, an encoder and a
  deframer: a codec alone, from a repository of its own, `no_std`.
- `smartclock-gps`: NMEA with Furuno's `$PFEC` sentences, its framing
  and its table, a record of what an engine knows in one second and
  sources of it, and models that stand in for an Oncore, on
  `motorola-oncore`'s framing, and for the Z3815A's Furuno, `no_std`.
  Its `serde` feature, off by default, saves a model's state to start
  another from.
- [`ublox-ubx`](https://github.com/charlieh0tel/gps-wire):
  a u-blox receiver's UBX framing and messages both ways, every field
  decoded, the messages that configure it encoded, and a GPS
  satellite's navigation subframes too, for a microcontroller and for
  hosts alike: a codec alone, from the same repository, `no_std`.
- `smartclock-gps-ublox`: `ublox-ubx`'s messages made into
  `smartclock-gps` records, a source of them from a receiver no
  `SmartClock` holds, `no_std`.
- `smartclock-gps-feed`: runs a `smartclock-gps` engine on a host and
  speaks Oncore binary, or the Z3815A's Furuno NMEA, to a
  `SmartClock`'s engine port, from gpsd, a UBX recording or a made-up
  sky (`smartclock-gps-feed --help`).
- [`smartclock-oncore-emulator`](https://github.com/charlieh0tel/smartclock-oncore-emulator):
  a replacement for the VP Oncore, a board with a u-blox LEA-M8T and an
  STM32C091, built on these crates.
