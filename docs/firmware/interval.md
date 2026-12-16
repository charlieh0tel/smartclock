# The interval

Addresses are the Z3816A 4001's unless another image is named.
Routines and labels are named as in each image's `names.tsv`; the
tables give each image's address for them (`make check-address-tables`).

## What the query returns

Three nodes in the command tree are named `TINTerval`.  Their parents:

| Node | Path | Query handler |
| ---- | ---- | ------------- |
| `0x5f854` | `:SOURce:SYNChronization:TINTerval` | `FUN_0003f8fa` |
| `0x60dbc` | `:SOURce:PTIMe:TINTerval` | `FUN_0003f8fa` |
| `0x63fb2` | `:DIAGnostic:PTIMe:TINTerval` | `FUN_0003b052` |

(Parents are resolved as in `rewrite.md`, "Note on the disassembly".)  `:SOURce`
is optional, so the first is `:SYNChronization:TINTerval?` and the
second `:PTIMe:TINTerval?`; they share a handler.  Polled on a 58503A,
`:PTIM:TINT?` answers with the `:SYNC:TINT?` value, held for ten polls
like it (`../hardware-investigations.md`, item 8).  The handler
copies the 32-bit value `interval_mean` into its reply, tagged with
the halfword `0xfff6` (−10), when the flag `interval_mean_flag` is
set.  The value is a single-precision float in seconds: `pll_normal`
stores there the float sum of the readings divided by their count,
converted to float (below).  The
receiver prints it to 10⁻¹⁰ s: seven readings -- one from a recorded
transcript, six from a 58503A through the daemon -- are all whole
tenths of a nanosecond, as a −10 resolution would give.  How the reply
formatter uses the tag was not traced.

The `PTIMe` node's handler, `FUN_0003b052`, answers from elsewhere:
under the lock `set_interrupt_mask` takes, it converts the double
`interval_reading` -- the latest one-second reading, see "One
reading" below -- to a float for the reply, tagged with the halfword at `0x102670`,
when the byte at `0x10266e` is set, and otherwise fails with code
0xc.  So `:DIAGnostic:PTIMe:TINTerval?` is one reading, and
`:SYNChronization:TINTerval?` and `:PTIMe:TINTerval?` the mean of
ten.  A Z3805A answered the `DIAGnostic` form in the keyword sweep
(`../scpi/undocumented.md`, "`:DIAGnostic:PTIMe:TINTerval`").  On a 58503A
the ten-second value is the mean of those readings
(`../hardware-investigations.md`, item 8).

<!-- address_tables.py set_interrupt_mask interval_mean interval_mean_flag interval_reading pll_normal -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `set_interrupt_mask` | `0x13590` | `0x2358a` | `0x13378` | `0x134e0` | `0x13378` | `0x23584` | `0x23488` | `0x2351c` |
| `interval_mean` | `0x10285e` | `0x1032b0` | `0x102530` | `0x103312` | `0x102538` | `0x102c5c` | `0x102c0c` | `0x102a88` |
| `interval_mean_flag` | `0x102862` | `0x1032b4` | `0x102534` | `0x103316` | `0x10253c` | `0x102c60` | `0x102c10` | `0x102a8c` |
| `interval_reading` | `0x1022ae` | `0x1029ee` | `0x101f94` | `0x102a50` | `0x101f9c` | `0x10268c` | `0x102666` | `0x1024ea` |
| `pll_normal` | `0x4495a` | `0x498ee` | `0x44928` | `0x4520c` | `0x448fc` | `0x4ddea` | `0x4824a` | `0x49b1e` |
<!-- end address_tables.py -->

## The ten-second average

`pll_normal` writes both.  Each second it takes a reading and, if
valid, adds it to a running sum with a count at `0x102735`.  A
counter at `0x102734` runs to ten; at ten, the sum is divided by the
count, the flag is set and the mean is stored in `interval_mean`.

Polled once a second, a 58503A holds each value for ten polls: this
schedule seen from outside (`../hardware-investigations.md`, item 8).

## One reading

`interval_next_reading` calls `counter_read`, which fills the double
`interval_reading`:

1. Two readiness checks (`counter_wait_ready`) poll an FPGA status
   byte, up to 512 times each.
2. `counter_read_raw` reads the coarse count as three bytes, and
   `int64_to_double` converts it, with its sign, to a double.
3. `interpolator_read` reads the interpolator; an offset is subtracted and
   the result divided by a scale, both from a calibration block, and
   added to the count.
4. The sum is multiplied by `0x3e7ad7f29abcaf48`, which is 1.0e-7:
   the firmware's conversion scale, 100 ns a tick, a 10 MHz clock's.
   The Z3816A's FPGA divides 9,830,400 to its 1 PPS, which implies a
   9.8304 MHz clock and a tick 1.7% longer (`z3816a-trace.md`); which
   the board runs, and how the scale fits it, is open
   (`fpga-comparison.md`, "The six designs").
