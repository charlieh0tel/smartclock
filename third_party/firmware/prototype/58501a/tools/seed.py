"""Makes the 58501A prototype's names file from the matches match.py
wrote and the rows written by hand.

    python3 -I third_party/firmware/prototype/58501a/tools/seed.py WORK

WORK holds match.py's BASE.json files.  Reads each production image's
names file, analysis/BASE/names.tsv, and writes, under
prototype/58501a/analysis/:

- names.tsv, SmartClockSetup.java's names= file;
- modules.tsv, each named function's module, its base's;
- matches.tsv, for each function of the image: its address, its name,
  the evidence, how many of the images give that name with that
  evidence, the similarity, the base the row is from and its address
  there;
- counts.txt, the evidence's counts.

The evidence is one of
  identical   the same bytes as a named routine
  relocated   the same but for addresses and calls out of it
  changed     image_diff's similarity at least THRESHOLD
  lead        at least LEAD: the name is a guess, so it is given
              without its prototype or convention
  hand        a row of hand.tsv, its note giving the reason; a none row
              there keeps any name off its address
  word, path  the image's own console word or SCPI path names it
  new         no name; an entry row
A routine under SMALLEST bytes is named only where every image names it so.
A name goes to one address and an address gets one name, the strongest
evidence first: then the number of images giving it, then the nearest
image (BASES' order).  A name at a word's or path's address is dropped
for the image's own.  A label's type is kept only where every reference
into it, in all the code matched, puts its fields where the base has
them; otherwise its note says how many do not.
"""

import collections
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[5]
FIRMWARE = ROOT / 'third_party/firmware'
ANALYSIS = FIRMWARE / 'prototype/58501a/analysis'
# nearest first, by the functions identical or relocated (compare.py)
BASES = ('z3801a-3543', 'z3805a-3543b', '58503a-3704', 'z3815a-4010', 'z3816a-4001', 'z3805a-1.01.03',
         '58503b-1.01.04', 'z3817a-3752')
THRESHOLD = 0.7
LEAD = 0.5
# the header whose types the export is given: a type not in it is dropped
FROZEN = FIRMWARE / 'prototype/frozen'
TYPES = FROZEN / 'rewritten/z3801a-3543/types/smartclock.h'
OWN_TYPES = FIRMWARE / 'prototype/58501a/rewritten/types/smartclock_58501a.h'
REGISTERS = [FROZEN / 'include' / name for name in ('mc68331.h', 'mc68681.h')]
# a routine of fewer bytes than this is too short for its bytes to tell
# it from another
SMALLEST = 12
STRENGTH = {'identical': 3, 'relocated': 3, 'changed': 2, 'lead': 1}
PROVENANCE = re.compile(r' ?\((?:from the|row added by hand)[^()]*(?:\([^()]*\)[^()]*)*\)')
SCALARS = {'char', 'uint8_t', 'int8_t', 'int16_t', 'uint16_t', 'int32_t', 'uint32_t', 'float', 'double', 'int', 'void'}
OWN_NAME = re.compile(r'diag_|scpi_(query|set)_[A-Z]|scpi_(query|set)_common_')
C_WORDS = {'const', 'unsigned', 'signed', 'struct', 'enum', 'union', 'volatile', 'void', 'char', 'short', 'int',
           'long', 'float', 'double', 'static', 'extern', 'va_list', 'size_t'}


def base_rows(base):
    """The base's names rows by address and kind."""
    rows = collections.defaultdict(list)
    for line in (FIRMWARE / 'analysis' / base / 'names.tsv').read_text().splitlines():
        if line and not line.startswith('#'):
            fields = (line.split('\t') + [''] * 7)[:7]
            if not fields[0].startswith('installer'):
                rows[int(fields[0], 16), fields[1]].append(fields)
    return rows


def included(path):
    """A header's text, each #include "PATH" replaced by that header's."""
    return re.sub(r'#include "([^"]+)"', lambda m: included(ROOT / m.group(1)
                  if (ROOT / m.group(1)).exists() else path.parent / m.group(1)), path.read_text())


def known_types():
    text = '\n'.join(included(path) for path in [TYPES, *REGISTERS, OWN_TYPES])
    return C_WORDS | set(re.findall(r'\b[a-z_]\w*\b', text))


def prototype_known(prototype, known):
    """Whether every type a prototype names is one the header has: the
    words of it but the function's and the parameters' names."""
    for part in re.split(r'[(),]', prototype.replace('...', '')):
        words = re.findall(r'[A-Za-z_]\w*', part)
        if len(words) > 1 and not all(word in known for word in words[:-1]):
            return False
        if len(words) == 1 and words[0] not in known and '*' in part:
            return False
    return True


def own_names():
    """The image's own names: the diagnostic words and the SCPI paths, by
    address, as SmartClockSetup.java spells them."""
    names = {}
    for line in (ANALYSIS / 'pforth.txt').read_text().splitlines():
        fields = line.split()
        if len(fields) == 3 and fields[0] == 'diagnostic':
            names.setdefault(int(fields[2], 16), ('diag_' + fields[1], 'word'))
    for line in (ANALYSIS / 'handlers.txt').read_text().splitlines():
        path, query, setter = line.split()
        spelled = path.lstrip(':*').replace(':', '_')
        spelled = 'common_' + spelled if path.startswith('*') else spelled
        for kind, address in (('query', query), ('set', setter)):
            if address != '-':
                names.setdefault(int(address, 16), ('scpi_%s_%s' % (kind, spelled), 'path'))
    return names


