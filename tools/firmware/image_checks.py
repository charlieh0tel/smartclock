"""Checks the table of which images each of the firmware's checks runs
for against third_party/firmware/Makefile, or with --write rewrites it
in place.

    python3 -I tools/firmware/image_checks.py [--write]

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
"""

import argparse
import dataclasses
import importlib.util
import os
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
FIRMWARE = ROOT / 'third_party/firmware'
SCRIPT = 'tools/firmware/image_checks.py'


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


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--write', action='store_true', help='rewrite the table in the documents')
    arguments = parser.parse_args()
    variables = makefile_variables(wanted(CHECKS))
    covered, faults = coverage(CHECKS, variables, sharing_images)
    if faults:
        sys.exit('\n'.join('%s: %s' % (SCRIPT, fault) for fault in faults))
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
