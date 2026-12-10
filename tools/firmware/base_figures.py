"""Checks the table of an image's candidate bases in its document --
how many of the image's functions each base's diff carries -- against
image_diff.py's TSVs, or with --write rewrites it in place.

    python3 -I tools/firmware/base_figures.py [--write]

Each image of TABLES has one table in the documents, between the
markers

    <!-- base_figures.py IMAGE -->
    <!-- end base_figures.py -->

a row for each TSV of its list and region: the image's functions,
matched or new (each function of the image once: image_diff pairs a
function of the other image with at most one base function), and how
they match.  Carried is identical or relocated, with changed adding
those changed at seed_names.THRESHOLD or more; each as a share of the
functions and of their bytes.  New gives the new functions' bytes, in
KB, or in bytes where under one.  Missing is the base's functions of
the region that image_diff finds nowhere in the image, which the
image's count leaves out.  Exits nonzero on drift.
"""

import argparse
import collections
import importlib.util
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
DIFF = ROOT / 'docs/firmware/diff'
spec = importlib.util.spec_from_file_location('diff_figures', ROOT / 'tools/firmware/diff_figures.py')
diff_figures = importlib.util.module_from_spec(spec)
spec.loader.exec_module(diff_figures)
documents = diff_figures.documents
spec = importlib.util.spec_from_file_location('seed_names', ROOT / 'tools/firmware/seed_names.py')
seed_names = importlib.util.module_from_spec(spec)
spec.loader.exec_module(seed_names)

# each image with its table's diffs, IMAGE-vs-BASE, in its rows' order
TABLES = {
    'z3801a-3543': ('z3801a-3543-vs-z3805a-3543b',),
    'z3815a-4010': ('z3815a-4010-vs-58503a-3704', 'z3815a-4010-vs-z3805a-3543b'),
    'z3817a-3752': ('z3817a-3752-vs-z3815a-4010', 'z3817a-3752-vs-58503a-3704', 'z3817a-3752-vs-z3805a-3543b'),
    'z3816a-4001': ('z3816a-4001-vs-58503a-3704', 'z3816a-4001-vs-z3815a-4010'),
    '58503b-1.01.04': ('58503b-1.01.04-vs-z3817a-3752', '58503b-1.01.04-vs-z3816a-4001',
                       '58503b-1.01.04-vs-58503a-3704'),
    'z3805a-1.01.03': ('z3805a-1.01.03-vs-58503b-1.01.04', 'z3805a-1.01.03-vs-z3815a-4010',
                       'z3805a-1.01.03-vs-z3805a-3543b'),
}
REGIONS = ('primary', 'installer')
OPEN = '<!-- base_figures.py %s -->'
CLOSE = '<!-- end base_figures.py -->'
BYTES_PER_KB = 1024
HEADER = ('| Base | Functions | Identical | Relocated | Changed ≥ %.2f | Changed < %.2f | New | Missing '
          '| Carried | With changed |' % (seed_names.THRESHOLD, seed_names.THRESHOLD))
RULE = '| ---- | ----: | ----: | ----: | ----: | ----: | ----: | ----: | ----: | ----: |'


def kind(row):
    """A matched or new function's class in the table."""
    if row['status'] != 'changed':
        return row['status']
    return 'changed' if float(row['similarity']) >= seed_names.THRESHOLD else 'unlike'


def size_text(size):
    """A size in KB, or in bytes where under one."""
    return '%d B' % size if size < BYTES_PER_KB else '%d KB' % round(size / BYTES_PER_KB)


def share(part, whole):
    return '%.1f %%' % (100 * part / whole)


def table_row(base, region, rows):
    """A region's row: the image's functions in the diff by class, with
    their bytes, and the base's functions missing from it."""
    count, size = collections.Counter(), collections.Counter()
    seen = set()
    missing = 0
    for row in rows:
        if row['region'] != region or row['kind'] != 'function':
            continue
        if row['status'] == 'missing':
            missing += 1
            continue
        if row['other_address'] in seen:
            sys.exit('%s: %s is matched twice' % (base, row['other_address']))
        seen.add(row['other_address'])
        count[kind(row)] += 1
        size[kind(row)] += int(row['other_size'])
    functions, total = sum(count.values()), sum(size.values())
    carried = count['identical'] + count['relocated']
    carried_bytes = size['identical'] + size['relocated']
    return '| %s, %s | %d | %d | %d | %d | %d | %d (%s) | %d | %s, %s of bytes | %s, %s |' % (
        base, region, functions, count['identical'], count['relocated'], count['changed'], count['unlike'],
        count['new'], size_text(size['new']), missing, share(carried, functions), share(carried_bytes, total),
        share(carried + count['changed'], functions), share(carried_bytes + size['changed'], total))


def marker(image):
    """The pattern of image's table, between its markers."""
    return re.compile('^%s\n.*?^%s$' % (re.escape(OPEN % image), re.escape(CLOSE)), re.M | re.S)


def table(image, diffs):
    lines = [OPEN % image, HEADER, RULE]
    for name in diffs:
        rows = diff_figures.read_rows(DIFF / (name + '.tsv'))
        base = ' '.join(seed_names.IMAGE_NAMES[name.split('-vs-')[1]])
        lines += [table_row(base, region, rows) for region in REGIONS]
    return '\n'.join(lines + [CLOSE])


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--write', action='store_true')
    args = parser.parse_args()
    texts = documents.Documents()
    texts.unread(re.compile('^%s$' % re.escape(OPEN).replace('%s', r'(\S+)'), re.M), TABLES)
    drift = False
    for image, diffs in TABLES.items():
        found = texts.find(marker(image))
        if not texts.replace(found, table(image, diffs)):
            continue
        drift = True
        if not args.write:
            print('%s: the base table is not what the diffs give; make image-diff rewrites it' % found.place())
    if args.write:
        texts.write()
    return 1 if drift and not args.write else 0


if __name__ == '__main__':
    sys.exit(main())
