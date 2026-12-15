# The floating-point library

Every image does its arithmetic in a software floating-point library;
the decompiler shows it only as calls with the operands hidden.  The
routines were identified in the Z3816A by running each in an emulator
on known inputs, and found in the other images by their bytes: each
image's routine matches the Z3816A's over its first 24 bytes with
absolute addresses and branch displacements masked, at the same offset from the library's divide.  The Z3805A
1.01.03's and the Z3817A's were carried later from the 58503B's and the
Z3815A's by `image_diff.py`'s matches, identical or relocated (their
`names.tsv` notes).  A few routines
also have a copy in the boot code (the Z3816A's multiply at
`0x108f6`); the table gives the primary's, from each image's
`names.tsv` (`make check-address-tables`).

Operands go in D0 and D1 and the result comes back in D0.  A double is
D0:D1 or A0:A1, high long first; a double routine returns D0:D1 and
leaves a copy in A0:A1, which the next call may take as its other
operand.  The routines that take their operands the other way round
exchange them and run their neighbor: the float subtract and divide
fall into the next routine, the double divide jumps to it.

<!-- address_tables.py float_subtract float_subtract_reversed float_add float_multiply float_divide float_divide_reversed float_absolute_on_stack float_compare unsigned_to_float integer_to_float float_to_integer float_to_unsigned float_to_double unsigned_to_double double_to_float float_divide_in_place float_add_in_place float_subtract_in_place double_add double_multiply double_divide_reversed double_divide pow double_compare log sqrt -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 | Operation |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- | --------- |
| `float_subtract` | `0x6129a` | `0x68398` | `0x5d030` | `0x6210c` | `0x5d096` | `0x6cd98` | `0x64b6a` | `0x6522e` | D0 − D1 |
| `float_subtract_reversed` | `0x61298` | `0x68396` | `0x5d02e` | `0x6210a` | `0x5d094` | `0x6cd96` | `0x64b68` | `0x6522c` | D1 − D0 |
| `float_add` | `0x612be` | `0x683bc` | `0x5d054` | `0x62130` | `0x5d0ba` | `0x6cdbc` | `0x64b8e` | `0x65252` | D0 + D1 |
| `float_multiply` | `0x62524` | `0x69622` | `0x5e2ba` | `0x63396` | `0x5e320` | `0x6e022` | `0x65df4` | `0x664b8` | D0 × D1 |
| `float_divide` | `0x619ea` | `0x68ae8` | `0x5d780` | `0x6285c` | `0x5d7e6` | `0x6d4e8` | `0x652ba` | `0x6597e` | D0 ÷ D1 |
| `float_divide_reversed` | `0x619e8` | `0x68ae6` | `0x5d77e` | `0x6285a` | `0x5d7e4` | `0x6d4e6` | `0x652b8` | `0x6597c` | D1 ÷ D0 |
| `float_absolute_on_stack` | `0x135fa` | `0x235f4` | `0x133e2` | `0x1354a` | `0x133e2` | `0x235ee` | `0x234f2` | `0x23586` | absolute value of the float on the stack |
| `float_compare` | `0x61860` | `0x6895e` | `0x5d5f6` | `0x626d2` | `0x5d65c` | `0x6d35e` | `0x65130` | `0x657f4` | compare D0 with D1 |
| `unsigned_to_float` | `0x62412` | `0x69510` | `0x5e1a8` | `0x63284` | `0x5e20e` | `0x6df10` | `0x65ce2` | `0x663a6` | unsigned integer to float |
| `integer_to_float` | `0x6236c` | `0x6946a` | `0x5e102` | `0x631de` | `0x5e168` | `0x6de6a` | `0x65c3c` | `0x66300` | signed integer to float |
| `float_to_integer` | `0x621c0` | `0x692be` | `0x5df56` | `0x63032` | `0x5dfbc` | `0x6dcbe` | `0x65a90` | `0x66154` | float to signed integer |
| `float_to_unsigned` | `0x62252` | `0x69350` | `0x5dfe8` | `0x630c4` | `0x5e04e` | `0x6dd50` | `0x65b22` | `0x661e6` | float to unsigned integer |
| `float_to_double` | `0x62128` | `0x69226` | `0x5debe` | `0x62f9a` | `0x5df24` | `0x6dc26` | `0x659f8` | `0x660bc` | float to double, in D0:D1 |
| `unsigned_to_double` | `0x6230c` | `0x6940a` | `0x5e0a2` | `0x6317e` | `0x5e108` | `0x6de0a` | `0x65bdc` | `0x662a0` | unsigned integer to double |
| `double_to_float` | `0x61ed6` | `0x68fd4` | `0x5dc6c` | `0x62d48` | `0x5dcd2` | `0x6d9d4` | `0x657a6` | `0x65e6a` | double to float |
| `float_divide_in_place` | `0x619de` | `0x68adc` | `0x5d774` | `0x62850` | `0x5d7da` | `0x6d4dc` | `0x652ae` | `0x65972` | divide the float at A0 by D1, in place |
| `float_add_in_place` | `0x6128e` | `0x6838c` | `0x5d024` | `0x62100` | `0x5d08a` | `0x6cd8c` | `0x64b5e` | `0x65222` | add D1 to the float at A0, in place |
| `float_subtract_in_place` | `0x61284` | `0x68382` | `0x5d01a` | `0x620f6` | `0x5d080` | `0x6cd82` | `0x64b54` | `0x65218` | subtract D1 from the float at A0, in place |
| `double_add` | `0x61556` | `0x68654` | `0x5d2ec` | `0x623c8` | `0x5d352` | `0x6d054` | `0x64e26` | `0x654ea` | double D0:D1 + double A0:A1 |
| `double_multiply` | `0x62804` | `0x69902` | `0x5e59a` | `0x63676` | `0x5e600` | `0x6e302` | `0x660d4` | `0x66798` | double D0:D1 × double A0:A1 |
| `double_divide_reversed` | `0x61c6e` | `0x68d6c` | `0x5da04` | `0x62ae0` | `0x5da6a` | `0x6d76c` | `0x6553e` | `0x65c02` | double A0:A1 ÷ double D0:D1 |
| `double_divide` | `0x61c5c` | `0x68d5a` | `0x5d9f2` | `0x62ace` | `0x5da58` | `0x6d75a` | `0x6552c` | `0x65bf0` | double D0:D1 ÷ double A0:A1 |
| `pow` | `0x65190` | `0x6c5b6` | `0x60ef8` | `0x6667c` | `0x60f5e` | `0x71308` | `0x68a32` | `0x6941e` | pow(x, y), doubles on the stack, x the lower |
| `double_compare` | `0x618ca` | `0x689c8` | `0x5d660` | `0x6273c` | `0x5d6c6` | `0x6d3c8` | `0x6519a` | `0x6585e` | compare doubles: negative when A0:A1 < D0:D1 |
| `log` | `0x64c42` | `0x6c068` | `0x609aa` | `0x6612e` | `0x60a10` | `0x70dba` | `0x684e4` | `0x68ed0` | natural log of the double on the stack |
| `sqrt` | `0x65b4e` | `0x6cf74` | `0x618b6` | `0x6703a` | `0x6191c` | `0x71cc6` | `0x693f0` | `0x69ddc` | square root of the double on the stack |
<!-- end address_tables.py -->

