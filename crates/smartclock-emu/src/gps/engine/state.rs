//! The synthetic engine's snapshot: the shared engine's own state
//! (`smartclock_gps::engine::state`, under its `STATE_VERSION`), and
//! what the synthetic engine holds round it, its seconds, pulses,
//! antenna, faults and silence.  Its configuration, the engine, its
//! options, the sky's place, start, leap seconds and changes, the
//! position noise and the seed, is compared on restore, not taken: a
//! difference is refused by name.  The current second's record is not
//! saved but made again from what it was made under (`Recorded`), which
//! the save checks gives it back.

use mc683xx_cpu32::state::StateError;
use serde::Deserialize;
use serde::Serialize;
use smartclock_gps::engine::Engine as OncoreEngine;
use smartclock_gps::engine::furuno::Engine as FurunoEngine;
use smartclock_gps::engine::furuno::state::EngineState as FurunoState;
use smartclock_gps::engine::saved::SavedConfiguration;
use smartclock_gps::engine::settings::Location;
use smartclock_gps::engine::settings::Settings;
use smartclock_gps::engine::state::EngineState as OncoreState;
use smartclock_gps::engine::state::STATE_VERSION;
use smartclock_gps::engine::state::StateError as EngineStateError;
use smartclock_gps::record::Record;
use smartclock_gps::units::Centimeters;
use smartclock_gps::units::Degrees;
use smartclock_gps::units::MilliArcSeconds;
use smartclock_gps::units::Nanoseconds;
use smartclock_gps::units::PrnSet;
use smartclock_gps::units::Seconds;

use super::Family;
use super::Held;
use super::Recorded;
use super::Synthetic;
use crate::board::snapshot::RUN_SECONDS;
use crate::board::snapshot::at_most;
use crate::board::snapshot::most_periods;
use crate::fault::MAX_PULSE_JITTER;
use crate::fault::MAX_PULSE_STEP;
use crate::gps::Port;
use crate::gps::position_noise::PositionNoise;
use crate::gps::pulse_faults::Faulted;
use crate::gps::pulse_faults::PulseFaults;
use crate::gps::sky::Sky;

/// The last second, counted from power-up, an engine's next second or
/// next pulse is in a run: past its last whole second by one, and by
/// one more for a GT-74's, whose seconds begin before their pulse.
const LAST_SECOND: u64 = RUN_SECONDS + 2;

/// The most a held position's height is from 0, centimeters: far past
/// any engine's, and far enough inside an `i32` that the record's sum
/// of it and the geoid's separation stays inside.
const HEIGHT_MOST: i32 = i32::MAX / 2;

/// What the engine was set up with, which a restore compares with its
/// own rather than takes.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Configuration {
    /// The engine's name (`gps::ENGINES`).
    engine: String,
    /// Its options (`Options`): whether it takes no commands, and what
    /// it powers up configured to.
    deaf: bool,
    saved: Option<SavedConfiguration>,
    /// Where its antenna is: the latitude, the longitude, and the
    /// heights above the ellipsoid and mean sea level.
    place: (MilliArcSeconds, MilliArcSeconds, Centimeters, Centimeters),
    /// UTC at power-up, seconds from the Unix epoch.
    start: i64,
    /// GPS time less UTC at power-up.
    leap_seconds: Seconds<i8>,
    /// How far into each second the sky's epoch lies.
    after_second: Nanoseconds<u32>,
    /// The sky's changes as they are placed (`Sky::changes`).
    changes: String,
    /// The noise on its position, if any.
    position_noise: Option<PositionNoise>,
    /// The run's seed its 1 PPS's jitter is drawn from.
    seed: u64,
}

impl Configuration {
    /// `engine`'s.
    fn of<P>(engine: &Synthetic<P>) -> Self {
        let config = &engine.config;
        let place = config.position;
        Self {
            engine: config.engine.name.to_owned(),
            deaf: config.options.deaf,
            saved: config.options.saved,
            place: (
                place.latitude,
                place.longitude,
                place.ellipsoid,
                place.mean_sea_level,
            ),
            start: config.start.as_second(),
            leap_seconds: config.leap_seconds,
            after_second: engine.sky.after_second(),
            changes: engine.sky.changes(),
            position_noise: engine.sky.position_noise(),
            seed: engine.faults.seed(),
        }
    }

