# The debug console

In short:

- In: `:SYSTem:LANGuage "PFORTH"` at the SCPI prompt; the console
  answers `pForth $Revision: 1.2 $` on the same port and settings.
  Stop anything holding the port first.
- Out: `halt`, back to SCPI with no restart and no EEPROM write.  A
  power cycle also returns to SCPI.  There is no `bye` or `quit`.
- Words defined in one visit are gone in the next.

See "Getting to it" and "Leaving it" below.

Addresses are the Z3816A 4001's unless an image is named.  Routines
and labels are named as in each image's `names.tsv`; the tables give
each image's address for them (`make check-address-tables`).

The firmware contains a Forth interpreter, identified by
`pForth $Revision: 1.2 $` at `0x28fa4`.

Its dictionary runs from `0x2a472` to `0x2aeea`: 154 words, each an
entry of a link to the previous entry, a code pointer, two 16-bit
fields and the name.  Every image's words, by image, are in
`pforth/`.  The names are lower case -- `dup`, `swap`, `if`,
`do`, `loop`, `:`, `create`, `does>`, `words`, `sin`, `cos` -- and
include words that call the real-time system directly: `spawn`,
`suspend`, `resume`, `priority`, `my_pid`, `send_x`, `request_x`,
`jam_x`, `delete_x`, `signal_v`, `wait_v`, `dev_open`, `dev_read`,
`dev_write`, `dev_ctrl`.  That layout and those names are not Phil
Burk's portable pForth; what the name stands for here is not known.

Every word's code pointer is a 68000 routine of its own -- only one
pair share one -- so none is a Forth definition, which would point at a
common routine that runs a list of other words.  No Forth source text
is stored in the image.  The interpreter is a shell over compiled
code, not a language any of the firmware is written in; `:` can still
define words at run time, and a word named `startup` exists, so the
image cannot show whether Forth is loaded from elsewhere at boot.

A second table, around `0x2d300`, holds the firmware's own words, each
a name followed by the address of its code.  Among them:

    loop_time   pll_rep    efc_rep    pr_efc      efc_write   efc_wr
    fpll_restart          ppll_debug  lock        phase_off   hpr_pll
    dmessage    dmes_pllp  dmes_gpsm  dmes_hmon   dmes_klok   dmes_curv
    dmes_scpi   dmes_spoo  dmes_root  dmes_all
    adc_read    pr_adc_avg hdac_write hdac_all    doven
    gps_query   gps_query_all         pr_time_raim            pr_satview
    pr_hold_cause         wr_eeprom   clear_nv    master_reset  crash

`pll_rep`'s `current drift = %.1e / day` (`0x2c3bf`) prints zero: the
float it scales, at `0x102bcc`, is only ever cleared, with the loop's
state (`rewritten/z3816a-4001/console.c`, `diag_pll_rep`).

## The kernel's registers

The words run with four registers given over to the interpreter, read
from the Z3805A 3543B image (addresses below are its):

- A6 is the data stack, growing down: `(A6)+` pops, `-(A6)` pushes.
- A5 points just past the task's user area, which the words read at
  negative offsets.
- A4 is the dictionary pointer: `,` stores through it, and `;`
  compiles an `rts` with `move.w #0x4e75,(A4)+`.
- A3 is the input, the next character of the text interpreted.

The words that show each user variable name it:

| Offset from A5 | Variable | Shown by |
| -------------- | -------- | -------- |
| `-0x28` | `iodev`, a word | `expect` reads it, `!iodev` sets it |
| `-0x22` | `pad` | `pad` pushes it |
| `-0x1e` | `tib` | `tib` pushes it |
| `-0x1a` | `fence` | `fence` pushes its address, `unfence` resets it |
| `-0x16` | the latest word defined | `forget`, `immediate`, `recurse`, `words`, `;` |
| `-0x12` | `here` | `here` stores A4 there and pushes its address |
| `-0xe` | `base` | `decimal` stores 10, `hex` 16, `base` pushes its address |
| `-0xa` | `state`, a word | `[` clears it, `]` sets it, `state` pushes it |
| `-0x8` | the data stack's base | `depth` is it less A6, over 4; `abort` reloads A6 from it |
| `-0x4` | the return stack's base | `abort` reloads SP from it |

`console_task` points `tib` at `forth_terminal_input` and `pad` at
`forth_pad_buffer`, 134 bytes each, the second up to
`console_task_id`, the p4th task's id, which `console_task_create`
stores and the word `root` pushes the address of.
`forth_build_prompt` writes `forth_prompt` (10 bytes) from `-0x26`
and `forth_base_letters`.  `-0x26` to `-0x23` are not read by any
word.  `forth_print_string` writes the string in D0 to `iodev` with
I/O function 4, which is `type`'s work.

The words share a few internal routines, named for what they do:
`forth_refill` skips spaces (`forth_skip_spaces`, `forth_is_space`)
and, at the end of the input, prints the prompt `forth_build_prompt`
makes -- `p4th`, the base's letter, then `>`, or `>>` while compiling
-- and reads a line (`forth_read_line`); `forth_parse_word` copies the
next word into `pad`; `forth_find` looks it up from the latest word
down, skipping hidden ones; `forth_parse_number` converts it in `base`
through `forth_digit`, or prints `: not found`.  Defining and
compiling use `forth_create_header`, `forth_align`,
`forth_compile_code`, `forth_compile_constant`,
`forth_resolve_branch` and `forth_check_pairs` ("ERROR: Mismatched"),
`forth_compile_code` copying the control words' code runs,
`forth_code_do` to `forth_code_repeat` (`0x1939c` to `0x19417`) and
`forth_code_does`; the arithmetic, `forth_multiply`,
`forth_divide_signed`, `forth_divide_unsigned` and
`forth_divide_short`; printing a number, `forth_digit_char` and
`forth_print_number`; `spawn` pads a task's name with spaces through
`forth_space_if_zero`.

