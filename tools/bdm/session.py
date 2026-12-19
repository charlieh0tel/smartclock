"""What every tool here does from a reset entry, through any Target
(target.py): read and check the SIM's entry state, turn the watchdog
off, write chip selects with a read-back, load a routine and a vector
table into RAM, and call the routine (tools/bdm/README.md, "The shared
session").  The flash programmer (flash_host.py) and the EEPROM tool
(eeprom_host.py) each add their own selects and calls.

Each step's failure is fatal, never retried.  The session never sets PC
outside the routine: it has no way to start the firmware.
"""

import json
import math
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

from target import Entry, Target

# Where build_routine.py writes each routine: NAME.bin, NAME.json.
ROUTINE_FOLDER = Path(__file__).resolve().parents[2] / "target" / "bdm"

# RAM, the CS0/CS2/CS3 block, all of it free since the firmware never
# runs; the vector table and routine above the firmware's preserved
# region and crash record, 0x100000-0x100bcb, left for inspection
# (docs/firmware/structures.md, "The preserved region"); the stack
# below RAM's top by STACK_SLACK, so that a handler reading past a
# short frame stays in RAM.
RAM_BASE, RAM_END = 0x100000, 0x110000
VECTOR_TABLE = 0x101000
ROUTINE = 0x101400
BUFFER = 0x102000
STACK_SLACK = 0x100
STACK_TOP = RAM_END - STACK_SLACK
WORD = 2
# The vector table: 256 longs (MC68331UM 5.9.1).
VECTORS, VECTOR_SIZE = 256, 4
# SR for a call: supervisor, interrupts masked to level 7, no trace
# (MC68331UM 5.2.4.1).  Level 7 is not maskable; a level 7 interrupt goes
# to the vector table like any exception.
SR_SUPERVISOR_MASKED = 0x2700
# BGND, $4AFA, one word (MC68331UM 5.10.2.2.2): after the routine's,
# PC is its address plus this (target.py, read_register).
BGND_SIZE = 2
# An exception's format and vector word holds the vector's offset in
# bits 11-0 (CPU32RM 6.4).
VECTOR_OFFSET_MASK = 0x0FFF
BYTE_BITS = 8

# The SIM's registers, MM set (MC68331UM Table D-3).
SIMCR = 0xFFFA00
SYNCR = 0xFFFA04
SYPCR = 0xFFFA21
CSPAR0, CSPAR1 = 0xFFFA44, 0xFFFA46
CSBARBT, CSORBT = 0xFFFA48, 0xFFFA4A
CSBAR_FIRST, CS_STRIDE, CSOR_OFFSET = 0xFFFA4C, 4, 2


def csbar(select: int) -> int:
    return CSBAR_FIRST + CS_STRIDE * select


def csor(select: int) -> int:
    return csbar(select) + CSOR_OFFSET


# SIMCR's MM: the modules at $FFF000 (MC68331UM D.3.1), which every
# address here assumes.
SIMCR_MM = 0x0040
# The SIM registers read and reported at entry, each with a fresh
# reset's value, as the bench unit read it at a reset entry on
# 2026-11-21 and as MC68331UM D.3.12 and D.3.23-D.3.26 give the reset
# values for its DATA pins: SYPCR still unwritten (it is write-once),
# CSBOOT over 1 MiB for reads and writes, every pin a 16-bit select.
# Any other is refused unless told (any_entry_state).
ENTRY_STATE = (
    ("SYPCR", SYPCR, 1, 0x80),
    ("CSPAR0", CSPAR0, 2, 0x3FFF),
    ("CSPAR1", CSPAR1, 2, 0x03FF),
    ("CSBARBT", CSBARBT, 2, 0x0007),
    ("CSORBT", CSORBT, 2, 0x7B70),
)
# SYPCR, written once (MC68331UM D.3.12): SWE 0, the watchdog off, which
# would otherwise reset the CPU 2^9 crystal periods (16 ms) into the
# routine, SWP being 0 on this board (bench SYPCR $80; Table D-6); HME
# 0; BME 1, so that a cycle no select answers ends in a bus error, and
# so through the vector table to BGND, not a hang; BMT 00, 64 clocks,
# well past the selects' wait states.
SYPCR_VALUE = 0x04
# CSPAR fields: each pin's two bits, 10 an 8-bit chip select, 11 a
# 16-bit one (MC68331UM D.3.23, D.3.24, Table D-10); CSBOOT's pin is
# always CSBOOT.
CSPAR_FIELDS = {
    "CS0": (CSPAR0, 2), "CS1": (CSPAR0, 4), "CS2": (CSPAR0, 6), "CS3": (CSPAR0, 8),
    "CS6": (CSPAR1, 0), "CS7": (CSPAR1, 2), "CS9": (CSPAR1, 6),
}
CSPAR_FIELD_MASK = 0x3
CSPAR_CHIP_SELECT = 0x2
CSPAR_8_BIT, CSPAR_16_BIT = 0x2, 0x3
# The RAM's selects as the 58503A 3704's boot code writes them, and every
# image's primary (docs/firmware/chip-selects.md): 64 KiB at 0x100000,
# CS0 reading both bytes, CS2 writing the upper and CS3 the lower, each
# pin a 16-bit select.
RAM_SELECTS = (
    ("CSBAR0", csbar(0), 0x1003),
    ("CSOR0", csor(0), 0x6830),
    ("CSBAR2", csbar(2), 0x1003),
    ("CSOR2", csor(2), 0x5030),
    ("CSBAR3", csbar(3), 0x1003),
    ("CSOR3", csor(3), 0x3030),
)

