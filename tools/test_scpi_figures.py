"""Tests of scpi_figures.py: finding the SCPI trees' figures and putting
fresh ones in their place, on documents written here.

    python3 -I tools/test_scpi_figures.py
"""

import importlib.util
import pathlib
import tempfile
import unittest

spec = importlib.util.spec_from_file_location('scpi_figures', pathlib.Path(__file__).resolve().parent / 'scpi_figures.py')
scpi_figures = importlib.util.module_from_spec(spec)
spec.loader.exec_module(scpi_figures)

# a sentence of each of FIGURES' and SETTERS', with stale figures
ALL = ('The paths are `a-1.txt` (7) and\n`b-2.txt` (8).\n'
       'The paths themselves, 5 of them,\nare `c-3.txt`.\n'
       'The whole tree, 5 paths, is `c-3.txt`.\n'
       'Of the 5\npaths, 2 have a setter.\n')
# each image's fresh figures
FRESH = {'a-1': {'count': 10, 'setters': 1}, 'b-2': {'count': 20, 'setters': 2},
         'c-3': {'count': 30, 'setters': 3}, 'z3801a-3543': {'count': 40, 'setters': 4}}


class Check(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = pathlib.Path(folder.name)

    def documents(self, text):
        path = self.folder / 'scpi.md'
        path.write_text(text)
        return scpi_figures.documents.Documents([path])

    def test_stale_figures_replaced_and_reported(self):
        texts = self.documents(ALL)
        drift = scpi_figures.check(texts, FRESH.get)
        self.assertEqual([place.rsplit(':', 1)[1] for place in drift], ['1', '2', '3', '5', '6'])
        self.assertEqual(next(iter(texts.texts.values())),
                         'The paths are `a-1.txt` (10) and\n`b-2.txt` (20).\n'
                         'The paths themselves, 30 of them,\nare `c-3.txt`.\n'
                         'The whole tree, 30 paths, is `c-3.txt`.\n'
                         'Of the 40\npaths, 4 have a setter.\n')

    def test_current_figures_no_drift(self):
        texts = self.documents(ALL)
        scpi_figures.check(texts, FRESH.get)
        self.assertEqual(scpi_figures.check(texts, FRESH.get), [])

    def test_sentence_reworded_exits(self):
        for gone in ((' (7)', ' (8)'), ('5 of them,\nare',), ('5 paths, is',), ('2 have a setter',)):
            text = ALL
            for words in gone:
                text = text.replace(words, ' reworded')
            with self.subTest(gone=gone), self.assertRaises(SystemExit):
                scpi_figures.check(self.documents(text), FRESH.get)

    def test_counts(self):
        self.assertEqual(scpi_figures.counts(['*CLS (set)', '*IDN?', ':SYSTem:STATus? (set)']),
                         {'count': 3, 'setters': 2})


if __name__ == '__main__':
    unittest.main()
