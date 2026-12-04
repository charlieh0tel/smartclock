# /// script
# requires-python = ">=3.11"
# ///
"""Proves an edit to the firmware's C leaves the images' code unchanged:
compiles each image's export, decompiled/IMAGE/IMAGE.c with the
hand-written C it includes, as check-decompiled does, at BASE and at the
working tree, and compares the two objects.

    DECOMPILED_CFLAGS='...' python3 tools/firmware/unchanged_check.py \\
        [--evidence] WORK BASE IMAGE...

BASE's third_party/firmware/ C comes from git archive into WORK, which
also keeps both trees' objects, and is removed after.  Both are compiled
with the working tree's DECOMPILED_CFLAGS, from their own
third_party/firmware/, by the same relative path.  The object has no
debug information and its file symbol is the source's base name alone,
so its bytes do not depend on where the tree is: two objects are the
same file or they differ in what was compiled.  Two objects that differ
pass if the difference is proved to be one of these, or several:

- names: a symbol's or a section's, and the string tables that hold
  them;
- symbol order: the symbol table's entries in another order, each the
  same but for its name, and each relocation naming the same symbol, by
  what it is rather than by its index;
- unused data removed (or added): one or more ranges of bytes cut from
  a data section, each a whole number of the section's alignment so
  that what follows keeps its own, every other section the same; no
  relocation refers into a range, nor a symbol kept lies in one; the
  only symbols in a range are local ones removed with it, and the only
  relocations those patching its bytes; every symbol and relocation
  target past a range moved by exactly the bytes cut before it, and
  every relocation otherwise the same.  An address where a range starts
  is inside it, unless a kept symbol ends there, when it is read as one
  past that symbol and stays where it was; each such reference is
  printed;
- unused data removed (or added), absorbed by padding: the same, but
  for a range fewer bytes than the section's alignment, the bytes past
  it slid down by its size up to where the other object has that many
  zero bytes of padding, which end before more bytes, on a boundary of
  the least power of two above the size, from where every byte, symbol and
  relocation target is where it was; no symbol or relocation straddles
  that end.

Anything else differs, and the first difference not explained is
printed.  Each verdict is printed with each range cut: its section, its
start and size in the object that has it, the symbols in it, where the
padding absorbing it starts, and its bytes; --evidence prints the rest
of the proof as well: every rename, the fewest symbols whose moving
explains the order, and how many symbols and relocations each range
moved.

make check-unchanged runs it.  Needs git and m68k-linux-gnu gcc.
Prints each image's verdict; exits nonzero if any image's object
differs, or an image has no export at BASE.
"""

import argparse
import bisect
import concurrent.futures
import itertools
import os
import shlex
import shutil
import struct
import subprocess
import sys
from collections import defaultdict
from dataclasses import dataclass, field, fields, replace

from decompiled_check import TOOLS

# What git archive takes from BASE: the export, the hand-written C and
# the headers it includes.
FIRMWARE = "third_party/firmware"
SOURCES = ("decompiled", "rewritten", "include")
# ELF32 big-endian, the m68k's: the file header after e_ident, a section
# header, a symbol and a relocation with its addend, each field in order
# (the ELF specification).
IDENT_SIZE = 16
HEADER = struct.Struct(">HHIIIIIHHHHHH")
SECTION = struct.Struct(">IIIIIIIIII")
SYMBOL = struct.Struct(">IIIBBH")
RELOCATION = struct.Struct(">IIi")
# The file header's e_shoff, e_shnum and e_shstrndx.
HEADER_SECTIONS_OFFSET = 5
HEADER_SECTION_COUNT = 11
HEADER_SECTION_NAMES = 12
# Section types: the program's bytes, the one kind cut from, a symbol
# table, a string table, relocations with addends, and one with no bytes
# in the file.
SHT_PROGBITS = 1
SHT_SYMTAB = 2
SHT_STRTAB = 3
SHT_RELA = 4
SHT_NOBITS = 8
# A relocation's r_info: its symbol's index above its type's byte.
RELOCATION_TYPE_BITS = 8
# The bytes each m68k relocation type patches: R_68K_32, _16, _8 and
# their PC-relative forms (binutils' include/elf/m68k.h, elf32-m68k.c's
# howto table).
RELOCATION_FIELD_SIZES = {1: 4, 2: 2, 3: 1, 4: 4, 5: 2, 6: 1}
# A section flag: the section holds instructions, never cut.
SHF_EXECINSTR = 0x4
# A symbol's st_info: its binding above its type's four bits; a local
# binding, and the type of a section's own symbol, whose value is the
# section's start.
SYMBOL_TYPE_BITS = 4
STB_LOCAL = 0
STT_SECTION = 3
# How many placements of the ranges, where the bytes would let a range
# start earlier, are tried; and how many of a range's bytes are printed
# without --evidence.
PLACEMENTS_TRIED = 256
BYTES_SHOWN = 16


