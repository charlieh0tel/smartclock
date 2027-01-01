# The firmware in C: method and verification

The firmware (CPU32, MC68331) as hand-written C, and how that C is
checked against the image; the figures below are the Z3805A 3543B's.
Each step is detailed elsewhere; this says what each is and where.

## In short

- Every C function in the Z3805A 3543B's ROM, and in the installer it
  unpacks into RAM, has been rewritten by hand as readable C, starting
  from Ghidra's decompilation.  The routines that are not C (the pSOS
  and pForth kernels, exception entries, soft-float register routines)
  are kept as the image's own assembly, reassembled byte-identical.
- That none is missing is a link's result, not a count: `make
  check-link` links the image from the hand-written C and the assembly
  alone, the decompiled C left out, every function required (below,
  "Other checks").  The Z3805A 3543B's link requires all 2042 of its
  functions and finds each defined: 1556 by hand-written C, 474 by
  assembly and 12 as another routine's name.
- Each hand-written function is run on mc683xx's CPU32 beside the image's own
  copy, from the same state, and must leave the same results, RAM,
  registers and device and kernel calls, in the same order.  1312 of
  the primary's functions agree, 6 differ for known reasons, none
  fail; the installer's 238 agree.
- It is a checked reading of the firmware, not a replacement for it:
  it does not build a flashable image, and it has never run on a board.
- Reproduce with `make check-decompiled` and `make report-decompiled`;
  no Ghidra needed.

## Scope

- Hand-written: 1318 of the primary's functions and 238 of the
  installer's (`third_party/firmware/images/z3805a-3543b.bin`), a file to a
  module.  Kept as the image's instructions, reassembled and checked
  byte for byte: 474 routines -- the pSOS kernel's, the pForth
  kernel's 183, the exception entries, the soft-float library's
  register routines.  Left as the decompiler's: 12 thunks, each a
  branch Ghidra takes for one.  No C is left as the decompiler's, as
  the link check finds ("In short"); the last, `installer_cpu_register_test`, an unreferenced `rts`, is
  `common/`'s.
- Not buildable or flashable.  The C is compiled as one translation
  unit with the export, and the installer's copies share static bodies
  with the primary's through headers, which the real installer, alone
  in RAM, could not.
- The decompiler's C is kept beside each assembly routine under
  `#if 0`; a function written by hand has a one-line marker in its
  place, and the sidecar lists its reading's calls.
- The firmware's faults are reproduced, not fixed
  ([`quirks.md`](quirks.md)).

The compiler is not identified; its calling convention, read from the
image's 5125 calls, matches no documented one (`char` and `short` in
2-byte stack slots, value at the slot's start; "The calling
convention", below).
Hence the target is C checked by execution, not a byte-identical
rebuild.

## The pipeline

Each image's work lives in
[`third_party/firmware/analysis/z3805a-3543b/`](../../third_party/firmware/analysis/z3805a-3543b/),
beside the image.

| File | What it is |
| ---- | ---------- |
| `names.tsv` | every established name, each row citing its note, with prototype or type and calling convention (`kind`, `confidence`, `in`/`out` registers, `preserves`, `returns=ccr`, ...) |
| `smartclock.h`, `check-layout.c` | structures and enums, `<stdint.h>` types, packed; `make check-types` fails on any size or offset not the image's ([`structures.md`](structures.md)) |
| `scpi-tree.tsv`, `installer-scpi-tree.tsv`, `handlers.txt` | the SCPI trees' records and handlers, from `smartclock-cli dump-scpi` |
| `results.tsv`, `modules.tsv` | names for call results; each function's module ([`modules.md`](modules.md)) |
| `untyped.tsv` | ROM that is neither code nor typed data |
| `decompiled/` | the export: `z3805a-3543b.c`, the conventions sidecar `.conventions.jsonl`, `.symbols.ld` |
| `rewritten/` | the hand-written C |

Image-independent headers (MC68331 modules, 68681 DUART, kernel
signals) are in
[`third_party/firmware/include/`](../../third_party/firmware/include/).

The Ghidra scripts, [`tools/ghidra/`](../../tools/ghidra/), run in
order over the image imported raw at 0 as `68000:BE:32:CPU32`
(below, "Decompiling with Ghidra").

## Note on the disassembly

A node of the SCPI tree is a record whose long at +0 points at its
keyword -- stored as the short form, a NUL, and the rest of the long
form -- whose long at +4 points at its child list in `0x59000` to
`0x5b000`, and whose handler is the long at +18 (common commands such
as `*IDN?` keep theirs there too).  A node's parent is the node whose
child list holds it, which is how the paths above were resolved.

Ghidra resolves the table address of this compiler's switch idiom,
`move.w (d8,PC,Dn*2),Dn` followed by `jmp (d8,PC,Dn)`, twelve bytes
late.  The table starts at the `jmp`'s base, and offsets are taken
from there.  Case bodies reached only through such a table stay
undisassembled until disassembly is forced at the resolved targets.

## The calling convention

Read from the Z3805A 3543B image's 5125 calls.  No compiler banner is
in the image, but the convention is the one HP documents for its B3640
compiler ("The compiler", below).

**Observed.**

- Arguments are pushed right to left and the caller pops them, often
  two calls' worth at once (`lea (n,SP),SP`).  No `rtd` appears.
- A long, pointer or float argument takes 4 bytes and a double 8;
  a `char` is pushed with `move.b` (926 times) and a `short` with
  `move.w` (337), each in a 2-byte slot, and the argument after it
  starts 2 bytes on.  The 68000 keeps SP even, so `move.b -(SP)`
  drops it by 2 and stores the byte at the new, even address: the
  value is in the slot's first byte, the high byte of the word, and
  the callee reads it there (`tst.b (0xc,A6)`).
- Calls to the variadic functions (`printf`, `sprintf`,
  `debug_printf`, ...) push no byte or word at all: 342 longs and 384
  addresses.  A float passed to one is first converted to double.
- Results come back in D0, a double in D0:D1, and a `char` result is
  used straight from D0's low byte.  A float or double result is in
  D0 or D0:D1 too: there is no FPU.
- Functions save D2--D7 and A2--A4 when they use them, and keep A6 as
  the frame pointer (`link A6`); D0, D1, A0 and A1 are scratch.

