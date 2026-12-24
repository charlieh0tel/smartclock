# /// script
# requires-python = ">=3.12"
# ///
"""Tests of boundaries.py: the comparisons it reads from instructions'
words, assembled by hand, their edges, and its search, over code played
here in Python in place of the image's.

    python3 tools/firmware/test_boundaries.py
"""

import struct
import unittest

from boundaries import (
    ABOVE,
    AT,
    BELOW,
    BITS,
    DATA_REGISTER,
    INTEGER,
    NONE_SET,
    NUMBER,
    OTHER,
    OTHERS,
    ZERO,
    Boundaries,
    Comparison,
    Memory,
    Observation,
    Operand,
    Seen,
    aim,
    comparison,
    edges,
    wanted,
)

# Where the played code and its cells lie.
CODE = 0x1000
CELLS = 0x100000


def decoded(*words: int, following: tuple[int, ...] = ()) -> Comparison | None:
    """The comparison of an instruction, its words at CODE, with the first
    words of the instructions after it."""
    memory = dict(zip(range(CODE, CODE + 2 * len(words), 2), words))
    after = [0x2000 + 2 * i for i in range(len(following))]
    memory.update(zip(after, following))
    return comparison(CODE, memory.__getitem__, after)


class Decoding(unittest.TestCase):
    def test_compare_with_an_immediate(self):
        # cmpi.b #65,1(a2), the Z3816A 4001's at 0x4aeda
        found = decoded(0x0C2A, 0x0041, 0x0001)
        self.assertEqual((found.kind, found.size, found.second), (INTEGER, 1, 65))
        self.assertEqual((found.first.mode, found.first.register, found.first.extension), (5, 2, CODE + 4))

    def test_compare_with_a_long_immediate(self):
        # cmpi.l #675,d0
        self.assertEqual(decoded(0x0C80, 0x0000, 0x02A3).second, 675)

    def test_test_is_of_zero(self):
        # tst.b 0x10147a
        found = decoded(0x4A39, 0x0010, 0x147A)
        self.assertEqual((found.kind, found.first.mode), (ZERO, OTHER))

    def test_compare_of_a_register(self):
        # cmp.l 6(a2),d0, the Z3817A 3752's at 0x46954
        found = decoded(0xB0AA, 0x0006)
        self.assertEqual((found.first.mode, found.first.register), (DATA_REGISTER, 0))
        self.assertFalse(found.constant())

    def test_a_subtraction_is_one_only_before_a_branch(self):
        # subq.l #5,d0, then bhi.w and a switch's jump, and alone
        self.assertEqual(decoded(0x5B80, following=(0x6200, 0x303B, 0x4E71, 0x4EFB)).cases, 6)
        self.assertIsNone(decoded(0x5B80, following=(0x4E75,)))

    def test_bits(self):
        # andi.w #0x602e,d0 and btst #3,d0
        self.assertEqual(decoded(0x0240, 0x602E).second, 0x602E)
        self.assertEqual(decoded(0x0800, 0x0003).second, 8)

    def test_a_status_register_s_mask_is_none(self):
        # andi #imm,sr
        self.assertIsNone(decoded(0x027C, 0xF8FF))


class Edges(unittest.TestCase):
    def test_integers_wrap(self):
        site = Comparison(CODE, INTEGER, 1)
        self.assertEqual(edges(site, 0xFF, 0), {BELOW})
        self.assertEqual(edges(site, 6, 5), {ABOVE})
        self.assertEqual(edges(site, 7, 5), set())

    def test_numbers_next_to_a_constant(self):
        site = Comparison(CODE, NUMBER, 4)
        self.assertEqual(edges(site, 250.0, 250.0), {AT})
        self.assertEqual(edges(site, 249.0, 250.0), {BELOW})
        self.assertEqual(edges(site, 350.0, 250.0), set())
        below = aim(site, BELOW, 0.0, 1e-7)
        self.assertLess(below, 1e-7)
        self.assertEqual(edges(site, below, 1e-7), {BELOW})

    def test_each_bit_of_a_mask(self):
        site = Comparison(CODE, BITS, 2)
        for edge in wanted(site, 0x602E):
            self.assertIn(edge, edges(site, aim(site, edge, 0x1234, 0x602E), 0x602E))
        self.assertIn(OTHERS, wanted(site, 0x602E))
        self.assertIn(NONE_SET, wanted(site, 0x602E))

    def test_a_width_s_mask_is_no_test(self):
        self.assertEqual(wanted(Comparison(CODE, BITS, 4), 0xFFFF), [])


