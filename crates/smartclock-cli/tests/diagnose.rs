//! `diagnose` through a daemon, against fake daemons.

#![cfg(unix)]

mod common;

use common::Fake;
use common::RunDir;
use common::cli;
use smartclock::types::HardwareCondition;

const SERIAL: &str = "3800A00000";
const Z3815A: &str = "HEWLETT-PACKARD,Z3815A,3800A00000,4010-A";

/// The 12A supply, a bit only the Z3815A names that way.
const SUPPLY_12A: u16 = 13;

/// A bit the Z3815A does not name.
const UNNAMED: u16 = 15;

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
