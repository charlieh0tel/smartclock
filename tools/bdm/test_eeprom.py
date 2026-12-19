# /// script
# requires-python = ">=3.12"
# dependencies = ["mc683xx==0.9.4"]
# ///
"""Tests of the BDM EEPROM tool on the model target: mc683xx's MC68331,
its BDM and SIM, and the stock AT28C64B on CS9 (board_target.py,
eeprom_board.toml).  mc683xx is pinned as test_flash.py pins it.

    uv run -q tools/bdm/test_eeprom.py

`make test-bdm` runs it.
"""

import re
import sys
import tempfile
import unittest
from pathlib import Path

import mc683xx

import build_routine
import session
from board_target import BoardTarget
from eeprom_host import PASSES_PER_BYTE, POLL_CLOCKS_MIN, ROUTINE_NAME, EepromSession
from session import BUFFER, Busy, Failed, Routine
from target import TargetError

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "firmware"))
from synthetic_eeprom import EEPROM_BASE, EEPROM_SIZE  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
EEPROMS = ROOT / "third_party" / "firmware" / "images" / "eeprom"
# The bench 58503A's dump, of the 3704 layout; the bench Z3801A's, of
# the 3543 layout.
DUMP_58503A = EEPROMS / "58503a-3710A01056-eeprom.bin"
DUMP_Z3801A = EEPROMS / "z3801a-3542A01548-eeprom.bin"
# The firmware's constants, where the routine's must agree with them.
RECORDS_H = ROOT / "third_party" / "firmware" / "rewritten" / "common" / "records.h"
# A tWC short enough to keep the runs short, in microseconds.
SHORT_WRITE_CYCLE_US = 500
SHORT_WRITE_CYCLE = SHORT_WRITE_CYCLE_US * 1e-6
# tBLC at most (AT28C64B, Table 6-4), seconds.
BYTE_LOAD = 150e-6
PAGE_SIZE = 64
# DATA polling's bit and the toggle bit (AT28C64B, 6.4, 6.5).
DATA_POLLING, TOGGLE_BIT = 0x80, 0x40

# The routine, assembled afresh.
ROUTINE = Routine.load(build_routine.build(ROUTINE_NAME))


def quiet(_: str) -> None:
    pass


def eeprom_session(target: BoardTarget, load: bool = True, **keywords) -> EepromSession:
    """target's set-up from a reset entry: the watchdog off, the
    selects set and, if load, the routine loaded."""
    built = EepromSession(target, ROUTINE, quiet, **keywords)
    built.set_up(load)
    return built


def select_eeprom(target: BoardTarget) -> None:
    eeprom_session(target, load=False)


def changed(data: bytes, start: int, end: int) -> bytes:
    """data with every byte from start to end inverted."""
    return data[:start] + bytes(byte ^ 0xFF for byte in data[start:end]) + data[end:]


class EepromFile:
    """A temporary folder holding EEPROM images for a test."""

    def __init__(self, test: unittest.TestCase):
        folder = tempfile.TemporaryDirectory()
        test.addCleanup(folder.cleanup)
        self.path = Path(folder.name)

    def image(self, data: bytes, name: str = "eeprom.bin") -> Path:
        path = self.path / name
        path.write_bytes(data)
        return path


