//! Changes to the synthetic engine's sky over the run, `--gps-change`
//! (docs/emulator.md, "Changes to the sky"): each one of
//! smartclock-gps's scenario changes (`source::scenario::Change`) and
//! the second of the engine's time it shows from, on the board's clock,
//! so that a deterministic run repeats them to the cycle.
//!
//! One change an option, its words in any order:
//!
//! ```text
//! leap=MIDNIGHT[,insert|,remove]  a leap second at the end of the UTC
//!                                 day before MIDNIGHT, announced from
//!                                 the change's second
//! step=SECONDS                    the engine's clock stepped
//! fix=none|2d|3d                  the fix
//! signal=PRN|all:DBHZ|none|sky    a satellite's signal, or every one's
//! set=PRN                         a satellite leaves the sky
//! at=SECONDS|RFC3339              from this second of the run, or UTC
//! ```
//!
//! `leap=`'s spelling is smartclock-gps-feed's `fake:leap=`.  Here the
//! changes are read (`GpsChange`); the sky places them on its seconds
//! and checks them together (`Sky::set_changes`).

use std::fmt;
use std::str::FromStr;

use jiff::Timestamp;
use smartclock_gps::record::Fix;
use smartclock_gps::source::scenario::TableError;
use smartclock_gps::time::LeapChange;
use smartclock_gps::time::LeapEvent;
use smartclock_gps::time::UnixSeconds;
use smartclock_gps::units::DecibelHertz;
use smartclock_gps::units::Prn;
use smartclock_gps::units::Seconds;
use thiserror::Error;

use super::GPS_LESS_UTC;

/// What a change's words are called before their `=`.
const LEAP: &str = "leap";
const STEP: &str = "step";
const FIX: &str = "fix";
const SIGNAL: &str = "signal";
const SET: &str = "set";
const AT: &str = "at";
/// What follows a leap second's midnight to say which way it goes, as
/// smartclock-gps-feed's `fake:leap=` takes it.
const INSERT: &str = "insert";
const REMOVE: &str = "remove";
/// The fixes `fix=` names.
const FIXES: [(&str, Fix); 3] = [("none", Fix::None), ("2d", Fix::TwoD), ("3d", Fix::ThreeD)];
/// `signal=`'s words: every satellite in the sky, no signal, and the
/// one the sky gives the satellite.
const ALL: &str = "all";
const NONE: &str = "none";
const SKY: &str = "sky";

/// A change to the synthetic engine's sky, as `--gps-change` gives it:
/// what changes, and the second it first shows in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpsChange {
    /// What changes.
    pub(crate) what: What,
    /// When it first shows: with none, from the run's start.
    pub(crate) at: Option<Instant>,
}

/// What a change changes, each a `scenario::Change` once the sky places
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum What {
    /// A leap second at the end of the UTC day before `midnight`,
    /// announced from the change's second (`Change::Leap`).
    Leap {
        /// The 00:00:00 UTC that starts the next day.
        midnight: UnixSeconds,
        /// Which way.
        change: LeapChange,
    },
    /// The engine's clock moved by this much (`Change::TimeStep`).
    TimeStep(Seconds<i64>),
    /// The fix (`Change::Fix`).
    Fix(Fix),
    /// A satellite's signal, or every one's (`Change::Signal`).
    Signal {
        /// Which.
        satellites: Satellites,
        /// The signal.
        signal: Signal,
    },
    /// A satellite leaves the sky (`Change::Set`).
    Set(Prn),
}

/// The satellites a signal change is to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Satellites {
    /// One.
    One(Prn),
    /// Every one still in the sky.
    All,
}

/// A satellite's signal, as a change gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Signal {
    /// None: searched for, not tracked.
    Lost,
    /// The one the sky gives it.
    Sky,
    /// This one.
    Level(DecibelHertz),
}

/// The second a change first shows in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Instant {
    /// This many seconds of the engine's time after the run's start.
    Second(u64),
    /// The second the run's clock reads this UTC, counted from
    /// `--gps-start` as the run's seconds are: a leap second between is
    /// not counted.
    Utc(Timestamp),
}

/// A change `--gps-change` cannot take, in its words.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{0}")]
pub struct ChangeSyntax(String);

