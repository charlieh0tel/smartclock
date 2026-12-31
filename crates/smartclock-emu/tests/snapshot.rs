//! A run saved and restored from the command line (docs/emulator.md,
//! "Snapshots"), on each hand-modeled board: run A straight on; run A'
//! saved at T1 and going on; run B saved at T1 and stopped there, then
//! restored in a fresh process and run on.  From the save on, the
//! traces and the transcripts are A's to the byte, and so is a snapshot
//! at the end.  The locked case is `mc683xx/snapshot_tests.rs`'s,
//! which reads the lock's definition.  Only with `mc683xx`.

#![cfg(feature = "mc683xx")]

mod common;

use std::path::Path;
use std::process::Command;

use common::HP58503A;
use common::MC683XX;
use common::Receiver;
use common::Scratch;
use common::Z3801A;
use common::Z3805A;
use common::Z3805A_10103;
use common::Z3817A;
use common::repository;
use common::script;

/// The synthetic engine's UTC at power-up, fixed, so that the run
/// repeats (docs/emulator.md, "Scripts").
const GPS_START: &str = "2026-10-22T12:00:00Z";

/// What starts each record of the snapshot's own, whose file the run's
/// is.
const SNAPSHOT_RECORD: &str = "smartclock-emu: snapshot ";

/// What a case runs: the receiver and the options that make its board,
/// those that trace it, the script's steps before the save and after
/// it, each after's an `at`, the save's time and the run's end, board
/// seconds.
struct Case<'a> {
    name: &'a str,
    receiver: Receiver,
    options: &'a [&'a str],
    before: &'a str,
    after: &'a str,
    save: &'a str,
    end: &'a str,
}

/// What a run of the emulator left: its transcript, its trace, and the
/// snapshot it saved at its end.
struct Ran {
    transcript: Vec<u8>,
    trace: Vec<String>,
    snapshot: Vec<u8>,
}

/// The options that put `receiver` on its board file, those its image
/// does not pick, and its SCI, where it has one, on a port the system
/// picks.
fn board_options(receiver: Receiver) -> Vec<String> {
    let board = (receiver.image() == Z3817A.image()).then(|| {
        [
            "--model".to_owned(),
            "z3805a".to_owned(),
            "--board".to_owned(),
            repository("boards/z3817a.toml").display().to_string(),
        ]
    });
    let sci = receiver
        .serves_sci(MC683XX)
        .then(|| ["--sci".to_owned(), ANY_PORT.to_owned()]);
    board
        .into_iter()
        .flatten()
        .chain(sci.into_iter().flatten())
        .collect()
}

/// A loopback port the system picks.
const ANY_PORT: &str = "127.0.0.1:0";

/// The emulator run on `receiver`'s image, its EEPROM in memory, with
/// `options`, saving to `saved` at `save`: what it left.
fn emulate(receiver: Receiver, options: &[String], saved: &Path, save: &str) -> Ran {
    let output = Command::new(env!("CARGO_BIN_EXE_smartclock-emu"))
        .arg(receiver.image())
        .arg("--deterministic")
        .args(options)
        .arg("--save-state")
        .arg(saved)
        .args(["--save-at", save])
        .output()
        .expect("the emulator runs");
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "{}: {}",
        output.status,
        errors.lines().last().unwrap_or_default()
    );
    Ran {
        transcript: output.stdout,
        trace: errors.lines().map(str::to_owned).collect(),
        snapshot: std::fs::read(saved).expect("the snapshot"),
    }
}

/// `trace` from the line after the snapshot record `step`'s on.
fn after_snapshot<'a>(trace: &'a [String], step: &str) -> &'a [String] {
    let at = trace
        .iter()
        .position(|line| line.starts_with(SNAPSHOT_RECORD) && line.contains(step))
        .unwrap_or_else(|| panic!("no {step} record"));
    &trace[at + 1..]
}

/// `trace` without the snapshot's records and the lines naming the
/// ports, which the system picks.
fn without_snapshots(trace: &[String]) -> Vec<&String> {
    trace
        .iter()
        .filter(|line| !line.starts_with(SNAPSHOT_RECORD) && !line.contains(PORT_RECORD))
        .collect()
}

/// What the line naming a port the emulator serves holds.
const PORT_RECORD: &str = " port on ";

