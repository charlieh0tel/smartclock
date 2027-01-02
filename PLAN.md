# Plan

HP / Symmetricom SmartClock GPS receivers taken apart -- their firmware,
disciplining loop and boards -- and the tools that monitor them: a Rust
library for talking to them over serial, a logging daemon that runs as
a system service, and browser and Prometheus views.  The terminal
monitor is dropped and a GUI is not planned.  This file records the
decisions that are not obvious, each with its reason, and the open
work with no other home.
`README.md` says what the project is, `docs/running.md` how it is
deployed.

## Goals and constraints

- Unattended long-term logging of EFC and holdover state for drift
  analysis, independent of whether anyone is watching.  Read-only
  monitoring first; control commands opt-in.
- The wider SmartClock family, notably the Z3801A; the 58503A is the
  reference.  Other variants' table entries come from their manuals and
  firmware.
- **Single-operator machine**, as a standing assumption.  It justifies
  socket permissions as the whole of authorization, an audit trail with
  no notion of who, and one daemon per device rather than a fleet.
  Revisit these together if it stops being true.
- Review diffs, not only the tree: the worst defects so far each gave a
  wrong value rather than an error while every test passed, because the
  fixtures covered only the cases the code was written from.

## Architecture

The crates are listed in `docs/monitoring.md`.  `smartclock-log`
holds the log's schema and every query that reads it, so the daemon
and web view cannot drift apart.  The library, bottom up:

1. `transport` -- `Transport`: serial, TCP, replay, tee.
2. `session` -- framing: prompts, echo, timeouts, error queue drain;
   the status screen by its `:SYSTem:STATus:LENGth?` line count.
3. `command` -- `Dialect`, `CommandId` and specs from `commands.toml`.
4. `types`, `parse`, `screen` -- newtypes, parsers, the scraper.
5. `device` -- `Device`: typed queries and poll steps; `control`.
6. `task` -- `DeviceTask`: the schedule, requests, snapshots.
7. `protocol`, `wire`, `client` -- the socket and its client.

## Decisions

### The daemon owns the port

`smartclockd` holds the serial port open, so every other component is
its client and multi-day history does not depend on any client being
up.
One `DeviceTask` thread owns the `Session` and issues every command: an
interleaved command's half-read prompt desynchronizes every later read.
`Session` moves into that thread at construction, so a second writer is
a compile error.  A command that errors must not leave its reply in
flight, or the next poll reads it as its own (TFOM recorded as FFOM).
Client requests are served between polls, at most `REQUESTS_PER_POLL`
before the schedule's turn, so neither starves the other.  A second
daemon pointed at a live socket refuses to start.

### No client-side SCPI crate

`scpi`/`scpi-contrib` are server side, `scpify` TCP and HiSLIP only,
`scpi-client` and `instrument-core` immature or VISA-oriented.  All
assume a clean write / read-to-terminator cycle; the receiver echoes,
prompts with `scpi > ` / `E-nnn> `, and its richest response is an
ASCII status screen.  The standard parts are shallow (`097-59551-02`).
The simulator skips `scpi` too: prompt, echo and screen are the parts
worth emulating.

### The protocol stays JSON, and has no separate specification

Newline-delimited JSON over a local socket: gRPC would mean `tonic` and
an async runtime the workspace does without, and protobuf a codegen
step and the loss of watching the socket with `socat`, for a message a
second.  Revisit if a non-Rust client appears.  Every client is built
from this tree and the compiler checks the wire type;
`smartclock::wire::Reading` is not `Snapshot`, so an internal rename is
a compile error, not a protocol change.  `smartclock::protocol`
documents what a type cannot (request ids, `VERSION`).  Protocol and
schema each carry a version, since daemon and clients upgrade
independently.  An optional request field does not bump the protocol
version, which would make every daemon refuse every older client; the
daemon's `info` names what it honors (`checks_receiver_serial`), and a
client relying on a field asks first, since an older daemon ignores it.

### Transports and readers

- Windows named pipes were tried and dropped: they have no read or
  write timeout, and a daemon that accepts and then wedges must not
  hold its client.  Windows uses TCP on `127.0.0.1:9978`.
- A bare `HOST:PORT` given as `--daemon` is refused rather than looked
  for as a file; TCP is `tcp://HOST:PORT`.
- `smartclock-cli daemons` finds daemons by the run directory alone,
  the same scan the exporter and web view make, and asks each the
  existing `info` and `latest`, both answered from the daemon's memory:
  no new request, and nothing reaches a receiver.  A daemon on a socket
  outside the run directory, or on TCP alone, cannot be discovered and
  is not listed.
- `smartclock-cli devices` lists ports against that same scan.  The
  daemon's `info` names the port it was given (`device`), an added
  reply field, so no new request and no version bump; one older than
  that, or not answering, is placed by its unit's instance name
  (`/dev/%I`).  Ports come from sysfs on Linux, not the serialport
  crate's listing there, which opens every 8250 port to test for a UART
  and, as root, sets another program's port raw at 9600; elsewhere
  from the crate (SetupAPI, IOKit), which opens none.  `--probe` is
  the daemon's own attach (`attach_with`), never on a port a daemon
  holds.  A daemon that does not say has only its unit's port skipped,
  and is named on stderr, rather than every probe refused for one
  wedged or older daemon.  UUCP lock files are not checked, as there
  is no portable way.  `daemons` shows the port too.  An instance
  directory with no socket reads "waiting for a receiver" in both:
  systemd removes a stopped unit's directory, and a daemon opens its
  socket only once a receiver answers; a daemon that has stopped
  leaves a socket nobody answers on, which still reads not running.
  macOS's `tty.X` and `cu.X` are one port, each node with its own
  lock.
- `smartclock-cli --serial` picks the receiver, not the port: after a
  USB re-enumeration swapped two daemons' receivers, a command meant
  for one rewrote the other's EEPROM.  Alone it finds the one daemon
  in the run directory attached to that serial, by the same scan;
  with `--daemon` or `--device` it checks there, refusing before
  anything is sent.  Through a daemon the CLI checks `info`, then
  sends the serial with each query, note and fact for the daemon to
  enforce, against the attachment read before its identity, so a
  reattachment between check and send is refused, not obeyed.
  Directly it is `*IDN?`, sent first.  It stays optional: requiring it
  would break every existing command line.
- History is read from the SQLite file, read-only, beside the daemon's
  single writer (WAL).  A read-only reader needs `-shm` and cannot
  create it in `/var/lib/smartclockd`, so the daemon sets persistent
  WAL.  rusqlite has no safe call for it; the workspace denies
  `unsafe_code` rather than forbidding it, and that one call carries the
  `expect`.  A log closed by anything else loses `-shm`; readers then
  open it immutable, safe because no writer holds it.
- `rfc2217://HOST:PORT` reaches a receiver behind an RFC 2217 serial
  server (ser2net, sredird, pyserial's), which takes the rate and
  framing from the client, so the attach probe runs there as on a
  local port.  The protocol is the `rfc2217` crate's sans-IO client
  (MIT or Apache-2.0, no dependencies), driven over a blocking socket
  in `transport::rfc2217`; it does not report BINARY, which the
  transport watches itself.  A refused option or setting is an error,
  never a fall back to raw bytes, which would leave the line at
  settings nobody chose.  Raw `tcp://` stays as it was, bytes only
  with no probe: it is what the simulator and emulator serve by
  default, and a raw serial server's line settings are its configuration's.  A
  device string is parsed once into `transport::Address`, which says
  whether this end's settings reach the line.  The interop tests run
  ser2net, sredird and pyserial against a pseudo-terminal and skip
  when one is missing; CI installs them.
- The simulator and the emulator serve RFC 2217 as well as raw TCP,
  chosen by a scheme on the listen address, `rfc2217://HOST:PORT`, as
  the client's `--device` spells it, with the crate's server
  (`smartclock_sim::net::serve_rfc2217`).  Bytes pass only while the
  client's settings agree with the receiver's (a flag on the
  simulator, the registers the firmware programmed on the emulator);
  otherwise nothing passes either way, rather than modeled garbage.
  A setting the client has not stated is taken to agree, so a client
  that never negotiates, as ser2net's and sredird's need not, keeps
  working.  The emulator judges each byte where its UART takes or
  sends it, not where the server reads it (`serve_rfc2217_port`, a
  `ServedPort`): the client's bytes carry the settings it had stated
  and are judged against the UART's at the moment it takes them, framed
  at those settings, parity included; the UART's carry the settings it
  was at.  Judging at the server lost the first byte a client sent
  before the run had read the settings off the board for it, and
  judged a byte against settings a slice old.  A client's break holds
  the UART's line low as break frames, given a little ahead of each
  feed for as long as it is held, so that `smartclock-cli passthrough`
  can be tested end to end on the images.
- The simulator is not PTY-backed, which would make it Unix-only:
  tests use the in-process `SimTransport`, end-to-end runs the same
  simulator over the `TcpTransport` ser2net needs anyway.

### A receiver's line settings are found, not assumed

Rate and framing belong to the unit, not the port, and ports
re-enumerate.  With no identity, 19200 and 9600 at 8N1 and 7O1 are tried
in turn (`smartclock::attach`).  A probe at the wrong framing queues
errors on the receiver; they are read off at the working settings and
counted, never cleared with `*CLS`, which would also clear the event
registers that drive the front-panel alarm.

### Commands are gated by class, at the daemon

A client sends SCPI text, which the daemon classifies against the
command table: Query (always sent), Control (`--allow-control`:
setters, and reads that clear state -- an event register, `*ESR?`,
`:SYSTem:ERRor?`), Dangerous (refused).  The gate is a daemon flag, set
outside any client, so a daemon started without it cannot be talked
into the command.  A command containing `;`, or an argument character
no value needs, is refused before classification, since a query
chained to a setter would classify as a query.  Argument ranges sit in
the table beside the class, so the table, not the typed `Control` API,
is the safety boundary.

`--allow-raw` is not a permission but a mode, looked at before any
class: the daemon passes each command through as the client wrote it,
unchecked and not respelled, at the owner's word that raw means raw,
except a `bulk` query the table lists, refused as without raw, alone or
as any part of a chain (each part read from the root by SCPI's path
rule) or spelled with a keyword's suffix of 1, which the firmware
ignores: raw is for commands the table lacks, and an outage is an
outage.  The firmware's default keywords (`:DIAG:LOG:ALL?` is the full
log read) would mean copying its keyword resolution into the gate, so
raw passes such spellings at the operator's risk.
The table then only labels the audit row -- its class, or `unknown`
for a command it lacks or a chain, which is not its first header with
the rest as an argument -- and decides the refresh after it: a table
command by its class, an unknown one unless it is a bare `?` query.
A control character and non-ASCII stay refused for everyone: an
embedded newline sends a second command whose reply is left in the
buffer for whatever asks next, which desynchronizes the session rather
than merely doing something unwise.  So does a command past 253
characters, which the receiver reads as more than one message.  A reply
reports what the device said, not that the operation finished (a
survey acks in milliseconds).  Every non-poll command is audited in
the log, so one file answers "what did I do to it, and what did EFC do
afterwards".

There were three tiers, with a Dangerous one between control and raw
under `--allow-dangerous`, and a keyword guess (`raw_class`) that
classed unknown SCPI as dangerous when it resembled a command that can
strand the link; `smartclock-cli` in direct mode refused a list of five
such commands outright.  The owner dropped the tier and both lists: the
guess was incomplete and had drifted from the direct-mode list (it had
no `PON`), a third list in the table made three to keep in step, and
a tier between "the whitelist" and "anything" bought little.  Raw now
means raw, and the owner accepts that it can strand the link or wipe
the receiver's state.  Direct mode is direct: it sends what it is
given.  What keeps an agent from sending those commands is
`AGENTS.md`, not the tools.  The table keeps them in its `dangerous`
class, off the control whitelist, so it still documents them and
`Control::system_preset` still sends one by id; for a while the class
was renamed `raw`, until the owner said raw is not a label.

### The command table is data

