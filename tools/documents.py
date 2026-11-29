"""Where the documents' checks find their text, and how they rewrite it.

A figure check finds the sentence, table row or generated block that
quotes its figures by the text around them, exactly once, puts the
figures it computes in place of the ones there, and with --write saves
the documents it changed:

    documents = Documents(paths)
    found = documents.find(pattern)
    documents.substitute(found, values)
    documents.write()

find exits if pattern is found other than once among the documents:
never, the text was dropped or reworded; more often, it was copied.
"""

import dataclasses
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]


@dataclasses.dataclass(frozen=True)
class Found:
    """Where a pattern was found: the document and the match in its
    text as it stood then."""
    path: pathlib.Path
    match: re.Match

    def line(self):
        return self.match.string.count('\n', 0, self.match.start()) + 1

    def place(self):
        return f'{relative(self.path)}:{self.line()}'


def relative(path):
    """A document's path from the repository's root, as messages give it."""
    return path.relative_to(ROOT) if path.is_relative_to(ROOT) else path


class Documents:
    """Documents a check reads and rewrites: texts holds each one's text,
    by path, with the rewrites made so far."""

    def __init__(self, paths):
        self.texts = {path: path.read_text() for path in paths}

    def search(self, pattern):
        """pattern's matches among the documents."""
        return [Found(path, match) for path, text in self.texts.items()
                for match in pattern.finditer(text)]

    def not_once(self, pattern, found):
        """Why found, pattern's matches, is not one: where it was found, if
        anywhere."""
        places = ''.join(f'\n  {each.place()}' for each in found)
        where = ', '.join(str(relative(path)) for path in self.texts)
        return f'"{pattern.pattern}" found {len(found)} times in {where}, not once{places}'

    def find(self, pattern):
        """pattern's one match among the documents; exits if it has none or
        more than one."""
        found = self.search(pattern)
        if len(found) != 1:
            sys.exit(self.not_once(pattern, found))
        return found[0]

    def current(self, found):
        """found's match, which must be of its document's text as it
        stands: one rewrite made since find would be lost."""
        if found.match.string is not self.texts[found.path]:
            sys.exit(f'{found.place()}: rewritten since it was found')
        return found.match

    def substitute(self, found, values):
        """found's text with its match's groups replaced by values, in
        order; whether that changed it."""
        match = self.current(found)
        pieces, last = [], match.start()
        for index, value in enumerate(values, 1):
            start, end = match.span(index)
            pieces.append(match.string[last:start] + value)
            last = end
        text = match.string[:match.start()] + ''.join(pieces) + match.string[last:]
        return self.set(found.path, text)

    def replace(self, found, new):
        """found's text with its whole match replaced by new; whether that
        changed it."""
        match = self.current(found)
        text = match.string[:match.start()] + new + match.string[match.end():]
        return self.set(found.path, text)

    def set(self, path, text):
        """path's text, rewritten as text; whether that changed it."""
        if text == self.texts[path]:
            return False
        self.texts[path] = text
        return True

    def changed(self):
        """The documents whose text differs from what is saved."""
        return [path for path, text in self.texts.items() if text != path.read_text()]

    def write(self):
        """Saves each document changed; the ones it saved."""
        changed = self.changed()
        for path in changed:
            path.write_text(self.texts[path])
        return changed
