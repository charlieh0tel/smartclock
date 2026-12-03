"""Exports images with Ghidra, each by the command its document gives,
and checks those commands.

    python3 -I tools/firmware/ghidra_export.py --ghidra GHIDRA --project PROJECT [--jobs N] [IMAGE ...]
    python3 -I tools/firmware/ghidra_export.py --check

Each exported image's document gives the command that exports it, an
indented block running analyzeHeadless over the image
(docs/firmware/rewrite.md, "Reproducing", the Z3805A 3543B's; every
other image's in docs/firmware/IMAGE.md).  The blocks are the one
source of each image's parameters, the installer's records and entry
(SmartClockInstaller.java's arguments) and the files of common/ its
export leaves out (without=); the rest of every block is this tool's
COMMAND for the image, word for word.

Exporting, without IMAGE every exported image, runs each image's block
from the repository's root, GHIDRA the Ghidra install and the image's
project PROJECT/IMAGE, its log PROJECT/IMAGE.log.  PROJECT must be new
or an empty directory, so that a project this tool did not create is
never written: it refuses any other.  It refuses too a PROJECT with a
path element starting with '.', which Ghidra refuses, and one inside
the repository's work tree but not in a directory git ignores, as
target/ is.  analyzeHeadless goes on past an
exception in a script, exits 0 and saves what the scripts left, so
each log is read for what fails: a script error, a line logged as an
error, a Java exception, the headless analyzer's report of a failure
or an abort, a function the exporter failed to decompile, no report
of the import succeeding, or a nonzero exit.  Prints each image's
failing lines; exits nonzero if any image failed.

--check fails, naming the document and line, if an image's block is
missing, given twice or anywhere but its document, or differs from
COMMAND under its own parameters.  Needs no Ghidra.
"""

import argparse
import concurrent.futures
import dataclasses
import pathlib
import re
import shlex
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
DOCS = ROOT / 'docs'
FIRMWARE_DOCS = DOCS / 'firmware'
DECOMPILED = ROOT / 'third_party/firmware/decompiled'
# The image whose block docs/firmware/rewrite.md gives, the rest each in
# its own document.
ROOT_IMAGE = 'z3805a-3543b'
ROOT_DOCUMENT = FIRMWARE_DOCS / 'rewrite.md'

# A block's words for the Ghidra install's analyzeHeadless and for the
# image's project, which the export replaces with the arguments' paths.
HEADLESS = '"$GHIDRA"/support/analyzeHeadless'
PROJECT = '"$PROJECT"'
HEADLESS_PATH = 'support/analyzeHeadless'
PROJECT_NAME = 'smartclock'
# A block's indent, Markdown's for code, then its own for each level of
# the command: options, then a script's arguments.
CODE_INDENT = '    '
LEVEL_INDENT = '  '
CONTINUATION = ' \\'
INSTALLER_SCRIPT = 'SmartClockInstaller.java'
WITHOUT = 'without='

# A line of a log that fails the export: a script's error, a line
# logged at the error level, a Java exception's, or the headless
# analyzer's report of a failure, an error or an abort (its words, not
# a path it names).
FAILURE = re.compile(r'SCRIPT ERROR|^ERROR\b|^Exception in thread|^(?:[\w$]+\.)+[\w$]*(?:Exception|Error)\b'
                     r'|REPORT: (?:Error\b|Failed\b|(?:[\w-]+ )+failed\b)|Processing aborted|Abort due to')
# The exporter's count of the functions it decompiled and failed to.
DECOMPILED_COUNT = re.compile(r'SmartClockExportC\.java> decompiled \d+, failed (\d+)')
# The headless analyzer's report that the import, and so the scripts and
# the save, ran to the end.
SUCCEEDED = 'REPORT: Import succeeded'


class BlockError(Exception):
    """A document whose export block is missing, repeated, out of place
    or not COMMAND."""


@dataclasses.dataclass(frozen=True)
class Parameters:
    """What an image's block gives of its own: SmartClockInstaller.java's
    arguments, the packed installer's records and its entry point, and
    the files of common/ its export leaves out, in the block's order."""

    records: str
    entry: str
    without: tuple[str, ...]