@dataclass(frozen=True)
class Section:
    """A section header's fields but where its name and bytes sit in the
    file, its name, and its bytes (none for SHT_NOBITS)."""
    name: str
    type: int
    flags: int
    addr: int
    size: int
    link: int
    info: int
    addralign: int
    entsize: int
    body: bytes


@dataclass(frozen=True)
class Symbol:
    """A symbol table entry, its name read from the string table."""
    name: str
    value: int
    size: int
    info: int
    other: int
    shndx: int


@dataclass(frozen=True)
class Relocation:
    """An SHT_RELA entry, r_info split into its symbol's index and type."""
    offset: int
    symbol: int
    type: int
    addend: int


@dataclass(frozen=True)
class Object:
    """An ELF object as the comparison reads it: the file header's fields
    but e_shoff, where the section headers sit; its sections, by index;
    its symbol table's symbols, by index; and each SHT_RELA section's
    relocations, by the section's index."""
    ident: bytes
    header: tuple
    sections: tuple[Section, ...]
    symbols: tuple[Symbol, ...]
    relocations: dict[int, tuple[Relocation, ...]]


def string(table: bytes, offset: int) -> str:
    return table[offset:table.index(b"\0", offset)].decode()


def parse(data: bytes) -> Object:
    header = list(HEADER.unpack_from(data, IDENT_SIZE))
    sections_offset, count = header[HEADER_SECTIONS_OFFSET], header[HEADER_SECTION_COUNT]
    fields = [SECTION.unpack_from(data, sections_offset + index * SECTION.size) for index in range(count)]
    bodies = [b"" if kind == SHT_NOBITS else data[offset:offset + size]
              for _, kind, _, _, offset, size, *_ in fields]
    names = bodies[header[HEADER_SECTION_NAMES]]
    sections = tuple(Section(string(names, name), kind, flags, addr, size, link, info, align, entsize, body)
                     for (name, kind, flags, addr, _, size, link, info, align, entsize), body
                     in zip(fields, bodies))
    symbols = ()
    relocations = {}
    for index, section in enumerate(sections):
        if section.type == SHT_SYMTAB:
            names = sections[section.link].body
            symbols = tuple(Symbol(string(names, name), *rest)
                            for name, *rest in SYMBOL.iter_unpack(section.body))
        elif section.type == SHT_RELA:
            relocations[index] = tuple(
                Relocation(offset, info >> RELOCATION_TYPE_BITS, info & ((1 << RELOCATION_TYPE_BITS) - 1), addend)
                for offset, info, addend in RELOCATION.iter_unpack(section.body))
    header[HEADER_SECTIONS_OFFSET] = None
    return Object(data[:IDENT_SIZE], tuple(header), sections, symbols, relocations)


def export(image: str) -> str:
    return f"decompiled/{image}/{image}.c"


def compile_object(tree: str, image: str, cflags: list[str], obj: str) -> str | None:
    """The image's export at tree compiled to obj; gcc's errors, if any."""
    result = subprocess.run([TOOLS + "gcc", *cflags, "-c", "-o", os.path.abspath(obj), export(image)],
                            cwd=os.path.join(tree, FIRMWARE), capture_output=True, text=True)
    return result.stderr if result.returncode else None


class Unexplained(Exception):
    """The first difference between two objects the rules do not explain."""


@dataclass(frozen=True)
class Range:
    """Bytes of a section, from start, in the object that has them and
    not in the other; resume, if given, where in that object what follows
    is back at its own offset, the other's zero padding before it absorbing
    the bytes, else everything past the range moves."""
    start: int
    size: int
    resume: int | None = None

    @property
    def end(self) -> int:
        return self.start + self.size


