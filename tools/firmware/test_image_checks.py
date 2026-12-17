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
from image_checks import (ABSENT, CHECKS, EVERY, GROUPS, IMAGE, IMAGES, ONCE_TARGETS, ROOT, RUN_BY, SHARING, YES,
                          Check, WorkflowError, coverage, dry_run, fill, makefile_variables, prerequisites,
                          read_variables, run_by_unheld, run_make, table, unrun, wanted, workflow_runs)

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

    def test_run_by_held(self):
        variables = makefile_variables(wanted(CHECKS))
        covered, _ = coverage(CHECKS, variables, no_sharing)
        for check, images in zip(CHECKS, covered):
            for by in variables.get(RUN_BY + check.target, []):
                outputs = {image: dry_run(['%s=%s' % (IMAGE, image), by]) for image in images}
                self.assertEqual(run_by_unheld(dry_run(['%s=' % IMAGE, check.target]), outputs), [])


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


CHECK_OUTPUT = ('status=0; python3 figures.py --image %s work/%s/report.txt || status=1; '
                'python3 figures.py --image %s work/%s/report.txt || status=1; \\\nexit $status\n'
                % (FIRST, FIRST, SECOND, SECOND))


def by_output(image):
    """A target's make -n output for image: the figures' command
    continued on a second line."""
    return ('mkdir -p work/{0}\nfunction_check.py {0} | tee work/{0}/report.txt\n'
            'python3 figures.py --image {0} \\\n\twork/{0}/report.txt\n').format(image)


class RunByUnheld(unittest.TestCase):
    def test_held(self):
        self.assertEqual(run_by_unheld(CHECK_OUTPUT, {FIRST: by_output(FIRST), SECOND: by_output(SECOND)}), [])

    def test_command_missing(self):
        lacking = by_output(SECOND).replace('python3 figures.py', 'python3 other.py')
        self.assertEqual(run_by_unheld(CHECK_OUTPUT, {SECOND: lacking}),
                         [(SECOND, 'python3 figures.py --image %s work/%s/report.txt' % (SECOND, SECOND))])

    def test_another_image_command(self):
        self.assertEqual(len(run_by_unheld(CHECK_OUTPUT, {FIRST: by_output(SECOND)})), 1)

    def test_check_names_none(self):
        self.assertEqual(run_by_unheld(CHECK_OUTPUT, {'z3816a-4001': by_output('z3816a-4001')}),
                         [('z3816a-4001', None)])


if __name__ == '__main__':
    unittest.main()
