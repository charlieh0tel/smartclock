# /// script
# requires-python = ">=3.11"
# dependencies = ["capstone==5.0.9"]
# ///
"""Finds the code of the Z3809A prototype's image that is left out of its
analysis, and writes the masked image every later step reads in its place.

    uv run -q left_out.py --handlers HANDLERS.txt --scpi-tree TREE.tsv \\
        --words WORDS.txt [--loop-only LOOP.tsv --matches DIFF.tsv] \\
        IMAGE.bin MASKED.bin > left-out.tsv

Left out are the pllp task and the status screen, by their extents in the
image's own tables, never by their code: from the start root_task gives
psos_start for pllp to the start it gives for gpsm, less PUBLISHED, and the
handlers dump-scpi gives :SYSTem:STATus and :SYSTem:STATus:LENGth, each to
the next address known from elsewhere.  The rest is walked from the vector
tables, the other SCPI handlers, the parameters' functions, the pForth
words and the pointers in the tables that code names, one instruction at
a time, never into a left out extent: code no walk reaches is called from
the left out code alone, or from nothing, and is left out too, unread.

With --loop-only and --matches, an unreached range outside the loop's own
region is kept when no function of a production image that its loop or its
screen alone calls can lie there, by the order of the functions about it.

The masked image is the image with every left out byte zero but for an rts
at each address the walked code calls there.  A row of the TSV is a left
out range: start, end, why, and for an entry its callers.
"""

import argparse
import collections
import pathlib
import re
import struct
import sys

import capstone
from capstone import m68k

# the primary's code, its data between the two runs of it, by the walk
CODE = ((0x10400, 0x4fe9c), (0x5b000, 0x60000))
PRIMARY_VECTORS = 0x10000
VECTORS = 256
# root_task's starts of pllp and gpsm: the pea of each's address
PLLP_START = 0x13148
GPSM_START = 0x1312c
# the code docs/firmware/z3809a.md already gives, reached from vector 82,
# the counter and the GPS receiver's monitor
PUBLISHED = (0x479b0, 0x47c2e)
PUBLISHED_STARTS = (0x47a12, 0x47a54, 0x47ac0, 0x47b00, 0x47b16, 0x47b34, 0x47b7c)
# the FPGA's bitstream and its readback mask, data among the code
BITSTREAM = (0x1fd4a, 0x21b7c)
STATUS_PATHS = (':SYSTem:STATus', ':SYSTem:STATus:LENGth')
# record_checksum, which the settings and records call: the start after
# the last handler
AFTER_LAST_HANDLER = 0x2f1f8
# a console word's code, which this project does not read
SKIPPED_STARTS = {0x1b20a}
PEA_ABSOLUTE = b'\x48\x79'
JSR_ABSOLUTE, JSR_RELATIVE, BSR_WORD = 0x4eb9, 0x4eba, 0x6100
RTS = b'\x4e\x75'
# a routine called through an address register, and the load of one
CALLED_REGISTER = re.compile(r'^\((a[0-6])\)$')
LOADED_REGISTER = re.compile(r'^(?:movea?\.l #|lea(?:\.l)? )\$([0-9a-f]+)(?:\.l)?, (a[0-6])$')
PROLOGUES = (b'\x4e\x56', b'\x48\xe7')
RETURNS = (b'\x4e\x75', b'\x4e\x73')
ENDS = {'rts', 'rte', 'rtr', 'rtd', 'jmp', 'bra', 'illegal', 'stop'}
CALLS = {'jsr', 'bsr'}
# the longest table of pointers read from an address the code names
TABLE_LIMIT = 0x1000
SWITCH_ENTRIES = 256
SHORT_BRANCH = 0x60
# curv_task to pllp_task: what is unreached here is the loop's
LOOP_REGION = (0x417fc, 0x4709c)
LONGEST_TEXT = 256
DOUBLE_SIZE = 8
NAMED_DATA = 'unreached, holds data'


def u32(data, at):
    return struct.unpack_from('>I', data, at)[0]


def in_code(address):
    return address % 2 == 0 and any(low <= address < high for low, high in CODE)


