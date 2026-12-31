//! The engine's part saved and restored: at awkward instants, run on
//! alike; another configuration refused by name; damaged snapshots
//! refused or taken whole.

use std::any::Any;
use std::collections::VecDeque;

use gps_types::codec::Direction;
use mc683xx_board::Environment;
use mc683xx_board::peripheral::Drive;
use mc683xx_board::peripheral::Peripheral;
use mc683xx_board::registry::Context;
use mc683xx_board::registry::Parameters;
use mc683xx_board::registry::Registry;
use mc683xx_board::signal::Serial;
use mc683xx_board::signal::Signal;
use mc683xx_board::time::Span;
use mc683xx_board::time::Time;
use mc683xx_cpu32::Frequency;
use mc683xx_cpu32::state::StateError;
use mc683xx_modules::qsm::sci::Frame;
use motorola_oncore::framing::MessageId;
use motorola_oncore::framing::OVERHEAD;
use motorola_oncore::message::AT_POSITION_HOLD;
use motorola_oncore::message::AZ_CABLE_DELAY;
use motorola_oncore::message::BJ_LEAP_SECOND_PENDING;
use motorola_oncore::message::CA_SELF_TEST;
use motorola_oncore::message::CJ_RECEIVER_ID;
use motorola_oncore::message::EA_POSITION_STATUS;
use motorola_oncore::message::data_length;
use proptest::prelude::ProptestConfig;
use proptest::prelude::any;
use proptest::prop_assert;
use proptest::prop_assert_eq;
use proptest::proptest;
use smartclock_gps::engine::state::STATE_VERSION;
use smartclock_gps::record::Antenna;

use super::super::FURUNO;
use super::super::GPS;
use super::super::register;
use super::GpsPart;
use super::LineByte;
use super::LineTrace;
use super::PartState;
use super::another_engine_version;
use crate::board::snapshot;
use crate::board::system_clock::test_drive;
use crate::board::system_clock::test_moment;
use crate::fault::Fault;
use crate::gps::engine::state::ENGINE_STATE;
use crate::gps::scenario::GpsChange;

/// The part's name and its run's seed.
const NAME: &str = "gps";
const SEED: u64 = 7;
/// UTC at power-up: ten seconds before a leap second, which `LEAP`
/// announces from the start.
const START: &str = "2026-10-22T23:59:50Z";
const LEAP: &str = "leap=2026-10-23T00:00:00Z";
/// Each engine's parameters: the Oncore eight channels, both with noise
/// on their position.
const ONCORE: &str =
    "engine = \"b4121\"\nsaved = \"58503a\"\nhorizontal_noise = 3.0\nvertical_noise = 5.0";
const GT_74: &str = "horizontal_noise = 3.0\nvertical_noise = 5.0";
/// Where every run ends, past the leap second.
const END: Time = Time::from_secs(14);
/// A frame's time on the line: 10 bits at 9600 baud.
const FRAME: Span = Span::from_picos(1_041_666_667);

