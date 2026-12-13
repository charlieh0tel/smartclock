"""The project's documents, and where their checks find text in them.

The documents are the repository's Markdown files and page sources,
docs/pages/, tracked or not yet added (but not ignored): all but
vendor material, third_party/ apart from the README.md each of its
folders has (third_party/NOTICE), the records of docs/records/, kept as
they were written (docs/records/README.md), and anything in a dot
folder.  No check reads or rewrites a record's text; paths(records=True)
gives the records too, for a check that resolves citations of them.

A figure check finds the sentence, table row or generated block that
quotes its figures by the text around them, wherever in the documents
it lives, so that text moved from one document to another takes its
check with it.  It puts the figures it computes in place of the ones
there and with --write saves the documents it changed:

    documents = Documents()
    found = documents.find(pattern)
    documents.substitute(found, values)
    documents.write()

find exits if pattern is found other than once in all the documents:
never, the text was dropped or reworded; more often, it was copied.

Text that several documents give in the same words, as each image's
document gives its function check's table, is found within a scope
instead, find(pattern, scope), once among that scope's text.  A line

    <!-- figures SCOPE -->

opens a scope, which runs to the next such line or

    <!-- end figures -->

or the end of its document; a scope may be opened in several places,
in any documents.
"""

import dataclasses
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
# the documents, as git's pathspecs
DOCUMENTS = ('*.md', 'docs/pages/*.html')
# vendor material, but for the README.md of each of its folders
VENDOR = 'third_party'
VENDOR_README = 'README.md'
# the records, finished work kept as it was written
RECORDS = pathlib.PurePosixPath('docs/records')
# a line opening a scope, or ending one; and one opening a scope, its name
SCOPE_EDGE = re.compile(r'^<!-- (?:figures (?P<scope>\S+)|end figures) -->$', re.M)
SCOPE_OPENING = re.compile(r'^<!-- figures (\S+) -->$', re.M)


def paths(records=False):
    """The documents' paths, sorted, and with records the records'."""
    listed = subprocess.run(
        ['git', '-C', ROOT, 'ls-files', '-z', '--cached', '--others', '--exclude-standard', '--', *DOCUMENTS],
        capture_output=True, text=True, check=True).stdout.split('\0')
    names = {pathlib.PurePosixPath(name) for name in listed if name}
    return sorted(ROOT / name for name in names
                  if (is_document(name) or records and is_record(name)) and (ROOT / name).is_file())


def is_document(name):
    """Whether name, a path from the root, is a document's."""
    if any(part.startswith('.') for part in name.parts) or is_record(name):
        return False
    return name.parts[0] != VENDOR or (len(name.parts) == 3 and name.name == VENDOR_README)


def is_record(name):
    """Whether name, a path from the root, is a record's."""
    return name.parts[:len(RECORDS.parts)] == RECORDS.parts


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


def spans(text, scope):
    """Where scope runs in text: each opening's end and the next edge's
    start, or the text's end."""
    edges = list(SCOPE_EDGE.finditer(text))
    for edge, after in zip(edges, edges[1:] + [None]):
        if edge.group('scope') == scope:
            yield edge.end(), after.start() if after else len(text)


class Documents:
    """The documents a check reads and rewrites, all of them unless
    given: texts holds each one's text, by path, with the rewrites made
    so far."""

    def __init__(self, documents=None):
        self.texts = {path: path.read_text() for path in (paths() if documents is None else documents)}

    def search(self, pattern, scope=None):
        """pattern's matches in the documents, or in scope's text."""
        if scope is None:
            return [Found(path, match) for path, text in self.texts.items() for match in pattern.finditer(text)]
        return [Found(path, match) for path, text in self.texts.items() for start, end in spans(text, scope)
                for match in pattern.finditer(text, start, end)]

    def not_once(self, pattern, found, scope=None):
        """Why found, pattern's matches, is not one: where it was found, if
        anywhere."""
        where = 'the documents' if scope is None else f'the documents\' <!-- figures {scope} --> scopes'
        places = ''.join(f'\n  {each.place()}' for each in found)
        return f'"{pattern.pattern}" found {len(found)} times in {where}, not once{places}'

    def find(self, pattern, scope=None):
        """pattern's one match in the documents, or in scope's text; exits
        if it has none or more than one."""
        found = self.search(pattern, scope)
        if len(found) != 1:
            sys.exit(self.not_once(pattern, found, scope))
        return found[0]

    def unread(self, pattern, read):
        """pattern's matches, a block's or scope's markers, whose first
        group, the block's or scope's name, is not of read: text no check
        reads, which a check exits on rather than leave unchecked."""
        unread = [found for found in self.search(pattern) if found.match.group(1) not in read]
        if unread:
            sys.exit(''.join(f'{found.place()}: {found.match.group(0)}, which nothing checks\n'
                             for found in unread).rstrip())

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
