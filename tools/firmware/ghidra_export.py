"""Exports images with Ghidra by the command the documents give, and
checks that command and each image's parameters for it.

    python3 -I tools/firmware/ghidra_export.py --ghidra GHIDRA --project PROJECT [--jobs N] [IMAGE ...]
    python3 -I tools/firmware/ghidra_export.py --check

docs/firmware/rewrite.md, "Reproducing", gives the command that exports
an image, an indented block running analyzeHeadless, with the shell
variables IMAGE, RECORDS, ENTRY and WITHOUT for what is the image's
own; it is this tool's COMMAND, word for word.  Each exported image's
document gives the variables' values, an indented block setting them
(docs/firmware/rewrite.md the Z3805A 3543B's; every other image's
docs/firmware/IMAGE.md): the image, the installer's records and entry
(SmartClockInstaller.java's arguments) and the files of common/ its
export leaves out (without=), the one source of each.

Exporting, without IMAGE every exported image, runs the command with
each image's values from the repository's root, GHIDRA the Ghidra
install and the image's project PROJECT/IMAGE, its log
PROJECT/IMAGE.log.  PROJECT must be new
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

--check fails, naming the document and line, if the command's block
is missing, given twice or anywhere but rewrite.md, or differs from
COMMAND, or if an image's values are missing, given twice or anywhere
but its document, or not in their form.  Needs no Ghidra.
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
# The document giving the command, and the image whose values it gives
# too, the rest each in its own document.
COMMAND_DOCUMENT = FIRMWARE_DOCS / 'rewrite.md'
ROOT_IMAGE = 'z3805a-3543b'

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
# The command's shell variables for what is each image's own, in the
# order an image's values set them.
VARIABLES = ('IMAGE', 'RECORDS', 'ENTRY', 'WITHOUT')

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
    """A document whose command block or values are missing, repeated,
    out of place or not in their form."""


@dataclasses.dataclass(frozen=True)
class Parameters:
    """What an image's values give of its own: SmartClockInstaller.java's
    arguments, the packed installer's records and its entry point, and
    the files of common/ its export leaves out, in their order."""

    records: str
    entry: str
    without: tuple[str, ...]


def command(image: str, records: str, entry: str, without: tuple[str, ...]) -> list[tuple[int, list[str]]]:
    """The command that exports image, as a block's lines: each one's
    level and words, without the words leaving files of common/ out."""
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
        (1, ['-postScript', INSTALLER_SCRIPT, records, entry]),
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
        *((2, [word]) for word in without),
        (2, [f'rewritten={rewritten}/{image}']),
    ]


def render() -> list[str]:
    """The command's block, line by line, as COMMAND gives it, the
    image's own as its shell variables."""
    image, records, entry, without = (f'${name}' for name in VARIABLES)
    lines = command(image, records, entry, (without,))
    return [CODE_INDENT + LEVEL_INDENT * level + ' '.join(words) + (CONTINUATION if i < len(lines) - 1 else '')
            for i, (level, words) in enumerate(lines)]


def render_values(image: str, parameters: Parameters) -> list[str]:
    """image's values block, line by line: the image, records and entry
    on one line, then the files left out, one to a line."""
    image_name, records, entry, without = VARIABLES
    lines = [f'{CODE_INDENT}{image_name}={image} {records}={parameters.records} {entry}={parameters.entry}']
    words = [WITHOUT + name for name in parameters.without]
    for i, word in enumerate(words):
        start = f"{without}='" if i == 0 else LEVEL_INDENT
        lines.append(CODE_INDENT + start + word + ("'" if i == len(words) - 1 else ''))
    return lines


def arguments(ghidra: pathlib.Path, project: pathlib.Path, image: str, parameters: Parameters) -> list[str]:
    """The command that exports image, its words with its values,
    GHIDRA's analyzeHeadless and the project's directory in place."""
    lines = command(image, parameters.records, parameters.entry, tuple(WITHOUT + name for name in parameters.without))
    words = [word for _, line in lines for word in line]
    return [str(ghidra / HEADLESS_PATH), str(project), *words[2:]]


def document(image: str) -> pathlib.Path:
    return COMMAND_DOCUMENT if image == ROOT_IMAGE else FIRMWARE_DOCS / f'{image}.md'


def exported_images() -> list[str]:
    """The images with an export, decompiled/IMAGE/IMAGE.c."""
    return sorted(path.parent.name for path in DECOMPILED.glob('*/*.c') if path.stem == path.parent.name)