5. A calibration double is subtracted, 0.3932162 s in the Z3816A
   (`counter.md`, "Which 1 PPS edges").
6. The long `scpi_value_DIAGnostic_TOFFset` is converted and added.

`scpi_value_DIAGnostic_TOFFset` is a stored constant, not a live
value: `calibration_block_read` loads it, with
`scpi_value_DIAGnostic_ROSCillator_TCOefficient` and
`pps_cable_delay_offset`, from a checksummed 64-byte block at
`0x400080`, and `save_calibration_block` writes them back.

On failure the reading is replaced by a sentinel double and one of four
error codes is logged.

<!-- address_tables.py interval_next_reading counter_read counter_wait_ready counter_read_raw int64_to_double interpolator_read scpi_value_DIAGnostic_TOFFset calibration_block_read scpi_value_DIAGnostic_ROSCillator_TCOefficient pps_cable_delay_offset save_calibration_block -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `interval_next_reading` | `0x450e0` | `0x4a0f4` | `0x44ff4` | `0x45a12` | `0x44fbc` | `0x4e5bc` | `0x489de` | `0x4a338` |
| `counter_read` | `0x40dcc` | `0x44d40` | `0x40d34` | `0x40d84` | `0x40d34` | `0x498be` | `0x4467a` | `0x45810` |
| `counter_wait_ready` | `0x409a8` | `0x4491c` | `0x4091a` | `0x40960` | `0x4091a` | `0x4944e` | `0x44256` | `0x45410` |
| `counter_read_raw` | `0x40c94` | `0x44c08` | `0x40c06` | `0x40c4c` | `0x40c06` | `0x49766` | `0x44542` | `0x456fc` |
| `int64_to_double` | `0x41238` | `0x4593e` | `0x411ae` | `0x411f4` | `0x4119c` | `0x49d3a` | `0x44ae2` | `0x45c0e` |
| `interpolator_read` | `0x40ce4` | `0x44c58` | `0x40c56` | `0x40c9c` | `0x40c56` | `0x497b6` | `0x44592` | `0x4574c` |
| `scpi_value_DIAGnostic_TOFFset` | `0x102018` | `0x102712` | `0x101d0e` | `0x102774` | `0x101d10` | `0x1023bc` | `0x1023d0` | `0x10221a` |
| `calibration_block_read` | `0x30ba8` | `0x40cf0` | `0x2fb14` | `0x328e0` | `0x30c1e` | `0x450e6` | `0x4045c` | `0x41910` |
| `scpi_value_DIAGnostic_ROSCillator_TCOefficient` | `0x102014` | `0x10270a` | `0x101d0a` | `0x10276c` | `0x101d0c` | `0x1023b8` | `0x1023cc` | `0x102212` |
| `pps_cable_delay_offset` | `0x10201c` | `0x102716` | -- | `0x102778` | -- | `0x1023c0` | `0x1023d4` | `0x10221e` |
| `save_calibration_block` | `0x30b24` | `0x40aa0` | `0x2fb56` | `0x32690` | `0x30c60` | `0x44f8a` | `0x404be` | `0x4173c` |
<!-- end address_tables.py -->

## The FPGA

The counter is read through a port, `fpga_port`.  `fpga_read` writes
a register index into a control byte, shadowed in `fconf_regs`, and
reads back four bits; `fpga_read_byte` reads two nibbles for a byte;
the count is assembled from three bytes, register selectors `0x16`,
`0x14` and `0x12`.

`counter.md` follows the counter in the Z3805A 3543B in detail: its
registers, the order it is armed and read in, the calibration and the
1 PPS edges.  The routines above are its routines of the same names,
matched by `image_diff.py` (their `names.tsv` notes).  The design the
Z3816A loads is `z3816a-trace.md`.

<!-- address_tables.py fpga_port fpga_read fconf_regs fpga_read_byte -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `fpga_port` | `0x304000` | `0x304000` | `0x304000` | `0x304000` | `0x304000` | `0x304000` | `0x304000` | `0x304000` |
| `fpga_read` | `0x40798` | `0x4470c` | `0x4076a` | `0x4079a` | `0x4076a` | `0x4929e` | `0x440a6` | `0x451dc` |
| `fconf_regs` | `0x1022bb` | `0x1029fb` | `0x101fa1` | `0x102a5d` | `0x101fa9` | `0x102699` | `0x102673` | `0x1024f7` |
| `fpga_read_byte` | `0x40c34` | `0x44ba8` | `0x40ba6` | `0x40bec` | `0x40ba6` | `0x49706` | `0x444e2` | `0x4569c` |
<!-- end address_tables.py -->

## In every image

