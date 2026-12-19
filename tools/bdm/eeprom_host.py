# /// script
# requires-python = ">=3.11"
# ///
"""Reads and writes a SmartClock's EEPROM over BDM, through any Target
(target.py), whatever firmware the flash holds: from a reset entry it
sets the EEPROM's chip select as the firmware's own start-up does,
reads the part over the pod, and writes it with the routine of
eeprom_routine.S (tools/bdm/README.md, "The EEPROM tool").

    python3 -I tools/bdm/eeprom_host.py (--pod POD | --model EEPROM)
        (--read OUT | --write IN [--backup FILE] [--dry-run])
        [--range START:END | --region NAME --layout LAYOUT] [--any-entry-state]

--read writes the part, or the range of it, to OUT.  --write writes
the range of IN, a whole 8 KiB file, to the part: it reads the whole
part first and saves it to the backup file, and writes nothing unless
that file was written and reads back; then it writes with the routine,
reads the whole part back and compares it with the backup, the range
replaced by IN's.  --dry-run stops before the backup, saying what
would be written.  Either shows the identification record's model and
serial number in the unit, and --write in the file too.

It writes what it is given: it judges nothing of the file's content,
and works out no layout from it.  It never starts the firmware: it ends
with the CPU in background mode, the unit to be reset by the person.
"""

import argparse
import contextlib
import hashlib
import os
import sys
import time
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "firmware"))
from pod_target import PodTarget  # noqa: E402
from session import (  # noqa: E402
    BUFFER,
    CSPAR0,
    CSPAR1,
    CSPAR_8_BIT,
    CSPAR_16_BIT,
    CSPAR_FIELD_MASK,
    CSPAR_FIELDS,
    RAM_SELECTS,
    UNKNOWN_STATE,
    WORD,
    Busy,
    Failed,
    Refused,
    Routine,
    Session,
    csbar,
    csor,
    differing_ranges,
    symbols,
)
from synthetic_eeprom import (  # noqa: E402
    EEPROM_BASE,
    EEPROM_SIZE,
    IDENTIFICATION_FIELD_SIZE,
    IDENTIFICATION_MODEL,
    IDENTIFICATION_RECORD,
    IDENTIFICATION_RECORD_SIZE,
    IDENTIFICATION_SERIAL,
    LOG_PAGES,
    NV_RECORD_SIZE,
    NV_SLOT_0,
    PARAMETER_RECORD,
    PARAMETER_RECORD_SIZE,
    RESET_RECORDS,
)
from target import Target, TargetError  # noqa: E402

ROUTINE_NAME = "eeprom_routine"

# The EEPROM's select, CS9, as every image's start-up sets it
# (docs/firmware/chip-selects.md; the 58503A 3704's boot code writes
# CSBAR9 at 0x608 and CSOR9 at 0x610): 8 KiB at 0x400000, both bytes,
# read and write, 3 wait states, supervisor and user space; its pin an
# 8-bit select in CSPAR1, as every image's CSPAR1 has it.  A reset
# leaves it a 16-bit select with BYTE disabled (docs/58503a-bdm.md, "At
# a reset entry").
EEPROM_SELECTS = (
    ("CSBAR9", csbar(9), 0x4001),
    ("CSOR9", csor(9), 0x78F0),
)
# Each pin the session's selects use, and the port its CSPAR field
# makes it: the RAM's 16-bit, the EEPROM's 8-bit.
PIN_PORTS = {"CS0": CSPAR_16_BIT, "CS2": CSPAR_16_BIT, "CS3": CSPAR_16_BIT, "CS9": CSPAR_8_BIT}

# The part's page, the 64 bytes A6 to A12 select (AT28C64B, 6.3).
PAGE_SIZE = 64
# A byte poll's least time: one read, three clocks (MC68331UM 4.5.2),
# and CS9's three wait states (CSOR9 DSACK 0011, Table D-12), so that a
# limit of T * F / POLL_CLOCKS_MIN polls lasts at least T.
POLL_CLOCKS_MIN = 6
# The passes each byte of a page may take on a try (session.STEP_CLOCKS_MAX
# each): the first compare, the load and the compare after.
PASSES_PER_BYTE = 3
# The longest a page may take to program: tBLC after its last byte,
# then tWC, 150 us and 10 ms at most (AT28C64B, Table 6-4).
BYTE_LOAD_TIME = 150e-6
WRITE_CYCLE_TIME = 10e-3
WRITE_TIME = BYTE_LOAD_TIME + WRITE_CYCLE_TIME


@dataclass
class Written:
    """A write's outputs beyond the status (eeprom_routine.S's D3 and
    D4): the pages written, and the tries beyond the first."""

    pages: int
    retries: int


