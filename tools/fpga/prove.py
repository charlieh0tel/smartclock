#!/usr/bin/env python3
"""Prove a top of behavioral/interval_counter.v equal to a decoded design.

    python3 -I tools/fpga/prove.py z3805a_counter target/fpga/z3805a.v target/fpga/xc3000.v
    python3 -I tools/fpga/prove.py --self-test z3805a_counter target/fpga/z3805a.v target/fpga/xc3000.v

behavioral/mapping.v pairs the two designs' pins and flip-flops, and
Yosys's SAT solver shows by temporal induction that each pair is equal.

Time is a row of moments.  From one to the next any pins may change, the
clock and the GPS 1 PPS among them, in any combination, and every net
then settles.  Yosys's clk2fflogic makes each flip-flop of both designs a
function of that, whatever net clocks it: if its clock net rose (or fell,
for a falling one) it takes what its data was the moment before, unless
its reset is on now or was then.  So a ripple of clocks settles within a
moment.  What that leaves out: docs/firmware/fpga-toolchain.md, "The
behavioral source".

Against a proof that holds of too little, this also fails unless:
- the two designs have the same pins, in the same directions, with the
  same pull-ups and slew rates;
- every flip-flop has a direct reset, to the value it is configured to,
  so that the first moment, RESET Low, is configuration too;
- no input is left unknown, no net has two drivers and none loops;
- an assertion that is always in force compares each pin and flip-flop of
  HP's design with something of the source, and each flip-flop of the
  source with something of HP's.  A flip-flop of HP's that mapping.v
  leaves out is let be anything, so the proof holds only if nothing
  depends on it.

--self-test makes each of a list of concrete changes, to the source, to
HP's design, and to mapping.v, and fails unless each is refused as the
list says: by a counterexample, by the induction or by one of the checks
above.  One alone must be proved: with HP's one pulse that is assumed
away left out of the source, nothing need be assumed.
"""
import argparse
import concurrent.futures
import json
import os
import pathlib
import re
import subprocess
import sys

BEHAVIORAL = pathlib.Path(__file__).resolve().parent / "behavioral"
# The moments the induction assumes before the one it shows, at most.
MOST_STEPS = 2
MOST_SECONDS = 600
# The nets of the source mapping.v reads besides its flip-flops.
WIRES = ("started", "restart", "tap_rises")
FLIP_FLOPS = ("$adff", "$adffe")
HP_FLIP_FLOP = re.compile(r"[A-Z]{2}_Q[XY]")

# What comes of an attempt.
PROVED = "proved"
COUNTEREXAMPLE = "a counterexample from RESET"
NO_INDUCTION = "no induction"


class Refused(Exception):
    """What was given is not two designs the proof can compare."""


def yosys(script, log):
    result = subprocess.run(["yosys", "-p", script], capture_output=True, text=True)
    log.write_text(result.stdout + result.stderr)
    return result


IO_BLOCK = re.compile(r"    xc3000_iob #\((.*?)\) \w+ \((.*?)\);", re.DOTALL)


def split_pads(text):
    """The Verilog with each pin that is read and always driven as two
    ports, NAME what comes in and NAME_out what the design drives.  Once
    flattened such a pin is one net with whatever drives it, and a design
    that reads its own flip-flop looks like one that reads the pad, which
    a load may hold at another level; so this is done to the text."""
    for name in sorted(set(re.findall(r"\binout (P\d+)\b", text))):
        def split(match, name=name):
            parameters, pins = match[1], match[2]
            if f".PAD({name})" not in pins or ".THREE_STATE(1)" in parameters:
                return match[0]
            if ".Q()" not in pins or ".OUT_ENABLE(1)" not in parameters:
                raise Refused(f"{name}: an I/O block that split_pads does not know")
            read = re.search(r"\.I\((\w+)\)", pins)
            block = match[0].replace(f".PAD({name})", f".PAD({name}_out)")
            return block.replace(read[0], ".I()") + f"\n    assign {read[1]} = {name};" if read else block

        # A decode's I/O block, or the source's assignment.
        changed = IO_BLOCK.sub(split, text)
        changed = re.sub(rf"^    assign {name} = ", f"    assign {name}_out = ", changed, flags=re.MULTILINE)
        if changed != text:
            text = re.sub(rf"\binout {name}\b", f"output {name}_out, input {name}", changed)
    return text


