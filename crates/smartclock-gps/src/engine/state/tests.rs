//! An Oncore's saved state: the encoding of a populated one against
//! the one kept for its version, what restoring refuses, and that no
//! encoding, however broken, makes a restored engine panic.

use std::env;
use std::fmt::Write as _;
use std::format;
use std::fs;
use std::path::Path;
use std::string::String;
use std::vec::Vec;

use proptest::prelude::ProptestConfig;
use proptest::prelude::Strategy;
use proptest::prelude::any;
use proptest::prop_assert_eq;
use proptest::proptest;

use crate::engine::Deferred;
use crate::engine::EIGHT_CHANNELS;
use crate::engine::Engine;
use crate::engine::KeptStatus;
use crate::engine::Options;
use crate::engine::Output;
use crate::engine::Rate;
use crate::engine::ReceiverControl;
use crate::engine::STATUS_MOST;
use crate::engine::framer::Framer;
use crate::engine::identity::Identity;
use crate::engine::identity::Model;
use crate::engine::identity::UT_PLUS_2_2;
use crate::engine::identity::VP_EIGHT;
use crate::engine::identity::VP_SIX;
use crate::engine::saved::SavedConfiguration;
use crate::engine::state::Current;
use crate::engine::state::EngineState;
use crate::engine::state::Mismatch;
use crate::engine::state::Part;
use crate::engine::state::STATE_VERSION;
use crate::engine::state::StateError;
use crate::record::GpsTime;
use crate::record::Record;
use crate::source::fake_receiver;
use crate::time::DateTime;
use crate::time::GpsSeconds;
use crate::units::HundredNanoseconds;
use crate::units::MilliArcSeconds;
use crate::units::Milliseconds;
use crate::units::Nanoseconds;
use crate::units::Seconds;
use motorola_oncore::framing::MessageId;
use motorola_oncore::framing::encode;
use motorola_oncore::message::AG_MASK_ANGLE;
use motorola_oncore::message::BB_VISIBLE_SATELLITES;
use motorola_oncore::message::CA_SELF_TEST;
use motorola_oncore::message::CG_FIX_MODE;
use motorola_oncore::message::CJ_RECEIVER_ID;
use motorola_oncore::message::EA_POSITION_STATUS;
use motorola_oncore::message::FA_SELF_TEST;
use motorola_oncore::message::MAX_COMMAND;

/// Room for any state's encoding.
const ENCODED_MOST: usize = 4096;
/// The environment variable that has a golden written where none is
/// kept for the version, and the value that does it.
const WRITE_VARIABLE: &str = "ENGINE_VECTORS";
const WRITE: &str = "write";
/// The bytes on each line of a golden.
const GOLDEN_LINE: usize = 32;

const OFFSET: Seconds<i8> = Seconds(18);
const MILLISECONDS_PER_SECOND: u64 = 1000;

/// 2026-10-22 12:00:00 UTC, which the records count from.
pub(crate) fn start() -> GpsSeconds {
    let utc = DateTime::new(2026, 10, 22, 12, 0, 0).expect("a date");
    GpsSeconds::from_utc(utc.to_unix(), OFFSET).expect("a GPS time")
}
/// Takes the frames and drops them.
struct Dropped;

impl Output for Dropped {
    fn send(&mut self, _frame: &[u8]) {}
}

/// The fake receiver's record `second` seconds after [`start`].
pub(crate) fn record(second: u64) -> Record {
    let time = start() + Seconds(second.cast_signed());
    let mut record = fake_receiver::sky(fake_receiver::PLACE, OFFSET, time.week().expect("a week"));
    record.time = Some(GpsTime {
        seconds: time,
        subsecond: Nanoseconds(0),
    });
    record
}

fn command(id: MessageId, data: &[u8]) -> Vec<u8> {
    let mut frame = [0; MAX_COMMAND];
    let length = encode(id, data, &mut frame).expect("a command fits");
    frame[..length].to_vec()
}

/// `N` bytes counting up from `from`.
fn counting<const N: usize>(from: u8) -> [u8; N] {
    let mut bytes = [0; N];
    for (byte, value) in bytes.iter_mut().zip((from..=u8::MAX).cycle()) {
        *byte = value;
    }
    bytes
}

/// A six-channel VP saved to fix, which turns into an eight-channel
/// one, and the options it is made with.
const OPTIONS: Options = Options {
    eight_on_ea: Some(&VP_EIGHT),
    deaf: false,
    saved: Some(
        SavedConfiguration::starting(Model::VpSix)
            .with_fixing(true)
            .with_position_status_rate(Seconds(2)),
    ),
    receiver: ReceiverControl::Commanded,
};