class EepromSession(Session):
    """One reset entry's work on the EEPROM: the set-up, the part read,
    and the routine's write."""

    poll_clocks = POLL_CLOCKS_MIN
    value_size = 1

    def set_up(self, load: bool = True) -> None:
        """Reset entry, the watchdog off, the pins and the RAM's and
        EEPROM's selects as the firmware's start-up sets them, each read
        back; then, if load, the routine and vector table into RAM."""
        self.enter()
        self.disable_watchdog()
        assignments = {CSPAR0: self.read(CSPAR0, 2), CSPAR1: self.read(CSPAR1, 2)}
        for pin, port in PIN_PORTS.items():
            register, shift = CSPAR_FIELDS[pin]
            assignments[register] = assignments[register] & ~(CSPAR_FIELD_MASK << shift) | port << shift
        for name, register in (("CSPAR0", CSPAR0), ("CSPAR1", CSPAR1)):
            self.write_select(name, register, assignments[register])
        for name, address, value in (*RAM_SELECTS, *EEPROM_SELECTS):
            self.write_select(name, address, value)
        if load:
            self.load_routine()

    def read_part(self, start: int = 0, end: int = EEPROM_SIZE) -> bytes:
        """The part's bytes from offset start to end, by the pod's bulk
        read, a word at a time across the 8-bit port."""
        even_start, even_end = start - start % WORD, end + end % WORD
        data = self.target.read_block(EEPROM_BASE + even_start, even_end - even_start)
        return data[start - even_start : end - even_start]

    def write(self, start: int, data: bytes, write_time: float = WRITE_TIME) -> Written:
        """data written from offset start by the routine, the buffer read
        back first; write_time the longest a page may take, which the
        poll limit lasts at least."""
        lead = start % WORD
        block = bytes(lead) + data
        block += bytes(len(block) % WORD)
        self.target.write_block(BUFFER, block)
        if self.target.read_block(BUFFER, len(block)) != block:
            raise Refused("the buffer does not read back")
        polls = self.limit(write_time)
        page = self.routine.PAGE_SIZE
        pages = (start % page + len(data) + page - 1) // page
        steps = pages * self.routine.EEPROM_TRIES * (polls + page * PASSES_PER_BYTE)
        self.invoke((("A0", EEPROM_BASE + start), ("A1", BUFFER + lead), ("D1", len(data)), ("D3", polls)), steps)
        return Written(self.target.read_register("D3"), self.target.read_register("D4"))


# The records' offsets in the part, by layout (docs/firmware/storage.md,
# "The EEPROM's map").  Every image puts the parameter and
# identification records, the lifetime record and the calibration block
# at the same offsets; the Z3801A 3543's and the Z3805A 3543B's NV slots
# are 0x80 bytes where the rest's are 0xa0, so everything after them is
# 0x40 lower.  The 3704 layout's own offsets are synthetic_eeprom.py's.
LIFETIME_RECORD, LIFETIME_RECORD_SIZE = 0x060, 0x20
CALIBRATION_BLOCK, CALIBRATION_BLOCK_SIZE = 0x080, 0x40
NV_RECORD_SIZE_3543 = 0x80


def regions(nv_record_size: int) -> dict[str, tuple[int, int]]:
    """Each named region's start and end offset, the NV slots
    nv_record_size each, the reset records and event log after them."""
    nv = NV_SLOT_0 - EEPROM_BASE
    reset = nv + 2 * nv_record_size
    log = reset + LOG_PAGES - RESET_RECORDS
    return {
        "parameter": (PARAMETER_RECORD - EEPROM_BASE, PARAMETER_RECORD - EEPROM_BASE + PARAMETER_RECORD_SIZE),
        "identification": (IDENTIFICATION_RECORD - EEPROM_BASE, IDENTIFICATION_RECORD - EEPROM_BASE + IDENTIFICATION_RECORD_SIZE),
        "lifetime": (LIFETIME_RECORD, LIFETIME_RECORD + LIFETIME_RECORD_SIZE),
        "calibration": (CALIBRATION_BLOCK, CALIBRATION_BLOCK + CALIBRATION_BLOCK_SIZE),
        "nv": (nv, reset),
        "nv-slot-0": (nv, nv + nv_record_size),
        "nv-slot-1": (nv + nv_record_size, reset),
        "reset-records": (reset, log),
        "event-log": (log, EEPROM_SIZE),
    }


# The layouts by name, each with the images that use it.
LAYOUTS = {
    "3543": (regions(NV_RECORD_SIZE_3543), "Z3801A 3543, Z3805A 3543B"),
    "3704": (regions(NV_RECORD_SIZE), "58503A 3704, 58503B 1.01.04, Z3805A 1.01.03, Z3815A 4010, Z3816A 4001, Z3817A 3752"),
}
IDENTIFICATION_FIELDS = (("model", IDENTIFICATION_MODEL), ("serial", IDENTIFICATION_SERIAL))
NUL = 0


