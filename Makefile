# CI calls the shared rust-ci.yml, and runs "make doc" as a job beside
# it; "make ci" runs the same checks locally.
#
# Every target says --workspace.  This is a virtual workspace, so that
# is already the default; saying it keeps the targets honest if a
# default-members is ever added.  One was, briefly, and it narrowed
# "cargo test" to a single crate: zero tests, exit 0, CI green while
# testing nothing.

CARGO ?= cargo
# Where cargo puts its output, as cargo reads it from the environment.
CARGO_TARGET_DIR ?= target

# The package version is asked of the binary being packaged rather than
# derived a second time here.  The binary is stamped at compile time by
# the library's build script, so the package, the --version output, the
# daemon's journal line, its info reply and the writer recorded in the
# log all carry one string.  Two builds of different code then cannot
# share a version, which matters because dpkg treats reinstalling an
# identical version as a no-op: the binaries change or they do not, and
# nothing from the outside says which.

.PHONY: all build windows no-std-targets check-no-std check-engine-vectors engine-vectors check-engine-state hooks ci fmt fmt-check clippy test test-hw web-deps test-web screenshots doc docs pages check-pages clean deb release release-tag test-release-tag release-notes install-service

all: build

build:
	$(CARGO) build --workspace --all-targets

# Everything, cross-built for Windows; needs the x86_64-pc-windows-gnu
# target and mingw-w64.
WINDOWS_TARGET := x86_64-pc-windows-gnu
windows:
	$(CARGO) build --workspace --all-targets --target $(WINDOWS_TARGET)

# smartclock-gps and smartclock-gps-ublox, with the gps-wire codecs
# they use, for a microcontroller and for a browser, neither of which
# the host build proves: it has std to fall back on.  The thumb
# targets have no std at all, so a dependency that wants one fails
# there, and the first, a Cortex-M0, has the least besides: no atomic
# compare-and-swap.
# NO_STD_TARGETS is the whole list: CI reads it from here, through
# no-std-targets, which adds the targets to the toolchain, once.
NO_STD_TARGETS := thumbv6m-none-eabi thumbv7em-none-eabihf wasm32-unknown-unknown
no-std-targets:
	rustup target add $(NO_STD_TARGETS)

check-no-std:
	set -e; for target in $(NO_STD_TARGETS); do \
		$(CARGO) build --locked -p smartclock-gps -p smartclock-gps-ublox --target $$target; \
		$(CARGO) build --locked -p smartclock-gps --features serde --target $$target; \
	done

# The Oncore and Furuno models against their recorded exchanges, byte
# for byte: crates/smartclock-gps/tests/vectors/engine and
# tests/vectors/furuno.  "make test" runs this too.  engine-vectors
# rewrites each file's answers from the model; review the diff.
check-engine-vectors:
	$(CARGO) test --locked -p smartclock-gps --test engine_vectors --test furuno_vectors

engine-vectors:
	ENGINE_VECTORS=write $(CARGO) test --locked -p smartclock-gps --test engine_vectors --test furuno_vectors

# The GPS engines' saved states, smartclock-gps's serde feature, which
# is off by default and so out of "make test": each engine's encoding
# against the one kept for its STATE_VERSION
# (crates/smartclock-gps/tests/vectors/state), what a restore refuses,
# broken states, and each vector stopped, saved and restored.  With
# ENGINE_VECTORS=write it writes a version's encoding where none is
# kept; one kept is never written over.
check-engine-state:
	$(CARGO) test --locked -p smartclock-gps --features serde

# What CI runs.  Keep this the whole of it.
# Use the repository's git hooks, once per clone: commit-msg refuses a
# message crediting an AI assistant (AGENTS.md).
hooks:
	git config core.hooksPath .githooks

# No --all-features: smartclock-emu's `unicorn` feature is its Unicorn
# core, which builds QEMU from C (cmake, ninja if found, libclang) and
# stays out of ci and `make windows`; its default core, mc683xx, is in
# every build.
ci: fmt-check clippy test check-no-std check-engine-state doc test-release-tag

fmt:
	$(CARGO) fmt --all

fmt-check:
	$(CARGO) fmt --all -- --check

clippy:
	$(CARGO) clippy --workspace --all-targets -- -D warnings

# Everything that runs without a receiver.
test:
	$(CARGO) test --workspace

# Tests needing the attached receiver.  Stop smartclockd first: it holds
# the serial port open.  Never run in CI.
test-hw:
	$(CARGO) test --workspace -- --ignored

# The browser tests' own Playwright and Chromium, into the test
# directory's node_modules rather than the home directory.
WEB_TESTS := crates/smartclock-web/tests/browser