class Walk:
    """The code reached from a set of roots: size of each instruction by
    address, who calls or names each target, and the calls into the left
    out extents."""

    def __init__(self, image, left_out):
        self.image = image
        self.left_out = left_out
        self.sizes = {}
        self.callers = collections.defaultdict(set)
        self.blocked = collections.defaultdict(set)
        self.data = {}
        self.bad = {}
        self.starts = set()
        self.tabled = []
        self.decoder = capstone.Cs(capstone.CS_ARCH_M68K,
                                   capstone.CS_MODE_BIG_ENDIAN | capstone.CS_MODE_M68K_040)
        self.decoder.detail = True

    def is_left_out(self, address):
        return any(low <= address < high for low, high in self.left_out)

    def add(self, address, source, queue, start=True):
        if not in_code(address):
            return
        if self.is_left_out(address):
            self.blocked[address].add(source)
            return
        if start:
            self.callers[address].add(source)
            self.starts.add(address)
        queue.append((address, source))

    def looks_like_start(self, address):
        """Whether the bytes at a pointer's target open a function: a
        prologue, or code, not text, after a return."""
        if not in_code(address) or self.is_left_out(address):
            return False
        if self.image[address:address + 2] in PROLOGUES or address in self.starts:
            return True
        text = self.image[address:address + 64].split(b'\0', 1)[0]
        is_text = len(text) >= 3 and all(c in b'\t\n\r\x1b' or 32 <= c < 127 for c in text)
        return (self.image[address - 2:address] in RETURNS and not is_text
                and self.image[address] != 0
                and next(self.decoder.disasm(self.image[address:address + 24], address, 1),
                         None) is not None)

    def code(self, queue):
        while queue:
            at, source = queue.pop()
            previous = []
            while in_code(at) and at not in self.sizes:
                if self.is_left_out(at):
                    self.blocked[at].add(source)
                    break
                found = next(self.decoder.disasm(self.image[at:at + 24], at, 1), None)
                if found is None or found.id == 0:
                    self.bad[at] = source
                    break
                self.sizes[at] = found.size
                previous.append(found)
                if self.operands(found, previous, queue):
                    break
                at += found.size

    def operands(self, instruction, previous, queue):
        """Follows an instruction's targets; whether it ends its run."""
        name = instruction.mnemonic.split('.')[0]
        here = instruction.address
        targets = []
        for operand in instruction.operands:
            if operand.type == m68k.M68K_OP_BR_DISP:
                targets.append(here + 2 + operand.br_disp.disp)
            elif operand.type == m68k.M68K_OP_MEM:
                if operand.address_mode in (m68k.M68K_AM_ABSOLUTE_DATA_LONG,
                                            m68k.M68K_AM_ABSOLUTE_DATA_SHORT):
                    targets.append(self.absolute(instruction))
                elif operand.address_mode == m68k.M68K_AM_PCI_DISP:
                    targets.append(here + 2 + operand.mem.disp)
                elif operand.address_mode == m68k.M68K_AM_PCI_INDEX_8_BIT_DISP and name == 'jmp':
                    self.switch(here + 2 + operand.mem.disp, previous, queue)
            elif operand.type == m68k.M68K_OP_IMM and instruction.size >= 6:
                targets.append(operand.imm & 0xffffffff)
        is_branch = (name[0] == 'b' and name not in ('bset', 'bclr', 'btst', 'bchg', 'bkpt')
                     or name.startswith('db') and len(name) <= 4)
        called = CALLED_REGISTER.search(instruction.op_str) if name in CALLS else None
        if called:
            for earlier in reversed(previous[:-1]):
                loaded = LOADED_REGISTER.match('%s %s' % (earlier.mnemonic, earlier.op_str))
                if loaded and loaded.group(2) == called.group(1):
                    self.add(int(loaded.group(1), 16), here, queue)
                    break
        for target in targets:
            if target is None:
                continue
            if name in CALLS or name == 'jmp':
                self.add(target, here, queue)
            elif is_branch:
                self.add(target, here, queue, start=False)
            elif 0x400 <= target < len(self.image):
                self.data.setdefault(target, here)
        return name in ENDS

    def absolute(self, instruction):
        """The absolute address an instruction's last long or word holds."""
        text = instruction.op_str
        found = re.search(r'(?<![#\w])\$([0-9a-f]+)(?:\.[wl])?(?![\w(])', text)
        return int(found.group(1), 16) if found else None

    def switch(self, base, previous, queue):
        """A jmp into code by an index: through the table of words at its
        base, offsets from there, or into a run of short branches."""
        here = previous[-1].address
        if self.image[base] == SHORT_BRANCH:
            while self.image[base] == SHORT_BRANCH:
                self.add(base, here, queue, start=False)
                base += 2
            return
        lowest = base + SWITCH_ENTRIES * 2
        at = base
        while at < lowest:
            target = base + struct.unpack_from('>h', self.image, at)[0]
            if target % 2 or not in_code(target):
                break
            if target > at:
                lowest = min(lowest, target)
            self.add(target, here, queue, start=False)
            at += 2
        self.tabled.append((base, at))

    def tables(self):
        """The function pointers in the tables the code reached names, and
        the functions whose addresses it takes."""
        queue = []
        named = sorted(self.data)
        for index, start in enumerate(named):
            if self.looks_like_start(start) and start not in self.sizes:
                self.add(start, self.data[start], queue)
                continue
            if start in self.sizes or start % 2:
                continue
            stop = min(start + TABLE_LIMIT, len(self.image) - 4,
                       named[index + 1] if index + 1 < len(named) else len(self.image))
            for at in range(start, stop, 2):
                target = u32(self.image, at)
                if in_code(at):
                    # data among the code: only while it is pointers
                    if not 0x10000 <= target < 0x80000:
                        break
                if self.is_left_out(target) and in_code(target):
                    self.blocked[target].add(at)
                elif self.looks_like_start(target) and target not in self.sizes:
                    self.add(target, at, queue)
        return queue


