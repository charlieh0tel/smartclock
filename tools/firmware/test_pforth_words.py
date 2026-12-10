# /// script
# requires-python = ">=3.11"
# dependencies = ["capstone==5.0.9"]
# ///
"""Tests of pforth_words.py's counts for the README's sentences, on
words written here.  Capstone is pinned as pforth_words.py pins it.

    uv run -q tools/firmware/test_pforth_words.py
"""

import unittest

from pforth_words import NO_RETURN, SENTENCES, Stack, Word, sentence_figures

READ = Stack(1, 0)


def kernel(name: str, effect: Stack | None = READ, reason: str = '') -> Word:
    return Word('kernel', name, 0, 0, 0, None, effect, reason)


def diagnostic(name: str) -> Word:
    return Word('diagnostic', name, None, 0, None, None, Stack(0, 0), '')


def image(diagnostics: int) -> list[Word]:
    """An image's words: two read, one not returning, one "?", and
    diagnostics diagnostic words."""
    return ([kernel('dup'), kernel('drop'), kernel('abort', None, NO_RETURN), kernel('execute', None, 'a call')]
            + [diagnostic(f'd{n}') for n in range(diagnostics)])


class SentenceFigures(unittest.TestCase):
    def test_counts(self):
        self.assertEqual(sentence_figures([image(3), image(5), image(4)]),
                         [(SENTENCES[0], [2, 4, 1]), (SENTENCES[1], [4, 3, 5])])

    def test_kernel_counts_differ(self):
        other = image(3)[1:]
        with self.assertRaises(SystemExit):
            sentence_figures([image(3), other])


if __name__ == '__main__':
    unittest.main()
