# /// script
# requires-python = ">=3.12"
# ///
"""Finds the values the image's own code compares, for the function check
(function_check.py) to try at each comparison's edge.

A case whose variables lie on one side of a comparison in both copies
agrees whatever constant the C compares with: the Z3816A 4001's
holdover_recovery compared the holdover with 350 s where the image has
250 (0x47abc), and every case's holdover was 0.  So the constants come
from the image: comparisons reads a function's compares, bounds of
switches and tests of bits from its instructions, and calls of the
soft-float compares from the machine as they run; Boundaries watches a
case's run of the image's copy, notes what each comparison was given
and what memory had been read by then, sets a cell the compared value
came from so that the value lies just below, at and just above the
other, runs again, and gives the check each case that reached a new
edge, from which it goes on.  A value the machine computes from a cell
otherwise than by copying, negating or converting it is reached by the
slope two runs give.

A run starts with the cells set as pokes, which both copies' runs then
start with.
"""

import itertools
import math
import struct
from collections import Counter
from collections.abc import Callable, Iterator
from dataclasses import dataclass, field

# The kinds of comparison: of two integers of a size, one of an integer
# with zero, the bits a mask selects tested, and a soft-float compare's
# numbers.
INTEGER = "integer"
ZERO = "zero"
BITS = "bits"
NUMBER = "number"
# Where a comparison's first value lies by its second, one apart or, for
# a number, the next one a float holds; a switch's index, a tested bit
# alone set, no tested bit set and every other bit set are edges too, as
# (INDEX, index), (BIT, bit) and OTHERS.
BELOW, AT, ABOVE = "below", "at", "above"
INDEX = "index"
BIT = "bit"
NONE_SET = "none"
OTHERS = "others"

WORD = 2
LONG = 4
ADDRESS_MASK = 0xFFFFFFFF
DOUBLE = 8
# Instructions' operation words, CPU32RM, section 4 and appendix A: the
# size field, bits 7 and 6, by its value; an operation word less its
# size and effective address; and one less its register and data too.
SIZES = {0: 1, 1: 2, 2: 4}
SIZE_SHIFT = 6
SIZE_BITS = 3
EFFECTIVE_ADDRESS = 0x3F
MODE_SHIFT = 3
REGISTER_BITS = 7
REGISTER_SHIFT = 9
IMMEDIATE_OPERATIONS = 0xFF00
COMPARE_IMMEDIATE = 0x0C00
TEST = 0x4A00
AND_IMMEDIATE = 0x0200
SUBTRACT_IMMEDIATE = 0x0400
ADD_IMMEDIATE = 0x0600
QUICK_OPERATIONS = 0xF100
SUBTRACT_QUICK = 0x5100
ADD_QUICK = 0x5000
QUICK_ZERO = 8
COMPARE_LINE = 0xB
LINE_SHIFT = 12
OPERATION_MODE_SHIFT = 6
COMPARE_ADDRESS_WORD = 3
COMPARE_ADDRESS_LONG = 7
COMPARE_MEMORY = {4: 1, 5: 2, 6: 4}
BIT_TEST_IMMEDIATE = 0x0800
BIT_TEST_REGISTER = 0x0100
BIT_OPERATIONS = 0xFFC0
BIT_REGISTER_OPERATIONS = 0xF1C0
CONDITIONAL_BRANCH = 0x6200
INDEXED_JUMP = 0x4EFB
# An effective address's modes.
DATA_REGISTER, ADDRESS_REGISTER, INDIRECT, INCREMENT, DECREMENT, DISPLACED, INDEXED, OTHER = range(8)
ABSOLUTE_WORD, ABSOLUTE_LONG, PC_DISPLACED, PC_INDEXED, IMMEDIATE = range(5)
# An index's extension word: the index register, whether an address
# register, whether long, its scale, whether the word is the full
# format's, and there whether base and index are suppressed and how wide
# the displacement is.
INDEX_IS_ADDRESS = 0x8000
INDEX_IS_LONG = 0x0800
SCALE_SHIFT = 9
FULL_FORMAT = 0x0100
BASE_SUPPRESSED = 0x0080
INDEX_SUPPRESSED = 0x0040
DISPLACEMENT_SIZES = {1: 0, 2: 2, 3: 4}
# How many instructions after a compare a switch's jump through its
# table comes within.
SWITCH_REACH = 5
# The most cases of a switch and bits of a mask each tried alone.
MOST_CASES = 0x100
MOST_BITS = 8

