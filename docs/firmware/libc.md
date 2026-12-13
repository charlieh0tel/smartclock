# The C library

Every image links its compiler's C library as one block, at the top of
the ROM beside the floating-point library (`softfloat.md`): in the
Z3805A 3543B from `0x5ec9e` to about `0x61900`, the order a C library
lays its routines out.  The routines below were named by reading them,
and those marked *run* were then confirmed by running them:
`tools/firmware/libc_check.py` calls each on mc683xx's MC68331 on
known inputs, edge cases among them, and compares the result with what
the C routine of that name gives.

    make check-libc

which firmware CI runs.

`strlen`, `strcpy` and `strcmp` are not in the block; the compiler
expands them in line, as HP's B3640 does (`README.md`, "The calling
convention").

Arguments are passed on the stack, first argument lowest, in 4-byte
slots for `int`, pointers and `long` and 8 for `double`; the result
comes back in D0, or D0:D1 for a double or for `div`'s quotient and
remainder.

## Z3805A 3543B

| Address | Routine | How known |
| ------- | ------- | --------- |
| `0x5ec9e` | `abs` | run |
| `0x5ef02` | `labs` | run; the same code as `abs`, so which is which is by library order |
| `0x5ecfa` | `atoi` | run; skips spaces and a sign by the table at `0x5ed99` |
| `0x5ed98` | `ctype` table | read: one byte a character, indexed from `0x5ed99` so that EOF, -1, has a slot; bit 2 marks a digit, bit 3 a space |
| `0x5eea2` | `div` | run; quotient in D0, remainder in D1 |
| `0x5eed2` | `ldiv` | run; the same code as `div` |
| `0x5ef12` | `memcmp` | run |
| `0x5ef48` | `memcpy` | run |
| `0x5ef66` | `memset` | run |
| `0x5f0cc` | `qsort` | run; stores the comparator at `0x103940` and the element size at `0x103944` for `0x5efc4`, which sorts a range by them with the swaps `0x5ef86` and `0x5efa0` |
| `0x5f102` | `rand` | run; the ANSI C example generator, seed times 1103515245 plus 12345, bits 30 to 16 returned; the seed is at `0x103936` |
| `0x5f128` | `strcat` | run |
| `0x5f140` | `strchr` | run; finds the NUL too, as C requires |
| `0x5f15a` | `strncmp` | run |
| `0x5f190` | `strncpy` | run; pads with NULs, and does not terminate a string it truncates |
| `0x5f1be` | `toupper` | run |
| `0x5fb0c` | the formatting engine | read: a format string, its arguments and a routine that takes what it writes |
| `0x60896` | `sprintf` | run; the engine with `0x608c4`, which copies into the buffer, then a NUL |
| `0x608fe` | `vsprintf` | read: `sprintf` with the arguments as a pointer |
| `0x1de96` | `printf` | read: `vsprintf` into a 160-byte buffer on the stack, then `0x1de76` writes it out |
| `0x6092a` | `fabs` | run; the double on the stack, its sign cleared, back in D0:D1 |
| `0x6098a` | `frexp` | run |
| `0x60d94` | `modf` | run |
| `0x60a10` | `log` | run; `softfloat.md`'s natural log; sets `0x10393a` to 34, ERANGE, for log of zero, so that cell is `errno` |
| `0x60f5e` | `pow` | run; `softfloat.md`'s pow |
| `0x6191c` | `sqrt` | run; `softfloat.md`'s square root |
| `0x5ecae` | `atexit` | read: appends a function to the table at `0x1038b4`, 1 for NULL or a full table of 32, else 0; nothing calls it |
| `0x5ecf0` | runs the `atexit` functions | read: calls the functions in the table at `0x1038b4`, last first, counting down `0x103934`; `program_exit` calls it through `0x5ecda`, a `bra.b` to it (`call_atexit_functions_entry`) |
| `0x5e93c` | raises a floating-point exception | read: every float routine calls it with a code, below, on an invalid operand, an overflow or a division by zero; it sets the cause in the status word at `0x1038b0` and traps if the control word at `0x1038b2` enables it (`softfloat.md`) |
| `0x1412e` | reports a floating-point exception | read: builds the message from the code, below, in the length-prefixed buffer at `0x100bd4`, hands it to `0x1eefc` and stops |
| `0x60e68` | whether a double is an integer | run; and, through its third argument, whether it is odd: `pow`'s test for a negative base |
| `0x60efa` | a double truncated to sixteenths | run; clears the mantissa below 1/16: `pow` splits its argument with it |
| `0x5fad6` | the next decimal digit | run; returns `'0'` plus `*n % 10` and divides `*n` by ten: the formatting engine's integers |
| `0x5f3ba` | a double's decimal digits | run; the digits, the sign and the exponent, the first digit's power of ten plus one: so many significant digits for 1, as `%e` wants, or after the point for 0, as `%f` does |
| `0x5f1d6` | its 64 by 64-bit multiply | read: two 64-bit numbers into a 128-bit product, one a power of ten from the table at `0x5f864` |

The conversions in `softfloat.md` that it gives in pairs, two routines
to a line, differ by sign, which the emulator confirms: of each pair,
one negates a negative operand first and the other does not.

| Address | Routine |
| ------- | ------- |
| `0x5e168` | `int` to float |
| `0x5e20e` | `unsigned` to float |
| `0x5dfbc` | float to `int` |
| `0x5e04e` | float to `unsigned` |
| `0x5e08e` | `int` to double |
| `0x5e108` | `unsigned` to double |
| `0x5ddde` | double to `int` |
| `0x5de9e` | double to `unsigned` |

`0x5d30e`, run, is the double subtract: A0:A1 − D0:D1, negating D0:D1
and adding, so it raises `add64`'s code, below.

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
| add | `0x5d352` | `0x5d34a` | `0x5d34e` | `0x5d338` |
| subtract, A0:A1 − D0:D1 | `0x5d30e` | `0x5d306`, `*A1` − `*A0` | `0x5d30a`, `*A1` − D0:D1 | `0x5d2e2`, `*A0` − D0:D1 |
| multiply | `0x5e600` | `0x5e5f8` | `0x5e5fc` | `0x5e5e6` |
| divide, A0:A1 ÷ D0:D1 | `0x5da6a` | `0x5da62`, `*A1` ÷ `*A0` | `0x5da66`, `*A1` ÷ D0:D1 | `0x5da3e`, `*A0` ÷ D0:D1 |

`0x5d2f8` swaps its operands to give D0:D1 − `*A1`, and `0x5da58` to
give D0:D1 ÷ A0:A1.  The float in-place entries are add `0x5d08a`,
subtract `0x5d080`, multiply `0x5e316` and divide `0x5d7da`.

## Exception codes

Each float routine passes `0x5e93c` a code naming itself and the
cause, which the reporter at `0x1412e` turns into a message such as
`fp operand error: div64()`.  The high word names the routine: with
bit 7 clear it indexes, by its low 6 bits, the arithmetic table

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
confirms the names independently of running them.  Of the math
library, only `fabs`, `frexp`, `log`, `modf`, `pow` and `sqrt` pass a
code, so only they are linked.  The Z3815A 4010 links `exp` too
(`../records/firmware-z3815a-4010-waves.md`, "The function check"),
whose code's routine is `0xce`, its index 14 with
bit 6 set, which the low 6 bits' index leaves out.  The codes also name three error tails
that analysis made functions of: `0x5dbde`, a double divide's operand
error (0 / 0); `0x5dbee`, a double divide by zero; and `0x5e81c`, a
double multiply's operand error (0 x infinity).
