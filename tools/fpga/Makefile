# Reproduce an FPGA counter's decode, simulation and waveform figures.
#
# Run from the repository root:
#
#     make -f tools/fpga/Makefile z3805a       # decode -> Verilog -> sim -> VCD
#     make -f tools/fpga/Makefile figures      # render every waves/*/*.json
#     make -f tools/fpga/Makefile explainer    # the explainer page from them
#     make -f tools/fpga/Makefile detail       # the detailed diagrams page from the decodes
#     make -f tools/fpga/Makefile check        # rebuild all images, fail on drift
#     make -j16 -f tools/fpga/Makefile check-readings      # the long runs
#     make -j16 -f tools/fpga/Makefile check-readings-of-z3805a  # one image's
#     make -j16 -f tools/fpga/Makefile check-differential  # the emulator's fixtures
#     make -f tools/fpga/Makefile check-lca     # the emulator's LCA netlists
#     make -f tools/fpga/Makefile check-rebuild  # each bitstream again from its Verilog
#     make -f tools/fpga/Makefile check-behavioral  # behavioral/'s Verilog proved HP's designs
#     make -f tools/fpga/Makefile build VERILOG=new.v ROUTING=new.routing.json BITSTREAM=new.bit
#
# A receiver is an image with a bitstream at $(BITDIR)/<image>.bit and a
# testbench tools/fpga/<image>_tb.v (copy the nearest one; it needs the
# +vcd block): IMAGES is every testbench.  Figure specs go under
# tools/fpga/waves/<image>/, and the references `check` diffs against,
# tools/fpga/ref/<image>.stats and .readout, are copied from $(OUT) once
# reviewed; a long run is a READ_ line below and its reference.  The
# decoder is xc3000-decode, built at its pinned commit (decoder.mk); see
# docs/firmware/fpga-toolchain.md, "The decoder".  `make <image>` runs
# the fast path, +seconds=0 (VVPFLAGS); the long runs are
# check-readings-<image>.<run>.

PACKAGE ?= pc84
OUT     ?= target/fpga
BITDIR  := third_party/firmware/images/fpga
HERE    := tools/fpga

# The decoder, built at its pinned commit; decoder.mk has a rule, which
# is not to be the default goal.
.DEFAULT_GOAL := all
include $(HERE)/decoder.mk

# That the decode $(1) records commit $(2) with no local change, so that
# a decode another build made cannot pass.
define decoded_at
	@python3 -I -c 'import json, sys; sys.exit(json.load(open(sys.argv[1]))["decoder"]["commit"] != sys.argv[2])' \
	  $(1) $(2) || { echo "$(1) was not decoded at $(2) with no local change" >&2; exit 1; }
endef