/// What a run gives the part at a time.
#[derive(Debug, Clone, Copy)]
enum Input {
    /// A byte from the firmware, its start bit now.
    Byte(u8),
    /// The antenna connected or not.
    Antenna(bool),
    /// A script's fault.
    Fault(Fault),
    /// A script's write-gps.
    Inject(&'static [u8]),
}

/// What a run saw the part do, in its order.
#[derive(Debug, Clone, PartialEq)]
enum Seen {
    /// A port driven at a time, at the call it was driven by.
    Driven(usize, Time, Signal),
    /// What the firmware sent, as the run takes it.
    Heard(Vec<u8>),
    /// The line's bytes, as the run takes them.
    Line(Vec<LineByte>),
}

/// `milliseconds` of board time.
fn at(milliseconds: u64) -> Time {
    Time::ZERO + Span::from_millis(milliseconds)
}

/// `bytes` from the firmware back to back from `start`.
fn bytes_at(start: Time, bytes: &[u8]) -> Vec<(Time, Input)> {
    (0..)
        .zip(bytes)
        .map(|(index, byte)| (start + FRAME * index, Input::Byte(*byte)))
        .collect()
}

/// Oncore message `id`, its data `data` and zeros after.
fn oncore(id: MessageId, data: &[u8]) -> Vec<u8> {
    let mut body = data.to_vec();
    body.resize(
        data_length(id, Direction::ToReceiver).expect("a command"),
        0,
    );
    let mut frame = vec![0; OVERHEAD + body.len()];
    motorola_oncore::framing::encode(id, &body, &mut frame).expect("room for the frame");
    frame
}

/// The engine's own messages a run sends, each at a time.
fn commands(kind: &str) -> Vec<(u64, Vec<u8>)> {
    let sentence = |text: &str| format!("{text}\r\n").into_bytes();
    if kind == FURUNO {
        vec![
            (300, sentence("$PFEC,GPint,tst00")),
            (2400, sentence("$PFEC,GPrrs,1,100,2")),
            (3100, sentence("$PFEC,GPset,t-000250")),
            (10_400, sentence("$PFEC,GPint,tst00")),
        ]
    } else {
        vec![
            (300, oncore(CJ_RECEIVER_ID, &[])),
            (1200, oncore(EA_POSITION_STATUS, &[1])),
            (2400, oncore(AZ_CABLE_DELAY, &250_000_u32.to_be_bytes())),
            (3100, oncore(CA_SELF_TEST, &[])),
            (4500, oncore(BJ_LEAP_SECOND_PENDING, &[])),
            (6300, oncore(AT_POSITION_HOLD, &[1])),
            (10_400, oncore(CJ_RECEIVER_ID, &[])),
        ]
    }
}

/// Every run's inputs: the engine's messages, the antenna off and on,
/// the 1 PPS stepped later, then earlier than the board's time, jitter,
/// its error reported, silence and a write-gps.
fn inputs(kind: &str) -> Vec<(Time, Input)> {
    let mut inputs: Vec<_> = commands(kind)
        .into_iter()
        .flat_map(|(start, bytes)| bytes_at(at(start), &bytes))
        .chain([
            (at(5250), Input::Antenna(false)),
            (at(6250), Input::Fault(Fault::PpsSawtooth(-12))),
            (at(6800), Input::Antenna(true)),
            (at(6900), Input::Fault(Fault::PpsSawtooth(7))),
            (at(7100), Input::Fault(Fault::PpsStep(300_000_000))),
            (at(8900), Input::Fault(Fault::PpsStep(-900_000_000))),
            (at(9200), Input::Fault(Fault::PpsJitter(100.0))),
            (at(10_100), Input::Fault(Fault::GpsSilent)),
            (at(11_500), Input::Fault(Fault::GpsBack)),
            (at(12_200), Input::Inject(b"@@x")),
        ])
        .collect();
    inputs.sort_by_key(|(at, _)| *at);
    inputs
}

/// The part of `kind` from `parameters`, its run's seed `seed`, its line
/// traced, as a run builds it.
fn constructed(kind: &str, parameters: &str, seed: u64) -> Box<GpsPart> {
    let mut registry = Registry::with_builtins();
    register(&mut registry).expect("the names are new");
    let parameters = Parameters::parse(parameters).expect("a table");
    let mut environment = Environment::default();
    environment.seed = seed;
    let constructed = registry
        .construct(kind, &Context::new(NAME, &parameters, &environment))
        .unwrap_or_else(|error| panic!("{error}"));
    let peripheral: Box<dyn Any> = constructed.peripheral;
    let mut part = peripheral.downcast::<GpsPart>().expect("the engine");
    part.traced = Some(LineTrace::default());
    part
}

/// The part of `kind` from `table` past its start, its sky changed by
/// `LEAP`.
fn built(kind: &str, table: &str) -> Box<GpsPart> {
    let mut part = constructed(kind, &format!("start = \"{START}\"\n{table}"), SEED);
    let change: GpsChange = LEAP.parse().expect("a change");
    part.engine
        .set_changes(START.parse().expect("a time"), &[change])
        .expect("changed");
    part
}

/// The table of `kind`'s engine.
fn table(kind: &str) -> &'static str {
    if kind == FURUNO { GT_74 } else { ONCORE }
}

/// `input` given to `part` at `now`.
fn give(part: &mut GpsPart, input: Input, now: Time, drive: &mut Drive<'_>) {
    match input {
        Input::Byte(byte) => {
            let frame = Serial::new(Frame::Data(u16::from(byte)), Frequency::from_hz(9600), 10);
            part.input(GpsPart::RX, Signal::Serial(frame), drive);
        }
        Input::Antenna(connected) => part.engine.set_antenna(connected),
        Input::Fault(Fault::GpsSilent) => part.engine.set_silent(true),
        Input::Fault(Fault::GpsBack) => part.engine.set_silent(false),
        Input::Fault(fault) => {
            assert!(part.engine.fault_pulses(fault));
            part.faulted_at = Some(now);
        }
        Input::Inject(bytes) => part.inject(bytes, now),
    }
}