@dataclass
class Agreement:
    """How two objects agree, and what proves it.  data is "removed" when
    the base has bytes the working tree's object lacks, "added" when the
    other way round; ranges are those bytes, by section index, in the
    object that has them, and summary and evidence the lines saying what
    was found, the second printed on request."""
    names: bool = False
    order: bool = False
    data: str | None = None
    ranges: dict[int, tuple[Range, ...]] = field(default_factory=dict)
    summary: list[str] = field(default_factory=list)
    evidence: list[str] = field(default_factory=list)

    @property
    def verdict(self) -> str:
        parts = ["names"] * self.names + ["symbol order"] * self.order
        absorbed = [cut.resume is not None for cuts in self.ranges.values() for cut in cuts]
        padding = ", absorbed by padding" if all(absorbed) else ", some absorbed by padding" if any(absorbed) else ""
        parts += [f"unused data {self.data}{padding}"] * bool(self.data)
        if not parts:
            return "identical"
        return "identical but for " + (", ".join(parts[:-1]) + " and " if parts[1:] else "") + parts[-1]


def symbol_binding(symbol: Symbol) -> int:
    return symbol.info >> SYMBOL_TYPE_BITS


def symbol_type(symbol: Symbol) -> int:
    return symbol.info & ((1 << SYMBOL_TYPE_BITS) - 1)


def moved(ranges: tuple[Range, ...], address: int) -> int | None:
    """Where address, in the object with ranges, is in the one without
    them; None if it is inside one."""
    shift = 0
    for cut in ranges:
        if address < cut.start:
            break
        if address < cut.end:
            return None
        if cut.resume is None or address < cut.resume:
            shift += cut.size
    return address - shift


def overlapping(ranges: tuple[Range, ...], start: int, size: int) -> Range | None:
    return next((cut for cut in ranges if cut.start < start + size and start < cut.end), None)


def straddling(ranges: tuple[Range, ...], start: int, size: int) -> Range | None:
    """The range whose resume falls inside start's size bytes, which
    padding would split."""
    return next((cut for cut in ranges if cut.resume is not None and start < cut.resume < start + size), None)


def without(body: bytes, ranges: tuple[Range, ...]) -> bytes:
    kept, start = [], 0
    for cut in ranges:
        kept.append(body[start:cut.start])
        start = cut.end
        if cut.resume is not None:
            kept += [body[start:cut.resume], bytes(cut.size)]
            start = cut.resume
    return b"".join(kept) + body[start:]


def common_prefix(one: memoryview, other: memoryview) -> int:
    """How many bytes one and other start with alike."""
    low, high = 0, min(len(one), len(other))
    while low < high:
        middle = (low + high + 1) // 2
        if one[low:middle] == other[low:middle]:
            low = middle
        else:
            high = middle - 1
    return low


def first_difference(one: bytes, other: bytes) -> int:
    return common_prefix(memoryview(one), memoryview(other))


def trailing_zeros(data: bytes) -> int:
    return len(data) - len(data.rstrip(b"\0"))


def absorbed(one: memoryview, other: memoryview, at: int, here: int, size: int) -> tuple[int, Range, int] | None:
    """size bytes cut from one at at, what follows slid down to here in
    other up to the latest zero padding of size bytes there, after which
    the two are back at their offsets: where other then agrees to, the
    range, and how far its resume could come earlier over zeros slid; None
    if other has no such padding."""
    slid = common_prefix(one[at + size:], other[here:])
    stretch = next((length for length in range(slid, -1, -1)
                    if len(other[here + length:here + length + size]) == size
                    and not any(other[here + length:here + length + size])), None)
    if stretch is None:
        return None
    resume = at + size + stretch
    reach = here + stretch + size + common_prefix(one[resume:], other[here + stretch + size:])
    return reach, Range(at, size, resume), trailing_zeros(bytes(one[at + size:resume]))


