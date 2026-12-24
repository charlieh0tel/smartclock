"""The routines of the 58501A prototype that are a production image's but
for something, and have no hand-written C.

    python3 -I third_party/firmware/prototype/58501a/tools/differences.py [--check | ADDRESS ...]

analysis/unwritten.tsv says of each, by hand, what the difference is.
With no argument each is printed with how many of its instructions differ
from its base's (matches.tsv), addresses and branch targets apart; with
addresses, those instructions too, the prototype's marked -.  --check
fails unless the table has the routines matches.tsv calls changed or lead
that rewritten/ does not define, and no other.
"""

import bisect
import difflib
import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[5]
FIRMWARE = ROOT / 'third_party/firmware'
PROTOTYPE = FIRMWARE / 'prototype/58501a'
IMAGE = FIRMWARE / 'images/58501a-prototype/58501a-fiji_ege.bin'
SIDECAR = PROTOTYPE / 'decompiled/58501a-fiji_ege.conventions.jsonl'
TABLE = PROTOTYPE / 'analysis/unwritten.tsv'
RETURN = re.compile(r'rts|rte|trap #5')


def starts(sidecar):
    entries = (json.loads(line)['address'] for line in sidecar.read_text().splitlines())
    return sorted(int(address, 16) for address in entries if '::' not in address)


def rows(path):
    return [line.split('\t') for line in path.read_text().splitlines() if line.startswith('0x')]


def instructions(image, sidecar, address):
    """A routine's instructions, to its last return before the next's."""
    table = starts(sidecar)
    end = table[bisect.bisect_right(table, address)]
    text = subprocess.run(['m68k-linux-gnu-objdump', '-D', '-b', 'binary', '-m', 'm68k:cpu32', '--start-address=%d' % address,
                           '--stop-address=%d' % end, image], capture_output=True, text=True, check=True).stdout
    found = [line.split('\t')[::2] for line in text.splitlines() if line.count('\t') >= 2]
    last = max((i for i, (_, op) in enumerate(found) if RETURN.match(op)), default=len(found) - 1)
    return [(at.strip(' :'), op.strip()) for at, op in found[:last + 1]]


def without_addresses(text):
    text = re.sub(r'((?:b\w\w[swl]?|jsr|jmp|db\w+) (?:.*?,)?)(?:%pc@\()?0x[0-9a-f]+\)?.*', r'\1TARGET', text)
    text = re.sub(r'0x[0-9a-f]{4,8}|#-?\d{5,}', 'ADDRESS', text)
    return re.sub(r'@\([0-9a-f]{5,8}', '@(ADDRESS', text)


def differences(row):
    address, base = int(row[0], 16), row[5]
    ours = instructions(IMAGE, SIDECAR, address)
    theirs = instructions(FIRMWARE / 'images' / (base + '.bin'), FIRMWARE / 'decompiled' / base / (base + '.conventions.jsonl'),
                          int(row[6], 16))
    match = difflib.SequenceMatcher(None, *([without_addresses(op) for _, op in side] for side in (ours, theirs)), autojunk=False)
    return [(ours[a:b], theirs[c:d]) for kind, a, b, c, d in match.get_opcodes() if kind != 'equal']


def main(argv):
    code = ''.join(path.read_text() for path in sorted((PROTOTYPE / 'rewritten').glob('*.c')))
    code = re.sub(r'__attribute__\(\(\w+\)\) ', '', code)
    defined = set(re.findall(r'^[a-z_][^;=(]*?\b(\w+)\([^;{]*\)\s*\{', code, re.M))
    left = [row for row in rows(PROTOTYPE / 'analysis/matches.tsv') if row[2] in ('changed', 'lead') and row[1] not in defined]
    if argv == ['--check']:
        listed = {(row[0], row[1]) for row in rows(TABLE)}
        wrong = listed ^ {(row[0], row[1]) for row in left}
        for address, name in sorted(wrong):
            print('%s %s: %s' % (address, name, 'listed, but not one of them' if (address, name) in listed else 'not listed'))
        return 1 if wrong else 0
    for row in left:
        if argv and row[0] not in argv:
            continue
        found = differences(row)
        print(row[0], row[1], row[5], row[6], sum(max(len(a), len(b)) for a, b in found))
        for ours, theirs in found if argv else ():
            for mark, side in (('-', ours), ('+', theirs)):
                for at, op in side:
                    print('  ', mark, at, op)
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
