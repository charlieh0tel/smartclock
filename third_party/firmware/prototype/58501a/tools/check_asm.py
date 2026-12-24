"""Assembles the export's assembly, the routines that are not C, and
compares every piece with the image, as tools/firmware/decompiled_check.py
does for the production images: that tool, given no installer, which this
image does not have.

    python3 third_party/firmware/prototype/58501a/tools/check_asm.py

Needs m68k-linux-gnu binutils.  Exits nonzero on any difference.
"""

import pathlib
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[5]
sys.path.insert(0, str(ROOT / 'tools/firmware'))
import decompiled_check  # noqa: E402

EXPORT = ROOT / 'third_party/firmware/prototype/58501a/decompiled/58501a-fiji_ege.c'
IMAGE = ROOT / 'third_party/firmware/images/58501a-prototype/58501a-fiji_ege.bin'

if __name__ == '__main__':
    decompiled_check.installer_image = lambda image: b''
    sys.argv[1:] = [str(EXPORT), str(IMAGE)]
    with tempfile.TemporaryDirectory() as work:
        sys.exit(decompiled_check.main(work))
