# /// script
# requires-python = ">=3.11"
# ///
"""Counts the Z3809A prototype's analysis: the bytes left out, the
functions exported and how each got its name.

    python3 -I coverage.py

Fails if a name carried from the Z3801A 3543 breaks the order the two
images' functions share, as a match on another routine's bytes does; or if
a function whose code is left out was exported with any body
but the stub build.py's masked image has there; or if a label for an
Oncore script's step names another message than the step's number does.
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
        if not line.startswith('#') and cells[1] == 'function' and cells[2] in base and '::' not in cells[0]:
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
    ranges = [tuple(int(cell, 16) for cell in line.split('\t')[:2])
              for line in (HERE / 'analysis/left-out.tsv').read_text().splitlines()
              if not line.startswith('#') and line.split('\t')[1]]
    functions = [json.loads(line) for line in
                 (HERE / 'decompiled' / (NAME + '.conventions.jsonl')).read_text().splitlines()]
    code = (HERE / 'decompiled' / (NAME + '.c')).read_text()
    counts, bad = collections.Counter(), []
    for function in functions:
        region, address = 'installer', function['address']
        if '::' not in address:
            region = 'primary'
            if any(low <= int(address, 16) < high for low, high in ranges):
                region = 'left out'
                body = re.search(r'^[^\n;]*\b%s\([^;{]*\)\n+\{(.*?)^\}' % re.escape(function['name']), code, re.M | re.S)
                if body and re.sub(r'(?m)^\s*(?:\w+ in_D0;|return(?: in_D0)?;)?\s*$', '', body.group(1)).strip():
                    bad.append(function['name'])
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
    print('%d ranges left out, %d bytes' % (len(ranges), sum(high - low for low, high in ranges)))
    for (region, how), count in sorted(counts.items()):
        print('%s\t%s\t%d' % (region, how, count))
    print('exported\tall\t%d' % len(functions))
    disorder = out_of_order()
    if disorder:
        sys.exit('out of the base\'s order: ' + '; '.join(disorder))
    if wrong_steps():
        sys.exit('steps of another message: ' + ' '.join(wrong_steps()))
    if bad:
        sys.exit('left out, but exported with a body: ' + ' '.join(bad))


if __name__ == '__main__':
    main()
