# The real-time kernel

The firmware runs on pSOS, the real-time kernel whose name and headers
the image carries (`@(#)$Header: psos.S,v 1.4 95/01/11`, `psos_indep.h`
of 95/03/24, `PSOS-6803`) and whose errors it reports ("pSOS error",
"Last Valid pSOS Msg").  Its vocabulary is the original pSOS's, not
pSOS+'s: messages go through exchanges and signals through what the
console calls variables.  Addresses below are the Z3805A 3543B's.
Routines and labels are named as in each image's `names.tsv`; the
tables give each image's address for them (`make check-address-tables`).

Which pSOS: the kernel's banner, beside its headers (`psos_name`), is
`PSOS-6803`, then ` V4.1 COPYRIGHT 1983, 1984, 1985, 1986 SOFTWARE
COMPONENTS GROUP, INC. A`, so version 4.1, whose copyright ends in
1986, built into this firmware with headers of 1995.  Service 0,
`ver` (`kernel_service_0`), returns `0x33` in D7's high
byte and the banner's last letter, the `A` at `0x14b21`, in its low,
`0x3341`, which pForth's `ver` prints as the "pSOS version ID".  A
second copy of the banner and headers is at `0x1cac`.

No manual for pSOS 4.1 is at hand.  Its successor's, Integrated
Systems' *pSOSystem System Calls* (000-5070-002, September 1996, for
pSOS+), is a guide to what some of the services mean, not to their
numbers or registers: none of 4.1's calls (`spawn`, `create_x`,
`request_x`, `signal_v`, `wait_v`, `get_v`) and not the trap #3 binding
are in it.  `create` (`kernel_create`) fails as pSOS+'s
`t_create` does, the same four cases in the same order, numbered 0xD
lower: 1 no task record free (`ERR_NOTCB`, 0x0E), 2 no segment for the
stack (`ERR_NOSTK`, 0x0F), 3 a stack too small for the block it is to
start with (`ERR_TINYSTK`, 0x10), 4 priority 0 (`ERR_PRIOR`, 0x11).
And its two stack sizes, in D3's words, counted in words (`lsl.l #1`
at `0x14dee`), match `t_create`'s supervisor and user stacks: the high
word is the one that may be 0, and only when it is not is bit 0x1000
of the task record's `+0x44` set (`0x14e62`), as `t_create`'s user
stack may be 0 for a task that runs only in supervisor mode.

