# Structures

The firmware's data structures and named globals, as the code that uses
them shows them, in the Z3805A 3543B image.
`third_party/firmware/rewritten/z3805a-3543b/types/smartclock.h` declares the structures
for Ghidra, a field named only where this note gives the code that shows
what it is; `third_party/firmware/analysis/z3805a-3543b/names.tsv` names and
types their instances and the globals.  The header uses `<stdint.h>`'s
types.

Routines and labels go by the names each image's `names.tsv` gives
them, and each section's table gives every image's address for the
names it uses (`make check-address-tables`).  Other addresses -- an
instruction, a string, a constant, a cell without a name -- are the
Z3805A 3543B's unless an image is named.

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

Where the EEPROM's records and the flash's sums lie, and how each is
checked: [`storage.md`](storage.md).

## The tasks and exchanges

The root task, `root_task`, stores its own id (`psos_my_pid`) in
`task_root`, sets up the status system (`status_init`, below), creates
three exchanges and four tasks, and starts each task at its entry:

| Object | Created with | Id kept at | Started at |
| ------ | ------------ | ---------- | ---------- |
| exchange `gpsx` | `create_x("gpsx", 0, 0)` | `gpsx_exchange` | |
| exchange `plla` | `create_x("plla", 0, 0)` | `plla_exchange` | |
| exchange `pllc` | `create_x("pllc", 2, 8)` | `pllc_exchange` | |
| task `gpsm` | priority 100 | `task_gpsm` | `gpsm_task` |
| task `hmon` | priority 200 | `task_hmon` | `hmon_task` |
| task `pllp` | priority `0xaf` | `task_pllp` | `pllp_task` |
| task `curv` | priority `0x19` | `task_curv` | `curv_task` |

Three more tasks are created elsewhere, each by its own routine, with
`psos_create`'s last argument the cell that receives the task's id and
`psos_start` given the entry:

| Task | Created by | Id kept at | Started at |
| ---- | ---------- | ---------- | ---------- |
| `klok` | `klok_task_create` | `task_klok` | `klok_task` |
| `spoo` | `spoo_task_create` | `task_spoo` | `spoo_task` |
| `scpi` | `scpi_task_create` | `task_scpi` | `scpi_task` |

These are the tasks `:DIAGnostic:OS:PROCess?` lists
(`../scpi/undocumented.md`, "`:DIAGnostic:OS`"), with pSOS's own `ROOT`
and `IDLE`.  Of the exchanges it lists, `1pps` is created by
`pps_init`, straight through the kernel, service 20 with
the name `'1pps'` in D0, into `pps_exchange`; `logr` is the
event log's mutex, `log_mutex`, which `log_init` creates
with `mutex_create`, as `klok_task_create` does `klok_mutex`
under the name `klok`.  A mutex is an exchange of its name, which
`mutex_lock` and `mutex_unlock` take and give
back: a `mutex` (`smartclock.h`), `0x18` bytes, which `mutex_clear`
clears, the exchange at `+4`, the owning task at `+8` and
its holds past the first at `+0xc`.  `mutex_acquire` gives
1 for a mutex not yet created and `0x80` for a nested hold, which
callers such as `clk_do` treat as an error; `mutex_release`
2 when the caller is not the owner.

The SCPI setters' requests go to `pllc`: five routines,
`pllc_request_a` to `pllc_request_e` (`0x29ec2`--`0x29f94`), fill a
`pllc_request` on their stack and pass its address to
`request_and_wait` with the exchange, which `pll_scpi_receive`
receives (`request_x`); "The pllc task's SCPI requests",
below, gives the message.  `gpsx_send` sends a
`gps_request_entry` with four longs to `gpsx` ("The GPS request ring").

<!-- address_tables.py root_task gpsx_exchange plla_exchange pllc_exchange task_gpsm gpsm_task task_hmon hmon_task task_pllp pllp_task task_curv curv_task klok_task_create task_klok klok_task spoo_task_create task_spoo spoo_task scpi_task_create task_scpi pps_init pps_exchange log_init mutex_create mutex_lock mutex_unlock mutex_clear mutex_acquire clk_do mutex_release pll_scpi_receive gpsx_send log_mutex -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `root_task` | `0x1321e` | `0x23218` | `0x1304a` | `0x131b2` | `0x1304a` | `0x2321c` | `0x2315a` | `0x231e6` |
| `gpsx_exchange` | `0x1039d0` | `0x10448a` | `0x103678` | `0x1047ea` | `0x1037fc` | `0x10437a` | `0x103d62` | `0x103ec6` |
| `plla_exchange` | `0x1039d4` | `0x10448e` | `0x10367c` | `0x1047ee` | `0x103800` | `0x10437e` | `0x103d66` | `0x103eca` |
| `pllc_exchange` | `0x1039d8` | `0x104492` | `0x103680` | `0x1047f2` | `0x103804` | `0x104382` | `0x103d6a` | `0x103ece` |
| `task_gpsm` | `0x1039b0` | `0x104466` | `0x10365c` | `0x1047ce` | `0x1037e0` | `0x104356` | `0x103d42` | `0x103ea2` |
| `gpsm_task` | `0x4c9c0` | `0x52f30` | `0x4bf08` | `0x4de70` | `0x4bf4a` | `0x57e3c` | `0x50bf2` | `0x52af8` |
| `task_hmon` | `0x1039b4` | `0x10446a` | `0x103660` | `0x1047d2` | `0x1037e4` | `0x10435a` | `0x103d46` | `0x103ea6` |
| `hmon_task` | `0x23b88` | `0x334a4` | `0x23698` | `0x24fc2` | `0x247d4` | `0x36c52` | `0x33dc4` | `0x34332` |
| `task_pllp` | `0x1039bc` | `0x104472` | `0x103668` | `0x1047da` | `0x1037ec` | `0x104362` | `0x103d4e` | `0x103eae` |
| `pllp_task` | `0x47716` | `0x4c84e` | `0x474f2` | `0x47fc4` | `0x47528` | `0x50d06` | `0x4b088` | `0x4cb34` |
| `task_curv` | `0x1039c8` | `0x104482` | `0x103674` | `0x1047e6` | `0x1037f8` | `0x104372` | `0x103d5e` | `0x103ebe` |
| `curv_task` | `0x4182e` | `0x4660a` | `0x417b0` | `0x41ebe` | `0x41784` | `0x4aa52` | `0x450d4` | `0x468b4` |
| `klok_task_create` | `0x109ae` | `0x209b0` | `0x109ae` | `0x109ae` | `0x109ae` | `0x209ae` | `0x209ae` | `0x209ae` |
| `task_klok` | `0x1038ee` | `0x10437c` | `0x10359a` | `0x1046e4` | `0x10371e` | `0x104294` | `0x103c80` | `0x103de0` |
| `klok_task` | `0x10b1e` | `0x20b20` | `0x10b1e` | `0x10b1e` | `0x10b1e` | `0x20b1e` | `0x20b1e` | `0x20b1e` |
| `spoo_task_create` | `0x1fa94` | `0x2f326` | `0x1fb5a` | `0x20dc2` | `0x20c96` | `0x31424` | `0x2fd36` | `0x2fd62` |
| `task_spoo` | `0x1034c4` | `0x103f52` | `0x103170` | `0x1042ba` | `0x1032f4` | `0x103e6a` | `0x103856` | `0x1039b6` |
| `spoo_task` | `0x1fc4c` | `0x2f4de` | `0x1fd12` | `0x20f7a` | `0x20e4e` | `0x315dc` | `0x2feee` | `0x2ff1a` |
| `scpi_task_create` | `0x294f8` | `0x38e1c` | `0x28e92` | `0x2a92a` | `0x29fce` | `0x3cbb6` | `0x39732` | `0x39d72` |
| `task_scpi` | `0x1039c4` | `0x10447a` | `0x103670` | `0x1047e2` | `0x1037f4` | `0x10436a` | `0x103d5a` | `0x103eb6` |
| `pps_init` | `0x12fd2` | `0x22fb2` | `0x12e24` | `0x12f76` | `0x12e24` | `0x22fc6` | `0x22f2e` | `0x22fb6` |
| `pps_exchange` | `0x100da4` | `0x101134` | `0x100bc4` | `0x101240` | `0x100bc4` | `0x100e7c` | `0x100e14` | `0x100dc8` |
| `log_init` | `0x3156c` | `0x41748` | `0x30504` | `0x333c2` | `0x3167c` | `0x45b72` | `0x40e52` | `0x4234a` |
| `mutex_create` | `0x104e6` | `0x204e6` | `0x104e6` | `0x104e6` | `0x104e6` | `0x204e6` | `0x204e6` | `0x204e6` |
| `mutex_lock` | `0x10502` | `0x20502` | `0x10502` | `0x10502` | `0x10502` | `0x20502` | `0x20502` | `0x20502` |
| `mutex_unlock` | `0x10518` | `0x20518` | `0x10518` | `0x10518` | `0x10518` | `0x20518` | `0x20518` | `0x20518` |
| `mutex_clear` | `0x104d2` | `0x204d2` | `0x104d2` | `0x104d2` | `0x104d2` | `0x204d2` | `0x204d2` | `0x204d2` |
| `mutex_acquire` | `0x1043a` | `0x2043a` | `0x1043a` | `0x1043a` | `0x1043a` | `0x2043a` | `0x2043a` | `0x2043a` |
| `clk_do` | `0x10540` | `0x20540` | `0x10540` | `0x10540` | `0x10540` | `0x20540` | `0x20540` | `0x20540` |
| `mutex_release` | `0x10484` | `0x20484` | `0x10484` | `0x10484` | `0x10484` | `0x20484` | `0x20484` | `0x20484` |
| `pll_scpi_receive` | `0x4339c` | `0x48270` | `0x4336c` | `0x43b98` | `0x43340` | `0x4c6ba` | `0x46cc8` | `0x48518` |
| `gpsx_send` | `0x467ea` | `0x4b890` | `0x46600` | `0x471d2` | `0x46636` | `0x4ff2c` | `0x4a13c` | `0x4bb50` |
| `log_mutex` | `0x102042` | `0x10274a` | `0x101d34` | `0x1027ac` | `0x101d36` | `0x1023f4` | `0x1023fa` | `0x102252` |
<!-- end address_tables.py -->

## The status system

`status_init` builds the SCPI status registers:

    status_create(&status_object, 7, 0x1e, status_conditions, 0)

`status_create` allocates `0x16` bytes plus four a register
and a 16-byte record for each register, and builds a queue with room
for `0x1e` entries at `+0x06`.  `status_init` then sets each register
up from the 22-byte entries of `status_register_layouts` with `status_register_setup`,
and sets `status_ready`, without which
`status_report` does nothing.  It does so at every start, warm or
cold, which leaves some condition bits clear after a warm start
([`restart.md`](restart.md), "The status registers after a warm
start").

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
words, signed, as the image widens them: `+0x00` the condition,
`+0x02` the negative transition filter, `+0x04` the positive
transition filter, `+0x06` the enable and `+0x08` the event.
`status_condition_set` makes events of the condition bits that rise
through `+0x04`, `status_condition_clear` of those that fall through
`+0x02`, and `status_propagate` sets the parent's bit while the event
and enable words share one.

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

A condition, an entry of `status_conditions` (`sci_status_conditions`
in the 58503B, Z3805A 1.01.03, Z3816A and Z3817A), is 6 bytes:
a kind, a register and a bit.  `status_set_bit` looks the
condition up (a negative one in `status_negative_conditions`), and by its kind
sets, clears or transfers the register's bit, or puts the condition in
the queue.  The table has 79, 0 to `0x4e`: `:DIAG:STAT:HAPP n`, n from 0
to `0x38`, raises condition n + `0x16`, and conditions `0x34` to `0x4b`
are register 6's (`outputs.md`, "The Z3805A's lamps").  The firmware's own
callers pass `status_happening` the condition itself, a
`status_condition_code` (`smartclock.h`): conditions `0x19` to `0x4e`
set or clear the registers' bits, or are events only, one name each
for the bits of the Z3801A guide's status register tables
(097-z3801-01, pages 4-15 to 4-17), so that `'I'` (`0x49`), which the
EEPROM's writers raise, is `STATUS_EEPROM_WRITE_FAILURE`, and `'B'`
(`0x42`), the EFC clamped, `STATUS_EFC_AT_LIMIT_SET`.  The same enum
names conditions 1 to `0x16`, which queue an SCPI error each, by that
error (`STATUS_MEMORY_ERROR`, -311), and the SCPI engine's negative
conditions, indexes of `status_negative_conditions`: -1 to
-4 set Standard Event bits 5 to 2 (`STATUS_ESR_*`), the rest queue
their error (`STATUS_SCPI_SYNTAX_ERROR`, -102).

<!-- address_tables.py status_init status_create status_register_layouts status_register_setup status_ready status_report status_set_bit status_condition_set status_condition_clear status_propagate status_conditions sci_status_conditions status_negative_conditions status_happening -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `status_init` | `0x2f0d8` | `0x3f228` | `0x2e386` | `0x30b8e` | `0x2f480` | `0x431b4` | `0x3eb60` | `0x3fed0` |
| `status_create` | `0x2733e` | `0x36c4e` | `0x26fae` | `0x2876c` | `0x280ea` | `0x3a5be` | `0x37588` | `0x37bc8` |
| `status_register_layouts` | `0x2f47c` | `0x3f5cc` | `0x2e6a4` | `0x30f32` | `0x2f79e` | `0x43606` | `0x3eef4` | `0x40274` |
| `status_register_setup` | `0x273f0` | `0x36d00` | `0x27060` | `0x2881e` | `0x2819c` | `0x3a670` | `0x3763a` | `0x37c7a` |
| `status_ready` | `0x1031d5` | `0x103c79` | `0x102e89` | `0x103cdd` | `0x102eb7` | `0x103a17` | `0x10356b` | `0x10342d` |
| `status_report` | `0x2bc96` | -- | `0x2ad60` | `0x2d706` | `0x2be9c` | `0x3fa0e` | -- | -- |
| `status_set_bit` | `0x2745e` | `0x36d6e` | `0x270ce` | `0x2888c` | `0x2820a` | `0x3a6de` | `0x376a8` | `0x37ce8` |
| `status_condition_set` | `0x2723c` | `0x36b4c` | `0x26eac` | `0x2866a` | `0x27fe8` | `0x3a4bc` | `0x37486` | `0x37ac6` |
| `status_condition_clear` | `0x27298` | `0x36ba8` | `0x26f08` | `0x286c6` | `0x28044` | `0x3a518` | `0x374e2` | `0x37b22` |
| `status_propagate` | `0x272f8` | `0x36c08` | `0x26f68` | `0x28726` | `0x280a4` | `0x3a578` | `0x37542` | `0x37b82` |
| `status_conditions` | `0x2f516` | `0x3f666` | `0x2e73e` | `0x30fcc` | `0x2f838` | `0x436a0` | `0x3ef8e` | `0x4030e` |
| `sci_status_conditions` | -- | -- | -- | -- | -- | `0x4390c` | -- | -- |
| `status_negative_conditions` | `0x279b6` | `0x372c6` | `0x275e4` | `0x28de4` | `0x28720` | `0x3ac36` | `0x37c00` | `0x38240` |
| `status_happening` | `0x2f1fe` | `0x3f34e` | `0x2e442` | `0x30cb4` | `0x2f53c` | `0x432da` | `0x3ec76` | `0x3fff6` |
<!-- end address_tables.py -->

## Numeric SCPI parameters

Each numeric parameter the SCPI commands set and query has a
descriptor in ROM, `0x2c` bytes, its small tables just before it.
`scpi_numeric_get` and `scpi_numeric_set` are
given one.  Every setter that calls `scpi_numeric_set` pushes both a
float's value (`+0x10`) and an integer's (`+0x14`), the one it does
not use 0: for `is_integer` `PLLC_VALUE_FLOAT` it sends the float's address, from
which `pllc_request_c` takes `values[1]`, and otherwise the integer as
`values[0]` (the pushes at `0x2e5f4` and `0x2e4e6`, the reads at
`0x29886` and `0x2988e`).  Its validate routines
`clamp_float_to_step_and_limits` and
`clamp_float_to_step_double` return the value they
settle on, a float and a long in D0, which `:SOURce:GPSystem:ADELay`
and the position setters send.

| Offset | Field | Shown by |
| ------ | ----- | -------- |
| `+0x00` | `type`, `SCPI_PARAM_NUMERIC` (0) | `finish_scpi_cmd` switches on it (below) |
| `+0x01` | `last_index`, the values less one | `validate_num`, `nv_save` |
| `+0x02` | `nv_widths`, each value's bits in the NV register | `nv_save` (`storage.md`, "The NV register") |
| `+0x06` | `minimum` | the queries' `MINimum` reads through it; `:GPS:EMANgle`'s is 0 |
| `+0x0a` | `maximum` | `MAXimum` reads through it; `:GPS:EMANgle`'s is 89 |
| `+0x0e` | `validate` | `validate_num` checks each new value with it, given the minimum and maximum; `clamp_to_limits` for most; `scpi_numeric_get` passes it the bounds for `MINimum` and `MAXimum` |
| `+0x12` | `changed` | `finish_scpi_cmd` calls it as each value is stored; for most a bare `rts`, `scpi_param_hook_nothing` |
| `+0x16` | `value`, the current value, in RAM | `scpi_numeric_get` reads it; `finish_scpi_cmd` stores it |
| `+0x1a` | `done` | `finish_scpi_cmd` calls it once the values are stored |
| `+0x1e` | `flags` | 2: `finish_scpi_cmd` calls `nv_save`; 4: it writes the EEPROM record at `0x400000` (`save_parameter_record`) |
| `+0x26` | `is_integer`, a `pllc_value_kind`: `PLLC_VALUE_FLOAT` (0) a float, `PLLC_VALUE_INTEGER` (1) an integer, `PLLC_VALUE_LIST` (2) or `PLLC_VALUE_PAIR` (3) several | `scpi_numeric_get` converts an integer to float for the reply; `validate_num` takes 2 and 3 as several values |

| Descriptor | Parameter | Minimum | Maximum | Value |
| ---------- | --------- | ------- | ------- | ----- |
| `scpi_param_SAMPle_INTeger` | `:SAMPle:INTeger` | 0 | 256 | `scpi_value_SAMPle_INTeger` |
| `scpi_param_SAMPle_IARR` | `:SAMPle:IARR` | 0 | 31 | `scpi_value_SAMPle_IARR` |
| `scpi_param_SAMPle_FLOat` | `:SAMPle:FLOat` | 0 | 5 | `scpi_value_SAMPle_FLOat` |
| `scpi_param_SAMPle_FARR` | `:SAMPle:FARR` | -10.2375 | 10.2375 | `scpi_value_SAMPle_FARR` |
| `scpi_param_SOURce_PULSe_CONTinuous_PERiod` | `:SOURce:PULSe:CONTinuous:PERiod` | 1 | 40000000 | `0x101f26` |
| `scpi_param_SOURce_ROSCillator_LIMit_THReshold` | `:SOURce:ROSCillator:LIMit:THReshold` | 3e-7 | 1 | `0x101e9e` |
| `scpi_param_SOURce_ROSCillator_HOLDover_LIMit_THReshold` | `:SOURce:ROSCillator:HOLDover:LIMit:THReshold` | 1e-6 | 1 | `0x101ea2` |
| `scpi_param_DIAGnostic_ROSCillator_TCOefficient` | `:DIAGnostic:ROSCillator:TCOefficient` | -200 | 200 | `scpi_value_DIAGnostic_ROSCillator_TCOefficient` |
| `scpi_param_DOUGlas_DURation` | `:DOUGlas:DURation` | 600 | 864000 | `0x101e94` |
| `scpi_param_SOURce_ROSCillator_HOLDover_DURation_STATus_THReshold` | `:SOURce:ROSCillator:HOLDover:DURation:STATus:THReshold` | 1000 | 3888000 | `0x101e9a` |
| `scpi_param_SOURce_GPSystem_EMANgle` | `:SOURce:GPSystem:EMANgle` | 0 | 89 | `0x101e8c` |
| `scpi_param_SOURce_GPSystem_ADELay` | `:SOURce:GPSystem:ADELay` | 0 | 999999 | `0x101e90` |
| `scpi_param_DIAGnostic_TOFFset` | `:DIAGnostic:TOFFset` | -3e-7 | 3e-7 | `scpi_value_DIAGnostic_TOFFset` |
| `scpi_param_KENneth_PREDicted_DURation` | `:KENneth:PREDicted:DURation` | 3600 | 604800 | `0x101ec2` |
| `scpi_param_DIAGnostic_GPSystem_POSition_HOLD_RAIM_THReshold` | `:DIAGnostic:GPSystem:POSition:HOLD:RAIM:THReshold` | 3 | 65535 | `0x101ed2` |
| `scpi_param_SOURce_ROSCillator_HOLDover_DURation_MEASurement_THReshold` | `:SOURce:ROSCillator:HOLDover:DURation:MEASurement:THReshold` | 0 | 130000 | `0x101eda` |

The other `:SAMPle` commands' values are beside these, from the cells
`system_init` fills with `0x94` bytes from `sample_values_defaults`,
`0x101dda` to `0x101e6d`.  Four go through setting descriptors (value
at `+0x0c`), which their setters give `pllc_request_a`:
`scpi_value_SAMPle_BOOLean` (descriptor `scpi_param_SAMPle_BOOLean`),
`scpi_value_SAMPle_BARR` (`scpi_param_SAMPle_BARR`, two),
`scpi_value_SAMPle_TOGGle` (`scpi_param_SAMPle_TOGGle`) and
`scpi_value_SAMPle_TARR` (`scpi_param_SAMPle_TARR`, three); each query
reads its cell.  `scpi_value_SAMPle_IMULtiple` (four
longs) is the value of the descriptor `scpi_param_SAMPle_IMULtiple`, which the setter
(`0x2e56c`) gives `pllc_request_d`, and `scpi_value_SAMPle_DOUBle`
that of the one at `0x33724`, whose type byte is 3; its
query returns the 8 bytes, and its setter (`0x2e68c`) only returns 0.
The block ends with `:GPS:INITial`'s values, each labeled by its
descriptor: `scpi_value_SOURce_GPSystem_INITial_DATE` (three
longs, the year, 1994 to 2007, month and day) and `_TIME`
(the hour, minute and second), which their setters give
`pllc_request_d`, and `_POSition_latitude`, `_longitude` and `_height`
(`0x101e62` to `0x101e6a`, a long each, milliarcseconds and
centimeters), which the setter gives `pllc_request_c` one by one; only
the descriptors refer to the cells.  Their defaults are 1961-08-22
10:48:00, a date below the descriptor's minimum, and 0, 0, 0.  The
numeric descriptors after
`:SAMPle:IMULtiple`'s are referred to by nothing, no handler and no
table: `scpi_param_SAMPle_unreferenced_integer`, one long, 1 to 256,
whose value `scpi_value_SAMPle_unreferenced_integer` is
filled with 63, and `scpi_param_SAMPle_unreferenced_integers`, three,
0 to 100, whose `scpi_value_SAMPle_unreferenced_integers`
are filled with 0; no command of the tree is theirs.

<!-- address_tables.py scpi_numeric_get scpi_numeric_set clamp_float_to_step_and_limits clamp_float_to_step_double scpi_param_hook_nothing save_parameter_record scpi_param_SAMPle_INTeger scpi_value_SAMPle_INTeger scpi_param_SAMPle_IARR scpi_value_SAMPle_IARR scpi_param_SAMPle_FLOat scpi_value_SAMPle_FLOat scpi_param_SAMPle_FARR scpi_value_SAMPle_FARR scpi_param_SOURce_PULSe_CONTinuous_PERiod scpi_param_SOURce_ROSCillator_LIMit_THReshold scpi_param_SOURce_ROSCillator_HOLDover_LIMit_THReshold scpi_param_DIAGnostic_ROSCillator_TCOefficient scpi_value_DIAGnostic_ROSCillator_TCOefficient scpi_param_DOUGlas_DURation scpi_param_SOURce_ROSCillator_HOLDover_DURation_STATus_THReshold scpi_param_SOURce_GPSystem_EMANgle scpi_param_SOURce_GPSystem_ADELay scpi_param_DIAGnostic_TOFFset scpi_value_DIAGnostic_TOFFset scpi_param_KENneth_PREDicted_DURation scpi_param_DIAGnostic_GPSystem_POSition_HOLD_RAIM_THReshold scpi_param_SOURce_ROSCillator_HOLDover_DURation_MEASurement_THReshold system_init sample_values_defaults scpi_value_SAMPle_BOOLean scpi_param_SAMPle_BOOLean scpi_value_SAMPle_BARR scpi_param_SAMPle_BARR scpi_value_SAMPle_TOGGle scpi_param_SAMPle_TOGGle scpi_value_SAMPle_TARR scpi_param_SAMPle_TARR scpi_value_SAMPle_IMULtiple scpi_param_SAMPle_IMULtiple scpi_value_SAMPle_DOUBle scpi_value_SOURce_GPSystem_INITial_DATE scpi_param_SAMPle_unreferenced_integer scpi_value_SAMPle_unreferenced_integer scpi_param_SAMPle_unreferenced_integers scpi_value_SAMPle_unreferenced_integers pllc_request_a pllc_request_d -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `scpi_numeric_get` | `0x28b92` | `0x384a2` | `0x287c0` | `0x29fc0` | `0x298fc` | `0x3be12` | `0x38ddc` | `0x3941c` |
| `scpi_numeric_set` | `0x28ac2` | `0x383d2` | `0x286f0` | `0x29ef0` | `0x2982c` | `0x3bd42` | `0x38d0c` | `0x3934c` |
| `clamp_float_to_step_and_limits` | `0x3235e` | `0x4264a` | `0x311fe` | `0x342c4` | `0x323fa` | `0x46ac0` | `0x41c44` | `0x431d6` |
| `clamp_float_to_step_double` | `0x323ae` | `0x4269a` | `0x3124e` | `0x34314` | `0x3244a` | `0x46b10` | `0x41c94` | `0x43226` |
| `scpi_param_hook_nothing` | `0x12c36` | `0x22c8c` | `0x12af0` | `0x12c62` | `0x12af0` | `0x22c4a` | `0x22bb8` | `0x22c32` |
| `save_parameter_record` | `0x30c6c` | `0x40e5a` | `0x2fca6` | `0x32a4a` | `0x30dea` | `0x451e8` | `0x405fe` | `0x41a5e` |
| `scpi_param_SAMPle_INTeger` | -- | -- | `0x322e2` | -- | `0x334de` | -- | -- | -- |
| `scpi_value_SAMPle_INTeger` | -- | -- | `0x101de2` | -- | `0x101de4` | -- | -- | -- |
| `scpi_param_SAMPle_IARR` | -- | -- | `0x32352` | -- | `0x3354e` | -- | -- | -- |
| `scpi_value_SAMPle_IARR` | -- | -- | `0x101de6` | -- | `0x101de8` | -- | -- | -- |
| `scpi_param_SAMPle_FLOat` | -- | -- | `0x3247e` | -- | `0x3367a` | -- | -- | -- |
| `scpi_value_SAMPle_FLOat` | -- | -- | `0x101e16` | -- | `0x101e18` | -- | -- | -- |
| `scpi_param_SAMPle_FARR` | -- | -- | `0x324de` | -- | `0x336da` | -- | -- | -- |
| `scpi_value_SAMPle_FARR` | -- | -- | `0x101e1a` | -- | `0x101e1c` | -- | -- | -- |
| `scpi_param_SOURce_PULSe_CONTinuous_PERiod` | `0x336ec` | `0x43990` | `0x327b8` | `0x35698` | `0x339b4` | `0x47e56` | `0x42e7e` | `0x444b2` |
| `scpi_param_SOURce_ROSCillator_LIMit_THReshold` | `0x33aa6` | `0x43dc0` | `0x32bac` | `0x35ac6` | `0x33e20` | `0x48284` | `0x432ac` | `0x448e0` |
| `scpi_param_SOURce_ROSCillator_HOLDover_LIMit_THReshold` | `0x33ae2` | `0x43dfc` | `0x32bea` | `0x35b02` | `0x33e5e` | `0x482c0` | `0x432e8` | `0x4491c` |
| `scpi_param_DIAGnostic_ROSCillator_TCOefficient` | `0x33b1e` | `0x43e48` | `0x32c28` | `0x35b4e` | `0x33e9c` | `0x482fc` | `0x43324` | `0x44968` |
| `scpi_value_DIAGnostic_ROSCillator_TCOefficient` | `0x102014` | `0x10270a` | `0x101d0a` | `0x10276c` | `0x101d0c` | `0x1023b8` | `0x1023cc` | `0x102212` |
| `scpi_param_DOUGlas_DURation` | `0x33b5c` | `0x440b4` | `0x32c66` | `0x35dba` | `0x33eda` | `0x48500` | `0x43362` | `0x44be4` |
| `scpi_param_SOURce_ROSCillator_HOLDover_DURation_STATus_THReshold` | -- | -- | `0x32ca4` | -- | `0x33f18` | -- | -- | -- |
| `scpi_param_SOURce_GPSystem_EMANgle` | `0x33bd8` | `0x44130` | `0x32ce2` | `0x35e36` | `0x33f56` | `0x485ba` | `0x433de` | `0x44c60` |
| `scpi_param_SOURce_GPSystem_ADELay` | `0x33c16` | `0x4416e` | `0x32d20` | `0x35e74` | `0x33f94` | `0x485f8` | `0x4341c` | `0x44c9e` |
| `scpi_param_DIAGnostic_TOFFset` | `0x33c52` | `0x441aa` | `0x32d5e` | `0x35eb0` | `0x33fd2` | `0x48634` | `0x43458` | `0x44cda` |
| `scpi_value_DIAGnostic_TOFFset` | `0x102018` | `0x102712` | `0x101d0e` | `0x102774` | `0x101d10` | `0x1023bc` | `0x1023d0` | `0x10221a` |
| `scpi_param_KENneth_PREDicted_DURation` | `0x33d56` | `0x442ae` | `0x32e28` | `0x35fb4` | `0x3409c` | `0x48738` | `0x4355c` | `0x44dde` |
| `scpi_param_DIAGnostic_GPSystem_POSition_HOLD_RAIM_THReshold` | `0x33fc8` | `0x44520` | `0x33084` | `0x36226` | `0x342f8` | `0x489aa` | `0x437ce` | `0x45050` |
| `scpi_param_SOURce_ROSCillator_HOLDover_DURation_MEASurement_THReshold` | `0x34006` | `0x4455e` | `0x330c2` | `0x36264` | `0x34336` | `0x489e8` | `0x4380c` | `0x4508e` |
| `system_init` | `0x12cfa` | `0x22d92` | `0x12bb4` | `0x12d68` | `0x12bb4` | `0x22d0e` | `0x22c7c` | `0x22cf6` |
| `sample_values_defaults` | `0x307a4` | `0x406f4` | `0x2f7b0` | `0x322e4` | `0x308b6` | `0x44bea` | `0x400de` | `0x4139c` |
| `scpi_value_SAMPle_BOOLean` | -- | -- | `0x101dda` | -- | `0x101ddc` | -- | -- | -- |
| `scpi_param_SAMPle_BOOLean` | -- | -- | `0x32258` | -- | `0x33454` | -- | -- | -- |
| `scpi_value_SAMPle_BARR` | -- | -- | `0x101ddb` | -- | `0x101ddd` | -- | -- | -- |
| `scpi_param_SAMPle_BARR` | -- | -- | `0x32276` | -- | `0x33472` | -- | -- | -- |
| `scpi_value_SAMPle_TOGGle` | -- | -- | `0x101ddd` | -- | `0x101ddf` | -- | -- | -- |
| `scpi_param_SAMPle_TOGGle` | -- | -- | `0x32294` | -- | `0x33490` | -- | -- | -- |
| `scpi_value_SAMPle_TARR` | -- | -- | `0x101dde` | -- | `0x101de0` | -- | -- | -- |
| `scpi_param_SAMPle_TARR` | -- | -- | `0x322b4` | -- | `0x334b0` | -- | -- | -- |
| `scpi_value_SAMPle_IMULtiple` | -- | -- | `0x101df6` | -- | `0x101df8` | -- | -- | -- |
| `scpi_param_SAMPle_IMULtiple` | -- | -- | `0x323c2` | -- | `0x335be` | -- | -- | -- |
| `scpi_value_SAMPle_DOUBle` | -- | -- | `0x101e26` | -- | `0x101e28` | -- | -- | -- |
| `scpi_value_SOURce_GPSystem_INITial_DATE` | -- | -- | `0x101e48` | -- | `0x101e4a` | -- | -- | -- |
| `scpi_param_SAMPle_unreferenced_integer` | -- | -- | -- | -- | `0x335f4` | -- | -- | -- |
| `scpi_value_SAMPle_unreferenced_integer` | -- | -- | `0x101e06` | -- | `0x101e08` | -- | -- | -- |
| `scpi_param_SAMPle_unreferenced_integers` | -- | -- | -- | -- | `0x3363c` | -- | -- | -- |
| `scpi_value_SAMPle_unreferenced_integers` | -- | -- | `0x101e0a` | -- | `0x101e0c` | -- | -- | -- |
| `pllc_request_a` | `0x292b6` | `0x38bda` | `0x28d86` | `0x2a6e8` | `0x29ec2` | `0x3c8ce` | `0x394f0` | `0x39b30` |
| `pllc_request_d` | `0x29354` | `0x38c78` | `0x28e24` | `0x2a786` | `0x29f60` | `0x3c96c` | `0x3958e` | `0x39bce` |
<!-- end address_tables.py -->

## The serial settings

Each serial port's settings are a record in RAM: `duartb_settings`
(`duartb_settings_record`, 9 bytes) for DUART channel B and
`sci_settings` (`sci_settings_record`, 6 bytes) for the
SCI.  The `:SYSTem:COMMunicate` handlers take the port from their
parameters' first word: 0 picks channel B's, so channel B's are
`SERial1`'s and the SCI's `SERial2`'s.  The `:BITS` and `:SBITs`
setters refuse any other port, and `:PARity ONE` is refused on port 0
(status `0xb`), the rules 097-59551-02 gives for PORT 1 and PORT 2
(pp. 4-13, 5-80, 5-83, 5-84); the 58503A 3704's one port takes `ONE`
([`58503a-3704-defects.md`](58503a-3704-defects.md)).  `:PRESet`'s two actions,
`duartb_settings_preset` and `sci_settings_preset`,
copy channel B's and the SCI's defaults.  The setters
store each value through a setting descriptor (`0x33328` to `0x333dc`, and
`0x33aa2` to `0x33afc`) whose flags write the EEPROM record
(`storage.md`, "The parameter record").

| Field | Values | Read by |
| --- | --- | --- |
| `baud` (`+2`) | `serial_baud`: `SERIAL_BAUD_1200` (0), `SERIAL_BAUD_2400` (1), `SERIAL_BAUD_9600` (2), `SERIAL_BAUD_19200` (3) | `duartb_baud_from_settings`; `sci_init` and `sci_reconfigure` pass it to `sci_baud_set`; `:BAUD?` (`0x302c4`) |
| `parity` (`+3`) | `serial_parity`: `SERIAL_PARITY_NONE` (0), `SERIAL_PARITY_EVEN` (1), `SERIAL_PARITY_ODD` (2); the SCI's also `SERIAL_PARITY_ONE` (3), `ONE`, its top bit set | `duartb_mode_from_settings`, `sci_init`, `sci_reconfigure`, `:PARity?` (`0x3051a`) |
| `xon_xoff` (`+4`) | nonzero `XON`, 0 `NONE` | `duart_init`, `duartb_reconfigure`, the SCI's two, `:PACE?` (`0x30460`) |
| `eight_bits` (B `+6`) | 1 eight, 0 seven | `duartb_mode_from_settings`, `:BITS?` (`0x30388`) |
| `two_stop_bits` (B `+7`) | 1 two, 0 one | `duartb_mode_from_settings`, `:SBITs?` (`0x305be`) |
| `echo` (B `+8`, SCI `+5`) | nonzero `FDUPlex ON` | the drivers' init and reconfigure, `:FDUPlex?` (`0x301bc`) |

The SCI's `parity` carries its data bits too: eight with none, seven
with the rest, as 097-59551-02 gives PORT 2 (p. 2-9) and as its
`:BITS?` answers.  The values and the defaults, 9600, no parity, eight
bits, one stop bit, no pacing, echo on (`duartb_settings_defaults` and `sci_settings_defaults`), are
those 097-59551-02 gives (pp. 2-9, 5-80 to 5-84).  With
`nv_settings.serial_restricted` (`:DIAG:SER1:RESTricted`) set,
channel B's `parity` and `eight_bits` changed hooks,
`duartb_parity_restrict` (also `:DIAG:SER1:RESTricted`'s)
and `duartb_eight_bits_restrict`, clear the other when
both would be set.  Each driver's `echo` is its `putc` with echo on
and a bare `rts` with it off, `duartb_echo_none` or
`sci_echo_none`.  Channel B's `field_05` is
saved and restored, and has a descriptor (`0x33364`) no setter uses;
the two `field_00` bytes only the defaults' copy writes.

<!-- address_tables.py duartb_settings sci_settings duartb_settings_preset sci_settings_preset duartb_baud_from_settings sci_init sci_reconfigure sci_baud_set duartb_mode_from_settings duart_init duartb_reconfigure duartb_settings_defaults sci_settings_defaults duartb_parity_restrict duartb_eight_bits_restrict duartb_echo_none sci_echo_none -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `duartb_settings` | `0x10226c` | `0x1029aa` | `0x101f52` | `0x102a0c` | `0x101f58` | `0x102648` | `0x102622` | `0x1024a6` |
| `sci_settings` | -- | `0x1029a2` | -- | `0x102a04` | `0x101f50` | `0x102640` | `0x10261a` | `0x10249e` |
| `duartb_settings_preset` | `0x30dc4` | -- | `0x2fd5c` | `0x32bd8` | `0x30ea0` | `0x45380` | -- | -- |
| `sci_settings_preset` | -- | `0x40f92` | -- | `0x32c0c` | `0x30ed4` | `0x453b4` | `0x406aa` | `0x41b94` |
| `duartb_baud_from_settings` | `0x1d484` | -- | `0x1d33a` | `0x1d6ce` | `0x1d632` | `0x2dd00` | -- | -- |
| `sci_init` | -- | `0x2e3a8` | -- | `0x1fe7a` | `0x1fdb6` | `0x3046e` | `0x2ed56` | `0x2ee64` |
| `sci_reconfigure` | -- | `0x2e5f6` | -- | `0x200da` | `0x1fffa` | `0x306c2` | `0x2efb6` | `0x2f0b8` |
| `sci_baud_set` | -- | `0x2dc3a` | -- | `0x1f72a` | `0x1f6ca` | `0x2fcec` | `0x2e610` | `0x2e700` |
| `duartb_mode_from_settings` | `0x1d3d2` | -- | `0x1d29c` | `0x1d61c` | `0x1d594` | `0x2dc4e` | -- | -- |
| `duart_init` | `0x1d790` | -- | `0x1d646` | `0x1d9e2` | `0x1d93e` | `0x2e00c` | -- | -- |
| `duartb_reconfigure` | `0x1dad6` | -- | `0x1d986` | `0x1dd28` | `0x1dc7e` | `0x2e352` | -- | -- |
| `duartb_settings_defaults` | `0x3092a` | `0x408a6` | `0x2f92a` | `0x32496` | `0x30a34` | `0x44d90` | `0x40262` | `0x41542` |
| `sci_settings_defaults` | -- | `0x4089e` | -- | `0x3248e` | `0x30a2c` | `0x44d88` | `0x4025a` | `0x4153a` |
| `duartb_parity_restrict` | `0x30758` | `0x406a8` | `0x2f764` | `0x32298` | `0x3086a` | `0x44b9e` | `0x40092` | `0x41350` |
| `duartb_eight_bits_restrict` | `0x3077a` | `0x406ca` | `0x2f786` | `0x322ba` | `0x3088c` | `0x44bc0` | `0x400b4` | `0x41372` |
| `duartb_echo_none` | `0x1d3d0` | -- | `0x1d278` | `0x1d61a` | `0x1d570` | `0x2dc4c` | -- | `0x2d1a8` |
| `sci_echo_none` | -- | `0x2dc38` | `0x1f3ce` | `0x1f728` | `0x1f6c8` | `0x2fce4` | `0x2e60e` | `0x2e6fe` |
<!-- end address_tables.py -->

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
through `oncore_decode_fields`, a byte code: n copies n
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
| `+0x01e` | `manual_satellites[6]`, by channel (the decoder `oncore_ai_decode` stores at channel - 1) | `@@Ai` | |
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
| `+0x0ce` | `status`, 63 bytes (table `oncore_status_field_codes`): date, time, fraction, position, velocity, heading, DOP, counts, six channels' satellite, mode, signal and status, and the receiver status | `@@Ba` | `print_stat`'s page |
| `+0x10e`, `+0x10f` | `reference_qualified`, `status_reported`: the receiver status below before the PPS check, and its code held while it is 5 to 8 | | |
| `+0x110` | `visibility_received`, which `@@Bb`'s decoder sets | | |
| `+0x112` | `visibility`: a count, then 12 satellites of 10 bytes (table `oncore_visibility_field_codes`): satellite, Doppler, elevation, azimuth, health | `@@Bb` | `Visible Sats` |
| `+0x18d` | `xdop_table`, copied as it comes (`oncore_xdop_table_field_codes`): type, count, mode, 9 combinations of an xDOP and six satellites | `@@Bc` | `xDOP TYPE` |
| `+0x1da` | `almanac`: the RAM's and the EEPROM's valid flag, week, time, count and satellites | `@@Bd` | |
| `+0x2a8` | `corrections`, 64 bytes (table `oncore_corrections_field_codes`): the time, then six channels' satellite, range and rate corrections and issue of data | `@@Ce` | `GPS TIME`, the pseudorange page |
| `+0x2fa` | `raim_received`, which the status monitor sets on a fresh `@@Bn` | | |
| `+0x2fb` | `raim`, 63 bytes (table `oncore_raim_field_codes`): rate, on, alarm limit, 1PPS mode and rate, the time to the next pulse, pulse status and sync, solution and RAIM status, sigma, sawtooth, six channels' time estimates | `@@Bn` | `SAWT ERR`, the Time RAIM page |
| `+0x33a`, `+0x33c` | `leap_second_pending`, `self_test` (14 bits kept) | `@@Bj`, `@@Ca` | |
| `+0x344` | `extension`, 62 bytes: five DOPs, magnetic variation, velocity north, east and up, correction age, ECEF x, y and z, six URAs, the ten elements of the least-squares A-1 matrix, clock bias, oscillator offset | `@@Bk` | the DOP, `VEL`, `ECEF`, `URA` and clock lines |
| `+0x3ec` | `fix_mode` | `@@Cg` | |
| `+0x3ee`, `+0x3ef` | `receiver_id_received`, which `@@Cj`'s decoder sets; `receiver_id`, ten lines, each line's CR made a NUL and its LF dropped (table `oncore_receiver_id_field_codes`) | `@@Cj` | |
| `+0x506` | `average_count` | | |
| `+0x50a`--`+0x522` | `average_latitude`, `_longitude`, `_height_gps`, `_height_msl`, doubles | | `AVG LAT`, `LON`, `HGT` |
| `+0x52a`--`+0x534` | the receiver status: `reference_valid`, `pps_dead`, `status_code`, `reference_valid_override`, `validation_start`, `status_code_reset` | | |
| `+0x53a`--`+0x53c` | `surveying`, `raim_assessment` (`GPS_RAIM_INACTIVE`, `GPS_RAIM_OK`, `GPS_RAIM_ALARM_DETECTED`, `GPS_RAIM_ALARM`, 0 to 3), `pps_check_disabled` | | `Assessment:` |
| `+0x53d`--`+0x556` | the monitors: `receiver_health_failed`; the command monitor's `enabled`, `state`, `query`, `time`, `error`, `failed`; the status monitor's `enabled`, `state`, `time`, `status_last_time`, `status_repeat_count`, `timed_out`, `failed` | | `GPS Receiver Health`, `Command Monitor`, `Status Monitor` |

`@@Ba`'s decoder `oncore_position_message`, in fix mode, adds its latitude, longitude
and heights to the averages, counting `average_count`, while position
hold is off, bit 5 of the receiver status is set, and either the byte
at `0x101e98` is 1 or the count is below `:DOUGlas:DURation`.  The print shows latitude and longitude as "ms"; the
reference's unit is the milliarcsecond.  `@@As`'s height goes through
a decoder of its own (`oncore_as_height_decode`) rather than the table's cell, which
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
(`:GPS:REFerence:VALid?`).  The Z3801A 3543's validation is the same
30 s; the other six images' is 35 s (`gps_receiver.c`,
`VALIDATION_SECONDS` or `GPS_VALIDATION_SECONDS`), and the Z3805A
1.01.03's, Z3815A's and Z3817A's 1 s for an external reference
(`EXTERNAL_VALIDATION_SECONDS`).  Their status has one assessing state,
and only the screen marks 27, 53 and 77 % of the 35 s, with dots
(`screen.c`, `screen_progress_text`).  `reference_valid_override_request` overrides it,
`GPS_REFERENCE_OVERRIDE_VALID` (1) valid and
`GPS_REFERENCE_OVERRIDE_INVALID` (0xff) invalid; `gps_init` clears it and no code sets it.
The command monitor queries the receiver from the list `command_monitor_queries`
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
record its decoders' table (`nmea_sentences`) fills field by field and whose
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
dispatch, `nmea_sentence_decode`, reads `nmea_sentences`:
each sentence's name after `GP`, its length and commas, exact where
positive, and its fields' list, `nmea_field_entry`s of a field's
number, its length, its decoder and the place it stores, the list
ending at number 0, the sentence's name, whose decoder is its commit.
`gps_request_translations` gives each Oncore request the
task still sends its GT-74 one, by code and argument mode.

<!-- address_tables.py gps oncore_decode_fields oncore_ai_decode oncore_status_field_codes oncore_visibility_field_codes oncore_xdop_table_field_codes oncore_corrections_field_codes oncore_raim_field_codes oncore_receiver_id_field_codes oncore_position_message oncore_as_height_decode reference_valid_override_request command_monitor_queries nmea_sentences gps_request_translations nmea_sentence_decode -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `gps` | `0x100e50` | `0x1011e0` | `0x100c68` | `0x1012e8` | `0x100c6a` | `0x100f2c` | `0x100ebc` | `0x100e66` |
| `oncore_decode_fields` | `0x50094` | `0x57224` | `0x4efe8` | -- | `0x4f02a` | -- | `0x54ec8` | `0x56182` |
| `oncore_ai_decode` | `0x4ffee` | `0x56fea` | `0x4ef94` | `0x51c4c` | `0x4efd6` | `0x5b676` | `0x54c8e` | `0x560dc` |
| `oncore_status_field_codes` | `0x525cc` | `0x5a1b0` | `0x50f90` | -- | `0x50fd2` | -- | `0x57e02` | `0x58a4c` |
| `oncore_visibility_field_codes` | `0x525dc` | `0x5a1c0` | `0x50f96` | -- | `0x50fd8` | -- | `0x57e12` | `0x58a5c` |
| `oncore_xdop_table_field_codes` | `0x525e6` | `0x5a1ca` | `0x50fa0` | -- | `0x50fe2` | -- | `0x57e1c` | `0x58a66` |
| `oncore_corrections_field_codes` | `0x52612` | `0x5a1f8` | `0x50fb4` | -- | `0x50ff6` | -- | `0x57e4a` | `0x58a94` |
| `oncore_raim_field_codes` | `0x525ef` | `0x5a1d3` | `0x50fa4` | -- | `0x50fe6` | -- | `0x57e25` | `0x58a6f` |
| `oncore_receiver_id_field_codes` | `0x52620` | `0x5a212` | `0x50fc2` | -- | `0x51004` | -- | `0x57e64` | `0x58aa2` |
| `oncore_position_message` | `0x50610` | `0x57942` | `0x4f558` | `0x52446` | `0x4f59a` | -- | `0x55594` | `0x56858` |
| `oncore_as_height_decode` | `0x5001c` | `0x57018` | `0x4ef72` | `0x51c7a` | `0x4efb4` | `0x5b6a4` | `0x54cbc` | `0x5610a` |
| `reference_valid_override_request` | -- | -- | `0x100c66` | -- | `0x100c68` | -- | -- | -- |
| `command_monitor_queries` | `0x523d0` | `0x59f90` | `0x50e1c` | `0x554e0` | `0x50e5e` | `0x5e988` | `0x57be2` | `0x58858` |
| `nmea_sentences` | -- | -- | -- | `0x54dee` | -- | `0x5e32a` | -- | -- |
| `gps_request_translations` | -- | -- | -- | `0x551f4` | -- | `0x5e6d4` | -- | -- |
| `nmea_sentence_decode` | -- | -- | -- | `0x544d0` | -- | `0x5da96` | -- | -- |
<!-- end address_tables.py -->

### The loop's state

`pll` (`pll_state`, `0x3d6` bytes) is the loop's state
block (`../screen-format-strings.md`, "Mode suffixes"): its stage at
`+0`, the manual flag at `+0x12`, the recovery and fine sub-states at
`+0x15` and `+0x17`.  It is cleared as one, `memset(&pll, 0, 0x3d6)`,
and ends where `interval_mean` begins.  `pr_efc` prints `efc`
(`+0x32`, a float) and `pll_rep` `tfom` (`+0x36`, a float, "tfom =
%.1e secs"); `max_loop_time` (a float) is outside it.

The EFC history, `pll.efc_history` (`+0x4a`, `efc_ring`, `0x366`
bytes, cleared as one with `memset` too), is a ring of 64 averages of
the EFC.  `efc_history_update` adds the EFC, less the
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
| `+0x13` | `ti_limit_override` | `holdover` checks the TI limit while it is 0; `pll_init` and `holdover` clear it, and `holdover_recovery_limit_ignore`, `:ROSC:HOLDover:RECovery:LIMit:IGNore`'s action, sets it in holdover with no cause but the TI limit's |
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
| `+0x3d1` to `+0x3d3` | `fpga_configuration`, `fpga_loaded`, `loop_running` | the first is a `fpga_configuration_index`: `pll_init` starts it at `FPGA_CONFIGURATION_LAST` (1), `fpga_configurations.last`, `fpga_setup` sets it to the configuration it loaded, `FPGA_CONFIGURATION_COUNTER`, and `fpga_load_test` loads it again if it is below `last`, else `FPGA_CONFIGURATION_COUNTER` (0), so always that; `fpga_setup` also sets the second, which the PPS checks wait for, and `pll_restart` keeps both; the third is 0 in diagnostic mode and read by nothing |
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
puck's, whose record, `puck` (`0x2c` bytes, `puck_link`), is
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
(`0x3e` bytes, `n3_lock_fields`): the pForth word
`n3_phase`'s phase (`+0x00`), the card seating error and its count
(`+0x04`, `+0x36`), the passes it steers and measures the phase offset
in (`+0x06`, `+0x0a`, `+0x34`), the phase offset (`+0x0e`), its loop's
integral, gains and TI average (`+0x12`, `+0x1a`, `+0x1e`, `+0x38`), the
frequency offsets (`+0x22`, `+0x26`) and the slew's offset (`+0x2a`).
After it, `efc_calibration` (`0x36` bytes,
`efc_calibration_fields`) is the OCXO calibration's measurement: its
step, the EFC's point, ten frequency offsets from `+0x04` and the ADC's
two readings at `+0x2c` and `+0x30`.

The `:DIAGnostic:ROSCillator:PTESt` time uncertainty test's run is
`ptest` (10 bytes, `ptest_run`): its state (`ptest_state`,
off, armed, running, passed, failed, as `:PTESt:STATe?` names them),
the EFC history entries in a row within its bound (`+0x01`) and the
uptimes it started and ended at (`+0x02`, `+0x06`).

<!-- address_tables.py pll pll_init loop_steering interval_tick_wait max_loop_time efc_history_update holdover_recovery_limit_ignore fpga_configurations puck n3_lock efc_calibration ptest -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `pll` | `0x102476` | `0x102bb2` | `0x10215a` | `0x102c14` | `0x102162` | `0x10286e` | `0x10282c` | `0x10269a` |
| `pll_init` | `0x475ac` | `0x4c6de` | `0x4739c` | `0x47e54` | `0x473d2` | `0x50b4c` | `0x4af24` | `0x4c9a0` |
| `loop_steering` | `0x102370` | `0x102aa8` | `0x102056` | `0x102b0a` | `0x10205e` | `0x102768` | `0x102728` | `0x102590` |
| `interval_tick_wait` | `0x10238c` | `0x102ac4` | `0x102072` | `0x102b26` | `0x10207a` | `0x102784` | `0x102744` | `0x1025ac` |
| `max_loop_time` | `0x102196` | `0x1028d0` | `0x101e82` | `0x102932` | `0x101e84` | `0x10256a` | `0x102548` | `0x1023cc` |
| `efc_history_update` | `0x41418` | `0x4616c` | `0x413aa` | `0x41a20` | `0x4137e` | `0x4a588` | `0x44cbe` | `0x46422` |
| `holdover_recovery_limit_ignore` | `0x45ce0` | `0x4ac8a` | `0x45b44` | `0x465a8` | `0x45b0c` | `0x4f372` | `0x49544` | `0x4b04c` |
| `fpga_configurations` | `0x20c2a` | `0x304bc` | `0x20cf0` | `0x21f58` | `0x21e2c` | `0x325ba` | `0x30ecc` | `0x30ef8` |
| `puck` | -- | -- | -- | -- | -- | `0x102374` | -- | `0x1021de` |
| `n3_lock` | -- | -- | -- | -- | -- | `0x102d60` | -- | -- |
| `efc_calibration` | -- | `0x10332a` | -- | `0x10338e` | -- | `0x102d9e` | -- | `0x102b02` |
| `ptest` | -- | `0x102a54` | -- | `0x102ab6` | -- | `0x1026fe` | -- | `0x10253c` |
<!-- end address_tables.py -->

### Others

The other exchanges, from their `create_x` calls, and the routines
whose messages name them:

| Exchange | Id kept at | Created by | Taken and given back by |
| -------- | ---------- | ---------- | ----------------------- |
| `drtR`, `drtW` | `0x103102`, `0x103106` | `duart_init` | |
| `sciR`, `sciW` | `0x103150`, `0x10316c` | `sci_init` | `sci_lock`, `sci_unlock`: "Unable to acquire/release SCI token" |
| `eepx` | `eepx_exchange` | `eeprom_init` | `eeprom_lock`, `eeprom_unlock`: "Unable to acquire/release eepx token" |
| `spoo` | `spoo_exchange` | | |

The GPS print words do not print: each leaves a code in the mailbox `gps_command`
(`gps_command_mailbox`: the code, four long
arguments from `+2`, and at `+0x12` the request code `0x20` sends as it
is), which `gps_command_send` turns into a request to the
GPS task, sent with `gpsx_send`.  The GPS task gives requests `0x31` to `0x45`
to `gps_console_request`, whose cases print the pages:

| Word | Code | Request | Printer |
| ---- | ---- | ------- | ------- |
| `print_stat` | 1 | `0x32` | `gps_print_status` |
| `print_vis` | `0xf` | `0x33` | `gps_print_visibility` |
| `print_ext_msg` | `0x12` | `0x34` | `gps_print_extension` |
| `print_bc` | `0x10` | `0x35` | `gps_print_best_combinations`, "xDOP ... VALID COMBOS" |
| `pr_gps_id` | `0x13` | `0x36` | `gps_print_id` |
| `pr_1pps` | `0x14` | `0x37` | `gps_print_1pps` |
| `pr_gps_istate` | `0x1e` | `0x38` | `gps_print_instrument_state`, "Instrument State Settings" |
| `pr_time_raim` | `0x15` | `0x39` | `gps_print_time_raim` |
| `pr_avg` | `0x1d` | `0x3a` | `gps_print_average` |

`gps_print_pseudorange_corrections` prints "Pseudorange
Correction Status"; what calls it is not traced.

<!-- address_tables.py duart_init sci_init sci_lock sci_unlock eepx_exchange eeprom_init eeprom_lock eeprom_unlock spoo_exchange gps_command gps_command_send gps_console_request gps_print_status gps_print_visibility gps_print_extension gps_print_best_combinations gps_print_id gps_print_1pps gps_print_instrument_state gps_print_time_raim gps_print_average gps_print_pseudorange_corrections -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `duart_init` | `0x1d790` | -- | `0x1d646` | `0x1d9e2` | `0x1d93e` | `0x2e00c` | -- | -- |
| `sci_init` | -- | `0x2e3a8` | -- | `0x1fe7a` | `0x1fdb6` | `0x3046e` | `0x2ed56` | `0x2ee64` |
| `sci_lock` | -- | `0x2e300` | -- | `0x1fdd2` | `0x1fd0e` | `0x303c6` | `0x2ecae` | `0x2edbc` |
| `sci_unlock` | -- | `0x2e212` | -- | `0x1fce4` | `0x1fc20` | `0x302d8` | `0x2ebc0` | `0x2ecce` |
| `eepx_exchange` | `0x102024` | `0x10272c` | `0x101d16` | `0x10278e` | `0x101d18` | `0x1023d6` | `0x1023dc` | `0x102234` |
| `eeprom_init` | `0x30e00` | `0x40fce` | `0x2fd98` | `0x32c48` | `0x30f10` | `0x453f0` | `0x406e6` | `0x41bd0` |
| `eeprom_lock` | `0x30e9e` | `0x4106c` | `0x2fe36` | `0x32ce6` | `0x30fae` | `0x4548e` | `0x40784` | `0x41c6e` |
| `eeprom_unlock` | `0x30f4e` | `0x4111c` | `0x2fee6` | `0x32d96` | `0x3105e` | `0x4553e` | `0x40834` | `0x41d1e` |
| `spoo_exchange` | `0x1034c8` | `0x103f56` | `0x103174` | `0x1042be` | `0x1032f8` | `0x103e6e` | `0x10385a` | `0x1039ba` |
| `gps_command` | `0x102890` | `0x1032da` | `0x102562` | `0x10333e` | `0x10256c` | `0x102c90` | `0x102c40` | `0x102ab2` |
| `gps_command_send` | `0x47274` | `0x4c374` | `0x47074` | `0x47aaa` | `0x470aa` | `0x507e8` | `0x4abec` | `0x4c63c` |
| `gps_console_request` | `0x4d046` | `0x535c4` | `0x4c530` | `0x4e6f6` | `0x4c572` | `0x58690` | `0x51286` | `0x53128` |
| `gps_print_status` | `0x49472` | `0x4f276` | `0x49012` | `0x4a2b2` | `0x49054` | `0x54498` | `0x4cf50` | `0x4f3dc` |
| `gps_print_visibility` | `0x493ca` | `0x4f1ce` | `0x48f6a` | `0x4a218` | `0x48fac` | `0x543fe` | `0x4cea8` | `0x4f334` |
| `gps_print_extension` | `0x486ae` | `0x4e1aa` | `0x482be` | `0x497c2` | `0x48300` | `0x539de` | `0x4be84` | `0x4e610` |
| `gps_print_best_combinations` | `0x485d2` | `0x4e0ce` | `0x481e2` | `0x496e6` | `0x48224` | `0x53902` | `0x4bda8` | `0x4e534` |
| `gps_print_id` | `0x497ee` | `0x4f624` | `0x4937e` | `0x4a640` | `0x493c0` | `0x54822` | `0x4d2fe` | `0x4f770` |
| `gps_print_1pps` | `0x4d4d4` | -- | `0x4c9a0` | -- | `0x4c9e2` | `0x58c28` | -- | `0x535dc` |
| `gps_print_instrument_state` | `0x48d68` | `0x4e8fe` | `0x4895e` | `0x49dea` | `0x489a0` | `0x53fca` | `0x4c5d8` | `0x4ecc4` |
| `gps_print_time_raim` | `0x4888c` | `0x4e388` | `0x4849c` | `0x499a0` | `0x484de` | `0x53bbc` | `0x4c062` | `0x4e7ee` |
| `gps_print_average` | `0x492bc` | `0x4f0b2` | `0x48e5e` | `0x4a0fc` | `0x48ea0` | `0x542e2` | `0x4cd8c` | `0x4f218` |
| `gps_print_pseudorange_corrections` | `0x48bba` | `0x4e750` | `0x487b4` | `0x49c3c` | `0x487f6` | `0x53e1c` | `0x4c42a` | `0x4eb16` |
<!-- end address_tables.py -->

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

<!-- address_tables.py gps_counts gps_print_process_monitor watchdog_report m68000_bus_error m68000_line_f gps_last_command gps_last_program_message gps_response_buffer gps_response_cursor gps_receive timecode_update tcode_message tfom_code get_ffom status_request_service time_valid tcode_checksum tcode_request es_enabled es_message es_build status_summary es_ascii gps_pps_check internal_pps_check gps_pps_unconfirmed gps_pps_skipped_checks gps_pps_monitor_reset last_exception watchdog_clock watchdog_countdown log_reset_cause watchdog_bp installer_default_exception klok_print_entries klok_entries klok_free klok_pool klok_mutex task_stack_report task_table psos_config deferred_vprintf deferred_text deferred_flush idn_model idn_serial idn_suffix fconf_regs fpga_read fpga_bit_table interval_reading counter_configuration counter_arm counter_calibrate counter_read interval_wait_reading interval_rearm gps_ack_code fine_y0 fine_x0 fine fine_ti_max command_log_add pll tcode_pending gps_pps_dead watchdog_pll deferred_end interval_next_reading -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `gps_counts` | `0x101524` | `0x10192a` | `0x1017ba` | `0x101a8a` | `0x1017bc` | `0x10161c` | `0x101606` | `0x101552` |
| `gps_print_process_monitor` | `0x4d55e` | `0x53a18` | `0x4ca2a` | `0x4ebc8` | `0x4ca6c` | `0x58cb2` | `0x516da` | `0x53666` |
| `watchdog_report` | `0x2369e` | `0x32eaa` | `0x2323e` | `0x249b0` | `0x2437a` | `0x36664` | `0x338a4` | `0x33a04` |
| `m68000_bus_error` | `0x11b9e` | `0x21c12` | `0x11a58` | `0x11be8` | `0x11a58` | `0x21b92` | `0x21b20` | `0x21b9e` |
| `m68000_line_f` | `0x11c7a` | `0x21cee` | `0x11b34` | `0x11cc4` | `0x11b34` | `0x21c6e` | `0x21bfc` | `0x21c7a` |
| `gps_last_command` | `0x101af2` | `0x101dfe` | `0x1017f0` | `0x101e58` | `0x1017f2` | `0x101da4` | `0x101ada` | `0x101ca8` |
| `gps_last_program_message` | `0x1015ac` | `0x1019bb` | `0x101214` | `0x101b28` | `0x101216` | `0x1016b1` | `0x101697` | `0x1015e2` |
| `gps_response_buffer` | `0x1013fa` | `0x101800` | `0x101264` | `0x101a1e` | `0x101266` | `0x1015b0` | `0x1014dc` | `0x101428` |
| `gps_response_cursor` | `0x101520` | `0x101926` | `0x10138a` | `0x101a70` | `0x10138c` | `0x101602` | `0x101602` | `0x10154e` |
| `gps_receive` | `0x4c124` | `0x52652` | `0x4b804` | `0x4d502` | `0x4b846` | `0x57510` | `0x50314` | `0x521f8` |
| `timecode_update` | `0x13da8` | `0x23e0c` | `0x13a6a` | `0x13f94` | `0x13c50` | `0x24212` | `0x23dda` | `0x23d3a` |
| `tcode_message` | `0x103a47` | `0x104504` | `0x1036eb` | `0x104868` | `0x10386f` | `0x1043f5` | `0x103dd5` | `0x103f41` |
| `tfom_code` | `0x13d86` | `0x23dc8` | `0x13a48` | `0x13d18` | `0x13a48` | `0x23d9c` | `0x23b9a` | `0x23d18` |
| `get_ffom` | `0x42ac2` | `0x478b2` | `0x42a44` | `0x43166` | `0x42a18` | `0x4bcba` | `0x46368` | `0x47b02` |
| `status_request_service` | `0x1031d4` | `0x103c78` | `0x102e88` | `0x103cdc` | `0x102eb6` | `0x103a16` | `0x10356a` | `0x10342c` |
| `time_valid` | `0x13ccc` | `0x23d4a` | `0x1399a` | `0x13c9a` | `0x1399a` | `0x23cc4` | `0x23ae0` | `0x23c58` |
| `tcode_checksum` | `0x13d16` | `0x23d94` | `0x139e4` | `0x13ce4` | `0x139e4` | `0x23d0e` | `0x23b2a` | `0x23ca2` |
| `tcode_request` | `0x13d28` | `0x23da6` | `0x139f6` | `0x13cf6` | `0x139f6` | `0x23d20` | `0x23b3c` | `0x23cb4` |
| `es_enabled` | `0x103a05` | `0x1044bf` | `0x1036ad` | `0x104823` | `0x103831` | `0x1043b3` | `0x103d97` | `0x103eff` |
| `es_message` | -- | -- | -- | `0x104828` | `0x103832` | `0x1043b8` | `0x103d98` | -- |
| `es_build` | -- | -- | -- | `0x13daa` | `0x13a6a` | `0x24050` | `0x23bbc` | -- |
| `status_summary` | -- | -- | -- | `0x10331c` | `0x102544` | -- | `0x102c16` | -- |
| `es_ascii` | `0x103a04` | `0x1044be` | `0x1036ac` | `0x104822` | `0x103830` | `0x1043b2` | `0x103d96` | `0x103efe` |
| `gps_pps_check` | `0x238d0` | `0x3312a` | `0x2346a` | `0x24c30` | `0x245a6` | `0x368ca` | `0x33ad0` | `0x33d08` |
| `internal_pps_check` | `0x23a50` | `0x3333c` | `0x235de` | `0x24e42` | `0x2471a` | `0x36afa` | `0x33c4a` | `0x3415c` |
| `gps_pps_unconfirmed` | `0x101fff` | `0x1026e5` | `0x101cf8` | `0x102747` | `0x101cfa` | `0x10236b` | `0x1023b7` | `0x1021d5` |
| `gps_pps_skipped_checks` | `0x101ffe` | `0x1026e4` | `0x101cf7` | `0x102746` | `0x101cf9` | `0x10236a` | `0x1023b6` | `0x1021d4` |
| `gps_pps_monitor_reset` | `0x238b0` | `0x330bc` | `0x23450` | `0x24bc2` | `0x2458c` | `0x36892` | `0x33ab6` | `0x33c3a` |
| `last_exception` | `0x100b7e` | `0x100f0e` | `0x10099e` | `0x10101a` | `0x10099e` | `0x100c54` | `0x100bec` | `0x100ba0` |
| `watchdog_clock` | `0x100b92` | `0x100f22` | `0x1009b2` | `0x10102e` | `0x1009b2` | `0x100c68` | `0x100c00` | `0x100bb4` |
| `watchdog_countdown` | `0x100b90` | `0x100f20` | `0x1009b0` | `0x10102c` | `0x1009b0` | `0x100c66` | `0x100bfe` | `0x100bb2` |
| `log_reset_cause` | `0x23764` | `0x32f70` | `0x23304` | `0x24a76` | `0x24440` | `0x3673e` | `0x3396a` | `0x33aee` |
| `watchdog_bp` | -- | -- | -- | -- | -- | `0x100c6d` | -- | -- |
| `installer_default_exception` | `installer::0x1005b4` | `installer::0x1005b4` | `installer::0x1005b4` | `installer::0x1005b4` | `installer::0x1005b4` | `installer::0x1005b4` | `installer::0x1005b4` | `installer::0x1005b4` |
| `klok_print_entries` | `0x107ee` | `0x207f0` | `0x107ee` | `0x107ee` | `0x107ee` | `0x207ee` | `0x207ee` | `0x207ee` |
| `klok_entries` | `0x1038f2` | `0x104380` | `0x10359e` | `0x1046e8` | `0x103722` | `0x104298` | `0x103c84` | `0x103de4` |
| `klok_free` | `0x1038f6` | `0x104384` | `0x1035a2` | `0x1046ec` | `0x103726` | `0x10429c` | `0x103c88` | `0x103de8` |
| `klok_pool` | `0x1038fa` | `0x104388` | `0x1035a6` | `0x1046f0` | `0x10372a` | `0x1042a0` | `0x103c8c` | `0x103dec` |
| `klok_mutex` | `0x103984` | `0x104412` | `0x103630` | `0x10477a` | `0x1037b4` | `0x10432a` | `0x103d16` | `0x103e76` |
| `task_stack_report` | `0x16c9e` | `0x26d32` | `0x1694c` | `0x16fa2` | `0x16c44` | `0x272d0` | `0x26de8` | `0x26c3c` |
| `task_table` | `0x1029b8` | `0x10345c` | `0x102688` | `0x1034c0` | `0x1026b6` | `0x102ed0` | `0x102d68` | `0x102c10` |
| `psos_config` | `0x10294c` | `0x1033f0` | `0x10261e` | `0x103454` | `0x10264c` | `0x102e64` | `0x102cfc` | `0x102ba4` |
| `deferred_vprintf` | `0x1fbd0` | `0x2f462` | `0x1fc96` | `0x20efe` | `0x20dd2` | `0x31560` | `0x2fe72` | `0x2fe9e` |
| `deferred_text` | `0x1034cd` | `0x103f5b` | `0x103179` | `0x1042c3` | `0x1032fd` | `0x103e73` | `0x10385f` | `0x1039bf` |
| `deferred_flush` | `0x1fcbc` | `0x2f54e` | `0x1fd82` | `0x20fea` | `0x20ebe` | `0x3164c` | `0x2ff5e` | `0x2ff8a` |
| `idn_model` | `0x10227c` | `0x1029ba` | `0x101f62` | `0x102a1c` | `0x101f68` | `0x102658` | `0x102632` | `0x1024b6` |
| `idn_serial` | `0x10228e` | `0x1029cc` | `0x101f74` | `0x102a2e` | `0x101f7a` | `0x10266a` | `0x102644` | `0x1024c8` |
| `idn_suffix` | `0x1022a0` | `0x1029de` | `0x101f86` | `0x102a40` | `0x101f8c` | `0x10267c` | `0x102656` | `0x1024da` |
| `fconf_regs` | `0x1022bb` | `0x1029fb` | `0x101fa1` | `0x102a5d` | `0x101fa9` | `0x102699` | `0x102673` | `0x1024f7` |
| `fpga_read` | `0x40798` | `0x4470c` | `0x4076a` | `0x4079a` | `0x4076a` | `0x4929e` | `0x440a6` | `0x451dc` |
| `fpga_bit_table` | `0x413ac` | `0x45aaa` | `0x41322` | `0x41360` | `0x41310` | `0x49eae` | -- | `0x45d7a` |
| `interval_reading` | `0x1022ae` | `0x1029ee` | `0x101f94` | `0x102a50` | `0x101f9c` | `0x10268c` | `0x102666` | `0x1024ea` |
| `counter_configuration` | `0x1022c0` | `0x102a00` | `0x101fa6` | `0x102a62` | `0x101fae` | `0x1026a2` | `0x102678` | `0x1024fc` |
| `counter_arm` | `0x40cf8` | `0x44c6c` | `0x40c6a` | `0x40cb0` | `0x40c6a` | `0x497ca` | `0x445a6` | `0x45760` |
| `counter_calibrate` | `0x405ea` | `0x4568e` | `0x405bc` | `0x405ec` | `0x405bc` | `0x490f0` | `0x43ef8` | -- |
| `counter_read` | `0x40dcc` | `0x44d40` | `0x40d34` | `0x40d84` | `0x40d34` | `0x498be` | `0x4467a` | `0x45810` |
| `interval_wait_reading` | `0x45272` | `0x4a274` | `0x45174` | `0x45b92` | `0x4513c` | `0x4e7ba` | `0x48b62` | `0x4a490` |
| `interval_rearm` | `0x451fa` | `0x4a1fc` | `0x450fc` | `0x45b1a` | `0x450c4` | `0x4e742` | `0x48aea` | `0x4a42e` |
| `gps_ack_code` | `0x1028a8` | `0x1032f2` | `0x10257a` | `0x103356` | `0x102584` | `0x102ca8` | `0x102c58` | `0x102aca` |
| `fine_y0` | `0x102468` | `0x102ba0` | `0x10214c` | `0x102c02` | `0x102154` | `0x102860` | `0x10281e` | `0x102688` |
| `fine_x0` | `0x10246c` | `0x102ba4` | `0x102150` | `0x102c06` | `0x102158` | `0x102864` | `0x102822` | `0x10268c` |
| `fine` | `0x454d4` | `0x4a356` | `0x453c4` | `0x45c74` | `0x4538c` | `0x4ea54` | `0x48db6` | `0x4a6f2` |
| `fine_ti_max` | `0x102470` | `0x102ba8` | `0x102154` | `0x102c0a` | `0x10215c` | `0x102868` | `0x102826` | `0x102690` |
| `command_log_add` | `0x4d166` | `0x53732` | `0x4c62c` | `0x4e896` | `0x4c66e` | `0x58808` | `0x513f4` | `0x5325e` |
| `pll` | `0x102476` | `0x102bb2` | `0x10215a` | `0x102c14` | `0x102162` | `0x10286e` | `0x10282c` | `0x10269a` |
| `tcode_pending` | `0x103a85` | -- | `0x103729` | -- | `0x1038ad` | `0x104433` | `0x103e13` | `0x103f7f` |
| `gps_pps_dead` | `0x101e72` | `0x102558` | `0x101b6c` | `0x1025ba` | `0x101b6e` | `0x1021cc` | `0x102228` | `0x10203a` |
| `watchdog_pll` | `0x100b94` | `0x100f24` | `0x1009b4` | `0x101030` | `0x1009b4` | `0x100c6a` | `0x100c02` | `0x100bb6` |
| `deferred_end` | `0x1038ce` | `0x10435c` | `0x10357a` | `0x1046c4` | `0x1036fe` | `0x104274` | `0x103c60` | `0x103dc0` |
| `interval_next_reading` | `0x450e0` | `0x4a0f4` | `0x44ff4` | `0x45a12` | `0x44fbc` | `0x4e5bc` | `0x489de` | `0x4a338` |
<!-- end address_tables.py -->

`gps_last_command` points at the command `gpsm_task`
runs, `gps_running_command` on its stack: the request it took from the
ring, whose `+8`, `+0xa` and `+0xc` the page prints as `Sender`,
`Cmd #` and its kind, then where it is in the request's script, and the
message it last sent -- its code, query form, length and bytes, from
`+0x1e` -- which `gps_response_match` matches each response against
and `command_log_add` logs; `gps_last_program_message` is the "Last Rcvr
Prgm Msg", `(none issued)` when empty, and the first 20 bytes of
`gps_response_buffer`, the "Response Buffer", in hex; the
buffer runs to `gps_response_cursor`, 294 bytes, the
longest response's, `@@Cj`'s.  `gps_receive`
frames the engine's messages into it from their `@`,
through `gps_response_cursor`, counting frame errors.

**The receiver ID**, `gps.receiver_id` (`oncore_receiver_id`), takes its
fields from `gps_print_id`: `Copyright Notice`, `Software P/N`,
`Software Version`, `Software Revision`, `Software Date`, `Model
Number`, `Hardware P/N`, `Serial Number`, `Manufacture Date` and
`Installed Options`, 34 bytes and nine of 27, as `@@Cj`'s table lays
them.  `gps.correction_average` and `correction_deviation` (`+0x2e8`,
`+0x2f0`, doubles) are the pseudorange page's `AVG` and `STD DEV`.

**The time code.**  `timecode_update` builds the
`:PTIMe:TCODe?` message in `tcode_message` exactly as the
Z3801A manual gives it (097-z3801-01, "Detailed Description of the Two
Time Code Formats"): `T1#H%08X` or `T2%04d%02d%02d%02d%02d%02d`, then
t, f, l, r and v, then the checksum, cc.  So t is `tfom_code`
of `pll.tfom`; f `get_ffom`, which `pll_rep`
prints as `ffom`; l is `0` unless `nv_settings.leap_pending` (`0x101ece`), and then
`-` when `nv_settings.leap_minute_length` (`0x101eca`) is 59 and `+` otherwise; r
is `status_request_service`, the Status Byte's
request-for-service bit, next to `status_ready`; v is `0` when
`time_valid` is true; cc is `tcode_checksum`.
`tcode_request` sets `tcode_format` and `tcode_pending`.
While `es_enabled` (which `pllp_task` sets) it also builds a
second message, `es_message` (`es_build`):
`%02d%03d%02d%02d%02d%02d%02X%02X` -- the year, day of the year, time,
a leap value, status bits and `status_summary` -- as digits or, when
the `es_ascii` console word has set `es_ascii`, as ASCII.
`status_summary` folds groups of the
`:STATus:OPERation:HARDware` condition bits, register 6, into six.

**The 1PPS monitors** run in `hmon`.  `gps_pps_check`
counts the GPS 1PPS with the pulse accumulator `PACNT`: each check
expects 1 to 3 edges since `gps_pps_last_count` ("short gate, count
%d"), and every 10 s, `gps_pps_gate` counting by 2, 8 to 12 ("long
gate, count %d"), setting `gps_pps_dead` with "GPS 1pps signal is dead"
and clearing it with "is ok".  `internal_pps_check` does the
same for the internal 1PPS from `internal_pps_count` ("Internal 1pps
signal is dead", "count %d").  While `gps.pps_check_disabled` is set,
`gps_pps_check` and `hmon_task` set `gps_pps_dead` and
`gps_pps_unconfirmed` and zero `gps_pps_skipped_checks`.
Once checking resumes, `gps_pps_check` skips 15 checks,
counting them in `gps_pps_skipped_checks`, and `gps_pps_unconfirmed`
stays set until a long gate counts 8 to 12 with that check's short gate
good; meanwhile `hmon_task` withholds happening `'D'`.
`gps_pps_monitor_reset` clears both.

**Exceptions and the watchdog.**  `last_exception` (`exception_record`)
is what "Exception: %s, vector %04X, PC = %08X, SR
= %04X, addr = %08X" prints: a pending flag, the exception's name, SR,
PC, vector and the fault address, printed when the vector word's format
is not 0.  The watchdog's per-task counters are bytes from `watchdog_clock`:
"watchdog: clock: %4d gps: %4d pll: %4d mon: %4d spool %4d";
`pllp_task` counts `watchdog_pll`.  `watchdog_countdown` (a
word) is the countdown `restart.md` gives: `watchdog_report`
sets it to 8 when every counter shows its task ran, else
prints the line and counts it down, and writes SWSR only while it is
above 0; `log_reset_cause` logs "Watchdog timeout: clk
..." when it is 0 and there is no exception or crash message.  The
Z3815A 4010's line has a sixth counter, "bp" (`watchdog_bp`),
which a task of its own counts and which must be above 25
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
`installer_default_exception`.

<!-- address_tables.py m68000_bus_error m68000_line_f primary_default_exception -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `m68000_bus_error` | `0x11b9e` | `0x21c12` | `0x11a58` | `0x11be8` | `0x11a58` | `0x21b92` | `0x21b20` | `0x21b9e` |
| `m68000_line_f` | `0x11c7a` | `0x21cee` | `0x11b34` | `0x11cc4` | `0x11b34` | `0x21c6e` | `0x21bfc` | `0x21c7a` |
| `primary_default_exception` | `0x11a6a` | `0x21a94` | `0x11924` | `0x11a6a` | `0x11924` | `0x21a5e` | `0x219ec` | `0x21a6a` |
<!-- end address_tables.py -->

**The clock.**  The `klok` task's entries (`klok_entry`,
`0x1a` bytes) are what `print_clk_list` prints (`klok_print_entries`):
"at:", "period:", "function address:" and "event class:".
`klok_entries` is the list, `klok_free` the
free list, `klok_pool` five entries, and `klok_mutex`
guards them ("Sem_open of clk_msg failed").  A date is
`year << 16 | month << 8 | day` and a time `hour << 16 | minute << 8 |
second`, and the event log keeps them so too (`storage.md`, "The
event log").

**The tasks' stacks.**  `task_stack_report` prints each task
in `task_table` (`task_table_entry`, six bytes a task,
`task_count` of them) with its user and supervisor stacks' top, size
and use, measured against a `0xabcd` fill, then ">> pSOS system
supervisor stack:" from `psos_config` ("The kernel's
configuration", below): the stack starts 200 bytes into its data area
and is `supervisor_stack_size` (`+0x28`) long.

**Deferred printing.**  `deferred_vprintf` formats into
`deferred_text` at `deferred_end`, and `deferred_flush`
prints from `deferred_start`.

**Others.**  `*IDN?` prints `idn_model` and `idn_serial` (18
bytes each) and `idn_suffix` after
`3543B-`: `3543B-A` on the bench (`../bench.md`).  The FPGA's shadow
registers are the firmware's own `fconf_regs`, four of
them: "old_addr, fconf_regs[1] = %x" is `fpga_read`, which
puts a register number in `fconf_regs[1]`'s address bits to read it.
`fpga_bit_table` gives each bit `fpga_set_bit` takes its
register and mask, and each of its six entries an `is_flag` byte:
`fpga_fields_to_registers` sets a flag's mask for a nonzero value and
ORs any other's value in.  Entry 4 is `fconf_regs[1]`'s address bits,
`0xf8`, which `fpga_read` uses, and entry 5 `fconf_regs[3]`'s low two,
which `counter_set_sync` sets.  The time-interval counter's routines are each
given `interval_reading` and `counter_configuration`:
`counter_arm` reloads `fconf_regs` from the
configuration's first four bytes and re-arms the FPGA;
`counter_calibrate` runs `interpolator_calibrate` and keeps
`reading_low` and the spread at the configuration's `+0x18` and
`+0x1c`; `counter_read` is `interval.md`'s "One reading",
the interpolator's part `(interpolator_read() - +0x18) / +0x1c` and
the calibration double the configuration's `+4`.  `interval_next_reading`
is `interval_wait_reading`, then `interval_rearm`.

"mask angle ack failure: %02X" and eight like it print `gps_ack_code`;
"Unable to initialize drtR: %X" and the like print the
error code `psos_send_x` returns, not anything the token holds.
`fine_y0`, `pll.fine_index` and `pll.fine_d` are fine
acquisition's "y0", "i" and "d" (`loop.md`), and `fine_x0`
its "x0", in "i= %d, ti= %.1f, y0= %.2e, x0= %.2e".
`fine` fits a line to its readings by least squares, `d`
the time interval and `i` its index: state 5 adds to `fine_sum_i`,
`fine_sum_i_squared`, `fine_sum_ti` and `fine_sum_i_ti` (`0x102144` to
`0x102150`), makes `y0` `(Σi Σd - i Σid) / ((Σi)² - i Σi²)`, the
slope, and `x0` `(Σd - y0 Σi) / i`, the intercept, and keeps the
largest `|d|` in `fine_ti_max`.  State 6 refuses a fit
whose line misses the first reading by over 3e-7 ("Bad TI in frequency
measurement"), and the EFC moves by `y0` times
`efc_gains.reciprocal_fine`.

## What the words name

A console word or SCPI handler that does little but call one unnamed
function names it.  The ADC words print what they read, so each reading
is named for its word: `read_adc_temp` (channel 0 × 0.273,
"Temperature: %f", also `:DIAG:TEMP?`), `read_adc_5v` (channel
4 × 0.0242), `read_adc_p15v` (channel 2 × 0.0763),
`read_adc_m15v`, `read_adc_oven` and `read_adc_doven` (channels
6, 5 and 1 against channel 4) and
`read_adc_ant_curr` (channel 3 × 250/255).
`:DIAG:ROSC:CURR?` calls `read_adc_osc_curr`, whose body
is `read_adc_ant_curr`'s.  Each returns a float in D0.

The others:

| Function | Called by | What it does |
| -------- | --------- | ------------ |
| `hdac_write` | `hdac_write` | a value into one of six HDAC channels, through `hdac_set` |
| `hdac_write_all` | `hdac_all` | six 6-bit values, two to a word, into `hdac_shadow`, written to device 2 |
| `efc_write` | `efc_write` | the EFC to device 7, then a strobe at `0x306000` |
| `qspi_write`, `qspi_read` | the two above | `psos_io_write` and `_read` to device `0x100` \| n |
| `status_read_event`, `status_read_condition` | the `STATus` `EVENt?` and `CONDition?` queries, `*ESR?`, `*STB?` | a status register's event or condition |
| `os_process_report`, `os_memory_report` | `:DIAG:OS:PROC?`, `:DIAG:OS:MEM?` | the task and memory reports |
| `psos_debug_output` | `debug_psos`, `:DIAG:SYST:DOUT` | |
| `eeprom_write_byte` | `wr_eeprom` | writes a byte and polls until it reads back, five tries |
| `clear_nv`, `clear_gps_debug` | `clear_nv`, `clr_gps_debug` | the latter clears `gps_counts` and the last command |
| `sync_request` | `clk_synch`, `sync_imm` | stores a mode and a time and sets two states to 2 |
| `pll_mode` | `:SOUR:ROSC:HOLD:DUR?`, `HOLD:INIT` | the status screen's mode accessor (`../screen-format-strings.md`, "Mode suffixes"), from `pll.stage` and `pll.manual` |
| `log_count` | "Log status: %-3d entries" | `log_entry_count`; full past 31 |
| `pps_init`, `set_timedate` | "Pps_init error %#04x", "set_timedate error: %2X" | the firmware's own names |
| `gps_seconds` | the T1 time code's `#H%08X` | seconds since 1980 from a packed date and time |
| `leap_gps_time` | `:PTIM:LEAP:GPST?` | |
| `get_clock_date`, `get_clock_time` | the T2 time code | `clock.date`, `clock.time` |
| `get_gps_date`, `get_gps_time` | the T1 time code | `clock.gps_date` (`0x1009d6`), `clock.gps_time` (`0x1009d2`) |
| `day_of_year` | the es message's `%03d` | |
| `exception_name` | an exception's "%s: %s" | "Oooh! That tickles. I don't know that vector." past 0xe8 |

<!-- address_tables.py read_adc_temp read_adc_5v read_adc_p15v read_adc_m15v read_adc_oven read_adc_doven read_adc_ant_curr read_adc_osc_curr hdac_write hdac_write_all hdac_shadow efc_write qspi_write qspi_read status_read_event status_read_condition os_process_report os_memory_report psos_debug_output eeprom_write_byte clear_nv clear_gps_debug sync_request pll_mode log_count log_entry_count pps_init set_timedate gps_seconds leap_gps_time get_clock_date get_clock_time get_gps_date get_gps_time day_of_year exception_name -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `read_adc_temp` | -- | -- | `0x1f010` | -- | `0x1f308` | -- | -- | -- |
| `read_adc_5v` | -- | -- | `0x1f036` | -- | `0x1f32e` | -- | -- | -- |
| `read_adc_p15v` | -- | -- | `0x1f10e` | -- | `0x1f406` | -- | -- | -- |
| `read_adc_m15v` | -- | -- | `0x1f136` | -- | `0x1f42e` | -- | -- | -- |
| `read_adc_oven` | -- | -- | `0x1f0b6` | -- | `0x1f3ae` | -- | -- | -- |
| `read_adc_doven` | -- | -- | `0x1f05e` | -- | `0x1f356` | -- | -- | -- |
| `read_adc_ant_curr` | -- | -- | `0x1f1c2` | -- | `0x1f4ba` | -- | -- | -- |
| `read_adc_osc_curr` | -- | -- | `0x1f18e` | -- | `0x1f486` | -- | -- | -- |
| `hdac_write` | `0x1f150` | `0x2da48` | `0x1f1f6` | `0x1f54e` | `0x1f4ee` | `0x2fa2a` | `0x2e414` | -- |
| `hdac_write_all` | `0x1f21e` | `0x2db16` | `0x1f2c4` | `0x1f61c` | `0x1f5bc` | `0x2faf8` | `0x2e4e2` | -- |
| `hdac_shadow` | `0x103470` | `0x103da6` | `0x10311c` | `0x10410e` | `0x10314a` | `0x103cbc` | `0x1036aa` | -- |
| `efc_write` | `0x1f2a8` | `0x2dba0` | `0x1f34e` | `0x1f6a6` | `0x1f646` | `0x2fb82` | `0x2e56c` | `0x2e67c` |
| `qspi_write` | `0x1f8ca` | `0x2f15c` | `0x1f990` | `0x20bf8` | `0x20acc` | `0x3125a` | `0x2fb6c` | `0x2fb98` |
| `qspi_read` | `0x1f8ea` | `0x2f17c` | `0x1f9b0` | `0x20c18` | `0x20aec` | `0x3127a` | `0x2fb8c` | `0x2fbb8` |
| `status_read_event` | `0x2770a` | `0x3701a` | `0x2737a` | `0x28b38` | `0x284b6` | `0x3a98a` | `0x37954` | `0x37f94` |
| `status_read_condition` | `0x2779c` | `0x370ac` | `0x273ca` | `0x28bca` | `0x28506` | `0x3aa1c` | `0x379e6` | `0x38026` |
| `os_process_report` | `0x16aa6` | `0x26b3a` | `0x16754` | `0x16daa` | `0x16a4c` | `0x270b8` | `0x26bf0` | `0x26a44` |
| `os_memory_report` | `0x16b28` | `0x26bbc` | `0x167d6` | `0x16e2c` | `0x16ace` | `0x2714a` | `0x26c72` | `0x26ac6` |
| `psos_debug_output` | `0x16eb4` | `0x26f48` | `0x16b62` | `0x171b8` | `0x16e5a` | `0x274f6` | `0x26ffe` | `0x26e52` |
| `eeprom_write_byte` | `0x31018` | `0x411e6` | `0x2ffb0` | `0x32e60` | `0x31128` | `0x45608` | `0x408fe` | `0x41de8` |
| `clear_nv` | `0x32784` | `0x42a7a` | `0x3161e` | `0x346ea` | `0x3281a` | `0x46ee6` | `0x4206a` | `0x435fc` |
| `clear_gps_debug` | `0x4d40a` | `0x53918` | `0x4c8d6` | `0x4eaf8` | `0x4c918` | `0x58b5e` | `0x515da` | `0x53512` |
| `sync_request` | `0x40af2` | `0x44a66` | `0x40a64` | `0x40aaa` | `0x40a64` | `0x495c4` | `0x443a0` | `0x4555a` |
| `pll_mode` | `0x45d44` | `0x4acee` | `0x45ba8` | `0x4660c` | `0x45b70` | `0x4f3d6` | `0x495a8` | `0x4b0b0` |
| `log_count` | `0x330fa` | `0x43428` | `0x31ef2` | `0x35064` | `0x330ee` | `0x47864` | `0x429e0` | `0x43f76` |
| `log_entry_count` | `0x1022a2` | `0x1029e0` | `0x101f88` | `0x102a42` | `0x101f8e` | `0x10267e` | `0x102658` | `0x1024dc` |
| `pps_init` | `0x12fd2` | `0x22fb2` | `0x12e24` | `0x12f76` | `0x12e24` | `0x22fc6` | `0x22f2e` | `0x22fb6` |
| `set_timedate` | `0x13ae6` | `0x23b64` | `0x137d8` | `0x13ab4` | `0x137d8` | `0x23ade` | `0x238fa` | `0x23a72` |
| `gps_seconds` | `0x111fe` | `0x21200` | `0x111cc` | `0x111fe` | `0x111cc` | `0x211f2` | `0x211d8` | `0x211fe` |
| `leap_gps_time` | `0x1130e` | `0x21310` | `0x11284` | `0x1130e` | `0x11284` | `0x21302` | `0x21290` | `0x2130e` |
| `get_clock_date` | `0x139e4` | `0x23a62` | `0x136d6` | `0x139b2` | `0x136d6` | `0x239dc` | `0x237f8` | `0x23970` |
| `get_clock_time` | `0x139ec` | `0x23a6a` | `0x136de` | `0x139ba` | `0x136de` | `0x239e4` | `0x23800` | `0x23978` |
| `get_gps_date` | `0x139f4` | `0x23a72` | `0x136e6` | `0x139c2` | `0x136e6` | `0x239ec` | `0x23808` | `0x23980` |
| `get_gps_time` | `0x139fc` | `0x23a7a` | `0x136ee` | `0x139ca` | `0x136ee` | `0x239f4` | `0x23810` | `0x23988` |
| `day_of_year` | `0x10e0a` | `0x20e0c` | `0x10de4` | `0x10e0a` | `0x10de4` | `0x20e0a` | `0x20de4` | `0x20e0a` |
| `exception_name` | `0x11b70` | `0x21ba2` | `0x11a2a` | `0x11b78` | `0x11a2a` | `0x21b64` | `0x21af2` | `0x21b70` |
<!-- end address_tables.py -->

## The interpolator calibration

`interpolator_calibrate` is the time-interval counter's
interpolator calibration that `ovens.md` ("What `hdac` is not")
describes in the Z3816A.  It is given an `interpolator_calibration`,
9 bytes, at `interpolator_calibration_state`, or a copy on
one caller's stack:

| Offset | Field | Shown by |
| ------ | ----- | -------- |
| `+0` | `initialized` | set the first time, with both DACs at `0x1f` |
| `+1` | `calibrated` | set when the readings fit |
| `+2`, `+3` | `hdac_2`, `hdac_3` | written to HDAC channels 2 and 3 (`hdac_set`), stepped until they fit |
| `+4` | `result_valid` | set when a result is kept |
| `+5`, `+6` | `result_hdac_2`, `result_hdac_3` | `+2` and `+3` copied when the spread is 200, or 199 or 201 |
| `+7`, `+8` | `reading_low`, `reading_high` | `interpolator_measure(0)`, wanted 1 to 25, and `(1)`, wanted 201 to 225 |

`interpolator_measure` pulses the FPGA bits for one
measurement and returns `interpolator_read`, the complement
of FPGA register `0x10`.

<!-- address_tables.py interpolator_calibrate interpolator_calibration_state interpolator_measure interpolator_read -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `interpolator_calibrate` | `0x40248` | `0x452ea` | `0x40248` | `0x40248` | `0x40248` | `0x48d4e` | `0x43b56` | -- |
| `interpolator_calibration_state` | `0x1022e0` | `0x102a20` | `0x101fc6` | `0x102a82` | `0x101fce` | `0x1026ca` | `0x102698` | -- |
| `interpolator_measure` | `0x40030` | `0x450d2` | `0x40030` | `0x40030` | `0x40030` | `0x48b36` | `0x4393e` | -- |
| `interpolator_read` | `0x40ce4` | `0x44c58` | `0x40c56` | `0x40c9c` | `0x40c56` | `0x497b6` | `0x44592` | `0x4574c` |
<!-- end address_tables.py -->

## The NV settings

The settings the SCPI setters keep, `nv_settings` (`0xc5`
bytes, `nv_settings_fields`), are saved to the EEPROM as
the "NV register", whose slots, packing and checks are
[`storage.md`](storage.md)'s ("The NV register"); `nv_restore`
copies `nv_settings_defaults`, as many bytes, over them when neither
slot is good.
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

**Read** from the image's code and bytes, but where marked.  The
record, its packing and its selection are [`storage.md`](storage.md)'s
("The NV register").  The Z3817A's packs, into 36 longs, the values of
its 23 numeric descriptors (the loop's bound `0x17`) and then its 19
setting descriptors (`0x13`), each at a fixed place, given below as the
long's offset in the record and the value's top bit; the last values
fall in the long at `+0x64`, so `+0x68` to `+0x9f` are always `0xff`.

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
| `+0x02` | `elevation_mask` | `int32_t` | `:GPS:EMANgle` (`scpi_param_SOURce_GPSystem_EMANgle`) | 1.1 | 7 | `+0x10`.19 | 10 | degrees |
| `+0x06` | `antenna_delay` | `int32_t` | `:GPS:ADELay` (`scpi_param_SOURce_GPSystem_ADELay`) | 1.2 | 20 | `+0x14`.31 | 0 | ns: the query multiplies by 1e-9 (`0x3d0a0`) |
| `+0x0a` | `douglas_duration` | `int32_t` | `:DOUGlas:DURation` (`scpi_param_DOUGlas_DURation`) | 1.3 | 20 | `+0x18`.31 | 7200 | s (inferred) |
| `+0x0e` | `douglas_duration_infinite` | `uint8_t` | `:DOUGlas:DURation INFinity` (`scpi_param_DOUGlas_DURation_INFinity`) | 2.9 | 1 | `+0x64`.21 | 0 | |
| `+0x0f` | `tracking_log` | `uint8_t` | `:DIAG:GPS:TRACking:LOG` (`scpi_param_DIAGnostic_GPSystem_TRACking_LOG`) | 2.17 | 1 | `+0x64`.12 | 0 | |
| `+0x10` | `questionable_hysteresis` | `int32_t` | `:DIAG:REF:GPS:QUES:HYSTeresis` (`scpi_param_DIAGnostic_REFerence_GPSystem_QUEStionable_HYSTeresis`) | 1.21 | 10 | `+0x60`.14 | 60 | open |
| `+0x14` | `external_questionable_hysteresis` | `int32_t` | none: only the table refers to its descriptor (`nv_param_external_questionable_hysteresis`); `gps_init` passes it to `ext_reference_hysteresis_set` (`0x51926`), reading it at `0x52a54` | 1.22 | 4 | `+0x60`.4 | 0 | open |
| `+0x18` | `holdover_status_threshold` | `int32_t` | `:ROSC:HOLD:DUR:STAT:THR` (`scpi_param_SOURce_ROSCillator_HOLDover_DURation_STATus_THR`) | 1.10 | 22 | `+0x38`.31 | 86400 | s (inferred) |
| `+0x1c` | `limit_threshold` | `float` | `:ROSC:LIMit:THReshold` (`scpi_param_SOURce_ROSCillator_LIMit_THReshold`) | 1.8 | 32 | `+0x30`.31 | 1.0e-5 | open |
| `+0x20` | `holdover_limit_threshold` | `float` | `:ROSC:HOLD:LIMit:THReshold` (`scpi_param_SOURce_ROSCillator_HOLDover_LIMit_THReshold`; its setter `0x407c4`) | 1.9 | 32 | `+0x34`.31 | 1.0e-6 | open |
| `+0x24` | `holdover_limit_state` | `holdover_limit_setting` | `:ROSC:HOLD:LIMit:STATe` (`scpi_param_SOURce_ROSCillator_HOLDover_LIMit_STATe`) | 2.6 | 1 | `+0x64`.24 | 0, `HOLDOVER_LIMIT_ON` | |
| `+0x25` | `douglas_state` | `uint8_t` | `:DOUGlas:STATe` (`scpi_param_DOUGlas_STATe`) | 2.2 | 1 | `+0x64`.30 | 0 | |
| `+0x26` | `position[3]` | `int32_t[3]` | `:GPS:POSition` (`scpi_param_SOURce_GPSystem_POSition`) | 1.6 | 32, 32, -24 | `+0x20`.31, `+0x24`.31, `+0x28`.31 | 0, 0, 0 | mas, mas, cm |
| `+0x32` | `ignored_satellites` | `uint32_t` | `:GPS:SAT:TRAC:IGNore` (`scpi_param_SOURce_GPSystem_SATellite_TRACking_IGNore`) | 1.7 | 32 | `+0x2c`.31 | 0 | |
| `+0x36` | `time_zone[2]` | `int32_t[2]` | `:PTIMe:TZONe` (`scpi_param_SOURce_PTIMe_TZONe`) | 1.0 | -5, -7 | `+0x10`.31, `+0x10`.26 | 0, 0 | hours, minutes |
| `+0x3e` | `prediction_duration` | `int32_t` | `:KENneth:PREDicted:DURation` (`scpi_param_KENneth_PREDicted_DURation`) | 1.11 | 20 | `+0x3c`.31 | 86400 | s (inferred) |
| `+0x42` | `leap_date` | `uint32_t` | none: only the table refers to its descriptor (`nv_param_leap_date`) | 1.5 | 28 | `+0x1c`.31 | `0x07ca0101`, 1994-01-01, as `leap_settings_clear` leaves it (`0x4b8ee`) | year `<< 16 \|` month `<< 8 \|` day |
| `+0x46` | `leap_minute_length` | `int32_t` | none (`nv_param_leap_minute_length`) | 1.4 | 6 | `+0x18`.11 | 60 | s |
| `+0x4a` | `leap_pending` | `uint8_t` | none (`nv_param_leap_pending`) | 2.4 | 1 | `+0x64`.28 | 0 | |
| `+0x4b` | `raim_state[2]` | `uint8_t[2]` | `:DIAG:GPS:POS:HOLD:RAIM:STATe` (`scpi_param_DIAGnostic_GPSystem_POSition_HOLD_RAIM_STATe`) | 2.15 | 1, 1 | `+0x64`.15, `+0x64`.14 | 1, 0 | |
| `+0x4d` | `pad_4d` | `uint8_t` | none | | | | 0 | |
| `+0x4e` | `raim_threshold[2]` | `int32_t[2]` | `:DIAG:GPS:POS:HOLD:RAIM:THR` (`scpi_param_DIAGnostic_GPSystem_POSition_HOLD_RAIM_THReshold`) | 1.19 | 16, 16 | `+0x5c`.31, `+0x5c`.15 | 10, 20 | |
| `+0x56` | `holdover_measurement_threshold` | `int32_t` | `:ROSC:HOLD:DUR:MEAS:THR` (`scpi_param_SOURce_ROSCillator_HOLDover_DURation_MEASurement_THReshold`) | 1.20 | 17 | `+0x60`.31 | 25200 | s (inferred) |
| `+0x5a` | `status_enable[7]` | `uint32_t[7]` | `*ESE`, `*SRE`, `:STATus ... ENABle` (`scpi_param_STATus_ENABle`) | 1.12 | 8, 8, 7, 2, 3, 4, 15 | `+0x3c`.11, `+0x40`.31, `+0x40`.23, `+0x40`.16, `+0x40`.14, `+0x40`.11, `+0x44`.31 | 136, 0, 36, 3, 7, 8, 32735 | masks |
| `+0x76` | `status_positive_transition[5]` | `uint32_t[5]` | `:STATus ... PTRansition` (`scpi_param_STATus_PTRansition`) | 1.13 | 7, 2, 3, 4, 15 | `+0x44`.16, `+0x44`.9, `+0x44`.7, `+0x44`.4, `+0x48`.31 | 127, 2, 7, 15, 29663 | masks |
| `+0x8a` | `status_negative_transition[5]` | `uint32_t[5]` | `:STATus ... NTRansition` (`scpi_param_STATus_NTRansition`) | 1.14 | 7, 2, 3, 4, 15 | `+0x48`.16, `+0x48`.9, `+0x48`.7, `+0x48`.4, `+0x4c`.31 | 0, 0, 0, 0, 0 | masks |
| `+0x9e` | `log_wrap` | `uint8_t` | `:DIAG:LOG:WRAP` (`scpi_param_DIAGnostic_LOG_WRAP`) | 2.18 | 1 | `+0x64`.11 | 1 | |
| `+0x9f` | `questionable_user` | `uint8_t` | `:STAT:QUES:...:USER` (`scpi_param_STATus_QUEStionable_USER`) | 2.8 | 1 | `+0x64`.22 | 0 | |
| `+0xa0` | `serial_restricted` | `uint8_t` | `:DIAG:SER1:RESTricted` (`scpi_param_DIAGnostic_SER1_RESTricted`) | 2.14 | 1 | `+0x64`.16 | 1 | |
| `+0xa1` | `pulse_state` | `uint8_t` | `:PULSe:CONTinuous:STATe` (`scpi_param_SOURce_PULSe_CONTinuous_STATe`) | 2.12 | 1 | `+0x64`.18 | 0 | |
| `+0xa2` | `pulse_period` | `int32_t` | `:PULSe:CONTinuous:PERiod` (`scpi_param_SOURce_PULSe_CONTinuous_PERiod`) | 1.15 | 26 | `+0x50`.31 | 1 | |
| `+0xa6` | `pulse_start_time[3]` | `int32_t[3]` | `:PULSe:STARt:TIME` (`scpi_param_SOURce_PULSe_STARt_TIME`) | 1.16 | 5, 6, 6 | `+0x50`.5, `+0x54`.31, `+0x54`.25 | 0, 0, 0 | hour, minute, second |
| `+0xb2` | `pulse_start_date[3]` | `int32_t[3]` | `:PULSe:STARt:DATE` (`scpi_param_SOURce_PULSe_STARt_DATE`) | 1.17 | 12, 4, 5 | `+0x54`.19, `+0x54`.7, `+0x58`.31 | 1994, 1, 1 | year, month, day |
| `+0xbe` | `field_be` | `int32_t` | none: only the table refers to its descriptor (`nv_param_field_be`, 0 to 50000) | 1.18 | 16 | `+0x58`.26 | 0 | |
| `+0xc2` | `output_state` | `uint8_t` | `:OUTPut:STATe` (`scpi_param_OUTPut_STATe`) | 2.11 | 1 | `+0x64`.19 | 0 | |
| `+0xc3` | `format_data` | `data_format` | `:FORMat:DATA` (`scpi_param_FORMat_DATA`) | 2.13 | 1 | `+0x64`.17 | 0 | |
| `+0xc4` | `memory_save` | `uint8_t` | `:ROBin:MEMory:SAVE` (`scpi_param_ROBin_MEMory_SAVE`) | 2.10 | 1 | `+0x64`.20 | 0 | |
| `+0xc5` | `antenna_current_alarm` | `uint8_t` | `:DIAG:GPS:ACURrent:ALARm` (`scpi_param_DIAGnostic_GPSystem_ACURrent_ALARm`) | 2.16 | 1 | `+0x64`.13 | 1 | |
| `+0xc6` | `douglas_state_powerup` | `uint8_t` | `:DOUGlas:STATe:POWerup` (`scpi_param_DOUGlas_STATe_POWerup`) | 2.7 | 1 | `+0x64`.23 | 1 | |
| `+0xc7` | `tcode_format` | `timecode_format` | `:PTIMe:TCODe:FORMat` (`scpi_param_SOURce_PTIMe_TCODe_FORMat`; its setter `0x3edc6`; at most 5) | 2.5 | 3 | `+0x64`.27 | 2, `TIMECODE_T2` | |
| `+0xc8` | `gps_utc` | `uint8_t` | `:DIAG:GPS:UTC` (`scpi_param_DIAGnostic_GPSystem_UTC`) | 2.3 | 1 | `+0x64`.29 | 1 | |
| `+0xc9` | `pforth_at_startup` | `uint8_t` | `:DIAG:SYSTem:PSTartup` (`scpi_param_DIAGnostic_SYSTem_PSTartup`) | 2.0 | 1 | `+0x60`.0 | 0 | |
| `+0xca` | `debug_output` | `uint8_t` | `:DIAG:SYSTem:DOUTput` (`scpi_param_DIAGnostic_SYSTem_DOUTput`) | 2.1 | 1 | `+0x64`.31 | 0 | |

The units marked inferred are the commands' ranges read as seconds
(`:DOUGlas:DURation` 600 to 864000), not traced through a handler.
`position`'s and `time_zone`'s are the Z3805A's (above).

*Against the others.*  The Z3805A 3543B's settings are `0xc5` bytes
(above); the 58503A 3704's and the Z3815A 4010's
([`records/firmware-z3815a-4010-waves.md`](../records/firmware-z3815a-4010-waves.md))
are `0xcb` and `0xcf` (their `check-layout.c`); their records are
`storage.md`'s, "The NV register".  The Z3817A's settings are the 58503A's with
`log_wrap` at `+0x9e`, where the 58503A's `questionable_user` is, its
`questionable_user`, `serial_restricted` and `pulse_state` a byte
further in, over the 58503A's `pad_a1`; equally they are the Z3815A's
without `active_holdover_threshold` (the Z3815A's `+0x1c`), so that from
`limit_threshold` on each field is four bytes nearer than the Z3815A's.
As in the 58503A, nothing sets `external_questionable_hysteresis`
(the 58503A's `external_questionable_hysteresis`), which the Z3815A's
`:DIAGnostic:REFerence:EXTernal:QUEStionable:HYSTeresis` sets.

<!-- address_tables.py nv_settings nv_settings_defaults nv_numeric_params nv_setting_params nv_restore scpi_param_SOURce_GPSystem_EMANgle scpi_param_SOURce_GPSystem_ADELay scpi_param_DOUGlas_DURation scpi_param_DOUGlas_DURation_INFinity scpi_param_DIAGnostic_GPSystem_TRACking_LOG scpi_param_DIAGnostic_REFerence_GPSystem_QUEStionable_HYSTeresis nv_param_external_questionable_hysteresis scpi_param_SOURce_ROSCillator_HOLDover_DURation_STATus_THR scpi_param_SOURce_ROSCillator_LIMit_THReshold scpi_param_SOURce_ROSCillator_HOLDover_LIMit_THReshold scpi_param_SOURce_ROSCillator_HOLDover_LIMit_STATe scpi_param_DOUGlas_STATe scpi_param_SOURce_GPSystem_POSition scpi_param_SOURce_GPSystem_SATellite_TRACking_IGNore scpi_param_SOURce_PTIMe_TZONe scpi_param_KENneth_PREDicted_DURation nv_param_leap_date leap_settings_clear nv_param_leap_minute_length nv_param_leap_pending scpi_param_DIAGnostic_GPSystem_POSition_HOLD_RAIM_STATe scpi_param_DIAGnostic_GPSystem_POSition_HOLD_RAIM_THReshold scpi_param_SOURce_ROSCillator_HOLDover_DURation_MEASurement_THReshold scpi_param_STATus_ENABle scpi_param_STATus_PTRansition scpi_param_STATus_NTRansition scpi_param_DIAGnostic_LOG_WRAP scpi_param_STATus_QUEStionable_USER scpi_param_DIAGnostic_SER1_RESTricted scpi_param_SOURce_PULSe_CONTinuous_STATe scpi_param_SOURce_PULSe_CONTinuous_PERiod scpi_param_SOURce_PULSe_STARt_TIME scpi_param_SOURce_PULSe_STARt_DATE nv_param_field_be scpi_param_OUTPut_STATe scpi_param_FORMat_DATA scpi_param_ROBin_MEMory_SAVE scpi_param_DIAGnostic_GPSystem_ACURrent_ALARm scpi_param_DOUGlas_STATe_POWerup scpi_param_SOURce_PTIMe_TCODe_FORMat scpi_param_DIAGnostic_GPSystem_UTC scpi_param_DIAGnostic_SYSTem_PSTartup scpi_param_DIAGnostic_SYSTem_DOUTput -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `nv_settings` | `0x10219c` | `0x1028d6` | `0x101e88` | `0x102938` | `0x101e8a` | `0x102570` | `0x10254e` | `0x1023d2` |
| `nv_settings_defaults` | -- | `0x407d2` | `0x2f860` | `0x323c2` | `0x30966` | `0x44cb8` | `0x4018e` | `0x4146e` |
| `nv_numeric_params` | `0x32d62` | `0x4308a` | `0x31b62` | `0x34cc8` | `0x32d5e` | `0x474c4` | `0x42648` | `0x43bda` |
| `nv_setting_params` | `0x32dbe` | `0x430e6` | `0x31bb6` | `0x34d24` | `0x32db2` | `0x47524` | `0x426a4` | `0x43c36` |
| `nv_restore` | `0x32796` | `0x42a8c` | `0x31630` | `0x346fc` | `0x3282c` | `0x46ef8` | `0x4207c` | `0x4360e` |
| `scpi_param_SOURce_GPSystem_EMANgle` | `0x33bd8` | `0x44130` | `0x32ce2` | `0x35e36` | `0x33f56` | `0x485ba` | `0x433de` | `0x44c60` |
| `scpi_param_SOURce_GPSystem_ADELay` | `0x33c16` | `0x4416e` | `0x32d20` | `0x35e74` | `0x33f94` | `0x485f8` | `0x4341c` | `0x44c9e` |
| `scpi_param_DOUGlas_DURation` | `0x33b5c` | `0x440b4` | `0x32c66` | `0x35dba` | `0x33eda` | `0x48500` | `0x43362` | `0x44be4` |
| `scpi_param_DOUGlas_DURation_INFinity` | `0x33f18` | `0x44470` | `0x3300a` | `0x36176` | `0x3427e` | `0x488fa` | `0x4371e` | `0x44fa0` |
| `scpi_param_DIAGnostic_GPSystem_TRACking_LOG` | `0x340ec` | `0x44644` | -- | `0x3634a` | -- | `0x48ace` | `0x438f2` | `0x45174` |
| `scpi_param_DIAGnostic_REFerence_GPSystem_QUEStionable_HYSTeresis` | `0x34082` | `0x445da` | -- | `0x362e0` | -- | `0x48a64` | `0x43888` | `0x4510a` |
| `nv_param_external_questionable_hysteresis` | -- | -- | -- | -- | -- | -- | -- | `0x45148` |
| `scpi_param_SOURce_ROSCillator_HOLDover_DURation_STATus_THR` | `0x33b9a` | `0x440f2` | -- | `0x35df8` | -- | `0x4853e` | `0x433a0` | `0x44c22` |
| `scpi_param_SOURce_ROSCillator_LIMit_THReshold` | `0x33aa6` | `0x43dc0` | `0x32bac` | `0x35ac6` | `0x33e20` | `0x48284` | `0x432ac` | `0x448e0` |
| `scpi_param_SOURce_ROSCillator_HOLDover_LIMit_THReshold` | `0x33ae2` | `0x43dfc` | `0x32bea` | `0x35b02` | `0x33e5e` | `0x482c0` | `0x432e8` | `0x4491c` |
| `scpi_param_SOURce_ROSCillator_HOLDover_LIMit_STATe` | `0x33a5e` | `0x43d78` | `0x32b60` | `0x35a7e` | `0x33dd4` | `0x4823c` | `0x43264` | `0x44898` |
| `scpi_param_DOUGlas_STATe` | `0x33a0a` | `0x43d22` | `0x32ae8` | `0x35a2a` | `0x33d5c` | `0x481e8` | `0x43210` | `0x44844` |
| `scpi_param_SOURce_GPSystem_POSition` | `0x33e32` | `0x4438a` | `0x32f04` | `0x36090` | `0x34178` | `0x48814` | `0x43638` | `0x44eba` |
| `scpi_param_SOURce_GPSystem_SATellite_TRACking_IGNore` | `0x33cca` | `0x44222` | `0x32d9c` | `0x35f28` | `0x34010` | `0x486ac` | `0x434d0` | `0x44d52` |
| `scpi_param_SOURce_PTIMe_TZONe` | `0x33d18` | `0x44270` | `0x32dea` | `0x35f76` | `0x3405e` | `0x486fa` | `0x4351e` | `0x44da0` |
| `scpi_param_KENneth_PREDicted_DURation` | `0x33d56` | `0x442ae` | `0x32e28` | `0x35fb4` | `0x3409c` | `0x48738` | `0x4355c` | `0x44dde` |
| `nv_param_leap_date` | -- | -- | `0x32e66` | -- | `0x340da` | -- | -- | `0x44e1c` |
| `leap_settings_clear` | `0x46572` | `0x4b616` | `0x463b2` | `0x46ee8` | `0x4637a` | `0x4fcb0` | `0x49db4` | `0x4b8e0` |
| `nv_param_leap_minute_length` | -- | -- | `0x32ea4` | -- | `0x34118` | -- | -- | `0x44e5a` |
| `nv_param_leap_pending` | -- | -- | `0x32b42` | -- | `0x33db6` | -- | -- | `0x4487c` |
| `scpi_param_DIAGnostic_GPSystem_POSition_HOLD_RAIM_STATe` | `0x33f8a` | `0x444e2` | `0x33046` | `0x361e8` | `0x342ba` | `0x4896c` | `0x43790` | `0x45012` |
| `scpi_param_DIAGnostic_GPSystem_POSition_HOLD_RAIM_THReshold` | `0x33fc8` | `0x44520` | `0x33084` | `0x36226` | `0x342f8` | `0x489aa` | `0x437ce` | `0x45050` |
| `scpi_param_SOURce_ROSCillator_HOLDover_DURation_MEASurement_THReshold` | `0x34006` | `0x4455e` | `0x330c2` | `0x36264` | `0x34336` | `0x489e8` | `0x4380c` | `0x4508e` |
| `scpi_param_STATus_ENABle` | `0x3386c` | `0x43b84` | `0x3293a` | `0x3588c` | `0x33bae` | `0x4804a` | `0x43072` | `0x446a6` |
| `scpi_param_STATus_PTRansition` | `0x338ee` | `0x43c06` | `0x329bc` | `0x3590e` | `0x33c30` | `0x480cc` | `0x430f4` | `0x44728` |
| `scpi_param_STATus_NTRansition` | `0x3391a` | `0x43c32` | `0x329e8` | `0x3593a` | `0x33c5c` | `0x480f8` | `0x43120` | `0x44754` |
| `scpi_param_DIAGnostic_LOG_WRAP` | -- | `0x44660` | -- | `0x36366` | -- | `0x48aea` | -- | `0x45190` |
| `scpi_param_STATus_QUEStionable_USER` | `0x337d8` | `0x43af0` | `0x328a6` | `0x357f8` | `0x33b1a` | `0x47fb6` | `0x42fde` | `0x44612` |
| `scpi_param_DIAGnostic_SER1_RESTricted` | `0x33f34` | `0x4448c` | `0x33028` | `0x36192` | `0x3429c` | `0x48916` | `0x4373a` | `0x44fbc` |
| `scpi_param_SOURce_PULSe_CONTinuous_STATe` | `0x336be` | `0x43962` | `0x3278a` | `0x3566a` | `0x33986` | `0x47e28` | `0x42e50` | `0x44484` |
| `scpi_param_SOURce_PULSe_CONTinuous_PERiod` | `0x336ec` | `0x43990` | `0x327b8` | `0x35698` | `0x339b4` | `0x47e56` | `0x42e7e` | `0x444b2` |
| `scpi_param_SOURce_PULSe_STARt_TIME` | `0x3374c` | `0x439f0` | `0x32818` | `0x356f8` | `0x33a14` | `0x47eb6` | `0x42ede` | `0x44512` |
| `scpi_param_SOURce_PULSe_STARt_DATE` | `0x337ac` | `0x43a50` | `0x32878` | `0x35758` | `0x33a74` | `0x47f16` | `0x42f3e` | `0x44572` |
| `nv_param_field_be` | -- | -- | -- | -- | -- | -- | -- | `0x450cc` |
| `scpi_param_OUTPut_STATe` | `0x336a2` | `0x43946` | `0x3276c` | `0x3564e` | `0x33968` | -- | `0x42e34` | `0x44468` |
| `scpi_param_FORMat_DATA` | `0x33ede` | `0x44436` | `0x32fb0` | `0x3613c` | `0x34224` | `0x488c0` | `0x436e4` | `0x44f66` |
| `scpi_param_ROBin_MEMory_SAVE` | `0x33efc` | `0x44454` | `0x32fec` | `0x3615a` | `0x34260` | `0x488de` | `0x43702` | `0x44f84` |
| `scpi_param_DIAGnostic_GPSystem_ACURrent_ALARm` | `0x33f6c` | `0x444c4` | -- | `0x361ca` | -- | `0x4894e` | `0x43772` | `0x44ff4` |
| `scpi_param_DOUGlas_STATe_POWerup` | `0x33a7a` | `0x43d94` | `0x32b7e` | `0x35a9a` | `0x33df2` | `0x48258` | `0x43280` | `0x448b4` |
| `scpi_param_SOURce_PTIMe_TCODe_FORMat` | `0x33ec0` | `0x44418` | `0x32f92` | `0x3611e` | `0x34206` | `0x488a2` | `0x436c6` | `0x44f48` |
| `scpi_param_DIAGnostic_GPSystem_UTC` | `0x33a26` | `0x43d40` | `0x32b24` | `0x35a46` | `0x33d98` | `0x48204` | `0x4322c` | `0x44860` |
| `scpi_param_DIAGnostic_SYSTem_PSTartup` | `0x33946` | `0x43c5e` | `0x32a16` | `0x35966` | `0x33c8a` | `0x48124` | `0x4314c` | `0x44780` |
| `scpi_param_DIAGnostic_SYSTem_DOUTput` | `0x33962` | `0x43c7a` | `0x32a34` | `0x35982` | `0x33ca8` | `0x48140` | `0x43168` | `0x4479c` |
<!-- end address_tables.py -->

## The time-interval counter's records

`interval_reading` (`interval_reading_fields`, 13 bytes)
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
as `counter_start_source_request` asks: an `fpga_start_source`,
the count's start source, register 2's bits 2 and 3
(`z3815a-trace.md`, "Register port").

<!-- address_tables.py counter_configuration interval_reading counter_start_source_request -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `counter_configuration` | `0x1022c0` | `0x102a00` | `0x101fa6` | `0x102a62` | `0x101fae` | `0x1026a2` | `0x102678` | `0x1024fc` |
| `interval_reading` | `0x1022ae` | `0x1029ee` | `0x101f94` | `0x102a50` | `0x101f9c` | `0x10268c` | `0x102666` | `0x1024ea` |
| `counter_start_source_request` | -- | -- | -- | -- | -- | `0x494d8` | -- | -- |
<!-- end address_tables.py -->

## The pllc task's SCPI requests

A setter does not store its new value: it sends the descriptor and the
value to the `pllc` exchange, and the loop task takes the request there
(`pll_scpi_receive`) and handles it (`pll_scpi_command`)
with the firmware's own `validate_num` and
`finish_scpi_cmd`, which its messages name ("pll_scpi: validate_num()
-- too many in multiple", "pll_scpi: finish_scpi_cmd() -- unknown
structure type").  The request's descriptor, value index, source and
values are kept in `pll_scpi_param`, `pll_scpi_index`,
`pll_scpi_source` and `pll_scpi_values` (`0x102012` to `0x102020`).
`get_setup_vars` sets `pll_scpi_waiting_task`
to `task_scpi` when the source is 0; when the request is
done `pll_scpi_receive`, `pll_scpi_complete` and
`gps_diag_complete` signal that task event 0x20, which
`request_and_wait` waits for.

The source is a `request_source` (smartclock.h): who asked, and so
whether a failure reaches the status system.  `status_report_from`
reports for `REQUEST_SOURCE_SCPI` (0, every SCPI handler's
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
kernel copies `+0x04` to `+0x17` (`kernel_copy_message`);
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
`validate_num` runs each value through the descriptor's
`validate` into `pll_scpi_validated`.  `finish_scpi_cmd`
switches on the descriptor's `type`: a numeric one's values
are stored through its `value`, its `changed` hook called for each and
its `done` hook once; a setting's byte, `pll_scpi_setting`, is stored
and its `changed` and `done` hooks called; types 2 and 3 store nothing.
It then saves by the descriptor's `flags`: bit 2 calls `nv_save`
(`scpi_param_saved_in_nv`), bit 4 writes the EEPROM record
at `0x400000` (`scpi_param_saved_in_record`).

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
at `pll_scpi_gps_arguments`, four longs it fills by that
request: for `0x28` 1, the RAIM state and the limit, and a last long
of 1.  Both point a `group_cell`
(`+0x22`, `+0x18`) at one of six words by command group,
`scpi_group_cells` (12 bytes, up to `interval_reading`):
`serial_1` `:SYSTem:COMMunicate:SERial1` (`0x33328` on), `sample`
`:SAMPle`, `:GPS:INITial`, `:SYSTem:PRINt` and
`scpi_param_DOUGlas_STATe_request`, `pulse` `:OUTPut:STATe` and
`:PULSe`, `serial_2` `SERial2` (`0x33aa2` on), `status` `:STATus` and
`rest` the others, `0x33c8a` to `0x34374`.  No code reads or writes the
words, so each is a word by their spacing alone.  A double parameter's
descriptor (type 3, `0x33724`) has instead its step there, a
`scpi_double_step` (`0x33718`, 0.001 and `load_double_param`), which only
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
`fconf_regs[3]` (`counter_set_sync`) while counting the
count down.

<!-- address_tables.py pll_scpi_receive pll_scpi_command validate_num finish_scpi_cmd get_setup_vars pll_scpi_waiting_task pll_scpi_complete gps_diag_complete request_and_wait status_report_from kernel_copy_message pll_scpi_validated scpi_param_saved_in_nv scpi_param_saved_in_record pll_scpi_gps_arguments scpi_group_cells load_double_param counter_set_sync nv_save fconf_regs -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `pll_scpi_receive` | `0x4339c` | `0x48270` | `0x4336c` | `0x43b98` | `0x43340` | `0x4c6ba` | `0x46cc8` | `0x48518` |
| `pll_scpi_command` | `0x43322` | `0x481ee` | `0x432e8` | `0x43b1e` | `0x432bc` | `0x4c638` | `0x46c3c` | `0x48496` |
| `validate_num` | `0x42c48` | `0x47ad8` | `0x42c3c` | `0x43400` | `0x42c10` | `0x4bf54` | `0x46560` | `0x47d9a` |
| `finish_scpi_cmd` | `0x430d0` | `0x47f80` | `0x43096` | `0x438ba` | `0x4306a` | `0x4c3dc` | `0x469e0` | `0x48228` |
| `get_setup_vars` | `0x4325a` | `0x4811c` | `0x43220` | `0x43a56` | `0x431f4` | `0x4c566` | `0x46b6a` | `0x483c4` |
| `pll_scpi_waiting_task` | `0x10232a` | `0x102a74` | `0x102010` | `0x102ad6` | `0x102018` | `0x102722` | `0x1026e2` | `0x10255c` |
| `pll_scpi_complete` | `0x43416` | `0x482ea` | `0x433e2` | `0x43c12` | `0x433b6` | `0x4c734` | `0x46d3e` | `0x48592` |
| `gps_diag_complete` | `0x4345c` | `0x48330` | `0x43428` | `0x43c58` | `0x433fc` | `0x4c77a` | `0x46d84` | `0x485d8` |
| `request_and_wait` | `0x29272` | `0x38b96` | `0x28d42` | `0x2a6a4` | `0x29e7e` | `0x3c88a` | `0x394ac` | `0x39aec` |
| `status_report_from` | `0x2bcfa` | `0x3bdee` | `0x2adc4` | `0x2d76a` | `0x2bf00` | `0x3fac2` | `0x3b7d8` | `0x3cc46` |
| `kernel_copy_message` | `0x15706` | `0x2579a` | `0x153b4` | `0x15a0a` | `0x156ac` | `0x25d18` | `0x25850` | `0x256a4` |
| `pll_scpi_validated` | `0x102342` | `0x102a8c` | `0x102028` | `0x102aee` | `0x102030` | `0x10273a` | `0x1026fa` | `0x102574` |
| `scpi_param_saved_in_nv` | `0x43080` | `0x47f30` | `0x43046` | `0x4386a` | `0x4301a` | `0x4c38c` | `0x46990` | `0x481d8` |
| `scpi_param_saved_in_record` | `0x430a8` | `0x47f58` | `0x4306e` | `0x43892` | `0x43042` | `0x4c3b4` | `0x469b8` | `0x48200` |
| `pll_scpi_gps_arguments` | `0x102314` | `0x102a5e` | `0x101ffa` | `0x102ac0` | `0x102002` | `0x10270c` | `0x1026cc` | `0x102546` |
| `scpi_group_cells` | `0x1022a4` | -- | `0x101f8a` | -- | `0x101f90` | `0x102680` | `0x10265a` | -- |
| `load_double_param` | `0x32e42` | `0x4316e` | `0x31c3a` | `0x34dac` | `0x32e36` | `0x475ac` | `0x42728` | `0x43cbe` |
| `counter_set_sync` | `0x40b12` | `0x44a86` | `0x40a84` | `0x40aca` | `0x40a84` | `0x495e4` | `0x443c0` | `0x4557a` |
| `nv_save` | `0x328bc` | `0x42be4` | `0x3173e` | `0x34822` | `0x3293a` | `0x4701e` | `0x421a2` | `0x43734` |
| `fconf_regs` | `0x1022bb` | `0x1029fb` | `0x101fa1` | `0x102a5d` | `0x101fa9` | `0x102699` | `0x102673` | `0x1024f7` |
<!-- end address_tables.py -->

## The DUART's shadows

The 68681's mode, clock-select, auxiliary-control, interrupt-mask,
counter and output-configuration registers cannot be read back, so
the code keeps what it last wrote to each in `duart_shadow`
(`duart_shadow_registers`, 13 bytes, in the order MR1A, MR2A, CSRA,
ACR, IMR, CTUR, CTLR, MR1B, MR2B, CSRB, OPCR), changes the bits it
wants and writes the whole: `duartb_isr` and `drtb_puts` turn channel
B's transmit interrupt on and off through the IMR's at `+4`.  `+0xb`
is the output bits reset, the failed self-tests' lamps (`outputs.md`).
Channel B's serial settings as last applied, its baud, parity, data
bits and stop bits, are at `duartb_applied`.

<!-- address_tables.py duart_shadow duartb_applied -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `duart_shadow` | `0x1031f4` | -- | `0x102ea2` | `0x103e8e` | `0x102ed0` | `0x103a40` | `0x103586` | `0x1035da` |
| `duartb_applied` | `0x1031f0` | -- | `0x102e9e` | `0x103cf8` | `0x102ecc` | `0x103a3c` | -- | -- |
<!-- end address_tables.py -->

## The aging fit's curve

`aging_curve` (`aging_curve_state`, `0x2a` bytes) is the
record `aging_fit` hands each fit routine (`loop.md`, "The
aging fit"): the mode at `+0`; at `+1` the least weight an entry of
`pll.efc_history` needs to be fitted, 2 or 1; the fitted entries'
oldest and newest times and their indexes (`fit_span`,
`+2` to `+0xe`); a, b and c (`+0x12` to `+0x1a`); the step in c
(`+0x1e`) that `fit_log_initial` sets, `fit_log_search`
moves c by and `fit_logarithmic` divides by
10 each pass; the rms (`+0x22`); and HQ (`+0x26`), `fit_quality`'s.
`aging_fit` runs the three-term fit in a second record
on its stack, at fp − 0x7a, and copies its a, b, c and rms over when
it is kept.  `aging_fit_collect` copies a, b and c to
`pll.efc_history`'s `fit_a` to `fit_c` and HQ to
`pll.predicted_uncertainty`.

`linear_regression` takes a 26-byte record,
`regression_record`, which `fit_linear`, `fit_log_initial` and
`fit_log_residuals` keep on their stacks: the weight an entry needs at
`+0`, pointers to the x and y arrays and the weights at `+2`, `+6` and
`+0xa`, and the fitted slope, intercept and rms it writes back at
`+0xe`, `+0x12` and `+0x16`.  Its second argument asks for a slope;
without one the slope is 0 and the intercept the mean of the y the
weight test admits.  `fit_log_search` keeps its last three
values of c and the rms each gave on its stack and hands them to
`fit_three_point` in a `three_point_fit`, which puts a
parabola through them and writes back its vertex; the vertex's x is the
c kept.

<!-- address_tables.py aging_curve aging_fit fit_span fit_log_initial fit_log_search fit_logarithmic fit_quality aging_fit_collect linear_regression fit_three_point pll -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `aging_curve` | `0x1022ea` | `0x102a2a` | `0x101fd0` | `0x102a8c` | `0x101fd8` | `0x1026d4` | `0x1026a2` | `0x102512` |
| `aging_fit` | `0x41870` | `0x4664c` | `0x417f2` | `0x41f00` | `0x417c6` | `0x4aa94` | `0x45116` | `0x468f6` |
| `fit_span` | `0x41dda` | `0x46b82` | `0x41d5c` | `0x42436` | `0x41d30` | `0x4afc6` | `0x45680` | `0x46e28` |
| `fit_log_initial` | `0x41edc` | `0x46c84` | `0x41e5e` | `0x42538` | `0x41e32` | `0x4b064` | `0x45782` | `0x46ec6` |
| `fit_log_search` | `0x41fd4` | `0x46d7c` | `0x41f56` | `0x42630` | `0x41f2a` | `0x4b15c` | `0x4587a` | `0x46fbe` |
| `fit_logarithmic` | `0x41d38` | `0x46ae0` | `0x41cba` | `0x42394` | `0x41c8e` | `0x4af24` | `0x455de` | `0x46d86` |
| `fit_quality` | `0x426ee` | `0x474a0` | `0x42670` | `0x42d54` | `0x42644` | `0x4b884` | `0x45f94` | `0x476e2` |
| `aging_fit_collect` | `0x417e8` | `0x4658c` | `0x4176a` | `0x41e40` | `0x4173e` | `0x4a9d4` | `0x4508e` | `0x46836` |
| `linear_regression` | `0x4243a` | `0x471ec` | `0x423bc` | `0x42aa0` | `0x42390` | `0x4b5d0` | `0x45ce0` | `0x4742e` |
| `fit_three_point` | `0x421d2` | `0x46f7a` | `0x42154` | `0x4282e` | `0x42128` | `0x4b35a` | `0x45a78` | `0x471bc` |
| `pll` | `0x102476` | `0x102bb2` | `0x10215a` | `0x102c14` | `0x102162` | `0x10286e` | `0x10282c` | `0x10269a` |
<!-- end address_tables.py -->

## The loop's steering

`loop_steering` (28 bytes) is `startup_pll`'s and
`pll_normal`'s proportional-integral loop: the integral, each
10-second block's sum and count of valid readings, and the three gains
`pll_normal` computes from `max_loop_time` as it takes over (`loop.md`,
"The update in the Z3805A 3543B").  `holdover_steering` (28
bytes) is the holdover stage's: each block's mean, and the
accumulators `holdover_ti_add` keeps -- the sum, the sum weighted by
each reading's index, the largest magnitude and the count -- from which
`holdover_correction_valid` takes the least-squares slope over ten
readings, `(10·Σix − 45·Σx) / 825`, as an EFC correction, and accepts
it only if the EFC it gives is in range and ten or more readings went
in.

<!-- address_tables.py loop_steering holdover_steering -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `loop_steering` | `0x102370` | `0x102aa8` | `0x102056` | `0x102b0a` | `0x10205e` | `0x102768` | `0x102728` | `0x102590` |
| `holdover_steering` | `0x102354` | `0x102a9e` | `0x10203a` | -- | `0x102042` | `0x10274c` | `0x10270c` | -- |
<!-- end address_tables.py -->

## DUART channel A's driver

Channel A is the GPS receiver's link, and only the GPS task uses it.
`duarta_isr` stores each byte it receives in `duarta_ring` (`serial_ring`:
the write and read indexes, each wrapping in a byte,
then 256 bytes) and signals the task `0x4000`; `drta_get_byte` waits
for that when the ring is empty, reporting an overrun first ("DRTA
receiver overrun ocurred").  `drta_send_message` puts a message's
address and length in `duarta` (`duarta_driver`), enables
the transmit interrupt and waits for `0x800`, which
`duarta_tx_interrupt` signals when the count runs out.  Channel B's
ring, `duartb_ring`, has the same shape and ends where its
driver, below, begins.

<!-- address_tables.py duarta_ring duarta duartb_ring -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `duarta_ring` | `0x103201` | -- | `0x102eaf` | `0x103e9b` | `0x102edd` | `0x103a4d` | `0x103593` | `0x1035e7` |
| `duarta` | `0x103304` | -- | `0x102fb2` | `0x103f9e` | `0x102fe0` | `0x103b50` | `0x103696` | `0x1036ea` |
| `duartb_ring` | `0x10330f` | -- | `0x102fbc` | `0x103fa9` | `0x102fea` | `0x103b5b` | -- | `0x1036f5` |
<!-- end address_tables.py -->

## DUART channel B's driver

`duartb` (`duartb_driver`, 86 bytes) is the host port's
driver state.  `drtb_puts` points `+0` at its string and counts it at
`+8`, enables the transmit interrupt and waits for event `0x1000`,
which `duartb_transmit_interrupt` signals the task in the write token
when the count runs out; `drtb_send_async` sends a second string,
`+4` and `+0xa`, without waiting, and the interrupt signals the SCPI
task `0x20` when it ends.  `duartb_isr` takes each received byte into
the ring `duartb_ring` (`serial_ring`),
signals the read token's task `0x4000`, or `0x800` for a ctrl-C, and,
with XON/XOFF on (`+0x10`, from the serial settings), sends XOFF when
fewer than 64 bytes are free and holds transmission on an XOFF
received (`+0xc`, a `serial_flow_bit`: `DUART_FLOW_XOFF_SENT`
(`0x20`) and `DUART_FLOW_XOFF_RECEIVED` (`0x80`)).  The two exchange tokens,
`exchange_token`, are the messages `duart_init` sends `drtR` and `drtW`
once, so that a task takes the exchange before it uses the port; if
the send fails, "Unable to initialize drtR: %X" prints its error code.
Nothing reads a token's status.

<!-- address_tables.py duartb duartb_ring -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `duartb` | `0x103412` | -- | `0x1030be` | `0x1040ac` | `0x1030ec` | `0x103c5e` | -- | `0x1037f8` |
| `duartb_ring` | `0x10330f` | -- | `0x102fbc` | `0x103fa9` | `0x102fea` | `0x103b5b` | -- | `0x1036f5` |
<!-- end address_tables.py -->

## The installer's RAM

The installer's DUART driver keeps its state in plain RAM past its
image, in the primary's order and types, each field used at the
primary's offset: `installer_duartb_applied`,
`installer_duart_shadow`,
`installer_duarta_ring`, `installer_duarta` (aligned past the ring's
odd end), `installer_duartb_ring` and `installer_duartb`
(to `0x10afb1`).  `installer_duartb_mode_from_settings`
and `installer_duartb_baud_from_settings`
build MR1B, MR2B and CSRB in the shadow at `+7` to `+9` from the
settings at `0x10ab32` to `0x10ab37`, as the primary's do from
`0x101f5a` to `0x101f5f`, and copy them to the applied settings;
`installer_duartb_isr`,
`installer_duartb_transmit_interrupt`, `installer_drtb_getc` and `installer_drtb_gets`
use the ring, flow, error, token and echo fields as
`duartb_isr`, `duartb_transmit_interrupt`, `drtb_getc` and `drtb_gets`
do, and `installer_duart_interrupt` tests each source
against the shadow's IMR at `+4`.  Channel A's side is only a
receiver: `installer_duarta_receive` fills its ring and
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
`boot_duart_early_init` and `boot_duartb_loopback_check`
report at `uart` as the primary's report at `selftest.uart`:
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
latch writers set and clear its bits (`installer_latch_bits_set`,
`installer_latch_bits_write`), so that the record is each image's own.  The installer's
`:DIAGnostic:TEST?` (`restart.md`: 1 checksum flags, 2 CPU, 3 RAM, 4
DUART) returns `checksum`, `cpu`, `ram` with its two details and
`uart`, and for 0 a bit for each that is nonzero, 1, 2, 4 and 8 (its
jump table at `0x1080ac`, in the unpacked installer).  The loopback check's two cursors in "DUART" (`0x54a`),
`boot_loopback_send_next` and `boot_loopback_expect_next`,
lie just past `installer_duartb`, as
`loopback_send_next` and `loopback_expect_next`,
which `duartb_loopback_check` and the DUART self-tests
step, lie past `duartb`.

<!-- address_tables.py boot_selftest installer_duartb_applied installer_duart_shadow installer_duarta_ring installer_duarta installer_duartb_ring installer_duartb installer_duartb_mode_from_settings installer_duartb_baud_from_settings installer_duartb_isr installer_duartb_transmit_interrupt installer_drtb_getc installer_drtb_gets installer_duart_interrupt installer_duarta_receive boot_duart_early_init boot_duartb_loopback_check installer_latch_bits_set installer_latch_bits_write boot_loopback_send_next boot_loopback_expect_next loopback_send_next loopback_expect_next installer_float_exception_message installer_program_end_message float_exception_message program_end_message installer_float_exception_report installer_program_end_report installer_duartb_settings installer_parameter_record_read installer_duartb_settings_defaults installer_idn_model installer_identification_record_read installer_idn_response installer_io_table installer_psos_config installer_psos_config_init installer_io_table_defaults installer_psos_config_defaults installer_root_task installer_status_ready installer_status_object installer_status_init installer_status_create installer_exception_hook installer_kernel_running installer_system_init installer_task_console installer_task_root installer_task_scpi installer_scpi_task_create installer_idle_loops float_status errno installer_entry installer_scpi_echo_length installer_scpi_port_echo_length scpi_port_echo_length selftest duartb_settings psos_config status_object kernel_running task_console -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `boot_selftest` | `0x10ab78` | `0x10ac50` | `0x10ab20` | `0x10ab20` | `0x10ab20` | `0x10ac50` | `0x10ac34` | `0x10ac50` |
| `installer_duartb_applied` | `0x10adf6` | `0x10aecc` | `0x10ad3c` | `0x10ad3c` | `0x10ad3c` | `0x10aecc` | -- | `0x10aecc` |
| `installer_duart_shadow` | `0x10adfa` | `0x10aed0` | `0x10ad40` | `0x10ad40` | `0x10ad40` | `0x10aed0` | -- | `0x10aed0` |
| `installer_duarta_ring` | -- | -- | `0x10ad4d` | `0x10ad4d` | `0x10ad4d` | -- | -- | -- |
| `installer_duarta` | -- | -- | `0x10ae50` | `0x10ae50` | `0x10ae50` | -- | -- | -- |
| `installer_duartb_ring` | `0x10ae09` | -- | `0x10ae5a` | `0x10ae5a` | `0x10ae5a` | -- | -- | -- |
| `installer_duartb` | `0x10af0c` | -- | `0x10af5c` | `0x10af5c` | `0x10af5c` | -- | -- | -- |
| `installer_duartb_mode_from_settings` | `installer::0x103004` | -- | `installer::0x103016` | `installer::0x103016` | `installer::0x103016` | -- | -- | -- |
| `installer_duartb_baud_from_settings` | `installer::0x1030b6` | -- | `installer::0x1030b4` | `installer::0x1030b4` | `installer::0x1030b4` | -- | -- | -- |
| `installer_duartb_isr` | `installer::0x103a2e` | -- | `installer::0x103aa8` | `installer::0x103aa8` | `installer::0x103aa8` | -- | -- | -- |
| `installer_duartb_transmit_interrupt` | `installer::0x103c16` | -- | `installer::0x103c90` | `installer::0x103c90` | `installer::0x103c90` | -- | -- | -- |
| `installer_drtb_getc` | `installer::0x1031ce` | -- | `installer::0x1031cc` | `installer::0x1031cc` | `installer::0x1031cc` | -- | -- | -- |
| `installer_drtb_gets` | `installer::0x103268` | -- | `installer::0x103266` | `installer::0x103266` | `installer::0x103266` | -- | -- | -- |
| `installer_duart_interrupt` | `installer::0x103cc6` | -- | `installer::0x103d74` | `installer::0x103d74` | `installer::0x103d74` | -- | -- | -- |
| `installer_duarta_receive` | -- | -- | `installer::0x103a44` | `installer::0x103a44` | `installer::0x103a44` | -- | -- | -- |
| `boot_duart_early_init` | `0x4cc` | -- | `0x4cc` | `0x4cc` | `0x4cc` | -- | -- | -- |
| `boot_duartb_loopback_check` | `0x400` | -- | `0x400` | `0x400` | `0x400` | -- | -- | -- |
| `installer_latch_bits_set` | -- | `installer::0x100fbe` | -- | -- | -- | `installer::0x100fbe` | `installer::0x100fba` | `installer::0x100fbe` |
| `installer_latch_bits_write` | -- | `installer::0x100fe4` | -- | -- | -- | `installer::0x100fe4` | `installer::0x100fe0` | `installer::0x100fe4` |
| `boot_loopback_send_next` | `0x10af62` | -- | `0x10afb2` | `0x10afb2` | `0x10afb2` | -- | -- | -- |
| `boot_loopback_expect_next` | `0x10af66` | -- | `0x10afb6` | `0x10afb6` | `0x10afb6` | -- | -- | -- |
| `loopback_send_next` | `0x103468` | -- | `0x103114` | `0x104106` | `0x103142` | `0x103cb4` | `0x1036a2` | `0x103806` |
| `loopback_expect_next` | `0x10346c` | -- | `0x103118` | `0x10410a` | `0x103146` | `0x103cb8` | `0x1036a6` | `0x10380a` |
| `installer_float_exception_message` | `0x10ab8a` | `0x10ac62` | `0x10aad2` | `0x10aad2` | `0x10aad2` | `0x10ac62` | `0x10ac46` | `0x10ac62` |
| `installer_program_end_message` | `0x10abaa` | `0x10ac82` | `0x10aaf2` | `0x10aaf2` | `0x10aaf2` | `0x10ac82` | `0x10ac66` | `0x10ac82` |
| `float_exception_message` | `0x100db2` | `0x101142` | `0x100bd2` | `0x101250` | `0x100bd4` | `0x100e92` | `0x100e24` | `0x100dd6` |
| `program_end_message` | `0x100dd2` | `0x101162` | `0x100bf2` | `0x101270` | `0x100bf4` | `0x100eb2` | `0x100e44` | `0x100df6` |
| `installer_float_exception_report` | `installer::0x100fd0` | `installer::0x10100a` | `installer::0x100fc0` | `installer::0x100fc0` | `installer::0x100fc0` | `installer::0x10100a` | `installer::0x101006` | `installer::0x10100a` |
| `installer_program_end_report` | `installer::0x1013d2` | `installer::0x10140c` | `installer::0x1013c2` | `installer::0x1013c2` | `installer::0x1013c2` | `installer::0x10140c` | `installer::0x101408` | `installer::0x10140c` |
| `installer_duartb_settings` | `0x10abd8` | -- | `0x10ab30` | `0x10ab30` | `0x10ab30` | -- | -- | -- |
| `installer_parameter_record_read` | `installer::0x108280` | `installer::0x108372` | `installer::0x1081ac` | `installer::0x1081ac` | `installer::0x1081ac` | `installer::0x108372` | `installer::0x108356` | `installer::0x108372` |
| `installer_duartb_settings_defaults` | `installer::0x108276` | -- | `installer::0x1081a2` | `installer::0x1081a2` | `installer::0x1081a2` | -- | -- | -- |
| `installer_idn_model` | `0x10abe2` | `0x10acb8` | `0x10ab3a` | `0x10ab3a` | `0x10ab3a` | `0x10acb8` | `0x10ac9c` | `0x10acb8` |
| `installer_identification_record_read` | `installer::0x10832a` | `installer::0x108404` | `installer::0x10824a` | `installer::0x10824a` | `installer::0x10824a` | `installer::0x108404` | `installer::0x1083e8` | `installer::0x108404` |
| `installer_idn_response` | `0x10adc4` | `0x10ae9a` | `0x10ad0a` | `0x10ad0a` | `0x10ad0a` | `0x10ae9a` | `0x10ae7e` | `0x10ae9a` |
| `installer_io_table` | `0x10ac08` | `0x10acde` | `0x10ab60` | `0x10ab60` | `0x10ab60` | `0x10acde` | `0x10acc2` | `0x10acde` |
| `installer_psos_config` | `0x10ac2c` | `0x10ad02` | `0x10ab84` | `0x10ab84` | `0x10ab84` | `0x10ad02` | `0x10ace6` | `0x10ad02` |
| `installer_psos_config_init` | `installer::0x108496` | `installer::0x108570` | `installer::0x1083b6` | `installer::0x1083b6` | `installer::0x1083b6` | `installer::0x108570` | `installer::0x108554` | `installer::0x108570` |
| `installer_io_table_defaults` | `installer::0x10861c` | `installer::0x1086f6` | `installer::0x108578` | `installer::0x108578` | `installer::0x108578` | `installer::0x1086f6` | `installer::0x1086da` | `installer::0x1086f6` |
| `installer_psos_config_defaults` | `installer::0x1085ba` | `installer::0x108694` | `installer::0x1084da` | `installer::0x1084da` | `installer::0x1084da` | `installer::0x108694` | `installer::0x108678` | `installer::0x108694` |
| `installer_root_task` | `installer::0x100d3e` | `installer::0x100d3e` | `installer::0x100d40` | `installer::0x100d40` | `installer::0x100d40` | `installer::0x100d3e` | `installer::0x100d3a` | `installer::0x100d3e` |
| `installer_status_ready` | `0x10adbe` | `0x10ad68` | `0x10ad04` | `0x10ad04` | `0x10ad04` | `0x10ad68` | `0x10ad4c` | `0x10ad68` |
| `installer_status_object` | `0x10adc0` | `0x10ad6a` | `0x10ad06` | `0x10ad06` | `0x10ad06` | `0x10ad6a` | `0x10ad4e` | `0x10ad6a` |
| `installer_status_init` | `installer::0x107ad0` | `installer::0x107938` | `installer::0x107a00` | `installer::0x107a00` | `installer::0x107a00` | `installer::0x107938` | `installer::0x10791c` | `installer::0x107938` |
| `installer_status_create` | `installer::0x105cea` | `installer::0x105e3e` | `installer::0x105d98` | `installer::0x105d98` | `installer::0x105d98` | `installer::0x105e3e` | `installer::0x105e22` | `installer::0x105e3e` |
| `installer_exception_hook` | `0x10af90` | `0x10b04c` | `0x10afe0` | `0x10afe0` | `0x10afe0` | `0x10b04c` | `0x10b030` | `0x10b04c` |
| `installer_kernel_running` | `0x10af96` | `0x10b052` | `0x10afe6` | `0x10afe6` | `0x10afe6` | `0x10b052` | `0x10b036` | `0x10b052` |
| `installer_system_init` | `installer::0x100c7c` | `installer::0x100c78` | `installer::0x100c7c` | `installer::0x100c7c` | `installer::0x100c7c` | `installer::0x100c78` | `installer::0x100c78` | `installer::0x100c78` |
| `installer_task_console` | `0x10afa0` | `0x10b05c` | `0x10aff0` | `0x10aff0` | `0x10aff0` | `0x10b05c` | `0x10b040` | `0x10b05c` |
| `installer_task_root` | `0x10afa8` | `0x10b064` | `0x10aff8` | `0x10aff8` | `0x10aff8` | `0x10b064` | `0x10b048` | `0x10b064` |
| `installer_task_scpi` | `0x10afac` | `0x10b06c` | `0x10affc` | `0x10affc` | `0x10affc` | `0x10b06c` | `0x10b050` | `0x10b06c` |
| `installer_scpi_task_create` | `installer::0x107a18` | `installer::0x107882` | `installer::0x107886` | `installer::0x107886` | `installer::0x107886` | `installer::0x107882` | `installer::0x107866` | `installer::0x107882` |
| `installer_idle_loops` | `0x10afe4` | `0x10b0a4` | `0x10b034` | `0x10b034` | `0x10b034` | `0x10b0a4` | `0x10b088` | `0x10b0a4` |
| `float_status` | `0x103a8c` | `0x104604` | `0x10372c` | `0x1048a4` | `0x1038b0` | `0x1044fc` | `0x103e18` | `0x104048` |
| `errno` | `0x103b16` | `0x10468e` | `0x1037b6` | `0x10492e` | `0x10393a` | `0x104586` | `0x103ea2` | `0x1040d2` |
| `installer_entry` | `installer::0x10136c` | `installer::0x1013a6` | `installer::0x10135c` | `installer::0x10135c` | `installer::0x10135c` | `installer::0x1013a6` | `installer::0x1013a2` | `installer::0x1013a6` |
| `installer_scpi_echo_length` | -- | `0x10ad64` | `0x10abe6` | `0x10abe6` | `0x10abe6` | `0x10ad64` | `0x10ad48` | `0x10ad64` |
| `installer_scpi_port_echo_length` | -- | -- | `0x10abe7` | `0x10abe7` | `0x10abe7` | -- | -- | -- |
| `scpi_port_echo_length` | -- | -- | `0x102c32` | -- | `0x102c60` | -- | -- | -- |
| `selftest` | `0x100e02` | `0x101192` | `0x100c22` | `0x1012a0` | `0x100c24` | `0x100ee2` | `0x100e74` | `0x100e26` |
| `duartb_settings` | `0x10226c` | `0x1029aa` | `0x101f52` | `0x102a0c` | `0x101f58` | `0x102648` | `0x102622` | `0x1024a6` |
| `psos_config` | `0x10294c` | `0x1033f0` | `0x10261e` | `0x103454` | `0x10264c` | `0x102e64` | `0x102cfc` | `0x102ba4` |
| `status_object` | `0x1031d6` | `0x103c7c` | `0x102e8a` | `0x103cde` | `0x102eb8` | `0x103a1c` | `0x10356e` | `0x103430` |
| `kernel_running` | `0x1039ac` | `0x104462` | `0x103658` | `0x1047ca` | `0x1037dc` | `0x104352` | `0x103d3e` | `0x103e9e` |
| `task_console` | `0x1039b8` | `0x10446e` | `0x103664` | `0x1047d6` | `0x1037e8` | `0x10435e` | `0x103d4a` | `0x103eaa` |
<!-- end address_tables.py -->

The installer's image ends at `0x10aad2`; past it, before the DUART
state, its other cells repeat the primary's, used the same way:

| Installer | Primary | What |
| --------- | ------- | ---- |
| `installer_float_exception_message`, `installer_program_end_message` | `float_exception_message`, `program_end_message` | `installer_float_exception_report`'s and `installer_program_end_report`'s length-prefixed messages, the second's digits written down from the `0xff` at `0x10ab1f` (`0x100c21`), 32 and 45 bytes apart as in the primary |
| `installer_duartb_settings` | `duartb_settings` | `installer_parameter_record_read` loads `+2` to `+8` from the parameter record, or the defaults `installer_duartb_settings_defaults`: 9600, no parity, eight bits, one stop bit, echo on |
| `installer_idn_model`, `_serial`, `_suffix` | `idn_model`, `idn_serial`, `idn_suffix` | from the identification record (`installer_identification_record_read`), or `58000A` and `A`; `installer_idn_response` is `*IDN?`'s "HEWLETT-PACKARD,%s,%s,%s..." of them |
| `installer_io_table`, `installer_psos_config` | `io_table`, `psos_config` | `installer_psos_config_init` copies them from `installer_io_table_defaults` and `installer_psos_config_defaults`: one device, DUART channel B's routines; a data area from `0x10b0c8`, four tasks, exchanges and message buffers, a `0x800` supervisor stack, ROOT at `installer_root_task`, no debug hooks |
| `0x10abe8` to `0x10acf8` | `0x102b46` to `0x102c56` | the SCPI session ("The SCPI session", below), the routines at `0x10742a` to `0x107656`; the installer always prompts |
| `installer_status_ready`, `installer_status_object` | `status_ready`, `status_object` | the set-up, `installer_status_init`, passes the object's address to `installer_status_create` and sets the flag; the report at `0x107a86` does nothing without it |
| `installer_exception_hook`, `_per_task` | `exception_hook`, `exception_hook_per_task` | the installer's `exception_hook_reset` and `exception_hook_get` |
| `installer_kernel_running` | `kernel_running` | `installer_system_init` clears it, `installer_root_task` sets it; the exception reports pause only while it is set |
| `installer_task_console` | `task_console` | `installer_duartb_isr` compares the reader with it for a `^C`; only cleared, at `0x100d38`, after the SCPI task is started |
| `installer_task_root`, `installer_task_scpi` | `task_root`, `task_scpi` | `installer_root_task` stores its own id; `installer_scpi_task_create` the SCPI task's, which `installer_duartb_transmit_interrupt` signals `0x20` |
| `installer_idle_loops` | `idle_loops` | `installer_root_task`'s endless loop counts it |
| `0x10b038` to `0x10b0c2` | `float_status` to `errno` | float status and control, the atexit functions and their count, `rand_seed` and `errno`, in the primary's order; `installer_entry` sets them as `primary_reset` does, control `0x7480` and the seed 1 |

`installer_scpi_echo_length` and `installer_scpi_port_echo_length` are only cleared, by the installer's
`scpi_format_response` at `0x1072f0`, as the primary's `scpi_port_echo_length` is
(below); the installer keeps no echo of its responses.  The decompiled
C's `0x10ffe6` to `0x10fffe` are not cells but the start-up stack:
`primary_reset` and `installer_entry` load SP with `0x10fffe`, push a
zero, link and push the arguments and return address of their call to
`primary_start` and `installer_start`, and `boot_reset`'s `0x10fffa`
is the return address of its call to `boot_unpack_installer`;
`0x10ffd0` is an address the RAM tests step to.

## The SCI port's driver

The QSM's SCI port is driven as DUART channel B is.  Its exchanges,
`sciR` and `sciW`, and their tokens are `sci_exchanges` (`sci_exchange_state`);
its receive ring is `sci_ring` (`serial_ring`);
and `sci` (`sci_driver`) has the same send,
flow-control, error and echo state as `duartb`, but for the serial
settings it applies itself.  SCCR1 gives the SCI even or odd parity,
PE and PT (MC68331UM D.4.5); `sci_init` uses them for those settings,
with `seven_bits` set so that the parity bit received is stripped, and
makes mark parity itself, `mark_bit` sending each character with its
top bit set.  The receive interrupt collects SCSR's OR, FE and PF --
overrun, framing error or break, parity error (D.4.6), not NF -- in
`receive_errors`.  `sci_puts` sets TIE, the transmit interrupt, sends
to the string's NUL, not by count, and waits for event `0x200`.

<!-- address_tables.py sci_exchanges sci_ring sci -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `sci_exchanges` | -- | `0x103dac` | -- | `0x104114` | `0x103150` | `0x103cc2` | `0x1036b0` | `0x10380e` |
| `sci_ring` | -- | `0x103de4` | -- | `0x10414c` | `0x103188` | `0x103cfa` | `0x1036e8` | `0x103846` |
| `sci` | -- | `0x103ee6` | -- | `0x10424e` | `0x10328a` | `0x103dfc` | `0x1037ea` | `0x103948` |
<!-- end address_tables.py -->

## The QSPI's lock

Several tasks talk to the QSPI's devices -- the ADC, the DACs, the
FPGA's counters -- and take turns through a lock, `qspi` (`qspi_state`):
`qspi_acquire` takes it if it is free, else puts its task
in a ring of sixteen and waits for event `0x400`; `qspi_release`, or the
QSPI's interrupt when a transfer ends, gives it to the next task waiting
or frees it.  The interrupt also copies the transfer's result from the
QSPI's receive RAM (`qsm.rr`, `0xfffd00` to `0xfffd1f`, MC68331UM
Table D-13) to the buffer at `+0x46`, `+0x4a` words,
and clears `+0x4d`, for which `qspi_start` waits.

<!-- address_tables.py qspi -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `qspi` | `0x103476` | `0x103f04` | `0x103122` | `0x10426c` | `0x1032a6` | `0x103e1c` | `0x103808` | `0x103968` |
<!-- end address_tables.py -->

## The QSPI's devices

A transfer names its device by I/O device 1's minor number, a
`qspi_device`, which `qspi_queue_setup` turns into the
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

<!-- address_tables.py qspi_queue_setup -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `qspi_queue_setup` | `0x1f396` | `0x2ec28` | `0x1f43c` | `0x206c4` | `0x20578` | `0x30ce2` | `0x2f5d6` | `0x2f6d8` |
<!-- end address_tables.py -->

## The EFC's gain

`efc_gains` (`efc_gain_values`, 24 bytes) is the fractional
frequency one EFC count moves, which `pllp_task` sets to 6.25e-13
through `efc_gain_set`, and what that derives from it: its
reciprocal three times, as `fine` and `coarse`, the time interval's
scaling in `startup_pll` and `pll_normal`, and their division by the
loop's time constant each take it; 6.25e-10 in counts, the bound those
two compare a step with; and 5e-9 a day in counts a second, which
nothing reads.

<!-- address_tables.py efc_gains efc_gain_set -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `efc_gains` | `0x102878` | `0x1032c6` | `0x10254a` | `0x10332a` | `0x102554` | `0x102c78` | `0x102c28` | `0x102a9e` |
| `efc_gain_set` | `0x476b0` | `0x4c7fc` | `0x4748c` | `0x47f72` | `0x474c2` | `0x50ca0` | `0x4b022` | `0x4cae2` |
<!-- end address_tables.py -->

## The self-tests' results

`selftest` (`selftest_results`, 68 bytes) holds a word for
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
`+0xe`.  `selftest_run` runs test n, 0 to 13, keeps n at
`+0x42`, and copies its result to `+0x36` and, for the RAM and
interpolator tests, two details to `+0x3a`: what `*TST?` and
`:DIAGnostic:TEST?` report.  The start-up clear begins at `0x100c3c`,
within the record, so the reset code's results and the rest up to the
interpolator's survive a warm restart.  `supplies_test`
sets the supplies' word's bits 0 to 2 for 5 V outside 4.5 to 5.5,
+15 V outside 14 to 16 and -15 V outside -16 to -14 (immediates at
`0x1855a` to `0x185c6`), the health monitor's bounds below: 10 percent
of 5 V but 1 V, 6.7 percent, of 15.  The Z3801A 3543 and 58503A 3633
images hold the same six.  No manual in `third_party/hp` whose text
extracts gives a tolerance for the three supplies (`58503a-01` is a
scan); the 55300A's guide gives its own A2 supply's at J1 as
4.8 to 5.2 V and 14.5 to 15.5 V (`097-55300-01`, Table 6-2), a
different product's figure, not this one's.

Two ROM tables run the tests.  `selftest_execute` calls
entry n of the 14 of `selftest_table` twice, with 0 and then 1: entry 0 is
`selftest_all`, 1 to 11 the named tests, 12 and 13
`selftest_interpolator_calibration` and `selftest_interpolator_sample`,
which run `interpolator_selftest` and `interpolator_sample_test` on
the second call.  `selftest_print_failure`, which
`pllp_task` calls when the stage is `PLL_STAGE_POWERUP`, walks the
pairs at `0x186b0`, a check and its name to a null check: "DISP"
`lamp_test_command`; "PROC", "RAM" and "EEPROM", which return
`selftest`'s `cpu`, `ram` and `eeprom`; then "UART", "QSPI", "FPGA",
"INTERP", "INT_REF", "GPS" and "POWER", the `selftest_*_with_lamp`
routines, each running its test, lighting OP6 for the UART and OP7
for the rest on a failure (`outputs.md`) and returning its word.  It
prints "FAIL: NAME, error code: %02X" for each nonzero result.

<!-- address_tables.py selftest selftest_run supplies_test selftest_execute selftest_table selftest_print_failure -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `selftest` | `0x100e02` | `0x101192` | `0x100c22` | `0x1012a0` | `0x100c24` | `0x100ee2` | `0x100e74` | `0x100e26` |
| `selftest_run` | `0x18bde` | `0x28cd2` | `0x1877c` | `0x18f44` | `0x18a74` | `0x29218` | `0x28c56` | `0x28982` |
| `supplies_test` | `0x186da` | `0x28798` | `0x1824e` | `0x18a12` | `0x18546` | `0x28d1a` | `0x2874e` | `0x285c0` |
| `selftest_execute` | `0x1845c` | `0x284f0` | `0x17ff4` | `0x18794` | `0x182ec` | `0x28a9e` | `0x284ca` | `0x2834e` |
| `selftest_table` | `0x185ce` | `0x28662` | `0x18160` | `0x18906` | `0x18458` | `0x28c10` | `0x2863c` | `0x284c0` |
| `selftest_print_failure` | `0x18764` | `0x28822` | `0x18308` | `0x18a9c` | `0x18600` | `0x28da4` | `0x287d8` | `0x2864a` |
<!-- end address_tables.py -->

## The GPS request ring

`gpsm_task` keeps the GPS requests it has taken from `gpsx_exchange`
and not yet sent in a ring, `gps_requests`
(`gps_request_ring`): five 26-byte entries to `0x10141f`, then the
oldest's address at `0x101420` and the next free one's at `0x101424`.
It is empty when the two are equal, so it holds four.
`gps_request_queue` queues a request unless one from its
sender (`+8`) is waiting, and replaces the newest waiting one, rather than
queue behind it, if that one's sender is 3 or 4 and its `+0x12` is
clear; a request whose code (`+0xa`) is `0x45` empties the ring
first.  The ring's routines (`request_ring_clear` to
`request_ring_newest_replaceable`, `0x4baaa` to `0x4bc1c`) read
nothing else of an entry.

An entry is the message itself, a `gps_request_entry`.
`pll_scpi_send_to_loop`, `gpsx_send` and
`gps_request_post` each link a 26-byte frame, build the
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
the next free one's at `+0xac` (`request_ring_put` steps by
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

<!-- address_tables.py gps_requests gps_request_queue pll_scpi_send_to_loop gpsx_send gps_request_post request_ring_put -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `gps_requests` | `0x101606` | `0x101a14` | `0x10139c` | `0x101b88` | `0x10139e` | `0x101712` | `0x1016f0` | `0x10163c` |
| `gps_request_queue` | `0x4c66a` | `0x52bac` | `0x4bc32` | `0x4d98a` | `0x4bc74` | `0x57986` | `0x5086e` | `0x52746` |
| `pll_scpi_send_to_loop` | `0x42dfc` | `0x47c8c` | `0x42df0` | `0x435b4` | `0x42dc4` | `0x4c108` | `0x46714` | `0x47f4e` |
| `gpsx_send` | `0x467ea` | `0x4b890` | `0x46600` | `0x471d2` | `0x46636` | `0x4ff2c` | `0x4a13c` | `0x4bb50` |
| `gps_request_post` | `0x4c722` | `0x52c64` | `0x4bcea` | `0x4da42` | `0x4bd2c` | `0x57a3e` | `0x50926` | `0x527fe` |
| `request_ring_put` | `0x4c3aa` | `0x528ec` | `0x4ba78` | `0x4d6ca` | `0x4baba` | `0x576c6` | `0x505ae` | `0x52486` |
<!-- end address_tables.py -->

## The GPS command log

`command_log` (`gps_command_log`, `0x1ac` bytes) is the
"GPS Receiver Command Log": 21 20-byte entries,
`gps_command_log_entry`, then the oldest's address at `+0x1a4` and the
next free one's at `+0x1a8`.  It is empty when the two are equal;
`command_log_add`, which `gpsm_task` calls on each command
it sends, drops the oldest when the ring is full, so it holds 20, the
page's "[last 20]".  `command_log_clear` empties it, from
`gpsm_task`'s start and `clear_gps_debug`.
`command_log_add` takes the request's sender (`+8`), code (`+0xa`),
message index (`+0x1e`) and query flag (`+0x20`), the two characters
after the ID in `gps_last_program_message` (`gps_message_to_text`'s
text, the first byte after the ID in hex), and a date and time: when
`get_date_time` returns 1, the clock not set since
power-up, `@@Ba`'s (`gps.status`) through `oncore_date_pack` and
`utc_to_local`, else the clock's, setting `from_clock`.  Nothing writes `+3` or `+0xb`.

`gps_print_command` prints the oldest entry of the log it
is given and advances past it, returning 0 when the log is empty; so
`gps_print_command_log` empties the log it prints, "(no
commands were issued since last read)".  `gps_print_commands`,
the `pr_gps_cmds` word's (`0x1b746`), prints
`command_log`.

`command_log_snapshot` (the same type) is a copy:
`status_snapshot_update` copies `command_log` over it
when it takes the snapshot `status_snapshot_flagged`, and moves the copy's two
addresses into the copy.  `gps_print_1pps` prints it after
the two snapshots, keeping its `+0x1a4` so it can be printed again.

The Z3815A 4010's is its own, the "GT-74 Command Log" (`command_log`;
its copy `command_log_snapshot`): 21 entries of `0x16` bytes, the
oldest's address at `+0x1ce` and the next free one's at `+0x1d2`, each
the request's sender (`+0`), its code as received and as translated
(`+2`, `+4`), the sentence's code (`+6`), up to two characters of the
sent text after the sentence's address (`+8`), the query flag (`+0xb`),
`from_clock` (`+0xc`), the date (`+0xe`) and the time (`+0x12`)
([`records/firmware-z3815a-4010-waves.md`](../records/firmware-z3815a-4010-waves.md)).

<!-- address_tables.py command_log command_log_snapshot command_log_add command_log_clear clear_gps_debug get_date_time gps_print_command gps_print_command_log gps_print_commands status_snapshot_update status_snapshot_flagged gps_print_1pps gpsm_task -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `command_log` | `0x101af6` | `0x101e02` | `0x1017f4` | `0x101e5c` | `0x1017f6` | `0x101da8` | `0x101ade` | `0x101cac` |
| `command_log_snapshot` | `0x101ca2` | -- | `0x1019a0` | -- | `0x1019a2` | `0x101f7e` | -- | `0x101e58` |
| `command_log_add` | `0x4d166` | `0x53732` | `0x4c62c` | `0x4e896` | `0x4c66e` | `0x58808` | `0x513f4` | `0x5325e` |
| `command_log_clear` | `0x4d156` | `0x53722` | `0x4c61c` | `0x4e886` | `0x4c65e` | `0x587f8` | `0x513e4` | `0x5324e` |
| `clear_gps_debug` | `0x4d40a` | `0x53918` | `0x4c8d6` | `0x4eaf8` | `0x4c918` | `0x58b5e` | `0x515da` | `0x53512` |
| `get_date_time` | `0x13a0c` | `0x23a8a` | `0x136fe` | `0x139da` | `0x136fe` | `0x23a04` | `0x23820` | `0x23998` |
| `gps_print_command` | `0x4d24c` | `0x537d6` | `0x4c712` | `0x4e986` | `0x4c754` | `0x5893a` | `0x51498` | `0x53344` |
| `gps_print_command_log` | `0x4d432` | `0x53946` | `0x4c8fe` | `0x4eb26` | `0x4c940` | `0x58b86` | `0x51608` | `0x5353a` |
| `gps_print_commands` | `0x4d4c6` | `0x53a0a` | `0x4c992` | `0x4ebba` | `0x4c9d4` | `0x58c1a` | `0x516cc` | `0x535ce` |
| `status_snapshot_update` | `0x4d362` | -- | `0x4c82e` | -- | `0x4c870` | `0x58aac` | -- | `0x5346a` |
| `status_snapshot_flagged` | `0x101988` | -- | `0x10168c` | -- | `0x10168e` | `0x101c2e` | -- | `0x101b38` |
| `gps_print_1pps` | `0x4d4d4` | -- | `0x4c9a0` | -- | `0x4c9e2` | `0x58c28` | -- | `0x535dc` |
| `gpsm_task` | `0x4c9c0` | `0x52f30` | `0x4bf08` | `0x4de70` | `0x4bf4a` | `0x57e3c` | `0x50bf2` | `0x52af8` |
<!-- end address_tables.py -->

## A date and time

`datetime_add` and `datetime_subtract` take
two 8-byte records, `packed_datetime`: a time, its hours, minutes and
seconds in the low three bytes of the long at `+0`, and at `+4` a date,
which `date_to_days` makes a day count and `days_to_date`
makes again.  The first record is what to add or take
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

<!-- address_tables.py datetime_add datetime_subtract date_to_days days_to_date -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `datetime_add` | `0x11420` | `0x21428` | `0x11396` | `0x11420` | `0x11396` | `0x21414` | `0x213a2` | `0x21420` |
| `datetime_subtract` | `0x114b2` | `0x214ba` | `0x11428` | `0x114b2` | `0x11428` | `0x214a6` | `0x21434` | `0x214b2` |
| `date_to_days` | `0x10f78` | `0x20f7a` | `0x10f46` | `0x10f78` | `0x10f46` | `0x20f6c` | `0x20f52` | `0x20f78` |
| `days_to_date` | `0x10e98` | `0x20e9a` | `0x10e72` | `0x10e98` | `0x10e72` | `0x20e98` | `0x20e72` | `0x20e98` |
<!-- end address_tables.py -->

## sprintf's output

`sprintf` and `vsprintf` keep an 8-byte record on their
own stacks, `sprintf_output`, and pass it to `doprnt`,
which passes it untouched to `sprintf_put`: the cursor in
the caller's buffer at `+4`, which `sprintf_put` writes at and advances,
and which the caller ends with a NUL.  Nothing reads `+0`.  The
decompiler, given no type for it, splits the record into two locals,
which a compiler need not keep adjacent; the names file types it
(`local` rows).

<!-- address_tables.py sprintf doprnt sprintf_put -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `sprintf` | `0x64ac8` | `0x6bbc6` | `0x60830` | `0x65c8c` | `0x60896` | `0x70918` | `0x6836a` | `0x68a2e` |
| `doprnt` | `0x63d3e` | `0x6ae3c` | `0x5faa6` | `0x64f02` | `0x5fb0c` | `0x6fb8e` | `0x675e0` | `0x67ca4` |
| `sprintf_put` | `0x64af6` | `0x6bbf4` | `0x6085e` | `0x65cba` | `0x608c4` | `0x70946` | `0x68398` | `0x68a5c` |
<!-- end address_tables.py -->

## A double's decimal digits

`scpi_double_to_decimal` writes a 20-byte record at A0,
`scpi_decimal`: the sign word at `+0`, sixteen ASCII digits at `+2`,
and at `+0x12` the exponent of 0.d1d2...  `scpi_real_to_text`
keeps it on its stack, typed by a `local` row; untyped,
the decompiler took it for a single byte, and gcc's copy of the routine
wrote the record over the buffer pointer beside it.

<!-- address_tables.py scpi_double_to_decimal scpi_real_to_text -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `scpi_double_to_decimal` | `0x2406c` | `0x3397c` | `0x23cdc` | `0x2549a` | `0x24e18` | `0x372ec` | `0x342b6` | `0x348f6` |
| `scpi_real_to_text` | `0x2478e` | `0x3409e` | `0x243fe` | `0x25bbc` | `0x2553a` | `0x37a0e` | `0x349d8` | `0x35018` |
<!-- end address_tables.py -->

## A numeric parameter's units

`scpi_parse_message_unit` calls a parameter's converter
with the parsed token, a pointer it does not use, where the value
goes, and the table at `+4` of the parameter's descriptor (the push at
`0x26c78`): its units, `scpi_unit`, 6 bytes each to a zero name
(`scpi_match_suffix` steps by 6 at `0x27a4a`).  A unit's
name, at `+0`, is upper case and reversed, since
`scpi_suffix_compare_tail` matches it against the
suffix's end: the table at `0x53d6e` holds `ZHM` and `ZH`, MHz and Hz.
Its word at `+4` is the power of ten the unit scales by, 6 for MHz, or
-128 for a unit that takes a one- or two-letter multiplier before it,
which `scpi_multiplier_exponent` looks up in `scpi_multipliers`.
`scpi_apply_suffix` stores the exponent at the token's
`+0x22` and the unit's index plus one at `+0x24`, and the converters
copy that word after the value.

`scpi_node_find` looks a keyword up in a child list by
bisection; the keyword is a `scpi_keyword`, its length at `+0` and its
text from `+2` (`0x27bb2`, `0x27bc6`).  `scpi_trg_defined` builds one
for `_TRG` in its 20-byte frame, a `local` row, so that gcc
keeps the length beside the text.

<!-- address_tables.py scpi_parse_message_unit scpi_match_suffix scpi_suffix_compare_tail scpi_apply_suffix scpi_node_find scpi_trg_defined scpi_multipliers -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `scpi_parse_message_unit` | `0x25d0a` | `0x3561a` | `0x2597a` | `0x27138` | `0x26ab6` | `0x38f8a` | `0x35f54` | `0x36594` |
| `scpi_match_suffix` | `0x26c7e` | `0x3658e` | `0x268ee` | `0x280ac` | `0x27a2a` | `0x39efe` | `0x36ec8` | `0x37508` |
| `scpi_suffix_compare_tail` | `0x26c2a` | `0x3653a` | `0x2689a` | `0x28058` | `0x279d6` | `0x39eaa` | `0x36e74` | `0x374b4` |
| `scpi_apply_suffix` | `0x26d38` | `0x36648` | `0x269a8` | `0x28166` | `0x27ae4` | `0x39fb8` | `0x36f82` | `0x375c2` |
| `scpi_node_find` | `0x26dfe` | `0x3670e` | `0x26a6e` | `0x2822c` | `0x27baa` | `0x3a07e` | `0x37048` | `0x37688` |
| `scpi_trg_defined` | `0x271d2` | `0x36ae2` | `0x26e42` | `0x28600` | `0x27f7e` | `0x3a452` | `0x3741c` | `0x37a5c` |
| `scpi_multipliers` | `0x26d82` | `0x36692` | `0x269f2` | `0x281b0` | `0x27b2e` | `0x3a002` | `0x36fcc` | `0x3760c` |
<!-- end address_tables.py -->

## The SCPI lexer's token and port

`scpi_scan_token` reads a command through a port,
`scpi_port` -- the console's at `0x29e18`, its read routine and its
method table, `console_port_methods`, a `scpi_port_methods` at
`0x29dd4` -- and fills a token, `scpi_token`, by kind: a keyword, a number, a non-decimal number, a
string, a block or a `$` digit.  A number, `scpi_number` (`0x26`
bytes, the token's frame in `scpi_parse_message_unit`), holds its sign,
16 digit values, its exponent and units suffix, and the suffix's scale
and unit index that `scpi_apply_suffix` stores; the converters
`scpi_number_to_short` to `_double` read it.  The status system writes
the status byte through the port's methods at `+0x30` to `+0x40`.

<!-- address_tables.py scpi_scan_token console_port_methods -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `scpi_scan_token` | `0x26134` | `0x35a44` | `0x25da4` | `0x27562` | `0x26ee0` | `0x393b4` | `0x3637e` | `0x369be` |
| `console_port_methods` | `0x2904c` | `0x38970` | `0x28c98` | `0x2a48e` | `0x29dd4` | `0x3c2cc` | `0x39296` | `0x398d6` |
<!-- end address_tables.py -->

## The snapshot's satellite sets

`satellite_sets_build` fills the snapshot's
`satellite_sets`, `0x2a` bytes: the visible, used and tracked GPS
satellites as bits of a long and the pseudolites as bits of a byte, and
the tracked but unused ones in three bands by the `@@Ba` channel's
mode, 1 to 4, 5 and 6, and 7 and 8 (`0x494f6` to `0x4951a`).  The
bands' names, `acquiring`, `synchronized` and `ephemeris`, are ours,
read from the modes; the firmware names none.

<!-- address_tables.py satellite_sets_build -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `satellite_sets_build` | `0x498a2` | `0x4fa2e` | `0x49432` | `0x4a962` | `0x49474` | `0x548d6` | `0x4d708` | `0x4f824` |
<!-- end address_tables.py -->

## The health monitor's supplies and EFC

`hmon_check_supplies` takes one reading a call,
`hmon_supply_step` choosing it through the jump table at
`0x23dca` and then advancing, 0 to 7, each to its 0x30-byte monitor,
eight from `0x101b72` to `0x101cf1`, which the step follows; the
readings, their order and when the task calls it are in
`health-monitor.md`.  `monitors_reset` zeroes the step.

`efc_range` (`efc_range_state`, 3 bytes) is what the code
reaches through A0 or A2.  `efc_clamp` sets
`clamped` with happening `'B'` when it clamps the EFC to 0 or 1048560,
and clears it with `'C'` when a value is back in range.
`hmon_check_efc` counts in `near_end_checks` the
consecutive checks with `pll.efc` near the end of its range, held at
5, and sets `near_end` with `'@'` past 5 and clears both with `'A'`
(`health-monitor.md`, "The 1 PPS and the EFC").  `efc_clamp_reset`
zeroes the three.

<!-- address_tables.py hmon_check_supplies hmon_supply_step monitors_reset efc_range efc_clamp hmon_check_efc efc_clamp_reset -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `hmon_check_supplies` | -- | -- | `0x22c44` | -- | `0x23d80` | -- | -- | -- |
| `hmon_supply_step` | -- | -- | `0x101cf0` | -- | `0x101cf2` | -- | -- | -- |
| `monitors_reset` | `0x23dc2` | `0x336c4` | `0x22aee` | `0x251e2` | `0x23c2a` | `0x36f2e` | `0x3400c` | `0x345c0` |
| `efc_range` | `0x101ff8` | `0x1026de` | `0x101cf2` | `0x102740` | `0x101cf4` | `0x102364` | `0x1023b0` | `0x1021ce` |
| `efc_clamp` | `0x23592` | `0x32d34` | `0x23132` | `0x24820` | `0x2426e` | `0x363f6` | `0x33798` | `0x338b8` |
| `hmon_check_efc` | `0x23614` | `0x32df2` | `0x231b4` | `0x248f0` | `0x242f0` | `0x36478` | `0x3381a` | `0x3395a` |
| `efc_clamp_reset` | `0x23602` | `0x32de0` | `0x231a2` | `0x248de` | `0x242de` | `0x36466` | `0x33808` | `0x33948` |
<!-- end address_tables.py -->

## The EEPROM's lock

`eeprom_init` creates `eepx` into `eepx_exchange`
and sends it one 16-byte message, `eepx_token`
(`eeprom_lock_token`): a zero status, the exchange's id, no
owner and no depth.  `eeprom_lock` receives the message into
the same cells with `request_x`, then stores its task (`psos_my_pid`)
as `owner` and zeroes `depth`; called again by the owner, it adds one to
`depth` instead.  `eeprom_unlock` counts `depth` down, and at
0 clears `owner`, checks `exchange` against `eepx_exchange` ("eepx
semaphore has been corrupted") and sends the message back; "eepx_close
and not owner" when another task calls it.  It is the recursive lock
`mutex_acquire` keeps, owner at `+8` and count at `+0xc`.
"Unable to initialize eepx: %X" and "Unable to acquire eepx token: %X"
print pSOS's error code, not `status`, which nothing reads.

Both routines do this only while `kernel_running` is set and the
interrupt mask is 0; with the flag clear they do nothing, and
`eeprom_lock` returns 0.  With it set at a higher mask, `eeprom_lock`
returns 1, failing, while `eeprom_writing` is set: `eeprom_write_byte`
and `eeprom_write_page` set it while they write
and poll, and clear it before `eeprom_unlock`; `eeprom_lock_init`
clears it.

<!-- address_tables.py eeprom_init eepx_exchange eepx_token eeprom_lock eeprom_unlock mutex_acquire kernel_running eeprom_writing eeprom_write_byte eeprom_write_page eeprom_lock_init -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `eeprom_init` | `0x30e00` | `0x40fce` | `0x2fd98` | `0x32c48` | `0x30f10` | `0x453f0` | `0x406e6` | `0x41bd0` |
| `eepx_exchange` | `0x102024` | `0x10272c` | `0x101d16` | `0x10278e` | `0x101d18` | `0x1023d6` | `0x1023dc` | `0x102234` |
| `eepx_token` | `0x102028` | `0x102730` | `0x101d1a` | `0x102792` | `0x101d1c` | `0x1023da` | `0x1023e0` | `0x102238` |
| `eeprom_lock` | `0x30e9e` | `0x4106c` | `0x2fe36` | `0x32ce6` | `0x30fae` | `0x4548e` | `0x40784` | `0x41c6e` |
| `eeprom_unlock` | `0x30f4e` | `0x4111c` | `0x2fee6` | `0x32d96` | `0x3105e` | `0x4553e` | `0x40834` | `0x41d1e` |
| `mutex_acquire` | `0x1043a` | `0x2043a` | `0x1043a` | `0x1043a` | `0x1043a` | `0x2043a` | `0x2043a` | `0x2043a` |
| `kernel_running` | `0x1039ac` | `0x104462` | `0x103658` | `0x1047ca` | `0x1037dc` | `0x104352` | `0x103d3e` | `0x103e9e` |
| `eeprom_writing` | `0x102040` | `0x102748` | `0x101d32` | `0x1027aa` | `0x101d34` | `0x1023f2` | `0x1023f8` | `0x102250` |
| `eeprom_write_byte` | `0x31018` | `0x411e6` | `0x2ffb0` | `0x32e60` | `0x31128` | `0x45608` | `0x408fe` | `0x41de8` |
| `eeprom_write_page` | `0x3108e` | `0x4125c` | `0x30026` | `0x32ed6` | `0x3119e` | `0x4567e` | `0x40974` | `0x41e5e` |
| `eeprom_lock_init` | `0x30df8` | `0x40fc6` | `0x2fd90` | `0x32c40` | `0x30f08` | `0x453e8` | `0x406de` | `0x41bc8` |
<!-- end address_tables.py -->

## The lifetime record

`lifetime` (`lifetime_state`, 12 bytes) is the EEPROM's
lifetime record in RAM, its `date`, `count` and `efc`, which
`lifetime_record_read` loads and `lifetime_record_write` writes back
(`storage.md`, "The lifetime record").
`lifetime_update`, given a date unlike `date`, stores it,
adds one to `count`, takes `pll.efc` as `efc` in normal PLL, and writes
the record; it then cancels the clock event of class 2 and schedules
another with `clk_do`, keeping its return in `lifetime_event`,
which nothing reads.  `clock_init` takes the date from `date`, and
`klok_task_create` passes it to pSOS service 31; `pll_init`
starts the EFC from `efc` through `efc_clamp`, and
`:DIAGnostic:LIFetime:COUNt?` (`0x2b3b6`) returns `count`.

<!-- address_tables.py lifetime lifetime_record_read lifetime_record_write lifetime_update lifetime_event clock_init klok_task_create pll_init -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `lifetime` | `0x102008` | `0x1026fe` | `0x101cfe` | `0x102760` | `0x101d00` | `0x1023ac` | `0x1023c0` | `0x102206` |
| `lifetime_record_read` | `0x30934` | `0x408b0` | `0x2f934` | `0x324a0` | `0x30a3e` | `0x44d9a` | `0x4026c` | `0x4154c` |
| `lifetime_record_write` | `0x309aa` | `0x40926` | `0x2f9aa` | `0x32516` | `0x30ab4` | `0x44e10` | `0x402e2` | `0x415c2` |
| `lifetime_update` | `0x30a6c` | `0x409e8` | `0x2fa5c` | `0x325d8` | `0x30b66` | `0x44ed2` | `0x403a4` | `0x41684` |
| `lifetime_event` | `0x102020` | `0x102728` | `0x101d12` | `0x10278a` | `0x101d14` | `0x1023d2` | `0x1023d8` | `0x102230` |
| `clock_init` | `0x13c3a` | `0x23cb8` | `0x13908` | `0x13c08` | `0x13908` | `0x23c32` | `0x23a4e` | `0x23bc6` |
| `klok_task_create` | `0x109ae` | `0x209b0` | `0x109ae` | `0x109ae` | `0x109ae` | `0x209ae` | `0x209ae` | `0x209ae` |
| `pll_init` | `0x475ac` | `0x4c6de` | `0x4739c` | `0x47e54` | `0x473d2` | `0x50b4c` | `0x4af24` | `0x4c9a0` |
<!-- end address_tables.py -->

## The health monitor's ADC monitors

`adc_monitors` (`adc_monitor[8]`, 48 bytes each, to
`0x101cf1`) are the health monitor's, one for each step of
`hmon_check_supplies`, in the steps' order
(`health-monitor.md`).  `monitor_average_add`
puts a reading in `samples` at `sample_index` and, once ten are in,
sets `valid` and keeps their mean in `value`; `monitor_filter_add`
keeps a filtered `value` instead, `valid` from the first.
`monitor_out_of_range` counts readings outside a range in
`out_of_range_count`, held at its limit, true once past it;
`hmon_check_supplies` keeps `out_of_tolerance` for the channels it
reports (`outer_oven_enabled`, gating the double oven's).
`adc_average` returns a channel's `value`, or a default
while it is not `valid`.  `monitors_reset` clears `+0x2c`
to `+0x2f` of all eight, its loop running 0 to 7, and the step.

<!-- address_tables.py adc_monitors hmon_check_supplies monitor_average_add monitor_filter_add monitor_out_of_range outer_oven_enabled adc_average monitors_reset -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `adc_monitors` | `0x101e78` | `0x10255e` | `0x101b70` | `0x1025c0` | `0x101b72` | `0x1021e4` | `0x102230` | `0x10204e` |
| `hmon_check_supplies` | -- | -- | `0x22c44` | -- | `0x23d80` | -- | -- | -- |
| `monitor_average_add` | `0x21d34` | `0x315fa` | `0x22b1e` | `0x230b6` | `0x23c5a` | `0x3361a` | `0x31f3e` | `0x31ff0` |
| `monitor_filter_add` | `0x21dba` | `0x31680` | `0x22b88` | `0x2313c` | `0x23cc4` | `0x336a0` | `0x31fc4` | `0x32076` |
| `monitor_out_of_range` | `0x220ae` | `0x3184a` | `0x22bec` | `0x23306` | `0x23d28` | `0x33994` | `0x322b8` | `0x32240` |
| `outer_oven_enabled` | `0x101e75` | `0x10255b` | `0x101b6f` | `0x1025bd` | `0x101b71` | `0x1021cf` | `0x10222b` | `0x10203d` |
| `adc_average` | `0x222a6` | `0x31a40` | `0x22fd2` | `0x23528` | `0x2410e` | `0x33b8c` | `0x324b0` | `0x32436` |
| `monitors_reset` | `0x23dc2` | `0x336c4` | `0x22aee` | `0x251e2` | `0x23c2a` | `0x36f2e` | `0x3400c` | `0x345c0` |
<!-- end address_tables.py -->

## The GPS task's request step

`gpsm_task` runs a script as a list of step pointers; the step 
`gps_request_step` (`gps_script_step`, 20 bytes), is in RAM,
and the one-step script `gps_script_message` points at it.  For a request
`gps_request_class` puts in class 0, a message, `gpsm_task`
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
sets the four.

Around it: `raim_suspect_time` is the uptime at which
`raim_monitor` sets `gps.raim_assessment` to
`GPS_RAIM_ALARM_DETECTED` (2); four seconds on with the solution still
not OK it makes it `GPS_RAIM_ALARM` (3).
`gps_status_fresh` and `gps_raim_fresh` 
are set by `oncore_position_message` and
`oncore_traim_message` and taken by the status monitor in
`command_monitor`.  The console word `abr_stat`
(`diag_abr_stat`, `0x1b540`) leaves gps command 7, whose argument
`gps_command_send` stores in `gps_status_print_interval`:
`oncore_position_message` prints `gps_debug_status`
every that many `@@Ba`, counting in `gps_status_print_count`.
`fpga_programming` is set while `fpga_program`
runs, and `gps_pps_check` and `internal_pps_check` skip their checks
while it is.

<!-- address_tables.py gps_request_step gps_script_message gps_request_class raim_request_arguments raim_suspect_time raim_monitor gps_status_fresh gps_raim_fresh oncore_traim_message command_monitor gps_command_send gps_status_print_interval fpga_programming fpga_program oncore_position_message gps_status_print_count -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `gps_request_step` | `0x101e58` | `0x102532` | `0x101b54` | `0x102592` | `0x101b56` | `0x10215e` | `0x10220e` | `0x10201c` |
| `gps_script_message` | `0x5116c` | `0x58ad4` | `0x50c80` | `0x54e92` | `0x50cc2` | `0x5e3c0` | `0x56726` | `0x575cc` |
| `gps_request_class` | `0x4c7c4` | `0x52d14` | `0x4bd78` | `0x4daf2` | `0x4bdba` | `0x57ae0` | `0x509d6` | `0x528ce` |
| `raim_request_arguments` | `0x4cfbc` | `0x5353a` | `0x4c4a6` | `0x4e4a0` | `0x4c4e8` | `0x5843a` | `0x511fc` | `0x5309e` |
| `raim_suspect_time` | `0x101e50` | `0x10252c` | `0x101b4c` | `0x10258c` | `0x101b4e` | `0x102156` | `0x102208` | `0x102006` |
| `raim_monitor` | `0x4b734` | `0x51ae2` | `0x4afdc` | `0x4ca30` | `0x4b01e` | `0x56b64` | `0x4f7a6` | `0x517d0` |
| `gps_status_fresh` | `0x101e56` | -- | `0x101b52` | -- | `0x101b54` | `0x10215c` | -- | -- |
| `gps_raim_fresh` | `0x101e57` | -- | `0x101b53` | -- | `0x101b55` | `0x10215d` | -- | -- |
| `oncore_traim_message` | `0x50924` | `0x57f5e` | `0x4f81a` | -- | `0x4f85c` | -- | `0x55bb0` | `0x56c04` |
| `command_monitor` | `0x4bce6` | `0x520e2` | `0x4b42c` | `0x4d020` | `0x4b46e` | `0x57136` | `0x4fda4` | `0x51db4` |
| `gps_command_send` | `0x47274` | `0x4c374` | `0x47074` | `0x47aaa` | `0x470aa` | `0x507e8` | `0x4abec` | `0x4c63c` |
| `gps_status_print_interval` | `0x101e6c` | `0x102546` | `0x101b68` | `0x1025a6` | `0x101b6a` | `0x102172` | `0x102222` | `0x102030` |
| `fpga_programming` | `0x101e70` | `0x102556` | `0x101b6a` | `0x1025b8` | `0x101b6c` | `0x1021ca` | `0x102226` | `0x102038` |
| `fpga_program` | `0x225de` | `0x31d68` | `0x21c68` | `0x23854` | `0x22da4` | `0x35112` | `0x327e4` | `0x326c0` |
| `oncore_position_message` | `0x50610` | `0x57942` | `0x4f558` | `0x52446` | `0x4f59a` | -- | `0x55594` | `0x56858` |
| `gps_status_print_count` | `0x101e6d` | `0x102547` | `0x101b69` | `0x1025a7` | `0x101b6b` | `0x102173` | `0x102223` | `0x102031` |
<!-- end address_tables.py -->

## The loop task's flags

`pllp_task` clears these at its start and tests them each
pass:

| Name | Set by | What follows |
| ---- | ------ | ------------ |
| `pll_restart_requested` | `diag_pll_restart` (`0x1b7c6`) | `pll_restart` |
| `pll_debug_enabled` | `diag_pll_debug` (`0x1b7d0`) | the loop routines' debug messages |
| `clock_change_applied` | `clock_record_advance`, applying a pending leap second or offset change | `nv_save(4)` |
| `pll_scpi_reply_pending` | `pll_scpi_command` | `pll_scpi_receive` takes no new request until `pll_scpi_complete` or `gps_diag_complete` clears it |
| `pll_scpi_signal_delay` | the actions `holdover_initiate` and `temporary_hold_set` | `pll_scpi_receive` waits that many passes before signaling the SCPI task |
| `gps_reference_good` | `pllp_task`, while `gps.reference_qualified` and not `gps_pps_dead` | status happening `0x1e`, `0x1f` on clearing; clear, the stages add `HOLD_CAUSE_GPS` |
| `gps_ack_abandoned` | `pll_restart` and a stage change, while an acknowledgment is awaited | the next acknowledgment or its timeout only clears `gps_ack_awaited` |
| `douglas_start_requested` | `:DOUGlas:STATe`'s done hook, `douglas_state_done`, `douglas_state` 0 | `gps_init_sequence` returns from state `0x11` to `0xe`, averaging |
| `douglas_stop_requested` | the same, `douglas_state` set | states `0xe` to `0x10` go to `0x11` |
| `douglas_finish_requested`, `douglas_finish_nv_argument` | `douglas_finish_request`, the action `scpi_action_SOURce_GPSystem_POSition`, from `:GPS:POSition` while averaging, and its source argument | state `0xe` saves the averaged position, `nv_save` given the argument; 4 otherwise |
| `selftest_requested`, `selftest_number` | the self-test action, `selftest_request`, and its index | `PLL_STAGE_DIAG`; `gps_diag_sequence` runs `selftest_run` on the number |
| `leap_recheck_requested` | `diag_leapsec`, entering powerup recovery | `gps_leap_sequence`'s wait returns to state 1 |

`gps_ack_wait_count` (a word) counts the passes an
acknowledgment is awaited; past `0x4b0` it sets `gps_ack_code` 8,
"GPS acknowledgment timed out".  `restart_reference_seconds`
is `pll.reference_seconds` as `pllp_task` found it,
which `clock_set_from_reference` counts from, with
`restart_reference_uptime`, `pll.reference_uptime` as
found.  `clock_gps_mismatch` is
`clock_check_against_gps`'s first mismatch, cleared on a
match or once it has set the clock.  Three are only written:
`clock_change_armed`, set by the clock events
`leap_minute_59_arm`, `leap_minute_61_arm`, `offset_step_down_arm`
and `offset_step_up_arm` that arm a leap second or offset change; `pll_lock` (a long), 1 from `diag_lock`
and on entering holdover recovery and PLL startup, 0 on entering
powerup; and `time_zone_change_pending`, set by
`time_zone_changed`, cleared by `:PTIMe:TZONe`'s done hook,
`time_zone_done`, and `pll_init`.  `pll_unread_flag_1` and `pll_unread_flag_2` are only
cleared, by `pllp_task`.

<!-- address_tables.py pllp_task pll_restart_requested pll_debug_enabled clock_change_applied clock_record_advance pll_scpi_reply_pending pll_scpi_command pll_scpi_signal_delay holdover_initiate temporary_hold_set gps_reference_good gps_ack_abandoned douglas_start_requested douglas_state_done gps_init_sequence douglas_stop_requested douglas_finish_requested douglas_finish_nv_argument douglas_finish_request scpi_action_SOURce_GPSystem_POSition selftest_requested selftest_number selftest_request gps_diag_sequence leap_recheck_requested gps_ack_wait_count restart_reference_seconds clock_set_from_reference restart_reference_uptime clock_gps_mismatch clock_check_against_gps clock_change_armed pll_lock time_zone_change_pending time_zone_done pll_unread_flag_1 pll_unread_flag_2 pll_restart nv_save gps_ack_awaited pll_init -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `pllp_task` | `0x47716` | `0x4c84e` | `0x474f2` | `0x47fc4` | `0x47528` | `0x50d06` | `0x4b088` | `0x4cb34` |
| `pll_restart_requested` | `0x102864` | `0x1032b6` | `0x102538` | `0x103318` | `0x102540` | `0x102c62` | `0x102c12` | `0x102a8e` |
| `pll_debug_enabled` | `0x102865` | `0x1032b7` | `0x102539` | `0x103319` | `0x102541` | `0x102c63` | `0x102c13` | `0x102a8f` |
| `clock_change_applied` | `0x102866` | `0x1032b8` | `0x10253a` | `0x10331a` | `0x102542` | `0x102c64` | `0x102c14` | `0x102a90` |
| `clock_record_advance` | `0x13810` | `0x2388e` | `0x13502` | `0x137de` | `0x13502` | `0x23808` | `0x23624` | `0x2379c` |
| `pll_scpi_reply_pending` | `0x102870` | `0x1032be` | `0x102544` | `0x103322` | `0x10254e` | `0x102c70` | `0x102c20` | `0x102a96` |
| `pll_scpi_command` | `0x43322` | `0x481ee` | `0x432e8` | `0x43b1e` | `0x432bc` | `0x4c638` | `0x46c3c` | `0x48496` |
| `pll_scpi_signal_delay` | `0x102871` | `0x1032bf` | `0x102545` | `0x103323` | `0x10254f` | `0x102c71` | `0x102c21` | `0x102a97` |
| `holdover_initiate` | `0x45c76` | `0x4ac20` | `0x45ae2` | `0x4653e` | `0x45aaa` | `0x4f308` | `0x494da` | `0x4afe2` |
| `temporary_hold_set` | `0x45cbc` | `0x4ac66` | `0x45b28` | `0x46584` | `0x45af0` | `0x4f34e` | `0x49520` | `0x4b028` |
| `gps_reference_good` | `0x102873` | `0x1032c1` | `0x102546` | `0x103325` | `0x102550` | `0x102c66` | `0x102c23` | `0x102a99` |
| `gps_ack_abandoned` | `0x1028ab` | `0x1032f5` | `0x10257d` | `0x103359` | `0x102587` | `0x102cab` | `0x102c5b` | `0x102acd` |
| `douglas_start_requested` | `0x1028ac` | `0x1032f6` | `0x10257e` | `0x10335a` | `0x102588` | `0x102cac` | `0x102c5c` | `0x102ace` |
| `douglas_state_done` | `0x46538` | `0x4b5dc` | `0x46378` | `0x46eae` | `0x46340` | `0x4fc76` | `0x49d7a` | `0x4b8a6` |
| `gps_init_sequence` | `0x46a00` | `0x4ba9e` | `0x46802` | `0x473e0` | `0x46838` | `0x50142` | `0x4a34a` | `0x4bd66` |
| `douglas_stop_requested` | `0x1028ad` | `0x1032f7` | `0x10257f` | `0x10335b` | `0x102589` | `0x102cad` | `0x102c5d` | `0x102acf` |
| `douglas_finish_requested` | `0x1028ae` | `0x1032f8` | `0x102580` | `0x10335c` | `0x10258a` | `0x102cae` | `0x102c5e` | `0x102ad0` |
| `douglas_finish_nv_argument` | `0x1028af` | `0x1032f9` | `0x102581` | `0x10335d` | `0x10258b` | `0x102caf` | `0x102c5f` | `0x102ad1` |
| `douglas_finish_request` | `0x46560` | `0x4b604` | `0x463a0` | `0x46ed6` | `0x46368` | `0x4fc9e` | `0x49da2` | `0x4b8ce` |
| `scpi_action_SOURce_GPSystem_POSition` | `0x413f4` | `0x45af6` | `0x4138c` | `0x413a4` | `0x4135a` | `0x49efa` | `0x44c9a` | `0x45dba` |
| `selftest_requested` | `0x1028b1` | `0x1032fb` | `0x102583` | `0x10335f` | `0x10258d` | `0x102cb1` | `0x102c61` | `0x102ad3` |
| `selftest_number` | `0x1028b4` | `0x1032fe` | `0x102586` | `0x103362` | `0x102590` | `0x102cb4` | `0x102c64` | `0x102ad6` |
| `selftest_request` | `0x4651e` | `0x4b5ba` | `0x4635e` | `0x46e8c` | `0x46326` | `0x4fc5c` | `0x49d60` | `0x4b88c` |
| `gps_diag_sequence` | `0x473c6` | `0x4c4c6` | `0x471c6` | `0x47bfc` | `0x471fc` | `0x5093a` | `0x4ad3e` | `0x4c78e` |
| `leap_recheck_requested` | `0x1028b2` | `0x1032fd` | `0x102584` | `0x103361` | `0x10258e` | `0x102cb2` | `0x102c62` | `0x102ad4` |
| `gps_ack_wait_count` | `0x1028a6` | `0x1032f0` | `0x102578` | `0x103354` | `0x102582` | `0x102ca6` | `0x102c56` | `0x102ac8` |
| `restart_reference_seconds` | `0x1028b0` | `0x1032fa` | `0x102582` | `0x10335e` | `0x10258c` | `0x102cb0` | `0x102c60` | `0x102ad2` |
| `clock_set_from_reference` | `0x46488` | `0x4b524` | `0x462c8` | `0x46df6` | `0x46290` | `0x4fbc6` | `0x49cca` | `0x4b7f6` |
| `restart_reference_uptime` | `0x1028b8` | `0x103302` | `0x10258a` | `0x103366` | `0x102594` | `0x102cb8` | `0x102c68` | `0x102ada` |
| `clock_gps_mismatch` | `0x102875` | `0x1032c3` | `0x102548` | `0x103327` | `0x102552` | `0x102c74` | `0x102c25` | `0x102a9b` |
| `clock_check_against_gps` | `0x43f20` | `0x48df0` | `0x43f44` | `0x4470e` | `0x43f18` | `0x4d2a6` | `0x4782e` | `0x49082` |
| `clock_change_armed` | `0x102867` | `0x1032b9` | `0x10253b` | `0x10331b` | `0x102543` | `0x102c65` | `0x102c15` | `0x102a91` |
| `pll_lock` | `0x102868` | `0x1032ba` | `0x10253c` | `0x10331e` | `0x102546` | `0x102c68` | `0x102c18` | `0x102a92` |
| `time_zone_change_pending` | `0x102874` | `0x1032c2` | `0x102547` | `0x103326` | `0x102551` | `0x102c73` | `0x102c24` | `0x102a9a` |
| `time_zone_done` | `0x45ba0` | `0x4aa44` | `0x45a66` | `0x46362` | `0x45a2e` | `0x4f232` | `0x4945e` | `0x4ae06` |
| `pll_unread_flag_1` | -- | -- | `0x102536` | -- | `0x10253e` | -- | -- | -- |
| `pll_unread_flag_2` | -- | -- | `0x102537` | -- | `0x10253f` | -- | -- | -- |
| `pll_restart` | `0x47644` | `0x4c790` | `0x47430` | `0x47f06` | `0x47466` | `0x50c34` | `0x4afb6` | `0x4ca66` |
| `nv_save` | `0x328bc` | `0x42be4` | `0x3173e` | `0x34822` | `0x3293a` | `0x4701e` | `0x421a2` | `0x43734` |
| `gps_ack_awaited` | `0x1028aa` | `0x1032f4` | `0x10257c` | `0x103358` | `0x102586` | `0x102caa` | `0x102c5a` | `0x102acc` |
| `pll_init` | `0x475ac` | `0x4c6de` | `0x4739c` | `0x47e54` | `0x473d2` | `0x50b4c` | `0x4af24` | `0x4c9a0` |
<!-- end address_tables.py -->

## ROM tables

Each ROM table the names file types covers its bytes exactly; the
code, or a neighbor the code reads, gives its length.

`installer_records`: `boot_unpack_installer`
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
| `oncore_status_field_codes` | `@@Ba` | 6 | `04 00 1d 00 1c 80` | 63 |
| `oncore_visibility_field_codes` | `@@Bb` | 10 | `01`, 12 times `00 01 00 03 00 03` | 121 |
| `oncore_xdop_table_field_codes` | `@@Bc` | 2 | `4b 80` | 75 |
| `oncore_extension_field_codes` | `@@Bk` | 2 | `3e 80` | 62 |
| `oncore_raim_field_codes` | `@@Bn` | 16 | `02 00 03 00 85 03 04 00 0a 00`, 6 times `01 00 04` | 63 |
| `oncore_corrections_field_codes` | `@@Ce` | 12 | `85 03`, 6 times `01 00 85 03 02 01 00` | 64 |
| `oncore_almanac_field_codes` | `@@Bd` | 2 | `10 80` | 16 |
| `oncore_receiver_id_field_codes` | `@@Cj` | 11 | `82 82 21 83 82`, 9 times `1a 83 82` | 277 |

`oncore_messages` (`oncore_message_entry`, 56 bytes):
`gps_response_lookup` searches entries 0 to `0x30`, and
the ID strings start at `oncore_id_Aa`, 49 entries on.  They are a pool,
`0x50986` to `0x50a46`, that only the table's pointers reach: each
entry's two-letter ID with its NUL (`oncore_id_Aa` on, `char[3]`; the
seven empty slots have none, and `gps_response_lookup` compares their
null `id`'s bytes, the reset vector's at 0), and between them the query
forms `+0x16` points at (`oncore_query_Aa` on), which
`gps_request_build` copies to their NUL, `0xee` standing for a zero
byte: 42 IDs and eleven forms for 30 messages, `@@Ag`'s single `0xff`
eleven others' too, the table's 72 pointers.  `oncore_query_unused`, one more
`0xff` form, no entry points at.  The layout is
`oncore/README.md`'s; `gps_response_timed_out` compares
the uptime elapsed with the byte at `+0x1a`, `gps_response_lookup`
returns the word at `+0x1c`, `gps_response_match`
switches on the byte at `+0x1e`, and `gps_response_decode`
calls up to three decoders from `+0x20`.

The SCPI action descriptors (`scpi_action_param`, 6 bytes, type 2)
run from `0x4132a` to `efc_history_update`, 14 of them,
each referred to at its own address.  `validate_or_doaction`
refuses an index above `last_index` and clears its
caller's flag, so `pll_scpi_command` neither calls `finish_scpi_cmd`
nor saves; `pll_scpi_do_action` calls `action` with the index and the
source, and sets `pll_scpi_reply_pending` for the self-test's alone.
Each descriptor's label names the command whose handler sends it; the
actions, which nothing calls directly:

| Descriptor | Sent by | Action |
| ---------- | ------- | ------ |
| `scpi_action_DIAGnostic_PTIMe_TINTerval` | `:DIAG:PTIMe:TINTerval?` | `pll_action_nothing`, a bare `rts` |
| `scpi_action_SOURce_ROSCillator_HOLDover_RECovery_INITiate` | `:ROSC:HOLDover:RECovery:INITiate` | `holdover_recovery_initiate`: ends a manual holdover, clearing `manual` and the manual hold cause |
| `scpi_action_SOURce_ROSCillator_HOLDover_INITiate` | `:ROSC:HOLDover:INITiate` | `holdover_initiate`: sets them, past power-up |
| `scpi_action_temporary_hold` | `:DIAG:TOFFset`, `:GPS:ADELay` | `temporary_hold_set`: the temporary-mode hold cause |
| `scpi_action_SAMPle_ACTion` | `:SAMPle:ACTion` | `sample_action_print`: "sample action 1" to "3" through `task_debug_message` |
| `scpi_action_self_test` | `*TST?`, `:DIAG:TEST?` | `selftest_request` |
| `scpi_action_SOURce_PTIMe_SYNChronization_IMMediate` | `:PTIMe:SYNChronization:IMMediate` | `sync_immediate_request`: `pll.sync_requested` in power-up or holdover recovery |
| `scpi_action_SOURce_ROSCillator_HOLDover_RECovery_LIMit_IGNore` | `:ROSC:HOLDover:RECovery:LIMit:IGNore` | `holdover_recovery_limit_ignore`: `pll.ti_limit_override` |
| `scpi_action_SOURce_GPSystem_POSition` | `:GPS:POSition`, while averaging | `douglas_finish_request` |
| `scpi_action_SYSTem_PRESet` | `:SYSTem:PRESet` | `nv_clear_and_reset` |
| `scpi_action_SER1_PRESet`, `scpi_action_SER2_PRESet` | `:SYST:COMM:SER1:PRESet` | `duartb_settings_preset`, `sci_settings_preset` |
| `scpi_action_STATus_PRESet` | `:STATus:PRESet` and its `ALARm` form | `status_preset_done` |
| `scpi_action_SOURce_PTIMe_LEAPsecond_ACCumulated_CALCulate` | `:PTIMe:LEAPsecond:ACCumulated:CALCulate` | `leap_ack_request`: `pll.leap_ack_requested`, stages 3 to 6 |

An action that refuses calls `status_report_from(8)` with the
source.  097-59551-02 gives the 58503A's forms of the holdover and
synchronization commands (pp. 5-27, 5-28).

`scpi_console_port` returns the console port's object at
`0x29e18`; its word at `+4` points at its methods, 17 longs at
`0x29dd4`, which `scpi_interpret`, `scpi_task` and the status system
call by offset: `+0` `scpi_session_init`, `+4` `scpi_session_close`,
`+8` `console_port_read`, `+0xc` `scpi_input_ended`,
`+0x10` `scpi_console_read`, `+0x14` `scpi_console_putc`, `+0x18` and
`+0x1c` `scpi_console_write`, `+0x20` to `+0x2c`
`scpi_console_return_zero`, then `status_byte_set_bits`,
`status_byte_clear_bits`, `status_byte_get`,
`status_sre_set` and `status_sre_get`.

| Table | Type | Extent |
| ----- | ---- | ------ |
| `sci_settings_defaults`, `duartb_settings_defaults` | the records | `memcpy` 6 and 9 bytes |
| `retained_block_defaults` | 25 bytes | `system_init`'s `memcpy` over `retained_block`, `0x19` bytes |
| `decimal_digit_pairs` | `uint16_t[100]` | `"00"` to `"99"`, a word of two characters for each value below 100; `scpi_real_to_text` takes an exponent's hundreds from it unchecked, past its end from 10000 (`quirks.md`); instructions follow at `0x25d4a` |
| `si_prefixes` | `uint8_t[8]`, characters | `format_si` takes exponents -12 to 11, `(e + 12) / 3` from 0 to 7; bytes, since the decompiler prints a `char` array in ROM as a literal ending at its first NUL, `"pnum"` |
| `low_bit_masks` | `uint32_t[33]` | 0 to `0xffffffff`; followed by the code of `log_erase` |
| `days_before_month`, `_leap` | `int16_t[12]` | `day_of_year` reads `0x1186a` and `0x11882` plus twice the month, 1 to 12 |
| `powers_of_ten_64` | `uint32_t[36]` | `double_to_digits` clamps the index to 0 to `0x11`; the bytes after are not powers of ten |
| `os_report_format`, `os_report_newline` | `char[3]` | `"%s"` and `"\r\n"` with their NULs |
| `leap_event_gps_template`, `_utc_template`, `lifetime_event_template` | `klok_entry` | each copied, 26 bytes, to the event its routine queues |
| `month_lengths` | `uint8_t[12]` | `days_in_month` indexes it by the month less 1; followed by the code of `exception_hook_reset` |
| `powers_of_ten_times_five`, `powers_of_ten_double` | `double[61]` | 5e-30 to 5e30 and 1e-30 to 1e30; their bisections' bound `0x1e8` |
| `powers_of_ten_float` | `float[61]` | 1e-30 to 1e30; bound `0xf4`, followed by the code of `scpi_param_hook_nothing`; `0x12a74` is entry 30 |
| `powers_of_ten_float_21` | `float[43]` | 1e-21 to 1e21; `float_table_index` bisects 0 to 41 and returns the one past |
| `scpi_powers_of_ten`, `scpi_powers_of_ten_64` | `double[145]`, `double[9]` | 1e-80 to 1e64, which `scpi_scale_by_power_of_ten` reads 0 to 128 and `scpi_double_to_decimal` 16 to 144; 1e-256 to 1e256, by the exponent / 64 plus 4 |
| `scpi_normalize_exponents` | `uint16_t[32]` | `scpi_bcd_to_double` indexes it by `(high >> 16) & 0x3e`; its jump table follows at `0x25184` |
| `powers_of_ten_by_25_mantissas`, `_exponents` | `uint32_t[54]`, `int16_t[27]` | `double_to_digits`: 10 to 25k, k -13 to 13, the decimal exponent's range over 25 |
| `powers_of_ten_1_to_24_mantissas`, `_exponents` | `uint32_t[48]`, `uint8_t[24]` | the same for 10 to n mod 25, 1 to 24; `powers_of_ten_64` follows |
| `forth_character_classes` | `uint8_t[128]` | indexed by the character `& 0x7f` |
| `forth_base_letters` | `char[15]` | bases 2 to 16, `forth_build_prompt`'s bound `0xf` |
| `forth_do_tag` to `forth_while_tag` (`0x1942d` to `0x1956a`) | `char[N]` | the control words' tags, quoted names `forth_check_pairs` prints, each to its NUL |
| `forth_sine_table` | `int32_t[91]` | 10000 sin(n degrees), n 0 to 90; code at `0x19b98` |
| `fpga_readback_mask` | `uint8_t[3847]` | `fpga_verify_chip`'s steps: 13 bytes, then frames 2 to 285 of 14 and 13 |
| `scpi_parameter_kind_errors` | `int16_t[6]` | by parameter kind; followed by the code of `scpi_suffix_compare_tail` |
| `scpi_multipliers` | `scpi_multiplier[13]` | `M`, `K`, `U`, `MA` to `EX`, to the zero name |
| `status_negative_conditions` | `status_condition[63]` | conditions -1 to -62 at -6 times it; followed by the code of `status_register_set_ptr` |
| `scpi_error_messages` | `scpi_error_message[101]` | `error_message_lookup`'s, to the code -1 |
| `status_report_messages` | `char *[23]` | `status_report`'s for codes 1 to 22, 0 "No error" |
| `sample_values_defaults` | `uint8_t[148]` | `system_init`'s `memcpy` over `sample_values`, `0x94` bytes |
| `day_names` | `char *[8]` | `format_duration`'s, `"---"` then Sun to Sat, by the day plus one, unchecked |
| `month_names` | `char *[13]` | `format_date`'s for months 1 to 12, 0 `"---"` |
| `gps_script_47` to `gps_script_59`, `gps_script_none` (`0x50cca` to `0x50fce`) | `gps_script_step *[N]` | `gps_script_lookup`'s scripts, each to its NULL (`oncore/z3805a-3543b.txt`); `command_monitor_queries` the command monitor's, `@@Bj`'s query alone |
| `psos_config_defaults`, `io_table_defaults` | the RAM tables' types | `psos_config_init`'s copies, `0x62` and `0x90` bytes |
| `io_device_unused_stubs` | `io_device_stubs` | a fifth device's six slots, `rts; nop; nop` each, after the `0x90` bytes copied; `last_device` is 3 |
| `oncore_id_Aa` to `oncore_query_unused` (`0x50986` to `0x50a46`) | `char[N]` | the IDs and query forms `oncore_messages` points at, each to its NUL |
| `gps_step_Ad_set` to `gps_step_status_monitor` (`0x50a46` to `0x50cc2`) | `gps_script_query_step`, `gps_script_step_1_argument` to `_3_arguments`, `gps_script_step` | the scripts' steps, packed end to end, each to the next |
| `powers_of_ten_times_five_float` | `float[61]` | 5e-30 to 5e30; `float_decimal_exponent_rounded`'s bound `0xf4`, followed by the code of `float_decimal_exponent_floor` |
| `bcd_to_binary`, `binary_to_bcd` | `uint8_t[160]`, `uint8_t[100]` | a BCD byte's value, by `scpi_bcd_to_double` unchecked, 0 for a nibble over 9; 0 to 99 as BCD, which nothing reads; `decimal_digit_pairs` follows |
| `diag_words` | `diag_word_entry[86]` | `diag_words_define`'s, to the entry of zeros at `0x1d54a`; followed by the code of `duartb_echo_none` |
| `forth_header_user` | `pforth_word_header` | the kernel's latest word; "The console's dictionary" below |
| `fpga_bitstream`, `fpga_readback_mask_header` | `uint8_t[3860]`, `uint8_t[5]` | `outputs.md`, "The FPGA bitstreams" |
| `rom_lane_sums_low`, `_high` | `uint8_t[4]` | the boot check's (`storage.md`, "The flash"); `0x36be8` to `0x3fffb` is erased |
| `scpi_main_tree` | `scpi_child_list` | the main tree's root list, 49 nodes, typed by `scpi_main_tree_children` at `+6`, as every child list's are (docs/scpi/README.md, "As C"); `scpi_trees` points at it |
| `pow_two_powers`, `pow_two_power_tails` | `double[17]`, `double[9]` | 2 to -k/16, k 0 to 16, and the even entries' low parts; followed by the code of `sqrt` |

The soft-float library's constants are labeled one by one:
`two_to_32`; `log`'s `log_ln2_high` and `_low` and its
rational coefficients `log_a0` to `log_b2` (`0x60d48` to `0x60d80`);
`pow`'s `pow_error_result`, `pow_log_p1` to `_p4`, `pow_exp2_q1` to
`_q7` and `log2_e_minus_1` (`0x60d88`, `0x617e4` to `0x6183c`);
`sqrt`'s `sqrt_seed_a` and `_b` and `sqrt_half_high` and `_low`
(`0x61b94` to `0x61bac`).  Short strings are typed to their NULs, and
the setting and numeric descriptors the remaining setters pass are
`scpi_param_` labels.  `load_long_unit_step` is code, `load_long`'s again, which the
position setters give `unit_step`.

Left unnamed: `0x7a120` is `os_report_cpu`'s 500000 and `0x61c0f`
`status_snapshot_update`'s 06:28:15, constants the decompiler took for
addresses; the 36 `UNK_` addresses from `0x100b84` to `0x10aa6c` are
installer-overlay references Ghidra also made in plain RAM, whose
targets carry the overlay's names; `0x10ffd0` to `0x10fffe` (below) are
bounds and stack, not cells.  `reset_cleared_ram`, the first byte
`primary_reset` and `primary_trap_12` zero, through `0x10ffff`, is a
bound too, labeled so that the decompiled C
names it.  `0x103d74`, which the boot vector table's vector 67
(`0x10c`) holds, is `installer_duart_interrupt` in the installer's
overlay: Ghidra made the reference in plain RAM, where nothing is.
`psos_kernel_data` (`psos_kernel`) is the kernel's data
area, `psos_config.data_area`; the code reaches it through the
configuration and A6, never by its address.

Outside RAM and ROM: `output_latch` (a `lamp_latch_bit`),
`fpga_port` (the four registers `fpga_write` writes),
`efc_strobe`, the EEPROM records above, `nv_records` typed
`nv_record[2]`.  `crash 0` writes a long to `0x700000`, where no chip
select answers and Ghidra has no memory to label.

<!-- address_tables.py installer_records boot_unpack_installer oncore_status_field_codes oncore_visibility_field_codes oncore_xdop_table_field_codes oncore_extension_field_codes oncore_raim_field_codes oncore_corrections_field_codes oncore_almanac_field_codes oncore_receiver_id_field_codes oncore_messages gps_response_lookup oncore_id_Aa oncore_query_unused gps_response_timed_out gps_response_match gps_response_decode efc_history_update validate_or_doaction scpi_action_DIAGnostic_PTIMe_TINTerval pll_action_nothing scpi_action_SOURce_ROSCillator_HOLDover_RECovery_INITiate holdover_recovery_initiate scpi_action_SOURce_ROSCillator_HOLDover_INITiate holdover_initiate scpi_action_temporary_hold temporary_hold_set scpi_action_SAMPle_ACTion sample_action_print scpi_action_self_test selftest_request scpi_action_SOURce_PTIMe_SYNChronization_IMMediate sync_immediate_request scpi_action_SOURce_ROSCillator_HOLDover_RECovery_LIMit_IGNore holdover_recovery_limit_ignore scpi_action_SOURce_GPSystem_POSition douglas_finish_request scpi_action_SYSTem_PRESet scpi_action_SER1_PRESet scpi_action_SER2_PRESet duartb_settings_preset sci_settings_preset scpi_action_STATus_PRESet scpi_action_SOURce_PTIMe_LEAPsecond_ACCumulated_CALCulate leap_ack_request scpi_console_port scpi_session_close sci_scpi_session_close scpi_console_write scpi_console_return_zero status_byte_get status_sre_get sci_settings_defaults duartb_settings_defaults retained_block_defaults retained_block decimal_digit_pairs si_prefixes low_bit_masks log_erase days_before_month powers_of_ten_64 os_report_format os_report_newline leap_event_gps_template lifetime_event_template month_lengths exception_hook_reset powers_of_ten_times_five powers_of_ten_double powers_of_ten_float scpi_param_hook_nothing powers_of_ten_float_21 scpi_powers_of_ten scpi_powers_of_ten_64 scpi_normalize_exponents powers_of_ten_by_25_mantissas powers_of_ten_1_to_24_mantissas forth_character_classes forth_base_letters forth_sine_table fpga_readback_mask scpi_parameter_kind_errors scpi_suffix_compare_tail scpi_multipliers status_negative_conditions status_register_set_ptr scpi_error_messages status_report_messages sample_values_defaults sample_values day_names month_names command_monitor_queries psos_config_defaults io_table_defaults io_device_unused_stubs powers_of_ten_times_five_float float_decimal_exponent_floor bcd_to_binary binary_to_bcd diag_words duartb_echo_none forth_header_user fpga_bitstream fpga_readback_mask_header rom_lane_sums_low scpi_main_tree scpi_trees pow_two_powers pow_two_power_tails sqrt two_to_32 load_long_unit_step reset_cleared_ram psos_kernel_data output_latch fpga_port efc_strobe task_debug_message pll nv_clear_and_reset status_preset_done scpi_session_init status_byte_set_bits status_byte_clear_bits status_sre_set system_init memcpy fpga_write -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `installer_records` | `0xbc4` | `0x8000` | `0xbbc` | `0xbbc` | `0xbbc` | `0x8000` | `0x8000` | `0x8000` |
| `boot_unpack_installer` | `0xaa8` | `0x8f2` | `0xaa0` | `0xaa0` | `0xaa0` | `0x8f2` | `0x8bc` | `0x8f2` |
| `oncore_status_field_codes` | `0x525cc` | `0x5a1b0` | `0x50f90` | -- | `0x50fd2` | -- | `0x57e02` | `0x58a4c` |
| `oncore_visibility_field_codes` | `0x525dc` | `0x5a1c0` | `0x50f96` | -- | `0x50fd8` | -- | `0x57e12` | `0x58a5c` |
| `oncore_xdop_table_field_codes` | `0x525e6` | `0x5a1ca` | `0x50fa0` | -- | `0x50fe2` | -- | `0x57e1c` | `0x58a66` |
| `oncore_extension_field_codes` | `0x525e8` | `0x5a1cc` | `0x50fa2` | -- | `0x50fe4` | -- | `0x57e1e` | `0x58a68` |
| `oncore_raim_field_codes` | `0x525ef` | `0x5a1d3` | `0x50fa4` | -- | `0x50fe6` | -- | `0x57e25` | `0x58a6f` |
| `oncore_corrections_field_codes` | `0x52612` | `0x5a1f8` | `0x50fb4` | -- | `0x50ff6` | -- | `0x57e4a` | `0x58a94` |
| `oncore_almanac_field_codes` | `0x5261e` | `0x5a210` | `0x50fc0` | -- | `0x51002` | -- | `0x57e62` | `0x58aa0` |
| `oncore_receiver_id_field_codes` | `0x52620` | `0x5a212` | `0x50fc2` | -- | `0x51004` | -- | `0x57e64` | `0x58aa2` |
| `oncore_messages` | `0x51178` | `0x58ae0` | `0x4fe8c` | -- | `0x4fece` | -- | `0x56732` | `0x575d8` |
| `gps_response_lookup` | `0x4c090` | `0x525c4` | `0x4b76a` | -- | `0x4b7ac` | -- | `0x50286` | `0x5216a` |
| `oncore_id_Aa` | -- | -- | -- | -- | `0x50986` | -- | -- | -- |
| `oncore_query_unused` | -- | -- | -- | -- | `0x50a45` | -- | -- | -- |
| `gps_response_timed_out` | `0x4c290` | `0x527c0` | `0x4b964` | `0x4d592` | `0x4b9a6` | `0x575a0` | `0x50482` | `0x52366` |
| `gps_response_match` | `0x50e16` | `0x5873a` | `0x4fb44` | `0x5466e` | `0x4fb86` | `0x5dc04` | `0x5638c` | `0x57280` |
| `gps_response_decode` | `0x50d3e` | `0x5866a` | `0x4fa60` | -- | `0x4faa2` | -- | `0x562bc` | `0x571a0` |
| `efc_history_update` | `0x41418` | `0x4616c` | `0x413aa` | `0x41a20` | `0x4137e` | `0x4a588` | `0x44cbe` | `0x46422` |
| `validate_or_doaction` | `0x42d3a` | `0x47bca` | `0x42d2e` | `0x434f2` | `0x42d02` | `0x4c046` | `0x46652` | `0x47e8c` |
| `scpi_action_DIAGnostic_PTIMe_TINTerval` | `0x413ca` | `0x45acc` | `0x4135c` | `0x4137a` | `0x4132a` | `0x49ed0` | `0x44c70` | `0x45d90` |
| `pll_action_nothing` | `0x413c8` | `0x45aca` | `0x4135a` | `0x41378` | `0x41328` | `0x49ece` | `0x44c6e` | `0x45d8e` |
| `scpi_action_SOURce_ROSCillator_HOLDover_RECovery_INITiate` | `0x413d0` | `0x45ad2` | `0x41362` | `0x41380` | `0x41330` | `0x49ed6` | `0x44c76` | `0x45d96` |
| `holdover_recovery_initiate` | `0x45bce` | `0x4ab54` | `0x45a94` | `0x46472` | `0x45a5c` | `0x4f260` | `0x4948c` | `0x4af16` |
| `scpi_action_SOURce_ROSCillator_HOLDover_INITiate` | `0x413d6` | `0x45ad8` | `0x41368` | `0x41386` | `0x41336` | `0x49edc` | `0x44c7c` | `0x45d9c` |
| `holdover_initiate` | `0x45c76` | `0x4ac20` | `0x45ae2` | `0x4653e` | `0x45aaa` | `0x4f308` | `0x494da` | `0x4afe2` |
| `scpi_action_temporary_hold` | `0x413dc` | `0x45ade` | `0x4136e` | `0x4138c` | `0x4133c` | `0x49ee2` | `0x44c82` | `0x45da2` |
| `temporary_hold_set` | `0x45cbc` | `0x4ac66` | `0x45b28` | `0x46584` | `0x45af0` | `0x4f34e` | `0x49520` | `0x4b028` |
| `scpi_action_SAMPle_ACTion` | -- | -- | `0x41374` | -- | `0x41342` | -- | -- | -- |
| `sample_action_print` | -- | -- | `0x43452` | -- | `0x43426` | -- | -- | -- |
| `scpi_action_self_test` | `0x413e2` | `0x45ae4` | `0x4137a` | `0x41392` | `0x41348` | `0x49ee8` | `0x44c88` | `0x45da8` |
| `selftest_request` | `0x4651e` | `0x4b5ba` | `0x4635e` | `0x46e8c` | `0x46326` | `0x4fc5c` | `0x49d60` | `0x4b88c` |
| `scpi_action_SOURce_PTIMe_SYNChronization_IMMediate` | `0x413e8` | `0x45aea` | `0x41380` | `0x41398` | `0x4134e` | `0x49eee` | `0x44c8e` | `0x45dae` |
| `sync_immediate_request` | `0x45d16` | `0x4acc0` | `0x45b7a` | `0x465de` | `0x45b42` | `0x4f3a8` | `0x4957a` | `0x4b082` |
| `scpi_action_SOURce_ROSCillator_HOLDover_RECovery_LIMit_IGNore` | `0x413ee` | `0x45af0` | `0x41386` | `0x4139e` | `0x41354` | `0x49ef4` | `0x44c94` | `0x45db4` |
| `holdover_recovery_limit_ignore` | `0x45ce0` | `0x4ac8a` | `0x45b44` | `0x465a8` | `0x45b0c` | `0x4f372` | `0x49544` | `0x4b04c` |
| `scpi_action_SOURce_GPSystem_POSition` | `0x413f4` | `0x45af6` | `0x4138c` | `0x413a4` | `0x4135a` | `0x49efa` | `0x44c9a` | `0x45dba` |
| `douglas_finish_request` | `0x46560` | `0x4b604` | `0x463a0` | `0x46ed6` | `0x46368` | `0x4fc9e` | `0x49da2` | `0x4b8ce` |
| `scpi_action_SYSTem_PRESet` | `0x41400` | `0x45b08` | `0x41392` | `0x413b6` | `0x41360` | `0x49f06` | `0x44ca6` | `0x45dc6` |
| `scpi_action_SER1_PRESet` | `0x41406` | `0x45b0e` | `0x41398` | `0x413bc` | `0x41366` | `0x49f0c` | `0x44cac` | `0x45dcc` |
| `scpi_action_SER2_PRESet` | -- | -- | -- | `0x413c2` | `0x4136c` | `0x49f12` | -- | -- |
| `duartb_settings_preset` | `0x30dc4` | -- | `0x2fd5c` | `0x32bd8` | `0x30ea0` | `0x45380` | -- | -- |
| `sci_settings_preset` | -- | `0x40f92` | -- | `0x32c0c` | `0x30ed4` | `0x453b4` | `0x406aa` | `0x41b94` |
| `scpi_action_STATus_PRESet` | `0x4140c` | `0x45b14` | `0x4139e` | `0x413c8` | `0x41372` | `0x49f18` | `0x44cb2` | `0x45dd2` |
| `scpi_action_SOURce_PTIMe_LEAPsecond_ACCumulated_CALCulate` | `0x41412` | `0x45b1a` | `0x413a4` | `0x413ce` | `0x41378` | `0x49f1e` | `0x44cb8` | `0x45dd8` |
| `leap_ack_request` | `0x4725a` | `0x4c35a` | `0x4705a` | `0x47a90` | `0x47090` | `0x507ce` | `0x4abd2` | `0x4c622` |
| `scpi_console_port` | `0x28db4` | `0x386c4` | `0x28a46` | `0x2a1e2` | `0x29b82` | `0x3c034` | `0x38ffe` | `0x3963e` |
| `scpi_session_close` | `0x28e64` | -- | `0x28a4e` | `0x2a292` | `0x29b8a` | `0x3c0e4` | -- | -- |
| `sci_scpi_session_close` | -- | `0x38774` | -- | -- | -- | `0x3c3ee` | `0x390ae` | `0x396ee` |
| `scpi_console_write` | `0x28fbc` | `0x388cc` | `0x28be6` | `0x2a3ea` | `0x29d22` | `0x3c23c` | `0x39206` | `0x39846` |
| `scpi_console_return_zero` | `0x28e6c` | `0x3877c` | `0x28a56` | `0x2a29a` | `0x29b92` | `0x3c0ec` | `0x390b6` | `0x396f6` |
| `status_byte_get` | `0x2902a` | `0x3894e` | `0x28c54` | `0x2a46c` | `0x29d90` | `0x3c2aa` | `0x39274` | `0x398b4` |
| `status_sre_get` | `0x29022` | `0x38946` | `0x28c4c` | `0x2a464` | `0x29d88` | `0x3c2a2` | `0x3926c` | `0x398ac` |
| `sci_settings_defaults` | -- | `0x4089e` | -- | `0x3248e` | `0x30a2c` | `0x44d88` | `0x4025a` | `0x4153a` |
| `duartb_settings_defaults` | `0x3092a` | `0x408a6` | `0x2f92a` | `0x32496` | `0x30a34` | `0x44d90` | `0x40262` | `0x41542` |
| `retained_block_defaults` | `0x30840` | `0x407b4` | `0x2f846` | `0x323a4` | `0x3094c` | `0x44c9e` | `0x40174` | `0x41450` |
| `retained_block` | `0x102182` | `0x1028b8` | `0x101e6e` | `0x10291a` | `0x101e70` | `0x102556` | `0x102534` | `0x1023b4` |
| `decimal_digit_pairs` | `0x24ed6` | `0x347e6` | `0x24b46` | `0x26304` | `0x25c82` | `0x38156` | `0x35120` | `0x35760` |
| `si_prefixes` | `0x4dd6d` | `0x546df` | `0x4cf83` | `0x4f81c` | `0x4cfc5` | `0x594e2` | `0x523a1` | `0x53ea0` |
| `low_bit_masks` | `0x313a2` | `0x41570` | `0x3033a` | `0x331ea` | `0x314b2` | `0x45992` | `0x40c88` | `0x42172` |
| `log_erase` | `0x31426` | `0x415f4` | `0x303be` | `0x3326e` | `0x31536` | `0x45a16` | `0x40d0c` | `0x421f6` |
| `days_before_month` | `0x119b2` | `0x219dc` | `0x1186c` | `0x119b2` | `0x1186c` | `0x219a6` | `0x21934` | `0x219b2` |
| `powers_of_ten_64` | `0x63c78` | `0x6ad76` | `0x5f9e0` | `0x64e3c` | `0x5fa46` | `0x6fac8` | `0x6751a` | `0x67bde` |
| `os_report_format` | `0x540c4` | `0x5bce2` | `0x51340` | `0x559e8` | `0x51382` | `0x5ee62` | `0x58314` | `0x58f26` |
| `os_report_newline` | `0x54028` | `0x5bc46` | `0x512a4` | `0x5594c` | `0x512e6` | `0x5edc6` | `0x58278` | `0x58e8a` |
| `leap_event_gps_template` | `0x10cd6` | `0x20cd8` | `0x10cb0` | `0x10cd6` | `0x10cb0` | `0x20cd6` | `0x20cb0` | `0x20cd6` |
| `lifetime_event_template` | `0x30c2a` | `0x40e18` | `0x2fbe2` | `0x32a08` | `0x30cec` | `0x451a6` | `0x40552` | `0x41a1c` |
| `month_lengths` | `0x119e2` | `0x21a0c` | `0x1189c` | `0x119e2` | `0x1189c` | `0x219d6` | `0x21964` | `0x219e2` |
| `exception_hook_reset` | `0x119ee` | `0x21a18` | `0x118a8` | `0x119ee` | `0x118a8` | `0x219e2` | `0x21970` | `0x219ee` |
| `powers_of_ten_times_five` | `0x12492` | `0x224e8` | `0x1234c` | `0x124be` | `0x1234c` | `0x224a6` | `0x22414` | `0x2248e` |
| `powers_of_ten_double` | `0x1275a` | `0x227b0` | `0x12614` | `0x12786` | `0x12614` | `0x2276e` | `0x226dc` | `0x22756` |
| `powers_of_ten_float` | `0x12b42` | `0x22b98` | `0x129fc` | `0x12b6e` | `0x129fc` | `0x22b56` | `0x22ac4` | `0x22b3e` |
| `scpi_param_hook_nothing` | `0x12c36` | `0x22c8c` | `0x12af0` | `0x12c62` | `0x12af0` | `0x22c4a` | `0x22bb8` | `0x22c32` |
| `powers_of_ten_float_21` | `0x32664` | `0x42950` | `0x31504` | `0x345ca` | `0x32700` | `0x46dc6` | `0x41f4a` | `0x434dc` |
| `scpi_powers_of_ten` | `0x24902` | `0x34212` | `0x24572` | `0x25d30` | `0x256ae` | `0x37b82` | `0x34b4c` | `0x3518c` |
| `scpi_powers_of_ten_64` | `0x24d8a` | `0x3469a` | `0x249fa` | `0x261b8` | `0x25b36` | `0x3800a` | `0x34fd4` | `0x35614` |
| `scpi_normalize_exponents` | `0x24398` | `0x33ca8` | `0x24008` | `0x257c6` | `0x25144` | `0x37618` | `0x345e2` | `0x34c22` |
| `powers_of_ten_by_25_mantissas` | `0x63a92` | `0x6ab90` | `0x5f7fa` | `0x64c56` | `0x5f860` | `0x6f8e2` | `0x67334` | `0x679f8` |
| `powers_of_ten_1_to_24_mantissas` | `0x63ba0` | `0x6ac9e` | `0x5f908` | `0x64d64` | `0x5f96e` | `0x6f9f0` | `0x67442` | `0x67b06` |
| `forth_character_classes` | `0x18f46` | `0x2904c` | `0x18aea` | `0x192fa` | `0x18de2` | `0x29580` | `0x28fbe` | `0x28c8c` |
| `forth_base_letters` | `0x191ea` | `0x292f0` | `0x18d8e` | `0x1959e` | `0x19086` | `0x29824` | `0x29262` | `0x28f30` |
| `forth_sine_table` | `0x19b90` | `0x29c96` | `0x19734` | `0x19f44` | `0x19a2c` | `0x2a1ca` | `0x29c08` | `0x298d6` |
| `fpga_readback_mask` | `0x20c39` | `0x304cb` | `0x20cff` | `0x21f67` | `0x21e3b` | `0x325c9` | `0x30edb` | `0x30f07` |
| `scpi_parameter_kind_errors` | `0x26c1e` | `0x3652e` | `0x2688e` | `0x2804c` | `0x279ca` | `0x39e9e` | `0x36e68` | `0x374a8` |
| `scpi_suffix_compare_tail` | `0x26c2a` | `0x3653a` | `0x2689a` | `0x28058` | `0x279d6` | `0x39eaa` | `0x36e74` | `0x374b4` |
| `scpi_multipliers` | `0x26d82` | `0x36692` | `0x269f2` | `0x281b0` | `0x27b2e` | `0x3a002` | `0x36fcc` | `0x3760c` |
| `status_negative_conditions` | `0x279b6` | `0x372c6` | `0x275e4` | `0x28de4` | `0x28720` | `0x3ac36` | `0x37c00` | `0x38240` |
| `status_register_set_ptr` | `0x27b30` | `0x37440` | `0x2775e` | `0x28f5e` | `0x2889a` | `0x3adb0` | `0x37d7a` | `0x383ba` |
| `scpi_error_messages` | `0x27ba6` | `0x374b6` | `0x277d4` | `0x28fd4` | `0x28910` | `0x3ae26` | `0x37df0` | `0x38430` |
| `status_report_messages` | `0x2bd2a` | `0x3be1e` | `0x2adf4` | `0x2d79a` | `0x2bf30` | `0x3fafe` | `0x3b808` | `0x3cc76` |
| `sample_values_defaults` | `0x307a4` | `0x406f4` | `0x2f7b0` | `0x322e4` | `0x308b6` | `0x44bea` | `0x400de` | `0x4139c` |
| `sample_values` | `0x1020e6` | `0x1027f8` | `0x101dd8` | `0x10285a` | `0x101dda` | `0x1024a2` | `0x10249e` | `0x102300` |
| `day_names` | `0x4dd26` | `0x54696` | `0x4cf3e` | `0x4f79a` | `0x4cf80` | `0x59466` | `0x52358` | `0x53e44` |
| `month_names` | `0x4dd76` | `0x546e8` | `0x4cf8c` | `0x4f824` | `0x4cfce` | `0x594ea` | `0x523aa` | `0x53ea8` |
| `command_monitor_queries` | `0x523d0` | `0x59f90` | `0x50e1c` | `0x554e0` | `0x50e5e` | `0x5e988` | `0x57be2` | `0x58858` |
| `psos_config_defaults` | `0x53f6c` | `0x5bb8a` | `0x511e8` | `0x55890` | `0x5122a` | `0x5ed0a` | `0x581bc` | `0x58dce` |
| `io_table_defaults` | `0x54420` | `0x5c042` | `0x516d8` | `0x55d48` | `0x5171a` | `0x5f1be` | `0x58670` | `0x59286` |
| `io_device_unused_stubs` | -- | -- | -- | -- | `0x517aa` | -- | -- | -- |
| `powers_of_ten_times_five_float` | `0x1298c` | `0x229e2` | `0x12846` | `0x129b8` | `0x12846` | `0x229a0` | `0x2290e` | `0x22988` |
| `float_decimal_exponent_floor` | `0x12a80` | `0x22ad6` | `0x1293a` | `0x12aac` | `0x1293a` | `0x22a94` | `0x22a02` | `0x22a7c` |
| `bcd_to_binary` | `0x24dd2` | `0x346e2` | `0x24a42` | `0x26200` | `0x25b7e` | `0x38052` | `0x3501c` | `0x3565c` |
| `binary_to_bcd` | `0x24e72` | `0x34782` | `0x24ae2` | `0x262a0` | `0x25c1e` | `0x380f2` | `0x350bc` | `0x356fc` |
| `diag_words` | -- | `0x2c6ae` | `0x1c5b4` | `0x1ca14` | `0x1c8ac` | -- | `0x2c86c` | `0x2c42c` |
| `duartb_echo_none` | `0x1d3d0` | -- | `0x1d278` | `0x1d61a` | `0x1d570` | `0x2dc4c` | -- | `0x2d1a8` |
| `forth_header_user` | `0x1ae72` | `0x2af78` | `0x1aa16` | `0x1b226` | `0x1ad0e` | `0x2b4ac` | `0x2aeea` | `0x2abb8` |
| `fpga_bitstream` | -- | -- | -- | -- | `0x20f18` | -- | -- | -- |
| `fpga_readback_mask_header` | -- | -- | -- | -- | `0x21e36` | -- | -- | -- |
| `rom_lane_sums_low` | -- | -- | -- | -- | `0x3fffc` | -- | -- | -- |
| `scpi_main_tree` | -- | -- | -- | -- | `0x53034` | -- | -- | -- |
| `scpi_trees` | `0x61218` | `0x68316` | `0x5cfae` | `0x6208a` | `0x5d014` | `0x6cd16` | `0x64ae8` | `0x651ac` |
| `pow_two_powers` | `0x65a7e` | `0x6cea4` | `0x617e6` | `0x66f6a` | `0x6184c` | `0x71bf6` | `0x69320` | `0x69d0c` |
| `pow_two_power_tails` | `0x65b06` | `0x6cf2c` | `0x6186e` | `0x66ff2` | `0x618d4` | `0x71c7e` | `0x693a8` | `0x69d94` |
| `sqrt` | `0x65b4e` | `0x6cf74` | `0x618b6` | `0x6703a` | `0x6191c` | `0x71cc6` | `0x693f0` | `0x69ddc` |
| `two_to_32` | `0x4139c` | `0x45a9a` | `0x41312` | `0x41350` | `0x41300` | `0x49e9e` | `0x44c46` | `0x45d6a` |
| `load_long_unit_step` | `0x32e32` | `0x4315e` | `0x31c2a` | `0x34d9c` | `0x32e26` | `0x4759c` | `0x42718` | `0x43cae` |
| `reset_cleared_ram` | `0x100bcc` | `0x100f5c` | `0x1009ec` | `0x101068` | `0x1009ec` | `0x100ca4` | `0x100c3c` | `0x100bf0` |
| `psos_kernel_data` | `0x103b24` | -- | `0x1037c4` | -- | `0x103948` | -- | -- | -- |
| `output_latch` | `0x300000` | `0x300000` | `0x300000` | `0x300000` | `0x300000` | `0x300000` | `0x300000` | `0x300000` |
| `fpga_port` | `0x304000` | `0x304000` | `0x304000` | `0x304000` | `0x304000` | `0x304000` | `0x304000` | `0x304000` |
| `efc_strobe` | `0x306000` | -- | `0x306000` | `0x306000` | `0x306000` | -- | -- | `0x306000` |
| `task_debug_message` | `0x1ee6a` | `0x2d762` | `0x1ecfe` | `0x1f268` | `0x1eff6` | `0x2f744` | `0x2e0e6` | `0x2e392` |
| `pll` | `0x102476` | `0x102bb2` | `0x10215a` | `0x102c14` | `0x102162` | `0x10286e` | `0x10282c` | `0x10269a` |
| `nv_clear_and_reset` | `0x45e66` | `0x4ae10` | `0x45cca` | `0x46730` | `0x45c92` | `0x4f4fa` | `0x496ca` | `0x4b1d2` |
| `status_preset_done` | `0x43566` | `0x4843a` | `0x43572` | `0x43d62` | `0x43546` | `0x4c884` | `0x46e8e` | `0x486e2` |
| `scpi_session_init` | `0x28df0` | -- | `0x28a06` | `0x2a21e` | `0x29b42` | `0x3c070` | -- | -- |
| `status_byte_set_bits` | `0x28fea` | `0x3890e` | `0x28c14` | `0x2a42c` | `0x29d50` | `0x3c26a` | `0x39234` | `0x39874` |
| `status_byte_clear_bits` | `0x28ffc` | `0x38920` | `0x28c26` | `0x2a43e` | `0x29d62` | `0x3c27c` | `0x39246` | `0x39886` |
| `status_sre_set` | `0x29010` | `0x38934` | `0x28c3a` | `0x2a452` | `0x29d76` | `0x3c290` | `0x3925a` | `0x3989a` |
| `system_init` | `0x12cfa` | `0x22d92` | `0x12bb4` | `0x12d68` | `0x12bb4` | `0x22d0e` | `0x22c7c` | `0x22cf6` |
| `memcpy` | `0x6314c` | `0x6a24a` | `0x5eee2` | `0x63fbe` | `0x5ef48` | `0x6ec4a` | `0x66a1c` | `0x670e0` |
| `fpga_write` | `0x40784` | `0x446f8` | `0x40756` | `0x40786` | `0x40756` | `0x4928a` | `0x44092` | `0x451c8` |
<!-- end address_tables.py -->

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
the installer's text are labeled too: `revision_text` (`"3543B"`),
`copyright_text`, `spoo_name` and
`dev_tab_header`; and `installer_cpu_register_test`
is a bare `rts` where the primary has
`cpu_register_test`, next after `psos_io_control` in
both.

<!-- address_tables.py revision_text copyright_text spoo_name dev_tab_header installer_cpu_register_test cpu_register_test -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `revision_text` | `0x1309c` | -- | `0x12eee` | `0x13048` | `0x12eee` | -- | -- | `0x23080` |
| `copyright_text` | -- | -- | `0x12ef3` | -- | `0x12ef4` | -- | -- | `0x23085` |
| `spoo_name` | `0x1fcf6` | `0x2f588` | `0x1fdbc` | `0x21024` | `0x20ef8` | `0x31686` | `0x2ff98` | `0x2ffc4` |
| `dev_tab_header` | -- | -- | `0x5169c` | -- | `0x516de` | -- | -- | -- |
| `installer_cpu_register_test` | `installer::0x103002` | `installer::0x10303a` | `installer::0x102ff2` | `installer::0x102ff2` | `installer::0x102ff2` | `installer::0x10303a` | `installer::0x103036` | `installer::0x10303a` |
| `cpu_register_test` | `0x174f8` | `0x2758c` | `0x171a6` | `0x177fc` | `0x1749e` | `0x27b3a` | `0x27642` | `0x27496` |
<!-- end address_tables.py -->

## The preserved region

`preserved_region` (`preserved_region_fields`, `0x94e`
bytes) is the RAM a warm restart restores (`restart.md`): a checksum
word, the word `restore`, a copy of `gps` at `+4`, of `pll` at
`+0x55e` and of `retained_block`'s `0x19` bytes at `+0x934`.  Each
`pllp_task` pass copies the three in, sets `restore` to
`PRESERVED_REGION_RESTORE` (1)
and stores `record_checksum` of the `0x94e` bytes.
`system_init` copies them back when the checksum matches,
RSR's EXT and POW bits (`0xc0`) are clear and `restore` is
`PRESERVED_REGION_RESTORE`; `nv_clear_and_reset` sets
`restore` to `PRESERVED_REGION_DISCARD` (0) and re-sums before
`trap #12`.  `crash_message` follows it, outside the sum.
The Z3815A 4010's is `0xc04` bytes, its `gps` at `+4`, its `pll` at
`+0x67c`, the ADC monitors at `+0xa6a` and
`retained_block`'s `0x19` bytes at `+0xbea` (`system_init`, `0x22e06`
to `0x22e48`).

`retained_block`'s `0x19` bytes are a block the code copies whole,
its length the difference of two addresses (`0x12bc4`, `0x47ab0`),
with defaults from `retained_block_defaults`; their users address each cell
alone, so each has its own label:

| Name | What the code does with it |
| ---- | -------------------------- |
| `led_alarm` | `status_summary_update` sets it while `status_summary` is not 0; `leds_update` lights bit 2 from it; `:LED:ALARm?` |
| `led_active`, `led_enabled` | `:LED:ACTive`'s and `:LED:ENABled`'s values (descriptors `scpi_param_LED_ACTive`, `scpi_param_LED_ENABled`); bits 1 and 0 |
| `holdover_recovery_auto` | `:ROSCillator:HOLDover:RECovery:AUTO`'s (`scpi_param_SOURce_ROSCillator_HOLDover_RECovery_AUTO`); clear, `enter_holdover` sets `pll.manual`; `pll_init` sets it |
| `survey_position_valid` | set in `gps_init_sequence`'s state `0xe` once `gps.average_count` is not 0; `:GPS:POSition?` fails without it while `nv_settings.douglas_state` is 0 |
| `survey_position` | `gps.average_latitude`, `_longitude` and `_height_msl` as integers, from the same state, which saves them as `nv_settings.position`; the query returns them |
| `max_loop_time` | ("The loop's state", above) |
| `holdover_duration_exceeded` | set by `holdover` and `holdover_recovery` once `pll.holdover_duration` passes `nv_settings.holdover_status_threshold`, with happening `'.'`; `status_summary` bit `0x20`; `:ROSCillator:HOLDover:DURation:STATus:THReshold:EXCeeded?` |

`retained_block` labels the block, typed `uint8_t[2]`
only, as `sample_values` is, since its other cells have their own
labels.  `retained_block`'s two bytes and `led_alarm_user` are only copied.  Two
setting descriptors no handler refers to lie between
`scpi_param_LED_ACTive` and `scpi_param_LED_ENABled`, as the
`:LED:ALARm` handlers lie between theirs: `scpi_param_LED_ALARm`,
value `led_alarm`, whose command is a query only, and
`scpi_param_LED_ALARm_USER`, value `led_alarm_user`,
the switch `:LED:ALARm:USER` "Provides a way to directly
set Alarm" with (097-z3801-01, p. 4-5); in this image its setter and
query (`0x2d996`, `0x2d99a`) are the stub `moveq #$e0,d0; rts`
(`outputs.md`), so nothing sets or reads the cell.

<!-- address_tables.py preserved_region retained_block pllp_task record_checksum system_init nv_clear_and_reset crash_message retained_block_defaults led_alarm leds_update led_active led_enabled scpi_param_LED_ACTive scpi_param_LED_ENABled holdover_recovery_auto scpi_param_SOURce_ROSCillator_HOLDover_RECovery_AUTO survey_position_valid survey_position max_loop_time holdover_duration_exceeded led_alarm_user scpi_param_LED_ALARm scpi_param_LED_ALARm_USER -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `preserved_region` | `0x100000` | `0x100000` | `0x100000` | `0x100000` | `0x100000` | `0x100000` | `0x100000` | `0x100000` |
| `retained_block` | `0x102182` | `0x1028b8` | `0x101e6e` | `0x10291a` | `0x101e70` | `0x102556` | `0x102534` | `0x1023b4` |
| `pllp_task` | `0x47716` | `0x4c84e` | `0x474f2` | `0x47fc4` | `0x47528` | `0x50d06` | `0x4b088` | `0x4cb34` |
| `record_checksum` | `0x3071c` | `0x4066c` | `0x2f728` | `0x3225c` | `0x3082e` | `0x44b62` | `0x40056` | `0x41314` |
| `system_init` | `0x12cfa` | `0x22d92` | `0x12bb4` | `0x12d68` | `0x12bb4` | `0x22d0e` | `0x22c7c` | `0x22cf6` |
| `nv_clear_and_reset` | `0x45e66` | `0x4ae10` | `0x45cca` | `0x46730` | `0x45c92` | `0x4f4fa` | `0x496ca` | `0x4b1d2` |
| `crash_message` | `0x100b2e` | `0x100ebe` | `0x10094e` | `0x100fca` | `0x10094e` | `0x100c04` | `0x100b9c` | `0x100b50` |
| `retained_block_defaults` | `0x30840` | `0x407b4` | `0x2f846` | `0x323a4` | `0x3094c` | `0x44c9e` | `0x40174` | `0x41450` |
| `led_alarm` | `0x102184` | `0x1028ba` | `0x101e70` | `0x10291c` | `0x101e72` | `0x102558` | `0x102536` | `0x1023b6` |
| `leds_update` | -- | -- | `0x464a8` | -- | `0x464de` | -- | -- | -- |
| `led_active` | `0x102186` | `0x1028bc` | `0x101e72` | `0x10291e` | `0x101e74` | `0x10255a` | `0x102538` | `0x1023b8` |
| `led_enabled` | `0x102187` | `0x1028bd` | `0x101e73` | `0x10291f` | `0x101e75` | `0x10255b` | `0x102539` | `0x1023b9` |
| `scpi_param_LED_ACTive` | `0x3397e` | `0x43c96` | `0x32a52` | `0x3599e` | `0x33cc6` | `0x4815c` | `0x43184` | `0x447b8` |
| `scpi_param_LED_ENABled` | `0x339d2` | `0x43cea` | `0x32aac` | `0x359f2` | `0x33d20` | `0x481b0` | `0x431d8` | `0x4480c` |
| `holdover_recovery_auto` | `0x102188` | `0x1028be` | `0x101e74` | `0x102920` | `0x101e76` | `0x10255c` | `0x10253a` | `0x1023ba` |
| `scpi_param_SOURce_ROSCillator_HOLDover_RECovery_AUTO` | `0x339ee` | `0x43d06` | `0x32aca` | `0x35a0e` | `0x33d3e` | `0x481cc` | `0x431f4` | `0x44828` |
| `survey_position_valid` | `0x102189` | `0x1028bf` | `0x101e75` | `0x102921` | `0x101e77` | `0x10255d` | `0x10253b` | `0x1023bb` |
| `survey_position` | `0x10218a` | `0x1028c0` | `0x101e76` | `0x102922` | `0x101e78` | `0x10255e` | `0x10253c` | `0x1023bc` |
| `max_loop_time` | `0x102196` | `0x1028d0` | `0x101e82` | `0x102932` | `0x101e84` | `0x10256a` | `0x102548` | `0x1023cc` |
| `holdover_duration_exceeded` | `0x10219a` | `0x1028d4` | `0x101e86` | `0x102936` | `0x101e88` | `0x10256e` | `0x10254c` | `0x1023d0` |
| `led_alarm_user` | -- | -- | `0x101e71` | -- | `0x101e73` | -- | -- | -- |
| `scpi_param_LED_ALARm` | -- | -- | `0x32a70` | -- | `0x33ce4` | -- | -- | -- |
| `scpi_param_LED_ALARm_USER` | -- | -- | `0x32a8e` | -- | `0x33d02` | -- | -- | -- |
<!-- end address_tables.py -->

## The clock record

`clock` (`clock_record`, `0x33` bytes) is the record the
`clock_record_` routines are given in A6, or reach through A4
(`get_date_time`): a checksum word, `uptime` at `+2`, the
date and time `get_date_time` returns at `+6` and `+0xa`, their month
table at `+0xe`, `gps_time` and `gps_date` at `+0x1a` and `+0x1e` with
theirs at `+0x22`, `minute_length` at `+0x2e`, `set` at `+0x2f` (the clock set since power-up: `set_timedate` sets it, `clock_init` clears it),
and `gps_utc_offset` and its flag at `+0x30` and `+0x32`.
`clock_record_checksum` sums `+2` to `+0x32`.
`clock_init`, given a nonzero argument or finding the
checksum bad, stores both month tables as 31, 0, 31, 30, 31,
30, 31, 31, 30, 31, 30, 31, `clock_set_leap_year` setting
February, and `minute_length` 60.  `clock_record_advance`
ends the minute at `minute_length`, and `clock_record_advance_utc`
too; `clock_record_derive` stores `utc_to_local`
of `gps_time` and `gps_date` at `+6` and `+0xa`.

The clock events `leap_minute_59_arm` and
`leap_minute_61_arm`, which `leap_event_schedule_gps`
queues, make the minute 59 or 61 seconds
and set `leap_minute_pending`; at that minute's end
`clock_record_advance` clears it, sets `clock_change_applied`, calls
`leap_settings_clear`, takes 1 from `gps_utc_offset` after
59 or adds 1 after 61, and the minute is 60 seconds again.
`offset_step_down_arm` and `offset_step_up_arm`,
which `leap_event_schedule_utc` queues for a 59- or
61-second minute, set `offset_step` (a word) to -1 or 1 and
`offset_step_pending`; when `clock.time` reaches
`offset_step_time`, which `leap_event_schedule_utc`
sets to 24:00:00 of the leap date moved by the offset as it
will be, `clock_record_advance` clears the flag, sets
`clock_change_applied`, calls `leap_settings_clear` (`0x135de`, as at
`0x13532` at the minute's end) and adds the step to `gps_utc_offset`.
`clock_init` clears the four.

So the clock itself takes a pending leap second out of the NV settings
as it applies it: `leap_settings_clear` clears `nv_settings.leap_pending`
(`0x101ece`), and `pllp_task`, finding
`clock_change_applied`, saves the settings (`nv_save`).
`:PTIMe:LEAPsecond:STATe?` (`0x2deb8`; 097-59551-02, p. 5-63) gives
that byte, so it reads 0 at once.  The status screen's "leap second
pending" (097-z3801-01, p. 3-21) is not from it: `status_snapshot`
copies `gps.leap_second_pending` (`0x100fa4`) at `0x4a7c2`, the byte of
the last `@@Bj` answer, which stays until another comes or `gps_init`
clears `gps`.  `gps_leap_sequence`, once it has asked,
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

<!-- address_tables.py leap_settings_clear clock get_date_time clock_init clock_record_checksum clock_set_leap_year clock_record_advance clock_record_advance_utc clock_record_derive leap_minute_59_arm leap_minute_61_arm leap_minute_pending offset_step_down_arm offset_step_up_arm leap_event_schedule_utc offset_step offset_step_pending offset_step_time pllp_task gps_leap_sequence pps_message pps_interrupt pps_wait_time pps_init es_compare_wraps timecode_compare_wraps es_schedule timecode_schedule nv_settings gps_init gps mutex_clear -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `leap_settings_clear` | `0x46572` | `0x4b616` | `0x463b2` | `0x46ee8` | `0x4637a` | `0x4fcb0` | `0x49db4` | `0x4b8e0` |
| `clock` | `0x100b98` | `0x100f28` | `0x1009b8` | `0x101034` | `0x1009b8` | `0x100c6e` | `0x100c06` | `0x100bba` |
| `get_date_time` | `0x13a0c` | `0x23a8a` | `0x136fe` | `0x139da` | `0x136fe` | `0x23a04` | `0x23820` | `0x23998` |
| `clock_init` | `0x13c3a` | `0x23cb8` | `0x13908` | `0x13c08` | `0x13908` | `0x23c32` | `0x23a4e` | `0x23bc6` |
| `clock_record_checksum` | `0x137b6` | `0x23834` | `0x134a8` | `0x13784` | `0x134a8` | `0x237ae` | `0x235ca` | `0x23742` |
| `clock_set_leap_year` | `0x13c16` | `0x23c94` | `0x138e4` | `0x13be4` | `0x138e4` | `0x23c0e` | `0x23a2a` | `0x23ba2` |
| `clock_record_advance` | `0x13810` | `0x2388e` | `0x13502` | `0x137de` | `0x13502` | `0x23808` | `0x23624` | `0x2379c` |
| `clock_record_advance_utc` | `0x138fe` | `0x2397c` | `0x135f0` | `0x138cc` | `0x135f0` | `0x238f6` | `0x23712` | `0x2388a` |
| `clock_record_derive` | `0x13bb4` | `0x23c32` | `0x13882` | `0x13b82` | `0x13882` | `0x23bac` | `0x239c8` | `0x23b40` |
| `leap_minute_59_arm` | `0x13974` | `0x239f2` | `0x13666` | `0x13942` | `0x13666` | `0x2396c` | `0x23788` | `0x23900` |
| `leap_minute_61_arm` | `0x1397a` | `0x239f8` | `0x1366c` | `0x13948` | `0x1366c` | `0x23972` | `0x2378e` | `0x23906` |
| `leap_minute_pending` | `0x100da8` | `0x101138` | `0x100bc8` | `0x101244` | `0x100bc8` | `0x100e80` | `0x100e18` | `0x100dcc` |
| `offset_step_down_arm` | `0x139b0` | `0x23a2e` | `0x136a2` | `0x1397e` | `0x136a2` | `0x239a8` | `0x237c4` | `0x2393c` |
| `offset_step_up_arm` | `0x139ca` | `0x23a48` | `0x136bc` | `0x13998` | `0x136bc` | `0x239c2` | `0x237de` | `0x23956` |
| `leap_event_schedule_utc` | `0x10656` | `0x20656` | `0x10656` | `0x10656` | `0x10656` | `0x20656` | `0x20656` | `0x20656` |
| `offset_step` | `0x100dae` | `0x10113e` | `0x100bce` | `0x10124a` | `0x100bce` | `0x100e86` | `0x100e1e` | `0x100dd2` |
| `offset_step_pending` | `0x100da9` | `0x101139` | `0x100bc9` | `0x101245` | `0x100bc9` | `0x100e81` | `0x100e19` | `0x100dcd` |
| `offset_step_time` | `0x100daa` | `0x10113a` | `0x100bca` | `0x101246` | `0x100bca` | `0x100e82` | `0x100e1a` | `0x100dce` |
| `pllp_task` | `0x47716` | `0x4c84e` | `0x474f2` | `0x47fc4` | `0x47528` | `0x50d06` | `0x4b088` | `0x4cb34` |
| `gps_leap_sequence` | `0x46f64` | `0x4c006` | `0x46d62` | `0x47944` | `0x46d98` | `0x506a6` | `0x4a8aa` | `0x4c32c` |
| `pps_message` | `0x100d8c` | `0x10111c` | `0x100bac` | `0x101228` | `0x100bac` | `0x100e64` | `0x100dfc` | `0x100db0` |
| `pps_interrupt` | `0x12f5e` | `0x22f38` | `0x12db6` | `0x12f08` | `0x12db6` | `0x22f52` | `0x22ec0` | `0x22f48` |
| `pps_wait_time` | `0x1304c` | `0x2302c` | `0x12e9e` | `0x12ff8` | `0x12e9e` | `0x23040` | `0x22fa8` | `0x23030` |
| `pps_init` | `0x12fd2` | `0x22fb2` | `0x12e24` | `0x12f76` | `0x12e24` | `0x22fc6` | `0x22f2e` | `0x22fb6` |
| `es_compare_wraps` | -- | -- | -- | `0x10124c` | `0x100bd0` | `0x100e88` | `0x100e20` | -- |
| `timecode_compare_wraps` | `0x100db0` | `0x101140` | `0x100bd0` | `0x10124e` | `0x100bd2` | `0x100e90` | `0x100e22` | `0x100dd4` |
| `es_schedule` | -- | -- | -- | `0x143c0` | `0x1406a` | `0x246fa` | `0x2420e` | -- |
| `timecode_schedule` | `0x140d0` | `0x24140` | `0x13d72` | `0x142f0` | `0x13fa6` | `0x2459a` | `0x24146` | `0x24074` |
| `nv_settings` | `0x10219c` | `0x1028d6` | `0x101e88` | `0x102938` | `0x101e8a` | `0x102570` | `0x10254e` | `0x1023d2` |
| `gps_init` | `0x4c90c` | `0x52e5c` | `0x4beb4` | `0x4dc16` | `0x4bef6` | `0x57c04` | `0x50b1e` | `0x52a16` |
| `gps` | `0x100e50` | `0x1011e0` | `0x100c68` | `0x1012e8` | `0x100c6a` | `0x100f2c` | `0x100ebc` | `0x100e66` |
| `mutex_clear` | `0x104d2` | `0x204d2` | `0x104d2` | `0x104d2` | `0x104d2` | `0x204d2` | `0x204d2` | `0x204d2` |
<!-- end address_tables.py -->

`pps_message` (`pps_exchange_message`, `0x18` bytes) is what
`pps_interrupt` sends `pps_exchange` each 1PPS, the GPS
time and date at `+8` and `+0xc`; `pps_wait_time` receives
into it and returns those two, and `pps_init` clears its
`0x18` bytes with `mutex_clear`.  `es_compare_wraps` and
`timecode_compare_wraps` are the high words of
`es_schedule`'s and `timecode_schedule`'s
delays: the output compare 4 or 3 matches `primary_user_87` or `_86`
lets pass, counting down, before it sends `es_message` or
`tcode_message`.

## The fatal messages

`float_exception_message` and `program_end_message`
are length-prefixed, a count byte and the text, for
`fatal_error_with_code`.  `float_exception_report`
writes a name of at most 22 characters and at most 8 of a
routine name from `0x100bd5`, so the 32 bytes to `0x100bf3`.
`program_end_report` writes "Prog end, returned ", a sign
and the value from `0x100bf5`, its digits built backward from the
`0xff` it stores at `0x100c21`, the 46 bytes' last; `selftest`
follows.

<!-- address_tables.py float_exception_message program_end_message fatal_error_with_code float_exception_report program_end_report selftest -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `float_exception_message` | `0x100db2` | `0x101142` | `0x100bd2` | `0x101250` | `0x100bd4` | `0x100e92` | `0x100e24` | `0x100dd6` |
| `program_end_message` | `0x100dd2` | `0x101162` | `0x100bf2` | `0x101270` | `0x100bf4` | `0x100eb2` | `0x100e44` | `0x100df6` |
| `fatal_error_with_code` | `0x1ed70` | `0x2d668` | `0x1ec04` | `0x1f16e` | `0x1eefc` | `0x2f64a` | `0x2dfec` | `0x2e298` |
| `float_exception_report` | `0x14198` | `0x24210` | `0x13e36` | `0x14484` | `0x1412e` | `0x2479a` | `0x242d2` | `0x2413c` |
| `program_end_report` | `0x14a16` | `0x24aaa` | `0x146c4` | `0x14d1a` | `0x149bc` | `0x25028` | `0x24b60` | `0x249b4` |
| `selftest` | `0x100e02` | `0x101192` | `0x100c22` | `0x1012a0` | `0x100c24` | `0x100ee2` | `0x100e74` | `0x100e26` |
<!-- end address_tables.py -->

## The console's dictionary

`pforth_dictionary_init` gets the dictionary's segment with
`trap #3` service 8 and stores it in `pforth_dictionary_next`
and `pforth_dictionary_start`, the segment
plus its size in `pforth_dictionary_end`, which nothing
reads, and `forth_header_user` in `pforth_latest_word`; on an error
it zeroes the first three.  `pforth_define_word` builds a
word at `pforth_dictionary_next` and stores its end there, and
`pforth_link_word` stores `pforth_latest_word` in the new
word and the word in `pforth_latest_word`.  `console_task_create`
passes `pforth_dictionary_start` to service 10, and the
code it starts the task at, `console_task`, loads A4, the
dictionary pointer, from `pforth_dictionary_next`.  It first gives
the task `console_exception_hook` through
`exception_hook_set_task`, which would print
`exception_name`'s string and enter `forth_abort`; but
`exception_hook_get` reads a task's hook only while `exception_hook_per_task`
is set, and only `exception_hook_enable_per_task`, which nothing refers to, sets
it.  `exception_hook_set`, which sets the global hook, and `exception_hook_clear_task`, which
clears the task's, are not referred to either.

A word's header (`pforth_word_header`, 12 bytes and the name) is a
link to the word before, its code, a word `forth_interpret` reads as
the bytes to copy for an inline word, a word of flags
(`pforth_word_flag`: compile only, hidden, immediate, inline), and the
name with its NUL, padded to even with `0xff`.  The kernel's 154 are
in ROM, one run from `0x1a296` to `0x1ad20`, between the kernel's code
and `forth_user` (`0x1ad20`), which pushes the latest,
`forth_header_user`; the run's first, `0x1a296`, has a
null link.  `SmartClockSetup.java` walks the links from
`forth_header_user` after the names and types each header and its name,
labeling it `forth_header_WORD`, the word spelled as the `pforth=`
names spell it (`forth_header_over` at `0x1a296`), and its name
`forth_header_WORD_name`; it refuses a header
that overlaps a function.  Each header's code is the routine the
word list (`docs/firmware/pforth/z3805a-3543b.txt`) gives its word.  The diagnostic words are a table instead, `diag_words`
(`diag_word_entry`, `0x26` bytes): the code, a 26-byte
name and the argument and result counts that `diag_words_define`
passes `pforth_define_word`, which builds each a header in
RAM.

<!-- address_tables.py pforth_dictionary_init pforth_dictionary_next pforth_dictionary_start pforth_dictionary_end forth_header_user forth_header_over pforth_latest_word pforth_define_word pforth_link_word console_task_create console_task console_exception_hook exception_hook_set_task exception_hook_per_task exception_hook_enable_per_task exception_hook_set exception_hook_clear_task diag_words diag_words_define -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `pforth_dictionary_init` | `0x1ae8c` | `0x2af92` | `0x1aa30` | `0x1b240` | `0x1ad28` | `0x2b4c6` | `0x2af04` | `0x2abd2` |
| `pforth_dictionary_next` | `0x100bd2` | `0x100f62` | `0x1009f2` | `0x10106e` | `0x1009f2` | `0x100caa` | `0x100c42` | `0x100bf6` |
| `pforth_dictionary_start` | `0x100bd6` | `0x100f66` | `0x1009f6` | `0x101072` | `0x1009f6` | `0x100cae` | `0x100c46` | `0x100bfa` |
| `pforth_dictionary_end` | `0x100bda` | `0x100f6a` | `0x1009fa` | `0x101076` | `0x1009fa` | `0x100cb2` | `0x100c4a` | `0x100bfe` |
| `forth_header_user` | `0x1ae72` | `0x2af78` | `0x1aa16` | `0x1b226` | `0x1ad0e` | `0x2b4ac` | `0x2aeea` | `0x2abb8` |
| `forth_header_over` | -- | -- | -- | -- | `0x1a296` | -- | -- | -- |
| `pforth_latest_word` | `0x100bce` | `0x100f5e` | `0x1009ee` | `0x10106a` | `0x1009ee` | `0x100ca6` | `0x100c3e` | `0x100bf2` |
| `pforth_define_word` | `0x1aeee` | `0x2aff4` | `0x1aa92` | `0x1b2a2` | `0x1ad8a` | `0x2b528` | `0x2af66` | `0x2ac34` |
| `pforth_link_word` | `0x1af9a` | `0x2b0a0` | `0x1ab3e` | `0x1b34e` | `0x1ae36` | `0x2b5d4` | `0x2b012` | `0x2ace0` |
| `console_task_create` | `0x1afc0` | `0x2b0c6` | `0x1ab64` | `0x1b374` | `0x1ae5c` | `0x2b5fa` | `0x2b038` | `0x2ad06` |
| `console_task` | `0x1b040` | `0x2b146` | `0x1abe4` | `0x1b3f4` | `0x1aedc` | `0x2b67a` | `0x2b0b8` | `0x2ad86` |
| `console_exception_hook` | `0x18fc6` | `0x290cc` | `0x18b6a` | `0x1937a` | `0x18e62` | `0x29600` | `0x2903e` | `0x28d0c` |
| `exception_hook_set_task` | `0x11a08` | `0x21a32` | `0x118c2` | `0x11a08` | `0x118c2` | `0x219fc` | `0x2198a` | `0x21a08` |
| `exception_hook_per_task` | `0x1039a4` | `0x104432` | `0x103650` | `0x10479a` | `0x1037d4` | `0x10434a` | `0x103d36` | `0x103e96` |
| `exception_hook_enable_per_task` | `0x119fc` | `0x21a26` | `0x118b6` | `0x119fc` | `0x118b6` | `0x219f0` | `0x2197e` | `0x219fc` |
| `exception_hook_set` | `0x11a1e` | `0x21a48` | `0x118d8` | `0x11a1e` | `0x118d8` | `0x21a12` | `0x219a0` | `0x21a1e` |
| `exception_hook_clear_task` | `0x11a3a` | `0x21a64` | `0x118f4` | `0x11a3a` | `0x118f4` | `0x21a2e` | `0x219bc` | `0x21a3a` |
| `diag_words` | -- | `0x2c6ae` | `0x1c5b4` | `0x1ca14` | `0x1c8ac` | -- | `0x2c86c` | `0x2c42c` |
| `diag_words_define` | `0x1c1b2` | `0x2c0f4` | `0x1be96` | `0x1c3f6` | `0x1c18e` | `0x2c868` | `0x2c22e` | `0x2bda8` |
<!-- end address_tables.py -->

## The GPS task's link

`gps_task_state` (`gps_process_state`) is `gpsm_task`'s
state, which `gps_print_process_monitor`
prints as "Task Idle" (0), "Send Command" (1) or "Wait for Response"
(2): idle, it takes a request from `gps_requests`; sending, it builds
the script's next step into `gps_command_message` (80
bytes, to `gps_last_program_message`) with `gps_request_build` and
sends it with `drta_send_message`; waiting, it matches the response or
retries.  `gps_link_reset` clears it.  `gps_receive`
frames a response: `gps_response_lookup` gives
its index among the 49 IDs of `oncore_messages`,
`gps_response_index`, and its length, `gps_response_length`, and
`gps_response_remaining` counts the length less 6 down to
the checksum byte.

`gps_commands_blocked`, set by `disable_gps_cmds`
(`diag_disable_gps_cmds`, `0x1b74e`), makes `gpsm_task` answer a class
0 or 1 request with code 0 instead of running it, and the GPS Process
Monitor print "GPS receiver commands are blocked".
`status_screen_print_interval` is `pstat`'s argument made
negative (`diag_pstat`, `0x1b766`): while it is not 0 `gpsm_task`
takes `status_screen_snapshot` and prints it, at once while it is
negative, which it then makes positive, and then each time that many
seconds have passed.  `gps_init` clears both.
The 58503A 3704's `diag_disable_gps_cmds` and `diag_pstat` are at
`0x1b76e` and `0x1b786`, the Z3801A 3543's at `0x1b456` and `0x1b46e`.

`gps_request_post` sets `command_monitor_result`
to `GPS_RESULT_PENDING` (9) for a request from
`GPS_SENDER_COMMAND_MONITOR` (3), and `status_monitor_result`
for any other, `GPS_SENDER_STATUS_MONITOR`'s (4);
`gps_count_response` stores the request's result code
there in place of sending it to `plla`.  `command_monitor`
waits on each while it is `GPS_RESULT_PENDING`.
`status_without_traim_count` is its count of `@@Ba` with a
new time since the last `@@Bn`, while `gps.raim.rate` is set; at 7 the
status monitor requests the messages again.

The Z3815A 4010's `gps_command_message` is 89 bytes, after
`gps_counts`, which `gps_request_build` builds into.  Its
`gps_periodic` (`gps_periodic_state`, 8 bytes, to
`status_screen_print_interval`) is its own: `gps_periodic_send`,
which tps's commit calls (`0x5d118`), sends one sentence a
call, by its stage (`+0x00`, `gps_periodic_stage`): the query of the
setting in `query_code` (`+0x02`), which `gpsm_task` stores when it
sends a setting whose descriptor has a query (`0x58220`) and which
the send clears to `GPS_REQUEST_NONE`, counting the query in `queries`
(`+0x04`), up to four in a row; else `gps_periodic_gsv` (`$PFEC,GPint,GSV00`);
and `gps_periodic_anc` (`$PFEC,GPint,anc00`)
once `sends` (`+0x06`) reaches 59, which then
counts again from 0.  Each sentence is a `gps_fixed_sentence`, its text
and length.  `gps_init` sets it up: stage 0, no query
(`0x57c2c` to `0x57c38`).

<!-- address_tables.py gps_command_message gps_commands_blocked status_screen_print_interval gps_task_state gpsm_task gps_print_process_monitor gps_link_reset gps_receive gps_response_lookup oncore_messages gps_response_index gps_response_length gps_response_remaining gps_init gps_request_post command_monitor_result status_monitor_result gps_count_response command_monitor status_without_traim_count gps_periodic gps_periodic_send gps_periodic_gsv gps_periodic_anc diag_disable_gps_cmds diag_pstat -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `gps_command_message` | `0x10155c` | `0x10196b` | `0x1011c4` | `0x101acf` | `0x1011c6` | `0x101658` | `0x101647` | `0x101592` |
| `gps_commands_blocked` | `0x1013f8` | `0x1017fe` | `0x1011c2` | `0x101a12` | `0x1011c4` | `0x1015a4` | `0x1014da` | `0x101426` |
| `status_screen_print_interval` | `0x1013f9` | `0x1017ff` | `0x1011c3` | `0x101a1c` | `0x1011c5` | `0x1015ae` | `0x1014db` | `0x101427` |
| `gps_task_state` | `0x101604` | `0x101a12` | `0x10139a` | `0x101b86` | `0x10139c` | `0x101710` | `0x1016ee` | `0x10163a` |
| `gpsm_task` | `0x4c9c0` | `0x52f30` | `0x4bf08` | `0x4de70` | `0x4bf4a` | `0x57e3c` | `0x50bf2` | `0x52af8` |
| `gps_print_process_monitor` | `0x4d55e` | `0x53a18` | `0x4ca2a` | `0x4ebc8` | `0x4ca6c` | `0x58cb2` | `0x516da` | `0x53666` |
| `gps_link_reset` | `0x4c97e` | `0x52ee8` | `0x4bef8` | `0x4dcc2` | `0x4bf3a` | `0x57c90` | `0x50baa` | `0x52aa6` |
| `gps_receive` | `0x4c124` | `0x52652` | `0x4b804` | `0x4d502` | `0x4b846` | `0x57510` | `0x50314` | `0x521f8` |
| `gps_response_lookup` | `0x4c090` | `0x525c4` | `0x4b76a` | -- | `0x4b7ac` | -- | `0x50286` | `0x5216a` |
| `oncore_messages` | `0x51178` | `0x58ae0` | `0x4fe8c` | -- | `0x4fece` | -- | `0x56732` | `0x575d8` |
| `gps_response_index` | `0x1015fe` | `0x101a0c` | `0x101394` | `0x101b82` | `0x101396` | `0x10170c` | `0x1016e8` | `0x101634` |
| `gps_response_length` | `0x101600` | `0x101a0e` | `0x101396` | -- | `0x101398` | -- | `0x1016ea` | `0x101636` |
| `gps_response_remaining` | `0x101602` | `0x101a10` | `0x101398` | -- | `0x10139a` | -- | `0x1016ec` | `0x101638` |
| `gps_init` | `0x4c90c` | `0x52e5c` | `0x4beb4` | `0x4dc16` | `0x4bef6` | `0x57c04` | `0x50b1e` | `0x52a16` |
| `gps_request_post` | `0x4c722` | `0x52c64` | `0x4bcea` | `0x4da42` | `0x4bd2c` | `0x57a3e` | `0x50926` | `0x527fe` |
| `command_monitor_result` | `0x1016aa` | `0x101ab8` | `0x101426` | `0x101c38` | `0x101428` | `0x1017c2` | `0x101794` | `0x1016e0` |
| `status_monitor_result` | `0x1016ab` | `0x101ab9` | `0x101427` | `0x101c39` | `0x101429` | `0x1017c3` | `0x101795` | `0x1016e1` |
| `gps_count_response` | `0x4c2ca` | `0x52800` | `0x4b9a4` | `0x4d5d2` | `0x4b9e6` | `0x575da` | `0x504c2` | `0x523a6` |
| `command_monitor` | `0x4bce6` | `0x520e2` | `0x4b42c` | `0x4d020` | `0x4b46e` | `0x57136` | `0x4fda4` | `0x51db4` |
| `status_without_traim_count` | `0x1016ac` | -- | `0x101428` | -- | `0x10142a` | `0x1017c4` | -- | -- |
| `gps_periodic` | -- | -- | -- | `0x101a14` | -- | `0x1015a6` | -- | -- |
| `gps_periodic_send` | -- | -- | -- | `0x4dd04` | -- | `0x57cd8` | -- | -- |
| `gps_periodic_gsv` | -- | -- | -- | `0x4f7da` | -- | `0x594a6` | -- | -- |
| `gps_periodic_anc` | -- | -- | -- | `0x4f7f4` | -- | `0x594c0` | -- | -- |
| `diag_disable_gps_cmds` | `0x1b76e` | `0x2b86e` | `0x1b456` | `0x1bb1c` | `0x1b74e` | `0x2be22` | `0x2b7ee` | `0x2b4f6` |
| `diag_pstat` | `0x1b786` | `0x2b886` | `0x1b46e` | `0x1bb34` | `0x1b766` | `0x2be3a` | `0x2b806` | `0x2b50e` |
<!-- end address_tables.py -->

## The status snapshots

`status_snapshot` fills a `status_snapshot_record`, `0x12e`
bytes, under a raised interrupt mask, and `status_screen`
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
whose mode its switch at `0x4a9d0` takes from the
snapshot's second byte: five 6-byte `status_screen_mode_line`s, a mode
and its text, "Locked to " for 3, "Recovery" 2, "Holdover" 1 and
"Power-up" 0, and mode 4 with no text, which ends the table.
There are three, end to end but for two cells:

<!-- address_tables.py status_screen_snapshot status_snapshot_latest status_snapshot_flagged status_screen_print status_snapshot status_screen status_screen_mode_lines status_snapshot_last_time status_snapshots_frozen gps_print_1pps status_screen_snapshots gpsx_send gpsx_arguments gps_init_sequence gpsx_sent_count plla_received_count plla_failed_count plla_unknown_count plla_unexpected_count pll_scpi_complete gps_diag_complete douglas_log_event pll_scpi_needs_loop pll_scpi_send_to_loop first_satellite_logged powerup interval_wait_reading interval_next_reading interval_tick_wait interval_rearm interval_armed_without_pps -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 | Taken by |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- | -------- |
| `status_screen_snapshot` | `0x1016ae` | -- | `0x10142a` | `0x101c3c` | `0x10142c` | -- | `0x101798` | -- | `gpsm_task`'s `pstat` print, `status_screen_print` (`:SYSTem:PRINt?`) and `gps_console_request` (`0x4c572`) |
| `status_snapshot_latest` | `0x10181e` | -- | `0x10155e` | -- | `0x101560` | `0x101ab8` | -- | `0x1019c8` | `status_snapshot_update` (`0x4c870`), at each `@@Ea` but those below |
| `status_snapshot_flagged` | `0x101988` | -- | `0x10168c` | -- | `0x10168e` | `0x101c2e` | -- | `0x101b38` | the same, at an `@@Ea` of 03:14:07 or 06:28:15, copying the command log beside it |
| `status_screen_print` | `0x4b6ec` | `0x51a4c` | `0x4af94` | `0x4c9aa` | `0x4afd6` | `0x56b0c` | `0x4f710` | `0x5173a` |  |
| `status_snapshot` | `0x4ac56` | `0x50ee0` | `0x4a5f4` | `0x4be7a` | `0x4a636` | `0x55d1e` | `0x4ebbc` | `0x50c3c` |  |
| `status_screen` | `0x4af48` | `0x51214` | `0x4a8a8` | `0x4c1ae` | `0x4a8ea` | `0x560a0` | `0x4eef0` | `0x50ede` |  |
| `status_screen_mode_lines` | -- | -- | `0x4cff0` | -- | `0x4d032` | `0x5954e` | `0x5240e` | -- |  |
| `status_snapshot_last_time` | `0x10181a` | `0x101dfa` | `0x10155a` | `0x101e54` | `0x10155c` | `0x101ab4` | `0x101ad6` | `0x1019c4` |  |
| `status_snapshots_frozen` | `0x101818` | `0x101df8` | `0x101558` | `0x101e52` | `0x10155a` | `0x101ab2` | `0x101ad4` | `0x1019c2` |  |
| `gps_print_1pps` | `0x4d4d4` | -- | `0x4c9a0` | -- | `0x4c9e2` | `0x58c28` | -- | `0x535dc` |  |
| `status_screen_snapshots` | -- | `0x101abc` | -- | -- | -- | `0x1017c6` | -- | `0x1016e2` |  |
| `gpsx_send` | `0x467ea` | `0x4b890` | `0x46600` | `0x471d2` | `0x46636` | `0x4ff2c` | `0x4a13c` | `0x4bb50` |  |
| `gpsx_arguments` | `0x1028d0` | `0x10331a` | `0x1025a2` | `0x10337e` | `0x1025ac` | `0x102cd0` | `0x102c80` | `0x102af2` |  |
| `gps_init_sequence` | `0x46a00` | `0x4ba9e` | `0x46802` | `0x473e0` | `0x46838` | `0x50142` | `0x4a34a` | `0x4bd66` |  |
| `gpsx_sent_count` | `0x1028bc` | `0x103306` | `0x10258e` | `0x10336a` | `0x102598` | `0x102cbc` | `0x102c6c` | `0x102ade` |  |
| `plla_received_count` | `0x1028c0` | `0x10330a` | `0x102592` | `0x10336e` | `0x10259c` | `0x102cc0` | `0x102c70` | `0x102ae2` |  |
| `plla_failed_count` | `0x1028cc` | `0x103316` | `0x10259e` | `0x10337a` | `0x1025a8` | `0x102ccc` | `0x102c7c` | `0x102aee` |  |
| `plla_unknown_count` | `0x1028c4` | `0x10330e` | `0x102596` | `0x103372` | `0x1025a0` | `0x102cc4` | `0x102c74` | `0x102ae6` |  |
| `plla_unexpected_count` | `0x1028c8` | `0x103312` | `0x10259a` | `0x103376` | `0x1025a4` | `0x102cc8` | `0x102c78` | `0x102aea` |  |
| `pll_scpi_complete` | `0x43416` | `0x482ea` | `0x433e2` | `0x43c12` | `0x433b6` | `0x4c734` | `0x46d3e` | `0x48592` |  |
| `gps_diag_complete` | `0x4345c` | `0x48330` | `0x43428` | `0x43c58` | `0x433fc` | `0x4c77a` | `0x46d84` | `0x485d8` |  |
| `douglas_log_event` | `0x102352` | `0x102a9c` | `0x102038` | `0x102afe` | `0x102040` | `0x10274a` | `0x10270a` | `0x102584` |  |
| `pll_scpi_needs_loop` | `0x42db0` | `0x47c40` | `0x42da4` | `0x43568` | `0x42d78` | `0x4c0bc` | `0x466c8` | `0x47f02` |  |
| `pll_scpi_send_to_loop` | `0x42dfc` | `0x47c8c` | `0x42df0` | `0x435b4` | `0x42dc4` | `0x4c108` | `0x46714` | `0x47f4e` |  |
| `first_satellite_logged` | `0x102474` | `0x102bb0` | `0x102158` | `0x102c12` | `0x102160` | `0x10286c` | `0x10282a` | `0x102698` |  |
| `powerup` | `0x46072` | `0x4b102` | `0x45ec6` | `0x469c2` | `0x45e8e` | `0x4f76a` | `0x498a8` | `0x4b3d6` |  |
| `interval_wait_reading` | `0x45272` | `0x4a274` | `0x45174` | `0x45b92` | `0x4513c` | `0x4e7ba` | `0x48b62` | `0x4a490` |  |
| `interval_next_reading` | `0x450e0` | `0x4a0f4` | `0x44ff4` | `0x45a12` | `0x44fbc` | `0x4e5bc` | `0x489de` | `0x4a338` |  |
| `interval_tick_wait` | `0x10238c` | `0x102ac4` | `0x102072` | `0x102b26` | `0x10207a` | `0x102784` | `0x102744` | `0x1025ac` |  |
| `interval_rearm` | `0x451fa` | `0x4a1fc` | `0x450fc` | `0x45b1a` | `0x450c4` | `0x4e742` | `0x48aea` | `0x4a42e` |  |
| `interval_armed_without_pps` | `0x10238e` | `0x102ac6` | `0x102073` | `0x102b28` | `0x10207b` | `0x102786` | `0x102745` | `0x1025ae` |  |
<!-- end address_tables.py -->

`status_snapshot_last_time` is the `@@Ea` time
`status_snapshot_update` was last given; one of those two times twice in
a row sets `status_snapshots_frozen`, after which it takes
no more, and `gps_print_1pps` prints the last two and the
log's copy instead of "(no GPS receiver errors were logged)".
`gpsm_task` clears both.

The Z3815A 4010's record is `0x176` bytes and its own: the 58503A's
fields reordered, the TI reading at `+0x0c`, the satellite sets at
`+0x36` and lists at `+0x60` and `+0xe0`, the references' at `+0x124`,
the date and time at `+0x138` with the time zone after them, and six of
this image's, the two bytes the screen's card heading reads first,
`gps.engine` and the byte after it at `+0x134`, the height's type at
`+0x164`, and two alarm words and a flag after the hardware condition
(`+0x170` to `+0x174`).  It keeps four: `status_screen_snapshots`,
the screen's two, which `status_screen_print`
picks by its first argument, `status_snapshot_latest` and
`status_snapshot_flagged`
([`records/firmware-z3815a-4010-waves.md`](../records/firmware-z3815a-4010-waves.md);
its `check-layout.c`).
`gpsx_send` copies its four arguments to `gpsx_arguments`
and points its message at them.  It copies all four
whatever the request, so `gps_init_sequence` keeps them as
one array on its stack, typed by a `local` row, which a request of one
long fills only the first of.  Five longs `pllp_task`
clears at its start are only counted: `gpsx_sent_count`,
`gpsx_send`'s messages; `plla_received_count`, the
messages it takes from `plla`; `plla_failed_count`, those
with a nonzero code; `plla_unknown_count`, those neither
an acknowledgment (kind 1) nor a completion (kind 2); and
`plla_unexpected_count`, acknowledgments with none awaited
and the completions `pll_scpi_complete` and
`gps_diag_complete` find no reply pending for, which they
count through the pointer they are given.

`douglas_log_event` is what a `:DOUGlas:STATe` request
logs: `pll_scpi_command` clears it, `pll_scpi_needs_loop`
and `pll_scpi_send_to_loop` set 4 when the request sets the
state from 0 and 3 when it clears it, and `finish_scpi_cmd` then calls
`log_event` with it, 3 "Survey mode started" or 4 "Position hold mode
started", and `status_happening` with `0x1d` or `0x1c`.
`first_satellite_logged` is set by `powerup`
on the first satellite in use, with happening `0x22` and
`log_first_satellite`, and cleared when it starts afresh.

`interval_wait_reading` and `interval_next_reading`
read the counter only while both 1PPS signals are good.
With one dead, they set `interval_tick_wait` and wait up
to `0x2800` ticks for event `0x200`, which the periodic interrupt
(below, "The tasks' cells") signals `0x199` ticks after the last
`pps_interrupt`; the reading is then invalid.  `interval_next_reading`
and `interval_rearm` set `interval_armed_without_pps`
when they arm a reading with a 1PPS dead, and the two
reading routines then raise no happening `'H'` for its being invalid.

<!-- address_tables.py status_screen_print -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `status_screen_print` | `0x4b6ec` | `0x51a4c` | `0x4af94` | `0x4c9aa` | `0x4afd6` | `0x56b0c` | `0x4f710` | `0x5173a` |
<!-- end address_tables.py -->

## The kernel's configuration

`psos_config` (`psos_configuration`, `0x62` bytes) is the
kernel's configuration table and `io_table` (`io_device_jumps[4]`,
`0x90` bytes) its I/O table, both copied from ROM
(`psos_config_defaults`, `io_table_defaults`) by `psos_config_init`.  The kernel
reaches the table through the pointer at `0x51226`, which the long at
`0x14ac2` holds, and loads A6 from its first long, the data area
(`psos.md`, "Inside the kernel"):

| Field | Value | Used by |
| ----- | ----- | ------- |
| `data_area` (`+0`), `data_end` (`+4`) | `psos_kernel_data`, `0x10fffe` | `kernel_init` carves the supervisor stack, from `+200`, and the records from the area, fails unless they fit below `data_end`, and gives region 1 the rest; `task_id_valid` and `exchange_id_valid` take an id only between the two |
| `region_1_minimum` (`+8`), `region_2_start` to `region_2_minimum` (`+0xc` to `+0x14`) | `0x100`; 0, 0, `0x100` | `kernel_init`, at least 18, and `os_report_regions`; region 2, under 72 bytes, is left empty |
| `task_records`, `exchange_records`, `message_buffers` (`+0x18` to `+0x1c`, words) | 16, 16, 28 | `kernel_init` makes one task record more than `task_records`, `0xb2` bytes each, and `0x22`-byte exchanges and `0x18`-byte buffers; `os_report_exchange_summary` prints the buffers |
| `last_device` (`+0x22`), `io_table` (`+0x24`) | 3, `io_table` | `kernel_init` calls each device's function 0; `kernel_dispatch_io` refuses a device above `last_device` and jumps to `io_table` plus `(device * 6 + function) * 6` |
| `supervisor_stack_size` (`+0x28`) | `0x1000` | `kernel_init`, `task_stack_report` |
| `root_entry`, `root_stack_sizes`, `root_priority` (`+0x2c` to `+0x34`) | `root_task`, `0x280` and `0x180`, 1 | `kernel_init` creates ROOT with them, through `kernel_create`, whose D2 is the priority and D3 the two sizes, and starts it; IDLE it creates with priority 1 |
| `start_hook` (`+0x36`) | `stack_fill` | `kernel_start` calls it with the task's record in A0 |
| `delete_hook` (`+0x3a`) | 0 | `kernel_delete` |
| `debug_hooks` (`+0x42`) | `0x16f0e` | a cell holding a hook table's address, its own; `psos_debug_output` puts the table in the data area at `+0x30`, or 0, and `kernel_dispatch_service` and `kernel_dispatch_io` call its `+4` while it is set; the table's routines count into the running task's record |
| `task_hooks` (`+0x46`) | 0 | `kernel_init` would call its table's `+4`, `kernel_delete` its `+8` |

`field_1e` and `field_3e` `kernel_init` copies into the data area, at
`+0x86` and `+0xb4`.  `io_table`'s four devices are DUART channel B
(`duart_init`, `drtb_lock`, `drtb_unlock`, `drtb_read`, `drtb_write`,
`duartb_reconfigure`), the QSPI (`qspi_init` to `qspi_control`), the
console's string device (`string_device_init` to
`string_device_control`, writing through `drtb_write`) and the SCI
(`sci_init` to `sci_reconfigure`), each six `jmp.l` instructions,
functions 0 to 5 as the console's `dev_init` to `dev_ctrl` make them.
`psos_debug_enabled` is `psos_debug_output`'s argument,
which `system_init` loads from `nv_settings.debug_output`
and `root_task` hands it.

`task_table_build` fills `task_table` (`task_table_entry[17]`)
for the reports: the running task first, then
the kernel's list, each with a state, 0 when the record's `+0x13` is
clear, 1 when its `+0x12` is set or `+0x13` has bit 3, as
`timer_ticks_until` counts, and 2 otherwise, by which
`os_report_processes` groups them; it sums the tasks' tick
counts, `+0xae`, into `task_ticks_total`, by which
`os_report_process` makes each task's percentage and which
`os_report_process_summary` prints as "Total time".  `task_name`
and `object_name` copy a four-character name
into `task_name_text` and `object_name_text`
and return it, each NUL landing on the next one's first byte, the
second's on `task_table[0].state`, which is 0 anyway.  `diag_leapsec`
(`0x1c108`) stores its arguments in `diag_leapsec_argument_1` and `_2`, which
nothing reads.

<!-- address_tables.py psos_config io_table psos_config_defaults io_table_defaults psos_config_init psos_kernel_data kernel_init task_id_valid exchange_id_valid os_report_regions os_report_exchange_summary kernel_dispatch_io kernel_create stack_fill kernel_start kernel_delete psos_debug_output psos_debug_enabled system_init task_table_build task_table timer_ticks_until os_report_processes task_ticks_total os_report_process task_name object_name task_name_text object_name_text diag_leapsec_argument_1 -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `psos_config` | `0x10294c` | `0x1033f0` | `0x10261e` | `0x103454` | `0x10264c` | `0x102e64` | `0x102cfc` | `0x102ba4` |
| `io_table` | `0x1028e0` | `0x103360` | `0x1025b2` | `0x1033c4` | `0x1025bc` | `0x102dd4` | `0x102c90` | `0x102b38` |
| `psos_config_defaults` | `0x53f6c` | `0x5bb8a` | `0x511e8` | `0x55890` | `0x5122a` | `0x5ed0a` | `0x581bc` | `0x58dce` |
| `io_table_defaults` | `0x54420` | `0x5c042` | `0x516d8` | `0x55d48` | `0x5171a` | `0x5f1be` | `0x58670` | `0x59286` |
| `psos_config_init` | `0x53972` | `0x5b590` | `0x50ff6` | `0x5569a` | `0x51038` | `0x5eb14` | `0x57fc6` | `0x58bd8` |
| `psos_kernel_data` | `0x103b24` | -- | `0x1037c4` | -- | `0x103948` | -- | -- | -- |
| `kernel_init` | `0x15d32` | `0x25dc6` | `0x159e0` | `0x16036` | `0x15cd8` | `0x26344` | `0x25e7c` | `0x25cd0` |
| `task_id_valid` | `0x16a7a` | `0x26b0e` | `0x16728` | `0x16d7e` | `0x16a20` | `0x2708c` | `0x26bc4` | `0x26a18` |
| `exchange_id_valid` | `0x16a54` | `0x26ae8` | `0x16702` | `0x16d58` | `0x169fa` | `0x27066` | `0x26b9e` | `0x269f2` |
| `os_report_regions` | `0x16882` | `0x26916` | `0x16530` | `0x16b86` | `0x16828` | `0x26e94` | `0x269cc` | `0x26820` |
| `os_report_exchange_summary` | `0x1670a` | `0x2679e` | `0x163b8` | `0x16a0e` | `0x166b0` | `0x26d1c` | `0x26854` | `0x266a8` |
| `kernel_dispatch_io` | `0x14c64` | `0x24cf8` | `0x14912` | `0x14f68` | `0x14c0a` | `0x25276` | `0x24dae` | `0x24c02` |
| `kernel_create` | `0x14e06` | `0x24e9a` | `0x14ab4` | `0x1510a` | `0x14dac` | `0x25418` | `0x24f50` | `0x24da4` |
| `stack_fill` | `0x13470` | `0x2346a` | `0x13258` | `0x133c0` | `0x13258` | `0x23464` | `0x23368` | `0x233fc` |
| `kernel_start` | `0x14efa` | `0x24f8e` | `0x14ba8` | `0x151fe` | `0x14ea0` | `0x2550c` | `0x25044` | `0x24e98` |
| `kernel_delete` | `0x14f52` | `0x24fe6` | `0x14c00` | `0x15256` | `0x14ef8` | `0x25564` | `0x2509c` | `0x24ef0` |
| `psos_debug_output` | `0x16eb4` | `0x26f48` | `0x16b62` | `0x171b8` | `0x16e5a` | `0x274f6` | `0x26ffe` | `0x26e52` |
| `psos_debug_enabled` | `0x1039ae` | `0x104464` | `0x10365a` | `0x1047cc` | `0x1037de` | `0x104354` | `0x103d40` | `0x103ea0` |
| `system_init` | `0x12cfa` | `0x22d92` | `0x12bb4` | `0x12d68` | `0x12bb4` | `0x22d0e` | `0x22c7c` | `0x22cf6` |
| `task_table_build` | `0x1659a` | `0x2662e` | `0x16248` | `0x1689e` | `0x16540` | `0x26bac` | `0x266e4` | `0x26538` |
| `task_table` | `0x1029b8` | `0x10345c` | `0x102688` | `0x1034c0` | `0x1026b6` | `0x102ed0` | `0x102d68` | `0x102c10` |
| `timer_ticks_until` | `0x1654c` | `0x265e0` | `0x161fa` | `0x16850` | `0x164f2` | `0x26b5e` | `0x26696` | `0x264ea` |
| `os_report_processes` | `0x167b4` | `0x26848` | `0x16462` | `0x16ab8` | `0x1675a` | `0x26dc6` | `0x268fe` | `0x26752` |
| `task_ticks_total` | `0x102a22` | `0x1034c6` | `0x1026f2` | `0x10352a` | `0x102720` | `0x102f3a` | `0x102dd2` | `0x102c7a` |
| `os_report_process` | `0x1632e` | `0x263c2` | `0x15fdc` | `0x16632` | `0x162d4` | `0x26940` | `0x26478` | `0x262cc` |
| `task_name` | `0x160fa` | `0x2618e` | `0x15da8` | `0x163fe` | `0x160a0` | `0x2670c` | `0x26244` | `0x26098` |
| `object_name` | `0x16138` | `0x261cc` | `0x15de6` | `0x1643c` | `0x160de` | `0x2674a` | `0x26282` | `0x260d6` |
| `task_name_text` | `0x1029ae` | `0x103452` | `0x102680` | `0x1034b6` | `0x1026ae` | `0x102ec6` | `0x102d5e` | `0x102c06` |
| `object_name_text` | `0x1029b3` | `0x103457` | `0x102684` | `0x1034bb` | `0x1026b2` | `0x102ecb` | `0x102d63` | `0x102c0b` |
| `diag_leapsec_argument_1` | `0x102a26` | `0x1034ca` | `0x1026f6` | `0x10352e` | `0x102724` | `0x102f3e` | `0x102dd6` | `0x102c7e` |
<!-- end address_tables.py -->

## The SCPI task's response areas

From `scpi_response_texts`, end to end, the SCPI task keeps a record for each
source `scpi_input_source` gives, two of each, as `robin_blocks` and
`robin_arrays` hold two: `scpi_response_texts`,
0x11a bytes of text a query writes and answers the address of;
`scpi_response_lists`, 32 shorts, the satellite lists and
`:ROBin:POINts?`' counts; `robin_overflows`, three doubles;
and `scpi_staged`, the three longs a setter of several
values sends `pllc` the address of.  `robin_points`, 80
shorts each, holds `:ROBin?` and `:ROBin:TSTamp?`'s points.

<!-- address_tables.py scpi_response_texts robin_blocks robin_arrays scpi_response_lists robin_overflows scpi_staged robin_points -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `scpi_response_texts` | `0x102a2c` | `0x1034d0` | `0x1026fc` | `0x103534` | `0x10272a` | `0x102f44` | `0x102ddc` | `0x102c84` |
| `robin_blocks` | `0x102d28` | `0x1037cc` | `0x1029f8` | `0x103830` | `0x102a26` | `0x103240` | `0x1030d8` | `0x102f80` |
| `robin_arrays` | `0x102d38` | `0x1037dc` | `0x102a08` | `0x103840` | `0x102a36` | `0x103250` | `0x1030e8` | `0x102f90` |
| `scpi_response_lists` | `0x102c60` | `0x103704` | `0x102930` | `0x103768` | `0x10295e` | `0x103178` | `0x103010` | `0x102eb8` |
| `robin_overflows` | `0x102ce0` | `0x103784` | `0x1029b0` | `0x1037e8` | `0x1029de` | `0x1031f8` | `0x103090` | `0x102f38` |
| `scpi_staged` | `0x102d10` | `0x1037b4` | `0x1029e0` | `0x103818` | `0x102a0e` | `0x103228` | `0x1030c0` | `0x102f68` |
| `robin_points` | `0x103094` | `0x103b38` | `0x102d48` | `0x103b9c` | `0x102d76` | `0x1038d6` | `0x10342a` | `0x1032ec` |
<!-- end address_tables.py -->

## The SCPI session

`console_port_read` gives the SCPI parser its input: once
`scpi_input_next` passes `scpi_input_end` it
writes `scpi_prompt_text` (`scpi_prompt`'s "scpi > " or
"E%+04d> ") while `scpi_prompt_enabled` (`:SYSTem:COMMunicate:SER1:PROMpt`,
which `scpi_task` sets) is set, and
reads a line of up to 255 characters into `scpi_input_line`.
It returns a character at a time, `0x101` for the end
or for a read error, which it reports by the error's bits, `0xc0`,
`0x10`, `0x20` and 1, as `status_report` `0x15`, `0x16`, `0x14` and
`0x13`, and keeps it in `scpi_last_input`;
`scpi_input_ended` sets `scpi_input_repeat`,
and the next call returns it again.  `scpi_session_init`
clears them.  `scpi_console_putc` keeps each response
character it writes in `scpi_echo_text`, counting in
`scpi_echo_length`, which `scpi_format_response`
clears for the console port; `:DIAGnostic:QUERy:RESPonse?`
(`0x2b91a`) copies them into `scpi_echo_response`,
NUL-terminated, and returns it.  For another port it copies with A2
to A4 as it found them, and `scpi_format_response` clears `scpi_port_echo_length`,
which nothing else uses.

The status byte is `status_byte` and the service request
enable `service_request_enable`: `status_byte_set_bits`
and `_clear_bits` and `status_sre_set`
change them and call `status_update_rqs`, which
sets RQS, `0x40`, and `status_request_service` while a bit other than
it is in both.  Before `status_ready`, `status_report` and
`status_happening` pass `early_status_reports` and
`early_status_happenings` (`early_status_events`)
to `status_event_hook`, which does
nothing; `happening_flush` would replay one as a ring of
five, `next` its oldest once `count` passes 5, and
`happening_buffers_clear` clears both.

`scpi_set_SAMPle_IMULtiple` (`0x2e56c`) copies its four values to
`scpi_values_SAMPle_IMULtiple` and passes their address
to `pllc_request_d`.  `robin_parse` stores the matched
keyword's code, `+0x10` of its entry, in `robin_keyword_code`,
which nothing reads.

The Z3815A 4010 keeps two sessions, each its own task's: the SCPI
port's, DUART channel B, device 3, and the SCI's, device 0, the
console (`../records/firmware-z3815a-4010-waves.md`, "The function
check").  Each session's cells are one
layout: its echo text (256 bytes), its four `port_error_report`
entries, the prompt setting, the last input at `+0x12`, the repeat, the
status byte and its enable at `+0x18`, the line at `+0x1a`, its next
and end pointers and the prompt text; the SCPI port's from
`scpi_echo_text` (its `port_error_reports`), the
SCI's from `sci_scpi_echo_text` (`sci_scpi_error_reports`),
each named a cell at a time as the shared C names the
first's.  The two echo counts follow, `scpi_echo_length`
and `sci_scpi_echo_length`, which `scpi_format_response` indexes by the
request source, 0 and 1 (`0x3bbc4`).  The SCI's error entries are its
SCSR's FE, OR, PF and IDLE bits.  The 58503B's, Z3816A's and Z3817A's
one echo count is `sci_scpi_echo_length`, and their line, its pointers
and `scpi_session_init` are `sci_scpi_input_line`,
`sci_scpi_input_next`, `sci_scpi_input_end` and
`sci_scpi_session_init`; the Z3805A 1.01.03 names its pointers and
routine so too but keeps `scpi_input_line` and `scpi_echo_length`.

<!-- address_tables.py scpi_echo_text scpi_echo_length sci_scpi_echo_length console_port_read scpi_input_next sci_scpi_input_next scpi_input_end sci_scpi_input_end scpi_prompt_text scpi_prompt_enabled sci_scpi_prompt_enabled scpi_input_line sci_scpi_input_line status_report scpi_last_input sci_scpi_last_input scpi_input_ended scpi_input_repeat scpi_session_init sci_scpi_session_init scpi_console_putc scpi_format_response scpi_echo_response sci_scpi_echo_response scpi_port_echo_length status_byte service_request_enable status_byte_set_bits status_sre_set status_update_rqs status_happening early_status_reports early_status_happenings status_event_hook happening_flush happening_buffers_clear scpi_values_SAMPle_IMULtiple robin_parse robin_keyword_code port_error_reports sci_scpi_echo_text sci_scpi_error_reports scpi_prompt status_ready pllc_request_d scpi_set_SAMPle_IMULtiple -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `scpi_echo_text` | `0x102d48` | -- | `0x102a19` | `0x103850` | `0x102a47` | `0x103260` | -- | -- |
| `scpi_echo_length` | `0x102f74` | -- | `0x102a18` | `0x103a7c` | `0x102a46` | `0x1036b8` | -- | -- |
| `sci_scpi_echo_length` | -- | `0x103a19` | -- | -- | -- | `0x1036b9` | `0x103325` | `0x1031cd` |
| `console_port_read` | `0x28ea8` | `0x387b8` | `0x28a92` | `0x2a2d6` | `0x29bce` | `0x3c128` | `0x390f2` | `0x39732` |
| `scpi_input_next` | `0x102f62` | -- | `0x102c20` | `0x103a6a` | `0x102c4e` | `0x10347a` | -- | -- |
| `sci_scpi_input_next` | -- | `0x103a06` | -- | -- | -- | `0x1036a6` | `0x103312` | `0x1031ba` |
| `scpi_input_end` | `0x102f66` | -- | `0x102c24` | `0x103a6e` | `0x102c52` | `0x10347e` | -- | -- |
| `sci_scpi_input_end` | -- | `0x103a0a` | -- | -- | -- | `0x1036aa` | `0x103316` | `0x1031be` |
| `scpi_prompt_text` | `0x102f6a` | `0x103a0e` | `0x102c28` | `0x103a72` | `0x102c56` | `0x103482` | `0x10331a` | `0x1031c2` |
| `scpi_prompt_enabled` | `0x102e58` | -- | `0x102c35` | `0x103960` | `0x102c63` | `0x103370` | -- | -- |
| `sci_scpi_prompt_enabled` | -- | `0x1038fc` | -- | -- | -- | `0x10359c` | `0x103208` | `0x1030b0` |
| `scpi_input_line` | `0x102e62` | -- | `0x102b20` | `0x10396a` | `0x102b4e` | `0x10337a` | -- | -- |
| `sci_scpi_input_line` | -- | `0x103906` | -- | -- | -- | `0x1035a6` | `0x103212` | `0x1030ba` |
| `status_report` | `0x2bc96` | -- | `0x2ad60` | `0x2d706` | `0x2be9c` | `0x3fa0e` | -- | -- |
| `scpi_last_input` | `0x102e5a` | -- | `0x102b18` | `0x103962` | `0x102b46` | `0x103372` | -- | -- |
| `sci_scpi_last_input` | -- | `0x1038fe` | -- | -- | -- | `0x10359e` | `0x10320a` | `0x1030b2` |
| `scpi_input_ended` | `0x28f60` | `0x38870` | `0x28b8a` | `0x2a38e` | `0x29cc6` | `0x3c1e0` | `0x391aa` | `0x397ea` |
| `scpi_input_repeat` | `0x102e5e` | `0x103902` | `0x102b1c` | `0x103966` | `0x102b4a` | `0x103376` | `0x10320e` | `0x1030b6` |
| `scpi_session_init` | `0x28df0` | -- | `0x28a06` | `0x2a21e` | `0x29b42` | `0x3c070` | -- | -- |
| `sci_scpi_session_init` | -- | `0x38700` | -- | -- | -- | `0x3c37a` | `0x3903a` | `0x3967a` |
| `scpi_console_putc` | `0x28f6a` | `0x3887a` | `0x28b94` | `0x2a398` | `0x29cd0` | `0x3c1ea` | `0x391b4` | `0x397f4` |
| `scpi_format_response` | `0x28926` | `0x38236` | `0x28554` | `0x29d54` | `0x29690` | `0x3bba6` | `0x38b70` | `0x391b0` |
| `scpi_echo_response` | `0x102f92` | -- | `0x102c36` | `0x103a9a` | `0x102c64` | `0x1036d6` | -- | -- |
| `sci_scpi_echo_response` | -- | `0x103a36` | -- | -- | -- | `0x1037d5` | `0x103328` | `0x1031ea` |
| `scpi_port_echo_length` | -- | -- | `0x102c32` | -- | `0x102c60` | -- | -- | -- |
| `status_byte` | `0x102e60` | `0x103904` | `0x102b1e` | `0x103968` | `0x102b4c` | `0x103378` | `0x103210` | `0x1030b8` |
| `service_request_enable` | `0x102e61` | `0x103905` | `0x102b1f` | `0x103969` | `0x102b4d` | `0x103379` | `0x103211` | `0x1030b9` |
| `status_byte_set_bits` | `0x28fea` | `0x3890e` | `0x28c14` | `0x2a42c` | `0x29d50` | `0x3c26a` | `0x39234` | `0x39874` |
| `status_sre_set` | `0x29010` | `0x38934` | `0x28c3a` | `0x2a452` | `0x29d76` | `0x3c290` | `0x3925a` | `0x3989a` |
| `status_update_rqs` | `0x29032` | `0x38956` | `0x28c5c` | `0x2a474` | `0x29d98` | `0x3c2b2` | `0x3927c` | `0x398bc` |
| `status_happening` | `0x2f1fe` | `0x3f34e` | `0x2e442` | `0x30cb4` | `0x2f53c` | `0x432da` | `0x3ec76` | `0x3fff6` |
| `early_status_reports` | `0x1031de` | `0x103c84` | `0x102e8e` | `0x103ce6` | `0x102ebc` | `0x103a28` | `0x103576` | `0x103438` |
| `early_status_happenings` | `0x1031e6` | `0x103c8c` | `0x102e96` | `0x103cee` | `0x102ec4` | `0x103a30` | `0x10357e` | `0x103440` |
| `status_event_hook` | `0x2f1b8` | `0x3f308` | `0x2e440` | `0x30c6e` | `0x2f53a` | `0x43294` | `0x3ec40` | `0x3ffb0` |
| `happening_flush` | `0x2f3ba` | `0x3f50a` | `0x2e5e2` | `0x30e70` | `0x2f6dc` | `0x43496` | `0x3ee32` | `0x401b2` |
| `happening_buffers_clear` | `0x2f358` | `0x3f4a8` | `0x2e56e` | `0x30e0e` | `0x2f668` | `0x43434` | `0x3edd0` | `0x40150` |
| `scpi_values_SAMPle_IMULtiple` | -- | -- | `0x102d36` | -- | `0x102d64` | -- | -- | -- |
| `robin_parse` | `0x2e84a` | `0x3e99a` | `0x2daae` | `0x30300` | `0x2eba8` | `0x4291c` | `0x3e2d2` | `0x3f642` |
| `robin_keyword_code` | `0x103092` | `0x103b36` | `0x102d46` | `0x103b9a` | `0x102d74` | `0x1038d4` | `0x103428` | `0x1032ea` |
| `port_error_reports` | `0x102e48` | -- | -- | `0x103950` | -- | `0x103360` | -- | -- |
| `sci_scpi_echo_text` | -- | `0x1037ec` | -- | -- | -- | `0x10348c` | `0x1030f8` | `0x102fa0` |
| `sci_scpi_error_reports` | -- | `0x1038ec` | -- | -- | -- | `0x10358c` | `0x1031f8` | `0x1030a0` |
| `scpi_prompt` | `0x28dbc` | `0x386cc` | `0x289d2` | `0x2a1ea` | `0x29b0e` | `0x3c03c` | `0x39006` | `0x39646` |
| `status_ready` | `0x1031d5` | `0x103c79` | `0x102e89` | `0x103cdd` | `0x102eb7` | `0x103a17` | `0x10356b` | `0x10342d` |
| `pllc_request_d` | `0x29354` | `0x38c78` | `0x28e24` | `0x2a786` | `0x29f60` | `0x3c96c` | `0x3958e` | `0x39bce` |
| `scpi_set_SAMPle_IMULtiple` | -- | -- | `0x2d472` | -- | `0x2e56c` | -- | -- | -- |
<!-- end address_tables.py -->

## The tasks' cells

The periodic interrupt, `primary_user_66` (`0x11f82`), at 1024 ticks a
second (`restart.md`), counts down `hmon_tick_countdown`,
signaling `hmon` event 1 and reloading 10 when it reaches 0.  It counts
`ticks_since_internal_pps`, which the internal 1PPS's
interrupt, `primary_user_81` (`0x12e04`), clears, and at 1024 calls
`pps_interrupt` itself while `internal_pps_dead`; and it
counts `ticks_since_pps`, which `pps_interrupt` clears,
and at `0x199` signals `pllp` event `0x200` while
`interval_tick_wait`.

`root_task` ends in a loop that counts `idle_loops`;
each 1PPS `klok_task` takes and clears the
count with `klok_take_pending` into
`idle_loops_last_second`, which `idle_count`
returns.  `kernel_running`, cleared by `system_init` and
set by `root_task`, gates the kernel calls of `fatal_error`,
the exception reports, `eeprom_lock`, `eeprom_unlock` and
`nv_save`.  `warm_start` is `system_init`'s warm start
(`restart.md`): set, it calls `log_reset_cause`, clear,
`exception_record_clear`.

`exception_hook_get` returns the running task's exception
hook, at `+0x82` of its record, while `exception_hook_per_task`
is set, which `exception_hook_enable_per_task` sets to `0xff`, and otherwise, or
when the task has none, `exception_hook`, which `exception_hook_set`
sets; `exception_hook_reset` clears both.  `task_console`
is the console's p4th task, which `console_init`
stores from `console_task_create`; `duartb_isr` and the
SCI's interrupt signal the reader `0x800` for a `^C` only when the
reader is it, and `scpi_task_start` clears it.

`spoo_run` calls its function itself until
`spoo_task_create` sets `spoo_started`, and then sends it
and three arguments to `spoo_exchange` as a `spoo_request`, which
`spoo_task` receives into `spoo_message` and
calls; `request_x`'s error is kept in `spoo_receive_error`,
and a timeout, `0x81` after `0x400` ticks, makes it run
`deferred_flush` instead.

<!-- address_tables.py hmon_tick_countdown ticks_since_internal_pps pps_interrupt ticks_since_pps root_task idle_loops klok_task klok_take_pending idle_loops_last_second idle_count kernel_running fatal_error warm_start exception_hook_get exception_hook_per_task exception_hook_enable_per_task exception_hook exception_hook_set exception_hook_reset task_console console_init scpi_task_start spoo_run spoo_started spoo_task spoo_message spoo_receive_error interval_tick_wait nv_save exception_record_clear spoo_task_create -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `hmon_tick_countdown` | `0x1039a6` | `0x10445c` | `0x103652` | `0x1047c4` | `0x1037d6` | `0x10434c` | `0x103d38` | `0x103e98` |
| `ticks_since_internal_pps` | `0x1039aa` | -- | `0x103656` | `0x1047c8` | `0x1037da` | -- | `0x103d3c` | -- |
| `pps_interrupt` | `0x12f5e` | `0x22f38` | `0x12db6` | `0x12f08` | `0x12db6` | `0x22f52` | `0x22ec0` | `0x22f48` |
| `ticks_since_pps` | `0x1039a8` | `0x10445e` | `0x103654` | `0x1047c6` | `0x1037d8` | `0x10434e` | `0x103d3a` | `0x103e9a` |
| `root_task` | `0x1321e` | `0x23218` | `0x1304a` | `0x131b2` | `0x1304a` | `0x2321c` | `0x2315a` | `0x231e6` |
| `idle_loops` | `0x103a00` | `0x1044ba` | `0x1036a8` | `0x10481a` | `0x10382c` | `0x1043aa` | `0x103d92` | `0x103ef6` |
| `klok_task` | `0x10b1e` | `0x20b20` | `0x10b1e` | `0x10b1e` | `0x10b1e` | `0x20b1e` | `0x20b1e` | `0x20b1e` |
| `klok_take_pending` | `0x13210` | `0x2320a` | `0x1303c` | `0x131a4` | `0x1303c` | `0x2320e` | `0x2314c` | `0x231d8` |
| `idle_loops_last_second` | `0x10399c` | `0x10442a` | `0x103648` | `0x104792` | `0x1037cc` | `0x104342` | `0x103d2e` | `0x103e8e` |
| `idle_count` | `0x10538` | `0x20538` | `0x10538` | `0x10538` | `0x10538` | `0x20538` | `0x20538` | `0x20538` |
| `kernel_running` | `0x1039ac` | `0x104462` | `0x103658` | `0x1047ca` | `0x1037dc` | `0x104352` | `0x103d3e` | `0x103e9e` |
| `fatal_error` | `0x1efea` | `0x2d8e2` | `0x1ee7e` | `0x1f3e8` | `0x1f176` | `0x2f8c4` | `0x2e266` | `0x2e512` |
| `warm_start` | `0x1039af` | -- | `0x10365b` | -- | `0x1037df` | `0x104355` | `0x103d41` | `0x103ea1` |
| `exception_hook_get` | `0x11a44` | `0x21a6e` | `0x118fe` | `0x11a44` | `0x118fe` | `0x21a38` | `0x219c6` | `0x21a44` |
| `exception_hook_per_task` | `0x1039a4` | `0x104432` | `0x103650` | `0x10479a` | `0x1037d4` | `0x10434a` | `0x103d36` | `0x103e96` |
| `exception_hook_enable_per_task` | `0x119fc` | `0x21a26` | `0x118b6` | `0x119fc` | `0x118b6` | `0x219f0` | `0x2197e` | `0x219fc` |
| `exception_hook` | `0x1039a0` | `0x10442e` | `0x10364c` | `0x104796` | `0x1037d0` | `0x104346` | `0x103d32` | `0x103e92` |
| `exception_hook_set` | `0x11a1e` | `0x21a48` | `0x118d8` | `0x11a1e` | `0x118d8` | `0x21a12` | `0x219a0` | `0x21a1e` |
| `exception_hook_reset` | `0x119ee` | `0x21a18` | `0x118a8` | `0x119ee` | `0x118a8` | `0x219e2` | `0x21970` | `0x219ee` |
| `task_console` | `0x1039b8` | `0x10446e` | `0x103664` | `0x1047d6` | `0x1037e8` | `0x10435e` | `0x103d4a` | `0x103eaa` |
| `console_init` | `0x1317e` | `0x23178` | `0x12faa` | `0x13112` | `0x12faa` | `0x2317c` | `0x230ba` | `0x23146` |
| `scpi_task_start` | `0x13104` | `0x230f2` | `0x12f30` | `0x13092` | `0x12f30` | `0x230d6` | `0x2303a` | `0x230c6` |
| `spoo_run` | `0x1fb64` | `0x2f3f6` | `0x1fc2a` | `0x20e92` | `0x20d66` | `0x314f4` | `0x2fe06` | `0x2fe32` |
| `spoo_started` | `0x1034cc` | `0x103f5a` | `0x103178` | `0x1042c2` | `0x1032fc` | `0x103e72` | `0x10385e` | `0x1039be` |
| `spoo_task` | `0x1fc4c` | `0x2f4de` | `0x1fd12` | `0x20f7a` | `0x20e4e` | `0x315dc` | `0x2feee` | `0x2ff1a` |
| `spoo_message` | `0x1038d2` | `0x104360` | `0x10357e` | `0x1046c8` | `0x103702` | `0x104278` | `0x103c64` | `0x103dc4` |
| `spoo_receive_error` | `0x1038ea` | `0x104378` | `0x103596` | `0x1046e0` | `0x10371a` | `0x104290` | `0x103c7c` | `0x103ddc` |
| `interval_tick_wait` | `0x10238c` | `0x102ac4` | `0x102072` | `0x102b26` | `0x10207a` | `0x102784` | `0x102744` | `0x1025ac` |
| `nv_save` | `0x328bc` | `0x42be4` | `0x3173e` | `0x34822` | `0x3293a` | `0x4701e` | `0x421a2` | `0x43734` |
| `exception_record_clear` | `0x23750` | `0x32f5c` | `0x232f0` | `0x24a62` | `0x2442c` | `0x3672a` | `0x33956` | `0x33ada` |
| `spoo_task_create` | `0x1fa94` | `0x2f326` | `0x1fb5a` | `0x20dc2` | `0x20c96` | `0x31424` | `0x2fd36` | `0x2fd62` |
<!-- end address_tables.py -->
