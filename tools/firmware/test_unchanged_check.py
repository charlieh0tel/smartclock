"""Tests of unchanged_check.py's verdicts, on ELF objects written here:
a .text, a .rodata holding TABLE, UNUSED and AFTER, or LONE and BYTE in
UNUSED's place, the relocations of both, and a symbol table.

    python3 tools/firmware/test_unchanged_check.py
"""

import unittest
from dataclasses import dataclass, field, replace

from unchanged_check import (HEADER, IDENT_SIZE, RELOCATION, RELOCATION_TYPE_BITS, SECTION, SHF_EXECINSTR,
                             SHT_RELA, SHT_STRTAB, SHT_SYMTAB, STB_LOCAL, STT_SECTION, SYMBOL, SYMBOL_TYPE_BITS,
                             Agreement, Proof, Range, Unexplained, compare, parse)

# What the objects written here have in their file header: ELF32,
# big-endian, version 1, a relocatable object for the 68000.
IDENT = b"\x7fELF\x01\x02\x01" + bytes(IDENT_SIZE - 7)
ET_REL, EM_68K, EV_CURRENT = 1, 4, 1
SHF_ALLOC = 0x2
SHT_PROGBITS = 1
SHN_ABS = 0xfff1
STB_GLOBAL = 1
STT_NOTYPE, STT_OBJECT, STT_FUNC = 0, 1, 2
R_68K_32, R_68K_16 = 1, 2
ALIGN = 2
TEXT, RODATA = 1, 2
TABLE = b"\xaa" * 4
UNUSED = b"\x02\x01"
AFTER = b"\xbb" * 4
LONE, BYTE = b"\x07", b"\x09"


@dataclass(frozen=True)
class Spec:
    """An object to write: its sections' bytes, its symbols as (name,
    value, size, binding, type, section index), locals first, and the
    relocations of .text and .rodata as (offset, symbol name, type,
    addend)."""
    text: bytes = bytes(12)
    rodata: bytes = TABLE + UNUSED + AFTER
    symbols: tuple = (
        (".text", 0, 0, STB_LOCAL, STT_SECTION, TEXT),
        (".rodata", 0, 0, STB_LOCAL, STT_SECTION, RODATA),
        ("ABS_ONE", 0x100, 0, STB_LOCAL, STT_NOTYPE, SHN_ABS),
        ("ABS_TWO", 0x200, 0, STB_LOCAL, STT_NOTYPE, SHN_ABS),
        ("TABLE", 0, 4, STB_LOCAL, STT_OBJECT, RODATA),
        ("UNUSED", 4, 2, STB_LOCAL, STT_OBJECT, RODATA),
        ("AFTER", 6, 4, STB_LOCAL, STT_OBJECT, RODATA),
        ("main", 0, 12, STB_GLOBAL, STT_FUNC, TEXT),
    )
    text_relocations: tuple = ((2, ".rodata", R_68K_32, 6), (6, "ABS_TWO", R_68K_32, 0), (8, "AFTER", R_68K_32, 2))
    rodata_relocations: tuple = ((6, "main", R_68K_32, 0),)
    names: dict = field(default_factory=dict)


# The base cut of UNUSED: AFTER and what points into it two bytes lower.
CUT = Spec(rodata=TABLE + AFTER,
           symbols=tuple(symbol if symbol[0] != "AFTER" else ("AFTER", 4, *symbol[2:])
                         for symbol in Spec().symbols if symbol[0] != "UNUSED"),
           text_relocations=((2, ".rodata", R_68K_32, 4), (6, "ABS_TWO", R_68K_32, 0), (8, "AFTER", R_68K_32, 2)),
           rodata_relocations=((4, "main", R_68K_32, 0),))


def unused_as(*symbols) -> tuple:
    """Spec's symbols with UNUSED's replaced by symbols, each (name,
    value, size) of a local object in .rodata."""
    return tuple(new for symbol in Spec().symbols
                 for new in ([(*each, STB_LOCAL, STT_OBJECT, RODATA) for each in symbols]
                             if symbol[0] == "UNUSED" else [symbol]))


# UNUSED's two bytes are LONE, which nothing refers to, and BYTE, which
# .text does.
PADDED = replace(Spec(), rodata=TABLE + LONE + BYTE + AFTER, symbols=unused_as(("LONE", 4, 1), ("BYTE", 5, 1)),
                 text_relocations=((2, ".rodata", R_68K_32, 5), *Spec().text_relocations[1:]))
# PADDED's cut of LONE: BYTE and what points at it one byte lower, and
# padding where BYTE was, so that AFTER stays where it was.
ABSORBED = replace(PADDED, rodata=TABLE + BYTE + bytes(1) + AFTER, symbols=unused_as(("BYTE", 4, 1)),
                   text_relocations=((2, ".rodata", R_68K_32, 4), *Spec().text_relocations[1:]))


