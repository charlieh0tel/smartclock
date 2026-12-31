# How the Z3817A 3752's C was written

The waves that wrote the Z3817A 3752's C, 2026-11-11 to 2026-11-13
([`PLAN.md`](../../PLAN.md), "The firmware in C"): how the C the export
needed was copied and the rest written before the image joined
`common/`, the join, and what the function check found and how each
was fixed; and the image's runs in the emulator, from 2026-11-11.
[`firmware/z3817a-3752.md`](../firmware/z3817a-3752.md) says what holds
now; **read**, **inferred**, **emulated** and **bench** mark what they
mark there.

Its names are as of 2026-12-13, when it moved here, and are not renamed
after.

## The export and the checks

The image shares `common/` since the join ("Joining `common/`", below).
Until then its export took `headers=` in place of the first
`rewritten=`, which had the export include common/'s headers and its
bindings, which bind the register routines its readings call, and none
of its C.  The C the export needed written by hand to compile was
copied into the image's own folder, as the Z3815A's first export copied
its base's: `os.c`,
`installer/installer_os.c`, `installer/installer_math.c`, `math.c`,
`pps.c` and parts of `console.c`, `scpi_convert.c` and `clock.c`, each
the same code in both images, from `common/` or the Z3815A's
`rewritten/`; `pps.c`'s `pps_interrupt`, the Z3815A's but for the
FPGA's seconds phase pulse; and `duartb.c`'s
`duartb_transmit_interrupt`, the image's own.  More copies followed
where the function check found the decompiler's C wrong ("The function
check"); the join dropped each copy of what `common/` defines.
`bindings/` holds the Z3815A's `clock_record_derive` and SCI token
bindings.  `make check-common` does not count an image that takes
`common/`'s headers alone as one sharing it.

Toward the link check, the eighth wave copied, from the bases'
`rewritten/` rather than `common/`, each function `make report-link
IMAGE=z3817a-3752` listed that a base carries identical or relocated
and writes by hand, `common/` not defining it: the Z3815A's where it
carries the function, else the 58503A's or the Z3805A's, each into the
file of its base's name with the static helpers, constants and types
of that file it uses, in groups, an export each: first the SCPI
handlers and engine, the primary's and the installer's; then the
loop's and the GPS task's, with the clock and calendar; then the rest,
the services, devices, self-test and console.  Each new file's head
says whose it is; its comments' addresses were moved to this image's
by the diffs, but where a comment names another image's code, and the
two log formats `log_read` knows by address are this image's strings
(`log.c`).  Left out, with what made each fail to compile or disagree:
the Z3815A's port layer (its `scpi.h`: `scpi_input_source`, the SCI
session's port numbers and objects), which this image's ports, SCPI
and pForth on the SCI alone, do not share (`z3817a-3752.md`, "The ports"); the Z3815A's
own constants (`records.h`'s tag and revision, `startup.h`, `gps.h`);
RAM the names do not label here, enumerations this image's
`smartclock.h` does not have, and fields its records lay otherwise;
the Z3815A's pForth word table; and, by the function check,
`fpga_set_bit` and `fpga_set_field`, whose table of the FPGA's bits is
not this image's (a call writes `0x03` to `0x304000` where the image
writes `0x40`), with `selftest_fpga_with_lamp`, `idn_model_default`,
the image's own model, `status_preset_done`, `sci_scpi_session_close`
and `gps_print_instrument_state`.  Of what `make report-link
IMAGE=z3817a-3752` still lists, most is `common/`'s, identical or
relocated against the Z3805A as in each image that shares it
([`diff/z3817a-3752-vs-z3805a-3543b.tsv`](../firmware/diff/z3817a-3752-vs-z3805a-3543b.tsv)),
which joining `common/` would cover; the rest is the above, the
functions changed from every base, and the new.

The ninth wave typed and named this image's own versions of what had
kept those copies out, never the Z3815A's.  First the services and
devices.  The image's own headers: `records.h` (the NV records' tag,
`"M1"`, the revision, `"3752"`, and the default model, `"Z3817A"`,
`0x43e76`), `gps.h` (the channels and an angle's text), `pll.h` (the
EFC history's 32 entries) and `startup.h` (`gpt_init`'s body, the
Z3815A's).  In the types, `gps_framing_state` is the Oncore framer's,
the 58503A's, where the Z3815A's NMEA framer's stood, and
`gps_statistics` the image's own, eight bytes longer, by
`gps_print_process_monitor` (`0x53666`) and `gps_receive`'s counts
(`0x522e0`, `0x5227c`, `0x52330`).  Hand rows label the RAM the copies
reach (the loop's `pll_scpi_` cells, `task_scpi`, the lamps' bytes,
`gps_response_buffer` and its framer's state, the GPS diagnostic counts,
`diag_tmode_data`, `es_length` and `es_enabled`) and the ROM
(`io_table_defaults`, `oncore_receiver_id_lines`,
`satellite_status_blank_entry`, `selftest_table` and three setting
descriptors); name `gps_receive` (`0x521f8`) and
`hmon_check_antenna_current` (`0x32482`), which returns 0, the image
having no antenna current channel; and put `selftest_begin` and
`selftest_end` where `selftest_execute` calls them (`0x2836e`,
`0x28382`), the seeding having put the first's name on the second of
two routines of the same bytes.  Some copies are this image's code
under the Z3815A's names, written as the image's: the self-test
image_diff pairs with the Z3815A's interpolator test is the internal
reference's (`selftest_internal_reference`, `0x278cc`, and its
power-up check, `0x28b80`, hand rows renaming both); `drtb_async_allow`
(`0x2d006`) resets the DUART's output port bit 0 where the Z3815A's
same bytes write RAM; `duartb_settings_preset` presets the SCI's
settings, and the restrict routines read a relic of the Z3815A's
channel B record after them (`duartb_settings`, `0x1024a6`), which
nothing fills; `s3_test_mode_set` turns the puck's corrections on
(`0x337f2`); the primary's latch writers write `output_latch`'s high
byte alone, as the 58503A's 8-bit latch, where the installer writes
the word; and the power-up checks' table and the pForth words' are this
image's, read from ROM (`0x286fa`, `0x2c42c`).  `gps_command_send` and
`gps_diag_sequence` were left the decompiler's, their codes the
Z3815A's in these types (below, the tenth wave).

Then the port layer and the SCPI handlers.  The image's own `scpi.h`,
as each image keeps its own `qspi_device`, holds its SCI-only port
layer: one session, its object at `0x3991a` (`console_port_read`, its
method table at `0x398d6`, the prompts), which `scpi_console_port` and
`sci_scpi_port` both return; one port number, `SCPI_PORT_SCI`, 1, the
one case of each switch (`0x39958` to `0x39a80`), the installer's too;
and the request source every command gives, `REQUEST_SOURCE_SCI`, 1,
which `scpi_input_source` (`0x39ac0`, named by a hand row) returns
whatever the input, and which `status_report_from` reports, with
`REQUEST_SOURCE_STARTUP`, through `sci_scpi_status_report`, the others
not at all (`0x3cc5e`).  Hand rows label the session's cells, the
Z3815A's sessions' layout (`scpi_echo_text`, `port_error_reports`,
`scpi_echo_length`, `scpi_status_model`), and the installer's two the
seeding left out.  The port layer's routines, the 58503A's on port 1,
and `status_init` and `port_status_model` are written by hand
(`scpi_port.c`, `status.c`), and every carried SCPI handler that
reports, requests or answers for its source is copied on them;
`scpi_format_response` clears its echo count by the source from the
byte before `scpi_echo_length`, the Z3815A's two counts' base
(`0x391ce`), and `status_preset_done` restores for
`REQUEST_SOURCE_STARTUP` (`0x48720`), as the 58503A's and the Z3815A's
do, with the 58503A's tables (`0x40244` to `0x4026a`), both of which
image_diff's masking had passed as the Z3815A's C, which then restored
for `REQUEST_SOURCE_SCPI`.

