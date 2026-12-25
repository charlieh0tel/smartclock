# The C library

Every image links its compiler's C library as one block, at the top of
the ROM beside the floating-point library (`softfloat.md`): in the
Z3805A 3543B from `abs` to about `0x61900`, the order a C library lays
its routines out.  Addresses are the Z3805A 3543B's.  Routines and
labels are named as in each image's `names.tsv`; the tables give each
image's address for them (`make check-address-tables`).  The routines
below were named by reading them, and those marked *run* were then
confirmed by running them: `tools/firmware/libc_check.py` calls each on
mc683xx's MC68331 on known inputs, edge cases among them, and compares
the result with what the C routine of that name gives.

    make check-libc

which firmware CI runs.

`strlen`, `strcpy` and `strcmp` are not in the block; the compiler
expands them in line, as HP's B3640 does (`rewrite.md`, "The calling
convention").

Arguments are passed on the stack, first argument lowest, in 4-byte
slots for `int`, pointers and `long` and 8 for `double`; the result
comes back in D0, or D0:D1 for a double or for `div`'s quotient and
remainder.

## Z3805A 3543B

<!-- address_tables.py abs labs atoi ctype_table div ldiv memcmp memcpy memset qsort rand strcat strchr strncmp strncpy toupper doprnt sprintf vsprintf printf fabs frexp modf log pow sqrt atexit call_atexit_functions float_raise float_exception_report double_is_integer double_truncate_sixteenths next_decimal_digit double_to_digits double_to_digits_multiply -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 | How known |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- | --------- |
| `abs` | `0x62ea2` | `0x69fa0` | `0x5ec38` | `0x63d14` | `0x5ec9e` | `0x6e9a0` | `0x66772` | `0x66e36` | run |
| `labs` | `0x63106` | `0x6a204` | `0x5ee9c` | `0x63f78` | `0x5ef02` | `0x6ec04` | `0x669d6` | `0x6709a` | run; the same code as `abs`, so which is which is by library order |
| `atoi` | `0x62efe` | `0x69ffc` | `0x5ec94` | `0x63d70` | `0x5ecfa` | `0x6e9fc` | `0x667ce` | `0x66e92` | run; skips spaces and a sign by the table at `0x5ed99` |
| `ctype_table` | `0x62f9c` | `0x6a09a` | `0x5ed32` | `0x63e0e` | `0x5ed98` | `0x6ea9a` | `0x6686c` | `0x66f30` | the `ctype` table, read: one byte a character, indexed from `0x5ed99` so that EOF, -1, has a slot; bit 2 marks a digit, bit 3 a space |
| `div` | `0x630a6` | `0x6a1a4` | `0x5ee3c` | `0x63f18` | `0x5eea2` | `0x6eba4` | `0x66976` | `0x6703a` | run; quotient in D0, remainder in D1 |
| `ldiv` | `0x630d6` | `0x6a1d4` | `0x5ee6c` | `0x63f48` | `0x5eed2` | `0x6ebd4` | `0x669a6` | `0x6706a` | run; the same code as `div` |
| `memcmp` | `0x63116` | `0x6a214` | `0x5eeac` | `0x63f88` | `0x5ef12` | `0x6ec14` | `0x669e6` | `0x670aa` | run |
| `memcpy` | `0x6314c` | `0x6a24a` | `0x5eee2` | `0x63fbe` | `0x5ef48` | `0x6ec4a` | `0x66a1c` | `0x670e0` | run |
| `memset` | `0x6316a` | `0x6a268` | `0x5ef00` | `0x63fdc` | `0x5ef66` | `0x6ec68` | `0x66a3a` | `0x670fe` | run |
| `qsort` | `0x632d0` | `0x6a3ce` | `0x5f066` | `0x64142` | `0x5f0cc` | `0x6edce` | `0x66ba0` | `0x67264` | run; stores the comparator at `qsort_compare` and the element size at `qsort_size` for `qsort_range`, which sorts a range by them with the swaps `qsort_swap` and `qsort_rotate` |
| `rand` | `0x63306` | `0x6a404` | `0x5f09c` | `0x64178` | `0x5f102` | `0x6ee04` | `0x66bd6` | `0x6729a` | run; the ANSI C example generator, seed times 1103515245 plus 12345, bits 30 to 16 returned; the seed is at `rand_seed` |
| `strcat` | `0x6332c` | `0x6a42a` | `0x5f0c2` | `0x6419e` | `0x5f128` | `0x6ee2a` | `0x66bfc` | `0x672c0` | run |
| `strchr` | `0x63344` | `0x6a442` | `0x5f0da` | `0x641b6` | `0x5f140` | `0x6ee42` | `0x66c14` | `0x672d8` | run; finds the NUL too, as C requires |
| `strncmp` | `0x6338c` | `0x6a48a` | `0x5f0f4` | `0x641d0` | `0x5f15a` | `0x6ee5c` | `0x66c2e` | `0x672f2` | run |
| `strncpy` | `0x633c2` | `0x6a4c0` | `0x5f12a` | `0x64206` | `0x5f190` | `0x6ee92` | `0x66c64` | `0x67328` | run; pads with NULs, and does not terminate a string it truncates |
| `toupper` | `0x633f0` | `0x6a4ee` | `0x5f158` | `0x645b4` | `0x5f1be` | `0x6f240` | `0x66c92` | `0x67356` | run |
| `doprnt` | `0x63d3e` | `0x6ae3c` | `0x5faa6` | `0x64f02` | `0x5fb0c` | `0x6fb8e` | `0x675e0` | `0x67ca4` | the formatting engine, read: a format string, its arguments and a routine that takes what it writes |
| `sprintf` | `0x64ac8` | `0x6bbc6` | `0x60830` | `0x65c8c` | `0x60896` | `0x70918` | `0x6836a` | `0x68a2e` | run; the engine with `sprintf_put`, which copies into the buffer, then a NUL |
| `vsprintf` | `0x64b30` | `0x6bc2e` | `0x60898` | `0x65cf4` | `0x608fe` | `0x70980` | `0x683d2` | `0x68a96` | read: `sprintf` with the arguments as a pointer |
| `printf` | `0x1dcee` | `0x2e880` | `0x1db9e` | `0x1df78` | `0x1de96` | `0x30942` | `0x2f236` | `0x2f338` | read: `vsprintf` into a 160-byte buffer on the stack, then `console_write` writes it out |
| `fabs` | `0x64b5c` | `0x6bf82` | `0x608c4` | `0x66048` | `0x6092a` | `0x70cd4` | `0x683fe` | `0x68dea` | run; the double on the stack, its sign cleared, back in D0:D1 |
| `frexp` | `0x64bbc` | `0x6bfe2` | `0x60924` | `0x660a8` | `0x6098a` | `0x70d34` | `0x6845e` | `0x68e4a` | run |
| `modf` | `0x64fc6` | `0x6c3ec` | `0x60d2e` | `0x664b2` | `0x60d94` | `0x7113e` | `0x68868` | `0x69254` | run |
| `log` | `0x64c42` | `0x6c068` | `0x609aa` | `0x6612e` | `0x60a10` | `0x70dba` | `0x684e4` | `0x68ed0` | run; `softfloat.md`'s natural log; sets `errno` to 34, ERANGE, for log of zero, which is how that cell is known to be `errno` |
| `pow` | `0x65190` | `0x6c5b6` | `0x60ef8` | `0x6667c` | `0x60f5e` | `0x71308` | `0x68a32` | `0x6941e` | run; `softfloat.md`'s pow |
| `sqrt` | `0x65b4e` | `0x6cf74` | `0x618b6` | `0x6703a` | `0x6191c` | `0x71cc6` | `0x693f0` | `0x69ddc` | run; `softfloat.md`'s square root |
| `atexit` | `0x62eb2` | `0x69fb0` | `0x5ec48` | `0x63d24` | `0x5ecae` | `0x6e9b0` | `0x66782` | `0x66e46` | read: appends a function to the table at `atexit_functions`, 1 for NULL or a full table of 32, else 0; nothing calls it |
| `call_atexit_functions` | `0x62ef4` | `0x69ff2` | `0x5ec8a` | `0x63d66` | `0x5ecf0` | `0x6e9f2` | `0x667c4` | `0x66e88` | runs the `atexit` functions, read: calls the functions in the table at `atexit_functions`, last first, counting down `atexit_count`; `program_exit` calls it through `call_atexit_functions_entry`, a `bra.b` to it |
| `float_raise` | `0x62b40` | `0x69c3e` | `0x5e8d6` | `0x639b2` | `0x5e93c` | `0x6e63e` | `0x66410` | `0x66ad4` | raises a floating-point exception, read: every float routine calls it with a code, below, on an invalid operand, an overflow or a division by zero; it sets the cause in the status word at `float_status` and traps if the control word at `float_control` enables it (`softfloat.md`) |
| `float_exception_report` | `0x14198` | `0x24210` | `0x13e36` | `0x14484` | `0x1412e` | `0x2479a` | `0x242d2` | `0x2413c` | reports a floating-point exception, read: builds the message from the code, below, in the length-prefixed buffer at `float_exception_message`, hands it to `fatal_error_with_code` and stops |
| `double_is_integer` | `0x6509a` | `0x6c4c0` | `0x60e02` | `0x66586` | `0x60e68` | `0x71212` | `0x6893c` | `0x69328` | whether a double is an integer, run; and, through its third argument, whether it is odd: `pow`'s test for a negative base |
| `double_truncate_sixteenths` | `0x6512c` | `0x6c552` | `0x60e94` | `0x66618` | `0x60efa` | `0x712a4` | `0x689ce` | `0x693ba` | a double truncated to sixteenths, run; clears the mantissa below 1/16: `pow` splits its argument with it |
| `next_decimal_digit` | `0x63d08` | `0x6ae06` | `0x5fa70` | `0x64ecc` | `0x5fad6` | `0x6fb58` | `0x675aa` | `0x67c6e` | the next decimal digit, run; returns `'0'` plus `*n % 10` and divides `*n` by ten: the formatting engine's integers |
| `double_to_digits` | `0x635ec` | `0x6a6ea` | `0x5f354` | `0x647b0` | `0x5f3ba` | `0x6f43c` | `0x66e8e` | `0x67552` | a double's decimal digits, run; the digits, the sign and the exponent, the first digit's power of ten plus one: so many significant digits for 1, as `%e` wants, or after the point for 0, as `%f` does |
| `double_to_digits_multiply` | `0x63408` | `0x6a506` | `0x5f170` | `0x645cc` | `0x5f1d6` | `0x6f258` | `0x66caa` | `0x6736e` | its 64 by 64-bit multiply, read: two 64-bit numbers into a 128-bit product, one a power of ten from the table at `0x5f864` |
<!-- end address_tables.py -->