def table_roots(arguments, image):
    """Every address the image's own tables give, but the left out."""
    roots = [(u32(image, PRIMARY_VECTORS + 4 * n), 'vector %d' % n) for n in range(1, VECTORS)]
    status, skipped = [], set()
    for line in arguments.handlers.read_text().splitlines():
        path, *addresses = line.split()
        for address in (int(a, 16) for a in addresses if a != '-'):
            (status if path in STATUS_PATHS else roots).append((address, path))
    for line in arguments.words.read_text().splitlines():
        dictionary, word, address = line.split()
        if int(address, 16) in SKIPPED_STARTS:
            skipped.add(int(address, 16))
        else:
            roots.append((int(address, 16), 'word ' + word))
    for line in arguments.scpi_tree.read_text().splitlines():
        if not line.startswith('#'):
            address, *_, name = line.split('\t')[:3]
            roots.append((int(address, 16), 'data ' + name))
    return roots, status, skipped


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n', 1)[0])
    parser.add_argument('--handlers', type=pathlib.Path, required=True)
    parser.add_argument('--scpi-tree', type=pathlib.Path, required=True)
    parser.add_argument('--words', type=pathlib.Path, required=True)
    parser.add_argument('--starts', type=pathlib.Path, help='write the starts reached here')
    parser.add_argument('--loop-only', type=pathlib.Path, help="loop_only.py's list")
    parser.add_argument('--matches', type=pathlib.Path,
                        help="image_diff.py's of the image masked without this")
    parser.add_argument('image', type=pathlib.Path)
    parser.add_argument('masked', type=pathlib.Path)
    arguments = parser.parse_args()
    image = arguments.image.read_bytes()
    for at in (PLLP_START, GPSM_START):
        if image[at:at + 2] != PEA_ABSOLUTE:
            sys.exit('left_out.py: no pea at 0x%x' % at)
    pllp, gpsm = u32(image, PLLP_START + 2), u32(image, GPSM_START + 2)
    roots, status, skipped = table_roots(arguments, image)
    roots += [(a, 'docs/firmware/z3809a.md') for a in PUBLISHED_STARTS]
    left_out = {a for a, _ in status}
    roots = [(a, source) for a, source in roots if a not in left_out]
    handlers = sorted({a for a, _ in roots if in_code(a)})
    extents = [(pllp, PUBLISHED[0]), (PUBLISHED[1], gpsm)]
    # the last handler's end is the start of the routine a caller elsewhere names
    ends = sorted(handlers + [AFTER_LAST_HANDLER])
    extents += [(a, next(end for end in ends if end > a)) for a in left_out | skipped]

    walk = Walk(image, extents)
    queue = []
    for address, source in roots:
        if source.startswith('data '):
            walk.data.setdefault(address, source)
        else:
            walk.add(address, source, queue)
    while queue:
        walk.code(queue)
        queue = walk.tables()

    reached = bytearray(len(image))
    for at, size in walk.sizes.items():
        reached[at:at + size] = b'\1' * size
    for start, end in walk.tabled:
        reached[start:end] = b'\1' * (end - start)
    reached[BITSTREAM[0]:BITSTREAM[1]] = b'\1' * (BITSTREAM[1] - BITSTREAM[0])
    report(arguments, image, walk, extents, reached)


