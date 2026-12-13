"""Tests of rename_functions.py on a tree written here: three images'
tables, exports and C, their statics, common/'s C and a header's static
inline, a library file and a soft-float binding, installer files, the
pForth tables, the compiler's library list, the tables of names and
files exempt by hand, a document, a record, a generated table, a tool
and a crate's test.

    python3 tools/firmware/test_rename_functions.py
"""

import contextlib
import io
import pathlib
import tempfile
import unittest
import unittest.mock

import rename_functions

TREE = {
    'third_party/firmware/analysis/imga/names.tsv': (
        '# names\n'
        '0x100\tfunction\talpha\tcontext\tcalls beta\tvoid alpha(void)\n'
        '0x200\tfunction\tbeta\tcontext\tthe second\n'
        '0x300\tfunction\tscpi_query_X\tcontext\t:X?\n'
        '0x400\tfunction\tdiag_word\tcontext\tthe word\n'
        '0x500\tfunction\tforth_kern\tcontext\tthe kernel\n'
        '0x600\tfunction\tmemcpy\tcontext\tcopies\n'
        '0x700\tfunction\tboot_start\tcontext\tboots\n'
        '0x800\tfunction\tkernel_x\tcontext\tpSOS\n'
        '0x900\tfunction\tdelta\tcontext\tthe fourth (from the IMGB, by image_diff: relocated)\n'
        '0xa00\tfunction\tzeta\tcontext\tthe sixth\n'
        '0xb00\tfunction\tsetjmp\tcontext\tthe library routine\n'
        '0xc00\tfunction\tstart_x\tcontext\tthe entry\n'
        '0xd00\tfunction\tenter_installer\tcontext\tthe primary\'s exit to the installer\n'
        'installer::0xe00\tfunction\tinstaller_alpha\tcontext\tthe installer\'s alpha\n'
        'installer::0xf00\tfunction\tinstaller_kernel\tcontext\tthe installer\'s, in no hand-written file\n'
    ),
    'third_party/firmware/analysis/imga/notes.md': 'helper heads each record\n',
    'third_party/firmware/analysis/imga/handlers.txt': ':X 0x300 -\n',
    'third_party/firmware/analysis/imgb/names.tsv': (
        '0x1100\tfunction\talpha\tcontext\tthe first\n'
        '0x1200\tfunction\tgamma\tcontext\tthe third\n'
        '0x1900\tfunction\tdelta\tcontext\tthe fourth\n'
    ),
    'third_party/firmware/analysis/imgc/names.tsv': (
        '0x2100\tfunction\tomega\tcontext\tthe last\n'
        '0x2200\tfunction\ttext_copy\tcontext\tthe library\'s\n'
        '0x2300\tfunction\tfloat_sum\tcontext\tthe soft float\'s\n'
    ),
    'third_party/firmware/decompiled/imga/imga.c': (
        'void alpha(void);\n/* alpha: rewritten in a.c */\n__asm__("jsr alpha");\n'
        '#include "../../rewritten/common/h.h"\n#include "../../rewritten/common/shared.c"\n'
    ),
    'third_party/firmware/decompiled/imgb/imgb.c': (
        '#include "../../rewritten/common/c.c"\n#include "../../rewritten/common/installer/installer_log.c"\n'
    ),
    'third_party/firmware/decompiled/imgc/imgc.c': (
        '#include "../../rewritten/common/h.h"\n#include "../../rewritten/common/shared.c"\n'
        '#include "../../rewritten/imgc/bindings/softfloat.h"\n#include "../../rewritten/common/string.c"\n'
    ),
    'third_party/firmware/decompiled/imga/imga.conventions.jsonl': (
        '{"address":"00000100","name":"alpha","rewritten":"a.c"}\n'
        '{"address":"00000200","name":"beta"}\n'
        '{"address":"00000300","name":"scpi_query_X"}\n'
        '{"address":"00000400","name":"diag_word"}\n'
        '{"address":"00000500","name":"forth_kern"}\n'
        '{"address":"00000600","name":"memcpy"}\n'
        '{"address":"00000700","name":"boot_start","rewritten":"boot.c"}\n'
        '{"address":"00000800","name":"kernel_x","family":"psos"}\n'
        '{"address":"00000900","name":"delta"}\n'
        '{"address":"00000d00","name":"enter_installer"}\n'
        '{"address":"installer::00000e00","name":"installer_alpha","rewritten":"installer/installer_a.c"}\n'
        '{"address":"installer::00000f00","name":"installer_kernel"}\n'
    ),
    'third_party/firmware/decompiled/imgb/imgb.conventions.jsonl': (
        '{"address":"00001100","name":"alpha"}\n'
        '{"address":"00001200","name":"gamma"}\n'
        '{"address":"00001900","name":"delta"}\n'
    ),
    'third_party/firmware/rewritten/imga/a.c': (
        'void alpha(void) {\n  puts("alpha");\n  __asm__ volatile("jsr alpha" : : : "cc");\n'
        '  s.alpha = delta();\n}\n/* alpha, not alpha.c */\nint look(void) { return peek(); }\n'
    ),
    'third_party/firmware/rewritten/imga/log.c': (
        'static int helper(void) {\n  return puts("helper");\n}\n'
        'int user(void) {\n  return helper();  /* helper */\n}\n'
    ),
    'third_party/firmware/rewritten/imga/other.c': '/* helper, in log.c */\nint count(void) { int helper = 0; return helper; }\n',
    'third_party/firmware/rewritten/imga/installer/installer_a.c': (
        'static int installer_step(void) { return 1; }\nvoid installer_alpha(void) { installer_step(); }\n'
    ),
    'third_party/firmware/rewritten/common/installer/installer_log.c': 'static void installer_note(void) {}\n',
    'third_party/firmware/rewritten/imgb/b.c': (
        'void alpha(void) {}\nint delta(void) { return 0; }\nstatic int share_helper(void) { int peek = 1; return peek; }\n'
    ),
    'third_party/firmware/rewritten/imgb/log.c': (
        'static int helper(void);\nint only_b;\nstatic void zeta(void) {}\nstatic int helper(void) { return only_b; }\n'
    ),
    'third_party/firmware/rewritten/common/c.c': 'void gamma(void) { alpha(); }\n/* delta, planned_name */\n',
    'third_party/firmware/rewritten/common/shared.c': (
        'static int share_helper(void) { return peek(); }\nint shared(void) { return share_helper(); }\n'
    ),
    'third_party/firmware/rewritten/common/h.h': 'static inline int peek(void) { return 0; }\n',
    'third_party/firmware/rewritten/common/string.c': (
        'static int text_step(void) { return 1; }\nint text_copy(void) { return text_step(); }\n'
    ),
    'third_party/firmware/rewritten/imgc/bindings/softfloat.h': (
        '__attribute__((always_inline)) static inline int float_sum(int a,\n    int b) {\n  return a + b;\n}\n'
    ),
    'third_party/firmware/rewritten/imgc/kept.c': 'static __attribute__((used, noipa)) void kept(void) {}\n',
    'third_party/firmware/rewritten/imgc/c.c': '/* share_helper, in common/shared.c */\nint see(void) { return peek(); }\n',
    'docs/firmware/pforth/imga-words.md': (
        '## The kernel words\n\n| Word | Header | Code | Flags |\n| --- | --- | --- | --- |\n'
        '| `kern` | `0x1000` | `0x500` |  |\n\n'
        '## The diagnostic words\n\n| Word | Code | Stack | Description |\n| --- | --- | --- | --- |\n'
        '| `word` | `0x400` | 0 -- 0 |  |\n'
    ),
    'docs/firmware/pforth/58503a-3633-words.md': 'alpha\n',
    'docs/firmware/rename-exempt.tsv': '# names exempt by hand\nname\treason\nstart_x\tthe entry\n',
    'docs/firmware/rename-exempt-files.tsv': (
        '# files exempt by hand\nfile\treason\nstring.c\tthe strings\nbindings/softfloat.h\tthe soft float\n'
    ),
    'docs/firmware/log.md': 'helper heads each record.\nplanned_name, later.\n',
    'docs/firmware/notes.md': 'alpha calls beta and delta; alpha.c, harness.alpha.\n',
    'docs/records/notes.md': 'alpha calls beta.\n',
    'docs/firmware/diff/imga-vs-imgb.tsv': 'alpha\tidentical\n',
    'tools/firmware/function_check.py': 'STATES = {"alpha": 1}  # alpha\nalpha = b"alpha"\n',
    'crates/smartclock/tests/loop_firmware.rs': 'let alpha = names["alpha"]; // alpha\nlet c = \'"\';\n',
}


