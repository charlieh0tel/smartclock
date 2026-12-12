# Hardware investigations

Questions a bench can settle and the firmware images cannot.  Each
item names the open question in `docs/firmware/README.md` it would close, what
to measure, and what the answer changes.  Receiver access needs
authorization under `AGENTS.md`; `smartclock-cli flash` has a specific
exception for firmware installation.  Items that need the console are
marked as wanting a spare unit.

Stop the daemon before any direct-mode work; it holds the port.

What the 58503A's background debug port, J12, reads is in
[`58503a-bdm.md`](58503a-bdm.md).

*Photos* paragraphs record what the bench's board photos settle, read
on 2026-10-23: the photo under `images/`, and the region as pixels
x0,y0 to x1,y1 of the full-size photo after its EXIF rotation.  The
Z3805A's parts are mapped in
[`board-atlas.html`](https://charlieh0tel.github.io/smartclock/board-atlas.html).
Until 2026-10-30 only the component sides were photographed; the
Z3805A's solder side is now photographed too, but most signal lines
change layer through vias within a few millimeters of a part's pins,
so a line between two parts is followed with a meter, not by eye.

## Working on the open Z3805A board

The procedures under items 13, 20, 21, 23 and 28 are written for the
bench Z3805A (Z3805-68001, `board-atlas.html`) with the power off,
with an ohmmeter.  The photos they call for are in `bench.md`, "Photos still
wanted".  These rules hold for all of them, and for items 24 to 26 on
the bench 58503A (58503-60001 Rev C), with that board's parts as item
24 places them.

*Before measuring.*

1. Stop the daemon, unplug the DC input at the rear panel, and wait a
   minute.  Read +5 V (U33 pin 63 or U28 pin 8, below) and the ±15 V
   rails to ground on the DC volts range; go on only when each reads
   under 0.1 V.
2. Wear a wrist strap to the chassis.  The oscillator and any outer
   oven stay hot for a while after power-off; keep hands off them.
3. Leave S1 alone: changing a position is item 13's own test.
4. The board can stay in the chassis.  Where a cable or bracket hides
   a pin (J12 is partly behind one), note it rather than remove parts,
   and ask before unplugging the GPS engine or the front ribbon.

*Measuring.*

- Resistance range, lowest scale; null the leads.  Read each pair
  both ways round.  A trace reads under 1 Ω.  Anything from a few ohms
  to a few hundred kilohms is a part in series or a path through other
  parts, often a CMOS input's protection diodes, which read differently
  with the leads swapped: record the value and both polarities.  A
  continuity beeper alone cannot tell a trace from a 10 Ω resistor.
- U33's leads are fine pitch.  Probe the toe of the lead where it
  meets its pad, or a via on the same line, with a sharpened tip; never
  slide along the row.  Count from a corner, then confirm the count by
  a ground pin near it (below).
- Ground is any VSS pin of U33, U3's GND, or the J4/J5 shells.  Check
  the chosen point against two others before using it.

*Pins this file uses.*  The MC68331 in the 132-pin QFP, from
MC68331UM Figure 3-2 (page 3-4; again as Figure B-1).  Pin 1 is at
the middle of the top edge, marked by the dot; the numbers run
counterclockwise seen from above: 1 down to 17 leftward along the top,
18 to 50 down the left side, 51 to 83 left to right along the bottom,
84 to 116 up the right side, 117 to 132 along the top to pin 1.

| U33 pin | Signal | Used by |
| ------- | ------ | ------- |
| 51, 59, 67, 83 | VSS | the bottom row's count check: the 1st, 9th, 17th and 33rd pins from its left corner |
| 29, 34, 40 | VSS | the left side's count check |
| 63, 65, 84 | VDD | +5 V |
| 54 | IPIPE/DSO | item 13, J12 |
| 55 | IFETCH/DSI | item 13, J12 |
| 56 | BKPT/DSCLK | item 13, J12 |
| 58 | FREEZE/QUOT | item 13, J12 |
| 68 | RESET | items 13, 20 |
| 69 | HALT | item 13 |
| 70 | BERR | item 13, J12 |
| 85 | PE5/DS | item 13, J12 |
| 71 to 77 | PF7/IRQ7 down to PF1/IRQ1; pin 76 is PF2/IRQ2 | item 21 |
| 79 | R/W | item 20 |
| 89 | PE0/DSACK0 | item 21 |
| 91, 92, 93, 94, 97, 98, 99, 100 | DATA15, 14, 13, 12, 11, 10, 9, 8 | item 20; an 8-bit port is on DATA15 to DATA8 (MC68331UM 4.4.2) |
| 35, 36, 37 | ADDR13, ADDR14, ADDR15 | item 20 |
| 43, 44, 45 | PQS0/MISO, PQS1/MOSI, PQS2/SCK | item 24 |
| 46, 47, 48, 49 | PQS3/PCS0/SS, PQS4/PCS1, PQS5/PCS2, PQS6/PCS3 | item 24 |
| 73 | PF5/IRQ5 | item 25 |
| 119 | PC1/FC1/CS4 | item 26 |
| 120 | PC2/FC2/CS5 | items 20, 24 |
| 123 | PC5/ADDR21/CS8 | item 21 |
| 125 | ADDR23/CS10 | item 21 |

The other parts' pinouts are from their data sheets in
`third_party/`; check each on the board by its ground pin before use:

| Part | Pins used | Source |
| ---- | --------- | ------ |
| U3, SCC68692 PLCC-44 | GND 22, /INTR 24, /CS 39, /IACK 41, VCC 44, /DTACK 10; no-connects 1, 12, 23 and 34 | `philips/SCC68692.pdf`, Figure 1 (page 3); the 40-pin DIP there, as in MC68681.pdf 6.1, is GND 20, /INTR 21, /CS 35, /IACK 37, VCC 40, /DTACK 9.  On the board, GND 22 reads 0 Ω to ground and VCC 44 to +5 V. |
| U28, TL7705A SO-8 | /RESIN 2, GND 4, /RESET 5, RESET 6 (active high), VCC 8 | `ti/tl7705a.pdf`, section 5 (page 3) |
| U44 (Z3801A), 74ABT574A SO-20 | /OE 1, D0 to D7 2 to 9, GND 10, CP 11, Q7 to Q0 12 to 19, VCC 20 | `philips/74ABT574A.pdf`, Table 2 |
| U22, U25, U27, 74AC138; U23, 74ACT138 | A0 to A2 1 to 3, /E1 4, /E2 5, E3 6, /Y7 7, GND 8, /Y6 to /Y0 9 to 15, VCC 16 | `fairchild/74AC138.pdf`, connection diagram (page 1; it names the outputs /O0 to /O7) |
| U29, DM74ALS09 | inputs 1, 2, 4, 5, 9, 10, 12, 13; open-collector outputs 3, 6, 8, 11; GND 7, VCC 14 | `fairchild/DM74ALS09.pdf`, connection diagram (page 1) |
| U37, MC144110DW SOG-20 | Din 1, ENB 8, VSS 9, CLK 12, Dout 19, VDD 20; no-connects 10 and 11 | `motorola/MC144110.pdf`, Figure 2 (the DW package) |

PLCC pins are numbered from pin 1 at the middle of the edge with the
chamfered corner nearest it, counterclockwise seen from above.

*Recording.*  Under the item, a dated paragraph in the form the
others use (*Measured on the bench Z3805A, 3625A01487, date*), the
meter, and a table of every pair read, including the ones that read
open: a reading of "open" is a result.  Tick the item's TODO and
update `board-atlas.json` and rerun `make board-atlas` where a part's
identification or role changes, and `block-diagram.json` (`make
block-diagram`) where a block's or a signal's mark does.

## Register reads through the console

`smartclock-cli read-registers` reads, through the pForth console, the
registers that bear on items 21 and 26 and whose reads change
nothing.  It enters and leaves the console as `read-memory` does
(`firmware/console.md`, "Reading memory through it"): an empty line,
`:SYSTem:LANGuage "PFORTH"` if no console prompt answers, `hex`, one
`<address> c@ u.` or `w@ u.` per register, `decimal`, then `halt`,
checked with `:SYSTem:LANGuage?`.  Nothing is
stored, defined or executed: it does not take `read-memory`'s fallback
through the installer, which uses `execute`, so if `halt` does not
bring back the primary the port stays at the console, for `halt` by
hand or a power cycle.  It never sends `:DIAGnostic:ERASe` or
`:DIAGnostic:DOWNload`, and through `--daemon` it refuses to run.  It
is a dry run unless given `--read` and `--serial`, as `flash` needs
`--write` and `--serial`:

    smartclock-cli read-registers --model z3805a      # prints the plan; opens nothing
    sudo systemctl stop smartclockd@<port>
    smartclock-cli --device <port> --capture regs.jsonl \
        read-registers --model z3805a --read --serial <serial>
    sudo systemctl start smartclockd@<port>

`--model 58503a` for the 58503A.  Before any register it reads, a
byte at a time, the EEPROM's model at `0x400012` and serial at
`0x400024` and the revision string in the flash (`3543B` at
`0x12eee`, `3704` at `0x1309c`), and stops on a mismatch.  Its output
is a Markdown table, one row per register: the value the reset code
leaves, the value read and its fields named.  The dry run lists what
it reads.

*What it reads, and what each answer means.*

| Item | Register | Address | The image | What the read says |
| ---- | -------- | ------- | --------- | ------------------ |
| 21 | DUART IVR | `0x200019` | `0x43` (`boot_duart_early_init` `0x500`, `duart_init` `0x1da1a`; 3704 `0x1d86c`) | the vector the DUART puts on the bus at an acknowledge: `0x43`, vector 67, settles the vector half of item 21; `0x0f` is its reset value, the 68681's uninitialized vector (MC68681 4.2.19) |
| 21 | DUART ISR | `0x20000b` | varies | what is pending; with the IMR, whether /INTR is low at the read |
| 21 | IMR, `duart_shadow` + 4 | `0x102ed4`; 3704 `0x1031f8` | varies | the IMR is write-only (MC68681 Table 4-1), so the code's copy (`firmware/structures.md`, "The DUART's shadows") |
| 21 | PORTE0 | `0xfffa11` | varies | PE0, DSACK0's pin, a discrete input under PEPAR `0x32` and DDRE `0x40`, so a read returns the pin (MC68331UM 4.9.3): 1 is a pull-up or a tie to a line idling high, 0 a tie low; the rest read their latch |
| 21 | DDRE | `0xfffa15` | `0x40` | PE6 alone an output (the FPGA's PROGRAM) |
| 21 | PORTF0 | `0xfffa19` | varies | PF3, the FPGA's DONE, the one input, reads its pin; every other bit, PF2 as IRQ2 and the 58503A's PF5 included, reads its latch (4.9.3), so not /IRQ2's level |
| 21 | DDRF | `0xfffa1d` | `0xf7` | PF3 alone an input (the FPGA's DONE) |
| 26 | PORTC | `0xfffa41` | `0x7f`, its reset value; no image writes it | PC1's latch, which drives pin 119 only where CSPAR0 makes CS4 a discrete output, as 3633's boot code does; 3704 and 3543B make it a select.  The MC68331 has no DDRC: port C is output only (D.3.22) |

The tool prints `ISR AND IMR` after the table: what is both pending
and enabled, so whether /INTR is low at the reads.  Zero is the idle
state.  It is one look, which the handler clears within microseconds,
and no register shows /IRQ2's pin, so it is not item 21's answer.

*The SIM's supervisor-only registers.*  CSPAR0 and CSPAR1, CSBARBT to
CSBAR10, CSORBT to CSOR10, PICR (with PIV, its low byte), PITR, PEPAR,
PFPAR, SIMCR and SYPCR are "S" registers, supervisor access only, in
MC68331UM Table D-3.  The console runs in user mode (`firmware/restart.md`,
"The watchdog", the logged `SR = 0010`).  The ports above are "S/U",
opened to user mode by SIMCR's SUPV 0: every image writes SIMCR
`0x014a` (Z3805A `0x145a2`, 3704 `0x145fc`).  So the console cannot
read the chip-select values items 21 and 26 ask about, and
what they are is the reset code's (`firmware/chip-selects.md`): CS4 a
select in both images (CSPAR0 `0x2bff`, field 10, 8-bit), enabled only
in the Z3805A's (CSOR4 `0x7830`, internal DSACK, 0 wait; the 58503A
leaves CSBAR4 and CSOR4 at reset, BYTE disabled); CS8 and CS10
external DSACK (CSOR8 `0x3bf0`, CSOR10 `0x2bc4`, DSACK field 1111) and
every other select internal; PICR `0x0542`, the PIT at level 5 with
vector `0x42`.  On the bench 58503A the chip selects read the same
over BDM (`58503a-bdm.md`, "The chip selects").  MC68331UM does not
say what a user-mode read of an "S" register returns.  On 2026-10-10 a bench Z3801A read the SIM's
registers through the console as zeros (`firmware/restart.md`, "The
watchdog").  `--supervisor-registers` reads them after everything
else, so the first tells whether this unit does the same, at the risk
of a bus error, a restart and a `Re-boot` in the log; values of zero
answer only that, not item 21 or 26.  Ask first, and use it
once.

*DSACK1.*  Not readable, and not needed: chip select 8 asks for an
external acknowledge (CSOR8's DSACK 1111), and PEPAR `0x32` makes PE1
DSACK1 and leaves PE0 a port pin, so a DUART cycle can end only by
DSACK1; without one, the bus monitor (SYPCR `0xcc`, BME set) ends it
with a bus error and the unit restarts.  A DUART that works under that
firmware has its /DTACK on DSACK1, directly or through logic; which,
is item 21's step 5.

*Never read, and refused if asked for* (the tool checks every address
before it sends anything; the dry run lists them):

- DUART MR1/MR2 (`0x200001`, `0x200011`): a read moves the mode
  register pointer (MC68681 4.2.1), so the code's next MR1 write lands
  in MR2.
- DUART `0x200005` and `0x200015`: "do not access", factory test;
  "Reading this location will result in undesired effects ... Register
  contents may also be changed" (MC68681 Table 4-1).
- RHRA and RHRB (`0x200007`, `0x200017`): a read takes a character
  from the receive FIFO, channel B's being the console's own input.
- IPCR (`0x200009`): a read clears its change bits and ISR[7]
  (SCC68692, IPCR).
- CUR and CLR (`0x20000d`, `0x20000f`): valid only with the counter
  stopped (MC68681 3.5, 4.2.17).
- Start and stop counter (`0x20001d`, `0x20001f`): address-triggered
  commands; a read restarts or stops the counter, the second clearing
  ISR[3] (MC68681 3.5).
- Even addresses in chip select 8's window: it is the lower byte lane
  only.
- Chip select 5's window, `0x300000` to `0x30ffff`: the lamp latch,
  S1, the FPGA's registers and the EFC strobe at `0x306000`.  Whether
  a read strobes the latch or the AD569's /LBE depends on the decode
  items 20 and 27 trace; an FPGA register read may latch its counter.
- Chip select 4's window, `0x500000` to `0x5007ff`: no known part on
  the Z3805A; on the 58503A no select answers, so a bus error and a
  restart.
- SWSR and the SIM's factory test registers; and any address no select
  maps, which ends in a bus error.

*What reads cannot settle* in items 20 to 27, so the tool leaves out:
item 20's latch and item 27's chain are write-only or strobed by a
read (above); item 22 is done; item 23 is a rail; item 24's QSPI setup
is the image's and the panel's presence already known; item 25's PF5
is an output, whose PORTF0 bit reads the latch (4.9.3), not the pin,
so the table shows what the code drives, not where it goes; item 26's
wiring is continuity.

*Expected on the bench*, from the image's values and the reset
values: `ISR AND IMR` `00`, IVR `43`, DDRE `40`, DDRF `f7`, PORTC `7f`
and PF3 1 (the FPGA configured) on both units; anything else is worth
recording, PE0's level among it.

## Register reads through the console

`smartclock-cli read-registers` reads, through the pForth console, the
registers that bear on items 21 and 26 and whose reads change
nothing.  It enters and leaves the console as `read-memory` does
(`firmware/console.md`, "Reading memory through it"): an empty line,
`:SYSTem:LANGuage "PFORTH"` if no console prompt answers, `hex`, one
`<address> c@ u.` or `w@ u.` per register, `decimal`, then `halt`,
checked with `:SYSTem:LANGuage?`.  Nothing is stored, defined or
executed: it does not take `read-memory`'s fallback through the
installer, which uses `execute`, so if `halt` does not bring back the
primary the port stays at the console, for `halt` by hand or a power
cycle.  It is a dry run unless given `--read` and `--serial`, as
`flash` needs `--write` and `--serial`:

    smartclock-cli read-registers --model z3805a      # prints the plan; opens nothing
    sudo systemctl stop smartclockd@<port>
    smartclock-cli --device <port> --capture regs.jsonl \
        read-registers --model z3805a --read --serial 3625A01487
    sudo systemctl start smartclockd@<port>

`--model 58503a --serial 3710A01056` for the 58503A.  Before any
register it reads, a byte at a time, the EEPROM's model at
`0x400012` and serial at `0x400024` and the revision string in the
flash (`3543B` at `0x12eee`, `3704` at `0x1309c`), and stops on a
mismatch.  Its output is a Markdown table, one row per register: the
value the reset code leaves, the value read and its fields named.
About 30 requests; a few seconds at 19200 baud.

*What it reads, and what each answer means.*

| Item | Register | Address | The image | What the read says |
| ---- | -------- | ------- | --------- | ------------------ |
| 21 | DUART IVR | `0x200019` | `0x43` (`boot_duart_early_init` `0x500`, `duart_init` `0x1da1a`; 3704 `0x1d86c`) | the vector the DUART puts on the bus at an acknowledge: `0x43`, vector 67, settles the vector half of item 21; `0x0f` is its reset value, the 68681's uninitialized vector (MC68681 4.2.19) |
| 21 | DUART ISR | `0x20000b` | varies | what is pending; with the IMR, whether /INTR is low at the read |
| 21 | IMR, `duart_shadow` + 4 | `0x102ed4`; 3704 `0x1031f8` | varies | the IMR is write-only (MC68681 Table 4-1), so the code's copy (`firmware/structures.md`, "The DUART's shadows") |
| 21 | PORTE0 | `0xfffa11` | varies | PE0, DSACK0's pin, a discrete input under PEPAR `0x32` and DDRE `0x40`, so a read returns the pin (MC68331UM 4.9.3): 1 is a pull-up or a tie to a line idling high, 0 a tie low; the rest read their latch |
| 21 | DDRE | `0xfffa15` | `0x40` | PE6 alone an output (the FPGA's PROGRAM) |
| 21 | PORTF0 | `0xfffa19` | varies | PF3, the FPGA's DONE, the one input, reads its pin; every other bit, PF2 as IRQ2 and the 58503A's PF5 included, reads its latch (4.9.3), so not /IRQ2's level |
| 21 | DDRF | `0xfffa1d` | `0xf7` | PF3 alone an input (the FPGA's DONE) |
| 26 | PORTC | `0xfffa41` | `0x7f`, its reset value; no image writes it | PC1's latch, which drives pin 119 only where CSPAR0 makes CS4 a discrete output, as 3633's boot code does; 3704 and 3543B make it a select.  The MC68331 has no DDRC: port C is output only (D.3.22) |

The tool prints `ISR AND IMR` after the table: what is both pending
and enabled, so whether /INTR is low at the reads.  Zero is the idle
state.  It is one look, which the handler clears within microseconds,
and no register shows /IRQ2's pin, so it is not item 21's answer.

*The SIM's supervisor-only registers.*  CSPAR0 and CSPAR1, CSBARBT to
CSBAR10, CSORBT to CSOR10, PICR (with PIV, its low byte), PITR, PEPAR,
PFPAR, SIMCR and SYPCR are "S" registers, supervisor access only, in
MC68331UM Table D-3.  The console runs in user mode (`firmware/restart.md`,
"Restarting", the logged `SR = 0010`).  The ports above are "S/U",
opened to user mode by SIMCR's SUPV 0: every image writes SIMCR
`0x014a` (Z3805A `0x145a2`, 3704 `0x145fc`).  So the console cannot
read the chip-select values items 21 and 26 ask about, and what they
are is the reset code's (`firmware/chip-selects.md`): CS4 a select in
both images (CSPAR0 `0x2bff`, field 10, 8-bit), enabled only in the
Z3805A's (CSOR4 `0x7830`, internal DSACK, 0 wait; the 58503A leaves
CSBAR4 and CSOR4 at reset, BYTE disabled); CS8 and CS10 external DSACK
(CSOR8 `0x3bf0`, CSOR10 `0x2bc4`, DSACK field 1111) and every other
select internal; PICR `0x0542`, the PIT at level 5 with vector `0x42`.
MC68331UM does not say what a user-mode read of an "S" register
returns.
On 2026-10-10 a bench Z3801A read them through the console as zero
(`firmware/restart.md`); the mc683xx core answers the first with a bus
error, which no handler claims, and the watchdog restarts the unit
("Emulator results" below).  `--supervisor-registers` reads them
after everything else, so the first tells which is right, at the risk
of a restart and a `Re-boot` in the log; values of zero answer only
that, not item 21 or 26.  Ask first, and use it once.

*DSACK1.*  Not readable, and not needed: chip select 8 asks for an
external acknowledge (CSOR8's DSACK 1111), and PEPAR `0x32` makes PE1
DSACK1 and leaves PE0 a port pin, so a DUART cycle can end only by
DSACK1; without one, the bus monitor (SYPCR `0xcc`, BME set) ends it
with a bus error and the unit restarts.  A DUART that works under that
firmware has its /DTACK on DSACK1, directly or through logic; which,
is item 21's step 5.

*Never read, and refused if asked for* (the tool checks every address
before it sends anything; the dry run lists them):

- DUART MR1/MR2 (`0x200001`, `0x200011`): a read moves the mode
  register pointer (MC68681 4.2.1), so the code's next MR1 write lands
  in MR2.
- DUART `0x200005` and `0x200015`: "do not access", factory test;
  "Reading this location will result in undesired effects ... Register
  contents may also be changed" (MC68681 Table 4-1).
- RHRA and RHRB (`0x200007`, `0x200017`): a read takes a character
  from the receive FIFO, channel B's being the console's own input.
- IPCR (`0x200009`): a read clears its change bits and ISR[7]
  (SCC68692, IPCR).
- CUR and CLR (`0x20000d`, `0x20000f`): valid only with the counter
  stopped (MC68681 3.5, 4.2.17).
- Start and stop counter (`0x20001d`, `0x20001f`): address-triggered
  commands; a read restarts or stops the counter, the second clearing
  ISR[3] (MC68681 3.5).
- Even addresses in chip select 8's window: it is the lower byte lane
  only.
- Chip select 5's window, `0x300000` to `0x30ffff`: the lamp latch,
  S1, the FPGA's registers and the EFC strobe at `0x306000`.  Whether
  a read strobes the latch or the AD569's /LBE depends on the decode
  items 20 and 27 trace; an FPGA register read may latch its counter.
- Chip select 4's window, `0x500000` to `0x5007ff`: no known part on
  the Z3805A; on the 58503A no select answers, so a bus error and a
  restart.
- SWSR and the SIM's factory test registers; and any address no select
  maps, which ends in a bus error.

*What reads cannot settle* in items 20 to 27, so the tool leaves out:
item 20's latch and item 27's chain are write-only or strobed by a
read (above); item 22 is done; item 23 is a rail; item 24's QSPI setup
is the image's and the panel's presence already known; item 25's PF5
is an output, whose PORTF0 bit reads the latch (4.9.3), not the pin,
so the table shows what the code drives, not where it goes; item 26's
wiring is continuity.

*Emulator results*, 2026-10-24, the bench units' EEPROM dumps, each
run ending back in `"PRIMARY"`:

| Register | Image | Z3805A Unicorn | Z3805A mc683xx | 58503A Unicorn | 58503A mc683xx |
| -------- | ----- | -------------- | -------------- | -------------- | -------------- |
| DUART IVR | `0x43` | `43` | `43` | `43` | `43` |
| DUART ISR | | `11`, TxRDYA, TxRDYB | `11` | `11` | `11` |
| IMR shadow | | `22`, RxRDYA, RxRDYB | `22` | `22` | `22` |
| PORTE0 | | `40` | `ff` | `40` | `ff` |
| DDRE | `0x40` | `40` | `40` | `40` | `40` |
| PORTF0 | | `ff` | `ff` | `ff` | `ff` |
| DDRF | `0xf7` | `f7` | `f7` | `f7` | `f7` |
| PORTC | `0x7f` | `00` | `7f` | `00` | `7f` |
| the "S" registers | as above | all 32 as the image sets them | SIMCR: bus error, watchdog restart | all 32 as the image sets them | SIMCR: bus error, watchdog restart |

The cores differ only in how each models the SIM, none of it a board
fact: Unicorn's SIM ignores privilege, so it reads the "S" registers
as written, starts PORTC at zero and reads PE0's latch; mc683xx gives
PORTC its reset `0x7f`, reads port E's input pins high, and takes a
user-mode "S" access to the external bus, where nothing answers.  After its restart the tool found
the port already at SCPI and checked it there, sending no `halt`.  On
the bench, `ISR AND IMR` should be `00`, IVR `43`, DDRE `40`, DDRF
`f7`, PORTC `7f` and PF3 1 (the FPGA configured) on both units;
anything else is worth recording, PE0's level among it.

## 1. The word that chooses G

*Open item:* what drives bit 8 of the read-only port at `0x302000`
(the Z3816A's chip select 7, CSBAR7 `0x3020` at `0x24706`; in the
Z3801A and Z3805A the address is in chip select 5's window instead,
`firmware/restart.md`, "The chip selects"), which picks
−1.25 × 10⁻¹² or −2.125 × 10⁻¹² per EFC unit on the Z3816A.
Bit 8 of the word is bit 0 of the byte at `0x302000`, on DATA8; on
the 58503A's board that bit is S1's position 1, measured (item 13,
"Measured, S1 on the 58503A").  Whether the Z3816A's board wires S1
the same way is not checked.

- [ ] TODO: needs a Z3816A, which the bench lacks: trace CS7 to the
  device it strobes and what feeds its D8.

- Follow the MC68331's CS7 pin (CSPAR1 field 1; pin table in
  MC68331UM appendix D) to the device it strobes -- a buffer, a latch,
  or a switch pack.  Note what feeds its D8 line.
- If it is a link or switch, record its position and the unit's
  oscillator option.  If it is a signal, trace it to the oscillator or
  DAC board.
- Cross-check against the actual EFC sensitivity (item 2).

*Changes:* the G row of the loop table loses "by a hardware bit", and
the two Z3816A gains get names.

## 2. The actual EFC sensitivity and its sign

*Open item:* G is the sensitivity the firmware *assumes*, negative on
the Z3816A and positive on the Z3801A; neither is measured.

- [x] Z3801A, 2026-10-10 (below).
- [ ] TODO: measure G on the Z3805A; the Z3816A needs a unit the bench
  lacks.

- With the receiver in holdover or with the loop open (a `phase_off`
  setpoint is console-only; do not use it -- instead compare EFC
  against a frequency counter over a long locked run), log
  `:DIAGnostic:ROSCillator:EFControl:RELative?` and the 10 MHz
  frequency against an external reference.
- Fit frequency against EFC.  The slope in fractional frequency per
  percent, scaled by the EFC word per percent, is the real G.

*Measured on the bench 58503A, 3704-C, 2026-09-26* (`efc.md`, "The pull,
measured"): **+3.94 × 10⁻¹³ per count**, count up raising the frequency,
from a retrim that left the crystal on 10 MHz at 0 V and the receiver
holding count 0, 4.568 V, with the output 2.840 × 10⁻⁷ low.  The
58503A image, revision 3633, assumes G = +6.25 × 10⁻¹³: the sign
agrees and the real gain is 0.63 of the assumed.  Still open for the
Z3816A, whose image picks one of two negative values and of which the
bench has no unit, the Z3801A and the Z3805A.

*Measured on the bench Z3801A, 3543-A, 2026-10-10*: **+6.0 × 10⁻¹³
per count**, count up raising the frequency.  Method: with the
receiver in manual holdover (`:ROSCillator:HOLDover:INITiate`), whose
EFC is the float at `0x1024fe` (`0x35a` off `0x1021a4`) plus an aging
term (`0x102502`, then 0) and the oscillator-current term
(`firmware/loop.md`), that float was set from the pForth debug console
with Forth's `!` to its value (866261.625), +16384.0, its value,
−16384.0 and its value again.
`:DIAGnostic:ROSCillator:EFControl:ABSolute?` followed to the count
each time.  The 10 MHz output, on an Agilent 53230A with a 1 s gate
subtracting 10 MHz, averaged over 100 to several hundred readings
(standard deviation 2.5 to 3.7 mHz):

| EFC | Mean |
|---|---|
| 866261 | +0.130 mHz |
| 882645 | +99.880 mHz |
| 866261 | −0.176 mHz |
| 849877 | −97.061 mHz |
| 866261 | +0.447 mHz |

Taking each step against the mean of the readings either side of it,
+16384 moved the output +99.90 mHz (6.10 × 10⁻¹³ per count) and
−16384 moved it −97.20 mHz (5.93 × 10⁻¹³); the span, 197.10 mHz over
32768 counts, is 6.02 × 10⁻¹³ per count.  The three readings at the
setpoint lie within 0.62 mHz, so the two steps differ by more than
the readings' scatter.  The Z3801A image assumes +6.25 × 10⁻¹³
(`firmware/loop.md`, "In every image"): the sign agrees and the real
gain is 0.96 of it.  A first try the same day at ±4096, five or six
readings per point read by eye, gave 5.7 × 10⁻¹³.  The pForth word
`efc_wr`, which writes the EFC cell itself, did not hold: the
holdover recomputes the cell from the float each pass.

*Changes:* whether the loop's poles sit where the derivation puts
them (−1/(2τ)) or are scaled by the ratio of real to assumed G.

## 3. Which connector the SCI reaches

*Open item:* the SCPI port is the processor's own SCI in the Z3816A
image; that it is the RS-422 port on J3 is inferred, not traced.

- [ ] TODO: with a board open, trace the SCI's and the DUART channel B's
  pins to their connectors.

- Follow the SCI's TXD/RXD pins (PQS7/PQS6 on the MC68331) to the
  level converter and connector.
- On the Z3801A, follow the 68681 DUART's channel B (TXB/RXB) the
  same way, since that image drives its host port there.

*Photos:* on the board the serial connector is J1, silkscreened RS232
and RS422 (`z3805a-cpu-fpga-flash.jpg`, 150,2850 to 1050,3072); J3 is
the rear panel's designator for it (`z3801a-rear-panel.jpg`, "Port 1
J3").  Beside J1 sit U2, a Linear Technology LT1180ACS RS-232 driver
and receiver, two of each (`z3805a-interior.jpg`, 450,900 to
1000,1250), and the footprints U5, U6 and U7, bare on the Z3805A.  The
58503A fits U7 and not U5/U6 (`58503a-interior.jpg`, 1120,3650 to 1300,3830),
an SO-8 National DS8921M, an RS-422 line driver and receiver pair
(marking 6ZAG DS892 1M); beside the RS-232/RS-422 jumper block XW1, it
is inferred, not traced, to be the port's RS-422 side.  The Z3801A,
whose port the manual makes RS-422, fits an AT&T 1141LL at U5
(`z3801a-main-board.jpg`, 1500,2550 to 2150,3072), which suggests its
RS-422 driver goes there, and a National DS8921M at U7 (marking 48AD
DS892 1M; owner, 2026-11-27; `bench.md`).  U5 and U6 are a co-layout: one SOIC-16
footprint labeled both, bare on the Z3805A and the 58503A (owner,
2026-11-10).
The lines from U33's PQS6 and PQS7 leave through vias; not followed.
Still needs the bench.

*Changes:* closes "That the SCI is the port wired to J3".

## 4. Whether DUART channel B reaches a header

*Open item:* the Z3816A firmware leaves channel B idle apart from a
loopback self-test; a 59551A would need a second port for PORT 2.

- [ ] TODO: trace TXB/RXB from the DUART to any header.

- Follow TXB/RXB from the DUART.  Note any unpopulated header or
  spare connector they reach; no firmware talks on it, so this is
  documentation only.

*Photos:* the DUART, U3, is a Philips SCC68692C1A44, the 68681's
44-pin PLCC successor, read across `z3805a-main-board.jpg` (380,2150
to 680,2560), `z3805a-board-right.jpg` (2680,950 to 3072,1350) and
`z3805a-cpu-fpga-flash.jpg` (1950,2800 to 2550,3072); the 58503A's is
the same part.  The unfitted footprints near it on the Z3805A, J2 and
the one at J3's place on the 58503A, both boxed headers on the 58503A
(`58503a-interior.jpg`), are the candidates; TXB and RXB leave U3
through vias and were not followed.  Still needs the bench.

The SCC68692's data sheet (`third_party/philips/SCC68692.pdf`) gives
TxDB as PLCC pin 13 and RxDB as pin 11.  It is the MC68681's register
map and commands, with additions the firmware does not use: CR
commands `0x8` to `0xf` (RTS, the receiver timeout mode and, on
channel A, power down), where the MC68681 has bit 7 reserved; and
reads of registers 2 and 10, "do not access" on the MC68681, which
here toggle the baud-rate and 1X/16X test modes (Table 1, Table 6).
The firmware issues only commands `0x0` to `0x7` and only writes the
command registers (`firmware/include/mc68681.h`), so the MC68681's
description is the board's as far as the firmware goes.

## 5. The outer oven's enable and readback

*Open items:* that PORTGP bit 5 (PGP5) reaches P2/8, that the ADC is
an ADC0838, and how the Z3801A's "Oven" and "Secondary oven voltage"
channels map to volts at P2/9 are owners' reports, not traced here.

- [x] The ADC, from photos, 2026-10-23: U35 is a National ADC0838CCV
  on the Z3805A (`z3805a-cpu-fpga-flash.jpg`, 700,500 to 1700,1000)
  and on the 58503A (`58503a-interior.jpg`, 50,2100 to 800,2900).
  Public data sheet: National ADC0831/2/4/8.  Beside it, U36 is a TI
  TLC0820AC, a second 8-bit converter with a parallel output, on all
  three boards.
- [ ] TODO: trace PGP5 to P2/8 and calibrate the P2/9 channel against
  a meter.  P2 is not in the Z3805A photos, which are out of focus
  over the oscillator side; PGP5 leaves U33 through a via.

*Seen on the bench 58503A* (58503-60001 Rev C), 2026-11-21: the
oscillator's connector on its main board is P3, not P2 as the
owners' reports name it; which of its pins carry the enable and the
readback is not checked.  This unit has no outer oven (the owner,
2026-11-21).  Its PGP5 read 0 over J12 (`58503a-bdm.md`) that day,
as 3704 leaves it: 3704 never raises it (`firmware/ovens.md`).  What
PGP5 drives on this board is not established.

- Trace PGP5 (MC68331 pin, see the manual's pinout) to P2/8 and
  confirm the level changes when the firmware's state passes
  `external oven warmup` (the `Oven Pwr` field on the status screen).
- Identify the ADC by its markings and confirm which of its inputs
  P2/9 feeds.
- Record the ADC count for P2/9 against a meter at two or three
  heater voltages, to give the "Secondary oven voltage" channel its
  unit.  The firmware's alarm limit is 6.8 in that unit.

*Changes:* the ovens section's owner-report caveats become
measurements; the health-monitor table gets a unit for the oven
channels.  The 58503A image (revision 3633) has two oven channels
with a default reading of 4.0 and a message naming one `Primary oven
voltage`, so the unit to establish is volts at P2/9 against that
reading.

## 6. The oscillator-current channel's unit

*Open item:* channel 6 (`Oscillator current`) has a nominal 250 and a
limit 650 after 4.489 per ADC count, unit unknown.

- [ ] TODO: measure across the oven supply's sense resistor against
  channel 6.

- Find the sense resistor in the oven supply; measure the voltage
  across it and the supply current at warm-up and at steady state, and
  compare with the channel's value from `:DIAGnostic:...` or the status
  screen.

*Changes:* the c·s term of the loop gets a physical scale; the
`Oscillator current` health channel gets a unit.

## 7. The warm-restart path

*Open item:* the firmware keeps its loop state across a reset when
the reset-status register shows neither EXT nor POW and the RAM
checksum holds.  Exercised on the 58503A on 2026-11-21
("Measured, resets on the 58503A", below): a power-up and an external
reset are cold and a watchdog reset warm, as the code says.

- [x] External reset on the 58503A (58503-60001 Rev C, 3704),
  2026-11-21: cold, RSR `0x80`; a watchdog reset is
  warm, RSR `0x20` (below).
- [ ] TODO: watch whether τ and the aging fit read back unchanged
  across a warm (watchdog) restart.
- [x] RSR after a true power-up on the 58503A, 2026-11-21: `0x40`, POW
  alone (below).
- [x] RSR after the firmware restarts from an exception on the 58503A,
  2026-11-21: `0x10`, HLT, a halt-monitor reset (below).

- Both software restarts in the image discard that state before
  resetting (`docs/firmware/restart.md`, "Restarting"): `:SYSTem:PON` zeroes
  the region and `:SYSTem:PRESet` clears its flag.  Neither exercises
  the warm path, and this project sends neither.  `*TST?` does not
  reset the processor: it resets the GPS engine and sends the loop
  back through `powerup` with the loop's RAM intact, so it does not
  test this path either.  On a spare unit it is the one way to watch
  the receiver re-acquire from the daemon's log without touching the
  power.
- A brief external reset, if the board has a reset input, shows
  whether EXT alone (without POW) counts as warm.  No command triggers
  a RESET-instruction restart with the flag intact.
- Watch whether τ (loop time constant) and the aging fit survive: the
  EFC should not jump and the drift term should not go to zero.

*Measured, resets on the 58503A.*  On the bench 58503A's main board
(58503-60001 Rev C), running 3704, on 2026-11-21, a
BDM probe on J12 (item 13) reset the CPU or let the watchdog reset
it, then read RSR (`0xfffa07`), `warm_start` (`0x1039af`, set when
the start-up restores the preserved region; `firmware/structures.md`)
and the preserved region at `0x100000`; the receiver's own log was
read after each:

| Reset | RSR | `warm_start` | Receiver's log |
| ----- | --- | ------------ | -------------- |
| Power-up | `0x40`, POW | not read | `Power on` |
| External, from the probe | `0x80`, EXT | `0x00` | `Power on` |
| Software watchdog | `0x20`, SW | `0x01` | `Re-boot` |
| Halt asked for with background mode off | `0x10`, HLT | not read | `Re-boot`; `Exception: ... vector 2030` in the reset records |

- *Power-up and external.*  Cold, as the start-up's test of `RSR &
  0xc0` says (`firmware/restart.md`, "Restarting"): POW alone at a
  power-up, EXT alone at an external reset, and neither counts as
  warm.
- *Watchdog.*  The firmware was halted without freezing the watchdog
  (SIMCR `0x014a`, FRZSW clear; `58503a-bdm.md`, "Halting the running
  firmware") and
  the CPU reset itself about 8 s into the halt:
  FREEZE dropped between 00:17:48 and 00:17:49 UTC for a halt begun
  at 00:17:41 on 2026-11-21, matching SYPCR `0xcc` (`firmware/restart.md`, "The
  watchdog").  The log recorded `Re-boot` at that time and `GPS lock
  started` 74 s later.  `warm_start` read `0x01`, and the region's
  first four bytes `93 6c 00 01`: its checksum as sum and complement,
  and the flag word at `0x100002` 1.
- *Watchdog, entered in background mode.*  In a second run the probe
  held BKPT low, so that the CPU entered background mode at that
  reset before its first instruction: RSR `0x20` alone, no other bit;
  SIMCR `0x60cf`, SYPCR `0x80`, RPC `0x00000550`, the boot code's
  reset entry, and VBR 0.  Let run, the firmware left `warm_start`
  `0x01`, and RSR still read `0x20`.  RSR is not cumulative: SW alone
  after a watchdog reset that followed an external one ("RSR is
  updated when the MCU comes out of reset", MC68331UM D.3.4).
- *A halt with background mode off.*  A halt asked for while
  background mode is off, as when the CPU has come out of reset with
  BKPT high, after a power-up, is taken by the firmware as a
  breakpoint exception (MC68331UM 5.10.2.2.1: "If BDM is disabled, a
  breakpoint exception (vector $0C) is acknowledged").  On
  2026-11-20 the EEPROM's reset records (`0x400200`) gained three `Exception: ROOT, vector
  2030, PC = ...` entries dated 2026-11-20, at 22:30:50, 23:14:14 and
  23:29:58 by the receiver's clock: format/vector word `0x2030`, frame
  format 2, vector offset `0x030`, vector 12.  The receiver's log
  records each such restart as `Re-boot`.  The firmware crashes, and
  RSR after the restart read `0x10`, HLT alone, on 2026-11-21: a
  halt-monitor reset (MC68331UM D.3.4, 4.2.8), not the watchdog's.
- *State after the probe's reset* (step R2), read in a halt before the
  firmware ran: RSR `0x80`, `warm_start` 0, the region's first word
  `0xde21` (its checksum) and the flag word 1, `nv_settings_defaulted`
  (`0x102276`) 0 and `crash_message` (`0x100b2e`) empty.  The reset
  records at `0x400200` (32 of `0x5c` bytes) held `Log cleared`,
  dated 2007, and the `vector 2030` records above.

Not established: whether τ and the aging fit read back unchanged
after the warm start; the code restores them with the region.

*Changes:* confirms which reset sources keep the loop's state, and
whether `*TST?` is one of them.

## 8. The one-second reading versus the ten-second mean -- done

Measured 25 September 2026 on the bench 58503A: one hour of
`:DIAGnostic:PTIMe:TINTerval?` beside `:SYNChronization:TINTerval?`,
one pass a second through the daemon with raw commands enabled.  The
ten-second value is the mean of the ten one-second readings to
0.15 ns rms; MDEV of the means equals MDEV of the readings to 1 to
3 % at every tau; ADEV of the means is √10 low at every tau to 500 s.
The numbers are in `stability.md`.  Plain `:PTIMe:TINTerval?` is
the ten-second mean, by the image and by 187 polls.

## 9. The console, on a spare unit only -- done

The console has been used on the bench units to read their ROM and
EEPROM, and `halt` returns the port to SCPI (item 14).

## 10. A 58503A image -- done

`third_party/firmware/images/58503a-3633.bin`, assembled from willhb's flash dumps
(`NOTICE`), answered the first questions (`firmware/console.md`, "The 58503A
image"): the loop has the c·s term, `TCOefficient` is that c and its
setter writes it, the oscillator current is channel 3 with the same
exponential average, and `EFControl:ABSolute?` reports the DAC word
with the term in it.

The bench receiver's own flash, revision 3704-C, was read through its
pForth console (`firmware/console.md`, "Reading memory through it"): its loop
has the same term, on the same current renumbered as channel 6.

*Done:* the bench receiver applies the term.  On 2026-10-10, locked,
setting `:DIAGnostic:ROSCillator:TCOefficient` to 0 moved
`EFControl:ABSolute?` by +3726 at the next update, 3728 predicted from
the coefficient and the oven-current average read from its RAM, and
restoring −33.65 moved it back (`efc.md`, "The regression").

## 11. The two Z380x units that track weakly or not at all

*Open item:* why, as of 2026-09-27, the Z3801A (3542A01548) had
tracked no satellite since it came to the bench, and the Z3805A
(3625A01487) none since 2026-09-23, when it held six.  Both have the
same engine, a Motorola B1121P1114 with software 8.4
(`firmware/gps.md`, "The engines on the bench").  The Z3805A has since
tracked weakly: lock about 98% of nine hours on 2 to 4 satellites
(2026-09-28, below), 2.9 satellites on average in the 2026-10-03
comparison (below), and lock 88.3% of the 24 hours to 21:00 UTC on
2026-10-05, on about 2.7 satellites on average while locked.

The Z3801A's own log dates it: it cycled between GPS lock and
holdover from 2016-08-05 to its last lock on 2016-09-20, and every
power-on since is stamped 2016-09-24, the date its engine still holds.
It has tracked nothing since 2016, before the 2019 week rollover.

Checked on 2026-09-27:

- *The feed.*  Four receivers off the bench, on the same HP-designed
  distribution amplifier, track.  Both units are on DC-block ports,
  whose load resistor is what their antenna-current reading sees.
- *The Z3805A's internal RF cable.*  Checked by the operator.
- *The rails,* read in the pForth console with `adc_5v`, `adc_p15v`,
  `adc_m15v` and `adc_ant_curr`, and `hardware_bits` 0 in every
  snapshot of the six hours before:

  | | +5 V | +15 V | −15 V | Antenna current |
  | - | ---- | ----- | ----- | --------------- |
  | Z3801A | 4.94 | 14.95 | −15.21 | 30.39 |
  | Z3805A | 4.94 | 14.88 | −15.08 | 26.47 |

- *The engines' state,* from `print_stat` in the same sessions: date
  1/01/2007, no satellite visible or tracked, every assigned channel
  in mode 0, Code Search.  RX STATUS was 08 on the Z3801A and 09 on
  the Z3805A, whose bit 0 is Bad Almanac in the VP Oncore reference.
  The day before, the Z3801A's engine had read 02/10/2007, 2026-09-26
  less 1024 weeks.
- *An initial date and time.*  Both accepted
  `:GPS:INITial:DATE 2007,2,11` and `:GPS:INITial:TIME` at the same
  offset, 1024 weeks behind UTC, with no error (097-59551-02, 5-7 and
  5-8; volatile, and valid only before the first satellite is
  tracked).  Neither tracked a satellite in the 30 minutes after.
- *The feed, again.*  The HP 58517A eight-way amplifier then failed
  on and off for every receiver on it, whichever one powered it.  On
  an HP 58516A four-way with the Taoglas, a known-good receiver held
  a surveyed fix throughout while neither unit tracked a satellite in
  the 29 minutes after a power cycle.
- *`:SYSTem:PRESet`* on both, then an hour on the same four-way beside
  the same locked receiver: neither tracked a satellite.  Both came up
  surveying (`:GPS:POS:SURV:STAT?` `ONCE`) with a 10 degree mask and
  no PRNs ignored; the power-up survey setting read 1 on the Z3805A
  and 0 on the Z3801A.  `:SYSTem:PON` was refused by both.
- *What each engine expects to see.*  With the bench position held
  and the date and time given (1024 weeks behind UTC), on the same
  four-way as a known-good receiver, 2026-09-27 at about 21:25 UTC:
  the Z3805A predicted PRNs 3, 4, 6, 7, 9, 16, 26 and 27 within a
  degree or two of where the known-good receiver was tracking them, 42
  to 46 dB-Hz for the higher ones, and was attempting 3, 4, 7, 9, 16
  and 26, tracking none.  The Z3801A predicted 1, 8, 10, 11, 14, 18,
  22, 31 and 32, with the same elevations and azimuths its console's
  `print_vis` gave on 2026-09-26: its 2016 almanac, not the sky.  The
  Z3805A searches the right satellites in the right places and does
  not acquire them; the Z3801A searches the wrong ones.
- *`master_reset`, then 20 dB more gain* (a Raven LA-21-1575-100-T,
  under 3 dB noise figure) on the Z3805A: its engine held PRNs 9, 14
  and 22, which the known-good receiver had at 39 to 44 dB-Hz, for
  nearly five minutes without acquiring any.
- *Overnight, 2026-09-28, both after `master_reset`, a power cycle and
  the same 20 dB ahead of the four-way:* the Z3805A held lock about 98%
  of nine hours on 2 to 4 satellites; the Z3801A locked for part of an
  hour, then tracked nothing from 10:00 UTC on.

On 2026-10-03, over 24 hours on one splitter beside a 58503A and a
u-blox NEO-M8T, the Z3805A held no satellite the NEO-M8T read below
39 dB-Hz, with a 20 dB LNA ahead of it that the others lacked; the
58503A held 88% of those at 36 to 39 dB-Hz ([`bench-sky-2026-10-03.html`](https://charlieh0tel.github.io/smartclock/bench-sky-2026-10-03.html)).

*Next:* one of these engines in the 58503A (3710A01056), whose
firmware takes a six-channel engine (`firmware/gps.md`, "Six or eight
channels").  If it tracks there, the fault is in the Z380x unit; if
not, in the engine.  The 58503A's power supply has been replaced.

- [ ] TODO: fit a Z380x engine into the 58503A.

*Photos:* the Z3805A engine's antenna connector joints, on the side
away from the connector (`z3805a-gps-engine-antenna-input.jpg`,
1550,1650 to 2900,2800), carry brown and black residue around the
center pin's joint and its pad, and on the trace that leaves it.  The
Z3801A engine's same five joints show no black residue
(`z3801a-gps-engine-top-unshielded.jpg`, 550,1100 to 1050,1650), but
that engine tracks worse, so the comparison proves nothing.  Flux left
from a rework, or contamination;
the photo cannot say whether it loads the RF input.  Suggests cleaning
those joints and checking the center pin's resistance to ground before
the engine swap; settles nothing.

## 12. Field upgrades -- Z3801A reinstall verified

The flasher (now `smartclock-cli flash`) reinstalled the Z3801A's own
dump on 2026-09-28; PRIMARY boot and the recorded settings were
verified.  See [the flasher](firmware/restart.md#the-flasher) for the
procedure, checks and limits.  Other models and revision changes have
simulator coverage, not hardware validation.  Which flash part holds
which byte lane is measured on the bench Z3805A's board (3625A01487),
the 58503A's layout:
the lower bank is U14 (1M, the high byte) and U12 (1L), the upper
U13 (2M) and U11 (2L) (`firmware/restart.md`, "The chip selects").

An interrupted load that leaves invalid primary checksums enters the
protected installer at power-up.  Recovery after Ctrl-C mid-record is
untested, and no test is planned.  Recovery with valid checksums but
an unusable primary is item 13.

## 13. S1 and recovery from a checksum-valid unusable primary

*Open item:* what each of the eight positions on S1 controls, and
whether any forces INSTALL without a working primary interpreter.
On the 58503A each is a bit of the switch byte at `0x302000`, which
its 3704 firmware never reads ("Measured, S1 on the 58503A", below);
the Z3805A's and Z3801A's are not checked.  The Z3801A 3543 and Z3805A 3543B reset-to-primary paths contain no
switch test, and a running primary enters the installer only through
the SCPI task (`firmware/restart.md`, "Forced installer entry with an unusable
primary").  The pForth console's `execute` reaches that same exit,
verified on the Z3801A and Z3805A on 2026-09-28.  This does not exclude
a hardware effect on booting.  The hypotheses below model flash read
faults that preserve the installer while failing primary checks.

- [x] The byte at `0x302000` against each S1 position on the 58503A
  (58503-60001 Rev C), 2026-11-21: S1 is the byte, position n bit
  n − 1, ON 0 ("Measured, S1 on the 58503A", below).  The Oman
  installer reads that byte for its host-port settings
  (`firmware/restart.md`, "The switch byte at `0x302000`").  See
  hypothesis 4 below.
- [ ] TODO: the same on the Z3805A, from the pForth console
  (`3153920 c@ .`) or over J12 once its J12 is checked.
- [ ] TODO: on an unpowered board, map S1's connections to buffers,
  CPU pins, flash or programmable logic.  Record the assembly
  revision, physical switch numbering and which contacts close in the
  marked ON position.  On the 58503A which bit each position drives
  is measured (below); its wiring is not traced.
- Check whether any contact reaches the CPU's reset/debug signals or
  the flash's address/control signals.  Keep those possibilities
  separate from an ordinary input byte read by software.
- Locate BKPT/DSCLK, IFETCH/DSI and IPIPE/DSO.  MC68331UM section
  5.10.2 documents debug access independent of a running primary.
  Protected installer entry `0xa58` is a candidate destination after
  reset has initialized the memory interfaces; see `firmware/restart.md`,
  "Forced installer entry with an unusable primary".  On the 58503A
  they are on J12 (below); the Z3805A's and Z3801A's are not checked,
  and that recovery method has not been tested.

*Photos:* S1 is an 8-position DIP switch on the Z3805A and 58503A.  On the
Z3805A it is under the oven cable in the close-up and whole in
`z3805a-main-board.jpg` (2390,1960 to 2620,2120), too blurred to say
which way any position is set; on the 58503A it is a CTS part marked
ON at position 1's end (`58503a-interior.jpg`, 1170,1770 to
1350,2100), all eight actuators alike.  Its lines leave through vias.
A fitted right-angle pin header, J12, sits at the board edge beside
U33 (`z3805a-cpu-fpga-flash.jpg`, 3500,750 to 3850,1150), 2 x 5 at
0.100 in pitch and partly behind a bracket: the shape of the 10-pin
header the MC68331 manual recommends for BDM (MC68331UM 5.10.2.8, Figure
5-11).  The 58503A's J12 is that header (below); whether the
Z3805A's carries BKPT/DSCLK, IFETCH/DSI and IPIPE/DSO needs a
continuity check.  J9, a 2 x 5 receptacle near U24
(3250,1550 to 3500,1850), is the Oncore GPS receiver's connector.

- [x] J12 continuity on the 58503A (58503-60001 Rev C), 2026-11-20:
  the standard BDM header of Figure 5-11 ("Measured, J12 on the
  58503A", below).
- [ ] TODO: J12 continuity on the Z3805A, below.

*Procedure, J12 (power off; "Working on the open Z3805A board" above).*
MC68331UM 5.10.2.8, Figure 5-11, gives the recommended 10-pin, 2 × 5
BDM header:

| Header pin | Signal | U33 pin |
| ---------- | ------ | ------- |
| 1 | DS | 85 |
| 2 | BERR | 70 |
| 3 | GND | VSS |
| 4 | BKPT/DSCLK | 56 |
| 5 | GND | VSS |
| 6 | FREEZE | 58 |
| 7 | RESET | 68 |
| 8 | IFETCH/DSI | 55 |
| 9 | VDD | VDD |
| 10 | IPIPE/DSO | 54 |

1. Count J12's pins and rows: look behind the bracket with a mirror
   or a phone camera, and note whether it is 1 × 5 or 2 × 5 and any
   key, missing pin or pin-1 mark on the silkscreen.  Photograph it
   (`bench.md`, "Photos still wanted").  Number the pins by the
   silkscreen mark, else as on the 58503A (below): pin 2 the corner
   pin, nearest the two closest board edges, pin 1 inboard of it; say
   which.
2. Read every J12 pin to ground and to +5 V.  Record each value.  On
   the standard header two pins read 0 Ω to ground and one 0 Ω to
   +5 V.
3. Read every J12 pin to each of U33 pins 54, 55, 56, 58, 68, 70 and
   85.  A pin can reach more than one if two U33 pins share a
   pull-up; record all readings under 1 kΩ.
4. On the BDM lines that reach J12, read U33's pin to +5 V and to
   ground.  A pull-up here shows a line held inactive for a debugger
   to override; record its value.
5. If none of 54, 55 and 56 reaches J12, read J12's pins against the
   other candidates: U33 pins 52 and 53 (TXD, RXD), 43 to 49 (the
   QSPI), the XC3042's configuration pins (U32; the PC84 pin table in
   `third_party/xilinx/xc3000.pdf`), and the ±15 V rails.

Expected:

| Hypothesis | J12 reads |
| ---------- | --------- |
| The standard BDM header | the table above, pin for pin, 2 × 5 |
| BDM in another order or a subset (a 1 × 5 with GND, DSCLK, DSI, DSO and RESET, say) | 54, 55 and 56 each on one J12 pin, in some order; record the order |
| Not BDM | none of 54, 55, 56 on any pin; step 5 names what it is |

Record the table of J12 pin to U33 pin, ground and +5 V, with
resistances, under this item, and update J12's entry in
`board-atlas.json`.  If it is BDM, hypothesis 2's "board access"
becomes known and its recovery remains untested; using it needs a
BDM pod and the owner's say-so, powered, and is a separate step.

*Measured, J12 on the 58503A.*  On the bench 58503A's main board
(58503-60001 Rev C), on 2026-11-20, J12 is the standard header of
Figure 5-11, buzzed with the power off; the table is in
[`58503a-bdm.md`](58503a-bdm.md#j12).  Powered, a BDM probe on J12
reset the CPU into background mode and read the whole flash, which
matched the 3704 image.  So BDM access through J12 is established on
that board.  The Z3805A's and Z3801A's J12 are not checked.

*Measured, flash over J12 on the 58503A.*  On the same board, on
2026-11-21, the flash was erased and programmed over J12 with the
firmware stopped: a word programmed and a sector erased in a blank
region, then a sector of the image erased and programmed again.
After that the whole flash hashed to the `58503a-3704.bin` image, and
the primary booted and locked.  The command words and selects are in
[`58503a-bdm.md`](58503a-bdm.md#programming-the-flash).  So a unit can be reflashed over BDM,
without the installer or a working primary (hypothesis 2,
established).  The Z3805A and Z3801A are not checked.

*Measured, S1 on the 58503A.*  On the bench 58503A's main board
(58503-60001 Rev C), running 3704, on 2026-11-21 (step R1), a BDM
probe on J12 read the byte at `0x302000`, the CPU halted only for each read, while
S1's positions were changed with the power on.  With all eight
positions ON, by the switch's own marking, the byte read `0x00`,
twice, and CSBAR5 and CSOR5 read `0x3003` and `0x7b30`, the reset
code's (`firmware/restart.md`, "The chip selects").  Then one position
OFF at a time, each restored before the next; each value was steady
over two reads:

| Position OFF | `0x302000` reads |
| ------------ | ---------------- |
| 1 | `0x01` |
| 2 | `0x02` |
| 3 | `0x04` |
| 4 | `0x08` |
| 5 | `0x10` |
| 6 | `0x20` |
| 7 | `0x40` |
| 8 | `0x80` |

So on that board S1 is the switch byte: position n is bit n − 1,
which reads 0 ON and 1 OFF (hypothesis 4 holds).  Three flash long
words read the same at every position, as in the 3704 image:
`0x3fffc` `0x5e4a146a` and `0x7fffc` `0xbcae0c74`, the two banks'
stored lane sums, and `0x10000` `0x0010fffe`, the primary's first
vector.  So S1 does not gate the flash's reads (hypothesis 1 rejected
for that board).  The positions were changed while the firmware ran,
and the byte followed each at once.  S1 has no effect at reset
either, measured on the same unit on 2026-11-21 (step R12): with all
eight positions OFF as RESET rose, and again at a power-up into
background mode, the reset state's SIM registers (SIMCR `0x60cf`,
SYPCR `0x80`, CSPAR0 `0x3fff`, CSPAR1 `0x03ff`, CSBARBT `0x0007`,
CSORBT `0x7b70`), RPC `0x550`, the vectors and the whole flash read as
with all ON (`58503a-bdm.md`, "At a reset entry").  The byte shows
only at `0x302000`, which needs CS5 set (CSPAR0 `0x2bff`, CSBAR5
`0x3003`, CSOR5 `0x7b30`): `0xff` all OFF, `0x00` all ON.  The 3704 primary
and its USA installer never read the byte, so on that unit S1 has no
effect; what it would set under
3633's Oman installer is in `firmware/restart.md`, "The switch byte
at `0x302000`".  The Z3805A's and Z3801A's S1 are not checked.

*Changes:* a verified switch map and, if the board supports it, a
recovery procedure for a primary whose checksums pass but which cannot
accept `:SYSTem:LANGuage "INSTALL"`.

### Recovery hypotheses

*Speculative, by request: hypotheses to guide a bench investigation,
not findings.  Facts they rest on are in `firmware/README.md`.*

Research question: can a jumper or the eight-position S1 force recovery
when PRIMARY has valid checksums but cannot accept the command to enter
INSTALL?  The boards of interest are the Z3801A and Z3805A, with a
58503A available for comparison.  On the 58503A, S1 is the byte at
`0x302000` (hypothesis 4), measured on 2026-11-21 ("Measured, S1 on
the 58503A", above); no S1 position has been identified on the
Z3801A or Z3805A.

These are hypotheses, not instructions for changing switches or wiring.
The investigation used the firmware dumps and the MCU manual; no
receiver was accessed.  Results recorded on 2026-09-28.

### Candidate mechanisms

| Hypothesis | Mechanism | Current evidence |
| ---------- | --------- | ---------------- |
| 1. Alter primary flash reads | Address aliasing or select gating makes primary checksums fail while protected boot code remains readable. | Fits the reset code; modeled against both dumps below.  Rejected on the 58503A: no S1 position changes the flash's reads, and S1 has no effect at reset.  The Z3801A's and Z3805A's S1 wiring is unknown. |
| 2. Enable background debugging | A contact enables BDM through BKPT at reset; a debugger redirects execution to the protected installer. | MCU support and installer entry are established; BDM access through J12 is established on the 58503A, not checked on the Z3801A and Z3805A.  Recovery over BDM is established on the 58503A by erasing and programming the flash directly; redirecting execution to the installer is untested.  A switch alone does not select INSTALL. |
| 3. Select alternate boot storage | Bank selection changes the reset vectors or startup code presented to the CPU. | No alternate recovery image or selection circuit identified. |
| 4. S1 is the byte at `0x302000` | An 8-bit input in CS5's window that software reads. | Only the Oman installer reads it, to override host-port settings; no firmware on the bench units reads it.  Holds on the 58503A: position n is bit n − 1, ON 0.  Not checked on the Z3801A and Z3805A. |

The related 55300A manual assigns S1 B1 to "Preset All Serial Ports at
Powerup" and B2 to "Password Required" (097-55300-01, figures 3-14 and
3-15A; `third_party/hp/097-55300-01-iss-1.pdf`).  Those assignments are
not established for these boards.  The reset path and installer entry
the hypotheses rely on are in
[`firmware/restart.md`](firmware/restart.md#forced-installer-entry-with-an-unusable-primary).

### 1. Alter primary flash reads

#### What the firmware establishes

The Z3801A 3543 and Z3805A 3543B dumps have identical reset code from
`0x550` through `0x745`; all 502 bytes were disassembled.  The path has
no switch-byte test: four lane checksum comparisons decide whether to enter installer startup at `0x746` or jump to PRIMARY at
`0x744`.

Both configure two separate 256 KiB flash banks.  Addresses below are
CPU byte addresses, not individual flash-chip addresses.

| CPU range | Read select and setup | Write select and setup |
| --------- | --------------------- | ---------------------- |
| `0x00000`--`0x3ffff` | CSBOOT: CSBARBT = `0x0005`, CSORBT = `0x6870`, written at `0x578`/`0x580` | CS6: CSBAR6 = `0x0005`, CSOR6 = `0x7070`, written at `0x5e8`/`0x5f0` |
| `0x40000`--`0x7ffff` | CS1: CSBAR1 = `0x0405`, CSOR1 = `0x6870`, written at `0x598`/`0x5a0` | CS7: CSBAR7 = `0x0405`, CSOR7 = `0x7070`, written at `0x5f8`/`0x600` |

MC68331UM sections 4.8.1.2 and 4.8.1.3, tables 4-21 and 4-22, decode
these settings: 256 KiB blocks, both byte lanes, reads or writes only,
one internally generated wait state, supervisor and user spaces.
On the bench Z3805A's board (3625A01487), the 58503A's layout,
CSBOOT and CS6 are the /OE
and /WE of U14 and U12, and CS1 and CS7 those of U13 and U11, measured
on 2026-11-21 (`firmware/restart.md`, "The chip selects").

The low bank contains both the protected installer and part of PRIMARY:

- `0x00000`--`0x0ffff`: protected boot region.
- `0x10000`--`0x3ffff`: first part of PRIMARY, including its vectors.
- `0x40000`--`0x7ffff`: remainder of PRIMARY.

The installer copy records begin at `0xbbc` and end with the terminator
at `0xb328` in both dumps.  Every record's source bytes are below
`0x10000`.  The checksum-failure startup, copy routine and installer
source therefore remain readable if a fault leaves the whole protected
region unchanged.  That is a necessary condition, not successful
execution on faulty hardware.

#### Read-fault modeling

For each altered read view, the model sums even and odd bytes
separately, modulo 65536.  Data ends at `0x3fffb` and `0x7fffb`; each
bank's final four bytes contain the two interleaved stored sums.  The
model alters those stored-sum reads too, as actual address aliasing or
bank deselection would.  It does not modify either source dump.

| Modeled read behavior | Protected region unchanged? | Z3801A 3543 checks | Z3805A 3543B checks |
| --------------------- | --------------------------- | ----------------- | ------------------ |
| Normal reads | Yes | Pass | Pass |
| Upper bank returns `0xff` for every byte | Yes | Fail | Fail |
| Upper bank returns `0x00` for every byte | Yes | **Pass** | **Pass** |
| Upper bank aliases the lower bank | Yes | Fail | Fail |
| Flash reads with CPU address bit 16 cleared | Yes | Fail | Fail |
| Flash reads with CPU address bit 17 cleared | Yes | Fail | Fail |

The address-bit cases were checked for the even lane alone, odd lane
alone and both lanes; all six cases fail on each image while preserving
every protected byte.  For interleaved eight-bit chips with
conventional sequential wiring, CPU address bit 16 is chip address bit
15, and CPU bit 17 is chip bit 16; this needs a board trace.  The model
changes the address flash sees; it does not model grounding a driven
CPU address line.

For the all-`0xff` case, each upper lane sums 131070 data bytes to
`0xfe02`, while its stored sum reads `0xffff`: under that read value
the check always fails.  All-zero data and stored sums compare equal.  A floating bus is not guaranteed to read either value.

The MCU supplies the read acknowledgment internally for these settings.
So gating the flash output externally, with the MCU's chip-select
configuration intact, could complete bus cycles with wrong data rather
than produce a bus error.  That is an inference from the manual; board
loading and decode logic are unmeasured.

#### Implications for S1

The strongest specific versions of hypothesis 1 are:

1. A contact gates the upper bank's read enable, leaving the low bank
   alone.  It must produce checksum-breaking read values; deselection
   alone is not enough, because zero-filled reads pass.
2. A contact causes flash address bit 15 or 16 to read low through
   suitable isolation or selection logic.  The corresponding CPU
   address alias preserves the installer while failing the checks on
   both existing images, even when it affects only one byte lane.

Neither needs the CPU to read S1 as a byte; the firmware sees the
result only through its checksum comparisons.

Disabling the whole low bank would also hide the reset code and is
not this mechanism.  A write-protect switch alone would not change
read checksums or prevent the jump to PRIMARY.  A global data-bit fault
would also affect boot instructions; the model does not support it as
a clean recovery method.

Even if a read override gets INSTALL running in RAM, normal flash
access must be restored before programming and verifying PRIMARY.
Whether a switch can be restored while running, whether its state is
latched at reset, and whether it affects write addressing are
unresolved.  No live-switching procedure is established.

#### What would confirm or reject it

On an unpowered board, trace S1 to the flash address pins, read-enable
and chip-enable logic, and the CPU's CSBOOT/CS1/CS6/CS7 signals.
Record the assembly revision and switch numbering.  A connection to a
flash-side address selector or upper-bank read gate supports this
hypothesis; one only to unrelated GPIO or debug signals redirects the
investigation.

The model verifies checksum consequences for known images, not the
electrical circuit, an S1 assignment, an installer session, or recovery
of a real unit.  Those remain open.

On the 58503A it is rejected without a trace: S1 is the switch byte,
the flash read the same at every position, and S1 has no effect at
reset, measured on 2026-11-21 ("Measured, S1 on the 58503A", above).  The Z3801A and
Z3805A are not checked.

### 2. Enable background debugging

The MC68331 has an independent way to redirect execution: background
debug mode (BDM).  MC68331UM sections 5.10.2.1 and 5.10.2.2 describe
enabling it through BKPT at reset and entering it through a hardware
breakpoint.  Sections 5.10.2.5.2 and 5.10.2.6 describe changing the
return program counter (RPC) and resuming with GO.  After the reset
code has configured the memory interfaces, redirecting execution to the
protected installer entry at `0xa58` is a candidate recovery for a
checksum-valid primary that cannot accept commands.  This is an
inference from the CPU manual and firmware, not a tested procedure.
BDM access through J12 is now established on the 58503A: J12 is the
standard BDM header, and a BDM probe on it reset the CPU into
background mode and read the whole flash ("Measured, J12 on the
58503A", above).  A unit can be reflashed that way: on the 58503A,
on 2026-11-21, the flash was erased and programmed over J12 with the
firmware stopped, and the primary booted and locked after ("Measured,
flash over J12 on the 58503A", above).  So a checksum-valid primary
that cannot accept commands can be rewritten without the installer;
redirecting to `0xa58` is not needed, and stays untried.  The
Z3805A's and Z3801A's J12 are not checked.

### 4. S1 is the byte at `0x302000`

The facts are in `firmware/restart.md`, "The switch byte at `0x302000`": the
Oman installer (58503A 3633) reads that byte at every start and, when
bit 0 is clear, takes the host port's baud, framing and pacing from
bits 1 to 4.  That matches the 55300A's S1 B1, "Preset All Serial
Ports at Powerup", in kind.  If S1 drives this byte, it sets the
installer's line settings; it does not force INSTALL, and on the
bench units' Peru and USA installers it does nothing at all.

It can be tested without firmware that uses it.  From the pForth
console, `3153920 c@ .` reads the byte (`0x302000` is 3153920).  Read
it, change one S1 position with the unit powered down, and read it
again; a bit that follows the switch maps that position.  If no bit
changes for any position, the hypothesis is rejected for that board.
This needs `:SYSTem:LANGuage "PFORTH"` and `halt` to return to SCPI
(item 14), and has not been done from the console.  What else a read
of `0x302000` does on the Z3801A and Z3805A boards is unknown.

On the 58503A the hypothesis holds, measured on 2026-11-21 over J12
instead, with the power on ("Measured, S1 on the 58503A", above):
position n is bit n − 1, ON reads 0 and OFF 1, and with every
position ON the byte is `0x00`.  Position 1 is bit 0, the bit that
enables the Oman installer's override: the place of the 55300A's S1
B1, "Preset All Serial Ports at Powerup".  The bench unit runs 3704, whose primary and
installer never read the byte.

## 14. Leaving the console with `halt` -- done

*Question:* whether `halt` returns the port from the pForth console to
SCPI as the images say, and what each visit costs (`firmware/console.md`,
"Leaving it").

- With the daemon stopped, at the unit's own line settings, capture a
  transcript of: `*IDN?`, `:SYSTem:LANGuage?` and `:SYSTem:ERRor?`
  until empty; `:SYSTem:LANGuage "PFORTH"`; `mem_rep`; `halt`; then
  `*IDN?`, `:SYSTem:LANGuage?` (expect `"PRIMARY"`), `:SYSTem:ERRor?`
  and a few ordinary queries.
- Repeat once and compare the two `mem_rep` reports for the leak per
  visit.  No more than two visits per unit between power cycles.
- If the port stays silent or at the console prompt, leave it through
  the installer as `read-memory` does, or power cycle.

Done on 2026-10-04, two visits on each of the Z3805A and the 58503A:
`halt` returned to SCPI in PRIMARY each time with an empty error queue,
and each unit's second `mem_rep` matched its first, 18,790 and 16,248
bytes free (`firmware/console.md`, "Leaving it").

*Changes:* `read-memory` and its kin leave the console with `halt`
first on every image, keeping the installer route as the fallback, and
firmware with no known installer exit is no longer refused.

## 15. A receiver swapped under a running daemon -- done

*Question:* whether the slow tier's `*IDN?` check catches a cable
moved between two units on the same line settings (PLAN.md, "Rows
belong to a receiver, not to a file").

Done on 2026-10-05 with the installed daemons stopped and a throwaway
`smartclockd --device /dev/ttyUSB0 --baud 19200 --slow 10` logging to a
scratch file:

- *Z3805A to 58503A, slowly.*  Reads failed long enough to call the
  link dead; the daemon reopened and attached as the 58503A.  The
  Z3805A's rows end at 21:21:31 UTC under its serial, the 58503A's
  begin at 21:21:48 under its own.  The check took no part.
- *58503A to Z3805A, in a few seconds.*  No run of failures; the check
  logged `the receiver was swapped`, dropped the one queued command and
  reattached as the Z3805A.  Five rows from 21:22:51.5 to 21:22:54.5,
  with the Z3805A's EFC of 45.476 %, are filed under the 58503A: the
  window up to one slow pass that PLAN.md states.

## 16. What the Z380x engines do with `@@Ci` format 0 -- not planned

*Open item:* the Z3801A's and Z3805A's init scripts open with `@@Ci`,
switch I/O format, with format 0, which `VPCommands.pdf` does not
define (`firmware/gps.md`, "Requests").  The message has no binary
response, so the firmware cannot say what the engine makes of it.

- [ ] TODO: capture the engine's serial line through a Z380x init
  script, or send `@@Ci` with 0 to a bare VP Oncore, and see whether it
  stays in Motorola binary, answers, or changes format.

*Changes:* closes "What a Z380x engine does with `@@Ci` format 0".
Nothing in this project depends on it.  Not planned: tapping an engine's serial line is not worth it for
this.

## 17. The six LEDs on the 58503A's main board

*Open item:* the bench 58503A's main board (58503-60001 Rev C) carries
six LEDs, which the operator takes to be bicolor, red and green.
They are the DUART's OP2 to OP7, measured (below); what each shows
through the receiver's states is not watched.

- [ ] TODO: note each LED's color through power-up, lock, a manual
  holdover (`:SYNChronization:HOLDover:INITiate`), recovery, an alarm,
  and the installer and pForth debug console.
One is a heartbeat (the owner, 2026-10-20): the firmware flips DUART
OP2 about every 1.1 s.  The firmware reads as if the six are the
DUART's OP2 to OP7: heartbeat, installer running, and the CPU, RAM,
DUART and later self-test failures (`firmware/outputs.md`, "The rest
of the bank").

- [x] What drives them, on the bench 58503A, 2026-11-21: the DUART's
  output port, OP2 to OP7 from the middle of the board outward to its
  edge, OP2 the green heartbeat (below).

*Measured on the bench 58503A* (58503-60001 Rev C, 3704), on
2026-11-21: the six LEDs are the DUART's output port bits OP2 to
OP7 in order from the middle of the board outward: OP2, the
heartbeat and green, is the LED nearest the middle, and OP7 the one
nearest the board edge (step W1).  OP3 to OP7 are red.  A pin driven
high, by a write to ROPBC (`0x20001f`), lit its LED, and driven low,
by SOPBC (`0x20001d`), put it out: the polarity `firmware/outputs.md`
infers.  Both addresses were only written: a read starts or stops the
DUART's counter ("Register reads through the console").

*Photos:* the Z3805A and Z3801A carry the same row of six
surface-mount LEDs at the board's rear edge, beside the RAM at U8 and
U9 (`z3805a-main-board.jpg`, 100,3300 to 700,3750;
`z3801a-main-board.jpg`, 3150,2700 to 3700,3072), with U1, an SO-14,
beside them; the Z3801A's U1 is a Motorola ACT-family part whose
number is not legible, the Z3805A's not legible at all.  The 58503A's
row is the same (`58503a-interior.jpg`, 2100,3800 to 2600,4080).  An
unpowered photo cannot show a color, and the LEDs' lines leave
through vias, so nothing here is settled.

*Changes:* what can be read off an open board without a serial link.

## 18. Whether loading 10 MHz OUT B disturbs OUT A

*Open item:* both 58503A 10 MHz stages take their signal from the
oscillator through the same network (`58503a-second-10mhz.md`), so
loading OUT B (J15) may move OUT A (J17), the receiver's reference
output.

- [ ] TODO: watch J17's amplitude and phase against a steady
  reference, with the scope's statistics on, while J15 is open,
  shorted and terminated in 50 Ω.  OUT B's stage has the 28.1 Ω pair
  in series ahead of the jack, which limits the current into a short.

*Changes:* whether OUT B can be used without disturbing OUT A.

## 19. The 58503A's second 1 PPS (J4)

*Answer:* the 58503A's J4 (silkscreen OUT A) gives a second 1 PPS
with the Z3805A's FPGA design loaded in place of its own, **measured**
on the bench 58503A on 2026-12-11 (below; `58503a-second-1pps.md`).
With its own design J4 carries a buffered copy of the alarm, not a
1 PPS: PF5 (the alarm output, low while the alarm
is on; `firmware/58503a-3704.md`, "The alarm outputs") to U32 pin 17,
to U32 pin 14, through U17 and 100 Ω (R32) to J4.  The copy from pin
17 to pin 14 is the FPGA design's, **read** from its netlist (below);
pin 14 itself was not probed.  The path from PF5 to J4 is **measured**
end to end on the 58503A (below, 2026-11-30), so the board's path and
output stage are intact there.  A second 1 PPS on J4 takes an FPGA
design that drives pin 14 with a pulse: the Z3805A's drives it with
the 1 PPS, the 58503B's with a pulse on alternate seconds
(`firmware/fpga-comparison.md`, "Outputs").  P84, the design's
inverted copy of P17, is not traced on the board.

With the Z3805A's FPGA design loaded the 58503A's J4 gives the 1 PPS.
The image measured is the 58503A's own 3704 with its first bitstream
replaced by the Z3805A's and its boot checksum redone, written with
`smartclock-cli flash --experimental --write`.  The repository's
image, `58503a-6650.bin` (`58503a-second-1pps.md`, "The image"), is
that image with its revision string made 6650, so that a unit running
it does not answer as stock 3704; it has not been written to a unit.  The hybrid images built in October 2026 carried the Z3815A's and
the 58503B's designs, not the Z3805A's, and what was seen at the jack
then was not recorded.

*Read from the netlist,* `crates/smartclock-emu/src/board/fpga/58503a-z3801a.netlist`,
the one design the 58503A and the Z3801A load: P14 (PAD95) is an
output, not registered, not inverted and never 3-stated, whose source
is P17's input (`PAD91.I`).  P17 (PAD91) is an input that feeds P14
and P84 only, P84 inverted.  The 1 PPS, EI.Y, goes out registered on
P83 and P78.  In the Z3805A's design (`z3805a.netlist`) P14 is instead
a registered copy of EI.Y, and P45 a third (`firmware/outputs.md`,
"The FPGA bitstreams").

- [x] Follow J4's center pin back to its buffer: U17, from U32 pin 14,
  on the Z3805A (below); the path carries PF5's level on the 58503A,
  measured 2026-11-30, so U17's DIR and /OE pass it there.
- [x] Pin 45 to J4's buffer: U17's A inputs are all on pin 14 on the
  Z3805A (below), and the 58503A's design leaves pin 45 unused.
- [ ] TODO: recount the U33 pin U32 pin 17 reaches on the Z3805A: 72
  (PF6) counted, PF5 (73) by the powered test (below).
- [ ] TODO: probe U32 pin 14 directly, on both boards.
- [ ] TODO: trace where U32 pin 84 goes.
- [x] Build a 58503A image with the 1 PPS on pin 14, try it, and
  record the jack, the load and whether the design configured: on
  2026-12-11, 3704 with the Z3805A's design, on the bench 58503A.  J4
  into 50 Ω gives the 1 PPS, beside J5's (below); that the design
  configured is **inferred** from it, since the 58503A's own design
  puts a steady level on J4.
- [x] Whether it came up with no alarm: alarm clear, no hardware
  faults and locked, read through the daemon on 2026-12-11 (below).
- [x] Whether the time interval counter gives readings the loop locks
  on under the 58503A's firmware: locked, the 1 PPS time interval
  reading -0.9 ns, 2026-12-11 (below).
- [ ] TODO: photograph the 58503A's back side under J4 and J5
  (`bench.md`, "Photos still wanted"; the Z3805A's was photographed on
  2026-10-30, `board-atlas.html`).
- [ ] TODO: whether the 58503A's board matches the Z3805A's round U17
  and U18, copper and fitted parts.  The owner takes the copper as the
  same and the fitted parts as not identical; every resistor pack on
  the 58503A's back side is seen fitted, R32 among them.

*Photos:* U17 and U18 are both marked TI 66CK05K ABT245A
(`z3805a-pps-transceivers.jpg`; `z3805a-board-right.jpg`, 1350,2300
to 2400,3350); U24 is a third of the same lot; U19, U20 and U38 are
TI 66AL5CT ACT11245.  Data sheets: TI SN74ABT245
(`third_party/ti/sn74abt245b.pdf`, which covers the SN74ABT245B, the
same pinout and function as these SN74ABT245As: DIR pin 1, /OE pin
19) and TI 74ACT11245 (not in `third_party/`).  On the Z3805A J4's and J5's center pins
are under the cable lugs, and the lines from U17 and U18 toward them
leave through vias at the transceivers' pins: not followable.  The
58503A's U17 and U18 are fitted, their markings under a cable
(`58503a-gps-engine.jpg`, 1550,3450 to 2000,4080), so no transceiver
is missing on the component side.  The 58503A's back side remains
unphotographed; its resistor packs are all seen fitted.

*Measured on the bench Z3805A, 3625A01487* (Z3805-68001), power off,
with a meter, on 2026-10-30, 2026-11-21 and again 2026-11-30.  U32 pin
14 reaches all eight of U17's A inputs, pins 2 to 9, and U32 pin 83
all eight of U18's.  U17's B side reaches J4 through R32, and U18's J5
through R33, each a Vishay Dale SOMC1603-101G, eight isolated 100 Ω
resistors.  DIR, pin 1, goes to R52 pins 7 and 8, a bussed 10 kΩ pack
whose common, pin 16, is on VCC (U17 pin 1 10.04 kΩ to VCC on
2026-11-21), so both transfer A to B; U17's and U18's DIR pins are not
tied to each other.  /OE, pin 19, is one net for both, pulled down to
ground, so the outputs are enabled: 1 kΩ read on 2026-10-30, 10 kΩ on
2026-11-21.  It runs on toward U33 but is on no pin of U32 or U33, and
no other IC is found on it.  U17 pin 18 and U18 pin 18 are not tied.
U32 pin 17's trace runs on the back of the board to U33, where the
owner counted pin 72 (PF6); it has no 0 Ω path to U19, U20, U38, U3,
or U32 pin 78 or 45.  The powered test below makes it PF5, U33 pin 73,
one pin over: the count and the test are not reconciled, and a recount
is pending.  The nets are tabled in `board-atlas.html`.

*Measured on the bench 58503A, 3710A01056, 3704-C,* powered,
2026-11-30, smartclockd stopped, through the pForth console:
`:SYSTem:LANGuage "PFORTH"`, `hex`, byte reads `fffa19 c@ u.` and byte
stores `<value> fffa19 c!` to PORTF0, restored each time, `decimal`,
`halt`.  PORTF0 read `0xff` before and after every run, and the unit
answered "PRIMARY" after each.

| Jack | Cable | Read |
| ---- | ----- | ---- |
| J4, OUT A | none | a steady 3.9 V into 1 MΩ, a 74ABT245's High level |
| J5, OUT B | the rear 1 PPS | the 1 PPS; drives 50 Ω |
| J6, "OC" beside it | the rear Alarm | 5 V into 1 MΩ with no alarm, low into a heavy load (item 25) |

| PORTF0 written | Held | J4 |
| -------------- | ---- | -- |
| `0xbf`, PF6 low | 3 s, 20 s, 30 s | did not move |
| `0xdf`, PF5 low | 30 s | fell to 0.148 V, back to 3.9 V when PF5 was restored; J6 followed |

*Measured on the bench 58503A, 3710A01056,* running 3704 with the
Z3805A's FPGA design, the image before its revision string was
changed, SHA-256
`a9017c7a98ad68f3344f665d9a738bf056a99802f0434371f08eca612608294b`
(`58503a-second-1pps.md`), on 2026-12-11, on a
Keysight MSO-X 4054A, each channel into 50 Ω at 1 V per division,
triggered on a reference clock set 1 µs ahead of the second.  J5 was
read at the rear 1 PPS BNC through its internal cable, and J4 from its
SMB through a cable of about that length; the coax from each to the
scope was of about the same length.  The rise times and edges are the
scope's measurements; the levels are read off the graticule.

| Jack | Cable | Scope channel | Rise time | Rising edge after the reference clock's second | Level |
| ---- | ----- | ------------- | --------- | ---------------------------------------------- | ----- |
| J4, OUT A | to the scope | 4 | 18.182 ns | 38.7 ns | about 2.6 V |
| J5, OUT B | the rear 1 PPS | 2 | 20.698 ns | 39.8 ns | about 2.6 V |

Both edges are against the one reference clock, with the 1 µs it is
set ahead taken off: the scope read 1.0387 µs and 1.0398 µs after the
reference's edge.

J4's rising edge led J5's by 1.157 ns (the scope's Delay from channel
2's rising edge to channel 4's, −1.157 ns).

*Read from the bench 58503A, 3710A01056,* running the same image,
through its running daemon with `smartclock-cli --serial 3710A01056
diagnose` (read-only), at 2026-12-11T05:58:04Z:

| Reading | Value |
| ------- | ----- |
| Identity | HEWLETT-PACKARD,58503A,3710A01056,3704-C |
| Lock | locked; position hold, reference valid |
| Alarm | clear; hardware: no faults (register 0) |
| TFOM, FFOM | 3, 1 |
| 1 PPS time interval | -0.9 ns |
| Power-up flags | first satellite tracked, oven warm, date and time valid |
| Holdover | not in holdover |
| Log | 166 entries |

So the unit came up with no alarm and no hardware fault, locked, and
the time interval counter gave readings the loop locks on.

*Changes:* the FPGA design an image needs to give the 58503A a second
1 PPS on J4: one that drives pin 14 with it, as the Z3805A's does,
measured.

## 20. Where the Z3805A's lamp latch goes

*Open item:* the firmware drives five front-panel lamps through the
latch at `0x300000` (in chip select 5's window; `firmware/restart.md`,
"The chip selects"): bit 0 Enabled, 1 Active, 2 Alarm,
4 GPS Lock, 5 Holdover, written whole by `leds_update` (`0x464de`)
about once a second (`firmware/outputs.md`, "The Z3805A's lamps").
Bits 3, 6 and 7 drive nothing the firmware names; the 58503A uses 6
and 7 to select its front-panel device.  The table is the firmware's
and the Z3801A manual's (097-z3801-01, 1-2 and 2-9), not a board's.
The board's own bank, the DUART's OP2 to OP7, is item 17's and
`firmware/outputs.md`'s "The rest of the bank".

- [ ] TODO: on a Z3805A board, find the latch (the part CS5, decoded
  for `0x300000`, strobes) and follow its outputs: which pins reach
  lamps or a connector, and where bits 3, 6 and 7 go.
- [ ] TODO: watch the lamps through power-up (`lamp_test` lights all,
  then each bit in turn, `0x133` ticks apiece), lock, a manual
  holdover (`:SYNChronization:HOLDover:INITiate`) and an alarm, and
  set `:LED:ENABled` and `:LED:ACTive` both ways, to tie each bit to a
  lamp.
- [ ] TODO: note whether the Z3805A fits all six lamps of the
  Z3801A's panel, or a header for them, and what Power is wired to.
- [ ] TODO: note whether the latch has a reset or clear input tied to
  the board's reset, or keeps its outputs through a reset.  The
  emulator keeps them through a watchdog reset, assuming it has none.

*Photos:* no part on the Z3805A's component side can be tied to chip
select 5 by its traces.  The board's lamps are on a separate narrow
board at the front of the chassis, reached by a ribbon cable from a
header at the upper right of the main board (`z3805a-interior.jpg`,
2500,1050 to 4080,2450); that board's back shows a column of two-pad
joints, as for lamps, its parts facing away, and its lamps were not
counted.  At about the same place is J13, between the 10 MHz B jack
and U44 on all three boards: a 4-pin, 0.100 in pitch, right-angle
connector fitted, the same part, on the Z3805A and the 58503A, and
bare on the Z3801A (owner, 2026-11-09).  Beside it is U44, on the
Z3801A a Philips 74ABT574AD (`z3801a-main-board.jpg`, 1600,0 to
2200,500): an octal D flip-flop with 3-state outputs, its outputs enabled by
/OE, and no clear or reset input (`third_party/philips/
74ABT574A.pdf`, Table 2; the AD is the 74ABT574A in SO-20).  Its
feature list does claim a power-on reset, so it may come up cleared
from a supply cycle, but no pin clears it afterward.  An 8-bit register the firmware writes whole, beside the
front-panel header, is what the lamp latch looks like, so U44
is the candidate.  On the Z3805A that corner is out of focus in every in-chassis
photo (`z3805a-main-board-2026-09-27.jpg`, 2350,2250 to 3150,3072):
neither U44's designator nor its marking was read there.  On the
2026-10-30 photo of the board out of the chassis (`board-atlas.html`)
U44 reads 74ABT574, beside J13, as on the Z3801A; the 2026-11-09
close-up (`z3805a-analog-top.jpg`) reads it in full, Philips
74ABT574AD FV19713 9605.  If U44 is
the latch, the part itself keeps its outputs through a reset,
unless its /OE is tied to the reset line, as the emulator assumes it
is not.  Suggests; the bench still has to tie CS5's decode to U44's
clock and follow its outputs.

*Which select.*  Settled from the image (`firmware/restart.md`, "The
chip selects"): the boot and primary reset code (`0x5d8`/`0x5e0`,
`0x14542`/`0x1454a`) make CS5 (U33 pin 120) 64 KiB at `0x300000`, an
8-bit port with 12 wait states, holding the latch, the switch byte at
`0x302000`, the FPGA at `0x304000` and the EFC strobe at `0x306000`,
8 KiB apart; chip select 1 is the upper flash bank's read select
(`0x598`/`0x5a0`).  "Chip select 1" for the latch was the Z3816A's
map, where CSBAR1 is `0x3000`.  So the latch's strobe is CS5 decoded
on ADDR13 and ADDR14 (and perhaps ADDR15, which no access sets),
`0x300000` being the window's first 8 KiB; the procedure finds the
decoder, which the image cannot.

*Procedure (power off; "Working on the open Z3805A board" above).*

1. *Find the latch.*  Read U44's marking on the Z3805A, beside S1,
   with a loupe and raking light (`bench.md`, "Photos still wanted").
   If it is a '574, use its pinout above.  If it is a '273, pin 1 is
   /MR, a clear; if a '374 or '573, take its pinout from its data sheet
   before going on.  If U44 is not a register, look for an SO-20 or
   DIP-20 near the ribbon header and read each against step 3.
2. *Its outputs.*  Find the ribbon header's designator.  Read U44's Q0
   to Q7 (pins 19 down to 12 on a '574) to every header pin; a path
   through a resistor or a driver transistor reads as one: note it.
   Then, with the ribbon unplugged only if the owner agrees, put the
   meter's diode test across each lamp-board header pin and its ground
   pin, both ways round: an LED lights faintly, which names the lamp
   without power.  Count the lamps fitted and note which header pin
   reaches none.  Power, if it is a lamp, should go to +5 V or a
   supply pin, not to the latch.
3. *Its strobe.*  Read CP (pin 11) to each of the four 74AC138s' eight
   outputs (pins 7, 9 to 15) and to U33 pin 120.  On the '138 it
   reaches, read A0 to A2 (pins 1 to 3) and the enables (4 to 6) to
   U33 pins 35, 36, 37, 120 and 79.  If CP reaches no '138, read it
   to U32's pins (the FPGA) and record which.
4. *Its data.*  Read D0 to D7 (pins 2 to 9) to U33's DATA8 to DATA15
   (pins 100, 99, 98, 97, 94, 93, 92, 91).  If they read open, the bus
   is buffered: find the ACT11245 or ABT245A (U19, U20, U24 or U38)
   whose B side the D pins reach, and read its A side to U33.  Record
   the bit order: firmware bit n is DATA(n + 8).
5. *Its enable and any clear.*  Read /OE (pin 1), and /MR if the part
   has one, to ground, to +5 V, to U28 pins 6 (RESET) and 5
   (/RESET), and to U33 pin 68 (RESET).

Expected:

| Hypothesis | Reads |
| ---------- | ----- |
| U44 is the latch, strobed by chip select 5 at `0x300000` | CP on a '138 output: /Y0 if its A0 and A1 are ADDR13 and ADDR14 and A2 is a constant or ADDR15; an enable on pin 120; perhaps R/W on another enable |
| The latch keeps its outputs through a reset (the emulator) | /OE 0 Ω to ground, and no /MR |
| A reset blanks the lamps | /OE to U28 pin 6 or to a line that follows it; the latch keeps its data, the lamps go dark during reset and come back at the next write |
| A reset clears the latch | a '273 with /MR on U28 pin 5 or U33 pin 68 |
| Bits 3, 6 and 7 are free | Q3, Q6 and Q7 reach no header pin, or header pins no lamp is on |

Recording: the latch's part, its CP, /OE and any clear with what each
reads to, a table of bit (D pin, DATA line) to Q pin to header pin to
lamp, and the lamps fitted, and the '138 and its A and enable lines
in `firmware/restart.md`, "The chip selects".

*Power needed:* only to watch a reset's effect on the lamps, which
the unpowered reads predict.  It is item 7's external reset: ask
first, since it restarts the receiver, and pulse U28's /RESIN (pin 2)
to ground through a push button, not a probe tip.  Lamp-to-bit by
watching `lamp_test` at power-up needs only the lid off and a power
cycle, and the owner's agreement to the cycle.

*Changes:* whether the firmware's lamp table is the board's, and
whether bits 3, 6 and 7 are free.

## 21. The DUART's interrupt line

*Open item:* the reset code makes chip select 10 the interrupt
acknowledge for level 2 with external DSACK (CSBAR10 `0xfff8`, CSOR10
`0x2bc4`, `0x628`/`0x630`; `firmware/restart.md`, "The chip
selects"), and the DUART answers with the vector its IVR holds, so its
interrupt should be level 2.  Nothing in the firmware shows the wire.
On the bench 58503A /IRQ2 follows the DUART's interrupt output,
measured (below).

- [x] /IRQ2 against the DUART's interrupt output, powered, on the
  bench 58503A, 2026-11-21: it follows it (below).
- [ ] TODO: with power off, check continuity from the 68681's /INTR to
  the MC68331's /IRQ2, and from chip select 10's pin to the 68681's
  /IACK.

*Measured on the bench 58503A* (58503-60001 Rev C, 3704), on
2026-11-21 (step W7): the MC68331's /IRQ2 follows the DUART's
interrupt output, so the DUART's interrupt is level 2, as CS10's
acknowledge says.  In a halt PF2, /IRQ2's pin, was made a discrete
input for the read (DDRF `0xf3`, then PFPAR `0x00`; restored with
PFPAR `0x04`, then DDRF `0xf7`, so that the pin was never driven):
it read 1 while the DUART's ISR AND IMR was `0x00` and 0 while it was
`0x02`.
Whether another source shares the line, and whether U29 is between
them, is not settled.

*Photos:* not followable.  U3, the SCC68692C1A44, is at the board's
bottom edge (`z3805a-cpu-fpga-flash.jpg`, 1950,2800 to 2550,3072) and
U33, the MC68331, at the upper right (2100,500 to 3000,1500), with the
FPGA, the logic and the flash sockets between them; the lines from
U3's pins drop into vias within a few millimeters, and the visible
layer carries no line from one part to the other.  /INTR, the 68681's
IRQ, is an active-low open-drain output (MC68681.pdf, 2.10; INTRN in
`third_party/philips/SCC68692.pdf`, pin descriptions), so it
could share
/IRQ2 with other sources; U29, a DM74ALS09 quad AND with open-collector
outputs beside U33 (3250,1050 to 3550,1350), is the kind of part that
would merge such lines, but nothing ties it to /IRQ2.  Still needs the
continuity check.

*Procedure (power off; "Working on the open Z3805A board" above).*
U3's PLCC pin numbers are the SCC68692 data sheet's (that section's
table); confirm GND 22 and VCC 44 on the board first, and if they do
not read 0 Ω to ground and +5 V, the pin count is off: stop and
recount from pin 1.

1. Read U3 pin 24 (/INTR) to U33 pin 76 (PF2/IRQ2).
2. Read U3 pin 24 to U33 pins 71 to 75 and 77, the other levels.
3. Read U33 pin 76 to +5 V and to ground: an open-drain request needs
   a pull-up, so expect a resistor to +5 V; record its value, and find
   it on the board if it can be seen.
4. Read U33 pin 76 to each of U29's outputs (pins 3, 6, 8, 11).  If
   one reads 0 Ω, read that gate's two inputs to U3 pin 24 and record
   where the other input goes (U32, U3's OP pins, a connector).
5. Read U3 pin 41 (/IACK) to U33 pin 125 (CS10), U3 pin 39 (/CS) to
   U33 pin 123 (CS8), and U3 pin 10 (/DTACK) to U33's PE1/DSACK1 pin
   (its number from MC68331UM Figure 3-2) and to pin 89 (PE0/DSACK0),
   the firmware's external acknowledge for both selects.  The primary's
   PEPAR assigns DSACK1 only and leaves PE0 a port pin (board files,
   `boards/z3805a.toml`), so DSACK1 is the one expected.

The new CPU core's board files rely on level 2 for every model's
serial chip, so this check is wanted before they do.

*Register reads* ("Register reads through the console" above;
`read-registers`, on the running unit).  They settle the
vector, not the level: the IVR reads back `0x43`, vector 67, on both
emulated boards, and the bench should agree.  The level is CS10's IPL
2 and PF2's IRQ2 assignment (PFPAR `0x04`), both "S" registers the
user-mode console cannot read, and the image's in any case; a
register cannot show which pin a wire reaches, so steps 1 and 5 stay.
CS8's and CS10's DSACK fields are 1111, external; every other
select's is internal.  DSACK1 follows from PEPAR `0x32` and a working
DUART; PE0's level, in the table, says only whether that pin is
pulled up.  PF2 reads its latch, not /IRQ2 (MC68331UM 4.9.3).

Expected:

| Hypothesis | Reads |
| ---------- | ----- |
| Level 2, alone | pin 24 to pin 76 under 1 Ω; a pull-up on pin 76; no U29 output on it |
| Level 2, shared through U29 | pin 24 on a U29 input, that gate's output on pin 76; the other input names the second source |
| Level 2, wired-OR without a gate | pin 24 to pin 76 direct, and a U29 output or another part's pin on the same net |
| Another level | pin 24 on one of 71 to 75 or 77: the harness and the CS10 decode disagree with the board; record it and stop |
| Not followed | pin 24 open to every IRQ pin: a buffer between them; look for it on the back side (`bench.md`, "Photos still wanted") |

Steps 1 and 5 together are what this item asks; steps 3 and 4 say
what else the line carries.  Record the readings as a table under this
item, the pull-up's value and the shared source, if any.

*Changes:* whether the harness's level-2 DUART interrupt is the
board's.

## 22. Which EEPROM the Z3805A carries -- done

*Open item:* the 8 KiB EEPROM on chip select 9 (`0x400000`;
`firmware/restart.md`, "The chip selects") holds the records and
the log.  The firmware writes it a byte (`eeprom_write_byte`,
`0x31128`) or up to a 64-byte page at a time, the page loaded with
interrupts masked (`eeprom_write_page`, `0x3119e`), and polls the last
byte it wrote until it reads back (`eeprom.c`), the data polling of a
parallel EEPROM such as an X28C64 or AT28C64.  The
harness models that write cycle generically, the polled byte reading
its complement until the write is done, because the part is not
identified (the AT28C64B in `bench.md` is on the Oncore engine).  Now
identified, below.

- [x] Read from photos, 2026-10-23: U4, an Atmel AT28C64B-20JC date
  code 9625, 8 K x 8, 200 ns, in a 32-lead PLCC soldered to the board,
  not socketed (`z3805a-board-right.jpg`, 2700,300 to 3072,700;
  `z3805a-cpu-fpga-flash.jpg`, 2550,2850 to 3100,3072;
  `z3805a-main-board.jpg`, 380,2650 to 680,2950).  The 58503A's U4 is
  an AT28C64B too (`58503a-interior.jpg`, 700,3550 to 2600,4080), and
  the Z3801A's an Atmel part (`z3801a-main-board.jpg`, 2700,2650 to
  3050,3000).  It is the board's only parallel EEPROM, so chip select
  9's by elimination; the select line was not traced.

The part's data sheet (`third_party/microchip/AT28C64B.pdf`,
Microchip DS20006432B, sections 6.2 to 6.5 and Table 6-4) gives byte
or 1- to 64-byte page writes, a page being the 64 bytes that share
A6 to A12; each byte of a page must follow the last within 150 µs
(tBLC), or the part stops taking bytes and starts the write; a write
cycle (tWC) of at most 10 ms; and two ways to see its end: DATA
polling, where a read of the last byte written returns the complement
of its bit 7 until the write is done, and toggle bit, bit 6
alternating on each read.  The data sheet names bits 7 and 6 only;
the harness complements the whole byte, which the firmware's
whole-byte compare ends on the same way.  The firmware's page writes
keep within a page and mask interrupts while loading it, as tBLC
requires.  The part also has software data protection, shipped
disabled; its command addresses, `0x1555` and `0x0aaa` in the part
(`0x401555`, `0x400aaa`), appear nowhere in the Z3805A 3543B
decompiled C, so the firmware is taken not to use it.

*Changes:* the harness's and the emulator's EEPROM model can follow
the part's data sheet: its write time, page mode, toggle or data
polling.

## 23. The hex DAC's supply

*Open item:* the voltage on U37's VDD, and so whether the firmware's
clock to it is in the part's specification.  The rail is U40's
output: U37-20 is on U40-1, U40 a 78L12 fed 12 V from the power
supply, and U37-9 (VSS) on ground, *measured on the bench Z3805A*
with the power off, 2026-11-29 and 2026-11-30 (item 28).  Its voltage is not
measured; a 78L12 fed 12 V has no headroom.  U37 is the
MC144110DW hex 6-bit DAC (`firmware/ovens.md`, "What `hdac` is not"),
QSPI device 2, which `qspi_queue_setup` sends with SPCR0's divider 70
in SPI mode 2 (`firmware/structures.md`, "The QSPI's devices"): SCK
is 16.777 MHz over 140, 119.8 kHz, high and low 70 clocks each, so
CLK is low 4.17 µs a bit.  The data sheet (`third_party/motorola/
MC144110.pdf`, Rev. 2, Table 3, Switching Characteristics) gives the
least negative CLK pulse width, twL, as 5 µs at VDD 5 V, 3.5 µs at
10 V and 2 µs at 15 V, and the same 5, 3.5 and 2 µs for the ENB setup
and hold and the Din hold.  So at 5 V the firmware's low time is
0.83 µs short, and from the 10 V point up it is in range; between 5
and 10 V the table gives nothing.  The part runs from 4.5 to 15 V
(page 1), VDD scaling its outputs (4.3).

- [x] With power off, the rail U37 pin 20 is on: U40's output (above).
- [ ] TODO: with power on, read its voltage and the CLK low time.

*Photos:* U37 is at the upper middle of the CPU board
(`board-atlas.html`, its ring; `z3805a-cpu-fpga-flash.jpg`), its
pin 20 trace not followable from the component side.

*Procedure, unpowered ("Working on the open Z3805A board" above).*
Confirm the pin count first: pin 9 (VSS) reads 0 Ω to ground; if it
does not, recount from pin 1.

Steps 1 to 3, the rail pin 20 is on, are done: U40's output (above).

4. Read pin 12 (CLK), pin 8 (ENB) and pin 1 (Din) to ground and to
   +5 V, for the series parts or pull-ups between them and the QSPI's
   SCK, select and MOSI.  Tried so far: item 28's TODO list.

*Procedure, powered (needs the board running; ask first).*  The
daemon may run.  Ground the probe's clip at the J4 or J5 shell; probe
one pin at a time with a sharpened tip on the lead's toe, never
across two leads (1.27 mm pitch).

5. DC volts, U37 pin 20 to ground.
6. A scope on pin 12, triggered on its falling edge, during the
   interpolator's calibration after power-up (`ovens.md`) or an
   `hdac_write` from the console (a spare unit only, item 9): the low
   time, the high time and the edge times, and pin 8's level around
   the burst.

Expected:

| Hypothesis | Reads |
| ---------- | ----- |
| VDD at 10 V or more | step 5: in specification by Table 3's points |
| VDD between 5 and 10 V | step 5: Table 3 gives no figure between its 5 and 10 V points |
| Clock not the QSPI's | step 6's low time not 4.17 µs: something between SCK and pin 12; record it |

*Changes:* whether `quirks.md` records the hex DAC's clock as too
fast for its part, and the emulator's QSPI timing note (`emulator.md`)
for device 2.

## 24. The 58503A's front panel

*Open item:* `firmware/58503a-3704.md`, "The front panel".  3704
drives Option 001's display and keys as QSPI device 0: 8-bit
transfers in SPI mode 3 at 4.19 MHz with PCS3 to PCS0 all low, each
command framed by the latch at `0x300000`, bit 6 low from its first
byte to its last and bit 7 high.  It takes a key, 1 to 8 for Time,
Long, Lat, Alt, Sat, Status, Serial Port and Shift, from the byte that
comes back with each command, and key n's lamp is bit n − 1 of the
lamp byte.  At power-up `root_task` creates the panel's task only if
the panel answers `0x55` and `0xaa` to a self-test, and between two
tries holds bit 7 low for 1 s.  The board's side is not traced: the
connector, which lines reach it, what bits 6 and 7 are, and the parts
on the panel.  The bench 58503A has Option 001 (`bench.md`).

- [ ] TODO: unpowered, the panel's connector against the QSPI's pins
  and the latch's bits 6 and 7.
- [ ] TODO: powered, the panel's bus on a scope and the key lamps
  against the firmware's map.

*Photos:* the 58503A's front panel was not photographed.  The main
board has two connectors that may take its cable: an AMP connector
with one window beside the 10 MHz B jack, J15 (`58503a-interior.jpg`,
930,1540 to 1130,1780), and, beside the oscillator near the photo's
top edge, a 2 × 8 boxed header with locking ears, empty in the photo
(1240,700 to 1400,1230), the kind 097-58503-08 has the ribbon "snap
into" (3-5).  Neither's designator reads.  U33, the MC68331CFC16, is
at 1690,2190 to 2080,2440, its lower edge beside the GPS engine's
board; U32, the XC3042, at 725,2310 to 1140,2725.  The latch is not
identified on this board.

*Before measuring:* "Working on the open Z3805A board", with the
58503A's parts above; ground at U33's VSS pins or the shell of J5 or
J6 (300,3380 to 560,3480).  Ask before unplugging the panel's cable
or the GPS engine, and before opening the panel.

*Procedure, unpowered.*

1. *The connector.*  Follow the cable from the panel to the main
   board.  Record the connector's designator, its pin count, its pin 1
   and the cable's stripe, and photograph it with the cable in.
2. With the cable unplugged, read every connector pin to ground and
   to +5 V (U33 pin 63), both ways round.
3. Read every connector pin to U33 pins 43 (MISO), 44 (MOSI), 45
   (SCK), 46 to 49 (PCS0 to PCS3) and 68 (RESET).  Record a path
   through a resistor or a buffer as such, with the part.
4. *The latch.*  Find the part chip select 5 strobes for `0x300000`
   as item 20 does (its step 3; U33 pin 120) and record it.  If it is
   a '574, read Q6 and Q7 (pins 13 and 12) to every connector pin; if
   another register, take Q6 and Q7 from its data sheet first.
5. If MISO reaches the connector through a buffer, read the buffer's
   enable to Q6, to the PCS lines and to the 74AC138s' outputs (the
   pin table above).  The ADC, the DACs and the FPGA share MISO
   (`firmware/structures.md`, "The QSPI's devices"), so something must
   keep the panel off it outside its commands.
6. *The panel*, if the owner agrees to open it: the part numbers of
   its controller, of the display and its driver, and how the keys
   are wired.

Expected:

| Hypothesis | Reads |
| ---------- | ----- |
| The QSPI's three lines, selected by bit 6 | SCK, MOSI and MISO on connector pins, direct or through a buffer; Q6 on a pin; no PCS line |
| Selected by a decoded PCS code 0 as well | a PCS line, or a '138 output, on a pin or on the MISO buffer's enable |
| Bit 7 the panel's reset | Q7 on a pin |
| Bit 7 not the panel's | Q7 on no pin: the 1 s pulse then resets something else |

*Procedure, powered* (the owner's agreement for each power cycle and
key press; the daemon may run, since nothing here uses the serial
port).

7. *The lamp sweep.*  Power up and watch the key lamps while `HP`
   scrolls in (about 2 s, 100 ticks a frame): the firmware sends lamp
   bytes `0x00`, `0x88`, `0xcc`, `0xee`, `0xff` and back.  On its map
   `0x88` lights Alt and Shift, `0xcc` adds Lat and Serial Port, `0xee`
   adds Long and Status, `0xff` adds Time and Sat.  Record what lights
   at each step.
8. *The keys*, after `OUTPUT VALID`: press Time, Long, Lat, Alt, Sat,
   Status and Serial Port in turn and record the lamp lit and the line
   shown.  The firmware's lines: `GPS`, `UTC` or `LOCAL` and the time;
   `E` or `W` and the longitude; `N` or `S` and the latitude; the
   altitude in meters; `n TRACKED`; the status line; the serial
   settings.  Shift alone shows `SHIFT` with its own lamp and times
   out.  Do not press Shift then Alt unless the owner agrees: that
   clears the event registers, as `*CLS` does.
9. *The bus*, with a scope grounded at J5's or J6's shell, on the
   connector's SCK, MOSI and MISO and on Q6 and Q7, triggered on Q6
   falling.  Expect, where step 3 found them: Q6 low for each command
   and Q7 high; 8 clocks a byte at 4.19 MHz, SCK idling high; a line
   about once a second (command `0x01`, a lamp byte, then the text, a
   byte every 2 ms) and a poll about every 50 ms (command `0x00`, one
   byte).  On MISO during polls: `0x00` with no key, n while key n is
   held.  Hold a key across several polls and note whether its code
   first comes back with the poll during the press or with the next.
10. *The probe* (optional; a power cycle with the panel's cable
    unplugged): Q7 should go low for 1 s, high for 1 s, and a second
    self-test follow; the receiver then runs with no panel task and
    its SCPI port as usual.  Plug the cable back in with the power
    off.
11. *The test entry* (optional): power up and press Sat alone while
    `HP` scrolls.  The firmware ORs the keys of those frames, so Sat
    alone (5) should give `VFD DSP TEST` as Sat then Time does
    (097-58503-08, 2-5); Shift then Alt leaves the demonstration that
    follows.

Expected:

| Hypothesis | Reads |
| ---------- | ----- |
| The firmware's map is the panel's | step 7's lamps as given; each key in step 8 lights its own lamp, Time to Shift as bits 0 to 7 |
| A reply answers the command it comes with | step 9: a held key's code on the first poll during the press |
| A reply answers the command before | step 9: one poll late; the self-test's `0x55` is then the panel's answer to `0x08`, and `0xaa` to `0x10` |
| Bit 7 resets the panel | step 10's pulse on the connector's pin, the display blank through it |

*Changes:* `firmware/58503a-3704.md`'s "The front panel" loses its
"by that use" and "not settled" clauses; `firmware/structures.md`'s
QSPI device 0 for the 58503A gets its select; the emulator could model
the panel's replies.

## 25. The 58503A's alarm outputs

*Open item:* `firmware/58503a-3704.md`, "The alarm outputs".  One
alarm, `*STB` AND `*SRE` (097-59551-02, 5-42), drives three things in
3704: PF5 low while it is on (U33 pin 73; `0x40828`), bit 2 of the
FPGA's register 3 (`0x304003`) set while it is on, which reaches no
FPGA logic (`firmware/58503a-z3801a-trace.md`, "Register port"), and
the Alarm lamp, latch bit 2.  097-59551-02 gives the 58503A a
rear-panel Alarm (TTL) output that goes on and off with the lamp
(1-4).  On the bench 58503A the rear Alarm is J6 and follows PF5,
measured (below), and PF5 also reaches J4 through the 58503A's own FPGA
design (item 19).
The path from PF5 to J6 is not traced.  The Z3805A sets PF5 high at
reset and never writes it again.

- [ ] TODO: unpowered, J6's center pin back to U33 pin 73, and the
  part between them.
- [x] Powered, on the bench 58503A, 2026-11-21: the rear Alarm jack
  follows PF5 (below).
- [x] Powered, on the bench 58503A, 2026-11-30: J6 follows PF5, and J4
  with it (item 19).

*Measured on the bench 58503A* (58503-60001 Rev C, 3704), on
2026-11-21 (step W3): the rear Alarm jack follows MCU port F bit 5,
PF5 (PORTF0 bit 5, not `led_alarm`): 5 V with PF5 high, no alarm, and
0.6 mV with PF5 written low over J12, read at the jack; U33 pin 73 was
not measured.  So PF5 is the rear Alarm output, and FPGA register 3
bit 2 is not.

*Measured on the bench 58503A, 3710A01056, 3704-C,* powered,
2026-11-30 (item 19 gives the method): J6, cabled to the rear Alarm,
reads 5 V into 1 MΩ with no alarm and low into a heavy load, and
toggled with PF5 held low for 30 s.  The silkscreen beside J6 reads
"OC"; that J6 is an open-collector output with a pull-up is
**inferred**, from that marking and the loading.

*Photos:* of the five SMB jacks at the board's edge, J4 (silkscreen
OUT A), J7 and J8 have no cable and J5 and J6 one each
(`58503a-interior.jpg`, 150,3330 to 830,3480): J5 to the rear 1 PPS,
J6 to the rear Alarm (`bench.md`, "HP 58503A, serial 3710A01056").
U17 and U18, the transceivers by J4 and J5 on the Z3805A (item 19),
are under a cable on the 58503A.

*Procedure, unpowered* (item 24's "Before measuring").

1. Read J6's center pin on the board to U33 pin 73.
2. If it reads open, find the part that drives it: read the center
   pin to each pin of any transceiver or transistor beside J6 (on an
   ABT245, A1 to A8 are pins 2 to 9 and B8 to B1 11 to 18; item 19);
   then that part's input to U33 pin 73.
3. Read U33 pin 73 to +5 V and to ground (a pull-up, a series
   resistor), and to every pin of the panel's connector (item 24) and
   of the serial connector, J1.

*Changes:* `firmware/58503a-3704.md`'s "The alarm outputs" names the
part that drives J6; the FPGA's register 3 bit 2 gets a name in
`smartclock.h`, or none if nothing takes it.

## 26. Where chip select 4 goes

*Open item:* `firmware/58503a-3704.md`, "Chip select 4".  On every
58503A image U33 pin 119 is high from the boot code's first SIM
writes on: a discrete output at PORTC's reset 1 under 3633's boot
code, otherwise a chip select that cannot assert (MC68331UM 4.8.4).
The Z3805A makes it 2 KiB at `0x500000` (`firmware/restart.md`, "The
chip selects") and nothing addresses that.  Whether either board wires
pin 119 to anything is not traced.

- [ ] TODO: unpowered, pin 119 against U31 and the decoders, on
  either board.
- [ ] TODO: powered, pin 119 on a scope through a power-up.

*Photos:* U31 is an empty PLCC-84 socket on the 58503A
(`58503a-interior.jpg`, 125,2270 to 640,2775), beside U32, the
XC3042, also a PC84 part (725,2310 to 1140,2725); bare pads on the
Z3801A and Z3805A (`board-atlas.html`).  The 53132A, on the same
platform, fits a second XC3042A that the 53131A leaves out
(`hp5313x.md`): a reason to look at U31, not a finding.

*Procedure, unpowered* (item 24's "Before measuring", or "Working on
the open Z3805A board").

1. Read U33 pin 119 to ground and to +5 V, both ways round: a pull-up
   says the line leaves the processor for something.
2. Read pin 119 to each of U31's 84 contacts.  On the 58503A probe
   the socket's contacts from above with a fine tip, one at a time,
   counting from its pin 1 ("PLCC pins" above); on the Z3805A, its
   pads.
3. Read pin 119 to the four 74AC138s' enables (pins 4 to 6), to J2's
   and J3's pins, and to the panel's connector (item 24).
4. If step 2 finds it, read four of U31's other contacts to U32's
   same-numbered pins, among them the XC3042's CCLK, DIN and DONE
   (`third_party/xilinx/xc3000.pdf`): a second FPGA's place would
   share the configuration lines.

*Procedure, powered* (the owner's agreement for the power cycle).

5. Scope pin 119 through a power-up, triggered on a falling edge, for
   10 s, then for a minute running.  Expect at most an edge in the
   first microseconds after reset, while CSPAR0 holds its reset value,
   then a steady high.

Expected:

| Hypothesis | Reads |
| ---------- | ----- |
| Unused | pin 119 open to everything in steps 2 and 3; perhaps a pull-up |
| U31's select | pin 119 on a U31 contact; step 4 then says what U31 was for |
| Another part's | pin 119 on a decoder, J2, J3 or the panel's connector: record it |
| Driven when the firmware says not | step 5 shows assertions after the first microseconds: stop and record them |

*Register reads* ("Register reads through the console" above).  CSPAR0,
CSBAR4 and CSOR4 are "S" registers, which the user-mode console cannot
read; the reset code's values are the answer: CSPAR0 `0x2bff` in both
images, CS4's field 10, a select on an 8-bit port, not a discrete
output, so PORTC's PC1 does not reach pin 119; CSBAR4 `0x5000` and
CSOR4 `0x7830` on the Z3805A (2 KiB at `0x500000`, read and write,
internal DSACK, 0 wait), reset values with BYTE disabled on the 58503A.
On the bench 58503A, running 3704, they read so over BDM: CSPAR0
`0x2bff`, CSBAR4 and CSOR4 0 (`58503a-bdm.md`, "The chip selects").
PORTC is readable and should read `7f`, its reset value; it matters
only on 3633, where CS4's field is 00.  A read inside CS4's window is
refused: on the 58503A no select answers it, a bus error and a
restart; on the Z3805A it would read an unknown part, or a floating
bus that says nothing.  The pin's wiring stays a continuity job.

*Changes:* `firmware/restart.md`'s CS4 row gets its part or "not
connected"; `firmware/58503a-3704.md`'s "Chip select 4" closes.

## 27. The EFC DAC's chain

*Open item:* `efc.md`.  Tom Van Baak traced the Z3801A's: the AD569
(U56) fed by two 74HC164s (one U50) from the QSPI, latched on its
/LBE (pin 23) at about 100 Hz
(<http://www.leapsecond.com/pages/z3801a-efc/>).  Three things are
inferred from the firmware, not traced: that the `clr.b` of `0x306000`
after each word is the /LBE pulse; that the second '164's QH goes to
MISO, which the self-test's readback needs; and how CS, HBE and LDAC
are tied.  On the Z3805A and 58503A the parts are not yet found.

- [ ] TODO: unpowered, find the AD569 and the '164s on the Z3805A and
  the 58503A, and record their designators.
- [ ] TODO: unpowered, ring the AD569's /LBE to the CS5 decoder's
  output 3 (item 20's decoder), and the second '164's QH (pin 13) to
  U33's MISO; read CS, HBE and LDAC to their ties.

*Changes:* the board files' `efc_dac` entries get their designators
and wiring; `efc.md` and `emulator.md`, "The oscillator", drop
*inferred* where the bench settles it; and `firmware/restart.md`'s
`0x306000` row gets its device.

## 28. What implements the interpolator

The FPGA counts whole 10 MHz clock ticks only.  In the 10 MHz designs
(the 585xx's and the Z3805A's) the fraction of a tick comes from
outside: the firmware reads an external interpolator's byte, which
enters the FPGA on P3 to P6 and P8 to P11 and reads back at `0x10`
and `0x11` complemented (`firmware/z3805a-trace.md`, "Register
port"; `firmware/counter.md`, "The interpolator's calibration").
Status bits 2 and 3 are that byte's P5 and P6 inputs again, not flags
of their own.

On the Z3805A the interpolator's parts are U36, a TI TLC0820AC 8-bit
ADC; Q2, a PNP transistor; the diodes CR18 and CR19; the ramp's
capacitor RS2; U40, a 78L12; and U36's reference divider, on which two
outputs of U37, the MC144110 hex DAC, land.  *Measured on the bench Z3805A (Z3805-68001), 2026-11-29 and
2026-11-30*, power off, by the owner with an ohmmeter and diode test;
every resistance below is an in-circuit reading unless a marking is
given, and a resistor's value is its marking's.

![Schematic of the Z3805A's interpolator: U32's P81 through a 4.64 kΩ resistor to Q2's base, Q2's emitter fed from U40 through 681 Ω, its collector on the ramp capacitor RS2 and U36's analog input, U32's P79 on the ramp through 100 Ω, the reference divider on U36's REF+ and REF- with U37's Q3 and Q4 outputs, and U36's byte and control lines to U32](images/Z3805-68001/z3805a-interpolator.svg)

*Parts.*

| Part | What it is | How known |
| ---- | ---------- | --------- |
| U36 | TI TLC0820AC, 8-bit half-flash ADC, PLCC-20 | marking (item 5) |
| Q2 | PNP, SOT-23: pin 1 base, 2 emitter, 3 collector | measured: diode test reads 0.7 V with the black lead on pin 1 to pins 2 and 3, open otherwise |
| CR18, CR19 | SOT-23 marked A7p, BAV99 by marking; in each, the top-right pad is shorted to the tab, so each acts as one diode, anode the tab, cathode the top-left pad | measured: 0.6 V with red on the tab and black on the top-left pad |
| U40 | 8-pin part marked 8L12A, a 78L12: pin 8 the 12 V from the power supply, pin 2 ground, pin 1 the output | measured; the output's voltage not |
| U37 | Motorola MC144110DW, hex 6-bit DAC; VSS (pin 9) on ground | marking; pin 9 measured |
| RS2 | gray capacitor, the ramp's; 470 pF reading S2 as an EIA-198 code with a maker's letter R | measured where it connects; the value is an assumption from the marking |
| RA5 | darker tan capacitor below the 681R, U40's output bypass; 0.1 µF reading the marking the same way | measured where it connects; the value an assumption |

*Nets.*

| Net | On it | How known |
| --- | ----- | --------- |
| U40's output | U40-1; U37-20 (VDD); the 1472 (14.7 kΩ) to Q2's base, its U40 end on a node with a capacitor to ground and a via to U37-20; the 681R (681 Ω) to Q2's emitter; RA5 to ground | measured; U40-1 is open to Q2's collector and has no connection to U36 |
| Q2's base | Q2-1; CR18's cathode (0 Ω); the 4641 (4.64 kΩ) from U32-81 (P81); the 1472 | measured |
| Q2's emitter | Q2-2; CR19's anode, 0 Ω; the 681R from U40-1 | measured: U40-1 to the emitter reads 672 and 683 Ω either way round; the net is almost 1 kΩ to ground in circuit, not ground |
| VCC, U36's supply | U36-20; CR18's anode, by a via, with capacitors on it; CR19's cathode; the reference divider's top | measured; no connection to U37 |
| The ramp | Q2-3; U36-1 (ANLG IN); RS2 to ground; U32-79 (P79) through 100 Ω | measured; the 100 Ω's line runs to RS2 under the column of parts above the 2151 without touching them |
| REF+ | U36-12; a 681R (681 Ω) to VCC; the 4220 (422 Ω) to REF-; the 562R (562 Ω) from U37-6 (Q3 Out) | measured |
| REF- | U36-11; the 4220; a 162R (162 Ω) to ground; the 2151 (2.15 kΩ) from U37-13 (Q4 Out) | measured: U36-11 reads 147.3 Ω to ground and 456.9 Ω to VCC; the board reads 0.42 kΩ from VCC to ground |
| Control | U32-76 (P76) to U36-6 (WR/RDY); U32-77 (P77) to U36-8 (RD); U32-2 (P2) to U36-13 (CS) | measured |
| MODE | U36-7: traced to no part; it reads about 990 Ω to VCC in circuit, which may be a chip's protection diode | measured; its level is not established |
| GND | U36-10 to ground | measured |
| The byte | U36's D0 to D7 (pins 2, 3, 4, 5, 14, 15, 16, 17) to U32 pins 3, 4, 5, 6, 8, 9, 10, 11, in that order | measured |
| INT | U36-9 to a via, across the back to a second via and on; no 0 Ω path to any pin of U32 or U33, and no resistor near U36 | measured: open |

U36's pins are TI's FN package's, whose numbers are the DW's (TI
SLAS064A, `third_party/ti/tlc0820a.pdf`, page 1, the FN pinout
drawing; Terminal Functions): 1 ANLG IN, 2 to 5 D0 to D3,
6 WR/RDY, 7 MODE, 8 RD, 9 INT, 10 GND, 11 REF-, 12 REF+, 13 CS,
14 to 17 D4 to D7, 18 OFLW, 19 NC, 20 VCC.  U37's are the DW's of
`third_party/motorola/MC144110.pdf`, Figure 2: Din 1, Q1 Out 2,
R1 Out 3, Q2 Out 4, R2 Out 5, Q3 Out 6, R3 Out 7, ENB 8, VSS 9,
CLK 12, Q4 Out 13, R4 Out 14, Q5 Out 15, R5 Out 16, Q6 Out 17,
R6 Out 18, Dout 19, VDD 20.  MODE selects the TLC0820A's mode: High
the write-read mode, where CS Low and WR's falling edge start a
conversion and RD Low puts the result on D0 to D7; Low the read mode,
where RD Low starts the conversion; MODE is pulled down inside by a
50 µA current source (SLAS064A, Terminal Functions).  Which mode the
board uses is not established.

*The FPGA's side* (**read** from the Z3805A's decoded netlist,
`crates/smartclock-emu/src/board/fpga/z3805a.netlist`; not
simulated; `firmware/z3805a-trace.md`, "Other outputs"):

- P81 is AH.Y inverted: the start's pulse, Low on the pin.
- P79 drives BJ.X, a constant 0, while AI.X is Low, and is 3-state
  otherwise.  AI.X is AI's F, `fffc` over QY, C and E: AI.QY or AH.Y
  (C) or BJ.Y (E).  BJ.QY takes BI.Y or itself, so once set it holds
  until the preset, FH.Y, resets AI and BJ.  So, *inferred*, P79
  holds the ramp at 0 V from a preset until the start's pulse begins,
  and releases it from then until the next preset.
- P76 and P77 are BL.Y and BL.X inverted, clocked bits; on the board
  U36's WR and RD (above).
- P2 is tied Low; on the board U36's CS, so the converter is always
  selected.

*How it works,* **inferred** (nothing was powered or run).  A steady
current flows from U40's output through the 681R.  Idle, it passes
through CR19 into VCC, holding Q2's emitter a diode drop above VCC,
and the 1472 from U40's output holds the base above the emitter: Q2
is off.  When P81 goes Low the base falls until CR18 clamps it a diode
drop below VCC; Q2 takes the 681R's current from CR19 into RS2 until
the pulse ends.  P79 holds RS2 at 0 V through its 100 Ω before the
start and releases it for the measurement.  The FPGA drives U36's WR
on P76 and RD on P77 and reads the byte on P3 to P6 and P8 to P11; how
the two strobes run a conversion depends on MODE's level.
Nothing trims the ramp's current: the firmware's calibration moves
REF+ and REF- through U37's Q3 and Q4 outputs.  No current, slope or
reference voltage is known: U40's output is not measured, and a 78L12
fed 12 V has no headroom.  As arithmetic from the markings alone, with
U37's two resistors left out, the divider puts REF+ at 584/1265 of
VCC and REF- at 162/1265.

The Z3801A's board carries the same parts in the same places: U36 a
TLC0820AC in a PLCC, U37 an MC144110DW, U40 marked 8L12A, a part at
Q2 and U35 an ADC0838 (`z3801a-analog-top.jpg`); the 58503A's carries
a TLC0820AC at U36 and an MC144110 at U37 (`board-atlas.html`).  The
58503A is taken to share the Z3805A's copper; it was not probed, nor
was the Z3801A.  The
Z3815A's and Z3816A's FPGA status bits 2 and 3 do not read the
interpolator (`firmware/fpga-comparison.md`, "The six designs"); whether those
boards carry a U36 is open.

- [x] P81, CR18, CR19 and Q2; U36's ANLG IN, data, control and
  reference pins; U37's outputs to the references (above).
- [ ] TODO: where U36-9 (INT) goes.
- [ ] TODO: U37's Din (1), ENB (8) and CLK (12) to the CPU's QSPI
  (item 23, step 4).  Tried, 2026-11-30: ENB does not reach pin 13
  (/Y2, the output code 2 selects) of U22, U23, U25 or U27, the
  '138s; CLK comes up at a via between U23 and U20 and reads 0 Ω to
  neither; none of the three has a direct connection to U33's pins 18
  to 50, which carry the QSPI's pins.  The decoder that makes QSPI
  device 2's select is not found.
- [ ] TODO: U37's Q2 Out (pin 4): whether a trace leaves it is
  uncertain.  No trace leaves Q1 Out (pin 2), Q5 Out (15) or Q6 Out
  (17) (2026-11-30).
- [ ] TODO: what sets U36-7 (MODE): traced to no part, about 990 Ω to
  VCC in circuit.
- [ ] TODO: the column of parts above the 2151, marked 4642 and 6812
  with a gray and a tan capacitor: their own connections.
- [ ] TODO: whether the reworked resistor marked 1000 (`z3805a-analog-
  back.jpg`, 1800,1710 to 2000,1880) is P79's 100 Ω.
- [ ] TODO: powered: U40's output, VCC, REF+ and REF-, and the ramp on
  a scope.
- [ ] TODO: the 58503A's and Z3801A's copper.

*Photos:* `z3805a-analog-top.jpg` (the component side: U32, U36, U40,
Q2, U37) and `z3805a-analog-back.jpg` (the solder side under them),
both in `board-atlas.html`.

*Changes:* the emulator's interpolator model (`emulator.md`) its parts.

## 29. Feeding the Z3817A its references

*Open item:* `firmware/z3817a-3752.md`, "Feeding it" and "Not
established".  The Z3817A has no GPS engine; it takes two references,
TIMEREF1 and TIMEREF2, each a pulse, a VALID line and a Motorola
Oncore binary stream on RXD.  From the image (*read* there): VALID
and a live pulse make the reference good with no stream, which the
bench showed on 2026-11-09; a stream's time and position are taken
unasked.  The image sends its references nothing: its GPS task refuses
every request the loop or SCPI posts that would transmit, its own
start-up script among them (*read* and *emulated* there, "What it
sends"), so the 1 PPS check is never turned off and an unanswered
`@@Ea` stream qualifies the GPS record (*emulated*).  PE7 high selects
TIMEREF1: the firmware's own text says so (*read*), and the bench
unit's log, its time from power-on to "GPS reference valid" with
TIMEREF2 alone fed, is a start on TIMEREF1 and a switch at the 300th
pass.  PE5 is the selected reference's VALID, asserted high
(*inferred*).  The read-only addendum, below, was answered on
2026-11-11 as the code gives, and the same day an unanswered `@@Ea`
stream on TIMEREF2 qualified the GPS record (*bench*, step 5, below).
Not settled on the board: PE5 by a test, whether PE7 switches RXD as
well as the pulse, the PP2S mode, and the interval's 10 ns steps over
a long run.

- [ ] TODO: passive, the transmit line (step 1), to confirm it is silent.
- [x] Which TIMEREF PE7 selects (step 2): TIMEREF1, by the firmware's
  text and the bench log's timing.
- [ ] TODO: PE5 (step 3), to confirm the inference.
- [ ] TODO: PP2S against 1 PPS (step 4).
- [x] An unanswered stream (step 5): 2026-11-11, below; step 6 only if
  step 1 finds a burst.
- [ ] TODO: RXD and PE7: feed TIMEREF1's RXD (pin 4) with TIMEREF2
  selected, to confirm that the selector switches RXD too.
- [ ] TODO: the interval's steps (step 7).
- [x] The read-only addendum, below: 2026-11-11.

*Rules.*  Every step that drives an input sends to the receiver and
needs the owner's agreement first (`AGENTS.md`, "Hardware"); steps 1
and 7 only read.  The Z3817A's self-tests are never run: not `*TST?`,
`:DIAGnostic:TEST?`, `:DIAGnostic:TEST:FLASh?` or `:DIAGnostic:ADC?`,
whatever a step seems to want.  Nor any command `AGENTS.md` forbids.
The feed never sends `@@Ao`, `@@Bh` or `@@Ci` (`firmware/gps.md`,
"Framing"); it answers the module's `@@Ao` with `@@Ap`.

*Hardware.*  The owner's breakout, its DB25:

| Signal | TIMEREF1 | TIMEREF2 |
| ------ | -------- | -------- |
| VALID | 9 | 22 |
| PPS | 5 | 7 |
| RXD | 4 | 6 |
| RETURN | 18 | 20 |

10 MHz OUT A is pins 2 and 15, OUT B 3 and 16, each a pair.  RXD goes
through the module's series resistor to the LED of an HCPL-0600
optocoupler: drive it with 5 V TTL from a UART, 9600 baud, 8N1
(`firmware/z3817a-3752.md`, "The Oncore link"), between RXD and its
RETURN.  Never RS-232 levels: their negative swing reverse-biases the
LED past its reverse-voltage rating (HCPL-0600 data sheet, absolute
maximum ratings).  A 5 V FT232R, its sense not inverted, drives it;
a 3.3 V FTDI cable did not (*bench*, 2026-11-11, step 5).  VALID is
asserted, as the breakout does it, by its jumper to +5 V through 33 Ω.

*Read-only SCPI* (`docs/scpi/z3817a-3752.txt`), read after each
change: `:SYSTem:STATus?` (its ACQUISITION line ends
`[ TIMEREF<n> <prefix><1PPS|PP2S> <verdict> ]`, the prefix `(GPS) `
when the VALID path is not valid, and it prints the stream's time and
the GPS record's state), `:SOURce:SYNChronization:STATe?`,
`:SOURce:SYNChronization:TINTerval?`,
`:SOURce:SYNChronization:FFOMerit?`,
`:SOURce:GPSystem:REFerence:VALid?` (the GPS record alone),
`:DIAGnostic:REFerence:STATus?` (its handler, `0x3cafa`, only reads,
and fills in the selected TIMEREF, 1 or 2; the mode, 1 for 1PPS and 2
for PP2S; then 1 or 0 for the external record valid, the GPS record
valid and the pulse alive, as `+r,+m,e,g,p`) and
`:DIAGnostic:LOG:READ?`.

*Procedure.*

0. Baseline: VALID and a 1 PPS on TIMEREF2, as on 2026-11-09, nothing
   on either RXD.  Read everything above.
1. *Transmit, passive.*  Scope each DB25 pin not in the table,
   triggered on any edge, for a minute.  The image, read and emulated,
   sends nothing on channel A; an earlier reading, which missed the
   task's refusal, had the unanswered start-up script send `@@Cg` with
   mode 0 every 20 to 21 s, 8 bytes at 9600 baud,
   `40 40 43 67 00 24 0d 0a`.  Decode any burst and record the pin.
2. *PE7.*  Move the pulse and VALID to TIMEREF1, TIMEREF2's jumper
   off and its pulse removed.  Read `:SYSTem:STATus?` until its bracket
   settles: with no good reference the firmware switches every 300
   passes or so.  If the board can be reached, read PE7 at the
   MC68331 with a DC meter (pin from `third_party/motorola/MC68331UM.pdf`)
   with each TIMEREF selected.
3. *PE5.*  With TIMEREF1 selected and pulsed: (a) both VALID jumpers
   on; (b) TIMEREF1's alone; (c) TIMEREF2's alone.  Read the bracket
   after each, 30 s apart.
4. *PP2S.*  On the selected TIMEREF, with VALID, replace the 1 PPS by
   a pulse every 2 s of the same level and width (the 33120A).  Read
   the bracket for 3 minutes; then restore the 1 PPS and read again.
   With the owner's agreement, `:DIAGnostic:SYSTem:DOUTput 1` first
   puts the firmware's debug lines on the SCPI port, among the
   answers: "pllp: Switched to PP2S mode" and "Switched to 1PPS mode"
   here, "pllp: Switched gps ref" in step 2 (*read*; *emulated*,
   `firmware/z3817a-3752.md`, "Emulated").  It persists: it is saved
   to the EEPROM's NV register when set and restored at every
   power-up (*read*; *emulated* through two power cycles,
   `firmware/z3817a-3752.md`, "The debug output persists"), so a power
   cycle does not undo it.  Stop the daemon before sending it, as the
   lines are no answer it expects; when done, send
   `:DIAGnostic:SYSTem:DOUTput 0`, read `:DIAGnostic:SYSTem:DOUTput?`
   back as 0, and only then start the daemon again.  Not `clear_nv`
   or `:SYSTem:PRESet`, which discard every saved setting.  The bench
   unit's EEPROM dump holds it off.
5. *An unanswered stream.*  VALID and the 1 PPS on the selected
   TIMEREF; on its RXD a 76-byte `@@Ea` each second, its time
   advancing, one channel in mode 8 on a satellite used for position,
   and nothing else.  If `:SYSTem:STATus?` shows no time within 10 s,
   invert the UART's sense and try again.
6. *An answered stream*, only if step 1 found a burst: the emulated
   image sends nothing to answer, so there is nothing for a feeder to
   echo.  If a pin bursts after all, answer as the burst asks, with
   VALID on, then off.
7. *The interval's steps.*  Locked on VALID and a 1 PPS, read
   `:SOURce:SYNChronization:TINTerval?` every 10 s for half an hour,
   and tabulate each value modulo 10 ns and modulo 100 ns.  The
   firmware's reading is a count of 100 ns plus 50 ns, less the
   configuration's offset, plus `:DIAGnostic:TOFFset` (*read*,
   `counter_read`, `0x45810`), and the interval a mean of ten
   (`firmware/interval.md`).

Expected:

| Hypothesis | Reads |
| ---------- | ----- |
| The module sends nothing (read; emulated) | step 1: no pin bursts, whatever the references |
| Transmit reaches the connector and the module sends | step 1: a pin bursts; the image has no path to it ("What it sends"), so a burst would be another part's, or the reading wrong |
| PE7 high selects TIMEREF1 (read; the bench log's timing) | step 2: the bracket settles on TIMEREF1 with PE7 high, on TIMEREF2 with it low |
| PE5 is the selected reference's VALID, asserted high (inferred) | step 3: Valid, no prefix, in (a) and (b); `(GPS) ` and Invalid in (c), the loop to holdover and the hunt resuming |
| PE5 is the other reference's VALID | step 3: Valid in (a) and (c), `(GPS) ` Invalid in (b) |
| PP2S taken as the firmware reads it | step 4: after a minute or so without a good reference the bracket reads PP2S, then Valid; back to 1PPS after the 1 PPS returns, in about a minute if the PP2S was taken for less than 300 s, else after about five minutes on the other TIMEREF and back (emulated, `firmware/z3817a-3752.md`, "Emulated", runs e and e') |
| A stream qualifies the GPS record unasked (emulated) | step 5: the time appears in `:SYSTem:STATus?`; with VALID off, `(GPS) 1PPS Valid` 35 s or so after the stream starts, `:SOURce:GPSystem:REFerence:VALid?` 1, and `GPS reference valid at` the stream's date in the log |
| A stream is taken but does not qualify | step 5: the time appears; the GPS record stays `Invalid: not tracking` and `:SOURce:GPSystem:REFerence:VALid?` 0 |
| A mean of ten 100 ns counts | step 7: every value one residue modulo 10 ns, many residues modulo 100 ns |
| One count, no mean | step 7: one residue modulo 100 ns |
| An interpolator after all | step 7: values off any 10 ns grid |

*Read-only addendum.*  Queries only, nothing set, each spelled as the
3752 tree has it (`docs/scpi/z3817a-3752.txt`; it has no
`:STATus:QUEStionable:HARDware`, so the hardware condition is
`:STATus:OPERation:HARDware:CONDition?`).  Sent 2026-11-11, the unit
locked to TIMEREF2 on VALID and a 1 PPS with nothing on RXD; each
answer is what `firmware/z3817a-3752.md` gives ("On the bench"):

| Query | Answer | Reading |
| ----- | ------ | ------- |
| `:DIAG:REF:STAT?` | `+2,+1,1,0,1` | TIMEREF2, 1PPS, the VALID record valid, the GPS record not, the pulse alive |
| `:LED:ALAR?` | `0` | not failed since its last cold start |
| `:LED:GPSL?`, `:LED:HOLD?` | `1`, `0` | startup or normal PLL |
| `:DIAG:ROSC:EFC:MODE?` | `NORM` | no failure's user EFC |
| `:STAT:OPER:HARD:COND?` | `+0` | no bit of `0x70cf`: no self-test failure, the GPS's among them |
| `:DIAG:IDEN:GPS?` | `-230` | data corrupt or stale: no engine has identified itself |
| `:DIAG:TOFF?` | `0` | the EEPROM image's 0 |
| `:DIAG:PTIM:TINT?`, five times | `-5.00E-008` each | −50 ns, on the grid of 50 ns plus a multiple of 100 ns |

They close the point `firmware/z3817a-3752.md` once left open
("Failing the unit", "Against the bench"): the GPS task answers the
requests it refuses as done, so the GPS self-test passes and the
start-up sequence runs to power-up's wait with nothing answering.

*Step 5, 2026-11-11* (*bench*; `firmware/z3817a-3752.md`, "Feeding
it", "On the bench, 2026-11-11: an `@@Ea` stream", which has the
times).  VALID and the 1 PPS on TIMEREF2, on its RXD an eight-channel
`@@Ea` each second, 0.3 s after the UTC second, a dummy position of
0, 0, nothing answered.  A 3.3 V FTDI cable on TIMEREF2's RXD changed
nothing in 10 minutes; a 5 V FT232R worked.  After a power-loss reboot
the module started on TIMEREF1, and the stream went unheard
(`:DIAG:REF:STAT?` `+1,+1,0,0,0` after 29 messages); after the hunt to
TIMEREF2 it was decoded at once: `:DIAG:REF:STAT?` `+2,+1,1,1,1` and
`:SOURce:GPSystem:REFerence:VALid?` 1 within 27 s, the status screen
tracking 8 with the PRNs, the time with `[?]` and `MODE Hold`, `GPS
1PPS Synchronized` by 2 minutes, `Locked to TIMEREF2: stabilizing freq`
at 5 (TFOM 4, then 3; FFOM 1), and "GPS lock started" in the log
stamped with the stream's date.  Stopped: the fourth field 0 within
10 s, `VALid?` 0 by 45 s, `GPS 1PPS Invalid: GPS rcvr failed`, the
time running on without `[?]`, the lock held on VALID.  So "A stream
qualifies the GPS record unasked" holds, with VALID on; the time
appears at once, so the UART's sense needs no inverting.  That PE7
switches RXD too is *inferred* from this one sample (the TODO above).
Why the fourth field and `VALid?` part, and why the `[?]` stays away,
is *read* there.

*Changes:* `firmware/z3817a-3752.md`'s "Feeding it" and "Emulated"
take the bench's word where it settles them; `firmware/gps.md`'s
Z3817A paragraph follows.
