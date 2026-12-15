# Running the daemon

## Installing

There are two Debian packages, of one version, built from one tree:

| Package | Programs | For |
| - | - | - |
| `smartclock-utils` | `smartclock-cli`, `smartclock-sim`, `smartclock-gps-feed` | a receiver on the bench, a flash or ROM read, a daemon on another host; no service, no user |
| `smartclockmon` | `smartclockd`, `smartclock-web`, `smartclock-exporter`, `smartclock-sensord` | a host that logs a receiver: the units, their `/etc/default` files and the `smartclockd` user |

`smartclockmon` requires `smartclock-utils` of exactly its own
version, so installing it installs both, and the two upgrade together.
It recommends `temper`, whose udev rules let `smartclock-sensord` read
TEMPer sticks; without it the service reads only hwmon and IIO sensors
(`docs/sensors.md`).

    sudo apt install ./smartclock-utils_<version>_amd64.deb      # the tools alone
    sudo apt install ./smartclock-utils_<version>_amd64.deb \
                     ./smartclockmon_<version>_amd64.deb         # the daemon and web view too

From the APT repository, `sudo apt install smartclockmon` brings
`smartclock-utils` along.

The daemon is a template unit, `smartclockd@.service`, one instance
per serial port, named by the port as `serial-getty@` is:
`smartclockd@ttyUSB0` opens `/dev/ttyUSB0`.  Instances are named for
ports and logs for receivers, since receivers move between ports.

    sudo systemctl enable --now smartclockd@ttyUSB0
    sudo usermod -aG smartclockd $USER        # then log in again

The packages put the binaries in `/usr/bin`; `smartclockmon` creates a
`smartclockd` system user in `dialout`, and enables nothing: you name
the port.  `smartclock-utils` alone creates nobody, so `smartclock-cli`
run directly on a port needs your own access to it, `dialout` on
Debian.

`ttyUSB0` moves when another adapter is plugged in.  For a stable
name, either escape the by-id path into the instance name:

    sudo systemctl enable --now \
        "smartclockd@$(systemd-escape --path /dev/serial/by-id/usb-...-port0 | sed 's,^dev-,,')"

or give the adapter a short name with a udev rule and use that:

    # /etc/udev/rules.d/70-smartclock.rules
    SUBSYSTEM=="tty", ENV{ID_SERIAL}=="<from udevadm info>", SYMLINK+="smartclock/bench"

    sudo systemctl enable --now smartclockd@smartclock-bench   # /dev/smartclock/bench

The instance name is a path under `/dev` with `/` written as `-`;
`systemd-escape` does the rest.

The socket is mode 0660, group `smartclockd`, so only members of that
group reach the daemon with `smartclock-cli`.
Group membership is the entire authorization model: anyone who can
open the socket may issue whatever the daemon is configured to allow.

`--listen HOST:PORT` (`SMARTCLOCKD_LISTEN`) has the daemon listen on
TCP as well, for clients on other hosts, which name it
`--daemon tcp://HOST:PORT`.  A client's `--daemon` takes the socket's
path or a `tcp://` address.  Nothing decides who may connect over TCP:
anyone who can reach the port may issue whatever the daemon allows.
The port is the daemon's alone, so give each instance its own in a
drop-in.  `smartclock-sensord` takes the same flag,
`SMARTCLOCK_SENSORD_LISTEN`.

Check the install:

    systemctl status smartclockd@ttyUSB0
    smartclock-cli daemons
    smartclock-cli --serial <serial> diagnose
    sudo -u smartclockd ls /var/lib/smartclockd/
    sudo -u smartclockd sqlite3 /var/lib/smartclockd/<model>-<serial>.sqlite \
        "select count(*), max(at) from snapshot;"

The log file, named after the receiver, appears once the receiver
has answered `*IDN?`.

Room temperature and the like come from a service of their own,
`smartclock-sensord`, one per host and also not enabled.  Name the
sensors in `/etc/default/smartclock-sensord` first, then
`sudo systemctl enable --now smartclock-sensord`, and check it with
`smartclock-cli sensors`; `docs/sensors.md` has the details.

### Finding a daemon

`smartclock-cli daemons` lists the instances under `/run/smartclockd`,
one line each: the instance, the socket to give `--daemon`, what it
found there, and the port the daemon says it holds:

    ttyUSB0 /run/smartclockd/ttyUSB0/socket: running, 58503A serial 0000A00000 firmware 3704-C on /dev/ttyUSB0
    ttyUSB1 /run/smartclockd/ttyUSB1/socket: running, receiver not answering (last ...; link down: ...) on /dev/ttyUSB1
    ttyS0 /run/smartclockd/ttyS0/socket: waiting for a receiver
    ttyS1 /run/smartclockd/ttyS1/socket: not running (stale socket: connection refused)
    ttyS2 /run/smartclockd/ttyS2/socket: cannot tell (permission denied; are you in its group?)
    ttyS3 /run/smartclockd/ttyS3/socket: not answering (it did not answer within ...)

