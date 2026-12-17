# /// script
# requires-python = ">=3.11"
# dependencies = ["pyyaml==6.0.3"]
# ///
"""Tests of image_checks.py's reading of the firmware Makefile's
variables, of a workflow and its table, on variables, workflows and
documents written here, and of its make query and workflow read on the
repository's own.

    uv run -q tools/firmware/test_image_checks.py
"""

import json
import unittest

import yaml

from image_checks import WORKFLOW as WORKFLOW_PATH
from image_checks import (ABSENT, CHECKS, EVERY, GROUPS, IMAGES, ONCE_TARGETS, ROOT, SHARING, YES, Check, WorkflowError,
                          coverage, fill, makefile_variables, prerequisites, read_variables, run_make, table, unrun,
                          wanted, workflow_runs)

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

    def test_workflow_runs(self):
        runs = workflow_runs(yaml.safe_load((ROOT / WORKFLOW_PATH).read_text()), run_make)
        self.assertIn('check-types', runs)


WORKFLOW = """
name: firmware
jobs:
  plan:
    outputs:
      images: ${{ steps.images.outputs.images }}
    steps:
      - id: images
        run: echo "images=$(make -s reported-images)" >> "$GITHUB_OUTPUT"
  checks:
    env: &checks-env
      IMAGE: z3805a-3543b  # the image the checks run for
    steps:
      - &checkout
        uses: actions/checkout@v7
      - run: make check-types
      - run: make check-types IMAGE=58503a-3704
      - run: make -j"$(nproc)" check-link IMAGE=
      - run: node --version && make check-image-diff
      - run: make -f tools/fpga/Makefile check-decompiled
  more:
    env: *checks-env
    steps:
      - *checkout
  report:
    strategy:
      matrix:
        image: ${{ fromJSON(needs.plan.outputs.images) }}
    steps:
      - env:
          IMAGE: ${{ matrix.image }}
        run: >-
          make report-decompiled
          IMAGE="$IMAGE"
"""
MATRIX = [FIRST, SECOND]


def reported_images(arguments):
    assert arguments == ['-s', 'reported-images'], arguments
    return json.dumps(MATRIX)


class Workflow(unittest.TestCase):
    def test_runs(self):
        runs = workflow_runs(yaml.safe_load(WORKFLOW), reported_images)
        self.assertEqual(runs, {'check-types': {FIRST, SECOND}, 'check-link': EVERY, 'check-image-diff': {FIRST},
                                'report-decompiled': {FIRST, SECOND}})

    def test_matrix_not_from_make(self):
        text = WORKFLOW.replace('$(make -s reported-images)', '[]')
        with self.assertRaises(WorkflowError):
            workflow_runs(yaml.safe_load(text), reported_images)

    def test_prerequisites(self):
        self.assertEqual(prerequisites('# a comment\nIMAGES := a b\ncheck-image-diff: check-seed-names\n'
                                       'check-report-figures:\n\tpython3 x.py\n'),
                         {'check-image-diff': {'check-seed-names'}, 'check-report-figures': set()})


class Unrun(unittest.TestCase):
    CHECKS = (Check('check-types', 'layouts'), Check('check-link', 'link'),
              Check('check-seed-names', 'names', 'SEEDED_IMAGES'), Check('check-libc', 'libc', 'LIBC_IMAGE'))
    COVERED = [{FIRST, SECOND}, {FIRST, SECOND}, {SECOND}, {FIRST}]
    RULES = {'check-image-diff': {'check-seed-names'}}
    VARIABLES = {**VARIABLES, 'RUN_BY_check-report-figures': ['report-decompiled']}
    FIGURES = (Check('check-report-figures', 'figures', 'FIGURED_IMAGES'),)

    def test_all_run(self):
        runs = workflow_runs(yaml.safe_load(WORKFLOW), reported_images)
        self.assertEqual(unrun(self.CHECKS, self.COVERED, runs, self.RULES, self.VARIABLES), [('check-libc', FIRST)])

    def test_image_step_missing(self):
        text = WORKFLOW.replace('      - run: make check-types IMAGE=58503a-3704\n', '')
        runs = workflow_runs(yaml.safe_load(text), reported_images)
        self.assertEqual(unrun(self.CHECKS[:1], self.COVERED[:1], runs, self.RULES, self.VARIABLES),
                         [('check-types', SECOND)])

    def test_prerequisite_missing(self):
        text = WORKFLOW.replace('node --version && make check-image-diff', 'make check-common')
        runs = workflow_runs(yaml.safe_load(text), reported_images)
        self.assertEqual(unrun(self.CHECKS[2:3], self.COVERED[2:3], runs, self.RULES, self.VARIABLES),
                         [('check-seed-names', SECOND)])

    def test_run_by_image_target(self):
        runs = workflow_runs(yaml.safe_load(WORKFLOW), reported_images)
        self.assertEqual(unrun(self.FIGURES, [{FIRST, SECOND}], runs, self.RULES, self.VARIABLES), [])

    def test_run_by_image_step_missing(self):
        runs = workflow_runs(yaml.safe_load(WORKFLOW), lambda arguments: json.dumps([FIRST]))
        self.assertEqual(unrun(self.FIGURES, [{FIRST, SECOND}], runs, self.RULES, self.VARIABLES),
                         [('check-report-figures', SECOND)])

    def test_run_by_none(self):
        runs = workflow_runs(yaml.safe_load(WORKFLOW), reported_images)
        self.assertEqual(unrun(self.FIGURES, [{FIRST}], runs, self.RULES, VARIABLES), [('check-report-figures', FIRST)])

    def test_run_by_not_an_image_target(self):
        variables = {**VARIABLES, 'RUN_BY_check-libc': ['check-common']}
        _, faults = coverage((Check('check-libc', 'libc', 'LIBC_IMAGE'),), variables, no_sharing)
        self.assertEqual(len(faults), 1)


if __name__ == '__main__':
    unittest.main()