def elaborate(source, models, top, work):
    """(SOURCE's top as written, the same with its pads split and flattened
    to gates and flip-flops)"""
    split, written, out = (work / f"{top}.{kind}" for kind in ("split.v", "written.json", "json"))
    split.write_text(split_pads(source.read_text()))
    script = (f"read_verilog {source}; proc; write_json {written}; design -reset; "
              f"read_verilog {' '.join(map(str, [split, *models]))}; hierarchy -top {top}; "
              f"tribuf; proc; flatten; tribuf; opt_expr; opt_dff -nodffe -nosdff; opt_expr; opt_clean; "
              f"check -assert; write_json {out}")
    log = out.with_suffix(".log")
    if yosys(script, log).returncode:
        raise Refused(f"{log}: Yosys refused it")
    return (json.loads(path.read_text())["modules"][top] for path in (written, out))


def pad_options(written):
    """{pin: (whether it has a pull-up, whether its slew rate is fast)}, of
    a decode's I/O blocks or of the source's pull-ups and attributes."""
    pins = {name: port["bits"][0] for name, port in written["ports"].items()}
    # The source's pins may share a net, a decode's do not.
    fast = {name for name, net in written["netnames"].items() if net["attributes"].get("SLEW") == "FAST"}
    pulled = {bit for cell in written["cells"].values() if cell["type"] == "pullup"
              for bits in cell["connections"].values() for bit in bits}
    pads = {cell["connections"]["PAD"][0]: cell for cell in written["cells"].values() if cell["type"] == "xc3000_iob"}
    pulled |= {bit for bit, pad in pads.items() if int(pad["parameters"]["PULLUP"], 2)}
    fast |= {pin for pin, bit in pins.items() if bit in pads and pads[bit]["attributes"].get("SLEW") == "FAST"}
    return {pin: (bit in pulled, pin in fast) for pin, bit in pins.items()}


def check_flip_flops(module, top):
    """Refuses a flip-flop without a direct reset to the value it is
    configured to, and an input that is unknown."""
    configured = {}
    for net in module["netnames"].values():
        for bit, value in zip(net["bits"], reversed(net["attributes"].get("init", ""))):
            configured[bit] = value
    for name, cell in module["cells"].items():
        for pin, bits in cell["connections"].items():
            if "x" in bits or "z" in bits and cell["type"] != "$tribuf":
                raise Refused(f"{top}: {name}.{pin} is unknown")
        if "ff" not in cell["type"] and "latch" not in cell["type"]:
            continue
        if cell["type"] not in FLIP_FLOPS:
            raise Refused(f"{top}: {name} is a {cell['type']}, without a direct reset")
        value = cell["parameters"]["ARST_VALUE"]
        if [configured.get(bit) for bit in cell["connections"]["Q"]] != list(reversed(value)):
            raise Refused(f"{top}: {name} is not configured to its reset's value")