/// An engine with every part of its state filled: turned eight-channel,
/// a command part received, answers waiting, each message it keeps
/// kept, and settings set.
fn populated() -> Engine {
    let mut engine = Engine::new(&VP_SIX, OPTIONS).expect("an engine that powers up");
    engine.identity = &VP_EIGHT;
    engine.channels = EIGHT_CHANNELS;
    for byte in command(EA_POSITION_STATUS, &[1]).iter().take(5) {
        engine.framer.push(*byte);
    }
    engine
        .state
        .store
        .set_or_query(AG_MASK_ANGLE, &[15], Model::VpEight);
    engine.state.assignments = counting(1);
    engine.state.rates[1].extension = Rate(3);
    engine.state.traim.alarm_limit = HundredNanoseconds(7);
    engine.state.initial.latitude = MilliArcSeconds(134_372_100);
    engine.state.initial.longitude = MilliArcSeconds(-439_192_200);
    engine.state.corrections = Rate(5);
    engine.state.xdop_updates = true;
    engine.count = 1234;
    engine.clock = start();
    engine.counting = start() + Seconds(1);
    engine.heard = Some(start());
    engine.offset = Some(18);
    engine.visibility = Some(counting(10));
    engine.alert = Some(counting(20));
    engine.xdops = Some(counting(30));
    engine.almanac = Some(counting(40));
    engine.last_status = Some(KeptStatus {
        bytes: counting(50),
        length: STATUS_MOST,
    });
    engine.deferred[0] = Some(Deferred {
        due: Milliseconds(7000),
        id: CA_SELF_TEST,
        result: 0x1234,
    });
    engine.deferred[1] = Some(Deferred {
        due: Milliseconds(8000),
        id: FA_SELF_TEST,
        result: 0x5678,
    });
    engine
}

pub(crate) fn encoded(state: &impl serde::Serialize) -> Vec<u8> {
    let mut buffer = [0; ENCODED_MOST];
    postcard::to_slice(state, &mut buffer)
        .expect("a state fits")
        .to_vec()
}

/// A golden's text: its version, then its bytes in hexadecimal.
fn golden_text(engine: &str, bytes: &[u8]) -> String {
    let mut text = format!("# {engine} engine state, version {STATE_VERSION}\n");
    for line in bytes.chunks(GOLDEN_LINE) {
        for byte in line {
            write!(text, "{byte:02x}").expect("a string takes it");
        }
        text.push('\n');
    }
    text
}

/// Checks `bytes` against the golden of `engine` kept for this version,
/// writing it if none is kept and the environment asks.  One kept is
/// never written over: a state of another shape is another version.
pub(crate) fn check_golden(engine: &str, bytes: &[u8]) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/vectors/state")
        .join(format!("{engine}-{STATE_VERSION}.txt"));
    let text = golden_text(engine, bytes);
    match fs::read_to_string(&path) {
        Ok(kept) => assert!(
            kept == text,
            "the {engine} engine's state encodes otherwise than {} keeps for version \
             {STATE_VERSION}: bump STATE_VERSION and write a golden for the new one \
             ({WRITE_VARIABLE}={WRITE})",
            path.display()
        ),
        Err(_) if env::var(WRITE_VARIABLE).is_ok_and(|value| value == WRITE) => {
            fs::write(&path, text).expect("the golden written");
        }
        Err(error) => panic!(
            "no golden at {} ({error}): write it with {WRITE_VARIABLE}={WRITE}",
            path.display()
        ),
    }
}

#[test]
fn a_populated_state_encodes_as_its_version_keeps() {
    let state = populated().state();
    assert_eq!(state.current, Current::EightOnEa);
    check_golden("oncore", &encoded(&state));
}

#[test]
fn a_state_decoded_restores_the_engine_it_was_taken_of() {
    let state = populated().state();
    let bytes = encoded(&state);
    let decoded: EngineState = postcard::from_bytes(&bytes).expect("a state decodes");
    assert_eq!(decoded, state);
    let restored = Engine::restore(&VP_SIX, OPTIONS, &decoded).expect("a state restores");
    assert!(core::ptr::eq(restored.identity(), &VP_EIGHT));
    assert_eq!(restored.state(), state);
}

#[test]
fn a_state_of_another_version_is_refused() {
    let mut state = populated().state();
    state.version = STATE_VERSION + 1;
    assert_eq!(
        Engine::restore(&VP_SIX, OPTIONS, &state).map(|_| ()),
        Err(StateError::Version {
            found: STATE_VERSION + 1
        })
    );
}

