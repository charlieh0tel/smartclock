# What the firmware shows

What `third_party/firmware/images/z3816a-4001.bin` shows about how the receiver
measures the 1 PPS time interval, how it disciplines the oscillator
from it, and whether the Oncore's sawtooth correction enters either.
Addresses are in that image, loaded at address zero, except where a
section names another: the Z3801A's (`z3801a-3543.bin`), the Z3805A's
(`z3805a-3543b.bin`) or the 58503A's (`58503a-3633.bin`,
`58503a-3704.bin`).

The processor is a CPU32 part: the reset code at `0x400` sets the
vector base with `movec` and programs the System Integration Module's
registers at `0xfffa00`; the QSM at `0xfffc00` carries the SCI and
QSPI.  It also initializes and uses a register block at `0xfff900`
(`0x22118` onwards; a port whose bit 5 the firmware switches, and a
counter at `0xfff90c`/`0xfff90d` it reads to count 1 PPS edges).  That
is the General-Purpose Timer module, which the 68331 has alongside its
SIM and QSM (NXP's MC68331 page, <https://www.nxp.com/products/MC68331>)
and the 68332 lacks -- it has a TPU there.  The MC68331 User's Manual
(`third_party/motorola/MC68331UM.pdf`) places the SIM at $YFFA00 (Table D-3),
the GPT at $YFF900 with the port GP data register PORTGP at $YFF907
(Table D-2, D.5) and the QSM at $YFFC00 (Table D-13), where this image
finds them; bit 5 of PORTGP is the pin PGP5/OC3/OC1 (section 7.2).  Stefan
Hegnauer's description of the Z3801A's outer-oven circuit names the main
CPU as "U33 / MC68331" and the oven's control line as PGP5 (see
`ovens.md`).

The reset code at `0x2466e` sets the SIM up as follows (register
names and encodings from MC68331UM appendix D):

| Register | Value | Meaning |
| -------- | ----- | ------- |
| SYPCR `0xfffa21` | `0xcc` | SWE, SWP, HME, BME: software watchdog on and prescaled by 512, halt and bus monitors on (D.3.12) |
| SYNCR `0xfffa04` | `0xcf80` | W = 1, X = 1, Y = 15: f = f_ref · 4 · 16 · 8 (section 4.3.2): 16.777 MHz from the 32.768 kHz reference the manual's frequency tables assume (4.3.2, appendix A); EDIV 1, ECLK f / 16 (D.3.3) |
| PORTE0 `0xfffa11` | `0x40` | port E bit 6 high, the FPGA's PROGRAM line (`outputs.md`, "The FPGA bitstreams"); a cold start pulses it low and high (`0x22e30`), and the FPGA loader holds it low until INIT goes low (`0x32812` to `0x3285a`) |

and its chip selects so, from `tools/firmware/chip_selects.py`
(`restart.md`, "The chip selects"; block sizes from Table D-11, the
fields from Table D-12).  This is the Z3816A's map, and the Z3815A's
(below); the Z3801A, Z3805A and 58503A use another, `0x300000`
to `0x30ffff` one chip select, CS5, and the flash two banks, and the
Z3816A's boot code a third, which `chip-selects.md` gives with every
other image's:

<!-- chip_selects.py z3816a-4001 primary z3815a-4010 primary -->
Pins: CSPAR0 `0x2fff` at `0x24676`, CSPAR1 `0x02af` at `0x2467e`.