/// What `part` does after `from` to `to` given `kind`'s inputs, its
/// inputs given before its own events at one time, and its events at
/// `to` taken if `through`; what it heard and its line's bytes taken
/// after each call, as a run takes them.
fn run(part: &mut GpsPart, kind: &str, from: Time, to: Time, through: bool) -> Vec<Seen> {
    let mut pending = inputs(kind)
        .into_iter()
        .filter(|(at, _)| *at > from && *at <= to)
        .peekable();
    let mut seen = Vec::new();
    loop {
        let event = part
            .next_event(test_moment(from))
            .filter(|event| *event < to || through && *event == to);
        let input = pending.peek().copied();
        let now = match (event, input) {
            (_, Some((now, input))) if event.is_none_or(|event| now <= event) => {
                pending.next();
                let mut drive = test_drive(now);
                give(part, input, now, &mut drive);
                seen.extend(
                    drive
                        .finish()
                        .driven
                        .into_iter()
                        .map(|driven| Seen::Driven(driven.port, driven.at, driven.signal)),
                );
                now
            }
            (Some(now), _) => {
                let mut drive = test_drive(now);
                part.advance(&mut drive);
                seen.extend(
                    drive
                        .finish()
                        .driven
                        .into_iter()
                        .map(|driven| Seen::Driven(driven.port, driven.at, driven.signal)),
                );
                now
            }
            (None, _) => return seen,
        };
        let heard = std::mem::take(&mut *part.heard.borrow_mut());
        if !heard.is_empty() {
            seen.push(Seen::Heard(heard));
        }
        let line = part
            .traced
            .as_mut()
            .map(|traced| traced.take(now))
            .unwrap_or_default();
        if !line.is_empty() {
            seen.push(Seen::Line(line));
        }
    }
}

/// Where `part` stands: its record, its next event, its faults.
fn standing(part: &GpsPart, now: Time) -> String {
    format!(
        "{:?} {:?} {:?}",
        part.engine.record(),
        part.next_event(test_moment(now)),
        part.engine.pulse_faults()
    )
}

fn saved(part: &GpsPart) -> Vec<u8> {
    part.save().expect("saved")
}

/// The awkward instants a run is saved at: the time, whether its events
/// there are taken, and what it is.
const INSTANTS: [(u64, bool, &str); 16] = [
    (0, true, "right after power-on"),
    (300, true, "the firmware's first byte begun"),
    (304, true, "mid-frame from the firmware"),
    (450, true, "mid-frame to the firmware"),
    (1000, false, "a second due, not begun"),
    (3500, true, "a self-test's answer held back"),
    (5500, true, "mid-second after the antenna is taken off"),
    (6280, true, "between a sawtooth and the second to report it"),
    (6320, true, "a setting the record reads changed mid-second"),
    (7050, true, "a sawtooth reported"),
    (7500, true, "between a pulse step and the pulse"),
    (8900, false, "a pulse stepped before now, not yet put out"),
    (9500, true, "jitter on, a leap second pending"),
    (10_450, true, "silent, hearing the firmware"),
    (12_200, false, "a write-gps given, not yet sent"),
    (12_200, true, "after a write-gps"),
];

/// Saved at each awkward instant, restored into a part just built, and
/// both driven on to `END` with the same inputs: the same bytes, pulses
/// and times seen, the same record and next event, the same snapshot.
fn restores_and_runs_on(kind: &str) {
    let mut straight = built(kind, table(kind));
    let all = run(&mut straight, kind, Time::ZERO, END, true);
    for (milliseconds, through, instant) in INSTANTS {
        let cut = at(milliseconds);
        let mut first = built(kind, table(kind));
        let before = run(&mut first, kind, Time::ZERO, cut, through).len();
        let snapshot = saved(&first);
        let mut restored = built(kind, table(kind));
        restored.restore(&snapshot).expect(instant);
        assert_eq!(saved(&restored), snapshot, "{kind}: round trip, {instant}");
        assert_eq!(
            standing(&restored, cut),
            standing(&first, cut),
            "{kind}: {instant}"
        );
        let on = run(&mut restored, kind, cut, END, true);
        assert_eq!(on, all[before..], "{kind}: what it does, {instant}");
        run(&mut first, kind, cut, END, true);
        assert_eq!(
            standing(&restored, END),
            standing(&straight, END),
            "{kind}: {instant}"
        );
        assert_eq!(saved(&restored), saved(&straight), "{kind}: {instant}");
        assert_eq!(saved(&first), saved(&straight), "{kind}: {instant}");
    }
}