def hand_rows():
    rows = []
    path = ANALYSIS / 'hand.tsv'
    for line in path.read_text().splitlines() if path.exists() else []:
        if line and not line.startswith('#'):
            rows.append((line.split('\t') + [''] * 7)[:7])
    return rows


def main(argv):
    work = pathlib.Path(argv[0])
    reports = {base: json.loads((work / (base + '.json')).read_text()) for base in BASES}
    rows = {base: base_rows(base) for base in BASES}
    known, own, hand = known_types(), own_names(), hand_rows()
    hand_at = {int(f[0], 16) for f in hand if f[1] in ('function', 'label', 'entry', 'none')}
    hand_names = {f[2] for f in hand if f[1] in ('function', 'label')}
    hand = [f for f in hand if f[1] != 'none']

    # every (address, name) the matches give, with the bases that do
    candidates = collections.defaultdict(list)
    sizes, weak = {}, collections.defaultdict(list)
    for base, report in reports.items():
        for kind, address, name, module, size, status, method, other, other_size, similarity, _ in report['functions']:
            if other is None or kind != 'function' or status == 'missing' or name.startswith('FUN_'):
                continue
            evidence = status
            if status == 'changed':
                evidence = 'changed' if similarity >= THRESHOLD else 'lead' if similarity >= LEAD else None
            if evidence is None:
                weak[other].append((similarity, name, base, method))
                continue
            sizes[other] = other_size
            candidates[other, name].append((evidence, similarity if status == 'changed' else 1.0, base, address,
                                            module, method, size))

    def short(found):
        return max(c[6] for c in found) < SMALLEST

    # a routine too short to know by its bytes is named only where every
    # image puts the same name there
    for key in [k for k, found in candidates.items() if short(found) and len(found) < len(BASES)]:
        del candidates[key]

    def strength(key):
        found = candidates[key]
        best = max(STRENGTH[c[0]] for c in found)
        if best == 3 and short(found):
            best = 1.5
        return (best, sum(STRENGTH[c[0]] == max(STRENGTH[d[0]] for d in found) for c in found),
                max(c[1] for c in found), -min(BASES.index(c[2]) for c in found))

    chosen, taken = {}, set(hand_names)
    for key in sorted(candidates, key=lambda k: (strength(k), -k[0]), reverse=True):
        address, name = key
        if address in hand_at or address in chosen or name in taken:
            continue
        if address in own and own[address][0] != name:
            continue
        # a word's or handler's name belongs where the image's own tables
        # put it, not at code that matches part of another image's
        if OWN_NAME.match(name) and address not in own:
            continue
        chosen[address] = name
        taken.add(name)

    out, matches, modules, counts = [], [], [], collections.Counter()

    def note(text, tail):
        text = PROVENANCE.sub('', text).strip()
        return (text + ' ' if text else '') + '(' + tail + ')'

    for address, name in chosen.items():
        found = candidates[address, name]
        top = max(STRENGTH[c[0]] for c in found)
        best = [c for c in found if STRENGTH[c[0]] == top]
        evidence, similarity, base, there, module, method, _ = max(best, key=lambda c: (c[1], -BASES.index(c[2])))
        image = base
        tail = 'the %s\'s 0x%x: %s%s; %d image%s so' % (
            image, there, evidence, '' if top == 3 else ' %.3f, by %s' % (similarity, method), len(best),
            '' if len(best) == 1 else 's')
        source = rows[base].get((there, 'function'))
        fields = list(source[0]) if source else ['', 'function', name, 'image_diff', '', '', '']
        prototype, convention = fields[5], fields[6]
        if top == 1:
            tail += '; a guess'
            prototype = convention = ''
        elif prototype and not prototype_known(prototype, known):
            tail += '; its prototype names a type not the Z3801A\'s, left out'
            prototype = ''
        out.append((address, ['0x%x' % address, 'function', name, fields[3], note(fields[4], tail), prototype, convention]))
        matches.append((address, name, evidence, len(best), similarity, base, there))
        modules.append((address, name, module))
        counts[evidence] += 1
        if top == 3:
            for kind in ('local', 'call'):
                for (at, row_kind), found_rows in rows[base].items():
                    size = best[0][6]
                    if row_kind == kind and there <= at < there + size:
                        for row in found_rows:
                            if row[5] and not prototype_known(re.sub(r'@.*', '', row[5]) + ' x', known):
                                continue
                            out.append((address + at - there, ['0x%x' % (address + at - there)] + row[1:]))

    for address, (name, kind) in own.items():
        if address not in chosen and address not in hand_at:
            matches.append((address, name, kind, 0, 0, '', 0))
            counts[kind] += 1
    new = {}
    for base, report in reports.items():
        for address, size, summary in report['new']:
            new.setdefault(address, (size, summary, base))
    for address in weak:
        new.setdefault(address, (0, '', ''))
    for address, (size, summary, base) in sorted(new.items()):
        if address in chosen or address in own or address in hand_at:
            continue
        inside = [a for a in chosen if a < address < a + sizes.get(a, 0)]
        if inside:
            continue
        leads = '; '.join('%s\'s %s %.2f' % (b, n, s) for s, n, b, _ in sorted(weak[address], reverse=True)[:1])
        out.append((address, ['0x%x' % address, 'entry', '', 'image_diff',
                              '%d bytes%s' % (size, '; most like ' + leads if leads else '')]))
        matches.append((address, '', 'new', 0, 0, '', 0))
        counts['new'] += 1

    # the labels: the address most of the images agree on
    votes = collections.defaultdict(list)
    for base, report in reports.items():
        for address, name, type_name, other, how, agree, total in report['labels']:
            votes[name].append((other, base, address, type_name, how, agree, total))
    placed = {}
    for name, found in votes.items():
        by_address = collections.Counter(v[0] for v in found)
        other = max(by_address, key=lambda a: (by_address[a], -min(BASES.index(v[1]) for v in found if v[0] == a)))
        best = [v for v in found if v[0] == other]
        placed[name] = (other, best, len(found) - len(best))
    owner = {}
    for name, (other, best, _) in sorted(placed.items(), key=lambda kv: -len(kv[1][1])):
        if other in owner or other in chosen or other in hand_at or name in taken:
            continue
        owner[other] = name
        taken.add(name)
    for other, name in owner.items():
        _, best, disagree = placed[name]
        best.sort(key=lambda v: BASES.index(v[1]))
        _, base, address, type_name, how, agree, total = best[0]
        type_name = next((v[3] for v in best if prototype_known(v[3] + ' x', known)), '')
        tail = 'the %s\'s 0x%x: %s; %d image%s so' % (base, address, how, len(best), '' if len(best) == 1 else 's')
        if disagree:
            tail += ', %d not' % disagree
        misplaced = sum(v[6] - v[5] for v in best)
        if misplaced and type_name and not how.startswith('ram same') and re.sub(r'\W.*', '', type_name) not in SCALARS:
            tail += '; %d of %d references put its fields elsewhere, so its type, %s, is left out' % (
                misplaced, sum(v[6] for v in best), type_name)
            type_name = ''
            counts['label, type left out'] += 1
        source = rows[base].get((address, 'label'))
        fields = source[0] if source else ['', '', '', 'image_diff', '', '', '']
        out.append((other, ['0x%x' % other, 'label', name, fields[3], note(fields[4], tail), type_name]))
        counts['label'] += 1

    out += [(int(fields[0], 16), fields) for fields in hand]
    counts['hand'] = len(hand)
    for fields in hand:
        if fields[1] == 'function':
            matches.append((int(fields[0], 16), fields[2], 'hand', 0, 0, '', 0))
    header = ('# Names for the 58501A prototype\'s image, for SmartClockSetup.java, made by\n'
              '# prototype/58501a/tools/seed.py from the production images\' names files\n'
              '# and hand.tsv: do not edit.  A note\'s last parenthesis gives the routine or\n'
              '# table a row is from and the evidence, which seed.py\'s header sets out;\n'
              '# any other address in a note is the image\'s it is from.\n')
    order = {'function': 0, 'label': 0, 'entry': 1, 'local': 2, 'call': 2}
    body = [('\t'.join(fields).rstrip('\t')) for _, fields in sorted(out, key=lambda r: (r[0], order[r[1][1]], r[1][2]))]
    (ANALYSIS / 'names.tsv').write_text(header + '\n'.join(body) + '\n')
    hand_modules = {}
    path = ANALYSIS / 'hand-modules.tsv'
    for line in path.read_text().splitlines() if path.exists() else []:
        if line and not line.startswith('#'):
            fields = line.split('\t')
            hand_modules[int(fields[0], 16)] = fields[1:3]
    modules = {a: (n, m) for a, n, m in modules} | {a: tuple(v) for a, v in hand_modules.items()}
    (ANALYSIS / 'modules.tsv').write_text(
        '# Each named function\'s module, its base\'s (seed.py) or hand-modules.tsv\'s: address, name, module\n'
        + ''.join('0x%x\t%s\t%s\n' % (a, n, m) for a, (n, m) in sorted(modules.items())))
    (ANALYSIS / 'matches.tsv').write_text(
        '# seed.py\'s header gives the columns and the evidence\n'
        'address\tname\tevidence\timages\tsimilarity\tbase\tbase_address\n'
        + ''.join('0x%x\t%s\t%s\t%s\t%s\t%s\t%s\n' % (a, n, e, k or '', '%.3f' % s if s else '', b, '0x%x' % t if t else '')
                  for a, n, e, k, s, b, t in sorted(matches)))
    (ANALYSIS / 'counts.txt').write_text(''.join('%s\t%d\n' % kv for kv in sorted(counts.items())))
    print((ANALYSIS / 'counts.txt').read_text(), end='')


if __name__ == '__main__':
    main(sys.argv[1:])
