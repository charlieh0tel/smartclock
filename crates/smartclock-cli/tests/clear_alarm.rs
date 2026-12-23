//! `clear-alarm` reads the error queue and the event registers, printing
//! what had latched, before `*CLS` discards it: directly, and through a
//! daemon, which records it.

#![cfg(unix)]

mod common;
mod simulator;

use std::process::Output;

use common::Fake;
use common::RunDir;
use common::cli;
use simulator::simulating;
use simulator::simulating_shared;
use simulator::simulator;
use simulator::text;
use smartclock::protocol::AlarmEnd;
use smartclock::protocol::EventOutcome;
use smartclock::protocol::EventRead;
use smartclock::protocol::EventRegister;
use smartclock::protocol::Op;
use smartclock_sim::receiver::Receiver;

/// The exit status when something had latched or was queued.
const HELD: i32 = 3;
/// The exit status of a failure, an alarm still set among them.
const FAILED: i32 = 1;

const A58503: &str = "HEWLETT-PACKARD,58503A,3700A00001,3704-C";
const HARDWARE_EVENT: &str = ":STATus:OPERation:HARDware:EVENt?";
const OPERATION_EVENT: &str = ":STATus:OPERation:EVENt?";
/// The hardware register's EFC at full scale, and the operation
/// register's summary of it.
const EFC_FULL_SCALE: u16 = 1 << 7;
const HARDWARE_SUMMARY: u16 = 1 << 5;

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// A receiver whose alarm the EFC at full scale has latched.
fn alarmed() -> Receiver {
    let mut receiver = Receiver::default();
    receiver.raise_event("hardware", EFC_FULL_SCALE);
    receiver.raise_event("operation", HARDWARE_SUMMARY);
    receiver
}

/// `clear-alarm` run directly against `receiver`: its output, and what
/// the receiver was sent.
fn directly(receiver: Receiver) -> (Output, String) {
    let (device, sent) = simulating(receiver);
    let output = cli(&["--device", &device, "clear-alarm"]);
    let sent = text(&sent);
    (output, sent)
}

#[test]
fn directly_what_latched_is_printed_and_the_alarm_cleared() {
    let mut receiver = alarmed();
    receiver.queue_error(-108, "Parameter not allowed");
    let (device, _, receiver) = simulating_shared(receiver, None);
    let output = cli(&["--device", &device, "clear-alarm"]);
    assert_eq!(output.status.code(), Some(HELD), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "-108,\"Parameter not allowed\"\n\
         hardware: EFC at full scale\n\
         operation: hardware summary\n"
    );
    assert!(
        stderr(&output).contains("the alarm is clear"),
        "{}",
        stderr(&output)
    );
    let mut receiver = receiver.lock().expect("receiver");
    assert_eq!(receiver.respond("*STB?").lines, ["+0"]);
}

#[test]
fn directly_with_nothing_latched_it_prints_nothing_and_succeeds() {
    for (device, sent) in [simulator(), simulating(Receiver::default().as_z3801a())] {
        let output = cli(&["--device", &device, "clear-alarm"]);
        assert!(output.status.success(), "{}", stderr(&output));
        assert_eq!(stdout(&output), "");
        assert!(text(&sent).contains("*CLS"), "{}", text(&sent));
    }
}

#[test]
fn a_register_the_receiver_lacks_is_said_and_leaves_no_error_behind() {
    let mut receiver = alarmed();
    receiver
        .undefined
        .push(":STATus:OPERation:HOLDover:EVENt?".to_owned());
    let (device, _, receiver) = simulating_shared(receiver, None);
    let output = cli(&["--device", &device, "clear-alarm"]);
    assert_eq!(output.status.code(), Some(HELD), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "hardware: EFC at full scale\noperation: hardware summary\n"
    );
    assert!(
        stderr(&output).contains("the holdover register was not read"),
        "{}",
        stderr(&output)
    );
    let mut receiver = receiver.lock().expect("receiver");
    assert_eq!(
        receiver.respond(":SYSTem:ERRor?").lines,
        ["+0,\"No error\""]
    );
}

