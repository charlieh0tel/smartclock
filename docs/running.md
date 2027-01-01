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
until the queue is empty if the first setting did not answer.  Where
no setting answers, it sends `:PTIMe:TCODe:CONTinuous OFF`, which stops
a Z3816A's time code, at each that got no answer or a garbled one, in
turn, and asks again, so a port with nothing answering costs each
setting's `--timeout` twice.  An empty line goes before it, ending the
line the other settings' garbage began, which the receiver refuses.  But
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
  again by the daemon itself for each query, note, fact, `clear-error`
  and `clear-alarm`, so a receiver swapped in between is refused too.
  A daemon too old to do that, or not yet attached to a receiver, is refused.
- directly, by `*IDN?`, sent first.  A port already at the pForth
  console cannot be asked, so a console read refuses it;
  `read-registers` and `passthrough` check the serial in the unit's
  EEPROM instead.

The serial is compared exactly, case included, after trimming spaces.
A command that needs the port, such as `probe` or `read-eeprom`, is
told which daemon to stop.  Commands that need no receiver ignore it,
as `flash` does without `--device`.  `flash --write`,
`read-registers --read` and `passthrough --start` require it.  The
simulator's serial is `0000A00000` whatever the model.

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
turned off.  On a Z3801A 3543, a Z3805A 3543B or the Z3809A prototype
the log cannot wrap: it holds 225 entries and then records nothing
more.  On a 58503A or a Z3816A it cannot wrap either and holds 222,
and so does a log whose wrapping `:DIAG:LOG:WRAP?` says is off.  The
daemon says once per attachment when any of these is full and not
adopted, as for the reset-cause log below.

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
Alarm LED and the BITE output alone, and reads one, or clears the alarm
("Clearing the alarm"), for a client only when started with
`--allow-control` or `--allow-raw`.  Reading an event register clears
it (`097-59551-02` 5-46), and presumably the alarm that summarizes it;
the manual says that only of `*CLS` (5-40 to 5-41).  The daemon
watches the same state through `*STB?`, which changes nothing, so the
alarm stays lit until somebody clears it.  The browser's status
strip shows what the daemon recorded, so clearing the lamp loses no
history.

### Time Reset at a GPS week boundary

