# How the Z3815A 4010's C was written

The waves that wrote the Z3815A 4010's C, 2026-10-25 to 2026-11-06
([`PLAN.md`](../../PLAN.md), "The firmware in C"): how its export was
made reproducible, what went back from `common/` to its own C, what the
function check found and how each was fixed, wave by wave and link run
by link run, the function check's coverage pass and its skips.
[`firmware/z3815a-4010.md`](../firmware/z3815a-4010.md) says what holds
now.

Its names are as of 2026-12-13, when it moved here, and are not renamed
after.

## The export and the checks

Once the export was like the other three's but not reproducible: of six
bare imports no two agreed.  Ghidra's Decompiler Switch Analysis
decompiles the functions it is given in the order of a `HashSet`, set by
Java's identity hashes, on several threads, and applies each result as it
lands, so what survived auto-analysis varied from run to run: a reading
of a switch Setup later overrides (`0x42bf4`'s, which types words all over
the ROM), data decoded as code among the SCPI descriptors (`0x47f9a`,
`0x47fb6`), which RAM access's size the 68000 Constant Reference
Analyzer's `undefined` data took first (`0x1021a0`).  The other images'
names and types covered nearly every address that varied, and Setup's
typing replaced it; the Z3815A, named only where seeded, did not
converge.  `tools/ghidra/NoSwitch.java` and `tools/ghidra/SwitchPass.java`
(`rewrite.md`, "The pipeline") now make auto-analysis deterministic, so a
bare import reproduces the checked-in export byte for byte, as for the
other three, confirmed over three imports; the switch pass settles what
the loop state's types below also pin.

Two tool fixes the image needed, neither changing the Z3805A's or the
58503A's export: Setup names a function the names labeled while
analysis's case label was its name (`0x41906`, `:LED:ALARm:ACO?`), and
the exporter drops a constant's cast to a structure it is only
compared with.

`rewritten/` shares `common/` as the public three do (`rewrite.md`,
"Shared C"): the export includes 124 of its files, which compile as the
Z3815A's own.  The Z3815A's own folder holds what differs: `clock.c`'s
`clock_init` and `clock_record_valid`; `sci.c`, the SCI driver, and `duart.h`'s line reader (the SCI wave, below); `cpu.c`, `duartb.c` and `pps.c`'s
macro bodies and 1PPS interrupt (`pps_interrupt`, which calls `0x516de`
in place of the front panel), written by hand since their reading calls
`psos_call` or a routine returning in the condition codes; `duart.h` and
`installer/installer_cpu.c`; the `clock_record_derive` binding and the
`drtb`, `qspi` and `string_device` bindings; `fpga.c`'s `fpga_set_bit`
and `fpga_set_field` over the Z3815A's own eight-entry FPGA bit table
(`fpga_bit_table`, 0x49eae), and `ti.c`'s interpolator calibration
(`interpolator_calibrate`, `interpolator_verify`, `interpolator_sample`),
counter reading (`counter_read`, `counter_calibrate`, `counter_set_sync`)
and the interpolator and counter self-tests (`interpolator_selftest`,
`interpolator_selftest_calibrate`, `interpolator_sample_test`,
`counter_selftest`) over the `selftest` record this wave types -- the
register loads (`counter_arm`, `counter_load_registers`,
`interpolator_prepare`, `counter_configuration_init`), which run over
eight FPGA registers here, are left as the decompiler's reading; the SCPI
trees'
C (`make scpi-tree IMAGE=z3815a-4010`); and `types/` (its `smartclock.h` includes
the shared `common/types/` headers and defines `qspi_device` itself
(`rewrite.md`, "Shared C"); `check-layout.c` asserts the shared records' layouts at the
Z3815A's own addresses, `make check-common`).  Fifty-one functions whose
Z3815A copy differs are kept out of `common/` (`rewrite.md`, rule 6), the
Z3815A emitting the decompiler's reading for them; the globals and the
few image-specific functions `common/`'s C names are given rows in
`names.tsv` at the Z3815A's addresses so the shared C compiles and links.
Five more went back to each image's own C ahead of the SCI wave (below),
where the Z3815A's copy is the same code calling another routine, which
rule 1's masking of addresses cannot see: `console_write_polled`, which
polls the SCI here, not channel B; `printf_polled`, which polls channel B
here through the device-3 routine, not `console_write_polled`;
`fatal_error`, which prints through `sci_printf_polled`, not
`printf_polled`; and `scpi_session_close` and `scpi_console_putc`, which
close and write device 3, channel B, the SCPI port here, not device 0.
Each image's own `debug.c`, `duartb.c`, `scpi_engine.c` and
`scpi_port.c` holds them.  A sixth went back ahead of the GPS wave,
`request_kind_valid`, whose code is the others' but whose table of
senders (`0x594dc`) is not: this image's requests come from five
senders, its monitors 4 and 5 (`gps_request_post`, `0x57a90`), where the
others' are 3 and 4, so `gps_request_sender` is split as `qspi_device`
then was, its head of three in `common/types/`, the rest each image's, and
each image's `gps_requests.c` holds the function and its table.
A seventh went back ahead of the GPS reports, `gps_print_commands`, whose
code is the others' but whose command log is not: this image's entry is
`0x16` bytes, its sender first and both of the request's codes, where
the others' is `0x14` (below), so `gps_command_log_entry` and
`gps_command_log` are each image's own, the shared header gone, and
each image's `gps_reports.c` holds the function.
Three more went back ahead of the SCPI wave (below), whose Z3815A copies
are not the others': `status_report_from`, `status_prompt_refresh` and
the handlers' request source, which each image's `status.c`,
`scpi_port.c` and `scpi_engine.c` now hold.  The request source,
`return_zero` before, is named `scpi_input_source` in all four, the
installer's `installer_scpi_input_source`: in the others it gives 0, the
one port's source, and `common/`'s handlers, which call it, are
unchanged.  The 58503A's `status_prompt_refresh` now compares
`scpi_status_model`, as its code does (`0x290b8`), where `common/`'s C
compared the Z3805A's `status_object`; the function check, whose
generated status models are neither, saw no difference.
`print_exception` went back in the rest wave (below), of the first
five's kind: it prints through `sci_printf_polled` here, as
`fatal_error` does, where the others' call `printf_polled`, and each
image's own `debug.c` holds it.

`check-common`'s callee check (`rewrite.md`, "Shared C"), which would
have found those five, found more of the kind, each a `FINDING` of
`common_check.py`'s `CALLEE_EXCEPTIONS`, so that the check passed until
it was fixed and failed once it was; none is left.  `print_exception`
was one (above), and the SCPI wave (below) fixed three more: the handlers' request source,
which the names placed at `0x3c7da`, a `moveq #0` inside `0x3c7ae`,
where the handlers call `0x3c84e`; and `status_report_from` and
`status_prompt_refresh`, placed 4 bytes into the first (`0x3fac6`, past
its load of the code) and at the second's second test (`0x3c656`).

## The function check

It runs end to end, and from the rest wave no function failed
but for two of the decompiler's readings while the function check
compared more (the first link run's hidden agreements, below), until
the second link run wrote `status_snapshot` (below); since the skips
were given what the image's code reads (below), none is skipped.

`make check-link IMAGE=z3815a-4010` passes since the
fifth link run.  Until then the image was unfinished, its function
check run with no link check, any failures and all
(`report_figures.py --unfinished`).

Sharing `common/` made most of what failed agree: the shared
hand-written C takes the functions whose
reading was what failed, most often the status register's system byte a reading
cannot set, and `scpi_interpret` and its installer copy now agree, with
their SCPI sessions and the eighth console session.  What still failed then
was the Z3815A's own code the later waves read -- the Furuno GPS task, the
OCXO's loop, the SCI driver and the installer's, and the functions new
or changed by module -- each kept out of `common/` and left as the
decompiler's reading until those waves.  No difference counted as known until the SCI
wave's (below).

Typing the two board latches (`output_latch` and `switch_word`, above)
then made more agree, no difference new: the
CS1 latch's writers -- its helpers, the lamps', the boot code's and the
installer's console and debug output, which the decompiler widened to a
long -- now write the 16-bit word the image does, and the CS7 switch
word's readers now read the word, not a long.  output_status_update and
FUN_00045038 shed the long read but keep a value or write difference of
their own, so they stayed the later waves' work (both agree since the
loop wave, below).

Typing the two GPS reference records (`gps_references`) then made
more agree, no difference new: `gps.references[2]` is at `0x101540` here, the GPS's and
the external 1PPS's 22-byte records, laid out as the 58503A's
(`check-layout.c`); typing them halts the decompiler's long accesses to
the references' bytes (the external's hysteresis word at `0x101568`),
and `ext_reference_hysteresis_set`, `gps_receiver_status_update`,
`status_snapshot` and `status_snapshot_update` now agree.  `gpsm_task`
sheds the references' differences but keeps others, so it stays the GPS
wave's work.

Making a float constant the image's bits then made more agree, no
difference new.  With no FPU a
`move.l` of an immediate into a float cell copies its bits, but the
exporter emitted it as C's numeric conversion: `efc_history_update` set
`0x1028b8 = 0x39e27e0f`, the bits of the default aging uncertainty
4.32e-4, which gcc made 9.7e8.  Every loop function that reads that cell
(the `:KENneth:PREDicted` value `kenneth_predicted_get` reports, `pll` at
`0x1028b8`) then carried the wrong value, and the OCXO calibration `a` that
`pll_init` and `FUN_00045038` set (`0x1023c8`) was wrong the same way.
`reinterpretConversions` now wraps a literal bound for a float as
`__ghidra_as(float, ...)`, as it already does a variable (`rewrite.md`,
"The pipeline"), so `efc_history_update`, `holdover`, `holdover_recovery`,
`coarse`, `fine` and its 2000-step scenario, `startup_pll_z3815a` (`pll_normal` since, below),
`pll_init`, `pll_restart`, the two interval readers and three more agree,
none new.  `FUN_00045038` sheds this difference but keeps its switch-word
read, so it stayed the later waves' work, as the `pll` record stayed
untyped then (the loop wave, below).

Placing the health monitor's channel table, `hmon_channels`, and
hand-writing its channel read then made more agree, no difference new.  The table is at
`0x33c9c`, eight `hmon_channel_entry` of `0x2a` bytes, the 58503A's entry
layout (`convert`, `add`, `check`, `report`, tolerances, `nominal`,
`name`, happenings and self-test bit; `check-layout.c`), over this image's
own channels -- 12A, 5V, 12C, -12A, -12C, -12E, Oscillator current
(converted by `hmon_convert_oscillator_current`, smoothed, checked
against `pll.stage` 3 to 7) and Antenna current, not the 58503A's
temperature, double oven and supplies.  It is typed in `names.tsv` but left the image's ROM data,
not a hand-written C object as the 58503A's is: the function check's
generated cases call the monitor readers with a channel past the table's
end (`function_check` `CHARS`, `0x41` among them), which reads the same
bytes in both copies only while the table is in ROM; a C object, read
past its end, would diverge and regress `hmon_channel_out_of_range`,
`hmon_report_range` and `hmon_report_tolerance`, which agree here.  The
decompiler cannot reconstruct the indirect convert call, which reads the
ADC through `adc_read` and passes it to the entry's `convert` on the
stack, so it drops the reading and `hmon_channel_read` returns 0; the
monitor adds call it, so they fail with it.  `rewritten/monitors.c`
hand-writes `hmon_channel_read` and makes the call: because the ROM
table's `convert` pointer is the image routine, not a gcc copy, the call
passes the reading as the first byte of its stack slot, the image's
convention for a `char` argument (the convert routines' sidecar offset 4,
size 1), where gcc would otherwise lay a byte in its slot's low byte.
`hmon_channel_read`, `monitor_average_add`, `monitor_filter_add`,
`hmon_smoothed_add` and `scpi_query_DIAGnostic_ROSCillator_CURRent` then
agree.  Left to a later wave: `hmon_task`, which drives the OCXO's port E
link and debounces two DUART inputs (written by the loop wave, below); and the `:DIAG:ADC`
printer `FUN_0003ea52` with `scpi_query_DIAGnostic_ADC`, whose only
failing case passed a garbage output-function pointer the generated cases
make (`adc_averages_print`, written by the loop wave, below).