/// `case` run straight on, saved and going on, and saved, stopped and
/// restored: each the same from the save on.
fn check(case: &Case<'_>) {
    let both = script(case.name, &format!("{}{}", case.before, case.after));
    // the steps before the save as comments, so that the steps after
    // it keep their lines
    let skipped: String = case.before.lines().map(|_| "#\n").collect();
    let after = script(
        &format!("{}-after", case.name),
        &format!("{skipped}{}", case.after),
    );
    let shape: Vec<String> = board_options(case.receiver)
        .into_iter()
        .chain(
            ["--gps-start", GPS_START]
                .iter()
                .chain(case.options)
                .map(|&option| option.to_owned()),
        )
        .collect();
    let with_script = |path: &Path, end: &str| -> Vec<String> {
        let mut options = shape.clone();
        options.extend(
            [
                "--script",
                path.to_str().expect("a path"),
                "--stop-after",
                end,
            ]
            .map(str::to_owned),
        );
        options
    };
    let snapshot = |which: &str| Scratch::new(&format!("{}-{which}", case.name));

    let a_end = snapshot("a");
    let a = emulate(
        case.receiver,
        &with_script(&both.0, case.end),
        &a_end.0,
        case.end,
    );
    let a_save = snapshot("a-save");
    let a_saved = emulate(
        case.receiver,
        &with_script(&both.0, case.end),
        &a_save.0,
        case.save,
    );
    let b_save = snapshot("b-save");
    let b_saved = emulate(
        case.receiver,
        &with_script(&both.0, case.save),
        &b_save.0,
        case.save,
    );
    let b_end = snapshot("b");
    let mut restoring = with_script(&after.0, case.end);
    restoring.extend(["--restore-state".to_owned(), b_save.0.display().to_string()]);
    let b = emulate(case.receiver, &restoring, &b_end.0, case.end);

    assert_eq!(
        without_snapshots(&a_saved.trace),
        without_snapshots(&a.trace),
        "saving changed the run"
    );
    assert_eq!(a_saved.transcript, a.transcript, "saving changed the run");
    assert_eq!(
        b_saved.snapshot, a_saved.snapshot,
        "stopping changed the save"
    );
    assert_eq!(
        without_snapshots(after_snapshot(&b.trace, "step=restore")),
        without_snapshots(after_snapshot(&a_saved.trace, "step=save")),
        "the restored run's trace"
    );
    assert_eq!(
        [b_saved.transcript, b.transcript].concat(),
        a.transcript,
        "the restored run's transcript"
    );
    assert!(b.snapshot == a.snapshot, "the restored run's end");
}

/// The 58503A with its oscillator's warm-up skipped, its 1 PPS jittered
/// and its error reported from before the save, a key pressed at it, which the save holds
/// for the firmware to read, and the truth traced.
#[test]
fn the_58503a_goes_on_with_jitter_and_a_key() {
    check(&Case {
        name: "snapshot-58503a",
        receiver: HP58503A,
        options: &["--skip-warm-up", "--trace", "truth", "--indicators"],
        before: "at 6\nevent pps-jitter 50\nat 9.2\nevent pps-sawtooth -12\nat 9.37\nkey status\n",
        after: "at 12\nsend *IDN?\nat 14\nkey time\n",
        save: "9.37",
        end: "16",
    });
}

/// The Z3801A with its oscillator stepped before the save, a change to
/// the sky after it, and its host line traced.
#[test]
fn the_z3801a_goes_on_with_a_step_and_a_change() {
    check(&Case {
        name: "snapshot-z3801a",
        receiver: Z3801A,
        options: &[
            "--skip-warm-up",
            "--gps-change",
            "signal=all:none at=12",
            "--trace",
            "serial",
        ],
        before: "at 7\nevent ocxo-step 1e-9\n",
        after: "at 13\nsend *IDN?\n",
        save: "9.5",
        end: "16",
    });
}

/// The Z3805A with its position noisy, the engine silent across the
/// save, and the engine's line traced.
#[test]
fn the_z3805a_goes_on_through_silence() {
    check(&Case {
        name: "snapshot-z3805a",
        receiver: Z3805A,
        options: &[
            "--gps-horizontal-noise",
            "5",
            "--gps-vertical-noise",
            "10",
            "--trace",
            "gps-serial",
        ],
        before: "at 8\nevent gps-silent\n",
        after: "at 12\nevent gps-back\n",
        save: "10",
        end: "16",
    });
}

