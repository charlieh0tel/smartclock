"""eeprom_host's command line run in this process, its targets opened by
a caller's function rather than a pod's or a new model's, so that a test
holds the model target it ran on and can run the command line on it
again (tools/bdm/README.md, "The EEPROM tool")."""

import contextlib
import io
import sys
from collections.abc import Callable
from pathlib import Path
from unittest import mock

import eeprom_host
from target import Target


def run(open_model: Callable[[Path], contextlib.AbstractContextManager[Target]], *arguments: str) -> tuple[str, str | None]:
    """eeprom_host's main on arguments, --model's target opened by
    open_model: its output, and its exit's, None if it did not exit."""
    output = io.StringIO()
    with (
        mock.patch.object(sys, "argv", ["eeprom_host.py", *arguments]),
        mock.patch.object(eeprom_host, "open_model", open_model),
        contextlib.redirect_stdout(output),
    ):
        try:
            eeprom_host.main()
        except SystemExit as error:
            return output.getvalue(), str(error.code)
    return output.getvalue(), None
