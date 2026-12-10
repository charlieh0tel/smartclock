"""Tests of base_figures.py's table rows, on image_diff.py rows written
here, and of its TABLES against the diffs in the repository.

    python3 tools/firmware/test_base_figures.py
"""

import unittest

from base_figures import BYTES_PER_KB, DIFF, TABLES, seed_names, size_text, table_row

SIMILAR = '%.3f' % seed_names.THRESHOLD
UNLIKE = '%.3f' % (seed_names.THRESHOLD / 2)


def row(status: str, address: str, size: int, region: str = 'primary', similarity: str = '',
        kind: str = 'function') -> dict:
    """A row of image_diff.py's TSV as diff_figures.read_rows gives it."""
    return {'region': region, 'kind': kind, 'status': status, 'similarity': similarity,
            'other_address': address, 'other_size': str(size)}


class TableRow(unittest.TestCase):
    def test_classes_and_shares(self):
        rows = [row('identical', '0x100', BYTES_PER_KB), row('relocated', '0x200', BYTES_PER_KB),
                row('changed', '0x300', BYTES_PER_KB, similarity=SIMILAR),
                row('changed', '0x400', BYTES_PER_KB, similarity=UNLIKE), row('new', '0x500', 4 * BYTES_PER_KB)]
        self.assertEqual(table_row('Base 1', 'primary', rows),
                         '| Base 1, primary | 5 | 1 | 1 | 1 | 1 | 1 (4 KB) | 0 | 40.0 %, 25.0 % of bytes '
                         '| 60.0 %, 37.5 % |')

    def test_missing_counted_apart(self):
        rows = [row('identical', '0x100', BYTES_PER_KB), row('missing', '', 0), row('missing', '', 0),
                row('missing', '', 0, kind='piece'), row('missing', '', 0, region='installer'),
                row('identical', '0x200', BYTES_PER_KB, kind='piece'),
                row('identical', '0x300', BYTES_PER_KB, region='installer')]
        self.assertEqual(table_row('Base 1', 'primary', rows),
                         '| Base 1, primary | 1 | 1 | 0 | 0 | 0 | 0 (0 B) | 2 | 100.0 %, 100.0 % of bytes '
                         '| 100.0 %, 100.0 % |')

    def test_matched_twice(self):
        rows = [row('identical', '0x100', BYTES_PER_KB), row('relocated', '0x100', BYTES_PER_KB)]
        with self.assertRaises(SystemExit):
            table_row('Base 1', 'primary', rows)


class SizeText(unittest.TestCase):
    def test_under_a_kb_in_bytes(self):
        self.assertEqual(size_text(BYTES_PER_KB - 1), '%d B' % (BYTES_PER_KB - 1))

    def test_a_kb_and_over_rounded(self):
        self.assertEqual(size_text(BYTES_PER_KB), '1 KB')
        self.assertEqual(size_text(3 * BYTES_PER_KB + 1), '3 KB')


class Tables(unittest.TestCase):
    def test_diffs_are_the_images(self):
        for image, diffs in TABLES.items():
            for name in diffs:
                with self.subTest(diff=name):
                    self.assertEqual(name.split('-vs-')[0], image)
                    self.assertIn(name.split('-vs-')[1], seed_names.IMAGE_NAMES)
                    self.assertTrue((DIFF / (name + '.tsv')).is_file())


if __name__ == '__main__':
    unittest.main()
