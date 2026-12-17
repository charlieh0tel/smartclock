//! What the synthetic engine is told each second: the made-up sky of
//! smartclock-gps's `fake_receiver`, at the antenna's place and the
//! run's time, completed as its holder must complete it
//! (docs/emulator.md, "The synthetic GPS engine").
//!
//! The record of second *n* is the fake receiver's sky at *n* seconds
//! past the power-up time, by `scenario::Fixed`, changed by
//! `--gps-change`'s changes (`scenario::Scenario`, `Sky::set_changes`);
//! position hold, which the fake receiver acts on, put on it from the
//! engine's settings (`fake_receiver::act`), over what the changes did
//! to its fix; the antenna taken off by the `antenna-off` control
//! (`fake_receiver::unplug`), over what they did to its signals; and
//! the position in
//! Earth-centered coordinates worked out, which the fake receiver
//! leaves to its holder.  Its epoch's part of a second is its holder's
//! to give too, as the fake receiver's is: on the second unless the sky
//! is placed elsewhere in it (`Sky::new_at`), as a test does so that
//! the field shows.  So it fills what the fake receiver's
//! `Declaration` says, and the exceptions tables' `fake receiver` rows
//! are its own.

use jiff::Timestamp;
use smartclock_gps::engine::settings::Settings;
use smartclock_gps::record::Ecef;
use smartclock_gps::record::Position;
use smartclock_gps::record::Record;
use smartclock_gps::source::Presence;
use smartclock_gps::source::Source;
use smartclock_gps::source::Tick;
use smartclock_gps::source::fake_receiver;
use smartclock_gps::source::scenario::Change;
use smartclock_gps::source::scenario::Fixed;
use smartclock_gps::source::scenario::Scenario;
use smartclock_gps::source::scenario::Step;
use smartclock_gps::time::GpsSeconds;
use smartclock_gps::time::LeapEvent;
use smartclock_gps::time::UnixSeconds;
use smartclock_gps::units::Centimeters;
use smartclock_gps::units::MilliArcSeconds;
use smartclock_gps::units::Nanoseconds;
use smartclock_gps::units::Prn;
use smartclock_gps::units::PrnSet;
use smartclock_gps::units::Seconds;
use thiserror::Error;

use super::position_noise::PositionNoise;
use super::range;
use super::range::OutsideError;
use super::scenario::ChangeError;
use super::scenario::GpsChange;
use super::scenario::Satellites;
use super::scenario::Signal;
use super::scenario::What;

/// Milliarcseconds a degree.
pub const MAS_PER_DEGREE: f64 = 3_600_000.0;
/// Centimeters a meter.
pub const CENTIMETERS_PER_METER: f64 = 100.0;
/// WGS-84's semi-major axis, meters, and its inverse flattening (NIMA
/// TR8350.2, 3.2).
pub(super) const SEMI_MAJOR_AXIS: f64 = 6_378_137.0;
const INVERSE_FLATTENING: f64 = 298.257_223_563;
/// The sky's epoch unless placed elsewhere: on the second, as the
/// vectors' and the host feed's are.
const ON_THE_SECOND: Nanoseconds<u32> = Nanoseconds(0);

/// The place the antenna is at unless told otherwise: the position the
/// Z380x's `master_reset` script (0x47), not its power-up one, sends,
/// 37.3255833 degrees north, 121.9978333 west, 55 m MSL
/// (docs/firmware/gps.md, "Requests"), which the fake receiver's place is.
pub const FIRMWARE_DEFAULT: Position = fake_receiver::PLACE;

/// The place at `latitude` and `longitude`, degrees, `height` meters
/// above mean sea level, if the Oncore can give it (`range`): both its
/// heights, by the fake receiver's separation.
pub(crate) fn place(latitude: f64, longitude: f64, height: f64) -> Result<Position, OutsideError> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "within the Oncore's ranges, which range checks first"
    )]
    let rounded = |value: f64| value.round() as i32;
    Ok(fake_receiver::position(
        MilliArcSeconds(rounded(range::latitude(latitude)? * MAS_PER_DEGREE)),
        MilliArcSeconds(rounded(range::longitude(longitude)? * MAS_PER_DEGREE)),
        Centimeters(rounded(range::height(height)? * CENTIMETERS_PER_METER)),
    ))
}

/// A place's latitude, longitude and height above mean sea level, in
/// degrees and meters, as the command line gives them.
pub(crate) fn degrees(place: Position) -> (f64, f64, f64) {
    (
        f64::from(place.latitude.0) / MAS_PER_DEGREE,
        f64::from(place.longitude.0) / MAS_PER_DEGREE,
        f64::from(place.mean_sea_level.0) / CENTIMETERS_PER_METER,
    )
}