def found_ranges(longer: bytes, shorter: bytes, align: int) -> list[tuple[Range, int, int]]:
    """Ranges which, cut from longer, leave shorter, each with how far
    it could start earlier and cut the same bytes, and how far its
    resume could come earlier; Unexplained if no cutting leaves shorter.
    At each byte where the two part, the range is the cut after which
    they agree longest: one up to what is left of the size difference,
    or one of fewer bytes than align that padding absorbs."""
    one, other = memoryview(longer), memoryview(shorter)
    ranges = []
    at = here = 0
    left = len(longer) - len(shorter)
    while True:
        alike = common_prefix(one[at:], other[here:])
        at, here = at + alike, here + alike
        if at == len(longer) and here == len(shorter):
            return ranges
        candidates = [(here + common_prefix(one[at + size:], other[here:]), Range(at, size), 0)
                      for size in range(1, left + 1)]
        candidates += filter(None, (absorbed(one, other, at, here, size) for size in range(1, align)))
        if not candidates:
            raise Unexplained(f"byte 0x{at:x} differs")
        _, cut, settle = min(candidates, key=lambda candidate: (-candidate[0], candidate[1].resume is not None,
                                                                candidate[1].size))
        earliest = ranges[-1][0].resume or ranges[-1][0].end if ranges else 0
        slide = 0
        while at - slide > earliest and longer[at - slide - 1] == longer[at + cut.size - slide - 1]:
            slide += 1
        ranges.append((cut, slide, settle))
        if cut.resume is None:
            at, left = cut.end, left - cut.size
        else:
            here += cut.resume - at
            at = cut.resume


def placements(longer: Object, shorter: Object, found: dict[int, list[tuple[Range, int, int]]]):
    """Each way of placing the found ranges the bytes allow, those
    starting where a symbol the other object does not name starts
    first, then those keeping the section's alignment; and of those
    absorbed by padding, those resuming where a symbol starts first,
    then those resuming on the section's alignment."""
    names = {symbol.name for symbol in shorter.symbols}
    starts = {(symbol.shndx, symbol.value) for symbol in longer.symbols if symbol.name not in names}
    begins = {(symbol.shndx, symbol.value) for symbol in longer.symbols if symbol_type(symbol) != STT_SECTION}
    choices = []
    for index, ranges in found.items():
        align = max(longer.sections[index].addralign, 1)
        for cut, slide, settle in ranges:
            placed = [Range(cut.start - back, cut.size, cut.resume and cut.resume - early)
                      for back in range(slide + 1) for early in range(settle + 1)]
            placed.sort(key=lambda each: ((index, each.start) not in starts, each.start % align != 0,
                                          each.resume is not None and (index, each.resume) not in begins,
                                          (each.resume or 0) % align != 0, cut.start - each.start,
                                          (cut.resume or 0) - (each.resume or 0)))
            choices.append([(index, each) for each in placed])
    for chosen in itertools.islice(itertools.product(*choices), PLACEMENTS_TRIED):
        ranges = {index: () for index in found}
        for index, cut in chosen:
            ranges[index] += (cut,)
        yield ranges


def reordered(pairs: dict[int, int]) -> list[int]:
    """The fewest entries, by index, whose moving explains the pairs'
    order: those outside a longest run of pairs in the same order in
    both tables."""
    indices = sorted(pairs)
    tails, before = [], {}
    for index in indices:
        at = bisect.bisect_left([pairs[tail] for tail in tails], pairs[index]) if tails else 0
        before[index] = tails[at - 1] if at else None
        tails[at:at + 1] = [index]
    kept, index = set(), tails[-1] if tails else None
    while index is not None:
        kept.add(index)
        index = before[index]
    return [index for index in indices if index not in kept]


def fields_differing(one, other, skip: tuple[str, ...] = ()) -> str | None:
    for item in fields(one):
        if item.name not in skip and getattr(one, item.name) != getattr(other, item.name):
            return f"{item.name} {getattr(one, item.name)!r} and {getattr(other, item.name)!r}"
    return None


def shown(data: bytes, limit: int | None) -> str:
    text = data[:limit].hex(" ")
    return text + (" ..." if limit is not None and len(data) > limit else "")


