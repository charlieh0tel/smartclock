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

from decompiled_check import TOOLS

# What git archive takes from BASE: the export, the hand-written C and
# the headers it includes.
FIRMWARE = "third_party/firmware"
SOURCES = ("decompiled", "rewritten", "include")
# ELF32 big-endian, the m68k's: the file header after e_ident, a section
# header and a symbol, each field in order (the ELF specification).
IDENT_SIZE = 16
HEADER = struct.Struct(">HHIIIIIHHHHHH")
SECTION = struct.Struct(">IIIIIIIIII")
SYMBOL = struct.Struct(">IIIBBH")
# The file header's e_shoff, and a section header's sh_name and
# sh_offset: where things sit and what they are called, which a name's
# length moves.
HEADER_SECTIONS_OFFSET = 5
SECTION_NAME = 0
SECTION_TYPE = 1
SECTION_OFFSET = 4
SECTION_SIZE = 5
# Section types: a symbol table, a string table, and one with no bytes
# in the file.
SHT_SYMTAB = 2
SHT_STRTAB = 3
SHT_NOBITS = 8


def export(image: str) -> str:
    return f"decompiled/{image}/{image}.c"


def compile_object(tree: str, image: str, cflags: list[str], obj: str) -> str | None:
    """The image's export at tree compiled to obj; gcc's errors, if any."""
    result = subprocess.run([TOOLS + "gcc", *cflags, "-c", "-o", os.path.abspath(obj), export(image)],
                            cwd=os.path.join(tree, FIRMWARE), capture_output=True, text=True)
    return result.stderr if result.returncode else None


def without_names(data: bytes) -> list[tuple]:
    """An object's every field but its names and the offsets they move:
    the file header, each section's header and bytes, a symbol table's
    entries without their names, string tables left out."""
    header = list(HEADER.unpack_from(data, IDENT_SIZE))
    sections_offset, count = header[HEADER_SECTIONS_OFFSET], header[-2]
    header[HEADER_SECTIONS_OFFSET] = None
    fields = [(data[:IDENT_SIZE], tuple(header))]
    for index in range(count):
        section = list(SECTION.unpack_from(data, sections_offset + index * SECTION.size))
        offset, size = section[SECTION_OFFSET], section[SECTION_SIZE]
        body = b"" if section[SECTION_TYPE] in (SHT_NOBITS, SHT_STRTAB) else data[offset:offset + size]
        if section[SECTION_TYPE] == SHT_SYMTAB:
            body = tuple(SYMBOL.unpack_from(body, start)[1:] for start in range(0, size, SYMBOL.size))
        section[SECTION_NAME] = section[SECTION_OFFSET] = None
        if section[SECTION_TYPE] == SHT_STRTAB:
            section[SECTION_SIZE] = None
        fields.append((tuple(section), body))
    return fields


def verdict(base: bytes, work: bytes) -> str | None:
    """None if the objects differ in code or data, else how they agree."""
    if base == work:
        return "identical"
    if without_names(base) == without_names(work):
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