def expose(module, top):
    """The design with its flip-flops and WIRES as outputs, and each pin
    with a 3-state buffer split into what comes in, NAME, what goes out,
    NAME_out, and whether it does, NAME_on.  The buffer keeps its two sides
    apart in the netlist, so a read of what drives it is not taken for one
    of the pin."""
    # The pull-ups are on pins that the proof drives.
    cells = {name: cell for name, cell in module["cells"].items() if cell["type"] not in ("pullup", "$tribuf")}
    buffers = {}
    for cell in module["cells"].values():
        if cell["type"] != "$tribuf":
            continue
        pins = cell["connections"]
        for index, bit in enumerate(pins["Y"]):
            if bit in buffers:
                raise Refused(f"{top}: two 3-state buffers on a pin")
            buffers[bit] = pins["A"][index], pins["EN"][0]
    ports = {}
    for name, port in module["ports"].items():
        bits = port["bits"]
        if any(bit in buffers for bit in bits):
            if port["direction"] == "inout":
                ports[name] = {"direction": "input", "bits": bits}
            ports[f"{name}_out"] = {"direction": "output", "bits": [buffers[bit][0] for bit in bits]}
            ports[f"{name}_on"] = {"direction": "output", "bits": [buffers[bit][1] for bit in bits]}
        elif port["direction"] == "inout":
            raise Refused(f"{top}: {name} is read and always driven, and split_pads left it so")
        else:
            ports[name] = port
    stored = {bit for cell in cells.values() if cell["type"] in FLIP_FLOPS for bit in cell["connections"]["Q"]}
    for name, net in module["netnames"].items():
        own = name.removeprefix("counter.")
        if not name.startswith("$") and (stored.issuperset(net["bits"]) or own in WIRES):
            ports.setdefault(re.sub(r"\W", "_", own), {"direction": "output", "bits": net["bits"]})
    if unnamed := stored - {bit for port in ports.values() for bit in port["bits"]}:
        raise Refused(f"{top}: {len(unnamed)} flip-flops without a name")
    netnames = {name: {"hide_name": 0, "bits": port["bits"], "attributes": {}} for name, port in ports.items()}
    return {**module, "cells": cells, "ports": ports, "netnames": {**module["netnames"], **netnames}}


def ready(source, models, top, work):
    """(a design as `expose` leaves it, its pins' options)"""
    written, module = elaborate(source, models, top, work)
    check_flip_flops(module, top)
    return expose(module, top), pad_options(written)


def instance(module, design):
    """An instance of a design in mapping.v, its outputs as nets named
    DESIGN_PORT."""
    lines, connections = [], []
    for name, port in module["ports"].items():
        if port["direction"] == "input":
            net = "reset_n" if name == "RESET" else f"pin[{name[1:]}]"
        else:
            net = f"{design}_{name}"
            lines.append(f"wire [{len(port['bits']) - 1}:0] {net};")
        connections.append(f".{name}({net})")
    return "\n".join(lines) + f"\n{design} {design} ({', '.join(connections)});\n"


def uncovered(mapping, modules):
    """[(design, output, its bit in the design)] of the outputs' bits that
    mapping.v has no assertion of: one that is always in force and reads
    the other design too."""
    drivers = {bit: cell for name, cell in mapping["cells"].items() if name not in modules
               for pin, bits in cell["connections"].items() if cell["port_directions"][pin] == "output" for bit in bits}
    # Each output's bit, as mapping.v and as the design itself have it.
    outputs = {}
    for design, module in modules.items():
        for name, port in module["ports"].items():
            if port["direction"] == "output":
                for bit, own in zip(mapping["cells"][design]["connections"][name], port["bits"]):
                    outputs[bit] = design, name, own
    covered = set()
    for cell in mapping["cells"].values():
        if cell["type"] != "$check" or cell["parameters"]["FLAVOR"] != "assert":
            continue
        if cell["connections"]["EN"] != ["1"]:
            raise Refused("mapping.v: an assertion is not always in force")
        reached, seen, waiting = set(), set(), list(cell["connections"]["A"])
        while waiting:
            bit = waiting.pop()
            if bit in seen:
                continue
            seen.add(bit)
            if bit in outputs:
                reached.add(outputs[bit])
            elif driver := drivers.get(bit):
                for pin, bits in driver["connections"].items():
                    if driver["port_directions"][pin] == "input":
                        waiting += bits
        if {design for design, _, _ in reached} == set(modules):
            covered |= reached
    # A flip-flop that a pin shows as it is needs no assertion of its own.
    shown = {(design, own) for design, _, own in covered}
    return [(design, name, own) for design, name, own in outputs.values()
            if (design, own) not in shown and name not in WIRES]


def free(module, bits):
    """The design with the flip-flops that hold BITS taken out, and each of
    BITS anything at all, in any moment."""
    cells = {name: cell for name, cell in module["cells"].items()
             if cell["type"] not in FLIP_FLOPS or not bits.issuperset(cell["connections"]["Q"])}
    if len(module["cells"]) - len(cells) != len(bits):
        raise Refused(f"no flip-flop each for {len(bits)} outputs that mapping.v has no assertion of")
    for bit in bits:
        cells[f"$free${bit}"] = {"hide_name": 1, "type": "$anyseq", "parameters": {"WIDTH": f"{1:032b}"},
                                 "attributes": {}, "port_directions": {"Y": "output"}, "connections": {"Y": [bit]}}
    return {**module, "cells": cells}


