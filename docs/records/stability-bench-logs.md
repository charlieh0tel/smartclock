# Stability bench logs

What the bench 58503A's logs showed when the method in
[`stability.md`](../stability.md) was checked against them.

## The start-up

On the bench 58503A's log from 20 September to 25 October 2026 the
start-up rule found eight starts, 15.3 h in all: the power cycles of 26
September and 11 October and the power loss of 25 October (locked until
21:20:24 UTC, `PowerUp` from 21:22:28, locked at 21:40:44); its
holdovers, the longest 163 s, were not.  Over the half day of 25
October the start-up moved MDEV at 1000 s from 3.80 to 4.33 × 10⁻¹²,
the loop at 150 s having held the phase tighter.  Over the whole log
ADEV moved under 2 % and MDEV up to 8 % (lower at 200 s, higher by 5 %
from 2000 to 10 000 s), and MTIE at 10 to 50 s fell from 2.9 to 14 µs
to 100 to 150 ns: those excursions were the phase pulling in after
lock.

## Updates that land alike

A week of the bench 58503A's log, read by 2026-10-12, held 227 runs of
two updates on one value and 3 of three.  Read as one reading, each
left a hole, and the modified deviation, which then needed `3 m`
readings in a row, stopped at 2000 s where ADEV ran to 50 000.

## Missing readings and MDEV

A day of the bench 58503A's log, read on 2 January 2027, lacked 11 of
8640 readings, and its first hours were the noisy ones, the TCO having
been stepped then.  While a window of MDEV needed every reading, the
long taus were measured on the quiet stretches between holes, ten times
too low and with intervals that excluded the right value.  A 53230A
timed the same 1 PPS against a CNS Clock II over the day; its column is
MDEV of ten-second means.

| tau, s | every reading needed | triples | one in ten may be missing | triples | 53230A |
| ------ | -------------------- | ------- | ------------------------- | ------- | ------ |
| 1000 | 1.57e-12 | 6418 | 1.48e-12 | 8341 | 1.68e-12 |
| 2000 | 8.02e-13 | 4645 | 8.22e-13 | 8041 | 9.85e-13 |
| 5000 | 4.91e-14 | 1866 | 5.54e-13 | 7141 | 5.80e-13 |
| 10 000 | 2.25e-14 | 307 | 2.35e-13 | 5641 | 2.25e-13 |

## The ten-second mean

Measured on the bench 58503A, 25 September 2026: one hour of
`:DIAGnostic:PTIMe:TINTerval?` (the one-second reading) beside
`:SYNChronization:TINTerval?`, one pass a second through the daemon.

- The ten-second value is the mean of the ten one-second readings
  ending one poll before it appears, to 0.15 ns rms over 352 holds --
  the reply's 0.1 ns rounding.
- The one-second readings run −72.5 to +45 ns, standard deviation
  30.6 ns, the GPS engine's sawtooth uncorrected.
- allantools on both series:

  | tau, s | ADEV, 1 s readings | ADEV, 10 s means | MDEV, 1 s readings | MDEV, 10 s means |
  | ------ | ------------------ | ---------------- | ------------------ | ---------------- |
  | 10 | 5.34e-9 | 1.68e-9 | 1.69e-9 | 1.68e-9 |
  | 20 | 2.60e-9 | 7.44e-10 | 5.57e-10 | 5.39e-10 |
  | 50 | 1.03e-9 | 3.18e-10 | 1.68e-10 | 1.64e-10 |
  | 100 | 5.25e-10 | 1.67e-10 | 6.89e-11 | 6.72e-11 |
  | 200 | 2.71e-10 | 8.19e-11 | 2.76e-11 | 2.74e-11 |
  | 500 | 1.08e-10 | 3.06e-11 | 6.02e-12 | 6.02e-12 |

  MDEV agrees to 1 to 3 % at every tau, the difference being the count
  of windows.  ADEV from the means is 3.1 to 3.5 times lower at every
  tau to 500 s (√10 is 3.16), because white phase noise dominates the
  whole range: the one-second ADEV falls as 1/τ from 5.2 × 10⁻⁸ at 1 s
  all the way out.  On this receiver the plain Allan deviation of the
  record is not that of the 1 PPS anywhere measured; MDEV is exact
  throughout.

## The 1 PPS against the specification

Six hours of a locked bench 58503A's log, read by 2026-09-24, ran -62
to +81 ns, with reading-to-reading jumps up to 94 ns, within the 110 ns
of the 58503B specification (`stability.md`).