Last the FPGA's bits.  `fpga_bit_table` (`0x45d7a`, a hand row) is
read from ROM and typed as this image's own `fpga_bit_index`, five
entries, none of the other images' shared prefix: the preset, the read
address, the sync field, register 4's start select and register 1's
bit 0, which this FPGA does not keep (`z3817a-3752.md`, "P84, register 4 and the status
bits"); `fpga.c` keeps it as `fpga_bits`, which `fpga_read`,
`fpga_set_bit` and `fpga_set_field` take, and `fconf_regs` is five
bytes, `counter_load_registers` writing the configuration's four.  The
function check gives `fpga_set_bit`'s and `fpga_set_field`'s bit the
table's five values (`function_check.py`'s `IMAGE_IN_RANGE`), where
`IN_RANGE` gives the Z3805A's six.

The tenth wave typed this image's own request codes, where the
Z3815A's GT-74 codes stood: `gps_request_code` is the 58503A's one
higher from `0x36`, `@@Sz` there, so that its second `@@Ea` and `@@Ar`
are `0x37` and `0x38`; its steps (`gps_console_request`, `0x53128`) the
58503A's but that the survey's stop clears `field_577` too and a step of
its own sets it (`0x4a`), so that the PPS check and the steps after it
are two higher, and that the `@@Cj` parse has none; its scripts the
58503A's entry for entry, `0x53` to `0x66` (`oncore/z3817a-3752.txt`).
Hand rows name `gps_script_lookup` (`0x52918`), the scripts, and
`gps_script_message` and `gps_script_none` (`0x575cc`, `0x575d4`).  On
them `gps_command_send` and `gps_diag_sequence`, the Z3815A's, are
copied back, and `gps_script_lookup` is the 58503A's.

Then the functions the join will not cover: of what `make report-link
IMAGE=z3817a-3752` lists, those changed from every base, the new, and
those `common/` defines but which do not fit here.  Each was copied
from the base whose hand-written copy is closest, the Z3815A's or, for
the GPS task and its screen, whose Oncore code this image's is, the
58503A's, and then written as this image's where its code differs, or
written from the decompiler where no base has it; what does not agree
stays the decompiler's.  First the GPS task, its screen and the SCI's
port handlers, then the loop's, the services' and the devices'; the
types and names they needed:

- `gps.engine`'s bits are this image's (`gps_engine_bit`):
  `gps_receiver_abilities_update` (`0x56e2a`, a hand row), from the
  receiver ID, gives an engine whose model number starts with an R Time
  RAIM and bit 3 (`GPS_ENGINE_UT_PLUS`) whatever its options, and any
  other bit 6 and the 58503A's tests, Time RAIM for an I in its options
  and software 8.4 (bit 2); an `@@Ea` sets bit 7, the 58503A's bit 5.
  Hand rows name the decoders by their message table entries, where the
  seeding had put the 58503A's `@@Bn` decoder's name on `@@Cj`'s
  (`oncore_receiver_id_message`, `0x56cf6`; `oncore_traim_message` and
  `oncore_traim_8_message`, `0x56c04` and `0x56c76`, which also make the
  alarm limit 10 ns and note the time; `oncore_power_on_failure_message`,
  `0x56ce8`), and the filters, `@@Fa`'s at `0x56f18` and the second
  `@@Ar`'s, `oncore_filter_software_8_4`, at `0x56fbc`, which the
  seeding and the ninth wave had named for `@@Fa`'s.
- `gps_response_decode` (`0x571a0`) looks the response up itself,
  counting one not in the table, and marks each message heard
  (`gps_echo_mark`); `gps_request_admitted` takes from senders 1 to 3
  only the codes in its list (`gps_admitted_requests`, `0x53e84`);
  `gps_message_supported` tests a constant where the Z3815A's waits for
  the receiver's ID (`0x56fe4`); `gps_strength_bits` has the 58503A's
  thresholds.
- `:DIAGnostic:ROSCillator:LTIMe` is this image's own: `INIT` and `MAX`
  set the loop's initial and largest time constants
  (`initial_loop_time`, `0x1023c8`, where `pll.loop_time_constant`
  starts, the other images' 150 s, and `max_loop_time`), each done hook
  keeping the two and the ramped constant in order
  (`initial_loop_time_hold`, `initial_loop_time_done` and
  `max_loop_time_done`, `0x4ae34` to `0x4aeb8`), and `DATA?` answers the
  ramped constant.  `:DIAGnostic:ROSCillator:TCO` sets the temperature
  coefficients by index, and `:TYPE` the oscillator's kind, whose done
  hook (`oscillator_type_done`, `0x419f4`) takes the EFC calibration's
  defaults afresh for it (`efc_calibration_defaults`, by the kind where
  the Z3815A's goes by the switch word's bit 12) and saves the block,
  reporting a failed save for its source, its second argument as every
  descriptor's hook's (`0x41a06`).
- `:DIAGnostic:REFerence:CPORt` and `:STATus?` are written with the
  routines that switch the reference (`timeref_switch`,
  `timeref_select_apply`, `timeref_switch_request`).
- Holdover keeps one TI statistic, the largest magnitude
  (`holdover_ti_largest`, `0x10258c`), where the other images'
  `holdover_steering` also sums the readings.
- The health monitor's warm-up: `oscillator_ready`, `oven_warmed_up`
  and `double_oven_warmed_up` (`0x31e44`, the 58503A's name for the oven
  channel's test), `puck_warm`, and the warm-up time
  (`oven_warmup_seconds`, 300 s from `oven_warmup_reset`).
- The SCI's `:SYSTem:COMMunicate:ALARm` handlers are the 58503A's on port
  1 and `sci_settings`, `:ALARm?` answering 1, and the data bits and
  stop bits cannot be set.
- Labels in place of literals: the SCPI session's port object
  (`console_port`, `0x3991a`), the default model's text
  (`model_default_text`, `0x43e76`), and the diagnostic words' table
  (`diag_words`, `0x2c42c`, typed `diag_word_entry`), which
  `diag_words_define` now defines from, each name in place, where it
  passed copies.

The eleventh wave wrote the rest of that list: each function read
beside the image's instructions, branch by branch, from the closest
base's copy or the decompiler, and none left the decompiler's.  By area:

- The loop's measurement: the counter (`counter_arm`, `counter_read`,
  `counter_read_raw`, a 32-bit count from registers `0x18` down to
  `0x12`, no interpolator, `z3817a-3752.md`, "One reading"), the interval routines, the
  periodic tick's wait, which the seeding had named `backp_task`
  (`pps_tick_wait`, `0x4a2f6`, waiting twice in PP2S), `coarse` and
  `fine` in both pulse modes (`z3817a-3752.md`, "The pulse"), the sync steps, which clear
  `interval_mean_flag` (`z3817a-3752.md`, "The sync field"), the EFC calibration and its
  fits, the aging fits and the EFC history, whose current term is
  `tc_coefficient_product(0.0)`, the time uncertainty's test, the FPGA's
  field builder and the P84 count's read (`fpga_read_p84_count`,
  `0x4539e`, `z3817a-3752.md`, "P84, register 4 and the status bits"), and
  `unit_and_reference_check` (`z3817a-3752.md`, "Failing the unit").
- The loop's stages and its task: `holdover`, with its offset worked
  off a fifteenth a block (`z3817a-3752.md`, "Types"), `holdover_recovery`, `startup_pll`
  and `pll_normal`, their block `pll.block_length` long and their
  integral's step multiplied by it (`z3817a-3752.md`, "The pulse"), `powerup`,
  `pll_init`, `pll_restart`, which then clears the count's start select
  and sets PE7 by the selection, `pllp_task`, the settings server
  (`pll_scpi_send_to_loop`, `finish_scpi_cmd`) and `efc_mode_done`, the
  done hook of `:DIAGnostic:ROSCillator:EFControl:MODE` and `:DATA`.
- The GPS task: `gpsm_task`, the command and status monitors (this
  image's own status monitor, which posts no request and fails on a
  second miss), `raim_monitor`, `gps_receiver_status_update`, `gps_init`
  and the printers; hand rows name `gps_response_match` (`0x57280`), by
  this image's own match kinds (`oncore_match_kind`, read from the
  message table), `oncore_position_message` (`0x56858`), the averaging
  and status count after `@@Ba` and `@@Ea`, and `uptime_interval_passed`
  (`0x5179e`), which nothing calls.  `:GPSystem:INITial:POSition` and
  `uptime_elapsed`, which `common/` defines in another form, are this
  image's own.  The satellite cells' codes are the image's
  (`satellite_cell_status`, `format_satellite_cell`'s table at
  `0x4fe72`).