    /// The first part of it `saved` differs in, by name, with this one's
    /// and `saved`'s.
    fn difference(&self, saved: &Self) -> Option<(&'static str, String, String)> {
        let part = |name, built: &dyn std::fmt::Debug, saved: &dyn std::fmt::Debug| {
            (name, format!("{built:?}"), format!("{saved:?}"))
        };
        [
            part("engine", &self.engine, &saved.engine),
            part(
                "options",
                &(self.deaf, self.saved),
                &(saved.deaf, saved.saved),
            ),
            part("place", &self.place, &saved.place),
            part("start", &self.start, &saved.start),
            part("leap seconds", &self.leap_seconds, &saved.leap_seconds),
            part(
                "epoch in the second",
                &self.after_second,
                &saved.after_second,
            ),
            part("changes", &self.changes, &saved.changes),
            part(
                "position noise",
                &self.position_noise,
                &saved.position_noise,
            ),
            part("seed", &self.seed, &saved.seed),
        ]
        .into_iter()
        .find(|(_, built, saved)| built != saved)
    }
}

/// The shared engine's own state, of its family, boxed for its size.
#[derive(Debug, Serialize, Deserialize)]
enum HeldState {
    Oncore(Box<OncoreState>),
    Furuno(Box<FurunoState>),
}

/// What the current second's record was made under (`Recorded`): the
/// antenna, the next pulse's error a fault has reported, and of the engine's settings those the sky's record reads
/// (`fake_receiver::act`, `Settings::leave_out`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct RecordedState {
    antenna: bool,
    sawtooth: Nanoseconds<i8>,
    mask_angle: Degrees<u8>,
    position_hold: bool,
    held_position: Location,
    ignore_list: PrnSet,
}

impl RecordedState {
    fn of(recorded: &Recorded) -> Self {
        let settings = &recorded.settings;
        Self {
            antenna: recorded.antenna,
            sawtooth: recorded.sawtooth,
            mask_angle: settings.mask_angle,
            position_hold: settings.position_hold,
            held_position: settings.held_position,
            ignore_list: settings.ignore_list,
        }
    }

    /// `settings` with its own in their place.
    fn over(self, mut settings: Settings) -> Settings {
        settings.mask_angle = self.mask_angle;
        settings.position_hold = self.position_hold;
        settings.held_position = self.held_position;
        settings.ignore_list = self.ignore_list;
        settings
    }

    /// Whether an engine can hold its settings: its held heights within
    /// `HEIGHT_MOST`.
    fn possible(&self) -> bool {
        self.held_position.height.height.0.unsigned_abs() <= HEIGHT_MOST.unsigned_abs()
    }
}

/// The synthetic engine's snapshot.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct State {
    /// What it was set up with, compared on restore.
    configuration: Configuration,
    /// The shared engine's.
    engine: HeldState,
    /// Whether its antenna is connected.
    antenna: bool,
    /// What its current second's record was made under.
    recorded: RecordedState,
    /// `Synthetic`'s fields of the same names.
    next_second: u64,
    next_pulse: u64,
    faults: PulseFaults,
    silent: bool,
}

/// The record of second `n` that `sky` and `engine` give under
/// `recorded`.
fn record_under(sky: &Sky, engine: &Held, n: u64, recorded: RecordedState) -> (Record, Recorded) {
    let recorded = Recorded {
        settings: recorded.over(engine.settings()),
        antenna: recorded.antenna,
        sawtooth: recorded.sawtooth,
    };
    let mut sky = sky.clone();
    sky.set_antenna(recorded.antenna);
    (recorded.record(&sky, n), recorded)
}

/// What a refusal of the shared engine's state's format names: its
/// version is smartclock-gps's `STATE_VERSION`, not the part's.
pub(crate) const ENGINE_STATE: &str = "smartclock-gps's engine state";

/// The shared engine's refusal of a state, as the board's: one of
/// another format named as the shared engine's, so that it is not read
/// as the part's own.
fn refused(error: EngineStateError) -> StateError {
    match error {
        EngineStateError::Version { found } => StateError::Version {
            found,
            expected: STATE_VERSION,
        }
        .of_peripheral(ENGINE_STATE),
        EngineStateError::Engine(_) => StateError::mismatch(error.to_string()),
        _ => StateError::invalid(error.to_string()),
    }
}