The SCI wave then made more agree and counted the first known, no
difference new; the console sessions stay 8 of 8.  The SCI is this image's console, device 0, and DUART channel B
its SCPI port, device 3 (above).  `rewritten/sci.c` is the Z3805A's
driver ported: its relocated routines as they stand over this image's
own `sci_driver` (`0x103dfc`, `smartclock.h`, `check-layout.c`), which
puts `sci_puts`' count after its next character and adds a transmitting
flag that output compare 2's interrupt clears a character time after the
last character (`sci_transmitting_set`, `sci_transmit_end_schedule`, the
character time `sci_baud_set`'s per-baud value), and its changed ones
for that: `sci_putc_polled`, `sci_puts` (a count, not to the NUL, and its
own signal, `0x80`), `sci_gets` (a character compared unsigned, through
`duart.h`'s `duart_gets`, which `drtb_gets` now shares) and `sci_putc`;
with the new `sci_port_write_counted`, `sci_async_allowed_update` and
`sci_release_for_timecode`, which `tcode_request` calls for the SCI, its
second argument choosing the port.  `sci_lock`, `sci_unlock`, `sci_init`,
`sci_read` and `sci_write` take their arguments in registers and are the
image's assembly (`bindings/sci_token.h`), as the Z3805A's are, and
the installer's lock, unlock and control the same (`installer_sci_lock`,
`installer_sci_unlock`, `installer_sci_reconfigure`), so that the
function check runs five and four fewer functions as C, the fourth the
installer's settings defaults, no longer taken for a function (below).  The five
functions sent back from `common/` (above) now call this image's
routines: `console_write_polled` polls the SCI, `printf_polled` channel B
(`duartb_puts_polled`), `fatal_error` prints through `sci_printf_polled`,
and `scpi_session_close` and `scpi_console_putc` close and write device
3.  The seeding corrects `installer_parameter_record_read` to
`installer::0x108372`, after its defaults, and its settings are typed as
the SCI's (`installer_sci_settings`), which `installer_system_init` and
`installer_start` then read as the image does.  Now agreeing: the SCI's
routines, `console_write_polled`, `debug_printf_polled`, `drtb_gets`,
`tcode_request`, `scpi_console_putc`, `scpi_console_write_loop` and
`scpi_session_close`; the installer's `installer_parameter_record_read`,
`installer_system_init` and `installer_start`.  Known (`function_check`'s
`IMAGE_KNOWN`): `sci_putc` and `installer_sci_putc`, whose `sci_puts`
leaves the transmit pointer in the caller's frame (`0x2fe00`), where the
Z3805A's resets it, and so its low byte differs with each copy's argument
slots.  The installer's two still failing, `:DIAG:DOWNload` and
`:DIAG:ERASe`, program the flash, the rest wave's.

Then `os_process_report`, `ps_word` and `scpi_query_DIAGnostic_OS_PROCess`
count as known, the others' D5 share (`rewrite.md`, "The verification"):
`os_report_processes` loads the address of `"%s"`, `0x5ee62`, into D5
(`0x26dd4`) and keeps it across its calls, and `os_report_process` prints
D5 as a task's stack share, each copy its own, the two routines relocated
from the Z3805A's and their difference, the share column alone, the same
pattern (`function_check`'s `D5_SHARE`).  No difference new.

The GPS wave then began with the loop's side of the GPS task, no
difference new.  Its requests are this image's own: `gps_request_code`
is read from its code, not carried from the 58503A
(`smartclock.h`): 0 to 0x38 the Oncore's codes, which the loop's
sequences still send and the task translates before running one
(`0x5d7a8`, its table `0x5e6d4`) to a Furuno sentence, a step or a
script, or to none; 0x39 to 0x4c the GT-74's sentences, each a
descriptor at `0x5dcac + 0x20 * code` (`gps_request_descriptor`,
`0x5c0f6`); 0x4d to 0x6a the
task's steps, `gps_console_request`'s cases (`0x58690`); 0x6b to
0x83 its scripts, named by the steps each holds (`0x57b2a`), several of
them empty, the engine's self-test among them.  `pll_gps_control.c` is
the 58503A's over this image's cells, named at their addresses in
`names.tsv`, since neither the `pll` record, the saved settings nor the
GPS record is typed yet: the sequences' states (`gps_init_state`,
`gps_diag_state`, `pll+0x34` to `+0x36`), the settings the
initialization sends (`nv_settings.elevation_mask` and the rest,
`0x102572` on, not the 58503A's offsets), the survey's averages
(`gps.average_count` on, `0x10151c`) and the engine's self-test word
(`gps.self_test`, `0x101288`), named as cells until the GPS record and
the saved settings were typed (below); and a diagnostic state of its own, self-test 15's
(`PLL_GPS_DIAG_SELFTEST_15`).  Now agreeing: `gpsx_send`, whose
message the decompiler built in its frame's locals, not the request
record the kernel copies; `gps_request_post`, whose monitors' senders
are 4 and 5 (above), and only they mark a result; `gps_selftest_run`
and `selftest_gps_with_lamp`, `gps_init_sequence` and
`gps_diag_sequence`.

Then the GT-74's sentence encoders, no difference new.
`rewritten/gps_nmea.c` writes the encoders a sentence's descriptor
names for its arguments (above), each taking the request's argument
longs, an argument's index and where its field goes, and returning
past it -- digits, a digit, eight hexadecimal digits for `set,U`'s
satellite mask, `ZDA`'s year, `GLL`'s latitude and longitude, `set,H`'s
height less GGA's height offset (`gps.gga.height_offset`, `0x101464`), `set,t`'s cable delay and
the engine's correction for its software (`gps.cable_delay_correction`,
`0x100ffa`, -400 for software `0x4a01b6` at revision 8), the empty
field's -- and the formatting they share: an angle as `ddmm.mmmm,H`
(`nmea_angle_format`) and its hemisphere (`nmea_hemisphere`), which
`format_dms`, `rewritten/screen.c`, takes too, blanking it for 180
degrees of longitude as for zero.  The decompiler passed the doubles
these print as the halves of other arguments; `nmea_angle_format`,
`format_dms` and the latitude, longitude and height encoders now agree,
with the other fourteen, all nineteen written by hand.

Then the NMEA framer, which made the GPS task agree, no difference new.
`gps_receive` (`0x57510`, image_diff's lead for the 58503A's, which
frames an Oncore message) frames a sentence into `gps_response_buffer`
a character at a time through a state table (`0x5e036`): each state's
transitions a predicate of the character and the framer's record and an
action on them, from its tables at `0x5e04a` and `0x5e072`, the first
predicate that takes the character choosing the action and the next
state, the sentence complete at 5.  `gps_nmea.c` writes it, its tables
as C (`gps_nmea_states`), the predicates and actions, and the field
helpers they share, over the record typed as `nmea_frame` (`smartclock.h`,
`check-layout.c`): the sentence, a NUL for each comma, its cursor
(`gps_response_cursor`, `+0x52`), its fields ended and checksum digits
framed, and each field's offset.  `gps_framing_state` is this image's
own, the framer's states, where the others' frame from `@@`, so it
leaves `common/types/` for each Oncore image's `smartclock.h`.  Typing
the record showed two carried types wrong: `gps_response_buffer`'s
294 bytes, the 58503A's, covered the cursor and `gps_counts`, whose
type they cleared, and `gps_statistics` is this image's own, its
`responses_read` a long and two counters more, "Addr" and "Data", where
the framer counts its "Frame" and "Cksum" errors
(`gps_print_process_monitor`, `0x58cb2`).  Now agreeing: `gpsm_task`,
whose framer's gcc copy the decompiler called without its arguments,
and the two LF predicates, which read the checksum's place before their
test, so that a bad record faults in the image's copy (`0x5d646`); the
C reads it first too.

Then the GPS record typed whole, the rest of the GPS wave's first
step, no difference new and none fixed: the figures are the framer's.
`gps` (`0x100f2c`) is cleared as one, `memset(&gps, 0, 0x678)`
(`gps_init`), and its fields are where this image's code
reaches them, through its address or a base register loaded with it,
named as the 58503A's field of the instruction image_diff aligns with
it (`smartclock.h`, `check-layout.c`).  It is the 58503A 3704's
`gps_state` with this image's own: the engine's cable delay correction,
a word, takes two bytes before `status_received`; rrm's satellites,
which nothing reads, and a byte take four more before the xDOP table; the
time RAIM record keeps the 58503A's layout but for its alarm limit, a
long of 10 ns, so that from `pps_mode` on each field is a byte further
in and `raim_received` follows it; and the GT-74's sentences, each a
record its decoders' table (`0x5e32a`) fills field by field, follow the
receiver ID, so that from `field_5ee` on each field is `0xd0` bytes
further in than the 58503A's, the references and the monitors among
them.  The status record's DOP type is where the 58503A's has a pad
(`0x5cfd8`), and `engine`'s bits are this image's own.  The cells
the wave had named (the receiver's date, time and fraction, the
self-test word, the survey's averages, the references, the cable delay
correction and GGA's height offset) are its fields, and so is the
preserved region's copy: `preserved_region` is this image's own, the
`0xc04` bytes `record_checksum` sums (`0x22dd0`), `gps` at `+4`, the
loop's `0x3ee` bytes at `+0x67c`, the ADC monitors at `+0xa6a` and
`retained_block`'s at `+0xbea`, where the 58503A's layout was carried.

Then the sentences' decoders, their commits and the response's
dispatch, the request translation and four of the task's steps, all
written by hand, no difference new.  `gps_nmea.c` writes
`nmea_sentence_decode` (`0x5da96`), which `gpsm_task` calls with a
framed sentence: its address, past `$`, an optional `PFEC` field and
`GP`, must name a sentence of `nmea_sentences` (`0x5e32a`, typed in
`smartclock.h` and left the image's ROM data), the sentence's length
and commas and each field's length its entry's, else `gps_counts`
counts an address, unknown or data error; then, with the kernel's
preemption off, each field's decoder stores the field where its entry
says, in the sentence's record in `gps` (above), the last entry's, the
sentence's name's, its commit.  The decoders parse a field in decimal
(`nmea_decimal_parse`, `0x5c56e`), two digits or a hexadecimal one, a
`yymmdd` date and an `hhmmss` time, a satellite set from two-digit
fields or a string of bits, an angle of four decimals of minutes, a
value of one or two decimals, ssd's lettered fields and GSV's
satellites gathered over its sentences; the commits copy GGA's
position, GSA's satellites onto the channels and its fix and DOP into
the receiver status, GSV's signal strengths and visible satellites,
ssd's settings, tst's receiver ID lines and self-test, anc's
satellites' health and rrm's and rsd's time RAIM into the 58503A's
records, and tps's commit runs them all at the end of each second's
sentences, with the time, the leap second pending and the position
hold, and sets the flag the status monitor takes as a fresh status
(`gps_status_fresh`, `0x10215c`; rrm's `gps_raim_fresh`).
`gps_request_translate` (`0x5d7a8`) turns an Oncore request into the
GT-74's by `gps_request_translations` (`0x5e6d4`), also ROM data;
its second case, `GPS_REQUEST_DEFAULTS`, never applies, the code being
below the GT-74's and the table taking it first.  `gps_task.c` writes
the steps that fill `gps_request_step`'s arguments (`0x10215e`) for a
ZDA or a GLL from the request and the engine's time or position
(`0x584b8` to `0x5862c`).  The image's `0x5c9f2`, a lead for the
58503A's `@@Bn` send filter, is GSA's twelve-satellite decoder.
`nmea_tps_commit` (`0x5d41c`), whose decompiled reading, its arguments
taken for integers, ran some of its cases, is now skipped as
`nmea_tps_fields_commit` is: on the
generated record both copies stop alike in `0x57cd8`, which every case
reaches and which is itself skipped (`gps_periodic_send` since, below,
and the three agree).

`check-common`'s layout check now also places each record
(`rewrite.md`, "Shared C"): a check whose start address lies inside a
global of another type fails.  Its first run found the base's
addresses in this image's `check-layout.c` for the clock record, the
1PPS exchange's message, the aging curve, the DUART's shadows and
settings, the early status records and the Oncore records, each inside
another of this image's globals; they are asserted at this image's
own addresses, the derivation's from the 58503A's code, and those of
records this image does not place (the loop's steering, the SCPI
group cells, the Oncore time, offset and position records) are
dropped rather than asserted unplaced.  The DUART channel B settings'
checks had been asserted at their label with the base's offsets; the
primary's five are now each where this image's code reads the field
(`make record-access`), and the installer's size, which none of its
code shows, is dropped.

The SCPI group cells are since placed, and the type is this image's
own (`smartclock.h`, `check-layout.c`, a hand row):
`scpi_group_cells` (`0x102680`, 12 bytes, up to `interval_reading` at
`0x10268c`), the descriptors' 85 `group_cell` pointers placing six
words, the Z3805A's groups in its order: `SERial1`'s (`0x47aa0` on),
the second, the pulse's, `SERial2`'s (`0x47f44` on), `:STATus`'s
(`0x47fb6` on) and the rest (`0x48124` to `0x48aea`).  No descriptor
is `:SAMPle`'s, so the second, the Z3805A's `sample`, is
`gps_initial`, for its first, `:GPS:INITial:DATE` (`0x47c08`), as the
58503A's is; it also serves `:SYSTem:PRINt`,
`scpi_param_DOUGlas_STATe_request` and
`:DIAGnostic:ROSCillator:EFControl`.  The pulse's first is the output
state's descriptor (`0x47e0c`), which only `nv_save`'s second table
refers to (`0x47550`), then `:PULSe`'s (`0x47e28` on).

Then the status snapshot typed whole, which made one more agree, no
difference new.  `status_snapshot_record` is this image's own
(`smartclock.h`, `check-layout.c`), `0x176` bytes, the stride of the
four this image keeps, each field where `status_snapshot` (`0x55d1e`)
stores it and its readers read it, found by `make record-access`
(`rewrite.md`, "The rewrite"): the 58503A's fields reordered, the TI
reading at `+0x0c`, the satellites at `+0x36`, the references at
`+0x124`, the time zone after the date at `+0x140` and the survey's
count and duration at `+0x166` and `+0x16a`, and six of its own, the two
bytes the card's heading reads first, `gps.engine` and the byte
after it at `+0x134`, the height's type after the position (`+0x164`),
and two alarm words and a flag after the hardware condition (`+0x170`
to `+0x174`).  The four are `status_screen_snapshots` (`0x1017c6`), two,
which `status_screen_print` picks between by its first argument and the
status step fills, and `status_snapshot_latest` and
`status_snapshot_flagged`, now typed.  The seeding had placed
`status_screen_print` at `0x56b1c`, where its bytes are, the end of
`0x56b0c`, which branches into them (above); `0x56b0c` is
`status_screen_print`, and `0x55bf0` `status_screen_mode_suffix`, the
58503A's (`0x4ab38`).  The function check gives a
`status_snapshot_record *` the first of the screen's snapshots
(`harness.py`), as the others' theirs, so that `status_screen_height`,
skipped on a generated pointer, now agrees.  Typing the snapshots
placed inside them the base's addresses this image's `check-layout.c`
still asserted for the ADC monitors, the GPS request step and the log's
pages, which `layout_addresses.py` then found; they are asserted at
this image's own, `adc_monitors` (`0x1021e4`), `gps_request_step`
(`0x10215e`), `log_page_buffer` (`0x102452`) and `log_write_page`
(`0x10240c`).

Then the status screen written by hand.  `status_screen`'s gcc
copy read past a ROM table the decompiler took for a string, the card
states its heading names (`status_screen_card_lines`, `0x59716`, now
typed), and passed `format_si` and `print` the halves of other
arguments.  `rewritten/screen.c` writes it from the 58503A's
`status_screen` with this image's differences: the heading's card
state, by the snapshot's `redundancy_code`, and card number; its
stages, stage 6 valid only while `standby_from_unlock` says so and stage 7
valid (the 58503A's `NORMAL_PLL` and `DIAG` until the stages were read,
below); the "C/N" column through `FUN_00054ece`; the health monitor's
parts with their bits as words (`0x59590`, the seeding's `bit_12_set`
passed bit 4 and `bit_4_set` bit 12, until corrected below); and the alarms, which it marks in the
snapshot first, the clock deviation flag into `alarms`' `0x80`, then
lists by the snapshot's two alarm words (`0x59626`), on one line or two.
`status_screen_print`, and `:SYSTem:PRINt?` (`rewritten/scpi_system.c`),
which prints the first snapshot to channel B for a query from
`scpi_console_port`'s object and the second to device 0 for any other,
are written too.  The snapshot's fields the screen names are its
`redundancy_code`, `alarms_upper`, `alarms` and
`alarm_clock_deviation`.  No figure changes: the three still fail, now
in `status_screen_position`, whose decompiled reading, which agrees on
the generated rows, gives row 1's text a buffer too short for it
(`0x55666`), so that the gcc copy's return address is overwritten; the
screen's line helpers are left to a later commit.

The layout check also fails a record asserted inside a label the
names leave untyped, which the export declares a byte, unless
`layout_addresses.py`'s `UNTYPED_HOLDERS` names it with why: the checks
the status snapshots held went unseen so until they were typed (below).
It named `pll` alone, the loop's record, until the loop wave typed it
(below), and now names none.

Then the saved settings typed whole, no difference new.  `nv_settings`
(`0x102570`) is this image's own `nv_settings_fields`, `0xcf` bytes,
`nv_restore`'s copy of `nv_settings_defaults` (`0x44cb8`, now typed),
each field where its descriptor in `nv_save`'s tables points, read from
the image's own tables (`nv_numeric_params`, `0x474c4`, 24 descriptors,
and `nv_setting_params`, `0x47524`, 19, the loops' bounds at `0x47106`
and `0x47180`), named by the SCPI command whose setter the descriptor
is given (`check-layout.c`).  Against the 58503A's: a value,
`:OUTPut:ACTive:HOLDover:DURation:THReshold`'s, follows
`holdover_status_threshold`, so that from `limit_threshold` on each
field is four bytes further in; and a setting, `:DIAGnostic:LOG:WRAP`'s,
takes the 58503A's pad before `questionable_user`.  The 58503A's
`external_questionable_hysteresis`, which no handler names there, is
`:DIAGnostic:REFerence:EXTernal:QUEStionable:HYSTeresis`'s here.  The
hand rows that named its cells go: the GPS sequences' settings, and
four the types wave named by the loop's reads, the
`:ROSCillator:HOLDover:LIMit` threshold and state, which `startup_pll`
compares the TI with (`loop_ti_threshold` and its override), the
`:OUTPut:ACTive` threshold (`redundancy_pass_limit`) and the holdover
measurement threshold (`loop_pass_limit`).  `raim_request_arguments`
(`0x5843a`) is written by hand (`gps_task.c`): it always takes the
position-hold settings, its test of position hold a constant.  Typing
the settings placed inside them the base's addresses `check-layout.c`
still gave the kernel's I/O table, which is asserted at this image's
own, `0x102dd4`, where `psos_config_init` copies it.

Then the sentence descriptors typed and the code that reads them
written by hand.  `gps_sentence_descriptors` (`0x5e3cc`, `smartclock.h`,
`check-layout.c`) is twenty `gps_sentence_descriptor`s, codes `0x39` to
`0x4c`, `0x20` bytes each: the sentence's address, its kind, four
argument encoders, a query, the response's timeout and match kind, and
a test of whether it may be sent; left the image's ROM data.
`gps_nmea.c` writes `gps_request_descriptor` (`0x5c0f6`), which indexes
it from `0x5dcac` by `0x20` a code, an Oncore request's translated
first; `gps_request_build` (`0x5d92e`), which builds a sentence
through the descriptor's encoders, calling the image's routines the
table points to with the image's convention, the index a byte and the
text after it (`gps_sentence_encode`); and the engine's abilities.  Two
seeded names were wrong: the 58503A's `gps_channel_count_update` is
`0x5bfee` here, which sets the eight-channel mark and the count by it,
and `0x5c08e`, where the seeding put it, returns the time RAIM mark, the
descriptors' test, `gps_time_raim_supported`; `0x5c00e`, which tst's
commit calls, is `gps_receiver_abilities_update`, the abilities by the
receiver ID.  `gps_response_match` is left to a later commit.

Then the GPS request split per image, ahead of the rest of the GPS
wave, no figure changes.  This image's request is 28 bytes, where the
shared type said 26: `request_ring_put` steps its ring by 28 and reads
its pointers at `+0xa8` and `+0xac`, and `gpsm_task` keeps a request's
code and argument mode at `+0x14` and `+0x16` before it translates them
to the GT-74's, which `gps_count_response` puts back (structures.md,
"The GPS request ring").  As `gps_request_sender` was split (above),
`common/types/gps_request_entry.h` held the fields the images share,
to `sent`, and each image's `smartclock.h` the rest, until the split
was backed out (2026-11-06) and each image's definition held all its
fields (`rewrite.md`, "Shared C"); this image's
`gps_running_command`, which holds the request, is two bytes longer
from `script` on.  The other three images' exports are unchanged, byte
for byte; this one's ring routines and `gps_count_response` now read
the ring and the two fields by name.

Then the status screen's satellite cells split per image, a second
refactor, no figure changes.  `format_satellite_cell` prints nine
cells here (its table at `0x54f58`), where the others print eight:
`satellite_status` gives a satellite `satellite_track_class` calls 4,
healthy and in the set on its stack (`0x54aa6`), the cell "Isolat", 5,
and the acquiring bands 6 to 8 (`0x54b06`).  `satellite_cell_status`
was in a `common/types/` header whole; its cells to 4, which
`common/`'s `satellite_elevation_azimuth` names, are now
`common/types/satellite_cell_status.h`, the rest each image's own.  The
other three images' exports are unchanged; this one's
`satellite_status` names its cells as its code stores them.  What
`satellite_track_class`'s set is, and whether its class 4 means
isolated, was not established then; its type was left the shared one
(both settled below, "the satellites' track class").

Then the seeded names and two of the 58503A's enums corrected from this
image's code, no figure changes.  `bit_is_set` (`0x55b10`) takes its
bit as a word, as the Z3805A's does, where the 58503A's, whose
prototype the seeding carried, takes a long; and `0x55b2c`, which
pushes 12, is `bit_12_set`, `0x55b88`, which pushes 4, `bit_4_set`,
where image_diff, pairing them by their callees, had swapped them (the
58503A's, `0x4aa74` and `0x4aad0`, are named right; the Z3805A and the
Z3801A have neither, their screens calling `bit_is_set`).  The loop's
stages are this image's own: the console's state printer's jump table
(`0x2c1d8`) names eleven, `n3 lock pll` the sixth (loop.md, "The
Z3815A's extra stage"), so that normal pll is 7, diag 8, idle 9 and
fatal error 10, where `pll_stage` carried the 58503A's 6 to 9; the
status screen then reads as the 58503A's, its outputs invalid in
power-up, diag and fatal error and valid in normal pll, with the new
stage valid only while `standby_from_unlock` says so.  So are the references'
states, `gps_sync_status`, one more than the 58503A's:
`gps_receiver_status_update` stores 0 to 5 by the faults
it checks in turn, 5, "Invalid", when it finds none (`0x56f9e`), and
the status line (`0x552ba`) names 3 "Invalid: reading NAV msg" and 9
"Synchronized to UTC" alone.  The ring's clear routine's seeded note,
which gave the Z3805A's ring, is a hand row with this image's.

Then the status screen's line helpers written by hand, which made the
screen agree, no difference new.  `status_screen_position` (`0x55610`)
is the 58503A's but for its first row, `GPS %-4s %s` of `1PPS` and the
reference's state, whose text the decompiled reading gave a buffer too
short for, so that the gcc copy overwrote its return address.
`rewritten/screen.c` writes it from the 58503A's, with the rest of what
`status_screen` calls: `status_screen_sync` (`0x5527a`, now
named), the 58503A's over this image's reference states (above), valid
only as "Synchronized to UTC"; `status_screen_time` (`0x55542`), UTC
while the engine gives UTC and the time is the clock's or tps' GPS
time, an unset clock marked `[?]` for tps' time mode 1 and `(?)` for any
other (`nmea_time_mode`, now typed, whose 1 is not established);
`status_screen_height`, its height MSL or GPS by the snapshot's height
type; `status_screen_tfom`, the 58503A's; `status_screen_mode_suffix`,
whose GPS acquisition reads `Ext 1PPS invalid` while the loop takes the
external 1PPS; `format_satellite_cell`, with "Isolat" (above); the C/N
column, `format_carrier_to_noise` (`0x54ece`, now named); and the bit
tests.  Now agreeing: `status_screen`, `status_screen_print`
and `scpi_query_SYSTem_PRINt`.

Then the GPS task's request ring and its sorting written by hand
(`gps_requests.c`), no figure changes, the fourteen agreeing as they
did: the ring's routines, `gps_request_run_queued` and
`gps_request_queue` are the 58503A's C over this image's ring (above),
whose senders 4 and 5 are the monitors' and whose link reset is
`0x64`; `gps_request_class` (`0x57ae0`) takes the sentences with the
Oncore messages, 0 to `0x4c`, the steps to `0x6a` and the scripts to
`0x83`; `gps_request_admitted` (`0x57ca0`) is always 1, as the
58503A's, the test the compiler made of its list (`0x594da`), which
it would search for senders 1 to 3, always true; and `gps_message_supported` (`0x5c0b0`)
decides the TRAIM script, `@@Bn` and `@@En` once the receiver's ID has
come, by `engine`'s bit 3 or its time RAIM bit.

Then the response's match typed, a refactor ahead of writing it, no
figure changes.  A sentence descriptor's match kind is this image's own
`gps_sentence_match_kind`, eight kinds by its jump table (`0x5dc4e`),
each named by the sentences whose descriptors have it: none awaited, a
`clr` its timeout ends, a GLL answered by GGA, an `rrs` and its query by
`rsd`, a `set` and its query by `ssd`, and `int,tst00` by `tst`.  Its
verdict, `gps_match_result`, is this image's own too, one value more
than the 58503A's: `gpsm_task` takes the next step on 3, retries the
sentence on 2 and waits on for 0 and 1, the `clr`'s for any response
(`0x5835a` to `0x58398`).  The seeded lead, `gps_response_match`,
is a hand row with its prototype: the message, the sentence as sent, its
length and mode, the index, and the framed response and its length.

Then the setting's request and the response's match written by hand,
which made the GPS wave's last failure agree, no difference new.
`pll_scpi_send_to_loop` (`0x4c108`), as `gpsx_send` did, built its
request in its frame's locals, which the decompiler laid out apart from
the 28-byte record the kernel copies; `rewritten/pllc.c` writes it, the
58503A's C over this image's request, its arguments at this image's own
`pll_scpi_gps_arguments` (`0x10270c`, a hand row).
`gps_response_match` (`gps_nmea.c`) takes a response by the
sent sentence's match kind (above): the sentence that answers it, found
by its address, and for a GLL its latitude and longitude, decoded from
the sent text and the framed GGA, each within 12 mas while the position
is held, any longitude at the pole; for an `rrs` its three fields; for a
`set` the `ssd` field of the set's letter, from the second on, and for a
height, while the position is held, within 10 cm of it; a query only by
its sentence.  The generated cases reach little of it, so the function
check gives it a case for each kind's sentences, set and queried, held
and not, answering, differing and another's (`function_check.py`'s
`MATCH_CASES_Z3815A`), which a tolerance planted one short fails.

Then the receiver and the command monitor written by hand
(`rewritten/gps_receiver.c`), no figure changes, each
agreeing as it did.  They are the 58503A's C over this image's `gps`
record, the GT-74's status in the 58503A's fields, but for this image's
own: a channel's signal strength in two bits is a routine of its own,
`gps_strength_bits` (`0x591ae`, a hand row), by the thresholds 43, 47
and 51, where the 58503A's compares 30, 60 and 120 in line; the tracking
log packs satellite 32 as 12, not 10; the GPS reference's hysteresis
margin is one less for 1 to 4 seconds, else 3, where the 58503A's is at
most 1; the track log tags this image's reference state 5 "OT"; the
position is the status' only while held or surveyed, its height the MSL
one while `engine`'s bit 6 is set, else the GPS one; and the status
monitor counts the statuses without an rrm only while one is due, Time
RAIM installed, reported, on and each second, where the 58503A's counts
them whenever its rate is set.  `gps.status_received` is typed as the
58503A's `gps_status_freshness`, and `raim_suspect_time` (`0x102156`)
and the command monitor's two queries, `srq`'s and `rrq`'s steps
(`command_monitor_queries`, `0x5e988`), are hand rows.  The generated
cases reach little of the status monitor or the thresholds, so the
function check gives `command_monitor` the status monitor watching
about each bound and the command monitor in each state, and
`gps_strength_bits` each threshold's either side, which a bound planted
one off fails.  `gps_receiver_status_update`, which reads
D3 and D6 as its caller left them, is left to a later commit.

Then the command log typed as this image's own, a refactor ahead of the
reports, no figure changes.  `command_log_add` builds an entry of
`0x16` bytes in its frame and steps the ring by it (`0x588ec`), the
ring's read and write at `+0x1ce` and `+0x1d2` and its copy,
`command_log_snapshot`, at `0x101f7e` (`make record-access`): the
sender, the request's code as received and as translated, the
sentence's code, two characters of the sent text, the query, the clock
flag, the date and the time (`smartclock.h`, `check-layout.c`), where
`check-layout.c` had asserted the 58503A's `0x14` and its ring's
pointers at the 58503A's offsets.  `gps_print_commands` leaves
`common/` for each image's own C (above).

Then the GPS reports written by hand (`rewritten/gps_reports.c`), no
figure changes, each agreeing as it did: the 58503A's C over this
image's records with this image's texts and columns.  The GT-74 Command
Log logs two characters of the sent text after its sentence's address,
found by the C library's `strstr` (`0x6eec0`, a hand row), and prints
the code received and, where it differs, the one it was translated to,
the sentence's code and its address or query, and a sender more,
"SCPI2", the setting's other (above); the process monitor counts the
framer's address and data errors and prints the response buffer's text,
each NUL a comma, where the 58503A's prints its bytes in hex; the Time
RAIM page prints the isolation mode and no channels; the status and
average pages and `abr_stat`'s lines print the height `engine`'s bit
6 picks, `abr_stat`'s through `debug_printf`; the visibility page has no
Doppler.  `gps_last_command` (`0x101da4`) and `gps_last_program_message`
(`0x1016b1`) are hand rows, and `command_log_add` and
`gps_print_command`, the seeding's leads, hand rows with their
prototypes.  The function check gives `gps_print_command` a log
of one entry, translated or not, set and queried
(`PRINT_COMMAND_CASES_Z3815A`), which a field width planted one short
fails.

Then the satellites' health classes split per image, a refactor, no
figure changes.  `satellite_track_class` gives this image's healthy
satellite in the set on its stack class 4 (the satellite
cells, above), where the others' give it 1: `satellite_health_class` was a
`common/types/` header whole; its classes to 3 are now that header's,
which each image's enum includes, and this image adds
`SATELLITE_CLASS_ISOLATED`.  The other three images' types are
unchanged.

Then the satellites' track class, the rest of the GPS task's steps and
the Oncore helpers this image carries written by hand, no figure
changes.  The set `satellite_track_class` (`0x54a82`) takes on its
stack is Time RAIM's: `satellite_status` passes the long past its
visibility record (`0x54b58`), `gps.raim_satellites`, which rrm's commit
fills from the sentence's satellites (`0x5d252`), and a healthy
satellite in it is class 4, which the screen shows as "Isolat", so the
class is `SATELLITE_CLASS_ISOLATED`; the decompiled reading had dropped
the argument.  `rewritten/screen.c` writes it, its prototype a hand
row; `satellite_status` stays the decompiler's reading.  `gps_task.c`
writes `gps_console_request`, the 58503A's steps with this
image's UTC selection and time and position arguments and the
snapshot of the setting's other sender in the screen's second (above),
`status_snapshot_update` and `clear_gps_debug`, the 58503A's.
`gps_nmea.c` writes the response's reset and timeout, the latter by the
sentence's descriptor, `gps_count_response`, which puts back the code
and argument mode the request came with, and the Oncore's encoders,
decoders and filters the image still holds, which no table here names,
over the receiver ID's lines (`oncore_receiver_id_lines`, `0x5e994`, a
hand row).  The function check gives `satellite_track_class` each
health in the set and not, which a class planted wrong fails, and
`gps_console_request` each step.  The reports' sender names are
a table, not a switch, whose jump table's words `rebuild_link.py`'s
objdump, decoding gcc's code linearly, had taken for a `cpusha`.  Left
in `applications/gps`: `gpsm_task`,
`gps_init`, whose cells at `0x1015a6` the skipped `0x57cd8`
keeps (`gps_periodic`, typed since, below), and `gps_receiver_status_update`.

The loop wave then began with the loop's record typed whole, a refactor,
no figure changes.  `pll` (`0x10286e`) is this image's own `pll_state`,
`0x3ee` bytes, `memset(&pll, 0, 0x3ee)` (`pll_init`, `0x50b4c`) and the
copy in the preserved region, each field where this image's code
reaches it, through its address or a base register loaded with it (`make
record-access`), named as the 58503A 3704's field of the instruction
`image_diff.py` aligns with it (`smartclock.h`, `check-layout.c`;
structures.md, "The loop's state").  The 58503A's fields are reordered:
the n3 lock pll stage's three floats and state, `FUN_000519ce`'s, at
`+0x0e` to `+0x1a`, its states named as `pr_pll` prints them
(`pll_n3_lock_state`), move the hold causes to `+0x1e` and each field
from there to the predicted uncertainty 14 bytes further in; the
measured time uncertainty, "tunc:meas" (`+0x4e`), and its "valid" flag
(`+0x3ec`), which `pr_bad_act` prints and `measured_uncertainty_update` sets, are this
image's own; the EFC history (`efc_ring`, `+0x5e`) holds 32 entries,
its pointers stepped modulo 32, with the entry a new one replaces kept
after each array but the logs' and each entry's fit in three arrays
more; the aging term and the loop's EFC step follow it; the holdover
start's uptime (`+0x3d4`) is where the 58503A's has a long nothing
reads; and the reference the loop takes, 0 the GPS's 1PPS, is at
`+0x3ea`.  The two cells the GPS wave had proven are its fields:
`tfom` (`+0x46`, `0x1028b4`) and `predicted_uncertainty` (`+0x4a`,
`0x1028b8`).  The seventeen hand rows that named cells in it go; one
named its holdover duration `loop_pass_count`, and another its EFC
`efc_reference`.  `pll_gps_control.c` uses the fields, `pll` is no
longer in `UNTYPED_HOLDERS`, and `record-access` now reads an indexed
operand's displacement as objdump writes it, in hexadecimal, where it
had read it as decimal, so that the EFC history's arrays showed at
wrong offsets.  The `fine` and `enter_holdover` scenarios, whose `pll`
presets are now seeded here, agree as they did.  Not established, and
left unnamed: the n3 lock pll stage's floats (named since, below); `pll_normal`'s
byte at `+0x1c` (named since, below); the bytes at `+0x3e9` and `+0x3eb`; and the fields no
code reaches, at `+0x05`, `+0x07` to `+0x0b`, `+0x0d`, `+0x1b`,
`+0x1d`, `+0x23`, `+0x31` to `+0x33`, `+0x37`, `+0x3f`, `+0x41`,
`+0x52` to `+0x59`, `+0x3c6` to `+0x3cd` and `+0x3ed`, and the
history's own.

Then the loop's failures written by hand, which made eleven agree, no
difference new; the console sessions stay 8 of
8.  The calibration block (`calibration_block`, `0x400080`) is the
58503A's with this image's EFC calibration after its fields: the EFC's
DAC counts per ADC count, `:DIAG:ROSC:EFC:DADC` (`0x1023c4`), and the
OCXO calibration's a and b, `:ASLOPe` and `:BSLOPe` (`0x1023c8`,
`0x1023cc`), named for their descriptors' values (`0x48338`,
`0x48374`, `0x483b0`), and a flag that `:ASLOPe` is the calibration's,
read or given (`efc_calibration_given`, `0x1023d0`), without which the
block saves 0 for it.  `rewritten/records.c` writes the block's save
and read, `efc_calibration_read` (`0x4506c`), which takes the three
unless one is erased or `:ASLOPe` is 0, `efc_calibration_defaults`
(`0x45038`), 16 counts and an a of 1.2e-12 with the switch word's bit
12 set, else -2.125e-12, and `efc_calibration_done` (`0x4517e`), the
three descriptors' done hook, which marks the calibration given and
saves; the decompiler's reading had stored the default's bits as an
integer's value, and its save's frame overran its locals.
`rewritten/monitors.c` writes `hmon_task`, the 58503A's with this
image's own: it clocks the port E link each pass (`FUN_0003658e`),
the heartbeat is OP6, the GPS reference's 1PPS is taken for lost in
any state but valid, assessing or clearing a questionable one, and
its failure reported by that reference's own flag
(`gps_reference_pps_dead`, `0x1021de`, where `gps_pps_dead` is the
1PPS the loop takes, the GPS's or the external's, `0x36ac2`), after
2561 checks, and it debounces DUART inputs 0 and 1 through
`FUN_00036bba` into `duart_input_0_state` and `duart_input_1_state`
(`0x10218d`, `0x10218e`; `input_debounce`); with `hmon_channel_step`,
whose entry's routines the decompiled reading called with D2's high
word, not the index the image pushes, and which it now calls as
`hmon_channel_read` calls a convert routine, and `watchdog_report`,
whose decompiled reading dropped the status register's restore after
servicing SWSR, so that `hmon_task` went on in supervisor mode, and
whose line has a sixth count, "bp" (`watchdog_bp`, `0x100c6d`).
`rewritten/pllc.c` writes `time_offset_done` and `temporary_hold_clear`,
the 58503A's over this image's `pll`.  `output_status_update`, which composes
the CS1 latch's word, is given no result, its one caller taking none.
Now agreeing: `calibration_block_read`, `save_calibration_block`,
`calibration_block_save_reported`, the three `efc_calibration` routines,
`output_status_update`, `hmon_task`, `time_offset_done`, `system_init` and
`primary_start`.  Typing `pll` (above) also made `holdover`'s store of
the clamp floor a float's, `pll.tfom = 1e-06`.  `FUN_00036bba` fails one
case, whose generated reader pointer runs into the fill the other
cases' pointers hold, as `FUN_0003ea52`'s did (above).

