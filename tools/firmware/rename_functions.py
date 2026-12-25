"""Renames firmware routines everywhere their names live, or with
--dry-run prints what it would change, file by file
(docs/firmware/rewrite.md, "The rewrite").

    python3 -I tools/firmware/rename_functions.py [--dry-run] [--check] RENAMES.tsv
    python3 -I tools/firmware/rename_functions.py [--dry-run] [--check] IMAGE OLD NEW [IMAGE OLD NEW]...

A rename is an image, as third_party/firmware/analysis/ names it, or
"all", every image that has the routine; the routine's name; and its new
name.  RENAMES.tsv gives one a line, tab-separated; # starts a comment.

A routine is a name an image's names files or sidecar give.  A name
none gives is a static: a function a hand-written file of an image
defines static at file scope, read from the C itself, its comments and
strings left out.  An image's hand-written files are its own folder's
under rewritten/, the files of common/ its export includes (as the
exporter's without= leaves them) and include/'s headers; a static of a
header is a static inline, one in a bindings/ folder a routine's
binding.  A static of a .c file is renamed in the files that define it,
code and comments, and of a header in every hand-written file and the
export of each image that includes it; a static of common/ or include/
in every image compiling its file, which the rename must name all when
that is more than one image; and its name in the comments of each such image's other C, and in its
analysis notes, export and sidecar.  Its new name is refused if it is
already an identifier of those images or common/, the translation unit
their exports and hand-written C make, or a routine of any image.  A
name that is a routine of one image and a static of another is refused.

Whole identifiers are renamed, never part of one, and never one a file
name's extension or a member's dot follows or precedes: in each renamed
image's analysis tables, its export and sidecar, and its hand-written C
and headers, in code, comments and asm statements' strings, never in
other C strings; and, where every image that has the routine renames it
to one name, in rewritten/common/ and include/, the documents and
tables, and the strings (not bytes) and comments of the Python and Rust
sources (function_check.py's tables, loop_firmware.rs's asserts).  A
generated file is not edited: the make target that rewrites it is
printed.  A rename that leaves a holder of the old name out, or gives
it two new names, leaves the shared files' mentions for a hand edit,
listed, and is refused where common/'s or include/'s code uses the old
name.  No file of the 58503A 3633 is touched, nor any record of
docs/records/, which keeps the names of its date.

Refuses, changing nothing, when an old name is neither a routine nor a
static of an image renamed; when a new name is already an identifier of
any image or of common/: a word of the code of their C or exports, a
names file's name or a sidecar's; when an old name is exempt: an SCPI
handler (the images' handlers.txt and SCPI trees), a console word
(docs/firmware/pforth/IMAGE-words.md), a C library routine (the
compiler's manual's list of its libraries' routines, read with
pdftotext), a boot routine (the sidecar's boot.c), a pSOS routine or
exception entry (the sidecar's families), a name
docs/firmware/rename-exempt.tsv gives, or a routine or static a file
docs/firmware/rename-exempt-files.tsv gives defines, the library's
files, or the installer's (a routine at an installer:: address, a static
a file of an installer/ folder defines); when either table gives a name
or file no image has; when a static of a shared file is renamed in one
image the file reaches beside others; when a new name starts with forth_ and the old is not the
pForth kernel's; or when the renames are not one to one.  A new name
already in a comment, a string or a document, or in code outside a
static's images, is not refused: each place is printed as a warning.
After renaming it prints the make targets that regenerate what it does
not edit and the checks to run; --check runs them.
"""

import argparse
import bisect
import dataclasses
import json
import os
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
FIRMWARE = pathlib.Path('third_party/firmware')
ANALYSIS = FIRMWARE / 'analysis'
DECOMPILED = FIRMWARE / 'decompiled'
REWRITTEN = FIRMWARE / 'rewritten'
# the folders whose C every image shares
SHARED_C = (REWRITTEN / 'common', FIRMWARE / 'include')
PFORTH = pathlib.Path('docs/firmware/pforth')
# The compiler's manual, of a release close to the images' compiler's
# (docs/firmware/rewrite.md, "The calling convention"): its "List of All Library
# Routines" names every routine its libraries define, between these
# lines, a row's definition name C's name with an underscore before it.
LIBRARY_MANUAL = pathlib.Path('third_party/hp/B3640-97001.pdf')
LIBRARY_TABLE_START = 'The following table lists all of the library routines'
LIBRARY_TABLE_END = 'Support Library and Math Library Descriptions'
LIBRARY_ROW = re.compile(r'(?<!\w)_(\w+) +lib[cm]?\.a')
# The routines exempt by hand, a name and its reason a row; a name no
# image has is an error.
EXEMPT_TABLE = pathlib.Path('docs/firmware/rename-exempt.tsv')
EXEMPT_HEADER = ['name', 'reason']
# The files whose routines and statics are exempt, the library's: a
# file's path under an image's or common/'s folder of rewritten/, and its
# reason, a row; a file no image has is an error.
EXEMPT_FILES = pathlib.Path('docs/firmware/rename-exempt-files.tsv')
EXEMPT_FILES_HEADER = ['file', 'reason']
# the folder of the asm bindings, whose static inline functions bind
# routines under their names
BINDINGS = 'bindings'
# an export's line including a hand-written file
INCLUDE = re.compile(r'(?m)^#include "([^"]+)"$')
# this tool and its tests, whose names are not the firmware's
OWN = (pathlib.Path('tools/firmware/rename_functions.py'), pathlib.Path('tools/firmware/test_rename_functions.py'))
ALL = 'all'
# the image left out of the rewrite, none of whose files is touched
LEFT_OUT = '58503a-3633'
# folders never searched outside a git work tree: version control and
# build output; and never searched in one, the binary images, the
# records, kept with the names of their date (docs/records/README.md), and
# the prototypes, with those of their frozen copy (prototype/freeze.py)
SKIPPED_FOLDERS = ('.git', 'target', 'node_modules')
SKIPPED_PATHS = (FIRMWARE / 'images', FIRMWARE / 'prototype', pathlib.Path('docs/records'))