The conversions in `softfloat.md` that it gives in pairs, two routines
to a line, differ by sign, which the emulator confirms: of each pair,
one negates a negative operand first and the other does not.

<!-- address_tables.py integer_to_float unsigned_to_float float_to_integer float_to_unsigned integer_to_double unsigned_to_double double_to_integer double_to_unsigned -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 | Routine |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- | ------- |
| `integer_to_float` | `0x6236c` | `0x6946a` | `0x5e102` | `0x631de` | `0x5e168` | `0x6de6a` | `0x65c3c` | `0x66300` | `int` to float |
| `unsigned_to_float` | `0x62412` | `0x69510` | `0x5e1a8` | `0x63284` | `0x5e20e` | `0x6df10` | `0x65ce2` | `0x663a6` | `unsigned` to float |
| `float_to_integer` | `0x621c0` | `0x692be` | `0x5df56` | `0x63032` | `0x5dfbc` | `0x6dcbe` | `0x65a90` | `0x66154` | float to `int` |
| `float_to_unsigned` | `0x62252` | `0x69350` | `0x5dfe8` | `0x630c4` | `0x5e04e` | `0x6dd50` | `0x65b22` | `0x661e6` | float to `unsigned` |
| `integer_to_double` | `0x62292` | `0x69390` | `0x5e028` | `0x63104` | `0x5e08e` | `0x6dd90` | `0x65b62` | `0x66226` | `int` to double |
| `unsigned_to_double` | `0x6230c` | `0x6940a` | `0x5e0a2` | `0x6317e` | `0x5e108` | `0x6de0a` | `0x65bdc` | `0x662a0` | `unsigned` to double |
| `double_to_integer` | `0x61fe2` | `0x690e0` | `0x5dd78` | `0x62e54` | `0x5ddde` | `0x6dae0` | `0x658b2` | `0x65f76` | double to `int` |
| `double_to_unsigned` | `0x620a2` | `0x691a0` | `0x5de38` | `0x62f14` | `0x5de9e` | `0x6dba0` | `0x65972` | `0x66036` | double to `unsigned` |
<!-- end address_tables.py -->

