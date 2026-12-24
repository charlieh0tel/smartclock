# How the Z3805A 1.01.03's C was written

The waves that wrote the Z3805A 1.01.03's C, 2026-11-12 to 2026-11-15
([`PLAN.md`](../../PLAN.md), "The firmware in C"): the C the export
needed by hand and the hand rows of each wave, what the function check
found and how each was cleared, how the image's own C was copied and
written before it joined `common/`, and the join.
[`firmware/z3805a-1.01.03.md`](../firmware/z3805a-1.01.03.md) says
what holds now; **read** and **inferred** mark what they mark there.

Its names are as of 2026-12-13, when it moved here, and are not renamed
after.

## The export and the checks

The image shares `common/` since the join ("Joining `common/`", below).
Until then its export took `headers=` in place of the first
`rewritten=`, which had it include common/'s headers and bindings and
none of its C; the join dropped each copy of what `common/` defines.

The hand-written C is the 58503B's, copied, each function in it
identical or relocated in the diff against the 58503B, its comments'
addresses moved to this image's by the functions and labels of the
same name: all of its `rewritten/` but `gps_oncore.c`,
`gps_reports.c`, `nv.c`, `monitors.c` and `scpi_diagnostic.c`, whose
functions are changed or missing here, and of its `installer/` all but
`installer_scpi_diagnostic.c`, for the same reason; `bindings/sci_token.h`
less the installer's SCI token routines, which this image's installer
does not have.  `pps.c`'s `pps_interrupt` is the image's own, the
3543B's relocated: each 1PPS it ticks the clock, sends the time code
(`timecode_pps_send`), and broadcasts the GPS time and date at the
pulse (`0x12f08`), without the 58503B's front panel signal and seconds
phase pulse.  From the Z3815A 4010, the second base, each identical
or relocated in the diff against it: `gps_nmea.c`'s date and time
parser, `nmea_date_time_parse`, the decoders of the `tps` and `anc`
dates and times that call it, `GLL`'s angle and height encoders and
`nmea_angle_format`, with the static helpers they take, and
`screen.c`'s `format_dms`, their comments' addresses this image's.
The serial drivers' C is this image's own, read from its code, the
Z3805A 3543B's and the Z3815A's where the instructions are theirs:
`duartb.c`, channel B's polled write, line reader, reconfiguration,
the console's polled writes and the loopback test; `duarta.c` and
`duartb.c`'s loopback receives, through `duart.h`'s
`duart_test_receive`, which keeps what comes back; and `sci.c`, the
SCI's init, reconfiguration, write and line reader and `sci_putc`.
Where image_diff calls a routine relocated against a base, its
interrupt masks and fields may still differ, which image_diff masks:
this image's `duartb_reconfigure` holds the interrupts at level 7
where the 3543B's holds them at 2 (`0x1dd42`), and its
`sci_reconfigure` keeps the flow byte otherwise than the Z3815A's
(`0x201f2` to `0x20202`).  `gps_requests.c`'s `gps_request_post` is
its own too: it takes a step from an argument of its own and passes
the arguments as given, where the Z3815A's takes the step from its
arguments' first long, and marks the other settings' result beside
the monitors' (`0x4da96` to `0x4dace`); `pll_gps_control.c`'s
`gpsx_send`, the loop's request, is the Z3815A's, whose message the
decompiler built in its frame's locals.  `records.c`'s parameter
record routines are this image's own, read from its code (`0x32a4a`
to `0x32c3e`): the Z3815A's save and presets, where the decompiler's
save filled the record through one local's address, and the 58503A's
read, which takes the SCI's defaults whatever the record holds; and
its lifetime record's update is the Z3815A's, whose instructions this
image's are but for their addresses (`0x32592` to `0x3268e`).
`pll_gps_control.c`'s `gps_init_sequence` and `gps_selftest_run`, the
sequences the loop steps, are the Z3815A's over this image's request
codes, but that the self-test takes 0 from the link reset's reply
where the Z3815A's takes the engine's word (`0x4731a`), and waits for
the engine's up to 65 tries, not 30 (`0x4736e`); `gps_nmea.c`'s
`gps_request_build` is the Z3815A's, its instructions the same but for
this image's codes (`0x54462` to `0x5447e`).  `monitors.c` is the
58503B's `hmon_channel_read` and `adc_averages_print`, of its
`monitors.c`, and the Z3815A's `monitor_average_add` and
`monitor_filter_add`, each relocated in the diff against its image,
whose instructions this image's are but for their addresses
(`0x22ffa`, `0x2c686`, `0x230b6`, `0x2313c`).

