# /// script
# requires-python = ">=3.12"
# dependencies = ["mc683xx==0.9.1"]
# ///
"""Confirms the decompiled C's bindings by running them: each function
the hand-written bindings/ headers define under the name and prototype
of a routine that takes its arguments in registers, which binds them to
the routine's registers and makes the jsr in one asm statement
(docs/firmware/rewrite.md, "Hand-written C", register-bound calls), is
called in the rebuilt image through a check function gcc compiles in
its own convention, its arguments in 4-byte stack slots, and the
routine itself is called with the same arguments in the registers the
.conventions.jsonl sidecar names.  The two must give the same result,
leave RAM the same and make the same kernel calls and device writes
(harness.py), and the check function must keep the registers gcc's
callee saves and the LIVE values it holds across the binding: gcc keeps
them in every register the binding's statement does not name as
changed, its callee-saved ones among them, so that a register the
routine changes and the statement leaves out of its outputs and
clobbers loses one, or one the check function does not save.  A routine
that returns in the condition codes or in registers beside its result's
has no binding of this kind: the hand-written C calls it in an asm
statement of its own, and the function check runs those callers.

    DECOMPILED_CFLAGS='...' uv run tools/firmware/bridge_check.py \\
        third_party/firmware/decompiled/z3805a-3543b/z3805a-3543b.c \\
        third_party/firmware/images/z3805a-3543b.bin

A routine that reaches beyond what the harness maps, calls a kernel
service the harness does not model, or traps, the same way both times
is skipped.  The installer's run on a machine of their own, whose RAM is
the installer as the boot code unpacks it (harness.installer_profile),
and are counted apart.  make check-decompiled runs it with its flags.
Exits nonzero if any binding disagrees with its routine.
"""

import json
import os
import re
import shlex
import struct
import sys
import tempfile
from dataclasses import dataclass

from harness import (
    CALLEE_SAVED,
    CASES,
    SKIPPED,
    QSPI_LEVEL,
    QSPI_VECTOR,
    REGISTERS,
    SPSR,
    STARTING,
    SUPERVISOR,
    UNMASKED,
    Interrupt,
    Machine,
    Run,
    Types,
    arguments,
    effects_differences,
    fresh_ram,
    gcc_slots,
    image_name,
    image_profiles,
    overlay,
    ram_differences,
    rebuilt_machine,
    report,
    reset,
    snapshot,
    stopped_outcome,
)
from rebuild_link import link, symbols

# The sidecar's convention of a routine a trap or interrupt enters.
EXCEPTION = "exception"
# The C's include of a bindings header, its path from the C's folder.
BINDINGS_INCLUDE = re.compile(r'^#include "([^"]*/bindings/\w+\.h)"$', re.M)
# A binding's definition: its result type, name and parameters.
BINDING = re.compile(r"static inline\s+([^;{}()]*?)\b(\w+)\s*\(([^()]*)\)\s*\{")
# The values a check function holds across its binding: as many as gcc
# has registers to keep them in, D0 to D7 and A0 to A5, so that it uses
# every one the binding's statement leaves it.
LIVE = 14
# The check functions' names, their binding's after it, the array they
# load their live values from and the one they store them to, zeroed
# before each call, so that a store gcc makes through a register the
# routine changed and the statement does not name, its own pointer to
# the arrays, is lost too: gcc may keep every live value in its frame,
# a register the routine changes then holding only that pointer.
CHECK_PREFIX = "binding_check_"
LIVE_ARRAY = "binding_check_live"
KEPT_ARRAY = "binding_check_kept"
# The live values a call starts with: distinct, and no address mapped
# memory lies at.
LIVE_VALUE = 0x6C000000
LIVE_STRIDE = 0x01010101
LONG = struct.Struct(">I")


@dataclass(frozen=True)
class Given:
    """A binding's case beside the generated ones, where those never
    reach its routine's path: its arguments, made for the machine, the
    interrupts it takes (harness.Interrupt, its watch an address) and
    the status register it starts with.  A given case must run: one that
    stops, skipped, fails."""

    values: object
    interrupts: tuple[Interrupt, ...] = ()
    status: int = SUPERVISOR


# qspi_transfer_raw's transfers, which the generated cases never
# complete, their devices unsupported or no interrupt ending the wait:
# devices 2 and 7, which select their own number, and the FPGA's
# readback, 12, whose count it makes 1 (0x20a76); D0 the device, A1 two
# pointers, to the words to send and to where the received ones go, and
# D2 the count.  The QSPI's end of queue is taken after qspi_start's
# first read of qspi.running (0x20866), whose handler clears it and,
# having copied the received words, qspi.copy_pending, which
# qspi_transfer_raw waits on (0x20aa6).  qspi.running by image: the
# Z3805A 3543B's, and the 58503A 3704's and the Z3815A 4010's, which
# each one's qspi_start clears and reads (0x1f624, 0x1f664; 0x30fb4,
# 0x30ff4), the Z3801A 3543's, the Z3805A's 0x184 lower, and the Z3817A
# 3752's and the Z3816A 4001's, which each one's qspi_start clears and
# reads (0x2f8f2, 0x2f932; 0x2f8c6, 0x2f906).
QSPI_RUNNING = {"z3805a-3543b": 0x1032F3, "58503a-3704": 0x1034C3, "z3815a-4010": 0x103E69, "z3801a-3543": 0x10316F,
                "z3817a-3752": 0x1039B5, "z3816a-4001": 0x103855}
