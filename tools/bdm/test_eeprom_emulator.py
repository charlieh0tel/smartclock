# /// script
# requires-python = ">=3.12"
# dependencies = ["mc683xx==0.9.4"]
# ///
"""The EEPROM tool's bytes held to HP's firmware, by a round trip
through smartclock-emu (tools/bdm/README.md, "Against the firmware"):
the firmware writes an EEPROM in the emulator, the tool writes that
image to the model target and reads it back, and the firmware boots on
what the tool read.  For the 58503A 3704 and the Z3801A 3543, one of
each layout.

    uv run -q tools/bdm/test_eeprom_emulator.py --emulator PATH

`make test-bdm-emulator` builds the emulator and runs it.
"""

import argparse
import contextlib
import subprocess
import sys
import tempfile
import unittest
from dataclasses import dataclass
from pathlib import Path

import build_routine
import eeprom_command
from board_target import BoardTarget
from eeprom_host import LAYOUTS, ROUTINE_NAME

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "firmware"))
from synthetic_eeprom import (  # noqa: E402
    EEPROM_BASE,
    EEPROM_SIZE,
    ERASED,
    IDENTIFICATION_FIELD_SIZE,
    IDENTIFICATION_RECORD,
    IDENTIFICATION_RECORD_SIZE,
    IDENTIFICATION_SERIAL,
    NV_PACKED,
    SERIAL_NUMBER,
    record_checksum,
    strncpy,
)

ROOT = Path(__file__).resolve().parents[2]
IMAGES = ROOT / "third_party" / "firmware" / "images"
EEPROMS = IMAGES / "eeprom"

# The synthetic engine's UTC at power-up, fixed, so that each run
# repeats (docs/emulator.md, "Scripts").
GPS_START = "2026-10-22T12:00:00Z"
# The longest a run may take, board seconds, should a step wait for good.
LIMIT = "300"
# Each prompt, waited for at most this long, board seconds.
PROMPT = "expect scpi >\\x20 within 30"
# The prompt the port sends before each command it takes.
PROMPT_TEXT = "scpi > "
# Board seconds after a power cycle's boot, for its log entry.
SETTLE = "after 10"


@dataclass(frozen=True)
class Receiver:
    """A receiver's image and its bench unit's EEPROM dump; its layout,
    eeprom_host's name; the script step after the power-up prompt past
    which the port takes commands; and two settings nv_save keeps, by
    their command for that image (097-59551-02 and 097-Z3801-01's
    command lists, docs/scpi/)."""

    image: Path
    dump: Path
    layout: str
    ready: str
    elevation_mask: str
    antenna_delay: str


RECEIVERS = {
    # past the self-test and the front panel's banner, as
    # smartclock-emu's tests/boot_58503a.rs waits
    "58503A": Receiver(
        IMAGES / "58503a-3704.bin",
        EEPROMS / "58503a-3710A01056-eeprom.bin",
        "3704",
        "after 10",
        ":GPSystem:SATellite:TRACking:EMANgle",
        ":GPSystem:REFerence:ADELay",
    ),
    # past the GPS init script's end, as tests/boot_z3801a.rs waits
    "Z3801A": Receiver(
        IMAGES / "z3801a-3543.bin",
        EEPROMS / "z3801a-3542A01548-eeprom.bin",
        "3543",
        "expect-gps @@Cg within 30",
        ":PTIMe:GPSystem:EMANgle",
        ":PTIMe:GPSystem:ADELay",
    ),
}


@dataclass(frozen=True)
class Settings:
    """The two settings as set, and as each image answers them."""

    elevation_mask: str
    antenna_delay: str
    elevation_mask_answer: str
    antenna_delay_answer: str


# Step 1's settings, each other than the dumps' (10 degrees, 0 s), and
# the other unit's.
CHANGED = Settings("15", "5.0E-8", "+15", "+5.00000E-008")
OTHER = Settings("20", "1.0E-7", "+20", "+1.00000E-007")
NO_ERROR = '+0,"No error"'
IDENTIFY = "*IDN?"
ERROR = ":SYSTem:ERRor?"
LOG_COUNT = ":DIAGnostic:LOG:COUNt?"
LOG = ":DIAGnostic:LOG:READ:ALL?"
LOG_CLEAR = ":DIAGnostic:LOG:CLEar"

# The emulator's binary, from the command line.
EMULATOR: Path


def script(receiver: Receiver, commands: list[str], power_cycle: bool = False) -> str:
    """A script: the boot to where the port takes commands, each
    command at its prompt, then, if power_cycle, a power cycle and its
    boot, after which the firmware has logged it."""
    steps = [PROMPT, receiver.ready]
    for command in commands:
        steps += [f"send {command}", PROMPT]
    if power_cycle:
        steps += ["after 2", "event power-cycle", PROMPT, receiver.ready, SETTLE]
    return "\n".join([*steps, "stop", ""])


