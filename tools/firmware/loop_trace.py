# /// script
# requires-python = ">=3.12"
# dependencies = ["mc683xx==0.9.4"]
# ///
"""Runs the disciplining loop's own code, each image's startup_pll and
pll_normal, on mc683xx's CPU32 on synthetic readings, and writes what
it does second by second to crates/smartclock/tests/fixtures/loop/IMAGE.tsv,
which crates/smartclock/tests/loop_firmware_trace.rs replays against
the update law docs/firmware/loop.md states; or, with --check, fails
if a fixture is not what the images give.

    uv run -q tools/firmware/loop_trace.py [--check]

The images are the Z3805A 3543B's, the 58503A 3704's and the 58503B
1.01.04's.  Each runs as its ROM is but for the routines the two stages
call that reach outside the loop's arithmetic, which are overwritten
with a few instructions of this script's (Image.stubs): the interval
reading, the oscillator current, the uptime and the GPS time return
what a row gives, from mailboxes in RAM; the clock check and the leap
acknowledgment report nothing to do; the debug output and the status
events do nothing.  The soft-float routines and those of Image.run run
as the image has them.  A call into any other routine, a trap or an
access outside ROM, RAM and that EEPROM fails the run.

The 58503B's aging slope is formed by aging_fit_collect, which its
loops' reading calls (interval_wait_reading, efc_history_update) and
which so runs here before the stage each second, its event's arrival
given by the row.  Before a scenario its pll_init runs, for the
block's length and the first time constant, and, for the gain,
efc_calibration_defaults for an oscillator type, or
calibration_block_read on a unit's EEPROM (CALIBRATED_EEPROM).

The globals' addresses are the exported C's (.set lines of
decompiled/IMAGE/IMAGE.c), the routines' analysis/IMAGE/names.tsv's, and the
structures' offsets rewritten/IMAGE/types/smartclock.h's as m68k gcc lays them out
(M68K_CC, by default m68k-linux-gnu-gcc).  The gain is the constant
pllp_task passes efc_gain_set, or the 58503B's as above, and the time
constant the ROM's default (Image.block) unless a scenario
sets its own.  Floats are written as their IEEE single bits, in hex.
"""

import argparse
import os
import pathlib
import re
import struct
import subprocess
import sys
import tempfile
from collections.abc import Callable, Iterable
from dataclasses import dataclass, field

import mc683xx

ROOT = pathlib.Path(__file__).resolve().parents[2]
FIRMWARE = ROOT / 'third_party/firmware'
FIXTURES = ROOT / 'crates/smartclock/tests/fixtures/loop'

ROM_SIZE = 0x80000
RAM = 0x100000
RAM_SIZE = 0x100000
# The EEPROM, and the 58503B's whose calibration block is valid
# (docs/firmware/loop.md, "G and the calibration block").
EEPROM = 0x400000
CALIBRATED_EEPROM = FIRMWARE / 'images/eeprom/58503b-L00000-eeprom.bin'
# The stack a call starts on, the mailboxes the stubs read, and the
# return address a call stops at: none of them the image's.
STACK = 0x1FF000
MAILBOX = 0x1FF100
RETURN = ROM_SIZE - 0x10
SUPERVISOR = 0x2700
# Instructions a call may run before it is taken to be lost.
CALL_LIMIT = 2_000_000

# The mailboxes, longs from MAILBOX.
READING, VALID, UPTIME, CURRENT, FIT_ABSENT = (MAILBOX + 4 * index for index in range(5))

# The stubs' code.  moveq #0,d0; rts and moveq #1,d0; rts.
RETURN_0 = bytes.fromhex('70004e75')
RETURN_1 = bytes.fromhex('70014e75')


def load(mailbox: int) -> bytes:
    """move.l (mailbox).l,d0; rts."""
    return bytes.fromhex('2039') + struct.pack('>I', mailbox) + bytes.fromhex('4e75')


def reading() -> bytes:
    """interval_next_reading(arm_mode, *reading): the byte at 4(sp), the
    pointer at 6(sp) (the callers push clr.l, clr.b or pea, clr.b).
    move.l 6(sp),d1; beq.s +8; movea.l d1,a0; move.l (READING).l,(a0);
    moveq #0,d0; move.b (VALID+3).l,d0; rts."""
    return (
        bytes.fromhex('222f00066708204120b9')
        + struct.pack('>I', READING)
        + bytes.fromhex('70001039')
        + struct.pack('>I', VALID + 3)
        + bytes.fromhex('4e75')
    )