class Proof:
    """The proof that longer, with ranges cut from its sections, is
    shorter but for names and symbol order; labels say which object is
    the base's and which the working tree's."""

    def __init__(self, longer: Object, shorter: Object, ranges: dict[int, tuple[Range, ...]],
                 labels: tuple[str, str]):
        self.longer, self.shorter, self.ranges, self.labels = longer, shorter, ranges, labels
        self.agreement = Agreement(ranges={index: cuts for index, cuts in ranges.items() if cuts})

    def run(self) -> Agreement:
        if (self.longer.ident, self.longer.header) != (self.shorter.ident, self.shorter.header):
            raise Unexplained("the file headers differ")
        self.sections()
        pairs, removed = self.symbols()
        self.relocations(pairs, removed)
        return self.agreement

    def section_name(self, index: int) -> str:
        return f"section {index} ({self.longer.sections[index].name})"

    def sections(self):
        for index, (one, other) in enumerate(zip(self.longer.sections, self.shorter.sections)):
            ranges = self.ranges.get(index, ())
            skip = ("name", "size", "body") if one.type in (SHT_STRTAB, SHT_SYMTAB, SHT_RELA) or ranges \
                else ("name",)
            skip += ("info",) * (one.type == SHT_SYMTAB)
            differing = fields_differing(one, other, skip)
            if differing:
                raise Unexplained(f"{self.section_name(index)}: {self.labels[0]}'s and {self.labels[1]}'s "
                                  f"{differing}")
            if one.name != other.name:
                self.agreement.names = True
                self.agreement.evidence.append(f"section {index}: {one.name} and {other.name}")
            if ranges:
                self.cut(index, one, other, ranges)

    def cut(self, index: int, one: Section, other: Section, ranges: tuple[Range, ...]):
        align = max(one.addralign, 1)
        for cut in ranges:
            if cut.resume is None:
                if cut.size % align:
                    raise Unexplained(f"{self.section_name(index)}: {cut.size} bytes at 0x{cut.start:x} are not a "
                                      f"whole number of its {align}-byte alignment")
                continue
            if cut.size >= align:
                raise Unexplained(f"{self.section_name(index)}: {cut.size} bytes at 0x{cut.start:x}, absorbed by "
                                  f"padding, are not fewer than its {align}-byte alignment")
            # Padding of size bytes aligns what follows it to at least
            # the least power of two above size.
            boundary = 1 << cut.size.bit_length()
            end = moved(ranges, cut.resume)
            if end % boundary or end >= len(other.body):
                raise Unexplained(f"{self.section_name(index)}: the padding absorbing {cut.size} bytes at "
                                  f"0x{cut.start:x} ends at 0x{end:x} in {self.labels[1]}, not before bytes on "
                                  f"a {boundary}-byte boundary")
        rest = without(one.body, ranges)
        if rest != other.body:
            raise Unexplained(f"{self.section_name(index)}: with the ranges cut, byte "
                              f"0x{first_difference(rest, other.body):x} differs")

    def symbol_key(self, symbol: Symbol) -> tuple | None:
        """The symbol's fields but its name, its value where it is in the
        other object; None if it is wholly inside a range."""
        ranges = self.ranges.get(symbol.shndx, ())
        if not ranges or symbol_type(symbol) == STT_SECTION:
            return replace(symbol, name="")
        cut = straddling(ranges, symbol.value, symbol.size)
        if cut:
            raise Unexplained(f"symbol {symbol.name} at 0x{symbol.value:x}, {symbol.size} bytes, straddles "
                              f"0x{cut.resume:x}, where padding ends in {self.section_name(symbol.shndx)}")
        cut = overlapping(ranges, symbol.value, max(symbol.size, 1))
        if cut is None:
            return replace(symbol, name="", value=moved(ranges, symbol.value))
        if cut.start <= symbol.value and symbol.value + symbol.size <= cut.end:
            return None
        raise Unexplained(f"symbol {symbol.name} at 0x{symbol.value:x}, {symbol.size} bytes, straddles "
                          f"the range 0x{cut.start:x}+{cut.size} of {self.section_name(symbol.shndx)}")

    def symbols(self) -> tuple[dict[int, int], set[int]]:
        """Each of the longer's symbols paired with the shorter's, by
        index, and those removed with a range."""
        keys = [self.symbol_key(symbol) for symbol in self.longer.symbols]
        removed = {index for index, key in enumerate(keys) if key is None}
        others = [replace(symbol, name="") for symbol in self.shorter.symbols]
        kept = [index for index, key in enumerate(keys) if key is not None]
        if len(kept) == len(others) and all(keys[index] == other for index, other in zip(kept, others)):
            pairs = dict(zip(kept, range(len(others))))
        else:
            pairs = self.paired_by_name(keys, others)
            self.agreement.order = True
            for index in reordered(pairs):
                self.agreement.evidence.append(f"symbol {self.longer.symbols[index].name}: entry {index} in "
                                               f"{self.labels[0]}, {pairs[index]} in {self.labels[1]}, moved "
                                               "among the rest")
        moves = defaultdict(int)
        for index in kept:
            moves[self.longer.symbols[index].shndx] += keys[index].value != self.longer.symbols[index].value
        for index, count in sorted(moves.items()):
            if count:
                self.agreement.evidence.append(f"{self.section_name(index)}: {count} symbols past a range, each "
                                               "moved by the bytes cut before it")
        for index, other in pairs.items():
            one, two = self.longer.symbols[index].name, self.shorter.symbols[other].name
            if one != two:
                self.agreement.names = True
                self.agreement.evidence.append(f"symbol {one} in {self.labels[0]} is {two} in {self.labels[1]}")
        for index in sorted(removed):
            symbol = self.longer.symbols[index]
            if symbol_binding(symbol) != STB_LOCAL:
                raise Unexplained(f"symbol {symbol.name}, not local, is in a range of "
                                  f"{self.section_name(symbol.shndx)}")
        table = next(index for index, section in enumerate(self.longer.sections) if section.type == SHT_SYMTAB)
        if self.longer.sections[table].info - len(removed) != self.shorter.sections[table].info:
            raise Unexplained(f"{self.section_name(table)}: its first global symbol is not where the removed "
                              "local symbols put it")
        return pairs, removed

    def paired_by_name(self, keys: list[tuple | None], others: list[Symbol]) -> dict[int, int]:
        """The symbols paired by name and fields, then the rest by fields
        alone, each in entry order; Unexplained if any is left over."""
        by_name, by_fields = defaultdict(list), defaultdict(list)
        for other, (symbol, key) in enumerate(zip(self.shorter.symbols, others)):
            by_name[symbol.name, key].append(other)
            by_fields[key].append(other)
        used, pairs = set(), {}
        for pool in ("name", "fields"):
            for index, key in enumerate(keys):
                if key is None or index in pairs:
                    continue
                candidates = by_name[self.longer.symbols[index].name, key] if pool == "name" else by_fields[key]
                other = next((other for other in candidates if other not in used), None)
                if other is not None:
                    pairs[index] = other
                    used.add(other)
        for index, key in enumerate(keys):
            if key is not None and index not in pairs:
                symbol = self.longer.symbols[index]
                namesake = next((other for other in self.shorter.symbols if other.name == symbol.name), None)
                found = f", where {self.labels[1]}'s is {fields_differing(key, replace(namesake, name=''))}" \
                    if namesake else ""
                raise Unexplained(f"symbol {symbol.name} in {self.labels[0]} has no counterpart in "
                                  f"{self.labels[1]}{found}")
        unused = next((other for other in range(len(others)) if other not in used), None)
        if unused is not None:
            raise Unexplained(f"symbol {self.shorter.symbols[unused].name} is only in {self.labels[1]}")
        return pairs

    def target(self, obj: Object, relocation: Relocation) -> int:
        return obj.symbols[relocation.symbol].value + relocation.addend

    def relocations(self, pairs: dict[int, int], removed: set[int]):
        shifted = defaultdict(int)
        for index, relocations in self.longer.relocations.items():
            name = self.longer.sections[index].name
            located = self.ranges.get(self.longer.sections[index].info, ())
            kept = []
            for number, relocation in enumerate(relocations):
                where = f"{name} entry {number}, at 0x{relocation.offset:x}"
                width = RELOCATION_FIELD_SIZES.get(relocation.type)
                if located and width is None:
                    raise Unexplained(f"{where}: type {relocation.type} is not one this check reads")
                cut = overlapping(located, relocation.offset, width) if located else None
                if cut and cut.start <= relocation.offset and relocation.offset + width <= cut.end:
                    self.agreement.evidence.append(f"{where}: removed with the bytes it is in")
                    continue
                if cut:
                    raise Unexplained(f"{where}: straddles the range 0x{cut.start:x}+{cut.size}")
                cut = straddling(located, relocation.offset, width) if located else None
                if cut:
                    raise Unexplained(f"{where}: straddles 0x{cut.resume:x}, where padding ends")
                kept.append((where, relocation))
            others = self.shorter.relocations[index]
            if len(kept) != len(others):
                raise Unexplained(f"{name}: {len(kept)} relocations kept in {self.labels[0]}, "
                                  f"{len(others)} in {self.labels[1]}")
            for (where, one), other in zip(kept, others):
                symbol = self.longer.symbols[one.symbol]
                if one.symbol in removed:
                    raise Unexplained(f"{where}: refers to {symbol.name}, removed with its bytes")
                if one.type != other.type or pairs[one.symbol] != other.symbol \
                        or moved(located, one.offset) != other.offset:
                    raise Unexplained(f"{where}: type {one.type}, symbol {symbol.name}, offset 0x{one.offset:x} in "
                                      f"{self.labels[0]}; type {other.type}, symbol "
                                      f"{self.shorter.symbols[other.symbol].name}, offset 0x{other.offset:x} "
                                      f"in {self.labels[1]}")
                ranges = self.ranges.get(symbol.shndx, ())
                if not ranges:
                    if one.addend != other.addend:
                        raise Unexplained(f"{where}: addend {one.addend} in {self.labels[0]}, {other.addend} "
                                          f"in {self.labels[1]}")
                    continue
                address = self.target(self.longer, one)
                expected = moved(ranges, address)
                if expected is None:
                    expected = self.past_end(where, symbol.shndx, address, removed)
                actual = self.target(self.shorter, other)
                if actual != expected:
                    raise Unexplained(f"{where}: refers to 0x{address:x} in {self.labels[0]}, moved by "
                                      f"{expected - address} to 0x{expected:x}, but to 0x{actual:x} "
                                      f"in {self.labels[1]}")
                shifted[symbol.shndx] += actual != address
        for index, count in sorted(shifted.items()):
            self.agreement.evidence.append(f"{self.section_name(index)}: {count} relocations refer past a range, "
                                           "each moved by the bytes cut before it")

    def past_end(self, where: str, index: int, address: int, removed: set[int]) -> int:
        """Where address, the start of a range, is in the other object, if
        it is also the end of a symbol kept: read as one past that
        symbol, it stays at the end of what was before the range."""
        ranges = self.ranges[index]
        cut = next((cut for cut in ranges if cut.start == address), None)
        ending = next((symbol for number, symbol in enumerate(self.longer.symbols)
                       if number not in removed and symbol.shndx == index and symbol.size
                       and symbol.value + symbol.size == address), None) if cut else None
        if ending is None:
            raise Unexplained(f"{where}: refers to 0x{address:x}, inside a range of {self.section_name(index)}")
        self.agreement.summary.append(f"{where}: refers to 0x{address:x}, where a range starts and "
                                      f"{ending.name} ends, read as one past {ending.name}")
        return moved(ranges, address - 1) + 1

    def describe(self, limit: int | None) -> list[str]:
        """Each range: its section, where and how big, the symbols cut
        with it and how many of its bytes no symbol names, and its bytes,
        the first limit of them if limit is given."""
        lines = []
        for index, ranges in self.agreement.ranges.items():
            section = self.longer.sections[index]
            for cut in ranges:
                inside = [symbol for symbol in self.longer.symbols if symbol.shndx == index
                          and symbol_type(symbol) != STT_SECTION and cut.start <= symbol.value < cut.end]
                named = sum(min(symbol.value + symbol.size, cut.end) - symbol.value for symbol in inside)
                body = section.body[cut.start:cut.end]
                unnamed = cut.size - named
                rest = f", {unnamed} bytes no symbol names" if unnamed else ""
                padding = "" if cut.resume is None else \
                    f", absorbed by padding at 0x{moved(ranges, cut.resume) - cut.size:x} in {self.labels[1]}"
                lines.append(f"{section.name}: {self.agreement.data} 0x{cut.start:x}+{cut.size} in "
                             f"{self.labels[0]} ({', '.join(symbol.name for symbol in inside) or 'no symbol'}"
                             f"{rest}){padding}: {shown(body, limit)}")
        return lines


