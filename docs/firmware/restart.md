# Restarting

Addresses are the Z3816A 4001's, and in "The watchdog" the Z3801A
3543's, unless another image is named.  Routines and labels are named
as in each image's `names.tsv`; the tables give each image's address
for them (`make check-address-tables`).

The image has one way to restart the processor from software: `trap
#12`, whose handler at `0x24b28` (vector 44 of the ROM table at
`0x20000`) masks interrupts, runs `shutdown` -- which turns off
the GPT and QSM interrupt sources at `0xfff920` and `0xfffc1a` to
`0xfffc1f`, clears SCCR1 so the SCI stops, and calls `duart_stop` --
then executes the `RESET` instruction, reloads the VBR and the stack
pointer (`0x20000`), and jumps through the primary's own reset vector
(`0x20004`) to its reset code at `0x2466e`.  It does not go through
the boot ROM's vector at address 4, so the boot code at `0x550`, and
the flash checksums it runs, are skipped.  RSR then shows SYS alone.

Every primary's `trap #12` handler has that shape; the shutdown
routine also stops the PIT (PICR to `0x0042`) and disables both DUART
channels.  `trap #11` masks and shuts down the same way and then jumps
through the boot ROM's vector 43:

| Image | `trap #11` | `trap #12` | Shutdown | Primary reset code |
| ----- | ---------- | ---------- | -------- | ------------------ |
| Z3801A 3543 | `0x1467c` | `0x1468c` | `0x120aa` | `0x141d2` |
| Z3805A 3543B | `0x14974` | `0x14984` | `0x120aa` | `0x144ca` |
| 58503A 3633 | `0x14856` | `0x14866` | `0x12166` | `0x143bc` |
| 58503A 3704 | `0x149ce` | `0x149de` | `0x121f0` | `0x14534` |
| Z3816A 4001 | `0x24b18` | `0x24b28` | `0x22172` | `0x2466e` |
| Z3815A 4010 | `0x24fe0` | `0x24ff0` | `0x22204` | `0x24b36` |
| 58503B 1.01.04 | `0x24a4a` | `0x24a5a` | `0x22246` | `0x245ac` |
| Z3805A 1.01.03 | `0x14cba` | `0x14cca` | `0x1221c` | `0x14820` |
| Z3817A 3752 | `0x24972` | `0x24982` | `0x221ec` | `0x244d8` |

The 58503B's, the Z3805A 1.01.03's and the Z3817A's handlers read the
two entries through the VBR's value in A0 (`movea.l (A0),A7`); the others
read them at their absolute addresses.

<!-- address_tables.py shutdown duart_stop -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `shutdown` | `0x121f0` | `0x22246` | `0x120aa` | `0x1221c` | `0x120aa` | `0x22204` | `0x22172` | `0x221ec` |
| `duart_stop` | `0x1ea30` | `0x2d582` | `0x1e8c4` | `0x1edb2` | `0x1ebbc` | `0x2f30a` | `0x2dc72` | `0x2db00` |
<!-- end address_tables.py -->

The reset code clears RAM above a preserved region, `preserved_region`, and
restores it -- the τ block, the loop block, the health records -- only
when four things hold: the region's checksum is good, RSR shows
neither an external nor a power-up reset (`RSR & 0xc0` is zero; a
software, halt-monitor or loss-of-clock reset passes), the flag word at
`0x100002` is 1, and, in every image but the Z3801A's and the Z3805A
3543B's, a settings byte, `nv_settings_defaulted`, is clear (3633's `0x102270`;
each tested just after the first read of RSR).  The settings byte records that the
last start-up found neither EEPROM settings record good: the Z3816A's
loader, `nv_restore`, clears it (`0x42098`), reads the record at
`nv_records` and then the second, rewriting the first from the second
when only the second is good, and sets the byte (`0x420c2`) only when
both fail and the ROM defaults (`nv_settings_defaults`) are loaded;
each of the other images clears and sets its byte the same way beside
its `nv_records` load (3633 `0x324f0`, `0x3251a`; 3704 `0x327b2`,
`0x327dc`; Z3815A `0x46f14`, `0x46f3e`; 58503B `0x42aae`, `0x42ada`;
Z3805A 1.01.03 `0x34718`, `0x34742`; Z3817A `0x4362a`, `0x43654`).
So after a start-up that lost its settings, the next restart is cold
too.  With the checksum good and the flag 0, a second branch loads the
ROM defaults; in those images that branch
also requires RSR to be exactly SYS, which `RESET` gives.  Anything else is a cold start, which also
pulses PE6, the FPGA's PROGRAM line (`0x22e30`; `outputs.md`, "The FPGA
bitstreams").  The checksum is an 8-bit sum stored as sum and
complement, so a zeroed region fails it.  So `:SYSTem:PRESet`, which
clears the flag, restarts into the defaults, and `:SYSTem:PON`, which
zeroes the region, restarts cold.  No console word reaches `trap #12`.

