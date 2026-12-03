"""Tests of magic_check.py's reading of enums, on clang's JSON written
here.

    python3 tools/firmware/test_magic_check.py
"""

import unittest

from magic_check import bit_enum, enum_values


def constant(name: str, value: int | None = None) -> dict:
    """An enumerator as clang's JSON gives it: its value, if written,
    on the expression it is initialized with."""
    inner = [] if value is None else [{'kind': 'ConstantExpr', 'value': str(value)}]
    return {'kind': 'EnumConstantDecl', 'name': name, 'inner': inner}


def enum(name: str, *constants: dict) -> dict:
    return {'kind': 'EnumDecl', 'name': name, 'inner': list(constants)}


class EnumValues(unittest.TestCase):
    def test_written_and_counted(self):
        node = enum('lamp', constant('LAMP_OFF'), constant('LAMP_ON'), constant('LAMP_BLINK', 4), constant('LAMP_FAST'))
        self.assertEqual(enum_values(node), {0: ['LAMP_OFF'], 1: ['LAMP_ON'], 4: ['LAMP_BLINK'], 5: ['LAMP_FAST']})

    def test_two_names_of_a_value(self):
        node = enum('mode', constant('MODE_IDLE', 0), constant('MODE_NONE', 0))
        self.assertEqual(enum_values(node), {0: ['MODE_IDLE', 'MODE_NONE']})


class BitEnum(unittest.TestCase):
    def test_bits(self):
        self.assertTrue(bit_enum('selftest_ram', {1: ['A'], 2: ['B']}))

    def test_one_bit_named_as_bits(self):
        self.assertTrue(bit_enum('selftest_failure', {1: ['SELFTEST_FAILED']}))

    def test_one_bit_not_named_as_bits(self):
        self.assertFalse(bit_enum('lamp', {1: ['LAMP_ON']}))

    def test_not_powers(self):
        self.assertFalse(bit_enum('lamp_bits', {1: ['A'], 3: ['B']}))


if __name__ == '__main__':
    unittest.main()
