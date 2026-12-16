# The ovens

Every image but the Z3817A names a `doven` console word, and the
Z3801A's health monitor names a "Secondary oven voltage".  The processor switches the
outer oven of a double-oven oscillator; it does not regulate it.
Addresses are the Z3816A 4001's unless another image is named.
Routines and labels are named as in each image's `names.tsv`; the
tables give each image's address for them (`make check-address-tables`).

## The switch

`doven` (`0x2bf5e`) sets or clears bit 5 of the port at `0xfff907`.
Two other places set that bit and nothing else clears it:

- the power-up state machine, `powerup`, on entering its state 2,
  `external oven warmup` (`0x4996c`);
- the recovery state machine, `pll_reference_check`, on entering its
  state 0 (`0x49c00`).

Both also set `outer_oven_enabled` to 1, which nothing reads.  The
status screen's `Oven Pwr` field comes from a different routine,
`bit_4_set`: bit 4 of `:STATus:OPERation:HARDware`'s condition,
happening `0x40`.  The health monitor's Oscillator current entry
raises it while `oven_warmed_up` is false (`hmon_report_oven_warm`),
checked only in the loop's stages holdover to normal pll
(`hmon_check_pll_stage`); the Z3815A's entry raises it the same way,
the 58503A 3704's Primary oven current entry by
`double_oven_warmed_up`, and in the 58503B and the Z3817A no entry
raises it (`rewritten/*/monitors.c`, `screen.c`).

<!-- address_tables.py powerup pll_reference_check outer_oven_enabled bit_4_set hmon_report_oven_warm hmon_check_pll_stage double_oven_warmed_up -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `powerup` | `0x46072` | `0x4b102` | `0x45ec6` | `0x469c2` | `0x45e8e` | `0x4f76a` | `0x498a8` | `0x4b3d6` |
| `pll_reference_check` | `0x46388` | `0x4b424` | `0x461c0` | `0x46cee` | `0x46188` | `0x4fac6` | `0x49bc2` | `0x4b6f6` |
| `outer_oven_enabled` | `0x101e75` | `0x10255b` | `0x101b6f` | `0x1025bd` | `0x101b71` | `0x1021cf` | `0x10222b` | `0x10203d` |
| `bit_4_set` | `0x4aad0` | `0x50cf6` | -- | -- | -- | `0x55b88` | `0x4e9d2` | `0x50aa6` |
| `hmon_report_oven_warm` | `0x221aa` | `0x31946` | -- | `0x23402` | -- | `0x33a90` | `0x323b4` | `0x3233c` |
| `hmon_check_pll_stage` | `0x221c4` | `0x3195e` | -- | `0x23446` | -- | `0x33aaa` | `0x323ce` | `0x32354` |
| `double_oven_warmed_up` | `0x22362` | -- | `0x23090` | -- | `0x241cc` | -- | -- | `0x31e44` |
<!-- end address_tables.py -->

## When it is switched on

The power-up machine's states, named by the print switch at `0x2bbe8`:

| State | Name | Leaves when |
| ----- | ---- | ----------- |
| 0 | start | always; runs `interval_rearm(1)`, below |
| 1 | internal oven warmup | `ocxo_warm` returns true; other images' tests below |
| 2 | external oven warmup | always, after one interval reading; posts event `0x24` |
| 3 | warmed up, waiting for GPS | `gps_reference_good` set, `internal_pps_dead` clear, bit 5 of `0x10283d` clear, byte at `0x102852` ≥ 14 |
| 4 | coarse | `coarse` returns 1 |
| 5 | fine | `fine` returns 1 |
| 6, 7 | waiting; calculating leapseconds | -- |

`ocxo_warm` makes the decision alone: it returns true when the
float at `0x102358` exceeds 0.9.  That float is field `+0x08` of
health-monitor record 6, the oscillator current's (records are 48
bytes at `adc_monitors`; see below), and the channel's own routine
`hmon_smoothed_add` sets it to 1.0 when the current has settled: every
75th call it takes the change in the filtered current since the last such
call and marks the channel settled if the change is greater than −10
and the current is below 650 -- the channel descriptor's two limits --
or if the seconds counter at `0x100c08` has passed 900.  On the
channel's first reading the flag is cleared and the change seeded at
−10.

So the outer oven is powered once the inner oven's current has stopped
falling, or after fifteen minutes regardless.  State 2 lasts one
reading; nothing waits for the outer oven to warm, and nothing measures
it afterwards.

State 1's test in each image's `powerup`, its sole caller there; no
EFC term enters any of them:

