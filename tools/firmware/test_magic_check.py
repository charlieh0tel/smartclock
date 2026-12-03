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


def cast_constant(name: str, value: int) -> dict:
    """An enumerator as clang's JSON gives it where its value is cast to
    its type: in an enum a member wider than an int makes unsigned or
    long, and that member."""
    written = {'kind': 'ConstantExpr', 'value': str(value)}
    return {'kind': 'EnumConstantDecl', 'name': name, 'inner': [{'kind': 'ImplicitCastExpr', 'inner': [written]}]}


def enum(name: str, *constants: dict) -> dict:
    return {'kind': 'EnumDecl', 'name': name, 'inner': list(constants)}


class EnumValues(unittest.TestCase):
    def test_written_and_counted(self):
        node = enum('lamp', constant('LAMP_OFF'), constant('LAMP_ON'), constant('LAMP_BLINK', 4), constant('LAMP_FAST'))
        self.assertEqual(enum_values(node), {0: ['LAMP_OFF'], 1: ['LAMP_ON'], 4: ['LAMP_BLINK'], 5: ['LAMP_FAST']})

    def test_two_names_of_a_value(self):
        node = enum('mode', constant('MODE_IDLE', 0), constant('MODE_NONE', 0))
        self.assertEqual(enum_values(node), {0: ['MODE_IDLE', 'MODE_NONE']})

    def test_word_sentinels_left_out(self):
        signed = enum('selftest_failure', constant('SELFTEST_FAILED', 1), constant('SELFTEST_FAILURE_MIN', -0x8000))
        unsigned = enum('selftest_ram_failure', constant('SELFTEST_RAM_PATTERN', 1),
                        constant('SELFTEST_RAM_FAILURE_MAX', 0xffff))
        self.assertEqual(enum_values(signed), {1: ['SELFTEST_FAILED']})
        self.assertEqual(enum_values(unsigned), {1: ['SELFTEST_RAM_PATTERN']})

    def test_long_sentinels_left_out(self):
        signed = enum('task_error', constant('TASK_ERROR_NONE', 0), constant('TASK_ERROR_MIN', -0x80000000))
        unsigned = enum('psos_error', constant('PSOS_ERROR_NONE', 0), constant('PSOS_ERROR_MAX', 0xffffffff))
        self.assertEqual(enum_values(signed), {0: ['TASK_ERROR_NONE']})
        self.assertEqual(enum_values(unsigned), {0: ['PSOS_ERROR_NONE']})

    def test_long_sentinels_cast(self):
        signed = enum('task_error', constant('TASK_ERROR_NONE', 0), cast_constant('TASK_ERROR_MIN', -0x80000000))
        unsigned = enum('psos_error', cast_constant('PSOS_ERROR_NONE', 0), cast_constant('PSOS_ERROR_TIMEOUT', 129),
                        cast_constant('PSOS_ERROR_MAX', 0xffffffff))
        self.assertEqual(enum_values(signed), {0: ['TASK_ERROR_NONE']})
        self.assertEqual(enum_values(unsigned), {0: ['PSOS_ERROR_NONE'], 129: ['PSOS_ERROR_TIMEOUT']})

    def test_sentinel_only(self):
        node = enum('gps_request_code_word', constant('GPS_REQUEST_CODE_WORD_MIN', -0x8000))
        self.assertEqual(enum_values(node), {})

    def test_sentinel_value_named_otherwise_kept(self):
        node = enum('channel', constant('CHANNEL_NONE', 0xffff), constant('CHANNEL_MIN', -0x8000))
        self.assertEqual(enum_values(node), {0xffff: ['CHANNEL_NONE']})

    def test_sentinel_name_of_another_value_kept(self):
        node = enum('level', constant('LEVEL_MIN', 0), constant('LEVEL_MAX', 7))
        self.assertEqual(enum_values(node), {0: ['LEVEL_MIN'], 7: ['LEVEL_MAX']})


class BitEnum(unittest.TestCase):
    def test_bits(self):
        self.assertTrue(bit_enum('selftest_ram', {1: ['A'], 2: ['B']}))

    def test_one_bit_named_as_bits(self):
        self.assertTrue(bit_enum('selftest_failure', {1: ['SELFTEST_FAILED']}))

    def test_one_bit_not_named_as_bits(self):
        self.assertFalse(bit_enum('lamp', {1: ['LAMP_ON']}))

    def test_not_powers(self):
        self.assertFalse(bit_enum('lamp_bits', {1: ['A'], 3: ['B']}))

    def test_bits_widened(self):
        node = enum('selftest_qspi_failure', constant('SELFTEST_QSPI_A', 1), constant('SELFTEST_QSPI_B', 2),
                    constant('SELFTEST_QSPI_FAILURE_MIN', -0x8000))
        self.assertTrue(bit_enum('selftest_qspi_failure', enum_values(node)))


if __name__ == '__main__':
    unittest.main()