# The 58503B 1.01.04's, which its qspi_start clears and reads (0x2eeb6,
# 0x2eef6).
QSPI_RUNNING["58503b-1.01.04"] = 0x103F51
# The Z3805A 1.01.03's, which its qspi_start clears and reads (0x20952,
# 0x20992).
QSPI_RUNNING["z3805a-1.01.03"] = 0x1042B9
QSPI_WORDS = struct.pack(">3H", 0x123, 0x456, 0x789)
QSPI_COUNT = 3
QSPI_RAW_DEVICES = (2, 7, 12)


def qspi_raw_values(device: int):
    def values(m: Machine) -> list[bytes]:
        buffers = m.buffer(LONG.pack(m.buffer(QSPI_WORDS)) + LONG.pack(m.buffer()))
        return [bytes([device]), LONG.pack(buffers), struct.pack(">h", QSPI_COUNT)]

    return values


def given_cases(image: str) -> dict[str, list[Given]]:
    """The bindings' given cases for an image, by binding."""
    return {
        "qspi_transfer_raw": [
            Given(
                qspi_raw_values(device),
                (Interrupt(QSPI_VECTOR, QSPI_LEVEL, QSPI_RUNNING[image], 1, ready=(SPSR,)),),
                UNMASKED,
            )
            for device in QSPI_RAW_DEVICES
        ],
    }


@dataclass
class Binding:
    """A bound routine: its binding's parameter and result types and its
    sidecar convention's registers for each."""

    name: str
    result: str
    parameters: list[str]
    registers: list[str]
    result_register: str | None


def declared_bindings(c_path: str, c: str) -> dict[str, tuple[str, list[str]]]:
    """The bindings the C's bindings headers define, by name: their
    result type and parameter types."""
    found = {}
    folder = os.path.dirname(os.path.abspath(c_path))
    for header in BINDINGS_INCLUDE.findall(c):
        text = open(os.path.join(folder, header)).read()
        for result, name, parameters in BINDING.findall(text):
            parameters = " ".join(parameters.split())
            types = (
                []
                if parameters in ("", "void")
                else [re.sub(r"\w+$", "", p.strip()).strip() for p in parameters.split(",")]
            )
            found[name] = (" ".join(result.split()), types)
    return found


def bindings(declared: dict, conventions: dict, image: str | None) -> list[Binding]:
    """Every binding of a routine of an image, the primary's or an
    overlay's, not an exception handler, whose sidecar gives a register
    for each argument and its result."""
    found = []
    for name, (result, types) in declared.items():
        convention = conventions.get(name)
        if convention is None or overlay(convention) != image or convention["convention"] == EXCEPTION:
            continue
        items = convention.get("in") or []
        outs = convention.get("out") or []
        if len(items) != len(types):
            continue
        found.append(Binding(name, result, types, [i["register"] for i in items], outs[0]["register"] if outs else None))
    return found


def check_functions(declared: dict) -> str:
    """C for each binding's check function: it loads LIVE values, calls
    the binding with its own arguments and stores the values to the
    kept array."""
    lines = [f"volatile uint32_t {LIVE_ARRAY}[{LIVE}];", f"volatile uint32_t {KEPT_ARRAY}[{LIVE}];"]
    for name, (result, types) in declared.items():
        parameters = ", ".join(f"{kind} p{i}" for i, kind in enumerate(types)) or "void"
        passed = ", ".join(f"p{i}" for i in range(len(types)))
        lines.append(f"{result} {CHECK_PREFIX}{name}({parameters}) {{")
        lines += [f"  const uint32_t live{i} = {LIVE_ARRAY}[{i}];" for i in range(LIVE)]
        call = f"{name}({passed})"
        lines.append(f"  {call};" if result == "void" else f"  const {result} result = {call};")
        lines += [f"  {KEPT_ARRAY}[{i}] = live{i};" for i in range(LIVE)]
        if result != "void":
            lines.append("  return result;")
        lines.append("}")
    return "\n" + "\n".join(lines) + "\n"


def gcc_result(binding: Binding, types: Types) -> tuple[str, int]:
    """Where gcc takes the result, and the bits of it compared: a char's
    or short's alone, which gcc's callee leaves unextended and its
    caller extends."""
    size = types.size(binding.result)
    if size == 8:
        return "D0:D1", (1 << 64) - 1
    if size < 4:
        return "D0", (1 << (8 * size)) - 1
    return ("A0" if types.is_pointer(binding.result) else "D0"), 0xFFFFFFFF