# The images this tree knows about: one per testbench.  58503a-z3801a is
# one shared bitstream.
IMAGES := $(patsubst $(HERE)/%_tb.v,%,$(wildcard $(HERE)/*_tb.v))

# Default simulation: the fast path (preset and every address read, no wait
# on the divider tap).  Override per image with VVPFLAGS_<image>.
VVPFLAGS ?= +seconds=0 +registers +interpolator

# The Verilog module name.  Hyphens are illegal in identifiers, and an
# identifier may not start with a digit, so the images whose names do (the
# 585xx parts) are prefixed rather than suffixed; override per image here.
# (A tools/fpga/<image>_stimulus.v, where present, is a separate standalone
# harness with its own $finish, not an include for the main testbench.)
MODULE_58503a-z3801a := fpga_58503a_z3801a
MODULE_58503b        := fpga_58503b
module = $(or $(MODULE_$(1)),$(subst -,_,$(1))_fpga)

# Every bitstream here, with a testbench or not.
BITSTREAMS := $(patsubst $(BITDIR)/%.bit,%,$(wildcard $(BITDIR)/*.bit))

# What every decode and every simulation is made with, so that a change
# to one makes them again.
DECODE_TOOLS := $(HERE)/decoder.mk $(DECODER_STAMP)
MODELS       := $(OUT)/xc3000.v $(HERE)/probe.v

.PHONY: all figures check check-decoder check-pins check-tiles check-readings reading-jobs check-differential \
  check-blocks check-lca check-rebuild check-behavioral build check-explainer check-detail explainer detail decodes clean FORCE \
  $(IMAGES)
.PRECIOUS: $(OUT)/%.json $(OUT)/%.v $(OUT)/%.routing.json $(OUT)/rebuilt/%.bit $(OUT)/%_tb $(OUT)/%_stimulus $(OUT)/%.vcd $(OUT)/%.readout $(OUT)/%.structure \
  $(OUT)/readings/%.readings $(OUT)/runs/%.vcd \
  $(OUT)/%.flags $(OUT)/readings/%.flags $(OUT)/differential/%.case $(OUT)/%.netlist
.DELETE_ON_ERROR:
.SECONDEXPANSION:

all: $(IMAGES)

# A target's JSON from its first prerequisite, a bitstream, against
# package $(1).
define decode
	@mkdir -p $(OUT)
	$(decoder_verify)
	$(DECODER) --package $(1) $< > $@
endef

# Per-image convenience goal: everything up to the VCD.
$(IMAGES): %: $(OUT)/%.vcd

$(OUT)/%.json: $(BITDIR)/%.bit $(DECODE_TOOLS)
	$(call decode,$(PACKAGE))

# A design's Verilog and its routing file, which `build` needs with it.
$(OUT)/%.v $(OUT)/%.routing.json: $(OUT)/%.json
	$(XC3000_TOOLS) verilog $< --module $(call module,$*) --routing $(OUT)/$*.routing.json > $(OUT)/$*.v

# The models every netlist instantiates.
$(OUT)/xc3000.v: $(DECODE_TOOLS)
	@mkdir -p $(OUT)
	$(decoder_verify)
	$(XC3000_TOOLS) models > $@

$(OUT)/%_tb: $(OUT)/%.v $(MODELS) $(HERE)/%_tb.v
	iverilog -g2005 -Wall -o $@ $(MODELS) $< $(HERE)/$*_tb.v

# A run's flags, rewritten only when they change, so that a run whose
# flags change runs again.
$(OUT)/%.flags: FORCE
	@mkdir -p $(dir $@)
	@echo '$(or $(VVPFLAGS_$*),$(VVPFLAGS))' | cmp -s - $@ \
	  || echo '$(or $(VVPFLAGS_$*),$(VVPFLAGS))' > $@

$(OUT)/%.vcd: $(OUT)/%_tb $(OUT)/%.flags
	vvp -n $< $(or $(VVPFLAGS_$*),$(VVPFLAGS)) +vcd=$@

# Waveform figures: tools/fpga/waves/<dir>/<name>.json -> $(OUT)/<dir>/<name>.svg.
# The spec's directory names its VCD: an image, its fast path's, or
# <image>.<run>, the VCD of that check-readings run's flags
# (READ_<image>.<run>), made under $(OUT)/runs.
WAVES := $(wildcard $(HERE)/waves/*/*.json)
FIGS  := $(patsubst $(HERE)/waves/%.json,$(OUT)/%.svg,$(WAVES))
figure_vcd = $(OUT)/$(if $(findstring .,$(1)),runs/)$(1).vcd

figures: $(FIGS)

$(OUT)/runs/%.vcd: $(OUT)/$$(call reading_image,$$*)_tb $(OUT)/readings/%.flags
	@mkdir -p $(dir $@)
	vvp -n $< $(READ_$*) +vcd=$@ > /dev/null

$(OUT)/%.svg: $(HERE)/waves/%.json $(HERE)/vcd_wave.py $$(call figure_vcd,$$(firstword $$(subst /, ,$$*)))
	@mkdir -p $(dir $@)
	python3 $(HERE)/vcd_wave.py $(call figure_vcd,$(firstword $(subst /, ,$*))) $< > $@

# The explainer page (explainer.py), written to EXPLAINER_PAGE: its
# figures from the checked references, its waveforms the figures it
# names.  It is not committed; the top Makefile's `fpga` writes it for
# GitHub Pages.  check-explainer renders it under $(OUT) and fails if
# it cannot be.
EXPLAINER_PAGE ?= $(OUT)/fpga.html
EXPLAINER_FIGS = $(addprefix $(OUT)/,$(shell python3 -I $(HERE)/explainer.py --figures-used))

check-explainer: $$(EXPLAINER_FIGS) $(HERE)/explainer.py $(HERE)/page.py
	@python3 -I $(HERE)/explainer.py --figures $(OUT) --output $(OUT)/fpga.html \
	  && echo "check explainer: the page renders"

explainer: $$(EXPLAINER_FIGS) $(HERE)/explainer.py $(HERE)/page.py
	python3 -I $(HERE)/explainer.py --figures $(OUT) --output $(EXPLAINER_PAGE)

# The detailed diagrams page (detail.py), written to DETAIL_PAGE: one
# diagram a design, each drawn from the design's decode and the element
# tables in detail_designs.py, its figures from the checked references.
# It is not committed; the top Makefile's `fpga-detail` writes it for
# GitHub Pages.  check-detail renders it under $(OUT) and fails if it
# cannot be: an element naming a block the decode does not use, a pin
# in use with no role, an output no element drives, or a figure whose
# reference no longer matches; and first its own test, that each of those
# refusals happens.
DETAIL_PAGE ?= $(OUT)/fpga-detail.html
DETAIL_DEPS = $(addprefix $(OUT)/,$(addsuffix .json,$(IMAGES))) \
  $(addprefix $(HERE)/,detail.py detail_bind.py detail_designs.py detail_draw.py page.py sheet.py) tools/zoom.py

check-detail: $(DETAIL_DEPS)
	@python3 -I $(HERE)/detail.py --netlists $(OUT) --self-test
	@python3 -I $(HERE)/detail.py --netlists $(OUT) --output $(OUT)/fpga-detail.html \
	  && echo "check detail: the page renders"

detail: $(DETAIL_DEPS)
	python3 -I $(HERE)/detail.py --netlists $(OUT) --output $(DETAIL_PAGE)

# Every image's decode, which the top Makefile makes once for both pages.
decodes: $(addprefix $(OUT)/,$(addsuffix .json,$(IMAGES)))

# A fresh decode must still compile and run, and the netlist must not drift
# from what is committed as a reference (tools/fpga/ref/<image>.stats).
# The read port the firmware sees, every address with the preset on: what
# the read multiplexer and the bus's output registers give, which
# `netstats` cannot see (an output register clocked on the other edge
# leaves the net counts unchanged).
$(OUT)/%.readout: $(OUT)/%_tb
	vvp -n $< +seconds=0 +registers +interpolator 2>/dev/null | grep -E '^register ' > $@

# Each netlist's structure: Icarus Verilog's warnings, which should be
# none, as it prints them, and Yosys's `check`, its warnings with its
# combinational loops by the nets they pass through, against
# tools/fpga/ref/<image>.structure.  Either tool missing or failing is an
# error, not an empty report.
$(OUT)/%.structure: $(OUT)/%.v $(MODELS) $(HERE)/%_tb.v
	@command -v iverilog > /dev/null && command -v yosys > /dev/null \
	  || { echo "$@: the structure check needs Icarus Verilog and Yosys" >&2; exit 1; }
	@iverilog -g2005 -Wall -o /dev/null $(MODELS) $< $(HERE)/$*_tb.v > $@.iverilog 2>&1 \
	  || { cat $@.iverilog >&2; rm -f $@.iverilog; exit 1; }
	@yosys -q -p 'read_verilog $(OUT)/xc3000.v $<; hierarchy -top $(call module,$*); proc; flatten; check' \
	  > $@.yosys 2>&1 || { cat $@.yosys >&2; rm -f $@.iverilog $@.yosys; exit 1; }
	@{ cat $@.iverilog; grep -v 'limited support for tri-state' $@.yosys \
	   | sed -n 's/^Warning: //p; s/^ *wire \(\S*\).*/  through \1/p'; } > $@
	@rm -f $@.iverilog $@.yosys

check: check-decoder $(addprefix check-,$(IMAGES)) check-pins check-tiles check-blocks check-lca check-rebuild check-behavioral check-explainer check-detail

# The decoder at the pin, on every check, not only when it is built.
check-decoder: $(DECODER_STAMP)
	$(decoder_verify)

# The decoder's XC3042 pads against the data sheet (pincheck.py): their
# pins in each package, which a decode of any design lists.
$(OUT)/pads-%.json: $(BITDIR)/z3805a.bit $(DECODE_TOOLS)
	$(call decode,$*)

check-pins: $(OUT)/pads-pg132.json $(OUT)/pads-pc84.json $(HERE)/pincheck.py
	@python3 -I $(HERE)/pincheck.py $(OUT)/pads-pg132.json $(OUT)/pads-pc84.json > $(OUT)/pins.txt
	@diff -u $(HERE)/ref/pins.txt $(OUT)/pins.txt && echo "check pins: pad tables match reference"

# The 58503A/Z3801A's logic blocks against the Z3805A's (tilediff.py),
# and tilediff.py's own test: each of its listed changes to a block,
# output selection among them, is reported.
check-tiles: $(OUT)/z3805a.json $(OUT)/58503a-z3801a.json
	@python3 -I $(HERE)/tilediff.py --self-test $(OUT)/z3805a.json
	@python3 -I $(HERE)/tilediff.py $^ > $(OUT)/58503a-z3801a.tilediff
	@diff -u $(HERE)/ref/58503a-z3801a.tilediff $(OUT)/58503a-z3801a.tilediff \
	  && echo "check tiles: 58503a-z3801a against z3805a matches reference"

# The blocks a trace says are another design's, block for block
# (blockmatch.py): tools/fpga/<name>.match pairs them, and MATCH_<name>
# names its two designs, the first's blocks the second's.  blockmatch.py's
# own test first: each of its listed changes to a block is reported.
MATCH_58503b-z3805a        := 58503b z3805a
MATCH_58503b-58503a-z3801a := 58503b 58503a-z3801a
MATCH_z3817a-z3805a        := z3817a z3805a
MATCHES := $(patsubst MATCH_%,%,$(filter MATCH_%,$(.VARIABLES)))
match_designs = $(addprefix $(OUT)/,$(addsuffix .json,$(MATCH_$(1))))

check-blocks: $(OUT)/z3805a.json $(HERE)/blockmatch.py $(addprefix check-blocks-,$(MATCHES))
	@python3 -I $(HERE)/blockmatch.py --self-test $<

check-blocks-%: $(HERE)/%.match $(HERE)/blockmatch.py $$(call match_designs,$$*)
	@python3 -I $(HERE)/blockmatch.py $< $(call match_designs,$*) > $(OUT)/$*.blockmatch \
	  || { cat $(OUT)/$*.blockmatch >&2; exit 1; }
	@echo "check blocks: $(word 1,$(MATCH_$*))'s blocks in $< are $(word 2,$(MATCH_$*))'s"

check-%: $(OUT)/%.vcd $(OUT)/%.readout $(OUT)/%.structure
	$(call decoded_at,$(OUT)/$*.json,$(DECODER_COMMIT))
	@python3 $(HERE)/netstats.py $(OUT)/$*.json > $(OUT)/$*.stats
	@for kind in stats readout structure; do \
	  if [ ! -f $(HERE)/ref/$*.$$kind ]; then \
	    echo "check $*: no reference $(HERE)/ref/$*.$$kind; review $(OUT)/$*.$$kind and copy it there" >&2; \
	    exit 1; \
	  fi; \
	  diff -u $(HERE)/ref/$*.$$kind $(OUT)/$*.$$kind && echo "check $*: $$kind matches reference" || exit 1; \
	done

# The long runs: every figure the FPGA docs quote from a simulation that
# `check` does not run, each run's output diffed against
# tools/fpga/ref/<image>.<run>.readings.  Not part of `check`: each run
# waits on the divider, at minutes a simulated second, so run it with -j,
# when a change could move a figure (`time` it for the duration).
# firmware.yml's readings jobs run check-readings-job-<job>, a job an
# image and one for each of LONE_READINGS, on a push to main that changes
# what they read and when run by hand, never on a pull request
# (tools/ci/readings-needed).  A
# run is <image>.<name>, its testbench's flags READ_<run>, always with
# +probe (probe.v).
READ_z3805a.fast        := +seconds=0 +registers +interpolator
# The read map with an interpolator byte whose nibbles are not each
# other's complement, as 5a's are, so that 0x10 and 0x11 can only read
# it complemented, low nibble first (also z3815a, z3816a, 58503a-z3801a
# and 58503b's byte_1c).
READ_z3805a.byte_1c     := +seconds=0 +registers +byte=1c
READ_z3805a.three       := +seconds=3 +interpolator
READ_z3805a.late        := +seconds=1 +gps=700000037
READ_z3805a.sync1       := +seconds=2 +sync=1
READ_z3805a.sync2       := +seconds=2 +sync=2
READ_z3805a.sync3       := +seconds=2 +sync=3
READ_z3805a.low         := +seconds=1 +low
READ_z3805a.wide        := +seconds=1 +width=300000
READ_z3805a.later       := +seconds=1 +gps=250000087
READ_z3805a.nogps       := +seconds=1 +gps=20000000000
READ_z3815a.fast        := +seconds=0 +registers +interpolator
READ_z3815a.byte_1c     := +seconds=0 +registers +byte=1c
READ_z3815a.three       := +seconds=3 +interpolator
READ_z3815a.freerun     := +freerun=2000000 +edges
# The P38/P40 comparison with P7 a clock of its own (10 MHz unless set):
# P7 slower (130 ns) and faster (97 ns), P53 faster (48 ns), and P53 at
# the 19.6608 MHz the divides imply, 625,000 / 12,288 ns, P7 at 10 MHz
# (pll); each clock edge falls within half a picosecond of its time
# (the testbenches).
READ_z3815a.p7_130      := +freerun=5000000 +edges +p7=130
READ_z3815a.p7_97       := +freerun=5000000 +edges +p7=97
READ_z3815a.osc_48      := +freerun=5000000 +edges +p7=100 +osc=48
READ_z3815a.pll         := +freerun=5000000 +edges +p7=100 +osc=50.862630208333
# Four seconds free, for the 1 PPS pins that pulse on alternate seconds,
# and every P38 and P40 rise across their edges.
READ_z3815a.freerun_4s  := +freerun=4000000000 +edges
# Register 3's sync field, 0 then the kind on the first arm.
READ_z3815a.sync1       := +seconds=2 +sync=1
READ_z3815a.sync2       := +seconds=2 +sync=2
READ_z3815a.sync3       := +seconds=2 +sync=3
# P35 a clock of its own, two seconds free: the P35 counter, reset at
# each internal 1 PPS, and its pins.  P84 a clock of its own, a period no
# bus time is a multiple of, under the read map: its counter at the odd
# addresses.
READ_z3815a.p35         := +freerun=2000000000 +p35=130
READ_z3815a.p84         := +seconds=0 +registers +p84=2917
READ_z3816a.fast        := +seconds=0 +registers
READ_z3816a.byte_1c     := +seconds=0 +registers +byte=1c
READ_z3816a.three       := +seconds=3
READ_z3816a.freerun     := +freerun=2000000 +edges
READ_z3816a.p7_130      := +freerun=5000000 +edges +p7=130
READ_z3816a.p7_97       := +freerun=5000000 +edges +p7=97
READ_z3816a.osc_48      := +freerun=5000000 +edges +osc=48
READ_z3816a.pll         := +freerun=5000000 +edges +osc=50.862630208333
READ_z3816a.freerun_4s  := +freerun=4000000000 +edges
READ_z3816a.sync1       := +seconds=2 +sync=1
READ_z3816a.sync2       := +seconds=2 +sync=2
READ_z3816a.sync3       := +seconds=2 +sync=3
READ_58503b.fast        := +seconds=0 +registers
# The read map with the interpolator byte 1c (z3805a.byte_1c).
READ_58503b.byte_1c     := +seconds=0 +registers +byte=1c
READ_58503b.three       := +seconds=3 +interpolator
READ_58503b.freerun_4s  := +freerun=4000000000
# Register 3's sync field, 0 then the kind on the first arm.
READ_58503b.sync1       := +seconds=2 +sync=1
READ_58503b.sync2       := +seconds=2 +sync=2
READ_58503b.sync3       := +seconds=2 +sync=3
# The controls the other runs leave at 0, each in a free run: address
# 6's two polarity bits, DATA0 and DATA1 alone, which the firmware never
# writes, and register 2's bit 0, pulsed at 1.5 s as the firmware pulses
# it, which resets FD, the phase of P14's alternate seconds.
READ_58503b.polarity_1  := +freerun=2000000000 +polarity=1
READ_58503b.polarity_2  := +freerun=2000000000 +polarity=2
READ_58503b.phase       := +freerun=3500000000 +phase=1500000000
READ_58503a-z3801a.fast := +seconds=0 +registers
READ_58503a-z3801a.byte_1c := +seconds=0 +registers +byte=1c
READ_58503a-z3801a.three := +seconds=3 +interpolator
READ_58503a-z3801a.sync1 := +seconds=2 +sync=1
READ_58503a-z3801a.sync2 := +seconds=2 +sync=2
READ_58503a-z3801a.sync3 := +seconds=2 +sync=3
READ_z3817a.fast        := +seconds=0 +registers
READ_z3817a.three       := +seconds=3
# Register 4's bit 0 set, a second 1 PPS on P84 at 0.6 s: P84 starts the
# count, and the P84 counter at 0x01's high nibble.
READ_z3817a.select      := +seconds=2 +select=1 +p84=600000037
# Register 3's sync field, 0 then the kind on the first arm.
READ_z3817a.sync1       := +seconds=2 +sync=1
READ_z3817a.sync2       := +seconds=2 +sync=2
READ_z3817a.sync3       := +seconds=2 +sync=3
READINGS := $(patsubst READ_%,%,$(filter READ_%,$(.VARIABLES)))
# The runs on differential.py's stimulus instead of a testbench's flags:
# the full sync the internal 1 PPS comes before, and the field written
# each other kind while that holds the divider, 0 at two moments; and
# mode 3 with and without the start bit.
STIMULUS_READINGS := z3805a.sync_3_late $(addprefix z3805a.sync_3_late_,0 1 2 0_early) \
  z3805a.mode_3 z3815a.mode_3
reading_image = $(firstword $(subst ., ,$(1)))

check-readings: $(addprefix check-readings-,$(READINGS) $(STIMULUS_READINGS))

# One image's long runs, check-readings-of-<image>.
# The filter is a function's: in the rule itself, make would put the
# stem in place of its `%` and match no run.
READING_IMAGES := $(sort $(foreach run,$(READINGS) $(STIMULUS_READINGS),$(call reading_image,$(run))))
readings_of = $(filter $(1).%,$(READINGS) $(STIMULUS_READINGS))
check-readings-of-%: $$(addprefix check-readings-,$$(call readings_of,$$*))
	@[ $(words $^) -gt 0 ] || { echo "check-readings-of-$*: no runs" >&2; exit 1; }
	@echo "check-readings-of-$*: $(words $^) runs match their references"

# The runs that take hours by themselves, each a CI job of its own: beside
# its image's others, one takes the job to the edge of its time limit.
LONE_READINGS := $(filter %.freerun_4s,$(READINGS)) z3805a.nogps

# One CI job's runs, check-readings-job-<job>: a lone run, or an image's
# others.  reading-jobs lists the jobs as JSON, firmware.yml's readings
# matrix.
READING_JOBS := $(READING_IMAGES) $(LONE_READINGS)
job_readings = $(if $(filter $(1),$(LONE_READINGS)),$(1),$(filter-out $(LONE_READINGS),$(call readings_of,$(1))))
check-readings-job-%: $$(addprefix check-readings-,$$(call job_readings,$$*))
	@[ $(words $^) -gt 0 ] || { echo "check-readings-job-$*: no runs" >&2; exit 1; }
	@echo "check-readings-job-$*: $(words $^) runs match their references"

reading-jobs:
	@python3 -I -c 'import json, sys; print(json.dumps(sys.argv[1:]))' $(READING_JOBS)

$(OUT)/readings/%.flags: FORCE
	@mkdir -p $(dir $@)
	@echo '$(READ_$*)' | cmp -s - $@ || echo '$(READ_$*)' > $@

$(OUT)/readings/%.readings: $(OUT)/$$(call reading_image,$$*)_tb $(OUT)/readings/%.flags
	@mkdir -p $(dir $@)
	vvp -n $< $(READ_$*) +probe | grep -v '\$$finish called' > $@

check-readings-%: $(OUT)/readings/%.readings
	@diff -u $(HERE)/ref/$*.readings $< && echo "check-readings $*: matches reference"

# An image's netlist under differential.py's stimulus (<image>_stimulus.v,
# its body stimulus.vh).
STIMULUS := $(HERE)/stimulus.vh $(HERE)/differential.py

$(OUT)/%_stimulus: $(OUT)/%.v $(MODELS) $(HERE)/%_stimulus.v $(HERE)/stimulus.vh
	iverilog -g2005 -Wall -I $(HERE) -o $@ $(MODELS) $< $(HERE)/$*_stimulus.v

# A long run on differential.py's stimulus, <image>.<case>, with the
# divider probed.
$(patsubst %,$(OUT)/readings/%.readings,$(STIMULUS_READINGS)): \
  $(OUT)/readings/%.readings: $(OUT)/$$(call reading_image,$$*)_stimulus $(STIMULUS)
	@mkdir -p $(dir $@)
	python3 -I $(HERE)/differential.py --image $(call reading_image,$*) \
	  --stimulus $(patsubst $(call reading_image,$*).%,%,$*) > $(OUT)/readings/$*.stim
	vvp -n $< +stimulus=$(OUT)/readings/$*.stim +probe | grep -v '\$$finish called' > $@

# The emulator's differential fixtures, each regenerated from its image's
# netlist and diffed with the committed one, which the emulator's tests
# read: each case a target, $(OUT)/differential/<image>/<case>.case, so
# that -j runs them side by side.  differential.py names the images and
# their fixtures.
DIFFERENTIAL_IMAGES := $(shell python3 -I $(HERE)/differential.py --images | cut -d' ' -f1)
differential_fixture = $(shell python3 -I $(HERE)/differential.py --images | sed -n 's/^$(1) //p')
differential_cases = $(shell python3 -I $(HERE)/differential.py --image $(1) --list)
differential_image = $(firstword $(subst /, ,$(1)))

$(OUT)/differential/%.case: $(OUT)/$$(call differential_image,$$*)_stimulus $(STIMULUS)
	@mkdir -p $(dir $@)
	python3 -I $(HERE)/differential.py --image $(call differential_image,$*) \
	  --netlist $(OUT)/$(call differential_image,$*).v --binary $< \
	  --built --jobs 1 --only $(notdir $*) $@

$(OUT)/differential/%.fixture: \
  $$(addprefix $(OUT)/differential/$$*/,$$(addsuffix .case,$$(call differential_cases,$$*)))
	cat $^ > $@

check-differential: $(addprefix check-differential-,$(DIFFERENTIAL_IMAGES))

check-differential-%: $(OUT)/differential/%.fixture
	@diff -u $(call differential_fixture,$*) $< \
	  && echo "check-differential $*: the emulator's fixture matches"

# The netlists the emulator's LCA model executes (lcanet.py), each
# regenerated from its bitstream's decode and diffed with the one the
# emulator's crate carries, as the differential fixture is: the emulator
# reads no decoder, so these are its only route to the bitstream's logic.
LCA_IMAGES := z3805a 58503a-z3801a 58503b z3815a z3816a z3817a
LCA_DIR    := crates/smartclock-emu/src/board/fpga

$(OUT)/%.netlist: $(OUT)/%.json $(HERE)/lcanet.py $(BITDIR)/%.bit
	python3 -I $(HERE)/lcanet.py $< --bitstream $(BITDIR)/$*.bit > $@

check-lca: $(addprefix check-lca-,$(LCA_IMAGES))

check-lca-%: $(OUT)/%.netlist
	@diff -u $(LCA_DIR)/$*.netlist $< && echo "check-lca $*: the emulator's netlist matches"

# Each bitstream built again from its Verilog and its routing file alone,
# which must give the same bytes.  Needs Yosys.
$(OUT)/rebuilt/%.bit: $(OUT)/%.v $(OUT)/%.routing.json
	@mkdir -p $(dir $@)
	$(XC3000_TOOLS) build $^ $@

check-rebuild: $(addprefix check-rebuild-,$(BITSTREAMS))

check-rebuild-%: $(OUT)/rebuilt/%.bit
	@cmp $(BITDIR)/$*.bit $< && echo "check-rebuild $*: the same bytes from its Verilog and routing"

# The behavioral source's top for a design, BEHAVIORAL_<image>, proved
# equal to that image's decode (prove.py), and the proof's own test: each
# of its listed changes to either design or to mapping.v is refused.
# Needs Yosys.
BEHAVIORAL_IMAGES        := z3805a 58503a-z3801a
BEHAVIORAL_z3805a        := z3805a_counter
BEHAVIORAL_58503a-z3801a := z3801a_counter

check-behavioral: $(addprefix check-behavioral-,$(BEHAVIORAL_IMAGES))

check-behavioral-%: $(OUT)/%.v $(OUT)/xc3000.v $(HERE)/prove.py $(wildcard $(HERE)/behavioral/*.v)
	@python3 -I $(HERE)/prove.py $(BEHAVIORAL_$*) $(OUT)/$*.v $(OUT)/xc3000.v
	@python3 -I $(HERE)/prove.py --self-test $(BEHAVIORAL_$*) $(OUT)/$*.v $(OUT)/xc3000.v

# BITSTREAM from VERILOG and ROUTING, a design's two files, edited or not
# (docs/firmware/fpga-toolchain.md, "From a bitstream to Verilog and
# back").  Needs Yosys.
build: check-decoder
	@[ -n "$(VERILOG)" ] && [ -n "$(ROUTING)" ] && [ -n "$(BITSTREAM)" ] \
	  || { echo "build: give VERILOG=, ROUTING= and BITSTREAM=" >&2; exit 2; }
	$(XC3000_TOOLS) build "$(VERILOG)" "$(ROUTING)" "$(BITSTREAM)"

FORCE:

clean:
	rm -rf $(OUT)