def blocks(text: str) -> list[tuple[int, list[str]]]:
    """Each command block of a document: its first line's number and its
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


def values_blocks(text: str) -> list[tuple[int, str, list[str]]]:
    """Each values block of a document: its first line's number, the
    image it sets and its lines, the first setting IMAGE, to the end of
    its code block."""
    lines = text.splitlines()
    opening = f'{CODE_INDENT}{VARIABLES[0]}='
    found = []
    for start, line in enumerate(lines):
        if line.startswith(opening):
            end = start + 1
            while end < len(lines) and lines[end].startswith(CODE_INDENT):
                end += 1
            image = line[len(opening):].split()[0] if line[len(opening):].split() else ''
            found.append((start + 1, image, lines[start:end]))
    return found


def check_command(text: str, name: str):
    """Raises BlockError unless text, the document name, gives the
    command's block once, as COMMAND gives it."""
    own = blocks(text)
    if len(own) != 1:
        raise BlockError(f'{name}: {len(own)} export command blocks, not one')
    number, lines = own[0]
    expected = render()
    # A block that ends early or runs on differs from COMMAND in its last
    # line's continuation.
    for offset, (line, want) in enumerate(zip(lines, expected)):
        if line != want:
            raise BlockError(f'{name}:{number + offset}: the export command has {line.strip()!r}, '
                             f'the export runs {want.strip()!r}')


def parse(text: str, image: str, name: str) -> Parameters:
    """image's parameters from its document's text, name the document's
    for a failure; raises BlockError if its values are missing, given
    twice or not in their form."""
    own = [(number, lines) for number, each, lines in values_blocks(text) if each == image]
    if len(own) != 1:
        raise BlockError(f'{name}: {len(own)} export values blocks for {image}, not one')
    number, lines = own[0]
    try:
        assignments = [word.partition('=') for word in shlex.split('\n'.join(lines))]
    except ValueError as error:
        raise BlockError(f'{name}:{number}: {image}\'s export values do not parse: {error}') from None
    values = {key: value for key, _, value in assignments}
    keys = [key for key, _, _ in assignments]
    if keys not in (list(VARIABLES[:3]), list(VARIABLES)):
        raise BlockError(f'{name}:{number}: {image}\'s export values set {" ".join(keys)}, '
                         f'not {" ".join(VARIABLES[:3])} and, if any, {VARIABLES[3]}')
    words = values.get(VARIABLES[3], '').split()
    if any(not word.startswith(WITHOUT) for word in words):
        raise BlockError(f'{name}:{number}: {image}\'s {VARIABLES[3]} holds a word not {WITHOUT}NAME')
    parameters = Parameters(values[VARIABLES[1]], values[VARIABLES[2]], tuple(word[len(WITHOUT):] for word in words))
    expected = render_values(image, parameters)
    for offset, (line, want) in enumerate(zip(lines + [''] * len(expected), expected + [''] * len(lines))):
        if line != want:
            raise BlockError(f'{name}:{number + offset}: {image}\'s export values have {line.strip()!r}, '
                             f'their form is {want.strip()!r}')
    return parameters


def check(images: list[str]) -> list[str]:
    """Each failure of the documents' command block and values."""
    failures = []
    try:
        check_command(COMMAND_DOCUMENT.read_text(), str(COMMAND_DOCUMENT.relative_to(ROOT)))
    except BlockError as error:
        failures.append(str(error))
    for image in images:
        try:
            parse(document(image).read_text(), image, str(document(image).relative_to(ROOT)))
        except BlockError as error:
            failures.append(str(error))
    for path in sorted(DOCS.rglob('*.md')):
        text = path.read_text()
        if path != COMMAND_DOCUMENT:
            for number, _ in blocks(text):
                failures.append(f'{path.relative_to(ROOT)}:{number}: an export command block, '
                                f'which only {COMMAND_DOCUMENT.relative_to(ROOT)} gives')
        for number, image, _ in values_blocks(text):
            if image not in images:
                failures.append(f'{path.relative_to(ROOT)}:{number}: export values for {image}, not an exported image')
            elif path != document(image):
                failures.append(f'{path.relative_to(ROOT)}:{number}: export values for {image}, '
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
    parser.add_argument('--check', action='store_true', help="check the documents' export command and values, no Ghidra")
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
        print('\n'.join(failures) or "the export command and every image's values agree")
        return 1 if failures else 0
    try:
        check_command(COMMAND_DOCUMENT.read_text(), str(COMMAND_DOCUMENT))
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
