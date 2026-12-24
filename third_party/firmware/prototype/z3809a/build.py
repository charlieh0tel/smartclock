# /// script
# requires-python = ">=3.11"
# dependencies = ["capstone==5.0.9"]
# ///
"""Builds the Z3809A prototype's analysis: the ranges left out, the image
masked of them, its names seeded from the Z3801A 3543's, and its decompiled
C.

    uv run -q build.py --cli SMARTCLOCK_CLI --work WORK [--ghidra GHIDRA] [--relatives] [--check]

Everything after left_out.py reads the masked image, in a tree of links
under WORK laid out as the repository's, so that the production images'
tools, imported and not changed, find it as they find a production image:
image_diff.py and seed_names.py match and name, ghidra_export.py gives the
command that exports.  Writes analysis/ beside this script and, with
--ghidra, decompiled/, and with --relatives analysis/relatives.tsv, the
counts of image_diff.py's matches with every production image; with --check writes neither, and fails if analysis/
is not what a fresh run gives.  WORK must be outside the repository or in a
directory git ignores.
"""

import argparse
import collections
import pathlib
import re
import shutil
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / 'tools/firmware'))
import ghidra_export  # noqa: E402
import seed_names  # noqa: E402

FIRMWARE = ROOT / 'third_party/firmware'
IMAGE = FIRMWARE / 'images/z3809a-prototype/z3809a-ital_r_06.bin'
NAME = 'z3809a-ital_r_06'
BASE = 'z3801a-3543'
SECOND = 'z3805a-3543b'
# the installer's records and entry, the Z3801A 3543's: the first 64 KiB
# of the two images are the same bytes
RECORDS, ENTRY = '0xbbc', '0x10135c'
# the paths the status screen's handler is given at
STATUS_PATHS = {':SYSTem:STATus', ':SYSTem:STATus:LENGth', ':SYSTem:PRINt', ':SYSTem:PRINt:LENGth',
                ':TKN', ':TKN:LENGth'}
# the console word left_out.py leaves out, its row not kept
SKIPPED_WORD_ADDRESS = '0x1b20a'
# the same word's routine in the base, whose row is not kept either
SKIPPED_BASE_ADDRESS = '0x1b26c'
NAMES_HEADER = """\
# Names for the Z3809A prototype's image, ITAL_R_06, seeded from the
# Z3801A 3543's by the matches tools/firmware/image_diff.py finds between
# it and the image masked of what left-out.tsv lists.  build.py writes it,
# by tools/firmware/seed_names.py's rules, which the head of
# third_party/firmware/analysis/z3801a-3543/names.tsv gives, with the
# columns.  A carried row's note ends in how it was matched: identical and
# relocated are the same code; changed is the nearest, each reviewed beside
# the Z3801A's.  build.py's CORRECTIONS and DROPPED_FUNCTIONS are the
# pairings that review put right.  A note's addresses are the Z3801A's unless it
# says otherwise.  A row whose note says "row added by hand for the Z3809A
# prototype ITAL_R_06" is kept as it is.
#
"""
# image_diff.py's findings: new is the prototype's own
STATUSES = ('identical', 'relocated', 'changed', 'missing', 'new')
# the login name in a source's stamp, which no file here gives
STAMP_LOGIN = re.compile(r'(\d\d:\d\d:\d\d) \w+ (Exp)')
PAGE = 'docs/firmware/z3809a.md'
# image_diff.py's pairings that reading them corrects, base function's
# (region, address) to this image's address and why
CORRECTIONS = {
    ('primary', 0x11152): (0x11152, "%s: datetime_compare's calls (0x114d0, 0x114de), where the 3543's calls it; "
                                    "hms_to_seconds is the same code, before it, left out" % PAGE),
    ('primary', 0x15082): (0x15020, '%s: after kernel_reclaim_segment and before kernel_create_x, as in the 3543; '
                                    "0x15082 is another routine's end" % PAGE),
    ('primary', 0x31c2a): (0x31570, '%s: the first of the two, as in the 3543, whose descriptors name it' % PAGE),
    ('primary', 0x31c32): (0x31578, '%s: the second of the two, as in the 3543, whose descriptors name it' % PAGE),
}
# matches that are another routine's last instructions, or part of one:
# the function's own counterpart is left out, or not found
DROPPED_FUNCTIONS = {
    ('primary', 0x1111e): 0x11152,  # time_to_seconds, the same code
    ('primary', 0x42b44): 0x42acc,  # get_ffom's rts
    ('primary', 0x42b46): 0x42a8e,  # kenneth_predicted_get's rts
    ('primary', 0x4b3de): 0x47a4e,  # inside leap_second_begins
    ('primary', 0x45ba6): 0x4564a,  # time_zone_changed's rts
    ('primary', 0x45cc6): 0x458aa,  # holdover_waiting_reason's rts
    ('primary', 0x45cc8): 0x45906,  # input_capture_2_enable's rts
}
# GPS script steps placed by 8 bytes that are not in the scripts, or whose
# first word, a message's or a step's number, is another's in this image
DROPPED_LABELS = {'gps_step_Cj_set': 0x4c61c, 'gps_step_pps_check_0': 0x2f2b0, 'gps_step_Cf_set': 0x4f83c,
                  'gps_step_Cg_set_0': 0x4f8cc, 'gps_step_average_reset': 0x4f994}
