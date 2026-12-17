//! A run saved and restored in one process (docs/emulator.md,
//! "Snapshots"): the restored run goes on as the run saved did, the
//! snapshot holds none of the firmware, and a snapshot damaged anywhere
//! is refused or taken, never a panic.  The command line's tests are
//! `tests/snapshot.rs`.

use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;

use mc683xx_board::time::Time;
use mc683xx_target::Address;
use mc683xx_target::FunctionCode;
use mc683xx_target::Size;

use super::Error;
use super::Run;
use super::SnapshotError;
use super::load::Loaded;
use super::snapshot::LENGTH_BYTES;
use super::snapshot::MAGIC;
use super::snapshot::SHORTEST_RUN;
use super::snapshot::WINDOW;
use super::tests::config;
use crate::config::Eeprom;
use crate::config::HostPort;
use crate::config::RunConfig;
use crate::files::Disk;
use crate::host::Unserved;

/// The 58503A's image, whose board file has no SCI.
const HP58503A: &str = "third_party/firmware/images/58503a-3704.bin";
/// The Z3816A's image, whose host port is the SCI.
const Z3816A: &str = "third_party/firmware/images/z3816a-4001.bin";

/// Where the runs save, board seconds since the run's start: the
/// firmware booted and the synthetic engine heard, and later.
const FIRST: f64 = 6.5;
const SECOND: f64 = 9.0;

/// A run of `image` that may save: its EEPROM in memory.
fn savable(image: &str, name: &str) -> RunConfig {
    let mut config = config(image, name);
    config.eeprom = Eeprom::Memory { protected: None };
    config
}

/// `config`'s run started.
fn start(config: RunConfig) -> Run {
    Run::start(
        config,
        &mut Unserved,
        Rc::new(Disk),
        jiff::Timestamp::UNIX_EPOCH,
    )
    .expect("started")
}

/// `config`'s run restored from `snapshot`.
fn restore(config: RunConfig, snapshot: &[u8]) -> Result<Run, Error> {
    Run::restore(
        config,
        &mut Unserved,
        Rc::new(Disk),
        jiff::Timestamp::UNIX_EPOCH,
        snapshot,
    )
}

/// `run` run to `seconds` of board time and saved.
fn saved_at(run: &mut Run, seconds: f64) -> Vec<u8> {
    run.step_until(Some(Time::from_secs_f64(seconds)))
        .expect("a step");
    run.save().expect("saved")
}

/// A run saved, then restored in a fresh `Run`, comes to the same state
/// as the run it was saved from going on, to the byte.
#[test]
fn a_restored_run_goes_on_as_the_run_saved() {
    let mut run = start(savable(HP58503A, "snapshot-goes-on"));
    let first = saved_at(&mut run, FIRST);
    let second = saved_at(&mut run, SECOND);
    let mut restored = restore(savable(HP58503A, "snapshot-restored"), &first).expect("restored");
    assert_eq!(restored.save().expect("saved"), first, "as saved");
    assert_eq!(saved_at(&mut restored, SECOND), second);
}

/// No run of the image's bytes `SHORTEST_RUN` long is in a snapshot
/// but one whose every window of `WINDOW` bytes at a multiple of it in
/// the image is one byte repeated: zeros, erased flash.
#[test]
fn a_snapshot_holds_none_of_the_firmware() {
    let config = savable(HP58503A, "snapshot-no-firmware");
    let image = config.image.clone();
    let snapshot = saved_at(&mut start(config), FIRST);
    let windows: HashSet<&[u8]> = snapshot.windows(SHORTEST_RUN).collect();
    let found = image
        .windows(SHORTEST_RUN)
        .enumerate()
        .position(|(start, run)| {
            let first = start.next_multiple_of(WINDOW) - start;
            let varied = run[first..]
                .as_chunks::<WINDOW>()
                .0
                .iter()
                .any(|window| window.iter().any(|&byte| byte != window[0]));
            varied && windows.contains(run)
        });
    assert_eq!(
        found, None,
        "the image's bytes from there are in the snapshot"
    );
}

