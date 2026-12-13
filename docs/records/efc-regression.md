# The EFC regression on the 58503A

The bench 58503A's EFC count against ambient and the oven current, and
why its holdover was not the oscillator.  [`efc.md`](../efc.md) has the
scale, the pull and where the unit stands.

## What the count does with ambient

The count follows the room: over 46 hours and 137,333 samples, with the
aging trend removed, it correlates with internal temperature at
r = +0.88.  This is the oven's normal residual, not a failure.

The coupling is **+109 counts per degree C**, and the count is a
frequency knob:

    109 counts/C  x  3.94x10^-13 per count  (measured; `efc.md`, "The pull, measured")
        = 4.3x10^-11 per C

The 10811 specification is <2.5x10^-9 over 0 C to 71 C, an average of
about 3.5x10^-11 per C.  The measured residual is at that level.  A
failed oven would show the crystal's raw coefficient, two to three
orders larger.

### The reported tempco

`:DIAGnostic:ROSCillator:TCOefficient?` returned -33.65 on this unit
with the 10811-60159; both have since changed (`efc.md`, "The oscillator").
It is undocumented.  Before the firmware was read its units were
inferred as parts in 10^12 per degree C, from -33.65x10^-12/C against
the measured +4.3x10^-11/C -- the same size, opposite in sign.  The
firmware says otherwise (`firmware/loop.md`, "s, the oscillator current"):
the value is the constant c in the loop's EFC, u = K.f + B + I + c.s,
where s is the health monitor's oscillator-current channel (nominal
250), so its unit is **EFC counts per unit of oscillator current**, and
it is applied at every update, locked or not.  Nothing in the image
learns it: only this command's setter writes it, into the EEPROM
calibration block, after the console word `xcal` measures it by
fitting EFC against current.  The agreement in size was a coincidence
of units; the sign is that of the oven current's coupling to the EFC,
not of temperature's.

A Z3817A answers 0.  It has no oven-current channel to scale --
`:DIAGnostic:ROSCillator:CURRent?` is a stub answering -113 there --
so the term contributes nothing; the daemon logs the 0 all the same.

### The regression

If this 58503A applied that term as the Z3816A image does, the DAC
word (`:DIAGnostic:ROSCillator:EFControl:ABSolute?`) would move by
c times each step of the current channel
(`:DIAGnostic:ROSCillator:CURRent?`) at the update that saw it: the
channel here reads 93 to 118 in steps of 0.980, so -33.65 x 0.980 is
a jump of about 33 counts, down when the current rises.  Over the
locked record of 20 to 25 September 2026, 326,626 rows with both
values:

| At a current step | Steps | DAC change in the same row | 60 s later | 300 s later |
| ----------------- | ----- | -------------------------- | ---------- | ----------- |
| current up by one level | 2909 | +0.22 | -0.34 | -1.59 |
| current down by one level | 2905 | -0.13 | -0.05 | -0.48 |
| no change | 320,845 | 0.00 | -0.12 | -0.57 |

No jump: the mean change at a step is within a count of the rows with
no step, against 33 predicted.

That test is too blunt.  In the Z3816A image the s the loop reads is
not the fresh reading the query returns but the health monitor's
exponential average of it, s <- 0.1 x fresh + 0.9 x s on
each of its passes (`firmware/loop.md`, "s, the oscillator current"), and
a one-level flicker of an 8-bit reading is mostly dither about a mean
that moves slowly.

The step test does not see the term, but the receiver applies it.  On 2026-10-10 the bench 58503A, locked, was given
`:DIAGnostic:ROSCillator:TCOefficient 0` at 20:19:01 and -33.65 again
at 20:20:05, with `EFControl:ABSolute?` read every 4 s:

| | Before | After | Change | c x s, predicted |
| - | ------ | ----- | ------ | ---------------- |
| c to 0 | 708663 | 712389 | +3726 | +3728 (33.65 x 110.78) |
| c back to -33.65 | 712364 | 708625 | -3739 | |

