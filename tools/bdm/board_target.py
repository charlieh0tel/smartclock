"""The Target of target.py on an mc683xx board file (its Python module's
Board, docs/board-files.md there): eeprom_board.toml, an MC68331 with
flash on CSBOOT, RAM on CS0, CS2 and CS3, and mc683xx-peripherals'
stock AT28C64B on CS9 (tools/bdm/README.md, "The EEPROM's model
target").  The stock part is the one the emulator's boards run: page
loads within tBLC, programming on its own tWC timer, DATA polling and
the toggle bit on every read meanwhile, writes during tWC not taken,
and software data protection.

A BDM access takes no board time unless latency says otherwise: each
memory access then lets latency seconds of board time pass with the CPU
in background mode, as a pod's round trips would.  The watchdog counts
through it, since mc683xx's reset SIMCR, the manual's $00CF, leaves
FRZSW clear (model_target.py).  A reset, during a run or during such a
wait, is a TargetError.
"""

import sys
from pathlib import Path

import mc683xx

from model_target import ENTRIES, ChipTarget
from target import Entry, TargetError, TargetTimeout

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "firmware"))
from synthetic_eeprom import EEPROM_BASE, EEPROM_SIZE  # noqa: E402

BOARD = Path(__file__).resolve().parent / "eeprom_board.toml"
EEPROM = "eeprom"
PICOSECONDS = 10**12
# The longest stretch of board time a run goes before the host looks
# for a reset, which a run does not stop at by itself.
RUN_SLICE = PICOSECONDS // 100
# The part's tWC at most (AT28C64B, Table 6-4), the stock model's own
# limit and its default.
WRITE_CYCLE_MAX_US = 10_000


class BoardTarget(ChipTarget):
    """eeprom_board.toml as a Target, its EEPROM holding the file eeprom
    (8 KiB), with write_cycle_us its tWC and protected its software data
    protection at power-on; latency the board seconds each memory access
    lets pass."""

    def __init__(self, eeprom: Path, write_cycle_us: int = WRITE_CYCLE_MAX_US, protected: bool = False, latency: float = 0.0):
        parameters = {EEPROM: {"image": str(eeprom), "write_cycle_us": write_cycle_us, "protected": protected}}
        self.board = mc683xx.Board(BOARD, parameters=parameters)
        self.chip = self.board.chip
        self.latency = round(latency * PICOSECONDS)
        self.runs = 0

    def resets(self) -> int:
        return sum(isinstance(event, mc683xx.Event.Reset) for event in self.board.take_events())

    def access(self, action, *arguments):
        if self.latency:
            self.board.run_for(picoseconds=self.latency)
            if self.resets():
                raise TargetError("the target reset in background mode")
        return super().access(action, *arguments)

    def eeprom(self) -> bytes:
        """The part's cells, as a programmer would read them: no bus
        cycle, through CS9 once it is set.  The board advances the part
        first, so a write cycle whose tWC has passed has ended; one still
        running is an mc683xx.UnpeekableError."""
        return self.chip.peek_bytes(EEPROM_BASE, EEPROM_SIZE)

    def reset_into_bdm(self) -> None:
        self.board.reset_with_breakpoint()
        self.board.take_events()
        if self.chip.background is None:
            raise TargetError("not in background mode after a reset with BKPT held")

    def go(self) -> None:
        if self.chip.background is None:
            raise TargetError("go with the CPU not in background mode")
        self.board.go()

    def wait_for_bdm(self, timeout: float) -> Entry:
        self.runs += 1
        deadline = self.board.now + round(timeout * PICOSECONDS)
        while True:
            run = self.board.run_until(picoseconds=min(deadline, self.board.now + RUN_SLICE))
            if self.resets():
                raise TargetError("the target reset while running")
            match run.stop:
                case mc683xx.Stop.Background(entry):
                    return ENTRIES[type(entry)]
                case mc683xx.Stop.Budget():
                    if self.board.now >= deadline:
                        raise TargetTimeout(f"still running after {timeout} s")
                case other:
                    raise TargetError(f"the run ended {other}")