# The clock: the 32.768 kHz crystal (docs/firmware/restart.md) through
# the synthesizer, F = Fref * 4(Y + 1) * 2^(2W + X) (MC68331UM 4.3.2,
# D.3.3); the session leaves SYNCR at its reset value.
REFERENCE_HZ = 32768
SYNCR_W, SYNCR_X, SYNCR_Y_SHIFT, SYNCR_Y_MASK = 0x8000, 0x4000, 8, 0x3F
# An upper bound on the clocks between two steps of a routine, a poll
# or a pass over one datum, which the tests hold mc683xx's count to.
STEP_CLOCKS_MAX = 100
# Time beyond the routine's own bound that the host waits for it: a
# pod's latency.
WAIT_MARGIN = 1.0


# What a tool says when the target failed under it.
UNKNOWN_STATE = "the target failed: the CPU may be running; reset the unit into BDM before anything else"


class Refused(Exception):
    """A precondition failed: the procedure stops, the part as it was
    unless the message says otherwise."""


class Failed(Exception):
    """The target or the routine failed mid-procedure."""


class Busy(Failed):
    """The routine gave up on a part still busy writing, whose reads
    are not yet its contents."""


@dataclass
class Routine:
    """A routine assembled (build_routine.py): its bytes, its labels'
    offsets and its constants."""

    code: bytes
    labels: dict[str, int]
    constants: dict[str, int]

    @staticmethod
    def load(symbols: Path) -> "Routine":
        table = json.loads(symbols.read_text())
        code = symbols.with_suffix(".bin").read_bytes()
        if len(code) != table["size"]:
            raise Refused(f"{symbols}: the routine is {len(code)} bytes, not {table['size']}")
        return Routine(code, table["labels"], table["constants"])

    def __getattr__(self, name: str) -> int:
        try:
            return self.constants[name]
        except KeyError:
            raise AttributeError(name) from None

    def status_name(self, status: int) -> str:
        names = [name for name, value in self.constants.items() if name.startswith("STATUS_") and value == status]
        return names[0] if names else f"status {status}"


def symbols(name: str) -> Path:
    """Where build_routine.py writes the routine name's symbols."""
    return ROUTINE_FOLDER / f"{name}.json"


@dataclass
class Result:
    """A call's outputs, every routine's: D0 the status, A0 the address,
    D1 the value read there and D2 the one expected."""

    status: int
    address: int
    observed: int
    expected: int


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


def system_hz(syncr: int) -> int:
    w = 1 if syncr & SYNCR_W else 0
    x = 1 if syncr & SYNCR_X else 0
    return REFERENCE_HZ * 4 * ((syncr >> SYNCR_Y_SHIFT & SYNCR_Y_MASK) + 1) * 2 ** (2 * w + x)


