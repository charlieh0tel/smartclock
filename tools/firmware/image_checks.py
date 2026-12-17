# /// script
# requires-python = ">=3.11"
# dependencies = ["pyyaml==6.0.3"]
# ///
"""Checks the table of which images each of the firmware's checks runs
for against third_party/firmware/Makefile, or with --write rewrites it
in place.

    uv run -q tools/firmware/image_checks.py [--write]

The table sits between the markers

    <!-- image_checks.py -->
    <!-- end image_checks.py -->

in docs/firmware/rewrite.md, "The checks in CI", or wherever they are
in the documents (tools/documents.py): a row for each of CHECKS, in its
order, the target and what it holds, and a column for each image with a
names file, the Makefile's IMAGES, in name order, each cell YES where
the target runs for the image and ABSENT where it does not.  It states
coverage alone.  Which images a target runs for is the Makefile's, make
evaluating it: a target of an image's, without IMAGE, its group's
images (GROUPS); a target run once, the images the variable its row
names gives; and check-common, run once for every image whose export
includes common/, common_check.py's sharing images.  Exits nonzero on
drift, on a target the Makefile does not run, on an image not among
IMAGES, on a marker without its other half and on no table at all.

And exits nonzero where .github/workflows/firmware.yml does not run a
check for an image the table marks: a target of an image's must run
for each of its images, from a step without IMAGE, or with IMAGE
empty, which runs the Makefile's list, or from a step for each image,
IMAGE named on its command line, in its job's or its own env, or
taken from its job's matrix, whose list a make command of another job
gives; a target run once must run in a step, or be a prerequisite of
one's, the Makefile's database says which, or, for an image, run in a
step running the target of an image's its RUN_BY variable names, whose
make -n for each image must print every command make -n of the check
prints naming the image.
"""

import argparse
import dataclasses
import importlib.util
import json
import os
import pathlib
import re
import shlex
import subprocess
import sys

import yaml

ROOT = pathlib.Path(__file__).resolve().parents[2]
FIRMWARE = ROOT / 'third_party/firmware'
SCRIPT = 'tools/firmware/image_checks.py'
WORKFLOW = '.github/workflows/firmware.yml'


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


documents = load('documents', ROOT / 'tools/documents.py')
chip_selects = load('chip_selects', ROOT / 'tools/firmware/chip_selects.py')

OPEN = re.compile(r'^<!-- image_checks\.py -->$')
CLOSE = re.compile(r'^<!-- end image_checks\.py -->$')

CHECK_HEADING = 'Check'
HOLDS_HEADING = 'Holds'
YES = 'yes'
ABSENT = '--'

# The Makefile's variables of every image and of the targets run once.
IMAGES = 'IMAGES'
ONCE_TARGETS = 'TARGETS'
# Each group of the Makefile's targets of an image's, by the variable
# listing them, and the variable of the images the group runs for
# without IMAGE.
GROUPS = {
    'NAMED_TARGETS': 'IMAGES',
    'EXPORTED_TARGETS': 'EXPORTED_IMAGES',
    'REPORTED_TARGETS': 'REPORTED_IMAGES',
}
# The make variable the rule printing the variables reads, and the rule.
PRINT_TARGET = 'image-checks-variables'
PRINT_LIST = 'IMAGE_CHECKS_VARIABLES'
PRINT_RULE = ('%s: ; @$(foreach variable,$(%s),printf "%%s\\t%%s\\n" "$(variable)" "$($(variable))";)'
              % (PRINT_TARGET, PRINT_LIST))
# The parent make's variables, which would reach the make run here
# without its jobserver.
MAKE_ENVIRONMENT = {'MAKEFLAGS', 'MFLAGS', 'MAKELEVEL', 'MAKEOVERRIDES'}