/// Why the changes cannot be made together, each named by its place
/// among the `--gps-change` options, from 1.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ChangeError {
    /// A change before the run's start.
    #[error("--gps-change {change}: its instant is before the run's start, --gps-start")]
    BeforeStart {
        /// The change.
        change: usize,
    },
    /// A change, or its leap second, past what GPS time counts.
    #[error("--gps-change {change}: its instant is outside GPS time's range")]
    OutOfRange {
        /// The change.
        change: usize,
    },
    /// A leap second announced at or after it is taken.
    #[error("--gps-change {change}: its leap second is not after its announcement")]
    LeapNotAhead {
        /// The change.
        change: usize,
    },
    /// Two leap seconds: a record carries one (`TableError`).
    #[error("--gps-change {change}: a second leap second, after --gps-change {first}'s")]
    TwoLeaps {
        /// The change with the first.
        first: usize,
        /// The change with the second.
        change: usize,
    },
    /// A step of the engine's clock past its dates.
    #[error(
        "--gps-change {change}: its step puts the engine's clock outside the Oncore's dates, \
         from the GPS epoch to the end of 2077 (VPCommands.pdf, @@Ac)"
    )]
    StepOutOfRange {
        /// The change.
        change: usize,
    },
    /// A satellite the sky does not have.
    #[error("--gps-change {change}: PRN {prn} is not in the sky; its satellites are {sky}")]
    NotInSky {
        /// The change.
        change: usize,
        /// The satellite.
        prn: u8,
        /// The sky's satellites.
        sky: String,
    },
    /// A satellite changed after it has left the sky.
    #[error("--gps-change {change}: PRN {prn} has set by then")]
    AfterSet {
        /// The change.
        change: usize,
        /// The satellite.
        prn: u8,
    },
    /// A table the shared crate's scenario refuses.
    #[error(transparent)]
    Table(#[from] TableError),
}

/// A word's value, its key gone.
fn value<'a>(word: &'a str, key: &str) -> Option<&'a str> {
    word.strip_prefix(key)?.strip_prefix('=')
}

/// A satellite's number, 1 to 32.
fn prn(text: &str) -> Result<Prn, String> {
    text.parse::<u8>()
        .ok()
        .and_then(Prn::new)
        .ok_or_else(|| format!("{text:?} is no satellite: give a PRN, 1 to 32"))
}

/// A whole UTC second, RFC 3339.
fn utc(text: &str) -> Result<Timestamp, String> {
    let timestamp = text
        .parse::<Timestamp>()
        .map_err(|error| format!("{text:?} is no RFC 3339 time: {error}"))?;
    if timestamp.subsec_nanosecond() != 0 {
        return Err(format!("{text} is not a whole second"));
    }
    Ok(timestamp)
}

/// `MIDNIGHT[,insert|,remove]`: the leap second at the end of the UTC
/// day before `MIDNIGHT`, as smartclock-gps-feed's `fake:leap=` reads it.
fn leap(text: &str) -> Result<What, String> {
    let (midnight, change) = match text.split_once(',') {
        None => (text, LeapChange::Insert),
        Some((midnight, INSERT)) => (midnight, LeapChange::Insert),
        Some((midnight, REMOVE)) => (midnight, LeapChange::Remove),
        Some((_, other)) => {
            return Err(format!(
                "no leap second change {other:?}: give {INSERT} or {REMOVE}"
            ));
        }
    };
    let midnight = UnixSeconds::from_epoch(Seconds(utc(midnight)?.as_second()));
    // whether it is a midnight is the same under any offset
    LeapEvent::at_day_end(midnight, Seconds(GPS_LESS_UTC), change)
        .map(|_| What::Leap { midnight, change })
        .ok_or_else(|| format!("{text} is not a UTC midnight, where a leap second ends a day"))
}

/// `PRN|all:DBHZ|none|sky`.
fn signal(text: &str) -> Result<What, String> {
    let (which, level) = text
        .split_once(':')
        .ok_or_else(|| format!("{text:?} is not PRN:SIGNAL"))?;
    let satellites = if which == ALL {
        Satellites::All
    } else {
        Satellites::One(prn(which)?)
    };
    let signal = match level {
        NONE => Signal::Lost,
        SKY => Signal::Sky,
        level => Signal::Level(DecibelHertz(level.parse().map_err(|_| {
            format!("{level:?} is no signal: give dB-Hz, 0 to 255, {NONE} or {SKY}")
        })?)),
    };
    Ok(What::Signal { satellites, signal })
}