# a structure's or an enum's definition, and where in the tree the header of them goes
RECORD = re.compile(r'^typedef (?:struct|enum __attribute__\(\(packed\)\)) (\w+) \{\n.*?^\} \1;', re.M | re.S)
INCLUDE = re.compile(r'^#include "(\.\./\.\./common/types/\w+\.h)"$', re.M)
TYPES = 'types/%s/types/smartclock.h' % NAME
TOOL_PYTHON = [sys.executable, '-I']


def link(target, path):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.unlink(missing_ok=True)
    path.symlink_to(target)


def run(words, output):
    with output.open('w') as out:
        subprocess.run([str(w) for w in words], stdout=out, check=True, cwd=ROOT)


def stage(tree, analysis):
    """The tree the production images' tools read, in place of the
    repository: links to its own files, and this image's."""
    for folder in ('tools', 'third_party/firmware/include', 'third_party/firmware/rewritten'):
        link(ROOT / folder, tree / folder)
    for image in (BASE, SECOND):
        link(FIRMWARE / 'images' / (image + '.bin'), tree / 'third_party/firmware/images' / (image + '.bin'))
        link(FIRMWARE / 'decompiled' / image, tree / 'third_party/firmware/decompiled' / image)
        link(FIRMWARE / 'analysis' / image, tree / 'third_party/firmware/analysis' / image)
    link(analysis, tree / 'third_party/firmware/analysis' / NAME)
    link(analysis / 'pforth.txt', tree / 'docs/firmware/pforth' / (NAME + '.txt'))


def types(tree):
    """The Z3801A 3543's smartclock.h with types/records.h's definitions in
    the place of its own, its layouts checked."""
    source = FIRMWARE / 'rewritten' / BASE / 'types/smartclock.h'
    # its includes put in, some of the definitions being in them
    header = INCLUDE.sub(lambda m: (source.parent / m.group(1)).read_text(), source.read_text())
    for record in RECORD.finditer((HERE / 'types/records.h').read_text()):
        old = [m for m in RECORD.finditer(header) if m.group(1) == record.group(1)]
        if len(old) != 1:
            sys.exit('build.py: %d definitions of %s in the base\'s header' % (len(old), record.group(1)))
        header = header[:old[0].start()] + record.group(0) + header[old[0].end():]
    path = tree / TYPES
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(header)
    subprocess.run(['m68k-linux-gnu-gcc', '-fsyntax-only', '-DSMARTCLOCK_H="%s"' % path,
                    HERE / 'types/check-layout.c'], check=True)


def tables(cli, analysis):
    """What the image's own tables give, by smartclock-cli."""
    run([cli, 'dump-scpi', '--handlers', IMAGE], analysis / 'handlers.txt')
    run([cli, 'dump-scpi', '--names', IMAGE], analysis / 'scpi-tree.tsv')
    run([cli, 'dump-scpi', '--names', '--installer', IMAGE], analysis / 'installer-scpi-tree.tsv')
    run([cli, 'dump-pforth', IMAGE], analysis / 'pforth.txt')