The earliest description found is Force Computers' brochure for
pSOS-68K, Software Components Group's kernel for the 68000
(<https://bitsavers.trailing-edge.com/pdf/forceComputers/brochures/Force_pSOS-68K_Brochure.pdf>),
undated, which names its "twenty-nine kernel calls" and six I/O
calls in a table.  Its vocabulary is 4.1's -- processes, exchanges,
spawn -- and its list runs in this kernel's service order where the
services are known: `Spawn_process` and `Activate_process` are 1 and
2, `spawn`'s two halves; `Identify`, `Delete`, `Suspend` and
`Resume_process` and the priority call 3 to 7 (Identify and Delete in
the other order); then `Allocate_segment`, `Free_segment` and
`Assign_segment`, which fit 8, 9 and 10 -- `pforth_dictionary_init`
gets the dictionary's segment with 8, and `console_task_create` gives
it to the new task with 10 -- and the six calls the brochure marks
"for MMU implementation only", which fit 11 to 15 and 17, those that
only succeed, there being no MMU.  `Create_exchange`,
`Delete_exchange`, `Attach_exchange`, `Send_message` and
`Request_message` fit 20 to 24, 21 taking a name and returning an
exchange's id; `Get_time_of_day` and `Set_time_of_day` fit 30, which
returns two longs and a word, and 31, which takes three longs.  The
I/O supervisor's six device procedures are trap #4's functions 0 to 5,
`Device_init` to `Device_control`.  4.1 has more than twenty-nine
services, 0 to `0x26`: the variables (`signal_v`, `wait_v`, `get_v`)
where the brochure has a process event, and others the brochure does
not name.

The handlers bear the fits out.  9's (`kernel_free_segment`) checks the
segment's stamp and that it is on the caller's list, unlinks it and
merges it with its free neighbors, and gives the memory to the tasks
waiting for it: `Free_segment`.  10's (`kernel_assign_segment`) moves a
segment from the caller's list to another task's, `Assign_segment`; 16's
(`kernel_reclaim_segment`) is the same body with the two tasks exchanged
(`0x15346`), taking a segment back, which the brochure does not name.
29's (`kernel_announce_tick`) counts a tick at `+0x6c` of the data area,
which the kernel's exit runs (`kernel_switch_task`, `0x14c7e`), and
advances the time of day a second each time the ticks reach the
configured rate (`+0x86`): `Announce_tick`, which the periodic interrupt
(`0x11f82`) makes.  30 (`kernel_get_time`) and 31 (`kernel_set_time`)
keep the date as the year in the high word, the month and the day, and
the time as the hours, the minutes and the seconds, a byte each, as
pSOS+'s `tm_get` and `tm_set` do, with the ticks into the second.
`Ret_from_interrupt` is not a service but trap #5
(`kernel_return_from_interrupt`).  `Dispatch` is not identified: every
service's exit switches tasks when the trap came from interrupt mask 0
(`0x14b54`), so any of the services that do nothing, 11 to 15, 17 and
34, would serve.  The rest are named from pSOS+'s calls, which they
match: 18 (`kernel_broadcast_x`) gives a message to every task waiting
at an exchange, as `q_broadcast` does, and queues copies up to a count;
32's (`kernel_mode`) mode byte holds 0x80, which stops the kernel's exit
preempting the task (`0x14c9e`), and 0x40, time slicing (`0x14d60`),
`t_mode`'s `T_NOPREEMPT` and `T_TSLICE`; and 35 to 38
(`kernel_create_partition` to `kernel_return_block`) make, delete, take
from and return to a partition of fixed blocks, as `pt_create`,
`pt_delete`, `pt_getbuf` and `pt_retbuf` do.  33 (`kernel_supervisor`)
puts the caller in supervisor mode, as trap #7 does (below), which pSOS+
does with a `t_mode` bit instead.

<!-- address_tables.py psos_name kernel_service_0 kernel_create pforth_dictionary_init console_task_create kernel_free_segment kernel_assign_segment kernel_reclaim_segment kernel_announce_tick kernel_switch_task kernel_get_time kernel_set_time kernel_return_from_interrupt kernel_broadcast_x kernel_mode kernel_create_partition kernel_return_block kernel_supervisor primary_user_66 -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `psos_name` | `0x14b28` | `0x24bbc` | `0x147d6` | `0x14e2c` | `0x14ace` | `0x2513a` | `0x24c72` | `0x24ac6` |
| `kernel_service_0` | `0x14dfc` | `0x24e90` | `0x14aaa` | `0x15100` | `0x14da2` | `0x2540e` | `0x24f46` | `0x24d9a` |
| `kernel_create` | `0x14e06` | `0x24e9a` | `0x14ab4` | `0x1510a` | `0x14dac` | `0x25418` | `0x24f50` | `0x24da4` |
| `pforth_dictionary_init` | `0x1ae8c` | `0x2af92` | `0x1aa30` | `0x1b240` | `0x1ad28` | `0x2b4c6` | `0x2af04` | `0x2abd2` |
| `console_task_create` | `0x1afc0` | `0x2b0c6` | `0x1ab64` | `0x1b374` | `0x1ae5c` | `0x2b5fa` | `0x2b038` | `0x2ad06` |
| `kernel_free_segment` | `0x1518a` | `0x2521e` | `0x14e38` | `0x1548e` | `0x15130` | `0x2579c` | `0x252d4` | `0x25128` |
| `kernel_assign_segment` | `0x1537e` | `0x25412` | `0x1502c` | `0x15682` | `0x15324` | `0x25990` | `0x254c8` | `0x2531c` |
| `kernel_reclaim_segment` | `0x15384` | `0x25418` | `0x15032` | `0x15688` | `0x1532a` | `0x25996` | `0x254ce` | `0x25322` |
| `kernel_announce_tick` | `0x15988` | `0x25a1c` | `0x15636` | `0x15c8c` | `0x1592e` | `0x25f9a` | `0x25ad2` | `0x25926` |
| `kernel_switch_task` | `0x14cd4` | `0x24d68` | `0x14982` | `0x14fd8` | `0x14c7a` | `0x252e6` | `0x24e1e` | `0x24c72` |
| `kernel_get_time` | `0x159ce` | `0x25a62` | `0x1567c` | `0x15cd2` | `0x15974` | `0x25fe0` | `0x25b18` | `0x2596c` |
| `kernel_set_time` | `0x159f8` | `0x25a8c` | `0x156a6` | `0x15cfc` | `0x1599e` | `0x2600a` | `0x25b42` | `0x25996` |
| `kernel_return_from_interrupt` | `0x15fe4` | `0x26078` | `0x15c92` | `0x162e8` | `0x15f8a` | `0x265f6` | `0x2612e` | `0x25f82` |
| `kernel_broadcast_x` | `0x15508` | `0x2559c` | `0x151b6` | `0x1580c` | `0x154ae` | `0x25b1a` | `0x25652` | `0x254a6` |
| `kernel_mode` | `0x15934` | `0x259c8` | `0x155e2` | `0x15c38` | `0x158da` | `0x25f46` | `0x25a7e` | `0x258d2` |
| `kernel_create_partition` | `0x15a6a` | `0x25afe` | `0x15718` | `0x15d6e` | `0x15a10` | `0x2607c` | `0x25bb4` | `0x25a08` |
| `kernel_return_block` | `0x15afc` | `0x25b90` | `0x157aa` | `0x15e00` | `0x15aa2` | `0x2610e` | `0x25c46` | `0x25a9a` |
| `kernel_supervisor` | `0x15950` | `0x259e4` | `0x155fe` | `0x15c54` | `0x158f6` | `0x25f62` | `0x25a9a` | `0x258ee` |
| `primary_user_66` | `0x120c8` | `0x2211e` | `0x11f82` | `0x120f4` | `0x11f82` | `0x220bc` | `0x2204a` | `0x220c8` |
<!-- end address_tables.py -->

## Calls

A program calls the kernel with `trap #3`, the service's number in D7
and its arguments in D0 to D3, A0 and A1; the kernel's handler,
`kernel_dispatch_service`, takes 0 to `0x26` through the table at
`0x14b6e` and answers any other number with error `0x55`.  The error
comes back in the low byte of D7, zero for none, and results in D0, D1,
D2, A0 and A1.  The entry keeps D6, A5 and A6 around the handler
(`0x14b26`, `0x14b62`) and a task switch the rest, so a service changes
only what its handler does: its results, A0 in each that checks an id,
whose check gives the running task's record for 0 (`0x15b68`), and D0 in
each that may wait, whose wait counts its ticks down there (`0x15be2`),
create's and allocate's for a region's memory; mode complements D1 and
complements it back (`0x158e4`, `0x158ea`), and create partition keeps
every register it uses (`0x15a10`, `0x15a4a`), its partition's id the
area in A0.  `os.h` gives each service that shape (`OS_SERVICES`), and
the harness's model sets those registers (`KERNEL_SERVICES`).

I/O goes through `trap #4`, `kernel_dispatch_io`: a function, 0 to 5, in
D7 and a device in the high byte of D0, which indexes a table of six
routines a device at `0x24` in the kernel's configuration.  The kernel
jumps to the routine with the caller's registers, and the routine's
error in D7 and its results in the others go back through the `rte`; so
these are register routines, not C, the names file's `family=device`
(`structures.md`, `io_table`, lists them).  Init, open and close change
at most D7; read, write and control D0, D1, A0 and A1 too, where DUART
channel B's and the SCI's call C (`drtb_read` calls `drtb_gets`,
`0x1dde2`), read and write D2, their length, and a read A1 and a write
A0, the buffer's end.  The ROM table the kernel's is copied from,
`io_table_defaults`, is followed by a fifth device's six slots,
`io_device_unused_stubs`, each `rts; nop; nop` in place of a `jmp.l`;
`psos_config_init` copies only the four before it and `last_device` is
3, so no call reaches them.

`trap #7`, `0x1341a`, hands back the caller's status register in D0 and
returns to it in supervisor mode.  `enter_supervisor` wraps it, and
`set_interrupt_mask` uses that to set the interrupt mask from its
argument and return the old status register.

The C programs call through a binding, one stub a service from
`psos_create` up, each moving its arguments from the stack into
registers, calling `psos_call`, which makes the trap and turns D7 into
the result, and on success storing results through its pointer
arguments.  A stub that takes a name passes it through `psos_pack_name`,
which packs four characters into D0.  The I/O stubs, from
`psos_io_init`, call `psos_io_call`.  The stubs are assembly a C caller
calls (`psos_ident`, `psos_service_21`, `psos_broadcast_x`): each
branches on the Z flag `psos_call` returns, set for no error, and stores
the service's results from the registers the trap left, saving only D7
and what it uses of D2 and D3.  Their hand-written C (`os.c`) calls the
binding the same way, in an asm statement that binds the registers
(`os.h`, `os_psos_call`; rewrite.md, "Hand-written C"), not through a
wrapper that would hand the results on in globals another task's call
may overwrite.  The function check's model of the kernel
(`tools/firmware/harness.py`, `KERNEL_SERVICES` and `IO_FUNCTIONS`)
tabulates the registers each stub loads before the trap and stores from
after it.  The installer has its own copy of the binding, from
`installer_psos_call`, and of the kernel: byte for byte the primary's,
`0xeca06` higher, from `installer_kernel_dispatch_service`, but for one
absolute address.  Its routines carry the primary's names with
`installer_` before them.

<!-- address_tables.py kernel_dispatch_service kernel_dispatch_io drtb_read drtb_gets io_table io_table_defaults io_device_unused_stubs psos_config_init enter_supervisor set_interrupt_mask psos_create psos_call psos_pack_name psos_io_init psos_io_call psos_ident psos_service_21 psos_broadcast_x installer_psos_call installer_kernel_dispatch_service -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `kernel_dispatch_service` | `0x14b80` | `0x24c14` | `0x1482e` | `0x14e84` | `0x14b26` | `0x25192` | `0x24cca` | `0x24b1e` |
| `kernel_dispatch_io` | `0x14c64` | `0x24cf8` | `0x14912` | `0x14f68` | `0x14c0a` | `0x25276` | `0x24dae` | `0x24c02` |
| `drtb_read` | `0x1dc2e` | -- | `0x1dade` | `0x1de90` | `0x1ddd6` | `0x2e4a2` | -- | -- |
| `drtb_gets` | `0x1d636` | -- | `0x1d4ec` | `0x1d888` | `0x1d7e4` | `0x2deb2` | -- | -- |
| `io_table` | `0x1028e0` | `0x103360` | `0x1025b2` | `0x1033c4` | `0x1025bc` | `0x102dd4` | `0x102c90` | `0x102b38` |
| `io_table_defaults` | `0x54420` | `0x5c042` | `0x516d8` | `0x55d48` | `0x5171a` | `0x5f1be` | `0x58670` | `0x59286` |
| `io_device_unused_stubs` | -- | -- | -- | -- | `0x517aa` | -- | -- | -- |
| `psos_config_init` | `0x53972` | `0x5b590` | `0x50ff6` | `0x5569a` | `0x51038` | `0x5eb14` | `0x57fc6` | `0x58bd8` |
| `enter_supervisor` | `0x1363a` | `0x23634` | `0x13422` | `0x1358a` | `0x13422` | `0x2362e` | `0x23532` | `0x235c6` |
| `set_interrupt_mask` | `0x13590` | `0x2358a` | `0x13378` | `0x134e0` | `0x13378` | `0x23584` | `0x23488` | `0x2351c` |
| `psos_create` | `0x16fce` | `0x27062` | `0x16c7c` | `0x172d2` | `0x16f74` | `0x27610` | `0x27118` | `0x26f6c` |
| `psos_call` | `0x16f78` | `0x2700c` | `0x16c26` | `0x1727c` | `0x16f1e` | `0x275ba` | `0x270c2` | `0x26f16` |
| `psos_pack_name` | `0x16faa` | `0x2703e` | `0x16c58` | `0x172ae` | `0x16f50` | `0x275ec` | `0x270f4` | `0x26f48` |
| `psos_io_init` | `0x17424` | `0x274b8` | `0x170d2` | `0x17728` | `0x173ca` | `0x27a66` | `0x2756e` | `0x273c2` |
| `psos_io_call` | `0x16f90` | `0x27024` | `0x16c3e` | `0x17294` | `0x16f36` | `0x275d2` | `0x270da` | `0x26f2e` |
| `psos_ident` | `0x17024` | `0x270b8` | `0x16cd2` | `0x17328` | `0x16fca` | `0x27666` | `0x2716e` | `0x26fc2` |
| `psos_service_21` | `0x17258` | `0x272ec` | `0x16f06` | `0x1755c` | `0x171fe` | `0x2789a` | `0x273a2` | `0x271f6` |
| `psos_broadcast_x` | `0x172e4` | `0x27378` | `0x16f92` | `0x175e8` | `0x1728a` | `0x27926` | `0x2742e` | `0x27282` |
| `installer_psos_call` | `installer::0x102a82` | `installer::0x102abc` | `installer::0x102a72` | `installer::0x102a72` | `installer::0x102a72` | `installer::0x102abc` | `installer::0x102ab8` | `installer::0x102abc` |
| `installer_kernel_dispatch_service` | `installer::0x10153c` | `installer::0x101576` | `installer::0x10152c` | `installer::0x10152c` | `installer::0x10152c` | `installer::0x101576` | `installer::0x101572` | `installer::0x101576` |
<!-- end address_tables.py -->

## Inside the kernel

The handlers are named `kernel_` and the service, or `kernel_service_`
and its number where no console word names it; services 11 to 15, 17
and 34 share one that only clears D7, so they do nothing and succeed.
`movea.l (A6),A5` opens most handlers, loading the running task's
record; some handlers' bodies after it are entered again by
`kernel_delete` and `kernel_create`, with A5 the task being deleted
or created: `kernel_allocate_for_task`,
`kernel_free_for_task` and `kernel_send_for_task`;
`kernel_delete` also calls `kernel_signal_task`,
`signal_v`'s body, which ORs the events into a task's
pending word and wakes it if they satisfy its wait.  The drivers' events
are named by the firmware's own messages, `SIG_SIQ` and the like, in
`third_party/firmware/include/psos-signals.h`.  `jam_x` is
`send_x`'s body with A4 set.

A6 holds the kernel's configuration and state throughout.  The ready
queue is ordered by priority (`kernel_ready_insert`), delays wait in a
delta list in which each task holds its ticks past the one before
(`kernel_timer_insert`, `kernel_timer_unlink`), and each tick
(`kernel_process_ticks`) also ends the running task's time slice and,
every 24 hours, advances a date kept with a days-in-month table in which
`kernel_set_leap_year` makes February 28 or 29 days by the Gregorian
rule.  Memory comes
from two regions by first fit (`kernel_region_allocate`), each segment
stamped `0xe1d0`, which `kernel_check_segment` checks before a free.
Task and exchange IDs carry their record's address, complemented or
swapped, which `kernel_check_task` and `kernel_check_exchange` compare;
error 2 is a bad ID, 1 a deleted one and 3 one of another group.
`kernel_init`, trap #6, carves the configured memory into task records
of `0xb2` bytes, exchanges of `0x22` and message buffers of `0x18`
(`smartclock.h`'s `psos_task`, `psos_exchange` and `psos_message`, the
data area `psos_kernel`, the services `psos_service`);
`kernel_return_from_interrupt`, trap #5, and `kernel_switch_task`, on
the way out of a service, save the running task's registers in its
record and switch to the first ready one.  Before `kernel_init` sits
`kernel_init_checked`, which nothing refers to: trap #6's
entry in the kernel's header, `primary_trap_6` (`0x14ab6`), branches
past it to `kernel_init`.  It sums the kernel's words,
unsigned, into a long, from `0x14acc`, just after the stored sum, to
`os_report_cpu`, both found PC-relative (`0x15caa`, `0x15cb0`),
and, unless `kernel_checksum` (read at `0x15cc8`) is 0 or
the sum, puts error 4 in D7 and halts in `kernel_halt` (from `0x15cd2`:
`0xdead` in A0, then `stop #0`); else it falls into
`kernel_init`.  The stored sum is `0x028a9b53`; the words sum to
`0x028d24cc`, so the check would halt the kernel (`quirks.md`).  The
range holds the kernel's name, banner and code, the same bytes in the
installer's copy, `0xeca06` higher, so nothing in it depends on where
it lies; the long that depends on where the firmware put its
configuration, `0x51226` at `0x14ac2`, lies before it, as do the trap
entries.  Nor is it a wrong end: no run of words that starts between
`0x14a00` and `0x14d00` sums to the stored value.  Every image in
`third_party/firmware/images/` -- the 58503A's 3633 and 3704, the 58503B's
1.01.04, the Z3801A's 3543, this one, the Z3815A's 4010 and the
Z3816A's 4001 -- has the same stored sum in both its copies of the
kernel, and every copy sums to `0x028d24cc` but the 58503A 3633's
first (`0x1c8e`), which differs from its second in 758 bytes and sums
to `0x028ce1d4`: the sum was not made over the kernel these images
carry.  The installer's copy here
(`installer_kernel_init_checked`) is the
primary's byte for byte, and as unreachable.  Service 0
has a binding too, `psos_version`, which nothing calls.

<!-- address_tables.py kernel_delete kernel_allocate_for_task kernel_free_for_task kernel_send_for_task kernel_signal_task kernel_ready_insert kernel_timer_insert kernel_timer_unlink kernel_process_ticks kernel_set_leap_year kernel_region_allocate kernel_check_segment kernel_check_task kernel_check_exchange kernel_init kernel_init_checked kernel_checksum os_report_cpu kernel_halt installer_kernel_init_checked psos_version -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `kernel_delete` | `0x14f52` | `0x24fe6` | `0x14c00` | `0x15256` | `0x14ef8` | `0x25564` | `0x2509c` | `0x24ef0` |
| `kernel_allocate_for_task` | `0x15136` | `0x251ca` | `0x14de4` | `0x1543a` | `0x150dc` | `0x25748` | `0x25280` | `0x250d4` |
| `kernel_free_for_task` | `0x1518c` | `0x25220` | `0x14e3a` | `0x15490` | `0x15132` | `0x2579e` | `0x252d6` | `0x2512a` |
| `kernel_send_for_task` | `0x155f8` | `0x2568c` | `0x152a6` | `0x158fc` | `0x1559e` | `0x25c0a` | `0x25742` | `0x25596` |
| `kernel_signal_task` | `0x1584a` | `0x258de` | `0x154f8` | `0x15b4e` | `0x157f0` | `0x25e5c` | `0x25994` | `0x257e8` |
| `kernel_ready_insert` | `0x15cae` | `0x25d42` | `0x1595c` | `0x15fb2` | `0x15c54` | `0x262c0` | `0x25df8` | `0x25c4c` |
| `kernel_timer_insert` | `0x15c38` | `0x25ccc` | `0x158e6` | `0x15f3c` | `0x15bde` | `0x2624a` | `0x25d82` | `0x25bd6` |
| `kernel_timer_unlink` | `0x15c0a` | `0x25c9e` | `0x158b8` | `0x15f0e` | `0x15bb0` | `0x2621c` | `0x25d54` | `0x25ba8` |
| `kernel_process_ticks` | `0x14d20` | `0x24db4` | `0x149ce` | `0x15024` | `0x14cc6` | `0x25332` | `0x24e6a` | `0x24cbe` |
| `kernel_set_leap_year` | `0x15b6a` | `0x25bfe` | `0x15818` | `0x15e6e` | `0x15b10` | `0x2617c` | `0x25cb4` | `0x25b08` |
| `kernel_region_allocate` | `0x152f6` | `0x2538a` | `0x14fa4` | `0x155fa` | `0x1529c` | `0x25908` | `0x25440` | `0x25294` |
| `kernel_check_segment` | `0x15bf0` | `0x25c84` | `0x1589e` | `0x15ef4` | `0x15b96` | `0x26202` | `0x25d3a` | `0x25b8e` |
| `kernel_check_task` | `0x15b94` | `0x25c28` | `0x15842` | `0x15e98` | `0x15b3a` | `0x261a6` | `0x25cde` | `0x25b32` |
| `kernel_check_exchange` | `0x15bc6` | `0x25c5a` | `0x15874` | `0x15eca` | `0x15b6c` | `0x261d8` | `0x25d10` | `0x25b64` |
| `kernel_init` | `0x15d32` | `0x25dc6` | `0x159e0` | `0x16036` | `0x15cd8` | `0x26344` | `0x25e7c` | `0x25cd0` |
| `kernel_init_checked` | `0x15d04` | `0x25d98` | `0x159b2` | `0x16008` | `0x15caa` | `0x26316` | `0x25e4e` | `0x25ca2` |
| `kernel_checksum` | `0x14b22` | `0x24bb6` | `0x147d0` | `0x14e26` | `0x14ac8` | `0x25134` | `0x24c6c` | `0x24ac0` |
| `os_report_cpu` | `0x160c6` | `0x2615a` | `0x15d74` | `0x163ca` | `0x1606c` | `0x266d8` | `0x26210` | `0x26064` |
| `kernel_halt` | `0x15f1e` | `0x25fb2` | `0x15bcc` | `0x16222` | `0x15ec4` | `0x26530` | `0x26068` | `0x25ebc` |
| `installer_kernel_init_checked` | `installer::0x1026c0` | `installer::0x1026fa` | `installer::0x1026b0` | `installer::0x1026b0` | `installer::0x1026b0` | `installer::0x1026fa` | `installer::0x1026f6` | `installer::0x1026fa` |
| `psos_version` | `0x16fc2` | `0x27056` | `0x16c70` | `0x172c6` | `0x16f68` | `0x27604` | `0x2710c` | `0x26f60` |
<!-- end address_tables.py -->

## Services

The SCPI task's creator, `scpi_task_create` (`console.md`, "Leaving
it"), shows three of them together: it looks the task up by name
with service 3, and if there is none creates it with service 1, at
the priority it is given and with `0x300` and `0x400` for the two
sizes, and starts it at `scpi_task` with service 2 (`sci_scpi_task` in
the 58503B, Z3816A and Z3817A; the Z3815A's `sci_scpi_task` is its SCI
session's).

The pForth console's words call the kernel directly (`console.md`),
and name the services they call; `forth_psos_call` is their caller, which
reports an error.  A service no word calls keeps its number.

| Service | Stub | Word | Arguments, in order, and results |
| ------- | ---- | ---- | -------------------------------- |
| 0 | | `ver` | returns the version in D7 |
| 1 | `psos_create` | `spawn` (create) | name, a long, the priority, two stack sizes in words (supervisor and user, as `t_create`'s, above), a long; the task's id through the last |
| 2 | `psos_start` | `spawn` (start) | the task, its entry point, and no mode, which pSOS+'s `t_start` takes (000-5070-002, `t_start`): `kernel_start` reads only A0 and A1, so the D0 to D3 the stub passes on as its caller left them go unread, and the task starts in user mode with its interrupts unmasked, the status register its record's `+0x44`, which `kernel_create` clears (`0x14e5c`) and only `kernel_init` sets, for IDLE, to supervisor mode (`0x15eb4`) |
| 3 | `psos_ident` | `ident`, `my_pid` | name; the id and a byte through the next two; `psos_my_pid` passes no name and returns the caller's own |
| 4 | `psos_delete` | `delete` | the task |
| 5 | `psos_suspend` | `suspend` | the task |
| 6 | `psos_resume` | `resume` | the task |
| 7 | `psos_priority` | `priority` | the task, the new priority; the old through the last |
| 8 | `psos_service_8` | allocate segment, by the brochure (above) | four longs; a long through the last |
| 9 | `psos_free_segment` | free segment, likewise | the segment, as 8 returns it; error 5 one not stamped `0xe1d0`, 1 one not the caller's |
| 10 | `psos_assign_segment` | assign segment, likewise | the segment, the task (0 the caller): moves the segment from the caller's list to the task's; the task's errors, 1 to 3, then 9's |
| 16 | `psos_reclaim_segment` | | the segment, the task: 10 the other way, from the task's list to the caller's; 10's errors; nothing calls it |
| 18 | `psos_broadcast_x` | broadcast | the exchange, the message, a count in D0's low byte: gives the message to every task waiting at the exchange, then queues as many copies as the count exceeds the tasks given it; the larger of the count and the tasks given it, and those tasks, a byte each, through the next two; error 7 a message whose first long, `send_x`'s reply exchange, is not 0, 6 the exchange's queue full, 5 no buffer; nothing calls it |
| 19 | `psos_jam_x` | `jam_x` | the exchange, the message |
| 20 | `psos_create_x` | `create_x` | name, two longs; the exchange's id through the last |
| 21 | `psos_service_21` | attach exchange, likewise | name; three longs through the next three |
| 22 | `psos_delete_x` | `delete_x` | the exchange |
| 23 | `psos_send_x` | `send_x` | the exchange, the message |
| 24 | `psos_request_x` | `request_x` | the exchange, the buffer, a flag (D1) not to wait, and the ticks to wait (D0), 0 without end: error 0x80 for none without waiting, as from an interrupt (`0x15740`), 0x81 when the ticks run out (`kernel_process_ticks`, `0x14d18`) |
| 25 | `psos_signal_v` | `signal_v` | the variable, a long |
| 26 | `psos_wait_v` | `wait_v` | three longs; a long through the last |
| 27 | `psos_get_v` | `get_v` | two longs; a long through the last |
| 28 | `psos_pause` | `pause` | one long |
| 29 | `psos_announce_tick` | announce tick, by the brochure | none: counts a tick for the kernel's exit to process and advances the time of day a second every second's worth of ticks; the periodic interrupt, `0x11f82`, calls it |
| 30 | `psos_get_time` | get time of day, likewise | none; the date (the year in the high word, the month, the day), the time (the ticks' low byte, the hours, the minutes, the seconds) and the ticks into the second, a word, through three pointers, which the stub stores even on error 1, the time never set; nothing calls it |
| 31 | `psos_set_time` | set time of day, likewise | the date and time as 30 returns them, the time's top byte ignored, and the ticks in D2's low word; error 2 a bad time or tick count, 1 a bad date; `klok_task_create` sets midnight of the date at `0x101d04` |
| 32 | `psos_mode` | `mode` | the new mode and a mask, low bytes, to set the masked bits of the task's mode byte, `+0x11` of its record: 0x80 no preemption, 0x40 time slicing; the old mode, a byte, through the last; no errors |
| 33 | `psos_supervisor` | | none: sets the supervisor bit in the status register the trap returns to, so the caller goes on in supervisor mode, and returns the old in D0's low word; made by a trap in line, D7 kept, since the stack changes; `klok_task` and `spoo_task` open with it |
| 35 | `psos_create_partition` | create partition | the area, the block size, the count of blocks in D1's low word: a 12-byte header, then the blocks, each after 8 bytes of its own (its next free block or its partition, and the size); the area, the partition's id, through the last; no errors; nothing calls 35 to 38 |
| 36 | `psos_delete_partition` | delete partition | the partition, its block size; error 1 a size not the partition's, 2 a block not returned |
| 37 | `psos_get_block` | get block | the partition, its block size; a block, from A1, through the last; error 1 a size not the partition's, 2 none free |
| 38 | `psos_return_block` | return block | the partition, the block; error 1 a block not out from that partition |

<!-- address_tables.py scpi_task_create scpi_task sci_scpi_task forth_psos_call psos_start kernel_start psos_my_pid psos_delete psos_suspend psos_resume psos_priority psos_service_8 psos_free_segment psos_assign_segment psos_reclaim_segment psos_jam_x psos_create_x psos_delete_x psos_send_x psos_request_x psos_signal_v psos_wait_v psos_get_v psos_pause psos_announce_tick psos_get_time psos_set_time klok_task_create psos_mode psos_supervisor klok_task spoo_task psos_create_partition psos_delete_partition psos_get_block psos_return_block -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `scpi_task_create` | `0x294f8` | `0x38e1c` | `0x28e92` | `0x2a92a` | `0x29fce` | `0x3cbb6` | `0x39732` | `0x39d72` |
| `scpi_task` | `0x294cc` | -- | `0x28f0e` | `0x2a8fe` | `0x2a04a` | `0x3cb10` | -- | -- |
| `sci_scpi_task` | -- | `0x38df0` | -- | -- | -- | `0x3cae4` | `0x39706` | `0x39d46` |
| `forth_psos_call` | `0x1a034` | `0x2a13a` | `0x19bd8` | `0x1a3e8` | `0x19ed0` | `0x2a66e` | `0x2a0ac` | `0x29d7a` |
| `psos_start` | `0x17008` | `0x2709c` | `0x16cb6` | `0x1730c` | `0x16fae` | `0x2764a` | `0x27152` | `0x26fa6` |
| `kernel_start` | `0x14efa` | `0x24f8e` | `0x14ba8` | `0x151fe` | `0x14ea0` | `0x2550c` | `0x25044` | `0x24e98` |
| `psos_my_pid` | `0x17052` | `0x270e6` | `0x16d00` | `0x17356` | `0x16ff8` | `0x27694` | `0x2719c` | `0x26ff0` |
| `psos_delete` | `0x17062` | `0x270f6` | `0x16d10` | `0x17366` | `0x17008` | `0x276a4` | `0x271ac` | `0x27000` |
| `psos_suspend` | `0x1707a` | `0x2710e` | `0x16d28` | `0x1737e` | `0x17020` | `0x276bc` | `0x271c4` | `0x27018` |
| `psos_resume` | `0x17092` | `0x27126` | `0x16d40` | `0x17396` | `0x17038` | `0x276d4` | `0x271dc` | `0x27030` |
| `psos_priority` | `0x170aa` | `0x2713e` | `0x16d58` | `0x173ae` | `0x17050` | `0x276ec` | `0x271f4` | `0x27048` |
| `psos_service_8` | `0x1711a` | `0x271ae` | `0x16dc8` | `0x1741e` | `0x170c0` | `0x2775c` | `0x27264` | `0x270b8` |
| `psos_free_segment` | `0x1714e` | `0x271e2` | `0x16dfc` | `0x17452` | `0x170f4` | `0x27790` | `0x27298` | `0x270ec` |
| `psos_assign_segment` | `0x17166` | `0x271fa` | `0x16e14` | `0x1746a` | `0x1710c` | `0x277a8` | `0x272b0` | `0x27104` |
| `psos_reclaim_segment` | `0x17182` | `0x27216` | `0x16e30` | `0x17486` | `0x17128` | `0x277c4` | `0x272cc` | `0x27120` |
| `psos_jam_x` | `0x172c8` | `0x2735c` | `0x16f76` | `0x175cc` | `0x1726e` | `0x2790a` | `0x27412` | `0x27266` |
| `psos_create_x` | `0x17228` | `0x272bc` | `0x16ed6` | `0x1752c` | `0x171ce` | `0x2786a` | `0x27372` | `0x271c6` |
| `psos_delete_x` | `0x17294` | `0x27328` | `0x16f42` | `0x17598` | `0x1723a` | `0x278d6` | `0x273de` | `0x27232` |
| `psos_send_x` | `0x172ac` | `0x27340` | `0x16f5a` | `0x175b0` | `0x17252` | `0x278ee` | `0x273f6` | `0x2724a` |
| `psos_request_x` | `0x1731e` | `0x273b2` | `0x16fcc` | `0x17622` | `0x172c4` | `0x27960` | `0x27468` | `0x272bc` |
| `psos_signal_v` | `0x17342` | `0x273d6` | `0x16ff0` | `0x17646` | `0x172e8` | `0x27984` | `0x2748c` | `0x272e0` |
| `psos_wait_v` | `0x1735e` | `0x273f2` | `0x1700c` | `0x17662` | `0x17304` | `0x279a0` | `0x274a8` | `0x272fc` |
| `psos_get_v` | `0x1738c` | `0x27420` | `0x1703a` | `0x17690` | `0x17332` | `0x279ce` | `0x274d6` | `0x2732a` |
| `psos_pause` | `0x170d0` | `0x27164` | `0x16d7e` | `0x173d4` | `0x17076` | `0x27712` | `0x2721a` | `0x2706e` |
| `psos_announce_tick` | `0x173b6` | `0x2744a` | `0x17064` | `0x176ba` | `0x1735c` | `0x279f8` | `0x27500` | `0x27354` |
| `psos_get_time` | `0x173ca` | `0x2745e` | `0x17078` | `0x176ce` | `0x17370` | `0x27a0c` | `0x27514` | `0x27368` |
| `psos_set_time` | `0x17400` | `0x27494` | `0x170ae` | `0x17704` | `0x173a6` | `0x27a42` | `0x2754a` | `0x2739e` |
| `klok_task_create` | `0x109ae` | `0x209b0` | `0x109ae` | `0x109ae` | `0x109ae` | `0x209ae` | `0x209ae` | `0x209ae` |
| `psos_mode` | `0x170e8` | `0x2717c` | `0x16d96` | `0x173ec` | `0x1708e` | `0x2772a` | `0x27232` | `0x27086` |
| `psos_supervisor` | `0x1710e` | `0x271a2` | `0x16dbc` | `0x17412` | `0x170b4` | `0x27750` | `0x27258` | `0x270ac` |
| `klok_task` | `0x10b1e` | `0x20b20` | `0x10b1e` | `0x10b1e` | `0x10b1e` | `0x20b1e` | `0x20b1e` | `0x20b1e` |
| `spoo_task` | `0x1fc4c` | `0x2f4de` | `0x1fd12` | `0x20f7a` | `0x20e4e` | `0x315dc` | `0x2feee` | `0x2ff1a` |
| `psos_create_partition` | `0x1719e` | `0x27232` | `0x16e4c` | `0x174a2` | `0x17144` | `0x277e0` | `0x272e8` | `0x2713c` |
| `psos_delete_partition` | `0x171c8` | `0x2725c` | `0x16e76` | `0x174cc` | `0x1716e` | `0x2780a` | `0x27312` | `0x27166` |
| `psos_get_block` | `0x171e4` | `0x27278` | `0x16e92` | `0x174e8` | `0x1718a` | `0x27826` | `0x2732e` | `0x27182` |
| `psos_return_block` | `0x1720c` | `0x272a0` | `0x16eba` | `0x17510` | `0x171b2` | `0x2784e` | `0x27356` | `0x271aa` |
<!-- end address_tables.py -->

The console's `dev_init`, `dev_open`, `dev_close`, `dev_read`,
`dev_write` and `dev_ctrl` make I/O functions 0 to 5 in turn, through
`forth_psos_io_call`; `!iodev` closes a device and opens another, and
`expect` reads.

| Function | Stub | Arguments |
| -------- | ---- | --------- |
| 0, init | `psos_io_init` | the device |
| 1, open | `psos_io_open` | the device, a long |
| 2, close | `psos_io_close` | the device |
| 3, read | `psos_io_read` | the device, the buffer, the length, in and out |
| 4, write | `psos_io_write` | the device, the buffer, the length, in and out |
| 5, control | `psos_io_control` | the device, two longs |

<!-- address_tables.py forth_psos_io_call psos_io_open psos_io_close psos_io_read psos_io_write psos_io_control -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `forth_psos_io_call` | `0x1a318` | `0x2a41e` | `0x19ebc` | `0x1a6cc` | `0x1a1b4` | `0x2a952` | `0x2a390` | `0x2a05e` |
| `psos_io_open` | `0x1743c` | `0x274d0` | `0x170ea` | `0x17740` | `0x173e2` | `0x27a7e` | `0x27586` | `0x273da` |
| `psos_io_close` | `0x17458` | `0x274ec` | `0x17106` | `0x1775c` | `0x173fe` | `0x27a9a` | `0x275a2` | `0x273f6` |
| `psos_io_read` | `0x17470` | `0x27504` | `0x1711e` | `0x17774` | `0x17416` | `0x27ab2` | `0x275ba` | `0x2740e` |
| `psos_io_write` | `0x174a2` | `0x27536` | `0x17150` | `0x177a6` | `0x17448` | `0x27ae4` | `0x275ec` | `0x27440` |
| `psos_io_control` | `0x174d4` | `0x27568` | `0x17182` | `0x177d8` | `0x1747a` | `0x27b16` | `0x2761e` | `0x27472` |
<!-- end address_tables.py -->