# How near a computed number lies to the other to be at its edge,
# relatively: two of a float's steps.
NEAR = 2.5e-7
# How far from a zero a number at its edge is put.
OFF_ZERO = 1.0
# The most distinct pairs of values watched at one comparison in one
# run, and cells tried for one edge from one state.
PAIRS = 4
CELLS = 10
# The runs of the image's copy each edge not yet reached allows a search
# from a state, and the most a function's take in all.
RUNS_EACH = 12
MOST_RUNS = 4000
# The most cases of a function watched, spread over them all.
WATCHED_CASES = 24
# A run set off its case's path may not return: it is dropped after so
# many instructions.
STEPS = 50_000
# And the instructions a function's runs may take in all.
MOST_STEPS = 3_000_000
# A comparison's edge as its second value's.
MIRRORED = {BELOW: ABOVE, ABOVE: BELOW}
# How many of the reads before a comparison may be where its values came
# from, and how many the last cell read; how many cells its values are
# taken to be computed from; how many routines are tried for having
# written its cell; and how many states each edge is tried from.
READS = 400
LAST_READS = 8
COMPUTED_CELLS = 4
WRITERS = 4
TRIES = 3
# How many runs of a function's turn a state's comparisons to find paths
# to code none reached, and how many edges and cells each is turned by.
PATH_RUNS = 1000
TURNS = 3
TURN_CELLS = 5
# What a run's zero cells are filled with, by their place among them, as
# floats and as integers, so that a constant a zero hides, one it is
# multiplied by, shows; a cell filled so that the run does not return is
# left out, by halves.
FILL_FLOATS = tuple(1.5 + 0.25 * i for i in range(13))
FILL_INTEGERS = (3, 5, 2, 7, 4, 11, 6)
FILL_RUNS = 12
# How many of the other states a case led to are filled.
FILLED_STATES = 16


@dataclass(frozen=True)
class Operand:
    """An instruction's operand: its effective address's mode and
    register, its size, and where its extension words start."""

    mode: int
    register: int
    size: int
    extension: int

    def constant(self) -> bool:
        return self.mode == OTHER and self.register == IMMEDIATE


@dataclass(frozen=True)
class Comparison:
    """A comparison the image's code makes: its kind, the size of its
    integers, its two operands, the second an Operand or a value, and,
    for a switch's bound, how many cases its table has."""

    address: int
    kind: str
    size: int
    first: Operand | None = None
    second: Operand | int | None = None
    cases: int = 0

    def constant(self) -> bool:
        """Whether the instruction itself holds what it compares with."""
        return isinstance(self.second, int) or self.second is not None and self.second.constant()


def signed(value: int, size: int) -> int:
    """An integer of a size in bytes, signed."""
    return value - (1 << 8 * size) if value >> (8 * size - 1) & 1 else value


def immediate(words: Callable[[int], int], at: int, size: int) -> int:
    """An immediate of a size, from its extension words."""
    if size == LONG:
        return words(at) << 16 | words(at + WORD)
    return words(at) & ((1 << 8 * size) - 1)