- The services and devices: the health monitor's task and its EFC
  routines, the reference pulse's check (`gps_pps_check`, with
  `gps_pps_dead_update`, `0x33c74`, and the cells hand rows label), the
  lamps (`lamps_compose`, `lamp_state`, `0x34302`), the oscillator's
  link over DUART channel B (`duartb_receive_interrupt`, `0x2d8f6`,
  `duartb_getc`, `puck_frame_receive`, `efc_adc_correct`), the DUART's
  init (`duart_channels_init`, `0x2ddda`) and tests, `qspi_queue_setup`
  by this image's minors, the self-tests, the log, the calibration
  block and parameter record, `system_init`, and the FPGA's loader and
  readback check with the QSPI's FPGA writes, `common/`'s on this
  image's minors and its one readback line, port F's bit 6
  (`0x326f6`, `0x3319a`).
- The SCPI handlers left: `:SYSTem:COMMunicate:ALARm:RECeive:BITS?`
  (8 with no parity, 7 with any) and `:SBITs?` (1), `:CONTrol:HPACe`,
  which answers an undefined header, the time code's (`FL3` among its
  formats, `TIMECODE_FL3`), `:SYSTem:LANGuage`, `:SYSTem:PRINt?` and
  the diagnostic queries.

`gps.engine`'s bit 4 is named by what the code does with it,
`GPS_ENGINE_PPS_ON` (**inferred**): the abilities update sets
it every time, `@@Bn` and `@@En` set it for a 1PPS mode of 1 and clear
it otherwise (`0x56c52`, `0x56cc4`), and while it is set the reference
pulse's check judges the pulse by its count alone (`0x33cbc`,
`0x33df8`, `0x33ef6`, `0x33f76`).  Every comment in the image's
hand-written files was then checked against its code and corrected
where it described a base's (a front panel, the switch word, an
interpolator, another image's addresses and file heads that claimed
only identical or relocated code).  That pass found
`gps_reference_update` (`0x4a13a`) testing the GPS record alone, where
the image tests the external record first (`z3817a-3752.md`, "The valid line"); it is
corrected, and its cases now preset the external record
(`function_check.py`'s `IMAGE_STATES`).

`make report-link IMAGE=z3817a-3752` then listed only functions `common/`
defines and that fit here, for the join.

### Joining `common/`

The join made the image the fifth to share `common/`, its export taking
`rewritten=third_party/firmware/rewritten/common` before its own folder
(`z3817a-3752.md`, "The export and the checks"), by `rewrite.md`'s "Shared C".  First each function of
`common/` that the image lacks or whose code it changes went back to a
copy in each of the four reported images' own C (rule 6): those
`check-common`'s rule 1 finds not identical or relocated in the
image's diff against the Z3805A, holdover's TI statistic among them,
since the other images' `holdover_steering` sums the readings beside
their largest magnitude where this image keeps the magnitude alone
(`holdover_ti_largest`, "The export and the checks", the tenth wave),
so that `holdover_ti_max`, carried relocated, reads another global; and
`selftest_run_all` and `selftest_run_all_counted`, the same code, whose
`selftest_list` holds ten tests here, eleven there; `counter_offset_apply`,
whose preset, the constant it subtracts, is `0x55555555` here
(`0x45a92`), `0x555555` there, the function check finding it; and
`os_report_regions`, whose heading this image spaces wider
(`0x590b0`), its helper `os_kilobytes` moving to `common/os.h`, which
`common/os.c`'s task report uses too; and `drta_get_byte`, whose
overrun message this image spells "occurred" (`0x2d270`) where the
others' say "ocurred", which the function check, masking data pointers,
passes and `make check-rom-pointers` finds.  `qspi_device.h` and
`fpga_bit_index.h`, the enums' shared heads, which this image's own
`qspi_device` and `fpga_bit_index` share none of, went back to each
image's `smartclock.h`, no shared code naming their members once the
rest had.

Then the image's own folder dropped every copy of what `common/`
defines, the files copied whole from it (`installer/installer_os.c`,
`scpi_convert.c` and the rest) with them, and kept the bodies of the
status register's wrappers, which each image keeps beside `common/`'s
(`cpu.c`, `installer/installer_cpu.c`).  Its names gave `common/`'s C
what it names here (hand rows): `efc_write` (`0x2e67c`), which the
image's C had written unnamed; `console_halt_hook` (`0x230e6`) and
`scpi_task_create` (`0x39d72`), the Z3805A's names for what the seeding
named for the Z3815A's SCI twins, `sci_scpi_task_start` and
`sci_scpi_task_create`, `console_init` taking the first as its halt
hook (`0x23158`) and `scpi_task_start` having `spoo_run` start the
second (`0x230ce`), this image having the one SCPI session;
`console_write_polled` (`0x2f3b4`), the Z3815A's name for the routine
that writes the console, the SCI, by polling, where a hand row had
named it `sci_puts_polled`; and the RAM and ROM `common/`'s code reaches
that the seeding had left unplaced (`atexit_functions`, the
`diag_leapsec` arguments, `led_active` and `led_enabled`, the ROBin
cells, `spoo_message` and `spoo_receive_error`, and `selftest_list`,
`0x28044`), each by the image's references.  Three rows the seeding
carried from the Z3815A name the end of another function, which nothing
calls: `mux_set` (`0x4d4ae`), `sci_scpi_session_close` (`0x3987e`) and
`nmea_encode_nothing` (`0x55fba`); `seed_names.py`'s
`DROPPED_FUNCTIONS_Z3817A` drops them, so that `status_byte_set_bits`
and `long_array_get_byte` are whole, as `common/`'s C writes them.

After the join, two more rows the seeding carried from the Z3815A's
were found to name another function's return, which nothing calls,
and are dropped the same way: `return_one` (`0x52af4`), which
`gps_request_admitted`'s tests branch to (`0x52acc`, `0x52ade`,
`0x52ae8`), and `nmea_frame_any` (`0x56698`), `gps_position_get`'s,
which it branches to (`0x5668e`); `fit_evaluate_latest` (`0x46ec4`), a
bare rts too, is a routine of its own, which the aging fits call
(`0x46c96`, `0x46d12`, `0x46e14`), and `selftest_begin` and
`selftest_end` are where `selftest_execute` calls them, before and
after the test's runs (`0x2836e`, `0x28382`).  `oncore_status_fields`
names `pad_22` the byte before the DOP type, which the decoders' field
tables skip, and `dop_type` the type itself, the byte after the
message's two-byte DOP (TRM0003, Oncore User's Guide revision 3.2, pp.
6.19-6.20), as the 58503A's do; `gps_print_status` tests the pad
(`0x4f4dc`), as the 58503A's does.  Three hand rows correct notes the
seeding carried with another image's code: `counter_offset_apply`'s
preset, and the installer's `installer_sci_transmitting_set` and
`installer_sci_transmit_end_schedule`, whose primary counterparts this
image has not.

## The function check

Until the join it was unfinished (`UNFINISHED_IMAGES`), its function check run
with no link check, any failures and all.

**What was fixed.**  Grouped by cause, from the report's `FAIL` lines:

- The status register.  The decompiler cannot write it, so its
  `enter_supervisor_mode` and `set_interrupt_mask`, and the
  installer's, left the status register of every routine that calls
  them wrong.  They are written by hand (`cpu.c`,
  `installer/installer_cpu.c`), with the EEPROM's lock (`eeprom.c`) and
  `set_gps_utc_offset` (in `clock.c`), which write it themselves.
- Routines whose decompiled C differs from the image in other ways,
  each the same code in the Z3815A, copied from `common/` or the
  Z3815A's `rewritten/` as the export's first copies were: `setjmp`
  and `longjmp` (`stdlib.c`, `installer/installer_stdlib.c`), the
  64-bit divides and the float exponents (`arithmetic.c`), the
  formatting routines under `sprintf` (`stdio.c`,
  `installer/installer_stdio.c`), and the installer's requests to
  `pllc_exchange` (`installer/installer_scpi_requests.c`) and its flash
  writes (`installer/installer_scpi_diagnostic.c`).
