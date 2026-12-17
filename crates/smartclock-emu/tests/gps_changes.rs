//! The synthetic engine's sky changed over a deterministic run,
//! `--gps-change` (docs/emulator.md, "Changes to the sky"), and the
//! 58503A 3704's reaction: satellites setting and losing their signal
//! in its tracked count, a leap second announced and taken in its
//! `:PTIMe:LEAPsecond` queries, the signals lost and back in its
//! holdover and recovery, and a step of the engine's clock in its own.
//! The run repeats, to the record, with the same changes.  The firmware
//! answers the leap second's queries only after its first lock, and
//! holds over only once locked, so those runs take minutes unoptimized:
//! ignored but in `make emulator-slow`.  Only with `mc683xx`.

#![cfg(feature = "mc683xx")]

mod common;

use common::CPU_HZ;
use common::HP58503A;
use common::Scratch;
use common::after_prompt;
use common::assert_stopped;
use common::run_receiver_with_engine;
use common::script;

/// The synthetic engine's UTC at power-up, fixed, so that the run
/// repeats (docs/emulator.md, "Scripts").
const GPS_START: &str = "2026-10-22T12:00:00Z";

/// What the firmware answered `command` each time it was sent, in
/// order: the line after its echo.
fn answers<'a>(transcript: &'a str, command: &str) -> Vec<&'a str> {
    let mut lines = transcript.lines();
    let mut found = Vec::new();
    while lines.any(|line| after_prompt(line) == Some(command)) {
        found.extend(lines.next().map(str::trim_end));
    }
    found
}

/// What the 58503A is run with: its session, the sky's changes, its
/// engine's UTC at power-up, the longest it may take in seconds of
/// board time, and other options.
struct Run<'a> {
    session: &'a str,
    changes: &'a [&'a str],
    start: &'a str,
    limit: &'a str,
    options: &'a [&'a str],
}

/// The 58503A run as `run` says, `--skip-warm-up`, its EEPROM `name`'s:
/// its transcript and its trace, without the lines naming the ports,
/// which the system chooses.
fn run(name: &str, run: &Run<'_>) -> (String, Vec<String>) {
    let eeprom = Scratch::new(name);
    let script = script(name, run.session);
    let path = script.0.to_str().expect("a path");
    let mut arguments = vec![
        "--script",
        path,
        "--stop-after",
        run.limit,
        "--skip-warm-up",
        "--gps-start",
        run.start,
    ];
    for change in run.changes {
        arguments.extend(["--gps-change", change]);
    }
    arguments.extend(run.options);
    let (transcript, trace) = run_receiver_with_engine(HP58503A, &eeprom.0, &arguments);
    let trace: Vec<String> = trace
        .into_iter()
        .filter(|line| !line.contains(" port on "))
        .collect();
    assert_stopped(&trace);
    (String::from_utf8_lossy(&transcript).into_owned(), trace)
}

/// Satellites set and lose their signal: the tracked count, with the
/// sky's six above the mask, drops by one at each.  A leap second, a
/// step of the clock and a fix are changed too, so that every kind of
/// change is in the run.
const SATELLITES: &str = "# the tracked count as satellites set and lose their signal
expect scpi >\\x20 within 10
at 50
send :GPS:SAT:TRAC:COUN?
at 65
send :GPS:SAT:TRAC:COUN?
at 80
send :GPS:SAT:TRAC:COUN?
at 95
send :GPS:SAT:TRAC:COUN?
at 100
stop
";

/// The changes `SATELLITES` runs under.
const SATELLITES_CHANGES: [&str; 6] = [
    "leap=2026-10-23T00:00:00Z at=30",
    "set=3 at=60",
    "signal=4:none at=75",
    "signal=4:sky at=90",
    "step=3 at=96",
    "fix=2d at=97",
];

/// `SATELLITES`' run, the engine's line tapped so that its messages
/// are in the trace.
const SATELLITES_RUN: Run<'static> = Run {
    session: SATELLITES,
    changes: &SATELLITES_CHANGES,
    start: GPS_START,
    limit: "110",
    options: &["--tap"],
};

#[test]
fn satellites_setting_and_losing_their_signal_leave_the_count_and_replay_the_same() {
    // the two at once, each in its own process
    let ((transcript, trace), (again, trace_again)) = std::thread::scope(|scope| {
        let second = scope.spawn(|| run("changes-2", &SATELLITES_RUN));
        let first = run("changes-1", &SATELLITES_RUN);
        (first, second.join().expect("the second run"))
    });
    assert_eq!(
        answers(&transcript, ":GPS:SAT:TRAC:COUN?"),
        ["+6", "+5", "+4", "+5"],
        "{transcript}"
    );
    assert!(transcript == again, "the transcripts differ");
    assert!(trace == trace_again, "the traces differ");
}

/// A leap second at the end of 2026, announced from power-up ten
/// minutes before it, before the firmware's one `@@Bj` (its leap second
/// check asks again only when its 16-bit timer wraps), and taken: the
/// firmware's `:PTIMe:LEAPsecond` queries before and after
/// (097-59551-02, 5-62 and 5-63), and the engine's `@@Bj` answer,
/// pending an insertion (VP p. 94).
const LEAP: &str = "# the leap second, pending and taken
expect scpi >\\x20 within 10
at 400
send :PTIMe:LEAPsecond:STATe?
at 401
send :PTIMe:LEAPsecond:DURation?
at 402
send :PTIMe:LEAPsecond:DATE?
at 403
send :PTIMe:LEAPsecond:ACCumulated?
at 640
send :PTIMe:LEAPsecond:STATe?
at 641
send :PTIMe:LEAPsecond:ACCumulated?
at 642
send :PTIMe:TIME?
at 645
stop
";

