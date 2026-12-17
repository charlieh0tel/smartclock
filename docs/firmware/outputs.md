# The pulse, time-tag and output commands

The 59551A of `097-59551-02` adds to the 58503A a programmable pulse
output, time-tag inputs and an IRIG-B output.  What the firmware does
with the commands for them, read in 58503A 3704 unless another image
is named.  Where a routine or label goes by its `names.tsv` name
alone, a table gives every image's address for it
(`make check-address-tables`).

## Present and stubbed in every image

`:SOURce:PULSe`, `:SENSe:DATA`, `:SENSe:TST1` to `TST4` and
`:SOURce:PTIMe:PPS:EDGE` are in every command tree (`../scpi/`), the
Z380x's included, and `:OUTPut:PIN1` to `PIN3`, `PIN6` to `PIN8` and
`PINS` in all but the 58503B's, the Z3805A 1.01.03's and the Z3817A's,
so their presence says nothing about a unit's hardware.

- The programmable pulse stores its settings and drives nothing.  The
  `PERiod` and `CONTinuous:STATe` setters (`0x2da0a`, `0x2da70`) post
  records whose cells are `0x10223e` (period), `0x10223c` (state) and
  `0x10224e` (start); the record's function `pulse_settings_done`
  gathers them and calls `pulse_program`, a bare `rts`.  The same empty
  routine is in every image.
- `:OUTPut:STATe` likewise, in every image: the setting is saved in
  `nv_settings.output_state`, and its descriptor's done hook,
  `output_state_done`, hands it to `output_state_program`, a bare `rts`
  beside the pulse's.  Nothing else reads the setting but its query.
- `:PULSe:REFerence:EDGE`, `:PTIMe:PPS:EDGE` and `:SENSe:TSTn:EDGE`
  store nothing: their queries share the stub `scpi_query_failed`, and
  their setters call `status_report_from(3, value)`, which for some
  values posts message 3 of `status_report_messages`, `Undefined
  header`, and otherwise returns.
- `:OUTPut:PINn:DELay` and `:FREQuency` are stubs: the setters
  (`0x2bf42`, `0x2bfae`) are `moveq #$e0,d0; rts`, and the queries go
  to the same stub.
- `:SENSe:DATA?` (`0x2eb8a`) reads a buffer through `robin_parse`; where
  that buffer is filled was not traced.

<!-- address_tables.py pulse_settings_done pulse_program output_state_done output_state_program scpi_query_failed status_report_from status_report_messages robin_parse -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `pulse_settings_done` | `0x47faa` | `0x4d128` | `0x42b48` | `0x4330c` | `0x42b1c` | `0x4be60` | `0x4646c` | `0x47ca6` |
| `pulse_program` | `0x47fa8` | `0x4d126` | `0x42b46` | `0x4330a` | `0x42b1a` | `0x4be5e` | `0x4646a` | `0x47ca4` |
| `output_state_done` | `0x4800a` | `0x4d188` | `0x42ba8` | `0x4336c` | `0x42b7c` | `0x4bec0` | `0x464cc` | `0x47d06` |
| `output_state_program` | `0x47fa6` | `0x4d124` | `0x42b44` | `0x43308` | `0x42b18` | `0x4be5c` | `0x46468` | `0x47ca2` |
| `scpi_query_failed` | `0x28d70` | `0x38680` | `0x289a2` | `0x2a19e` | `0x29ade` | `0x3bff0` | `0x38fba` | `0x395fa` |
| `status_report_from` | `0x2bcfa` | `0x3bdee` | `0x2adc4` | `0x2d76a` | `0x2bf00` | `0x3fac2` | `0x3b7d8` | `0x3cc46` |
| `status_report_messages` | `0x2bd2a` | `0x3be1e` | `0x2adf4` | `0x2d79a` | `0x2bf30` | `0x3fafe` | `0x3b808` | `0x3cc76` |
| `robin_parse` | `0x2e84a` | `0x3e99a` | `0x2daae` | `0x30300` | `0x2eba8` | `0x4291c` | `0x3e2d2` | `0x3f642` |
<!-- end address_tables.py -->

