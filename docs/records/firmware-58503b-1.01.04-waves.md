# How the 58503B 1.01.04's C was written

The waves that wrote the 58503B 1.01.04's C, 2026-11-11 to 2026-11-13
([`PLAN.md`](../../PLAN.md), "The firmware in C"): what the C needed to
compile, what the function check found and how each was fixed, how the
C the image carries from the other images was copied and its own
written before it joined `common/`, and the join.
[`firmware/58503b-1.01.04.md`](../firmware/58503b-1.01.04.md) says what
holds now, how the copies were made among it (`58503b-1.01.04.md`, "The
link list"); **read** and **inferred** mark what they mark there.

Its names are as of 2026-12-13, when it moved here, and are not renamed
after.

## The export and the checks

The image shares `common/` since the join ("Joining `common/`", below).
Until then, as the Z3817A's did, its export took `headers=` in place
of the first `rewritten=`, which had it include common/'s headers and
bindings and none of its C; the join dropped each copy of what
`common/` defines.

The hand-written C began as the Z3817A's, copied: every file of its
`rewritten/` but `duartb.c`, whose one function, DUART channel B's
transmit interrupt, the 58503B does not have, each function in them
identical or relocated in the diff against the Z3817A, their comments'
addresses moved to the 58503B's through the diff's matches; and its
bindings.  `pps.c`'s `pps_interrupt` is the image's own: each 1PPS
the 58503B ticks the clock, sends the time code while the SCI is
released for it (`timecode_pps_send`, `0x23dea`), signals the front
panel's task as the 58503A does (`front_panel_signal_pps`) and pulses
the FPGA's seconds phase bit on an odd GPS second as the Z3815A does
(`pps_sync_pulse`, `0x4af88`), where the Z3817A calls `timecode_update`
alone (**read**, `0x22f38`).

The flash test is the Z3815A 4010's (`flash_test`,
`flash_test_erase`, `flash_test_program`, relocated in the diff against
the Z3815A, at `0x3b944`, `0x3b8a6` and `0x3b8ee`), and its C is copied from the
Z3815A's `scpi_diagnostic.c` (`rewritten/58503b-1.01.04/scpi_diagnostic.c`),
with a hand row for the RAM copy of the flash's block eraser it calls,
`flash_ram_erase_block` (`0x1045a0`, called at `0x3b8ba`).  The NV and
log routines are not copied: those the other images write by hand
are changed in every diff against them (`nv_slot_erase`,
`log_event`) or are identical but call one that does
(`clear_nv`), and the 58503B's `log_erase` matches the Z3817A's, which
writes none.  The operating system's reports are the Z3817A's copies
of the 58503A's already (`os.c`).

`qspi_start` and `qspi_send` are
`common/qspi.c`'s, copied (`rewritten/58503b-1.01.04/qspi.c`), each
relocated in the diffs against the 58503A and the Z3817A: the
decompiler's `qspi_send` drops the interrupt mask and the status
register's restore, and its `qspi_start` reads the running flag once.

## The function check

The image was unfinished (the firmware Makefile's `UNFINISHED_IMAGES`)
until its link check passed ("Joining `common/`"), its function check
running with no link check, any failures and all.

**What the fourth wave fixed**, grouped by cause:

- The SCI's driver and session (`58503b-1.01.04.md`, "The SCI and the ACIA"), the Z3817A's
  code, relocated in the diff against it, written by hand from the
  Z3817A's later C on this image's `sci_driver` (`sci.c`, `sci.h`,
  `status.c`): the polled writes, which set the status register, the
  line reader, sci.h's `duart_gets`, the locked write, and
  `sci_reconfigure`, this image's own, which raises the interrupt mask
  around its last writes (`0x2e740`) and returns no error in D7;
  `sci.h` holds the serial constants the drivers take from
  `common/duart.h` in the other images, the export leaving that header
  out.  The SCI session's set-up and task agree through
  `sci_scpi_error_reports`, the error query (`scpi_query_failed`)
  through `common/`'s `error_message_lookup`, whose decompiler's
  reading compared each entry's code, a signed word, with the code's
  low word unsigned.  The installer's SCI driver and error lookup are
  the Z3815A's (`installer/installer_sci.c`,
  `installer/installer_status.c`), the installers one byte for byte.
  `sci_putc` and `installer_sci_putc` are known differences, as the
  Z3815A's are: `sci_puts` leaves `sci.transmit_next` pointing into
  `sci_putc`'s frame (`0x2dcf8`), whose argument slots differ, a char's
  2 bytes against gcc's 4 (`function_check.py`'s `IMAGE_KNOWN`).