def queries(receiver: Receiver) -> list[str]:
    """What a boot reads: the identification, the error queue, the two
    settings and the event log."""
    return [IDENTIFY, ERROR, f"{receiver.elevation_mask}?", f"{receiver.antenna_delay}?", LOG_COUNT, LOG]


def setting(receiver: Receiver, settings: Settings) -> list[str]:
    return [f"{receiver.elevation_mask} {settings.elevation_mask}", f"{receiver.antenna_delay} {settings.antenna_delay}"]


def run(receiver: Receiver, eeprom: bytes, session: str, folder: Path) -> tuple[str, bytes]:
    """The emulator booted on receiver's image and eeprom, its host port
    run by the script session under --deterministic: what the port sent,
    and the EEPROM after."""
    with tempfile.TemporaryDirectory(dir=folder) as name:
        work, steps = Path(name) / "eeprom.bin", Path(name) / "session.txt"
        work.write_bytes(eeprom)
        steps.write_text(session)
        command = [str(EMULATOR), str(receiver.image), "--eeprom", str(work), "--script", str(steps)]
        command += ["--deterministic", "--gps-start", GPS_START, "--stop-after", LIMIT]
        done = subprocess.run(command, capture_output=True, check=False)
        if done.returncode:
            raise AssertionError(f"{' '.join(command)}: {done.returncode}\n{done.stderr.decode(errors='replace')[-2000:]}")
        return done.stdout.decode("ascii", "backslashreplace"), work.read_bytes()


def answers(transcript: str, asked: list[str]) -> dict[str, str]:
    """Each query's answer, by the prompts between them, the 58503A's
    echo of the query dropped (the Z3801A's port does not echo)."""
    parts = transcript.split(PROMPT_TEXT)[1 : len(asked) + 1]
    found = {}
    for query, part in zip(asked, parts, strict=True):
        lines = part.strip().splitlines()
        if lines and lines[0].strip() == query:
            lines = lines[1:]
        found[query] = "\n".join(line.rstrip() for line in lines)
    return found


@dataclass
class Reading:
    """What a boot read, its transcript and its answers by query."""

    transcript: str
    answers: dict[str, str]

    def serial(self) -> str:
        return self.answers[IDENTIFY].split(",")[2]


def with_serial(eeprom: bytes, serial: bytes) -> bytes:
    """eeprom with the identification record's serial number serial and
    its checksum made again (docs/firmware/storage.md, "The
    identification record")."""
    offset = IDENTIFICATION_RECORD - EEPROM_BASE
    record = bytearray(eeprom[offset : offset + IDENTIFICATION_RECORD_SIZE])
    record[IDENTIFICATION_SERIAL : IDENTIFICATION_SERIAL + IDENTIFICATION_FIELD_SIZE] = strncpy(serial, IDENTIFICATION_FIELD_SIZE)
    record_checksum(record)
    return eeprom[:offset] + bytes(record) + eeprom[offset + IDENTIFICATION_RECORD_SIZE :]