**Against the documented conventions.**  The System V m68k ABI, which
GCC and LLVM follow and Ghidra's 68000 convention models, promotes
every `char` and `short` argument to a 32-bit `int` in a 4-byte slot
([M68k LLVM ABI notes](https://m680x0.github.io/doc/abi.html), [LLVM
M68kCallingConv.td](https://cgit.freebsd.org/src/tree/contrib/llvm-project/llvm/lib/Target/M68k/M68kCallingConv.td),
[GNUPro m68k calling
conventions](https://users.informatik.haw-hamburg.de/~krabat/FH-Labor/gnupro/7_GNUPro_Embedded_Development/embCalling_conventions_for_m68k.html)).
GCC's `-mshort` aligns stack arguments to 2 bytes but makes `int` 16
bits ([GCC M680x0
options](https://gcc.gnu.org/onlinedocs/gcc-4.1.2/gcc/M680x0-Options.html)).
The classic Mac 68K convention also uses 2-byte slots, but puts a
single byte in the slot's low half, the pad byte most significant
([Apple, Classic 68K Stack Structure and Calling
Conventions](https://dev.os9.ca/techpubs/mac/runtimehtml/RTArch-132.html)).
None of these matches.  HP's own 68000-family C compiler does: its
manual (`third_party/hp/B3640-97001.pdf`, release A.04.00, 1994;
pages are its printed numbers) passes a prototyped `char` or `short`
unwidened (pages 37 and 38), pushes a `char` with `MOVE.B` and pops
two calls' arguments with one `ADDQ.L #6,A7` (figure 4-5, page 75),
widens unprototyped arguments (page 67), returns in D0 or D0:D1 with
D0, D1, A0 and A1 its working registers and A6 its frame pointer
(table 4-1, page 77), and keeps register variables in D2--D7 and
A2--A4 (page 78).

**What it must be.**  The rest is inference from the above.  `int` is
32 bits: the variadic calls promote a `char` to a long, which is the
default argument promotion to `int`, and a float to double.  A call
with a prototype in scope does not promote: ANSI C converts a
prototyped argument as if by assignment to the parameter's type and
does not require widening it, and this compiler passes the parameter's
own size, rounded up to the 68000's 2-byte stack granule.  So the
convention is "ANSI with narrow prototyped arguments": the function's
declared types decide each slot -- 2 bytes for `char` and `short`, the
value at the slot's start; 4 for `int`, `long`, pointers and `float`;
8 for `double` -- and an unprototyped or variadic call falls back to
the default promotions.  A `char` result is not extended, so the
caller extends it if it needs to.  The manual copies a structure
argument onto the stack, its last long first (figure 4-3, page 71), as
the image passes `oncore_date_pack` its 4-byte one, in one `move.l`
(`0x43f40`).  A structure result of up to 8 bytes comes back in D0:D1,
as `div`'s does (`libc.md`); a larger one goes through a pointer the
caller pushes after the arguments, the first then at 12(A6) (pages 66
and 68), and none has been found in the images.

**The compiler.**  The images are consistent with the B3640 and its
libraries, but the release is unidentified.  Their floating-point
routines have its run-time library's register interfaces and entries
(`libc.md`; chapter 11, pages 272 to 289), and every image's
exception messages name them, `ftoi()` to `uitof()`, in its form
`fp <error>: <function>` (page 267).  The exit message, "Prog end,
returned ", is its `_exit`'s (page 235); `strlen`, `strcpy` and
`strcmp` are expanded in line, the three it names (page 104); `atexit`
holds 32 functions (page 144); `frem`, an HP extension (page 153), is
in the math library's name table; a structure is copied by `MOVE.L
(A1)+,(A0)+`, in a `DBF D1` loop or unrolled, as figure 5-1 (page 99)
shows; and a sparse `switch` is a binary search ending in short runs
of compares, as page 96 says (the Z3817A 3752's `0x21690`).  Three
points depart from the manual: `qsort` keeps its comparator in a
static (`libc.md`), though table 6-1 (page 126) does not list it as
not reentrant; the 58503A 3704's float divide is not always nearest
(`softfloat.md`); and where the manual drops LINK only from a function
without parameters or automatics (page 67), the images, like its
figures 4-4 and 4-5, also drop it from some with parameters, which
they address from A7 (the Z3817A's `0x21690` again), yet keep
`link A6,#0` in others (`round_shift_right`, `0x12206`).  The first
two are the A.04.10 library's too, its code the same (below).  No image
holds a version string: the compiler's `MKT:@(#)` line is an
assembler comment (figure 4-3).  A check against the
real A.04.10 compiler confirmed the calling convention: it pushes a
`char` in the slot's high byte, promotes variadic arguments, returns an
8-byte structure in D0:D1 and addresses globals by absolute long, all
as the images do.  The float math names in the exception messages,
`acosf` to `fremf`, are strings in the trap handler's tables, which
A.04.10 ships too.  That handler's code is A.04.10's byte for byte,
relocated addresses aside; only its three `?????` padding strings are
spaced differently.  Most of the library is A.04.10's too, in all
eight images: the whole floating-point runtime and most of the C and
math library are its CPU32 library's, and `memcpy` is its assembler's
library's.  A few routines differ only by a frame's size or a NOP,
`memcmp` and `strncmp` in their source, and `fabs`, `frexp` and `modf`
are in no A.04.10 library (`libc.md`, "Against release A.04.10").

So the images' library is close to A.04.10's but is not the one it was
released with.  **Inferred**: the frames and the NOP are the
compiler's doing, so another release compiled those routines, probably
a little earlier, since A.04.10's `strncmp` has a test the images'
lacks.  Which is still not known, and the routines that are the same
say nothing of it.  Motorola's VP Oncore firmware shows the same
convention, `switch` code and floating-point entries, without the
library's messages
([oncore-vp](https://github.com/charlieh0tel/oncore-vp/blob/main/docs/memory-map.md),
"Compiler"), so the compiler was not only HP's own divisions'.

Ghidra cannot model this convention: its 68000 language justifies a
small value to the end of its slot, a property of the language, not of a
convention a program can add.  Hence `SmartClockStackParameters.java`,
below, which pins each argument's bytes in custom storage.  A pointer's
prototype cannot carry custom storage, so a call through one -- the
self-test tables at `0x18458` and `0x17fe0`, the measurements
`dac_search_bisect` and `dac_search_step` are given -- passes its `char`
as `char_slot` (the image's `smartclock.h`), a 4-byte structure whose
first byte, its value, lies where this compiler puts a `char`'s, at the
slot's start, for Ghidra and gcc alike; gcc pads a 2-byte one to the
slot's end.  The routines called that way take it too, and a `call` row
gives each such call its callee's prototype.  Where the hand-written C
calls the image's own routine through a pointer and keeps its
prototype, it lays the slots itself: the GPS task's argument encoders,
from `oncore_messages` (`0x4f9c4`), take the index and the output
pointer as one structure at the 2-byte slot's start
(`gps_requests_encode`); and a port's echo, which holds the image's
`drtb_putc` or `sci_putc` where the image's reconfiguration stored it
(`0x1dd54`) and gcc's where the C's did, is given its character at both
ends of a 4-byte slot (`duart.h`, `duart_echo_slot`), where either
copy reads it.

## Decompiling with Ghidra

Six GhidraScripts in `tools/ghidra/` take an image imported raw at
address zero as `68000:BE:32:CPU32` to C, under `analyzeHeadless
-postScript` or [ghidra-mcp](https://github.com/bethington/ghidra-mcp)'s
`run_ghidra_script` (7.0.0, at `cf8b12d`), and a seventh,
optional, surveys what they leave untyped.  Each is meant to be
run again over its own earlier output; their dry-run modes cover only
part of what they change.  In order, their arguments the export's
block's (below, "Reproducing"):

1. `SmartClockSetup.java`.
2. `SmartClockInstaller.java RECORDS ENTRY`, the installer's packed
   records and the entry the boot code jumps to, each image's values;
   the Z3805A 3543B's (`restart.md`, "Forced installer entry with an
   unusable primary").
3. `SmartClockSetup.java` again, now over the installer too, with the
   image's `smartclock.h`, `mc68331.h` and `mc68681.h` (`types=`), its
   `names.tsv`, and its `scpi-tree.tsv` and `installer-scpi-tree.tsv`
   (`names=`), which
   `make scpi-tree` makes (the SCPI trees' records, and the
   installer's handlers),
   its `handlers.txt` (`scpi=`), which `make handlers`
   writes from `smartclock-cli dump-scpi --handlers IMAGE`, and
   `docs/firmware/pforth/IMAGE.txt` (`pforth=`).
4. `SmartClockForth.java`.
5. `SmartClockStackParameters.java`.
6. `SmartClockFormatStrings.java`.
7. `SmartClockExportC.java`, into `decompiled/IMAGE/IMAGE.c`, with the
   headers whose `#define`s it copies (`defines=`), `results.tsv`
   (`results=`) and the folders of hand-written C (`rewritten=`),
   `common/` for an image that shares it.  An image that does not share it yet but
   calls the routines its headers bind takes
   `headers=third_party/firmware/rewritten/common` before its own
   folder: the export includes common/'s headers and bindings and none
   of its C (no image takes it now).  `without=NAME`
   leaves out the file of that name from those folders: a header, for
   an image without the device its routines drive, whose registers they
   name, `without=duart.h` for one with no DUART (the 58503B 1.01.04,
   `58503b-1.01.04.md`); or a file of `common/`'s C every function of
   which the image lacks (below, "Shared C", "A file for some
   images").

Each path is from the repository's root, and IMAGE is the image's
name, `z3805a-3543b`: its folder, `third_party/firmware/analysis/IMAGE/`, beside
`IMAGE.bin`, holds everything that image's work is.  The 58503A
3704's folder, `third_party/firmware/analysis/58503a-3704/`, holds the same:
its `names.tsv` and `modules.tsv`, seeded from the Z3805A's through
`image_diff.py`'s matches (`58503a-3704.md`, "Method"; the names file's
header gives the rules) and then named and typed from the 58503A's own
code, its `handlers.txt`, SCPI trees, `smartclock.h`, `check-layout.c`
and `results.tsv`, its export, from a bare import as above with the
58503A's inputs (`58503a-3704.md`, "The export"), and its
`rewritten/`, begun as the Z3805A's and written to the 58503A's code,
with its SCPI trees' C, which `make scpi-tree IMAGE=58503a-3704` writes
as it does the Z3805A's; the C the images share lies in
`third_party/firmware/rewritten/common/` (below, "Shared C").  `make
image-diff` regenerates the matches, the TSV `58503a-3704.md`
describes, that document's figures and, through `make seed-names`
(`tools/firmware/seed_names.py`), the 58503A's seeded `names.tsv` and
`modules.tsv`; `make check-image-diff` fails while any is stale.  The
Z3815A 4010's folder,
`third_party/firmware/analysis/z3815a-4010/`, is seeded the same way from the
58503A's ([`z3815a-4010.md`](z3815a-4010.md)), its `rewritten/` the
bindings, its trees' C and the C written by hand, beside
`common/`, the rest the decompiler's reading; the Z3801A 3543's,
`third_party/firmware/analysis/z3801a-3543/`, from the Z3805A's
([`z3801a-3543.md`](z3801a-3543.md)), its `rewritten/` the Z3805A's
own C less the SCI's, beside `common/`, which it shares.  The Z3817A 3752's, `third_party/firmware/analysis/z3817a-3752/`, is
seeded from the Z3815A's and, for the Oncore code the Z3815A has no
counterpart of, from the 58503A's as its second base
([`z3817a-3752.md`](z3817a-3752.md)), its `rewritten/` the types, begun
as the Z3815A's and corrected where its export shows otherwise, its
SCPI trees' C and its own C, written from the bases' copies and the
decompiler's reading, beside `common/`, which it shares.  The Z3816A 4001's,
`third_party/firmware/analysis/z3816a-4001/`, is seeded from the 58503A's
and, for what the 58503A has no counterpart of, from the Z3815A's
([`z3816a-4001.md`](z3816a-4001.md)), its `rewritten/` the
58503A's types, corrected where its export shows otherwise, its SCPI
trees' C and its own C, written from the bases' copies and the
decompiler's reading, beside `common/`, which it shares.  The 58503B
1.01.04's, `third_party/firmware/analysis/58503b-1.01.04/`, is seeded
from the Z3817A's and, for what the Z3817A has no counterpart of, from
the Z3816A's as its second base ([`58503b-1.01.04.md`](58503b-1.01.04.md)),
its `rewritten/` the Z3817A's types, copied and corrected for the
records its export needed, its SCPI trees' C and its own C, written
from the bases' copies and the decompiler's reading, beside
`common/`, which it shares.  The Z3805A 1.01.03's,
`third_party/firmware/analysis/z3805a-1.01.03/`, is seeded from the
58503B's and, for what the 58503B has no counterpart of, its Furuno
code among it, from the Z3815A's as its second base
([`z3805a-1.01.03.md`](z3805a-1.01.03.md)), its installer from the
Z3805A 3543B's, whose installer it is, its `rewritten/` the 58503B's
types, corrected where its export shows otherwise, its SCPI trees' C
and its own C, written from the bases' copies and the decompiler's
reading, beside `common/`, which it shares.  A change to the Z3805A's `names.tsv`,
`modules.tsv` or export regenerates them with `make image-diff` in the
same commit, and the 58503A's tree rows, which its names file shapes,
with `make scpi-tree IMAGE=58503a-3704`; a seeding rule or exception is changed in
`seed_names.py`, not in a row.  The make targets
that check and generate it are `third_party/firmware/Makefile`'s, which
runs alone, `make -C third_party/firmware TARGET IMAGE=z3805a-3543b`,
for every image without `IMAGE=` (but `check-link` and
`report-decompiled`, which run for the seven reported images, at once
under `make -j`; below, "Reproducing"), and to which the top Makefile hands each target by name, so that `make
check-decompiled` is the same.

Optionally, after step 3 or any later one,
`SmartClockUntyped.java output=third_party/firmware/analysis/IMAGE/untyped.tsv`
lists the ROM that is neither code nor typed data, and the installer's
overlay's: each run of 4 or more undefined bytes (`min=N` for another
length), with the references into it, the defined item on each side,
and a class, `padding`, `erased`, `code-like` (a prologue or `rts` that
decodes cleanly, decoded in memory only), `referenced` or
`unreferenced`, and at the end, `#` lines, each class's runs and bytes.
It changes nothing in the program.  The TSV is checked in, rewritten
after the names change, so its diff shows what a change typed
(`structures.md`, "What is left untyped").

**Setup** makes the ROM read-only, so values loaded from it fold to
constants; maps RAM, the DUART, EEPROM, the CS4 and CS5 ranges and the
GPT, SIM and QSM, the I/O ones volatile; types both
vector tables, the boot one at `0x0` and the primary's, the first at
a multiple of `0x10000` above it that starts with the boot table's
stack pointer (`0x10000` in the Z3801A, Z3805A and 58503A, `0x20000`
in the Z3816A, Z3815A and 58503B, whose boot code and installer fill
the first 128 KiB), and makes a function at each handler; and types the string tables,
removing the code analysis decoded in them (a 0x61, `a`, is a `bsr`, so
code begun in a string "calls" on through the table), but not text inside
a table the names file types as an array or structure (the installer's
records at `0xbbc`).

It recovers the switches.  The bound check before a table is a `cmpi`,
`cmpa`, `subq` or `subi` and a `bhi`.  After `subq #k` or `subi #k`
the index runs from -k to 0, so the `move.w` displacement points 2k
bytes into the table: the "twelve bytes late" above.  Analysis types
its late copy of the table over the case bodies and decodes code from
the wrong cases.  Starting from the real cases and following their
flow, the script clears what overlaps each real instruction and
disassembles it, rebuilds the owning function's body and records the
targets as a decompiler jump-table override, and keeps each table's
address, first index and length for the exporter, which labels the
cases from them (below).  It labels each table `switchD_JMP` and, in
the primary image, the entry for index 0 that a late table load points
at `switchD_JMP_index_zero`, which the decompiler reads the case value
from.  It removes the case
labels analysis put at its late reading's targets; one that had become
a function's name gives the function back its default name rather than
deleting it, since deleting a function's name deletes the function.  So
does any other label of the switch's that names a function, a table
being no function: analysis's reading of the 58503A 3704's switch at
`0x2eb22` labeled `0x32b62` `switchdataD_00032b62`, and the function
later made there, which `0x327e4` calls, took it.

It recovers the pSOS kernel's service dispatch, in the primary and in
the installer: a `jsr (d8,PC,D7.w)` into a table of `bra.w`, one a
service, bounded by the `cmpi.w` before it (`psos.md`).  Analysis
follows none of them, so without this the kernel's 39 handlers are
never disassembled.  It disassembles the table, records the `jsr` as
calling each handler and makes a function of each.

It ends flow at the two instructions that do not come back, by pointing
each one's fall-through at itself, which the C shows as a loop with a
comment: `stop`, which ends failure paths, and `trap #5`, which ends
every interrupt handler in the primary and the installer in place of
`rte` -- the pSOS kernel's return from interrupt, read from those
handlers rather than documented; one an earlier run ended without the
comment gets it.  It clears word and long data at odd
addresses, which the 68000 cannot read, and resumes flow such data or
stray code blocked, clearing only what is in no function.  It removes
unnamed functions made in data: one at an odd address, or one whose
own code reaches an odd address or bytes that do not decode, that no
function calls.  It does this in one pass, since removing one function
leaves its callees looking stray; `dry-run` reports them and removes
nothing, and more than 20 is refused as a rule gone wrong.

After the names it removes two more kinds of unnamed function analysis
makes.  One is a shared tail: code the function before it reaches by a
conditional branch, which other functions jump into and nothing calls,
`forth_equal`'s `move.l #-1,(A6)` and `rts` at `0x192c8`, which
`forth_greater`, `forth_less` and `forth_0_less` branch to.  Analysis's
shared-return pass makes it a function and marks the jumps to it
calls; it goes back into `forth_equal`'s body, and the jumps are
jumps again.  The other is a function in memory with no bytes, at
`0x10135c` in plain RAM, where the boot code's jump into the
installer leads, or with no instruction at its entry, where analysis
typed a string or data over the code it began (the 58503A 3704's
`0x1c74e`, inside `"Log test message %d"`, and `0x5a634`, called by
stray code decoded from a table).  Then each unconditional jump from a function to
another function's entry is marked a call that returns, a tail call,
as the shared-return pass does only where the target was already a
function when it ran; the string tables are typed again, since the
repairs can leave stray code that a table's text ran into; and every
function's body is recomputed from its entry, so that it is what the
function's flow reaches, whatever the repairs before it left.

Names come from what the project has established.  `analysis/IMAGE/names.tsv`
holds those the notes give for that image, each row citing its note:
the float and C libraries (`softfloat.md`, `libc.md`), the kernel's
service calls (`psos.md`), the interval's routine and cells
(`interval.md`), the SCPI task and the installer's entry (`restart.md`),
the console's hook (`console.md`).  An address a note gives only for
another image is not carried over.  An address in the installer's
overlay is written `installer::0x...`.  A row's fields are the address,
`function` or `label`, the name and its source -- the note it cites,
with `run` or `read` for how a routine was confirmed, or `context` for a
name read from its callers -- and then, each optional, a note saying
what it is or does, a C function's prototype or a label's type, and a
function's calling convention.  A `local` row instead types a function's
stack variable, which the decompiler would otherwise split or leave
untyped: its name, and `TYPE @ OFFSET` in the prototype field, Ghidra's
offset from the stack pointer at entry (`sprintf_output`,
`structures.md`).  A `call` row gives the call through a pointer at its
address the prototype of what it reaches, which the decompiler takes as
a call to code with no arguments when it loads the pointer from a
table: the self-tests' `char_slot run`.  It also gives a variadic call
its arguments' types, `print`'s or `sprintf`'s: the decompiler sizes
a variadic argument by the stack location it is pushed to, so where a
`move.b` or `move.w` push for another call writes that location, it
passes an address's low byte or word (`log_print`, `status_screen`,
`status_screen_position`).  Every SCPI handler takes what `scpi_call_handler`
gives it, `int NAME(void *parameters, void *response, scpi_call *call)`,
unless its row gives a prototype.

An `entry` row, its name field empty, makes a function at its address
that no row names yet, which keeps Ghidra's name: the 58503A
3704's new functions, which `image_diff.py` finds and `seed_names.py`
lists, their note the extent and how each was found, many of them
reached only through a pointer, which analysis does not follow.  Its
address is image_diff's reading, not a table's, so nothing in the way
is cleared as it is for a named entry: one that would be inside an
instruction, inside typed data such as a string, or inside another
function's body, or whose bytes do not disassemble, is reported
skipped, with why.  Undefined bytes are disassembled from it.  The
removals of unnamed functions above leave the functions entry rows
give.  A row that names one makes its row a `function` row, or a
`label` row where image_diff took data for code; an `entry` row that
gives a name is refused.

The convention is `key=value` pairs, which the names file's header sets
out: its kind (`c`, `register`, `exception`, `pforth`, `psos-service`,
`other` or `undetermined`), a confidence (`run`, `read`, `documented`,
`derived` or `assumed`, strongest first, with `KEY.confidence` for one
key weaker than the rest), the registers `in` and `out` with their
types and names, an `in` item without a register a stack argument
(`console_task_create`'s, which a C caller pushes), the registers a
result is also left in, `copies=A0:A1`
for each double routine but the in-place ones (`softfloat.md`; every
exit of their shared bodies ends `movea.l D0,A0`, `movea.l D1,A1`,
`rts`, at `0x5d47e`, `0x5d60c`, `0x5db90` and `0x5e7da`), and
`copies=D0:D1` for `float_raise` and `double_truncate_sixteenths`,
whose result in D0:D1 the decompiler does not take at `pow`'s calls
through a register, `returns=ccr` for the condition codes, the `error`
values, the registers it `preserves` and its `family`.  A function
without one is unknown.  At `run`, `read` or `documented`, the
function's prototype is built from `in` and `out`, so its C shows its
real arguments; below that, it gets only the comment and the tag, so
the C never shows guessed ones.  A prototype field takes no `@`: the
registers go in the convention.

A function's note, its convention's line and its source make the
comment the decompiler prints above its C, `context` left out.  Every
function that is not C opens that line "Not a C function", with its
kind and confidence, and carries the Ghidra tag `not-c`.
`SmartClockForth.java` gives each routine of the pForth kernel that uses
its registers the convention `pforth`, and `SmartClockSetup.java` each
exception handler `exception`, naming the vectors that enter it and how
it returns, unless the names file gives one.  `SmartClockExportC.java`
writes them all beside the C, in
`third_party/firmware/decompiled/z3805a-3543b/z3805a-3543b.conventions.jsonl`:
one JSON object a line for every function, its address, name, note and
convention, with its lists split into register, type and name, or
`"convention":"unknown"`, and, for a function whose arguments are all on
the stack, `"stack"`: each one's offset from the stack pointer at entry
and its size, from the decompiler's prototype.  The original packs a
`char` or `short` in 2 bytes, or several into one long (`format_date`
takes its date so), where gcc gives each 4; the emulator harness lays
the image's arguments from it.  A function written by hand ("Hand-written
C", below) has `"rewritten"`, its file, `"calls"`, the functions its
decompiled reading calls by name, one entry to a call, and `"passed"`,
any `[callee, function]` pairs of a function its reading gives a call
as an argument (`psos_start`'s task entry, `spoo_run`'s function): the
image's calls, which `tools/firmware/module_figures.py` and the
function check's user-mode reach read, since the C leaves the reading
out.  A reading's local and label names vary between bare imports
(`switchD_` against `override_jmp_`, `local_54` against `acStack_54`);
its calls do not.

A function that is not C is not written as C.  Its decompiled C stays
in the file for reading, under `#if 0`, its signature led by a macro
for its kind (`__pforth`, `__regcall`, `__exception` or `__naked`), each
parameter's register in a comment, and a comment line before it with
what C cannot say: its results, condition codes, errors and preserved
registers.  After it comes the routine itself as a top-level
`__asm__`, translated from Ghidra's operands into gas's m68k syntax: a
local label at each address in it an operand names, the routine or
global at each address outside, and for any other address a symbol
`__ghidra_ADDRESS` that `z3805a-3543b.symbols.ld` places, since gas
gives a PC-relative operand its short form only against a symbol it
does not know.  A short branch to another routine is its opcode byte
and an explicit `R_68K_PC8` relocation, a few instructions gas cannot
spell are their bytes, and a routine whose code lies about another's
is in pieces, each a section `.text.NAME.ADDRESS`.  Each piece carries
the bytes after it up to the next routine, at most 256, which are its
tables.  How C calls these routines depends on where they take their
arguments: one with any on the stack through `int NAME();`; one with
every argument and its result in registers by a real prototype when it
is in gcc's convention already (no arguments, the result in D0 or
D0:D1, gcc's callee-saved registers kept), and otherwise through a
typed register binding in `rewritten/bindings/`, or not at all where
none binds it (below, **ExportC**, and "Hand-written C", register-bound
calls).
`tools/firmware/decompiled_check.py` (`make check-decompiled`)
assembles them alone and compares every piece with the image, every
relocated field resolved at the image's own addresses: all 474
routines, in 494 pieces, are the image's bytes.  `jq 'select(.convention
!= "unknown" and .confidence != "run")'` over the sidecar lists what is
left to confirm.

SCPI handlers are named `scpi_query_PATH` and `scpi_set_PATH`, console
words `forth_WORD` and `diag_WORD`, and each has a note saying so -- the
query handler for its path, the setter, the pForth word or diagnostic
word -- unless the names file gives it one.  A name replaces one Ghidra made
up, and one from the names file also one these tables gave, but none
replaces a name given by hand.  A routine on several paths or words
keeps the first one's name, the rest further labels:
`scpi_query_STATus_OPERation_EVENt` also answers
`:STATus:QUEStionable:EVENt?`, and `forth_endif` is `then` too.  A
table vouches that its entries are code, so the
script disassembles each, and splits a function whose body ran into
it.  A string over an entry is cleared first, unless a names-file
label typed it: the 58503A 3704's `decimal_digit_pairs`, `"00"` to
`"99"`, runs on to the NUL in `scpi_parse_text`'s first instruction
at `0x24f9e`, which nothing calls, and the string tables typed it so.
Nothing an earlier run named outlives its row: each label the
naming arguments gave (Ghidra's `IMPORTED`) that no row, path, word
or word header gives now is removed, as `dmes_gpsm`, the old name of
the `dmes` array, was.

A row may give a C prototype, which types the function's arguments at
every call.  The float library passes its operands in registers, which
C cannot say, so a prototype may put a value in registers with `@`:
`float float_add(float a @ D0, float b @ D1) @ D0`, a double in a pair,
high register first, `@ D0:D1`.  An argument without `@` goes on the
stack: in this compiler's slots ("The calling convention", above), or,
where a prototype has a `char` or `short`, at the offsets the function
reads, when it reads as many arguments as the prototype has, each of
its size or a whole long for a narrower one, which then lies at that
slot's end.  A routine compiled to take its arguments promoted reads
them that way: the console's diagnostic words, which the code
`pforth_define_word` compiles calls with the data stack's 4-byte
cells, `diag_adc_read` its `uint8_t` at `+7`.  Ghidra's 68000 convention returns a float or double in the FPU
register FP0, but these images have no FPU and return one in D0 or
D0:D1, so every function returning one has its return annotated.

`third_party/firmware/include/psos-signals.h` names, as `#define`s, the
signals the drivers send their tasks, bits of the events `signal_v` ORs
into a task's pending word, by the firmware's own messages: `"wait_v
SIG_SIQ error in getc"` beside `psos_wait_v(0x4000,...)`.  A bit is a
task's -- 0x800 is `SIGINTR` to the console's and `SIG_SOQA` to the GPS
task, 0x200 the SCI's output queue and the interpolator's reading -- so
each name lists the functions of the driver its message comes from, and
the exporter names a constant signal a call to `signal_v`, `wait_v` or
`get_v` passes only there: `psos_wait_v(SIG_SIQ,0,0,(ulong *)0x0)`.  1,
0x20 and 0x100, which no message names, stay numbers.

`third_party/firmware/include/mc68331.h` lays out the CPU's own modules
as the names file types them: `gpt` (`0xfff900`), `sim` (`0xfffa00`) and
`qsm` (`0xfffc00`), each register a field at its offset in MC68331UM
Tables D-2, D-3 and D-13; and it names their bits, `SCCR1_TIE`, from the
registers' pages in Appendix D, as `#define`s, which Setup leaves out of
what Ghidra parses and the exporter copies into the C (`defines=`).  The
exporter then names the constants written to or tested in a register by
those bits, where every bit has a name, so that the C reads `qsm.sccr1 =
uVar1 | SCCR1_TIE` and `uVar1 & ~SCCR1_PE`.  A pair of byte registers
the firmware only ever moves as a word is one field, named for both,
with bits named across the word: `gpt.tmsk` for TMSK1 and TMSK2, so that
`gpt.tmsk = uVar2 | TMSK_OCI3`, and `gpt.tflg`.  The ports' bits, the
board's wiring, stay numbers.  A register the decompiler reads into a
local first, as it does a volatile one, names the local's tests too,
`uVar1 = qsm.scsr;` then `(uVar1 & SCSR_TDRE) == 0`, where every copy
into the local is of that one register or the test is the statement
after the copy: `duarta_isr` reads `sr_csr` and `rb_tb` into one local.
`third_party/firmware/include/mc68681.h` does the same for the DUART,
`duart` (`0x200000`), from Motorola's MC68681 data sheet (Tables 4-1 and
4-5): a channel's registers are a `duart_channel`, `duart.a` and
`duart.b`, and a register read and the one written at its address are
one field, named read then write, `sr_csr`, whose constant a store names
by the written register's bits and a test by the read one's.  A register
whose codes are not single bits, the command register's, is named only
by a code it equals, so that `duart.b.cr = CR_RESET_RECEIVER`, and a
code is never split into bits that do not mean it.  The code's shadow of
the DUART's write-only registers, `duart_shadow`, is named by the same
bits: `duart_shadow.imr & ~IMR_TXRDYB`.

The image's `smartclock.h` declares the structures (`structures.md`), parsed
into the program before the names so a row may use them: a label's
row may give its data type, `gps_state` or `uint8_t[6]`.  Parsing adds
and replaces types, beside Ghidra's own, and a structure, union, enum
or typedef at the top category that no header declares any more is
removed, so that a type renamed or dropped from the header leaves the
project and the exported C: `robin_format`, now `data_format`, and
`scpi_root_children`, now `scpi_child_list`.  The header and
the firmware's own prototypes use `<stdint.h>`'s types, the header
defining them, since Ghidra's C parser reads no includes; a published
API keeps its own spelling, the C library's and pSOS's.  The script
then makes `uint8_t` and `int8_t` Ghidra's `byte` and `sbyte`: the
decompiler prints a char type's constants as characters, so
`fpga_set_bit('\x01','\b')`, and these two's as numbers,
`fpga_set_bit(1,8)`; the exporter prints any other that is no text as a number too.  The header's coded values are enums, declared
`__attribute__((packed))` so gcc makes each the smallest integer that
holds its values; Ghidra's parser makes every enum 4 bytes, so the
script resizes each to 1, 2 or 4 bytes the same way, and the packed
structures lay out again around it.  The parser keeps a value in an
`int`, so the script takes one above `INT_MAX` and up to `0xffffffff`
from the header's text, as an unsigned 4-byte enum's sentinel needs,
and fails on any other value the parser misread or no size holds.  A field or argument with an
enum's type prints its values by name: `pll.stage ==
PLL_STAGE_HOLDOVER`, `adc_average(ADC_5V)`.

**Installer** unpacks the records the boot code copies to RAM, after
its vector table, into an overlay named `installer`, writable so that
cells the installer changes do not fold, types its copy of the vector
table as pointers, the initial SP's too, as Setup types the primary's,
makes a function at its entry and at each vector's handler, and clears
the code analysis found in the packed records themselves, which never
run where they lie, so that the overlay is the installer's only copy.
Boot code jumps into plain RAM,
which the overlay does not serve; the jump is marked a call, so it
reads `func_0x0010135c` rather than flowing into RAM with no code.
The boot vector table at `0x0` is the one the boot code copies to RAM
for the installer, so Setup, once the overlay exists, refers each of
its vectors that points into the overlay (`0x10c`'s `0x103d74`,
`installer_duart_interrupt`) to the overlay, not to plain RAM.  The
installer's functions are not labeled at their plain addresses: the
primary keeps its own data there.  Run again over an existing overlay,
it types the vectors and marks the calls again, leaving the overlay's
bytes as they are.

**Forth** gives the pForth console's kernel its register convention
(`console.md`, "The kernel's registers"): each function in the span of
the `forth_` words that uses A6, A5, A4 or A3, and has no frame,
takes those registers as parameters -- `sp`, `user`, `dp`, `input` --
with `user` a pointer to the end of a `forth_user_area` structure, so
`*(A5 - 0xe)` reads as `ADJ(user)->base`.

Setup last gives every function that is C Ghidra's default convention,
the stack one the image's compiler used, and leaves one tagged `not-c`
"unknown", as Forth does the kernel's: Ghidra has no model of theirs.
A prototype applied from a signature, or laid out in custom storage,
names none, and the decompiler, which takes the default for it anyway,
heads its C with "WARNING: Unknown calling convention".

**StackParameters** gives functions the stack parameters their code
uses, where Ghidra's default convention misplaces them (see "The
calling convention", above), where the decompiler rejects a function
("Cannot properly adjust input varnodes"), or where its signature is
still the analyzer's, with none, though it takes arguments: each
caller's decompilation would then guess its own from what it pushes
(`(short, char, char)` for `robin_parse`, which takes three pointers),
and the C would call it unlike its definition.  The layout comes from the
callers where their pushes agree and add up to what they pop -- a
`move.b` or `clr.b` push a 2-byte slot holding a byte at its start --
and otherwise from the stack references on the function's own
instructions, sized by each instruction; a lone byte or word read at
the end of a 4-byte slot is taken as part of a 4-byte `int`.  The
parameters go into custom storage at those offsets and sizes, which
pins each value's bytes as no calling convention here can, and the
decompiler's types for them are committed; the commit would give a
function that is not C the default convention, so it keeps the unknown
one Setup gave it.  The decompiler's own list
of a function's stack inputs is not used: it drops an argument that is
only copied into a local buffer whose address escapes, as the `pllc`
requests' are.  A signature from the names file or given by hand is
kept, but checked: one whose parameters do not match its callers'
pushes is reported (a double may span two pushed longs; pushes past
the last parameter, a variadic call's or ones the function ignores,
are not compared).  "Unchanged (set earlier)" counts the functions an
earlier run gave parameters that still match.

**FormatStrings** runs Ghidra's own "Variadic Function Signature
Override" analyzer, which reads the format string at each call to a
function whose name contains `printf` and that takes a `char *` and
varargs -- `printf`, `sprintf`, `debug_printf`, `debug_sprintf`,
`printf_polled` -- and overrides the call's signature with the types
the format gives.  Without it a variadic argument has no type: an
address passed to `%s` prints as a number, `printf("Copyright Notice:
%s", 0x101059)` rather than `gps.receiver_id.copyright`, and a double
as its two halves.

**ExportC** writes every function's C, in address order, after the
program's structures (packed, as the image lays them out, enums too,
each type's size asserted), the decompiler's own vocabulary (its
`CONCAT`, `SUB`, `ZEXT` and `SEXT` operations, `code`, `undefined3`),
an `extern` and a `.set` to its address for every global the C names,
`volatile` in the peripherals' blocks, and a prototype for every
function, so that the file stands alone for `m68k-linux-gnu-gcc
-std=gnu17 -mcpu=cpu32 -fno-toplevel-reorder`: top-level order matters,
since a routine can fall into the next.  A global with a structure's
type reads as `foo.bar`, a pointer to one as `foo->bar`; a piece of a
variable the decompiler writes as `x._4_4_` becomes a cast at its
offset, read signed where its p-code reads it signed -- a signed
compare, extension, shift or division, so that `datetime_subtract`'s
`tst.b`, `bmi` reads `__ghidra_piece(signed char, local_8, 2) < '\0'`
-- or under a signed cast, `(int)x._2_2_`, which is how the decompiler
writes a sign extension, and unsigned elsewhere.  A thunk is a comment, since the decompiler gives it its
target's name, and one named otherwise an alias of its target.  A
routine that is not C and whose prototype has every argument and its
result in registers has no prototype and no wrapper from gcc's
convention: a header of `rewritten/bindings/`, which the exported C
includes after its prototypes, in their place, defines a function under
the routine's own name and prototype that binds each argument to its
register with a local register variable and makes the `jsr` in one asm
statement, naming as outputs or clobbers exactly the registers the
routine changes, so that gcc keeps its own values in the rest across
the call, as the image's callers keep theirs ("Hand-written C",
register-bound calls); the C has a comment naming the header, or saying
that none binds the routine, and then no C can call it.  `softfloat.h`
binds the soft-float library, `mutex.h` the mutexes, and `stack.h`,
`clock_record.h`, `pforth.h`, `sci_token.h` and `scpi_decimal.h` the
rest the C calls; those and `kernel.h`, `drtb.h`, `string_device.h`
and `qspi.h` the 25 that no C calls, the kernel's checks and tick
count, the I/O devices' entries and the like, so that every routine of
the sidecar's `register` convention has a binding, checked whether
called or not: 73 of the primary's and 18 of the installer's.  Six have
none, none of them that convention: `kernel_dispatch_io` and its
installer copy, trap #4's handler, which returns with `rte`;
`psos_pack_name` and its copy, which read their caller's first stack
argument through A6 (`0x16f50`), and which `os.h`'s `OS_PACK_NAME`
calls in line; and `forth_print_string` and `forth_pack_name`, pForth
words' routines that work on the console's user area through A5.
One that takes no argument, gives its result in D0 and keeps gcc's
callee-saved registers itself is declared and called directly.
`enter_supervisor` (`0x13422`) and the installer's copy are such:
called from a task in user mode, they return through trap #7's `rte`
on the supervisor stack, from which a wrapper would restore the
registers it saved on the user stack, and pop its own return.  A
routine whose convention returns in the condition codes
(`returns=ccr`) or lists `results` in registers beside its result's --
the pSOS binding's `psos_call` and `psos_io_call`, `clock_record_sum`,
`pforth_link_word`, the SCPI engine's number routines, and the
installer's copies -- has a comment saying so: the hand-written C calls
each in an asm statement of its own, its results staying in its
caller's registers as in the image (`installer::0x102eda` to
`0x102eee`), where a wrapper could hand them on only in globals, which
another task's kernel call may overwrite between the call and its
caller's reads.  `tools/firmware/bridge_check.py` runs each binding on
the CPU, through a check function gcc compiles in its own convention,
against its routine called directly, from the registers the sidecar
names, the installer's on the installer's machine (below): all 91 give
the same result, RAM and effects, keep gcc's callee-saved registers,
and keep the 14 values the check function holds across the call, which
gcc puts in every register the statement leaves it, so that a register
the routine changes and the statement does not name loses one.  It
stores them to an array of their own, zeroed before the call, not back
where it loaded them: gcc may keep all 14 in its frame and only its
pointer to the arrays in a register, so that a clobber left out showed
only as a store through that pointer gone astray
(`scpi_decimal_to_text_unused` with A2 left out passed until then).
Its generated cases never complete a `qspi_transfer_raw` transfer: they
name devices the QSPI's table does not take, or wait for an interrupt
none takes, so its given cases (`given_cases`) send three words to devices 2,
7 and 12 and take the QSPI's end of queue after `qspi_start`'s first
read of `qspi.running`, whose handler copies the received words and
clears the flag the routine waits on (`0x20aa6`); a given case must
run, and with D1 or A0 left out of its clobbers it fails.  The
whole file compiles to an object (`make check-decompiled`, whose flags
add `-fno-builtin -fno-tree-loop-distribute-patterns`, since the image's
C library has no `puts`, `strlen` or `strcmp` for gcc to call, and
`-fwrapv`: the decompiler's C counts on signed arithmetic wrapping, as
the 68k's does, where C leaves overflow undefined and gcc may make a
loop that doubles a count, `sqrt`'s and `log`'s on a subnormal, one
that never ends).  The
decompiler's views of the stack at entry, `stack0xN`, are macros N + 4
above gcc's frame pointer, which is how the printf family reaches its
variable arguments; a view into a routine's own frame, or of a
register, has no C to stand for, and is an extern at `0xfffff000`, which
the harness leaves unmapped, so that a use faults there.

The decompiler moves bits where C converts values.  These images have
no FPU, so it never sees a conversion between a floating type and an
integer -- the float library makes those by calls -- and every cast it
writes between them, `(double)CONCAT44(...)`, `(ulonglong)x & mask`,
means the same bits as the other type.  The exporter writes each as
`__ghidra_as(type, v)`, an integer's bits as a float or double, or
`(type)__ghidra_bits(v)`, a floating value's bits as an integer.  A
cast to a structure, which C has none of, is `__ghidra_as` too: the
decompiler builds a `char_slot` argument from the bytes pushed.  It
then asks gcc (`-Wfloat-conversion -Wconversion`, as JSON) for the
implicit conversions that remain, a double assigned to an `undefined8`
or an integer passed as a float, and wraps each the same way, leaving a
literal to convert; it reports any it could not, and without gcc leaves
them.  A float or double result is in D0 or D0:D1 whatever its
prototype's source, never FP0.  A shift by a count that is not a
literal is `__ghidra_shl(x, n)` or `__ghidra_shr(x, n)`: the
decompiler's shift, like the 68k's by a register (which it writes
`x << (n & 0x3f)`, modulo 64), gives 0 for a count as wide as `x` or
wider, or every bit the sign shifting a negative value right, where C
leaves it undefined and gcc may test the bit modulo 32.

The exporter prints each function from the decompiler's tokens, as the
decompiler does, and adds there what the p-code says and the text does
not; a function whose tokens do not print its text is left as the
decompiler wrote it, and reported.

- An unsigned compare whose other operand is arithmetic printed inline
  gets an unsigned constant, `param_1 - 1 < 3U`: the decompiler types
  the expression by the compare, but C types arithmetic on a narrower
  value int, so that, of a byte, `param_1 - 1 < 3` is true for 0, which
  the image's `subq`, `bhi` (`status_screen_tfom`,
  `status_screen_position`) excludes.
- A call to a routine whose convention has `copies` assigns the
  variables the C reads those registers from after it, the
  decompiler's `extraout_A0` and `extraout_A1`, which are otherwise
  uninitialized: `({ __auto_type __c = call; __ghidra_also(extraout_A0,
  __c, 4); __c; })` is the call's result and gives the variable its
  four bytes 4 up from the least significant end.  The call is written
  out, not a macro's argument, since gcc places a diagnostic inside a
  macro's argument at the macro, and the conversion pass would wrap the
  whole call.  `log` and `pow` pass a double routine's result to the
  next that way.  Where the C reads the pair back only as a `CONCAT44` of the two, the
  call's result is kept instead in a variable of its own, `result_n =
  call(...)`, and the `CONCAT` reads it; so too a double the decompiler
  reads from D0:D1 after a call whose prototype it took to return
  elsewhere (`sqrt` through `jsr (A4)`).
- A call to a routine whose convention has `returns=ccr` or lists
  `results` is left as the decompiler reads it: the flags it tests and
  the `extraout_` registers it reads after the call are what it took the
  call to keep, which the routine does not.  Every caller of one is
  written by hand (above), so the reading is only a reading, under
  `#if 0`.  A scan of the image for a call followed by a conditional
  branch found the routines that return flags; those called only from
  assembly (the kernel's checks, the Forth words, the boot code) need
  none.
- A call whose convention has `copies` assigns any variable
  the C reads a copied register from, a byte piece of it from its own
  bytes (`format_duration`'s `ldiv`), and one to a routine that
  `preserves` a register assigns an `extraout_` variable for it the
  value before the call, where the C names that value.  Where the
  decompiler made the register's value up, having tracked none, it is
  what the instruction that last wrote the register gave it, a stack
  variable or an immediate, or a `dbf`'s counter less one in its low
  word, found back along every path, through fall-throughs and
  branches, where all of them reach the same value (`modf`'s A0, the
  `iptr` it was loaded from, which two branches reach;
  `pforth_define_word`'s loop count around `forth_compile_code`).  A
  register a function reads at entry whose declaration names it a
  pointer is read the same way, and A6, the caller's frame pointer,
  from where gcc's `link` saved it (`setjmp`, `installer_float_raise`).
- A rotate of a long by a register, which the decompiler writes as two
  shifts, `x << (n & 0x3f) | x >> (0x20 - (n & 0x3f))`, is
  `__ghidra_rotl(x, n)`: the 68k's `rol` rotates by n modulo 32, where
  the shifts give 0 for a count from 32 to 63 (`rotate_left`).
- A negative constant an equality test compares with a narrower
  unsigned operand is that operand's value, `!= 0xff`: the decompiler
  prints the byte as -1, but C promotes the operand to int
  (`nv_slot_erase`, on an erased EEPROM).
- The address of a view of the routine's own frame that ends a local
  is the local's end, `(void *)((char *)&record + sizeof record)`: the
  decompiler writes a loop to a stack record's end as
  `&stack0xfffffffc`, the frame offset where it ends, which has no C
  (`nv_save`, `nv_restore`, once their record is typed).
- A local the decompiler reads a register's value at entry from,
  `unaff_D2b`, is given that value by a register variable at its
  declaration, before the function's code sets the register: a switch
  with no case for a value passes its caller's D2 on, which C left
  unset (the SCPI setters' `setting`).  A6 and A7 are left alone.
- A local the decompiler reads from the caller's stack above the
  arguments, `in_stack_N`, is the long N + 4 above gcc's frame pointer,
  where every argument is a long in its own slot, so that gcc's frame
  holds the same bytes there (`program_end_report`'s caller's return
  address).
- An infinity or NaN assigned to an integer variable becomes its bits,
  `local_14 = __ghidra_bits(-__builtin_inf())`: the decompiler copies
  the constant's bits, where C converts its value, undefined for an
  infinity, and gcc gives no diagnostic for the conversion pass to find
  (`log` of 0, `pow`).
- A recovered switch's cases get their own labels.  The override holds
  only the targets, and the decompiler labels them by trying index
  values from 0 up, ten misses in a row allowed, until it has seen every
  target (`JumpBasicOverride::trialNorm`, in the decompiler's
  `jumptable.cc`; Ghidra's Java writes no starting value).  An index
  below 0, which every table after `subq #k` has, is never tried, so its
  case falls to default; an entry after the last new target is not
  tried either; and code read as entries past the table labels a case with
  values the guard excludes.  The exporter repeats the trial over the
  image, and, where it gives the decompiler's labels less a constant,
  labels each case with every index whose entry targets it, less that
  constant: `enabled_string` gets `case -1`, "Disabled", for 0, where it
  had a `case 2`; `leap_opportunity_date` gets November and December,
  which fell to default.  A target with no case is the default's.
  Where the trial misses a target, the decompiler switches on the
  table's entry instead, labeled by its value, as the machine does,
  and that is left.
- A local variable a call's result is assigned to is named as
  `analysis/IMAGE/results.tsv` names the callee's result, `uptime =
  get_uptime()`, so that a result reads the same at every call: only a
  variable every value of which is a result so named, whose name is the
  decompiler's own rather than one given on purpose, and where no other
  name in the function is the same.  The table is keyed by the
  functions' names, which the images share.
- An integer type named by its size on the machine is the
  `<stdint.h>` type it is on this target, where `int` and `long` are
  32 bits: the decompiler's `undefined4` and `uint`, and C's `unsigned
  int` and `long`, are `uint32_t` and `int32_t`.  `char` stays, the
  type of text, and `bool`; only the odd sizes, `undefined3` and the
  like, keep their names.
- A character constant that is no text is an integer: the decompiler
  prints every constant of a char type as a character, so a flag's 0
  and 1 read `'\0'` and `'\x01'`.  A printable character and `\n`,
  `\r`, `\t` stay.
- A value the code pushes on the stack and pops again gets a variable
  of its own, `pushed_n`.  Where the slot is also written at other
  widths, a byte pushed for a call or half a double, the decompiler
  takes it a piece at a time: the C stores each byte of the value in a
  variable and reads it back as their `CONCAT`, `holdover`'s
  `(float)CONCAT31(CONCAT21(CONCAT11(uVar12,uVar13),uVar14),uVar15)`
  for a float kept while it converts another.  Where the p-code shows
  every piece is the `SUBPIECE` at its offset of one value, kept across
  the calls between (`INDIRECT`), and nothing else reads the pieces,
  the first piece's statement becomes `pushed_1 = fVar2;`, the others
  go, and the `CONCAT` is `pushed_1` (283 of the 1546 idioms in the
  file's C).
- A structure the decompiler reads as an integer, which C has no
  conversion for, reads its bytes as the integer they make: an operand
  -- a variable and the members after it -- of a structure type under
  a cast to another type, or compared or computed with, is
  `__ghidra_aggregate_bits(operand)`, so that
  `(uint32_t)__ghidra_aggregate_bits(value.time)` of a `time_of_day`;
  and a cast of an integer to a structure only to compare it goes.  The
  tokens give each operand's type, which the text cannot.
- A double the code moves as its two longs is moved whole: read as
  `__ghidra_as(double, CONCAT44(...))` of its own two halves it is the
  double, stored a finite constant's halves the constant
  (`interval_reading.value = 9.91E37`, SCPI's NaN), and stored another
  double's, that double.  Only a floating operand, a double where its
  halves are 4 bytes apart.
- A sign extension the decompiler builds of `CONCAT`s is a cast:
  `s = x >> 7` is x's sign, and `CONCAT31(CONCAT21(CONCAT11(s,s),s),x)`
  is `(int)(signed char)x`, where the p-code shows every high piece is
  x shifted right signed by its width less one; the sign's statement
  goes where nothing else reads it.

## The rewrite

(below, "Hand-written C");
[`modules.md`](modules.md), "The hand-written files".

- One file to a module, in four layers (platform, devices, services,
  applications), each calling its own or a lower one but for the calls
  `modules.md` lists.  SCPI handlers go a file to a command tree.  The
  exporter includes every file of `rewritten/` and leaves the
  decompiler's version of each function found there out, a
  `/* NAME: rewritten in FILE */` line in its place.
- Installer copies are in `rewritten/installer/`.  A copy that reads
  none of the installer's own state shares its twin's body, a static
  function in the group's header (`libc.h`, `scpi_*.h`, `status.h`,
  `os.h`, ...); the rest are written on the installer's globals.
- The SCPI command trees are generated C data
  (`scpi_tree_data.c`, `installer/installer_scpi_tree_data.c`;
  [`../scpi/README.md`, "As C"](../scpi/README.md#as-c)).
- Coding rules, from [`AGENTS.md`](../../AGENTS.md) and "Hand-written
  C": typed constants, coded values as enums shared through
  `smartclock.h`, `static const` tables with their image address, US
  English, Google style by `clang-format` (`make check-format-c`).
- A function is named for what it does, not for the image it came
  from: a lead, a pairing the seeding finds changed below its carrying
  threshold, takes its base's name, its note saying how it was paired
  ([`PLAN.md`](../../PLAN.md), "Seeding a port's names"), and how a
  function differs from another image's of its name, or runs on other
  hardware (DUART channel B, the SCI), is its names file note's to say.
  A routine is named for its role, not its device.  `make check-plain-names`
  (`tools/firmware/plain_names.py`) fails where the hand-written C or a
  names file's name column names a function with an image's suffix,
  `_58503a`, `_z3805a`, `_z3801a`, `_z3815a`, `_58503b` or `_z3816a`;
  text quoted, a file's name and an image's identifier
  (`58503a-3704`) are not names.  `make rename-functions
  RENAMES='[--dry-run] IMAGE OLD NEW'` (`tools/firmware/rename_functions.py`,
  tested by `make check-rename-functions`, which firmware CI runs)
  renames a routine wherever its name lives, names files, exports,
  sidecars, C, documents and the tools' tables, but not in the records
  of `docs/records/`, which keep the names of their date.  It refuses a
  new name that is already an identifier of an image's code, export or
  tables; one found only in a comment, a string or a document it prints
  as a warning, each place named.  It refuses to rename the SCPI handlers,
  console words, boot and pSOS routines and exception entries; the C
  library's routines, every name the B3640's list of its libraries'
  routines gives (`third_party/hp/B3640-97001.pdf`, chapter 7, "List
  of All Library Routines", read with `pdftotext`), a release close to
  the images' compiler's ("The calling convention", above); every
  routine and static a file of the library defines, in every image and
  `common/`, the files `rename-exempt-files.tsv` gives: `stdlib.c`,
  `string.c`, `stdio.c`, `math.c` and the soft-float bindings
  `bindings/softfloat.h`; the whole installer, every routine its image
  places in the installer (`installer::` in the names files and
  sidecar, whether hand-written, in a binding or left in the export)
  and every static a file of an `installer/` folder, an image's or
  `common/`'s, defines; and the names `rename-exempt.tsv` gives.  Each table's rows carry
  their reasons, and each name or file must be some image's.  A name
  no names file gives that a
  hand-written file defines `static`, a `static inline` of a header
  among them, it renames in the files that define it, or for a header
  in every file of each image that includes it, and in those images'
  other comments and notes; one of a `common/` file in every image
  whose export includes the file, which the rename must then name
  `all`: one naming a single image for a static whose file more images
  compile is refused, the images listed.  It refuses a static's new name
  already in those images' translation units or `common/`, or that is
  any image's routine.
  Where a plain name would clash in an
  image's link with a `common/` function of different code, the image
  keeps its own copy under the name, as rule 6 of "Shared C" has it,
  or, a static helper beside `common/`'s, a name of what it does
  (`startup_gpt_init_both_pwm`), never an address.  The function
  check seeds a function's draws by its image, region and the address
  of the image's copy, not its name, so that a rename draws the same
  cases.
- Register-convention routines are called through bindings: a header in
  `rewritten/bindings/` defines a function under the routine's name and
  prototype that binds each argument with a local register variable and
  does the `jsr` in one asm statement, whose outputs and clobbers are
  exactly the registers the routine and its callees change.  A routine
  returning in the condition codes or extra registers is called in an
  asm statement of its own, a flag read by `Scc`.  pSOS calls are
  `os.h`'s `os_psos_call` and `os_psos_io_call`, one shape per service
  (`OS_SERVICES`): a register loaded only if the service reads it,
  clobbered only if its handler changes it ([`psos.md`](psos.md)).
- A record's type is read from the code that reaches it, never from a
  base's layout alone: `make record-access IMAGE=... RECORD='START SIZE
  [--argument FUNCTION:OFFSET]... [--fit TYPE]'`
  (`tools/firmware/record_access.py`) lists every access the image's
  primary code makes into the record, through its address or a register
  or argument holding one, with its size, function and instruction, and
  with `--fit` each that does not land on a field of the type's of its
  size; `check-layout.c` then asserts the fields at the addresses that
  code gives.
- Firmware faults are kept, commented where each happens
  ([`quirks.md`](quirks.md)): `days_to_date`'s December 31 of a leap
  year as January 0, `gps_to_utc`'s inverted validity test, reads of
  what nothing set.  A register the image reads as its caller left it
  is read by one `cpu.h` helper.

## Hand-written C

A function rewritten by hand lives in
`third_party/firmware/rewritten/IMAGE/`, apart from the decompiled C in
`decompiled/IMAGE/`, a file to a subsystem (`clock.c`), or, when
several images run it, once in `third_party/firmware/rewritten/common/`
(below, "Shared C"): `common/` holds 918
functions and 222 static helpers (`make check-common`).  The exporter
finds the functions those files define (`rewritten=`), leaves the
decompiler's reading of each out of the exported C, a line
`/* NAME: rewritten in FILE */` in its place, and includes the files
after its own C, so that they see
the types it declares, the image's `smartclock.h`'s, and its globals
and prototypes, and before them the folder's `.h` files, what the files
share (`cpu.h`, the status register's helpers), but `bindings/`'s,
which it includes after its prototypes, in the place of the register
routines' (register-bound calls, below); a function keeps its
generated prototype.  The files are
included in sorted order and compiled as one translation unit, so each
file-scope name takes its file's name as a prefix (`DUART_`,
`duart_`), and one that several files share lives in a header
(`duart.h`'s control characters, which `duartb.c` and `sci.c`
use), as does a body the installer's copy of a function shares with
the primary's.  A file is a module's (`docs/firmware/modules.md`, "The
hand-written files").  The checks run
the hand-written function as they ran the decompiled one, against the
image's own.

That every function is written, by hand or as assembly, is a link's
result, not a count: `make check-link` (`tools/firmware/link_check.py`)
compiles the export's declarations, everything before its first
function, with the hand-written C it includes, the decompiled C left
out whether under `#if 0` or not, assembles the export's assembly and
links the two with the CPU32's libgcc, `ld --require-defined` naming
every function of the export's `.conventions.jsonl`, so that one
missing fails the link, named, whether anything calls it or not.  A
thunk that a `.set` makes another routine's name requires that
routine; a thunk the export carries as assembly counts as assembly.
The link's layout is `rebuild_link.py`'s, each piece at its address,
since its short branches reach only there, and no byte is compared:
the function check shows that what is there agrees, this that nothing
is missing.  Its summary line, each image's functions required and how
each is defined, saved as `target/firmware/IMAGE/link-check.txt`, is
the one source of a statement that an image is complete; "Provenance and
licensing", below, quotes each image's, and `check-report-figures` checks them.

A constant is typed: `static const uint32_t SECONDS_PER_MINUTE = 60;`,
inside the function that uses it when only one does, at file scope with
the file's prefix when several do.  A set of coded values, an ADC
channel or a task's state, is an `enum`, packed, which a field or global
holding its values is typed with, in the image's `smartclock.h`
(shared through `common/types` where identical), never a local enum.
A SCPI choice index, the index into a parameter's keyword list, is such
a set.  For a field or global two or four bytes wide the enum takes one
more member, named for it with `_MIN` if negative and `_MAX` if not,
that names no value but makes it that width with the field's sign:
`SELFTEST_FAILURE_MIN = -0x8000` for
`int16_t`, `SELFTEST_RAM_FAILURE_MAX = 0xffff` for `uint16_t`.  An enum
a byte-wide field or parameter also takes cannot widen, and the wider
field keeps its integer type.  A `#define` names a constant
only where C wants a constant expression, a `case` label, an array's
size or a static initializer, which a `const` object is not before
C23.  A string used in one place is a literal there.

`make check-magic-numbers` holds the C to that
(`tools/firmware/magic_check.py`).  It reads the hand-written C as
clang parses it within the export, its JSON syntax tree for
`--target=m68k-linux-gnu` and `DECOMPILED_CFLAGS`' parsing flags, the
generated SCPI trees and the decompiler's `#if 0` readings left out,
and fails on a literal compared with, assigned to, returned as,
passed as or a case label of something typed with an enum that has an
enumerator of it (or none, a missing enumerator), or of an integer
field or global whose `smartclock.h` comment or `names.tsv` note
names the enum; a hex literal masking or set into a register where
`mc68331.h` or `mc68681.h` names that bit; a literal given to a field
or variable a named constant of its value is given to elsewhere; and
a constant of one name and value defined in two functions or files,
which belongs in the header both see (`cpu.h`'s `CPU_BYTE_BITS`,
`duart.h`'s `DUART_CSR_1200`).  0 for an enum of bits is the empty
set, and an enum's widening member names no value.  A finding that stays, with its reason, is a row of the image's
`magic-allow.tsv`, kept without line numbers; a row no finding
matches fails too.  `make magic-numbers` also prints what it only
reports: a literal passed as a parameter a constant is passed as
elsewhere, whose meaning may differ by call (`pllc_request_b`'s
index), a function's constant of a file-scope constant's value and
name, and a literal given to the same thing in several functions.
A table in ROM that only hand-written code reads is a `static const`
the same way, its values taken from the image and its comment naming
the image's label and address: `fpga.c`'s `fpga_bits` is
`fpga_bit_table` (`0x41310`).  A table the decompiler's functions
read too keeps the image's name and is `const` but not `static`, and
the exporter, finding the definition in a file of the folder, all of
which it includes, declares its extern `const` and gives it no `.set`,
so that they read the C's; a table of pointers is itself `const`,
`T *const name[n]`, as its definition.  So with the generated
SCPI tree, `scpi_tree_data.c`, a file of data alone, every record of
it, and the installer's, `installer/installer_scpi_tree_data.c`
(docs/scpi/README.md, "As C"): the parser's routines, decompiled
and hand-written, the installer's copies too, read the C's tree, not
ROM's or the installer's RAM's (PLAN.md, "The firmware in C").  Not where the
image reads past the
table: `clock_days_before_month`'s unchecked month reads the word
before `days_before_month` and those after it, `exception_name` reads
`exception_names` by an unchecked, unaligned offset, and
`status_negative_conditions` is indexed by any negative condition, so
it keeps the image's, and `status_report_messages` with it; `atoi`
reads `ctype_table` (`0x5ed98`) and the SCPI lexer `scpi_char_classes`
(`0x277ec`) by a sign-extended character, a high-bit one before the
table (`0x5ed0a`, `0x26f02`), so both are the image's; `random_dither` reads the
byte after `dither_table`, which its copy keeps as a 129th entry.  Not
where a table's address outlives the call in RAM, which the harness
compares: the DUART's loopback test leaves pointers into its strings,
and `status_init` keeps `status_conditions`' in the status model.  A
returned string is compared by its text, so `error_message_lookup`'s
table is its own.

A routine that takes its arguments in registers is called in one asm
statement that binds each argument to its register with a local
register variable, `register uint32_t d0 __asm__("d0")`, makes the
`jsr`, and names as outputs or clobbers exactly the registers the
routine changes, read from its code and its callees' (its entry's and
exit's `movem`, what it moves aside and back), so that gcc keeps its
own values in the others across the call, as the image's callers do,
and what the routine returns stays in its caller's registers and
locals, not in globals another task's call could overwrite.  One that
returns only its result is bound under its own name and prototype, a
function of `rewritten/bindings/` (the exporter, "Decompiling with
Ghidra"), so that its callers, decompiled or hand-written, call it as
before: `softfloat.h`'s, a shape macro to each register layout and its
changed registers as clobbers (`float_add` changes D1 and A1 beside its
result, `float_multiply` D1 alone, `double_compare` D1 and A0 and keeps
A1, so `b`'s halves are bound apart), the installer's copies by the
same macros; `mutex.h`'s, which change D7 alone, saving what their
kernel calls change; `clock_record.h`'s, with the record in A6, the
frame pointer, which the statement saves around the call, D6 among the
clobbers.  One that returns in the condition codes or beside its result
reads a flag with `Scc` before anything sets the condition codes again.
`os.h` has the pSOS binding's: `os_psos_call` and `os_psos_io_call`,
and `os_installer_` copies, take the service's registers as an
`os_registers` and give back D0 to D3, A0 and A1, D7, and `failed`, D7
not 0: the stubs branch on Z as set from D7, by the binding's own last
move to it (`bne` at `0x16fda`) or by their move of it to D0
(`0x171ea`), so the C reads D7 as they do, not the flag through
`sne`, whose own data register gcc took from those the stubs leave
alone, D2, D3 or D4, and saved, in 15 of the 16 stubs whose saves
differed from the image's (`psos_create_x` at `0x171d2` saves D2 and
D7 alone; `psos_get_time` still differs, gcc keeping a pointer in A2
where the image uses D3).  Each service has a shape of its own
(`OS_SERVICES`, `OS_IO_FUNCTIONS`): a register is loaded only if the
service reads it and named changed only if its handler changes it, read
from the handler (the table at `0x14b6e`) and its calls -- its results,
and A0 where a check gives the running task's record for an id of 0
(`0x15b68`), D0 where a wait counts ticks down in it (`0x15be2`) -- and
an I/O function's the union of its four devices' routines (the table
at `0x5171a`), so that gcc keeps D2 and D3 across a service that keeps
them and saves them only where it uses them, as the image's stubs do
(`psos_pause` saves D7 alone).  `os_psos_call` switches on its
service, always a constant, which folds to the one call.
`OS_PACK_NAME` calls `psos_pack_name`, which reads the stub's name at
`8(A6)`, in line in the stub.  `clock.c` calls `clock_record_sum`
with the record in A6 too, `console.c` `pforth_link_word` with A4, and
`scpi_convert.c` the engine's number routines, a flag `seq` stores in
memory where the routine changes every data register.  In the image
`psos_ident`, `psos_service_21`, `psos_broadcast_x` and
`scpi_real_to_text` are assembly a C caller calls, their callees' flags
and registers read in place; they stay hand-written C, which says the
same.  The harness's kernel sets each register a service returns in,
and each other register its code changes to a value of its own
(`harness.Service.changes`), so that a register left out of a shape's
changed ones shows where gcc keeps a value in it; it keeps the rest, as
the kernel does: the image's `mutex_acquire` keeps its lock in A1
across ident (`0x10442` to `0x1044a`), and a model that changed them
stopped 32 functions there.  A bug planted in each family fails: A1
left out of `float_add`'s clobbers loses a value the binding check
keeps in it and fails four of its callers in the function check; D7
left out of the mutexes' outputs fails `mutex_lock`, `mutex_unlock`,
`drtb_putc` and `drtb_try_lock_write` by the preserved registers, and
D6 out of the clock record's clobbers fails `clock_init`,
`clock_record_refresh` and `clock_tick` so; attach exchange's D2 taken
as kept fails `psos_service_21`.  An input register taken as kept that
the routine changes cannot fail where nothing reads the variable after
the call, as none of the bindings does.

The hand-written C and the Ghidra type headers are in Google's style
(`.clang-format`), with braces on every control statement's body:
`make format-c` formats them and `make check-format-c` fails on one
that is not.  A signal's `#define` in `psos-signals.h` stays on one
line, which is how the exporter reads it.

`tools/firmware/rebuild_link.py` links it into a rebuilt image: each
piece of assembly at its own address, where it must be, and is, the
image's bytes, and gcc's code -- the C, its constants -- at
`0x600000`, above every chip select the reset code programs, and its
data at `0x6f0000`, with libgcc for the 64-bit division that
`int64_divide` and `uint64_divide` write as an operator.  The C does
its float arithmetic, conversions and comparisons through the image's
own routines (the bindings), never C's operators, so the link takes no
float routine of libgcc's; the link fails if it would, naming the
routine and its callers.  The libgcc is the CPU32's, with soft float, which
`tools/firmware/cpu32_libgcc.py` builds from GCC's source with the m68k
gcc, as m68k-elf's gcc builds its CPU32 multilib: the toolchain has no
such multilib, and its own libgcc is a 68020's with a 68881, whose
float conversions use the FPU and whose 64-bit division and counts of
leading zeros use `bfffo`, which a CPU32 traps on and a 68020
runs.  The source, GCC 15.2.0's files the build reads and no more, is
vendored in `third_party/gcc/` (its `README.md`), so that the checks
need no package beyond the m68k gcc; the build warns when that gcc is
another version.  The build, and `rebuild_link.py`'s link, fail on any
instruction the CPU32 does not have.  A C function the assembly calls is the image's own copy,
`__image_NAME`, so that the original's callers keep the original's
callees and argument layout until a function is replaced; gcc's C calls
gcc's.  `tools/firmware/function_check.py` (`make report-decompiled`)
then calls each C function's image copy and gcc's copy on mc683xx's CPU32, from
the same RAM, and compares result and RAM; any function failing, in
either image, fails it, and so CI (PLAN.md, "A rebuild that runs, in
readable C").  Each case lists everything that differs, every run of
differing memory and every differing effect, not the first alone.  A
difference whose cause is found and is not the C's is known
(`KNOWN`): the function counts as known while every difference of each
failing case matches the difference's pattern, and fails as any does
otherwise.  A case where both copies stop at what the harness does not
model is skipped only when they stop for the same reason, the same
kind of fault, trap and call, or no return; otherwise it fails.  A
pattern names only what differs: `os_report_process`'s callers print
its stack share from D5, which `os_report_processes` leaves holding the
address of `"%s"` (`0x16768`), so their pattern takes a line alike but
for that column, and its memory column, which D6 starts, is compared.  Both
checks (`tools/firmware/harness.py`) take a pointer left in RAM, at an
even address, as the same when the two point at the same place in the
same text, one in ROM and the other among gcc's constants or an
overlay's code: gcc keeps its own copy of a literal the image keeps in
ROM.  Two places in one region are never the same, however alike their
bytes, so that a changed state byte inside a long that reads as a ROM
address is seen (`pll.startup_state` 2 and 3 as `0x200` and `0x300`,
whose vector entries end alike), and an empty text is the same only so
too: gcc keeps `""` as any literal's end, so nothing before it tells
(`loopback_expect_next` and `sci.transmit_next` reset to `""`);
and a pointer to a C
function's image copy and one to gcc's copy are the same (a driver's
echo routine); and so are pointers into the same place of an image
object and its twin among gcc's constants, an object the C defines that
a names file labels in ROM (`third_party/firmware/analysis/IMAGE/names.tsv`,
`scpi-tree.tsv` and `installer-scpi-tree.tsv`, the generated trees'
rows; `harness.Twins`):
a node `scpi_node_find` returns, a list `scpi_header_step` leaves in
the path.  So too in a call's pointer result, the memory beside RAM
compared after it, and its effects, a kernel call's argument or a
routine's of the harness's recorded as the image's copy would pass it.
Where the harness gives a call one of the image's objects that has a
twin, the main tree's root list or a node, as below, gcc's copy is
given the twin, in its arguments and in the memory it starts with, so
that it reads the C's tree as the firmware's C does.  Each profile
gives the parser's objects of its own tree (`harness.ScpiObjects`):
the installer's functions get its console port, its tree's lists and
keywords, so that they read the installer's generated tree.  And a call starts with
A6 at a caller's frame on the harness's stack, its saved frame pointer
0, its return address the harness's and its first argument a name,
`"gpsx"` as `root_task` passes it, since the image's code may walk its
caller's frame (`float_raise` reads the return address there).
gcc keeps a frame pointer too (`-fno-omit-frame-pointer`), as the
original compiler did: `psos_pack_name` reads its caller's first
argument, the task or exchange creator's name, through the caller's A6;
and it addresses its locals through it, which stay where they are when
a task's function enters supervisor mode and A7 becomes the supervisor
stack.  And it pops each call's arguments right after the call
(`-fno-defer-pop`), where by default it may leave them and pop several
calls' at once, so that it never pops from one stack what it pushed
on the other, across `enter_supervisor` or a move back of the status
register.  The stack is filled with one byte
at a call's start, and each frame a `link` makes is filled with it
again, so that a local read before it is written, a message's bytes
its sender leaves unset among them, reads the same in both copies,
not what an earlier callee left where each copy's frames happen to
lie.  The EEPROM, chip select 9's 8 KB at
`0x400000`, is erased for each call and compared after it as RAM is;
gcc's code is above every chip select so that a read of the EEPROM
finds no code, and its data apart from its code, which the function check keeps
read-only.  The CPU32's libgcc is not PIC, so the link has no GOT, which
the toolchain's PIC float routines reached `_fpCCR` through.

gcc does not keep a word or long of its own at an even address
everywhere, `-mstrict-align` notwithstanding: it stores a packed
structure of four bytes, or fills a local text, by longs wherever the
object lies, and accesses a packed table's members by their offsets
from wherever the table does.  So an object gcc would put at an odd
address, where the image's is at an even one, is
`__attribute__((aligned(2)))`: the 58503A's `hmon_channels`, the unit
multipliers, the OS reports' local texts, `timecode_update`'s next
time of day, `reset_record_write`'s record, `gpsm_task`'s two
request entries, `status_screen`'s mode lines and the error messages'
table.  mc683xx's CPU32, which takes an address error for a
misaligned word or long, found those before the last; `rebuild_link.py` finds
an access at an odd offset from the frame or stack pointer in gcc's
code, as linked and compiled again with no function inlined
(`-fno-inline`), since where a frame's objects lie changes with what
is inlined into it, and fails on one; a switch's table of offsets,
which objdump reads as code, is left out, and the code after it read
again from the table's end.  `reset_record_write`'s record
lay at an odd offset beside its `full` flag only where `log_count` was
not inlined, as where a link calls the image's copy of it.  A static
table is placed by the link, not the frame: `rebuild_link.py` and
`make check-link` (`link_check.py`) also fail on a word or long access
in gcc's code, absolute or through an address register loaded with the
object's address, to an object of the C's data that lies at an odd
address or whose alignment, compiled again with each object in a
section of its own (`-fdata-sections`), is a byte's, so that another
link could put it at one.  `status_screen`'s mode lines lay at an odd
address in the 58503A's link, and its `:SYSTem:STATus?` took an address
error on a CPU32 where a 68020 reads on; the Z3805A's and the
Z3801A's, and the error messages' table every image shares, lay at
even ones by luck.

What lies outside memory the harness models, the same for both calls,
at its boundary rather than routine by routine.  `trap #7`, and
`trap #1`, which saves or restores a status register for `setjmp` and
`longjmp`, take the exception through the primary's vector table to
the image's own handler, on the supervisor stack, which setting the
supervisor bit makes A7 from a task's user stack, and `rte` returns
from it; the CPU takes them and returns itself ("The CPU").  A status
register's path reads what an instruction that sets the status
register left before the next one, and never SP at a return
(below, "The status register"), and an interrupt
is taken between two runs, the first stopped before the instruction
the interrupt comes before.  The kernel's traps, `#3` and `#4`, are
answered: for each service and I/O function (`psos.md`) the harness
knows, from the binding's stubs, the registers it reads and returns
in; a call records the service and those registers, a message by the
20 bytes from its `+4` the kernel copies and a write's buffer by its
contents, since a caller's buffer on its stack lies where its own
frame puts it, and returns no error and `0x6b000000`, an address
nothing is mapped at, in each result register, and `0x6a000000` in
each other register its code changes (`os.h`, the services' shapes:
A0 for a service that checks an id, D0 for one that may wait, D0, D1,
A0 and A1 for a device's read, write and control), keeping the
others; `request_x` fills its
buffer with that value, a read reads nothing and a write writes all it
is given.  A write to the QSPI (device 1) is recorded by the transfers
`qspi_queue_setup` (`0x20578`) queues from its buffer for the minor
device in D0's low byte, each at its width: a word of the buffer is a
transmit RAM entry, sent right-justified (MC68331UM 6.3.2.2), its low
bits as many as the transfer takes, 8, or SPCR0's BITS, 8 to 16, where
its command byte sets BITSE (6.3.5.1, Table 6-3; D.4.10, D.4.16), and a
transfer is recorded as those bits in the fewest bytes that hold them
(`harness.qspi_write_data`), so that bits it does not send are not
compared: three 12-bit transfers for the hex DAC and device 0, one
8-bit for device 11, two 16-bit for devices 5 and 9, one 16-bit for the
others, D2's count of 16-bit ones, up to 16, for the FPGA's block, and
one of D2's count of bits, 8 to 16, for its readback (`structures.md`,
"The QSPI's devices").  With the hex DAC's words recorded as 16 bits,
a planted 0xf000 in an unsent nibble failed `hdac_write_all`; at 12 it
passes, and a planted 0x0800, a sent bit, fails.  But a case starts with an id, another such address, in
`spoo_exchange` and `pllc_exchange`, as `root_task`'s creates leave
one, and `request_x` from either receives the message its receiver
expects (`structures.md`): a `spoo_request` for `scpi_task_create` at
priority `0x19`, as `scpi_task_start` sends it, and a `pllc_request`
setting `:SAMPle:INTeger` (descriptor `0x334de`) to 7.  The write of DUART channel B, the console's string
device and the SCI (devices 0, 2 and 3: `drtb_write`, `sci_write`)
sends the string at A0 whatever D2 holds and returns its length in D2,
as the routines do; service 8, `alloc_seg`, returns a segment of the
size in D1 from RAM's top quarter, and service 3, `ident`, a task
record there, one per name, each from the same place in both calls, so
that a caller uses it and RAM compares it.  RAM starts each case zeroed
but for the kernel's configuration and I/O table, which
`psos_config_init` copies from ROM at start-up (`structures.md`, "The
kernel's configuration"); the data area the configuration names as
`kernel_init` (`0x15cd8`) makes it, the image's own code run once on
those tables but for its calls of each device's function 0 and its
creates of ROOT and IDLE: the supervisor stack, the free lists of
exchanges, message buffers and task records, regions 0 and 1 and the
empty queue of tasks waiting on a region at `+0x64`, which
`os_report_regions` walks; the exchanges `root_task` creates, `gpsx`,
`plla` and `pllc`, each made by the kernel's own code for service 20,
`kernel_create_x` (`0x1537e`), on the list at the data area's `+0x14`
that `os_report_exchanges` walks; and the first long of the data area, the
running task's record, which is `ident`'s for the name 0.  And as the
image's own `status_init` (`0x2f480`) makes them, run once as a call
is, the segments it allocates kept: `status_object` and its seven
registers, its error queue and `status_ready` (`structures.md`, "The
status system"), which `root_task` sets up before it creates the tasks.  The devices -- the DUART
at `0x200000`, `0x300000` to `0x30ffff`, `0x500000` and the MC68331's
modules from `0xfff000`, the QSPI's RAM and the FPGA's ports behind it
among them -- are memory zeroed for each call, and each read and each
write of them is recorded; but the registers the polled routines wait
on read as the data sheets say the device shows them, by what it has
done (`harness.Status`): the DUART's SRA and SRB with TxRDY and TxEMT,
the SCI's SCSR with TDRE and TC, the QSPI's SPSR with SPIF and its
SPCR1 with SPE clear (MC68681; MC68331UM D.4.6, D.4.13, 6.3.5.1), each
after the case's busy polls of it since the call's start or the write
that starts the device again (TB, SCDR, SPCR1), and SRA, SRB and SCSR
with RxRDY or RDRF for the case's first reads, a framing error beside
it in some cases; and the DUART's input port reads a case's sequence,
one that bounces before it settles among them, which
`duart_input_debounced` reads until ten reads agree; and the Z3815A
4010's switch word at `0x302000`, which the others never read, a word
a case, clear, all set, bits 4 and 5 alone and three mixes
(`harness.SWITCH_WORD`).  The EEPROM's
write cycle is modeled too, its part not identified: after a write,
the case's busy reads of the cell give its complement and the next
its value, or, in a failing case, every read the complement; its
writes are effects, and its reads from the call's first write on,
where the routines poll it.  The cases' devices
(`harness.DEVICE_CASES`), by the case, are ready at once with nothing
waiting in the first, as before any was modeled, then busy for one to
five polls, with characters waiting, and failing.  So a poll's count
and order, `qspi_send`'s reads of SPSR, the debounce's reads and the
EEPROM's polls, are compared, not only what the routine leaves.  The
kernel calls and device reads and writes, in order, are a call's
effects, which the two calls must make alike; a
service the harness does not model stops a call, as an unmapped
address does.  A trap whose handler never comes back -- `#5`, the
kernel's return from interrupt, but from an interrupt the harness has
the case take, below, and `#11` and `#12`, which restart --
ends a call, as does a zero divide, which the common exception entry,
with no task's handler set, records before it spins (`restart.md`,
"The watchdog"), and a write to code.  On the board the
boot chip select is read only (CSORBT `0x6870`), but chip select 6
is write only over the same range, and in the Z3805A chip select 7
over the upper bank's, which CS1 reads (`restart.md`, "The chip
selects"), so a stray write by the primary reaches the flash's command decoder rather than raising
a bus error; with no unlock cycle before it the flash ignores it.  The
harness ends it as a bus error, which keeps a stray pointer from
passing unseen.  The installer's
writes to ROM's range are to the flash, as chip selects 6 and 7,
write only over the two banks' ranges, make them on the board,
and the flash is modeled (`harness.Flash`): its two pairs of
AM29F010s, a pair's parts a word's two bytes, each a command state
machine as AMD's Am29F010B data sheet gives it
(`third_party/amd/Am29F010B.pdf`;
`restart.md`, "The installer", "Erase and download"): the unlock cycles, program,
sector erase with more sectors in its window, chip erase and
read/reset, and while a program or erase runs, its status, DQ7's
data polling, DQ6 toggling, DQ3 for an erase, done after the case's
busy reads, or timed out, DQ5, in a failing case, until a reset.  So
`installer_flash_program_word`, `:DIAGnostic:ERASe` and
`:DIAGnostic:DOWNload` run to their end, the flash's contents compared
after a call as RAM is and its writes, and its reads from the call's
first write on, effects; the primary's ROM stays read only.  A write
the parts ignore, to a part reading its array that starts no command,
a stray pointer's, ends the call there, as one to the primary's ROM
does.  The Z3815A 4010's flash is one part, 16 bits wide, modeled as
its code commands it, Intel's command set, the part not identified
(`harness.WordFlash`; `restart.md`, "Erase and download (Vatican
installer, read)"): clear status, program, block erase and its
confirmation, and read array, and while a program or erase runs, its
status register, done after the case's busy reads, with an error bit
in a failing case; only the blocks its code erases and reads back are
modeled, and any other write ends the call.  Its primary writes it
too, through the two routines its reset unpacks into RAM, which the
profile's RAM starts with (`Profile.records`), so that its ROM is the
flash's model and not read only.  A case may take
an interrupt part way (`harness.Interrupt`), in both copies at the
same point of each one's own instructions: after the k'th read or
write of a variable by the routine itself, not by a handler, and every
so many after, before the next instruction once the mask lets its
level in, as the CPU32 takes one (MC68331UM 5.8.2): the status
register copied, supervisor mode, trace off and the mask at the
level, a four-word frame of format 0 on the supervisor stack, and the
handler from the vector table at the profile's vector base, the
device's own vector; and the kernel's return from interrupt, `trap
#5`, which the firmware's handlers end with, returns from it as `rte`
does, as the kernel does when the interrupt readied no task to switch
to.  The interrupt may present registers to its handler and make a
status register ready.  The QSPI's end of queue (vector 65, level 4,
as `qsm_init` sets QILR and QIVR) is taken after the first, second or
third read of `qspi.running` in `qspi_start`'s wait, its handler
`primary_user_65` clearing it through `qspi_isr`; the DUART's (vector
67, `duart_ivr_test`'s IVR, its level, not set by software, taken as
2, the mask the firmware raises around its DUART accesses) after each
read of `loopback_expect_next` in the loopback test's wait, ISR
showing TxRDY and then RxRDY as well, TB and RB one register of the
harness's memory, as local loopback has them, until the text is all
back; and the periodic interrupt (vector 66, level 5) after
`interval_wait_reading` sets `interval_tick_wait`, a tick short of the
one that signals its wait.  Without the `volatile` in `qspi_start`'s
wait or the loopback's, gcc reads the variable once and spins, and
the case fails, as does storing `interval_tick_wait` after the wait.
A case may also lay its arguments at the stack's edge, the caller's
frame unmapped, so that a read past those the image reads faults:
`float_raise`'s, each with only the operands its cause reads.  A case
may start registers its function reads as its caller left them
(`cpu.h`'s `CPU_CALLERS_REGISTER`) at values it can use, so that one
read for another shows, and give an SCPI handler's call record another
input port than the console's: `:DIAGnostic:QUERy:RESPonse?` from
another port copies the count at A3 of the text at A4 to A2, each a
buffer of its own, and `os_report_process` and its callers start D5 and
D6 a kilobyte and more apart.  With `CPU_CALLERS_REGISTER`'s asm
statement not `volatile`, as before `90b768e`, gcc reads one register
for two or three and all four fail; they pass with it.

Each case also measures the stack: a write on a stack is its own when
it lies at or above the stack pointer less 64 bytes, the most one
instruction pushes (`movem.l` of sixteen registers), so that a pForth
push on the data stack through A6 is not, and each copy's depth, from
where its call started the stack, so that gcc's 4-byte argument slots
do not count, is taken on its own stack and on the supervisor stack a
task's exceptions take.  A case differs when gcc's goes more than 192
bytes deeper than the image's, the next 64 bytes above the deepest it
goes now (`float_raise`'s soft-float frames, 176), or, on a stack with
a floor, memory of another use below it, more than 16 bytes deeper or
past a floor the image's stays above.  A console session's floor is the
pForth data stack's base, `0x70fbc4`, below its 1 KB return stack: the
image's `mem_rep` leaves 58 bytes of it, gcc's 56, and with
`libc_doprnt` called, not in line, 4 (and none under gcc 13), which
fails; a planted 256-byte frame fails anywhere.  The report counts
the cases deeper than the image's and lists the ten functions that go
furthest beyond it, each by its deepest case, and the room each console
session leaves above its floor.  A
branch to itself, `fatal_error`'s spin, ends a call halted, since no
interrupt comes but those a case takes;
and a call still running at its 1000th kernel call, a task's loop,
ends there, before making it.  A loop that makes no kernel call ends
where it counts to a count of the function's (`COUNTED_LOOPS`):
`root_task`'s idle loop at `idle_loops`' 101st write, odd, so that a
loop counting by more passes it; and an image's own
(`IMAGE_COUNTED_LOOPS`), which may make kernel calls: the Z3815A 4010's
`pllp_task` at its ninth pass, the byte `watchdog_pll`'s eleventh
write, its set-up counting two, so that a walk through its stages is
compared where it has got to.  Once the loop has read its counter, a
write of it by any instruction but the one that read it ends the call
too, as a split increment: the image's is one instruction, `addq.l #1`
to memory (`0x131dc`), which no interrupt divides, and a load, an add
and a store would lose a clear made between them, `klok_take_pending`'s
from the klok task at each 1PPS.  The C increments with `cpu.h`'s
`cpu_long_increment`, the same instruction.  Two calls that end the same way are
compared as if they had returned, but for their result, and both
leave the status register's system byte, its supervisor bit and
interrupt mask, the same.  What each did to the register on the way,
its masking and its restore, the system byte after does not show; the
check reads that from the image's instructions and the C's source, and
for a function that touches the register or calls
`set_interrupt_mask` traces it on each case's two runs, the path each
takes, and compares them (below, "The status
register").  Two that return leave its condition codes
the same too where the function's sidecar row returns in them
(`returns=ccr`), and nowhere else: no function the harness runs has
one now, the routines that do being register routines, not C
(`condition codes compared` in the report).  Two calls that return leave alike the
registers the function's convention keeps for its caller
(`harness.preserved_registers`): a C function's, the m68k C
convention's D2 to D7 and A2 to A6, and those its sidecar row's
`preserves` adds, `float_raise`'s A0 and A1, which its `movem` saves
(`0x5e940`) for the soft-float routines that call it; another
convention's only those its `preserves` names, or every one for
`all`.  A function that runs in a task starts as a task does, in user mode with its interrupts unmasked
(`TASK_STATUS`), its exceptions taken on a supervisor stack of the
harness's, so that its `trap #7` and move back of its status register
show (`root_task`'s, `0x13082` to `0x13098`).  Every task starts so:
its status register is its record's `+0x44`, which `kernel_create`
clears (`0x14e5c`) and the kernel's start, service 2, does not set,
since it takes no mode (`kernel_start`, `0x14ea0`, reads the task and
its entry); only IDLE's is set, to supervisor mode (`0x15eb4`).  Which
functions those are the export's direct calls give (`task_context`):
those reached from a task's entry -- the configuration's `root_entry`,
`root_task`, each entry `psos_start` is given, the two the pForth code
starts with service 2 in line, `console_task` (`0x1aedc`, from
`console_task_create`'s trap at `0x1aec6`) and `forth_spawned_task`
(`0x19f42`, from `spawn`'s at `0x1a012`), and each SCPI handler, which
the engine calls through the tree in the SCPI task.  One that nothing
else reaches runs every case in user mode; one that code in supervisor
mode may reach too runs every other case in user mode and the rest in
supervisor mode: a function that nothing calls, an interrupt handler,
the reset, a console word or a routine reached only through a table, a
task that opens with service 33 and runs on in supervisor mode,
`klok_task` (`0x10b1e`) and `spoo_task` (`0x20e5e`) and the
installer's `spoo_task`, and a function `spoo_run` (`0x20d66`) is
given, which it calls in its caller's mode before the spool task
starts and sends to the spool task after (`console_init`, from
`root_task` and spooled from `scpi_task`).  A function written by
hand is reached through its decompiled reading's calls, which the
sidecar lists ("calls", "passed"), not through the hand's.
Of the functions run, 606 of the primary's and 69 of
the installer's run in user mode alone, and 224 and 28 in both, figures the report prints and `make check-report-figures` checks against the last one it saved.  The image refers to a handler only from its node's setter
or query slot, 499 slots in 459 nodes, which only `scpi_call_handler`
(`0x29642`) calls through, from `scpi_interpret`, from `scpi_task`: no
console word, spooled request or timer reaches one.  A case of one whose copies both stop at a
privilege violation is run again in supervisor mode, as a caller in
supervisor mode would run it; none does.  One of the kernel's ways the
harness keeps for such a task: service 33, which `klok_task` and
`spoo_task` open with, returns in supervisor mode, the old status
register in D0's low word (`kernel_supervisor`, `0x158f6`).  A kernel call's argument, or a message's long, that is
a C function's gcc copy is recorded as its image copy, the same
routine: a task's entry for `psos_start`, `scpi_task_create` in
`scpi_task_start`'s message.  ident finds every name, but in the
cases `IDENT_FAILS` gives `root_task`, and in the odd cases of each
creator, a function whose sidecar's calls ask for a task by name and
create one (`creators_ident_fails`): there it finds none but the
running task's, error 1 and no record (`kernel_ident`, `0x14eda` to
`0x14eec`), so that `root_task` goes on past `spoo_task_create` to
create and start every task, and a creator's create and start, the
task's name and entry, are compared.  A creator is found, not named,
since a twin an image adds (the Z3815A 4010's `sci_scpi_task_create`)
would otherwise find its task in every case and never create it.  And the stack is filled with `0xa5` at a call's start,
so that a local read before it is written reads the same in both.
Each function runs eight cases: in the first six a pointer's buffer
holds bytes, and in the last two longs that are pointers, so that a
routine given a record of pointers runs on: into memory of the
harness's own, 64 KB at each address the fill's longs point into from
`0x31300000`, filled the same way, each 16 bytes text and a NULL.  The
seventh case's fill is `1010` over, every long of it `0x31303130`,
which holds itself, so that a list linked through a record's first
three longs never ends; the eighth's, `10141018101<`, points each of
those longs at the next one's place and the third at the NULL, so that
such a list ends (`list_unlink`, `klok_insert_sorted`,
`region_segment_containing`, `os_report_process`).  That memory, as
the EEPROM, is filled for each call, compared after it as RAM is, and
holds no code, so that a jump into either faults.  Then each case
runs again, poisoned: the bytes of RAM, in zero longs outside the
kernel model's segments and an overlay's code, that one copy alone
read in it, or either wrote and neither read, hold values that differ
by address (`POISONED`), so that a copy reaching another cell than the
image's, which zeroed RAM gives the same 0, differs on any path a case
reaches, a given or a state case's as much as the first's; no cell both copies
read changes, so that two copies alike take the case's path, and a
case in which the copies touched the same cells is not run again.  Some parameters are
given the image's own object their callers pass: by its name, an SCPI
formatter's `output` and the lexer's `input`, the console port's
object (`0x29e18`), and a header `path`, a buffer set back to a list
of the tree, as `scpi_path_reset` does, and a `scpi_child_list *`
that list; and a header's `keyword`, a `scpi_keyword *`, one looked
up in it: the list and the keyword drawn from the profile's tree as
the image holds it, every child list from the root down
(`harness.tree_lists`), by the function's key and the case
(`harness.header_target`), the keyword one of the list's nodes', short
or long, one of the list its default child holds, which a lookup
reaches through the default, or of none, so that a lookup finds a
node, directly or through the default, or none, below the root as
much as at it, and a generated tree that differs from ROM's shows (the
header resolvers' query, which indexes a node's two handlers, is in
range, 0 or 1).  `scpi_header_step`, which steps into a node's
children, and the installer's copy run a case more for every node of
their tree that has children, its list and its keyword
(`harness.tree_steps`, `STEPPERS`), so that each node's child list
pointer is read: 147 in the primary's tree and 2 in the installer's.
A parameter's token, a `scpi_keyword *` named otherwise, is by the
case a keyword of the main tree's root, short or long, of `:SOURce`,
or of neither.  A pointer into an object with a twin is the same only
as one to its twin's place, never as a literal, so that a list or node
of the C's that is not the twin of the image's differs, where both
start with a NUL, an empty text.  And by its
type, `status_object`'s model, one of its registers by the case, its
queue for a `status_error_queue *`, `aging_curve` for an
`aging_curve_state *`, `status_screen_snapshot` for a
`status_snapshot_record *`, and for a `scpi_step *` the first step of
`:SAMPle:INTeger`'s descriptor, the request's; and
`os_report_exchange` an exchange from the kernel's list, the case'th,
as `os_report_exchanges` passes each.  An SCPI handler,
named for its path, is given what `scpi_call_handler` (`0x29642`)
passes from the call record `scpi_interpret` builds: its parameters
start with the word at `+0x22` of each node of its path that holds
one, as `scpi_header_resolve` (`0x27d80`) lays them, the register
indexes of the `:STATus` queries (`:OPERation:HARDware` is 2 and 6);
and its record holds its node, its index, 0 for the setter or 1 for
the query, an arena, the parameters, the response, the console port as
input and output and the status model, as `scpi_task` passes them.
After the path's words, a parameter the node's handler entry takes
from a choice list holds its kind word, its converter's index, and an
index into the list's keywords in range, by the case, as
`scpi_parse_choice` (`0x26460`) gives it, `:DIAGnostic:TEST?`'s test
among them; and the installer's `:DIAGnostic:TEST?` one of its five
tests (`HANDLER_VALUES`).  The installer's handlers get such a record
too, from its tree, its console port and its status model.
The parser's own routines get such a record for
`:STATus:OPERation:HARDware:ENABle?` by the names `call`, `items` (its
node's response items, for `scpi_format_response`), `response` (the
record's response slot, for `scpi_call_handler`) and `context` (a parser
context as `scpi_context_init` fills it, for
`scpi_parse_message_unit`).  And
`function_check.py` starts the functions that read what their callers
set with it: `qsort`'s element size and comparator for its sorts and
swaps, as its one call gives them (2 and `satellite_compare`), and the
pllc task's request for those that read it after `get_setup_vars`,
the image's own run on the request `request_x` receives, or for
`pll_scpi_do_action` on `*TST?`'s action, and for
`validate_or_doaction`, which `pll_scpi_command` calls on every
request, each in turn; and the pForth dictionary for
`pforth_define_word` and `diag_words_define`, the image's own
`pforth_dictionary_init` run as `console_init` runs it first, since
with the dictionary pointer null a definition returns at once.  A
function's states (`STATES`) are what its zeroed RAM never reaches:
variables each case starts with at a value drawn for it, from a
generator seeded by the function's key and the case -- its image, region
and the address of the image's copy, never its name, so that a rename
draws the same cases (`function_check.draw_key`) -- an lvalue of the C,
`pll.fine_state`, whose address and size gcc finds, compiled into the
link as probes -- and routines both copies' calls of which the harness
answers in their place, leaving variables at drawn values and each
call's arguments recorded as an effect: `fine` and `enter_holdover`
start from the stage's states, the fit's sums and the counter's
reading, `counter_read` gives a drawn reading and `log_event` records
its code, over 2000 cases of their own each; `coarse`, `powerup` and
`holdover` start so too, from their states, `powerup` from `coarse`'s
and `fine`'s as well, so that their float arithmetic runs, which
bugs planted in it found the cases before never reached: `coarse`'s
EFC step, the TFOMs, and `holdover`'s TFOM and the EFC its aging fit
predicts, at uptimes about the fit's first entry and past it, with
given cases of their own for what the draws reach only now and then,
each found by a bug planted there: `coarse`'s and `holdover`'s debug
lines, `holdover`'s of a short block too; `powerup` as `coarse` or
`fine` finishes inside it, which sets the TFOM; and the EFC a fit of
`b` and `c` alone predicts, at those uptimes, where a 1-ulp difference
in the age shows; `root_task` draws
`pforth_at_startup`, the SCPI task or the pForth console.  And the
stack report (`task_stack_report`, its SCPI handler and `s_rep_word`)
starts with the running task's stacks, in turn both, part used
against the `0xabcd` fill, a user stack alone in a segment, and none,
the kernel's own supervisor stack part used or all zero; with a user
stack alone, each frame a `link` makes is filled with the segment's
address in place of `0xa5`, so that `task_stack_info`'s two unset
locals hold it wherever each copy puts them (`quirks.md`).  After
its eight cases a function may run cases of its own (`GIVEN_CASES`),
where the generated arguments never reach what its callers pass or
what its body treats apart: `pforth_define_word`'s argument and result
counts from `diag_words_define`'s table (`hdac_write` takes 2, which
found its loop's count read back from a register nothing set),
`bytes_equal_n`'s two strings of one length, `double_to_digits`'
digit count and mode as `doprnt` passes them, and a subnormal, an
infinity and a NaN for `frexp`, `modf`, `sqrt`, `log` and `fabs`.
And, each found by a bug planted in the hand-written C that the
generated cases let pass: the suffix matchers', primary's and
installer's, units from the generated tree's tables in ROM and
suffixes of each length of multiplier, known and not; the number
converters' numbers about each type's limits, past the tenths each
tests and past what its arithmetic wraps to; the parameter parsers'
numbers with a suffix, with and without units; `scpi_parse_text`'s
tokens for the installer's copy too; a status model of two registers
below the top for `status_clear_events`, and an error queue in each
state, its tail wrapping, for `error_queue_pop`; `:SYSTem:LANGuage`'s
texts in each case, `:DIAGnostic:TEST?`'s every choice and one past,
the installer's with the boot code's results set; `longjmp`'s buffer
and values, the status register it restores from the buffer, in every
case, its trace bits cleared (`JUMP_FUNCTIONS`), as `setjmp`, untraced,
would leave them, so that the CPU32 does not trace on from it;
`atexit`'s NULL and full table, `sign_extend_bits`' every kind of
width, and `console_port_read`'s read errors; each GPS message
through `gps_request_build`'s encoders; the line readers' echo as a
routine reading where the image's do, off and 0; `atoi`'s high-bit
characters; `log_read`'s entries of a page, each first argument past
a byte's or a word's range, with the log's lock set up, which every
generated case's zeroed lock fails before the page is read
(`LOG_READ_CASES`); and SCPI lines with high-bit characters, before and
in a keyword and after a number.  `setjmp`
leaves D1, A0 and A1 as it found them too (`KEPT_BESIDE`), and the
kernel's priority service returns an old priority of `0x40`, so that
`task_set_priority`'s step from it shows.
A variadic function runs too, its list after its declared arguments,
each a 4-byte slot, laid out alike for both copies as its callers push
it (`VARIADIC_CASES`): the printf family is given `vsprintf`'s
formats with their arguments, those whose output 80 bytes holds for
the routines whose buffer is 80, and its output is compared where it
goes, a kernel write's text, the polled DUART's or SCI's writes, or
the buffer; `log_write` an entry's format and its two longs, with the
log's cursor and lock set up; `float_raise` each cause's code, float
and double, arithmetic and math library, with its operands, NaNs quiet
and not, and underflows' shift counts and mantissas that round, with
`float_control`'s enables drawn.  And the parser's loop,
`scpi_interpret` and the installer's copy, runs SCPI sessions
(`SCPI_SESSIONS`): the console port as its input and output, an arena,
the trees, and a line of messages in the console's line buffer, which
the port reads before an empty read of the console, so that the input
ends; most end the session with `:SYSTem:LANGuage`, whose handler
returns, `"PFORTH"` for the primary and `"PRIMARY"` for the installer
(`installer::0x107f92`), and one runs to the kernel call limit.  Each
session has lines of its own, the primary's `"PRIMARY"`, which does
nothing, a query whose handler fails, `:LED:ALARm:MINor?`, and what
follows it, and `:DIAGnostic:TEST?`, the installer's `"PFORTH"`, an
execution error, and its `:DIAGnostic:TEST?` in range and out; and
lines from its tree, a query of a node of every child list below the
root, one with a query handler where the list has one, each by the
shortest header that reaches it, short forms and every third long,
each followed by `:SYSTem:ERRor?`, each a message of its own, so that
a header the C's tree resolves otherwise shows in what the session
writes (`tree_lines`).  The installer's tree pair is the image's, the
C's twin, gcc's copy given the C's.
And `console_init` runs pForth console sessions (`CONSOLE_SESSIONS`,
`CONSOLE_LINES`), the real interpreter on lines typed at it: each copy
runs its own `console_init`, which builds the dictionary with its own
`pforth_define_word` and `diag_words_define` and creates the console's
task, then its own copy of that task, `console_task`, entered as the
kernel starts it, its stack the words the create call gave it, in user
mode.  The kernel words are the image's assembly in both, and the
diagnostic words each copy's own C, through the wrappers its
`pforth_define_word` compiled.  The harness models the two devices the
console reads as their drivers read (`harness.READ`): the string
device gives the phrase `console_init` set, `0 !iodev`, and the
console's port, DUART channel B, then gives the session's lines, one a
read, as `drtb_read` gives a line; the session ends when the lines run
out or the task deletes itself, as `halt`'s hook has it do.  The output
is the trap #4 writes, compared in order as any kernel call is, and the
port's echo of each line, as `drtb_gets` echoes it through
`duartb.echo` (`0x10313c`): its characters, then CR and LF where the
line ends within the read's length, nothing when the echo is
`duartb_echo_none` (`0x1d570`), the settings' echo off (a session
starts with it unset, so its lines are echoed); each read records the
echo, the dictionary pointer, the data stack and the user area
(`harness.ConsoleLine`), compared as effects; and the dictionary, in
RAM, is compared as RAM.  The report counts the sessions on a line of
their own: of the 8 console sessions, 8 agree (`make
check-report-figures` checks the figures).  The sessions: arithmetic and printing in
decimal and hex, the stack left, a definition used, an unknown word
part way along a line and a word on the empty stack after it, hex
numbers, a negative one, the diagnostic words `adc_read` (1 -- 1),
`hdac_all` (6 -- 0), `hdac_write` (2 -- 0), `dmes_all` (1 -- 0),
`pr_efc` and `mem_rep` (0 -- 0) and `wr_eeprom` (2 -- 1), `words`, and
`halt` with a line after it, never read.  No word that would send to the
GPS engine, reset the unit or halt it is run.
And the stack between and above the arguments where the original reads
them holds the same pointers into the pointees in both calls, the
seventh case's fill, so that a function whose prototype leaves out an
argument its body reads, a local `in_stack_N` in gcc's C, differs.
A parameter that
points at a routine, of a function typedef whose parameters the C
declares (`printf_function`, `spoo_function`, `dac_measure`,
`write_function`), is given a routine of the harness's own at
`0x31400000`, one for each position, the same in both calls, whose call
is an effect, compared as kernel calls are: a `printf_function` formats
its arguments with the image's own `vsprintf` (`0x608fe`) into a buffer
of its own, records the text and returns its length; any other records
each argument where the image's routines read it, a char or `char_slot`
at a 2-byte slot's start and a char pointer by its text, and returns
`0x6b000000`, as a kernel service does.

The installer's functions (`installer::` in the sidecar) run on a
machine of their own, a profile of the harness's (`harness.Profile`)
in place of the primary's constants, and are counted apart.  Its RAM
starts as the entry at `0xa58` leaves it (`restart.md`, "Forced
installer entry with an unusable primary"): the records unpacked to
`0x100400`--`0x10aad2`, `decompiled_check.py`'s `installer_records`,
and ROM's first `0x400` bytes, the boot vector table, copied to
`0x100000`, its vector base, so that trap #1 and trap #7 take
`installer_trap_1` (`0x108466`) and `installer_trap_7` (`0x100f32`).
Its kernel's tables are as `installer_psos_config_init` (`0x1083b6`)
copies them, from `0x1084da` and `0x108578` to `0x10ab84` and
`0x10ab60`, and its data area, from `0x10b0c8`, as
`installer_kernel_init` (`0x1026de`) makes it, run to the same places
as `kernel_init`, whose bytes it is; its status object, `0x10ad06`, as
its root task, `installer_root_task` (`0x100d40`), has `0x107a00` make it, passing its address
to `status_create`'s copy (`0x105d98`), whose model, a register of it
and its error queue a parameter is given by type as the primary's
are.  The root task creates no exchange
itself; its spool's id, at `0x10afbe`, which `0x103efe` creates as
`"spoo"`, is a distinct id, from which `request_x` receives the SCPI
task's creator, `0x107886`, at priority `0x19`, as the root task sends
it (`0x100d20`), and a call's caller's first argument is that name,
`0x104088`.  Its one device, DUART channel B, writes through
`0x10380a`, `drtb_write`'s code, and a `printf_function` formats with
`installer_vsprintf` (`0x10aaa6`).  The arguments' buffers lie at
`0x900000`, outside RAM, which the installer's code fills, and are
compared as RAM is, pointers to the same literal or function the same;
the unpacked image is a place literals lie, as ROM is, and is kept
read-only: the harness protects whole 4 KB pages, and the image shares its
first and last with the vectors and its data, so a write there is
undone and ends the call as one to ROM does.  The primary's other objects,
from `aging_curve` to the kernel's exchanges, are not given; an SCPI
handler's record is, from the installer's tree.

Each image has its two profiles, chosen by the image's name
(`harness.IMAGE_PROFILES`, `harness.image_profiles`), the addresses
read from that image's own code: the Z3805A 3543B's above, and the
58503A 3704's (`58503a-3704.md`, "The function check").  The installer's
records are found in the image wherever they lie (`image_diff.py`'s
`installer_records`), not at the Z3805A's `0xbbd`.  The tables of
`function_check.py` and `bridge_check.py` were written for the Z3805A,
its `BASE_IMAGE`: another image runs every case with them, its
profile's objects given in place of the Z3805A's, but for what its C
does not name -- a Preset, or a field one names, an interrupt's watch,
a hook's routine, a region, a session's buffers, left out -- and for
`KNOWN` and
`SET_UP_REQUESTS`, which name the Z3805A's ROM and are its alone; a
given case's other ROM addresses are still the Z3805A's, given to both
copies alike.  Another image's known differences are its own, each
found in its code (`IMAGE_KNOWN`): the 58503A 3704's are the process
report's D5 share, as the Z3805A's, and its SCPI session's, which
reaches `:DIAG:OS:PROC?` and whose memory column also starts from the
D6 each copy of `scpi_interpret` leaves.

In the Z3805A 3543B image this gives 2042 functions, 1700 the
primary's and 342 the installer's, and every one but the 12 thunks
decompiles.  137 switches are recovered; `0x24ff2` and `0x25140`, a
`jmp (d8,PC,D6.w)` with no table load, are not, and need not be: each
enters an unrolled run of shifts part way, all of it code already
(`docs/scpi/README.md`).  Every function is named.  The output
is `third_party/firmware/decompiled/z3805a-3543b/z3805a-3543b.c`.

The project is kept as `third_party/firmware/ghidra/smartclock.gar`,
a Ghidra archive in Git LFS (install `git-lfs` to fetch it): restore it (File, Restore Project, or ghidra-mcp's
`restore_project`) to work on it, and archive it over that file after
work worth keeping.  The archive is made from a bare import done in a
neutral directory (`/tmp/smartclock/`), since a program records the path
it was imported from; `tools/ghidra/ArchiveProject.java` archives a
project without the GUI, as File, Archive Current Project does, run as
a pre-script of any headless run with the archive to write, the
projects directory and the project's name.  Run over the bare image, imported raw at zero
and analyzed, the scripts should reproduce a production image's
checked-in export, sidecar and `.symbols.ld` byte for byte
(`make check-export-drift`, below).  `NoSwitch.java` turns Ghidra's Decompiler Switch
Analysis off before auto-analysis and `SwitchPass.java` runs it once the
code is disassembled, one switch at a time in address order; the stock
analyzer applies its results across threads in a `HashSet`'s order, which
varies from run to run (`../records/firmware-z3815a-4010-waves.md`, "The
export and the checks").
`make ghidra-export GHIDRA=... PROJECT=... [IMAGE=...]` runs them for
an image, or every image, by the command and each image's values its
document gives, the Z3805A 3543B's (below, "Reproducing"),
which gives the archive's form too, and fails on any script's error.
`make check-export-drift`, with the same arguments, runs it and fails
if any committed export, `.c`, sidecar or `.symbols.ld`, differs from
the fresh one; it is not in CI, which has no Ghidra.
An exception in a script does not roll
back what it did, so save the program before each script that changes
it.

## Shared C

C that more than one image runs lives once, in
`third_party/firmware/rewritten/common/`; everything else stays in the image's
own `rewritten/`.  A function moves there only by these rules, so that
nothing is taken for common that is not:

1. **Same code.**  `image_diff.py` classes it *identical* or
   *relocated* in every image that will share it: the same
   instructions, differing only in addresses the linker fills in.  A
   *changed* function, however small the change, stays per image.
2. **Same data.**  Every type it touches is the same in each image:
   it comes from a header in `common/`, and each image's
   `check-layout.c` asserts the same offsets for it, each read at that
   image's own addresses, and every field it reaches through a global,
   whose offset an absolute address in the image's code holds.  A function that
   touches a structure laid out differently in some image stays per
   image, or is compiled once per image against that image's own
   header; it is never compiled once for all.
3. **Addresses stay the image's.**  Globals and callees resolve per
   image at link time, through each image's symbol file; `common/`
   holds no address.
4. **Every image proves the move.**  After a move, each image that
   shares the function reruns its function check and its console
   sessions, and its figures must not change.  A function wrongly taken for common fails one of them.
5. **Small steps.**  The libraries first (soft-float, the pSOS glue,
   pForth, the SCPI engine), then module by module, each move a commit
   of its own, so that a failure points at one move and reverts
   cleanly.
6. **A difference found later splits it.**  When a new image's copy of
   a common function differs, that image gets its own copy in
   `rewritten/`; `common/` is not edited to cover both with a
   condition.  A function the new image changes leaves `common/` for
   a copy in each sharing image's own C before the new image joins;
   one it lacks may stay, in a file of `common/` its export leaves out
   (below, "A file for some images").

**A file for some images.**  A file of `common/`'s C is shared by every
image that includes it, which need not be every image: an image's
export leaves one out with the exporter's `without=NAME`, by the file's
name, as it leaves out a header for a device it has not.  The rule is
lack, never change:

- An image leaves a file out only if it lacks every function the file
  defines: its export names none of them.  An image whose code of one
  of them differs, or which has a routine of that name doing something
  else, takes no copy of the file and no copy of its own beside it;
  the function leaves `common/` for each image's own C, by rule 6.
- The file is the unit.  A file left out by some images holds only
  functions those images lack, so that what it holds is what the
  images that include it share, grouped by what the others lack: a
  device or a command set.  `duart.c` and `duarta.c`, the DUART's
  input debounces and channel A driver, are the seven images' with a
  DUART, the 58503B 1.01.04 leaving them out; `duart_stop`, which the
  58503B has, its ACIA's, stays each image's own, and
  `duart_test_tx_b`, channel B's part of the loopback self-test, is
  `duartb_test.c`'s, the same seven images'.  `scpi_unsupported.c`, the
  root's unsupported four-letter entries, is the five images' that
  have them, the Z3817A 3752, the 58503B 1.01.04 and the Z3805A
  1.01.03 leaving it out.
  `hex_dac.c`, `interpolator.c` and `outer_oven.c` are the seven images'
  with a hex DAC, an interpolator and the outer oven's console word,
  the Z3817A 3752 leaving them out: the hex DAC's console words, the
  step of the low reference's DAC and the self-test's 36-bit shift;
  the interpolator's calibration's defaults, its references' readings
  and the self-tests' two entries for it; and the word `doven`.
  Five files are the five images' whose trees and console have what
  they serve, the Z3817A 3752, the 58503B 1.01.04 and the Z3805A
  1.01.03 leaving them out:
  `scpi_output_pin1.c`, the :OUTPut:PIN1 handlers;
  `scpi_diagnostic_tcoefficient.c`, :DIAGnostic:ROSCillator:TCOefficient's;
  `scpi_diagnostic_ser1.c`, :DIAGnostic:SER1:EGResponse's;
  `scpi_holdover_hysteresis.c`, :SOURce:ROSCillator:HOLDover:HYSTeresis's;
  and `console_phase_off.c`, the console's word `phase_off`.
  `oncore_decode.c`, the decode of a message's fields and the DOP and
  almanac status messages, is the six images' with the Oncore's
  decoded messages, the Z3815A 4010 and the Z3805A 1.01.03, the two
  with a Furuno engine, leaving it out; and `scpi_output_state.c`,
  :OUTPut:STATe's set handler, is the seven images' with the output's
  state, the Z3815A 4010 leaving it out.
  Five more go by what else an image lacks.  `duartb_settings.c`,
  DUART channel B's baud rate from the serial settings and its polled
  write, is the five images' whose port
  of that name is the DUART's, the 58503B 1.01.04, the Z3816A 4001 and
  the Z3817A 3752, where it is the SCI, leaving it out.
  `console_pr_1pps.c`, the console's word `pr_1pps`, is left out by the
  58503B 1.01.04 and the Z3816A 4001, and `pwma.c`, the GPT's PWMA pin
  forced to a level, by the Z3815A 4010, the Z3816A 4001, the Z3817A
  3752 and the Z3805A 1.01.03.  `bytes_equal.c`, the comparison of two
  counted byte strings, is the first three sharing images' alone, the
  other five leaving it out, and
  `installer/installer_duart_transmit.c`, the installer's channel A
  transmit interrupt and channel B polled write, is theirs and the
  Z3805A 1.01.03's, whose installer is the Z3805A 3543B's, the other
  four leaving it out.
  A function the same in some images but
  not in a file whose images are exactly those stays per image.
- The first three images to share `common/` (PLAN.md; the Z3805A
  3543B, the 58503A 3704, the Z3801A 3543) leave no file out, so that
  `common/` holds no file none of the three includes, and rule 1 still reads
  each function's class in each sharing image's diff against the Z3805A
  3543B; two or more images include each file.
- Rules 1 to 3 hold among the images that include the file; a type is
  in `common/types/` only when every image including its header lays
  it out the same (below, "A type header for some images"); and a
  comment cites no image's address, as anywhere in `common/`.

`make check-common` holds each file to it: each image whose export
leaves a file out must name none of its functions in its
`.conventions.jsonl`, and the images including it must be two or more,
those three among them.  `make check-exports`
(`tools/firmware/export_check.py`), which needs no Ghidra, checks that
each image's export names the hand-written file, `common/`'s or the
image's own, that defines each function it names, by the file's name,
in its sidecar's `rewritten` and its C's `rewritten in` comment alike,
that every file it includes exists, that its includes are a blank
line apart as the exporter prints them, that each run of consecutive
`.set` lines is in ascending name order as it writes them, and that each sidecar
function's name and note are what the image's names files give it
today, so that a function moved or a file removed with the export
edited by hand, or a names-file row changed without one, short of a new
export, fails.  The alternative, a file for any set of
images that share a function, those three lacking it too, would
leave `common/` with files that only later images
include; it is not taken.

**A type header for some images.**  A header of `common/types/` is
shared by the images whose `smartclock.h` includes it, which need not
be every image, so that a type several images hold the same is
defined once, not copied into each: `gps_poll_monitor_state.h`, the
poll monitor's states, is the three images' with one, the 58503B
1.01.04, the Z3805A 1.01.03 and the Z3816A 4001.

- Two or more images include it.
- If some image leaves it out, each image including it uses it: a
  field, global, parameter or return typed with one of its types, or
  an enumerator of it referenced.  One every image includes need not
  be used by each.
- An image that leaves it out holds none of its types the same under
  that name in its own `smartclock.h`: the copy goes, the header is
  included.  A type of that name laid out otherwise is the image's
  own.
- Code of `common/` naming one of its types, or an enumerator of it,
  is shared only by images including it.
- The first three images to share `common/` need not include it: the
  rule that they leave no file out is of `common/`'s C, which an
  export includes, and a type header is none.

`make check-common` holds each header to it.

**How the build uses it.**  `common/` is laid out as `rewritten/` is
(`bindings/`, `installer/`), and an image that shares it gives the
exporter two folders, `rewritten=third_party/firmware/rewritten/common` before
its own: the export includes `common/`'s headers, then its own, and
`common/`'s files, then its own, so each image compiles the shared C
in its own translation unit, against its own export's types,
prototypes and globals (rules 2 and 3).  One translation unit lets a
file name what a file included before it defines; none does.  A file
names only what the export declares, what the headers it includes
define and its own definitions, so that what two files share, a constant, a
type or a static helper, is a header's, whose first comment says who
shares it: `common/ti.c`'s registers' loads, which each image's
`ti.c` calls, are `common/ti.h`'s, and the Z3815A 4010's
`MONITORS_REFERENCE_VALID`, which its `pll_stages.c` stores, is its
`monitors.h`'s.  `make check-alone` (`tools/firmware/alone_check.py`)
holds every image to it: it compiles each `.c` the export includes on
its own, after the export's declarations and every hand-written
header, a precompiled header compiled once, so that a file naming what
only another file defines fails, which the one translation unit
would let pass.  A shared type is defined once,
in a header in `common/types/`, which each sharing image's
`smartclock.h` includes and the exporter skips, since the export
declares the program's types itself; Setup expands an `#include
"PATH"` in a `types=` header, which Ghidra's parser takes none of.  An enum
whose members differ between the images is split rather than shared
whole: the run of members the images have in common, at the same
values, is a `common/types/` header that each image's definition
includes among its members (`status_scpi.h`, the SCPI standard's head
of `status_condition_code`; `gps_request_sender.h`, the GPS requests' senders to 2;
`satellite_cell_status.h`, the status screen's satellite cells to 4;
`satellite_health_class.h`, `satellite_track_class`'s classes to 3;
`timecode_format.h`, the time code's formats to T2;
`scpi_tcode_format_choice.h`, :PTIMe:TCODe:FORMat's keywords F1 and F2), the rest the image's own, so that no value changes.  A record is not split: one that differs in any image, in a field, its length or its tail, is entirely each image's own, in each image's `smartclock.h`, and `common/types/` holds no shared head of a per-image record (decided 2026-11-06).  A shared function that names such a record leaves `common/` for each image's own file, the same C in each (`boot_selftest_results`, the boot code's self-test results, whose last word the Z3815A 4010 keeps as the output latch's shadow, where the others keep a byte and its pad, and `installer_scpi_query_DIAGnostic_TEST`, which names it; `counter_configuration_fields`, which the Z3815A 4010's eight FPGA registers took from `counter_work_state.h`, and `counter_init`; `fconf_regs`, eight there, took `fpga_read` and `fpga_address_sweep_debug` from `common/fpga.c`).  No shared head of a record is left: `gps_request_entry`, a GPS request, two bytes longer in the Z3815A 4010, is each image's own too, its shared head of fields to `sent` backed out the same day.  The split enums' heads above stay in `common/types/`, by decision, as shared code names their members; two went back to each image's `smartclock.h` when the Z3817A 3752's split left no shared code naming their members, its own enums sharing none of them: `qspi_device`'s devices from 1 and `fpga_bit_index`'s FPGA bits; the more aggressive commonizing pass planned for later revisits them.  To shared code such an enum is the same when its storage is
and the members the code names are the shared run's; one whose members it
names none of, a field's type in a shared record (`gps_request_code`
in `scpi_numeric_param`), need only have the same storage.  A comment in `common/` cites no address: a
function by its name, a place in it as `name+0xoff`; a device's
register, the board's, is no image's address.  `make
check-common` (`tools/firmware/common_check.py`) checks rules 1 to 3
for every file there: the diff's class of each function it defines or
binds, the same declaration in each sharing export of all its code
names (types, enumerators, constants, macros, callees' and globals'
types), each shared type in a `common/types/` header every sharing
`smartclock.h` includes or in `include/`, with the same layout in each
`check-layout.c`, each enumerator it names in one too, a split enum's
storage the same, each field it reaches through a global asserted in
every `check-layout.c`, and no address.  The layouts compared are each
image's own: `tools/firmware/layout_addresses.py`, which `check-common`
runs first, fails where a seeded image sharing `common/` has a
`check-layout.c` that asserts a layout at its base's addresses, as it
began, rather than at its own,
derived from the image's code (the address an instruction aligned with
the Z3805A's names) and its export (a global's address), so that a
field the image's code reaches elsewhere fails `check-types`; and,
for every image sharing `common/` and every record, the image's own
types too, where a check's last address, its record's start, lies in
RAM inside a global the export types as a record, that global must be
of the check's type or hold one, so that a check left at its base's
addresses, which lie in another of the image's globals, fails
(the Z3815A 4010's `gps_statistics` passed so, asserted at the
58503A's addresses, inside another of its globals); and a check's record
may not lie in a label the names leave untyped, unless
`layout_addresses.py`'s `UNTYPED_HOLDERS` names it with why (none
now), since a check there is as unseen.  An aligned instruction counts toward
an address only where it names one inside the global the image's
export declares under the base's global's name: one naming another
object, the image's routine working on something else or the alignment
having paired two instructions that are not each other's, says nothing
of this one (the Z3817A's SCI routines, aligned with the Z3815A's for
DUART channel B; `z3817a-3752.md`, "Types").  Rule 1
masks addresses and so cannot see an offset an absolute address holds:
the 58503A's `gps_receive` counted frame and checksum errors at the
Z3805A's offsets while its `check-layout.c` asserted the Z3805A's
addresses; nor a constant in ROM's range, which it masks as one: the
installer's `:DIAGnostic:ERASe?` reads the flash from `0x10000` in the
three and from `0x20000` in the Z3815A 4010, the same instructions, so it
is in each image's own `installer_scpi_diagnostic.c`.  Nor can it see a call to another routine, a callee's address
masked like any other: the Z3815A 4010's `console_write_polled` polls
the SCI where the others' poll channel B, the same instructions, so it
and four more like it are each image's own C
([`records/firmware-z3815a-4010-waves.md`](../records/firmware-z3815a-4010-waves.md),
"The export and the checks").  `check-common` checks the callees too:
for each function `common/` defines, the routines each sharing image's
code refers to -- its calls and jumps, a fall through to the next
function, an address it takes, the tail of another function it branches
into, a thunk and what it goes to -- must be the routines its C names,
as clang parses it: its calls, the routines of a table it refers to, the
routines its bindings' and asm statements call, through every static
function it reaches, and a routine whose C is the body of a static
function it reaches (`status.h`'s, `scpi_engine.h`'s).  Each way: a
routine the code calls and the C does not name fails, and one the C
names and the code does not call.
Where the image and the C differ for a reason, `common_check.py`'s
`CALLEE_EXCEPTIONS` names the function, the routine and the reason, by
kind: the code repeats in place a routine the C calls (`labs`, `abs`'s
code; the `pps` stubs' kernel calls); calls a routine for what the C
does with an operator (`format_duration_short`'s `ldiv`); takes a
routine's address as data (`random_dither`, `start_nothing`'s first
byte); calls the soft-float routines by other entries than the C's
bindings (`log`, `pow`, `sqrt`).  An exception that no longer matches in each of its images
fails, so that none outlives its cause.  The check reads names: two
images' routines of one name are the same to it, and a misplaced name
shows only where the code calls an address no name or another name
holds; nor does it see the routines a table in ROM holds, which the
code reaches through the table's address.

What is shared, counted by `make check-common` from the files:
`common/` holds 918 functions the exports name and 222
static helpers, in 247 files; the rest is each image's own:
638 functions the Z3805A 3543B's export names, 753 the
58503A 3704's and 620 the Z3801A 3543's.  Each image's
hand-written C is the two together, as its link check counts it.

What could be shared yet, the copies a join sent back to each image or
a port copied, is `docs/firmware/common-copies.tsv`, which `make
common-copies` writes and `make check-common-copies` checks against
the files (`common_check.py --copies`): each function two or more
images' own C defines, which images lack it, which copies are the same
text, comments and white space aside, how the others differ, and
whether the diffs class the same copies identical or relocated.  Same
text is a candidate, not a move: rule 2 is checked only once the
function is in `common/`.
1339 functions are defined in two or more images' own C, 1259 of them the same
text in two or more, 762 the same in every image defining them, and 155
with a copy differing from the most images' by a constant or a name alone.

## The verification

Three tools in [`tools/firmware/`](../../tools/firmware/), Python under
uv on mc683xx's CPU32.

**The rebuilt link** (`rebuild_link.py`).  Each assembly piece at its
own address, where it must be the image's bytes; gcc's code at
`0x600000`, above every chip select, its data at `0x6f0000`; ROM data
in place.  The image's copy of each C function stays in place, renamed
`__image_NAME`, so both copies share one address space and the
assembly keeps calling the original.

**The function check** (`function_check.py` on `harness.py`; `make
report-decompiled`).  Each C function's image copy and gcc copy are
called on the CPU from the same constructed state: the image's
arguments where the sidecar says the original reads them, gcc's in
4-byte slots.  Compared after each call:

- the result, pointers by target (identical text in ROM and in gcc's
  constants is equal; a C object and its ROM twin are equal,
  `harness.Twins`);
- RAM, the EEPROM, the harness's pointee memory, the installer's flash;
- effects, in order: every kernel call with the registers its service
  reads, messages by content, device reads and writes, QSPI transfers
  by the words queued, calls to routines the harness passes in;
- the pointers to literals the function's own code passes the C
  functions its sidecar lists it calling, by routine and argument
  (`record_calls`, `harness.calls_differences`): each one one copy
  passes the other must pass there too, the same address or, one in
  ROM and one among gcc's constants, the same text; another place in
  ROM, however alike its bytes, is not.  So an argument nothing the
  call leaves shows, a log text an entry is not written with, is
  compared.  They are compared however often each is passed, those
  both pass in the order first passed (`harness.calls_order`), so that
  two texts logged the other way round differ, and only where both
  copies pass such a pointer: a copy may pass a text it built where
  the other passes a literal.  gcc's copy is compiled for the check
  with its inlining of small and called-once callees off
  (`NOT_INLINED`), so that each call the C makes is a call there, as
  each the image makes is, where a hook at the callee's entry sees it;
  a helper the C defines static, which the image has no copy of, makes
  its calls for the function that called it, found back through its
  frames (`RebuiltCode.owner`).  A function declared inline, a
  binding's asm statement or one that must run in its caller's frame,
  stays in line;
- the numbers the function's own code gives the soft-float routines
  (`record_operands`, `harness.operands_difference`) and the values,
  not pointers, it passes the C functions it calls
  (`harness.passed_differences`): a case in which each copy has one the
  other never has differs.  So a wrong constant differs wherever a case
  runs its use, though the case hide its effect: a step multiplied by
  0, a limit both copies' variables are below, a count of entries of an
  empty history.  One copy alone may have more, an operand computed
  again;
- callee-saved registers (D2-D7, A2-A6 and any `preserves`), the status
  register's system byte, and the condition codes where the convention
  returns in them.

The constructed state:

- RAM zeroed but for what start-up makes, by the image's own code: the
  kernel's configuration and data area (`kernel_init`), the exchanges
  `root_task` creates, the status system (`status_init`); the installer
  on its own profile, its RAM as its entry at `0xa58` leaves it.
- A kernel model at traps #3 and #4, from the bindings' stubs: each
  service's results set to a sentinel at an unmapped address, each other
  register its code changes set to another, the rest kept; segments,
  task records and the messages a receiver expects modeled further.
  ident finds every task, but in a creator's odd cases, a function whose
  calls ask for a task by name and create one, found by its sidecar's
  calls, not named, where it finds none, so that the create and start,
  a task's name and entry, are compared (`creators_ident_fails`).
  Traps #1 and #7 run the image's own handlers.
- Device models from the data sheets, ready at once, busy for one to
  five polls, with input waiting, and failing (`harness.DEVICE_CASES`):
  the DUART, SCI, QSPI, a debounced input port, the Z3815A 4010's
  switch word, a word a case, ports E and F, each pin a discrete
  input's level a case or, an output or a bus pin, its latch
  (`harness.PORTS`; MC68331UM, 4.9), the EEPROM's write
  cycle, and the installer's two pairs of AM29F010 flash parts, each a
  command state machine with status polling (`harness.Flash`), or the
  Z3815A 4010's one 16-bit part, which its primary writes too
  (`harness.WordFlash`).
- Cases: eight generated per function (byte buffers, then pointer
  buffers, one fill making an unterminated list and one a terminated
  one), and every case again, poisoned: the bytes of RAM, in zero
  longs outside the kernel model's segments, that one copy alone read
  in it, or either wrote and neither read, set to values that differ by
  address (`POISONED`), so that a copy reading or writing another cell,
  which zeroed RAM gives the same 0, differs, on whatever path the case
  reaches; a case with no such byte is not run again.  A cell both read
  is left, so that two copies alike keep the case's path; a wrong cell
  read where the other copy reads its own alike shows only through its
  value's effect; given cases where generated ones miss what callers pass
  (`GIVEN_CASES`), the devices a case answers as among them
  (`DEVICES`) and the EEPROM's records each reader reads, good and bad,
  where every other case finds it erased (`RECORD_READERS`); preset
  variables and hooked routines per case (`STATES`), each of which,
  and each given case's preset, hook and record, must name what the
  image's C has, or the function fails, but for those listed as meant
  for another image's C (`MEANT_ELSEWHERE`); variadic argument lists (`VARIADIC_CASES`); SCPI sessions
  through the parser's loop, a query below every child list of the tree
  (`SCPI_SESSIONS`); pForth console sessions, each copy's own
  interpreter and dictionary on typed lines (`CONSOLE_SESSIONS`).
- Context: a function reached from a task's entry runs in user mode,
  one also reached from supervisor code in both.  A case may take an
  interrupt part way, at the same point in each copy, with a CPU32
  exception frame (`harness.Interrupt`).

A difference whose cause is found and is not the C's is known
(`KNOWN`), and counts so only while every difference of every failing
case matches its pattern: each case's comparisons list everything that
differs, every run of differing memory and every differing effect, so
that a known difference hides no other:

- `os_report_process` and its three callers print D5, which
  `os_report_processes` leaves holding the address of `"%s"`
  (`0x16768`): a firmware fault.
- `log_event` pushes only its message's format (`0x31a0a`), so the
  entry's two longs are whatever lies above it, its return address and
  the long holding its `char`, each copy's own: they differ, with their
  page's checksum, and nothing else does (`LOG_EVENT_FILL`).  The C
  logs the image's own texts (`log_text_*` in `names.tsv`), so that an
  entry's format, an address kept in the EEPROM, is the image's.
- `gps_debug_status` clears the byte below an empty text, the lowest of
  its saved A4 (`0x49384`): a firmware fault.
- `satellite_status_list` keeps the visible satellites not in its set
  in a local list of 12 (`0x4985e`), which more overflow: in the image
  over its end pointer, so that its blank entries run to the end of RAM
  (`0x499de`), in gcc's frame over whatever gcc put there.  A firmware
  fault, in each copy's own frame.

**The comparisons' edges** (`boundaries.py`, in the function check; its
own tests, `make check-boundaries`).  A case whose variables lie on one
side of a comparison agrees whatever the C compares with, and a cell
read for another passes while both hold 0.  So the check takes from the
image's own code what it compares -- a compare or a switch's bound, a
test of zero or of bits, and each call of a soft-float compare -- and
goes on from a function's cases: it watches the image's copy run, takes
the cell the compared value came from, sets it so that the value lies
just below, at and just above the other, or is each of a switch's
cases, each of a mask's bits alone, none and all the rest, and runs
both copies on each state that reaches an edge or code no state
reached.

- The cell is found by its value: one the run read before and that held
  the value, its negative or a conversion of it, the last read first;
  or, for a value computed from it, by the slope two runs give.
- A called C function's result is such a cell too: the function is
  answered in both copies in its place, its pointers to the caller's
  locals given zeros, and so is one that may write the cell.
- Where code is left that no state reaches, each comparison on the way
  is turned in turn from each state, a new path kept as a state; and a
  state's zero cells are filled with distinct values, so that what a
  zero hides shows.
- A state may be one the firmware never leaves.  A boundary case is set
  aside, not failed, where the image's own run depends on what its
  frame held or where it lay, or where the copies call an answered
  routine differently; `NOT_LOOKED_ON` and `NOT_ANSWERED` name the few
  functions no such state is good for.

The report gives each image's comparisons with a constant, how many had
every edge reached, some or none, and by function which edges none
reached ("edges not reached").

**The status register** (`status_register.py`, in the function check;
its own tests, `make check-status-register`).  A run compares the
system byte a call leaves, not what the function did to the register on
the way: one that masks interrupts, works and restores leaves what one
that does neither leaves.  And Ghidra's decompiler renders none of it
-- not `ori #imm,sr`, `andi #imm,sr`, a move to or from SR, nor the
restore after `enter_supervisor` -- so C taken from the export loses
its masking without a sign, as `qspi_transfer`'s, `qspi_release`'s,
`qspi_acquire`'s and the leap second's two arming routines' did, each
found by hand.  So the check reads it, without running anything, for
every function written by hand:

- from the image, each instruction control reaches from the function's
  entry that reads SR, writes it, ors, ands or exclusive-ors a literal
  into it, moves USP, stops or returns from an exception, and each
  call of a function, in address order.  Branches, fixed jumps and a
  jump's table of cases are followed, into the middle of another
  function too, since a tail two functions share is each one's own (the
  leap second's arming pair); a jump to a function's start leaves.  A
  call of `enter_supervisor` is an event of its own.
- from the C, as gcc preprocesses the image's translation unit, each
  call of `cpu.h`'s helpers, the C's only way to the register, and each
  call of a function the image has, in source order, a call's arguments
  first.  A function the image has no copy of (a static helper,
  `cpu_interrupts_mask_all`) stands for its body wherever it is
  called, and so does a routine top-level assembly defines, by what it
  calls (`CPU_GIVING_CALLERS_CCR`).  `cpu_interrupts_raise(mask)` is an
  `ori` of its mask, `cpu_interrupts_at(level)` that and the `andi`
  that lowers to the level, each with a save before it only where its
  result is used; `cpu_sr_write` of a constant is a write of that
  literal.  Assembly in the C that names SR, USP, `stop` or `rte`
  outside the helpers agrees with nothing.

Each side's calls before its first event of the register and after its
last are dropped; the two lists must then be equal: the same events,
of the same kind (save, or, and, exclusive or, write, write of a
literal, enter supervisor, stop, rte, move usp), with the same literal,
and the same functions called between them, in the same order.  A
function whose instructions touch the register and whose C does not,
or the other way round, fails; so does one that masks to another level,
raises where the image sets a level, or restores before a call the
image makes masked.  A difference is known by the rule that excuses a
case's (`KNOWN`); none is.

**Paths.**  The reading orders the image's events by address and the
C's by source, which agree only where the C is laid out as the image
is, and says nothing of which events a path takes, a loop's bounds or
a condition.  So the runs trace them too (`status_register.Trace`).
For each function written by hand whose image copy or C touches the
register, or calls `set_interrupt_mask` or `enter_supervisor_mode`
(either profile's copy), a hook reads every instruction both copies
run on each case, at the function's own level: a static helper of the
C's, an assembly wrapper or a local subroutine of the image's is read
in place, a call of one of the sidecar's functions is an event of its
own and its body is the callee's, and the instructions run inside an
interrupt the case takes are left out.  An event is what an
instruction does, not how: each instruction that sets the register
(`ori`, `andi`, `eori`, a move, an `rte`) is a write of the system
byte it leaves, read before the next instruction, so that the C's
read, or and write is the image's `ori`; a read of the register is
nothing; a call of `set_interrupt_mask` carries the interrupt mask it
is given, as the callee's copy reads its argument.  Each copy's events
before its first that touches the register, or calls one of those two,
and after its last are dropped, and the two must then be equal, case
by case: a mask given another level, a restore left out on one arm, a
condition turned round, a masked stretch the C takes once where the
image takes it in each pass of a loop, a call moved out of it, each
fails the function.  A case both copies stop alike, skipped, compares
its paths up to there.  A difference is known by `IMAGE_KNOWN_PATHS`;
none is.  The first run found one in every image: `status_snapshot`
copied `interval_mean_flag` and the byte after it with `memcpy`, a call
within its masked stretch the image does not make (a word's move,
`0x4a698` in the Z3805A), which no run compared, the run's calls being
those of the image's callees.  The cost is a Python call for each
instruction run in the traced functions' cases, and none in the rest.

A path compares only the cases run, so the report says how far they
reach on the image's side: each event of the image's walk that touches
the register, and each arm of a branch whose arms lead on to different
such events, or, between two of them, to different calls.  A function
some event or arm of which no case reaches is listed (`arms not
reached`), with them, and not counted as reaching every one.  Given
cases reach the rest where a variable, a device or a service failing
can (`PATH_CASES`; a case may have the kernel's services fail by
number, `FAILING_SERVICES`, which the harness's kernel otherwise never
does).  What none reaches is `installer_scpi_set_DIAGnostic_ERASe`'s
second try, which follows an erase that shows neither DQ7 nor DQ5 for a
million polls, past `STEP_LIMIT`'s instructions.  Where
every one is reached and every case agrees, the reading compares the
register's own events alone, the same ones as many times each in any
order: the paths compare the order and the calls between them, so that
C touching the register need not be laid out as the image is
(`qspi_acquire` takes a free lock in its first arm, the image in its
last, `qspi_acquire+0x74`).  Elsewhere the reading compares the order
as before.

What a path does not see:

- Paths no case drives.  Every event and arm reached is not every
  path: the combinations of a function's branches, a loop's passes,
  are as many as the cases make them.  An arm of the C's that the
  image has no counterpart of is not measured, though the reading
  counts its events.
- Interrupts.  What runs inside one is left out; a handler's own
  masking is its own function's to trace.
- Code reached only through a register is run and read, but the walk
  that measures the reach does not know it, and its events and arms
  are not counted.
- Assembly.  A routine the C binds to is the image's bytes in both
  copies, and a call of it one event; a function whose copies are both
  assembly is not traced.
- A callee the harness answers in its place (`STATES`) may leave no
  event in either copy.  A function called again from within its own
  callee, before that call returns, is not read rightly: a return is
  known by its address alone, the harness never reading SP there.
- A write is compared by the system byte, not the condition codes,
  each copy's own; of the calls' arguments, only `set_interrupt_mask`'s
  mask.
- The C's order of unsequenced evaluation is gcc's: a save, write or
  call in arguments gcc evaluates in another order than the image's
  compiler did differs, as it should, but the cure is to sequence the
  C, not to reorder it.

What the reading does not see, where no path covers it:

- Order is address order against source order, not a path's, for a
  function whose paths do not reach every event and arm, or differ:
  such C must be laid out as the image is.
- Between events only calls are placed.  A store moved out of a masked
  stretch, with no call to either side of it, reads the same.
- A call through a pointer or a register is no event, and code reached
  only through a register, other than a recognized jump table, is not
  read.
- A literal the image loads into a register and then moves to SR reads
  as a plain write, and C must write a variable there to agree.  C
  that ors SR itself (`cpu_sr_write(cpu_sr_read() | mask)`) reads as a
  save and a write, and fails against an `ori`.
- The condition codes' instructions (`%ccr`) are not events.
- The arguments of calls are not compared here: the mask
  `set_interrupt_mask` is passed is a path's.
- Only functions written by hand are read.  An assembly routine,
  `enter_supervisor` or the kernel's, is the image's bytes
  (`check-decompiled`), and the C's binding to one is one instruction
  or a call.
- The C is read as text, not parsed: a member or a local named as one
  of the image's functions and called would read as a call of it.

**Planted bugs.**  Each part of the harness catches a bug planted in
the hand-written C that the generated cases alone miss, for example: a
clobber left out of a binding (A1 of `float_add`, D7 of the mutexes,
D6 of the clock record); a log text at another image's address, a
task created under another's name or at another's entry, a flag
cleared at another's address, each the 58503A's in the Z3815A's
ported C
([`records/firmware-z3815a-4010-waves.md`](../records/firmware-z3815a-4010-waves.md));
a wrong `Scc`; `volatile` removed from a
polled wait; a debounce one read short; a wrong flash unlock address;
two SCPI root children swapped; a pForth diagnostic word's arguments
swapped; a wrong RAM write or console line after a known difference
(`log_erase`, `os_process_report`); a copy stopping differently from
the image's (`installer_status_register_setup`); D1 or A0 out of
`qspi_transfer_raw`'s clobbers, seen only on a completed transfer;
and, each caught by the check's coverage pass
([`records/firmware-z3815a-4010-waves.md`](../records/firmware-z3815a-4010-waves.md),
"The function check's gaps"), a
log text passed through a static helper (the Z3815A's and Z3805A's
`fine`), two alarm texts logged the other way round
(`alarm_hardware_update`), a condition's bit, PORTE's and PORTF0's
masks, the antenna's bounds and a parameter record's field read for
another; and, in `qspi_release`, its masking left out, its restore
left out, level 6 for 4, the mask raised where the image sets a level,
and the restore moved before the hand-on, of which a run catches the
second alone and the status register's reading and its paths every
one; and two its paths alone catch: `ram_pattern_test_locked` giving
`set_interrupt_mask` level 6 for 7, and `eeprom_write_page` masking
once around its five tries where the image masks in each.  (above,
"Hand-written C"; PLAN.md.)

**Other checks**, in `make check-decompiled`:

- `decompiled_check.py`: the export compiles with m68k gcc, and every
  assembly piece is the image's bytes, assembled alone and in the link.
- `bridge_check.py`: each binding, called from a gcc-compiled function
  that keeps 14 values live across it, against its routine called from
  registers; `qspi_transfer_raw` also on transfers the QSPI's interrupt
  completes, which the generated cases never reach (`given_cases`), each of
  which must run.
- `module_figures.py`: `modules.md`'s figures.

**The link check** (`make check-link`, `link_check.py`).  The image
links from the export's declarations, the hand-written C and the
assembly alone, the decompiled C left out, `#if 0` or not, with every
function of the export's sidecar required (`ld --require-defined`; a
thunk's `.set` target for the thunk), so that a function neither written by hand nor
assembly fails the link, named, whether anything calls it or not.  Each
piece lies at its address, as in `rebuild_link.py`'s link, since its
short branches reach only there; no byte is compared.  Its summary line
is the one source of a statement here that an image is complete.
For an image that does not link yet, `make report-link IMAGE=...`
(`link_report.py`) lists what the link finds missing by module, the
cheapest first: each function's size and its counterpart in the images
its diffs are against, with the file of that one's hand-written C, a
function identical or relocated there, carried, being a port of that C;
and whether `common/` would fit it, identical or relocated in every
image that shares `common/` (rule 1); and whether it is the `common/`
join's, a function `common/` defines already that is identical or
relocated in the image's diff against the image `common/` was written
from, so that the image has it on taking `common/`'s C and does not
write it.  Its first line counts the classes, the functions still named
`FUN_`, those `common/` would fit, and the join's against the image's
own.

And `make check-scpi-tree` (`scpi_tree_check.py`): each record of the
generated trees, as gcc lays it out, is the image's bytes, pointers
compared by target.

And `make check-rom-pointers` (`rom_pointers.py`): the ROM pointers of
the hand-written C, which C ported from another image's can carry from
that image, its address or its text, where the function check compares
a pointer by its target or masked and sees nothing amiss.  Each is
checked by what the image holds where it points: a function, code, a
label, a string's start, inside a string or a label, or other, a label's
extent its type's size as m68k gcc lays it out.  A literal cast to a
pointer into the ROM must point at a string's or a label's start, and
at the text a comment after it gives (`log.c`'s formats).  Where the
image's diff against a base pairs a function both write by hand
identical or relocated, each absolute ROM operand the two copies differ
in must point at the same kind of object, text at the same text, both
at its start or both inside it, or at the same bytes; one that does not
passes only where the image's C gives the image's object: its text as
a literal, a constant of that text or address (`records.h`'s
`RECORDS_TAG`), or the name of the label holding it, which the image's
link places.  A finding that stays, with its reason, is a row of the
image's `rom-pointer-allow.tsv`, kept without line numbers, as
`magic-allow.tsv`'s; a row no finding matches fails too.  The tool's
`--self-test`, which the target runs first, checks the classifier and
those rules on synthetic input, and `--all` prints every pointer it
checks.

**Figures** (`make report-decompiled`, `make check-decompiled`, `make
check-link`, `make check-scpi-tree`):

| Check | Result |
| ----- | ------ |
| assembly (`check-decompiled`) | 474 routines in 494 pieces, all identical, alone and linked |
| completeness (`check-link`) | every function defined, "In short" |
| bindings | 73 of the primary's and 18 of the installer's agree, every `register` routine's |
| SCPI trees (`check-scpi-tree`) | 2055 and 38 objects identical |
| function check, primary | 1312 agree, 6 known, 0 skipped, 0 failed |
| function check, installer | 238 agree, 0 known, 0 skipped, 0 failed |
| status register, primary | 20 functions touch it: 20 agree, 0 known, 0 failed |
| status register, installer | 6 functions touch it: 6 agree, 0 known, 0 failed |
| status register's paths, primary | 59 functions traced: 59 reach every event and arm; 59 agree, 0 known, 0 failed, 0 not run |
| status register's paths, installer | 10 functions traced: 9 reach every event and arm; 10 agree, 0 known, 0 failed, 0 not run |
| pForth console sessions | 8 of 8 agree |
| cases, in the agreeing functions | 39,126 of 39,791 compared, the rest skipped |
| stack headroom | no case deeper than the image's by more than 256 bytes, or 16 above a floor; the console's data stack 56 bytes clear, the image's 58 |

A case is skipped where both copies stop at something the harness does
not model, and for the same reason: the same kind of fault (an
unmapped read, write or fetch, at whatever address each copy's code
reaches first), the same trap and call, or no return.  Stopping for
different reasons fails.  A function is skipped when all its cases
are; none is.  `installer_status_register_setup`, whose image copy
wrote unmapped memory through the generated cases' status models, takes
`status_register_setup`'s given cases, in every image.  The
user-mode counts are in "Hand-written C", above,
checked by `make check-report-figures`.

**Where the figures are found.**  Each figure check finds the
sentence, table row or generated table that quotes its figures by its
words, wherever it is in the documents, every Markdown file and page
source but vendor material and the records of `docs/records/`, whose
figures stand as they were written (`tools/documents.py`): moved to
another document, it is still found, and the check unchanged; dropped,
reworded or copied, the check fails, saying where.  Words several
documents give alike, as each image's document gives its function
check's table, are found in that image's scope instead, which a line
`<!-- figures IMAGE -->` opens and the next such line, `<!-- end
figures -->` or the document's end closes; text moved out of its
scope takes such a line with it.  A generated table is found by its
markers, which name it, as `<!-- base_figures.py z3815a-4010 -->`
does.

**What the figures mean.**  On every case run, the hand-written C does
what the image does, as far as the comparisons above see.  Coverage is
what the generated, given and session cases reach; the report gives
each function's compared cases ("6 of 8 cases run").  Each function is
checked alone, the rest of the system the image's or a model.  Device
and kernel models, written from data sheets and the image, are shared
by both copies, so a wrong model hides no difference between them, but
the check is against the model, not the board.

## The CPU

The harness and its checks (`function_check.py`, `libc_check.py`,
`app_check.py`), the loop trace (`loop_trace.py`) and the GPS fields
(`gps_fields.py`, and `gps_paths.py` beneath it) run on mc683xx's bare
CPU32, `mc683xx.Machine` (its `docs/python.md`, "Bare CPU"), the one
CPU they have (PLAN.md, "A rebuild that runs"), called directly in
its own vocabulary.  mc683xx's Python
module is its PyPI release, `mc683xx==0.9.4`, pinned exactly in each
script's inline metadata and bumped only on purpose, which `uv run`
installs.  To try an unreleased mc683xx, build its wheel (its
`docs/python.md`) and, for the run, change the pin by hand to
`mc683xx @ file:///PATH/TO/WHEEL`:

    make report-decompiled
    uv run tools/firmware/libc_check.py \
        third_party/firmware/images/z3805a-3543b.bin

What the harness leaves to the CPU and what it does itself:

- The status register is read and written as it is, and
  `move (SP)+,SR`, `rtr` and `rte` are the CPU's own; traps #1 and #7
  are taken by the CPU through the profile's vector table (VBR); the
  harness notes an interrupt's `rte` at its return.  The other
  exceptions an instruction raises are intercepted before anything is
  stacked, PC at the instruction.
- The devices, the EEPROM and the installer's flash are the
  `Machine`'s RAM.  Their models answer each operand read as pre-read
  hooks, leaving memory as it is, and take each write before it is
  stored as pre-write hooks, the flash's dropping it; a fetch reaches
  no model.  The memory hooks run once the instruction
  has ended, with the registers as it began, an overlay code write's
  bytes taken from the call's start; a long is one access, to a model
  and to a hook alike.  The hooks pass over the writes of an
  exception's frame, flagged as stacking.
- A fault stops the run (`set_stop_on_fault`); a report gives its
  cause and cycle, `bus error: write`, as mc683xx names them.
- The GPS fields' trap #7 is taken by the CPU through the image's
  vectors, and its `rte` is the CPU's; its memory hooks only note what
  is read.
- mc683xx runs as the CPU32 does: a word or long at an odd address is
  an address error (CPU32RM 6.2.3), and the trace bits trace (6.2.10).
  So a case that reaches one stops at the same exception in both
  copies and is skipped (every image's `exception_name`, `diag_crash`
  and `installer_exception_name`, and the 58503B 1.01.04's
  `command_log_add`).

There is no second CPU to check mc683xx against: a bug of mc683xx's
that both copies of a function meet alike passes unseen.

The 58503A 3704's report differed in two functions until the link took the
CPU32's libgcc ("Hand-written C"): `hmon_check_pll_stage`, then
decompiled and since written by hand, and `hmon_task`, whose gcc
copies call `__fixunssfsi`, whose 68881
`fmove.s` in the toolchain's libgcc is a line F exception on the
CPU32, which has no FPU, and mc683xx has no switch for it.

## Limits

- **Concurrency.**  Tasks never interleave; the only preemption is an
  interrupt a case injects at a chosen point.  A race between tasks, or
  a kernel call overwriting what another task holds, is not seen.
- **The status register.**  What a function does to it on the way is
  read, and traced on the paths the cases run ("The status register",
  above): a path no case drives, and what but a call lies inside a
  masked stretch, are not compared, and the reading's order is address
  against source where the paths do not reach every event and arm.
- **Edges not reached.**  A comparison no case runs, or whose value
  comes from a device, a table in ROM or several cells at once (a sum,
  a count over a history), may keep an edge untried: the report names
  each.  What a function never compares, passes on or gives the
  soft-float routines -- an integer it adds, a length it copies --
  shows only through memory, results and effects.
- **Timing.**  No time is modeled: a poll's count and order are
  compared, its duration is not.
- **Untraced hardware.**  Which wires reach what (the DUART's interrupt
  level, the EEPROM's select line, the SCI's connector, the switch word
  at `0x302000`, measured to be S1 on the 58503A but not traced) is
  inferred from the firmware, not traced on a board:
  [`../hardware-investigations.md`](../hardware-investigations.md)
  lists each with its bench test.  The EEPROM's part is identified, from
  photographs: U4, an AT28C64B-20JC, chip select 9's by elimination.
  The primary's own stray writes to the flash range are ended as bus
  errors, not modeled.
- **Inferred.**  The calling convention, the pSOS 4.1 service
  semantics (no 4.1 manual at hand; [`psos.md`](psos.md)), and every
  name and type are readings of the image, each row of `names.tsv`
  citing its evidence and confidence.
- **Not run.**  The whole system: no rebuilt image has booted on a
  board.

## The checks in CI

`.github/workflows/firmware.yml` runs the firmware's checks for the
eight images on every pull request and push to `main`, and when run by
hand (`workflow_dispatch`), jobs of their own beside
the Rust CI so that each fails alone: `make check-format-c`,
`check-types`, `check-module-figures`, `check-scpi-tree`, `check-scpi-figures`,
`check-pforth-words`, `check-figure-anchors`, `check-image-diff`, `check-status-register`, `check-boundaries`, `check-chip-selects`,
`check-address-tables`, `check-image-checks`, `check-boards`, `check-loop-trace`, `check-loop-constants`, `check-loop-gain`, `check-gps-fields`, `check-softfloat`, `check-libc`,
`check-magic-numbers`, `check-comment-addresses`,
`check-common`, `check-plain-names`, `check-exports`,
`check-ghidra-export`, `check-rename-functions`, `check-unchanged-verdicts`,
`check-rom-pointers` and `check-alone`, both without `IMAGE`, the second compiling each
hand-written `.c` of every image's export alone after the export's
declarations and headers (above, "Shared C"), `check-decompiled`,
`check-link`, which fails if an image does not link from its
hand-written C and assembly alone, every function required (above, "Hand-written
C"), and `report-decompiled`, which fails if any function fails and checks
the figures this document, `58503a-3704.md`,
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
`IMAGE=z3805a-3543b` is set for the three, and a check run for one
image a step, as `check-types` is, has a step for each other image
too, its `IMAGE` set: the table below gives the images each check
holds, and `check-image-checks` fails where `firmware.yml` lacks a
step for one.
`check-link` runs without `IMAGE`, as many images at once as the
runner has CPUs (`make -j"$(nproc)"`; below, "Reproducing"), and
`report-decompiled` in a job for each image of the firmware Makefile's
`REPORTED_IMAGES`, the `plan` job's matrix (`make reported-images`),
each failing if any of its functions fails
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
`check-common-copies` checks alone (above, "Shared C");
`check-plain-names` that no function is named for an image
(above, "The rewrite"); `check-exports` that each export's
`rewritten in` comments, sidecar and includes are what a fresh export
would write of the hand-written files, its `.set` runs are in name
order, and its sidecar's names and notes
what it would write of the names files (above, "Shared C");
`check-ghidra-export` the Ghidra export tool's own tests, and the
export command and each image's values against the command `make
ghidra-export` runs
(below, "Reproducing");
`check-rename-functions` the rename tool's own tests (above,
"The rewrite"); `check-unchanged-verdicts` the tests of
`check-unchanged`'s verdicts (below, "Reproducing"); and
`check-rom-pointers`, for every image with an export, that each ROM pointer of its hand-written C, a
literal cast to a pointer or an operand where its copy of a function
differs from a base's, points at what the image holds there, not at
what the C was copied from, its exceptions each a row of the image's
`rom-pointer-allow.tsv` (above, "The verification").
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
address-tables` rewrites them; `softfloat.md`, `loop.md`, `interval.md`,
`ovens.md`, `psos.md`, `libc.md`, `restart.md`, `console.md`, `gps.md`,
`outputs.md`, `structures.md`).  None of
these targets builds the workspace; the workflow's separate `emulator`
job builds the emulator.
`other-checks` also runs `make board-atlas`, `make block-diagram` and `make
coverage`, which need only Python: the board atlas, the block diagram
and the coverage by model built from their data, and every file and
section that data cites checked.
`check-loop-trace` runs three images' own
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
`make -f tools/fpga/Makefile check` checks that the FPGA decoder is the
pinned commit's, each FPGA design's decode, netlist, structure and fast
simulation against `tools/fpga/ref`, that each bitstream comes back from
its Verilog and routing file, that the behavioral source is proved the
two designs it is of, and that the explainer and detail pages render
(`fpga-toolchain.md`, "Reproducing the figures"); it has cargo fetch and
build the decoder.  `make check-libc` runs each C
library routine `libc.md` marks run at its Z3805A 3543B address and
fails if one disagrees with C's (`tools/firmware/libc_check.py`).

The checks that hold an image, and which images each runs for, as the
firmware Makefile runs them without `IMAGE`: a target of an image's
for its group's images, a target run once for the images its
variable names, and `check-common` for each image whose export
includes `common/`.  An image's document cites this table rather than
list its checks.  `check-image-checks` fails while the table is not
what the Makefile gives, or while `firmware.yml` does not run a check
for an image the table marks, and `make image-checks` rewrites it
(`tools/firmware/image_checks.py`).

<!-- image_checks.py -->
| Check | Holds | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ----- | ----- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `check-types` | its records' layouts | yes | yes | yes | yes | yes | yes | yes | yes |
| `check-decompiled` | its export compiles to the image's bytes | yes | yes | yes | yes | yes | yes | yes | yes |
| `check-alone` | each hand-written file compiles alone | yes | yes | yes | yes | yes | yes | yes | yes |
| `check-scpi-tree` | the SCPI trees as C are the image's | yes | yes | yes | yes | yes | yes | yes | yes |
| `check-magic-numbers` | its C's magic numbers | yes | yes | yes | yes | yes | yes | yes | yes |
| `check-rom-pointers` | its C's ROM pointers | yes | yes | yes | yes | yes | yes | yes | yes |
| `check-link` | it links from hand-written C and assembly | yes | yes | yes | yes | yes | yes | yes | yes |
| `report-decompiled` | each function agrees on the CPU | yes | yes | yes | yes | yes | yes | yes | yes |
| `check-report-figures` | the documents' figures of it | yes | yes | yes | yes | yes | yes | yes | yes |
| `check-image-diff` | its diffs against its bases | yes | yes | yes | yes | -- | yes | yes | yes |
| `check-seed-names` | its names seeded from its base | yes | yes | yes | yes | -- | yes | yes | yes |
| `check-comment-addresses` | the addresses its C's comments cite | yes | yes | yes | yes | -- | yes | yes | yes |
| `check-common` | its C shared in `common/` | yes | yes | yes | yes | yes | yes | yes | yes |
| `check-module-figures` | `modules.md`'s figures | -- | -- | -- | -- | yes | -- | -- | -- |
| `check-libc` | C library routines against C | -- | -- | -- | -- | yes | -- | -- | -- |
<!-- end image_checks.py -->

The `readings` jobs run the FPGA images' long runs, `make -f
tools/fpga/Makefile check-readings-job-JOB`, beside the rest, a job an
image and one for each run that takes hours by itself: each
run's readings against `tools/fpga/ref`, the figures the traces quote
(`fpga-toolchain.md`, "The long runs").  A run takes minutes a simulated
second, so a job may take hours, and a pull request never runs them or
waits on them.  A push to `main` runs them where anything they read
changed since the commit before it, `tools/fpga/` or a bitstream
(`tools/ci/readings-needed BASE` decides, and holds their list), and a
run by hand always.

The 58501A and Z3809A prototypes are in none of the checks above; each
has a job of its own, `prototype-58501a` and `prototype-z3809a`, for its
own scripts' checks: `make check-58501a-prototype`
([`58501a.md`](58501a.md), "The checks") and `make
check-z3809a-prototype` ([`z3809a.md`](z3809a.md), "The checks").  On a
pull request each runs only where anything it reads changed against
the base, and on a push to `main` since the commit before it; a run by
hand always runs both.  `tools/ci/prototype-needed PROTOTYPE BASE`
decides, and holds the list: the prototype's folder and its images, the
frozen copy of the Z3801A 3543's files both are made from (`z3809a.md`,
"The frozen copy"), `tools/firmware/`, the Makefile and `firmware.yml`,
and for the Z3809A the Z3801A 3543's image and `smartclock-cli`.  A
production image's names, types, headers and exports are not in it, and
cannot fail either; its tools are, so that a change that breaks one for a
prototype is found.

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
`astral-sh/setup-uv`, whose cache holds mc683xx 0.9.4, Capstone
5.0.9 and PyYAML 6.0.3, each tool's inline dependencies, pinned in
the scripts, keyed on `tools/firmware/*.py` and the prototypes'
scripts.  26.04,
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
`other-checks`, the emulator's two jobs, each prototype's, every image's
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
finds the sentences whose figures it checks (above, "Where the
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

## Reproducing

Tools: Ghidra 12.1.4 (only to export again), `git-lfs` for the archive;
`m68k-linux-gnu-gcc` and binutils; `clang-format`; Python 3.12+ with uv
(mc683xx, Capstone, PyYAML); Rust (`cargo`, for `smartclock-cli dump-scpi`).
The checks need no Ghidra: the export is checked in.

    make -C third_party/firmware check-types IMAGE=z3805a-3543b
    make -C third_party/firmware check-decompiled IMAGE=z3805a-3543b
    make -C third_party/firmware check-link IMAGE=z3805a-3543b
    make -C third_party/firmware report-decompiled IMAGE=z3805a-3543b
    make -C third_party/firmware check-scpi-tree IMAGE=z3805a-3543b
    make -C third_party/firmware check-format-c
    make -C third_party/firmware check-status-register
    make -C third_party/firmware check-boundaries

Each is also a top-level target (`make check-decompiled`).  Without
`IMAGE` each runs for every image it can: `check-link` and
`report-decompiled` for the eight reported images, each one's function
check held to the same standard ([`58503a-3704.md`](58503a-3704.md),
"The function check").  Those two run each image as a target of its
own, `report-decompiled/IMAGE`, so that `make -j8 report-decompiled`
runs the eight at once; each image's output goes to its
`report-decompiled.log` (or `check-link.log`), printed in the images'
order once all have run, and the target fails if any image did.  The
logs are in each image's work folder, beside its results, which for
the Z3805A
land in `target/firmware/z3805a-3543b/` (`decompiled.o`,
`link-check.txt`, `report-decompiled.txt`).

`make check-unchanged [BASE=REF] [IMAGE=...] [EVIDENCE=1]`
(`unchanged_check.py`, its tests first, which `check-unchanged-verdicts`
runs alone) compiles each image's export as `check-decompiled` does at
`BASE` (`origin/main` by default) and at the working tree, and fails,
naming the image and the first difference it cannot explain, if the two
objects differ in anything but what it proves harmless, so that a
comment fix, a rename or an unused constant dropped is shown to leave
the code as it was.  Each image's verdict is `identical`, or
`identical but for` one or more of these, each proved exactly:

- names: a symbol's or a section's, and the string tables that hold
  them;
- symbol order: the symbol table's entries in another order, as a
  re-export does when a renamed label's `.set` moves among the others,
  each entry the same but for its name and each relocation naming the
  same symbol, matched by name and fields rather than by index;
- unused data removed (or added): byte ranges cut from a data section,
  such as a `static const` nothing reads that gcc kept in `.rodata`.
  Every other section is the same; each range is a whole number of the
  section's alignment, so that what follows keeps its own; no
  relocation refers into a range and no kept symbol lies in one, the
  only symbols in it local ones removed with it and the only
  relocations those patching its bytes; and every symbol and relocation
  target past a range has moved by exactly the bytes cut before it,
  every relocation otherwise the same.  An address where a range starts
  is inside it, unless a kept symbol ends there, when it is read as one
  past that symbol, a loop's end, and stays where it was; the check
  prints each such reference.  Each range is printed: its section, its
  start and size in the object that has it, the symbols in it, how many
  of its bytes no symbol names, and its bytes;
- unused data removed (or added), absorbed by padding: the same, but
  the range is fewer bytes than the section's alignment and the
  section keeps its size, as when a one-byte `static const` goes from
  before an aligned one.  The bytes past the range slide down by its
  size up to where the other object has that many zero bytes of
  padding, which end before more bytes, on a boundary of the least
  power of two above the size; from there every byte, symbol and
  relocation target is where it was, and no symbol or relocation
  straddles that end.  The range is printed with where that padding
  starts.  A range absorbed by padding beside one that is not makes
  the verdict `some absorbed by padding`.

`EVIDENCE=1` prints the rest of each proof: every rename, the fewest
symbols whose moving explains the new order, and how many symbols and
relocations each range moved.

To export again, with `GHIDRA` the Ghidra install and `PROJECT` a new
or empty directory outside the repository or in a directory of it git
ignores, such as `target/` (Ghidra refuses a project path with an
element starting with `.`; the tool refuses both that and a `PROJECT`
elsewhere in the repository's work tree):

    make ghidra-export GHIDRA=... PROJECT=... IMAGE=z3805a-3543b
    git diff --stat third_party/firmware/decompiled/z3805a-3543b/

`make check-export-drift`, with the same arguments, does both and
fails if the export differs from the one committed; it refuses to start
while the export differs from `HEAD`, and leaves a fresh export that
differs in the tree.  It is not in CI, which has no Ghidra.

`tools/firmware/ghidra_export.py` runs the block below with an image's
values, the Z3805A 3543B's below it and every other image's in its own
document, from the repository's root, without `IMAGE` every image's, `JOBS` at once:
it imports the bare image and runs every script in order, in one
session, after auto-analysis, the program saved at the end, into a
project of its own, `PROJECT/IMAGE` (the block's `"$PROJECT"`), its
log beside it, `PROJECT/IMAGE.log`.  It refuses a `PROJECT` that holds anything, so
that it never writes a project it did not make.  `analyzeHeadless` goes
on past an exception in a script, exits 0 and saves what was left, so
the tool reads each log and fails, printing them, on its lines that
fail it: a script error, a line logged as an error, a Java exception,
the headless analyzer's report of a failure or an abort, a function
the exporter failed to decompile, or no report of the import
succeeding.  An image's values are the one source of what is its own,
the image, the installer's records and entry and the files of
`common/` left out (`without=`, one word to a file); the block is the
tool's command, word for word, `IMAGE`, `RECORDS`, `ENTRY` and
`WITHOUT` its shell variables.  `make check-ghidra-export` holds the
block and every image's values to their form, and fails on a block
given anywhere but here or values anywhere but their image's document:

    "$GHIDRA"/support/analyzeHeadless "$PROJECT" smartclock \
      -import third_party/firmware/images/$IMAGE.bin \
      -loader BinaryLoader -loader-baseAddr 0 -processor 68000:BE:32:CPU32 \
      -scriptPath tools/ghidra \
      -preScript NoSwitch.java \
      -postScript SwitchPass.java \
      -postScript SmartClockSetup.java \
      -postScript SmartClockInstaller.java $RECORDS $ENTRY \
      -postScript SmartClockSetup.java \
        types=third_party/firmware/rewritten/$IMAGE/types/smartclock.h \
        types=third_party/firmware/include/mc68331.h \
        types=third_party/firmware/include/mc68681.h \
        names=third_party/firmware/analysis/$IMAGE/names.tsv \
        names=third_party/firmware/analysis/$IMAGE/scpi-tree.tsv \
        names=third_party/firmware/analysis/$IMAGE/installer-scpi-tree.tsv \
        scpi=third_party/firmware/analysis/$IMAGE/handlers.txt \
        pforth=docs/firmware/pforth/$IMAGE.txt \
      -postScript SmartClockForth.java \
      -postScript SmartClockStackParameters.java \
      -postScript SmartClockFormatStrings.java \
      -postScript SmartClockExportC.java \
        third_party/firmware/decompiled/$IMAGE/$IMAGE.c \
        defines=third_party/firmware/include/mc68331.h \
        defines=third_party/firmware/include/mc68681.h \
        defines=third_party/firmware/include/psos-signals.h \
        results=third_party/firmware/analysis/$IMAGE/results.tsv \
        rewritten=third_party/firmware/rewritten/common \
        $WITHOUT \
        rewritten=third_party/firmware/rewritten/$IMAGE

The Z3805A 3543B's values:

    IMAGE=z3805a-3543b RECORDS=0xbbc ENTRY=0x10135c

The export is written in place, its `#include`s of `rewritten/` being
relative to it.  `SmartClockForth.java` prints `kernel span 00018ed6 -
0001ad27`.  The C, the sidecar and `.symbols.ld` are the same from a
second import: the eight production images, each exported twice into
new projects, gave the same files both times.  A difference from the
checked-in files (`make check-export-drift`) is therefore a change in
what the export reads, not chance: a names file's prototype changes the
decompiler's reading of the routine's callers too, their locals and the
results it infers for those without a prototype.  The 58501A
prototype's C does not repeat (`58501a.md`, "The decompilation").

Over the archive instead, unpack it as File, Restore Project would:

    mkdir -p "$PROJECT"/smartclock.rep
    unzip -q third_party/firmware/ghidra/smartclock.gar -d "$PROJECT"/smartclock.rep
    mv "$PROJECT"/smartclock.rep/smartclock.gpr "$PROJECT"/
    rm "$PROJECT"/smartclock.rep/JAR_FORMAT

and replace the `-import` and `-loader` lines with `-process
$IMAGE.bin -noanalysis` (and, since it skips auto-analysis, the
`-preScript NoSwitch.java` line).  That export is identical too once the
archive has been saved from a deterministic bare import, and so is
one run over the project a bare import left: each script is run again
over its own output.  The checked-in archive predates the determinism
scripts; regenerate it from a bare import to match.  What an earlier run or analysis left in a
project does not reach the export.  Setup removes the shared tails and
the functions with no bytes or no code that analysis makes, and the
labels and types an earlier run's names and headers gave that no row
or header gives now (`dmes_gpsm`, `robin_format`,
`scpi_root_children`), and
recomputes every body.  The names file types what was left to history,
the code runs the pForth control words compile, `watch`'s register
blocks and the boot code's self-test constants, and gives the
prototypes the hand-written C defines, which the decompiler had
committed in earlier passes.  `SmartClockStackParameters.java` keeps a
function that is not C at the unknown convention Setup gives it
("Decompiling with Ghidra", above).

## Provenance and licensing

[`third_party/NOTICE`](../../third_party/NOTICE) splits it.  The image,
the EEPROM dumps, the FPGA bitstreams and the manuals are the
vendors'.  `analysis/`, `rewritten/`, `include/` and the Makefile are the
project's analysis; what they reproduce of the image -- the routines
carried as bytes, the tables copied -- remains the image's copyright
holder's.  The decompiled C is Ghidra's machine output, rewritten where
it would not compile or would not do what the image does.  The pSOS
manual consulted (Integrated Systems, *pSOSystem System Calls*,
000-5070-002) is cited, not included.  The harness runs on mc683xx,
MIT or Apache-2.0, as a local tool.

The 58503A 3704 port has its own document,
[`58503a-3704.md`](58503a-3704.md), held to this one's method and
checks (its "The function check"), every C function of it written by
hand as this one's are (its "The hand-written C"), 1422 of the
primary's and 249 of the installer's, none left as the decompiler's
reading: of its function check, the primary's 1418
agree, 4 are known and none skipped or failed, and the installer's 249
agree, 0 skipped; its console sessions agree, 8 of 8.  The 58503A
3704's link requires all 2152 of its functions and finds each defined:
1671 by hand-written C, 468 by assembly and 13 as another routine's
name.  The Z3815A 4010's, [`z3815a-4010.md`](z3815a-4010.md), seeded
from the 58503A's, shares `common/`, every C function of it written by
hand and held to the same standard.  The Z3815A 4010's link
requires all 2404 of its functions and finds each defined: 1913 by
hand-written C, 478 by assembly and 13 as another routine's name.  The Z3801A
3543's, [`z3801a-3543.md`](z3801a-3543.md), seeded from the Z3805A's and
sharing `common/`, has its C functions written by
hand too, the primary's 1300 and the installer's 238, none left as the
decompiler's reading, the rest the image's assembly, and is held to
the same standard: of its function check, the primary's 1294 agree, 6
are known and 0
skipped, none failed, and the installer's 238 agree, 0 skipped; its
console sessions agree, 8 of 8.  The Z3801A 3543's link requires all
2018 of its functions and finds each defined: 1538 by hand-written C,
468 by assembly and 12 as another routine's name.  The Z3817A
3752's, [`z3817a-3752.md`](z3817a-3752.md), seeded from the Z3815A's
and, for its Oncore code, the 58503A's, shares
`common/`, every C function of it written by hand and held to the same
standard.  The Z3817A 3752's link requires all 2156 of its functions and
finds each defined: 1671 by hand-written C, 473 by assembly and 12 as another
routine's name.  The Z3816A 4001's, [`z3816a-4001.md`](z3816a-4001.md),
seeded from the 58503A's and, for what the 58503A has no counterpart
of, the Z3815A's, shares `common/`, every C
function of it written by hand and held to the same standard.  The
Z3816A 4001's link requires all 2140 of its functions and finds each
defined: 1655 by hand-written C, 473 by assembly and 12 as another routine's
name.  The 58503B 1.01.04's, [`58503b-1.01.04.md`](58503b-1.01.04.md),
seeded from the Z3817A's and, for what the Z3817A has no counterpart
of, the Z3816A's, shares `common/`, every C
function of it written by hand and held to the same standard.  The
58503B 1.01.04's link requires all 2208 of its functions and finds each
defined: 1723 by hand-written C, 473 by assembly and 12 as another routine's
name.  The Z3805A 1.01.03's, [`z3805a-1.01.03.md`](z3805a-1.01.03.md),
seeded from the 58503B's and, for what the 58503B has no counterpart
of, the Z3815A's, shares `common/`, every C
function of it written by hand and held to the same standard.  The
Z3805A 1.01.03's link requires all 2297 of its functions and finds each
defined: 1809 by hand-written C, 476 by assembly and 12 as another routine's
name.