# The images for a Furuno engine, which speak no Oncore binary, and
# those for an Oncore engine, all the others.
FURUNO_IMAGES := z3815a-4010 z3805a-1.01.03
ONCORE_IMAGES := $(filter-out $(addprefix %/,$(addsuffix .bin,$(FURUNO_IMAGES))),$(wildcard third_party/firmware/images/*.bin))
web-deps:
	cd $(WEB_TESTS) && npm ci --no-fund --no-audit && npm run install-browser

# The web pages in a browser, against a faked API: switching receivers,
# a daemon going and coming back, and the other edges every page must
# handle alike; and the emulator's panel page, against a faked run and
# a running 58503A.  Needs `make web-deps` once.
test-web:
	$(CARGO) build -p smartclock-web -p smartclock-emu
	cd $(WEB_TESTS) && npm test

# The README's screenshots, into docs/images.  Give a running web view
# or a directory of logs; the status page is shot from the simulator.
# See tools/screenshots.mjs.  Needs `make web-deps` once.  The README's
# were taken from the bench's running web view, the status page from
# the simulator:
#   node tools/screenshots.mjs --url http://WEB:9980 --receiver 3710A01056 \
#     --span 72000 --long-span 604800 --against sensor:temperature:ambient
#   make screenshots
screenshots:
	node tools/screenshots.mjs --sim $(SHOTS_FROM)

# The API documentation, with a rustdoc warning -- a link to nothing,
# or from public documentation to a private item -- an error.
doc:
	RUSTDOCFLAGS="-D warnings" $(CARGO) doc --workspace --no-deps
	RUSTDOCFLAGS="-D warnings" $(CARGO) doc -p smartclock-gps --features serde --no-deps

# Regenerate the documentation that is derived from the command table.
# A test fails if docs/commands.md and the table disagree.
docs:
	$(CARGO) run -q -p smartclock-cli -- commands > docs/commands.md
	for image in third_party/firmware/images/*.bin; do \
		$(CARGO) run -q -p smartclock-cli -- dump-scpi $$image \
			> docs/scpi/$$(basename $$image .bin).txt || exit 1; \
	done
	$(CARGO) run -q -p smartclock-cli -- dump-scpi --models third_party/firmware/images/*.bin \
		> docs/scpi/models.md
	for image in third_party/firmware/images/*.bin; do \
		$(CARGO) run -q -p smartclock-cli -- dump-pforth $$image \
			> docs/firmware/pforth/$$(basename $$image .bin).txt || exit 1; \
	done
	$(CARGO) run -q -p smartclock-cli -- dump-pforth --models third_party/firmware/images/*.bin \
		> docs/firmware/pforth/models.md
	for image in $(ONCORE_IMAGES); do \
		$(CARGO) run -q -p smartclock-cli -- dump-oncore $$image \
			> docs/firmware/oncore/$$(basename $$image .bin).txt || exit 1; \
	done
	$(CARGO) run -q -p smartclock-cli -- dump-oncore --models $(ONCORE_IMAGES) \
		> docs/firmware/oncore/models.md

# The tests of tools/documents.py, through which the figure checks find
# their text wherever it is in the documents (docs/firmware/rewrite.md,
# "Where the figures are found"); ci.yml runs it.
.PHONY: check-documents
check-documents:
	python3 -I tools/test_documents.py

# Every citation in the documents reaches what it names: a document by
# its path or name, a section by its heading or lead-in, a numbered
# item, a link's file and anchor (tools/citation_check.py), its tests
# first; ci.yml runs it.
.PHONY: check-citations
check-citations:
	python3 -I tools/test_citation_check.py
	python3 -I tools/citation_check.py

# The SCPI trees' figures the documents quote, an image's paths and
# those with a setter, against a fresh dump-scpi of the image
# (tools/scpi_figures.py), its tests first; scpi-figures rewrites them.
# .github/workflows/ci.yml runs it.
.PHONY: check-scpi-figures scpi-figures
check-scpi-figures:
	python3 -I tools/test_scpi_figures.py
	$(CARGO) build -q -p smartclock-cli
	python3 -I tools/scpi_figures.py --cli $(CARGO_TARGET_DIR)/debug/smartclock-cli

scpi-figures:
	$(CARGO) build -q -p smartclock-cli
	python3 -I tools/scpi_figures.py --cli $(CARGO_TARGET_DIR)/debug/smartclock-cli --write

# Lint .github/workflows with actionlint, which reads
# .github/actionlint.yaml, and runs shellcheck on run: steps if found.
# The release's linux_amd64 tarball is fetched into target/tools once
# and checked against its pinned SHA-256 on every run; ci.yml runs it.
# To bump, set the version and the tarball's line from the release's
# actionlint_VERSION_checksums.txt.
ACTIONLINT_VERSION = 1.7.12
ACTIONLINT_SHA256 = 8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8
ACTIONLINT_TARBALL = target/tools/actionlint_$(ACTIONLINT_VERSION)_linux_amd64.tar.gz
ACTIONLINT_DIR = target/tools/actionlint-$(ACTIONLINT_VERSION)
.PHONY: lint-workflows
lint-workflows:
	@test "$$(uname -sm)" = "Linux x86_64" || \
	    { echo "lint-workflows fetches actionlint for Linux x86_64 only, not $$(uname -sm)" >&2; exit 2; }
	@test -f $(ACTIONLINT_TARBALL) || { mkdir -p $(dir $(ACTIONLINT_TARBALL)) && \
	    curl -fSL --retry 3 -o $(ACTIONLINT_TARBALL).part \
	        https://github.com/rhysd/actionlint/releases/download/v$(ACTIONLINT_VERSION)/$(notdir $(ACTIONLINT_TARBALL)) && \
	    mv $(ACTIONLINT_TARBALL).part $(ACTIONLINT_TARBALL); }
	@echo "$(ACTIONLINT_SHA256)  $(ACTIONLINT_TARBALL)" | sha256sum -c --quiet || \
	    { echo "$(ACTIONLINT_TARBALL) does not match ACTIONLINT_SHA256" >&2; exit 1; }
	@rm -rf $(ACTIONLINT_DIR) && mkdir -p $(ACTIONLINT_DIR) && \
	    tar -xzf $(ACTIONLINT_TARBALL) -C $(ACTIONLINT_DIR) actionlint
	$(ACTIONLINT_DIR)/actionlint .github/workflows/*.yml

# The published pages, into PAGES_DIR, each failing on an error in its
# source; .github/workflows/pages.yml publishes them on GitHub Pages, at
# https://charlieh0tel.github.io/smartclock/<page>.html.  The generated
# ones are not committed; the hand-written ones' sources are in
# docs/pages/, HAND_PAGES, copied with the files they name.  A page
# that once was at a path in docs/ left there a page forwarding to its
# new one; one that left the site, FORWARDING_PAGES, is replaced by one
# forwarding to its new home, from docs/pages/forwarding/.  Each page is built by the target of its own name, writing
# $(PAGES_DIR)/<page>.html with a <title>, a description meta tag and
# a smartclock-group meta tag naming its group in tools/pages_index.py;
# a page joins by such a target, named in PAGES.  One rendered from data
# a tool prints keeps that data in PAGES_DATA, which is not published.  The landing page,
# index.html, lists them by group, in that order within one, each
# group's projects in other repositories, a Group's elsewhere in
# tools/pages_index.py, after its pages, all after
# NEW_PAGE, a page just launched, under "New", and FEATURED_PAGE under
# "Featured", each one of PAGES or empty for none, each set apart above
# them in a box of its own and listed in its group too, and last the
# README and each track's hub document, DOCUMENTS in
# tools/pages_index.py.  A page in UNLISTED_PAGES,
# one of PAGES, is published at its URL but left off the landing page;
# it cannot be NEW_PAGE or FEATURED_PAGE.  A page in WIP_PAGES, one of
# PAGES, gets a "Work in progress" ribbon across its top right corner, a
# banner under its breadcrumb in a narrow window, and a WIP tag on its
# landing page entry.  It also puts a breadcrumb
# back to index.html at the top of each page's content, the first
# element in its <body>, which must be a main, div, header, article or
# section; the sources in docs/pages/ are left without one.  It copies
# the site's icon, docs/pages/favicon.svg, beside index.html and links
# it from each page's <head> and the index's, unless a page declares an
# icon of its own.  A box a page means to scroll sideways on its own
# carries data-scroll="x", which check-pages allows at a phone's width
# only.
# Its hero is a drawing of the 58503A's front panel, or HERO_IMAGE, a
# path under docs/, described by HERO_ALT.
PAGES_DIR ?= target/pages
PAGES_DATA ?= target/pages-data
HAND_PAGES := loop gps-architecture map55-4003 bench-sky-2026-10-03
PAGES := fpga fpga-detail board-atlas block-diagram $(HAND_PAGES) pforth-models scpi-models coverage \
	owners 58501a-prototype z3809a-prototype emulator
NEW_PAGE := gps-architecture
FEATURED_PAGE := emulator
UNLISTED_PAGES := bench-sky-2026-10-03 58501a-prototype z3809a-prototype
FORWARDING_PAGES := oncore-vp-test-points
WIP_PAGES := block-diagram
HERO_IMAGE :=
HERO_ALT :=
.PHONY: $(PAGES) emulator-page
# emulator.html is emulator-page's: `emulator` is the emulator's tests.
pages: $(filter-out emulator,$(PAGES)) emulator-page
	cp $(FORWARDING_PAGES:%=docs/pages/forwarding/%.html) $(PAGES_DIR)
	python3 -I tools/pages_index.py \
		$(if $(NEW_PAGE),--new $(NEW_PAGE).html) $(if $(FEATURED_PAGE),--featured $(FEATURED_PAGE).html) \
		$(UNLISTED_PAGES:%=--unlisted %.html) \
		$(WIP_PAGES:%=--wip %.html) \
		$(if $(HERO_IMAGE),--hero $(HERO_IMAGE) --hero-alt "$(HERO_ALT)") \
		$(PAGES_DIR) $(PAGES:%=%.html)

# The emulator in a browser (emulator-web) as emulator.html, its files
# under emulator/.
emulator-page: emulator-web
	rm -rf $(PAGES_DIR)/emulator
	mkdir -p $(PAGES_DIR)
	cp -r $(EMULATOR_WEB_DIR) $(PAGES_DIR)/emulator
	rm $(PAGES_DIR)/emulator/index.html
	sed -e 's|href="panel.css"|href="emulator/panel.css"|' -e 's|<script src="|&emulator/|' \
		$(EMULATOR_WEB_DIR)/index.html > $(PAGES_DIR)/emulator.html

# The board atlas, from docs/board-atlas.json, its photos copied beside
# it; fails if the data cites a file or section that does not exist or
# names a part it lacks.
# Needs only python3; .github/workflows/firmware.yml runs it too.
board-atlas:
	mkdir -p $(PAGES_DIR)
	python3 -I tools/board_atlas.py $(PAGES_DIR)/board-atlas.html

# The board's block diagram, from docs/block-diagram.json; fails, as
# the atlas does, on a bad citation, a part the atlas lacks or a line
# that does not meet its blocks.  Needs only python3;
# .github/workflows/firmware.yml runs it too.
block-diagram:
	mkdir -p $(PAGES_DIR)
	python3 -I tools/block_diagram.py $(PAGES_DIR)/block-diagram.html

# The coverage by model, from docs/coverage.json, a row per firmware
# image; fails if a Yes cell's file, section or list entry is missing,
# or a cell that is not a Yes has one, or the data links a page not in
# PAGES.  Needs only python3; .github/workflows/firmware.yml runs it too.
coverage:
	mkdir -p $(PAGES_DIR)
	python3 -I tools/coverage.py $(PAGES_DIR)/coverage.html $(PAGES:%=%.html)

# The SCPI trees side by side, as a page that filters them: their data
# from the images, kept in PAGES_DATA, not published, and the page
# rendered from it (tools/pages_matrix.py, which the matrix pages share).
scpi-models:
	mkdir -p $(PAGES_DIR) $(PAGES_DATA)
	$(CARGO) run -q -p smartclock-cli -- dump-scpi --models --json third_party/firmware/images/*.bin \
		> $(PAGES_DATA)/scpi-models.json
	python3 -I tools/scpi_models.py $(PAGES_DATA)/scpi-models.json $(PAGES_DIR)/scpi-models.html

# The images' pForth words side by side, as a page that filters them,
# the same way: their data from tools/firmware/pforth_words.py, which
# writes docs/firmware/pforth/*-words.md.  Needs uv, which installs the
# script's Capstone.
pforth-models:
	mkdir -p $(PAGES_DIR) $(PAGES_DATA)
	uv run -q tools/firmware/pforth_words.py --json > $(PAGES_DATA)/pforth-models.json
	python3 -I tools/pforth_models.py $(PAGES_DATA)/pforth-models.json $(PAGES_DIR)/pforth-models.html

# The page for owners, the defects one may meet and what to do, rendered
# from its document, docs/owners.md, by tools/markdown_page.py, which
# fails on a link or section that does not resolve.  Needs uv.
owners:
	mkdir -p $(PAGES_DIR)
	uv run -q tools/markdown_page.py --group firmware \
		--description "For someone who runs a SmartClock: the firmware defects an owner may meet, on which model and revision, what to do about each, and whether smartclock notices it." \
		docs/owners.md $(PAGES_DIR)/owners.html

# The 58501A prototype's page, rendered from its document,
# docs/firmware/58501a.md, the one source, by tools/markdown_page.py,
# its photos shown where the document first names them and copied
# beside it.  Unlisted: it stands apart from the production models, and
# fpga.html links it.  Fails on a link the generator cannot resolve, a
# photo the document never names, or no link to the forum thread the
# unit's files were posted to; and, before it renders, on a stale
# figure: it runs check-58501a-figures first, so the Pages build checks
# the document's figures.  Needs uv, which installs the script's markdown-it-py,
# and what check-58501a-figures needs.
58501a-prototype: check-58501a-figures
	mkdir -p $(PAGES_DIR)
	uv run -q tools/markdown_page.py --group firmware \
		--description "The HP 58501A, an early prototype relative of the 58503A: its photos, firmware image, FPGA pins and EEPROM, read from the files its owner contributed." \
		--photos docs/images/58501a-prototype \
		--require-link https://www.eevblog.com/forum/testgear/prototype-hpagilent-gps-based-refererence-clocks-generator/ \
		docs/firmware/58501a.md $(PAGES_DIR)/58501a-prototype.html

# The Z3809A prototype's page, from docs/firmware/z3809a.md, as the
# 58501A prototype's is: unlisted, its photos shown, and its figures
# checked first by check-z3809a-figures.  Needs uv and what
# check-z3809a-figures needs.
z3809a-prototype: check-z3809a-figures
	mkdir -p $(PAGES_DIR)
	uv run -q tools/markdown_page.py --group firmware \
		--description "The HP Z3809A, a prototype GPS measurements synchronization module of the SmartClock family: its photos, firmware image, FPGA pins and EEPROM, read from the owner's unit." \
		--photos docs/images/z3809a-prototype \
		docs/firmware/z3809a.md $(PAGES_DIR)/z3809a-prototype.html

$(HAND_PAGES):
	mkdir -p $(PAGES_DIR)
	python3 -I tools/pages_copy.py docs/pages/$@.html $(PAGES_DIR)

# The FPGA decoder, xc3000-decode, and the xc3000-tools installed with it,
# built at their pinned commit
# (docs/firmware/fpga-toolchain.md, "The decoder"); it needs cargo, git
# and, the first time, the network.
include tools/fpga/decoder.mk

# The figures docs/firmware/58501a.md quotes, recomputed from the
# 58501A prototype's image and EEPROM, its FPGA pins from tools/fpga/iobdump.py
# with that decoder, and its pForth words from smartclock-cli
# dump-pforth; and the SHA-256s third_party/NOTICE gives them.  Needs
# uv, git and cargo.  The 58501a-prototype page runs it first,
# so .github/workflows/pages.yml's build does.
.PHONY: check-58501a-figures
check-58501a-figures: $(DECODER_STAMP)
	$(decoder_verify)
	$(CARGO) build -q -p smartclock-cli
	uv run -q tools/firmware/figures_58501a.py --decoder $(DECODER) \
		--cli $(CARGO_TARGET_DIR)/debug/smartclock-cli

# The figures docs/firmware/z3809a.md quotes, recomputed as
# check-58501a-figures recomputes the 58501A prototype's, and its paths table
# and counts from tools/firmware/image_diff.py against the Z3801A 3543,
# and its FPGA's simulated figures from Icarus Verilog, a few minutes'
# run.  Needs uv, git, cargo, m68k-linux-gnu binutils and
# iverilog.  The z3809a-prototype page runs it first, so
# .github/workflows/pages.yml's build does.
.PHONY: check-z3809a-figures
check-z3809a-figures: $(DECODER_STAMP)
	$(decoder_verify)
	$(CARGO) build -q -p smartclock-cli
	uv run -q tools/firmware/figures_z3809a.py --decoder $(DECODER) \
		--tools $(XC3000_TOOLS) --cli $(CARGO_TARGET_DIR)/debug/smartclock-cli

# Each prototype's own checks (docs/firmware/58501a.md and z3809a.md,
# "The checks"), the quick ones first: its tables and lists against its
# image, and each routine of its hand-written C run beside the image's
# own.  check-58501a-prototype runs PROTOTYPE_JOBS routines at once.
# check-z3809a-prototype makes the prototype's analysis again in
# PROTOTYPE_WORK, emptied first.  They need uv and the m68k-linux-gnu gcc
# and binutils, and the Z3809A's cargo; none is part of ci, and
# .github/workflows/firmware.yml runs them where what they read changed
# (tools/ci/prototype-needed).  What they read of the Z3801A 3543 but its
# image is a frozen copy, prototype/frozen/, so that work on the
# production images changes neither.  freeze-prototypes takes the copy
# again, from FREEZE_COMMIT, makes the Z3809A's analysis again from it and
# shows what changed; docs/firmware/z3809a.md, "The frozen copy", gives
# what is left to do by hand.
PROTOTYPES := third_party/firmware/prototype
PROTOTYPE_JOBS ?= 1
PROTOTYPE_WORK = target/firmware/z3809a-prototype
FREEZE_COMMIT ?= HEAD
.PHONY: check-58501a-prototype check-z3809a-prototype freeze-prototypes
check-58501a-prototype:
	python3 -I $(PROTOTYPES)/58501a/tools/tables.py --check
	python3 -I $(PROTOTYPES)/58501a/tools/differences.py --check
	python3 -I $(PROTOTYPES)/58501a/tools/check_asm.py
	uv run -q $(PROTOTYPES)/58501a/tools/check_c.py --jobs $(PROTOTYPE_JOBS)

check-z3809a-prototype:
	python3 -I $(PROTOTYPES)/z3809a/coverage.py
	$(CARGO) build -q -p smartclock-cli
	rm -rf $(PROTOTYPE_WORK)
	mkdir -p $(PROTOTYPE_WORK)
	uv run -q $(PROTOTYPES)/z3809a/build.py --cli $(CARGO_TARGET_DIR)/debug/smartclock-cli \
		--work $(PROTOTYPE_WORK) --check
	uv run -q $(PROTOTYPES)/z3809a/check_rewritten.py
	uv run -q $(PROTOTYPES)/z3809a/check_modules.py

freeze-prototypes:
	python3 -I $(PROTOTYPES)/freeze.py $(FREEZE_COMMIT)
	$(CARGO) build -q -p smartclock-cli
	rm -rf $(PROTOTYPE_WORK)
	mkdir -p $(PROTOTYPE_WORK)
	uv run -q $(PROTOTYPES)/z3809a/build.py --cli $(CARGO_TARGET_DIR)/debug/smartclock-cli \
		--work $(PROTOTYPE_WORK)
	git --no-pager diff --stat -- $(PROTOTYPES)

# The FPGA explainer, $(PAGES_DIR)/fpga.html, for GitHub Pages
# (https://charlieh0tel.github.io/smartclock/fpga.html), not committed:
# rendered from the decodes, the references and the waveform figures,
# which it makes first (tools/fpga/Makefile, explainer).  Needs git,
# cargo and Icarus Verilog, not Yosys or pdftotext.
# The decodes fpga and fpga-detail read, made by one make after the
# decoder is built, so that under -j the pages never write them at once.
.PHONY: fpga-decodes
fpga-decodes: $(DECODER_STAMP)
	$(MAKE) -f tools/fpga/Makefile decodes

.PHONY: fpga
fpga: fpga-decodes
	mkdir -p $(PAGES_DIR)
	$(MAKE) -f tools/fpga/Makefile explainer EXPLAINER_PAGE=$(abspath $(PAGES_DIR))/fpga.html

# The FPGA designs' detailed diagrams, $(PAGES_DIR)/fpga-detail.html,
# for GitHub Pages (https://charlieh0tel.github.io/smartclock/fpga-detail.html),
# not committed: drawn from the decodes, which it makes first
# (tools/fpga/Makefile, detail).  Needs cargo and network access to
# github.com, as fpga does.
.PHONY: fpga-detail
fpga-detail: fpga-decodes
	mkdir -p $(PAGES_DIR)
	$(MAKE) -f tools/fpga/Makefile detail DETAIL_PAGE=$(abspath $(PAGES_DIR))/fpga-detail.html

# Fail if a published page, every one under PAGES_DIR, listed or not,
# scrolls sideways at desktop width, or at a phone's outside a box its
# generator marks data-scroll="x" to scroll on its own.  Needs
# Chrome; not part of ci, but the pages workflow runs the script on the
# site it builds.
check-pages: pages
	./tools/check-pages.sh $(PAGES_DIR)

# The firmware's checks and generated files, which
# third_party/firmware/Makefile runs, alone or from here by name, for
# IMAGE=... or every image: the C's format, the layouts, the
# decompiled C, each image's link from the hand-written C and assembly
# alone, the SCPI trees, the module, pForth and report figures, the
# table of each image's checks,
# the 58503A's and Z3801A's diffs against the Z3805A and the names
# seeded from them, the addresses their C cites from the Z3805A's,
# the function check's reading of the status
# register against its tests, every image's chip-select tables and the
# board files' attachments against them, the
# hand-written C's magic numbers and ROM pointers, the 58503A 3704's
# soft-float rounding, the Z3805A 3543B's C library routines run
# against C's, the loop's traces and
# its constants by model (docs/firmware/loop-constants.json) and where
# each image's G comes from (docs/firmware/loop-gain.json), the GPS
# engine's message fields against what the images read, use and send
# (docs/firmware/gps-fields.tsv), the
# images' shared C, rewritten/common/, the functions' names, none an
# image's, each export's "rewritten in" comments, sidecar and includes
# against the hand-written files and its sidecar's names and notes
# against the names files, without Ghidra (check-exports), and each
# export command and image's values in the documents against the
# command ghidra-export runs (check-ghidra-export), each
# hand-written file compiled alone after its export's
# declarations, and each image's export compiled the same at BASE, a
# git ref, origin/main by default, as at the working tree, but for
# names, symbol order and unused data removed or added, absorbed by
# padding or not, each proved,
# and that check's tests (check-unchanged-verdicts);
# rename-functions, which renames routines wherever their
# names live, RENAMES its arguments, and its tests; and,
# for one IMAGE, record-access, the accesses its code makes into a
# record, and report-link, what its link check finds missing.  They need
# an m68k gcc and binutils, clang, clang-format and uv; none is part of
# ci, and .github/workflows/firmware.yml runs the images' checks.
FIRMWARE_TARGETS = check-types format-c check-format-c check-decompiled check-alone check-link report-decompiled \
	scpi-tree check-scpi-tree handlers check-module-figures module-figures check-image-diff image-diff \
	check-seed-names seed-names check-rename-functions rename-functions check-comment-addresses check-common check-common-copies common-copies check-plain-names check-exports \
	check-pforth-words pforth-words check-figure-anchors check-report-figures report-figures \
	check-chip-selects chip-selects check-address-tables address-tables check-image-checks image-checks check-boards synthetic-eeprom check-magic-numbers magic-numbers check-rom-pointers check-loop-trace loop-trace \
	check-loop-constants loop-constants check-loop-gain loop-gain record-access report-link check-status-register check-boundaries \
	check-gps-fields gps-fields check-softfloat check-libc reported-images check-unchanged check-unchanged-verdicts check-ghidra-export
.PHONY: $(FIRMWARE_TARGETS)
$(FIRMWARE_TARGETS):
	$(MAKE) -C third_party/firmware $@

# Each image's export again with Ghidra (third_party/firmware/Makefile's
# ghidra-export), and that export compared with the committed one
# (check-export-drift), GHIDRA and PROJECT given from here made
# absolute, the sub-make running in third_party/firmware.
.PHONY: ghidra-export check-export-drift
ghidra-export check-export-drift:
	$(MAKE) -C third_party/firmware $@ GHIDRA="$(abspath $(GHIDRA))" PROJECT="$(abspath $(PROJECT))"

# smartclock-emu on its default core, mc683xx: clippy and every test,
# the boots of the Z3805A 3543B, the 58503A 3704 and the Z3801A 3543
# among them.  `make emulate` runs the Z3805A's image, the host port on
# the terminal; HOST=ADDR serves it over TCP instead (docs/emulator.md).
# EMULATOR_PROFILE names the cargo profile the tests build in: dev by
# default, `checked` (Cargo.toml) in firmware.yml, optimized with the
# debug assertions and overflow checks kept.
#
# emulator-unicorn is the same with Unicorn, the frozen development
# core, too, and the peripheral checks across the two; not CI's.
# Unicorn needs cmake and libclang, and ninja if found; where libclang has no headers of its own,
# BINDGEN_EXTRA_CLANG_ARGS takes gcc's.
EMULATOR = $(CARGO) $(1) -p smartclock-emu $(2)
EMULATOR_UNICORN = --features unicorn
EMULATOR_PROFILE ?= dev
# smartclock-cli in the tests' profile, beside the emulator's binary,
# for tests/passthrough.rs, which runs it.
EMULATOR_CLI = $(CARGO) build -p smartclock-cli --profile $(EMULATOR_PROFILE)
EMULATOR_EEPROM ?= target/smartclock-emu/z3805a-3625A01487-eeprom.bin
BINDGEN_EXTRA_CLANG_ARGS ?= -I$(shell gcc -print-file-name=include)
export BINDGEN_EXTRA_CLANG_ARGS
.PHONY: emulator emulator-unicorn emulator-slow emulator-wasm emulate emulator-tools
# What Unicorn's build needs, checked before cargo starts it: cmake and
# libclang; ninja is used when found, cmake's Makefiles when not.
# libclang is found where any one of these names it: LIBCLANG_PATH, the
# file or its directory, as bindgen takes it; an LLVM's own lib; or a
# distribution's library directories.
LIBCLANG_GLOBS = $${LIBCLANG_PATH:+$$LIBCLANG_PATH $$LIBCLANG_PATH/libclang*.so*} \
	/usr/lib/llvm-*/lib/libclang*.so* /usr/lib/*-linux-gnu/libclang*.so* \
	/usr/lib64/libclang*.so* /usr/lib64/llvm*/libclang*.so*
emulator-tools:
	@command -v cmake >/dev/null || \
	    { echo "smartclock-emu's unicorn feature needs cmake (docs/emulator.md)" >&2; exit 2; }
	@for found in $(LIBCLANG_GLOBS); do test -f "$$found" && exit 0; done; \
	    echo "smartclock-emu's unicorn feature needs libclang (docs/emulator.md)" >&2; exit 2

emulator:
	$(call EMULATOR,clippy) --all-targets -- -D warnings
	$(EMULATOR_CLI)
	$(call EMULATOR,test) --profile $(EMULATOR_PROFILE)

emulator-unicorn: emulator-tools
	$(call EMULATOR,clippy,$(EMULATOR_UNICORN)) --all-targets -- -D warnings
	$(EMULATOR_CLI)
	$(call EMULATOR,test,$(EMULATOR_UNICORN)) --profile $(EMULATOR_PROFILE)

# The emulator's tests too slow for every `cargo test`, ignored there:
# the temporary holdovers, 520 s of board time each (docs/emulator.md,
# "The oscillator the EEPROM describes"), the 58503A's reactions to the
# synthetic sky's changes, up to 700 s ("Changes to the sky"), the
# faults a locked loop is given ("The faults"), the 58503A's survey
# under position noise, 700 s twice ("Position noise"), `smartclock-cli
# passthrough` end to end on the Z3801A, the two Z3805A images and the
# Z3816A ("Passthrough"), its `restore-settings` on those and the
# Z3815A ("Settings restored"), each board's fast-forward to its lock
# ("Fast-forward"), and a 58503A saved locked and restored
# ("Snapshots").  firmware.yml's emulator job runs them in the
# checked profile, as it runs the rest.
emulator-slow:
	$(EMULATOR_CLI)
	$(call EMULATOR,test) --profile $(EMULATOR_PROFILE) --test temporary_holdover --test held_for_good --test gps_changes --test faults --test position_noise --test passthrough --test restore_settings -- --ignored
	$(call EMULATOR,test) --profile $(EMULATOR_PROFILE) --lib -- --ignored --nocapture mc683xx::fast_forward_tests mc683xx::snapshot_tests

# The emulator's library, the board's side, compiled for the browser's
# target, wasm32-unknown-unknown, on its default core: checked, not
# built or run, so that nothing it needs leaves it unable to; and the
# browser's build's crate, smartclock-emu-web, linted there.  The
# binary, the command line's host, is native alone.  The target is
# rustup's (`rustup target add wasm32-unknown-unknown`); firmware.yml's
# `emulator-wasm` job adds it.  Its warnings fail it, as clippy's do.
WASM_TARGET := wasm32-unknown-unknown
emulator-wasm:
	RUSTFLAGS="-D warnings" $(call EMULATOR,check) --lib --target $(WASM_TARGET)
	$(CARGO) clippy --locked --target $(WASM_TARGET) -p smartclock-emu-web -- -D warnings

# The emulator in a browser, the 58503A's (docs/emulator.md, "In a
# browser"): a static directory, $(EMULATOR_WEB_DIR), which `make pages`
# publishes as emulator.html.  smartclock-emu-web built for wasm32-unknown-unknown
# (--locked, release) and bound by the wasm-bindgen CLI at the crate's
# exact wasm-bindgen version, `--target web`, without wasm-opt, into
# pkg/ with its Node entry; the panel page's files, its index the
# page's own with host.js before its scripts and the site's head tags;
# and the board file, the
# image and the EEPROM's dump at their paths in the repository.  Needs
# the wasm32 target and WASM_BINDGEN, a wasm-bindgen of that version
# (tools/install-wasm-bindgen.sh installs one).  Serve the directory and
# open its index.html.
#
# test-emulator-web boots it in Node (crates/smartclock-emu-web/tests/
# node.test.mjs) and in headless Chromium, the browser tests'
# Playwright (emulator-web.spec.mjs); it needs `make web-deps` once.
WASM_BINDGEN ?= wasm-bindgen
EMULATOR_WEB_CRATE := crates/smartclock-emu-web
EMULATOR_WEB_DIR = $(CARGO_TARGET_DIR)/emulator-web
EMULATOR_WEB_MODULE = $(CARGO_TARGET_DIR)/$(WASM_TARGET)/release/smartclock_emu_web.wasm
EMULATOR_WEB_PAGE := crates/smartclock-emu/src/panel/page
EMULATOR_WEB_IMAGES := third_party/firmware/images
EMULATOR_WEB_FILES := boards/58503a.toml $(EMULATOR_WEB_IMAGES)/58503a-3704.bin \
	$(EMULATOR_WEB_IMAGES)/eeprom/58503a-3710A01056-eeprom.bin
EMULATOR_WEB_HEAD := <title>58503A in the Browser</title>\n<meta name="description" content="The HP 58503A 3704 firmware booted on an emulated board in the browser, on WebAssembly: the front panel, a console on the host port and simulation controls, nothing installed.">\n<meta name="smartclock-group" content="emulation">
EMULATOR_WEB_INTRO := <p>The 58503A 3704 firmware, emulated in this page.  The image and EEPROM are from the bench unit (<a href="https://github.com/charlieh0tel/smartclock/blob/main/docs/emulator.md\#in-a-browser">about</a>).  The page shows the power-up at real time, then fast-forwards to the lock, the GPS Lock lamp lit, and goes on in real time; choose a speed to take over.  Locked, the firmware still shows STABILIZING on its Status key for hours before 10MHZ STABLE, as a real 58503A does (<a href="https://charlieh0tel.github.io/smartclock/loop.html\#what-the-receiver-shows">why</a>).</p>
.PHONY: emulator-web test-emulator-web
emulator-web:
	$(CARGO) build --locked --release --target $(WASM_TARGET) -p smartclock-emu-web
	rm -rf $(EMULATOR_WEB_DIR)
	$(WASM_BINDGEN) --target web --remove-name-section --out-name smartclock_emu_web \
		--out-dir $(EMULATOR_WEB_DIR)/pkg $(EMULATOR_WEB_MODULE)
	cp $(EMULATOR_WEB_CRATE)/web/node.mjs $(EMULATOR_WEB_DIR)/pkg/
	cp $(EMULATOR_WEB_PAGE)/panel.css $(EMULATOR_WEB_PAGE)/panel.js $(EMULATOR_WEB_PAGE)/drawings.js \
		$(EMULATOR_WEB_CRATE)/web/host.js $(EMULATOR_WEB_CRATE)/web/loader.mjs \
		$(EMULATOR_WEB_CRATE)/web/speed.mjs $(EMULATOR_WEB_DIR)/
	sed -e 's|<script src="drawings.js"></script>|<script src="host.js"></script>\n&|' \
		-e 's|<title>SmartClock Panel</title>|$(EMULATOR_WEB_HEAD)|' \
		-e 's|^<main>$$|&\n$(EMULATOR_WEB_INTRO)|' \
		$(EMULATOR_WEB_PAGE)/panel.html > $(EMULATOR_WEB_DIR)/index.html
	grep -q 'host.js' $(EMULATOR_WEB_DIR)/index.html
	for file in $(EMULATOR_WEB_FILES); do \
		mkdir -p $(EMULATOR_WEB_DIR)/$$(dirname $$file) && cp $$file $(EMULATOR_WEB_DIR)/$$file; \
	done

test-emulator-web: emulator-web
	EMULATOR_WEB=$(abspath $(EMULATOR_WEB_DIR)) node --test $(EMULATOR_WEB_CRATE)/tests/node.test.mjs
	cd $(WEB_TESTS) && EMULATOR_WEB=$(abspath $(EMULATOR_WEB_DIR)) npm run test-emulator-web

# The LCA model's speed, the FPGA's bitstream executed, every edge of
# the 10 MHz clocked (docs/emulator/fpga-codegen.md, "Performance"):
# the netlist alone over a second; the Z3805A's boot on it and on the
# hand model, natively, over the same ten seconds of the board from
# just past the configuration, the synthetic GPS engine on; and those
# in the browser's module, in Node, which runs the engine too.  Each prints its times, a measure, not a check; none is quoted
# in a doc.  Optimized, as the browser's build is, so minutes.
.PHONY: bench-lca
bench-lca: emulator-web
	$(call EMULATOR,test) --release --lib fpga::tests::the_netlists_1_pps_comes_as_the_hand_models_does -- --ignored --nocapture
	$(call EMULATOR,test) --release --test boot_lca the_lca_models_speed -- --ignored --nocapture
	EMULATOR_WEB=$(abspath $(EMULATOR_WEB_DIR)) REPOSITORY=$(CURDIR) node $(EMULATOR_WEB_CRATE)/tests/lca-speed.mjs

emulate:
	$(call EMULATOR,run) -- third_party/firmware/images/z3805a-3543b.bin \
		--eeprom $(EMULATOR_EEPROM) \
		--eeprom-dump third_party/firmware/images/eeprom/z3805a-3625A01487-eeprom.bin \
		$(if $(HOST),--host $(HOST))

# The 58503A's flash programmer and the EEPROM tool over BDM
# (tools/bdm/README.md): bdm-routine assembles the CPU32 routines into
# target/bdm, with their symbols and listings; test-bdm tests the pod
# adapter against a stand-in for the pod's module, then assembles the
# routines and runs them, and the hosts that drive them, on mc683xx's
# MC68331 with a model of the board's flash, and with mc683xx's stock
# AT28C64B.  They need the m68k binutils and uv; neither is part of ci.
# test-bdm-emulator holds the EEPROM tool to HP's firmware: an EEPROM
# the 58503A's and the Z3801A's firmware wrote in smartclock-emu, written
# and read back by the tool on the model, booted again; it builds the
# emulator, and needs what test-bdm needs, so it is not part of ci either.
.PHONY: bdm-routine test-bdm test-bdm-emulator
bdm-routine:
	python3 -I tools/bdm/build_routine.py

test-bdm:
	python3 -I tools/bdm/test_pod_target.py
	uv run -q tools/bdm/test_flash.py
	uv run -q tools/bdm/test_eeprom.py

test-bdm-emulator:
	$(CARGO) build --release -p smartclock-emu
	uv run -q tools/bdm/test_eeprom_emulator.py --emulator $(CARGO_TARGET_DIR)/release/smartclock-emu

# smartclock-cli passthrough's relay, a CPU32 word the CLI defines in
# the pForth console: relay-code assembles relay.s into the relay.bin
# the CLI embeds, and check-relay fails unless they agree.  They need
# the m68k binutils, which are not part of ci;
# .github/workflows/firmware.yml runs check-relay.
RELAY_SOURCE := crates/smartclock-cli/src/passthrough/relay
RELAY_BUILD := target/relay
.PHONY: relay-code check-relay
$(RELAY_BUILD)/relay.bin: $(RELAY_SOURCE).s
	mkdir -p $(RELAY_BUILD)
	m68k-linux-gnu-as -mcpu=cpu32 -o $(RELAY_BUILD)/relay.o $<
	m68k-linux-gnu-objcopy -O binary -j .text $(RELAY_BUILD)/relay.o $@

relay-code: $(RELAY_BUILD)/relay.bin
	cp $< $(RELAY_SOURCE).bin

check-relay: $(RELAY_BUILD)/relay.bin
	cmp $< $(RELAY_SOURCE).bin

clean:
	$(CARGO) clean

# The crates carrying [package.metadata.deb]: smartclock-cli makes
# smartclock-utils, the tools, and smartclockd makes smartclockmon, the
# monitoring stack, which requires smartclock-utils of its own version.
DEB_CRATES := smartclock-cli smartclockd
DEB_MANIFESTS := $(DEB_CRATES:%=crates/%/Cargo.toml)

# Requires cargo-deb: cargo install cargo-deb
# Each package carries binaries of several crates, so build the whole
# workspace first and package without rebuilding.  cargo-deb warns that
# the asset paths are not under target/release/ and so will not be
# built; that is the point, --no-build means they are already there.
deb:
	$(CARGO) build --release --workspace
# -q keeps the output to the artifact paths.  A snapshot gets its own
# version, and its relations retargeted to it; a build on a release tag
# gets cargo-deb's x.y.z-1 (RELEASING.md, "Versions").
	@v=$$($(CARGO_TARGET_DIR)/release/smartclockd --version | awk '{print $$2}'); \
	for crate in $(DEB_CRATES); do \
	  case "$$v" in \
	    *~git*) deb=$$($(CARGO) deb -p $$crate --no-build -q --deb-version "$$v") && \
	            ./packaging/retarget-deb.sh "$$deb" "$(CARGO_VERSION)-1" "$$v" && \
	            echo "$$deb" ;; \
	    *)      $(CARGO) deb -p $$crate --no-build -q ;; \
	  esac || exit 1; \
	done