The receiver is the daemon's own account, from memory, so nothing is
sent to it.  A daemon opens its socket only once a receiver has
answered, and systemd removes a stopped unit's directory, so an
instance directory with no socket is a daemon waiting for its first
receiver.  One that has stopped leaves its socket behind, which nobody
answers on: "not running (stale socket ...)".  A daemon too old to
report its port shows none.
`--run-dir` looks elsewhere; a daemon given a `--socket` outside any
run directory, or only `--listen`, is not found.  Where there are no
Unix sockets it asks the default daemon, `tcp://127.0.0.1:9978`.
With nothing found it says so and succeeds.

### Listing the ports

`smartclock-cli devices` lists the host's serial ports, one line each:
the port and what is on it, then, each after ` | `, the USB adapter
and the port's other names, such as under `/dev/serial/by-id`:

    /dev/ttyS0: free
    /dev/ttyUSB0: daemon ttyUSB0, running, Z3801A serial 0000A00000 firmware 3543-A | usb 1a86:7523 USB Serial | /dev/serial/by-id/usb-1a86_USB_Serial-if00-port0
    /dev/ttyUSB1: free | usb 0403:6001 FTDI FT232R USB UART | /dev/serial/by-id/usb-FTDI_FT232R_USB_UART_...-if00-port0
    tcp://127.0.0.1:5025: daemon sim, running, Z3801A serial 0000A00000 firmware 3543-A
    unknown: daemon ttyUSB2, not answering (it did not answer within ...)

A port a daemon holds is named by the daemon, which says which port it
was given, so nothing is sent to its receiver; the rest of the line is
as `daemons` gives it.  A daemon on `tcp://`, or on a port the system
does not list, has a line of its own.  One that does not say -- it is
not answering, or is older than `devices` -- is placed by its instance
name, as the unit opens `/dev/%I`, and failing that is on an
`unknown` port.

Listing opens no port.  Every other port is `free`: no daemon holds
it, though another program may.  `--probe` asks each free port
`*IDN?`, together, exactly as a daemon attaching does: at `--baud` and
`--framing`, then at the settings receivers are found at, reading off
the error queue whatever the wrong settings left there:

    /dev/ttyS0: free, 58503A serial 0000A00000 firmware 3704-C at 9600 8N1
    /dev/ttyS1: free, not identified (...)

Each setting tried on a port that does not answer costs `--timeout`,
so a probe takes a few of them.  It sends a line ending at each setting
and, to what answers with a prompt, `*IDN?`, after `:SYSTem:ERRor?`
until the queue is empty if the first setting did not answer.  But
opening a port also raises its modem lines, which resets some boards,
and a program holding a port without an exclusive lock has its replies
taken.  A daemon that does not say which port it holds keeps its
unit's port, `/dev/%I`, from the probe if there is one; the others are
probed anyway, and what was skipped for it is said on standard error.

### Picking a receiver by its serial

Ports are not receivers: after the USB adapters enumerate in another
order, `smartclockd@ttyUSB0` is attached to what `ttyUSB1` was.  So
`smartclock-cli` names the receiver instead, by the serial number its
`*IDN?` gives, which `daemons` lists:

    smartclock-cli --serial 0000A00000 diagnose
    SMARTCLOCK_SERIAL=0000A00000 smartclock-cli query :SYSTem:STATus?

Alone, `--serial` finds the daemon under the run directory attached to
that receiver, and with none or more than one says so, listing every
daemon found.  `--daemon` names one outright, for one on TCP or a
socket outside the run directory; `--device` opens the port directly.
With either, `--serial` checks that it reaches that receiver, and
refuses before anything is sent to a different one:

- through a daemon, by the daemon's `info`, answered from memory, and
  again by the daemon itself for each query, note, fact and
  `clear-error`, so a
  receiver swapped in between is refused too.  A daemon too old to do
  that, or not yet attached to a receiver, is refused.
- directly, by `*IDN?`, sent first.  A port already at the pForth
  console cannot be asked, so a console read refuses it;
  `read-registers` checks the serial in the unit's EEPROM instead.