class Model(unittest.TestCase):
    """The model target itself: what the stock part does under a host."""

    def setUp(self):
        self.files = EepromFile(self)

    def target(self, image: bytes | None = None, **keywords) -> BoardTarget:
        data = DUMP_58503A.read_bytes() if image is None else image
        return BoardTarget(self.files.image(data), **keywords)

    def test_reads_the_image(self):
        target = self.target(write_cycle_us=SHORT_WRITE_CYCLE_US)
        select_eeprom(target)
        self.assertEqual(target.read_block(EEPROM_BASE, EEPROM_SIZE), DUMP_58503A.read_bytes())
        self.assertEqual(target.eeprom(), DUMP_58503A.read_bytes())

    def test_page_loads_as_one_cycle_and_reads_poll(self):
        # host writes take no board time: a page's 64 loads are one cycle
        target = self.target(write_cycle_us=SHORT_WRITE_CYCLE_US)
        select_eeprom(target)
        page = EEPROM_BASE + 0x140
        data = bytes(range(0x80, 0x80 + PAGE_SIZE))
        for offset, byte in enumerate(data):
            target.write_memory(page + offset, 1, byte)
        reads = [target.read_memory(EEPROM_BASE, 1) for _ in range(2)]
        last = data[-1]
        for read in reads:
            self.assertEqual(read & DATA_POLLING, ~last & DATA_POLLING)
        self.assertNotEqual(reads[0] & TOGGLE_BIT, reads[1] & TOGGLE_BIT)
        with self.assertRaises(mc683xx.UnpeekableError):
            target.eeprom()
        target.board.run_for(seconds=BYTE_LOAD + SHORT_WRITE_CYCLE)
        self.assertEqual(target.eeprom()[0x140 : 0x140 + PAGE_SIZE], data)

    def test_host_loads_split_past_byte_load(self):
        # a round trip longer than tBLC: the second byte lands while the
        # first programs, and is not taken
        target = self.target(write_cycle_us=SHORT_WRITE_CYCLE_US, latency=2 * BYTE_LOAD)
        select_eeprom(target)
        before = target.read_block(EEPROM_BASE, EEPROM_SIZE)
        target.write_memory(EEPROM_BASE + 0x100, 1, before[0x100] ^ 0xFF)
        target.write_memory(EEPROM_BASE + 0x101, 1, before[0x101] ^ 0xFF)
        target.board.run_for(seconds=BYTE_LOAD + SHORT_WRITE_CYCLE)
        after = target.eeprom()
        self.assertEqual(after[0x100], before[0x100] ^ 0xFF)
        self.assertEqual(after[0x101], before[0x101])

    def test_another_pages_byte_dropped(self):
        target = self.target(write_cycle_us=SHORT_WRITE_CYCLE_US)
        select_eeprom(target)
        before = target.read_block(EEPROM_BASE, EEPROM_SIZE)
        target.write_memory(EEPROM_BASE + 0x13F, 1, before[0x13F] ^ 0xFF)
        target.write_memory(EEPROM_BASE + 0x140, 1, before[0x140] ^ 0xFF)
        target.board.run_for(seconds=BYTE_LOAD + SHORT_WRITE_CYCLE)
        after = target.eeprom()
        self.assertEqual((after[0x13F], after[0x140]), (before[0x13F] ^ 0xFF, before[0x140]))

    def test_protected_part_programs_nothing(self):
        target = self.target(write_cycle_us=SHORT_WRITE_CYCLE_US, protected=True)
        select_eeprom(target)
        before = target.read_block(EEPROM_BASE, EEPROM_SIZE)
        written = before[0x100] ^ 0xFF
        target.write_memory(EEPROM_BASE + 0x100, 1, written)
        # it still runs a cycle, polling
        self.assertEqual(target.read_memory(EEPROM_BASE + 0x100, 1) & DATA_POLLING, ~written & DATA_POLLING)
        target.board.run_for(seconds=BYTE_LOAD + SHORT_WRITE_CYCLE)
        self.assertEqual(target.eeprom(), before)

    def test_watchdog_counts_in_background_mode(self):
        # mc683xx's reset SIMCR leaves FRZSW clear: board time passing in
        # background mode runs the watchdog out unless SYPCR turns it off
        for write_sypcr, resets in ((False, True), (True, False)):
            with self.subTest(write_sypcr=write_sypcr):
                target = self.target(latency=1e-3)
                target.reset_into_bdm()
                if write_sypcr:
                    target.write_memory(session.SYPCR, 1, session.SYPCR_VALUE)
                reads = 20
                if resets:
                    with self.assertRaisesRegex(TargetError, "reset in background mode"):
                        for _ in range(reads):
                            target.read_memory(session.SIMCR, 2)
                else:
                    for _ in range(reads):
                        target.read_memory(session.SIMCR, 2)