The installer's C is the Z3805A 3543B's, whose installer this image's
is byte for byte, at its addresses: each of `installer/`'s files
`common/installer/`'s and the 3543B's own
`rewritten/z3805a-3543b/installer/` file of the name, one after the
other, under a header saying so (`common/` is not edited, nor the
3543B's tree), and `duart.h`'s flow byte, echo and line reader, which
its channel B driver takes, from the 3543B's `duart.h`; the rest of
that header, its channels' self-tests, is the 3543B's primary's, whose
loopback test differs from this image's.  The installer's channel B
driver state, `installer_duartb`, is typed `installer_duartb_driver`,
the 3543B's `duartb_driver`, where this image's primary `duartb_driver`
is its own (`z3805a-1.01.03.md`, "A DUART, and an SCI"), its send's count at `+0x4`
(`0x1d784`), and
`check-layout.c` asserts the installer's records at the 3543B's
addresses.

The fifth wave's C is for the functions the check found the
decompiler's reading wrong for ("What failed" below), each compared
with this image's instructions.  From the 58503B, over this image's
addresses: `debug.c`'s `exception_name`; `log.c`'s `log_erase` and
`log_event`; `scpi_validators.c`'s `clamp_double_to_step_and_limits`;
`gps_oncore.c`'s `oncore_position_message`, without the time status
that one keeps and with this image's bit for the height above mean sea
level; `bindings/softfloat.h`'s `double_divide_pointer`; and
`screen.c`'s `status_snapshot`, `status_screen` and
`status_screen_position`, on this image's record (`z3805a-1.01.03.md`, "Types"), the last
because the decompiler loses the arguments of a `sprintf` called
through a register (`0x4b71e`), so that gcc's copy ran off the stack.
From the Z3815A: `scpi_source_ptime.c`'s `:PTIMe:TDATe:DEFault?`.
From `common/`: `spool.c`'s `spoo_run`, and `arithmetic.c`'s
`random_dither`, whose table the decompiler reads by its offsets from
`start_nothing` and `powers_of_ten_float` (`0x12c88`, `0x12c94`),
which gcc's copy lays elsewhere, so that `hmon_task`'s EFC writes
differed.
Read from this image's own code: `main.c`'s `root_task`, the 58503A's
in its shape without the front panel's task; `pll_stages.c`'s
`efc_calibration_fit_linear`; and `monitors.c`'s `hmon_channel_step`
and `hmon_task`, with the 58503B's `watchdog_report`, whose restore of
the status register after it services the watchdog the decompiler
drops (`0x24a44`), so that gcc's task ran on in supervisor mode.

Wave 1's `tps_date` row, a
label inside `gps` (its `tps.leap_date`), is gone with the record laid
out.  The second wave's rows name the NMEA routines this image has and
the Z3815A has not, or has elsewhere (`nmea_tst_commit`,
`nmea_anc_commit`, `nmea_anc_channels_commit`, `nmea_acc_commit`,
`nmea_decode_anc_satellites`, `nmea_decode_ssd_e`,
`nmea_pps_mode_commit`, `gps_channel_count_from_model`).  The third
wave's name the serial routines and RAM (`z3805a-1.01.03.md`, "A DUART, and an SCI"),
`selftest` (`z3805a-1.01.03.md`, "Types"), and `gps_time_raim_supported`
(`0x527da`), which returns `gps.engine_high`'s time RAIM bit, as the
Z3815A's of the name does its own, where the 58503B's rows name it
`gps_channel_count_update`; `gps_init_sequence` (`0x473e0`), the
Z3815A's of the name changed at 1.000, where the 58503B's diff finds
its own replaced; and the three results `gps_request_post` marks
pending, `command_monitor_result`, `status_monitor_result` and
`setting_other_result` (`0x101c38` to `0x101c3a`), for senders 4, 5
and 3, and `gpsx_send`'s count and wait, `gpsx_sent_count` and
`gps_ack_wait_count` (`0x10336a`, `0x103354`).  The fourth wave's
name the interpolator's calibration record, which `counter_calibrate`
passes `interpolator_calibrate` (`interpolator_calibration_state`,
`0x102a82`), and `fine`'s readings and fit sums, as the Z3815A lays
them (`fine_readings` to `fine_ti_max`, `0x102b2a` to `0x102c0a`), and
give `duart_loopback_test_b` and `duart_test` no result, as the
3543B's: what their last call, `set_interrupt_mask`, leaves in D0, the
status register with its caller's condition codes, no caller reads
(`0x18070`, `0x1922a`); and `parameter_record_read`'s byte result and
the clock event `lifetime_update` keeps, `lifetime_event`
(`0x10278a`); `gps_request_build`'s prototype and
`gps_request_descriptor` (`0x5286a`); the health monitor's channel
table, `hmon_channels` (`0x235f4`), the 58503A's layout and order; and
the survey's finish request
and its source, `douglas_finish_requested` and
`douglas_finish_nv_argument` (`0x10335c`, `0x10335d`).  The fifth
wave's name what its C calls and reads: the three routines the check
could not name (`efc_calibration_fit_linear`,
`oncore_selftest_generic`, `double_divide_pointer`, with
`gps_antenna_sense_set`, `0x51cce`), `exception_name`'s digits and
its unknown name's buffer (`unsigned_to_digits`,
`exception_unknown_name`), `holdover`'s prototype, the status screen's
routines and snapshot (`status_screen` `0x4c1ae`,
`status_screen_print` `0x4c9aa`, `status_screen_sync` `0x4b35e`,
`status_screen_time` `0x4b63a`, `format_level`,
`format_satellite_cell`, `bits_4_5_any`, `status_screen_snapshot`
`0x101c3c`, `gps_status_print_count`, `:SYSTem:PRINt`'s parameter
descriptor), the health monitor's (`board_leds_change`,
`gps_pps_dead_update`, `lamps_compose`, the watchdog's counts at
`0x10102e` to `0x101032`, the 1PPS check's flags at `0x102746` to
`0x102748` and the lamps' at `0x10274a` to `0x10274c`),
`scpi_input_source`, the request translation table
(`gps_request_translations`, `0x551f4`), `pll_scpi_send_to_loop`'s
request record and `nmea_decode_satellite_bits`.  The sixth wave's
name the routines a base's rows name and this image's left `FUN_`,
each identical or relocated in its diff against that base
(`boot_duartb_loopback_check`, `boot_duart_early_init`,
`status_report`, `status_summary_update`, `gps_receive`,
`oven_warmed_up`, `efc_set`, `leap_ack_ask`, `leap_ack_finished`,
`record_float_or_default`, `power_on_reset_boot`,
`long_array_get_three_bytes`, `uptime_interval_passed`,
`max_loop_time_done`); give `drtb_puts` its count, a word its callers
push (`0x1d75c`; `0x1de6a`, `0x1ded0`), as `sci_puts` has; and put
`measured_uncertainty_compute` at its entry, `0x413da`, where the
Z3815A's match began it at the action records before it:
`scpi_action_SER2_PRESet` (`0x413c2`) is a label row there, which
tells `seed_names.py` the carried function's place is data.  The
eighth wave's name the 41 routines left `FUN_`, each read from this
image's instructions: those a base has at the same instructions by the
base's name, and this image's own by what they do, among them
`pps_interrupt_start` (`0x12fb4`), which `pps_init` calls where the
58503B's holds its two instructions, `hmon_check_outer_oven`
(`0x2341a`), the Secondary oven entry's check, which waits 100 checks
after `outer_oven_enabled`, `oven_warmup_bypass` and
`oven_warmup_seconds_get` (`0x235de`, `0x235ec`), whose seconds
`efc_clamp` and `hmon_check_efc` wait for, `es_status` (`0x13d3a`),
`gps_script_lookup` (`0x4db3c`) and the DUART's `duart_op0_write` and
`duart_output_reset_read` (`0x1e0ae`, `0x1e0e0`), which nothing calls;
they give the RAM the paired routines' same instructions place,
`outer_oven_checks` and `oven_warmup_bypassed` (`0x1025a8`,
`0x1025b6`) by this image's code; `pps_init` its result, D0 from before
its last call; `gps_time_local_get` its three pointers; and
`poll_monitor_queries` its one entry, before
`oncore_receiver_id_lines`.  The ninth wave's give `satellite_status`
and `satellite_elevation_azimuth` the list entry's cell with its
Doppler, a `satellite_screen_cell` (`0x4ab90`, `0x4acb6`), and name
the blank entry the list ends with, `satellite_status_blank_entry`
(`0x507d4`), the self-test table's first check, `lamp_test_command`
(`0x19218`), and `:DIAGnostic:ROSCillator:LTIMe:INIT`'s action,
`initial_loop_time_hold` (`0x46390`), which keeps the initial loop
time for `initial_loop_time_done` before `temporary_hold_set`.

## The function check

