//! `diagnose` through a daemon, against fake daemons.

#![cfg(unix)]

mod common;

use common::Fake;
use common::RunDir;
use common::cli;
use smartclock::protocol::Op;
use smartclock::screen::Screen;
use smartclock::types::HardwareCondition;
use smartclock::types::HoldoverWaitReason;
use smartclock::types::LastStart;
use smartclock::types::OperationCondition;
use smartclock::types::PowerupCondition;
use smartclock::types::Prn;
use smartclock::types::SatelliteInfo;
use smartclock::types::SmartClockMode;
use smartclock::warning::Warning;
use smartclock::warning::WarningKind;

const SERIAL: &str = "3800A00000";
const Z3815A: &str = "HEWLETT-PACKARD,Z3815A,3800A00000,4010-A";

/// The 12A supply, a bit only the Z3815A names that way.
const SUPPLY_12A: u16 = 13;

/// A bit the Z3815A does not name.
const UNNAMED: u16 = 15;

/// Why the fake daemon refuses a status screen read.
const REFUSAL: &str = "no prompt within 5s";

/// Run `diagnose` through a daemon serving `fake`, and return what the
/// daemon was asked and what the tool printed, having checked it
/// succeeded.
fn diagnose(name: &str, fake: Fake) -> (Vec<Op>, String) {
    let run = RunDir::new(name);
    let asked = fake.serve(&run.instance("ttyUSB0"));
    let output = cli(&["--run-dir", run.path(), "--serial", SERIAL, "diagnose"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let asked = asked.lock().expect("asked").clone();
    (asked, String::from_utf8_lossy(&output.stdout).into_owned())
}

/// What the `satellites` line says.
fn satellites(stdout: &str) -> Option<&str> {
    stdout
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("satellites"))
        .map(str::trim)
}

/// A satellite in the table, tracked or not.
fn satellite(prn: u8, tracked: bool) -> SatelliteInfo {
    SatelliteInfo {
        prn: Prn::new(prn).expect("a PRN"),
        elevation: None,
        azimuth: None,
        signal: None,
        tracked,
        acquiring: false,
    }
}

#[test]
fn the_satellites_come_from_a_status_screen_the_daemon_reads() {
    let (asked, stdout) = diagnose(
        "diagnose-screen",
        Fake {
            screen: Ok(Screen {
                tracking: Some(1),
                satellites: vec![satellite(3, true), satellite(17, false)],
                ..Screen::default()
            }),
            ..Fake::attached(Z3815A)
        },
    );
    assert!(asked.iter().any(|op| matches!(op, Op::Status)), "{asked:?}");
    assert_eq!(
        satellites(&stdout),
        Some("1 tracked of 2 in view"),
        "{stdout}"
    );
}

#[test]
fn a_refused_status_screen_says_why_and_diagnose_still_succeeds() {
    let (_, stdout) = diagnose(
        "diagnose-refused",
        Fake {
            screen: Err(REFUSAL),
            ..Fake::attached(Z3815A)
        },
    );
    assert_eq!(
        satellites(&stdout),
        Some(format!("unavailable: the daemon said: {REFUSAL}").as_str()),
        "{stdout}"
    );
    assert!(stdout.contains("\nFreshness\n"), "{stdout}");
}

#[test]
fn each_hardware_fault_is_listed_by_the_receivers_model() {
    let run = RunDir::new("diagnose-faults");
    Fake {
        hardware: Some(HardwareCondition::from_bits(
            (1 << SUPPLY_12A) | (1 << UNNAMED),
        )),
        ..Fake::attached(Z3815A)
    }
    .serve(&run.instance("ttyUSB0"));
    let output = cli(&["--run-dir", run.path(), "--serial", SERIAL, "diagnose"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let hardware: Vec<&str> = stdout
        .lines()
        .skip_while(|line| !line.trim_start().starts_with("hardware"))
        .take(3)
        .collect();
    assert_eq!(
        hardware,
        [
            "  hardware           register 40960",
            "    - 12A supply out of tolerance",
            "    - bit 15 set",
        ],
        "{stdout}"
    );
}

/// Locked and reference valid, bits 1 and 4: the operation register a
/// warm start leaves.
const LOCKED_VALID: u16 = 0b1_0010;

/// A label's text in what `diagnose` printed.
fn labeled<'a>(stdout: &'a str, label: &str) -> Option<&'a str> {
    stdout
        .lines()
        .find_map(|line| line.trim_start().strip_prefix(label))
        .map(str::trim)
}

/// The status lines `diagnose` printed through a daemon whose receiver
/// reads `LOCKED_VALID` and no power-up flags, having last started as
/// `last_start` says.
fn status_after(name: &str, last_start: Option<LastStart>) -> String {
    let (_, stdout) = diagnose(
        name,
        Fake {
            conditions: Some((
                OperationCondition::from_bits(LOCKED_VALID),
                PowerupCondition::from_bits(0),
            )),
            last_start,
            ..Fake::attached(Z3815A)
        },
    );
    stdout
}

#[test]
fn after_a_warm_start_the_clear_flags_are_unknown_and_said_why() {
    let stdout = status_after("diagnose-warm", Some(LastStart::Warm));
    assert_eq!(
        labeled(&stdout, "operation"),
        Some("locked, reference valid; unknown: position hold"),
        "{stdout}"
    );
    assert_eq!(
        labeled(&stdout, "powerup"),
        Some("none; unknown: first satellite tracked, oven warm, date and time valid"),
        "{stdout}"
    );
    let why = labeled(&stdout, "last start").expect("the last start line");
    assert!(why.contains("docs/firmware/restart.md"), "{stdout}");
}

#[test]
fn after_a_cold_start_the_clear_flags_are_clear() {
    let stdout = status_after("diagnose-cold", Some(LastStart::Cold));
    assert_eq!(
        labeled(&stdout, "operation"),
        Some("locked, reference valid"),
        "{stdout}"
    );
    assert_eq!(labeled(&stdout, "powerup"), Some("none"), "{stdout}");
    assert_eq!(labeled(&stdout, "last start"), None, "{stdout}");
}

/// The `warning` line and the two under it.
fn warning_lines(stdout: &str) -> Vec<&str> {
    stdout
        .lines()
        .skip_while(|line| !line.trim_start().starts_with("warning"))
        .take(3)
        .map(str::trim)
        .collect()
}

#[test]
fn a_daemons_warning_is_said_with_since_when_and_what_to_do() {
    let warning = Warning::new(
        WarningKind::HeldNoReason,
        Z3815A,
        None,
        Some("2026-12-24T10:00:00Z".parse().expect("a time")),
    );
    let (_, stdout) = diagnose(
        "diagnose-warning",
        Fake {
            loop_state: Some((SmartClockMode::Waiting, HoldoverWaitReason::None)),
            warnings: vec![warning.clone()],
            ..Fake::attached(Z3815A)
        },
    );
    assert_eq!(
        labeled(&stdout, "waiting to recover"),
        Some("the receiver gives no reason"),
        "{stdout}"
    );
    let lines = warning_lines(&stdout);
    assert!(lines[0].ends_with(&warning.words), "{stdout}");
    assert_eq!(lines[1], "since 2026-12-24T10:00:00Z", "{stdout}");
    assert_eq!(lines[2], warning.advice, "{stdout}");
}

#[test]
fn a_locked_receiver_is_not_waiting_and_not_warned_of() {
    let (_, stdout) = diagnose(
        "diagnose-locked",
        Fake {
            loop_state: Some((SmartClockMode::Locked, HoldoverWaitReason::None)),
            ..Fake::attached(Z3815A)
        },
    );
    assert_eq!(
        labeled(&stdout, "waiting to recover"),
        Some("nothing; not waiting"),
        "{stdout}"
    );
    assert_eq!(warning_lines(&stdout), [""; 0], "{stdout}");
}