/// A memory the image fills that the firmware rewrote is kept whole, and
/// a restore puts back the bytes the firmware wrote, not the image's.
#[test]
fn a_memory_the_firmware_rewrote_is_kept() {
    let config = savable(HP58503A, "snapshot-rewritten");
    let memory = Loaded::new(&config, Rc::new(Disk))
        .expect("loaded")
        .imaged_memories()
        .into_iter()
        .next()
        .expect("a memory the image fills");
    let mut run = start(config);
    run.step_until(Some(Time::from_secs_f64(FIRST)))
        .expect("a step");
    let rewritten = {
        let mut live = run.runner.as_mut().expect("running").live();
        let bytes = live.memory_mut(&memory).expect("the memory");
        bytes[0] = !bytes[0];
        bytes.to_vec()
    };
    let snapshot = run.save().expect("saved");
    let mut restored =
        restore(savable(HP58503A, "snapshot-rewritten-restored"), &snapshot).expect("restored");
    let restored_bytes = restored
        .runner
        .as_mut()
        .expect("running")
        .live()
        .memory(&memory)
        .expect("the memory")
        .to_vec();
    assert_eq!(restored_bytes, rewritten);
}

/// A run whose options shape another board is refused, naming the
/// option and both values.
#[test]
fn a_run_of_other_options_is_refused_by_name() {
    let config = savable(HP58503A, "snapshot-seed");
    let seed = config.seed;
    let snapshot = saved_at(&mut start(config), FIRST);
    let mut other = savable(HP58503A, "snapshot-seed-other");
    other.seed = seed + 1;
    let refused = restore(other, &snapshot).expect_err("refused");
    assert_eq!(
        refused.to_string(),
        format!("the snapshot's --seed is {seed}, this run's {}", seed + 1)
    );
}

/// A snapshot whose header or run's side has any byte altered, or that
/// is cut short anywhere, is refused or taken, never a panic, and a
/// sample of altered bytes in the board's snapshot too.
#[test]
fn a_damaged_snapshot_is_refused_or_taken() {
    let snapshot = saved_at(&mut start(savable(HP58503A, "snapshot-damaged")), FIRST);
    let board = board_section(&snapshot);
    let take = |bytes: &[u8]| {
        let _ = restore(savable(HP58503A, "snapshot-damaged-restored"), bytes);
    };
    for at in 0..board {
        let mut altered = snapshot.clone();
        altered[at] ^= 0xff;
        take(&altered);
    }
    for at in (board..snapshot.len()).step_by(BOARD_SAMPLE) {
        let mut altered = snapshot.clone();
        altered[at] ^= 0xff;
        take(&altered);
    }
    for length in (0..board).chain((board..snapshot.len()).step_by(BOARD_SAMPLE)) {
        assert!(
            restore(
                savable(HP58503A, "snapshot-cut-restored"),
                &snapshot[..length]
            )
            .is_err(),
            "cut to {length} bytes"
        );
    }
}

/// One byte in this many of the board's snapshot is altered.
const BOARD_SAMPLE: usize = 997;

/// Where the board's section starts in `snapshot`: past the magic, the
/// container's version and the first two sections, each a length before
/// its bytes.
fn board_section(snapshot: &[u8]) -> usize {
    let mut at = MAGIC.len() + size_of::<u32>();
    for _ in 0..2 {
        let length = snapshot[at..at + LENGTH_BYTES]
            .try_into()
            .map(u64::from_le_bytes)
            .expect("a length");
        at += LENGTH_BYTES + usize::try_from(length).expect("a length");
    }
    at
}

/// Bytes that are no snapshot are refused as such.
#[test]
fn bytes_that_are_no_snapshot_are_refused() {
    let refused = restore(savable(HP58503A, "snapshot-none"), b"#!/bin/sh\n");
    assert!(
        matches!(refused, Err(Error::Snapshot(SnapshotError::NotSnapshot))),
        "{refused:?}"
    );
}

/// The script `steps` for the test `name`, in the temporary directory,
/// for a run of `config`'s.
fn scripted(mut config: RunConfig, name: &str, steps: &str) -> (RunConfig, PathBuf) {
    let path = std::env::temp_dir().join(format!(
        "smartclock-emu-{name}-{}.script",
        std::process::id()
    ));
    std::fs::write(&path, steps).expect("the script");
    config.host = HostPort::Script(path.clone());
    (config, path)
}