def comparison(at: int, words: Callable[[int], int], following: list[int]) -> Comparison | None:
    """The comparison the instruction at an address makes, or None.
    words gives the word at an address; following are the addresses of
    the instructions after it.  A subtraction or addition of a constant
    whose result a branch tests is one, as a switch's bound is
    compiled."""
    opcode = words(at)
    size = SIZES.get(opcode >> SIZE_SHIFT & SIZE_BITS)
    mode, register = opcode >> MODE_SHIFT & REGISTER_BITS, opcode & REGISTER_BITS
    operation = opcode & IMMEDIATE_OPERATIONS
    held = LONG if size == LONG else WORD
    if mode == OTHER and register == IMMEDIATE and operation in (AND_IMMEDIATE, SUBTRACT_IMMEDIATE, ADD_IMMEDIATE):
        return None
    if operation == COMPARE_IMMEDIATE and size:
        value = immediate(words, at + WORD, size)
        operand = Operand(mode, register, size, at + WORD + held)
        return Comparison(at, INTEGER, size, operand, value, switch_cases(value, words, following))
    if operation == TEST and size:
        return Comparison(at, ZERO, size, Operand(mode, register, size, at + WORD), 0)
    if operation == AND_IMMEDIATE and size:
        value = immediate(words, at + WORD, size)
        return Comparison(at, BITS, size, Operand(mode, register, size, at + WORD + held), value)
    branches = bool(following) and is_branch(words(following[0]))
    if branches and size and mode != ADDRESS_REGISTER:
        value, extension = None, at + WORD
        if operation in (SUBTRACT_IMMEDIATE, ADD_IMMEDIATE):
            value, extension = immediate(words, at + WORD, size), at + WORD + held
            subtracts = operation == SUBTRACT_IMMEDIATE
        elif opcode & QUICK_OPERATIONS in (SUBTRACT_QUICK, ADD_QUICK):
            value = opcode >> REGISTER_SHIFT & REGISTER_BITS or QUICK_ZERO
            subtracts = opcode & QUICK_OPERATIONS == SUBTRACT_QUICK
        if value is not None:
            value = (value if subtracts else -value) & ((1 << 8 * size) - 1)
            operand = Operand(mode, register, size, extension)
            return Comparison(at, INTEGER, size, operand, value, switch_cases(value, words, following))
    if opcode >> LINE_SHIFT == COMPARE_LINE:
        other, how = opcode >> REGISTER_SHIFT & REGISTER_BITS, opcode >> OPERATION_MODE_SHIFT & REGISTER_BITS
        if how in (COMPARE_ADDRESS_WORD, COMPARE_ADDRESS_LONG):
            # pointers' comparison, whose edges are no value's
            return None
        if how in COMPARE_MEMORY:
            size = COMPARE_MEMORY[how]
            if mode != ADDRESS_REGISTER:
                return None
            return Comparison(
                at, INTEGER, size, Operand(INCREMENT, other, size, 0), Operand(INCREMENT, register, size, 0)
            )
        return Comparison(
            at, INTEGER, size, Operand(DATA_REGISTER, other, size, 0), Operand(mode, register, size, at + WORD)
        )
    if opcode & BIT_OPERATIONS == BIT_TEST_IMMEDIATE:
        size = LONG if mode == DATA_REGISTER else 1
        return Comparison(
            at, BITS, size, Operand(mode, register, size, at + 2 * WORD), 1 << words(at + WORD) % (8 * size)
        )
    return None


def is_branch(opcode: int) -> bool:
    """Whether an operation word is a conditional branch's, bhi to ble."""
    return CONDITIONAL_BRANCH <= opcode < COMPARE_LINE << LINE_SHIFT and opcode >> LINE_SHIFT == 6


def switch_cases(bound: int, words: Callable[[int], int], following: list[int]) -> int:
    """How many cases the switch has whose bound a compare tests, 0 if a
    jump through a table does not follow it."""
    jumps = any(words(at) == INDEXED_JUMP for at in following[:SWITCH_REACH])
    return bound + 1 if jumps and bound < MOST_CASES else 0


def comparisons(addresses: list[int], words: Callable[[int], int]) -> dict[int, Comparison]:
    """The comparisons among a function's instructions, given their
    addresses in order, by address."""
    ordered = sorted(addresses)
    found = {}
    for i, at in enumerate(ordered):
        made = comparison(at, words, ordered[i + 1 : i + 1 + SWITCH_REACH])
        if made is not None:
            found[at] = made
    return found


def word_reader(machine) -> Callable[[int], int]:
    """What gives the word at an address of the machine's memory."""
    return lambda at: int.from_bytes(machine.peek_bytes(at, WORD), "big")


def operand_address(machine, operand: Operand) -> int | None:
    """Where in memory an operand is, the instruction about to run; None
    for a register's or an immediate."""
    if operand.mode in (DATA_REGISTER, ADDRESS_REGISTER) or operand.constant():
        return None
    words, at = word_reader(machine), operand.extension
    if operand.mode == OTHER:
        if operand.register == ABSOLUTE_WORD:
            address = signed(words(at), WORD)
        elif operand.register == ABSOLUTE_LONG:
            address = immediate(words, at, LONG)
        elif operand.register == PC_DISPLACED:
            address = at + signed(words(at), WORD)
        else:
            address = indexed(machine, words, at, at)
    else:
        address = machine.read_register(f"A{operand.register}")
        if operand.mode == DECREMENT:
            address -= operand.size
        elif operand.mode == DISPLACED:
            address += signed(words(at), WORD)
        elif operand.mode == INDEXED:
            address = indexed(machine, words, at, address)
    return address & ADDRESS_MASK


def operand_value(machine, operand: Operand | int, address: int | None) -> int:
    """What an operand holds, at its operand_address, the instruction
    about to run."""
    if isinstance(operand, int):
        return operand
    if address is not None:
        return int.from_bytes(machine.peek_bytes(address, operand.size), "big")
    if operand.constant():
        return immediate(word_reader(machine), operand.extension, operand.size)
    register = ("D" if operand.mode == DATA_REGISTER else "A") + str(operand.register)
    return machine.read_register(register) & ((1 << 8 * operand.size) - 1)