# How a file's names are renamed, by its suffix or name: every whole
# identifier (C, tables, documents), or only those in its strings and
# comments (a host language, whose own identifiers are left).
EVERYWHERE = ('.c', '.h', '.ld', '.tsv', '.jsonl', '.json', '.md', '.html', '.toml', '.yml')
EVERYWHERE_NAMES = ('Makefile',)
LITERALS = ('.py', '.rs')
C_SUFFIXES = ('.c', '.h')

# Files a make target writes, by path pattern; and the marker, in a
# file's first lines, of one generated by a target not listed.
GENERATED = (
    (re.compile(r'docs/firmware/diff/.*\.tsv'), 'image-diff'),
    (re.compile(r'docs/firmware/common-copies\.tsv'), 'common-copies'),
    (re.compile(r'docs/firmware/pforth/.*-words\.md'), 'pforth-words'),
    (re.compile(r'docs/firmware/gps-fields\.tsv'), 'gps-fields'),
    (re.compile(r'docs/firmware/loop-gain\.json'), 'loop-gain'),
    (re.compile(r'docs/firmware/loop-constants\.json'), 'loop-constants'),
    (re.compile(r'docs/firmware/chip-selects\.md'), 'chip-selects'),
    (re.compile(r'crates/smartclock/tests/fixtures/loop/.*\.tsv'), 'loop-trace'),
    (re.compile(r'third_party/firmware/analysis/[^/]+/(installer-)?scpi-tree\.tsv'), 'scpi-tree'),
    (re.compile(r'third_party/firmware/analysis/[^/]+/handlers\.txt'), 'handlers'),
    (re.compile(r'third_party/firmware/rewritten/.*scpi_tree_data\.c'), 'scpi-tree'),
)
GENERATED_MARKER = re.compile(r'do not edit', re.I)
MARKER_LINES = 8
UNKNOWN_TARGET = '(the target that generates it)'
# the targets regenerating, in the order to run them: format-c first,
# since a longer name may reflow a line
REGENERATE_ORDER = ('format-c', 'image-diff', 'common-copies', 'scpi-tree', 'handlers', 'pforth-words',
                    'gps-fields', 'loop-trace', 'loop-gain', 'loop-constants', 'chip-selects')
# the checks after a rename (docs/firmware/rewrite.md, "The checks in CI"),
# check-unchanged first, proving the images' objects differ in names alone
CHECKS = (
    ['make', 'check-unchanged'], ['make', 'check-format-c'], ['make', 'check-plain-names'],
    ['make', 'check-seed-names'], ['make', 'check-image-diff'], ['make', 'check-common'],
    ['make', 'check-common-copies'], ['make', 'check-decompiled'], ['make', 'check-alone'],
    ['make', 'check-magic-numbers'], ['make', 'check-rom-pointers'], ['make', 'check-module-figures'],
    ['make', 'check-comment-addresses'], ['make', 'check-scpi-tree'], ['make', 'check-pforth-words'],
    ['make', 'check-gps-fields'], ['make', 'check-loop-trace'], ['make', 'check-loop-gain'],
    ['make', 'check-figure-anchors'], ['make', 'check-citations'], ['make', 'check-documents'],
    ['make', f'-j{os.cpu_count()}', 'report-decompiled'], ['make', 'check-report-figures'],
    ['cargo', 'test', '-p', 'smartclock', '--test', 'loop_firmware'],
)