- The EEPROM's writes.  The decompiler's `eeprom_write_page` drops its
  polls of the last byte written, which the image reads before it
  checks the page, so that every writer above it, the log's, the
  lifetime record's, the identification and reset records' and
  `nv_save`, read the EEPROM in another order; it is copied from
  `common/`, with `eeprom_write_byte` and `eeprom_write` from the
  Z3815A's (`eeprom.c`).  `nv_save` copied a function's bytes for the
  revision: image_diff had found a function at the revision text,
  `"3752"` at `0x23080`, where a hand row now names `revision_text`.
- The operating system's reports.  `os.c`, copied from `common/`,
  gave the region report the other images' heading, where this image's
  spaces its columns wider (`0x590b0`); the process and memory reports
  are the 58503A's, byte for byte, copied from its `os.c`.  The console
  words at `0x2311c` and `0x23138` are `ps_word` and `s_rep_word`, by
  their calls.  The seeding had named the second `ps_word`: the
  Z3815A's matched it by its bytes, its call masked.  The Z3817A's
  port now seeds with image_diff's `--callee-ties`
  (`PORT_Z3817A_3752`'s `callee_ties`, the Makefile's
  `CALLEE_TIES_DIFFS`), which moves a masked match to the byte match
  whose calls agree with the counterparts the other matches give, so
  that both are seeded where their calls put them.  The other ports
  seed without it: it moves matches the Z3815A's hand rows settle
  otherwise (its `duartb_puts_polled`, `sci_settings_preset` and the
  SCI's SCPI port routines among them).
- More frames the decompiler split, typed by hand rows: the GPS
  self-test's answer from `plla_exchange` (`gps_selftest_run`), the
  date `get_date_time` stores as a long (`:PTIMe:DATE?` and
  `:PTIMe:TDATe:DEFault?`), whose gcc copies wrote past it into the
  saved frame pointer, and the four words of `qspi_adc_test_read`'s
  transfer.
- The SCI's polled writes and line reader.  By their addresses, the
  routines the seeding named `duartb_putc_polled` (`0x2e750`),
  `duartb_puts_polled` (`0x2f3b4`) and `drtb_gets` (`0x2e8ae`) are the
  SCI's, the Z3805A's SCI driver's code, and hand rows name them
  `sci_putc_polled`, `sci_puts_polled` and `sci_gets`, with
  `sci_echo_none` (`0x2e6fe`), the echo the SCI's settings store with
  echo off, and correct their modules' rows.  The polled writes, which
  set the status register, and the line reader, which echoes through
  `sci.echo`, are the Z3805A's, copied from its `sci.c` and `duart.h`
  into the image's `sci.c`, with `sci_printf_polled`, the reader as the
  Z3815A's `duart_gets`, in the image's `duart.h`; the reader's
  last terminator is `sci` + `0x1e` (`0x2e8c0`), where the installer's
  driver keeps its `transmit_busy` (`z3817a-3752.md`, "Types").  Hand rows name the
  console port's line (`scpi_input_line`, `_next` and `_end`,
  `0x1030ba` to `0x1031be`), and its cases preset no read errors, the
  SCI's device read giving none (`function_check.py`'s
  `IMAGE_GIVEN_CASES`).
- The command log and the screen.  `command_log_add` is the 58503A's,
  copied from its `gps_reports.c`, with the entry's sender and code
  where this image keeps them (`z3817a-3752.md`, "Types"): the decompiler copied the
  entry field by field where the image copies its five longs
  (`0x53328`).  `format_dms`'s seconds, a double `mas_to_dms` stores,
  the decompiler split into two longs gcc does not keep together; a
  hand row types them.  A hand row labels the screen's two snapshots,
  `status_screen_snapshots` (`0x1016e2`), 0x170 bytes each, which
  `status_screen_print` and the status step take.
- The flash test (`:DIAGnostic:TEST:FLASh?`).  The decompiler called
  the RAM copies of the flash's routines (`flash_ram_program_word` at
  `0x103f84`, and `flash_ram_erase_block` at `0x103fe4`, which a hand
  row labels) without their arguments, so that gcc's wrote `0x70` to
  `0x4000` and `0x4002` where the image programs `0x5555` and
  `0xaaaa`.  `flash_test_erase`
  and `flash_test_program` are the Z3815A's, byte for byte, and
  `flash_test` the Z3815A's but that it raises the latch's bit 6 for
  its run (`0x3c714`, `0x3c738`), copied from its `scpi_diagnostic.c`.
  Hand rows correct the notes `flash_ram_program_word` and
  `ram_routine_records` carried, which gave the Z3815A's addresses: the
  records at `0x6a074`, unpacked by the call at `0x2491a`, the routines'
  bytes the Z3815A's.
- The ADC and the health monitor.  `adc_read`'s transfer, which the
  decompiler split into words gcc does not keep together, so that its
  reply was read from elsewhere, is typed by hand rows (`qspi_buffers`
  and four words), as `qspi_adc_test_read`'s; the -12 V and -15 V
  converts, which read the 5 V channel through it, and `diag_adc_read`
  agree with it.  `hmon_channels` (`0x32498`), untyped, is labeled
  `hmon_channel_entry[8]`, and `hmon_channel_read`, whose indirect
  convert call the decompiler drops, and `adc_averages_print`, whose
  average it drops from the printer's arguments, are the Z3815A's,
  byte for byte, copied from its `monitors.c` and `scpi_diagnostic.c`;
  the monitors' add routines and `:DIAGnostic:ADC?` agree through them.
  `gps_pps_check` returns a byte, 1 but 0 on a pass that restarts its
  counts (`0x33da4`, `0x34120`), where its prototype, a lead's, was
  not carried and gcc's returned the whole of D0.
- The error queue's messages.  The decompiler's `error_message_lookup`
  (`0x3840e`), and the installer's copy, compared each entry's code,
  a word, with the code's low word unsigned, so that it found no
  negative code and the error query gave every error an empty message
  where the image gives its text, "Undefined header" and on.  Both are
  copied from `common/` (`status.c`, `installer/installer_status.c`),
  whose table, `status.h`'s, is this image's at `scpi_error_messages`
  (`0x38430`) entry for entry; `installer_scpi_interpret`'s session
  cases and `scpi_query_failed` agree through them.
- The SCI's and the QSPI's device routines.  Hand rows name the SCI's
  init and read, `sci_init` (`0x2ee64`) and `sci_read` (`0x2f25e`),
  which the seeding named `duart_init` and `drtb_read`, the QSPI
  device's read, `qspi_device_read` (`0x2fb2e`), new here, and
  `duart_init` (`0x2dc7a`), which nothing calls, each with its
  register convention; and `sci_settings` (`0x10249e`) and
  `qspi_queue_setup` (`0x2f6d8`), image_diff's lead at 0.000.
  `sci_puts` is `0x2e7a2`, which `sci_write` and `sci_putc` call
  (`0x2f23c`, `0x2f2a0`): it returns 0 at once for no length, as the
  installer's copy does, and image_diff pairs the code after that test,
  `0x2e7ac`; the seeding corrects the pairing (`PORT_Z3817A_3752`'s
  `corrections`).  `sci_reconfigure`, whose error in D7 the decompiler
  cannot set, is the Z3805A's, and `sci_putc` the Z3815A's, with
  `sci_puts`' length, copied into `sci.c`; `qspi_send`, which masks
  interrupts in the status register, is `common/`'s (`qspi.c`).  Like
  the Z3815A's, `sci_putc` and the installer's are known differences:
  `sci_puts` leaves `sci.transmit_next` pointing into `sci_putc`'s frame
  (`0x2e804`), whose argument slots differ, a char's 2 bytes against
  gcc's 4 (`function_check.py`'s `IMAGE_KNOWN`).
- The installer's SCI driver.  `installer/installer_sci.c` is the
  Z3815A's, the installers one byte for byte, with the pieces of its
  `sci.h` and `duart.h` it uses, the line reader `duart_gets`, which
  `sci_gets` now shares, and the echo's slot; its
  `installer_console_port_read` is given none of the base's cases, as
  the Z3815A's is not (`function_check.py`'s `NOT_GIVEN`).
