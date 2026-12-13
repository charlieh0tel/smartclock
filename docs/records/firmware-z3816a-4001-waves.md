# How the Z3816A 4001's C was written

The waves that wrote the Z3816A 4001's C, 2026-11-11 to 2026-11-13
([`PLAN.md`](../../PLAN.md), "The firmware in C"): what the C needed to
compile, what the function check found and how each was fixed, how the
C the image carries from the other images was copied and its own
written before it joined `common/`, and the join.
[`firmware/z3816a-4001.md`](../firmware/z3816a-4001.md) says what holds
now, how the copies were made among it (`z3816a-4001.md`, "The link
check"); **read** and **inferred** mark what they mark there.

Its names are as of 2026-12-13, when it moved here, and are not renamed
after.

## The export and the checks

The image shares `common/` since the join ("Joining `common/`", below).
Until then its export took `headers=` in place of the first
`rewritten=`, which had the export include common/'s headers and
bindings and none of its C; the join dropped each copy of what `common/`
defines.

The C the export needed written by hand to compile was the Z3817A's
copies of `common/`'s, their comments' addresses the Z3816A's: `os.c`,
`installer/installer_os.c`, `installer/installer_math.c`, `math.c`,
`pps.c`, with `pps_interrupt` the Z3805A's (no front panel, no seconds
phase pulse), and parts of `console.c`, `scpi_convert.c` and `clock.c`;
`bindings/clock_record.h` is the Z3815A's `clock_record_derive`, which
the Z3816A's code matches.

`SmartClockExportC.java` named a call's result variable `byte`, after
`drta_get_byte`'s in `results.tsv`, and then rewrote it with the type
names to `uint8_t`, in `gps_receive`, which the other images write by
hand; a result name that is a type's is now taken, as a keyword is.

## The function check

The image was unfinished (the firmware Makefile's `UNFINISHED_IMAGES`)
until its link check passed ("Joining `common/`"), its function check
running with no link check, any failures and all.

**What was fixed.**  The C the Z3817A's first function check wave
copied from `common/` and the Z3815A's `rewritten/`
(`firmware-z3817a-3752-waves.md`, "The function check"), each the same code here, copied again with its
comments' addresses the Z3816A's:

- The status register.  The decompiler cannot write it, so its
  `enter_supervisor_mode` and `set_interrupt_mask`, and the installer's,
  left the status register of every routine that calls them wrong, the
  largest group of the first report: `cpu.c`,
  `installer/installer_cpu.c`, with the EEPROM's lock (`eeprom.c`) and
  `set_gps_utc_offset` (in `clock.c`).
- `setjmp` and `longjmp` (`stdlib.c`, `installer/installer_stdlib.c`),
  the 64-bit divides and the float exponents (`arithmetic.c`), the
  formatting routines under `sprintf` (`stdio.c`,
  `installer/installer_stdio.c`), and the installer's requests to
  `pllc_exchange` (`installer/installer_scpi_requests.c`) and its flash
  writes (`installer/installer_scpi_diagnostic.c`).
- `enter_holdover`'s `gps.status_reported` and `fine`'s readings, which
  the image's C, the 58503A's types, does not name, are not preset, as
  for the 58503A (`function_check.py`'s `MEANT_ELSEWHERE`).
- `pll` and `fine`'s sums, which the seeding left unplaced, placed by
  hand rows with this image's `pll_state`: `fine`, `enter_holdover`,
  `pll_init` and `pll_restart` agree.
- The status snapshot and its list entries typed as this image's, and
  the screen written by hand (`screen.c`), the 58503A's code but where
  this image's differs: `status_screen`, `format_satellite_cell`,
  `status_screen_position`, whose first row is "GPS %-4s %s" with
  "1PPS" (`0x4e4b4`); `status_screen_sync` (`0x4e0ba`, a hand row),
  by this image's reference states, `gps_sync_status`, which add
  "reading NAV msg" at 3 and a bare "Invalid" at 5 (its table at
  `0x4e0fa`; the validity `gps_receiver_status_update` gives each,
  `0x4fcfa`); `status_screen_tfom`, the TFOM the snapshot's digit;
  `status_screen_time`, its scale UTC only once the clock is set or
  `gps.time_status` is UTC, its mark "[?]" or "(?)" by it (`0x4e3be`
  to `0x4e43a`); `status_screen_height`, MSL or GPS by the snapshot's
  height type; and `status_snapshot`, with `gps_date_time_local`
  (`0x4eb68`, a hand row), copying `interval_mean_flag` and the byte
  after it as a word, as the 58503A's does, and its position's height
  by `gps.engine`; and `format_dms` (`0x4ba90`), the Z3815A's code,
  which takes the hemisphere from `nmea_hemisphere` (`0x4ba6e`) and
  blanks it for a longitude of 180 degrees too, where the 58503A's picks
  it itself and blanks it for zero alone.  `status_screen_print` and
  `:SYSTem:PRINt?` agree through them.
- The EEPROM's writes.  `eeprom_write_page`'s decompiler's reading
  reads the page back in another order than the image's, which polls
  the last byte written first, so every writer of a record failed:
  `eeprom.c` takes `common/`'s `eeprom_write_page` and the 58503A's
  `eeprom_write_byte` and `eeprom_write`, each relocated here.  The
  log's, the lifetime record's, the settings' and the identification
  record's writers, `system_init` and `primary_start` among them, agree.
- The QSPI's driver (`qspi.c`, `common/`'s): the decompiler's reading of
  `qspi_start` never sees the interrupt clear `qspi.running`, so gcc's
  copy waits for ever; `qspi_start` and `qspi_send` agree.
- The installer's output latch (`installer/installer_leds.c`, the
  Z3815A's): `boot_selftest` and `output_latch` placed and typed by
  hand rows, so that the latch's writes are words.
- The SCI's driver under the Z3815A's names and this image's types
  (`z3816a-4001.md`, "The host port"),
  so that the profile's presets and echo cells name
  it: `sci_transmit_allowed`'s `sci.flow`, `sci_gets`'s `sci.echo` and
  `installer_sci_gets`'s `installer_sci.echo`, as for the Z3815A, and
  `console_port_read`'s read errors, `sci.read_errors` and
  `installer_sci.read_errors` (`function_check.py`'s
  `console_port_read_cases`); `sci_lock` and `sci_unlock`, and the
  installer's, through the Z3815A's binding (`bindings/sci_token.h`).
  Written by hand, the Z3815A's code but where this image's differs
  (`sci.c`, `installer/installer_sci.c`, `duart.h`): `sci_putc_polled`,
  which keeps no transmitting flag, whose decompiler's reading writes
  no status register; `sci_gets` and `installer_sci_gets`, through the
  Z3815A's `duart_gets` and its echo slot, the image's echo reading its
  character at the start of a 2-byte slot (`sci_putc`, `0x2f180`);
  `sci_reconfigure`, its I/O function's error in D7; and
  `console_write_polled`, in supervisor mode.  `sci_putc` and
  `installer_sci_putc` leave the Z3815A's known difference, the pointer
  `sci_puts` leaves into each copy's frame (`function_check.py`'s
  `IMAGE_KNOWN`).
