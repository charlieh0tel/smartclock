"""Takes the prototypes' frozen copy of what they are made from, the
Z3801A 3543's files, from a commit, HEAD unless named.

    python3 -I third_party/firmware/prototype/freeze.py [COMMIT | --check]

Writes frozen/ beside this script, laid out as third_party/firmware/ is,
and frozen/COMMIT, the commit's hash, and prints each file that changed
and by how many lines.  --check writes nothing, and fails if frozen/ is
not what the commit in frozen/COMMIT gives, which the clone must have.

The copy is what the prototypes' scripts and C read and no more: of the
export's sidecar each function's SIDECAR_KEYS, and the types header with
the shared headers it includes put in and its comments taken out, by
m68k-linux-gnu-gcc.  The rest is copied whole.  The images, which do not
change, are read in place.  `make freeze-prototypes` runs this, then
makes the Z3809A's analysis again.
"""

import argparse
import difflib
import json
import pathlib
import posixpath
import re
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
FROZEN = HERE / 'frozen'
COMMIT = 'COMMIT'
FIRMWARE = 'third_party/firmware'
BASE = 'z3801a-3543'
WHOLE = ('analysis/%s/names.tsv' % BASE, 'analysis/%s/modules.tsv' % BASE, 'analysis/%s/handlers.txt' % BASE,
         'analysis/%s/results.tsv' % BASE, 'include/mc68331.h', 'include/mc68681.h', 'include/psos-signals.h')
SIDECAR = 'decompiled/%s/%s.conventions.jsonl' % (BASE, BASE)
TYPES = 'rewritten/%s/types/smartclock.h' % BASE
# what tools/firmware/image_diff.py's load_base reads of a function
SIDECAR_KEYS = ('address', 'name', 'family', 'convention')
INCLUDE = re.compile(r'^#include "([^"]+)"$', re.M)


def git(*words):
    return subprocess.run(['git', '-C', ROOT, *words], capture_output=True, text=True, check=True).stdout


def at(commit, path):
    """A file of third_party/firmware/ as the commit has it."""
    return git('show', '%s:%s/%s' % (commit, FIRMWARE, path))


def sidecar(text):
    rows = map(json.loads, text.splitlines())
    return ''.join(json.dumps({key: row[key] for key in SIDECAR_KEYS if key in row}, separators=(',', ':')) + '\n'
                   for row in rows)


def included(commit, path):
    """A header's text, each #include "PATH" replaced by that header's."""
    folder = posixpath.dirname(path)
    return INCLUDE.sub(lambda m: included(commit, posixpath.normpath(posixpath.join(folder, m.group(1)))),
                       at(commit, path))


def without_comments(header):
    return subprocess.run(['m68k-linux-gnu-gcc', '-fpreprocessed', '-dD', '-E', '-P', '-x', 'c', '-'], input=header,
                          capture_output=True, text=True, check=True).stdout


def contents(commit):
    """The copy's files by path, as the commit gives them."""
    return {COMMIT: commit + '\n', SIDECAR: sidecar(at(commit, SIDECAR)),
            TYPES: without_comments(included(commit, TYPES)), **{path: at(commit, path) for path in WHOLE}}


def changed(files):
    """Each file that is not as given, with the lines added and removed."""
    held = {path.relative_to(FROZEN).as_posix(): path.read_text() for path in FROZEN.rglob('*') if path.is_file()}
    for path in sorted(held.keys() | files.keys()):
        old, new = held.get(path, '').splitlines(), files.get(path, '').splitlines()
        if held.get(path) != files.get(path):
            lines = list(difflib.unified_diff(old, new, n=0, lineterm=''))[2:]
            yield path, sum(line[0] == '+' for line in lines), sum(line[0] == '-' for line in lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('commit', nargs='?', default='HEAD')
    parser.add_argument('--check', action='store_true')
    arguments = parser.parse_args()
    commit = (FROZEN / COMMIT).read_text().strip() if arguments.check else arguments.commit
    files = contents(git('rev-parse', '--verify', commit + '^{commit}').strip())
    found = list(changed(files))
    for path, added, removed in found:
        print('%s: +%d -%d' % (path, added, removed))
    if arguments.check:
        return 1 if found else 0
    for path, text in files.items():
        (FROZEN / path).parent.mkdir(parents=True, exist_ok=True)
        (FROZEN / path).write_text(text)
    if not found:
        print('frozen/ is as it was')
    return 0


if __name__ == '__main__':
    sys.exit(main())
