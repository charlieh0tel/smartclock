# /// script
# requires-python = ">=3.11"
# ///
"""Proves an edit to the firmware's C leaves the images' code unchanged:
compiles each image's export, decompiled/IMAGE/IMAGE.c with the
hand-written C it includes, as check-decompiled does, at BASE and at the
working tree, and compares the two objects.

    DECOMPILED_CFLAGS='...' python3 tools/firmware/unchanged_check.py \\
        WORK BASE IMAGE...

BASE's third_party/firmware/ C comes from git archive into WORK, which
also keeps both trees' objects, and is removed after.  Both are compiled
with the working tree's DECOMPILED_CFLAGS, from their own
third_party/firmware/, by the same relative path.  The object has no
debug information and its file symbol is the source's base name alone,
so its bytes do not depend on where the tree is: two objects are the
same file or they differ in what was compiled.  Objects that differ only
in names -- a symbol's or a section's, the string tables that hold them
-- are the same code and data, laid out and relocated alike, and pass as
renamed.

make check-unchanged runs it.  Needs git and m68k-linux-gnu gcc.
Prints each image's verdict; exits nonzero if any image's object
differs, or an image has no export at BASE.
"""

import concurrent.futures
import os
import shlex
import shutil
import struct
import subprocess
import sys
from dataclasses import dataclass, replace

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
# Section types: a symbol table, a string table, relocations with
# addends, and one with no bytes in the file.
SHT_SYMTAB = 2
SHT_STRTAB = 3
SHT_RELA = 4
SHT_NOBITS = 8
# A relocation's r_info: its symbol's index above its type's byte.
RELOCATION_TYPE_BITS = 8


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


def without_names(obj: Object) -> tuple:
    """An object's every field but its names: string tables' sizes and
    bytes, sections' and symbols' names, and the symbol table's bytes,
    which hold where the names sit, compared as its symbols."""
    sections = tuple(replace(section, name="", size=None, body=b"") if section.type == SHT_STRTAB
                     else replace(section, name="", body=b"") if section.type == SHT_SYMTAB
                     else replace(section, name="") for section in obj.sections)
    symbols = tuple(replace(symbol, name="") for symbol in obj.symbols)
    return obj.ident, obj.header, sections, symbols


def verdict(base: bytes, work: bytes) -> str | None:
    """None if the objects differ in code or data, else how they agree."""
    if base == work:
        return "identical"
    if without_names(parse(base)) == without_names(parse(work)):
        return "identical but for names"
    return None


def main() -> int:
    if len(sys.argv) < 4 or "DECOMPILED_CFLAGS" not in os.environ:
        sys.exit(__doc__)
    work, base, images = sys.argv[1], sys.argv[2], sys.argv[3:]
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
            agreed = verdict(base_obj, work_obj)
            print(f"{image}: {agreed or 'DIFFERS from ' + base}")
            failed += agreed is None
    finally:
        shutil.rmtree(tree, ignore_errors=True)
    print(f"images unchanged: {len(images) - failed} of {len(images)}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