The serial is compared exactly, case included, after trimming spaces.
A command that needs the port, such as `probe` or `read-eeprom`, is
told which daemon to stop.  Commands that need no receiver ignore it,
as `flash` does without `--device`.  `flash --write` and
`read-registers --read` require it.  The simulator's serial is
`0000A00000` whatever the model.

### Upgrading

On opening a log written by an earlier version, the daemon upgrades it
to its own schema and stamps it with that schema.  This is
irreversible: a daemon refuses a log stamped with a newer schema than
its own, exiting with status 2, which the unit does not restart.  So
if you may need to go back, copy each log before the new daemon first
opens it:

    sudo systemctl stop smartclockd@ttyUSB0
    sudo -u smartclockd cp /var/lib/smartclockd/<model>-<serial>.sqlite \
        /var/lib/smartclockd/<model>-<serial>.sqlite.bak

Then install the new package.  An upgrade restarts every running
instance, and the web view, sensor service and exporter; an instance
stopped as above stays stopped until you start it.  The reader,
`smartclock-web`, opens a log of any schema since 12, the first with
integer timestamps; an older one it refuses, saying which service to
start once to convert it.  Converting takes a few seconds per log,
during which the receiver is not read, and leaves the file smaller.  The same holds for the sensor log and
`smartclock-sensord`, whose first schema with integer timestamps is 2.

`smartclock-utils` has `Replaces` and `Breaks` on any `smartclockmon`
older than itself, which carried `smartclock-cli` up to 1.6.11.

## What the daemon does to the receiver

It reads and, with one opt-in exception, changes nothing, apart from
the garbled bytes a probe at the wrong line settings sends.  Note
these:

It asks a Z3817A only what the command table lists for it, leaving out
the oven-current and temperature keywords whose 3752 handlers are stubs
answering -113.  Its `:DIAGnostic:ROSCillator:TCOefficient?` answers 0,
since it has no oven-current channel for the constant to scale; it is
read and logged anyway.  It also asks a Z3817A, and no other model,
`:DIAGnostic:REFerence:STATus?` with the condition registers, for the
reference input it has selected and what is arriving there
([`views.md`](views.md), "A Z3817A's reference").  Every other model is
asked everything its command tree has, less that
([`commands.md`](commands.md), "Lists that bind"), and less a query
its firmware provably stubs: a 58503B is not asked
`:DIAGnostic:TEMPerature?`, whose 1.01.04 handler only answers -113
([`commands.md`](commands.md), "Not asked").

It drains the receiver's error queue into the journal.  Reading an
entry removes it, but the queue holds thirty and discards the newest
on overflow, so an unread queue loses errors anyway.

A poll query the receiver refuses outright, rather than declining on
state, leaves its field empty and the rest of the poll read.  The
session reads the refusal's entry to explain it, so the drain never
sees it; instead each code a receiver gives each query is written to
the log's `receiver_error` table once, with the query in its `scpi`
column, and said in the journal.  The browser's journal lists the
row without the query.

When it found the receiver only by probing other line settings, it
first empties the error queue, where the probe's garbled bytes sit as
errors, and logs to the journal how many entries it read.

It copies the receiver's diagnostic log out, entry by entry, and
optionally clears it; see `SMARTCLOCKD_ADOPT_LOG` below.
`:DIAG:LOG:READ:ALL?` is bounded by the manual at 222 entries of up to
255 characters, 56,610 (097-59551-02 5-34).  A full log recorded from a
58503A (3704-C, no later than 2026-09-20) was 12,151 bytes, under
7.2 s of wire time.  Each pass reads up to sixteen entries with
`:DIAG:LOG:READ? <n>`, the lowest not yet held first.  `smartclock-cli probe` skips it for
the same reason: the table marks it `bulk` (docs/commands.md), and
the daemon refuses it from clients.  The receiver's stamps are kept as written but do not order entries: after
a power cycle its clock runs from a stale midnight until first lock.
An entry's `at`, host UTC when it was read, is the best time it has.  Clearing the log restarts its
numbering, so each entry is stored with a `generation`, which counts
clears.  The journal lists entries in the order
they were stored, newest first.  Before each copy the daemon reads
entry 1 and the newest entry it holds for the current generation and
compares them with what it holds: a clear leaves a new first entry, so
any difference, or a count below the highest entry held, is a clear
the daemon did not make -- by hand, or the firmware's own when its
settings fall back to defaults -- and starts a new generation.  Its
"Log cleared" entry is kept.  On a model whose full log wraps
(`:DIAG:LOG:WRAP`), each new entry moves every entry down one, so
without `SMARTCLOCKD_ADOPT_LOG` the daemon does not copy such a log
while it is full and wrapping, keeps what it holds, and says so once
per attachment; copying resumes once the log is cleared or wrapping is
turned off.