`double_subtract_reversed`, run, is the double subtract: A0:A1 −
D0:D1, negating D0:D1 and adding, so it raises `add64`'s code, below.

<!-- address_tables.py double_subtract_reversed qsort_compare qsort_size qsort_range qsort_swap qsort_rotate rand_seed sprintf_put console_write errno atexit_functions atexit_count program_exit call_atexit_functions_entry float_status float_control float_exception_message fatal_error_with_code -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `double_subtract_reversed` | `0x61512` | `0x68610` | `0x5d2a8` | `0x62384` | `0x5d30e` | `0x6d010` | `0x64de2` | `0x654a6` |
| `qsort_compare` | `0x103b1c` | `0x104694` | `0x1037bc` | `0x104934` | `0x103940` | `0x10458c` | `0x103ea8` | `0x1040d8` |
| `qsort_size` | `0x103b20` | `0x104698` | `0x1037c0` | `0x104938` | `0x103944` | `0x104590` | `0x103eac` | `0x1040dc` |
| `qsort_range` | `0x631c8` | `0x6a2c6` | `0x5ef5e` | `0x6403a` | `0x5efc4` | `0x6ecc6` | `0x66a98` | `0x6715c` |
| `qsort_swap` | `0x6318a` | `0x6a288` | `0x5ef20` | `0x63ffc` | `0x5ef86` | `0x6ec88` | `0x66a5a` | `0x6711e` |
| `qsort_rotate` | `0x631a4` | `0x6a2a2` | `0x5ef3a` | `0x64016` | `0x5efa0` | `0x6eca2` | `0x66a74` | `0x67138` |
| `rand_seed` | `0x103b12` | `0x10468a` | `0x1037b2` | `0x10492a` | `0x103936` | `0x104582` | `0x103e9e` | `0x1040ce` |
| `sprintf_put` | `0x64af6` | `0x6bbf4` | `0x6085e` | `0x65cba` | `0x608c4` | `0x70946` | `0x68398` | `0x68a5c` |
| `console_write` | `0x1dcce` | `0x2e834` | `0x1db7e` | `0x1df2c` | `0x1de76` | `0x308f6` | `0x2f1ea` | `0x2f2ec` |
| `errno` | `0x103b16` | `0x10468e` | `0x1037b6` | `0x10492e` | `0x10393a` | `0x104586` | `0x103ea2` | `0x1040d2` |
| `atexit_functions` | `0x103a90` | `0x104608` | `0x103730` | `0x1048a8` | `0x1038b4` | `0x104500` | `0x103e1c` | `0x10404c` |
| `atexit_count` | `0x103b10` | `0x104688` | `0x1037b0` | `0x104928` | `0x103934` | `0x104580` | `0x103e9c` | `0x1040cc` |
| `program_exit` | `0x14a02` | `0x24a96` | `0x146b0` | `0x14d06` | `0x149a8` | `0x25014` | `0x24b4c` | `0x249a0` |
| `call_atexit_functions_entry` | `0x62ede` | `0x69fdc` | `0x5ec74` | `0x63d50` | `0x5ecda` | `0x6e9dc` | `0x667ae` | `0x66e72` |
| `float_status` | `0x103a8c` | `0x104604` | `0x10372c` | `0x1048a4` | `0x1038b0` | `0x1044fc` | `0x103e18` | `0x104048` |
| `float_control` | `0x103a8e` | `0x104606` | `0x10372e` | `0x1048a6` | `0x1038b2` | `0x1044fe` | `0x103e1a` | `0x10404a` |
| `float_exception_message` | `0x100db2` | `0x101142` | `0x100bd2` | `0x101250` | `0x100bd4` | `0x100e92` | `0x100e24` | `0x100dd6` |
| `fatal_error_with_code` | `0x1ed70` | `0x2d668` | `0x1ec04` | `0x1f16e` | `0x1eefc` | `0x2f64a` | `0x2dfec` | `0x2e298` |
<!-- end address_tables.py -->

