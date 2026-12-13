"""Checks the SCPI trees' figures the documents quote -- an image's
paths, and those of them with a setter -- against a fresh reading of
the image by smartclock-cli dump-scpi, or with --write rewrites them in
place.

    python3 -I tools/scpi_figures.py --cli SMARTCLOCK_CLI [--write]

A figure is found by the sentence around it (FIGURES), wherever in the
documents it is (tools/documents.py), and names its image by its tree's
file, docs/scpi/IMAGE.txt, or is SETTERS', of the one image it names.
Exits nonzero if a figure differs, or a sentence is found nowhere: one
reworded would otherwise go unchecked.
"""

import argparse
import functools
import importlib.util
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('documents', ROOT / 'tools/documents.py')
documents = importlib.util.module_from_spec(spec)
spec.loader.exec_module(documents)
IMAGES = ROOT / 'third_party/firmware/images'
# a dump-scpi line's mark of a path with a setter
SETTER = ' (set)'

# each sentence quoting an image's paths, its count and the image's tree
FIGURES = (
    re.compile(r'`(?P<image>[\w.-]+)\.txt` \((?P<count>\d+)\)'),
    re.compile(r'(?P<count>\d+) of them,\s+are `(?P<image>[\w.-]+)\.txt`'),
    re.compile(r'(?P<count>\d+) paths, is `(?P<image>[\w.-]+)\.txt`'),
)
# docs/scpi/z3801a.md's paths with a setter, of its one image
SETTERS = (re.compile(r'Of the (?P<count>\d+)\s+paths, (?P<setters>\d+) have a setter'), 'z3801a-3543')


def tree(cli, image):
    """image's paths as cli's dump-scpi prints them, a line a path."""
    path = IMAGES / f'{image}.bin'
    if not path.is_file():
        sys.exit(f'no image {documents.relative(path)}')
    return subprocess.run([cli, 'dump-scpi', path], capture_output=True, text=True, check=True).stdout.splitlines()


def counts(paths):
    """A tree's figures, by the group that quotes each."""
    return {'count': len(paths), 'setters': sum(path.endswith(SETTER) for path in paths)}


def check(texts, figures_of):
    """Puts the figures figures_of(image) gives into texts' sentences;
    the places whose figures differed."""
    patterns = [(pattern, None) for pattern in FIGURES] + [SETTERS]
    for pattern, image in patterns:
        if image is None and not texts.search(pattern):
            sys.exit(texts.not_once(pattern, []))
    texts.find(SETTERS[0])
    drift = []
    for path, text in list(texts.texts.items()):
        for pattern, image in patterns:
            def figure(match, image=image):
                values = figures_of(image or match.group('image'))
                quoted = match.group(0)
                for name in sorted(set(match.groupdict()) & set(values), key=match.start, reverse=True):
                    start, end = (at - match.start() for at in match.span(name))
                    quoted = quoted[:start] + str(values[name]) + quoted[end:]
                if quoted != match.group(0):
                    line = match.string.count('\n', 0, match.start()) + 1
                    drift.append(f'{documents.relative(path)}:{line}')
                return quoted
            text = pattern.sub(figure, text)
        texts.set(path, text)
    return drift


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--cli', type=pathlib.Path, required=True, help='the built smartclock-cli')
    parser.add_argument('--write', action='store_true')
    args = parser.parse_args()
    texts = documents.Documents()
    drift = check(texts, functools.cache(lambda image: counts(tree(args.cli, image))))
    if args.write:
        texts.write()
        return 0
    for place in drift:
        print(f'{place}: not what dump-scpi reads; make scpi-figures rewrites it')
    return 1 if drift else 0


if __name__ == '__main__':
    sys.exit(main())
