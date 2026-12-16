# Structures

The firmware's data structures and named globals, as the code that uses
them shows them, in the Z3805A 3543B image.
`third_party/firmware/rewritten/z3805a-3543b/types/smartclock.h` declares the structures
for Ghidra, a field named only where this note gives the code that shows
what it is; `third_party/firmware/analysis/z3805a-3543b/names.tsv` names and
types their instances and the globals.  The header uses `<stdint.h>`'s
types.

A bare address is the Z3805A 3543B's unless an image is named.  Where
the page compares images, a table after the comparison gives each
image's address for the routines and globals it compares, as each
image's `names.tsv` gives it (`make check-address-tables`).

`make check-types` compiles
`third_party/firmware/rewritten/z3805a-3543b/types/check-layout.c` with an m68k compiler
(`m68k-linux-gnu-gcc`, or `M68K_CC`) and fails if a structure's size or
a named field's offset is not the one given here, an offset read from
the image written as the difference of its addresses.  The header packs
its structures.  Every one but the GPS task's records, and
`preserved_region_fields`, which holds a copy of one, has the same
layout unpacked, under the 68000's 2-byte alignment, but for the pad
byte a compiler would add after `nv_settings_fields`,
`interval_reading_fields` and `clock_record`, which have an odd size:
they are what a 68000 compiler lays out, not byte layouts that happen to
fit.  The GPS task's are not ("The GPS task's state", below).

## The tasks and exchanges

`0x1304a` is the root task.  It stores its own id (`psos_my_pid`) in
`task_root`, sets up the status system (`status_init`, below), creates
three exchanges and four tasks, and starts each task at its entry:

| Object | Created with | Id kept at | Started at |
| ------ | ------------ | ---------- | ---------- |
| exchange `gpsx` | `create_x("gpsx", 0, 0)` | `0x1037fc` | |
| exchange `plla` | `create_x("plla", 0, 0)` | `0x103800` | |
| exchange `pllc` | `create_x("pllc", 2, 8)` | `0x103804` | |
| task `gpsm` | priority 100 | `0x1037e0` | `0x4bf4a` |
| task `hmon` | priority 200 | `0x1037e4` | `0x247d4` |
| task `pllp` | priority `0xaf` | `0x1037ec` | `0x47528` |
| task `curv` | priority `0x19` | `0x1037f8` | `0x41784` |

Three more tasks are created elsewhere, each by its own routine, with
`psos_create`'s last argument the cell that receives the task's id and
`psos_start` given the entry:

| Task | Created by | Id kept at | Started at |
| ---- | ---------- | ---------- | ---------- |
| `klok` | `klok_task_create` (`0x109ae`) | `task_klok`, `0x10371e` | `klok_task`, `0x10b1e` |
| `spoo` | `spoo_task_create` (`0x20c96`) | `task_spoo`, `0x1032f4` | `spoo_task`, `0x20e4e` |
| `scpi` | `scpi_task_create` (`0x29fce`) | `task_scpi`, `0x1037f4` | `scpi_task` |

These are the tasks `:DIAGnostic:OS:PROCess?` lists
(`../scpi/undocumented.md`, "`:DIAGnostic:OS`"), with pSOS's own `ROOT`
and `IDLE`.  Of the exchanges it lists, `1pps` is created by
`pps_init` (`0x12e24`), straight through the kernel, service 20 with
the name `'1pps'` in D0, into `pps_exchange` (`0x100bc4`); `logr` is the
event log's mutex, `log_mutex`, which `log_init` (`0x3167c`) creates
with `mutex_create` (`0x104e6`), as `klok_task_create` does `klok_mutex`
under the name `klok`.  A mutex is an exchange of its name, which
`mutex_lock` and `mutex_unlock` (`0x10502`, `0x10518`) take and give
back: a `mutex` (`smartclock.h`), `0x18` bytes, which `mutex_clear`
(`0x104d2`) clears, the exchange at `+4`, the owning task at `+8` and
its holds past the first at `+0xc`.  `mutex_acquire` (`0x1043a`) gives
1 for a mutex not yet created and `0x80` for a nested hold, which
callers such as `clk_do` (`0x10540`) treat as an error; `mutex_release`
(`0x10484`) 2 when the caller is not the owner.

The SCPI setters' requests go to `pllc`: five routines,
`pllc_request_a` to `pllc_request_e` (`0x29ec2`--`0x29f94`), fill a
`pllc_request` on their stack and pass its address to
`request_and_wait` with the exchange, which `pll_scpi_receive`
(`0x43340`) receives (`request_x`); "The pllc task's SCPI requests",
below, gives the message.  `gpsx_send` (`0x46636`) sends a
`gps_request_entry` with four longs to `gpsx` ("The GPS request ring").

## The status system

`status_init` (`0x2f480`) builds the SCPI status registers:

    status_create(&status_object, 7, 0x1e, status_conditions, 0)

`status_create` (`0x280ea`) allocates `0x16` bytes plus four a register
and a 16-byte record for each register, and builds a queue with room
for `0x1e` entries at `+0x06`.  `status_init` then sets each register
up from the 22-byte entries of `status_register_layouts` (`0x2f79e`) with `status_register_setup`
(`0x2819c`), and sets `status_ready` (`0x102eb7`), without which
`status_report` (`0x2be9c`) does nothing.

The status model:

| Offset | Field | Shown by |
| ------ | ----- | -------- |
| `+0x00` | register count, a word | `status_create` stores its second argument, 7 |
| `+0x02` | an output object, with a table of methods | `status_register_setup` stores it for the register with no parent |
| `+0x06` | the queue | `status_create` builds it, room for 30 |
| `+0x0a` | the conditions table | `status_create`; `status_set_bit` indexes it |
| `+0x0e` | a long | `status_create` stores its last argument, 0 |
| `+0x12` | the registers, a pointer each | `status_create`, `status_set_bit` |

A register, 16 bytes, has its parent register at `+0x0a` and the bit
it reports into there at `+0x0e`, both set by `status_register_setup`
from its entry; `+0x00`, `+0x06` and `+0x08` are cleared there and
`+0x02` and `+0x04` set from the entry.  They are the SCPI model's
words: `+0x00` the condition, `+0x02` the negative transition filter,
`+0x04` the positive transition filter, `+0x06` the enable and `+0x08`
the event.  `status_condition_set` (`0x27fe8`) makes events of the
condition bits that rise through `+0x04`, `status_condition_clear`
(`0x28044`) of those that fall through `+0x02`, and `status_propagate`
(`0x280a4`) sets the parent's bit while the event and enable words
share one.

The seven registers, by the index the SCPI handlers pass, which the
`:STATus` subtree's nodes carry at `+34`:

| Register | SCPI |
| -------- | ---- |
| 0 | the Status Byte, `*STB?` and `*SRE` |
| 1 | the Standard Event register, `*ESR?` and `*ESE` |
| 2 | `:STATus:OPERation` |
| 3 | `:STATus:QUEStionable` |
| 4 | `:STATus:OPERation:POWERup` |
| 5 | `:STATus:OPERation:HOLDover` |
| 6 | `:STATus:OPERation:HARDware` |

A condition, an entry of `status_conditions` (`0x2f838`), is 6 bytes:
a kind, a register and a bit.  `status_set_bit` (`0x2820a`) looks the
condition up (a negative one in `status_negative_conditions`, `0x28720`), and by its kind
sets, clears or transfers the register's bit, or puts the condition in
the queue.  The table has 79, 0 to `0x4e`: `:DIAG:STAT:HAPP n`, n from 0
to `0x38`, raises condition n + `0x16`, and conditions `0x34` to `0x4b`
are register 6's (`outputs.md`, "The Z3805A's lamps").  The firmware's own
callers pass `status_happening` (`0x2f53c`) the condition itself, a
`status_condition_code` (`smartclock.h`): conditions `0x19` to `0x4e`
set or clear the registers' bits, or are events only, one name each
for the bits of the Z3801A guide's status register tables
(097-z3801-01, pages 4-15 to 4-17), so that `'I'` (`0x49`), which the
EEPROM's writers raise, is `STATUS_EEPROM_WRITE_FAILURE`, and `'B'`
(`0x42`), the EFC clamped, `STATUS_EFC_AT_LIMIT_SET`.  The same enum
names conditions 1 to `0x16`, which queue an SCPI error each, by that
error (`STATUS_MEMORY_ERROR`, -311), and the SCPI engine's negative
conditions, indexes of `status_negative_conditions` (`0x28720`): -1 to
-4 set Standard Event bits 5 to 2 (`STATUS_ESR_*`), the rest queue
their error (`STATUS_SCPI_SYNTAX_ERROR`, -102).

## Numeric SCPI parameters

Each numeric parameter the SCPI commands set and query has a
descriptor in ROM, `0x2c` bytes, its small tables just before it.
`scpi_numeric_get` (`0x298fc`) and `scpi_numeric_set` (`0x2982c`) are
given one.  Every setter that calls `scpi_numeric_set` pushes both a
float's value (`+0x10`) and an integer's (`+0x14`), the one it does
not use 0: for `is_integer` `PLLC_VALUE_FLOAT` it sends the float's address, from
which `pllc_request_c` takes `values[1]`, and otherwise the integer as
`values[0]` (the pushes at `0x2e5f4` and `0x2e4e6`, the reads at
`0x29886` and `0x2988e`).  Its validate routines
`clamp_float_to_step_and_limits` (`0x323fa`) and
`clamp_float_to_step_double` (`0x3244a`) return the value they
settle on, a float and a long in D0, which `:SOURce:GPSystem:ADELay`
and the position setters send.

| Offset | Field | Shown by |
| ------ | ----- | -------- |
| `+0x00` | `type`, `SCPI_PARAM_NUMERIC` (0) | `finish_scpi_cmd` switches on it (below) |
| `+0x01` | `last_index`, the values less one | `validate_num`, `nv_save` |
| `+0x02` | `nv_widths`, each value's bits in the NV register | `nv_save` ("The NV register") |
| `+0x06` | `minimum` | the queries' `MINimum` reads through it; `:GPS:EMANgle`'s is 0 |
| `+0x0a` | `maximum` | `MAXimum` reads through it; `:GPS:EMANgle`'s is 89 |
| `+0x0e` | `validate` | `validate_num` checks each new value with it, given the minimum and maximum; `clamp_to_limits` for most; `scpi_numeric_get` passes it the bounds for `MINimum` and `MAXimum` |
| `+0x12` | `changed` | `finish_scpi_cmd` calls it as each value is stored; for most a bare `rts`, `scpi_param_hook_nothing` (`0x12af0`) |
| `+0x16` | `value`, the current value, in RAM | `scpi_numeric_get` reads it; `finish_scpi_cmd` stores it |
| `+0x1a` | `done` | `finish_scpi_cmd` calls it once the values are stored |
| `+0x1e` | `flags` | 2: `finish_scpi_cmd` calls `nv_save`; 4: it writes the EEPROM record at `0x400000` (`0x30dea`) |
| `+0x26` | `is_integer`, a `pllc_value_kind`: `PLLC_VALUE_FLOAT` (0) a float, `PLLC_VALUE_INTEGER` (1) an integer, `PLLC_VALUE_LIST` (2) or `PLLC_VALUE_PAIR` (3) several | `scpi_numeric_get` converts an integer to float for the reply; `validate_num` takes 2 and 3 as several values |

| Descriptor | Parameter | Minimum | Maximum | Value |
| ---------- | --------- | ------- | ------- | ----- |
| `0x334de` | `:SAMPle:INTeger` | 0 | 256 | `0x101de4` |
| `0x3354e` | `:SAMPle:IARR` | 0 | 31 | `0x101de8` |
| `0x3367a` | `:SAMPle:FLOat` | 0 | 5 | `0x101e18` |
| `0x336da` | `:SAMPle:FARR` | -10.2375 | 10.2375 | `0x101e1c` |
| `0x339b4` | `:SOURce:PULSe:CONTinuous:PERiod` | 1 | 40000000 | `0x101f26` |
| `0x33e20` | `:SOURce:ROSCillator:LIMit:THReshold` | 3e-7 | 1 | `0x101e9e` |
| `0x33e5e` | `:SOURce:ROSCillator:HOLDover:LIMit:THReshold` | 1e-6 | 1 | `0x101ea2` |
| `0x33e9c` | `:DIAGnostic:ROSCillator:TCOefficient` | -200 | 200 | `0x101d0c` |
| `0x33eda` | `:DOUGlas:DURation` | 600 | 864000 | `0x101e94` |
| `0x33f18` | `:SOURce:ROSCillator:HOLDover:DURation:STATus:THReshold` | 1000 | 3888000 | `0x101e9a` |
| `0x33f56` | `:SOURce:GPSystem:EMANgle` | 0 | 89 | `0x101e8c` |
| `0x33f94` | `:SOURce:GPSystem:ADELay` | 0 | 999999 | `0x101e90` |
| `0x33fd2` | `:DIAGnostic:TOFFset` | -3e-7 | 3e-7 | `0x101d10` |
| `0x3409c` | `:KENneth:PREDicted:DURation` | 3600 | 604800 | `0x101ec2` |
| `0x342f8` | `:DIAGnostic:GPSystem:POSition:HOLD:RAIM:THReshold` | 3 | 65535 | `0x101ed2` |
| `0x34336` | `:SOURce:ROSCillator:HOLDover:DURation:MEASurement:THReshold` | 0 | 130000 | `0x101eda` |

The other `:SAMPle` commands' values are beside these, from the cells
`system_init` (`0x12bb4`) fills with `0x94` bytes from ROM `0x308b6`,
`0x101dda` to `0x101e6d`.  Four go through setting descriptors (value
at `+0x0c`), which their setters give `pllc_request_a`:
`scpi_value_SAMPle_BOOLean` (`0x101ddc`, descriptor `0x33454`),
`scpi_value_SAMPle_BARR` (`0x101ddd`, `0x33472`, two),
`scpi_value_SAMPle_TOGGle` (`0x101ddf`, `0x33490`) and
`scpi_value_SAMPle_TARR` (`0x101de0`, `0x334b0`, three); each query
reads its cell.  `scpi_value_SAMPle_IMULtiple` (`0x101df8`, four
longs) is the value of the descriptor at `0x335be`, which the setter
(`0x2e56c`) gives `pllc_request_d`, and `scpi_value_SAMPle_DOUBle`
(`0x101e28`) that of the one at `0x33724`, whose type byte is 3; its
query returns the 8 bytes, and its setter (`0x2e68c`) only returns 0.
The block ends with `:GPS:INITial`'s values, each labeled by its
descriptor: `scpi_value_SOURce_GPSystem_INITial_DATE` (`0x101e4a`,
three longs, the year, 1994 to 2007, month and day) and `_TIME`
(`0x101e56`, the hour, minute and second), which their setters give
`pllc_request_d`, and `_POSition_latitude`, `_longitude` and `_height`
(`0x101e62` to `0x101e6a`, a long each, milliarcseconds and
centimeters), which the setter gives `pllc_request_c` one by one; only
the descriptors refer to the cells.  Their defaults are 1961-08-22
10:48:00, a date below the descriptor's minimum, and 0, 0, 0.  The
numeric descriptors at `0x335f4` and `0x3363c`, after
`:SAMPle:IMULtiple`'s, are referred to by nothing, no handler and no
table: `scpi_param_SAMPle_unreferenced_integer`, one long, 1 to 256,
whose value `scpi_value_SAMPle_unreferenced_integer` (`0x101e08`) is
filled with 63, and `scpi_param_SAMPle_unreferenced_integers`, three,
0 to 100, whose `scpi_value_SAMPle_unreferenced_integers`
(`0x101e0c`) are filled with 0; no command of the tree is theirs.

## EEPROM records