def strings(names: list[str]) -> tuple[bytes, dict[str, int]]:
    table, offsets = b"\0", {}
    for name in names:
        offsets[name] = len(table)
        table += name.encode() + b"\0"
    return table, offsets


def written(spec: Spec) -> bytes:
    """The object spec describes, its symbols renamed by spec.names."""
    symbols = [(spec.names.get(name, name), *rest) for name, *rest in spec.symbols]
    index = {name: number + 1 for number, (name, *_) in enumerate(spec.symbols)}
    symbol_names, symbol_offsets = strings([name for name, *_ in symbols])
    symtab = bytes(SYMBOL.size) + b"".join(
        SYMBOL.pack(symbol_offsets[name], value, size, binding << SYMBOL_TYPE_BITS | kind, 0, shndx)
        for name, value, size, binding, kind, shndx in symbols)
    first_global = 1 + sum(1 for symbol in symbols if symbol[3] == STB_LOCAL)

    def relocations(entries):
        return b"".join(RELOCATION.pack(offset, index[name] << RELOCATION_TYPE_BITS | kind, addend)
                        for offset, name, kind, addend in entries)

    # (name, type, flags, body, link, info, align, entsize), after the null section.
    sections = [
        (".text", SHT_PROGBITS, SHF_ALLOC | SHF_EXECINSTR, spec.text, 0, 0, ALIGN, 0),
        (".rodata", SHT_PROGBITS, SHF_ALLOC, spec.rodata, 0, 0, ALIGN, 0),
        (".rela.text", SHT_RELA, 0, relocations(spec.text_relocations), 5, TEXT, 4, RELOCATION.size),
        (".rela.rodata", SHT_RELA, 0, relocations(spec.rodata_relocations), 5, RODATA, 4, RELOCATION.size),
        (".symtab", SHT_SYMTAB, 0, symtab, 6, first_global, 4, SYMBOL.size),
        (".strtab", SHT_STRTAB, 0, symbol_names, 0, 0, 1, 0),
    ]
    section_names, section_offsets = strings([section[0] for section in sections] + [".shstrtab"])
    sections.append((".shstrtab", SHT_STRTAB, 0, section_names, 0, 0, 1, 0))
    body, headers = b"", [bytes(SECTION.size)]
    start = IDENT_SIZE + HEADER.size
    for name, kind, flags, data, link, info, align, entsize in sections:
        headers.append(SECTION.pack(section_offsets[name], kind, flags, 0, start + len(body), len(data), link, info,
                                    align, entsize))
        body += data
    header = HEADER.pack(ET_REL, EM_68K, EV_CURRENT, 0, 0, start + len(body), 0, IDENT_SIZE + HEADER.size, 0, 0,
                         SECTION.size, len(headers), len(headers) - 1)
    return IDENT + header + body + b"".join(headers)


def verdict(base: Spec, work: Spec) -> str:
    return compare(written(base), written(work)).verdict


def unexplained(base: Spec, work: Spec) -> str:
    with unittest.TestCase().assertRaises(Unexplained) as raised:
        compare(written(base), written(work))
    return str(raised.exception)


def reordered(spec: Spec) -> Spec:
    """spec with ABS_ONE and ABS_TWO's symbol table entries swapped."""
    symbols = list(spec.symbols)
    one, two = (next(number for number, symbol in enumerate(symbols) if symbol[0] == name)
                for name in ("ABS_ONE", "ABS_TWO"))
    symbols[one], symbols[two] = symbols[two], symbols[one]
    return replace(spec, symbols=tuple(symbols))