IDENTIFIER = re.compile(r'[A-Za-z_]\w*')
WHOLE_IDENTIFIER = re.compile(r'[A-Za-z_]\w*\Z')
# the names-file row kinds that name a routine
ROUTINE_KINDS = ('function', 'entry')
NAMES_FILES = ('names.tsv', 'scpi-tree.tsv', 'installer-scpi-tree.tsv')
SIDECAR_SUFFIX = '.conventions.jsonl'
INSTALLER_REGION = 'installer::'
# the folder of an image's or common/'s installer files
INSTALLER_FOLDER = 'installer'
NO_HANDLER = '-'
BOOT_FILE = 'boot.c'
# the sidecar's families of the pSOS kernel and its bindings, and of the
# exception vectors' entries
PSOS_FAMILIES = ('psos', 'psos-binding')
EXCEPTION_FAMILY = 'exception'
KERNEL_PREFIX = 'forth_'
# a names-file row a seeded image carries from its base (seed_names.py)
CARRIED_NOTE = re.compile(r'\(from the [^)]*, by image_diff')

# C: comments, strings and character constants, and where an asm
# statement's operands open
C_COMMENT = re.compile(r'/\*.*?\*/|//[^\n]*', re.S)
C_LITERAL = re.compile(r'(/\*.*?\*/|//[^\n]*)|("(?:\\.|[^"\\\n])*")|(\'(?:\\.|[^\'\\\n])+\')', re.S)
# a function a file defines or declares static, at file scope, in C its
# comments and literals are blanked from
C_STATIC = re.compile(r'\bstatic\b[^;{}()=]*?\b([A-Za-z_]\w*)\s*\(')
C_BRACE = re.compile(r'[{}]')
# a function definition's name and parameters, ending the file-scope C
# before its body's brace
C_DEFINITION = re.compile(r'\b([A-Za-z_]\w*)\s*\((?:[^;{}()]|\([^;{}()]*\))*\)\s*\Z')
# an attribute, blanked before a static's name is looked for
C_ATTRIBUTE = re.compile(r'__attribute__\s*\(\((?:[^()]|\([^()]*\))*\)\)')
C_ASM = re.compile(r'\b(?:__asm__|__asm|asm)\b(?:\s|volatile|__volatile__|goto|inline)*\(')
# Python: comments and strings, a prefix's b marking bytes
PY_LITERAL = re.compile(r'(#[^\n]*)|([A-Za-z]*)(\'\'\'|"""|\'|")((?:\\.|(?!\3)[^\\])*?)\3', re.S)
# Rust: comments, raw and plain strings, and character constants
RS_LITERAL = re.compile(r'(//[^\n]*|/\*.*?\*/)|(r(#*)".*?"\3|"(?:\\.|[^"\\])*")|(\'(?:\\.|[^\'\\\n])\')', re.S)

# The pForth words tables: their sections' headings, and a row's word
# and addresses.
KERNEL_HEADING = '## The kernel words'
DIAGNOSTIC_HEADING = '## The diagnostic words'
WORD_ROW = re.compile(r'^\| `[^`]+` \|(.*)$')
TABLE_ADDRESS = re.compile(r'`(0x[0-9a-f]+)`')


@dataclasses.dataclass
class Image:
    """An image's routines: its routines' names, from its names files and
    its sidecar; its primary's routines by address; its exempt routines,
    the SCPI handlers, console words, boot routines, pSOS routines,
    exception entries and the installer's; and of the console words, the
    pForth kernel's."""

    routines: set[str]
    by_address: dict[int, str]
    handlers: set[str]
    console_words: set[str]
    kernel: set[str]
    boot: set[str]
    psos: set[str]
    exceptions: set[str]
    installer: set[str]


@dataclasses.dataclass
class Plan:
    """What a set of renames does: each file's new text, by path; the
    generated files hit, by the target that rewrites them; the shared
    files' mentions left for a hand edit; the refusals; and warnings."""

    edits: dict[pathlib.Path, tuple[str, list[int]]] = dataclasses.field(default_factory=dict)
    generated: dict[str, list[pathlib.Path]] = dataclasses.field(default_factory=dict)
    by_hand: dict[tuple[pathlib.Path, str], list[int]] = dataclasses.field(default_factory=dict)
    refusals: list[str] = dataclasses.field(default_factory=list)
    warnings: list[str] = dataclasses.field(default_factory=list)


def read_renames(arguments: list[str]) -> list[tuple[str, str, str]]:
    """The renames the arguments give: one RENAMES.tsv, or triples."""
    if len(arguments) == 1:
        rows = []
        for line in pathlib.Path(arguments[0]).read_text().splitlines():
            line = line.split('#', 1)[0].strip()
            if line:
                rows.append(tuple(field.strip() for field in line.split('\t')))
        return rows
    return [tuple(arguments[i:i + 3]) for i in range(0, len(arguments), 3)]


def table_rows(path: pathlib.Path) -> list[list[str]]:
    if not path.exists():
        return []
    return [line.split('\t') for line in path.read_text().splitlines() if line and not line.startswith('#')]


