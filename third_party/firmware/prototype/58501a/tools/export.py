"""Exports the 58501A prototype's image as C with Ghidra, from a bare
import into a new project.

    python3 -I third_party/firmware/prototype/58501a/tools/export.py GHIDRA PROJECT

GHIDRA is the install, PROJECT a new directory outside the repository or
ignored by git, whose log is PROJECT.log.  Runs the scripts of
tools/ghidra/ in the order docs/firmware/rewrite.md gives, less
SmartClockInstaller.java, since the image has no installer, and writes
decompiled/58501a-fiji_ege.c, its conventions sidecar and its symbols.

SmartClockSetup.java expects a boot vector table at 0 and the primary's
above it, 256 vectors each; this image has one table, at 0, of 96
vectors, code's padding after it.  So the scripts are copied into
PROJECT and the copies changed by PATCHES, each of which must be found
exactly once; tools/ghidra/ itself is not touched.  Fails
as tools/firmware/ghidra_export.py does, on the lines of the log that
say a script or the import failed.
"""

import importlib.util
import pathlib
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[5]
FIRMWARE = pathlib.Path('third_party/firmware')
PROTOTYPE = FIRMWARE / 'prototype/58501a'
FROZEN = FIRMWARE / 'prototype/frozen'
NAME = '58501a-fiji_ege'
SCRIPTS = 'tools/ghidra'
SETUP, EXPORTER = 'SmartClockSetup.java', 'SmartClockExportC.java'
PATCHES = (
    (SETUP, 'VECTOR_COUNT = 256;', 'VECTOR_COUNT = 96;'),
    (SETUP, '\t\tlong primaryVectors = primaryVectors();\n\t\tlabelVectors(BOOT_VECTORS, "boot");\n',
     '\t\tlong primaryVectors = BOOT_VECTORS;\n'),
    (SETUP, '\t\tcommentVectors(BOOT_VECTORS, "boot");\n', ''),
    # gas makes the reset code's move.l #0,D0 a moveq: given as bytes
    (EXPORTER, 'if (operands.stream().anyMatch(o -> o.contains(UNTRANSLATED))) {',
     'if (operands.stream().anyMatch(o -> o.contains(UNTRANSLATED))\n'
     '\t\t\t|| mnemonic.equals("move.l") && operands.get(0).matches("#(0x)?0") && instruction.getLength() == 6\n'
     '\t\t\t\t&& operands.get(1).startsWith("%d")) {'),
)

spec = importlib.util.spec_from_file_location('ghidra_export', ROOT / 'tools/firmware/ghidra_export.py')
ghidra_export = importlib.util.module_from_spec(spec)
sys.modules['ghidra_export'] = ghidra_export
spec.loader.exec_module(ghidra_export)


def copy_scripts(folder):
    shutil.copytree(ROOT / SCRIPTS, folder)
    for name, old, new in PATCHES:
        text = (folder / name).read_text()
        if text.count(old) != 1:
            sys.exit('%s: not one %r to patch; revisit PATCHES' % (name, old))
        (folder / name).write_text(text.replace(old, new))


def arguments(ghidra, project, scripts):
    analysis, include = PROTOTYPE / 'analysis', FROZEN / 'include'
    base = FROZEN / 'rewritten/z3801a-3543/types/smartclock.h'
    own = PROTOTYPE / 'rewritten/types/smartclock_58501a.h'
    types = ['types=%s' % path for path in (base, include / 'mc68331.h', include / 'mc68681.h', own)
             if (ROOT / path).exists()]
    return [
        str(ghidra / 'support/analyzeHeadless'), str(project), 'prototype',
        '-import', str(FIRMWARE / 'images/58501a-prototype' / (NAME + '.bin')),
        '-loader', 'BinaryLoader', '-loader-baseAddr', '0', '-processor', '68000:BE:32:CPU32',
        '-scriptPath', str(scripts),
        '-preScript', 'NoSwitch.java',
        '-postScript', 'SwitchPass.java',
        '-postScript', 'SmartClockSetup.java', *types,
        'names=%s' % (analysis / 'names.tsv'), 'names=%s' % (analysis / 'scpi-tree.tsv'),
        'scpi=%s' % (analysis / 'handlers.txt'), 'pforth=%s' % (analysis / 'pforth.txt'),
        '-postScript', 'SmartClockForth.java',
        '-postScript', 'SmartClockStackParameters.java',
        '-postScript', 'SmartClockFormatStrings.java',
        '-postScript', 'SmartClockUntyped.java', 'output=%s' % (analysis / 'untyped.tsv'),
        '-postScript', 'SmartClockExportC.java', str(PROTOTYPE / 'decompiled' / (NAME + '.c')),
        *('defines=%s' % (include / name) for name in ('mc68331.h', 'mc68681.h', 'psos-signals.h')),
        'results=%s' % (FROZEN / 'analysis/z3801a-3543/results.tsv'),
        'headers=%s' % (FIRMWARE / 'rewritten/common'),
    ]


def main(argv):
    ghidra, project = pathlib.Path(argv[0]).resolve(), pathlib.Path(argv[1]).resolve()
    ghidra_export.check_location(project)
    project.mkdir(parents=True)
    copy_scripts(project / 'scripts')
    (project / 'ghidra').mkdir()
    log = project.with_name(project.name + '.log')
    with log.open('w') as output:
        status = subprocess.run(arguments(ghidra, project / 'ghidra', project / 'scripts'), cwd=ROOT,
                                stdin=subprocess.DEVNULL, stdout=output, stderr=subprocess.STDOUT).returncode
    failures = ghidra_export.log_failures(log.read_text())
    if status:
        failures.append('analyzeHeadless exited %d' % status)
    print('\n'.join(failures) or 'ok')
    return 1 if failures else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
