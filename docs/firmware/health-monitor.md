# The health monitor

The health monitor is the pSOS task `hmon` (`hmon_task`, priority 200;
`restart.md`, "The watchdog").  It writes the EFC, services the
watchdog, flips the heartbeat, checks the GPS and internal 1 PPS and
the EFC's range, and reads the ADC's channels one at a time into its
monitors, reporting a channel that leaves its tolerance.  This page
gives what it measures in each image and what it raises.

Every claim is **read** from the rewritten C
(`third_party/firmware/rewritten/IMAGE/monitors.c`, `adc.c`,
`types/smartclock.h`) and, for the channel tables, the image's bytes,
unless it is marked **inferred**.  Routines and labels go by the names
each image's `names.tsv` gives them, and each section's table gives
every image's address for the names it uses (`make
check-address-tables`).  What a channel is wired to on a board is in
the board files (`boards/*.toml`) and `../hardware-investigations.md`,
as far as either traces it.

## When it runs

The periodic interrupt, 1024 ticks a second (`restart.md`, "The
watchdog"), counts `hmon_tick_countdown` down and signals the task
every tenth tick, about 102 passes a second.  Each pass writes the EFC
(`efc_write_dithered`) and counts the pass for the watchdog; the rest
runs by counts of passes:

| Every | Pass |
| ----- | ---- |
| 1 | the 1 PPS failure counts ("The 1 PPS and the EFC"); the Z3815A also clocks its puck's link and debounces two inputs |
| 10 | one channel step: `hmon_channel_step`, or `hmon_check_supplies` in the Z3801A 3543 and Z3805A 3543B.  Eight steps take each channel once, so a channel is read every 80 passes, about 0.78 s |
| 20, 51 | the lamps, and whenever `lamps_requested` asks: every 20 in the Z3817A, 51 in the others but the Z3801A, Z3805A 3543B and Z3815A, which do not write them here |
| 112 | `watchdog_report` and the heartbeat, about 1.1 s (`outputs.md`, "The heartbeat") |
| 204 | `gps_pps_check`, then `internal_pps_check`, about 2 s |
| 1024 | `hmon_check_efc`, about 10 s |

<!-- address_tables.py hmon_task hmon_tick_countdown hmon_channel_step hmon_channel_index hmon_check_supplies hmon_supply_step hmon_check_efc efc_clamp gps_pps_check internal_pps_check watchdog_report -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `hmon_task` | `0x23b88` | `0x334a4` | `0x23698` | `0x24fc2` | `0x247d4` | `0x36c52` | `0x33dc4` | `0x34332` |
| `hmon_tick_countdown` | `0x1039a6` | `0x10445c` | `0x103652` | `0x1047c4` | `0x1037d6` | `0x10434c` | `0x103d38` | `0x103e98` |
| `hmon_channel_step` | `0x2220a` | `0x319a4` | -- | `0x2348c` | -- | `0x33af0` | `0x32414` | `0x3239a` |
| `hmon_channel_index` | `0x101e6f` | `0x102549` | -- | `0x1025a9` | -- | `0x102175` | `0x102225` | `0x102033` |
| `hmon_check_supplies` | -- | -- | `0x22c44` | -- | `0x23d80` | -- | -- | -- |
| `hmon_supply_step` | -- | -- | `0x101cf0` | -- | `0x101cf2` | -- | -- | -- |
| `hmon_check_efc` | `0x23614` | `0x32df2` | `0x231b4` | `0x248f0` | `0x242f0` | `0x36478` | `0x3381a` | `0x3395a` |
| `efc_clamp` | `0x23592` | `0x32d34` | `0x23132` | `0x24820` | `0x2426e` | `0x363f6` | `0x33798` | `0x338b8` |
| `gps_pps_check` | `0x238d0` | `0x3312a` | `0x2346a` | `0x24c30` | `0x245a6` | `0x368ca` | `0x33ad0` | `0x33d08` |
| `internal_pps_check` | `0x23a50` | `0x3333c` | `0x235de` | `0x24e42` | `0x2471a` | `0x36afa` | `0x33c4a` | `0x3415c` |
| `watchdog_report` | `0x2369e` | `0x32eaa` | `0x2323e` | `0x249b0` | `0x2437a` | `0x36664` | `0x338a4` | `0x33a04` |
<!-- end address_tables.py -->

## The channel step

In every image but the Z3801A 3543 and Z3805A 3543B the channels are a
table, `hmon_channels`: eight entries of `0x2a` bytes
(`hmon_channel_entry`), each a convert routine (`+0x00`), an add
routine (`+0x04`), a check (`+0x08`) and a report routine (`+0x10`), a
range (`+0x14`, `+0x18`), a nominal value (`+0x1c`), a name (`+0x20`),
two conditions (`+0x24`, `+0x25`; `0x16`, `STATUS_INPUT_OVERRUN`'s
code, for none), a self-test bit (`+0x26`) and whether `pr_adc_avg`
prints it (`+0x28`).
`hmon_channel_step` takes `hmon_channel_index`'s entry: its add routine
files a fresh reading, `hmon_channel_read` (`adc_read`, then the convert
routine), into the channel's monitor; then, if the entry has a report
routine, it runs it when the entry has no check or its check returns
nonzero; then the index steps on, back to 0 after 7.  An entry with no
convert routine reads 0 and is filed nowhere.

The Z3801A's and Z3805A 3543B's `hmon_check_supplies` does the same by
a switch on `hmon_supply_step`, reading through the `read_adc_*`
routines, each with its own scale, and reporting four of the readings
with fixed messages.

Both keep each channel's value in `adc_monitors`, eight 48-byte records
(`adc_monitor`; `structures.md`, "The health monitor's ADC monitors"):
ten samples, the value at `+0x28`, a valid flag at `+0x2c`, the next
sample's index, the out-of-tolerance flag and the run out of range.
A reading goes in by one of three routines:

- `monitor_average_add`, most channels': a ring of the last ten
  readings, their mean once ten are in.
- `monitor_filter_add`: value ← 0.9 × value + 0.1 × reading, the first
  reading taken as it is, 0 below 10⁻²⁰.  With a channel read every
  0.78 s the time constant is about 7.4 s.
- `hmon_smoothed_add`, the Z3815A's and Z3816A's oscillator current's:
  the same filter, and every 75th reading the value then, the change
  since the last such reading and a settled flag, in the record's first
  three samples, the flag set unless, in the first 900 s of
  uptime, the change is not above the entry's minimum or the value not
  below its maximum.  `ocxo_warm` reads the flag (`ovens.md`, "When it
  is switched on").  The 58503A 3704 has a copy waiting 600 s, which no
  entry names.

`adc_average(n)` gives channel n's value, or, until the monitor has
one, the entry's nominal value (the Z3801A's and 3543B's: a default
per channel, 0 past channel 6).

<!-- address_tables.py hmon_channels hmon_channel_read adc_read read_adc_temp adc_monitors adc_average monitor_average_add monitor_filter_add hmon_smoothed_add diag_pr_adc_avg -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `hmon_channels` | `0x2238a` | `0x31b12` | -- | `0x235f4` | -- | `0x33c9c` | `0x32596` | `0x32498` |
| `hmon_channel_read` | `0x21ca2` | `0x31544` | -- | `0x22ffa` | -- | `0x33588` | `0x31eac` | `0x31f4e` |
| `adc_read` | `0x1f0ec` | `0x2d9e4` | `0x1efc8` | `0x1f4ea` | `0x1f2c0` | `0x2f9c6` | `0x2e3b0` | `0x2e614` |
| `read_adc_temp` | -- | -- | `0x1f010` | -- | `0x1f308` | -- | -- | -- |
| `adc_monitors` | `0x101e78` | `0x10255e` | `0x101b70` | `0x1025c0` | `0x101b72` | `0x1021e4` | `0x102230` | `0x10204e` |
| `adc_average` | `0x222a6` | `0x31a40` | `0x22fd2` | `0x23528` | `0x2410e` | `0x33b8c` | `0x324b0` | `0x32436` |
| `monitor_average_add` | `0x21d34` | `0x315fa` | `0x22b1e` | `0x230b6` | `0x23c5a` | `0x3361a` | `0x31f3e` | `0x31ff0` |
| `monitor_filter_add` | `0x21dba` | `0x31680` | `0x22b88` | `0x2313c` | `0x23cc4` | `0x336a0` | `0x31fc4` | `0x32076` |
| `hmon_smoothed_add` | `0x21e3e` | -- | -- | -- | -- | `0x33724` | `0x32048` | -- |
| `diag_pr_adc_avg` | `0x1b150` | `0x2b256` | -- | `0x1b504` | -- | `0x2b78a` | `0x2b1c8` | `0x2ae96` |
<!-- end address_tables.py -->

## The channels in every image

The table-driven images' `adc_read` addresses channel n as the
converter's input (n >> 1) + 4 × (n & 1); the Z3801A's and 3543B's
address the input as the channel itself.  So the same input has
another channel number there, given in parentheses below; the rows are
the table-driven images' channels.  The board files take channel n of
the table-driven images to be the ADC0838's CHn (SNAS531B, Table 2;
`boards/z3805a.toml`, `boards/z3815a.toml`).  On the Z3805A's board
three are buzzed: CH2 to J16 pin 9, the outer oven's readback from the
power-supply board, CH3 to the oscillator connector's oven monitor and
CH6 to the amplifier on the oven supply's shunt (`../bench.md`).

| Channel | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ------: | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| 0 | Temperature | Antenna voltage | Temperature (0) | Temperature | Temperature (0) | 12A | 12B | -- |
| 1 | 5V | 5V | 5V (4) | 5V | 5V (4) | 5V | 5V | 5V |
| 2 | -- | -- | Double oven (1) | Secondary oven | Double oven (1) | 12C | 12C | 15V |
| 3 | Oven | Oven | Oven (5) | Oven | Oven (5) | -12A | -12B | -15V |
| 4 | 15V | 15V | +15V (2) | 15V | +15V (2) | -12C | -12C | 12B |
| 5 | -15V | -15V | -15V (6) | -15V | -15V (6) | -12E | -12D | -12B |
| 6 | Primary oven current | Oscillator current | Oven current (3) | Oscillator current | Oven current (3) | Oscillator current | Oscillator current | -- |
| 7 | Antenna current | Antenna current | -- | Antenna current | -- | Antenna current | Antenna current | -- |

A name is the entry's (`+0x20`), or for the Z3801A and 3543B
`pr_adc_avg`'s; `--` is an entry with no convert routine and an empty
name, or an input nothing reads.  The Z3801A's and 3543B's eighth
step, "Antenna current" (`read_adc_ant_curr`), reads channel 3 again,
the oscillator current's input, into monitor 7, which `adc_average`
does not return.

Besides the monitor, in the 58503A 3704: `:DIAGnostic:TEMPerature?`
reads channel 0; the Oven's and -15V's conversions channel 1
(`hmon_convert_oven`, `hmon_convert_minus_15v`); `oven_warmed_up` and `double_oven_warmed_up`
channel 3 (`0x2233c`, `0x22364`); `:DIAGnostic:ROSCillator:CURRent?`
(`0x2b526`), `diag_cal` (`0x1bf32`), `efc_history_update` (`0x41486`),
`holdover`, `startup_pll` and `pll_normal` (`0x43ae2`, `0x442d8`,
`0x449a0`) channel 6; and `:DIAGnostic:GPSystem:ACURrent?` channel 7.

Channel 2, empty in the 58503A 3704 and 58503B, is the input the
Z3801A and Z3805A read as the double oven.

**Inferred.**  A 58503A, with one oven, leaves that input unread for
that reason.  The Z3817A's "12B" and "-12B" are a second pair of ±12 V
supplies, read through the same scales as its ±15 V pair; what the
letters name is not established.

<!-- address_tables.py hmon_convert_oven hmon_convert_minus_15v diag_cal -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `hmon_convert_oven` | `0x21bc4` | `0x31466` | -- | `0x22f1c` | -- | -- | -- | -- |
| `hmon_convert_minus_15v` | `0x21c26` | `0x314c8` | -- | `0x22f7e` | -- | -- | -- | `0x31eec` |
| `diag_cal` | `0x1befc` | -- | `0x1bbe0` | -- | `0x1bed8` | -- | `0x2bf78` | -- |
<!-- end address_tables.py -->

## The conversions

From `adc_read`'s 8-bit reading; a 5V share is a fresh read of the 5V
channel, not its average:

| Reading | Scale | Routine |
| ------- | ----- | ------- |
| 5V; the 58503B's antenna voltage | × 0.0242 | `hmon_convert_5v`, `read_adc_5v` |
| 15V, +15V, 12A, 12B, 12C | × 0.0763 | `hmon_convert_15v`, `hmon_convert_12v`, `hmon_convert_12b`, `read_adc_p15v` |
| -15V, -12A to -12E | × 0.0438, less the 5V reading × 0.084 | `hmon_convert_minus_15v`, `hmon_convert_minus_12v`, `hmon_convert_minus_12b`, `read_adc_m15v` |
| Oven; double and secondary oven | × 0.0743, less the 5V reading × 0.0472 | `hmon_convert_oven`, `hmon_convert_oven_unused` (the same instructions), `read_adc_oven`, `read_adc_doven` |
| Temperature | × 0.273 | `hmon_convert_temperature`, `read_adc_temp` |
| Oscillator and oven current; antenna current | × 250/255; the Z3815A's oscillator current × 3.9035797, its antenna current × 0.3837; the Z3816A's oscillator current × 4.4890, in double precision | `hmon_convert_oven_current`, `hmon_convert_oscillator_current`, `hmon_convert_antenna_current`, `read_adc_osc_curr`, `read_adc_ant_curr` |

<!-- address_tables.py hmon_convert_temperature hmon_convert_5v hmon_convert_15v hmon_convert_minus_15v hmon_convert_12v hmon_convert_minus_12v hmon_convert_12b hmon_convert_minus_12b hmon_convert_oven hmon_convert_oven_unused hmon_convert_oven_current hmon_convert_oscillator_current hmon_convert_antenna_current read_adc_5v read_adc_p15v read_adc_m15v read_adc_oven read_adc_doven read_adc_osc_curr read_adc_ant_curr -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `hmon_convert_temperature` | `0x21b48` | -- | -- | `0x22ea0` | -- | -- | -- | -- |
| `hmon_convert_5v` | `0x21b62` | `0x31404` | -- | `0x22eba` | -- | `0x334d8` | `0x31dea` | `0x31e56` |
| `hmon_convert_15v` | `0x21c0c` | `0x314ae` | -- | `0x22f64` | -- | -- | -- | `0x31ed2` |
| `hmon_convert_minus_15v` | `0x21c26` | `0x314c8` | -- | `0x22f7e` | -- | -- | -- | `0x31eec` |
| `hmon_convert_12v` | -- | -- | -- | -- | -- | `0x334f2` | `0x31e04` | -- |
| `hmon_convert_minus_12v` | -- | -- | -- | -- | -- | `0x3350c` | `0x31e1e` | -- |
| `hmon_convert_12b` | -- | -- | -- | -- | -- | -- | -- | `0x31e70` |
| `hmon_convert_minus_12b` | -- | -- | -- | -- | -- | -- | -- | `0x31e8a` |
| `hmon_convert_oven` | `0x21bc4` | `0x31466` | -- | `0x22f1c` | -- | -- | -- | -- |
| `hmon_convert_oven_unused` | `0x21b7c` | `0x3141e` | -- | `0x22ed4` | -- | -- | -- | -- |
| `hmon_convert_oven_current` | `0x21c6e` | -- | -- | -- | -- | -- | -- | -- |
| `hmon_convert_oscillator_current` | -- | `0x31510` | -- | `0x22fc6` | -- | `0x33554` | `0x31e66` | -- |
| `hmon_convert_antenna_current` | `0x21c88` | `0x3152a` | -- | `0x22fe0` | -- | `0x3356e` | `0x31e92` | `0x31f34` |
| `read_adc_5v` | -- | -- | `0x1f036` | -- | `0x1f32e` | -- | -- | -- |
| `read_adc_p15v` | -- | -- | `0x1f10e` | -- | `0x1f406` | -- | -- | -- |
| `read_adc_m15v` | -- | -- | `0x1f136` | -- | `0x1f42e` | -- | -- | -- |
| `read_adc_oven` | -- | -- | `0x1f0b6` | -- | `0x1f3ae` | -- | -- | -- |
| `read_adc_doven` | -- | -- | `0x1f05e` | -- | `0x1f356` | -- | -- | -- |
| `read_adc_osc_curr` | -- | -- | `0x1f18e` | -- | `0x1f486` | -- | -- | -- |
| `read_adc_ant_curr` | -- | -- | `0x1f1c2` | -- | `0x1f4ba` | -- | -- | -- |
<!-- end address_tables.py -->

## The supplies

Each supply's report, `hmon_report_range` (in the Z3801A and 3543B,
`hmon_check_supplies` itself), counts consecutive averages outside the
range: past five in a row it logs and prints "%s is out of tolerance,
value: %.2f" and raises the first condition, once; back inside, it
prints "%s is now within tolerance" and raises the second.  The
conditions set and clear a bit of `:STATus:OPERation:HARDware`
(`status_conditions`).  The power-on self-test, `supplies_test`, reads
each channel with a self-test bit once, fresh, against the same range,
and `selftest_power` prints `POWER: ` and the name of each that failed.

| Supply | Images, channel | Range (nominal) | Conditions | Hardware bit | Self-test bit |
| ------ | --------------- | --------------- | ---------- | -----------: | ------------: |
| 5V | all, 1; Z3801A, 3543B, 4 | 4.5 to 5.5 (5) | `0x3e`, `0x3f`; Z3801A, 3543B `0x3a`, `0x3b` | 3 | `0x01` |
| 15V | 3704, 58503B, 1.01.03, 4; Z3801A, 3543B, 2 | 14 to 16 (15) | `0x3a`, `0x3b`; Z3801A, 3543B `0x36`, `0x37` | 1 | `0x02` |
| 15V | Z3817A, 2 | 13.5 to 17.5 (15.5) | `0x3a`, `0x3b` | 1 | `0x02` |
| -15V | 3704, 58503B, 1.01.03, 5; Z3801A, 3543B, 6 | −16 to −14 (−15) | `0x3c`, `0x3d`; Z3801A, 3543B `0x38`, `0x39` | 2 | `0x04` |
| -15V | Z3817A, 3 | −17.5 to −13.5 (−15.5) | `0x3c`, `0x3d` | 2 | `0x04` |
| 12A, 12B | Z3815A, Z3816A, 0 | 11 to 13 (12) | `0x56`, `0x57` | 13 | `0x08` |
| 12B | Z3817A, 4 | 11 to 13 (12) | `0x56`, `0x57` | 13 | `0x20` |
| 12C | Z3815A, Z3816A, 2 | 11 to 13 (12) | `0x3a`, `0x3b` | 1 | `0x02` |
| -12A, -12B | Z3815A, Z3816A, 3 | Z3815A −12.25 to −10.25 (−11.25), Z3816A −12.5 to −10.5 (−11.5) | `0x58`, `0x59` | 14 | `0x10` |
| -12B | Z3817A, 5 | −13 to −11 (−12) | `0x58`, `0x59` | 14 | `0x40` |
| -12C | Z3815A, Z3816A, 4 | as -12A, -12B | `0x3c`, `0x3d` | 2 | `0x04` |
| -12E, -12D | Z3815A, Z3816A, 5 | as -12A, -12B | `0x44`, `0x45` | Z3815A 5; Z3816A none | `0x20` |

The Z3816A's -12D is logged and printed and sets no bit: its
conditions table maps `0x44` and `0x45` to none.

<!-- address_tables.py hmon_report_range hmon_report_tolerance hmon_channel_out_of_range monitor_out_of_range status_conditions supplies_test selftest_power -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `hmon_report_range` | `0x22194` | `0x31930` | -- | `0x233ec` | -- | `0x33a7a` | `0x3239e` | `0x32326` |
| `hmon_report_tolerance` | `0x21f68` | `0x31704` | -- | `0x231c0` | -- | `0x3384e` | `0x32172` | `0x320fa` |
| `hmon_channel_out_of_range` | `0x22104` | `0x318a0` | -- | `0x2335c` | -- | `0x339ea` | `0x3230e` | `0x32296` |
| `monitor_out_of_range` | `0x220ae` | `0x3184a` | `0x22bec` | `0x23306` | `0x23d28` | `0x33994` | `0x322b8` | `0x32240` |
| `status_conditions` | `0x2f516` | `0x3f666` | `0x2e73e` | `0x30fcc` | `0x2f838` | `0x436a0` | `0x3ef8e` | `0x4030e` |
| `supplies_test` | `0x186da` | `0x28798` | `0x1824e` | `0x18a12` | `0x18546` | `0x28d1a` | `0x2874e` | `0x285c0` |
| `selftest_power` | `0x18046` | `0x280da` | `0x17c34` | `0x1837e` | `0x17f2c` | `0x28688` | `0x280c8` | `0x27f76` |
<!-- end address_tables.py -->

## The ovens' and the oscillator's channels

What the readings mean for the ovens, and the warm-up tests that read
them, are in `ovens.md`.

- *Oven*, the 3704's, 58503B's and Z3805A 1.01.03's channel 3, the
  Z3801A's and 3543B's 5: averaged, no report.  Its entry's maximum,
  −2.0, is `oven_warmed_up`'s threshold, and the 3704's
  `double_oven_warmed_up` tests the same; the Z3801A's and 3543B's
  `oven_warmed_up` has −2.0 itself.  Nominal 4.0.
- *Double oven*, the Z3801A's and 3543B's channel 1: averaged, and
  while `outer_oven_enabled` is set, out of tolerance above 6.8, with no
  lower limit, by the supplies' count: "Secondary oven voltage is out
  of tolerance", conditions `0x3e` and `0x3f`, hardware bit 5.  Default
  4.0.  Their `double_oven_warmed_up`, above 1.5, has no caller.
- *Secondary oven*, the Z3805A 1.01.03's channel 2: the Oven's
  conversion, a range up to 6.8 (its minimum −10³⁷) by the supplies'
  report, and a check, `hmon_check_outer_oven`, that lets the report
  run only once 100 of its checks have found `outer_oven_enabled` set
  (`outer_oven_checks`), about 78 s.  Conditions `0x42` and `0x43`,
  hardware bit 5 (`z3805a-1.01.03.md`, "Types").  Nominal 4.0.
- *Oscillator current* and its other names, channel 6, the Z3801A's
  and 3543B's 3, filtered:
  - Z3801A, 3543B "Oven current": no report; default 250.
  - 58503A 3704 "Primary oven current": its check,
    `hmon_check_pll_stage`, lets the report run while the loop is in
    holdover to normal pll; the report, `hmon_report_oven_warm`, holds
    it out of tolerance while `double_oven_warmed_up` is false:
    conditions `0x40` and `0x41`, hardware bit 4, "Oven Supply Exceeds
    Tolerance".  Nominal 250.
  - 58503B, Z3805A 1.01.03: the check and no report, so nothing is
    raised.  Nominal 600.
  - Z3815A, Z3816A: `hmon_smoothed_add`, the check, and the report out
    of tolerance while `oven_warmed_up` is false, which there is the
    channel's average not below its maximum: conditions `0x40` and
    `0x41`, bit 4.  Range −5 to 340 in the Z3815A, −10 to 650 in the
    Z3816A, the limits `hmon_smoothed_add` takes; nominal 250.

  The loop reads its average (`loop.md`, "s, the oscillator current").
- *Temperature*, the 3704's, Z3805A 1.01.03's, Z3801A's and 3543B's
  channel 0: averaged, no report; nominal 25, the Z3801A's and 3543B's
  default 42.  `:DIAGnostic:TEMPerature?` reads it
  (`console.md`, "`:DIAGnostic:TEMPerature?`").
- *Antenna voltage*, the 58503B's channel 0: averaged, no report;
  nominal 5.
- *Antenna current*, channel 7: averaged, no report; nominal 50.

`pr_adc_avg` prints, in the Z3801A and 3543B, seven fixed lines,
channels 0 to 6; in the others each entry with `+0x28` set: the 3704's
all but channels 2 and 7, the 58503B's all but 2, the 1.01.03's all but
7, the Z3815A's and Z3816A's all eight and the Z3817A's 1 to 5.

<!-- address_tables.py oven_warmed_up double_oven_warmed_up hmon_check_outer_oven outer_oven_checks hmon_check_pll_stage hmon_report_oven_warm outer_oven_enabled -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `oven_warmed_up` | `0x2233a` | `0x313da` | `0x230b8` | `0x22e76` | `0x241f4` | `0x33c74` | `0x3256e` | `0x32486` |
| `double_oven_warmed_up` | `0x22362` | -- | `0x23090` | -- | `0x241cc` | -- | -- | `0x31e44` |
| `hmon_check_outer_oven` | -- | -- | -- | `0x2341a` | -- | -- | -- | -- |
| `outer_oven_checks` | -- | `0x102548` | -- | `0x1025a8` | -- | -- | -- | `0x102032` |
| `hmon_check_pll_stage` | `0x221c4` | `0x3195e` | -- | `0x23446` | -- | `0x33aaa` | `0x323ce` | `0x32354` |
| `hmon_report_oven_warm` | `0x221aa` | `0x31946` | -- | `0x23402` | -- | `0x33a90` | `0x323b4` | `0x3233c` |
| `outer_oven_enabled` | `0x101e75` | `0x10255b` | `0x101b6f` | `0x1025bd` | `0x101b71` | `0x1021cf` | `0x10222b` | `0x10203d` |
<!-- end address_tables.py -->

### The antenna current's check

`hmon_check_antenna_current` judges the antenna current's average on
request, never on the monitor's own pass.  Each returns no fault while
`:DIAGnostic:GPSystem:ACURrent`'s alarm (`nv_settings`) is off:

| Image | Fault | Caller |
| ----- | ----- | ------ |
| 58503A 3704 | outside 10 to 200 | none |
| 58503B 1.01.04 | for a VP engine, above 80 or below 5; else `@@Ea`'s antenna sense | `:DIAGnostic:GPSystem:ACURrent:STATe?` |
| Z3805A 1.01.03 | above 90, or below 10 | `:DIAGnostic:GPSystem:ACURrent:STATe?` |
| Z3815A 4010 | below 10 with the switch word's bit 13 set, above 70, or PORTF0 bit 1 clear | `:DIAGnostic:GPSystem:ACURrent:STATe?`, `alarm_operation_update`, `es_error_update` |
| Z3816A 4001 | above 90, or below 10 | `status_summary_update` |
| Z3817A 3752 | never | `:DIAGnostic:GPSystem:ACURrent:STATe?` |

The Z3801A and 3543B have none.

<!-- address_tables.py hmon_check_antenna_current status_summary_update -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `hmon_check_antenna_current` | `0x222f2` | `0x31aa6` | -- | `0x2358e` | -- | `0x33bd8` | `0x324fc` | `0x32482` |
| `status_summary_update` | -- | -- | -- | `0x4703a` | `0x46470` | -- | `0x49f76` | -- |
<!-- end address_tables.py -->

## The 1 PPS and the EFC

- *GPS 1 PPS.*  `gps_pps_check` counts the GPS 1 PPS's pulses on the
  GPT's pulse accumulator: 1 to 3 since the last check, and 8 to 12 over
  each fifth check's gate.  The task counts the passes on which the
  pulse is dead while the GPS reference is valid, and raises GPS 1 PPS
  failure, hardware bit 8 (conditions `0x4a`, `0x4b`; the Z3801A's and
  3543B's `0x44`, `0x45`), past 513 of them, about 5 s, in the Z3801A,
  Z3805A 3543B and 58503A 3704; 2561, about 25 s, in the Z3815A; 12289,
  about 120 s, in the others.
- *Internal 1 PPS.*  `internal_pps_check` wants 1 to 3 of the FPGA's
  counts since the last check; past 717 dead passes, about 7 s, the task
  raises internal reference failure, hardware bit 12 (`0x50`, `0x51`;
  the Z3801A's and 3543B's `0x4a`, `0x4b`).  Both checks' results reach
  the counts through one register (`quirks.md`, "`hmon_task`").
- *The EFC.*  `hmon_check_efc` reports `pll.efc` outside 52428 to
  996132, 5 % to 95 % of 2²⁰, on six checks in a row: "EFC near end of
  range" and hardware bit 6 (`0x46`, `0x47`; the Z3801A's and 3543B's
  `0x40`, `0x41`), cleared at the first check inside.  The 58503B's waits
  for 600 s of uptime and the Z3805A 1.01.03's for `oven_warmup_seconds`,
  and those two and the Z3817A's check, in a user mode,
  `:DIAGnostic:ROSCillator:EFControl:DATA` in place of `pll.efc`.  `efc_clamp`, which the loop calls, raises the EFC at full
  scale, bit 7 (`0x48`, `0x49`; `0x42`, `0x43`).

## Not established

- The unit of the oscillator current (`../hardware-investigations.md`
  item 6).
- What the Oven and double oven channels measure, in volts at the
  oscillator's connector (`../hardware-investigations.md` item 5).
- What the 58503B's antenna voltage channel is wired to.