def load_image(root: pathlib.Path, name: str) -> Image:
    """An image's routines and exempt routines, from its tables."""
    analysis = root / ANALYSIS / name
    routines, by_address, boot, psos, exceptions = set(), {}, set(), set(), set()
    handlers, console_words, kernel, installer = set(), set(), set(), set()
    for file in NAMES_FILES:
        for row in table_rows(analysis / file):
            if len(row) > 2 and row[1] in ROUTINE_KINDS and row[2]:
                routines.add(row[2])
                if row[0].startswith(INSTALLER_REGION):
                    installer.add(row[2])
                if file != NAMES_FILES[0]:
                    handlers.add(row[2])
    sidecar = root / DECOMPILED / name / (name + SIDECAR_SUFFIX)
    if sidecar.exists():
        for line in sidecar.read_text().splitlines():
            function = json.loads(line)
            routines.add(function['name'])
            if function['address'].startswith(INSTALLER_REGION):
                installer.add(function['name'])
            else:
                by_address[int(function['address'], 16)] = function['name']
            if function.get('rewritten') == BOOT_FILE:
                boot.add(function['name'])
            if function.get('family') in PSOS_FAMILIES:
                psos.add(function['name'])
            if function.get('family') == EXCEPTION_FAMILY:
                exceptions.add(function['name'])
    for row in table_rows(analysis / 'handlers.txt'):
        for address in row[0].split()[1:]:
            if address != NO_HANDLER and int(address, 16) in by_address:
                handlers.add(by_address[int(address, 16)])
    words = root / PFORTH / f'{name}-words.md'
    section = None
    if words.exists():
        for line in words.read_text().splitlines():
            if line.startswith('## '):
                section = line
            row = WORD_ROW.match(line)
            if not row or section not in (KERNEL_HEADING, DIAGNOSTIC_HEADING):
                continue
            addresses = TABLE_ADDRESS.findall(row.group(1))
            code = int(addresses[-1 if section == DIAGNOSTIC_HEADING else 1], 16) if addresses else None
            if code in by_address:
                console_words.add(by_address[code])
                if section == KERNEL_HEADING:
                    kernel.add(by_address[code])
    return Image(routines, by_address, handlers, console_words, kernel, boot, psos, exceptions, installer)


def manual_text(path: pathlib.Path) -> str:
    return subprocess.run(['pdftotext', '-layout', str(path), '-'], capture_output=True, check=True,
                          text=True).stdout


def library_routines(root: pathlib.Path) -> set[str]:
    """The C names of the routines the compiler's libraries define, from
    its manual's list of them."""
    text = manual_text(root / LIBRARY_MANUAL)
    start = text.index(LIBRARY_TABLE_START)
    return set(LIBRARY_ROW.findall(text, start, text.index(LIBRARY_TABLE_END, start)))


def exempt_by_hand(root: pathlib.Path) -> set[str]:
    """The names EXEMPT_TABLE exempts."""
    return {row[0] for row in table_rows(root / EXEMPT_TABLE) if row != EXEMPT_HEADER}


def exempt_files(root: pathlib.Path) -> set[str]:
    """The files EXEMPT_FILES exempts."""
    return {row[0] for row in table_rows(root / EXEMPT_FILES) if row != EXEMPT_FILES_HEADER}


def library_file(relative: pathlib.Path) -> str | None:
    """A hand-written file's path under its image's or common/'s folder
    of rewritten/, as EXEMPT_FILES names it; None for include/'s."""
    if not relative.is_relative_to(REWRITTEN):
        return None
    return pathlib.PurePosixPath(*relative.relative_to(REWRITTEN).parts[1:]).as_posix()


def installer_file(relative: pathlib.Path) -> bool:
    """Is a hand-written file one of an installer/ folder's."""
    file = library_file(relative)
    return file is not None and pathlib.PurePosixPath(file).parts[0] == INSTALLER_FOLDER


def library_names(root: pathlib.Path, units: dict[str, set[pathlib.Path]]) -> dict[str, set[str]]:
    """The functions each file EXEMPT_FILES names defines or declares
    static, in any image's hand-written C, by the file as it names it."""
    listed = exempt_files(root)
    found: dict[str, set[str]] = {}
    for relative in sorted(set().union(*units.values())):
        file = library_file(relative)
        if file in listed:
            found.setdefault(file, set()).update(definitions(root, relative), statics(root, {relative}))
    return found


def exemptions(root: pathlib.Path, loaded: dict[str, Image], library: dict[str, set[str]],
               file_statics: dict[str, dict[str, set[pathlib.Path]]]) -> list[tuple[str, set[str]]]:
    """The routines no rename may take, by why: each kind and its names."""
    installer = every(loaded, 'installer') | {name for found in file_statics.values()
                                              for name, sites in found.items() if any(map(installer_file, sites))}
    return [
        ('an SCPI handler', every(loaded, 'handlers')),
        ('a console word', every(loaded, 'console_words')),
        ('a C library routine', library_routines(root)),
        ('a boot routine', every(loaded, 'boot')),
        ('a pSOS routine', every(loaded, 'psos')),
        ('an exception entry', every(loaded, 'exceptions')),
        ("the installer's", installer),
        (f'named in {EXEMPT_TABLE}', exempt_by_hand(root)),
    ] + [(f'in the library file {file}', names) for file, names in sorted(library.items())]


