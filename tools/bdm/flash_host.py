# /// script
# requires-python = ">=3.11"
# ///
"""Programs a 58503A's flash over BDM with the routine of
flash_routine.S, through any Target (target.py): the whole procedure,
from a reset entry to a verified image, and the refusals that keep it
off the boot code and installer (tools/bdm/README.md, "The host").

    python3 -I tools/bdm/flash_host.py --plan CURRENT IMAGE

prints, from what the flash holds and the image to program, the sector
pairs a run would erase, or why it would refuse; no target is touched.

    python3 -I tools/bdm/flash_host.py (--pod POD | --model FLASH) --image IMAGE
        (--dry-run | --identify | --write) [--any-entry-state]

runs the procedure below on a pod (pod_target.py) or on the modeled
board holding FLASH (model_target.py): --dry-run steps 1-4 and 6,
sending the flash no command and running no code; --identify steps
1-6, the routine's identify the only code run; --write all of it.  In
any mode the dump's SHA-256 is printed.  It writes exactly the image
it is given: its lane sums are reported, never refused.  It never
starts the firmware: it ends with the CPU in background mode.

The procedure, each step's failure fatal, never retried:

1. Reset into BDM; read and report the SIM's entry state, and refuse
   anything but a fresh reset's unless told (--any-entry-state).
2. Write SYPCR once: watchdog off, bus monitor on (SYPCR_VALUE).
3. Write the chip selects in CHIP_SELECTS's order, each read back,
   refusing any step that adds a hazard to the decode (hazards()).
4. Load the vector table and the routine into RAM and read them back.
5. Identify both pairs; refuse unless both lanes of both are AMD
   Am29F010s and no sector pair to be written is protected.
6. Dump the flash and report its SHA-256.
7. For each sector pair that differs from the image: erase (with the
   routine's blank check), program, verify.
8. Dump the flash again and compare it with the image.

Every call ends in the routine's read/reset of both pairs; on a
failure the host writes read/reset itself before it stops, unless the
routine timed out with a part still busy.  The host never sets PC
outside the routine: it has no way to resume the firmware.
"""

import argparse
import contextlib
import hashlib
import sys
from collections.abc import Callable
from dataclasses import dataclass, field
from enum import Enum
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "firmware"))
from board import FLASH_SIZE, PAIR_SIZE, READ_SELECTS, SECTOR_PAIR_SIZE, WORD, WRITE_SELECTS  # noqa: E402
from lane_sums import BYTE_BITS, STORED_SIZE, lane_sums  # noqa: E402
from pod_target import PodTarget  # noqa: E402
from session import (  # noqa: E402
    BUFFER,
    CSBARBT,
    CSORBT,
    CSPAR0,
    CSPAR1,
    CSPAR_CHIP_SELECT,
    CSPAR_FIELDS,
    RAM_SELECTS,
    Busy,
    Failed,
    Refused,
    Result,
    Routine,
    Session,
    csbar,
    csor,
    symbols,
)
from target import Target, TargetError, TargetTimeout  # noqa: E402

ROUTINE_NAME = "flash_routine"

# Below BOOT_REGION_END are the reset vectors, the boot code and the
# installer, which neither the boot checksum nor the installer's
# writable range covers (docs/firmware/restart.md, "The installer";
# installer_scpi_diagnostic.h, INSTALLER_SCPI_DIAGNOSTIC_FLASH_START).
# The host writes there as anywhere else; a failed write there leaves
# a unit that only BDM, or pulling the socketed parts, can recover.
BOOT_REGION_END = 0x10000
# The spans each pair's lane sums cover, the sums in each span's last
# four bytes (docs/firmware/storage.md, "The flash";
# firmware.rs Layout::AmdLanes).
LANE_SUM_SPANS = ((BOOT_REGION_END, PAIR_SIZE), (PAIR_SIZE, FLASH_SIZE))
# The floor the host passes the routine in D2: none, the whole flash
# writable.
FLOOR = 0

