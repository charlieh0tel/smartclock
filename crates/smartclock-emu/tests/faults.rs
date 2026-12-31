//! The faults a script injects (docs/emulator.md, "The faults"), seen
//! by the 58503A 3704 as it measures them: deterministic runs with the
//! warm-up skipped, each bounded in board time.  The command spellings
//! are the 58503A's column of docs/commands.md.  Those that need the
//! loop locked first are slow, so ignored but in `make emulator-slow`.
//! Only with `mc683xx`.

#![cfg(feature = "mc683xx")]

mod common;

use common::HP58503A;
use common::Scratch;
use common::assert_stopped;
use common::gps_line;
use common::run_receiver_with_engine;
use common::script;

/// The synthetic engine's UTC at power-up, fixed, so that the run
/// repeats (docs/emulator.md, "Scripts").
const GPS_START: &str = "2026-10-22T12:00:00Z";

/// The firmware's G, fractional frequency an EFC count, which the
/// 58503A's oscillator's gain is (docs/emulator.md, "The oscillator").
const EFC_GAIN: f64 = 6.25e-13;

/// The answers in `transcript`, echoes and prompts aside: each field
/// that starts with a sign or a digit, as every number the 58503A
/// answers with does and no command, a compound query's split at its
/// semicolons.
fn answers(transcript: &str) -> Vec<&str> {
    transcript
        .split(|c: char| c.is_ascii_whitespace() || c == ';')
        .filter(|word| word.starts_with(|c: char| c == '+' || c == '-' || c.is_ascii_digit()))
        .collect()
}

/// A number answered.
fn number(answer: &str) -> f64 {
    answer
        .parse()
        .unwrap_or_else(|_| panic!("{answer} is no number"))
}

/// The 58503A run on `steps` to `limit` board seconds, its warm-up
/// skipped: its transcript and its trace, without the line naming the
/// script, whose path is the test's.
fn run(name: &str, steps: &str, limit: &str, options: &[&str]) -> (String, Vec<String>) {
    let eeprom = Scratch::new(name);
    let script = script(name, steps);
    let path = script.0.to_str().expect("a path");
    let (transcript, trace) = run_receiver_with_engine(
        HP58503A,
        &eeprom.0,
        &[
            &[
                "--script",
                path,
                "--stop-after",
                limit,
                "--skip-warm-up",
                "--gps-start",
                GPS_START,
            ],
            options,
        ]
        .concat(),
    );
    assert_stopped(&trace);
    let trace = trace
        .into_iter()
        .filter(|line| !line.contains(" port on "))
        .collect();
    (String::from_utf8_lossy(&transcript).into_owned(), trace)
}

/// The oscillator stepped 1e-9 fast at 400 s, the loop locked: the TI,
/// updated every ten seconds, at 405 s and 425 s, and at 1000 s the
/// EFC and the loop's state.
const OCXO_STEP: &str = "# a frequency step on a locked loop
expect scpi >\\x20 within 10
at 398
send :DIAGnostic:ROSCillator:EFControl:ABSolute?
at 400
event ocxo-step 1e-9
at 405
send :PTIMe:TINTerval?
at 425
send :PTIMe:TINTerval?
at 1000
send :DIAGnostic:ROSCillator:EFControl:ABSolute?;:LED:GPSLock?;:LED:HOLDover?
at 1002
stop
";

/// The step `OCXO_STEP` gives, and the span between its TI readings,
/// seconds.
const FREQUENCY_STEP: f64 = 1e-9;
const TI_SPAN: f64 = 20.0;

/// How far the TI's rate and the EFC's move may be from the step's, a
/// fraction of it: the loop acts on both as it pulls the TI back.
const STEP_TOLERANCE: f64 = 0.3;
const EFC_TOLERANCE: f64 = 1.0;