## What the 58503A drives

- The FPGA at `0x304000` (chip select 5) is the interval counter and
  its interpolator.  Its write routine is `fpga_write`, with five byte
  shadows at `0x1022bb` to `0x1022bf`; the field table `fpga_bit_table`
  has seven fields, none a period or a divider, and every caller is
  the interpolator module (`0x40000` to `0x41000`), the loop's
  interval reads (`0x44fba` to `0x45266`) or a pForth word
  (`0x1b2c4`).
- The latch at `0x300000` (in chip select 5's window with the FPGA,
  `restart.md`, "The chip selects"; shadow `0x100e0e`): a 3-bit
  field the self-test and health code set (`0x186ac`, `0x23b7e`), the
  GPS Lock, Holdover and Alarm lamps, and bits 6 and 7 the front-panel
  code sets (`0x53750`) (`58503a-3704.md`, "The front panel").
- The alarm, besides its lamp: PF5, low while it is on, and bit 2 of
  the FPGA's register 3 (`alarm_outputs_set`; `58503a-3704.md`, "The alarm
  outputs").  The bitstream does not latch that bit: register 3 keeps
  only the sync field, bits 0 and 1, and the bus's bit 2 reaches no
  logic (`58503a-z3801a-trace.md`, "Register port").  The rear-panel
  Alarm jack, J6, follows PF5, 5 V with no alarm, measured on the
  bench 58503A (`../hardware-investigations.md`, item 25).  So does J4
  (OUT A), through FPGA pins 17 and 14 and U17: the FPGA's design
  copies pin 17 to pin 14 (**read**, "The FPGA bitstreams", below), and
  J4 follows PF5, measured (`../hardware-investigations.md`, item 19).
- Bits 4 to 2 of PORTGP, which 3633's DUART initialization writes
  (`0x1d5cc`, with 0) and no 3704 code does (`revisions.md`).  What
  those pins drive was not traced.
- Nothing sets the rate of the 1 PPS.

So no 58503A image drives a second pulse channel, a pulse period or a
time-tag input.  None has a two-second pulse mode either: no `PP2S`,
`ESEC` or option word selects one, and no setting reaches the
hardware.  The Z3815A alone names a PP2S, as a signal its health
monitor watches (bit 0x104 of the table at `0x5964a`; `PP2S Fail`
from `0x3429e`).  Its FPGA, like the 58503B's and the Z3816A's,
pulses P14 (and, in the telecom pair, P28) on alternate seconds, even
with every register left at its reset 0, no write needed
(`fpga-comparison.md`, "The six designs"); whether that is the PP2S
the monitor watches is not traced.

Not traced: the time-code worker's output path (`tcode_request`).

<!-- address_tables.py fpga_write fpga_bit_table alarm_outputs_set tcode_request -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `fpga_write` | `0x40784` | `0x446f8` | `0x40756` | `0x40786` | `0x40756` | `0x4928a` | `0x44092` | `0x451c8` |
| `fpga_bit_table` | `0x413ac` | `0x45aaa` | `0x41322` | `0x41360` | `0x41310` | `0x49eae` | -- | `0x45d7a` |
| `alarm_outputs_set` | `0x40828` | `0x4479c` | -- | -- | -- | -- | -- | -- |
| `tcode_request` | `0x13d28` | `0x23da6` | `0x139f6` | `0x13cf6` | `0x139f6` | `0x23d20` | `0x23b3c` | `0x23cb4` |
<!-- end address_tables.py -->

## The Z3805A's lamps

097-z3801-01 (1-2, 2-9) gives the Z3801A six front-panel lamps: Power,
Enabled, Active, Alarm, GPS Lock and Holdover.  In the Z3805A 3543B
five are bits of the latch at `0x300000` (in chip select 5's window,
`restart.md`, "The chip selects"), which
`leds_update` writes whole at the end of each `pllp_task`
pass, about once a second; Power is not the firmware's.