/// A word that says what changes.
fn what(word: &str) -> Result<What, String> {
    if let Some(text) = value(word, LEAP) {
        leap(text)
    } else if let Some(text) = value(word, STEP) {
        match text.parse::<i64>() {
            Ok(0) | Err(_) => Err(format!(
                "{text:?} is no step: give a whole number of seconds, not 0"
            )),
            Ok(seconds) => Ok(What::TimeStep(Seconds(seconds))),
        }
    } else if let Some(text) = value(word, FIX) {
        FIXES
            .iter()
            .find(|(name, _)| *name == text)
            .map(|(_, fix)| What::Fix(*fix))
            .ok_or_else(|| format!("{text:?} is no fix: give none, 2d or 3d"))
    } else if let Some(text) = value(word, SIGNAL) {
        signal(text)
    } else if let Some(text) = value(word, SET) {
        prn(text).map(What::Set)
    } else {
        Err(format!(
            "{word:?} is no change: give {LEAP}=, {STEP}=, {FIX}=, {SIGNAL}= or {SET}="
        ))
    }
}

/// `at=`'s value: whole seconds from the run's start, or a UTC second.
fn instant(text: &str) -> Result<Instant, String> {
    match text.parse::<u64>() {
        Ok(seconds) => Ok(Instant::Second(seconds)),
        Err(_) if text.contains('T') => utc(text).map(Instant::Utc),
        Err(_) => Err(format!(
            "{text:?} is no instant: give whole seconds from the run's start, or RFC 3339"
        )),
    }
}

impl FromStr for GpsChange {
    type Err = ChangeSyntax;

    fn from_str(text: &str) -> Result<Self, ChangeSyntax> {
        let mut change = None;
        let mut at = None;
        for word in text.split_whitespace() {
            if let Some(given) = value(word, AT) {
                if at.replace(instant(given).map_err(ChangeSyntax)?).is_some() {
                    return Err(ChangeSyntax(format!("{AT}= twice in {text:?}")));
                }
            } else if change.replace(what(word).map_err(ChangeSyntax)?).is_some() {
                return Err(ChangeSyntax(format!(
                    "two changes in {text:?}: give each its own --gps-change"
                )));
            }
        }
        let what = change.ok_or_else(|| ChangeSyntax(format!("no change in {text:?}")))?;
        Ok(Self { what, at })
    }
}

/// The change as `--gps-change` gives it, which reads back as itself: a
/// snapshot holds the run's changes so (docs/emulator.md, "Snapshots").
impl fmt::Display for GpsChange {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.what {
            What::Leap { midnight, change } => {
                let midnight =
                    Timestamp::from_second(midnight.since_epoch().0).map_err(|_| fmt::Error)?;
                let way = match change {
                    LeapChange::Insert => INSERT,
                    LeapChange::Remove => REMOVE,
                };
                write!(formatter, "{LEAP}={midnight},{way}")?;
            }
            What::TimeStep(Seconds(seconds)) => write!(formatter, "{STEP}={seconds}")?,
            What::Fix(fix) => {
                let name = FIXES
                    .iter()
                    .find(|(_, named)| *named == fix)
                    .map_or(NONE, |(name, _)| *name);
                write!(formatter, "{FIX}={name}")?;
            }
            What::Signal { satellites, signal } => {
                match satellites {
                    Satellites::One(prn) => write!(formatter, "{SIGNAL}={}:", prn.get())?,
                    Satellites::All => write!(formatter, "{SIGNAL}={ALL}:")?,
                }
                match signal {
                    Signal::Lost => formatter.write_str(NONE)?,
                    Signal::Sky => formatter.write_str(SKY)?,
                    Signal::Level(DecibelHertz(level)) => write!(formatter, "{level}")?,
                }
            }
            What::Set(prn) => write!(formatter, "{SET}={}", prn.get())?,
        }
        match self.at {
            None => Ok(()),
            Some(Instant::Second(seconds)) => write!(formatter, " {AT}={seconds}"),
            Some(Instant::Utc(at)) => write!(formatter, " {AT}={at}"),
        }
    }
}