`record_checksum` (`0x3082e`) sums a record's bytes after its first two
and returns the sum and its complement, which a record keeps in those
two bytes.  It is called on the EEPROM's records at `0x400000` (16
bytes), `0x400010` (48), `0x400060` (32) and `0x400080` (64), labeled `eeprom_parameter_record`,
`eeprom_identification_record`, `eeprom_lifetime_record` and
`eeprom_calibration_block` with their writers' types, and on
`0x94e` bytes of RAM from `0x100000`.  Each writer builds its record
on its stack, erased to `0xff` and filled, then checksummed:
`save_parameter_record` (`0x30dea`, `parameter_record`: channel B's
settings `+2` to `+8` at `+2`, the SCI's `+2` to `+5` at `+9`),
`identification_record_write` (`0x32f00`, `identification_record`:
model at `+2`, serial at `+0x14`, suffix at `+0x26`, "S" at `+0x27`),
`lifetime_record_write` (`lifetime_record`, "The lifetime record"
below) and `save_calibration_block` (`calibration_block`:
the TC at `+2`, the time offset at `+6`).  The Z3815A 4010's block
holds its EFC calibration too, `:DIAG:ROSC:EFC:DADC`, `:ASLOPe` and
`:BSLOPe` at `+0x0c`, `+0x10` and `+0x14` (`save_calibration_block`,
`efc_calibration_read`).  `nv_save` builds an
`nv_record` ("The NV register") and `reset_record_write` (`0x33238`)
a `reset_record` of `0x5c` bytes: a sequence number, the checksum,
the time and date, and 80 bytes of text.  The reset records are a log of 32,
`eeprom_reset_records` (to `0x400d40`): `reset_record_count`
(`0x33114`) counts the valid ones from the first, at most `0x20`, into
`log_entry_count`, and `reset_record_write` writes the next.

The 58503B 1.01.04 and the Z3816A 4001, which have no export, keep the
58503A 3704's layout (58503a-3704.md, "What the 58503A adds",
"EEPROM"): the same four records,
the NV register's two 160-byte slots at `0x4000c0` and `0x400160`, the
reset records, `eeprom_reset_records`, and the log pages from `0x400d80`, each
checksummed as above.  Their tags are their own: the identification
record's three bytes at `+0x27` are `CQB` and `S2`, the NV slots' first
two `CQ` and `S2`, and a slot's revision is `1.01.04` or `4001`; each
image's `nv_save` packs 23 numeric descriptors and 19 or 18 settings
(`nv_numeric_params`, `nv_setting_params`).  What each does with a
bad record, by its readers: the parameter record's SCI settings take
their defaults, which the 58503B writes back (`0x40f64`); a bad
identification record gives the model, serial number `0` and suffix
`A`; the Z3816A's bad lifetime record the date 1994-01-01, count 0 and
EFC `0x49000000` (`0x402c2`), its bad calibration block zeros
(`0x404a6`); neither NV slot good, the
defaults, saved to slot 0, the EEPROM's self-test failed and the
configuration reported lost (`nv_restore`).
The 58503B's slot erase writes `0xf0` with a setting's value, the byte
at `0x10299e`, `nv_settings.gps_utc` (`:DIAGnostic:GPSystem:UTC`'s
descriptor `0x43d40`, 0 to 3),
in a slot's first byte, and its `nv_restore`, finding both slots so
marked alike with 2 or 3, keeps that value over the defaults
(`nv_slot_erase`; `0x42b18` to `0x42b3e`).  The power-up self-test's EEPROM test is
whether the current slot is good (`selftest_nv_slot`).  The emulator's
synthetic EEPROMs for the two are built to this (`../emulator.md`, "The
EEPROM").  A 58503B's EEPROM, read with pForth, confirms it on a real
unit: the identification record's serial number at `+0x14`, suffix at
`+0x26` and `CQB` at `+0x27`; the slots' `CQ` and their checksum over
`+8` to the end; every record's checksum good; slot 0 holding the
defaults, byte for byte the synthetic image's slot but for its first
byte and sequence number, and invalidated with `0xf1` in its first
byte, the erase mark with the setting's value 1.  Its parameter
record differs from the ROM's defaults at `+8` and `+0xc`, the echo
bytes, 0 where the defaults have 1: the unit's settings, echo off,
which its port keeps in the emulator.
The 58503B's lifetime record and calibration block differ from the
58503A's.  `0x408b0` reads the lifetime record: the date at `+2` and
count at `+6` into `0x102702` and `0x102706`, and the EFC at `+0xa`, a
float, into `0x1026fe`, 524288.0 (`0x49000000`) when the bits
`0xe8000000` are all set or the checksum fails.  `0x40cf0` reads the
calibration block: `+2` into `0x10270a`, `+6` into `0x102712`, `+0x18`
into `0x10270e` (0 when erased), the cable delay's word at `+0xa`
into `0x102716`, and the oscillator type at `+0x1c` into `0x102726`
(`0x40c66`, 0 when erased); then `efc_calibration_read` takes the three EFC
calibration floats, `+0xc` the DAC-to-ADC ratio (`0x10271a`), `+0x10`
G (`0x10271e`) and `+0x14` B (`0x102722`), when none is erased, G is
not 0, and the block's type is the one in force or erased, else the type's defaults
(`0x40b5e`: G from `0x40dfc`, B 0, the ratio 16.0; loop.md, "In every
image").  The dump's calibration block holds a G of its own, which
the emulator's 58503B oscillator takes (`../emulator.md`, "The
boards").
`:PTIMe:GPSystem:POSition`'s three values (descriptor `0x4438a`) are
packed at a slot's `+0x20`, `+0x24` and `+0x28`: latitude and
longitude in milliarcseconds, 32 bits each, and the ellipsoid height
in centimeters, 24 bits signed.

<!-- address_tables.py save_calibration_block efc_calibration_read eeprom_reset_records nv_numeric_params nv_setting_params nv_restore nv_slot_erase selftest_nv_slot -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `save_calibration_block` | `0x30b24` | `0x40aa0` | `0x2fb56` | `0x32690` | `0x30c60` | `0x44f8a` | `0x404be` | `0x4173c` |
| `efc_calibration_read` | -- | `0x40baa` | -- | `0x3279a` | -- | `0x4506c` | -- | `0x41834` |
| `eeprom_reset_records` | `0x400200` | `0x400200` | `0x4001c0` | `0x400200` | `0x4001c0` | `0x400200` | `0x400200` | `0x400200` |
| `nv_numeric_params` | `0x32d62` | `0x4308a` | `0x31b62` | `0x34cc8` | `0x32d5e` | `0x474c4` | `0x42648` | `0x43bda` |
| `nv_setting_params` | `0x32dbe` | `0x430e6` | `0x31bb6` | `0x34d24` | `0x32db2` | `0x47524` | `0x426a4` | `0x43c36` |
| `nv_restore` | `0x32796` | `0x42a8c` | `0x31630` | `0x346fc` | `0x3282c` | `0x46ef8` | `0x4207c` | `0x4360e` |
| `nv_slot_erase` | `0x32758` | `0x42a44` | `0x315f8` | `0x346be` | `0x327f4` | `0x46eba` | `0x4203e` | `0x435d0` |
| `selftest_nv_slot` | `0x18dda` | `0x28eda` | `0x1897c` | `0x1914c` | `0x18c74` | `0x29414` | `0x28e52` | `0x28b08` |
<!-- end address_tables.py -->

## The serial settings

Each serial port's settings are a record in RAM: `duartb_settings`
(`0x101f58`, `duartb_settings_record`, 9 bytes) for DUART channel B and
`sci_settings` (`0x101f50`, `sci_settings_record`, 6 bytes) for the
SCI.  The `:SYSTem:COMMunicate` handlers take the port from their
parameters' first word: 0 picks channel B's, so channel B's are
`SERial1`'s and the SCI's `SERial2`'s.  The `:BITS` and `:SBITs`
setters refuse any other port, and `:PARity ONE` is refused on port 0
(status `0xb`), the rules 097-59551-02 gives for PORT 1 and PORT 2
(pp. 4-13, 5-80, 5-83, 5-84); `:PRESet`'s two actions,
`duartb_settings_preset` (`0x30ea0`) and `sci_settings_preset`
(`0x30ed4`), copy channel B's and the SCI's defaults.  The setters
store each value through a setting descriptor (`0x33328` to `0x333dc`, and
`0x33aa2` to `0x33afc`) whose flags write the EEPROM record.

| Field | Values | Read by |
| --- | --- | --- |
| `baud` (`+2`) | `serial_baud`: `SERIAL_BAUD_1200` (0), `SERIAL_BAUD_2400` (1), `SERIAL_BAUD_9600` (2), `SERIAL_BAUD_19200` (3) | `duartb_baud_from_settings` (`0x1d632`); `sci_init` and `sci_reconfigure` pass it to `sci_baud_set` (`0x1f6ca`); `:BAUD?` (`0x302c4`) |
| `parity` (`+3`) | `serial_parity`: `SERIAL_PARITY_NONE` (0), `SERIAL_PARITY_EVEN` (1), `SERIAL_PARITY_ODD` (2); the SCI's also `SERIAL_PARITY_ONE` (3), `ONE`, its top bit set | `duartb_mode_from_settings` (`0x1d594`), `sci_init` (`0x1fdb6`), `sci_reconfigure` (`0x1fffa`), `:PARity?` (`0x3051a`) |
| `xon_xoff` (`+4`) | nonzero `XON`, 0 `NONE` | `duart_init` (`0x1d93e`), `duartb_reconfigure` (`0x1dc7e`), the SCI's two, `:PACE?` (`0x30460`) |
| `eight_bits` (B `+6`) | 1 eight, 0 seven | `duartb_mode_from_settings`, `:BITS?` (`0x30388`) |
| `two_stop_bits` (B `+7`) | 1 two, 0 one | `duartb_mode_from_settings`, `:SBITs?` (`0x305be`) |
| `echo` (B `+8`, SCI `+5`) | nonzero `FDUPlex ON` | the drivers' init and reconfigure, `:FDUPlex?` (`0x301bc`) |

The SCI's `parity` carries its data bits too: eight with none, seven
with the rest, as 097-59551-02 gives PORT 2 (p. 2-9) and as its
`:BITS?` answers.  The values and the defaults, 9600, no parity, eight
bits, one stop bit, no pacing, echo on (`0x30a34` and `0x30a2c`), are
those 097-59551-02 gives (pp. 2-9, 5-80 to 5-84).  With
`nv_settings.serial_restricted` (`:DIAG:SER1:RESTricted`) set,
channel B's `parity` and `eight_bits` changed hooks,
`duartb_parity_restrict` (`0x3086a`, also `:DIAG:SER1:RESTricted`'s)
and `duartb_eight_bits_restrict` (`0x3088c`), clear the other when
both would be set.  Each driver's `echo` is its `putc` with echo on
and a bare `rts` with it off, `duartb_echo_none` (`0x1d570`) or
`sci_echo_none` (`0x1f6c8`).  Channel B's `field_05` is
saved and restored, and has a descriptor (`0x33364`) no setter uses;
the two `field_00` bytes only the defaults' copy writes.

The parameter record at EEPROM `0x400000` is 16 bytes: the checksum at
`+0`, channel B's `+2` to `+8` at `+2` to `+8`, the SCI's `+2` to `+5`
at `+9` to `+0xc`, and `0xff` to the end.  `save_parameter_record`
(`0x30dea`) builds and writes it.  `parameter_record_read` (`0x30d2e`)
loads only channel B's settings from it, or copies their defaults when
the checksum fails, and always copies the SCI's defaults: its saved
settings are never read back, though the manual has every setting
survive power-up (pp. 5-80 to 5-84).

## Globals the console prints

The console's print words label what they print, so the firmware names
its own globals; the format and the word that prints each are the
evidence.

### The GPS task's state

`gps` (`gps_state`, `0x55a` bytes) holds what the GPS
task's decoders store of each Oncore message and the task's own state
after them.  It is cleared as one, `memset(&gps, 0, 0x55a)`, and 27
functions address it through a base register, at offsets `0x1` to
`0x556`.  Each message's record sits at the cell the message table
(`oncore/z3805a-3543b.txt`) gives its decoder, in the table's order;
its fields are the VP Oncore reference's
(`third_party/motorola/VPCommands.pdf`), in the message's order.  A
decoder copies a field, a byte, word or long, or runs a field table
through `oncore_decode_fields` (`0x4f02a`), a byte code: n copies n
bytes, `00` skips a RAM byte, `0x85` writes a sign byte for the next,
`0x84` writes 0, `0x83` writes 0 for a byte it drops, `0x82` drops
one, `0xc1` and up repeat the group to `0x81` `0x100` less that many
times, and `0x80` ends; a group does not nest.  The tables pad some
messages so their words and longs fall on even addresses.  "ROM
tables" gives each table's extent.

| Offset | Member | Message | Printed after |
| ------ | ------ | ------- | ------------- |
| `+0x001` | `time`: hour, minute, second | `@@Aa` | `TIME` |
| `+0x004` | `gmt_offset`: sign, hours, minutes | `@@Ab` | `GMT CORR` |
| `+0x008` | `date`: month, day, a word of year | `@@Ac` | `DATE` |
| `+0x00c` | `position`: latitude, longitude (mas), GPS and MSL heights (cm) | `@@Ad`, `@@Ae`, `@@Af` | `LAT`, `LON`, `GPS HGT`, `MSL HGT` |
| `+0x01c`, `+0x01d` | `mask_angle`, `satellite_select` | `@@Ag`, `@@Ah` | `ELEV MASK`, `SELECTION` |
| `+0x01e` | `manual_satellites[6]`, by channel (the decoder `0x4efd6` stores at channel - 1) | `@@Ai` | |
| `+0x024`--`+0x02a` | `xdop_type`, `xdop_hysteresis`, `xdop_threshold`, `hdop_threshold` | `@@Aj`, `@@Ak`, `@@Al`, `@@AC` | |
| `+0x02c` | `ignored_satellites`, a bit a satellite | `@@Am` | |
| `+0x08e` | `almanac_update` | `@@An` | |
| `+0x0a4`, `+0x0a5` | `ionospheric_correction`, `fix_algorithm` | `@@Aq`, `@@Ar` | `FIX ALG` |
| `+0x0a6` | `hold_position`: latitude, longitude, height | `@@As` | `POS HOLD` |
| `+0x0b2` | `hold_height_type`: `ONCORE_HEIGHT_GPS` (0), the GPS ellipsoid, `ONCORE_HEIGHT_MSL` (1) | `@@As` | |
| `+0x0b4` | `position_hold` | `@@At` | |
| `+0x0bb`, `+0x0bc` | `altitude_hold`, `utc_time` | `@@Av`, `@@Aw` | |
| `+0x0be` | `epoch_offset`, ms | `@@Ax` | |
| `+0x0c0`, `+0x0c4` | `pps_offset`, `pps_cable_delay` | `@@Ay`, `@@Az` | `1PPS OFFS`, `CABLE DLY` |
| `+0x0c9` | `application_type` | `@@AB` | `APPL` |
| `+0x0ca`, `+0x0cb` | `position_fix_threshold`, `differential_output_threshold` | `@@AD` | `POS FIX THR`, `DIF OUT THR` |
| `+0x0cc`, `+0x0cd` | `status_received`, which the status monitor sets on a fresh `@@Ba`; `status_rate`, the seconds between them last requested | | |
| `+0x0ce` | `status`, 63 bytes (table `0x50fd2`): date, time, fraction, position, velocity, heading, DOP, counts, six channels' satellite, mode, signal and status, and the receiver status | `@@Ba` | `print_stat`'s page |
| `+0x10e`, `+0x10f` | `reference_qualified`, `status_reported`: the receiver status below before the PPS check, and its code held while it is 5 to 8 | | |
| `+0x110` | `visibility_received`, which `@@Bb`'s decoder sets | | |
| `+0x112` | `visibility`: a count, then 12 satellites of 10 bytes (table `0x50fd8`): satellite, Doppler, elevation, azimuth, health | `@@Bb` | `Visible Sats` |
| `+0x18d` | `xdop_table`, copied as it comes (`0x50fe2`): type, count, mode, 9 combinations of an xDOP and six satellites | `@@Bc` | `xDOP TYPE` |
| `+0x1da` | `almanac`: the RAM's and the EEPROM's valid flag, week, time, count and satellites | `@@Bd` | |
| `+0x2a8` | `corrections`, 64 bytes (table `0x50ff6`): the time, then six channels' satellite, range and rate corrections and issue of data | `@@Ce` | `GPS TIME`, the pseudorange page |
| `+0x2fa` | `raim_received`, which the status monitor sets on a fresh `@@Bn` | | |
| `+0x2fb` | `raim`, 63 bytes (table `0x50fe6`): rate, on, alarm limit, 1PPS mode and rate, the time to the next pulse, pulse status and sync, solution and RAIM status, sigma, sawtooth, six channels' time estimates | `@@Bn` | `SAWT ERR`, the Time RAIM page |
| `+0x33a`, `+0x33c` | `leap_second_pending`, `self_test` (14 bits kept) | `@@Bj`, `@@Ca` | |
| `+0x344` | `extension`, 62 bytes: five DOPs, magnetic variation, velocity north, east and up, correction age, ECEF x, y and z, six URAs, the ten elements of the least-squares A-1 matrix, clock bias, oscillator offset | `@@Bk` | the DOP, `VEL`, `ECEF`, `URA` and clock lines |
| `+0x3ec` | `fix_mode` | `@@Cg` | |
| `+0x3ee`, `+0x3ef` | `receiver_id_received`, which `@@Cj`'s decoder sets; `receiver_id`, ten lines, each line's CR made a NUL and its LF dropped (table `0x51004`) | `@@Cj` | |
| `+0x506` | `average_count` | | |
| `+0x50a`--`+0x522` | `average_latitude`, `_longitude`, `_height_gps`, `_height_msl`, doubles | | `AVG LAT`, `LON`, `HGT` |
| `+0x52a`--`+0x534` | the receiver status: `reference_valid`, `pps_dead`, `status_code`, `reference_valid_override`, `validation_start`, `status_code_reset` | | |
| `+0x53a`--`+0x53c` | `surveying`, `raim_assessment` (`GPS_RAIM_INACTIVE`, `GPS_RAIM_OK`, `GPS_RAIM_ALARM_DETECTED`, `GPS_RAIM_ALARM`, 0 to 3), `pps_check_disabled` | | `Assessment:` |
| `+0x53d`--`+0x556` | the monitors: `receiver_health_failed`; the command monitor's `enabled`, `state`, `query`, `time`, `error`, `failed`; the status monitor's `enabled`, `state`, `time`, `status_last_time`, `status_repeat_count`, `timed_out`, `failed` | | `GPS Receiver Health`, `Command Monitor`, `Status Monitor` |

`@@Ba`'s decoder `0x4f59a`, in fix mode, adds its latitude, longitude
and heights to the averages, counting `average_count`, while position
hold is off, bit 5 of the receiver status is set, and either the byte
at `0x101e98` is 1 or the count is below `:DOUGlas:DURation`.  The print shows latitude and longitude as "ms"; the
reference's unit is the milliarcsecond.  `@@As`'s height goes through
a decoder of its own (`0x4efb4`) rather than the table's cell, which
stores it at `hold_position.height` and its type at
`hold_height_type`.  `gps_print_extension` prints the matrix as the
triangle the reference numbers it in.

`gps_receiver_status_update` keeps the receiver status the holdover
code reports, a `gps_sync_status`: `status_code` is `GPS_SYNC_ABSENT`
(1) while the PPS is dead, `GPS_SYNC_NOT_TRACKING` (2) after a reset,
`GPS_SYNC_INACCURATE_POSITION` (3) while tracking,
`GPS_SYNC_RAIM_ERROR` (4) while holding or surveying, and once the
receiver qualifies, `GPS_SYNC_ASSESSING` to `GPS_SYNC_ASSESSING_77`
(5 to 8) through a 30 s validation, at 27, 53 and 77 % of it, then
`GPS_SYNC_VALID` (9), when `reference_valid` is set
(`:GPS:REFerence:VALid?`).  The byte at `0x100c68` overrides it,
`GPS_REFERENCE_OVERRIDE_VALID` (1) valid and
`GPS_REFERENCE_OVERRIDE_INVALID` (0xff) invalid; `gps_init` clears it and no code sets it.
The command monitor queries the receiver from the list at `0x50e5e`
while it is idle and fails when a command goes unanswered; the
status monitor watches that `@@Ba` keeps coming, at most 15 times its
rate apart, and that its time advances, and fails after a second
miss.  `gps_print_process_monitor` prints both.

`pllp_task` copies the whole of `gps`, `0x155` longs, to
battery-backed RAM at `0x100004`, and `system_init` copies it back
after a reset that was neither external nor a power-up, as
`loop.md` describes for 3704's blocks.

The members of `gps` and `pll` still named `field_` and an offset,
and the pad bytes of the descriptors and `fpga_bit_table`, are bytes
no instruction refers to but these copies and the clears: the gaps
between the Oncore cells the decoders fill, and padding.

Whether the original was one structure or one source file's statics,
which a compiler can lay out together and reach through a base
register in the same way, the code cannot say.  Its records are byte
layouts, not a compiler's: `@@Ba`'s is 63 bytes, and `@@Bc`'s and
`@@Bn`'s begin at odd addresses, with words at odd offsets within them
that a 68000 compiler would pad.  The header packs it, and
`check-layout.c` checks every member's offset that a decoder or a
print gives.

The Z3815A 4010's `gps` (`0x678` bytes, cleared by
`gps_init`) has no Oncore messages to decode: its records are
the 58503A 3704's, which the code carried from it reads, at its own
offsets, and the GT-74's NMEA sentences follow the receiver ID, each a
record its decoders' table (`0x5e32a`) fills field by field and whose
commits copy into the 58503A's records (`gps_nmea.c`).  Against the
58503A's: the engine's cable delay correction, a word at `+0x0ce`, puts
`status_received` at `+0x0d4`; rrm's satellites, which nothing reads,
are at `+0x19a`, the xDOP table at `+0x19f`; the time RAIM record, at
`+0x30c`, has a long alarm limit of 10 ns and `raim_received` after it
(`+0x358`); the sentences are at `+0x528` to `+0x5ed`, and from
`field_5ee` on each field is `0xd0` bytes further in, `average_count`
at `+0x5f0`, the references at `+0x614`, the monitors from `+0x640`
([`records/firmware-z3815a-4010-waves.md`](../records/firmware-z3815a-4010-waves.md);
its `check-layout.c`).  Its
dispatch, `nmea_sentence_decode`, reads `nmea_sentences` (`0x5e32a`):
each sentence's name after `GP`, its length and commas, exact where
positive, and its fields' list, `nmea_field_entry`s of a field's
number, its length, its decoder and the place it stores, the list
ending at number 0, the sentence's name, whose decoder is its commit.
`gps_request_translations` (`0x5e6d4`) gives each Oncore request the
task still sends its GT-74 one, by code and argument mode.

<!-- address_tables.py gps -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `gps` | `0x100e50` | `0x1011e0` | `0x100c68` | `0x1012e8` | `0x100c6a` | `0x100f2c` | `0x100ebc` | `0x100e66` |
<!-- end address_tables.py -->

### The loop's state

`pll` (`pll_state`, `0x3d6` bytes) is the loop's state
block (`../screen-format-strings.md`, "Mode suffixes"): its stage at
`+0`, the manual flag at `+0x12`, the recovery and fine sub-states at
`+0x15` and `+0x17`.  It is cleared as one, `memset(&pll, 0, 0x3d6)`,
and ends where `interval_mean` begins.  `pr_efc` prints `efc`
(`+0x32`, a float) and `pll_rep` `tfom` (`+0x36`, a float, "tfom =
%.1e secs"); `max_loop_time` (`0x101e84`, a float) is outside it.

The EFC history, `pll.efc_history` (`+0x4a`, `efc_ring`, `0x366`
bytes, cleared as one with `memset` too), is a ring of 64 averages of
the EFC.  `efc_history_update` (`0x4137e`) adds the EFC, less the
temperature coefficient (`:DIAG:ROSC:TCO`) times an ADC reading, to
`efc_sum` each sample in some states, counting `summed_count`, and
each 2700 samples (`sample_count`) stores an entry at `stop_ptr` and
advances it, pushing `start_ptr` on when the ring is full.  Its debug
message names the arrays: "e_avg= %.1f time= %f weight= %d log= %.2f
tfom= %.1e".

Its other named fields, by the routines that use them:

| Offset | Field | Use |
| ------ | ----- | --- |
| `+0x01` | `previous_stage` | `pllp_task`'s copy of `stage` |
| `+0x02` | `powerup_countdown` | readings `powerup` waits before checking the clock against GPS: 25, then 2 more each time the check is not yet decided |
| `+0x03` | `powerup_state` | `powerup`'s sub-state, the ladder of `../screen-format-strings.md` |
| `+0x04` | `powerup_reference_lost` | set past state 3 when GPS or its PPS goes or temporary mode starts; `powerup` returns to state 3 |
| `+0x06` | `reference_check_state` | `pll_reference_check`'s sub-state |
| `+0x0c`, `+0x0e`, `+0x10` | `startup_state`, `normal_state`, `holdover_state` | `startup_pll`'s, `pll_normal`'s and `holdover`'s sub-states |
| `+0x11` | `hold_causes` | why the loop holds over, a set of `pll_hold_cause` bits as the console's `pr_hold_cause` prints them: `HOLD_CAUSE_MANUAL` (1), `HOLD_CAUSE_GPS` (2), `HOLD_CAUSE_TI_ERROR` (4), `HOLD_CAUSE_TI_LIMIT_EXCEEDED` (8), `HOLD_CAUSE_HARDWARE_FAILURE` (0x10), `HOLD_CAUSE_TEMPORARY_MODE` (0x20), `HOLD_CAUSE_1PPS_SELECTION` (0x40); `HOLD_CAUSE_GPS_COMMAND_MONITOR` (0x80), which `pr_hold_cause` does not print, is set by `holdover_recovery` while `gps.command_monitor_failed` is set and cleared by `holdover` once it is not, and `enter_holdover` logs it as `LOG_HOLDOVER_STARTED` (0x14), a plain "Holdover started" |
| `+0x13` | `ti_limit_override` | `holdover` checks the TI limit while it is 0; `pll_init` and `holdover` clear it, and `holdover_recovery_limit_ignore` (`0x45b0c`), `:ROSC:HOLDover:RECovery:LIMit:IGNore`'s action, sets it in holdover with no cause but the TI limit's |
| `+0x14` | `recovery_countdown` | `holdover_recovery`'s, as `powerup_countdown` |
| `+0x16` | `coarse_state` | `coarse`'s sub-state |
| `+0x18` | `frequency_adjusted` | set when `fine` applies a frequency correction; `holdover_within_limit` counts the limit exceeded while it is |
| `+0x1a` | `fine_retries` | `fine`'s failed attempts, a word; it gives up past 9 |
| `+0x20` | `aging_state` | `efc_history_update`'s: `PLL_AGING_SETTLING` (1) once it has stored the EFC and the first uncertainty, `PLL_AGING_COLLECTING` (3) once the ring holds the aging fit's entry; holdover uses the fit only at `PLL_AGING_COLLECTING` |
| `+0x24`, `+0x25` | `gps_diag_state`, `gps_diag_substate` | `gps_diag_sequence`'s |
| `+0x26` | `gps_init_state` | `gps_init_sequence`'s, which `powerup` waits past `PLL_GPS_INIT_HOLD_OFF_ACK` (13) for |
| `+0x28`, `+0x2a` | `leap_check_timer`, `leap_check_requested` | `gps_leap_sequence` asks again when the word wraps; `pll_stage_status` sets the request |
| `+0x2b` | `leap_check_state` | `gps_leap_sequence`'s |
| `+0x2c` to `+0x30` | `leap_ack_state`, `leap_ack_requested`, `leap_ack_done`, `leap_ack_again` | `gps_leap_ack`'s, which measures the GPS-UTC offset: it switches `@@Aw` to the other time scale, takes the difference of the two times and sets the offset, then switches back; `powerup` and `holdover_recovery` wait for it |
| `+0x3a` | `predicted_uncertainty` | a float from the curv task's aging fit; `:KENneth:PREDicted?` returns it |
| `+0x46` | `frequency_tolerance` | a float, 1e-8 at first: the offset `fine` accepts, and the rate the holdover limit grows by |
| `+0x3b0`, `+0x3b4` | `ti_filtered`, `efc_base` | floats in `startup_pll` and `pll_normal`: the TI filtered with weight 29.75 / tau, and the EFC less the current term, which the proportional term and the integral are added to |
| `+0x3b8` | `loop_time_constant` | a float, 150 s at first and at most `max_loop_time` |
| `+0x3c4` to `+0x3c6` | `led_gps_lock`, `led_holdover`, `led_tmh_valid` | the lamps, as `:LED:GPSLock?`, `:HOLDover?` and `:TMHValid?` read them and `leds_update` writes them |
| `+0x3bc`, `+0x3c0` | `holdover_start_time`, `holdover_start_date` | `get_date_time`'s as `holdover` starts |
| `+0x3c8` | `holdover_duration` | `:ROSCillator:HOLDover:DURation?` |
| `+0x3cc`, `+0x3d0` | `reference_uptime`, `reference_seconds` | the uptime and the FPGA's seconds count `clock_set_from_reference` sets the clock from |
| `+0x3d1` to `+0x3d3` | `fpga_configuration`, `fpga_loaded`, `loop_running` | the first is a `fpga_configuration_index`: `pll_init` starts it at `FPGA_CONFIGURATION_LAST` (1), `fpga_configurations.last` (ROM `0x21e2c`), `fpga_setup` sets it to the configuration it loaded, `FPGA_CONFIGURATION_COUNTER`, and `fpga_load_test` loads it again if it is below `last`, else `FPGA_CONFIGURATION_COUNTER` (0), so always that; `fpga_setup` also sets the second, which the PPS checks wait for, and `pll_restart` keeps both; the third is 0 in diagnostic mode and read by nothing |
| `+0x3d4` | `sync_requested` | `sync_perform` syncs whatever the TI while it is set, then clears it |
| `+0x3d5` | `field_3d5` | read by the GPS receiver status and `status_snapshot`; nothing writes it but the block copy |

| Offset | Field | Shown by |
| ------ | ----- | -------- |
| `+0x000`, `+0x001` | `start_ptr`, `stop_ptr` | `pll_rep`'s `start ptr`, `stop_ptr`; the ring's indexes, `& 0x3f` |
| `+0x002` | `loop_settled` | set by `startup_pll` when it settles with no aging fit yet; `efc_history_update` then takes `aging_state` to `PLL_AGING_COLLECTING` (3) |
| `+0x004` | `sample_count` | counted to 2700 |
| `+0x008` | `summed_count` | the samples summed |
| `+0x00a` | `averages[64]` | `e_avg`, `efc_sum / summed_count`; `pll_rep`'s `last efc average` |
| `+0x10a` | `weights[64]` | `weight`, 1 to 3 by `summed_count` |
| `+0x14a` | `times[64]` | `time` |
| `+0x24a` | `logs[64]` | `log`, -1 when `time` is at most 1 |
| `+0x34a` | `efc_sum` | the sum |
| `+0x352` | `drift` | `pll_rep`'s `current drift`, times `5.4e-8`, per day |
| `+0x35a` to `+0x362` | `fit_a`, `fit_b`, `fit_c` | the curv task's aging fit, a + b·y + c·ln y (`loop.md`, "The aging fit"), which `aging_fit_collect` copies in and `holdover` and `startup_pll` predict the EFC from |

The Z3815A 4010's `pll` (`0x3ee` bytes, cleared by
`pll_init`) is its own, each field where its code reaches it
(`make record-access`) and named as the 58503A 3704's field of the
instruction `image_diff.py` aligns with it
([`records/firmware-z3815a-4010-waves.md`](../records/firmware-z3815a-4010-waves.md);
its `check-layout.c`).  Against the
58503A's: three TIs (`ti0` to `ti2`) and the state of the n3 lock pll stage
(`n3_lock_state`, `+0x1a`, the states `pr_pll` names "wait1" to
"exit2") come before the hold causes, which are at `+0x1e`, so that the
fields from there to `predicted_uncertainty` (`+0x4a`) are each 14
bytes further in, `efc` at `+0x42` and `tfom` at `+0x46`; the measured
time uncertainty, `pr_bad_act`'s "tunc:meas" (`+0x4e`), follows, and its
"valid" flag is near the end (`+0x3ec`); the EFC history (`+0x5e`,
`0x354` bytes) holds 32 entries, not 64, with the entry a new one
replaces kept after each array but the logs' and each entry's fit a,
b and c in three arrays more; the aging term and the loop's EFC step
follow it (`+0x3b2`, `+0x3b6`); and the holdover start's uptime
(`+0x3d4`) is where the 58503A's has a long nothing reads.  Which
reference the loop takes, the GPS's 1PPS or the external, is at
`+0x3ea`.  The normal loop's state is at `+0x1c` (`normal_state`).  The
fields no code reaches are named by their offsets.  Its `loop_steering`
is the 58503A's `loop_steering_state`, and the readings' flags after
it, `interval_tick_wait`, the replaced reading's (`0x102785`) and
`interval_armed_without_pps`, sit before `fine`'s readings
(`0x102788`) as the 58503A's do.

The Z3815A 4010's OCXO is on a bit-serial link the code calls the
puck's, whose record, `puck` (`0x102374`, `0x2c` bytes, `puck_link`), is
its own, laid out by its code (`make record-access`; its
`check-layout.c`): the ADC reading the EFC should give (`+0x00`, the EFC
times `:DIAG:ROSC:EFC:DADC`), the correction drawn from the reading and
the EFC written with it (`+0x04`, `+0x08`), a flag that the next
correction starts again (`+0x0c`), the frames since the EFC was set
(`+0x0e`), the "EFC ADC out of range" flag (`+0x12`), whether the link is
alive and the uptime it lapses at (`+0x13`, `+0x14`), the frame as
shifted in, seven bytes and its length (`+0x18`, `+0x1f`), the last good
frame's first byte, its status byte and the two copies the `puck` word
prints as "status1" and "status2" (`+0x20` to `+0x23`), and the shift's
state, a frame begun, the byte's address and its bits (`+0x24`, `+0x26`,
`+0x2a`).  What the status byte's bits but bit 0 ("puck warm") and the
`0xa1` frames carry is not established
([`z3815a-4010.md`](z3815a-4010.md), "Not established").

The n3 lock pll stage keeps its own state apart from `pll`, `n3_lock`
(`0x102d60`, `0x3e` bytes, `n3_lock_fields`): the pForth word
`n3_phase`'s phase (`+0x00`), the card seating error and its count
(`+0x04`, `+0x36`), the passes it steers and measures the phase offset
in (`+0x06`, `+0x0a`, `+0x34`), the phase offset (`+0x0e`), its loop's
integral, gains and TI average (`+0x12`, `+0x1a`, `+0x1e`, `+0x38`), the
frequency offsets (`+0x22`, `+0x26`) and the slew's offset (`+0x2a`).
After it, `efc_calibration` (`0x102d9e`, `0x36` bytes,
`efc_calibration_fields`) is the OCXO calibration's measurement: its
step, the EFC's point, ten frequency offsets from `+0x04` and the ADC's
two readings at `+0x2c` and `+0x30`.

The `:DIAGnostic:ROSCillator:PTESt` time uncertainty test's run is
`ptest` (`0x1026fe`, 10 bytes, `ptest_run`): its state (`ptest_state`,
off, armed, running, passed, failed, as `:PTESt:STATe?` names them),
the EFC history entries in a row within its bound (`+0x01`) and the
uptimes it started and ended at (`+0x02`, `+0x06`).

<!-- address_tables.py pll pll_init loop_steering interval_tick_wait -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `pll` | `0x102476` | `0x102bb2` | `0x10215a` | `0x102c14` | `0x102162` | `0x10286e` | `0x10282c` | `0x10269a` |
| `pll_init` | `0x475ac` | `0x4c6de` | `0x4739c` | `0x47e54` | `0x473d2` | `0x50b4c` | `0x4af24` | `0x4c9a0` |
| `loop_steering` | `0x102370` | `0x102aa8` | `0x102056` | `0x102b0a` | `0x10205e` | `0x102768` | `0x102728` | `0x102590` |
| `interval_tick_wait` | `0x10238c` | `0x102ac4` | `0x102072` | `0x102b26` | `0x10207a` | `0x102784` | `0x102744` | `0x1025ac` |
<!-- end address_tables.py -->

### Others

The other exchanges, from their `create_x` calls, and the routines
whose messages name them:

| Exchange | Id kept at | Created by | Taken and given back by |
| -------- | ---------- | ---------- | ----------------------- |
| `drtR`, `drtW` | `0x103102`, `0x103106` | `duart_init` (`0x1d93e`) | |
| `sciR`, `sciW` | `0x103150`, `0x10316c` | `sci_init` (`0x1fdb6`) | `sci_lock` (`0x1fd0e`), `sci_unlock` (`0x1fc20`): "Unable to acquire/release SCI token" |
| `eepx` | `0x101d18` | `eeprom_init` (`0x30f10`) | `eeprom_lock` (`0x30fae`), `eeprom_unlock` (`0x3105e`): "Unable to acquire/release eepx token" |
| `spoo` | `0x1032f8` | | |

The GPS print words do not print: each leaves a code in the mailbox at
`0x10256c` (`gps_command`, `gps_command_mailbox`: the code, four long
arguments from `+2`, and at `+0x12` the request code `0x20` sends as it
is), which `gps_command_send` (`0x470aa`) turns into a request to the
GPS task, sent with `gpsx_send`.  The GPS task gives requests `0x31` to `0x45`
to `gps_console_request` (`0x4c572`), whose cases print the pages:

| Word | Code | Request | Printer |
| ---- | ---- | ------- | ------- |
| `print_stat` | 1 | `0x32` | `gps_print_status` (`0x49054`) |
| `print_vis` | `0xf` | `0x33` | `gps_print_visibility` (`0x48fac`) |
| `print_ext_msg` | `0x12` | `0x34` | `gps_print_extension` (`0x48300`) |
| `print_bc` | `0x10` | `0x35` | `gps_print_best_combinations` (`0x48224`), "xDOP ... VALID COMBOS" |
| `pr_gps_id` | `0x13` | `0x36` | `gps_print_id` (`0x493c0`) |
| `pr_1pps` | `0x14` | `0x37` | `gps_print_1pps` (`0x4c9e2`) |
| `pr_gps_istate` | `0x1e` | `0x38` | `gps_print_instrument_state` (`0x489a0`), "Instrument State Settings" |
| `pr_time_raim` | `0x15` | `0x39` | `gps_print_time_raim` (`0x484de`) |
| `pr_avg` | `0x1d` | `0x3a` | `gps_print_average` (`0x48ea0`) |

`gps_print_pseudorange_corrections` (`0x487f6`) prints "Pseudorange
Correction Status"; what calls it is not traced.

## What the prints name

Every `printf`-family call (`printf`, `sprintf`, `debug_printf`,
`debug_sprintf`, `printf_polled`, `log_write`; 306 calls, 681
conversions) was read for what it prints: each conversion paired with
its argument, the argument followed through the assignments before it
to the cell or member it reads, and labeled by the format's text before
and after it and any string literal a `%s` before it prints.  A value
computed from cells, such as a difference, does not name them.  There
is no `scanf`; input is parsed by the SCPI parser and two `atoi` calls.

**The GPS link's counters**, `gps_counts` (`gps_statistics`,
`0x36` bytes, cleared with one `memset`), all words, are the
"GPS Process Monitor" page (`gps_print_process_monitor`):

