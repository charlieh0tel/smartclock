"""Assembles a routine, NAME.S beside this script, with the m68k
binutils the firmware's checks use (docs/firmware/rewrite.md) and
writes, into a folder, the routine's bytes (NAME.bin), its symbols
(NAME.json: its labels' offsets and its .equ constants, the one source
of the operations, statuses and geometry the host shares with it) and
its listing (NAME.lst).

    python3 -I tools/bdm/build_routine.py [--folder FOLDER] [NAME ...]

builds each NAME, every one of ROUTINES by default, into FOLDER,
target/bdm by default.  Exits nonzero if an object has a relocation,
which would make the routine depend on where it is loaded, or lacks a
label the host enters by.
"""

import argparse
import json
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
FOLDER = HERE.parents[1] / "target" / "bdm"
TOOLS = "m68k-linux-gnu-"
# The routines here, each NAME.S.
ROUTINES = ("flash_routine", "eeprom_routine")
# The labels the host enters by: its PC, and every vector's.
ENTRY, EXCEPTION, END = "entry", "exception", "routine_end"
# nm's types: a local label in .text, an absolute symbol (.equ).
LABEL, CONSTANT = "t", "a"


def run(*command: str) -> str:
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout


def build(name: str, folder: Path = FOLDER) -> Path:
    """The routine name assembled into folder; the path of its JSON."""
    source = HERE / f"{name}.S"
    folder.mkdir(parents=True, exist_ok=True)
    obj = folder / f"{name}.o"
    run(f"{TOOLS}gcc", "-c", "-mcpu=cpu32", "-o", str(obj), str(source))
    relocations = [line for line in run(f"{TOOLS}objdump", "-r", str(obj)).splitlines() if line.startswith("0")]
    if relocations:
        raise SystemExit(f"{source}: not position independent: {relocations}")
    binary = folder / f"{name}.bin"
    run(f"{TOOLS}objcopy", "-O", "binary", "-j", ".text", str(obj), str(binary))
    labels: dict[str, int] = {}
    constants: dict[str, int] = {}
    for line in run(f"{TOOLS}nm", str(obj)).splitlines():
        value, kind, symbol = line.split()
        if kind == LABEL:
            labels[symbol] = int(value, 16)
        elif kind == CONSTANT:
            constants[symbol] = int(value, 16)
    missing = {ENTRY, EXCEPTION, END} - labels.keys()
    if missing:
        raise SystemExit(f"{source}: no {sorted(missing)}")
    size = binary.stat().st_size
    if size != labels[END]:
        raise SystemExit(f"{source}: {size} bytes but {END} at {labels[END]:#x}")
    (folder / f"{name}.lst").write_text(run(f"{TOOLS}objdump", "-d", str(obj)))
    table = folder / f"{name}.json"
    table.write_text(json.dumps({"size": size, "labels": labels, "constants": constants}, indent=1) + "\n")
    return table


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--folder", type=Path, default=FOLDER, help="where to write them, target/bdm by default")
    parser.add_argument("names", nargs="*", metavar="NAME", default=list(ROUTINES), help="routines to build, all by default")
    parsed = parser.parse_args()
    for name in parsed.names:
        print(build(name, parsed.folder))


if __name__ == "__main__":
    main()
