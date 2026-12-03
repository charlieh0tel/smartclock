"""Checks that each image's export, decompiled/IMAGE/IMAGE.c and its
sidecar IMAGE.conventions.jsonl, is what a fresh export would give of
the hand-written files it includes, so that an export edited by hand
after a file is renamed, removed or a function moved, short of a new
export, cannot drift from them unseen.  Needs no Ghidra.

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
# The comment the exporter writes in a hand-written function's place.
WRITTEN_IN = re.compile(r'(?m)^/\* (\w+): rewritten in (\S+) \*/$')
# An include line; the exporter prints one blank line before each, so
# that more than one between two includes was never its.
INCLUDE_LINE = r'#include "[^"\n]*"\n'
EXTRA_BLANK = re.compile(rf'(?m)^({INCLUDE_LINE})\n\n+(?={INCLUDE_LINE})')
LAST_INCLUDE = re.compile(rf'(?m)^{INCLUDE_LINE}\Z')


def line_of(c: str, at: int) -> int:
    return c.count('\n', 0, at) + 1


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


def check(export: pathlib.Path) -> list[str]:
    def read(path):
        included = export.parent / path
        return included.read_text() if included.is_file() else None

    rows = [json.loads(line) for line in open(export.with_suffix(SIDECAR_SUFFIX))]
    return findings(export.read_text(), rows, read)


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