/// A power-up time the fake receiver cannot start at: before GPS time's start,
/// which `range::start` refuses first, or past its count.
#[derive(Debug, Error)]
#[error("{0} is outside GPS time's range")]
pub struct StartError(Timestamp);

/// The emulator's provider.
#[derive(Debug, Clone)]
pub(crate) struct Sky {
    /// GPS time at power-up.
    start: GpsSeconds,
    /// GPS time less UTC at power-up.
    leap_seconds: Seconds<i8>,
    /// The fake receiver's record at the place, less its time.
    sky: Record,
    /// How far into each second its epoch lies.
    after_second: Nanoseconds<u32>,
    /// Whether the antenna is connected.
    antenna: bool,
    /// The changes to the sky, by the seconds from power-up they show
    /// from (`scenario::Scenario`).
    steps: Vec<Step>,
    /// The noise on its position, if any.
    noise: Option<PositionNoise>,
}

impl Sky {
    /// The fake receiver at `place` from `start`, UTC at power-up, GPS time
    /// `leap_seconds` ahead of UTC, its epoch on the second.
    pub(crate) fn new(
        place: Position,
        start: Timestamp,
        leap_seconds: Seconds<i8>,
    ) -> Result<Self, StartError> {
        Self::new_at(place, start, leap_seconds, ON_THE_SECOND)
    }

    /// [`Sky::new`], its epoch `after_second` into each second.
    pub(crate) fn new_at(
        place: Position,
        start: Timestamp,
        leap_seconds: Seconds<i8>,
        after_second: Nanoseconds<u32>,
    ) -> Result<Self, StartError> {
        let gps = GpsSeconds::from_utc(
            UnixSeconds::from_epoch(Seconds(start.as_second())),
            leap_seconds,
        )
        .ok_or(StartError(start))?;
        let week = gps.week().ok_or(StartError(start))?;
        Ok(Self {
            start: gps,
            leap_seconds,
            sky: fake_receiver::sky(place, leap_seconds, week),
            after_second,
            antenna: true,
            steps: Vec::new(),
            noise: None,
        })
    }