#[test]
#[ignore = "1000 s of board time: minutes unoptimized; make emulator-slow runs it optimized"]
fn a_frequency_step_runs_the_ti_off_and_the_loop_steers_the_efc_back() {
    let (transcript, _) = run("fault-ocxo-step", OCXO_STEP, "1010", &[]);
    let [efc_before, ti_early, ti_late, efc_after, lock, holdover] = answers(&transcript)[..]
    else {
        panic!("six answers: {transcript}");
    };
    // faster, the internal 1 PPS gains on the GPS's: the TI falls
    let rate = (number(ti_late) - number(ti_early)) / TI_SPAN;
    assert!(
        (rate + FREQUENCY_STEP).abs() < STEP_TOLERANCE * FREQUENCY_STEP,
        "{rate}: {transcript}"
    );
    // the frequency rises with the EFC, so the loop takes it down
    let moved = number(efc_after) - number(efc_before);
    let expected = -FREQUENCY_STEP / EFC_GAIN;
    assert!(
        (moved - expected).abs() < EFC_TOLERANCE * expected.abs(),
        "{moved} counts, not about {expected}: {transcript}"
    );
    assert_eq!((lock, holdover), ("1", "0"), "{transcript}");
}

/// The GPS 1 PPS stepped 100 ns late at 400 s, the loop locked: the TI
/// before, and 25 s on, and the lamps' flags.
const PPS_STEP: &str = "# a 1 PPS step on a locked loop
expect scpi >\\x20 within 10
at 398
send :PTIMe:TINTerval?
at 400
event pps-step 100
at 425
send :PTIMe:TINTerval?;:LED:GPSLock?;:LED:HOLDover?
at 427
stop
";

/// `PPS_STEP`'s step, seconds.
const PULSE_STEP: f64 = 100e-9;
/// How much of the step the TI shows 25 s on, at least and at most: the
/// firmware filters it and its loop starts to steer the phase back.
const PULSE_STEP_SHOWN: [f64; 2] = [0.4, 1.1];

#[test]
#[ignore = "430 s of board time: minutes unoptimized; make emulator-slow runs it optimized"]
fn a_1_pps_step_shows_in_the_ti() {
    let (transcript, _) = run("fault-pps-step", PPS_STEP, "430", &[]);
    let [before, after, lock, holdover] = answers(&transcript)[..] else {
        panic!("four answers: {transcript}");
    };
    // later, the GPS 1 PPS falls behind the internal one: the TI falls
    let shown = (number(before) - number(after)) / PULSE_STEP;
    assert!(
        (PULSE_STEP_SHOWN[0]..=PULSE_STEP_SHOWN[1]).contains(&shown),
        "{shown} of the step: {transcript}"
    );
    assert_eq!((lock, holdover), ("1", "0"), "{transcript}");
}

/// The GPS 1 PPS stopped at 400 s, the loop locked, and back at 500 s:
/// the lamps' flags at 450 s and at 700 s.
const PPS_ABSENT: &str = "# a dead 1 PPS line on a locked loop
expect scpi >\\x20 within 10
at 398
send :LED:GPSLock?;:LED:HOLDover?
at 400
event pps-off
at 450
send :LED:GPSLock?;:LED:HOLDover?
at 500
event pps-on
at 700
send :LED:GPSLock?;:LED:HOLDover?
at 702
stop
";

#[test]
#[ignore = "700 s of board time: minutes unoptimized; make emulator-slow runs it optimized"]
fn a_1_pps_stopped_puts_the_loop_in_holdover_and_back_locks_it_again() {
    let (transcript, _) = run("fault-pps-absent", PPS_ABSENT, "710", &[]);
    assert_eq!(
        answers(&transcript),
        ["1", "0", "0", "1", "1", "0"],
        "locked, in holdover, locked again: {transcript}"
    );
}

/// Frequency steps early, before the loop does anything with them: the
/// internal 1 PPS on PGP0 moves with the oscillator.
const EARLY_OCXO_STEPS: &str = "# frequency steps early
at 5
event ocxo-step 1e-6
at 20
event ocxo-step -5e-7
at 30
stop
";

