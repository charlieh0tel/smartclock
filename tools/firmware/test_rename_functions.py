"""Tests of rename_functions.py on a tree written here: two images'
tables, exports and C, their statics, common/, the pForth and C library tables, a
document, a generated table, a tool and a crate's test.

    python3 tools/firmware/test_rename_functions.py
"""

import contextlib
import io
import pathlib
import tempfile
import unittest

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
    ),
    'third_party/firmware/analysis/imga/notes.md': 'helper heads each record\n',
    'third_party/firmware/analysis/imga/handlers.txt': ':X 0x300 -\n',
    'third_party/firmware/analysis/imgb/names.tsv': (
        '0x1100\tfunction\talpha\tcontext\tthe first\n'
        '0x1200\tfunction\tgamma\tcontext\tthe third\n'
        '0x1900\tfunction\tdelta\tcontext\tthe fourth\n'
    ),
    'third_party/firmware/decompiled/imga/imga.c': (
        'void alpha(void);\n/* alpha: rewritten in a.c */\n__asm__("jsr alpha");\n'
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
    ),
    'third_party/firmware/decompiled/imgb/imgb.conventions.jsonl': (
        '{"address":"00001100","name":"alpha"}\n'
        '{"address":"00001200","name":"gamma"}\n'
        '{"address":"00001900","name":"delta"}\n'
    ),
    'third_party/firmware/rewritten/imga/a.c': (
        'void alpha(void) {\n  puts("alpha");\n  __asm__ volatile("jsr alpha" : : : "cc");\n'
        '  s.alpha = delta();\n}\n/* alpha, not alpha.c */\n'
    ),
    'third_party/firmware/rewritten/imga/log.c': (
        'static int helper(void) {\n  return puts("helper");\n}\n'
        'int user(void) {\n  return helper();  /* helper */\n}\n'
    ),
    'third_party/firmware/rewritten/imga/other.c': '/* helper, in log.c */\nint count(void) { int helper = 0; return helper; }\n',
    'third_party/firmware/rewritten/imgb/b.c': 'void alpha(void) {}\nint delta(void) { return 0; }\n',
    'third_party/firmware/rewritten/imgb/log.c': (
        'static int helper(void);\nint only_b;\nstatic void zeta(void) {}\nstatic int helper(void) { return only_b; }\n'
    ),
    'third_party/firmware/rewritten/common/c.c': 'void gamma(void) { alpha(); }\n/* delta */\n',
    'docs/firmware/pforth/imga-words.md': (
        '## The kernel words\n\n| Word | Header | Code | Flags |\n| --- | --- | --- | --- |\n'
        '| `kern` | `0x1000` | `0x500` |  |\n\n'
        '## The diagnostic words\n\n| Word | Code | Stack | Description |\n| --- | --- | --- | --- |\n'
        '| `word` | `0x400` | 0 -- 0 |  |\n'
    ),
    'docs/firmware/pforth/58503a-3633-words.md': 'alpha\n',
    'docs/firmware/libc.md': '| Address | Routine | How known |\n| `0x600` | `memcpy` | run |\n',
    'docs/firmware/log.md': 'helper heads each record.\n',
    'docs/firmware/notes.md': 'alpha calls beta and delta; alpha.c, harness.alpha.\n',
    'docs/firmware/diff/imga-vs-imgb.tsv': 'alpha\tidentical\n',
    'tools/firmware/function_check.py': 'STATES = {"alpha": 1}  # alpha\nalpha = b"alpha"\n',
    'crates/smartclock/tests/loop_firmware.rs': 'let alpha = names["alpha"]; // alpha\nlet c = \'"\';\n',
}


class Tree:
    """The tree in a fresh folder."""

    def __enter__(self) -> pathlib.Path:
        self.folder = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.folder.name)
        for path, text in TREE.items():
            (self.root / path).parent.mkdir(parents=True, exist_ok=True)
            (self.root / path).write_text(text)
        return self.root

    def __exit__(self, *_):
        self.folder.cleanup()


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
                             'void a_alpha(void);\n/* a_alpha: rewritten in a.c */\n__asm__("jsr a_alpha");\n')
            # a C string is the firmware's, an asm statement's names a routine
            self.assertEqual(text(root, 'third_party/firmware/rewritten/imga/a.c'),
                             'void a_alpha(void) {\n  puts("alpha");\n  __asm__ volatile("jsr a_alpha" : : : "cc");\n'
                             '  s.alpha = delta();\n}\n/* a_alpha, not alpha.c */\n')
            self.assertEqual(text(root, 'third_party/firmware/rewritten/common/c.c'),
                             'void gamma(void) { a_alpha(); }\n/* delta */\n')
            self.assertEqual(text(root, 'docs/firmware/notes.md'),
                             'a_alpha calls beta and delta; alpha.c, harness.alpha.\n')
            self.assertEqual(text(root, 'tools/firmware/function_check.py'),
                             'STATES = {"a_alpha": 1}  # a_alpha\nalpha = b"alpha"\n')
            self.assertEqual(text(root, 'crates/smartclock/tests/loop_firmware.rs'),
                             'let alpha = names["a_alpha"]; // a_alpha\nlet c = \'"\';\n')
            for path in ('docs/firmware/pforth/58503a-3633-words.md', 'docs/firmware/diff/imga-vs-imgb.tsv'):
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
            self.assertEqual(text(root, 'docs/firmware/log.md'), 'log_helper heads each record.\n')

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
            ('all', 'helper', 'alpha'): 'alpha: already an identifier of imga, imgb or common/',
            ('imgb', 'helper', 'only_b'): 'only_b: already an identifier of imgb or common/',
            ('imgb', 'helper', 'gamma'): 'gamma: already an identifier of imgb or common/',
            ('all', 'helper', 'x', 'imgb', 'helper', 'y'): 'helper: renamed twice in imgb',
            ('imgb', 'zeta', 'z'): 'zeta: both a routine of imga and a static of imgb',
            ('imga', 'zeta', 'z'): 'zeta: both a routine of imga and a static of imgb',
            ('imgc', 'beta', 'b_beta'): 'imgc: no such image',
            ('all', 'scpi_query_X', 'x'): 'scpi_query_X: exempt, an SCPI handler',
            ('all', 'diag_word', 'x'): 'diag_word: exempt, a console word',
            ('all', 'forth_kern', 'x'): 'forth_kern: exempt, a console word',
            ('all', 'memcpy', 'x'): 'memcpy: exempt, a C library routine',
            ('all', 'boot_start', 'x'): 'boot_start: exempt, a boot routine',
            ('all', 'kernel_x', 'x'): 'kernel_x: exempt, a pSOS routine',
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


if __name__ == '__main__':
    unittest.main()
