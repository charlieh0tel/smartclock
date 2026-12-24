"""Matches every named function and label of each production image to the
58501A prototype's image, by the means tools/firmware/image_diff.py and
tools/firmware/seed_names.py have, and writes what each match gives.

    python3 -I third_party/firmware/prototype/58501a/tools/match.py WORK [BASE ...]

Writes WORK/BASE.json for each production image, all of them without
BASE, JOBS at a time.  seed.py makes the names file from these.  The two
shared tools are imported, not changed: this module only gives them the
prototype's paths, which are not the production images', and an image
without an installer.  Needs m68k-linux-gnu binutils and gcc.
"""

import collections
import concurrent.futures
import importlib.util
import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[5]
FIRMWARE = ROOT / 'third_party/firmware'
PROTOTYPE = FIRMWARE / 'prototype/58501a'
IMAGE = FIRMWARE / 'images/58501a-prototype/58501a-fiji_ege.bin'
FOLDER = '58501a'
JOBS = 2

spec = importlib.util.spec_from_file_location('seed_names', ROOT / 'tools/firmware/seed_names.py')
seed_names = importlib.util.module_from_spec(spec)
spec.loader.exec_module(seed_names)
image_diff = seed_names.image_diff

BASES = tuple(sorted(name for name in seed_names.IMAGE_NAMES if name != FOLDER))


class PrototypeSeeding(seed_names.Seeding):
    """The matches of a base image's primary with the prototype's image,
    and the labels their references place (Seeding.place_labels)."""

    def __init__(self, base):
        base_folder = FIRMWARE / 'analysis' / base
        self.port = seed_names.Port(folder=FOLDER, base_folder=base, regions=frozenset({'primary'}))
        self.base_folder, self.folder = str(base_folder), str(PROTOTYPE / 'analysis')
        base_image = (FIRMWARE / 'images' / (base + '.bin')).read_bytes()
        self.other_image = IMAGE.read_bytes()
        image_diff.ADDRESS_RANGES[:] = [
            (image_diff.LOWEST_ADDRESS, max(len(base_image), len(self.other_image))),
            (image_diff.RAM, image_diff.RAM + image_diff.RAM_SIZE)]
        items, starts = image_diff.load_base(
            str(FIRMWARE / 'decompiled' / base / (base + '.conventions.jsonl')),
            str(base_folder / 'names.tsv'), str(base_folder / 'modules.tsv'))
        ours = image_diff.region_memories(base_image)['primary']
        theirs = image_diff.region_memories(self.other_image)['primary']
        pairs = image_diff.handler_pairs([str(base_folder / 'handlers.txt'),
                                          str(PROTOTYPE / 'analysis/handlers.txt')])
        types = {i.type for i in items['primary'] if i.kind == 'label' and i.type}
        self.sizes = image_diff.label_sizes(str(base_folder), types)
        matcher = image_diff.Matcher(ours, theirs, items['primary'], starts['primary'], pairs, sizes=self.sizes)
        self.results = {'primary': matcher.run()}
        self.matchers = {'primary': matcher}
        self.code, self.labels = {}, {}
        self.by_region = collections.defaultdict(list)
        for item in self.results['primary']:
            if item.kind in ('function', 'piece') and item.address >= 0:
                self.code['primary', item.address] = item
                self.by_region['primary'].append(item)
            elif item.kind in ('label', 'global'):
                self.labels['primary', item.address] = item
        self.notes = []
        self.place_labels()

    def agreement(self, address, target):
        """Of the references into a label's extent, those that put their
        field where the base has it, given its start at target, and all."""
        exact, interior = self.votes('primary', address, self.labels['primary', address])
        support = exact.get(target, set()) | interior.get(target, set())
        everything = set().union(*exact.values(), *interior.values())
        return len(support), len(everything)

    def report(self):
        """What seed.py reads of these matches."""
        functions = [[i.kind, i.address, i.name, i.module, i.size, i.status, i.method, i.other, i.other_size,
                      round(i.similarity, 3), i.summary] for i in self.by_region['primary']]
        new = [[i.other, i.other_size, i.summary] for i in self.results['primary'] if i.status == 'new']
        labels = []
        for (_, address), (other, text, how) in sorted(self.label_target.items()):
            label = self.labels['primary', address]
            agree, total = (0, 0) if how.startswith('table') else self.agreement(address, other)
            labels.append([address, label.name, label.type, other, how, agree, total])
        return {'functions': functions, 'new': new, 'labels': labels}


def match(base, work):
    (work / (base + '.json')).write_text(json.dumps(PrototypeSeeding(base).report(), indent=0))
    return base


def main(argv):
    work = pathlib.Path(argv[0])
    work.mkdir(parents=True, exist_ok=True)
    seed_names.IMAGE_NAMES[FOLDER] = ('58501A prototype', 'Fiji_EGE')
    with concurrent.futures.ProcessPoolExecutor(JOBS) as pool:
        for done in pool.map(match, argv[1:] or BASES, [work] * len(argv[1:] or BASES)):
            print(done, flush=True)


if __name__ == '__main__':
    main(sys.argv[1:])
