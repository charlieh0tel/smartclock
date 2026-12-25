//! `smartclock-cli save-settings` and `restore-settings` end to end on
//! the images of the `z3801` command tree (docs/flasher.md, "Saving and
//! restoring settings"): every setting the file has is given a value
//! unlike what it was, saved, given another, and restored, and the
//! answers must be those saved; then the power is cut, and the unit
//! started again on the same EEPROM must answer them still.
//!
//! The command is `smartclock-cli`'s binary beside the emulator's,
//! which `make emulator` and `make emulator-slow` build first in the
//! tests' profile.  Ignored but in `make emulator-slow`.  Only with
//! `mc683xx`.

#![cfg(feature = "mc683xx")]

mod common;

use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Output;
use std::thread;
use std::time::Duration;
use std::time::Instant;

use common::Emulator;
use common::Receiver;
use common::Scratch;
use common::Z3801A;
use common::Z3805A;
use common::Z3805A_10103;
use common::Z3815A;
use common::Z3816A;
use common::cli;
use common::repository;

/// The Z3801A's port's line, as the command takes it; the others' is
/// found by its probe.
const Z3801A_LINE: [&str; 4] = ["--baud", "19200", "--framing", "7O1"];

/// Answered with a satellite's count once the power-up tests, which
/// lose what the port is sent, and the GPS engine's set-up are past.
const TRACKING: &str = ":PTIMe:GPSystem:SATellite:TRACking:COUNt?";
/// How long a unit may take to track, on the wall clock of a loaded
/// host, and the wait between asking.
const TRACKS_WITHIN: Duration = Duration::from_secs(600);
const ASKED_EVERY: Duration = Duration::from_secs(2);

/// How long after the last setting the power is cut.
const SAVED: Duration = Duration::from_secs(3);

/// A comment `save-settings` writes after the settings.
const AFTER_SETTINGS: &str = "\n# Saved, never sent";
/// The table its settings are in.
const SETTINGS: &str = "[settings]\n";

/// Each setting of the file, and two values for it, as its query
/// answers them, that differ and that every image keeps whole: the
/// status registers drop bits they do not use.
const VALUES: [(&str, &str, &str); 25] = [
    (
        "position",
        "N,+45,+1,+2.50000E+000,W,+100,+3,+4.50000E+000,+1.23000E+002",
        "S,+33,+51,+3.21000E+001,E,+151,+12,+4.00000E+000,+5.80000E+001",
    ),
    ("survey_at_powerup", "0", "1"),
    ("elevation_mask", "+25", "+5"),
    ("ignored_satellites", "+3,+17,+32", "+1,+3"),
    ("antenna_delay", "+1.54000E-007", "+2.20000E-008"),
    ("holdover_threshold", "+172800", "+3600"),
    ("time_zone", "-5,-30", "+9,+30"),
    ("timecode_format", "F1", "F2"),
    ("operation_positive_transition", "+1", "+2"),
    ("questionable_positive_transition", "+2", "+0"),
    ("hardware_positive_transition", "+3", "+4"),
    ("holdover_positive_transition", "+4", "+1"),
    ("powerup_positive_transition", "+5", "+2"),
    ("operation_negative_transition", "+6", "+1"),
    ("questionable_negative_transition", "+2", "+0"),
    ("hardware_negative_transition", "+8", "+16"),
    ("holdover_negative_transition", "+9", "+2"),
    ("powerup_negative_transition", "+3", "+4"),
    ("operation_enable", "+11", "+4"),
    ("questionable_enable", "+2", "+0"),
    ("hardware_enable", "+13", "+64"),
    ("holdover_enable", "+14", "+8"),
    ("powerup_enable", "+6", "+1"),
    ("event_status_enable", "+60", "+4"),
    ("service_request_enable", "+168", "+8"),
];

/// One receiver's run: its emulator, and the files it saves.
struct Bench {
    receiver: Receiver,
    /// The emulator's options.
    options: Vec<String>,
    /// The command's, for its port's line.
    line: &'static [&'static str],
    /// Its EEPROM's working file.
    eeprom: Scratch,
    /// The files' name.
    name: String,
    /// The files, removed when dropped.
    files: Vec<Scratch>,
}

impl Bench {
    /// The unit started, or started again on the EEPROM it left.
    fn start(&self) -> Emulator {
        let options: Vec<&str> = self.options.iter().map(String::as_str).collect();
        let emulator = Emulator::start_receiver(self.receiver, &self.eeprom.0, &options);
        let started = Instant::now();
        while !self.tracks(&emulator) {
            assert!(
                started.elapsed() < TRACKS_WITHIN,
                "no satellite tracked within {TRACKS_WITHIN:?}"
            );
            thread::sleep(ASKED_EVERY);
        }
        emulator
    }

    /// Whether the unit answers, and tracks a satellite.
    fn tracks(&self, emulator: &Emulator) -> bool {
        let output = self.command(emulator, &["query", TRACKING]);
        let answer = String::from_utf8_lossy(&output.stdout);
        output.status.success()
            && answer
                .trim()
                .parse::<u32>()
                .is_ok_and(|satellites| satellites > 0)
    }

    /// `smartclock-cli` with `arguments` on `emulator`'s host port.
    fn command(&self, emulator: &Emulator, arguments: &[&str]) -> Output {
        Command::new(cli())
            .env_remove("SMARTCLOCK_DEVICE")
            .env_remove("SMARTCLOCK_SERIAL")
            .args(["--device", &emulator.host])
            .args(self.line)
            .args(arguments)
            .output()
            .expect("the command runs")
    }