def datum_size(image, at):
    """How many bytes of data code names at an address are kept: a
    string to its NUL, else a double's."""
    text = image[at:at + LONGEST_TEXT].split(b'\0', 1)[0]
    is_text = len(text) >= 1 and all(c in b'\t\n\r\x1b' or 32 <= c < 127 for c in text)
    return len(text) + 1 if is_text else DOUBLE_SIZE


def is_loops(arguments, low, high):
    """Whether an unreached range may hold what only the left out code
    calls: a function of LOOP_ONLY's lies, in the base, between the
    counterparts of the matched functions on the range's two sides."""
    if PUBLISHED[0] <= low and high <= PUBLISHED[1]:
        return False
    if arguments.matches is None or LOOP_REGION[0] <= low < LOOP_REGION[1]:
        return True
    matched = []
    for line in arguments.matches.read_text().splitlines():
        cells = line.split('\t')
        if cells[0] == 'primary' and cells[1] == 'function' and \
                cells[2] in ('identical', 'relocated') and int(cells[8], 16) >= CODE[0][0]:
            matched.append((int(cells[8], 16), int(cells[4], 16)))
    before = max((m for m in matched if m[0] < low), default=(0, 0))[1]
    after = min((m for m in matched if m[0] >= high), default=(0, 1 << 32))[1]
    base = [int(line.split('\t')[0], 16)
            for line in arguments.loop_only.read_text().splitlines()[1:]]
    return any(before < address < after for address in base)


def report(arguments, image, walk, extents, reached):
    masked = bytearray(image)
    print('# start\tend\twhy\tcalled from')
    ranges = [(low, high, 'table') for low, high in extents]
    named = sorted(walk.data)
    for low, high in CODE:
        at = low
        while at < high:
            if reached[at] or any(a <= at < b for a, b in extents):
                at += 1
                continue
            stop = at
            while stop < high and not reached[stop] and not any(a <= stop < b for a, b in extents):
                stop += 1
            is_named = any(at <= n < stop for n in named)
            if is_loops(arguments, at, stop):
                ranges.append((at, stop, NAMED_DATA if is_named else 'unreached'))
            at = stop
    for low, high, why in sorted(ranges):
        print('0x%x\t0x%x\t%s\t' % (low, high, why))
        masked[low:high] = bytes(high - low)
        for at in named if why == NAMED_DATA else ():
            if low <= at < high:
                end = min(high, at + datum_size(image, at))
                masked[at:end] = image[at:end]
    # calls from code kept but not walked
    masked_ranges = [(low, high) for low, high, _ in ranges]
    for low, high in CODE:
        for at in range(low, high - 4, 2):
            if any(a <= at < b for a, b in masked_ranges):
                continue
            word = struct.unpack_from('>H', image, at)[0]
            if word == JSR_ABSOLUTE:
                target = u32(image, at + 2)
            elif word in (JSR_RELATIVE, BSR_WORD):
                target = at + 2 + struct.unpack_from('>h', image, at + 2)[0]
            else:
                continue
            if target % 2 == 0 and any(a <= target < b for a, b in masked_ranges):
                walk.blocked[target].add(at)
    for address, sources in sorted(walk.blocked.items()):
        masked[address:address + 2] = RTS
        print('0x%x\t\tentry\t%s' % (address, ' '.join(
            s if isinstance(s, str) else '0x%x' % s for s in sorted(sources, key=str))))
    for address, source in sorted(walk.bad.items()):
        print('left_out.py: no instruction at 0x%x, from %s' % (address, source), file=sys.stderr)
    arguments.masked.write_bytes(masked)
    if arguments.starts:
        arguments.starts.write_text(''.join('0x%x\n' % s for s in sorted(walk.starts)))
    print('left_out.py: %d functions reached, %d instructions' % (len(walk.starts), len(walk.sizes)),
          file=sys.stderr)


if __name__ == '__main__':
    main()
