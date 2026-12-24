# /// script
# requires-python = ">=3.12"
# dependencies = ["mc683xx==0.9.4"]
# ///
"""Runs the routines of rewritten/'s module files, as m68k gcc compiles them,
beside the image's own on mc683xx's CPU32, from the same random states.

    uv run -q check_modules.py [--cases N] [--only NAME ...]

What the modules take from the firmware is found by name in
analysis/names.tsv: globals are the image's addresses, and so are the
routines of NATIVE, which run on both sides, and the compiler's calls for
floating arithmetic, which GLUE hands to the image's library.  Every other
routine called is a stub (module_cases.STUBS): it records its arguments, and
returns and writes what the case's random generator gives, the same on both
sides.  The two must return the same, call the same with the same arguments
in the same order, with the same RAM and device registers at each call, and
leave those the same.  A record on the caller's stack is compared by what it
holds, a pointer there that the stub only writes through by its being there.
Over its
cases each routine must reach every one of its instructions in the image but
module_cases.NOT_REACHED's.  Prints a line a routine; exits nonzero if any
fails.  Needs m68k-linux-gnu gcc and binutils.
"""

import argparse
import itertools
import pathlib
import random
import re
import struct
import subprocess
import sys
import tempfile

import mc683xx

import build
import check_rewritten as base
import module_cases as cases

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from records import Record, UNSET, UNSET_AGAIN, differing  # noqa: E402

NAMES = HERE / 'analysis/names.tsv'
CFLAGS = [*base.CFLAGS, '-fno-inline-functions', '-fno-inline-small-functions', '-fno-ipa-modref',
          '-fno-ipa-pure-const', '-fno-ipa-reference']
C_AT, C_SIZE, STUBS_AT = 0x200000, 0x20000, 0x21f000
RAM, RAM_SIZE = 0x100000, 0x10000
# the part of the RAM drawn and compared: the state, below the console's
STATE, STATE_SIZE = 0x100000, 0x3200
STACK = RAM + RAM_SIZE - 0x100
STACK_LOW = STACK - 0x2000
RTS = int.from_bytes(base.RTS, 'big')
RETURN = base.RETURN
LIMIT = 200000
# the compiler's calls for floating arithmetic, by the image's routine and
# where that takes its operands: s a float or a long in D0 then D1, d a
# double in D0:D1 then A0:A1, and D one in A0:A1 then D0:D1
GLUE = {
    '__addsf3': ('float_add', 's'), '__subsf3': ('float_subtract', 's'), '__mulsf3': ('float_multiply', 's'),
    '__divsf3': ('float_divide', 's'), '__adddf3': ('double_add', 'd'), '__muldf3': ('double_multiply', 'd'),
    '__divdf3': ('double_divide', 'd'), '__subdf3': ('double_subtract_reversed', 'D'),
    '__extendsfdf2': ('float_to_double', 's'), '__truncdfsf2': ('double_to_float', 'd'),
    '__floatsisf': ('integer_to_float', 's'), '__floatunsisf': ('unsigned_to_float', 's'),
    '__fixsfsi': ('float_to_integer', 's'), '__fixunssfsi': ('float_to_unsigned', 's'),
    '__floatsidf': ('integer_to_double', 's'), '__floatunsidf': ('unsigned_to_double', 's'),
    '__fixdfsi': ('double_to_integer', 'd'), '__fixunsdfsi': ('double_to_unsigned', 'd'),
    **{'__%ssf2' % c: ('float_compare', 's') for c in ('eq', 'ne', 'lt', 'le', 'gt', 'ge')},
    **{'__%sdf2' % c: ('double_compare', 'D') for c in ('eq', 'ne', 'lt', 'le', 'gt', 'ge')},
}
LOADS = {'s': 'move.l 4(%sp),%d0\nmove.l 8(%sp),%d1', 'd': 'movem.l 4(%sp),%d0-%d1/%a0-%a1',
         'D': 'movem.l 12(%sp),%d0-%d1\nmovem.l 4(%sp),%a0-%a1'}