`*STB?` reads the status byte; 72 is bit 3, questionable summary (8),
plus bit 6, master summary (64) (`097-59551-02` 5-44).  With the
user-reported bit unused, the questionable group's one other bit is
Time Reset: the receiver found its time different from the satellites'
and reset it to GPS (5-40).  It is an event, latched until
`:STATus:QUEStionable:EVENt?` reads it (5-46), `*CLS` (5-40) or
power-up; the daemon sends neither unasked, and both for `clear-alarm`
("Clearing the alarm").  `*CLS` releases the Alarm LED and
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
when the log is full, and whether it is overwriting or records nothing
more, by the daemon's rule above.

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
checks ([`flasher.md`](flasher.md)).
`read-memory`, with `read-flash` and `read-eeprom`, enters the debug console with `:SYSTem:LANGuage "PFORTH"` and returns
with the console's `halt`, or failing that through the installer with
`:SYSTem:LANGuage "PRIMARY"` (`firmware/console.md`, "Reading memory through
it").  `read-registers` enters the same way and returns with `halt`
alone.  `passthrough` enters the same way and, started, does not
return: the unit relays until it is reset.

### Passthrough to the GPS engine

`smartclock-cli passthrough` makes a unit's host port a byte relay to
its GPS engine's port, so a tool on the host can talk to the engine
through the closed unit.  It defines a small machine-code word,
`relay`, in the pForth console, checks it by reading it back, and
calls it; at the relay's first answer it prints `ready` and exits,
and the port is the engine's.  The call is checked before the
carriage return that runs it: its two arguments on the console's
stack, with `.s`, and the word `relay` by its echo where the console
echoes (the 58503A's, the Z3805A's and the Z3816A's; not the
Z3801A's).  A console prompt after the carriage return means the
console did not run it.  Each of these stops the run with nothing
started, a mistyped word erased first, and leaves the console with
`halt`.  Stop the port's daemon first.  Without
`--start` and `--serial` it is a dry run that prints what it would
send:

    smartclock-cli --device <port> passthrough             # opens nothing
    smartclock-cli --device <port> passthrough --start --serial <serial>

The relay runs at `--relay-baud` and `--relay-framing`, 9600 8N1 by
default, on both ports; `--then-baud` and `--then-framing` name a
second setting, which the host's first break moves both ports to.
`--oncore-emu-bootloader` is 9600 8N1, then 19200 8E1, the settings an
Oncore emulator board's bootloader takes.  Only a reset, a power
cycle, or a break from the host with no setting left ends the relay;
that break resets the unit.  Only the models it is proven on, the
58503A, Z3801A, Z3805A and Z3816A, are started; any other is refused.
It changes the port's rate and framing and may end with a break, so
it needs a port whose line it can change: a local serial port, or one
behind an RFC 2217 server (`rfc2217://host:port`), such as ser2net's
`telnet(rfc2217)` accepter or sredird.  The server must take the
relay's settings, 8E1 among them, and answer each setting, PURGE-DATA
and SET-CONTROL's break on and off, as ser2net and sredird do.  A
`tcp://` device is refused before anything is sent: raw TCP carries
bytes alone, at whatever settings its server was configured with.
RFC 2217 cannot say when what was written has left the server's UART,
so before each change of line `passthrough` waits out the bytes' time
on the line, a round trip to the server and an allowance; a break is
held from the server's answer that it set it.

After `ready` the tool that talks to the engine opens the port itself,
and a serial server does not keep the line from one connection to the
next: ser2net sets its configured settings for each, and sredird, one
process a connection, puts the device back as it found it.  A sredird
started while the last connection's still holds its lock file exits
at once, closing the new connection, so a tool that connects the
moment `passthrough` exits may have to connect again.  So that
tool sets the relay's setting itself, and sends the break that moves
both ports to a second one; an RFC 2217 client does both, pyserial's
`rfc2217://` URLs among them.  A plain TCP connection, or a local
pseudo-terminal bridged to the server by socat, carries neither.

From the call's carriage return on, the relay may be running, so a
failure there, the relay's `!` not coming among them, is handled the
same way whatever it was.  A break goes out for each setting, each
whatever came of the one before; the last stops the relay's service
of the watchdog, which resets the unit 8 s later
([`firmware/restart.md`](firmware/restart.md#the-watchdog)).  The port
then goes back to the console's line and asks `*IDN?` until the unit
answers at SCPI, for up to 120 s, and the error ends by saying what it
found: the unit answering at SCPI again, with its `*IDN?`; on a
Z3816A, whose port carries its time code again after a reset, the
unit echoing but answering nothing until `:PTIMe:TCODe:CONTinuous OFF`;
or no answer, the unit perhaps still relaying, with the firmware's GPS
commands off, to be power cycled.

The relay is a bare byte pump, and some things it does not do.  It
reports no overrun: a byte that arrives while its ring and the UART's
receive buffer are full is lost, silently, so a sender faster than the
line for long enough loses bytes.  It does not look at the parity it receives:
a byte with bad parity is passed on and sent with good parity, so the
far end's parity check cannot catch it.  While the host holds a break
the relay reads neither port, so the engine's bytes in that time are
lost.  And "proven" goes by the EEPROM's model alone: the firmware's
revision is not checked.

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

## Exporting a span of the log

`smartclock-cli export` writes a span of a receiver's log to stdout as
JSON Lines, for a program that replays or analyzes it:

    smartclock-cli export --log /var/lib/smartclockd/<model>-<serial>.sqlite \
        --from 2026-06-01T00:00:00Z --to 2026-06-03T00:00:00Z \
        --sensors /var/lib/smartclock-sensord/sensors.sqlite --sensor room \
        > span.jsonl

It opens the SQLite files read-only and asks no daemon or receiver
anything, so the daemons can go on writing.  The span includes
`--from` and not `--to`, so adjoining spans share no reading.  A log of
several receivers needs `--serial`.  Without `--sensors` no sensor is
written; `--sensor`, which may be repeated, keeps the sensors it names,
every quantity of each, and without it all are written.

Each line is one JSON object with a `type`, and after the first the
lines are in order of `at`, the time of the reading in integer
nanoseconds since the Unix epoch, as the log stores it.

| `type` | What it holds |
| ------ | ------------- |
| `receiver` | the first line, always there: `version`, the format's, 1; the receiver's `serial`, `model`, and `firmware`, as last seen; the span asked for, `from` and `to`, times as `at`; and `units`, the unit of `at` and of every field below, null for a word, a code, or a flag, or where the receiver documents none |
| `fast` | `time_interval_s`, `efc_percent`, `mode`, `ffom`, `tfom` |
| `medium` | `efc_dac`, `temperature_c`, `oven_current`, `holdover_active` (0 or 1) |
| `slow` | `oven_tempco` |
| `sensor` | `name`, `quantity`, `unit`, `value` |

`fast`, `medium`, and `slow` are the daemon's polling tiers, and their
fields the log's `snapshot` columns.  The log restates every tier's
last values in every row; the export writes each reading once, in its
own tier's record, at that tier's `fast_at`, `medium_at`, or `slow_at`.
The medium and slow tiers read in steps with fast readings between
them, and that time is the last step's, so a field of theirs may have
been read up to a few seconds before.

- A value the log does not have, one the receiver refused or has no
  command for, is left out of its record.
- Nothing is averaged or interpolated, and a gap is not marked: it
  shows in `at`.
- A row from before the log recorded the tiers' times is written as
  `fast` if the log calls it live.  When its slower columns were read
  is not known, so they are not written.
- A reader should skip a `type` it does not know; `version` changes
  when what is here does.

## Clearing the error queue

    smartclock-cli --serial 0000A00000 clear-error

reads the receiver's error queue with `:SYSTem:ERRor?` until it
answers `+0,"No error"` (097-59551-02, 5-91 and A-8), and prints each
entry it removed, oldest first, one a line as the receiver gave it,
such as `-113,"Undefined header"`; how many, and whether the queue
ended empty, goes to stderr.  It sends no `*CLS`, which would clear the
event registers and the front-panel alarm too.  The alarm is not the
error queue's: when it is still set afterward, by `*STB?`, or through a
daemon by its latest reading, stderr says so and names `clear-alarm`,
and the exit status is unchanged.  It fails when the queue does not end
empty: still holding entries after more reads than it has room for, or
once a daemon's pass would have stopped, or, directly, after an answer
that does not parse, which a daemon instead records as it arrived and
reads on.  Its exit status says what it found: 0 for a queue already
empty, 3 when it removed entries and left the queue empty, so a script
can tell from the status alone that the queue held errors, and 1 for a
failure.  A daemon that answers "queued" has read nothing yet, and exits
0.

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

## Clearing the alarm

    smartclock-cli --serial 0000A00000 clear-alarm

says what latched the alarm, and clears it.  The Alarm LED and
`*STB?` stay set after their cause has gone (097-59551-02, 5-41), and
`*CLS`, which clears them, discards the cause.  So it reads everything
`*CLS` clears first, in this order:

1. the error queue, until empty, as `clear-error` does;
2. the standard event register, `*ESR?`, before anything the receiver
   might refuse, which would set a bit in it;
3. the hardware, holdover and powerup event registers, then the
   operation register that summarizes them, then the questionable one:
   `:STATus:OPERation:HARDware:EVENt?` and its like (5-46;
   097-z3801-01, 4-10 and 4-11);

then sends `*CLS`, and reads `*STB?` to see that the alarm is gone.
Each entry of the queue is printed as `clear-error` prints it, and then
each event, one a line:

    hardware: EFC at full scale
    operation: hardware summary

Every event latched is printed, whether or not it is one the receiver
is set to alarm on: after a power-up, `standard event: power cycled`
and `operation: locked to GPS` are ordinary.  A register the receiver
refuses with -113 is reported on stderr as not read, and the rest go
on.  When one that should answer does not, or what it held could not be
recorded, or the queue does not end empty, `*CLS` is not sent; what was
read until then is still printed, since reading cleared it.

Its exit status is 0 when the alarm is clear and nothing had latched
or was queued, 3 when it is clear and something had, and 1 for a
failure, which an alarm set again right after `*CLS` is.  An alarm that
stays clear does not say the fault is gone: a condition still set
latches nothing until it clears and sets again (5-41).  `diagnose`
reads the conditions as they are now.

Through a daemon it needs `--allow-control` or `--allow-raw`.  The
daemon does it as one operation, recording each queue entry in
`receiver_error` and each register that had latched anything in
`receiver_event`, under the register's name, before it reads the next,
and every command in `audit`; the web view's journal shows the events
with the alarm changes.  A busy daemon answers "queued", and clears the
alarm shortly; that exits 1, unlike `clear-error`'s, since the alarm is
not clear yet, and what had latched is then in the log alone.  A daemon
too old to know the request is sent nothing, and the command says so.

With `--device`, stop the port's daemon first.  Nothing records what is
read but the output.

## A receiver held for good

When the daemon finds a receiver held in holdover in a way it will not
leave by itself ([`views.md`](views.md#held-for-good)), its journal
(`journalctl`) has a line when the ten minutes are up and one when the
hold is over:

    smartclock: warning held_no_reason: held in holdover, but the receiver gives no reason, since 2026-12-24T10:00:00Z.  Send the last antenna delay again (:GPS:REFerence:ADELay <seconds>), or power-cycle it.  An EFC mode somebody set holds it too, until :DIAGnostic:ROSCillator:EFControl:MODE NORM, or once restarted until a power cycle.
    smartclock: warning held_no_reason over

`diagnose` through the daemon prints the same under its lock lines.
With `--device` it applies the rule to what it reads, at once, and says
that it has seen one moment only: a setting sent a minute ago looks the
same.

The commands are for you to send; nothing here does.  The daemon passes
the antenna delay, the survey and the limit's under `--allow-control`
where its command table has them, and the EFC mode only under
`--allow-raw`.  Ending a hold for a hardware reason can leave the 1 PPS
far from GPS, which is the next warning.  A Z3801A 3543 told to ignore the
limit, 111 ms off, recovered for a minute and fell back in the emulator
until its 1 PPS was stepped meanwhile, as that warning says.

To see one without a receiver, `smartclock-sim --waiting none`, `limit`
or `hardware`.

## Setting the GPS engine's date

`:GPS:INITial:DATE` ([`commands.md`](commands.md)) gives the engine a
starting date, and clamps the year with -222: to 1994 through 2007 on
the Z3801A, the Z3805A 3543B and the Z3816A, 1995 through 2040 on the
Z3815A and the Z3805A 1.01.03, 1995 through 2095 on the others.  The
first three cannot be sent today's date by SCPI.  The debug console
sends the same message with no check on the year: month, day, year.

    :SYSTem:LANGuage "PFORTH"
    decimal 2 11 2027 gps_date
    halt

Stop the port's daemon first; `halt` returns to SCPI.  `gps_date`
sends the date to a running engine.  `gps_change`, with the image's
code for the date, idles an Oncore around it; the codes are in
[`firmware/console.md`](firmware/console.md), "Reading the GPS engine
from the console".  The Z3817A refuses both.

## Saving and restoring settings

`save-settings` and `restore-settings` carry a receiver's settings
across a firmware change: [`flasher.md`](flasher.md), "Saving and
restoring settings".

## More than one receiver

A second port is a second instance:

    sudo systemctl enable --now smartclockd@ttyUSB1

    smartclock-cli --serial <its serial> diagnose

A Z3801A's port is fixed at seven data bits and odd parity
(`097-z3801-01` 1-8 and 2-10); the daemon opens 8N1 by default.  A
receiver that does not answer at the configured settings is probed for
at 19200 and 9600, 8N1 and 7O1, and the journal says where it was
found, so no drop-in is needed.  A Z3816A's port answers nothing while
the time code it starts at each power-up and reset runs
([`firmware/console.md`](firmware/console.md#which-port)); when no
settings answer, `:PTIMe:TCODe:CONTinuous OFF` is sent, after an empty
line that ends the garbage the probe left in the receiver's input
line, at each that got no answer or a garbled one, in turn, and the
journal says so.  A receiver that answers at any
settings is never sent it.  Naming the framing in the instance's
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
holds the line at the model's own settings, 9600 8N1, or the
Z3801A's 19200 7O1 (the Z3817A's are its image's defaults), unless
given `--baud` and `--framing`, which the simulated receiver's
`:SYSTem:COMMunicate:SERial1:BAUD?`, `:PARity?`, `:BITS?` and
`:SBITs?` answer, and
`smartclock-emu --host rfc2217://127.0.0.1:5025` at those the
firmware programmed (docs/emulator.md, "The ports").
Nothing passes either way while a setting the client has asked for
disagrees; one it has not asked for is taken to agree, so a client
that never sets the line is heard.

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