# Each routine the stages call that is stood in for, and its stand-in.
# The clock check's 1 and the acknowledgment's 1 both mean nothing to do.
STUBS = {
    'interval_next_reading': reading(),
    'adc_average': load(CURRENT),
    'get_uptime': load(UPTIME),
    'get_gps_time': load(UPTIME),
    'get_date_time': RETURN_0,
    'debug_sprintf': RETURN_0,
    'task_dmessage': RETURN_0,
    'status_happening': RETURN_0,
    'leap_ack_pending': RETURN_1,
    'clock_check_against_gps': RETURN_1,
}

# The 58503B's besides: the fit's event, taken when FIT_ABSENT is 0, and
# the routines that ask for the leap second's acknowledgment, log, and
# run the prediction test.
ONCE_PER_FIT_STUBS = {
    'psos_get_v': load(FIT_ABSENT),
    'gps_month_changed': RETURN_0,
    'leap_ack_ask': RETURN_0,
    'log_write': RETURN_0,
    'ptest_update': RETURN_0,
}

# The routines that run as the image has them: the two stages, what
# they call for the EFC's clamp, the gains' setter, and the arithmetic.
RUN = ('startup_pll', 'pll_normal', 'efc_clamp', 'efc_gain_set')
# The 58503B's besides: the EFC's setter, the current term, what forms the
# aging slope, and what a scenario starts from.
ONCE_PER_FIT_RUN = (
    'efc_set',
    'tc_coefficient_product',
    'aging_fit_collect',
    'pll_init',
    'memset',
    'calibration_block_read',
    'record_checksum',
    'record_float_or_default',
    'record_word_or_default',
    'oscillator_type_read',
    'oscillator_type_most',
    'efc_calibration_read',
    'efc_calibration_defaults',
    'efc_calibration_limits',
)
ARITHMETIC = re.compile(r'(float_\w+|double_\w+|unsigned_to_float|integer_to_float)$')

# The offsets the trace needs, by structure and field.
FIELDS = {
    'pll_state': (
        'stage',
        'startup_state',
        'normal_state',
        'hold_causes',
        'efc',
        'aging_state',
        'efc_history.start_ptr',
        'efc_history.stop_ptr',
        'efc_history.fit_b',
        'efc_history.fit_c',
        'ti_filtered',
        'efc_base',
        'loop_time_constant',
    ),
    'loop_steering_state': (
        'integral',
        'ti_sum',
        'settled_blocks',
        'seconds',
        'readings',
        'proportional_gain',
        'integral_gain',
        'filter_weight',
    ),
    'efc_gain_values': ('gain', 'reciprocal_ti', 'reciprocal_tau', 'step_limit'),
    'nv_settings_fields': ('holdover_limit_threshold', 'holdover_limit_state'),
}

ONCE_PER_FIT_FIELDS = {
    'pll_state': ('aging_term', 'loop_efc_step'),
    'aging_curve_state': ('b', 'c'),
}

GLOBALS = (
    'pll',
    'loop_steering',
    'efc_gains',
    'nv_settings',
    'max_loop_time',
    'interval_mean',
    'scpi_value_DIAGnostic_ROSCillator_TCOefficient',
    'gps_reference_good',
    'internal_pps_dead',
    'gps_pps_dead',
    'debug_enabled',
    'pll_debug_enabled',
)
EVERY_UPDATE_GLOBALS = ('ti_setpoint',)
ONCE_PER_FIT_GLOBALS = (
    'gps_reference_questionable',
    'aging_curve',
    'initial_loop_time',
    'oscillator_type',
    'scpi_value_DIAGnostic_ROSCillator_EFControl_ASLOPe',
)

# The startup constant's offset in the block of defaults of an image that
# has one there (docs/firmware/loop.md, "In every image").
INITIAL_LOOP_TIME_OFFSET = 0x14

# The values of smartclock.h's enumerations the trace sets.
PLL_AGING_COLLECTING = 3
PLL_STAGE_RESULT_DONE = 1
HOLDOVER_LIMIT_ON = 0


