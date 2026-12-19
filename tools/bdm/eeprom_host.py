# /// script
# requires-python = ">=3.11"
# ///
"""Reads and writes a SmartClock's EEPROM over BDM, through any Target
(target.py), whatever firmware the flash holds: from a reset entry it
sets the EEPROM's chip select as the firmware's own start-up does,
reads the part over the pod, and writes it with the routine of
eeprom_routine.S (tools/bdm/README.md, "The EEPROM tool").

It writes what it is given: it judges nothing of the file's content.
It never starts the firmware: it ends with the CPU in background mode,
the unit to be reset by the person.
"""

import sys
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "firmware"))
from session import (  # noqa: E402
    BUFFER,
    CSPAR0,
    CSPAR1,
    CSPAR_8_BIT,
    CSPAR_16_BIT,
    CSPAR_FIELD_MASK,
    CSPAR_FIELDS,
    RAM_SELECTS,
    WORD,
    Refused,
    Routine,
    Session,
    csbar,
    csor,
)
from synthetic_eeprom import EEPROM_BASE, EEPROM_SIZE  # noqa: E402
from target import Target  # noqa: E402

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

    def __init__(
        self,
        target: Target,
        routine: Routine,
        log: Callable[[str], None] = print,
        any_entry_state: bool = False,
        write_sypcr: bool = True,
    ):
        super().__init__(target, routine, log, any_entry_state, write_sypcr)
        self.loaded = False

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
            self.loaded = True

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
