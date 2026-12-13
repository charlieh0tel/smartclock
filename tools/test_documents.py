"""Tests of documents.py: which files are documents, the records not,
and finding and rewriting text in them, anywhere or in a scope, on
documents written here.

    python3 -I tools/test_documents.py
"""

import importlib.util
import pathlib
import re
import subprocess
import tempfile
import unittest
from unittest import mock

spec = importlib.util.spec_from_file_location('documents', pathlib.Path(__file__).resolve().parent / 'documents.py')
documents = importlib.util.module_from_spec(spec)
spec.loader.exec_module(documents)

# A figure's sentence, as each image's document gives it.
SESSIONS = re.compile(r'Console sessions (\d+) of (\d+)\.')


class Corpus(unittest.TestCase):
    """Documents written into a folder of their own."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = pathlib.Path(folder.name)

    def documents(self, **texts):
        """Documents of texts, by name."""
        paths = []
        for name, text in texts.items():
            path = self.folder / f'{name}.md'
            path.write_text(text)
            paths.append(path)
        return documents.Documents(paths)


class IsDocument(unittest.TestCase):
    def test_project_documents(self):
        for name in ('README.md', 'docs/firmware/loop.md', 'docs/pages/loop.html', 'third_party/firmware/README.md'):
            self.assertTrue(documents.is_document(pathlib.PurePosixPath(name)), name)

    def test_vendor_material_and_dot_folders(self):
        for name in ('third_party/vendor/docs/manual.md', 'third_party/README.md', '.claude/notes.md',
                     'docs/.drafts/loop.md'):
            self.assertFalse(documents.is_document(pathlib.PurePosixPath(name)), name)

    def test_records(self):
        for name in ('docs/records/README.md', 'docs/records/efc-regression.md'):
            self.assertFalse(documents.is_document(pathlib.PurePosixPath(name)), name)
            self.assertTrue(documents.is_record(pathlib.PurePosixPath(name)), name)
        self.assertFalse(documents.is_record(pathlib.PurePosixPath('docs/firmware/records.md')))


class Records(Corpus):
    """A work tree of a document and a record, each quoting a figure."""

    def test_not_found_or_rewritten(self):
        subprocess.run(['git', 'init', '-q', self.folder], check=True)
        for name in ('docs/loop.md', 'docs/records/loop.md'):
            (self.folder / name).parent.mkdir(parents=True, exist_ok=True)
            (self.folder / name).write_text('Console sessions 7 of 8.\n')
        with mock.patch.object(documents, 'ROOT', self.folder):
            self.assertEqual(documents.paths(), [self.folder / 'docs/loop.md'])
            self.assertEqual(documents.paths(records=True),
                             [self.folder / 'docs/loop.md', self.folder / 'docs/records/loop.md'])
            texts = documents.Documents()
            texts.substitute(texts.find(SESSIONS), ['8', '8'])
            self.assertEqual(texts.write(), [self.folder / 'docs/loop.md'])
        self.assertEqual((self.folder / 'docs/records/loop.md').read_text(), 'Console sessions 7 of 8.\n')


class Find(Corpus):
    def test_once_anywhere(self):
        texts = self.documents(a='Intro.\n\nConsole sessions 7 of 8.\n', b='Other.\n')
        found = texts.find(SESSIONS)
        self.assertEqual(found.path.name, 'a.md')
        self.assertEqual(found.match.groups(), ('7', '8'))
        self.assertEqual(found.line(), 3)

    def test_never_exits(self):
        texts = self.documents(a='Nothing here.\n')
        with self.assertRaises(SystemExit) as raised:
            texts.find(SESSIONS)
        self.assertIn('found 0 times', str(raised.exception))

    def test_copied_exits_naming_both(self):
        texts = self.documents(a='Console sessions 8 of 8.\n', b='\nConsole sessions 8 of 8.\n')
        with self.assertRaises(SystemExit) as raised:
            texts.find(SESSIONS)
        message = str(raised.exception)
        self.assertIn('found 2 times', message)
        self.assertIn('a.md:1', message)
        self.assertIn('b.md:2', message)


class Scope(Corpus):
    def test_each_image_its_own(self):
        texts = self.documents(
            a='# A\n\n<!-- figures a -->\n\nConsole sessions 1 of 8.\n',
            b='# B\n\n<!-- figures b -->\n\nConsole sessions 2 of 8.\n')
        self.assertEqual(texts.find(SESSIONS, 'a').match.group(1), '1')
        self.assertEqual(texts.find(SESSIONS, 'b').match.group(1), '2')

    def test_runs_to_the_next_scope_or_its_end(self):
        texts = self.documents(merged=(
            '<!-- figures a -->\nConsole sessions 1 of 8.\n'
            '<!-- figures b -->\nConsole sessions 2 of 8.\n'
            '<!-- end figures -->\nConsole sessions 3 of 8.\n'))
        self.assertEqual(texts.find(SESSIONS, 'a').match.group(1), '1')
        self.assertEqual(texts.find(SESSIONS, 'b').match.group(1), '2')
        self.assertEqual(len(texts.search(SESSIONS)), 3)

    def test_opened_in_several_documents(self):
        texts = self.documents(
            card='<!-- figures a -->\nIntro.\n',
            method='Other.\n\n<!-- figures a -->\nConsole sessions 1 of 8.\n')
        self.assertEqual(texts.find(SESSIONS, 'a').path.name, 'method.md')

    def test_outside_its_scope_exits(self):
        texts = self.documents(a='Console sessions 1 of 8.\n\n<!-- figures a -->\nIntro.\n')
        with self.assertRaises(SystemExit) as raised:
            texts.find(SESSIONS, 'a')
        self.assertIn('<!-- figures a --> scopes', str(raised.exception))


class Rewrite(Corpus):
    def test_substitute_and_write(self):
        texts = self.documents(a='Console sessions 7 of 8.\n', b='Other.\n')
        self.assertTrue(texts.substitute(texts.find(SESSIONS), ('8', '8')))
        self.assertEqual([path.name for path in texts.write()], ['a.md'])
        self.assertEqual((self.folder / 'a.md').read_text(), 'Console sessions 8 of 8.\n')
        self.assertFalse(texts.substitute(texts.find(SESSIONS), ('8', '8')))

    def test_stale_match_exits(self):
        texts = self.documents(a='Console sessions 7 of 8.  Console sessions 6 of 8!\n')
        first = texts.find(SESSIONS)
        texts.replace(first, 'Console sessions 8 of 8.')
        with self.assertRaises(SystemExit):
            texts.substitute(first, ('1', '8'))

    def test_unread_block_exits(self):
        marker = re.compile(r'^<!-- tool\.py (\S+) -->$', re.M)
        texts = self.documents(a='<!-- tool.py one -->\n<!-- tool.py two -->\n')
        texts.unread(marker, ('one', 'two'))
        with self.assertRaises(SystemExit) as raised:
            texts.unread(marker, ('one',))
        self.assertIn('a.md:2', str(raised.exception))


if __name__ == '__main__':
    unittest.main()