# Make a release's two commits (RELEASING.md, "Cutting a release").
# Refuses a dirty tree, since the release commit would not hold what was
# built, a version already tagged, and a Cargo.lock with an advisory,
# which the tag's build would refuse after the pull request had merged.
CARGO_VERSION = $(shell sed -n '0,/^version = "\(.*\)"/s//\1/p' Cargo.toml)
VERSION ?= $(CARGO_VERSION)
# The version development continues on once VERSION is released.
NEXT_VERSION = $(shell echo "$(VERSION)" | awk -F. '{printf "%d.%d.%d", $$1, $$2, $$3 + 1}')

release:
	@test -n "$(VERSION)" || { echo "cannot read a version from Cargo.toml" >&2; exit 2; }
	@echo "$(VERSION)" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$$' || \
	    { echo "VERSION must be x.y.z, not $(VERSION)" >&2; exit 2; }
	@test "$(VERSION)" = "$(CARGO_VERSION)" || \
	    { echo "VERSION $(VERSION) is not the $(CARGO_VERSION) in Cargo.toml" >&2; exit 2; }
	@echo "releasing $(VERSION), the version Cargo.toml already names"
	@test -z "$$(git status --porcelain)" || { echo "the tree is dirty" >&2; exit 2; }
	@git rev-parse -q --verify "refs/tags/v$(VERSION)" >/dev/null && \
	    { echo "v$(VERSION) already exists" >&2; exit 2; } || true
	@$(CARGO) audit --version >/dev/null 2>&1 || \
	    { echo "make release audits Cargo.lock and needs cargo-audit: cargo install cargo-audit --locked" >&2; exit 2; }
	$(CARGO) audit
	sed -i '0,/^version = ".*"/s//version = "$(VERSION)"/' Cargo.toml
	printf '%s\n\n  * \n\n -- %s  %s\n\n%s' \
	    'smartclockmon ($(VERSION)-1) unstable; urgency=low' \
	    'Christopher Hoover <ch@murgatroid.com>' \
	    "$$(date -R)" \
	    "$$(cat packaging/debian/changelog)" > packaging/debian/changelog.new
	mv packaging/debian/changelog.new packaging/debian/changelog
	$$EDITOR packaging/debian/changelog
	$(CARGO) build --workspace
	git add Cargo.toml Cargo.lock packaging/debian/changelog
	git commit -m "Release $(VERSION)"