| Bit | Lamp | Lit while | Query |
| --- | ---- | --------- | ----- |
| 0 | Enabled | `led_enabled` is set | `:LED:ENABled?` |
| 1 | Active | `led_active` is set | `:LED:ACTive?` |
| 2 | Alarm | `led_alarm`, set while `status_summary` is not 0 | `:LED:ALARm?`, `:LED:ALARm:MAJor?` |
| 4 | GPS Lock | `pll.led_gps_lock` | `:LED:GPSLock?` |
| 5 | Holdover | `pll.led_holdover` | `:LED:HOLDover?` |

Bits 3, 6 and 7 drive nothing the firmware names.  The C types
`output_latch` with `lamp_latch_bit` (`common/types/lamp_latch_bit.h`,
the Z3801A 3543's and the Z3805A 3543B's), a member a lamp and
`LAMP_LATCH_ALL` (`0xff`).  The self-test's
`lamp_test` writes `0xff`, then 0, then each bit in turn,
`0x133` ticks apiece, and then `leds_update`: the flashing at power-up
the manual describes (1-8).

- *Enabled and Active* are the user's: `:LED:ENABled` and
  `:LED:ACTive` store them through their setting descriptors, and no
  other code writes them.  They live in `retained_block`, which
  `pllp_task` copies to battery-backed RAM (`loop.md`'s table of
  3704's, +4 and +5).
- *GPS Lock* follows the loop's stage (`pll_stage_status`, through
  the table at `0x4654a`): lit on entering startup PLL (5) or
  normal PLL (6), with log event 6 and status condition `0x1a`;
  cleared, with condition `0x1b`, on entering power-up, power-up
  recovery, holdover, holdover recovery, diagnostic or fatal error.
  Idle leaves it as it is.
- *Holdover* likewise (table `0x465ca`): lit on entering holdover (3)
  or holdover recovery (4), with condition `0x2a` (`0x28` if holdover
  is manual) or `0x2c`; cleared in every other stage but idle.
- *Alarm* is lit while any of `status_summary`'s six bits is, which
  `status_summary_update` recomputes each pass from the
  `:STATus:OPERation:HARDware` condition, so it goes out when the
  condition does:

  | Summary bit | From |
  | ----------- | ---- |
  | 1 | hardware bit 0, self-test failure |
  | 2 | hardware bits 1 to 3: the +15 V, −15 V and +5 V supplies |
  | 4 | hardware bit 7, the EFC at full scale |
  | 8 | hardware bits 8 and 9, GPS 1 PPS failure and GPS failure |
  | `0x10` | hardware bit 12, internal reference failure |
  | `0x20` | the holdover duration past `:ROSCillator:HOLDover:DURation:STATus:THReshold` |

  The oven supplies (bits 4 and 5), the EFC near full scale (bit 6)
  and the time-interval and EEPROM events (bits 10 and 11) do not
  light it.  The `es` message carries the summary byte
  (`es_build`).  `:LED:ALARm:USER`, which 097-z3801-01 (4-5) says
  chooses the alarm's conditions, does nothing here: its setter
  and query (`0x2d996`, `0x2d99a`) are `moveq #$e0,d0; rts`, the same stub as
  `:OUTPut:PINn:DELay`'s above, and `:LED:ALARm:MINor?` fails.
- `:LED:TMHValid?` answers `pll.led_tmh_valid`, which no code writes:
  always 0.