#[test]
fn a_restored_oncore_runs_on_as_the_saved_one() {
    restores_and_runs_on(GPS);
}

#[test]
fn a_restored_gt_74_runs_on_as_the_saved_one() {
    restores_and_runs_on(FURUNO);
}

/// An antenna taken off mid-second leaves the second's record as it
/// was, and a restore keeps it so rather than making it again.
#[test]
fn a_record_left_by_the_antenna_is_restored_as_it_stands() {
    let mut part = built(GPS, ONCORE);
    run(&mut part, GPS, Time::ZERO, at(5500), true);
    assert_eq!(part.engine.record().antenna, Antenna::Connected);
    let mut restored = built(GPS, ONCORE);
    restored.restore(&saved(&part)).expect("restored");
    assert_eq!(restored.engine.record(), part.engine.record());
    run(&mut restored, GPS, at(5500), at(6000), true);
    assert_eq!(restored.engine.record().antenna, Antenna::Open);
}

/// A part built otherwise refuses the snapshot, naming the difference,
/// and is left as it was.
#[test]
fn another_configuration_is_refused_by_name() {
    let mut part = built(GPS, ONCORE);
    run(&mut part, GPS, Time::ZERO, at(3500), true);
    let snapshot = saved(&part);
    let with = |extra: &str| built(GPS, &format!("{ONCORE}\n{extra}"));
    let unchanged = constructed(GPS, &format!("start = \"{START}\"\n{ONCORE}"), SEED);
    let started = constructed(
        GPS,
        &format!("start = \"2026-10-22T23:59:51Z\"\n{ONCORE}"),
        SEED,
    );
    let cases = [
        (built(GPS, "engine = \"b1121\""), "engine"),
        (built(FURUNO, GT_74), "engine"),
        (with("answers = false"), "options"),
        (with("latitude = 37.5"), "place"),
        (started, "start"),
        (with("leap_seconds = 17"), "leap seconds"),
        (unchanged, "changes"),
        (
            built(GPS, &ONCORE.replace("\nvertical_noise = 5.0", "")),
            "position noise",
        ),
        (with("baud = 4800"), "baud"),
    ];
    for (mut target, named) in cases {
        let before = saved(&target);
        let refused = target.restore(&snapshot);
        assert!(
            matches!(&refused, Err(StateError::Mismatch(what)) if what.contains(named)),
            "{named}: {refused:?}"
        );
        assert_eq!(saved(&target), before, "{named}: unchanged");
    }
    let quiet = format!("start = \"{START}\"\nengine = \"b4121\"");
    let snapshot = saved(&constructed(GPS, &quiet, SEED));
    let mut reseeded = constructed(GPS, &quiet, SEED + 1);
    let refused = reseeded.restore(&snapshot);
    assert!(
        matches!(&refused, Err(StateError::Mismatch(what)) if what.contains("seed")),
        "{refused:?}"
    );
}

/// A change to a snapshot's state, and what it changes.
type Edit<'a> = (&'a dyn Fn(&mut PartState), &'a str);

/// The line's bytes out of their order, which no run puts them in, are
/// refused, the part unchanged.
#[test]
fn bytes_out_of_order_are_refused() {
    let mut part = built(GPS, ONCORE);
    run(&mut part, GPS, Time::ZERO, at(450), true);
    let snapshot = saved(&part);
    let mut target = built(GPS, ONCORE);
    let before = saved(&target);
    let disorder = |queue: &mut VecDeque<(Time, u8)>| {
        *queue = [(at(2), 1), (at(1), 2)].into_iter().collect();
    };
    let edits: [Edit<'_>; 2] = [
        (&|state| disorder(&mut state.arriving), "arriving"),
        (
            &|state| disorder(&mut state.traced.as_mut().expect("traced").received),
            "traced",
        ),
    ];
    for (edit, what) in edits {
        let mut state: PartState = snapshot::load(&snapshot).expect("its own");
        edit(&mut state);
        assert!(
            matches!(
                target.restore(&snapshot::save(&state)),
                Err(StateError::Invalid(_))
            ),
            "{what}"
        );
        assert_eq!(saved(&target), before, "{what}: unchanged");
    }
}