class Session:
    """One reset entry's work on a target: the set-up's steps, then calls
    into the routine.  poll_clocks is the least time a routine's poll
    takes, which limit() turns seconds into polls by; value_size the
    bytes of the values a call returns in D1 and D2."""

    poll_clocks = 1
    value_size = WORD

    def __init__(
        self,
        target: Target,
        routine: Routine,
        log: Callable[[str], None] = print,
        any_entry_state: bool = False,
        write_sypcr: bool = True,
    ):
        self.target = target
        self.routine = routine
        self.log = log
        self.any_entry_state = any_entry_state
        self.write_sypcr = write_sypcr
        self.hz = 0

    def read(self, address: int, width: int) -> int:
        return self.target.read_memory(address, width)

    def enter(self) -> dict[int, int]:
        """Reset into BDM; read and report the SIM's entry state, refusing
        anything but a fresh reset's unless any_entry_state.  The
        registers of ENTRY_STATE as read, by address."""
        self.target.reset_into_bdm()
        simcr = self.read(SIMCR, 2)
        self.log(f"SIMCR {simcr:#06x} at entry")
        if not simcr & SIMCR_MM:
            raise Refused(f"SIMCR {simcr:#06x}: the modules are not at $FFF000")
        registers = {address: self.read(address, width) for _, address, width, _ in ENTRY_STATE}
        self.log("at entry " + ", ".join(f"{name} {registers[address]:#0{2 + 2 * width}x}" for name, address, width, _ in ENTRY_STATE))
        if not self.any_entry_state:
            for name, address, width, expected in ENTRY_STATE:
                if registers[address] != expected:
                    raise Refused(f"{name} reads {registers[address]:#x} at entry, not a fresh reset's {expected:#x}")
        return registers

    def disable_watchdog(self) -> None:
        """SYPCR's one write, read back, unless write_sypcr is off."""
        if not self.write_sypcr:
            return
        self.target.write_memory(SYPCR, 1, SYPCR_VALUE)
        sypcr = self.read(SYPCR, 1)
        if sypcr != SYPCR_VALUE:
            raise Refused(f"SYPCR reads {sypcr:#04x} after writing {SYPCR_VALUE:#04x}")

    def write_select(self, name: str, address: int, value: int) -> None:
        """A chip-select register written and read back."""
        self.target.write_memory(address, 2, value)
        back = self.read(address, 2)
        if back != value:
            raise Refused(f"{name} reads {back:#06x} after writing {value:#06x}")

    def load_routine(self) -> None:
        """The clock read, then the vector table, every vector the
        routine's exception entry, and the routine into RAM, each read
        back."""
        self.hz = system_hz(self.read(SYNCR, 2))
        self.log(f"system clock {self.hz} Hz")
        code = self.routine.code
        table = b"".join((ROUTINE + self.routine.labels["exception"]).to_bytes(VECTOR_SIZE, "big") for _ in range(VECTORS))
        for address, data in ((VECTOR_TABLE, table), (ROUTINE, code + bytes(len(code) % WORD))):
            self.target.write_block(address, data)
            if self.target.read_block(address, len(data)) != data:
                raise Refused(f"RAM at {address:#x} does not read back")

    def limit(self, seconds: float) -> int:
        """A poll limit that lasts at least seconds."""
        return math.ceil(seconds * self.hz / self.poll_clocks)

    def invoke(self, inputs: tuple[tuple[str, int], ...], steps: int) -> Result:
        """One call with the routine's inputs, each register written and
        read back; steps the most polls and passes it can take, for the
        host's own timeout.  The Result, or Failed (Busy for a time-out)
        for any status but STATUS_OK."""
        target = self.target
        for name, value in (
            *inputs,
            ("SR", SR_SUPERVISOR_MASKED),
            ("VBR", VECTOR_TABLE),
            ("A7", STACK_TOP),
            ("PC", ROUTINE + self.routine.labels["entry"]),
        ):
            target.write_register(name, value)
            if target.read_register(name) != value:
                raise Failed(f"{name} does not read back {value:#x}")
        target.go()
        timeout = steps * STEP_CLOCKS_MAX / self.hz + WAIT_MARGIN
        entry = target.wait_for_bdm(timeout)
        pc = target.read_register("PC")
        if entry != Entry.BACKGROUND or pc != ROUTINE + self.routine.labels["halt"] + BGND_SIZE:
            raise Failed(f"background mode entered by {entry.value} with PC {pc:#x}, not after the routine's BGND")
        mask = (1 << BYTE_BITS * self.value_size) - 1
        result = Result(
            target.read_register("D0"),
            target.read_register("A0"),
            target.read_register("D1") & mask,
            target.read_register("D2") & mask,
        )
        if result.status == self.routine.STATUS_EXCEPTION:
            raise Failed(
                f"exception, vector {(target.read_register('D1') & VECTOR_OFFSET_MASK) // VECTOR_SIZE}, PC {result.address:#x},"
                f" fault address {target.read_register('D2'):#x}"
            )
        if result.status != self.routine.STATUS_OK:
            failure = Busy if result.status == self.routine.STATUS_TIMEOUT else Failed
            digits = 2 + 2 * self.value_size
            raise failure(
                f"{self.routine.status_name(result.status)} at {result.address:#x}:"
                f" read {result.observed:#0{digits}x}, expected {result.expected:#0{digits}x}"
            )
        return result