def command(image: str, parameters: Parameters) -> list[tuple[int, list[str]]]:
    """The command that exports image, as a block's lines: each one's
    level and words."""
    firmware = 'third_party/firmware'
    rewritten = f'{firmware}/rewritten'
    analysis = f'{firmware}/analysis/{image}'
    return [
        (0, [HEADLESS, PROJECT, PROJECT_NAME]),
        (1, ['-import', f'{firmware}/images/{image}.bin']),
        (1, ['-loader', 'BinaryLoader', '-loader-baseAddr', '0', '-processor', '68000:BE:32:CPU32']),
        (1, ['-scriptPath', 'tools/ghidra']),
        (1, ['-preScript', 'NoSwitch.java']),
        (1, ['-postScript', 'SwitchPass.java']),
        (1, ['-postScript', 'SmartClockSetup.java']),
        (1, ['-postScript', INSTALLER_SCRIPT, parameters.records, parameters.entry]),
        (1, ['-postScript', 'SmartClockSetup.java']),
        (2, [f'types={rewritten}/{image}/types/smartclock.h']),
        (2, [f'types={firmware}/include/mc68331.h']),
        (2, [f'types={firmware}/include/mc68681.h']),
        (2, [f'names={analysis}/names.tsv']),
        (2, [f'names={analysis}/scpi-tree.tsv']),
        (2, [f'names={analysis}/installer-scpi-tree.tsv']),
        (2, [f'scpi={analysis}/handlers.txt']),
        (2, [f'pforth=docs/firmware/pforth/{image}.txt']),
        (1, ['-postScript', 'SmartClockForth.java']),
        (1, ['-postScript', 'SmartClockStackParameters.java']),
        (1, ['-postScript', 'SmartClockFormatStrings.java']),
        (1, ['-postScript', 'SmartClockExportC.java']),
        (2, [f'{firmware}/decompiled/{image}/{image}.c']),
        (2, [f'defines={firmware}/include/mc68331.h']),
        (2, [f'defines={firmware}/include/mc68681.h']),
        (2, [f'defines={firmware}/include/psos-signals.h']),
        (2, [f'results={analysis}/results.tsv']),
        (2, [f'rewritten={rewritten}/common']),
        *((2, [WITHOUT + name]) for name in parameters.without),
        (2, [f'rewritten={rewritten}/{image}']),
    ]


def render(image: str, parameters: Parameters) -> list[str]:
    """The block of image's document, line by line, as COMMAND gives it."""
    lines = command(image, parameters)
    return [CODE_INDENT + LEVEL_INDENT * level + ' '.join(words) + (CONTINUATION if i < len(lines) - 1 else '')
            for i, (level, words) in enumerate(lines)]


def arguments(ghidra: pathlib.Path, project: pathlib.Path, image: str, parameters: Parameters) -> list[str]:
    """The command that exports image, its words with GHIDRA's
    analyzeHeadless and the project's directory in place."""
    words = [word for _, line in command(image, parameters) for word in line]
    return [str(ghidra / HEADLESS_PATH), str(project), *words[2:]]


def document(image: str) -> pathlib.Path:
    return ROOT_DOCUMENT if image == ROOT_IMAGE else FIRMWARE_DOCS / f'{image}.md'


def exported_images() -> list[str]:
    """The images with an export, decompiled/IMAGE/IMAGE.c."""
    return sorted(path.parent.name for path in DECOMPILED.glob('*/*.c') if path.stem == path.parent.name)


def blocks(text: str) -> list[tuple[int, list[str]]]:
    """Each export block of a document: its first line's number and its
    lines, the first running analyzeHeadless, to the last continued."""
    lines = text.splitlines()
    found = []
    for start, line in enumerate(lines):
        if line.strip().startswith(HEADLESS):
            end = start
            while lines[end].endswith(CONTINUATION.strip()) and end + 1 < len(lines):
                end += 1
            found.append((start + 1, lines[start:end + 1]))
    return found


def block_image(lines: list[str]) -> str | None:
    """The image a block imports."""
    match = re.search(r'-import \S*/images/(\S+)\.bin', ' '.join(lines))
    return match and match.group(1)


def parameters_of(lines: list[str]) -> Parameters:
    """What a block gives of its own, read from its words."""
    words = ' '.join(line.rstrip('\\') for line in lines).split()
    try:
        at = words.index(INSTALLER_SCRIPT)
        records, entry = words[at + 1], words[at + 2]
    except (ValueError, IndexError):
        records = entry = ''
    return Parameters(records, entry, tuple(word[len(WITHOUT):] for word in words if word.startswith(WITHOUT)))


def parse(text: str, image: str, name: str) -> Parameters:
    """image's parameters from its document's text, name the document's
    for a failure; raises BlockError if its block is missing, repeated
    or not COMMAND."""
    own = [(number, lines) for number, lines in blocks(text) if block_image(lines) == image]
    if len(own) != 1:
        raise BlockError(f'{name}: {len(own)} export blocks for {image}, not one')
    number, lines = own[0]
    parameters = parameters_of(lines)
    expected = render(image, parameters)
    # A block that ends early or runs on differs from COMMAND in its last
    # line's continuation.
    for offset, (line, want) in enumerate(zip(lines, expected)):
        if line != want:
            raise BlockError(f'{name}:{number + offset}: {image}\'s export block has {line.strip()!r}, '
                             f'the export runs {want.strip()!r}')
    return parameters


