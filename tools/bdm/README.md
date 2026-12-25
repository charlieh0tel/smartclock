# Flashing a 58503A, and the EEPROM, over BDM

A routine that programs the 58503A's flash from its own RAM, loaded and
called over the MC68331's background debug mode (BDM), and the host
logic that drives it.  Over BDM each separate memory access is a
host round trip, while a contiguous transfer is fast; so the host
bulk-writes the routine and a sector pair's data into RAM, sets the
registers and calls it, and the routine makes the scattered command
writes and status polls at bus speed and returns to background mode.

It is a tool for someone who knows what they are loading: it writes
exactly the image it is given, judging nothing of its content, the
reset vectors, boot code and installer below `0x10000` included.  What
it refuses is physical, or protects the way back: an image not the
size of the flash, parts that are not the expected ones, a chip-select
decode with a hazard, and any target error.  It never starts the
firmware.

`pod_target.py` adapts it to the
[mc683xx BDM pod](https://github.com/charlieh0tel/mc683xx-bdm).  A bench
trial ran on a 58503A through the pod on 2026-11-22, every step
passing; its steps, what it showed and the adversarial review are in
[`docs/records/bdm-bench-trial.md`](../../docs/records/bdm-bench-trial.md).
The tests touch neither pod nor receiver.

Beside it, the EEPROM tool reads a receiver's EEPROM to a file and
writes it from one, the same way and from the same kind of reset entry
("The EEPROM tool"); it has run only on the model target.

| File | What it is |
| ---- | ---------- |
| `flash_routine.S` | the routine, CPU32 assembly; its interface in its header |
| `build_routine.py` | assembles a routine, or all of them, with the m68k binutils into `target/bdm/`: bytes, symbols (JSON) and listing |
| `target.py` | the target interface the host needs, the one place an adapter is written against |
| `session.py` | what every tool here does from a reset entry: the entry state, the watchdog, chip selects read back, the routine loaded and called |
| `flash_host.py` | the procedure, its refusals and the chip-select hazard check; the command line: `--plan` offline, `--dry-run`, `--identify` and `--write` on a target |
| `board.py` | the board's flash wiring, which the host and the model share |
| `am29f010.py` | the flash model: the parts' command state machine and the board's selects |
| `model_target.py` | the target interface on mc683xx's MC68331, the model wired to its selects |
| `pod_target.py` | the target interface on the mc683xx BDM pod's Python module, `mc683xx_bdm` |
| `trial_image.py` | a bench trial's image: one word changed, the lane sums fixed |
| `test_pod_target.py` | the pod adapter's tests, against a stand-in for the pod's module |
| `test_flash.py` | the routine's, the host's and the command line's tests, on the model target |
| `eeprom_routine.S` | the EEPROM's writer, CPU32 assembly; its interface in its header |
| `eeprom_host.py` | the EEPROM tool: its session, the regions, the backup, the read and the write; the command line: `--read`, `--write`, `--dry-run` |
| `eeprom_board.toml` | the EEPROM tool's model board: flash, RAM and mc683xx's stock AT28C64B on CS9 |
| `board_target.py` | the target interface on that board file, with an optional board time per BDM access |
| `test_eeprom.py` | the EEPROM tool's tests, on that model target |
| `test_eeprom_emulator.py` | the EEPROM tool held to HP's firmware in smartclock-emu ("Against the firmware") |
| `eeprom_command.py` | the EEPROM tool's command line run in-process on a target the caller holds, for the tests |

## Running it

```
make bdm-routine     # every routine: target/bdm/NAME.{bin,json,lst}
make test-bdm        # the pod adapter's tests; assembles the routines, then the tests on the model targets
make test-bdm-emulator  # the EEPROM tool against HP's firmware in smartclock-emu ("Against the firmware")
python3 -I tools/bdm/flash_host.py --plan CURRENT.bin IMAGE.bin
```

The EEPROM tool's command line is under "The EEPROM tool".

`--plan` reads a file of what the flash holds and an image and prints
the sector pairs a run would erase and program, or why it would
refuse.  The routine's size and code are in
`target/bdm/flash_routine.json` and `.lst`.

On a target, every run is one reset entry, and the options say
everything; none defaults to writing:

```
flash_host.py (--pod POD | --model FLASH) --image IMAGE MODE [flags]
```

| Option | Meaning |
| ------ | ------- |
| `--pod POD` | the pod, as `mc683xx_bdm.Pod` names it: `usb`, `usb:SERIAL` |
| `--model FLASH` | the modeled board, its flash holding the file FLASH; needs `mc683xx` (`uv run --with mc683xx==0.9.4`, as `test_flash.py` pins it) |
| `--image IMAGE` | the image to program, which the plan is against |
| `--dry-run` | set-up, the dump and its SHA-256, the plan: no flash command, no code run on the CPU |
| `--identify` | the dry run and the routine's identify: the first code the CPU runs, sending only autoselect and read/reset |
| `--write` | the whole procedure |
| `--any-entry-state` | go on from a reset entry whose SIM is not a fresh reset's, reporting what it read |

Every run on a target, and `--plan`, first reports whether each bank's
lane sums hold, the boot check's (`tools/firmware/lane_sums.py`, over
`0x10000`-`0x3ffff` and `0x40000`-`0x7ffff`), and if one does not, warns
that the image will boot into the installer, not the primary.  It
writes the image all the same.