def indexed(machine, words: Callable[[int], int], at: int, base: int) -> int:
    """An indexed effective address, its extension word at at."""
    extension = words(at)
    index = machine.read_register(("A" if extension & INDEX_IS_ADDRESS else "D") + str(extension >> 12 & REGISTER_BITS))
    if not extension & INDEX_IS_LONG:
        index = signed(index & 0xFFFF, WORD)
    index <<= extension >> SCALE_SHIFT & 3
    if not extension & FULL_FORMAT:
        return base + index + signed(extension & 0xFF, 1)
    size = DISPLACEMENT_SIZES.get(extension >> 4 & 3, 0)
    displacement = signed(immediate(words, at + WORD, size), size) if size else 0
    return (
        (0 if extension & BASE_SUPPRESSED else base) + (0 if extension & INDEX_SUPPRESSED else index) + displacement
    )


def next_float(value: float, up: bool) -> float:
    """The next number a float holds past a value, up or down."""
    nearest = struct.unpack(">f", struct.pack(">f", value))[0]
    if nearest > value if up else nearest < value:
        return nearest
    if nearest == 0:
        return OFF_ZERO if up else -OFF_ZERO
    bits = struct.unpack(">I", struct.pack(">f", nearest))[0]
    bits += 1 if (nearest > 0) == up else -1
    return struct.unpack(">f", struct.pack(">I", bits))[0]


def holds(value: float) -> bool:
    """Whether a float holds a number exactly."""
    try:
        return struct.unpack(">f", struct.pack(">f", value))[0] == value
    except OverflowError:
        return False


def edges(site: Comparison, first, second) -> set:
    """The edges a comparison's two values are at."""
    if site.kind == BITS:
        selected = first & second
        found = {NONE_SET} if selected == 0 else set()
        if selected and selected & selected - 1 == 0:
            found.add((BIT, selected))
        if selected == 0 and first == ~second & ((1 << 8 * site.size) - 1):
            found.add(OTHERS)
        return found
    if site.kind == ZERO:
        return {AT if first == 0 else ABOVE}
    if site.kind == INTEGER:
        found = {(INDEX, first)} if first < site.cases else set()
        apart = signed(first - second & ((1 << 8 * site.size) - 1), site.size)
        return found | {edge for edge, by in ((BELOW, -1), (AT, 0), (ABOVE, 1)) if apart == by}
    if first == second:
        return {AT}
    if not (math.isfinite(first) and math.isfinite(second)):
        return set()
    near = (
        second == 0
        or abs(first - second) <= abs(second) * NEAR
        or abs(first - second) <= 1 and first == int(first) and second == int(second)
    )
    return {BELOW if first < second else ABOVE} if near else set()


def wanted(site: Comparison, second) -> list:
    """The edges to try of a comparison with a second value."""
    if site.kind == BITS:
        bits = [1 << i for i in range(8 * site.size) if second >> i & 1]
        # a mask of more is a width's, not a test's
        return [NONE_SET, OTHERS, *((BIT, bit) for bit in bits)] if len(bits) <= MOST_BITS else []
    if site.kind == ZERO:
        return [AT, ABOVE]
    if site.kind == NUMBER:
        return [BELOW, AT, ABOVE] if math.isfinite(second) else []
    return [BELOW, AT, ABOVE, *((INDEX, index) for index in range(site.cases))]


def edge_text(edge) -> str:
    """An edge as a report names it."""
    return edge if isinstance(edge, str) else f"{edge[0]} {edge[1]:#x}"


def aim(site: Comparison, edge, first, second):
    """The first value that puts a comparison at an edge, given the two
    now; None if none does."""
    if site.kind == BITS:
        full = (1 << 8 * site.size) - 1
        if edge == OTHERS:
            return ~second & full
        return first & ~second & full | (edge[1] if edge != NONE_SET else 0)
    if site.kind in (INTEGER, ZERO):
        if edge not in (BELOW, AT, ABOVE):
            return edge[1]
        return second + {BELOW: -1, AT: 0, ABOVE: 1}[edge] & ((1 << 8 * site.size) - 1)
    if edge == AT:
        return second
    try:
        return next_float(second, edge == ABOVE)
    except OverflowError:
        return None


# A cell a run read, that a value it compared may have come from: its
# address and its bytes, or the name of a routine called and D0 as it
# returned.
type Cell = tuple[int | str, bytes]
# Cells set before a run, by address, and routines answered in their
# place, by name, with D0's bytes, none for a routine without a result.
type Pokes = dict[int | str, bytes]


