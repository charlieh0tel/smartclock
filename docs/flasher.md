# Flashing firmware

`smartclock-cli flash` checks a firmware image and the receiver it is
for; with `--write` it erases and programs the receiver's flash through
its installer, checks that the new primary boots, and reads the written
range back.  It is the only command that erases or programs.  The
installer it drives, and what the firmware does across an install, are
in [`firmware/restart.md`](firmware/restart.md), "The installer" and
"The flasher".

## Before it runs

`smartclock-cli flash` uses the serial port directly.  Stop the daemon
for that port first; the flasher has no daemon socket mode and does
not discover or probe other ports.  It finds the port's line settings
as the other commands do (`smartclock::attach`): the given `--baud`
and `--framing` first, then the others these receivers use, reading
the probe's errors off the queue before its checks.  `--device` also
takes `tcp://host:port`, at the line settings its serial server holds
and with no probe, and `rfc2217://host:port`, probed as a local port
([`running.md`](running.md), "A receiver on the network").
`--capture` records the exchange to a new file, as for every command;
an existing transcript is refused, not overwritten.

A firmware of another revision starts from its settings' defaults
("Saving and restoring settings", below).  The tool does not restore
settings.

## Running it

Replace the placeholders below with the image path, device and
receiver serial.

Inspect the file without opening hardware:

```
smartclock-cli flash <firmware.bin>
```

It prints the image line and says the image was inspected only and
nothing was sent to a receiver.

Check the connected receiver without changing language or flash:

```
smartclock-cli --device <device> flash <firmware.bin> \
  --serial <serial>
```

It ends with a line saying the checks passed, nothing was written, and
`--write` writes the image.

Reinstall that dump:

```
smartclock-cli --device <device> \
  flash <firmware.bin> --serial <serial> --write
```

`--write` needs `--device` and `--serial`.  `--no-readback` skips
reading the written range back after writing.

## The images it accepts

The image catalog accepts these full 512 KiB dumps by exact SHA-256:

| Model | Primary revision | Installer in the dump | Writable start | Revision string at |
| --- | --- | --- | --- | --- |
| Z3801A | 3543 | Peru | `0x10000` | `0x12eee` |
| Z3805A | 3543B | Peru | `0x10000` | `0x12eee` |
| Z3805A | 1.01.03 | Peru | `0x10000` | `0x13048` |
| 58503A | 3633 | Oman | `0x10000` | `0x12fea` |
| 58503A | 3704 | USA | `0x10000` | `0x1309c` |
| Z3816A | 4001 | USA | `0x20000` | `0x22ff8` |

The last column is where the primary keeps its revision string,
NUL-terminated, between an `unlk a6; rts` and the primary's copyright
string; `read-registers` reads it there.  The
three Peru dumps have the same boot region, byte for byte, below
`0x10000`.

It rejects modified files, chip dumps (`join-chips` makes an image of
them) and S-record input.  A model without a dump (such as 59551A) is
refused until its image and layout can be audited.

The flasher does not know the GPS engine.  The Z3805A's 3543B speaks
to a Motorola Oncore and its 1.01.03 to a Furuno
([`firmware/z3805a-1.01.03.md`](firmware/z3805a-1.01.03.md), "The GPS
engine"), and either flashes onto either board.  An image for the
other engine runs without GPS until it is reflashed, which the boot
flash and installer, never written, always allow.

Cross-revision flashing is allowed between catalog images of the same
model and layout, and with `--experimental` of another model with the
same layout.  It has been done on hardware between stock images over
serial (owner, 2026-12-31), which revisions not recorded.  Simulator tests
cover 58503A 3633 to 3704 and 3704 to 3633, and Z3805A 1.01.03 to 3543B and 3543B to 1.01.03, comparing the
downloaded primary bytes and the original protected boot bytes.  What
a revision change does to the settings: "Saving and restoring
settings", below.

## What it checks

Model and running primary/installer revision must match an audited
profile; the candidate's model must match the receiver (with
`--experimental`, see below).  Writing requires the expected serial,
and the identity's revision suffix must not change on entering the
installer.  After programming, a changed suffix is reported separately
from a successful primary boot; its behavior across upgrades is not
established.  This relies on the receiver's EEPROM identity, not
independent board identification.

