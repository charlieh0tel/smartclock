"""Checks that each image's export, decompiled/IMAGE/IMAGE.c and its
sidecar IMAGE.conventions.jsonl, is what a fresh export would give of
the hand-written files it includes and of the image's names files, so
that an export edited by hand after a file is renamed, removed or a
function moved, or left as it was after a names-file row changed, short
of a new export, cannot drift from them unseen.  Needs no Ghidra.

    python3 -I tools/firmware/export_check.py [EXPORT.c ...]

1. Each function's "rewritten in FILE" comment in the export and its
   sidecar's "rewritten" name the .c file the export includes that
   defines it, by its file's name, the last in the export's order where
   two do, as the exporter writes them (SmartClockExportC.java,
   rewritten(): the shared common/ before the image's own); and every
   function of the sidecar that an included file defines has both.
2. The comment and the sidecar agree.
3. Every file the export includes exists.
4. Two includes in a row are a blank line apart, and the export ends
   with its last include's line, as the exporter prints them.
5. Each sidecar function's name and note are what the image's names
   files give it today, as SmartClockSetup.java records them
   (applyNameLine, record) and the exporter copies them
   (writeConventions): at a function row's address, the last such row's
   name, and its note, none when blank or when commentVectors, finding
   the row with no convention, records an exception handler's without
   one; no note at an address no function row gives; and a function at
   every function row's address.  The convention and the stack are left
   out: SmartClockSetup.java reshapes the one and later scripts add to
   both, from the program.

Without arguments, checks every image's export.  Prints each failure
and a summary line per image; exits nonzero if any.
"""

import importlib.util
import json
import pathlib
import re
import sys
from collections.abc import Callable

ROOT = pathlib.Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('common_check', ROOT / 'tools/firmware/common_check.py')
common_check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(common_check)

SIDECAR_SUFFIX = '.conventions.jsonl'
# The names files each image's export block gives SmartClockSetup.java, in its order.
NAMES_FILES = ('names.tsv', 'scpi-tree.tsv', 'installer-scpi-tree.tsv')
# A names file's columns, as SmartClockSetup.java numbers them.
KIND_FIELD = 1
NAME_FIELD = 2
NOTE_FIELD = 4
CONVENTION_FIELD = 6
FUNCTION_ROW = 'function'
NAMES_COMMENT = '#'
# The installer overlay's prefix, on a names-file address and a sidecar's.
INSTALLER = 'installer::'
# The sidecar's width of an address, Ghidra's for a 32-bit space.
ADDRESS_DIGITS = 8
# The convention commentVectors records for a handler that has none.
VECTOR_CONVENTION = 'exception'
# The comment the exporter writes in a hand-written function's place.
WRITTEN_IN = re.compile(r'(?m)^/\* (\w+): rewritten in (\S+) \*/$')
# An include line; the exporter prints one blank line before each, so
# that more than one between two includes was never its.
INCLUDE_LINE = r'#include "[^"\n]*"\n'
EXTRA_BLANK = re.compile(rf'(?m)^({INCLUDE_LINE})\n\n+(?={INCLUDE_LINE})')
LAST_INCLUDE = re.compile(rf'(?m)^{INCLUDE_LINE}\Z')
# A `.set` line, as the exporter prints one; the name is a C identifier.
SET_LINE = re.compile(r'__asm__\("\.set (\w+), ')


def line_of(c: str, at: int) -> int:
    return c.count('\n', 0, at) + 1


def set_order_findings(c: str) -> list[str]:
    """The `.set` lines in a run, one line after another, that are not
    in ascending name order."""
    failures = []
    previous = None
    for number, line in enumerate(c.split('\n'), 1):
        match = SET_LINE.match(line)
        if match is None:
            previous = None
            continue
        name = match.group(1)
        if previous is not None and name < previous:
            failures.append(f'line {number}: .set {name} follows .set {previous}, out of ascending name order')
        previous = name
    return failures


