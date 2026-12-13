# smartclock

**smartclock**: the HP / Agilent / Symmetricom SmartClock GPS time and
frequency receivers (58503A/B, 59551A, Z3801A, Z3805A, Z3815A, Z3816A,
Z3817A), taken apart and documented.

**Docs site:** the FPGA explainer and detailed diagrams, the board atlas
and block diagram, the 58503A's power supply parts map, the loop
analysis, the GPS support architecture, the pForth words and the SCPI
trees, and how far each image is covered, and the 58503A
emulated in the browser, at
<https://charlieh0tel.github.io/smartclock/>.

**Where to start:**
[Firmware notes](docs/firmware/README.md)
· [Tooling](docs/tooling.md)
· [Monitoring](docs/monitoring.md)
· [Emulation](docs/emulation.md)

- **[Firmware](#the-firmware):** nine ROM images read and documented:
  the SCPI trees, the 1 PPS measurement, the disciplining loop, the GPS
  engine interface, the pForth console.  Eight are rewritten whole as C
  and checked against the image function by function.  The loop's
  update law, constants, aging feed-forward and start-up are analyzed
  as a control system ([the loop](https://charlieh0tel.github.io/smartclock/loop.html)), and the images'
  pForth words ([by model](https://charlieh0tel.github.io/smartclock/pforth-models.html)) and SCPI trees
  ([by model](https://charlieh0tel.github.io/smartclock/scpi-models.html)) are set side by side.
- **[Hardware](#the-hardware):** the main board mapped part by part from
  photographs, with the nets measured and the differences between
  models ([the board atlas](https://charlieh0tel.github.io/smartclock/board-atlas.html)),
  and drawn as blocks
  ([the block diagram](https://charlieh0tel.github.io/smartclock/block-diagram.html)).
- **[FPGAs](docs/firmware/fpga-comparison.md):** the six FPGA
  designs in the nine images, decoded from their bitstreams, simulated,
  traced and compared
  ([illustrated](https://charlieh0tel.github.io/smartclock/fpga.html),
  [in detail](https://charlieh0tel.github.io/smartclock/fpga-detail.html)).
- **[Emulation](docs/emulation.md):** the receivers' own firmware
  booted on a modeled board, the host port on a terminal or over TCP and
  the front panel in a browser: the Z3805A, 58503A, Z3801A and Z3817A on
  hand-written FPGA models, the 58503B, Z3815A and Z3816A on their
  bitstreams executed
  ([the 58503A in a browser](https://charlieh0tel.github.io/smartclock/emulator.html)).
- **[Monitoring](#monitoring):** a Rust library, a logging daemon, a
  browser view and a Prometheus exporter, in daily use against real
  receivers.

## The firmware

Nine ROM images -- two of the 58503A, two of the Z3805A, and the
58503B, Z3801A, Z3815A, Z3816A and Z3817A -- read off bench units through the pForth debug
console or gathered from others.  [`docs/firmware/`](docs/firmware/)
documents them and [`docs/scpi/`](docs/scpi/) their command trees.

### Eight images in C

Eight images are rewritten whole as C: every C function of each, and of
the installer it unpacks into RAM, was decompiled by Ghidra through the
project's scripts and then written again by hand, as each image's link
from its hand-written C and assembly alone, every function required,
shows (`make check-link`).  The routines that are not C, the pSOS and pForth kernels among them, are the image's
instructions, reassembled byte for byte, and the generated SCPI trees
are the ROM's bytes.  Each hand-written function runs beside the image's
own copy from the same state, its results, memory, kernel calls and
device accesses compared.  It is a reading of the firmware, not a
buildable or flashable image, and the firmware's faults are kept, not
fixed.

| Image | C functions by hand, primary and installer | Routines kept as assembly | Document |
| ----- | ------------------------------------------ | ------------------------- | -------- |
| Z3805A 3543B | 1318 and 238 | 474 | [`rewrite.md`](docs/firmware/rewrite.md) |
| 58503A 3704 | 1422 and 249 | 468 | [`58503a-3704.md`](docs/firmware/58503a-3704.md) |
| Z3801A 3543 | 1300 and 238 | 467 | [`z3801a-3543.md`](docs/firmware/z3801a-3543.md) |
| Z3815A 4010 | 1663 and 250 | 478 | [`z3815a-4010.md`](docs/firmware/z3815a-4010.md) |
| Z3817A 3752 | 1421 and 250 | 473 | [`z3817a-3752.md`](docs/firmware/z3817a-3752.md) |
| Z3816A 4001 | 1405 and 250 | 473 | [`z3816a-4001.md`](docs/firmware/z3816a-4001.md) |
| 58503B 1.01.04 | 1473 and 250 | 473 | [`58503b-1.01.04.md`](docs/firmware/58503b-1.01.04.md) |
| Z3805A 1.01.03 | 1571 and 238 | 476 | [`z3805a-1.01.03.md`](docs/firmware/z3805a-1.01.03.md) |

Each image's document, in the table, gives its function check's
figures; [`rewrite.md`](docs/firmware/rewrite.md) gives the method,
checks and limits of all eight.

The C the eight run alike lies once, in
`third_party/firmware/rewritten/common/`, moved there only by the rules
of [`rewrite.md`](docs/firmware/rewrite.md), "Shared C"; each image's
own C is in `rewritten/IMAGE/`.  The firmware tree is split by kind --
the vendors' images, Ghidra's exports, our C and our analysis --
as [`third_party/firmware/README.md`](third_party/firmware/README.md)
maps.  The checks run in CI (`.github/workflows/firmware.yml`;
[`docs/firmware/README.md`](docs/firmware/README.md), "The checks in
CI"), and a Ghidra run from the bare image reproduces the checked-in
export byte for byte.

## The hardware

HP / Agilent / Symmetricom SmartClock receivers: GPS-disciplined OCXO
references with 10 MHz and 1 PPS outputs, reporting over a serial port
in SCPI.

| Model  | Tested | Notes |
| ------ | ------ | ----- |
| 58503A | yes | Primary development target; its 3704 firmware in C |
| Z3801A | yes | Different response formats; its 3543 firmware in C |
| Z3805A | yes | Answers as the Z3801A; its 3543B firmware in C |
| Z3817A | yes | Answers as the Z3801A, less the stubs its 3752 firmware answers -113; its time reference inputs logged |
| 58503B | yes | Firmware studied |
| Z3816A | yes[^z3816a] | Firmware studied |
| 59551A | no; may work | No commands for its pulse output or time tags |
| Z3815A | yes | Firmware studied; Furuno GPS engine |

[^z3816a]: Its one serial port also carries its time code, on from
    power-up.  With the time code turned off
    (`:PTIMe:TCODe:CONTinuous OFF`), the tools work as with the others.

The tools choose a dialect from `*IDN?`: the 58503A's for the
58503A/B and 59551A, the Z3801A's for the others
([`docs/commands.md`](docs/commands.md)).

Their mid-1990s Motorola GPS engines predate the week rollovers of
1999 and 2019, so a unit reports a date 1024 weeks in the past.  Time
of day, 1 PPS and 10 MHz are unaffected; the tools correct the date.
Factory serial settings are 9600 8N1; the Z3801A's port is fixed at
19200 7O1.  When the configured settings get no answer, the daemon
and CLI probe 19200 and 9600 at 8N1 and 7O1.

The first-family main board, the Z3805A's, is mapped part by part on
its photographs, with the firmware's address for each part and the
nets measured so far
([the board atlas](https://charlieh0tel.github.io/smartclock/board-atlas.html)),
with the identified parts' data sheets under `third_party/`, and drawn
as blocks and signals, each marked by how it is known
([the block diagram](https://charlieh0tel.github.io/smartclock/block-diagram.html)).
[`docs/bench.md`](docs/bench.md) describes the bench, and
[`docs/hardware-investigations.md`](docs/hardware-investigations.md)
what only it can settle.  The HP 53131A-family counters are built on
the same platform ([`docs/hp5313x.md`](docs/hp5313x.md)).

A replacement for the VP Oncore is at
[smartclock-oncore-emulator](https://github.com/charlieh0tel/smartclock-oncore-emulator):
a board with a u-blox LEA-M8T and an STM32C091 that answers the Oncore
messages these receivers' firmware sends, built on this project's GPS
crates.  Its design, fab files and firmware are in that repository.

## Tooling

The firmware, FPGAs and board are read with the project's own tools:
`smartclock-cli`'s console reads, flasher and image readers, the Ghidra
scripts and the rewrite's checks, the FPGA decoder and simulations, and
the board atlas's and pages' builders.
[`docs/tooling.md`](docs/tooling.md) lists each and links its document.

## Monitoring

![The live page: 20 hours of the 1 PPS interval, EFC and satellites of a locked 58503A](docs/images/web-live.png)

| Stability, a week | Correlation, EFC against ambient temperature |
| - | - |
| ![The stability page: a week's MDEV, ADEV and TDEV with one-sigma bands](docs/images/web-stability.png) | ![The correlation page: EFC against ambient temperature, and r as one is moved against the other](docs/images/web-correlation.png) |

**Status**

![The status page: the receiver's screen beside a sky plot](docs/images/web-status.png)

**Three receivers compared over a week**

![The compare page: three receivers' stability over a week, side by side](docs/images/web-compare-stability.png)

The whole pages: [compare](docs/images/web-compare.png),
[correlation](docs/images/web-correlation-page.png).  The history pages
are shown from a running web view on the bench, the status page
against the simulator; `make screenshots` takes them again.

The daemon holds the serial port and logs; the browser view, the
Prometheus exporter, the sensor service and the CLI's queries are its
clients.  [`docs/monitoring.md`](docs/monitoring.md) lists each
program and library crate and links its document;
[`PLAN.md`](PLAN.md) holds the design, open questions and known
defects; [`RELEASING.md`](RELEASING.md), how a release is cut.

### Running it

Releases carry two Debian packages for amd64 and arm64, also in the
APT repository, and an unsupported Windows zip.  `smartclock-utils` is
`smartclock-cli`, `smartclock-sim` and `smartclock-gps-feed`, with no service; `smartclockmon`
is the daemon, the web view, the exporter and the sensor service, and
requires `smartclock-utils` of its own version.  Build with `make`, or
`make deb` for both packages.  `smartclockmon` runs one daemon per
serial port, named by the port:
`systemctl enable --now smartclockd@ttyUSB0`.
[`docs/running.md`](docs/running.md) covers installing, settings,
remote clients and Windows.

Run by hand, the daemon holds the port and everything else is its
client:

    smartclockd --device /dev/serial/by-id/usb-... \
                --log-dir . \
                --socket /tmp/smartclockd.sock

    smartclock-web --daemon /tmp/smartclockd.sock --log-dir .        # http://127.0.0.1:9980/
    smartclock-exporter --daemon /tmp/smartclockd.sock               # http://127.0.0.1:9979/metrics

Installed, the web view and exporter need no options: they find every
daemon under `/run/smartclockd` and every log under
`/var/lib/smartclockd`.  `smartclock-cli` picks a receiver by its
serial number, `smartclock-cli --serial 0000A00000 diagnose`, and finds
the daemon attached to it; `smartclock-cli daemons` lists those daemons
and their receivers, and `smartclock-cli devices` lists the host's
serial ports with the receiver on each, where that is known.
`save-settings` and `restore-settings` carry a receiver's settings
across a firmware change
([`docs/running.md`](docs/running.md), "Saving and restoring
settings").  A client on another host names a daemon
started with `--listen HOST:PORT` as `--daemon tcp://HOST:PORT`.
[`docs/views.md`](docs/views.md) says what each view shows and why.

Without a receiver, use the simulator; every tool takes
`tcp://host:port` for a device path:

    smartclock-sim 127.0.0.1:5025            # --model z3801a for a Z3801A, which does not echo; z3817a for a Z3817A
    smartclockd     --device tcp://127.0.0.1:5025 ...
    smartclock-cli  --device tcp://127.0.0.1:5025 diagnose

Or boot a receiver's own firmware in the emulator: `make
emulate` runs the Z3805A 3543B with its host port on the terminal, and
`make emulate HOST=127.0.0.1:5025` serves it over TCP as the simulator
does ([`docs/emulator.md`](docs/emulator.md)).  The 58503A, front panel
and all, runs in a browser at
<https://charlieh0tel.github.io/smartclock/emulator.html>.

## Development

`make ci` runs CI's Rust checks: formatting, clippy, the tests, the
`no_std` builds of `smartclock-gps`, `smartclock-ubx` and `smartclock-gps-ublox`
(`make check-no-std`, after `make no-std-targets` once) and the API documentation (`make doc`), in
which a rustdoc warning is an error, and the release tagger's refusals
(`make test-release-tag`).  The tests include
`make check-engine-vectors`, the Oncore and Furuno models' recorded exchanges;
`make engine-vectors` rewrites their answers from the model.
The firmware's checks are their own CI job.  `make test-web` runs the
browser tests, the web view's pages and the emulator's panel page,
after `make web-deps` once.  `make hooks`, once per
clone, sets up the repository's git hooks.  `make pages` builds the
HTML pages and their landing page into
`target/pages/` and fails on an error in one: the generated ones from
their sources, which are not committed, and the hand-written ones from
`docs/pages/`, each with a breadcrumb back to the landing page and
the site's icon.  The FPGA explainer's and detail page's need node, Icarus Verilog and
network access to github.com, for the XC3000 viewer's clone
(`docs/firmware/fpga-comparison.md`, "Reproduce"); the pForth words
page's needs uv, for `tools/firmware/pforth_words.py`'s Capstone.  One page is rendered from a
document, the one source: the 58501A prototype's, from
`docs/firmware/58501a.md`, by `tools/markdown_page.py`, with uv for its
markdown-it-py, once `make check-58501a-figures` finds every figure it
quotes current, which needs cargo, node and the viewer's clone too; it is published at its URL, [`58501a-prototype.html`](https://charlieh0tel.github.io/smartclock/58501a-prototype.html),
but left off the landing page, apart from the production models, and
the FPGA explainer links it.  `.github/workflows/pages.yml` publishes them on GitHub
Pages from main, at <https://charlieh0tel.github.io/smartclock/>.
`make board-atlas` builds the board atlas alone, from
`docs/board-atlas.json`, and fails if the data cites a file or section
that does not exist; `make block-diagram` the block diagram, from
`docs/block-diagram.json`, likewise, and fails too on a part the atlas
lacks or a line that does not meet its blocks.  `make check-pages` loads each page in headless
Chrome and fails if anything on it scrolls sideways at desktop width,
or at a phone's anything but a box marked `data-scroll="x"`, which a
page's generator gives each table, figure or listing meant to scroll
inside its own frame; the pages workflow runs it too.
`make lint-workflows` lints `.github/workflows` with actionlint, a
pinned release it fetches into `target/tools` and checks by SHA-256;
CI runs it.  `make check-documents` tests `tools/documents.py`, through
which the figure checks find their text wherever it is in the
documents; CI runs it too.  `make check-citations` fails on a
citation in the documents that reaches nothing: a document named by a
path or name that resolves to none, a section that is no heading or
lead-in of it, a link's missing file or anchor, in the documents or
in the code's comments (`tools/citation_check.py`); CI runs it too.
`make emulator` runs the emulator's clippy and tests; `make
emulator-wasm` checks it compiles for wasm32, and `make emulator-web`
builds the browser demo into `target/emulator-web/`, which `make pages`
publishes ([`docs/emulator.md`](docs/emulator.md)).

## Documentation

One hub per track, each linking its documents:

- [Firmware notes](docs/firmware/README.md): the firmware images read:
  the loop, the 1 PPS, GPS, pForth, the rewrite.
- [Tooling](docs/tooling.md): the tools that read the firmware, FPGAs
  and board, and check what is written.
- [Monitoring](docs/monitoring.md): the daemon, the browser view and
  the exporter, and running them.
- [Emulation](docs/emulation.md): the receivers' own firmware booted on
  a modeled board, on the command line and in a browser.

Vendor manuals are in `third_party/`; `097-59551-02` (59551A/58503A)
and `097-z3801-01` (Z3801A) are the primary references, and
[`third_party/NOTICE`](third_party/NOTICE) lists the rest.

## License

Copyright © 2026 Christopher Hoover.  GPL-3.0-only.  See
[`LICENSE`](LICENSE).

The license does not cover `third_party/`; see
[`third_party/NOTICE`](third_party/NOTICE).
