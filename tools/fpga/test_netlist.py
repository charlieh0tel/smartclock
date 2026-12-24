#!/usr/bin/env python3
"""Tests netlist.py on an XACT test design's decode.

    python3 -I tools/fpga/test_netlist.py VIEWER_HTML_DIR
"""

import json
import pathlib
import subprocess
import sys
import unittest

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from netlist import Netlist  # noqa: E402  (its directory is put on the path above)

# Its clock buffers are fed by the dedicated pads (Addnet GPAD, APAD).
CLOCKS = HERE / "xact/designs/clocks.bit"
PACKAGE = "PLCC84"
# The PLCC84's pins for the dedicated clock inputs (data sheet, 7-67).
DEDICATED = {"TCLKIN": "P13", "BCLKIN": "P57"}

viewer = None


class DedicatedClockPads(unittest.TestCase):
    def test_pads_are_ports_that_drive_the_clock_buffers(self):
        dump = subprocess.run(["node", str(HERE / "netdump.js"), viewer, str(CLOCKS), PACKAGE],
                              stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, check=True)
        lines = [line.strip().rstrip(",") for line in Netlist(json.loads(dump.stdout)).text("clocks").splitlines()]
        for clock, pin in DEDICATED.items():
            self.assertIn(f"input {pin}", lines)
            self.assertIn(f"assign {clock}_I = {pin};", lines)


if __name__ == "__main__":
    viewer = sys.argv.pop(1)
    unittest.main()