CONVERSION = re.compile(r'%[-+0-9.]*([a-zA-Z])')


def names():
    """The image's functions and labels, by name."""
    found = {'gpt_portgp': 0xfff907}
    for line in NAMES.read_text().splitlines():
        cells = line.split('\t')
        if not line.startswith('#') and cells[1] in ('function', 'label') and '::' not in cells[0]:
            found.setdefault(cells[2], int(cells[0], 16))
    return found


def run(*words):
    return subprocess.run([str(w) for w in words], check=True, capture_output=True, text=True).stdout


def compile_c(folder, known):
    """The modules linked at C_AT: their bytes and their functions'
    addresses, and a stub's slot for each routine they call in the image."""
    build.types(folder / 'tree')
    header = (folder / 'tree' / build.TYPES).parent
    objects = []
    for source in cases.SOURCES:
        objects.append(folder / (source + '.o'))
        subprocess.run([base.PREFIX + 'gcc', *CFLAGS, '-I', header, '-c', HERE / 'rewritten' / source, '-o',
                        objects[-1]], check=True)
    glue = folder / 'glue.s'
    glue.write_text(''.join('.globl %s\n%s:\n%s\njmp 0x%x\n' % (name, name, LOADS[how], known[routine])
                            for name, (routine, how) in GLUE.items()))
    symbols = [line.split() for line in run(base.PREFIX + 'nm', *objects).splitlines()]
    defined = {cells[2] for cells in symbols if len(cells) == 3 and cells[1] == 'T'}
    undefined = {cells[1] for cells in symbols if len(cells) == 2 and cells[0] == 'U'}
    wanted = sorted((undefined | set(cases.CALLBACKS)) - defined - set(GLUE))
    slots = {name: STUBS_AT + 4 * n for n, name in enumerate(n for n in wanted if n in cases.STUBS)}
    missing = [n for n in wanted if n not in known or (known[n] < 0x80000 and n not in cases.STUBS
                                                       and n not in cases.NATIVE and n not in cases.TABLES)]
    if missing:
        sys.exit('check_modules.py: neither stubs nor in the image: ' + ' '.join(missing))
    elf, raw = folder / 'c.elf', folder / 'c.bin'
    subprocess.run([base.PREFIX + 'gcc', '-mcpu=cpu32', '-nostdlib', '-static', '-Wl,-Ttext=0x%x' % C_AT, '-Wl,-e0',
                    '-Wl,--build-id=none', *('-Wl,--defsym=%s=0x%x' % (n, slots.get(n, known[n])) for n in wanted),
                    *objects, glue, '-o', elf], check=True)
    subprocess.run([base.PREFIX + 'objcopy', '-O', 'binary', '-j', '.text', '-j', '.rodata*', elf, raw], check=True)
    linked = {f[2]: int(f[0], 16) for f in map(str.split, run(base.PREFIX + 'nm', elf).splitlines()) if len(f) == 3}
    return raw.read_bytes(), {n: linked[n] for n in defined}, slots