def integer_encodings(held: bytes, value: int, size: int) -> Iterator[Callable[[int], bytes | None]]:
    """How a cell may hold an integer compared at a size, each as what
    gives the bytes that make it another."""
    width = min(len(held), size)
    raw = int.from_bytes(held, "big")
    low = (1 << 8 * width) - 1
    mask = (1 << 8 * size) - 1
    if raw & low == value or signed(raw & low, width) & mask == value:
        yield lambda target: (raw & ~low | target & low).to_bytes(len(held), "big")
    elif -raw & low == value:
        yield lambda target: (raw & ~low | -target & low).to_bytes(len(held), "big")


def number_encodings(held: bytes, value: float) -> Iterator[Callable[[float], bytes | None]]:
    """How a cell may hold a compared number, as integer_encodings."""
    if len(held) == DOUBLE:
        if struct.unpack(">d", held)[0] == value:
            yield lambda target: struct.pack(">d", target)
        return
    if len(held) == LONG:
        real = struct.unpack(">f", held)[0]
        if real == value:
            yield lambda target: struct.pack(">f", target)
        elif real == -value:
            yield lambda target: struct.pack(">f", -target)
    raw = int.from_bytes(held, "big")
    for whole, has_sign in ((raw, False), (signed(raw, len(held)), True)):
        if whole == value:
            yield lambda target, has_sign=has_sign: whole_bytes(target, value, len(held), has_sign)
            return


def whole_bytes(target: float, value: float, size: int, has_sign: bool) -> bytes | None:
    """An integer cell's bytes for a number: the whole number on the same
    side of the constant that a target a float's step off it is."""
    nearest = round(target)
    if nearest != target:
        nearest = math.floor(target) if target < nearest else math.ceil(target)
    try:
        return nearest.to_bytes(size, "big", signed=has_sign)
    except OverflowError:
        return None


@dataclass
class Seen:
    """A comparison's two values in a run, and how many of the run's
    reads came before."""

    site: Comparison
    first: int | float
    second: int | float
    reads: int


@dataclass
class Observation:
    """A run of the image's copy: whether it returned, what its
    comparisons were given, the cells it read, in order, each its
    address, size and value, or a routine's name with D0 as it returned,
    of size 0 for one without a result; the addresses it ran, as the
    image has them; and how many instructions it took."""

    returned: bool
    seen: list[Seen]
    reads: list[tuple[int | str, int, int]]
    ran: set[int]
    steps: int


@dataclass
class State:
    """Where to look on from: the cells set, and what a run of it saw."""

    pokes: Pokes
    observation: Observation


@dataclass
class Memory:
    """What a case starts a run with: base gives an address's bytes, of
    a length, None where the check sets no cell."""

    base: Callable[[int, int], bytes | None]

    def start(self, address: int, size: int, pokes: Pokes) -> bytes | None:
        """A cell's bytes as a run with pokes starts."""
        if isinstance(address, str):
            return pokes.get(address)
        held = self.base(address, size)
        if held is None:
            return None
        held = bytearray(held)
        for at, contents in pokes.items():
            if isinstance(at, str):
                continue
            for i, byte in enumerate(contents):
                if 0 <= at + i - address < size:
                    held[at + i - address] = byte
        return bytes(held)

    def cells(self, state: State, reads: int) -> list[Cell]:
        """The cells a run had read, the last first, which still held
        what it started with; two longs read together as a double's
        too."""
        found: dict[Cell, None] = {}
        previous = None
        for address, size, value in reversed(state.observation.reads[max(0, reads - READS) : reads]):
            if isinstance(address, str) and not size:
                continue
            if isinstance(address, str):
                found.setdefault((address, value.to_bytes(size, "big")))
                previous = None
                continue
            held = self.start(address, size, state.pokes)
            if held is None or int.from_bytes(held, "big") != value:
                continue
            found.setdefault((address, held))
            if previous is not None and size == len(previous[1]) == LONG and abs(previous[0] - address) == LONG:
                low, high = sorted([(address, held), previous])
                found.setdefault((low[0], low[1] + high[1]))
            previous = (address, held)
        return list(found)

    def last(self, state: State, reads: int) -> tuple[int, bytes, int] | None:
        """The last cell a run had read that a run may start with set,
        but the calls' results: its address, its bytes at the start and
        the value read, which the run may have written since."""
        for address, size, value in reversed(state.observation.reads[max(0, reads - LAST_READS) : reads]):
            held = None if isinstance(address, str) else self.start(address, size, state.pokes)
            if held is not None:
                return address, held, value
        return None

    def counted(self, state: State, reads: int) -> list[Cell]:
        """The last cell read, as it started, if the run had written it
        since: a count, say, one more than it started."""
        match self.last(state, reads):
            case (address, held, value) if int.from_bytes(held, "big") != value:
                return [(address, held)]
        return []

    def unwritten(self, state: State, reads: int) -> Iterator[tuple[int, bytes, Pokes]]:
        """The last cell read, with each routine that had returned by
        then, the last first, answered in its place as it returned: one
        of them may write the cell, whatever the run starts it with."""
        read = self.last(state, reads)
        if read is None:
            return
        address, held, value = read
        routines = {
            name: result.to_bytes(size, "big") if size else b""
            for name, size, result in state.observation.reads[max(0, reads - READS) : reads]
            if isinstance(name, str) and name not in state.pokes
        }
        for name in list(reversed(routines))[:WRITERS]:
            yield address, value.to_bytes(len(held), "big"), {name: routines[name]}