The image was unfinished (the firmware Makefile's `UNFINISHED_IMAGES`)
until its link check passed ("Joining `common/`"), its function check
running with no link check, any failures and all.

**What failed**, all cleared.  The installer's twelve cleared with its
names and C from the 3543B (its channel B routines, start-up, parameter
record and download and erase handlers).  The fourth wave's given
cases, states and known differences cleared the console's read, the
validators' clamps but `clamp_double_to_step_and_limits`, and
`enter_holdover`, and made the process report and `sci_putc` known; its
RAM names cleared the counter's states and `fine`; and typing
`duart_loopback_test_b` void cleared it.  The fifth wave cleared the
last sixteen, with C written by hand or, for the decompiler's reading,
a row's name, type or prototype ("The export and the checks");
`log_event` wanted the given cases and states of an image that logs by
a code as well (`LOG_EVENT_CASES`, `LOG_EVENT_BY_CODE_STATES`):

- The GPS task: the setting sender `pll_scpi_send_to_loop`, with this
  image's request codes (`z3805a-1.01.03.md`, "The GPS engine"); and
  `oncore_position_message`, carried Oncore code, whose test of the
  receiver status the decompiler wrote against the complement of all
  eight bits for 0 (`0x525bc`).  The request builder, the init
  sequence and the self-test, with `selftest_gps_with_lamp`, which
  runs it, had cleared with their C and this image's request codes;
  the NMEA date parser, decoders and encoders with the Z3815A's C; and
  the third wave's `gpsx_send` and `gps_request_post` cleared
  themselves and `gps_diag_sequence`.
- The records: the log's erase and event writes, and `root_task`.
  The parameter record's C had cleared its save, read and presets and
  the start-up that reads it (`system_init`, `primary_start`), and the
  lifetime record's its update and `clock_set`, which calls it.
- The health monitor: `hmon_task`, by its own C, `random_dither`'s
  and `watchdog_report`'s.  `monitors.c` had cleared the channel read,
  its averages and filter, the ADC report and the queries that read
  them.
- The status screen: `status_snapshot`, `status_screen`,
  `status_screen_print` and `:SYSTem:PRINt?`, by the record's layout
  and `status_screen_position`'s C.
- The rest, each its own: `holdover`'s result, by its prototype;
  `clamp_double_to_step_and_limits`, `:PTIMe:TDATe:DEFault?`,
  `exception_name`, and three routines named from what they do:
  `efc_calibration_fit_linear` (`0x488bc`), `oncore_selftest_generic`
  (`0x51cfe`) and `double_divide_pointer` (`0x62aca`).

## The link list

`make check-link IMAGE=z3805a-1.01.03` passes: the image links from
its hand-written C, `common/`'s and its own, and its assembly alone,
every function required (`rewrite.md`, "The link check").  It failed
while any function was the decompiler's reading, and `make report-link
IMAGE=z3805a-1.01.03` listed those, marking the ones `common/` defined
already, which the join brought; it lists none now.  What follows is
how the image's own C was written before the join, when the image did
not share `common/`.  The sixth wave wrote the image's own that a base's
hand-written C has: each function image_diff calls identical or
relocated against the 58503B 1.01.04, the Z3815A 4010 or the Z3805A
3543B, copied from that base's file into this tree's file of the name
under a header naming the base, with the statics, constants and header
lines it uses.  gcc's code for each copy was compared with this
image's instructions, addresses apart, before the function check ran
it; a copy that did not compile over this image's types, whose
instructions differed, or whose base name names another routine here
was left to the decompiler.  A comment's address is this image's,
found by the base's symbol, or by the base's bytes or its table's
strings in this image's ROM.

The devices and the start-up: `boot.c`, `startup.c`, `duart.c`,
`fpga.c`, `leds.c`, `nv.c`, `selftest.c`, `klok.c` and `string.c`, and
more of `duartb.c`, `sci.c`, `debug.c`, `os.c`, `arithmetic.c`,
`math.c` and `stdlib.c`.  The SCI's device routines (`sci_port_write`,
`sci_port_open`, `sci_port_close`, `sci_printf`, `sci_settings_done`,
`sci_puts_polled`) are the Z3815A's channel B device's, device 3 in
both I/O tables and the SCI here, and `console_write_counted` the
58503B's `sci_port_write_counted`, device 0's minor 1, channel B
here.  `gpt_init`'s body is `startup.h`'s, the 58503B's, which forces
PWMB too, where `common/startup.h`'s, this image's installer's, does
not: `magic-allow.tsv` allows the constants both define.  Two are
read from this image's own code, the decompiler's reading wrong where
the function check does not look: `drtb_puts`, whose restore of the
status register after it raises the interrupt level the decompiler
drops (`0x1d7ae`), and `duart_test`, whose log calls through a
register the decompiler gives the wrong arguments (`0x1e832`,
`0x1e862`).  `sci_putc_polled`, `sci_puts_polled` and
`print_exception`, with the same defects in the decompiler's reading,
are copies, each checked against its instructions (`0x1f77a`,
`0x20412`, `0x11b16`, `0x11b42`).

The services: `calendar.c`, `leap.c`, `status.c` and `timecode.c`, and
more of `clock.c`, `log.c`, `monitors.c`, `records.c`, `console.c` and
`screen.c`, with `gps.h` and `pll.h`, what the copies share.  The log
keeps an entry's format by its address, and `log_read` knows two by
theirs, this image's (`0x33c16`, `0x33c49`), which the export names
nothing at; its `sprintf` through a register has the decompiler's
arguments right (`0x336ac`).  The time code's continuous setting
allows the SCI's asynchronous sends (`0x14240`), where the Z3815A's,
whose C it is, allows channel B's.

The SCPI handlers and the port layer: `scpi_alarm.c`, `scpi_common.c`,
`scpi_diagnostic.c`, `scpi_douglas.c`, `scpi_engine.c`,
`scpi_format_data.c`, `scpi_kenneth.c`, `scpi_led.c`, `scpi_output.c`,
`scpi_port.c`, `scpi_robin.c`, `scpi_source_gpsystem.c`,
`scpi_source_pulse.c`, `scpi_source_roscillator.c`, `scpi_status.c`
and `scpi_system.c`, and more of `scpi_source_ptime.c`, with `scpi.h`:
the port layer's numbers, 1 the SCI and 2 channel B, the SCPI port
and the console (`0x2a510` to `0x2a638`), and the console port's
object, this image's, `console_port` (`0x2a4d2`), which
`scpi_console_port` and `sci_scpi_port` both return.  The
task at `0x2a8fe`, `scpi_task`, runs port 2, channel B's.

The loop and the GPS side: `gps_receiver.c`, `gps_reports.c`,
`pll_aging.c`, `pll_reading.c`, `pllc.c`, `pllp.c` and `ti.c`, and
more of `gps_nmea.c`, `gps_oncore.c`, `gps_requests.c`,
`pll_gps_control.c` and `pll_stages.c`.  `measured_uncertainty_compute`
is the 58503B's C, where the decompiler's body passed the wrong
arguments at a variadic call through a register and the function
check let it by.  The flag `pllp_task` sets after a reboot is
`pllp_rebooted` (`0x103328`).

The changed routines, those `image_diff` scores 0.70 or more against
a base whose hand-written C fits, each ported and then read against
this image's body, since the function check does not tell a wrong
constant, call or string where its cases never reach it: `records.c`
with `records.h`, and more of the SCPI, GPS, loop and device files.
Where this image differs the C follows it: the port routines answer
for port 2 (`0x2a596` to `0x2a610`); `scpi_input_source` gives the one
source (`0x2a678`); a time code is allowed from source 0 alone
(`0x2fa20`); `fpga_read` runs at interrupt level 1 (`0x407b6`) and
`duart_output_bits` in supervisor mode (`0x1e21c`); the scripts end at
`0x8e`; the senders' table is this image's (`0x4f816`); and
`:SYSTem:PRINt?` passes `status_screen_print` 0 (`0x321b8`).  The
request ring's routines brought out that `smartclock.h` carried the
58503B's 26-byte request: this image's is the Z3815A's 28 bytes, its
ring's `read` at `+0xa8` (`request_ring_put`, `0x4d6d2` to `0x4d6da`),
the code and argument mode as received kept at `+0x14` and `+0x16`
(`gps_count_response`, `0x4d63e`).

The eighth wave wrote what its names unblocked and the changed
routines it could read through, each against this image's instructions
after the function check, which had passed ports wrong where its cases
never reach.  `gps_time_local_get` gives a third pointer, the status'
fraction of a second (`0x522c6`), and `:DIAGnostic:GPSystem:TIME?`
answers the date first and the fraction last (`0x2beea` to
`0x2bf20`), the 58503B's order, where the Z3815A's answers the time
first; `gps_position_get` wants position hold, `field_6cb` or
`field_6cc`, and takes the MSL height by `engine_high`'s bit (`0x52238`
to `0x5226e`); `drtb_release_for_timecode` closes device 0's minor 1,
channel B's (`0x1e098`), not the SCI's; and `format_satellite_cell`
writes "Isolat" for an isolated satellite.  `efc_clamp` and
`hmon_check_efc` wait for `oven_warmup_seconds` through
`oven_warmup_seconds_get` (`0x24852`, `0x24962`), where the 58503B's
test the uptime against a constant; `es_build` takes its status bits
and the offset from `es_status`; and `pps_init` calls
`pps_interrupt_start`.

A re-read of 40 of the earlier waves' ports against this image's
instructions, those differing from every base's in their instructions,
names apart, taken across the files, found two wrong that the function
check had passed: `gps_init_sequence`'s failure text for the 1PPS
offset, which this image's has as "1PPS offs ack failure" (`0x47602`),
where the C had the Z3815A's "ant delay ack failure"; and
`oven_warmed_up`, which compares with the Oven entry's maximum in
`hmon_channels` (`0x22e84`), where the C had the constant.  Two
comments carried other images' claims: `hmon_convert_oven_unused` is
the Secondary oven entry's convert routine here (`0x23648`), and the
GPS request senders' are this image's (`0x4d0e8` to `0x4d67c`, the
senders' table at `0x4f816`).

The ninth wave wrote the routines the eighth had dropped as unread,
each read whole against this image's instructions: every instruction,
constant, string and callee's argument, its jump tables by their bytes,
and the base's C by a diff of the two images' instructions, addresses
apart.  `satellite_elevation_azimuth` keeps a satellite's Doppler too,
none (`-0x8000`) where it takes the position's (`0x4ab5e`);
`satellite_status_list` takes a third list, the satellites used or on
a channel and not used (`0x4ad3e` to `0x4ad54`); `selftest_gps` tells the eight-channel engines, the GT-77
and GT-80, by `engine_high`'s model bits (`0x181d4`); `gps_count_response`
keeps a setting sender's other result (`0x4d5d2`); `gps_print_time_raim`
prints the last alarm's time and date (`0x499a0`); `gps_print_average`
takes the MSL height by `engine_high`'s bit (`0x4a184`);
`:DIAGnostic:GPSystem:CHOE?` answers twelve satellites (`0x2ecb4`); and
`lamp_test_command` (`0x19218`) and `initial_loop_time_hold`
(`0x46390`), named from their instructions, are the self-test table's
first check and `:DIAGnostic:ROSCillator:LTIMe:INIT`'s action.

It then wrote, read the same way, the counter's and the FPGA
registers' routines, the Z3805A 3543B's but `counter_arm`, which here
also sets the interpolator's reference to the high one (`0x40d3a`);
the PLL's SCPI request's `get_setup_vars` and `pll_scpi_needs_loop`;
the GPS task's steps that fill a ZDA's, a GLL's and the Time RAIM
setup's arguments (`gps_task.c`), and the NMEA framer's three error
actions, the Z3815A 4010's; and `status_init`, `sci_port_read` and
`sci_echo_none`.  Reading them corrected three types this image's
`smartclock.h` had from other images: the counter's configuration is
the Z3805A 3543B's, 0x20 bytes with its calibration and sync fields
(`0x102a62`); `gps_counts` is 0x44 bytes, with four words no operand
names before its unknown responses (`0x101a8a`); and `fpga_bit_table` has
six entries, the Z3805A 3543B's (`0x41360`), not the Z3815A's eight.

Last it wrote the small routines no file of this image's had yet: the
SCPI console port's read, write and end-of-input methods, the echo that
does nothing, `drtb_timecode_released`, `oscillator_type_most`,
`return_one`, `gps_status_alternate`, `pulse_program`,
`:DIAGnostic:TEMPerature?`, and `holdover_ti_reset`, which here clears
only the largest TI magnitude (`0x43ff4`).

The tenth wave began with the names and types the ninth found
wanting, each read from this image's instructions: the sixteen scripts
`gps_script_lookup` returns and the empty one (`gps_script_76` to
`gps_script_8b`, `gps_script_none`), each to its NULL; the command
log's entry and cursors (`z3805a-1.01.03.md`, "Types"); the SCPI echo's text, count and
`:DIAGnostic:QUERy:RESPonse?`'s copy (`scpi_echo_text`, `0x103850`;
`scpi_echo_length`, `0x103a7c`; `scpi_echo_response`, `0x103a9a`); and
channel B's `released_for_timecode` (`+0x4d`), which
`drtb_release_for_timecode` sets and the transmit interrupt clears at
an asynchronous block's end, signaling the SCPI task (`0x1ec18` to
`0x1ec38`).  It dropped two enumerations of the Z3815A's FPGA that
nothing here used, and corrected notes and comments that cited other
images' addresses.  Two of the ninth wave's routines are not routines
here: `return_one` (`0x4dd00`) and the routine then named
`gps_status_alternate` (`0x4ab58`) are the last instructions of
`gps_request_admitted` and `satellite_track_class`, which branch to
them, placed by their bytes' match with a base's; nothing calls
either.

It then wrote what those unblocked, each read whole against this
image's instructions as the ninth wave's: the command log's routines
(`command_log_clear`, `command_log_add`, `gps_print_command`,
`gps_print_command_log`, `clear_gps_debug`), whose senders' names are
this image's by `gps_print_command`'s jump table (`0x4ea02`);
`gps_script_lookup`, by its own (`0x4db5a`); the console's
`scpi_console_putc`, `scpi_format_response` and
`sci_scpi_session_init`; `drtb_send_async` and channel B's transmit
interrupt; `oncore_leap_pending_message`; and `timecode_pps_send`.

And the routines no file had yet: `raim_monitor`, which keeps an
alarm's date, time, sigma and twelve channels as it first detects it
(`0x4caa0` to `0x4cad6`) and calls it an alarm after 4 s
(`0x4cb0a`); `gps_periodic_send`, which sends the engine a sentence
each second, `int,GSV00`, a setting's query up to four in a row
(`0x4ddfe`), or `int,anc00,acc00` after 59 sends (`0x4dd44`), by
`gps_periodic` (`0x101a14`); `gps_request_descriptor`, into
`gps_sentence_descriptors` (`0x54e9e`); `nmea_decode_ssd_e` and the
rsd and rrm commit, `nmea_pps_mode_commit`; the port layer's
`port_status_model`, `port_status_report` and `port_report_errors`,
which answer for port 2 alone; `drtb_putc`, `sci_port_write_counted`,
`duart_op0_write`, `duart_output_reset_read` and
`diag_bypass_oven_warmup`; and `:DIAGnostic:TEST:FLASh?` and
`:DIAGnostic:GPSystem:DCXO?`, which fail, the first as an undefined
header (`0x2d324`) and the second as hardware missing (`0x2c82c`).

Last the lamps and two of holdover's: the latch has five lamps here,
mask `0x37` (`latch_lamps_write`, `0x1369e`), which `lamps_compose`
takes from `led_enabled`, `led_active` and `led_alarm` on bits 0 to 2
and the loop's GPS lock and holdover flags on bits 4 and 5 (`0x24f06`
to `0x24f3e`), and `latch_bit` names them so, where it had the
58503A's three; `holdover_ti_add` keeps only the largest TI magnitude
(`0x44008`); and `holdover_duration_count` takes the duration from the
uptime since `pll.holdover_start_uptime` (`0x441a2` to `0x441ac`),
where the Z3815A's counts seconds.

The eleventh wave began with the EFC calibration's table,
`efc_calibration_types` (`0x329ec`): two entries of three floats, which
`oscillator_type` indexes, `:ASLOPe`'s default and its two bounds
(`efc_calibration_type`; `z3805a-1.01.03.md`, "Types").  The seeding took its longs for
code, as three `entry` rows; the table's label and that of the long
after it, `erased_float_bits` (`0x32a04`), replace two, and the third,
at `0x329f4` inside the table, the seeding leaves out as not code
(`NOT_CODE_Z3805A_1_01_03`).  The status
monitor has a fourth state, `GPS_STATUS_MONITOR_WAIT_RECOVER`, by
`command_monitor`'s jump table (`0x4d1de`).  `latch_bit` loses the
58503A's two front panel lines: nothing calls `latch_bits_write`
(`0x13652`), and `latch_bits_set`'s two callers pass the lamps
(`0x189b6`, `0x189c8`).  `gps_restart` (`0x4dccc`) is no routine here
but the last instructions of `gps_link_reset` (`0x4dcc2`), which runs
into them; nothing calls it, and the join dropped its row.  And the notes of `gps`, `sci_scpi_port`
and `gps_selftest_run` cite this image's addresses.

Then the GPS task's monitors, the NV register and two of the loop's:
`command_monitor` (`0x4d020`) runs the command monitor, which after a
failed command queries the receiver every 20 s with the next query the
receiver takes (`monitor_query_next`, `0x4d480`) until the error
clears, and the status monitor, which goes by the uptimes of the last
tps and rrm commits where the Z3815A's counts status periods: fresh
within 4 s, the outputs requested again past 36 s, timed out on a miss
after that (`0x4d192` to `0x4d33c`).  `nv_save` (`0x34822`) and
`nv_load_slot` (`0x34b26`) pack the image's own 23 numeric and 19
setting descriptors into the register's longs, most significant bit
first.  `coarse` (`0x45c18`) is two steps here, arming the counter
synced and then plain, with none of the Z3815A's EFC step;
`pll_stage_status` (`0x470a8`) sets the lock and holdover lamps' flags
by two tables (`0x470d2`, `0x47152`); and `efc_calibration_defaults`
(`0x3274e`) and `efc_calibration_limits` (`0x3288e`) read the table
above.

Then the NMEA commits, the self-tests' device routines and the
calibration block.  `nmea_gsa_commit` (`0x5374a`), `nmea_gsv_commit`
(`0x53852`), `nmea_rrm_commit` (`0x53ba0`), `nmea_acc_commit`,
`nmea_anc_channels_commit` and the tps pair, `nmea_tps_commit`
(`0x53e3c`) and `nmea_tps_fields_commit` (`0x539ea`), move each
sentence's fields into the GPS record; reading them named the record's
leap second fields, which the tps commit fills (`0x53a18` to `0x53ac6`),
and put `oncore_status_fields.dop_type` at `+0x23`, where the GSA commit
stores it (`0x53802`).  `duart_loopback_test_a` (`0x1e3a8`) is channel
B's test on channel A, so both call one helper in `duart.h`, and what
comes back is kept for the console's `duart_debug` (`diag_duart_debug`,
`0x1c3ac`); `duart_counter_test`, `selftest_uart`, `lamp_test` and
`duartb_loopback_check` (`0x1edda`) are the rest of the DUART's
self-test.  `save_calibration_block` (`0x32690`) and
`calibration_block_read` (`0x328e0`) keep a second TC coefficient in
the block's long at `+0x18`.  `pll_scpi_command` (`0x43b1e`) sends only
a request from SCPI or the silent source to the GPS, and
`finish_scpi_cmd` (`0x438ba`) calls a numeric's done hook with the
index and source, as a setting's.  `hmon_check_antenna_current`
(`0x2358e`) gives 1 above 90 and -1 below 10; nothing calls it.  With
them `gps_print_status`, `gps_debug_status`, `leap_event_create`,
`gps_init` and `status_screen_time`.

`:DIAGnostic:CALibration:ROSCillator:GPS` (`0x2d332`) requests
self-test 15 of the loop.  `gps_diag_sequence` (`0x47bfc`) has eight
states by its table (`0x47c80`): the 58503A's six, with the tries of
each send and acknowledgment counted and the GPS's self-test failed
with no answer when they run out (`0x47cc4`, `0x47d10`, `0x47dca`), and
one each for tests 15 and 16, which step `efc_calibration_measure`
until it gives 1; test 15's runs into test 16's, so steps it twice a
call (`0x47e22`).  `diag_words_define` (`0x1c3f6`) defines the
console's diagnostic words from a table of 38-byte entries,
`diag_words` (`0x1ca14`, `diag_word_entry`), where the bases call
`pforth_define_word` once a word.  And `gps_pps_dead_update`
(`0x24be2`), `satellites_used_list` (`0x5214c`),
`gps_channel_count_from_model` (`0x5279a`), whose table gives 6, 8 or
12 channels (`0x527bc`), and `oncore_utc_offset_message` (`0x51da4`),
which nothing calls.

The twelfth wave began with names and types again.  `gps.engine_high`'s
bits 0 and 1 got their placeholders (above).  The Sat View page's
statistics, `satellite_view` (`0x1022c6`), are a record of `0x2c4`
bytes after the command log (`satellite_view_state`; `z3805a-1.01.03.md`, "Types"): a
nibble for each 5 degrees of azimuth and of elevation, the hours seen,
each hour's least and most satellites used and its average.  The poll
monitor's three fields are named for it: `gps.poll_monitor_enabled`
(`+0x708`), which step `0x6e` sets, was the status monitor's by the
58503B's name, and its state has an enumeration by `poll_monitor`'s
jump table (`0x4d3c4`).  Step `0x5c` prints the Sat View page here
(`0x4e7a4`), not the PPS's.  `gps_periodic_send` takes the two
arguments tps's commit pushes and does not read (`0x53a02` to
`0x53a06`).  `return_one`'s row is one added by hand, saying what the
tenth wave found, and the seeding drops the Z3815A's match of it at
`get_ffom`'s end (`0x431a2`).  And `check-layout.c` cites the loop's
state and its EFC history at this image's addresses (`0x102c14`,
`0x102c6e`).  With every bit of `engine_high` named the decompiler wrote
tests of it that are never true in two routines, so both are written by
hand with the types: `gps_pps_check` (`0x24c5a`) and
`scpi_set_DIAGnostic_GPSystem_DCXO` (`0x2c798`), which sends pllc its
three numbers while bit 0 is set and is hardware missing otherwise.

`gps.engine_low`, the word's low byte, got placeholders too
(`gps_engine_low_bit`): only the Oncore receiver ID's commits write its
bits 6 and 7 (`0x51ba2`, `0x51be2`, `0x51c12`), nothing calls those
here, and nothing in this image explains them.  With them
`gps_engine_ut_plus_set` (`0x51ba2`) is written: the GT-77's value in
`engine_high`'s model bits and the channel count for it, the height's
bit clear and the time RAIM's set, bit 7 set and bit 6 clear, tps's
date flag clear and the fix mode a position fix.

Four more read `engine_high`'s placeholder bits.
`gps_message_supported` (`0x52824`) answers for the TRAIM script,
`@@Bn` and `@@En` once the receiver's ID has come, by bit 1 or the time
RAIM's.  `gps_console_request` (`0x4e6f6`) is the Z3815A's by its jump
table (`0x4e720`), with the status snapshot always the screen's, the
survey's start and stop on `field_6cb` and `field_6cc`, and two steps
that go by bit 0: `0x68` clears `gps.surveying` while it is set, and
the PPS check sets the fix mode while it is clear.  `poll_monitor`
(`0x4d37e`) posts the next of `poll_monitor_queries` every 30 s, or
every 756 s with bit 1 and a UTC offset; the list is empty here.  And
`oncore_selftest_generic` (`0x51cfe`) makes an engine's self-test
response the Oncore's generic bits: with bit 1 as it came, the
antenna's current from the high byte; with bit 0 a six-channel
engine's bits moved above the channels' six and the rest folded; else
as it came, the antenna normal.

The Sat View page's three are written against the record.
`satellite_view_clear` (`0x4f386`); `satellite_view_gather`
(`0x4f3d2`), which puts each satellite used or on a channel into its
cell of the sky, a used one's signal strength as a level averaged with
the cell's (`0x4f4ca`), one only attempted as its Doppler's sign
(`0x4f524`), then keeps the local hour's fewest and most used and the
running mean of those on a channel and not used; it also gathers each
list's Dopplers in bins of 500 into two words of its frame, which
nothing reads (`0x4f5fc` to `0x4f65c`).  And `satellite_view_print`
(`0x4a6f4`), which prints the cells a line for each 5 degrees from the
top, its edge a `:` below the mask angle, then the hours' ranges of
satellites used by count, from the engine's channels down.

Of the loop's and the start's: `holdover_recovery` (`0x447ae`), the
Z3815A's states, with 2 waiting as 0 does; `powerup` (`0x469c2`),
which logs the first satellite and the GPS reference's validity once
each (`first_satellite_logged` `0x102c12`, `gps_reference_logged`
`0x102c13`) and goes from GPS to the fine frequency setting, leaving
coarse to a state nothing sets; `sync_perform` (`0x4596e`), which
syncs the outputs when a sync is asked for, the TI passes the limit
threshold or, in the power-up stage, 10 us; and `pll_init` (`0x47e54`).
`system_init` (`0x12d68`) runs `system_defaults_init` on every start
and restores nothing from the preserved region, whose restore word
only says what start this was (`preserved_region_restore`'s
`WARM_STARTED`, `0x12e2e`): a warm start logs the reset's cause and then
starts the clock afresh all the same (`0x12e94`).
`scpi_set_SYSTem_LANGuage` (`0x320a8`) takes `"PFORTH"` and
`"INSTALL"` from the SCPI source; `"PRIMARY"` is an illegal parameter
value here.

`timecode_update` (`0x13f94`) builds a request's time code
(`timecode_request`, the three globals in a row at `0x104866`): T1 of
the GPS seconds at the next 1PPS or T2 of the clock's next second,
with a checksum and a line end; a format of 6 leaves the text it was
given, at the length given (`TIMECODE_LENGTH_KEPT`), which nothing here
stores; any other is a bare line end (`0x141e2`).
`scpi_query_DIAGnostic_QUERy_RESPonse` (`0x2c924`) copies the
responses the SCPI source has echoed since the last command; from
another source its count, text and copy are the registers the caller
left.

The NMEA framer's last three.  `gps_response_match` (`0x5466e`; its
jump table at `0x546b8`) is the Z3815A's: a GLL's answer GGA within
12 mas of the sent position, an `rrs`'s `rsd` with its three fields,
a set's `ssd` with the field of the set's letter.  `nmea_tst_commit`
(`0x53c12`) fills the receiver ID's lines from the software's part
number, sets `engine_high`'s bits and the channel count for the model
and the cable delay's correction for one software, and for a result of
0 the self-test's failures.  `nmea_sentence_decode` (`0x544d0`)
decodes a framed sentence by `nmea_sentences` (`0x54dee`, twelve
entries, a NULL name the last): its length, its commas and each
field's length against the entry's, then each field's decoder with
the kernel's preemption off, the commit last.  For `ssd` from an
engine of twelve channels it takes `nmea_ssd_decoders_twelve`
(`0x54ce0`) in `nmea_ssd_decoders`' place (`0x54c9a`; `0x54586`,
`0x545e8`): the same without field 4's, the rest one field earlier.
A NULL address counts as an address error, an unknown name as an
unknown response and a length or a field out of place as a data
error.

And three that print.  `status_screen_sync` (`0x4b35e`; its jump
table at `0x4b39e`) gives the screen's GPS 1PPS state, assessing and
questionable with a dot more at 27, 53 and 77 percent of their
periods (`0x4b3ee` to `0x4b490`), and synchronized to UTC, or to GPS
time with `:DIAG:GPS:UTC` off.  `gps_print_process_monitor`
(`0x4ebc8`) is the Z3815A's with this image's status monitor states,
"wait-recover" among them, and its timed-out flag (`+0x707`).
`gps_print_instrument_state` (`0x49dea`; its jump table at `0x4a010`)
is the Z3815A's under "Satellite Tracking", the leap second's date,
time and sign from gps's own fields, which the tps commit fills.

The thirteenth wave first checks the twelfth's types against this
image, and corrects what came with another image's text.  The layout
check's blocks stand at this image's addresses: the command mailbox
(`0x10333e` to `0x103354`), the EFC calibration's fields (`0x10338e`
to `0x1033c4`) and the two references' records (`0x101986`,
`0x10199c`); the n3 lock's fields, which this image has no stage
for, are gone from the types and the check.  `bit_is_set` (`0x4bbfe`)
takes its bit as a long here (`0x4bc00`; its callers push one,
`0x4bc18`, `0x4ccd4`), where the port had the Z3815A's word.  Hand
rows say so, and name `sample_values_defaults` (`0x322e4`),
`gps_response_match` (`0x5466e`), `efc_calibration` (`0x10338e`) and
`gps_reference_last_state` (`0x10258a`), the GPS reference's state as
`gps_receiver_status_update` last stored it, which nothing else reads.

Then two of the image's own.  `qspi_queue_setup` (`0x206c4`; its
jump table at `0x20710`) is the 3543B's but for device 0, the front
panel's, which sends one byte here (`0x2076c`) where the 3543B's
sends three 12-bit words.  `diag_pr_pll` (`0x1be88`), the console's
`pr_pll`, names the loop's stage (its jump table at `0x1bec8`) and,
for powerup, holdover recovery and diag, the stage's state
(`0x1bf14`, `0x1c018`, `0x1c0d4`): holdover recovery's has no name
for 2, which nothing sets, and "checking time" for 5; diag's names
the GPS diagnostic's six states and not the two self-tests'.

Then two more.  `gps_receiver_status_update` (`0x4cbbc`) qualifies
the GPS reference alone: it returns at once for the external's
(`0x4cbce`), whose branches it still holds.  The reference wants the
status fresh, a satellite for position, tps' first field, position
hold or either of `field_6cb` and `field_6cc`, tps' ninth field's
date and no Time RAIM alarm; it is assessed 35 seconds, then valid,
and questionable until its hysteresis less the margin has elapsed
(`0x4ce5e`).  It keeps `gps_reference_last_state`, and logs the track
lost and resumed (its jump table at `0x4ceba`).
`scpi_set_SOURce_GPSystem_INITial_POSition` (`0x2ddc6`) reads its
parameters as a word and then the `<location>`, in the 66 bytes its
node gives them (`0x5f074`), where the node's nine parameters lay the
`<location>` out from the first byte: the word it tests is by that
list the latitude hemisphere's kind, and not 0 it reports -113,
Undefined header (`0x2de24`).  Then -221 while the receiver holds its
position or surveys, else the latitude, longitude and height to pllc
by their descriptors (`0x3548c`, `0x354c0`, `0x354f4`): the row
carried from the 58503A named the second the latitude's.  A fourth
request, of a descriptor nothing else names (`0x355d0`, request
`0x67`), follows for that word not 0, which the handler has returned
for by then (`0x2e0d4`).

And `efc_calibration_measure` (`0x48a04`), with ten steps by its
jump table (`0x48a6e`) where the Z3815A's has nine.  It starts again
when the stage is new, and whenever the GPS reference is not good past
its wait for one (`0x48a3a` to `0x48a54`).  At each tenth of the EFC's
range, a step of 116508 counts, an integer where the fit's is a float
(`0x48c9a`, `0x488ec`), it lets ten readings settle and takes three
and a fourth, the frequency offset the fourth's less the first's over
3 (`0x48bc2`), the Z3815A's two over 2; a reading that fails ends it
with -200, Execution error, to the self-test's source.  The fit goes
on to the check (`0x48c8e`): nothing enters the two steps that read
the ADC for `:DADC`, which are the Z3815A's without their stores of the
ADC, so nothing writes the record's `adc_low` and `adc_high`.  The
check holds a to its oscillator type's bounds, with -200 outside them,
logs it, clears b and calls `efc_calibration_done` with no arguments,
which then takes `log_write`'s from the stack (`0x48e3e`, `0x329b4`).

`pll_scpi_send_to_loop` (`0x435b4`) puts a setting's validated values
in four longs (`pll_scpi_gps_arguments`, `0x102ac0`) by its
descriptor's request and sends `gpsx_exchange` the request: the 58503A's
cases at this image's codes, with the defaults at `0x2f`, the Furuno
path's scripts for the position hold and Time RAIM, and two of its own.
`0x39` is `:DIAGnostic:GPSystem:DCXO`'s (its descriptor, `0x363d2`),
sent with the command's three numbers (`0x43684`): the translation
table has no entry for it, so the GPS task runs nothing
(`GPS_REQUEST_DCXO`).  `0x67` goes with one value (`0x436ac`).

`holdover` (`0x441d8`) is the Z3815A 4010's without its aging limit
and its hold reports.  Starting, it gives the aging fit an a where it
has none and keeps how far the EFC stands off the fit now, a fifteenth
of that as the step (`0x4428e` to `0x44386`).  Each block of
`pll.block_seconds` it sets the TFOM from the predicted uncertainty a
day and the duration squared, no less than 1 us (`0x4441e` to
`0x44486`), sets the EFC from the fit, the offset and the temperature
term, steps the offset toward 0 and weighs the hold causes; a block
with every reading leaves its mean in `interval_mean`, which
`pllp_task` reads.

`pll_normal` (`0x4520c`) is a proportional-integral loop on blocks of
`pll.block_seconds` at `max_loop_time`, its gains kept in
`loop_steering` as it starts.  Each second's reading is summed into the
block when within the hold threshold or with the limit off; a block
with none summed steers nothing and holds, on a TI error if a reading
failed and on the TI limit otherwise, unless the reference was
questionable.  It differs from the Z3815A 4010's in taking no setpoint
from the TI and no gain from the OCXO calibration, and in its
frequency tolerance, 1e-8.

`startup_pll` (`0x44a78`) is the same loop with a time constant that
grows, in three states by a jump table (`0x44d3c`).  Settling, it
counts blocks within 150 ns, 15 in a row, then marks the EFC history's
loop settled and the TFOM 1 us unless the aging fit is collecting; a
settling block past 500 ns with the time constant above 150 s starts
again at 150 s.  It then waits for 7200 s of uptime, and after that the
time constant grows 5 s a block within 500 ns to `max_loop_time`,
where the stage is done; a block past 500 ns goes back to settling at
`initial_loop_time`.  The Z3815A 4010's starts again at 150 s whatever
the time constant and in either state.  Its last state tests the
stage's result for a failure nothing has set (`0x44efe`).  The loop's
constants -- τ and the startup constant from the 58503B's 29-byte
block, G by the oscillator type -- are read with every image's in
`loop.md`, "In every image".

`pllp_task` (`0x47fc4`) steps the stage each second by a jump table of
ten (`0x481ea`); stage 6 has no case and goes back to power-up.  It
differs from the Z3815A 4010's in how it starts: a loop the preserved
region restores with a stage starts from power-up, logged a reboot,
not in power-up recovery; a start with no stage logs a reboot, a power
on or a system preset by the region's restore byte; and it clears
`pll_debug_enabled`, calls `ptest_reset`, sets the EFC gain
from `:DIAGnostic:ROSCillator:EFControl:ASLOPe`'s value and starts the
timecode's ES message (`0x48172`).  A failed power-up restarts the
loop.  The normal loop, a block's mean past 500 ns, goes back to the
start-up loop at `initial_loop_time` (`0x4836e`).  Each second it also
updates the status summary, and it counts the replies it takes from
`plla_exchange` (`plla_received_count`, `plla_unknown_count`,
`plla_failed_count`).

`gpsm_task` (`0x4de70`) is the Z3815A 4010's with the poll monitor
and the tracking log's countdown, its three states and three request
classes by jump tables (`0x4dfc6`, `0x4e062`).  A sentence that
cannot be built ends the request as no command or no query by the
argument mode the request came with (`0x4e282`).  On a timeout it
passes over a sentence no response answers, and code `0x3a` after its
third try (`0x4e2f6`): no request, step or translation in this image
has that code, which is the Z3815A 4010's ZDA (`0x41` here) and the
58503B 1.01.04's second `@@Ea` request, so it has a placeholder
name (`GPS_REQUEST_3A`).  It matches a response by a length
nothing sets (`quirks.md`, "Reads of what nothing set"), and clears
as it starts two globals after the status screen's snapshot that
nothing else in the image refers to (`status_snapshots_frozen`,
`status_snapshot_last_time`).

None of the image's own is left to the decompiler.

### Joining `common/`

The join made the image the eighth to share `common/`, its export
taking `rewritten=third_party/firmware/rewritten/common` before its own
folder (`z3805a-1.01.03.md`, "The export and the checks"), by `rewrite.md`'s "Shared C".
First each function of `common/` whose code the image changes went
back to a copy in each of the seven reported images' own C (rule 6),
three: `format_level` prints a level of none as dashes (`0x4afb2`);
`pps_init` turns the interrupt on through a routine of the image's own
(`0x12fb4`); and `duartb_reconfigure` holds the interrupts at level 7
where the others hold them at 2 (`0x1dd28`).  `common/screen_level.c`,
`format_level`'s alone, went with it.  `drta_get_byte` went back
after, on 2026-11-15: this image, as the Z3817A 3752, spells its
overrun message "occurred" (`0x1e338`), where the others say
"ocurred", which the function check, masking data pointers, passes
and `make check-rom-pointers` finds; its copy is written from its code
(`duarta.c`, `0x1e320`).

Then the image's own folder dropped every copy of what `common/`
defines, the sixteen files left empty with them (`spool.c`,
`scpi_convert.c`, `scpi_validators.c` and thirteen of the installer's),
and kept the bodies of the status register's wrappers, which each
image keeps beside `common/`'s (`cpu.c`, `installer/installer_cpu.c`).
One hand row gave `common/`'s C what it names here, `atexit_functions`
(`0x1048a8`).  Two hand rows went, each the last instructions of a
routine `common/` defines, with which that routine would not have been
this image's code: `gps_restart` (`0x4dccc`), `gps_link_reset`'s call
of `request_ring_clear` and return, and `sci_scpi_session_close`
(`0x2a436`), `status_byte_set_bits`'s call of `status_update_rqs` and
return, which a method table enters (`0x3c5d6`).

The functions earlier joins had sent back from `common/` to each
image's own C are not `common/`'s, so the image has its own copies,
the 58503B's with every address its comments cite this image's: the
hex DAC's writes (`hdac_update`, `hdac_write`, `hdac_set`,
`hdac_write_all`), the QSPI's FPGA writes and `qspi_transfer`, the
FPGA's readback checks (`fpga_verify_first`, `fpga_verify_odd`,
`fpga_verify_even`), the interpolator's measure, the counter's raw
read and offset, the DAC searches, the self-test's runs and its hex
DAC test, `oscillator_type_done` and `lamp_state`; from the Z3805A
3543B, `primary_start` and `duart_stop`; and `holdover_ti_max`, which
returns this image's `holdover_ti_largest`.

Five the image changes or has alone were written from its code:
`diag_pr_satview` (`0x1baf0`), which asks the GPS task for the 1PPS
print; `scpi_set_DIAGnostic_GPSystem_UTC` (`0x2bf44`), which takes the
value as given, as the 3543B's; and three of the Oncore's: the two receiver setups
(`gps_engine_vp_set`, `0x51be2`; `gps_engine_unknown_set`,
`0x51c12`) and `oncore_atmosphere_encode` (`0x51aa6`), on the GPS
record's words at `+0x592` and `+0x715`, whose bits they set, clear
and test take the 58503B's names, moved down one bit, marked inferred
where nothing here shows their meaning (`GPS_ENGINE_LEAP_STATUS`).
Three unreferenced filters take the names of the bits their code
tests, read with the word moved down one bit from the 58503B's:
`oncore_filter_ignored_satellites` (`0x527ec`),
`oncore_filter_software_8_4` (`0x527fc`) and
`oncore_filter_leap_status` (`0x52810`), the last a function once its
row named it, where analysis had typed its first word as data.
