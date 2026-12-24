"""Writes the tables of the 58501A prototype's image that its code reads,
under prototype/58501a/analysis/; with --check, fails where a file is not
what the image gives.

    python3 -I third_party/firmware/prototype/58501a/tools/tables.py [--check]

- oncore.tsv: the GPS messages at oncore_messages (0x47162), by request
  code: the message's letters, its reply's length and kind, and its
  encoders and decoders.
- scripts.tsv: the scripts of messages the GPS task sends, each step its
  message, set or query, and its first argument's bytes.
- configuration-block.tsv: where each setting lies in a configuration
  block (0x17338's tables), its bounds, its RAM and its value in the dump's
  valid slot and in the defaults at 0x15e88.
"""

import pathlib
import struct
import sys

ROOT = pathlib.Path(__file__).resolve().parents[5]
ANALYSIS = ROOT / 'third_party/firmware/prototype/58501a/analysis'
FOLDER = ROOT / 'third_party/firmware/images/58501a-prototype'
IMAGE = (FOLDER / '58501a-fiji_ege.bin').read_bytes()
EEPROM = (FOLDER / '58501a-eeprom.bin').read_bytes()
MESSAGES, MESSAGE_SIZE, MESSAGE_COUNT = 0x47162, 0x34, 45
SCRIPTS = (('reset', 0x3A, 0x47CD8), ('start', 0x3B, 0x47C90), ('selftest', 0x3C, 0x47D50), ('quiet', 0x3D, 0x47D5C),
           ('query', 0x3E, 0x47D70))
NUMBERS, NUMBER_COUNT = 0x17718, 8
CHOICES, CHOICE_COUNT = 0x17738, 6
BLOCK_WORDS = 0x10
SLOT = 0x80
NV_RAM, NV_DEFAULTS = 0x1012C8, 0x15E88
WHAT = {0x1012EA: 'time zone, hours; no code uses it', 0x1012CA: 'elevation mask, degrees', 0x1012CE: 'antenna delay',
        0x1012F2: "leap second: the minute's last second", 0x1012EE: 'leap second: its date',
        0x1012DA: 'position: latitude and longitude, mas, and height, cm', 0x1012E6: 'satellites ignored',
        0x1012D2: 'output delay, s', 0x1012F7: 'console: pForth in place of SCPI', 0x1012F8: 'debug messages',
        0x1012D8: 'position hold', 0x1012D9: 'no code uses it', 0x1012D6: 'output frequency: 0 100, 1 300, 2 600 Hz',
        0x1012F6: 'leap second pending'}


def long(at, signed=False):
    return int.from_bytes(IMAGE[at:at + 4], 'big', signed=signed)


def text(at):
    return IMAGE[at:IMAGE.index(b'\0', at)].decode()


def names():
    found = {}
    for line in (ANALYSIS / 'names.tsv').read_text().splitlines():
        fields = line.split('\t')
        if not line.startswith('#') and fields[1] in ('function', 'label'):
            found.setdefault(int(fields[0], 16), fields[2])
    return found


def oncore(named):
    rows = ['code\tmessage\treply_length\treply_kind\tencoders\tdecoders']
    for code in range(MESSAGE_COUNT):
        at = MESSAGES + code * MESSAGE_SIZE
        if long(at) == 0:
            continue
        encoders = [long(at + 4 + 4 * i) for i in range(4)]
        decoders = [(long(at + 0x1C + 8 * i), long(at + 0x20 + 8 * i)) for i in range(3)]
        length, kind = struct.unpack('>HB', IMAGE[at + 0x18:at + 0x1B])
        rows.append('0x%02x\t%s\t%d\t%d\t%s\t%s' % (
            code, text(long(at)), length, kind, ' '.join(named.get(e, '0x%x' % e) for e in encoders if e),
            ' '.join('%s:0x%x' % (named.get(d, '0x%x' % d), to) for d, to in decoders if d)))
    return rows


def message(code):
    pointer = long(MESSAGES + code * MESSAGE_SIZE) if 0 <= code < MESSAGE_COUNT else 0
    return text(pointer) if pointer else ''


def scripts():
    rows = ['script\trequest\tstep\tmessage\tquery\targument']
    for name, code, at in SCRIPTS:
        step = 0
        while long(at):
            entry = long(at)
            rows.append('%s\t0x%x\t%d\t%s\t%d\t%s' % (name, code, step, message(IMAGE[entry]), IMAGE[entry + 1],
                                                    '' if IMAGE[entry + 1] else str(long(entry + 2, True))))
            at, step = at + 4, step + 1
    return rows


def block():
    """The packing nv_save (0x1734a) and nv_load_slot (0x1759a) share: most
    significant bit first into longs, a field never crossing one."""
    rows = ['offset\tbit\twidth\tsetting\tram\tminimum\tmaximum\tdump\tdefault']
    word, bit = 0, 0
    fields = [(long(NUMBERS + 4 * i), True) for i in range(NUMBER_COUNT)]
    fields += [(long(CHOICES + 4 * i), False) for i in range(CHOICE_COUNT)]
    for descriptor, number in fields:
        last, width = struct.unpack('bb', IMAGE[descriptor + 1:descriptor + 3])
        cell = long(descriptor + (0x14 if number else 8))
        real = number and IMAGE[descriptor + 0x24] == 0
        for index in range(last + 1):
            if bit + abs(width) > 32:
                word, bit = word + 1, 0
            at = SLOT + BLOCK_WORDS + 4 * word
            value = int.from_bytes(EEPROM[at:at + 4], 'big') >> (32 - bit - abs(width)) & ((1 << abs(width)) - 1)
            if width < 0 and value >> (abs(width) - 1) or number and abs(width) == 32 and cell == 0x1012DA and value >> 31:
                value -= 1 << abs(width)
            size = 4 if number else 1
            start = NV_DEFAULTS + cell - NV_RAM + index * size
            default = int.from_bytes(IMAGE[start:start + size], 'big')
            if real:
                value, default = (struct.unpack('>f', v.to_bytes(4, 'big'))[0] for v in (value, default))
            low, high = '', str(IMAGE[descriptor + 3])
            if number:
                low, high = (long(long(descriptor + o) + 4 * index, cell in (0x1012EA, 0x1012DA)) for o in (4, 8))
                if real:
                    low, high = ('%g' % struct.unpack('>f', (v & 0xFFFFFFFF).to_bytes(4, 'big')) for v in (low, high))
            what = WHAT[cell] + ('' if last == 0 else ' [%d]' % index)
            shown = [str(v) for v in (low, high, value, default)]
            if cell == 0x1012EE:
                shown = ['%d-%02d-%02d' % (v >> 16, v >> 8 & 0xFF, v & 0xFF) for v in (low, high, value, default)]
            rows.append('+0x%x\t%d\t%d\t%s\t0x%x\t%s' % (BLOCK_WORDS + 4 * word, 31 - bit, width, what, cell + index * size,
                                                       '\t'.join(shown)))
            bit += abs(width)
    return rows


def main(argv):
    named = names()
    stale = 0
    for name, rows in (('oncore.tsv', oncore(named)), ('scripts.tsv', scripts()), ('configuration-block.tsv', block())):
        path, content = ANALYSIS / name, '# tools/tables.py writes this file\n' + '\n'.join(rows) + '\n'
        if argv == ['--check']:
            if not path.exists() or path.read_text() != content:
                stale += 1
                print('%s is not what the image gives' % path.relative_to(ROOT))
        else:
            path.write_text(content)
    return 1 if stale else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