# The variable naming the image a target of an image's runs for.
IMAGE = 'IMAGE'
# The prefix of the variable naming, for a check run once, the target
# of an image's whose recipe runs the check for its image too.
RUN_BY = 'RUN_BY_'
# make -n's printed line continued on the next.
CONTINUATION = re.compile(r'\\\n')
# A workflow's run commands' separators, and a make command's options
# naming another Makefile or folder, whose steps are not the firmware's.
COMMAND_SEPARATORS = re.compile(r'&&|\|\||;')
OTHER_MAKEFILE_OPTIONS = {'-f', '-C', '--file', '--directory'}
# A make command's reference to IMAGE in its environment.
IMAGE_REFERENCE = re.compile(r'^\$\{?%s\}?$' % IMAGE)
# An image's name, a workflow's matrix key, a job's matrix list from
# another job's output, a job output from a step's, and a run's output
# KEY given by a make command.
IMAGE_NAME = re.compile(r'^[\w.-]+$')
MATRIX_VALUE = re.compile(r'^\$\{\{ *matrix\.([\w-]+) *\}\}$')
NEEDS_OUTPUT = re.compile(r'^\$\{\{ *fromJSON\(needs\.([\w-]+)\.outputs\.([\w-]+)\) *\}\}$')
STEP_OUTPUT = re.compile(r'^\$\{\{ *steps\.([\w-]+)\.outputs\.([\w-]+) *\}\}$')
MAKE_OUTPUT = r'\b%s=\$\((make [^()]*)\)'
# A rule's line in make's database: a target, its prerequisites.
RULE = re.compile(r'^([^#\s:=][^:=]*?):(?![:=])[ \t]*([^=]*)$')
# make -q's exit statuses for a database printed: targets up to date or
# not.
DATABASE_STATUSES = {0, 1}
# Every image of a list, a step running the Makefile's own.
EVERY = 'every'

# How a row's images are found: the target's group's, a variable's, or
# common_check.py's sharing images.
GROUP = 'group'
SHARING = 'sharing'


@dataclasses.dataclass(frozen=True)
class Check:
    """A row: the make target, what it holds, and where its images come
    from: GROUP, SHARING or the name of the Makefile's variable listing
    them."""
    target: str
    holds: str
    images: str = GROUP


CHECKS = (
    Check('check-types', "its records' layouts"),
    Check('check-decompiled', "its export compiles to the image's bytes"),
    Check('check-alone', 'each hand-written file compiles alone'),
    Check('check-scpi-tree', "the SCPI trees as C are the image's"),
    Check('check-magic-numbers', "its C's magic numbers"),
    Check('check-rom-pointers', "its C's ROM pointers"),
    Check('check-link', 'it links from hand-written C and assembly'),
    Check('report-decompiled', 'each function agrees on the CPU'),
    Check('check-report-figures', "the documents' figures of it", 'FIGURED_IMAGES'),
    Check('check-image-diff', 'its diffs against its bases', 'DIFFED_IMAGES'),
    Check('check-seed-names', 'its names seeded from its base', 'SEEDED_IMAGES'),
    Check('check-comment-addresses', "the addresses its C's comments cite", 'COMMENT_ADDRESS_IMAGES'),
    Check('check-common', 'its C shared in `common/`', SHARING),
    Check('check-module-figures', "`modules.md`'s figures", 'DOCUMENTED_IMAGE'),
    Check('check-libc', 'C library routines against C', 'LIBC_IMAGE'),
)


def wanted(checks):
    """The Makefile's variables the rows need, each once."""
    names = [IMAGES, ONCE_TARGETS, *GROUPS, *GROUPS.values()]
    names += [check.images for check in checks if check.images not in (GROUP, SHARING)]
    names += [RUN_BY + check.target for check in checks if check.images != GROUP]
    return list(dict.fromkeys(names))


def read_variables(text):
    """The variables make printed, a line each: a name, a tab and its
    words."""
    return {name: words.split() for name, _, words in (line.partition('\t') for line in text.splitlines())}


