"""Tests of ghidra_export.py: its arguments, its reading of a log, of
the documents' export command and of each image's values for it, and
an export run by a stand-in for analyzeHeadless.

    python3 tools/firmware/test_ghidra_export.py
"""

import contextlib
import io
import pathlib
import stat
import tempfile
import unittest

import ghidra_export
from ghidra_export import (BlockError, Parameters, check_command, check_location, log_failures, parse, parse_arguments,
                           prepare, render, render_values)

IMAGE = 'z3801a-3543'
PARAMETERS = Parameters('0xbbc', '0x10135c', ('bytes_equal.c', 'pwma.c'))
SUCCEEDED = '''INFO  REPORT: Execute script: SmartClockExportC.java 'results=error_failed.tsv'  (HeadlessAnalyzer)
INFO  SmartClockExportC.java> decompiled 2004, failed 0 -> z3801a-3543.c (GhidraScript)
INFO  REPORT: Analysis succeeded for file: file:///aborted/error/failed.bin (HeadlessAnalyzer)
WARN  Decompiling 0004e8fe, pcode error at 0005dc07: Invalid instruction address (DecompileCallback)
INFO  SmartClockStackParameters.java> 00038a1c port_report_errors: 4:1, 6:1 (GhidraScript)
INFO  REPORT: Save succeeded for: /z3801a-3543.bin (smartclock:/z3801a-3543.bin) (HeadlessAnalyzer)
INFO  REPORT: Import succeeded (HeadlessAnalyzer)
'''


def document(*blocks: list[str]) -> str:
    """A document holding blocks, each between prose."""
    return ''.join('Prose.\n\n' + '\n'.join(block) + '\n\n' for block in blocks) + 'More prose.\n'


def quietly(function, *arguments):
    """function's result, or the exit code of the SystemExit it raises,
    with what it prints left out."""
    with contextlib.redirect_stderr(io.StringIO()), contextlib.redirect_stdout(io.StringIO()):
        try:
            return function(*arguments)
        except SystemExit as exit:
            return exit.code


class Values(unittest.TestCase):
    def test_read(self):
        self.assertEqual(parse(document(render_values(IMAGE, PARAMETERS)), IMAGE, 'doc.md'), PARAMETERS)

    def test_no_without(self):
        bare = Parameters('0x8000', '0x1013a6', ())
        self.assertEqual(render_values(IMAGE, bare), ['    IMAGE=z3801a-3543 RECORDS=0x8000 ENTRY=0x1013a6'])
        self.assertEqual(parse(document(render_values(IMAGE, bare)), IMAGE, 'doc.md'), bare)

    def test_form(self):
        self.assertEqual(render_values(IMAGE, PARAMETERS), [
            '    IMAGE=z3801a-3543 RECORDS=0xbbc ENTRY=0x10135c',
            "    WITHOUT='without=bytes_equal.c",
            "      without=pwma.c'"])

    def test_beside_other_blocks(self):
        text = document(render_values(IMAGE, PARAMETERS), ['    make ghidra-export IMAGE=z3801a-3543'])
        self.assertEqual(parse(text, IMAGE, 'doc.md'), PARAMETERS)

    def test_missing(self):
        with self.assertRaisesRegex(BlockError, '0 export values blocks'):
            parse(document(render_values('z3815a-4010', PARAMETERS)), IMAGE, 'doc.md')

    def test_twice(self):
        with self.assertRaisesRegex(BlockError, '2 export values blocks'):
            parse(document(render_values(IMAGE, PARAMETERS), render_values(IMAGE, PARAMETERS)), IMAGE, 'doc.md')

    def test_order_changed(self):
        block = ['    IMAGE=z3801a-3543 ENTRY=0x10135c RECORDS=0xbbc']
        with self.assertRaisesRegex(BlockError, r'doc\.md:3: .* set IMAGE ENTRY RECORDS'):
            parse(document(block), IMAGE, 'doc.md')

    def test_unknown_variable(self):
        block = ['    IMAGE=z3801a-3543 RECORDS=0xbbc ENTRY=0x10135c JOBS=2']
        with self.assertRaisesRegex(BlockError, 'set IMAGE RECORDS ENTRY JOBS'):
            parse(document(block), IMAGE, 'doc.md')

    def test_without_word(self):
        block = render_values(IMAGE, PARAMETERS)
        block[1] = block[1].replace('without=', '')
        with self.assertRaisesRegex(BlockError, 'a word not without=NAME'):
            parse(document(block), IMAGE, 'doc.md')

    def test_unquoted(self):
        block = render_values(IMAGE, PARAMETERS)
        block[-1] = block[-1].removesuffix("'")
        with self.assertRaisesRegex(BlockError, 'do not parse'):
            parse(document(block), IMAGE, 'doc.md')

    def test_out_of_form(self):
        block = ["    IMAGE=z3801a-3543 RECORDS=0xbbc ENTRY=0x10135c WITHOUT='without=bytes_equal.c without=pwma.c'"]
        with self.assertRaisesRegex(BlockError, r"doc\.md:3: .* their form is 'IMAGE=z3801a-3543 RECORDS=0xbbc"):
            parse(document(block), IMAGE, 'doc.md')

    def test_line_added(self):
        block = render_values(IMAGE, PARAMETERS) + ['    # a comment']
        with self.assertRaises(BlockError):
            parse(document(block), IMAGE, 'doc.md')