def names(image: str) -> dict[str, int]:
    """The primary's functions by name, from names.tsv."""
    found = {}
    for line in (FIRMWARE / 'analysis' / image / 'names.tsv').read_text().splitlines():
        cells = line.split('\t')
        if line.startswith('#') or len(cells) < 3 or cells[1] != 'function' or '::' in cells[0]:
            continue
        found.setdefault(cells[2], int(cells[0], 16))
    return found


def globals_of(image: str) -> dict[str, int]:
    """Every global's address, from the exported C's .set lines."""
    text = (FIRMWARE / 'decompiled' / image / f'{image}.c').read_text()
    return {name: int(address, 16) for name, address in re.findall(r'\.set (\w+), (0x[0-9a-f]+)"', text)}


def layout(image: str, fields: Iterable[tuple[str, tuple[str, ...]]]) -> dict[str, tuple[int, int]]:
    """Each of the fields' offset and size, as m68k gcc lays out
    smartclock.h."""
    lines = ['#include <stddef.h>', f'#include "{FIRMWARE / "rewritten" / image / "types/smartclock.h"}"']
    keys = []
    for structure, members in fields:
        for member in members:
            keys.append(f'{structure}.{member}')
            lines.append(f'const unsigned long offset_{len(keys)} = offsetof({structure}, {member});')
            lines.append(f'const unsigned long size_{len(keys)} = sizeof((({structure} *)0)->{member});')
    with tempfile.TemporaryDirectory() as folder:
        source = os.path.join(folder, 'layout.c')
        pathlib.Path(source).write_text('\n'.join(lines) + '\n')
        compiler = os.environ.get('M68K_CC', 'm68k-linux-gnu-gcc')
        assembly = subprocess.run(
            [compiler, '-mcpu=cpu32', '-S', '-o', '-', source], check=True, capture_output=True, text=True
        ).stdout
    # gcc writes a zero as .zero 4, the long's bytes.
    values = {
        (kind, index): 0 if directive == 'zero' else int(value)
        for kind, index, directive, value in re.findall(
            r'^(offset|size)_(\d+):\s*\.(long|zero)\s+(\d+)', assembly, re.MULTILINE
        )
    }
    return {key: (values['offset', str(index + 1)], values['size', str(index + 1)]) for index, key in enumerate(keys)}


def float_bits(value: float) -> int:
    return struct.unpack('>I', struct.pack('>f', value))[0]


def bits_float(bits: int) -> float:
    return struct.unpack('>f', struct.pack('>I', bits))[0]


def pushed_gain(image: bytes, task: int, setter: int) -> int:
    """The gain pllp_task passes efc_gain_set: move.l #G,-(sp) and then
    jsr (d16,pc) to it, the one such pair in the task."""
    found = []
    for at in range(task, task + 0x400, 2):
        if image[at : at + 2] == b'\x2f\x3c' and image[at + 6 : at + 8] == b'\x4e\xba':
            target = at + 8 + struct.unpack('>h', image[at + 8 : at + 10])[0]
            if target == setter:
                found.append(struct.unpack('>I', image[at + 2 : at + 6])[0])
    if len(found) != 1:
        sys.exit(f'pllp_task at {task:#x} passes efc_gain_set {len(found)} constants')
    return found[0]