The last summary bit's flag, `holdover_duration_exceeded`, is set by `holdover` and
`holdover_recovery` once `pll.holdover_duration` passes the threshold,
with condition `0x2e` (`:STATus:OPERation:HOLDover` bit 3, "Exceeding
User-Threshold"), and cleared on regaining lock.  With it,
`pwma_force_level` forces the PWMA pin low, and releases it on lock,
as `loop.md` records for 3704; what the pin drives was not traced.
`:ROSCillator:HOLDover:DURation:STATus:THReshold:EXCeeded?` returns
the flag.

The hardware register's bits are set and cleared by conditions `0x34`
to `0x4b` of `status_conditions`, a pair for each bit (bits 10 and 11
by one event each), in the order 097-59551-02 (5-38) gives the
58503A's.  The health monitor's messages confirm three: `6`/`7` with
"15V is out of tolerance" and "now within tolerance" on bit 1, `8`/`9`
with "-15V" on bit 2, and `>` with "Secondary oven voltage is out of
tolerance" on bit 5, which the 58503A's list leaves out.

A Z3805A has a rear-panel TTL alarm output.  097-58503-12 (2-11) says the 58503B's, a TTL open
collector, "goes on and off with the Alarm indicator"; if the
Z3805A's does too, it hangs off latch bit 2 in hardware, since no
code drives a pin from `status_summary` but the latch.  The other
pins the firmware drives: PWMA, which follows the holdover threshold
alone; the DUART's OP2, the board's heartbeat LED (below); and OP7, set on a self-test failure by six
`_with_lamp` routines that `selftest_print_failure` runs at power-up
(`duart_output_bits`).  Which one
the connector is needs the board or a unit.

<!-- address_tables.py leds_update led_enabled led_active led_alarm lamp_test retained_block pll_stage_status status_summary_update holdover_duration_exceeded duart_output_bits -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `leds_update` | -- | -- | `0x464a8` | -- | `0x464de` | -- | -- | -- |
| `led_enabled` | `0x102187` | `0x1028bd` | `0x101e73` | `0x10291f` | `0x101e75` | `0x10255b` | `0x102539` | `0x1023b9` |
| `led_active` | `0x102186` | `0x1028bc` | `0x101e72` | `0x10291e` | `0x101e74` | `0x10255a` | `0x102538` | `0x1023b8` |
| `led_alarm` | `0x102184` | `0x1028ba` | `0x101e70` | `0x10291c` | `0x101e72` | `0x102558` | `0x102536` | `0x1023b6` |
| `lamp_test` | `0x18664` | `0x286f8` | `0x181f6` | `0x1899c` | `0x184ee` | `0x28ca6` | `0x286d2` | `0x2854a` |
| `retained_block` | `0x102182` | `0x1028b8` | `0x101e6e` | `0x10291a` | `0x101e70` | `0x102556` | `0x102534` | `0x1023b4` |
| `pll_stage_status` | `0x466c4` | `0x4b76a` | `0x464ee` | `0x470a8` | `0x46524` | `0x4fe02` | `0x4a018` | `0x4ba32` |
| `status_summary_update` | -- | -- | -- | `0x4703a` | `0x46470` | -- | `0x49f76` | -- |
| `holdover_duration_exceeded` | `0x10219a` | `0x1028d4` | `0x101e86` | `0x102936` | `0x101e88` | `0x10256e` | `0x10254c` | `0x1023d0` |
| `duart_output_bits` | `0x1df78` | -- | `0x1de2e` | `0x1e212` | `0x1e126` | `0x2e84c` | `0x2d5ce` | `0x2d14a` |
<!-- end address_tables.py -->

### The heartbeat

One LED of the bank on a Z3805A's board is a heartbeat; on the bench
58503A's it is OP2, green, measured (`../hardware-investigations.md`
item 17).  Every image times it the same way: `hmon_task` counts
its passes, one every ten 1024 Hz ticks (`restart.md`), and every
`0x70`, about 1.09 s, flips one output bit, so the LED changes state
about every 1.1 s.  All but the 58503B flip a DUART output bit through
the output-port routine (`duart_output_bits`).  The 58503B has no DUART: its CS8, at `0x200000`, is an 8-bit select
synchronous on ECLK (`chip-selects.md`, "58503B 1.01.04"), a 6800-bus
part's timing, and its serial interrupt's message at `0x2d64c` is
"ACIA isr signaling SIG_SIQ" (**inferred**: an ACIA).  It flips bit 3 of the latch at
`0x300000` instead: `0x3353e` passes mask 8 to `board_leds_change`,
which keeps bits 3 and 4 of it (`0x18`) and calls `latch_bits_write`,
which clears the
mask's bits in the latch's copy at `0x10119e`, sets the given ones and
writes the copy to `0x300000` (or, while `diag_tmode_state` is set,
`diag_tmode_data`).  The bit differs by generation:

| Images | Bit | Toggle |
| ------ | --- | ------ |
| 58503A 3704; Z3801A 3543; Z3805A 3543B | OP2 (mask 4) | `0x23c22`, `0x2372e`, `0x2486a` |
| 58503B 1.01.04 | latch `0x300000` bit 3 (mask 8) | `0x3353e` |
| Z3815A 4010, Z3816A 4001 | OP6 (mask `0x40`) | `0x36cfc`, `0x33e5e` |

A stopped or steady heartbeat points at `hmon` having stopped, or at the LED's own circuit.

<!-- address_tables.py board_leds_change latch_bits_write diag_tmode_state diag_tmode_data -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `board_leds_change` | `0x137a4` | `0x2379e` | -- | `0x136f4` | -- | `0x2379c` | `0x235b8` | `0x23730` |
| `latch_bits_write` | `0x13702` | `0x236fc` | -- | `0x13652` | -- | `0x236f6` | -- | `0x2368e` |
| `diag_tmode_state` | `0x101e76` | `0x10255c` | -- | `0x1025be` | -- | `0x1021d0` | `0x10222c` | `0x10203e` |
| `diag_tmode_data` | `0x101e77` | `0x10255d` | -- | `0x1025bf` | -- | `0x1021d2` | `0x10222e` | `0x10203f` |
<!-- end address_tables.py -->

### The rest of the bank

The bank on a Z3805A's board is six LEDs, and the DUART's output
port has six general-purpose bits, OP2 to OP7: `duart_init` clears
the OPCR, so none carries a counter or a status, and
`duart_output_bits` masks with `0xfc`.  The power-on code uses them
as a self-test display.  The output port register (OPR) holds "the
complement of the logic levels output at the output port pins"
(MC68681 data sheet, 4.2.12), so setting a bit (`SOPBC`, `0x20001d`)
drives the pin low and resetting it (`ROPBC`, `0x20001f`) drives it
high.  The code reads as if an LED lights on a high pin.  `smartclock.h`'s
`board_led` names the bits, which `duart_output_bits` takes:

| Bit | Lit when | Written at (Z3805A) |
| --- | -------- | ------------------- |
| OP2 | the heartbeat, flipping | `hmon_task` (`0x2487a`) |
| OP3 | the boot code entered the installer, the flash checksums or vector 43 having sent it there | `0x754`, right after the reset code's `SOPBC = 0xff` at `0x746` |
| OP4 | the reset code's CPU test failed (`0x100c24`) | `0x147b8`; the boot code's at `0x8f4` |
| OP5 | its RAM test failed (`0x100c26`) | `0x148ee`; `0xa2a` |
| OP6 | its DUART test failed, `duart_early_init`'s IVR and loopback checks (`0x100c2e`); at power-up, `duart_test` through `selftest_uart_with_lamp` | `0x1490c`; `0xa48`; `0x18d5e` |
| OP7 | a QSPI, FPGA, interpolator, internal-reference, GPS or supplies test failed at power-up, through the `selftest_*_with_lamp` routines in `selftest_print_failure`'s table (`structures.md`, "The self-tests' results") | `0x18cb6`, `0x18cda`, `0x18d06`, `0x18d30`, `0x18d84`, `0x18daa` |

