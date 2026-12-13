"""Checks that every citation in the documents (tools/documents.py)
reaches what it names, so that a document moved, merged or cut cannot
leave one pointing at nothing.

    python3 -I tools/citation_check.py

A citation names a document and, as the documents cite each other,
sections of it in quotes:

    (`restart.md`, "The installer", "Erase and download")
    (docs/emulator.md, "The boards")
    `hardware-investigations.md` item 13, "Measured, flash over BDM"
    (above, "A file for some images")

The document resolves as the documents name one: relative to the
citing document; else from the repository's root; else, a bare name or
a path's last parts as the C's comments and docs/emulator.md give
docs/firmware/'s documents, the one document whose path ends with it,
an error if several do.  Each quoted section must be a heading of it or
a lead-in, the bold or italic words opening a paragraph or a list item
(**The fit.**, *Boot check.*), which most sections the documents cite
are: the same words, any case, or their start, the rest after a comma,
colon or parenthesis ("Failing the unit" for "Failing the unit:
`0x4d4b0`").  "item N" must be a numbered item of it, a heading
"## N. ...", as hardware-investigations.md's are.  A document named in
passing, with no section, must resolve too.

A Markdown link's target resolves relative to the citing document
alone, as GitHub follows it, and its #anchor must be a heading's, as
GitHub makes one (tools/pages_render.py's fragment), or an HTML id.  A link to this repository on GitHub
(blob/main or tree/main), from a document or a page's source, must name
a file there, and its anchor likewise.

The code's comments cite the documents the same way: C, Rust, TOML,
Python, shell, YAML and the Makefiles (CODE), but vendor material and
the examples of EXAMPLES.  There each comment's leader is blanked, so
that a citation wrapped over lines reads as one, and only a citation
with a section or an item is read, since a path in code is as often a
file it writes or installs as one it cites.

A record of docs/records/, kept as it was written, is not read: its
citations stand as they were.  It is still cited, and a citation of it
must resolve.

Text in fenced code blocks, HTML comments and other URLs is not read.
EXCEPTIONS lists the citations this check cannot follow, each with its
reason; one that no longer occurs is an error too.  Exits nonzero on
any failure.
"""

import argparse
import collections
import dataclasses
import functools
import pathlib
import re
import subprocess
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import documents  # noqa: E402
from pages_render import BLOB, ROOT, fragment  # noqa: E402

EXCEPTIONS = ROOT / 'tools/citation-exceptions.tsv'
# the code whose comments cite the documents, as git's pathspecs: C,
# Rust, TOML, Python, shell, YAML and the Makefiles
CODE = ('*.c', '*.h', '*.rs', '*.toml', '*.py', '*.sh', '*.yml', '*.yaml', 'Makefile', '*/Makefile', '*.mk')
# what in third_party/ is the project's code, not vendor material or
# generated from it (third_party/NOTICE)
OURS_IN_VENDOR = ('third_party/firmware/rewritten/', 'third_party/firmware/include/', 'third_party/firmware/Makefile')
# the code whose citations are examples, not citations: this check's own
# and its tests'
EXAMPLES = ('tools/citation_check.py', 'tools/test_citation_check.py', 'tools/test_documents.py')
# a comment's leader at a line's start: C's, Rust's doc comments', and
# the hash of TOML, Python, shell, YAML and make
COMMENT_LEADER = re.compile(r'^[ \t]*(?:/\*+|\*+(?!/)|//[/!]?|#+)', re.M)
# this repository on GitHub, as links to a file or folder on main begin
REPOSITORY = BLOB.removesuffix('blob/main/')
REPOSITORY_LINK = re.compile(re.escape(REPOSITORY) + r'(?:blob|tree)/main/([^\s#)"\'<>`\\]+)(?:\\?#([^\s)"\'<>`\\]+))?')
# what is not read: fenced code blocks, HTML comments, and URLs
FENCE = re.compile(r'^ {0,3}(`{3,}|~{3,}).*?^ {0,3}\1[ \t]*$', re.M | re.S)
COMMENT = re.compile(r'<!--.*?-->', re.S)
URL = re.compile(r'\b(?:https?|ftp)://[^\s)>\]"\'`]+')
# a document cited: a Markdown link to it, or its path, in backquotes or not
DOCUMENT = (r'(?:\[[^\]]*\]\((?P<link>[^)\s#]+\.md)(?:#[^)\s]*)?\)'
            r'|`?(?<![\w*./%${}<-])(?P<name>(?:\.{1,2}/|[\w-]+/)*[\w.-]*\w\.md)\b`?)')
