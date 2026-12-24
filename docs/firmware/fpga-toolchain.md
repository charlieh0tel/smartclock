# The FPGA toolchain

How a bitstream in a firmware image becomes a netlist and a simulation
with `tools/fpga/`, how each figure the FPGA documents quote is made
again, and what the models do not show.  What the designs do is
`fpga-comparison.md` and each design's trace; how the firmware loads a
bitstream is `outputs.md`, "The FPGA bitstreams"; the emulator's model
that executes the netlists is `../emulator/fpga-codegen.md`.

## The bitstreams

Where each image carries its bitstream, with the hashes and the byte
differences, is `outputs.md`, "The FPGA bitstreams".  Copies of the six
designs are in `third_party/firmware/images/fpga/`, one `.bit` a
design, which `cargo test -p smartclock-cli --test fpga_bitstreams`
checks against the images.  `tools/fpga/netdump.js` prints a
bitstream's whole design as JSON, using the decoder of the XC3000 viewer
("The decoder", below), and `tools/fpga/iobdump.py` that design's I/O
blocks:

    make -f tools/fpga/Makefile target/fpga/z3805a.json
    python3 -I tools/fpga/iobdump.py target/fpga/z3805a.json

## The decoder

The decoder is the XC3000 viewer (`fpga-comparison.md`,
"Provenance").  `tools/fpga/Makefile` clones it into `target/fpga/xc3000`
at the pinned commit, `DECODER_COMMIT` in `tools/fpga/decoder.mk`, a
full hash, the commit `make check-fpga-decoder` validates against XACT,
and records it in a stamp every decode depends on, so that a new pin
checks out and decodes again; the JSON, and the Verilog's header,
record the clone's own origin and commit, marked `-dirty` if the clone
has local changes.  That the clone is at the pin with no local change
is checked on every decode and every `check`, not only when the stamp
is made, and `check` fails on a JSON whose recorded commit is not the
pin exactly, so a later checkout or an edit in the clone cannot pass.
Every decode, netlist and simulation also depends on the tools that
make it and on its run's flags, so `check` against an existing
`target/` is a fresh run of whatever changed.