# identify's results: manufacturer, device, then each sector pair's
# protection word; and what an unprotected Am29F010B pair reads, the
# code in both lanes (Am29F010B, Table 3, Table 4).
IDENTITY_WORDS = 10
AMD_BOTH, AM29F010B_BOTH, UNPROTECTED_BOTH = 0x0101, 0x2020, 0x0000
BYTE_MASK = 0xFF

# The 3704 boot code's selects, those that reach the flash and the RAM,
# in the order that worked on the bench, 2026-11-21
# (docs/firmware/chip-selects.md, 58503A 3704): CSORBT read-only before
# anything else, so that no write asserts the parts' output enable;
# CSBARBT narrowed before CS1 and CS7 open pair 2's range, so that
# CSBOOT's 1 MiB mirror never answers there.
CHIP_SELECTS = (
    ("CSORBT", CSORBT, 0x6870),
    ("CSBARBT", CSBARBT, 0x0005),
    ("CSBAR1", csbar(1), 0x0405),
    ("CSOR1", csor(1), 0x6870),
    ("CSBAR6", csbar(6), 0x0005),
    ("CSOR6", csor(6), 0x7070),
    ("CSBAR7", csbar(7), 0x0405),
    ("CSOR7", csor(7), 0x7070),
    *RAM_SELECTS,
    ("CSPAR0", CSPAR0, 0x2BFF),
    ("CSPAR1", CSPAR1, 0x03AF),
)

# A status poll's least time: one read, three clocks (MC68331UM 4.5.2)
# and the flash selects' one wait state (CSOR DSACK 0001, Table D-12),
# so that a limit of T * F / POLL_CLOCKS_MIN polls lasts at least T.
POLL_CLOCKS_MIN = 4
# The passes each word of a run may take (session.STEP_CLOCKS_MAX each):
# the scan, the compare, the command and its check.
PASSES_PER_WORD = 4
# The limits on a part's operations: a byte's program, 300 us at most,
# and a sector's erase, 15 s at most excluding the preprogram of up to
# 16384 bytes at 300 us each (Am29F010B, Erase and Programming
# Performance, p. 28), each rounded up.
PROGRAM_TIME = 0.001
ERASE_TIME = 25.0


# The selects whose decode hazards() judges: the flash's and the RAM's.
SELECTS = ("CSBOOT", "CS0", "CS1", "CS2", "CS3", "CS6", "CS7")
# CSBAR: the base in bits 15-3 as ADDR23-11, the block size in 2-0,
# 2 KiB << BLKSZ but 1 MiB for 111 (MC68331UM D.3.25, Table D-11).
CSBAR_BASE_MASK, CSBAR_BASE_SHIFT, CSBAR_BLOCK_MASK = 0xFFF8, 8, 0x7
BLOCK_SIZES = (0x800, 0x2000, 0x4000, 0x10000, 0x20000, 0x40000, 0x80000, 0x100000)
# CSOR: BYTE in 14-13, 00 disabled; R/W in 12-11, 01 read, 10 write,
# 11 both (D.3.26, Table D-12).
CSOR_BYTE_SHIFT, CSOR_RW_SHIFT, FIELD_MASK = 13, 11, 0x3
RW_READ, RW_WRITE = 0x1, 0x2

class Hazard(Enum):
    """What a chip-select decode can do wrong to the flash."""

    # a flash read select asserted on writes: output enable during a
    # write cycle, the parts driving the bus against the CPU
    READ_SELECT_WRITES = "a flash read select asserts on writes"
    # a flash select over the other pair: CSBOOT's 1 MiB at reset puts
    # pair 1 at 0x40000 (bench, 2026-11-21)
    MIRROR = "a flash select reaches outside its pair"
    READ_OVERLAP = "two selects drive a flash read"
    WRITE_OVERLAP = "two selects take a flash write"


