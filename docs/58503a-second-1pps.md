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

[`58503a-3704-z3805a-fpga.bin`](../third_party/firmware/images/experimental/58503a-3704-z3805a-fpga.bin),
SHA-256
`a9017c7a98ad68f3344f665d9a738bf056a99802f0434371f08eca612608294b`.
It is `58503a-3704.bin` with:

- the first bitstream, `0x1fd16` to `0x20c29`, replaced by the
  Z3805A's, `fpga/z3805a.bit`;
- the boot checksum, `0x3fffc` to `0x3ffff`, redone: `61 47 d4 37`
  (`firmware/restart.md`, "The flasher").

The revision string is untouched, so the unit answers 3704.

## Writing it

Stop the receiver's daemon, then:

```
smartclock-cli --device <device> \
  flash third_party/firmware/images/experimental/58503a-3704-z3805a-fpga.bin \
  --serial <serial> --experimental --write
```

The stock `58503a-3704.bin`, written the same way without
`--experimental`, puts it back.

## Result

Bench unit 3710A01056, 2026-12-11.  Neither is measured at its jack:
the rear output is at its BNC, past the unit's internal cable, and J4
is at the end of a cable of about that length.  Both then run to the
scope through coax of close to the same length, into 50 Ω, about
2.6 V:

| | J4 | Rear 1 PPS |
| --- | --- | --- |
| Rising edge | 0 | +1.157 ns |
| Rise time | 18.182 ns | 20.698 ns |

The two pulses come out together: the 1.157 ns between them is within
what the cables' lengths could account for.  The unit locked, with no
alarm.

![The rear 1 PPS (channel 2) and J4 (channel 4), each into 50 Ω, triggered on a reference clock 1 µs ahead of the second (channel 1); channel 3 is not the receiver's](images/58503A-60001_RevC/58503a-j4-j5-scope.png)