Reset sets every bit, `SOPBC = 0xff`, and each failed test resets its
own and records it in a mask (`0x100c30`; the boot code's
`0x10ab2e`), which `duart_init` writes back whole (`ROPBC` the mask,
`SOPBC` its complement), so a failure stays lit after start-up.  A
hardware reset clears the OPR, which drives every pin high until the
reset code runs: all six would light for a moment at power-on.  The
Z3805A 3543B's installer writes the port in two places.  Its kernel's
start (`installer_kernel_init`, the call at `0x102854`) runs DUART
channel B's device init (`0x1033b0`, the I/O table's first entry),
which copies the boot code's mask at `0x10ab2e` into
`installer_duart_shadow` (`+0x0b`) and writes it as
`duart_init` does (`0x1034a0` to `0x1034b8`); then
`installer_root_task` resets OP2 with
`installer_duart_output_bits`, which nothing else calls.
Entered from the reset code's failure branches (`0x746`), the mask
holds OP3 and the boot code's failed tests (`0x75c`, `0x8fc`, `0xa32`,
`0xa50`), so those and OP2 stay lit and the other bits go out.
Entered through `0xa58`, trap #11 from a primary, the unpacker writes
nothing at `0x10ab2e` (it fills `0x100400` to `0x10aad2`, `restart.md`, "Forced installer
entry with an unusable primary"),
so the mask is the byte the primary left there, which was not traced.
OP0 and OP1, which the two routines `duart_op0_set` and
`duart_op1_set` drive, have no callers.

The 58503A (3633, 3704) and Z3801A write the same values at matching
places.  The 58503B, Z3815A and Z3816A do not: the last two write
OP7 at three places of their own (`0x24e24`, `0x2495c` and on), and
their bank was not traced.  On the bench 58503A (58503-60001 Rev C)
the six LEDs are OP2 to OP7, OP2 nearest the middle of the board
and OP7 nearest its edge, measured on
2026-11-21 (`../hardware-investigations.md` item 17): OP2 green, the
rest red, each lit by a high pin, as inferred above.

<!-- address_tables.py installer_duart_shadow installer_root_task installer_duart_output_bits -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `installer_duart_shadow` | `0x10adfa` | `0x10aed0` | `0x10ad40` | `0x10ad40` | `0x10ad40` | `0x10aed0` | -- | `0x10aed0` |
| `installer_root_task` | `installer::0x100d3e` | `installer::0x100d3e` | `installer::0x100d40` | `installer::0x100d40` | `installer::0x100d40` | `installer::0x100d3e` | `installer::0x100d3a` | `installer::0x100d3e` |
| `installer_duart_output_bits` | `installer::0x1039b4` | -- | `installer::0x1039e0` | `installer::0x1039e0` | `installer::0x1039e0` | -- | -- | -- |
<!-- end address_tables.py -->

## The FPGA bitstreams

Every image carries two 3860-byte blocks, each starting `ff 20 07 86`,
the header and length count of a Xilinx XC3000-family bitstream.  In
the Z3805A, the loader `fpga_program` takes an index and reads that entry
of the table `fpga_configurations`, after a byte that
is the highest index it takes, 1 (`0x22dbc`; the check at `0x23984`
and `0x1891c` is the same).  Each entry is a start and an end address
(`0x22e94` to `0x22ea0`).  The table holds one entry, `0x20f18` to
`0x21e2c`, which is the first bitstream; an index of 1 would read its
entry from the second block's first bytes.  `fpga_setup`
loads index 0, `FPGA_CONFIGURATION_COUNTER` (`smartclock.h`), and
keeps it at `0x102533`, `pll.fpga_configuration`; `counter_reset`
calls it, from `pllp_task` in the power-up stage
(`0x476a6`) and `pll_reference_check` (`0x46222`).  The loader's only
other caller, `0x18938`, reloads that stored index.  The loader drives PROGRAM with
PORTE bit 6, reads INIT on `0xfff90c` bit 3, PACTL's PCLKS, and reads
DONE on PORTF bit 3 (`0x22e6e`, `0x22f40`), which it drives low while
it waits for INIT (`0x22dea` to `0x22e44`).  The names file labels
the first block `fpga_bitstream`, `uint8_t[3860]`.  The second
block starts right after the table, at `0x21e36`.  No table entry
points to it, but `fpga_verify_chip` reads it from 5 bytes in,
`fpga_readback_mask`, past its 40-bit header
(`fpga_readback_mask_header`), as the mask its readback is compared
under (`structures.md`, "ROM tables").  That it is the same in every
image fits a mask, which belongs to the part rather than the design.

Copies of the six designs, and how they are decoded and simulated,
are `fpga-toolchain.md`'s.

| Image | First bitstream | SHA-256 | Second block |
| ----- | ------------ | ---- | ------------- |
| 58503A 3704 | `0x1fd16` | `b9fcb082` | `0x20c34`, `d64b97e1` |
| Z3801A 3543 | `0x1fddc` | `b9fcb082` | `0x20cfa`, `d64b97e1` |
| Z3805A 3543B | `0x20f18` | `aa4750d3` | `0x21e36`, `d64b97e1` |
| Z3805A 1.01.03 | `0x21044` | `aa4750d3` | `0x21f62`, `d64b97e1` |
| 58503B 1.01.04 | `0x2f5a8` | `f095d6b5` | `0x304c6`, `d64b97e1` |
| Z3815A 4010 | `0x316a6` | `3402456a` | `0x325c4`, `d64b97e1` |
| Z3816A 4001 | `0x2ffb8` | `0bb50333` | `0x30ed6`, `d64b97e1` |
| Z3817A 3752 | `0x2ffe4` | `4dc3aa57` | `0x30f02`, `d64b97e1` |

The second block is the same in all nine.  The first comes in six
designs:
- The 58503A and the Z3801A share one, byte for byte, and the Z3805A
  3543B and 1.01.03 another.
- The Z3805A's differs from it in 1868 of 3860 bytes, the 58503B's in
  2347, the Z3816A's in 3315 and the Z3815A's in 3392.
- The Z3815A's and the Z3816A's differ from each other in 1686.
- The Z3817A's differs from the 58503A's in 3310 bytes and from the
  58503B's, the nearest, in 3292.

The Z3817A's `fpga_program` is the Z3805A's instruction for
instruction, at its own addresses: its `fpga_configurations` holds
the count 1 then one entry, `0x2ffe4` to `0x30ef8`, and it
prints the same messages.  It differs in three places: it sets PORTF
bit 6 alone where the Z3805A sets bits 7 and 6 (`0x326f6`), its
transfers hand the QSPI routines a first argument of `0xc` and `0x10`
where the Z3805A's hand 6 and 9 (`0x327d0`, `0x327f4`, `0x3280e`,
`0x32830`; what the argument selects was not traced), and the flag it
holds while it loads is `fpga_programming`.

