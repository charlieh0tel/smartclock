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
  the link check finds ("In short"); the last, `installer_cpu_register_test`, an unreferenced `rts` the three
  images share, is `common/`'s.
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
2-byte stack slots, value at the slot's start;
[`README.md`, "The calling convention"](README.md#the-calling-convention)).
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
([`README.md`, "Decompiling with Ghidra"](README.md#decompiling-with-ghidra)):

1. `SmartClockSetup.java` -- memory map (ROM read-only so loads fold;
   devices volatile), vector tables, string tables; recovers the
   compiler's switch tables, which Ghidra resolves 12 bytes late, and
   the pSOS service dispatch, which analysis never follows; ends flow
   at `stop` and at `trap #5`, the kernel's return from interrupt.
2. `SmartClockInstaller.java` -- unpacks the installer's records into
   the overlay `installer::`, with its vectors and entry
   ([`restart.md`](restart.md), "Forced installer entry with an
   unusable primary").
3. `SmartClockSetup.java` again, with the types, names, SCPI handlers
   and pForth words.  A prototype is built only from a convention of
   confidence `run`, `read` or `documented`; below that a function gets
   a comment, never guessed arguments.
4. `SmartClockForth.java` -- the pForth kernel's register convention
   (A6 data stack, A5 user area, A4 dictionary, A3 input).
5. `SmartClockStackParameters.java` -- stack parameters in custom
   storage, from callers' pushes or the callee's reads; Ghidra's 68000
   language cannot model 2-byte slots.
6. `SmartClockFormatStrings.java` -- Ghidra's variadic analyzer over
   the printf family.
7. `SmartClockExportC.java` -- the export, printed from the
   decompiler's tokens plus what the p-code carries and the text drops:
   signedness of pieces, unsigned constants, switch case labels from
   the real table, float/integer bit reinterpretations (`__ghidra_as`;
   no FPU, so every such cast, and a literal stored to a float, is bits),
   shifts and rotates defined for
   every count, device register bits by name.  A routine that is not C
   is emitted as the image's instructions in a top-level `__asm__`, its
   decompiled C under `#if 0`.

`SmartClockUntyped.java`, optional, surveys what is left untyped.
`NoSwitch.java` and `SwitchPass.java` run before and after auto-analysis
to make it deterministic: the stock Decompiler Switch Analysis applies
its results in a thread-dependent order, so `NoSwitch.java` turns it off
and `SwitchPass.java` runs it once the code is disassembled, one switch at
a time in address order.  With them a bare import reproduces the
checked-in export byte for byte for every image (Reproducing, below).  The
project is `third_party/firmware/ghidra/smartclock.gar` (Git LFS).  The
scripts run under `analyzeHeadless` (Reproducing, below)
or [ghidra-mcp](https://github.com/bethington/ghidra-mcp)'s
`run_ghidra_script` (7.0.0, at `cf8b12d`).

The sidecar, `z3805a-3543b.conventions.jsonl`, gives every function's
address, note and convention, and for a stack-argument function each
argument's offset and size in the original's layout.  The harness lays
out the image's arguments from it.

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
  the images' compiler's (`README.md`, "The calling convention"); every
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
   (below, "A file for some images").  Until 2026-11-14 an image that
   shared `common/` took all of it, and a function the new image
   lacked left too: the
   Z3817A 3752 sent back the hex DAC, the interpolator and its
   self-tests, the :OUTPut:PIN1 handlers and the root's unsupported
   entries, which it lacks, and the FPGA's loader and readback check,
   the QSPI's FPGA writes, holdover's TI statistics, the self-tests'
   run over their list, one entry shorter, and the rest its code
   changes or its data lays otherwise; the Z3816A 4001, the sixth,
   sent back three, `scpi_query_DIAGnostic_GPSystem_TIME`, whose
   `gps_time_local_get` gives a fraction too there,
   `satellite_elevation_azimuth`, whose cell holds a Doppler there,
   and `diag_pr_1pps`, a console word it lacks, the same code its
   `pr_satview`; the 58503B 1.01.04, the seventh, sent back
   the DUART's that it lacks, having an ACIA and the SCI in its place
   (`duart.c`'s input debounces and `duart_stop`, `duarta.c`'s driver,
   `drta_send_message` among it, and the two
   transmit tests, so that `common/duart.c` and `common/duarta.c` went,
   to come back for the images with a DUART, below), and four its code changes, `exception_name`, which names an
   unknown vector by its offset, `selftest_request`, which keeps the
   request's source, `scpi_set_DIAGnostic_GPSystem_UTC`, which takes a
   number out of range as 1, and `lamp_test_command`, which flashes
   the lamps first, and with them `holdover_steering_state`, which it
   lays out without the slope's sums, went from `common/types/` back
   to each image's `smartclock.h`; the Z3805A 1.01.03, the eighth,
   sent back three its code changes: `format_level`, which prints a
   level of none as dashes, `common/screen_level.c` going with it,
   `pps_init`, which turns the interrupt on through a routine of its
   own, and `duartb_reconfigure`, which holds the interrupts at level
   7 (PLAN.md, "a second image is ported by copying the first's work").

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
1.01.04, the Z3805A 1.01.03 and the Z3816A 4001.  Until 2026-12-10
every image included every one.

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
`layout_addresses.py`'s `UNTYPED_HOLDERS` names it with why (none now;
the Z3815A's `pll` until it was typed), since a check there is as
unseen (the Z3815A's status snapshots, until typed, held three of the
base's records' checks).  An aligned instruction counts toward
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
went back to each image's own `installer_scpi_diagnostic.c`.  Nor can it see a call to another routine, a callee's address
masked like any other: the Z3815A 4010's `console_write_polled` polls
the SCI where the others' poll channel B, the same instructions, so it
and four more like it went back to each image's own C
([`records/firmware-z3815a-4010-waves.md`](../records/firmware-z3815a-4010-waves.md),
"The export and the checks"); the
function check found them.  `check-common` now checks the callees too:
for each function `common/` defines, the routines each sharing image's
code refers to -- its calls and jumps, a fall through to the next
function, an address it takes, the tail of another function it branches
into, a thunk and what it goes to -- must be the routines its C names,
as clang parses it: its calls, the routines of a table it refers to, the
routines its bindings' and asm statements call, through every static
function it reaches, and a routine whose C is the body of a static
function it reaches (`status.h`'s, `scpi_engine.h`'s).  Each way: a
routine the code calls and the C does not name fails, and one the C
names and the code does not call.  At the commit before the five went
back, it fails on all five, and on `installer_system_init`, whose
`installer_parameter_record_read` the SCI wave's seeding then moved.
Where the image and the C differ for a reason, `common_check.py`'s
`CALLEE_EXCEPTIONS` names the function, the routine and the reason, by
kind: the code repeats in place a routine the C calls (`labs`, `abs`'s
code; the `pps` stubs' kernel calls); calls a routine for what the C
does with an operator (`format_duration_short`'s `ldiv`); takes a
routine's address as data (`random_dither`, `start_nothing`'s first
byte); calls the soft-float routines by other entries than the C's
bindings (`log`, `pow`, `sqrt`); or a finding not yet fixed, the
Z3815A's
([`records/firmware-z3815a-4010-waves.md`](../records/firmware-z3815a-4010-waves.md),
"The export and the checks").  An exception that no longer matches in each of its images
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
ported C, which agreed until the check compared them
([`records/firmware-z3815a-4010-waves.md`](../records/firmware-z3815a-4010-waves.md),
the first link run); a wrong `Scc`; `volatile` removed from a
polled wait; a debounce one read short; a wrong flash unlock address;
two SCPI root children swapped; a pForth diagnostic word's arguments
swapped; a wrong RAM write or console line after a known difference
(`log_erase`, `os_process_report`); a copy stopping differently from
the image's (`installer_status_register_setup`); D1 or A0 out of
`qspi_transfer_raw`'s clobbers, seen only on a completed transfer;
and, each agreeing before the check's coverage pass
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
([`README.md`, "Decompiling with Ghidra"](README.md#decompiling-with-ghidra)).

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
from the 58503A's, is the fourth image to share `common/`, its own code
read in its waves and link runs, until every C function of it was
written by hand, held to the same standard.  The Z3815A 4010's link
requires all 2404 of its functions and finds each defined: 1913 by
hand-written C, 478 by assembly and 13 as another routine's name.  The Z3801A
3543's, [`z3801a-3543.md`](z3801a-3543.md), seeded from the Z3805A's and
the third image to share `common/`, has its C functions written by
hand too, the primary's 1300 and the installer's 238, none left as the
decompiler's reading, the rest the image's assembly, and is held to
the same standard: of its function check, the primary's 1294 agree, 6
are known and 0
skipped, none failed, and the installer's 238 agree, 0 skipped; its
console sessions agree, 8 of 8.  The Z3801A 3543's link requires all
2018 of its functions and finds each defined: 1538 by hand-written C,
468 by assembly and 12 as another routine's name.  The Z3817A
3752's, [`z3817a-3752.md`](z3817a-3752.md), seeded from the Z3815A's
and, for its Oncore code, the 58503A's, is the fifth image to share
`common/`, every C function of it written by hand and held to the same
standard.  The Z3817A 3752's link requires all 2156 of its functions and
finds each defined: 1671 by hand-written C, 473 by assembly and 12 as another
routine's name.  The Z3816A 4001's, [`z3816a-4001.md`](z3816a-4001.md),
seeded from the 58503A's and, for what the 58503A has no counterpart
of, the Z3815A's, is the sixth image to share `common/`, every C
function of it written by hand and held to the same standard.  The
Z3816A 4001's link requires all 2140 of its functions and finds each
defined: 1655 by hand-written C, 473 by assembly and 12 as another routine's
name.  The 58503B 1.01.04's, [`58503b-1.01.04.md`](58503b-1.01.04.md),
seeded from the Z3817A's and, for what the Z3817A has no counterpart
of, the Z3816A's, is the seventh image to share `common/`, every C
function of it written by hand and held to the same standard.  The
58503B 1.01.04's link requires all 2208 of its functions and finds each
defined: 1723 by hand-written C, 473 by assembly and 12 as another routine's
name.  The Z3805A 1.01.03's, [`z3805a-1.01.03.md`](z3805a-1.01.03.md),
seeded from the 58503B's and, for what the 58503B has no counterpart
of, the Z3815A's, is the eighth image to share `common/`, every C
function of it written by hand and held to the same standard.  The
Z3805A 1.01.03's link requires all 2297 of its functions and finds each
defined: 1809 by hand-written C, 476 by assembly and 12 as another routine's
name.