def solve(work, modules, mapping, top):
    """What comes of the solver on MAPPING, a file whose module `mapping`
    includes nets.vh, and the two MODULES, {name: module}; and the
    flip-flops of HP's that nothing reads."""
    (work / "nets.vh").write_text("".join(instance(module, name) for name, module in modules.items()))

    def mapped(name, modules, then):
        both, log = work / f"{name}.both.json", work / f"{name}.log"
        both.write_text(json.dumps({"creator": "prove.py", "modules": modules}))
        if yosys(f"read_json {both}; read_verilog -formal -I{work} -D{top} {mapping}; "
                 f"hierarchy -check -top mapping; proc; opt_clean; {then}", log).returncode:
            raise Refused(f"{log}: Yosys refused it")

    mapped("mapping", modules, f"write_json {work}/mapping.json")
    missing = uncovered(json.loads((work / "mapping.json").read_text())["modules"]["mapping"], modules)
    # A flip-flop of HP's that mapping.v leaves out is let be anything, so
    # that the rest is proved only if nothing depends on it.
    unread = {bit: name for design, name, bit in missing if design == "hp" and HP_FLIP_FLOP.fullmatch(name)}
    if wrong := {f"{design}_{name}" for design, name, bit in missing if design != "hp" or bit not in unread}:
        raise Refused(f"mapping.v has no assertion of {', '.join(sorted(wrong))}")
    # A loop could make the solver's constraints contradict each other, and
    # anything provable, so `check` refuses one.
    mapped("proof", {**modules, "hp": free(modules["hp"], set(unread))},
           f"flatten; clk2fflogic; opt_clean; check -assert; write_rtlil {work}/proof.il")
    log = work / "sat.log"
    result = yosys(f"read_rtlil {work}/proof.il; sat -tempinduct -set-assumes -prove-asserts "
                   f"-maxsteps {MOST_STEPS} -timeout {MOST_SECONDS} -verify mapping", log)
    unread = " ".join(sorted(unread.values()))
    if result.returncode == 0 and "Induction step proven: SUCCESS!" in result.stdout:
        return PROVED, unread
    if "SAT temporal induction proof finished - model found for base case: FAIL!" in result.stdout:
        return COUNTEREXAMPLE, unread
    if "Called with -verify and proof did fail!" in result.stderr:
        return NO_INDUCTION, unread
    sys.exit(f"{log}: the solver neither proved nor refused it")


def prove(work, top, hp, models, source, mapping):
    """What comes of SOURCE's TOP and HP, a decode's Verilog over MODELS."""
    work.mkdir(parents=True, exist_ok=True)
    hp_top = re.search(r"^module (\w+)", hp.read_text(), re.MULTILINE)[1]
    theirs, their_options = ready(hp, [models], hp_top, work)
    ours, our_options = ready(source, [], top, work)
    if their_options != our_options:
        differ = sorted(pin for pin in their_options.keys() | our_options.keys()
                        if their_options.get(pin) != our_options.get(pin))
        raise Refused(f"the pull-up or the slew rate differs, or the pin: {', '.join(differ)}")
    pins = [{name: port["direction"] for name, port in module["ports"].items() if re.match(r"P\d|RESET", name)}
            for module in (theirs, ours)]
    if pins[0] != pins[1]:
        raise Refused(f"the pins' directions differ: {pins[0].items() ^ pins[1].items()}")
    return solve(work, {"hp": theirs, "ours": ours}, mapping, top)


SOURCE, HP, MAPPING = "the source", "HP's design", "mapping.v"
Z3805A, Z3801A = "z3805a_counter", "z3801a_counter"
BOTH = (Z3805A, Z3801A)


def of_block(name, parameter, old, new):
    """A change to a parameter of one of HP's blocks: the text from the
    parameter to the block's name, with no other block's name between."""
    return HP, rf"(\.{parameter}\(){re.escape(old)}(?=\)(?:(?!xc3000_).)*\n    \) {name} \()", rf"\g<1>{new}"


