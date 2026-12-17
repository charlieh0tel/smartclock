//! A paced run's fast-forward (docs/emulator.md, "Fast-forward"): flat
//! out until a target holds, the receiver locked or a board time come,
//! then back to the speed set before.  The run owns it
//! (`mc683xx::Run::fast_forward`); this is what a host names and is told
//! of it, and how far it puts the receiver's clock ahead of the wall's.

use std::fmt;
use std::str::FromStr;
use std::time::Duration;

use crate::names::Named;

/// What a fast-forward runs to, `--fast-forward`'s.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    /// The receiver locked to GPS, as its board shows it
    /// (`mc683xx::lock`).
    Lock,
    /// This many seconds of board time since the run's start.
    At(f64),
}

/// `Target::Lock`'s name.
const LOCK: &str = "lock";

impl fmt::Display for Target {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lock => formatter.write_str(LOCK),
            Self::At(seconds) => write!(formatter, "{seconds}"),
        }
    }
}

/// `lock`, or seconds of board time since the run's start: `600`,
/// `90.5`.
impl FromStr for Target {
    type Err = TargetError;

    fn from_str(text: &str) -> Result<Self, TargetError> {
        if text == LOCK {
            return Ok(Self::Lock);
        }
        let seconds: f64 = text
            .parse()
            .map_err(|_| TargetError::Text(text.to_owned()))?;
        if seconds.is_finite() && seconds >= 0.0 {
            Ok(Self::At(seconds))
        } else {
            Err(TargetError::Seconds(seconds))
        }
    }
}

/// Text that names no target.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum TargetError {
    /// Neither `lock` nor a number.
    #[error("no fast-forward to {0:?}: give lock or a board time in seconds")]
    Text(String),
    /// A number not finite, or below 0.
    #[error("fast-forward to {0}: give a finite board time in seconds, not below 0")]
    Seconds(f64),
}

/// How far a fast-forward to the lock goes before it gives up, board
/// time from its start: past any board's lock from a cold oven
/// (docs/emulator.md, "Fast-forward").
pub const LOCK_LIMIT: Duration = Duration::from_secs(1800);

/// Board seconds a wall second a fast-forward is expected to run at:
/// the 58503A's in a browser, and natively in a release build about
/// the same, a board's with the hand models of its FPGA
/// (docs/emulator.md, "Fast-forward").
pub const EXPECTED_SPEED: f64 = 12.0;

/// How far the synthetic engine's start is put early so that the
/// receiver's clock, its start plus board time, is the wall's when a
/// fast-forward ends as expected: at `expected` of board time, after
/// `shown` of it at real time, the rest at `speed` board seconds a wall
/// second; the board time gained on the wall's, none where `speed` is
/// not above real time.
#[must_use]
pub fn set_back(expected: Duration, shown: Duration, speed: f64) -> Duration {
    let fast = expected.saturating_sub(shown);
    fast.saturating_sub(fast.div_f64(speed))
}

/// Where a fast-forward stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Going flat out.
    Running,
    /// Its target held: the run is back at the speed set before.
    Reached,
    /// A speed was set, or it was canceled, before its target held.
    Canceled,
    /// The lock not seen within `LOCK_LIMIT`: the run is back at the
    /// speed set before.
    GaveUp,
}

impl Named for Phase {
    /// Each phase, with its name in the notes and the page's state.
    const NAMES: &'static [(Self, &'static str)] = &[
        (Self::Running, "running"),
        (Self::Reached, "reached"),
        (Self::Canceled, "canceled"),
        (Self::GaveUp, "gave-up"),
    ];
}

impl Phase {
    /// Its name.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        self.name()
    }
}

/// The run's last fast-forward, as a host is told of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Report {
    /// What it runs to.
    pub target: Target,
    /// Where it stands.
    pub phase: Phase,
    /// Board time since the run's start it started at.
    pub from: Duration,
    /// Board time since the run's start it ended at, once it has.
    pub to: Option<Duration>,
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::EXPECTED_SPEED;
    use super::Target;
    use super::TargetError;
    use super::set_back;

    #[test]
    fn a_target_is_the_lock_or_a_board_time_and_reads_as_it_prints() {
        assert_eq!("lock".parse(), Ok(Target::Lock));
        assert_eq!("90.5".parse(), Ok(Target::At(90.5)));
        for target in [Target::Lock, Target::At(600.0)] {
            assert_eq!(target.to_string().parse(), Ok(target));
        }
        assert_eq!(
            "locked".parse::<Target>(),
            Err(TargetError::Text("locked".to_owned()))
        );
        for text in ["-1", "inf", "NaN"] {
            assert!(
                matches!(text.parse::<Target>(), Err(TargetError::Seconds(_))),
                "{text}"
            );
        }
    }

    /// The browser's 58503A: the boot shown for 12 s at real time, then
    /// flat out to the lock at 132 s, gains 110 s on the wall.
    #[test]
    fn the_start_is_put_early_by_the_board_time_gained() {
        assert_eq!(
            set_back(
                Duration::from_secs(132),
                Duration::from_secs(12),
                EXPECTED_SPEED
            ),
            Duration::from_secs(110)
        );
        let expected = Duration::from_secs(120);
        assert_eq!(
            set_back(expected, Duration::ZERO, EXPECTED_SPEED),
            expected - expected.div_f64(EXPECTED_SPEED)
        );
        assert_eq!(
            set_back(
                Duration::from_secs(5),
                Duration::from_secs(9),
                EXPECTED_SPEED
            ),
            Duration::ZERO
        );
        assert_eq!(
            set_back(expected, Duration::ZERO, 0.5),
            Duration::ZERO,
            "slower than real time gains nothing"
        );
    }
}