class Played:
    """Code played in Python: its cells, and a function that reads them
    through read, tells compared of each comparison's site and values,
    and marks the addresses it runs."""

    def __init__(self, cells: dict[int, bytes], code):
        self.cells, self.code = cells, code

    def base(self, address: int, size: int) -> bytes | None:
        held = self.cells.get(address)
        return held if held is not None and len(held) == size else None

    def observe(self, pokes) -> Observation:
        cells, reads, seen, ran = {**self.cells, **pokes}, [], [], set()

        def read(address: int) -> bytes:
            held = cells[address]
            reads.append((address, len(held), int.from_bytes(held, "big")))
            return held

        def compared(site: Comparison, first, second) -> None:
            ran.add(site.address)
            seen.append(Seen(site, first, second, len(reads)))

        self.code(read, compared, ran)
        return Observation(True, seen, reads, ran, 1)


def integer(held: bytes) -> int:
    return int.from_bytes(held, "big")


def constant_site(address: int, kind: str, size: int, value: int) -> Comparison:
    return Comparison(address, kind, size, Operand(DATA_REGISTER, 0, size, 0), value)


class Search(unittest.TestCase):
    def search(self, played: Played, sites: list[Comparison], literals: set[int], successors=None) -> Boundaries:
        boundaries = Boundaries({site.address: site for site in sites}, literals, successors or {})
        list(boundaries.explore(played.observe, Memory(played.base)))
        return boundaries

    def test_a_duration_converted_to_a_float(self):
        """holdover_recovery's 250 s: a long, one more than its cell
        holds, compared as a float."""
        site = Comparison(0x2001, NUMBER, 4)

        def code(read, compared, ran):
            duration = integer(read(CELLS)) + 1
            compared(site, float(duration), 250.0)

        found = self.search(
            Played({CELLS: bytes(4)}, code), [], set(struct.unpack(">I", struct.pack(">f", 250.0)))
        )
        self.assertEqual(found.reached[site.address], {BELOW, AT, ABOVE})

    def test_a_branch_behind_two_others(self):
        """A comparison that runs only with one cell set and another
        clear, each tested on its own path."""
        first, second = constant_site(0x2000, INTEGER, 1, 5), constant_site(0x2010, ZERO, 1, 0)
        third = constant_site(0x2020, INTEGER, 1, 65)

        def code(read, compared, ran):
            state = integer(read(CELLS))
            compared(first, state, 5)
            alarm = integer(read(CELLS + 1))
            compared(second, alarm, 0)
            if state == 5 and alarm == 0:
                compared(third, integer(read(CELLS + 2)), 65)

        found = self.search(
            Played({CELLS: b"\0", CELLS + 1: b"\1", CELLS + 2: b"\0"}, code),
            [first, second, third],
            set(),
            {0x2010: (0x2020, 0x2030)},
        )
        self.assertEqual(found.missed(), [])

    def test_what_no_cell_reaches_is_missed(self):
        site = constant_site(0x2000, INTEGER, 1, 5)
        found = self.search(Played({}, lambda read, compared, ran: compared(site, 0, 5)), [site], set())
        self.assertEqual(found.missed(), ["0x2000 above, at, below"])


if __name__ == "__main__":
    unittest.main()