/// 1 PPS faults early, and the firmware's own antenna delay between
/// them: the GPS 1 PPS on PAI displaced, stopped and back, the delay
/// and the step summed.
const EARLY_PPS_FAULTS: &str = "# 1 PPS faults early
expect scpi >\\x20 within 10
at 8
event pps-step -250
at 12
event pps-off
at 15
event pps-on
at 20
send :GPS:REFerence:ADELay 500E-9
at 25
event pps-step 300
at 30
stop
";

/// Every fault early: `EARLY_OCXO_STEPS` and `EARLY_PPS_FAULTS`
/// together.
const EARLY_FAULTS: &str = "# faults early
at 5
event ocxo-step 1e-6
at 8
event pps-step -250
at 12
event pps-off
at 15
event pps-on
at 20
event ocxo-step -5e-7
at 25
event pps-step 300
event pps-jitter 50
at 30
stop
";

/// The same steps at nothing: no fault at all.
const NULL_FAULTS: &str = "# faults of nothing
at 5
event ocxo-step 0
at 8
event pps-step 0
at 12
event pps-on
at 20
event ocxo-step 0
event pps-jitter 0
at 30
stop
";

/// No faults: the steps' times, and nothing at them.
const NO_FAULTS: &str = "# no faults
at 5
at 8
at 12
at 20
at 30
stop
";

/// The trace of a fresh run of `steps`, the pins traced.
fn traced(name: &str, steps: &str) -> Vec<String> {
    run(name, steps, "40", &["--trace", "pins"]).1
}

/// The times, picoseconds, at which the trace's `pin` rises.
fn rises(trace: &[String], pin: &str) -> Vec<u64> {
    let field = format!(" pin={pin} level=1");
    trace
        .iter()
        .filter(|line| line.ends_with(&field))
        .map(|line| {
            let time = line
                .split(' ')
                .find_map(|field| field.strip_prefix("time="))
                .expect("a time");
            time.parse().expect("picoseconds")
        })
        .collect()
}

/// Picoseconds a second.
const PICOSECONDS_PER_SECOND: f64 = 1e12;
/// How far an interval between two pins' rises may be off, seconds: the
/// board's cycle, 59.6 ns, at either end.
const PULSE_ON_CYCLE: f64 = 1.2e-7;

#[test]
fn a_run_with_faults_replays_the_same_each_time() {
    let trace = traced("fault-replay-1", EARLY_FAULTS);
    let again = traced("fault-replay-2", EARLY_FAULTS);
    assert!(trace == again, "the traces differ");
}

#[test]
fn faults_of_nothing_leave_the_run_as_it_was() {
    let steps = |trace: Vec<String>| -> Vec<String> {
        trace
            .into_iter()
            .filter(|line| !line.starts_with("smartclock-emu: script "))
            .collect()
    };
    let null = steps(traced("fault-null", NULL_FAULTS));
    let none = steps(traced("fault-none", NO_FAULTS));
    assert!(null == none, "the traces differ");
}

/// The FPGA's internal 1 PPS, divided down from the oscillator, comes
/// early by the step each second from the step's instant: 1e-6 fast,
/// each interval a microsecond short, then half that, each pulse on the
/// board's cycle.
#[test]
fn a_frequency_step_moves_the_internal_1_pps_from_its_instant() {
    let pulses = rises(&traced("fault-internal-pps", EARLY_OCXO_STEPS), "PGP0");
    let intervals: Vec<f64> = pulses
        .windows(2)
        .map(|pair| (pair[1] - pair[0]) as f64 / PICOSECONDS_PER_SECOND)
        .collect();
    let within = |seconds: f64, from: f64, to: f64| {
        pulses
            .windows(2)
            .zip(&intervals)
            .filter(|(pair, _)| {
                let start = pair[0] as f64 / PICOSECONDS_PER_SECOND;
                start > from && start < to
            })
            .map(|(_, interval)| *interval)
            .all(|interval| (interval - seconds).abs() < PULSE_ON_CYCLE)
    };
    assert!(within(1.0, 2.5, 4.0), "{intervals:?}");
    assert!(within(1.0 - 1e-6, 5.5, 19.0), "{intervals:?}");
    assert!(within(1.0 - 5e-7, 20.5, 29.0), "{intervals:?}");
}

