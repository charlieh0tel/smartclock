//! `clear-error` reads the error queue empty with `:SYSTem:ERRor?`,
//! printing each entry removed, and says when the alarm is still set:
//! directly, and through a daemon, which records them.

#![cfg(unix)]

mod common;
mod simulator;

use std::process::Output;

use common::Fake;
use common::RunDir;
use common::cli;
use simulator::simulating;
use simulator::simulator;
use simulator::text;
use smartclock::protocol::Op;
use smartclock::types::AlarmCondition;
use smartclock_sim::receiver::Receiver;

/// The exit status of a `clear-error` that removed entries.
const ERRORS_REMOVED: i32 = 3;

/// The simulator's serial, which every simulated model shares.
const SIMULATED: &str = "0000A00000";
const A58503: &str = "HEWLETT-PACKARD,58503A,3700A00001,3704-C";

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// The commands sent to the simulator, one a line, with the line
/// settings' bare terminators left out.
fn commands(sent: &str) -> Vec<&str> {
    sent.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect()
}

#[test]
fn directly_each_entry_is_printed_and_only_the_queue_is_read() {
    let mut receiver = Receiver::default();
    receiver.queue_error(-113, "Undefined header");
    receiver.queue_error(-108, "Parameter not allowed");
    let (device, sent) = simulating(receiver);
    let output = cli(&["--device", &device, "--serial", SIMULATED, "clear-error"]);
    assert_eq!(
        output.status.code(),
        Some(ERRORS_REMOVED),
        "{}",
        stderr(&output)
    );
    assert_eq!(
        stdout(&output),
        "-113,\"Undefined header\"\n-108,\"Parameter not allowed\"\n"
    );
    assert!(
        stderr(&output).contains("read 2 entries"),
        "{}",
        stderr(&output)
    );
    assert!(
        !stderr(&output).contains("also held"),
        "{}",
        stderr(&output)
    );
    let sent = text(&sent);
    for command in commands(&sent) {
        assert!(
            ["*IDN?", ":SYSTem:ERRor?", "*STB?"].contains(&command),
            "sent {command:?}: {sent:?}"
        );
    }
}

#[test]
fn directly_an_empty_queue_prints_nothing_and_succeeds() {
    let (device, _) = simulator();
    let output = cli(&["--device", &device, "clear-error"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), "");
    assert!(
        stderr(&output).contains("read 0 entries"),
        "{}",
        stderr(&output)
    );
    assert!(
        !stderr(&output).contains("alarm is still set"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn an_alarm_still_set_is_said_and_names_what_clears_it() {
    let mut receiver = Receiver::default();
    receiver.raise_event("hardware", 1 << 7);
    let (device, _) = simulating(receiver);
    let direct = cli(&["--device", &device, "clear-error"]);

    let run = RunDir::new("clear-error-alarm");
    let socket = run.instance("ttyUSB0");
    Fake {
        queue: Vec::new(),
        alarm_condition: Some(AlarmCondition::from_bits(192)),
        ..Fake::attached(A58503)
    }
    .serve(&socket);
    let daemon = socket.to_str().expect("a UTF-8 path");
    let through = cli(&["--daemon", daemon, "clear-error"]);
    for output in [direct, through] {
        assert!(output.status.success(), "{}", stderr(&output));
        assert_eq!(stdout(&output), "");
        assert!(
            stderr(&output).contains("the alarm is still set (alarm, operation); clear-alarm"),
            "{}",
            stderr(&output)
        );
    }
}

#[test]
fn through_the_daemon_the_serial_finds_it_reads_and_records_the_queue() {
    let run = RunDir::new("clear-error");
    let socket = run.instance("ttyUSB0");
    let asked = Fake::attached(A58503).serve(&socket);
    let output = cli(&[
        "--run-dir",
        run.path(),
        "--serial",
        "3700A00001",
        "clear-error",
    ]);
    assert_eq!(
        output.status.code(),
        Some(ERRORS_REMOVED),
        "{}",
        stderr(&output)
    );
    assert_eq!(stdout(&output), "-113,\"Undefined header\"\n");
    assert!(
        stderr(&output).contains("recorded in the daemon's log"),
        "{}",
        stderr(&output)
    );
    let asked = asked.lock().expect("asked");
    assert!(
        asked.iter().any(|op| matches!(
            op,
            Op::ClearErrors {
                receiver_serial: Some(serial)
            } if serial == "3700A00001"
        )),
        "{asked:?}"
    );
    assert!(
        !asked.iter().any(|op| matches!(op, Op::Query { .. })),
        "{asked:?}"
    );
}

#[test]
fn through_a_daemon_an_empty_queue_prints_nothing_and_succeeds() {
    let run = RunDir::new("clear-error-empty");
    let socket = run.instance("ttyUSB0");
    Fake {
        queue: Vec::new(),
        ..Fake::attached(A58503)
    }
    .serve(&socket);
    let daemon = socket.to_str().expect("a UTF-8 path");
    let output = cli(&["--daemon", daemon, "clear-error"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), "");
}

#[test]
fn through_a_daemon_another_receiver_is_sent_nothing() {
    let run = RunDir::new("clear-error-mismatch");
    let socket = run.instance("ttyUSB0");
    let asked = Fake::attached(A58503).serve(&socket);
    let daemon = socket.to_str().expect("a UTF-8 path");
    let output = cli(&["--daemon", daemon, "--serial", "3800A00002", "clear-error"]);
    assert!(!output.status.success());
    let asked = asked.lock().expect("asked");
    assert!(asked.iter().all(|op| matches!(op, Op::Info)), "{asked:?}");
}
