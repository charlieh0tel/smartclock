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

import contextlib
import io
import os
import re
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import mc683xx

import build_routine
import eeprom_host
import session
from board_target import BoardTarget
from eeprom_host import LAYOUTS, PAGE_SIZE, PASSES_PER_BYTE, POLL_CLOCKS_MIN, ROUTINE_NAME, STOPPED, EepromSession
from session import BUFFER, Busy, Failed, Routine
from target import TargetError

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "firmware"))
from synthetic_eeprom import EEPROM_BASE, EEPROM_SIZE, IDENTIFICATION_FIELD_SIZE  # noqa: E402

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
        self.assertEqual(PAGE_SIZE, ROUTINE.PAGE_SIZE)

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

    def test_watchdog_needs_sypcr(self):
        # without SYPCR written the watchdog resets the CPU 2^9 crystal
        # periods, about 16 ms, into the routine: two pages' 10 ms
        target = self.target(write_cycle_us=10_000)
        built = eeprom_session(target, write_sypcr=False)
        with self.assertRaisesRegex(TargetError, "reset while running"):
            built.write(0, changed(DUMP_58503A.read_bytes(), 0, 2 * PAGE_SIZE)[: 2 * PAGE_SIZE])

    def test_entry_state(self):
        # SYPCR already written: not a fresh reset's entry, refused unless
        # told, and then refused at SYPCR's read-back as the flasher is
        target = self.target()
        reset = target.reset_into_bdm

        def reset_and_write() -> None:
            reset()
            target.write_memory(session.SYPCR, 1, 0)

        target.reset_into_bdm = reset_and_write
        with self.assertRaisesRegex(session.Refused, "SYPCR reads 0x0 at entry, not a fresh reset's 0x80"):
            eeprom_session(target)
        with self.assertRaisesRegex(session.Refused, "SYPCR reads 0x00 after writing 0x04"):
            eeprom_session(target, any_entry_state=True)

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