/// Nanoseconds a second.
const NANOSECONDS_PER_SECOND: i64 = 1_000_000_000;
/// Picoseconds a nanosecond.
const PICOSECONDS_PER_NANOSECOND: u64 = 1000;

/// The GPS 1 PPS on PAI, each rise as its second and its displacement
/// from it, nanoseconds, the engine's pulses being on whole seconds of
/// board time.
fn gps_pulses(trace: &[String]) -> Vec<(i64, i64)> {
    rises(trace, "PAI")
        .into_iter()
        .map(|picoseconds| {
            let nanoseconds =
                i64::try_from(picoseconds / PICOSECONDS_PER_NANOSECOND).expect("nanoseconds");
            let second = (nanoseconds + NANOSECONDS_PER_SECOND / 2) / NANOSECONDS_PER_SECOND;
            (second, nanoseconds - second * NANOSECONDS_PER_SECOND)
        })
        .collect()
}

/// The GPS 1 PPS as the firmware's input sees it: on the second until
/// the step at 8 s, 250 ns early after it, none from the stop at 12 s
/// to the start at 15 s, and at the end the step of 300 ns late summed
/// with the firmware's 500 ns antenna delay, which moves it earlier.
#[test]
fn a_1_pps_fault_displaces_or_stops_the_pulse_the_firmware_sees() {
    let pulses = gps_pulses(&traced("fault-gps-pps", EARLY_PPS_FAULTS));
    let at = |second: i64| {
        pulses
            .iter()
            .find(|(of, _)| *of == second)
            .map(|(_, displacement)| *displacement)
    };
    for second in 1..=8 {
        assert_eq!(at(second), Some(0), "{second}: {pulses:?}");
    }
    for second in (9..=12).chain(16..=20) {
        assert_eq!(at(second), Some(-250), "{second}: {pulses:?}");
    }
    for second in 13..=15 {
        assert_eq!(at(second), None, "{second}: {pulses:?}");
    }
    for second in 27..=30 {
        assert_eq!(at(second), Some(300 - 500), "{second}: {pulses:?}");
    }
}

/// A fault that moves the next 1 PPS before its own instant puts the
/// pulse out at that instant, never in the past: a step of 0.9 s early
/// half way through a second, and a jitter of a millisecond's sigma
/// whose first draw, the seed's, is 0.45 ms early, given a tenth of a
/// millisecond before the second.
#[test]
fn a_1_pps_fault_puts_no_pulse_before_its_instant() {
    const SECONDS: u64 = 1_000_000_000_000;
    /// A cycle of the board's own clock, picoseconds, rounded up.
    const CYCLE_PICOSECONDS: u64 = 59_605;
    let cases = [
        (
            "fault-pps-past-step",
            "at 5.5\nevent pps-step -900000000\n",
            5.5,
        ),
        (
            "fault-pps-past-jitter",
            "at 5.9999\nevent pps-jitter 1000000\n",
            5.9999,
        ),
    ];
    for (name, steps, instant) in cases {
        let (_, trace) = run(name, steps, "7", &["--trace", "pins", "--seed", "2"]);
        // the step's time on the board's cycles, the fraction dropped
        let instant = (instant * PICOSECONDS_PER_SECOND) as u64 - CYCLE_PICOSECONDS;
        let first = rises(&trace, "PAI")
            .into_iter()
            .find(|&at| at > 5 * SECONDS)
            .expect("a pulse after 5 s");
        assert!(
            (instant..6 * SECONDS).contains(&first),
            "{name}: {first} ps"
        );
    }
}

/// The GPS 1 PPS jittered by a sigma of 1 us from 5 s, and the jitter
/// off at 60 s.
const PPS_JITTER: &str = "# a jittered 1 PPS
at 5
event pps-jitter 1000
at 60
event pps-jitter 0
at 70
stop
";

/// `PPS_JITTER`'s sigma, nanoseconds, and how far the pulses' measured
/// spread and mean may be from it and from nothing, a fraction of it:
/// about four standard errors over its 55 pulses.
const JITTER_SIGMA: f64 = 1000.0;
const JITTER_SPREAD_TOLERANCE: f64 = 0.4;
const JITTER_MEAN_TOLERANCE: f64 = 0.55;