def makefile_variables(names):
    """The firmware Makefile's variables, by name, as make evaluates them
    without IMAGE."""
    environment = {key: value for key, value in os.environ.items() if key not in MAKE_ENVIRONMENT}
    run = subprocess.run(['make', '-s', '--no-print-directory', '-C', FIRMWARE, 'IMAGE=', '--eval', PRINT_RULE,
                          PRINT_TARGET, '%s=%s' % (PRINT_LIST, ' '.join(names))],
                         capture_output=True, text=True, env=environment)
    if run.returncode:
        sys.exit('%s: make failed:\n%s' % (SCRIPT, run.stderr))
    return read_variables(run.stdout)


def sharing_images():
    return load('common_check', ROOT / 'tools/firmware/common_check.py').sharing_images()


def coverage(checks, variables, sharing):
    """Each check's images, in the checks' order, from the Makefile's
    variables and sharing, a function giving common_check.py's sharing
    images; and what is wrong."""
    images = set(variables[IMAGES])
    covered, faults = [], []
    for check in checks:
        if check.images == GROUP:
            groups = [group for group in GROUPS if check.target in variables[group]]
            if len(groups) != 1:
                faults.append('%s: in %d of %s, not one' % (check.target, len(groups), ', '.join(GROUPS)))
            found = variables[GROUPS[groups[0]]] if len(groups) == 1 else []
        else:
            if check.target not in variables[ONCE_TARGETS]:
                faults.append('%s: not among the Makefile\'s %s' % (check.target, ONCE_TARGETS))
            run_by = variables.get(RUN_BY + check.target, [])
            if run_by and (len(run_by) != 1 or not any(run_by[0] in variables[group] for group in GROUPS)):
                faults.append('%s%s: not one target of an image\'s: %s'
                              % (RUN_BY, check.target, ' '.join(run_by)))
            found = sharing() if check.images == SHARING else variables[check.images]
        unknown = sorted(set(found) - images)
        if unknown:
            faults.append('%s: images not among %s: %s' % (check.target, IMAGES, ', '.join(unknown)))
        covered.append(set(found))
    return covered, faults


def table(checks, covered, images):
    """The table's lines: a row a check, a column an image."""
    heading = [CHECK_HEADING, HOLDS_HEADING] + [chip_selects.image_title(image) for image in images]
    lines = ['| ' + ' | '.join(heading) + ' |', '| ' + ' | '.join('-' * len(title) for title in heading) + ' |']
    for check, found in zip(checks, covered):
        row = ['`%s`' % check.target, check.holds] + [YES if image in found else ABSENT for image in images]
        lines.append('| ' + ' | '.join(row) + ' |')
    return lines


def fill(text, body):
    """text with each table between its markers made body; the lines of
    the tables that changed, the tables' count, and what is wrong, each
    with its line."""
    lines = text.split('\n')
    out, drifted, faults = [], [], []
    tables = 0
    at = 0
    while at < len(lines):
        line = lines[at]
        if CLOSE.match(line):
            faults.append((at + 1, 'an end marker with no marker before it'))
        if not OPEN.match(line):
            out.append(line)
            at += 1
            continue
        end = next((later for later in range(at + 1, len(lines))
                    if OPEN.match(lines[later]) or CLOSE.match(lines[later])), None)
        if end is None or not CLOSE.match(lines[end]):
            faults.append((at + 1, 'no end marker before the next marker or the end'))
            out.append(line)
            at += 1
            continue
        tables += 1
        if body != lines[at + 1:end]:
            drifted.append(at + 1)
        out += [line, *body, lines[end]]
        at = end + 1
    return '\n'.join(out), drifted, tables, faults


class WorkflowError(Exception):
    """A step of the workflow whose images are not read."""


def make_environment():
    return {key: value for key, value in os.environ.items() if key not in MAKE_ENVIRONMENT}


def run_make(arguments):
    """The output of make with arguments, run at the repository's root."""
    run = subprocess.run(['make', *arguments], cwd=ROOT, capture_output=True, text=True, env=make_environment())
    if run.returncode:
        sys.exit('%s: make %s failed:\n%s' % (SCRIPT, ' '.join(arguments), run.stderr))
    return run.stdout