/// A save refuses while the firmware's bytes wait for the run to take
/// them, and saves once it has.
#[test]
fn a_save_waits_for_what_the_engine_heard() {
    let mut part = built(GPS, ONCORE);
    run(&mut part, GPS, Time::ZERO, at(450), true);
    part.heard.borrow_mut().push(b'@');
    assert!(matches!(part.save(), Err(StateError::Unsupported(_))));
    part.heard.borrow_mut().clear();
    part.save().expect("saved");
}

/// A snapshot whose engine state is of another `STATE_VERSION` is
/// refused as one of another format.
#[test]
fn an_engine_state_of_another_version_is_refused() {
    let mut part = built(GPS, ONCORE);
    run(&mut part, GPS, Time::ZERO, at(3500), true);
    let mut target = built(GPS, ONCORE);
    let before = saved(&target);
    let refused = target.restore(&another_engine_version(&saved(&part)));
    assert!(
        matches!(
            &refused,
            Err(StateError::Peripheral { name, error })
                if name == ENGINE_STATE
                    && matches!(**error, StateError::Version { found, expected }
                        if found == STATE_VERSION + 1 && expected == STATE_VERSION)
        ),
        "{refused:?}"
    );
    assert_eq!(saved(&target), before);
}

/// Every truncation is refused and every altered byte taken without a
/// panic, a refusal leaving the part as it was and one taken running on
/// to `END` (`snapshot::check_refusals`).
fn refuses_damage(kind: &str) {
    const CUT: u64 = 12_500;
    let mut part = built(kind, table(kind));
    run(&mut part, kind, Time::ZERO, at(CUT), true);
    let mut fresh = built(kind, table(kind));
    snapshot::check_refusals(&mut *fresh, &saved(&part), &|taken| {
        let taken = (taken as &mut dyn Any)
            .downcast_mut::<GpsPart>()
            .expect("the engine");
        run(taken, kind, at(CUT), END, true);
    });
}

#[test]
fn a_damaged_oncore_snapshot_is_refused_or_taken_whole() {
    refuses_damage(GPS);
}

#[test]
fn a_damaged_gt_74_snapshot_is_refused_or_taken_whole() {
    refuses_damage(FURUNO);
}

/// The part's snapshot keeps its shape, each engine's, at power-up
/// with neither changes nor a traced line (`snapshot::check_shape`).
#[test]
fn the_snapshot_keeps_its_shape() {
    for kind in [GPS, FURUNO] {
        let mut part = constructed(kind, &format!("start = \"{START}\""), SEED);
        part.traced = None;
        snapshot::check_shape(kind, &saved(&part));
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Bytes cut short, changed or spliced never panic a restore, nor
    /// the run on from one taken; one refused leaves the part as it
    /// was, and one cut short is always refused.
    #[test]
    fn a_corrupted_snapshot_never_panics(
        furuno in any::<bool>(),
        cut in any::<proptest::sample::Index>(),
        flip in any::<proptest::sample::Index>(),
        mask in 1u8..,
        splice in proptest::collection::vec(any::<u8>(), 0..24),
    ) {
        let kind = if furuno { FURUNO } else { GPS };
        let mut source = built(kind, table(kind));
        run(&mut source, kind, Time::ZERO, at(9500), true);
        let snapshot = saved(&source);
        let target = || {
            let mut target = built(kind, table(kind));
            run(&mut target, kind, Time::ZERO, at(2000), true);
            target
        };
        let mut short_target = target();
        let before = saved(&short_target);
        let short = &snapshot[..cut.index(snapshot.len())];
        prop_assert!(short_target.restore(short).is_err());
        prop_assert_eq!(saved(&short_target), before.clone());

        let mut flipped = snapshot.clone();
        flipped[flip.index(snapshot.len())] ^= mask;
        let mut spliced = snapshot[..cut.index(snapshot.len())].to_vec();
        spliced.extend(&splice);
        spliced.extend(&snapshot[flip.index(snapshot.len())..]);
        for corrupted in [flipped, spliced] {
            let mut target = target();
            if target.restore(&corrupted).is_err() {
                prop_assert_eq!(saved(&target), before.clone());
            } else {
                run(&mut target, kind, at(9500), END, true);
            }
        }
    }
}