# The compiler's manual as pdftotext gives it: the table's name in the
# contents first, then the table, and a name after its end.
MANUAL = (
    'List of All Library Routines ........ 136\n'
    '                        List of All Library Routines\n'
    '                        The following table lists all of the library routines shipped with this compiler.\n'
    ' Index      Definition name        Library              Index       Definition name         Library\n'
    '         __doprnt                   libc.a                      __fp_error                lib.a\n'
    ' *      _memcpy              libc.a     *      _setjmp                  libc.a\n'
    ' *      _sqrt                libm.a\n'
    '       Support Library and Math Library Descriptions\n'
    ' *      _beta                libc.a\n'
)


class Tree:
    """The tree in a fresh folder, the compiler's manual MANUAL."""

    def __enter__(self) -> pathlib.Path:
        self.manual = unittest.mock.patch.object(rename_functions, 'manual_text', lambda path: MANUAL)
        self.manual.start()
        self.folder = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.folder.name)
        for path, text in TREE.items():
            (self.root / path).parent.mkdir(parents=True, exist_ok=True)
            (self.root / path).write_text(text)
        return self.root

    def __exit__(self, *_):
        self.folder.cleanup()
        self.manual.stop()


def renamed(root: pathlib.Path, *arguments: str) -> tuple[int, str]:
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        status = rename_functions.main(list(arguments), root)
    return status, out.getvalue()