def check(images: list[str]) -> list[str]:
    """Each failure of the documents' export blocks."""
    failures = []
    for image in images:
        try:
            parse(document(image).read_text(), image, str(document(image).relative_to(ROOT)))
        except BlockError as error:
            failures.append(str(error))
    for path in sorted(DOCS.rglob('*.md')):
        for number, lines in blocks(path.read_text()):
            image = block_image(lines)
            if image not in images:
                failures.append(f'{path.relative_to(ROOT)}:{number}: an export block for {image}, not an exported image')
            elif path != document(image):
                failures.append(f'{path.relative_to(ROOT)}:{number}: an export block for {image}, '
                                f'which only {document(image).relative_to(ROOT)} gives')
    return failures


def log_failures(log: str) -> list[str]:
    """The lines of an export's log that fail it, and a line of its own
    for what the log lacks."""
    failures = [line for line in log.splitlines() if FAILURE.search(line)]
    failures += [line for line in log.splitlines()
                 if (match := DECOMPILED_COUNT.search(line)) and int(match.group(1))]
    if SUCCEEDED not in log:
        failures.append(f'no "{SUCCEEDED}" in the log')
    return failures


def check_location(project: pathlib.Path):
    """Refuses a project Ghidra would refuse, a path with an element
    starting with '.', and one inside the repository's work tree but
    not in a directory git ignores (target/, say)."""
    path = project.resolve()
    if any(part.startswith('.') for part in path.parts):
        raise ValueError(f'{project}: an element of {path} starts with ".", which Ghidra refuses')
    if not path.is_relative_to(ROOT):
        return
    status = subprocess.run(['git', '-C', str(ROOT), 'check-ignore', '-q', '--', f'{path.relative_to(ROOT)}/'],
                            stdin=subprocess.DEVNULL).returncode
    if status == 1:
        raise ValueError(f'{project} is inside the repository and not in a directory git ignores')
    if status:
        raise ValueError(f'git check-ignore exited {status} for {project}')


def prepare(project: pathlib.Path):
    """Makes project, refusing anything but a new or empty directory in
    a place check_location allows."""
    check_location(project)
    if project.exists() and (not project.is_dir() or any(project.iterdir())):
        raise ValueError(f'{project} exists and is not an empty directory; name a new one')
    project.mkdir(parents=True, exist_ok=True)


def export(ghidra: pathlib.Path, project: pathlib.Path, image: str, parameters: Parameters) -> list[str]:
    """Exports image into its project under project, writing its log
    beside it; the failures its log and exit give."""
    words = arguments(ghidra, project / image, image, parameters)
    (project / image).mkdir()
    log = project / f'{image}.log'
    with log.open('w') as output:
        output.write(shlex.join(words) + '\n')
        output.flush()
        status = subprocess.run(words, cwd=ROOT, stdin=subprocess.DEVNULL, stdout=output,
                                stderr=subprocess.STDOUT).returncode
    failures = log_failures(log.read_text())
    if status:
        failures.append(f'analyzeHeadless exited {status}')
    return failures


def parse_arguments(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--check', action='store_true', help="check the documents' export blocks, no Ghidra")
    parser.add_argument('--ghidra', type=pathlib.Path, help='the Ghidra install')
    parser.add_argument('--project', type=pathlib.Path, help='a new or empty directory for the projects and logs')
    parser.add_argument('--jobs', type=int, default=1, help='images exported at once')
    parser.add_argument('images', nargs='*', metavar='IMAGE', help='the images, by default every exported one')
    options = parser.parse_args(argv)
    known = exported_images()
    unknown = [image for image in options.images if image not in known]
    if unknown:
        parser.error(f'not an exported image: {" ".join(unknown)}; the images: {" ".join(known)}')
    if options.check:
        if options.ghidra or options.project or options.images:
            parser.error('--check takes no other argument')
        return options
    if not options.ghidra or not options.project:
        parser.error('exporting needs --ghidra and --project')
    if not (options.ghidra / HEADLESS_PATH).is_file():
        parser.error(f'no {HEADLESS_PATH} in {options.ghidra}')
    if options.jobs < 1:
        parser.error('--jobs is at least 1')
    options.images = options.images or known
    return options


def main(argv: list[str]) -> int:
    options = parse_arguments(argv)
    if options.check:
        failures = check(exported_images())
        print('\n'.join(failures) or 'every export block agrees with the export')
        return 1 if failures else 0
    try:
        parameters = {image: parse(document(image).read_text(), image, str(document(image))) for image in options.images}
        prepare(options.project)
    except (BlockError, ValueError) as error:
        print(error, file=sys.stderr)
        return 1
    project = options.project.resolve()
    failed = []
    with concurrent.futures.ThreadPoolExecutor(options.jobs) as pool:
        runs = {image: pool.submit(export, options.ghidra.resolve(), project, image, parameters[image])
                for image in options.images}
        for image, run in runs.items():
            failures = run.result()
            print(f'{image}: {"FAILED" if failures else "ok"} ({project / image}.log)', flush=True)
            for failure in failures:
                print(f'  {failure}')
            if failures:
                failed.append(image)
    if failed:
        print(f'failed: {" ".join(failed)}')
    return 1 if failed else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