| Window | Select | Pin | CSBAR, CSOR; written at | Port | BYTE, R/W, DSACK | Device |
| ------ | ------ | --- | ----------------------- | ---- | ---------------- | ------ |
| `0x000000`--`0x07ffff`, 512 KiB | CSBOOT | 112 | `0x0006`, `0x6870`; `0x24686`, `0x2468e` | 16-bit | both, read, 1 wait | the ROM this image is |
| the same | CS6 | 121, PC3/ADDR19 | `0x0006`, `0x7070`; `0x246f6`, `0x246fe` | 16-bit | both, write, 1 wait | the boot ROM's own range, for writing it |
| `0x100000`--`0x10ffff`, 64 KiB | CS0 | 113, BR | `0x1003`, `0x6830`; `0x24696`, `0x2469e` | 16-bit | both, read, 0 wait | the RAM, read |
| the same | CS2 | 115, BGACK | `0x1003`, `0x5030`; `0x246b6`, `0x246be` | 16-bit | upper, write, 0 wait | the RAM, writes to the upper byte |
| the same | CS3 | 118, PC0/FC0 | `0x1003`, `0x3030`; `0x246c6`, `0x246ce` | 16-bit | lower, write, 0 wait | the RAM, writes to the lower byte |
| `0x200000`--`0x2007ff`, 2 KiB | CS8 | 123, PC5/ADDR21 | `0x2000`, `0x3bf0`; `0x24716`, `0x2471e` | 8-bit | lower, read and write, external | the DUART |
| `0x300000`--`0x3007ff`, 2 KiB | CS1 | 114, BG | `0x3000`, `0x7030`; `0x246a6`, `0x246ae` | 16-bit | both, write, 0 wait |  |
| `0x302000`--`0x3027ff`, 2 KiB | CS7 | 122, PC4/ADDR20 | `0x3020`, `0x6870`; `0x24706`, `0x2470e` | 16-bit | both, read, 1 wait | the word G is chosen by (`loop.md`, "τ and G") |
| `0x304000`--`0x3047ff`, 2 KiB | CS5 | 120, PC2/FC2 | `0x3040`, `0x7930`; `0x246e6`, `0x246ee` | 8-bit | both, read and write, 4 wait |  |
| `0x400000`--`0x401fff`, 8 KiB | CS9 | 124, PC6/ADDR22 | `0x4001`, `0x78f0`; `0x24726`, `0x2472e` | 8-bit | both, read and write, 3 wait | the checksummed block at `0x400080` |
| `0x500000`--`0x5007ff`, 2 KiB | CS10 | 125, ECLK/ADDR23 | `0x5000`, `0x7bf0`; `0x24736`, `0x2473e` | 8-bit | both, read and write, external |  |
| CPU space, interrupt acknowledge at level 2 | CS4 | 119, PC1/FC1 | `0xfff8`, `0x2bc4`; `0x246d6`, `0x246de` | 16-bit | lower, read, external; CPU space, IPL 2 | the interrupt acknowledge at level 2, as CS10 is in the Z3805A's map |

The boot code (`0x418` to `0x4d0`) writes CSPAR1 `0x03ab`, CSOR4 `0x7805`, CSBAR7 `0x3060`, CSOR7 `0x7070`, CSOR8 `0xb830` and writes no CSBAR10, CSOR10.

The Z3815A 4010's primary (`0x24b3e` to `0x24c06`) writes the same 26 values.
<!-- end chip_selects.py -->