/// The Z3805A 1.01.03 power cycled before the save and after it.
#[test]
fn the_z3805a_10103_goes_on_through_power_cycles() {
    check(&Case {
        name: "snapshot-z3805a-10103",
        receiver: Z3805A_10103,
        options: &["--indicators"],
        before: "at 3\nevent power-cycle\n",
        after: "at 12\nevent power-cycle\n",
        save: "9",
        end: "18",
    });
}

/// The Z3817A on its board file, its warm-up running.
#[test]
fn the_z3817a_goes_on() {
    check(&Case {
        name: "snapshot-z3817a",
        receiver: Z3817A,
        options: &["--indicators"],
        before: "",
        after: "at 12\nsend *IDN?\n",
        save: "9",
        end: "15",
    });
}

/// Where the refusals' snapshot is saved: the firmware booting.
const EARLY: &str = "1";

/// The emulator on `image` with `options` refused: its standard error,
/// the error and its causes last.
fn refused(image: &Path, options: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_smartclock-emu"))
        .arg(image)
        .args(["--deterministic", "--stop-after", EARLY])
        .args(options)
        .output()
        .expect("the emulator runs");
    assert!(!output.status.success(), "taken: {options:?}");
    String::from_utf8_lossy(&output.stderr)
        .trim_end()
        .to_owned()
}

/// A 58503A's snapshot, early, saved to `saved`.
fn early_snapshot(saved: &Path) {
    let script = script("snapshot-early-script", "");
    let options = [
        "--gps-start",
        GPS_START,
        "--script",
        script.0.to_str().expect("a path"),
        "--stop-after",
        EARLY,
    ]
    .map(str::to_owned);
    emulate(HP58503A, &options, saved, EARLY);
}

/// What a restore refuses, each by name: an option given otherwise, the
/// options a snapshot cannot be made or restored with, another image
/// and another board file, and a file that is no snapshot.
#[test]
fn a_restore_refuses_another_run_by_name() {
    let saved = Scratch::new("snapshot-refusals");
    early_snapshot(&saved.0);
    let snapshot = saved.0.to_str().expect("a path");
    let image = HP58503A.image();
    let restoring = |options: &[&str]| {
        refused(
            &image,
            &[&["--restore-state", snapshot][..], options].concat(),
        )
    };
    let seed = restoring(&["--seed", "7"]);
    assert!(
        seed.contains("the snapshot's --seed is ") && seed.ends_with("this run's 7"),
        "{seed}"
    );
    let start = restoring(&["--gps-start", "2027-01-01T00:00:00Z"]);
    assert!(start.contains("--gps-start"), "{start}");
    assert!(
        restoring(&["--eeprom", snapshot]).contains("leave --eeprom out"),
        "a working file"
    );
    assert!(
        restoring(&["--gps", ANY_PORT]).contains("--gps's engine"),
        "an external engine"
    );
    let other = refused(&Z3801A.image(), &["--restore-state", snapshot]);
    assert!(
        other.contains("the snapshot's image's SHA-256 is "),
        "{other}"
    );
    let board_file = Scratch::new("snapshot-refusals-board");
    let mut text =
        std::fs::read_to_string(repository("boards/58503a.toml")).expect("the board file");
    text.push_str("# another board file\n");
    std::fs::write(&board_file.0, text).expect("written");
    let board = restoring(&["--board", board_file.0.to_str().expect("a path")]);
    assert!(
        board.contains("the snapshot's board file's SHA-256 is "),
        "{board}"
    );
    let image_path = image.to_str().expect("a path");
    let none = refused(&image, &["--restore-state", image_path]);
    assert!(none.contains("not an emulator snapshot"), "{none}");
}