def mask(analysis, tree, work):
    """Runs left_out.py twice: masked of all the walk does not reach, then
    of what the first's matches leave as the loop's or the screen's."""
    masked = tree / 'third_party/firmware/images' / (NAME + '.bin')
    masked.parent.mkdir(parents=True, exist_ok=True)
    run([*TOOL_PYTHON, HERE / 'loop_only.py', BASE], analysis / 'loop-only.tsv')
    words = [sys.executable, HERE / 'left_out.py', '--handlers', analysis / 'handlers.txt',
             '--scpi-tree', analysis / 'scpi-tree.tsv', '--words', analysis / 'pforth.txt']
    run([*words, IMAGE, masked], work / 'left-out-first.tsv')
    # the files as committed: without the status screen's handlers, whose
    # names are not to be given its code
    kept = [line for line in (analysis / 'handlers.txt').read_text().splitlines(True)
            if line.split()[0] not in STATUS_PATHS]
    (work / 'handlers.txt').write_text(''.join(kept))
    base = FIRMWARE / 'analysis' / BASE
    matches = work / 'first-matches.tsv'
    run(diff_words(base, BASE, work, masked), matches)
    run([*words, '--loop-only', analysis / 'loop-only.tsv', '--matches', matches, IMAGE, masked],
        analysis / 'left-out.tsv')
    matches = work / 'matches.tsv'
    run(diff_words(base, BASE, work, masked), matches)
    (analysis / ('vs-%s.tsv' % BASE)).write_text(''.join(
        line for line in matches.read_text().splitlines(True) if line.split('\t')[4:5] != [SKIPPED_BASE_ADDRESS]))
    return masked


def diff_words(base, name, work, masked):
    return [*TOOL_PYTHON, ROOT / 'tools/firmware/image_diff.py',
            '--functions', FIRMWARE / 'decompiled' / name / (name + '.conventions.jsonl'),
            '--names', base / 'names.tsv', '--modules', base / 'modules.tsv',
            '--handlers', base / 'handlers.txt', work / 'handlers.txt',
            FIRMWARE / 'images' / (name + '.bin'), masked]


def relatives(analysis, tree, work):
    """How many functions of each production image the masked image has,
    by how image_diff.py matches them."""
    masked = tree / 'third_party/firmware/images' / (NAME + '.bin')
    rows = ['# base\t' + '\t'.join(STATUSES) + '\n']
    for folder in sorted((FIRMWARE / 'analysis').iterdir()):
        matches = work / ('relative-%s.tsv' % folder.name)
        run(diff_words(folder, folder.name, work, masked), matches)
        counts = collections.Counter(
            cells[2] for cells in (line.split('\t') for line in matches.read_text().splitlines())
            if cells[:2] == ['primary', 'function'])
        rows.append('\t'.join([folder.name, *(str(counts[status]) for status in STATUSES)]) + '\n')
    (analysis / 'relatives.tsv').write_text(''.join(rows))


def left_out(analysis):
    """The left out ranges, and the addresses inside them that kept code
    calls or names."""
    ranges, entries = [], []
    for line in (analysis / 'left-out.tsv').read_text().splitlines():
        start, end, why = line.split('\t')[:3]
        if start.startswith('#'):
            continue
        if end:
            ranges.append((int(start, 16), int(end, 16)))
        elif why == 'entry':
            entries.append(int(start, 16))
    return ranges, entries


def hand_rows(analysis, entries, mark):
    """The names the matches do not give: hand-names.tsv's, and one for
    each left out address kept code calls, whose note says, where the
    base's callers call one routine in its place, which."""
    counterparts = {}
    for line in (analysis / ('vs-%s.tsv' % BASE)).read_text().splitlines():
        cells = line.split('\t')
        if cells[0] == 'primary' and cells[3] == 'references':
            counterparts[int(cells[8], 16)] = cells[5]
    rows = [line for line in (HERE / 'hand-names.tsv').read_text().splitlines() if not line.startswith('#')]
    for address in entries:
        note = 'left out, its code not read'
        if address in counterparts:
            note += "; called where the Z3801A 3543 calls %s" % counterparts[address]
        rows.append('0x%x\tfunction\tleft_out_%x\tleft-out.tsv\t%s (%s)' % (address, address, note, mark))
    return rows