def identification(part: bytes) -> str:
    """The identification record's model and serial number, NUL padded
    each (storage.md, "The identification record"), as text; neither
    is checked."""
    record = IDENTIFICATION_RECORD - EEPROM_BASE
    fields = []
    for name, offset in IDENTIFICATION_FIELDS:
        raw = part[record + offset : record + offset + IDENTIFICATION_FIELD_SIZE]
        text = raw.split(bytes([NUL]))[0].decode("ascii", "backslashreplace")
        fields.append(f'{name} "{text}"')
    return ", ".join(fields)


def span(start: int, end: int) -> str:
    return f"{start:#06x}-{end:#06x}"


def describe(differing: list[tuple[int, int]]) -> str:
    """The bytes that differing's ranges cover, and their pages."""
    if not differing:
        return "nothing, the unit holds it"
    pages = sorted({at - at % PAGE_SIZE for a, b in differing for at in range(a, b)})
    count = sum(b - a for a, b in differing)
    return f"{count} bytes in {len(pages)} pages, at {' '.join(f'{page:#06x}' for page in pages)}"


def check_range(start: int, end: int) -> None:
    if not 0 <= start < end <= EEPROM_SIZE:
        raise Refused(f"the range {start:#x}-{end:#x} is not within the part's {EEPROM_SIZE:#x} bytes")


def check_file(data: bytes) -> None:
    if len(data) != EEPROM_SIZE:
        raise Refused(f"the file is {len(data)} bytes, not the part's {EEPROM_SIZE}")


def save(path: Path, data: bytes) -> None:
    """data to a new file at path, never over one, synced and read back."""
    with path.open("xb") as file:
        file.write(data)
        file.flush()
        os.fsync(file.fileno())
    if path.read_bytes() != data:
        raise Refused(f"{path} does not read back")


@dataclass
class Options:
    """start and end: the range of the part, offsets, end exclusive;
    any_entry_state: go on from a reset entry whose SIM is not a fresh
    reset's; dry_run: say what a write would do, not do it; write_time:
    the longest a page may take, which the routine's poll limit lasts at
    least."""

    start: int = 0
    end: int = EEPROM_SIZE
    any_entry_state: bool = False
    dry_run: bool = False
    write_time: float = WRITE_TIME


@dataclass
class Report:
    """What a write did: the ranges where the unit differed from the
    file, the pages written and the tries beyond the first."""

    differing: list[tuple[int, int]]
    pages: int = 0
    retries: int = 0


def read(target: Target, options: Options, routine: Routine, log: Callable[[str], None] = print) -> bytes:
    """The range of the part, read from a reset entry; no code run."""
    check_range(options.start, options.end)
    session = EepromSession(target, routine, log, options.any_entry_state)
    session.set_up(load=False)
    record = IDENTIFICATION_RECORD - EEPROM_BASE
    head = bytes(record) + session.read_part(record, record + IDENTIFICATION_RECORD_SIZE)
    log(f"unit: {identification(head)}")
    data = session.read_part(options.start, options.end)
    log(f"read {span(options.start, options.end)}, SHA-256 {hashlib.sha256(data).hexdigest()}")
    return data


def write(target: Target, image: bytes, backup: Path, options: Options, routine: Routine,
          log: Callable[[str], None] = print) -> Report:
    """image's range written to the part, the whole part saved to
    backup first (this module's docstring); a Report, or Refused or
    Failed."""
    check_file(image)
    check_range(options.start, options.end)
    start, end = options.start, options.end
    log(f"file: {identification(image)}")
    session = EepromSession(target, routine, log, options.any_entry_state)
    saved = False
    try:
        session.set_up(load=not options.dry_run)
        before = session.read_part()
        log(f"unit: {identification(before)}")
        log(f"unit SHA-256 {hashlib.sha256(before).hexdigest()}")
        expected = before[:start] + image[start:end] + before[end:]
        report = Report(differing_ranges(before, expected))
        log(f"to write in {span(start, end)}: {describe(report.differing)}")
        if options.dry_run:
            return report
        save(backup, before)
        saved = True
        log(f"backup of the whole part: {backup}")
        if not report.differing:
            return report
        written = session.write(start, image[start:end], options.write_time)
        report.pages, report.retries = written.pages, written.retries
        log(f"pages written {written.pages}, tries beyond the first {written.retries}")
        after = session.read_part()
        log(f"unit SHA-256 {hashlib.sha256(after).hexdigest()}")
        left = differing_ranges(after, expected)
        if left:
            raise Failed(f"the part differs from what was written at {', '.join(span(a, b) for a, b in left)}")
        return report
    except (TargetError, Failed) as error:
        if saved:
            log(f"the part's contents before the write are in {backup}")
        if isinstance(error, Busy):
            log(f"the part may still be programming: wait {WRITE_CYCLE_TIME} s before trusting a read")
        if isinstance(error, TargetError):
            raise Failed(f"target: {error}") from error
        raise


