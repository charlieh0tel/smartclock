//! `diagnose` through a daemon, against fake daemons.

#![cfg(unix)]

mod common;

use common::Fake;
use common::RunDir;
use common::cli;
use smartclock::protocol::Op;
use smartclock::screen::Screen;
use smartclock::types::HardwareCondition;
use smartclock::types::Prn;
use smartclock::types::SatelliteInfo;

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