class Side:
    """The image's copy of the routines or gcc's, with a stub at the address
    of each routine of cases.STUBS it calls."""

    def __init__(self, machine, addresses, stubs, is_c):
        self.machine, self.addresses, self.is_c = machine, addresses, is_c
        self.stubs = stubs
        self.kept = {a: machine.peek_bytes(a, 2) for a in stubs.values()}
        self.calls, self.active, self.testing = [], False, None
        for name, address in stubs.items():
            machine.add_code_hook(self.stub(name), begin=address, end=address + 1)
        machine.add_code_hook(self.returning, begin=0, end=C_AT + C_SIZE - 1, opcode=(0xffff, RTS))

    def returning(self, _):
        """Leaves nothing of a routine's frame for the next to find."""
        if self.active:
            self.machine.poke_bytes(STACK_LOW, bytes([self.unset]) * (self.machine.read_register('A7') - STACK_LOW))

    def record(self, at, size):
        return Record(self.machine.peek_bytes(at, size), {})

    def word(self, at, size):
        return int.from_bytes(self.machine.peek_bytes(at, size), 'big')

    def text(self, at):
        return self.machine.peek_bytes(at, 160).split(b'\0', 1)[0].decode('latin1')

    def arguments(self, kinds):
        at, values, pointers = self.machine.read_register('A7') + 4, [], []
        kinds = list(kinds)
        while kinds:
            kind = kinds.pop(0)
            if kind == 'v':
                kinds = [k for c in CONVERSION.findall(values[-1])
                         for k in ('ll' if c in 'feg' else 's' if c == 's' else 'l')]
                continue
            size = {'b': 1, 'w': 2}.get(kind, 4)
            value = self.word(at + (4 - size if self.is_c else 0), size)
            at += 4 if self.is_c or size == 4 else 2
            if kind == 'o':
                pointers.append(value)
            elif kind == 'a':
                values.append(self.record(value, 16))
            elif kind == 'm':
                values.append(self.record(value, 24))
            else:
                values.append(self.text(value) if kind == 's' else value)
        return values, pointers

    def stub(self, name):
        kinds, result, effect = cases.STUBS[name]

        def called(_):
            if not self.active or name == self.testing:
                return
            values, pointers = self.arguments(kinds)
            written = ['stack' if at >= STACK_LOW else at for at in pointers]
            self.calls.append((name, *values, *written, *self.memory()))
            value = result(self.generator) if callable(result) else self.generator.choice(result)
            if effect:
                replaced = effect(self.generator, self.machine, pointers, values)
                value = value if replaced is None else replaced
            for register in ('D1', 'A0', 'A1'):
                self.machine.write_register(register, 0xdeadbeef)
            self.machine.write_register('D0', value & 0xffffffff)
            if self.is_c:
                # where m68k gcc takes a pointer result
                self.machine.write_register('A0', value & 0xffffffff)
            if name == cases.LAST_CALL and sum(c[0] == name for c in self.calls) == cases.LAST_COUNT:
                self.machine.poke_bytes(self.machine.read_register('A7'), struct.pack('>I', RETURN))
        return called

    def memory(self):
        """The RAM and the devices of the case's state, as they are."""
        return [self.machine.peek_bytes(a, len(c)) for a, c in self.state.items()]

    def slot(self, kind, value):
        value = self.stubs.get(value, value)
        size = {'b': 1, 'w': 2}.get(kind, 4)
        if self.is_c or size == 4:
            return struct.pack('>I', value & 0xffffffff)
        return struct.pack('>H', value) if size == 2 else bytes([value & 0xff, 0xa5])

    def run(self, name, arguments, state, seed, unset=UNSET):
        kinds, result, _ = cases.STUBS[name]
        self.calls, self.active, self.testing = [], True, name
        self.state, self.unset = state, unset
        self.machine.poke_bytes(STACK_LOW, bytes([unset]) * (STACK - STACK_LOW))
        self.generator = random.Random(seed)
        for stub, address in self.stubs.items():
            self.machine.poke_bytes(address, self.kept[address] if stub == name else base.RTS)
        for address, contents in state.items():
            self.machine.poke_bytes(address, contents)
        sp = STACK - 0x40
        frame = struct.pack('>I', RETURN) + b''.join(map(self.slot, kinds, arguments))
        self.machine.poke_bytes(sp, frame)
        self.machine.write_register('A7', sp)
        end = self.machine.run_limited(begin=self.addresses[name], reach=RETURN, instructions=LIMIT)
        self.active = False
        if self.machine.read_register('PC') != RETURN:
            raise RuntimeError('%s: %s after %s' % (name, end, self.calls[-3:]))
        returned = self.machine.read_register('D0') & cases.RESULT_MASKS.get(name, 0xff)
        for at in cases.TEXT_POINTERS.get(name, ()):
            self.calls.append(('text', self.text(self.word(at, 4))))
            self.machine.poke_bytes(at, bytes(4))
        return returned, self.calls, {a: self.machine.peek_bytes(a, len(c)) for a, c in state.items()}


