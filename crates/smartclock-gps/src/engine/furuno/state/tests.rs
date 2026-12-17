//! A GT-74's saved state, as an Oncore's is tested
//! ([`engine::state`](crate::engine::state)).

use proptest::prelude::ProptestConfig;
use proptest::prelude::any;
use proptest::prop_assert_eq;
use proptest::proptest;

use crate::engine::Output;
use crate::engine::ReceiverControl;
use crate::engine::furuno::Engine;
use crate::engine::furuno::GT_74;
use crate::engine::furuno::GT_74_PULSE_EARLY;
use crate::engine::furuno::GT_74_WITHOUT_TIME_RAIM;
use crate::engine::furuno::LIMIT_MOST;
use crate::engine::furuno::Periodic;
use crate::engine::furuno::Zone;
use crate::engine::furuno::state::EngineState;
use crate::engine::settings::PulseMode;
use crate::engine::state::Mismatch;
use crate::engine::state::Part;
use crate::engine::state::STATE_VERSION;
use crate::engine::state::StateError;
use crate::engine::state::tests::CASES;
use crate::engine::state::tests::check_golden;
use crate::engine::state::tests::damage;
use crate::engine::state::tests::damaged;
use crate::engine::state::tests::encoded;
use crate::engine::state::tests::record;
use crate::engine::state::tests::start;
use crate::nmea::DeframerState;
use crate::record::Record;
use crate::time::GpsSeconds;
use crate::time::LeapChange;
use crate::time::LeapEvent;
use crate::units::Centimeters;
use crate::units::Degrees;
use crate::units::MilliArcSeconds;
use crate::units::Nanoseconds;
use crate::units::PrnSet;
use crate::units::Seconds;

/// Takes the sentences and drops them.
struct Dropped;

impl Output for Dropped {
    fn send(&mut self, _frame: &[u8]) {}
}

/// An engine with every part of its state filled: a sentence part
/// read, intervals and parameters set, a leap second announced and a
/// fix made.
fn populated() -> Engine {
    let mut engine = Engine::new(&GT_74).with_receiver(ReceiverControl::Commanded);
    for byte in b"$PFEC,GPint,GG" {
        assert!(engine.deframer.push(*byte).is_none());
    }
    let state = &mut engine.state;
    state.count = 4321;
    state.clock = start();
    state.heard = Some(start());
    state.intervals[Periodic::Rrm.index()] = 2;
    state.intervals[Periodic::Gsa.index()] = 5;
    state.parameters.height = Centimeters(12_340);
    state.parameters.mask_angle = Degrees(15);
    state.parameters.correction = Nanoseconds(-1234);
    state.parameters.ignored = PrnSet::from_bits(0x8000_0001);
    state.parameters.observation = 3;
    state.parameters.averaging = 24;
    state.traim.on = true;
    state.traim.limit = 35;
    state.traim.pulse = PulseMode::Confirmed;
    state.zone = Zone { minutes: -330 };
    state.latitude = MilliArcSeconds(134_372_100);
    state.longitude = MilliArcSeconds(-439_192_200);
    state.leap = Some(LeapEvent {
        at: start() + Seconds(86_400),
        change: LeapChange::Insert,
    });
    state.fixed = true;
    state.last_fix = Some(start());
    engine
}

#[test]
fn a_populated_state_encodes_as_its_version_keeps() {
    check_golden("furuno", &encoded(&populated().state()));
}

#[test]
fn a_state_decoded_restores_the_engine_it_was_taken_of() {
    let state = populated().state();
    let decoded: EngineState = postcard::from_bytes(&encoded(&state)).expect("a state decodes");
    assert_eq!(decoded, state);
    let restored = Engine::restore(&GT_74, &decoded).expect("a state restores");
    assert_eq!(restored.state(), state);
}

#[test]
fn a_state_of_another_version_or_engine_is_refused() {
    let mut state = populated().state();
    for identity in [&GT_74_WITHOUT_TIME_RAIM, &GT_74_PULSE_EARLY] {
        assert_eq!(
            Engine::restore(identity, &state).map(|_| ()),
            Err(StateError::Engine(Mismatch::Identity))
        );
    }
    state.version = STATE_VERSION + 1;
    assert_eq!(
        Engine::restore(&GT_74, &state).map(|_| ()),
        Err(StateError::Version {
            found: STATE_VERSION + 1
        })
    );
}

