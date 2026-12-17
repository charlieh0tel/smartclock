//! The truth record (docs/emulator.md, "Tracing"): the oscillator's
//! phase against the board's time, its frequency and its EFC DAC's
//! word, each second of board time, on the 58503A 3704 run
//! deterministically.  On the default core, so only with `mc683xx`.

#![cfg(feature = "mc683xx")]

mod common;

use common::CPU_HZ;
use common::HP58503A;
use common::Output;
use common::Scratch;
use common::answer;
use common::run_receiver;
use common::script;

/// The session: the EFC asked for once the boot has set it.
const SESSION: &str = "# the EFC
at 12
send :DIAGnostic:ROSCillator:EFControl:ABSolute?
expect scpi >\\x20 within 5
";

/// The run's length, board seconds.
const SECONDS: u64 = 20;

/// The oscillator's offset at the EFC's middle and its gain, an EFC
/// count, the run's own, so that `y` is known from the word.
const OFFSET: f64 = 1e-8;
const GAIN: f64 = 4e-13;
const OSCILLATOR: [&str; 4] = ["--ocxo-offset", "1e-8", "--ocxo-efc-gain", "4e-13"];

/// The EFC's counts a DAC step, and the DAC's middle.
const COUNTS_PER_STEP: f64 = 16.0;
const MIDDLE: u16 = 0x8000;

/// The dither `efc_write_dithered` adds to the EFC before its top 16 bits
/// go to the DAC, counts: up to 39 up and, from the byte past its table,
/// 78 down (firmware/quirks.md, "Reads past a table").
const DITHER_UP: i64 = 39;
const DITHER_DOWN: i64 = 78;

/// Picoseconds a second.
const PICOSECONDS_PER_SECOND: u64 = 1_000_000_000_000;

/// How long before a record the last EFC transfer must be for the
/// record's word to be that transfer's: a millisecond, far past a
/// transfer and its strobe, far short of the firmware's 10 ms between
/// writes.
const QUIET: u64 = CPU_HZ / 1000;

/// A truth record's fields.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Truth {
    cycle: u64,
    time: u64,
    phase: i64,
    y: f64,
    dac: u16,
}

/// The truth record `line` holds, if it is one, its fields checked in
/// their order.
fn truth(line: &str) -> Option<Truth> {
    let fields = line.strip_prefix("smartclock-emu: truth ")?;
    let values: Vec<&str> = fields
        .split(' ')
        .zip(["cycle", "time", "phase", "y", "dac"])
        .map(|(field, key)| {
            field
                .strip_prefix(key)
                .and_then(|rest| rest.strip_prefix('='))
                .unwrap_or_else(|| panic!("{key} in its place: {line}"))
        })
        .collect();
    assert_eq!(values.len(), 5, "{line}");
    let dac = values[4].strip_prefix("0x").expect("a hexadecimal word");
    assert_eq!(dac.len(), 4, "{line}");
    Some(Truth {
        cycle: values[0].parse().expect("a cycle"),
        time: values[1].parse().expect("a time"),
        phase: values[2].parse().expect("a phase"),
        y: values[3].parse().expect("a frequency"),
        dac: u16::from_str_radix(dac, 16).expect("a word"),
    })
}

/// The truth records in `trace`.
fn truths(trace: &[String]) -> Vec<Truth> {
    trace.iter().filter_map(|line| truth(line)).collect()
}

/// The session's run under `name`, tracing `traced`, with `options`.
fn session(name: &str, traced: &str, options: &[&str]) -> Output {
    scripted(name, SESSION, traced, options)
}

/// The run of the script `text` under `name`, tracing `traced`, with
/// `options`.
fn scripted(name: &str, text: &str, traced: &str, options: &[&str]) -> Output {
    let eeprom = Scratch::new(name);
    let script = script(name, text);
    let path = script.0.to_str().expect("a path");
    let limit = SECONDS.to_string();
    let (transcript, trace) = run_receiver(
        HP58503A,
        &eeprom.0,
        &[
            &["--script", path, "--stop-after", &limit, "--trace", traced],
            options,
        ]
        .concat(),
    );
    // the ports' lines name the ports the system chose
    let trace = trace
        .into_iter()
        .filter(|line| !line.contains(" port on "))
        .collect();
    (transcript, trace)
}

