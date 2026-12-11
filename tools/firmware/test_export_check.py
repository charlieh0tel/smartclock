"""Tests of export_check.py's findings, on exports written here.

    python3 tools/firmware/test_export_check.py
"""

import unittest

from export_check import findings, function_rows, names_findings, set_order_findings

SHARED = '../../rewritten/common/screen.c'
OWN = '../../rewritten/image/screen.c'
HEADER = '../../rewritten/common/screen.h'
FILES = {
    HEADER: '',
    SHARED: 'void format_level(int level, char *text) {\n}\n',
    OWN: 'void mark_flag(char flag, char *text) {\n}\n',
}


def export(*comments: tuple[str, str], includes: tuple[str, ...] = (HEADER, SHARED, OWN), tail: str = '') -> str:
    """An export: its functions' comments, then its includes as the
    exporter prints them."""
    functions = ''.join(f'\n/* 00001000 */\n/* {name}: rewritten in {file} */\n' for name, file in comments)
    return functions + ''.join(f'\n#include "{path}"\n' for path in includes) + tail


def rows(*written: tuple[str, str | None]) -> list[dict]:
    return [{'name': name, **({'rewritten': file} if file else {})} for name, file in written]


CLEAN_ROWS = rows(('format_level', 'screen.c'), ('mark_flag', 'screen.c'))
CLEAN = (('format_level', 'screen.c'), ('mark_flag', 'screen.c'))


class Findings(unittest.TestCase):
    def test_clean(self):
        self.assertEqual(findings(export(*CLEAN), CLEAN_ROWS, FILES.get), [])

    def test_stale_file_name(self):
        found = findings(export(('format_level', 'screen_level.c'), CLEAN[1]),
                         rows(('format_level', 'screen_level.c'), CLEAN[1]),
                         FILES.get)
        self.assertEqual(len(found), 2)
        self.assertTrue(all('screen_level.c' in failure and SHARED in failure for failure in found))

    def test_not_defined(self):
        found = findings(export(*CLEAN, ('gone', 'screen.c')), [*CLEAN_ROWS, *rows(('gone', 'screen.c'))], FILES.get)
        self.assertEqual(len(found), 2)
        self.assertTrue(all('no file included defines it' in failure for failure in found))

    def test_disagree(self):
        found = findings(export(*CLEAN), rows(('format_level', 'screen.c'), ('mark_flag', 'other.c')), FILES.get)
        self.assertTrue(any('the sidecar says rewritten in other.c, the C in screen.c' in failure
                            for failure in found))

    def test_no_marker(self):
        found = findings(export(CLEAN[0]), rows(CLEAN[0], ('mark_flag', None)), FILES.get)
        self.assertTrue(any(failure.startswith('mark_flag: the C says not rewritten') for failure in found))
        self.assertTrue(any(failure.startswith('mark_flag: the sidecar says not rewritten') for failure in found))

    def test_comment_without_row(self):
        found = findings(export(*CLEAN), CLEAN_ROWS[:1], FILES.get)
        self.assertEqual(found, ['mark_flag: the C says rewritten in screen.c, and the sidecar has no such function'])

    def test_later_file_defines(self):
        settings = '../../rewritten/common/settings.c'
        files = {**FILES, settings: FILES[SHARED], OWN: FILES[OWN] + FILES[SHARED]}
        includes = (HEADER, SHARED, settings, OWN)
        self.assertEqual(findings(export(CLEAN[1], ('format_level', 'screen.c'), includes=includes),
                                  rows(CLEAN[1], ('format_level', 'screen.c')), files.get), [])
        found = findings(export(CLEAN[1], ('format_level', 'settings.c'), includes=includes),
                         rows(CLEAN[1], ('format_level', 'settings.c')), files.get)
        self.assertEqual(len(found), 2)
        self.assertTrue(all(OWN in failure for failure in found))

    def test_missing_include(self):
        found = findings(export(*CLEAN, includes=(HEADER, SHARED, OWN, '../../rewritten/common/gone.c')),
                         CLEAN_ROWS, FILES.get)
        self.assertEqual(found, ['includes ../../rewritten/common/gone.c, which does not exist'])

    def test_extra_blank_line(self):
        c = export(*CLEAN).replace(f'#include "{SHARED}"\n', f'#include "{SHARED}"\n\n')
        found = findings(c, CLEAN_ROWS, FILES.get)
        self.assertEqual(len(found), 1)
        self.assertIn(f'a blank line more than the exporter prints after #include "{SHARED}"', found[0])

    def test_trailing_blank_line(self):
        found = findings(export(*CLEAN, tail='\n'), CLEAN_ROWS, FILES.get)
        self.assertEqual(found, ['does not end with its last include, as the exporter prints it'])