@dataclass
class Machine:
    """One image on the CPU, its stubs in place."""

    image: 'Image'
    rom: bytes
    routines: dict[str, int]
    addresses: dict[str, int]
    layout: dict[str, tuple[int, int]]
    machine: mc683xx.Machine = field(init=False)

    def __post_init__(self) -> None:
        patched = bytearray(self.rom)
        for name, code in self.image.stubs.items():
            if name in self.routines:
                at = self.routines[name]
                patched[at : at + len(code)] = code
        self.machine = mc683xx.Machine()
        self.machine.map(0, ROM_SIZE, contents=patched)
        self.machine.map(RAM, RAM_SIZE)
        if self.image.once_per_fit:
            eeprom = CALIBRATED_EEPROM.read_bytes()
            self.machine.map(EEPROM, len(eeprom), contents=eeprom)
        self.machine.set_stop_on_fault(True)
        self.machine.set_stop_on_exception(None)
        self.known = sorted(
            (address, name) for name, address in self.routines.items() if name in self.image.run or ARITHMETIC.match(name) or name in self.image.stubs
        )

    def field(self, structure: str, member: str) -> int:
        """A field's address."""
        variable = {
            'pll_state': 'pll',
            'loop_steering_state': 'loop_steering',
            'efc_gain_values': 'efc_gains',
            'nv_settings_fields': 'nv_settings',
            'aging_curve_state': 'aging_curve',
        }[structure]
        return self.addresses[variable] + self.layout[f'{structure}.{member}'][0]

    def write(self, at: int, fmt: str, value: float | int) -> None:
        self.machine.poke_bytes(at, struct.pack('>' + fmt, value))

    def read(self, at: int, fmt: str) -> float | int:
        return struct.unpack('>' + fmt, self.machine.peek_bytes(at, struct.calcsize(fmt)))[0]

    def call(self, routine: str, argument: bytes) -> int:
        """Calls a routine with its stack arguments' bytes; its D0."""
        sp = STACK - 4 - len(argument)
        self.machine.poke_bytes(sp, struct.pack('>I', RETURN) + argument)
        # SR first: setting S swaps in the supervisor's stack pointer.
        self.machine.write_register('SR', SUPERVISOR)
        self.machine.write_register('A7', sp)
        self.machine.write_register('D0', 0)
        match self.machine.run_limited(begin=self.routines[routine], reach=RETURN, instructions=CALL_LIMIT).end:
            case mc683xx.End.Reached():
                pass
            case mc683xx.End.Fault() | mc683xx.End.Exception() as end:
                sys.exit(f'{self.image.name}: {routine}: {end}')
            case _:
                sys.exit(f'{self.image.name}: {routine} did not return')
        return self.machine.read_register('D0')


def check_callees(machine: Machine) -> None:
    """Fails unless every jsr or bsr in the two stages and what they run
    lands on a routine that runs or is stood in for."""
    starts = sorted(machine.routines.values())
    allowed = {address for address, _ in machine.known}
    for name in machine.image.run:
        start = machine.routines[name]
        end = next(address for address in starts if address > start)
        rom = machine.rom
        for at in range(start, end - 5, 2):
            word = rom[at : at + 2]
            if word == b'\x4e\xb9':
                target = struct.unpack('>I', rom[at + 2 : at + 6])[0]
            elif word == b'\x4e\xba' or (word[0] == 0x61 and word[1] == 0):
                target = at + 2 + struct.unpack('>h', rom[at + 2 : at + 4])[0]
            else:
                continue
            # A pair of bytes that only looks like a call lands
            # mid-routine; the routines either run or are stubbed.
            if target in machine.routines.values() and target not in allowed:
                callee = next(n for n, a in machine.routines.items() if a == target)
                sys.exit(f'{machine.image.name}: {name} calls {callee} at {at:#x}, neither run nor stood in for')


@dataclass
class Second:
    """One call of a stage, its inputs: the stage, its argument, the
    second's reading and its flag, the uptime, the current, the GPS
    reference's flags, the aging fit's b and c, whether its sampler is
    collecting and whether the history holds its first entries."""

    stage: str
    same_stage: int
    valid: int
    reading: float
    uptime: int
    current: float
    reference_good: int = 1
    questionable: int = 0
    fit_b: float = 0.0
    fit_c: float = 0.0
    collecting: int = 1
    history_ready: int = 0
    # Whether a fit arrives, for an image that takes its slope then.
    fit_ready: int = 0


class Random:
    """A 32-bit linear congruential generator, so the fixture is the same
    on every run (Numerical Recipes' constants)."""

    def __init__(self, seed: int) -> None:
        self.state = seed

    def uniform(self) -> float:
        self.state = (1664525 * self.state + 1013904223) & 0xFFFFFFFF
        return self.state / 2**32 - 0.5


# The scenarios' fixed inputs.
SETPOINT = 20e-9
TEMPERATURE_COEFFICIENT = 2.5
THRESHOLD = 1e-6
FIRST_EFC = 520000.0
FIRST_UPTIME = 50000
FIRST_TIME_CONSTANT = 150.0
FIT_C = 50.0
# The seconds of a block, and an uptime from which startup_pll's first
# fifteen means end before the 58503B's 7200 s.
BLOCK = 10
WAITING_FROM = 6800
# A reading past startup_pll's 500 ns, and the blocks that hold it.
LOST_READING = 7e-7
LOST_BLOCKS = (230, 340, 730)