# What a run ends in, said last: the tool never resumes the CPU.
STOPPED = "the CPU is stopped in background mode; the firmware has not run: reset the unit to run it"


def parse_range(text: str) -> tuple[int, int]:
    """START:END, offsets in the part, END exclusive, each as Python
    reads an integer (0x for hex)."""
    try:
        start, end = (int(part, 0) for part in text.split(":"))
    except ValueError:
        raise argparse.ArgumentTypeError(f"{text!r} is not START:END") from None
    return start, end


def default_backup() -> Path:
    """A backup file's name in the current folder, carrying the time."""
    return Path(f"eeprom-backup-{time.strftime('%Y%m%dT%H%M%SZ', time.gmtime())}.bin")


def arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    targets = parser.add_mutually_exclusive_group(required=True)
    targets.add_argument("--pod", metavar="POD", help="the pod, as mc683xx_bdm.Pod names it: usb, usb:SERIAL")
    targets.add_argument("--model", metavar="EEPROM", type=Path, help="the modeled board, its EEPROM holding EEPROM")
    modes = parser.add_mutually_exclusive_group(required=True)
    modes.add_argument("--read", metavar="OUT", type=Path, help="read the range to OUT, a new file")
    modes.add_argument("--write", metavar="IN", type=Path, help="write IN's range, IN a whole 8 KiB file")
    parser.add_argument("--backup", metavar="FILE", type=Path, help="with --write: the new file the whole part is saved to first")
    parser.add_argument("--dry-run", action="store_true", help="with --write: say what would be written, write nothing")
    ranges = parser.add_mutually_exclusive_group()
    ranges.add_argument("--range", metavar="START:END", type=parse_range, help="offsets in the part, END exclusive")
    ranges.add_argument("--region", choices=sorted(LAYOUTS["3704"][0]), help="a named region, of --layout's map")
    parser.add_argument(
        "--layout", choices=sorted(LAYOUTS), help="; ".join(f"{name}: {images}" for name, (_, images) in LAYOUTS.items())
    )
    parser.add_argument(
        "--any-entry-state",
        action="store_true",
        help="go on from a reset entry whose SIM is not a fresh reset's, reporting what it read",
    )
    parsed = parser.parse_args()
    if parsed.read and (parsed.backup or parsed.dry_run):
        parser.error("--backup and --dry-run go with --write")
    if bool(parsed.region) != bool(parsed.layout):
        parser.error("--region and --layout go together")
    return parsed


def open_model(path: Path) -> contextlib.AbstractContextManager[Target]:
    """The modeled board, its EEPROM holding path's bytes."""
    from board_target import BoardTarget

    return contextlib.nullcontext(BoardTarget(path))


def main() -> None:
    parsed = arguments()
    if parsed.region:
        regions_of, _ = LAYOUTS[parsed.layout]
        start, end = regions_of[parsed.region]
    else:
        start, end = parsed.range or (0, EEPROM_SIZE)
    options = Options(start, end, parsed.any_entry_state, parsed.dry_run)
    backup = parsed.backup or default_backup()
    try:
        check_range(start, end)
        if parsed.read and parsed.read.exists():
            raise Refused(f"{parsed.read} exists")
        if parsed.write:
            image = parsed.write.read_bytes()
            check_file(image)
            if not parsed.dry_run and backup.exists():
                raise Refused(f"{backup} exists")
        routine = Routine.load(symbols(ROUTINE_NAME))
    except OSError as error:
        raise SystemExit(f"refused: {error}") from error
    except Refused as error:
        raise SystemExit(f"refused: {error}") from error
    print(f"range {span(start, end)}" + (f", {parsed.region} of layout {parsed.layout}" if parsed.region else ""))
    opened = open_model(parsed.model) if parsed.model else PodTarget.open(parsed.pod)
    try:
        with opened as target:
            if parsed.read:
                save(parsed.read, read(target, options, routine))
                print(f"saved to {parsed.read}")
            else:
                write(target, image, backup, options, routine)
                print("dry run: nothing written" if parsed.dry_run else "success: the part holds the file's range")
    except Failed as error:
        print(f"FAILED: {error}")
        raise SystemExit(UNKNOWN_STATE if isinstance(error.__cause__, TargetError) else STOPPED) from error
    except TargetError as error:
        raise SystemExit(f"pod: {error}") from error
    except (Refused, OSError) as error:
        print(f"refused: {error}")
        raise SystemExit(STOPPED) from error
    print(STOPPED)


if __name__ == "__main__":
    main()
