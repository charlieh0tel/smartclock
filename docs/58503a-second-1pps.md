# A second 1 PPS from the 58503A's J4

The 58503A's main board has two spare outputs: a second 10 MHz, J15,
which takes three resistors fitted (`58503a-second-10mhz.md`), and a
second 1 PPS, J4, which takes an FPGA design loaded.  This is the
second.

The board, 58503-60001 (Rev C on the bench unit), has two pulse
jacks.  J5, silkscreen OUT B, is cabled to the rear 1 PPS BNC in the
stock unit; J4, OUT A, is not cabled, and gives no pulse.  Loading
the Z3805A's FPGA design in place of the 58503A's own makes J4 a
second 1 PPS, level with J5.  These are not the 10 MHz OUT A and
OUT B, J17 and J15.  What follows is from the bench unit, serial
3710A01056 (`hardware-investigations.md`, item 19).

## Why J4 gives no pulse

J4 is driven by U17, a 74ABT245 whose eight inputs are all on the
FPGA's pin 14, through eight 100 Ω resistors, R32, and J5 by U18 from
pin 83 the same way, measured on the Z3805A's board.  The 58503A's
FPGA design, which the Z3801A shares, copies its pin 17 to pin 14, and
pin 17 carries the alarm, PF5, so J4 gives a buffered copy of the
alarm: a steady High while there is none, measured end to end on the
58503A.  The Z3805A's design drives pin 14 instead with the 1 PPS it
puts on pin 83, registered (`firmware/fpga-comparison.md`,
"Outputs"), so with it J4 carries the 1 PPS and not the alarm.

## The image

The firmware loads the FPGA from its image at boot, so the design
comes in a firmware image:
[`third_party/firmware/images/experimental/58503a-3704-z3805a-fpga.bin`](../third_party/firmware/images/experimental/58503a-3704-z3805a-fpga.bin),
SHA-256
`a9017c7a98ad68f3344f665d9a738bf056a99802f0434371f08eca612608294b`.
It is the 58503A's 3704 image, `58503a-3704.bin`, with two changes:

- its first bitstream, `0x1fd16` to `0x20c29`, replaced by the
  Z3805A's, `fpga/z3805a.bit` (`z3805a-3543b.bin` at `0x20f18`).
  Both are 3860 bytes, so the table that gives the loader the
  bitstream's start and end is unchanged (`firmware/outputs.md`, "The
  FPGA bitstreams");
- its boot checksum for flash pair 1, the four bytes `0x3fffc` to
  `0x3ffff`, redone: two 16-bit sums, modulo 65536, of the bytes from
  `0x10000` to `0x3fffb`, the even addresses and the odd apart, each
  stored high byte first, interleaved, the even addresses' sum in
  `0x3fffc` and `0x3fffe` and the odd's in `0x3fffd` and `0x3ffff`
  (`firmware/restart.md`, "The flasher").  They read `61 47 d4 37`.

Every other byte is 3704's, the revision string at `0x1309c` among
them, so the unit still answers 3704.  Every byte but the four of the
checksum is HP's, and the image is vendor material, not the
project's (`third_party/NOTICE`).  To make it from the two catalog
images, or check it, copy the bitstream across and redo the sums;
`crates/smartclock-cli/tests/fpga_bitstreams.rs` checks the file
against them, its SHA-256 and its checksum.

## Writing it

Stop the daemon on the receiver's port, then write the image with the
flasher (`firmware/restart.md`, "The flasher").  It is not a catalog
image, so it needs `--experimental`:

```
smartclock-cli --device <device> \
  flash third_party/firmware/images/experimental/58503a-3704-z3805a-fpga.bin \
  --serial <serial> --experimental --write
```

## Checking

Terminate J4 and the rear 1 PPS each in 50 Ω and compare them on a
scope, through cables of equal length.  On the bench unit, on
2026-12-11, J5 was read at the rear 1 PPS BNC, through its internal
cable, on channel 2, and J4 through a cable of about that cable's
length from its SMB, on channel 4, the scope triggered on channel 1, a
reference clock set 1 µs ahead of the second.  Both pulses rose to
about 2.6 V into 50 Ω, read off the graticule.

| | J4 | J5, rear 1 PPS |
| --- | --- | --- |
| Rise | 18.182 ns | 20.698 ns |
| Rising edge after the reference's | 1.0387 µs | 1.0398 µs |

J4's edge led J5's by 1.157 ns, which includes whatever the two paths'
lengths differ by.

Read through the unit's daemon with `smartclock-cli diagnose` on
2026-12-11, it was locked in position hold with the reference valid,
the alarm clear and no hardware faults, TFOM 3, FFOM 1, and the 1 PPS
time interval reading -0.9 ns (`hardware-investigations.md`, item 19).

![J5 at the rear 1 PPS (channel 2) and J4 (channel 4), each into 50 Ω, triggered on a reference clock 1 µs ahead of the second (channel 1); channel 3 is not the receiver's](images/58503A-60001_RevC/58503a-j4-j5-scope.png)

## Not yet known

- Whether the unit's EEPROM settings survived the flash.
- Whether the self-test passes.
- J4's pulse width, beside J5's.
- Whether the rest of the Z3805A's design behaves under the 58503A's
  firmware as its own design did.
- Whether loading 10 MHz OUT B moves OUT A
  (`hardware-investigations.md`, item 18).

J4 has no panel connector: a cable from it to the rear panel is the
user's to add.