def of_text(file, old, new):
    return file, re.escape(old), new.replace("\\", r"\\")


# The restart on the tap's edge no longer assumed away.
NOTHING_ASSUMED = of_text(MAPPING, "always @* assume(!(ours_restart", "wire unused = (!(ours_restart")

# What --self-test changes: what the change is, the texts it exchanges, what
# must come of it, a refusal by a phrase of it, and the tops it is of.  Some
# show themselves only at a carry seconds after RESET.
CHANGES = [
    # The source.
    ("the sync field at register 2", [of_text(SOURCE, "REGISTER_SYNC = 3'd3", "REGISTER_SYNC = 3'd2")], NO_INDUCTION, BOTH),
    ("the write strobe a clock sooner", [of_text(SOURCE, "write_history[2:1] == 2'b01", "write_history[1:0] == 2'b01")],
     NO_INDUCTION, BOTH),
    ("modes 1 and 2 as mode 3", [of_text(SOURCE, "data[1:0] == 2'd3", "data[1:0] != 2'd0")], NO_INDUCTION, BOTH),
    ("RESET leaving mode 0", [of_text(SOURCE, "test_mode <= 1'b1;", "test_mode <= 1'b0;")],
     "is not configured to its reset's value", BOTH),
    ("a flip-flop without the reset",
     [of_text(SOURCE, "@(posedge clk or negedge reset_n)\n        if (!reset_n) tick <= 1'b0;\n        else tick",
              "@(posedge clk)\n        tick")], "without a direct reset", BOTH),
    ("the start on the GPS 1 PPS's fall", [of_text(SOURCE, "posedge gps_pps", "negedge gps_pps")], NO_INDUCTION, BOTH),
    ("the count's bit 0 preset with the rest",
     [of_text(SOURCE, "@(posedge clk or negedge reset_n)\n        if (!reset_n) count[0]",
              "@(posedge clk or posedge clear)\n        if (clear) count[0]")], NO_INDUCTION, BOTH),
    ("the count stopped at its last number",
     [of_text(SOURCE, "gate_open && !stopped_history[3];", "gate_open && !stopped_history[3] && count != 24'hffffff;")],
     NO_INDUCTION, BOTH),
    ("the status's bits 2 and 3 as 0", [of_text(SOURCE, "{shown[3:2], read_address[4]", "{2'b00, read_address[4]")],
     NO_INDUCTION, BOTH),
    ("the converter's low nibble not inverted", [of_text(SOURCE, "~converter[3:0]", "converter[3:0]")], NO_INDUCTION, BOTH),
    ("the tap at 0.6 s", [of_text(SOURCE, "decade_3 == 4'd3;", "decade_3 == 4'd5;")], NO_INDUCTION, BOTH),
    ("the seconds stopped at 15",
     [of_text(SOURCE, "else if (second_done) seconds", "else if (second_done && seconds != 4'd15) seconds")],
     NO_INDUCTION, BOTH),
    ("sync kind 1 as kind 2", [of_text(SOURCE, "step_wanted && sync_kind[0]", "step_wanted && sync_kind[1]")],
     NO_INDUCTION, BOTH),
    ("the 1 PPS held by its flip-flop, not P83's pad", [of_text(SOURCE, "(pps_pad && ", "(pps_output && ")],
     NO_INDUCTION, BOTH),
    ("the 1 PPS of the other design's width", [of_text(SOURCE, ".LONG_PPS(1)", ".LONG_PPS(0)")],
     "no assertion of ours_short_pps_late", (Z3805A,)),
    ("the 1 PPS a cycle narrower", [of_text(SOURCE, "(cycle & 6'd25) == 6'd25", "(cycle & 6'd24) == 6'd24")],
     NO_INDUCTION, (Z3801A,)),
    ("P84 not inverted", [of_text(SOURCE, "P84 = !P17", "P84 = P17")], COUNTEREXAMPLE, BOTH),
    ("a pull-up less", [of_text(SOURCE, "pullup pull_up_3 (P3), ", "pullup ")], "slew rate differs, or the pin: P3", BOTH),
    ("P81 at the slow slew rate", [of_text(SOURCE, '(* SLEW = "FAST" *) output P81', "output P81")],
     "slew rate differs, or the pin: P81", BOTH),
    # HP's designs.
    ("CI, the stop, clocked by the tap's fall", [of_block("CI", "K_INVERT", "0", "1")], NO_INDUCTION, BOTH),
    ("AH.X reading AH.QX, which mapping.v leaves out", [of_block("AH", "F_TABLE", "16'hffcc", "16'hff0c")],
     NO_INDUCTION, BOTH),
    # mapping.v: what it leaves out, and what it assumes.
    ("a flip-flop left out", [of_text(MAPPING, "assert(hp_CI_QX == ours_tap_stop);", "")],
     "no assertion of ours_tap_stop", BOTH),
    ("a pin left out", [of_text(MAPPING, "`SAME(P84) ", "")], "no assertion of hp_P84", BOTH),
    ("a pin compared with itself", [of_text(MAPPING, "`SAME(P84)", "assert(hp_P84 == hp_P84);")],
     "no assertion of hp_P84", BOTH),
    ("an assertion of the first moment alone", [of_text(MAPPING, "assert(hp_JK_QY", "if (first) assert(hp_JK_QY")],
     "not always in force", BOTH),
    ("no moment after the first",
     [of_text(MAPPING, "always @* assume(!first", "always @* assert(first);\n    always @* assume(!first")],
     COUNTEREXAMPLE, BOTH),
    ("the restart on the tap's edge not assumed away", [NOTHING_ASSUMED], NO_INDUCTION, BOTH),
    # That case is all that is assumed away: a source without HP's pulse there
    # is proved with no assumption but the first moment's.
    ("that, and no stop there", [NOTHING_ASSUMED, of_text(SOURCE, "decade_3 == 4'd3;", "decade_3 == 4'd3 && !restart;")],
     PROVED, BOTH),
]