The Z3805A 1.01.03's `fpga_program` is the Z3805A 3543B's too, at
its own addresses: its `fpga_configurations` holds the count 1 then
one entry, `0x21044` to `0x21f58`.  Its one difference but addresses
is the Z3817A's: it sets PORTF bit 6 alone (`0x2388a`); its QSPI
arguments are the 3543B's 6 and 9.

<!-- address_tables.py fpga_setup fpga_program fpga_configurations fpga_readback_mask counter_reset fpga_programming -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `fpga_setup` | `0x225aa` | `0x31d34` | `0x21c34` | `0x23820` | `0x22d70` | `0x350de` | `0x327b0` | `0x3268c` |
| `fpga_program` | `0x225de` | `0x31d68` | `0x21c68` | `0x23854` | `0x22da4` | `0x35112` | `0x327e4` | `0x326c0` |
| `fpga_configurations` | `0x20c2a` | `0x304bc` | `0x20cf0` | `0x21f58` | `0x21e2c` | `0x325ba` | `0x30ecc` | `0x30ef8` |
| `fpga_readback_mask` | `0x20c39` | `0x304cb` | `0x20cff` | `0x21f67` | `0x21e3b` | `0x325c9` | `0x30edb` | `0x30f07` |
| `counter_reset` | `0x23d80` | `0x33682` | `0x2383a` | `0x251a0` | `0x24976` | `0x36e76` | `0x33fb4` | `0x34516` |
| `fpga_programming` | `0x101e70` | `0x102556` | `0x101b6a` | `0x1025b8` | `0x101b6c` | `0x1021ca` | `0x102226` | `0x102038` |
<!-- end address_tables.py -->