class RoundTrip:
    """The round trip on one receiver (a mixin: the classes below name it)."""

    name: str

    @classmethod
    def setUpClass(cls):
        build_routine.build(ROUTINE_NAME)
        cls.receiver = RECEIVERS[cls.name]
        cls.regions, _ = LAYOUTS[cls.receiver.layout]
        cls.scratch = tempfile.TemporaryDirectory()
        cls.folder = Path(cls.scratch.name)
        dump = cls.receiver.dump.read_bytes()
        # step 1: the firmware's own image, settings changed and a power
        # cycle logged
        _, cls.image = run(cls.receiver, dump, script(cls.receiver, setting(cls.receiver, CHANGED), True), cls.folder)
        # another unit's: another serial number and settings, its log
        # cleared
        commands = [LOG_CLEAR, *setting(cls.receiver, OTHER)]
        renamed = with_serial(dump, SERIAL_NUMBER)
        _, cls.other = run(cls.receiver, renamed, script(cls.receiver, commands, True), cls.folder)
        cls.dump_reading = cls.read(dump)
        cls.reading = cls.read(cls.image)
        cls.other_reading = cls.read(cls.other)

    @classmethod
    def tearDownClass(cls):
        cls.scratch.cleanup()

    @classmethod
    def read(cls, eeprom: bytes) -> Reading:
        """A boot on eeprom, its queries asked."""
        asked = queries(cls.receiver)
        transcript, _ = run(cls.receiver, eeprom, script(cls.receiver, asked), cls.folder)
        return Reading(transcript, answers(transcript, asked))

    def assert_settings(self, reading: Reading, settings: Settings) -> None:
        self.assertEqual(reading.answers[f"{self.receiver.elevation_mask}?"], settings.elevation_mask_answer)
        self.assertEqual(reading.answers[f"{self.receiver.antenna_delay}?"], settings.antenna_delay_answer)

    def tool(self, target: BoardTarget, *arguments: str) -> None:
        """The EEPROM tool's command line on target, which must succeed."""
        output, code = eeprom_command.run(lambda _: contextlib.nullcontext(target), "--model", "held", *arguments)
        self.assertIsNone(code, output)

    def round_trip(self, start: bytes, *region: str) -> bytes:
        """The step 1 image written by the tool, region's span only if
        given, to the model target holding start, then read back whole
        by the tool: what it read."""
        folder = Path(tempfile.mkdtemp(dir=self.folder))
        held, image = folder / "start.bin", folder / "image.bin"
        held.write_bytes(start)
        image.write_bytes(self.image)
        target = BoardTarget(held)
        self.tool(target, "--write", str(image), "--backup", str(folder / "backup.bin"), *region)
        self.tool(target, "--read", str(folder / "read.bin"))
        return (folder / "read.bin").read_bytes()

    def test_the_firmware_wrote_the_image(self):
        nv, log = self.regions["nv"], self.regions["event-log"]
        dump = self.receiver.dump.read_bytes()
        self.assertNotEqual(self.image[slice(*nv)], dump[slice(*nv)], "the settings saved")
        self.assertNotEqual(self.image[slice(*log)], dump[slice(*log)], "the power cycle logged")
        self.assertEqual(self.reading.answers[ERROR], NO_ERROR)
        self.assert_settings(self.reading, CHANGED)
        self.assertEqual(self.reading.serial(), self.dump_reading.serial())
        self.assertNotEqual(self.reading.answers[LOG], self.dump_reading.answers[LOG])
        self.assertNotEqual(self.other_reading.serial(), self.reading.serial())
        self.assertNotEqual(self.other_reading.answers[LOG], self.reading.answers[LOG])
        self.assert_settings(self.other_reading, OTHER)

    def test_written_read_back_and_booted(self):
        for start_name, start in (("erased", bytes([ERASED]) * EEPROM_SIZE), ("other", self.other)):
            with self.subTest(start=start_name):
                read = self.round_trip(start)
                self.assertEqual(read, self.image)
                booted = self.read(read)
                self.assertEqual(booted.transcript, self.reading.transcript)
                self.assertEqual(booted.answers[ERROR], NO_ERROR)
                self.assert_settings(booted, CHANGED)

    def test_a_damaged_slot_is_seen(self):
        dump = self.receiver.dump.read_bytes()
        nv_start, nv_end = self.regions["nv"]
        slot_size = (nv_end - nv_start) // 2
        slots = [nv_start + slot_size * index for index in range(2)]
        changed = [slot for slot in slots if self.image[slot : slot + slot_size] != dump[slot : slot + slot_size]]
        self.assertTrue(changed, "a slot step 1 saved")
        at = changed[0] + NV_PACKED
        damaged = self.image[:at] + bytes([self.image[at] ^ 0xFF]) + self.image[at + 1 :]
        booted = self.read(damaged)
        self.assertNotEqual(booted.transcript, self.reading.transcript)
        self.assertNotEqual(
            (booted.answers[f"{self.receiver.elevation_mask}?"], booted.answers[f"{self.receiver.antenna_delay}?"]),
            (CHANGED.elevation_mask_answer, CHANGED.antenna_delay_answer),
            "the settings defaulted",
        )
        self.assertNotEqual(booted.answers[LOG], self.reading.answers[LOG], "the log cleared with them")

    def test_the_settings_region_over_another_unit(self):
        start, end = self.regions["nv"]
        read = self.round_trip(self.other, "--region", "nv", "--layout", self.receiver.layout)
        self.assertEqual(read[start:end], self.image[start:end])
        self.assertEqual(read[:start] + read[end:], self.other[:start] + self.other[end:])
        booted = self.read(read)
        self.assertEqual(booted.answers[ERROR], NO_ERROR)
        self.assert_settings(booted, CHANGED)
        self.assertEqual(booted.serial(), self.other_reading.serial())
        self.assertEqual(booted.answers[LOG], self.other_reading.answers[LOG])


class RoundTrip58503A(RoundTrip, unittest.TestCase):
    name = "58503A"


class RoundTripZ3801A(RoundTrip, unittest.TestCase):
    name = "Z3801A"


def main() -> None:
    global EMULATOR
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--emulator", type=Path, required=True, help="smartclock-emu's binary")
    parsed, rest = parser.parse_known_args()
    EMULATOR = parsed.emulator
    unittest.main(argv=[sys.argv[0], *rest])


if __name__ == "__main__":
    main()