#[test]
fn a_state_of_another_engine_is_refused() {
    let state = populated().state();
    let refused = |identity: &'static Identity, options: Options| {
        Engine::restore(identity, options, &state).map(|_| ())
    };
    assert_eq!(
        refused(&VP_EIGHT, OPTIONS),
        Err(StateError::Engine(Mismatch::Identity))
    );
    // Its lines alone differ: the fingerprint is more than the model.
    static SIX_ELSEWHERE: Identity = {
        let mut lines = *VP_SIX.lines();
        lines[7] = "SERIAL #   ELSEWHERE      ";
        match Identity::new(Model::VpSix, false, lines) {
            Some(identity) => identity,
            None => panic!("the lines fill the receiver ID"),
        }
    };
    assert_eq!(
        refused(&SIX_ELSEWHERE, OPTIONS),
        Err(StateError::Engine(Mismatch::Identity))
    );
    assert_eq!(
        refused(
            &VP_SIX,
            Options {
                eight_on_ea: Some(&UT_PLUS_2_2),
                ..OPTIONS
            }
        ),
        Err(StateError::Engine(Mismatch::EightOnEa))
    );
    assert_eq!(
        refused(
            &VP_SIX,
            Options {
                eight_on_ea: None,
                ..OPTIONS
            }
        ),
        Err(StateError::Engine(Mismatch::EightOnEa))
    );
    for options in [
        Options {
            deaf: true,
            ..OPTIONS
        },
        Options {
            saved: None,
            ..OPTIONS
        },
        Options {
            receiver: ReceiverControl::Uncommanded,
            ..OPTIONS
        },
    ] {
        assert_eq!(
            refused(&VP_SIX, options),
            Err(StateError::Engine(Mismatch::Options))
        );
    }
}

/// Each part of a state no engine can be in is refused by name.
#[test]
fn a_state_no_engine_can_be_in_is_refused() {
    let state = populated().state();
    let refused = |change: &dyn Fn(&mut EngineState)| {
        let mut state = state.clone();
        change(&mut state);
        match Engine::restore(&VP_SIX, OPTIONS, &state) {
            Err(StateError::Invalid(part)) => part,
            other => panic!("not refused as invalid: {other:?}"),
        }
    };
    assert_eq!(
        refused(&|state| state.channels = 6),
        Part::Channels,
        "turned, it has eight"
    );
    assert_eq!(
        refused(&|state| state.current = Current::Made),
        Part::Channels
    );
    assert_eq!(
        refused(&|state| state.framer = Framer::overfull()),
        Part::Framer
    );
    assert_eq!(
        refused(&|state| {
            if let Some(kept) = &mut state.last_status {
                kept.length = STATUS_MOST - 1;
            }
        }),
        Part::KeptStatus
    );
    assert_eq!(
        refused(&|state| state.deferred.swap(0, 2)),
        Part::Deferred,
        "a gap before an answer"
    );
    assert_eq!(
        refused(&|state| {
            if let Some(answer) = &mut state.deferred[0] {
                answer.id = CJ_RECEIVER_ID;
            }
        }),
        Part::Deferred,
        "not a self-test"
    );
    assert_eq!(
        refused(&|state| state.state.store = state.state.store.with_told(u32::MAX)),
        Part::Settings
    );
    assert_eq!(
        refused(&|state| state.state.store = state.state.store.filled_with(0xfe)),
        Part::Settings
    );
    assert_eq!(
        refused(&|state| state.state.traim.alarm_limit = HundredNanoseconds(2)),
        Part::TimeRaim
    );
    assert_eq!(
        refused(&|state| state.state.initial.latitude = MilliArcSeconds(i32::MAX)),
        Part::Position
    );

    // Eight-channel since made, it cannot have turned.
    let options = Options {
        eight_on_ea: Some(&UT_PLUS_2_2),
        saved: None,
        ..OPTIONS
    };
    let mut state = Engine::new(&VP_EIGHT, options)
        .expect("an engine that powers up")
        .state();
    state.current = Current::EightOnEa;
    assert_eq!(
        Engine::restore(&VP_EIGHT, options, &state).map(|_| ()),
        Err(StateError::Invalid(Part::CurrentIdentity))
    );
}

/// Runs a restored engine through seconds, commands and the answers
/// that wait, which must not panic whatever it was restored from.
fn exercise(engine: &mut Engine) {
    let commands = [
        command(EA_POSITION_STATUS, &[1]),
        command(CA_SELF_TEST, &[]),
        command(FA_SELF_TEST, &[]),
        command(BB_VISIBLE_SATELLITES, &[0]),
        command(CG_FIX_MODE, &[1]),
        command(CJ_RECEIVER_ID, &[]),
    ];
    for second in 1..=8 {
        // Every other second with no time, so that its own clocks run.
        let record = if second % 2 == 0 {
            record(second)
        } else {
            Record::EMPTY
        };
        let now = Milliseconds(second * MILLISECONDS_PER_SECOND);
        engine.second(&record, now, &mut Dropped);
        for command in &commands {
            engine.receive(command, &record, now, &mut Dropped);
        }
        let _ = engine.settings();
        let _ = engine.pulsing(&record);
        let _ = engine.deadline();
        engine.poll(now, &mut Dropped);
    }
}