def findings(c: str, rows: list[dict], read: Callable[[str], str | None]) -> list[str]:
    """The export's failures: its C, its sidecar's rows, and each
    included file's text by its path as the export writes it, None for
    one missing."""
    failures = []
    defining = {}
    for path in common_check.INCLUDE.findall(c):
        text = read(path)
        if text is None:
            failures.append(f'includes {path}, which does not exist')
        elif path.endswith('.c'):
            defining.update(dict.fromkeys(common_check.defined(text), path))
    for blank in EXTRA_BLANK.finditer(c):
        failures.append(f'line {line_of(c, blank.end(1))}: a blank line more than the exporter prints '
                        f'after {blank.group(1).strip()}')
    if common_check.INCLUDE.search(c) and not LAST_INCLUDE.search(c):
        failures.append('does not end with its last include, as the exporter prints it')
    failures += set_order_findings(c)
    comments = dict(WRITTEN_IN.findall(c))
    named = {row['name'] for row in rows}
    for name, file in comments.items():
        if name not in named:
            failures.append(f'{name}: the C says rewritten in {file}, and the sidecar has no such function')
    for row in rows:
        name = row['name']
        expected = defining.get(name)
        for where, file in (('sidecar', row.get('rewritten')), ('C', comments.get(name))):
            if file is not None and expected is None:
                failures.append(f'{name}: the {where} says rewritten in {file}, and no file included defines it')
            elif expected is not None and file != pathlib.PurePosixPath(expected).name:
                failures.append(f'{name}: the {where} says '
                                f'{"rewritten in " + file if file else "not rewritten"}, and {expected} defines it')
        if row.get('rewritten') != comments.get(name):
            failures.append(f'{name}: the sidecar says rewritten in {row.get("rewritten")}, '
                            f'the C in {comments.get(name)}')
    return failures


def sidecar_address(address: str) -> str:
    """A names-file address, 0x... or installer::0x..., as the sidecar writes it."""
    prefix = INSTALLER if address.startswith(INSTALLER) else ''
    return f'{prefix}{int(address.removeprefix(prefix), 16):0{ADDRESS_DIGITS}x}'


def function_rows(texts: list[str]) -> dict[str, list[str]]:
    """The names files' function rows by sidecar address, the last at an
    address the one that stands, as SmartClockSetup.java applies them."""
    functions = {}
    for text in texts:
        for line in re.split(r'\r\n|\r|\n', text):
            fields = line.split('\t')
            if line.strip() and not line.startswith(NAMES_COMMENT) and fields[KIND_FIELD] == FUNCTION_ROW:
                functions[sidecar_address(fields[0])] = fields
    return functions


def field(fields: list[str], index: int) -> str:
    return fields[index] if len(fields) > index else ''


def names_findings(rows: list[dict], functions: dict[str, list[str]]) -> list[str]:
    """The sidecar's rows' failures against the names files' function rows."""
    failures = []
    for row in rows:
        name, note = row['name'], row.get('note')
        fields = functions.get(row['address'])
        if fields is None:
            if note is not None:
                failures.append(f'{name}: the sidecar has a note, and no names-file function row at '
                                f'{row["address"]} gives one')
            continue
        if name != fields[NAME_FIELD]:
            failures.append(f'{name}: the sidecar names it {name}, the names file {fields[NAME_FIELD]}')
        expected = field(fields, NOTE_FIELD)
        if not expected.strip() or (not field(fields, CONVENTION_FIELD).strip()
                                    and row['convention'] == VECTOR_CONVENTION):
            expected = None
        if note != expected:
            failures.append(f'{name}: the sidecar\'s note is {note!r}, the names file\'s {expected!r}')
    exported = {row['address'] for row in rows}
    for address, fields in functions.items():
        if address not in exported:
            failures.append(f'{fields[NAME_FIELD]}: the names file gives a function at {address}, '
                            'and the sidecar has none')
    return failures


def check(export: pathlib.Path) -> list[str]:
    def read(path):
        included = export.parent / path
        return included.read_text() if included.is_file() else None

    rows = [json.loads(line) for line in open(export.with_suffix(SIDECAR_SUFFIX))]
    names = [(common_check.ANALYSIS / export.stem / file).read_text() for file in NAMES_FILES]
    return findings(export.read_text(), rows, read) + names_findings(rows, function_rows(names))


def main() -> int:
    exports = [pathlib.Path(path) for path in sys.argv[1:]] or sorted(common_check.DECOMPILED.glob('*/*.c'))
    status = 0
    for export in exports:
        failures = check(export)
        for failure in failures:
            print(f'{export.name}: {failure}')
        print(f'{export.stem}: {len(failures)} failures')
        status |= bool(failures)
    return status


if __name__ == '__main__':
    sys.exit(main())