impl<P: Port> Synthetic<P> {
    /// Its snapshot: refused for a record its snapshot would not make
    /// again.
    pub(crate) fn state(&self) -> Result<State, StateError> {
        let recorded = RecordedState::of(&self.recorded);
        let (again, _) = record_under(&self.sky, &self.engine, self.next_second - 1, recorded);
        if again != self.record || !recorded.possible() {
            return Err(StateError::unsupported(
                "the GPS engine's record, made under settings its snapshot does not keep,",
            ));
        }
        Ok(State {
            configuration: Configuration::of(self),
            engine: match &self.engine {
                Held::Oncore(engine) => HeldState::Oncore(Box::new(engine.state())),
                Held::Furuno(engine) => HeldState::Furuno(Box::new(engine.state())),
            },
            antenna: self.sky.antenna(),
            recorded,
            next_second: self.next_second,
            next_pulse: self.next_pulse,
            faults: self.faults.faults(),
            silent: self.silent,
        })
    }

    /// Where `state` stood: refused, the engine unchanged, for another
    /// configuration, named, or a state no run comes to.  Its hooks,
    /// its tap and its port stay its own.
    pub(crate) fn restore(&mut self, state: State) -> Result<(), StateError> {
        if let Some((name, built, saved)) = Configuration::of(self).difference(&state.configuration)
        {
            return Err(StateError::mismatch(format!(
                "the GPS engine's {name} is {built}, the snapshot's {saved}"
            )));
        }
        if state.next_second == 0 {
            return Err(StateError::invalid("the GPS engine's next second, 0"));
        }
        at_most(
            state.next_second,
            LAST_SECOND,
            "the GPS engine's next second",
        )?;
        at_most(state.next_pulse, LAST_SECOND, "the GPS engine's next pulse")?;
        let faults = state.faults;
        if faults.step.unsigned_abs() > MAX_PULSE_STEP.unsigned_abs()
            || !(0.0..=MAX_PULSE_JITTER).contains(&faults.jitter)
        {
            return Err(StateError::invalid(format!(
                "the GPS engine's 1 PPS faults {faults:?}"
            )));
        }
        // room for a run's draws after it, one a pulse
        at_most(
            faults.draws,
            u64::MAX - most_periods(1),
            "the GPS engine's 1 PPS jitter's draws",
        )?;
        let faulted = Faulted::resumed(faults, self.faults.seed()).ok_or_else(|| {
            StateError::invalid("the GPS engine's 1 PPS jitter, with none of its draws taken")
        })?;
        if !state.recorded.possible() {
            return Err(StateError::invalid(format!(
                "the GPS engine's held position {:?}",
                state.recorded.held_position
            )));
        }
        let engine = match (self.config.engine.family, &state.engine) {
            (Family::Oncore(identity), HeldState::Oncore(saved)) => Held::Oncore(Box::new(
                OncoreEngine::restore(identity, self.config.options, saved).map_err(refused)?,
            )),
            (Family::Furuno(identity), HeldState::Furuno(saved)) => Held::Furuno(Box::new(
                FurunoEngine::restore(identity, saved).map_err(refused)?,
            )),
            _ => {
                return Err(StateError::mismatch(
                    "the GPS engine's family differs from the snapshot's",
                ));
            }
        };
        let (record, recorded) =
            record_under(&self.sky, &engine, state.next_second - 1, state.recorded);
        self.engine = engine;
        self.sky.set_antenna(state.antenna);
        self.record = record;
        self.recorded = recorded;
        self.next_second = state.next_second;
        self.next_pulse = state.next_pulse;
        self.faults = faulted;
        self.silent = state.silent;
        Ok(())
    }
}