`crates/smartclock/commands.toml` generates the `Dialect` and
`CommandId` enums and the specs, so divergence between trees,
per-model availability and citations sit in one table diffable against
the manuals, and a typo in an id is a compile error.  `evidence` is
`manual`, `firmware` or `hardware`, so an unconfirmed command is a
known risk.  An argument kind of `free` must be asked for by name, and a
test pins the entries that ask: as a default it let
`:SYSTem:LANGuage? "INSTALL"` through a daemon started with no flags.
`bulk` marks a query whose answer outlasts one exchange's deadline,
the two full log reads alone (the diagnostic log's and the
reset-cause log's); `probe` skips it rather than time out
mid-answer and fail the drain that follows, and the daemon refuses it
to clients, raw or not, since that failed drain drops its port.  It is
a property of the command, not a model, so it stays apart from the
`models` lists.

Two dialects, not four (`097-59551-02` shows the 58503A tree is
essentially the 58503B's): 58503A/B and 59551A, and Z3801A/Z3816A; the
Z3805A and Z3817A answer the z3801 one.  An operation a dialect lacks
returns `Unsupported` without reaching the device.

An entry's `models` list binds only the models in the table's
`complete` list, whose lists have been audited against a receiver: one
of those is polled only for what names it, and a typed read of
anything else returns `NotListed` unsent.  The Z3817A is the first:
its 3752 tree lists keywords whose handlers are stubs answering -113
(`:DIAGnostic:ROSCillator:CURRent?` among them), so a tree alone does
not say what it answers.  Every other model is asked everything its
tree has, as before the lists bound anyone.  The lists were written as
provenance -- the manual's models, the unit a discovery was swept on
-- and binding them everywhere would have dropped the Z3805A's FFOM,
EFC and registers, which it answers but no list names; a model joins
`complete` once its lists are audited.  An entry naming none but
`complete` models is theirs alone, so a command only they have draws
no -113 from the rest.  An entry's `not_asked`, beside its
`models`, names models never asked it, for a handler their firmware
provably stubs, a path their tree lacks, or one whose answer is not a
reading: the 58503B's 1.01.04 temperature query answers only -113, and
the Z3809A prototype's tree has no
`:DIAGnostic:IDENtification:GPSystem?`.  It is per tree, as the models
are, and leaves `complete` to mean audited: excluding one stub claims
nothing about the rest of a model's lists.  Only the polls, the
`Device` reads and the journal's log copies and GPS engine read are
gated: the journal's other reads, the typed control handle and a
client's own command go by dialect, as the operator's choice.

### Condition registers, never event registers

Reading an event register clears it, and with it the front-panel Alarm
LED and the BITE output, which belong to whoever is at the instrument.
The daemon polls the condition registers and `*STB?`, which reading
"does not change" (`097-59551-02` 5-44), so the logger never clears
them, by `*CLS` or by reading, except when a client asks.
`smartclock-cli clear-alarm` (`Op::ClearAlarm`) is that request, gated
as a control command is: it reads the error queue and every event
register, records what they held, and only then sends `*CLS`, since
`*CLS` alone discards the cause.  The order and the reasons for it are
`smartclock::alarm`'s, which the direct mode shares.  It is one request
to the daemon rather than several, so that the thread that owns the log
records each register before the next is read.  A daemon's `info` says
whether it knows the request (`clears_alarm`), so an older one is
refused by name instead of answering a parse error; the protocol
version stays.  The transition filters are recorded once
per attachment and never written: they are non-volatile and only
`:SYSTem:PRESet` resets them.  Time Reset is event-only (5-40), so it is
not seen.

A set condition bit is always believed; a clear Position Hold or
power-up flag is unknown when the newest restart in the receiver's
diagnostic log is a `Re-boot`, since a warm start leaves those bits
clear until a cold start (`docs/firmware/restart.md`, "The status
registers after a warm start").  The daemon takes the newest restart
from its copy of the log after each journal pass, so no query is added
to the poll; `diagnose` in direct mode reads the log back to its last
restart, and only when one of those bits is clear.  Unknown is a null
on the wire, an absent sample in the exporter, and named as unknown by
`diagnose`.  Known gaps: a full log that records nothing more logs no
`Re-boot`, so a warm start then reads as before; `*TST?` raises the
bits again but logs nothing, so clear bits after it stay unknown until
the next cold start; and between a restart and the journal's copy of
its entry, clear bits read as clear.  A Z3817A's clear Position Hold is
always unknown: it holds from power-on and may never raise the bit
(`docs/firmware/z3817a-3752.md`, "Position hold").

### The receiver's own records

The error queue (`:SYSTem:ERRor?` removes what it returns; a full queue
discards the newest, 5-31) and the diagnostic log (222 entries, then it
stops recording) are lost unread, so the daemon journals both, under
the receiver that wrote them.  A poll's refusal never reaches the
queue's drain, since the session reads its entry to explain it, so the
log thread writes each code a receiver gives each query to
`receiver_error` once, with the query: once, because a stub refused
every pass would otherwise bury the queue's own entries, and a
restart does not repeat it.  The journal runs on the thread that owns
the database, since a channel between reading an entry and writing it
is a gap a shutdown can lose it in, and starts afresh on each
attachment.  `smartclock-cli clear-error` asks the daemon to read the
queue now (`Op::ClearErrors`), through the same reading and recording
on the same thread, so nothing is read or recorded twice; it is open
without `--allow-control`, since it takes only what the next pass
would, and its reads are audited, being nobody's schedule.

The diagnostic log is copied from entry 1 up.  Before each copy the
daemon compares the receiver's entry 1 and the newest entry it holds
for the current generation with the receiver's: a clear leaves a new
entry 1, so a difference, or a count below the highest entry held,
starts a new generation.  Two points, not one, because stamps have a
one-second resolution and a clock not yet set counts from a stale
date, so two clears can leave identical markers.  This replaced
re-reading three held entries once per attachment and copying newest
first, then backwards: two queries a pass catch a clear while attached
too, and copying upward holds entry 1 from the first pass.  The
journal lists entries in the order they were stored, since entry
numbers restart at every clear.

`--adopt-log` clears the log after every committed copy, not only once
it was nearly full, so it never fills and needs no dedupe (owner,
2026-12-10: "clear the log if we adopt it so we can drop the dedupe").
It is opt-in because irreversible, and clears only when every entry is
held, the log holds more than a "Log cleared" entry (clearing that
would write another, every pass) and `*IDN?` confirms the unit.  The
entry count goes with the command so the receiver refuses (-222) if an
entry arrived in between.  A full log that `:DIAG:LOG:WRAP?` says
overwrites keeps its count, so there the owner's ruling is "Read the
wrap setting; copy all, then clear unguarded": the daemon clears
without the count once entry 1 and the newest entry read again as
copied.  An entry arriving between that read and the clear is lost.
Without `--adopt-log` such a log is not copied at all, since its entry
numbers move with every entry; the daemon says so once per attachment.
The 3543's generation (the Z3801A 3543, Z3805A 3543B and Z3809A
prototype) holds 225 entries and cannot wrap; the 58503A and Z3816A
hold 222 and cannot wrap; a log whose wrap setting reads 0 stops at
222 too.  Full and not adopted, the daemon says once per attachment
that the log records nothing more, as it does for a full reset-cause
log.  It knows the 58503A and Z3816A by model, since neither has the
setting to ask, and asks the setting only where it already did, at
222.
The marker the daemon's own clear leaves is not stored, since it
records the daemon's act; one it did not cause is, as an event.  It is
kept in `meta` instead, as that generation's entry 1, with a note
written before each clear goes out, so a restart between the clear and
seeing its marker still recognizes the marker as its own.  That note
is the one write made with `synchronous = FULL`, which syncs the
entries committed before it, so the copy also survives a host power
loss.  No schema change: `meta` already holds key-value state.

The reset-cause log (`:DIAG:SLOG`) is a second `LogSource` on the same
copy, cleared only under `--adopt-log` (owner, 2026-12-10: "clearing
stays behind adopt flag").  It says why the receiver last restarted warm:
an exception, a crash message or the watchdog's task counts, one reset
able to leave two entries with one stamp.  It cannot say anything about
a cold start or a power cycle, which write nothing there; nor when a
reset happened, beyond the receiver's clock at boot, which may be the
stale clock of a unit not yet locked.  It holds 32 entries, entry 1
the oldest, and then records nothing until cleared; it never wraps, and
its count moves only at a boot or a clear
(`third_party/firmware/rewritten/58503a-3704/log.c` 348-470).  Hence
the differences from the event log:

- Its own table, `receiver_reset_log`, the shape of `receiver_log`
  (schema 14, created by `TABLES` on open), not a column on
  `receiver_log`: telling the logs apart there needs the `UNIQUE` key
  changed, a rebuild of the copied history, and a filter in every
  query, where the copy's bookkeeping is already keyed by table.
- Looked at once a minute, not every pass, since nothing is lost by
  waiting; its count only, and entry 1 and the newest held compared
  only when the count differs from the last look's or on a new
  attachment.  A clear and as many warm restarts as it held entries
  between two looks would go unseen; nothing else can.
- Its clear takes no count (an argument is -108), so the count is
  asked again just before it.  Only a warm restart adds an entry, and
  one in between drops the link the clear goes out on.
- Full and not adopted, the daemon copies it and says once per
  attachment that it records nothing more.

Adversarial review, 2026-12-11.  The two clears under one flag are
independent: each is guarded, noted and settled by its own table's
keys, and a failed one leaves the other alone.  A unit found with a
full log of old records is copied in two looks of sixteen and, adopted,
then cleared; not adopted, it is reported full.  EEPROM wear: a clear
zeroes the checksum of each valid record and writes the marker, so an
adopted log costs one clear per warm restart, against the record the
restart itself writes; warm restarts are faults, so this is rare.  Link
cost: one count a minute, and two reads more when it changed; a first
copy of 32 entries is 32 single-entry reads spread over two looks.

### A held receiver is warned of by its own contradiction

A restart at a bad moment can leave the loop held for good
(`docs/firmware/58503a-3704-defects.md`).  `smartclock::warning` tells
it by answers of the fast tier: the mode `WAIT` with a wait reason that
contradicts it, `NONE`, or `HARD` with the hardware register 0; or
`LIM`, which nothing corrects for hours.  No query is added and the rule
consults no table of firmware, so a misreading of the firmware can spoil
only the advice.  Ten minutes, unchanged, by the host's monotonic clock, in the task that polls: the
receiver's own holdover time starts again at a restart, and a setting's
normal hold ends within two minutes.  A poll that fails changes nothing;
a new attachment starts afresh, since what the unit did meanwhile is not
known.  It is red, by the owner's choice, and names the commands that
end the hold but never sends one: a power cycle costs the aging history,
and which setting was cut short only the operator knows.  The commands
come from the command table, whose trees a test holds each against.

The reading carries `warnings`, a list of kind, words, advice and since
when, absent when empty, the kind text rather than an enum so that an
older client reads a newer daemon's.  The views show it and reason about
nothing.  There is no schema change: the snapshot rows hold the
evidence.  All of it rests on emulator runs
(`crates/smartclock-emu/tests/held_for_good.rs`) until a real unit is
seen so; the owner's logs of six receivers hold no such hold.
`docs/views.md`, "Held for good".

### Disconnection is a first-class state

The daemon reconnects rather than exiting, and an outage is a gap, not
a flat line.  Freshness is per tier: a medium or slow value counts while
its tier's timestamp is within three of its intervals
(`Cadence::current_window`) and is null past that, so a failing tier's
line breaks.  Each opening of the receiver is an attachment
(`AttachmentId`); a command that reaches a later attachment than it was
sent under is answered `Reattached` and not sent, since it was meant and
audited for the earlier unit.  The daemon has no default device, since
a wrong one sends SCPI at whatever is there.

### Rows belong to a receiver, not to a file

Two oscillators' history in one file reads as one oscillator with a
step.  A `receiver` table keys every per-unit row, on the serial alone:
keying on all of `*IDN?` would make a firmware upgrade a new receiver.
A snapshot is filed under the receiver it was read from, not the one
attached when written, since the old unit's snapshots are still queued
at a swap.  Old rows keep a NULL id; backfilling would put one unit's
history under another's name.

The slow tier asks `*IDN?` first, and a different model or serial stops
the task.  Readings between a swap and that check, at most one slow
interval (a minute by default), are filed under the old unit, so stop
the daemon before moving a cable; asking more often would cost a query
on a faster tier.  The journal asks `*IDN?` at every pass and before
erasing, so it never files or erases across a swap.

### One daemon per port, one log per receiver

`smartclockd@<port>`, so nothing in a daemon becomes concurrent.  The
receiver, not the port, chooses the log: after `*IDN?` the daemon opens
`<model>-<serial>.sqlite`, and nothing before, so a swap switches files,
a unit moved to another port keeps one history, and two instances cannot
collide.  A receiver whose identity does not parse gets a file named
after the device, not a shared "unknown" file.  The daemon has no
socket default, which would guess an instance name.

### Storage: SQLite, integer nanoseconds, no rollups

SQLite over JSONL because trending means range queries; JSONL stays for
raw wire transcripts, which double as parser fixtures.  Retention is
unbounded; an index on `(receiver_id, at)` serves the per-receiver range
and extent every chart reads (without it the extent alone took 4 s on an
AMD GX-412TC).  Tables are STRICT.

Every timestamp we record is a 64-bit integer of nanoseconds since the
Unix epoch, UTC: it reads back exactly, compares exactly -- readers tell
a measured row from a repeated one by `fast_at = at` -- and orders as
time does.  Was RFC 3339 text until schema 12, which sorted only at a
fixed width, cost about 30 bytes and wanted a date function in every
comparison; not a double, which resolves about 240 ns today and makes
equality fragile.  The browser is never sent the integer, which
JavaScript cannot hold exactly.  The receiver's own times stay text, as
it said them.  `smartclock_log::timestamp` is the only place that knows
the encoding.

No rollups while a week loads in seconds.  A per-minute table was
reviewed and found workable but not small: NULL-safe aggregates with
per-column counts, a key for unknown receiver or mode, a timestamp sum
for each point's mean time, a minute-aligned grid or raw reads at the
ends, a fingerprint of the rules and cadence, a schema bump and a
non-blocking backfill.  ADEV and correlation would read raw rows
regardless.

`smartclock-cli export` writes a span of the log as JSON Lines
(`docs/running.md`, "Exporting a span of the log"), for programs that
should not know the schema.  Not TSV: the tiers and the sensors are
read at different rates, so one table would restate or blank most
cells, and a restated cell reads as a measurement; a record a reading
carries each at its own time, in one file that streams.  Not a cut-down
SQLite copy: its reader would have to tell measurements from repeats
itself, by rules that live in `smartclock-log`.  It reads in pages, so a
slow consumer does not hold an open read, which would keep the daemon's
WAL from being checkpointed.

Every schema change is migrated by the daemon on open (`migrate()`) and
tested: released logs live on hosts other than the bench.

### Poll scheduling is a link budget

The status screen is about 1.6 KB: 0.94 s of wire at 19200 8N1 plus
0.5 s of composing, so it is on no tier.  Everything on it but
per-satellite elevation, azimuth and C/N has its own query; it is read
on request and every `--sky` seconds (300 by default), and never stored
as the latest snapshot.  19200 is the ceiling: the 58503A answers
`:SYSTem:COMMunicate:SERial1:BAUD 38400` with `+0,"No error"` and keeps
19200; `BaudRate` still knows faster rates so a receiver moved there
can be moved back.

The fast tier is one step, because its fields are compared against each
other, and a time interval from one second beside an EFC from the next
is a correlation nobody measured.  The receiver's UTC is on the fast
tier: a clock read once a minute is wrong for the other fifty-nine
seconds.  A part-done tier yields to any tier come due, and a refresh
moves deadlines, not step cursors, so no tier starves.

### One refused query costs one field

A step reads each field on its own.  What the tree lacks (`Unsupported`)
and what the receiver declines on state (-221, -230) are absent.  Any
other refusal, -113 for a keyword whose handler is a stub or one whose
code a full queue lost, is absent too, and the query is named in the
tier's `failed` list, which `last_error` falls back to; the step goes
on.  A refusal used to fail the step: a Z3805A's missing TFOM froze
the fast tier, and a Z3817A's stubbed oven current kept the medium tier
from ever completing.  A refused field does not make the snapshot
stale, since nothing in it is old.  An unreadable reply, a link failure
or a swap still fails the step, which publishes nothing it read: the
first is a defect to see, the others make what follows untrustworthy.

### The status screen scraper is mandatory

`:GPS:SATellite:TRACking?` returns PRNs only; per-satellite elevation,
azimuth and C/N exist only in `:SYSTem:STATus?`.  The scraper reads by
label, not column: an asterisk ends the preceding cell, and groups
carry their heading column so a blank cell differs from a missing one.
The table is checked against the screen's tracked and untracked counts,
and a disagreeing table is still shown, flagged, which makes
misreadings visible without predicting their shape.  Goldens come from
`097-59551-02` chapter 3, `097-58503-13`, a 58503A 3704-C capture and
a Z3815A U-4010.0-A screen.

### Allan deviation is computed over segments, not over a series

`:SYNChronization:TINTerval?` is already a mean of ten one-second
readings, so the overlapping estimators run over segments cut at every
discontinuity, holes left as holes but for one reading in ten of a
window of MDEV or MTIE.  Because of that averaging MDEV and TDEV are the
primary curves; ADEV is kept, labeled, because data sheets quote it.  The first 3 h after each start of locked operation is left
out: the loop runs wider then, and no query reports its stage, so the
span is the firmware's timing.  Method and checks: `docs/stability.md`.

### Notes, facts and sensors

- Notes (timestamped text) and facts (`key=value` about a unit, with
  when it became true) live in the receiver's log, so bench events line
  up against the data.  Written through the daemon, never sent to the
  receiver; a note is filed under the receiver attached when written.
- Sensors are the host's: `smartclock-sensord` has its own log and
  socket.  In a receiver's log a room temperature would go dark with
  every outage and swap and be logged twice by two daemons, and sysfs
  reads, which can block for seconds, would sit in the serial link's
  path.  `docs/sensors.md`.

### The web views

- Correlation is computed in the browser: nothing else needs r, the fit
  or the lag curve, so they get no endpoint.  The one server change is
  `locked=1`, because the mode is text and cannot be averaged into a
  bucket after the fact.
- The tempco page, which estimated c from a log, was removed: the
  logged EFC already contains c times the current, so over intervals of
  minutes a regression of the EFC on the current reads back the stored c
  rather than measuring what the oscillator needs (`docs/records/efc-regression.md`,
  "The regression").
- The live page's TI band (the range's locked mean, shaded a standard
  deviation either side, behind the trace) is pooled from each
  bucket's count and standard deviation, which `/api/history` gives
  beside its mean: a standard deviation of the plotted means would
  shrink as the range widens and each point averages more readings.
  It is one band for the range, not one per bucket: at short and
  medium ranges a bucket holds about one reading, so each bucket's
  standard deviation is zero and a per-bucket cloud did not show.
  It is always on, with no switch, on the kiosk too, and drawn only
  over the buckets with locked readings, so a stretch not locked is
  not shaded as though it were.  It is amber, the not-tracked line's
  color, which no banded chart draws, so it is not read as the trace.
  `docs/views.md`.
- The range control copies Grafana's, because people who read time
  series know it, and departs twice: a range moved to end near now
  becomes the moving one, and a fixed range is not read again once a
  read has started after its end.  `docs/views.md`.
- A page's own settings (the live page's columns and journal tab, the
  stability page's curves, the compare page's receivers, the correlation page's
  measures) survive a trip to another page by three rules.  A page
  shows exactly what its address says, and nothing is restored into
  it or written into its address because it was arrived at: an
  earlier design restored the tab's last settings into a bare
  address, which made a bare address mean different things in
  different tabs and made Back to a page show settings its address
  never named.  The tab remembers, per page, the settings its address
  last named, a plain mirror in sessionStorage (not localStorage:
  settings are per tab, not across sessions) updated on load, on a
  return from the page cache and on every change the page makes to
  its address.  Every link between pages carries the shared settings
  (receiver, range, refresh) and the remembered settings of the page
  it leads to, and is rebuilt on each of those.  So an address wins by
  construction, with no merging; a link opened in a new tab shows what
  it names; and without storage the pages work as before, links
  carrying only the shared settings.  The refresh rides as asked, and
  each page applies its own floor without writing it back, so a page
  with a longer floor does not slow the others.  The one exception to
  never writing into an address: every page but the kiosk takes out a
  refresh the picker does not know at all (a typo or an old link), so
  it is not carried on; one merely faster
  than the page's floor stays.  Settings stay plain
  named parameters in one registry in `common.js`, which a test holds
  to no name meaning two things.  Under the same rule the compare
  page no longer writes its automatic choice into the address: with
  no `receivers=` it ticks every receiver with readings, read again
  each time, so one that appears later is taken in; `receivers=` still
  means exactly those, as old links expect; and ticks matching the
  automatic set drop the list, so there is one default state and it
  is reachable from the controls.  It reads every receiver's history,
  ticked or not, to know that set.  Likewise a journal tab clicked is
  written and stays chosen even with nothing in it, rather than being
  moved off, so the address and the screen never disagree.
  `docs/views.md`.
- `/kiosk` is a page of its own over the shared drawing code, not a flag
  on the live page.  It never reads `/api/status`, because a display
  left on for days must not cost the receiver a status screen every few
  seconds (hence no sky plot; a test holds it).  Its clock counts on
  between polls by the display's monotonic clock, since a clock that
  stalls and jumps looks broken across a room.  It never writes its
  address, which a signage player may take as a cue to reload, and
  inlines its CSS and scripts and keeps its last data in localStorage,
  to paint at once on a reload.  Its mode word is a fixed 70 kiosk
  pixels, small enough for "RECOVERING" on one line in a wide default
  font, rather than fitted to each display's font.
- The strip and the kiosk's mode panel are edged in the color of the
  worst problem shown, by one function over the
  tones the pages gave (the kiosk's mode word and tiles, the link and
  alarm pills) and the operation and power-up flags a cold start leaves
  clear until they are met.  Those count only while the last start on
  record is cold, since after a warm one a clear flag would edge a
  healthy unit for good; the words are always beside the color.
  `docs/views.md`.
- Every page refreshes in place and never blanks a panel: on a
  low-power signage player every replaced element or rebuilt chart is a
  visible repaint.  A chart is rebuilt only when its lines or the kind
  of its y axis change.
- Exporter metrics are not renamed and their labels not changed.

### HTTP is served with tiny_http

The exporter, the web view and the emulator's panel page serve HTTP
with tiny_http, through `smartclock::http` (behind the library's `http`
feature, so its other users do not build it), which holds the receive
loop, a thread per request, the answer with `Cache-Control: no-store`,
and query decoding with `form_urlencoded`.  It replaced an in-house
server crate because a request needs parsing properly: that server
read the request line, answered and closed, so a client whose headers
arrived in a later write than its line was reset.

The in-house server's limits went with it: a cap of 32 requests in
flight (503 past it), a ten-second deadline for the request and a
thirty-second write timeout, and an 8 KiB cap on the request line.
tiny_http has no option for any of them (0.12.2: its pool starts a
thread a connection, it sets no socket timeouts, it reads a header
line of any length, and it keeps HTTP/1.1 connections alive), and they
were not rebuilt around it.  Under this project's threat model, a
careless operator rather than an attacker (Known defects), a flood or
a slow client on the local network is accepted.

tiny_http stops accepting at its listener's first error, out of file
descriptors among them, and says so once; `smartclock::http` then
starts a server again on the same listener 100 ms later
(`ACCEPT_RETRY`) rather than leave the page dark until a restart.  A
body past 64 KiB is refused 413.

### No terminal monitor

The ratatui terminal monitor, `smartclockmon`, is dropped (owner,
2026-11-18).  The daemon, the browser views, the exporter, the CLI and
the library stay.  What went with it, which nothing else does:

- A live view with no daemon.  `smartclockmon --device` polled the
  receiver in its own process and recorded nothing; now a receiver
  without a daemon is reached only by one-shot `smartclock-cli`
  commands, and the browser views need a daemon or its logs.
- A view of a Z3817A's reference status.  The daemon still asks
  `:DIAGnostic:REFerence:STATus?` and logs it; no view shows it ("A
  Z3817A's reference in a view", under Next).
- The status screen read into the live view: the hold threshold, the
  time and its scale, the 1 PPS status, the survey, the health report
  cut to what is wrong, each with its age, and the mode's detail and
  reference ("stabilizing frequency", "Locked to Ext").  The browser's
  `/status` shows the screen as sent but takes none of these into its
  strip.  The scraper's fields stay in the library and on the socket.
- A client needing only a terminal.  The browser's charts load their
  library from a CDN, so a host with no internet has no charts.

Its command line was one SCPI command at a time through the daemon,
which `smartclock-cli --daemon ... query` does.  The Debian package
that carried it keeps its name, `smartclockmon`, with the daemon, web
view, exporter and sensor service in it; dropping a program from a
package needs no `Breaks` or `Replaces`, and an upgrade removes
`/usr/bin/smartclockmon`.

### systemd and packaging

- `Type=exec`: the daemon retries with no receiver attached, so no
  moment honestly counts as ready for `Type=notify`.
- No `BindsTo=` the adapter's `.device`: the daemon reconnects itself,
  binding would stop it while an adapter is unplugged, and naming a
  device would mean editing the unit.  No `PrivateDevices`: it hides the
  serial port.  `RestrictAddressFamilies=` admits IP for `tcp://`
  devices.
- systemd is the only Linux-specific piece; porting means a launchd
  plist or a Windows service wrapper, not touching the protocol.
- Versions, snapshot and release, and how a release is cut:
  `RELEASING.md`.
- Two packages: `smartclock-utils` (CLI, simulator, GPS feed) and `smartclockmon`
  (daemon, web view, exporter, sensor service), because the CLI is
  wanted on machines that will never log a receiver.  They depend on
  each other's exact version, not `>=`: they share the socket protocol
  and the command table, and nothing tests one version against another.
  Breaks/Replaces track the package's own version, since a fixed
  `<< 1.7.0-1` would also break the snapshots that sort below it
  (keeping them in step: `RELEASING.md`, "Versions").  Cost:
  `apt-get upgrade` holds `smartclockmon` back at the first upgrade
  needing the new package, and relative links between the two
  packages' documents break in `/usr/share/doc`.
- CI calls the fleet's shared `rust-ci.yml`, since one repository doing
  it differently costs more than one definition; `make ci` is stricter
  and is what you run.  The shared workflow does not build the API
  documentation, so `ci.yml` runs `make doc` as a job beside it, with a
  rustdoc warning an error; `make ci` runs it too.  The browser and
  firmware checks need Node, Chromium, an m68k gcc and uv, so they are
  jobs of their own.
- The firmware job runs on pull requests and pushes to `main`, not on
  a branch's own pushes, which ran it a second time, at once, beside
  the pull request's; a branch without a pull request runs it by hand
  (`workflow_dispatch`).  On a pull request its longest step,
  `report-decompiled`, runs only where anything it reads changed
  against the base (`tools/ci/report-decompiled-needed`, the one list
  of its inputs).  A push to `main` and a run by hand always run it:
  `main` stays checked in full as the backstop, so a skip never trusts
  a commit whose own run may have failed, and a change outside the
  list that the step does read, or drift outside the repository (the
  runner image, the toolchain, the Python dependencies), is caught at
  the next merge.  Guarding `main` too, against the commit before the
  push, was weighed and declined.  The required check, `checks`, still
  runs and passes, so it is never left pending.  Cost: `main`'s run mostly
  re-proves what the rebase-merged pull request tested; the checkout
  fetches the whole history; and a branch is not checked until it has
  a pull request or is run by hand.  The eight
  images' function checks run a job each, and the rest three jobs
  beside them (`check-image-diff` alone, `check-common` with
  `check-gps-fields`, everything else), so that the run takes about as
  long as its longest check, `check-image-diff`, not the sum the one
  job of the rest once took.  Each of the three repeats the setup, the
  cost of the split; splitting further would not shorten the run.
  `checks` needs them all and fails on any failed or cancelled, never
  reading a skip as a pass but the guard's.
- The documents' citations are checked, `make check-citations`
  (`tools/citation_check.py`, a `ci.yml` job): every document named
  resolves, every quoted section is a heading or a lead-in of it, every
  link's file and anchor exists.  Lead-ins count because most of the
  sections the documents cite are bold or italic paragraph openings,
  not headings; a cited title may be a heading's start, as "Failing the
  unit" for "Failing the unit: `0x4d4b0`".  A path resolves relative to
  the citing document, then from the root, then as the one document
  whose path ends with it, the bare names docs/emulator.md and the C
  give docs/firmware/'s documents.  Built so that the documents'
  reorganization cannot break a citation silently.  The records of
  docs/records/ are frozen: their citations are not read, as their
  figures are not checked, but a citation of a record must resolve.
  It reads the code's comments too, the C's, the Rust's, the board
  files' and the tools', which cite the documents the same way, but
  only their citations with a section: a bare path in code is as often
  a file it writes.
- The browser job, `pages` in `web.yml`, is a required check on
  `main`, so its workflow runs on every pull request: one filtered out
  by `paths` never reports, and a required check that never reports
  blocks the merge.  A first job, `changed`, compares the pull
  request's merge commit with `main` and `pages` is skipped, which
  passes, where nothing it tests changed.  A push to `main` is still
  narrowed by `paths`, which judges a push of several commits whole;
  the list is in both places, kept alike by hand.
- HTML pages are published on GitHub Pages by
  `.github/workflows/pages.yml`, which `make pages` builds.  Generated
  ones (the `Makefile`'s `PAGES` but `HAND_PAGES`)
  are built from their sources and not committed; hand-written ones (`HAND_PAGES`)
  are copied from their sources in `docs/pages/`.  A
  generated page's committed copy needed a drift check and a
  regeneration commit for every change to its data, and could be viewed only through htmlpreview.github.io;
  a Pages URL is the repository's own and permanent.  The build runs
  on pull requests too, so a source that breaks a page fails before it
  lands.  Each page that was once committed leaves a forwarding page
  at its old path.  The hand-written ones moved too, so that every
  page has one kind of URL and none needs htmlpreview's workarounds.
  A page that leaves the site leaves a forwarding page at its URL
  (`FORWARDING_PAGES`): the VP Oncore test points went, with the
  engine's board document, to the `oncore-vp` repository.
  Generated Markdown stays committed: GitHub renders it in place.
- `loop.html` and `docs/firmware/loop.md` are split by job: the page
  explains the loop (the law, the symbols, its poles and damping, the
  aging feed-forward, start-up as a story), `loop.md` holds the
  reference (the addresses in every image, how the images differ, the
  soft-float constants, how it is checked) and points to the page's
  sections rather than restating them.  The loop's constants by model
  are one file, `docs/firmware/loop-constants.json`, from which
  `tools/firmware/loop_constants.py` writes a table into each,
  between markers, the rest of both written by hand.  The page's
  table is committed with a drift check, unlike a generated page,
  because the page is hand-written around it and `loop.md`'s copy
  must be committed anyway; one source and one check cover both.
  Where each image's G comes from, and what the EEPROMs held make it,
  is the same again: `docs/firmware/loop-gain.json` and the EEPROMs,
  through `tools/firmware/loop_gain.py`, a second pair of tables.
- The loop's update law is code once, `smartclock::discipline`, in
  the library beside `adev`: the tests that hold `loop.md` to the
  firmware's traces replay it in single precision and build the
  page's poles from it, and `smartclock-cli simulate-loop` closes it
  around a model oscillator.  The simulator is a CLI subcommand, not a
  `tools/` script, because the law it must share is Rust; it takes τ
  and G from `loop-constants.json`, compiled in, so no table of
  constants is copied.  Its replay of a logged run simulates the
  difference from the log, not a recovered oscillator from scratch:
  the logged time interval plus −S·(u − u_log) summed, which needs no
  phase within a block and leaves the counter's noise where the
  receiver saw it; a reproduction of the log then cannot test S.
  The receiver's aging slope it can estimate from the log by running
  the update backward, rather than needing the fit's values from the
  console; the estimate is a mean over the fit's own 2700 s window,
  not each update's, because one update's differences a rounded EFC
  at 270 counts a window a count, and because each update's alone
  would take up every residual and reproduce the log by construction.
  The aging fit it can run is the 58503A 3704's, transcribed from that
  image's hand-written C into `smartclock::aging` in single precision,
  not from `loop.md`'s summary, which leaves the three-term search's
  steps out; another image's fit is refused rather than approximated.
- The site's landing page, `index.html`, is generated by
  `tools/pages_index.py` from the pages' own head tags (title,
  description, `smartclock-group`) and the `Makefile`'s `PAGES` order
  and its `NEW_PAGE` and `FEATURED_PAGE`, each in a box of its own, so a page joins it, or is set
  apart as new or featured, without the
  landing page being edited by hand.  A page set apart is listed in its
  group too, so a group shows all its pages whichever is set apart:
  listed above only, the featured loop page once left its group with only the pForth page in
  it.  The firmware group, "Firmware", holds the loop
  page, the images' pForth words and SCPI trees and the coverage by
  model: SCPI is the
  firmware's, and had a group of its own only for its one page.  Its hero is the 58503A's front
  panel drawn as SVG to scale from photographs, not a photograph: a
  drawing is a few kilobytes, follows the page's fonts, shows UTC live,
  and carries no bench clutter or stickers.  Its intro names the
  FPGAs' decoding since the FPGA write-up's page joined.
- The landing page's last box, "In the repository", points to the
  README and then to each of the project's tracks by its hub
  document (`DOCUMENTS` in `tools/pages_index.py`): the firmware
  notes, `docs/tooling.md`, `docs/monitoring.md`,
  `docs/emulation.md`, `docs/hardware.md` and `docs/gps-engines.md`.  Reverse
  engineering, its tools and the monitoring programs share one
  repository, and a reader arriving from the pages needs to see
  which is which before the README's detail.  A hub lists one line
  per program or tool and links its document, rather than repeating
  it; a new track is one more hub and one more entry, with nothing
  reordered.  The README's "Where to start" links the same hubs in
  the same order, and `tools/pages_index.py` fails if they differ.  `PLAN.md` is not in the box: it is a record of
  decisions, not a way in, and the README links it.
- A group can list a project in another repository beside its pages
  (a `Group`'s `elsewhere` in `tools/pages_index.py`: name, link,
  one line), linking to that repository, after the group's own pages,
  so the `Makefile`'s order of the site's pages is kept and the one
  entry that leaves the site comes last.  It sits in the group whose
  subject it shares rather than in a box of its own, since a box for
  one entry says less than its group does.  Its line is the README's
  wording for it, not new text.  The hardware group lists the BDM pod,
  `mc683xx-bdm`, and the VP Oncore's notes, `oncore-vp`; the GPS group
  the VP Oncore replacement board, `smartclock-oncore-emulator`.
- Every other page gets a breadcrumb back to the landing page
  (SmartClock, its group, its title), put in by `tools/pages_index.py`
  as it writes the landing page, from the same head tags, rather than
  by each page's generator or source: one place to change it, and the
  hand-written sources in `docs/pages/` stay as written.  It goes at
  the top of the first element in the page's `<body>`, its content's
  column, so it lines up with the content whatever the page's width
  and padding; the build fails on a page not built that way.  Its
  styles are inline and inherit the page's colors and font, so it
  follows each page's theme without knowing it.  A rerun replaces it.
- The site's icon, `docs/pages/favicon.svg`, is the 58503A's GPS Lock
  lamp lit on the front panel's dark gray, in the hero drawing's
  colors: a big lamp and nothing else, so it reads at 16 px.  It is
  SVG, one small file every current browser takes, with no
  `favicon.ico` beside it.  `tools/pages_index.py` copies it into the
  site and links it from every page's `<head>` in the same pass as the
  breadcrumb, for the same reason; a page that declares an icon of its
  own keeps it, and a rerun adds no second link.
- A page can be published but unlisted: named in the `Makefile`'s
  `UNLISTED_PAGES`, it is built and served at its URL, with its
  breadcrumb, and left off the landing page, so a page of only the
  bench's interest stays reachable by its links without a slot on the
  landing page.  It is chosen in the `Makefile`, as `NEW_PAGE` and
  `FEATURED_PAGE` are, rather than by a tag in the page, so that which
  pages the landing page shows is decided in one place; the page keeps
  its group, which its breadcrumb names.  The three-receiver sky
  comparison is unlisted.
- A page can be marked as a work in progress: named in the
  `Makefile`'s `WIP_PAGES`, it gets a "Work in progress" ribbon across
  its top right corner and a WIP tag on its landing page entry, so a
  page can be published while it is still being checked without
  reading as finished.  `tools/pages_index.py` inserts the ribbon in
  the same pass as the breadcrumb, for the same reason, and a rerun
  replaces it rather than doubling it.  It is an amber band with dark
  ink, which reads on every page's light and dark themes without
  knowing their tokens.  In a window narrower than the landing page's
  wide breakpoint it is a banner under the breadcrumb instead, so it
  never covers a title or makes the page scroll sideways.  It is chosen
  in the `Makefile`, as `UNLISTED_PAGES` is.  The block diagram is a
  work in progress.
- A page that sets a table side by side across the firmware images, a
  row per path or word and a column per image, filtered as the reader
  types, is a matrix page: its generator prints the table's data as
  JSON, kept out of the site, and a Python renderer builds the page
  from it with `tools/pages_matrix.py`'s shell, style and filtering
  script.  The SCPI trees by model are one, their data from
  `smartclock-cli dump-scpi --models --json`; the pForth words by
  model another, from `tools/firmware/pforth_words.py --json`, the
  reading that writes each image's `IMAGE-words.md`, not the CLI's
  `dump-pforth`, which reads names and code addresses only and no
  flags or stack effects.  It needs uv in the Pages build for the
  script's Capstone.  Both pages are in the firmware group.  A table scrolls
  inside its own box and, in a narrow window, holds its first column,
  so the page never scrolls sideways.  The CLI once wrote the
  page itself from a template of its own, which a second such page,
  its data from a Python tool, could not share; one shell keeps the
  pages alike and fixes each once.
- The coverage by model is a table of how far each
  firmware image is covered, a row per image and a column per kind of
  work, from `docs/coverage.json` by `tools/coverage.py`, in the
  firmware group.  A hand-kept table of what is done goes stale
  silently, so each column names the evidence a Yes rests on (a
  generated document, a heading, a Markdown table's cell, a Makefile
  list entry such as `REPORTED_IMAGES`, a data file's entry,
  `dialect_for()`'s rule, the command table's `complete` list), and
  the build fails on a Yes without it and on a cell that is not a Yes
  with it.  Work that exists only off main shows as WIP and names
  nothing of it; a model with no image, the 59551A, has a row that
  says so across every column, Daemon support included: its daemon
  support has never been tried, and the build fails if an image of it
  turns up.  It quotes no counts.  It takes the matrix
  pages' style, but is a static table: a row per image needs no filter.

### Flashing is a direct-port command of the CLI

`smartclock-cli flash` reuses the library's session, console and line
settings code, so there is one tool.  Without `--experimental`, an
image must match an audited profile, with its own protected regions
and checksums: filenames and model strings cannot establish
compatibility, and nothing else overrides it: `--experimental` is the
override.  It writes the image it is given without judging its
content; the owner: "experimental should blast whatever bits it is
given."  On 2026-12-11 the owner added that the flag should in general
override checks, and might have been named `--force`.  So with the
flag, for any image, catalog or not, a unit of a catalog model running a primary the
catalog lacks is sent into its installer, and the flash layout is
taken from the installer it reports: the stock image given with the
flag writes stock back after an image the catalog lacks.  And the
receiver-state refusals, a manufacturer other than Hewlett-Packard or
Symmetricom, a revision without a one-letter suffix, the revision
suffix changing on entering the installer, `:SYSTem:LANGuage?`
disagreeing with the revision, and errors queued before the run, each
print one line of what was found, and the run goes on; so does a
catalog image of a model other than the unit's whose flash layout is
the unit's.  The owner chose those and no others; on 2026-12-11, for
the suffix, "Print and continue", and for the model, "Override the
model, keep the layout".  With the flag the `--serial` match, errors
in the queue once the unit is in its installer ("Keep refusing"), the
write's own checks (a blank erase, the error queue after each record)
and, after programming, the unit answering in PRIMARY with the same
serial still refuse, as do an installer the catalog lacks, which
leaves no layout, and, for a catalog image, the comparison of its
layout with the unit's, its running primary's before INSTALL and its
installer's after, and the unit's model after INSTALL, which must be
the one it reported before, since that is what makes the installer's
layout the unit's.  After another model's catalog image is written the
unit must report the image's revision; the model it reports is not
compared.  A unit sent INSTALL that still reports PRIMARY is refused
with a message saying so, with the flag or without, by the owner's
choice.  The allowlist notice stays, by the owner's choice.  What still applies is the
write's own mechanics: the image is the full 512 KiB address-zero
binary, since the write erases and programs the whole writable range
from it; the flash layout is that of the catalog firmware the receiver
runs, or of the catalog installer it enters, since the image says
nothing reliable about itself; and after programming the unit must
answer in PRIMARY with that serial, an image the catalog lacks with
its revision printed, not checked.  It never sends `*CLS`.  It reads
back the range it wrote and compares it with the image before
returning to SCPI; the boot region, never written, is not compared, so
a unit that keeps another installer passes, and for an image the
catalog lacks the tool says when the image's boot region differs.
`docs/flasher.md`.

### Settings cross a firmware change over SCPI

A firmware of another revision refuses the NV register, which is
stamped with the revision that wrote it, and takes its defaults
(`nv_slot_valid`, `nv_restore`; `docs/firmware/storage.md`, "The NV
register").  `smartclock-cli save-settings` reads each setting the
register holds that the command table can set, with its query, into a
TOML file; `restore-settings` sends back each that differs, with its
set command, and reads it back.  The owner chose this over carrying
the EEPROM record across: only documented commands, either direction
of a revision change, no console and no EEPROM write.  The owner:
restore needs no write flag; `--dry-run` is an opt-in preview.

Its limits, from the adversarial review before it was built:

- The settings are the 58503A 3704's NV fields that a manual documents
  a set command for (`docs/firmware/nv-settings.tsv`, held to the C
  structure and to the tool's list by a test).  The survey's length,
  RAIM, the limit thresholds and the other undocumented settings are
  not restored; the leap second and the survey state are state, not
  settings.  The 58503B shares the tree; its record is not checked
  field by field.  The `z3801` tree has the set commands and their
  queries for all of them, on every model but the Z3817A, which takes
  its GPS engine's settings and never sends them, and whose lists bind:
  its settings are reported left.  The tree's transition filters are
  there for these commands alone: the daemon reads the filters once an
  attachment on the 58503's tree and does not on this one.
- The serial port's settings are saved and compared and never sent:
  `:SYSTem:COMMunicate` strands the link.  On the 58503A 3704 they are
  in the parameter record, which carries no revision
  (`parameter_record_read`), so a firmware change keeps them.
- A position is saved only while the receiver holds one; sending it
  holds there and ends any survey.  A receiver holding another refuses
  it, so a survey is started first, automatically (the owner's choice;
  `docs/flasher.md`, "A receiver that holds another position"); its
  cost is that a failure between the two leaves the receiver surveying,
  which the report says.  A position wrong for where the
  antenna now is would be held; the file is edited, the line deleted,
  to leave the position alone.  No distance check.
- A file of another model is refused; another serial or firmware is
  one line on stderr, since crossing a firmware change is the point.
  A key or table the tool does not know refuses the file before
  anything is sent; a value outside the table's argument range is not
  sent.  Anything else the receiver refuses is reported and the rest
  go on.
- Through a daemon it works by the daemon's query, so a restore needs
  `--allow-control`; nothing was added to the daemon for it.

### Flashing over BDM runs a routine from RAM

Over a BDM pod each separate memory access is a host round trip, while
a contiguous transfer is fast.  So `tools/bdm/` loads a small
position-independent CPU32 routine and a sector pair's data into RAM
and calls it; the routine makes the command writes and polls at bus
speed and ends in BGND.  The host, not the routine, writes SYPCR
(once, read back before anything runs) and VBR, to a table whose every
vector leads to BGND.  It is a superuser's tool and writes exactly
the image it is given: no catalog of known images, unlike
`smartclock-cli flash`, and the lane sums reported, not enforced (an
image whose sums fail boots into the installer).  It refuses only what
is physical or protects the way back: the image's size, the parts'
IDs and a chip-select hazard.  It writes below `0x10000`, the vectors,
boot code and installer, as anywhere else.  It refuses a reset entry
that is not a fresh reset's unless told.  It never starts the
firmware; a pod adapter (`pod_target.py`) drives the mc683xx pod,
through which a bench trial on a 58503A passed on 2026-11-22.
`tools/bdm/README.md`.

### The EEPROM over BDM follows the firmware's own write

`tools/bdm/eeprom_host.py` reads the EEPROM to a file and writes it
from one, from a reset entry, whatever firmware the flash holds.  The
firmware is the recipe: the tool sets CS9 and its pin as every image's
start-up does, and writes with a routine in RAM that does what
`eeprom_write_page` does, a page loaded, its last byte polled, the
page compared, five tries, so that page loads meet the part's 150 us
byte load time whatever the pod's round trips; reads are the pod's
bulk reads.  The shared reset-entry session (`session.py`) is the
flasher's, so the entry-state refusal, the SYPCR write and the routine
calls are one code.  Before any write it saves the whole part to a new
backup file and writes nothing unless that file was written; then it
reads the whole part back.  A write may be limited to a range, or to a
named record with its layout named, never guessed from the contents;
the input is always the whole 8 KiB file.  Like the flasher it is a
superuser's tool: it writes what it is given, shows the file's and the
unit's serial numbers rather than comparing them, and leaves the CPU
in background mode for the person to reset.  It does not turn off the
part's software data protection, which no image turns on; a protected
part's write fails and says where.  Proved on mc683xx's model with the
stock AT28C64B only; only the 58503A's BDM header is checked, and no
bench trial has been run.

### Passthrough runs a relay from the console's dictionary

`smartclock-cli passthrough` reaches a closed unit's GPS engine by
compiling a CPU32 word, `relay`, into the pForth console's RAM
dictionary and calling it, rather than by any firmware change: nothing
is written outside the dictionary, and a reset undoes it.  The source,
`crates/smartclock-cli/src/passthrough/relay.s`, is checked in beside
the bytes the CLI embeds, and `make check-relay` holds them together;
the Forth definition is generated from the bytes and read back before
the call, and the call is checked before the carriage return that runs
it: its arguments on the console's stack, its word by its echo where
the console echoes, since a call garbled on the line can run the relay
at a setting the host never asked for.  The relay finds the host port at run time (DUART channel B,
or the SCI) instead of by model, but only the models it is proven on,
by the EEPROM's model, are started: the 58503A, Z3801A, Z3805A and
Z3816A.  Any other, the 58503B, whose engine port is an MC6850, among
them, is refused until it is proven.  It is gated as
`read-registers --read` and `flash --write` are: a dry run unless
given `--start` and a `--serial` the EEPROM matches.  It ends only by
a reset: the host's break with no setting left stops the watchdog's
service.  A failure from the call's carriage return on is treated as
a relay that may be running, whatever failed: every break is sent,
and the unit is reported back only once it answers at SCPI, never on
the strength of the breaks having gone out.  It runs on a local port
or over RFC 2217, through the transport layer's `LineControl`, and
refuses raw TCP, which carries no line settings or break.  RFC 2217 has no drain, so before a change of
line the transport reckons when the bytes written have left the
server's UART, from their time on the line, a PURGE-DATA round trip
and a stated allowance, rather than trusting NOTIFY-LINESTATE's
transmitter-empty bit, which neither ser2net nor sredird sent on a
pseudo-terminal; a break is timed from SET-CONTROL's answer, since
ser2net answers a purge before it sets the break.  Neither server
keeps the line across connections, so the tool that follows
`passthrough` sets it itself.  `docs/running.md`, "Passthrough to the
GPS engine".

### The firmware in C

The goal is idiomatic C a person can read, proven function by function
against the original image in an emulator, not a byte-identical rebuild,
which would need the original compiler, most likely HP's B3640
(`docs/firmware/rewrite.md`, "The calling convention").  Method, scope, figures and toolchain:
`docs/firmware/rewrite.md`.

- **A rebuild that runs, in readable C**, narrowed: the hand-written C
  is a proven reading, not a working image.  It compiles as one
  translation unit with the export, and the installer's copies share
  static bodies with the primary's through headers, which the real
  installer, alone in RAM, could not.  Splitting them is not planned
  unless a runnable image is the aim again.
- **Completeness is checked by a link**, built: `make check-link`
  (`tools/firmware/link_check.py`, in CI) links each image from the
  export's declarations, `rewritten/` and the assembly pieces alone,
  the decompiled C left out, requiring every function of the export's
  `.conventions.jsonl` (`symbols.ld` holds only addresses the assembly
  names), unreferenced ones too, through `ld --require-defined`, so a
  missing one fails the build, named.  The link compares no bytes; it
  shows that nothing is missing, and the function check that what is
  there agrees.  Its pieces lie at their addresses, `rebuild_link.py`'s
  layout, since their short branches reach only there.  The docs state
  completeness only from its summary line, whose figures
  `check-report-figures` checks.  Was a count of the export's markers,
  which once read an image as all hand-written with some 400 functions
  still the decompiler's.
- **A figure check finds its text wherever it is**, built
  (`tools/documents.py`): each finds its sentence, table row or
  generated table by its words, once in all the documents, or once in
  a scope a line `<!-- figures NAME -->` opens where several documents
  give the same words; it fails if the text is found never or twice.
  The records of docs/records/ are not among the documents: their
  figures stand as they were written.  Was a fixed file each, so that
  moving text between documents, as the documents' reorganization
  does, broke the checks or, worse, left a copy unchecked.  A pull
  request changing the documents alone does not run
  `report-decompiled`: `check-figure-anchors`, in `other-checks`, finds
  every sentence it checks, without a report, and `main`'s full run
  checks their figures.  Cost: a figure edited by hand in such a
  pull request is caught only on `main`.
- The function check fails (and CI with it) on any failed function.
  Was a measure that exited zero; changed so that a regression cannot
  pass unnoticed.  A known difference is one whose cause is found and
  is not the C's (`function_check.py`'s `KNOWN`), and counts only while
  every difference of the case matches its pattern, so it hides no
  other.
- The function check compares what zeroed RAM and the effects alone
  let pass: the text pointers a function's own calls pass, by what they
  name; a creator's create and start, its name and entry, finding no
  task in half its cases, creators found by their calls; and a cell
  read or written in place of another, in each case run again with
  the cells one copy alone read, or either wrote and neither read,
  poisoned.  Was blind to all three: the Z3815A's first link run's C
  passed with the 58503A's log texts, its flag cell and a task's name
  and entry, found by hand.  Only pointers are compared, those both
  copies pass in the order first passed; gcc's copy is compiled for
  the check with its inlining of small and called-once callees off and
  a static helper's calls are its caller's, since a hook missed what
  gcc put in line (2026-11-05: a log text through a static helper,
  two texts logged the other way round, agreed until then); and a
  preset, hook or record naming what the image's C lacks fails the
  function rather than leaving its cases unset; no cell both
  copies read is poisoned, since a poisoned path reaches addresses
  that differ between the copies (a frame's, a message's).  Poisoning
  was of the first case alone, which reaches only the path zeroed RAM
  takes: the Z3815A's `counter_read` and `counter_calibrate` read and
  wrote the 58503A's cells of a configuration laid out otherwise, on a
  path the first case never took, and agreed.  Every case is now
  poisoned, but one in which the copies touched the same cells, at
  the cost of a second run of each case that differs.
- The function check, the loop trace and the GPS fields run on
  mc683xx's bare CPU32, and the documents
  quote its figures (decided 2026-11-22): a word or long at an odd
  address is an address error and the trace bits trace, as on the
  image's CPU.  Was Unicorn's 68020, which has no CPU32 and stood in,
  since the image uses none of the instructions either has alone.
  Unicorn was removed from the harness (decided 2026-11-22; the
  emulator keeps it as a frozen core): mc683xx's CPU32 is the
  reference, and Unicorn's status register bugs (its read spoiling
  QEMU's lazy condition codes, a code hook's write of PC losing them)
  had needed a probe of the condition codes, traps and `rtr` taken by
  hand and a check of the bugs by behavior, all gone with it.  The
  cost: no second CPU checks mc683xx now, so a bug of mc683xx's that
  both copies of a function meet alike passes unseen.  The harness
  calls `mc683xx.Machine` in its own vocabulary, with no wrapper
  (decided 2026-11-23): the reports and the known differences' patterns
  quote a fault by mc683xx's names for its cause and cycle.  The link takes a libgcc built for
  the CPU32 with soft float from GCC's source
  (`tools/firmware/cpu32_libgcc.py`, vendored in `third_party/gcc/`),
  not the toolchain's 68020/68881 one, which uses what a CPU32 traps
  on, and the build fails on any instruction the CPU32 lacks.
- A routine that returns in the condition codes or in registers beside
  its result is called through one register-bound asm statement, not a
  generated bridge: the bridges kept those results in globals, which
  another task's kernel call could overwrite between a call and its
  caller's reads.  The exporter now writes no bridge at all.
- A register the image uses as its caller left it is read by one helper
  (`cpu.h`'s `CPU_CALLERS_REGISTER`, volatile, since gcc merges such asm
  statements otherwise), and listed in `docs/firmware/quirks.md`.  A
  firmware fault the C can reproduce, it does.
- Stack headroom is a difference, not a figure: a case differs where
  gcc's copy goes more than 256 bytes deeper than the image's (192
  until the check's link stopped inlining callees), or past
  the floor where another use's memory lies.  A figure alone let
  `libc_doprnt`'s stack sit 4 bytes above a console data stack
  unremarked until gcc 13 crossed it.
- `ctype_table` and the lexer's character classes stay the image's:
  `atoi` and the lexer index them by a sign-extended character, which
  reads the bytes before each.  Calls into image code use the image's
  2-byte slots, not gcc's 4.
- The SCPI tree is generated C data (`smartclock-cli dump-scpi --c`,
  `--names`), not hand-written, and the C reads it in place of ROM's.
  It is for every image, so it refuses a record it cannot check rather
  than guess; `cargo test` pins its output.  The harness maps an
  address in the C's tree to its twin in ROM's, so the parser is proven
  on it.  Setup takes the rows of `--names`, so Ghidra labels each
  record.
- The pForth kernel's words stay the image's assembly, exact by
  construction (one branches into another's body; A6 is the data
  stack); the C diagnostic words are proven by console sessions in the
  harness.
- The export leaves out the decompiled reading of a hand-written
  function, so that names inside a reading cannot change the file;
  three bare imports of an image give byte-identical exports.
- A field's or global's coded values are an enum in the image's
  `smartclock.h` typing it (shared through `common/types` where
  identical), never a local enum; so are a SCPI choice index's.
- Hand-written C must not use a bare literal where an enumerator or
  named constant exists (`make check-magic-numbers`, in CI); whether a
  literal passed as a parameter means the same each time is a reader's
  call, so that is reported, never checked.
- **Firmware layout**: `third_party/firmware/` is split by kind, not
  by image, so that what is the vendors', what Ghidra made and what we
  wrote can be told apart at a glance: `images/` what we were given
  (the ROMs, the console log one was rebuilt from, EEPROM dumps, FPGA
  bitstreams), `decompiled/IMAGE/` Ghidra's exports, `rewritten/` our
  C (`common/`, what several images share, and `IMAGE/`, with its
  `types/smartclock.h` and `types/check-layout.c`), and
  `analysis/IMAGE/` what we learned about each ROM (names files,
  modules, handlers, allowlists).  Image-independent headers stay in
  `include/`, the Ghidra archive in `ghidra/`, and its own `Makefile`,
  which the top Makefile delegates to.  `third_party/firmware/README.md`
  maps each image to its places.  It replaced one folder per image
  holding everything about it, where vendor, generated and hand-written
  files sat side by side.  Keeping `decompiled/`, `rewritten/` and
  `analysis/` under `third_party/`, though they are derived from the
  vendor images rather than vendor material, is deliberate: they are
  about those images and inseparable from them.  A unit that is not a
  production model, the contributed 58501A prototype, goes under
  `images/58501a-prototype/`, its photos under
  `docs/images/58501a-prototype/`, with a document of its own and no
  row in any table of the models, so that no tool or check over the
  production images takes it and no exception is needed.  Its page,
  `58501a-prototype.html`, is rendered from that document by
  `tools/markdown_page.py`, so the document stays the one source, and
  is published unlisted, off the landing page's groups, linked from the
  FPGA explainer instead.  The Z3809A prototype follows it:
  `images/z3809a-prototype/`, `docs/images/z3809a-prototype/`,
  `docs/firmware/z3809a.md` and `z3809a-prototype.html`, its figure
  check sharing `tools/firmware/figures_check.py` with the 58501A
  prototype's.  Its names, decompiled C and hand-written C are in
  `third_party/firmware/prototype/z3809a/`, made and checked by scripts
  of its own that call the production images' tools.  What they are made
  from is a frozen copy, `third_party/firmware/prototype/frozen/`,
  refreshed only by `make freeze-prototypes`: read in place, a corrected
  note in the Z3801A 3543's names failed the Z3809A's check on `main`.  Each prototype's
  checks are one make target, `check-58501a-prototype` and
  `check-z3809a-prototype`, and a CI job each, run on a push to `main`
  too only where what they read changed (`tools/ci/prototype-needed`),
  since a prototype's files seldom change.  The daemon's command table is
  not one of those tables: it names a receiver the daemon is attached to, so the Z3809A
  prototype is named there, as its `*IDN?` gives it.
- **A second image is ported by copying the first's work**, not by
  sharing it from the start: the 58503A's `rewritten/` and
  `smartclock.h` began as copies of the Z3805A's, seeded from
  `tools/firmware/image_diff.py`, and the Z3805A's tree is not touched.
  A third image is the trigger to share: C that several images run
  moves to `common/`, but only by the rules in `rewrite.md`, "Shared
  C": identical or relocated code, identical data layouts, and every
  sharing image's checks unchanged after each move.  What differs, even
  slightly, stays per image.  A new image that shares `common/` took
  all of it until 2026-11-14, so a function of it that differs or is
  missing there went back to every image's own C first.  Since then a
  file of `common/`'s C may be left out of an image's export
  (`without=NAME`) when the image lacks every function in it: lack,
  never change, the file the unit, grouped by the device or command set
  the others lack, the first three to share `common/` (the Z3805A
  3543B, the 58503A 3704, the Z3801A 3543) taking every file, so that
  `common/` holds none they do not use (`rewrite.md`,
  "Shared C", "A file for some images").  A function an image changes
  still goes back to every image's own C.  The alternative, a file for
  any set of images sharing a function, those three lacking it too,
  is not taken.  Since 2026-12-10 a `common/types/` header may be
  included by some images, two or more, each using it, and an image
  leaving it out holds no copy of its types; those three need not
  include it (`rewrite.md`, "A type header for some images").  Before (the Z3801A 3543, the third to share, sent back
  `counter_set_sync`, the `:LED:ALARm:USER` handlers, and the FPGA bit
  setters with each image's own table; the Z3817A 3752, the fifth,
  sent back, before it joined, each function it lacks, the hex DAC,
  the interpolator and its self-tests, the :OUTPut:PIN1 handlers and
  the root's unsupported entries among them, and each its code
  changes, the FPGA's loader and readback check, the QSPI's FPGA
  writes, holdover's TI statistics and the self-tests' run over
  their list, one entry shorter, among them, one copy in each
  of the four images' own C, since `common/` was all or nothing; the
  Z3816A 4001, the sixth, sent back three to the five images' own C,
  `scpi_query_DIAGnostic_GPSystem_TIME` and
  `satellite_elevation_azimuth`, whose callee and cell differ there,
  and `diag_pr_1pps`, a console word it has not; the 58503B 1.01.04,
  the seventh, sent back to the six images' own C the DUART's
  input debounces, stop, channel A driver and transmit tests, which
  it lacks, `common/duart.c` and `common/duarta.c` going with them
  until they came back, but the stop, for those with a DUART
  (2026-11-14), as
  `common/scpi_unsupported.c` did for the five with the root's
  unsupported entries,
  and `exception_name`, `selftest_request`,
  `scpi_set_DIAGnostic_GPSystem_UTC` and `lamp_test_command`, which
  its code changes; the Z3805A 1.01.03, the eighth, sent back three
  its code changes, `format_level`, `pps_init` and
  `duartb_reconfigure`, `common/screen_level.c` going with the
  first).
  Each seeded image's
  `check-layout.c`, which rule 2 compares once the image shares
  `common/`, the Z3815A 4010's too, asserts its layouts at its
  own addresses, derived from its code and export
  (`tools/firmware/layout_addresses.py`, run by `make check-common`),
  and every field shared C reaches through a global is asserted: the
  58503A's began as the Z3805A's addresses, copied, which let the
  shared `gps_receive` count errors at the Z3805A's offsets unseen.
  A check's record must also lie where its address puts it, in a
  global the export types as that record or as one holding it, so that
  a check left at a base's addresses, there inside another global, no
  longer passes for the image's own (the Z3815A's `gps_statistics`, the
  clock record and others had); nor one inside a label the names leave
  untyped, but for one named with why (`UNTYPED_HOLDERS`), as the base's
  checks inside the Z3815A's status snapshots went unseen until they
  were typed.  An aligned instruction is evidence of an address only where it
  names one inside the image's global of the base's global's name: the
  Z3817A's SCI routines, aligned with the Z3815A's for DUART channel B,
  spoke against three checks of records they do not touch.  A rule in
  the derivation, not a table of excused checks, which was tried and
  dropped (2026-11-13).
  A record that differs in any image is entirely per image, with every
  shared function that names it: `common/` holds no shared head of a
  per-image record (decided 2026-11-06, backing out the splits of the
  boot code's self-test results and the GPS request;
  `docs/firmware/rewrite.md`, "Shared C").  The split enums' heads
  (`status_scpi.h` and the rest) stay shared, by decision, as shared
  code names their members; `qspi_device.h` and `fpga_bit_index.h`
  went back to each image's `smartclock.h` when the Z3817A 3752's
  split left no shared code naming their members, the Z3817A's own
  enums sharing none of them.
  A more aggressive commonizing pass, which revisits them, is planned
  for later.
  A function the diffs class identical or relocated in every image
  is not thereby shared: it moves only if gcc gives the same code for
  it in each, which most such functions miss for a field offset, a
  static helper or a callee of the image's own.  The owner declined
  relaxing the rule to one C text over per-image types (2026-11-03),
  so those stay per image.
  Rule 1's masking hides a callee too, so `check-common` compares the
  routines each image's code of a shared function calls with those its
  C names, each exception a named entry with its reason: the Z3815A's
  five that went back first (`docs/firmware/rewrite.md`, "Shared C").
  The export is one translation unit, in which a file could name what
  a file before it defines; the rule is that none does, and `make
  check-alone` compiles each file alone after the export's
  declarations and headers so that one that does fails (decided
  2026-11-03, after loop run 3 found files naming others' statics).
  An unfinished image (`UNFINISHED_IMAGES`) is one whose C is not yet
  all hand-written, so that it has no link check; its function check
  may fail none (the Z3815A 4010's since its rest wave, 2026-11-04,
  but for the two the widened function check found, written in its
  second link run),
  and it joins `REPORTED_IMAGES` once its link check passes, where
  before a report with none failed had forced the move.  The Z3815A
  4010 joined it in its fifth link run (2026-11-05), leaving
  `UNFINISHED_IMAGES` empty, the mechanism kept for the next image;
  the Z3817A 3752 was one from its first export (2026-11-11).  Until
  it shared `common/` its export took common/'s headers and bindings
  alone (`SmartClockExportC.java`'s `headers=`) and the C it needed to
  compile, and the C its function check found the decompiler's wrong
  for, was copied into its own folder, as the Z3815A's first export
  copied its base's; such an image does not count as sharing
  `common/` for `make check-common`.  Its waves wrote the rest of its
  functions, each from the closest base's copy or the decompiler,
  read beside the image's instructions, its own types, headers and
  names where the bases' did not fit, never bent to the Z3815A's,
  until `make report-link IMAGE=z3817a-3752` listed only what
  `common/` defines and fits.  The join (2026-11-13), a wave of its
  own, split out of `common/`, into the four reported images' own C,
  every function the Z3817A's diff against the Z3805A, the base
  `check-common` compares by, finds not identical or relocated, and
  those whose data differs there (holdover's TI statistic, the
  self-test list, the counter's preset, the region report's
  heading, the DUART's overrun message); dropped the image's copies of what `common/` defines; and
  named in its names file what `common/`'s C names, where the seeding
  had left it unnamed or named for the Z3815A's twins
  (`docs/records/firmware-z3817a-3752-waves.md`, "Joining `common/`").
  Its link check then passed, and it joined `REPORTED_IMAGES` the same day,
  leaving `UNFINISHED_IMAGES` empty again.  The Z3816A 4001 was
  one from its own first export (2026-11-11), its function check at no
  failures since 2026-11-12, the C its code carries from the other
  images' own folders copied onto its addresses since the same day, its
  own GPS, loop, SCI session, ALARm and installer C read and written by
  hand since 2026-11-13, every function outside what `common/` writes
  but `timecode_init` the same day.  Its join (2026-11-13), on the
  Z3817A's, split three more functions out of `common/`, dropped the
  image's copies of what `common/` defines, named what `common/`'s C
  names, and gave the image its own copies of what the Z3817A's join
  had sent back to each image's own C
  (`docs/records/firmware-z3816a-4001-waves.md`, "Joining `common/`");
  its link check then passed and it joined `REPORTED_IMAGES`, the
  sixth.
  The 58503B 1.01.04 was one from its first
  export (2026-11-11), seeded from the Z3817A with the 58503A as its
  second base, the Z3816A since its second wave (2026-11-12), its
  hand-written C the Z3817A's copied, and since its
  fifth wave (2026-11-12) what its link list (`make report-link
  IMAGE=58503b-1.01.04`) listed that the `common/` join would not cover
  and a base carries identical or relocated, copied from the first base
  that writes it by hand, the Z3816A's first, and since its
  seventh wave (2026-11-13) the rest of that list written by hand from
  the image's own code, so that the list was the join's alone, and in
  its eighth (2026-11-13) the four functions it names for itself that
  the list did not give.  Its join (2026-11-13), on the Z3816A's,
  split more functions out of `common/`, the DUART's among
  them, dropped the image's copies of what `common/` defines, named
  what `common/`'s C names, and gave the image its own copies of what
  the Z3817A's join had sent back to each image's own C
  (`docs/records/firmware-58503b-1.01.04-waves.md`, "Joining
  `common/`"); its link check then passed and it joined
  `REPORTED_IMAGES`, the seventh, leaving `UNFINISHED_IMAGES` empty.
  Having no DUART, its export leaves `common/duart.h` out (`without=duart.h`), where a
  name the header's routines need would otherwise be laid over its
  ACIA.  The Z3805A 1.01.03, a Furuno engine's Z3805A, was one from its
  first export (2026-11-12) until its join (2026-11-15), the eighth
  image to share `common/` and to be reported
  (`docs/records/firmware-z3805a-1.01.03-waves.md`, "Joining
  `common/`"), seeded from the 58503B with the Z3815A as its second
  base, its hand-written C the 58503B's copied; its installer, the
  Z3805A 3543B's byte for
  byte, is named from the 3543B and its C is the 3543B's,
  `common/installer/`'s and its own, copied (2026-11-12); its serial
  drivers', GPS requests' and parameter record's C is its own, read
  from its code where image_diff's relocated matches mask the
  interrupt masks and fields that differ, and its GPS request codes its
  own, read from its descriptor, step and script tables, two sentences
  and two steps more than the Z3815A's (2026-11-13).
- **Per-image tool tables**: what the function check gives an image
  other than the Z3805A 3543B is kept in tables keyed by image or held
  by its profile (`harness.IMAGE_PROFILES`, `IMAGE_KNOWN`,
  `IMAGE_GIVEN_CASES`, `IMAGE_STATES`, `IMAGE_COUNTED_LOOPS`, ...), each
  entry cited in that image's code, never a base entry widened, so a
  port's quirks show as that port's and the Z3805A's figures cannot
  move.  `make check-comment-addresses` makes a copied address show.
- **A copied ROM pointer is checked by what it points at**: the function
  check compares a ROM pointer by its target or masked, so C ported
  from another image's can keep that image's address or text and still
  agree.  `make check-rom-pointers` (`tools/firmware/rom_pointers.py`,
  in CI for every image with an export) holds each pointer literal of
  the hand-written C to a string's or a label's start, and each operand
  where an image's copy of a function both write by hand differs from
  its base's to the same kind of object and the same text, unless the
  image's C gives its own object by text, constant or label.  It began
  as a report-only audit of ported C, which caught such addresses; a
  check keeps them from coming back.  Its exceptions are rows of
  `analysis/IMAGE/rom-pointer-allow.tsv` with their reasons, as the
  magic numbers' are.
- **Seeding a port's names**: until a port's own naming starts, its
  names and modules files are `tools/firmware/seed_names.py`'s output,
  and `make check-image-diff` fails when they fall behind the diff.
  Once edited by hand, `check-seed-names` checks only rows still marked
  seeded; a hand row drops the mark.  A modules row added by hand
  takes the place of the seeded row of its address, as a names row
  does (the 58503B 1.01.04's file its SCI's routines under
  `devices/sci`, where its base's rows file five of them under
  `devices/duartb`, 2026-11-13).  A RAM label the rules leave
  unplaced is placed by a hand row citing the port's references, never
  by a new exception in the rules.  A single reference from a relocated
  function was tried as enough to place a label and dropped: relocated
  code may load another cell of the same record (`gps_receive`,
  `0x4c124`), so it placed labels wrong.  A port's C carries its own
  image's constants (model, tag, revision).  A function copied from a
  base because image_diff finds it relocated is kept only where the
  function check finds it agreeing: relocation masks a jump table's
  offsets as well as addresses, which hid the Z3816A's SCPI port
  number and task name (2026-11-12); a changed function copied from
  a base is kept only after its instructions are read beside the
  base's, as an agreeing check can miss a branch no case takes, and
  the copies' ROM pointers are audited against their bases', a string
  at the same text (the Z3817A's audit, run on the Z3816A, found one
  text the base's, 2026-11-12).  A pairing a document makes by a
  function's few stores is corrected by its callers: the 58503A's
  `gps_pps_monitor_reset` had paired the Z3816A's `timecode_init`, and
  the same bytes at two addresses, the Z3816A's `selftest_begin` and
  `selftest_end`, are told apart by their callers too (2026-11-13).  A
  function relocated by a few bytes is checked to be a function: the
  Z3816A's `gps_receive` and `gps_command_send` changed past the bytes
  image_diff compared, and its installer's
  `installer_duartb_baud_from_settings` pairs a switch inside
  `installer_sci_reconfigure`.  A lead, a pairing changed
  below the carrying threshold, is seeded under its base's name, its
  note saying it is a lead and at what similarity.  It was seeded with
  the port's suffix, `gps_init_58503a`, and that was dropped: the
  suffix recorded lineage, not what the function does, and read as the
  58503A's inside the Z3815A, which carried it.  No function is named
  for an image: the rows added by hand were renamed for what they do,
  a difference from another image's function of the name going into
  the note, and `make check-plain-names` fails on a suffixed name in
  the hand-written C or a names file.
  A port whose base lacks code another image has takes a second base
  (`Port.second_base_folder`): the functions the base's matches find
  new are seeded from the second base's matches where those carry
  them, with its ROM tables at addresses and names free, each row
  noted as the second base's (the Z3817A's Oncore code from the
  58503A, 2026-11-11; the Z3816A 4001's from the Z3815A, whose
  installer and layout it shares, its base the 58503A, which carries
  more of its primary); the Z3815A had named its SCI routines from the
  Z3805A by hand rows instead.  A port whose installer is another
  image's, not its base's, takes its installer from that image
  (`Port.installer_base_folder`): the base gives the primary's rows
  alone (`Port.regions`), and the installer's base its installer's,
  with the RAM labels its installer's code places, each row noted as
  the installer's base's; neither the base's installer rows nor its
  installer's references give a row (the Z3805A 1.01.03's from the
  Z3805A 3543B, 2026-11-12, where the 58503B's Vatican installer had
  named the 3543B's USA installer's routines).  A port's base is the image whose
  matches carry the most of its primary's functions, identical or
  relocated, by
  `tools/firmware/base_figures.py`'s table in its document: the
  58503B's Z3817A carried one more than the Z3816A, whose share, of
  fewer functions, and bytes are higher (2026-11-12); it stays the base
  now that the joins have dropped from both the names that were other
  routines' ends and the Z3816A carries one more (2026-11-13); the Z3805A
  1.01.03's 58503B carries more than the Z3815A, which carries more
  with the changed ones and leaves fewer new (2026-11-12).  The second base
  is the image whose matches carry the most of what the base's find
  new; only its own pairing being a lead keeps a function out, not a
  carried note's saying it was one in an earlier port, or a hand row
  placing its name elsewhere (the 58503B's `scpi_input_source`,
  2026-11-13).  A primary function matched inside the
  installer's records, the installer's copy's bytes, has no row.

### The emulator

`smartclock-emu` boots the images on a modeled board, so the daemon and
CLI can talk to it as to a receiver.  `docs/emulator.md` has the models
and their evidence.

- **The cores**: mc683xx, a native MC68331 under MIT or Apache-2.0
  (docs/records/cpu-core-brief.md), is the default core and in every build, so
  the emulator can be distributed.  Unicorn, GPL-2.0-only, is a
  development core behind the `unicorn` feature, off by default: a
  build with it is a local tool, never distributed, and ci.yml leaves
  out `--all-features`.  Frozen: CI builds and tests mc683xx alone
  (`make emulator`), and `make emulator-unicorn`, by hand, runs the
  peripheral checks that hold mc683xx to Unicorn.
- mc683xx is pinned to an exact version and bumped only on purpose,
  crates and the harness's Python module alike: the crates to their
  0.9.4 release on crates.io.  Its crates
  are optimized in the dev profile, since its interpretation is nearly
  all of a test's time.
- The EEPROM's working file takes each written byte in one unbuffered
  write, so a kill loses nothing, but is not synced byte by byte (a
  disk flush for each of a record's 128 bytes): the firmware's
  checksummed two-slot NV register already survives a torn record.
- The OCXO and the FPGA know nothing of each other: the OCXO's output
  is a clock signal, and the board alone joins it to the FPGA's clock
  input.
- The FPGA model acts at the level of events, not clock edges: an
  earlier exact version, counting the oscillator's edges, was dropped.
  Each pulse, tap and edge is a whole tick, an integer, at the first
  cycle the clock net's integer phase reaches it; only the part of a
  period at a GPS 1 PPS, the interpolator's, is an `f64`.  A phase in
  `f64` seconds could name the cycle before an edge with a steered
  oscillator, hours to days in, and the board's run stalled there.
  It is held to the netlist, within a tick, by a differential test
  (`tools/fpga/differential.py`, a fixture replayed by a unit test).
  Replacing it with the LCA model, which executes each bitstream's
  netlist for every image rather than the Z3805A alone, the counters
  fast-forwarded between events, is `docs/emulator/fpga-codegen.md`.
- The LCA model's netlists are decoded at build time and checked in as
  data (`tools/fpga/lcanet.py`, `board/fpga/<image>.netlist`, one for
  each of the six bitstreams,
  regenerated and diffed by `make -f tools/fpga/Makefile check-lca`):
  a netlist checked in can be read and diffed, and the emulator
  needs no table of the part's bits.  One event-driven evaluator
  (`board/fpga/lca.rs`), at xc3000-tools' `xc3000.v`'s delays, runs
  every netlist; on each of the six it agrees with Icarus to the
  picosecond, on that image's differential cases
  (`docs/emulator/fpga-codegen.md`, "Status"); data rather than
  generated Rust, so that there is one evaluator to review.  Counter
  fast-forward (`board/fpga/lca/fast_forward.rs`) moves it on between
  events from tables learned by running the evaluator on each stage
  alone, held to the clocked model node for node by its tests; one
  fast-forward per netlist a thread runs keeps them, so a design reset
  or configured again learns nothing twice.  The telecom pair's two
  clocks are both the model's, fast-forwarded together over their joint
  period, each domain's dividers groups of their own and the detector
  that compares them woken where the other's ticks: no orbit of the
  joint state, and no model per domain (`docs/emulator/fpga-codegen.md`,
  "Two clocks").  `Fpga`
  drives any model of a design through `board/fpga/logic.rs`'s `Logic`,
  the LCA model among them (`board/fpga/executed.rs`), which the board
  runs, fast-forwarded, when its file says `design = "lca"`: opt-in,
  the hand models the default, until it runs in the browser with room
  to spare.  The board's LCA wiring (`board/fpga/pins.rs`) takes the
  internal 1 PPS on P83 and the interval on P81, as five of the six
  designs have them; the Z3817A's, its 1 PPS on P78, no interval and a
  second 1 PPS on P84, runs on the LCA model in its tests alone, its
  board on its hand model (`board/fpga/z3817a.rs`).
- The board file names the FPGA's design, `design = "z3805a"`,
  `"58503a-z3801a"`, `"z3817a"` or `"unmodeled"`, not its bitstream.
  The models are hand-written, the Z3817A's sharing the Z3805A's
  divider, sync and stop (`board/fpga/timebase.rs`), and use none of
  the bitstream's bits: the Z3805A's once read the
  board file's `.bit` only to compare it with two embedded copies and
  pick the design, and the firmware sends its own at boot, of which
  the model takes the length count and the readback.  So the emulator
  reads none, and a test checks each board's name against the
  bitstream its images carry.  The LCA model
  (`docs/emulator/fpga-codegen.md`) picks its netlist by the hash of
  the configuration the firmware sends to DONE, the board file saying
  `design = "lca"` and optionally asserting `bitstream = "z3805a"`; it
  refuses a configuration it does not know, stopping the run.  The
  hashes are a table beside the netlists, which a test holds to the
  `.bit` files.
- The DUART's receiver has no flow control, as the board has none: a
  character past the FIFO is lost and sets overrun.
- The trace is ASCII `key=value` records stamped with the board's
  cycle; `--deterministic` repeats a boot to the instruction, and the
  default paces the board to the wall clock.  On mc683xx the host
  steps the run (`mc683xx::Run`): deterministic runs in our own slices
  with `Board::run_until`, so that a replay lands on its cycles; paced
  ones a frame at a time with `Board::run_frame_with`, to the host's
  clock's reading, which the binary takes from `Instant` and a browser
  would from its own clock, the board reading none.  A paced frame
  ends at the run's own next time (a script's step, the run's end, the
  external 1 PPS's edge) by being given the clock reading that time is
  due at, which keeps the pacing's line rather than starting it again
  and dropping time; `run_until_paced`, which reads `Instant` and
  sleeps, is not used, nor a copy of mc683xx's own pacer.
- The GPS engine's line is traced as the client ports are, `serial`
  records with `port=gps`, so a reader parses one format; but by a trace
  kind of its own, `gps-serial`, which `serial` does not include, so
  that `serial`'s output is the same as before and its readers are not
  swamped by the engine's steady messages.  The synthetic engine's
  part records both directions at their start bits, the engine's
  frames once the board has come to them, so the records are board
  time alone and repeat.
- Faults (docs/emulator.md, "The faults") are what goes wrong outside
  the firmware, injected by a script at an instant of its own, so that
  two firmware images can be run under one fault: an oscillator's
  frequency step first.  A fault is an `event` step with a value,
  `event ocxo-step 1e-9`, not a keyword of its own: it takes the
  controls' queue, so it keeps its order with a power cycle, and the
  parser has one more form rather than a second syntax.  Scripts only:
  the panel's controls are buttons, which give no value.  A frequency
  step is a change of the crystal's offset, so the crystal carries it
  through a power cycle with its aging and noise, and steps sum.  The
  1 PPS faults, a step and a stop, act at the engine's pulse output,
  after the firmware's own cable delay and offset, so the two compose
  and the engine's messages go on: a dead 1 PPS line, not a dead
  engine.  They are outside the receiver, so a power cycle carries
  them, as it does the antenna.  The jitter is Gaussian from the run's
  seed, the oscillator noise's generator on a stream of its own, one
  draw a pulse's time, so a run repeats and no dependency is added.
  The error the engine reports of its next pulse, `pps-sawtooth`, is a
  fault apart from the pulse's own displacement, so that a script can
  give either without the other.
  The engine silent, `gps-silent` and `gps-back`, is a cut data line:
  the engine runs on unseen and resumes as it stands, its pulse going
  on, so that it composes with `pps-off` into a dead engine.  An engine
  that comes back as after a power-up is not modeled, since the
  engine's model is built with the board, its seconds counted from the
  power-up, and rebuilding it mid-run is a change of its own.
- A model's snapshot saves its state and checks its configuration
  rather than taking it: the oscillator's terms and spans are the part
  the board file and command line built, and a snapshot of another is
  refused, naming the term, rather than run on parameters no option
  shows.  What it restores is bounded, its times by the board's last,
  its draws, noise, steps, aging, rates and phases by what keeps the arithmetic in
  range, so that a snapshot it takes cannot panic the run on; an
  oscillator about 170 times its frequency or faster, which no option means,
  does not save.
- The oscillator's history, and P7's, keep 4 s of board time.  The
  board's reads never ask before the newest change; at 64 s, while
  aging or warm-up moved the frequency a slice at a time, the two held
  about 300 KB that nothing read, in the run's memory and in every
  snapshot.  4 s covers a test's check, after a short run, of when a
  fault landed.
- The synthetic GPS engine's snapshot holds the shared engine's own
  state, taken and restored through smartclock-gps's `serde` feature
  (`engine::state`, its `STATE_VERSION` checked by the engine), not a
  replay of its inputs: a replay's log grows with the run, and a
  partial one is unsafe.  The current second's record is not saved, as
  smartclock-gps's `Record` has no `serde`, nor made again from the
  engine and antenna as they stand, which an antenna taken off
  mid-second leaves behind it; it is made again from what it was made
  under, the antenna then and the settings the sky reads, and a save
  that would not make it so refuses, so that a setting the sky comes
  to read, or one changed without the record made again, cannot slip
  by.  The engine's hooks are rebuilt with the part; what
  they pass on is empty between a run's steps but what the firmware
  sent, which a save refuses until the run has taken it, so that the
  run's save takes it first.  Configuration, as the oscillator's, is
  compared by name: the engine, its options, the place, start, leap
  seconds, changes, position noise and seed.
- A run's snapshot (`docs/emulator.md`, "Snapshots") is the board's
  state with the run's side beside it, behind a header, and is tied to
  the build, image and board file that made it: another is refused by
  name, never migrated, since the parts' formats change with the
  models and a migration would have to know every past one.  It holds
  no firmware, the image's runs cut out and put back from the
  restoring run's image, so that a snapshot is no copy of a vendor's
  image; it holds the EEPROM's cells, so a unit's serial and position,
  and the EEPROM must be in memory for it, since a working file is
  the run's to keep outside it.  The options that shape the board are
  the snapshot's, and the host's (pacing, tracing, ports, script) the
  restoring run's.  The save waits for a slice's end with nothing in
  flight between host and board, since what a host has queued is not
  the board's to save.  A script's `save` step asks for one at its
  time by the same rule, so that one run leaves a snapshot at each
  point of a scenario that later runs start from.
- The command line is checked once, into the run it asks for
  (`config.rs`, `RunConfig`), before either core runs; nothing after
  reads it.  A run starts from the command line's defaults
  (`RunConfig::new`), so a host other than the command line makes one
  the same way.  The two cores share their run loops' pieces (`run.rs`:
  what runs alongside, the slice's length) but keep a loop each:
  Unicorn's machine delivers the interrupts and resets between its
  slices and does not end a slice at `--stop-after`, and unifying
  the two would mean reworking the Unicorn core, which is frozen.
  mc683xx's is a board side, a power-up's board, and a run side, what
  outlives a power cycle, its slice's end in one documented order
  (docs/emulator.md, "The mc683xx backend").
- The synthetic sky changes over a run by `--gps-change`, one change
  an option, each smartclock-gps's `scenario::Change` at a second of
  the run, built into the shared `scenario::Scenario`: one model of a
  changing sky for the feed's fake provider and the emulator, the leap
  second spelled as the feed's `fake:leap=`.  A command-line table, not
  script steps: it is known before power-up, so a run repeats and every
  change is checked against the others, the past and the sky before
  anything runs, and placed on the run's seconds, not the power-up's,
  so a power cycle keeps it; the script parser is untouched.  The
  antenna control stays a control, acting over the table.  mc683xx
  alone, as the controls are.
- Position noise, `--gps-horizontal-noise` and `--gps-vertical-noise`,
  is put on the sky's record, the one place every message of a second
  takes its position from, before position hold replaces it, and in
  smartclock-emu, not the shared engine or its fake receiver, which
  other projects sign off.  Its draws are a fix's, numbered by the
  engine's second from the run's start, at the fix's place in a
  sequence of the run's seed (splitmix64 is a counter, so the place is
  a skip), so the noise is the same for any image at a fix, and
  turning it on moves no other stream.

### The emulator's indicators stay observable from outside

The emulated receiver's lamps, LEDs and 58503A display have a front
end, `--panel`'s page (below), and nothing done may foreclose another.
Two ways in are kept:

- The trace's `indicator` and `display` records (docs/emulator.md,
  "Tracing") are an interface, not debugging output: a front end can
  run `smartclock-emu --indicators`, read them from standard error, and
  press keys through `--script`.  Their fields change only compatibly,
  and the unit tests in `indicators.rs` and `board/front_panel.rs` pin
  a record each.
- On mc683xx boards an indicator is a net ending at a part
  (`lamp-board`, `led-bank`), so a front end is one more part on those
  nets, named in the board file, with the device models untouched.  A
  model drives its pins; it does not report its indicators itself.  The
  stock SCC68692 and 74x374 report nothing; the sinks report the
  `indicator` records from the nets' levels.  mc683xx-board's net
  observers would serve as well; the sinks were kept since the
  decision has the indicators named in the board file.  On Unicorn the
  models still report theirs through `crate::indicators`.

`--panel` is the first such front end, a browser page rather than a
GUI, since the project's views are browser views and `smartclock::http`
already serves them (docs/emulator.md, "The panel page").  It reads the
sinks' levels and the front panel part's display through the run loop,
which publishes a copy for the server's threads, so neither the models
nor the nets know it is there.  A key clicked is pressed where a
script's is and traced as a `key` record a script replays, so a run
with a page stays repeatable.

The page's simulation controls (docs/emulator.md, "The controls") take
the key's path: queued, applied at the end of a slice (or of a paced
frame's quantum), traced as an
`event` record that a script's `event` step replays.  A power cycle
builds the board again from its file, as the run read it at its start,
rather than resetting each part by hand, so that every part is at its
own power-up as at the run's start;
what is not the board's to lose (the EEPROM's file, the antenna, the
warm-up's place, the oscillator crystal's aging and noise) is carried, and the run's clock, which scripts and
records count, goes on while the chip's starts again.  The run's
clock is board time since the run's start, in the board's own
16.777216 MHz cycles, not the chip's clocks (owner, 2026-12): those
run at the reset's slower default from each power-up and reset until
the firmware writes SYNCR, so on them one script's fault reached two
firmwares, or one reset more, at different board times, and the
purpose of a fault script is to compare firmwares under one fault.  The reset is
the watchdog's own, since a reset from outside is a cold start to the
firmware: mc683xx 0.3.0's `Board::reset_for(ResetCause::Watchdog)`,
the software watchdog's reset given at once.  It replaced hanging the
CPU until the watchdog fired, from when mc683xx gave a host no other
way to that reset, which ended in a double bus fault when it came
within a few hundred cycles of power-on.

The page's console on the host port keeps `--host` as it was and sits
beside it: one typist at a time, a TCP client while one is connected,
else the page holding a writer lease its polls renew.  With `--panel`
and neither `--host` nor `--script`, the page has the port, not the
terminal: standard input and output leave it, so that nobody types at
it beside the page.  Its lines take the keys' path, queued whole and
put on the port at the end of a slice, and are traced as `console`
records a script's `send` replays.

### The emulator as an equivalence oracle

A firmware written anew for a receiver is compared with HP's by running
both under the emulator from one script and seed, a program parsing
the records on standard error, so what it compares is records: ASCII
`key=value` lines of a fixed field order, an interface like the
indicators' (docs/emulator.md, "Tracing").

- `--trace truth` gives the oscillator's phase against board time,
  its `y` and its DAC word each board second, since the edges the
  board shows fall on its 59.6 ns cycles and cannot show a loop's
  picoseconds.  The phase is the model's exact integral, rounded once
  to the picosecond; `y` is printed exactly, from the model's 1e-18
  units, so two runs compare as text.  The records are read from the
  oscillator's history after the board has passed their second, not
  made by ending a slice there, so turning them on moves nothing in
  the run and pacing does not move them.  mc683xx alone: Unicorn is
  frozen.  Their time is the power-up's, the oscillator's own zero;
  the power-on reset's record gained a trailing `run_time`, the run's
  board time at the power-up, to join the two clocks, rather than a
  new record: it is the record that marks a power-up.  The model, not
  the FPGA's clock net, is the truth; docs/emulator.md bounds how far
  the net's rounding takes the two apart.
- `--trace serial` gives each byte on the host port and the SCI with
  its board time.  A trace kind, not a timed `--tap`: the tap is text
  for a person, a line at a time, and keeps that; the consumer wants
  records.  `tx` is the frame's start on the line, which the board
  hands back with each frame; `rx` is when the run gives the byte to
  the board, since the UART's receive-ready instant is inside the
  pinned mc683xx-peripherals model and nothing reports it.

### The FPGA designs as netlists

`tools/fpga/` decodes the XC3042 bitstreams with xc3000-decode
(<https://github.com/charlieh0tel/xc3000-tools>), our own decoder,
pinned by commit and built by cargo into `target/`
(`tools/fpga/decoder.mk`), and writes structural Verilog over models of
the data sheet's blocks (`docs/firmware/fpga-toolchain.md`, "The
tools").  What is of the XC3000 and not of these designs, the Verilog
writer and the models with the decoder, is in xc3000-tools, so that one
pin gives it all; the testbenches, `probe.v`, the comparisons, the
pages and the emulator's netlist format are here.  The decoder was
Arisotura's XC3000 viewer, run in node, with its faults corrected here;
it has no license, so nothing of it could be kept in the project, and a
correction could only patch it as it ran.
Ours is in a repository of its own because it serves any XC3042 design
and its derivation needs XACT.  Cost: a change to the decoder is two
commits, one there and a new pin here, and CI builds it, from the
network, in each job that decodes.  The netlist stays generated, in
`target/`; the emulator's copy is checked in and diffed (`check-lca`).

The decoder is held to XACT itself, not to what the firmware expects:
its own CI holds it to designs XACT 6.0.1 routed and built.  The test
designs, the XACT scripts and the notes on both went there with it, and
the checks against XACT are not repeated here: what this repository
checks is that the decoder is the pinned commit's, that the six
decodes give what is committed, and that each bitstream comes back from
its Verilog and routing file byte for byte (`check-rebuild`).  The
SmartClock bitstreams look built with MakeBits's tie-down (inferred,
`docs/firmware/outputs.md`).

The Z3805A's design and the 58503A/Z3801A's are also written by hand as
behavioral Verilog (`tools/fpga/behavioral/`), the readable account of
the part.  It is proved equal to the decodes on every `check`
(`check-behavioral`), not simulated against them, so that no trace need
be trusted for it; what the proof leaves out is in
`docs/firmware/fpga-toolchain.md`, "The behavioral source".

Every figure the FPGA docs quote from a simulation is checked:
`make -f tools/fpga/Makefile check` covers the fast path (sizes, read
ports, Icarus and Yosys diagnostics, pads, the 58503A/Z3801A's blocks
against the Z3805A's, the 58503B's paired blocks as functions) and runs
in firmware CI, and
`check-readings` the long runs, against
`tools/fpga/ref/<image>.<run>.readings`, with `tools/fpga/probe.v`
measuring the internal nets the docs quote, model hazards under 5 ns
removed.  The long runs take minutes a simulated second, so `check-readings` is outside
`check`, and out of pull requests' CI, which never waits on it.  It
runs on `main` when the FPGA tools change: firmware CI runs it in jobs
of its own (`check-readings-job-<job>`), one an image and one for each
run that takes hours by itself, on a push to `main` where anything
under `tools/fpga/` or a bitstream changed since the commit before it
(`tools/ci/readings-needed`), and when run by hand.  Was run by hand alone, so that the figures the traces quote
drifted unseen between runs.  Cost: the runs' hours on such a push,
and a pull request that breaks them is caught only on `main`.  It checks the docs'
figures alone: the emulator's differential fixture, which the
emulator's test reads, is `check-differential`'s, so that a change to
the emulator never touches the docs' check, nor the reverse.

The illustrated explainer is generated, not hand-written, and not
committed, like the board atlas: `tools/fpga/explainer.py` takes every
figure from those checked references and inlines `vcd_wave.py`'s
waveforms.  The top Makefile's `fpga` writes it into `$(PAGES_DIR)`
for GitHub Pages, https://charlieh0tel.github.io/smartclock/fpga.html,
and `check-explainer`, part of `check`, fails if it cannot be
rendered.  A committed copy would only repeat what its sources and
the build already check.

### The emulator runs in a browser

The emulator runs in a browser, the board on wasm32-unknown-unknown in
the page and the page drawing it, beside the native binary: the
58503A's, `crates/smartclock-emu-web`, built by `make emulator-web` into
a static directory under `target/` (docs/emulator.md, "In a browser").
`make pages` publishes it at
https://charlieh0tel.github.io/smartclock/emulator.html; the pages
workflow builds it with the pinned wasm-bindgen.  `make
emulator-wasm` (firmware.yml's `emulator-wasm` job) checks that the
emulator's library still compiles for that target and lints the web
crate there; web.yml's `emulator-web` job builds it and boots it in Node
and Chromium.

- The web crate follows mc683xx's JavaScript bindings: a cdylib built
  `--locked` in release, wasm-bindgen pinned exactly (`=0.2.130`) and
  its CLI the release's binary at that version
  (`tools/install-wasm-bindgen.sh`), `--target web
  --remove-name-section`, no wasm-opt, and a Node entry that
  instantiates the same module, so Node's test runs what a browser
  does.  Its checks of what JavaScript passes are mc683xx's, lifted
  with their license.  No `unsafe` of its own.
- It is a host like the command line: its own `host::Ports` (no TCP,
  the host port the page's console, the page answered in the page),
  `files::InMemory`, the page's clock a frame at a time, and the
  options every host takes parsed by clap from the library
  (`options::RunOptions`).  The page is the native panel page, its
  `ask` handed to the run by `smartclockAsk`, not a page of its own.
- A frame runs at most 50 ms of the page's clock's worth of board
  time at the run's speed: a tab that was hidden drops the time it
  missed, where the native binary catches up, and the frame says how
  much it dropped, so the page can show a tab that cannot keep up
  rather than run slow in silence.
- The speed is the run's (`mc683xx::Run::set_speed`, `--speed`),
  mc683xx's own pacing factor (`Pacing::Scaled`, `Unpaced` for
  `max`), not a scaled clock in the page: the page's clock stays the
  wall's, which the console's typist lease and the pacing both read,
  and mc683xx's pacer starts again at a change of factor, so real time
  after a fast stretch does not catch up.  The board crate re-anchors
  on every change, so no pacing of our own was written.  At `max` a
  frame is bounded by board time, not wall time, which the run cannot
  read; the page calls again while its display frame has time left.
  Refused with the external engine, whose 1 PPS keeps to the host's
  UTC, and on Unicorn, which is frozen.
- A speed keeps a script's timed steps at their board times, not the
  steps after an `expect`, which is met at a slice's end: paced
  quanta are mc683xx's 5 ms and frames end at the host's clock, not
  on the deterministic 4096-cycle slices.  Comparisons run
  `--deterministic`; lining the grids up would need mc683xx's frame
  to end its quanta where the runner says, not done.
- The page's default is the power-up at real time (the lamp test and
  the banner's scroll), then the warm-up skipped and the run
  fast-forwarded to the lock, then real time (owner, 2026-12): a
  visitor otherwise waits minutes for the lock.  The banner's end is an
  observable of the display, with a bound of board time, not a fixed
  delay.  The synthetic engine's start is put early by what a host of
  unbounded speed would gain and a margin, never stepped mid-run, so
  the receiver's clock is behind the browser's at the lock on any
  host; the run then goes on flat out until it is on the browser's,
  and only then at real time (owner, 2026-12-17, "let's try (A)"),
  rather than a prediction of the host's speed, which left a slower
  host's clock behind for good.  A host that gains too little gives
  the catch-up up, and the strip says how far behind it is.  A visitor's speed, fast-forward or control during
  it ends it, the speed it runs at too, which the selector shows as
  `auto`; a fresh run by the page repeats it, a power cycle or reset
  does not.  The sequence is the browser crate's Rust
  (`src/sequence.rs`, `--fast-forward-after-boot`); the gauge is
  JavaScript (`web/speed.mjs`), so Node's test runs it on the module.
- The fast-forward is the run's, not the page's (owner, 2026-12: "make
  it work across the board"): `mc683xx::Run::fast_forward`, flat out
  to the lock or a board time and back to the speed before, checked at
  each slice or quantum's end and the frame cut there, so it ends at
  the lock's quantum; the command line's `--fast-forward`, the panel
  page's button and `/fast-forward`, and the browser's sequence all
  call it.  A setting of the speed cancels it; controls do not, the
  target being the receiver's state, though the panel page stops one
  before posting a control so that a visitor sees what it does.
  "Locked" is one definition a board (`mc683xx/lock.rs`): the GPS Lock
  lamp where the board file wires it, else the firmware's own lock
  flag read off the bus, never the firmware asked, each counted only
  10 s after a reset, past the lamp test.  The board files cannot carry
  it: mc683xx-board refuses keys it does not know.  A fast-forward
  from the run's start puts the engine's start early by the board's
  expected lock, as the page's did; it does not skip the warm-up,
  `--skip-warm-up` does.
- The EEPROM's cells and protection are kept in the browser's storage
  and the next visit starts from them; a location is asked for only on a click.
- The page is the 58503A's alone for now: the loader names its files.
  The other models' boards build in the browser too (an SCI the board
  file serves is not served there), but no page loads them.
- The mc683xx crates are plain Rust with no build scripts, so they
  build for wasm32 as they are; the smartclock library's `link` takes
  Windows's shim there, TCP alone, since a browser has no Unix sockets
  either.

- `smartclock-emu` is a library, the board's side, and a binary, the
  command line's host, in one package rather than two crates: the
  split is a module boundary, and the library's tests build their runs
  as the binary does.  What a host gives a run is one trait,
  `host::Ports`: a line served at an address, the host port on its
  console, the SCI's capture and the panel page's server.  The page's
  answers stay the library's, a request to a response
  (`panel::routes::Shared`), so a browser's host answers them without
  a server.
- The library keeps clap, for the value enums the command line takes
  (`Model`, `Core`, `Traced`), and `smartclock`'s `http` feature, for
  the page's request and response types; both compile for wasm32.
  The feature's server, on `tiny_http`, is native alone, so a wasm32
  build does not pull it in.
- What the run reads, the host gives: the board file, its images (by
  mc683xx's `Description::parse_with`), its parts' file parameters
  (by `Board::load_with`: the EEPROM's dump) and a
  script, through `files::Files`, and the clock's readings a paced run
  is stepped to.  The library opens no file of its own but the
  EEPROM's working file, which its stock part keeps natively; the
  SCI's capture is the host's to make.
- In a browser the EEPROM is in memory (`config::Eeprom::Memory`):
  the stock AT28C64B with its board file's `image` but no `file` or
  work directory, the image read through the host's files
  (`Board::load_with`), so one board file serves both hosts.  A power
  cycle carries the part's `cells()` and `protected()`: the cells are
  the answer for the image's path, and the protection its `protected`
  parameter.  A host keeps the same two and gives them back the same
  way on its next run.  This replaced a snapshot of the part
  (`Peripheral::save`) restored once the board was built, which needed
  a native step at build time to make it from the dump, and refused
  one of another mc683xx release.  A power cut mid-write is the file
  mode's to get right, not this one's: in memory the write cycle cut off
  is simply lost.
- The trace's lines go to standard error unless the host gives a sink
  (`trace::set_sink`), once, for the process: the trace is a stream of
  records, not a run's state, so one sink for all is enough.
- The Unicorn core is native alone: its binding builds QEMU from C.

GPS: there is no web API for raw GPS.  The synthetic engine works as
it is, and the page seeds its position, on a click, from the browser's
Geolocation API (position, altitude and accuracy, often from Wi-Fi or
cell rather than GPS; no satellites, no 1 PPS).  Where the browser has the Web
Serial API (Chromium only), a page could read a real USB receiver's
NMEA or UBX stream and drive the emulated engine from it, as an
external `--gps` engine does natively, though without PPS edges, so
only as well timed as the serial messages.
The detailed diagrams, FPGA detail, are generated the same
way, by one generator for all six designs (`tools/fpga/detail.py`,
`detail_draw.py`), never drawn by hand per design, so the six share
one grammar and their differences show: the whole chip by function
blocks, and the time-interval counter gate by gate.  Where a block
sits is layout, one table a family, since positions are not facts; what
it says, its counters' moduli, its equations and the nets drawn between
blocks come from the netlist and the checked references, and a wire
the netlist lacks fails the build.  The drawings are kept legible by a
check, not by eye: wires run in channels of their own, and the build
fails on a wire through a block, two wires along one line, or text on
text, on a box, on another wire or out of its box (`tools/fpga/sheet.py`).
A click opens a drawing full screen at its own scale, to pan and zoom,
through the block diagram's zoom, shared as `tools/zoom.py`; without
JavaScript the page is unchanged.  What an element is and what its trace says
of it are tables (`tools/fpga/detail_designs.py`), each element with
its trace's confidence word and section; which pins, clocks and
other elements it connects to is read from the decoded netlist, so a
table cannot draw a wire the netlist lacks, and a pin in use without
a role or an output no element drives fails the build.  The top
Makefile's `fpga-detail` writes it, https://charlieh0tel.github.io/smartclock/fpga-detail.html,
and `check-detail`, part of `check`, fails if it cannot be rendered.
It shares the explainer's references, styles and page shell through
`tools/fpga/page.py`.

### The GPS engines are one crate, on shared codecs

The GPS engines inside the receivers speak Motorola's Oncore binary
`@@` messages and, in the Z3815A, NMEA with Furuno's `$PFEC` sentences
(`docs/firmware/gps.md`).  `smartclock-gps` holds the engines that
speak them and NMEA's framing; the Oncore framing is
`motorola-oncore`'s, from gps-wire (below).  The monitoring tools
reach a receiver by SCPI and never see that link, so nothing else in
the workspace speaks either format; the crate is for a tool that talks
to an engine or stands in for one.

- **Scoped to what the receivers use.**  A message or sentence is in
  its tables only if some image's firmware sends or decodes it; it is
  not a general Oncore or Furuno library.  A format no receiver
  speaks has crates of its own (`ublox-ubx` and
  `smartclock-gps-ublox`, below).  Each
  row cites the manual page that gives its layout, and tests hold the
  tables to the images' own: the Oncore lengths to `docs/firmware/oncore/*.txt`, the NMEA
  sentences to the two tables in the Z3815A's image.
- **`no_std`, and no allocation**, so one copy of it runs on a
  microcontroller, in a browser and on a host.  An encoder writes into
  the caller's buffer; a deframer owns a buffer of fixed size and lends
  each frame out of it, an Oncore one's size a constant derived from
  the longest message in the table: the whole frame, header through
  trailer, as the table and the manuals count a length, not the data
  alone.  A host build proves neither,
  having `std` to fall back on, so `make check-no-std`, which CI runs,
  builds the crate for targets of each kind, the `Makefile`'s
  `NO_STD_TARGETS`, the least of them a Cortex-M0.
- **A small build does not pay for the table to ask one thing.**  The
  Oncore table is every message with its lengths, and a build that
  looks a row up carries all of it in flash.  Whether an ID is a
  six-channel or an eight-channel message is a `const` function of the
  ID alone (`MessageId::channels`), which names the per-channel IDs;
  the table's rows take their form from it, so the two cannot differ.
- **An Oncore deframer's lengths are a type parameter, a function
  unless named.**  A frame's ID is all it says of its length, so a
  deframer is given the lengths, and which messages an engine has may
  be known only at run time.  A function pointer captures nothing, so
  lengths that depend on that needed a function for each case.  They
  are now a trait (`MessageLengths`) every function and closure
  implements and a caller's own type can, and the deframer's second
  parameter, which defaults to the function pointer: `Deframer<N>` and
  `Deframer::new` are what they were.  A trait object was not used:
  it would be a borrow in the deframer's type and an indirect call
  where a caller's type costs neither.  A constructor that takes any
  lengths is const too, so a deframer of a caller's type is still a
  `static`'s field, built before the engine is known and given its
  lengths after (`set_lengths`); a capturing closure's type cannot be
  written out, so it serves only a deframer that is not a `static`.
  The cost is a copy of the deframer's code for each lengths type a
  build uses.
- **The Oncore codec comes from gps-wire.**  It was `smartclock-gps`'s
  `oncore` module, and is `motorola-oncore` in
  <https://github.com/charlieh0tel/gps-wire>, from crates.io at the
  version the workspace's `Cargo.toml` names for every crate it takes
  from there: IDs, lengths, checksums, the encoder and the deframer.
  Its table is still the images' and no more, and
  `tests/oncore_tables.rs` holds it to `docs/firmware/oncore/*.txt` and
  to `docs/firmware/gps-fields.tsv`, so a new version cannot change what
  the engine takes unseen.  What the engine puts in a message, how it
  finds commands in what a receiver sends (`engine::framer`, a real
  engine's rule and not the deframer's), the record and the units stay
  here: gps-wire holds no receiver behavior, and the units, which a
  saved engine state holds, need `serde`, which its have not.  Its
  `Direction` calls the engine the receiver, so `ToReceiver` is toward
  the engine; NMEA's table keeps this crate's, where the receiver is
  the `SmartClock`.
- **Framing first:** IDs, lengths, checksums, encoders and streaming
  deframers.  What turns an engine's knowledge into a message's bytes
  is a module beside these: `engine`, for the Oncores, and
  `engine::furuno`, for the Z3815A's GT-74 (below).
- **A model stands in for an Oncore** (`engine`): a six-channel VP, an
  eight-channel VP or a UT Plus, chosen when it is made by an identity,
  a `static` holding the model and the `@@Cj` text, so one build serves
  them all and a tool picks by configuration.  It takes the receiver's
  bytes and a record each second and hands whole frames to the caller's
  output.  It has no clock, no link and no source: the caller calls it
  at each 1 PPS with the record its source gave, and it counts those
  calls for the rates of its continuous messages, so a record whose
  time jumps neither doubles a message nor skips one.  The one answer
  that comes late, a self-test's, it holds until the caller's time,
  passed in with every call, reaches a deadline it reports.  Idle, a
  poll of its position status answers "the last known valid" one (VP
  pp. 70 and 124), which it keeps each second while fixing, polled or
  not: one status for both families, `@@Ba` being `@@Ea`'s first six
  channels with its count of tracked taken from those six.  Its date
  and time are the standing status time, not the kept: tests of a
  real VP, idle after `@@Cf`, gave in `@@Ea` the time it went idle
  at and then those `@@Ac` and `@@Aa` set; its other fields were not
  logged.  Before it
  has fixed, it answers the current one, tracking nothing; the
  recorded exchanges never poll an idle engine that has fixed, so
  none of their answers moved.
- **A model that turns eight-channel carries who it turns into**
  (`Options::eight_on_ea`, an identity or none; decided 2026-11-15).
  The option was a flag: a six-channel model took eight channels at
  its first `@@Ea` and went on answering `@@Cj` as the six-channel VP
  it was made as.  A 58503A sends that `@@Ea` in its power-up
  self-test, before the init script's `@@Cj`
  (`docs/firmware/gps.md`, "Six or eight channels"), and what `@@Cj`
  answers is what `:DIAGnostic:IDENtification:GPSystem?` shows, so a
  receiver that had found eight channels showed a six-channel model
  number.  The option now holds the identity the model becomes, any
  the caller makes, and from the turn everything an identity decides
  is that one's: the receiver ID, the commands taken, a VP's or a UT
  Plus's layouts and limits, the state `@@Cf` restores.  The channels
  are eight whatever the carried identity's model, so carrying the
  identity the model was made with is the flag as it was.  `@@Cf`
  undoes neither the channels nor the identity, as it never undid the
  channels: both are outside the settings it restores, and are kept
  in step.  A power-up is a new model, six-channel again.  The cost is
  a caller of the flag that no longer builds, which is wanted: it has
  to say who.
  At the turn the model also takes on what the carried Oncore powers
  up with where no command has said otherwise (fixed 2026-11-16): the
  defaults of the settings no command has set, a UT Plus's mask angle
  of 0 among them, and for a UT Plus, which is always fixing (VP
  p. 118) and takes no `@@Cg`, fixing.  Before, an idle six-channel
  model that turned into a UT Plus stayed idle and had no command
  that would make it fix but `@@Cf`.  A setting a command set before
  the turn is kept.
- **A model can power up configured** (`Options::saved`, a
  `SavedConfiguration` or none; decided 2026-11-15).  A VP keeps the
  rate of its position status in nonvolatile memory, and one sending
  it when turned off sends it again at power-up (VP pp. 70 and 124),
  so an engine a receiver configured earlier comes up sending
  unasked.  Tests of a real VP showed it keeps the rest too: one
  configured (its settings, a held position, `@@Ea` and `@@En` each
  second with Time RAIM on, `@@Bb` at each change, `@@Cg` 1) and
  power-cycled with no backup power came back up exactly as left,
  fixing, its outputs running unasked, Time RAIM on at a limit of 10,
  the pulse mode as set and all 20 `@@A` settings queried as saved;
  only its clock was lost.  So a configuration holding whether it
  fixes, its rates and Time RAIM is what a VP does.  The option replaces a bare status rate, which said the
  same of one message and fixed the family by the identity: a saved
  configuration names its channels, whether it fixes, and its rates,
  and grows a field for each thing a configuration needs.  Its
  channels must be the identity's, and a UT Plus, which has no idle
  mode, cannot be saved idle: `Engine::new` returns a
  `ConfigurationError` for either, so it is fallible, where a silent
  choice of family would hide a caller's mistake.  One configuration
  is built in, so a caller need not write one: `CONFIGURATION_58503A`,
  how a 58503A's power-up script leaves its engine (fixing, `@@Ea` and
  `@@En` each second, `@@Bb` at each change, Time RAIM on at 1000 ns,
  the pulse always).  It is for a receiver that cannot command its
  engine, as the Z3817A, whose firmware (3752) refuses every engine
  request internally, so that it sends its engine nothing
  (`docs/firmware/gps.md`, "Which engines each image accepts"), and
  needs an engine that comes up sending, and is given one configured as a
  58503A leaves its own.  More are added when a receiver needs one.
  A caller makes its own (decided 2026-11-16) from
  `SavedConfiguration::starting(model)`, which is how that model powers
  up with nothing saved, so an engine made with it starts as one made
  with none, changed by `const` `with_` methods, one a field, and
  checked by `SavedConfiguration::check`, the check `Engine::new`
  makes; `CONFIGURATION_58503A` is built so and checked at compile
  time.  `Options::saved` holds the configuration by value, not as a
  `'static` reference, so one made at run time, a status rate a user
  chose, needs no constant.
  `@@Cf` puts the defaults back, not the saved configuration, as the
  manual has it set "all of the GPS receiver parameters to their
  default values" and a VP idle (VP pp. 116 and 118); a new model, a
  power-up, starts from it again.  The same tests found a VP told
  `@@Cf` and power-cycled with no backup power idle and silent, its
  position status's time at 1997-01-01 12:00:00 and standing, its
  almanac dropped and its settings at `@@Cf`'s values: what `@@Cf`
  sets is what it saves, so a holder modeling that power cycle makes
  the next model with no saved configuration.
- **A software 8.4 model echoes `@@Ar`(65)** (decided 2026-11-15).
  The 58503A 3704, the 58503B and the Z3816A send it to a software 8.4
  VP after `@@Ar`(1) and wait for its echo (`docs/firmware/gps.md`,
  "Six or eight channels"); VP p. 53 defines only 0 and 1, so the
  model took 65 as out of range and answered the algorithm held, and
  those images restarted their set-up forever on `VP_SIX`.  An
  identity whose version and revision lines give 8.4 now echoes 65
  and changes nothing, the algorithm held kept; others answer as
  before.  What a real 8.4 does with 65 is not known: the echo is
  what the images need, and that a real 8.4 echoes it is inferred.
- **The model takes `@@Az` only within its range** (decided
  2026-11-16).  The VP, UT Plus and M12+ manuals give the cable delay
  as 0 to 999,999 ns with no sign (VP p. 69, UT p. 6.82, M12+ p. 103),
  a delay that only puts the pulse earlier.  The model stored any four
  bytes and echoed them; it now takes none past that range, a negative
  one included, and answers with the delay it holds, as every setting
  out of range is answered.  `Settings::cable_delay` stays unsigned:
  no manual gives the field a sign, and a pulse put later is
  `@@Ay`'s offset (`Settings::pulse_offset`), as the Furuno model
  already splits `set,t`'s signed correction between the two.
- **The model takes `@@As` only while the position is not held**
  (decided 2026-11-16).  Both manuals execute it only with position
  hold disabled (VP p. 53, UT p. 6.87), so while `@@At` 1 holds, the
  model keeps the position held and answers with it; and a latitude,
  longitude, height or height type outside p. 54's ranges is not
  taken either, answered the same way, as every setting out of range
  is.  Before, any `@@As` was stored and echoed, so an image that sent
  one while holding passed against the model and would not against a
  real Oncore.  `@@Ad`, `@@Ae` and `@@Af`, which were taken whatever
  they gave, are held to their ranges the same way (VP pp. 17, 21 and
  25; UT pp. 6.12, 6.14 and 6.16), one out of range answered as its
  query is; and a UT Plus takes a height above the ellipsoid alone in
  `@@Af`, `@@As` and `@@Au` (UT pp. 6.16, 6.88 and 6.50), where a VP
  takes mean sea level too.  The UT Plus images send height type 0
  unless a flag says otherwise ("The `@@As` height type").
- **The model computes nothing physical.**  Dilutions of precision, a
  position in Earth-centered coordinates and magnetic variation need
  floating point or tables a Cortex-M0 should not carry, so a record
  has a block of derived values a caller with the means fills in, and
  the model sends zeros for what is absent.  Estimation stays there
  too: the `@@Bc` table of DOPs by combination, the pseudorange
  corrections `@@Ce` puts out and a Time RAIM result arrive in that
  block, and the model only formats them.  Absent, each gives the
  bytes the model sent before it existed, so a caller without them
  changes nothing, but for the Time RAIM result: without one the
  model had sent the solution as OK, and what could be done by its
  own count of the satellites tracked, with Time RAIM on and
  satellites enough, a check nobody had made.  It now sends the
  solution as unknown and neither detection nor isolation as possible
  (VP pp. 105 and 106), as the Furuno model always has in `rrm`; an
  image's `raim_monitor` is then inactive, with no alarm and no
  holdover, and with the 1PPS control mode at 3, which no image sets,
  the model has no pulse.  The model sends a correction set at its own time
  however old; whoever fills the record clears a stale one.  A set has
  a slot for each of eight channels and a `@@Ce` carries six, so an
  eight-channel VP whose record fills the seventh or eighth sends a
  second `@@Ce` straight after the first, as the manual has it for
  more than six, the fields it does not need zeros; with neither
  filled, or no set, it sends the one, and a six-channel VP always
  does.  A table
  of another kind than `@@Aj` asks for is sent as none, and a Time
  RAIM result counts only while the algorithm is on, isolation only in
  position hold.  The cost is a larger record, its bound
  `RECORD_BYTES_MAX` raised for them, paid by every caller, against a
  second argument to every call or a borrowed block with a lifetime.
- **The model's command framer is its own**, not the deframer run the
  other way: an engine resynchronizes a byte at a time, so a whole
  command straight after the start of a broken one is taken, where the
  receiver's firmware, which the deframer follows, would lose it; so
  is each whole command within the length a broken one's ID gives,
  the bytes after it kept (fixed 2026-11-16: a command found that way
  was dropped when more bytes followed it).
- **A model stands in for the Z3815A's GT-74** (`engine::furuno`,
  decided 2026-11-16), built from the GT-8031's protocol specification,
  the nearest at hand, and the Z3815A 4010's tables, as decided
  earlier.  It is a module of `engine`, not a crate or a module beside
  it: it shares `Output`, the `Settings` and the `Events`, and the
  Oncore model's public API is as it was.  Its holder calls it
  `SENTENCES_AFTER_PULSE`, 500 ms, after a pulse with the record of the
  second the next pulse marks (added 2026-11-17): a GT-8031 sends a
  second's sentences between two pulses, starting 500 ms after the
  first, and `tps` announces the pulse that follows (its hardware
  specification's Fig. 2.2.2.4; GT p. 36).  Its sentences are those the
  images send and decode (`nmea::SENTENCES`), the Z3805A 1.01.03's
  `acc` among them (added 2026-11-17): it sends `GGA`, `GSA`, `GSV`,
  `RMC`, `anc`, `acc`, `tst`, `tps` and `rrm` at the intervals `int`
  sets, `ssd` and `rsd` in answer, and takes `set`, `srq`, `int`,
  `rrs`, `rrq`, `clr`, `ZDA` and `GLL`; `int` takes `ZDA` and `VTG`,
  which the image turns off, and the engine never sends them.  Where the
  specification and the image part, or the specification is silent,
  the image decides, and each such assumption is listed in the module's
  documentation: chief among them, `ssd` is one sentence of 82 bytes
  whose thirteen parameters include one the GT-8031 lacks, sent as a
  made-up `E06`; `RMC` has eleven fields; fixed observation point mode
  makes no fix but lists the satellites used; `GSV` lists satellites in
  ID order.  Its settings are the Oncore's where they mean the same
  (mask angle, satellites to ignore, position hold and the position,
  the 1 PPS's correction as cable delay or pulse offset by its sign,
  Time RAIM and the pulse's control mode), and none is new: the GT-74
  keeps one position for starting from and holding, so
  `initial_position` and `held_position` both give it.  The image reads
  `MODEL # FURUNO GT-74` whatever the engine, and takes the engine's
  software from `tst`, which an `Identity` holds, with whether it has
  Time RAIM.  Three are built in: one made up, and the two the image
  names, 4850113 v2 without Time RAIM and 4850102 v8, to whose `t` the
  image adds 400 ns; that software is taken to put its pulse 400 ns
  early, so its settings give the delay the image was asked for
  (inferred from the correction, decided 2026-11-16).  A test holds every sentence it sends to the image's own
  table of what it takes, length, field count and each field's length.
- **The model is held to recorded exchanges**:
  `crates/smartclock-gps/tests/vectors/engine/` holds scripted
  sessions, the bytes sent to an engine and the bytes it must send
  back, second by second, which `make check-engine-vectors` and the
  crate's tests replay against the model byte for byte;
  `tests/vectors/furuno/` holds the Furuno model's, as text, under the
  same fake receiver.
  `make engine-vectors` rewrites the answers from the model, for
  review as a diff, when a change to them is meant.  Their sky is made
  up, and their position is the one the firmware's own script sets
  (`docs/firmware/gps.md`, "Requests") or one a command of theirs
  sets.
- **A model's state can be saved, behind a feature** (2026-12-17), so
  that the emulator can start a run from a saved one.  The `serde`
  feature, off by default, brings in `serde` without its default
  features, for its derive alone: `no_std`, no allocation.  The Oncore
  board project, which builds this crate for a Cortex-M0, agreed on
  the condition that with the feature off nothing changes for it.
  The state is opaque (`engine::state::EngineState`, and
  `engine::furuno::state`'s), its fields private: `Engine::state`
  takes it and `Engine::restore` makes an engine of it, given the
  identity and options `Engine::new` was given.  Identities are
  `'static` and not in the state; it holds a fingerprint of the
  identity made with and of `Options::eight_on_ea`'s (model, `@@Gj`,
  receiver ID), which of the two the engine is now, and the other
  options, and a restore refuses a state of another engine.  What the
  types do not guarantee (channels, partial frames, lengths, the
  answers waiting, values only a command's range keeps in bounds) is
  checked on restore: a bad state is a `StateError`, never a later
  panic.  `STATE_VERSION` is bumped for a change of shape or of
  meaning; another version is refused, with no migration, as a saved
  state is a cache.  A populated state's encoding is kept per engine
  and version (`tests/vectors/state/`) and never written over, so a
  change of shape without a bump fails.  The shared CI workflow tests
  default features alone, so `make check-engine-state` runs these,
  in a job of its own.  Not chosen: a hand-written encoding, which
  drifts as fields are added, and replaying a run's recorded inputs,
  whose log grows with the run.
- **The model's fields are held to what the images read.**
  `docs/firmware/gps-fields.tsv` has a row for every field of every
  message the model speaks, with the manual page, the images that read
  it or set it, what they use it for and where the model gets it.  The
  readers are measured, each image's own decoders run on the CPU on a
  message with the reads of its bytes noted, not read off the C, and
  the setters are every path by which an image sends its engine a
  command (`tools/firmware/gps_paths.py`; `docs/firmware/gps.md`,
  "Every path to a setting", decided 2026-11-16): its scripts and
  lists, the requests its sequences and monitors post, its SCPI
  descriptors' and its console words', each as the GPS task takes it,
  read from the ROM of every image with a message table and both
  Furuno images, in a table the check holds.  The use, decided
  2026-11-14, is what the work list goes by: a field counts as a gap
  only where an image uses it for control or reports it, not where it
  is only copied out, kept or shown by a console word.  Where a field
  is stored and which functions read it there are measured and
  scanned; what each function does with it is read off the rewritten
  C by hand, in `docs/firmware/gps-field-uses.tsv`, which the check
  holds complete but cannot hold right.
  The Z3815A's sentences have rows too (decided 2026-11-16), by field
  rather than byte, measured the same way: the image's own decoders,
  from its sentence table, run on the CPU on a second of the Furuno
  model's sentences, and the second run again with each field changed
  to find its stores, which the commits copy into the 58503A's records
  the scan then follows (`docs/firmware/gps.md`, "The fields").
  A field is a row and a row is whole bytes, but for the receiver
  status of `@@Ba` and `@@Ea`, split by bit the same day: the
  images use its 3D fix bit and only print the rest, and one row put
  the bit the model leaves zero on the work list.  No other byte is
  split.
  `make check-gps-fields` fails when the table and
  the images part, and the crate's tests hold its rows to the table of
  lengths.  The rule it serves: every message the model speaks is
  implemented fully, per the manual, and whatever fills a `Record`
  supplies at least the fields the images read, from real data, a field
  it cannot fill going out as the manual's unknown value, else zero;
  exceptions are the owner's.  A provider declares the fields it fills
  and the settings it acts on (`record::field`: `RecordField`,
  `FieldSet`, `Declaration`), and its tests hold the declaration to
  `IMAGE_USES`, which the check writes from the table's used rows, to
  `docs/firmware/gps-field-exceptions.tsv`, the owner's alone to add
  to, and to what a fill really changes.  Both providers here fill
  all the images use but the satellites Time RAIM isolated, which the
  Z3815A's status screen shows from `rrm` and for which the owner
  granted each a row (2026-11-16): the self-test as a pass, the almanac
  (the u-blox crate's from `RXM-SFRBX`), and
  the Time RAIM result from the fake receiver's sky and from a
  u-blox receiver's `TIM-TP`.  The u-blox crate fills of that result only
  the ability: it reports the solution as unknown, `TIM-TP` giving no
  RAIM result or alarm, and the owner granted it a row for the
  solution too (2026-11-16).  A solution of unknown is taken as none
  when a fill is seen (`RecordField::differs`), as the satellites
  isolated are when no RAIM status is given, so a status with the
  solution unknown does not count as filling it.  Every field of a response
  is now the record's, the model's state or the manual's value for not
  known, a channel's URA of 63 the one such value; `RECORD_BYTES_MAX`
  went from 640 to 704 for it.  A command is one of three classes, the
  table's acts column: the engine acts, its effect being on the bytes
  the engine builds; the holder acts, the value being in
  `Engine::settings()` with a change event; or a gap.  No command an
  image sets is a gap, and the check lists any that becomes one
  (`docs/firmware/gps.md`, "The fields").  A provider declares the
  settings it acts on beside the fields it fills.  `IMAGE_SETS` is
  the settings some image's path sets, those the engine is given as
  well as those it holds, and `IMAGE_HOLDS` those of them a holder
  acts on; a provider's test holds that each of `IMAGE_HOLDS` is one
  it acts on or has a row of `docs/firmware/gps-setting-exceptions.tsv`,
  the owner's to grant, and that no row is for a setting it acts on
  or one not of `IMAGE_HOLDS`.  It may act on more than the images
  set: only a row can be needless.
  The fake receiver acts on position hold and the position to hold,
  and both it and the u-blox crate on the mask angle and the satellites to
  ignore, decided 2026-11-16 in place of rows for them: a record they
  make leaves out of its fix, marking them not used, the satellites
  below the mask and those ignored (`Settings::leave_out`), as a
  receiver set so would, the u-blox crate on its own records without
  configuring its receiver.  Each has a row for the rest, Time RAIM's
  algorithm and alarm limit among them: the fake receiver gives one
  Time RAIM result and checks no time solution, and the u-blox crate reports
  its receiver's own.  The pulse settings, the cable delay, the pulse
  offset and the 1PPS control mode (`PULSE_SETTINGS`), change only the
  1 PPS (VP pp. 66, 68 and 102), and a record carries no pulse:
  whoever makes the pulse acts on them, decided 2026-11-16, and gates
  it by the model's rule: `Engine::pulsing` (and the Furuno model's)
  says whether the control mode has the pulse on, as the Time RAIM
  message or `tps` reports it, and `Engine::tracking` whether the
  Oncore tracks a satellite, so a pulse maker does not copy the rule.  A
  `Declaration` says whether its provider makes the pulse
  (`makes_pulse`); one that does is held to them, one that does not to
  none of them, with no row for them, a row for one being needless.
  Neither the fake receiver nor the u-blox crate makes one, so their
  rows for the pulse offset and the control mode went.  Where the holder puts
  out a receiver's pulse, the receiver makes it and the holder shifts
  it; where a pulse is timed from records, what times it acts.
- **A record carries the receiver's mode** (`Record::receiver_mode`:
  navigating, holding or unknown), apart from its fix, decided
  2026-11-17: a receiver's fix goes to none when reception drops while
  its position hold does not, so a mode read from a time-only fix would
  seem to release the hold with every loss of the sky, and a recording
  need carry no time-only fix at all.  The u-blox crate takes it from
  `NAV-PVT`'s `fixType`, holding at 5 and navigating at 2 to 4, and
  keeps it through the epochs with no fix; the fake receiver's is the
  one the engine's settings give, as its fix is.
- **Position hold is reported by whether the source commands its
  receiver** (owner, 2026-11-18), in both models, by a switch set when
  the engine is made (`ReceiverControl`: an Oncore's
  `Options::receiver`, a GT-74's `with_receiver`), off by default.  A
  setting's answer is always the image's command, which the images
  check.  From a source whose receiver is not commanded (gpsd listened
  to, a recording, the fake receiver) the status (the Oncore's
  receiver status, DOP and Time RAIM ability, the GT-74's `tps` mode,
  fix, 1 PPS and Time RAIM) holds as the settings do, at the position
  commanded, and the record's mode decides nothing.  From one whose
  receiver is commanded, its owner passing the image's commands on to
  the receiver, the status holds if and only if the record's receiver
  does, one not known navigating, at the record's position: a hold is
  shown only once the receiver takes it, and `@@At` 0, `@@Cf`,
  `set,Z` 1 or `clr` 1 putting it off only once the receiver
  navigates.  The feed turns it on for no source it has: gpsd is only
  listened to.  Showing a commanded source's command instead would show
  the image a hold its receiver had not taken.
- **Settings change what the model sends only as far as the recorded
  exchanges allow.**  Highest-in-the-sky selection (`@@Ah` 2, and a
  UT Plus's only selection, which has no `@@Ah` and "will attempt to
  track the eight satellites that are highest in the sky", UT p. 6.18;
  its `satellite_select` reads so; its mask angle starts at 0, UT
  p. 6.21, where a VP's starts at 10, at power-up and after `@@Cf`
  both, fixed 2026-11-16 from 10 for every model), the
  automatic switch to altitude hold above `@@Al`'s PDOP, `@@Bb` sent on
  change (compared only at the model's satellite alert computation,
  every six seconds: the middle of an M12+'s "approximately once every
  5-7 seconds", M12+ p. 105, and in step with a capture of a real VP,
  where a comparison each second sent it each second, a record's
  Doppler changing each second; a poll answers that computation's
  result too, "the most current satellite alert computation", VP
  pp. 74 and 75, and before the first, what is visible now), and the receiver status bits for poor geometry, a
  differential fix, too few visible and no almanac are the manual's.
  So is the number visible in a position status, which is not
  `@@Bb`'s: the record's satellites at or above ten degrees on a VP
  (VP p. 70) and at or above the horizon on a UT Plus (UT p. 6.18),
  whatever `@@Ag`'s mask, and none without an almanac; too few visible is fewer
  than three of that number.  The number tracked counts only the
  channels at mode 5, message sync detect, or above, the line the
  manual draws between a channel not used for a fix ("mode 4 or
  lower") and one used ("modes 5 through 8", VP pp. 72 and 84), and a
  real VP's count agreed in a capture; a channel holds its satellite
  from mode 0 all the same.  The 2D or 3D fix, what Time RAIM can do
  and the 1 PPS in its tracking mode go by that count.  `@@Bb` lists the record's
  satellites at or above `@@Ag`'s mask on a VP and at or above the
  horizon on a UT Plus (UT p. 6.23), never one below the horizon.  For
  the VP that is tests of a real eight-channel VP: with the mask at 10
  or 20 degrees the lowest listed was at 21, with it at 0, satellites
  at 0, 6 and 8 degrees were listed, and one exactly at the mask was
  listed; the six-channel VP is untested and given the same rule.
  The same test kept a satellite exactly at the mask on a channel and
  tracked it, where VP p. 27 has a VP track those "greater than the
  satellite mask angle".  The test wins: a VP reports elevations in
  whole degrees, so one reported at the mask may be above it by a
  fraction, and what the wire shows is at or above.  So the model
  tracks, lists and counts visible every satellite at or above the
  mask in question, one rule (`reaches_mask`).  It lists them in the order of
  their IDs: the manual gives no order,
  and the images bisect the one they keep on the ID (`satellite_find`,
  `screen.c`).
  Manual selection (`@@Ah` 1 with `@@Ai`) and manual altitude hold
  (`@@Av` 1 at `@@Au`'s height) are how a receiver tracks and fixes,
  which is the record's to show: the model keeps them, answers with
  them and tells its holder, and tracks and fixes as the record says.
- **The model says what it was set to, and acts only on what it
  sends.**  A tool that stands in for an engine in front of a real GPS
  module has to set that module as the receiver set the model, and
  should not decode the Oncore commands a second time to do it.  So
  `Engine::settings` gives the settings such a tool needs as types:
  the mask angle, position hold and its position, altitude hold and
  its height, the time base, the 1 PPS's cable delay, offset and
  mode, Time RAIM's algorithm and alarm limit, the application type, the latitude, longitude and height
  `@@Ad`, `@@Ae` and `@@Af` last gave, which the model reports until
  the record has a position (VP pp. 17 and 25), and since the
  commands were sorted, everything else a command sets that is not
  the model's to do: satellite selection and the satellites assigned
  by hand, the xDOP hysteresis and HDOP threshold, almanac update,
  the atmospheric corrections, the fix algorithm, the epoch offset,
  the correction thresholds and the port's format.  The kind of DOP
  `@@Aj` asks for is there too, though the model does all the command
  asks, sending a table of another kind as none: whatever makes a
  record's xDOP table has to know which kind to make.  So is the list
  of satellites `@@Am` says to ignore, which the model leaves off its
  channels and marks removed itself: whatever chooses the satellites
  a record is made from may leave them out.  Both are of
  `IMAGE_SETS`, the images setting them, and neither of
  `IMAGE_HOLDS`: no provider is held to either.  `@@Ci` 1 and 2
  are held and told like the rest and change nothing in the model,
  which speaks neither NMEA nor Loran and goes on in binary; an
  earlier revision had it fall silent, which took a call of its
  holder's to undo and gave nothing a holder could not do with the
  event.  A VP model has two clocks, as two tests of a real VP
  (software 8.8, no antenna) showed.  One, which `@@Aa` and `@@Ac`
  answer with and set, always counts a second each second, or is the
  record's time when it has one.  The other is the position status's
  date and time (`@@Ea`/`@@Ba`, VP p. 71), and Time RAIM's next pulse
  a second after it.  Fixing, it is the first, record's time or not:
  with no satellites the VP's `@@Ea` counted in step with its `@@Aa`.
  Idle, it stands at the time the VP went idle, by `@@Cf` (VP p. 118),
  `@@Cg` 0 or a self-test, its date kept, while the first counts on;
  `@@Ac` sets both to 12:00:00 on the date (VP p. 13) and `@@Aa` the
  time of both (VP p. 5), and it stands at what they set.  That
  `@@Cg` 0 and a self-test leave it standing as `@@Cf` does is
  untested.  It stands through a record's time too, from the first
  call on: an idle model given a timed record is its holder's doing,
  a real idle VP tracking nothing, and the label the record's offset
  of GPS time from UTC then puts on the standing time is not
  measured.  A VP
  cleared with no backup power comes up idle at 1997-01-01 12:00:00
  and stands there; VP p. 5 gives the 12:00:00 and p. 13 leaves the
  date to the firmware.  The counting clock's value before `@@Aa` or
  `@@Ac` sets it was out of range on the VP tested (hour 64, year
  2054); the model starts it at the power-up time instead.  In that
  first test, with the counting clock out of range, `@@Cf` took the
  status time from 2026-01-01 12:00:44 to 12:00:00 of the same day:
  a VP may fall back to 12:00:00 on January 1 of the year it has
  when its clock is not valid.  The model, whose clock is always
  valid, does not.  Both clocks are read with GPS less UTC as zero
  until a record gives the offset, the almanac that carries it being
  dropped with the clock, so `@@Aw`'s GPS time and UTC read alike.  A
  UT Plus model is always fixing, so has in effect the one clock, at
  12:00:00 on the day GPS time starts, running, until a capture of
  one says otherwise; its `@@Ac` keeps the time of day.  `@@Aa` and
  `@@Ac` move the model's clocks only while the record tells no
  time, as an Oncore tracking a satellite ignores them (VP pp. 5 and
  13); a command never overrides a record's time.
  `Engine::receive` returns what its commands did: a reset,
  which is `@@Cf` (VP pp. 116 and 117), and the settings that
  changed, a command that gives a setting the value it has changing
  none.  They are returned, not called back, so the model holds no
  closure and needs no allocator; a caller that wants neither drops
  them, and every byte the model sends is as it was.  The events of
  one call are one reset and one set of settings, not a list in
  order, which a caller that takes the reset first and then reads
  each setting named gets right whatever the order was.  The cost is
  the settings read before and after each command, and a caller of
  `receive` that needed it to return nothing no longer builds.
- **A VP's identity text is made up; a UT Plus's is a published one**,
  a `@@Cj` answer posted whole in a public bug report and matched in
  form by another on the time-nuts list, both cited where the text is.
  A second UT Plus identity, of a firmware late enough to be sent
  `@@Gj`, is made up.
- **One record of a second, whatever the engine** (`record`): the
  time, the leap second, the fix, the sky, the almanac and the antenna,
  naming no message.  A field is in it only if a message some image
  decodes carries it, and it is held in the integer unit that message
  sends (`units`), so nothing needs floating point.  It holds twelve
  satellites, the slots of `@@Bb` and what three `GSV` sentences carry;
  more in view are dropped lowest first.  Its size is bounded by a
  constant a compile-time assertion checks on every target, and it is
  built in a `static` and filled in place, never passed by value.
- **Time is a count of GPS seconds** (`time`) with no rollover and no
  leap seconds; a week number, a time of week, a UTC date and 23:59:60
  are derived from it where a message is written, with the offset and
  the leap second the record carries.  All of it is `const`.  The count
  is signed: a clock set behind UTC reads a date before the start of
  GPS time in the hours after it, where an engine with no time starts,
  and the difference of two times is as often negative as not.  Its
  number, the UTC count's, a week's and a time of week's are private:
  a time is made from a date, a week and time of week or a typed count
  of seconds, and two times differ by a length of time, so a GPS second
  is not taken for a UTC one nor a time for a length.  The operators
  stop at the count's ends, where the `checked_` functions say `None`.
- **A source gives each second's record, and the tool's clock drives
  it** (`source`).  A tool that stands in for an engine asks its source
  for the record of the tick it has reached; no source keeps a clock,
  and none carries a pulse: the 1 PPS is the tool's own.  A fixed sky
  and a scenario, a table of changes to one that can insert a leap
  second, are worked out from the tick alone, so any second can be
  asked for in any order.  A replay reads a recording through an
  assembler, there being no recording format among what the receivers
  use: the caller's own, or `smartclock-gps-ublox`'s for a u-blox
  receiver's output (below).  Wrappers relabel a source's time, announce a
  leap second or silence it for a while, and nest by value.  The sky
  the engine's recorded exchanges are under is the crate's
  (`source::fake_receiver`), not the test's, so a tool can put an engine
  under the same provider, held to the same declaration and the same
  rows of the exceptions tables, which name it `fake receiver`; the position in Earth-centered
  coordinates stays its holder's to work out.
- **A u-blox receiver is a source, in crates of its own**
  (`ublox-ubx` and `smartclock-gps-ublox`).  The `SmartClock`s never speak UBX: no
  image sends or decodes it, so it is not in `smartclock-gps`, which
  stays the receivers' formats and the types they share.  It is there
  because a bench's real sky comes from such a receiver, live or
  recorded, and they make that receiver's messages into
  `smartclock-gps` records under the record's rules on time.  Crates
  rather than a feature, so the line between what the receivers use
  and what feeds them is a crate's edge, and no build of the core
  carries them.  They are two (owner, 2026-11-18): `ublox-ubx`, a
  codec alone (framing both ways, the decoders, the encoders of the
  configuration messages, their units and enums, ACK),
  a general UBX crate in a repository of its own (below); and
  `smartclock-gps-ublox`, which maps its messages to records: a trait
  per message type in `record`, and a public `const fn` for a value a
  caller maps too, a satellite's health (`satellite_health`), and the assembler, using the core's
  time arithmetic.  The thin crate re-exports nothing, so a caller
  takes the codec's types from the codec.  Both are `no_std` without
  allocation too, and `make check-no-std` builds them for the same
  targets.  The layouts are those of u-blox's protocol
  specification UBX-13003221 R28, cited by section and page, of which
  `third_party/` has no copy.  It is integer only, as the core is.
  The assembler reads the receiver's navigation solution, and of the
  satellites' own data only the almanac's pages, from `RXM-SFRBX`
  when the receiver sends it (owner, 2026-11-16): without an almanac
  the engine reports none visible and a bad almanac.  It gathers them
  across epochs in fixed state, and a record has the almanac once
  subframe 5, page 25 has given its time and week, holding the
  satellites whose page is of that time.  A page 25 of a later time
  or week drops the pages gathered before it, so one upload's pages
  are never put with another's that has the same time: a page carries
  no week of its own.  One of an earlier time or week, from a
  satellite not yet changed over to the new upload, is ignored, so
  the almanac does not come and go through a changeover.  The crate decodes the rest
  of that data for a caller that wants it (below).
  - *A lost `NAV-SAT` does not empty the sky.*  gpsd's raw output of
    a NEO-M8T on USB now and then has an epoch without its `NAV-SAT`:
    captured with each packet's arrival timed (2026-11-16 and -17),
    the message is missing whole, not late or out of order, with every
    `iTOW` in order, the rest of the epoch and its `NAV-EOE` there and
    no frame damaged.  Other messages of an epoch go missing so too,
    `NAV-POSECEF`, `NAV-DOP` and `NAV-VELECEF`, `NAV-SAT`, the longest,
    most often.  So it was lost before gpsd passed it on, by the
    receiver or by gpsd; the stream cannot tell which, and finding out
    would mean polling the receiver.  The record of that epoch had no
    satellites: the engine
    sent `@@Ba` with none tracked and `@@Bn` with Time RAIM unable for
    that second, and a `SmartClock` went into holdover.  An epoch with
    a fix and no `NAV-SAT` of its own now has the last one's
    satellites, if that came no more than three seconds of `iTOW`
    before it (`SKY_CARRIED`): a short run of lost messages is ridden
    out, over which a satellite moves less than a tenth of a degree,
    and a longer loss is a stream that no longer carries the sky,
    which the record then says.  Time RAIM needs nothing of the kind:
    it is `TIM-TP`'s, kept from the last one already.
  - *A time-only fix has no DOPs* (owner, 2026-11-16).  A timing
    receiver in position hold gives `NAV-DOP`'s `pDOP`, `hDOP` and `vDOP`
    as 9999, placeholders for a position it does not solve for; passed
    on, they made the engine report a 2D fix of poor geometry, and a
    `SmartClock` that surveys its position (58503B, Z3816A) never
    locked.  With no DOPs the engine gives the 3D fix with a DOP of 0,
    and `@@Bk`/`@@Ek` give every DOP as 0, `gDOP` and `tDOP` too.
  - *One UBX codec, shared.*  A microcontroller board with a u-blox
    module (a Cortex-M0, little RAM, small stack frames) reads its
    module with `ublox-ubx`'s framing and decoders rather than a parser
    of its own, and hosts read recordings with the same code.  So the
    decoders are complete, not cut to what a record holds: every field
    of each message, in the message's own units, with the record's
    view of a field a trait method of `smartclock-gps-ublox`'s
    `record`.
  - *The codec comes from gps-wire.*  It was `smartclock-ubx` here, and
    is `ublox-ubx` in <https://github.com/charlieh0tel/gps-wire> since
    that repository's v0.2.0, so a program that speaks UBX need not
    take this repository to have it, and there is still one copy.  The
    workspace's `Cargo.toml` names it once, with `gps-types`, whose
    units and `NoRoom` are in its interface: both from crates.io, where
    they are from v0.2.2 on.  Cargo takes the same crate from a git tag
    for a different one, whose types do not mix with these, so a program
    that uses these crates beside `smartclock-gps` takes them from
    crates.io too.  The record and its units stay `smartclock-gps`'s,
    and `smartclock-gps-ublox` converts between the two crates' units
    where they share a name.
  - *The crate frames both ways* (owner, 2026-11-19: the shared crate
    does all UBX framing and unframing).  It encodes the messages a
    caller sends to set a receiver up, `CFG-PRT` (a UART's), `CFG-TP5`
    (version 1), `CFG-MSG` (the current port's), `CFG-ANT`, `CFG-RATE`,
    `CFG-RXM`, `CFG-GNSS`, `CFG-NAV5`, `CFG-NAVX5` (version 2),
    `CFG-TMODE2`, `CFG-DAT` (a user datum), `CFG-CFG` (with its device
    mask) and `MGA-INI-POS_LLH`: each a const-constructible struct of
    its fields whose `Encode` trait writes the whole frame into the
    caller's slice, with no allocation, so a caller can be generic over
    them; the trait alone carries `encode`, with no inherent copy, as a
    caller imports it.  Each payload's length is public, to size a
    buffer.  Beside them are polls, a frame's class
    and ID read back to match the receiver's acknowledgment to it, and
    the answers to the polls of `CFG-TMODE2` and `CFG-TP5` decoded into
    the same structs.  Which values are sent, and when, stays the
    caller's: an encoder writes the fields it holds, so policy, such as
    which datum an altitude is of or what one message carries over from
    another, is not in it.  A bit field is kept as its bits, with its
    named bits as constants, so a caller that moves its own frames to
    the encoders sends the same bytes, a reserved bit it sets
    included; tests hold the encoders to such frames, byte for byte.
  - *Floating point is kept as bits.*  `RXM-RAWX` gives its
    measurements as `R4` and `R8`; they are decoded to their bits and
    the caller converts.  A Cortex-M0 has no floating-point unit, and
    nothing here needs the numbers.
  - *Exact lengths.*  A message of a header and blocks is decoded only
    when its own count of blocks (`numSvs`, `numMeas`, `numWords`) is
    the count its length gives; the deframer's length check alone lets
    any whole number of blocks through.
  - *A payload decodes without its frame.*  `Message::parse_payload`
    takes an ID and a payload, for a caller that already has them,
    such as a tool rewriting a recording; `Message::parse` is it on a
    frame's, so both make the same checks.
  - *Long messages are streamed, a block at a time, on request.*  A
    board with little RAM cannot buffer `NAV-SAT` and `RXM-RAWX`,
    which grow by 12 and 32 bytes a satellite.  A `Streamer` is the
    deframer's own state machine in a second mode: for those two
    messages it lends the header, then each block, as each completes,
    from a buffer of the longest part (a compile-time assertion holds
    its size to that), and ends with the checksum's verdict; everything
    else comes whole.  A callback or visitor was the other way, and was
    passed over: it would invert the deframer's pull interface (bytes
    in, an event out, the caller's loop in charge), lend nothing a
    caller could not already have, and need the decoders' types in the
    framing.  The cost is that a part comes before its checksum, so a
    caller stages what it decodes and keeps it only at the end.  A
    streamed length need not fit the buffer, so it is held to what the
    header's one-byte count can give (255 blocks), and the header's
    count to the length's, the message dropped at its header if they
    differ: a damaged length is not followed for up to 64 KB.  The
    whole-frame `Deframer` and the `Assembler` on it stay for hosts.
  - *Later, perhaps:* the decoders could let the provider fill a
    record's URA (subframe 1), velocity
    along each axis and magnetic variation (`NAV-PVT`) and Doppler
    (`RXM-RAWX`, from floating point); none is wired yet.
  - *A GPS satellite's navigation data is decoded here too*
    (`subframe`; owner, 2026-11-13: UBX decode and navigation data
    decode live here as one `no_std` source shared by board and host).
    `RXM-SFRBX` gives a GPS L1 C/A subframe's ten words with parity
    checked and inversion undone by the receiver, so the decoder reads
    the data bits as they are.  Only L1 C/A's are taken: a message
    whose `sigId` names another signal, as from a receiver that tracks
    L2C, is not an LNAV subframe.  It decodes subframes 1 to 3 (clock,
    health, ephemeris) and the pages of 4 and 5 a timing receiver
    uses: each satellite's almanac, the almanac's time, week and
    health, each satellite's configuration, and the ionosphere and
    UTC page with its leap second; any other page comes back by its
    SV ID.  A field is its broadcast integer in a `Scaled<T, U,
    SCALE>`, whose type carries the power of two and the unit
    (IS-GPS-200N, Tables 20-I, 20-III, 20-VI, 20-IX and 20-X), so no
    floating point is needed and none mixed up.
  - *A length is not followed on its own word.*  A UBX frame says its
    own length, up to 65535 bytes, and the checksum that would vouch
    for it comes after them.  A message the crate decodes must have
    its documented length, or for a configuration message a poll
    request's, of no more blocks than its header's count
    can give, and any other must fit the buffer, or the
    frame is dropped at its header and the next start looked for from
    there.
  - *An epoch is the messages of one `iTOW`*, ended by `NAV-EOE` or,
    failing that, by a navigation message of another `iTOW`; nothing
    of one is put with another's.  The assembler builds the epoch in
    its own state and writes the caller's record only when it ends, so
    a record is never seen half made.
  - *Time only from a fix:* `NAV-TIMEGPS`'s week and time of week are
    taken only in an epoch whose `NAV-PVT` says the fix is good, the
    receiver otherwise giving a plausible time from its own clock.  A
    receiver that resolves the broadcast week 1024 off can be given a
    week to resolve near.
  - *The leap second is placed by its date, checked by its countdown*
    (`NAV-TIMELS`), with the week read modulo 256 so that a week given
    in full or cut short lands the same, at a week's end as on any
    other day.  Once announced it is remembered, and the record's
    offset steps in the leap second itself whichever second the
    receiver steps its own count in, which the specification does not
    say.  A receiver without `NAV-TIMELS` gives the offset alone, from
    `NAV-TIMEGPS`.
  - *The time pulse's quantization error is decoded and not used.*
    The specification gives `TIM-TP`'s `qErr` no sign convention and
    does not say what multiple of sigma `tAcc` is, so a record's timing
    block is left empty until one is measured or sourced.
- **A host feed runs the engine in front of a real instrument**
  (`smartclock-gps-feed`, decided 2026-11-15): the first step of a test
  matrix of every image, engine configuration and GPS source.  It
  speaks Oncore binary, or the GT-74's NMEA with its `$PFEC` sentences
  (`engine::furuno`, added 2026-11-16), to a `SmartClock`'s engine
  port, over TCP to a serial-to-TCP bridge, as a TCP server, or on a
  serial port at 9600 8N1, one connection at a time, made again after
  a wait that doubles to 30 s.  9600 8N1 is both families' line: the
  Oncore's (TRM0003 table 3.7) and the one the Z3815A 4010's
  `duart_init` (`0x2e00c`) sets on its engine's DUART channel.  The
  loop steps either family through one enum in the feed; a GT-74
  counts whole seconds and has nothing that waits, so it takes no
  milliseconds and is not polled between seconds.  The Oncore-only
  options are refused with a GT-74, each saying why: `--eight-on-ea`
  (it has no `@@Ea`), `--saved` (the one configuration is a 58503A's,
  whose engine is an Oncore) and `--deaf` (the model has no deaf
  mode).  The engine runs on while no instrument is connected, as an
  engine powered with its cable out would, and its frames are dropped,
  and left out of the wire log, which has only what went.
  Its providers are gpsd's raw output of a u-blox receiver (asked for
  with `?WATCH` and `"raw":2`, a request to gpsd alone; nothing is sent
  to the receiver), a UBX recording, read whole and played an epoch a
  second, and the vectors' fake receiver, fixed or with a leap second,
  inside the wrappers that relabel time and announce a leap second.
  gpsd's output is of the one device a `"device"` names, given after
  the address (`gpsd:HOST[:PORT]/dev/ttyACM0`), or else of every
  device gpsd has, merged into one assembler, which is then to be one
  receiver: two would have their messages of the same time of week
  made into one record.  gpsd is connected to as the instrument is,
  each address tried for 5 s and probed when idle, and connected to
  again when it sends nothing for 10 s.  A UBX frame the assembler
  discards, damaged or too long, and an epoch with a fix and no
  `NAV-SAT` (`Assembler::lost_skies`), are reported after the read
  they came in, with the count on the connection, so a message lost on
  the way, which would otherwise show only as a record short of it,
  shows in the feed's log.  gpsd passes on only the packets it read
  whole, so a message lost between the receiver and gpsd shows as the
  second, never the first.  It is
  always paced to real time (`Driver::Paced`): a live source admits no
  other driver, and free running is not wanted yet.  A second starts
  on each whole second of the host's clock, and half a second in for
  gpsd, whose epoch arrives after the second it is of, and for a GT-74
  whatever the provider: a GT-8031 starts a second's sentences 500 ms
  after a pulse, and they are of the second the next pulse marks
  (`engine::furuno::SENTENCES_AFTER_PULSE`, added 2026-11-17), so the
  feed gives a GT-74 the record it takes with its time a second on.  That half
  second is checked, not assumed: each record from gpsd is held, by its
  own time and offset, to the host second it is taken in, and one
  behind it, an epoch closed later than half a second in (a slow line,
  or a receiver without `NAV-EOE`, whose epoch the next one's first
  message closes), is reported when the lag changes and counted, where
  `Latest::slip`, measuring one record against the one before, sees a
  lag the same each second as none.  The clock is
  read once for the first tick, and a made-up sky without a fake start
  starts at that second, so each of its seconds is the one its frames
  go out in.  The host's
  clock is read against the monotonic one, so the two things that make
  a second late are told apart: a step of the clock, either way,
  restarts the count from the next whole second rather than bursting
  seconds or waiting a step back out, and a loop held up with the
  clock unstepped skips the seconds it missed, unstepped, so a made-up
  sky's time stays the clock's.  The 1 PPS is
  not carried: the instrument's comes from elsewhere, or not at all.
  Plain threads, not tokio: one loop owns the engine and the link with
  a read timeout up to the next second, and gpsd's reader is a second
  thread delivering into the `Latest` under a mutex; an async runtime
  would buy nothing for one connection each way.  A connection to the
  instrument, or a serial port, is made on a thread of its own, a name
  looked up and each address tried for 5 s, and handed to the loop
  once made, so no connect holds the seconds up.  A write waits at
  most 500 ms for room, on TCP and on the serial port alike, and a
  peer that has stopped reading is dropped when it runs out.  A TCP
  connection, made or taken, carries keepalive probes (`socket2`: idle
  10 s, then every 5 s, dropped after 3 unanswered) and, on Linux, a
  30 s limit on data unacknowledged, so a peer gone without a word, as
  a bridge powered off, is dropped within half a minute and a listener
  takes the next connection rather than refusing it as one held.  Its
  fake receiver is the vectors' provider, so it is held to
  `source::fake_receiver::DECLARATION` and the exceptions tables' rows named `fake receiver` (named `engine vectors`
  until the feed shared the provider, renamed 2026-11-15), and works
  out the Earth-centered position itself, with the same arithmetic as
  the vectors' test.  `jiff` is the workspace's 0.2, not the newest,
  so the lock holds one copy.
- **The emulator runs the same engine** (decided 2026-11-16): one
  engine everywhere.  `smartclock-emu`'s own Oncore model, its framer,
  settings, responses and sky, is gone; the emulator holds
  `smartclock_gps::engine::Engine` on DUART channel A, on the board's
  clock (`Engine::second` each emulated second, its held-back answers
  timed by the board's clock in milliseconds, so a deterministic run
  stays repeatable), with the 1 PPS still the emulator's own: whoever
  makes the pulse acts, so the emulator's acts on the engine's cable
  delay, pulse offset and pulse mode (decided 2026-11-16).  Its
  provider is the scene at the antenna's place and the run's time,
  `scenario::Fixed`, completed as the feed completes it (position
  hold, the Earth-centered position) and unplugged by the
  `antenna-off` control, so it is held to `scene::DECLARATION` and the
  `scene` rows too.  Its engine names map onto identities (`b1121`
  `VP_SIX`, `b4121` `VP_EIGHT`, `b4121-no-time-raim`
  `VP_EIGHT_WITHOUT_TIME_RAIM`, `r5122` `UT_PLUS_2_2`), a board file's
  `answers = false` onto `Options::deaf` and its `saved = "58503a"`
  onto `CONFIGURATION_58503A`, which the Z3817A's board has, in place
  of the emulator's own `status_rate`.  What the emulator's engine
  lacked or did otherwise is the shared engine's to change, not the
  emulator's to add back (docs/emulator.md, "The synthetic GPS
  engine").
- **The emulator's engine is either family** (2026-11-17): the slot
  holds the shared Oncore or the shared GT-74
  (`smartclock_gps::engine::furuno`), behind an enum of families as the
  feed's is, by the same names (`gt-74`, `gt-74-without-time-raim`,
  `gt-74-pulse-early`), a board file's `oncore` or `furuno-gt74` part
  one part with its protocol checked against its engine's.  A GT-74's
  1 PPS goes out as its own `tps` reports it available
  (`furuno::Engine::pulses`), the engine's first-fix gate and control
  mode, not an emulator rule.  An image of a revision whose board
  differs from its model's other images', the Z3805A 1.01.03, picks a
  board file of its own (`Variant`, `boards/z3805a-10103.toml`) by the
  revision string it holds, and is otherwise its model, so the
  model's identity rule stays one model a name; the variant file is
  held to the model's but for its marked lines (docs/emulator.md, "The
  boards").
- **A record takes a leap second once.**  Its UTC offset is the one in
  effect, with a past leap second's step already in it, so a leap
  second announced over another would step it twice.  Where both are
  in tables a `const` function reads -- a scenario's rows, and the sky
  under them -- the scenario is refused when it is built, with a typed
  error, so a `static` of one fails the build.  A wrapper cannot know
  what the source it wraps will say, a recording's least of all, and a
  wrapper that could fail to build could not be the fixed nest a tool
  switches on by configuration; so there the source's own leap second
  is kept, the wrapper's is withheld, and the wrapper counts the
  records for the tool to report.  A scenario's leap second is worked
  out after its other rows, so their order does not matter and the
  offset is always the one for the record's time.  A scenario's time
  step, an engine's clock gone wrong, leaves the leap second where it
  is.  The wrapper that relabels time, a sky moved whole to another
  date, drops the source's leap second, the event and its step, and
  freezes the offset at the one in effect at the fake start, the first
  record's, whether the source announces its steps or, as a receiver
  without `NAV-TIMELS`, gives the count alone.  A fake start given in
  UTC, as the feed's is, is the GPS second that UTC second is under
  that frozen offset, and under an assumed one until the source has
  given one: a recording made under 17 leap seconds starts at the UTC
  second asked for, not one after it.  UTC has
  a leap second only where a day ends, and a real one moved by an
  arbitrary whole number of seconds lands in the middle of a day of
  the UTC the new time reads.  A leap second under a fake time is one
  scheduled in that time, by the announcing wrapper around the
  relabeling one; one inside it is the source's, and is dropped and
  counted for the tool to report.
- **A source that follows real time is refused where real time is not
  kept.**  Each source says how it takes ticks -- any, ascending only,
  or not at all, giving whatever it heard last -- and `admit` refuses
  the pairs that cannot work, before the first tick and in words fixed
  by test: a live source under a driver that runs fast, one resuming
  saved state, or one with no network or serial port, as in a browser;
  and a forward-only stream asked to resume.
- **The live source stamps each record with the tick it arrived in**,
  which whoever delivers it passes in, so the two things a driver must
  watch such a source for are measured in the crate and not in each
  driver: how long ago the newest record arrived, and how far its time
  moved against the ticks since the one before, which is other than
  zero when the source's time jumped or records were lost.  It has no
  lock and no atomics, a Cortex-M0 having no compare-and-swap to build
  one from: where delivery can interrupt the driver, the caller puts
  each call in a critical section.
- **Sources do not allocate either.**  Each is built by `const`
  functions and borrows its tables, so a nest of them is one `static`
  with its tables in flash, and each fills the caller's record rather
  than return one.  Only the live source holds records of its own, two,
  so that a record half filled is never read.
- **One crate, a module a format**, not a crate a format: the formats
  share a pattern and little else, and another engine's is another
  module.
- **A deframer follows the firmware's own framer** wherever the manual
  leaves the choice open -- where to pick a stream up after a bad
  frame, what a sentence may hold -- since what the firmware would
  refuse is not worth accepting.  Each module's documentation says
  which rule comes from where, and where it departs.
- **`thiserror`, without its default features, is the one
  dependency**: it needs neither `std` nor an allocator, and the
  other library crates write their errors with it.

## Next

- **Compacting old logs**, perhaps into Parquet.  The logs grow without
  bound.
- **The interpolator's trims in the emulator**, medium priority.  The
  board files (`z3805a.toml`, `z3805a-10103.toml`, and the other 10 MHz
  models' after them) wire the hex DAC's `R4Out` to the interpolator's
  `trim_low` and `R3Out` to `trim_high`, and `smartclock-interpolator`
  reads each trim as a code over the DAC's span, `trim_vss` to
  `trim_vdd`.  The Z3805A's board wires the MC144110's buffered
  outputs instead: Q3 Out to U36's REF+ through 562 Ω and Q4 Out to
  REF- through 2.15 kΩ, each onto a fixed divider from U36's supply
  (`docs/hardware-investigations.md`, item 28).  Bring the model in
  line.
- **Bench work:** the open items in `docs/hardware-investigations.md`,
  first among them the buzz-out.  Left of item 19: where U32 pin 84
  goes.
- **The health monitor's oven-current cadence:** 0.78 s per the
  rewritten C (`docs/firmware/health-monitor.md`, "When it runs";
  `docs/records/efc-regression.md`), against two earlier bench
  RAM reads suggesting once per 10 s.  To be read on the bench; not yet
  done.
- **The rewritten C as a whole:** it was written one image at a time,
  so the early images carry early readings.  First an audit, changing
  nothing: one thing under different names, types or enums across the
  images, enums missing from `smartclock.h`, comments citing readings
  since overturned, and FPGA and board findings not yet in the C.
  Then the changes that leave the code generated alone.  The shape of
  the code and of `common/` wait.
- **The docs as a whole:** reference kept apart from history, the
  investigation narrative dropped or moved to a brief appendix; and a
  proposed layout for every `.md` and the Pages site together.
- **A Z3817A's reference in a view:** the daemon logs
  `:DIAGnostic:REFerence:STATus?`, but no view shows it since the
  terminal monitor was dropped: not the browser's status strip, and not
  the exporter, which names each metric it exports.  Its lists leave
  out the predicted visible count, which the bench unit declined on
  every pass, until the reason is known; asked again, it would give
  the browser's not-tracking series.
- **Editing notes from the web view**, through the daemon socket.
  Needs `/api/notes` returning each note's `id`, and edit requests
  keyed by it; `smartclock::http`'s `serve_requests_on` hands a POST's
  body.
- **Tracking log decoder:** a 58503A's `Track lost` and `Track resumed`
  event log entries carry packed channel words
  (`docs/firmware/gps.md`, "Channel mode and signal strength");
  `smartclock-cli` could unpack them when it reads the log.  It needs
  each image's PRN 32 alias (10 in the 58503A 3704, 12 in the later
  images) and must report the alias's PRN as ambiguous, since both
  PRNs now fly.
- **The feed from any receiver gpsd has:** a second gpsd provider for
  `smartclock-gps-feed`, reading gpsd's own JSON reports (`TPV`, `SKY`)
  where today's asks for a u-blox receiver's raw output, so that the
  feed works with any receiver gpsd supports.  The engine keeps its own
  survey and position hold on it, as it has with gpsd now.  To settle:
  which fields each kind of receiver fills in, pairing a `TPV` with its
  `SKY`, leaving out satellites that are not GPS, and what stands in
  for the receiver's own time integrity.  The raw provider stays, as
  the test of the u-blox path against a live receiver.
- **Firmware C:** a firmware routine takes its file's prefix, as the
  hand-written helpers have, when it is renamed for another reason.
  Renaming the rest for the prefix alone was tried on two modules and
  dropped: a prefix is only as right as the routine's file, and the
  files are not yet settled.
- **Firmware C:** The exporter should give an exception entry no
  bridge.  The primary's own writes to ROM's range are not modeled.
- **Emulator:** whether the bench 58503A's B4121 runs at eight
  channels, as the synthetic one does (`docs/emulator.md`, "The
  synthetic GPS engine"); the 58503A's and the
  Z3801A's FPGA design, one bitstream, run as the Z3805A's, checked
  against its own netlist; the Z3815A, which runs slower than real
  time on the LCA model; the LCA model's
  wiring to the board, the Z3817A's (its internal
  1 PPS on P78, a second 1 PPS on P84 and no interval)
  (`docs/emulator/fpga-codegen.md`, "Work left"); the LCA model's
  snapshot (`docs/emulator.md`, "The mc683xx device layer"); a
  snapshot from the panel page; the wait before the 1 PPS when a sync
  field changed from 3 lets the held divider go, a fixed pick in the
  hand-written model where the netlist's follows the prescaler
  (`docs/firmware/z3805a-trace.md`, "The sync field"); and the
  interpolator's reading with the reference bit Low in count mode.
- **The browser demo:** the other models (only the 58503A is wired),
  and Web Serial for a real receiver's stream.
- **The installer in the emulator:** goal, details to be worked out:
  run a dump's own boot code and installer on mc683xx, with the flash
  chips modeled, so that `smartclock-cli flash` programs it over TCP
  and the installer's own code writes the chips.
- **FPGA netlists:** where DL.Y goes; what each trace lists as open
  (`docs/firmware/z3805a-trace.md` and its siblings, "Confidence"),
  among them the other four designs' write maps and pins; all of it on
  a board.
- **The LCA model's small gaps**, left by the model-code audit of
  2026-11-08: `fast_forward_is_the_period_iterated` compares
  fast-forward with itself, not with the clock; no test makes the
  quiet and ignored-output checks load-bearing (`orbit.rs`, `learn.rs`), nor the
  settle margin, `2 * deepest + 2` (`plan.rs`); the model's time, u64
  picoseconds, overflows about 213 days in (`Executed::run_ahead`);
  `Plan::free_running` counts only storage bits; a bus cycle is dated
  from its instruction's start; `Executed::before`'s margin assumes at
  most one sync step a horizon, unwritten; the sync step's effect end
  to end is tested only by ignored tests; and the Z3816A's internal
  1 PPS is reported on the tick before its rise, so it reaches IC1 up
  to a tick early, since the board takes pulses as ticks
  (`Ran::pulse`, `Clock::reaching`).
- **The LCA model's speed:** the Z3816A's run slows sharply past about
  150 s of board time, so its cold lock is not measured
  (`mc683xx/lock.rs`, `expected_cold`) and a cold fast-forward on it
  does not finish in a sitting; the cause has not been looked at.
- **gdb on the emulator:** `smartclock-emu` has no `--gdb`; the
  `mc683xx-gdb` stub would serve one once the run loop hands its stops
  to the caller, the session ending before a power cycle rebuilds the
  board.  Scoped, not started.
- **Port 2's line queries:** the manual lists
  `:SYSTem:COMMunicate:SERial2:BITS?`, `SBITs?` and the like beside
  port 1's (097-59551-02 5-80 to 5-84); the command table carries
  port 1's only.
- **`time_utc` is misnamed:** the snapshot column holds the
  receiver's time as `:PTIMe:TIME?` gives it, local on a zoned unit;
  renaming it needs a migration.
- **`image_diff.py` on the Z3809A prototype:**
  `tools/firmware/image_diff.py` misidentifies two loop stages on its
  image, `startup_pll` and `pll_normal`; the prototype's `build.py`
  (`CORRECTIONS`) puts them right for its own names.

## Open questions

1. **What the firmware leaves open:** `docs/firmware/README.md`, "What
   is not established".

2. **How far the z3801 dialect is confirmed.**  The `firmware` and
   `manual` entries stay unconfirmed until a receiver answers them; all
   but one change settings or clear what they read, which no probe
   sends.  The query left,
   `:PTIMe:GPSystem:POSition:SURVey:PROGress?`, answers only while a
   survey runs.

3. **Managing the receiver's position.**  Not now.  A receiver told
   where it is goes straight to position hold; a survey leaves the
   1 PPS invalid while it runs.  Candidates: a fixed position from the
   configuration, control of survey-on-powerup, starting the receiver's
   survey, a 24-hour survey in the daemon, a position from gpsd.
   Constraints:
   - each is a control command, so needs the opt-in;
   - the position is non-volatile, so a stale value outlives the
     configuration that set it, and holding it means turning off
     survey-on-powerup; whatever asserts a position must be able to
     release it;
   - writing the position, like the antenna delay, forces a holdover
     (`docs/screen-format-strings.md`);
   - heights: the 58503B holds ellipsoid height, the Z380x and 58503A
     MSL by each engine's own geoid, so a position should be carried as
     ellipsoid height and converted with the engine's own separation
     (`docs/firmware/gps.md`, "Requests").

4. **Maybe: a Host allowlist for the web view.**  `smartclock::http`
   checks neither `Host` nor `Origin`, so a DNS-rebinding page could read
   `/api/status` or force screen reads.  Likely shape: `--allow-host
   NAME`, loopback always allowed, a non-loopback bind refused without
   one.  Deferred.

5. **What the Z3815A's "19.8 MHz Fail" alarm watches.**  The 4010
   image names a hardware alarm "19.8 MHz Fail" beside "10 MHz Fail"
   and "19.6608 MHz Fail" (`strings -t x`, `0x34e7a` to `0x34e99`;
   `alarm_hardware_update`, `0x341b8`), and no 19.8 MHz clock appears
   in the FPGA design.  What it watches is not traced, so the FPGA
   docs leave it out until it is.

6. **The emulator's `Runner::step_until` and machine clears.**  It
   reads back a structure a call has just filled, and in some code
   placements that costs memory-ordering machine clears: one release
   build layout in eight ran 0.6 to 0.9% slower.  Parked until after
   mc683xx 0.9.0, released (0.9.4 in use): open to revisit.

## Known defects

Known and unfixed, each because the fix is not yet worth its cost.  The
threat model is a careless operator on a single-operator machine, not
an attacker:

- Socket permissions are the whole of the authorization, and over TCP
  there is none.  On Windows a program that takes `127.0.0.1:9978`
  before the daemon is the daemon to every default client.  A
  connection ends at its first line that is not a request, so a web page
  posting to the port does not have its body answered.
- A client that connects and only reads holds one of the sixteen slots
  while connected; a watcher does exactly that, so it is not refused.
  One that stops reading is cut off once a write has waited
  `client::DEADLINE`.
