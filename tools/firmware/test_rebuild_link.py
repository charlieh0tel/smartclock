"""Tests of rebuild_link.py's refusal of libgcc's float routines, on C
compiled here with the m68k gcc: a float operator is refused, its
function named, and 64-bit integer division, libgcc's to answer, is not.

    python3 tools/firmware/test_rebuild_link.py
"""

import os
import tempfile
import unittest

from rebuild_link import FLOAT_LIBCALL, compile_c, float_libcalls

# The options the C is compiled with here, the link's that matter to
# which libgcc routines gcc calls.
CFLAGS = ["-mcpu=cpu32", "-O1"]
FLOAT_PRODUCT = "float scaled(float x, float y) { return x * y; }\n"
INTEGER_QUOTIENT = "long long quotient(long long x, long long y) { return x / y; }\n"


class FloatLibcalls(unittest.TestCase):
    def compiled(self, c: str) -> str:
        work = self.enterContext(tempfile.TemporaryDirectory())
        source = os.path.join(work, "c.c")
        with open(source, "w") as written:
            written.write(c)
        compiled = os.path.join(work, "c.o")
        compile_c(source, CFLAGS, source, compiled)
        return compiled

    def test_float_operator_refused(self):
        with self.assertRaises(SystemExit) as refused:
            float_libcalls(self.compiled(INTEGER_QUOTIENT + FLOAT_PRODUCT))
        self.assertIn("__mulsf3 from scaled", str(refused.exception))
        self.assertNotIn("quotient", str(refused.exception))

    def test_integer_division_allowed(self):
        float_libcalls(self.compiled(INTEGER_QUOTIENT))

    def test_integer_helpers_not_float(self):
        for name in ("__divdi3", "__udivdi3", "__clz_tab", "__ffsdi2", "__absvsi2", "__udiv_w_sdiv"):
            self.assertIsNone(FLOAT_LIBCALL.match(name), name)
        for name in ("__addsf3", "__fixunsdfsi", "__extendsfxf2", "__mulsc3", "__cmpdf2_internal"):
            self.assertIsNotNone(FLOAT_LIBCALL.match(name), name)


if __name__ == "__main__":
    unittest.main()
