"""How much of the 58501A prototype's code each other image holds.

    python3 -I third_party/firmware/prototype/58501a/tools/compare.py

For each function the export's sidecar lists, its body is taken as
image_diff.py takes one, to the first unconditional transfer nothing
jumps past, and looked for in each image, the production ones and the
Z3809A prototype's: its bytes as they are, or with every address and
displacement that leaves the body masked.  Prints, for each image, the
functions found each way and the bytes of code they are, nearest first,
and last those found in no image and those found in the Z3809A
prototype's alone.  Bodies under SMALLEST bytes are left out, since
their bytes would be found anywhere.  Needs m68k-linux-gnu binutils.
"""

import importlib.util
import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[5]
FIRMWARE = ROOT / 'third_party/firmware'
IMAGE = FIRMWARE / 'images/58501a-prototype/58501a-fiji_ege.bin'
SIDECAR = FIRMWARE / 'prototype/58501a/decompiled/58501a-fiji_ege.conventions.jsonl'
OTHER_PROTOTYPE = 'z3809a-prototype'
SMALLEST = 12
RAM = (0x100000, 0x110000)

spec = importlib.util.spec_from_file_location('image_diff', ROOT / 'tools/firmware/image_diff.py')
image_diff = importlib.util.module_from_spec(spec)
spec.loader.exec_module(image_diff)


def images():
    # the production images are those with an analysis folder
    found = {path.name: FIRMWARE / 'images' / (path.name + '.bin')
             for path in sorted((FIRMWARE / 'analysis').iterdir()) if path.is_dir()}
    candidates = [path for path in (FIRMWARE / 'images' / OTHER_PROTOTYPE).glob('*.bin')
                  if path.stat().st_size >= 0x40000]
    if len(candidates) == 1:
        found[OTHER_PROTOTYPE] = candidates[0]
    return {name: path.read_bytes() for name, path in found.items()}


def main():
    data = IMAGE.read_bytes()
    image_diff.ADDRESS_RANGES[:] = [(image_diff.LOWEST_ADDRESS, len(data)), RAM]
    memory = image_diff.Memory(data, 0)
    starts = sorted(int(json.loads(line)['address'], 16) for line in SIDECAR.read_text().splitlines())
    others = images()
    found = {name: {'same': [], 'relocated': []} for name in others}
    nowhere, only_prototype, bodies, total = [], [], 0, 0
    for start, end in zip(starts, starts[1:] + [len(data)]):
        body = image_diff.body(memory, start, end)
        if body.end - body.start < SMALLEST:
            continue
        bodies, total = bodies + 1, total + body.end - body.start
        pattern, raw = image_diff.masked_pattern(body)
        holders = set()
        for name, other in others.items():
            how = 'same' if bytes(raw) in other else 'relocated' if pattern.search(other) else None
            if how:
                found[name][how].append(len(raw))
                holders.add(name)
        if not holders:
            nowhere.append(len(raw))
        elif holders == {OTHER_PROTOTYPE}:
            only_prototype.append(start)
    print('%d functions of %d bytes or more, %d bytes' % (bodies, SMALLEST, total))
    for name, how in sorted(found.items(), key=lambda kv: -sum(map(sum, kv[1].values()))):
        size = sum(map(sum, how.values()))
        print('%-18s same %4d  relocated %4d  together %4d (%4.1f%%), %6d bytes (%4.1f%%)' % (
            name, len(how['same']), len(how['relocated']), len(how['same']) + len(how['relocated']),
            100 * (len(how['same']) + len(how['relocated'])) / bodies, size, 100 * size / total))
    print('in no image: %d functions, %d bytes' % (len(nowhere), sum(nowhere)))
    print('in the Z3809A prototype alone: %d%s' % (
        len(only_prototype), ''.join(' 0x%x' % a for a in only_prototype)))


if __name__ == '__main__':
    sys.exit(main())