| Image | Test | True when |
| ----- | ---- | --------- |
| Z3816A 4001 | `ocxo_warm` | the oscillator current has settled, as above |
| Z3815A 4010 | `ocxo_warm` | with the switch word's bit 12 set, `puck_warm`; else as the Z3816A's |
| Z3801A 3543 | `oven_warmed_up` | the Oven channel's 10-sample mean is below −2.0 |
| Z3805A 3543B | `oven_warmed_up` | as the Z3801A's |
| 58503A 3704 | `oven_warmed_up` | as the Z3801A's |
| Z3805A 1.01.03 | `ocxo_warm` | always: `moveq #1,d0; rts` |
| 58503B 1.01.04 | `ocxo_warm` | always: the same stub |
| Z3817A 3752 | `oven_warmed_up` | `oscillator_ready`: for oscillator kind 0, `puck_warm`; else uptime past `oven_warmup_seconds`, 300 s |

The Oven-channel tests have no timer: until ten readings are in,
`adc_average` gives the channel's default, 4.0, and after that the
mean alone decides.  Where a stub is the test, state 1 lasts one
interval reading.  Oven readings from running units are in
`../sessions/z3801a-3543-pforth.txt` and
`../sessions/z3805a-3543b-pforth.txt` (`adc_oven`, and `pr_adc_avg`'s
`Oven`).

<!-- address_tables.py interval_rearm ocxo_warm oven_warmed_up coarse fine gps_reference_good internal_pps_dead adc_monitors hmon_smoothed_add -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `interval_rearm` | `0x451fa` | `0x4a1fc` | `0x450fc` | `0x45b1a` | `0x450c4` | `0x4e742` | `0x48aea` | `0x4a42e` |
| `ocxo_warm` | -- | `0x31b0e` | -- | `0x235e8` | -- | `0x33c3a` | `0x3254a` | -- |
| `oven_warmed_up` | `0x2233a` | `0x313da` | `0x230b8` | `0x22e76` | `0x241f4` | `0x33c74` | `0x3256e` | `0x32486` |
| `coarse` | `0x4530a` | `0x4a2fa` | `0x451fa` | `0x45c18` | `0x451c2` | `0x4e890` | `0x48bec` | `0x4a516` |
| `fine` | `0x454d4` | `0x4a356` | `0x453c4` | `0x45c74` | `0x4538c` | `0x4ea54` | `0x48db6` | `0x4a6f2` |
| `gps_reference_good` | `0x102873` | `0x1032c1` | `0x102546` | `0x103325` | `0x102550` | `0x102c66` | `0x102c23` | `0x102a99` |
| `internal_pps_dead` | `0x101e73` | `0x102559` | `0x101b6d` | `0x1025bb` | `0x101b6f` | `0x1021cd` | `0x102229` | `0x10203b` |
| `adc_monitors` | `0x101e78` | `0x10255e` | `0x101b70` | `0x1025c0` | `0x101b72` | `0x1021e4` | `0x102230` | `0x10204e` |
| `hmon_smoothed_add` | `0x21e3e` | -- | -- | -- | -- | `0x33724` | `0x32048` | -- |
<!-- end address_tables.py -->

## The Z3801A

The same two machines (`powerup` at `0x45f84`, `pll_reference_check`
at `0x461fe`) set the same bit and `outer_oven_enabled`.  Its
decision, `oven_warmed_up`, reads health-monitor channel 5 -- named
`Oven` by the console's print word (`0x1adfe`) -- and returns true
when its 10-sample mean is below −2.0.  That channel's reader, the `adc_oven`
word's `read_adc_oven`, computes 0.0743·ADC₅ − 0.0472·ADC₄, ADC₄
being the channel `read_adc_5v` reads as the 5 V supply
(`rewritten/z3801a-3543/adc.c`); what ADC₅ measures on the board was
not traced.

The Z3801A also monitors a "Secondary oven voltage": state 1 of its
supply monitor `hmon_check_supplies` reads the `adc_doven` word
(0.0743·ADC₁ − 0.0472·ADC₄), but only while `outer_oven_enabled` is
set -- once the outer oven is on -- and raises the alarm above 6.8, with no lower
limit.  The Z3816A's monitor has no oven channel (`loop.md`, "s, the
oscillator current").

<!-- address_tables.py read_adc_oven read_adc_5v hmon_check_supplies -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `read_adc_oven` | -- | -- | `0x1f0b6` | -- | `0x1f3ae` | -- | -- | -- |
| `read_adc_5v` | -- | -- | `0x1f036` | -- | `0x1f32e` | -- | -- | -- |
| `hmon_check_supplies` | -- | -- | `0x22c44` | -- | `0x23d80` | -- | -- | -- |
<!-- end address_tables.py -->