The host port is the SCI, pSOS device 0 (`console.md`, "Getting to
it"): the I/O table the start-up copies from
`0x58670` gives device 0 the SCI's driver, whose initialization,
`0x2ed56`, creates `sciR` and `sciW`, though the names file seeds it
`duart_init` after the 58503A's, whose device 0 is DUART channel B.
The SCI's baud rate is f / (32 · SCBR), SCBR in SCCR0 at `0xfffc08`
(section 6.4.3.3).  `0x2e610` sets it from the setting byte at
`0x10261c`, which `0x2ed56` passes it (`0x2ed92`): 437, 218, 55 and 27
for settings 0 to 3, which at 16.777 MHz are 1200, 2405, 9533 and
19418 baud -- the manual's four rates, each within 0.7 %.  `0x2ed56`
then sets PE and PT in SCCR1 (`0xfffc0a`) from the byte at `0x10261d`:
no parity for 0, even for 1, odd for 2; for 3 neither, and the
port's polled writer sets bit 7 of each character (`0x2e688`).

The Z3816A image describes the design family; the 58503A's own code is
in `console.md`, "The 58503A image".

Two images came later: the Z3815A's (`z3815a-4010.bin`), whose GPS
engine is a Furuno GT-74 rather than an Oncore, and the 58503B's
(`58503b-1.01.04.bin`), rebuilt from a console dump of another owner's
unit; their provenance is in `third_party/NOTICE`.  Both are
checksummed as the Z3816A's is, a sum of words, not as the 58503A's two
lanes: each carries the Z3816A's routine, instruction for instruction,
at `0x45e` (`restart.md`, "The installer", "Boot check").  The
Z3817A's (`z3817a-3752.bin`), a timing module with no GPS engine of
its own, read from a bench unit's flash, came next
([`z3817a-3752.md`](z3817a-3752.md)), and a Z3805A whose engine is a
Furuno, 1.01.03, read from a unit's flash, last
([`z3805a-1.01.03.md`](z3805a-1.01.03.md)).  `interval.md`, `loop.md`,
`ovens.md`, `console.md` and `gps.md` each end with an "In every image"
section setting the images side by side, the seven before the Z3817A's
in each and the Z3817A's and the Z3805A 1.01.03's in some,
`restart.md`'s tables cover those seven, all nine images'
command trees are in `scpi/`, their console words in `pforth/` and the
seven Oncore images' message tables and request scripts in `oncore/`.

## Contents

- [The Z3805A 3543B in C: method and verification](rewrite.md), the
  front door to the decompilation, the hand-written C and its checks
- [The GPS receiver link](gps.md)
- [Oncore message tables](oncore/README.md)
- [The interval](interval.md)
- [The time-interval counter](counter.md), the Z3805A's FPGA counter
  as the firmware drives it
- [The disciplining loop](loop.md)
- [The ovens](ovens.md)
- [The debug console](console.md)
- [Restarting](restart.md)
- [Chip selects](chip-selects.md), every image's, generated from its
  reset code
- [Board files](../../boards/README.md), each model's board for the
  emulator's mc683xx core, its attachments checked against those maps
  (`make check-boards`)
- [Pulse, time-tag and output commands](outputs.md), and the FPGA
  bitstreams and their decode pipeline
- [The FPGA designs](fpga-comparison.md), decoded and simulated: the
  front door, comparing the six, then one file each:
  [Z3805A](z3805a-trace.md), [58503A/Z3801A](58503a-z3801a-trace.md),
  [58503B](58503b-trace.md), [Z3815A](z3815a-trace.md),
  [Z3816A](z3816a-trace.md), [Z3817A](z3817a-trace.md)
- [58503A 3633 against 3704](revisions.md)
- [58503A 3704 against Z3805A 3543B](58503a-3704.md)
- [Z3815A 4010 against 58503A 3704 and Z3805A 3543B](z3815a-4010.md)
- [Z3801A 3543 against Z3805A 3543B](z3801a-3543.md)
- [Z3817A 3752 against Z3815A 4010 and 58503A 3704](z3817a-3752.md),
  seeded, a second base for its Oncore code, sharing `common/`, every
  C function written by hand; its time references, Oncore link, what a
  feed must give it, oscillator link and loop constants
- [Z3816A 4001 against 58503A 3704 and Z3815A 4010](z3816a-4001.md),
  seeded from the 58503A, the Z3815A a second base, sharing `common/`,
  every C function written by hand; its host port and the types its
  export corrects
- [58503B 1.01.04 against Z3817A 3752 and Z3816A 4001](58503b-1.01.04.md),
  seeded, a second base for its Oncore code, sharing `common/`, every
  C function written by hand; its layout and chip selects
- [Z3805A 1.01.03 against 58503B 1.01.04 and Z3815A 4010](z3805a-1.01.03.md),
  a Furuno engine's Z3805A, seeded from the 58503B, the Z3815A a second
  base for its Furuno code and the Z3805A 3543B its installer's,
  sharing `common/`, every C function written by hand; its layout,
  GPS engine and EEPROM layout
- [The floating-point library](softfloat.md)
- [The C library](libc.md)
- [The real-time kernel](psos.md)
- [Structures](structures.md)
- [Modules](modules.md)
- [The firmware's own faults](quirks.md)

Other material: [the 58501A](58501a.md), an early prototype
relative of the 58503A contributed by its owner, apart from the
images above; the document is also published as a page,
[`58501a-prototype.html`](https://charlieh0tel.github.io/smartclock/58501a-prototype.html).

## Summary

- The reported interval is the mean of ten one-second readings, a
  single-precision float in seconds.  It changes every ten seconds.
- Each reading comes from an FPGA counter: a coarse count of 100 ns
  ticks plus an interpolator, with calibration terms applied.
- The firmware decodes the Oncore's negative sawtooth from the Time
  RAIM message and prints it on a status page.  No path was found from
  it into the interval measurement.
- A proportional-integral loop on the same ten-second mean steers the
  oscillator every ten seconds.  Both gains follow from a time constant
  τ and a gain G: proportional 1/(Gτ), integral 1/(4Gτ²).  τ defaults
  to 500 s in the Z3816A and 1000 s in the Z3801A, from a block of
  defaults in ROM; after power-up the loop starts at 150 s and
  lengthens by 5 s each update until it reaches τ.  Its phase input is
  the interval mean; no read of the sawtooth was found in it.
- A separate task fits a + b·t + c·ln t to 45-minute means of the
  EFC, up to 64 of them (48 hours); the loop adds the fitted slope to
  its integrator each update as predicted drift.  `startup_pll` sets
  its first EFC from the same curve.
- The firmware switches, not regulates, the outer oven of a
  double-oven oscillator: one port bit, set when the oscillator current
  has stopped falling and cleared only from the console.  No loop in
  either image drives a heater.
- The firmware carries a Forth interpreter that calls itself pForth,
  whose words include the loop's diagnostics.  It is a shell over
  compiled code: no word in the image is written in Forth.
- Every image carries the 59551A's pulse, time-tag and output
  commands, and stores or ignores their settings: the routine that
  would program the pulse is empty, and no 58503A image drives a
  second pulse channel, a pulse period or a time-tag input
  (`outputs.md`).

## What is not established

`hardware-investigations.md` lists what a bench would settle of the
following, and how.

- Whether the port's second open matters.
- Which of the FPGA's pins PE6 reaches.  The code makes it the FPGA's
  PROGRAM line (`outputs.md`, "The FPGA bitstreams"): an output (DDRE
  `0x40`, `0x2476e`), which the loader drives low with DONE (PF3) and
  holds low until INIT reads low ("FPGA INIT did not go low"), then
  raises before it waits for INIT high ("FPGA INIT did not go high";
  `0x32812` to `0x3285a`), and which a cold start pulses (`0x22e30`;
  `restart.md`).  A Low on DONE/PROGRAM and RESET together is how the
  XC3000 clears its configuration (`third_party/xilinx/xc3000.pdf`,
  Figure 20, 7-19), so the board files and the emulator (`fpga.rs`)
  take PE6 to be the part's RESET; that is inferred, not traced on a
  board.
- What 3704's PWMA pin, low while the holdover-recovery flag is set,
  is wired to (`loop.md`).
- Whether anything reaches the rest of the ROM defaults block by a
  computed address: no reader of it was found (`loop.md`, "τ and G").
- What the letters HQ stand for.  It is the predicted holdover
  uncertainty, in seconds, that `TUNCertainty:PREDicted?` and the
  status screen report (`loop.md`, "The fit").
- The console's `current drift = %.1e / day` (`0x2c3bf`) prints the
  float at `0x102bcc` times 5.4 × 10⁻⁸.  Nothing in the image writes
  `0x102bcc`, and it lies in the RAM the start-up code clears, so the
  word prints zero.
- What a Z380x engine does with `@@Ci` format 0, which the init
  scripts send and `VPCommands.pdf` does not define (`gps.md`,
  "Requests").
- What the Z3801A's `Oven` and `Secondary oven voltage` channels
  measure, beyond the ADC inputs and coefficients above.
- The units of the oscillator current: nominal 250 and limit 650 after
  a scale of 4.489 per ADC count.
- That `0xfff907` bit 5 reaches P2/8 is an owner's report of a Z3801A
  board, not traced here; how the Z3801A firmware's "Oven" and
  "Secondary oven voltage" values relate to the volts at P2/9 was not
  worked out.  The ADC part is settled by the bench's photos: U35 is a
  National ADC0838CCV on the Z3805A and 58503A boards
  (`hardware-investigations.md`, item 5).
- Which CPU32 part this is: the register map matches the MC68331
  manual's and the `0xfff900` block rules out the 68332, but the part
  name comes from an owner's description of the board, not the image.
  The Z3801A and Z3805A boards on the bench carry an MC68331CFC16 at
  U33 (`z3801a-main-board.jpg`, `z3805a-cpu-fpga-flash.jpg`); the
  58503A's was not photographed, and no Z3816A board has been seen.
- What drives bit 8 of the read-only port at `0x302000`, which
  chooses between the Z3816A's two values of G.  The image reads it
  once and examines nothing else in that block.  Bit 8 is bit 0 of
  the byte at `0x302000`, which on the 58503A's board is S1's
  position 1, measured (`restart.md`, "The switch byte at
  `0x302000`"); the Z3816A's board is not checked.
- That the SCI is the port wired to J3: the firmware's SCPI port is the
  one it creates `sciR` and `sciW` for, but the board was not traced.
- What drives the 59551A's PORT 2.  DUART channel B, idle here, is the
  device a single-port unit would leave spare, but no image of a
  59551A's firmware is at hand.
## Checked as far as it goes

Not pursued further, each with the limit of what was checked.

- The sawtooth is displayed and not applied in every image: the only
  reader of the field is the Time RAIM page (`gps.md`, "Where the
  sawtooth goes").  A sweep cannot see a reader that steps a pointer
  through the record or copies it whole.  Recording the 1 PPS
  interval against the displayed sawtooth would settle it.
- The restarts after `0 crash` and `4 crash` on the bench Z3801A were
  warm, so neither an external nor a power-up reset, and the fault
  path they reach spins with interrupts masked, which starves the
  watchdog (`restart.md`, "The watchdog").  Which internal reset it
  was is in RSR, which the reset code stores nowhere and the pForth
  debug console, in user mode, reads as zero; reading it takes
  supervisor access, such as the CPU's background debug port on an
  open board.  On the bench 58503A that port, J12, read RSR `0x20`,
  SW alone, after a watchdog reset, and `0x10`, HLT alone, a
  halt-monitor reset, after the restart from a breakpoint exception
  (`../hardware-investigations.md` item 7); the Z3801A's crashes were
  not read.
- The DUART's command registers are written fast enough apart.  The
  SCC68692's data sheet (`third_party/philips/SCC68692.pdf`, 2004 Mar
  03) asks "at least three edges of the X1 clock between writes" to
  the same command register (AC characteristics, note 5, page 8), and
  that "access to the upper four bits of the command register should
  be separated by three (3) edges of the X1 clock" (CRA, page 15; the
  miscellaneous commands, page 13): three edges, a period and a half,
  407 ns at 3.6864 MHz, not three periods (814 ns).  The six images
  that drive a 68681 (not the 58503B, whose part at `0x200000` is
  written 3 and read at `0x200002` on a synchronous select,
  `chip-selects.md`) write a command register twice with nothing
  between in 79 places, 15 in the Z3805A 3543B, all from ROM: two
  `move.b #imm,(xxx).l`, 8 bytes each, reset receiver then
  transmitter (`0x20`, `0x30`; `duartb_loopback_check` at `0x1ec88`,
  `duartb.c`'s end), transmitter then MR pointer (`0x30`, `0x10`;
  `duart_early_init` at `0x1ecf6`), or, the lower bits only, receiver
  then transmitter disabled (`0x02`, `0x08`; `duart_stop` at
  `0x1ebbc`, `0x1ebcc`); any other two writes to one
  register have more code between.  Counted at 16.777 MHz (59.6 ns a
  clock), assuming of the CPU32's pipeline, whose reference manual
  (CPU32RM) is not in `third_party/`, only that at most two of the
  second instruction's four words are fetched before the first one's
  write: the other two are fetched between the writes, each a bus
  cycle of at least three clocks (MC68331UM 4.5.1) and one wait state
  (CSORBT and CSOR1, DSACK `0001`), 8 clocks, 477 ns, more than three
  edges.  With all four fetched between, 16 clocks, 954 ns, it is more
  than three periods too.  The write itself is not counted: CS8 takes
  external DSACK in every map these writes run under, and if U3's
  DTACKN is that DSACK (`../hardware-investigations.md` item 21), each
  write lasts until DTACKN, two rising X1 edges after /CS (Figure 5,
  page 19), which only adds to the gap from one write's latching edge
  to the next.  The installers, packed in the image, were not swept;
  under the Z3815A's and Z3816A's boot map, where CS8 is synchronous
  (`chip-selects.md`) and SYNCR's EDIV makes ECLK f / 16 (D.3.3), each
  access is its own 954 ns E cycle (Table A-8).

## The checks in CI

`.github/workflows/firmware.yml` runs the firmware's checks for the
eight images on every pull request and push to `main`, and when run by
hand (`workflow_dispatch`), jobs of their own beside
the Rust CI so that each fails alone: `make check-format-c`,
`check-types`, `check-module-figures`, `check-scpi-tree`, `check-scpi-figures`,
`check-pforth-words`, `check-figure-anchors`, `check-image-diff`, `check-status-register`, `check-chip-selects`,
`check-address-tables`, `check-boards`, `check-loop-trace`, `check-loop-constants`, `check-loop-gain`, `check-gps-fields`, `check-libc`,
`check-fpga-decoder`, `check-magic-numbers`, `check-comment-addresses`,
`check-common`, `check-plain-names`, `check-exports`,
`check-ghidra-export`, `check-rename-functions`, `check-unchanged-verdicts`,
`check-rom-pointers` and `check-alone`, both without `IMAGE`, the second compiling each
hand-written `.c` of every image's export alone after the export's
declarations and headers (`rewrite.md`, "Shared C"), `check-decompiled`,
`check-link`, which fails if an image does not link from its
hand-written C and assembly alone, every function required (`rewrite.md`, "Hand-written
C"), and `report-decompiled`, which fails if any function fails and checks
the figures this document, `rewrite.md`, `58503a-3704.md`,
`z3801a-3543.md`, `z3815a-4010.md`, `z3817a-3752.md`, `z3816a-4001.md`,
`58503b-1.01.04.md`, `z3805a-1.01.03.md` and the top `README.md` give from each image's
function check -- the user-mode and console counts, the agreeing,
known, skipped and failed functions, the agreeing ones' cases and the
functions touching the status register --
and from its link check against the report it writes and the link
check's summary, so that every function agreeing is
checked in public.  All but `report-decompiled` run in three jobs
beside it, each set up alike: `image-diff`, `check-image-diff` alone,
the longest; `common-gps-fields`, `check-common` and
`check-gps-fields`, the next longest; and `other-checks`, the rest, so
that the run takes about as long as `check-image-diff`.
`IMAGE=z3805a-3543b` is set for the three;
`check-types`, `check-scpi-tree`, `check-magic-numbers` and
`check-decompiled` run again with `IMAGE=58503a-3704` and
`IMAGE=z3801a-3543`, `IMAGE=z3815a-4010`, `IMAGE=z3817a-3752`,
`IMAGE=z3816a-4001`, `IMAGE=58503b-1.01.04` and `IMAGE=z3805a-1.01.03`, and
`check-link` runs without `IMAGE`, for the eight,
as many images at once as the runner has CPUs (`make -j"$(nproc)"`;
`rewrite.md`, "Reproducing"), and `report-decompiled` in a job for each
of them, the firmware Makefile's `REPORTED_IMAGES` (`make
reported-images`), each failing if any of its functions fails
(`58503a-3704.md`, `z3801a-3543.md`, `z3815a-4010.md`,
`z3817a-3752.md`, `z3816a-4001.md`, `58503b-1.01.04.md` and
`z3805a-1.01.03.md`, "The function check").  An unfinished image (the
firmware Makefile's `UNFINISHED_IMAGES`, none now) has its function
check run without a link check, its figures checked any failed
functions among them (`report_figures.py --unfinished`), until its link
check passes.  `check-image-diff`
checks every diff the firmware Makefile's `IMAGE_DIFFS` lists, each
seeded image's against its base and the others its document reads,
the seeded images' names, the 58503A's document's figures and the
candidate bases' tables of the later images' documents
(`tools/firmware/base_figures.py`);
`check-comment-addresses` checks the addresses their C's comments
cite; and `check-common`, after its own tests, the shared C, `common/`,
each `common/types/` header some images leave out, each function's
callees in each image's code against its C's, and that the
seeded images' `check-layout.c` assert their layouts at their own
addresses, which its rule 2 compares, and the figures of what
`common/` holds that the documents quote, and `common-copies.tsv`, the
functions two or more images' own C defines, which
`check-common-copies` checks alone (`rewrite.md`, "Shared C");
`check-plain-names` that no function is named for an image
(`rewrite.md`, "The rewrite"); `check-exports` that each export's
`rewritten in` comments, sidecar and includes are what a fresh export
would write of the hand-written files, its `.set` runs are in name
order, and its sidecar's names and notes
what it would write of the names files (`rewrite.md`, "Shared C");
`check-ghidra-export` the Ghidra export tool's own tests, and each
image's export block against the command `make ghidra-export` runs
(`rewrite.md`, "Reproducing");
`check-rename-functions` the rename tool's own tests (`rewrite.md`,
"The rewrite"); `check-unchanged-verdicts` the tests of
`check-unchanged`'s verdicts (`rewrite.md`, "Reproducing"); and
`check-rom-pointers`, for every image with an export, that each ROM pointer of its hand-written C, a
literal cast to a pointer or an operand where its copy of a function
differs from a base's, points at what the image holds there, not at
what the C was copied from, its exceptions each a row of the image's
`rom-pointer-allow.tsv` (`rewrite.md`, "The verification").
`check-chip-selects` reads every image's reset code (`restart.md`,
"The chip selects"), and `check-boards`, which needs only Python,
checks every board file's chip-select attachments, and the FPGA's
`wait_states`, against the maps its images' reset code programs
(`boards/README.md`, "Checking").  `check-address-tables` fills each
table between an `address_tables.py NAME...` marker and its end
marker, a row a name and a column each image's address for it from its
`names.tsv`, `--` where it has none, a column past the images' kept by
hand, and fails on drift, on a name no image has and on a marker
without its end (`tools/firmware/address_tables.py`; `make
address-tables` rewrites them; `softfloat.md`).  None of
these targets builds the workspace; the workflow's separate `emulator`
job builds the emulator.
`other-checks` also runs `make board-atlas`, `make block-diagram` and `make
coverage`, which need only Python: the board atlas, the block diagram
and the coverage by model built from their data, and every file and
section that data cites checked.
`check-loop-trace` runs both images' own
`startup_pll` and `pll_normal` on synthetic readings, the
routines that reach outside the loop's arithmetic stood in for
(`tools/firmware/loop_trace.py`), and fails if the traces
`crates/smartclock/tests/loop_firmware.rs` replays against `loop.md`'s
update law are not what the images give.  `check-loop-constants`
reads each τ, startup constant, G and holdover-recovery threshold
that `loop-constants.json` cites from its image, and fails if they
disagree, or if the tables made from that file in `loop.md` and
`docs/pages/loop.html` are not what it gives
(`tools/firmware/loop_constants.py`).  `check-loop-gain` does the same
for where each image's G comes from and whether the EEPROM's
calibration block can change it, `loop-gain.json`, and decodes every
unit's EEPROM in `third_party/firmware/images/eeprom/` by its image's
rules for the tables' last column (`tools/firmware/loop_gain.py`).  `check-gps-fields` runs each
Oncore image's own message decoders, notes the bytes of
each message they read and where they store them, scans the image for
the functions that read them there, and fails if `gps-fields.tsv`, the
fields of every message the GPS engine model speaks, names other
images as a field's readers or a command's senders or gives a field
another use, if `gps-field-uses.tsv` does not say what each such
function does with the field, if its rows do not tile a
message, or if the list of gaps in `gps.md` is not what it gives
(`tools/firmware/gps_fields.py`; `gps.md`, "The fields").
`make check-fpga-decoder`
decodes the FPGA test designs' bitstreams, which XACT built from LCAs
written for the purpose, and checks each decode against XACT's routed
LCA (`outputs.md`, "Netlists"), and `make -f tools/fpga/Makefile
check` checks each FPGA design's decode, netlist, structure and fast
simulation against `tools/fpga/ref`, and that the explainer and detail
pages render (`fpga-comparison.md`, "Reproduce"); both need node and clone
the XC3000 viewer at its pinned commit.  `make check-libc` runs each C
library routine `libc.md` marks run at its Z3805A 3543B address and
fails if one disagrees with C's (`tools/firmware/libc_check.py`).

A job for each FPGA image, `readings`, runs its long runs, `make
-f tools/fpga/Makefile check-readings-of-IMAGE`, beside the rest: each
run's readings against `tools/fpga/ref`, the figures the traces quote
(`fpga-comparison.md`, "Reproduce").  A run takes minutes a simulated
second, so a job may take hours, and a pull request never runs them or
waits on them.  A push to `main` runs them where anything they read
changed since the commit before it, `tools/fpga/` or a bitstream
(`tools/ci/readings-needed BASE` decides, and holds their list), and a
run by hand always.

A further job, `emulator`, runs `make emulator` beside the others:
smartclock-emu on mc683xx, its clippy and every test
([`emulator.md`](../emulator.md)); then `make emulator-slow`, the
tests ignored as too slow unoptimized, the temporary holdovers.  It
builds the tests in the `checked` profile (`EMULATOR_PROFILE=checked`),
optimized with the debug assertions and overflow checks kept, and keeps
the dependencies' build between runs in rust-cache's cache only, never
as an artifact.  The Unicorn core, frozen, is not built in CI.  On a
pull request it and `emulator-wasm` run only where anything they build
or read changed against its base, as `report-decompiled` does (below):
`tools/ci/emulator-needed BASE` decides, and holds their list.

On an `ubuntu-26.04` runner each of the three installs `gcc-m68k-linux-gnu` (gcc 15),
`binutils-m68k-linux-gnu`, `clang-21`, which `check-magic-numbers`
parses the C with, and the FPGA checks' Icarus Verilog, Yosys and
poppler-utils, from the archive and uv 0.13.2 through
`astral-sh/setup-uv`, whose cache holds mc683xx 0.9.1 and Capstone
5.0.9, each tool's inline dependencies, pinned in the scripts, keyed
on `tools/firmware/*.py`.  26.04,
not 24.04, for gcc 15, the one the C is developed with; 24.04's gcc 13
gives the same figures.  It did not until the C stopped depending on
what gcc happened to do: the condition codes before an asm statement
(`quirks.md`, `set_interrupt_mask`), a local never set
(`fit_quality`), and the stack a pForth word's printing takes, which
reached the console's data stack (`libc.h`'s `libc_doprnt`).  The
function check measures the C as a given gcc compiles it, so a gcc
that changes its code can change the figures.  clang-format is
`clang-format-21`, named through `CLANG_FORMAT`: 19, 20 and 21 format
the C alike, and 18 formats three of the files otherwise.  `checks`,
the required check, passes only if `image-diff`, `common-gps-fields`,
`other-checks`, the emulator's two jobs, every image's
`report-decompiled` and every FPGA image's `readings` pass, each
skipped only where its guard said so, as `readings` always is on a
pull request.

Not on a branch's own pushes: a branch with a pull request ran the job
twice for each push, once for the push and once for the pull request,
at once.  A branch without a pull request is checked only when run by
hand, from the Actions tab or `gh workflow run firmware.yml --ref
BRANCH`, or once a pull request is opened.

So `report-decompiled` runs on a pull request only where anything it
reads changed, but always on a push to `main` and when run by hand.
`tools/ci/report-decompiled-needed BASE` decides, and holds the one
list of what it reads: `third_party/firmware/`, the vendored gcc
source of its libgcc (`third_party/gcc/`), `tools/firmware/`, whose
scripts pin their Python dependencies, `tools/documents.py`, which
finds the sentences whose figures it checks (`rewrite.md`, "Where the
figures are found"), both Makefiles,
`firmware.yml`, which pins the toolchain and uv, and the script
itself; not the documents.  A change to them alone runs
`check-figure-anchors` in `other-checks`, which finds every sentence
`report-decompiled` checks once where it looks, and that every scope
the documents open is one a check reads, without a report; `main`'s
full run checks the figures.  It prints `run=true` or `run=false`, to `$GITHUB_OUTPUT` too, and why; with
nothing changed against `BASE`, the images' jobs are skipped, `checks`
passes, and a notice says so.  The workflow passes a pull request's base,
whose history the checkout fetches; a base not found runs it.  A push
to `main` and a run by hand skip the script and run `report-decompiled`
in full: `main`'s full run is the backstop for an input missing from
the list, and for what changed outside the repository since the pull
request's run, the runner image, the archive's toolchain and the Python
dependencies.  A local run of CI, which replays the
workflow's steps, guards the step with the same script:

    tools/ci/report-decompiled-needed --merge-base origin/main | grep -qx run=false \
        || make -j"$(nproc)" report-decompiled IMAGE=