/// A save on the LCA model is refused as the run starts, naming it, not
/// at `--save-at`; and a run that ends before `--save-at` says so.
#[test]
fn a_save_that_cannot_be_made_is_refused() {
    let saved = Scratch::new("snapshot-unsavable");
    let path = saved.0.to_str().expect("a path");
    let lca = refused(
        &HP58503A.image(),
        &[
            "--fpga-design",
            "lca",
            "--save-state",
            path,
            "--save-at",
            "100",
        ],
    );
    assert!(lca.contains("the LCA model"), "{lca}");
    let given = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/board/fpga/58503a-z3801a.netlist"
    );
    let netlist = saved.0.with_extension("netlist");
    let bitstream = saved.0.with_extension("bit");
    std::fs::copy(given, &netlist).expect("copied");
    std::fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../third_party/firmware/images/fpga/58503a-z3801a.bit"
        ),
        &bitstream,
    )
    .expect("copied");
    let lca = refused(
        &HP58503A.image(),
        &[
            "--fpga-netlist",
            netlist.to_str().expect("a path"),
            "--save-state",
            path,
            "--save-at",
            "100",
        ],
    );
    assert!(lca.contains("the LCA model"), "{lca}");
    for file in [netlist, bitstream] {
        std::fs::remove_file(file).expect("removed");
    }
    let late = refused(
        &HP58503A.image(),
        &["--save-state", path, "--save-at", "100"],
    );
    assert!(late.contains("before --save-at"), "{late}");
    assert!(!saved.0.exists(), "nothing written");
}

/// A script's `save` step saves as `--save-at` does at its time, and
/// one just before a `stop` is taken before the run ends; paced, it
/// ends the frame and saves there.
#[test]
fn a_scripts_save_step_is_save_at() {
    let by_option = Scratch::new("snapshot-step-option");
    let options = |path: &Path| {
        [
            "--gps-start",
            GPS_START,
            "--script",
            path.to_str().expect("a path"),
            "--stop-after",
            "5",
        ]
        .map(str::to_owned)
    };
    let empty = script("snapshot-step-empty", "");
    emulate(HP58503A, &options(&empty.0), &by_option.0, "2.5");
    let by_step = Scratch::new("snapshot-step-step");
    let at_end = Scratch::new("snapshot-step-end");
    let steps = script(
        "snapshot-step",
        &format!(
            "at 2.5\nsave {}\nat 4\nsave {}\nstop\n",
            by_step.0.display(),
            at_end.0.display()
        ),
    );
    // the option's own save, beside the steps'
    let between = Scratch::new("snapshot-step-between");
    let ran = emulate(HP58503A, &options(&steps.0), &between.0, "3");
    assert_eq!(
        std::fs::read(&by_step.0).expect("the step's snapshot"),
        std::fs::read(&by_option.0).expect("the option's snapshot")
    );
    assert!(
        ran.trace.iter().any(|line| line.contains("at=4 step=save")),
        "the save before the stop"
    );
    let paced = Scratch::new("snapshot-step-paced");
    let paced_script = script(
        "snapshot-step-paced-script",
        &format!("at 1\nsave {}\nstop\n", paced.0.display()),
    );
    let output = Command::new(env!("CARGO_BIN_EXE_smartclock-emu"))
        .arg(HP58503A.image())
        .args(["--speed", "max", "--script"])
        .arg(&paced_script.0)
        .output()
        .expect("the emulator runs");
    assert!(output.status.success(), "{output:?}");
    let restored = Command::new(env!("CARGO_BIN_EXE_smartclock-emu"))
        .arg(HP58503A.image())
        .args(["--deterministic", "--stop-after", "2", "--restore-state"])
        .arg(&paced.0)
        .output()
        .expect("the emulator runs");
    assert!(restored.status.success(), "{restored:?}");
}

/// A script's save step the run can never take is refused as the run
/// starts, naming the step's line: with an external engine, an EEPROM
/// working file, or on the LCA model.
#[test]
fn a_save_step_that_cannot_be_taken_is_refused_at_the_start() {
    let saved = Scratch::new("snapshot-step-unsavable");
    let steps = script(
        "snapshot-step-unsavable-script",
        &format!("at 100\nsave {}\n", saved.0.display()),
    );
    let path = steps.0.to_str().expect("a path");
    let eeprom = Scratch::new("snapshot-step-unsavable-eeprom");
    let eeprom = eeprom.0.to_str().expect("a path");
    for (options, why) in [
        (&["--gps", ANY_PORT][..], "--gps's engine"),
        (&["--eeprom", eeprom][..], "leave --eeprom out"),
        (&["--fpga-design", "lca"][..], "the LCA model"),
    ] {
        let refusal = refused(
            &HP58503A.image(),
            &[&["--script", path][..], options].concat(),
        );
        assert!(
            refusal.contains("the script's line 2: ") && refusal.contains(why),
            "{options:?}: {refusal}"
        );
    }
    assert!(!saved.0.exists(), "nothing written");
}