def decode(registers: dict[int, int]) -> dict[str, tuple[int, int, int]]:
    """Each enabled select of SELECTS: (base, end, R/W field)."""
    enabled = {}
    for name in SELECTS:
        bar, option = (CSBARBT, CSORBT) if name == "CSBOOT" else (csbar(int(name[2:])), csor(int(name[2:])))
        if name in CSPAR_FIELDS:
            register, shift = CSPAR_FIELDS[name]
            if not registers[register] >> shift & CSPAR_CHIP_SELECT:
                continue
        value = registers[option]
        if not value >> CSOR_BYTE_SHIFT & FIELD_MASK:
            continue
        base = (registers[bar] & CSBAR_BASE_MASK) << CSBAR_BASE_SHIFT
        enabled[name] = (base, base + BLOCK_SIZES[registers[bar] & CSBAR_BLOCK_MASK], value >> CSOR_RW_SHIFT & FIELD_MASK)
    return enabled


def hazards(registers: dict[int, int]) -> set[tuple[Hazard, frozenset[str]]]:
    """The decode's hazards in the flash's space, each with its selects."""
    found = set()
    selects = {name: (max(base, 0), min(end, FLASH_SIZE), rw) for name, (base, end, rw) in decode(registers).items()}
    selects = {name: span for name, span in selects.items() if span[0] < span[1]}
    for name, (base, end, rw) in selects.items():
        if name in READ_SELECTS and rw & RW_WRITE:
            found.add((Hazard.READ_SELECT_WRITES, frozenset([name])))
        pair = READ_SELECTS.get(name, WRITE_SELECTS.get(name))
        if pair is not None and (base < pair * PAIR_SIZE or end > (pair + 1) * PAIR_SIZE):
            found.add((Hazard.MIRROR, frozenset([name])))
    names = sorted(selects)
    for index, one in enumerate(names):
        for other in names[index + 1 :]:
            (base1, end1, rw1), (base2, end2, rw2) = selects[one], selects[other]
            if base1 < end2 and base2 < end1:
                if rw1 & rw2 & RW_READ:
                    found.add((Hazard.READ_OVERLAP, frozenset([one, other])))
                if rw1 & rw2 & RW_WRITE:
                    found.add((Hazard.WRITE_OVERLAP, frozenset([one, other])))
    return found


def check_image(image: bytes) -> None:
    """Refuses an image that is not the whole flash."""
    if len(image) != FLASH_SIZE:
        raise Refused(f"the image is {len(image)} bytes, not {FLASH_SIZE}")


def lane_sum_report(image: bytes) -> list[str]:
    """Whether each LANE_SUM_SPANS span's lane sums hold, and what it
    means if one does not: the boot check fails and the unit boots into
    the installer, not the primary (docs/firmware/restart.md, "The
    installer", Boot check)."""
    lines = []
    for start, end in LANE_SUM_SPANS:
        computed, stored = lane_sums(image, start, end)
        verdict = "hold" if computed == stored else f"DO NOT HOLD: computed {computed}, stored {stored}"
        lines.append(f"image lane sums of {start:#x}-{end:#x} {verdict}")
    if any("DO NOT HOLD" in line for line in lines):
        lines.append("WARNING: an image whose lane sums fail boots into the installer, not the primary")
    return lines


def with_lane_sums(image: bytes) -> bytes:
    """image with each LANE_SUM_SPANS span's stored sums made to hold."""
    fixed = bytearray(image)
    for start, end in LANE_SUM_SPANS:
        (even, odd), _ = lane_sums(fixed, start, end)
        fixed[end - STORED_SIZE : end] = bytes([even >> BYTE_BITS, odd >> BYTE_BITS, even & BYTE_MASK, odd & BYTE_MASK])
    return bytes(fixed)


def plan(current: bytes, image: bytes) -> list[int]:
    """The sector pairs where current and image differ."""
    return [
        base
        for base in range(0, FLASH_SIZE, SECTOR_PAIR_SIZE)
        if current[base : base + SECTOR_PAIR_SIZE] != image[base : base + SECTOR_PAIR_SIZE]
    ]