# its numbered item and its sections, quoted after it: `file.md`, "A",
# "B", `file.md`'s "A" or `file.md` item 7, "A"
QUOTED = r'"[^"]+"(?:,\s+"[^"]+")*'
CITATION = re.compile(DOCUMENT + r"(?:'s)?(?:\s+item\s+(?P<item>\d+))?(?:(?:,|'s)\s+(?P<sections>" + QUOTED + '))?')
# the citing document's own sections: (above, "A") or (below, "A")
HERE = re.compile(r'\((?:above|below),\s+(?P<sections>' + QUOTED + ')')
QUOTE = re.compile(r'"([^"]+)"')
# a hyphenated word wrapped at its hyphen, as comments wrap
WRAPPED_HYPHEN = re.compile(r'-\n\s*')
# a link to a URL, whose words name what is there
ELSEWHERE = re.compile(r'\[(?:[^\[\]]|\[[^\]]*\])*\]\((?=[a-z][a-z0-9+.-]*:)[^)\s]*\)', re.I)
# a Markdown link or image, its target and anchor
LINK = re.compile(r'!?\[(?:[^\[\]]|\[[^\]]*\])*\]\((?P<target><[^>]*>|[^)\s]*)(?:\s+"[^"]*")?\)')
# a heading, ATX style, its level's hashes and its text
HEADING = re.compile(r'^ {0,3}(#{1,6})[ \t]+(.*?)(?:[ \t]+#+)?[ \t]*$', re.M)
# a numbered item: a heading of ITEM_LEVEL whose text is its number, as
# hardware-investigations.md's (tools/pages_render.py)
ITEM = re.compile(r'(\d+)\. ')
ITEM_LEVEL = 2
# a lead-in: bold or italic words, within a paragraph, opening one or a
# list item
LEAD_IN = re.compile(r'(?:^[ \t]*(?:[-*+]|\d+[.)])[ \t]+|(?:\A|\n[ \t]*\n)[ \t]*)'
                     r'(\*\*|__|\*|_)(?=\S)((?:(?!\n[ \t]*\n).)+?)(?<=\S)\1', re.M | re.S)
# an HTML element's id or a named anchor
HTML_ID = re.compile(r'<[^>]*\b(?:id|name)="([^"]+)"')
# what follows a section's cited start in its full title
CONTINUES = re.compile(r'\s*(?:[,:;(]|--|—)')
# markup cut from a title before it is compared
INLINE_LINK = re.compile(r'\[([^\]]*)\]\([^)]*\)')
MARKUP = re.compile(r'[`*_]|<[^>]+>')
TRAILING = '.:;,'


@dataclasses.dataclass(frozen=True)
class Failure:
    """A citation that does not reach what it names: the citing
    document, its line, the citation as EXCEPTIONS keys it, and why."""
    path: pathlib.Path
    line: int
    cited: str
    why: str

    def __str__(self):
        return f'{documents.relative(self.path)}:{self.line}: {self.why}'


def blank(text, pattern):
    """text with pattern's matches blanked, their lines kept, so that an
    offset is still its line's."""
    return pattern.sub(lambda match: re.sub(r'[^\n]', ' ', match.group(0)), text)


def readable(text):
    """The text a citation is read from: fenced code, comments, the words
    of links elsewhere, which name another project's files, and URLs
    blanked."""
    return blank(blank(blank(blank(text, FENCE), COMMENT), ELSEWHERE), URL)


def title(text):
    """A heading's or lead-in's words, as titles are compared: markup
    cut, white space folded, trailing punctuation dropped, any case."""
    plain = MARKUP.sub('', INLINE_LINK.sub(r'\1', text))
    return ' '.join(plain.split()).rstrip(TRAILING).casefold()


@dataclasses.dataclass
class Target:
    """A document cited: its section titles, its numbered items and its
    anchors."""
    titles: set
    items: set
    anchors: set


@functools.cache
def target(path):
    """What a citation of path may name in it."""
    text = path.read_text()
    if path.suffix != '.md':
        return Target(set(), set(), set(HTML_ID.findall(text)))
    text = blank(blank(text, FENCE), COMMENT)
    headings = HEADING.findall(text)
    titles = {title(heading) for _, heading in headings}
    titles |= {title(words) for _, words in LEAD_IN.findall(text)}
    items = {item.group(1) for level, heading in headings
             if len(level) == ITEM_LEVEL and (item := ITEM.match(heading))}
    anchors, seen = set(HTML_ID.findall(text)), collections.Counter()
    for _, heading in headings:
        anchor = fragment(heading.strip())
        anchors.add(f'{anchor}-{seen[anchor]}' if seen[anchor] else anchor)
        seen[anchor] += 1
    return Target(titles, items, anchors)


def has_section(path, section):
    """Whether section names a heading or lead-in of path's document."""
    wanted = title(section)
    return any(each == wanted or each.startswith(wanted) and CONTINUES.match(each, len(wanted))
               for each in target(path).titles)


@functools.cache
def every_document():
    """The documents and the records: what a citation may name."""
    return tuple(documents.paths(records=True))


def citing_documents():
    """The documents whose citations are read: all but the records."""
    return tuple(path for path in every_document() if not documents.is_record(documents.relative(path)))


def code_paths():
    """The code whose comments cite the documents: CODE's files, but
    vendor material and what is generated from it."""
    listed = subprocess.run(
        ['git', '-C', ROOT, 'ls-files', '-z', '--cached', '--others', '--exclude-standard', '--', *CODE],
        capture_output=True, text=True, check=True).stdout.split('\0')
    names = {pathlib.PurePosixPath(name) for name in listed if name}
    return sorted(ROOT / name for name in names
                  if str(name) not in EXAMPLES and not any(part.startswith('.') and part != '.github' for part in name.parts)
                  and (name.parts[0] != documents.VENDOR or str(name).startswith(OURS_IN_VENDOR))
                  and (ROOT / name).is_file())