def every(loaded: dict[str, Image], field: str) -> set[str]:
    """A field of Image's names, in any image."""
    return set().union(*(getattr(image, field) for image in loaded.values()))


def export_of(name: str) -> pathlib.Path:
    return DECOMPILED / name / f'{name}.c'


def unit(root: pathlib.Path, name: str) -> set[pathlib.Path]:
    """An image's hand-written C, relative to root: the files of
    rewritten/ its export includes, as the exporter's without= leaves
    them, and its own folder's, which it includes all of; and include/'s
    headers, which every image takes."""
    files = {path.relative_to(root) for path in (root / REWRITTEN / name).rglob('*') if path.suffix in C_SUFFIXES}
    files |= {path.relative_to(root) for path in (root / FIRMWARE / 'include').rglob('*.h')}
    export = root / export_of(name)
    if export.exists():
        for included in INCLUDE.findall(export.read_text()):
            path = (export.parent / included).resolve()
            if path.is_relative_to(root.resolve() / REWRITTEN):
                files.add(path.relative_to(root.resolve()))
    return files


def file_scope(root: pathlib.Path, relative: pathlib.Path) -> tuple[str, list[tuple[int, int, bool]]]:
    """A C file's text, its comments, literals and attributes blanked,
    and its pieces at file scope: (start, end, does a brace open after)."""
    text = (root / relative).read_text()
    for blanked in (C_LITERAL, C_ATTRIBUTE):
        text = blanked.sub(lambda m: ' ' * len(m.group(0)), text)
    pieces, depth, at = [], 0, 0
    for brace in C_BRACE.finditer(text):
        if depth == 0:
            pieces.append((at, brace.start(), brace.group(0) == '{'))
        depth = max(0, depth + (1 if brace.group(0) == '{' else -1))
        at = brace.end()
    return text, pieces + [(at, len(text), False)]


def statics(root: pathlib.Path, files: set[pathlib.Path]) -> dict[str, set[pathlib.Path]]:
    """The functions files define or declare static at file scope, a
    header's static inline among them, and the files of each; but a
    binding's (BINDINGS), named for the routine it binds."""
    found: dict[str, set[pathlib.Path]] = {}
    for relative in sorted(files):
        if BINDINGS in relative.parts:
            continue
        text, pieces = file_scope(root, relative)
        for start, end, _ in pieces:
            for static in C_STATIC.finditer(text, start, end):
                found.setdefault(static.group(1), set()).add(relative)
    return found


def definitions(root: pathlib.Path, relative: pathlib.Path) -> set[str]:
    """The functions a C file defines, a binding's among them."""
    text, pieces = file_scope(root, relative)
    return {definition.group(1) for start, end, opens in pieces if opens
            for definition in [C_DEFINITION.search(text, start, end)] if definition}


def code_identifiers(relative: pathlib.Path, text: str) -> set[str]:
    """The identifiers of a C file's code, its comments and strings left
    out but an asm statement's."""
    return {name for start, end, code in spans(relative, text) if code
            for name in IDENTIFIER.findall(text, start, end)}


def identifiers(root: pathlib.Path, images: list[str], loaded: dict[str, Image]) -> set[str]:
    """Every identifier of the images and common/: their C's and
    exports' code, their names files' names and their sidecars'."""
    found = set()
    folders = [root / REWRITTEN / name for name in images] + [root / folder for folder in SHARED_C]
    exports = [root / export_of(name) for name in images]
    for path in [path for folder in folders for path in folder.rglob('*')] + exports:
        if path.suffix in C_SUFFIXES and path.exists():
            found |= code_identifiers(path.relative_to(root), path.read_text())
    for name in images:
        found |= loaded[name].routines
        for file in NAMES_FILES:
            found |= {row[2] for row in table_rows(root / ANALYSIS / name / file) if len(row) > 2}
    return found


def mentions(root: pathlib.Path, news: set[str]) -> list[str]:
    """Where each new name is already written though not an identifier
    a rename collides with: in a comment, a string or a document's prose,
    or in code outside a static's scope; each place a warning."""
    warnings = []
    pattern = occurrence(sorted(news))
    for relative in searched(root):
        try:
            text = (root / relative).read_text()
        except UnicodeDecodeError:
            continue
        found: dict[tuple[str, str], list[int]] = {}
        for match, code in hits(text, spans(relative, text), pattern):
            kind = ('code outside its scope' if code else 'a comment') if relative.suffix in C_SUFFIXES \
                else 'a string or comment' if relative.suffix in LITERALS else 'the text'
            found.setdefault((match.group(1), kind), []).append(line_of(text, match.start()))
        for (new, kind), lines in found.items():
            warnings.append(f"{new} is already in {relative}, {kind}, line{'s' if len(lines) > 1 else ''} "
                            f"{', '.join(str(line) for line in lines)}")
    return warnings