impl GpsChange {
    /// The seconds after the run's start, UTC `start`, it first shows
    /// in, if that is not before the start.
    pub(crate) fn second(&self, start: Timestamp) -> Option<u64> {
        match self.at {
            None => Some(0),
            Some(Instant::Second(seconds)) => Some(seconds),
            Some(Instant::Utc(at)) => u64::try_from(at.as_second() - start.as_second()).ok(),
        }
    }
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;
    use smartclock_gps::record::Fix;
    use smartclock_gps::time::LeapChange;
    use smartclock_gps::time::UnixSeconds;
    use smartclock_gps::units::DecibelHertz;
    use smartclock_gps::units::Prn;
    use smartclock_gps::units::Seconds;

    use super::GpsChange;
    use super::Instant;
    use super::Satellites;
    use super::Signal;
    use super::What;

    fn change(text: &str) -> GpsChange {
        text.parse()
            .unwrap_or_else(|error| panic!("{text}: {error}"))
    }

    fn prn(id: u8) -> Prn {
        Prn::new(id).expect("a PRN")
    }

    #[test]
    fn each_change_reads_as_what_it_changes() {
        let midnight: Timestamp = "2027-01-01T00:00:00Z".parse().expect("a time");
        let midnight = UnixSeconds::from_epoch(Seconds(midnight.as_second()));
        for (text, what) in [
            (
                "leap=2027-01-01T00:00:00Z",
                What::Leap {
                    midnight,
                    change: LeapChange::Insert,
                },
            ),
            (
                "leap=2027-01-01T00:00:00Z,remove",
                What::Leap {
                    midnight,
                    change: LeapChange::Remove,
                },
            ),
            ("step=-5", What::TimeStep(Seconds(-5))),
            ("fix=none", What::Fix(Fix::None)),
            ("fix=2d", What::Fix(Fix::TwoD)),
            (
                "signal=3:none",
                What::Signal {
                    satellites: Satellites::One(prn(3)),
                    signal: Signal::Lost,
                },
            ),
            (
                "signal=all:sky",
                What::Signal {
                    satellites: Satellites::All,
                    signal: Signal::Sky,
                },
            ),
            (
                "signal=16:35",
                What::Signal {
                    satellites: Satellites::One(prn(16)),
                    signal: Signal::Level(DecibelHertz(35)),
                },
            ),
            ("set=28", What::Set(prn(28))),
        ] {
            assert_eq!(change(text), GpsChange { what, at: None }, "{text}");
        }
    }

    /// Each change written reads back as itself.
    #[test]
    fn each_change_written_reads_back_as_itself() {
        for text in [
            "leap=2027-01-01T00:00:00Z",
            "leap=2027-01-01T00:00:00Z,remove at=60",
            "step=-5",
            "fix=none",
            "fix=2d",
            "fix=3d at=2026-12-31T23:55:00Z",
            "signal=3:none",
            "signal=all:sky",
            "signal=16:35 at=600",
            "set=28",
        ] {
            let written = change(text).to_string();
            assert_eq!(change(&written), change(text), "{text}: {written}");
        }
    }

    #[test]
    fn an_instant_is_seconds_from_the_start_or_utc_in_either_place() {
        let start: Timestamp = "2026-12-31T23:50:00Z".parse().expect("a time");
        assert_eq!(change("set=3 at=600").at, Some(Instant::Second(600)));
        let utc = change("at=2026-12-31T23:55:00Z set=3");
        assert_eq!(utc.second(start), Some(300));
        assert_eq!(change("set=3").second(start), Some(0));
        assert_eq!(change("set=3 at=2026-12-31T23:49:59Z").second(start), None);
    }

    #[test]
    fn a_change_it_cannot_take_is_refused() {
        for text in [
            "",
            "at=5",
            "leap=2027-01-01T00:00:01Z",
            "leap=2027-01-01T00:00:00Z,sideways",
            "leap=tomorrow",
            "step=0",
            "step=1.5",
            "fix=time",
            "signal=33:none",
            "signal=3",
            "signal=3:loud",
            "set=0",
            "set=3 set=4",
            "set=3 at=1 at=2",
            "set=3 at=-1",
            "set=3 at=2027-01-01T00:00:00.5Z",
            "antenna=off",
        ] {
            assert!(text.parse::<GpsChange>().is_err(), "{text:?}");
        }
    }
}
