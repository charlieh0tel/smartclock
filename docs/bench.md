# Bench notes

What is on this bench, and what it has been seen doing.

This goes stale when hardware is swapped, so it is not in `README.md`,
`PLAN.md` or `AGENTS.md`, and no code should depend on it.  A running
daemon is the better source: `smartclock-cli --daemon ... diagnose`
heads its report with the model, serial and firmware of whatever is
attached, and every log row names its receiver.

## Antenna feed

As of 2026-10-10 the 20 dB gain block sits ahead of the distribution
amp, feeding every bench receiver and the u-blox.  It once fed the
Z3805A alone, as the dated results below say; when it moved is not
recorded.

The gain block came out on the afternoon of 2026-10-11.  Since then
there are two distribution amps of the same make and model, each
taking antenna power from one port.  One is fed by a pinwheel antenna
over RG-174, the other by a Taoglas antenna with integrated RG-174 of
about the same length.  The 58503A is on one amp, through a short
RG-174 lead; the u-blox NEO-M8T is on the other.

On 2026-10-12 the antennas were swapped between the two amps' inputs,
each with its own feedline, the amps' outputs and receiver leads
unchanged.  Over 30 minutes either side of the swap (06:04 to 06:35
and 06:41 to 07:11 UTC):

| Receiver | On the Taoglas | On the pinwheel |
| -------- | -------------- | --------------- |
| u-blox, GPS satellites used at 10° and above | 9.9 | 9.2 |
| u-blox, mean (median) C/N0 of those, dB-Hz | 38.5 (41) | 38.2 (41) |
| 58503A, satellites tracked | 5.6 | 3.1 |
| 58503A, mean signal reading of those | 27.9 | 23.5 |

The u-blox read the two antennas within 0.3 dB.  The 58503A tracked
more on the Taoglas, but on either it is well short of the 6 to 7
satellites and signal reading of about 68 it held through 14:00 local
on 2026-10-11 with the gain block ahead of it.  The 58503A's signal
reading is its status screen's, whose scale is not documented.

## Power supplies

| Receiver | Supply | Input | State |
| -------- | ------ | ----- | ----- |
| Z3801A 3542A01548 | BSC CV90-15357-2 | 38 to 60 V DC | three RIFA PME271 Y capacitors on its DC input, not yet replaced |
| Z3805A 3625A01487 | Nortel BTS A0696033, on HP board 58503-60002 Rev D | 19.5 to 30 V DC | its three RIFA capacitors replaced 2026-10-11 |
| 58503A 3710A01056 | Power-One MAP55-4003, date code 07/97 | AC mains | replaced 2026-10-01 with the same model; the original hiccups at startup |
| Z3809A PROTO#3 | Power-One MAP55-4003 | AC mains | never ran on the bench: its four 47 µF 35 V capacitors have failed ([parts map](https://charlieh0tel.github.io/smartclock/map55-4003.html)); the unit runs from a bench supply |

The two Z380x supplies are substantially the same board, each with a
Datel UWR-5/4000-D48 converter and an AT&T DC-DC module; their own
sections below give the details.