def differing_ranges(one: bytes, other: bytes) -> list[tuple[int, int]]:
    """The ranges [start, end) where two images' bytes differ."""
    ranges: list[tuple[int, int]] = []
    for at, (a, b) in enumerate(zip(one, other, strict=True)):
        if a != b:
            if ranges and ranges[-1][1] == at:
                ranges[-1] = (ranges[-1][0], at + 1)
            else:
                ranges.append((at, at + 1))
    return ranges


@dataclass
class Options:
    """any_entry_state: go on from a reset entry whose SIM is not a fresh
    reset's; dry_run: stop after the dump, reporting the plan;
    identify_only: likewise after identify;
    program_time and erase_time: the routine's limits, seconds."""

    any_entry_state: bool = False
    dry_run: bool = False
    identify_only: bool = False
    program_time: float = PROGRAM_TIME
    erase_time: float = ERASE_TIME


@dataclass
class Report:
    """What a run did: the dump's SHA-256 (the flash as found),
    the sector pairs it erased and programmed, the flash's SHA-256 at
    the end, and where it still differs from the image."""

    dump_sha256: str = ""
    plan: list[int] = field(default_factory=list)
    done: list[int] = field(default_factory=list)
    final_sha256: str = ""
    differing: list[tuple[int, int]] = field(default_factory=list)


class FlashSession(Session):
    """One reset entry's work on a target: the set-up, then calls into
    the routine.  chip_selects is the order set_up writes them in."""

    poll_clocks = POLL_CLOCKS_MIN

    def __init__(
        self,
        target: Target,
        routine: Routine,
        log: Callable[[str], None] = print,
        options: Options | None = None,
        chip_selects: tuple[tuple[str, int, int], ...] = CHIP_SELECTS,
        write_sypcr: bool = True,
    ):
        self.options = options or Options()
        super().__init__(target, routine, log, self.options.any_entry_state, write_sypcr)
        self.chip_selects = chip_selects
        self.selected = False

    def set_up(self) -> None:
        """Steps 1-4."""
        registers = self.enter()
        for name in SELECTS[1:]:
            number = int(name[2:])
            registers[csbar(number)] = self.read(csbar(number), 2)
            registers[csor(number)] = self.read(csor(number), 2)
        self.disable_watchdog()
        before = hazards(registers)
        for name, address, value in self.chip_selects:
            registers[address] = value
            after = hazards(registers)
            added = after - before
            if added:
                raise Refused(f"writing {name} {value:#06x} adds {sorted((h.value, sorted(s)) for h, s in added)}")
            self.write_select(name, address, value)
            before = after
        if before:
            raise Refused(f"the chip selects leave {sorted((h.value, sorted(s)) for h, s in before)}")
        self.selected = True
        self.load_routine()

    def call(self, operation: int, address: int, count: int, floor: int, polls: int, steps: int) -> Result:
        """One call: operation at address over count words of BUFFER,
        polls the poll limit; steps the most polls and passes it can
        take, for the host's own timeout."""
        return self.invoke(
            (("D0", operation), ("A0", address), ("A1", BUFFER), ("D1", count), ("D2", floor), ("D3", polls)),
            steps,
        )

    def identify(self) -> dict[int, int]:
        """Step 5: both pairs' codes checked; each sector pair's
        protection word, by its base."""
        protection = {}
        for base in (self.routine.PAIR_1_BASE, self.routine.PAIR_2_BASE):
            self.call(self.routine.OPERATION_IDENTIFY, base, 0, 0, 1, IDENTITY_WORDS)
            words = self.target.read_block(BUFFER, IDENTITY_WORDS * WORD)
            codes = [int.from_bytes(words[at : at + WORD], "big") for at in range(0, len(words), WORD)]
            self.log(f"pair at {base:#x}: manufacturer {codes[0]:#06x}, device {codes[1]:#06x}, protection {codes[2:]}")
            if codes[:2] != [AMD_BOTH, AM29F010B_BOTH]:
                raise Refused(f"pair at {base:#x} is not two AMD Am29F010s: {codes[0]:#06x} {codes[1]:#06x}")
            for index, word in enumerate(codes[2:]):
                protection[base + index * SECTOR_PAIR_SIZE] = word
        return protection

    def write_pair(self, base: int, data: bytes) -> None:
        """Step 7 for one sector pair: erase, program, verify."""
        routine = self.routine
        words = len(data) // WORD
        polls = self.limit(self.options.erase_time)
        self.call(routine.OPERATION_ERASE, base, 0, FLOOR, polls, polls + words * PASSES_PER_WORD)
        self.log(f"sector pair {base:#07x} erased")
        self.target.write_block(BUFFER, data)
        if self.target.read_block(BUFFER, len(data)) != data:
            raise Failed(f"the buffer does not read back for {base:#x}")
        polls = self.limit(self.options.program_time)
        self.call(routine.OPERATION_PROGRAM, base, words, FLOOR, polls, words * (polls + PASSES_PER_WORD))
        self.log(f"sector pair {base:#07x} programmed")
        self.call(routine.OPERATION_VERIFY, base, words, FLOOR, 1, words * PASSES_PER_WORD)
        self.log(f"sector pair {base:#07x} verified")

    def reset_flash(self) -> None:
        """Both pairs to reading array data, through the write selects."""
        for base in (self.routine.PAIR_1_BASE, self.routine.PAIR_2_BASE):
            self.target.write_memory(base, WORD, self.routine.READ_RESET)