def compare(base: bytes, work: bytes) -> Agreement:
    """How the two objects agree; Unexplained if they differ in code or
    data."""
    if base == work:
        return Agreement()
    objects = {"base": parse(base), "work": parse(work)}
    if len(objects["base"].sections) != len(objects["work"].sections):
        raise Unexplained("the section counts differ")
    growth = {index: len(other.body) - len(one.body)
              for index, (one, other) in enumerate(zip(objects["base"].sections, objects["work"].sections))
              if one.type not in (SHT_STRTAB, SHT_SYMTAB, SHT_RELA, SHT_NOBITS) and one.body != other.body}
    labels = ("work", "base") if any(size > 0 for size in growth.values()) else ("base", "work")
    # Data absorbed by padding leaves each section its size, and either
    # object may be the one with it.
    directions = [labels] + [labels[::-1]] * bool(growth and not any(growth.values()))
    first = None
    for labels in directions:
        try:
            return proved(objects, labels, growth)
        except Unexplained as error:
            first = first or error
    raise first


def proved(objects: dict[str, Object], labels: tuple[str, str], growth: dict[int, int]) -> Agreement:
    """How the objects agree with labels[0]'s the one with data the
    other lacks, growth each differing data section's change in size;
    Unexplained if no placement of the ranges found proves it."""
    longer, shorter = objects[labels[0]], objects[labels[1]]
    found = {}
    for index, size in growth.items():
        section = longer.sections[index]
        if section.type != SHT_PROGBITS or section.flags & SHF_EXECINSTR \
                or (size < 0 if labels[0] == "work" else size > 0):
            body = shorter.sections[index].body
            raise Unexplained(f"section {index} ({section.name}): byte 0x{first_difference(section.body, body):x} "
                              "differs")
        try:
            found[index] = found_ranges(section.body, shorter.sections[index].body, max(section.addralign, 1))
        except Unexplained as error:
            raise Unexplained(f"section {index} ({section.name}): {error}") from None
    first = None
    for ranges in placements(longer, shorter, found):
        proof = Proof(longer, shorter, ranges, labels)
        try:
            agreement = proof.run()
        except Unexplained as error:
            first = first or error
            continue
        if agreement.ranges:
            agreement.data = "removed" if labels[0] == "base" else "added"
        elif not agreement.names and not agreement.order:
            agreement.names = True
            agreement.evidence.append("the string tables differ, the names they hold do not")
        agreement.evidence[:0] = proof.describe(None) + agreement.summary
        agreement.summary[:0] = proof.describe(BYTES_SHOWN)
        return agreement
    raise first