def normal_seconds(random: Random) -> list[Second]:
    """pll_normal from its entry: 400 s of readings within 300 ns, some
    failed, some past the threshold, a block with none valid, one with
    every reading past the threshold, a block with the reference
    questionable, and fit slopes that pass the clamp
    either way."""
    seconds = [Second('pll_normal', 0, 0, 0.0, FIRST_UPTIME, 1.0)]
    for second in range(1, 401):
        reading = 3e-7 * random.uniform() + 1e-7
        valid = 0 if second % 37 == 0 or 200 < second <= 210 else 1
        if second % 53 == 0 or 370 < second <= 380:
            reading = 2 * THRESHOLD
        fit_b = 5000.0 if 250 < second <= 290 else -5000.0 if 330 < second <= 360 else 3.0
        seconds.append(
            Second(
                'pll_normal',
                1,
                valid,
                reading,
                FIRST_UPTIME + second,
                1.0 + 0.2 * random.uniform(),
                questionable=1 if 300 < second <= 310 or second in (315, 317) else 0,
                fit_b=fit_b,
                fit_c=FIT_C,
            )
        )
    return seconds


def startup_seconds(random: Random, collecting: bool, first_uptime: int = FIRST_UPTIME) -> list[Second]:
    """startup_pll from its entry: a block past 150 ns early, then
    readings within 100 ns until the ramp ends, then pll_normal from its
    entry for 100 s.  Without the sampler collecting, the history's
    first three entries arrive at 400 s."""
    seconds = [Second('startup_pll', 0, 0, 0.0, first_uptime, 1.0)]
    for second in range(1, 2400):
        reading = 4e-7 if 20 < second <= 30 else 1e-7 * random.uniform() + 3e-8
        seconds.append(
            Second(
                'startup_pll',
                1,
                0 if second % 41 == 0 else 1,
                reading,
                first_uptime + second,
                1.0 + 0.2 * random.uniform(),
                fit_b=3.0,
                fit_c=50.0,
                collecting=int(collecting),
                history_ready=0 if collecting or second < 400 else 1,
            )
        )
    return seconds


@dataclass
class Scenario:
    """A run from cleared RAM.  With stop_when_done, startup_pll's first
    DONE hands over to pll_normal from its entry for 100 s."""

    name: str
    seconds: list[Second]
    stop_when_done: bool = False
    # The 58503B's settings: :DIAGnostic:ROSCillator:TYPE, and
    # :LTIMe:INIT and :LTIMe:MAX, the ROM's defaults if not given.
    oscillator_type: int = 0
    # Whether the gain is CALIBRATED_EEPROM's, its type too.
    calibrated: bool = False
    initial_loop_time: float | None = None
    max_loop_time: float | None = None


def history_scenarios() -> list[Scenario]:
    """The scenarios of an image whose startup_pll waits for the aging
    fit's history."""
    return [
        Scenario('normal', normal_seconds(Random(1))),
        Scenario('startup', startup_seconds(Random(2), True), stop_when_done=True),
        Scenario('startup_history', startup_seconds(Random(3), False)[:1200]),
    ]


def with_fits(seconds: list[Second], slopes: dict[int, float]) -> list[Second]:
    """The seconds with a fit of each b arriving at its second."""
    fit_b = 0.0
    for index, second in enumerate(seconds):
        second.fit_ready = int(index in slopes)
        fit_b = slopes.get(index, fit_b)
        second.fit_b = fit_b
        second.fit_c = FIT_C
    return seconds


def without_readings(seconds: list[Second], start: int) -> None:
    """The block after a second given no valid reading."""
    for second in seconds[start + 1 : start + 1 + BLOCK]:
        second.valid = 0


def lost(seconds: list[Second], start: int) -> None:
    """The block after a second past startup_pll's 500 ns bound and
    within the hold threshold."""
    for second in seconds[start + 1 : start + 1 + BLOCK]:
        second.reading = LOST_READING