/// The GPS 1 PPS on PAI jittered: on the second before and after, and
/// between spread about the sigma, each pulse its own draw.
#[test]
fn a_jittered_1_pps_spreads_by_its_sigma() {
    let pulses = gps_pulses(&traced("fault-pps-jitter", PPS_JITTER));
    let displaced = |from: i64, to: i64| -> Vec<f64> {
        pulses
            .iter()
            .filter(|(second, _)| (from..=to).contains(second))
            .map(|(_, displacement)| *displacement as f64)
            .collect()
    };
    assert!(displaced(1, 5).iter().all(|at| *at == 0.0), "{pulses:?}");
    assert!(displaced(61, 70).iter().all(|at| *at == 0.0), "{pulses:?}");
    let jittered = displaced(6, 60);
    let count = jittered.len() as f64;
    let mean = jittered.iter().sum::<f64>() / count;
    let spread =
        (jittered.iter().map(|at| (at - mean).powi(2)).sum::<f64>() / (count - 1.0)).sqrt();
    assert!(
        (spread - JITTER_SIGMA).abs() < JITTER_SPREAD_TOLERANCE * JITTER_SIGMA,
        "{spread} ns: {pulses:?}"
    );
    assert!(
        mean.abs() < JITTER_MEAN_TOLERANCE * JITTER_SIGMA,
        "{mean} ns: {pulses:?}"
    );
}

/// The next pulse's error given at 30.25 s, once the firmware has asked
/// the engine for `@@En` each second, and the power cycled at 32 s.
const PPS_SAWTOOTH: &str = "# a sawtooth reported across a power cycle
at 30.25
event pps-sawtooth -12
at 32
event power-cycle
at 64
stop
";

/// The firmware's engine reports the error in its next second's `@@En`,
/// second 31's, and not in second 30's, and goes on reporting it after
/// the power cycle; the 1 PPS stays on the second.
#[test]
fn a_sawtooth_is_reported_from_the_next_second_and_through_a_power_cycle() {
    const MESSAGE: &[u8] = b"@@En";
    /// The sawtooth's place in the message (VP p. 142), and its bytes of
    /// -12 ns.
    const SAWTOOTH: usize = 25;
    const REPORTED: u8 = 0xf4;
    const FIRST_REPORTED: u64 = 31;
    const CYCLED: u64 = 32;
    let options = ["--trace", "gps-serial,pins"];
    let (_, trace) = run("fault-pps-sawtooth", PPS_SAWTOOTH, "66", &options);
    let sent: Vec<_> = gps_line(&trace)
        .into_iter()
        .filter(|byte| !byte.sent)
        .collect();
    let reports: Vec<(u64, u8)> = sent
        .windows(SAWTOOTH + 1)
        .filter(|message| {
            message
                .iter()
                .zip(MESSAGE)
                .all(|(byte, of)| byte.byte == *of)
        })
        .map(|message| (message[0].at / SECOND, message[SAWTOOTH].byte))
        .collect();
    for second in [FIRST_REPORTED - 1, FIRST_REPORTED] {
        assert!(
            reports.iter().any(|(of, _)| *of == second),
            "second {second}'s: {reports:?}"
        );
    }
    assert!(
        reports.iter().any(|(of, _)| *of > CYCLED),
        "after the power cycle: {reports:?}"
    );
    for (second, sawtooth) in &reports {
        let expected = if *second < FIRST_REPORTED {
            0
        } else {
            REPORTED
        };
        assert_eq!(*sawtooth, expected, "second {second}'s: {reports:?}");
    }
    let pulses = gps_pulses(&trace);
    assert!(pulses.iter().all(|(_, displacement)| *displacement == 0));
}

/// The GPS engine silent at 12 s, the receiver's power cycled at 16 s
/// with it silent, and back at 24 s: the engine's line and its 1 PPS.
const GPS_SILENT: &str = "# a silent GPS engine across a power cycle
at 12
event gps-silent
at 16
event power-cycle
at 24
event gps-back
at 32
stop
";

