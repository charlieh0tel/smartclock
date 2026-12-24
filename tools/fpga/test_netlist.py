#!/usr/bin/env python3
"""Tests netlist.py on an XACT test design's decode.

    python3 -I tools/fpga/test_netlist.py CLOCKS.json

CLOCKS.json is the decode of tools/fpga/xact/designs/clocks.bit, whose
clock buffers are fed by the dedicated pads (Addnet GPAD, APAD).
"""

import json
import pathlib
import sys
import unittest

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from netlist import Netlist  # noqa: E402  (its directory is put on the path above)

# The PLCC84's pins for the dedicated clock inputs (data sheet, 7-67).
DEDICATED = {"TCLKIN": "P13", "BCLKIN": "P57"}

design = None


class DedicatedClockPads(unittest.TestCase):
    def test_pads_are_ports_that_drive_the_clock_buffers(self):
        lines = [line.strip().rstrip(",") for line in Netlist(design).text("clocks").splitlines()]
        for clock, pin in DEDICATED.items():
            self.assertIn(f"input {pin}", lines)
            self.assertIn(f"assign {clock}_I = {pin};", lines)


if __name__ == "__main__":
    design = json.loads(pathlib.Path(sys.argv.pop(1)).read_text())
    unittest.main()