def once_per_fit_scenarios() -> list[Scenario]:
    """The 58503B's: normal running at each oscillator type's gain and
    at a calibration block's, fits arriving; fits past the clamp either way, long enough for the eased
    slope to pass it and come back; start-up from late uptime, a fit
    arriving in the ramp; start-up from before the 7200 s it waits for,
    with a block of no reading in each state and one past 500 ns while
    settling at 150 s; and, at settings that
    shorten the ramp, a block past 500 ns while lengthening, settling
    and at the hand-over."""
    arrivals = {1: 3.0, 251: 5000.0, 291: 3.0, 331: -5000.0, 361: 3.0}
    aging = [Second('pll_normal', 0, 0, 0.0, FIRST_UPTIME, 1.0)]
    random = Random(4)
    for second in range(1, 1201):
        reading = 1e-7 * random.uniform() + 3e-8
        current = 1.0 + 0.2 * random.uniform()
        aging.append(Second('pll_normal', 1, 1, reading, FIRST_UPTIME + second, current))
    waiting = startup_seconds(Random(5), False, WAITING_FROM)[:700]
    for start in (100, 300, 600):
        without_readings(waiting, start)
    lost(waiting, 50)
    losing = startup_seconds(Random(6), True)
    for start in LOST_BLOCKS:
        lost(losing, start)
    return [
        Scenario('normal', with_fits(normal_seconds(Random(1)), arrivals)),
        Scenario('normal_type_1', with_fits(normal_seconds(Random(1)), arrivals), oscillator_type=1),
        Scenario('normal_calibrated', with_fits(normal_seconds(Random(1)), arrivals), calibrated=True),
        Scenario('aging', with_fits(aging, {51: 300.0, 401: 8000.0, 701: -8000.0, 1101: 3.0})),
        Scenario('startup', with_fits(startup_seconds(Random(2), True), {1: 3.0, 601: 300.0}), stop_when_done=True),
        Scenario('startup_waiting', with_fits(waiting, {1: 3.0, 501: 300.0})),
        Scenario(
            'startup_lost',
            with_fits(losing, {1: 300.0}),
            stop_when_done=True,
            initial_loop_time=200.0,
            max_loop_time=260.0,
        ),
    ]


@dataclass(frozen=True)
class Image:
    """An image traced."""

    name: str
    # Where its ROM holds the block of defaults the τ cell is copied
    # from, and τ's offset in it (docs/firmware/loop.md, "τ and G" and
    # "In every image").
    block: int
    tau_offset: int
    scenarios: Callable[[], list[Scenario]]
    # Whether it forms the aging slope once per fit and eases it in, the
    # 58503B's loop, and not afresh each update.
    once_per_fit: bool = False

    @property
    def stubs(self) -> dict[str, bytes]:
        return STUBS | ONCE_PER_FIT_STUBS if self.once_per_fit else STUBS

    @property
    def run(self) -> tuple[str, ...]:
        return RUN + ONCE_PER_FIT_RUN if self.once_per_fit else RUN

    @property
    def fields(self) -> list[tuple[str, tuple[str, ...]]]:
        return [*FIELDS.items(), *(ONCE_PER_FIT_FIELDS.items() if self.once_per_fit else ())]

    @property
    def globals(self) -> tuple[str, ...]:
        return GLOBALS + (ONCE_PER_FIT_GLOBALS if self.once_per_fit else EVERY_UPDATE_GLOBALS)

    @property
    def inputs(self) -> tuple[str, ...]:
        return INPUTS + ONCE_PER_FIT_INPUTS if self.once_per_fit else INPUTS

    @property
    def outputs(self) -> tuple[tuple[str, str, str], ...]:
        return OUTPUTS + ONCE_PER_FIT_OUTPUTS if self.once_per_fit else OUTPUTS


IMAGES = (
    Image('z3805a-3543b', 0x3094C, 0x14, history_scenarios),
    Image('58503a-3704', 0x30840, 0x14, history_scenarios),
    Image('58503b-1.01.04', 0x407B4, 0x18, once_per_fit_scenarios, once_per_fit=True),
)

# What each row records after its call: the stage's result, then each
# value as a column, and how to read it.
OUTPUTS = (
    ('ti_filtered', 'pll_state', 'f'),
    ('integral', 'loop_steering_state', 'f'),
    ('efc_base', 'pll_state', 'f'),
    ('efc', 'pll_state', 'f'),
    ('ti_sum', 'loop_steering_state', 'f'),
    ('readings', 'loop_steering_state', 'B'),
    ('seconds', 'loop_steering_state', 'B'),
    ('loop_time_constant', 'pll_state', 'f'),
    ('startup_state', 'pll_state', 'B'),
    ('settled_blocks', 'loop_steering_state', 'i'),
    ('proportional_gain', 'loop_steering_state', 'f'),
    ('integral_gain', 'loop_steering_state', 'f'),
    ('filter_weight', 'loop_steering_state', 'f'),
)
# x, the slope the last fit gave, and v, that slope eased in.
ONCE_PER_FIT_OUTPUTS = (
    ('aging_term', 'pll_state', 'f'),
    ('loop_efc_step', 'pll_state', 'f'),
)

