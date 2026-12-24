# /// script
# requires-python = ">=3.11"
# ///
"""Counts the Z3809A prototype's analysis: the bytes left out, the
functions exported and how each got its name.

    python3 -I coverage.py

Fails if a function whose code is left out was exported with any body but
the stub build.py's masked image has there.
"""

import collections
import json
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
NAME = 'z3809a-ital_r_06'
HAND = 'row added by hand for the Z3809A prototype'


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
    if bad:
        sys.exit('left out, but exported with a body: ' + ' '.join(bad))


if __name__ == '__main__':
    main()