def code_readable(text):
    """The text of code a citation is read from: each line's comment
    leader blanked, so that a citation wrapped over lines reads as one,
    and URLs blanked."""
    return blank(blank(text, COMMENT_LEADER), URL)


def resolve(citing, name):
    """The document name cites from citing, or why there is none."""
    for path in (citing.parent / name, ROOT / name):
        if path.is_file():
            return path.resolve(), None
    parts = pathlib.PurePosixPath(name).parts
    ending = [path for path in every_document() if path.parts[-len(parts):] == parts]
    if len(ending) == 1:
        return ending[0], None
    if ending:
        return None, f'{name} names {len(ending)} documents: ' + ', '.join(
            str(documents.relative(path)) for path in ending)
    return None, f'{name} names no file'


def anchor_failure(path, anchor):
    """Why anchor is not one of path's, or nothing."""
    if anchor and anchor not in target(path).anchors:
        return f'{documents.relative(path)} has no anchor #{anchor}'
    return None


def link_target(citing, raw):
    """A Markdown link's target as a repository file and anchor, or
    nothing for a URL or a mail address."""
    raw = raw.strip('<>')
    if not raw or re.match(r'[a-z][a-z0-9+.-]*:', raw, re.I):
        return None
    name, _, anchor = raw.partition('#')
    return (citing if not name else (citing.parent / name).resolve()), anchor


def check(path, text):
    """The failures of the citations in path's document, text."""
    failures = []

    def fail(offset, cited, why):
        failures.append(Failure(path, text.count('\n', 0, offset) + 1, cited, why))

    def sections(cited, resolved, match):
        for section in QUOTE.findall(match.group('sections')):
            section = WRAPPED_HYPHEN.sub('-', section)
            if not has_section(resolved, section):
                fail(match.start(), f'{cited} "{section}"',
                     f'{documents.relative(resolved)} has no section "{" ".join(section.split())}"')

    def cite(read, named):
        """The failures of the documents and sections read cites, and with
        named of the documents it names with neither."""
        for match in CITATION.finditer(read):
            if not named and not (match.group('sections') or match.group('item')):
                continue
            name = match.group('link') or match.group('name')
            if match.group('link'):
                resolved = (path.parent / name).resolve()
            else:
                resolved, why = resolve(path, name)
                if why:
                    fail(match.start(), name, why)
                    continue
            if not resolved.is_file():
                continue
            item = match.group('item')
            if item and item not in target(resolved).items:
                fail(match.start(), f'{name} item {item}', f'{documents.relative(resolved)} has no item {item}')
            if match.group('sections'):
                sections(name, resolved, match)

    for match in REPOSITORY_LINK.finditer(text):
        name, anchor = match.group(1).rstrip('/.,'), match.group(2)
        cited = REPOSITORY + name
        if not (ROOT / name).exists():
            fail(match.start(), cited, f'{cited} names no file')
        elif why := anchor_failure(ROOT / name, anchor) if name.endswith('.md') else None:
            fail(match.start(), f'{cited}#{anchor}', why)
    if path.suffix == '.html':
        return failures
    if path.suffix != '.md':
        cite(code_readable(text), named=False)
        return failures
    read = readable(text)
    for match in LINK.finditer(read):
        found = link_target(path, match.group('target'))
        if found is None:
            continue
        linked, anchor = found
        cited = match.group('target')
        if not linked.exists():
            fail(match.start(), cited, f'link to {cited}, which names no file')
        elif linked.suffix == '.md' and (why := anchor_failure(linked, anchor)):
            fail(match.start(), cited, why)
    cite(read, named=True)
    for match in HERE.finditer(read):
        sections('here', path, match)
    return failures


def exceptions():
    """EXCEPTIONS' citations, (document, cited), each with its reason."""
    found = {}
    for number, line in enumerate(EXCEPTIONS.read_text().splitlines(), 1):
        if not line or line.startswith('#'):
            continue
        fields = line.split('\t')
        if len(fields) != 3 or not fields[2]:
            sys.exit(f'{documents.relative(EXCEPTIONS)}:{number}: not a document, a citation and a reason')
        found[fields[0], fields[1]] = fields[2]
    return found


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.parse_args()
    allowed = exceptions()
    used = set()
    failures = []
    for path in citing_documents() + tuple(code_paths()):
        for failure in check(path, path.read_text(errors='replace')):
            key = (str(documents.relative(failure.path)), failure.cited)
            if key in allowed:
                used.add(key)
            else:
                failures.append(str(failure))
    failures += [f'{documents.relative(EXCEPTIONS)}: {document}: {cited} no longer fails; drop its line'
                 for document, cited in allowed if (document, cited) not in used]
    for failure in failures:
        print(failure)
    return 1 if failures else 0


if __name__ == '__main__':
    sys.exit(main())