Measured on the bench 58503A (58503-60001 Rev C, 3704), on 2026-11-21,
over the BDM header J12
(`../hardware-investigations.md` item 7, "Measured, resets on the
58503A"): after an external reset RSR read `0x80`, EXT alone, and
`warm_start` (`structures.md`) `0x00`, a cold start, and
the receiver's log recorded `Power on`; after a watchdog reset RSR
read `0x20`, SW alone, and `warm_start` `0x01`, a warm start, logged
`Re-boot`, with the region's first four bytes `93 6c 00 01`, its
checksum and the flag word 1; after a power-up RSR read `0x40`, POW
alone, a cold start, logged `Power on`.  RSR holds only the last
reset's source: SW alone after a watchdog reset that followed an
external one.

Two actions reach it, and the SCPI handlers that name them, through
six-byte action entries at `0x44c9a` to `0x44cb2` (a word and a
function; see below), are:

| Command | Handler | Action | What it does first |
| ------- | ------- | ------ | ------------------ |
| `:SYSTem:PON` | `FUN_0003ff52`, list `scpi_action_SYSTem_PON` | `power_on_reset` | zeroes the whole region `0x100000` to `0x100c3b` that a warm restart would restore -- the loop state, the health records, the τ block -- so the restart loads the defaults, as a power-up does |
| `:SYSTem:PRESet` | `FUN_0003ff78`, list `scpi_action_SYSTem_PRESet` | `nv_clear_and_reset` | writes two settings records to the EEPROM at `nv_records` (`clear_nv`, twice through `nv_slot_erase` and `eeprom_write_byte`), clears the flag word at `0x100002` and recomputes the region's checksum into `0x100000` |

A handler posts one entry, not a list: `pllc_request_b` sends its
address, an index and a value to the `pllc` queue (id in
`pllc_exchange`), and the loop task checks it in
`validate_or_doaction`, as its messages name it
(`pll_scpi: validate_or_doaction()`).  The entry's first byte is a type
and its second the largest index it takes (`setup index > max index`
otherwise).  Type 2, an action, calls the entry's function with the
index and the value.  Type 0 is a numeric parameter record -- the
records the `:DIAGnostic:ROSCillator:TCOefficient` and antenna-delay
setters name are of this type -- which `validate_num` passes to the validator at `+0x0e`, up to four values when `+0x26` is
2 or 3 (`too many in multiple`), and which `finish_scpi_cmd`
(`0x46a54` on) then stores into the cells at `+0x16`, calls `+0x12`
and calls the setter at `+0x1a`.  Type 1, `toggle_change`,
takes a value no larger than `+0x06` and marks a
change when it differs from the current one in the table at `+0x0c`.
Type 3 does nothing, and any other is `unknown structure type`.
`pllc_request_c` posts a record as `pllc_request_b` posts an entry,
both through `request_and_wait`, which then waits for event `0x20`.
The loop task's drain, `pll_scpi_receive`, run once a pass at the end of its loop
(`0x4b5ee`), takes one message, handles it and sends that event to
the waiting task (`pll_scpi_waiting_task`); while the count
`pll_scpi_signal_delay` is nonzero it instead counts it down a pass at a time and takes no
message, so an action that sets it -- a manual holdover's start
(`holdover_initiate`), bit 5's (`temporary_hold_set`) -- holds its sender, and the queue
behind it, for that many passes.  Every
entry from `0x44c70` to `0x44cb2` is type 2.  The `:GPS:POSition`
handler `FUN_0003c268` posts `scpi_action_SOURce_GPSystem_POSition`,
the entry six bytes before `:SYSTem:PON`'s, whose function is
`douglas_finish_request`.  `PON` is a keyword of the
Z3816A image (`0x5a280`), both 58503A images (`console.md`, "The
58503A image"), the Z3815A's, the 58503B's, the Z3805A 1.01.03's and
the Z3817A's (`../scpi/`); the Z3801A's image has the same `:SYSTem:PRESet` action,
`nv_clear_and_reset` (`0x2f66a` passes its list,
`scpi_action_SYSTem_PRESet`), and no `PON`, nor has the Z3805A
3543B's.  Owners report that newer firmware accepts `:SYSTem:PON` and
older refuses it, which matches: on 2026-09-27 the bench Z3801A (3543)
and Z3805A (3543B) both refused it.

<!-- address_tables.py preserved_region nv_settings_defaulted nv_records nv_restore nv_settings_defaults warm_start scpi_action_SYSTem_PON power_on_reset scpi_action_SYSTem_PRESet nv_clear_and_reset clear_nv nv_slot_erase eeprom_write_byte pllc_request_b pllc_exchange validate_or_doaction validate_num toggle_change pllc_request_c request_and_wait pll_scpi_receive pll_scpi_waiting_task pll_scpi_signal_delay holdover_initiate temporary_hold_set scpi_action_SOURce_GPSystem_POSition douglas_finish_request -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `preserved_region` | `0x100000` | `0x100000` | `0x100000` | `0x100000` | `0x100000` | `0x100000` | `0x100000` | `0x100000` |
| `nv_settings_defaulted` | `0x102276` | `0x1029b4` | -- | `0x102a16` | -- | `0x102652` | `0x10262c` | `0x1024b0` |
| `nv_records` | `0x4000c0` | `0x4000c0` | `0x4000c0` | `0x4000c0` | `0x4000c0` | `0x4000c0` | `0x4000c0` | `0x4000c0` |
| `nv_restore` | `0x32796` | `0x42a8c` | `0x31630` | `0x346fc` | `0x3282c` | `0x46ef8` | `0x4207c` | `0x4360e` |
| `nv_settings_defaults` | -- | `0x407d2` | `0x2f860` | `0x323c2` | `0x30966` | `0x44cb8` | `0x4018e` | `0x4146e` |
| `warm_start` | `0x1039af` | -- | `0x10365b` | -- | `0x1037df` | `0x104355` | `0x103d41` | `0x103ea1` |
| `scpi_action_SYSTem_PON` | `0x413fa` | `0x45afc` | -- | `0x413aa` | -- | `0x49f00` | `0x44ca0` | `0x45dc0` |
| `power_on_reset` | `0x45e94` | `0x4ae3e` | -- | `0x4675e` | -- | `0x4f528` | `0x496f8` | `0x4b200` |
| `scpi_action_SYSTem_PRESet` | `0x41400` | `0x45b08` | `0x41392` | `0x413b6` | `0x41360` | `0x49f06` | `0x44ca6` | `0x45dc6` |
| `nv_clear_and_reset` | `0x45e66` | `0x4ae10` | `0x45cca` | `0x46730` | `0x45c92` | `0x4f4fa` | `0x496ca` | `0x4b1d2` |
| `clear_nv` | `0x32784` | `0x42a7a` | `0x3161e` | `0x346ea` | `0x3281a` | `0x46ee6` | `0x4206a` | `0x435fc` |
| `nv_slot_erase` | `0x32758` | `0x42a44` | `0x315f8` | `0x346be` | `0x327f4` | `0x46eba` | `0x4203e` | `0x435d0` |
| `eeprom_write_byte` | `0x31018` | `0x411e6` | `0x2ffb0` | `0x32e60` | `0x31128` | `0x45608` | `0x408fe` | `0x41de8` |
| `pllc_request_b` | `0x292ea` | `0x38c0e` | `0x28dba` | `0x2a71c` | `0x29ef6` | `0x3c902` | `0x39524` | `0x39b64` |
| `pllc_exchange` | `0x1039d8` | `0x104492` | `0x103680` | `0x1047f2` | `0x103804` | `0x104382` | `0x103d6a` | `0x103ece` |
| `validate_or_doaction` | `0x42d3a` | `0x47bca` | `0x42d2e` | `0x434f2` | `0x42d02` | `0x4c046` | `0x46652` | `0x47e8c` |
| `validate_num` | `0x42c48` | `0x47ad8` | `0x42c3c` | `0x43400` | `0x42c10` | `0x4bf54` | `0x46560` | `0x47d9a` |
| `toggle_change` | `0x42bfc` | `0x47a8c` | `0x42bf0` | `0x433b4` | `0x42bc4` | `0x4bf08` | `0x46514` | `0x47d4e` |
| `pllc_request_c` | `0x29318` | `0x38c3c` | `0x28de8` | `0x2a74a` | `0x29f24` | `0x3c930` | `0x39552` | `0x39b92` |
| `request_and_wait` | `0x29272` | `0x38b96` | `0x28d42` | `0x2a6a4` | `0x29e7e` | `0x3c88a` | `0x394ac` | `0x39aec` |
| `pll_scpi_receive` | `0x4339c` | `0x48270` | `0x4336c` | `0x43b98` | `0x43340` | `0x4c6ba` | `0x46cc8` | `0x48518` |
| `pll_scpi_waiting_task` | `0x10232a` | `0x102a74` | `0x102010` | `0x102ad6` | `0x102018` | `0x102722` | `0x1026e2` | `0x10255c` |
| `pll_scpi_signal_delay` | `0x102871` | `0x1032bf` | `0x102545` | `0x103323` | `0x10254f` | `0x102c71` | `0x102c21` | `0x102a97` |
| `holdover_initiate` | `0x45c76` | `0x4ac20` | `0x45ae2` | `0x4653e` | `0x45aaa` | `0x4f308` | `0x494da` | `0x4afe2` |
| `temporary_hold_set` | `0x45cbc` | `0x4ac66` | `0x45b28` | `0x46584` | `0x45af0` | `0x4f34e` | `0x49520` | `0x4b028` |
| `scpi_action_SOURce_GPSystem_POSition` | `0x413f4` | `0x45af6` | `0x4138c` | `0x413a4` | `0x4135a` | `0x49efa` | `0x44c9a` | `0x45dba` |
| `douglas_finish_request` | `0x46560` | `0x4b604` | `0x463a0` | `0x46ed6` | `0x46368` | `0x4fc9e` | `0x49da2` | `0x4b8ce` |
<!-- end address_tables.py -->

Owners report that `*TST?` also restarts the receiver, with a minute
of GPS reacquisition after it.  It restarts the loop, not the
processor.  A node's handler pointer sits at byte 18 of its record, so
its node (`0x5cb36`) names `FUN_00039aa8`, which posts the entry
`scpi_action_self_test` -- `selftest_request` -- to the `pllc` queue
(id in `pllc_exchange`, created at `0x23204`) that the loop task
drains through `pll_scpi_receive`, and replies with the word at `0x100eae`.  The entry
sets a request flag, `selftest_requested`, and stores the argument in
`selftest_number`; the loop task's pass sees the flag (`0x4b25c`) and moves
the stage byte to 7, `diag`.  That stage, `gps_diag_sequence`, is a
sub-state machine at `0x102850`: it sends the GPS task a reset and
waits up to thirty passes for its acknowledgment (`Error in DIAG GPS
RST ack`, `0x4b806`, otherwise), sends a test message and waits for
that (`Error in DIAG GPS TST ack`, `0x4b822`), records the results at
`0x100e88`, runs `interval_wait_reading`, and in its last state
compiles the self-test result with `selftest_run`, clears the flag and
returns 1.  On that return the loop task runs `pll_restart`: loop state cleared,
events 0x2f and 0x35 posted, and the stage byte set to 1, `powerup`
(`0x4b016`).  So `*TST?` resets the GPS engine and sends the receiver
back through warm-up, coarse and fine acquisition -- the "reboot"
owners see; the loop block, the τ block and the aging fit stay in RAM,
and RSR is untouched.

`:SYSTem:LANGuage "INSTALL"` takes a different exit: `enter_installer`
executes `trap #11`, whose handler at `0x24b18` masks interrupts, runs
the same `shutdown`, and jumps through vector 43 of the table at
address 0 -- the boot ROM's own table, not the one at `0x20000` --
which enters the installer in the low half of the image.  Those
addresses are the Z3816A's; the Z3801A, Z3805A and 58503A images put
the primary's table at `0x10000` (Z3801A trap #11 handler `0x1467c`).
"The installer" below has the rest.

<!-- address_tables.py scpi_action_self_test selftest_request selftest_requested selftest_number gps_diag_sequence interval_wait_reading selftest_run pll_restart enter_installer -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `scpi_action_self_test` | `0x413e2` | `0x45ae4` | `0x4137a` | `0x41392` | `0x41348` | `0x49ee8` | `0x44c88` | `0x45da8` |
| `selftest_request` | `0x4651e` | `0x4b5ba` | `0x4635e` | `0x46e8c` | `0x46326` | `0x4fc5c` | `0x49d60` | `0x4b88c` |
| `selftest_requested` | `0x1028b1` | `0x1032fb` | `0x102583` | `0x10335f` | `0x10258d` | `0x102cb1` | `0x102c61` | `0x102ad3` |
| `selftest_number` | `0x1028b4` | `0x1032fe` | `0x102586` | `0x103362` | `0x102590` | `0x102cb4` | `0x102c64` | `0x102ad6` |
| `gps_diag_sequence` | `0x473c6` | `0x4c4c6` | `0x471c6` | `0x47bfc` | `0x471fc` | `0x5093a` | `0x4ad3e` | `0x4c78e` |
| `interval_wait_reading` | `0x45272` | `0x4a274` | `0x45174` | `0x45b92` | `0x4513c` | `0x4e7ba` | `0x48b62` | `0x4a490` |
| `selftest_run` | `0x18bde` | `0x28cd2` | `0x1877c` | `0x18f44` | `0x18a74` | `0x29218` | `0x28c56` | `0x28982` |
| `pll_restart` | `0x47644` | `0x4c790` | `0x47430` | `0x47f06` | `0x47466` | `0x50c34` | `0x4afb6` | `0x4ca66` |
| `enter_installer` | `0x130da` | `0x230c2` | `0x12f2c` | `0x1308e` | `0x12f2c` | `0x230d2` | `0x23036` | `0x230c2` |
<!-- end address_tables.py -->

The monitoring path never sends `:SYSTem:PRESet`, `:SYSTem:PON` or
`:SYSTem:LANGuage`; the generic query paths send them only when given
them.  The command table includes `:SYSTem:PON` as `system_pon` so
that `docs/commands.md` shows it.

`smartclock-cli flash` enters the installer to program flash, and
`read-memory` enters it only as a fallback way back from the console;
the daemon calls neither.

## The watchdog

The software watchdog is on (SYPCR `0xcc`) and, after start-up, is
serviced in one place: `watchdog_report`, a routine of the `hmon`
task, priority 200, the highest of the application's tasks (3633's
`0x2345a`; each image's only SWSR writes outside its start-up code).  The
PIT, 1024 ticks a second, signals `hmon` every ten ticks, and every
112 of those, about 1.1 s, the routine checks heartbeat bytes the
clock, GPS, loop, monitor and spool tasks set (Z3801A block
`0x1009b0`).  All healthy, it resets a countdown to 8; otherwise it
prints `watchdog:` and counts down, and it writes SWSR only while the
count is above zero.  So the kicks stop about nine seconds after a
task stops reporting, and the hardware resets the unit 8 s after the
last: SYPCR `0xcc` sets SWE, SWP (÷ 512) and SWT 00, a ratio of 2¹⁸
(MC68331UM table 4-4), and the time-out is that ratio over the EXTAL
frequency, 32.768 kHz (`README.md`, SYNCR; PITR `0x0008` gives the
1024 ticks a second above at the same reference).  Every image writes
the same SYPCR and PITR.  On the bench 58503A the time-out measured
about 8 s: every image's SIMCR, `0x014a`, leaves FRZSW clear, so the
watchdog counts on while the CPU is in background mode (MC68331UM
D.3.1), and halted over J12 on 2026-11-21 the CPU reset itself about
8 s into the halt (`../hardware-investigations.md` item 7).  That reset goes through the boot code and its checksums, and
with the region good and the flag set it is a warm start, which writes
the pending exception, fatal message or `Watchdog timeout: clk ... gps
... mon ... pll ... spl ...` to the EEPROM log, `eeprom_reset_records`
(`0x23afc`); a `:SYSTem:PRESet` or `PON` restart clears those records
unlogged.

An exception no handler takes prints `<task>: <name>: PC = ..., SR =
...` and `RESET to recover.` and spins with interrupts masked, which
starves `hmon` and so ends in the watchdog.  The console installs its
own handler (`console_exception_hook`), which prints the exception and returns to the
prompt.

On the bench 58503A, a halt asked for over J12 while background mode
was off -- the CPU having come out of reset with BKPT high -- was
taken as a breakpoint exception, vector 12 (MC68331UM 5.10.2.2.1):
on 2026-11-20 the EEPROM's reset records (`eeprom_reset_records`,
`58503a-3704.md`) gained three `Exception: ROOT, vector 2030, PC =
...` entries, format/vector word `0x2030`, frame format 2 and vector
offset `0x030`, and the log recorded each restart as `Re-boot`
(`../hardware-investigations.md` item 7).  The firmware crashes, and
it is not the watchdog that restarts it: RSR after the restart, read
on 2026-11-21, was `0x10`, HLT alone, a halt-monitor reset
(MC68331UM D.3.4, 4.2.8).

The console word `n crash` is the same code in every image, a jump
table on n from 0 to 4 (Z3801A `0x1bd84`; above 4 it does nothing):
0 writes to unmapped `0x700000`, 1 writes a long to an odd address, 2
divides by zero, 3 computes 3.0 − 3.0 and then 0.0 / 0.0 in the
floating-point library (`softfloat.md`), and 4 calls the fatal routine,
`fatal_error`, with `Force crash from pforth`.  The fatal routine
records the message and, with `kernel_running` set, prints
`FATAL ERROR:` and `RESET to recover.` and sets the interrupt mask to
4 (`set_interrupt_mask`); then it spins.  The library's
invalid-operation trap, which the start-up code enables (`0x7480` into
`float_control`, at `0x1463e`), sends 3's 0.0 / 0.0 through
`float_exception_report`, which names it `fp operand error: `, and
`fatal_error_with_code` to the same fatal routine.

On the bench Z3801A (3543-A, 2026-10-10) `8 crash` returned to the
prompt, and `0 crash` and `4 crash` each restarted the unit: the port
answered `scpi > ` about 9 s after `4 crash`, and the log gained
`Re-boot` each time.  Its second log (`:DIAGnostic:SLOG:READ:ALL?`)
holds what the warm starts recorded: `Exception: p4th, vector C008, PC
= 0001BDB6, SR = 0010, addr = 00700000` for `0 crash`, a bus error
inside `crash`, and `Force crash from pforth, p4th` for each `4
crash`.

Both end in the watchdog.  An exception no handler claims reaches the
common entry (`0x11924`, every vector the Z3801A's table at `0x10000`
names): it asks for the current task's handler (`exception_hook_get`: the
task's record at +0x82 when `exception_hook_per_task` is set, else the
default, `exception_hook`), and with none records the exception in
`last_exception`, prints it when `debug_enabled` is set, sets the interrupt mask to 7 (`0x11a1a`)
and spins.  With the PIT shut out, `hmon` never runs again, so the
watchdog fires within 8 s of the last kick -- not after the nine-second
countdown a task that stops reporting would cost.  The console's
handler did not claim `0 crash`'s bus error.  The logged `SR = 0010`
has the supervisor bit clear: the console task runs in user mode, so
the fatal routine's `move.w d1,sr` (`0x13394`, in `set_interrupt_mask`) is a
privilege violation and takes the same path -- which fits `4 crash`
restarting as fast as `0 crash`, though the violation itself was not
seen: the warm start logged the fatal message, and the SIM registers,
RSR among them, read as zeros through the console.
The console is its own task, `p4th`, created at priority 50 in every
image (`console_task_create`, a pSOS `t_create` through `trap #3`,
from the Z3816A's `0x23138`), below every task whose heartbeat `hmon` checks -- in the
Z3816A `spoo` 75, `gpsm` 100, `klok` 150, `pllp` 175 and `hmon` 200
(`0x2321a` to `0x23288`, `spoo_task_create`, `klok_task_create`); with the mask raised,
their priority does not save them.
`master_reset` sends the GPS engine `Cf` in every image (see
`console.md`, "Resetting the GPS engine from the console"), and `clear_nv`
invalidates both EEPROM settings records, the first step of
`:SYSTem:PRESet`, without restarting; the next start-up reloads and
rewrites the defaults.

What the settings records hold, in the Z3816A, is a table,
`nv_numeric_params`, of the parameter structures (above): 23 numeric
records, then from `nv_setting_params` 18 toggles.  `nv_save` packs
their cells into the record at `nv_records` (`Warning: Entire nv
register is being used` when they fill it), and `nv_load_slot` reads
them back at start-up.  The loop task saves after each structure a handler posts
(`0x46b06`, just after `finish_scpi_cmd`), so a setting is written to
the EEPROM when it is set.  `:DIAGnostic:SYSTem:PSTartup`, which makes
the root task start the console instead of SCPI, is the first toggle
(`scpi_param_DIAGnostic_SYSTem_PSTartup`, cell `0x102617`): it
survives a power cycle.

<!-- address_tables.py watchdog_report eeprom_reset_records console_exception_hook fatal_error kernel_running set_interrupt_mask float_control float_exception_report fatal_error_with_code exception_hook_get exception_hook_per_task exception_hook last_exception debug_enabled console_task_create spoo_task_create klok_task_create nv_numeric_params nv_setting_params nv_save nv_load_slot scpi_param_DIAGnostic_SYSTem_PSTartup -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `watchdog_report` | `0x2369e` | `0x32eaa` | `0x2323e` | `0x249b0` | `0x2437a` | `0x36664` | `0x338a4` | `0x33a04` |
| `eeprom_reset_records` | `0x400200` | `0x400200` | `0x4001c0` | `0x400200` | `0x4001c0` | `0x400200` | `0x400200` | `0x400200` |
| `console_exception_hook` | `0x18fc6` | `0x290cc` | `0x18b6a` | `0x1937a` | `0x18e62` | `0x29600` | `0x2903e` | `0x28d0c` |
| `fatal_error` | `0x1efea` | `0x2d8e2` | `0x1ee7e` | `0x1f3e8` | `0x1f176` | `0x2f8c4` | `0x2e266` | `0x2e512` |
| `kernel_running` | `0x1039ac` | `0x104462` | `0x103658` | `0x1047ca` | `0x1037dc` | `0x104352` | `0x103d3e` | `0x103e9e` |
| `set_interrupt_mask` | `0x13590` | `0x2358a` | `0x13378` | `0x134e0` | `0x13378` | `0x23584` | `0x23488` | `0x2351c` |
| `float_control` | `0x103a8e` | `0x104606` | `0x10372e` | `0x1048a6` | `0x1038b2` | `0x1044fe` | `0x103e1a` | `0x10404a` |
| `float_exception_report` | `0x14198` | `0x24210` | `0x13e36` | `0x14484` | `0x1412e` | `0x2479a` | `0x242d2` | `0x2413c` |
| `fatal_error_with_code` | `0x1ed70` | `0x2d668` | `0x1ec04` | `0x1f16e` | `0x1eefc` | `0x2f64a` | `0x2dfec` | `0x2e298` |
| `exception_hook_get` | `0x11a44` | `0x21a6e` | `0x118fe` | `0x11a44` | `0x118fe` | `0x21a38` | `0x219c6` | `0x21a44` |
| `exception_hook_per_task` | `0x1039a4` | `0x104432` | `0x103650` | `0x10479a` | `0x1037d4` | `0x10434a` | `0x103d36` | `0x103e96` |
| `exception_hook` | `0x1039a0` | `0x10442e` | `0x10364c` | `0x104796` | `0x1037d0` | `0x104346` | `0x103d32` | `0x103e92` |
| `last_exception` | `0x100b7e` | `0x100f0e` | `0x10099e` | `0x10101a` | `0x10099e` | `0x100c54` | `0x100bec` | `0x100ba0` |
| `debug_enabled` | `0x1039ad` | `0x104463` | `0x103659` | `0x1047cb` | `0x1037dd` | `0x104353` | `0x103d3f` | `0x103e9f` |
| `console_task_create` | `0x1afc0` | `0x2b0c6` | `0x1ab64` | `0x1b374` | `0x1ae5c` | `0x2b5fa` | `0x2b038` | `0x2ad06` |
| `spoo_task_create` | `0x1fa94` | `0x2f326` | `0x1fb5a` | `0x20dc2` | `0x20c96` | `0x31424` | `0x2fd36` | `0x2fd62` |
| `klok_task_create` | `0x109ae` | `0x209b0` | `0x109ae` | `0x109ae` | `0x109ae` | `0x209ae` | `0x209ae` | `0x209ae` |
| `nv_numeric_params` | `0x32d62` | `0x4308a` | `0x31b62` | `0x34cc8` | `0x32d5e` | `0x474c4` | `0x42648` | `0x43bda` |
| `nv_setting_params` | `0x32dbe` | `0x430e6` | `0x31bb6` | `0x34d24` | `0x32db2` | `0x47524` | `0x426a4` | `0x43c36` |
| `nv_save` | `0x328bc` | `0x42be4` | `0x3173e` | `0x34822` | `0x3293a` | `0x4701e` | `0x421a2` | `0x43734` |
| `nv_load_slot` | `0x32bc0` | `0x42ee8` | `0x319c6` | `0x34b26` | `0x32bc2` | `0x47322` | `0x424a6` | `0x43a38` |
| `scpi_param_DIAGnostic_SYSTem_PSTartup` | `0x33946` | `0x43c5e` | `0x32a16` | `0x35966` | `0x33c8a` | `0x48124` | `0x4314c` | `0x44780` |
<!-- end address_tables.py -->

## The installer

Read from every image; the bench check of entry and exit is below.

- *Where it lives.*  Below `0x10000` (Z3816A: `0x20000`), in flash the
  installer never erases or writes: the writable range runs from
  `0x10000` (Z3816A: `0x20000`) to `0x7ffff`.  Vector 43 (Z3801A
  `0xa58`) unpacks it into RAM and runs it there, a pSOS system of its
  own with its own SCPI parser, on the host port at the EEPROM's line
  settings (`eeprom_parameter_record`, checksum at +0), or 9600 8N1 if that record is
  bad.  The Oman installer can then override either with the byte at
  `0x302000`; see "The switch byte at `0x302000`".
- *Telling it apart.*  `*IDN?` names a place, not a revision: `Peru`
  on the Z3801A, `Oman` on 58503A 3633, `USA` on 3704 and the Z3816A;
  `:SYSTem:LANGuage?` always answers `INSTALL`.  The Z3815A's and
58503B's is `Vatican`.  Each name is the string before the installer's
`Copyright Hewlett-Packard Co.`, read from the unpacked image: the
record stream "Forced installer entry" describes, at `0x8000` to
`0x128ea` in those two images (`0x8000` to `0x128ce` in the Z3816A),
unpacked into `0x100400` to `0x10ac50`.
- *Which share one.*  Compared byte for byte below `0x10000` (the
  Z3816A, Z3815A, 58503B and Z3817A: `0x20000`): the Z3801A's and both
  Z3805As' are identical, the Z3817A's and 58503B's are identical, and
  the Z3815A's and 58503B's differ only in four bytes at
  `0x4000`, `55 55 aa aa` in the Z3815A where the 58503B's are erased,
  outside the record stream, so the two unpack to the same installer.
  The rest differ from each other: 3633 and 3704 share 37 % of their
  bytes, the Z3816A and Z3815A 70 %.  Unpacked, the Vatican installer
  holds the USA installer's strings but for its name, its code at
  addresses 28 bytes on.
- *Commands.*  `*IDN?`, `*CLS`, `:SYSTem:LANGuage`, `:SYSTem:ERRor?`,
  `:DIAGnostic:TEST? n` (0 summary, 1 checksum flags, 2 CPU, 3 RAM,
  4 DUART), `:DIAGnostic:ERASe`, `:DIAGnostic:ERASe?` (1 when the
  writable range is blank) and `:DIAGnostic:DOWNload "<S-record>"`,
  one Motorola S-record per command, checked record by record and
  refused outside the writable range.  As 097-59551-02, 4-15 and
  5-89 to 5-91.
- *Flash.*  Z3801A, Z3805A and 58503A: AM29F010s in word-interleaved
  pairs, labeled 1L, 1M, 2L and 2M (U12, U14, U11 and U13 on a
  58503A; their selects are measured, "The chip selects" below): the
  M part holds the even bytes and the L part the odd;
  pair 1 is `0x0`--`0x3ffff` and pair 2 `0x40000`--`0x7ffff`, the
  order that reproduces `third_party/firmware/images/58503a-3633.bin` and
  `58503a-3704.bin` from their chip dumps (`third_party/NOTICE`).  On
  the bench 58503A (58503-60001 Rev C), on 2026-11-21, the parts
  answered autoselect over J12 as AMD Am29F010s, manufacturer `0x01`
  and device `0x20` (Am29F010B data sheet, Table 3), with no sector
  protected (`../58503a-bdm.md`, "Programming the flash").
  `smartclock-cli join-chips` puts four dumps together that way and
  `split-chips` takes an image apart, whatever the bytes hold, and
  each then says what it finds rather than refusing: whose reset vector
  the image starts with, which boot checksum below holds, and, when
  neither does, which chips look swapped.  Lanes swapped within a pair
  keep the lane sums, since the stored sums swap with the bytes they
  cover, but byte-swap the reset vector; pairs swapped fail the sums.
  Nor do the lane sums notice bytes shifted by an even count within a
  bank, which keeps each byte in its lane.  Z3816A: an Intel-style
  part, one 16-bit wide.  Z3815A 4010: its code commands one part, 16
  bits wide, with Intel's command set (below), the part not
  identified.
- *Boot check.*  The AMD-flash reset code (`0x550`) sums each byte
  lane of each pair against the bytes at `0x3fffc` and `0x7fffc`.  A
  pass boots the primary; a failure stays in the installer.
  `LANG "PRIMARY"` re-runs the reset code, so a unit with a bad image
  comes back to the installer.  The Z3816A instead sums big-endian
  words from `0x20000` through `0x7fffc`, modulo 65536, against the
  word at `0x7fffe` (reset code `0x526`--`0x53a`).  The 58503B
  1.01.04 and the Z3815A 4010 carry the same routine, instruction for
  instruction, at `0x45e`.  Its erase handler
  starts at `0x20000` and erases three 128 KiB blocks.  Every
  image passes its own sums.
- *Erase and download (Peru installer, read).*  A command word goes
  to both parts of a pair at once, the command in both bytes, at the
  pair's base plus twice the parts' unlock addresses: `0xaaaa` and
  `0x5554` for pair 1, `0x4aaaa` and `0x45554` for pair 2, `0xaaaa`
  then `0x5555` written to them, then the command at the first.
  `:DIAGnostic:ERASe` (`installer_scpi_set_DIAGnostic_ERASe`,
  `0x107e6e`) masks interrupts (`installer_enter_supervisor_mode`),
  sends each pair erase setup, `0x8080`, unlocks it again and writes
  sector erase, `0x3030`, at each 32 KiB sector pair of the writable
  range: `0x10000` to `0x38000` in pair 1, sectors 0 and 1 kept, and
  `0x40000` to `0x78000` in pair 2; then restores the mask and polls
  the words at `0x10000` and `0x40000`, up to a million reads, until
  each byte of both shows DQ7 or DQ5 (`0xa000`, `0xa0`).  It makes the
  whole sequence up to five times and answers -200, Execution error,
  once the fifth is made, even when it succeeds (`quirks.md`).
  `:DIAGnostic:ERASe?` (`0x107f5c`) answers 1 when every word from
  `0x10000` to `0x7fffe` reads `0xffff`.  `:DIAGnostic:DOWNload`
  (`0x107cb8`) copies its string into its frame, takes `S1` to `S3`
  and `S7` to `S9` (4, 6 and 8 address digits; `S0` and `S5` it accepts
  and ignores, `S4` and `S6` it refuses, -222, as any other text),
  converts each pair of hex digits with `installer_strtol`, checks the
  ones' complement of their sum's low byte against the last pair and
  the count against the text's length, and programs the data a word at
  a time, high byte first, from the record's address, refusing,
  -222, an address outside `0x10000` to `0x7ffff`; an odd last byte is
  paired with `0xff`, which leaves its neighbor erased.  The word
  programmer, `installer_flash_program_word`, refuses an
  address outside that range, sends program, `0xa0a0`, writes the
  word, reads it back up to 100 times until it reads the word or both
  bytes show DQ5 (`0x2020`), up to five tries, then sends read/reset,
  `0xf0f0`, and answers -200 once the fifth try is made, as the erase
  does.  The command words are the AM29F010's (AMD's Am29F010B data sheet,
  `third_party/amd/Am29F010B.pdf`); the decompiled reading names the polled word at
  `0x40000` `_interpolator_calibration_init`, the primary's code that
  lies there.  The harness runs both to their end on a model of the
  parts' commands and status, comparing the flash's contents after
  (rewrite.md, "Hand-written C"; `harness.Flash`).
