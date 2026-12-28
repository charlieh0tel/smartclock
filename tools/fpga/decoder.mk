# The decoder the FPGA tools read bitstreams with, xc3000-decode, and the
# rest of its repository, xc3000-tools, which writes a decode as Verilog
# and the models it instantiates, pinned by commit
# (docs/firmware/fpga-toolchain.md, "The decoder").  The top Makefile,
# tools/fpga/Makefile and tools/fpga/page.py read the pin here,
# so it is in one place.  DECODER_REPO may name another source of the
# same commit, a local clone's file:// URL.
DECODER_REPO   ?= https://github.com/charlieh0tel/xc3000-tools
DECODER_COMMIT ?= 233057b108cf08e332818389d466aa945c5eb232
CARGO          ?= cargo
DECODER_ROOT   := target/fpga/xc3000-tools
DECODER        := $(DECODER_ROOT)/bin/xc3000-decode
XC3000_TOOLS   := $(DECODER_ROOT)/bin/xc3000-tools
# What depends on the decoder depends on this, so that a new pin builds
# it and decodes again.
DECODER_STAMP  := $(DECODER_ROOT).commit-$(DECODER_COMMIT)

$(DECODER_STAMP):
	@rm -f $(DECODER_ROOT).commit-*
	$(CARGO) install --quiet --locked --force --git $(DECODER_REPO) --rev $(DECODER_COMMIT) --root $(DECODER_ROOT)
	$(decoder_verify)
	@touch $@

# That both commands are the pinned commit's, built with no local change,
# as they say themselves: run on every decode and every `check`, not only
# when they are built.
define decoder_verify
	@for command in $(DECODER) $(XC3000_TOOLS); do \
	  case "$$($$command --version)" in \
	    *"($(DECODER_COMMIT))") ;; \
	    *) echo "decoder.mk: $$command is not $(DECODER_COMMIT)'s" >&2; exit 1;; \
	  esac; \
	done
endef