Which of a pair of conversions is signed was read from the Z3805A
3543B's routines and confirmed by running them (`libc.md`): the signed
one negates a negative operand first.  The other images' routines are
the same code, by the match above.  The signed integer to double, and
the double to integer pair, are in `libc.md`.  The pow, natural log
and square root rows are the C library's `pow`, `log` and `sqrt`.

Inside the library, read in the Z3805A 3543B only: `float_normalize`
and `double_normalize` (`0x5e83c`, `0x5e882`) shift an unpacked
mantissa on the caller's stack until its top bit is set, adjusting the
exponent beside it, for the subnormal operands of the multiplies,
divides and float to double; the double divides call
`double_divide_first_word` (`0x5dc0a`) once and
`double_divide_next_word` (`0x5dbfe`) three times, each giving 16 bits
of the quotient.

`3 crash` uses two more, read rather than emulated: in the Z3801A it
subtracts a double from itself (`0x5d2a0`) and divides the zero by
itself (`0x5d9d8`, into `0x5da04`).  The start-up writes
`0x7480` to the library's control word at `0x10372e` (`0x1463e`),
which enables the invalid-operation trap: an invalid operation sets
bit 13 of the status word at `0x10372c` and reaches `FUN_00013e36`,
which prints `fp operand error: ` and the routine's name and stops in
the fatal routine (`restart.md`, "The watchdog", `3 crash`).

In the 58503A 3704 the float add, subtract and multiply round to
nearest, ties to even: the add compares the bits it shifts off with
half, `0x80000000`, and on an exact half rounds up only when the
result's bit 0 is set (`0x613b0` to `0x613c0`).  The divide takes what
lies below its last bit from only the low 16 bits of the remainder
(`0x61ad8` to `0x61b08`), so it is now and then 1 ulp toward zero: 1/3
gives `0x3eaaaaaa`, not `0x3eaaaaab`.  HP's manual says its 68000 and
68332 libraries "always perform operations in double precision and
round to nearest" (`third_party/hp/B3640-97001.pdf`, page 157): a
fixed mode, against its 68881 libraries' selectable ones; its float
routines still return floats (page 275).  The add, subtract and
multiply round as it says; the divide does not.  `make check-softfloat`
(`tools/firmware/softfloat_check.py`) runs the four on random operands,
the add, subtract and multiply on exact ties too, and fails on any
other departure from nearest.  The 3704's
start-up writes the same `0x7480` to its control word, at `0x103a8e`
(`0x1498e`).  The other images' routines are the same code by the
match above, but were not run.
