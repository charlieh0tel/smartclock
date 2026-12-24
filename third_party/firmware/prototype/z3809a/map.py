# /// script
# requires-python = ">=3.11"
# ///
"""Lists what the Z3809A prototype's own tables set up, read from
the masked image: tasks, exception vectors, chip selects and the GPS
messages, each beside the Z3801A 3543's where the two can be compared.

    python3 -I map.py --cli SMARTCLOCK_CLI --masked MASKED.bin > analysis/map.tsv

MASKED.bin is build.py's.  chip_selects.py's reading and smartclock-cli's
dump-oncore are called as they stand.
"""

import argparse
import collections
import pathlib
import struct
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / 'tools/firmware'))
import chip_selects  # noqa: E402

BASE = 'z3801a-3543'
NAME = 'z3809a-ital_r_06'
IMAGES = ROOT / 'third_party/firmware/images'
IMAGE = IMAGES / 'z3809a-prototype' / (NAME + '.bin')
VECTORS_AT, VECTORS = 0x10000, 256
# root_task's psos_create calls of the four tasks it creates itself: the
# pea of each priority and of each name, and its psos_start's pea of the
# task's start; read at 0x130a8 to 0x13166
CREATED = ((0x130b6, 0x130bc, 0x1312c), (0x130d2, 0x130d8, 0x1313a),
           (0x130ee, 0x130f4, 0x13148), (0x1310a, 0x13110, 0x13156))
# the tasks other routines create: name, the pea of its priority, and that routine
PASSED = (('spoo', 0x13118, 0x1fac8), ('klok', 0x13122, 0x109ae))
SPOOLED = ('scpi', 0x12f00, 0x28cba)
PEA_ABSOLUTE, PEA_SHORT = 0x4879, 0x4878


def pea(image, at):
    """The long a pea at an address pushes."""
    opcode = struct.unpack_from('>H', image, at)[0]
    if opcode == PEA_ABSOLUTE:
        return struct.unpack_from('>I', image, at + 2)[0]
    if opcode == PEA_SHORT:
        return struct.unpack_from('>h', image, at + 2)[0]
    sys.exit('map.py: no pea at 0x%x' % at)


def text(image, at):
    return image[at:image.index(0, at)].decode('ascii')


def tasks(image):
    for priority, name, start in CREATED:
        yield 'task', text(image, pea(image, name)), 'priority %d, starts at 0x%x' % (
            pea(image, priority), pea(image, start))
    for name, priority, creator in PASSED:
        yield 'task', name, 'priority %d, created by 0x%x' % (pea(image, priority), creator)
    name, priority, creator = SPOOLED
    yield 'task', name, 'priority %d, created by 0x%x, through spoo' % (pea(image, priority), creator)


def names(path):
    found = {}
    for line in path.read_text().splitlines():
        cells = line.split('\t')
        if not line.startswith('#') and cells[1] in ('function', 'entry') and cells[2] and '::' not in cells[0]:
            found[int(cells[0], 16)] = cells[2]
    return found


def vectors(image, base, known):
    by_target = collections.defaultdict(list)
    for number in range(VECTORS):
        by_target[struct.unpack_from('>I', image, VECTORS_AT + 4 * number)[0]].append(number)
    default = max(by_target, key=lambda target: len(by_target[target]))
    base_vectors = struct.unpack_from('>%dI' % VECTORS, base, VECTORS_AT)
    base_default = collections.Counter(base_vectors).most_common(1)[0][0]
    for target, numbers in by_target.items():
        label = '%d vectors, the default' % len(numbers) if target == default else ' '.join(map(str, numbers))
        others = {base_vectors[n] for n in numbers}
        beside = 'the default' if others == {base_default} else ' '.join('0x%x' % o for o in sorted(others))
        yield 'vector', label, '0x%x %s; the Z3801A 3543: %s' % (target, known.get(target, ''), beside)


def selects(folder):
    names_of = chip_selects.register_names()
    chip_selects.IMAGES = folder
    ours = chip_selects.read_maps(NAME, names_of)
    chip_selects.IMAGES = IMAGES
    theirs = chip_selects.read_maps(BASE, names_of)
    for a, b in zip(ours, theirs, strict=True):
        yield 'chip selects', chip_selects.map_title(a), chip_selects.comparison(a, b)


def messages(cli, image):
    out = subprocess.run([cli, 'dump-oncore', image], capture_output=True, text=True, check=True).stdout
    found = {}
    for line in out.splitlines():
        cells = line.split()
        if cells[0] == 'message':
            found[cells[2]] = cells[4], cells[6]
    return found


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--cli', required=True, type=pathlib.Path)
    parser.add_argument('--masked', required=True, type=pathlib.Path)
    parser.add_argument('--names', type=pathlib.Path, default=HERE / 'analysis/names.tsv')
    arguments = parser.parse_args()
    image = arguments.masked.read_bytes()
    base = (IMAGES / (BASE + '.bin')).read_bytes()
    rows = [*tasks(image), *vectors(image, base, names(arguments.names)), *selects(arguments.masked.parent)]
    ours, theirs = messages(arguments.cli, IMAGE), messages(arguments.cli, IMAGES / (BASE + '.bin'))
    rows += [('GPS messages', "in its table and the Z3801A 3543's", ' '.join(m for m in ours if ours[m] == theirs.get(m))),
             ('GPS messages', 'in its table alone', ' '.join(m for m in ours if m not in theirs)),
             ('GPS messages', "in the Z3801A 3543's alone", ' '.join(m for m in theirs if m not in ours)),
             ('GPS messages', 'of another kind or length', ' '.join(
                 '%s %s for %s' % (m, '/'.join(ours[m]), '/'.join(theirs[m]))
                 for m in ours if m in theirs and ours[m] != theirs[m]))]
    print('# kind\twhat\tvalue')
    for row in rows:
        print('\t'.join(row))


if __name__ == '__main__':
    main()
