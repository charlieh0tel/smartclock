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

/// The faults early, before the loop does anything with them, and the
/// pins traced: the internal 1 PPS on PGP0 moves with the oscillator.
const EARLY_FAULTS: &str = "# faults early
at 5
event ocxo-step 1e-6
at 20
event ocxo-step -5e-7
at 30
stop
";

/// The same steps at nothing: no fault at all.
const NULL_FAULTS: &str = "# faults of nothing
at 5
event ocxo-step 0
at 20
event ocxo-step 0
at 30
stop
";

/// No faults: the steps' times, and nothing at them.
const NO_FAULTS: &str = "# no faults
at 5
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
    let pulses = rises(&traced("fault-internal-pps", EARLY_FAULTS), "PGP0");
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
