# Tooling

The tools that read the receivers' firmware, FPGAs and boards apart
and check what is written about them.  Each line names a tool and
links the document that describes it; the programs that watch a
receiver are in [`monitoring.md`](monitoring.md).

## Reading a receiver

`smartclock-cli`'s commands for the bench.  A daemon holds its port;
stop it before using one of these directly.

| Tool | What it is |
| ---- | ---------- |
| `smartclock-cli read-memory`, `read-flash`, `read-eeprom` | reads memory, the whole flash or the EEPROM through the pForth debug console ([`firmware/console.md`](firmware/console.md#reading-memory-through-it)) |
| `smartclock-cli read-registers` | reads, through the same console, the DUART's and the SIM's registers whose reads change nothing; a dry run unless given `--read` ([`hardware-investigations.md`](hardware-investigations.md#register-reads-through-the-console)) |
| `smartclock-cli passthrough` | makes the host port a byte relay to the GPS engine's, through a word it defines in the same console, on a local port or over RFC 2217; a dry run unless given `--start` ([`running.md`](running.md#passthrough-to-the-gps-engine)) |
| `smartclock-cli flash` | checks a firmware image against the receiver and, with `--write`, programs it through the installer; `save-settings` and `restore-settings` carry the settings across ([`flasher.md`](flasher.md)) |
| `smartclock-cli probe`, `commands` | which of the command table's queries a receiver answers, and the table as Markdown ([`commands.md`](commands.md)) |
| `smartclock-cli sweep` | tries each command in a file, for finding those no manual documents ([`scpi/undocumented.md`](scpi/undocumented.md)) |
| `smartclock-cli --capture` | records a whole exchange as a JSONL transcript ([`sessions/`](sessions/README.md)) |

## Over BDM

| Tool | What it is |
| ---- | ---------- |
| `tools/bdm/` | programs a 58503A's flash over the CPU's background debug mode, with a routine the host loads into RAM and calls; tested on mc683xx's MC68331, its pod adapter against a stand-in for the pod; run on a 58503A through the pod once, a bench trial on 2026-11-22 (`make test-bdm`; [`README.md`](../tools/bdm/README.md); [`records/bdm-bench-trial.md`](records/bdm-bench-trial.md)) |
| `tools/bdm/eeprom_host.py` | reads a receiver's EEPROM to a file and writes it from one over BDM, from a reset entry, with a routine the host loads into RAM and calls; a backup of the whole part before any write; tested on mc683xx's MC68331 with its stock AT28C64B only, and its bytes against HP's firmware in the emulator, no bench trial (`make test-bdm`, `make test-bdm-emulator`; [`README.md`](../tools/bdm/README.md), "The EEPROM tool", "Against the firmware") |

## Reading an image

`smartclock-cli`'s commands that read a flash image and need no
receiver.

| Tool | What it is |
| ---- | ---------- |
| `smartclock-cli join-chips`, `split-chips` | joins the four flash chips' dumps into an image and splits one back ([`firmware/restart.md`](firmware/restart.md#the-installer)) |
| `smartclock-cli dump-scpi` | every command path an image's SCPI parser knows, and the trees side by side ([`scpi/README.md`](scpi/README.md)) |
| `smartclock-cli dump-pforth` | every word an image's pForth console knows ([`firmware/pforth/README.md`](firmware/pforth/README.md)) |
| `smartclock-cli dump-oncore` | the Oncore messages an image knows and what sends them ([`firmware/oncore/README.md`](firmware/oncore/README.md)) |

## Emulating a receiver

| Tool | What it is |
| ---- | ---------- |
| `smartclock-emu` | a receiver's own firmware booted on an emulated CPU32, its host port on the terminal or over TCP, its front panel in a browser ([`emulator.md`](emulator.md)) |
| `smartclock-emu-web` | the 58503A emulated in a browser, on WebAssembly, published at <https://charlieh0tel.github.io/smartclock/emulator.html> ([`emulator.md`](emulator.md#in-a-browser)) |
| [`boards/`](../boards/) | the board files the emulator's mc683xx core runs, one a model, each fact marked with how it is known |

## Simulating the loop

| Tool | What it is |
| ---- | ---------- |
| `smartclock-cli simulate-loop` | the disciplining loop's TI and EFC for a phase step, frequency steps or a drift, at an image's τ and G, beside a snapshot log's, from `smartclock-cli export` ([`running.md`](running.md#exporting-a-span-of-the-log)) or a TSV, or replaying a logged run with another c, aging fit or disturbance, its aging slope given or estimated from the log ([`firmware/loop.md`](firmware/loop.md#simulating-it)).  Needs no receiver |

## Decompiling and the rewrite

| Tool | What it is |
| ---- | ---------- |
| `tools/ghidra/` | the Ghidra scripts that set up an image and export its C ([`firmware/rewrite.md`](firmware/rewrite.md#decompiling-with-ghidra)) |
| `third_party/firmware/` | the images, Ghidra's exports, the rewritten C and the analysis, with the `Makefile` that checks them ([`README.md`](../third_party/firmware/README.md)) |
| `tools/firmware/` | the firmware checks: function check, link check, layouts, SCPI trees, names, figures, loop traces ([`firmware/rewrite.md`](firmware/rewrite.md#the-verification); in CI, [`firmware/rewrite.md`](firmware/rewrite.md#the-checks-in-ci)) |
| `tools/ci/report-decompiled-needed` | whether `make report-decompiled IMAGE=` needs to run, in CI and a local run of it: whether anything it reads changed ([`firmware/rewrite.md`](firmware/rewrite.md#the-checks-in-ci)) |
| `tools/ci/readings-needed` | whether firmware.yml's readings jobs, the FPGA designs' long runs, need to run on a push to main: whether anything they read changed ([`firmware/rewrite.md`](firmware/rewrite.md#the-checks-in-ci)) |
| `tools/ci/emulator-needed` | whether firmware.yml's emulator jobs need to run on a pull request: whether anything they build or read changed ([`firmware/rewrite.md`](firmware/rewrite.md#the-checks-in-ci)) |
| `tools/ci/prototype-needed` | whether firmware.yml's job for the 58501A or Z3809A prototype needs to run: whether anything its checks read changed ([`firmware/rewrite.md`](firmware/rewrite.md#the-checks-in-ci)) |
| the CPU | what the function check runs each image's code on ([`firmware/rewrite.md`](firmware/rewrite.md#the-cpu)) |
| `make -C third_party/firmware help` | lists the firmware's check and generate targets ([`firmware/rewrite.md`](firmware/rewrite.md#reproducing)) |

## FPGAs

| Tool | What it is |
| ---- | ---------- |
| `tools/fpga/` | decodes the bitstreams, simulates and traces the designs, compares them, and builds a bitstream from Verilog ([`firmware/fpga-toolchain.md`](firmware/fpga-toolchain.md)) |
| `make fpga` | the FPGA explainer, [`fpga.html`](https://charlieh0tel.github.io/smartclock/fpga.html) ([`firmware/fpga-toolchain.md`](firmware/fpga-toolchain.md#reproducing-the-figures)) |

## The board and the pages

| Tool | What it is |
| ---- | ---------- |
| `tools/board_atlas.py` | builds the [board atlas](https://charlieh0tel.github.io/smartclock/board-atlas.html) from `board-atlas.json` (`make board-atlas`; [Development](../README.md#development)) |
| `tools/scpi_models.py`, `tools/pforth_models.py` | build the matrix pages, the images' [SCPI trees](https://charlieh0tel.github.io/smartclock/scpi-models.html) and [pForth words](https://charlieh0tel.github.io/smartclock/pforth-models.html) side by side, from what `dump-scpi --models --json` and `tools/firmware/pforth_words.py --json` print, with `tools/pages_matrix.py`'s shared shell (`make scpi-models`, `make pforth-models`) |
| `tools/coverage.py` | builds the [coverage by model](https://charlieh0tel.github.io/smartclock/coverage.html) from `coverage.json`, checking each cell against the files, Makefile lists and data it rests on (`make coverage`) |
| `tools/markdown_page.py` | renders a Markdown document as a page, its links resolved and its photos shown: the page for owners, [`owners.html`](https://charlieh0tel.github.io/smartclock/owners.html), from [`owners.md`](owners.md) (`make owners`), the 58501A prototype's, [`58501a-prototype.html`](https://charlieh0tel.github.io/smartclock/58501a-prototype.html), from [`firmware/58501a.md`](firmware/58501a.md) (`make 58501a-prototype`), and the Z3809A prototype's, [`z3809a-prototype.html`](https://charlieh0tel.github.io/smartclock/z3809a-prototype.html), from [`firmware/z3809a.md`](firmware/z3809a.md) (`make z3809a-prototype`) |
| `tools/pages_index.py`, `tools/pages_copy.py` | build the published pages' landing page and copy the hand-written pages (`make pages`; [Development](../README.md#development)) |
| `tools/citation_check.py` | fails on a citation in the documents or the code's comments that reaches nothing: a document, a section, a numbered item, a link's file or anchor; its exceptions, each with its reason, are `tools/citation-exceptions.tsv` (`make check-citations`; [Development](../README.md#development)) |
| `tools/documents.py` | which files are the documents, and how the figure checks find their text in them, wherever it is ([`firmware/rewrite.md`](firmware/rewrite.md#the-verification), "Where the figures are found"; `make check-documents`) |
| `tools/check-pages.sh`, `tools/check-pages-probe.js` | fails if a published page scrolls sideways, at a phone's width outside a box marked `data-scroll="x"` (`make check-pages`, and `.github/workflows/pages.yml` on the built site; [Development](../README.md#development)) |