INPUTS = (
    'stage',
    'same_stage',
    'valid',
    'reading',
    'uptime',
    'current',
    'reference_good',
    'questionable',
    'fit_b',
    'fit_c',
    'collecting',
    'history_ready',
)
ONCE_PER_FIT_INPUTS = ('fit_ready',)
FLOAT_INPUTS = ('reading', 'current', 'fit_b', 'fit_c')


def cell(value: float | int | str, fmt: str) -> str:
    if fmt == 'f':
        return f'{float_bits(value):08x}'
    return str(value)


def default(machine: Machine, offset: int) -> float:
    """A float of the ROM's block of defaults."""
    return bits_float(int.from_bytes(machine.rom[machine.image.block + offset :][:4], 'big'))


def set_gain(machine: Machine, scenario: Scenario) -> None:
    """efc_gain_set's call, with what pllp_task gives it."""
    if machine.image.once_per_fit:
        if scenario.calibrated:
            machine.call('calibration_block_read', b'')
        else:
            machine.write(machine.addresses['oscillator_type'], 'B', scenario.oscillator_type)
            machine.call('efc_calibration_defaults', b'')
        gain = machine.read(machine.addresses['scpi_value_DIAGnostic_ROSCillator_EFControl_ASLOPe'], 'I')
    else:
        gain = pushed_gain(machine.rom, machine.routines['pllp_task'], machine.routines['efc_gain_set'])
    machine.call('efc_gain_set', struct.pack('>I', gain))


def fresh(machine: Machine, scenario: Scenario) -> dict[str, str]:
    """RAM cleared and set for a scenario; the constants it set."""
    machine.machine.poke_bytes(RAM, bytes(RAM_SIZE))
    set_gain(machine, scenario)
    tau = scenario.max_loop_time or default(machine, machine.image.tau_offset)
    machine.write(machine.addresses['max_loop_time'], 'f', tau)
    settings = {'max_loop_time': tau}
    if machine.image.once_per_fit:
        initial = scenario.initial_loop_time or default(machine, INITIAL_LOOP_TIME_OFFSET)
        machine.write(machine.addresses['initial_loop_time'], 'f', initial)
        settings['initial_loop_time'] = initial
        machine.call('pll_init', b'')
    else:
        machine.write(machine.addresses['ti_setpoint'], 'f', SETPOINT)
        settings['ti_setpoint'] = SETPOINT
        machine.write(machine.field('pll_state', 'loop_time_constant'), 'f', FIRST_TIME_CONSTANT)
    machine.write(machine.addresses['scpi_value_DIAGnostic_ROSCillator_TCOefficient'], 'f', TEMPERATURE_COEFFICIENT)
    machine.write(machine.field('nv_settings_fields', 'holdover_limit_threshold'), 'f', THRESHOLD)
    machine.write(machine.field('nv_settings_fields', 'holdover_limit_state'), 'B', HOLDOVER_LIMIT_ON)
    machine.write(machine.field('pll_state', 'efc'), 'f', FIRST_EFC)
    settings |= {
        'tc_coefficient': TEMPERATURE_COEFFICIENT,
        'threshold': THRESHOLD,
        'first_efc': FIRST_EFC,
        'first_time_constant': machine.read(machine.field('pll_state', 'loop_time_constant'), 'f'),
    }
    gains = {
        name: f'{machine.read(machine.field("efc_gain_values", name), "I"):08x}'
        for name in ('gain', 'reciprocal_ti', 'reciprocal_tau', 'step_limit')
    }
    return gains | {name: f'{float_bits(value):08x}' for name, value in settings.items()}