## Against release A.04.10

The images' library compared with the libraries of HP's B3640 A.04.10,
the one release at hand (`rewrite.md`, "The compiler").  The result is
the same in all eight primaries, for the routines each links, and in
their installers' smaller copies.  "The same" is byte for byte but for
the addresses the linker fills in, and those agree with one another.
[oncore-vp's `tools/libsig.py`](https://github.com/charlieh0tel/oncore-vp/blob/main/tools/libsig.py)
finds most of the routines that are the same in an image, for anyone
with HP's libraries, which are not here.

| Routines | Against A.04.10 |
| -------- | --------------- |
| every floating-point routine, `float_normalize`, `double_normalize` and `float_raise` among them | the same as the CPU32 library's |
| `abs`, `labs`, `atoi`, `ctype_table`, `div`, `ldiv`, `memset`, `qsort` with its helpers, `strcat`, `strchr`, `strncat`, `strncpy`, `strstr`, `strtoul`, `toupper`, `sprintf`, `sprintf_put`, `vsprintf`, `exp`, `log`, `pow` with its helpers, `sqrt` | the same as the CPU32 library's, where the image links them |
| `memcpy` | the same as the assembler's library's, a byte loop; the C library's is another routine |
| `atexit` with `call_atexit_functions`, `rand` | the CPU32 library's but for a NOP it has before the last `rts` |
| `doprnt` with `next_decimal_digit`, `double_to_digits` with `double_to_digits_multiply`, `strtol` | the CPU32 library's but for the size in one `link`, 2 bytes smaller in the images: 466, 42 and 2, where A.04.10 rounds up to a multiple of 4 |
| `memcmp` | other source: the images' extends each byte's sign, A.04.10's does not |
| `strncmp` | other source: A.04.10's first tests whether the two pointers are equal, and tests the count elsewhere |
| `fabs`, `frexp`, `modf` | in no A.04.10 library, whose routines of those names are other code; the same as the Motorola VP Oncore firmware's, which oncore-vp finds to be built with A.04.10 |

Addresses are in the tables above and in each image's `names.tsv`.
`strtol`, `strtoul` and `strstr` are only in the Z3805A 1.01.03's and
Z3815A 4010's primaries, and `strtol` in every installer.

For anyone comparing C for these routines with the images
(`rewritten/common/stdlib.c`, `string.c`, `stdio.c` and `math.c`): a
routine that is the same can be compared with A.04.10's library as
well as with the images.  Where only the NOP or the `link` differs, that
difference is the compiler's and no mistake in the C.  For `memcmp`,
`strncmp`, `fabs`, `frexp` and `modf` the images are the reference, not
A.04.10.

## Entry points

Each double operation has entries that fetch its operands, all run in
the emulator.  Before its main entry, which takes D0:D1 and A0:A1,
are one that loads A0:A1 from the pointer in A1, and one before that
which also loads D0:D1 from the pointer in A0; an in-place entry
loads A0:A1 from the pointer in A0 and stores the result back there.
The float operations have in-place entries alike, `*A0` with D1.
These are the B3640 run-time library's routines
(`third_party/hp/B3640-97001.pdf`, pages 275 to 289), whose main
entries' names the exception codes below give: the add's is `add64`,
then `add64pp`, `add64p` and `add64z` by column, and so on; the swaps
below are `sub64rp` and `div64r`, the float in-place entries
`add32z`, `sub32z`, `mul32z` and `div32z`.

| Operation | Main | `*A0`, `*A1` | D0:D1, `*A1` | In place, `*A0` and D0:D1 |
| --------- | ---- | ------------ | ------------ | ------------------------- |
| add | `double_add` | `double_add_pointers` | `double_add_pointer` | `double_add_in_place` |
| subtract, A0:A1 − D0:D1 | `double_subtract_reversed` | `double_subtract_reversed_pointers`, `*A1` − `*A0` | `double_subtract_reversed_pointer`, `*A1` − D0:D1 | `double_subtract_in_place`, `*A0` − D0:D1 |
| multiply | `double_multiply` | `double_multiply_pointers` | `double_multiply_pointer` | `double_multiply_in_place` |
| divide, A0:A1 ÷ D0:D1 | `double_divide_reversed` | `double_divide_reversed_pointers`, `*A1` ÷ `*A0` | `double_divide_reversed_pointer`, `*A1` ÷ D0:D1 | `double_divide_in_place`, `*A0` ÷ D0:D1 |

`double_subtract_pointer` swaps its operands to give D0:D1 − `*A1`,
and `double_divide` to give D0:D1 ÷ A0:A1.  The float in-place entries
are add `float_add_in_place`, subtract `float_subtract_in_place`,
multiply `float_multiply_in_place` and divide `float_divide_in_place`.

<!-- address_tables.py double_add double_add_pointers double_add_pointer double_add_in_place double_subtract_reversed_pointers double_subtract_reversed_pointer double_subtract_in_place double_multiply double_multiply_pointers double_multiply_pointer double_multiply_in_place double_divide_reversed double_divide_reversed_pointers double_divide_reversed_pointer double_divide_in_place double_subtract_pointer double_divide float_add_in_place float_subtract_in_place float_multiply_in_place float_divide_in_place -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `double_add` | `0x61556` | `0x68654` | `0x5d2ec` | `0x623c8` | `0x5d352` | `0x6d054` | `0x64e26` | `0x654ea` |
| `double_add_pointers` | `0x6154e` | `0x6864c` | `0x5d2e4` | `0x623c0` | `0x5d34a` | `0x6d04c` | `0x64e1e` | `0x654e2` |
| `double_add_pointer` | `0x61552` | `0x68650` | `0x5d2e8` | `0x623c4` | `0x5d34e` | `0x6d050` | `0x64e22` | `0x654e6` |
| `double_add_in_place` | `0x6153c` | `0x6863a` | `0x5d2d2` | `0x623ae` | `0x5d338` | `0x6d03a` | `0x64e0c` | `0x654d0` |
| `double_subtract_reversed_pointers` | `0x6150a` | `0x68608` | `0x5d2a0` | `0x6237c` | `0x5d306` | `0x6d008` | `0x64dda` | `0x6549e` |
| `double_subtract_reversed_pointer` | `0x6150e` | `0x6860c` | `0x5d2a4` | `0x62380` | `0x5d30a` | `0x6d00c` | `0x64dde` | `0x654a2` |
| `double_subtract_in_place` | `0x614e6` | `0x685e4` | `0x5d27c` | `0x62358` | `0x5d2e2` | `0x6cfe4` | `0x64db6` | `0x6547a` |
| `double_multiply` | `0x62804` | `0x69902` | `0x5e59a` | `0x63676` | `0x5e600` | `0x6e302` | `0x660d4` | `0x66798` |
| `double_multiply_pointers` | `0x627fc` | `0x698fa` | `0x5e592` | `0x6366e` | `0x5e5f8` | `0x6e2fa` | `0x660cc` | `0x66790` |
| `double_multiply_pointer` | `0x62800` | `0x698fe` | `0x5e596` | `0x63672` | `0x5e5fc` | `0x6e2fe` | `0x660d0` | `0x66794` |
| `double_multiply_in_place` | `0x627ea` | `0x698e8` | `0x5e580` | `0x6365c` | `0x5e5e6` | `0x6e2e8` | `0x660ba` | `0x6677e` |
| `double_divide_reversed` | `0x61c6e` | `0x68d6c` | `0x5da04` | `0x62ae0` | `0x5da6a` | `0x6d76c` | `0x6553e` | `0x65c02` |
| `double_divide_reversed_pointers` | `0x61c66` | `0x68d64` | `0x5d9fc` | `0x62ad8` | `0x5da62` | `0x6d764` | `0x65536` | `0x65bfa` |
| `double_divide_reversed_pointer` | `0x61c6a` | `0x68d68` | `0x5da00` | `0x62adc` | `0x5da66` | `0x6d768` | `0x6553a` | `0x65bfe` |
| `double_divide_in_place` | `0x61c42` | `0x68d40` | `0x5d9d8` | `0x62ab4` | `0x5da3e` | `0x6d740` | `0x65512` | `0x65bd6` |
| `double_subtract_pointer` | `0x614fc` | `0x685fa` | `0x5d292` | `0x6236e` | `0x5d2f8` | `0x6cffa` | `0x64dcc` | `0x65490` |
| `double_divide` | `0x61c5c` | `0x68d5a` | `0x5d9f2` | `0x62ace` | `0x5da58` | `0x6d75a` | `0x6552c` | `0x65bf0` |
| `float_add_in_place` | `0x6128e` | `0x6838c` | `0x5d024` | `0x62100` | `0x5d08a` | `0x6cd8c` | `0x64b5e` | `0x65222` |
| `float_subtract_in_place` | `0x61284` | `0x68382` | `0x5d01a` | `0x620f6` | `0x5d080` | `0x6cd82` | `0x64b54` | `0x65218` |
| `float_multiply_in_place` | `0x6251a` | `0x69618` | `0x5e2b0` | `0x6338c` | `0x5e316` | `0x6e018` | `0x65dea` | `0x664ae` |
| `float_divide_in_place` | `0x619de` | `0x68adc` | `0x5d774` | `0x62850` | `0x5d7da` | `0x6d4dc` | `0x652ae` | `0x65972` |
<!-- end address_tables.py -->

## Exception codes

Each float routine passes `float_raise` a code naming itself and the
cause, which the reporter `float_exception_report` turns into a message
such as `fp operand error: div64()`.  The high word names the routine:
with bit 7 clear it indexes, by its low 6 bits, the arithmetic table

    ?????  ftoi  ftod  dtof  dtoi  cmp32  cmp64  add32  add64  sub32  sub64
    mul32  mul64  div32  div64  itof  dtoui  ftoui  uitod  uitof  ?????

from 0, and with bit 7 set the math library's

    acos  acosf  asin  asinf  atan  atanf  atan2  atan2f  ceil  ceilf  cos
    cosf  cosh  coshf  exp  expf  fabs  fabsf  floor  floorf  fmod  fmodf
    frexp  frexpf  ldexp  ldexpf  log  logf  log10  log10f  modf  modff
    pow  powf  sin  sinf  sinh  sinhf  sqrt  sqrtf  tan  tanf  tanh
    tanhf  frem  fremf  ?????

The low word's bits give the cause, tested in this order: `0x4000`
signaling NaN, `0x2000` operand error, `0x1000` overflow, `0x800`
underflow, `0x400` divide by zero, `0x200` inexact result, `0x80` all
precision lost.  A routine code of zero or past the end is taken as
the last real entry, `uitof` or `fremf`, not the `?????` at the end of
either table: a bad code gets a wrong name rather than `?????`.

Every routine named above passes the code of its own name, which
confirms the names independently of running them.  Of the math library,
only `fabs`, `frexp`, `log`, `modf`, `pow` and `sqrt` pass a code, so
only they are linked.  The 58503B 1.01.04, Z3805A 1.01.03, Z3815A 4010
(`../records/firmware-z3815a-4010-waves.md`, "The function check") and
Z3817A 3752 link `exp` too.
Each of the seven sets bit 6 of its routine beside bit 7, `fabs`'s
`0xd0` its index 16 and both, which the low 6 bits' index leaves out.
The codes also name three error tails
that analysis made functions of: `double_divide_operand_error`, a double
divide's operand error (0 / 0); `double_divide_by_zero`, a double divide
by zero; and `double_multiply_operand_error`, a double multiply's
operand error (0 x infinity).

<!-- address_tables.py double_divide_operand_error double_divide_by_zero double_multiply_operand_error -->
| Name | 58503A 3704 | 58503B 1.01.04 | Z3801A 3543 | Z3805A 1.01.03 | Z3805A 3543B | Z3815A 4010 | Z3816A 4001 | Z3817A 3752 |
| ---- | ----------- | -------------- | ----------- | -------------- | ------------ | ----------- | ----------- | ----------- |
| `double_divide_operand_error` | `0x61de2` | `0x68ee0` | `0x5db78` | `0x62c54` | `0x5dbde` | `0x6d8e0` | `0x656b2` | `0x65d76` |
| `double_divide_by_zero` | `0x61df2` | `0x68ef0` | `0x5db88` | `0x62c64` | `0x5dbee` | `0x6d8f0` | `0x656c2` | `0x65d86` |
| `double_multiply_operand_error` | `0x62a20` | `0x69b1e` | `0x5e7b6` | `0x63892` | `0x5e81c` | `0x6e51e` | `0x662f0` | `0x669b4` |
<!-- end address_tables.py -->
