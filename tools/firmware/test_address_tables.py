"""Tests of address_tables.py's reading of a names file and its tables,
on names files and documents written here.

    python3 tools/firmware/test_address_tables.py
"""

import unittest

import pathlib
import tempfile

from address_tables import ABSENT, Image, fill, named_addresses, read_names

PRIMARY = Image('Model 1', {'float_add': '0x100', 'installer_start': 'installer::0x100400'})
SECOND = Image('Model 2', {'float_add': '0x200'})
IMAGES = [PRIMARY, SECOND]
OPEN = '<!-- address_tables.py float_add installer_start -->'
CLOSE = '<!-- end address_tables.py -->'
HEADING = '| Name | Model 1 | Model 2 |'
RULE = '| ---- | ------- | ------- |'
FILLED = [HEADING, RULE, '| `float_add` | `0x100` | `0x200` |',
          '| `installer_start` | `installer::0x100400` | %s |' % ABSENT]


def document(*lines):
    return '\n'.join(['Before.', '', *lines, '', 'After.'])


class ReadNames(unittest.TestCase):
    def test_named_rows_only(self):
        text = '\n'.join(['# a comment', '', '0x100\tfunction\tfloat_add\tsoftfloat.md',
                          '0x104\tlabel\ttable\tread', '0x108\tentry\t\tread',
                          '0x100\tlocal\tcount\tread\t\tint @ 4', '0x10c\tcall\tprint\tread'])
        self.assertEqual(read_names(text, 'names.tsv'), {'float_add': '0x100', 'table': '0x104'})

    def test_same_row_twice(self):
        row = 'installer::0x107290\tlabel\tcode\tread'
        self.assertEqual(read_names('\n'.join([row, row]), 'names.tsv'), {'code': 'installer::0x107290'})

    def test_two_addresses(self):
        with self.assertRaises(SystemExit):
            read_names('0x100\tfunction\tf\tread\n0x200\tfunction\tf\tread', 'names.tsv')


class NamedAddresses(unittest.TestCase):
    def names_file(self, text):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        path = pathlib.Path(directory.name) / 'names.tsv'
        path.write_text(text)
        return path

    def test_integers_by_name(self):
        path = self.names_file('0x100\tfunction\tf\tread\n0x2a\tfunction\tg\tread')
        self.assertEqual(named_addresses(path, ['g', 'f']), {'g': 0x2A, 'f': 0x100})

    def test_missing_name(self):
        with self.assertRaises(SystemExit):
            named_addresses(self.names_file('0x100\tfunction\tf\tread'), ['f', 'g'])


class Fill(unittest.TestCase):
    def test_fills_and_reports_drift(self):
        text, drifted, faults = fill(document(OPEN, CLOSE), IMAGES)
        self.assertEqual(text, document(OPEN, *FILLED, CLOSE))
        self.assertEqual((drifted, faults), ([3], []))

    def test_filled_is_unchanged(self):
        self.assertEqual(fill(document(OPEN, *FILLED, CLOSE), IMAGES), (document(OPEN, *FILLED, CLOSE), [], []))

    def test_keeps_hand_column(self):
        old = ['| Name | Model 1 | Operation |', '| ---- | ------- | --------- |',
               '| `installer_start` | `0x1` | start |', '| `float_add` | `0x9` | D0 + D1 |']
        text, _, faults = fill(document(OPEN, *old, CLOSE), IMAGES)
        self.assertEqual(text, document(OPEN, HEADING[:-1] + '| Operation |', RULE[:-1] + '| --------- |',
                                        FILLED[2] + ' D0 + D1 |', FILLED[3] + ' start |', CLOSE))
        self.assertEqual(faults, [])

    def test_indent_kept(self):
        text, _, _ = fill(document('  ' + OPEN, '  ' + CLOSE), IMAGES)
        self.assertEqual(text, document('  ' + OPEN, *['  ' + line for line in FILLED], '  ' + CLOSE))

    def test_unknown_name(self):
        _, _, faults = fill(document('<!-- address_tables.py float_add nowhere -->', CLOSE), IMAGES)
        self.assertEqual(faults, [(3, 'in no image\'s names file: nowhere')])

    def test_name_twice(self):
        _, _, faults = fill(document('<!-- address_tables.py float_add float_add -->', CLOSE), IMAGES)
        self.assertEqual(faults, [(3, 'names given twice: float_add')])

    def test_unterminated(self):
        _, _, faults = fill(document(OPEN, *FILLED), IMAGES)
        self.assertEqual([line for line, _ in faults], [3])

    def test_unterminated_before_another(self):
        _, _, faults = fill(document(OPEN, OPEN, CLOSE), IMAGES)
        self.assertEqual([line for line, _ in faults], [3])

    def test_end_alone(self):
        _, _, faults = fill(document(CLOSE), IMAGES)
        self.assertEqual([line for line, _ in faults], [3])


if __name__ == '__main__':
    unittest.main()
