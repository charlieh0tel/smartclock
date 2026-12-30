# EFC on the 58503A

What the receiver reports about its oscillator's control voltage, and
what that means in volts and in frequency.

## The reported value is twenty bits

`:DIAGnostic:ROSCillator:EFControl:ABSolute?` and `:RELative?` are one
quantity in two units.  `:RELative?` is documented, "Range is -100%
to +100%" (`097-59551-02` 5-39; `097-z3801-01` 4-5); `:ABSolute?` is
not, and the scale relating them was found by sweeping the receiver.

    relative percent = raw / 2^20 * 200 - 100

Raw 713392 gives 36.0687, what `:RELative?` returned at the same
moment.  Tom Van Baak reached the same conclusion on a Z3801A by a
different route and traced the hardware:
<http://www.leapsecond.com/pages/z3801a-efc/>.  The value is 20 bits;
the converter is a 16-bit AD569 updated at 102.4 Hz, its low-order bits
dithered to interpolate the remaining four and smoothed by a
second-order filter.  It is not a 20-bit DAC.

His scope traces, on the same page, show the wiring on the Z3801A: the
AD569 is U56, fed by two 74HC164 serial-in parallel-out shift
registers, one U50, clocked in bursts of sixteen 1 us clocks (the
QSPI's, select 7) every 10 ms, the word then latched by a pulse on the
AD569's /LBE, pin 23, at about 100 Hz.  The firmware's `clr.b` of
`0x306000` after each word (`firmware/restart.md`, "The chip selects")
is taken to be that pulse; *inferred*, as are the AD569's other
strobes (CS, HBE, LDAC), which the traces do not show.  The self-test
sends a word and expects it back on the next transfer
(`rewritten/z3801a-3543/selftest.c`, `qspi_efc_test`), which the chain
gives if the second '164's QH, its last stage, goes to MISO:
*inferred*, not traced.  On the Z3805A the AD569 is U56 too, beside two
74HC164s, U48 and U50 ([the board
atlas](https://charlieh0tel.github.io/smartclock/board-atlas.html));
how they connect is not traced (`hardware-investigations.md`, item
27).

## The oscillator

An HP 10811-60159, whose electronic frequency control spans
**+/- 2.0x10^-7 over a -5 V to +5 V input**.  See `ocxo.md` for the full
specification and its sources.

Everything here was measured with that oscillator, and the -33.65
coefficient (`records/efc-regression.md`, "The reported tempco") was
the one stored with it.  On 2026-11-22 an HP 05071-60219, S/N
3212A00483, was fitted in its place; the work on the coefficient since
(`records/efc-regression.md`, "The regression", its last paragraph) is
with that one.  The 10811-60159 was back in the unit from 2026-12-04
to 2026-12-14, when the 05071-60219 was fitted again (`ocxo.md`).

## The pin follows the count

Each row is a reading at the oscillator's EFC pin, taken with an HP
34401A or a Keysight 34461A -- black lead on ground, red on the pin,
the same two points each time -- with the raw value the receiver
reported at that moment.  Both are 6½-digit bench meters, good to well
under a millivolt here; which took each row was not recorded.

| When (UTC) | EFC pin | Raw | Relative | Temperature |
| ---------- | ------- | --- | -------- | ----------- |
| 2026-09-20 22:41 | 50.77 mV | 713587 | +36.1061 % | 37.40 C |
| 2026-09-21 01:52 | 55.5 mV  | 712820 | +35.9597 % | 36.04 C |
| 2026-09-22 01:35 | 52.58 mV | 713269 | +36.0453 % | 39.86 C |
| 2026-09-22 19:56 | 54.77 mV | 712948 | +35.9841 % | 36.86 C |
| 2026-09-23 02:25 | 55.35 mV | 712853 | +35.9657 % | 35.22 C |
| 2026-09-24 00:00 | 52.36 mV | 713254 | +36.0425 % | 41.22 C |
| 2026-09-24 01:09 | 56.88 mV | 712600 | +35.9178 % | 40.95 C |

The fifth row was taken minutes after a ninety-second holdover, at the
coldest case temperature of the seven; the sixth is the hottest.

| Against | Slope | R^2 |
| ------- | ----- | --- |
| Raw count | -6.40 +/- 0.23 uV/count | 0.9937 |
| Temperature | -0.14 mV/C | 0.026 |

The third row, four degrees hotter than the second, fell in the
middle, where its count puts it; the fourth was predicted at 54.70 mV
before the meter was read.  The count explains the pin; temperature
does not.

The sixth row fits less well.  The first five predicted 52.80 mV at its
count; it read 52.36.  Its 0.35 mV is the largest residual of the
seven; no other exceeds 0.19 mV.  It is also the hottest reading.  The seventh was taken 0.3 C cooler, predicted at
56.90 mV by the first six, and read 56.88.  The residuals of the count
fit against temperature go as -48 +/- 23 uV/C, R^2 0.46, over seven
points.

The temperature column tests the measurement, not the oscillator.  It
is the receiver's internal sensor -- the air in the case, not the
crystal, which is in an oven.  A tempco in the meter, the leads, or
whatever divides the pin down would move the reading with ambient and
fake a slope.  None appears.  (The reading is quantized to 0.273 C, so
"the temperature held" means only "it did not cross a step".)

**The sliver mapping is ruled out.**  6.40 uV per count, against 9.5 uV
for a full -5 V to +5 V drive and 0.13 uV for a sliver.  The pin is
driven across volts, so the unit does not need periodic manual
retrimming.

**The inverted sign is the oscillator's own.**  Count up, voltage
down, across all seven points.  Nothing inverts between the DAC and the
pin; the 10811's EFC input is specified inverting (`HP-10811AB-Manual`
section 2-13):

> As the EFC voltage goes positive the output frequency will go lower.
> Conversely, as the EFC voltage goes negative, the output frequency
> will go higher.

Count up drives the pin down, and the pin down raises the frequency.
Independently, the count rises as the case warms, the direction needed
to correct an oscillator with a negative coefficient.  The count is a
monotonic frequency command.

**The slope is a designed round number.**  6.40 +/- 0.23 uV per
reported count.  Four of the twenty bits are dither, so a 16-bit DAC
LSB is 16 counts, or 100 uV exactly, and full scale is
65536 x 100 uV = **6.5536 V**.  The measured span, 6.71 +/- 0.24 V,
matches within two-thirds of a standard error.

**The absolute level is still unexplained.**  At 36 percent the
specification mapping puts the pin at +1.80 V; it reads 52 mV, some 36
times less.  A divider scaling 1.8 V to 50 mV would scale the slope by
the same 36x, and the slope is not scaled, so a plain divider is ruled
out.

Extrapolating the fit, the pin reaches 0 V at count 721,500 +/- 300,
or **+37.6 +/- 0.1 percent** reported -- so the reported percentage is
offset from the pin voltage, and this unit, at +36.0 percent, sits
within a few millivolts of the oscillator's electrical center.  That
extrapolates about 8,400 counts beyond a fit spanning 987, and the
quoted error is the fit's alone; it indicates where zero lies but does
not measure it.

### At full scale

On 2026-09-26, between 17:30 and 17:37 UTC, the receiver held the
count at 0 -- reported -100.0000 percent, the hardware condition
register showing both EFC full-scale bits -- and the pin read
**4.568 V**, case temperature 28.1 C, on one of the same two meters.
(The events that put it there are under "The pull, measured" below.)

The seven-point fit predicted 4.614 V at count 0, 713,000 counts from
its data; the reading is 1.0 percent lower.  The count drives the pin
linearly to within a percent across the whole lower half of the range,
which the fit alone could not show.

The line from the seven points' mean (713,047 counts, 54.03 mV) to the
full-scale reading has a slope of **6.33 uV per count**, 1.3 percent
above the designed 6.25 uV (100 uV per 16-count DAC step), and within
the seven-point slope's error.  At exactly 6.25 uV the pin would read
4.511 V at count 0; the 57 mV difference far exceeds either meter's
error, so this unit's DAC chain spans 1.3 percent more than nominal.
The line crosses 0 V at count 721,580, **+37.63 percent** -- the zero
the extrapolation above indicated, now with a point at the far end.
The receiver agreed: with the crystal retrimmed to 10 MHz at 0 V, it
relocked and settled through +37.79 percent at 17:48 UTC and +37.67 at
17:51 (counts 722,390 and 721,776), where the line puts the pin at
-5 mV and -1 mV.

## The pull, measured

On 2026-09-26 the oscillator's crystal was retrimmed by hand.  The
sequence, from the operator's counter and the daemon's log:

1. With the EFC input disconnected and floating, the crystal read more
   than 3 Hz flat of 10 MHz, and was trimmed to within a few
   millihertz.
2. Reconnected, the receiver came up on its stored count, 711,375
   (+35.68 percent, the pin near +65 mV), and its coarse frequency
   adjustment stepped the count to 0 within eleven seconds of a valid
   GPS reference (17:30:00 to 17:30:13 UTC).  At count 0 the
   operator's counter read the output **0.9 Hz high**, and the 1 PPS
   interval ramped at -88.7 ns/s, a fractional frequency of
   +8.87x10^-8: the two agree.
3. With the EFC input grounded, the crystal was trimmed to within
   **+/- 6 mHz** (6x10^-10) of 10 MHz.
4. Reconnected, still at count 0 (holdover, 17:39:32 to 17:40:43 UTC,
   the count creeping to 10), the interval ramped at **+284.0 ns/s**:
   the output **2.840x10^-7 low**.  A power cycle then ran the coarse
   adjustment again and the receiver relocked, settling through +37.79
   percent (above).

Step 4 is the measurement.  Between 0 V, where the crystal sat within
6x10^-10 of nominal, and the 4.568 V at count 0, the output moved by
-2.840x10^-7:

| | This unit, measured | Specification | Firmware assumes |
| - | ------------------- | ------------- | ---------------- |
| Per volt at the pin | **-6.22x10^-8** | at least -4.0x10^-8 | -- |
| Per count | **+3.94x10^-13** | 3.8x10^-13 | +6.25x10^-13 |

The specification column is the -60159's "> +/- 2.0x10^-7" over -5 V
to +5 V, spread across 2^20 counts as before; the measured gain is 1.55
times that minimum, inside it.  The firmware column is the loop's G
in the 58503A image, revision 3633 (`firmware/console.md`, "The 58503A image"), where the bench
unit is 3704-C: the sign agrees -- count up, frequency up -- and the
magnitude is 0.63 of what the loop assumes.  Per count, the measured
figure is over the 721,580 counts from the 0 V point to count 0.

The sign is measured as well as specified: a positive pin lowered the
output, as `HP-10811AB-Manual` section 2-13 says it should.

Step 1 is a caution.  By the measured gain, the crystal after the
floating-input trim sat **3.7x10^-7 sharp** at the receiver's old pin
voltage -- the 0.9 Hz it still read at count 0, plus the 2.80x10^-7
between +65 mV and 4.568 V.  A floating EFC input is not 0 V; a trim
against one is off by most of the receiver's range.  Trim with the
input grounded.

Two counter measurements, a third apart, on parts one dash number
apart:

| | Per count | Over -5 V to +5 V, if linear |
| - | --------- | ---------------------------- |
| 58503A, `-60159`, this unit, measured | 3.94x10^-13 | +/- 3.1x10^-7 |
| Z3801A, `-60161`, Van Baak's measurement | 5.2x10^-13 | +/- 2.7x10^-7 |

The span column extrapolates each gain across the whole input; neither
oscillator has been driven to both ends.  No source here documents the
`-60161`, so its row is indicative.

## Where the unit stands

Measured on 2026-09-26, with the 10811-60159 ("The oscillator").
Since the retrim the receiver locks with the pin within millivolts of
0 V: it settled through +37.79 percent, against the 0 V crossing at
+37.63 percent on the line through the full-scale reading ("At full
scale"), which the seven-point fit's +37.6 extrapolates.  Downward, to
count 0, it has **2.84x10^-7** of pull, measured.  Upward the pin has not been driven: the count's
top end, 2^20 - 16, is 326,000 counts away, and neither the pin
voltage there nor the gain over that half is measured.

Which way the crystal ages decides which half matters.  The measured
downward half alone is 2.8 years at the -60159's specified maximum
aging of 1x10^-7 per year (`ocxo.md`).

During the coarse adjustment that ran into count 0 the hardware
condition register set both EFC bits, near full scale and at full
scale; with the retrimmed crystal both are clear.

The count's coupling to ambient and to the oven current, and why the
holdover was not the oscillator, are in
[`records/efc-regression.md`](records/efc-regression.md): the count
follows the room at the oven's normal residual;
`:DIAGnostic:ROSCillator:TCOefficient?` is c, EFC counts per unit of
oscillator current, applied at every update; and the oscillator was
never out of range.
