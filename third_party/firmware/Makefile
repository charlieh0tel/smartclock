# The firmware's checks and generated files, run from here alone or
# delegated by name from the top Makefile:
#
#     make -C third_party/firmware TARGET [IMAGE=z3805a-3543b]
#
# A target of an image's runs for IMAGE, or without it for every image
# with an analysis/IMAGE/ folder (check-link and report-decompiled for
# REPORTED_IMAGES alone, below; README.md, and PLAN.md, "Firmware
# layout").  Needs an m68k gcc and binutils, clang-format and uv; none
# is part of `make ci`, and .github/workflows/firmware.yml runs the
# images' checks.

# The repository's root, from which every path is written.
ROOT ?= ../..
FIRMWARE = $(ROOT)/third_party/firmware
# The tree by kind: the vendor's images, Ghidra's exports, our C, and
# what we learned about each image (README.md).
IMAGES_FOLDER = $(FIRMWARE)/images
DECOMPILED_FOLDER = $(FIRMWARE)/decompiled
REWRITTEN_FOLDER = $(FIRMWARE)/rewritten
ANALYSIS_FOLDER = $(FIRMWARE)/analysis

# bash, so that a pipeline fails when any command in it does: the
# function check's report through tee, a generated tree through
# clang-format.
SHELL = /bin/bash
.SHELLFLAGS = -o pipefail -c

CARGO ?= cargo
CLANG ?= clang
CLANG_FORMAT ?= clang-format
M68K_CC ?= m68k-linux-gnu-gcc

