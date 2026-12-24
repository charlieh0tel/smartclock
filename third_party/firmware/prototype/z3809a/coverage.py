# /// script
# requires-python = ">=3.11"
# ///
"""Counts the Z3809A prototype's analysis: the functions
exported and how each got its name.

    python3 -I coverage.py

Fails if a name carried from the Z3801A 3543 breaks the order the two
images' functions share, as a match on another routine's bytes does; or if
a label for an Oncore script's step names another message than the step's
number does.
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
    disorder = out_of_order()
    if disorder:
        sys.exit('out of the base\'s order: ' + '; '.join(disorder))
    if wrong_steps():
        sys.exit('steps of another message: ' + ' '.join(wrong_steps()))


if __name__ == '__main__':
    main()