def flash(target: Target, image: bytes, options: Options | None = None, routine: Routine | None = None,
          log: Callable[[str], None] = print, session: FlashSession | None = None) -> Report:
    """The whole procedure (this module's docstring); a Report, or
    Refused or Failed.  session: one made to differ from the default,
    for a test."""
    options = options or Options()
    routine = routine or Routine.load(symbols(ROUTINE_NAME))
    check_image(image)
    for line in lane_sum_report(image):
        log(line)
    report = Report()
    session = session or FlashSession(target, routine, log, options)
    try:
        session.set_up()
        # a dry run sends the flash no command, not even autoselect
        protection = {} if options.dry_run else session.identify()
        dump = target.read_block(0, FLASH_SIZE)
        report.dump_sha256 = hashlib.sha256(dump).hexdigest()
        log(f"dump SHA-256 {report.dump_sha256}")
        report.plan = plan(dump, image)
        log(f"sector pairs to write: {', '.join(f'{base:#x}' for base in report.plan) or 'none'}")
        protected = [base for base in report.plan if protection.get(base, UNPROTECTED_BOTH) != UNPROTECTED_BOTH]
        if options.dry_run or options.identify_only:
            if protected:
                log(f"sector pairs to write that are protected: {', '.join(f'{base:#x}' for base in protected)}")
            return report
        if protected:
            raise Refused(f"sector pairs to write are protected: {', '.join(f'{base:#x}' for base in protected)}")
        for base in report.plan:
            session.write_pair(base, image[base : base + SECTOR_PAIR_SIZE])
            report.done.append(base)
            log(f"sector pair {base:#x} written")
        final = target.read_block(0, FLASH_SIZE)
        report.final_sha256 = hashlib.sha256(final).hexdigest()
        log(f"flash SHA-256 {report.final_sha256}")
        report.differing = differing_ranges(final, image)
        if report.differing:
            raise Failed(f"the flash differs from the image at {', '.join(f'{a:#x}-{b:#x}' for a, b in report.differing)}")
        log(f"the flash is the image, SHA-256 {hashlib.sha256(image).hexdigest()}")
        return report
    except (TargetError, Failed, Refused) as error:
        if isinstance(error, TargetTimeout):
            # the routine still runs: the host touches nothing more
            log("the routine did not return: reset the target before anything else")
        elif session.selected:
            try:
                session.reset_flash()
            except TargetError as reset_error:
                log(f"read/reset after the failure failed too: {reset_error}")
        if isinstance(error, (Busy, TargetTimeout)):
            log("a part may still be erasing or programming: poll it before trusting a read")
        if isinstance(error, TargetError):
            raise Failed(f"target: {error}") from error
        raise