| Offset | Fields | Printed as |
| ------ | ------ | ---------- |
| `+0x00`--`+0x0a` | `received`, `sent`, `jammed`, `sent_errors`, `received_errors`, `jam_errors` | `Msgs Rcvd`, `Msgs Sent`, `Msgs Jam` and each line's `Errors` |
| `+0x0c`, `+0x10`--`+0x1a` | `successes`, `rejects`, `timeouts`, `busy`, `aborts`, `no_command`, `no_query` | `Success`, `Reject`, `Timeout`, `Busy`, `Abort`, `No Cmd`, `No Qry` |
| `+0x1c`, `+0x1e`, `+0x2c` | `unknown_command`, `unknown_sender`, `unknown_response` | `? Cmd`, `? Sndr`, `? Resp` |
| `+0x20`--`+0x26` | `commands_sent`, `responses_read`, `e_retries`, `t_retries` | `Cmds Sent`, `Resp Read`, `E Retry`, `T Retry` |
| `+0x28`, `+0x2a` | `raim_detected`, `raim_alarms` | the Time RAIM page's `# Alarms: %d (%d detected)` |
| `+0x2e`, `+0x30` | `frame_errors`, `checksum_errors` | `Frame`, `Cksum` |
| `+0x32`, `+0x34` | `command_monitor_failures`, `status_monitor_failures` | `Command Monitor ... %5d failures`, `Status Monitor ...` |

The Z3815A 4010's (`0x3c` bytes) is the
same to `commands_sent`, then `responses_read` a long, the rest two
later, and two more, printed `Addr` and `Data` (`+0x34`, `+0x36`),
beside `Frame` and `Cksum`, which its NMEA framer counts; its monitors' failures
are at `+0x38` and `+0x3a`
([`records/firmware-z3815a-4010-waves.md`](../records/firmware-z3815a-4010-waves.md)).

<!-- address_tables.py gps_counts gps_print_process_monitor -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `gps_counts` | `0x101524` | `0x10192a` | `0x1017ba` | `0x101a8a` | `0x1017bc` | `0x10161c` | `0x101606` | `0x101552` |
| `gps_print_process_monitor` | `0x4d55e` | `0x53a18` | `0x4ca2a` | `0x4ebc8` | `0x4ca6c` | `0x58cb2` | `0x516da` | `0x53666` |
<!-- end address_tables.py -->

`gps_last_command` (`0x1017f2`) points at the command `gpsm_task`
runs, `gps_running_command` on its stack: the request it took from the
ring, whose `+8`, `+0xa` and `+0xc` the page prints as `Sender`,
`Cmd #` and its kind, then where it is in the request's script, and the
message it last sent -- its code, query form, length and bytes, from
`+0x1e` -- which `gps_response_match` matches each response against
and `command_log_add` logs; `gps_last_program_message` (`0x101216`) is the "Last Rcvr
Prgm Msg", `(none issued)` when empty, and the first 20 bytes of
`gps_response_buffer` (`0x101266`), the "Response Buffer", in hex; the
buffer runs to `gps_response_cursor` (`0x10138c`), 294 bytes, the
longest response's, `@@Cj`'s.  `gps_receive`
(`0x4b846`) frames the engine's messages into it from their `@`,
through `gps_response_cursor`, counting frame errors.

**The receiver ID**, `gps.receiver_id` (`oncore_receiver_id`), takes its
fields from `gps_print_id`: `Copyright Notice`, `Software P/N`,
`Software Version`, `Software Revision`, `Software Date`, `Model
Number`, `Hardware P/N`, `Serial Number`, `Manufacture Date` and
`Installed Options`, 34 bytes and nine of 27, as `@@Cj`'s table lays
them.  `gps.correction_average` and `correction_deviation` (`+0x2e8`,
`+0x2f0`, doubles) are the pseudorange page's `AVG` and `STD DEV`.