#[test]
#[ignore = "645 s of board time: minutes unoptimized; make emulator-slow runs it optimized"]
fn a_leap_second_is_announced_and_taken() {
    let (transcript, trace) = run(
        "changes-leap",
        &Run {
            session: LEAP,
            changes: &["leap=2027-01-01T00:00:00Z"],
            // ten minutes before the leap second's midnight
            start: "2026-12-31T23:50:00Z",
            limit: "660",
            options: &["--tap"],
        },
    );
    let one = |command| match answers(&transcript, command)[..] {
        [answer] => answer.to_owned(),
        ref other => panic!("{command}: {other:?}"),
    };
    assert_eq!(answers(&transcript, ":PTIMe:LEAPsecond:STATe?"), ["1", "0"]);
    assert_eq!(one(":PTIMe:LEAPsecond:DURation?"), "+61");
    assert_eq!(one(":PTIMe:LEAPsecond:DATE?"), "+2026,+12,+31");
    assert_eq!(
        answers(&transcript, ":PTIMe:LEAPsecond:ACCumulated?"),
        ["+18", "+19"]
    );
    // 642 s from 23:50:00, less the inserted second
    assert_eq!(one(":PTIMe:TIME?"), "+0,+0,+41");
    assert!(
        trace.iter().any(|line| line.contains("gps > @@Bj\\x01")),
        "the engine's answer, pending an insertion"
    );
}

/// Every satellite's signal lost at 300 s, once the loop has locked,
/// and back at 420 s: the holdover's duration and state
/// (097-59551-02, 5-30) before, in it and after it has ended.
const HOLDOVER: &str = "# holdover on the signals lost and recovery on their return
expect scpi >\\x20 within 10
at 295
send :ROSCillator:HOLDover:DURation?
at 410
send :ROSCillator:HOLDover:DURation?
at 411
send :GPS:SAT:TRAC:COUN?
at 700
send :ROSCillator:HOLDover:DURation?
at 701
send :GPS:SAT:TRAC:COUN?
at 702
stop
";

#[test]
#[ignore = "700 s of board time: minutes unoptimized; make emulator-slow runs it optimized"]
fn the_signals_lost_hold_over_and_their_return_recovers() {
    let (transcript, _) = run(
        "changes-holdover",
        &Run {
            session: HOLDOVER,
            changes: &["signal=all:none at=300", "signal=all:sky at=420"],
            start: GPS_START,
            limit: "720",
            options: &[],
        },
    );
    let held = answers(&transcript, ":ROSCillator:HOLDover:DURation?");
    let [before, during, after] = held[..] else {
        panic!("three answers: {transcript}");
    };
    assert!(before.ends_with(",0"), "{transcript}");
    assert!(during.ends_with(",1"), "in holdover: {transcript}");
    assert!(after.ends_with(",0"), "recovered: {transcript}");
    assert_eq!(
        answers(&transcript, ":GPS:SAT:TRAC:COUN?"),
        ["+0", "+6"],
        "{transcript}"
    );
}

/// The engine's clock stepped 5 s on at 400 s, the loop locked: the
/// firmware's time before and well after, and its alarm.
const STEP: &str = "# the engine's clock stepped
expect scpi >\\x20 within 10
at 395
send :PTIMe:TIME?
at 500
send :PTIMe:TIME?
at 501
stop
";

/// The step.
const STEP_SECONDS: i64 = 5;

#[test]
#[ignore = "500 s of board time: minutes unoptimized; make emulator-slow runs it optimized"]
fn a_step_of_the_engines_clock_moves_the_firmwares() {
    let step = format!("step={STEP_SECONDS} at=400");
    let (transcript, trace) = run(
        "changes-step",
        &Run {
            session: STEP,
            changes: &[&step],
            start: GPS_START,
            limit: "520",
            options: &["--indicators"],
        },
    );
    let times: Vec<i64> = answers(&transcript, ":PTIMe:TIME?")
        .into_iter()
        .map(|time| {
            time.split(',')
                .map(|field| field.parse::<i64>().expect("a number"))
                .fold(0, |seconds, field| seconds * 60 + field)
        })
        .collect();
    let [before, after] = times[..] else {
        panic!("two times: {transcript}");
    };
    assert_eq!(after - before, 500 - 395 + STEP_SECONDS, "{transcript}");
    let at = |line: &str| {
        line.split(' ')
            .find_map(|field| field.strip_prefix("cycle="))
            .and_then(|cycle| cycle.parse::<u64>().ok())
            .map(|cycle| cycle / CPU_HZ)
    };
    assert!(
        trace.iter().any(|line| line.contains("display ")
            && line.contains("text=TIME\\x20RESET\\x20?")
            && at(line).is_some_and(|seconds| seconds >= 400)),
        "the front panel's TIME RESET ?"
    );
    assert!(
        trace
            .iter()
            .any(|line| line.contains("bank=lamp name=alarm lit=1")
                && at(line).is_some_and(|seconds| seconds >= 400)),
        "the alarm lamp lit"
    );
}