The 58503A's is an open-frame quad-output flyback.  Its ratings and
minimum load are on its parts page,
[`map55-4003.html`](https://charlieh0tel.github.io/smartclock/map55-4003.html).
A bench test out of the receiver needs at least 0.50 A drawn from +5 V.
The -5 V and -15 V outputs come from LM79xx linear
regulators on the output bracket, the -15 V one an LM7915.

![The 58503A's original power supply, Power-One MAP55-4003, out of the receiver: the outputs at the left, AC input at the right](images/58503A-60001_RevC/58503a-power-supply.jpg)

Its parts, numbered on the photo:
[`map55-4003.html`](https://charlieh0tel.github.io/smartclock/map55-4003.html).

## HP Z3801A, serial 3542A01548

Connected; its EFC gain was measured on 2026-10-10
(`docs/hardware-investigations.md`, item 2).  Its history is in
`docs/hardware-investigations.md`, items 11 and 12.

Power supply: BSC CV90-15357-2, for 38 to 60 V DC in; the rear
panel lists it and the BTS CV90-15357-1, for 19.5 to 30 V, and marks
BSC.  It is substantially the same board as the Z3805A's, with the
same Datel UWR-5/4000-D48 converter and AT&T DC-DC module, and the
same three RIFA PME271 Y 10 nF capacitors on its DC input, not yet
replaced.

Main board Z3801-68001, serial 5UW00ME, date code 3549.  Not fitted on it: U17,
U18, J4, J5, J6, J7, J8, J15 and the parts of the 10 MHz OUT B stage
behind J15.  As built it has no 1 PPS output; the operator added one,
with its own output buffer, on an SMA through the serial plate,
tapped at U5 pin 2, pin 1 at U5's notched end (owner, 2026-11-27).  Its
flash is labeled Z3801-8007 Rev ZB.

Its GPS engine module's shield is marked 326/2436 2643686MAC, and its
label 7VGN4.

![The rear panel: the added 1 PPS SMA on the serial plate, and the DC input options](images/Z3801-68001/z3801a-rear-panel.jpg)

![Inside, the oscillator at the top](images/Z3801-68001/z3801a-interior.jpg)

![The main board](images/Z3801-68001/z3801a-main-board.jpg)

![The FPGA, U32, and the analog corner beside it, as on the Z3805A: U36, the TLC0820AC, U37, the MC144110DW, U40 and Q2, U35, the ADC0838, and U31's bare footprint, on 2026-11-09](images/Z3801-68001/z3801a-analog-top.jpg)

![The FPGA, U32, wider: U31's bare footprint, the AT&T 1141LL at U41/U42, J4 and J5's footprints with CR14 and CR15, and the bare footprints round them, on 2026-11-10](images/Z3801-68001/z3801a-fpga-top.jpg)

![Beside the serial connector: the AT&T 1141LL at U5, U2, the LT1180ACS, and U7, on 2026-11-10](images/Z3801-68001/z3801a-serial-top.jpg)

![U5, the AT&T 1141LL, U7, marked 48AD DS892 1M, and the added 1 PPS's wire on U5 pin 2, on 2026-11-27](images/Z3801-68001/z3801a-serial-closeup.jpg)

A hand-wired board, carrying a Motorola MC74ACT14N hex Schmitt
inverter, sits over the main board's J3 footprint, wired with blue
wire; it is not HP's, and its wiring was not traced.

![The GPS engine module, top](images/Z3801-68001/z3801a-gps-engine-top.jpg)

![The GPS engine module, bottom](images/Z3801-68001/z3801a-gps-engine-bottom.jpg)

![The GPS engine module, top, its shield off](images/Z3801-68001/z3801a-gps-engine-top-unshielded.jpg)

![The GPS engine module, bottom, its shield off](images/Z3801-68001/z3801a-gps-engine-bottom-unshielded.jpg)

![The power supply](images/Z3801-68001/z3801a-power-supply-top.jpg)

![The power supply, reverse](images/Z3801-68001/z3801a-power-supply-bottom.jpg)

## HP 58503A, serial 3710A01056

    HEWLETT-PACKARD,58503A,3710A01056,3704-C

Since 2026-12-14 it runs the second-1-PPS image and answers `6650-C`
(`58503a-second-1pps.md`).

Option 001: front-panel display and keypad.  19200 8N1, its fastest:
asked for 38400 it replies `+0,"No error"` and stays at 19200.
Oscillator: HP 05071-60219, serial 3212A00483, since 2026-12-14.  The
unit's original, HP 10811-60159, serial 3505A15217, is out of it; see
`docs/ocxo.md` for its specification and `docs/efc.md` for the EFC
measurements taken on it.  Time zone
offset `+0,+0` (`:PTIMe:TZONe?`, read 2026-09-23), so its dates and
times are UTC.

GPS receiver, as `:DIAGnostic:IDENtification:GPSystem?` reports it:

    COPYRIGHT 1991-1996 MOTOROLA INC.
    SFTW P/N # 98-P36830P
    SOFTWARE VER # 8
    SOFTWARE REV # 8
    SOFTWARE DATE  06 Aug 1996
    MODEL #    B4121P1115
    HDWR P/N # _
    SERIAL #   SSG0220999
    MANUFACTUR DATE 7D01
    OPTIONS LIST    IB

Power supply: Power-One MAP55-4003 ("Power supplies", above).

Main board: 58503-60001 Rev C, marked hp.  Its output jacks, as the
operator found them on 2026-10-11:

| Jack | Label | State |
| ---- | ----- | ----- |
| J17 | 10 MHz A | 10 MHz OUT A, cabled to the rear 10 MHz BNC |
| J15 | 10 MHz B | 10 MHz OUT B; its output stage lacked three resistors (below), fitted 2026-10-11 (`58503a-second-10mhz.md`) |
| J5 | OUT B | cabled to the 1 PPS BNC |
| J4 | OUT A | not connected; a second 1 PPS with the Z3805A's FPGA design loaded, measured 2026-12-11 (`58503a-second-1pps.md`) |
| J6 | none | cabled to the ALARM BNC |
| J7 | none | not connected; function not identified |
| J8 | none | not connected; function not identified |

The oscillator's connectors are J20, fitted on the 58503A only, and J21;
they carry the same signals (owner, 2026-12-11).  The HP 05071-60219
(`docs/efc.md`) is pinned for J20, and came with an inline jumper, from
the instrument it was taken from, that mates to J20.

The owner read the harness of the HP 05071-60219 (`docs/efc.md`) at J21
and J20 on 2026-12-11, counting pins from the pin 1 the board marks on
each connector.  J21 is a six-pin connector; J20 has at least eight pins,
and J20 pin 4 was not stated.  The wire colors are those at J20 and J21,
which the owner found consistent between the two; the inline jumper that
came with the oscillator changes colors along its length and is not
recorded.  The oscillator's terminals, from its label (11 to 13.5 V, + and
-; 20 to 30 V, + and -), give the supply and oven rows.

| J21 pin | Wire color | J20 pin | Signal |
| ------- | ---------- | ------- | ------ |
| 1 | brown | 6 | ground/return |
| 2 | red | 5 | oscillator supply (the label's 11 to 13.5 V +) |
| 3 | orange | 1 | ground/return |
| 4 | yellow | 3 | oven monitor |
| 5 | green | 7 | oven + (the label's 20 to 30 V +) |
| 6 | blue | 8 | oven - (the label's 20 to 30 V -) |
| none | gray, or no wire | 2 | ground/return |

There are three returns: J20 pins 1, 2 and 6 and J21 pins 1 and 3 are all
board ground (owner, 2026-12-11).  At the 05071-60219 the oscillator supply (red) lands on a
feedthrough capacitor, and the returns, brown and where fitted gray, on
a solder-tab washer under that capacitor (owner, 2026-12-11).

On the Z3805A's board, Z3805-68001, the same PCB, the owner buzzed
J21 to the parts behind it on 2026-12-20, power off:

| J21 pin | Signal | Goes to |
| ------- | ------ | ------- |
| 2 | oscillator supply | U58 pin 3, a TL780-12C's output, +12 V |
| 4 | oven monitor | through about 10 kΩ and a resistor bias network to U35 pin 4, the ADC0838's CH3 |
| 5 | oven + | U57 pin 3, a TL780-12C's output, +12 V |
| 6 | oven - | through a 0.3 Ω 1 % shunt to U51 pin 3, a 7912CT's output, -12 V |

U51 and U57 are TO-220s on the heatsink.  U52, an LT1013, senses the
shunt, and its pin 7 reaches U35 pin 7, CH6, through 2.17 kΩ.  So the
firmware's Oven channel is the oscillator's oven monitor and its
oscillator current channel the shunt's
([`firmware/health-monitor.md`](firmware/health-monitor.md), "The
channels in every image").  The amplifier's stages and gain were not
traced; what was read of them is in the board atlas's nets.

The double oven assembly plugs into J21 and into the power-supply
board, which plugs into J16.  Beyond its supplies, the power-supply
board uses J16 pins 6, 8 and 9, pin 9's trace the narrowest.  The owner
buzzed them on 2026-12-22, power off:

| J16 pin | Signal | Goes to |
| ------- | ------ | ------- |
| 6 | ground/return | board ground, found at J14 pin 4 (J14 is unfitted on this board) and U45's tab |
| 8 | outer oven enable | through about 1 kΩ to U33 pin 10, the MC68331's PGP5 |
| 9 | outer oven readback | through about 10 kΩ to U35 pin 3, the ADC0838's CH2 |

So the firmware's outer oven enable, PGP5
([`firmware/ovens.md`](firmware/ovens.md)), is J16 pin 8, and its
double oven channel, CH2, reads J16 pin 9: the community reports' P2/8
and P2/9.

The oscillator's two coaxial connections are J22, the EFC, an SMB male
jack at the board, and J18, the 10 MHz input from the oscillator
(`58503a-second-10mhz.md`), also an SMB male jack at the board (owner,
2026-12-11).

With the 58503A's own FPGA design J4 uncabled reads a steady High, the
alarm line's copy, not a 1 PPS; with the Z3805A's design loaded it
gives the 1 PPS (`hardware-investigations.md`, item 19).

No 58503A firmware drives a second pulse channel or a time-tag input
(`firmware/outputs.md`).

The two 10 MHz outputs each have their own output stage: on the
component side, Q12 and Q13 (Q13 marked 2907A) and the 78M12
regulator U46 behind J17, Q8 and Q9 and the 78M12 U45 behind J15,
all fitted.  From the board's other side, J17's stage on the left and
J15's on the right, the two match but for three empty footprints on
J15's side, where J17's side holds three resistors marked `56R2`,
56.2 Ω, both colors about 2.3 mm by 1.23 mm, so 0805: two side by side beside a
capacitor, black, and one at the end of the row of three `147R`,
147 Ω, blue; on J15's side that row holds the three `147R` and an
empty fourth footprint, checked by eye.  No 0 Ω link was found missing.
Each stage's black pair is in parallel, 28.1 Ω, and the two stages'
pairs share no node (continuity, 2026-10-11).

![The component side: J17 (10 MHz OUT A, cabled) and J15 (10 MHz OUT B), with their output stages](images/58503A-60001_RevC/58503a-j17-j15-front.jpg)

![Both stages from the other side, CR21 between them: J17's, on the left, has the black pair at the top and the blue 56R2 ending the row of three 147R, outlined in cyan; J15's, on the right, has empty footprints in their places, outlined in yellow](images/58503A-60001_RevC/58503a-j17-j15-back-closeup.jpg)

![Inside the 58503A](images/58503A-60001_RevC/58503a-interior.jpg)

![The 58503A's GPS engine module](images/58503A-60001_RevC/58503a-gps-engine.jpg)

![The same, closer](images/58503A-60001_RevC/58503a-gps-engine-closeup.jpg)

![The oscillator, HP 10811-60159, out of the receiver](images/58503A-60001_RevC/58503a-ocxo-removed.jpg)

![The oscillator's label: 10811-60159, serial 3505A15217](images/58503A-60001_RevC/58503a-ocxo-label.jpg)

![The other side, wider: the OCXO's 10 MHz jack at the lower left, a resistor and capacitor network above it, and the two output stages at the bottom](images/58503A-60001_RevC/58503a-ocxo-feed-back.jpg)

Its diagnostic log had been full at 222 entries, and so not
recording, since March 2025; the entries were copied out and the log
cleared, so it records again.  It showed nineteen holdover and relock
cycles over two days in March 2025 and nothing since -- GPS reception,
not a failing crystal.

## HP Z3805A, serial 3625A01487

    HEWLETT-PACKARD,Z3805A,3625A01487,3543B-A

Oscillator serial 3505A05096, from its label.  Main board Z3805-68001, no revision
marked, serial 6E9008G, date code 3627.  Its four flash parts are
labeled Z3805-80001 to -80004, Rev C, at U11 (2L), U12 (1L), U13 (2M)
and U14 (1M).  The FPGA, U32, is a Xilinx XC3042-70 PC84C, and the
CPU, U33, a Motorola MC68331CFC16.  The DUART, U3, is a Philips
SCC68692C1A44 and the EEPROM, U4, an Atmel AT28C64B-20JC, soldered.
Its parts, ringed on the photos below with what the firmware does with
each and the nets measured so far:
[`board-atlas.html`](https://charlieh0tel.github.io/smartclock/board-atlas.html).
Its jacks
carry the same designators as the 58503A's: J4 (OUT A) and J5 (OUT B)
go to the two rear 1 PPS outputs, J17 (10 MHz A) and J15 (10 MHz B) to
the two rear 10 MHz outputs, and J6, J7 and J8 are not fitted.

Its BTS power supply had three RIFA PME271 Y 10 nF paper capacitors
(marked 40/100/56/C) on its DC input, a type known to crack and fail
with age.  All three were replaced on 2026-10-11 with Vishay
VY2472M49Y5US6TV7, 4.7 nF X1/Y2 ceramic.
The supply is Nortel's BTS supply A0696033, for 19.5 to 30 V DC in;
the rear panel lists it and the BSC supply, Nortel A0660437, for 38 to
60 V, and marks BTS.  It is
built on an HP board, 58503-60002 Rev D, serial 5DC01CC, date code
3513, and carries a Datel UWR-5/4000-D48 DC/DC converter and an AT&T
DC-DC power module.

![The rear panel](images/Z3805-68001/z3805a-rear-panel.jpg)

![The DC input options on the rear panel](images/Z3805-68001/z3805a-dc-input-label.jpg)

![Inside, on 2026-09-27](images/Z3805-68001/z3805a-interior.jpg)

![The main board, on 2026-09-27](images/Z3805-68001/z3805a-main-board-2026-09-27.jpg)

![The GPS engine module in place, on 2026-09-27](images/Z3805-68001/z3805a-gps-engine-in-place.jpg)

![The main board in place, the GPS engine module at the center](images/Z3805-68001/z3805a-main-board.jpg)

![The MC68331, the XC3042 FPGA and the four flash parts, U11 to U14](images/Z3805-68001/z3805a-cpu-fpga-flash.jpg)

![The board's right side: the flash parts, the ACT11245 transceivers U19 and U20, the ABT245A transceivers U17 and U18, and J4 and J5](images/Z3805-68001/z3805a-board-right.jpg)

![U17 and U18, TI 74ABT245A, beside J4 and J5](images/Z3805-68001/z3805a-pps-transceivers.jpg)

![The board's serial, 6E9008G, and date code, 3627](images/Z3805-68001/z3805a-board-labels.jpg)

![J17 (10 MHz A) and J15 (10 MHz B), both cabled](images/Z3805-68001/z3805a-10mhz-outputs.jpg)

![The main board out of the chassis, component side, on 2026-10-30](images/Z3805-68001/z3805a-main-board-component-side.jpg)

![The same, solder side, mirrored left to right against the component side](images/Z3805-68001/z3805a-main-board-solder-side.jpg)

![U33, the MC68331, and the decode logic beside it, on 2026-10-30](images/Z3805-68001/z3805a-mcu-logic.jpg)

![The GPS engine module, top](images/Z3805-68001/z3805a-gps-engine-top.jpg)

![The GPS engine module, bottom](images/Z3805-68001/z3805a-gps-engine-bottom.jpg)

![The GPS engine module, top, its shield off](images/Z3805-68001/z3805a-gps-engine-top-unshielded.jpg)

![The GPS engine module, bottom, its shield off](images/Z3805-68001/z3805a-gps-engine-bottom-unshielded.jpg)

![The GPS engine module's antenna input](images/Z3805-68001/z3805a-gps-engine-antenna-input.jpg)

![The three RIFA PME271 Y capacitors removed from the power supply](images/Z3805-68001/z3805a-rifa-pme271-front.jpg)

![The same, reverse](images/Z3805-68001/z3805a-rifa-pme271-back.jpg)

![The power supply, Nortel A0696033 on HP board 58503-60002 Rev D, with the RIFA capacitors replaced](images/Z3805-68001/z3805a-power-supply-top.jpg)

![The power supply, reverse: its part number and labels](images/Z3805-68001/z3805a-power-supply-bottom.jpg)

![The FPGA, U32, and the analog corner beside it: U36, the TLC0820AC, U40, Q2 and U37, the MC144110, on 2026-11-09](images/Z3805-68001/z3805a-analog-top.jpg)

![The solder side under U36, U37, Q2 and U40, aligned by the standoffs: CR18 and CR19, the precision resistors and a reworked resistor marked 1000 (`hardware-investigations.md`, item 28)](images/Z3805-68001/z3805a-analog-back.jpg)

![U31's bare footprint, U35, the ADC0838CCV, U34's bare pads and U39, on 2026-11-10](images/Z3805-68001/z3805a-adc-top.jpg)

### Photos still wanted

What the photos above leave open (`hardware-investigations.md`,
items 13, 19, 20 and 21).  The 2026-10-30 photos of the board out of
the chassis show both sides whole and read U44, a 74ABT574 beside J13,
a 4-pin, 0.100 in pitch, right-angle connector, the one the 58503A
carries there too (owner, 2026-11-09); the 2026-11-09 analog close-up
reads U44 in full, Philips 74ABT574AD.  The close-ups below are still
wanted.  Power off throughout, as in
`hardware-investigations.md`, "Working on the open Z3805A board".
For all of them: the full-resolution file, no crop, the camera's own
EXIF rotation; a tripod or a rest, and focus set on the part, not the
board's edge; a scale (a ruler or the part's own pin pitch) in frame
for close-ups.

1. *The U44 corner* (item 20).  Square on, straight down, the lens
   parallel to the board, from 10 to 15 cm, with two lights low on
   opposite sides at about 30° so the laser-etched marking reads by
   raking light rather than glare; turn the lights, not the camera,
   until it reads.  In frame: U44's marking, its designator, S1, the
   ribbon header and its designator, and the parts between them.
   Then one at 45° from the header's side to show its pin count and
   any pin-1 mark.  The corner is out of focus in every photo so far
   (`z3805a-main-board-2026-09-27.jpg`, 2350,2250 to 3150,3072): if
   the analog section's height stops the lens getting square on, use
   a phone's macro mode between the cables.
2. *The back side under J4 and J5* (item 19).  Needs the board out
   of the chassis: ask, and note each cable as it comes off.  Diffuse
   light from straight above (a white sheet or a bounce card), the
   whole J4, J5, U17 and U18 area in one frame, then a close-up of
   each jack's footprint.  Take the same views of the 58503A for
   comparison.
3. *The back side between U3 and U33* (items 20 and 21): the same
   setup, one frame from U3 to U33 so the vias from U3's /INTR side
   and U33's bottom row can be followed, and a close-up of the area
   under U29 and the 74AC138s.
4. *J12 from behind its bracket* (item 13): side on and from above at
   45°, to count its rows and read any silkscreen beside it.
5. *The front panel and lamp board* (item 20).  The panel from the
   front, square on, all lamps in frame with their legends legible.
   Then the lamp board's parts side, square on and in focus, with
   any designators and the ribbon's connector and its pin-1 stripe;
   if the parts face the panel, the board has to come off its
   standoffs, which wants the owner's agreement.  A third, with the
   unit running if the owner agrees, after lock: which lamps are lit.

Name each file as the others are, `z3805a-<what>.jpg`, under
`images/Z3805-68001/`, add it to the list above, and read it into the
item it serves as the *Photos* paragraphs do.

Found at 9600 8N1, moved to 19200 to match the other unit.  No
front-panel display -- the Z3801A and Z3805A never had one -- so the
serial status screen is the only status output.

Takes the Z3801A command tree, selected by the `Z38` prefix.  Every
read-only command in that tree answered; the sixteen entries added to
it in September 2026 were confirmed here.

GPS receiver, as `:DIAGnostic:IDENtification:GPSystem?` reports it:

    COPYRIGHT 1991-1995 MOTOROLA INC.
    SFTW P/N # 98-P39972M
    SOFTWARE VER # 8   REV # 4   DATE 13 JUL 1995
    MODEL #    B1121P1114
    SERIAL #   SSG0163878
    MANUFACTUR DATE 6G09
    OPTIONS LIST    IB

A different engine from the 58503A's B4121P1115: a six-channel B1
(`bench-sky-2026-10-03.html`, from the VP Oncore Command Reference)
with software a year older (`firmware/gps.md`, "The engines on the
bench").  Both report the same 1024-week offset and, on the same day,
the same date.  The engine is a module on the main board: a Motorola
MC68331 with HM628128 RAM, two TN28F010 flash parts, an AT28C64B
EEPROM, an MC68HC68T1 clock and an XCT38140FD04, its RF section under
a shield marked 326/0816 2643686MAB, and its label reads 7VENR.  Under the shields: on one side
a part marked 24M01 19.09 M 9601; on the other a part marked 58M01
9623 and a can marked 95001 624.

Its diagnostic log held 225 entries, not the 222 the 58503A stops at.
Copied out and cleared.

Position asserted by hand rather than surveyed, and survey-on-powerup
turned off so it survives a power cycle.  **Both settings are
non-volatile.**  If that antenna moves, this receiver will not notice
and will serve time from a wrong position.

## HP Z3809A, serial PROTO#3

    HEWLETT-PACKARD,Z3809A,PROTO#3,ITAL_R_06-A

A prototype; its panels, boards, firmware image and EEPROM are in
[`firmware/z3809a.md`](firmware/z3809a.md), its status screens and
diagnostic log in
[`sessions/z3809a-ital-r-06-first.txt`](sessions/z3809a-ital-r-06-first.txt).
Port 1 answers SCPI at 9600 baud.  The rear "4-SEC OUT" BNC is cabled
to the main board's J17, 10 MHz OUT A, and carries 10 MHz, measured.
Its supply is in "Power supplies".

## The Z3805A's receive path is degraded

It knows where every satellite is and cannot hear them.  Its predicted
elevations and azimuths match what the 58503A tracks, PRN for PRN, on
the same antenna minutes apart:

    PRN     Z3805A predicted      58503A tracking, with signal
              1     22  314         23  314    74
              2     45  310         46  310   152
              8     29  256         29  254    79
             10     47   60         46   61   137
             23     18   81         17   83    62
             27     23  214         22  214   105
             28     32  148         33  148   103
             32     78   35         76   35   250

So the almanac is sound and it points correctly.  On the same cable
and adapter the 58503A reads 62 to 250; the Z3805A never exceeded 29
in a day of watching, on either of two antennas.  Even if the two
engines scale signal differently, it hears roughly an order of
magnitude less.

Everything else is eliminated, each by measurement against the 58503A
on the same cables: both antennas, the distribution amp
drop, the cable, the adapter, the antenna bias (4.8 V at the N
connector, "a little less than +5 Volts" as `097-z3801-01` 2-12 says
it should read), the supply (28 V at 3 A, no rail fault bit in ten
hours), the asserted position (reads back correct, agrees with the
58503A's survey to within a meter), the elevation mask (10 degrees,
nothing ignored, all 32 included), and the health monitor (six of six
OK throughout).

It is not dead: over about five hours it acquired enough to download
an almanac, validate its time and reach `Locked` with TFOM 3.  An
almanac download needs sustained data lock, which a deaf receiver
cannot manage.  It is degraded, not broken, matching a time-nuts report
of another Z3805A whose Oncore lost sensitivity over time.

Later results (`hardware-investigations.md`, item 11):

- 2026-09-28, overnight after `master_reset`, a power cycle and 20 dB
  of low-noise gain ahead of it: lock about 98% of nine hours on 2 to
  4 satellites.
- 2026-10-03, 24 hours on one splitter beside the 58503A and a u-blox
  NEO-M8T, with that gain ahead of it alone: 2.9 satellites on average, none held below 39 dB-Hz where
  the 58503A held 88% at 36 to 39
  ([bench-sky-2026-10-03.html](https://charlieh0tel.github.io/smartclock/bench-sky-2026-10-03.html)).
- The 24 hours to 21:00 UTC on 2026-10-05, with the 20 dB LNA still in
  place: lock 88.3% of the time, on about 2.7 satellites on average
  while locked.

In position hold at the 58503A's surveyed antenna position, which it
read back on 2026-09-28, with survey-on-powerup off (read 0 on
2026-10-05), so a power cycle keeps the position.