/// A record each second from the power-up, on the second, the first
/// before the firmware has written the DAC; its word the EFC's the
/// firmware asked for, and the one the last QSPI transfer to the DAC
/// gave; `y` the configured offset and gain's at that word.  The run
/// is the same twice, and the records move nothing else in it.
#[test]
fn the_truth_is_the_oscillators_each_second() {
    let (transcript, trace) = session("truth-1", "truth,qspi", &OSCILLATOR);
    let records = truths(&trace);
    let times: Vec<u64> = records.iter().map(|record| record.time).collect();
    let seconds: Vec<u64> = (0..=SECONDS)
        .map(|second| second * PICOSECONDS_PER_SECOND)
        .collect();
    assert_eq!(times, seconds);
    let first = records[0];
    assert_eq!((first.cycle, first.phase, first.dac), (0, 0, MIDDLE));

    for record in &records {
        let efc = GAIN * COUNTS_PER_STEP * (f64::from(record.dac) - f64::from(MIDDLE));
        assert!((record.y - (OFFSET + efc)).abs() < 1e-17, "{record:?}");
    }
    assert!(
        records.iter().any(|record| record.dac != MIDDLE),
        "the firmware moves the EFC"
    );

    let transfers: Vec<(u64, u16)> = trace
        .iter()
        .filter_map(|line| line.strip_prefix("mc68331: qspi cycle="))
        .filter(|fields| fields.contains(" pcs=0x7 "))
        .map(|fields| {
            let (cycle, rest) = fields.split_once(' ').expect("fields");
            let out = rest
                .split(' ')
                .find_map(|field| field.strip_prefix("out=0x"))
                .expect("a word out");
            (
                cycle.parse().expect("a cycle"),
                u16::from_str_radix(out, 16).expect("a word"),
            )
        })
        .collect();
    let quiet = records
        .iter()
        .filter_map(|record| {
            let last = transfers
                .iter()
                .rev()
                .find(|(cycle, _)| *cycle < record.cycle)?;
            (record.cycle - last.0 > QUIET).then_some((record, last.1))
        })
        .inspect(|(record, word)| assert_eq!(record.dac, *word, "{record:?}"))
        .count();
    assert!(quiet >= 10, "{quiet} records at a quiet moment");

    let transcript = String::from_utf8_lossy(&transcript);
    let efc: i64 = answer(&transcript, ":DIAGnostic:ROSCillator:EFControl:ABSolute?")
        .trim_start_matches('+')
        .parse()
        .expect("the EFC");
    let at_query = records[12];
    let word = i64::from(at_query.dac) * COUNTS_PER_STEP as i64;
    assert!(
        (efc - DITHER_DOWN - (COUNTS_PER_STEP as i64 - 1)..=efc + DITHER_UP).contains(&word),
        "{efc} and {at_query:?}"
    );

    let (transcript_again, trace_again) = session("truth-2", "truth,qspi", &OSCILLATOR);
    assert!(transcript == String::from_utf8_lossy(&transcript_again));
    assert!(trace == trace_again, "the traces differ");

    let (untraced_transcript, untraced) = session("truth-3", "qspi", &OSCILLATOR);
    assert!(transcript == String::from_utf8_lossy(&untraced_transcript));
    let without: Vec<&String> = trace.iter().filter(|line| truth(line).is_none()).collect();
    assert!(
        without == untraced.iter().collect::<Vec<_>>(),
        "the truth records moved the run"
    );
}

/// The phase is `y` integrated: with no gain, the word moves nothing,
/// and the white noise's draws change `y` only on the second, so that
/// each second's phase moves by that second's `y`, to its rounding.
#[test]
fn the_phase_integrates_y() {
    let (_, trace) = session(
        "truth-integral",
        "truth",
        &[
            "--ocxo-offset",
            "1e-8",
            "--ocxo-efc-gain",
            "0",
            "--ocxo-white-fm",
            "1e-10",
        ],
    );
    let records = truths(&trace);
    assert_eq!(records.len() as u64, SECONDS + 1);
    for pair in records.windows(2) {
        let moved = pair[1].phase - pair[0].phase;
        let integral = pair[0].y * PICOSECONDS_PER_SECOND as f64;
        assert!((moved as f64 - integral).abs() <= 1.0, "{pair:?}");
    }
    assert!(
        records.windows(2).all(|pair| pair[0].y != pair[1].y),
        "the noise moves y each second"
    );
}

/// A power cycle part way through a second: the power-on reset's
/// `run_time` joins each power-up's truth records to the run's clock,
/// on which they go on in order, the new power-up's from where the
/// power cycle came.
#[test]
fn the_power_ons_run_time_joins_the_clocks() {
    const CYCLED_AT: u64 = 3_500_000_000_000;
    let eeprom = Scratch::new("truth-power-cycle");
    let script = script("truth-power-cycle", "at 3.5\nevent power-cycle\n");
    let path = script.0.to_str().expect("a path");
    let (_, trace) = run_receiver(
        HP58503A,
        &eeprom.0,
        &["--script", path, "--stop-after", "7", "--trace", "truth"],
    );
    let run_times: Vec<u64> = trace
        .iter()
        .filter_map(|line| {
            line.strip_prefix("smartclock-emu: reset cycle=0 cause=PowerOn run_time=")
        })
        .map(|run_time| run_time.parse().expect("a time"))
        .collect();
    assert_eq!(run_times.len(), 2, "{run_times:?}");
    assert_eq!(run_times[0], 0);
    // the power cycle is taken at the end of the slice its step is in
    let slice = PICOSECONDS_PER_SECOND / 1000;
    assert!(
        (CYCLED_AT..CYCLED_AT + slice).contains(&run_times[1]),
        "{run_times:?}"
    );
    let records = truths(&trace);
    let mut power_up = 0;
    let joined: Vec<u64> = records
        .iter()
        .enumerate()
        .map(|(index, record)| {
            if index > 0 && record.time == 0 {
                power_up += 1;
            }
            run_times[power_up] + record.time
        })
        .collect();
    assert_eq!(power_up, 1, "one power cycle");
    assert!(
        joined.windows(2).all(|pair| pair[0] < pair[1]),
        "{joined:?}"
    );
    assert_eq!(joined.iter().filter(|&&at| at < run_times[1]).count(), 4);
}