The same code is in every image, at other addresses, except that the
Z3817A's `counter_read` takes the count alone, with no interpolator
term: its `interpolator_read` has no caller (`z3817a-3752.md`, "How it
differs from the Z3815A").  In the images of the table below, read
with Ghidra 12.1.3, the `SYNChronization` and `PTIMe` forms share a
query handler that returns the float mean of ten one-second readings,
tagged `0xfff6`, while its flag is set; the `DIAGnostic` form has its
own handler, which returns the latest reading, a double converted to
float, with the tag stored beside it; `pll_normal` and `startup_pll`
each count readings to ten and store the mean.  Each image also holds
the 1.0e-7 tick constant (`0x3e7ad7f29abcaf48`) and the FPGA port
`0x304000` and calibration block `0x400080` addresses.  In each, the
mean and its flag (`interval_mean`, `interval_mean_flag`) sit four
bytes apart, and the reading and its flag eight (`interval_reading`)
("What the query returns").  The Z3805A
1.01.03's and the Z3817A's handlers are not compared here.

| Image | `:SYNC:TINT?` handler | `:DIAG:PTIM:TINT?` handler |
| ----- | --------------------- | -------------------------- |
| Z3816A 4001 | `0x3f8fa` | `0x3b052` |
| Z3801A 3543 | `0x2efb8` | `0x2a75a` |
| Z3805A 3543B | `0x300b2` | `0x2b896` |
| 58503A 3633 | `0x2fbf6` | `0x2b344` |
| 58503A 3704 | `0x2fe82` | `0x2b3ec` |
| Z3815A 4010 | `0x44112` | `0x3ec0a` |
| 58503B 1.01.04 | `0x3ff46` | `0x3ae28` |

Two differences:

- **The 58503B counts to a stored limit.**  Its averaging routine ends
  the run when the count reaches the byte at `0x1032ae` rather than
  ten; the one routine that writes that byte, an initializer
  (`pll_init`), sets it to 10.  So the mean is still of ten readings.
- **Other stages write the mean too.**  In every image `startup_pll`
  averages its ten-second blocks and stores the mean as `pll_normal`
  does, and `holdover` stores its own block's mean and sets or clears
  the flag.  In 3704, the 58503B, the Z3805A 1.01.03, the Z3815A and
  the Z3817A, `fine`, the state machine that prints
  `i= %d, ti= %.1f, ...` (`loop.md`, "Fine acquisition"), stores the
  mean of its fit's readings and sets the flag, and `enter_holdover`
  and `powerup` clear the flag; the Z3815A's `fine` stores single
  readings too, and its `n3_lock_pll` writes the mean
  (`third_party/firmware/rewritten/z3815a-4010/pll_stages.c`).  In
  every image `pllp_task` clears the flag as the task starts; so do
  `pll_stage_status` in the Z3801A, the Z3805A 3543B and the Z3816A,
  and `fine_sync_adjust` and `sync_perform` in the 58503B, the Z3805A
  1.01.03 and the Z3817A.

<!-- address_tables.py pll_init fine startup_pll holdover n3_lock_pll pllp_task pll_stage_status enter_holdover powerup fine_sync_adjust sync_perform -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `pll_init` | `0x475ac` | `0x4c6de` | `0x4739c` | `0x47e54` | `0x473d2` | `0x50b4c` | `0x4af24` | `0x4c9a0` |
| `fine` | `0x454d4` | `0x4a356` | `0x453c4` | `0x45c74` | `0x4538c` | `0x4ea54` | `0x48db6` | `0x4a6f2` |
| `startup_pll` | `0x4429e` | `0x4915a` | `0x442ca` | `0x44a78` | `0x4429e` | `0x4d652` | `0x47bac` | `0x493da` |
| `holdover` | `0x43ab8` | `0x488ba` | `0x43abc` | `0x441d8` | `0x43a90` | `0x4ce18` | `0x473de` | `0x48b58` |
| `n3_lock_pll` | -- | -- | -- | -- | -- | `0x519ce` | -- | -- |
| `pllp_task` | `0x47716` | `0x4c84e` | `0x474f2` | `0x47fc4` | `0x47528` | `0x50d06` | `0x4b088` | `0x4cb34` |
| `pll_stage_status` | `0x466c4` | `0x4b76a` | `0x464ee` | `0x470a8` | `0x46524` | `0x4fe02` | `0x4a018` | `0x4ba32` |
| `enter_holdover` | `0x4396e` | `0x48768` | `0x439a6` | `0x44090` | `0x4397a` | `0x4cc8c` | `0x47296` | `0x48a10` |
| `powerup` | `0x46072` | `0x4b102` | `0x45ec6` | `0x469c2` | `0x45e8e` | `0x4f76a` | `0x498a8` | `0x4b3d6` |
| `fine_sync_adjust` | `0x44fb2` | `0x49f76` | `0x44eba` | `0x45894` | `0x44e8e` | `0x4e48e` | `0x48888` | `0x4a1b8` |
| `sync_perform` | `0x45082` | `0x4a050` | `0x44f8a` | `0x4596e` | `0x44f5e` | `0x4e55e` | `0x48958` | `0x4a292` |
<!-- end address_tables.py -->