It copies the reset-cause log (`:DIAG:SLOG`) the same way, into the
log's `receiver_reset_log` table: why the receiver last restarted warm,
an exception, a crash message or the watchdog's counts, one entry
each.  A cold start, a power cycle, records nothing there.  It holds 32
entries and then records nothing more; the daemon says once per
attachment when it is full and not adopted.  It changes only when the
receiver restarts warm, so the daemon asks its count once a minute, not
every pass, and reads entries only when the count has changed.  Its
stamps are the receiver's clock at boot, kept as written.  The web
view shows it as its own tab, "reset log".

It reads the status screen every `SMARTCLOCKD_SKY` seconds, 300 by
default, for the satellite table only the screen carries.  A read holds
the link about 1.5 s (a 58503A, measured
2026-09-23), leaving a gap in the once-a-second readings; 0
reads it only when a client asks.  `smartclock-cli diagnose` through
a daemon asks for one read, for its satellites line, which says why
when the read fails.

It does not read the event registers, so it leaves the front-panel
Alarm LED and the BITE output alone, and reads one for a client only
when started with `--allow-control` or `--allow-raw`.  Reading an event register clears
it (`097-59551-02` 5-46), and presumably the alarm that summarizes it;
the manual says that only of `*CLS` (5-40 to 5-41).  The daemon
watches the same state through `*STB?`, which changes nothing, so the
alarm stays lit until cleared at the instrument.  The browser's status
strip shows what the daemon recorded, so clearing the lamp loses no
history.

### Time Reset at a GPS week boundary