/// Each power-up's power-on record comes before every other record of
/// the power-up, the run's first's and a power cycle's, so that a
/// reader adding the latest `run_time` to a record's `time` puts it on
/// the run's clock: the truth records, and the bytes a script sends at
/// the power cycle's instant, which the new board is given first.
#[test]
fn the_power_on_record_leads_its_power_up() {
    const POWER_ON: &str = "smartclock-emu: reset cycle=0 cause=PowerOn ";
    let eeprom = Scratch::new("truth-power-on-first");
    let script = script(
        "truth-power-on-first",
        "at 3.5\nevent power-cycle\nsend *IDN?\n",
    );
    let path = script.0.to_str().expect("a path");
    let (_, trace) = run_receiver(
        HP58503A,
        &eeprom.0,
        &[
            "--script",
            path,
            "--stop-after",
            "6",
            "--trace",
            "truth,serial",
        ],
    );
    let time = |line: &str| {
        line.split(' ')
            .find_map(|field| field.strip_prefix("time="))
            .map(|time| time.parse::<u64>().expect("a time"))
    };
    let mut power_ons = 0;
    let mut last = None;
    for line in &trace {
        if line.starts_with(POWER_ON) {
            power_ons += 1;
            last = Some(0);
        } else if let Some(at) = time(line) {
            assert!(last.is_some_and(|last| at >= last), "{line}");
            last = Some(at);
        }
    }
    assert_eq!(power_ons, 2);
}

/// An `ocxo-step 0` part way through a second leaves the run's records
/// as they are without it while the oscillator drifts: its aging and
/// warm-up go on moving its frequency on the whole second.
#[test]
fn a_zero_ocxo_step_leaves_a_drifting_run_as_it_was() {
    let drifting = ["--ocxo-aging", "1e-8", "--ocxo-warm-up", "1e-8"];
    let records = |name: &str, text: &str| -> Vec<String> {
        scripted(name, text, "truth", &drifting)
            .1
            .into_iter()
            .filter(|line| !line.starts_with("smartclock-emu: script "))
            .collect()
    };
    let stepped = records("truth-zero-step", "at 5.3\nevent ocxo-step 0\n");
    let unstepped = records("truth-no-step", "at 5.3\n");
    assert!(stepped == unstepped, "the records differ");
}

/// A truth record's `y` in the model's units, 1e-18, as it holds it.
fn attoparts(y: f64) -> i64 {
    (y * 1e18).round() as i64
}

/// An `ocxo-step` fault is in `y` from its instant: the first record
/// after it has `y` moved by exactly the step, and the phase goes on
/// through it, each second's move that second's `y` integrated, the
/// step's second split at its instant.
#[test]
fn an_ocxo_step_is_in_y_from_its_instant() {
    /// The step, and its 1e-18s.
    const STEP: &str = "1e-9";
    const STEP_PARTS: i64 = 1_000_000_000;
    /// The step's second and the part of it before the step.
    const STEPPED_IN: usize = 6;
    const BEFORE: f64 = 0.5;
    let (_, trace) = scripted(
        "truth-ocxo-step",
        &format!(
            "at {}\nevent ocxo-step {STEP}\n",
            STEPPED_IN as f64 + BEFORE
        ),
        "truth",
        &["--ocxo-offset", "1e-8", "--ocxo-efc-gain", "0"],
    );
    let records = truths(&trace);
    assert_eq!(records.len() as u64, SECONDS + 1);
    let offset = attoparts(OFFSET);
    for (second, record) in records.iter().enumerate() {
        let stepped = if second > STEPPED_IN { STEP_PARTS } else { 0 };
        assert_eq!(attoparts(record.y), offset + stepped, "{record:?}");
    }
    for (second, pair) in records.windows(2).enumerate() {
        let moved = pair[1].phase - pair[0].phase;
        let integral = if second == STEPPED_IN {
            (BEFORE * pair[0].y + (1.0 - BEFORE) * pair[1].y) * PICOSECONDS_PER_SECOND as f64
        } else {
            pair[0].y * PICOSECONDS_PER_SECOND as f64
        };
        assert!((moved as f64 - integral).abs() <= 1.0, "{pair:?}");
    }
}