#[test]
fn a_register_not_read_withholds_cls_and_prints_what_was() {
    let mut garbled = alarmed();
    garbled.garbled.push(OPERATION_EVENT.to_owned());
    let mut refused = alarmed();
    refused.refused.push(OPERATION_EVENT.to_owned());
    for receiver in [garbled, refused] {
        let (output, sent) = directly(receiver);
        assert_eq!(output.status.code(), Some(FAILED), "{}", stderr(&output));
        assert_eq!(stdout(&output), "hardware: EFC at full scale\n");
        assert!(
            stderr(&output).contains("operation register was not read"),
            "{}",
            stderr(&output)
        );
        assert!(!sent.contains("*CLS"), "{sent}");
    }
}

#[test]
fn an_alarm_set_again_is_a_failure() {
    let mut receiver = alarmed();
    receiver
        .relatching
        .push(("hardware".to_owned(), EFC_FULL_SCALE));
    let (output, _) = directly(receiver);
    assert_eq!(output.status.code(), Some(FAILED), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("hardware: EFC at full scale"),
        "{}",
        stdout(&output)
    );
    assert!(
        stderr(&output).contains("the alarm is set again"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn an_error_raised_partway_is_not_lost_to_cls() {
    let mut receiver = Receiver::default();
    receiver.raising.push((
        HARDWARE_EVENT.to_owned(),
        -330,
        "Self-test failed".to_owned(),
    ));
    let (output, _) = directly(receiver);
    assert!(
        stderr(&output).contains("also held: -330"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn through_a_daemon_it_does_it_all_and_records_it() {
    let run = RunDir::new("clear-alarm");
    let socket = run.instance("ttyUSB0");
    let asked = Fake {
        queue: Vec::new(),
        alarm: Some((
            vec![EventRead {
                register: EventRegister::Hardware,
                outcome: EventOutcome::Read {
                    bits: EFC_FULL_SCALE,
                    names: vec!["EFC at full scale".to_owned()],
                },
            }],
            AlarmEnd::Clear,
        )),
        ..Fake::attached(A58503)
    }
    .serve(&socket);
    let output = cli(&[
        "--run-dir",
        run.path(),
        "--serial",
        "3700A00001",
        "clear-alarm",
    ]);
    assert_eq!(output.status.code(), Some(HELD), "{}", stderr(&output));
    assert_eq!(stdout(&output), "hardware: EFC at full scale\n");
    assert!(
        stderr(&output).contains("recorded in the daemon's log"),
        "{}",
        stderr(&output)
    );
    let asked = asked.lock().expect("asked");
    assert!(
        asked.iter().any(|op| matches!(
            op,
            Op::ClearAlarm {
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
fn a_daemon_that_only_queued_it_is_not_a_success() {
    let run = RunDir::new("clear-alarm-queued");
    let socket = run.instance("ttyUSB0");
    Fake {
        queue: Vec::new(),
        alarm: Some((Vec::new(), AlarmEnd::Queued)),
        ..Fake::attached(A58503)
    }
    .serve(&socket);
    let daemon = socket.to_str().expect("a UTF-8 path");
    let output = cli(&["--daemon", daemon, "clear-alarm"]);
    assert_eq!(output.status.code(), Some(FAILED), "{}", stderr(&output));
    assert!(stderr(&output).contains("queued"), "{}", stderr(&output));
}

#[test]
fn a_daemon_too_old_to_know_it_is_not_asked() {
    let run = RunDir::new("clear-alarm-old");
    let socket = run.instance("ttyUSB0");
    let asked = Fake {
        alarm: None,
        ..Fake::attached(A58503)
    }
    .serve(&socket);
    let daemon = socket.to_str().expect("a UTF-8 path");
    let output = cli(&["--daemon", daemon, "clear-alarm"]);
    assert_eq!(output.status.code(), Some(FAILED), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("too old to clear an alarm"),
        "{}",
        stderr(&output)
    );
    let asked = asked.lock().expect("asked");
    assert!(asked.iter().all(|op| matches!(op, Op::Info)), "{asked:?}");
}