- `measured_uncertainty_compute`'s start.  image_diff started it at
  `0x45de4`, 6 bytes before its `link` at `0x45dea`, in the
  `pllc_request_b` descriptor that `:DIAGnostic:REFerence:CPORt`'s
  handler pushes (`0x3cae6`), so that its copies began with that
  descriptor's bytes as code, and its A3 differed; the seeding corrects
  the pairing by `measured_uncertainty_update`'s call (`0x4602e`).
- The process report.  `ps_word`, `os_process_report` and
  `:DIAGnostic:OS:PROCess?` are known differences, as the 58503A's are,
  whose report this image's is byte for byte: `os_report_processes`
  holds `"%s"`'s address in D5 (`0x26760`), which `os_report_process`
  prints as a task's stack share when the kernel finds no segment
  holding its supervisor stack (`0x26354`), and gcc's copy holds
  something else there (`function_check.py`'s `IMAGE_KNOWN`).
- The status snapshot.  `status_snapshot` is the Z3815A's on this
  image's record (`screen.c`): the image copies `interval_mean_flag`
  and the byte after it as a word (`0x50c9e`), where the decompiler read
  a long and kept its low word, and the GPS record's fields are named
  now that it is laid (`z3817a-3752.md`, "Types").  `status_snapshot_update` agrees
  through it.
- `0x65bec`, which the decompiler read as a C function and whose image
  copy faulted on the poisoned A1 it reads: the float library's divide
  entered with its divisor through A1, `double_divide_pointer`, which
  loads A0:A1 from it and falls into `double_divide`; the other images'
  copies of the same bytes have the entry and no caller, this image's
  `0x4d8f8` calls it (`0x4da20`).  A hand row gives it its register
  convention, and `bindings/softfloat.h` its binding.
- `0x4d8f8`, which nothing calls: a least-squares slope of the OCXO
  calibration's ten readings against each step's EFC, the step times
  116508, into `:ASLOPe`, beside the `efc_calibration_fit` that
  `efc_calibration_measure` calls.  The decompiler split its four sums,
  doubles, into longs gcc does not keep together; hand rows name it
  `efc_calibration_fit_linear` and type them.
- The DUART loopback test's receives, `duart_test_rx_a` and `_b`,
  which advance the receive pointer in RAM before they store through it
  (`0x2d7ba`), so that a pointer at its own bytes ends otherwise in
  gcc's copies (`0x103805`), and compare the byte read with the one
  expected as bytes (`0x2d7ce`).  Hand-written (`duarta.c`, `duartb.c`,
  the shared receive in `duart.h`), keeping the image's order, on the
  self-test record, which a hand row now labels `selftest` (`z3817a-3752.md`, "Types").
- `exception_name`, whose table the decompiler took for a string before
  it, so that gcc's copy read the name's pointer from the string's
  bytes: `common/`'s (`debug.c`), indexing `exception_names`
  (`0x21ce6`) by the vector's offset as the image does.
- `lifetime_update`, whose clock event the decompiler copied from its
  template a byte at a time into locals gcc does not keep together,
  and `clock_set`, which calls it: the Z3815A's (`records.c`), on
  `lifetime_event` (`0x102230`, `clk_do`'s return), which a hand row
  labels.
- The EFC calibration's read and the oscillator's kind.  The decompiler
  converted the calibration block's floats to longs by value where the
  image tests their bits for an erased float (`efc_calibration_read`,
  `0x41834`), and compared the block's oscillator byte, unsigned, with
  `0xff` as -1, so that an erased byte never matched
  (`oscillator_type_read`, `0x418ec`).  Both are written by hand
  (`records.c`), the first the Z3815A's but for the oscillator kind it
  checks the block against, on `oscillator_type` (`0x10222e`), which
  hand rows name.
- `root_task`, whose idle loop, counting `idle_loops` (`0x23380`),
  the decompiler dropped: the 58503A's (`main.c`) less its front
  panel's task, with DUART channel B's task the health monitor's
  (`0x2331a`); and `spoo_run`, which it reaches through
  `scpi_task_start`, whose request the decompiler built in locals gcc
  does not keep together, `common/`'s (`spool.c`).
- `gps_request_build`, whose message table entry, encoders and send
  filter the decompiler called through untyped words, cutting their
  arguments to words: the 58503A's (`gps_requests.c`), with the two
  helpers it calls them through, on `oncore_message_entry_at`
  (`0x57014`), which hand rows name with it.
- `holdover`'s result, likewise a byte (`0x49076`): a hand row gives
  it the 58503A's prototype, `pll_stage_result holdover(bool
  same_stage)`, a lead's the seeding did not carry.
- Layouts: the three records `z3817a-3752.md`'s "Types" gives, whose types Ghidra had
  not laid, and `fconf_regs`, whose had run over the next; and the
  status snapshot, the GPS requests and command log, and the
  calibration block, with the frames the decompiler split (`z3817a-3752.md`, "Types"),
  which `gpsx_send`, `gps_request_post`, `pll_scpi_send_to_loop`, the
  GPS start-up and diagnostic sequences and the parameter and
  calibration records' writers and their callers failed by.  And
  `pll_state` with its EFC history (`z3817a-3752.md`, "Types"), by which `pll_init`,
  `pll_restart`, `startup_pll`, the routines that keep the time
  constants in order (`0x4ae34` to `0x4aeb8`), and `system_init` and
  `primary_start`, which clear the preserved region, failed.
- The profile.  The QSPI's minor devices are this image's
  (`harness.QSPI_WIDTHS_Z3817A_3752`), so that its writes to them are
  compared at all: the Z3805A's widths, which the profile had, knew
  none of `0xf` to `0x13`, recording nothing of them, and took 5,
  `0xa` and `0xc` for other devices.  The counter's states have no
  interpolator, and `enter_holdover`'s cases preset the GPS reference's
  state, which it switches on, as the Z3815A's do, where the Z3805A's
  preset `status_reported` (`function_check.py`'s `IMAGE_STATES`);
  `interval_tick_wait` is named.
- `fine`'s fit.  Hand rows name its readings (`fine_readings`,
  `0x1025b0`, 50 floats) and its sums and results (`fine_sum_i` to
  `fine_ti_max`, `0x102678` to `0x102690`), the Z3815A's in the
  Z3815A's order but 4 bytes nearer `pll`, so that its states preset
  them as the other images': the time it sums is the reading's index,
  or twice it in PP2S (`0x4a860` to `0x4a914`, `z3817a-3752.md`, "The pulse"), and
  `fine_y0` holds the fit's denominator before the slope (`0x4a992`).

- The screen.  The decompiler kept the address of each mode's text in
  a variable it typed as a byte (A3, `0x50fa8` to `0x50fc8`), so that
  gcc's copy printed from the address's low byte and faulted, and its
  `status_screen_position` passed a byte of its buffers' addresses to
  `sprintf`, which ran past gcc's stack.  `status_screen`,
  `status_screen_print` and `status_screen_position` are written by
  hand (`screen.c`), the 58503A's with this image's TIMEREF line and
  pulse and its GPS engine's echoes: the leap second, the mask angle,
  the antenna delay, the position's mode and the latitude and longitude
  show only once the engine has echoed the message that sets each
  (`gps_echo_seen`, below), `--` before.  Hand rows name
  `status_screen_sync` (`0x501bc`), unnamed till now, give
  `status_screen_time` the 58503A's prototype and `bit_is_set` its long
  bit (`0x50a32`), as the 58503A's, and name `0x4fdfa` `format_level`,
  the 58503A's relocated, where the seeding had named it the Z3815A's
  `sci_scpi_prompt`, a lead at 0.593.  `:SYSTem:PRINt?` and
  `scpi_interpret`'s session case 15 agree through them.
- The GPS engine's echoes.  `gps.echoes` (`+0x5a0`) is a set of the
  setting messages heard since `gps_echoes_reset` (`0x56d7e`), a bit
  each by `gps_echo_entries` (`0x58b9a`): `@@Cg`, `@@At`, `@@Aw`,
  `@@Bj`, `@@Az` and `@@Ag`.  The decoder at `0x571a0` marks each
  message it decodes (`gps_echo_mark`, `0x56d3c`), clearing its age in
  `gps.echo_ages` (`+0x5a2`), which `gps_echoes_age` (`0x520f6`) counts
  up in each new second of the uptime, `gps.echoes_aged` (`+0x59c`) the
  last; nothing reads the ages.  The reset marks the position hold
  heard, which the GPS record wants (`z3817a-3752.md`, "What the GPS record wants").
- The event log.  `log_event` passes the image's texts by address, as
  the 58503A's does, a holdover's reason after `"Holdover started, %s"`
  (`0x42c20`), where the decompiler passed gcc's copies, which an entry
  would keep by address; and `log_erase` logs `"Log cleared"` from
  `log_text_log_cleared` (`0x42bc8`), where the decompiler's passed
  gcc's copy, so that the EEPROM's page differed (`log.c`).  Their
  cases are the 58503A's: one for each code, from no log cursor, and
  `log_write`'s from this image's (`function_check.py`'s
  `IMAGE_GIVEN_CASES` and `IMAGE_STATES`).
- `hmon_task`, through four callees.  `random_dither`, whose lower
  half the decompiler read from gcc's own `start_nothing`, is
  `common/`'s (`arithmetic.c`); `hmon_channel_step`, whose channel the
  decompiler took from the D2 its caller left, is the 58503A's, calling
  the image's add, check and report routines from `hmon_channels` with
  the channel at its slot's start (`monitors.c`); and `qspi_transfer`,
  which masks interrupts in the status register and restores it, is
  `common/`'s but for this image's readback minor, `0x13` (`qspi.c`);
  and `watchdog_report`, which does the same about its service of the
  watchdog, is the 58503A's but that with the pulse a PP2S the loop's
  task, its block two seconds, may miss a report that follows one it
  passed (`watchdog_pll_last`, `0x102200`; `monitors.c`), hand rows
  naming the tasks' counts.  The QSPI's devices are this image's own (`qspi_device`), none at the
  other images' numbers: the EFC is minor 5, the ADC `0xa`, the FPGA's
  `0xc` and `0x10` to `0x13`.
- Types.  `@@Bn`'s and `@@En`'s record, `gps.raim` (`+0x30a`), is laid
  as its decoders' tables give it (`oncore_raim_fields`, `z3817a-3752.md`, "Types"), and
  `oncore_messages` is 57 entries, its last the second `@@Ar`
  (`oncore/z3817a-3752.txt`), where the 58503A's row gave 56;
  `gps_request_build`'s cases take each of the 57.

## Emulated

`boards/z3817a.toml` runs the image in `smartclock-emu`
(`docs/emulator.md`, "The boards"): the parts of `z3817a-3752.md`,
"The board as the image drives it", the time
references and their selector, the oscillator's link, and the
synthetic Oncore on channel A, deaf by default, so that it hears what
the module sends and answers nothing, as the bench feed did.  The
FPGA runs this image's own design, `design = "z3817a"`, modeled from
its trace (`z3817a-trace.md`; `docs/emulator.md`, "The interval
counter"), and the oscillator's reports carry the ready bit from
784 s on (`z3817a-3752.md`, "The board as the image drives it"; "The
warm-up", below):
every self-test passes, the FPGA's counters (`0x45a0c`) and the
internal reference among them, no unit fails, and the loop leaves
power-up and locks ("The lock and the interval", below).

Until 2026-11-11 the board file said `unmodeled`, and the runs a to g
below gave the FPGA the Z3805A's design in its place.  With it the
counter's self-test failed, this design's count being read a nibble at
a time from registers 18 to 25 (`0x4569c`, `0x456fc`), which the
Z3805A's model does not answer, and 300 passes later the unit ("Unit
failed, OSR HW code: 1, osc code: 0", "EFC at limit"); the loop stayed
in its OCXO warm-up, which the reports' ready bit, then always clear,
held it in too.  None of those runs' findings rests on the loop.

The runs were made 2026-11-11 under `--deterministic` for 1000 s of
board time each (e for 210 s, g for 70 s), the board file changed
only as each says, with the ready bit from the first report;
`tests/boot_z3817a.rs` has a, c, e and g, which pass on the Z3817A's
design too, e's switches of mode at the board seconds the table gives
for it now, its ready bit from the first report still.

*The debug output.*  `debug_printf` and `task_dmessage` (`0x2e362`,
`0x2e3f2`) write through `console_write` (`0x2f2ec`) to I/O device 0,
the SCI, the port SCPI answers on, while `debug_enabled` (`0x103e9f`)
is set; `:DIAGnostic:SYSTem:DOUTput 1` sets it (handler `0x3c4ec`).
`task_dmessage` also wants the task's `dmes_` flag,
all of which `system_init` sets (`0x22d98`).  The emulator's host port
is the SCI, so its transcript carries the lines among SCPI's answers,
each with its task's name: "pllp: Switched gps ref" (`0x4d45e`),
"pllp: Switched to PP2S mode" and "Switched to 1PPS mode" (`0x4d68c`,
`0x4d6b6`), and the watchdog's and the self-test's.  The oscillator's
"err= %d corr= %f efc= %f adc= %d" (`0x3365a`) wants the console's
`efc_comp_debug` too (`0x2b114`, the byte at `0x10204a`), which
`0x345b0` clears at start.  (**Read**; **emulated**, the first two
lines.)

*The debug output persists.*  **Read.**  The handler sets
`debug_enabled` at once and posts the setting to the loop
(`pllc_request_a`, `0x39b30`) with its descriptor,
`scpi_param_DIAGnostic_SYSTem_DOUTput` (`0x4479c`): a setting whose
value is the byte at `0x10249c` and whose flags are 2, so
`finish_scpi_cmd` stores the byte and calls `nv_save`
(`scpi_param_saved_in_nv`, `0x481d8`); the descriptor is entry 1 of
`nv_save`'s second table (`nv_setting_params`, `0x43c36`), so the byte
goes into the NV register's record (`structures.md`, "The NV
register").  It is the last byte of the settings `nv_restore`
(`0x4360e`) copies (`0x1023d2` to `0x10249c`, `0x4366e`), and
`system_init` calls `nv_restore` (`0x22d6e`) and then loads
`debug_enabled`, and the pSOS debug switch beside it (`0x103ea0`), from
the byte (`0x22d74`, `0x22d7e`).  **Emulated**, on one EEPROM working
file through three power-ups from the bench unit's dump: the first
answers `:DIAGnostic:SYSTem:DOUTput?` 0, so the dump holds it off, and
takes `:DIAGnostic:SYSTem:DOUTput 1`, rewriting the record at
`0x4000c0`; the second prints debug lines before its first prompt
("ROOT: pllp: setup fpga", "pllp: FPGA programmed"), answers 1, and
takes `:DIAGnostic:SYSTem:DOUTput 0`; the third answers 0 and prints no
debug line (`tests/boot_z3817a.rs`,
`the_z3817a_keeps_its_debug_output_across_a_power_cycle`).  So a
`:DIAGnostic:SYSTem:DOUTput 1` sent to a unit stays on through every
power cycle until `:DIAGnostic:SYSTem:DOUTput 0` turns it off; the
lines come on the SCPI port, unasked, among the answers.  `clear_nv`
would clear it too, with every other saved setting, and is not the
way back.

*The oscillator's link, with `efc_comp_debug`.*  On the board file as
it is, `:DIAGnostic:SYSTem:DOUTput 1`, then from the console
(`:SYSTem:LANGuage "PFORTH"`) at 30 s: `pr_efc` prints
`efc = 764559.375000`, `1 efc_comp_debug` starts a line a report, one
a second, and `0 efc_comp_debug` stops them; `halt` returns to SCPI.
The first five lines:

    err= -10 corr= 3.110000 efc= 764562.500000 adc= 12420014
    err= 250 corr= 3.360000 efc= 764562.750000 adc= 12419754
    err= 250 corr= 3.610000 efc= 764563.000000 adc= 12419754
    err= -10 corr= 3.600000 efc= 764563.000000 adc= 12420014
    err= -10 corr= 3.590000 efc= 764562.937500 adc= 12420014

Each `corr` is the last plus `err` / 1000 and each `efc` the EFC plus
`corr`, as read: the image's integration runs on the board model's
reports, and closes.  The readings step by 260 counts, one step of the
EFC DAC's 16-bit word (16 of the firmware's EFC units) times the
calibration, since the board model's oscillator reports the word it is
driven with (`efc-monitor`, `docs/emulator.md`); `err` dithers by a
step and `corr` wanders by a few units, inside one DAC step.  How the
real oscillator's reading moves is the bench's.  (**Emulated**;
`tests/boot_z3817a.rs`, `the_z3817a_integrates_its_oscillators_reports`.)

| Run | Feed | Bracket and log | Channel A |
| --- | ---- | --------------- | --------- |
| a | 1 PPS and VALID on TIMEREF2, PE7 high selecting TIMEREF1, nothing on RXD: the bench's | `[ TIMEREF1 (GPS) 1PPS Invalid ]`; PE7 falls at the 300th pass, then `[ TIMEREF2 1PPS Valid ]`, "GPS reference valid"; `:SOURce:GPSystem:REFerence:VALid?` 0 | nothing sent |
| a' | the same, PE7 high selecting TIMEREF2 | `[ TIMEREF1 1PPS Valid ]` from the first status, "GPS reference valid" within seconds | nothing sent |
| b | as a', VALID low | `(GPS) 1PPS Invalid`, PE7 toggling every 300 passes, the bracket's TIMEREF with it | nothing sent |
| c | as b, an `@@Ea` each second, nothing answered | `(GPS) 1PPS Valid`, `GPS 1PPS Synchronized`, `:SOURce:GPSystem:REFerence:VALid?` 1, "GPS reference valid at" the stream's date | nothing sent |
| d | as c, every request answered | as c | nothing sent |
| e | as a', PP2S in place of 1 PPS, a 1 PPS from 120 s (`timeref2_change`) | "pllp: Switched to PP2S mode" at 70.9 s, `[ TIMEREF1 PP2S Valid ]`; after the change "hmon: Ref pp2s signal is dead", "Ref 1pps signal is ok" and "pllp: Switched to 1PPS mode" at 137.2 s, then `[ TIMEREF1 1PPS Valid ]`; no switch of TIMEREF | nothing sent |
| e' | as e, the 1 PPS from 300 s | as e to 300 s; then "Switched gps ref" within seconds, to the dead TIMEREF, and back some five minutes later, then "Switched to 1PPS mode" a minute after that, `[ TIMEREF1 1PPS Valid ]` | nothing sent |
| f | no pulse and no VALID on either | `(GPS) 1PPS Invalid`, PE7 toggling every 300 passes, "pllp: Switched gps ref" at each | nothing sent |
| g | as a', then from 30 s five settings under `:SOURce:GPSystem`: `:SATellite:TRACking:EMANgle 15`, `:POSition:SURVey:STATe ONCE`, `:INITial:DATE 2026,11,9`, `:REFerence:ADELay 100ns`, `:SATellite:TRACking:IGNore 5` | `:SYSTem:ERRor?` `+0,"No error"` after each, `EMANgle?` `+15`; their requests `@@Ag`, script `0x5f`, `@@Ac`, `@@Az`, `@@Am`, sender 3, each refused at `0x52bb0` | nothing sent |

Against the predictions:

- *Lock without GPS, the bench's (a).*  The reference qualifies from
  VALID and the pulse alone, as read and as on the bench.  The run
  also matches the bench unit's own log, which the EEPROM dump
  carries: its last power-on, then "GPS reference valid" at 00:05:19
  and "GPS lock started" at 00:14:11, the time a start on the dead
  TIMEREF1 and a switch at the 300th pass take to the first (the
  emulated log says 00:05:16; the second is the warm-up's, "The
  warm-up", below).  With PE7 high selecting
  TIMEREF2 (a') the reference is good within seconds.  So the bench
  agrees with PE7 high selecting TIMEREF1 and the byte at `0x1026e5`
  0 at power-up, and the status screen's `TIMEREF%d` is that byte plus
  1 (**emulated**; the bench's log, not its pins).
- *`@@Cg` 0 every 20 s* (a, b, f).  **Wrong**: nothing is sent, ever
  (`z3817a-3752.md`, "What it sends"), by the loop or by SCPI (g).  The bench's step 1
  (`hardware-investigations.md`, item 29) should find no burst on any
  pin.
- *No lock with VALID low (b).*  As predicted: the reference stays
  invalid, and the firmware hunts between the two TIMEREFs.
- *An unanswered stream (c).*  **Wrong** as predicted ("the GPS
  record stays Invalid"): the GPS record qualifies from the stream
  alone, since the 1 PPS check is never turned off.
- *A fully answered script (d).*  Moot: the script is never sent, and
  the run is c's.
- *PP2S (e).*  As read: with the 1 PPS dead and the PP2S alive the
  firmware switches to PP2S mode, says so on the debug output, and
  takes the reference; with the PP2S dead and the 1 PPS alive it
  switches back.  The mode byte and its count change once each way
  (`--watch-code` at `0x4d686` and `0x4d6b0`; `pll_init`'s 10 at
  `0x4ca20` at start): 1 and 5 at 70.9 s, 0 and 10 at 137.2 s.  In e'
  the pass counter is past 300 when the PP2S dies, and the firmware
  spends five minutes on the other TIMEREF before it changes mode,
  as read; the second switch of TIMEREF comes about 300 s after the
  first, the counter's 300 at 2 a pass with passes 2 s apart.
- *PE7 with no good reference (f).*  As read: PE7 toggles each 300
  passes, a pass a second here, for as long as none is good, with
  "Switched gps ref" on the debug output at each, not in the log.  In
  a it comes once, between the status screens at 290 s and 330 s.
- *The interval's 10 ns steps.*  As predicted, on the Z3817A's design
  (below).

*The lock and the interval.*  On the board file as it is, the bench's
feed and warm-up, the module hunts to TIMEREF2 as in a and locks: at
1520 s the status screen has `>> Locked to TIMEREF2` and
`[ TIMEREF2 1PPS Valid ]`, `:SOURce:SYNChronization:STATe?` answers
`LOCK`, `:SOURce:SYNChronization:FFOMerit?` `+1`,
`:DIAGnostic:REFerence:STATus?` `+2,+1,1,0,1`, the bench's answer of
2026-11-11, `:DIAGnostic:TEST:RESult?` `+0,ALL` and `:LED:ALARm?` 0,
and `0x4d4b0` never fails the unit (`--watch-code 4d554`).  Sampled
every 10 s from 1200 s to 1520 s, every single reading,
`:DIAGnostic:PTIMe:TINTerval?`, is 50 ns + k × 100 ns, and every mean,
`:SOURce:SYNChronization:TINTerval?`, a multiple of 10 ns, some between
two of the readings' grid points: the readings of a block differ, the
loop's steering carrying the reference edge across a clock edge, first
at about 1330 s.  With
PE7 selecting TIMEREF2 and the ready bit from the first report, no hunt
and no warm-up, the same holds from 500 s to 590 s, the reference edge
first crossing a clock edge at about 540 s, the status screen's
reference TIMEREF1 and `:DIAGnostic:REFerence:STATus?` `+1,+1,1,0,1`.
With a PP2S and VALID on TIMEREF2 and PE7 selecting it, the module
locks in PP2S mode (`:DIAGnostic:REFerence:STATus?` `+1,+2,1,0,1`), and
every mean sampled from 560 s to 740 s is an odd multiple of 10 ns,
some off the readings' grid: steps of 20 ns, the five readings of a
PP2S block.  (**Emulated**; `tests/boot_z3817a.rs`,
`the_z3817a_locks_to_valid_and_a_1pps_and_reads_on_its_grid`, and,
ignored for their length, `the_z3817a_locks_on_the_bench_feed_as_its_log_has_it`
and `the_z3817a_locks_to_a_pp2s_and_its_mean_steps_by_20_ns`:
`cargo test --release -p smartclock-emu --test boot_z3817a -- --ignored`.)

Against the bench of 2026-11-11: there, every single reading was
−50 ns and the means −30, −40 and −50 ns.  Each is on the emulated
grids, and the means' values say the bench's readings were mostly
−50 ns with a few +50 ns, as the emulated readings are a mix of
neighbors.  Where the emulated loop holds the readings, and how often
they change, depends on the board model's oscillator, which is noiseless and
on frequency unless given otherwise (`docs/emulator.md`, "The
oscillator"), and on its reference, exact on board time: not the
bench's, so the values themselves are not compared.  The model's
reading is the trace's arithmetic, count × 100 ns + 50 ns − 0.4000003 s,
so a mean the loop holds near 0 puts the internal 1 PPS about 100 ns
early on the reference, the offset `z3817a-trace.md` leaves open
("Confidence"); the bench cannot show it without a counter on the two
1 PPS.

*The warm-up.*  The board file's oscillator says it is ready
(`efc-monitor`'s `ready_seconds`) 784 s after power-up, a fit to the
bench unit's log, not a reading of its oscillator: on the bench's feed
the emulated log then has "GPS reference valid" at 00:05:16 and "GPS
lock started" at 00:14:11, where the bench's has 00:05:19 and
00:14:11.  The first is the hunt's (a), whatever the warm-up.  The
second follows the ready bit by a little over a minute, `fine`'s first
fit and its steps: the oscillator is on frequency at the dump's
lifetime record's EFC, where the loop starts, as every board's is
(`docs/emulator.md`, "The oscillator the EEPROM describes"), so `fine`
finds next to nothing to pull in, and a second of the ready bit
either side of the fit moves the lock by a second.  The ready bit is
the oscillator's own word that its oven is warm, so the fit reads the
bench's lock as an oscillator ready some thirteen minutes after a
power-on.  The oscillator's own warm-up and noise (`--ocxo-warm-up`,
`--ocxo-white-fm`, or the board file's `ocxo` `warm_up` and
`white_fm`, which the command line's take the place of only when
given; `docs/emulator.md`, "The mc683xx backend") move it too; the
board file gives none, the oscillator noiseless.  A warm-up term in
the ready bit's place does not fit: with the bit left at 592 s, no
`warm_up`, within the 10811's bound (`docs/emulator.md`, "The
oscillator") or past it, brings the lock to the bench's.  The run
stays deterministic, the ready bit a board time and the noise seeded.
The tests whose subject is not the warm-up take the ready bit from the
first report.  (**Emulated**; `tests/boot_z3817a.rs`,
`the_z3817a_locks_on_the_bench_feed_as_its_log_has_it`, which
checks the two log entries.)

Until 2026-11-18 the board file gave the oscillator offset 0, on
frequency at the EFC's middle rather than at the record's EFC, which
`fine` then had to pull in, and the lock came four to five minutes
after the ready bit, not smoothly: the ready bit at 592 s put it at
00:14:12.  On that fit, with the FPGA's kind 3 sync modeled as the
Z3805A's, its restart no internal 1 PPS, the lock was 00:14:10, so
the firmware writes a kind 3 on its way to lock ("The sync on the way
to lock", below).

*The sync on the way to lock.*  **Read.**  One instruction writes the
FPGA's sync field: `counter_arm` (`0x45760`) calls `counter_set_sync`
(`0x4557a`) at `0x457ea` with the kind `sync_request` (`0x4555a`)
left in the arm's record at `0x1024fc` (`+0x10` the kind, `+0x12`
the count, `+0x0e` and `+0x0f` set to 2), and only `interval_next_reading`
(`0x4a338`, at `0x4a41e`) and `interval_rearm` (`0x4a42e`, at `0x4a486`)
call `counter_arm`.  `sync_request` asks for kind 3 from `sync_perform`
(`0x4a292`, its call at `0x4a2c0`), from `interval_next_reading` and
`interval_rearm` given 2 (`0x4a3fa`, `0x4a452`), and from the console's
`diag_sync_imm` (`0x2afce`, at `0x2afd6`); `diag_clk_synch` (`0x2afba`,
at `0x2afc4`) asks for any kind, and `fine_sync_adjust` (`0x4a1b8`) for
kinds 1 and 2 through A2 (the table of `z3817a-3752.md`, "The sync
field").  `sync_perform`,
which `fine` (`0x4a6f2`) alone calls (`0x4a7a2`, `0x4acfc`), asks for
kind 3 when the byte at `0x102a82` is set, or when the reading it is
given, made positive (`0x23586` clears a float's sign), exceeds the
float at `0x1023ee`; it then clears `0x102a82` and `0x102a8c`.  At
`0x4a7a2` it is `fine`'s state 1, its first reading, and `fine` goes on
to state 2 if it synced and 4 if not, then calls `interval_rearm`
(`0x4a7d8`), whose `counter_arm` writes the kind.
`efc_calibration_measure` (`0x4da40`) has two kind 3 paths of its own:
its step 0 calls `interval_next_reading` with 2 (`0x4dae6`,
`0x4daec`), and its step 5, having set the EFC to the next tenth of
its range, `interval_rearm` with 2 (`0x4dca4`, `0x4dca8`).  `coarse`
(`0x4a516`) has two as well, as the table of `z3817a-3752.md`, "The
sync field", has them: its start
calls `interval_next_reading` with 2, and each EFC step
`interval_rearm(INTERVAL_ARM_SYNC)`.

*The threshold.*  **Read.**  The float at `0x1023ee` is
`limit_threshold`, `nv_settings` (`0x1023d2`) `+0x1c`, where the
58503A's layout has it (`structures.md`, "The NV register"): its one
reference in code is `sync_perform`'s (`0x4a2a8`), and the one pointer
to it in the image is the `value` of
`:SOURce:ROSCillator:LIMit:THReshold`'s numeric descriptor (`0x448e0`,
`+0x16`), whose setter and query (`0x40ac6`, `0x40b00`)
`:SOURce:SYNChronization:LIMit:THReshold` shares; its minimum,
maximum and step are 3e-7, 1 and 1e-7 (`0x448d0`, `0x448d4`,
`0x448d8`), and its flag 2 saves it in the NV register.  No console
word writes it: `sync_imm` and `clk_synch` ask for a sync themselves.
Its default is 1.0e-5 (`0x3727c5ac`) at `nv_settings_defaults`
(`0x4146e`) `+0x1c`, `0x4148a`, which `nv_restore` (`0x4360e`) copies
over the settings (`0x43688`) when neither NV record is good; else the
record gives it.  The bench unit's record 0 (EEPROM `0x4000c0`, tag
"M1", its checksum good by `nv_checksum`'s rule, `0x436da`, over
`0xa0` bytes) holds the same bytes at `+0x30`, beside
`holdover_limit_threshold`'s 1.0e-6.  Its unit is the second:
`sync_perform` compares it with the reading made positive, which
`counter_read` leaves in seconds, and syncs when the reading is the
greater (`float_compare`, `0x4a2ae`; `bles` at `0x4a2b6`), so a
reading more than 10 μs off asks for kind 3.

**Emulated**, on the bench's feed and warm-up (the board file as it
is), `--watch-code` at `0x457ea`, `0x4a292`, `0x4555a` and `0x4a29c`: the one
kind 3 is `fine`'s first reading's, seconds after the ready bit at
784 s.  `fine` calls `sync_perform` from `0x4a7a2` with a reading of
more than a tenth of a second, the internal 1 PPS free-running since
power-up; `0x102a82` is clear (`0x4a29c` runs), so the size of the
reading asks for the sync, `limit_threshold` 1.0e-5 at the comparison
(`0x4a2ae`) of this and every later call; `sync_request` follows from `0x4a2c6`, and
`counter_arm`, returning to `interval_rearm` (`0x4a48c`) and that to
`fine` (`0x4a7dc`), writes kind 3.  The later calls of `sync_perform`,
from `0x4acfc`, have readings under 10 us and ask for nothing;
every later write is kind 1 or 2, a step of a clock, from
`fine_sync_adjust`'s requests (its returns `0x4a1f4` and `0x4a21e` for
kind 1, `0x4a250` and `0x4a278` for kind 2), all before "GPS lock started"
at 851 s.  No request comes from `coarse` or
`efc_calibration_measure`, nor from `interval_next_reading`'s or
`interval_rearm`'s own kind 3.  So the kind 3 whose restart moved the
lock by a second (above) is the start of `fine`, not of the lock, and the Z3817A's design's
restart of its internal 1 PPS on it (`docs/emulator.md`, "The interval
counter") is what the firmware's first fine reading meets.
(`tests/boot_z3817a.rs`,
`the_z3817a_syncs_by_kind_3_once_on_the_way_to_lock`, ignored for its
860 s of board time, which checks each of these.)