def solved(first: float, stepped: float, target: float) -> float | None:
    """How many steps reach a target, by the slope one gave; None if it
    gave none."""
    apart = stepped - first
    return None if apart == 0 or not math.isfinite(apart) else (target - first) / apart


@dataclass
class Boundaries:
    """A function's comparisons and the edges its cases have reached.
    sites are those its instructions make, by address, a call of a
    soft-float compare being one more as it runs; literals the longs its
    instructions hold, by which a number compared is known for a
    constant; and successors where control goes on to from each
    instruction.  Then what the search has found: each comparison's edges
    reached and the constants it was seen to compare with, and the
    instructions run; how often each edge was tried for; whether a
    case's zero cells were filled; and how many runs of the image's copy
    it all took, how many of them turned a comparison (paths), and their
    instructions."""

    sites: dict[int, Comparison]
    literals: set[int]
    successors: dict[int, tuple[int, ...]]
    reached: dict[int, set] = field(default_factory=dict)
    tries: dict[tuple, int] = field(default_factory=dict)
    compared: dict[int, set] = field(default_factory=dict)
    ran: set[int] = field(default_factory=set)
    filled: bool = False
    runs: int = 0
    turns: int = 0
    steps: int = 0

    def spent(self) -> bool:
        """Whether the function's runs, or their instructions, are used
        up."""
        return self.steps >= MOST_STEPS or self.runs >= MOST_RUNS

    def complete(self) -> bool:
        """Whether every comparison its instructions make was run."""
        return all(at in self.reached for at in self.sites)

    def constants(self) -> dict[int, set]:
        """Each comparison with a constant that was run or that an
        instruction makes, by address, and its edges not reached; None
        for one never run."""
        found = {at: None for at, site in self.sites.items() if site.constant() and at not in self.reached}
        for at, compared in self.compared.items():
            if compared:
                found[at] = {edge for site, value in compared for edge in wanted(site, value)} - self.reached[at]
        return found

    def missed(self) -> list[str]:
        """What is left of the comparisons with a constant, as a report
        says it."""
        return [
            f"{at:#x} never run" if left is None else f"{at:#x} {', '.join(sorted(map(edge_text, left)))}"
            for at, left in sorted(self.constants().items())
            if left is None or left
        ]

    def note(self, observation: Observation) -> bool:
        """Notes the edges and code a run reached; whether any was new."""
        new = not observation.ran <= self.ran
        self.ran |= observation.ran
        for seen in observation.seen:
            at = seen.site.address
            if at not in self.reached:
                self.reached[at], self.compared[at] = set(), set()
                new = True
            for constant, value in ((self.constant(seen, False), seen.second), (self.constant(seen, True), seen.first)):
                if constant:
                    self.compared[at].add((seen.site, value))
            found = edges(seen.site, seen.first, seen.second) - self.reached[at]
            if found:
                self.reached[at] |= found
                new = True
        return new

    def constant(self, seen: Seen, mirrored: bool) -> bool:
        """Whether a comparison's second value, or first if mirrored, is
        a constant."""
        if seen.site.kind != NUMBER:
            return not mirrored and seen.site.constant()
        value = seen.first if mirrored else seen.second
        try:
            packed = struct.pack(">f" if seen.site.size == LONG else ">d", value)
        except OverflowError:
            return False
        return all(long in self.literals for (long,) in struct.iter_unpack(">I", packed))

    def explore(self, observe: Callable[[Pokes], Observation], memory: Memory) -> Iterator[Pokes]:
        """The cells to set for each run that reaches an edge or code
        none did, from the case observe runs."""

        def run(pokes: Pokes) -> Observation | None:
            self.runs += 1
            observation = observe(pokes)
            self.steps += observation.steps
            return observation if observation.returned else None

        first = run({})
        if first is None:
            return
        self.note(first)
        states = [State({}, first)]
        yield from self.onward(states, 0, memory, run)
        yield from self.paths(states, memory, run)
        if not self.filled:
            self.filled = True
            filled = []
            for pokes, observation in fills(states[0], memory, run, FILL_RUNS):
                yield pokes
                if self.note(observation):
                    filled.append(State(pokes, observation))
            yield from self.onward(filled, 0, memory, run)
            # and where each other state leads, the cells its comparisons
            # read left as they are
            for state in states[1 : 1 + FILLED_STATES]:
                for pokes, observation in fills(state, memory, run, 1, compared=False):
                    self.note(observation)
                    yield pokes

    def paths(
        self, states: list[State], memory: Memory, run: Callable[[Pokes], Observation | None]
    ) -> Iterator[Pokes]:
        """The cells to set for each run that reaches something new where
        that needs several variables set at once: while code is left
        that no run reached, each comparison of a state that ran up to
        some is turned the other way, whatever other runs did there, and
        each new path so found is a state itself."""
        ran = Counter(at for state in states for at in state.observation.ran)
        known = {frozenset(state.observation.ran) for state in states}
        pending = list(states)
        oldest = False
        while pending and self.turns < PATH_RUNS and not self.spent() and not self.complete():
            pending = [state for state in pending if self.borders(state)]
            if not pending:
                return
            # what has run least often is likeliest to lead on, but by
            # turns the oldest, which a path of its own may keep waiting
            oldest = not oldest
            state = (
                pending[0] if oldest
                else max(pending, key=lambda state: sum(1 / ran[at] for at in state.observation.ran))
            )
            pending.remove(state)
            for seen in reversed(state.observation.seen):
                now = edges(seen.site, seen.first, seen.second)
                for edge in [edge for edge in wanted(seen.site, seen.second) if edge not in now][:TURNS]:
                    for pokes in itertools.islice(self.approaches(state, seen, edge, memory, run), TURN_CELLS):
                        self.turns += 1
                        observation = run(pokes)
                        if observation is None or frozenset(observation.ran) in known:
                            continue
                        known.add(frozenset(observation.ran))
                        ran.update(observation.ran)
                        turned = State(pokes, observation)
                        if self.note(observation):
                            pending.append(turned)
                            yield pokes
                            yield from self.onward([turned], 0, memory, run)
                        else:
                            pending.append(turned)
                        break

    def borders(self, state: State) -> bool:
        """Whether a state ran an instruction that may go on to one no
        run reached."""
        return any(
            to not in self.ran for at in state.observation.ran for to in self.successors.get(at, ())
        )

    def onward(
        self, states: list[State], start: int, memory: Memory, run: Callable[[Pokes], Observation | None]
    ) -> Iterator[Pokes]:
        """The cells to set for each run that reaches something new by
        one more edge than a state from start on, each a state itself."""
        limit = self.runs
        while start < len(states):
            state = states[start]
            start += 1
            limit += RUNS_EACH * sum(
                edge not in self.reached[seen.site.address]
                for seen in state.observation.seen
                for edge in wanted(seen.site, seen.second)
            )
            for seen in state.observation.seen:
                at = seen.site.address
                for edge in wanted(seen.site, seen.second):
                    if edge in self.reached[at] or self.tries.get((at, edge), 0) >= TRIES:
                        continue
                    self.tries[at, edge] = self.tries.get((at, edge), 0) + 1
                    for pokes in self.approaches(state, seen, edge, memory, run):
                        if self.spent() or self.runs >= limit:
                            return
                        observation = run(pokes)
                        if observation is not None and self.note(observation):
                            states.append(State(pokes, observation))
                            yield pokes
                        if edge in self.reached[at]:
                            break

    def approaches(
        self, state: State, seen: Seen, edge, memory: Memory, run: Callable[[Pokes], Observation | None]
    ) -> Iterator[Pokes]:
        """The cells to set for each try at putting a comparison at an
        edge: each cell its value may be a copy of set to what does,
        then each it may be computed from."""
        cells = memory.cells(state, seen.reads)
        for mirrored in (False, True):
            # the value to move, the constant the other
            if self.constant(seen, not mirrored) and (mirrored or not self.constant(seen, mirrored)):
                continue
            site, value = seen.site, seen.second if mirrored else seen.first
            if mirrored:
                target = aim(site, MIRRORED.get(edge, edge), seen.second, seen.first)
            else:
                target = aim(site, edge, seen.first, seen.second)
            if target is None:
                continue
            copies = ((address, held, {}) for address, held in cells)
            candidates = itertools.chain(
                itertools.islice(copies, 1), memory.unwritten(state, seen.reads), copies
            )
            tried = 0
            for address, held, answered in candidates:
                encodings = (
                    number_encodings(held, value) if site.kind == NUMBER else integer_encodings(held, value, site.size)
                )
                for encode in encodings:
                    try:
                        contents = encode(target)
                    except (OverflowError, struct.error):
                        continue
                    if contents is not None and (answered or contents != held):
                        tried += 1
                        yield {**state.pokes, **answered, address: contents}
                if tried >= CELLS:
                    break
            if site.kind == BITS:
                continue
            for address, held in [*memory.counted(state, seen.reads), *cells[:COMPUTED_CELLS]]:
                yield from self.computed(state, seen, mirrored, target, address, held, run)

    def computed(
        self, state: State, seen: Seen, mirrored: bool, target, address: int, held: bytes,
        run: Callable[[Pokes], Observation | None],
    ) -> Iterator[Pokes]:
        """The cell set to what the slope between two runs says puts a
        comparison's value at a target."""
        site = seen.site

        def value_with(contents: bytes) -> float | None:
            observation = run({**state.pokes, address: contents})
            values = [
                each.second if mirrored else each.first
                for each in (observation.seen if observation else ())
                if each.site.address == site.address
            ]
            changed = [value for value in values if value != start]
            return changed[0] if changed else None

        start = seen.second if mirrored else seen.first
        for encode, now, step in steps(held, site.kind == NUMBER):
            try:
                stepped = value_with(encode(now + step))
                if stepped is None:
                    continue
                if site.kind != NUMBER:
                    apart = signed(stepped - start & ((1 << 8 * site.size) - 1), site.size)
                    away = signed(target - start & ((1 << 8 * site.size) - 1), site.size)
                    if apart and away % apart == 0:
                        yield {**state.pokes, address: encode(now + step * (away // apart))}
                    continue
                count = solved(start, stepped, target)
                if count is None:
                    continue
                if isinstance(now, int):
                    # a whole number of steps, to the target's side of
                    # the other value
                    fixed = seen.first if mirrored else seen.second
                    more = (target > fixed) == (stepped > start)
                    count = round(count) if target == fixed else math.ceil(count) if more else math.floor(count)
                yield {**state.pokes, address: encode(now + step * count)}
            except (OverflowError, struct.error, ValueError):
                continue


def steps(held: bytes, number: bool) -> Iterator[tuple[Callable, float, float]]:
    """A cell's values a computed value's slope is found by: how to hold
    one, the one it holds and a step from it."""
    if number and len(held) == LONG:
        now = struct.unpack(">f", held)[0]
        if math.isfinite(now) and (now == 0 or 1e-20 < abs(now) < 1e20):
            yield lambda value: struct.pack(">f", value), now, now / 2 or OFF_ZERO
    if number and len(held) == DOUBLE:
        now = struct.unpack(">d", held)[0]
        if math.isfinite(now):
            yield lambda value: struct.pack(">d", value), now, now / 2 or OFF_ZERO
        return
    if len(held) <= LONG:
        size = len(held)
        now = int.from_bytes(held, "big", signed=True)
        yield lambda value: (round(value) & ((1 << 8 * size) - 1)).to_bytes(size, "big"), now, 1


def fills(
    state: State, memory: Memory, run: Callable[[Pokes], Observation | None], most: int, compared: bool = True
) -> Iterator[tuple[Pokes, Observation]]:
    """The state's zero cells filled, in runs that return, at most so
    many for each of the two fillings; not compared, but those its
    comparisons read last before."""
    kept = (
        set()
        if compared
        else {last[0] for seen in state.observation.seen if (last := memory.last(state, seen.reads)) is not None}
    )
    zero = [
        (address, held)
        for address, held in reversed(memory.cells(state, len(state.observation.reads)))
        if isinstance(address, int) and address not in kept and len(held) <= LONG and not any(held)
    ]
    for floats in (True, False):
        filled = {
            address: struct.pack(">f", FILL_FLOATS[i % len(FILL_FLOATS)])
            if floats and len(held) == LONG
            else FILL_INTEGERS[i % len(FILL_INTEGERS)].to_bytes(len(held), "big")
            for i, (address, held) in enumerate(zero)
        }
        if floats and not any(len(held) == LONG for _, held in zero):
            continue
        pending, runs = [list(filled)], 0
        while pending and runs < most:
            part = pending.pop(0)
            if not part:
                continue
            pokes = {**state.pokes, **{address: filled[address] for address in part}}
            runs += 1
            observation = run(pokes)
            if observation is not None:
                yield pokes, observation
            elif len(part) > 1:
                pending += [part[: len(part) // 2], part[len(part) // 2 :]]