# Open the next patch version at once, the packages' relations with it
# (RELEASING.md, "Versions").
	sed -i '0,/^version = ".*"/s//version = "$(NEXT_VERSION)"/' Cargo.toml
	sed -i 's/(\(=\|<<\) $(subst .,\.,$(VERSION))-1)/(\1 $(NEXT_VERSION)-1)/' $(DEB_MANIFESTS)
	$(CARGO) build --workspace
	git add Cargo.toml Cargo.lock $(DEB_MANIFESTS)
	git commit -m "Open $(NEXT_VERSION) for development"
	@echo
	@echo "Committed Release $(VERSION) and Open $(NEXT_VERSION) for development."
	@echo "Open a pull request with both; once it is merged, tag main's"
	@echo "Release $(VERSION) commit v$(VERSION) and push the tag with"
	@echo "make release-tag (RELEASING.md, \"Cutting a release\")."

# Tag main's merged "Release x.y.z" commit and push the tag, after
# checking it (packaging/release-tag.sh; RELEASING.md, "Cutting a
# release").  It tags the newest changelog entry on origin/main, since
# main's Cargo.toml already names the next patch; a VERSION given must
# be that one.
release-tag:
	CARGO='$(CARGO)' ./packaging/release-tag.sh $(if $(filter command line environment,$(origin VERSION)),'$(VERSION)')

# release-tag.sh's refusals and its push, against throwaway repositories
# and a stand-in cargo audit (packaging/test-release-tag.sh); ci.yml
# runs it.
test-release-tag:
	./packaging/test-release-tag.sh

# The GitHub release's notes, as the release workflow sets them from the
# newest changelog entry; for checking before a tag is pushed.
release-notes:
	@./packaging/release-notes.sh

install-service:
	install -m 0644 packaging/systemd/smartclockd@.service /etc/systemd/system/
	install -m 0644 -b packaging/systemd/smartclockd.default /etc/default/smartclockd
	systemctl daemon-reload