/// The 58503A locked, by the lock's definition (`lock.rs`), when it is
/// saved, its oscillator stepped before the save: a run restored from
/// the snapshot in a fresh `Run` goes on as the run saved does, to the
/// byte at the end.
#[test]
#[ignore = "slow: about 140 s of board time to lock; make emulator-slow"]
fn the_58503a_saved_locked_goes_on_as_it_was() {
    const STEP: &str = "at 140\nevent ocxo-step 1e-9\n";
    const AFTER: &str = "at 150\nsend *IDN?\n";
    const SAVE: f64 = 145.0;
    const END: f64 = 170.0;
    let locked = |name: &str, steps: &str| {
        let mut config = savable(HP58503A, name);
        config.skip_warm_up = true;
        scripted(config, name, steps)
    };
    let (config, saved_script) = locked("snapshot-locked", &format!("{STEP}{AFTER}"));
    let mut run = start(config);
    let at_save = saved_at(&mut run, SAVE);
    assert!(
        run.runner.as_mut().expect("running").lock_shown(),
        "not locked at {SAVE} s"
    );
    let at_end = saved_at(&mut run, END);
    // the steps before the save as comments, so that those after keep
    // their lines
    let skipped: String = STEP.lines().map(|_| "#\n").collect();
    let (config, restored_script) =
        locked("snapshot-locked-restored", &format!("{skipped}{AFTER}"));
    let mut restored = restore(config, &at_save).expect("restored");
    assert_eq!(saved_at(&mut restored, END), at_end);
    for path in [saved_script, restored_script] {
        let _ = std::fs::remove_file(path);
    }
}

/// The Z3816A's SCI held in break by a script, the hand-modeled design
/// in place of its board file's LCA model, which does not save: a save
/// is refused while the break is held, and one taken at its release,
/// the SCI still receiving the break given ahead of it, goes on in a
/// fresh `Run` as the run saved does, to the byte at the end.
#[test]
fn a_run_saved_in_a_break_on_the_sci_goes_on_as_it_was() {
    const BREAK: &str = "at 16\nbreak 0.2\n";
    const AFTER: &str = "at 18\nsend *IDN?\n";
    const HELD: f64 = 16.1;
    const RELEASED: f64 = 16.201;
    const END: f64 = 20.0;
    let held = |name: &str, steps: &str| {
        let mut config = savable(Z3816A, name);
        config.fpga_design = Some("unmodeled".to_owned());
        config.time_code_off = true;
        scripted(config, name, steps)
    };
    let (config, saved_script) = held("snapshot-break", &format!("{BREAK}{AFTER}"));
    let mut run = start(config);
    run.step_until(Some(Time::from_secs_f64(HELD)))
        .expect("a step");
    assert!(
        matches!(run.save(), Err(SnapshotError::Busy(_))),
        "saved while held"
    );
    run.step_until(Some(Time::from_secs_f64(RELEASED)))
        .expect("a step");
    let status = sci_status(&mut run);
    assert_ne!(status & SCSR_RAF, 0, "the break over: {status:#06x}");
    assert_eq!(status & SCSR_IDLE, 0, "idle: {status:#06x}");
    let at_save = run.save().expect("saved");
    let at_end = saved_at(&mut run, END);
    let (config, restored_script) = held("snapshot-break-restored", AFTER);
    let mut restored = restore(config, &at_save).expect("restored");
    assert_eq!(sci_status(&mut restored), status);
    assert_eq!(saved_at(&mut restored, END), at_end);
    for path in [saved_script, restored_script] {
        let _ = std::fs::remove_file(path);
    }
}

/// SCSR, from the chip's module base, and its RAF and IDLE (MC68331UM
/// D.4.6).
const SCSR: u32 = 0xc0c;
const SCSR_RAF: u16 = 1 << 5;
const SCSR_IDLE: u16 = 1 << 4;

/// `run`'s SCSR as the firmware would read it.
fn sci_status(run: &mut Run) -> u16 {
    let live = run.runner.as_mut().expect("running").live();
    let chip = live.board().chip();
    let address = Address(chip.sim().module_base().0 + SCSR);
    let value = chip
        .peek(address, Size::Word, FunctionCode::SupervisorData)
        .expect("peeked");
    u16::try_from(value).expect("a word")
}