`*STB?` reads the status byte; 72 is bit 3, questionable summary (8),
plus bit 6, master summary (64) (`097-59551-02` 5-44).  With the
user-reported bit unused, the questionable group's one other bit is
Time Reset: the receiver found its time different from the satellites'
and reset it to GPS (5-40).  It is an event, latched until
`:STATus:QUEStionable:EVENt?` reads it (5-46), `*CLS` (5-40) or
power-up; the daemon sends neither.  `*CLS` releases the Alarm LED and
Alarm BITE output (5-40 to 5-41).  Reading the event register clears
the event; the alarm presumably follows, but the manual does not say
so.  `:SYSTem:STATus?` can look clean meanwhile: in 2015 a 58503A's
Alarm LED stayed lit with a clean status display until `*CLS` then
`:SYSTEM:STATUS?`, and the poster could not say which cleared it
([febo.com](https://www.febo.com/pipermail/time-nuts/2015-April/091388.html)).

The bench 58503A latched it at 00:00:15 UTC on 2026-10-25, just after
GPS week 2441 ended, and ran 1 s slow for about eight minutes, lock,
TI and EFC undisturbed.  This fits a known class of 256-week
leap-parameter bugs in GPS engines, mechanism unknown, and may recur
after week 2697, about 2031-09-21:
[`records/oncore-leap-week.md`](records/oncore-leap-week.md).

## Configuring

The unit derives the device, `/dev/<port>`, and the socket,
`/run/smartclockd/<port>/socket`, from the instance name.  Everything
else has a default.  Each `SMARTCLOCKD_*` variable matches the command
line option of the same name; `smartclockd --help` documents them.

A setting for every instance goes in `/etc/default/smartclockd`, a
conffile the package ships with every line commented out.  A setting
for one instance goes in its drop-in:

    sudo systemctl edit smartclockd@ttyUSB0

    [Service]
    Environment=SMARTCLOCKD_ALLOW_RAW=true

A drop-in's `Environment=` overrides the unit's own, so it can also
replace the device -- `SMARTCLOCKD_DEVICE=tcp://127.0.0.1:5025` for
the simulator -- but not the file: systemd applies `EnvironmentFile=`
over every `Environment=` wherever it is written.  Make each setting
in one place, never both.  Restart after a change; both are read only
at startup.

`smartclockd` has no default device: run by hand, it needs `--device`,
since a wrong default would send SCPI to whatever else is on that
path.  The unit supplies `/dev/<port>` from the instance name.  A
by-id path from `ls -l /dev/serial/by-id/` stays put when another
adapter is plugged in; `/dev/ttyUSB0` does not.  `tcp://host:port`
and `rfc2217://host:port` also work, for a serial server on the
network ("A receiver on the network"), and `tcp://` or `rfc2217://`
for the simulator.

Booleans are enabled with `true`; an empty value is refused, not
read as off.

`SMARTCLOCKD_ADOPT_LOG`, off by default, is the one setting that
changes the receiver rather than the daemon.  It covers both of the
receiver's logs, the diagnostic log and the reset-cause log.  The receiver's
diagnostic log holds 222 entries and then stops recording, so a
long-running unit has usually stopped logging.  With this setting the
daemon clears that log every time it has committed every entry the log
holds, so the log never fills, and the daemon's database becomes the
only copy of it.  The clear is irreversible, and on a unit under
investigation that log is evidence.  Nothing is cleared while an entry
is missing here, nor a log holding only its "Log cleared" entry.  The
command carries the entry count, so the receiver refuses (-222) if an
entry arrived in between; the daemon copies it on the next pass and
clears then.  A full log that `:DIAG:LOG:WRAP?` says overwrites keeps
its count, so the count guards nothing: the daemon re-reads the first
and newest entries and, if both still read as copied, clears without
the count; an entry arriving between that read and the clear is lost.
The "Log cleared" entry each of its own clears leaves is not stored.
Before sending a clear the daemon notes in the database that it is
going out, and syncs that note and every entry before it to disk, so
neither a daemon restart nor a host power loss after that point loses
or duplicates an entry.  `smartclock-cli diagnose` says on its entries line
when the log is full and overwriting.

The reset-cause log is cleared the same way, after every copy that
left more than its "Log cleared" entry, so in practice after each warm
restart.  Its clear takes no count, so the daemon asks the count again
just before clearing and does not clear if it moved; only a warm
restart adds an entry, and one between that question and the clear
drops the link the clear goes out on.

The receiver does not signal a full log.  "Log Almost Full" is bit 6
of the operation group, and the factory default for
`:STATus:OPERation:ENABle` is 36 -- bits 2 and 5, Holdover Summary and
Hardware Summary (`097-59551-02` 5-88) -- so the condition never
reaches the alarm.  The bench 58503A's log filled in March 2025 and
recorded nothing for eighteen months.  `smartclockd` reads the
condition register directly, where the enable mask does not apply, and
reports it.

A configuration mistake fails the unit instead of looping.  systemd
cannot check the file, since `Condition=` and `Assert=` do not see
`EnvironmentFile` variables, so the daemon enforces it by exit code: 2
for anything a retry cannot fix -- an unset device, an impossible
baud, a malformed `ALLOW_` value, a database written by a newer
version -- and `RestartPreventExitStatus=2` stops the restarts.
`systemctl status` then names the fault.

The daemon always allows queries, and `--allow-control` allows the
commands the table marks control: those that change the receiver,
including reading an event register, which clears it, and reading the
error queue, which takes the entry the daemon's journal would have
kept.  Anything else is refused, naming the flag that would send it:
a command the table does not know, and the table's dangerous commands,
which can strand the link or wipe the receiver's configuration
(`:SYSTem:PRESet`, `:SYSTem:PON`, anything setting
`:SYSTem:COMMunicate`, `:DIAGnostic:ERASe`, a `:SYSTem:LANGuage`
setting).  So is a command that chains a second one with `;`, one
whose argument holds anything but letters, digits, spaces and
`, . + - " _`, and one whose argument is outside the table's bounds.
A query the table marks `bulk`, `:DIAG:LOG:READ:ALL?` or the
reset-cause log's `:DIAG:SLOG:READ:ALL?`, is refused under any flags:
its answer outlasts one exchange, and waiting it out would cost the
daemon its port.  The refusal names `:DIAG:LOG:READ? <entry>` or
`:DIAG:SLOG:READ? <entry>`, which reads one entry.  Nothing is sent, so
nothing is logged.  The daemon sends a command in the table's
spelling, whatever form the client used.

`--allow-raw` makes the daemon a passthrough: each command goes to the
receiver as the client wrote it, unchecked, and nothing is refused for
its class, its argument or a chain; only a `bulk` query the table
lists is still refused, alone or as any part of a chain, in the
table's spellings or with a keyword's numeric suffix of 1, which the
receiver ignores.  Other spellings pass at the operator's risk: the
receiver also lets a default keyword be left out, so
`:DIAG:LOG:ALL?` is the full log read, and raw sends it.  The table
only labels the command in the log -- query, control, dangerous, or
unknown for one not in it or a chain -- and decides whether the
snapshots are polled again after it.

Whatever the flags, an empty command, a control character,
non-ASCII and a command longer than 253 characters are refused, since
an embedded newline is a second command the receiver answers into the
next one's reply, and the receiver reads a longer line as more than
one message.  Both flags are off by
default, and the log records every command that is not a scheduled
poll.

`smartclock-cli` talking to the receiver directly has no such flags
and no gate: it sends whatever it is given.  `flash` sends
`:SYSTem:LANGuage "INSTALL"` and `:DIAGnostic:ERASe` to install firmware, after its image and receiver
checks ([the flasher](firmware/restart.md#the-flasher)).
`read-memory`, with `read-flash` and `read-eeprom`, enters the debug console with `:SYSTem:LANGuage "PFORTH"` and returns
with the console's `halt`, or failing that through the installer with
`:SYSTem:LANGuage "PRIMARY"` (`firmware/console.md`, "Reading memory through
it").  `read-registers` enters the same way and returns with `halt`
alone.

## Where things live

| Path                                             | What                       |
| ------------------------------------------------ | -------------------------- |
| `/etc/default/smartclockd`                       | settings for every instance |
| `/etc/systemd/system/smartclockd@<port>.service.d/` | one instance's settings |
| `/var/lib/smartclockd/<model>-<serial>.sqlite`   | one log per receiver       |
| `/run/smartclockd/<port>/socket`                 | where clients connect      |
| `/etc/default/smartclock-sensord`                | the sensors to log          |
| `/var/lib/smartclock-sensord/sensors.sqlite`     | the host's sensor log       |
| `/run/smartclock-sensord/socket`                 | the sensors' latest readings |

A log is named after the receiver that answered on the port and is
opened only once one has: a unit moved to another port or another
host's adapter keeps one continuous history, and a different unit on
the same port gets its own file.  Set `SMARTCLOCKD_DATABASE` to a file
to log every receiver seen on the port into that one file instead.

Every row names its receiver.  A `receiver` table holds one row per
unit that has written to the file, keyed on the serial from `*IDN?` --
the serial alone, since a firmware upgrade is not a different
instrument -- and the snapshots, alarm changes, transition filters,
errors, diagnostic log entries, audit trail, notes and facts all carry
its id, satellites through their snapshot, so a file that has logged
two units keeps their rows apart.

A log grows without bound, a few MB a day.  Nothing rotates it, so
last year's holdover events stay in the record.

## Notes and facts

What the receiver cannot report -- a new amplifier, a moved antenna,
the oscillator's serial -- goes into its log through the daemon:

    smartclock-cli --serial 0000A00000 note added a 20 dB LNA
    smartclock-cli --serial ... note --at 2026-09-25T14:00:00-07:00 ran master_reset
    smartclock-cli --serial ... fact ocxo.model 10811-60159

`smartclock-cli daemons` lists the receivers' serials; `--daemon` names
a daemon outright.

Both are filed under the receiver attached now; nothing is sent to it.
Notes show in the web view's journal, and as dashed lines across its
charts, with the text beside the pointer on a line; clicking a note in the web journal shows an hour
either side of it; current facts head
`diagnose` and sit under the web view's history.
A fact keeps its history, so a replaced part's old value stays, and
each one also leaves a note.  Rows are not edited through the daemon;
fix a mistake with `sqlite3` on the log.  A daemon busy reading the
receiver's log answers "queued": the note is written shortly, so do
not send it again.

## Clearing the error queue

    smartclock-cli --serial 0000A00000 clear-error

reads the receiver's error queue with `:SYSTem:ERRor?` until it
answers `+0,"No error"` (097-59551-02, 5-91 and A-8), and prints each
entry it removed, oldest first, one a line as the receiver gave it,
such as `-113,"Undefined header"`; how many, and whether the queue
ended empty, goes to stderr.  It sends nothing else: no `*CLS`, which
would clear the event registers and the front-panel alarm too.  It
fails when the queue does not end empty: still holding entries after
more reads than it has room for, or once a daemon's pass would have
stopped, or, directly, after an answer that does not parse, which a
daemon instead records as it arrived and reads on.  Its exit status
says what it found: 0 for a queue already empty, 3 when it removed
entries and left the queue empty, so a script can tell from the status
alone that the queue held errors, and 1 for a failure.  A daemon that
answers "queued" has read nothing yet, and exits 0.

Through a daemon, found by `--serial` or named by `--daemon`, the
daemon reads the queue itself, as its journal does on every pass,
and records each entry in the log's `receiver_error` table before it
reads the next, auditing each read.  It is not gated by
`--allow-control`, though `:SYSTem:ERRor?` sent as a `query` is: it
reads and records only what the daemon would have on its next pass.
That daemon empties the queue on its own, within a poll of an error
being raised, so it usually prints nothing: what the receiver raised
is already in the log.  A daemon busy reading the receiver's log
answers "queued" and reads the queue shortly.

With `--device`, stop the port's daemon first.  Nothing records what
is read; what identifying the receiver read off the queue is printed
with the rest.

## Saving and restoring settings

    smartclock-cli --device /dev/ttyUSB0 save-settings --out 3710A01056.toml
    smartclock-cli --device /dev/ttyUSB0 restore-settings --from 3710A01056.toml

A receiver keeps its settings in its EEPROM's NV register, stamped with
the firmware revision that wrote it.  A firmware of another revision
refuses the record at power-up and takes its defaults
([`firmware/structures.md`](firmware/structures.md), "The NV
register"), with nothing in the error queue.  `save-settings` before a
firmware change and `restore-settings` after it carry the settings
across, in either direction.

`save-settings` sends only queries: each setting's query, and
`:GPS:POSition:HOLD:STATe?` before the position.  It writes a new
file, refusing an existing one, and fails, after writing what it
read, if a query failed.

What is restored, in this order:

1. The position held, from `:GPS:POSition:HOLD:LAST?`, saved only
   while the receiver holds one.  Sent first: sending it holds that
   position and ends any survey (097-59551-02 5-9, 5-10), and an
   elevation mask above 15 degrees is not for a survey (5-13).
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

The serial port's baud, parity, pacing and duplex are saved, compared
and printed, never sent: `:SYSTem:COMMunicate` changes the link
itself.  The 58503A 3704 keeps them in its parameter record, which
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
58503B answers the same commands.  The `z3801` tree of the Z3801A and
its kin has set commands in the table only for the position and the
survey at power-up, and the Z3817A, whose lists are audited, neither;
the rest are reported `left`.

Through a daemon, found by `--serial` or named by `--daemon`, both
work by the daemon's `query`, so `restore-settings` needs the daemon's
`--allow-control`; without it each set is reported failed with the
daemon's refusal.  With `--device`, stop the port's daemon first.

## More than one receiver

A second port is a second instance:

    sudo systemctl enable --now smartclockd@ttyUSB1

    smartclock-cli --serial <its serial> diagnose

A Z3801A's port is fixed at seven data bits and odd parity
(`097-z3801-01` 1-8 and 2-10); the daemon opens 8N1 by default.  A
receiver that does not answer at the configured settings is probed for
at 19200 and 9600, 8N1 and 7O1, and the journal says where it was
found, so no drop-in is needed.  Naming the framing in the instance's
drop-in skips the probe, and the errors it leaves in the receiver's
queue, on every start:

    sudo systemctl edit smartclockd@ttyUSB1

    [Service]
    Environment=SMARTCLOCKD_FRAMING=7O1

`smartclock-cli` takes `--framing 7O1` for direct mode and probes the
same way.  `smartclock-cli read-memory` (and `read-flash`,
`read-eeprom`, `read-registers`), whose port may already
be at the debug console, probes by sending an empty line and taking either prompt,
SCPI's or the console's.

Anything that differs between the ports -- the framing, and whether
to adopt that receiver's log -- goes in the drop-ins, not in
`/etc/default/smartclockd`: a setting in the shared file applies to
every instance and a drop-in cannot override it.

With two adapters, `ttyUSB0` and `ttyUSB1` can swap when either is
replugged or the host reboots, and each instance then opens the other
receiver's port at the other's framing.  It finds the receiver by
probing, and since logs are named for the receiver, not the port, no
history goes astray; but it probes on every start until the ports are
put back.  To keep each instance on its own receiver, give each
adapter a stable name (the udev rule or escaped by-id path under
"Installing") and name the instances after those.

The instances share `/var/lib/smartclockd`.  Each writes the file
named for the receiver on its own port, and a receiver is on one port
at a time, so no two write the same file.  The viewers are host-wide
and need no options: `smartclock-web` reads every log in the directory
and every socket under `/run/smartclockd`, offers every receiver it
finds in its selector, and shows the live strip from whichever daemon
is attached to the one selected -- a receiver with history and no
daemon shows the history and says so in the strip.
`smartclock-exporter` scrapes every daemon into one `/metrics`, each
sample labeled `daemon="<instance>"`, `serial` and `model`.  It
routes on the path alone, so a scrape config's `params:`, which adds a
query string, still reaches `/metrics`.

Both can be given the daemons instead, with `--daemon` repeated or
comma-separated, each `[NAME=]ENDPOINT`: a socket's path or
`tcp://HOST:PORT`, so one collector can ask daemons on other hosts.
The name is the exporter's `daemon` label; an unnamed one goes by its
endpoint as written.

## A receiver on the network

A receiver's port can be served on the network by a serial server
such as ser2net, and reached two ways.

`tcp://host:port` carries the bytes and nothing else.  The rate and
framing are the server's, set in its configuration, so `--baud` and
`--framing` do not reach the line and nothing is probed.  A ser2net
raw port:

```yaml
connection: &bench
  accepter: tcp,2000
  connector: serialdev,/dev/ttyUSB0,19200n81,local
```

`rfc2217://host:port` speaks RFC 2217, the Telnet Com Port Control
Option, with which the client sets the far port's rate and framing.
`--baud` and `--framing` then reach the line as on a local port, and
a receiver that does not answer at them is probed for as on one.  A
server that refuses the option, or answers a setting with another
value, is an error, never a fall back to raw bytes.  The matching
ser2net port, whose own settings are only where it starts:

```yaml
connection: &bench
  accepter: telnet(rfc2217),tcp,2001
  connector: serialdev,/dev/ttyUSB0,19200n81,local
```

Either port can be reached through an SSH tunnel, `ssh -L
2000:localhost:2000 host`, as `tcp://127.0.0.1:2000`.

The simulator and the emulator serve RFC 2217 too, for trying a
client without a serial server: `smartclock-sim rfc2217://127.0.0.1:5025`
holds the line at the model's factory settings unless given `--baud`
and `--framing`, and `smartclock-emu --host rfc2217://127.0.0.1:5025`
at those the firmware programmed (docs/emulator.md, "The ports").
Nothing passes either way until the client asks for them.

Under systemd the address goes in a drop-in, since the unit takes
`/dev/<instance>` from its instance name.  The name is then free:

    sudo systemctl edit smartclockd@z3801a

    [Service]
    Environment=SMARTCLOCKD_DEVICE=rfc2217://host:2001

    sudo systemctl enable --now smartclockd@z3801a

The daemon's socket is `/run/smartclockd/z3801a/socket`, and when the
server drops the connection the daemon connects again and sets the
line again.

A daemon on the receiver's host started with `--listen HOST:PORT` is
reached as `--daemon tcp://HOST:PORT` instead, leaving the port to it.

## Unplugging the adapter

The daemon reconnects by itself, so the unit does not bind to a
device unit, which would stop it while an adapter is out.  To bind it
anyway, add a drop-in; do not edit the shipped unit:

    sudo systemctl edit smartclockd@ttyUSB0

    [Unit]
    BindsTo=dev-serial-by\x2did-usb\x2dYOUR_ADAPTER.device
    After=dev-serial-by\x2did-usb\x2dYOUR_ADAPTER.device

`systemd-escape --path --suffix=device /dev/serial/by-id/...` gives the
escaped name.

The daemon notices the cable moved to another receiver, with the
adapter still plugged in, within a minute, when the slow tier asks
`*IDN?` again, and reopens as the new unit.  Readings taken in that
minute are filed under the old one, so stop the daemon before moving
the cable and start it after:

    sudo systemctl stop smartclockd@ttyUSB0
    sudo systemctl start smartclockd@ttyUSB0

## Windows

`make windows` cross-builds everything for `x86_64-pc-windows-gnu`; it
needs that Rust target (`rustup target add x86_64-pc-windows-gnu`) and mingw-w64.
The test suite passes under Wine.  Each release carries a zip of the
Windows programs, unsupported; they have been tried on a receiver,
though not every one of them.  There is no
installer and no service: the programs run from a console.

Windows has no Unix sockets, so the daemon listens on TCP alone,
`127.0.0.1:9978` unless given `--listen`, and refuses `--socket`.  The
exporter and web view ask `tcp://127.0.0.1:9978` unless given
`--daemon`; the exporter and web view refuse `--run-dir`.  A second
receiver needs a daemon on a port of its own, and the collectors told
both:

    smartclockd --device COM3 --listen 127.0.0.1:9976
    smartclock-exporter --daemon bench=tcp://127.0.0.1:9978,lab=tcp://127.0.0.1:9976

The sensor service likewise listens on `127.0.0.1:9977`, where its
clients look by default, and refuses `--socket`.  There are no hwmon or
IIO sensors there, so it offers neither.

Ctrl-C or Ctrl-Break stops the daemon; a second exits at once,
without writing what it holds.  Closing its console, logging off or
shutting down gives it four seconds to write it, Windows ending the
process at five.

Logs default to `C:\ProgramData\smartclockmon\log`.  Anything that
can reach a daemon's port may connect to it.
