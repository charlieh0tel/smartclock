# /// script
# requires-python = ">=3.11"
# ///
"""Counts the Z3809A prototype's analysis: the functions
exported and how each got its name, and those of the image's primary that
differ from the Z3801A 3543's, with C in rewritten/ or a row in
analysis/unwritten.tsv that says in what.

    python3 -I coverage.py

Fails if a name carried from the Z3801A 3543 breaks the order the two
images' functions share, as a match on another routine's bytes does; or if
a label for an Oncore script's step names another message than the step's
number does; or if a routine image_diff.py finds changed or new has neither C
nor a row, or a row's has C.
"""

import collections
import json
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[3]
NAME = 'z3809a-ital_r_06'
IMAGE = ROOT / 'third_party/firmware/images/z3809a-prototype' / (NAME + '.bin')
# the Oncore message table, an entry's ID first
MESSAGES, MESSAGE_SIZE = 0x4ec4e, 56
# routines the 3543 has in another place: the pulse and output settings',
# before its settings server, are after the loop's task here
MOVED = {'output_state_program', 'pulse_program', 'pulse_settings_done', 'output_state_done'}
# a routine rewritten/ defines, at the start of a line
DEFINITION = re.compile(r'^(?!static|typedef|enum|struct)[a-z][\w \*]*?\b(\w+)\([^;{]*\)\s*\{', re.M)
HAND = 'row added by hand for the Z3809A prototype'


def out_of_order():
    """The functions carried whose addresses do not rise with the base's,
    each named with the one before it."""
    base = {}
    for line in (ROOT / 'third_party/firmware/analysis/z3801a-3543/names.tsv').read_text().splitlines():
        cells = line.split('\t')
        if not line.startswith('#') and cells[1] == 'function' and '::' not in cells[0]:
            base[cells[2]] = int(cells[0], 16)
    placed = []
    for line in (HERE / 'analysis/names.tsv').read_text().splitlines():
        cells = line.split('\t')
        if not line.startswith('#') and cells[1] == 'function' and cells[2] in base and cells[2] not in MOVED and '::' not in cells[0]:
            placed.append((int(cells[0], 16), base[cells[2]], cells[2]))
    placed.sort()
    return ['%s, %s' % (a[2], b[2]) for a, b in zip(placed, placed[1:]) if a[1] > b[1]]


def wrong_steps():
    """The labels gps_step_ID_... whose step is not of the message ID."""
    image = IMAGE.read_bytes()
    wrong = []
    for line in (HERE / 'analysis/names.tsv').read_text().splitlines():
        step = re.match(r'0x([0-9a-f]+)\tlabel\tgps_step_([A-C][a-zA-Z])_', line)
        if step:
            number = int.from_bytes(image[int(step.group(1), 16):][:2], 'big')
            entry = MESSAGES + MESSAGE_SIZE * number
            at = int.from_bytes(image[entry:entry + 4], 'big')
            if image[at:at + 2].decode('latin1') != step.group(2):
                wrong.append(line.split('\t')[2])
    return wrong


def differing():
    """The addresses of the routines vs-z3801a-3543.tsv gives as changed or
    new, of those written as C and of unwritten.tsv's."""
    functions = map(json.loads, (HERE / 'decompiled' / (NAME + '.conventions.jsonl')).read_text().splitlines())
    named = {f['name']: int(f['address'], 16) for f in functions if '::' not in f['address']}
    written = {named[name] for path in (HERE / 'rewritten').glob('*.c')
               for name in DEFINITION.findall(path.read_text())}
    changed, unwritten = set(), set()
    for line in (HERE / 'analysis/vs-z3801a-3543.tsv').read_text().splitlines():
        cells = line.split('\t')
        if cells[:2] == ['primary', 'function'] and cells[2] in ('changed', 'new'):
            changed.add(int(cells[8], 16))
    for line in (HERE / 'analysis/unwritten.tsv').read_text().splitlines():
        if not line.startswith('#'):
            unwritten.add(int(line.split('\t')[0], 16))
    return changed, written, unwritten


def main():
    functions = [json.loads(line) for line in
                 (HERE / 'decompiled' / (NAME + '.conventions.jsonl')).read_text().splitlines()]
    counts = collections.Counter()
    for function in functions:
        region = 'installer' if '::' in function['address'] else 'primary'
        note = function.get('note', '')
        if function['name'].startswith('FUN_'):
            how = 'unnamed'
        elif HAND in note:
            how = 'named by hand'
        elif 'from the Z3801A 3543, by image_diff: ' in note:
            how = re.search(r'from the Z3801A 3543, by image_diff: (identical|relocated|changed)?', note).group(1) or 'lead'
        else:
            how = "named by the image's tables or the kernel's"
        counts[region, how] += 1
    for (region, how), count in sorted(counts.items()):
        print('%s\t%s\t%d' % (region, how, count))
    print('exported\tall\t%d' % len(functions))
    changed, written, unwritten = differing()
    print('differing\twith C\t%d' % len(written))
    print("differing\tin unwritten.tsv\t%d" % len(unwritten))
    if changed - written - unwritten or written & unwritten:
        sys.exit('neither C nor a row, or both: ' + ' '.join(
            '0x%x' % a for a in sorted((changed - written - unwritten) | (written & unwritten))))
    disorder = out_of_order()
    if disorder:
        sys.exit('out of the base\'s order: ' + '; '.join(disorder))
    if wrong_steps():
        sys.exit('steps of another message: ' + ' '.join(wrong_steps()))


if __name__ == '__main__':
    main()