def run(machine: Machine, scenario: Scenario) -> list[str]:
    """A scenario's rows: its constants as comments, then one row a call."""
    name = scenario.name
    constants = fresh(machine, scenario)
    lines = [f'# {name} {key} {value}' for key, value in constants.items()]
    handed_over = None
    for index, second in enumerate(scenario.seconds):
        if handed_over is not None:
            if index - handed_over > 100:
                break
            second.stage = 'pll_normal'
            second.same_stage = 0 if index == handed_over else 1
        machine.write(READING, 'f', second.reading)
        machine.write(VALID, 'I', second.valid)
        machine.write(UPTIME, 'I', second.uptime)
        machine.write(CURRENT, 'f', second.current)
        machine.write(machine.addresses['gps_reference_good'], 'B', second.reference_good)
        # The Z3805A 3543B has none (docs/firmware/loop.md, "The update
        # in the Z3805A 3543B").
        if 'gps_reference_questionable' in machine.addresses:
            machine.write(machine.addresses['gps_reference_questionable'], 'B', second.questionable)
        if not machine.image.once_per_fit:
            machine.write(machine.field('pll_state', 'efc_history.fit_b'), 'f', second.fit_b)
            machine.write(machine.field('pll_state', 'efc_history.fit_c'), 'f', second.fit_c)
        machine.write(machine.field('pll_state', 'aging_state'), 'B', PLL_AGING_COLLECTING if second.collecting else 0)
        if second.history_ready:
            machine.write(machine.field('pll_state', 'efc_history.stop_ptr'), 'B', 3)
            machine.write(machine.field('pll_state', 'efc_history.start_ptr'), 'B', 0)
        if machine.image.once_per_fit:
            machine.write(machine.field('aging_curve_state', 'b'), 'f', second.fit_b)
            machine.write(machine.field('aging_curve_state', 'c'), 'f', second.fit_c)
            machine.write(FIT_ABSENT, 'I', 0 if second.fit_ready else 1)
            machine.call('aging_fit_collect', b'')
        result = machine.call(second.stage, bytes([second.same_stage, 0])) & 0xFF
        # The causes the call added, then cleared, so that a row's
        # result and causes are its own call's.
        causes_at = machine.field('pll_state', 'hold_causes')
        size = machine.layout['pll_state.hold_causes'][1]
        causes = int.from_bytes(machine.machine.peek_bytes(causes_at, size), 'big')
        machine.machine.poke_bytes(causes_at, bytes(size))
        row = [name] + [cell(getattr(second, key), 'f' if key in FLOAT_INPUTS else 'd') for key in machine.image.inputs]
        row += [str(result), str(causes)]
        for member, structure, fmt in machine.image.outputs:
            row.append(cell(machine.read(machine.field(structure, member), fmt), fmt))
        lines.append('\t'.join(row))
        done = second.stage == 'startup_pll' and result == PLL_STAGE_RESULT_DONE
        if scenario.stop_when_done and done and handed_over is None:
            handed_over = index + 1
    return lines


def trace(image: Image) -> str:
    rom = (FIRMWARE / 'images' / f'{image.name}.bin').read_bytes()
    addresses = globals_of(image.name)
    missing = [name for name in image.globals if name not in addresses]
    if missing:
        sys.exit(f'{image.name}: no address for {missing}')
    machine = Machine(image, rom, names(image.name), addresses, layout(image.name, image.fields))
    check_callees(machine)
    columns = ['scenario', *image.inputs, 'result', 'hold_causes', *(member for member, _, _ in image.outputs)]
    lines = [
        f"# {image.name}: startup_pll and pll_normal run on mc683xx's CPU32 by tools/firmware/loop_trace.py;",
        '# do not edit.  Floats are IEEE single bits in hex.',
    ]
    for scenario in image.scenarios():
        lines += run(machine, scenario)
    return '\n'.join(['\t'.join(columns)] + lines) + '\n'


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--check', action='store_true', help='fail if a fixture is stale')
    arguments = parser.parse_args()
    stale = False
    FIXTURES.mkdir(parents=True, exist_ok=True)
    for image in IMAGES:
        path = FIXTURES / f'{image.name}.tsv'
        text = trace(image)
        if arguments.check:
            if not path.exists() or path.read_text() != text:
                print(f'{path.relative_to(ROOT)} is not what {image.name} gives', file=sys.stderr)
                stale = True
        else:
            path.write_text(text)
    sys.exit(1 if stale else 0)


if __name__ == '__main__':
    main()
