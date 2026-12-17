//! A GT-74's state, to save and to start another engine from, as
//! [`engine::state`](crate::engine::state) is an Oncore's: the crate's
//! `serde` feature, off by default.  Its [`StateError`] and
//! [`STATE_VERSION`] are that module's.

use crate::engine::ReceiverControl;
use crate::engine::furuno::ALMANAC_VALIDITY;
use crate::engine::furuno::AVERAGING;
use crate::engine::furuno::CENTIMETERS_PER_TENTH;
use crate::engine::furuno::DATUM;
use crate::engine::furuno::DYNAMIC;
use crate::engine::furuno::Engine;
use crate::engine::furuno::HEIGHT_TENTHS;
use crate::engine::furuno::INTERVAL_MOST;
use crate::engine::furuno::Identity;
use crate::engine::furuno::LATITUDE_DEGREES_MOST;
use crate::engine::furuno::LIMIT_MOST;
use crate::engine::furuno::LONGITUDE_DEGREES_MOST;
use crate::engine::furuno::MAS_PER_DEGREE;
use crate::engine::furuno::MASK_ANGLE;
use crate::engine::furuno::MINUTES_PER_HOUR;
use crate::engine::furuno::OBSERVATION;
use crate::engine::furuno::PDOP_THRESHOLD;
use crate::engine::furuno::PERIODIC;
use crate::engine::furuno::Parameters;
use crate::engine::furuno::Periodic;
use crate::engine::furuno::SIGNAL_MASK;
use crate::engine::furuno::SMOOTHING;
use crate::engine::furuno::State;
use crate::engine::furuno::Traim;
use crate::engine::furuno::Zone;
use crate::engine::state::Mismatch;
use crate::engine::state::Part;
use crate::engine::state::STATE_VERSION;
use crate::engine::state::StateError;
use crate::engine::state::check;
use crate::engine::state::check_version;
use crate::nmea::Deframer;
use crate::nmea::DeframerState;
use crate::time::GpsSeconds;
use crate::time::LeapEvent;
use crate::units::MilliArcSeconds;
use crate::units::Nanoseconds;
use serde::Deserialize;
use serde::Serialize;

/// The most a 1 PPS correction can be from 0, in nanoseconds: what `t`'s
/// six digits hold (GT p. 11), and more than `T`'s four of hundreds.
const CORRECTION_MOST: i32 = 999_999;

/// What a state holds of a GT-74's identity, to tell another by: all of
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Fingerprint {
    program: u32,
    version: u16,
    time_raim: bool,
    pulse_early: Nanoseconds<u16>,
}

impl Fingerprint {
    const fn of(identity: &Identity) -> Self {
        Self {
            program: identity.program,
            version: identity.version,
            time_raim: identity.time_raim,
            pulse_early: identity.pulse_early,
        }
    }
}

/// A GT-74's state.  See the [module](self).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineState {
    /// [`STATE_VERSION`] when it was taken.
    version: u32,
    /// The identity it was made with.
    identity: Fingerprint,
    /// The sentence it is reading.
    deframer: DeframerState,
    /// The rest, as the engine's fields of the same names.
    count: u32,
    clock: GpsSeconds,
    heard: Option<GpsSeconds>,
    intervals: [u8; PERIODIC.len()],
    parameters: Parameters,
    traim: Traim,
    zone: Zone,
    latitude: MilliArcSeconds,
    longitude: MilliArcSeconds,
    leap: Option<LeapEvent>,
    fixed: bool,
    last_fix: Option<GpsSeconds>,
    receiver: ReceiverControl,
}

impl Engine {
    /// Its state, to make another engine of with [`Engine::restore`].
    #[must_use]
    pub fn state(&self) -> EngineState {
        let Self {
            deframer,
            state:
                State {
                    identity,
                    count,
                    clock,
                    heard,
                    intervals,
                    parameters,
                    traim,
                    zone,
                    latitude,
                    longitude,
                    leap,
                    fixed,
                    last_fix,
                    receiver,
                },
        } = self;
        EngineState {
            version: STATE_VERSION,
            identity: Fingerprint::of(identity),
            deframer: deframer.state(),
            count: *count,
            clock: *clock,
            heard: *heard,
            intervals: *intervals,
            parameters: *parameters,
            traim: *traim,
            zone: *zone,
            latitude: *latitude,
            longitude: *longitude,
            leap: *leap,
            fixed: *fixed,
            last_fix: *last_fix,
            receiver: *receiver,
        }
    }