class Command(unittest.TestCase):
    def test_variables(self):
        block = render()
        self.assertEqual(block[1], '      -import third_party/firmware/images/$IMAGE.bin \\')
        self.assertIn('      -postScript SmartClockInstaller.java $RECORDS $ENTRY \\', block)
        self.assertEqual(block[-2:], ['        $WITHOUT \\', '        rewritten=third_party/firmware/rewritten/$IMAGE'])

    def test_agrees(self):
        check_command(document(render()), 'doc.md')

    def test_missing(self):
        with self.assertRaisesRegex(BlockError, '0 export command blocks'):
            check_command(document(render_values(IMAGE, PARAMETERS)), 'doc.md')

    def test_twice(self):
        with self.assertRaisesRegex(BlockError, '2 export command blocks'):
            check_command(document(render(), render()), 'doc.md')

    def test_word_changed(self):
        block = [line.replace('SwitchPass.java', 'SwitchPasses.java') for line in render()]
        with self.assertRaisesRegex(BlockError, r"doc\.md:8: .*SwitchPasses\.java.* runs '-postScript SwitchPass\.java"):
            check_command(document(block), 'doc.md')

    def test_line_added(self):
        block = render()
        block.insert(4, '      -postScript Extra.java \\')
        with self.assertRaisesRegex(BlockError, 'Extra.java'):
            check_command(document(block), 'doc.md')

    def test_line_dropped(self):
        block = [line for line in render() if '-scriptPath' not in line]
        with self.assertRaisesRegex(BlockError, 'NoSwitch.java'):
            check_command(document(block), 'doc.md')

    def test_ended_early(self):
        block = render()
        block[10] = block[10].removesuffix(' \\')
        with self.assertRaisesRegex(BlockError, r"doc\.md:13: .* has 'types=third_party/firmware/include/mc68331\.h',"):
            check_command(document(block), 'doc.md')

    def test_indent_changed(self):
        block = [line.replace('      types=', '    types=') for line in render()]
        with self.assertRaises(BlockError):
            check_command(document(block), 'doc.md')

    def test_without_after_own_folder(self):
        block = render()
        block[-1], block[-2] = block[-2].removesuffix(' \\'), block[-1] + ' \\'
        with self.assertRaises(BlockError):
            check_command(document(block), 'doc.md')

    def test_an_image_instead(self):
        block = [line.replace('$IMAGE', IMAGE) for line in render()]
        with self.assertRaisesRegex(BlockError, 'z3801a-3543'):
            check_command(document(block), 'doc.md')

    def test_arguments(self):
        words = ghidra_export.arguments(pathlib.Path('/ghidra'), pathlib.Path('/projects/x'), IMAGE, PARAMETERS)
        self.assertEqual(words[:3], ['/ghidra/support/analyzeHeadless', '/projects/x', 'smartclock'])
        self.assertIn('third_party/firmware/images/z3801a-3543.bin', words)
        at = words.index('SmartClockInstaller.java')
        self.assertEqual(words[at + 1:at + 3], ['0xbbc', '0x10135c'])
        self.assertEqual(words[-3:], ['without=bytes_equal.c', 'without=pwma.c',
                                      'rewritten=third_party/firmware/rewritten/z3801a-3543'])
        self.assertFalse([word for word in words if '$' in word])