# The images analyzed: each one with a names file.
IMAGES = $(patsubst $(ANALYSIS_FOLDER)/%/names.tsv,%,$(wildcard $(ANALYSIS_FOLDER)/*/names.tsv))
# The image docs/firmware/modules.md and docs/firmware/rewrite.md's
# figures describe.
DOCUMENTED_IMAGE = z3805a-3543b

# The images with an export, decompiled/IMAGE/IMAGE.c, and rewritten C:
# the ones the export's and the SCPI tree's targets can run for.  An
# image only seeded so far (names, types) has neither.
EXPORTED_IMAGES = $(foreach image,$(IMAGES),$(if $(wildcard $(DECOMPILED_FOLDER)/$(image)/$(image).c),$(image)))

# The targets run for each image: those that need only its names and
# types, and those that need its export too; and the link and function
# checks, which without IMAGE run for REPORTED_IMAGES, the images whose
# figures the documents quote (an image whose C is not yet all
# hand-written has its function check alone: UNFINISHED_IMAGES, below).
NAMED_TARGETS = check-types handlers scpi-tree
EXPORTED_TARGETS = check-decompiled check-alone check-scpi-tree check-magic-numbers magic-numbers check-rom-pointers
IMAGE_TARGETS = $(NAMED_TARGETS) $(EXPORTED_TARGETS) check-link report-decompiled
# The queries run for one image, which IMAGE names.
QUERY_TARGETS = record-access report-link
# The rest, run once.
TARGETS = format-c check-format-c check-module-figures module-figures check-image-diff image-diff \
	check-comment-addresses check-common check-common-copies common-copies check-plain-names check-exports \
	check-seed-names seed-names check-rename-functions rename-functions \
	check-pforth-words pforth-words check-figure-anchors check-report-figures report-figures \
	check-chip-selects chip-selects check-address-tables address-tables check-image-checks image-checks check-boards synthetic-eeprom check-loop-trace loop-trace check-loop-constants loop-constants \
	check-loop-gain loop-gain check-status-register check-boundaries check-gps-fields gps-fields check-softfloat check-libc reported-images \
	check-unchanged check-unchanged-verdicts check-ghidra-export ghidra-export check-export-drift

# Where an image's checks keep what they make.
work = $(ROOT)/target/firmware/$(1)

.PHONY: help $(IMAGE_TARGETS) $(QUERY_TARGETS) $(TARGETS)

# Without a target, the targets; none is run by default, since format-c
# rewrites files and the checks take minutes.
help:
	@echo "make -C third_party/firmware TARGET [IMAGE=...], images: $(IMAGES)"
	@echo "each image's: $(IMAGE_TARGETS)"
	@echo "one image's, IMAGE given: $(QUERY_TARGETS)"
	@echo "once: $(TARGETS)"

# The project's own C, in .clang-format's style: include/'s headers and
# rewritten/'s C, each image's and the images' shared common/, and the
# folders under each (an image's types/ holds its type header and layout
# check).
C_SOURCES = $(wildcard $(FIRMWARE)/include/*.[ch] $(REWRITTEN_FOLDER)/*/*.[ch] \
	$(REWRITTEN_FOLDER)/*/*/*.[ch])
format-c:
	$(CLANG_FORMAT) -i $(C_SOURCES)

check-format-c:
	$(CLANG_FORMAT) --dry-run -Werror $(C_SOURCES)

# Fail if a figure in docs/firmware/modules.md -- a module's or layer's
# functions, a function's callers or calls, the calls the wrong way --
# is not what the image's modules.tsv and the exported C's direct calls
# give; module-figures rewrites them.
check-module-figures:
	python3 -I $(ROOT)/tools/firmware/module_figures.py --image $(DOCUMENTED_IMAGE)

module-figures:
	python3 -I $(ROOT)/tools/firmware/module_figures.py --image $(DOCUMENTED_IMAGE) --write

# What tools/firmware/image_diff.py matches of a base image's named
# functions and labels in another image: each TSV of IMAGE_DIFFS,
# IMAGE:BASE, is docs/firmware/diff/IMAGE-vs-BASE.tsv, from the base's
# names, modules, sidecar and handlers and the other's handlers.  The
# seeded images, SEEDED_IMAGES, each from DIFF_BASE_IMAGE, have their
# names seeded from the same matches (seed-names); the Z3815A's diff
# against the Z3805A is the comparison docs/firmware/z3815a-4010.md
# reads.  The Z3801A's is docs/firmware/z3801a-3543.md's.  The Z3817A's
# against the 58503A, the base it was not seeded from, is the comparison
# docs/firmware/z3817a-3752.md reads; its diff against the Z3805A, the
# base common/ came from, is the one check-common reads, the
# Z3817A's export including common/.  The Z3816A's against the
# Z3815A, its second base, is docs/firmware/z3816a-4001.md's, and against
# the Z3805A the one check-common and report-link read
# (docs/firmware/rewrite.md, "Shared C").  image-diff rewrites the
# TSVs, docs/firmware/58503a-3704.md's, z3815a-4010.md's,
# z3817a-3752.md's and z3816a-4001.md's figures and, through
# seed-names, each seeded image's names;
# check-image-diff fails if any is not what the images give, and if
# base_figures.py fails its own tests.  Each
# TSV's counts by status and module go to the image's work folder, as
# image-diff-vs-BASE.err.
SEEDED_IMAGES = 58503a-3704 z3815a-4010 z3801a-3543 z3817a-3752 z3816a-4001
DIFF_BASE_58503a-3704 = z3805a-3543b
DIFF_BASE_z3815a-4010 = 58503a-3704
DIFF_BASE_z3801a-3543 = z3805a-3543b
DIFF_BASE_z3817a-3752 = z3815a-4010
DIFF_BASE_z3816a-4001 = 58503a-3704
IMAGE_DIFFS = $(foreach image,$(SEEDED_IMAGES),$(image):$(DIFF_BASE_$(image))) z3815a-4010:z3805a-3543b \
	z3817a-3752:58503a-3704 z3817a-3752:z3805a-3543b z3816a-4001:z3815a-4010 z3816a-4001:z3805a-3543b
# The diffs run with image_diff's --callee-ties, as their ports seed
# (tools/firmware/seed_names.py's Port.callee_ties).
CALLEE_TIES_DIFFS = z3817a-3752:z3815a-4010
# The 58503B 1.01.04's, seeded from the Z3817A, and its diffs against
# the Z3816A, its second base, and the 58503A, the candidates
# docs/firmware/58503b-1.01.04.md reads, and against the Z3805A, the
# base common/ came from, the one check-common and report-link read
# (docs/firmware/rewrite.md, "Shared C").
SEEDED_IMAGES += 58503b-1.01.04
DIFF_BASE_58503b-1.01.04 = z3817a-3752
IMAGE_DIFFS += 58503b-1.01.04:z3816a-4001 58503b-1.01.04:58503a-3704 58503b-1.01.04:z3805a-3543b
# The Z3805A 1.01.03's, seeded from the 58503B, and its diffs against
# the Z3815A, its second base, and the Z3805A 3543B, whose installer and
# layout it shares, the candidates docs/firmware/z3805a-1.01.03.md reads.
SEEDED_IMAGES += z3805a-1.01.03
DIFF_BASE_z3805a-1.01.03 = 58503b-1.01.04
IMAGE_DIFFS += z3805a-1.01.03:z3815a-4010 z3805a-1.01.03:z3805a-3543b
diff_image = $(word 1,$(subst :, ,$(1)))
diff_base = $(word 2,$(subst :, ,$(1)))
# The images IMAGE_DIFFS diffs against a base, each once: those
# check-image-diff holds, a base alone not among them.
DIFFED_IMAGES = $(sort $(foreach diff,$(IMAGE_DIFFS),$(call diff_image,$(diff))))
image_diff_tsv = $(ROOT)/docs/firmware/diff/$(call diff_image,$(1))-vs-$(call diff_base,$(1)).tsv
image_diff_work = $(call work,$(call diff_image,$(1)))/image-diff-vs-$(call diff_base,$(1))
image_diff_run = mkdir -p $(call work,$(call diff_image,$(1))) && python3 -I $(ROOT)/tools/firmware/image_diff.py \
	--functions $(DECOMPILED_FOLDER)/$(call diff_base,$(1))/$(call diff_base,$(1)).conventions.jsonl \
	--names $(ANALYSIS_FOLDER)/$(call diff_base,$(1))/names.tsv --modules $(ANALYSIS_FOLDER)/$(call diff_base,$(1))/modules.tsv \
	--handlers $(ANALYSIS_FOLDER)/$(call diff_base,$(1))/handlers.txt $(ANALYSIS_FOLDER)/$(call diff_image,$(1))/handlers.txt \
	--installer $(if $(filter $(1),$(CALLEE_TIES_DIFFS)),--callee-ties) \
	$(IMAGES_FOLDER)/$(call diff_base,$(1)).bin $(IMAGES_FOLDER)/$(call diff_image,$(1)).bin \
	> $(call image_diff_work,$(1)).tsv 2> $(call image_diff_work,$(1)).err
# The diff whose figures docs/firmware/58503a-3704.md gives
# (tools/firmware/diff_figures.py).
FIGURES_DIFF = 58503a-3704:z3805a-3543b
DIFF_FIGURES = python3 -I $(ROOT)/tools/firmware/diff_figures.py $(call image_diff_tsv,$(FIGURES_DIFF)) \
	--functions $(DECOMPILED_FOLDER)/$(call diff_base,$(FIGURES_DIFF))/$(call diff_base,$(FIGURES_DIFF)).conventions.jsonl

# The candidate bases' tables the image documents give
# (tools/firmware/base_figures.py): docs/firmware/z3801a-3543.md's,
# docs/firmware/z3815a-4010.md's, docs/firmware/z3817a-3752.md's,
# docs/firmware/z3816a-4001.md's, docs/firmware/58503b-1.01.04.md's and
# docs/firmware/z3805a-1.01.03.md's.
BASE_FIGURES = python3 -I $(ROOT)/tools/firmware/base_figures.py

image-diff: seed-names
	$(foreach diff,$(IMAGE_DIFFS),$(call image_diff_run,$(diff)) && \
		cp $(call image_diff_work,$(diff)).tsv $(call image_diff_tsv,$(diff)) &&) true
	$(DIFF_FIGURES) --write
	$(BASE_FIGURES) --write

check-image-diff: check-seed-names
	python3 $(ROOT)/tools/firmware/test_base_figures.py
	python3 $(ROOT)/tools/firmware/test_image_diff.py
	$(foreach diff,$(IMAGE_DIFFS),$(call image_diff_run,$(diff)) && \
		diff -u $(call image_diff_tsv,$(diff)) $(call image_diff_work,$(diff)).tsv &&) true
	$(DIFF_FIGURES)
	$(BASE_FIGURES)

# Fail if an address a seeded image's hand-written C cites in a comment
# is one its base's C, which it was copied from, cites too and is not
# the image's own: not in the function the comment is in or comes
# before, nor in a function or label the comment names, nor holding the
# same bytes or label in both images (tools/firmware/comment_addresses.py).
# A seeded image with no export yet has no hand-written C to check.
COMMENT_ADDRESS_IMAGES = $(filter $(EXPORTED_IMAGES),$(SEEDED_IMAGES))
check-comment-addresses:
	$(foreach image,$(COMMENT_ADDRESS_IMAGES),python3 -I $(ROOT)/tools/firmware/comment_addresses.py \
		--image $(image) --base $(DIFF_BASE_$(image)) &&) true

# Rename firmware routines wherever their names live, RENAMES the
# arguments of tools/firmware/rename_functions.py: [--dry-run] [--check]
# and a TSV of renames or IMAGE OLD NEW triples; check-rename-functions
# fails if the tool fails its own tests.
rename-functions:
	python3 -I $(ROOT)/tools/firmware/rename_functions.py $(RENAMES)

check-rename-functions:
	python3 $(ROOT)/tools/firmware/test_rename_functions.py

# Fail if the hand-written C or a names file names a function with an
# image's suffix, as _58503a, rather than for what it does
# (tools/firmware/plain_names.py).
check-plain-names:
	python3 -I $(ROOT)/tools/firmware/plain_names.py

# Fail if an image's export, its C or its sidecar, is not what a fresh
# export would give of the hand-written files it includes: a
# function's "rewritten in" comment or sidecar "rewritten" not naming
# the file that defines it, the two apart, an include of a file gone, a
# blank line the exporter would not print between its includes, or a
# sidecar name or note not the names files' (tools/firmware/export_check.py,
# its tests first).  Needs no Ghidra.
check-exports:
	python3 $(ROOT)/tools/firmware/test_export_check.py
	python3 -I $(ROOT)/tools/firmware/export_check.py

# Export IMAGE, or without it every exported image, with Ghidra, by the
# command rewrite.md gives and each image's values in its document
# (tools/firmware/ghidra_export.py):
# GHIDRA the Ghidra install and PROJECT a new or empty directory,
# outside the repository or in a directory of it git ignores, with no
# path element starting with '.', which it refuses otherwise, for each
# image's project and log, JOBS images at once.  Fails, printing them, on a script's error or any other failing
# line of a log.  Not in CI, which has no Ghidra.  check-ghidra-export
# fails if the tool fails its own tests, or if the export command or an
# image's values are missing, out of place or not in their form.
JOBS ?= 1
ghidra-export:
	python3 -I $(ROOT)/tools/firmware/ghidra_export.py --ghidra "$(GHIDRA)" --project "$(PROJECT)" \
		--jobs $(JOBS) $(IMAGE)

check-ghidra-export:
	python3 $(ROOT)/tools/firmware/test_ghidra_export.py
	python3 -I $(ROOT)/tools/firmware/ghidra_export.py --check

# Fail if IMAGE's committed export, or without it any image's, is not
# what ghidra-export, under the same GHIDRA, PROJECT and JOBS, gives
# now.  The exporter writes in place, and its includes are relative to
# the export's own folder, so the check exports into the work tree and
# compares with git, refusing to start while the exports differ from
# HEAD; it leaves a fresh export that differs in the tree, for git diff
# to show and git checkout to undo.  Not in CI, which has no Ghidra.
EXPORT_PATHS = third_party/firmware/decompiled/$(IMAGE)
check-export-drift:
	@test -z "$$(git -C $(ROOT) status --porcelain -- $(EXPORT_PATHS))" \
		|| { echo "$(EXPORT_PATHS) differs from HEAD; commit or restore it first" >&2; exit 1; }
	$(MAKE) ghidra-export
	git -C $(ROOT) diff --stat --exit-code -- $(EXPORT_PATHS)

# Fail if C in rewritten/common/, which every image whose export includes it
# compiles as its own, is not what docs/firmware/rewrite.md's "Shared C"
# lets be shared: the same code, calling the routines its C names, and
# the same data in each, and no address (tools/firmware/common_check.py);
# or if the check-layout.c of a seeded
# image sharing common/, which rule 2 compares, asserts a layout at its base's addresses rather
# than its own (tools/firmware/layout_addresses.py).  Its tests first.
check-common:
	python3 $(ROOT)/tools/firmware/test_common_check.py
	python3 -I $(ROOT)/tools/firmware/layout_addresses.py
	python3 -I $(ROOT)/tools/firmware/common_check.py

# docs/firmware/common-copies.tsv, the functions two or more images' own
# C defines, candidates for common/, and the figures docs/firmware/
# rewrite.md gives of it (common_check.py --copies, which check-common
# runs too); common-copies rewrites them.
check-common-copies:
	python3 -I $(ROOT)/tools/firmware/common_check.py --copies

common-copies:
	python3 -I $(ROOT)/tools/firmware/common_check.py --copies --write

# Each seeded image's analysis/IMAGE/names.tsv and modules.tsv, seeded from its base's
# by the same matches (tools/firmware/seed_names.py; the names file's
# header gives the rules and exceptions), and the counts of their rows
# added by hand that the image's document gives.  seed-names rewrites
# them; check-seed-names, which check-image-diff runs, fails if any is
# not what the matches and the rows give.  The counts carried go to the
# image's work folder's seed-names.txt.
seed_names_run = mkdir -p $(call work,$(1)) && python3 -I $(ROOT)/tools/firmware/seed_names.py \
	$(ANALYSIS_FOLDER)/$(DIFF_BASE_$(1)) $(ANALYSIS_FOLDER)/$(1) --counts $(call work,$(1))/seed-names.txt

seed-names:
	$(foreach image,$(SEEDED_IMAGES),$(call seed_names_run,$(image)) --write &&) true

check-seed-names:
	$(foreach image,$(SEEDED_IMAGES),$(call seed_names_run,$(image)) &&) true

# Fail if a table in docs/firmware/pforth/IMAGE-words.md -- each image's
# pForth words, their headers, flags and stack effects -- or a count of
# words docs/firmware/pforth/README.md quotes is not what the images
# give, or if pforth_words.py fails its own tests; pforth-words
# rewrites them.
check-pforth-words:
	uv run -q $(ROOT)/tools/firmware/test_pforth_words.py
	uv run -q $(ROOT)/tools/firmware/pforth_words.py

pforth-words:
	uv run -q $(ROOT)/tools/firmware/pforth_words.py --write

# Fail if the function check's reading of what a function does to the
# status register, the image's instructions' and the hand-written C's
# (status_register.py), fails its own tests.
check-status-register:
	python3 $(ROOT)/tools/firmware/test_status_register.py

# Fail if the function check's reading of the image's comparisons, or
# its search for their edges (boundaries.py), fails its own tests.
check-boundaries:
	python3 $(ROOT)/tools/firmware/test_boundaries.py

# Fail if docs/firmware/chip-selects.md, or a map docs/firmware/restart.md
# or docs/firmware/README.md gives between its markers, is not what the
# images' reset code writes to the SIM's chip-select registers;
# chip-selects rewrites them, keeping the maps' Device column.
check-chip-selects:
	python3 -I $(ROOT)/tools/firmware/chip_selects.py

chip-selects:
	python3 -I $(ROOT)/tools/firmware/chip_selects.py --write

# Fail if a table of names' addresses the documents give between
# markers is not what each image's names.tsv gives them, or if
# address_tables.py fails its own tests; address-tables rewrites them.
check-address-tables:
	python3 $(ROOT)/tools/firmware/test_address_tables.py
	python3 -I $(ROOT)/tools/firmware/address_tables.py

address-tables:
	python3 -I $(ROOT)/tools/firmware/address_tables.py --write

# Fail if docs/firmware/rewrite.md's table of the checks each image has,
# between its markers, is not what this Makefile runs each check for
# (tools/firmware/image_checks.py), if .github/workflows/firmware.yml
# does not run a check for an image the table marks, or if
# image_checks.py fails its own tests; image-checks rewrites it.
check-image-checks:
	uv run -q $(ROOT)/tools/firmware/test_image_checks.py
	uv run -q $(ROOT)/tools/firmware/image_checks.py

image-checks:
	uv run -q $(ROOT)/tools/firmware/image_checks.py --write

# Fail if a board file's chip-select attachments (boards/*.toml) are not
# what its images' reset code programs (boards/README.md), if a
# synthetic EEPROM is not what tools/firmware/synthetic_eeprom.py builds
# from its image (synthetic-eeprom writes them), or if the 58503B's
# EEPROM is not a good record of HP Santa Clara Division's position
# (tools/firmware/scrubbed_eeprom.py).
check-boards:
	python3 -I $(ROOT)/tools/firmware/check_boards.py
	python3 -I $(ROOT)/tools/firmware/synthetic_eeprom.py --check
	python3 -I $(ROOT)/tools/firmware/scrubbed_eeprom.py --check

synthetic-eeprom:
	python3 -I $(ROOT)/tools/firmware/synthetic_eeprom.py

# Fail if crates/smartclock/tests/fixtures/loop/IMAGE.tsv, what the
# Z3805A 3543B's, 58503A 3704's and 58503B's own startup_pll and
# pll_normal do on synthetic readings on CPU, which cargo test's
# loop_firmware.rs replays against docs/firmware/loop.md's update law, is
# not what the images give; loop-trace rewrites them.
check-loop-trace:
	uv run -q $(ROOT)/tools/firmware/loop_trace.py --check

# Fail if the 58503A 3704's single-precision add, subtract and multiply
# do not round to nearest, ties to even, or its divide departs from that
# other than 1 ulp toward zero (docs/firmware/softfloat.md).
check-softfloat:
	uv run -q $(ROOT)/tools/firmware/softfloat_check.py

loop-trace:
	uv run -q $(ROOT)/tools/firmware/loop_trace.py

# Fail if a C library routine docs/firmware/libc.md marks run, called on
# the CPU at its address in LIBC_IMAGE, the image whose addresses
# tools/firmware/libc_check.py holds, disagrees with the C routine of
# that name.
LIBC_IMAGE = z3805a-3543b
check-libc:
	uv run -q $(ROOT)/tools/firmware/libc_check.py $(IMAGES_FOLDER)/$(LIBC_IMAGE).bin

# Fail if docs/firmware/loop-constants.json, the loop's τ, startup
# constant, G and holdover-recovery threshold by model, disagrees with
# the images where it cites them, or if the tables made from it between
# markers in
# docs/firmware/loop.md and docs/pages/loop.html are not what it gives;
# loop-constants rewrites the tables.
check-loop-constants:
	python3 $(ROOT)/tools/firmware/loop_constants.py

loop-constants:
	python3 $(ROOT)/tools/firmware/loop_constants.py --write

# Fail if docs/firmware/loop-gain.json, where each image's G comes from
# and whether its EEPROM's calibration block can change it, disagrees
# with the images where it cites them, or if the tables made from it and
# from every EEPROM in third_party/firmware/images/eeprom/, decoded by
# its unit's image, between markers in docs/firmware/loop.md and
# docs/pages/loop.html are not what they give; loop-gain rewrites the
# tables.
check-loop-gain:
	python3 $(ROOT)/tools/firmware/loop_gain.py

loop-gain:
	python3 $(ROOT)/tools/firmware/loop_gain.py --write

# Fail if docs/firmware/gps-fields.tsv, the fields of every message the
# GPS engine model speaks, does not tile each message, if its images,
# compared, use and fields columns, the gaps made from it between
# markers in docs/firmware/gps.md or the fields the images use between
# markers in crates/smartclock-gps/src/record/field.rs are not what the
# images give, or if
# docs/firmware/gps-field-uses.tsv, by hand, lacks a function found
# reading a field: the bytes their own decoders read of each message,
# run on CPU, where they store them and which functions read them
# there, and the commands their request scripts send; gps-fields
# rewrites the columns, the gaps and the fields used.
check-gps-fields:
	uv run -q $(ROOT)/tools/firmware/gps_fields.py --check

gps-fields:
	uv run -q $(ROOT)/tools/firmware/gps_fields.py

# The decompiled C's flags.  -fno-defer-pop has gcc pop a call's
# arguments after the call, so that from a task in user mode an argument
# is not pushed on one stack and popped from the other across
# enter_supervisor or a move back of the status register.
# -mstrict-align, which -mcpu=cpu32 implies, is named, since the CPU32
# reads and writes words and longs at even addresses alone (MC68331UM,
# 4.4.4).
DECOMPILED_CFLAGS = -std=gnu17 -mcpu=cpu32 -mstrict-align -O1 -fwrapv -fno-toplevel-reorder -fno-builtin \
	-ffunction-sections -fno-tree-loop-distribute-patterns -fno-omit-frame-pointer -fno-defer-pop -w \
	-Wno-error=int-conversion -Wno-error=incompatible-pointer-types

# The libgcc the rebuilt image links, the CPU32's with soft float,
# built from GCC's source vendored in third_party/gcc/
# (tools/firmware/cpu32_libgcc.py): the toolchain's own is a 68020's
# with a 68881, whose float conversions and 64-bit division the CPU32
# traps on.
GCC_VENDORED = $(shell find $(ROOT)/third_party/gcc -type f)
CPU32_LIBGCC = $(ROOT)/target/firmware/libgcc-cpu32/libgcc.a
LINK_ENV = DECOMPILED_CFLAGS="$(DECOMPILED_CFLAGS)" CPU32_LIBGCC="$(CPU32_LIBGCC)"

$(CPU32_LIBGCC): $(ROOT)/tools/firmware/cpu32_libgcc.py $(GCC_VENDORED)
	M68K_CC="$(M68K_CC)" python3 -I $< $@

# Fail if IMAGE's export, or without IMAGE every exported image's,
# compiled as check-decompiled compiles it, differs at the working tree
# from at BASE, a git ref, in anything but what tools/firmware/unchanged_check.py
# proves harmless, each image's verdict saying which: names, symbol
# order, unused data removed or added, absorbed by padding or not, each
# range cut printed; its tests
# first.  EVIDENCE=1 prints the rest of each proof.
# check-unchanged-verdicts runs the tests alone.
BASE ?= origin/main
check-unchanged: check-unchanged-verdicts
	DECOMPILED_CFLAGS="$(DECOMPILED_CFLAGS)" python3 $(ROOT)/tools/firmware/unchanged_check.py \
		$(if $(EVIDENCE),--evidence) \
		$(ROOT)/target/firmware/check-unchanged $(BASE) $(or $(IMAGE),$(EXPORTED_IMAGES))

check-unchanged-verdicts:
	python3 $(ROOT)/tools/firmware/test_unchanged_check.py

# How many of the decompiled C functions, as gcc compiles them, agree
# with the image's own on CPU; fails if any function fails, but
# for an unfinished image (UNFINISHED_IMAGES).
# The report is saved in the image's work folder, and report-decompiled
# checks the figures the documents quote from it right after writing it.
REPORT = report-decompiled.txt
# The images whose function check the documents quote, each one's
# sentences report_figures.py's CHECKS.
REPORTED_IMAGES = z3805a-3543b 58503a-3704 z3801a-3543 z3815a-4010 z3817a-3752 z3816a-4001 58503b-1.01.04 z3805a-1.01.03
# And those whose C is not yet all hand-written, whose document quotes
# its function check, any failures and all: report-decompiled fails for
# one only where the check does not run to its figures (an exit status
# other than 1, the failed functions'), and its figures are checked
# without a link check, which it does not pass yet
# (report_figures.py --unfinished).  The Z3815A 4010 left it once its
# link check passed, and the Z3817A 3752, the Z3816A 4001, the 58503B
# 1.01.04 and the Z3805A 1.01.03, each one from its first export, once
# each joined common/ and its link check passed; none is now.
UNFINISHED_IMAGES =
FIGURED_IMAGES = $(REPORTED_IMAGES) $(UNFINISHED_IMAGES)
unfinished = $(filter $(1),$(UNFINISHED_IMAGES))
# The link check's summary, saved in the image's work folder beside the
# report, whose figures report_figures.py checks with them.
LINK_SUMMARY = link-check.txt
report_figures = python3 -I $(ROOT)/tools/firmware/report_figures.py --image $(1) \
	$(if $(call unfinished,$(1)),--unfinished,--link $(call work,$(1))/$(LINK_SUMMARY)) $(call work,$(1))/$(REPORT)
# RUN_BY_CHECK, for a check run once, names the target of an image's
# whose recipe runs the check for its image too:
# report-decompiled checks the image's figures with report_figures right
# after writing its report, as check-report-figures checks every figured
# image's.  tools/firmware/image_checks.py reads it: a step running the
# target for an image runs the check for it; and fails unless make -n of
# the target for each image prints each command make -n of the check
# prints naming the image.
RUN_BY_check-report-figures = report-decompiled

# Fail if the documents' figures from each reported or unfinished
# image's function check -- its functions agreeing, known, skipped and
# failed, those run in user mode alone and in both modes, its console
# sessions agreeing, the agreeing functions' cases
# its functions touching the status register and those whose status
# register's paths are traced -- and from its export -- its
# functions written by hand, left as the decompiler's reading, assembly
# and thunks -- and from its link check -- its functions required and
# how each is defined -- as docs/firmware/rewrite.md,
# docs/firmware/58503a-3704.md, docs/firmware/z3801a-3543.md,
# docs/firmware/z3815a-4010.md,
# docs/firmware/z3817a-3752.md, docs/firmware/z3816a-4001.md,
# docs/firmware/58503b-1.01.04.md, docs/firmware/z3805a-1.01.03.md and
# README.md quote them -- are not what
# the last make report-decompiled
# and make check-link saved, or if any function of a reported image
# failed; report-figures rewrites them.
# Fail if a sentence report_figures.py checks is not found once where it
# looks, in the documents or its image's scope, or the documents open a
# scope no figure check reads: the anchors alone, no report read, which
# firmware.yml runs on every change where report-decompiled may not.
check-figure-anchors:
	python3 -I $(ROOT)/tools/firmware/report_figures.py --anchors

check-report-figures:
	status=0; $(foreach image,$(FIGURED_IMAGES),$(call report_figures,$(image)) || status=1;) \
	exit $$status

report-figures:
	$(foreach image,$(FIGURED_IMAGES),$(call report_figures,$(image)) --write &&) true

# REPORTED_IMAGES as a JSON list, .github/workflows/firmware.yml's
# matrix.
reported-images:
	@python3 -I -c 'import json, sys; print(json.dumps(sys.argv[1:]))' $(REPORTED_IMAGES)

ifeq ($(IMAGE),)

$(NAMED_TARGETS):
	@for image in $(IMAGES); do $(MAKE) --no-print-directory $@ IMAGE=$$image || exit 1; done

$(EXPORTED_TARGETS):
	@for image in $(EXPORTED_IMAGES); do $(MAKE) --no-print-directory $@ IMAGE=$$image || exit 1; done

# The link and function checks of the reported images, each image's a
# target of its own, check-link/IMAGE, so that make -j runs the images
# at once.  Each one's output goes to a log in its work folder, and its
# exit status beside it, so that it never fails the others' and they all
# run; the target prints the logs in the images' order and fails if any
# image did.  The libgcc they link is built first, once.
REPORTED_TARGETS = check-link report-decompiled
reported_log = $(call work,$(2))/$(1).log
reported_status = $(call work,$(2))/$(1).status

$(REPORTED_TARGETS): %: $(foreach image,$(REPORTED_IMAGES),%/$(image))
	@status=0; for image in $(REPORTED_IMAGES); do \
		cat $(call reported_log,$@,$$image); \
		[ "$$(cat $(call reported_status,$@,$$image))" = 0 ] || { echo "$@ IMAGE=$$image failed"; status=1; }; \
	done; exit $$status

# One rule a target: a pattern rule naming two would be one recipe
# making both.
define reported_run
@mkdir -p $(call work,$*)
@echo "$(@D) IMAGE=$*: started"
@$(MAKE) --no-print-directory $(@D) IMAGE=$* > $(call reported_log,$(@D),$*) 2>&1; \
	echo $$? > $(call reported_status,$(@D),$*); \
	echo "$(@D) IMAGE=$*: exit status $$(cat $(call reported_status,$(@D),$*))"
endef

check-link/%: $(CPU32_LIBGCC)
	$(reported_run)

report-decompiled/%: $(CPU32_LIBGCC)
	$(reported_run)

$(QUERY_TARGETS):
	$(error $@ needs IMAGE)

else

# The image's analysis and rewritten C, its image, its exported C and
# where its checks keep what they make.
ANALYSIS = $(ANALYSIS_FOLDER)/$(IMAGE)
REWRITTEN = $(REWRITTEN_FOLDER)/$(IMAGE)
IMAGE_BIN = $(IMAGES_FOLDER)/$(IMAGE).bin
DECOMPILED = $(DECOMPILED_FOLDER)/$(IMAGE)/$(IMAGE).c
CONVENTIONS = $(DECOMPILED_FOLDER)/$(IMAGE)/$(IMAGE).conventions.jsonl
NAMES = $(ANALYSIS)/names.tsv
WORK = $(call work,$(IMAGE))

# Fail if a structure the image's types/smartclock.h declares for Ghidra does
# not have the size and offsets the image shows.  Needs an m68k
# compiler, so that int, long and pointers are the target's.
check-types:
	$(M68K_CC) -mcpu=cpu32 -fsyntax-only $(REWRITTEN)/types/check-layout.c

# The accesses the image's primary code makes into a record in RAM, the
# evidence its type is read from, and with --fit a type laid against
# them (tools/firmware/record_access.py): RECORD='START SIZE
# [--argument FUNCTION:OFFSET]... [--fit TYPE]'.  Needs m68k binutils
# and clang.
record-access:
	python3 -I $(ROOT)/tools/firmware/record_access.py $(IMAGE) $(RECORD)

# Fail if the decompiled C does not compile, its assembly is not the
# image's own bytes, alone or linked, gcc's code accesses a word or
# long at an odd frame or stack offset or of data a byte's alignment may
# put at an odd address, or a binding disagrees with its
# routine; and first if the figures drift.
check-decompiled: check-module-figures $(CPU32_LIBGCC)
	mkdir -p $(WORK)
	$(M68K_CC) $(DECOMPILED_CFLAGS) -c -o $(WORK)/decompiled.o $(DECOMPILED)
	python3 $(ROOT)/tools/firmware/decompiled_check.py $(DECOMPILED) $(IMAGE_BIN) $(WORK)/decompiled.o
	$(LINK_ENV) uv run -q $(ROOT)/tools/firmware/rebuild_link.py $(DECOMPILED) $(IMAGE_BIN)
	$(LINK_ENV) uv run -q $(ROOT)/tools/firmware/bridge_check.py $(DECOMPILED) $(IMAGE_BIN)

# Fail if a hand-written .c file does not compile alone after the
# export's declarations and the hand-written headers: if it names what
# only another file defines, which the export's one translation unit
# would let it (tools/firmware/alone_check.py).
check-alone:
	DECOMPILED_CFLAGS="$(DECOMPILED_CFLAGS)" python3 $(ROOT)/tools/firmware/alone_check.py $(DECOMPILED)

# Fail if the image does not link from the hand-written C and the
# assembly alone, the decompiled C left out, every function of the
# export required, referenced or not, or if gcc's code accesses a word
# or long of data a byte's alignment may put at an odd address
# (tools/firmware/link_check.py), or if the C takes a float routine of
# libgcc's (tools/firmware/rebuild_link.py), with tests of that first.
# Its summary line, the one statement of the image's completeness the
# documents may quote, is saved in the image's work folder.
check-link: $(CPU32_LIBGCC)
	mkdir -p $(WORK)
	python3 $(ROOT)/tools/firmware/test_rebuild_link.py
	$(LINK_ENV) python3 $(ROOT)/tools/firmware/link_check.py $(DECOMPILED) | tee $(WORK)/$(LINK_SUMMARY)

# The functions the link check finds missing, by module, cheapest
# first: each one's size and its counterpart in the images the image is
# diffed against, with the file of that one's hand-written C, and
# whether common/ would fit it (tools/firmware/link_report.py).
report-link: $(CPU32_LIBGCC)
	$(LINK_ENV) python3 $(ROOT)/tools/firmware/link_report.py $(DECOMPILED)

report-decompiled: $(if $(filter $(IMAGE),$(REPORTED_IMAGES)),check-link) $(CPU32_LIBGCC)
	mkdir -p $(WORK)
	{ $(LINK_ENV) uv run -q $(ROOT)/tools/firmware/function_check.py \
		$(DECOMPILED) $(IMAGE_BIN) $(if $(call unfinished,$(IMAGE)),|| [ $$? -eq 1 ]); } | tee $(WORK)/$(REPORT)
	$(if $(filter $(IMAGE),$(FIGURED_IMAGES)),$(call report_figures,$(IMAGE)))

# The image's SCPI tree as C data and as names-file rows, from the image
# (docs/scpi/README.md, "As C"); cargo test fails while they are stale.
# An image with no rewritten/ yet gets the rows alone.
SCPI_TREE_C = $(REWRITTEN)/scpi_tree_data.c
SCPI_TREE_NAMES = $(ANALYSIS)/scpi-tree.tsv
INSTALLER_SCPI_TREE_C = $(REWRITTEN)/installer/installer_scpi_tree_data.c
INSTALLER_SCPI_TREE_NAMES = $(ANALYSIS)/installer-scpi-tree.tsv
SCPI_TREE_IMAGE = --names-file $(NAMES) $(IMAGE_BIN)
scpi-tree:
ifneq ($(wildcard $(REWRITTEN)),)
	$(CARGO) run -q -p smartclock-cli -- dump-scpi --c $(SCPI_TREE_IMAGE) \
		| $(CLANG_FORMAT) --assume-filename=$(SCPI_TREE_C) > $(SCPI_TREE_C)
	$(CARGO) run -q -p smartclock-cli -- dump-scpi --c --installer $(SCPI_TREE_IMAGE) \
		| $(CLANG_FORMAT) --assume-filename=$(INSTALLER_SCPI_TREE_C) > $(INSTALLER_SCPI_TREE_C)
endif
	$(CARGO) run -q -p smartclock-cli -- dump-scpi --names $(SCPI_TREE_IMAGE) > $(SCPI_TREE_NAMES)
	$(CARGO) run -q -p smartclock-cli -- dump-scpi --names --installer $(SCPI_TREE_IMAGE) \
		> $(INSTALLER_SCPI_TREE_NAMES)

# Fail if a record of a generated SCPI tree, the primary's or the
# installer's, as m68k gcc lays it out, is not the image's bytes, its
# pointers compared by what they point at.
check-scpi-tree:
	DECOMPILED_CFLAGS="$(DECOMPILED_CFLAGS)" python3 $(ROOT)/tools/firmware/scpi_tree_check.py \
		$(SCPI_TREE_C) $(SCPI_TREE_NAMES) $(NAMES) $(CONVENTIONS) $(IMAGE_BIN)
	DECOMPILED_CFLAGS="$(DECOMPILED_CFLAGS)" python3 $(ROOT)/tools/firmware/scpi_tree_check.py \
		$(INSTALLER_SCPI_TREE_C) $(INSTALLER_SCPI_TREE_NAMES) $(NAMES) $(CONVENTIONS) $(IMAGE_BIN)

# The magic numbers in the image's hand-written C, as clang parses it
# within the export (tools/firmware/magic_check.py): a literal where an
# enumerator, a register header's bit or a named constant is, and a
# constant defined twice.  check-magic-numbers fails on a finding of a
# checked kind that the image's analysis/IMAGE/magic-allow.tsv does not justify, or on
# a row there no finding matches, or if the checker fails its own tests;
# magic-numbers prints every finding, the unchecked kinds too.
MAGIC_NUMBERS = CLANG="$(CLANG)" DECOMPILED_CFLAGS="$(DECOMPILED_CFLAGS)" \
	python3 -I $(ROOT)/tools/firmware/magic_check.py --image $(IMAGE)
check-magic-numbers:
	python3 $(ROOT)/tools/firmware/test_magic_check.py
	$(MAGIC_NUMBERS) --check

magic-numbers:
	$(MAGIC_NUMBERS)

# The ROM pointers in the image's hand-written C, which the function
# check compares with their addresses masked
# (tools/firmware/rom_pointers.py): a literal cast to a pointer into the
# ROM must point at a string's or a label's start, and at the text a
# comment after it gives; and where its diff against a base pairs a
# function both write by hand identical or relocated, each absolute ROM
# operand the two images' copies differ in must point at the same kind of
# object, text at the same text, unless the image's C gives the image's
# object (its text, a constant of it, or the label's name).
# check-rom-pointers runs the tool's self-test, then fails on a finding
# that the image's analysis/IMAGE/rom-pointer-allow.tsv does not justify,
# or on a row there no finding matches.
check-rom-pointers:
	python3 -I $(ROOT)/tools/firmware/rom_pointers.py --self-test
	python3 -I $(ROOT)/tools/firmware/rom_pointers.py --image $(IMAGE) --check

# Each SCPI path of the image with its query handler's and setter's
# addresses, for SmartClockSetup.java's scpi= (docs/firmware/rewrite.md,
# "Decompiling with Ghidra"); cargo test fails while it is stale.
handlers:
	$(CARGO) run -q -p smartclock-cli -- dump-scpi --handlers $(IMAGE_BIN) > $(ANALYSIS)/handlers.txt

endif