At upstream pull request #3 (`02c1a56`, `DECODER_UPSTREAM_COMMIT`),
`netdump.js` decodes the six designs to the same netlists as at the
pin, and XACT's test designs agree with XACT's LCAs at both commits
(`make -f tools/fpga/Makefile check-decoder-upstream`, which clones the
viewer again at that commit, compares every decode and runs
`check-fpga-decoder`'s comparison there).

Since the viewer has no license, none of its code, formulas or tables
is copied into the project: each tool reads it from that local clone
(`third_party/NOTICE`).  The netlist is kept generated, in `target/`,
not committed: it is the vendor's design re-expressed, and making it
needs the viewer, which `check` and firmware CI clone at the pin.  The
emulator's copy alone is committed,
`crates/smartclock-emu/src/board/fpga/<image>.netlist`, which
`check-lca` regenerates and diffs (`../emulator/fpga-codegen.md`,
"Status").

## Decoder corrections

The viewer's faults that `netdump.js` corrects; the detail is in
`tools/fpga/xact/README.md`, "The viewer's faults".  `make
check-fpga-decoder` decodes the test designs XACT built
(`tools/fpga/xact/designs`) and compares them with XACT's routed LCAs;
`make check-fpga-xapp` does the same for XACT's XAPP003 designs, built
locally (`tools/fpga/xact/README.md`).

| Fault | Symptom | SmartClock designs affected | Correction in `netdump.js` | Checked by |
| --- | --- | --- | --- | --- |
| Input routing cleared before a later block shows it is used | a flip-flop with no clock (CI.K) | the five designs before the Z3817A's (CI), and HJ in the 58503B; the Z3817A not established | keep every input's configured routing, EC and RD | not stated |
| Two drivers on a horizontal Longline | loads read both X and Y of one block | none (XC3042 has no input select) | enable the local line's PIP only with the input select at 1 | `check-fpga-xapp` |
| Fourth input of modes F and FGM taken as D | a block reads the wrong net, and the Z3805A's preset read wrong | the five designs before the Z3817A's, a few blocks each; the Z3805A's EF; the Z3817A not established | read the configuration bit that selects D or E | `check-fpga-decoder`; `check`'s read port |
| Trace stopped 300 steps deep | a large net loses its far loads | not established | a record of switch-matrix pins passed, no limit | `check-fpga-decoder` |
| Left-edge I/O block's output clock read from the wrong bit | wrong output clock line | not established | read bit 1 of the tile's first row | `check-fpga-decoder` |
| col.A.local.13's PIPs numbered the other way | P20's output register with no clock | Z3815A, Z3816A | swap the line's two PIPs | `check-fpga-decoder` |
| A clock buffer that clocks only I/O blocks dropped | its nets missing | not established | keep the buffer and its die-edge lines | `check-fpga-decoder` |
| Pull-up read where the output is used | pull-ups on the bus pins | the bus pins of every design | read the bit as the 3-state control's | `check-fpga-decoder` |
| Die-edge polarity for input flip-flops | inputs registered inverted | none (no design registers an input) | read the bit the other way for inputs | `check-fpga-decoder` |
| Bottom-right corner PIP between the edges' Longlines read from another PIP's bits | a net lost past the corner, a bottom-row block's D unrouted | none (on in the 58503B, Z3815A and Z3816A, to no pin in use) | read the PIP's own two bits | `check-fpga-decoder` |
| Two inputs of the bottom edge's right clock line the wrong way about | an output clock with no net | 58503A, Z3805A and Z3816A: the line's `branchInputs` alone, no net | swap the two inputs | `check-fpga-decoder` |

## The tools

`tools/fpga/Makefile` runs the whole chain for an image, from the
repository root:

    make -f tools/fpga/Makefile z3805a    # .bit -> .json -> .v -> _tb -> .vcd, the fast run
    make -f tools/fpga/Makefile figures   # render every waves/*/*.json
    make -f tools/fpga/Makefile check     # rebuild every image, diff against tools/fpga/ref

It needs git and network access to github.com (for the viewer's
clone), node or headless Chrome, Python 3, Icarus Verilog 12, Yosys
0.52 (`check`'s structure diff, "Simulation", below, which fails if
either is missing or fails) and `pdftotext`, from poppler-utils
(`check`'s pad tables, "The pad tables", below).  The Makefile's images
are its testbenches: a receiver is added with its bitstream at
`third_party/firmware/images/fpga/<image>.bit`, a testbench
`tools/fpga/<image>_tb.v` (the nearest one copied; it carries the
`+vcd=FILE` block), one or more figure specs under
`tools/fpga/waves/<image>/`, drawn from the fast run's VCD, or
`tools/fpga/waves/<image>.<run>/`, from the VCD of a `READ_` run's
flags, and the references `check` diffs against,
`tools/fpga/ref/<image>.stats`, `.readout` and `.structure`, each
copied from `target/fpga/` once reviewed: `check` fails without them.
A long run is a `READ_` line in `tools/fpga/Makefile` and its
`tools/fpga/ref/<image>.<run>.readings`.  By hand, the chain's first
two steps are:

    tools/fpga/netdump.sh target/fpga/xc3000/html third_party/firmware/images/fpga/z3805a.bit PLCC84 > target/fpga/z3805a.json
    python3 tools/fpga/netlist.py target/fpga/z3805a.json --module z3805a_fpga > target/fpga/z3805a.v

| Tool | Reads | Writes | Checked by |
| ---- | ----- | ------ | ---------- |
| `netdump.js` (`netdump.sh` runs it with node, or in headless Chrome through `netdump.html`) | a bitstream, through the viewer's decoder | the design as JSON | `make check-fpga-decoder`, `make check-fpga-xapp`; `check-decoder-upstream`, the same netlists at upstream pull request #3 |
| `netlist.py` | that JSON | structural Verilog over `xc3000.v` | `make -f tools/fpga/Makefile check`; `make check-fpga-decoder`, the dedicated clock pads |
| `lcanet.py` | that JSON and its bitstream | the netlist the emulator's LCA model runs, `xc3000.v`'s options a line a block (`../emulator/fpga-codegen.md`) | `check-lca`, part of `check`, against `crates/smartclock-emu/src/board/fpga/<image>.netlist` |
| `xc3000.v` | | models of the logic block, I/O block, clock buffer and 3-state buffer | the testbenches |
| `<image>_tb.v`, run under `vvp` | the netlist | the readings, and with `+vcd=FILE` a VCD of the bench, its pins and internal nets | `check` (the read port, `tools/fpga/ref/<image>.readout`), `check-readings` (the long runs) |
| Icarus Verilog `-Wall`, Yosys `check` | the netlist and its testbench | warnings, and the combinational loops by the nets they pass through | `check` (`tools/fpga/ref/<image>.structure`) |
| `vcd_wave.py` | a VCD and a JSON spec | an SVG waveform figure | `figures` |
| `explainer.py`, with `page.py`, what the FPGA pages share | `tools/fpga/ref`'s references, `decoder.mk` and `vcd_wave.py`'s figures | the illustrated explainer, published at https://charlieh0tel.github.io/smartclock/fpga.html (`make fpga`) | `check-explainer`, part of `check`, that it renders |
| `detail.py`, with `detail_designs.py`, each design's elements as its trace gives them, `detail_bind.py`, the netlist model they are bound to, `detail_draw.py`, the chip and gate-level drawings, and `sheet.py`, the shapes they are drawn as; each drawing opens full screen through `tools/zoom.py` | the decodes' JSON and `tools/fpga/ref`'s references | the detailed diagrams, published at https://charlieh0tel.github.io/smartclock/fpga-detail.html (`make fpga-detail`) | `check-detail`, part of `check`, that it renders: every element's blocks in use, every pin in use with a role, every output an element's, every section cited a heading of its document, every chip-drawing wire a net and every element in a block, and no collision in either drawing (a wire through a box, wires along one line, text on text, a box or a wire, text out of its box), and its own test: each kind of error refused |
| `netstats.py` | the JSON | the logic blocks, I/O blocks and nets a decode uses, their modes, flip-flops and clock loads | `check` (`tools/fpga/ref/<image>.stats`) |
| `tilediff.py` | two designs' JSON | the logic blocks and I/O blocks configured or connected otherwise between them | `check` (`tools/fpga/ref/58503a-z3801a.tilediff`, and its own test: each of a list of concrete changes to a block, written out apart from what the comparison reads, output selection among them, is reported) |
| `blockmatch.py` | two designs' JSON and a match file pairing their blocks | each pair's outputs and flip-flops compared as functions of the nets they read | `check-blocks`, part of `check` (`tools/fpga/58503b-z3805a.match`, `58503b-58503a-z3801a.match`, `z3817a-z3805a.match`, and its own test: each of a list of concrete changes to a block is reported) |
| `iobdump.py` | the JSON | each I/O block's pin and configuration, a line each | `make check-58501a-figures`, `make check-z3809a-figures` |
| `probe.v` | a net under a testbench | its edges, periods and widths, with `+probe`, its pulses under 5 ns removed | `check-readings` |
| `pincheck.py` | the viewer's XC3042 pad tables | agreement with the data sheet ("The pad tables", below) | `check` (`tools/fpga/ref/pins.txt`) |

`netdump.js` writes what the decoder found: each used or configured
logic block's two function tables, their inputs, its flip-flops' data,
clock inversion, enable and reset, its X and Y; each used or
configured I/O block's input, output, 3-state control, pull-up and
die-edge clock line; the clock buffers and lines; 3-state buffers and
pull-ups; every pad's package pin; and every net, by the pins it
connects.  A block is configured when it decodes otherwise than a
blank one, so one configured but connected to nothing is reported
too, with no pins.  The part is the viewer's family, named as the
bitstream shows it: an XC3000A or XC3100A design is
`XC3042A/XC3142A`, since the two cannot be told apart, and one that
uses nothing only they have is `XC3042`.  Selections use XACT's names:
in mode F both function generators are F, in mode FGM both are M
(DSREF3, Table 4-13), where the viewer says G for the second.

`netlist.py`'s models are written from the data sheet (Figures 4 to 6,
7-7 to 7-10, and 7-16 to 7-17) and model function, not timing.  Names
are the decoder's: a logic block is its tile (`AB`), an I/O block its
pad (`PAD7`), a net the pin driving it (`AB_X`), a port its package
pin (`P7`).  `vcd_wave.py` draws every edge at the time the simulator
recorded it rather than placed by hand, in the browser views' style;
its SVG uses the page's theme tokens with literal fallbacks, so it
renders both embedded and standalone.  `netstats.py` counts a block as
used when a routed net touches it, the configured tie-down blocks
(unloaded outputs) included.

### The pad tables

`pincheck.py` reads the data sheet's 132-pin PGA table (7-70), which
lists all 118 of the XC3042's pads in order around the die, 96 of them
I/O blocks, and checks the decoder's PAD1 to PAD96 against it: all 96
agree.  The 84-pin PLCC table (7-67) names its pins' functions but not
their pads; all 74 PC84 pins the decoder bonds are the table's I/O pins,
in the same order, and the 35 with a function of their own (A0 to A15,
D0 to D7, TCLKIN, BCLKIN, M2, HDC, LDC, INIT, DOUT, CS0, CS1, RDY/BUSY,
XTL2) sit on the pads the 132-pin table gives those functions.  The
dedicated clock pads agree with the text too: TCLKIN "the second pad
from the top of the left die edge" (7-17), PAD96, and BCLKIN "the third
pad from the bottom of the right die edge", PAD47.  No mismatch.  Which
pad a generic I/O pin between two named ones is, the data sheet does
not say.

## Simulation

`make -f tools/fpga/Makefile check` compiles each netlist with Icarus
Verilog 12 (`-Wall`) and runs Yosys 0.52's `check` after `proc;
flatten`, and diffs what they report with
`tools/fpga/ref/<image>.structure`: no warning, and no undriven net or
conflicting driver, in any of the six.  The Z3815A's and Z3816A's list
a combinational loop through LD.QY and one through LE.QX, which are the
design's: LD.X resets LD and LE and reads LE's QX and LD's own QY, a
flip-flop pair that clears itself.

`make -f tools/fpga/Makefile <image>` runs the testbench's fast path,
`+seconds=0 +registers +interpolator`: the preset, every address's
read and the interpolator's references.  Each testbench's header lists
its options.  Each trace names its long runs as
`check-readings-<image>.<run>` targets, whose flags are the Makefile's
`READ_` lines (`time make` for how long one takes).

`tools/fpga/z3805a_stimulus.v` runs the Z3805A's netlist from a
stimulus file instead, register writes and reads, GPS 1 PPS edges and
the interpolator's byte at given times, printing each read, each rise
of P83 and each pulse of AH.Y; its body, the file, the bus and what it
prints, is `tools/fpga/stimulus.vh`, which each image's
`<image>_stimulus.v` includes with its own pins, clocks and interval
net.  `tools/fpga/differential.py` writes the emulator's cases as such
files, in the emulator's board time, runs them and writes the fixture
the emulator's differential tests replay through its models
(`../emulator.md`, "The interval counter"), one an image,
`crates/smartclock-emu/src/board/fpga/<image>.fixture` (`--images`
lists them); `make -f tools/fpga/Makefile check-differential` runs each
case as a target of its own, so that `-j` sets how many run at once,
and diffs each fixture with the committed one,
`check-differential-<image>` one image's.

## Reproducing the figures

From the repository root:

    make -f tools/fpga/Makefile all       # decode, build and run every image's fast path
    make -f tools/fpga/Makefile check     # the same, failing on drift from tools/fpga/ref
    make -f tools/fpga/Makefile figures   # the waveform figures
    make fpga                             # the explainer page, target/pages/fpga.html
    make fpga-detail                      # the detailed diagrams, target/pages/fpga-detail.html
    make check-fpga-decoder               # the decoder against XACT's test designs
    make -f tools/fpga/Makefile check-decoder-upstream  # the six decodes at upstream PR #3
    make -j16 -f tools/fpga/Makefile check-readings      # the long runs
    make -j16 -f tools/fpga/Makefile check-differential  # the emulator's differential fixtures
    make -f tools/fpga/Makefile check-lca                # the emulator's LCA netlists
    cargo test -p smartclock-cli --test fpga_bitstreams   # the bitstreams' offsets, hashes, differences

`make -f tools/fpga/Makefile <image>` and `check` run each testbench's
fast path.  `check` covers the viewer's clone, at the pin with no local
change, and each design's size, modes, flip-flops and clock loads
(`.stats`), its read port with the preset on (`.readout`), its Icarus
and Yosys diagnostics (`.structure`), the viewer's pad tables
(`pins.txt`) and the 58503A/Z3801A's logic and I/O blocks against the
Z3805A's (`58503a-z3801a.tilediff`), the 58503B's blocks the trace
pairs with the Z3805A's and the 58503A's, and the Z3817A's with the
Z3805A's, as functions (`check-blocks`, `tools/fpga/*.match`), the
netlists the emulator's LCA model runs (`check-lca`), that the
explainer page renders from the references and figures
(`check-explainer`), and that the detail page renders from the
decodes, every pin in use with a role, every output an element's,
every section cited a heading of its document and neither drawing
colliding with itself, with its own test that each such error is
refused (`check-detail`); firmware CI runs it
(`.github/workflows/firmware.yml`).  It does not cover anything that
waits on the divider: the 1 PPS periods, the readings, the taps, the
sync steps, P19, P38 and P40.

### The long runs

`check-readings` runs them all, each trace naming its runs as
`check-readings-<image>.<run>` (the flags are the Makefile's `READ_`
lines, each run with `+probe`), with the nets `tools/fpga/probe.v`
measures, and diffs each run's output against
`tools/fpga/ref/<image>.<run>.readings`; `check-readings-of-<image>`
runs one image's, as firmware CI does, a job an image, on a push to
`main` where anything the runs read changed (`rewrite.md`, "The checks
in CI").  It checks the docs' figures alone; `check-differential`
regenerates the emulator's differential fixtures, one an image
(`tools/fpga/differential.py`), and diffs each with the committed one.
Neither is part of `check`, and both want `-j`: they are run by hand
whenever a testbench, the models (`xc3000.v`, `probe.v`), the netlist
generator or the decoder pin changes, and before a doc quotes a new
figure.  `time make` gives how long it takes on a machine.
`check-decoder-upstream` is run by hand too, when `netdump.js` or the
pin changes: it needs the network for its second clone.

## What the models do not show

### Timing

An input-only I/O block has no pad driver (a constant 3-state driver
would be a second driver of the pad), and each block's outputs take a
nominal 1 ns (`xc3000.v`; routing none): a flip-flop clocked by a net
would otherwise race the logic that net also drives, as the bus's
output flip-flops, clocked by AL.X and AL.Y, which also select the
read multiplexer, would latch the next value.  The delays are picks,
not the part's timing, which the data sheet gives from 7-41 and the
models leave out, so a simulated pulse width is the model's, not the
hardware's.

### Hazards and the probe's filter

The one delay a block also makes hazards: a combinational output whose
inputs change on one clock edge by paths of different depth can pulse
for a nanosecond or two before it settles, as a terminal-count AND does
when a carry ripples into it.  Such a pulse is the model's, not the
design's, and the loads that matter sample those nets on a clock edge
after they settle.  `tools/fpga/probe.v` removes every pulse, High or
Low, shorter than 5 ns, five block delays, before it measures a net,
and ends its line with how many it removed and when the first began;
the traces name the nets that have them.  The filter removes the
design's own short pulses too: the Z3815A's and Z3816A's LE.X or LD.Y,
whichever lags, at any phase: the side that sets second clears both
within two block delays, so its pulse is under 5 ns, which the
testbenches' unfiltered P38 and P40 edges show.  The testbenches' own
pin edges are the pins' as simulated.

Before the filter the probes showed hazards on the Z3805A's and
58503A's HH.X, one 0.1 s before each terminal count, the Z3805A's JI.X
and, in the sync runs, GJ.X and GJ.Y, the 58503B's HK.X, the Z3815A's
and Z3816A's JI.Y and KE.Y, the Z3815A's JG.Y and JD.X in its sync
runs, and BB.Y, the Z3815A's and the Z3816A's.  The runs now report
removed pulses on just those nets, and in `z3815a.p35` on P29, the
XNOR of two unrelated clocks, and on the three probes that compare a
pin with its complement, which are the pads' one-delay skews
(`z3815a-trace.md`, "The P35 counter"): the Z3805A's and 58503A's
HH.X, once a second; the Z3805A's JI.X, between its terminals; the
Z3805A's GJ.X and GJ.Y, once, in `z3805a.sync_3_late`, and the
58503A's and 58503B's, once, in their `sync1` (GJ.Y) and `sync2`
(GJ.X) runs; the 58503B's HK.X, once a second; the Z3815A's and
Z3816A's JI.Y, once a second, and KE.Y, once each prescaler cycle; the
Z3817A's GE.X, once a second, ID.Y, between its terminals, and its
HE.Y and HE.X, once each, in its `sync1` and `sync2` runs; the
Z3815A's JG.Y, once, in `z3815a.sync1`, and its JG.Y and JD.X, once
each, in `z3815a.sync3`; and BB.Y, a read-multiplexer term, the
Z3815A's under the register sweep and in its `three` and sync runs,
and the Z3816A's once in `z3816a.sync3`.  Each trace names the nets it
quotes that had them.

### Undriven inputs and unknown values

"No undriven net" is weak evidence of a complete decode: `netlist.py`
ties Low each enabled input the decoder traced no source to.  There
are none (`unrouted 0` in each `tools/fpga/ref/<image>.stats`).  An
earlier decode left two, both the decoder's faults ("Decoder
corrections"): the Z3816A's JH's fourth input, which is E, DG.X, once
the mode-F fourth input is read as XACT sets it, and, in the Z3815A
and the Z3816A, PAD86.OK, the clock of P20's output register, which is
ACLK.

The eight bus pins have no pull-ups: their pull-up bit is a 3-state
multiplexer bit when the output is used.  An undriven input is
Verilog's x, which the models' tables pass on, so the testbenches hold
the bus High between cycles (`tri1`), and read the same with it held
Low, as a design that reads the bus only on a write would.  What the
board's bus does between cycles is not established.  How the
emulator's evaluator starts and reads unknown values otherwise is
`../emulator/fpga-codegen.md`, "Prerequisites and open questions".

### Die-edge clock lines

The viewer reports "bad mux 111111" on some designs' die-edge clock
lines (`outputs.md`, "The FPGA bitstreams").  It is the viewer reading
a die-edge clock line's multiplexer: one bit inverts the line, one
takes its direct input rather than its branch, and four choose the
branch's input.  It accepts only the branch, so a line on its direct
input is reported bad, yet it still connects the direct input, which
is the global clock buffer's net: the data sheet's "This net may also
be programmed to drive the die edge clock lines for IOB use" (7-17).
The traces agree: GCLK reaches the output flip-flops of P83 and P78 on
the top-left line, P45 on the bottom-left and P14 on the left-upper.
The Z3815A's and Z3816A's "111110" on the left-lower line is the same
with the inversion bit clear, but that line's direct input is the
alternate clock buffer's net, ACLK.  Which polarity that bit gives the
output and input flip-flops is the viewer's reading; the data sheet
says only that each line's polarity is programmable (Figure 4, 7-7).

### Tie-down routing

All six bitstreams were built with MakeBits's tie-down (**inferred**;
`makebits -t`, DSREF2 7-16: "all unused interconnect is tied to a
known level"): every logic block the design does not use is
configured as F = 0 and G = 0, the tie-down's sources, and many of each
design's programmed switch-matrix connections reach no pin the design
uses, where an XACT design built without `-t` has none
(`tools/fpga/xact/designs`), and MakeBits `-t` on XAPP003's `CFSD20H`
gives the same picture.  So a net's routing is often far larger than
its loads need, and an output that drives only tie-down interconnect,
such as DL.Y, comes out unloaded.