**The time code.**  `timecode_update` (`0x13c50`) builds the
`:PTIMe:TCODe?` message in `tcode_message` (`0x10386f`) exactly as the
Z3801A manual gives it (097-z3801-01, "Detailed Description of the Two
Time Code Formats"): `T1#H%08X` or `T2%04d%02d%02d%02d%02d%02d`, then
t, f, l, r and v, then the checksum, cc.  So t is `tfom_code`
(`0x13a48`) of `pll.tfom`; f `get_ffom` (`0x42a18`), which `pll_rep`
prints as `ffom`; l is `0` unless `nv_settings.leap_pending` (`0x101ece`), and then
`-` when `nv_settings.leap_minute_length` (`0x101eca`) is 59 and `+` otherwise; r
is `status_request_service` (`0x102eb6`), the Status Byte's
request-for-service bit, next to `status_ready`; v is `0` when
`time_valid` (`0x1399a`) is true; cc is `tcode_checksum` (`0x139e4`).
`tcode_request` (`0x139f6`) sets `tcode_format` and `tcode_pending`.
While `es_enabled` (`0x103831`, which `pllp_task` sets) it also builds a
second message, `es_message` (`0x103832`, `es_build` at `0x13a6a`):
`%02d%03d%02d%02d%02d%02d%02X%02X` -- the year, day of the year, time,
a leap value, status bits and `status_summary` -- as digits or, when
the `es_ascii` console word has set `es_ascii` (`0x103830`), as ASCII.
`status_summary` (`0x102544`) folds groups of the
`:STATus:OPERation:HARDware` condition bits, register 6, into six.

**The 1PPS monitors** run in `hmon`.  `gps_pps_check` (`0x245a6`)
counts the GPS 1PPS with the pulse accumulator `PACNT`: each check
expects 1 to 3 edges since `gps_pps_last_count` ("short gate, count
%d"), and every 10 s, `gps_pps_gate` counting by 2, 8 to 12 ("long
gate, count %d"), setting `gps_pps_dead` with "GPS 1pps signal is dead"
and clearing it with "is ok".  `internal_pps_check` (`0x2471a`) does the
same for the internal 1PPS from `internal_pps_count` ("Internal 1pps
signal is dead", "count %d").  While `gps.pps_check_disabled` is set,
`gps_pps_check` and `hmon_task` set `gps_pps_dead` and
`gps_pps_unconfirmed` (`0x101cfa`) and zero `gps_pps_skipped_checks`
(`0x101cf9`).  Once checking resumes, `gps_pps_check` skips 15 checks,
counting them in `gps_pps_skipped_checks`, and `gps_pps_unconfirmed`
stays set until a long gate counts 8 to 12 with that check's short gate
good; meanwhile `hmon_task` withholds happening `'D'`.
`gps_pps_monitor_reset` (`0x2458c`) clears both.

**Exceptions and the watchdog.**  `last_exception` (`0x10099e`,
`exception_record`) is what "Exception: %s, vector %04X, PC = %08X, SR
= %04X, addr = %08X" prints: a pending flag, the exception's name, SR,
PC, vector and the fault address, printed when the vector word's format
is not 0.  The watchdog's per-task counters are bytes from `0x1009b2`:
"watchdog: clock: %4d gps: %4d pll: %4d mon: %4d spool %4d";
`pllp_task` counts `watchdog_pll`.  `watchdog_countdown` (`0x1009b0`,
a word) is the countdown `restart.md` gives: `watchdog_report`
sets it to 8 when every counter shows its task ran, else
prints the line and counts it down, and writes SWSR only while it is
above 0; `log_reset_cause` (`0x24440`) logs "Watchdog timeout: clk
..." when it is 0 and there is no exception or crash message.  The
Z3815A 4010's line has a sixth counter, "bp" (`watchdog_bp`,
`0x100c6d`), which a task of its own counts and which must be above 25
(`watchdog_report`).

<!-- address_tables.py watchdog_report -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `watchdog_report` | `0x2369e` | `0x32eaa` | `0x2323e` | `0x249b0` | `0x2437a` | `0x36664` | `0x338a4` | `0x33a04` |
<!-- end address_tables.py -->

**The MC68000 frame adapters.**  Ten entries,
`m68000_bus_error` to `m68000_line_f` (vectors 2 to 11),
turn an MC68000's exception frame, which has no format/vector word,
into the CPU32's four-word frame and branch to
`primary_default_exception` (`0x11924`), the common entry: each moves
the SR and PC down a word and writes the vector offset, format 0, at
`+6` (`move.w #8,6(sp)` at `0x11a68` for vector 2, to `#$2c` at
`0x11b42` for vector 11), the word `print_exception` reads at its
frame's `+0xe`.  The bus and address errors' adapters first drop the 68000's
group 0 frame's status word, access address and instruction register
(`addq.w #8,sp`, `0x11a58`, `0x11a72`).  Neither vector table names
them, nor does any call, in this image or any other here: the CPU32
pushes its own format word, and the primary table sends vectors 2 to
11 straight to `0x11924`.  The same ten follow each image's
common entry (the Z3816A 4001's, to `0x219ec`), and the
installer's copies, `installer_m68000_bus_error` to
`installer_m68000_line_f`, follow `installer_exception_name`
(`0x100686` to `0x10077a`), byte for byte but their branches, to
`installer_default_exception` (`0x1005b4`).

<!-- address_tables.py m68000_bus_error m68000_line_f -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `m68000_bus_error` | `0x11b9e` | `0x21c12` | `0x11a58` | `0x11be8` | `0x11a58` | `0x21b92` | `0x21b20` | `0x21b9e` |
| `m68000_line_f` | `0x11c7a` | `0x21cee` | `0x11b34` | `0x11cc4` | `0x11b34` | `0x21c6e` | `0x21bfc` | `0x21c7a` |
<!-- end address_tables.py -->

**The clock and the log.**  The `klok` task's entries (`klok_entry`,
`0x1a` bytes) are what `print_clk_list` prints (`klok_print_entries`,
`0x107ee`): "at:", "period:", "function address:" and "event class:".
`klok_entries` (`0x103722`) is the list, `klok_free` (`0x103726`) the
free list, `klok_pool` (`0x10372a`) five entries, and `klok_mutex`
(`0x1037b4`) guards them ("Sem_open of clk_msg failed").  A date is
`year << 16 | month << 8 | day` and a time `hour << 16 | minute << 8 |
second`, and the event log keeps them so too: `log_read`
loads a page of three `log_entry`s into `log_page_buffer` (`0x101d94`,
page number at `0x101dd4`) and prints one as "Log
%03d:%04d%02d%02d.%02d:%02d:%02d" and its format with its two
arguments, "First satellite tracked at" among them.  The page being
filled is `log_write_page` (`0x101d4e`, a `log_page`), page
`log_write_page_number` (`0x101d8e`, 0 to `0x4a`), which `log_init`
finds as the first with a free entry: `log_append`
stores an entry at `log_cursor` and writes the page with
`log_flush` (`0x31bf6`), which copies it into `log_page_buffer` too
when that holds the same page; after the third entry it moves to the
next page and empties `log_write_page` with `log_page_clear`.
`log_entries` (`0x101dd8`) counts them, page times 3 plus the page's;
past 180 `log_append` and `log_init` report happening `' '`.
`log_full` (`0x101dd6`) is set when no page is free or `log_append`
passes page `0x4a`, and `log_append` then returns `0xfc`.
`log_write_page_open` (`0x101dd7`) is set when an entry leaves room
on its page; `log_read` flushes first while it is set and it reads
that page, and `log_flush` clears it.  `log_erase` resets
them all.

The Z3815A 4010's log is a ring of 222 entries, 74 pages of 3:
`log_newest` (`0x10249c`), the index of the newest entry, moves on
before `log_append` adds one, from 221 back to 0, and
`log_oldest` (`0x102498`) moves on when it reaches it over a used
entry; `log_read` numbers entries from `log_oldest`.
`log_append` writes `log_lap` (`0x1024a0`) as each entry's first byte
and flips it, 0 or 1, as it wraps from the last page to the first, and
by it `log_init` finds the ends after a restart: the
lap page 0's first entry has (`log_first_lap`, `0x461f8`), then the
first page with a free entry, or with one of the lap before, the oldest
(`log_page_previous_lap_entry`, `0x461ce`); with none, the log is full
and the next entry the first.  Full, `log_append` goes on over the
oldest only while `nv_settings.log_wrap` is set (`0x46296`).
`log_erase` sets `log_oldest` to 0, `log_newest` to 222,
so that the first entry is 0, and `log_lap` to 0.

<!-- address_tables.py log_read log_init log_append log_erase -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `log_read` | `0x31652` | `0x418d6` | `0x305ea` | `0x33550` | `0x31762` | `0x45cfc` | `0x40f38` | `0x424d8` |
| `log_init` | `0x3156c` | `0x41748` | `0x30504` | `0x333c2` | `0x3167c` | `0x45b72` | `0x40e52` | `0x4234a` |
| `log_append` | `0x31b64` | `0x41e8c` | `0x30a7a` | `0x33b06` | `0x31c42` | `0x46260` | `0x4144a` | `0x42a52` |
| `log_erase` | `0x31426` | `0x415f4` | `0x303be` | `0x3326e` | `0x31536` | `0x45a16` | `0x40d0c` | `0x421f6` |
<!-- end address_tables.py -->

**The tasks' stacks.**  `task_stack_report` (`0x16c44`) prints each task
in `task_table` (`0x1026b6`, `task_table_entry`, six bytes a task,
`task_count` of them) with its user and supervisor stacks' top, size
and use, measured against a `0xabcd` fill, then ">> pSOS system
supervisor stack:" from `psos_config` (`0x10264c`, "The kernel's
configuration", below): the stack starts 200 bytes into its data area
and is `supervisor_stack_size` (`+0x28`) long.

**Deferred printing.**  `deferred_vprintf` (`0x20dd2`) formats into
`deferred_text` (`0x1032fd`) at `deferred_end`, and `deferred_flush`
(`0x20ebe`) prints from `deferred_start`.

**Others.**  `*IDN?` prints `idn_model` and `idn_serial` (`0x101f68`,
`0x101f7a`, 18 bytes each) and `idn_suffix` (`0x101f8c`) after
`3543B-`: `3543B-A` on the bench (`../bench.md`).  The FPGA's shadow
registers are the firmware's own `fconf_regs` (`0x101fa9`), four of
them: "old_addr, fconf_regs[1] = %x" is `fpga_read` (`0x4076a`), which
puts a register number in `fconf_regs[1]`'s address bits to read it.
`fpga_bit_table` (`0x41310`) gives each bit `fpga_set_bit` takes its
register and mask, and each of its six entries an `is_flag` byte:
`fpga_fields_to_registers` sets a flag's mask for a nonzero value and
ORs any other's value in.  Entry 4 is `fconf_regs[1]`'s address bits,
`0xf8`, which `fpga_read` uses, and entry 5 `fconf_regs[3]`'s low two,
which `counter_set_sync` sets.  The time-interval counter's routines are each
given `interval_reading` (`0x101f9c`) and `counter_configuration`
(`0x101fae`): `counter_arm` (`0x40c6a`) reloads `fconf_regs` from the
configuration's first four bytes and re-arms the FPGA;
`counter_calibrate` (`0x405bc`) runs `interpolator_calibrate` and keeps
`reading_low` and the spread at the configuration's `+0x18` and
`+0x1c`; `counter_read` (`0x40d34`) is `interval.md`'s "One reading",
the interpolator's part `(interpolator_read() - +0x18) / +0x1c` and
the calibration double the configuration's `+4`.  `interval_next_reading`
is `interval_wait_reading` (`0x4513c`), then `interval_rearm`
(`0x450c4`).
"mask angle ack failure: %02X" and eight like it print `gps_ack_code`
(`0x102584`); "Unable to initialize drtR: %X" and the like print the
error code `psos_send_x` returns, not anything the token holds.
`fine_y0` (`0x102154`), `pll.fine_index` and `pll.fine_d` are fine
acquisition's "y0", "i" and "d" (`loop.md`), and `fine_x0`
(`0x102158`) its "x0", in "i= %d, ti= %.1f, y0= %.2e, x0= %.2e".
`fine` (`0x4538c`) fits a line to its readings by least squares, `d`
the time interval and `i` its index: state 5 adds to `fine_sum_i`,
`fine_sum_i_squared`, `fine_sum_ti` and `fine_sum_i_ti` (`0x102144` to
`0x102150`), makes `y0` `(Σi Σd - i Σid) / ((Σi)² - i Σi²)`, the
slope, and `x0` `(Σd - y0 Σi) / i`, the intercept, and keeps the
largest `|d|` in `fine_ti_max` (`0x10215c`).  State 6 refuses a fit
whose line misses the first reading by over 3e-7 ("Bad TI in frequency
measurement"), and the EFC moves by `y0` times
`efc_gains.reciprocal_fine`.

## What the words name

A console word or SCPI handler that does little but call one unnamed
function names it.  The ADC words print what they read, so each reading
is named for its word: `read_adc_temp` (`0x1f308`, channel 0 × 0.273,
"Temperature: %f", also `:DIAG:TEMP?`), `read_adc_5v` (`0x1f32e`,
channel 4 × 0.0242), `read_adc_p15v` (`0x1f406`, channel 2 × 0.0763),
`read_adc_m15v`, `read_adc_oven` and `read_adc_doven` (`0x1f42e`,
`0x1f3ae`, `0x1f356`, channels 6, 5 and 1 against channel 4) and
`read_adc_ant_curr` (`0x1f4ba`, channel 3 × 250/255).
`:DIAG:ROSC:CURR?` calls `read_adc_osc_curr` (`0x1f486`), whose body
is `read_adc_ant_curr`'s.  Each returns a float in D0.

The others:

| Function | Called by | What it does |
| -------- | --------- | ------------ |
| `hdac_write` (`0x1f4ee`) | `hdac_write` | a value into one of six HDAC channels, through `hdac_set` |
| `hdac_write_all` (`0x1f5bc`) | `hdac_all` | six 6-bit values, two to a word, into `hdac_shadow` (`0x10314a`), written to device 2 |
| `efc_write` (`0x1f646`) | `efc_write` | the EFC to device 7, then a strobe at `0x306000` |
| `qspi_write`, `qspi_read` (`0x20acc`, `0x20aec`) | the two above | `psos_io_write` and `_read` to device `0x100` \| n |
| `status_read_event`, `status_read_condition` (`0x284b6`, `0x28506`) | the `STATus` `EVENt?` and `CONDition?` queries, `*ESR?`, `*STB?` | a status register's event or condition |
| `os_process_report`, `os_memory_report` (`0x16a4c`, `0x16ace`) | `:DIAG:OS:PROC?`, `:DIAG:OS:MEM?` | the task and memory reports |
| `psos_debug_output` (`0x16e5a`) | `debug_psos`, `:DIAG:SYST:DOUT` | |
| `eeprom_write_byte` (`0x31128`) | `wr_eeprom` | writes a byte and polls until it reads back, five tries |
| `clear_nv` (`0x3281a`), `clear_gps_debug` (`0x4c918`) | `clear_nv`, `clr_gps_debug` | the latter clears `gps_counts` and the last command |
| `sync_request` (`0x40a64`) | `clk_synch`, `sync_imm` | stores a mode and a time and sets two states to 2 |
| `pll_mode` (`0x45b70`) | `:SOUR:ROSC:HOLD:DUR?`, `HOLD:INIT` | the status screen's mode accessor (`../screen-format-strings.md`, "Mode suffixes"), from `pll.stage` and `pll.manual` |
| `log_count` (`0x330ee`) | "Log status: %-3d entries" | `log_entry_count` (`0x101f8e`); full past 31 |
| `pps_init` (`0x12e24`), `set_timedate` (`0x137d8`) | "Pps_init error %#04x", "set_timedate error: %2X" | the firmware's own names |
| `gps_seconds` (`0x111cc`) | the T1 time code's `#H%08X` | seconds since 1980 from a packed date and time |
| `leap_gps_time` (`0x11284`) | `:PTIM:LEAP:GPST?` | |
| `get_clock_date`, `get_clock_time` (`0x136d6`, `0x136de`) | the T2 time code | `clock.date`, `clock.time` |
| `get_gps_date`, `get_gps_time` (`0x136e6`, `0x136ee`) | the T1 time code | `clock.gps_date` (`0x1009d6`), `clock.gps_time` (`0x1009d2`) |
| `day_of_year` (`0x10de4`) | the es message's `%03d` | |
| `exception_name` (`0x11a2a`) | an exception's "%s: %s" | "Oooh! That tickles. I don't know that vector." past 0xe8 |

## The interpolator calibration

`interpolator_calibrate` (`0x40248`) is the time-interval counter's
interpolator calibration that `ovens.md` ("What `hdac` is not")
describes in the Z3816A.  It is given an `interpolator_calibration`,
9 bytes, at `interpolator_calibration_state` (`0x101fce`), or a copy on
one caller's stack:

| Offset | Field | Shown by |
| ------ | ----- | -------- |
| `+0` | `initialized` | set the first time, with both DACs at `0x1f` |
| `+1` | `calibrated` | set when the readings fit |
| `+2`, `+3` | `hdac_2`, `hdac_3` | written to HDAC channels 2 and 3 (`hdac_set`), stepped until they fit |
| `+4` | `result_valid` | set when a result is kept |
| `+5`, `+6` | `result_hdac_2`, `result_hdac_3` | `+2` and `+3` copied when the spread is 200, or 199 or 201 |
| `+7`, `+8` | `reading_low`, `reading_high` | `interpolator_measure(0)`, wanted 1 to 25, and `(1)`, wanted 201 to 225 |

`interpolator_measure` (`0x40030`) pulses the FPGA bits for one
measurement and returns `interpolator_read` (`0x40c56`), the complement
of FPGA register `0x10`.

## The NV register

The settings the SCPI setters keep, `nv_settings` (`0xc5`
bytes, `nv_settings_fields`), are saved to the EEPROM as
the "NV register": two records of `0x80` bytes, `nv_records` at
`0x4000c0`, used in turn.  `nv_save` builds a record --
`"S"`, a sequence number one past the stored record's at `+4`,
`"3543B"`, then the fields of 21 settings and 18 more, from its two descriptor
tables, packed into longs, then `0xff`
("Warning: Entire nv register is being used" when they do not fit),
with `nv_checksum` over bytes 8 to `0x7f` -- and writes it
to slot `nv_slot` when `nv_record_differs`
says it changed.  `nv_restore` loads slot 0, else slot 1
(`nv_load_slot`, which leaves the packed bytes it read,
counted from `+0x10`, in `nv_numeric_bytes_loaded`, `0x101f64`, after
the numeric values and in `nv_bytes_loaded`, `0x101f66`, after all;
nothing reads either), erasing slot 0 (`nv_slot_erase`) when
it takes slot 1; when neither is good it copies `nv_settings_defaults`
(0xc5 bytes) over the settings, saves them into slot 0 when
slot 0 is erased or no newer than slot 1, else into slot 1, erases the
other slot (`0x32898` to `0x328bc`), and reports "Configuration memory
lost" (status 0x11).  `clear_nv` erases both slots.
[`nv-settings.tsv`](nv-settings.tsv) says, for each field of the
58503A 3704's, whether `smartclock-cli restore-settings` sets it back
([`../flasher.md`](../flasher.md), "Saving and restoring settings").

Each value a descriptor in `nv_save`'s two tables points at is a field
of `nv_settings`; the descriptors are the SCPI setters' own, so each
field is named for the command whose setter is given its descriptor.
The first table (`nv_numeric_params`) holds 21
`scpi_numeric_param`s, eleven of them those of "Numeric SCPI
parameters" above, a long a value; a descriptor's `+1` is its values
less one and `+2` (`nv_widths`) each value's bits in the record,
negative for a signed one.  The second (`nv_setting_params`)
holds 18 `scpi_setting_param`s, `0x1c` bytes, for the
switches and choices, a byte a value at `+0xc`, mostly one bit wide.
Among them are the five status registers' transition masks and seven
enables (`*ESE`, `*SRE`, `:STATus ... ENABle`), the time zone, the
ignored satellites, the pulse's start time and date, and
`douglas_duration_infinite`, which `:DOUG:DUR` sets for INFinity and
the survey's averaging tests.  Four descriptors no setter refers to
(`nv_param_leap_minute_length`, `_leap_date`, `_leap_pending` and two
`field_`s) keep the leap second's state and two values not traced.

The Z3815A 4010's (`0xcf` bytes) is its own: its tables
(`nv_numeric_params`, 24 descriptors; `nv_setting_params`, 19) add
`:OUTPut:ACTive:HOLDover:DURation:THReshold`'s value after the holdover
status threshold, so that from `limit_threshold` on each field is four
bytes further in than the 58503A's, and `:DIAGnostic:LOG:WRAP`'s setting
where the 58503A's has a pad; the 58503A's `external_questionable_hysteresis` is
`:DIAGnostic:REFerence:EXTernal:QUEStionable:HYSTeresis`'s
([`records/firmware-z3815a-4010-waves.md`](../records/firmware-z3815a-4010-waves.md);
its `check-layout.c`).

### The Z3817A 3752's record

**Read** from the image's code and bytes, but where marked.  Two
records of `0xa0` bytes, `nv_records` at EEPROM `0x4000c0` and
`0x400160` (the stride `nv_slot_valid` computes, `0x43976` to
`0x43980`), the 58503A's shape with the Z3817A's tag and revision:

| Offset | Field | Value | Shown by |
| ------ | ----- | ----- | -------- |
| `+0x00` | `tag` | "M1" (`0x43e7d`, after the model's NUL) | `nv_save` writes it; `nv_slot_valid` (`0x4396c`) and `nv_records_valid` (`0x439da`) compare 2 bytes |
| `+0x02` | `checksum` | the byte sum `s` of bytes 8 to `0x9f`, as `s << 8 \| ~s` | `nv_checksum` |
| `+0x04` | `sequence` | one past that of the record in the slot written | `nv_save` |
| `+0x08` | `revision` | 8 bytes from `0x23080`: "3752", NULs | `nv_save` copies, `nv_slot_valid` compares, 8 bytes |
| `+0x10` | `packed` | 36 longs: the settings, then `0xff` | `nv_save`, `nv_load_slot` |

*Packing.*  `nv_save` walks its first table, `nv_numeric_params`
(23 numeric descriptors, the loop's bound `0x17`), then its
second, `nv_setting_params` (19 setting descriptors, `0x13`),
and puts each value in turn in the bits its descriptor's `nv_widths`
give, the magnitude of the width, from a long's top bit down; a value
that would not fit in what is left of a long starts the next, the
long's unused low bits 0; a 32-bit value is copied whole.  The longs
after the last are `0xff` ("Warning: Entire nv register is being used"
if none are left).  `nv_load_slot` reverses it, sign-extending a value
whose width is negative.  Every width is fixed, so each value has a
fixed place, given below as the long's offset in the record and the
value's top bit; the last values fall in the long at `+0x64`, so
`+0x68` to `+0x9f` are always `0xff`.

*Selection.*  A record is good when its tag is "M1", its checksum holds
and its revision is the image's 8 bytes (`nv_slot_valid`), so a record
another revision wrote is not loaded.  `nv_restore` loads
slot 0; failing that, slot 1, and then erases slot 0
(`nv_slot_erase` writes `0xff` to the tag's first byte).
Failing both, it sets `nv_settings_defaulted`, sets the word at
`0x100e36`, which `selftest_eeprom` reads (`0x27ad2`), only when
neither slot has the tag and a good checksum whatever its revision
(`nv_records_valid`), copies `nv_settings_defaults` (`0xcb`
bytes) over `nv_settings`, picks slot 0 when slot 0's
sequence is `0xffffffff` or no greater than slot 1's while slot 1's is
not `0xffffffff`, else slot 1, erases the other, saves into the one
picked and reports status 0x11.  `nv_save` writes all `0xa0` bytes to
slot `nv_slot` only when `nv_record_differs`
finds the tag, the checksum or a byte from `+0x08` on changed; the
sequence is not compared.  `clear_nv` erases both slots.

*The settings.*  `nv_settings`, `0xcb` bytes, ends with
`debug_output` at `0x10249c` (`nv_restore`'s copy, its length
`0x10249d` less `0x1023d2`, `0x4366e`; the call `0x43688`).  Each
field is the value of the descriptor that points at it (its `+0x16`, a
setting's `+0x0c`); Table gives the descriptor's table and index (1.n
`nv_numeric_params`' entry n, 2.n `nv_setting_params`'), Bits
its `nv_widths`, negative for a signed value; Record the long's offset
in the record and the value's top bit in it, 31 the long's top; Default the bytes at `nv_settings_defaults`.
The field names are the 58503A 3704's and the Z3815A 4010's.

| Offset | Field | Type | Setting (descriptor) | Table | Bits | Record | Default | Units |
| ------ | ----- | ---- | -------------------- | ----- | ---- | ------ | ------- | ----- |
| `+0x00` | `field_00` | `uint8_t[2]` | none; only `nv_restore`'s copy | | | | 0, 0 | |
| `+0x02` | `elevation_mask` | `int32_t` | `:GPS:EMANgle` (`0x44c60`) | 1.1 | 7 | `+0x10`.19 | 10 | degrees |
| `+0x06` | `antenna_delay` | `int32_t` | `:GPS:ADELay` (`0x44c9e`) | 1.2 | 20 | `+0x14`.31 | 0 | ns: the query multiplies by 1e-9 (`0x3d0a0`) |
| `+0x0a` | `douglas_duration` | `int32_t` | `:DOUGlas:DURation` (`0x44be4`) | 1.3 | 20 | `+0x18`.31 | 7200 | s (inferred) |
| `+0x0e` | `douglas_duration_infinite` | `uint8_t` | `:DOUGlas:DURation INFinity` (`0x44fa0`) | 2.9 | 1 | `+0x64`.21 | 0 | |
| `+0x0f` | `tracking_log` | `uint8_t` | `:DIAG:GPS:TRACking:LOG` (`0x45174`) | 2.17 | 1 | `+0x64`.12 | 0 | |
| `+0x10` | `questionable_hysteresis` | `int32_t` | `:DIAG:REF:GPS:QUES:HYSTeresis` (`0x4510a`) | 1.21 | 10 | `+0x60`.14 | 60 | open |
| `+0x14` | `external_questionable_hysteresis` | `int32_t` | none: only the table refers to its descriptor (`0x45148`); `gps_init` passes it to `ext_reference_hysteresis_set` (`0x52a54`) | 1.22 | 4 | `+0x60`.4 | 0 | open |
| `+0x18` | `holdover_status_threshold` | `int32_t` | `:ROSC:HOLD:DUR:STAT:THR` (`0x44c22`) | 1.10 | 22 | `+0x38`.31 | 86400 | s (inferred) |
| `+0x1c` | `limit_threshold` | `float` | `:ROSC:LIMit:THReshold` (`0x448e0`) | 1.8 | 32 | `+0x30`.31 | 1.0e-5 | open |
| `+0x20` | `holdover_limit_threshold` | `float` | `:ROSC:HOLD:LIMit:THReshold` (`0x4491c`; its setter `0x407c4`) | 1.9 | 32 | `+0x34`.31 | 1.0e-6 | open |
| `+0x24` | `holdover_limit_state` | `holdover_limit_setting` | `:ROSC:HOLD:LIMit:STATe` (`0x44898`) | 2.6 | 1 | `+0x64`.24 | 0, `HOLDOVER_LIMIT_ON` | |
| `+0x25` | `douglas_state` | `uint8_t` | `:DOUGlas:STATe` (`0x44844`) | 2.2 | 1 | `+0x64`.30 | 0 | |
| `+0x26` | `position[3]` | `int32_t[3]` | `:GPS:POSition` (`0x44eba`) | 1.6 | 32, 32, -24 | `+0x20`.31, `+0x24`.31, `+0x28`.31 | 0, 0, 0 | mas, mas, cm |
| `+0x32` | `ignored_satellites` | `uint32_t` | `:GPS:SAT:TRAC:IGNore` (`0x44d52`) | 1.7 | 32 | `+0x2c`.31 | 0 | |
| `+0x36` | `time_zone[2]` | `int32_t[2]` | `:PTIMe:TZONe` (`0x44da0`) | 1.0 | -5, -7 | `+0x10`.31, `+0x10`.26 | 0, 0 | hours, minutes |
| `+0x3e` | `prediction_duration` | `int32_t` | `:KENneth:PREDicted:DURation` (`0x44dde`) | 1.11 | 20 | `+0x3c`.31 | 86400 | s (inferred) |
| `+0x42` | `leap_date` | `uint32_t` | none: only the table refers to its descriptor (`0x44e1c`) | 1.5 | 28 | `+0x1c`.31 | `0x07ca0101`, 1994-01-01, as `leap_settings_clear` (`0x4b8e0`) leaves it (`0x4b8ee`) | year `<< 16 \|` month `<< 8 \|` day |
| `+0x46` | `leap_minute_length` | `int32_t` | none (`0x44e5a`) | 1.4 | 6 | `+0x18`.11 | 60 | s |
| `+0x4a` | `leap_pending` | `uint8_t` | none (`0x4487c`) | 2.4 | 1 | `+0x64`.28 | 0 | |
| `+0x4b` | `raim_state[2]` | `uint8_t[2]` | `:DIAG:GPS:POS:HOLD:RAIM:STATe` (`0x45012`) | 2.15 | 1, 1 | `+0x64`.15, `+0x64`.14 | 1, 0 | |
| `+0x4d` | `pad_4d` | `uint8_t` | none | | | | 0 | |
| `+0x4e` | `raim_threshold[2]` | `int32_t[2]` | `:DIAG:GPS:POS:HOLD:RAIM:THR` (`0x45050`) | 1.19 | 16, 16 | `+0x5c`.31, `+0x5c`.15 | 10, 20 | |
| `+0x56` | `holdover_measurement_threshold` | `int32_t` | `:ROSC:HOLD:DUR:MEAS:THR` (`0x4508e`) | 1.20 | 17 | `+0x60`.31 | 25200 | s (inferred) |
| `+0x5a` | `status_enable[7]` | `uint32_t[7]` | `*ESE`, `*SRE`, `:STATus ... ENABle` (`0x446a6`) | 1.12 | 8, 8, 7, 2, 3, 4, 15 | `+0x3c`.11, `+0x40`.31, `+0x40`.23, `+0x40`.16, `+0x40`.14, `+0x40`.11, `+0x44`.31 | 136, 0, 36, 3, 7, 8, 32735 | masks |
| `+0x76` | `status_positive_transition[5]` | `uint32_t[5]` | `:STATus ... PTRansition` (`0x44728`) | 1.13 | 7, 2, 3, 4, 15 | `+0x44`.16, `+0x44`.9, `+0x44`.7, `+0x44`.4, `+0x48`.31 | 127, 2, 7, 15, 29663 | masks |
| `+0x8a` | `status_negative_transition[5]` | `uint32_t[5]` | `:STATus ... NTRansition` (`0x44754`) | 1.14 | 7, 2, 3, 4, 15 | `+0x48`.16, `+0x48`.9, `+0x48`.7, `+0x48`.4, `+0x4c`.31 | 0, 0, 0, 0, 0 | masks |
| `+0x9e` | `log_wrap` | `uint8_t` | `:DIAG:LOG:WRAP` (`0x45190`) | 2.18 | 1 | `+0x64`.11 | 1 | |
| `+0x9f` | `questionable_user` | `uint8_t` | `:STAT:QUES:...:USER` (`0x44612`) | 2.8 | 1 | `+0x64`.22 | 0 | |
| `+0xa0` | `serial_restricted` | `uint8_t` | `:DIAG:SER1:RESTricted` (`0x44fbc`) | 2.14 | 1 | `+0x64`.16 | 1 | |
| `+0xa1` | `pulse_state` | `uint8_t` | `:PULSe:CONTinuous:STATe` (`0x44484`) | 2.12 | 1 | `+0x64`.18 | 0 | |
| `+0xa2` | `pulse_period` | `int32_t` | `:PULSe:CONTinuous:PERiod` (`0x444b2`) | 1.15 | 26 | `+0x50`.31 | 1 | |
| `+0xa6` | `pulse_start_time[3]` | `int32_t[3]` | `:PULSe:STARt:TIME` (`0x44512`) | 1.16 | 5, 6, 6 | `+0x50`.5, `+0x54`.31, `+0x54`.25 | 0, 0, 0 | hour, minute, second |
| `+0xb2` | `pulse_start_date[3]` | `int32_t[3]` | `:PULSe:STARt:DATE` (`0x44572`) | 1.17 | 12, 4, 5 | `+0x54`.19, `+0x54`.7, `+0x58`.31 | 1994, 1, 1 | year, month, day |
| `+0xbe` | `field_be` | `int32_t` | none: only the table refers to its descriptor (`0x450cc`, 0 to 50000) | 1.18 | 16 | `+0x58`.26 | 0 | |
| `+0xc2` | `output_state` | `uint8_t` | `:OUTPut:STATe` (`0x44468`) | 2.11 | 1 | `+0x64`.19 | 0 | |
| `+0xc3` | `format_data` | `data_format` | `:FORMat:DATA` (`0x44f66`) | 2.13 | 1 | `+0x64`.17 | 0 | |
| `+0xc4` | `memory_save` | `uint8_t` | `:ROBin:MEMory:SAVE` (`0x44f84`) | 2.10 | 1 | `+0x64`.20 | 0 | |
| `+0xc5` | `antenna_current_alarm` | `uint8_t` | `:DIAG:GPS:ACURrent:ALARm` (`0x44ff4`) | 2.16 | 1 | `+0x64`.13 | 1 | |
| `+0xc6` | `douglas_state_powerup` | `uint8_t` | `:DOUGlas:STATe:POWerup` (`0x448b4`) | 2.7 | 1 | `+0x64`.23 | 1 | |
| `+0xc7` | `tcode_format` | `timecode_format` | `:PTIMe:TCODe:FORMat` (`0x44f48`; its setter `0x3edc6`; at most 5) | 2.5 | 3 | `+0x64`.27 | 2, `TIMECODE_T2` | |
| `+0xc8` | `gps_utc` | `uint8_t` | `:DIAG:GPS:UTC` (`0x44860`) | 2.3 | 1 | `+0x64`.29 | 1 | |
| `+0xc9` | `pforth_at_startup` | `uint8_t` | `:DIAG:SYSTem:PSTartup` (`0x44780`) | 2.0 | 1 | `+0x60`.0 | 0 | |
| `+0xca` | `debug_output` | `uint8_t` | `:DIAG:SYSTem:DOUTput` (`0x4479c`) | 2.1 | 1 | `+0x64`.31 | 0 | |

The units marked inferred are the commands' ranges read as seconds
(`:DOUGlas:DURation` 600 to 864000), not traced through a handler.
`position`'s and `time_zone`'s are the Z3805A's (above).

*Against the others.*  The Z3805A 3543B's record is `0x80` bytes,
"S" and "3543B", 28 longs, its checksum over bytes 8 to `0x7f`, from
21 and 18 descriptors over `0xc5` bytes of settings (above).  The
58503A 3704's ("CQ", "3704") and the Z3815A 4010's ("S3", "U-4010.0",
[`records/firmware-z3815a-4010-waves.md`](../records/firmware-z3815a-4010-waves.md))
are `0xa0` bytes, as the Z3817A's,
from 23 and 18 descriptors over `0xcb` bytes and 24 and 19 over `0xcf`
(their `check-layout.c`).  The Z3817A's settings are the 58503A's with
`log_wrap` at `+0x9e`, where the 58503A's `questionable_user` is, its
`questionable_user`, `serial_restricted` and `pulse_state` a byte
further in, over the 58503A's `pad_a1`; equally they are the Z3815A's
without `active_holdover_threshold` (the Z3815A's `+0x1c`), so that from
`limit_threshold` on each field is four bytes nearer than the Z3815A's.
As in the 58503A, nothing sets `external_questionable_hysteresis`
(the 58503A's `external_questionable_hysteresis`), which the Z3815A's
`:DIAGnostic:REFerence:EXTernal:QUEStionable:HYSTeresis` sets.  The
four tags differ, so none of the four loads another's record.

*The bench unit's.*  The EEPROM image
(`images/eeprom/z3817a-3832A03064-eeprom.bin`) holds a good record in
slot 0: "M1", checksum `0x8a75`, which holds, sequence `0xf5000000`,
revision "3752"; its packed longs are the defaults' packed, bit for bit,
so every setting above has its default value there.  Slot 1 is all
`0xff`, erased.

<!-- address_tables.py nv_settings nv_save nv_checksum nv_slot nv_record_differs nv_restore nv_load_slot nv_slot_erase nv_settings_defaults nv_numeric_params nv_setting_params clear_nv -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `nv_settings` | `0x10219c` | `0x1028d6` | `0x101e88` | `0x102938` | `0x101e8a` | `0x102570` | `0x10254e` | `0x1023d2` |
| `nv_save` | `0x328bc` | `0x42be4` | `0x3173e` | `0x34822` | `0x3293a` | `0x4701e` | `0x421a2` | `0x43734` |
| `nv_checksum` | `0x32862` | `0x42b8a` | `0x316e4` | `0x347c8` | `0x328e0` | `0x46fc4` | `0x42148` | `0x436da` |
| `nv_slot` | `0x102277` | `0x1029b5` | `0x101f5c` | `0x102a17` | `0x101f62` | `0x102653` | `0x10262d` | `0x1024b1` |
| `nv_record_differs` | `0x32890` | `0x42bb8` | `0x31712` | `0x347f6` | `0x3290e` | `0x46ff2` | `0x42176` | `0x43708` |
| `nv_restore` | `0x32796` | `0x42a8c` | `0x31630` | `0x346fc` | `0x3282c` | `0x46ef8` | `0x4207c` | `0x4360e` |
| `nv_load_slot` | `0x32bc0` | `0x42ee8` | `0x319c6` | `0x34b26` | `0x32bc2` | `0x47322` | `0x424a6` | `0x43a38` |
| `nv_slot_erase` | `0x32758` | `0x42a44` | `0x315f8` | `0x346be` | `0x327f4` | `0x46eba` | `0x4203e` | `0x435d0` |
| `nv_settings_defaults` | -- | `0x407d2` | `0x2f860` | `0x323c2` | `0x30966` | `0x44cb8` | `0x4018e` | `0x4146e` |
| `nv_numeric_params` | `0x32d62` | `0x4308a` | `0x31b62` | `0x34cc8` | `0x32d5e` | `0x474c4` | `0x42648` | `0x43bda` |
| `nv_setting_params` | `0x32dbe` | `0x430e6` | `0x31bb6` | `0x34d24` | `0x32db2` | `0x47524` | `0x426a4` | `0x43c36` |
| `clear_nv` | `0x32784` | `0x42a7a` | `0x3161e` | `0x346ea` | `0x3281a` | `0x46ee6` | `0x4206a` | `0x435fc` |
<!-- end address_tables.py -->

## The time-interval counter's records

`interval_reading` (`0x101f9c`, `interval_reading_fields`, 13 bytes)
is what `counter_read` leaves: the reading in seconds, its `valid`
flag (`+8`), its `errors` (`+9`), the `tag` `0xfff6` at `+0xa` that the
`:DIAG` query returns with it (`interval.md`), and `armed` (`+0xc`),
without which the routines report the measurement aborted.  On an
error the reading is SCPI's NaN, 9.91e37 (`0x47d2a37dced46143`), and
`counter_read` prints each error bit, which `counter_error` names:
1 "Gate failure", 4 "Result uncomputable", 8 "Measurement aborted",
`0x10` "Interpolator calibration failure".

`counter_configuration` (`counter_configuration_fields`,
`0x20` bytes, `interpolator_calibration_state` right after it) holds
the four values `counter_arm` loads into `fconf_regs` (`+0`), the
calibration double `counter_read` subtracts (`+4`), and the
interpolator's offset and scale (`+0x18`, `+0x1c`), which
`counter_calibrate` stores from `reading_low` and the spread.  Between
them are pairs of a mode and a state: `counter_arm` loads the registers
when `registers_mode` is `COUNTER_REGISTERS_WHEN_WANTED` (1) and
`registers_state` `COUNTER_WORK_WANTED` (2), and sets the state to
`COUNTER_WORK_DONE` (1); `counter_calibrate` calibrates when
`calibrate_mode` is `COUNTER_CALIBRATE_ALWAYS` (3), or
`COUNTER_CALIBRATE_WHEN_WANTED` (1) with `calibrate_state`
`COUNTER_WORK_WANTED`; a third pair at `+0x10` counts `+0x14` down.
The 58503A's and the Z3801A's are the same.  The Z3815A 4010's
(its own `smartclock.h`, `0x28` bytes) holds eight
registers, which `counter_arm`, `counter_load_registers` and
`interpolator_prepare` copy into its eight `fconf_regs` (`0x49808`), so
the calibration is at `+8`, the three pairs at `+0x10` to `+0x15`, the
sync's kind and count at `+0x16` and `+0x18`, the interpolator's offset
and scale at `+0x1c` and `+0x20`; and a fourth pair after them,
`start_source_mode` and `start_source_state` (`+0x24`), with which
`counter_arm` sets `FPGA_BIT_START_SOURCE` to `start_source` (`+0x26`, `0x4988c` to `0x498a6`),
as `counter_start_source_request` (`0x494d8`) asks: an `fpga_start_source`,
the count's start source, register 2's bits 2 and 3
(`z3815a-trace.md`, "Register port").

<!-- address_tables.py counter_configuration -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `counter_configuration` | `0x1022c0` | `0x102a00` | `0x101fa6` | `0x102a62` | `0x101fae` | `0x1026a2` | `0x102678` | `0x1024fc` |
<!-- end address_tables.py -->

## The pllc task's SCPI requests

A setter does not store its new value: it sends the descriptor and the
value to the `pllc` exchange, and the loop task takes the request there
(`pll_scpi_receive`, `0x43340`) and handles it (`pll_scpi_command`,
`0x432bc`) with the firmware's own `validate_num` and
`finish_scpi_cmd`, which its messages name ("pll_scpi: validate_num()
-- too many in multiple", "pll_scpi: finish_scpi_cmd() -- unknown
structure type").  The request's descriptor, value index, source and
values are kept in `pll_scpi_param`, `pll_scpi_index`,
`pll_scpi_source` and `pll_scpi_values` (`0x102012` to `0x102020`).
`get_setup_vars` (`0x431f4`) sets `pll_scpi_waiting_task`
(`0x102018`) to `task_scpi` when the source is 0; when the request is
done `pll_scpi_receive`, `pll_scpi_complete` (`0x433b6`) and
`gps_diag_complete` (`0x433fc`) signal that task event 0x20, which
`request_and_wait` (`0x29e7e`) waits for.

The source is a `request_source` (smartclock.h): who asked, and so
whether a failure reaches the status system.  `status_report_from`
(`0x2bf00`) reports for `REQUEST_SOURCE_SCPI` (0, every SCPI handler's
`scpi_input_source(call->input)`) and `REQUEST_SOURCE_STARTUP` (2,
`nv_restore`; in the 58503A 3704, the Z3815A 4010 and the Z3817A 3752
`status_preset_done`'s restores too, which here pass 0, `0x43584`),
and drops it for `REQUEST_SOURCE_INTERNAL` (4, the
firmware's own log erase and NV saves).  Nothing in the image passes 1,
3 or 5; 5 alone is tested elsewhere (`0x432fe`, sent to the GPS as 0
is), so those are named by what the code does with them.

A routine called directly takes it as a `char`, in a 2-byte slot read
at its start (`nv_save`, `save_parameter_record`, `log_erase` and its
two wrappers, `scpi_check_range`, `report_clamped`, `clamp_float`,
`clamp_double`, `scpi_numeric_set`, `scpi_numeric_set_double`,
`robin_store`, `status_preset_register`, `pllc_request_a` to
`pllc_request_e`), and its prototype says `request_source`.  The
descriptors' routines, called through a pointer, are pushed a
sign-extended long (`pll_scpi_do_action`, `0x42bac`) and read its low
byte (`save_calibration_block`'s `(15,A6)`, the actions' `(11,SP)`, the
validators' whole long at `(28,A6)`), as are `status_preset_done` and
the status restores (`0x4354a`, `0x43484`): those keep a 4-byte
integer, since a 1-byte type would make the slot 2 bytes.

The request is a `pllc_request`, 24 bytes, the size of the kernel's
message buffers (`psos.md`, "Inside the kernel"): each of
`pllc_request_a` to `pllc_request_e` links a 24-byte frame and sends its
address, and `pll_scpi_receive` receives into one of its own.  The
kernel copies `+0x04` to `+0x17` (`kernel_copy_message`, `0x156ac`);
the senders leave `+0x00` unset and clear `+0x04`, which
`kernel_send_for_task` (`0x155ba`) refuses with error 4 if it is
neither 0 nor the exchange's id.  `get_setup_vars` reads the rest:

| Offset | Field | Filled by | Taken into |
| ------ | ----- | --------- | ---------- |
| `+0x08` | `param`, the descriptor | all five | `pll_scpi_param` |
| `+0x0c` | `index` | all five | `pll_scpi_index` |
| `+0x0d` | `source` | all five | `pll_scpi_source` |
| `+0x0f` | `setting` | `pllc_request_a` | `pll_scpi_setting`, for a setting |
| `+0x10` | `values[0]` | `_c`, `_d`; `_e` from its pointer | `pll_scpi_values` |
| `+0x14` | `values[1]` | `_c` through its pointer; `_e` from its pointer | `pll_scpi_values` |

Which values it takes depends on a numeric descriptor's `is_integer`
(`+0x26`, the jump table at `0x4325c`): 0 takes `values[1]`, 1
`values[0]`, 3 both, and 2 `index` + 1 longs from the address in
`values[0]`.  Nothing writes `+0x0e`.
`validate_num` (`0x42c10`) runs each value through the descriptor's
`validate` into `pll_scpi_validated` (`0x102030`).  `finish_scpi_cmd`
(`0x4306a`) switches on the descriptor's `type`: a numeric one's values
are stored through its `value`, its `changed` hook called for each and
its `done` hook once; a setting's byte, `pll_scpi_setting`, is stored
and its `changed` and `done` hooks called; types 2 and 3 store nothing.
It then saves by the descriptor's `flags`: bit 2 calls `nv_save`
(`scpi_param_saved_in_nv`, `0x4301a`), bit 4 writes the EEPROM record
at `0x400000` (`scpi_param_saved_in_record`, `0x43042`).

The setting descriptor, `scpi_setting_param`, has the same `type`,
`last_index` and `nv_widths`, its `changed` and `done` hooks at `+8`
and `+0x10`, its value at `+0xc` and its `flags` at `+0x14`, and a
byte `maximum` at `+6`, above which `toggle_change` refuses a value.
Each descriptor's `nv_widths` lie just before it, so the two bytes
after a setting descriptor are the next one's widths, not its own.

Both kinds carry a `gps_request` (`+0x16`, `+0x20`): what
`pll_scpi_send_to_loop` sends `gpsx_exchange` when the value changes,
an Oncore message table entry below `0x31` -- 6 `@@Ag` for the
elevation mask, `0xc` `@@Am` for the ignored satellites, `0x19` `@@Az`
for the antenna delay, `0x28` `@@Bn` for the Time RAIM limit -- or the
GPS task's own request above, `0x4f` for the position and `0x51` for
`:DOUGlas:STATe`; `0xff` sends nothing.  The message's `+0xe` points
at `pll_scpi_gps_arguments` (`0x102002`), four longs it fills by that
request: for `0x28` 1, the RAIM state and the limit, and a last long
of 1.  Both point a `group_cell`
(`+0x22`, `+0x18`) at one of six words by command group,
`scpi_group_cells` (`0x101f90`, 12 bytes, up to `interval_reading`):
`serial_1` `:SYSTem:COMMunicate:SERial1` (`0x33328` on), `sample`
`:SAMPle`, `:GPS:INITial`, `:SYSTem:PRINt` and
`scpi_param_DOUGlas_STATe_request`, `pulse` `:OUTPut:STATe` and
`:PULSe`, `serial_2` `SERial2` (`0x33aa2` on), `status` `:STATus` and
`rest` the others, `0x33c8a` to `0x34374`.  No code reads or writes the
words, so each is a word by their spacing alone.  A double parameter's
descriptor (type 3, `0x33724`) has instead its step there, a
`scpi_double_step` (`0x33718`, 0.001 and `0x32e36`), which only
`scpi_numeric_get_double`, which nothing calls, reads.  A numeric
descriptor's `steps` (`+0x28`) give `validate` each value's step: 8
bytes a value, whose routine at `+4` returns it.

In `nv_settings`, the bytes at `+0x0f`, `+0x1f`, `+0x47` and `+0x9b`
are padding: nothing refers to them, and each comes before a long.
`field_1e`, `field_b8` (0 to 50000) and `field_bc` are saved and
restored, but only their descriptors refer to them.  In
`counter_configuration` the third mode and state are the clock sync's:
`sync_request` sets `sync_mode` to `COUNTER_SYNC_WHEN_WANTED` and
`sync_state` to `COUNTER_WORK_WANTED`, both 2, with a
`sync_kind` and a `sync_count`, and `counter_arm` writes the kind into
`fconf_regs[3]` (`counter_set_sync`, `0x40a84`) while counting the
count down.

## The DUART's shadows

The 68681's mode, clock-select, auxiliary-control, interrupt-mask,
counter and output-configuration registers cannot be read back, so
the code keeps what it last wrote to each in `duart_shadow`
(`0x102ed0`, `duart_shadow_registers`, 13 bytes, in the order MR1A, MR2A, CSRA,
ACR, IMR, CTUR, CTLR, MR1B, MR2B, CSRB, OPCR), changes the bits it
wants and writes the whole: `duartb_isr` and `drtb_puts` turn channel
B's transmit interrupt on and off through the IMR's at `+4`.  `+0xb`
is the output bits reset, the failed self-tests' lamps (`outputs.md`).
Channel B's serial settings as last applied, its baud, parity, data
bits and stop bits, are at `duartb_applied` (`0x102ecc`).

## The aging fit's curve

`aging_curve` (`0x101fd8`, `aging_curve_state`, `0x2a` bytes) is the
record `aging_fit` (`0x417c6`) hands each fit routine (`loop.md`, "The
aging fit"): the mode at `+0`; at `+1` the least weight an entry of
`pll.efc_history` needs to be fitted, 2 or 1; the fitted entries'
oldest and newest times and their indexes (`fit_span`, `0x41d30`,
`+2` to `+0xe`); a, b and c (`+0x12` to `+0x1a`); the step in c
(`+0x1e`) that `fit_log_initial` (`0x41e32`) sets, `fit_log_search`
(`0x41f2a`) moves c by and `fit_logarithmic` (`0x41c8e`) divides by
10 each pass; the rms (`+0x22`); and HQ (`+0x26`), `fit_quality`'s
(`0x42644`).  `aging_fit` runs the three-term fit in a second record
on its stack, at fp − 0x7a, and copies its a, b, c and rms over when
it is kept.  `aging_fit_collect` (`0x4173e`) copies a, b and c to
`pll.efc_history`'s `fit_a` to `fit_c` and HQ to
`pll.predicted_uncertainty`.

`linear_regression` (`0x42390`) takes a 26-byte record,
`regression_record`, which `fit_linear`, `fit_log_initial` and
`fit_log_residuals` keep on their stacks: the weight an entry needs at
`+0`, pointers to the x and y arrays and the weights at `+2`, `+6` and
`+0xa`, and the fitted slope, intercept and rms it writes back at
`+0xe`, `+0x12` and `+0x16`.  Its second argument asks for a slope;
without one the slope is 0 and the intercept the mean of the y the
weight test admits.  `fit_log_search` (`0x41f2a`) keeps its last three
values of c and the rms each gave on its stack and hands them to
`fit_three_point` (`0x42128`) in a `three_point_fit`, which puts a
parabola through them and writes back its vertex; the vertex's x is the
c kept.

## The loop's steering

`loop_steering` (`0x10205e`, 28 bytes) is `startup_pll`'s and
`pll_normal`'s proportional-integral loop: the integral, each
10-second block's sum and count of valid readings, and the three gains
`pll_normal` computes from `max_loop_time` as it takes over (`loop.md`,
"The update in the Z3805A 3543B").  `holdover_steering` (`0x102042`,
28 bytes) is the holdover stage's: each block's mean, and the
accumulators `holdover_ti_add` keeps -- the sum, the sum weighted by
each reading's index, the largest magnitude and the count -- from which
`holdover_correction_valid` takes the least-squares slope over ten
readings, `(10·Σix − 45·Σx) / 825`, as an EFC correction, and accepts
it only if the EFC it gives is in range and ten or more readings went
in.

## DUART channel A's driver

Channel A is the GPS receiver's link, and only the GPS task uses it.
`duarta_isr` stores each byte it receives in `duarta_ring` (`0x102edd`,
`serial_ring`: the write and read indexes, each wrapping in a byte,
then 256 bytes) and signals the task `0x4000`; `drta_get_byte` waits
for that when the ring is empty, reporting an overrun first ("DRTA
receiver overrun ocurred").  `drta_send_message` puts a message's
address and length in `duarta` (`0x102fe0`, `duarta_driver`), enables
the transmit interrupt and waits for `0x800`, which
`duarta_tx_interrupt` signals when the count runs out.  Channel B's
ring, `duartb_ring` (`0x102fea`), has the same shape and ends where its
driver, below, begins.

## DUART channel B's driver

`duartb` (`0x1030ec`, `duartb_driver`, 86 bytes) is the host port's
driver state.  `drtb_puts` points `+0` at its string and counts it at
`+8`, enables the transmit interrupt and waits for event `0x1000`,
which `duartb_transmit_interrupt` signals the task in the write token
when the count runs out; `drtb_send_async` sends a second string,
`+4` and `+0xa`, without waiting, and the interrupt signals the SCPI
task `0x20` when it ends.  `duartb_isr` takes each received byte into
the ring `duartb_ring` (`0x102fea`, `serial_ring`),
signals the read token's task `0x4000`, or `0x800` for a ctrl-C, and,
with XON/XOFF on (`+0x10`, from the serial settings), sends XOFF when
fewer than 64 bytes are free and holds transmission on an XOFF
received (`+0xc`, a `serial_flow_bit`: `DUART_FLOW_XOFF_SENT`
(`0x20`) and `DUART_FLOW_XOFF_RECEIVED` (`0x80`)).  The two exchange tokens,
`exchange_token`, are the messages `duart_init` sends `drtR` and `drtW`
once, so that a task takes the exchange before it uses the port; if
the send fails, "Unable to initialize drtR: %X" prints its error code.
Nothing reads a token's status.

## The installer's RAM

The installer's DUART driver keeps its state in plain RAM past its
image, in the primary's order and types, each field used at the
primary's offset: `installer_duartb_applied` (`0x10ad3c`),
`installer_duart_shadow` (`0x10ad40`), `installer_duarta_ring`
(`0x10ad4d`), `installer_duarta` (`0x10ae50`, aligned past the ring's
odd end), `installer_duartb_ring` (`0x10ae5a`) and `installer_duartb`
(`0x10af5c`, to `0x10afb1`).  `installer_duartb_mode_from_settings`
(`0x103016`) and `installer_duartb_baud_from_settings` (`0x1030b4`)
build MR1B, MR2B and CSRB in the shadow at `+7` to `+9` from the
settings at `0x10ab32` to `0x10ab37`, as the primary's do from
`0x101f5a` to `0x101f5f`, and copy them to the applied settings;
`installer_duartb_isr` (`0x103aa8`), `installer_duartb_transmit_interrupt`
(`0x103c90`), `installer_drtb_getc` (`0x1031cc`) and `installer_drtb_gets`
(`0x103266`) use the ring, flow, error, token and echo fields as
`duartb_isr`, `duartb_transmit_interrupt`, `drtb_getc` and `drtb_gets`
do, and `installer_duart_interrupt` (`0x103d74`) tests each source
against the shadow's IMR at `+4`.  Channel A's side is only a
receiver: `installer_duarta_receive` (`0x103a44`) fills its ring and
keeps the least free space at `+9`, but nothing in the installer reads
the ring, and the overrun flag at `+6` is only written.

The boot code uses cells in the same RAM.  Its self-test results are
`boot_selftest` (`boot_selftest_results`, 16 bytes): a
checksum word, then the fields of `selftest`'s first 14 bytes in their
order.  `boot_reset` (`0x550`), once a byte-lane sum fails (`restart.md`,
"The installer", "Boot check") and it stays out of the primary, ORs 2 and 1 into
`checksum` for the two lanes of `0x10000` to `0x3ffff` and 8 and 4
for `0x40000` to `0x7ffff`, sets `cpu` to `SELFTEST_FAILED` (1) if its register test
fails (`0x76e`), and runs the RAM test into `ram`, `ram_data_bits`
and `ram_address_lines` as `primary_reset` does into `selftest`;
`boot_duart_early_init` (`0x4cc`) and `boot_duartb_loopback_check`
(`0x400`) report at `uart` as the primary's report at `selftest.uart`:
`SELFTEST_UART_REGISTER` (1) if the IVR does not read back,
`SELFTEST_UART_CHANNEL_B_DATA` (`0x10`) ORed for a character back
wrong, `SELFTEST_UART_CHANNEL_B_TIMEOUT` (`0x20`) for none.  On this
path it writes the DUART's reset output port bits command with
`BOARD_LED_INSTALLER` (8), then `BOARD_LED_CPU`, `BOARD_LED_RAM` or
`BOARD_LED_DUART` (`0x10`, `0x20`, `0x40`) for a CPU, RAM or UART
failure, OP4 to OP6 as the primary lights them, and
ORs each into `lamp_mask`, which nothing reads.  The Z3815A 4010's
keeps the output latch's shadow at `+0x0e`, a word, in
place of `lamp_mask` and its pad: its boot code clears it and the
latch (`0x5ae`, `0x5b4`) and, for a failure, ORs `0x80` into it and
writes it to the latch (`0x5c2`, `0x764`, `0x89c`), and its installer's
latch writers set and clear its bits (`installer::0x100fbe`,
`installer::0x100fe4`), so that the record is each image's own.  The installer's
`:DIAGnostic:TEST?` (`restart.md`: 1 checksum flags, 2 CPU, 3 RAM, 4
DUART) returns `checksum`, `cpu`, `ram` with its two details and
`uart`, and for 0 a bit for each that is nonzero, 1, 2, 4 and 8 (its
jump table at `0x1080ac`, in the unpacked installer).  The loopback check's two cursors in "DUART" (`0x54a`),
`boot_loopback_send_next` (`0x10afb2`) and `boot_loopback_expect_next`
(`0x10afb6`), lie just past `installer_duartb`, as
`loopback_send_next` (`0x103142`) and `loopback_expect_next`
(`0x103146`), which `duartb_loopback_check` and the DUART self-tests
step, lie past `duartb`.

<!-- address_tables.py boot_selftest -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `boot_selftest` | `0x10ab78` | `0x10ac50` | `0x10ab20` | `0x10ab20` | `0x10ab20` | `0x10ac50` | `0x10ac34` | `0x10ac50` |
<!-- end address_tables.py -->

The installer's image ends at `0x10aad2`; past it, before the DUART
state, its other cells repeat the primary's, used the same way:

| Installer | Primary | What |
| --------- | ------- | ---- |
| `0x10aad2`, `0x10aaf2` | `float_exception_message` (`0x100bd4`), `0x100bf4` | `installer_float_exception_report` (`0x100fc0`)'s and `installer_program_end_report` (`0x1013c2`)'s length-prefixed messages, the second's digits written down from the `0xff` at `0x10ab1f` (`0x100c21`), 32 and 45 bytes apart as in the primary |
| `installer_duartb_settings` (`0x10ab30`) | `duartb_settings` | `installer_parameter_record_read` (`0x1081ac`) loads `+2` to `+8` from the parameter record, or the defaults at `0x1081a2`: 9600, no parity, eight bits, one stop bit, echo on |
| `installer_idn_model`, `_serial`, `_suffix` (`0x10ab3a`, `0x10ab4c`, `0x10ab5e`) | `idn_model`, `idn_serial`, `idn_suffix` | from the identification record (`installer_identification_record_read`, `0x10824a`), or `58000A` and `A`; `installer_idn_response` (`0x10ad0a`) is `*IDN?`'s "HEWLETT-PACKARD,%s,%s,%s..." of them |
| `installer_io_table` (`0x10ab60`), `installer_psos_config` (`0x10ab84`) | `io_table`, `psos_config` | `installer_psos_config_init` (`0x1083b6`) copies them from `0x108578` and `0x1084da`: one device, DUART channel B's routines; a data area from `0x10b0c8`, four tasks, exchanges and message buffers, a `0x800` supervisor stack, ROOT at `installer_root_task` (`0x100d40`), no debug hooks |
| `0x10abe8` to `0x10acf8` | `0x102b46` to `0x102c56` | the SCPI session ("The SCPI session", below), the routines at `0x10742a` to `0x107656`; the installer always prompts |
| `installer_status_ready`, `installer_status_object` (`0x10ad04`, `0x10ad06`) | `status_ready`, `status_object` | the set-up at `0x107a00` passes the object's address to the `status_create` at `0x105d98` and sets the flag; the report at `0x107a86` does nothing without it |
| `installer_exception_hook`, `_per_task` (`0x10afe0`, `0x10afe4`) | `exception_hook`, `exception_hook_per_task` | the installer's `exception_hook_reset` and `exception_hook_get` |
| `installer_kernel_running` (`0x10afe6`) | `kernel_running` | `installer_system_init` (`0x100c7c`) clears it, `installer_root_task` (`0x100d40`) sets it; the exception reports pause only while it is set |
| `installer_task_console` (`0x10aff0`) | `task_console` | `installer_duartb_isr` (`0x103aa8`) compares the reader with it for a `^C`; only cleared, at `0x100d38`, after the SCPI task is started |
| `installer_task_root`, `installer_task_scpi` (`0x10aff8`, `0x10affc`) | `task_root`, `task_scpi` | `installer_root_task` stores its own id; `0x107886`, the installer's `scpi_task_create`, the SCPI task's, which `installer_duartb_transmit_interrupt` (`0x103c90`) signals `0x20` |
| `installer_idle_loops` (`0x10b034`) | `idle_loops` | `installer_root_task`'s endless loop counts it |
| `0x10b038` to `0x10b0c2` | `float_status` (`0x1038b0`) to `errno` (`0x10393a`) | float status and control, the atexit functions and their count, `rand_seed` and `errno`, in the primary's order; `installer_entry` (`0x10135c`) sets them as `primary_reset` does, control `0x7480` and the seed 1 |

`0x10abe6` and `0x10abe7` are only cleared, by the installer's
`scpi_format_response` at `0x1072f0`, as the primary's `0x102c60` is
(below); the installer keeps no echo of its responses.  The decompiled
C's `0x10ffe6` to `0x10fffe` are not cells but the start-up stack:
`primary_reset` and `installer_entry` load SP with `0x10fffe`, push a
zero, link and push the arguments and return address of their call to
`primary_start` and `installer_start`, and `boot_reset`'s `0x10fffa`
is the return address of its call to `boot_unpack_installer`;
`0x10ffd0` is an address the RAM tests step to.

## The SCI port's driver

The QSM's SCI port is driven as DUART channel B is.  Its exchanges,
`sciR` and `sciW`, and their tokens are `sci_exchanges` (`0x103150`,
`sci_exchange_state`); its receive ring is `sci_ring` (`0x103188`,
`serial_ring`); and `sci` (`0x10328a`, `sci_driver`) has the same send,
flow-control, error and echo state as `duartb`, but for the serial
settings it applies itself.  SCCR1 gives the SCI even or odd parity,
PE and PT (MC68331UM D.4.5); `sci_init` uses them for those settings,
with `seven_bits` set so that the parity bit received is stripped, and
makes mark parity itself, `mark_bit` sending each character with its
top bit set.  The receive interrupt collects SCSR's OR, FE and PF --
overrun, framing error or break, parity error (D.4.6), not NF -- in
`receive_errors`.  `sci_puts` sets TIE, the transmit interrupt, sends
to the string's NUL, not by count, and waits for event `0x200`.

## The QSPI's lock

Several tasks talk to the QSPI's devices -- the ADC, the DACs, the
FPGA's counters -- and take turns through a lock, `qspi` (`0x1032a6`,
`qspi_state`): `qspi_acquire` takes it if it is free, else puts its task
in a ring of sixteen and waits for event `0x400`; `qspi_release`, or the
QSPI's interrupt when a transfer ends, gives it to the next task waiting
or frees it.  The interrupt also copies the transfer's result from the
QSPI's receive RAM (`qsm.rr`, `0xfffd00` to `0xfffd1f`, MC68331UM
Table D-13) to the buffer at `+0x46`, `+0x4a` words,
and clears `+0x4d`, for which `qspi_start` waits.

## The QSPI's devices

A transfer names its device by I/O device 1's minor number, a
`qspi_device`, which `qspi_queue_setup` (`0x20578`) turns into the
queue's command RAM and SPCR0 through its jump table at `0x205c4`,
cases 0 to 12.  Each command byte's low four bits drive PCS3 to PCS0
(MC68331UM D.4.16).  The reset code makes all four QSPI pins
(PQSPAR `0x7b`) and outputs (DDRQS `0xfe`) with PORTQS `0xff`
(`0x12036` to `0x12046`), so they idle high and assert low (6.3.6).
The codes the firmware writes, 0 to 7, all have PCS3 low and several
lines low at once, so the board decodes the lines as a number (the
manual's 16 decoded selects, 6.3); the decoder itself is not
documented.  SCK is the 16.777 MHz system clock over twice SPCR0's
divider (D.4.10).

| Device | Name | Code | Queue | Callers |
| ------ | ---- | ---- | ----- | ------- |
| 0 | `QSPI_UNUSED_36_BIT` | 0 | three 12-bit words, held selected, SPI mode 3, divider 17; a read sends zeros | none: `0x1f278` sends a 1, its argument's bits 26 to 2 and ten 0s, and nothing calls or names it |
| 1 | `QSPI_ADC` | 1 | one 16-bit word, mode 3, divider 24 | `adc_read`, `qspi_adc_test`; an ADC0838 (`ovens.md`) |
| 2 | `QSPI_HDAC` | 2 | three 12-bit words, mode 2 to write and 3 to read, divider 70 | the hex DAC's routines and test |
| 4 | `QSPI_UNUSED_WORD` | 4 | one 16-bit word, mode 3 to write and 2 to read, divider 8, as the EFC DAC's; its queue ends at entry 1, which it does not load (`quirks.md`) | none |
| 5 | `QSPI_UNUSED_TWO_WORDS` | 5 | two 16-bit words, mode 2, divider 2 to write and 5 to read | none |
| 6 | `QSPI_FPGA_BLOCK` | 6 | up to 16 16-bit words, mode 2, divider 2 to write and 9 to read | `fpga_program`; `0x1f664`, unreferenced |
| 7 | `QSPI_EFC` | 7 | one 16-bit word, mode 3 to write and 2 to read, divider 8 | `efc_write`, `qspi_efc_test`; an AD569 (`efc.md`) |
| 9 | `QSPI_FPGA_TAIL` | 6 | two 16-bit words, as device 6 | `fpga_program`; `0x1f680`, unreferenced |
| 10 | `QSPI_FPGA_WORD` | 6 | one 16-bit word, as device 6 | none: `0x1f698`, unreferenced, sends the first word of its stack argument's slot |
| 11 | `QSPI_FPGA_BYTE` | 6 | one 8-bit transfer, as device 6 | none: `0x1f6b0`, unreferenced, likewise |
| 12 | `QSPI_FPGA_READBACK` | 6 | one word of 8 to 16 bits, mode 2, divider 9 | the FPGA's verification |

Devices 3 and 8, and any past 12, return 1 and set nothing up.  Every
image's devices 4 and 5 are set up byte for byte as here, and none
calls them.  The Z3801A 3543 and Z3816A 4001 images set device 0 up
as here, with the same unreferenced `0x1f278`; the 58503A (3633, 3704)
and 58503B images set it up for one 8-bit word and send it the bytes
of their front panel's routines (`0x4812e` and `0x53736` to `0x5395c`
in 3704, beside the latch bits 6 and 7 of `outputs.md`), and the
Z3815A's differs again.  So device 0 is each product's own, and the
Z3805A's has no user.  Device 7 is set up as here in the Z3801A 3543
and the 58503A (3633, 3704); the 58503B (`0x2ee76`), Z3815A 4010
(`0x30f80` to `0x30f86`) and Z3816A 4001 (`0x2f886`) images write it
in mode 2 and read it in mode 3, divider 4, as device 2, and their EFC tests shift the word read back right a
bit before comparing it.

## The EFC's gain

`efc_gains` (`0x102554`, `efc_gain_values`, 24 bytes) is the fractional
frequency one EFC count moves, which `pllp_task` sets to 6.25e-13
through `efc_gain_set` (`0x474c2`), and what that derives from it: its
reciprocal three times, as `fine` and `coarse`, the time interval's
scaling in `startup_pll` and `pll_normal`, and their division by the
loop's time constant each take it; 6.25e-10 in counts, the bound those
two compare a step with; and 5e-9 a day in counts a second, which
nothing reads.

## The self-tests' results

`selftest` (`0x100c24`, `selftest_results`, 68 bytes) holds a word for
each self-test, nonzero if it failed: the reset code's CPU, RAM and UART
tests, whose failures also light OP4 to OP6 (`outputs.md`, with the
mask at `+0xc` that `duart_init` writes back), then the EEPROM, the
FPGA's counters, the receiver's `@@Ca` result (`console.md`), the
interpolator, the supplies, the internal reference and the QSPI's
devices.  The RAM test's word has bit 0 for a pattern that failed, its
bits at `+4`, and bit 1 for an address line that aliases, the lines at
`+6`; the interpolator's calibration leaves at `+0x18` whether it
succeeded and the tries it took, and its sample test both ends'
readings at `+0x1a`.  `selftest_summary` makes the failures bits at
`+0xe`.  `selftest_run` (`0x18a74`) runs test n, 0 to 13, keeps n at
`+0x42`, and copies its result to `+0x36` and, for the RAM and
interpolator tests, two details to `+0x3a`: what `*TST?` and
`:DIAGnostic:TEST?` report.  The start-up clear begins at `0x100c3c`,
within the record, so the reset code's results and the rest up to the
interpolator's survive a warm restart.  `supplies_test` (`0x18546`)
sets the supplies' word's bits 0 to 2 for 5 V outside 4.5 to 5.5,
+15 V outside 14 to 16 and -15 V outside -16 to -14 (immediates at
`0x1855a` to `0x185c6`), the health monitor's bounds below: 10 percent
of 5 V but 1 V, 6.7 percent, of 15.  The Z3801A 3543 and 58503A 3633
images hold the same six.  No manual in `third_party/hp` whose text
extracts gives a tolerance for the three supplies (`58503a-01` is a
scan); the 55300A's guide gives its own A2 supply's at J1 as
4.8 to 5.2 V and 14.5 to 15.5 V (`097-55300-01`, Table 6-2), a
different product's figure, not this one's.

Two ROM tables run the tests.  `selftest_execute` (`0x182ec`) calls
entry n of the 14 at `0x18458` twice, with 0 and then 1: entry 0 is
`selftest_all`, 1 to 11 the named tests, 12 and 13
`selftest_interpolator_calibration` and `selftest_interpolator_sample`,
which run `interpolator_selftest` and `interpolator_sample_test` on
the second call.  `selftest_print_failure` (`0x18600`), which
`pllp_task` calls when the stage is `PLL_STAGE_POWERUP`, walks the
pairs at `0x186b0`, a check and its name to a null check: "DISP"
`lamp_test_command`; "PROC", "RAM" and "EEPROM", which return
`selftest`'s `cpu`, `ram` and `eeprom`; then "UART", "QSPI", "FPGA",
"INTERP", "INT_REF", "GPS" and "POWER", the `selftest_*_with_lamp`
routines, each running its test, lighting OP6 for the UART and OP7
for the rest on a failure (`outputs.md`) and returning its word.  It
prints "FAIL: NAME, error code: %02X" for each nonzero result.

## The GPS request ring

`gpsm_task` keeps the GPS requests it has taken from `gpsx_exchange`
and not yet sent in a ring, `gps_requests`
(`gps_request_ring`): five 26-byte entries to `0x10141f`, then the
oldest's address at `0x101420` and the next free one's at `0x101424`.
It is empty when the two are equal, so it holds four.
`gps_request_queue` (`0x4bc74`) queues a request unless one from its
sender (`+8`) is waiting, and replaces the newest waiting one, rather than
queue behind it, if that one's sender is 3 or 4 and its `+0x12` is
clear; a request whose code (`+0xa`) is `0x45` empties the ring
first.  The ring's routines (`request_ring_clear` to
`request_ring_newest_replaceable`, `0x4baaa` to `0x4bc1c`) read
nothing else of an entry.

An entry is the message itself, a `gps_request_entry`.
`pll_scpi_send_to_loop` (`0x42dc4`), `gpsx_send` (`0x46636`) and
`gps_request_post` (`0x4bd2c`) each link a 26-byte frame, build the
message in it and send its address to `gpsx_exchange`; `gpsm_task`
receives into 26 bytes at `-218` from its frame pointer, and
`pllp_task` and `gps_selftest_run` take the replies from `plla` into 26
bytes at `-28` and `-42`.  The kernel copies `+0x04` to `+0x17`, as
for a `pllc_request` ("The pllc task's SCPI requests"); the senders
clear `+0x00` and `+0x04`.

| Offset | Field | Filled by | Read by |
| ------ | ----- | --------- | ------- |
| `+0x08` | `sender` | `gps_request_sender`: `GPS_SENDER_SEQUENCE` (1) `gpsx_send`, the loop's GPS sequences; `GPS_SENDER_SETTING` (2) `pll_scpi_send_to_loop`, a setting; `GPS_SENDER_COMMAND_MONITOR` or `GPS_SENDER_STATUS_MONITOR` (3 or 4; the Z3815A 4010's 4 or 5, its 3 `GPS_SENDER_SETTING_OTHER`, which `pll_scpi_send_to_loop`'s caller passes for a message whose byte +5 is neither 0 nor 5, and with which `gps_console_request` takes another status snapshot) `gps_request_post`, the command and status monitors; the first three are `common/types/gps_request_sender.h`'s, the rest each image's own | `request_kind_valid` (1 to 4, the Z3815A's 1 to 5, its table ended by `GPS_SENDER_NONE`), `gps_count_response`, `pllp_task` |
| `+0x09` | `result` | `GPS_RESULT_REJECT` (1), as every sender sends it; `gps_count_response` its kind before sending it back to `plla` | `pllp_task`, as `gps_ack_code` for `GPS_SENDER_SEQUENCE` and `pll_scpi_complete`'s success for `GPS_SENDER_SETTING` |
| `+0x0a` | `code` | the request, a `gps_request_code`: an Oncore message below `0x31`, a step to `0x46`, a script to `0x59` | `gps_request_class`, `gpsm_task` |
| `+0x0c` | `argument_mode` | `gpsx_send`'s argument, `GPS_ARGUMENTS_SET` (0) from the others but a `gps_request_post` of code `GPS_POST_STEP` (4) | `gps_request_class`, `gps_request_step` |
| `+0x0e` | `arguments` | `gpsx_arguments`, `pll_scpi_gps_arguments`, or `gps_request_post`'s | four longs `gpsm_task` copies to `gps_request_step` |
| `+0x12` | `sent` | `gps_request_post`'s last argument: 0 for the command monitor's request, 1 for the status monitor's `0x4b` | `request_ring_newest_replaceable` |

Nothing in the GPS task writes `+0x12`, so whether `sent` names what it
means is open.

The Z3815A 4010's entry is 28 bytes, two more, and its ring six of
them, `gps_requests`, the oldest's address at `+0xa8` and
the next free one's at `+0xac` (`request_ring_put`, `0x576c6`, steps by
28).  Before it translates a request to the GT-74's
(`gps_request_translate`), `gpsm_task` keeps its code and argument mode
at `+0x14` and `+0x16` (`untranslated_code`,
`untranslated_argument_mode`, `0x57fd2`), and `gps_count_response`
puts them back before the entry goes back to its sender (`0x57646`), so
that the sender sees the code it sent.  The record is each image's
own, all its fields in each image's `smartclock.h`; the command
`gpsm_task` runs, `gps_running_command`, holds the longer request, so
that its fields from `script` on are each two bytes further in
(`0x5806a` to `0x581be`).

<!-- address_tables.py gps_requests -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `gps_requests` | `0x101606` | `0x101a14` | `0x10139c` | `0x101b88` | `0x10139e` | `0x101712` | `0x1016f0` | `0x10163c` |
<!-- end address_tables.py -->

## The GPS command log

`command_log` (`gps_command_log`, `0x1ac` bytes) is the
"GPS Receiver Command Log": 21 20-byte entries,
`gps_command_log_entry`, then the oldest's address at `+0x1a4` and the
next free one's at `+0x1a8`.  It is empty when the two are equal;
`command_log_add` (`0x4c66e`), which `gpsm_task` calls on each command
it sends, drops the oldest when the ring is full, so it holds 20, the
page's "[last 20]".  `command_log_clear` (`0x4c65e`) empties it, from
`gpsm_task`'s start and `clear_gps_debug` (`0x4c918`).
`command_log_add` takes the request's sender (`+8`), code (`+0xa`),
message index (`+0x1e`) and query flag (`+0x20`), the two characters
after the ID in `gps_last_program_message` (`gps_message_to_text`'s
text, the first byte after the ID in hex), and a date and time: when
`get_date_time` (`0x136fe`) returns 1, the clock not set since
power-up, `@@Ba`'s (`gps.status`) through `oncore_date_pack` and
`utc_to_local`, else the clock's, setting `from_clock`.  Nothing writes `+3` or `+0xb`.

`gps_print_command` (`0x4c754`) prints the oldest entry of the log it
is given and advances past it, returning 0 when the log is empty; so
`gps_print_command_log` (`0x4c940`) empties the log it prints, "(no
commands were issued since last read)".  `gps_print_commands`
(`0x4c9d4`), the `pr_gps_cmds` word's (`0x1b746`), prints
`command_log`.

`command_log_snapshot` (the same type) is a copy:
`status_snapshot_update` (`0x4c870`) copies `command_log` over it
when it takes the snapshot at `0x10168e`, and moves the copy's two
addresses into the copy.  `gps_print_1pps` (`0x4c9e2`) prints it after
the two snapshots, keeping its `+0x1a4` so it can be printed again.

The Z3815A 4010's is its own, the "GT-74 Command Log" (`command_log`;
its copy `command_log_snapshot`): 21 entries of `0x16` bytes, the
oldest's address at `+0x1ce` and the next free one's at `+0x1d2`, each
the request's sender (`+0`), its code as received and as translated
(`+2`, `+4`), the sentence's code (`+6`), up to two characters of the
sent text after the sentence's address (`+8`), the query flag (`+0xb`),
`from_clock` (`+0xc`), the date (`+0xe`) and the time (`+0x12`)
([`records/firmware-z3815a-4010-waves.md`](../records/firmware-z3815a-4010-waves.md)).

<!-- address_tables.py command_log command_log_snapshot -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `command_log` | `0x101af6` | `0x101e02` | `0x1017f4` | `0x101e5c` | `0x1017f6` | `0x101da8` | `0x101ade` | `0x101cac` |
| `command_log_snapshot` | `0x101ca2` | -- | `0x1019a0` | -- | `0x1019a2` | `0x101f7e` | -- | `0x101e58` |
<!-- end address_tables.py -->

## A date and time

`datetime_add` (`0x11396`) and `datetime_subtract` (`0x11428`) take
two 8-byte records, `packed_datetime`: a time, its hours, minutes and
seconds in the low three bytes of the long at `+0`, and at `+4` a date,
which `date_to_days` (`0x10f46`) makes a day count and `days_to_date`
(`0x10e72`) makes again.  The first record is what to add or take
away, its `+4` a count of days; the second is changed in place,
carrying seconds into minutes, hours and days.  Their callers --
`utc_to_gps`, `gps_to_utc`, `utc_to_local`, `local_to_utc`,
`leap_event_schedule_utc` -- keep both records on their stacks; the
names file types them (`local` rows), since the decompiler splits each
into two longs.

`days_to_date` makes December 31 of a leap year the next year's
January 0 (2024-12-31 comes out 2025-01-00), and `datetime_add`, and so
`utc_to_local` and the periodic klok entries, inherit it; `gps_to_utc`
takes the GPS-UTC offset as 0 while it is valid and the real one only
while it is not (`0x115a6`), where `utc_to_gps` tests it the other way.
The hand-written C keeps both, as the firmware has them.

A time is a `time_of_day`, its reserved byte, hour, minute and second,
and a date a `calendar_date`, its year word, month and day, where the
code works on them byte by byte: the clock record's times, the Oncore
status's time after its date (`oncore_date_fields`), the reset record's
and the command log's, and the locals the clock routines carry in.  A
routine that shifts the bytes out of the whole value
(`hms_to_seconds`) keeps it a long, whose shifts the decompiler would
not read as fields.

## sprintf's output

`sprintf` (`0x60896`) and `vsprintf` keep an 8-byte record on their
own stacks, `sprintf_output`, and pass it to `doprnt` (`0x5fb0c`),
which passes it untouched to `sprintf_put` (`0x608c4`): the cursor in
the caller's buffer at `+4`, which `sprintf_put` writes at and advances,
and which the caller ends with a NUL.  Nothing reads `+0`.  The
decompiler, given no type for it, splits the record into two locals,
which a compiler need not keep adjacent; the names file types it
(`local` rows).

## A double's decimal digits

`scpi_double_to_decimal` (`0x24e18`) writes a 20-byte record at A0,
`scpi_decimal`: the sign word at `+0`, sixteen ASCII digits at `+2`,
and at `+0x12` the exponent of 0.d1d2...  `scpi_real_to_text`
(`0x2553a`) keeps it on its stack, typed by a `local` row; untyped,
the decompiler took it for a single byte, and gcc's copy of the routine
wrote the record over the buffer pointer beside it.

## A numeric parameter's units

`scpi_parse_message_unit` (`0x26ab6`) calls a parameter's converter
with the parsed token, a pointer it does not use, where the value
goes, and the table at `+4` of the parameter's descriptor (the push at
`0x26c78`): its units, `scpi_unit`, 6 bytes each to a zero name
(`scpi_match_suffix`, `0x27a2a`, steps by 6 at `0x27a4a`).  A unit's
name, at `+0`, is upper case and reversed, since
`scpi_suffix_compare_tail` (`0x279d6`) matches it against the
suffix's end: the table at `0x53d6e` holds `ZHM` and `ZH`, MHz and Hz.
Its word at `+4` is the power of ten the unit scales by, 6 for MHz, or
-128 for a unit that takes a one- or two-letter multiplier before it,
which `scpi_multiplier_exponent` looks up in `scpi_multipliers`.
`scpi_apply_suffix` (`0x27ae4`) stores the exponent at the token's
`+0x22` and the unit's index plus one at `+0x24`, and the converters
copy that word after the value.

`scpi_node_find` (`0x27baa`) looks a keyword up in a child list by
bisection; the keyword is a `scpi_keyword`, its length at `+0` and its
text from `+2` (`0x27bb2`, `0x27bc6`).  `scpi_trg_defined` builds one
for `_TRG` in its 20-byte frame (`0x27f7e`), a `local` row, so that gcc
keeps the length beside the text.

## The SCPI lexer's token and port

`scpi_scan_token` (`0x26ee0`) reads a command through a port,
`scpi_port` -- the console's at `0x29e18`, its read routine and its
method table, `scpi_port_methods`, at `0x29dd4` -- and fills a token,
`scpi_token`, by kind: a keyword, a number, a non-decimal number, a
string, a block or a `$` digit.  A number, `scpi_number` (`0x26`
bytes, the token's frame in `scpi_parse_message_unit`), holds its sign,
16 digit values, its exponent and units suffix, and the suffix's scale
and unit index that `scpi_apply_suffix` stores; the converters
`scpi_number_to_short` to `_double` read it.  The status system writes
the status byte through the port's methods at `+0x30` to `+0x40`.

## The snapshot's satellite sets

`satellite_sets_build` (`0x49474`) fills the snapshot's
`satellite_sets`, `0x2a` bytes: the visible, used and tracked GPS
satellites as bits of a long and the pseudolites as bits of a byte, and
the tracked but unused ones in three bands by the `@@Ba` channel's
mode, 1 to 4, 5 and 6, and 7 and 8 (`0x494f6` to `0x4951a`).  The
bands' names, `acquiring`, `synchronized` and `ephemeris`, are ours,
read from the modes; the firmware names none.

## The health monitor's supplies and EFC

`hmon_task` (`0x247d4`) calls `hmon_check_supplies` (`0x23d80`) every
tenth pass, and each call takes one reading, `hmon_supply_step`
(`0x101cf2`) choosing it through the jump table at `0x23dca` and then
advancing, 0 to 7: the temperature, the double oven, +15 V, the
oscillator current, 5 V, the oven, -15 V and the antenna current.  Each
goes to its 0x30-byte monitor, eight from `0x101b72` to `0x101cf1`,
which the step follows.  `monitors_reset` (`0x23c2a`) zeroes it.

`efc_range` (`0x101cf4`, `efc_range_state`, 3 bytes) is what the code
reaches through `0x101cf4` in A0 or A2.  `efc_clamp` (`0x2426e`) sets
`clamped` with happening `'B'` when it clamps the EFC to 0 or 1048560,
and clears it with `'C'` when a value is back in range.
`hmon_check_efc` (`0x242f0`), every 1024th pass, counts in
`near_end_checks` the consecutive checks with `pll.efc` outside 52428
to 996132, held at 5; past 5 it prints "EFC near end of range" and sets
`near_end` with `'@'`, and a check inside clears the count and `near_end`
with `'A'`.  `efc_clamp_reset` (`0x242de`) zeroes the three.

## The EEPROM's lock

`eeprom_init` (`0x30f10`) creates `eepx` into `eepx_exchange`
(`0x101d18`) and sends it one 16-byte message, `eepx_token`
(`0x101d1c`, `eeprom_lock_token`): a zero status, the exchange's id, no
owner and no depth.  `eeprom_lock` (`0x30fae`) receives the message into
the same cells with `request_x`, then stores its task (`psos_my_pid`)
as `owner` and zeroes `depth`; called again by the owner, it adds one to
`depth` instead.  `eeprom_unlock` (`0x3105e`) counts `depth` down, and at
0 clears `owner`, checks `exchange` against `eepx_exchange` ("eepx
semaphore has been corrupted") and sends the message back; "eepx_close
and not owner" when another task calls it.  It is the recursive lock
`mutex_acquire` (`0x1043a`) keeps, owner at `+8` and count at `+0xc`.
"Unable to initialize eepx: %X" and "Unable to acquire eepx token: %X"
print pSOS's error code, not `status`, which nothing reads.

Both routines do this only while the flag at `0x1037dc` is set and the
interrupt mask is 0; with the flag clear they do nothing, and
`eeprom_lock` returns 0.  With it set at a higher mask, `eeprom_lock`
returns 1, failing, while `eeprom_writing` (`0x101d34`) is set: `eeprom_write_byte`
(`0x31128`) and `eeprom_write_page` (`0x3119e`) set it while they write
and poll, and clear it before `eeprom_unlock`; `eeprom_lock_init`
(`0x30f08`) clears it.

## The lifetime record

`lifetime` (`0x101d00`, `lifetime_state`, 12 bytes) is the EEPROM's
lifetime record at `0x400060` (32 bytes, "EEPROM records" above) in
RAM: `lifetime_record_read` (`0x30a3e`) loads its date (`+2`), count
(`+6`) and EFC (`+0xa`) when the checksum is good, the EFC as mid-scale,
524288, when it has the bits `0xe8000000` set; else it sets 1994-01-01
(`0x7ca0101`), 0 and 524288.  `lifetime_record_write` (`0x30ab4`) writes
them back in that order when they differ from the EEPROM's.
`lifetime_update` (`0x30b66`), given a date unlike `date`, stores it,
adds one to `count`, takes `pll.efc` as `efc` in normal PLL, and writes
the record; it then cancels the clock event of class 2 and schedules
another with `clk_do`, keeping its return in `lifetime_event`
(`0x101d14`), which nothing reads.  `clock_init` (`0x13908`) takes the date from `date`, and
`klok_task_create` (`0x109ae`) passes it to pSOS service 31; `pll_init`
(`0x473d2`) starts the EFC from `efc` through `efc_clamp`, and
`:DIAGnostic:LIFetime:COUNt?` (`0x2b3b6`) returns `count`.
## The health monitor's ADC monitors

`adc_monitors` (`0x101b72`, `adc_monitor[8]`, 48 bytes each, to
`0x101cf1`) are the health monitor's: `hmon_check_supplies`
(`0x23d80`) takes one ADC reading a call, stepping `hmon_supply_step`
(`0x101cf2`) through 0 to 7 by its jump table at `0x23dca`: temperature,
double oven, +15V, oscillator current, 5V, oven, -15V and antenna
current, that order in the array.  `monitor_average_add` (`0x23c5a`)
puts a reading in `samples` at `sample_index` and, once ten are in,
sets `valid` and keeps their mean in `value`; the oscillator current
goes through `monitor_filter_add` (`0x23cc4`) instead, 0.9 of the old
`value` and 0.1 of the new, `valid` from the first.
`monitor_out_of_range` (`0x23d28`) counts readings outside a range in
`out_of_range_count`, held at its limit, true once past it; for the
double oven (above 6.8, only while `outer_oven_enabled`, `0x101b71`),
+15V (14 to 16), 5V (4.5 to 5.5) and -15V (-16 to -14), each limit 5,
`hmon_check_supplies` keeps `out_of_tolerance` and reports "... is out
of tolerance" and "... is now within tolerance" as it changes.
`adc_average` (`0x2410e`) returns a channel's `value`, or a default
while it is not `valid`.  `monitors_reset` (`0x23c2a`) clears `+0x2c`
to `+0x2f` of all eight, its loop running 0 to 7, and the step.

## The GPS task's request step

`gpsm_task` runs a script as a list of step pointers; the step at
`0x101b56`, `gps_request_step` (`gps_script_step`, 20 bytes), is in RAM,
and the one-step script `gps_script_message` (`0x50cc2`) points at it.  For a request
`gps_request_class` (`0x4bdba`) puts in class 0, a message, `gpsm_task`
copies the request's code and a byte into `code` and `argument_mode`
and its four arguments into `arguments`, and runs that script
(`code` is a `gps_request_code` in a signed word,
`gps_request_code_word`, which the task reads with `move.w` and
compares signed, `0x4c1c6` to `0x4c1d2`; so is the request's own
code, `gps_request_entry`'s `+0x0a`, which `gps_request_class`
compares signed and `gps_script_lookup` sign-extends, the running
command's `message` at `+0x1e`, and the code `gps_request_post`,
`gps_message_supported` and `gps_response_decode` take, and
`gps_console_request`, `gps_request_build`, `gps_response_match` and
`gps_response_timed_out`, which sign-extend it (`0x4c578`, `0x4f948`,
`0x4fba2`, `0x4b9c0`), `gps_response_index`, and the command log's
`code` and `message`, `0x4c686` and `0x4c68c`); for
class 1, a script, it copies only the arguments.  A step whose
`argument_mode` is `GPS_ARGUMENTS_FROM_REQUEST` (2) takes its arguments from `gps_request_step`'s,
from the index in its own first argument.  `raim_request_arguments`
(`0x4c4e8`) sets the four.

Around it: `raim_suspect_time` (`0x101b4e`) is the uptime at which
`raim_monitor` (`0x4b01e`) sets `gps.raim_assessment` to
`GPS_RAIM_ALARM_DETECTED` (2); four seconds on with the solution still
not OK it makes it `GPS_RAIM_ALARM` (3).
`gps_status_fresh` and `gps_raim_fresh` (`0x101b54`,
`0x101b55`) are set by `oncore_position_message` and
`oncore_traim_message` (`0x4f85c`) and taken by the status monitor in
`command_monitor` (`0x4b46e`).  The console word `abr_stat`
(`diag_abr_stat`, `0x1b540`) leaves gps command 7, whose argument
`gps_command_send` (`0x470aa`) stores in `gps_status_print_interval`
(`0x101b6a`): `oncore_position_message` prints `gps_debug_status`
every that many `@@Ba`, counting in `gps_status_print_count`.
`fpga_programming` (`0x101b6c`) is set while `fpga_program` (`0x22da4`)
runs, and `gps_pps_check` and `internal_pps_check` skip their checks
while it is.

## The loop task's flags

`pllp_task` (`0x47528`) clears these at its start and tests them each
pass:

| Address | Name | Set by | What follows |
| ------- | ---- | ------ | ------------ |
| `0x102540` | `pll_restart_requested` | `diag_pll_restart` (`0x1b7c6`) | `pll_restart` |
| `0x102541` | `pll_debug_enabled` | `diag_pll_debug` (`0x1b7d0`) | the loop routines' debug messages |
| `0x102542` | `clock_change_applied` | `clock_record_advance` (`0x13502`), applying a pending leap second or offset change | `nv_save(4)` |
| `0x10254e` | `pll_scpi_reply_pending` | `pll_scpi_command` (`0x432bc`) | `pll_scpi_receive` takes no new request until `pll_scpi_complete` or `gps_diag_complete` clears it |
| `0x10254f` | `pll_scpi_signal_delay` | the actions `holdover_initiate` (`0x45aaa`) and `temporary_hold_set` (`0x45af0`) | `pll_scpi_receive` waits that many passes before signaling the SCPI task |
| `0x102550` | `gps_reference_good` | `pllp_task`, while `gps.reference_qualified` and not `gps_pps_dead` | status happening `0x1e`, `0x1f` on clearing; clear, the stages add `HOLD_CAUSE_GPS` |
| `0x102587` | `gps_ack_abandoned` | `pll_restart` and a stage change, while an acknowledgment is awaited | the next acknowledgment or its timeout only clears `gps_ack_awaited` |
| `0x102588` | `douglas_start_requested` | `:DOUGlas:STATe`'s done hook, `douglas_state_done` (`0x46340`), `douglas_state` 0 | `gps_init_sequence` (`0x46838`) returns from state `0x11` to `0xe`, averaging |
| `0x102589` | `douglas_stop_requested` | the same, `douglas_state` set | states `0xe` to `0x10` go to `0x11` |
| `0x10258a`, `0x10258b` | `douglas_finish_requested`, `douglas_finish_nv_argument` | `douglas_finish_request` (`0x46368`), the action at `0x4135a`, from `:GPS:POSition` while averaging, and its source argument | state `0xe` saves the averaged position, `nv_save` given the argument; 4 otherwise |
| `0x10258d`, `0x102590` | `selftest_requested`, `selftest_number` | the self-test action, `selftest_request` (`0x46326`), and its index | `PLL_STAGE_DIAG`; `gps_diag_sequence` (`0x471fc`) runs `selftest_run` on the number |
| `0x10258e` | `leap_recheck_requested` | `diag_leapsec`, entering powerup recovery | `gps_leap_sequence`'s wait returns to state 1 |

`gps_ack_wait_count` (`0x102582`, a word) counts the passes an
acknowledgment is awaited; past `0x4b0` it sets `gps_ack_code` 8,
"GPS acknowledgment timed out".  `restart_reference_seconds`
(`0x10258c`) is `pll.reference_seconds` as `pllp_task` found it,
which `clock_set_from_reference` (`0x46290`) counts from, with
`restart_reference_uptime` (`0x102594`), `pll.reference_uptime` as
found.  `clock_gps_mismatch` (`0x102552`) is
`clock_check_against_gps`'s (`0x43f18`) first mismatch, cleared on a
match or once it has set the clock.  Three are only written:
`clock_change_armed` (`0x102543`), set by the clock events
`leap_minute_59_arm`, `leap_minute_61_arm`, `offset_step_down_arm`
and `offset_step_up_arm` that arm a leap second or offset change; `pll_lock` (`0x102546`, a long), 1 from `diag_lock`
and on entering holdover recovery and PLL startup, 0 on entering
powerup; and `time_zone_change_pending` (`0x102551`), set by
`time_zone_changed`, cleared by `:PTIMe:TZONe`'s done hook,
`time_zone_done` (`0x45a2e`), and `pll_init`.  `0x10253e` and `0x10253f` are only
cleared, by `pllp_task`.

## ROM tables

Each ROM table the names file types covers its bytes exactly; the
code, or a neighbor the code reads, gives its length.

`installer_records` (`0xbbc`): `boot_unpack_installer` (`0xaa0`)
loads the length, 42861, with the address, returns 0 at once if it is
2 or less, and walks an `S`, 17 records of a `C`, a 32-bit count, a
32-bit RAM address and that many bytes, then an `E` at `0xb328`, the
last byte (`restart.md`).

The Oncore field tables run from `0x50fd2` to `0x5100e`, each to its
`0x80`, the next beginning after it; `0x5100f` is
`survey_progress_text`'s `"%+.1f"`.  Each decoder passes its own with `pea`, and the bytes each
table writes are the size of its record above:

| Table | Message | Bytes | Program | Writes |
| ----- | ------- | ----- | ------- | ------ |
| `0x50fd2` | `@@Ba` | 6 | `04 00 1d 00 1c 80` | 63 |
| `0x50fd8` | `@@Bb` | 10 | `01`, 12 times `00 01 00 03 00 03` | 121 |
| `0x50fe2` | `@@Bc` | 2 | `4b 80` | 75 |
| `0x50fe4` | `@@Bk` | 2 | `3e 80` | 62 |
| `0x50fe6` | `@@Bn` | 16 | `02 00 03 00 85 03 04 00 0a 00`, 6 times `01 00 04` | 63 |
| `0x50ff6` | `@@Ce` | 12 | `85 03`, 6 times `01 00 85 03 02 01 00` | 64 |
| `0x51002` | `@@Bd` | 2 | `10 80` | 16 |
| `0x51004` | `@@Cj` | 11 | `82 82 21 83 82`, 9 times `1a 83 82` | 277 |

`oncore_messages` (`0x4fece`, `oncore_message_entry`, 56 bytes):
`gps_response_lookup` (`0x4b7ac`) searches entries 0 to `0x30`, and
the ID strings start at `0x50986`, 49 entries on.  They are a pool,
`0x50986` to `0x50a46`, that only the table's pointers reach: each
entry's two-letter ID with its NUL (`oncore_id_Aa` on, `char[3]`; the
seven empty slots have none, and `gps_response_lookup` compares their
null `id`'s bytes, the reset vector's at 0), and between them the query
forms `+0x16` points at (`oncore_query_Aa` on), which
`gps_request_build` copies to their NUL, `0xee` standing for a zero
byte: 42 IDs and eleven forms for 30 messages, `@@Ag`'s single `0xff`
eleven others' too, the table's 72 pointers.  `0x50a45`, one more
`0xff` form, no entry points at.  The layout is
`oncore/README.md`'s; `gps_response_timed_out` (`0x4b9a6`) compares
the uptime elapsed with the byte at `+0x1a`, `gps_response_lookup`
returns the word at `+0x1c`, `gps_response_match` (`0x4fb86`)
switches on the byte at `+0x1e`, and `gps_response_decode`
(`0x4faa2`) calls up to three decoders from `+0x20`.

The SCPI action descriptors (`scpi_action_param`, 6 bytes, type 2)
run from `0x4132a` to `efc_history_update` at `0x4137e`, 14 of them,
each referred to at its own address.  `validate_or_doaction`
(`0x42d02`) refuses an index above `last_index` and clears its
caller's flag, so `pll_scpi_command` neither calls `finish_scpi_cmd`
nor saves; `pll_scpi_do_action` calls `action` with the index and the
source, and sets `pll_scpi_reply_pending` for the self-test's alone.
Each descriptor's label names the command whose handler sends it; the
actions, which nothing calls directly:

| Descriptor | Sent by | Action |
| ---------- | ------- | ------ |
| `0x4132a` | `:DIAG:PTIMe:TINTerval?` | `pll_action_nothing` (`0x41328`), a bare `rts` |
| `0x41330` | `:ROSC:HOLDover:RECovery:INITiate` | `holdover_recovery_initiate` (`0x45a5c`): ends a manual holdover, clearing `manual` and the manual hold cause |
| `0x41336` | `:ROSC:HOLDover:INITiate` | `holdover_initiate` (`0x45aaa`): sets them, past power-up |
| `0x4133c` | `:DIAG:TOFFset`, `:GPS:ADELay` | `temporary_hold_set` (`0x45af0`): the temporary-mode hold cause |
| `0x41342` | `:SAMPle:ACTion` | `sample_action_print` (`0x43426`): "sample action 1" to "3" through `task_debug_message` |
| `0x41348` | `*TST?`, `:DIAG:TEST?` | `selftest_request` (`0x46326`) |
| `0x4134e` | `:PTIMe:SYNChronization:IMMediate` | `sync_immediate_request` (`0x45b42`): `pll.sync_requested` in power-up or holdover recovery |
| `0x41354` | `:ROSC:HOLDover:RECovery:LIMit:IGNore` | `holdover_recovery_limit_ignore` (`0x45b0c`): `pll.ti_limit_override` |
| `0x4135a` | `:GPS:POSition`, while averaging | `douglas_finish_request` (`0x46368`) |
| `0x41360` | `:SYSTem:PRESet` | `nv_clear_and_reset` |
| `0x41366`, `0x4136c` | `:SYST:COMM:SER1:PRESet` | `duartb_settings_preset` (`0x30ea0`), `sci_settings_preset` (`0x30ed4`) |
| `0x41372` | `:STATus:PRESet` and its `ALARm` form | `status_preset_done` |
| `0x41378` | `:PTIMe:LEAPsecond:ACCumulated:CALCulate` | `leap_ack_request` (`0x47090`): `pll.leap_ack_requested`, stages 3 to 6 |

An action that refuses calls `status_report_from(8)` with the
source.  097-59551-02 gives the 58503A's forms of the holdover and
synchronization commands (pp. 5-27, 5-28).

`scpi_console_port` (`0x29b82`) returns the console port's object at
`0x29e18`; its word at `+4` points at its methods, 17 longs at
`0x29dd4`, which `scpi_interpret`, `scpi_task` and the status system
call by offset: `+0` `scpi_session_init`, `+4` `scpi_session_close`
(`0x29b8a`), `+8` `console_port_read`, `+0xc` `scpi_input_ended`,
`+0x10` `scpi_console_read`, `+0x14` `scpi_console_putc`, `+0x18` and
`+0x1c` `scpi_console_write` (`0x29d22`), `+0x20` to `+0x2c`
`scpi_console_return_zero` (`0x29b92`), then `status_byte_set_bits`,
`status_byte_clear_bits`, `status_byte_get` (`0x29d90`),
`status_sre_set` and `status_sre_get` (`0x29d88`).

| Table | Type | Extent |
| ----- | ---- | ------ |
| `sci_settings_defaults` (`0x30a2c`), `duartb_settings_defaults` (`0x30a34`) | the records | `memcpy` 6 and 9 bytes |
| `retained_block_defaults` (`0x3094c`) | 25 bytes | `system_init`'s `memcpy` over `0x101e70`, `0x19` bytes |
| `decimal_digit_pairs` (`0x25c82`) | `uint16_t[100]` | `"00"` to `"99"`, a word of two characters for each value below 100; `scpi_real_to_text` takes an exponent's hundreds from it unchecked, past its end from 10000 (`quirks.md`); instructions follow at `0x25d4a` |
| `si_prefixes` (`0x4cfc5`) | `uint8_t[8]`, characters | `format_si` takes exponents -12 to 11, `(e + 12) / 3` from 0 to 7; bytes, since the decompiler prints a `char` array in ROM as a literal ending at its first NUL, `"pnum"` |
| `low_bit_masks` (`0x314b2`) | `uint32_t[33]` | 0 to `0xffffffff`; `log_erase` begins at `0x31536` |
| `days_before_month`, `_leap` (`0x1186c`, `0x11884`) | `int16_t[12]` | `day_of_year` reads `0x1186a` and `0x11882` plus twice the month, 1 to 12 |
| `powers_of_ten_64` (`0x5fa46`) | `uint32_t[36]` | `double_to_digits` clamps the index to 0 to `0x11`; the bytes after are not powers of ten |
| `os_report_format` (`0x51382`), `os_report_newline` (`0x512e6`) | `char[3]` | `"%s"` and `"\r\n"` with their NULs |
| `leap_event_gps_template`, `_utc_template` (`0x10cb0`, `0x10cca`), `lifetime_event_template` (`0x30cec`) | `klok_entry` | each copied, 26 bytes, to the event its routine queues |
| `month_lengths` (`0x1189c`) | `uint8_t[12]` | `days_in_month` indexes it by the month less 1; code at `0x118a8` |
| `powers_of_ten_times_five`, `powers_of_ten_double` (`0x1234c`, `0x12614`) | `double[61]` | 5e-30 to 5e30 and 1e-30 to 1e30; their bisections' bound `0x1e8` |
| `powers_of_ten_float` (`0x129fc`) | `float[61]` | 1e-30 to 1e30; bound `0xf4`, code at `0x12af0`; `0x12a74` is entry 30 |
| `powers_of_ten_float_21` (`0x32700`) | `float[43]` | 1e-21 to 1e21; `float_table_index` bisects 0 to 41 and returns the one past |
| `scpi_powers_of_ten` (`0x256ae`), `scpi_powers_of_ten_64` (`0x25b36`) | `double[145]`, `double[9]` | 1e-80 to 1e64, which `scpi_scale_by_power_of_ten` reads 0 to 128 and `scpi_double_to_decimal` 16 to 144; 1e-256 to 1e256, by the exponent / 64 plus 4 |
| `scpi_normalize_exponents` (`0x25144`) | `uint16_t[32]` | `scpi_bcd_to_double` indexes it by `(high >> 16) & 0x3e`; its jump table follows at `0x25184` |
| `powers_of_ten_by_25_mantissas`, `_exponents` (`0x5f860`, `0x5f938`) | `uint32_t[54]`, `int16_t[27]` | `double_to_digits`: 10 to 25k, k -13 to 13, the decimal exponent's range over 25 |
| `powers_of_ten_1_to_24_mantissas`, `_exponents` (`0x5f96e`, `0x5fa2e`) | `uint32_t[48]`, `uint8_t[24]` | the same for 10 to n mod 25, 1 to 24; `powers_of_ten_64` follows |
| `forth_character_classes` (`0x18de2`) | `uint8_t[128]` | indexed by the character `& 0x7f` |
| `forth_base_letters` (`0x19086`) | `char[15]` | bases 2 to 16, `forth_build_prompt`'s bound `0xf` |
| `forth_do_tag` to `forth_while_tag` (`0x1942d` to `0x1956a`) | `char[N]` | the control words' tags, quoted names `forth_check_pairs` prints, each to its NUL |
| `forth_sine_table` (`0x19a2c`) | `int32_t[91]` | 10000 sin(n degrees), n 0 to 90; code at `0x19b98` |
| `fpga_readback_mask` (`0x21e3b`) | `uint8_t[3847]` | `fpga_verify_chip`'s steps: 13 bytes, then frames 2 to 285 of 14 and 13 |
| `scpi_parameter_kind_errors` (`0x279ca`) | `int16_t[6]` | by parameter kind; code at `0x279d6` |
| `scpi_multipliers` (`0x27b2e`) | `scpi_multiplier[13]` | `M`, `K`, `U`, `MA` to `EX`, to the zero name |
| `status_negative_conditions` (`0x28720`) | `status_condition[63]` | conditions -1 to -62 at -6 times it; code at `0x2889a` |
| `scpi_error_messages` (`0x28910`) | `scpi_error_message[101]` | `error_message_lookup`'s, to the code -1 |
| `status_report_messages` (`0x2bf30`) | `char *[23]` | `status_report`'s for codes 1 to 22, 0 "No error" |
| `sample_values_defaults` (`0x308b6`) | `uint8_t[148]` | `system_init`'s `memcpy` over `0x101dda`, `0x94` bytes |
| `day_names` (`0x4cf80`) | `char *[8]` | `format_duration`'s, `"---"` then Sun to Sat, by the day plus one, unchecked |
| `month_names` (`0x4cfce`) | `char *[13]` | `format_date`'s for months 1 to 12, 0 `"---"` |
| `gps_script_47` to `gps_script_59`, `gps_script_none` (`0x50cca` to `0x50fce`) | `gps_script_step *[N]` | `gps_script_lookup`'s scripts, each to its NULL (`oncore/z3805a-3543b.txt`); `command_monitor_queries` (`0x50e5e`) the command monitor's, `@@Bj`'s query alone |
| `psos_config_defaults` (`0x5122a`), `io_table_defaults` (`0x5171a`) | the RAM tables' types | `psos_config_init`'s copies, `0x62` and `0x90` bytes |
| `io_device_unused_stubs` (`0x517aa`) | `io_device_stubs` | a fifth device's six slots, `rts; nop; nop` each, after the `0x90` bytes copied; `last_device` is 3 |
| `oncore_id_Aa` to `oncore_query_unused` (`0x50986` to `0x50a46`) | `char[N]` | the IDs and query forms `oncore_messages` points at, each to its NUL |
| `gps_step_Ad_set` to `gps_step_status_monitor` (`0x50a46` to `0x50cc2`) | `gps_script_query_step`, `gps_script_step_1_argument` to `_3_arguments`, `gps_script_step` | the scripts' steps, packed end to end, each to the next |
| `powers_of_ten_times_five_float` (`0x12846`) | `float[61]` | 5e-30 to 5e30; `float_decimal_exponent_rounded`'s bound `0xf4`, code at `0x1293a` |
| `bcd_to_binary` (`0x25b7e`), `binary_to_bcd` (`0x25c1e`) | `uint8_t[160]`, `uint8_t[100]` | a BCD byte's value, by `scpi_bcd_to_double` unchecked, 0 for a nibble over 9; 0 to 99 as BCD, which nothing reads; `decimal_digit_pairs` follows |
| `diag_words` (`0x1c8ac`) | `diag_word_entry[86]` | `diag_words_define`'s, to the entry of zeros at `0x1d54a`; code at `0x1d570` |
| `forth_header_user` (`0x1ad0e`) | `pforth_word_header` | the kernel's latest word; "The console's dictionary" below |
| `fpga_bitstream` (`0x20f18`), `fpga_readback_mask_header` (`0x21e36`) | `uint8_t[3860]`, `uint8_t[5]` | `outputs.md`, "The FPGA bitstreams" |
| `rom_lane_sums_low`, `_high` (`0x3fffc`, `0x7fffc`) | `uint8_t[4]` | the boot check's (`restart.md`); `0x36be8` to `0x3fffb` is erased |
| `scpi_main_tree` (`0x53034`) | `scpi_child_list` | the main tree's root list, 49 nodes, typed by `scpi_main_tree_children` at `+6`, as every child list's are (docs/scpi/README.md, "As C"); `0x5d014` points at it |
| `pow_two_powers`, `pow_two_power_tails` (`0x6184c`, `0x618d4`) | `double[17]`, `double[9]` | 2 to -k/16, k 0 to 16, and the even entries' low parts; code at `0x6191c` |

The soft-float library's constants are labeled one by one:
`two_to_32` (`0x41300`); `log`'s `log_ln2_high` and `_low` and its
rational coefficients `log_a0` to `log_b2` (`0x60d48` to `0x60d80`);
`pow`'s `pow_error_result`, `pow_log_p1` to `_p4`, `pow_exp2_q1` to
`_q7` and `log2_e_minus_1` (`0x60d88`, `0x617e4` to `0x6183c`);
`sqrt`'s `sqrt_seed_a` and `_b` and `sqrt_half_high` and `_low`
(`0x61b94` to `0x61bac`).  Short strings are typed to their NULs, and
the setting and numeric descriptors the remaining setters pass are
`scpi_param_` labels.  `0x32e26` is code, `load_long`'s again, which the
position setters give `unit_step`: `load_long_unit_step`.

Left unnamed: `0x7a120` is `os_report_cpu`'s 500000 and `0x61c0f`
`status_snapshot_update`'s 06:28:15, constants the decompiler took for
addresses; the 36 `UNK_` addresses from `0x100b84` to `0x10aa6c` are
installer-overlay references Ghidra also made in plain RAM, whose
targets carry the overlay's names; `0x10253e`, `0x10253f` and
`0x102c60` are only cleared; `0x10ffd0` to `0x10fffe` (below) are
bounds and stack, not cells.  `0x1009ec`, the first byte
`primary_reset` and `primary_trap_12` zero, through `0x10ffff`, is a
bound too, labeled `reset_cleared_ram` so that the decompiled C
names it.  `0x103d74`, which the boot vector table's vector 67
(`0x10c`) holds, is `installer_duart_interrupt` in the installer's
overlay: Ghidra made the reference in plain RAM, where nothing is.
`psos_kernel_data` (`0x103948`, `psos_kernel`) is the kernel's data
area, `psos_config.data_area`; the code reaches it through the
configuration and A6, never by its address.

Outside RAM and ROM: `lamp_latch` (`0x300000`, a `lamp_latch_bit`),
`fpga_port` (`0x304000`, the four registers `fpga_write` writes),
`efc_strobe` (`0x306000`), the EEPROM records above, `nv_records` typed
`nv_record[2]`.  `crash 0` writes a long to `0x700000`, where no chip
select answers and Ghidra has no memory to label.

## What is left untyped

`third_party/firmware/analysis/IMAGE/untyped.tsv`, which
`tools/ghidra/SmartClockUntyped.java` writes (`rewrite.md`, "Decompiling
with Ghidra"), lists every run of ROM, and of the installer's overlay,
that is neither code nor typed data: its references, the items beside
it, and whether it is padding, erased, code-like, referenced or
unreferenced.  The first survey of the Z3805A 3543B found 426 runs,
about 110 KB, two thirds erased; the tables and routines it led to are
"ROM tables" above and the names file's section "The ROM tables and
routines the untyped-range survey found".  A referenced or code-like
run is the next to look at.

In the installer's overlay the survey found 17 code-like runs (1559
bytes), 9 referenced and 37 unreferenced.  Nearly all are the
primary's routines and tables copied, which the installer's own code
never reaches: the pSOS bindings it does not use, the mutex,
stack, `setjmp` and soft-float routines `sleep_seconds` pulls in, the
SCPI parsers, formatters and status routines the primary's tree needs,
`scpi_error_messages`, the double-to-digits tables.  Each is the
primary's byte for byte but for its absolute addresses, so it is named
for its twin, `installer_` and the twin's name, in the names file's
section "installer code the untyped survey found"; its twin, where
Ghidra had none, is named in the section after.  Its own are
`installer_scpi_console_putc`, without the echo buffer,
`installer_console_port_read`, its revision `"Peru"` and an
unreferenced copyright notice.  The runs left are the rts after an
endless loop (`installer::0x100da2`, `0x104086`), the entry at
`installer::0x108938` that swaps `float_compare`'s operands, and a few
unreferenced bytes (`installer::0x10077a`, `0x104b86`), as in the
primary.  The overlay's first long, the reset stack pointer
`0x10fffe`, `SmartClockInstaller.java` types as a pointer, as
`SmartClockSetup.java` types the primary's.  The primary's twins of
the installer's text are labeled too: `revision_text` (`0x12eee`,
`"3543B"`), `copyright_text` (`0x12ef4`), `spoo_name` (`0x20ef8`) and
`dev_tab_header` (`0x516de`); and `installer_cpu_register_test`
(`installer::0x102ff2`) is a bare `rts` where the primary has
`cpu_register_test` (`0x1749e`), next after `psos_io_control` in
both.

## The preserved region

`preserved_region` (`0x100000`, `preserved_region_fields`, `0x94e`
bytes) is the RAM a warm restart restores (`restart.md`): a checksum
word, the word `restore`, a copy of `gps` at `+4`, of `pll` at
`+0x55e` and of the `0x19` bytes from `0x101e70` at `+0x934`.  Each
`pllp_task` (`0x47528`) pass copies the three in, sets `restore` to
`PRESERVED_REGION_RESTORE` (1)
and stores `record_checksum` (`0x3082e`) of the `0x94e` bytes.
`system_init` (`0x12bb4`) copies them back when the checksum matches,
RSR's EXT and POW bits (`0xc0`) are clear and `restore` is
`PRESERVED_REGION_RESTORE`; `nv_clear_and_reset` (`0x45c92`) sets
`restore` to `PRESERVED_REGION_DISCARD` (0) and re-sums before
`trap #12`.  `crash_message` (`0x10094e`) follows it, outside the sum.
The Z3815A 4010's is `0xc04` bytes, its `gps` at `+4`, its `pll` at
`+0x67c`, the ADC monitors at `+0xa6a` and
`retained_block`'s `0x19` bytes at `+0xbea` (`system_init`, `0x22e06`
to `0x22e48`).

The `0x19` bytes from `0x101e70` are a block the code copies whole,
its length the difference of two addresses (`0x12bc4`, `0x47ab0`),
with defaults from ROM `0x3094c`; their users address each cell
alone, so each has its own label:

| Address | Name | What the code does with it |
| ------- | ---- | -------------------------- |
| `0x101e72` | `led_alarm` | `status_summary_update` sets it while `status_summary` is not 0; `leds_update` (`0x464de`) lights bit 2 from it; `:LED:ALARm?` |
| `0x101e74`, `0x101e75` | `led_active`, `led_enabled` | `:LED:ACTive`'s and `:LED:ENABled`'s values (descriptors `0x33cc6`, `0x33d20`); bits 1 and 0 |
| `0x101e76` | `holdover_recovery_auto` | `:ROSCillator:HOLDover:RECovery:AUTO`'s (`0x33d3e`); clear, `enter_holdover` sets `pll.manual`; `pll_init` sets it |
| `0x101e77` | `survey_position_valid` | set in `gps_init_sequence`'s state `0xe` once `gps.average_count` is not 0; `:GPS:POSition?` fails without it while `nv_settings.douglas_state` is 0 |
| `0x101e78` | `survey_position` | `gps.average_latitude`, `_longitude` and `_height_msl` as integers, from the same state, which saves them as `nv_settings.position`; the query returns them |
| `0x101e84` | `max_loop_time` | ("The loop's state", above) |
| `0x101e88` | `holdover_duration_exceeded` | set by `holdover` and `holdover_recovery` once `pll.holdover_duration` passes `nv_settings.holdover_status_threshold`, with happening `'.'`; `status_summary` bit `0x20`; `:ROSCillator:HOLDover:DURation:STATus:THReshold:EXCeeded?` |

`retained_block` (`0x101e70`) labels the block, typed `uint8_t[2]`
only, as `sample_values` is, since its other cells have their own
labels.  `0x101e70`, `0x101e71` and `0x101e73` are only copied.  Two
setting descriptors no handler refers to lie between
`scpi_param_LED_ACTive` and `scpi_param_LED_ENABled`, as the
`:LED:ALARm` handlers lie between theirs: `scpi_param_LED_ALARm`
(`0x33ce4`), value `led_alarm`, whose command is a query only, and
`scpi_param_LED_ALARm_USER` (`0x33d02`), value `led_alarm_user`
(`0x101e73`), the switch `:LED:ALARm:USER` "Provides a way to directly
set Alarm" with (097-z3801-01, p. 4-5); in this image its setter and
query (`0x2d996`, `0x2d99a`) are the stub `moveq #$e0,d0; rts`
(`outputs.md`), so nothing sets or reads the cell.

## The clock record

`clock` (`0x1009b8`, `clock_record`, `0x33` bytes) is the record the
`clock_record_` routines are given in A6, or reach through A4
(`get_date_time`, `0x136fe`): a checksum word, `uptime` at `+2`, the
date and time `get_date_time` returns at `+6` and `+0xa`, their month
table at `+0xe`, `gps_time` and `gps_date` at `+0x1a` and `+0x1e` with
theirs at `+0x22`, `minute_length` at `+0x2e`, `set` at `+0x2f` (the clock set since power-up: `set_timedate` sets it, `clock_init` clears it),
and `gps_utc_offset` and its flag at `+0x30` and `+0x32`.
`clock_record_checksum` (`0x134a8`) sums `+2` to `+0x32`.
`clock_init` (`0x13908`), given a nonzero argument or finding the
checksum bad, stores both month tables as 31, 0, 31, 30, 31,
30, 31, 31, 30, 31, 30, 31, `clock_set_leap_year` (`0x138e4`) setting
February, and `minute_length` 60.  `clock_record_advance` (`0x13502`)
ends the minute at `minute_length`, and `clock_record_advance_utc`
(`0x135f0`) too; `clock_record_derive` (`0x13882`) stores `utc_to_local`
of `gps_time` and `gps_date` at `+6` and `+0xa`.

The clock events `leap_minute_59_arm` (`0x13666`) and
`leap_minute_61_arm` (`0x1366c`), which `leap_event_schedule_gps`
queues, make the minute 59 or 61 seconds
and set `leap_minute_pending` (`0x100bc8`); at that minute's end
`clock_record_advance` clears it, sets `clock_change_applied`, calls
`leap_settings_clear`, takes 1 from `gps_utc_offset` after
59 or adds 1 after 61, and the minute is 60 seconds again.
`offset_step_down_arm` (`0x136a2`) and `offset_step_up_arm`
(`0x136bc`), which `leap_event_schedule_utc` queues for a 59- or
61-second minute, set `offset_step` (`0x100bce`, a word) to -1 or 1 and
`offset_step_pending` (`0x100bc9`); when `clock.time` reaches
`offset_step_time` (`0x100bca`), which `leap_event_schedule_utc`
(`0x10656`) sets to 24:00:00 of the leap date moved by the offset as it
will be, `clock_record_advance` clears the flag, sets
`clock_change_applied`, calls `leap_settings_clear` (`0x135de`, as at
`0x13532` at the minute's end) and adds the step to `gps_utc_offset`.
`clock_init` clears the four.

So the clock itself takes a pending leap second out of the NV settings
as it applies it: `leap_settings_clear` clears `nv_settings.leap_pending`
(`0x101ece`), and `pllp_task` (`0x47528`), finding
`clock_change_applied`, saves the settings (`nv_save`).
`:PTIMe:LEAPsecond:STATe?` (`0x2deb8`; 097-59551-02, p. 5-63) gives
that byte, so it reads 0 at once.  The status screen's "leap second
pending" (097-z3801-01, p. 3-21) is not from it: `status_snapshot`
copies `gps.leap_second_pending` (`0x100fa4`) at `0x4a7c2`, the byte of
the last `@@Bj` answer, which stays until another comes or `gps_init`
clears `gps`.  `gps_leap_sequence` (`0x46d98`), once it has asked,
asks again only when `leap_recheck_requested` is set or its word
`leap_check_timer`, which it counts up each pass of `pllp_task`'s
loop, wraps; the command monitor's query and the console's
`gps_query_all` ask `@@Bj` too.  So
the screen can go on announcing a leap second the query no longer
reports.  The Z3801A 3543 does the same (`leap_settings_clear`,
from the same two calls; `nv_settings.leap_pending`
`0x101ecc`; the query `0x2cdbe`; `gps.leap_second_pending` `0x100fa2`,
copied at `0x4a780`).  The 58503A 3704 and the Z3815A 4010 do not:
their `clock_record_advance` clears the settings the same way
(`0x13840` and `0x138ec`; `0x23838` and `0x238e4`), but their
`status_snapshot` takes the screen's value from
`nv_settings.leap_minute_length` (`0x4adf4`; `0x55f02`), which
`leap_settings_clear` sets back to 60, so the screen and the query
change together.

<!-- address_tables.py leap_settings_clear -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `leap_settings_clear` | `0x46572` | `0x4b616` | `0x463b2` | `0x46ee8` | `0x4637a` | `0x4fcb0` | `0x49db4` | `0x4b8e0` |
<!-- end address_tables.py -->

`pps_message` (`0x100bac`, `pps_exchange_message`, `0x18` bytes) is what
`pps_interrupt` (`0x12db6`) sends `pps_exchange` each 1PPS, the GPS
time and date at `+8` and `+0xc`; `pps_wait_time` (`0x12e9e`) receives
into it and returns those two, and `pps_init` (`0x12e24`) clears its
`0x18` bytes with `mutex_clear`.  `es_compare_wraps` (`0x100bd0`) and
`timecode_compare_wraps` (`0x100bd2`) are the high words of
`es_schedule`'s (`0x1406a`) and `timecode_schedule`'s (`0x13fa6`)
delays: the output compare 4 or 3 matches `primary_user_87` or `_86`
lets pass, counting down, before it sends `es_message` or
`tcode_message`.

## The fatal messages

`float_exception_message` (`0x100bd4`) and `program_end_message`
(`0x100bf4`) are length-prefixed, a count byte and the text, for
`fatal_error_with_code` (`0x1eefc`).  `float_exception_report`
(`0x1412e`) writes a name of at most 22 characters and at most 8 of a
routine name from `0x100bd5`, so the 32 bytes to `0x100bf3`.
`program_end_report` (`0x149bc`) writes "Prog end, returned ", a sign
and the value from `0x100bf5`, its digits built backward from the
`0xff` it stores at `0x100c21`, the 46 bytes' last; `selftest`
(`0x100c24`) follows.

## The console's dictionary

`pforth_dictionary_init` (`0x1ad28`) gets the dictionary's segment with
`trap #3` service 8 and stores it in `pforth_dictionary_next`
(`0x1009f2`) and `pforth_dictionary_start` (`0x1009f6`), the segment
plus its size in `pforth_dictionary_end` (`0x1009fa`), which nothing
reads, and 0x1ad0e in `pforth_latest_word` (`0x1009ee`); on an error
it zeroes the first three.  `pforth_define_word` (`0x1ad8a`) builds a
word at `pforth_dictionary_next` and stores its end there, and
`pforth_link_word` (`0x1ae36`) stores `pforth_latest_word` in the new
word and the word in `pforth_latest_word`.  `console_task_create`
(`0x1ae5c`) passes `pforth_dictionary_start` to service 10, and the
code it starts the task at, `console_task` (`0x1aedc`), loads A4, the
dictionary pointer, from `pforth_dictionary_next`.  It first gives
the task `console_exception_hook` (`0x18e62`) through
`exception_hook_set_task` (`0x118c2`), which would print
`exception_name`'s string and enter `forth_abort`; but
`exception_hook_get` reads a task's hook only while the byte at
`0x1037d4` is set, and only `0x118b6`, which nothing refers to, sets
it.  `0x118d8`, which sets the global hook, and `0x118f4`, which
clears the task's, are not referred to either.

A word's header (`pforth_word_header`, 12 bytes and the name) is a
link to the word before, its code, a word `forth_interpret` reads as
the bytes to copy for an inline word, a word of flags
(`pforth_word_flag`: compile only, hidden, immediate, inline), and the
name with its NUL, padded to even with `0xff`.  The kernel's 154 are
in ROM, one run from `0x1a296` to `0x1ad20`, between the kernel's code
and `forth_user` (`0x1ad20`), which pushes the latest,
`forth_header_user` (`0x1ad0e`); the run's first, `0x1a296`, has a
null link.  `SmartClockSetup.java` walks the links from
`forth_header_user` after the names and types each header and its name,
labeling it `forth_header_WORD`, the word spelled as the `pforth=`
names spell it (`forth_header_over` at `0x1a296`), and its name
`forth_header_WORD_name`; it refuses a header
that overlaps a function.  Each header's code is the routine the
word list (`docs/firmware/pforth/z3805a-3543b.txt`) gives its word.  The diagnostic words are a table instead, `diag_words`
(`0x1c8ac`, `diag_word_entry`, `0x26` bytes): the code, a 26-byte
name and the argument and result counts that `diag_words_define`
(`0x1c18e`) passes `pforth_define_word`, which builds each a header in
RAM.

## The GPS task's link

`gps_task_state` (`0x10139c`, `gps_process_state`) is `gpsm_task`'s
(`0x4bf4a`) state, which `gps_print_process_monitor` (`0x4ca6c`)
prints as "Task Idle" (0), "Send Command" (1) or "Wait for Response"
(2): idle, it takes a request from `gps_requests`; sending, it builds
the script's next step into `gps_command_message` (80
bytes, to `gps_last_program_message`) with `gps_request_build` and
sends it with `drta_send_message`; waiting, it matches the response or
retries.  `gps_link_reset` (`0x4bf3a`) clears it.  `gps_receive`
(`0x4b846`) frames a response: `gps_response_lookup` (`0x4b7ac`) gives
its index among the 49 IDs at `0x4fece`, `gps_response_index`
(`0x101396`), and its length, `gps_response_length` (`0x101398`), and
`gps_response_remaining` (`0x10139a`) counts the length less 6 down to
the checksum byte.

`gps_commands_blocked`, set by `disable_gps_cmds`
(`diag_disable_gps_cmds`, `0x1b74e`), makes `gpsm_task` answer a class
0 or 1 request with code 0 instead of running it, and the GPS Process
Monitor print "GPS receiver commands are blocked".
`status_screen_print_interval` is `pstat`'s argument made
negative (`diag_pstat`, `0x1b766`): while it is not 0 `gpsm_task`
takes `status_screen_snapshot` and prints it, at once while it is
negative, which it then makes positive, and then each time that many
seconds have passed.  `gps_init` (`0x4bef6`) clears both.
The 58503A 3704's `diag_disable_gps_cmds` and `diag_pstat` are at
`0x1b76e` and `0x1b786`, the Z3801A 3543's at `0x1b456` and `0x1b46e`.

`gps_request_post` (`0x4bd2c`) sets `command_monitor_result`
(`0x101428`) to `GPS_RESULT_PENDING` (9) for a request from
`GPS_SENDER_COMMAND_MONITOR` (3), and `status_monitor_result`
(`0x101429`) for any other, `GPS_SENDER_STATUS_MONITOR`'s (4);
`gps_count_response` (`0x4b9e6`) stores the request's result code
there in place of sending it to `plla`.  `command_monitor`
(`0x4b46e`) waits on each while it is `GPS_RESULT_PENDING`.
`status_without_traim_count` (`0x10142a`) is its count of `@@Ba` with a
new time since the last `@@Bn`, while `gps.raim.rate` is set; at 7 the
status monitor requests the messages again.

The Z3815A 4010's `gps_command_message` is 89 bytes, after
`gps_counts`, which `gps_request_build` builds into.  Its
`gps_periodic` (`0x1015a6`, `gps_periodic_state`, 8 bytes, to
`status_screen_print_interval`) is its own: `gps_periodic_send`
(`0x57cd8`), which tps's commit calls (`0x5d118`), sends one sentence a
call, by its stage (`+0x00`, `gps_periodic_stage`): the query of the
setting in `query_code` (`+0x02`), which `gpsm_task` stores when it
sends a setting whose descriptor has a query (`0x58220`) and which
the send clears to `GPS_REQUEST_NONE`, counting the query in `queries`
(`+0x04`), up to four in a row; else `gps_periodic_gsv` (`0x594a6`,
`$PFEC,GPint,GSV00`); and `gps_periodic_anc` (`0x594c0`,
`$PFEC,GPint,anc00`) once `sends` (`+0x06`) reaches 59, which then
counts again from 0.  Each sentence is a `gps_fixed_sentence`, its text
and length.  `gps_init` sets it up: stage 0, no query
(`0x57c2c` to `0x57c38`).

<!-- address_tables.py gps_command_message gps_commands_blocked status_screen_print_interval -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `gps_command_message` | `0x10155c` | `0x10196b` | `0x1011c4` | `0x101acf` | `0x1011c6` | `0x101658` | `0x101647` | `0x101592` |
| `gps_commands_blocked` | `0x1013f8` | `0x1017fe` | `0x1011c2` | `0x101a12` | `0x1011c4` | `0x1015a4` | `0x1014da` | `0x101426` |
| `status_screen_print_interval` | `0x1013f9` | `0x1017ff` | `0x1011c3` | `0x101a1c` | `0x1011c5` | `0x1015ae` | `0x1014db` | `0x101427` |
<!-- end address_tables.py -->

## The status snapshots

`status_snapshot` (`0x4a636`) fills a `status_snapshot_record`, `0x12e`
bytes, under a raised interrupt mask, and `status_screen` (`0x4a8ea`)
prints one.  It takes the loop's stage and suffix indexes, the TFOM,
FFOM, the time-interval reading and mean, the holdover state and
limits, the `:KENneth` values, the satellite sets and lists
(`satellite_sets_build`, `satellite_status_list`), the GPS flags, the
date and time, the time zone, the cable delay, mask angle, the
position with its source ("INIT ", "AVG " or empty) and the survey's
count and duration, and `status_hardware_condition`.  The date and time
at `+0xf8` and `+0xfc` are `gps.status`'s made local while
`get_date_time` reports a time, else the clock's, with `+0x108` set.
`status_screen` marks with `>>` the line of `status_screen_mode_lines`
(`0x4d032`) whose mode its switch at `0x4a9d0` takes from the
snapshot's second byte: five 6-byte `status_screen_mode_line`s, a mode
and its text, "Locked to " for 3, "Recovery" 2, "Holdover" 1 and
"Power-up" 0, and mode 4 with no text, which ends the table.
There are three, end to end but for two cells:

<!-- address_tables.py status_screen_snapshot status_snapshot_latest status_snapshot_flagged -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 | Taken by |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- | -------- |
| `status_screen_snapshot` | `0x1016ae` | -- | `0x10142a` | `0x101c3c` | `0x10142c` | -- | `0x101798` | -- | `gpsm_task`'s `pstat` print, `status_screen_print` (`:SYSTem:PRINt?`) and `gps_console_request` (`0x4c572`) |
| `status_snapshot_latest` | `0x10181e` | -- | `0x10155e` | -- | `0x101560` | `0x101ab8` | -- | `0x1019c8` | `status_snapshot_update` (`0x4c870`), at each `@@Ea` but those below |
| `status_snapshot_flagged` | `0x101988` | -- | `0x10168c` | -- | `0x10168e` | `0x101c2e` | -- | `0x101b38` | the same, at an `@@Ea` of 03:14:07 or 06:28:15, copying the command log beside it |
<!-- end address_tables.py -->

`status_snapshot_last_time` (`0x10155c`) is the `@@Ea` time
`status_snapshot_update` was last given; one of those two times twice in
a row sets `status_snapshots_frozen` (`0x10155a`), after which it takes
no more, and `gps_print_1pps` (`0x4c9e2`) prints the last two and the
log's copy instead of "(no GPS receiver errors were logged)".
`gpsm_task` clears both.

The Z3815A 4010's record is `0x176` bytes and its own: the 58503A's
fields reordered, the TI reading at `+0x0c`, the satellite sets at
`+0x36` and lists at `+0x60` and `+0xe0`, the references' at `+0x124`,
the date and time at `+0x138` with the time zone after them, and six of
this image's, the two bytes the screen's card heading reads first,
`gps.engine` and the byte after it at `+0x134`, the height's type at
`+0x164`, and two alarm words and a flag after the hardware condition
(`+0x170` to `+0x174`).  It keeps four: `status_screen_snapshots`
(`0x1017c6`), the screen's two, which `status_screen_print`
picks by its first argument, `status_snapshot_latest` and
`status_snapshot_flagged`
([`records/firmware-z3815a-4010-waves.md`](../records/firmware-z3815a-4010-waves.md);
its `check-layout.c`).
`gpsx_send` (`0x46636`) copies its four arguments to `gpsx_arguments`
(`0x1025ac`) and points its message at them.  It copies all four
whatever the request, so `gps_init_sequence` (`0x46838`) keeps them as
one array on its stack, typed by a `local` row, which a request of one
long fills only the first of.  Five longs `pllp_task`
clears at its start are only counted: `gpsx_sent_count` (`0x102598`),
`gpsx_send`'s messages; `plla_received_count` (`0x10259c`), the
messages it takes from `plla`; `plla_failed_count` (`0x1025a8`), those
with a nonzero code; `plla_unknown_count` (`0x1025a0`), those neither
an acknowledgment (kind 1) nor a completion (kind 2); and
`plla_unexpected_count` (`0x1025a4`), acknowledgments with none awaited
and the completions `pll_scpi_complete` (`0x433b6`) and
`gps_diag_complete` (`0x433fc`) find no reply pending for, which they
count through the pointer they are given.

`douglas_log_event` (`0x102040`) is what a `:DOUGlas:STATe` request
logs: `pll_scpi_command` clears it, `pll_scpi_needs_loop` (`0x42d78`)
and `pll_scpi_send_to_loop` (`0x42dc4`) set 4 when the request sets the
state from 0 and 3 when it clears it, and `finish_scpi_cmd` then calls
`log_event` with it, 3 "Survey mode started" or 4 "Position hold mode
started", and `status_happening` with `0x1d` or `0x1c`.
`first_satellite_logged` (`0x102160`) is set by `powerup` (`0x45e8e`)
on the first satellite in use, with happening `0x22` and
`log_first_satellite`, and cleared when it starts afresh.

`interval_wait_reading` (`0x4513c`) and `interval_next_reading`
(`0x44fbc`) read the counter only while both 1PPS signals are good.
With one dead, they set `interval_tick_wait` (`0x10207a`) and wait up
to `0x2800` ticks for event `0x200`, which the periodic interrupt
(below, "The tasks' cells") signals `0x199` ticks after the last
`pps_interrupt`; the reading is then invalid.  `interval_next_reading`
and `interval_rearm` (`0x450c4`) set `interval_armed_without_pps`
(`0x10207b`) when they arm a reading with a 1PPS dead, and the two
reading routines then raise no happening `'H'` for its being invalid.

<!-- address_tables.py status_screen_print -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `status_screen_print` | `0x4b6ec` | `0x51a4c` | `0x4af94` | `0x4c9aa` | `0x4afd6` | `0x56b0c` | `0x4f710` | `0x5173a` |
<!-- end address_tables.py -->

## The kernel's configuration

`psos_config` (`0x10264c`, `psos_configuration`, `0x62` bytes) is the
kernel's configuration table and `io_table` (`0x1025bc`,
`io_device_jumps[4]`, `0x90` bytes) its I/O table, both copied from ROM
(`0x5122a`, `0x5171a`) by `psos_config_init` (`0x51038`).  The kernel
reaches the table through the pointer at `0x51226`, which the long at
`0x14ac2` holds, and loads A6 from its first long, the data area
(`psos.md`, "Inside the kernel"):

| Field | Value | Used by |
| ----- | ----- | ------- |
| `data_area` (`+0`), `data_end` (`+4`) | `0x103948`, `0x10fffe` | `kernel_init` (`0x15cd8`) carves the supervisor stack, from `+200`, and the records from the area, fails unless they fit below `data_end`, and gives region 1 the rest; `task_id_valid` (`0x16a20`) and `exchange_id_valid` (`0x169fa`) take an id only between the two |
| `region_1_minimum` (`+8`), `region_2_start` to `region_2_minimum` (`+0xc` to `+0x14`) | `0x100`; 0, 0, `0x100` | `kernel_init`, at least 18, and `os_report_regions` (`0x16828`); region 2, under 72 bytes, is left empty |
| `task_records`, `exchange_records`, `message_buffers` (`+0x18` to `+0x1c`, words) | 16, 16, 28 | `kernel_init` makes one task record more than `task_records`, `0xb2` bytes each, and `0x22`-byte exchanges and `0x18`-byte buffers; `os_report_exchange_summary` (`0x166b0`) prints the buffers |
| `last_device` (`+0x22`), `io_table` (`+0x24`) | 3, `0x1025bc` | `kernel_init` calls each device's function 0; `kernel_dispatch_io` (`0x14c0a`) refuses a device above `last_device` and jumps to `io_table` plus `(device * 6 + function) * 6` |
| `supervisor_stack_size` (`+0x28`) | `0x1000` | `kernel_init`, `task_stack_report` |
| `root_entry`, `root_stack_sizes`, `root_priority` (`+0x2c` to `+0x34`) | `root_task`, `0x280` and `0x180`, 1 | `kernel_init` creates ROOT with them, through `kernel_create` (`0x14dac`), whose D2 is the priority and D3 the two sizes, and starts it; IDLE it creates with priority 1 |
| `start_hook` (`+0x36`) | `stack_fill` (`0x13258`) | `kernel_start` (`0x14ea0`) calls it with the task's record in A0 |
| `delete_hook` (`+0x3a`) | 0 | `kernel_delete` (`0x14ef8`) |
| `debug_hooks` (`+0x42`) | `0x16f0e` | a cell holding a hook table's address, its own; `psos_debug_output` (`0x16e5a`) puts the table in the data area at `+0x30`, or 0, and `kernel_dispatch_service` and `kernel_dispatch_io` call its `+4` while it is set; the table's routines count into the running task's record |
| `task_hooks` (`+0x46`) | 0 | `kernel_init` would call its table's `+4`, `kernel_delete` its `+8` |

`field_1e` and `field_3e` `kernel_init` copies into the data area, at
`+0x86` and `+0xb4`.  `io_table`'s four devices are DUART channel B
(`duart_init`, `drtb_lock`, `drtb_unlock`, `drtb_read`, `drtb_write`,
`duartb_reconfigure`), the QSPI (`qspi_init` to `qspi_control`), the
console's string device (`string_device_init` to
`string_device_control`, writing through `drtb_write`) and the SCI
(`sci_init` to `sci_reconfigure`), each six `jmp.l` instructions,
functions 0 to 5 as the console's `dev_init` to `dev_ctrl` make them.
`psos_debug_enabled` (`0x1037de`) is `psos_debug_output`'s argument,
which `system_init` (`0x12bb4`) loads from `nv_settings.debug_output`
and `root_task` hands it.

`task_table_build` (`0x16540`) fills `task_table` (`0x1026b6`,
`task_table_entry[17]`) for the reports: the running task first, then
the kernel's list, each with a state, 0 when the record's `+0x13` is
clear, 1 when its `+0x12` is set or `+0x13` has bit 3, as
`timer_ticks_until` (`0x164f2`) counts, and 2 otherwise, by which
`os_report_processes` (`0x1675a`) groups them; it sums the tasks' tick
counts, `+0xae`, into `task_ticks_total` (`0x102720`), by which
`os_report_process` (`0x162d4`) makes each task's percentage and which
`os_report_process_summary` prints as "Total time".  `task_name`
(`0x160a0`) and `object_name` (`0x160de`) copy a four-character name
into `task_name_text` (`0x1026ae`) and `object_name_text` (`0x1026b2`)
and return it, each NUL landing on the next one's first byte, the
second's on `task_table[0].state`, which is 0 anyway.  `diag_leapsec`
(`0x1c108`) stores its arguments at `0x102724` and `0x102726`, which
nothing reads.

## The SCPI task's response areas

From `0x10272a`, end to end, the SCPI task keeps a record for each
source `scpi_input_source` gives, two of each, as `robin_blocks` and
`robin_arrays` (`0x102a26`, `0x102a36`) hold two: `scpi_response_texts`,
0x11a bytes of text a query writes and answers the address of;
`scpi_response_lists` (`0x10295e`), 32 shorts, the satellite lists and
`:ROBin:POINts?`' counts; `robin_overflows` (`0x1029de`), three doubles;
and `scpi_staged` (`0x102a0e`), the three longs a setter of several
values sends `pllc` the address of.  `robin_points` (`0x102d76`), 80
shorts each, holds `:ROBin?` and `:ROBin:TSTamp?`'s points.

## The SCPI session

`console_port_read` (`0x29bce`) gives the SCPI parser its input: once
`scpi_input_next` (`0x102c4e`) passes `scpi_input_end` (`0x102c52`) it
writes `scpi_prompt_text` (`0x102c56`, `scpi_prompt`'s "scpi > " or
"E%+04d> ") while `scpi_prompt_enabled` (`0x102c63`,
`:SYSTem:COMMunicate:SER1:PROMpt`, which `scpi_task` sets) is set, and
reads a line of up to 255 characters into `scpi_input_line`
(`0x102b4e`).  It returns a character at a time, `0x101` for the end
or for a read error, which it reports by the error's bits, `0xc0`,
`0x10`, `0x20` and 1, as `status_report` `0x15`, `0x16`, `0x14` and
`0x13`, and keeps it in `scpi_last_input` (`0x102b46`);
`scpi_input_ended` (`0x29cc6`) sets `scpi_input_repeat` (`0x102b4a`),
and the next call returns it again.  `scpi_session_init` (`0x29b42`)
clears them.  `scpi_console_putc` (`0x29cd0`) keeps each response
character it writes in `scpi_echo_text`, counting in
`scpi_echo_length`, which `scpi_format_response`
(`0x29690`) clears for the console port; `:DIAGnostic:QUERy:RESPonse?`
(`0x2b91a`) copies them into `scpi_echo_response` (`0x102c64`),
NUL-terminated, and returns it.  For another port it copies with A2
to A4 as it found them, and `scpi_format_response` clears `0x102c60`,
which nothing else uses.

The status byte is `status_byte` (`0x102b4c`) and the service request
enable `service_request_enable` (`0x102b4d`): `status_byte_set_bits`
and `_clear_bits` (`0x29d50`, `0x29d62`) and `status_sre_set`
(`0x29d76`) change them and call `status_update_rqs` (`0x29d98`), which
sets RQS, `0x40`, and `status_request_service` while a bit other than
it is in both.  Before `status_ready`, `status_report` (`0x2be9c`) and
`status_happening` (`0x2f53c`) pass `early_status_reports` and
`early_status_happenings` (`0x102ebc`, `0x102ec4`,
`early_status_events`) to `status_event_hook` (`0x2f53a`), which does
nothing; `happening_flush` (`0x2f6dc`) would replay one as a ring of
five, `next` its oldest once `count` passes 5, and
`happening_buffers_clear` (`0x2f668`) clears both.

`scpi_set_SAMPle_IMULtiple` (`0x2e56c`) copies its four values to
`scpi_values_SAMPle_IMULtiple` (`0x102d64`) and passes their address
to `pllc_request_d`.  `robin_parse` (`0x2eba8`) stores the matched
keyword's code, `+0x10` of its entry, in `robin_keyword_code`
(`0x102d74`), which nothing reads.

The Z3815A 4010 keeps two sessions, each its own task's: the SCPI
port's, DUART channel B, device 3, and the SCI's, device 0, the
console (`../records/firmware-z3815a-4010-waves.md`, "The function
check").  Each session's cells are one
layout: its echo text (256 bytes), its four `port_error_report`
entries, the prompt setting, the last input at `+0x12`, the repeat, the
status byte and its enable at `+0x18`, the line at `+0x1a`, its next
and end pointers and the prompt text; the SCPI port's from
`scpi_echo_text` (its `port_error_reports` at `0x103360`), the
SCI's from `sci_scpi_echo_text` (`0x10348c`, `sci_scpi_error_reports`
`0x10358c`), each named a cell at a time as the shared C names the
first's.  The two echo counts follow, `scpi_echo_length`
and `sci_scpi_echo_length`, which `scpi_format_response` indexes by the
request source, 0 and 1 (`0x3bbc4`).  The SCI's error entries are its
SCSR's FE, OR, PF and IDLE bits.

<!-- address_tables.py scpi_echo_text scpi_echo_length -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `scpi_echo_text` | `0x102d48` | `0x1037ec` | `0x102a19` | `0x103850` | `0x102a47` | `0x103260` | `0x1030f8` | `0x102fa0` |
| `scpi_echo_length` | `0x102f74` | -- | `0x102a18` | `0x103a7c` | `0x102a46` | `0x1036b8` | `0x103325` | `0x1031cd` |
<!-- end address_tables.py -->

## The tasks' cells

The periodic interrupt, `primary_user_66` (`0x11f82`), at 1024 ticks a
second (`restart.md`), counts down `hmon_tick_countdown` (`0x1037d6`),
signaling `hmon` event 1 and reloading 10 when it reaches 0.  It counts
`ticks_since_internal_pps` (`0x1037da`), which the internal 1PPS's
interrupt, `primary_user_81` (`0x12e04`), clears, and at 1024 calls
`pps_interrupt` (`0x12db6`) itself while `internal_pps_dead`; and it
counts `ticks_since_pps` (`0x1037d8`), which `pps_interrupt` clears,
and at `0x199` signals `pllp` event `0x200` while
`interval_tick_wait`.

`root_task` (`0x1304a`) ends in a loop that counts `idle_loops`
(`0x10382c`); each 1PPS `klok_task` (`0x10b1e`) takes and clears the
count with `klok_take_pending` (`0x1303c`) into
`idle_loops_last_second` (`0x1037cc`), which `idle_count` (`0x10538`)
returns.  `kernel_running` (`0x1037dc`), cleared by `system_init` and
set by `root_task`, gates the kernel calls of `fatal_error`
(`0x1f176`), the exception reports, `eeprom_lock`, `eeprom_unlock` and
`nv_save`.  `warm_start` (`0x1037df`) is `system_init`'s warm start
(`restart.md`): set, it calls `log_reset_cause`, clear,
`exception_record_clear`.

`exception_hook_get` (`0x118fe`) returns the running task's exception
hook, at `+0x82` of its record, while `exception_hook_per_task`
(`0x1037d4`) is set, which `0x118b6` sets to `0xff`, and otherwise, or
when the task has none, `exception_hook` (`0x1037d0`), which `0x118d8`
sets; `exception_hook_reset` (`0x118a8`) clears both.  `task_console`
(`0x1037e8`) is the console's p4th task, which `console_init`
(`0x12faa`) stores from `console_task_create`; `duartb_isr` and the
SCI's interrupt signal the reader `0x800` for a `^C` only when the
reader is it, and `scpi_task_start` (`0x12f30`) clears it.

`spoo_run` (`0x20d66`) calls its function itself until
`spoo_task_create` sets `spoo_started` (`0x1032fc`), and then sends it
and three arguments to `spoo_exchange` as a `spoo_request`, which
`spoo_task` (`0x20e4e`) receives into `spoo_message` (`0x103702`) and
calls; `request_x`'s error is kept in `spoo_receive_error`
(`0x10371a`), and a timeout, `0x81` after `0x400` ticks, makes it run
`deferred_flush` instead.