<!-- address_tables.py console_task forth_terminal_input forth_pad_buffer console_task_id console_task_create forth_build_prompt forth_prompt forth_base_letters forth_print_string forth_refill forth_skip_spaces forth_is_space forth_read_line forth_parse_word forth_find forth_parse_number forth_digit forth_create_header forth_align forth_compile_code forth_compile_constant forth_resolve_branch forth_check_pairs forth_code_do forth_code_repeat forth_code_does forth_multiply forth_divide_signed forth_divide_unsigned forth_divide_short forth_digit_char forth_print_number forth_space_if_zero -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `console_task` | `0x1b040` | `0x2b146` | `0x1abe4` | `0x1b3f4` | `0x1aedc` | `0x2b67a` | `0x2b0b8` | `0x2ad86` |
| `forth_terminal_input` | `0x100be4` | -- | `0x100a04` | `0x101080` | `0x100a04` | -- | -- | -- |
| `forth_pad_buffer` | `0x100c6a` | -- | `0x100a8a` | `0x101106` | `0x100a8a` | -- | -- | -- |
| `console_task_id` | `0x100cf0` | `0x101080` | `0x100b10` | `0x10118c` | `0x100b10` | `0x100dc8` | `0x100d60` | `0x100d14` |
| `console_task_create` | `0x1afc0` | `0x2b0c6` | `0x1ab64` | `0x1b374` | `0x1ae5c` | `0x2b5fa` | `0x2b038` | `0x2ad06` |
| `forth_build_prompt` | `0x191fa` | `0x29300` | `0x18d9e` | `0x195ae` | `0x19096` | `0x29834` | `0x29272` | `0x28f40` |
| `forth_prompt` | `0x100cf4` | `0x101084` | `0x100b14` | `0x101190` | `0x100b14` | `0x100dcc` | `0x100d64` | `0x100d18` |
| `forth_base_letters` | `0x191ea` | `0x292f0` | `0x18d8e` | `0x1959e` | `0x19086` | `0x29824` | `0x29262` | `0x28f30` |
| `forth_print_string` | `0x192b4` | `0x293ba` | `0x18e58` | `0x19668` | `0x19150` | `0x298ee` | `0x2932c` | `0x28ffa` |
| `forth_refill` | `0x1928e` | `0x29394` | `0x18e32` | `0x19642` | `0x1912a` | `0x298c8` | `0x29306` | `0x28fd4` |
| `forth_skip_spaces` | `0x191d0` | `0x292d6` | `0x18d74` | `0x19584` | `0x1906c` | `0x2980a` | `0x29248` | `0x28f16` |
| `forth_is_space` | `0x191a6` | `0x292ac` | `0x18d4a` | `0x1955a` | `0x19042` | `0x297e0` | `0x2921e` | `0x28eec` |
| `forth_read_line` | `0x1924c` | `0x29352` | `0x18df0` | `0x19600` | `0x190e8` | `0x29886` | `0x292c4` | `0x28f92` |
| `forth_parse_word` | `0x19272` | `0x29378` | `0x18e16` | `0x19626` | `0x1910e` | `0x298ac` | `0x292ea` | `0x28fb8` |
| `forth_find` | `0x19130` | `0x29236` | `0x18cd4` | `0x194e4` | `0x18fcc` | `0x2976a` | `0x291a8` | `0x28e76` |
| `forth_parse_number` | `0x190cc` | `0x291d2` | `0x18c70` | `0x19480` | `0x18f68` | `0x29706` | `0x29144` | `0x28e12` |
| `forth_digit` | `0x19188` | `0x2928e` | `0x18d2c` | `0x1953c` | `0x19024` | `0x297c2` | `0x29200` | `0x28ece` |
| `forth_create_header` | `0x197f0` | `0x298f6` | `0x19394` | `0x19ba4` | `0x1968c` | `0x29e2a` | `0x29868` | `0x29536` |
| `forth_align` | `0x1917c` | `0x29282` | `0x18d20` | `0x19530` | `0x19018` | `0x297b6` | `0x291f4` | `0x28ec2` |
| `forth_compile_code` | `0x1949c` | `0x295a2` | `0x19040` | `0x19850` | `0x19338` | `0x29ad6` | `0x29514` | `0x291e2` |
| `forth_compile_constant` | `0x19864` | `0x2996a` | `0x19408` | `0x19c18` | `0x19700` | `0x29e9e` | `0x298dc` | `0x295aa` |
| `forth_resolve_branch` | `0x194b2` | `0x295b8` | `0x19056` | `0x19866` | `0x1934e` | `0x29aec` | `0x2952a` | `0x291f8` |
| `forth_check_pairs` | `0x194dc` | `0x295e2` | `0x19080` | `0x19890` | `0x19378` | `0x29b16` | `0x29554` | `0x29222` |
| `forth_code_do` | `0x19500` | `0x29606` | `0x190a4` | `0x198b4` | `0x1939c` | `0x29b3a` | `0x29578` | `0x29246` |
| `forth_code_repeat` | `0x19574` | `0x2967a` | `0x19118` | `0x19928` | `0x19410` | `0x29bae` | `0x295ec` | `0x292ba` |
| `forth_code_does` | `0x19f32` | `0x2a038` | `0x19ad6` | `0x1a2e6` | `0x19dce` | `0x2a56c` | `0x29faa` | `0x29c78` |
| `forth_multiply` | `0x1993e` | `0x29a44` | `0x194e2` | `0x19cf2` | `0x197da` | `0x29f78` | `0x299b6` | `0x29684` |
| `forth_divide_signed` | `0x1995e` | `0x29a64` | `0x19502` | `0x19d12` | `0x197fa` | `0x29f98` | `0x299d6` | `0x296a4` |
| `forth_divide_unsigned` | `0x1998c` | `0x29a92` | `0x19530` | `0x19d40` | `0x19828` | `0x29fc6` | `0x29a04` | `0x296d2` |
| `forth_divide_short` | `0x199b0` | `0x29ab6` | `0x19554` | `0x19d64` | `0x1984c` | `0x29fea` | `0x29a28` | `0x296f6` |
| `forth_digit_char` | `0x19abe` | `0x29bc4` | `0x19662` | `0x19e72` | `0x1995a` | `0x2a0f8` | `0x29b36` | `0x29804` |
| `forth_print_number` | `0x19ad0` | `0x29bd6` | `0x19674` | `0x19e84` | `0x1996c` | `0x2a10a` | `0x29b48` | `0x29816` |
| `forth_space_if_zero` | `0x1a1a0` | `0x2a2a6` | `0x19d44` | `0x1a554` | `0x1a03c` | `0x2a7da` | `0x2a218` | `0x29ee6` |
<!-- end address_tables.py -->

## Getting to it

`:SYSTem:LANGuage` is the way in.  097-59551-02 4-15 documents two
values, `INSTALL` and `PRIMARY`; the handler, `FUN_0003fe8a`, accepts a
third.  It upper-cases its argument and compares it with `PFORTH`
(`0x4003f`) and then `INSTALL`; a match records which in
`scpi_language` -- 0 for `PFORTH`, 1 for `INSTALL` -- and returns
`0xffffffc4`, which ends the SCPI parser's loop.  Anything else goes to `status_report_from`.

The comparison is guarded by a check of the port the command came
from, `scpi_input_source`: only port 1 may change the language.  That is
the rule 097-59551-02 states for the 59551A, whose front-panel PORT 2
is a second SCPI port that "cannot be used to upgrade the Receiver
firmware".  The `*IDN?` handler keeps a reply buffer per port for the
same reason.  In this image `scpi_input_source` returns 1
unconditionally, so the Z3816A accepts the command on its one port.

`scpi_task_run`, the SCPI task, runs the parser on its port and, when
the parser returns, reads `scpi_language`: for `PFORTH` it calls
`spoo_run` with `console_init`; for `INSTALL` it calls
`enter_installer`; then it ends itself through `psos_delete`.  The
choice is held only in RAM -- nothing else writes `scpi_language` and
nothing reads it at startup -- so a
power cycle starts the SCPI task again.

`spoo_run` runs the function it is given at once when the byte
`spoo_started` is clear, and otherwise queues it to `spoo_exchange`
for another task to run.  `console_init` is the console's start: it
initializes the interpreter (`pforth_dictionary_init`), defines `ps`,
`mem_rep` and `s_rep` (`0x232f6`), registers the diagnostic words
(`diag_words_define`), evaluates the phrase `0 !iodev`
(`console_first_phrase`) and prints `pForth $Revision: 1.2 $`
(`0x28fa2`), then spawns the interpreter (`console_task_create`).
`!iodev` (`0x2a454`) closes the current device and opens the new one
through `trap #4`, the pSOS device supervisor `kernel_dispatch_io`,
whose device number is D0 with the major number in its high byte and
whose function code is D7, 0 to 5 -- `emit` writes with code 4
(through `forth_print_string`) and `expect`
reads with code 3 (`0x29f3a`).  `!iodev` (Z3805A 3543B `0x1a278`)
pushes the device it replaces (`0x1a28e`), so the console starts with
one cell on its stack, the string device's number, and `.s` in a fresh
console prints `512`.  And `.` on an empty stack prints the cell below
the stack's base before ` ?Stack empty`: `interpret` checks the depth
only before each word (`0x18f0e`).  Both were read from the code and
seen in the harness's console sessions (`rewrite.md`, "Hand-written
C"), not tried on a unit.  So the console's port is pSOS device
0.  Major number 0 is the SCI: the start-up code at `0x57fc4` copies
the pSOS configuration from `psos_config_defaults` to `psos_config` and
the I/O switch table from `io_table_defaults` to `io_table` (the
configuration's word at +0x22,
the highest major, is 2, and its long at +0x24 points to `io_table`); the
table is eighteen `jmp` stubs, six per major, and major 0's are the
SCI driver's -- `sci_init`, the initialization that creates `sciR`
and `sciW`, then `sci_lock`, `sci_unlock`, `sci_read`, `sci_write`
and `sci_reconfigure` for open, close, read, write and control.  So
the console reads and writes the same port as SCPI.  The same
`de_open(0)` is made in `scpi_port_open`, and `de_open(1)` in
`sci_release_for_timecode`.

The word list (the 154 kernel words, and the 80 diagnostic words from
`diag_words`; every code pointer in both tables is
an even ROM address) is a stock kernel plus pSOS wrappers -- `spawn`,
`delete`, `suspend`, `resume`, `priority`, `send_x`, `request_x`,
`signal_v`, `wait_v`, `dev_init`, `dev_open`, `dev_close`, `dev_read`,
`dev_write`, `dev_ctrl`, `!iodev` -- and the diagnostic words.  It has
no `bye`, `quit` or `exit`; the way back to SCPI is `halt` (see
"Leaving it").