## What others have measured

None of the following was measured here; owners reported it, and it
agrees with the code.

- On a Z3805A the outer oven's enable is pin 8 of the power board's
  connector P2: 0 V with the heater off, about 4.5 V with it on, and
  pulling it to +5 V by hand turned the heater on, after which it was
  "being controlled by temperature controller on the power board", with
  the controller's test point TP104 "modulating around 15.75 V".  The
  processor reads the heater voltage back on P2 pin 9: 1.95 V on a
  working unit, 8.14 V on the faulty one.  The heater measured 19 Ω and
  had 15.27 V across it when working.  (John Stuart, time-nuts, April
  2014: <https://www.febo.com/pipermail/time-nuts/2014-April/084494.html>,
  `.../084502.html`, `.../084512.html`, `.../084517.html`.)  Jarl Risum
  wrote in the same thread that his Z3805A's outer oven circuit is
  identical to the Z3801's, and that the processor monitors the heater
  voltage through P2/9.
- A page on the Z3801A describes the same pin: a logic level on P2 pin
  8 that turns the heater voltage off at zero and needs more than 2.4 V
  to enable, with TP104 near 5 V when off and 14 to 16.2 V when
  working.  Its author found units in which the processor never raised
  the pin, and recovered them by forcing it high until the firmware
  did.  (<https://www.realhamradio.com/oven-confusion.htm>.)
- Whether the outer oven then runs continuously is disputed on
  time-nuts: Bob Camp called it "simply a warmup heater" that "drops
  out in normal operation"
  (<https://www.febo.com/pipermail/time-nuts/2013-July/078414.html>);
  Jarl Risum wrote that it holds 60 to 65 °C in normal operation
  (<https://febo.com/pipermail/time-nuts_lists.febo.com/2020-April/099815.html>).
  The code settles only the processor's part: once set, the enable is
  never cleared, so what the heater does after that is up to the
  analog controller.
- Stefan Hegnauer's "Z3801A Outer Oven Description", with a schematic
  drawn from his own unit, is on his site
  (<https://hegnauer.selfhost.eu/web/electronics/e_index.html>), was on
  ko4bb.com, and survives as a PDF attached to a time-nuts message of
  December 2022
  (<https://febo.com/pipermail/time-nuts_lists.febo.com/2022-December/106993.html>);
  a copy is `third_party/community/Z3801A-Outer-Oven-Description.pdf`.  It places the whole controller on the
  power-supply board: an AD586 reference feeding a Wheatstone bridge
  whose NTC (100 kΩ at 25 °C, β 4850, so 16.21 kΩ at about 62.5 °C)
  is in the outer oven; an LT1077 op-amp "used as a PI servo
  controller"; and an LT1270 boost regulator that drives the 18.9 Ω
  heater directly, from 0 to about 11 W.  The processor's part is a
  DG211 analog switch: "The main CPU controls the oven through P2/8.
  If the voltage at U103/pin 1 is below ~2.4V the non-inverting input
  of U102 is pulled towards +15V, and the output pin 6 saturates
  instantly near 13.5V.  In turn, U104 shuts down and heater power is
  zero.  On the main CPU board the control pin has a pull-down resistor
  to ground (10k), and a 1k series resistor to pin 10 / PGP5 of the
  main CPU U33 / MC68331."  The servo output "is available at P2/9",
  divided to 3.27 to 4.22 V into pin 3 of "the 8-bit AD-converter U35 /
  ADC0838", which "allows the main CPU to measure the percentage of
  heating power in the ON state".

The description agrees with the code.  PGP5 is bit 5 of the GPT's
port GP, the `0xfff907` bit the firmware sets; the heater is off until
the processor raises it, regulated by the analog PI loop once it does,
and never turned off again by the firmware.  P2/9, the servo output, is
what the Z3801A's firmware watches as "Secondary oven voltage" once the
oven is on; its limit of 6.8 is in the units of the firmware's channel
reader, not volts at P2/9, and the two scales were not related.  The
firmware's ADC reader also talks to an ADC0838: it sends a start bit
and channel select over the QSPI and keeps eight bits of the reply.

## What `hdac` is not

The console words `hdac_write` and `hdac_all` (`0x2b2ec`, `0x2b302`)
write six 6-bit values, packed two to a word into a buffer,
`hdac_shadow`, and sent as QSPI device 2 (`hdac_set`,
`hdac_write_all`).  Apart from the console, the only code that writes
them is the time-interval counter's interpolator calibration,
`interpolator_calibrate`: it steps DAC channels 2 and 3 (`hdac_nudge`,
`dac_search_bisect`) until the interpolator's
readings at its two reference points fall in 1..25 and 201..225 with a
spread of exactly 200, and stores the result.  `interval_rearm` runs it,
called with 1 by the power-up machine's state 0 and with 0 by the
recovery machine.  These DACs trim the counter, not an oven.

The Z3805A and 58503A boards carry a Motorola MC144110DW at U37, a hex
6-bit D/A converter with a serial input: six channels of six bits, as
`hdac` writes
([`board-atlas.html`](https://charlieh0tel.github.io/smartclock/board-atlas.html)).  That it is QSPI device 2 is by
that match; its select line was not traced.  On the Z3805A its VDD is U40's
output, a 78L12's, and its Q3 and Q4 outputs reach the interpolator's
ADC's REF+ and REF- (**measured**, power off;
`hardware-investigations.md`, items 23 and 28); its serial pins, Din,
ENB and CLK, are not traced to the QSPI, no trace leaves its Q1, Q5
or Q6 Out, and whether one leaves Q2 Out is uncertain.

<!-- address_tables.py hdac_shadow hdac_set hdac_write_all interpolator_calibrate hdac_nudge dac_search_bisect -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `hdac_shadow` | `0x103470` | `0x103da6` | `0x10311c` | `0x10410e` | `0x10314a` | `0x103cbc` | `0x1036aa` | -- |
| `hdac_set` | `0x1f19c` | `0x2da94` | `0x1f242` | `0x1f59a` | `0x1f53a` | `0x2fa76` | `0x2e460` | -- |
| `hdac_write_all` | `0x1f21e` | `0x2db16` | `0x1f2c4` | `0x1f61c` | `0x1f5bc` | `0x2faf8` | `0x2e4e2` | -- |
| `interpolator_calibrate` | `0x40248` | `0x452ea` | `0x40248` | `0x40248` | `0x40248` | `0x48d4e` | `0x43b56` | -- |
| `hdac_nudge` | `0x4018e` | `0x45230` | `0x4018e` | `0x4018e` | `0x4018e` | `0x48c94` | `0x43a9c` | -- |
| `dac_search_bisect` | `0x400b0` | `0x45152` | `0x400b0` | `0x400b0` | `0x400b0` | `0x48bb6` | `0x439be` | -- |
<!-- end address_tables.py -->

## The health monitor

Task `hmon`'s loop is `FUN_00033dc8`.  Every tenth pass it advances
`hmon_channel_step` one channel through eight descriptors of 42 bytes,
`hmon_channels`:

| Offset | Holds |
| ------ | ----- |
| +0 | raw-to-value routine: supplies are ADC × 0.0763; the oscillator current is ADC × 4.489 |
| +4 | per-call routine; `monitor_average_add` for most, `hmon_smoothed_add` for the oscillator current |
| +8, +0x10 | check and act routines, present for the oscillator current only |
| +0x14, +0x18 | low and high limits: 11..13, 4.5..5.5, 11..13, −12.5..−10.5 ×3, −10..650, 0..0 |
| +0x1c | the value reported while the channel is disabled: 12, 5, 12, −11.5 ×3, 250, 50 |
| +0x20 | name |
| +0x24, +0x25 | event codes posted on leaving and re-entering tolerance |

Each channel keeps a 48-byte record at `adc_monitors` + 48·n: the
filtered value at +0x28 (0.9 of the old, 0.1 of the new, per
`hmon_smoothed_add` and the Z3801A's `monitor_filter_add`), an enabled flag at +0x2c, an
out-of-tolerance flag at +0x2e, and for the oscillator current the
previous value at +0, its change at +4 and the settled flag at +8.
`adc_average(n)` returns the filtered value or the default; it is
what `pll_normal` reads for its oscillator-current term.  The same
loop counts 1 PPS edges through the `0xfff90c`/`0xfff90d` counter
every 0xcc passes (`gps_pps_check`: `GPS 1pps signal is dead`, `...
frequency is incorrect`, expecting 8 to 12 in ten samples) and does
the same for an internal 1 PPS (`internal_pps_check`, setting
`internal_pps_dead`, which the loop treats as an error).

<!-- address_tables.py hmon_channel_step hmon_channels monitor_average_add monitor_filter_add adc_average gps_pps_check internal_pps_check -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `hmon_channel_step` | `0x2220a` | `0x319a4` | -- | `0x2348c` | -- | `0x33af0` | `0x32414` | `0x3239a` |
| `hmon_channels` | `0x2238a` | `0x31b12` | -- | `0x235f4` | -- | `0x33c9c` | `0x32596` | `0x32498` |
| `monitor_average_add` | `0x21d34` | `0x315fa` | `0x22b1e` | `0x230b6` | `0x23c5a` | `0x3361a` | `0x31f3e` | `0x31ff0` |
| `monitor_filter_add` | `0x21dba` | `0x31680` | `0x22b88` | `0x2313c` | `0x23cc4` | `0x336a0` | `0x31fc4` | `0x32076` |
| `adc_average` | `0x222a6` | `0x31a40` | `0x22fd2` | `0x23528` | `0x2410e` | `0x33b8c` | `0x324b0` | `0x32436` |
| `gps_pps_check` | `0x238d0` | `0x3312a` | `0x2346a` | `0x24c30` | `0x245a6` | `0x368ca` | `0x33ad0` | `0x33d08` |
| `internal_pps_check` | `0x23a50` | `0x3333c` | `0x235de` | `0x24e42` | `0x2471a` | `0x36afa` | `0x33c4a` | `0x3415c` |
<!-- end address_tables.py -->

## In every image

Every image but the Z3817A has the `doven` console word, setting and
clearing bit 5 of `0xfff907` (an `ori.b #0x20` and an `andi.b #0xdf`).
Every image has the
`internal oven warmup` and `external oven warmup` state names and
`hdac_write`.  What differs is whether anything but the console raises
that bit.  Each image's reset code sets the port's direction register,
DDRGP at `0xfff906` (MC68331UM D.2.4: a 1 makes the pin an output), and
its data, PORTGP at `0xfff907`.  Read on 2026-10-09:

| Image | DDRGP, PORTGP at reset | Raised by the power-up and recovery machines |
| ----- | ---------------------- | -------------------------------------------- |
| Z3816A 4001 | `0xbc`, `0x80` (`0x22130`) | yes (`0x4996c`, `0x49c00`) |
| Z3801A 3543 | `0xbc`, `0x80` (`0x12068`) | yes (`0x45f84`, `0x461fe`) |
| Z3805A 3543B | `0xbc`, `0x80` (`0x12068`) | yes (`0x45f4c`, `0x461c6`) |
| Z3805A 1.01.03 | `0xbc`, `0x80` (`0x121da`) | yes (`0x46a8a`, `0x46d2c`) |
| 58503A 3633 | `0xbc`, `0x80` (`0x12124`) | yes (`0x46016`, `0x462aa`) |
| 58503A 3704 | `0xbc`, `0x80` (`0x121ae`) | no |
| Z3815A 4010 | `0x00`, `0x00` (`0x221c6`) | no |
| 58503B 1.01.04 | `0xbc`, `0x80` (`0x22204`) | no |

The Z3805A 1.01.03 raises it where the 3543B does, but its test that ends
`internal oven warmup` is the 58503B's stub (above, "When it is switched
on"), where the 3543B's waits for the Oven channel's mean to fall below
−2.0.  So the stage ends after one interval reading, whatever the ovens
read, and the outer oven is raised then.

`0xbc` makes PGP5 an output and `0x80` leaves it low, so every image
but the Z3815A starts with the outer oven off.  In 3704 the two
machines are 3633's, compared word by word (3633 from `0x45f00`, 3704
from `0x46020`), with four changes besides addresses and offsets that
moved: the `ori.b #0x20,0xfff907` is gone from both, leaving nothing in
its place -- each still enters `external oven warmup` and sets its flag
(`outer_oven_enabled`, at `0x46136` and `0x463c6`), and the recovery machine's
jump table is eight bytes, that instruction, shorter; a status byte at
+0x11 of the loop block became a word at +0x10, as in 3704's
`pll_normal`; a `clr.b 0x102862`, 3704's `interval_mean_flag`
(`interval.md`), was added; and one `tst.b (A2)` was dropped.  So in
3704 and the 58503B only `doven` raises the outer oven's enable.  The Z3815A makes all of port GP inputs at reset, and
nothing in its image changes DDRGP afterwards, so its `doven` writes a
pin that does not drive.

The Z3801A's "Secondary oven voltage" monitor is in the Z3801A and
Z3805A images only; 58503A 3633 has the `adc_doven` word that reads
it, but not the message.  The channel names are in `loop.md`, "In
every image".