Each change landed at the next update, 8 to 12 s apart, and the
receiver stayed `LOCK`.  So it applies its -33.65 at every update, as
the Z3816A image applies its c (`firmware/console.md`, "The 58503A image", has
the code).  The periodic
interrupt, 1024 ticks a second, signals `hmon_task` every ten ticks
(`firmware/structures.md`, "The tasks' cells"); `hmon_task` calls
`hmon_channel_step` every `CHANNEL_TICKS`, 10, of those; it steps round
robin through `MONITORS_CHANNELS`, 8; and `monitor_filter_add` keeps
`MONITORS_FILTER_KEEP`, 0.9, of the old value
(`rewritten/58503a-3704/monitors.c`).  So the oven current is filtered
in every 0.78 s, a time constant of about 7.4 s.  Two earlier RAM reads on the
bench suggested a slower update, once per 10 s; the code's cadence has
not been checked on hardware (`PLAN.md`, "Next", "The health monitor's
oven-current cadence").

The logged EFC contains c times the filtered current, so over intervals of minutes
a regression of the EFC on the current reads back the stored c, not
what the oscillator needs.

The -33.65 belonged to the 10811-60159.  On 2026-11-22 an
HP 05071-60219, S/N 3212A00483, was fitted in its place, and c was
stepped to -60, -64, -60 and -56 between 2026-11-23 and 2026-11-27,
then set to 0 at 2026-12-01 02:24:35Z.  With c at 0 the logged EFC
holds no term to read back, and the slope over those intervals, and
the level fit with aging removed, are both near the stepped values and
well beyond -33.65.  This is provisional: one day of the unit's log at
c = 0.

### It is not feedforward

Kusters' design paper puts the temperature loop in holdover:

> During the loss of the reference, HP SmartClock uses all of the data
> learned previously about the oscillator to control the oscillator
> [...] A control loop tracks temperature changes in the module and
> computes the correct offsets for the oscillator to remove temperature
> effects.

and the measurement of the response in lock:

> While locked to the GPS system, HP SmartClock employs enhanced
> learning to measure the aging and environmental response of the
> internal reference source.

Measure locked, apply in holdover.  The diurnal swing in the EFC while
locked is not compensation; it is what is being compensated.

The bench agrees.  A feedforward term computed from the reported
temperature would kick the DAC 30 counts at each 0.273 C boundary.
Across the 49 sustained steps in the log -- level held a minute either
side, rather than dithering across a boundary -- the mean DAC change
ten seconds later is **+0.02 +/- 0.43 counts**.

There is a feedforward term, but not from temperature: the firmware
adds c times the oscillator current to the EFC at every update
(`firmware/loop.md`, "The loop").  The oven current moves with ambient,
which is why a coefficient on it is called a temperature coefficient,
but the reported temperature is not an input to it, which is what the
step test above shows.

### Why the coefficient never changes

> Constants related to the aging of the oscillator are stored in RAM
> and are redetermined each time the receiver is turned on.  Constants
> related to temperature performance are stored on EPROM, since
> temperature performance does not substantially change during periods
> when the oscillator is not powered.

The two kinds are kept differently by design.  A tempco unchanged
across days is not a value failing to update.

## Not the oscillator

An OCXO aged past its EFC DAC's pull range presents as a unit stuck in
holdover; the development unit was suspected of this.  It is not the
oscillator, on this evidence:

- Locked with a valid reference in every sample since the log began
  carrying the condition registers.
- The diagnostic log shows nineteen holdover-and-relock cycles across
  two days in March 2025 and nothing since, which reads as GPS
  reception; an oscillator drifting out of range does not recover
  nineteen times.
- The EFC measurement settles the mapping in favor of the
  specification, leaving about a decade of tuning headroom.
- On 2026-09-26 the crystal was retrimmed with the EFC input grounded;
  the receiver now locks with the pin near 0 V, and the retrim measured
  the pull, 3.94 × 10⁻¹³ per count, 0.63 of the loop's assumed G
  (`efc.md`, "The pull, measured").

`:STATus:OPERation:HARDware:CONDition?` bits:

| Bit | Condition                        |
| --- | -------------------------------- |
| 0   | Selftest Failure                 |
| 1   | +15V Supply Exceeds Tolerance    |
| 2   | -15V Supply Exceeds Tolerance    |
| 3   | +5V Supply Exceeds Tolerance     |
| 4   | Oven Supply Exceeds Tolerance    |
| 6   | EFC Voltage Near Full-Scale      |
| 7   | EFC Voltage Full-Scale           |
| 8   | GPS 1 PPS Failure                |
| 9   | GPS Failure                      |
| 10  | TI Measurement Failed            |
| 11  | EEPROM Write Failed              |
| 12  | Internal Reference Failure       |

`:STATus:OPERation:HOLDover:CONDition?` bits: 0 Holding, 1 Waiting to
Recover, 2 Recovering, 3 Exceeding Threshold.

Bits 6 and 7 plus `:SYNChronization:HOLDover:WAITing?`, which returns
`HARDware | GPS | LIMit | NONE`, separate an oscillator fault from a
GPS or antenna fault.