<!-- address_tables.py scpi_language status_report_from scpi_input_source scpi_task_run spoo_run console_init enter_installer psos_delete spoo_started spoo_exchange pforth_dictionary_init diag_words_define console_first_phrase console_task_create kernel_dispatch_io forth_print_string psos_config_defaults psos_config io_table_defaults io_table sci_init sci_lock sci_unlock sci_read sci_write sci_reconfigure scpi_port_open sci_release_for_timecode diag_words -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `scpi_language` | `0x102f76` | `0x103a1a` | `0x102c34` | `0x103a7e` | `0x102c62` | `0x1036ba` | `0x103326` | `0x1031ce` |
| `status_report_from` | `0x2bcfa` | `0x3bdee` | `0x2adc4` | `0x2d76a` | `0x2bf00` | `0x3fac2` | `0x3b7d8` | `0x3cc46` |
| `scpi_input_source` | `0x29246` | `0x38b6a` | `0x2899e` | `0x2a678` | `0x29ada` | `0x3c84e` | `0x39480` | `0x39ac0` |
| `scpi_task_run` | `0x293c2` | `0x38ce6` | -- | `0x2a7f4` | -- | `0x3c9da` | `0x395fc` | `0x39c3c` |
| `spoo_run` | `0x1fb64` | `0x2f3f6` | `0x1fc2a` | `0x20e92` | `0x20d66` | `0x314f4` | `0x2fe06` | `0x2fe32` |
| `console_init` | `0x1317e` | `0x23178` | `0x12faa` | `0x13112` | `0x12faa` | `0x2317c` | `0x230ba` | `0x23146` |
| `enter_installer` | `0x130da` | `0x230c2` | `0x12f2c` | `0x1308e` | `0x12f2c` | `0x230d2` | `0x23036` | `0x230c2` |
| `psos_delete` | `0x17062` | `0x270f6` | `0x16d10` | `0x17366` | `0x17008` | `0x276a4` | `0x271ac` | `0x27000` |
| `spoo_started` | `0x1034cc` | `0x103f5a` | `0x103178` | `0x1042c2` | `0x1032fc` | `0x103e72` | `0x10385e` | `0x1039be` |
| `spoo_exchange` | `0x1034c8` | `0x103f56` | `0x103174` | `0x1042be` | `0x1032f8` | `0x103e6e` | `0x10385a` | `0x1039ba` |
| `pforth_dictionary_init` | `0x1ae8c` | `0x2af92` | `0x1aa30` | `0x1b240` | `0x1ad28` | `0x2b4c6` | `0x2af04` | `0x2abd2` |
| `diag_words_define` | `0x1c1b2` | `0x2c0f4` | `0x1be96` | `0x1c3f6` | `0x1c18e` | `0x2c868` | `0x2c22e` | `0x2bda8` |
| `console_first_phrase` | `0x18f20` | `0x29026` | `0x18ac4` | `0x192d4` | `0x18dbc` | `0x2955a` | `0x28f98` | `0x28c66` |
| `console_task_create` | `0x1afc0` | `0x2b0c6` | `0x1ab64` | `0x1b374` | `0x1ae5c` | `0x2b5fa` | `0x2b038` | `0x2ad06` |
| `kernel_dispatch_io` | `0x14c64` | `0x24cf8` | `0x14912` | `0x14f68` | `0x14c0a` | `0x25276` | `0x24dae` | `0x24c02` |
| `forth_print_string` | `0x192b4` | `0x293ba` | `0x18e58` | `0x19668` | `0x19150` | `0x298ee` | `0x2932c` | `0x28ffa` |
| `psos_config_defaults` | `0x53f6c` | `0x5bb8a` | `0x511e8` | `0x55890` | `0x5122a` | `0x5ed0a` | `0x581bc` | `0x58dce` |
| `psos_config` | `0x10294c` | `0x1033f0` | `0x10261e` | `0x103454` | `0x10264c` | `0x102e64` | `0x102cfc` | `0x102ba4` |
| `io_table_defaults` | `0x54420` | `0x5c042` | `0x516d8` | `0x55d48` | `0x5171a` | `0x5f1be` | `0x58670` | `0x59286` |
| `io_table` | `0x1028e0` | `0x103360` | `0x1025b2` | `0x1033c4` | `0x1025bc` | `0x102dd4` | `0x102c90` | `0x102b38` |
| `sci_init` | -- | `0x2e3a8` | -- | `0x1fe7a` | `0x1fdb6` | `0x3046e` | `0x2ed56` | `0x2ee64` |
| `sci_lock` | -- | `0x2e300` | -- | `0x1fdd2` | `0x1fd0e` | `0x303c6` | `0x2ecae` | `0x2edbc` |
| `sci_unlock` | -- | `0x2e212` | -- | `0x1fce4` | `0x1fc20` | `0x302d8` | `0x2ebc0` | `0x2ecce` |
| `sci_read` | -- | `0x2e7ae` | -- | `0x20292` | `0x20190` | `0x30868` | `0x2f15c` | `0x2f25e` |
| `sci_write` | -- | `0x2e760` | -- | `0x20244` | `0x20152` | `0x3081a` | `0x2f10e` | `0x2f210` |
| `sci_reconfigure` | -- | `0x2e5f6` | -- | `0x200da` | `0x1fffa` | `0x306c2` | `0x2efb6` | `0x2f0b8` |
| `scpi_port_open` | `0x1dd3e` | `0x2e8d0` | `0x1dbee` | `0x1dfc8` | `0x1dee6` | `0x30992` | `0x2f286` | `0x2f388` |
| `sci_release_for_timecode` | -- | `0x2e99c` | -- | -- | -- | `0x30a56` | `0x2f34a` | `0x2f44c` |
| `diag_words` | -- | `0x2c6ae` | `0x1c5b4` | `0x1ca14` | `0x1c8ac` | -- | `0x2c86c` | `0x2c42c` |
<!-- end address_tables.py -->

## Leaving it

`halt`, the console's own exit, is the same in every image (read from
the images, October 2026; tried on a Z3805A and a 58503A, below).  It
reads a hook cell, `console_halt_hook_cell`, and jumps through it, or
executes `trap #14` when the cell is zero.  The interpreter's setup
clears the cell and the console's start, `console_init`, sets it at
once through `console_set_halt_hook`, so in practice the hook runs.
The hook, `console_halt_hook`, sets the console task's priority to 26,
down from the 50 it is created at (pSOS runs the higher number first),
has the deferred-call routine, `spoo_run`, run at priority 25 a
creator the root task uses at boot, which looks its task up by name
and creates and starts it -- `scpi_task_create`, but in the Z3815A
`sci_scpi_task_create`, the SCI session's (`0x23132`) -- clears the
console's task id, `console_task_id`, and deletes the console task
(`psos_delete`).  The new SCPI task, below the console's 26, cannot
run until the console is gone.

| Image | `halt` | Hook set at |
| ----- | ------ | ----------- |
| Z3801A 3543 | `0x18f94` | `0x12fc0` |
| Z3805A 3543B | `0x1928c` | `0x12fc0` |
| 58503A 3704 | `0x193f0` | `0x13194` |
| Z3816A 4001 | `0x29468` | `0x230d0` |
| Z3815A 4010 | `0x29a2a` | `0x23192` |
| 58503B 1.01.04 | `0x294f6` | `0x2318e` |

So `halt` returns the port to SCPI without restarting the processor,
without the installer, without an EEPROM write and without the
checksums the installer route costs, and needs no address.  The
console's 4 KB dictionary, allocated with pSOS call 8 (Z3801A
`0x1aa40`) at each entry, is handed to the console task with call 10
(58503A `0x1b018`), so deleting the task frees it: words defined in
one visit are gone in the next, and `mem_rep` shows no loss (below).

Nothing bounds the dictionary: `pforth_dictionary_end` is only
written.  The built-in words fill most of it: on the 58503A, 2,812
bytes used and 1,284 free (measured 2026-11-27).  Definitions that run
past its end overwrite the next segment's header, and `halt`'s free
then takes an address error in the kernel (58503A,
`kernel_free_for_task`); the watchdog resets the unit, a warm start.
The 58503A did so on 2026-11-27, after 24 colon words holding 61 long
stores; its system log has `Exception: , vector C00C, PC = 00015226,
SR = 2000, addr = 209E4E75`, the address a definition's last `!` and
`;`.  Before defining much, read the room left: `here @` against
`pforth_dictionary_start`'s segment plus `0x1000`.  Stores typed as
plain lines compile nothing.

`halt` leaves one thing undone.  In the table's first five images and
the Z3817A the console does not close device 0 before deleting itself,
whereas the SCPI task frees its buffer and closes its stream before
handing over (Z3801A `0x28fac` to `0x28fbc`).  The Z3815A's, 58503B's
and Z3805A 1.01.03's hooks add one call between setting the priority
and handing back, `scpi_port_close` (Z3805A 1.01.03 `0x130c0`), which
passes device 0 and function code 2 to the `trap #4` device
supervisor, a close (`de_close(0)`), so those three consoles close
their device before they go.

<!-- address_tables.py console_halt_hook_cell console_init console_set_halt_hook console_halt_hook spoo_run scpi_task_create sci_scpi_task_create console_task_id psos_delete scpi_port_close -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `console_halt_hook_cell` | `0x100bde` | `0x100f6e` | `0x1009fe` | `0x10107a` | `0x1009fe` | `0x100cb6` | `0x100c4e` | `0x100c02` |
| `console_init` | `0x1317e` | `0x23178` | `0x12faa` | `0x13112` | `0x12faa` | `0x2317c` | `0x230ba` | `0x23146` |
| `console_set_halt_hook` | `0x1afaa` | `0x2b0b0` | `0x1ab4e` | `0x1b35e` | `0x1ae46` | `0x2b5e4` | `0x2b022` | `0x2acf0` |
| `console_halt_hook` | `0x13124` | `0x23112` | `0x12f50` | `0x130b2` | `0x12f50` | `0x23116` | `0x2305a` | `0x230e6` |
| `spoo_run` | `0x1fb64` | `0x2f3f6` | `0x1fc2a` | `0x20e92` | `0x20d66` | `0x314f4` | `0x2fe06` | `0x2fe32` |
| `scpi_task_create` | `0x294f8` | `0x38e1c` | `0x28e92` | `0x2a92a` | `0x29fce` | `0x3cbb6` | `0x39732` | `0x39d72` |
| `sci_scpi_task_create` | -- | -- | -- | -- | -- | `0x3cb3c` | -- | -- |
| `console_task_id` | `0x100cf0` | `0x101080` | `0x100b10` | `0x10118c` | `0x100b10` | `0x100dc8` | `0x100d60` | `0x100d14` |
| `psos_delete` | `0x17062` | `0x270f6` | `0x16d10` | `0x17366` | `0x17008` | `0x276a4` | `0x271ac` | `0x27000` |
| `scpi_port_close` | `0x1dd4c` | `0x2e8de` | `0x1dbfc` | `0x1dfd6` | `0x1def4` | `0x309a0` | `0x2f294` | `0x2f396` |
<!-- end address_tables.py -->