def seed(tree, analysis, work):
    """names.tsv and modules.tsv, by seed_names.py's rules and
    hand_rows."""
    seed_names.FIRMWARE = tree / 'third_party/firmware'
    seed_names.IMAGE_NAMES[NAME] = ('Z3809A prototype', 'ITAL_R_06')
    port = seed_names.Port(folder=NAME, base_folder=BASE, corrections=CORRECTIONS,
                           confirmed=frozenset(CORRECTIONS), dropped_functions=DROPPED_FUNCTIONS,
                           dropped=DROPPED_LABELS)
    ranges, entries = left_out(analysis)
    (analysis / 'names.tsv').write_text('\n'.join(hand_rows(analysis, entries, port.hand)) + '\n')
    # the handlers less the status screen's, for the pairing by path
    full = (analysis / 'handlers.txt').read_text()
    shutil.copy(work / 'handlers.txt', analysis / 'handlers.txt')
    seeding = seed_names.Seeding(str(seed_names.FIRMWARE / 'analysis' / BASE),
                                 str(seed_names.FIRMWARE / 'analysis' / NAME), port)
    names, carried = seeding.names()
    modules = seeding.modules(carried, names)
    (analysis / 'handlers.txt').write_text(full)
    body = names[names.index('#\n# the Z3809A prototype') + 2:]
    # a start image_diff takes from data kept inside a left out range
    kept = [row for row in body.split('\n')
            if '\tentry\t' not in row or not any(a <= int(row.split('\t')[0], 16) < b for a, b in ranges)]
    text = NAMES_HEADER + '\n'.join(kept)
    (analysis / 'names.tsv').write_text(STAMP_LOGIN.sub(r'\1 ... \2', text))
    (analysis / 'modules.tsv').write_text(modules)


def export(ghidra, tree, work):
    """The decompiled C, by the production images' command without its
    folders of hand-written C."""
    parameters = ghidra_export.Parameters(RECORDS, ENTRY, ())
    project = work / 'ghidra'
    shutil.rmtree(project, ignore_errors=True)
    (project / NAME).mkdir(parents=True)
    words = [w for w in ghidra_export.arguments(ghidra, project / NAME, NAME, parameters)
             if not w.startswith('rewritten=')]
    words = [w.replace('third_party/firmware/rewritten/%s/types/smartclock.h' % NAME, TYPES) for w in words]
    (tree / 'third_party/firmware/decompiled' / NAME).mkdir(parents=True, exist_ok=True)
    log = project / (NAME + '.log')
    with log.open('w') as out:
        status = subprocess.run(words, cwd=tree, stdin=subprocess.DEVNULL, stdout=out,
                                stderr=subprocess.STDOUT).returncode
    failures = ghidra_export.log_failures(log.read_text())
    if status or failures:
        sys.exit('\n'.join(['%s: analyzeHeadless exited %d' % (log, status), *failures]))
    shutil.copytree(tree / 'third_party/firmware/decompiled' / NAME, HERE / 'decompiled', dirs_exist_ok=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--cli', type=pathlib.Path, required=True)
    parser.add_argument('--work', type=pathlib.Path, required=True)
    parser.add_argument('--ghidra', type=pathlib.Path)
    parser.add_argument('--relatives', action='store_true', help='compare with every production image too')
    parser.add_argument('--check', action='store_true')
    arguments = parser.parse_args()
    work = arguments.work.resolve()
    analysis = work / 'analysis' if arguments.check else HERE / 'analysis'
    analysis.mkdir(parents=True, exist_ok=True)
    if arguments.check:
        for kept in ('results.tsv', 'relatives.tsv'):
            shutil.copy(HERE / 'analysis' / kept, analysis)
    else:
        shutil.copy(FIRMWARE / 'analysis' / BASE / 'results.tsv', analysis)
    tree = work / 'tree'
    stage(tree, analysis)
    types(tree)
    tables(arguments.cli.resolve(), analysis)
    words = [line for line in (analysis / 'pforth.txt').read_text().splitlines(True)
             if line.split()[2] != SKIPPED_WORD_ADDRESS]
    mask(analysis, tree, work)
    (analysis / 'pforth.txt').write_text(''.join(words))
    seed(tree, analysis, work)
    run([*TOOL_PYTHON, HERE / 'map.py', '--cli', arguments.cli.resolve(), '--masked',
         tree / 'third_party/firmware/images' / (NAME + '.bin'), '--names', analysis / 'names.tsv'],
        analysis / 'map.tsv')
    run([*TOOL_PYTHON, HERE / 'settings.py', '--names', analysis / 'names.tsv'], analysis / 'settings.tsv')
    if arguments.relatives:
        relatives(analysis, tree, work)
    if arguments.check:
        stale = subprocess.run(['diff', '-r', '-q', str(HERE / 'analysis'), str(analysis)]).returncode
        sys.exit(stale)
    if arguments.ghidra:
        export(arguments.ghidra.resolve(), tree, work)


if __name__ == '__main__':
    main()