class Routines(unittest.TestCase):
    """eeprom_routine.S on the model target."""

    def setUp(self):
        self.files = EepromFile(self)

    def target(self, image: bytes | None = None, **keywords) -> BoardTarget:
        keywords.setdefault("write_cycle_us", SHORT_WRITE_CYCLE_US)
        data = DUMP_58503A.read_bytes() if image is None else image
        return BoardTarget(self.files.image(data), **keywords)

    def test_built_position_independent(self):
        self.assertEqual(len(ROUTINE.code), ROUTINE.labels["routine_end"])
        self.assertIn("bgnd", (build_routine.FOLDER / f"{ROUTINE_NAME}.lst").read_text())

    def test_agrees_with_the_firmware(self):
        # the part's place and the firmware's page and tries
        firmware = {name: int(value) for name, value in re.findall(r"(EEPROM_\w+) = (\d+)u?;", RECORDS_H.read_text())}
        self.assertEqual((ROUTINE.EEPROM_BASE, ROUTINE.EEPROM_END), (EEPROM_BASE, EEPROM_BASE + EEPROM_SIZE))
        self.assertEqual((ROUTINE.PAGE_SIZE, ROUTINE.EEPROM_TRIES), (firmware["EEPROM_PAGE_SIZE"], firmware["EEPROM_TRIES"]))

    def test_whole_part(self):
        before, data = DUMP_58503A.read_bytes(), DUMP_Z3801A.read_bytes()
        target = self.target()
        written = eeprom_session(target).write(0, data, BYTE_LOAD + SHORT_WRITE_CYCLE)
        self.assertEqual(target.eeprom(), data)
        differing = sum(before[at : at + PAGE_SIZE] != data[at : at + PAGE_SIZE] for at in range(0, EEPROM_SIZE, PAGE_SIZE))
        self.assertEqual((written.pages, written.retries), (differing, 0))

    def test_whole_part_at_the_longest_write_cycle(self):
        # the data sheet's 10 ms tWC, the host's default poll limit
        target = self.target(write_cycle_us=10_000)
        data = changed(DUMP_58503A.read_bytes(), 0, EEPROM_SIZE)
        written = eeprom_session(target).write(0, data)
        self.assertEqual(target.eeprom(), data)
        self.assertEqual(written.pages, EEPROM_SIZE // PAGE_SIZE)

    def test_runs_across_page_boundaries(self):
        # partial first and last pages, one whole between: only the bytes
        # in the run change, their pages' others kept
        before = DUMP_58503A.read_bytes()
        for start, end, pages in ((0x13E, 0x1C3, 4), (0x100, 0x105, 1), (0x1FFF, 0x2000, 1), (0x0, 0x1, 1)):
            with self.subTest(start=start, end=end):
                target = self.target()
                expected = changed(before, start, end)
                written = eeprom_session(target).write(start, expected[start:end], BYTE_LOAD + SHORT_WRITE_CYCLE)
                self.assertEqual(target.eeprom(), expected)
                self.assertEqual(written.pages, pages)

    def test_equal_pages_skipped(self):
        before = DUMP_58503A.read_bytes()
        target = self.target()
        expected = changed(before, 0x1C0, 0x1C1)
        written = eeprom_session(target).write(0, expected, BYTE_LOAD + SHORT_WRITE_CYCLE)
        self.assertEqual((written.pages, written.retries), (1, 0))
        self.assertEqual(target.eeprom(), expected)

    def test_retries_after_a_failed_compare(self):
        # the first try's load reads one byte of the buffer wrong (the
        # compare before it stops at the page's first byte, which
        # differs); the page's compare fails and the second try writes
        # it right
        target = self.target()
        built = eeprom_session(target)
        expected = changed(DUMP_58503A.read_bytes(), 0x100, 0x140)
        wrong = BUFFER + 0x23
        reads = []

        def misread(pending: mc683xx.PendingRead, data: bytearray) -> None:
            reads.append(pending.address)
            if len(reads) == 1:
                data[0] ^= 0x01

        target.chip.add_pre_read_hook(misread, wrong, wrong + 1)
        written = built.write(0x100, expected[0x100:0x140], BYTE_LOAD + SHORT_WRITE_CYCLE)
        self.assertGreater(len(reads), 1)
        self.assertEqual((written.pages, written.retries), (1, 1))
        self.assertEqual(target.eeprom(), expected)

    def test_a_write_that_never_takes(self):
        # software data protection on: every try's cycle programs nothing
        before = DUMP_58503A.read_bytes()
        target = self.target(protected=True)
        built = eeprom_session(target)
        expected = changed(before, 0x100, 0x140)
        message = f"STATUS_MISMATCH at {EEPROM_BASE + 0x100:#x}: read {before[0x100]:#04x}, expected {expected[0x100]:#04x}"
        with self.assertRaisesRegex(Failed, message):
            built.write(0x100, expected[0x100:0x140], BYTE_LOAD + SHORT_WRITE_CYCLE)
        self.assertEqual(target.read_register("D4"), ROUTINE.EEPROM_TRIES - 1)
        self.assertEqual(target.eeprom(), before)

    def test_poll_limit_spent(self):
        # a part still programming when the limit runs out on every try
        target = self.target(write_cycle_us=10_000)
        built = eeprom_session(target)
        with self.assertRaisesRegex(Busy, f"STATUS_TIMEOUT at {EEPROM_BASE + 0x100:#x}"):
            built.write(0x100, bytes(PAGE_SIZE), 1e-4)

    def test_bad_arguments(self):
        target = self.target()
        built = eeprom_session(target)
        polls = built.limit(BYTE_LOAD + SHORT_WRITE_CYCLE)
        for address, count, limit in (
            (EEPROM_BASE - 1, 1, polls),  # below the part
            (EEPROM_BASE + EEPROM_SIZE, 1, polls),  # past it
            (EEPROM_BASE, 0, polls),  # no bytes
            (EEPROM_BASE + EEPROM_SIZE - 1, 2, polls),  # running past it
            (EEPROM_BASE, 1, 0),  # no polls
        ):
            with self.subTest(address=address, count=count, limit=limit), self.assertRaisesRegex(Failed, "STATUS_BAD_ARGUMENT"):
                built.invoke((("A0", address), ("A1", BUFFER), ("D1", count), ("D3", limit)), 1)
        self.assertEqual(target.eeprom(), DUMP_58503A.read_bytes())

    def test_exception_returns_through_vector_table(self):
        # CS9 turned off: the routine's first read of the part ends in a
        # bus error, which the bus monitor SYPCR enables gives
        target = self.target()
        built = eeprom_session(target)
        built.write_select("CSOR9", session.csor(9), 0)
        with self.assertRaisesRegex(Failed, rf"exception, vector 2, PC 0x10[0-9a-f]{{4}}, fault address {EEPROM_BASE + 0x100:#x}"):
            built.write(0x100, bytes(PAGE_SIZE))

    def test_clock_bounds(self):
        # the poll limit rests on POLL_CLOCKS_MIN, the host's wait on
        # STEP_CLOCKS_MAX: hold them to mc683xx's clocks
        target = self.target(write_cycle_us=10_000)
        built = eeprom_session(target)
        polls = []
        last = EEPROM_BASE + 0x100 + PAGE_SIZE - 1
        target.chip.add_read_hook(lambda access: polls.append(access.address) and None, last, last + 1)
        start = target.board.now
        built.write(0x100, bytes(PAGE_SIZE))
        clocks = (target.board.now - start) * built.hz // 10**12
        reads = len(polls)
        self.assertGreaterEqual(clocks / reads, POLL_CLOCKS_MIN)
        steps = reads + PAGE_SIZE * PASSES_PER_BYTE
        self.assertLessEqual(clocks, steps * session.STEP_CLOCKS_MAX)


if __name__ == "__main__":
    unittest.main()