def text(root: pathlib.Path, path: str) -> str:
    return (root / path).read_text()


def unchanged(root: pathlib.Path) -> bool:
    return all(text(root, path) == contents for path, contents in TREE.items())


class TestRename(unittest.TestCase):
    def test_all(self):
        with Tree() as root:
            status, out = renamed(root, 'all', 'alpha', 'a_alpha')
            self.assertEqual(status, 0, out)
            self.assertIn('\ta_alpha\tcontext\tcalls beta\tvoid a_alpha(void)',
                          text(root, 'third_party/firmware/analysis/imga/names.tsv'))
            self.assertIn('\ta_alpha\t', text(root, 'third_party/firmware/analysis/imgb/names.tsv'))
            self.assertIn('"name":"a_alpha"', text(root, 'third_party/firmware/decompiled/imgb/imgb.conventions.jsonl'))
            self.assertEqual(text(root, 'third_party/firmware/decompiled/imga/imga.c'),
                             'void a_alpha(void);\n/* a_alpha: rewritten in a.c */\n__asm__("jsr a_alpha");\n'
                             '#include "../../rewritten/common/h.h"\n#include "../../rewritten/common/shared.c"\n')
            # a C string is the firmware's, an asm statement's names a routine
            self.assertEqual(text(root, 'third_party/firmware/rewritten/imga/a.c'),
                             'void a_alpha(void) {\n  puts("alpha");\n  __asm__ volatile("jsr a_alpha" : : : "cc");\n'
                             '  s.alpha = delta();\n}\n/* a_alpha, not alpha.c */\nint look(void) { return peek(); }\n')
            self.assertEqual(text(root, 'third_party/firmware/rewritten/common/c.c'),
                             'void gamma(void) { a_alpha(); }\n/* delta, planned_name */\n')
            self.assertEqual(text(root, 'docs/firmware/notes.md'),
                             'a_alpha calls beta and delta; alpha.c, harness.alpha.\n')
            self.assertEqual(text(root, 'tools/firmware/function_check.py'),
                             'STATES = {"a_alpha": 1}  # a_alpha\nalpha = b"alpha"\n')
            self.assertEqual(text(root, 'crates/smartclock/tests/loop_firmware.rs'),
                             'let alpha = names["a_alpha"]; // a_alpha\nlet c = \'"\';\n')
            for path in ('docs/firmware/pforth/58503a-3633-words.md', 'docs/firmware/diff/imga-vs-imgb.tsv',
                         'docs/records/notes.md'):
                self.assertEqual(text(root, path), TREE[path])
            self.assertIn('docs/firmware/diff/imga-vs-imgb.tsv: generated, not edited; make image-diff', out)
            self.assertIn('make format-c image-diff', out)
            for check in ('check-unchanged', 'check-seed-names', 'check-comment-addresses', 'check-citations',
                          'check-documents', 'check-decompiled', 'check-alone', 'report-decompiled',
                          'check-report-figures', 'cargo test -p smartclock --test loop_firmware'):
                self.assertIn(check, out)

    def test_dry_run(self):
        with Tree() as root:
            status, out = renamed(root, '--dry-run', 'all', 'alpha', 'a_alpha')
            self.assertEqual(status, 0, out)
            self.assertTrue(unchanged(root))
            self.assertIn('third_party/firmware/rewritten/imga/a.c: 3 renamed, lines 1, 3, 6', out)
            self.assertIn('would run:', out)

    def test_renames_file(self):
        with Tree() as root:
            renames = root / 'renames.tsv'
            renames.write_text('# image\told\tnew\nimga\tbeta\ta_beta\n')
            status, out = renamed(root, str(renames))
            self.assertEqual(status, 0, out)
            self.assertIn('\ta_beta\t', text(root, 'third_party/firmware/analysis/imga/names.tsv'))
            self.assertIn('a_beta', text(root, 'docs/firmware/notes.md'))

    def test_one_image(self):
        with Tree() as root:
            status, out = renamed(root, 'imga', 'delta', 'a_delta')
            self.assertEqual(status, 0, out)
            self.assertIn('s.alpha = a_delta();', text(root, 'third_party/firmware/rewritten/imga/a.c'))
            self.assertEqual(text(root, 'third_party/firmware/rewritten/imgb/b.c'),
                             TREE['third_party/firmware/rewritten/imgb/b.c'])
            self.assertEqual(text(root, 'docs/firmware/notes.md'), TREE['docs/firmware/notes.md'])
            self.assertIn('docs/firmware/notes.md: delta left for a hand edit, lines 1', out)
            self.assertIn('third_party/firmware/rewritten/common/c.c: delta left for a hand edit, lines 2', out)
            self.assertIn("warning: imga's row of delta is carried", out)

    def test_static_one_image(self):
        with Tree() as root:
            status, out = renamed(root, 'imga', 'helper', 'log_helper')
            self.assertEqual(status, 0, out)
            self.assertEqual(text(root, 'third_party/firmware/rewritten/imga/log.c'),
                             'static int log_helper(void) {\n  return puts("helper");\n}\n'
                             'int user(void) {\n  return log_helper();  /* log_helper */\n}\n')
            # another file's comment names the static; its code's helper is its own
            self.assertEqual(text(root, 'third_party/firmware/rewritten/imga/other.c'),
                             '/* log_helper, in log.c */\nint count(void) { int helper = 0; return helper; }\n')
            self.assertEqual(text(root, 'third_party/firmware/analysis/imga/notes.md'), 'log_helper heads each record\n')
            for path in ('third_party/firmware/rewritten/imgb/log.c', 'docs/firmware/log.md'):
                self.assertEqual(text(root, path), TREE[path])
            self.assertIn('docs/firmware/log.md: helper left for a hand edit, lines 1', out)
            self.assertIn('make format-c', out)

    def test_static_all(self):
        with Tree() as root:
            status, out = renamed(root, 'all', 'helper', 'log_helper')
            self.assertEqual(status, 0, out)
            self.assertEqual(text(root, 'third_party/firmware/rewritten/imgb/log.c'),
                             'static int log_helper(void);\nint only_b;\nstatic void zeta(void) {}\n'
                             'static int log_helper(void) { return only_b; }\n')
            self.assertIn('return log_helper();', text(root, 'third_party/firmware/rewritten/imga/log.c'))
            self.assertEqual(text(root, 'docs/firmware/log.md'), 'log_helper heads each record.\nplanned_name, later.\n')

    def test_static_collision_is_the_image_s(self):
        with Tree() as root:
            status, out = renamed(root, 'imga', 'helper', 'only_b')
            self.assertEqual(status, 0, out)
            self.assertIn('return only_b();', text(root, 'third_party/firmware/rewritten/imga/log.c'))

    def test_refusals(self):
        cases = {
            ('all', 'alpha', 'gamma'): 'gamma: already an identifier',
            ('all', 'alpha', 'puts'): 'puts: already an identifier',
            ('all', 'epsilon', 'e'): 'epsilon: neither a routine nor a static of all',
            ('imgb', 'beta', 'b_beta'): 'beta: neither a routine nor a static of imgb',
            ('all', 'helper', 'alpha'): 'alpha: the name of a routine of imga, imgb',
            ('imgb', 'helper', 'only_b'): 'only_b: already an identifier of imgb or common/',
            ('imgb', 'helper', 'gamma'): 'gamma: the name of a routine of imgb',
            # a static's new name may be no image's routine, in its scope or not
            ('imgb', 'helper', 'omega'): 'omega: the name of a routine of imgc',
            ('all', 'share_helper', 'omega'): 'omega: the name of a routine of imgc',
            ('all', 'peek', 'look'): 'look: already an identifier of imga, imgc or common/',
            # a shared file's static is renamed in all, never one image it reaches beside others
            ('imga', 'peek', 'p1'): 'peek: a static of third_party/firmware/rewritten/common/h.h, which imga, imgc '
                                    'compile; rename it in all',
            ('imgc', 'share_helper', 's'): 'share_helper: a static of third_party/firmware/rewritten/common/shared.c, '
                                           'which imga, imgc compile; rename it in all',
            ('imgc', 'text_step', 'x'): 'text_step: exempt, in the library file string.c',
            ('imgc', 'text_copy', 'x'): 'text_copy: exempt, in the library file string.c',
            ('all', 'float_sum', 'x'): 'float_sum: exempt, in the library file bindings/softfloat.h',
            ('all', 'setjmp', 'x'): 'setjmp: exempt, a C library routine',
            ('all', 'start_x', 'x'): 'start_x: exempt, named in docs/firmware/rename-exempt.tsv',
            ('all', 'helper', 'x', 'imgb', 'helper', 'y'): 'helper: renamed twice in imgb',
            ('imgb', 'zeta', 'z'): 'zeta: both a routine of imga and a static of imgb',
            ('imga', 'zeta', 'z'): 'zeta: both a routine of imga and a static of imgb',
            ('imgz', 'beta', 'b_beta'): 'imgz: no such image',
            ('all', 'scpi_query_X', 'x'): 'scpi_query_X: exempt, an SCPI handler',
            ('all', 'diag_word', 'x'): 'diag_word: exempt, a console word',
            ('all', 'forth_kern', 'x'): 'forth_kern: exempt, a console word',
            ('all', 'memcpy', 'x'): 'memcpy: exempt, a C library routine',
            ('all', 'boot_start', 'x'): 'boot_start: exempt, a boot routine',
            ('all', 'kernel_x', 'x'): 'kernel_x: exempt, a pSOS routine',
            # the installer's: a routine at an installer:: address, hand-written or not, and a static of an
            # installer/ folder's file, an image's or common/'s
            ('imga', 'installer_alpha', 'x'): "installer_alpha: exempt, the installer's",
            ('all', 'installer_kernel', 'x'): "installer_kernel: exempt, the installer's",
            ('imga', 'installer_step', 'x'): "installer_step: exempt, the installer's",
            ('imgb', 'installer_note', 'x'): "installer_note: exempt, the installer's",
            ('all', 'beta', 'forth_beta'): 'forth_beta: forth_ names the pForth kernel',
            ('imga', 'alpha', 'a_alpha'): 'alpha: third_party/firmware/rewritten/common/c.c:1 uses it in code',
            ('all', 'alpha', 'x', 'all', 'beta', 'x'): 'x: the new name of both alpha and beta in imga',
            ('all', 'alpha', 'beta', 'all', 'beta', 'b_beta'): 'beta: both a new name and an old one',
            ('imga', 'alpha', 'x', 'imga', 'alpha', 'y'): 'alpha: renamed twice in imga',
        }
        for arguments, refusal in cases.items():
            with self.subTest(arguments=arguments), Tree() as root:
                status, out = renamed(root, *arguments)
                self.assertEqual(status, 1, out)
                self.assertIn(f'refused: {refusal}', out)
                self.assertIn('nothing changed', out)
                self.assertTrue(unchanged(root))

    def test_primary_routine_named_for_the_installer(self):
        with Tree() as root:
            status, out = renamed(root, 'imga', 'enter_installer', 'installer_enter')
            self.assertEqual(status, 0, out)
            self.assertIn('\tinstaller_enter\t', text(root, 'third_party/firmware/analysis/imga/names.tsv'))

    def test_comment_and_prose_warn(self):
        with Tree() as root:
            status, out = renamed(root, 'imga', 'beta', 'planned_name')
            self.assertEqual(status, 0, out)
            self.assertIn('\tplanned_name\t', text(root, 'third_party/firmware/analysis/imga/names.tsv'))
            self.assertIn('warning: planned_name is already in docs/firmware/log.md, the text, line 2', out)
            self.assertIn('warning: planned_name is already in third_party/firmware/rewritten/common/c.c, a comment, '
                          'line 2', out)

    def test_exempt_name_no_image_has(self):
        with Tree() as root:
            (root / 'docs/firmware/rename-exempt.tsv').write_text('name\treason\nstart_x\tthe entry\nnobody\tgone\n')
            status, out = renamed(root, 'imga', 'beta', 'a_beta')
            self.assertEqual(status, 1, out)
            self.assertIn('refused: nobody: docs/firmware/rename-exempt.tsv exempts it, but no image has it', out)

    def test_exempt_file_no_image_has(self):
        with Tree() as root:
            (root / 'docs/firmware/rename-exempt-files.tsv').write_text('file\treason\nstring.c\tstrings\nnone.c\tgone\n')
            status, out = renamed(root, 'imga', 'beta', 'a_beta')
            self.assertEqual(status, 1, out)
            self.assertIn('refused: none.c: docs/firmware/rename-exempt-files.tsv exempts it, but no image has it', out)

    def test_common_static_all(self):
        with Tree() as root:
            status, out = renamed(root, 'all', 'share_helper', 'shared_helper')
            self.assertEqual(status, 0, out)
            self.assertEqual(text(root, 'third_party/firmware/rewritten/common/shared.c'),
                             'static int shared_helper(void) { return peek(); }\n'
                             'int shared(void) { return shared_helper(); }\n')
            self.assertEqual(text(root, 'third_party/firmware/rewritten/imgc/c.c'),
                             '/* shared_helper, in common/shared.c */\nint see(void) { return peek(); }\n')
            # imgb's export leaves the file out; all renames its own static of the name too
            self.assertIn('static int shared_helper(void) { int peek = 1;',
                          text(root, 'third_party/firmware/rewritten/imgb/b.c'))

    def test_header_static_inline(self):
        with Tree() as root:
            status, out = renamed(root, 'all', 'peek', 'h_peek')
            self.assertEqual(status, 0, out)
            self.assertEqual(text(root, 'third_party/firmware/rewritten/common/h.h'),
                             'static inline int h_peek(void) { return 0; }\n')
            self.assertIn('return h_peek();', text(root, 'third_party/firmware/rewritten/imga/a.c'))
            self.assertIn('return h_peek();', text(root, 'third_party/firmware/rewritten/imgc/c.c'))
            self.assertIn('return h_peek();', text(root, 'third_party/firmware/rewritten/common/shared.c'))
            # imgb's export does not include the header: its peek is its own
            self.assertEqual(text(root, 'third_party/firmware/rewritten/imgb/b.c'),
                             TREE['third_party/firmware/rewritten/imgb/b.c'])

    def test_static_after_attribute(self):
        with Tree() as root:
            status, out = renamed(root, 'imgc', 'kept', 'kept_kept')
            self.assertEqual(status, 0, out)
            self.assertEqual(text(root, 'third_party/firmware/rewritten/imgc/kept.c'),
                             'static __attribute__((used, noipa)) void kept_kept(void) {}\n')


class TestLibrary(unittest.TestCase):
    def test_table(self):
        with unittest.mock.patch.object(rename_functions, 'manual_text', lambda path: MANUAL):
            self.assertEqual(rename_functions.library_routines(pathlib.Path('.')),
                             {'_doprnt', '_fp_error', 'memcpy', 'setjmp', 'sqrt'})

    def test_manual(self):
        """The repository's manual, which needs pdftotext."""
        routines = rename_functions.library_routines(rename_functions.ROOT)
        self.assertTrue({'setjmp', 'longjmp', 'memcpy', 'strtol', 'sqrt', 'qsort'} <= routines)
        self.assertNotIn('doprnt', routines)


if __name__ == '__main__':
    unittest.main()