    /// A file of this run's own.
    fn file(&mut self, name: &str) -> PathBuf {
        let file = Scratch::new(&format!("{}-{name}", self.name));
        let path = file.0.clone();
        self.files.push(file);
        path
    }

    /// The unit's settings saved, the file and its text.
    fn save(&mut self, emulator: &Emulator, name: &str) -> (PathBuf, String) {
        let path = self.file(name);
        succeeded(&self.command(emulator, &["save-settings", "--out", text(&path)]));
        let saved = std::fs::read_to_string(&path).expect("the file");
        (path, saved)
    }

    /// `file` restored, every setting in it.
    fn restore(&self, emulator: &Emulator, file: &Path) {
        succeeded(&self.command(emulator, &["restore-settings", "--from", text(file)]));
    }

    /// A copy of the file `saved` with `values` for its settings.
    fn with_values<'a>(
        &mut self,
        name: &str,
        saved: &str,
        values: impl Iterator<Item = (&'a str, &'a str)>,
    ) -> PathBuf {
        let (before, rest) = saved.split_once(SETTINGS).expect("its settings");
        let after = rest.find(AFTER_SETTINGS).expect("what follows them");
        let lines: String = values
            .map(|(key, value)| format!("{key} = \"{value}\"\n"))
            .collect();
        let path = self.file(name);
        std::fs::write(
            &path,
            format!("{before}{SETTINGS}{lines}{}", &rest[after..]),
        )
        .expect("written");
        path
    }
}

fn text(path: &Path) -> &str {
    path.to_str().expect("a UTF-8 path")
}

/// Exit 0: nothing failed and nothing was left.
fn succeeded(output: &Output) {
    assert!(
        output.status.success(),
        "{}\n{}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The settings a saved file holds, in its order.
fn settings(saved: &str) -> Vec<(String, String)> {
    let (_, rest) = saved.split_once(SETTINGS).expect("its settings");
    let (lines, _) = rest.split_once(AFTER_SETTINGS).expect("what follows them");
    lines
        .lines()
        .map(|line| {
            let (key, value) = line.split_once(" = ").expect("a setting");
            (key.to_owned(), value.trim_matches('"').to_owned())
        })
        .collect()
}

/// `VALUES`' first values, or its second.
fn values(second: bool) -> Vec<(String, String)> {
    VALUES
        .iter()
        .map(|(key, one, other)| {
            let value = if second { other } else { one };
            ((*key).to_owned(), (*value).to_owned())
        })
        .collect()
}

/// The run on `receiver`, `options` its emulator's, `line` the
/// command's.
fn every_setting_is_restored(
    receiver: Receiver,
    name: &str,
    options: &[&str],
    line: &'static [&'static str],
) {
    let mut bench = Bench {
        receiver,
        options: options.iter().map(|&option| option.to_owned()).collect(),
        line,
        eeprom: Scratch::new(&format!("restore-{name}")),
        name: format!("restore-{name}"),
        files: Vec::new(),
    };
    let emulator = bench.start();
    let (_, found) = bench.save(&emulator, "found");
    let first = VALUES.iter().map(|(key, one, _)| (*key, *one));
    let first = bench.with_values("first", &found, first);
    let second = VALUES.iter().map(|(key, _, other)| (*key, *other));
    let second = bench.with_values("second", &found, second);

    bench.restore(&emulator, &first);
    let (kept, saved) = bench.save(&emulator, "kept");
    assert_eq!(settings(&saved), values(false));

    bench.restore(&emulator, &second);
    let (_, changed) = bench.save(&emulator, "changed");
    assert_eq!(settings(&changed), values(true));

    bench.restore(&emulator, &kept);
    let (_, restored) = bench.save(&emulator, "restored");
    assert_eq!(settings(&restored), settings(&saved));

    thread::sleep(SAVED);
    emulator.kill();
    let emulator = bench.start();
    let (_, after) = bench.save(&emulator, "after");
    assert_eq!(settings(&after), settings(&saved), "after a power cycle");
}

#[test]
#[ignore = "slow: make emulator-slow"]
fn every_setting_is_restored_on_the_z3801a_3543() {
    every_setting_is_restored(Z3801A, "z3801a", &[], &Z3801A_LINE);
}

#[test]
#[ignore = "slow: make emulator-slow"]
fn every_setting_is_restored_on_the_z3805a_3543b() {
    every_setting_is_restored(Z3805A, "z3805a", &[], &[]);
}

#[test]
#[ignore = "slow: make emulator-slow"]
fn every_setting_is_restored_on_the_z3805a_1_01_03() {
    every_setting_is_restored(Z3805A_10103, "z3805a-10103", &[], &[]);
}

#[test]
#[ignore = "slow: make emulator-slow"]
fn every_setting_is_restored_on_the_z3815a_4010() {
    let board = repository("boards/z3815a.toml");
    every_setting_is_restored(
        Z3815A,
        "z3815a",
        &[
            "--model",
            "z3816a",
            "--board",
            text(&board),
            "--fpga-design",
            "unmodeled",
        ],
        &[],
    );
}

#[test]
#[ignore = "slow: make emulator-slow"]
fn every_setting_is_restored_on_the_z3816a_4001() {
    every_setting_is_restored(
        Z3816A,
        "z3816a",
        &["--time-code-off", "--fpga-design", "unmodeled"],
        &[],
    );
}
