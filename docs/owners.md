# Firmware defects an owner may meet

These are sound instruments, and most of this needs an unlucky moment.
It was found by reading the firmware and running it in an emulator; the
wrong date is seen on real receivers too.  Each link goes to the full
entry ([all](firmware/58503a-3704-defects.md),
[by model](firmware/defects-by-model.md)).

| What you see | Models | What to do |
| ------------ | ------ | ---------- |
| [It restarts over and over](#it-restarts-over-and-over) | Z3815A, 58503B, Z3805A 1.01.03 | Power-cycle |
| [The same, and it never answers](#it-restarts-over-and-over) | Z3817A | No command or power cycle ends it; watch the EFC |
| [A fault, but no alarm](#a-fault-but-no-alarm) | all but the 58503B | Check the status screen too |
| [No lock after a restart](#no-lock-after-a-restart) | 58503A, Z3801A, Z3805A 3543B, Z3816A, Z3817A | Power-cycle, or send a command |
| [A command restarts it or drops its lock](#a-command-restarts-it-or-drops-its-lock) | all | Avoid those commands |
| [A setting or survey does not take](#a-setting-or-survey-does-not-take) | all | Read the error queue, and check that a survey started |
| [The time is a second off](#the-time-is-a-second-off) | all | Let it correct itself |
| [The date is 1024 weeks early](#the-date-is-1024-weeks-early) | all | Correct it where you use it |

**Your firmware** is the last field `*IDN?` answers:
`HEWLETT-PACKARD,58503A,0000A00000,3704-C`.
"All" is the eight studied: 58503A 3704, 58503B 1.01.04, Z3801A 3543,
Z3805A 3543B and 1.01.03, Z3815A 4010, Z3816A 4001, Z3817A 3752.  Others
are unknown.

A *restart* is the receiver's own, as after a crash; a *power cycle* is
off and on.  *smartclock* is this project's
[monitoring software](monitoring.md).

## It restarts over and over

- [Z3815A](firmware/defects-by-model.md#z3815a-4010-any-warm-restart):
  any one restart starts it.  A power cycle ends it.
- [58503B, Z3805A 1.01.03](firmware/defects-by-model.md#58503b-10104-and-z3805a-10103-a-warm-restart-with-the-saved-efc-at-either-end):
  a restart, once the oscillator is out of tuning range.  A power cycle
  ends it until the next.
- [Z3817A](firmware/defects-by-model.md#z3817a-3752-a-saved-efc-at-either-end):
  the same oscillator, with no restart needed.  A power cycle does not
  end it.

**Do:** watch the EFC, the oscillator's tuning voltage, and have the
oscillator seen to before it reaches either end.

**smartclock** shows "EFC near full scale" in red.

## A fault, but no alarm

- [The Alarm lamp stays dark](firmware/defects-by-model.md#z3801a-3543-both-z3805as-and-z3816a-4001):
  for any fault on the Z3801A; for an oven supply's on both Z3805As and
  the Z3816A.  The status screen does say "Oven Pwr: Err".
- [The primary oven's failure is never reported](firmware/defects-by-model.md#z3801a-3543-and-z3805a-3543b)
  on the Z3801A and Z3805A 3543B, on the screen either.
- [A restart hides a failed self-test](firmware/58503a-3704-defects.md#conditions-that-outlast-a-restart-are-not-raised-again),
  which then reads as passed, on all but the 58503B and Z3805A 1.01.03.

**Do:** look at the status screen now and then.  After a
restart, power-cycle only if something looks wrong: it does not lock
again, or its log says "Self-test failed".  That runs the self-test
again, but costs the lock and a warm-up.

**smartclock** shows any fault the receiver reports, lamp or no lamp, and
logs each restart.

## No lock after a restart

- [Stuck at "Power-up"](firmware/58503a-3704-defects.md#a-restart-during-the-gps-set-up-leaves-it-in-power-up-for-good):
  it restarted while setting up its GPS engine.
- Stuck in holdover: it restarted within seconds of a change to the
  [antenna delay](firmware/58503a-3704-defects.md#a-restart-during-gpsrefadel-or-diagtoff-holds-the-loop-over),
  or, but for the Z3817A, to the
  [position or survey](firmware/58503a-3704-defects.md#a-restart-just-after-a-gps-setting-can-stop-the-lock).
- [Its 1 PPS moved, by up to half a second](firmware/58503a-3704-defects.md#a-restart-without-the-gps-1-pps-shifts-the-1-pps-output):
  the GPS engine's pulse was missing when it restarted.

**Do:** if stuck, power-cycle.  If its 1 PPS moved, send
`:SYNC:HOLD:REC:LIM:IGN`; to a Z3801A `:ROSC:HOLD:REC:LIM:IGN`, then
`:PTIM:SYNC:IMM` [while it recovers](firmware/defects-by-model.md#z3801a-3543-and-z3805a-3543b).

**smartclock** warns in red of a receiver stuck in holdover for ten
minutes, with what ends it, but not of one stuck at "Power-up".

## A command restarts it or drops its lock

- [A line starting with the byte 0xE2](firmware/58503a-3704-defects.md#a-byte-0xe2-at-the-start-of-a-command-hangs-the-port),
  as a pasted curly quote does, hangs and then restarts all of them, the
  Z3801A only if set to 8 data bits.
- [`:GPS:POS LAST`](firmware/58503a-3704-defects.md#setting-the-position-already-held-drops-the-lock)
  drops the lock of a receiver holding its position:
  58503A, 58503B, Z3801A, Z3805A 3543B, Z3816A.

**Do:** type commands, do not paste them.  Do not send `LAST` while locked.

**smartclock**'s daemon refuses both as installed.

## A setting or survey does not take

- [A position set while it holds one](firmware/58503a-3704-defects.md#a-refused-gps-setting-is-stored-and-saved-all-the-same)
  is refused with -200, yet reads back as if taken: 58503A, 58503B,
  Z3801A, Z3805A 3543B, Z3816A.
- [The Z3817A](firmware/defects-by-model.md#z3817a-3752) accepts GPS
  settings and surveys with no error, and never acts on them.
- [The Z3805A 1.01.03](firmware/defects-by-model.md#z3805a-10103) runs a
  survey only if asked in the first half minute after power-on.
- [A survey asked for as another ends](firmware/58503a-3704-defects.md#a-survey-asked-for-as-another-ends-never-runs)
  gives no error and never runs: 58503A, 58503B, Z3801A, Z3805A 3543B,
  Z3815A, Z3816A.

**Do:** read `:SYST:ERR?` after a setting.  Ask for a survey only when
`:GPS:POS:SURV:STAT?` gives 0, and check that it then gives `ONCE`.

**smartclock** logs the errors.

## The time is a second off

- [Around a leap second](firmware/58503a-3704-defects.md#leap-seconds-are-applied-at-the-wrong-time-or-lost):
  the 58503A and 58503B can apply one early, and they and the Z3805A
  1.01.03 can miss one.
- [After a restart](firmware/58503a-3704-defects.md#the-clock-loses-a-second-over-a-warm-restart),
  for some 2 s if it had locked, on all but the 58503B and Z3805A 1.01.03.

**Do:** wait; its next check against GPS sets it right.

**smartclock** shows "time reset" in red when the clock is
corrected.

## The date is 1024 weeks early

[A GPS engine past its week-number rollover](firmware/58503a-3704-defects.md#dates-1024-weeks-in-the-past)
gives a date 7168 days in the past.  The time of day, 1 PPS and 10 MHz are not affected.

**Do:** add the 7168 days where you use the date.

**smartclock** shows the corrected date beside the receiver's own.