def image_of(relative: pathlib.Path, images: list[str]) -> str | None:
    """The image a file is one of, by its folder: analysis/, decompiled/
    or rewritten/ IMAGE; None for a shared file."""
    parts = relative.parts
    for folder in (ANALYSIS, DECOMPILED, REWRITTEN):
        depth = len(folder.parts)
        if parts[:depth] == folder.parts and len(parts) > depth and parts[depth] in images:
            return parts[depth]
    return None


def generator(relative: pathlib.Path, text: str) -> str | None:
    """The make target that writes a generated file, None for one written by hand."""
    for pattern, target in GENERATED:
        if pattern.fullmatch(relative.as_posix()):
            return target
    head = '\n'.join(text.split('\n', MARKER_LINES)[:MARKER_LINES])
    return UNKNOWN_TARGET if GENERATED_MARKER.search(head) else None


def tracked(root: pathlib.Path) -> list[pathlib.Path]:
    """The files under root, relative to it: git's tracked files in a
    work tree, so that local scratch is left alone; else every file but
    SKIPPED_FOLDERS'."""
    if (root / '.git').exists():
        listed = subprocess.run(['git', 'ls-files', '-z'], cwd=root, capture_output=True, check=True, text=True)
        return sorted(pathlib.Path(path) for path in listed.stdout.split('\0') if path)
    found = []
    for folder, folders, files in os.walk(root):
        here = pathlib.Path(folder).relative_to(root)
        folders[:] = [f for f in folders if f not in SKIPPED_FOLDERS]
        found += [here / file for file in files]
    return sorted(found)


def searched(root: pathlib.Path):
    """Each text file to search, relative to root."""
    for relative in tracked(root):
        if (LEFT_OUT in relative.as_posix() or relative in OWN
                or any(relative.is_relative_to(path) for path in SKIPPED_PATHS)):
            continue
        if relative.suffix in EVERYWHERE + LITERALS or relative.name in EVERYWHERE_NAMES:
            yield relative


def asm_ranges(text: str) -> list[tuple[int, int]]:
    """Where each asm statement's operands lie, its parentheses balanced,
    comments and strings skipped."""
    ranges = []
    for start in C_ASM.finditer(text):
        depth, at = 1, start.end()
        while depth and at < len(text):
            literal = C_LITERAL.match(text, at)
            if literal:
                at = literal.end()
                continue
            depth += {'(': 1, ')': -1}.get(text[at], 0)
            at += 1
        ranges.append((start.end(), at))
    return ranges


def spans(relative: pathlib.Path, text: str) -> list[tuple[int, int, bool]]:
    """The file's text in pieces a rename may touch: (start, end, is it
    code), code meaning outside comments, for common/'s refusal."""
    if relative.suffix in C_SUFFIXES:
        asm = asm_ranges(text)
        asm_starts = [start for start, _ in asm]
        pieces, at = [], 0
        for literal in C_LITERAL.finditer(text):
            pieces.append((at, literal.start(), True))
            within = bisect.bisect_right(asm_starts, literal.start()) - 1
            if literal.group(1):
                pieces.append((literal.start(), literal.end(), False))
            elif within >= 0 and literal.start() < asm[within][1]:
                pieces.append((literal.start(), literal.end(), True))
            at = literal.end()
        return pieces + [(at, len(text), True)]
    if relative.suffix == '.py':
        return [(m.start(), m.end(), False) for m in PY_LITERAL.finditer(text)
                if m.group(1) or 'b' not in m.group(2).lower()]
    if relative.suffix == '.rs':
        return [(m.start(), m.end(), False) for m in RS_LITERAL.finditer(text) if m.group(1) or m.group(2)]
    return [(0, len(text), True)]


def occurrence(names: list[str]) -> re.Pattern:
    """A whole identifier among names: no word character either side, no
    member's dot or arrow before it, no file name's extension after it."""
    alternatives = '|'.join(re.escape(name) for name in sorted(names, key=len, reverse=True))
    return re.compile(r'(?<![\w.])(?<!->)(%s)(?!\w)(?!\.[A-Za-z_])' % alternatives)


def hits(text: str, pieces: list[tuple[int, int, bool]], pattern: re.Pattern) -> list[tuple[re.Match, bool]]:
    return [(m, code) for start, end, code in pieces for m in pattern.finditer(text, start, end)]


def line_of(text: str, at: int) -> int:
    return text.count('\n', 0, at) + 1