class Verdicts(unittest.TestCase):
    def test_identical(self):
        self.assertEqual(verdict(Spec(), Spec()), "identical")

    def test_names(self):
        self.assertEqual(verdict(Spec(), Spec(names={"TABLE": "LIST"})), "identical but for names")

    def test_removed(self):
        agreement = compare(written(Spec()), written(CUT))
        self.assertEqual(agreement.verdict, "identical but for unused data removed")
        self.assertEqual(agreement.summary, [".rodata: removed 0x4+2 in base (UNUSED): 02 01"])

    def test_added(self):
        agreement = compare(written(CUT), written(Spec()))
        self.assertEqual(agreement.verdict, "identical but for unused data added")
        self.assertEqual(agreement.summary, [".rodata: added 0x4+2 in work (UNUSED): 02 01"])

    def test_symbol_order(self):
        self.assertEqual(verdict(Spec(), reordered(Spec())), "identical but for symbol order")

    def test_names_and_removed(self):
        self.assertEqual(verdict(Spec(), replace(CUT, names={"TABLE": "LIST"})),
                         "identical but for names and unused data removed")

    def test_names_and_symbol_order(self):
        self.assertEqual(verdict(Spec(), replace(reordered(Spec()), names={"ABS_ONE": "ABS_THREE"})),
                         "identical but for names and symbol order")

    def test_all_three(self):
        self.assertEqual(verdict(Spec(), replace(reordered(CUT), names={"ABS_ONE": "ABS_THREE"})),
                         "identical but for names, symbol order and unused data removed")

    def test_removed_relocation_with_its_bytes(self):
        base = replace(Spec(), rodata_relocations=((4, "main", R_68K_16, 0), *Spec().rodata_relocations))
        self.assertEqual(verdict(base, CUT), "identical but for unused data removed")

    def test_range_placed_at_its_symbol(self):
        """UNUSED's bytes the same as TABLE's: the range could start at
        any of TABLE's bytes, and starts where UNUSED does."""
        agreement = compare(written(replace(Spec(), rodata=TABLE + TABLE[:2] + AFTER)),
                            written(CUT))
        self.assertEqual(agreement.summary, [".rodata: removed 0x4+2 in base (UNUSED): aa aa"])

    def test_one_past_the_end_before_a_range(self):
        base = replace(Spec(), text_relocations=((2, ".rodata", R_68K_32, 4), *Spec().text_relocations[1:]))
        work = replace(CUT, text_relocations=((2, ".rodata", R_68K_32, 4), *CUT.text_relocations[1:]))
        agreement = compare(written(base), written(work))
        self.assertEqual(agreement.verdict, "identical but for unused data removed")
        self.assertIn("read as one past TABLE", agreement.summary[-1])


    def test_removed_absorbed_by_padding(self):
        agreement = compare(written(PADDED), written(ABSORBED))
        self.assertEqual(agreement.verdict, "identical but for unused data removed, absorbed by padding")
        self.assertEqual(agreement.summary,
                         [".rodata: removed 0x4+1 in base (LONE), absorbed by padding at 0x5 in work: 07"])

    def test_added_absorbed_by_padding(self):
        agreement = compare(written(ABSORBED), written(PADDED))
        self.assertEqual(agreement.verdict, "identical but for unused data added, absorbed by padding")
        self.assertEqual(agreement.summary,
                         [".rodata: added 0x4+1 in work (LONE), absorbed by padding at 0x5 in base: 07"])

    def test_some_absorbed_by_padding(self):
        agreement = Agreement(data="removed", ranges={RODATA: (Range(0, 2), Range(4, 1, 6))})
        self.assertEqual(agreement.verdict, "identical but for unused data removed, some absorbed by padding")


class NearMisses(unittest.TestCase):
    def test_relocation_into_the_range(self):
        base = replace(Spec(), text_relocations=((2, ".rodata", R_68K_32, 5), *Spec().text_relocations[1:]))
        self.assertIn("refers to 0x5, inside a range", unexplained(base, CUT))

    def test_relocation_to_a_removed_symbol(self):
        base = replace(Spec(), text_relocations=(*Spec().text_relocations[:2], (8, "UNUSED", R_68K_32, 0)))
        work = replace(CUT, text_relocations=(*CUT.text_relocations[:2], (8, "AFTER", R_68K_32, 0)))
        self.assertIn("refers to UNUSED, removed with its bytes", unexplained(base, work))

    def test_shift_not_the_size_removed(self):
        work = replace(CUT, text_relocations=((2, ".rodata", R_68K_32, 5), *CUT.text_relocations[1:]))
        self.assertIn("moved by -2 to 0x4, but to 0x5", unexplained(Spec(), work))

    def test_changed_instruction_byte(self):
        work = replace(CUT, text=b"\x4e\x75" + bytes(10))
        self.assertIn("(.text): byte 0x0 differs", unexplained(Spec(), work))

    def test_symbol_value_not_shifted(self):
        work = replace(CUT, symbols=tuple(symbol if symbol[0] != "AFTER" else ("AFTER", 5, *symbol[2:])
                                          for symbol in CUT.symbols))
        self.assertIn("symbol AFTER in base has no counterpart in work, where work's is value 4 and 5",
                      unexplained(Spec(), work))

    def test_range_not_a_whole_alignment(self):
        base = replace(Spec(), rodata=TABLE + UNUSED[:1] + AFTER,
                       symbols=tuple(("UNUSED", 4, 1, *symbol[3:]) if symbol[0] == "UNUSED"
                                     else ("AFTER", 5, *symbol[2:]) if symbol[0] == "AFTER" else symbol
                                     for symbol in Spec().symbols),
                       text_relocations=((2, ".rodata", R_68K_32, 5), *Spec().text_relocations[1:]),
                       rodata_relocations=((5, "main", R_68K_32, 0),))
        self.assertIn("1 bytes at 0x4 are not a whole number of its 2-byte alignment", unexplained(base, CUT))

    def test_global_symbol_in_the_range(self):
        base = replace(Spec(), symbols=tuple(symbol for symbol in Spec().symbols if symbol[0] != "UNUSED")
                       + (("UNUSED", 4, 2, STB_GLOBAL, STT_OBJECT, RODATA),))
        self.assertIn("symbol UNUSED, not local", unexplained(base, CUT))

    def test_changed_data_same_size(self):
        work = replace(Spec(), rodata=TABLE + b"\x02\x02" + AFTER)
        self.assertIn("(.rodata): byte 0x5 differs", unexplained(Spec(), work))



