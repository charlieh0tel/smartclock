# The Z3805A 3543B in C: method and verification

The Z3805A 3543B firmware (CPU32, MC68331) as hand-written C, and how
that C is checked against the image.  Each step is detailed elsewhere;
this says what each is and where.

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
of compares, as page 96 says (the Z3817A 3752's `0x21690`).  Against
it: `qsort` keeps its comparator in a
static (`libc.md`), though table 6-1 (page 126) does not list it as
not reentrant; the 58503A 3704's float divide is not always nearest
(`softfloat.md`); and where the manual drops LINK only from a function
without parameters or automatics (page 67), the images, like its
figures 4-4 and 4-5, also drop it from some with parameters, which
they address from A7 (the Z3817A's `0x21690` again), yet keep
`link A6,#0` in others (`round_shift_right`, `0x12206`).  No image
holds a version string: the compiler's `MKT:@(#)` line is an
assembler comment (figure 4-3).  A check against the
real A.04.10 compiler confirmed the calling convention: it pushes a
`char` in the slot's high byte, promotes variadic arguments, returns an
8-byte structure in D0:D1 and addresses globals by absolute long, all
as the images do.  The float math names in the exception messages,
`acosf` to `fremf`, are strings in the trap handler's tables, which
A.04.10 ships too.  That handler's code and the floating-point
runtime are A.04.10's byte for byte, relocated addresses aside; only
the handler's three `?????` padding strings are spaced differently.
Most of the C and math library is not A.04.10's: the images' `memcmp`
uses the CPU32's `extb.l`, which A.04.10's 68000 library cannot, and
the images often save two registers with one `movem`, where A.04.10
uses two `move.l`.  So the images share A.04.10's trap handler and
floating-point runtime but not its C library, and may be a different
or customized release.  Motorola's VP Oncore firmware shows
the same convention, `switch` code and floating-point entries, without
the library's messages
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
part of what they change.  In order:

1. `SmartClockSetup.java`.
2. `SmartClockInstaller.java RECORDS ENTRY`: `0xbbc 0x10135c` for the
   Z3801A 3543 and Z3805A 3543B (`restart.md`, "Forced installer entry
   with an unusable primary"); `0xbc4 0x10136c` for the 58503A 3704,
   whose boot vector 43 is `0xa46`, which calls the unpacker at `0xaa8`
   (its records at `0xbc4`, 43025 bytes, the count it loads at
   `0xab0`) and jumps to `0x10136c` (`0xaa2`); its overlay is
   `installer::0x100000` to `0x10ab75`; and `0x8000 0x1013a6` for the
   Z3815A 4010, whose boot vector 43 is `0x492`, which unpacks the
   records at `0x8000` and jumps to `0x1013a6` (`0x8ec`).
3. `SmartClockSetup.java` again, now over the installer too, with
   `types=third_party/firmware/rewritten/IMAGE/types/smartclock.h`,
   `types=third_party/firmware/include/mc68331.h`,
   `types=third_party/firmware/include/mc68681.h`,
   `names=third_party/firmware/analysis/IMAGE/names.tsv`, and
   `names=third_party/firmware/analysis/IMAGE/scpi-tree.tsv` and
   `names=third_party/firmware/analysis/IMAGE/installer-scpi-tree.tsv`, which
   `make scpi-tree` makes (the SCPI trees' records, and the
   installer's handlers),
   `scpi=third_party/firmware/analysis/IMAGE/handlers.txt`, which `make handlers`
   writes from `smartclock-cli dump-scpi --handlers IMAGE`, and
   `pforth=docs/firmware/pforth/IMAGE.txt`.
4. `SmartClockForth.java`.
5. `SmartClockStackParameters.java`.
6. `SmartClockFormatStrings.java`.
7. `SmartClockExportC.java third_party/firmware/decompiled/IMAGE/IMAGE.c
   defines=third_party/firmware/include/mc68331.h
   defines=third_party/firmware/include/mc68681.h
   defines=third_party/firmware/include/psos-signals.h
   results=third_party/firmware/analysis/IMAGE/results.tsv
   rewritten=third_party/firmware/rewritten/common
   rewritten=third_party/firmware/rewritten/IMAGE`, `common/` for an
   image that shares it.  An image that does not share it yet but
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
as it does the Z3805A's; the C the two images share lies in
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
own C less the SCI's, beside `common/`, which it shares with the other
two.  The Z3817A 3752's, `third_party/firmware/analysis/z3817a-3752/`, is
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
the image's arguments from it.  A function written by hand (`README.md`, "Hand-written
C") has `"rewritten"`, its file, `"calls"`, the functions its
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
none binds it (below, **ExportC**, and `README.md`, "Hand-written C", register-bound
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
cells, `diag_adc_read` its `uint8_t` at `+7`; and `log_status` reads
its `char` at `+12`, past an argument it ignores.  Ghidra's 68000 convention returns a float or double in the FPU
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
the call, as the image's callers keep theirs (`README.md`, "Hand-written C",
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

[`README.md`, "Hand-written C"](README.md#hand-written-c);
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
`common/` holds 919 functions the exports name and 214
static helpers, in 247 files; the rest is each image's own:
637 functions the Z3805A 3543B's export names, 752 the
58503A 3704's and 619 the Z3801A 3543's.  Each image's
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
1339 functions are defined in two or more images' own C, 1253 of them the same
text in two or more, 748 the same in every image defining them, and 155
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
once around its five tries where the image masks in each.  (README.md,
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
| cases, in the agreeing functions | 26,134 of 26,800 compared, the rest skipped |
| stack headroom | no case deeper than the image's by more than 256 bytes, or 16 above a floor; the console's data stack 56 bytes clear, the image's 58 |

A case is skipped where both copies stop at something the harness does
not model, and for the same reason: the same kind of fault (an
unmapped read, write or fetch, at whatever address each copy's code
reaches first), the same trap and call, or no return.  Stopping for
different reasons fails.  A function is skipped when all its cases
are; none is.  `installer_status_register_setup`, whose image copy
wrote unmapped memory through the generated cases' status models, takes
`status_register_setup`'s given cases, in every image.  The
user-mode counts are in [`README.md`](README.md#hand-written-c),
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

## Limits

- **Concurrency.**  Tasks never interleave; the only preemption is an
  interrupt a case injects at a chosen point.  A race between tasks, or
  a kernel call overwriting what another task holds, is not seen.
- **The status register.**  What a function does to it on the way is
  read, and traced on the paths the cases run ("The status register",
  above): a path no case drives, and what but a call lies inside a
  masked stretch, are not compared, and the reading's order is address
  against source where the paths do not reach every event and arm.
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

## Reproducing

Tools: Ghidra 12.1.4 (only to export again), `git-lfs` for the archive;
`m68k-linux-gnu-gcc` and binutils; `clang-format`; Python 3.12+ with uv
(mc683xx, Capstone); Rust (`cargo`, for `smartclock-cli dump-scpi`).
The checks need no Ghidra: the export is checked in.

    make -C third_party/firmware check-types IMAGE=z3805a-3543b
    make -C third_party/firmware check-decompiled IMAGE=z3805a-3543b
    make -C third_party/firmware check-link IMAGE=z3805a-3543b
    make -C third_party/firmware report-decompiled IMAGE=z3805a-3543b
    make -C third_party/firmware check-scpi-tree IMAGE=z3805a-3543b
    make -C third_party/firmware check-format-c
    make -C third_party/firmware check-status-register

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

`tools/firmware/ghidra_export.py` runs the image's block, below for
the Z3805A 3543B and in its own document for every other image, from
the repository's root, without `IMAGE` every image's, `JOBS` at once:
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
succeeding.  The block is the one source of what is the image's own,
the installer's records and entry and the files of `common/` left out
(`without=`); the rest is the tool's command, word for word, which
`make check-ghidra-export` holds every block to, and fails on a block
given anywhere but its image's document:

    "$GHIDRA"/support/analyzeHeadless "$PROJECT" smartclock \
      -import third_party/firmware/images/z3805a-3543b.bin \
      -loader BinaryLoader -loader-baseAddr 0 -processor 68000:BE:32:CPU32 \
      -scriptPath tools/ghidra \
      -preScript NoSwitch.java \
      -postScript SwitchPass.java \
      -postScript SmartClockSetup.java \
      -postScript SmartClockInstaller.java 0xbbc 0x10135c \
      -postScript SmartClockSetup.java \
        types=third_party/firmware/rewritten/z3805a-3543b/types/smartclock.h \
        types=third_party/firmware/include/mc68331.h \
        types=third_party/firmware/include/mc68681.h \
        names=third_party/firmware/analysis/z3805a-3543b/names.tsv \
        names=third_party/firmware/analysis/z3805a-3543b/scpi-tree.tsv \
        names=third_party/firmware/analysis/z3805a-3543b/installer-scpi-tree.tsv \
        scpi=third_party/firmware/analysis/z3805a-3543b/handlers.txt \
        pforth=docs/firmware/pforth/z3805a-3543b.txt \
      -postScript SmartClockForth.java \
      -postScript SmartClockStackParameters.java \
      -postScript SmartClockFormatStrings.java \
      -postScript SmartClockExportC.java \
        third_party/firmware/decompiled/z3805a-3543b/z3805a-3543b.c \
        defines=third_party/firmware/include/mc68331.h \
        defines=third_party/firmware/include/mc68681.h \
        defines=third_party/firmware/include/psos-signals.h \
        results=third_party/firmware/analysis/z3805a-3543b/results.tsv \
        rewritten=third_party/firmware/rewritten/common \
        rewritten=third_party/firmware/rewritten/z3805a-3543b

The export is written in place, its `#include`s of `rewritten/` being
relative to it.  `SmartClockForth.java` prints `kernel span 00018ed6 -
0001ad27`.  The C, the sidecar and `.symbols.ld` come out identical to
the checked-in ones, and the same from a second import.

Over the archive instead, unpack it as File, Restore Project would:

    mkdir -p "$PROJECT"/smartclock.rep
    unzip -q third_party/firmware/ghidra/smartclock.gar -d "$PROJECT"/smartclock.rep
    mv "$PROJECT"/smartclock.rep/smartclock.gpr "$PROJECT"/
    rm "$PROJECT"/smartclock.rep/JAR_FORMAT

and replace the `-import` and `-loader` lines with `-process
z3805a-3543b.bin -noanalysis` (and, since it skips auto-analysis, the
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