On 2026-10-04 the bench Z3805A (3625A01487, 3543B-A, 19200 8N1) was
taken into the console and out with `halt` twice.  Each time `halt`
answered `scpi > ` at once, and the unit was in `"PRIMARY"` with an
empty error queue; `*IDN?` and ordinary queries answered as before.
`mem_rep` in the second visit matched the first: 18,790 bytes free,
and the console's two segments, 4,114 and 2,854 bytes, at the same
addresses (`0x10af2e`, `0x10a408`).  The bench 58503A (3710A01056,
3704-C, 19200 8N1), whose hook differs, did the same that day:
`scpi > ` at once both times, `"PRIMARY"`, an empty error queue, and
16,248 bytes free in both visits with the console's segments at
`0x10a71c` and `0x109bf6`.  On both units two visits leaked nothing
`mem_rep` shows.

## Reading memory through it

The console's `c@` and `@` read the running unit's memory, so its ROM
and EEPROM can be read without opening it.  Loops are compile-only
here, so one word does it, and defining it touches only the dictionary
in RAM:

    : rd ( addr n -- ) over + swap do i @ u. 4 +loop ;

In `hex`, `<addr> <n> rd` prints the 32-bit words from `addr` for `n`
bytes.  `smartclock-cli read-memory` does the rest: it sends an empty
line and, when no console prompt comes back within three seconds,
sends `:SYSTem:LANGuage "PFORTH"` and waits for one; then it defines
`rd`, reads 1 KB per request with retries, each after draining the
line and taking a fresh prompt, writes the bytes to a file and, given
`--compare`, checks each kilobyte against an image of the same length,
failing on any difference.  Then, unless given `--stay-in-console`, it
returns the port to SCPI, after a failed read as well.  It sends
`halt` and checks that `:SYSTem:LANGuage?` answers `"PRIMARY"`
("Leaving it"); a port where an empty line brings no console prompt,
as after a restart, is already at SCPI and gets only that check,
without `halt`; `smartclock-cli flash`'s readback returns the same
way ([`../flasher.md`](../flasher.md), "Writing").  If not, it falls
back to the installer: it checks that the cell and `trap #11` of
exactly one known image are where that
image has them, sends `<cell> execute`, checks that the installer
answers `:SYSTem:LANGuage?` with `"INSTALL"`, sends `:SYSTem:LANGuage
"PRIMARY"`, and checks for `"PRIMARY"` again ("Forced installer entry
with an unusable primary").  Nothing is erased or programmed.  The
procedure:

1. Stop the unit's daemon, which holds the port:
   `sudo systemctl stop smartclockd@<port>`.
2. Read the ROM, 512 KB at address 0, and the EEPROM, 8 KB at
   `0x400000` (chip select 9, as the reset code programs it):

       smartclock-cli --device <port> read-flash \
           --out rom.bin --compare third_party/firmware/images/z3801a-3543.bin
       smartclock-cli --device <port> read-eeprom \
           --out eeprom.bin

   `read-flash` and `read-eeprom` are `read-memory` with those two
   ranges fixed.  `read-registers` enters the same way, leaves with
   `halt` alone, never the installer's `execute`, and reads named
   device registers with `c@` and `w@`, one bus cycle of
   the register's width each, refusing any whose read changes the
   device (`../hardware-investigations.md`, "Register reads through
   the console").

3. Start the daemon again.  With `--stay-in-console`, first leave the
   console with `halt` by hand; if neither way out worked, power cycle
   the unit.

On 2026-09-28 the bench Z3801A (3542A01548, 3543-A) read 4 bytes this
way and came back to SCPI on 3543-A, in PRIMARY, with an empty error
queue, without a power cycle.  On 2026-10-04, after `read-memory`
changed to leave with `halt`, `read-eeprom` on the bench Z3805A and
58503A each came back through `halt`, in PRIMARY with an empty error
queue, without the installer fallback.  The installer route restarts
the primary, and the restart writes the EEPROM: on 2026-09-28, between
two `read-eeprom` runs that returned that way, one 44-byte record was
added at `0x1140`, after the last one there.

On the bench Z3801A (3542A01548, 3543-A), on 2026-09-26, the ROM came
back in 689 seconds and is byte-identical to `z3801a-3543.bin`:
SHA-256 `29e33b6d85b7371cef16cbf68b071f8a4ca047a8ab391d3c1e8087e553199bed`
for both.  So the image is this unit's firmware, not only its
revision.  Its EEPROM took 6 seconds.  It begins with the model
`Z3801A`, the serial `3542A01548` and `AQ`; holds two records at
`0x0c0` and `0x140`, each starting with the revision `3543` -- the
two settings records `:SYSTem:PRESet` writes at `0x4000c0` in the
Z3816A image; and from `0x1c0` holds the diagnostic log, starting
with `Log cleared`.  The rest of its layout is not worked out.  The
first session is `../sessions/z3801a-3543-pforth.txt`.

The bench 58503A (3710A01056, 3704-C) works the same way at 19200 8N1.
The same day its ROM came back in 647 seconds and is
`third_party/firmware/images/58503a-3704.bin`, SHA-256
`d13b9ff1e4a0a59517aac4d066c60e22b290cf4ff6810c5c2bf01f1bc9491ca3`:
the same reset vector as 3633, its revision string `3704` at
`0x1309c`, and 345 of its 512 kilobytes different from the 3633
image.  Its EEPROM is `third_party/firmware/images/eeprom/58503a-3710A01056-eeprom.bin`.
While the console runs, only the SCPI task has ended: the loop, the
GPS task and the health monitor carry on, and the front panel with
them.

The bench Z3805A (3625A01487, 3543B-A) also works the same way, at
19200 8N1.  On 2026-09-27 its ROM came back in 654 seconds and is
`third_party/firmware/images/z3805a-3543b.bin`, SHA-256
`216daf929b293be02bfd92ed61cca8c7e70d577696f2567a12f01905f6998792`:
the same reset vector, its revision string `3543B` at `0x12eee`, where
the Z3801A image has `3543`, and 281 of its 512 kilobytes different
from `z3801a-3543.bin`.  Its console words are the Z3801A's, all of them (`pforth/models.md`).
Its EEPROM, `third_party/firmware/images/eeprom/z3805a-3625A01487-eeprom.bin`, opens with
`Z3805A`, `3625A01487` and `AS` where the Z3801A's has `AQ`; its
diagnostic log is stamped with calendar dates where the Z3801A's uses
hex.  The session is `../sessions/z3805a-3543b-pforth.txt`.

The 58503A's and the Z3801A's firmware words differ.  The 58503A's has
`force_ext_1pps` and `force_gps_1pps` where the Z3801A's has
`force_1pps`, and lacks the Z3801A's `adc_5v`, `adc_p15v`, `adc_m15v`,
`adc_oven`, `adc_doven`, `adc_ant_curr` and `adc_temp`; the rest are
the same.  The sessions are `../sessions/58503a-3704-pforth.txt` and
`../sessions/z3801a-3543-pforth.txt`.

## Which port

One.  The Z3801A manual (097-z3801-01) describes a single serial
interface, the RS-422 port on the rear I/O Port 1 connector, J3.  The
firmware drives two serial devices:

- the processor's own SCI, with the message exchanges `sciR` and `sciW`
  and the driver strings at `0xba16` and `0x2f395`;
- channel A of the 68681 DUART, with `drta_send_message` and
  `drta_get_byte` and the driver string at `0x2df43`, the GPS receiver
  link described above.

Channel B of the DUART buffers no data (`gps.md`, "The GPS receiver link"), its
transmit register (`0x200017`) is written only by the loopback
self-test, and the remaining references reset it.  So the console,
like SCPI, is on the SCI, and nothing in the firmware runs a console
on another port.  The port is RS-232, not the Z3801A's RS-422, by a
secondary source, <https://www.realhamradio.com/GPS_Z3816A_Receiver.htm>
(its table, and "the serial port in the Z3816A is already set up for
RS232"); the board is not traced (`../hardware-investigations.md`,
item 3).  The image cannot show whether channel B is wired to
a header on the board.

Device 0 is the SCI: the I/O table the kernel's is copied from
(`io_table_defaults`) gives it init `sci_init`, which creates `sciR`
and `sciW`, read `sci_read` and write `sci_write`.  That write returns
at once, writing nothing, while `0x1037fe` is set, and `0x1037fe`
follows `:SOURce:PTIMe:TCODe:CONTinuous`'s cell, `tcode_continuous`
(`0x2ef6e`, `sci_async_allowed_update`).  The continuous time code
runs from power-up, a binary frame of 17 bytes and a CR each second on the SCI (run in the
emulator), so a host sees its commands echoed, the echo not muted,
and parsed, and no answer or prompt, until it sends `:PTIMe:TCODe:CONTinuous OFF`
(`../emulator.md`, "The boards"; the emulator's `--time-code-off`
sends it as a client would).

The cell is set at power-up from the image, not the EEPROM.  No
instruction stores to `tcode_continuous` by its address; `system_init`
copies `0x95` bytes of initialized data from `sample_values_defaults`
to `sample_values` (`0x22cc8` to `0x22ce2`), whose last byte is the
cell, and
the image's byte there, `0x40172`, is `0x01`.  That copy runs before
`nv_restore` (`0x22ce4`), and the NV register cannot carry the cell
over it: the cell's descriptor
(`scpi_param_SOURce_PTIMe_TCODe_CONTinuous`, value at `+0xc`) has
flags 0, no `nv_save`, and is not in `nv_save`'s setting table
(`nv_setting_params`, 18 descriptors), whose values `nv_load_slot` is
the only power-up path to restore; the parameter record keeps only the SCI's baud, parity,
pacing and echo.  So every power-up starts the time code, whatever the
EEPROM holds, and only `:PTIMe:TCODe:CONTinuous OFF` stops it until
the next.  It agrees with a secondary source,
<https://www.realhamradio.com/GPS_Z3816A_Receiver.htm>: a Z3816A "first
used" may be in "time of day" mode, and GPSCon is to be stopped and
`PTIM:TCOD:CONT 0` sent to it.

The Z3801A's image, revision 3543, does the reverse.  It has no SCI
driver: its host port is DUART channel B, with the exchanges `drtR`
and `drtW` (`0x460c`) and the interrupt messages `DUARTB isr signaling
...` (`0x4686`), while `drta_get_byte` is still the GPS link on
channel A.  The Z3805A's own `:DIAGnostic:OS` listing names both
`sciR`/`sciW` and `drtR`/`drtW` (`../scpi/undocumented.md`), and its
image, 3543B, carries both drivers, but its host port is the Z3801A's,
DUART channel B: `scpi_port_open` opens I/O device 0, whose entry in
the I/O table (`io_table_defaults`) is `drtb_read` and `drtb_write`,
and the SCI, device 3, carries only the ES message, `sci_write`
dropping text under the flag `sci_init` sets (`0x10329c`, at
`0x1ffc8`; `../emulator.md`, "The ports").

<!-- address_tables.py drta_send_message drta_get_byte io_table_defaults sci_init sci_read sci_write tcode_continuous sci_async_allowed_update system_init sample_values_defaults sample_values nv_restore scpi_param_SOURce_PTIMe_TCODe_CONTinuous nv_save nv_setting_params nv_load_slot scpi_port_open drtb_read drtb_write -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `drta_send_message` | `0x1dfd8` | -- | `0x1de92` | `0x1e272` | `0x1e18a` | `0x2e8ac` | `0x2d62e` | `0x2d1aa` |
| `drta_get_byte` | `0x1e086` | -- | `0x1df40` | `0x1e320` | `0x1e238` | `0x2e95a` | `0x2d6dc` | `0x2d258` |
| `io_table_defaults` | `0x54420` | `0x5c042` | `0x516d8` | `0x55d48` | `0x5171a` | `0x5f1be` | `0x58670` | `0x59286` |
| `sci_init` | -- | `0x2e3a8` | -- | `0x1fe7a` | `0x1fdb6` | `0x3046e` | `0x2ed56` | `0x2ee64` |
| `sci_read` | -- | `0x2e7ae` | -- | `0x20292` | `0x20190` | `0x30868` | `0x2f15c` | `0x2f25e` |
| `sci_write` | -- | `0x2e760` | -- | `0x20244` | `0x20152` | `0x3081a` | `0x2f10e` | `0x2f210` |
| `tcode_continuous` | `0x102180` | `0x10289e` | -- | `0x102900` | -- | `0x10253c` | `0x102532` | `0x10239a` |
| `sci_async_allowed_update` | -- | `0x2e972` | -- | `0x20460` | -- | `0x30a34` | `0x2f328` | `0x2f42a` |
| `system_init` | `0x12cfa` | `0x22d92` | `0x12bb4` | `0x12d68` | `0x12bb4` | `0x22d0e` | `0x22c7c` | `0x22cf6` |
| `sample_values_defaults` | `0x307a4` | `0x406f4` | `0x2f7b0` | `0x322e4` | `0x308b6` | `0x44bea` | `0x400de` | `0x4139c` |
| `sample_values` | `0x1020e6` | `0x1027f8` | `0x101dd8` | `0x10285a` | `0x101dda` | `0x1024a2` | `0x10249e` | `0x102300` |
| `nv_restore` | `0x32796` | `0x42a8c` | `0x31630` | `0x346fc` | `0x3282c` | `0x46ef8` | `0x4207c` | `0x4360e` |
| `scpi_param_SOURce_PTIMe_TCODe_CONTinuous` | `0x33f50` | `0x444a8` | -- | `0x361ae` | -- | `0x48932` | `0x43756` | `0x44fd8` |
| `nv_save` | `0x328bc` | `0x42be4` | `0x3173e` | `0x34822` | `0x3293a` | `0x4701e` | `0x421a2` | `0x43734` |
| `nv_setting_params` | `0x32dbe` | `0x430e6` | `0x31bb6` | `0x34d24` | `0x32db2` | `0x47524` | `0x426a4` | `0x43c36` |
| `nv_load_slot` | `0x32bc0` | `0x42ee8` | `0x319c6` | `0x34b26` | `0x32bc2` | `0x47322` | `0x424a6` | `0x43a38` |
| `scpi_port_open` | `0x1dd3e` | `0x2e8d0` | `0x1dbee` | `0x1dfc8` | `0x1dee6` | `0x30992` | `0x2f286` | `0x2f388` |
| `drtb_read` | `0x1dc2e` | -- | `0x1dade` | `0x1de90` | `0x1ddd6` | `0x2e4a2` | -- | -- |
| `drtb_write` | `0x1dbf0` | -- | `0x1daa0` | `0x1de42` | `0x1dd98` | `0x2e46c` | -- | -- |
<!-- end address_tables.py -->

## The Z3801A image

Everything above was read from the Z3816A's image, revision 4001.  The
Z3801A's, revision 3543, was checked against it; what follows was
confirmed in its bytes.

**The same.**  CPU32: the reset vector points at `0x550`, which sets
the status register and the vector base with `movec`; the code before
it, `0x400` to `0x54f`, writes channel B's transmit register beside the
string `DUART`, a loopback test.  Every section's landmarks are present
at their own addresses: `pll_normal`'s and `startup_pll`'s failure
messages (`0x44e94`, `0x44e2e`), the fine stage's (`0x45e4a`), the
loop report (`0x44e6d`), `PFORTH`/`INSTALL`/`PRIMARY` (`0x2f711`), the
pForth banner (`0x18ad0`), `loop_time` (`0x1d172`), `max loop time`
(`0x1c0b8`), `SAWT ERR` (`0x4d57a`), and the loop's constants 29.75,
6.25 × 10⁻¹⁰ and 5.787 × 10⁻¹⁴.  The counter's port routine,
`fpga_read`, matches the Z3816A's instruction for instruction, as does
the routine that joins two of its four-bit registers into a byte,
`fpga_read_byte`.  The interval query's handler (`0x2efb8`) copies a
float in seconds from `interval_mean` with the same `0xfff6` tag, and
`pll_normal` stores the float mean there.  The unpacker takes the same opcodes.

**Different.**

- *GPS messages.*  No `@@En` anywhere: of the two Time RAIM messages it
  handles only the six-channel `@@Bn`.  The message table's entries are
  56 bytes apart, where the Z3816A's are 60; `@@Bn`'s, at `0x5074c`,
  gives length 59, decoder `oncore_traim_message` and destination
  `0x100f63`, and its unpacker program, `oncore_raim_field_codes`, is

      02 00 03 00 85 03 04 00 0a 00 fa 01 00 04 81 80

  The Time RAIM page reads the sawtooth as `move.b (0x1a,A3)` at
  `0x486ec` with A3 = `0x100f62`: record offset 26, as in the other
  image.
- *Chip selects.*  Its reset code, at `0x550`, programs the SIM the
  same way except for the map: CSBARBT and CSBAR6 `0x0005`, 256 KB
  at 0, and CSBAR1 and CSBAR7 `0x0405`, 256 KB at `0x40000` -- the
  image's two halves; CSBAR0, 2, 3 `0x1003`, the 64 KB of RAM; CSBAR5
  `0x3003`, 64 KB at `0x300000`; CSBAR8 `0x2000`, the DUART; CSBAR9
  `0x4001`, 8 KB at `0x400000`; CSBAR4 `0x5000` and CSBAR10 `0xfff8`,
  2 KB each.  SYNCR is `0xcf00`, the same 16.777 MHz.  Nothing in it
  reads `0x302000`.
- *Serial ports.*  The host port is DUART channel B, with the exchanges
  `drtR` and `drtW` and `DUARTB isr` messages; the SCI is off -- the
  one reference to its registers, at `0x120da`, clears SCCR1.
- *The language command.*  Its handler (`0x2f57a`) compares the port
  the command came from with the descriptor `scpi_console_port`
  returns, `0x28cdc`, before it looks at `PFORTH`: a real check, where
  the Z3816A's always passes.  `0x28cdc` is the parser's one descriptor --
  two function pointers and the prompts `E%+04d> ` and `scpi > ` -- and
  its reader `console_port_read` fills the buffer `scpi_input_line`
  from stream 0 (`console_read`, `psos_io_read`).  The image has no
  second descriptor: nothing references the other copy of those prompts, at
  `0x7ee6`.
- *The loop.*  The term the Z3816A takes from `adc_average(6)` comes
  from `adc_average(3)` (`0x4496e`).  A field the Z3816A initializes
  to 10⁻⁷ is 10⁻⁸ here (`0x44a3a`).  With no valid reading in ten
  seconds, `pll_normal` sets the mean to 0 and still runs the update
  (`0x44bb4` falls through to `0x44bd2`), where the Z3816A skips it.
  Its G is the fixed +6.25 × 10⁻¹³ (`loop.md`, "In every image"), and `pll_debug`
  (`0x1b4d8`) stores to `pll_debug_enabled`.

The line is `sci_scpi_input_line` in the 58503B, Z3816A and Z3817A;
the Z3815A's `sci_scpi_input_line` is its SCI session's.

<!-- address_tables.py pll_normal startup_pll fpga_read fpga_read_byte interval_mean oncore_traim_message oncore_raim_field_codes scpi_console_port console_port_read scpi_input_line sci_scpi_input_line console_read psos_io_read adc_average pll_debug_enabled boot_reset -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `pll_normal` | `0x4495a` | `0x498ee` | `0x44928` | `0x4520c` | `0x448fc` | `0x4ddea` | `0x4824a` | `0x49b1e` |
| `startup_pll` | `0x4429e` | `0x4915a` | `0x442ca` | `0x44a78` | `0x4429e` | `0x4d652` | `0x47bac` | `0x493da` |
| `fpga_read` | `0x40798` | `0x4470c` | `0x4076a` | `0x4079a` | `0x4076a` | `0x4929e` | `0x440a6` | `0x451dc` |
| `fpga_read_byte` | `0x40c34` | `0x44ba8` | `0x40ba6` | `0x40bec` | `0x40ba6` | `0x49706` | `0x444e2` | `0x4569c` |
| `interval_mean` | `0x10285e` | `0x1032b0` | `0x102530` | `0x103312` | `0x102538` | `0x102c5c` | `0x102c0c` | `0x102a88` |
| `oncore_traim_message` | `0x50924` | `0x57f5e` | `0x4f81a` | -- | `0x4f85c` | -- | `0x55bb0` | `0x56c04` |
| `oncore_raim_field_codes` | `0x525ef` | `0x5a1d3` | `0x50fa4` | -- | `0x50fe6` | -- | `0x57e25` | `0x58a6f` |
| `scpi_console_port` | `0x28db4` | `0x386c4` | `0x28a46` | `0x2a1e2` | `0x29b82` | `0x3c034` | `0x38ffe` | `0x3963e` |
| `console_port_read` | `0x28ea8` | `0x387b8` | `0x28a92` | `0x2a2d6` | `0x29bce` | `0x3c128` | `0x390f2` | `0x39732` |
| `scpi_input_line` | `0x102e62` | -- | `0x102b20` | `0x10396a` | `0x102b4e` | `0x10337a` | -- | -- |
| `sci_scpi_input_line` | -- | `0x103906` | -- | -- | -- | `0x1035a6` | `0x103212` | `0x1030ba` |
| `console_read` | `0x1dd14` | `0x2e8a6` | `0x1dbc4` | `0x1df9e` | `0x1debc` | `0x30968` | `0x2f25c` | `0x2f35e` |
| `psos_io_read` | `0x17470` | `0x27504` | `0x1711e` | `0x17774` | `0x17416` | `0x27ab2` | `0x275ba` | `0x2740e` |
| `adc_average` | `0x222a6` | `0x31a40` | `0x22fd2` | `0x23528` | `0x2410e` | `0x33b8c` | `0x324b0` | `0x32436` |
| `pll_debug_enabled` | `0x102865` | `0x1032b7` | `0x102539` | `0x103319` | `0x102541` | `0x102c63` | `0x102c13` | `0x102a8f` |
| `boot_reset` | `0x550` | -- | `0x550` | -- | `0x550` | -- | `0x400` | -- |
<!-- end address_tables.py -->

## Resetting the GPS engine from the console

The Oncore's `@@Cf` sets the engine to its defaults and clears its
almanac, which makes a unit whose engine has held an almanac for years
search the sky afresh.  In 3543 only the console word `master_reset`
sends it; nothing reachable from SCPI does, nor does a power cycle or
`:SYSTem:PRESet`.

- *The send path.*  The Oncore descriptor table is `oncore_messages`,
  56 bytes an entry; `Cf` is entry 45 (`0x50864`), sent bare.  The one
  builder, `gps_request_build`, is called only by the GPS task
  `gpsm_task`, which takes request codes from the queue
  `gpsx_exchange`: 0 to 0x30 one command, 0x47 to 0x59 a script of
  commands (selector `gps_script_lookup`).  The one script holding `Cf`
  is `gps_script_47`, run for code 0x47 only.
- *`master_reset`* (code `0x1b26c`) stores 25 in the mailbox
  `0x102562`; the loop task's dispatcher `FUN_00047074` turns that into
  code 0x47.  The GPS task first clears its own state (`0x4beb4`,
  `0x100c68` to `0x1011c1`, the same routine a cold start runs), then
  sends `Ci`, `Cf`, `Cj`, and a fixed set of HP defaults: among them
  `At` 0, position hold off, and `Ad`/`Ae`/`Af`/`As` with a position
  held as constants in ROM.  It writes nothing to the EEPROM, does not
  restart the processor, and does not send the unit's stored mask
  angle, cable delay or position.  Those reach the engine from the
  start-up sequence (`0x46802`), which a cold start and `pll_restart`
  run.
- *The others.*  `init_gps` (`0x1b28a`, code 0x48, script `0x50cf0`)
  re-sends the fixed option set, with no `Cf`.  `clear_nv` (`0x1bba6`)
  writes 0xFF over the first byte of both settings records, as
  `:SYSTem:PRESet` does.  `wr_eeprom` is a raw one-byte write;
  `disable_gps_cmds` sets one flag.  `gps_change` posts whatever code
  it is given, so could send `Cf` or run the whole `master_reset`
  script; which of its arguments is the code was not traced.
- *3543B* has the same logic at shifted addresses: table `0x4fece`,
  `Cf` at `0x508a6`, mailbox `0x10256c`, `master_reset` at `0x1b564`,
  and byte-identical scripts.

On 2026-09-27 `master_reset` was run on the bench Z3801A and Z3805A:
both engines then reported Bad Almanac, no satellite visible, and the
ROM's position, and started a blind search.  The Z3801A's 2016 almanac
was gone.  Not established: whether the engine accepts `Ci` 0, which
the VP Oncore reference does not list, and whether anything re-sends
the unit's settings before the next start-up sequence.

<!-- address_tables.py oncore_messages gps_request_build gpsm_task gpsx_exchange gps_script_lookup gps_script_47 -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `oncore_messages` | `0x51178` | `0x58ae0` | `0x4fe8c` | -- | `0x4fece` | -- | `0x56732` | `0x575d8` |
| `gps_request_build` | `0x50bc8` | `0x584c0` | `0x4f8f0` | `0x54368` | `0x4f932` | `0x5d92e` | `0x56112` | `0x5702a` |
| `gpsm_task` | `0x4c9c0` | `0x52f30` | `0x4bf08` | `0x4de70` | `0x4bf4a` | `0x57e3c` | `0x50bf2` | `0x52af8` |
| `gpsx_exchange` | `0x1039d0` | `0x10448a` | `0x103678` | `0x1047ea` | `0x1037fc` | `0x10437a` | `0x103d62` | `0x103ec6` |
| `gps_script_lookup` | `0x4c80e` | `0x52d5e` | `0x4bdc2` | `0x4db3c` | `0x4be04` | `0x57b2a` | `0x50a20` | `0x52918` |
| `gps_script_47` | -- | -- | `0x50c88` | -- | `0x50cca` | -- | -- | -- |
<!-- end address_tables.py -->

## Reading the GPS engine from the console

Read from 3543, and from 3543B at shifted addresses; none of it has
been run on a unit.  A word's arguments go to C in the order typed.

- `1 abr_stat` prints a `gs:` line on every `@@Ba`, once a second,
  with each channel's PRN, mode, signal strength and status
  (`gps_debug_status`); `0 abr_stat` stops it.
- `print_ext_msg` (`0x1b23e`, code 0x12) prints the `@@Bk` record,
  including `RECEIVER CLOCK BIAS` and `RECEIVER OSC OFFSET`, raw, in
  the VP reference's 0.1 m and 0.1 m/s (`0x48480`).  The start-up
  scripts ask for `Bk` once; `0 ext_msg_rate` (code 0x11) asks again.
  `print_bc` (`0x1b234`, code 0x10) prints the xDOP best-combinations
  page instead (`structures.md`, "Others").
- The engine's `@@Ca` self-test result is kept at `0x100c36` (3543B:
  `0x100c38`), with the bits the VP reference gives: channels 1 to 6
  correlation, 1 kHz presence, ROM, RAM, EEPROM, DCXO SPI, RTC.  DCXO
  SPI is the engine reading back a value written to the DCXO that tunes
  its reference
  ([oncore-vp's `docs/memory-map.md`](https://github.com/charlieh0tel/oncore-vp/blob/main/docs/memory-map.md),
  "QSPI devices"; `SELFTEST_GPS_DCXO`).  It is
  run at power-up and by `*TST?` and `:DIAGnostic:TEST?`, both of which
  return the loop to power-up; `hex 100c36 w@ u.` reads the last result
  without running it.
- `code p1 p2 p3 p4 gps_change` sends entry `code` of the Oncore table
  (`oncore_messages`): `41 0 0 0 0 gps_change` sends `@@Ca`, which
  leaves the engine idle until `46 1 0 0 0 gps_change` (`@@Cg 1`).
- `decimal 2 11 2027 gps_date` (month, day, year, in the current
  base) posts `:GPS:INITial:DATE`'s request, `@@Ac` (the Z3815A's and
  Z3805A 1.01.03's date script), with no check on the year, where
  `:GPS:INITial:DATE` clamps it to its limits with -222: 1994 to 2007
  on the Z3801A, Z3805A 3543B and Z3816A, 1995 to 2040 on the Z3815A
  and Z3805A 1.01.03, 1995 to 2095 on the others.  `hour minute second
  gps_time` sends the time of day so.  Read in every image; not tried
  on a unit.
- `decimal 88 2 11 2027 0 gps_change` sends the same date through
  `GPS_SCRIPT_DATE_SET`, which idles an Oncore around it (`@@Cg 0`,
  `@@Ac`, `@@Cg 1`), where `gps_date` sends it to a running engine.
  The code is the image's: 88 is the Z3801A's and Z3805A 3543B's, 100
  the 58503A 3704's, 109 the 58503B's and Z3816A's, 126 the Z3815A's,
  137 the Z3805A 1.01.03's.  The Z3809A prototype's, 80, set its 2007
  date to 2026.  A VP keeps the year in its own EEPROM
  ([oncore-vp's `docs/memory-map.md`](https://github.com/charlieh0tel/oncore-vp/blob/main/docs/memory-map.md),
  the year hint).  The Z3817A refuses both words' requests (`gps.md`,
  "Every path to a setting").

<!-- address_tables.py gps_debug_status oncore_messages -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `gps_debug_status` | `0x49636` | `0x4f456` | `0x491ce` | `0x4a472` | `0x49210` | `0x54654` | `0x4d130` | `0x4f5a0` |
| `oncore_messages` | `0x51178` | `0x58ae0` | `0x4fe8c` | -- | `0x4fece` | -- | `0x56732` | `0x575d8` |
<!-- end address_tables.py -->

## `:DIAGnostic:TEMPerature?`

Undocumented, and the same code in both images.  The query handler
(`FUN_0002aae2` in the Z3801A image, `FUN_0002b6a0` in the 58503A's)
calls a routine (`read_adc_temp`; the 58503A's `0x1f1f0`) that reads
ADC channel 0 through the converter routine (`adc_read`; `0x1f1a8`:
command word
`channel << 11 | 0xc000`, result shifted right by two), keeps the low
byte, converts it to a float and multiplies by 0.273
(`0x3e8bc6a8`), with no offset.  So the answer is 0.273 °C per count
from a 0 V zero, at most 69.6.  In the Z3801A image nothing else reads
channel 0: the other eleven calls to the converter pass channels 1 to
6, or one from a register.  Both images carry the same
`Temperature: %f` and `Temperature: %.2f` strings.  Which channel is
the temperature in each image is in `health-monitor.md`.

The bench 58503A reads 34 to 38 °C, about 130 counts.  The bench
Z3801A (3543-A) and the Z3805A read 0 or 1 count on every poll logged
-- 1,422 and 36,867 of them -- so on those boards channel 0 is at or
near 0 V.  Whether a sensor is absent there or wired elsewhere is on
the board, not in the image.  The Z3801 dialect does not poll it.

<!-- address_tables.py read_adc_temp adc_read -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `read_adc_temp` | -- | -- | `0x1f010` | -- | `0x1f308` | -- | -- | -- |
| `adc_read` | `0x1f0ec` | `0x2d9e4` | `0x1efc8` | `0x1f4ea` | `0x1f2c0` | `0x2f9c6` | `0x2e3b0` | `0x2e614` |
<!-- end address_tables.py -->

## The 58503A image

`third_party/firmware/images/58503a-3633.bin` is a 58503A's program flash, revision
3633 (the string before the second copyright notice, at `0x12fea`),
Hewlett-Packard 1993, assembled from four AM29F010 dumps as
`third_party/NOTICE` describes.  It enters at `0x550` like the Z3801A's
image and is 42 % byte-identical to it, the block `0x70000` to
`0x7ffff` all but its boot sum's four bytes at `0x7fffc`.  The bench receiver reports 3704-C, a later
revision, so what follows is read from 3633 and stated of it.  Its
SCPI tree has the same node layout, so the paths resolve the same
way; `scpi/58503a-3633.txt` lists them and `scpi/58503a.md` checks
them against the command table.

- *The loop.*  `pll_normal` is `FUN_0004491e` (message `pll_normal -
  Error with measurement` at `0x44ecc`), `startup_pll` reports from
  `0x44e66`.  The constants are the Z3816A's: 29.75 at `0x44a00`,
  2700 at `0x44750` and `0x447b6`, 150 s at `0x441cc` and `0x474c8`,
  G = +6.25 × 10⁻¹³ at `0x476bc` -- the Z3801A's value and sign;
  the bench 58503A (3704-C) measures +3.94 × 10⁻¹³, 0.63 of it
  (`efc.md`) -- and the clamp 6.25 × 10⁻¹⁰ at `0x475cc`.  The update
  has the c·s term: at `0x4480a` to `0x4481e`, `0x44a18` and `0x44d26`
  it multiplies the float at `0x102014` by D5, the value
  `FUN_00023120(3)` returned at `0x44964`, and adds it to the EFC.
- *`:DIAGnostic:ROSCillator:TCOefficient`.*  Its node (`0x5fe98`)
  names the query handler `FUN_0002b534` and the setter
  `FUN_0002b4fa`, both on the record at `0x337d4`: the cell
  `0x102014` -- the loop's c above -- limits −200 and 200 (`0x337c4`,
  `0x337c8`), getter `FUN_00012bac`, setter `FUN_000308f4`.  So on
  this revision the coefficient is the loop's constant on the
  oscillator current, as on the Z3816A.
- *The oscillator current.*  `FUN_00023120(n)` is a switch over eight
  channel records at `0x101e78` + 0x30·n, value at +0x28, live flag at
  +0x2c, a ROM default when the flag is clear; channel 3's default is
  250.0, the Z3816A's oscillator-current default, and the health pass
  `FUN_00022dec` writes it through `FUN_00022d30`: the same
  exponential average, s ← 0.1·fresh + 0.9·s, which sets the live
  flag on its first call.  The report strings name the channels
  Temperature, 5V, +15V, −15V, Oven, Double oven and Antenna current
  (`0x1c26c` on), and one format says `Oven current`.
- *The queries.*  `:DIAGnostic:ROSCillator:CURRent?` (`FUN_0002b47e`)
  returns `FUN_0001f36e`: a fresh ADC read, shifted right by two,
  converted and scaled -- not the loop's average.
  `:EFControl:ABSolute?` (`FUN_0002b4dc`) returns the float at
  `0x1024a0`, which `FUN_0001b7b0` sets to sixteen times the DAC word
  as it is written, so it is u after conversion, c·s included.
  `:DIAGnostic:PTIMe:TINTerval?` (`0x2b344`) is the one-second
  reading and `:SYNChronization:TINTerval?` and `:PTIMe:TINTerval?`
  (both `0x2fbf6`) the mean, as the bench 58503A showed.
- *The EFC scale.*  `:EFControl:RELative?` (`FUN_0002b48e`) returns
  (ABS − 2¹⁹) / 2¹⁹ × 100, which is the command table's
  "value / 2²⁰ × 200 − 100".  The EFC writer `FUN_0002334e` clamps u
  to 0 and 1 048 560 (2²⁰ − 16) and posts events 0x48 and 0x49 at the
  rails, and `FUN_0001b7b0` records 16 × the word it sends, so the DAC
  is written as a 16-bit word and ABS is that word times sixteen.
  (The bench 3704's ABS readings are not multiples of sixteen; 3704
  writes its cell from the same places, so why is not worked out.)
- *The channels.*  The reader's eight cases carry these defaults:
  0 → 25.0, 1 → 4.0, 2 → 15.0, 3 → 250.0, 4 → 5.0, 5 → 4.0, 6 → −15.0,
  7 → 50.0.  With the report strings, 0 is the temperature, 2, 4 and 6
  the +15 V, 5 V and −15 V rails, 3 the oscillator current and 7 the
  antenna current; 1 and 5, at 4.0, are the two oven readings, whose
  tolerance messages call one `Primary oven voltage` (`0x23cb6`) --
  channel 5, which their test reads.
- *The console.*  The diagnostic word table (`pforth/models.md`
  counts it) has, among its words, `cal` where the Z3816A has `xcal`
  -- the same routine, printing
  `curr= %d efc= %.1f, sec remaining= %d` and `tempco = %f` and
  storing nothing (`0x1bf0c`) -- `doven`, `dmes_curv`, `pll_debug`,
  `pr_pll`, `pll_restart`, `phase_off`, `eman` and `master_reset`; the
  interpreter's banner `pForth $Revision` is at `0x18dbe`.  It has
  `:SYSTem:PON` (keyword `0x561df`, handler `0x3038e`, action
  `0x45da2`, which zeroes `0x100000` to `0x100bc7` and executes `trap
  #12`), as 3704 does (handler `0x3061a`, action `0x45e94`); only the
  Z3801A 3543 and Z3805A 3543B images lack it.

Revision 3704, read from the bench receiver itself
(`third_party/firmware/images/58503a-3704.bin`), has the same term in the same three
places.  In its `pll_normal` (message at `0x44f22`), at `0x44848`,
`0x44a54` and `0x44d7c`, it multiplies the float
`scpi_value_DIAGnostic_ROSCillator_TCOefficient` -- the cell its
`TCOefficient` record also names -- by the oven current held in D6,
and the sum goes to the EFC writer `efc_clamp`, which clamps it as
3633's `FUN_0002334e` does.  The
current comes from channel 6, not 3: 3704's reader, `adc_average`,
gives channel 6, `Primary oven current`, with the default 250 that
3633 gives its channel 3 (3704's channels: `health-monitor.md`).  Its
`EFControl:ABSolute?` handler, `FUN_0002b58a`, returns the cell at
`0x1024aa`, written from the same places 3633 writes its `0x1024a0`.
Channel 6 is filtered, s ← 0.1·fresh + 0.9·s (`monitor_filter_add`;
`health-monitor.md`, "The channel step"), so once the monitor has
reached channel 6 the loop uses the averaged measurement, not the
default.
`:DIAGnostic:ROSCillator:CURRent?` (`FUN_0002b526`) returns a fresh
conversion of the same channel 6 (`hmon_channel_read(6)`).

The bench receiver applies the term.  Read from it with
`smartclock-cli read-memory` on 2026-10-10, locked, the coefficient,
`scpi_value_DIAGnostic_ROSCillator_TCOefficient`, was −33.65, channel
6's live flag at `0x101fc4` set, and its average at `0x101fc0`
110.36, then 110.44 twenty seconds later.
Setting `:DIAGnostic:ROSCillator:TCOefficient` to 0 then moved
`EFControl:ABSolute?` by +3726 at the next update, against 3728
predicted, and restoring −33.65 moved it back (`../records/efc-regression.md`, "The
regression").  In the code, of the three sites, `0x44848` is in
`startup_pll` and `0x44a54` in `pll_normal`'s entry, which sets B to u
less c·s once when the stage starts; the steady update is `0x44d7c`,
once every 10 calls of `pll_normal` (`0x10237c`) and only after a
window with a measurement (`0x10237d`).  It reads s afresh on every
call (`0x449a0`), writes u with c·s in it through `efc_clamp` and
to `0x1024aa`, and nothing else writes B (`0x44a6c`, `0x4431c`) or I
(`0x44a4e`, `0x44d48`).  Updates landed 8 to 12 s apart on the bench.

<!-- address_tables.py pll_normal scpi_value_DIAGnostic_ROSCillator_TCOefficient efc_clamp adc_average monitor_filter_add hmon_channel_read startup_pll -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `pll_normal` | `0x4495a` | `0x498ee` | `0x44928` | `0x4520c` | `0x448fc` | `0x4ddea` | `0x4824a` | `0x49b1e` |
| `scpi_value_DIAGnostic_ROSCillator_TCOefficient` | `0x102014` | `0x10270a` | `0x101d0a` | `0x10276c` | `0x101d0c` | `0x1023b8` | `0x1023cc` | `0x102212` |
| `efc_clamp` | `0x23592` | `0x32d34` | `0x23132` | `0x24820` | `0x2426e` | `0x363f6` | `0x33798` | `0x338b8` |
| `adc_average` | `0x222a6` | `0x31a40` | `0x22fd2` | `0x23528` | `0x2410e` | `0x33b8c` | `0x324b0` | `0x32436` |
| `monitor_filter_add` | `0x21dba` | `0x31680` | `0x22b88` | `0x2313c` | `0x23cc4` | `0x336a0` | `0x31fc4` | `0x32076` |
| `hmon_channel_read` | `0x21ca2` | `0x31544` | -- | `0x22ffa` | -- | `0x33588` | `0x31eac` | `0x31f4e` |
| `startup_pll` | `0x4429e` | `0x4915a` | `0x442ca` | `0x44a78` | `0x4429e` | `0x4d652` | `0x47bac` | `0x493da` |
<!-- end address_tables.py -->

## In every image

Every image carries `pForth $Revision: 1.2 $`, the `PFORTH` value of
`:SYSTem:LANGuage` and the kernel word list with `halt`, whose code is
the same five instructions in each (the table in "Leaving it").
Every image has the same 154 kernel words; the diagnostic words
differ, and every image's are side by side in `pforth/models.md`, from
`smartclock-cli dump-pforth`, which counts them by image.  Against the
Z3816A's, the Z3801A, Z3805A and 3633 add the `adc_` words
(temperature, ovens, supplies, antenna current) and lack `clr_satview` and `pr_satview`; 3704 drops the `adc_` words
again; the Z3815A adds `efc_comp`, `efc_comp_debug`, `puck`, `set_mux`
and its `s3_` and `n3_` words and lacks `cal`; the 58503B lacks `cal`
and `phase_off`.

So the 58503B has no `phase_off`, the one writer of the loop's phase
setpoint x₀ (`loop.md`, "The loop"), and 3704 drops the `adc_` words
3633 has.

The 58503B's own console session is
`third_party/firmware/images/58503b-L85376-console.log`, from another owner's
unit, L85376 at 1.01.04-D: it entered with `:SYST:LANG "PFORTH"`, which
answered with the banner; the prompt reads `p4th D >` and, after `hex`,
`p4th X >`, giving the number base; it read the flash with three words
of its own, as "Reading memory through it" does; and it left with
`watch`, after which the port answered `scpi >` and `:SYST:LANG?` gave
`"PRIMARY"`.  `watch` is a kernel word in every image (`0x2a0fa` in the
58503B's) that begins by saving every register to a block,
`forth_watch_before`; what it does after that, and whether the unit
restarted on the way back to SCPI, was not traced.  In the Z3805A
3543B's (`forth_watch`, `0x19e90`) the block holds D0 to D7 then A0 to
A7; it calls the word on the data stack, saves the registers again in
`forth_watch_after`, replaces the word with a mask of a bit for each
register that changed, and loads D0 to A5 back from
`forth_watch_before`.

<!-- address_tables.py forth_watch forth_watch_before forth_watch_after -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `forth_watch` | `0x19ff4` | `0x2a0fa` | `0x19b98` | `0x1a3a8` | `0x19e90` | `0x2a62e` | `0x2a06c` | `0x29d3a` |
| `forth_watch_before` | `0x100d08` | `0x101098` | `0x100b28` | `0x1011a4` | `0x100b28` | `0x100de0` | `0x100d78` | `0x100d2c` |
| `forth_watch_after` | `0x100d48` | `0x1010d8` | `0x100b68` | `0x1011e4` | `0x100b68` | `0x100e20` | `0x100db8` | `0x100d6c` |
<!-- end address_tables.py -->