/// `GPS_SILENT`'s times, picoseconds of the run's board time: the
/// silence, the power cycle and the engine back.
const SILENT_AT: u64 = 12_000_000_000_000;
const CYCLED_AT: u64 = 16_000_000_000_000;
const BACK_AT: u64 = 24_000_000_000_000;
/// A second of board time, picoseconds.
const SECOND: u64 = 1_000_000_000_000;

/// Silent, the engine sends nothing after its messages of the second
/// the step is at, through a power cycle, which carries the silence,
/// until the second after it is back, though the firmware sends it
/// commands; its 1 PPS goes on, which `pps-off` stops apart.  The run
/// replays the same.
#[test]
fn a_silent_gps_engine_sends_nothing_until_it_is_back_its_pulse_going_on() {
    let options = ["--trace", "gps-serial,pins"];
    let (transcript, trace) = run("fault-gps-silent-1", GPS_SILENT, "34", &options);
    let line = gps_line(&trace);
    let count = |sent: bool, from: u64, to: u64| {
        line.iter()
            .filter(|byte| byte.sent == sent && (from..to).contains(&byte.at))
            .count()
    };
    let engine = |from, to| count(false, from, to);
    let firmware = |from, to| count(true, from, to);
    assert!(engine(0, SILENT_AT) > 0, "the engine before");
    assert!(
        engine(SILENT_AT, SILENT_AT + SECOND) > 0,
        "the second's own"
    );
    assert_eq!(engine(SILENT_AT + SECOND, BACK_AT + SECOND), 0, "silent");
    assert!(engine(BACK_AT + SECOND, u64::MAX) > 0, "the engine back");
    assert!(
        firmware(SILENT_AT, CYCLED_AT) > 0,
        "the firmware's commands"
    );
    assert!(
        firmware(CYCLED_AT, BACK_AT) > 0,
        "the firmware's after the cycle"
    );
    let pulses = gps_pulses(&trace);
    for second in 13..=15 {
        assert!(
            pulses.iter().any(|&(of, _)| of == second),
            "{second}: {pulses:?}"
        );
    }
    let (transcript_again, trace_again) = run("fault-gps-silent-2", GPS_SILENT, "34", &options);
    assert!(transcript == transcript_again, "the transcripts differ");
    assert!(trace == trace_again, "the traces differ");
}

/// The GPS engine silent at 300 s, the loop locked, and back at 400 s:
/// the tracked count and the lamps' flags before, 30 s and 80 s into
/// the silence and 200 s after it, and the error queue.
const GPS_SILENT_LOCKED: &str = "# a silent GPS engine on a locked loop
expect scpi >\\x20 within 10
at 298
send :GPS:SATellite:TRACking:COUNt?;:LED:GPSLock?;:LED:HOLDover?
at 300
event gps-silent
at 330
send :GPS:SATellite:TRACking:COUNt?;:LED:GPSLock?;:LED:HOLDover?
at 380
send :GPS:SATellite:TRACking:COUNt?;:LED:GPSLock?;:LED:HOLDover?
at 400
event gps-back
at 600
send :GPS:SATellite:TRACking:COUNt?;:LED:GPSLock?;:LED:HOLDover?
at 601
send :SYSTem:ERRor?
at 603
stop
";

#[test]
#[ignore = "600 s of board time: minutes unoptimized; make emulator-slow runs it optimized"]
fn a_silent_gps_engine_puts_the_loop_in_holdover_and_back_locks_it_again() {
    let (transcript, _) = run("fault-gps-silent-locked", GPS_SILENT_LOCKED, "610", &[]);
    assert_eq!(
        answers(&transcript)[..12],
        [
            "+6", "1", "0", // locked
            "+0", "1", "0", // nothing heard, still locked on the 1 PPS
            "+0", "0", "1", // in holdover
            "+6", "1", "0", // locked again
        ],
        "{transcript}"
    );
    assert!(
        transcript.contains("+0,\"No error\""),
        "no error queued: {transcript}"
    );
}