class Logs(unittest.TestCase):
    def test_succeeded(self):
        self.assertEqual(log_failures(SUCCEEDED), [])

    def test_script_error(self):
        log = SUCCEEDED.replace(
            'INFO  REPORT: Save', 'ERROR REPORT SCRIPT ERROR:  (HeadlessAnalyzer) java.lang.IllegalStateException: no names\n'
            '\tat SmartClockSetup.run(SmartClockSetup.java:1)\n'
            'INFO  REPORT: Save')
        self.assertEqual(log_failures(log), [
            'ERROR REPORT SCRIPT ERROR:  (HeadlessAnalyzer) java.lang.IllegalStateException: no names'])

    def test_exception_alone(self):
        line = 'java.lang.IllegalStateException: no names'
        self.assertEqual(log_failures(SUCCEEDED + line + '\n'), [line])

    def test_error_line(self):
        log = SUCCEEDED + 'ERROR Abort due to Headless analyzer error: bad option (HeadlessAnalyzer)\n'
        self.assertEqual(len(log_failures(log)), 1)

    def test_report_of_failure(self):
        for report in ('Import failed for file: x', 'Save failed for: x', 'Error trying to save changes to file: x',
                       'Failed to remove conflicting program file (x)'):
            with self.subTest(report=report):
                line = f'INFO  REPORT: {report} (HeadlessAnalyzer)'
                self.assertEqual(log_failures(SUCCEEDED + line + '\n'), [line])

    def test_aborted(self):
        line = 'WARN  Processing aborted as a result of post-script. (HeadlessAnalyzer)'
        self.assertEqual(log_failures(SUCCEEDED + line + '\n'), [line])

    def test_decompile_failed(self):
        log = SUCCEEDED.replace('failed 0', 'failed 2')
        self.assertEqual(log_failures(log), ['INFO  SmartClockExportC.java> decompiled 2004, failed 2 -> z3801a-3543.c (GhidraScript)'])

    def test_not_succeeded(self):
        log = SUCCEEDED.replace('INFO  REPORT: Import succeeded (HeadlessAnalyzer)\n', '')
        self.assertEqual(log_failures(log), ['no "REPORT: Import succeeded" in the log'])

    def test_empty(self):
        self.assertEqual(log_failures(''), ['no "REPORT: Import succeeded" in the log'])