class PaddingNearMisses(unittest.TestCase):
    def test_referenced_constant_removed(self):
        base = replace(PADDED, text_relocations=(*PADDED.text_relocations[:2], (8, "LONE", R_68K_32, 0)))
        work = replace(ABSORBED, text_relocations=(*ABSORBED.text_relocations[:2], (8, "BYTE", R_68K_32, 0)))
        self.assertIn("refers to LONE, removed with its bytes", unexplained(base, work))

    def test_changed_data_elsewhere(self):
        work = replace(ABSORBED, rodata=TABLE + BYTE + bytes(1) + AFTER[:3] + b"\xbc")
        self.assertIn("(.rodata): byte 0x9 differs", unexplained(PADDED, work))

    def test_padding_not_zero(self):
        work = replace(ABSORBED, rodata=TABLE + BYTE + b"\x01" + AFTER)
        self.assertIn("(.rodata): byte 0x4 differs", unexplained(PADDED, work))

    def test_reference_into_the_padding(self):
        """BYTE moved but what pointed at it left pointing at the
        padding."""
        work = replace(ABSORBED, text_relocations=PADDED.text_relocations)
        self.assertIn("refers to 0x5 in base, moved by -1 to 0x4, but to 0x5 in work", unexplained(PADDED, work))

    def test_following_data_moved_without_padding(self):
        """LONE's byte taken up at the section's end, by no padding:
        AFTER moved off its alignment."""
        work = replace(ABSORBED, rodata=TABLE + BYTE + AFTER + bytes(1),
                       symbols=tuple(("AFTER", 5, *symbol[2:]) if symbol[0] == "AFTER" else symbol
                                     for symbol in unused_as(("BYTE", 4, 1))),
                       text_relocations=((2, ".rodata", R_68K_32, 4), (6, "ABS_TWO", R_68K_32, 0),
                                         (8, "AFTER", R_68K_32, 2)),
                       rodata_relocations=((5, "main", R_68K_32, 0),))
        self.assertIn("ends at 0xa in work, not before bytes on a 2-byte boundary", unexplained(PADDED, work))

    def test_padding_off_its_boundary(self):
        base = replace(PADDED, rodata=TABLE + LONE + BYTE + BYTE + AFTER[:3],
                       symbols=unused_as(("LONE", 4, 1), ("BYTE", 5, 1), ("SECOND", 6, 1)),
                       rodata_relocations=())
        work = replace(base, rodata=TABLE + BYTE + BYTE + bytes(1) + AFTER[:3],
                       symbols=unused_as(("BYTE", 4, 1), ("SECOND", 5, 1)), text_relocations=ABSORBED.text_relocations)
        self.assertIn("ends at 0x7 in work, not before bytes on a 2-byte boundary", unexplained(base, work))

    def test_symbol_straddling_the_padding(self):
        base = replace(PADDED, symbols=unused_as(("LONE", 4, 1), ("BYTE", 5, 2)))
        work = replace(ABSORBED, symbols=unused_as(("BYTE", 4, 2)))
        self.assertIn("symbol BYTE at 0x5, 2 bytes, straddles 0x6, where padding ends", unexplained(base, work))

    def test_relocation_straddling_the_padding(self):
        base = replace(PADDED, rodata_relocations=((5, "main", R_68K_16, 0),))
        work = replace(ABSORBED, rodata_relocations=((4, "main", R_68K_16, 0),))
        self.assertIn(".rela.rodata entry 0, at 0x5: straddles 0x6, where padding ends", unexplained(base, work))

    def test_changed_instruction_byte(self):
        work = replace(ABSORBED, text=b"\x4e\x75" + bytes(10))
        self.assertIn("(.text): byte 0x0 differs", unexplained(PADDED, work))

    def test_absorbed_range_not_fewer_than_the_alignment(self):
        """The proof holds the range to padding's size, whatever found
        it."""
        proof = Proof(parse(written(PADDED)), parse(written(ABSORBED)), {RODATA: (Range(4, 2, 6),)}, ("base", "work"))
        with self.assertRaises(Unexplained) as raised:
            proof.run()
        self.assertIn("2 bytes at 0x4, absorbed by padding, are not fewer than its 2-byte alignment",
                      str(raised.exception))


if __name__ == "__main__":
    unittest.main()
