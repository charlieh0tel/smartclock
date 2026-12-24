# /// script
# requires-python = ">=3.11"
# ///
"""Decodes the settings the Z3809A prototype keeps in its EEPROM's two slots,
as nv_save (0x31090) packs them and nv_load_slot (0x31318) reads them.

    python3 -I settings.py > analysis/settings.tsv

The image's two tables name a descriptor for each setting, in the order
packed, and each descriptor gives where its values are kept and how many
bits each takes, below 0 for a signed one.  A slot is 128 bytes: a tag,
"CQ"; the sum of bytes 8 to 127, and its complement; a sequence number; the
first 8 bytes of the revision; and the values, a long at a time, first
value highest, none split between two longs, the rest erased.  A row gives
a value's place in nv_settings, its descriptor, its width, its default
and each slot's.  The stored positions are not printed.

Fails if a slot's checksum is not its bytes', if a slot holds more than
the settings, or if two settings are kept in one place.
"""

import argparse
import pathlib
import struct
import sys

HERE = pathlib.Path(__file__).resolve().parent
IMAGES = HERE.parents[3] / 'third_party/firmware/images/z3809a-prototype'
# nv_save's tables: address, entries, and where a descriptor keeps its
# values' address and how many bytes a value takes in RAM
NUMERIC = (0x314b4, 19, 22, 4)
SETTING = (0x31500, 17, 12, 1)
LAST_INDEX_AT, WIDTHS_AT = 1, 2
SETTINGS, SETTINGS_SIZE = 0x101d3e, 0xb7
DEFAULTS = 0x2f330
SLOTS, SLOT_SIZE, PACKED_AT, LONG_BITS = (0xc0, 0x140), 128, 16, 32
TAG = b'CQ'
WITHHELD = 'scpi_param_SOURce_GPSystem_POSition'
FLOATS = ('scpi_param_SOURce_ROSCillator_LIMit_THReshold', 'scpi_param_SOURce_ROSCillator_HOLDover_LIMit_THReshold')


def names(path):
    found = {}
    for line in path.read_text().splitlines():
        cells = line.split('\t')
        if not line.startswith('#') and cells[1] == 'label' and '::' not in cells[0]:
            found[int(cells[0], 16)] = cells[2]
    return found


def values(image):
    """Every value packed, in order: descriptor, offset, bytes, width."""
    for table, entries, value_at, size in (NUMERIC, SETTING):
        for entry in range(entries):
            descriptor = struct.unpack_from('>I', image, table + 4 * entry)[0]
            last = struct.unpack_from('>b', image, descriptor + LAST_INDEX_AT)[0]
            widths = struct.unpack_from('>I', image, descriptor + WIDTHS_AT)[0]
            kept = struct.unpack_from('>I', image, descriptor + value_at)[0] - SETTINGS
            for index in range(last + 1):
                yield (descriptor, index if last else None, kept + size * index, size,
                       struct.unpack_from('>b', image, widths + index)[0])


def unpack(slot, layout):
    longs = struct.unpack_from('>%dI' % ((SLOT_SIZE - PACKED_AT) // 4), slot, PACKED_AT)
    at, used = 0, 0
    for *_, width in layout:
        bits = abs(width)
        if used + bits > LONG_BITS:
            at, used = at + 1, 0
        used += bits
        value = longs[at] >> (LONG_BITS - used) & (1 << bits) - 1
        yield value - (1 << bits) if width < 0 and value >> bits - 1 else value
    if any(long != 0xffffffff for long in longs[at + 1:]):
        sys.exit('settings.py: a slot has more than its settings')


def shown(name, value):
    if name == WITHHELD:
        return 'withheld'
    if name in FLOATS:
        return '%g' % struct.unpack('>f', struct.pack('>I', value))[0]
    return str(value)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--names', type=pathlib.Path, default=HERE / 'analysis/names.tsv')
    arguments = parser.parse_args()
    image = (IMAGES / 'z3809a-ital_r_06.bin').read_bytes()
    eeprom = (IMAGES / 'z3809a-eeprom.bin').read_bytes()
    known = names(arguments.names)
    layout = list(values(image))
    kept = sorted((offset, size) for _, _, offset, size, _ in layout)
    if any(a + size > b for (a, size), (b, _) in zip(kept, kept[1:])) or kept[-1][0] + kept[-1][1] > SETTINGS_SIZE:
        sys.exit('settings.py: two settings are kept in one place, or outside nv_settings')
    slots = []
    for start in SLOTS:
        slot = eeprom[start:start + SLOT_SIZE]
        total = sum(slot[8:]) & 0xff
        if slot[2:4] != bytes([total, ~total & 0xff]):
            sys.exit('settings.py: the checksum of the slot at 0x%x is not its bytes\'' % start)
        slots.append((slot, list(unpack(slot, layout))))
    print('# nv_settings\tdescriptor\tbits\tdefault\t' + '\t'.join(
        '0x%x: %s, sequence %d' % (start, 'valid' if slot[:2] == TAG else 'erased, its tag 0x%s' % slot[:2].hex(),
                                   struct.unpack_from('>I', slot, 4)[0])
        for start, (slot, _) in zip(SLOTS, slots)))
    for number, (descriptor, index, offset, size, width) in enumerate(layout):
        name = known.get(descriptor, '0x%x' % descriptor)
        default = int.from_bytes(image[DEFAULTS + offset:DEFAULTS + offset + size], 'big', signed=width < 0)
        print('\t'.join(['+0x%02x' % offset, name + ('' if index is None else '[%d]' % index), str(width),
                         shown(name, default), *(shown(name, slot[1][number]) for slot in slots)]))


if __name__ == '__main__':
    main()
