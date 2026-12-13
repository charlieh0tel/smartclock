# The BDM flasher's bench trial

`tools/bdm`'s trial on a 58503A through the mc683xx BDM pod, 2026-11-22,
and its adversarial review.  [`tools/bdm/README.md`](../../tools/bdm/README.md)
has the tool.

## A bench trial

The rule: the firmware never runs mid-procedure.  Every run begins
with its own reset entry (RESET with BKPT held), and none resets the
unit to run or resumes it; between runs the unit stays stopped, and no
one starts it until the last step.  If the firmware does run between
steps, the next run's reset entry still starts clean, but the run that
was interrupted is suspect: begin again at step 1.

It needs: `make bdm-routine`; the pod module in an environment (`tools/bdm/README.md`, "The pod
adapter");
the owner's choice of unit, a spare first being the safer; and the
unit's own image, which step 1 confirms.  With the unit's image (the
3704, say) and a folder for the trial image:

```
PY=target/bdm-venv/bin/python
IMAGE=third_party/firmware/images/58503a-3704.bin
SHA=$(sha256sum "$IMAGE" | cut -d' ' -f1)
mkdir -p captures/bdm
```

1. **Dry run.**

   ```
   $PY -I tools/bdm/flash_host.py --pod usb --image "$IMAGE" --dry-run
   ```

   Success: the SIM's entry state and every chip select read back, the
   routine and vector table read back, the image's lane sums holding,
   the dump's SHA-256 `$SHA`, "sector pairs to write: none",
   and the last line saying the CPU is stopped in background mode.  No
   flash command, no code run.  If the SHA-256 is another image's
   (`sha256sum third_party/firmware/images/58503a-*.bin`), that image
   is the unit's: use it as `$IMAGE` from here on.

2. **Identify.**

   ```
   $PY -I tools/bdm/flash_host.py --pod usb --image "$IMAGE" --identify
   ```

   Success: as step 1, and for both pairs manufacturer `0x0101`,
   device `0x2020` and protection all zero.  It is the first code the
   CPU runs, sending only autoselect and read/reset, and proves the
   call: registers, VBR, the run, BGND and the PC after it.

3. **A trial write**: the unit's image with the first word of the blank
   sector pair `0x70000` changed and the lane sums fixed.  Step 1 showed
   the flash holds `$IMAGE`, so the plan is against it.

   ```
   python3 -I tools/bdm/trial_image.py "$IMAGE" captures/bdm/trial.bin
   python3 -I tools/bdm/flash_host.py --plan "$IMAGE" captures/bdm/trial.bin
   $PY -I tools/bdm/flash_host.py --pod usb --image captures/bdm/trial.bin --write
   ```

   Success: the lane sums hold; the dump's SHA-256 `$SHA`;
   the plan is `0x70000` and `0x78000`, pair 2's blank pair and the one
   holding its sums; each is erased, programmed and verified; the flash's SHA-256 is the trial image's and the run says
   success, then that the CPU is stopped.

4. **The original back.**

   ```
   $PY -I tools/bdm/flash_host.py --pod usb --image "$IMAGE" --write
   ```

   Success: the dump's SHA-256 the trial image's, the same
   two sector pairs, the flash's SHA-256 `$SHA`, success, the CPU
   stopped.

5. Then, by hand and only then, the pod's reset and run: the primary
   boots.

**Recovery.**  These steps write only pair 2's sector pairs
`0x70000` and `0x78000`, never the vectors, boot code and installer
below `0x10000`.  A step that fails leaves those two at worst erased
or half written and the sums wrong: the boot check then fails, and the
unit boots into the installer, which `smartclock-cli flash` can
reflash.  An image that differs below `0x10000` is written there too;
a failed write of those sector pairs leaves a unit that only BDM, or
pulling the socketed parts, can recover.  BDM does not need valid
flash: a reset entry stops the CPU before its first instruction, so
the host can always start again from step 1 and write the image back
with step 4's command.  After a time-out or a reset while running, the
CPU may still run the routine and a part may still be erasing, which
a reset does not stop (the parts have no RESET pin): reset into BDM,
and trust no read until a dry run's dump is stable.  Last resort: the
parts are socketed.

## Seen on the bench

On 2026-11-22 steps 1 to 5 ran in order, each passing, on
a 58503A with firmware 3704-C, through the mc683xx BDM pod: its Python
module `mc683xx_bdm` 0.3.0, protocol 11, opened on Linux as
`Pod("usb")`, DSCLK at the pod's default, 1 MHz (this unit's limit is
3 MHz).

1. Dry run: the dump's SHA-256 that of `58503a-3704.bin`.
2. Identify: for both pairs manufacturer `0x0101`, device `0x2020`,
   protection all zero.
3. Trial write: sector pairs `0x70000` and `0x78000` erased,
   programmed and verified; the flash's SHA-256 the trial image's.
4. The original back: the same two pairs; the flash's SHA-256 the
   3704 image's again, which a further dry run confirmed.
5. The pod's reset: the primary booted and answered `*IDN?`.

SIMCR read `0x60cf` at every reset entry; the system clock was
8388608 Hz.  In that run a dry run or an identify, each with its
512 KiB dump, took about 10 s, and each two-pair write, with its dump
before and the whole flash's hash after, about 25 s: times seen at the
bench, not figures any check gives.

The pod's behavior, unknown until then: the routine's BGND comes back
as an entry of its own, distinct from a breakpoint and a double bus
fault; closing the pod leaves the CPU stopped in background mode, as
it did across the five runs; and `go` after a reset entry needs
nothing beyond the host's own setup.

Not yet seen: a reset while the routine runs (the adapter's polling of
the RESET line), any failure path on hardware, a write below
`0x10000`, a whole-image write.  Nor anything a passing run cannot
show: the poll and erase margins and the DQ7 lag the routine allows
for, the wiring of WE#, an interrupt at level 7, electrical behavior.

## Adversarial review

**What breaks.**  Running code at all: once the CPU runs, the pod has
no control until BGND.  Against that: SYPCR (watchdog off, bus monitor
on), interrupts masked, every vector to BGND, finish's guard against
its own faults, and the host's timeout.  A routine that never returns
(a fault in the handler's own stack, a level-7 storm) leaves the host
waiting out its timeout and then touching nothing; only a reset ends
it, and a part erasing then keeps erasing.  Nothing guards the boot
region below `0x10000`: an image that differs there is written there,
and a failure mid-write leaves the unit to BDM or the socketed parts.
Nothing checks that an image is a 58503A's: the tool writes what it is
given, a Z3801A's included, and the lane sums, which prove an image
only self-consistent, are reported, not enforced.

**What it costs.**  Each trial is a reset entry, a cold start of the
oscillator loop.  The poll limits assume the fastest possible poll, so
without DQ5 a failed erase runs several times its 25 s before the
routine gives up, and the host's wait is longer still.  Building needs
the m68k binutils; the tests need uv and mc683xx.

**What it forecloses.**  Little: the routine uses the same chip-select
map as direct BDM writes, which stay possible.  The register interface
is a contract between the routine and the host, versioned together
through the routine's JSON.