def attempt(work, top, files, models, exchanges):
    """What comes of a change to FILES, {SOURCE, HP or MAPPING: the file}."""
    work.mkdir(parents=True, exist_ok=True)
    changed = dict(files)
    for file, old, new in exchanges:
        text, times = re.subn(old, new, changed[file].read_text(), flags=re.DOTALL)
        if not times:
            sys.exit(f"self-test: {changed[file]} has no {old}")
        changed[file] = work / f"changed.{files[file].name}"
        changed[file].write_text(text)
    try:
        return prove(work, top, changed[HP], models, changed[SOURCE], changed[MAPPING])[0]
    except Refused as refusal:
        return str(refusal)


def self_test(work, top, files, models):
    changes = [change for change in CHANGES if top in change[-1]]
    with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
        attempts = [pool.submit(attempt, work / f"changed-{index}", top, files, models, exchanges)
                    for index, (_, exchanges, _, _) in enumerate(changes)]
        wrong = [f"{what}: {found.result()}; not {wanted}"
                 for (what, _, wanted, _), found in zip(changes, attempts) if wanted not in found.result()]
    if wrong:
        sys.exit("\n".join(f"self-test: {line}" for line in wrong))
    print(f"self-test {top}: {len(changes)} changes each come out as they must")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--work", type=pathlib.Path, default=pathlib.Path("target/fpga/behavioral"))
    parser.add_argument("top", choices=BOTH)
    parser.add_argument("hp", type=pathlib.Path, help="the decode's Verilog")
    parser.add_argument("models", type=pathlib.Path, help="xc3000.v")
    args = parser.parse_args()
    work = args.work.resolve() / args.top
    files = {SOURCE: BEHAVIORAL / "interval_counter.v", HP: args.hp, MAPPING: BEHAVIORAL / "mapping.v"}
    if args.self_test:
        self_test(work, args.top, files, args.models)
        return
    try:
        found, unread = prove(work, args.top, files[HP], args.models, files[SOURCE], files[MAPPING])
    except Refused as refusal:
        sys.exit(f"{args.top}: {refusal}")
    if found != PROVED:
        sys.exit(f"{args.top}: not proved to be {args.hp}'s design: {found}")
    print(f"{args.top}: proved to be {args.hp}'s design, of which nothing reads {unread}")


if __name__ == "__main__":
    main()