- *Erase and download (Vatican installer, read).*  The Z3815A 4010's
  writes a command in a word's low byte at the address it acts on:
  `0x50` clears the status register, `0x40` and then the word programs
  it, `0x20` and then `0xd0` erase the block, and `0xff` reads the
  array again; from a program or erase on, a read gives the status, bit
  7 set once done, bits 4 and 3 a program's errors, 5, 4 and 3 an
  erase's.  Each sets the output latch's bit 14 first and clears it
  after (`installer_latch_bits_set`).  `:DIAGnostic:ERASe` (`0x1080f8`)
  erases `0x20000`, `0x40000` and `0x60000` in turn
  (`installer_flash_erase_block`: up to 12900000 polls,
  five tries while an error shows), answering -200 at the first block
  that fails; `:DIAGnostic:ERASe?` (`0x108124`) reads from `0x20000`;
  `:DIAGnostic:DOWNload` (`0x107eca`) is the Peru installer's over
  `0x20000` to `0x7ffff`, its word programmer
  (`installer_flash_program_word`: up to 100 polls, five tries) answering -200 when the last try's status shows an error.
  The primary's `:DIAGnostic:TEST:FLASh?` erases and programs the block
  at `0x4000` through its own copies of the two in RAM, which its reset
  unpacks (`../records/firmware-z3815a-4010-waves.md`, "The function
  check").  The harness models the part
  (`harness.WordFlash`).

<!-- address_tables.py eeprom_parameter_record installer_flash_program_word installer_latch_bits_set installer_flash_erase_block -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `eeprom_parameter_record` | `0x400000` | `0x400000` | `0x400000` | `0x400000` | `0x400000` | `0x400000` | `0x400000` | `0x400000` |
| `installer_flash_program_word` | `installer::0x107cec` | `installer::0x107e3e` | `installer::0x107c18` | `installer::0x107c18` | `installer::0x107c18` | `installer::0x107e3e` | `installer::0x107e22` | `installer::0x107e3e` |
| `installer_latch_bits_set` | -- | `installer::0x100fbe` | -- | -- | -- | `installer::0x100fbe` | `installer::0x100fba` | `installer::0x100fbe` |
| `installer_flash_erase_block` | -- | `installer::0x108086` | -- | -- | -- | `installer::0x108086` | `installer::0x10806a` | `installer::0x108086` |
<!-- end address_tables.py -->

On 2026-09-28 the bench Z3801A was taken into the installer and back,
with queries only: `*IDN?` answered `Peru-A`, `:DIAGnostic:TEST? 1`
`+0,+0,+0`, `:DIAGnostic:ERASe?` `+0`, and after `"PRIMARY"` it came
back on 3543-A with its settings unchanged.

So a load interrupted part way that leaves invalid primary checksums
can be retried over the serial port, from the installer the next
power-up lands in.  Valid checksums do not show that the primary can
run or accept the command to enter INSTALL; that case is below.  A
dump written back a lane per part carries its own valid sums.
`:DIAGnostic:TEST? 1` names the failing lane, and the lane names the
part: the high byte of the lower bank is U14, measured ("The chip
selects", below).  Not established: how the new primary resets the
settings after an upgrade, which 097-59551-02 appendix C says it does.

## Forced installer entry with an unusable primary

The Z3801A 3543 and Z3805A 3543B reset paths are byte-for-byte
identical from `0x550` through `0x745`.  All 502 bytes were
disassembled: register setup, four flash lane checksum comparisons,
then the primary-vector loads at `0x738` and `0x73e` and jump at
`0x744`.  The failure branches enter the installer startup at
`0x746`.  The path has no switch input read, serial-break poll or
separate force-INSTALL test.  This does not establish what the board's
eight-position S1 does; on the 58503A it is the switch byte (below),
which no 58503A primary reads.

A separate entry in protected flash at `0xa58` is addressed by vector
43 at `0xac`.  It masks interrupts, resets VBR and SP, unpacks the
installer through `boot_unpack_installer`, copies its vectors to RAM
at `0x100000`, sets VBR there and jumps to `installer_entry`.  The
unpacker reads records from `installer_records`: an `S`, then records of a `C`, a 32-bit count, a
32-bit RAM destination and that many bytes inline, up to an `E` at
`0xb328`: 17 records, 42861 bytes in all, the length the unpacker
loads at `0xaa8` before the address.  So everything it copies comes from below `0x10000`, into
`0x100400`--`0x10aad2`.  This entry and unpacker are identical in the
two dumps.  The normal PRIMARY trap handler reaches this entry, but
the entry itself calls no PRIMARY code.

A running primary has one way there.  Each Z3801A, Z3805A and 58503A
primary contains a single `trap #11` instruction, and no primary
contains the word `0x0a58`:

| Image | SCPI task | Language byte | Call | `trap #11` |
| ----- | --------- | ------------- | ---- | ---------- |
| Z3801A 3543 | `0x28f0e` | `0x102c34` | `0x28ffa` | `0x12f2c` |
| Z3805A 3543B | `0x2a04a` | `0x102c62` | `0x2a136` | `0x12f2c` |
| 58503A 3633 | `0x2931a` | `0x102f66` | `0x2940c` to `0x13028` | `0x1304e` |
| 58503A 3704 | `0x293c2` | `0x102f76` | `0x294b4` to `0x130da` | `0x13100` |

The 58503A images have a second `0x4e4b` word (`0x29854`, `0x298fc`),
but it is inside the string `UNKNOWN`, not code.  In the Z3801A, the
SCPI task, `scpi_task`, runs the parser and, when the parser returns,
tests the language byte, `scpi_language`: 0 starts the pForth console (`console_init`), and 1
calls `enter_installer`, which executes `trap #11`.  The `:SYSTem:LANGuage` handler
`0x2f57a` sets the byte to 0 for `PFORTH` and 1 for `INSTALL`.  So
nothing in the primary diverts to the installer at startup, from an
EEPROM flag or anything else.  The installer is entered only when the
SCPI parser exits after `LANG "INSTALL"`, or when the reset code's
checksums fail.

The pForth console reaches the same `trap #11` without that command.
Its `execute` (Z3801A `0x19b90`: `movea.l (A6)+,A0`,
`movea.l (A0),A0`, `jsr (A0)`) calls the address held in the cell it
is given.  The operand of each call in the table above is such a cell:

| Image | Cell | Holds | Console phrase |
| ----- | ---- | ----- | -------------- |
| Z3801A 3543 | `0x28ffc` | `0x12f2c` | `167932 execute` |
| Z3805A 3543B | `0x2a138` | `0x12f2c` | `172344 execute` |
| 58503A 3633 | `0x2940e` | `0x13028` | `168974 execute` |
| 58503A 3704 | `0x294b6` | `0x130da` | `169142 execute` |

On 2026-09-28 the bench Z3801A (3542A01548, 3543-A) was taken this
way, at 19200 7O1: `:SYSTem:LANGuage "PFORTH"` gave the `p4th D > `
prompt, `167932 @ u.` printed `77612`, and `167932 execute` answered
`scpi > `, with `*IDN?` then `Peru-A` and `:SYSTem:LANGuage?`
`"INSTALL"`.  `:SYSTem:LANGuage "PRIMARY"` from there brought it back
on 3543-A in PRIMARY with an empty error queue, and its position,
elevation mask and antenna delay read back as before.  So this also
returns the port from the console to SCPI without a power cycle.  The
same day `smartclock-cli read-memory` took the bench Z3805A
(3625A01487, 3543B-A, 19200 8N1) out through its exit and back to
3543B-A in PRIMARY with an empty error queue.  The 58503A phrases have
not been tried.

The console is reached through `LANG "PFORTH"` from the SCPI parser
(see `console.md`, "Getting to it"), or at power-up, in place of the
parser, when `:DIAGnostic:SYSTem:PSTartup` has set the toggle that
starts it (above; `root_task` tests it at `0x131ca` and calls
`console_init` instead of `scpi_task_start`).  So it helps a primary
whose parser still runs, or one set to start the console before the
parser stopped working; either way the primary itself must start.

<!-- address_tables.py boot_unpack_installer installer_entry installer_records scpi_task scpi_language console_init -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `boot_unpack_installer` | `0xaa8` | `0x8f2` | `0xaa0` | `0xaa0` | `0xaa0` | `0x8f2` | `0x8bc` | `0x8f2` |
| `installer_entry` | `installer::0x10136c` | `installer::0x1013a6` | `installer::0x10135c` | `installer::0x10135c` | `installer::0x10135c` | `installer::0x1013a6` | `installer::0x1013a2` | `installer::0x1013a6` |
| `installer_records` | `0xbc4` | `0x8000` | `0xbbc` | `0xbbc` | `0xbbc` | `0x8000` | `0x8000` | `0x8000` |
| `scpi_task` | `0x294cc` | -- | `0x28f0e` | `0x2a8fe` | `0x2a04a` | `0x3cb10` | `0x39706` | -- |
| `scpi_language` | `0x102f76` | `0x103a1a` | `0x102c34` | `0x103a7e` | `0x102c62` | `0x1036ba` | `0x103326` | `0x1031ce` |
| `console_init` | `0x1317e` | `0x23178` | `0x12faa` | `0x13112` | `0x12faa` | `0x2317c` | `0x230ba` | `0x23146` |
<!-- end address_tables.py -->

How S1, a flash-read fault or the CPU's background debug mode might
reach the installer without a working primary is speculative, but for
the 58503A's S1, which is the switch byte and leaves the flash's reads
alone.  On the 58503A the flash was erased and programmed over its
BDM header, J12, with the firmware stopped, and the primary booted
after, so there a primary can be rewritten without the installer; see
[the recovery hypotheses](../hardware-investigations.md#recovery-hypotheses).

## The chip selects

In the Z3805A 3543B the boot code's reset (`boot_reset`, `0x550`)
programs the MC68331's chip selects after only the SYPCR write, and
the primary's reset code (`primary_reset`, `0x144ca`) writes the same
values again; the table below gives both runs.  No other instruction
writes them by address: the SIM's chip-select addresses, `0xfffa44` to
`0xfffa77`, appear in its bytes only in those two runs, and the only
instruction that puts a SIM address in a register is for PICR
(`0x1200a`, `0xfffa22`), used only as `(a2)` before the routine
returns; `chip_selects.py` refuses an image otherwise.  What that does
not rule out is a select reached by a displacement or an index from a
base outside the SIM, through an address computed or read from memory,
or by an absolute short address.  The installer's packed records have
no such write either, so the installer runs on the boot code's map.
`tools/firmware/chip_selects.py` reads every image's map from its
reset code and writes `chip-selects.md` with each image's tables and
how each map differs from the Z3805A's (`make chip-selects`; `make
check-chip-selects` fails when the tables here, in `README.md` and
there drift from the images).  On the bench 58503A (58503-60001 Rev
C), running 3704, on 2026-11-20, every chip-select register read over
the BDM header J12 as `chip-selects.md`'s 3704 tables give it
(`../58503a-bdm.md`, "The chip selects").  The
Z3801A 3543's map is the Z3805A's.  The 58503A writes no CSBAR4 or CSOR4, so CS4 keeps its
reset state, its BYTE field disabled (MC68331UM 4.8.4), and 3633's
boot code makes the CS4 pin a discrete output, PC1, which no image
writes, so it drives PORTC's reset 1 (D.3.22): the pin is high
throughout (`58503a-3704.md`, "Chip select 4").  The Z3816A 4001
and Z3815A 4010 use another map (`README.md`'s table): there
`0x300000` is chip select 1, `0x302000` chip select 7 and `0x304000`
chip select 5, which none of the Z3801A, Z3805A and 58503A has, and
their boot code's map is not their primary's.  The Z3815A's and the
58503B's boot code first sets CSBOOT and the RAM's selects alone, to
1 MiB blocks, sums the primary under them and jumps into it, and sets
its own map only when the sum fails.

*Pins* (the CSPAR line below; MC68331UM D.3.23, D.3.24, Tables D-8
to D-10, 4.8.1.1).  CSBOOT, CS0
to CS3, CS6, CS7 and CS10 are 16-bit chip selects, CS4, CS5, CS8 and
CS9 8-bit ones.  Every pin that could instead be BR, BG, BGACK, FC0
to FC2 or ADDR19 to ADDR23 is a chip select, so the board's address
bus is ADDR0 to ADDR18, no function code or bus arbitration line
leaves the processor, and any further decode on the board takes
ADDR18 and below inside one chip select.  Pin numbers are the 132-pin
QFP's (Figure 3-2); CS3 to CS10 as `../hardware-investigations.md`'s
pin table reads that figure.

*Option fields* (Table D-12, 4.8.1.3).  Every select is asynchronous
(MODE 0), asserted on the address strobe (STRB 0) and asks no
autovector (AVEC 0); all but CS10 match supervisor and user space
(SPACE 11) at any level (IPL 0).

<!-- chip_selects.py z3805a-3543b boot -->
Pins: CSPAR0 `0x2bff` at `0x568`, CSPAR1 `0x03af` at `0x570`.

| Window | Select | Pin | CSBAR, CSOR; written at | Port | BYTE, R/W, DSACK | Device |
| ------ | ------ | --- | ----------------------- | ---- | ---------------- | ------ |
| `0x000000`--`0x03ffff`, 256 KiB | CSBOOT | 112 | `0x0005`, `0x6870`; `0x578`, `0x580` | 16-bit | both, read, 1 wait | flash, lower bank: U14 (1M, the high byte) and U12 (1L) (Am29F010, 128 K × 8), on their /OE, measured (below) |
| the same | CS6 | 121, PC3/ADDR19 | `0x0005`, `0x7070`; `0x5e8`, `0x5f0` | 16-bit | both, write, 1 wait | the same parts' writes, on their /WE: command cycles and programming |
| `0x040000`--`0x07ffff`, 256 KiB | CS1 | 114, BG | `0x0405`, `0x6870`; `0x598`, `0x5a0` | 16-bit | both, read, 1 wait | flash, upper bank: U13 (2M) and U11 (2L), on their /OE |
| the same | CS7 | 122, PC4/ADDR20 | `0x0405`, `0x7070`; `0x5f8`, `0x600` | 16-bit | both, write, 1 wait | the upper bank's writes, on their /WE |
| `0x100000`--`0x10ffff`, 64 KiB | CS0 | 113, BR | `0x1003`, `0x6830`; `0x588`, `0x590` | 16-bit | both, read, 0 wait | RAM, read: the two M5M51008B (128 K × 8), of whose 256 KiB the selects reach 64 KiB (*The RAM*, below) |
| the same | CS2 | 115, BGACK | `0x1003`, `0x5030`; `0x5a8`, `0x5b0` | 16-bit | upper, write, 0 wait | RAM, writes to the upper byte (even addresses, DATA15 to DATA8) |
| the same | CS3 | 118, PC0/FC0 | `0x1003`, `0x3030`; `0x5b8`, `0x5c0` | 16-bit | lower, write, 0 wait | RAM, writes to the lower byte |
| `0x200000`--`0x2007ff`, 2 KiB | CS8 | 123, PC5/ADDR21 | `0x2000`, `0x3bf0`; `0x608`, `0x610` | 8-bit | lower, read and write, external | U3, the SCC68692 DUART, driven as a 68681; on an 8-bit port any BYTE but 00 enables the select (4.8.1.3) |
| `0x300000`--`0x30ffff`, 64 KiB | CS5 | 120, PC2/FC2 | `0x3003`, `0x7b30`; `0x5d8`, `0x5e0` | 8-bit | both, read and write, 12 wait | shared: the latch, the switch byte, the FPGA and the EFC strobe (below) |
| `0x400000`--`0x401fff`, 8 KiB | CS9 | 124, PC6/ADDR22 | `0x4001`, `0x78f0`; `0x618`, `0x620` | 8-bit | both, read and write, 3 wait | U4, the AT28C64B EEPROM, by elimination ([`board-atlas.html`](https://charlieh0tel.github.io/smartclock/board-atlas.html)) |
| `0x500000`--`0x5007ff`, 2 KiB | CS4 | 119, PC1/FC1 | `0x5000`, `0x7830`; `0x5c8`, `0x5d0` | 8-bit | both, read and write, 0 wait | none the firmware uses: no instruction addresses it; whether a part is wired to it is not traced (`../hardware-investigations.md`) |
| CPU space, interrupt acknowledge at level 2 | CS10 | 125, ECLK/ADDR23 | `0xfff8`, `0x2bc4`; `0x628`, `0x630` | 16-bit | lower, read, external; CPU space, IPL 2 | the DUART's acknowledge: it answers with the vector its IVR holds, so its interrupt is level 2, vectored |

The primary (`0x144d2` to `0x1459a`) writes the same 26 values, each `0x13f6a` above.
<!-- end chip_selects.py -->

On the bench 58503A (58503-60001 Rev C) /IRQ2 follows the DUART's
interrupt output, measured on 2026-11-21
(`../hardware-investigations.md` item 21).

CS10 is set up as 4.8.3 asks for a 16-bit port: base all ones, a
2 KiB block so that ADDR[19:16] are compared, read only, the lower
byte, the one an acknowledge at an odd address is.  Its DSACK is
external, so the device's acknowledge sets the cycle's width (Table
4-12).  Only DSACK1 can carry it: the Z3805A's boot code and primary
both write PEPAR `0x32` (`0x650`, `0x145ba`), which assigns PE1 to DSACK1,
PE4 to DS and PE5 to AS and leaves PE0 a port pin (MC68331UM Table
D-4), so the DUART's /DTACK is expected on DSACK1, which makes the
acknowledge a 16-bit cycle, its byte on DATA7 to DATA0
(`../hardware-investigations.md` item 21); not yet read on the board.
PEPAR differs by model: the Z3801A's, 58503A's and Z3816A's primaries
write `0x32` too (`0x142c2`; 3704 `0x14614`; `0x2475e`), the
Z3815A's `0x13`, DS, DSACK1 and DSACK0 (`0x24c26`), the 58503B's
`0x10`, DS alone (`0x2468c`); the Z3816A's, Z3815A's and 58503B's boot
code writes `0x10` (`../../boards/README.md`).  The flash and
RAM selects split one window between reads and writes, or between
the bytes of a word, so that each part's /OE and /WE can take a chip
select directly.  For the flash they do, read with a meter on the
bench Z3805A's board (3625A01487), the 58503A's layout, on 2026-11-21: /OE (pin 24)
of U11 and U13 is on U33 pin 114, CS1, and of U12 and U14 on pin 112,
CSBOOT; /WE (pin 31) of U11 and U13 on pin 122, CS7, and of U12 and
U14 on pin 121, CS6.  So the lower bank is U14, labeled 1M, the high
byte, and U12, 1L; the upper bank U13, 2M, and U11, 2L.  The RAM's
wiring was not traced.

*The RAM.*  The Z3805A carries 256 KiB, two M5M51008B (128 K × 8),
a word's two bytes, of which CS0, CS2 and CS3 reach 64 KiB, `0x100000`
to `0x10ffff` (CSBAR `0x1003`).  No image maps more, and none uses
more.  Every map of every image gives the three selects that block
(`chip-selects.md`) but the first run of the Z3815A's and 58503B's
boot code, which makes them 1 MiB (`0x1007`) only while it sums the
primary, and writes RAM there once, a flag, `boot_selftest` (`0x458`).
Inside the block:

| Image | Start-up stack | pSOS configuration: region 1, region 2 | RAM test's end |
| ----- | -------------- | -------------------------------------- | -------------- |
| Z3801A 3543 | `0x10fffe` (`0x1462a`) | `0x1037c4` to `0x10fffe`, none (`0x511e8`) | `0x110000` (`0x91c`) |
| Z3805A 3543B | `0x10fffe` (`0x14922`) | `0x103948` to `0x10fffe`, none (`0x5122a`) | `0x110000` (`0x91c`, `0x1461c`) |
| 58503A 3633 | `0x10fffe` (`0x14804`) | `0x103b0c` to `0x10fffe`, none (`0x540dc`) | `0x110000` (`0x90c`) |
| 58503A 3704 | `0x10fffe` (`0x1497c`) | `0x103b24` to `0x10fffe`, none (`0x53f6c`) | `0x110000` (`0x908`) |
| Z3816A 4001 | `0x10fffe` (`0x24ac6`) | `0x103eb0` to `0x10fffe`, none (`0x581bc`) | `0x110000` (`0x738`) |
| Z3815A 4010 | `0x10fffe` (`0x24f8e`) | `0x104594` to `0x10fffe`, none (`0x5ed0a`) | `0x110000` (`0x78e`) |
| 58503B 1.01.04 | `0x10fffe` (`0x249f8`) | `0x10469c` to `0x10fffe`, none (`0x5bb8a`) | `0x110000` (`0x78e`) |
| Z3805A 1.01.03 | `0x10fffe` (`0x14c68`) | `0x10493c` to `0x10fffe`, none (`0x55890`) | `0x110000` (`0x91c`) |
| Z3817A 3752 | `0x10fffe` (`0x24920`) | `0x1040e0` to `0x10fffe`, none (`0x58dce`) | `0x110000` (`0x78e`) |

The stack is the `lea` into SP before the primary's start; the
configuration (`structures.md`'s `psos_configuration`) is the ROM
table the kernel's configuration is copied from, region 1 from its
data area to `data_end`, and region 2's start and end both 0, so that
`kernel_init` leaves it empty; the RAM test's end is its
`movea.l #0x110000`.  The Z3805A's RAM test (`0x916` to `0xa1a`) runs
its patterns from `0x100000` to that end and its address-line test
over offsets 2 to `0x8000`, ADDR1 to ADDR15: the firmware is written
for 64 KiB, 32 K words.  In a disassembly of each whole image the
only operands from `0x110000` to `0x1fffff` but the RAM test's end
are constants, none an address: `0x112000`, `0x114000` and `0x130200`
pushed for `float_raise` and the installer's copy (in the Z3805A
`0x5e2a2`; `0x9282`, `0x9294` in the installer's records), `0x180000` stored to a local (`0x1067e`), 1800000 and
`0x199999` compared, and `0x1fffff` a mask.  So the parts'
upper address pins, beyond A14, are held by the board, tied or on
ADDR16 and above, which the block holds at 0.  Why the board carries
four times the RAM it maps the image does not show.

*CS5's window.*  It is the only chip select the image uses for more
than one device:

| Address | Name | In the Z3805A image | Device |
| ------- | ---- | ------------------- | ------ |
| `0x300000` | `lamp_latch` | written whole by `leds_update` and `lamp_test` | the lamp latch (`outputs.md`, "The Z3805A's lamps"); U44 the candidate |
| `0x302000` | -- | never accessed; only 58503A 3633's Oman installer reads it (below) | the switch byte: S1 on the 58503A, measured; on the Z3805A open |
| `0x304000` | `fpga_port` | read by `fpga_read`, written by `fpga_write` | U32, the XC3042 FPGA (`interval.md`) |
| `0x306000` | `efc_strobe` | written 0 by `efc_write` after the EFC goes out to QSPI device 7 | not identified |

The four lie 8 KiB apart, so an access's device is ADDR13 and ADDR14;
no access in the image sets ADDR15, so the image does not show
whether `0x308000` to `0x30e000` decode to more devices, alias these,
or select nothing.  A 74AC138 enabled by CS5 with ADDR13 to ADDR15 on
its A inputs would give these four as /Y0 to /Y3; which of U22, U23,
U25 and U27 it is, if any, is for the bench
(`../hardware-investigations.md` item 20).  Every device in the
window takes CS5's 12 wait states.  Nothing in the chip selects says
what the other '138s decode; the QSPI's PCS0 to PCS3 carry a device
number the board decodes (`structures.md`, "The QSPI's devices"),
which wants one too.

<!-- address_tables.py boot_selftest leds_update lamp_test fpga_read fpga_write efc_write -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `boot_selftest` | `0x10ab78` | `0x10ac50` | `0x10ab20` | `0x10ab20` | `0x10ab20` | `0x10ac50` | `0x10ac34` | `0x10ac50` |
| `leds_update` | -- | -- | `0x464a8` | -- | `0x464de` | -- | -- | -- |
| `lamp_test` | `0x18664` | `0x286f8` | `0x181f6` | `0x1899c` | `0x184ee` | `0x28ca6` | `0x286d2` | `0x2854a` |
| `fpga_read` | `0x40798` | `0x4470c` | `0x4076a` | `0x4079a` | `0x4076a` | `0x4929e` | `0x440a6` | `0x451dc` |
| `fpga_write` | `0x40784` | `0x446f8` | `0x40756` | `0x40786` | `0x40756` | `0x4928a` | `0x44092` | `0x451c8` |
| `efc_write` | `0x1f2a8` | `0x2dba0` | `0x1f34e` | `0x1f6a6` | `0x1f646` | `0x2fb82` | `0x2e56c` | `0x2e67c` |
<!-- end address_tables.py -->

## The switch byte at `0x302000`

On the bench 58503A's main board (58503-60001 Rev C) the byte at
`0x302000` is S1, measured on 2026-11-21 over the BDM header J12
(`../hardware-investigations.md` item 13, "Measured, S1 on the
58503A"): with all eight positions ON, as the switch marks them, it
reads `0x00`, and position n OFF sets bit n − 1, `0x01` for position
1 to `0x80` for position 8; ON reads 0, OFF reads 1.  S1 does not
change what the flash reads, and has no effect at reset.  That mapping is measured on that board
alone.  For every other board below it is an assumption, and each
position named for another model's image rests on it; whether the
byte is S1 at all on those boards has not been established.

*Which select.*  In the Z3801A, both Z3805As and both 58503As the byte
lies in CS5's 64 KiB window, an 8-bit port, so a byte read there is
one cycle on DATA15 to DATA8 ("The chip selects", above).  The
Z3816A's and Z3815A's primaries make it chip select 7's own 2 KiB
block, a 16-bit read-only port (CSBAR7 `0x3020`, CSOR7 `0x6870`:
Z3816A `0x24706`, `0x2470e`; Z3815A `0x24bce`, `0x24bd6`), and the
58503B's the same block as an 8-bit port (`0x24644`, `0x2464c`; its
CSPAR1 `0x00ab`).  The Z3817A's primary moves CS7 to a write-only
block at `0x306000`, so nothing selects `0x302000` there, nor in the
boot code's map these four models' installers run on
(`chip-selects.md`).

*Byte lanes.*  The CPU32 is big-endian: a word read at `0x302000`
takes the byte at `0x302000` as its high half, DATA15 to DATA8, and
the byte at `0x302001` as its low half.  So bit 8 of the word is bit
0 of the byte, position 1; bit 12 is bit 4, position 5; and bits 7 to
0 are the byte at `0x302001`, which on a 16-bit port is whatever
drives DATA7 to DATA0 in that cycle.  What `0x302001` reads on any
board is not established.  The Z3816A and Z3815A read the word; the
3633 installer and the 58503B read the byte.

*Who reads it.*  Every image, primaries and the installers' records
alike, holds thirteen absolute operands `0x302000`, each a read, and
none `0x302001`; no other instruction addresses CS5's window or CS7's
block where the switch could answer, and the only register base in
the window is the FPGA's `0x304000`, indexed by a byte.  Not ruled
out, as for the chip selects: an address computed or read from
memory.  Positions are the 58503A's wiring, assumed:

| Image | Code | Read | When | Position 1 | Position 2 | Position 3 | Position 4 | Position 5 | Positions 6 to 8 |
| ----- | ---- | ---- | ---- | ---------- | ---------- | ---------- | ---------- | ---------- | ---------------- |
| 58503A 3633 | Oman installer | byte, `0x108290` | each time the installer starts; not kept | ON: the host port's settings come from positions 2 to 5, over the EEPROM's record or 9600 8N1; OFF: they do not (`0x10829c`) | with position 3, the baud rate (`0x1082a2`): both ON 1200, 2 OFF 2400, 3 OFF 9600, both OFF 19200 | see position 2 | OFF: 7 data bits, odd parity; ON: 8 bits, no parity (`0x1082b0`) | OFF: XON/XOFF pacing on; ON: off (`0x1082d6`) | not tested |
| 58503A 3633 | primary | -- | -- | not read | not read | not read | not read | not read | not read |
| 58503A 3704 | primary, USA installer | -- | -- | not read | not read | not read | not read | not read | not read |
| Z3801A 3543, Z3805A 3543B | primary, Peru installer | -- | -- | not read | not read | not read | not read | not read | not read |
| Z3805A 1.01.03 | primary, Peru installer | -- | -- | not read | not read | not read | not read | not read | not read |
| Z3817A 3752 | primary, Vatican installer | -- | -- | not read; no select maps the address | not read | not read | not read | not read | not read |
| 58503B 1.01.04 | primary | byte, `0x2dbc8` in `efc_write` | at every EFC write, the loop's and the console word `efc_write`'s | read, no bit tested: the byte is stored to the argument's stack slot, which no caller reads (`0x2dbce`) | the same | the same | the same | the same | the same |
| 58503B 1.01.04 | Vatican installer | -- | -- | not read | not read | not read | not read | not read | not read |
| Z3816A 4001 | primary | word bit 8, `0x4b14c` | once, as the pllp task starts | OFF: G −1.25 × 10⁻¹²; ON: G −2.125 × 10⁻¹² (`0x4b156`) | not tested | not tested | not tested | not tested | not tested |
| Z3816A 4001 | USA installer | -- | -- | not read | not read | not read | not read | not read | not read |
| Z3815A 4010 | primary | word, ten reads, `0x33c02` to `0x50bf2` | positions 1 to 4 and 7 each tick of the backp task; position 5 at start-up, at each restart of the loop, while the OCXO warms and each tick; position 6 while the antenna current is below 10 | word bit 8.  OFF: the output's active state disabled each tick (`0x3470e`), so the controller blocks it, logging the cause as another card's (`monitors_from_active`, `0x3490c`); bit 5 of `:DIAGnostic:INPut:DATA?` | word bit 9: kept in `switch_word_bit_9` (`0x34744`), which nothing reads | word bit 10.  OFF: the ES message's error bit 0 (`0x23f50`) and the status screen's first field (`0x55eaa`); bit 6 of `:DIAGnostic:INPut:DATA?` | word bit 11.  OFF: a holdover past `:OUTPut:ACTive:HOLDover:DURation:THReshold` makes the active output inactive, with word bit 7 clear (`0x3490c`); in n3 lock, with `standby_from_unlock`, `:KENneth:PREDicted?` answers (`0x4bc88`) and the aging fit collects (`0x4a622`); bit 4 of `:DIAGnostic:INPut:DATA?`, with which `n3_lock_efc_set` holds the EFC at its end for 20 passes | word bit 12.  OFF: the OCXO's warmth is the puck's (`0x33c4a`), its silence an `OCXO Communication Fail` (`0x3431e`, `0x3434e`), `:ASLOPe`'s default +1.2 × 10⁻¹² (`0x45044`) and τ 1000 s (`0x50bfe`).  ON: warmth from the oven monitor past 0.9 (`0x33c56`), `:ASLOPe` −2.125 × 10⁻¹², `:BSLOPe` 0, τ 500 s and the EFC's compensation off (`0x45050`, `0x50c0a` to `0x50c24`) | 6, word bit 13.  OFF: an antenna current below 10 is an antenna fault, while `:DIAGnostic:GPS:ACURrent`'s alarm is on (`0x33c08`).  7, word bit 14: compared with `power_ok`; ON with the power good sets bit 8 of the output's status word, written to the latch at `0x300000` (`0x34db6`, `0x34dfc`); OFF with it good, clear.  8, word bit 15: kept in `switch_word_bit_15` (`0x3477e`), which nothing reads |
| Z3815A 4010 | Vatican installer | -- | -- | not read | not read | not read | not read | not read | not read |

The Oman installer first loads its host-port settings from the EEPROM
record or its defaults, then reads the byte and overrides them:

```
108290  move.b  $302000,d1
        andi.b  #1,d0 / bne -> rts        bit 0 set: keep the settings
        (d1 & 6) >> 1   -> 0x10ac7e       bits 2:1: baud index
        bit 3 set       -> 0x10ac7f = 2, 0x10ac82 = 0
        bit 3 clear     -> 0x10ac7f = 0, 0x10ac82 = 1
        bit 4           -> 0x10ac80
        clr.b 0x10ac83
```

Bit 0 clear enables the override.  Bits 2:1 index the DUART channel B
clock select values `0x66`, `0x88`, `0xbb`, `0xcc`.  Bit 3 set selects
7 data bits, odd parity; clear, 8 bits, no parity.  Bit 4 turns on
XON/XOFF pacing.  One stop bit is forced; bits 5 to 7 are not tested.
The installer writes the ACR once, `0xb0` (`0x346e`, `0x3476` in the
unpacked image), selecting the 68681's baud-rate set 2, in which those
codes are 1200, 2400, 9600 and 19200 baud at the part's standard
3.6864 MHz clock; the board's crystal was not checked.

The 58503B's `efc_write` reads the byte after sending the value to the
DAC over the QSPI and pulsing port E bit 7, and its callers, the
console word and `efc_write_dithered`, drop it: the value
is never used.  Whether the read cycle itself does something on the
board -- CS7 asserted once after each DAC load -- is not established.

In the Z3815A, positions 1 and 4 count only while bits 4 and 5 of the
word, the byte at `0x302001`, are not both set: then the decoder
clears their cells with bits 4 to 7 (`0x346a4`).  The
`:DIAGnostic:INPut:DATA?` reads take the word afresh (`0x34158`); the
rest go
through the cells `switch_word_decode` fills from
`switch_word_bit_0` each tick of the backp task, `backp_task`, or read
it where they test it.  So a change to positions 1 to 4, 6 and 7 counts within
a tick, and to position 5 for the alarm and the warm-up at once but
for τ and G only from the next start or restart of the loop
(`loop.md`, "In every image").  The 3633 installer and the Z3816A take
a change only at their next start; the 58503B's read changes nothing
the firmware keeps.  The byte at `0x302001`'s uses are
`z3815a-4010.md`'s.

<!-- address_tables.py switch_word_bit_9 power_ok n3_lock_efc_set switch_word_bit_15 efc_write_dithered switch_word_decode switch_word_bit_0 backp_task -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `switch_word_bit_9` | -- | -- | -- | -- | -- | `0x10217f` | -- | -- |
| `power_ok` | -- | -- | -- | -- | -- | `0x1021af` | -- | -- |
| `n3_lock_efc_set` | -- | -- | -- | -- | -- | `0x51732` | -- | -- |
| `switch_word_bit_15` | -- | -- | -- | -- | -- | `0x102185` | -- | -- |
| `efc_write_dithered` | `0x23540` | `0x32cd0` | `0x230e0` | `0x247bc` | `0x2421c` | `0x363a4` | `0x33746` | `0x33850` |
| `switch_word_decode` | -- | -- | -- | -- | -- | `0x34676` | -- | -- |
| `switch_word_bit_0` | -- | -- | -- | -- | -- | `0x102176` | -- | -- |
| `backp_task` | -- | -- | -- | -- | -- | `0x34e1e` | -- | -- |
<!-- end address_tables.py -->

*All ON and all OFF*, the byte `0x00` and `0xff`, the states a board
is most likely found in:

- 58503A 3633: all ON, the installer talks 1200 baud, 8 bits, no
  parity, no pacing, whatever the EEPROM holds; all OFF, it keeps the
  EEPROM's settings, or 9600 8N1.  The primary is the same either
  way.
- 58503A 3704, Z3801A 3543, Z3805A 3543B and 1.01.03, Z3817A 3752:
  the same either way.  So on a 58503A running 3704 with its own USA
  installer, as the bench unit's flash is, S1 has no effect, running
  or at reset: measured on that unit
  (`../hardware-investigations.md` item 13).
- 58503B 1.01.04: the same either way; the byte is read at every EFC
  write and dropped.
- Z3816A 4001: all ON, G −2.125 × 10⁻¹²; all OFF, −1.25 × 10⁻¹².
- Z3815A 4010: all ON, the output is not disabled by the word, the ES
  error bit 0 is clear, the paths on word bit 11 are off, the OCXO is
  judged by the oven monitor with τ 500 s and G −2.125 × 10⁻¹², a low
  antenna current is not a fault, and with the power good bit 8 of the
  output's status is set; all OFF, the output's active state is
  disabled every tick unless word bits 4 and 5 are both set, the ES
  error bit 0 is set, the OCXO is the puck's with τ 1000 s and
  G +1.2 × 10⁻¹² (or the calibration block's), a low antenna current
  is a fault, and status bit 8 is clear.  Neither state is plainly the
  quiet one, which suggests the Z3815A's word is not, or not only, a
  switch; what drives it on that board is not established.

097-55300-01, the guide to a different instrument, the 55300A,
describes that unit's S1, for comparison only: figures 3-14, 3-15A and
3-15B give B1 "Preset All Serial Ports at Powerup", ON restoring every
serial port's factory settings at each power-up, and B2 "Password
Required = ON; No Password Required = OFF"; B3 to B8 are drawn and not
described.  B1 is the 3633 installer's position 1 in kind, and in
sense: ON acts.

## The flasher

`smartclock-cli flash` uses the serial port directly.  Stop the daemon
for that port first; the flasher has no daemon socket mode and does
not discover or probe other ports.  It finds the port's line settings
as the other commands do (`smartclock::attach`): the given `--baud`
and `--framing` first, then the others these receivers use, reading
the probe's errors off the queue before its checks.  `--device` also
takes `tcp://host:port`, at the line settings its serial server holds
and with no probe, and `rfc2217://host:port`, probed as a local port
([`docs/running.md`](../running.md), "A receiver on the network").
`--capture` records the exchange to a new file, as for every command;
an existing transcript is refused, not overwritten.  Replace the placeholders below with the image path,
device and receiver serial.

Inspect the file without opening hardware:

```
smartclock-cli flash <firmware.bin>
```

It prints the image line and says the image was inspected only and
nothing was sent to a receiver.

Check the connected receiver without changing language or flash:

```
smartclock-cli --device <device> flash <firmware.bin> \
  --serial <serial>
```

It ends with a line saying the checks passed, nothing was written, and
`--write` writes the image.

Reinstall that dump:

```
smartclock-cli --device <device> \
  flash <firmware.bin> --serial <serial> --write
```

The image catalog accepts these full 512 KiB dumps by exact SHA-256:

| Model | Primary revision | Installer in the dump | Writable start | Revision string at |
| --- | --- | --- | --- | --- |
| Z3801A | 3543 | Peru | `0x10000` | `0x12eee` |
| Z3805A | 3543B | Peru | `0x10000` | `0x12eee` |
| Z3805A | 1.01.03 | Peru | `0x10000` | `0x13048` |
| 58503A | 3633 | Oman | `0x10000` | `0x12fea` |
| 58503A | 3704 | USA | `0x10000` | `0x1309c` |
| Z3816A | 4001 | USA | `0x20000` | `0x22ff8` |

The last column is where the primary keeps its revision string,
NUL-terminated, between an `unlk a6; rts` and the primary's copyright
string; `read-registers` reads it there.  The
three Peru dumps have the same boot region, byte for byte, below
`0x10000`.

It rejects modified files, chip dumps (`join-chips` makes an image of
them) and S-record input.  Model and
running primary/installer revision must match an audited profile; the
candidate's model must match the receiver (with `--experimental`, see
below).  Writing requires the
expected serial, and the identity's revision suffix must not change on
entering the installer.  After programming, a changed suffix is
reported separately from a successful primary boot; its behavior
across upgrades is not established.  This relies on the receiver's
EEPROM identity, not independent board identification.  A model
without a dump (such as 59551A) is refused until its image and layout
can be audited.

The flasher does not know the GPS engine.  The Z3805A's 3543B speaks
to a Motorola Oncore and its 1.01.03 to a Furuno
([`z3805a-1.01.03.md`](z3805a-1.01.03.md), "The GPS engine"), and
either flashes onto either board.  An image for the other engine runs
without GPS until it is reflashed, which the boot flash and installer,
never written, always allow.

`--experimental` also takes an image the catalog lacks, whatever its
bytes, and writes it as given.  Only its size is checked: it must be a
full 512 KiB address-zero image, since the write erases the receiver's
whole writable range, from the writable start to the end of the
512 KiB of flash, and programs every record of it from the image's
bytes at the same addresses.  Nothing in the image names its model,
layout or revision to the tool: the layout, and so the writable start,
is that of the catalog firmware the receiver runs, its primary or its
installer, or, for a unit running a primary the catalog lacks, that of
the catalog installer it enters.  The image's bytes below the writable start, its boot
region, are not written, as for any image; when they differ from the
catalog's boot region for the installer the unit runs, the tool says
so.  Inspected without a device, such an image is reported by its size
and SHA-256 only.  A catalog image loads the same with the flag or
without it.

With `--experimental`, for any image, catalog or not, the receiver
checks above go as follows.  These still refuse: the unit's serial,
against `--serial`; a model the catalog lacks; for a catalog image, its
flash layout against the unit's, that of the primary the unit runs (or
of its model, for a primary the catalog lacks) before INSTALL and that
of the installer it reports after ("incompatible flash layout"); an
installer the catalog lacks, which leaves no flash layout ("installer
not in the catalog, so no flash layout to write"); a model after
INSTALL other than the one before it; a language answer that is
neither PRIMARY nor INSTALL; a unit not in its installer after
INSTALL; an error queue that cannot be read empty; an error in the
queue once the unit is in its installer, before erasing ("receiver
error:" and the entry); the write's own checks, the blank erase and
the error queue after each record; and after programming, the unit
answering in PRIMARY with the same serial.  When the command itself
sent INSTALL before such a refusal, the refusal says so and gives the
language the unit reports; `:SYSTem:LANGuage "PRIMARY"` returns a unit
in its installer to its primary, and the command does not send it.  A
unit that still reports PRIMARY after the command sent INSTALL is
refused, with the flag or without, with "this run sent
:SYSTem:LANGuage "INSTALL" and the unit still reports language
PRIMARY:", its identity, and "nothing was erased".  These print one
line each, starting `--experimental:` and saying what was found, and
the run goes on: a manufacturer other than HEWLETT-PACKARD or
SYMMETRICOM; a revision without a one-letter suffix ("revision has no
one-letter suffix:" and the identity); a revision suffix changed on
entering the installer; `:SYSTem:LANGuage?` disagreeing with the
revision; errors queued before the run, read off the queue and listed;
and, for a catalog image, a model other than the unit's when its flash
layout is the unit's ("image is for Z3805A, receiver is model 58503A",
for the Z3805A's 3543B image on a 58503A).  A revision without a suffix
is matched against the catalog whole.  On entering the installer a
missing suffix differs from a present one and equals another missing
one; the line names a missing suffix `none`, as does the line after
programming that says the suffix changed.  Under the flag the language
answer alone decides whether the unit is in its installer: a unit
answering INSTALL is sent no INSTALL and is erased and programmed
though its identity names a primary.  A unit of a catalog model
running a primary the catalog lacks, as after writing an image the
catalog lacks, is sent into its installer, and the flash layout is
that of the installer it reports; so the stock image, given with
`--experimental`, writes stock back.  Without the flag such a unit is
refused after `*IDN?`, with "unsupported running firmware or
installer" and its identity.

Another model's catalog image is written at the unit's layout, from
the writable start the two share, as any catalog image is.  After
programming, the unit must answer in PRIMARY with the same serial and
the image's revision; the model it reports, the unit's or the
image's, is not compared: `*IDN?` gives the model of the EEPROM's
identification record, or the image's own when that record is bad
(`structures.md`, "EEPROM records").  The simulator keeps the unit's.

For an image the catalog lacks, in place of the allowlist notice below,
the command prints that the receiver's checks passed, but for those
printed under `--experimental`, and the image's content is not checked.
A check only of a catalog image that printed such a line ends without
the word "Compatible".
After programming, the unit must answer in PRIMARY with the same
serial; the revision it reports, if any, is printed, not checked.  The
readback compares the written range with the image as for any other.

The installer is checked only against the model/layout allowlist, not
against the primary revision it was entered from: a 58503A running
3704 can keep the Oman installer from 3633 after an upgrade.  The
table gives the installer bundled in each dump; not every allowlisted
installer/primary pairing has been tested.  The CLI reports this
policy in check-only mode and immediately before erase.

Without `--experimental`, errors the receiver held from before the run
stop even check-only mode, and all are listed.  The session reads them
off the queue as it meets them, so no command is judged by an older
error (`protocol.md`, "The error prompt"); run again once they are
understood.  The tool
never sends `*CLS`.

Only the model's writable range is downloaded, as word-aligned 64-byte
S2 records, each passed as a quoted SCPI string.  A bare S-record is
parsed as a mnemonic; the bench Z3801A rejects it with -112, "Program
mnemonic too long".  The tool does not write the boot area or EEPROM.
It checks for blank flash after erasing, waits for each record's
prompt and checks the error queue before continuing.  The installer's
word programmer (`installer_flash_program_word`, `0x107c18` in the
unpacked Z3801A and Z3805A installer; "The installer" above) compares
the flash word to the requested word and reports failure if
programming fails.

For the AMD-flash models, four lane sums cover `0x10000`--`0x3fffb` and
`0x40000`--`0x7fffb`, even and odd bytes separately, modulo 65536.
Each pair's sums are stored interleaved in its last four bytes.
`:DIAGnostic:TEST? 1` reads the flags saved at boot (`0x1080ec`); it
does not recompute them after download.  Final verification therefore
switches to PRIMARY, which runs the model's boot checksum checks, then
requires the same serial and the candidate revision in PRIMARY.  Then,
unless given `--no-readback`, it reads the range it wrote back through
the debug console, as `smartclock-cli read-flash` does, requires it to
equal the image, and returns the port to SCPI as `read-flash` does
(see `console.md`, "Reading memory through it").  The boot region
below the primary, which the write never touches, is neither read nor
compared, so a unit keeping another installer than the image's passes.
That adds several minutes.  For a primary with no known installer
exit, such as the Z3816A's or the Z3805A 1.01.03's, it says so and
relies on `halt` alone: for a catalog image by the image's model and
revision, the revision the unit reports after the write; for another
image by the model and revision the unit reports.  The console finds
the exit by the code in flash, not by `*IDN?`, so after another
model's catalog image it is the image's.
Simulator tests compare all bytes after programming for each catalog
image, protected boot region included, and run the readback through a
stand-in for the console over a 58503A that keeps another installer
under the 3704's primary.

An error stops the transfer, with no automatic write retries or
reboot.  Keep the daemon stopped and rerun the same command with a new
transcript path to restart from erase in the surviving installer.
Ctrl-C during a write stops before the next record, never inside one,
and prints that command, with the transcript renamed; before the
erase it stops with nothing written.  During the readback it stops
before the next kilobyte and still returns the port to SCPI.  A second
Ctrl-C exits at once.  `read-memory` and its kin stop the same way.
The tool does not restore settings.

Cross-revision flashing is allowed between catalog images of the same
model and layout, and with `--experimental` of another model with the
same layout, but has not been tried on hardware.  Simulator tests
cover 58503A 3633 to 3704 and 3704 to 3633, and Z3805A 1.01.03 to
3543B and 3543B to 1.01.03, comparing the downloaded
primary bytes and the original protected boot bytes.  097-59551-02
appendix C, page C-3, says new firmware resets settings to
system-preset defaults; the same-revision Z3801A reinstall below kept
every setting checked.  Whether a revision change resets settings is
unverified on hardware.  Record settings before and after the first
real upgrade.

Bench validation on 2026-09-28: the Z3801A `3542A01548` was reflashed
with its own `z3801a-3543.bin` dump at 19200 7O1.  All 7,168 quoted
records (448 KiB) were accepted.  The transfer finished in 891 seconds
with `3543-A` and `PRIMARY` verified.  Position, survey state,
survey-at-power-up setting, elevation mask, antenna delay, ignored
satellites and timezone all matched their pre-flash queries.  That run
predates the readback.  The same unit was reflashed the same way again
that day with the readback: the primary booted on `3543-A`, all
`0x80000` bytes read back in 646 seconds identical to the image, and
the port came back to SCPI in PRIMARY.  Position, elevation mask,
antenna delay, ignored satellites and timezone again matched their
pre-flash queries.  A third reflash that day, through `smartclock-cli
flash` after the flasher moved into the CLI, gave the same results,
with a readback of 645 seconds and a 3.9 MB transcript holding all
7,168 records.  Other models have simulator coverage and firmware
analysis, not a hardware flashing test.

## `:DIAGnostic:GPSystem:UTC`

The node's handler `FUN_0003a878` passes the record
`scpi_param_DIAGnostic_GPSystem_UTC`, whose subject is the byte at
`0x102616`, with the same getter and setter as the τ-block bytes.  The
GPS task reads that byte to choose between two paths in
`leap_event_schedule` and `leap_event_create`, requires it in
`time_next_second` when it parses a message, and folds it into bit
0x40 of a status byte in `es_build`.  Which Oncore message each path sends
was not traced; the command table already carries the query form as
`:DIAGnostic:GPSystem:UTC?`, discovered on a 58503A, and the set form
with 0 or 1 is what owners describe.

<!-- address_tables.py scpi_param_DIAGnostic_GPSystem_UTC leap_event_schedule leap_event_create time_next_second es_build -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `scpi_param_DIAGnostic_GPSystem_UTC` | `0x33a26` | `0x43d40` | `0x32b24` | `0x35a46` | `0x33d98` | `0x48204` | `0x4322c` | `0x44860` |
| `leap_event_schedule` | `0x1075a` | `0x2075a` | `0x1075a` | `0x1075a` | `0x1075a` | `0x2075a` | `0x2075a` | `0x2075a` |
| `leap_event_create` | `0x465ba` | `0x4b65e` | `0x463fa` | `0x46f30` | `0x463c2` | `0x4fcf8` | `0x49dfc` | `0x4b928` |
| `time_next_second` | `0x1138a` | `0x2138c` | `0x11300` | `0x1138a` | `0x11300` | `0x2137e` | `0x2130c` | `0x2138a` |
| `es_build` | -- | -- | -- | `0x13daa` | `0x13a6a` | `0x24050` | `0x23bbc` | -- |
<!-- end address_tables.py -->