def new_name_refusals(root: pathlib.Path, images: list[str], loaded: dict[str, Image],
                      by_old: dict[str, dict[str, str]], static_names: set[str]) -> list[str]:
    """Why each new name may not be taken: an identifier already of its
    scope, a static's the name of any image's routine, or the pForth
    kernel's prefix on a routine not the kernel's."""
    refusals = []
    existing = identifiers(root, images, loaded)
    for old, renamed in by_old.items():
        for new in sorted(set(renamed.values())):
            if old in static_names:
                scope = [name for name, static_new in renamed.items() if static_new == new]
                routine_of = [name for name in images if new in loaded[name].routines]
                if routine_of:
                    refusals.append(f"{new}: the name of a routine of {', '.join(routine_of)}")
                elif new in identifiers(root, scope, loaded):
                    refusals.append(f"{new}: already an identifier of {', '.join(scope)} or common/")
            elif new in existing:
                refusals.append(f"{new}: already an identifier of an image or common/")
            if new.startswith(KERNEL_PREFIX) and not (old.startswith(KERNEL_PREFIX) or old in every(loaded, 'kernel')):
                refusals.append(f"{new}: {KERNEL_PREFIX} names the pForth kernel's routines, {old} is not one")
    return refusals


def plan(root: pathlib.Path, renames: list[tuple[str, str, str]]) -> Plan:
    """What the renames change, or why they are refused."""
    result = Plan()
    images = sorted(p.parent.name for p in (root / ANALYSIS).glob('*/names.tsv') if p.parent.name != LEFT_OUT)
    loaded = {name: load_image(root, name) for name in images}
    units = {name: unit(root, name) for name in images}
    file_statics = {name: statics(root, units[name]) for name in images}
    static_names = set()
    by_old: dict[str, dict[str, str]] = {}
    for rename in renames:
        if len(rename) != 3 or not all(WHOLE_IDENTIFIER.match(part) for part in rename[1:]):
            result.refusals.append(f"{' '.join(rename)}: not IMAGE OLD NEW, each name an identifier")
            continue
        image, old, new = rename
        if image != ALL and image not in loaded:
            result.refusals.append(f"{image}: no such image ({', '.join(images)} or {ALL})")
            continue
        holders = [name for name in images if old in loaded[name].routines]
        static_holders = [name for name in images if old in file_statics[name]]
        if holders and static_holders:
            result.refusals.append(f"{old}: both a routine of {', '.join(holders)} and a static of "
                                   f"{', '.join(static_holders)}")
            continue
        if static_holders:
            holders = static_holders
            static_names.add(old)
        targets = holders if image == ALL else [image] if image in holders else []
        if static_holders and targets and image != ALL:
            # a shared file's static is renamed in every image compiling it
            sites = file_statics[image][old]
            reached = [name for name in holders if file_statics[name][old] & sites]
            if len(reached) > 1:
                shared = sorted(site.as_posix() for site in sites if image_of(site, images) is None)
                result.refusals.append(f"{old}: a static of {', '.join(shared)}, which {', '.join(reached)} "
                                       f"compile; rename it in {ALL}")
                continue
        if not targets:
            result.refusals.append(f"{old}: neither a routine nor a static of {image}")
        for name in targets:
            if by_old.setdefault(old, {}).setdefault(name, new) != new:
                result.refusals.append(f"{old}: renamed twice in {name}")
    news = {}
    for old, renamed in by_old.items():
        for name, new in renamed.items():
            if news.setdefault((name, new), old) != old:
                result.refusals.append(f"{new}: the new name of both {news[(name, new)]} and {old} in {name}")
            if new in by_old:
                result.refusals.append(f"{new}: both a new name and an old one")
    result.refusals += new_name_refusals(root, images, loaded, by_old, static_names)
    for name in sorted(exempt_by_hand(root) - every(loaded, 'routines')):
        result.refusals.append(f"{name}: {EXEMPT_TABLE} exempts it, but no image has it")
    library = library_names(root, units)
    for file in sorted(exempt_files(root) - set(library)):
        result.refusals.append(f"{file}: {EXEMPT_FILES} exempts it, but no image has it")
    exempt = exemptions(root, loaded, library, file_statics)
    for old in by_old:
        kinds = [kind for kind, names in exempt if old in names]
        if kinds:
            result.refusals.append(f"{old}: exempt, {' and '.join(kinds)}")
    # Where a static's code is renamed: the files that define it, or for
    # a header's, every file of each image compiling it; and the new names
    # in each such file no one image owns, one unless the renames differ.
    reach: dict[str, set[pathlib.Path]] = {}
    shared_names: dict[tuple[str, pathlib.Path], set[str]] = {}
    for old in static_names:
        for name, new in by_old.get(old, {}).items():
            sites = file_statics[name][old]
            files = units[name] | {export_of(name)} if any(site.suffix == '.h' for site in sites) else sites
            reach.setdefault(old, set()).update(files)
            for relative in files:
                if image_of(relative, images) is None:
                    shared_names.setdefault((old, relative), set()).add(new)
    if result.refusals:
        return result
    result.warnings += mentions(root, {new for renamed in by_old.values() for new in renamed.values()})
    holders = {old: {name for name in images
                     if old in (file_statics[name] if old in static_names else loaded[name].routines)}
               for old in by_old}
    uniform = {old: next(iter(set(renamed.values())))
               for old, renamed in by_old.items()
               if len(set(renamed.values())) == 1 and set(renamed) >= holders[old]}
    pattern = occurrence(list(by_old))
    for relative in searched(root):
        try:
            text = (root / relative).read_text()
        except UnicodeDecodeError:
            continue
        found = hits(text, spans(relative, text), pattern)
        if not found:
            continue
        target = generator(relative, text)
        if target:
            result.generated.setdefault(target, []).append(relative)
            continue
        image = image_of(relative, images)
        shared_c = any(relative.is_relative_to(folder) for folder in SHARED_C)
        changes, lines = [], []
        for match, code in found:
            old = match.group(1)
            if old in static_names and code and relative.suffix in C_SUFFIXES and relative not in reach[old]:
                continue
            shared = shared_names.get((old, relative), set())
            if len(shared) > 1:
                result.refusals.append(f"{old}: {relative}:{line_of(text, match.start())} is compiled by images the "
                                       f"renames give it {len(shared)} names in")
                continue
            new = next(iter(shared), None) or (by_old[old].get(image) if image is not None else None)
            new = new or uniform.get(old)
            if new is not None:
                changes.append((match.start(), match.end(), new))
                lines.append(line_of(text, match.start()))
            elif image is not None and image in holders[old]:
                continue
            elif shared_c and code:
                result.refusals.append(f"{old}: {relative}:{line_of(text, match.start())} uses it in code every image "
                                       f"shares, and the renames give its holders two names or leave one out")
            else:
                result.by_hand.setdefault((relative, old), []).append(line_of(text, match.start()))
        if changes:
            out, at = [], 0
            for start, end, new in changes:
                out += [text[at:start], new]
                at = end
            result.edits[relative] = (''.join(out) + text[at:], lines)
    for old, renamed in by_old.items():
        if old in uniform:
            continue
        for name in renamed:
            for row in table_rows(root / ANALYSIS / name / NAMES_FILES[0]):
                if len(row) > 3 and row[2] == old and CARRIED_NOTE.search(row[4] if len(row) > 4 else ''):
                    result.warnings.append(f"{name}'s row of {old} is carried from its base by seed-names, which "
                                           f"brings the old name back; give it a hand row (make check-seed-names)")
    return result