`cargo test -p smartclock-cli --test fpga_bitstreams` checks the
offsets, the hashes (their first four bytes) and the byte differences
against the images and the bitstream files.

Which pins or registers a difference touches cannot be read from the
bytes.

The CPU code around the FPGA is the same in the Z3805A and the Z3801A:
- the writes to the FPGA at `0x304000`;
- the latch at `0x300000` (`0x184f8` to `0x1851e`, `0x4651c`);
- the GPT setup (`0x12050` to `0x120b2`), apart from CFORC.

The Z3805A alone has a second output-compare timer, OC4 (`0x1406a` to
`0x1412c`).  It drives no pin: TCTL1 is cleared and PGP6 is an input.
No image has a command, option or model check that enables a pulse
output.

Decoded with the XC3000 viewer (`fpga-toolchain.md`, "The decoder") and its PLCC84
pinout, the 58503A's and the Z3805A's designs set the same I/O blocks
on every pin but six (`tools/fpga/ref/58503a-z3801a.tilediff`'s `iob`
lines): P14 and P45, below, and the bus's P71, P70, P67 and P65, whose
output registers take AL.X and AL.Y the other way round, as AL's two
outputs are exchanged in the 58503A's logic.  "Registered" means the output passes through
the I/O block's flip-flop, "unregistered" that it does not; either way
the pin is the FPGA's, not a jack's, and a jack is reached through the
board's drivers.

| Pin | 58503A and Z3801A | Z3805A |
| --- | ----------------- | ------ |
| P14 | output, unregistered, from P17 | output, registered, fast slew, from EI.Y |
| P45 | unused: no I/O block configured | output, registered, fast slew, from EI.Y |

So P14 differs in what it carries, not only in its register and slew:
the 58503A's passes P17's input straight through, the Z3805A's is the
divider's 1 PPS (`z3805a-trace.md`, "The 1 PPS divider").

The viewer also reports a bad clock-line multiplexer setting
("111111") on the Z3805A design's top-left, bottom-left and left-upper
clock lines, and the 58503A's top-left.  The setting is not bad: it is
these lines' clock taken straight from the global clock buffer
(`fpga-toolchain.md`, "Die-edge clock lines"), and the two lines only the Z3805A uses clock its
P14 and P45.

On the board (`../hardware-investigations.md`, item 19), pin 14
drives J4 (OUT A) through U17 and pin 83 drives J5 (OUT B) through
U18, measured on the Z3805A.  On the 58503A J4 follows PF5, the
alarm, measured end to end, by way of pin 17's copy on pin 14: J4
carries the alarm, not a second 1 PPS.  With the Z3805A's design
loaded in the 58503A, J4 gives the 1 PPS, measured
(`../58503a-second-1pps.md`).  Pin 14 itself was not probed.
Where pins 45, 78 and 84 go is open.

The designs are traced one file each: `z3805a-trace.md` (the Z3805A,
the reference), `58503a-z3801a-trace.md`, `58503b-trace.md`,
`z3815a-trace.md`, `z3816a-trace.md` and `z3817a-trace.md`.

### The bus pins

The bus is not on D0 to D7: it has six of them (D1 to D6, P70 to P58)
and P59 and P71 (RDY/BUSY) in place of D0 (P72) and D7 (P56).  That is
consistent.  The firmware's loader, `fpga_program`, shifts the bitstream out through the QSPI
(devices 6 and 9, `structures.md`, "The QSPI's devices") with PROGRAM,
INIT and DONE on the CPU's pins ("The FPGA bitstreams", above): slave
serial mode's interface (**inferred**; the mode pins are the board's),
in which only DIN, D0, carries configuration data (7-40); D1 to D7 and RDY/BUSY are ordinary I/O after
configuration, and a bus may use any pins.  D0 itself, P72, is an
output after configuration (AH.X), on the line that carried DIN.
