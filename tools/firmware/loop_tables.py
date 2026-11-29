"""What the tools that write the loop's tables share: reading a value
where an image holds it, writing a gain as the tables do, and rewriting
a table between its markers wherever it is in the documents.

A place is where an image holds a float: {at, kind, offset}, kind
block, a float at offset from at; immediate, the operand of a
move.l #imm (M68000PRM, MOVE: size bits 10, source mode 7 register 4,
in the opcode word before it); float, a float at at.
"""

import html
import importlib.util
import math
import pathlib
import re
import struct

ROOT = pathlib.Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('documents', ROOT / 'tools/documents.py')
documents = importlib.util.module_from_spec(spec)
spec.loader.exec_module(documents)
IMAGES = ROOT / 'third_party/firmware/images'

# move.l #imm,<ea>: the size bits and the source field of its opcode
MOVE_SIZE_MASK = 0xf000
MOVE_LONG = 0x2000
SOURCE_MASK = 0x003f
SOURCE_IMMEDIATE = 0x003c

# how close a float read from an image must be to the value cited
FLOAT_TOLERANCE = 1e-6

SUPERSCRIPTS = str.maketrans('-0123456789', '⁻⁰¹²³⁴⁵⁶⁷⁸⁹')
MINUS = '−'


def number(value):
    """A time or a coefficient as the tables write it: 500, 0.0595."""
    return '%g' % value


def power(value, digits=None):
    """A gain, signed, as N × 10ⁿ; to digits significant digits when
    given, else as many as it has."""
    text = '%e' % abs(value) if digits is None else '%.*e' % (digits - 1, abs(value))
    mantissa, exponent = text.split('e')
    mantissa = mantissa.rstrip('0').rstrip('.') if '.' in mantissa else mantissa
    sign = MINUS if value < 0 else '+'
    return '%s%s × 10%s' % (sign, mantissa, str(int(exponent)).translate(SUPERSCRIPTS))


def code(text):
    """Markdown's backticks as the page's <code>."""
    return re.sub(r'`([^`]*)`', r'<code>\1</code>', html.escape(text, quote=False))


def float_at(rom, at):
    return struct.unpack('>f', rom[at:at + 4])[0]


def image(name):
    """The bytes of third_party/firmware/images/NAME.bin."""
    return (IMAGES / (name + '.bin')).read_bytes()


def place_fault(rom, place, value):
    """Why the float at place is not value, or None when it is."""
    at = int(place['at'], 16)
    if place['kind'] == 'block':
        at += int(place['offset'], 16)
    elif place['kind'] == 'immediate':
        opcode = struct.unpack('>H', rom[at - 2:at])[0]
        if opcode & MOVE_SIZE_MASK != MOVE_LONG or opcode & SOURCE_MASK != SOURCE_IMMEDIATE:
            return 'no move.l #imm (opcode %#06x)' % opcode
    elif place['kind'] != 'float':
        return 'no kind %r' % place['kind']
    found = float_at(rom, at)
    if not math.isclose(found, value, rel_tol=FLOAT_TOLERANCE):
        return 'the image holds %g' % found
    return None


class Markers:
    """The markers a tool writes a document's table between,

        <!-- SCRIPT WHICH -->
        <!-- end SCRIPT -->

    SCRIPT the tool's file name, WHICH which table, wherever in the
    documents they are (tools/documents.py)."""

    def __init__(self, script):
        self.script = script

    def block(self, which):
        """The pattern of the which table between its markers, its
        indent the first group."""
        return re.compile(r'^([ \t]*)<!-- %s %s -->\n.*?^[ \t]*<!-- end %s -->$'
                          % (re.escape(self.script), re.escape(which), re.escape(self.script)), re.M | re.S)

    def update(self, tables, write):
        """Each of tables, {which: lines}, rewritten between its markers,
        the documents changed written when write; exits when the
        documents lack a table's one block.  Where the tables drifted,
        when not write."""
        texts = documents.Documents()
        texts.unread(re.compile(r'^[ \t]*<!-- %s (\S+) -->$' % re.escape(self.script), re.M), tables)
        drifted = []
        for which, lines in tables.items():
            found = texts.find(self.block(which))
            indent = found.match.group(1)
            body = [indent + line if line else line for line in lines]
            block = '\n'.join(['%s<!-- %s %s -->' % (indent, self.script, which), *body,
                               '%s<!-- end %s -->' % (indent, self.script)])
            if texts.replace(found, block):
                drifted.append(found.place())
        if write:
            texts.write()
            return []
        return drifted