class Arguments(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.folder.name)
        self.ghidra = self.root / 'ghidra'
        (self.ghidra / 'support').mkdir(parents=True)
        (self.ghidra / ghidra_export.HEADLESS_PATH).write_text('')

    def tearDown(self):
        self.folder.cleanup()

    def test_check(self):
        options = parse_arguments(['--check'])
        self.assertTrue(options.check)

    def test_check_alone(self):
        self.assertEqual(quietly(parse_arguments, ['--check', IMAGE]), 2)
        self.assertEqual(quietly(parse_arguments, ['--check', '--ghidra', str(self.ghidra)]), 2)

    def test_export_needs_both(self):
        self.assertEqual(quietly(parse_arguments, []), 2)
        self.assertEqual(quietly(parse_arguments, ['--ghidra', str(self.ghidra)]), 2)
        self.assertEqual(quietly(parse_arguments, ['--project', str(self.root / 'p')]), 2)

    def test_not_ghidra(self):
        self.assertEqual(quietly(parse_arguments, ['--ghidra', str(self.root), '--project', str(self.root / 'p')]), 2)

    def test_unknown_image(self):
        self.assertEqual(quietly(parse_arguments, ['--ghidra', str(self.ghidra), '--project', str(self.root / 'p'),
                                                   'z9999a-0000']), 2)

    def test_jobs(self):
        self.assertEqual(quietly(parse_arguments, ['--ghidra', str(self.ghidra), '--project', str(self.root / 'p'),
                                                   '--jobs', '0']), 2)

    def test_every_image(self):
        options = parse_arguments(['--ghidra', str(self.ghidra), '--project', str(self.root / 'p')])
        self.assertEqual(options.images, ghidra_export.exported_images())
        self.assertIn(ghidra_export.ROOT_IMAGE, options.images)

    def test_images(self):
        options = parse_arguments(['--ghidra', str(self.ghidra), '--project', str(self.root / 'p'), IMAGE])
        self.assertEqual(options.images, [IMAGE])

    def test_project_new(self):
        prepare(self.root / 'new/project')
        self.assertTrue((self.root / 'new/project').is_dir())

    def test_project_empty(self):
        (self.root / 'empty').mkdir()
        prepare(self.root / 'empty')

    def test_project_not_empty(self):
        (self.root / 'used').mkdir()
        (self.root / 'used/smartclock.gpr').write_text('')
        with self.assertRaisesRegex(ValueError, 'not an empty directory'):
            prepare(self.root / 'used')

    def test_project_a_file(self):
        (self.root / 'file').write_text('')
        with self.assertRaises(ValueError):
            prepare(self.root / 'file')

    def test_project_dot_element(self):
        with self.assertRaisesRegex(ValueError, 'starts with "."'):
            prepare(self.root / '.hidden/project')
        self.assertFalse((self.root / '.hidden').exists())

    def test_project_in_repository(self):
        for project in ('', 'docs', 'docs/new-project'):
            with self.subTest(project=project), self.assertRaisesRegex(ValueError, 'inside the repository'):
                check_location(ghidra_export.ROOT / project)
        with self.assertRaises(ValueError):
            prepare(ghidra_export.ROOT / 'docs/new-project')
        self.assertFalse((ghidra_export.ROOT / 'docs/new-project').exists())

    def test_project_in_ignored_directory(self):
        check_location(ghidra_export.ROOT / 'target')
        check_location(ghidra_export.ROOT / 'target/scratch/project')

    def test_project_outside_repository(self):
        check_location(self.root / 'project')


class Export(unittest.TestCase):
    """An export run by a stand-in analyzeHeadless that prints a log."""

    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.folder.name)
        self.ghidra = self.root / 'ghidra'
        (self.ghidra / 'support').mkdir(parents=True)

    def tearDown(self):
        self.folder.cleanup()

    def headless(self, log: str, status: int = 0):
        script = self.ghidra / ghidra_export.HEADLESS_PATH
        (self.root / 'log').write_text(log)
        script.write_text(f'#!/bin/sh\ncat "{self.root / "log"}"\necho "$@" > "{self.root / "arguments"}"\nexit {status}\n')
        script.chmod(script.stat().st_mode | stat.S_IXUSR)

    def main(self, *images: str) -> int:
        return quietly(ghidra_export.main, ['--ghidra', str(self.ghidra), '--project', str(self.root / 'p'), *images])

    def test_succeeded(self):
        self.headless(SUCCEEDED)
        self.assertEqual(self.main(IMAGE), 0)
        self.assertTrue((self.root / 'p' / IMAGE).is_dir())
        log = (self.root / 'p' / f'{IMAGE}.log').read_text()
        self.assertTrue(log.startswith(str(self.ghidra / ghidra_export.HEADLESS_PATH)))
        self.assertTrue((self.root / 'arguments').read_text().startswith(f'{self.root / "p" / IMAGE} smartclock -import'))

    def test_script_error_fails(self):
        self.headless(SUCCEEDED + 'ERROR REPORT SCRIPT ERROR:  (HeadlessAnalyzer) java.lang.IllegalStateException: no names\n')
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            self.assertEqual(ghidra_export.main(['--ghidra', str(self.ghidra), '--project', str(self.root / 'p'), IMAGE]), 1)
        self.assertIn(f'{IMAGE}: FAILED', output.getvalue())
        self.assertIn('SCRIPT ERROR:  (HeadlessAnalyzer) java.lang.IllegalStateException: no names', output.getvalue())

    def test_exit_status_fails(self):
        self.headless(SUCCEEDED, status=3)
        self.assertEqual(self.main(IMAGE), 1)

    def test_used_project_refused(self):
        self.headless(SUCCEEDED)
        (self.root / 'p').mkdir()
        (self.root / 'p/smartclock.gpr').write_text('')
        self.assertEqual(self.main(IMAGE), 1)
        self.assertFalse((self.root / 'arguments').exists())


if __name__ == '__main__':
    unittest.main()