    /// The noise on its position, from the next record on.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn set_position_noise(&mut self, noise: Option<PositionNoise>) {
        self.noise = noise;
    }

    /// The antenna connected, or not, from the next record on.
    pub(crate) fn set_antenna(&mut self, connected: bool) {
        self.antenna = connected;
    }

    /// Whether the antenna is connected.
    pub(crate) fn antenna(&self) -> bool {
        self.antenna
    }

    /// The noise on its position, if any.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn position_noise(&self) -> Option<PositionNoise> {
        self.noise
    }

    /// How far into each second its epoch lies.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn after_second(&self) -> Nanoseconds<u32> {
        self.after_second
    }

    /// Its changes as they are placed (`set_changes`), written out: the
    /// same text for the same changes on the same sky.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn changes(&self) -> String {
        format!("{:?}", self.steps)
    }

    /// The sky changed by `changes`, `--gps-change`'s in their order, on
    /// a run that started at UTC `run_start`: each placed on the second
    /// it first shows in, one before this power-up showing from its
    /// start, and checked against the others and the sky.  A change at a
    /// later second has the last word over an earlier one, and between
    /// two at one second the later on the command line.
    pub(crate) fn set_changes(
        &mut self,
        run_start: Timestamp,
        changes: &[GpsChange],
    ) -> Result<(), ChangeError> {
        let mut placed = Vec::with_capacity(changes.len());
        for (index, change) in changes.iter().enumerate() {
            let number = index + 1;
            let second = change
                .second(run_start)
                .ok_or(ChangeError::BeforeStart { change: number })?;
            let at = GpsSeconds::from_utc(
                UnixSeconds::from_epoch(Seconds(run_start.as_second())),
                self.leap_seconds,
            )
            .zip(i64::try_from(second).ok())
            .and_then(|(first, second)| first.checked_add(Seconds(second)))
            .ok_or(ChangeError::OutOfRange { change: number })?;
            placed.push((at, number, change.what));
        }
        placed.sort_by_key(|&(at, number, _)| (at, number));
        let mut steps = Vec::new();
        let mut leap = None;
        // the engine's clock stepped by every step so far, which a
        // later one adds to
        let mut stepped = Seconds(0_i64);
        let mut set = PrnSet::EMPTY;
        for (at, number, what) in placed {
            let from = Tick(
                at.checked_since(self.start)
                    .and_then(|since| u64::try_from(since.0).ok())
                    .unwrap_or(0),
            );
            let mut row = |change| steps.push(Step { from, change });
            match what {
                What::Leap { midnight, change } => {
                    if let Some(first) = leap {
                        return Err(ChangeError::TwoLeaps {
                            first,
                            change: number,
                        });
                    }
                    leap = Some(number);
                    let event = LeapEvent::at_day_end(midnight, self.leap_seconds, change)
                        .ok_or(ChangeError::OutOfRange { change: number })?;
                    if event.at <= at {
                        return Err(ChangeError::LeapNotAhead { change: number });
                    }
                    row(Change::Leap(event));
                }
                What::TimeStep(shift) => {
                    stepped = Seconds(stepped.0.checked_add(shift.0).unwrap_or(i64::MAX));
                    let in_range = at
                        .checked_add(stepped)
                        .is_some_and(|time| range::within_dates(time, self.leap_seconds));
                    if !in_range {
                        return Err(ChangeError::StepOutOfRange { change: number });
                    }
                    row(Change::TimeStep(shift));
                }
                What::Fix(fix) => row(Change::Fix(fix)),
                What::Signal { satellites, signal } => {
                    let prns: Vec<Prn> = match satellites {
                        Satellites::One(prn) => vec![self.in_sky(prn, set, number)?],
                        Satellites::All => self
                            .sky
                            .satellites
                            .iter()
                            .map(|satellite| satellite.prn)
                            .filter(|prn| !set.contains(*prn))
                            .collect(),
                    };
                    for prn in prns {
                        let signal = match signal {
                            Signal::Lost => None,
                            Signal::Sky => self
                                .sky
                                .satellites
                                .get(prn)
                                .and_then(|satellite| satellite.signal),
                            Signal::Level(level) => Some(level),
                        };
                        row(Change::Signal { prn, signal });
                    }
                }
                What::Set(prn) => {
                    set = set.with(self.in_sky(prn, set, number)?);
                    row(Change::Set { prn });
                }
            }
        }
        Scenario::new(Fixed::new(self.start, &self.sky), &steps)?;
        self.steps = steps;
        Ok(())
    }

    /// `prn`, if the sky has it and it is not among those `set`, for
    /// the change `number`.
    fn in_sky(&self, prn: Prn, set: PrnSet, number: usize) -> Result<Prn, ChangeError> {
        if set.contains(prn) {
            return Err(ChangeError::AfterSet {
                change: number,
                prn: prn.get(),
            });
        }
        self.sky.satellites.get(prn).map(|_| prn).ok_or_else(|| {
            let sky: Vec<String> = self
                .sky
                .satellites
                .iter()
                .map(|satellite| satellite.prn.get().to_string())
                .collect();
            ChangeError::NotInSky {
                change: number,
                prn: prn.get(),
                sky: sky.join(", "),
            }
        })
    }

    /// The record of second `n` from power-up, under `settings`.
    pub(crate) fn record(&self, n: u64, settings: &Settings) -> Record {
        let mut record = Record::EMPTY;
        let base = Fixed::new(self.start, &self.sky);
        let presence = match Scenario::new(base, &self.steps) {
            Ok(mut scenario) => scenario.record(Tick(n), &mut record),
            Err(_) => unreachable!("the table is checked when it is set"),
        };
        if presence == Presence::Silent {
            // past GPS time's count: no time, the engine's clock runs on
            record = self.sky;
        }
        if let Some(time) = record.time.as_mut() {
            time.subsecond = self.after_second;
        }
        // before position hold, which puts the held position in its place
        if let (Some(noise), Some(place)) = (&self.noise, record.position.as_mut()) {
            noise.apply(place, n);
        }
        fake_receiver::act(&mut record, settings);
        if !self.antenna {
            fake_receiver::unplug(&mut record);
        }
        record.derived.ecef = record.position.map(earth_centered);
        record
    }
}

/// WGS-84's first eccentricity, squared, from its flattening f:
/// f (2 - f).
pub(super) fn eccentricity_squared() -> f64 {
    let flattening = 1.0 / INVERSE_FLATTENING;
    flattening * (2.0 - flattening)
}

/// A place in WGS-84's Earth-centered, Earth-fixed frame (NIMA
/// TR8350.2, 4.1 and 4.2).
fn earth_centered(place: Position) -> Ecef {
    let eccentricity_squared = eccentricity_squared();
    let latitude = (f64::from(place.latitude.0) / MAS_PER_DEGREE).to_radians();
    let longitude = (f64::from(place.longitude.0) / MAS_PER_DEGREE).to_radians();
    let height = f64::from(place.ellipsoid.0) / CENTIMETERS_PER_METER;
    let normal = SEMI_MAJOR_AXIS / (1.0 - eccentricity_squared * latitude.sin().powi(2)).sqrt();
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a place on Earth is within an i32 of centimeters"
    )]
    let centimeters = |meters: f64| Centimeters((meters * CENTIMETERS_PER_METER).round() as i32);
    Ecef {
        x: centimeters((normal + height) * latitude.cos() * longitude.cos()),
        y: centimeters((normal + height) * latitude.cos() * longitude.sin()),
        z: centimeters((normal * (1.0 - eccentricity_squared) + height) * latitude.sin()),
    }
}
