"""Tests of citation_check.py: citations, sections and links that it
must follow and must refuse, in documents and records written here.

    python3 -I tools/test_citation_check.py
"""

import contextlib
import importlib.util
import io
import pathlib
import tempfile
import unittest
from unittest import mock

spec = importlib.util.spec_from_file_location('citation_check',
                                              pathlib.Path(__file__).resolve().parent / 'citation_check.py')
citation_check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(citation_check)

# A document cited: headings, lead-ins, numbered items and an id, as the
# documents have them.
CITED = '''# The loop

## The fit

**The update, compared.**  Text.

- *Erase and download (Peru installer, read).*  Text.

## Failing the unit: `0x4d4b0`

## The 10 ns steps of `:SYNC:TINT?`

## τ and G

## Twice

## Twice

## 3. The third

### 4. Not an item

<a id="kept"></a>

```
# not a heading
```
'''


class Citations(unittest.TestCase):
    """Documents in a folder of their own, the only ones resolve sees."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = pathlib.Path(folder.name)
        self.paths = []
        patch = mock.patch.object(citation_check, 'every_document', lambda: tuple(self.paths))
        patch.start()
        self.addCleanup(patch.stop)
        self.write('docs/firmware/loop.md', CITED)

    def write(self, name, text):
        path = self.folder / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        self.paths.append(path.resolve())
        return path

    def failures(self, text, name='docs/firmware/citing.md'):
        """Why each citation in a document of text fails."""
        path = self.write(name, text)
        return [failure.why for failure in citation_check.check(path, text)]

    def assertFollowed(self, text, **where):
        self.assertEqual(self.failures(text, **where), [])

    def assertRefused(self, text, why, **where):
        failures = self.failures(text, **where)
        self.assertEqual(len(failures), 1, failures)
        self.assertIn(why, failures[0])


class Sections(Citations):
    def test_heading(self):
        self.assertFollowed('See (`loop.md`, "The fit").\n')

    def test_missing_section(self):
        self.assertRefused('See (`loop.md`, "The gain").\n', 'has no section "The gain"')

    def test_lead_ins(self):
        self.assertFollowed('(`loop.md`, "The update, compared") and (`loop.md`, "Erase and download")\n')

    def test_nested_and_wrapped(self):
        self.assertFollowed('(`loop.md`, "The fit", "The\n  update, compared").\n')
        self.assertRefused('(`loop.md`, "The fit", "The rest").\n', '"The rest"')

    def test_start_of_a_title(self):
        self.assertFollowed('(`loop.md`, "Failing the unit") and (`loop.md`, "failing THE unit")\n')
        self.assertRefused('(`loop.md`, "The 10 ns steps").\n', '"The 10 ns steps"')
        self.assertFollowed('(`loop.md`, "The 10 ns steps of `:SYNC:TINT?`").\n')

    def test_possessive_and_item(self):
        self.assertFollowed('`loop.md`\'s "The fit", and `loop.md` item 3, "The fit", and `loop.md` item 3.\n')

    def test_missing_item(self):
        self.assertRefused('(`loop.md` item 4)\n', 'has no item 4')

    def test_not_a_heading_in_code(self):
        self.assertRefused('(`loop.md`, "not a heading").\n', 'no section')

    def test_here(self):
        self.assertFollowed('# Here\n\n**Mine.**  Text (above, "Mine").\n')
        self.assertRefused('# Here\n\nText (below, "Yours").\n', 'no section "Yours"')


class Names(Citations):
    def test_relative_and_root_and_ending(self):
        self.write('docs/scpi/models.md', '# Models\n')
        self.assertFollowed('`../scpi/models.md`, `scpi/models.md`, `models.md`.\n')

    def test_ambiguous_ending(self):
        self.write('docs/scpi/loop.md', '# Another\n')
        self.assertRefused('(`loop.md`, "The fit").\n', 'loop.md names 2 documents', name='docs/citing.md')

    def test_relative_first(self):
        self.write('docs/scpi/loop.md', '# Another\n')
        self.assertFollowed('(`loop.md`, "The fit").\n')

    def test_no_file(self):
        self.assertRefused('As `gone.md` says.\n', 'gone.md names no file')

    def test_not_read(self):
        self.assertFollowed('`*-trace.md`\n\n```\n`gone.md`\n```\n\n<!-- `gone.md` -->\n'
                            '[its `docs/gone.md`](https://example.com/docs/gone.md)\n')


class Links(Citations):
    def test_link_and_anchor(self):
        self.assertFollowed('[a](loop.md#the-fit) [b](loop.md#τ-and-g) [c](loop.md#twice-1) [d](loop.md#kept) '
                            '[e](loop.md#failing-the-unit-0x4d4b0)\n')

    def test_missing_file(self):
        self.assertRefused('[a](../loop.md)\n', 'names no file')

    def test_missing_anchor(self):
        self.assertRefused('[a](loop.md#the-gain)\n', 'no anchor #the-gain')

    def test_link_to_a_folder_and_a_url(self):
        self.write('docs/firmware/oncore/README.md', '# Oncore\n')
        self.assertFollowed('[a](oncore/) [b](https://example.com/x.md) [c](mailto:a@example.com)\n')

    def test_section_after_a_link(self):
        self.assertFollowed('[`loop.md`](loop.md), "The fit"\n')
        self.assertRefused('[`loop.md`](loop.md), "The gain"\n', 'no section "The gain"')

    def test_repository_link_in_a_page(self):
        text = (f'<a href="{citation_check.REPOSITORY}blob/main/README.md">a</a>\n'
                f'<a href="{citation_check.REPOSITORY}blob/main/no-such-file.md">b</a>\n')
        self.assertRefused(text, 'no-such-file.md names no file', name='docs/pages/page.html')


class Code(Citations):
    def test_comment_wrapped_over_lines(self):
        self.assertFollowed('/* As the loop does (`loop.md`, "The\n * update, compared"). */\n', name='code/loop.c')
        self.assertFollowed('// (loop.md, "Erase and\n// download")\n', name='code/lib.rs')
        self.assertFollowed('# (loop.md, "Failing the\n# unit")\n', name='code/board.toml')

    def test_wrapped_hyphen(self):
        # a path the repository's root lacks, which resolve tries first
        self.write('docs/firmware/cited.md', '## Hand-written C\n')
        self.assertFollowed(' * (docs/firmware/cited.md, "Hand-\n * written C")\n', name='code/x.c')

    def test_missing_section(self):
        self.assertRefused('/* (`loop.md`, "The gain") */\n', 'no section "The gain"', name='code/x.h')

    def test_names_alone_are_not_read(self):
        self.assertFollowed('PATH = "usr/share/doc/gone.md"  # gone.md\n', name='code/x.py')


class Records(Citations):
    def test_cited(self):
        self.write('docs/records/brief.md', '# Brief\n')
        self.assertFollowed('(`brief.md`, "Brief"), [it](../records/brief.md#brief).\n')

    def test_broken_citation_of_one(self):
        self.write('docs/records/brief.md', '# Brief\n')
        self.assertRefused('(`docs/records/brief.md`, "Missing").\n', 'no section "Missing"')

    def test_citations_in_one_not_read(self):
        exceptions = self.write('exceptions.tsv', '')
        self.write('docs/records/brief.md', 'As `gone.md` says, (`loop.md`, "Missing").\n')
        output = io.StringIO()
        with mock.patch.object(citation_check, 'EXCEPTIONS', exceptions), \
                mock.patch.object(citation_check, 'code_paths', lambda: ()), \
                mock.patch.object(citation_check.documents, 'ROOT', self.folder.resolve()), \
                contextlib.redirect_stdout(output):
            status = citation_check.main()
        self.assertEqual((status, output.getvalue()), (0, ''))


class Exceptions(Citations):
    def test_used_and_stale(self):
        exceptions = self.write('exceptions.tsv', 'docs/firmware/citing.md\tgone.md\ta reason\n'
                                                  'docs/firmware/citing.md\tother.md\ta reason\n')
        self.write('docs/firmware/citing.md', 'As `gone.md` says.\n')
        output = io.StringIO()
        with mock.patch.object(citation_check, 'EXCEPTIONS', exceptions), \
                mock.patch.object(citation_check, 'code_paths', lambda: ()), \
                mock.patch.object(citation_check.documents, 'ROOT', self.folder.resolve()), \
                contextlib.redirect_stdout(output):
            status = citation_check.main()
        self.assertEqual(status, 1)
        self.assertNotIn('gone.md names no file', output.getvalue())
        self.assertIn('other.md no longer fails', output.getvalue())


if __name__ == '__main__':
    unittest.main()