    /// The engine `from` was taken of, made again with the identity it
    /// was made with by [`Engine::new`], and with the source of its
    /// records commanding its receiver or not as it was
    /// ([`Engine::with_receiver`]).
    ///
    /// # Errors
    ///
    /// A [`StateError`] if `from` is of another [`STATE_VERSION`], if it
    /// was taken of an engine made with another identity, or if no
    /// engine can be in it.
    pub fn restore(identity: &'static Identity, from: &EngineState) -> Result<Self, StateError> {
        let EngineState {
            version,
            identity: made,
            deframer,
            count,
            clock,
            heard,
            intervals,
            parameters,
            traim,
            zone,
            latitude,
            longitude,
            leap,
            fixed,
            last_fix,
            receiver,
        } = from;
        check_version(*version)?;
        if *made != Fingerprint::of(identity) {
            return Err(StateError::Engine(Mismatch::Identity));
        }
        let deframer = Deframer::restore(deframer).ok_or(StateError::Invalid(Part::Framer))?;
        check(
            PERIODIC.into_iter().all(|periodic| {
                let interval = intervals[periodic.index()];
                interval <= INTERVAL_MOST
                    && (interval == 0 || periodic != Periodic::Rrm || identity.time_raim)
            }),
            Part::Intervals,
        )?;
        check(parameters_consistent(parameters), Part::Settings)?;
        check(traim.limit <= LIMIT_MOST, Part::TimeRaim)?;
        check(
            zone.minutes.unsigned_abs()
                <= u32::from(Zone::HOURS_MOST) * MINUTES_PER_HOUR.unsigned_abs()
                    + u32::from(Zone::MINUTES_MOST),
            Part::Zone,
        )?;
        check(
            latitude.0.unsigned_abs() <= (LATITUDE_DEGREES_MOST * MAS_PER_DEGREE).unsigned_abs()
                && longitude.0.unsigned_abs()
                    <= (LONGITUDE_DEGREES_MOST * MAS_PER_DEGREE).unsigned_abs(),
            Part::Position,
        )?;
        Ok(Self {
            deframer,
            state: State {
                identity,
                count: *count,
                clock: *clock,
                heard: *heard,
                intervals: *intervals,
                parameters: *parameters,
                traim: *traim,
                zone: *zone,
                latitude: *latitude,
                longitude: *longitude,
                leap: *leap,
                fixed: *fixed,
                last_fix: *last_fix,
                receiver: *receiver,
            },
        })
    }
}

/// Whether each of `set`'s parameters is one it takes (GT p. 11).
fn parameters_consistent(parameters: &Parameters) -> bool {
    let Parameters {
        almanac_validity,
        pdop_threshold,
        datum,
        height,
        mask_angle,
        signal_mask,
        correction,
        ignored: _,
        smoothing,
        dynamic,
        observation,
        averaging,
    } = parameters;
    ALMANAC_VALIDITY.contains(almanac_validity)
        && PDOP_THRESHOLD.contains(pdop_threshold)
        && DATUM.contains(datum)
        && height.0 % CENTIMETERS_PER_TENTH == 0
        && HEIGHT_TENTHS.contains(&(height.0 / CENTIMETERS_PER_TENTH))
        && MASK_ANGLE.contains(&mask_angle.0)
        && SIGNAL_MASK.contains(signal_mask)
        && correction.0.unsigned_abs() <= CORRECTION_MOST.unsigned_abs()
        && SMOOTHING.contains(smoothing)
        && DYNAMIC.contains(dynamic)
        && OBSERVATION.contains(observation)
        && AVERAGING.contains(averaging)
}

#[cfg(test)]
mod tests;