# What a bench run ends in, said last: the host never resumes the CPU.
STOPPED = "the CPU is stopped in background mode; the firmware has not run, and this tool does not run it"
UNKNOWN_STATE = "the target failed: the CPU may be running; reset the unit into BDM before anything else"


def arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    modes = parser.add_mutually_exclusive_group(required=True)
    modes.add_argument("--plan", nargs=2, metavar=("CURRENT", "IMAGE"), help="offline: the sector pairs a run would write")
    modes.add_argument("--dry-run", action="store_true", help="set-up, dump and plan: no flash command, no code run")
    modes.add_argument("--identify", action="store_true", help="the dry run and the routine's identify")
    modes.add_argument("--write", action="store_true", help="the whole procedure")
    targets = parser.add_mutually_exclusive_group()
    targets.add_argument("--pod", metavar="POD", help="the pod, as mc683xx_bdm.Pod names it: usb, usb:SERIAL")
    targets.add_argument("--model", metavar="FLASH", type=Path, help="the modeled board, its flash holding FLASH")
    parser.add_argument("--image", type=Path, help="the image to program")
    parser.add_argument(
        "--any-entry-state",
        action="store_true",
        help="go on from a reset entry whose SIM is not a fresh reset's, reporting what it read",
    )
    parsed = parser.parse_args()
    bench_options = (
        ("--pod or --model", parsed.pod or parsed.model),
        ("--image", parsed.image),
        ("--any-entry-state", parsed.any_entry_state),
    )
    if parsed.plan:
        given = [name for name, value in bench_options if value]
        if given:
            parser.error(f"--plan touches no target, so takes no {', '.join(given)}")
    else:
        for name, value in bench_options[:2]:
            if not value:
                parser.error(f"{name} is required")
    return parsed


def bench(parsed: argparse.Namespace, image: bytes, routine: Routine) -> None:
    """A run on the target parsed names, ending in what it left."""
    options = Options(
        any_entry_state=parsed.any_entry_state,
        dry_run=parsed.dry_run,
        identify_only=parsed.identify,
    )
    if parsed.model:
        from am29f010 import BoardFlash
        from model_target import ModelTarget, timing

        opened = contextlib.nullcontext(ModelTarget(BoardFlash.from_image(parsed.model.read_bytes(), timing())))
    else:
        opened = PodTarget.open(parsed.pod)
    try:
        with opened as target:
            report = flash(target, image, options, routine)
    except Failed as error:
        print(f"FAILED: {error}")
        raise SystemExit(UNKNOWN_STATE if isinstance(error.__cause__, TargetError) else STOPPED) from error
    except TargetError as error:
        # flash() makes its own TargetErrors Failed: this is the pod's
        # opening or closing
        raise SystemExit(f"pod: {error}") from error
    except Refused as error:
        print(f"refused: {error}")
        raise SystemExit(STOPPED) from error
    if parsed.write:
        print(f"success: the flash is the image, SHA-256 {report.final_sha256}")
    print(STOPPED)


def main() -> None:
    parsed = arguments()
    paths = parsed.plan or [parsed.image]
    try:
        *current, image = (Path(path).read_bytes() for path in paths)
        check_image(image)
        if parsed.plan:
            check_image(current[0])
            print("\n".join(lane_sum_report(image)))
            pairs = plan(current[0], image)
            print("\n".join(f"{base:#07x}" for base in pairs) or "nothing to write")
            return
        try:
            routine = Routine.load(symbols(ROUTINE_NAME))
        except OSError as error:
            raise Refused(f"no routine, which make bdm-routine builds: {error}") from error
    except (Refused, OSError) as error:
        raise SystemExit(f"refused: {error}") from error
    bench(parsed, image, routine)


if __name__ == "__main__":
    main()
