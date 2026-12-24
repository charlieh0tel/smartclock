# /// script
# requires-python = ">=3.11"
# ///
"""Lists the functions of a production image, the Z3801A 3543's, that
nothing calls but its pllp task and its status screen: the names left_out.py
holds the Z3809A prototype's unread code against, by their order alone.

    python3 -I loop_only.py BASE > loop-only.tsv
"""

import collections
import pathlib
import struct
import sys

ROOT = pathlib.Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / 'tools/firmware'))
from image_diff import Memory, fields  # noqa: E402

LEFT_OUT = ('pllp_task', 'status_screen')
# where the primary's code lies; a pointer elsewhere is data's
CODE = ((0x10400, 0x4fe00), (0x5b000, 0x60000))
BODY_LIMIT = 0x4000


def main():
    base = sys.argv[1]
    names = {}
    for line in (ROOT / 'third_party/firmware/analysis' / base / 'names.tsv').read_text().splitlines():
        cells = line.split('\t')
        if not line.startswith('#') and cells[1] in ('function', 'entry') and '::' not in cells[0]:
            names[int(cells[0], 16)] = cells[2]
    image = (ROOT / 'third_party/firmware/images' / (base + '.bin')).read_bytes()
    memory = Memory(image, 0)
    starts = sorted(names)
    calls, called = collections.defaultdict(set), set()
    for start, stop in zip(starts, starts[1:] + [len(image)]):
        for instruction in memory.instructions(start, min(stop, start + BODY_LIMIT)):
            for field in fields(instruction):
                if field.target in names and field.target != start:
                    calls[start].add(field.target)
                    called.add(field.target)
    named_by_data = set()
    for at in range(CODE[0][0], len(image) - 4, 2):
        target = struct.unpack_from('>I', image, at)[0]
        if target in names and not any(low <= at < high for low, high in CODE):
            named_by_data.add(target)
    left_out = {a for a, name in names.items() if name.startswith(LEFT_OUT)}
    live = {a for a in names if a not in called or a in named_by_data} - left_out
    queue = list(live)
    while queue:
        for target in calls[queue.pop()] - live - left_out:
            live.add(target)
            queue.append(target)
    print('# address\tname, in the %s, `loop_only.py`' % base)
    for address in starts:
        if address not in live:
            print('0x%x\t%s' % (address, names[address]))


if __name__ == '__main__':
    main()