def prerequisites(database):
    """Each target's prerequisites, by target, from make's database."""
    rules = {}
    for line in database.splitlines():
        match = RULE.match(line)
        if match:
            rules.setdefault(match.group(1), set()).update(match.group(2).split())
    return rules


def makefile_prerequisites():
    run = subprocess.run(['make', '-pq', '-C', FIRMWARE, '%s=' % IMAGE], capture_output=True, text=True,
                         env=make_environment())
    if run.returncode not in DATABASE_STATUSES:
        sys.exit('%s: make -pq failed:\n%s' % (SCRIPT, run.stderr))
    return prerequisites(run.stdout)


def dry_run(arguments):
    """What the firmware Makefile's recipes for arguments would run,
    printed by make -n."""
    return run_make(['-n', '-s', '--no-print-directory', '-C', str(FIRMWARE), *arguments])


def shell_commands(output):
    """make -n's output as commands, each split at the shell's
    separators, its whitespace collapsed."""
    return [' '.join(command.split()) for line in CONTINUATION.sub(' ', output).splitlines()
            for command in COMMAND_SEPARATORS.split(line) if command.strip()]


def naming(commands, image):
    """The commands naming image as a word of its own."""
    pattern = re.compile(r'(?<![\w.-])%s(?![\w.-])' % re.escape(image))
    return [command for command in commands if pattern.search(command)]


def run_by_unheld(check_output, by_outputs):
    """What a RUN_BY variable's target does not run of its check, for
    each image of by_outputs, its target's make -n output by image: the
    image and each command of check_output naming it that its output
    lacks, or None where check_output names none."""
    commands = shell_commands(check_output)
    unheld = []
    for image, output in by_outputs.items():
        wanted_commands = naming(commands, image)
        held = set(shell_commands(output))
        unheld += [(image, command) for command in wanted_commands if command not in held]
        if not wanted_commands:
            unheld.append((image, None))
    return unheld


def make_commands(run):
    """The make commands of a step's run, each its options, targets and
    variables; none naming another Makefile or folder."""
    for command in COMMAND_SEPARATORS.split(run):
        words = shlex.split(command)
        if not words or words[0] != 'make' or OTHER_MAKEFILE_OPTIONS & set(words):
            continue
        assignments = dict(word.split('=', 1) for word in words[1:] if '=' in word and not word.startswith('-'))
        targets = [word for word in words[1:] if '=' not in word and not word.startswith('-')]
        yield targets, assignments


def matrix_images(key, job, jobs, make):
    """The images of a job's matrix key, from the make command that gives
    the job output it reads."""
    source = ((job.get('strategy') or {}).get('matrix') or {}).get(key, '')
    needs = NEEDS_OUTPUT.match(source)
    if not needs:
        raise WorkflowError('matrix %s: not another job\'s output: %s' % (key, source))
    other = jobs.get(needs.group(1)) or {}
    output = STEP_OUTPUT.match((other.get('outputs') or {}).get(needs.group(2), ''))
    if not output:
        raise WorkflowError('job %s output %s: not a step\'s' % (needs.group(1), needs.group(2)))
    steps = [step for step in other.get('steps') or [] if isinstance(step, dict) and step.get('id') == output.group(1)]
    found = [re.search(MAKE_OUTPUT % re.escape(output.group(2)), step.get('run') or '') for step in steps]
    found = [match for match in found if match]
    if len(found) != 1:
        raise WorkflowError('job %s step %s: no one make command giving %s'
                        % (needs.group(1), output.group(1), output.group(2)))
    return set(json.loads(make(shlex.split(found[0].group(1))[1:])))


def step_images(value, job, jobs, make):
    """The images an IMAGE value of a step runs for: EVERY where empty."""
    if not value:
        return EVERY
    matrix = MATRIX_VALUE.match(value)
    if matrix:
        return matrix_images(matrix.group(1), job, jobs, make)
    if not IMAGE_NAME.match(value):
        raise WorkflowError('%s=%s: not an image, empty or a matrix value' % (IMAGE, value))
    return {value}


