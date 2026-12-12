# A second 1 PPS from the 58503A's J4

J4 (silkscreen OUT A) gives no pulse in a stock 58503A.  With the
Z3805A's FPGA design loaded it gives the 1 PPS, the same as the rear
output.  The second 10 MHz is
[`58503a-second-10mhz.md`](58503a-second-10mhz.md).

## Why

J4 is buffered from the FPGA's pin 14, the rear output from pin 83.
Both designs put the 1 PPS on pin 83 through a registered I/O block.
On pin 14 the 58503A's design passes the alarm through, unregistered;
the Z3805A's puts the same 1 PPS there, registered as pin 83's is, so
the two edges leave on one clock (`firmware/fpga-comparison.md`,
"Outputs"; `hardware-investigations.md`, item 19).

## The image

[`58503a-6650.bin`](../third_party/firmware/images/experimental/58503a-6650.bin),
SHA-256
`a69009c4b8c71f981270b8dc3c3c258b706253ba5f4d0d1d0014b377a51d4fa9`.
It is `58503a-3704.bin` with:

- the first bitstream, `0x1fd16` to `0x20c29`, replaced by the
  Z3805A's, `fpga/z3805a.bit`;
- the revision string, `0x1309c`, made `6650`, so that the unit
  answers `6650-C`, not 3704 (the project's choice of number: 2026,
  66 years from 1960, week 50);
- the boot checksum, `0x3fffc` to `0x3ffff`, redone: `61 47 dc 32`
  (`firmware/restart.md`, "The flasher").

The settings the EEPROM keeps carry the revision that saved them, and
the firmware loads only its own (`firmware/structures.md`, "The NV
register").  So the image's first boot takes their defaults, with no
error reported: the held position, the cable delay, the mask angle and
the other SCPI settings are lost; the serial port's are kept.  Writing
stock 3704 back does the same.  `smartclock-cli save-settings` before
the flash and `restore-settings` after it carry the settings that have
set commands across (`running.md`, "Saving and restoring settings").

## Writing it

Stop the receiver's daemon, then:

```
smartclock-cli --device <device> \
  flash third_party/firmware/images/experimental/58503a-6650.bin \
  --serial <serial> --experimental --write
```

The stock `58503a-3704.bin` puts it back, written the same way, with
`--experimental`: the catalog does not know 6650, so without it the
flasher refuses the unit.

## Result

Bench unit 3710A01056, 2026-12-11, running this image as it was
before its revision string was changed, answering 3704 (SHA-256
`a9017c7a...2608294b`): the same code and design.  Neither is measured
at its jack: the rear output is at its BNC, past the unit's internal
cable, and J4 is at the end of a cable of about that length.  Both
then run to the scope through coax of close to the same length, into
50 Ω, about 2.6 V:

| | J4 | Rear 1 PPS |
| --- | --- | --- |
| Rising edge | 0 | +1.157 ns |
| Rise time | 18.182 ns | 20.698 ns |

The two pulses come out together: the 1.157 ns between them is within
what the cables' lengths could account for.  The unit locked, with no
alarm.

![The rear 1 PPS (channel 2) and J4 (channel 4), each into 50 Ω, triggered on a reference clock 1 µs ahead of the second (channel 1); channel 3 is not the receiver's](images/58503A-60001_RevC/58503a-j4-j5-scope.png)
