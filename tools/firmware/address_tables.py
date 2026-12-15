"""Checks the address tables the documents give -- where each image puts
a routine or a label the project has named -- against each image's
names file, or with --write rewrites them in place.

    python3 -I tools/firmware/address_tables.py [--write]

A table sits between the markers

    <!-- address_tables.py NAME... -->
    <!-- end address_tables.py -->

wherever they are in the documents (tools/documents.py): a row for each
NAME, in the markers' order, and a column for each image with a
third_party/firmware/analysis/IMAGE/names.tsv, in the order of their
folders' names, each cell the address that image's names file gives
the name, as it gives it (installer::0xADDR for the installer's), or
-- where it has none.  Function, label and entry rows name an
address; a local row names a function's stack variable and a call row
a call's callee, and neither is read.  A column past the images' is
kept by hand: its cells are read back by name and written again.
Exits nonzero on drift, on a NAME no image has, on a name an image
gives two addresses, and on a marker without its other half.
"""

import argparse
import dataclasses
import importlib.util
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


documents = load('documents', ROOT / 'tools/documents.py')
chip_selects = load('chip_selects', ROOT / 'tools/firmware/chip_selects.py')
ANALYSIS = ROOT / 'third_party/firmware/analysis'
NAMES_FILE = 'names.tsv'
SCRIPT = 'tools/firmware/address_tables.py'

OPEN = re.compile(r'^([ \t]*)<!-- address_tables\.py (.+?) -->$')
CLOSE = re.compile(r'^[ \t]*<!-- end address_tables\.py -->$')
# the names file's comment lines, its fields, and the kinds of row whose
# name is the address's own
COMMENT = '#'
ADDRESS, KIND, NAME = 0, 1, 2
NAMED_KINDS = {'function', 'label', 'entry'}

NAME_HEADING = 'Name'
ABSENT = '--'


@dataclasses.dataclass(frozen=True)
class Image:
    """An image's column: its heading and its names file's addresses by
    name."""
    title: str
    addresses: dict


def read_names(text, label):
    """A names file's addresses by name; exits if it gives a name two."""
    addresses = {}
    for line in text.splitlines():
        if not line.strip() or line.startswith(COMMENT):
            continue
        fields = line.split('\t')
        if fields[KIND] not in NAMED_KINDS or not fields[NAME]:
            continue
        name, address = fields[NAME], fields[ADDRESS]
        if addresses.setdefault(name, address) != address:
            sys.exit('%s: %s gives %s both %s and %s' % (SCRIPT, label, name, addresses[name], address))
    return addresses


def named_addresses(path, names):
    """The addresses, as integers, that the names file at path gives
    names; exits if it lacks one."""
    addresses = read_names(path.read_text(), path)
    missing = [name for name in names if name not in addresses]
    if missing:
        sys.exit('%s: %s gives no %s' % (SCRIPT, path, ', '.join(missing)))
    return {name: int(addresses[name], 16) for name in names}


def every_image():
    """Each image with a names file, in its folder's name order."""
    return [Image(chip_selects.image_title(path.parent.name), read_names(path.read_text(), path.relative_to(ROOT)))
            for path in sorted(ANALYSIS.glob('*/' + NAMES_FILE))]


def cells(line):
    return [cell.strip() for cell in line.strip().strip('|').split(' | ')]


def read_hand(old, generated):
    """A block's columns other than the generated headings: their
    headings, and their cells by name."""
    rows = [cells(line) for line in old if line.strip().startswith('|')]
    if not rows or NAME_HEADING not in rows[0]:
        return [], {}
    heading = rows[0]
    name_at = heading.index(NAME_HEADING)
    hand = [index for index, title in enumerate(heading) if title not in generated]
    return [heading[index] for index in hand], {
        row[name_at]: [row[index] if index < len(row) else '' for index in hand] for row in rows[2:]}


def code(text):
    return '`%s`' % text


def table(names, images, old):
    """The table of names' addresses, keeping old's hand columns; and the
    names no image has."""
    generated = [NAME_HEADING] + [image.title for image in images]
    hand_heading, hand_cells = read_hand(old, set(generated))
    heading = generated + hand_heading
    lines = ['| ' + ' | '.join(heading) + ' |', '| ' + ' | '.join('-' * len(title) for title in heading) + ' |']
    for name in names:
        row = [code(name)] + [code(image.addresses[name]) if name in image.addresses else ABSENT
                              for image in images]
        row += hand_cells.get(code(name), [''] * len(hand_heading))
        lines.append('| ' + ' | '.join(row) + ' |')
    unknown = [name for name in names if not any(name in image.addresses for image in images)]
    return lines, unknown


def fill(text, images):
    """text with each table between its markers rewritten; the lines of
    the tables that changed, and what is wrong, each with its line."""
    lines = text.split('\n')
    out, drifted, faults = [], [], []
    at = 0
    while at < len(lines):
        line = lines[at]
        opening = OPEN.match(line)
        if CLOSE.match(line):
            faults.append((at + 1, 'an end marker with no marker before it'))
        if not opening:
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
        indent, names = opening.group(1), opening.group(2).split()
        repeated = sorted({name for name in names if names.count(name) > 1})
        if repeated:
            faults.append((at + 1, 'names given twice: %s' % ', '.join(repeated)))
        body, unknown = table(names, images, lines[at + 1:end])
        if unknown:
            faults.append((at + 1, 'in no image\'s names file: %s' % ', '.join(unknown)))
        body = [indent + row for row in body]
        if body != lines[at + 1:end]:
            drifted.append(at + 1)
        out += [line, *body, lines[end]]
        at = end + 1
    return '\n'.join(out), drifted, faults


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--write', action='store_true', help='rewrite the tables in the documents')
    arguments = parser.parse_args()
    images = every_image()
    texts = documents.Documents()
    drifted, faults = [], []
    for path, text in list(texts.texts.items()):
        new, changed, wrong = fill(text, images)
        place = documents.relative(path)
        drifted += ['%s:%d' % (place, line) for line in changed]
        faults += ['%s:%d: %s' % (place, line, why) for line, why in wrong]
        texts.set(path, new)
    if faults:
        sys.exit('\n'.join(faults))
    if arguments.write:
        texts.write()
        return 0
    if drifted:
        print('%s: not what the names files give: %s; make address-tables rewrites them'
              % (SCRIPT, ', '.join(drifted)))
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main())
