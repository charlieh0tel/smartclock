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

import sys
import tempfile
import unittest
from pathlib import Path

import mc683xx

import session
from board_target import BoardTarget
from target import TargetError

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "firmware"))
from synthetic_eeprom import EEPROM_BASE, EEPROM_SIZE  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
EEPROMS = ROOT / "third_party" / "firmware" / "images" / "eeprom"
# The bench 58503A's dump, of the 3704 layout; the bench Z3801A's, of
# the 3543 layout.
DUMP_58503A = EEPROMS / "58503a-3710A01056-eeprom.bin"
DUMP_Z3801A = EEPROMS / "z3801a-3542A01548-eeprom.bin"
# A tWC short enough to keep the runs short, in microseconds.
SHORT_WRITE_CYCLE_US = 500
# tBLC at most (AT28C64B, Table 6-4), seconds.
BYTE_LOAD = 150e-6
PAGE_SIZE = 64
# DATA polling's bit and the toggle bit (AT28C64B, 6.4, 6.5).
DATA_POLLING, TOGGLE_BIT = 0x80, 0x40
# CS9 as the boot code sets it (docs/firmware/chip-selects.md): CSPAR1's
# CS9 field an 8-bit select, 8 KiB at 0x400000, both bytes, read and
# write, 3 wait states.
CS9_SELECTS = ((session.csbar(9), 0x4001), (session.csor(9), 0x78F0))


def select_eeprom(target: BoardTarget) -> None:
    """From a reset entry: the watchdog off and CS9 set, by plain writes."""
    target.reset_into_bdm()
    target.write_memory(session.SYPCR, 1, session.SYPCR_VALUE)
    _, shift = session.CSPAR_FIELDS["CS9"]
    cspar1 = target.read_memory(session.CSPAR1, 2) & ~(session.CSPAR_FIELD_MASK << shift) | session.CSPAR_8_BIT << shift
    target.write_memory(session.CSPAR1, 2, cspar1)
    for address, value in CS9_SELECTS:
        target.write_memory(address, 2, value)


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
        target.board.run_for(seconds=BYTE_LOAD + SHORT_WRITE_CYCLE_US * 1e-6)
        self.assertEqual(target.eeprom()[0x140 : 0x140 + PAGE_SIZE], data)

    def test_host_loads_split_past_byte_load(self):
        # a round trip longer than tBLC: the second byte lands while the
        # first programs, and is not taken
        target = self.target(write_cycle_us=SHORT_WRITE_CYCLE_US, latency=2 * BYTE_LOAD)
        select_eeprom(target)
        before = target.read_block(EEPROM_BASE, EEPROM_SIZE)
        target.write_memory(EEPROM_BASE + 0x100, 1, before[0x100] ^ 0xFF)
        target.write_memory(EEPROM_BASE + 0x101, 1, before[0x101] ^ 0xFF)
        target.board.run_for(seconds=BYTE_LOAD + SHORT_WRITE_CYCLE_US * 1e-6)
        after = target.eeprom()
        self.assertEqual(after[0x100], before[0x100] ^ 0xFF)
        self.assertEqual(after[0x101], before[0x101])

    def test_another_pages_byte_dropped(self):
        target = self.target(write_cycle_us=SHORT_WRITE_CYCLE_US)
        select_eeprom(target)
        before = target.read_block(EEPROM_BASE, EEPROM_SIZE)
        target.write_memory(EEPROM_BASE + 0x13F, 1, before[0x13F] ^ 0xFF)
        target.write_memory(EEPROM_BASE + 0x140, 1, before[0x140] ^ 0xFF)
        target.board.run_for(seconds=BYTE_LOAD + SHORT_WRITE_CYCLE_US * 1e-6)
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
        target.board.run_for(seconds=BYTE_LOAD + SHORT_WRITE_CYCLE_US * 1e-6)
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


if __name__ == "__main__":
    unittest.main()