def load_registers(m: Machine, registers: list[str], values: list[bytes]) -> None:
    for register, value in zip(registers, values):
        if len(value) < 4:
            # a char or short reaches its register extended, as the
            # original's callers load it with moveq
            value = int.from_bytes(value, "big", signed=True).to_bytes(4, "big", signed=True)
        for part, word in zip(register.split(":"), struct.unpack(f">{len(value) // 4}I", value)):
            m.machine.write_register(part, word)


def live_values() -> list[int]:
    return [LIVE_VALUE + LIVE_STRIDE * i for i in range(LIVE)]


def check(
    m: Machine,
    types: Types,
    binding: Binding,
    function: int,
    address: int,
    live: int,
    kept_at: int,
    given: list[Given],
):
    """Yields (description, outcome) for each case, the generated ones,
    then the binding's given_cases: outcome empty if the binding agrees
    with its routine, else each thing that differs."""
    for case in range(CASES + len(given)):
        extra = given[case - CASES] if case >= CASES else None
        description = f"case {case}" if extra is None else f"given case {case - CASES}"
        fresh_ram(m, case if extra is None else 0)
        values = arguments(m, types, binding.parameters, case) if extra is None else extra.values(m)
        memory = snapshot(m)
        if extra is not None:
            m.interrupts = [(interrupt, interrupt.watch) for interrupt in extra.interrupts]
            m.starting_status = extra.status

        try:
            reset(m, memory)
            load_registers(m, binding.registers, values)
            direct = Run(m, address)
            reset(m, memory)
            m.machine.poke_bytes(live, b"".join(LONG.pack(v) for v in live_values()))
            m.machine.poke_bytes(kept_at, bytes(LONG.size * LIVE))
            bound = Run(m, function, gcc_slots(values))
        finally:
            m.interrupts = []
            m.starting_status = SUPERVISOR
        kept = [LONG.unpack(m.machine.peek_bytes(kept_at + LONG.size * i, LONG.size))[0] for i in range(LIVE)]

        stopped = stopped_outcome(direct, bound, ("direct", "bound"))
        if stopped and extra is not None and stopped.startswith(SKIPPED):
            stopped = f"a given case not run: {stopped.removeprefix(SKIPPED)}"
        if stopped:
            yield description, (stopped,)
            continue
        differences = []
        returned = direct.ended is None
        if returned and binding.result != "void" and binding.result_register:
            register, bits = gcc_result(binding, types)
            wanted = direct.value(binding.result_register) & bits
            got = bound.value(register) & bits
            if got != wanted:
                differences.append(f"result {got:x} in {register}, routine's {wanted:x}")
        not_kept = [r for r in REGISTERS if returned and r in CALLEE_SAVED and bound.registers[r] != STARTING[r]]
        if not_kept:
            differences.append(f"not kept: {', '.join(not_kept)}")
        lost = [f"{i}: {got:x}" for i, (got, wanted) in enumerate(zip(kept, live_values())) if returned and got != wanted]
        if lost:
            differences.append(f"live values lost: {', '.join(lost)}")
        differences += ram_differences(m, direct, bound)
        differences += effects_differences(direct, bound, ("direct", "bound"))
        yield description, tuple(differences)


def main() -> int:
    if len(sys.argv) != 3 or "DECOMPILED_CFLAGS" not in os.environ:
        print(__doc__.strip(), file=sys.stderr)
        return 2
    c_path, image_path = sys.argv[1], sys.argv[2]
    c = open(c_path).read()
    conventions = {}
    for line in open(c_path.removesuffix(".c") + ".conventions.jsonl"):
        function = json.loads(line)
        conventions[function["name"]] = function
    declared = {name: kinds for name, kinds in declared_bindings(c_path, c).items() if name in conventions}
    with tempfile.TemporaryDirectory() as work:
        elf = work + "/rebuilt.elf"
        linked = link(c_path, shlex.split(os.environ["DECOMPILED_CFLAGS"]), work, elf, check_functions(declared))
        linked_symbols = symbols(elf)
    image = open(image_path, "rb").read()
    types = Types(c)
    run, failed = 0, 0
    given = given_cases(image_name(image_path))
    for profile in image_profiles(image_path, image):
        machine = rebuilt_machine(image, linked, linked_symbols, profile)
        counts = {"agreeing": 0, "skipped": 0, "failed": 0}
        runnable = bindings(declared, conventions, profile.overlay)
        for binding in runnable:
            outcomes = check(
                machine,
                types,
                binding,
                linked_symbols[CHECK_PREFIX + binding.name],
                linked_symbols[binding.name],
                linked_symbols[LIVE_ARRAY],
                linked_symbols[KEPT_ARRAY],
                given.get(binding.name, []),
            )
            counts[report(binding.name, list(outcomes))] += 1
        label = f"{profile.overlay} " if profile.overlay else ""
        print(
            f"{label}bindings agreeing: {counts['agreeing']}, skipped: {counts['skipped']}, failed: {counts['failed']}"
        )
        run += len(runnable)
        failed += counts["failed"]
    print(f"bindings not run: {len(declared) - run} (an exception handler's, or no register in the sidecar)")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