`--write` first erases the last sector pair it will write, so that a run
stopped part way leaves lane sums that fail and the unit starts in its
installer; one stopped between the banks would otherwise leave half of
each image with good sums, which restarts without end.  It prints each
sector pair as it is erased, programmed and verified, then the whole flash's SHA-256 and either success or the
ranges that differ.  Every run ends with the CPU stopped in background
mode, and says so; none resets or resumes it.  After a target failure
it says instead that the CPU may be running, and that the unit must be
reset into BDM before anything else.

`make test-bdm` needs the m68k binutils (`m68k-linux-gnu-gcc`, as the
firmware's checks do; [`docs/firmware/rewrite.md`](../../docs/firmware/rewrite.md))
and uv, which takes `mc683xx` from PyPI at the version the firmware's
checks pin (the `# dependencies` headers of `tools/firmware/*_check.py`).

## The routine

Position independent, it refers to its own code only PC-relative;
`build_routine.py` refuses an object with a relocation.  Its only
absolute addresses are the board's two flash pairs.  It uses nothing of
the firmware and no RAM but the stack the host gives it.

Operations: identify (autoselect: both codes and the eight sector
pairs' protection words, into the buffer), erase one sector pair
(then a read of every word for `0xffff`), program a run of words from
the buffer within one pair, and verify a run against the buffer.

The register interface:

| | Register | Meaning |
| - | -------- | ------- |
| in | D0 | operation, `OPERATION_*` |
| in | A0 | flash address, even: the sector pair to erase, the first word to program or verify, any address in the pair to identify |
| in | A1 | RAM buffer, even |
| in | D1 | words to program or verify, 1 to a pair's, all in A0's pair |
| in | D2 | the lowest address erase or program may touch |
| in | D3 | the poll limit, at least 1 |
| out | D0 | status, `STATUS_*` |
| out | A0 | the failing word's address; on success the address after the last word |
| out | D1 | the word last read there (low word) |
| out | D2 | the word expected there (low word) |

An exception instead returns `STATUS_EXCEPTION`, the stacked PC in A0,
the frame's format and vector word in D1 and a bus error's fault
address in D2.  Every path ends at one place: read/reset to both
pairs, then BGND.

- **Lanes.**  A word is two parts, one per byte lane, each finishing
  on its own schedule.  The poll judges each lane: done when its DQ7 is
  the datum's; a lane not done showing DQ5 is read again, since DQ7 may
  change with DQ5, and fails only if still not done; once both are
  done the word is read once more, since DQ6-DQ0 may lag DQ7
  (Am29F010B, Figure 3 and its note 2, p. 16; DQ5, p. 18).
- **0 to 1.**  The routine refuses, before it programs anything, a run
  in which any word asks a 1 where the flash holds a 0
  (`STATUS_NEEDS_ERASE`): it alone sees the flash as it is when it
  programs.  The host never asks it to, since it programs only sector
  pairs it has just erased and blank-checked.
- **Equal words** are skipped.
- **Range.**  The routine refuses an erase or program below D2, an
  odd address, an erase not on a sector pair, and a run past its pair.
  The host passes 0 in D2, the whole flash writable; the floor stays
  in the interface for a caller that wants one.
- **Failure.**  Any failure stops at once; there are no tries.

## Exceptions, the watchdog, interrupts

The host builds a 256-vector table in RAM, every vector the routine's
`exception` entry, and sets VBR to it over BDM.  The handler reads the
vector from the frame, so one entry serves all.  If finish's own
writes fault, the handler goes straight to BGND rather than back to
them.  A fault while stacking a frame is a double bus fault, which with
BDM enabled enters background mode (MC68331UM 5.10.2.2.3); the host
reports that entry as a failure.

The host, not the routine, writes SYPCR, once, before any code runs:
`0x04`.  SYPCR can be written once after reset (MC68331UM D.3.12).  At
a reset entry the watchdog is enabled with SWP 0 on this board
(bench SYPCR `0x80`), a time-out of 2^9 crystal periods, about 16 ms
(Table D-6), far short of an erase.  The bench pod's entry left FRZSW
set, so the watchdog is frozen in background mode (D.3.1), but it
counts as soon as the routine runs.  Writing it from the host lets the
host read it back before anything runs, and keeps the routine free of
a write that only the first call could make.  BME is set so that a
cycle no select answers ends in a bus error, and so at BGND, rather
than a hang; 64 clocks (BMT 00) is far past the selects' one wait
state.  HME stays 0: a double bus fault enters BDM regardless.  A test
shows the run without the SYPCR write ending in a watchdog reset.

SR is `0x2700` for a call: interrupts masked to level 7, which is not
maskable; a level-7 interrupt reaches the vector table and ends the
call.

## The shared session

`session.py` holds what any tool here does on a target, from one reset
entry, each step fatal: reset into BDM and read the SIM's entry state,
refusing one that is not a fresh reset's unless told; write SYPCR once
and read it back; write chip-select registers, each read back; load
the vector table and the routine into RAM, read back; and call the
routine, every input register read back, and check that it returned
through its own BGND.  Every routine shares the register convention
out of a call (D0 the status, A0 the address, D1 the value read, D2
the one expected) and the statuses `STATUS_OK`, `STATUS_TIMEOUT` and
`STATUS_EXCEPTION`.  Each tool adds its own selects and operations.

## The host

`flash_host.flash()` runs the procedure in its docstring.  Each
target error is fatal; nothing is retried.  It reports the image's
lane sums and writes it whether they hold or not.  It refuses:

- an image not exactly 512 KiB;
- a reset entry whose SIM is not a fresh reset's (SYPCR unwritten,
  CSBOOT and the pin assignments at their reset values), unless
  `any_entry_state`;
- a SIM write that does not read back;
- a chip-select write that adds a hazard to the decode;
- parts that do not give AMD's and the Am29F010B's codes in both lanes
  of both pairs, and a protected sector pair it would write;
- a return to background mode that is not the routine's BGND, with PC
  just after it.

`dry_run` stops after the dump and reports the plan: it sends the flash
no command at all and runs no code.  `identify_only` stops there too,
after identify.  The host never sets PC outside the routine, so it cannot start the firmware; a pod's "reset and run" is
the person's step, after the host returns.

**The entry state.**  The host reports the SIM's state at its reset
entry (SYPCR, the pin assignments, CSBOOT's registers) and refuses one
that is not a fresh reset's; `--any-entry-state` has it go on, the
hazard check starting from the selects it read and the host writing
every select and both pin assignment registers itself.  SYPCR is
write-once, so after an entry where it was already written to another
value the run stops at SYPCR's read-back.

**The chip-select order.**  The host writes the 3704 boot code's flash
and RAM selects in the order that worked on the bench: CSORBT read-only
first, so that no write asserts the parts' output enable; CSBARBT
narrowed next, before CS1 and CS7 open pair 2's range, so that
CSBOOT's 1 MiB block at reset never answers there.  `hazards()`
decodes the selects as the SIM does (MC68331UM D.3.23-D.3.26) and
names what a decode does wrong in the flash's space: a flash read
select that asserts on writes, a flash select outside its pair, two
selects driving one read, two taking one write.  The reset decode has
the first two.  Before each write the host refuses one that would add
a hazard, and after the last it refuses any left.  The tests move
CSBARBT and CSORBT later and see the host refuse.

**Timeouts.**  The routine counts polls; the host converts seconds to
a poll limit from the clock SYNCR gives, assuming the least time a
poll can take, one read with the selects' one wait state, so the
routine never gives up before the time asked: 1 ms a word, 25 s a
sector pair (the data sheet's 300 us and 15 s plus the preprogram,
rounded up).  A real poll takes several times that least time, so the
routine's true limit is that many times longer.  The host waits for a
call as long as the routine's own worst case, from an upper bound on
the clocks a step takes, plus a second.  `test_flash.py` holds both
bounds to mc683xx's clock count.

## The target interface

`target.py` is the whole of it.  An adapter for a pod is a class with
these methods; every one acts at once or raises `TargetError`.

| Method | Does |
| ------ | ---- |
| `reset_into_bdm()` | RESET with BKPT held low: the CPU in background mode before its first instruction |
| `read_memory(address, width)` | one read of 1, 2 or 4 bytes, supervisor data space |
| `write_memory(address, width, value)` | one write likewise |
| `read_block(address, length)` | a bulk read (DUMP), even address and length |
| `write_block(address, data)` | a bulk write (FILL), even address and length |
| `read_register(name)` | D0-D7, A0-A7, PC, SR, VBR; A7 the stack pointer SR's S bit selects, PC the return PC (RPC), after a BGND the address after it |
| `write_register(name, value)` | likewise |
| `go()` | leave background mode, running from PC |
| `wait_for_bdm(timeout)` | block until background mode again; returns the entry (BGND, breakpoint, double bus fault, MC68331UM Table 5-4); `TargetTimeout` after timeout seconds, the CPU never halted; a reset meanwhile is a `TargetError` |

Two conventions are stated because both adapters must keep them.  PC
is RPC, where GO resumes (MC68331UM 5.10.2.5.2), so after the routine's
BGND it is the BGND's address plus its one word; the host requires
exactly that, which mc683xx and the pod's bindings both give.
A7 is whichever stack pointer SR selects, so the host writes SR, with
S set, before A7.

## The pod adapter

`pod_target.py` implements the interface on a `Pod` of the pod's
Python module, `mc683xx_bdm` (the pod's repository, `crates/py`: its
README and its type stub, `python/mc683xx_bdm/__init__.pyi`).  It
imports the module only when it opens a pod, so the tests and the
model path need none.

| Method | Pod calls |
| ------ | --------- |
| `reset_into_bdm()` | `reset_with_breakpoint()`, then `background` must not be `None` |
| `read_memory(address, width)` | `bus_read(address, width, 5)` |
| `write_memory(address, width, value)` | `bus_write(address, width, value, 5)` |
| `read_block(address, length)` | `read_memory(address, length, size=, function_code=5)`, longs where the address and length allow, a word before and after otherwise |
| `write_block(address, data)` | `write_memory(address, data, size=, function_code=5)`, likewise |
| `read_register(name)`, `write_register(name, value)` | the same calls by the same names: the pod takes `PC` for RPC and `A7` as SR selects it |
| `go()` | `background` must not be `None`, then `go()` |
| `wait_for_bdm(timeout)` | polls `background`, and while it is `None` `pins().reset`, until an entry, RESET low, or the time-out |

Function code 5 is supervisor data.  Every exception a pod call raises
(`TransportError`, `ProtocolError`, `TargetError`, `BusError`, and
`ValueError` for an argument the pod rejects) becomes the host's
`TargetError`, with the original's type and message and the original
as its cause.  An entry the interface does not name (the pod's
`Entry.Unknown`) is a `TargetError`.  The adapter never calls `halt()`:
on a time-out the host touches the target no more, and a halt of a CPU
that a reset left running with BDM off would reach the firmware as a
breakpoint exception.  The pod reports no reset while the CPU runs, so
the adapter reads the RESET line between polls and calls it low a
reset while running; a reset shorter than a poll goes unseen and ends
in the time-out instead.

On a bench machine the module comes as the pod's repository
documents (`crates/py`, its README): a wheel, installed into an
environment of this checkout's own with a Python the module supports,
for example `uv venv target/bdm-venv` and `uv pip install --python
target/bdm-venv/bin/python WHEEL`.  The bench trial's steps
(`docs/records/bdm-bench-trial.md`) call that environment's Python
`$PY`.

## The model target and the flash model

The test target is mc683xx's MC68331 from its Python module: the real
SIM decodes the chip selects, BDM enters background mode at a reset
with BKPT held and at BGND, the CPU32 runs the routine, and the
watchdog counts.  Wired to it as on the board: the flash model on
CSBOOT, CS1, CS6 and CS7, and 64 KiB of RAM on CS0, CS2 and CS3.
Nothing else of the board is modeled.  mc683xx's reset SIMCR is the
manual's, `0x00cf`; the bench pod's reset entry read `0x60cf`; the
host depends on neither.

The flash model, `am29f010.py`, imports nothing of mc683xx.  It
implements, per part: the two unlock cycles; autoselect (manufacturer,
device, sector protection); byte program with status (DQ7 the
complement of the datum, DQ6 toggling, DQ5 on a time-out) for a set
time; sector erase with its 50 us window and status (DQ7 0, DQ6
toggling, DQ3) for a set time; read/reset, and its being ignored while
a part is busy; a program that can only clear bits, a 1 asked over a 0
ending in DQ5; protected sectors; a stuck part that never completes
and shows DQ5; and wrong sequences returning to read.  Per board: the
even part on D15-D8, part addresses on A1-A17, the read and write
selects, and two hazards it records: a read select outside its pair
(CSBOOT's mirror) and a read select asserted on a write.

It does not model: real timing margins (a cycle is accepted whatever
its timing), DQ7 changing asynchronously with DQ6-DQ0, the toggle-bit
algorithm, erase suspend, chip erase, high-voltage autoselect and
protection, further sectors in the 50 us window, anything electrical
(contention, Vcc), the board's other peripherals, or the pod.  Whether
a write that asserts CSBOOT would land on pair 1 depends on the parts'
WE# wiring, which is not traced: the model records the hazard and
drops the write.

## The tests

`make test-bdm`: the routine built position independent and agreeing
with `board.py`'s geometry; identify; bad operations and arguments,
the floor among them; 0 to 1 refused before any program; equal words
skipped; verify's mismatch; lanes finishing at different times; a
stuck lane in erase and in program; a time-out; a bus error mid-erase
returning through the vector table; the poll and step clock bounds; a
whole image from blank, from a variant of itself and from the 3633
image (its boot region among the pairs written); a dry
run; a low sector pair written; refusals of a short image, unexpected IDs
and a protected sector; bad lane sums reported and the image written; the watchdog reset without SYPCR; an entry
not a fresh reset's refused, and with `any_entry_state` written
through, or refused at SYPCR's read-back if SYPCR was written; the bench order
adding no hazard; the reset decode's hazards; the mirror on the model;
four changed orders refused; the trial image and its refusals;
identify only, each step logged; and the command line on the model
target: a dry run, identify, a trial written, an image
with failing sums written after its warning, and its refusals before
any target.

`test_pod_target.py`, against a stand-in pod that records each call,
answers `background` from a script, reports a RESET level and raises
any of the pod's exceptions: each method's pod calls, the access
widths, each of the wait's outcomes (each entry, an unknown entry, the
time-out with no `halt`, RESET low), and every pod exception from
every call becoming a `TargetError`.

## The EEPROM tool

Reads and writes the receiver's EEPROM, the AT28C64B on chip select 9
(`docs/firmware/storage.md`, "The EEPROM's map"), over BDM from a reset
entry, whatever firmware the flash holds: nothing of the firmware runs,
so the tool does what its start-up would have.

**The set-up** (`EepromSession.set_up`), each write read back: the
session's reset entry and entry-state check, SYPCR as the flasher
writes it, the watchdog off; CSPAR0's CS0, CS2 and CS3 fields 16-bit
selects and CSPAR1's CS9 field an 8-bit select, the rest of both
registers as read; the RAM's selects, CS0, CS2 and CS3, as every
image's boot code writes them; and CS9, CSBAR9 `0x4001` and CSOR9
`0x78f0`, 8 KiB at `0x400000`, both bytes, read and write, three wait
states, as every image's start-up writes it
(`docs/firmware/chip-selects.md`; the 58503A 3704's boot code at
`0x608` and `0x610`).  No flash select is written: CSBOOT's reset block
reaches neither the RAM nor the part.  A read is the pod's bulk read;
the routine is loaded only to write.

**The routine**, `eeprom_routine.S`, writes as the firmware's
`eeprom_write_page` does (`third_party/firmware/rewritten/common/eeprom.c`):
a page's bytes loaded one after another, then its last byte polled
until it reads back, then the page compared, and all of it tried again
on a mismatch, five tries, the firmware's `EEPROM_TRIES`.  It takes a
run of bytes anywhere in the part and splits it at the part's 64-byte
pages, so a run that starts or ends inside a page loads only its own
bytes there, which are all the part programs (AT28C64B, 6.3).  Unlike
the firmware it skips a page that already holds its data, and it
bounds the poll by the host's limit rather than a count of its own:
the host's limit lasts at least tBLC and tWC at their most, 150 us and
10 ms (Table 6-4), from the least time a poll can take, one read with
CS9's three wait states.  A page that does not compare after the last
try ends the call: `STATUS_MISMATCH` if the part is idle, or
`STATUS_TIMEOUT` if two reads' toggle bits differ, the part still
programming (6.5), with the first byte that differs, what it read and
what was expected.  It sends no software data protection sequence; a
protected part takes nothing, and the call ends in `STATUS_MISMATCH`.
The interrupt mask, the exception table and the watchdog are as for
the flash's routine; there is no `finish` to undo.

**The command line**, every run one reset entry:

```
eeprom_host.py (--pod POD | --model EEPROM) --read OUT [RANGE] [--any-entry-state]
eeprom_host.py (--pod POD | --model EEPROM) --write IN [--backup FILE] [--dry-run] [RANGE] [--any-entry-state]
RANGE: --range START:END | --region NAME --layout LAYOUT
```

| Option | Meaning |
| ------ | ------- |
| `--pod POD`, `--model EEPROM` | the pod, as for the flasher; or the modeled board, its EEPROM holding the file EEPROM, which the run does not change |
| `--read OUT` | read the range to OUT, a new file of the range's bytes |
| `--write IN` | write IN's range to the part; IN is a whole 8 KiB file, its offsets the part's |
| `--backup FILE` | the new file the whole part is saved to before a write; by default `eeprom-backup-` and the UTC time in the current folder |
| `--dry-run` | with `--write`: the set-up, the part read, the identification and what would be written; no backup, no code run, nothing written |
| `--range START:END` | offsets in the part, END exclusive, `0x` for hex; the whole part by default |
| `--region NAME --layout LAYOUT` | a record's span, in the layout named: `3543` for the Z3801A 3543 and Z3805A 3543B, `3704` for every other image |
| `--any-entry-state` | as for the flasher |

The regions, from `docs/firmware/storage.md`, "The EEPROM's map":
`parameter`, `identification`, `lifetime`, `calibration`, `nv` (both
slots), `nv-slot-0`, `nv-slot-1`, `reset-records` and `event-log`.  The
layout is always named, never worked out from the contents, so a part
written by firmware of another layout is never guessed at.  A region
write takes the whole file rather than a region-sized one, so that a
file read whole, or one built from a dump, is written at its own
offsets and cannot land somewhere else.  A read of a region or range
saves only its bytes.

A write, each step fatal: the file's model and serial number from its
identification record shown; the set-up; the whole part read, the
unit's model and serial number and the part's SHA-256 shown, and the
pages to write in the range, those whose bytes in it differ; with
`--dry-run`, stop.  Otherwise the whole part saved to the backup file,
which must be new, synced and read back, or nothing is written; then
the routine's write of the range; then the whole part read back and
compared with the backup with the range replaced by the file's, every
range that differs reported.  After a failure the output names the
backup.  The tool writes what it is given: it checks no checksum and
no model, and the identification is shown, never compared.

Every run ends with the CPU stopped in background mode, with the
tool's selects, and says so: the firmware has not run, and the unit
must be reset to run it.  Nothing else of the board is set up.

**Boards.**  Every image sets CS9 alike, so the tool is the same for
every model.  But only the 58503A's BDM header, J12, has been checked
(`docs/58503a-bdm.md`), and the AT28C64B has been seen only on the
58503A's and the Z3805A's boards (`docs/hardware-investigations.md`,
item 22).  No bench trial has been run: the tool is proved on the
model target only, and its bytes against the firmware in the emulator
("Against the firmware").

Its tests, on the model target: built position independent; its part,
page and tries the firmware's; the whole part written, at a short tWC
and at the data sheet's 10 ms with the host's own poll limit; runs
across page boundaries, with partial first and last pages and the
part's first and last byte; equal pages skipped; a retry after a
failed compare, one byte loaded wrong on the first try; a write that
never takes, on a protected part, after all five tries; the poll
limit spent with the part still programming; bad arguments; a bus
error returning through the vector table; the watchdog reset without
SYPCR; an entry not a fresh reset's refused, and with
`any_entry_state` refused at SYPCR's read-back; and the poll's and a
step's clock bounds held to mc683xx's clocks.  The regions as
`storage.md` gives them, and the identification shown.  The command
line on the model target: a read equal to what the model holds, a
region's and a range's read; a whole write, then the part read back
equal to the file and the backup equal to the part before; region and
range writes leaving every byte outside unchanged; a dry run writing
nothing, not even the backup; nothing to write; no write when the
backup cannot be written; the default backup's name; a write that
does not take, reported with its address and the backup; a byte
changed after the routine's compare, found by the read-back; and the
refusals before any target.

## Against the firmware

The model target shows the tool writes and reads the part; it does not
show that HP's firmware takes what it wrote.  `make test-bdm-emulator`
(`test_eeprom_emulator.py`) shows it without BDM in the emulator, for
the 58503A 3704 and the Z3801A 3543, one image of each layout, every
emulator run a script under `--deterministic` (`docs/emulator.md`,
"Scripts"):

1. The firmware writes an image: booted on its bench unit's dump, it is
   given two settings `nv_save` keeps, the elevation mask and the
   antenna delay, and power-cycled, which it logs.  The test checks the
   NV register and the event log changed.
2. The tool writes that image to the model target, from an erased part
   and from another unit's image, and reads the part back: the
   read-back is the image, byte for byte.
3. The firmware boots on the read-back: `*IDN?`, `:SYSTem:ERRor?`, the
   two settings and `:DIAGnostic:LOG:READ:ALL?` give exactly what a
   boot on the image gives, the transcripts equal, no error, the
   settings step 1's.  A copy with one byte of the slot step 1 saved
   inverted boots otherwise: the settings defaulted and the log
   cleared.
4. The tool writes only the image's `nv` region over another unit's,
   the dump with another serial number booted with other settings and
   its log cleared: the part outside `nv` is the other unit's, and the
   firmware boots with step 1's settings and the other unit's serial
   number and log.

The emulator's EEPROM is its stock AT28C64B too (`docs/emulator.md`,
"The EEPROM"), but no file passes between the two models but the
tool's: the emulator writes its working file, the tool reads it as its
input, and the emulator boots on the tool's output.  It needs the
emulator built and what `make test-bdm` needs, so CI does not run it,
as it does not run `make test-bdm`.

## The EEPROM's model target

`board_target.py` runs `eeprom_board.toml` through mc683xx's `Board`:
an MC68331, a flash block on CSBOOT that nothing reads, 64 KiB of RAM on
CS0, CS2 and CS3, and mc683xx-peripherals' stock `at28c64b` on CS9, the
type every board file in `boards/` names for the EEPROM.  The stock
part models, after its data sheet (`third_party/microchip/AT28C64B.pdf`):
the bytes of a write cycle loaded while each follows the last within
tBLC, then programmed for tWC on its own timer; a byte of another page
dropped; every read meanwhile polling, I/O7 the complement of the last
byte written and I/O6 toggling; writes while it programs not taken;
and software data protection, under which a cycle programs nothing.
It does not model chip erase, the extra 64 bytes, or hardware
protection.  `write_cycle_us` (at most the data sheet's 10 ms) and
`protected` are a target's parameters.

A BDM access takes no board time unless `latency` says otherwise:
then each memory access lets that much board time pass with the CPU in
background mode, as a pod's round trips would, and a reset meanwhile
is a `TargetError`.  mc683xx's reset SIMCR leaves FRZSW clear, so the
watchdog counts through it.  The model's tests: the part read whole;
a page's loads as one cycle, reads polling meanwhile; host loads split
apart once a round trip is longer than tBLC, the second byte not taken;
another page's byte dropped; a protected part programming nothing;
and the watchdog resetting the CPU in background mode unless SYPCR is
written.  The split is why the EEPROM tool does not write the part
from the host.

