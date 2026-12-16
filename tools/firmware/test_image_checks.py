"""Tests of image_checks.py's reading of the firmware Makefile's
variables and its table, on variables and documents written here, and
of its make query on the Makefile itself.

    python3 tools/firmware/test_image_checks.py
"""

import unittest

from image_checks import (ABSENT, CHECKS, GROUPS, IMAGES, ONCE_TARGETS, SHARING, YES, Check, coverage, fill,
                          makefile_variables, read_variables, table, wanted)

FIRST, SECOND = 'z3805a-3543b', '58503a-3704'
VARIABLES = {
    IMAGES: [FIRST, SECOND],
    ONCE_TARGETS: ['check-libc', 'check-common'],
    'NAMED_TARGETS': ['check-types'],
    'EXPORTED_TARGETS': ['check-decompiled'],
    'REPORTED_TARGETS': ['check-link'],
    'EXPORTED_IMAGES': [SECOND],
    'REPORTED_IMAGES': [FIRST],
    'LIBC_IMAGE': [FIRST],
}
OPEN = '<!-- image_checks.py -->'
CLOSE = '<!-- end image_checks.py -->'
BODY = ['| Check | Holds |', '| ----- | ----- |']


def no_sharing():
    return []


def document(*lines):
    return '\n'.join(['Before.', '', *lines, '', 'After.'])


class ReadVariables(unittest.TestCase):
    def test_words_by_name(self):
        self.assertEqual(read_variables('IMAGES\ta b\nLIBC_IMAGE\ta\nUNFINISHED_IMAGES\t\n'),
                         {'IMAGES': ['a', 'b'], 'LIBC_IMAGE': ['a'], 'UNFINISHED_IMAGES': []})

    def test_wanted_once(self):
        names = wanted(CHECKS)
        self.assertEqual(len(names), len(set(names)))
        self.assertTrue({IMAGES, ONCE_TARGETS, *GROUPS, *GROUPS.values()} <= set(names))


class Coverage(unittest.TestCase):
    def test_groups_variables_and_sharing(self):
        checks = (Check('check-types', 'layouts'), Check('check-decompiled', 'bytes'),
                  Check('check-link', 'link'), Check('check-libc', 'libc', 'LIBC_IMAGE'),
                  Check('check-common', 'shared', SHARING))
        covered, faults = coverage(checks, VARIABLES, lambda: [SECOND])
        self.assertEqual(covered, [{FIRST, SECOND}, {SECOND}, {FIRST}, {FIRST}, {SECOND}])
        self.assertEqual(faults, [])

    def test_in_no_group(self):
        _, faults = coverage((Check('check-gone', 'x'),), VARIABLES, no_sharing)
        self.assertEqual(len(faults), 1)

    def test_not_run_once(self):
        _, faults = coverage((Check('check-gone', 'x', 'LIBC_IMAGE'),), VARIABLES, no_sharing)
        self.assertEqual(len(faults), 1)

    def test_unknown_image(self):
        _, faults = coverage((Check('check-common', 'x', SHARING),), VARIABLES, lambda: ['z9999a-1'])
        self.assertEqual(len(faults), 1)


class Table(unittest.TestCase):
    def test_rows_and_columns(self):
        lines = table((Check('check-libc', 'libc'),), [{FIRST}], [SECOND, FIRST])
        self.assertEqual(lines, ['| Check | Holds | 58503A 3704 | Z3805A 3543B |',
                                 '| ----- | ----- | ----------- | ------------ |',
                                 '| `check-libc` | libc | %s | %s |' % (ABSENT, YES)])


class Fill(unittest.TestCase):
    def test_fills_and_reports_drift(self):
        self.assertEqual(fill(document(OPEN, CLOSE), BODY), (document(OPEN, *BODY, CLOSE), [3], 1, []))

    def test_filled_is_unchanged(self):
        self.assertEqual(fill(document(OPEN, *BODY, CLOSE), BODY), (document(OPEN, *BODY, CLOSE), [], 1, []))

    def test_none(self):
        self.assertEqual(fill(document('text'), BODY), (document('text'), [], 0, []))

    def test_unterminated(self):
        _, _, _, faults = fill(document(OPEN, *BODY), BODY)
        self.assertEqual([line for line, _ in faults], [3])

    def test_end_alone(self):
        _, _, _, faults = fill(document(CLOSE), BODY)
        self.assertEqual([line for line, _ in faults], [3])


class Makefile(unittest.TestCase):
    def test_every_row_resolves(self):
        variables = makefile_variables(wanted(CHECKS))
        _, faults = coverage(CHECKS, variables, no_sharing)
        self.assertEqual(faults, [])
        self.assertTrue(variables[IMAGES])


if __name__ == '__main__':
    unittest.main()