def merge(held, images):
    """Two sets of images run, either EVERY, as one."""
    return EVERY if EVERY in (held, images) else held | images


def workflow_runs(workflow, make):
    """The targets the workflow's steps run, each with the images it runs
    for, EVERY where a step runs the Makefile's list."""
    jobs = (workflow or {}).get('jobs') or {}
    runs = {}
    for job in jobs.values():
        job_environment = job.get('env') or {}
        for step in job.get('steps') or []:
            if not isinstance(step, dict) or not step.get('run'):
                continue
            environment = {**job_environment, **(step.get('env') or {})}
            for targets, assignments in make_commands(step['run']):
                image = assignments.get(IMAGE, environment.get(IMAGE, ''))
                if IMAGE_REFERENCE.match(image):
                    image = environment.get(IMAGE, '')
                images = step_images(image, job, jobs, make)
                for target in targets:
                    runs[target] = merge(runs.get(target, set()), images)
    return runs


def unrun(checks, covered, runs, rules, variables):
    """Each image a check holds that the workflow does not run it for,
    as (target, image): a check run once is run by a step running it or
    a target it is a prerequisite of, or for an image by a step running
    the target its RUN_BY variable names for the image."""
    reached, pending = set(), [target for target in runs]
    while pending:
        target = pending.pop()
        if target not in reached:
            reached.add(target)
            pending += rules.get(target, ())
    missing = []
    for check, images in zip(checks, covered):
        if check.images == GROUP:
            held = runs.get(check.target, set())
        elif check.target in reached:
            held = EVERY
        else:
            held = set()
            for target in variables.get(RUN_BY + check.target, []):
                held = merge(held, runs.get(target, set()))
        left = set() if held == EVERY else images - held
        missing += [(check.target, image) for image in sorted(left)]
    return missing


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--write', action='store_true', help='rewrite the table in the documents')
    arguments = parser.parse_args()
    variables = makefile_variables(wanted(CHECKS))
    covered, faults = coverage(CHECKS, variables, sharing_images)
    if faults:
        sys.exit('\n'.join('%s: %s' % (SCRIPT, fault) for fault in faults))
    try:
        runs = workflow_runs(yaml.safe_load((ROOT / WORKFLOW).read_text()), run_make)
    except WorkflowError as error:
        sys.exit('%s: %s: %s' % (SCRIPT, WORKFLOW, error))
    faults += ['%s: no step runs %s for %s' % (WORKFLOW, target, image)
               for target, image in unrun(CHECKS, covered, runs, makefile_prerequisites(), variables)]
    for check, images in zip(CHECKS, covered):
        for by in variables.get(RUN_BY + check.target, []):
            check_output = dry_run(['%s=' % IMAGE, check.target])
            outputs = {image: dry_run(['%s=%s' % (IMAGE, image), by]) for image in sorted(images)}
            faults += ['%s%s: make -n %s %s=%s %s' % (RUN_BY, check.target, by, IMAGE, image,
                                                     'lacks: %s' % command if command else
                                                     'checked against nothing: make -n %s names no command for it'
                                                     % check.target)
                       for image, command in run_by_unheld(check_output, outputs)]
    body = table(CHECKS, covered, sorted(variables[IMAGES]))
    texts = documents.Documents()
    drifted, tables = [], 0
    for path, text in list(texts.texts.items()):
        new, changed, found, wrong = fill(text, body)
        place = documents.relative(path)
        drifted += ['%s:%d' % (place, line) for line in changed]
        faults += ['%s:%d: %s' % (place, line, why) for line, why in wrong]
        tables += found
        texts.set(path, new)
    if not tables:
        faults.append('%s: no document holds the table' % SCRIPT)
    if faults:
        sys.exit('\n'.join(faults))
    if arguments.write:
        texts.write()
        return 0
    if drifted:
        print('%s: not what the firmware Makefile gives: %s; make image-checks rewrites it'
              % (SCRIPT, ', '.join(drifted)))
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main())