NAMES = """# a names file
0x400\tfunction\tboot_reset\tread\t\t\tconvention=exception
0x8bc\tfunction\tboot_unpack\tread\tunpacks the installer
0x8000\tlabel\tinstaller_records\tread\tthe records

installer::0x100400\tfunction\tinstaller_init\tcontext\tinitializes it\t\tconvention=c
"""
NAMES_ROWS = [
    {'address': '00000400', 'name': 'boot_reset', 'convention': 'exception'},
    {'address': '000008bc', 'name': 'boot_unpack', 'note': 'unpacks the installer', 'convention': 'unknown'},
    {'address': 'installer::00100400', 'name': 'installer_init', 'note': 'initializes it', 'convention': 'c'},
]


def names_rows(changed: dict[str, dict]) -> list[dict]:
    """NAMES_ROWS, the row at each address given replaced by its own."""
    return [changed.get(row['address'], row) for row in NAMES_ROWS]


def sets(*names: str) -> str:
    return ''.join(f'__asm__(".set {name}, 0x1000");\n' for name in names)


class SetOrder(unittest.TestCase):
    def test_sorted_block(self):
        self.assertEqual(set_order_findings(sets('alpha', 'beta', 'gamma')), [])

    def test_misordered_pair(self):
        found = set_order_findings(sets('alpha', 'gamma', 'beta'))
        self.assertEqual(len(found), 1)
        self.assertIn('line 3', found[0])
        self.assertIn('.set beta follows .set gamma', found[0])

    def test_blocks_checked_apart(self):
        self.assertEqual(set_order_findings(sets('gamma') + '\n' + sets('alpha')), [])
        found = set_order_findings(sets('beta', 'alpha') + 'extern int x;\n' + sets('gamma', 'delta'))
        self.assertEqual(len(found), 2)
        self.assertIn('.set alpha follows .set beta', found[0])
        self.assertIn('.set delta follows .set gamma', found[1])

    def test_findings_includes_it(self):
        found = findings(sets('beta', 'alpha') + export(*CLEAN), CLEAN_ROWS, FILES.get)
        self.assertEqual(len(found), 1)
        self.assertIn('.set alpha follows .set beta', found[0])


class NamesFindings(unittest.TestCase):
    def test_clean(self):
        self.assertEqual(names_findings(NAMES_ROWS, function_rows([NAMES])), [])

    def test_stale_note(self):
        stale = {**NAMES_ROWS[1], 'note': 'unpacks it'}
        found = names_findings(names_rows({'000008bc': stale}), function_rows([NAMES]))
        self.assertEqual(found, ["boot_unpack: the sidecar's note is 'unpacks it', "
                                 "the names file's 'unpacks the installer'"])

    def test_last_row_stands(self):
        later = '0x8bc\tfunction\tboot_unpack_installer\tread\tcopies the records\n'
        current = {**NAMES_ROWS[1], 'name': 'boot_unpack_installer', 'note': 'copies the records'}
        self.assertEqual(names_findings(names_rows({'000008bc': current}), function_rows([NAMES, later])), [])
        found = names_findings(NAMES_ROWS, function_rows([NAMES, later]))
        self.assertEqual(len(found), 2)
        self.assertIn('boot_unpack: the sidecar names it boot_unpack, the names file boot_unpack_installer', found)

    def test_blank_note(self):
        blank = NAMES.replace('unpacks the installer', ' ')
        found = names_findings(NAMES_ROWS, function_rows([blank]))
        self.assertEqual(found, ["boot_unpack: the sidecar's note is 'unpacks the installer', the names file's None"])

    def test_vector_handler_without_convention(self):
        vector = '0x400\tfunction\tboot_reset\tread\tthe reset\n'
        self.assertEqual(names_findings(NAMES_ROWS, function_rows([NAMES, vector])), [])
        with_convention = vector.replace('\n', '\t\tconvention=exception\n')
        found = names_findings(NAMES_ROWS, function_rows([NAMES, with_convention]))
        self.assertEqual(found, ["boot_reset: the sidecar's note is None, the names file's 'the reset'"])

    def test_note_without_row(self):
        extra = {'address': '00000900', 'name': 'FUN_00000900', 'note': 'left over', 'convention': 'unknown'}
        found = names_findings([*NAMES_ROWS, extra], function_rows([NAMES]))
        self.assertEqual(found, ['FUN_00000900: the sidecar has a note, and no names-file function row '
                                 'at 00000900 gives one'])

    def test_function_missing(self):
        found = names_findings(NAMES_ROWS[:2], function_rows([NAMES]))
        self.assertEqual(found, ['installer_init: the names file gives a function at installer::00100400, '
                                 'and the sidecar has none'])


if __name__ == '__main__':
    unittest.main()
