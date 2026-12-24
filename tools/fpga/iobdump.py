#!/usr/bin/env python3
"""Print each I/O block of a decoded XC3000-family design.

    python3 -I tools/fpga/iobdump.py target/fpga/z3805a.json

One line a pad of the decode's JSON, in the pads' order: its package pin
("U" and its number if it has none), the pad, and the block's
configuration: OUT or OUTQ, an output, unregistered or registered, with
NOT and FAST; TRI, 3-state control; I and IQ, inputs; PULLUP.  "-" is a
block with none.  docs/firmware/outputs.md, "The FPGA bitstreams", says
what it showed.
"""

import argparse
import json

# The data sheet: "Unprogrammed IOBs have a default pull-up" (7-70).  A
# decode leaves out an I/O block that is as the blank bitstream has it.
BLANK = "PULLUP"


def configuration(iob):
    """An I/O block's configuration, in words."""
    words = []
    output, input_ = iob["output"], iob["input"]
    if output["enabled"]:
        words.append("OUT" + ("Q" if output["registered"] else "") + (":NOT" if output["invert"] else "")
                     + (":FAST" if output["fast"] else ""))
    if output["threeState"]:
        words.append("TRI" + (":NOT" if output["threeStateInvert"] else ""))
    if input_["direct"]:
        words.append("I")
    if input_["registered"]:
        words.append("IQ" + (":LATCH" if input_["storage"] == "latch" else ":FF"))
    if iob["pullup"]:
        words.append(BLANK)
    return " ".join(words) or "-"


def iob_blocks(design):
    """Each pad's configuration, {pad: words}, in the pads' order."""
    iobs = design["iobs"]
    return {pad: configuration(iobs[pad]) if pad in iobs else BLANK for pad in design["padPins"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("json", help="the decode")
    arguments = parser.parse_args()
    with open(arguments.json) as file:
        design = json.load(file)
    for pad, words in iob_blocks(design).items():
        print(f"{design['padPins'][pad]}\t{pad}\t{words}")


if __name__ == "__main__":
    main()