/// Each part of a state no engine can be in is refused by name.
#[test]
fn a_state_no_engine_can_be_in_is_refused() {
    let state = populated().state();
    let refused = |change: &dyn Fn(&mut EngineState)| {
        let mut state = state.clone();
        change(&mut state);
        match Engine::restore(&GT_74, &state) {
            Err(StateError::Invalid(part)) => part,
            other => panic!("not refused as invalid: {other:?}"),
        }
    };
    assert_eq!(
        refused(&|state| state.deframer = DeframerState::overfull()),
        Part::Framer
    );
    assert_eq!(
        refused(&|state| state.intervals[0] = u8::MAX),
        Part::Intervals
    );
    assert_eq!(
        refused(&|state| state.parameters.mask_angle = Degrees(4)),
        Part::Settings
    );
    assert_eq!(
        refused(&|state| state.parameters.height = Centimeters(5)),
        Part::Settings,
        "not a whole tenth of a meter"
    );
    assert_eq!(
        refused(&|state| state.parameters.correction = Nanoseconds(i32::MIN)),
        Part::Settings
    );
    assert_eq!(
        refused(&|state| state.parameters.observation = 0),
        Part::Settings
    );
    assert_eq!(
        refused(&|state| state.traim.limit = LIMIT_MOST + 1),
        Part::TimeRaim
    );
    assert_eq!(
        refused(&|state| state.zone = Zone { minutes: 14 * 60 }),
        Part::Zone
    );
    assert_eq!(
        refused(&|state| state.longitude = MilliArcSeconds(i32::MIN)),
        Part::Position
    );

    // Without Time RAIM it never sends `rrm`.
    let mut state = Engine::new(&GT_74_WITHOUT_TIME_RAIM).state();
    state.intervals[Periodic::Rrm.index()] = 1;
    assert_eq!(
        Engine::restore(&GT_74_WITHOUT_TIME_RAIM, &state).map(|_| ()),
        Err(StateError::Invalid(Part::Intervals))
    );
}

/// Runs a restored engine through seconds and sentences, which must not
/// panic whatever it was restored from.
fn exercise(engine: &mut Engine) {
    let sentences: &[u8] = b"$PFEC,GPint,GGA01,GSA01,GSV01,RMC01,anc01,acc01,tst01,tps01,rrm01\r\n\
        $PFEC,GPsrq\r\n$PFEC,GPrrq\r\n$PFEC,GPset,Z2\r\n";
    for second in 1..=8 {
        // Every other second with no time, so that its own clock runs.
        let record = if second % 2 == 0 {
            record(second)
        } else {
            Record::EMPTY
        };
        engine.second(&record, &mut Dropped);
        engine.receive(sentences, &record, &mut Dropped);
        let _ = engine.settings();
        let _ = engine.pulsing(&record);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(CASES))]

    /// A broken encoding decodes to nothing, is refused, or restores an
    /// engine that runs: it never panics.
    #[test]
    fn a_broken_state_never_panics(damage in damage()) {
        let bytes = damaged(&encoded(&populated().state()), &damage);
        if let Ok(state) = postcard::from_bytes::<EngineState>(&bytes)
            && let Ok(mut engine) = Engine::restore(&GT_74, &state)
        {
            prop_assert_eq!(engine.state(), state);
            exercise(&mut engine);
        }
    }

    /// A state whose every count and time is any value restores an
    /// engine that runs.
    #[test]
    fn any_counts_and_times_never_panic(
        count in any::<u32>(),
        times in any::<[i64; 4]>(),
    ) {
        let mut engine = populated();
        let state = &mut engine.state;
        state.count = count;
        state.clock = GpsSeconds::from_epoch(Seconds(times[0]));
        state.heard = Some(GpsSeconds::from_epoch(Seconds(times[1])));
        state.last_fix = Some(GpsSeconds::from_epoch(Seconds(times[2])));
        state.leap = Some(LeapEvent {
            at: GpsSeconds::from_epoch(Seconds(times[3])),
            change: LeapChange::Remove,
        });
        let decoded: EngineState =
            postcard::from_bytes(&encoded(&engine.state())).expect("a state decodes");
        let mut restored = Engine::restore(&GT_74, &decoded).expect("a state restores");
        exercise(&mut restored);
    }
}