The installer is checked only against the model/layout allowlist, not
against the primary revision it was entered from: a 58503A running
3704 can keep the Oman installer from 3633 after an upgrade.  The table gives the
installer bundled in each dump; not every allowlisted
installer/primary pairing has been tested.  The CLI reports this
policy in check-only mode and immediately before erase.

Without `--experimental`, errors the receiver held from before the run
stop even check-only mode, and all are listed.  The session reads them
off the queue as it meets them, so no command is judged by an older
error ([`protocol.md`](protocol.md), "The error prompt"); run again
once they are understood.  The tool never sends `*CLS`.

## Writing

Only the model's writable range is downloaded, as word-aligned 64-byte
S2 records, each passed as a quoted SCPI string
([`firmware/restart.md`](firmware/restart.md), "The flasher", says
why).  The tool does not write the boot area or EEPROM.  It checks for
blank flash after erasing, waits for each record's prompt and checks
the error queue before continuing.

Final verification switches to PRIMARY, which runs the model's boot
checksum checks, then requires the same serial and the candidate
revision in PRIMARY.  Then, unless given `--no-readback`, it reads the
range it wrote back through the debug console, as `smartclock-cli
read-flash` does, requires it to equal the image, and returns the port
to SCPI as `read-flash` does (see
[`firmware/console.md`](firmware/console.md), "Reading memory through
it").  The boot region below the primary, which the write never
touches, is neither read nor compared, so a unit keeping another
installer than the image's passes.  That adds several minutes.  For a
primary with no known installer exit, such as the Z3816A's or the
Z3805A 1.01.03's, it says so and relies on `halt` alone: for a catalog
image by the image's model and revision, the revision the unit reports
after the write; for another image by the model and revision the unit
reports.  The console finds the exit by the code in flash, not by
`*IDN?`, so after another model's catalog image it is the image's.

A firmware that does not take over the settings another firmware left
("Saving and restoring settings", below) may queue -315,
"Configuration memory lost" (097-59551-02 A-9), at its first start.
Once the image is verified as booted, `flash` prints that as a note,
goes on to the readback and exits 0.  Any other error of the first
start, alone or beside it, and -315 at any other point of the run,
fails the run.

Simulator tests compare all bytes after programming for each catalog
image, protected boot region included, and run the readback through a
stand-in for the console over a 58503A that keeps another installer
under the 3704's primary.

## `--experimental`

`--experimental` also takes an image the catalog lacks, whatever its
bytes, and writes it as given.  Only its size is checked: it must be a
full 512 KiB address-zero image, since the write erases the receiver's
whole writable range, from the writable start to the end of the
512 KiB of flash, and programs every record of it from the image's
bytes at the same addresses.  Nothing in the image names its model,
layout or revision to the tool: the layout, and so the writable start,
is that of the catalog firmware the receiver runs, its primary or its
installer, or, for a unit running a primary the catalog lacks, that of
the catalog installer it enters.  The image's bytes below the writable
start, its boot region, are not written, as for any image; when they
differ from the catalog's boot region for the installer the unit runs,
the tool says so.  Inspected without a device, such an image is
reported by its size and SHA-256 only.  A catalog image loads the same
with the flag or without it.

With `--experimental`, for any image, catalog or not, the receiver
checks above go as follows.  These still refuse: the unit's serial,
against `--serial`; a model the catalog lacks; for a catalog image, its
flash layout against the unit's, that of the primary the unit runs (or
of its model, for a primary the catalog lacks) before INSTALL and that
of the installer it reports after ("incompatible flash layout"); an
installer the catalog lacks, which leaves no flash layout ("installer
not in the catalog, so no flash layout to write"); a model after
INSTALL other than the one before it; a language answer that is
neither PRIMARY nor INSTALL; a unit not in its installer after
INSTALL; an error queue that cannot be read empty; an error in the
queue once the unit is in its installer, before erasing ("receiver
error:" and the entry); the write's own checks, the blank erase and
the error queue after each record; and after programming, the unit
answering in PRIMARY with the same serial.  When the command itself
sent INSTALL before such a refusal, the refusal says so and gives the
language the unit reports; `:SYSTem:LANGuage "PRIMARY"` returns a unit
in its installer to its primary, and the command does not send it.  A
unit that still reports PRIMARY after the command sent INSTALL is
refused, with the flag or without, with "this run sent
:SYSTem:LANGuage "INSTALL" and the unit still reports language
PRIMARY:", its identity, and "nothing was erased".  These print one
line each, starting `--experimental:` and saying what was found, and
the run goes on: a manufacturer other than HEWLETT-PACKARD or
SYMMETRICOM; a revision without a one-letter suffix ("revision has no
one-letter suffix:" and the identity); a revision suffix changed on
entering the installer; `:SYSTem:LANGuage?` disagreeing with the
revision; errors queued before the run, read off the queue and listed;
and, for a catalog image, a model other than the unit's when its flash
layout is the unit's ("image is for Z3805A, receiver is model 58503A",
for the Z3805A's 3543B image on a 58503A).  A revision without a suffix
is matched against the catalog whole.  On entering the installer a
missing suffix differs from a present one and equals another missing
one; the line names a missing suffix `none`, as does the line after
programming that says the suffix changed.  Under the flag the language
answer alone decides whether the unit is in its installer: a unit
answering INSTALL is sent no INSTALL and is erased and programmed
though its identity names a primary.  A unit of a catalog model
running a primary the catalog lacks, as after writing an image the
catalog lacks, is sent into its installer, and the flash layout is
that of the installer it reports; so the stock image, given with
`--experimental`, writes stock back.  Without the flag such a unit is
refused after `*IDN?`, with "unsupported running firmware or
installer" and its identity.

Another model's catalog image is written at the unit's layout, from
the writable start the two share, as any catalog image is.  After
programming, the unit must answer in PRIMARY with the same serial and
the image's revision; the model it reports, the unit's or the
image's, is not compared: `*IDN?` gives the model of the EEPROM's
identification record, or the image's own when that record is bad
([`firmware/storage.md`](firmware/storage.md), "The identification
record").  The simulator keeps the unit's.

For an image the catalog lacks, in place of the allowlist notice, the
command prints that the receiver's checks passed, but for those
printed under `--experimental`, and the image's content is not checked.
A check only of a catalog image that printed such a line ends without
the word "Compatible".
After programming, the unit must answer in PRIMARY with the same
serial; the revision it reports, if any, is printed, not checked.  The
readback compares the written range with the image as for any other.

## When a run stops

An error stops the transfer, with no automatic write retries or
reboot.  Keep the daemon stopped and rerun the same command with a new
transcript path to restart from erase in the surviving installer.
Ctrl-C during a write stops before the next record, never inside one,
and prints that command, with the transcript renamed; before the
erase it stops with nothing written.  During the readback it stops
before the next kilobyte and still returns the port to SCPI.  A second
Ctrl-C exits at once.  `read-memory` and its kin stop the same way.

A load interrupted part way that leaves invalid primary checksums can
be retried over the serial port, from the installer the next power-up
lands in ([`firmware/restart.md`](firmware/restart.md), "The
installer"); a primary that boots but cannot enter INSTALL is "Forced
installer entry with an unusable primary" there.

## Saving and restoring settings

    smartclock-cli --device /dev/ttyUSB0 save-settings --out 3710A01056.toml
    smartclock-cli --device /dev/ttyUSB0 restore-settings --from 3710A01056.toml

A receiver keeps its settings in its EEPROM's NV register, stamped with
the firmware revision that wrote it.  Read from the firmware, in every
image: at power-up a record another revision wrote is not loaded
(`nv_slot_valid` compares the revision), so the settings take their
defaults, which are saved and reported as configuration lost
(`nv_restore`;
[`firmware/storage.md`](firmware/storage.md), "The NV
register").  By that reading nothing is in the error queue, yet a first
start after a flash may show -315 ("Writing", above).  `save-settings`
before a firmware change and `restore-settings` after it, in either
direction, exist for that, and assume it.

`save-settings` sends only queries: each setting's query, and
`:GPS:POSition:HOLD:STATe?` before the position.  It writes a new
file, refusing an existing one, and fails, after writing what it
read, if a query failed.

What is restored, in this order:

1. The position held, from `:GPS:POSition:HOLD:LAST?`, saved only
   while the receiver holds one.  Sent first: sending it holds that
   position and ends any survey (097-59551-02 5-9, 5-10), and an
   elevation mask above 15 degrees is not for a survey (5-13).  A
   receiver holding another position starts a survey first ("A receiver
   that holds another position", below).
2. The survey at power-up, answered 0 or 1 and sent OFF or ON.
3. The elevation mask.
4. The ignored satellites: the set commands add to their lists, so
   those ignored now but not saved are sent to `INCLude` and those
   saved but not ignored now to `IGNore`.
5. The antenna delay.
6. The holdover duration threshold.
7. The time zone.
8. The time code format.
9. The status groups' positive transition filters, then their negative
   ones, then their enables, then `*ESE` and `*SRE`, so that the alarm
   is the last thing set.

[`firmware/nv-settings.tsv`](firmware/nv-settings.tsv) lists every
field of the 58503A 3704's NV register and what it is to these
commands: `restored`; `undocumented`, set only by a command no manual
gives (the survey's length, RAIM, the limit thresholds, the debug
switches); `no-query`, the questionable condition's user bit, which
has no query of its own; `59551a`, the 59551A's pulse, data format and
time stamp settings, which the command table leaves out; `state`, the
survey state and the pending leap second; and `unused`.  A test holds
it to the C structure and to the list above.

The serial port's baud, parity, data and stop bits, pacing and duplex
are saved, compared and printed, never sent: `:SYSTem:COMMunicate`
changes the link itself.  The 58503A 3704 keeps them in its parameter record, which
carries no revision, so a firmware change keeps them
(`parameter_record_read`).

`restore-settings` reads the whole file first and refuses it, sending
nothing more than identifying the receiver, for a table or key it does
not know or a model other than the receiver's; another serial or
firmware is one line on stderr, and it goes on.  For each setting the
file holds it sends the query; sends the set command only when the
answer differs, by value, `+10` being `10`; and reads it back.  A value
outside the command table's range for its command is not sent.  A
setting the receiver refuses, by the error prompt, is reported with the
receiver's error and the rest go on.  One line a setting on stdout:
`unchanged`, `restored` with what it was, `left`, `failed` with why,
and `note` before one whose set command does more than set it: the
position, the antenna delay, which can put a locked receiver into
holdover (097-59551-02 5-17), the time zone, which offsets every time
the receiver reports (5-60), and the time code format.  The tally goes
to stderr.  It exits 0 when every setting in the file is as saved, 3
when one was left (a serial port setting that differs, or a setting
the receiver's model has no command for in the table), and 1 when one
failed.  `--dry-run` sends only queries and prints `would` and the
command for each it would send.

### A receiver that holds another position

Most models refuse a new position with -200 while they hold one, and
take it while they survey.  So where it holds another than the saved
one, `restore-settings` sends `:GPS:POSition:SURVey:STATe ONCE`
(097-59551-02 5-11), then the position, then asks whether it is held;
`--dry-run` prints both commands.  Where the saved position is already
held it sends neither.

A receiver that refused a position answers `:GPS:POSition:HOLD:LAST?`
with it all the same
([`firmware/58503a-3704-defects.md`](firmware/58503a-3704-defects.md),
"A refused GPS setting is stored and saved all the same").  So where
that answer is the saved position, `:GPS:POSition:ACTual?` is asked
too, and a receiver whose engine is elsewhere, by more than its
rounding, counts as holding another.

If the position still fails after the survey has begun, the `failed`
line says so: the receiver is surveying, and will hold what it surveys.
Run `restore-settings` again to hold the saved position.

No manual gives the refusal or says when a position is accepted.  In
the emulator, on HP's own images (2026-12-24):

| Image | Another position while holding | Straight after `ONCE` |
| ----- | ------------------------------ | --------------------- |
| 58503A 3704, 58503B 1.01.04, Z3801A 3543, Z3805A 3543B, Z3816A 4001 | refused, -200 | taken at the next prompt |
| Z3805A 1.01.03 | taken | `ONCE` itself is refused, -300; the position is taken |
| Z3815A 4010 | taken | taken at the next prompt |

The Z3805A 1.01.03's refusal is a defect of its own
([`firmware/defects-by-model.md`](firmware/defects-by-model.md),
"Z3805A 1.01.03"); on any refused survey the position is sent anyway,
with a `note`.  Not tried on a receiver.

### What a file holds

A setting deleted from the file is left alone: delete the position to
keep a receiver whose antenna has moved from holding the old one.  A
receiver surveying when saved keeps no position, and restoring leaves
its position alone.

The file:

    [receiver]
    manufacturer = "HEWLETT-PACKARD"
    model = "58503A"
    serial = "0000A00000"
    firmware = "3704-C"
    saved = "2026-12-12T03:17:13Z"

    [settings]
    position = "N,+45,+0,+0.00000E+000,W,+100,+0,+0.00000E+000,+5.00000E+001"
    survey_at_powerup = "1"
    elevation_mask = "+10"
    ignored_satellites = "+0"
    ...
    service_request_enable = "+136"

    [serial_port]
    baud = "+19200"
    ...

Each value is the receiver's answer as it gave it.  Other models: the
58503B answers the same commands.  The Z3801A, the Z3805A on either
firmware, the Z3815A and the Z3816A have every setting above, some
under the `z3801` tree's own spellings
([`commands.md`](commands.md)): 097-z3801-01 gives them (4-4 to 4-11),
but for the survey at power-up, the position's hold state and the time
zone, which are in the images' trees and in 097-59551-02.  The Z3817A
takes a setting for its GPS engine with no error and never sends it
([`firmware/defects-by-model.md`](firmware/defects-by-model.md),
"Z3817A 3752"), and the table has no set command for it: every
setting is reported `left`.

A status register keeps only the bits it uses: a value edited by hand
to one with others reads back without them, and is reported `failed`.
A value the receiver gave is taken back as given.  In the emulator, on
HP's own images of the five, every setting was set to a value unlike
what it was, saved, changed, and restored as saved, and answered so
after a power cycle (`make emulator-slow`, `restore_settings`; not
tried on a receiver).

Let a receiver run for a minute after a restore before anything
restarts it.  A restart within seconds of a new position, survey or
antenna delay can leave a Z3801A, a Z3805A on 3543B or a Z3816A in
holdover, as it can a 58503A, and one within seconds of an antenna
delay a Z3815A
([`firmware/58503a-3704-defects.md`](firmware/58503a-3704-defects.md),
"A restart just after a GPS setting can stop the lock" and "A restart
during `:GPS:REF:ADEL` or `:DIAG:TOFF` holds the loop over"); a power
cycle clears it.

Through a daemon, found by `--serial` or named by `--daemon`, both
work by the daemon's `query`, so `restore-settings` needs the daemon's
`--allow-control`; without it each set is reported failed with the
daemon's refusal.  With `--device`, stop the port's daemon first.  It
then waits at least 30 s for each command, whatever `--timeout` says: a
setting for the GPS engine is answered only once the engine has it, up
to 5 s in the emulator.  A daemon waits 5 s, which a position on a
Z3805A's 1.01.03 can outlast, so use `--device` there.