- The GPS task's decoders and requests.  Hand rows name the message
  table, `oncore_messages`, and its decoders by their entries: the
  seeding's `oncore_traim_message` and `oncore_traim_8_message` are
  `@@Ap`'s and `@@Gj`'s, `oncore_user_datum_message` and
  `oncore_leap_second_message` (the UT Plus engineering notes,
  `third_party/motorola/ut-engg-notes.pdf`, name them), and `@@Bn`'s,
  `@@En`'s and `@@Cj`'s, `0x55bb0`, `0x55c40` and `0x55cea`, take the
  names.  Written by hand, the 58503A's code but where this image's
  differs: `oncore_position_message` (`gps_oncore.c`, `0x55594`), which
  wraps the longitude's average at 180 degrees, averages the height by
  `gps.engine`, keeps `gps.time_status` and restarts the tracking
  log's countdown, `tracking_log_countdown`, where the decompiler's
  reading compares each status bit with the complement of the enum's
  flags, never equal; `gps_response_decode` (`0x562bc`), given the
  framing buffer, whose cursor it keeps after the buffer's bytes, and
  which finds the message itself, where the decompiler's reading passes
  each decoder its arguments in 2-byte slots; `gps_request_build`
  (`gps_requests.c`, `0x56112`), which passes the encoders and filters
  their arguments in the slots they read, sends ten zeros after `@@Bn`'s
  and `@@En`'s settings, clears the self-test's result as `@@Ca` or
  `@@Fa` is sent, and sends a height's type as GPS's unless
  `gps.engine` has it MSL, given a case for each of the table's 64
  messages (`function_check.py`'s `GPS_MESSAGES_Z3816A`); and
  `gps_init_sequence` and `gps_selftest_run` (`pll_gps_control.c`),
  whose readings pass their arguments as separate locals and, in the
  self-test, a reply buffer shorter than the reply, which overran gcc's
  frame.  `oncore_position_status_message` and its eight-channel copy,
  and `selftest_gps_with_lamp`, agree through them.
- The installer's parameter record's read, placed by its correction
  (`z3816a-4001.md`, "The base"),
  and its defaults, `installer_sci_settings_defaults`,
  by a hand row, where the seeding named the defaults
  `installer_parameter_record_read`, so that the decompiler's reading
  copied the function's bytes as the defaults: the read, the
  installer's system set-up and its start agree.
- The error messages: `error_message_lookup` (`status.c`) and the
  installer's (`installer/installer_status.c`), `common/`'s, whose
  decompiler's readings compare each entry's code, a signed word, with
  the code's low word unsigned, so that no negative code was found and
  `:SYSTem:ERRor?` answered with an empty message: `scpi_interpret`'s
  and `installer_scpi_interpret`'s sessions and `scpi_query_failed`
  agree.
- The process report: `os_report_processes` holds the address of "%s"
  in D5 (`0x2690c`), which `os_report_process` prints as a task's
  stack share, as the other images' do: `os_process_report`, `ps_word`
  and `:DIAGnostic:OS:PROCess?` are known differences, and
  `scpi_interpret`'s session through `:DIAG:OS:PROC?`, which adds D6
  (`function_check.py`'s `D5_SHARE_Z3816A`).
- The event log (`log.c`, the 58503A's `log_erase` and `log_event`):
  an entry keeps its format by address, the image's text at its own,
  where the decompiler's reading passes a copy of the text, so that
  `log_erase`'s "Log cleared" entry and every `log_event` entry
  differed; `log_event`'s table, the texts at the addresses its jump
  table gives (`0x411a2`), and the 58503A's cases for it, one for
  each code (`function_check.py`'s `LOG_EVENT_CASES`).
- The health monitor's channel table, `hmon_channels` at `0x32596`,
  eight entries of 0x2a bytes, placed and typed by a hand row (image_diff
  finds it changed, so the seeding places none), and `hmon_channel_read`
  (`monitors.c`, the 58503A's), whose decompiler's reading calls a
  channel's convert routine without the ADC's reading, and which calls
  the table's routines, the image's, with the reading at the start of
  a 2-byte slot as they read it (`hmon_convert_5v`, `0x31dea`) and at
  the end of gcc's 4 bytes; the averages it feeds,
  `monitor_average_add`, `monitor_filter_add` and `hmon_smoothed_add`,
  and `:DIAGnostic:ROSCillator:CURRent?`, with it.
- `root_task` (`main.c`, the 58503A's but for its front panel), whose
  decompiler's reading drops the idle loop's count, and `spoo_run`
  (`spool.c`, `common/`'s), whose reading lays the request it sends out
  otherwise than `spoo_request`.
- The EEPROM's record writers (`records.c`), whose decompiler's
  readings fill each record over separate locals, which gcc lays out
  otherwise: `save_parameter_record`, the SCI's settings in both ports'
  bytes, channel B's other bytes fixed (`0x4062c` to `0x40636`), and
  `save_calibration_block`, which, as the Z3801A's, reports a failed
  write for its second argument, the source of a descriptor hook's
  index and source, which `time_offset_done` passes on (`0x49472` to
  `0x49482`; its hand row's prototype).  `sci_settings_preset` and
  `time_offset_done` agree through them.
- The GPS requests the monitors and pllc send, `gps_request_post`
  (`gps_requests.c`) and `pll_scpi_send_to_loop` (`pllc.c`), whose
  decompiler's readings lay the 26-byte request, `gps_request_entry`,
  over separate locals, so that its bytes to `gpsx_exchange` differed:
  the 58503A's code but where this image's differs, `gps_request_post`
  taking a step through its fourth argument and a code's arguments
  through its third and marking the result of its three monitors
  pending (`z3816a-4001.md`, "Types"),
  and `pll_scpi_send_to_loop` sending this image's
  codes and no `@@Cf`.  Hand rows place what they name:
  `pll_scpi_gps_arguments` at `0x1026cc`, `pll_scpi_index`,
  `pll_scpi_source`, `pll_scpi_setting` and `pll_scpi_validated`, each
  at `pll_scpi_param`'s offset as in the 58503A (`0x46720` to
  `0x46836`), and the monitors' result cells at `0x101794` to
  `0x101796`.
- Prototypes by hand rows: `duarta_init` (`0x2dde2`), which sets
  DUART channel A up at reset, a register routine that saves D0, D1,
  A0 and A1 (`0x2dde2`, `0x2df3c`), so that its result was its caller's,
  now assembly as the other images' register routines;
  `oncore_selftest_generic` (`0x54d40`), which returns a word, the
  generic self-test word of an engine's response, as its caller prints
  it ("%s test: resp %04X -> generic %04X", `0x57f6c`); and
  `exception_name` (`debug.c`, `common/`'s), whose decompiler's reading
  indexes a copy of "\r\nRESET to recover." in gcc's own data.
- The rest, each written by hand, the 58503A's code or `common/`'s
  where it is the same here: `command_log_add` (`gps_reports.c`), which
  builds the entry in its frame and copies it whole, its two unwritten
  bytes as the frame leaves them (`0x51478` to `0x51488`), where the
  decompiler's reading wrote it field by field, with its date and time
  `gps_date_time_local`'s; `hmon_task` (`monitors.c`), the 58503A's
  but for its heartbeat on OP6, as the Z3815A's (`0x33e5e`), the GPS
  1PPS's failure reported after 12289 checks (`0x33ec0`), and no
  `gps_pps_unset_flag` to withhold it (`0x33ece`), with
  `watchdog_report`, whose decompiler's reading leaves supervisor mode
  on, where the image's restores the status register (`0x33938`), and
  `hmon_channel_step`, whose decompiler's reading passes the channel
  table's routines a channel from a register it never set, where the
  image's passes `hmon_channel_index` at the start of a 2-byte slot
  (`0x3243a`), as `hmon_channel_read` passes a reading, and
  `random_dither` (`arithmetic.c`, `common/`'s), whose decompiler's
  reading reads the dither table's lower half back from gcc's own copy
  of `start_nothing`, the function after the table, so that the EFC
  `efc_write_dithered` writes differed; and hand rows for the
  watchdog's counts, `watchdog_clock` to `watchdog_spool` (`0x100c00`
  to `0x100c04`); `duart_loopback_test_a`
  (`duarta.c`, its loop in `duart.h`), the Z3815A's but for its wait,
  which spins 10000 times without a pause, as the Z3805A's
  (`0x2d834`); and `:SOURce:PTIMe:DATE?` (`scpi_source_ptime.c`), whose
  decompiler's reading keeps the long `get_date_time` writes in 2 bytes
  of its frame, so that gcc's copy overwrote its saved frame pointer.
  The switch word at `0x302000`, `switch_word`, typed a word by a hand
  row as the Z3815A's, which `pllp_task` reads for its bit 8, the EFC's
  gain (`0x4b14c`), where the decompiler's reading read a long.  And
  `es_schedule` (`0x2420e`), which the time code's builder at
  `0x23bbc` calls with its delay (`0x23dc6`): the second base's pairing
  made it the Z3815A's `es_send`, which takes none, so that gcc's copy
  of the builder passed nothing and the compare at `0xfff91a` took
  what the stack held; a hand row names it by what it does, as the
  Z3815A's `es_schedule` does, the message's send a delay after the
  1PPS capture, and a `modules.tsv` hand row puts it in
  `services/timecode`.

**What is left**: no function fails, and none is the decompiler's
reading: the join wrote the last by hand ("Joining `common/`").

## The link check

`make check-link IMAGE=z3816a-4001` passes: the image links from its
hand-written C, `common/`'s and its own, and its assembly alone, every
function required (`rewrite.md`, "The link check").  It failed while
any function was the decompiler's reading, and `make
report-link IMAGE=z3816a-4001` listed those by module, each with its
counterpart in the 58503A, the Z3815A or the Z3805A and that one's
hand-written file; it lists none now.  What follows is how the image's
own C was written before the join, when the image did not share
`common/`.  The functions `common/` writes are left for the join.

**Read.**  Relocated code is the same with every outward address
masked, and image_diff masks a jump table's offsets too, so a copy is
checked, not trusted.  What the copies needed of this image's own:

- The SCPI port layer's number is the SCI's, 1, as the Z3815A's
  `SCPI_PORT_SCI` (`port_report_errors`, `0x3934a`), where the 58503A's
  is DUART channel B's, 2: `scpi.h`'s `SCPI_PORT_SCI`.
- The SCPI task, and the installer's, is "sci" (`scpi_task_create`,
  `0x39732`; `installer_scpi_task_create`, `installer::0x107866`), as
  the Z3815A's installer's, where the 58503A's is "scpi".
- `scpi_input_source` gives `REQUEST_SOURCE_SCI`
  (`z3816a-4001.md`, "The base"), so the
  response texts, the errors' prompts and the requests a handler starts
  are the SCI source's; `scpi_format_response` clears the echo count at
  `0x103324` plus the source, `scpi_echo_length` the SCI's
  (`0x38b8e`).
- `scpi_param_DOUGlas_STATe_request` is `0x42e08`, which
  `scpi_set_DOUGlas_STATe` passes (`0x3cadc`), as the 58503A's passes
  its label (`0x2cffe`); the hand row had placed it 2 bytes before.
- Hand rows place the labels the copied code reaches that the seeding
  left unplaced, each where a relocated function's instruction gives
  it, as the 58503A's rows do: `task_name_text` and `object_name_text`
  (`0x26248`, `0x26284`), `lifetime_event` (`0x40452`),
  `nv_numeric_bytes_loaded` and `nv_bytes_loaded` (`0x425ba`,
  `0x42638`), `gps_request_step` (`0x51206`) and `tcode_format`
  (`0x23e80`, `0x23f4a`).
- `tcode_request` frees the SCI for the time code and sends it through
  `sci_send_async` (`0x23b3c`), where the 58503A's does so through DUART
  channel B's.
- The senders the GPS task takes, `request_kind_valid`'s table, are 1,
  2, 3, 5, 6 and 4 (`0x5239a`), `gps_request_sender`'s
  (`z3816a-4001.md`, "Types").

Written by hand where the copy's code changes, each the base's C but
where this image's differs, and kept only where the function check
finds it agreeing, after reading the two images' instructions side by
side:

- `tcode_query_allowed` lets only source 0 ask for the time code while
  it is sent continuously (`0x3d942`), where the 58503A's lets 1 too.
- `:SYSTem:PRINt?` prints `status_print_snapshot`, passing
  `status_screen_print` 1, `STATUS_SNAPSHOT_PRINT` (`0x3ffd2`), where
  the 58503A's passes 0.
- `sync_perform` syncs too while the loop is in powerup and the TI is
  past 10 us (`0x48984` to `0x489a4`).
- `gps_time_local_get` gives `@@Ba`'s fraction of a second through a
  second pointer (`0x55414`), which `:DIAGnostic:GPSystem:TIME?`
  (`0x3a7e8`, `common/`'s otherwise) passes and leaves unread.
- `oncore_visibility_message` marks the satellites
  `gps.ignored_satellites` holds removed, through
  `oncore_visibility_removed_mark` (`0x55912`), while `gps.engine`
  has bits 10 and 14 (`0x559bc`).
- The monitors and lamps
  (`z3816a-4001.md`, "Types"): `pps_monitors_reset`, which also
  clears `latch_bits` and sets the heartbeat's shadow bit (`0x33ffa`);
  `ocxo_warm`; `hmon_report_oven_warm`, through `oven_warmed_up`, where
  the 58503A's takes `double_oven_warmed_up`, `oven_warmed_up` testing
  the oscillator current's average below its `hmon_channels` entry's
  maximum, 650 (`0x3257a`), each given cases with the monitor valid
  below, at and above it (`function_check.py`'s `oven_warm_cases`),
  since zeroed RAM's nominal, 250, lies below the 340 the C once
  compared with as well, which agreed until them; and `efc_write`
  (`0x2e56c`, the Z3815A's), which `efc_write_dithered` calls.
- The SCI's driver the Z3815A's code carries as it stands: its baud
  set, counted write and time code release, and the installer's baud
  set, counted write and polled write, with the Z3815A's `sci.h`, their
  divisors, character times and device minor the same here;
  `sci_async_allowed_update` (`0x2f328`), which
  `tcode_continuous_done` calls (`0x24090`), where the Z3815A's calls
  channel B's; and `fatal_error`, the 58503A's, through
  `sci_printf_polled`.

Left as the decompiler's reading then, though carried: the functions
whose C names the 58503A's or the Z3815A's data where this image's
differs or had no row yet (the installer's echo count, which does not
follow its prompt text here (`0x10ad49`)), and those `common/` writes,
which the join gave it ("Joining `common/`").

The GPS task's C the Z3816A's code has of its own, or changes from a
base's, is written by hand after reading the two images' instructions
side by side, each kept where the function check finds it agreeing:
`gps.engine`'s decoders, setters and filters
(`z3816a-4001.md`, "Types"); the `@@Bj`,
`@@Bo`, `@@Sz`, `@@Ap`, `@@Gj`, `@@Bn`, `@@En`, `@@Ea`, `@@Ca` and
`@@Fa` decoders; the encoders of `@@Aq` and of the raw message, entry
`0x3f`, whose empty ID its first argument gives; the script lookup,
whose 20 scripts hand rows place (`gps_script_5b` to `gps_script_6e`);
the poll monitor (`0x50102`), which posts the next step of its list
its send filter passes (`gps_script_next_sendable`, `0x50204`), as the
command monitor now does; the command monitor's status monitor, the
Z3816A's own, which judges `@@Ba` and `@@Bn` by the uptimes their
decoders stamp and has a fourth state after its recovery (`0x4ff1a` to
`0x500c0`); `raim_monitor`, the Z3815A's but that it records the alarm
it detects; `gps_receive`, which counts an ID not in the table where
the 58503A's `gps_response_lookup` does (`0x503fc`), though image_diff
finds it relocated; `gps_command_send`, whose cases set this image's
codes and which passes `gpsx_send` a copy of the arguments (`0x4ad04`),
though image_diff finds it relocated by its first 46 bytes; the
status and debug prints, the second through `printf` where the
Z3815A's goes through `debug_printf` (`0x4d14a`); the command log's
print, headed by the engine's kind; and `uptime_elapsed`,
which takes a third argument, whether a start in the future moves to
now or to 0, where `common/`'s always moves it to now.

The loop's, pllc's and the SCI session's C the same way, each a base's
but where its comment says otherwise: `pll_init`, whose tolerance is
1e-6, where the 58503A's is 1e-7, and `pll_stage_status`, which leaves
the PWMA output and clears `interval_mean_flag` as the loop unlocks;
`pll_scpi_command`, which takes its request (`get_setup_vars`) as the
Z3805A's does and sends a setting from another source to the GPS too,
as the Z3815A's does, and `get_setup_vars`, whose request from SCPI
waits on a task slot nothing here sets (`task_scpi_unset`, `0x46b80`);
the readings' wait, which updates the GPS reference (`0x48bde`); the
counter's configuration, its interpolator calibration
0x3fd92a7447d0792a (`0x44872`); `fpga_fields_to_registers`, the
Z3805A's, over a table of six entries (`0x44c56`), where the copy of
the 58503A's `fpga.c` had seven, the alarm, which this image's table
does not have and nothing here sets; the session's start, its receive
errors the SCI's (`0x3903a`); `status_report`, with no early buffer
(`0x3b788`), and the port layer's dispatchers, which take the SCI's
port, 1; `:DIAGnostic:QUERy:RESPonse?`, which copies the echo for a
source other than 0 (`0x3b0ec`), the 58503A's test reversed, and
`:SYSTem:LANGuage`, which takes the SCI's source; and the
`:COMMunicate:ALARm` handlers, the SCI's settings (`sci_settings`), of
which `:CONTrol:HPACe`, `:RECeive:BITS` and `:RECeive:SBITs` are
undefined headers here, `:BITS?` follows the parity and `:SBITs?` is
always 1 (`0x3fa64` to `0x3fdf0`).  The seeding paired the 58503A's
`selftest_begin` with `0x284aa`, the same bytes as `0x284a2`, which
`selftest_execute` calls before a test: hand rows name them
`selftest_begin` and `selftest_end`.

The installer's the same way, each the Z3815A's but where its comment
says otherwise: the SCI's interrupt write, which has no test for no
length, as the primary's `sci_puts`, its asynchronous send, whose flag
for the transmit interrupt is `installer_sci_driver`'s `+0x13`
(`installer::0x103c76`), and its polled write; the session's start and
task, the prompt and its refresh, the console's read, the response
formatter, its echo counts at `0x10ad48`, the GPT's set-up and the
flash's word write, which a hand row now names at
`installer::0x107e22`.  `installer_scpi_prompt_text` is 10 bytes, as
the Z3815A's: the seeding's 12, the 58503A's, ran into
`installer_idn_response` (`0x10ae7e`), so that the export declared it a
byte and the hand-written console read wrote the byte's value as the
prompt's address.  The primary's DUART channel B record, which only
the two serial restrictions address (`0x40092`, `0x400b4`), is placed
as the 58503A's `duartb_settings` (`0x102622`), and channel B's
loopback test is a bare return (`0x2d8be`).

The loop's stages and the pllp task the same way (`pll_stages.c`,
`pllp.c`), each the 58503A's but where its comment says otherwise:
`powerup` (`0x498a8`, a hand row), which waits for `ocxo_warm` and
turns the outer oven on itself, as the Z3815A's waits, and which only
the temporary mode holds, there being no EFC control mode; `fine`,
whose fit leaves the interval's mean as it is (`0x4912a`), with its
readings at `0x102746`, after `loop_steering` (`0x48f62`);
`startup_pll` and `pll_normal`, whose readings neither mark a block
while the reference is questionable nor excuse one replaced by a wait,
`pll_normal`'s frequency tolerance 1e-7, where the 58503A's is 1e-8;
`holdover`, which sets the interval's mean as a full block clears the
hold causes, leaving it for a short one; `enter_holdover`, the
Z3805A's by the 58503A's reference states; and `pllp_task`, whose EFC
gain the switch word's bit 8 picks, -2.125e-12 a count clear and
-1.25e-12 set (`0x4b14c`), which enables the ES message as the loop
starts and updates the status summary where the 58503A's counts the EFC
control mode down.  Hand rows name by its role what the seeding left
unnamed: `status_summary_update` (`0x49f76`), the Z3805A's with an
antenna bit and a hardware alarm bit, which keeps `status_summary`
(`0x102c16`), the ES message's last field, and `alarm_hardware`
(`0x102c17`), which `:ALARm:HARDware?` returns; `alarm_hardware_inputs`
(`0x49f06`), the DUART's IP2, IP5 and IP4, whose signals, 19.6608 MHz,
10 MHz and PP2S, are **inferred** from the Z3815A's
`alarm_hardware_update`, which reads the same bits, and which, while
the loop is stopped, reads bit 5 of the D3 its caller leaves, the
hardware condition; `gps_leap_ack` (`0x4a980`), the 58503A's but that a
UT Plus takes `@@Bo`'s offset in a state of its own (`0x4aa06`), so that
`pll_leap_ack_state`'s states from `PLL_LEAP_ACK_MODE_SEND` on are one
higher; and power-up's flags, `first_satellite_logged` and
`gps_reference_logged` (`0x10282a`, `0x10282b`).

The GPS task and its prints the same way (`gps_task.c`,
`gps_oncore.c`, `gps_receiver.c`, `gps_reports.c`, `screen.c`), each a
base's but where its comment says otherwise: `gpsm_task`, the 58503A's
but for the poll monitor, the satellite view and its tries, a response
that differs sent again only three times in all, and `@@Bo`, which only
a UT Plus answers, waited for from no other engine (`0x50faa`);
`gps_response_match`, whose match kinds and verdicts are the Z3816A's
own (`oncore_match_kind`, its jump table at `0x563ce`;
`gps_match_result`): a kind for a message no answer is awaited for, one
for `@@Au`'s height, and `@@Bo`'s and the second `@@Ca`'s, `@@Ea`'s and
`@@Fa`'s after the 58503A's, its verdicts one higher; a GMT offset is
compared as it is first and a height matched by
`oncore_hold_heights_match` alone; `gps_receiver_status_update`, the
Z3815A's GPS reference but that position hold, a survey or
`gps.field_5c0` holds the position and `@@Bo`'s UTC offset must have
come where the time is UTC (`0x4f9d4` to `0x4f9f8`), a hand row giving
its prototype; `satellite_status_list`, the Z3815A's but for a list of
the satellites on a channel, which the satellite view takes; the Time
RAIM status, with `raim_monitor`'s record of the last alarm beside each
channel; the instrument state, by the engine's kind (`gps.engine`), its
`@@Gj` fields' names **inferred** from the labels and formats it prints
them with (`oncore_leap_status_fields`) and `@@Aq`'s modes named by
their strings (`oncore_atmosphere_correction`, its jump table at
`0x4cac0`); the command log's entry, by this image's six senders (its
jump table at `0x51512`); and the process monitor, its monitors' states
by the image's names for them ("monitoring", "wait-recover"; their
jump tables at `0x51b32` and `0x51ba6`).  `satellite_view_print`
(`0x4d3b2`) and the gatherer at `0x51f38`, which a hand row names
`satellite_view_gather`, type the satellite view (`satellite_view_state`):
the grid's cells, each the index of the character it prints as
(`satellite_view_cell`, `satellite_view_characters` at `0x524e6`), a
used satellite's by its level, a VP's by `satellite_view_vp_levels`
(`0x524f6`), and for each hour of the day the range of satellites
used, the mean of those tracked but not used and the Doppler ranges
seen.  Hand rows place what the task reaches: `gps_command_message`
(`0x101647`), `gps_script_message` (`0x56726`), `gps_reference_last_state`
(`0x102206`), and the two cells `gpsm_task` clears as it starts and
nothing else here reads, `status_snapshots_frozen` and
`status_snapshot_last_time` (`0x101ad4`, `0x101ad6`).

The rest the same way, each a base's but where its comment says
otherwise: the DUART's self-test, its counter test and the loopback
tests' receives, the 58503A's; channel B's interrupts, which nothing
here enables, the image's own, `duartb_isr` (`0x2db42`), which drains
the receiver into `duartb_receive_errors` (`0x1036a0`), and
`duartb_transmit_interrupt` (`0x2dbd2`), which masks it in the shadow
alone; `duart_early_init` (`0x2dd64`), the reset code's, the
Z3815A's but for how it sets `selftest.uart`;
`system_init`, the Z3815A's but that it reads the calibration block
last (`0x22e66`), its warm start `warm_start` (`0x103d41`);
`primary_start`, `common/`'s with `duarta_init` before the kernel starts
(`0x22eb2`); `nv_restore`, the Z3815A's, from `nv_settings_defaults`
(`0x4018e`); `:STATus:PRESet`'s hook, whose Hardware enables and filter
have bits 13 and 14 and which sets the registers as from the start-up's
source, 2; the parameter record's read and `:SER1:PRESet`'s action, the
SCI's settings alone, the read saving no defaults; `ps` and `s_rep`, as
the Z3815A's; `diag_words_define`, over the image's own table,
`diag_words` (`0x2c86c`, `diag_word_entry`); the self-test's execution,
`lamp_test`, which writes the latch only while `:DIAGnostic:TMODe:STATe`
is off (in `leds.c`, beside the latch byte it writes), and
`selftest_gps`, whose result is an eight-channel engine's throughout
(`selftest_gps_failure`); `es_build` (`0x23bbc`) and `timecode_update`,
the Z3805A's but for the time zone and three more status bits, the ES
message sent while the time code is continuous, not on even seconds,
and the checksum's CR LF; `qspi_queue_setup`, the Z3815A's but for
device 0, the Z3805A's `QSPI_UNUSED_36_BIT`, and device 3, three more
12-bit words (`qspi_device`); and `psos_config_init`, from
`io_table_defaults` (`0x58670`), and `console_read`, the Z3815A's.
`installer::0x103ae6`, which the seeding named
`installer_duartb_baud_from_settings`, is a switch inside
`installer_sci_reconfigure`, and `installer_duarta_drain`'s one branch,
`installer::0x103d80`, is a branch inside `installer_console_write_polled`
to its loop, as the Z3815A's is: `seed_names.py`'s
`DROPPED_FUNCTIONS_Z3816A` drops both, as `DROPPED_FUNCTIONS_Z3815A` does
the Z3815A's.  `gps_antenna_sense`'s values are named undercurrent and
overcurrent, `@@Ea`'s byte's and the self-test word's high byte's bits
7 and 6, by the GT and UT Oncore User's Guide (Motorola TRM0003 rev 3.2,
pp. 6.19 and 6.43), which the UT Plus is assumed to follow, and
`@@Gj`'s record's fields by the M12+ User's Guide rev 6.X 09FEB05
(pp. 152 to 153), whose layout in the UT Plus is **inferred**; neither
guide is in `third_party/`.

The 1PPS monitors are now copied and named by this image's own code:
the seeding's corrected pairing
(`z3816a-4001.md`, "The base") had put the 58503A's
`internal_pps_disabled` and `gps_pps_unset_flag` on `0x103dd4`, which
is `es_length`, the ES message's length, which the time code's builder
sets (`0x23bd6`, `0x23cd6`, `0x23dc2`) and `es_schedule` sends
`es_message` (`0x103d98`) by (`0x24256`, `0x24294`).  The internal
1PPS's `internal_pps_disabled` is `0x1023b4`, which
`internal_pps_monitor_reset` clears first (`0x33c36`) and
`internal_pps_check` tests (`0x33cac`); the GPS 1PPS monitor has none of
the 58503A's `gps_pps_unset_flag`: its `gps_pps_monitor_reset`
(`0x33ab6`) and `gps_pps_check` (`0x33ad0`) are the Z3805A's.  Hand rows
place `gps_pps_last_count`, `gps_pps_gate` and `internal_pps_last_count`
by the checks' base registers (`0x33ad4`, `0x33ada`, `0x33c4e`), and
`outer_oven_enabled` (`0x10222b`), `led_alarm` (`0x102536`) and
`diag_tmode_data` (`0x10222e`) by `pps_monitors_reset`'s and the lamps'
references.

The copies' ROM pointers were audited, report-only, as the Z3817A's
(`z3817a-3752.md`): each hexadecimal ROM literal in the folder's C and
each absolute ROM operand of a copied function against its base's,
which must point at the same kind of object, a string at the same text.
One was wrong: `sci_gets` reported a read error with the 58503A's text,
"DRTB receiver error", where the image's is "SCI receiver error
ocurred" (`0x2e8ae`, `0x2f3dc`).  The rest of what it lists are the
image's own values (the model, the tag "S2" and the task name "sci"),
pointers at labels the seeding leaves unplaced here (`revision_text`,
`0x22ff8`; `fpga_bit_table`, `0x44c56`; the process states' " RUN" at
`0x5821e`) or `SCPI_CONSOLE_PORT` (`0x392da`), 8 bytes before the
port's prompt text as the 58503A's is, each the same kind of object as
the base's.

### Joining `common/`

The join made the image the sixth to share `common/`, its export taking
`rewritten=third_party/firmware/rewritten/common` before its own folder
(`z3816a-4001.md`, "The export and the checks"),
by `rewrite.md`'s "Shared C".  First
each function of `common/` that the image lacks or whose code it
changes went back to a copy in each of the five reported images' own C
(rule 6), three: `scpi_query_DIAGnostic_GPSystem_TIME`, which passes
this image's `gps_time_local_get` a second pointer, for the fraction,
and leaves it unread (`0x3a7e8`); `satellite_elevation_azimuth`, whose
cell holds a Doppler here
(`z3816a-4001.md`, "Types"); and `diag_pr_1pps`, a console word
the image has not: the same code is its word `pr_satview`
(`diag_pr_satview`, `0x2b7c2`), which has the GPS task print by the
code the others' `pr_1pps` gives it, 0x14.

Then the image's own folder dropped every copy of what `common/`
defines, the files copied whole from it (`installer/installer_os.c`,
`scpi_convert.c`, `math.c`, `stdlib.c`, `spool.c` and the rest) with
them, and kept the bodies of the status register's wrappers, which
each image keeps beside `common/`'s (`cpu.c`,
`installer/installer_cpu.c`).  Its names gave `common/`'s C what it
names here (hand rows), the RAM and ROM its code reaches that the
seeding had left unplaced, each by the image's references:
`atexit_functions` and the installer's, the `diag_leapsec` arguments,
`led_active` and `led_enabled`, the ROBin cells, `spoo_message` and
`spoo_receive_error` and the installer's, `installer_task_console`,
and `scpi_group_cells` (`0x10265a`), six words here
(`scpi_group_cells_fields`).  `gps_position_get` (`0x5537a`) gives a
`bool`, as `common/`'s callers take it, a hand row giving its
prototype, and `check-layout.c` checks `duart_shadow_registers`' `csrb`,
which `duarta_init` clears (`0x2dde2` on).

The functions the Z3817A's join had sent back from `common/` to each
image's own C (`firmware-z3817a-3752-waves.md`, "Joining `common/`")
are not `common/`'s, so the image has its own copies, the 58503A's with every
address its comments cite the Z3816A's: the hex DAC's writes and their
console words, the interpolator's calibration and its self-test, the
counter's raw read and offset, whose preset is `0x555555` here as the
58503A's, the DAC searches, the FPGA's programming and its verifies,
holdover's TI statistic, the log's page-free entry and flush, `*OPC?`,
and the handlers of `:DIAGnostic:SER1:EGResponse`,
`:DIAGnostic:ROSCillator:TCOefficient`, the PIN1 output,
`:GPS:INITial:POSition` and `:ROSCillator:HOLDover:HYSTeresis`; with
them `scpi_unsupported.c`, the handlers of headers the image answers as
unsupported, the 58503A's.  `selftest_run_all` and
`selftest_run_all_counted` (`0x27950`, `0x27970`) run `selftest_list`
(`0x281b6`, a hand row), `selftest_table`'s entries 1 to 11, eleven
tests as the 58503A's.  `timecode_init` (`0x24070`) is the Z3805A's,
and clears the ES message's cells too.