def regenerate(result: Plan) -> list[str]:
    """The make targets to run after the edits, in order."""
    targets = set(result.generated)
    if any(relative.is_relative_to(REWRITTEN) or relative.is_relative_to(FIRMWARE / 'include')
           for relative in result.edits if relative.suffix in C_SUFFIXES):
        targets.add('format-c')
    if any(relative.name == NAMES_FILES[0] for relative in result.edits):
        targets.add('image-diff')
    ordered = [target for target in REGENERATE_ORDER if target in targets]
    return ordered + sorted(targets - set(ordered))


def run(root: pathlib.Path, renames: list[tuple[str, str, str]], dry_run: bool, check: bool) -> int:
    result = plan(root, renames)
    if result.refusals:
        for refusal in dict.fromkeys(result.refusals):
            print(f"refused: {refusal}")
        print("nothing changed")
        return 1
    for relative, (text, lines) in sorted(result.edits.items()):
        print(f"{relative}: {len(lines)} renamed, line{'s' if len(lines) > 1 else ''} "
              f"{', '.join(str(line) for line in sorted(set(lines)))}")
        if not dry_run:
            (root / relative).write_text(text)
    for target, paths in sorted(result.generated.items()):
        for relative in paths:
            print(f"{relative}: generated, not edited; make {target} rewrites it")
    for (relative, old), lines in result.by_hand.items():
        print(f"{relative}: {old} left for a hand edit, lines {', '.join(str(line) for line in lines)}")
    for warning in result.warnings:
        print(f"warning: {warning}")
    targets = regenerate(result)
    commands = ([['make', *targets]] if targets else []) + list(CHECKS)
    print("would run:" if dry_run else "then run:" if not check else "running:")
    for command in commands:
        print(f"    {' '.join(command)}")
    if dry_run or not check:
        return 0
    failed = [command for command in commands if subprocess.run(command, cwd=root).returncode]
    for command in failed:
        print(f"failed: {' '.join(command)}")
    return 1 if failed else 0


def main(argv: list[str] | None = None, root: pathlib.Path = ROOT) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--dry-run', action='store_true', help='print what would change, change nothing')
    parser.add_argument('--check', action='store_true', help='run the regenerating targets and the checks after')
    parser.add_argument('renames', nargs='+', help='RENAMES.tsv, or IMAGE OLD NEW triples')
    arguments = parser.parse_args(argv)
    if len(arguments.renames) != 1 and len(arguments.renames) % 3:
        parser.error('give RENAMES.tsv or IMAGE OLD NEW triples')
    return run(root, read_renames(arguments.renames), arguments.dry_run, arguments.check)


if __name__ == '__main__':
    sys.exit(main())