/// The cases each property is tried on.
pub(crate) const CASES: u32 = 1024;

/// How much likelier a byte changed is than each other damage: most of
/// those leave nothing to decode.
const CHANGES: u32 = 8;

/// What may be done to an encoding: a byte changed, bytes cut off the
/// end, or bytes put in.
#[derive(Debug, Clone)]
pub(crate) enum Damage {
    Change { at: usize, to: u8 },
    Cut { to: usize },
    Splice { at: usize, bytes: Vec<u8> },
}

pub(crate) fn damage() -> impl Strategy<Value = Vec<Damage>> {
    let one = proptest::prop_oneof![
        CHANGES => (any::<usize>(), any::<u8>()).prop_map(|(at, to)| Damage::Change { at, to }),
        1 => any::<usize>().prop_map(|to| Damage::Cut { to }),
        1 => (any::<usize>(), proptest::collection::vec(any::<u8>(), 1..8))
            .prop_map(|(at, bytes)| Damage::Splice { at, bytes }),
    ];
    proptest::collection::vec(one, 1..4)
}

/// `bytes` with `damage` done to it, each place taken modulo its
/// length.
pub(crate) fn damaged(bytes: &[u8], damage: &[Damage]) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    for damage in damage {
        let room = bytes.len().max(1);
        match damage {
            Damage::Change { at, to } => {
                if let Some(byte) = bytes.get_mut(at % room) {
                    *byte = *to;
                }
            }
            Damage::Cut { to } => bytes.truncate(to % room),
            Damage::Splice { at, bytes: put } => {
                let at = (at % room).min(bytes.len());
                bytes.splice(at..at, put.iter().copied());
            }
        }
    }
    bytes
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(CASES))]

    /// A broken encoding decodes to nothing, is refused, or restores an
    /// engine that runs: it never panics.  One that restores encodes
    /// again as it decoded.
    #[test]
    fn a_broken_state_never_panics(damage in damage()) {
        let bytes = damaged(&encoded(&populated().state()), &damage);
        if let Ok(state) = postcard::from_bytes::<EngineState>(&bytes)
            && let Ok(mut engine) = Engine::restore(&VP_SIX, OPTIONS, &state)
        {
            prop_assert_eq!(engine.state(), state);
            exercise(&mut engine);
        }
    }

    /// A state whose every count, time and kept message is any value
    /// restores an engine that runs: no value the types allow there
    /// makes it panic.
    #[test]
    fn any_counts_and_times_never_panic(
        count in any::<u32>(),
        times in any::<[i64; 3]>(),
        offset in any::<Option<u8>>(),
        kept in any::<[u8; 32]>(),
        rates in any::<[u8; 7]>(),
        due in any::<[u64; 2]>(),
    ) {
        let mut engine = populated();
        engine.count = count;
        engine.clock = GpsSeconds::from_epoch(Seconds(times[0]));
        engine.counting = GpsSeconds::from_epoch(Seconds(times[1]));
        engine.heard = Some(GpsSeconds::from_epoch(Seconds(times[2])));
        engine.offset = offset;
        for (index, byte) in kept.iter().enumerate() {
            for message in [&mut engine.visibility, &mut engine.alert].into_iter().flatten() {
                message[index] = *byte;
            }
            if let Some(xdops) = &mut engine.xdops {
                xdops[index] = *byte;
            }
            if let Some(status) = &mut engine.last_status {
                status.bytes[index] = *byte;
            }
        }
        for (family, rates) in engine.state.rates.iter_mut().zip(rates.chunks(3)) {
            family.status = Rate(rates[0]);
            family.extension = Rate(rates[1]);
            family.traim = Rate(rates[2]);
        }
        engine.state.corrections = Rate(rates[6]);
        for (answer, due) in engine.deferred.iter_mut().flatten().zip(due) {
            answer.due = Milliseconds(due);
        }
        let state = engine.state();
        let decoded: EngineState = postcard::from_bytes(&encoded(&state)).expect("a state decodes");
        let mut restored = Engine::restore(&VP_SIX, OPTIONS, &decoded).expect("a state restores");
        exercise(&mut restored);
    }
}
