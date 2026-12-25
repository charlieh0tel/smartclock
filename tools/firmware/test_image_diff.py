"""Tests of image_diff.py's label sizes: a label of an enum or struct
type is as large as the compiler lays it out, not as far as the next
named address.

    python3 tools/firmware/test_image_diff.py
"""

import pathlib
import unittest

from image_diff import label_sizes, type_size

BASE = pathlib.Path(__file__).resolve().parents[2] / 'third_party/firmware/analysis/z3805a-3543b'


class TypeSizeTest(unittest.TestCase):
    def test_primitives_need_no_sizes(self):
        self.assertEqual(type_size('uint16_t[3]'), 6)
        self.assertEqual(type_size('clock_record *'), 4)

    def test_unknown_without_sizes(self):
        self.assertIsNone(type_size('scpi_numeric_param'))

    def test_sizes_give_the_rest(self):
        self.assertEqual(type_size('scpi_numeric_param', {'scpi_numeric_param': 44}), 44)


class LabelSizesTest(unittest.TestCase):
    def test_enum_is_packed_by_its_values(self):
        sizes = label_sizes(BASE, {'scpi_language_choice', 'clock_record', 'uint8_t'})
        self.assertEqual(sizes['scpi_language_choice'], 1)
        self.assertEqual(sizes['clock_record'], 51)

    def test_enum_array_is_as_many_entries_as_it_counts(self):
        sizes = label_sizes(BASE, {'status_condition', 'status_condition[79]'})
        self.assertEqual(sizes['status_condition[79]'], 79 * sizes['status_condition'])


if __name__ == '__main__':
    unittest.main()