Then the port E link's record typed, a refactor ahead of writing the
link, no figure changes.  `puck` (`0x102374`, `0x2c` bytes, up to the
debounced inputs' records) is this image's own `puck_link`, each field
where its code reaches it (`make record-access`, no misfit;
`smartclock.h`, `check-layout.c`; structures.md, "The loop's state"),
named by what the code does with it or by the `puck` word's text: the
ADC reading the EFC should give, the correction and the EFC written,
the correction's restart flag, the frames since the EFC was set, the
ADC error flag, the link's life and when it lapses, the frame and its
length, the last good frame's header, its status byte and "status1" and
"status2", and the shift's state.  The bytes at `+0x0d`, `+0x25` and
`+0x2b`, which no code reaches, are named by their offsets.  No hand
row named a cell in it.

Then the port E link written by hand, with the EFC's readback and the
monitors' reset, which made the debounce agree, no difference new.
`rewritten/monitors.c` writes the link over `puck` (above):
`puck_link_clock` (`0x3658e`), which each `hmon_task` pass calls, lets
the link lapse past its life, and while PE2 is high adds PE5's bit to
the byte being shifted in, tests it after each bit for a frame's first
byte, `0x55` (six bytes) or `0xa1` (seven), and once one has come counts
eight bits a byte, then pulses PE7; while PE2 is low the frame starts
again.  `puck_byte_done` (`0x36502`) steps to the next byte or, at the
frame's last, checks the sum of the others against it; a good frame is
decoded (`puck_frame_decode`, `0x3622c`: its header, and from a `0x55`
frame the status byte at its fifth and the 24-bit EFC ADC reading,
`efc_adc_reading`, `0x1021d6`), corrects the EFC and keeps the link
alive 10 s.  `efc_adc_correct` (`0x3607c`) takes the error, the
reading expected of the EFC (`efc_set`, `0x36350`: `pll.efc` times
`:DADC`) less the ADC's; once the EFC has settled, three frames or, in
n3 lock pll's pll state, one, and while `efc_compensation` (`0x1021da`,
the pForth word `efc_comp`'s) is set, the error over `:DADC` after a
restart, else a thousandth of it added, is the correction, the EFC
written `pll.efc` plus it; an error of 10% of the ADC's range or more is
logged "EFC ADC out of range" once, and `efc_comp_debug`'s flag
(`efc_compensation_debug`, `0x1021d4`) prints each.  `puck_alive`,
`puck_warm` (the status' bit 0, the link alive and 30 s of uptime) and
`puck_report`, the `puck` word's (`0x35fa0`), are written too.
`pps_monitors_reset` (`0x36e84`) is the 58503A's
`pps_monitors_reset`, which `system_init` calls where this
image's calls it, with this image's lamp words and test-mode data
(`lamp_bits`, `lamp_blink`, `diag_tmode_data`, words here), the flag
powerup sets (`outer_oven_enabled`, `0x1021cf`, which nothing reads), and the link started afresh,
`efc_compensation` on.  `FUN_00036bba` is `input_debounce_update`, its
reader a function type, `input_debounce_reader`, which the profile gives
`duart_input_0_debounced` (`0x2e798`, `harness.py`'s `variables`), the
routine `hmon_task` passes, so that its generated cases call a real
reader and its case 3 agrees.  The function check gives
`efc_adc_correct` the error in and out of range, each compensation, the
restart, the frames about their bounds, in and out of n3 lock pll's pll
state and the error logged or not, and `puck_byte_done` a frame short
of its end and at it, its sum right and wrong
(`PUCK_CORRECT_CASES_Z3815A`, `PUCK_BYTE_CASES_Z3815A`), which a bound
or sum planted wrong fails.

Then the n3 lock pll stage's and the OCXO calibration's records typed, a
refactor ahead of writing them, no figure changes.  `n3_lock`
(`0x102d60`, `0x3e` bytes, `n3_lock_fields`) is the stage's own state
apart from `pll`, each field where `FUN_000519ce` and its helpers reach
it (`make record-access`, no misfit; `smartclock.h`, `check-layout.c`),
named by what the stage does with it or by its debug text: the pForth
word `n3_phase`'s phase, the card seating error and its count, the
passes the loop steers and those that measure the phase offset after
them, the phase offset ("s3_phase_offset"), the loop's gains, its
integral and its TI average, the frequency offsets ("freq_off"), the
slew's offset ("curr offset"), the passes and whether the last reading
was valid.  `efc_calibration` (`0x102d9e`, `0x36` bytes, up to the
kernel's I/O table, `efc_calibration_fields`) is the calibration's
measurement's (`FUN_00052a34`): its step (`efc_calibration_step`, its
switch's nine), the EFC's point, each point's frequency offset
("delta_f"), the ADC's readings at a tenth and nine tenths of the
EFC's range ("low", "high") and the readings let settle.  The stage's
three floats in `pll` are its TIs, `ti0` to `ti2`, as its debug lines
name them ("ti0= %e"), and its state 11, which `pr_pll` does not name,
`PLL_N3_LOCK_STATE_11`.  The long at `0x102538` the calibration's start
clears, which nothing else reaches, is `efc_calibration_cleared`.

Then the n3 lock pll stage, the OCXO calibration's measurement and the
1PPS's sync written by hand, no figure changes, each agreeing as it
did.  `rewritten/pll_stages.c` writes `n3_lock_pll` (`0x519ce`), which
`pllp_task` steps a pass at a time over `pll.n3_lock_state` and
`n3_lock` (above): started, it holds the GPS's 1PPS reference valid and
sets its passes, TFOM, tolerance and gains up; wait1 waits for an odd
GPS second, wait2 takes a reading and goes on to measure the frequency
within 1 us of it, else to sync; sync1 syncs the counter and waits for
the leap second's acknowledgment and the clock's check against GPS;
measure1 to measure3 take three TIs, `ti0` to `ti2`; calc freq takes the
two frequency offsets, exits when they differ by more than 1e-5,
corrects a mean below 2e-9 through `efc_for_frequency_change` and measures again,
else takes the EFC's base and slews or syncs; the slew runs until
`fine_sync_adjust` is done, state 11 takes one reading more; the pll
state steers the EFC for 60 passes from each two readings' average, less
the phase offset, by the gains, the loop's integral and the base, and
logs "There is a card seating error" after 300 averages in a row
between 1 and 3 ns, then measures the phase offset for one; exit1 and
exit2 stop and release the reference, and the stage exits whenever
`switch_word_bit_4_copy` (`0x10218c`, the switch word's bit 4 as
`switch_word_decode` copies it) is clear.  `n3_lock_efc_set` (`0x51732`) sets
the EFC clamped, or at its end, 1 or 1048559, holding it there 20
passes while `input_data_get`'s bit 4 is set; `n3_lock_seating_error`
and `n3_lock_offset_nothing`, an `rts`, are written too; `0x517e0`, the
slew's offset, which nothing calls, is left the decompiler's reading.
`efc_calibration_measure` (`0x52a34`), test 15's step in
`gps_diag_sequence`, starts with `:DADC` 16, the EFC at 0 and its
compensation off, waits for a valid GPS reference and `ocxo_warm`
(`0x33c3a`: `puck_warm` with the switch word's bit 12 set, else a
reading above 0.9), lets ten readings settle, then at each tenth of the
EFC's range (116508 counts) takes the frequency offset from two
readings; `efc_calibration_fit` (`0x528a4`) fits a and b by least
squares, each of the nine steps' change per count against its middle's
square; the ADC read at a tenth and nine tenths of the range gives
`:DADC`; and a, b and `:DADC` outside 1e-15 to 1e-11, 1e-30 to 1e-22
and 15 to 17 take 5e-13, 3.3e-24 and 16 and are logged, then saved, and
`efc_gain_from_calibration` (`0x52872`) gives the loop a + b efc².
`pps_sync_pulse` (`0x516de`, `rewritten/pps.c`) is what `pps_interrupt`
calls.  Three of the firmware's faults are kept (quirks.md): the
calibration calls its done hook with no arguments, measure1 compares a
TI its pass has not set, and the TI average's lower clamp never holds.
The function check gives `n3_lock_pll` each state running and
starting, debugging on and off, and its pll state about the passes'
end, and `efc_calibration_measure` each step and its check's bounds
(`N3_LOCK_CASES_Z3815A`, `EFC_CALIBRATION_CASES_Z3815A`), which a
transition or a bound planted wrong fails.

Then what the hand-written files share moved into headers, a refactor,
no figure changes.  The export compiles every file in one translation
unit, so a file could name what one included before it defines, and
several did: this image's `pll_stages.c` stored `monitors.c`'s
`MONITORS_REFERENCE_VALID` and `PUCK_COMPENSATION_ON`, and each image's
`pll_stages.c` called `common/pll_stages.c`'s static `pll_stages_negate`.
Compiling each file alone after its export's declarations and the
headers found every such name, in all four images, and each moved, with
its comment and what it reads, to a header ([`rewrite.md`, "Shared
C"](../firmware/rewrite.md#shared-c)): into the group's header where one fits
(`clock.h` the months, the calendar's days before a month and the klok
task's message size; `records.h` the EEPROM's page and tries and the
logs' sizes; `os.h` the reports' rule and the stacks' use; `pll.h`,
`pllc.h`, `gps.h`, `monitors.h`, `status.h`; `cpu.h` the 64-bit routines'
pair of longs), else into a new one named for the module (`console.h`,
`screen.h`, `ti.h`, `installer/installer_scpi_diagnostic.h` and a header
for each SCPI handler group that shares, `scpi_common.h` to
`scpi_status.h`; `boot.c`'s records' unpacker in `restart.h`, named for
`restart.md` so that it sorts after `cpu.h`, whose constants it reads);
this image's two into its own
`monitors.h`, the 58503A's latch lamps into its `leds.h`.  The Z3801A's
and Z3805A's copies of the months in their `leap.c` gave way to
`clock.h`'s, the same values.  Each file now names only what the export
and the headers declare and its own definitions; `make check-common`
counts the new headers among `common/`'s files.  The four exports,
made again, are byte for byte the same but for the new `#include`
lines.

Then the measured time uncertainty, the time uncertainty test and the
settings' server's own written by hand, which made the loop wave's last
failure agree.  `rewritten/pllc.c` writes them, the firmware's
`pll_scpi` (the diff's module).  `measured_uncertainty_compute`
(`0x49f24`) gives the time error a holdover begun some EFC history
entries ago would have made: each entry since, its average less what
the fit kept at that entry gives (a + b t + c ln t), times the EFC's
gain there by the OCXO calibration, a + b efc², over the entry's
2700 s, summed, its greatest magnitude ("calc_hold"), 0 when that
entry's time is not the entries' span back within half an entry or it
has no weight; `measured_uncertainty_update` (`0x4a17c`), which
`aging_fit` calls, takes it over the whole history into
`pll.measured_uncertainty` and its flag, `pr_bad_act`'s "tunc:meas",
then keeps the newest entry's fit.  The `:DIAGnostic:ROSCillator:PTESt`
commands drive a test of the uncertainty, its run `ptest` (`0x1026fe`,
`ptest_run`; `make record-access`, `check-layout.c`), its states named
by the choices `:PTESt:STATe?` gives them (`ptest_state`: off, armed,
running, passed, failed, its jump table `0x3f232`), its settings named
for their descriptors (`:MODE`, `:TYPE`, PREDicted 0 and MEASured 1,
`ptest_uncertainty_type`, `:COUNt`, and two values each of `:TTHR`, in
hours, and `:PTHR`, in seconds, at `0x10253d` to `0x102550`):
`:PTESt:MODE` arms it, and at each EFC history entry `ptest_update`
(`0x4a4fe`) starts an armed test once its uncertainty is valid, counts a
running one's entries in a row within the second `:PTHR` and logs each,
"TUNC pred: %d ns, efc avg: %d" or "TUNC meas"; `ptest_check`
(`0x4a1c8`) passes it after `:COUNt` of them and fails it at the second
`:TTHR`'s hours, or from the first's on while its uncertainty is not
within the first `:PTHR`.  `ptest_duration_hours` (`0x4a2a0`,
`:PTESt:DURation?`) returns a word, its seconds over 3600 rounded up
from a quarter hour, which its prototype now says: the image leaves D0's
high word as it was, so that the decompiled reading's long result
failed every case.  The descriptors' done hooks, the test's reset and
its log's helpers are written too.  `get_setup_vars` and
`pll_scpi_command` are the 58503A 3704's but that a request from another
source than SCPI waits on the task "sci" (`task_sci`, `0x10436e`,
`scpi_task_create`'s) and goes to the GPS as the setting's other sender,
its condition reported through `status_report_from` (then `FUN_0003fac2`); and `gps_month_changed`
(`0x4f55c`) is 1 once a GPS month starts, from 00:03:00, the month kept
in `gps_month_last` (`0x102c76`), on which the stages ask for the leap
second's acknowledgment again.  With them, run 2's questions answered
from the code: `monitors_reset` is the eight bytes at `0x36f2e` that
call `adc_monitors_reset`, which `system_init` calls twice (`0x22e90`,
`0x22ebe`) where the 58503A's calls its own, not the seeded `0x36e7c`,
`counter_reset`'s call of `counter_load_registers`; the seeding now
corrects it (`CORRECTIONS_Z3815A`), the C writes it, the 58503A's, and
`common_check.py`'s finding for it is gone.  And `FUN_0003ea52` is
`adc_averages_print`, the 58503A's `diag_pr_adc_avg` over a printer, a
function type, `adc_average_printer`, which `scpi_query_DIAGnostic_ADC`
passes `duartb_printf` (`0x2e564`, the Z3805A's `sci_printf` byte for
byte, now named) for a request from source 0 and `printf` for any other
(`0x3eace`, `0x3ead6`); the profile gives it `printf` (`harness.py`'s
`variables`), so that its generated cases call a real printer, and the
C passes the average as the double the decompiled reading dropped, so
that `:DIAG:ADC?` agrees.  The function check gives the test's routines
each state, their bounds either side and each type, its log each
clamp, and the uncertainty a history whose span holds and does not,
weighted and not (`PTEST_CHECK_CASES_Z3815A` and the rest), which a
bound or an index planted wrong fails.

Then the EFC history and the aging fits written by hand, no figure
changes, each agreeing as it did.  `rewritten/pll_aging.c` writes them
over this image's `pll` and its 32-entry history (above;
`PLL_AGING_ENTRIES`, 64 in the others' own `pll.h`, `rewritten/z3815a-4010/pll.h`), the 58503A's
where they are the same but for the ring: `efc_history_update`
(`0x4a588`) sums each sample less the entry's first,
`efc_history_base` (`0x102708`, a hand row), and adds it back to the
average, sums in normal PLL, in start-up PLL past settling and while
`standby_from_unlock` and the switch word's bit 11 are set, keeps the entry
it replaces, weighs an entry partial until 35100 s of uptime, not
10800, and with nothing summed calls `ptest_check`;
`aging_fit_collect` (`0x4a9d4`) also takes the aging term, the fit's
slope at the present uptime, and calls `ptest_update`.  `aging_fit`
(`0x4aa94`) fits a line once the oldest well weighted entry is past
half a day and more than 16 are, else the newest entry as a constant
(`fit_constant`, `0x4aec6`, where the 58503A's took the mean); its log
and few-entry fits wait for more than 100 entries, which the history
never holds, and it calls `measured_uncertainty_update` after each fit.
`fit_quality` (`0x4b884`) sets the OCXO calibration's gain first and
takes the EFC's counts per unit fractional frequency from it
(`efc_gains.reciprocal_fine`) where the 58503A's had 1.6e12, and the
line's unit as the log's; `fit_three_point` (`0x4b35a`) tests the
outer y only when the curvature is zero; `fit_evaluate_latest`
(`0x4b062`) is an `rts`.  `fit_linear_halves`, `fit_linear`,
`fit_span`, `fit_log_initial`, `fit_log_residuals` and
`linear_regression` are the 58503A's over 32 entries.  `FUN_0004bc0e`
is `kenneth_measured_get`, `:KENneth:MEASured?`'s (`0x43e38`), the
measured time uncertainty, resolution 1e-7, and its valid flag.  Two of
the firmware's faults are kept (quirks.md): the unreachable fits, and
the halves fit, which nothing calls, keeping the 64-entry scale.  The
function check gives `efc_history_update` each aging state, each stage
that sums and one that does not, and each weight's bounds of samples
and uptime, its ring wrapping and full; `aging_fit` its fits' bounds;
`fit_quality` each mode; the fits and `linear_regression` histories of
none to all entries; `fit_three_point` each failure and the curvature
too small for a float (`EFC_HISTORY_CASES_Z3815A` to
`KENNETH_MEASURED_CASES_Z3815A`), which a bound or test planted wrong
fails.

Then the loop's steering and its readings' flags typed, a refactor
ahead of writing the stages, no figure changes.  `loop_steering`
(`0x102768`, `0x1c` bytes, from `holdover_steering`'s end) is the
58503A 3704's `loop_steering_state`, laid out alike (`make
record-access`, no misfit; `check-layout.c`): the normal loop's and
`startup_pll`'s integral, block sums, counts and gains, where three
hand rows had named its integral, its TI sum and, as a filter weight,
its proportional gain.  The long at `0x102784`, which a hand row had
taken for `fine`'s readings, is three flags, as the 58503A's are at
`0x10238c`: `interval_tick_wait`, which the periodic interrupt tests
(`0x22134`), the flag that a reading was replaced by a wait for a dead
1PPS (`interval_reading_replaced`, `0x102785`), which the 58503A's C
reaches through a pointer, and `interval_armed_without_pps`; `fine`'s
readings, `fine_readings`, start at `0x102788`, reading i at four
times i past `0x102784` (`0x4ef18`).  The fit's sums are named as the
58503A's are (`fine_sum_i` to `fine_x0`), so that the `fine` scenario's
presets reach them here too.  `pll_normal`'s byte at `+0x1c`,
which it reaches through a pointer in its frame, is its state,
`pll.normal_state`, `PLL_NORMAL_RUNNING` as the 58503A's: the function
is the normal loop, stage 7, whose debug line is "pll_normal - Error
with measurement" (below).

Then the loop's stages and its readings written by hand, no difference
new.  `rewritten/pll_reading.c` writes this image's reading,
`interval_wait_reading` (`0x4e7ba`) and
`interval_next_reading` (`0x4e5bc`), the 58503A 3704's but that
while `PLL_CLOCK_FROM_GPS_HELD` (`0x10218b`, `pll.h`) is set, outside
the n3 lock pll stage, they read no counter: they wait for the periodic
interrupt's tick and give a valid reading,
`interval_next_reading` of 0, and the latter marks a reading
armed without a 1PPS only while the counter is read; hand rows give both
their prototypes.  `rewritten/pll_stages.c` writes the stages over
`pll`, `loop_steering` and the readings' flags (above): `coarse`
(`0x4e890`) and `fine` (`0x4ea54`), the 58503A's but that each sets the
EFC from the frequency through `efc_for_frequency_change`, as n3 lock pll does, and
`fine` takes each reading as the interval's mean, after a sync goes on
within 10 us or syncs again, ends its fit early once the slope passes
500 ns over the readings so far, and fails a frequency only while the TI
limit is not overridden; `fine_sync_adjust` (`0x4e48e`), which asks for
one step of 100 ns either way, its bound for more inside the 100 ns it
has passed; the normal loop, stage 7, whose debug line is "pll_normal -
Error with measurement" (`startup_pll_z3815a`, `0x4ddea`, the seeding's
name), and the start-up loop, stage 5 (`startup_pll`, `0x4d652`): the 58503A's,
their EFC step filtered toward the aging term over the time constant,
bounded by the step limit, before it is integrated, the EFC set through
`efc_set`, the OCXO calibration's gain given each block's first second,
and a leap second's acknowledgment asked for when `gps_month_changed` says so
too; the start-up loop waits for 7200 s of uptime where the 58503A's
waits for the EFC history's first entries, and a block past 500 ns
starts it settling again at the first time constant; power-up, stage 1
(`powerup`, `0x4f76a`), the 58503A's but that it clears the aging term and the
loop's EFC step after the history (`memset` of `0x35c` bytes), waits for
`ocxo_warm`, raising `outer_oven_enabled`, goes from GPS to the fine setting,
sets no clock while `PLL_CLOCK_FROM_GPS_HELD` is set and on the external
reference logs the external's validity, through two flags named here,
`first_satellite_logged` and `gps_reference_logged` (`0x10286c`,
`0x10286d`); `holdover` (`0x4ce18`), whose predicted EFC's age is half
an entry more than the 58503A's and which keeps no start date;
`enter_holdover` (`0x4cc8c`), which keeps the start's uptime and on the
external reference logs its 1PPS's events; `holdover_recovery`
(`0x4d350`), which restarts the time constant after 250 s of holdover,
not 350; `holdover_within_limit`, `holdover_duration_count`, which
forces no PWM level, and `gps_reference_update` (`0x4e41c`), good too
while `PLL_CLOCK_FROM_GPS_HELD` is set.  The three holdover stages call
`output_inactive_request_bit_11`, which asks the output's controller
for the output inactive (below), as they leave with a TI or hardware
hold cause.  `rewritten/pllc.c` writes `efc_mode_done` and
`efc_mode_expire` (`0x4f2ae`, `0x4f2d8`), the 58503A's.  `0x517e0`,
which nothing calls, is `n3_lock_slew`, a hand row named by its debug
line ("curr offset= %f slew ti= %e zero_ti= %e"): it moves
`n3_lock.slew_offset` a step a call toward the TI, back toward 0 within
the TI it would stop at, 100 ns plus the offset's square times its
fourth argument over twice the step, in units of 1/3145728000, bounded
by its second, and passes it to `n3_lock_offset_nothing`; what the
offset and the two arguments measure is not established.
`rewritten/pll.h` holds the EFC history's 32 entries, their mask and an
entry's 2700 s, which `pll_aging.c` shares, `PLL_CLOCK_FROM_GPS_HELD`
and `pll_stages_check_causes`, which `pllp.c` shares.  Two of the
firmware's faults are kept (quirks.md): `fine_sync_adjust`'s bound, so
that `fine` never fine-slews, and `n3_lock_slew`'s debug line, which
prints its caller's D4 when slewed in.  The function check gives each
stage its states, counts, hold causes and flags in `Z3815A_LOOP_STATES`,
and `n3_lock_slew`, `fine_sync_adjust` and `holdover_within_limit` TIs
about their bounds (`SLEW_CASES_Z3815A`, `SYNC_TIS_Z3815A`), which a
bound or transition planted wrong fails.  The probes now find
`IMAGE_STATES`' targets too, which they had left out, so that an image's
own States had drawn nothing; and the start-up loop's given cases set
the bytes about `pll.startup_state`, without which the comparison took
the long that holds it for a pointer to the same empty text in each copy
and missed a state planted wrong.

Then the pllp task and its readers written by hand.  `pllp_task`
(`0x50d06`), which image_diff finds new, is the 58503A's: its stage
steps' debug text, "PLL powerup" to "Went into fatal error", names each
stage's routine, and the seeding's corrections now carry four names by
it (`seed_names.py`): `pllp_task`, `powerup` (`0x4f76a`, stage 1),
`startup_pll` (`0x4d652`, stage 5, "startup_pll - Error with
measurement") and `pll_normal` (`0x4ddea`, stage 7, "pll_normal - Error
with measurement"), which the seeding had named `startup_pll_z3815a`.
`rewritten/pllp.c` writes it with the 58503A's set-up and pass, and
this image's own: the EFC's gain is the OCXO calibration's a, not a
constant; it resets the time uncertainty test (`ptest_reset`) and, at power-on, a
condition in the SCI session's status model too (`sci_status_happening`, `0x43528`); and its stage steps, which add
n3 lock pll, the lock to the other card's 1PPS (stage 6, "Went into PLL
lock to other card").  Power-up once past waiting for GPS, power-up
recovery when done, holdover, holdover recovery, start-up PLL and
normal PLL go to n3 lock pll while `switch_word_bit_4_copy` is set; n3
lock pll sets `pll.external_reference` as it starts, and on failing
clears it and the hold causes, overrides the TI limit and goes through
`enter_holdover` to holdover recovery; normal PLL returns to start-up
PLL at the first time constant when the ten readings' mean passes 500
ns; and every stage but power-up recovery, idle and fatal error calls
`n3_lock_offset_nothing` as it starts.  It does not select between the
GPS's and the external 1PPS, which the previous notes said: the stage
does, by its entry and exit.  A reply from `plla_exchange` from either
setting sender (2 or 3) completes a setting.  It writes the rest of the
group as the 58503A's with this image's differences: `pll_mode` and
`get_ffom` (n3 lock pll locked, FFOM 3), `kenneth_predicted_get` (n3
lock pll while `standby_from_unlock` and `switch_word_bit_11` are set),
`clock_check_against_gps` (a match while the byte at
`0x10218b` is set, `pll.h`), `pll_stage_status` (by
`pll.external_reference`, leaving the PWMA output and n3 lock pll),
`pll_init` (n3 lock's 1800 phase passes, the EFC set, a tolerance of
1e-6 and, by the switch word's bit 12, `max_loop_time` 1000 s, else
500 s with the OCXO calibration's defaults; its result none, where the
seeded prototype took the bit's test left in D0, a hand row),
`pll_reference_check` (`outer_oven_enabled`), and `pll_restart`,
`efc_gain_set`, `kenneth_present_get`, `recovery_suffix_index` and
`holdover_waiting_reason` unchanged but for addresses.  Hand
rows name `retained_block`, `gps_ack_abandoned`, `first_satellite_logged`
(which `powerup` sets) and the plla counters at this image's addresses.  The function check
gives `pllp_task` its entries, a power-on with the preserved region
restored among them, and each stage's routine answered with a drawn
result (`PLLP_TASK_STATES_Z3815A`), whose longer runs both copies stop
at the step limit, and the readers each stage
(`PLLP_STAGE_STATES_Z3815A`, `CLOCK_CHECK_STATES_Z3815A`); the
function check now probes an image's own States' presets too.
`powerup` and `startup_pll` are left to `pll_stages.c`, whose loop
helpers they share.

Then the rest wave began with the function check's RAM comparison
fixed, which loop run 3 found blind to a state byte.  The comparison
takes a long that differs for two pointers to the same text, running
back over the bytes alike before them, and it took two places in one
region, ROM, for one: a byte between zeros reads as a vector's address,
`pll.startup_state` 2 and 3 as `0x200` and `0x300`, whose vector
entries end in the same three bytes and a NUL, so that a state planted
wrong passed until the given cases set the bytes about it.
`harness.same_literal` now takes two pointers for the same text only in
two regions, one in ROM and the other in gcc's constants or an
overlay's code, so that a byte's change is always compared, and the
start-up loop's given cases no longer set the bytes about the state,
nor the time uncertainty test's the aging curve's HQ beside its own,
which a state planted wrong fails without: start-up PLL waiting for the
history past its uptime, the test kept running past its time.  No
function of any image fails anew: the public three's figures are
unchanged, and so are this image's.  And
`IMAGE_STATES` named this image twice, the pllp task's entry, added
beside the loop stages', silently taking its place, so that the loop
stages' own States (`Z3815A_LOOP_STATES`) had not run since; they are
one entry now.

Then loop run 3's small items.  `pllp_task`'s walk through its stages
has given cases of its own (`PLLP_WALK_CASES_Z3815A`): each a path its
stage routines' results, fixed for the case (the given cases' `hook
results`, and `hook leaves` for `pll_normal`'s mean flag), make from
power-up or power-up recovery, every transition `pllp_step_stage` makes
taken in one, and its loop ends, both copies alike, at its ninth pass,
counted in `watchdog_pll` (`IMAGE_COUNTED_LOOPS`; a counted loop's
counter may now be any size), so that the drawn cases too are compared
where they have got to rather than run to the step limit and skipped,
and all of them run.  Power-up's self-tests (`selftest_print_failure`)
are answered too: their GPS self-test, which the harness never
answers, had held every case starting in power-up in its set-up, short
of the loop.  Each of three transitions planted wrong fails: holdover
recovery done to normal PLL, normal PLL's restart past 500 ns to
holdover recovery and power-up's to n3 lock pll to holdover recovery,
the last two of which the drawn cases had passed, since `pllp_task`
clears the mean's flag as it starts and only `pll_normal` sets it, and
no power-up reached the loop.  `PLL_AGING_ENTRIES`, the EFC history's 64 entries, is each of
the other three's own `pll.h`'s, not `common/pll.h`'s, and this image's
32 is its `pll.h`'s by the same name; the three's identical
`PLLC_FLAG_SEND_TO_GPS` is `common/pllc.h`'s, with the flags `common/pllc.c`
named.  `fine_sync_adjust`'s seeded note, the 58503A's "one to three
steps", is a hand row saying what this image's does.  And
`kenneth_predicted_get`, on each `:KENneth:PREDicted?` outside start-up
PLL, calls `standby_from_unlock`, which counts its calls as passes toward its
700 within 4 ns, so that queries hasten its standby (quirks.md).

Then the flash written by hand, the installer's and the primary's
test, no difference new.  This image's flash is not the others' two
pairs of AM29F010s but one part, 16 bits wide, which its code commands
with Intel's command set, a command in a word's low byte: `0x50` clears
the status register, `0x40` and the word program it, `0x20` and `0xd0`
erase a block, `0xff` reads the array again, and from a program or erase
on a read gives the status, bit 7 set once done, bits 5 to 3 its errors
(`restart.md`, "Erase and download (Vatican installer, read)"), the
part not identified (below).
`rewritten/installer/installer_scpi_diagnostic.c` writes `installer_flash_program_word` (`installer::0x107e3e`, image_diff's
lead at 0.465, now a hand row) and the new `installer_flash_erase_block`
(`installer::0x108086`), each setting the output latch's bit 14 around
the commands through `installer::0x100fbe`, five tries while an error
shows; `:DIAG:DOWNload`, the 58503A's over this image's range, `0x20000`
to `0x7ffff`; `:DIAG:ERASe`, its three 128 KB blocks in turn; and
`:DIAG:ERASe?`, which reads from `0x20000` where the others' read from
`0x10000`, the same instructions, rule 1's masking taking the constant
for an address, so that it went back from `common/` to each image's own
`installer_scpi_diagnostic.c` (`rewrite.md`, "Shared C"), one function
moved out, the generated cases not telling the two apart.  The
primary's `:DIAG:TEST:FLASh?` test is new: `flash_test` (`0x3f54e`), in
supervisor mode, 1 when `flash_test_erase` (`0x3f4b0`) fails to erase
the block at `0x4000` and read `0x4000` to `0x5fff` erased, 2 when
`flash_test_program` (`0x3f4f8`) fails to program `0x5555` and `0xaaaa`
at `0x4000` and `0x4002`, the words this image holds there, each with
every interrupt masked through the primary's own copies of the two
routines in RAM, `flash_ram_program_word` (`0x10443a`) and
`flash_ram_erase_block` (`0x10449a`), three tries each, the watchdog
serviced as they poll and the latch's bit left as it is.  They are
the primary's own records, at `0x71f5e`, which its reset unpacks
(`primary_unpack_records`, called at `0x24f88`, pointed at real
records here, where the others' point at none); the C calls them as
the image does, the word pushed as a word.  The harness models the
part (`harness.WordFlash`, `../firmware/README.md`, "Hand-written C") for both
profiles, only the blocks the code erases and reads back, and starts
the primary's RAM with its records unpacked (`Profile.records`), so
that `flash_test` and `scpi_query_DIAGnostic_TEST_FLASh`, skipped
while the RAM held no routines, now run; a read is an effect only
while the part gives its status.  The function check gives the
installer's flash routines and handlers this image's addresses,
blocks and records (`FLASH_CASES_Z3815A`), the erased flash kept below
`0x20000`, which a range from `0x10000` reads otherwise.  And the
seeding drops `installer_duarta_drain`, whose one branch image_diff
found inside `installer_console_write_polled`: this image's installer
reads nothing from DUART channel A, and `common_check.py`'s finding
for it is gone.

Then the rest wave's records typed, a refactor ahead of writing them,
no figure changes.  `0x57cd8`, which tps's commit calls, is
`gps_periodic_send`, a hand row named by what the code does, and the
cells at `0x1015a6` it keeps are `gps_periodic`, a `gps_periodic_state`
(smartclock.h, `check-layout.c`; structures.md, "The GPS task's
link"), each field where `make record-access` finds the code reaching
it: its stage, the setting `gpsm_task` leaves it to query, its queries
and its sends; its two fixed sentences, `int,GSV00` and `int,anc00`,
are `gps_periodic_gsv` and `gps_periodic_anc`, `gps_fixed_sentence`s,
and `gps_command_message` (`0x101658`) is placed.  The event log's
three cells this image adds, a ring's ends and its lap byte, are hand
rows (`log_oldest`, `log_newest`, `log_lap`; structures.md, "What the
prints name"), and so is `lifetime_event` (`0x1023d2`).

Then the rest wave's records written by hand: the lifetime record's
update, the event log's erase and the GPS task's periodic sentence,
which made three that failed and three skipped agree, no difference
new.  `lifetime_update` (`0x44ed2`), whose decompiled reading took a
bus error in every case, and `lifetime_event_run` (`0x44e9c`) are the
58503A's (`records.c`), and `clock_set`, which failed only by calling
it, agrees.  `log_erase` (`0x45a16`, a new `log.c`) is the 58503A's
with the ring's three cells reset, its newest one past its last, so
that the first entry is 0; the decompiled reading had logged gcc's
"Log cleared", whose address the EEPROM's entry then held.
`gps_periodic_send` (`gps_requests.c`) sends by `gps_periodic`'s stage
the query of the setting `gpsm_task` sent last, up to four in a row,
else `int,GSV00`, and `int,anc00` once it has sent 59; any other stage
sends nothing.  Its generated cases had queried code 0, whose
descriptor both copies call through at an instruction, so that it and
tps's two commits, which call it first, were skipped; the function
check gives the three each stage and one past them, no query, codes
with a query, one without, one `gps_time_raim_supported` refuses and an
Oncore code's, its counts about their bounds, and time RAIM or not
(`GPS_PERIODIC_STATES_Z3815A`).  A query the builder refuses is sent
255 bytes long (quirks.md).

Then the SCPI side's failures written by hand, its two sessions named,
no difference new.  The Z3815A runs a SCPI session on each of its two
ports, each its own task's: `scpi_task` (`0x3cb10`, "scpi") on DUART
channel B, the SCPI port, and `sci_scpi_task` (`0x3cae4`, "sci") on the
SCI, the console, which `root_task` starts unless the console goes to
pForth (`0x233d0`).  The port layer, the 58503A's with a case for port
1 beside port 2 in each switch, and the SCI session's routines, each
the SCPI port's over cells of its own in the same layout
(`structures.md`, "The SCPI session"), are named by their callers and
the method table at `0x3c5d6`, the seeding's corrections now carrying
eight more (`seed_names.py`): `port_prompt_set`, `port_session_init`
(which the seeding had named `port_prompt_get_z3815a`),
`port_prompt_get`, `port_report_errors`, `scpi_input_source`,
`status_report_from`, `status_prompt_refresh` and `enter_installer`.
The handlers' request source is `0x3c84e`, 0 for the SCPI port's object
and 1 for any other, the SCI's (`scpi.h`'s `REQUEST_SOURCE_SCI`, the
shared `request_source`'s 1, which the others' images never pass), so
that the three findings it and the two misplaced names made are
removed and `common/`'s handlers, unchanged, are this image's too;
`status_report_from` (`0x3fac2`) reports 1 and 3 to the SCI's status
model through `sci_scpi_status_report` (`0x3fa72`), and
`status_prompt_refresh` (`0x3c63e`) prompts for either session's.
`rewritten/scpi_port.c` writes the port layer, the SCPI port's
routines the 58503A's own (its object, prompt setting, read, request
for service) and the SCI session's; `scpi_engine.c` the request
source, `scpi_query_failed`, both sessions' inits, `scpi_task_run`
and both tasks; `status.c` the two reports; `scpi_system.c`
`:SYSTem:COMMunicate:ALARm:PROMpt` and its query, the 58503A's; and
`scpi_source_ptime.c` `:SOURce:PTIMe:TDATe:DEFault?` (`0x41c08`), new
here, which also serves `:TDATe:GPS?` and `:TDATe:UTC?` by their path
words, whose decompiled reading laid the date's four bytes over its
saved frame pointer.  Hand rows type `port_error_reports`, whose
reading as longs had the session's init overwrite its masks, and the
SCI session's cells, and name `duartb_port_read` and
`duartb_port_open`, which the SCPI port's read and init call.
`scpi_interpret` counts as known, as the 58503A's does: its session
reaches `:DIAG:OS:PROC?`, whose `os_report_process` adds the D6 the
interpreter leaves to the memory column (`0x2699a`) beside the D5
share (`function_check`'s `SESSION_SHARE`).  The SCI's fourth error
report, SCSR's IDLE bit, is one its receive errors never hold
(`quirks.md`).  The function check gives the port layer each port and
others, `scpi_task_run` both ports, the request source each session's
object, `status_report_from` each source, `status_prompt_refresh` each
model and `:TDATe:DEFault?` each path word (`SCPI_PORT_CASES_Z3815A`).

Then the ES message written by hand, with `print_exception` sent back
to each image's C ahead of it (above).  The Z3815A's ES message is the
Z3805A's in its cells, `es_ascii` (`0x1043b2`), the byte after it, which
`pllp_task` sets and nothing here reads, named `es_enabled` as the
Z3805A's at its place, and a 60-byte `es_message` (`0x1043b8`) with
`es_length` after it, but not in its code: `timecode_update` starts it
(`es_start`, `0x23dbe`) on even GPS seconds while `tcode_continuous` is
set, allowing channel B's asynchronous sends and setting output compare
4 (`es_schedule`, `0x246fa`) `0x51eb` GPT ticks after the 1PPS capture;
at its match `es_send` (`0x24684`) builds the message (`es_build`,
`0x24050`), sends it on channel B and sets the compare `es_period`
(`0x100e8c`, `0x147ae` ticks) on, at whose match `es_end` (`0x2466c`)
forbids the sends again; `es_sent` (`0x100e8a`) tells `primary_user_87`
which match it is.  The message is binary, `0xaa 0xcc`, thirteen bytes
of time, a status and an error byte, a return and a 16-bit sum
(`es_checksum`, `0x23dde`), or, while `es_ascii`, text; its time is GPS
seconds (`es_time_seconds`, `0x23e16`, zero-padded to the thirteen) or,
while `nv_settings.gps_utc`, the year, day, time and offset as digits
(`es_time_digits`, `0x23e5c`); its status (`es_status`, `0x23fb2`) and
error (`es_error`, `0x104438`, which `es_error_update`, `0x23f3a`, sets
from the `backp` task, `backp_task`, `0x34e1e`) go through the time
code's `:DIAGnostic:TCODe` AND and OR masks, by which the two are
named.  `rewritten/timecode.c` writes `es_start`, `es_time_seconds`,
`es_build`, `es_send` and `es_schedule`, which failed for the
decompiler's long over the three cells at `0x100e88` and its copy of
six bytes from a four-byte local; hand rows name the rest at their
addresses, left as the decompiler's reading.  `es_send` compares the
count with what `es_build` leaves in D0's high word, 0 on every path
(`quirks.md`).  The function check gives `es_build` States of each form
and mask, and `es_send` periods that pass at once, wrap or not
(`ES_BUILD_STATES_Z3815A`, `ES_SEND_STATES_Z3815A`), and the Z3815A's
`print_exception` debug output and the kernel on.

Then the root task and the primary's unpacker written by hand.
`root_task` (`0x2321c`, `rewritten/main.c`) is the 58503A's but for
this image's own: it sets the SCI session's status model up after
`status_init` (`sci_status_init`, `0x43548`), reads the log through
`log_init`, creates no front panel's task but `backp` at
priority 90, which it starts at `backp_task` (named in the ES wave,
above), and starts both SCPI sessions' tasks (the SCPI side, above):
the SCPI port's always, through `FUN_000230d6`, which runs `0x3cbb6`,
the creator of "scpi" at `scpi_task`, through `spoo_run`, and the
SCI's unless the console goes to pForth, through the seeded
`scpi_task_start` (`0x230f6`), which runs `0x3cb3c`, the seeded
`scpi_task_create`, the creator of "sci" at `sci_scpi_task`.  Those
two seeded names are the 58503A's for the one session it has; this
wave leaves them, and the first link run (below) moves them to
`0x230d6` and `0x3cbb6`, the SCI's being `sci_scpi_task_start` and
`sci_scpi_task_create`.  The
decompiler's reading had dropped the idle loop's count, so that gcc's
copy halted where the image's counted.  `primary_unpack_records`
(`0x5ec34`, `rewritten/boot.c`) is the 58503A's with this image's
records, `ram_routine_records` (`0x71f5e`, 214 bytes, a hand row): an
S, a C record of no bytes, the one that holds `flash_ram_program_word`
and `flash_ram_erase_block` (above), and an E, which it unpacks where
the others' find no S; the decompiler had read them as the text "C",
so that gcc's copy wrote far out of RAM.  Its seeded row, which said
it always returns 1, is a hand row in its place.

Then the first link run: the functions `make check-link
IMAGE=z3815a-4010` named missing that are carried, identical or
relocated against the 58503A, written by hand, each the 58503A's C
ported over this image's records and addresses (`make report-link
IMAGE=z3815a-4010` lists what is left, by module, the carried first).
Most are files of their own that the image lacked, the SCPI handlers'
groups, the self-tests, the calendar, leap, `klok`, `nv`, the DUART's,
the EEPROM's and the installer's SCPI engine and port; the rest join
the image's own files.  The 58503A's `records.h` and `gps.h` become
this image's own with its values: the records' tag is "S3" and the
firmware revision "U-4010.0" (`identification_record_write`, `nv_save`),
and `idn_model_default`'s model "Z3815A".  The installer's SCPI task is
"sci" here, where the 58503A's is "scpi".  Hand rows place the labels
the carried code reaches that the seeding left unplaced, each where a
relocated function's instruction gives it (`status_conditions`,
`internal_pps_last_count`, `task_name_text`, `object_name_text` and
three SCPI parameters), and `STATUS_CONDITION_36` and `_37` join
`status_condition_code`, which `status_happening` clears as the
58503A's does.  Three pairings are corrected (`z3815a-4010.md`, "The seeding's
exceptions"): `duart_early_init`, which this image's boot code has no copy of,
and `scpi_task_start` and `scpi_task_create`, which start the SCPI
port's "scpi", the SCI's twins named `sci_scpi_task_start` and
`sci_scpi_task_create`; the rest wave's `scpi_task_create` had been
written as "scpi" at `0x3cb3c`, which creates "sci", and the function
check, whose kernel model does not compare a task's name, had not seen
it.  Left as the decompiler's reading, for a later run, are the carried
functions whose C names the 58503A's data or records where this
image's differ: the console's word table (`diag_words_define`), the
health monitor's oven report, `nv_restore`, `gps_command_send`,
`pll_tfom_digit_store`, `:RTCM?`, the RAIM handlers, which pass the
GT-74's script code, the installer's line reader, console read and
response formatting over its other layout, and seven whose ported C
the function check failed on its texts and tables
(`status_preset_done`, `selftest_print_failure`,
`:DIAGnostic:IDENtification:DEFault?`, `duartb_settings_preset`,
`installer_status_prompt_refresh`, `installer_scpi_prompt` and the
installer's `*IDN?`), and four whose ported C made a caller fail: the
parameter record's save (`save_parameter_record`,
`parameter_record_save_reported`), which writes the 58503A's record,
failing `duartb_settings_preset` and `sci_settings_preset`, and the
event log's page reader and writer (`log_page_read`, `log_page_write`),
whose copy and compare this image's code makes a long at a time, failing
`log_erase`.  The changed and new functions are the later runs' too.

Then the first link run's hidden agreements: three of its ports agreed
in the function check while wrong, each found by hand, `log.c`'s 30
texts at the 58503A's addresses, `hmon_reset`'s flag at the 58503A's
`0x101e6e` and the SCI's task created as "scpi" at `scpi_task`.  The
check now compares each (`rewrite.md`, "The verification"): the text
pointers a function's own calls pass, by what they name, with every
code of `log_event` given; a creator's create and start, finding
no task in its odd cases, the creators found by their calls, where a
list of names had left `sci_scpi_task_create` out; and the first case
again with the cells one copy alone read, or either wrote and neither
read, poisoned.  Each of the three, planted again, fails.  Rerun on
every image, it finds more that had agreed while wrong, each fixed from
the image's code: in this image, `console_read` returning DUART channel
B's read errors where the image returns the SCI's (`0x30986`), and
`efc_write_dithered` writing `pll.efc` where the image writes
`puck.efc_written`, the EFC as the port E link corrects it
(`0x363a6`); in the 58503A 3704's, `oncore_visibility_message` without
the count's clamp to the list's 12 entries (`0x5073e`),
`gps_print_instrument_state` printing the cable delay less the
calibration's offset where the image prints it as the engine gives it
(`0x492a4`), and its fix algorithm's line in another format, and the
four Time RAIM handlers asking `gps_message_supported` of
`GPS_REQUEST_TRAIM` where the image asks of their descriptors' request,
`GPS_SCRIPT_TRAIM`, which it knows nothing of; and in the shared
`robin_strip_xnon`, a lone ':' matched as a prefix where every image
tests the character.  Two of this image's functions left as the
decompiler's reading now fail, for a later run: `status_snapshot`, and
`status_snapshot_update` through it, take the interval mean's flag word
from `0x102c62`, the low half of the long the export declares at
`0x102c60`, where the image copies the word at `0x102c60` (`0x55d80`).
The public three's function checks are otherwise unchanged; each
agreeing function's cases count the poisoned one.

Then the second link run, beginning with those two.  `status_snapshot`
(`0x55d1e`, `rewritten/screen.c`) is the 58503A's over this image's
snapshot record: it copies the interval mean and the word at
`interval_mean_flag`, the flag and the byte after it, as the 58503A's
does (`0x55d7a` to `0x55d82`), takes the card's alarm words, its clock
deviation flag, the byte at `0x102180` and the redundancy code under
the raised mask with the rest of the loop's state, makes `0x4bc0e`'s
reading its absolute value, and gives the height and its type as GPS
or MSL by `engine`'s bit 6 (`0x55fec`), the hold position's type
its own.  `status_snapshot_update` was already written (the GPS wave,
above); it failed through its call.

Then the carried and changed functions of the GPS control, the NV
register, the records, the event log, the status system, leap and the
screen, written by hand.  Most are the 58503A's C over this image's
records, its changed functions changed only in a jump table's bytes or
a callee: `pll_tfom_digit_store` stores `pll.tfom_digit` (`0x4f554`);
`gps_command_send` sends this image's request codes, a copy of the
arguments, and stores code 7's interval in `gps_status_print_interval`
(`0x102172`, `0x508a6`), toward which `0x5bd26` counts
`gps_status_print_count` (`0x102173`) and prints `gps_debug_status`
(`0x5be94` to `0x5beaa`); `nv_clear_and_reset`, `leap_event_schedule_gps`,
`leap_event_create` and `log_status`, the 58503A's as they stand;
`port_status_model` gives `scpi_status_model` for ports 0 and 2 and
`sci_scpi_status_model` for 1 and 3 (`0x430d8`), else the port less 3;
`satellite_find` finds none while no visibility is received
(`0x5bab2`); and `status_screen_length` is 25 lines (`0x5bd22`).
`nv_restore` copies the image's ROM defaults, `nv_settings_defaults`
(`0x46f58` to `0x46f72`), where the 58503A's C holds its own, and
`nv_save` and `nv_load_slot` read this image's tables, typed by hand
rows: `nv_numeric_params`, 24 descriptors, where the seeding carried
the 58503A's 23, and `nv_setting_params` (`0x47524`), 19, the loops'
bounds (`0x47106`, `0x47180`), with the bytes `nv_load_slot` counts
(`0x102654`, `0x102656`).  The parameter record's save and read take
the SCI's settings from `sci_settings` (`0x45236` to `0x4524e`), where
the 58503A's saves channel B's twice, and the read restores both and,
when the checksum fails, both ports' ROM defaults
(`duartb_settings_defaults`, `sci_settings_defaults`); the presets take
each port's defaults and apply them, channel B's through `duartb_port_settings_done` (`0x2e5d4`, below) and
the SCI's through `duartb_settings_done`, which reconfigures the SCI
here (above).  `status_preset_done` gives this image's tables
(`0x435d6` to `0x435fc`): the Hardware register's enables are bits 0 to
14 and its positive filter all but 10 and 11, where the 58503A's leave
out bit 5 and, from its filter, 10 and 11; its restores are for
`REQUEST_SOURCE_STARTUP`, whatever its source (`0x4c8c2`), as the
58503A's.  The event log's page read
and write, which link run 1 left, agree as the 58503A's.  `log_read`
counts an entry from the ring's oldest, `log_oldest` (`0x45d32` to
`0x45d5a`), reads its page whatever `log_page_number` holds and passes an
entry's first argument whole (`0x45e5c`), where the 58503A's passes its
low byte; `log_reset_cause` adds the backp task's watchdog count
(`0x36834`).  On the screen, `satellite_status` gives Time RAIM's
isolated class, passing `satellite_track_class` the long past the
visibility record, `gps.raim_satellites` (`0x54b58`), and
`satellite_status_list` copies `satellite_status_blank_entry`
(`0x5a3ba`, a hand row) over the unused entries.  `gps_init`
sets up the periodic sentence (`0x57c2c` to `0x57c38`) and the fix mode
(`0x57c74`) where the 58503A's sets `field_571`.

Then the platform's and devices' carried and changed functions, written
by hand the same way.  The health monitor's converts scale the oven
current by 3.9035797 and the antenna current by 0.3837 (`0x33560`,
`0x3357a`), where the 58503A's take 250/255; `hmon_check_pll_stage`
takes stages 3 to 7, n3 lock pll among them (`0x33aaa`);
`oven_warmed_up` asks the oscillator current's average below its
`hmon_channels` entry's maximum, 340 (`0x33c74`, `0x33c80`), and
`hmon_report_oven_warm` reports it, each given cases with the monitor
valid below, at and above the limit (`function_check.py`'s
`oven_warm_cases`), since zeroed RAM's nominal, 250, lies below it;
`hmon_check_antenna_current` faults below 10 while the switch word's
bit 13 is set, with PORTF0's bit 1 clear, or above 70 (`0x33bd8` to
`0x33c2a`); `hmon_smoothed_add` settles for 900 s.  The GPS 1PPS check
is the Z3805A's with this image's own: a reference in a state other
than 9, 8 or 6 marked dead once (`0x3691e`), a questionable one brought
back by a good short gate (`0x369e0` to `0x36a04`), the external dead
flag the complement of `return_one` (`0x36aa2`) and taken while
`pll.external_reference` is set (`0x36ac2`); its reset clears both
references' flags too (`0x36892`).  On the DUART, `duart_output_bits`
drives OP6 and OP7 alone, its shadow first (`0x2e862`), `duart_test`
tests the interrupt vector alone (`0x2ed8a`) and `duart_early_init` is
the 58503A's boot copy over `selftest.uart`; channel B's wrappers are
the Z3805A's SCI ones on device 3, `FUN_0002e5d4` named
`duartb_port_settings_done`, its release for the time code closes
device 3 (`0x2e6da`) and its transmit interrupt holds `drtb_puts`'
bytes while an async block is allowed (`0x2f172`).  The self-tests:
`selftest_print_failure`'s table has no display entry (`0x28e54`),
which link run 1's port had, `selftest_uart_with_lamp` lights OP7
(`0x294f8`), `lamp_test` walks the latch's eight low bits
(`0x28cb8` to `0x28d06`), `qspi_efc_test` sends 0x5555 and 0x2aaa
(`0x29140`, `0x2917e`) and `selftest_gps` takes eight channels by
`gps.engine`'s bit 7 (`0x284e0`).  `gpt_init` clears port GP as
inputs (`0x221d2`); the console's words pass source 1 (`0x23152`),
`console_halt_hook` closes the SCPI port and creates "sci"
(`0x23124`, `0x23132`), and `diag_words_define` is this image's 89 words
(`0x2cef0`); the OS reports print through `duartb_printf` but for source
1 (`0x270c8`) and `psos_config_init` copies four devices' I/O table
(`0x5eb2a`, now `io_table`, from `io_table_defaults`); `tcode_request`
takes formats 0 to 4 and the SCI for a nonzero second argument
(`0x23d78`), and `timecode_update` starts the ES message on even GPS
seconds (`0x2422e`) and ends its checksum with CR LF (`0x24532`);
`system_init` clears `sci_status_ready` (`0x22d42`) and copies 0xb2
sample bytes (`0x22d66`); `fpga_fields_to_registers` fills eight
registers (`0x49678`); `qspi_queue_setup` sets up QSPI device 0's six
bytes (`0x30d32`).  Left as the decompiler's reading: the counter's
register loads (`counter_load_registers`, `interpolator_prepare`,
`counter_configuration_init`, `counter_arm`, `sync_request`), whose
`counter_configuration` here is laid out as the shared
`counter_work_state` is not, its registers, calibration, three mode and
state pairs, sync count and interpolator's offset and scale each
further in (`0x4992a`, `0x49938`, `0x49118`), which needs that type split
in `common/`.

Then the SCPI handlers', the installer's and the GPS task's, written by
hand.  `:DIAGnostic:IDENtification:DEFault?` gives "Z3815A" and the tag
"S3" (`0x3e31a`, `0x3e324`), which link run 1's port did not; the four
Time RAIM handlers ask `gps_message_supported` of their
descriptor's request, `GPS_SCRIPT_TRAIM` (`0x3de6c`, `0x3df46`);
`:LOG:COUNt?` takes a MIN or MAX bound, MAX 222 for the event log
(`0x3e638`); `:ROSCillator:EFControl:DATA` is a long (`0x3ee66`,
`0x3eea6`) and `:TMODe:DATA` a word (`0x3f77c`); `:QUERy:RESPonse?`
copies the SCI session's echo for any source but 0 (`0x3ecba` to
`0x3ecc6`), into `sci_scpi_echo_response`; `scpi_set_ANT1` reports an
undefined header (`0x3dddc`); `:RTCM?` passes `tcode_request` the
source (`0x42002`); the ALARm port's queries and setters take port 2
as DUART channel B and port 1 as the SCI (`0x441b6` to `0x448a0`); and
`:SYSTem:LANGuage` takes PFORTH and INSTALL from the SCI alone
(`0x4498e` to `0x449a0`).  The installer's console is the SCI, port and
source 1 (`installer::0x10760a`), its session's error masks the SCI's,
its `*IDN?` country "Vatican" (`installer::0x100cda`), which link run
1's port took for the 58503A's "USA"; its prompt text is `char[10]` at
`installer::0x10ae90`, before `installer_idn_response` at
`installer::0x10ae9a`, where the seeding's `uint8_t` row had left the
two prompts' ports failing; and `installer_sci_driver`
(`installer::0x10b006`, `smartclock.h`, `check-layout.c`) is the SCI
driver's state with a pending count, over which the installer's line
reader, console read and output are written.  `installer_vsprintf` is 44
bytes (`installer::0x10ac24` to `installer::0x10ac4e`), the export
sizing it into the RAM after it.  `gpt_init` and its installer copy
share `startup.h`'s body.  `gps_reference_record.valid` is typed as
`gps_reference_validity`.  `gpsm_task` (`0x57e3c`, `rewritten/gps_task.c`)
is the 58503A's over the GT-74's sentences: a request kept as received
and translated before it runs (`0x57fd2` to `0x57fe6`), a message run
as `gps_script_message` (`0x5e3c0`, a hand row), a sentence built by
`gps_request_build`, its setting's query kept for the periodic
sentence, no answer awaited where its descriptor matches none, and the
tries, D3 here, cleared then too.  Left as the decompiler's reading:
`:SOURce:PTIMe:TCODe:FORMat?`, whose formats 3 and 4, FL1 and FL2
(`0x42082`, `0x420fa`), the shared `timecode_format` has not.

Then the third link run, beginning with the function check.
`counter_read` and `counter_calibrate` (`ti.c`) read and wrote the
58503A's cells of `counter_configuration`, which this image lays out
otherwise: the interpolator's offset and scale at +0x18 and +0x1c where
the image's code reads +28 and +32 (`0x4992a`, `0x49938`), and the
calibration's mode and state at +0xe and +0xf where it compares +18 and
+19 (`0x49118`, `0x49128`).  They agreed: every generated case's
reading holds an error, so that neither reached the counter or the
interpolator, nor did the one case poisoned, the first.  The check now runs every case again poisoned, not the first
alone, but a case in which the copies touched the same cells
(`rewrite.md`, "The verification"), and gives the two their callers'
reading, armed and with no error, the counter ready or not and the
interpolator calibrated or not (`COUNTER_STATES`,
`COUNTER_GIVEN_CASES`): `counter_read` the generated configuration,
each byte apart, so that a copy reading another cell reads another
value, and `counter_calibrate` and `counter_arm` ones that ask for
their work whatever the record's layout, every byte
`COUNTER_CALIBRATE_ALWAYS`, or `COUNTER_SYNC_WHEN_WANTED` and
`COUNTER_WORK_WANTED`, or 1 and 2 by turns, which every mode and state
pair, at an even offset in each image's record, reads as when wanted
and wanted, so that the cells each writes show; and
`interpolator_prepare` its configuration asking for its registers or
not.  A bug planted in each of the 58503A's four, against each new
case, fails.  `counter_read` and `counter_calibrate` now fail, as the
table has them, until the record is this image's own (below).  A bug planted in the 58503A's
`counter_read`, which is right, adding `:DIAGnostic:ROSCillator:TCOefficient`'s
value for `:DIAGnostic:TOFFset`'s, two zero cells, agrees with the first
case alone poisoned and fails with every case.  Rerun on every image,
the check found one more C that had agreed while wrong, the 58503A
3704's `fine` ([`58503a-3704.md`](../firmware/58503a-3704.md)); the public three's
function checks are otherwise unchanged but for cases.

Then the two shared types this image's code lays out otherwise, split
in `common/types/` (`rewrite.md`, "Shared C").
`counter_configuration_fields` leaves `counter_work_state.h`, whose
enums the four still share, for each image's own `smartclock.h`, and
with it `counter_init`, which names it, from `common/ti.c`, and
`ti.h`'s register loads, for each image's `ti.c`; `fconf_regs`, eight
registers here, takes `fpga_read` and `fpga_address_sweep_debug`, with
their table and helper, from `common/fpga.c` for each image's
`fpga.c`, the same C in each.  This image's record is read from its
code, each field where it reaches it
(`check-layout.c`, `make record-access`, structures.md): eight FPGA
registers, copied into the eight of `fconf_regs` (`0x49808`, `0x49a30`,
`0x48ce6`, a hand row where the seeding carried the 58503A's four), the
calibration at +8, the three mode and state pairs at +0x10 to +0x15,
the sync's kind and count at +0x16 and +0x18, the interpolator's
offset and scale at +0x1c and +0x20, and a fourth pair, the start
source's, at +0x24, with its value at +0x26, which `counter_arm` sets
`FPGA_BIT_START_SOURCE` to (`0x4988c` to `0x498a6`) and `0x494d8` asks for,
now `counter_start_source_request`, as `sync_request` asks for a sync, its
call `0x494f2` now `counter_set_start_source`.  `counter_read` and
`counter_calibrate`, their C unchanged, now agree.
`timecode_format.h` is now the formats the four share, T1 to T2, the
head of each image's `timecode_format`, and this image's adds FL1 and
FL2, 3 and 4, which `:PTIMe:TCODe:FORMat` stores (`0x42082`).  The
other three images' exports, made again, are the same as before, byte
for byte, sidecars and all.

Then the six that waited on those types, and the three beside them,
written by hand.  The counter's register loads are the 58503A's over
this record: `interpolator_prepare` and `counter_load_registers` load
eight registers (`0x48ce6`, `0x49a30`), `sync_request` stores the
sync's pair at +0x14 (`0x495c4`), and `counter_arm`, after the sync,
sets the start source when its pair asks, through
`counter_set_start_source`, and marks it done (`0x4988c` to `0x498a6`); `counter_start_source_request` asks
for it (`0x494d8`).  `counter_configuration_init` takes this image's
calibration, 0.3932162 s (`0x49abe`), where the 58503A's is
0.4000003, fills all eight registers from the fields, and leaves the
start source's pair done (`0x49aea`, `0x49af0`).  `:PTIMe:TCODe:FORMat`
takes F1, F2, FL1 and FL2 as T1, T2, FL1 and FL2 (`0x42082`), where the
58503A's takes the first two, and its query gives F1 for T1 and for
T2 with its test prefix, or any format past FL2 (`0x420fa`), where the
58503A's leaves the response; `tcode_request` bounds its format by
`TIMECODE_FL2`.  The setter's descriptor is a hand row,
`scpi_param_SOURce_PTIMe_TCODe_FORMat` (`0x488a2`).

Then names.  The seeding's notes the 58503A's code gave, which the
second link run's C had found wrong here, are hand rows from this
image's code: `hmon_convert_oscillator_current` and
`hmon_convert_antenna_current` scale by 3.9035797 and 0.3837 (`0x33560`,
`0x3357a`), not 250/255; `hmon_check_pll_stage` takes stages 3 to 7
(`0x33ab4`), not 3 to 6; and `hmon_check_antenna_current` faults below
10 with the switch word's bit 13 set, with PORTF0's bit 1 clear, or
above 70 (`0x33be8` to `0x33c2a`), and is called, by `0x3437e` and
`0x3eb46` (`0x3438e`, `0x3eb4e`), where the 58503A's tests below 10 or
above 200 and nothing calls it.  The installer's console routines
seeded as `installer_drtb_*` are the SCI's here, on `installer_sci`, as
`sci.c`'s are on `sci`: `installer_sci_puts`, `_getc`, `_gets`, `_putc`
and `_send_async` (`installer/installer_sci.c`), where the other three
images' installers' are DUART channel B's and keep their names; this
image's `bindings/drtb.h` drops the installer's `installer_drtb_lock`
and `_unlock`, which its installer has no routine for, its SCI's
mutexes being `installer_sci_lock` and `_unlock`.

Then the cheapest of the new functions `make report-link
IMAGE=z3815a-4010` lists, written by hand.  The SCPI handlers the
seeding left unsized: `:OUTPut:ACTive` and `:OUTPut:INACtive` call
`0x34056` and `0x34088` and report -221 Settings conflict where they
refuse (`0x3fd16`, `0x3fd40`); `:OUTPut:ACTive:DISable` and `:ENABle`
call `0x34036` and `0x34046`; `:OUTPut:ACTive:HOLDover:DURation:THReshold`
and its query go through their descriptor, a hand row
(`scpi_param_OUTPut_ACTive_HOLDover_DURation_THReshold`, `0x4857c`), as
`:ROSCillator:HOLDover:DURation:MEASurement:THReshold`'s do;
`:DIAGnostic:OUTPut` sets the output's state through `0x340d4` in
power-up and reports a settings conflict past it (`0x3fd7e`), and its
query gives 0 (`0x3fdcc`); `:DIAGnostic:ROSCillator:PTESt:DURation?`
gives `ptest_duration_hours` (`0x3f26e`).  DUART channel B's device
read, open and close, `duartb_port_read`, `_open` and `_close`
(`0x2e58a` to `0x2e5c6`), read, open and close device 3, the read
returning `duartb`'s read errors (`0x2e5aa`).  The monitors' routines
they call, `0x34036` to `0x340d4`, are left for a later run, their
cells not yet read.

The fourth link run began with a refactor.  `boot_selftest_results`'s
tail is this image's own: its boot code keeps the output latch's
shadow at `+0x0e`, a word, clearing it with the latch and, for a
failure, ORing `0x80` into it and writing it to the latch (`0x5ae` to
`0x5ca`, `0x764`, `0x89c`), where the others' keep the DUART output
bits `boot_reset` resets there, a byte, and its pad; the installer's
latch writers set and clear its bits (`installer::0x100fbe`,
`installer::0x100fe4`).  Its head, to `uart`, is now
`common/types/boot_selftest_results.h`, which each image's definition
includes, and `installer_scpi_query_DIAGnostic_TEST`, which names the
record whole, left `common/` for each image's own
`installer_scpi_diagnostic.c`, the same C in each (`rewrite.md`,
"Shared C").  The other three images' exports, made again, differ only
by the `common/` file left out of them.  The split was backed out
later (2026-11-06): a record that differs in any image is each image's
own whole, so `common/types/boot_selftest_results.h` went and each
image's definition holds all its fields (`rewrite.md`, "Shared C").

Then the installer's SCI driver, the rest of it, written by hand in
`installer/installer_sci.c` as `sci.c`'s is on `sci`, its routines
proven the SCI's by its code: `installer_sci_interrupt`
(`installer::0x1033ec`, the boot vector table's vector 64) reads SCSR
and SCDR and fills the ring at `0x10af04`, which `installer_sci_getc`
reads, so that the seeding's `installer_duartb_ring` and
`installer_duartb_putc_polled` (`installer::0x103162`, which writes
SCDR) are now `installer_sci_ring` and `installer_sci_putc_polled`, the
other three images' installers' keeping theirs, DUART channel B's.  Its
transmitting state, its end-of-transmission schedule, its no-op echo,
its baud rate, its counted write and its XOFF test are the primary's
`sci_transmitting_set`, `sci_transmit_end_schedule`, `sci_echo_none`,
`sci_baud_set`, `sci_port_write_counted` and `sci_transmit_allowed` on
`installer_sci` (`installer::0x10303c` to `installer::0x103112`,
`installer::0x103cdc`, `installer::0x103de0`), the baud divisors, mark
bit and device minor the two drivers share `sci.h`'s, but that
`installer_sci_transmitting_set` also sets the output latch's bit 13
to the transmitting state when it changes (`installer::0x10307c`); output
compare 2's interrupt, `installer_sci_transmit_end_interrupt`
(`installer::0x1030e0`, vector 85), and `installer_sci_interrupt` are
assembly, as the primary's are.  The latch's writers are
`installer/installer_leds.c`: `installer_latch_bits_set`
(`installer::0x100fbe`), the primary's `latch_bits_set` without
its test mode, and `installer_latch_bits_write` (`installer::0x100fe4`),
which moves bits 6 and 7 alone and with which the root task clears bit
6 (`installer::0x100d90`), where the 58503A's resets a DUART output bit
(`installer_output_bits_set`).  `installer_console_write_polled`, which
writes through `installer_sci_putc_polled` here and DUART channel B's
in the others, the same instructions, left `common/` for each image's
own C (`rewrite.md`, "Shared C", rule 6): `common/` holds 950
functions.  The other three images' exports, made again, are the same,
byte for byte.

Then the SCPI handlers left new or changed below 0.70, written by hand
from this image's code.  `:DIAGnostic:LOG:WRAP` and its query, through
its descriptor, a hand row (`scpi_param_DIAGnostic_LOG_WRAP`,
`0x48aea`); `:DIAGnostic:REFerence:EXTernal:QUEStionable:HYSTeresis`
and its query, through theirs (`0x48aa2`), where the 58503A's are
undefined headers; `:DIAGnostic:ROSCillator:EFControl:ASLOPe`, `:BSLOPe`
and `:DADC` and their queries, through theirs (`0x48374`, `0x483b0`,
`0x48338`, each with `efc_calibration_done` for its done hook); the
`:DIAGnostic:ROSCillator:PTESt` commands, `:MODE`, `:TYPE` (MEAS or PRED,
the uncertainty the test takes, `0x3f078`), `:COUNt`, `:PTHR` and
`:TTHR` and their queries, and `:STATe?`, its choices ARM, FAIL, OFF,
PASS and RUN for `ptest_state`'s armed, failed, off, passed and running,
OFF past failed (`0x3f232`); `:DIAGnostic:SYSTem:PDEBug`;
`:DIAGnostic:TEMPerature?`, an undefined header;
`:DIAGnostic:CALibration:ROSCillator`, which requests self-test 15
(`0x3f5f4`), past `selftest_table`'s, which `gps_diag_sequence` runs by
stepping `efc_calibration_measure`, now `SELFTEST_TEST_15`, which both
name; `:DIAGnostic:INPut:DATA?`, the word
`0x34154` returns (`0x3f83a`); `:DIAGnostic:GPSystem:ACURrent:STATe?`,
NORM for `hmon_check_antenna_current`'s 0 and MAX for its 1, its fault,
and MIN and ERR for 0xff and the rest, which it never returns
(`0x3eb46`); and `:DIAGnostic:ADC?`, `:DIAGnostic:LOG:READ:ALL?` and
`:DIAGnostic:TEST:FLASh?`, which print to the session asking, DUART
channel B's for source 0, else the console (`0x3eacc`, `0x3e93c`,
`0x3f5a2`), where the 58503A's `:LOG:READ:ALL?` prints to the console
alone.  The ALARm port's `:FDUPlex`, `:RECeive:PACE` and `:PRESet` take
either port, DUART channel B's or the SCI's, where the 58503A's take
channel B's alone: the SCI's echo is a hand row
(`scpi_param_SYSTem_COMMunicate_SER2_FDUPlex`, `0x47f9a`), and so is its
preset's action (`scpi_action_SER2_PRESet`, `0x49f12`,
`sci_settings_preset`); channel B's preset is `0x49f0c`,
`scpi_action_SER1_PRESet`, whose action is `duartb_settings_preset`
(`0x49f0e`), the name the seeding carries from the 58503A.  `:SYSTem:LANGuage?` answers "PRIMARY" to the SCI's
session and "SECONDARY" to channel B's (`0x44a0c`).  `:KENneth:MEASured?`
gives `kenneth_measured_get`'s uncertainty and resolution, or -230 Data
corrupt or stale (`0x43e38`), in this image's `scpi_kenneth.c`.
`:SOURce:PTIMe:TCODe?` takes a format, F1, F2, FL1 or FL2 for T1, T2,
FL1 or FL2, T2 for any past FL2, or none for the saved one (`0x41ef6`,
its jump table at `0x41f20`), where the 58503A's takes none.  And
`0x516da`, a bare rts which `diag_set_mux`, the pForth word `set_mux`,
calls with its argument (`0x2c69c`), is now `mux_set`.  The generated
cases reach neither port's other path nor a session's, nor the test's
states, the antenna's fault or a byte past 0x7f, so that a port's
descriptor or action swapped, a session's printer, a state's choice and
a sign extension each agreed planted; given cases
(`SCPI_EITHER_PORT_CASES_Z3815A`) take each port and past them, each
session's port object, each test state and one past, the antenna
current normal and past its most, a measured uncertainty and none, and
a byte of 0xff, and each planted bug fails.

Then the monitors' routines the output handlers call, `0x34036` to
`0x3414c`, and the queries beside them, written by hand in `monitors.c`,
`scpi_output.c` and `scpi_alarm.c`, each named by the commands and
keywords that reach it.  `output_active_disable` and
`output_active_enable`, `:OUTPut:ACTive:DISable`'s and `:ENABle`'s,
set one of `output_active_disabled` and `output_active_enabled` and
clear the other (`0x34036`, `0x34046`), the switch word's bit 8 calling
the first too; `output_active_request`, `:OUTPut:ACTive`'s, takes the
request only while the output's controller's state,
`output_control_state` (`0x10218a`), is 2 or 3, for two seconds of
uptime (`0x34056`); `output_inactive_request`, `:OUTPut:INACtive`'s and
the switchover check's, only while the switch word's bits 0 and 5 are
set and bit 7 clear, and `output_inactive_request_bit_11`, the holdover
stages', the same with bit 11 for bit 5 (`0x34088`, `0x340ae`);
`output_diagnostic_set`, `:DIAGnostic:OUTPut`'s, sets one of two flags
the controller reads and clears (`0x340d4`).  `output_state_get`
(`0x340fa`) takes the output's state from `output_status`' bits, the
alarm's first, and `:OUTPut:STATe?` reports its states as ACTIVE,
STANDBY, BLOCK and ALARM and any other as UNLOCK (`0x3fe92`), the
choices of its response item, so that `output_state`'s members are
named by them and by the status screen's card lines, which agree;
`:OUTPut:INACtive?` (`0x3fe3c`) reports `output_inactive_cause`
(`0x1021a0`, `output_inactive_cause_get`'s) 1 to 4 and 6 as HARD, HOLD,
MANUAL, EXTERNAL and EXTRACTOR, by its jump table, and any other as
NONE, its response's choices `output_inactive_choice`, so that the
cause's values, `output_inactive_value`, are named by the keywords
they are reported by; what sets them is not established.
`alarm_hardware_get` and `alarm_operation_get` (`0x3413c`, `0x34144`)
give the words `:ALARm:HARDware?` and `:ALARm:OPERation?` report as
longs (`0x3fefe`, `0x3ff14`), and `:ALARm:EXTRactor?` gives 1 while
PORTE's bit 3 is low (`0x3fee0`).  States preset the controller's
state, the switch word's bits, the output's status and its cause
(`OUTPUT_REQUEST_STATES_Z3815A`, `OUTPUT_STATE_STATES_Z3815A`), whose
paths zeroed RAM misses.

The fifth link run began with a refactor: the switch word's bits are
one enum, `switch_word_bit` (`smartclock.h`), each named by its
position, in place of the constants `monitors.c`, `pllp.c` and
`records.c` each defined for the one bit it tests.  The export, made
again, adds the enum and is otherwise the same, byte for byte.

Then the output's controller, the rest of the monitors written by hand
in `monitors.c`, each named by what its code does and the debug texts
it logs.  `backp_task` (`0x34e1e`) resets the controller,
`output_control_reset`, then each tick decodes the switch word, steps the
controller, sets the output's status and updates the ES message's
errors.  `switch_word_decode` (`0x34676`) keeps each of the word's
bits masked in place in a byte of its own from `0x102176`, the high
byte's moved down, bits 4 to 8 and 11 cleared while 4 and 5 are both
set (`0x346a4`), bit 8 disabling the output's active request
(`0x3470e`), PORTE's bit 3 as `porte_extractor_bit` (`0x34686`) and the
DUART's input port's bits 2 to 5 low, the third only with the clock
valid (`0x347ae`), cells nothing else reads (`make record-access
IMAGE=z3815a-4010 RECORD='0x102176 20'`).  `output_control_step`
(`0x347e4`) steps `output_control_state` by its jump table (`0x34836`),
its values `output_control`, named by the texts it logs going to each:
warm-up (0, and 1, which shares its handler and nothing sets), standby
(2), active (3), unlocked (4, which the texts call standby leaving
active, "STBY from ACT", and unlocked leaving it, "ACT from UNLOCK"),
the hardware fault (5), blocked (6), its hold and release (7 and 9,
60 s past the block's start or on input 1 or an enable) and extracted
(8, while `porte_extractor_bit` is clear, from any state).  So
`output_active_request` takes an `:OUTPut:ACTive` in standby or active.
It sets `output_inactive_cause` leaving active: extracted, 6,
EXTRACTOR; a holdover past `:OUTPut:ACTive:HOLDover:DURation:THReshold`
with the switch word's bit 11 set and 7 clear, 2, HOLD, through
`output_inactive_request`; to warm-up ("WARMUP from ACT, clock off") or
blocked by the user, 3, MANUAL, blocked or to unlocked by another card,
the switch word's bit 8 set, 4, EXTERNAL; to unlocked for a time
deviation, the switch word's bit 0 clear, 5, which `:OUTPut:INACtive?`
reports as NONE (`quirks.md`), now `OUTPUT_INACTIVE_TIME_DEVIATION`; to
unlocked on an `:OUTPut:INACtive`, 3; and on `alarm_hardware_update`'s
fault in active, 1, HARD, to the hardware fault (`0x34a96`), which from
any other state it goes to without a cause (`0x34c20`).
`clock_deviation_alarm` (`0x1021ae`), which it sets leaving active or
standby with the switch word's bit 5 clear and for active, is the
status snapshot's `alarm_clock_deviation` and the ES message's error
bit 7, `clock_deviation_alarm_get` and `clock_deviation_alarm_clear`
(`0x34412`, `0x34422`).  `output_status_update` (`0x34c32`) composes
`output_status` and writes it to the output latch, bit by bit from the
controller's state, the switch word, the pp test's state, blinking its
bits once a second while it runs (`ptest_blink`), the stage, the GPS
reference and the alarms, and the DUART's OP2 while a GPS reference is
valid in normal, start-up or n3 lock pll (`0x34d5e`); in the pForth
console's s3 test mode, `s3_testmode`, it writes `s3_out_reg`'s word
in place of its own (`0x34e04`), and `s3_hw_fail` and `s3_gps_avail`
move OP5 and OP2 (`s3_test_mode_set` to `s3_gps_available_set`,
`0x33f02` to `0x33f5c`).  `alarm_hardware_update` and
`alarm_operation_update` (`0x341b8`, `0x3437e`) give `alarm_hardware`'s
and `alarm_operation`'s bits, `:ALARm:HARDware?`'s and
`:ALARm:OPERation?`'s words, each hardware fault logged once by its
name, "19.6608 MHz Fail" to "OCXO Communication Fail".
`switchover_check` (`0x3449a`), with the loop locked a day in normal or
start-up pll and its measured uncertainty past 2e-5, arms once the
switch word's bit 5 has been clear 300 s, and armed, the bit set again,
logs "switchover ACT unstable" and asks the output inactive; the
pForth word `pr_bad_act` prints its ticks (`0x34544`).
`standby_from_unlock` (`0x33f5e`) is the standby check `quirks.md`
describes; the unlock timer's three (`0x34432` to `0x3445c`) log
"UNLOCK greater than 5 minutes" in standby with the switch word's bit 1
clear; `input_data_get` (`0x34154`), `:DIAGnostic:INPut:DATA?`'s word,
gathers the switch word's bits 7, 6, 5, 4, 11, 8 and 10, so that its
bit 4, which holds n3 lock pll's EFC at an end, is the word's bit 11;
and `ocxo_warm` (`0x33c3a`) is the puck's warmth with the switch word's
bit 12, else the oscillator current monitor's third sample past 0.9.  States
preset the controller's state and every cell it tests, the status's
inputs, the alarms' conditions, the switchover's and the standby
check's ticks and means, and hook the larger routines each asks; the
harness reads the switch word as a word a case (`harness.SWITCH_WORD`,
clear, all set, bits 4 and 5 alone and three mixes), where it read
zero, and the C that reads it agrees with it so; a bug planted on each
path they reach fails.  Two paths no case reached then, so that a bug
planted on them agreed: the status system's conditions, the alarms'
updates' and the screen's, which their States hooked through
`status_ready_condition`, a static helper of the C's the image has no
copy of, so that the hook was dropped unseen and each condition read
the status model's 0; and PORTE's and PORTF0's bits, which read 0, so
that `porte_extractor_bit`'s mask was unchecked and
`hmon_check_antenna_current` found the antenna faulted, PORTF0's bit 1
clear, in every case, its bounds and the switch word's bit 13
unchecked.  The function check's coverage pass (below, "The function
check's gaps") closed both: the States hook `status_hardware_condition`,
which the image calls, and the harness models ports E and F.
Then the latch, channel B's asynchronous sends and the ES message,
written by hand in `leds.c`, `duartb.c` and `timecode.c`.  The latch
here is a word, `output_latch`, shadowed in `selftest.latch`:
`latch_bits_set` (`0x236b4`) and `latch_bits_write`
(`0x236f6`, which nothing calls) set and clear its bits as the 58503A's
`latch_bits_set` and `latch_bits_write` do a byte's,
`latch_lamps_write` (`0x23730`), which `lamp_test` and
`lamps_write` call, replaces its low byte where the 58503A's
replaces three lamps (`0x23736` to `0x2374a`), and
`latch_rewrite` (`0x23770`) writes it again, each writing
`diag_tmode_data` in its place while `diag_tmode_state` is set;
`lamps_write` (`0x36c1a`) and `lamps_clear` (`0x36bfe`), which
clears `lamp_bits` and `lamp_blink`, are called by nothing.  Channel
B's asynchronous sends are allowed by `drtb_async_allow` (`0x2e680`,
`es_start`'s), forbidden by `drtb_async_forbid` (`0x2e666`, `es_end`'s),
which turns its TxRDY interrupt on again so that `drtb_puts` goes on,
and follow `tcode_continuous` through `drtb_async_allowed_update`
(`0x2e644`), as `sci_async_allowed_update` does the SCI's, which
`tcode_continuous_done` (`0x244d0`), the done hook of
`:SOURce:PTIMe:TCODe:CONTinuous`'s descriptor (`0x48942`), calls;
`drtb_sending` (`0x2e68a`) tests `duartb.transmit_count`.  The ES
message's `es_checksum` (`0x23dde`), `es_time_digits` (`0x23e5c`), whose
offset's digits are signed, `es_period_set` (`0x24662`) and `es_end`
(`0x2466c`) are written as their rows say; `es_status` (`0x23fb2`) and
`es_error_update` (`0x23f3a`) build their bytes, typed `es_status_bit`
and `es_error_bit`, each bit named by what sets it, its meaning to the
receiving unit not established: `es_status`' bit 0 while the time is
not valid or there is no GPS-UTC offset, 1 or 2 for a leap second
pending on the date, its minute longer than 60 seconds or not, 3 and 5
for the output standby and active, 4 in holdover or its recovery, 6
for GPS time and 7 while channel B sends; `es_error`'s bit 0 for the
switch word's bit 10 (`switch_word_bit_10`, `0x102180`), 1 and 6 for the
output's alarm and blocked, 3 for the antenna current's fault, 4 for
the `:STATus:OPERation:HARDware` condition's bit 6, the EFC near its
limit, 5 for `holdover_duration_exceeded` and 7 for
`clock_deviation_alarm`.  The generated cases reach neither the test mode, a leap second
on the date nor holdover, nor the hardware condition's bit, so that a
bug planted on each agreed; given cases and states
(`ES_STATUS_CASES_Z3815A`, `ES_ERROR_STATES_Z3815A`,
`LATCH_STATES_Z3815A`) take each, and each planted bug fails.

Then the pForth console's diagnostic words left, written by hand in
`console.c` in their table's order.  `efc_comp_debug` and `efc_comp` set
`efc_compensation_debug` and `efc_compensation` (`0x2c742`,
`0x2ba7c`), `puck` runs `puck_report` (`0x2c74e`), and `efc_wr` sets the
EFC through `efc_set`, its readback's correction and all, from the
value as it is (`0x2be50`), where the 58503A's takes a 16-bit DAC
value and sets `pll.efc` 16 times it; `set_mux` calls `mux_set`
(`0x2c696`), `n3_phase` sets `n3_lock.phase`, negated for a nonzero
second argument, and prints it (`0x2c6a6`), and `n3_duart_res` prints
`selftest.uart` (`0x2c67c`).  `pr_pll` (`0x2c198`) names the stage and
the sub-states of powerup, holdover recovery and diag as the 58503A's
does, by its jump tables (`0x2c1d8`, `0x2c224`, `0x2c328`, `0x2c526`),
and n3 lock pll's too (`0x2c3d6`), wait1 to exit2, nothing for its
state 11 or past exit2.  The generated cases reach only the stage 0,
so that a name planted wrong agreed; given cases
(`PR_PLL_CASES_Z3815A`) take each stage and sub-state and one past, and
each planted bug fails.

Then the SCI session's status model, the records' erased word, the EFC's
DAC and the installer's SCI write and parameter record, written by hand
in `status.c`, `records.c`, `dac.c`, `installer/installer_sci.c` and
`installer/installer_records.c`.  `root_task`'s second status model is
the SCI session's: `sci_status_init` (`0x43548`) has `status_create`
make it into `sci_status_object` (`0x103a38`) with two registers, the
Status Byte and the Standard Event register, the queue's 0x1e and
`sci_status_conditions` (`0x4390c`), the first 26 of `status_conditions`,
the same entries to `STATUS_POWER_ON`, keeps it as
`sci_scpi_status_model`, which `sci_scpi_status_report` reports to, and,
unless `status_create` fails, sets `sci_status_ready` and sets the top
register's port object to the SCI's, `port_object(1)`, and the Standard
Event register up from `sci_status_register_layouts` (`0x438e0`), laid
out as the first two of `status_register_layouts`, whose filter
pointers, NULL, it passes as they are (`0x435a4` to `0x435c4`);
`sci_status_happening` (`0x43528`) raises a condition there while it is
ready, without `status_happening`'s clearing of the others, and
`pllp_task` raises `STATUS_POWER_ON` with it.  `record_word_or_default`
(`0x450d2`) gives a record's word, or its second argument while the word
is erased, 0xffff, through which `calibration_block_read` reads
the 1PPS cable delay.  `efc_write` (`0x2fb82`) writes the EFC's DAC and
then pulses the DUART output port's OP0, set, clear and set
(`0x2fb9c` to `0x2fbb6`), where the 58503A's writes a strobe at
`0x306000`.  `installer_sci_puts` (`installer::0x1031ce`) is the
primary's `sci_puts` on `installer_sci` but that it returns 0 at once
for no length, and `installer_parameter_record_read`
(`installer::0x108372`), in this image's own
`installer/installer_records.c`, reads the SCI's settings, the
installer's console's, from the parameter record's `+0x09` to `+0x0c`
where the 58503A's reads DUART channel B's, or copies
`installer_sci_settings_defaults` over them and returns 0, returning
its caller's D3 when the record is good, as the 58503A's does
(quirks.md).  States and given cases
(`SCI_STATUS_HAPPENING_STATES_Z3815A`, `record_word_or_default`'s) take
the SCI's model ready, a condition's byte past 0x7f and an erased word,
which the generated cases miss, and a bug planted on each fails.  The
installer's parameter record good no case reached then, the EEPROM
erased in every case; the coverage pass's record cases reach it
(below).  `status_create` succeeds in every case of `status_init` and
`sci_status_init`, the kernel model allocating each segment, so that
the path past it runs: a wrong port planted in either fails.

Then the pForth console's s3 words, `diag_s3_out_reg`,
`diag_s3_testmode`, `diag_s3_hw_fail` and `diag_s3_gps_avail`
(`0x2ba86` to `0x2bab6`), which pass their argument to the monitors'
s3 routines (above).  With them, the function check's presets of
`standby_from_unlock_ready` (`0x1021b3`), the `efc_history_update` and
`kenneth_predicted_get` cases', which named it by the export's name
before the output controller's wave, `DAT_001021b3`: a preset whose
target the image's C lacks was dropped unseen, so that those cases ran
with the cell clear until they named it again; such a preset now fails
the function (below).
Then the C library's three the other images lack, and the event log's
ring.  `strtol` (`0x6eeec`) is the installer's `installer_strtol`, the
same instructions (`installer::0x10932a`) on the primary's `ctype_table`
and `errno` (`0x6ef00`, `0x6f078`), so that the two now share one body,
`common/libc.h`'s `libc_strtol`, on a table and an errno, as `doprnt`'s
copies do; and `strtoul` (`0x6f0a6`) its
unsigned twin, which takes its "0x" through `toupper` (`0x6f192`), stops
at an overflow, a digit that leaves the value less than it was
(`0x6f1c8`), and gives ULONG_MAX with ERANGE for a value past LONG_MAX
after a minus sign (`0x6f216`); the NMEA decoder's `nmea_decimal_parse`
calls the first, `nmea_decode_ssd_ignored` and `nmea_frame_checksum_good`
the second (`0x5c5a2`, `0x5cda4`, `0x5d610`), in this image's
`stdlib.c`; `strstr` (`0x6eec0`) in its `string.c`.  `exp` (`0x709ac`),
in its `math.c`, is Cody and Waite's: x less n ln 2, ln 2 in two parts
(`0x70cc4`, `0x70ccc`), then 0.5 + gP/(Q - gP) scaled by 2^(n + 1) in
its exponent field (`0x70c10` to `0x70c30`), 1 below 2^-54, raising for
a NaN, past 709.78 and below -744.44 and for a result its field cannot
hold; its raise code's routine is 0xce, `exp`'s index, 14, with bit 6
set, which the report's index masks (`LIBC_RAISE_EXP`).  The event log's
`log_init` (`0x45b72`) takes `log_lap` from page 0's first entry
(`log_first_lap`, `0x461f8`), then stops at the first page with a free
entry, a bad checksum, or an entry of the lap before
(`log_page_previous_lap_entry`, `0x461ce`), the oldest, the log then
full; with none, every entry of one lap, the log is full, the newest its
last and the lap flipped (`0x45c5e` to `0x45c86`).  `log_append`
(`0x46260`) goes on full only while `:DIAGnostic:LOG:WRAP` is set,
re-reads its page from the EEPROM first, moves the oldest on over a
used entry, flips the lap past the last page, and stops the count at
222.  Given cases (`STRTOL_CASES_Z3815A`, `STRSTR_CASES_Z3815A`,
`EXP_ARGUMENTS_Z3815A`) and states (`LOG_APPEND_STATES_Z3815A`,
`LOG_INIT_STATES_Z3815A`, which hook `log_page_read` and the lock,
which the generated cases never get past) take the paths the generated
cases miss; a bug planted on each fails.

Then five that `modules.tsv` gave no module, each now its callers'.
`0x8f2`, which the boot code's reset calls (`0x8ae`), is
`boot_unpack_installer`, the 58503A's (`0xaa8`) on this image's
`installer_records`, 43243 bytes at `0x8000` (`0x8fa`, `0x914`), in its
`boot.c`.  `gps_leap_ack` (`0x5077c`), `pllp_task`'s step past the
hold-off's acknowledgement (`0x51368`), takes an asked-for
acknowledgement at once, the GPS-UTC offset from tps' field 8
(`0x50794`), now `utc_offset`, which the Instrument State Settings
print as UTC OFFS, where the 58503A's steps the Oncore's `@@Aw`
exchange (`0x4703a`); `pll.leap_ack_state`'s other states this image
never stores.  `gps_alternate_status` (`0x570e6`), which `gpsm_task`
and `status_snapshot` hand the receiver status update for the external
reference (`0x583ac`, `0x55e64`), is `return_one`'s 1, where the other
images' `gps_status_alternate` gives 0.  `gps_script_lookup`
(`0x57b2a`), `gpsm_task`'s for a class 1 request (`0x580a4`), takes
`GPS_SCRIPT_INIT_DEFAULTS` (`0x6b`) to `GPS_SCRIPT_LONGITUDE_SET`
(`0x80`) by its jump table (`0x57b48`) to their scripts, hand rows
`gps_script_6b` to `gps_script_80`, `0x5e82c` to `0x5e968`, and the
six codes without one and any other to `gps_script_none` (`0x5e3c8`),
the first also calling `gps_init`, as the 58503A's does.
`oncore_hold_heights_match` (`0x5b7d8`), which nothing calls, is the
test of an `@@As` height the 58503A's `gps_response_match` makes in
line: -100000 to 1800000 cm and within 2 cm of the answer.

Then the receiver's status and the reports' last.
`gps_receiver_status_update` (`0x56cd4`), in this image's
`gps_receiver.c`, qualifies both references, where the 58503A's takes
the alternate receiver's no further: the GPS's, receiver 0, as the
58503A's, but for a satellite for position only with tps' first field
set, tps' ninth field's date (`gps.field_641`) in place of `field_571`,
its 1PPS dead by the hardware condition's bit 8 while the engine fixes
(`0x56de8`), and among its reasons `GPS_SYNC_READING_NAVIGATION` without
that date and `GPS_SYNC_INVALID` with no other (`0x56f72` to `0x56fa0`);
the external's, receiver 1 (`0x56dd4`), valid a second after its
alternate status, `gps_alternate_status`'s 1, questionable for its
hysteresis without it, else not tracking, its 1PPS dead as
`external_pps_dead`.  Only the GPS's logs its track and keeps
`gps_reference_last_state` (`0x102154`, a hand row).  D3 and D6, which
the decompiler reads as its caller left them, it sets for the GPS's
alone and reads only there (`0x56e3c`, `0x56f7c`, `0x56fa4`), so that
its C needs neither.  The tps commit's
`nmea_leap_second_due` (`0x5bec2`) gives whether the leap second tps
announces is this month's: the time two hours back before the leap's and
in its month, the month before for a leap on a 1st (`0x5bf4a` to
`0x5bf58`); its `nmea_position_message` (`0x5bd26`), the 58503A's
`oncore_position_message`, averages the position while a survey runs,
the longitude across the date line by a turn (`0x5bd84` to `0x5be3e`),
and the MSL height while `engine`'s bit 6 is set, else the GPS
height, which the MSL average copies, in `gps_nmea.c`.
`gps_print_instrument_state` (`0x53fca`) prints the Instrument State
Settings without the Oncore's settings: the status' time, date and
position, the hold, the ignored PRNs, the elevation mask, the time
scale, the leap second's adjustment, "+1" or "-1" pending, else tps'
sign with "0", " ?" past 2 (`0x541e8`), its date, the 1PPS offset, the
GPS-UTC offset and the cable delay.  Given cases
(`STATUS_UPDATE_CASES_Z3815A`, `LEAP_DUE_CASES_Z3815A`) and states
(`POSITION_MESSAGE_STATES_Z3815A`, `INSTRUMENT_STATE_STATES_Z3815A`)
take each receiver through every state and reason, each boundary of its
times, and the date line's sides; a bug planted on each path fails.

Then the two the loop's stages call.  `efc_for_frequency_change`
(`0x52eb0`), which coarse, fine and n3 lock pll set the EFC from, gives
the EFC that changes the frequency by its argument from `pll.efc`, by the
EFC calibration's slopes A and B, the frequency A e + B e^3 / 3: with B
zero, `pll.efc` + delta_f / A; else the real root of e^3 + (3A/B) e =
3(delta_f + A efc)/B + efc^3 by Cardano's formula, each cube root
exp(log(v) / 3), through `exp` (`0x52ec8`), of a negative the negated
root of its magnitude (`0x53114`, `0x5313c`), and `pll.efc` itself when
there is not one real root (`0x53032`); it debug-prints delta_f, the
first root and the sum, "e1" to "e4" by their signs, then the sum again
as "e1".  `return_one` (`0x5172c`), which the monitors and
`gps_alternate_status` call, returns 1.  Both in `pll_stages.c`.  Given
cases (`EFC_CHANGE_CASES_Z3815A`) take B zero of either sign and each
sign against A, so that each root's sign and D's both ways are reached;
a bug planted on each path fails.

With those, `make check-link IMAGE=z3815a-4010` passes, every function
of the export defined by hand-written C, assembly or another routine's
name, and the image moves from the firmware Makefile's
`UNFINISHED_IMAGES` to its `REPORTED_IMAGES` (PLAN.md): `make
check-link` and `make report-decompiled` without `IMAGE` run for it,
the function check after the link check, as for the other three, and
its figures are checked against both (`report_figures.py --link`).

### The function check's gaps

After the fifth link run, a pass over what the function check could
not see, for all four images, each gap's planted bug agreeing before
and failing after ([`rewrite.md`](../firmware/rewrite.md), "The verification"):

- **Inlined callees.**  At -O1 gcc puts a static function called once,
  and a callee smaller than its call, in its caller, where neither a
  States hook nor the call recording sees it, and a call a static
  helper makes was not its caller's.  gcc's copy is now compiled for
  the check with `-fno-inline-functions-called-once
  -fno-inline-small-functions` (`NOT_INLINED`), each call of the C's a
  call as each of the image's is, and a helper's calls are found back
  through its frames to the sidecar function that made them
  (`RebuiltCode.owner`).  A function declared inline stays in line: a
  binding's asm statement, whose clobbers `bridge_check.py` checks in
  line; `cpu.h`'s status register helpers, which run on the
  supervisor stack and are now `always_inline`; and the installer's
  `installer_scpi_diagnostic_word`, now `inline`, through which
  `:ERASe?`'s blank check reads each word of the flash, past the
  check's step limit as a call.  `hmon_check_antenna_current`'s
  average, which the image asks first and gcc's code, taking it to have
  no effect, only with the alarm on, is answered but not compared.  Turning the inlining
  off rather than recording an inlined body's effect keeps the two
  copies comparable: the same calls, only gcc's frames deeper, the
  stack's margin raised to 256 bytes for them (`STACK_MARGIN`).  Planted: `fine`'s
  "Error with measurement 1" for its 2, passed through
  `pll_stages_fine_retry`, here and in the Z3805A 3543B.
- **Dropped presets.**  A preset, hook, hook's leaves or record that
  names what the image's C lacks fails the function, listed as meant
  for another image's C or not (`MEANT_ELSEWHERE`, the 58503A's five);
  so does an image's own States or given cases for no function of its
  sidecar.  It found the alarms' updates' and the status's hook of
  `status_ready_condition`, a static helper, now
  `status_hardware_condition`'s, which the image calls.
- **Unreached paths.**  The harness models ports E and F, a discrete
  input pin's level a case and an output's latch (`harness.PORTS`);
  `hmon_check_antenna_current`'s States hook `adc_average` about its
  bounds with the alarm on and off; and each EEPROM record's reader
  runs on the record good and bad (`RECORD_READERS`), the installer's
  parameter record among them.  Planted: the hardware condition's bit
  8 for 9 (`alarm_operation_update`), PORTE's extractor mask 4,
  the switch word's bit 12 for 13 and PORTF0's antenna bit inverted and
  the upper bound inclusive (`hmon_check_antenna_current`), and a
  parameter record's field read for another, the installer's and the
  primary's, here and in the Z3805A 3543B.
- **Log order.**  The literals both copies pass a routine are passed
  first in the same order (`harness.calls_order`), and given cases
  (`ALARM_HARDWARE_CASES_Z3815A`) take `alarm_hardware_update` on DUART
  inputs that fail the PAL and the PP2S both, through a case's own
  devices (`DEVICES`).  Planted: the two texts' entries swapped.

### The skips

Then each function the check skipped given what the image's code reads
where the cases gave it another image's addresses or none, so that
none is skipped; none of the C was wrong.  Every one faulted the same
way in both copies, on a pointer the image's code follows:

- **The pllc requests.**  `pll_scpi_receive` received the harness's
  default message from `pllc_exchange` (`0x104382`), and
  `validate_num`, `validate_or_doaction`, `pll_scpi_do_action`,
  `finish_scpi_cmd` and `pll_scpi_command` found no request
  `get_setup_vars` had stored (`SET_UP_REQUESTS`, the Z3805A's alone),
  so that each called through a descriptor at zeroed RAM.  The profile
  now gives the exchange the 58503A's numeric request at this image's
  address, `NUMERIC_DESCRIPTOR_Z3815A` (`0x487b4`, which
  `nv_numeric_params` alone names, at `0x474d4`: one integer, 59 to
  61, `scpi_param_hook_nothing` its hooks, `load_long_unit_step` its
  step), and the set-up requests are it and `*TST?`'s action,
  `scpi_action_self_test` (`0x49ee8`), as the 58503A's are
  (`IMAGE_SET_UP_REQUESTS`).
- **The validators' steps.**  `clamp_to_limits` and the clamps' given
  step records named the Z3805A's `load_long` and `load_double`
  (`0x32e2e`, `0x322aa`), inside other code here, and the
  generated `scpi_step` was none.  The step parameter is now the
  descriptor's, and the records name this image's `load_double`,
  `load_long` and `load_long_unit_step` (`0x46970`, `0x475a4`,
  `0x4759c`; `VALIDATOR_CASES_Z3815A`).
- **The array records.**  `scpi_format_resolution_array_record`'s
  records named the Z3805A's eight zero bytes and release routine; they
  are now the zeros before `status_register_layouts` (`0x435d6`) and
  `scpi_input_source` (`0x3c84e`).
- **The sentence builder.**  `gps_request_build` was given no cases,
  the base's being Oncore messages, and the generated codes read
  descriptors past `gps_sentence_descriptors`' end.  It is given each
  code with a descriptor, the GT-74's `GPS_NMEA_MASK_ANGLE` to
  `GPS_NMEA_SELFTEST` and the Oncore requests
  `gps_request_translations` takes to one, set and queried, with time
  RAIM supported and not, which `gps_time_raim_supported` (`0x5c08e`)
  needs for rrs, `int,rrm` and zzz's rrq (`GPS_REQUEST_BUILD_CASES_Z3815A`).
  The cable delay's, `set,t` and `@@Az`'s, are set with delays from
  `:GPS:ADELay`'s range: `nmea_encode_cable_delay` formats `"%+07d"`
  into an 8-byte field, which a longer number overruns, the frame
  pointer saved above it with it.
- **The installer's register set-up.**
  `installer_status_register_setup` takes `status_register_setup`'s
  given cases, a status model whose registers point into the pointees,
  as every image's does (`rewrite.md`, "The
  verification").

A bug planted on each path the new cases and requests reach failed:
each validator's rounding to its step and the double's coarsening;
each array record kind's result; the action's index and reply, the
single value's validation and store, `pll_scpi_command`'s log reset and
the receiver's signal; the builder's refusal, `PFEC`, commas, encoder
index, query, query of none, tps's and rrm's rates and an Oncore
code's translation; and the installer's register filters, parent and
Status Byte port.  A record's release, whose `scpi_input_source`
changes nothing a given case compares, is left to the generated cases,
where it faults in both copies or in neither.  Which way a clamp
reports no case sees: its debug text is printed only with debug
output on, and its status report is the same either way.
