# Firmware

This tree is split by kind, not by image (`PLAN.md`, "Firmware
layout").  `images/` is what we were given: the vendors' ROM images
(`IMAGE.bin`), the console log one was rebuilt from, the EEPROM dumps
in `eeprom/` and the FPGA bitstreams in `fpga/`.  `decompiled/IMAGE/`
is what Ghidra made from an image, exported by `tools/ghidra/`.
`rewritten/` is what we wrote: `common/`, the C several images share (918
functions and 214 static helpers, `make check-common`),
and `IMAGE/`, an image's own C, its type header and layout check in
`types/`.  `analysis/IMAGE/` is what we learned about each ROM: its
names files, modules, SCPI handlers and trees' rows, result names and
allowlists.  `include/` holds the image-independent headers (the
MC68331's, the 68681's, the kernel's signals), `ghidra/` the Ghidra
archive the exports come from, and the `Makefile` the checks and
generated files (`make -C third_party/firmware help`).  What is the
vendors' and what is ours is in `third_party/NOTICE`; how the work is
done, in `docs/firmware/`.  Unlike the rest of `third_party/`,
`decompiled/`, `rewritten/` and `analysis/` are not vendor material but
derived from the vendor images.

| Image | `images/` | `decompiled/` | `rewritten/` | `analysis/` |
|---|---|---|---|---|
| Z3805A 3543B | `z3805a-3543b.bin` | `z3805a-3543b/` | `z3805a-3543b/` | `z3805a-3543b/` |
| 58503A 3704 | `58503a-3704.bin` | `58503a-3704/` | `58503a-3704/` | `58503a-3704/` |
| Z3801A 3543 | `z3801a-3543.bin` | `z3801a-3543/` | `z3801a-3543/` | `z3801a-3543/` |
| 58503A 3633 | `58503a-3633.bin` | | | |
| 58503B 1.01.04 | `58503b-1.01.04.bin`, `58503b-L85376-console.log` | `58503b-1.01.04/` | `58503b-1.01.04/` | `58503b-1.01.04/` |
| Z3815A 4010 | `z3815a-4010.bin` | `z3815a-4010/` | `z3815a-4010/` | `z3815a-4010/` |
| Z3816A 4001 | `z3816a-4001.bin` | `z3816a-4001/` | `z3816a-4001/` | `z3816a-4001/` |
| Z3817A 3752 | `z3817a-3752.bin` | `z3817a-3752/` | `z3817a-3752/` | `z3817a-3752/` |
| Z3805A 1.01.03 | `z3805a-1.01.03.bin` | `z3805a-1.01.03/` | `z3805a-1.01.03/` | `z3805a-1.01.03/` |

Other material: `images/58501a-prototype/` holds a unit that is not a
production model, apart so that no check over `images/*.bin` takes
it: the 58501A, an early prototype relative of the 58503A, its image
and EEPROM
([`docs/firmware/58501a.md`](../../docs/firmware/58501a.md)).
`images/z3809a-prototype/` holds another, apart for the same reason:
the Z3809A, a prototype GPS measurements synchronization module, its
image and EEPROM
([`docs/firmware/z3809a.md`](../../docs/firmware/z3809a.md)).
`images/experimental/` holds an image the project assembled from two
of the vendors', apart for the same reason: `58503a-6650.bin`, the
58503A's 3704 with the Z3805A's FPGA design in place of its own and
its revision string made 6650
([`docs/58503a-second-1pps.md`](../../docs/58503a-second-1pps.md)).