class Layouts(unittest.TestCase):
    def test_regions_as_storage_md_gives_them(self):
        # docs/firmware/storage.md, "The EEPROM's map": the reset records
        # 32 of 0x5c, the event log's pages 75 of 64 or 74
        for name, slot, reset, log_pages in (("3543", 0x80, 0x1C0, 75), ("3704", 0xA0, 0x200, 74)):
            with self.subTest(layout=name):
                regions, _ = LAYOUTS[name]
                self.assertEqual(regions["nv-slot-0"], (0xC0, 0xC0 + slot))
                self.assertEqual(regions["reset-records"], (reset, reset + 32 * 0x5C))
                start, end = regions["event-log"]
                self.assertEqual((end - start) // PAGE_SIZE, log_pages)
                self.assertEqual(end, EEPROM_SIZE)
                # the regions tile the part but for the 32 bytes after
                # the identification record
                single = [span for region, span in regions.items() if region != "nv"]
                covered = sum(end - start for start, end in single)
                self.assertEqual(covered, EEPROM_SIZE - 0x20)

    def test_identification(self):
        self.assertEqual(eeprom_host.identification(DUMP_58503A.read_bytes()), 'model "58503A", serial "3710A01056"')
        erased = "\\xff" * IDENTIFICATION_FIELD_SIZE
        self.assertEqual(eeprom_host.identification(bytes([0xFF]) * EEPROM_SIZE), f'model "{erased}", serial "{erased}"')


class CommandLine(unittest.TestCase):
    def setUp(self):
        self.files = EepromFile(self)
        self.unit = self.files.image(DUMP_58503A.read_bytes(), "unit.bin")
        self.other = self.files.image(DUMP_Z3801A.read_bytes(), "other.bin")
        self.backup = self.files.path / "backup.bin"
        self.targets: list[BoardTarget] = []
        self.protected = False

    def open_model(self, path: Path):
        target = BoardTarget(path, protected=self.protected)
        self.targets.append(target)
        return contextlib.nullcontext(target)

    def main(self, *arguments: str) -> tuple[str, str | None]:
        """eeprom_host's main on arguments: its output, and its exit's."""
        output = io.StringIO()
        with (
            mock.patch.object(sys, "argv", ["eeprom_host.py", *arguments]),
            mock.patch.object(eeprom_host, "open_model", self.open_model),
            contextlib.redirect_stdout(output),
        ):
            try:
                eeprom_host.main()
            except SystemExit as error:
                return output.getvalue(), str(error.code)
        return output.getvalue(), None

    def test_read_equals_the_part(self):
        out = self.files.path / "out.bin"
        output, code = self.main("--model", str(self.unit), "--read", str(out))
        self.assertIsNone(code, output)
        self.assertEqual(out.read_bytes(), DUMP_58503A.read_bytes())
        self.assertIn('unit: model "58503A", serial "3710A01056"', output)
        self.assertTrue(output.rstrip().endswith(STOPPED))
        self.assertEqual(self.targets[0].runs, 0)

    def test_read_a_region_and_a_range(self):
        for arguments, (start, end) in (
            (("--region", "identification", "--layout", "3704"), (0x10, 0x40)),
            (("--region", "reset-records", "--layout", "3543"), (0x1C0, 0xD40)),
            (("--range", "0x13:0x1c1"), (0x13, 0x1C1)),
        ):
            with self.subTest(arguments=arguments):
                out = self.files.path / f"out-{start}.bin"
                output, code = self.main("--model", str(self.unit), "--read", str(out), *arguments)
                self.assertIsNone(code, output)
                self.assertEqual(out.read_bytes(), DUMP_58503A.read_bytes()[start:end])

    def test_write_then_read_back(self):
        output, code = self.main("--model", str(self.unit), "--write", str(self.other), "--backup", str(self.backup))
        self.assertIsNone(code, output)
        self.assertEqual(self.targets[0].eeprom(), DUMP_Z3801A.read_bytes())
        self.assertEqual(self.backup.read_bytes(), DUMP_58503A.read_bytes())
        self.assertIn('file: model "Z3801A", serial "3542A01548"', output)
        self.assertIn('unit: model "58503A", serial "3710A01056"', output)
        self.assertIn("success: the part holds the file's range", output)
        self.assertLess(output.index(f"backup of the whole part: {self.backup}"), output.index("pages written"))

    def test_region_write_leaves_the_rest(self):
        before, image = DUMP_58503A.read_bytes(), DUMP_Z3801A.read_bytes()
        for arguments, (start, end) in (
            (("--region", "nv", "--layout", "3543"), (0xC0, 0x1C0)),
            (("--region", "nv-slot-1", "--layout", "3704"), (0x160, 0x200)),
            (("--range", "0x13e:0x1c3"), (0x13E, 0x1C3)),
        ):
            with self.subTest(arguments=arguments):
                backup = self.files.path / f"backup-{start}.bin"
                output, code = self.main("--model", str(self.unit), "--write", str(self.other), "--backup", str(backup), *arguments)
                self.assertIsNone(code, output)
                part = self.targets[-1].eeprom()
                self.assertEqual(part[start:end], image[start:end])
                self.assertEqual(part[:start] + part[end:], before[:start] + before[end:])
                self.assertEqual(backup.read_bytes(), before)

    def test_dry_run(self):
        output, code = self.main("--model", str(self.unit), "--write", str(self.other), "--backup", str(self.backup), "--dry-run")
        self.assertIsNone(code, output)
        self.assertIn('file: model "Z3801A", serial "3542A01548"', output)
        self.assertIn('unit: model "58503A", serial "3710A01056"', output)
        self.assertRegex(output, r"to write in 0x0000-0x2000: \d+ bytes in \d+ pages, at 0x0000 0x0040")
        self.assertIn("dry run: nothing written", output)
        self.assertFalse(self.backup.exists())
        self.assertEqual(self.targets[0].runs, 0)
        self.assertEqual(self.targets[0].eeprom(), DUMP_58503A.read_bytes())

    def test_nothing_to_write(self):
        output, code = self.main("--model", str(self.unit), "--write", str(self.unit), "--backup", str(self.backup))
        self.assertIsNone(code, output)
        self.assertIn("nothing, the unit holds it", output)
        self.assertEqual(self.targets[0].runs, 0)
        self.assertEqual(self.backup.read_bytes(), DUMP_58503A.read_bytes())

    def test_no_write_without_a_backup(self):
        # a backup that cannot be written: the part is read, never written
        backup = self.files.path / "missing" / "backup.bin"
        output, code = self.main("--model", str(self.unit), "--write", str(self.other), "--backup", str(backup))
        self.assertEqual(code, STOPPED)
        self.assertIn("refused", output)
        self.assertNotIn("pages written", output)
        self.assertEqual(self.targets[0].runs, 0)
        self.assertEqual(self.targets[0].eeprom(), DUMP_58503A.read_bytes())

    def test_default_backup_carries_the_time(self):
        folder = os.getcwd()
        os.chdir(self.files.path)
        self.addCleanup(os.chdir, folder)
        output, code = self.main("--model", str(self.unit), "--write", str(self.other), "--region", "nv", "--layout", "3704")
        self.assertIsNone(code, output)
        backups = list(self.files.path.glob("eeprom-backup-*.bin"))
        self.assertEqual(len(backups), 1)
        self.assertRegex(backups[0].name, r"^eeprom-backup-\d{8}T\d{6}Z\.bin$")
        self.assertEqual(backups[0].read_bytes(), DUMP_58503A.read_bytes())

    def test_a_write_that_does_not_take(self):
        self.protected = True
        output, code = self.main("--model", str(self.unit), "--write", str(self.other), "--backup", str(self.backup))
        self.assertEqual(code, STOPPED)
        self.assertIn(f"FAILED: STATUS_MISMATCH at {EEPROM_BASE:#x}", output)
        self.assertIn(f"the part's contents before the write are in {self.backup}", output)
        self.assertEqual(self.targets[0].eeprom(), DUMP_58503A.read_bytes())
        self.assertEqual(self.backup.read_bytes(), DUMP_58503A.read_bytes())

    def test_read_back_finds_a_difference(self):
        # a byte that changes after the routine's own compare: the host's
        # read-back of the whole part catches it
        write = EepromSession.write

        def write_then_change(built: EepromSession, *arguments):
            written = write(built, *arguments)
            built.target.chip.poke(EEPROM_BASE + 0x100, 1, DUMP_Z3801A.read_bytes()[0x100] ^ 0xFF)
            return written

        with mock.patch.object(EepromSession, "write", write_then_change):
            output, code = self.main("--model", str(self.unit), "--write", str(self.other), "--backup", str(self.backup))
        self.assertEqual(code, STOPPED)
        self.assertIn("FAILED: the part differs from what was written at 0x0100-0x0101", output)
        self.assertIn(f"the part's contents before the write are in {self.backup}", output)

    def test_refusals_before_any_target(self):
        unit, other = str(self.unit), str(self.other)
        short = self.files.image(DUMP_58503A.read_bytes()[:-1], "short.bin")
        existing = self.files.image(b"", "existing.bin")
        for arguments, message in (
            (("--model", unit), "one of the arguments --read --write is required"),
            (("--read", "x.bin"), "one of the arguments --pod --model is required"),
            (("--pod", "usb", "--model", unit, "--read", "x.bin"), "not allowed with"),
            (("--model", unit, "--read", "x.bin", "--backup", "b.bin"), "--backup and --dry-run go with --write"),
            (("--model", unit, "--read", "x.bin", "--dry-run"), "--backup and --dry-run go with --write"),
            (("--model", unit, "--read", "x.bin", "--region", "nv"), "--region and --layout go together"),
            (("--model", unit, "--read", "x.bin", "--layout", "3704"), "--region and --layout go together"),
            (("--model", unit, "--read", "x.bin", "--region", "nv", "--range", "0:1", "--layout", "3704"), "not allowed with"),
            (("--model", unit, "--read", "x.bin", "--range", "0x1000:0x2001"), "not within the part"),
            (("--model", unit, "--read", "x.bin", "--range", "0x10"), "is not START:END"),
            (("--model", unit, "--read", str(existing)), "exists"),
            (("--model", unit, "--write", other, "--backup", str(existing)), "exists"),
            (("--model", unit, "--write", str(short), "--backup", str(self.backup)), "not the part's 8192"),
            (("--model", unit, "--write", other + ".missing", "--backup", str(self.backup)), "No such file"),
        ):
            with self.subTest(arguments=arguments):
                stderr = io.StringIO()
                with contextlib.redirect_stderr(stderr):
                    _, code = self.main(*arguments)
                self.assertIsNotNone(code)
                self.assertIn(message, (code or "") + stderr.getvalue())
        self.assertEqual(self.targets, [])


if __name__ == "__main__":
    unittest.main()