#[cfg(test)]
impl State {
    /// It with its engine's state of `version`: the shared engine's
    /// state written out, whose version comes first, one byte for one
    /// under 128.
    pub(crate) fn of_version(self, version: u32) -> Self {
        const HEADER: usize = size_of::<u32>();
        let rewritten = |mut bytes: Vec<u8>| {
            let version = u8::try_from(version).expect("a one-byte version");
            assert!(version < 0x80 && bytes[HEADER] < 0x80, "a one-byte version");
            bytes[HEADER] = version;
            bytes
        };
        let engine = match self.engine {
            HeldState::Oncore(state) => HeldState::Oncore(
                mc683xx_cpu32::state::decode(
                    0,
                    &rewritten(mc683xx_cpu32::state::encode(0, &state)),
                )
                .expect("decoded"),
            ),
            HeldState::Furuno(state) => HeldState::Furuno(
                mc683xx_cpu32::state::decode(
                    0,
                    &rewritten(mc683xx_cpu32::state::encode(0, &state)),
                )
                .expect("decoded"),
            ),
        };
        Self { engine, ..self }
    }
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;
    use mc683xx_cpu32::state::StateError;
    use smartclock_gps::units::Centimeters;
    use smartclock_gps::units::Degrees;
    use smartclock_gps::units::Seconds;

    use super::LAST_SECOND;
    use super::State;
    use crate::board::time::CPU_HZ;
    use crate::board::time::Cycles;
    use crate::fault::Fault;
    use crate::fault::MAX_PULSE_STEP;
    use crate::gps::B4121;
    use crate::gps::Config;
    use crate::gps::GPS_LESS_UTC;
    use crate::gps::Port;
    use crate::gps::engine::Synthetic;
    use crate::gps::sky::FIRMWARE_DEFAULT;
    use smartclock_gps::engine::Options;

    /// A line on which nothing comes and what goes is lost.
    struct Quiet;

    impl Port for Quiet {
        fn receive(&mut self, _: &mut [u8]) -> usize {
            0
        }

        fn send(&mut self, _: &[u8]) {}
    }

    /// The Oncore run three seconds, its 1 PPS jittered.
    fn engine() -> Synthetic<Quiet> {
        let config = Config {
            position: FIRMWARE_DEFAULT,
            start: "2026-10-22T12:00:00Z".parse::<Timestamp>().expect("a time"),
            leap_seconds: Seconds(GPS_LESS_UTC),
            engine: &B4121,
            options: Options::DEFAULT,
        };
        let mut engine = Synthetic::new(Quiet, config, false).expect("made");
        engine.set_pulse_faults(Default::default(), 7);
        engine.fault_pulses(Fault::PpsJitter(10.0));
        engine.advance(Cycles(3 * CPU_HZ + 1));
        engine
    }

    /// `engine`'s state written out, to compare.
    fn written(engine: &Synthetic<Quiet>) -> Vec<u8> {
        crate::board::snapshot::save(&engine.state().expect("saved"))
    }

    /// A change to a state, and what it changes.
    type Edit<'a> = (&'a dyn Fn(&mut State), &'a str);

    /// A state no run comes to is refused, the engine unchanged.
    #[test]
    fn a_state_no_run_comes_to_is_refused() {
        let edits: [Edit<'_>; 8] = [
            (&|state| state.next_second = 0, "no second"),
            (&|state| state.next_second = LAST_SECOND + 1, "next second"),
            (&|state| state.next_pulse = LAST_SECOND + 1, "next pulse"),
            (
                &|state| state.faults.step = MAX_PULSE_STEP + 1,
                "pulse step",
            ),
            (&|state| state.faults.jitter = f64::NAN, "jitter"),
            (&|state| state.faults.draws = 0, "jitter undrawn"),
            (&|state| state.faults.draws = u64::MAX, "draws"),
            (
                &|state| state.recorded.held_position.height.height = Centimeters(i32::MAX),
                "held height",
            ),
        ];
        let mut target = engine();
        let before = written(&target);
        for (edit, what) in edits {
            let mut state = engine().state().expect("saved");
            edit(&mut state);
            assert!(
                matches!(target.restore(state), Err(StateError::Invalid(_))),
                "{what}"
            );
            assert_eq!(written(&target), before, "{what}: unchanged");
        }
        target
            .restore(engine().state().expect("saved"))
            .expect("its own");
    }

    /// A record its snapshot would not make again does not save.
    #[test]
    fn a_record_its_snapshot_would_not_make_again_does_not_save() {
        let mut engine = engine();
        engine.recorded.settings.mask_angle = Degrees(45);
        assert!(matches!(engine.state(), Err(StateError::Unsupported(_))));
    }
}