- The GPS task, whose Oncore code is the Z3816A's.  Hand rows name the
  decoders by their message table entries (`oncore_messages`,
  `0x58ae0`, and its lookup `oncore_message_entry_at`, `0x584aa`):
  `@@Gj`'s, which the seeding named `oncore_traim_message`, is
  `oncore_leap_second_message` (`0x5820a`), `@@Bn`'s and `@@En`'s take
  the names (`0x57f5e`, `0x57fee`), and `@@Ap`'s, which the second base
  would have carried as `oncore_traim_message`, is
  `oncore_user_datum_message` (`0x5807e`), as the Z3816A's later rows
  name them; and `@@Ca`'s and `@@Fa`'s decoder and the conversions it
  makes, `oncore_selftest_message` (`0x57140`), `oncore_selftest_generic`
  (`0x5709c`), whose result is a word, and `gps_antenna_sense_set`
  (`0x5706c`).  `gps_request_build` (`gps_requests.c`) and
  `gps_response_decode` (`gps_oncore.c`, `0x5866a`) are the Z3816A's
  C, each relocated here, which passes the table's encoders, filters and
  decoders their arguments in the slots they read; `gps_request_build`
  is given a case for each of the table's 64 messages
  (`function_check.py`'s `GPS_MESSAGES_58503B`), and
  `gps_response_decode` counts an unknown ID in `gps_counts`'
  "? Resp", where this image keeps it (`58503b-1.01.04.md`, "Types").  Hand rows type the
  frames the decompiler split: `gps_init_sequence`'s four arguments to
  `gpsx_send` and `gps_selftest_run`'s reply from `plla_exchange`, a
  `gps_request_entry`, which overran gcc's frame
  (`selftest_gps_with_lamp` agrees through it); and give
  `gps_print_command` the Z3816A's prototype, on the command log, and
  `holdover` the Z3817A's stage prototype, its result a byte
  (`0x48de4`).
- The status snapshot.  `status_snapshot` is the Z3816A's on this
  image's record (`screen.c`), the same code: the image copies
  `interval_mean_flag` and the byte after it, and the GPS record's flags
  and the byte after them, as words (`0x50f42`, `0x51010`), where the
  decompiler read longs and kept their low words.  A hand row labels the
  screen's two snapshots, `status_screen_snapshots` (`0x101abc`), and
  types `format_dms`' seconds, the double `mas_to_dms` stores, which the
  decompiler split into two longs gcc does not keep together, as the
  Z3817A's hand row does.
- `lifetime_update`, whose clock event the decompiler copied from its
  template a byte at a time into locals gcc does not keep together, and
  `clock_set`, which calls it: the Z3817A's, the Z3815A's code
  (`records.c`), on `lifetime_event` (`0x102728`, `clk_do`'s return),
  which a hand row labels.
- `clamp_double_to_step_and_limits`, `common/`'s (`scpi_validators.c`),
  each relocated here.  Its step routine returns a double in D0:D1, as
  `load_double` does (`0x424fa`), where the decompiler's reading called
  it as returning nothing, so that gcc's copy divided by whatever D0 and
  D1 last held; the Z3817A's function check passes it the base's step
  routine's address, another routine's code there, so that the
  difference shows here, given this image's own `load_double`.
- The counter and `fine`.  Hand rows name the interpolator's
  calibration, `interpolator_calibration_state` (`0x102a20`), the
  58503A's, which the counter's states preset, its counter being the
  58503A's, relocated; and `fine`'s readings and sums (`fine_readings`,
  `0x102ac8`, 50 floats, and `fine_sum_i` to `fine_ti_max`, `0x102b90`
  to `0x102ba8`), the Z3817A's in its order, placed by `fine`'s
  references, so that its states preset them; its readings are no longer
  meant elsewhere (`function_check.py`'s `MEANT_ELSEWHERE`).
- `root_task`, whose idle loop the decompiler dropped: the 58503A's,
  relocated (`main.c`), with a hand row for the front panel's task it
  starts, `front_panel_task` (`0x4dad0`); and `spoo_run`, which it
  reaches through `scpi_task_start`, whose request the decompiler built
  in locals gcc does not keep together, `common/`'s (`spool.c`), as the
  Z3817A's.
- The process report: `os_report_processes` holds the address of "%s"
  in D5 (`0x26856`), which `os_report_process` prints as a task's
  stack share when the kernel finds no segment holding its supervisor
  stack (`0x2644c`, `0x2652c`), as the other images' do: `ps_word`,
  `os_process_report` and `:DIAGnostic:OS:PROCess?` are known
  differences (`function_check.py`'s `D5_SHARE_58503B`).
- `exception_name`, this image's own (`debug.c`), which names a vector
  past its table "unknown vector " and the offset in hexadecimal
  (`0x21bc6` to `0x21bf8`), where `common/`'s and the Z3817A's give
  "Oooh! That tickles.", in `exception_unknown_name` (`0x104433`)
  through `unsigned_to_digits` (`0x237b6`), which hand rows name; the
  decompiler took its table for a string before it.
- The log's erase (`log.c`), the Z3817A's code in the Z3816A's C's
  shape, which logs "Log cleared" by the text's address where the
  decompiler's reading passed a copy of the text.
- Frames the decompiler split, typed by hand rows: the date
  `get_date_time` stores as a long (`:PTIMe:TDATe:DEFault?`), as the
  Z3817A's, and the text `survey_progress_text` writes in
  `front_panel_status_text`'s frame, which overran gcc's.
- `0x4d1c8` and `0x68d56`, the Z3817A's `efc_calibration_fit_linear`
  and `double_divide_pointer`, the OCXO calibration's least-squares
  slope, which nothing calls, and the divide entered through A1, which
  it calls: hand rows name them, type the fit's four sums, doubles the
  decompiler split, and give the divide its register convention, and a
  binding of the image's own lets the C call it (`bindings/softfloat.h`).

**What the fifth wave fixed**, grouped by cause:

- The status screen (`screen.c`): `status_screen` is the Z3816A's C on
  this image's record, but for its own headings while nothing is
  tracked, "antenna sho" and "rted" for an over current
  (`antenna_sense`, `0x51700`), and its health table's entries, the
  58503A's 16 bytes, the bit a long (`0x5478e`), which
  `bit_is_set` takes (`0x50c80`, a hand row with the 58503A's
  prototype).  Hand rows give `format_satellite_cell` and
  `status_screen_time` the Z3816A's prototypes, and name `0x50050`
  `format_level`, the Z3816A's, which the seeding had named
  `sci_scpi_prompt` from the Z3817A's rows.  The screen's other
  routines the Z3816A writes by hand, each relocated here
  (`status_screen_position`, whose decompiler's reading overran its
  frame from the status screen's, `status_screen_tfom`,
  `status_screen_height`, `status_screen_sync`, `status_screen_time`,
  `format_dms` and the rest), are its C, copied, with the Z3815A's
  `status_screen_print` and the 58503A's health tests; `gps.h` holds
  the Z3816A's angle formatter they share.  `gps.field_5d5` and
  `field_5d6` are the Z3816A's `time_status` and
  `utc_offset_received`, which the screen's time line reads.
  `status_snapshot_record`'s satellite entries are the Z3816A's 10
  bytes (`58503b-1.01.04.md`, "Types").
- `hmon_task` (`monitors.c`): the 58503A's code but for the heartbeat,
  the latch's bit 3 through `board_leds_change` (`0x2379e`), and the
  GPS 1PPS's failure, reported after 12289 checks, not counted while
  `gps_pps_reference_lost` is set, and marked each pass by
  `gps_pps_dead_update` (`0x330dc`), hand rows; with
  `watchdog_report`, the 58503A's, relocated, whose decompiler's
  reading left supervisor mode on; and hand rows for the watchdog's
  counts, the GPS 1PPS monitor's flags, `lamps_compose` and the lamps'
  bytes, which the seeding left unplaced or unnamed.  The Z3816A's
  `hmon_channel_step`, relocated, passes the channel table's routines
  their channel in the slot they read, as its decompiler's reading did
  not; and `common/`'s `random_dither`, relocated, reads `dither_table`
  itself, where the decompiler's reading reaches its upper half by its
  offset from `powers_of_ten_float`, which gcc's copy lays elsewhere, so
  that the EFC writes differed (`arithmetic.c`).
- `log_event` (`log.c`): this image's own messages by their texts'
  addresses (`0x41b4c`), a holdover's with its reason and the position
  hold's as two entries; it is given a case for each code, as the
  58503A's and the Z3816A's are (`function_check.py`'s
  `LOG_EVENT_CASES`).

Nothing fails.

The records were laid first, as the Z3817A's were; the third wave
wrote by hand only what a record or a name could not mend (the QSPI's
start and send, the ADC's read, the health monitor's channel read and
its averages' report, `oncore_position_message`,
`efc_calibration_read`, `command_log_add`, `nv_slot_erase` and
`nv_restore`).

## The link list

`make check-link IMAGE=58503b-1.01.04` passes: the image links from
its hand-written C, `common/`'s and its own, and its assembly alone,
every function required (`rewrite.md`, "The link check").  It failed
while any function was the decompiler's reading, and `make report-link
IMAGE=58503b-1.01.04` listed those, the work left before the image's C
linked alone; it lists none now.  What follows is how the image's own
C was written before the join, when the image did not share `common/`.
The fifth wave took from the list what the `common/` join would not
cover:
not a function `common/` defines that is identical or relocated in the
58503B's diff against the Z3805A
([`diff/58503b-1.01.04-vs-z3805a-3543b.tsv`](../firmware/diff/58503b-1.01.04-vs-z3805a-3543b.tsv))
and in every image that shares `common/`, which the join gave it
whole.

Hand rows name five functions the copies need that the seeding left
unnamed (`front_panel_baud`, `front_panel_parity_letter`,
`oncore_filter_software_8_4`, `gps_month_changed`,
`status_screen_sync`), each by its base's.

A copy that does not compile here, where a base's names, constants or
records are not this image's, or that the function check finds
otherwise than the image, stayed the decompiler's reading, the work of
a later wave.  The sixth wave mended the first of them:

- The counter, the 58503A's (above, "The function check"): its
  configuration is the 58503A's `counter_configuration_fields`, `0x20`
  bytes, the interpolator's mode, state, offset and scale with it,
  where the seeded types gave the Z3817A's, which has no interpolator,
  so that `sync_request` stores its kind and count at `+0x12` and
  `+0x14` (`0x44a66`) and `counter_calibrate` the offset and scale at
  `+0x18` and `+0x1c` (`0x4568e`); `counter_arm`, `sync_request`,
  `counter_read` and `counter_calibrate` are the Z3816A's C, copied
  (`ti.c`).
- The model: `records.h` holds this image's, "58503B", which
  `idn_model_default` copies to the *IDN? model (`0x43178`) and
  :DIAGnostic:IDENtification:DEFault? answers with the tag's string
  (`0x3a496`), and `identification_record_read` is the Z3816A's code on
  it (`records.c`, `scpi_diagnostic.c`).
- The numeric descriptors of :DIAGnostic:ROSCillator:EFControl:DADC and
  :ASLOPe are at `0x43e84` and `0x43eb8`, where their setters and
  queries point (`0x3b302`, `0x3b242`), two bytes past where the
  second wave's hand rows put them; the Z3815A's handlers, copied, read
  them (`scpi_diagnostic.c`).
- Hand rows correct three of the seeding's pairings by the code
  (`selftest.c`, `scpi_engine.c`, `gps_oncore.c`).  `selftest_begin` is
  `0x284c8`, `selftest_execute`'s first call (`0x28510`), and
  `selftest_end` `0x284d0`, its call after the test's two runs
  (`0x28524`), as the 58503A's, the Z3805A's and the Z3815A's pair
  them, where the Z3817A's rows name the second `selftest_begin`.
  `scpi_input_source` is `0x38b6a`, which returns 1, as the Z3816A's
  names have it (`0x39480`); the second base's own seeding pairs the
  Z3816A's with `0x38b16`, `port_object`'s last two
  instructions, and `seed_names.py` carries no second-base row under a
  name a hand row places elsewhere.  Of the Oncore's send filters, each
  tests a bit of `gps.engine_high` (`gps_engine_high_bit`; `58503b-1.01.04.md`, "Types"):
  `oncore_filter_eight_channels` is `0x58306`, @@Fa's (entry 54), while
  @@Ea has come, bit 7, which @@Ea's decoder sets (`0x57c9a`), as the
  58503A's is @@Fa's while its @@Ea mark is set; the fifth wave's hand
  row had named it `oncore_filter_software_8_4` by its bytes, the
  58503A's, relocated, whose bit 7 means something else there.
  `0x582ac`, the second @@Fa entry's (61), bit 2, is
  `oncore_filter_ut_plus`, where the Z3815A's and the Z3816A's
  relocated copies are their `oncore_filter_software_8_4` and
  `oncore_filter_ut_plus`; and
  `0x5842c`, @@Am's (entry 12), bit 6, is
  `oncore_filter_ignored_satellites`, which the seeding had named
  `oncore_filter_eight_channels` from the Z3817A's rows.

The sixth wave then copied again what the fifth could not, each copy's
names made this image's where a base's are another's:

- A base's name for a routine or a record this image names otherwise
  is this image's in the copy, by the address the diff matches it to:
  the SCI session's line and its cursors (`scpi_input_line`,
  `sci_scpi_input_next`, `sci_scpi_input_end`), its error reports, echo
  count and status model, `status_ready`, `gps_pps_reference_lost`, the
  SCPI task's ID and body (`task_sci`, `sci_scpi_task`) and the prompt
  and request-for-service routines the SCI session's set-up calls
  (`scpi_prompt`, `status_update_rqs`, `0x38760`, `0x38766`); a call a
  base makes to a routine this image's code calls under another name
  is that name, as `port_session_init` calls `sci_scpi_session_init`.
- Hand rows place the RAM and ROM labels the copies need that the
  seeding left unplaced, each at the address the diffs against the
  bases that name it agree on, with the base's type (each note gives
  the base's match): the test mode's data byte (`diag_tmode_data`), the
  front panel's shift count and verbose flag, the GPS link's counters
  and flags (`gps_ack_wait_count`, `gps_ack_abandoned`,
  `gpsx_sent_count`, `plla_unexpected_count`, `gps_month_last`), the
  framer's state (`gps_receive_state`, whose type, the 58503A's
  `gps_framing_state`, the types now hold), the request step, the 1PPS
  monitors' counts, the kernel's name buffers, `holdover_steering`, the
  NV loader's counts, the descriptors of :DIAG:ROSC:EFC:MODE and
  :SYSTem:PRINt? and :PTESt:COUNt's value; and they name four functions
  the copies call, `efc_set` (`0x32cc6`), `duart_test` (`0x2d466`),
  `measured_uncertainty_compute` (`0x45b26`) and `fit_evaluate_latest`.
- `fit_evaluate_latest` is `0x46c1e`, which `fit_linear` and its kin
  call, the Z3816A's code (changed, the EFC history's arrays at this
  image's offsets): the seeding had named `0x46c1c`, the routine
  before it's last instruction, which the Z3817A's rts matches
  identical (`DROPPED_FUNCTIONS_58503B`), and the fifth wave had copied
  the rts.
- `fpga_bit_index` is this image's, read from `fpga_bit_table`
  (`0x45aaa`): after the shared five, the Z3815A's seconds phase flag
  in register 2, register 3's sync field and the 58503A's alarm flag,
  where the seeded types gave the Z3815A's start source field in
  register 2; the Z3816A's `fpga_set_bit` and `fpga_set_field`, copied,
  take the table so (`fpga.c`).
- A function a base writes by hand and its diff pairs changed at
  1.000, the same instructions at other addresses, is that C, copied,
  as a carried function's is: among them the port layer's routines,
  the self-tests' lamp routines, which set the latch's bit 4 where the
  Z3816A's light OP7, the aging fit's routines and the loop's
  `measured_uncertainty_update` and `ptest_check`.

A copy the function check finds otherwise stays the decompiler's
reading: the NV writers (`nv_save`, `nv_load_slot`,
`nv_clear_and_reset`), whose records here are not the Z3816A's,
`status_init` and `status_preset_done`, `holdover_recovery`, and the
copies that read DUART channel B's settings record, which this image
has as the SCI's (`sci_settings`), another layout.  Hand-written
besides are a first batch of functions changed against every base or
new: the *OPC handlers, :SYSTem:COMMunicate:ALARm:RECeive:BITS and
:SBITs, which this image refuses as undefined headers, :DIAG:ADC?,
:DIAG:ROSC:LTIMe:DATA?, :DIAG:TCODe:ASCii, `channels_reset`,
`clock_keeps_utc`, `sci_timecode_released`, `board_leds_change`,
`oncore_filter_six_channels`, `gps_channel_count_update`,
`front_panel_poll_key`, `tc_coefficient_product` and two bare `rts`.

A second batch, each from this image's code where it differs from every
base's:

- `status_report_from` reports to the SCI session's status model for
  the SCI's source and startup alone, a SCPI command's among the silent
  ones, which no port here gives (its jump table at `0x3be06`);
  `port_status_model` gives the SCI session's for ports 1 and 2
  (`0x3f158`); `port_object` the console's for the SCI's port
  (`status.c`, `scpi_port.c`).
- The time code's request is a byte, `tcode_format` (`0x104502`, a
  hand row), which `tcode_request` (`0x23da6`, a hand row, the other
  images' by its role, at 0.087 in the diffs) stores unless the SCI is
  released for a time code already, and `timecode_pps_send` hands
  `timecode_update` each 1PPS while it is (`timecode.c`).
- `selftest_request` keeps the request's source too, `selftest_source`
  (`0x1032fc`, a hand row), which `pllp_task` passes on (`0x4c6ac`);
  `leap_event_schedule` takes UTC or GPS time by `clock_keeps_utc`;
  `clear_gps_debug` clears the RAIM alarm's date too (`0x5392e`), with
  hand rows for `gps_last_command` and `gps_last_program_message`;
  `holdover_ti_reset` clears the largest TI reading alone (`0x486cc`).
  (`gps_restart`, written then as emptying the request ring at
  `0x52ef2`, was no function: the join found it `gps_link_reset`'s last
  two instructions, which nothing calls, and dropped the row.)
- The Oncore's send filters and decoders: `oncore_filter_traim`, and
  hand rows for the filters by the bit each tests,
  `oncore_filter_vp` (`0x582bc`, bit 1, a "B" receiver's), and
  `oncore_filter_software_8_4` and `oncore_filter_leap_status`
  (`0x5843c`, `0x58450`), the second @@Ar entry's and @@Gj's; `oncore_leap_second_message` and
  `oncore_user_datum_message` on their field tables, hand rows
  (`0x5a204`, `0x5a20a`).

The seventh wave wrote the rest by hand, so that what the link list
gave was what the `common/` join would cover, a batch to a cluster of
modules, each from this image's code where it differs from every
base's, or a base's C on records and labels this image lacked.

The devices and the start:

- The ACIA's driver, `acia.c`: `acia_send_message`, `acia_get_byte`,
  `acia_isr` and `acia_tx_interrupt` on its two registers, hand rows:
  `acia_status_control` (`0x200000`), the status when read and the
  control when written, and `acia_data` (`0x200002`); and the control
  register's shadow, `acia_control` (`0x103c98`), whose bit 5
  `acia_send_message` sets to start a message (`0x2d340`) and
  `acia_tx_interrupt` clears at its end (`0x2d514`).  `acia_isr` is
  passed the status the interrupt's entry read (`0x2d55c`), takes one
  byte, and gathers the status' bits 4 to 6 into the driver's `+0x07`
  (`0x2d48a`), which `acia_get_byte` reports as framing, overrun and
  parity errors ("ACIA receiver framing error", `0x2d5eb`) and clears;
  the driver's type is this image's own, `acia_driver`, the matches'
  `duarta_driver` but for that byte, which theirs keeps as the loopback
  test's flag.
- The routines left under DUART names act on the ACIA or on nothing:
  `duart_stop` (`0x2d582`) writes 3 to the ACIA's control register, as
  `acia_reset` (`0x2d594`, a hand row), `primary_reset`'s call
  (`0x249cc`), does; `duart_test` (`0x2d466`) and `duart_early_init`
  (`0x2d58c`, a hand row, `primary_reset`'s call where the other
  images' tests the DUART and sets channel B up) clear `selftest.uart`
  alone.  The 3 is the MC6850's master reset, **inferred**:
  `third_party/` holds no ACIA data sheet.
- `duartb_parity_restrict` and `duartb_eight_bits_restrict` are the
  Z3815A's C on `duartb_settings` (`0x1029aa`), the record their code
  addresses, parity at `+3` and eight bits at `+6` (`0x406ba`,
  `0x406b0`); nothing else in this image refers to it (`duartb.c`).
- The SCI's: `sci_puts` waits on signal `0x80` (`0x2dcea`), where the
  other images' `SIG_SOQ_SCI` is `0x200`, leaves the transmit interrupt
  off while the port is reconfigured and clears the count after;
  `sci_send_async` marks the block pending even while the port is
  reconfigured, starting the interrupt only when it is not, and tests no
  transmit-interrupt flag; `sci_release_for_timecode` and
  `sci_async_allowed_update` are the Z3815A's and the Z3816A's C; and
  `console_read` the Z3815A's (`sci.c`, `stdio.c`).
- The EFC: `0x2dba0` is `efc_write`, which `efc_write_dithered` (`0x32d28`) and the EFC's
  diagnostic write (`0x2b370`) call: the word through `qspi_write` to
  `QSPI_EFC`, then PORTE0's bit 7 pulsed low (`0x2dbb6`) and the byte at
  `cs7_window` (`0x302000`) read into the argument's slot (`0x2dbc8`).
  `efc_write_dithered` writes, while :DIAGnostic:ROSCillator:EFControl:
  MODE is not NORMal, the USER mode's EFC,
  `scpi_value_DIAGnostic_ROSCillator_EFControl_DATA` (`0x10288e`, a hand
  row, the descriptor's integer value), where the 58503A's writes
  `pll.efc` in any mode (`dac.c`).
- The QSPI: `qspi_queue_setup` is the 58503A's but for the EFC's case,
  mode 2 to write and 3 to read at a divider of 4, the Z3815A's, and its
  loads, which read the transmit buffer whatever it is (`qspi.c`).
- The FPGA: `fpga_program` and `fpga_verify_chip` are `common/`'s but
  that they drive one readback line, PORTF's bit 6, for either chip
  (`0x31d9e`, `0x3280e`), as the Z3817A's does (`fpga.c`).
- The counter: `counter_configuration_init` is the 58503A's with this
  image's calibration, `0x3fd9999a74a4b16a`; `interpolator_calibrate` the
  Z3816A's C (`ti.c`).
- The latch: the primary writes the byte at `output_latch`'s address,
  where the boot code writes it as a word (`0x5b4`); `latch_bits_set`,
  `latch_bits_write`, `latch_lamps_write` and `latch_rewrite` are the
  58503A's C so (`leds.c`), and `unsigned_to_digits` (`0x237b6`),
  `exception_name`'s, writes a value's digits in a base.
  `exception_unknown_name` is 41 bytes, to `hmon_tick_countdown`
  (`0x10445c`, a hand row), which the periodic interrupt counts down
  (`0x22126`) and `system_init` clears (`0x22dcc`).
- The start: `enter_installer` is `0x230c2`, `scpi_task_run`'s call for
  :SYSTem:LANGuage (`0x38dd8`), a correction to the seeding
  (`CORRECTIONS_58503B`): it deletes `fpnl`, calls
  `front_panel_poll_key` and blanks the display before trap #11, as the
  58503A's does but for that call, where image_diff paired the Z3817A's
  bare trap #11 with its last two instructions (`0x230ee`).
  `primary_start` is `common/`'s but that it calls `acia_init`
  (`0x2d268`) before the kernel starts.  `system_init` restores nothing
  from the preserved region: whatever the start, it calls
  `system_defaults_init` (`0x22d50`, a hand row), which starts the
  clock, forced on a cold start, copies `retained_block_defaults`
  (`0x407b4`, `0x1d` bytes) over `retained_block` (`0x1028b8`) and runs
  `gps_init`, `pll_init` and `monitors_reset`; the region decides only
  whether the start is warm, which marks it 2,
  `PRESERVED_REGION_WARM_STARTED` (`0x22e66`), where the other images
  set RESTORE again, and starts the clock afresh after the reset's cause
  is logged (`0x22ebe`).  It copies `0xbe` bytes of
  `sample_values_defaults` over `sample_values` (`0x1027f8`).
  `print_exception` is the Z3815A's but that its two lines without
  arguments go out through `console_write_polled`; `psos_config_init` copies
  `io_table_defaults` (`0x5c042`, a hand row) (`startup.c`, `main.c`,
  `debug.c`, `os.c`).
- The Oncore's @@Bj decoder, `oncore_leap_pending_message` (`0x56f28`),
  copies the byte into `gps.leap_second_reported` and on into
  `leap_second_pending`; the receiver ID's commit calls
  `gps_engine_vp_set` (`0x56f80`), `gps_engine_ut_plus_set`
  (`0x56f46`) and `gps_engine_unknown_set` (`0x56fb0`), each setting
  `gps.engine_high`'s and `engine_low`'s bits for the receiver's kind, the
  first two the Z3816A's routines, unnamed there (`gps_oncore.c`).
- The installer's: `installer_scpi_session_init` and
  `installer_console_port_read` are the Z3815A's C on two labels the
  58503A's hand rows had placed for it, `installer_scpi_last_input` and
  `installer_scpi_input_repeat` (`0x10ad80`, `0x10ad84`); its
  `installer_gpt_init` leaves port GP all inputs where the primary's
  makes some of it outputs (`startup.h`); and `common/`'s
  `installer_scpi_console_port`, `installer_scpi_message_done` and
  `installer_scpi_input_closed`.

The services, which are the health monitor, the log, the NV writers,
the leap second, the clock, the time code, the front panel, the
self-tests and the console's words:

- Carried or relocated against a base whose C was not yet copied, now
  the base's C on this image's names: the event log's ring
  (`log_page_free_entry`, `log_flush`, `log_init`, `log_append`,
  `log_read`, `log_first_satellite`, `log_ext_reference_valid`), the
  Z3817A's, its two dated formats by their addresses here (`0x41f9c`,
  `0x41fcf`); the NV writers (`nv_save`, `nv_load_slot`,
  `nv_clear_and_reset`), the Z3817A's, relocated, with this image's tag
  and revision, where the Z3816A's copies had failed; `uptime_elapsed`,
  the Z3817A's; `diag_words_define`, `diag_pll_rep` and `diag_efc_rep`,
  the Z3817A's, with a hand row for `diag_words` (`0x2c6ae`, 78 words
  and a null code); `lamp_test`, `selftest_uart`, `front_panel_demo` and
  `front_panel_startup`, the 58503A's, "HP 58503B" in the show and the
  warm-up's first line (`log.c`, `nv.c`, `clock.c`, `console.c`,
  `selftest.c`, `front_panel.c`).
- The 58503A's code where the clock's UTC test is `clock_keeps_utc`
  (`0x219bc`), which the 58503A makes of :DIAG:GPS:UTC itself:
  `leap_second_near`, `time_next_second` and `leap_event_create`
  (`leap.c`).
- The front panel's lines are the 58503A's but for the Serial Port
  key's, which reads the SCI's settings (`sci_settings`): eight data
  bits without parity and seven with, and one stop bit (`0x5b1b2`),
  where the 58503A's reads DUART channel B's; `front_panel_update` and
  `front_panel_status_text` are the 58503A's on it.
- `log_status` gives " (overwriting)" or " (full)" after the count, by
  :DIAGnostic:LOG:WRAP, when either log is full (`0x3a89c`), where the
  Z3817A's gives "Log status: Full" alone, and an error ends at "Error"
  (`0x3a854`), where the Z3817A's falls through to "Empty".
- The health monitor: `hmon_reset` calls `oven_warmup_reset` (`0x315c8`,
  a hand row, the Z3817A's at 0.667), which stores 600 in
  `oven_warmup_seconds` and clears two floats before it, none of which
  any instruction reads (hand rows `0x102548` to `0x102552`, with
  `outer_oven_checks`); `oven_warmed_up` (`0x313da`, a hand row) is the
  58503A's test, the oven's average below its `hmon_channels` entry's
  maximum, -2 (`0x313e8`), which `hmon_report_oven_warm` takes
  (`0x31946`), a report routine no `hmon_channels` entry names and
  nothing calls, the two each given cases with the monitor valid below,
  at and above the limit (`function_check.py`'s `oven_warm_cases`),
  since zeroed RAM's nominal, 4.0, lies above it.  `adc_average` gives
  the first sample while a monitor has one but is not yet valid
  (`0x31a7a`).
  `hmon_check_antenna_current` gives, for a "B" receiver
  (`GPS_ENGINE_VP`), 1 above 80 and 0xff below 5 by the
  antenna current's average, and for another @@Ea's antenna sense, 0xff
  under current and 1 over (`0x31aa6`); nothing calls it.
- The EFC: `efc_set` sets `pll.efc` alone (`0x32cc6`); `efc_clamp` and
  `hmon_check_efc` report nothing at a limit, or near the end of the
  range, before 600 s of uptime (`0x32d62`, `0x32e62`), the Z3817A's
  otherwise; `hmon_check_efc` reads
  `scpi_value_DIAGnostic_ROSCillator_EFControl_DATA` in a mode other
  than normal.
- The GPS 1PPS: `gps_pps_dead_update` marks it dead while
  `gps.pps_check_disabled`, or while the GPS record takes it for lost
  (`gps.engine_high`'s bit 3 clear and a sync state other than valid,
  clearing or assessing) and `gps_pps_reference_lost` is not yet set
  (`0x330dc`).  `gps_pps_check` is the Z3805A's but that it marks the
  pulse dead and lost once on the same test, restarting the counts; a
  skipped check clears PACNT; and a good short gate while the GPS
  reference is questionable brings it back at once and sets the gate to
  3 (`0x3327a`), which then never meets the long gate's 10 but passes
  it and ends unchecked; hand rows for `gps_pps_last_count` and
  `gps_pps_gate` (`0x1026eb`, `0x1026ec`).
- `pps_tick_wait` (`0x4a0dc`, a hand row) waits for the 1PPS tick's
  event, 0x200, or 10240 ticks, `interval_next_reading`'s wait for a
  dead 1PPS (`0x4a130`), which the other images make inline; the
  seeding's lead had named it the Z3815A's `backp_task` at 0.500.
- The self-tests: "DISP", the first check of `selftest_print_failure`'s
  table (`0x288e4`), is `0x28fa6`, `lamp_test_command` by a hand row,
  which flashes the latch's bit 4 and the heartbeat for 512 ticks
  (`selftest_lamps_flash`, `0x2876e`, a hand row) before the lamp test;
  image_diff matched the Z3817A's `lamp_test_command` relocated at
  `0x28fac`, its last three instructions, which the port drops
  (`DROPPED_FUNCTIONS_58503B`).  `selftest_print_failure` reads that
  table in place, logs each failure, "FAIL: %s, error code: %02XH" by
  its address (`0x289a1`) with the check's name, where the Z3817A's logs
  none, and ends at the null check.  `selftest_run` is the 58503A's
  tests by number, 0 to 13, each through `selftest_execute`, the
  counter's registers loaded again after all of them and after the
  QSPI's (`0x28d52`, `0x28de6`).  `selftest_gps` takes an eight-channel
  engine's result while `gps.engine_high`'s EIGHT_CHANNELS bit is set
  (`0x27e82`), where the 58503A's tests `gps.engine`'s bit 5.
- The time code: `timecode_update` builds the message in the block its
  caller passes, `tcode_format`, then `tcode_length` and the message
  (hand rows `0x104503`, the text at `0x104504`), T1, T2 with or without
  the test's prefix, an empty line for formats 3 to 5, and for 6
  (`TIMECODE_LENGTH_KEPT`) the length passed (its jump table, `0x23e8c`);
  then has `timecode_schedule` send it at the output compare 0x28f5
  counts after the 1PPS capture, every time, where the 58503A's builds
  `tcode_message` while `tcode_pending` and schedules the send only for
  a message.  `timecode_init` clears the length and the ES message's
  remnants (hand rows `es_length`, `es_enabled`), no pending flag.
- `acia_init` (`0x2d268`, a hand row) resets the ACIA, sets it to divide
  by 16 with eight bits, no parity and one stop bit, and enables its
  receive interrupt, keeping each in `acia_control`, waits 100000
  counts, empties the receiver and clears `acia` and `acia_ring`; it
  keeps every register (CPU_KEEPING_SCRATCH), and the function check
  skips it, as it polls the ACIA (`acia.c`).
- `diag_clr_satview` calls `satellite_view_clear` (`0x2b83a`).
  `uptime_interval_passed` (`0x51ab0`, a hand row), which nothing calls,
  is 1 when both marks lie more than a limit behind a time, or, the
  time before either, with the second set to it and the first to 0.

The SCPI handlers, the port layer, the status system and the EEPROM
records:

- The SCI is the one session, its port `SCPI_PORT_SCI` and its settings
  `sci_settings`, where the 58503A's handlers act for DUART channel B's:
  :SYSTem:COMMunicate? gives SERial1 for the SCI's source (`0x3ffc2`),
  :ALARm? 1 (`0x3ffec`), and :FDUPlex, :PACE?, :BAUD? and :PARity:TYPE
  and their queries are the 58503A's on `sci_settings` (`0x40016` to
  `0x403c8`), hand rows naming the :PARity:TYPE and :FDUPlex descriptors
  (`scpi_param_SYSTem_COMMunicate_SER1_RECeive_PARity_TYPE`, `0x43ab8`;
  `scpi_param_SYSTem_COMMunicate_FDUPlex`, `0x43ad4`).  :RECeive:BITS?
  takes its bits from the parity, eight with none and seven with any
  other, and no MIN or MAX (`0x4026a`, its jump table at `0x4028e`);
  :SBITs? gives one stop bit (`0x4042a`); :CONTrol:HPACe and its query
  are undefined headers for every port (`0x4009e`, `0x400be`).
  :LANGuage takes "PFORTH" and "INSTALL" from the SCI's source, where
  the 58503A's takes them from source 0 (`0x404b2`).
  :DIAGnostic:QUERy:RESPonse? copies the echo for a source other than 0,
  which `scpi_input_source` always gives, into `scpi_echo_response`
  (`0x103a36`, a hand row, after `scpi_alarm_text` as the 58503A's is),
  the 58503A's test turned round (`0x3aeac`).
- The port layer's `port_status_report` reports to the SCI session for
  port 1 (`0x389f2`) and `port_update_rqs` drives the alarm for it
  (`0x38b1a`), each the 58503A's on the SCI's port; the console port's
  `write_block` method, `scpi_console_write_block` (`0x388fa`, a hand
  row, the method table at `0x38970`'s `+0x1c`), sends the text counted
  through `sci_port_write_counted` (`scpi_port.c`).
- `status_init` and `status_preset_done` are the 58503A's: `status_init`
  keeps the model as the SCI session's, `sci_scpi_status_model`, and
  sets the port object up for `SCPI_PORT_SCI` (`0x3f228`);
  `status_preset_done`'s tables are the 58503A's (`0x3f59c` to
  `0x3f5c2`), its enables and filters set for source 2, which
  `port_status_model` takes to the SCI session's model (`0x48478`).  The
  bare rts `status_event_hook`, `output_state_program` and
  `pulse_program` are `common/`'s (`status.c`, `scpi_output.c`,
  `scpi_source_pulse.c`).
- :DIAGnostic:GPSystem:UTC and :SOURce:PTIMe:UTC hand `pllc` one
  descriptor, `scpi_param_DIAGnostic_GPSystem_UTC` (`0x43d40`, a hand
  row), a number past 3 or below 0 taken as 1 (`scpi_gps_utc_setting`,
  `scpi.h`; `0x3a43e`, `0x3e446`); :PTIMe:UTC then requests
  :SYSTem:PON's action (`0x3e494`).  :DIAGnostic:GPSystem:TIME? answers
  the date first, then the time and the fraction of a second
  `gps_time_local_get` gives through its second pointer (`0x3a3a2`),
  `gps_time_local_get` the Z3816A's prototype, three pointers (a hand
  row in place of the seeded one).
- New :DIAGnostic handlers: :ROSCillator:LTIMe:INIT and :MAX and their
  queries, each through its descriptor (`0x43f28`, `0x43f64`, hand
  rows), :INIT's setter first requesting `scpi_action_loop_time_init`
  (`0x45b20`, a hand row: `0x4aa72`, which copies `initial_loop_time`
  to `initial_loop_time_before` and calls the temporary hold's routine)
  and :MAX's the temporary hold (`0x3b122`, `0x3b1a0`); :ROSCillator:TCO and
  its query, two values by the path word
  (`scpi_param_DIAGnostic_ROSCillator_TCOefficient`, `0x43e48`, a hand
  row), the second, `tc_coefficient_second` (`0x10270e`, a hand row),
  kept in the calibration block's `+0x18`; :GPSystem:DCXO and its query,
  three longs staged and handed `pllc_request_d`
  (`scpi_param_DIAGnostic_GPSystem_DCXO`, `0x446cc`, a hand row) and
  `gps.dcxo_drift_reference`, `dcxo_setting` and `dcxo_hz_per_step`
  read back, each -241,
  Hardware missing, but for a "B" receiver (`GPS_ENGINE_VP`;
  `0x3aca8`, `0x3ad38`), the setter returning what `pllc_request_d`
  leaves in D0 (`0x3ad1e`); :ROSCillator:TYPE and its query, a type from
  0 to `oscillator_type_most` through
  `scpi_param_DIAGnostic_ROSCillator_TYPE` (`0x4467c`, a hand row), then
  :SYSTem:PON's action, else -222, Data out of range (`0x3b58c`,
  `0x3b610`); :TEST:FLASh?, the Z3815A's, its result printed to the
  console alone (`0x3b978`); :ROSCillator:CURRent?, channel
  `ADC_OSCILLATOR_CURRENT` (`0x3af4c`).
- The oscillator type: `oscillator_type_most` (`0x40c62`, a hand row)
  gives 1, the greatest; `oscillator_type_read` (`0x40c66`, a hand row)
  loads `oscillator_type` from the calibration block's `+0x1c`, 0 for a
  bad block or an erased byte, and 0 past the greatest;
  `efc_calibration_defaults` (`0x40b5e`) and `efc_calibration_limits`
  (`0x40c9e`, a hand row) take :ASLOPe's default and its limits,
  `efc_a_minimum` and `efc_a_maximum` (`0x1026ee`, `0x1026f2`, hand
  rows, the descriptor's minimum and maximum pointers, `0x43ebe`), from
  the type's entry of `efc_oscillators` (`0x40dfc`, a hand row,
  `efc_oscillator_entry`; `58503b-1.01.04.md`, "Types"), a negative type indexing before it
  as the image does, and :BSLOPe's limits, `efc_b_minimum` and
  `efc_b_maximum` (`0x1026f6`, `0x1026fa`), 0.  `calibration_block_read`
  (`0x40cf0`) is the Z3815A's in its shape with the second TC, read
  through `record_float_or_default` (`0x40c2e`, a hand row, the long
  `record_word_or_default`'s twin, erased while its bits `0xe8000000`
  are all set), the type and the limits; `save_calibration_block`
  (`0x40aa0`) saves the second TC and the type too, and the
  `calibration_block` type names its `+0x18` `tc_coefficient_second`.
- The parameter record keeps the SCI's settings: `save_parameter_record`
  writes them in both its DUART channel B fields and its SCI fields,
  channel B's others as no HP pacing, eight data bits and one stop bit
  (`0x40e5a`); `parameter_record_read` reads the SCI fields back, true
  when the checksum holds, where the 58503A's returns D3 as its caller
  left it (`0x40ef6`); `duartb_settings_preset` presets the SCI's
  (`0x40f92`) (`records.c`).
- :SOURce:PTIMe: :TCODe? sends T1 for F1 and T2 for any other choice,
  and passes `tcode_request` the source too, which it does not read
  (`0x3e0b6`); :TCODe:FORMat (`0x3e17a`), :TZONe? (`0x3e3de`) and
  :TDATe:DEFault?, the Z3815A's but that `clock_keeps_utc` gives the
  clock's timescale (`0x3dddc`), with hand rows for :TCODe:FORMat's
  descriptor (`0x44418`).
- :DOUGlas:STATe is the 58503A's, with a hand row for its request
  descriptor, `scpi_param_DOUGlas_STATe_request` (`0x43844`);
  :DOUGlas:DURation is the 58503A's but that a value past 2^31 is first
  made it, in the parameter, whatever the kind (`0x3ce5c` to `0x3ce76`).
- `ocxo_warm` (`0x31b0e`, a hand row) is 1, the OCXO always warm here,
  which `powerup` and `efc_calibration_measure` test (`0x4b1b8`,
  `0x4d3d4`); and `efc_calibration_fit_linear` (`0x4d1c8`), the Z3817A's
  code (relocated), is written by hand, its zero test on the spread's
  bits (`0x4d2b8`) (`scpi_output.c`).

The loop: its stages and reading, the pllc task's settings server, the
aging fit and the pllp task (`pll_stages.c`, `pll_reading.c`, `pllc.c`,
`pll_aging.c`, `pllp.c`), and the time code's schedule:

- The holdover stage's steering is this image's own, `holdover_steering`
  at `0x102a9e` (a hand row; the sixth wave's had put it at `0x102a90`,
  over `pll_scpi_validated` and `douglas_log_event`, with the other
  images' 28-byte type), ten bytes to `loop_steering`: the block's TI
  sum, then its mean, its readings and seconds at +4 and +5, and the
  largest reading at +6 (make record-access: `holdover` at `0x48a80` to
  `0x48a88`, `holdover_ti_add` at `0x486e0`), where the other images'
  `holdover_steering_state` keeps an aging limit and a least-squares
  slope's sums between; `types/smartclock.h` declares the image's own,
  and `loop_steering`, which the old type overlapped, now types.
  `holdover_ti_add` keeps the largest reading alone (`0x486d4`).
- A block of holdover's and the loops' steering is `pll.block_seconds`
  readings (`+0x6fc`, `field_6fc` before), 10, which `pll_init` sets
  (`0x4c75e`), where the other images take the constant; the loops
  integrate over it (`startup_pll`, `pll_normal`).
- `holdover` (`0x488ba`) works out, as it starts, the offset of the EFC
  less its current term and the aging fit's b y and c ln y from the
  fit's a (`pll.holdover_efc_offset`, `0x48a58`), which it then takes
  off a fifteenth a block (`pll.holdover_efc_step`), setting the EFC
  from the fit, the offset and the current term; a block's mean is
  its valid readings' over their count; its age and log term are floats.
  The Z3815A's predicts the EFC from the fit alone, its age in double,
  keeps an aging limit and scales the mean to the block.
- `holdover_recovery` (`0x48e90`) restarts the loop's time constant
  after a holdover longer than half `max_loop_time` (`0x49072`) or with
  the TI past 500 ns, at `initial_loop_time` (`0x1028cc`, a hand row,
  between `survey_position` and `max_loop_time`, which `startup_pll`,
  `pll_init` and `pllp_task` read too), where the bases wait a fixed
  250, 350 or 500 s and take 150.  `enter_holdover` (`0x48768`) logs a
  holdover only from a stage other than recovery, and
  `holdover_duration_count` (`0x48872`) takes the uptime since the start
  and sets PWMA high, the Z3815A's duration and the 58503A's report.
- The leap second's acknowledgment is asked for and tested through two
  routines of their own, which the bases have in line: `leap_ack_ask`
  (`0x4c31e`, a hand row) sets `pll.leap_ack_requested`, and
  `leap_ack_finished` (`0x4c328`, a hand row) is 1 with none asked for
  and `pll.leap_ack_done` set.
- Power-up (`powerup`, `0x4b102`) clears the hold causes of a reading as
  it starts (`0x4b168`), waits for GPS on the 1PPS selection mode too,
  goes from GPS to `fine` as the Z3815A's does, and, done, ends the TI
  limit's override (`0x4b416`); `first_satellite_logged` and
  `gps_reference_logged` are hand rows (`0x102bb0`, `0x102bb1`).  Its
  coarse step, `coarse` (`0x4a2fa`, a hand row, by its place), only
  syncs: a reading armed with a sync, then a plain one, and done.
- `fine` (`0x4a356`) is the 58503A's, but that its fit's bound is
  `pll.fine_limit` (`0x4a482`), it stops short once the slope passes 500
  ns over the readings so far, as the Z3815A's, and the frequency is the
  fit's slope, its "too far off" test overridden by the TI limit's
  override, the EFC moved by it through `efc_set`; the Z3815A's sets it
  by `efc_for_frequency_change` and checks the TI after a sync.
  `fine_sync_adjust` (`0x49f76`) is the 58503A's, steps of 100 ns up to
  300 ns, and drops the interval's mean for any step; `sync_perform`
  (`0x4a050`) syncs in power-up past 1 us too and drops the mean.
- `startup_pll` (`0x4915a`) and `pll_normal` (`0x498ee`) filter the
  block's mean itself, with no setpoint, ask for the leap second's
  acknowledgment only while `pll.field_6f9` is clear, give the loop no
  OCXO calibration gain each block, and take the current term from
  `tc_coefficient_product`.  `startup_pll` restarts settling at 150 s
  while settling and past it, at `initial_loop_time` while lengthening;
  `pll_normal` takes `max_loop_time` as the loop's time constant and a
  frequency tolerance of 1e-8.
- The reading (`interval_wait_reading`, `interval_next_reading`,
  `0x4a274`, `0x4a0f4`) is the 58503A's, `interval_reading_replaced` set
  while a dead 1PPS's tick is waited for, the wait a routine of its own
  (`pps_tick_wait`, `0x4a0dc`).
- `efc_for_frequency_change` (`0x4d76a`) is the Z3815A's without its
  debug prints.  `efc_calibration_measure` (`0x4d310`) takes a second
  argument, the source, which `pllp_task` passes from `selftest_source`
  (`0x4c6ac`), and reports a failed reading to it as an execution error
  (`0x4d43a`); a point takes three readings, the offset over 3; the fit
  (`efc_calibration_fit_linear`) goes on to the check (`0x4d59a`), so
  that nothing reaches the ADC's steps, whose readings nothing sets; the
  check bounds :ASLOPe by the oscillator type's `efc_oscillators` entry
  (`0x40dfc`), clears :BSLOPe and calls `efc_calibration_done` with
  `log_write`'s arguments still on the stack, its source the slope's
  high word.  The start clears the USER mode's EFC,
  `scpi_value_DIAGnostic_ROSCillator_EFControl_DATA` (`0x10288e`).  The
  calibration's steps, `efc_calibration_step`, are this image's.
- `timecode_schedule` (`0x24140`) sends the time code through
  `sci_send_async` while the SCI is released for it, where the other
  images send through `tcode_send` a message of some length;
  `tcode_length` (`0x104503`) is before `tcode_message` (`0x104504`),
  hand rows, where the others keep it after.
- The pllc task's request variables are the 58503A's, laid out alike
  from `pll_scpi_param` (`0x102a6e`): hand rows place
  `pll_scpi_gps_arguments` `0x10` before it (`0x102a5e`, which
  `pll_scpi_send_to_loop` loads, `0x47c9e`), `pll_scpi_index`,
  `pll_scpi_source`, `pll_scpi_setting`, `pll_scpi_values` and
  `pll_scpi_validated` at its +4, +5, `+0xa`, `+0xe` and `+0x1e`, as
  `get_setup_vars` stores them (`0x4812a` to `0x481c2`), and `task_scpi`
  (`0x10447a`), the waiting task for a request from SCPI (`0x48132`).
  `pll_scpi_needs_loop`, `finish_scpi_cmd`, `get_setup_vars` and
  `pll_scpi_command` are then the Z3815A's C, copied (`pllc.c`);
  `function_check.py` gives the 58503B its own numeric request
  (`NUMERIC_DESCRIPTOR_58503B`) and *TST?'s action
  (`scpi_action_self_test`, `0x45ae4`) for the functions that read the
  request, as the other images'.
- `pll_scpi_send_to_loop` is the 58503A's on this image's request codes:
  @@Ta's takes the three values as @@Aa's (`0x47d60`),
  `GPS_STEP_FIELD_5C0_SET`'s the first (`0x47d88`), and
  `GPS_SCRIPT_FIX_RESTART`'s none (`0x47d98`); the height's second
  argument and a held position's fourth are 0 (`0x47e20`, `0x47e40`),
  where the 58503A's are 1.
- :DIAGnostic:ROSCillator:LTIMe:INIT's value is `initial_loop_time`
  (`0x1028cc`, its descriptor at `0x43f28`), the time constant
  `pll_init` and `pllp_task` start from (`0x4c726`, `0x4cbfa`), and its
  setter's action keeps the value before the setting in
  `initial_loop_time_before` (`0x102bac`, `0x4aa72`).  Two new done hooks,
  hand rows: `initial_loop_time_done` (`0x4aa84`) raises `max_loop_time`
  to the new initial time and sets the loop's time constant to it unless
  above both it and the value before, then holds it to the maximum;
  `max_loop_time_done` (`0x4aaf6`, :LTIMe:MAX's) lowers the initial time
  to the maximum and holds the time constant between them.  Each then
  clears the temporary-mode hold cause.
- `efc_mode_done` sets the EFC: to :EFControl:DATA's value
  (`scpi_value_DIAGnostic_ROSCillator_EFControl_DATA`) while a mode is
  set, which also overrides the TI limit, else to the loop's (`0x4abd2`,
  `0x4abb8`); the 58503A's sets neither.
- `power_on_reset_boot` (`0x4ae5e`, a hand row) is the action after
  :SYSTem:PON's in its table (`0x45b02`), which no handler requests: as
  `power_on_reset`, it zeroes the preserved region, then `trap #10`,
  whose handler (`0x24a78`) shuts down, resets and enters the boot code
  through its vector table, where `power_on_reset`'s `trap #12` restarts
  the primary.
- `measured_uncertainty_compute` sums the time error over the entries
  and keeps the sum, where the Z3815A's keeps its greatest magnitude,
  and its debug line gives the first entry's learning time.
  `ptest_update` logs a running test's entry whose uncertainty is not
  valid as unavailable (`0x46160`), where the Z3815A's logs it as a
  valid one's.
- The aging fit: `efc_history_update` is the Z3815A's, each sample
  summed less the entry's first (`pll.efc_history.efc_first`) and the
  entry it replaces kept, but with no standby case, no sample count but
  the summed one, and a weight partial until 13500 s of uptime, five
  entries (`0x462d2`), where the Z3815A's waits 35100 s and the 58503A's
  10800 s.  `aging_fit` fits a line once the newest well weighted entry
  is past four days and more than two are (`0x466a8`), else the better
  of a line and a log curve, the log curve when its rms is under three
  quarters of the line's or fewer than 16 entries are well weighted
  (`0x4671e`), of more than five well weighted entries or more than ten
  of any weight, else a line through more than three well weighted or
  the newest entry as a constant; the Z3816A's tests a full history for
  its halves first and the Z3815A's thresholds are past what its history
  holds.  `fit_quality` is the Z3815A's but that it takes the EFC's gain
  as it stands, setting none from the OCXO calibration;
  `fit_three_point` is the Z3815A's.
- The pllp task: `efc_gain_set` keeps no aging bound, which this image's
  `efc_gain_values` has no place for; `pll_init` sets the EFC too, takes
  the time constant from `initial_loop_time` and the FPGA's
  configuration from `fpga_configurations.last`, and sets
  `pll.block_seconds` to 10.  `pll_stage_status` (`0x4b76a`, a hand row;
  the diffs pair it at 0.000) is the 58503A's, its `field_3e5` this
  image's `field_6f9`.  `pllp_task` is the 58503A's, its stage step
  inline, but that it clears `gps_month_last` and the time uncertainty
  test, takes the EFC's gain from :EFControl:ASLOPe (`0x4c91e`), logs a
  reboot when `system_init` has marked a warm start, the preserved
  region's restore word 2 (`PRESERVED_REGION_WARM_STARTED`, `0x22e66`,
  `0x4c934`), restarts whatever stage it finds at power-up and never
  sets `PLLP_REBOOTED`; a power-up that fails reports the stage again
  after the restart (`0x4cab2`), a normal loop whose mean time interval
  is past 500 ns goes back to start-up from the initial time constant
  (`0x4cbd2` to `0x4cc02`), and a completion from either setting sender,
  2 or 3, completes a request (`0x4cd1e`).  Hand rows place its counters
  and flags, each the 58503A's relocated: `pll_restart_requested`,
  `pll_lock`, `douglas_finish_requested`, `douglas_finish_nv_argument`,
  `restart_reference_seconds` and `_uptime`, `plla_received_count`,
  `plla_unknown_count` and `plla_failed_count`.

The GPS: the link, the Oncore's decoders, filters and encoders, the
requests, the task and the loop's GPS control (`gps_oncore.c`,
`gps_requests.c`, `gps_task.c`, `pll_gps_control.c`, `gps_nmea.c`), and
the receiver's monitors, the reports, the status screen's satellites and
the :SOURce:GPSystem handlers (`gps_receiver.c`, `gps_reports.c`,
`screen.c`, `scpi_source_gpsystem.c`):

- The senders and the monitors' results are the Z3816A 4001's:
  `request_kind_valid` takes 1, 2, 3, 5, 6 and 4 from its table at
  `0x546d8`, `gps_request_post` is called with 4, 5 and 6, and
  `request_ring_newest_replaceable` lets a request of 5 or 6 be replaced
  (`0x52a6a`), so that `gps_request_sender` names 4 the poll monitor's,
  `poll_monitor`'s, 5 the command monitor's and 6 the status monitor's,
  where the seeded types gave the Z3817A's 4 and 5; the log and the
  process monitor name sender 4 "GPSq" (`0x5384c`'s table).  Hand rows
  place `command_monitor_result`, `status_monitor_result` and
  `poll_monitor_result` at `0x101ab8` to `0x101aba`, which
  `gps_request_post`'s jump table marks pending (`0x52cd6` to `0x52cea`)
  and `gps_count_response`'s sets (`0x5288a` to `0x5289e`); and
  `poll_monitor_queries` at `0x59ff4`, @@Bo's and @@Ta's steps, where
  `gps_init` points `gps.poll_monitor_query` (`0x52eca`).  `gps_request_post` is
  the Z3816A's C, identical; `gps_count_response` the 58503A 3704's with
  the third monitor.
- The match kinds and verdicts are this image's, the Z3816A's code (its
  jump table at `0x5877c`): seventeen kinds where the 58503A's are
  twelve, a kind answered by its timeout alone (1, which `gpsm_task`
  takes as answered at `0x53388` and no message has), @@Au's height (7),
  @@Bo waited for from an "R" engine alone (11, `0x532e8`), the second
  @@Ca answered by the first (12) and the second and third @@Fa by the
  first (16); and `gps_response_match` answers 3 for answered and 2 for
  differs, as `gpsm_task` tests them (`0x53422`, `0x53436`), 1 for the
  timeout's kind.  `oncore_match_kind` and `gps_match_result` are these,
  where the seeded types gave the 58503A's.  `gps_response_match` is the
  58503A's C on them, but that @@Ab's negative offset is compared as it
  is before it is turned (`0x58886`), and @@Af's, @@Au's and @@As's
  heights are taken as close by `oncore_hold_heights_match` (`0x588f2`,
  `0x5891c`), the test the 58503A's makes in line.
- `gpsm_task` is the 58503A's C but where this image's differs: it
  clears `tracking_log_countdown` as it starts and counts it down each
  pass to `satellite_view_gather` while `nv_settings.tracking_log` is
  set (`0x5348c` to `0x534b4`); it runs the poll monitor after the
  command monitor (`0x5346c`); a message whose match kind wants no
  answer takes the next step with its tries counted from 0 (`0x53304`);
  a response that differs is sent again until the third try, then
  rejects the request (`0x5343e`), where the 58503A's rejects the same
  wrong response twice; and after the timeout the timeout's kind, and
  the second @@Ea after its third try, take the next step (`0x5338e` to
  `0x5339e`).  Its count of tries is D3, which it tests before it sets
  it, as the 58503A's D4.  Hand rows place `status_snapshots_frozen`,
  `status_snapshot_last_time`, `gps_command_message` and
  `gps_script_message`, each the 58503A's relocated.
- `gps_script_lookup` is `0x52d5e`, the Z3816A's `0x50a20`, identical,
  unnamed there: the 58503A's C on this image's twenty scripts, which
  hand rows place as `gps_script_5b` to `gps_script_6e` and
  `gps_script_none` (`0x58adc`) by its jump table (`0x52d7c`).
  `gps_console_request`'s survey steps set `gps.field_5bf` and
  `field_5c0` where the 58503A's sets `gps.surveying`, which it clears
  for a "B" engine alone (`0x536b6`), and the 1PPS check's step takes
  the fix mode from its argument for any other engine (`0x536ca`);
  `GPS_STEP_AVERAGE`, `0x4b`, the console's avg, which
  `gps_command_send` maps and `gps_console_request` does nothing for, is
  named.  `gps_init` clears the antenna sense and the status monitor's
  failure flag, points the poll monitor at its first step and calls
  `satellite_view_clear` (`0x52ebe` to `0x52ede`).
- `gps_receive` is `0x52652`, the 58503A's, relocated, which the seeding
  left unnamed, on the ACIA: it counts an ID `gps_response_lookup` does
  not find as an unknown response (`0x5273a`), and `gps_response_lookup`
  counts none, where the 58503A's counts it there.  Hand rows place
  `gps_response_index`, `gps_response_length` and
  `gps_response_remaining` at `0x101a0c` to `0x101a10`.
- The Oncore's decoders by their message table's entries: @@Cj's,
  `oncore_receiver_id_message` (`0x58098`), takes the engine's kind from
  its model number, "MODEL #    " then "B" or "R" (`0x58126`): a "B"
  engine sets `GPS_ENGINE_VP`, bit 0 from software version
  10.0 (`0x5814e`), Time RAIM by its options' "I" (`0x58172`) and
  `engine_low`'s bit 7 at 8.4 (`0x58190`); an "R" engine sets
  `GPS_ENGINE_UT_PLUS` and bit 6 of both from 3.0 (`0x581ba`).
  @@Bo's, `oncore_utc_offset_message` (`0x571f4`), keeps the offset and
  `gps.utc_offset_received`; @@Sz's, `oncore_power_on_failure_message`
  (`0x58224`), sets `gps.sz_received`; @@Ca's and @@Fa's,
  `oncore_selftest_message`, prints the engine's kind and the generic
  bits `oncore_selftest_generic` makes of an "R" engine's word, masked,
  or a "B" engine's, its channel bits folded (`0x570c8` to `0x5712e`);
  @@Ea's takes the antenna's current from its DOP type byte
  through `gps_antenna_sense_set` (`0x57cb2`), which the 58503A's
  does not; @@Bb's marks the ignored satellites removed for an "R"
  engine with `engine_high`'s bit 6 (`0x57d6a`),
  `oncore_visibility_removed_mark` (`0x57cc0`), the Z3816A's C; and
  @@Bn's and @@En's copy each channel's @@Ea mode in, scale the alarm
  limit by 10 and set `engine_high`'s bit 3 while the 1PPS is on
  (`0x57f86` to `0x57fdc`), each by its field table, which hand rows
  place (`oncore_raim_field_codes`, `0x5a1d3`,
  `oncore_raim_8_field_codes`, `0x5a1e7`).  `oncore_receiver_id_lines`
  is `0x5a21e`.
- The send filters and encoders by the bits they test: @@Bo's,
  `oncore_filter_utc_offset` (`0x582cc`), refuses a "B" engine
  alone; the second @@Ca and @@Fa entries',
  `oncore_filter_six_channels_retest` and
  `oncore_filter_eight_channels_retest` (`0x5839c`, `0x583d2`), send the
  test again while `gps.self_test` holds a failure;
  `oncore_filter_channels` (`0x58316`) passes the six-channel messages
  to a "B" engine alone and @@Ek to a "B" engine, where the 58503A's
  tests no engine's kind.  @@Aq's encoder, `oncore_atmosphere_encode`
  (`0x56e4e`), clears the tropospheric model's bit unless `engine_high`'s
  bit 0 is set; `long_array_get_three_bytes` (`0x56d26`), which no entry
  names, and the empty slot `0x3f`'s `oncore_raw_id_encode`
  and `oncore_raw_bytes_encode` (`0x56d88`, `0x56db4`) are the
  Z3816A's unnamed routines, each named by what it sends.
- `gps_init_sequence` is the Z3816A's C, but that it selects UTC or GPS
  time as `clock_keeps_utc` says (`0x4bb8a`), names the cable delay
  "1PPS offs", holds a position with position hold off (`arguments[3]`
  0) and takes the survey's GPS height, where the Z3816A's takes its MSL
  one.  `gps_leap_ack` is `0x4c0dc`, which the seeding left unnamed: the
  58503A's C on `clock_keeps_utc`, with this image's own state for an
  "R" engine, which takes the GPS-UTC offset from @@Bo, `gps.field_5c3`,
  once it has come (`0x4c162`), so that `pll_leap_ack_state` has nine
  states.  `gps_command_send` is the 58503A's, which sends a copy of the
  console's arguments.
- `command_monitor` (`0x520e2`) holds the command monitor, the channels'
  reset and the status monitor in line.  The command monitor takes its
  next query by `monitor_query_next` (`0x52542`), the next in
  `command_monitor_queries` (`0x59f90`, 24 steps) whose message's send
  filter admits it, after a success, reject or timeout, where the
  58503A's takes the next in turn.  The status monitor works on uptimes
  the decoders stamp, of the last @@Ba (`status_monitor_time`, 0 for
  none) and @@Bn (`raim_message_time`), and the watch's start (`field_5f2`), all
  restarted when the clock goes back (`0x52254` to `0x52274`): no @@Ba
  makes the status none; none within 36 s of either, 36 s past the
  watch's start, or more than 45 repeats requests the outputs again
  (`GPS_SCRIPT_OUTPUTS_ON`) and, after that request's answer, a fourth
  state (`GPS_STATUS_MONITOR_WAIT_RECOVER`, the process monitor's
  "wait-recover") in which the next miss fails it,
  `gps.status_monitor_timed_out` set (`0x52378`); within 4 s and at most
  4 repeats the status is fresh, else stale.  The 58503A's counts its
  own time and the decoders' fresh flags.  The receiver's health is the
  command monitor's failure or that flag (`0x52404`), which
  `command_monitor_init` clears (`0x520b8`) and
  `gps_receiver_status_update` and the process monitor read.
- `poll_monitor` (`0x52440`), `gpsm_task`'s each pass (`0x5346c`), is
  the Z3816A's `0x50102`: while `gps.status_monitor_failed`, which a GPS
  step sets, is set and the command monitor has not failed, it posts a
  query of `poll_monitor_queries` (`0x59ff4`: @@Bo's and @@Ta's) every
  30 s, or 756 s while `engine_high`'s bit 2 and `field_5c3` are set
  (`0x524b2` to `0x524c8`), the next its filter admits after one
  answered; its query, state and time are `gps.poll_monitor_query`, `poll_monitor_state`
  and `poll_monitor_time`.  `monitor_query_next` runs a send filter as
  `gps_request_build` does (`oncore_filter_run`, `gps.h`);
  `function_check.py` gives it each place of the two lists
  (`MONITOR_QUERY_CASES_58503B`).
- `raim_monitor` (`0x51ae2`) keeps raim.sigma while the solution is OK
  (`gps.raim_sigma`, `0x51b32`); from inactive or OK an alarm
  solution raises an alarm detected, where the 58503A's does on any
  solution not OK, and keeps its date and time (`gps_date_time_local`),
  the sigma and the channels (`0x51b72` to `0x51b94`); `uptime_elapsed`
  takes this image's second argument, 1, restarting the start at the
  uptime.  `raim_suspect_time` is `0x10252c`.  `gps_print_time_raim`
  (`0x4e388`) prints those beside the channels' estimates, every
  channel, starred when its mode is 8, and the 1PPS pulse's status,
  `raim.pulse_status` (`+0x14`, `0x4e4b6`), as the 58503A's does.
- `gps_receiver_status_update` (`0x51c7a`) qualifies the GPS reference
  alone, returning at once for another (`0x51c8e`): the Z3815A's but
  that the status monitor's failure is `status_monitor_timed_out`,
  position hold or `field_5bf` or `field_5c0` stands for a survey, and
  the UTC offset (`gps.utc_offset_received`) while the clock keeps UTC
  (`clock_keeps_utc`) for `tps`' ninth field's date; it takes no `tps`
  first field.  `gps_reference_last_state` is `0x10252a`.
- The status screen's satellites are the Z3816A's: a cell is six bytes
  with the @@Bb record's Doppler (`satellite_screen_cell`,
  `satellite_elevation_azimuth`, `0x4fc48`), and `satellite_status_list`
  and `satellite_status` take a third list, the satellites on the
  channels, used or not (`satellite_list_kind`,
  `SATELLITE_LIST_ON_CHANNELS`, `0x4fde8`), with their levels and no
  health or band, and mark every entry's attempting flag (`0x4ff6a`).
  `satellite_track_class` is the Z3816A's, one argument;
  `satellite_status` passes it a second long it does not read
  (`0x4fcb2`).  The cells' and classes' types are the 58503A's, the
  acquiring bands 5 to 7 (`format_satellite_cell`'s table at `0x500c8`),
  where the seeded types gave the Z3815A's "Isolat".
  `satellite_status_blank_entry` is `0x55b80`.
- `satellites_used_list` (`0x57648`) is `satellite_status_list`'s list
  of those used, which :CHOE? and :GPS:SATellite:TRACking:DATA? answer
  (`scpi_query_CHOE`, `0x3d326`): number, level and elevation and
  azimuth of each, up to eight.
- The Sat View page's statistics, the Z3816A's, unnamed there:
  `satellite_view` (`0x102206`, `satellite_view_state`, `0x324` bytes),
  a nibble map of 5 degrees of elevation and azimuth and each hour's
  fewest and most satellites used, average not used and Doppler bins.
  `satellite_view_gather` (`0x54276`), `gpsm_task`'s each pass
  (`0x5349e`), gathers them from `satellite_status_list`'s third list: a
  used satellite's level class, by `satellite_view_vp_levels` (`0x54842`) or
  C/N in 3 dB-Hz steps, averaged with the class before, or an unused
  one's Doppler sign; `satellite_view_clear` (`0x5421c`), `gps_init`'s
  and the console's `clr_satview`, clears them; `satellite_view_print`
  (`0x4f6d8`), `pr_satview`'s, prints them through `satellite_view_characters`
  (`0x54832`, " 123456789*.^-v+").
- The reports name the engine's family by `engine_high`'s signal bits, VP
  for SS, UT for C/N (`gps_print_command_log`, `0x5396e`), and print
  what a family alone has only for it: `gps_print_instrument_state`
  (`0x4e8fe`) the application, fix algorithm, selection, DOP, thresholds
  and DCXO for SS, the UTC offset and @@Gj's leap second for C/N while
  `engine_low`'s bit 6 is set, the ignored PRNs while `engine_high`'s bit 6
  is set; `gps_print_status` its signal column's heading;
  `gps_strength_bits` (`0x53f48`) the Z3815A's thresholds for C/N, the
  58503A's for SS.  The heights are the MSL ones while `engine_high`'s
  `HEIGHT_MSL` bit is set (`gps_position_get`, `gps_print_average`,
  `gps_debug_status`).  `gps_print_command` prints the message's ID,
  "**" for message 63.  `gps_print_process_monitor`'s monitor states are
  "monitoring", "querying", "wait for ack", "recovering" and
  "wait-recover".
- `gps_time_local_get` is the Z3816A's, giving @@Ba's fraction too.
- `scpi_set_SOURce_GPSystem_INITial_POSition` (`0x3c44a`) reads the
  <location> two bytes into the parameters' buffer (`0x3c4a8` to
  `0x3c6f8`), after a word it tests, and while that word is not 0 sends
  a fourth descriptor, GPS step `0x51`
  (`scpi_param_SOURce_GPSystem_INITial_POSition_step`, `0x438c8`); its
  latitude, longitude and height descriptors are `0x43784`, `0x437b8`
  and `0x437ec`, where the seeding put the latitude's name on `0x437b8`.
- `gps_status_alternate` is dropped (`DROPPED_FUNCTIONS_58503B`): moveq
  #0, move.b and rts at `0x4fc10`, `satellite_track_class`'s last three
  instructions, which it branches to and nothing calls.

The eighth wave wrote the four the image names for itself that the list
does not give, each carried under a name no file of `common/` defines:
`acia_rx_pending` (`0x2d38c`, `acia.c`), `sci_settings_done`
(`0x2e8ea`, `sci.c`), `gps_alternate_status` (`0x5209a`,
`gps_receiver.c`), the first three since renamed for `common/`'s
("Joining `common/`"), and the word `pr_satview`'s, `diag_pr_satview`
(`0x2b842`, `console.c`), which makes the console request the other
images' `pr_1pps` makes (`0x14`), `satellite_view_print`'s here
(`gps_console_request`, `gps_task.c`).  Hand rows name
`hdac_write_all` (`0x2db16`), the `hdac_all` word's, and its three
words, `hdac_shadow` (`0x103da6`): the 58503A's, the Z3816A's and the
Z3805A's routine, relocated in each diff, which the seeding from the
Z3817A, which has none, left `FUN_0002db16`; the join wrote it with
the rest.  Every function left as the decompiler's reading was then
one the join would give it.

### Joining `common/`

The join made the image the seventh to share `common/`, its export
taking `rewritten=third_party/firmware/rewritten/common` before its own
folder (`58503b-1.01.04.md`, "The export and the checks"), by `rewrite.md`'s "Shared C".
First each function of `common/` that the image lacks or whose code it
changes went back to a copy in each of the six reported images' own C
(rule 6), fourteen.  Ten are the DUART's, which the image has not
(`58503b-1.01.04.md`, "The SCI and the ACIA"): `duart.c`'s three debounced inputs and
`duart_stop`; `duarta.c`'s `drta_send_message`, `duarta_isr`,
`duarta_tx_interrupt` and `duarta_rx_pending`, whose work this image's
ACIA does on its own ring and registers (`acia.c`); and the two
transmit tests, `duart_test_tx_a` and `duart_test_tx_b`.
`drta_get_byte` was each image's own already (2026-11-13).
`common/duart.c` and `common/duarta.c` went with them, and came back
on 2026-11-14 for the six images with a DUART, this image's export
leaving them out (`58503b-1.01.04.md`, "The export and the checks"), all but `duart_stop`,
which this image has, its ACIA's; `duart_test_tx_b` came back in
`common/duartb_test.c`, which this image's export leaves out too.  Four it
changes: `exception_name` names a vector past the last it knows
"unknown vector " and the offset's four hexadecimal digits, in a
buffer (`0x21bc6` to `0x21bf8`), where the others return one text;
`selftest_request` keeps the request's source too (`0x4b5ba`);
`scpi_set_DIAGnostic_GPSystem_UTC` takes a number out of range as 1
(`0x3a438`); and `lamp_test_command` flashes the lamps before it reads
them (`0x28fa6`).  One type went the same way, from `common/types/`
to each image's `smartclock.h`: `holdover_steering_state`, which this
image lays out without the aging limit and the slope's sums, and
which no C of `common/` names.  And one row of the
seeding went: `gps_restart` at `0x52ef2`, the Z3817A's call of
`gps_init` and return matched at the last two instructions of
`gps_link_reset` (`0x52ee8`), its call of `request_ring_clear` and
return, which nothing calls (`seed_names.py`'s
`DROPPED_FUNCTIONS_58503B`); with it there `common/`'s
`gps_link_reset` would not have been this image's code.

Then the image's own folder dropped every copy of what `common/`
defines, the files copied whole from it (`spool.c`, `stdlib.c`,
`scpi_convert.c`, `scpi_validators.c` and four of the installer's) with
them, and kept the bodies of the status register's wrappers, which
each image keeps beside `common/`'s (`cpu.c`,
`installer/installer_cpu.c`).  Three functions took the names
`common/`'s C calls them by, each the same code as the other images'
of that name: `console_write_polled` (`0x2e8fc`, till now
`sci_puts_polled`), which `common/`'s `debug_printf_polled` ends in;
`duartb_settings_done` (`0x2e8ea`, `sci_settings_done`), the done hook
of the host port's setting descriptors, the SCI's here; and
`gps_status_alternate` (`0x5209a`, `gps_alternate_status`; the seeding's
row of that name, at `0x4fc10`, is dropped, above).  Hand rows
gave `common/`'s C what it names here, the RAM its code reaches that
the seeding had left unplaced, each by the image's references:
`atexit_functions` (`0x104608`), the `diag_leapsec` arguments,
`led_active` and `led_enabled`, the ROBin cells (`robin_overflows`,
`robin_blocks`, `robin_arrays`, `robin_keyword_code`), and
`spoo_message` and `spoo_receive_error`.

The functions the Z3817A's join had sent back from `common/` to each
image's own C (`z3817a-3752.md`, "Joining `common/`") are not
`common/`'s, so the image has its own copies, the 58503A's with every
address its comments cite the 58503B's: the hex DAC's writes and their console
words (`hdac_update`, `hdac_write`, `hdac_set`, `hdac_write_all`;
`diag_hdac_write`, `diag_doven`, `diag_hdac_all`), the QSPI's FPGA
writes and `qspi_transfer`, the interpolator's calibration and its
self-test, the counter's raw read and offset, the DAC searches,
the hex DAC's self-test, the FPGA's three readback verifies, holdover's
TI statistic, and `selftest_run_all` and `selftest_run_all_counted`,
which run `selftest_list` (`0x281c8`).  Three are the Z3817A's:
`lamp_state`, `oscillator_type_done` and `initial_loop_time_hold`.

`qspi_transfer` (`0x2f21a`) is one of five functions whose export
never showed their writes of the status register, which the
decompiler does not render; the hand-written C of each does what the
image does.  `qspi_transfer` enters supervisor mode and keeps the
status register it is given (`0x2f23e`, `0x2f244`), masks every
interrupt (`ori.w #0x700,sr`, `0x2f248`) and restores it when done
(`0x2f2c6`): `cpu_enter_supervisor`, `cpu_interrupts_raise` and
`cpu_sr_write` in the C (`qspi.c`).  `qspi_release` (`0x2ebbc`) and
`qspi_acquire` (`0x2ef04`) save the status register (`0x2ebca`,
`0x2ef10`), set the interrupt mask to 4 (`ori.w #0x400,sr` and `andi.w
#0xfcff,sr`, `0x2ebce` and `0x2ebd2`, `0x2ef14` and `0x2ef18`) and
restore it on each way out (`0x2ec1c`; `0x2ef44` and `0x2ef80`), as
`common/qspi.c`'s do.  `leap_minute_59_arm` and `leap_minute_61_arm`
(`0x239f2`, `0x239f8`) end in one tail that enters supervisor mode
(`0x23a12`), keeps the status register across the clock record's
checksum and restores it (`0x23a18`, `0x23a1e`), `common/leap.c`'s
`leap_minute_arm`.