def main() -> int:
    if "DECOMPILED_CFLAGS" not in os.environ:
        sys.exit(__doc__)
    parser = argparse.ArgumentParser(usage=__doc__)
    parser.add_argument("work")
    parser.add_argument("base")
    parser.add_argument("images", nargs="+")
    parser.add_argument("--evidence", action="store_true")
    arguments = parser.parse_args()
    work, base, images = arguments.work, arguments.base, arguments.images
    cflags = shlex.split(os.environ["DECOMPILED_CFLAGS"])
    root = subprocess.run(["git", "rev-parse", "--show-toplevel"], check=True,
                          capture_output=True, text=True).stdout.strip()
    if subprocess.run(["git", "rev-parse", "--quiet", "--verify", base + "^{commit}"],
                      cwd=root, capture_output=True).returncode:
        sys.exit(f"{base}: not a commit")
    tree = os.path.join(work, "base-tree")
    shutil.rmtree(work, ignore_errors=True)
    for side in ("base", "work"):
        os.makedirs(os.path.join(work, side))
    os.makedirs(tree)
    try:
        archive = subprocess.Popen(["git", "-c", "submodule.recurse=false", "archive", base, "--",
                                    *(f"{FIRMWARE}/{source}" for source in SOURCES)],
                                   cwd=root, stdout=subprocess.PIPE)
        subprocess.run(["tar", "-x", "-C", tree], stdin=archive.stdout, check=True)
        if archive.wait():
            sys.exit(f"git archive {base} failed")
        jobs = {}
        with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
            for image in images:
                for side, source in (("base", tree), ("work", root)):
                    if side == "base" and not os.path.exists(os.path.join(tree, FIRMWARE, export(image))):
                        continue
                    obj = os.path.join(work, side, image + ".o")
                    jobs[image, side] = (obj, pool.submit(compile_object, source, image, cflags, obj))
        failed = 0
        for image in images:
            if (image, "base") not in jobs:
                print(f"{image}: no export at {base}")
                failed += 1
                continue
            errors = [jobs[image, side][1].result() for side in ("base", "work")]
            if any(errors):
                print(f"{image}: does not compile\n" + "".join(error for error in errors if error))
                failed += 1
                continue
            base_obj, work_obj = (open(jobs[image, side][0], "rb").read() for side in ("base", "work"))
            try:
                agreement = compare(base_obj, work_obj)
            except Unexplained as error:
                print(f"{image}: DIFFERS from {base}: {error}")
                failed += 1
                continue
            print(f"{image}: {agreement.verdict}")
            for line in agreement.evidence if arguments.evidence else agreement.summary:
                print("  " + line)
    finally:
        shutil.rmtree(tree, ignore_errors=True)
    print(f"images unchanged: {len(images) - failed} of {len(images)}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