def call_difference(call, again, ours):
    """What differs in a call, or None: again is the image's, the stack
    filled otherwise."""
    if not call or not ours or len(call) != len(ours) or not again or len(again) != len(call):
        return 'image %s, the C %s' % (call and call[0], ours and ours[0])
    for n, (a, b, c) in enumerate(zip(call, again, ours)):
        if a == c or isinstance(a, Record) and isinstance(c, Record) and differing(a, b, c) is None:
            continue
        if isinstance(a, bytes):
            at = next(i for i, (x, y) in enumerate(zip(a, c)) if x != y)
            return '%s: the state by then, +0x%x: 0x%x, the C\'s 0x%x' % (call[0], at, a[at], c[at])
        return '%s: %s, the C %s' % (call[0], a, c)
    return None


def difference(ours, theirs, again):
    """The first of a case's results, calls or state that differs; again
    gives the image's calls, the stack filled otherwise."""
    if theirs[0] != ours[0]:
        return 'returns 0x%x, the C 0x%x' % (theirs[0], ours[0])
    if theirs[1] != ours[1]:
        for n, sides in enumerate(itertools.zip_longest(theirs[1], again(), ours[1])):
            found = call_difference(*sides) if sides[0] != sides[2] else None
            if found:
                return 'call %d: %s' % (n, found)
    for address, contents in theirs[2].items():
        for n, (a, b) in enumerate(zip(contents, ours[2][address])):
            if a != b:
                return 'the byte at 0x%x is 0x%x, the C\'s 0x%x' % (address + n, a, b)
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--cases', type=int, default=1500)
    parser.add_argument('--only', nargs='+')
    arguments = parser.parse_args()
    known = names()
    image = base.IMAGE.read_bytes()
    machine = mc683xx.Machine()
    machine.map(0, base.ROM_SIZE, contents=image)
    machine.map(RAM, RAM_SIZE)
    machine.map(base.DEVICES, base.DEVICES_SIZE)
    machine.map(C_AT, C_SIZE)
    machine.map(RETURN, 0x1000)
    with tempfile.TemporaryDirectory() as folder:
        code, functions, slots = compile_c(pathlib.Path(folder), known)
    machine.poke_bytes(C_AT, code)
    machine.set_stop_on_fault(True)
    theirs = Side(machine, known, {n: known[n] for n in cases.STUBS}, False)
    ours = Side(machine, functions, {**slots, **{n: a for n, a in functions.items() if n in cases.STUBS}}, True)
    failed = False
    starts = sorted(known.values())
    for name in arguments.only or functions:
        start = known[name]
        end = cases.ENDS.get(name) or next(a for a in starts if a > start)
        wanted = cases.code(base, start, end) - cases.NOT_REACHED
        reached, differs = set(), None
        hook = machine.add_code_hook(lambda i, seen=reached: seen.add(i.pc), begin=start, end=end)
        generator = random.Random('z3809a ' + name)
        for case in range(arguments.cases):
            state = cases.draw(generator, known)
            given = cases.GIVEN.get(name) or [cases.ARGUMENTS[kind] for kind in cases.STUBS[name][0]]
            values = [draw(generator) for draw in given]
            seed = generator.random()
            differs = difference(ours.run(name, values, state, seed), theirs.run(name, values, state, seed),
                                 lambda: theirs.run(name, values, state, seed, UNSET_AGAIN)[1])
            if differs:
                differs = 'case %d, %s: %s' % (case, values, differs)
                break
        machine.remove_hook(hook)
        missed = sorted(wanted - reached)
        failed |= bool(differs or missed)
        print('%s 0x%x %s' % (name, start, 'DIFFERS, ' + differs if differs else
                              'agrees, %d cases, %d of %d instructions' % (
                                  arguments.cases, len(wanted) - len(missed), len(wanted))
                              + (', not reached: ' + ' '.join(map(hex, missed[:12])) if missed else '')), flush=True)
    sys.exit(failed)


if __name__ == '__main__':
    main()
