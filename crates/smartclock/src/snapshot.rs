//! One reading of a receiver's state.
//!
//! Fields are polled at different rates, so a snapshot is built up
//! rather than taken all at once: each tier refreshes its own fields
//! and leaves the rest as they were.  Everything is optional, because a
//! value can be missing either because it has not been polled yet or
//! because the receiver declined to give it.

use std::fmt;

use jiff::Timestamp;
use serde::Deserialize;
use serde::Serialize;

use crate::parse;
use crate::rollover::ReceiverDate;
use crate::screen::Screen;
use crate::task::AttachmentId;
use crate::task::Cadence;
use crate::types::AlarmCondition;
use crate::types::EfcPercent;
use crate::types::Ffom;
use crate::types::HardwareCondition;
use crate::types::HardwareFault;
use crate::types::HoldoverCondition;
use crate::types::HoldoverDuration;
use crate::types::HoldoverWaitReason;
use crate::types::LastStart;
use crate::types::OperationCondition;
use crate::types::Position;
use crate::types::PowerupCondition;
use crate::types::ReferenceStatus;
use crate::types::Seconds;
use crate::types::SmartClockMode;
use crate::types::Tfom;
use crate::types::TimeOfDay;
use crate::warning::Warning;

/// How often a group of fields is refreshed.
///
/// The split is a link budget, not a preference.  The status screen is
/// about 1.8 KB, close to a second of wire time at 19200, so it cannot
/// share a one-second tier with anything else.  A tier is further
/// broken into steps, run one per turn, so a slow tier holds the link
/// for one query at a time rather than for its whole pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Tier {
    /// Short scalar queries: mode, figures of merit, interval, EFC and
    /// the hardware register.
    Fast,
    /// The satellite counts, the oscillator readings, the condition
    /// registers, the holdover detail and a Z3817A's reference inputs.
    Medium,
    /// Position, date and counters, which barely move.
    Slow,
}

impl Tier {
    /// Every tier, fastest first.
    pub const ALL: [Tier; 3] = [Tier::Fast, Tier::Medium, Tier::Slow];

    /// Lower case, as the log names things after it: `fast_at`,
    /// `cadence_fast`.
    pub fn name(self) -> &'static str {
        match self {
            Tier::Fast => "fast",
            Tier::Medium => "medium",
            Tier::Slow => "slow",
        }
    }
}

/// Whether a snapshot still describes the receiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Freshness {
    /// Polled successfully.
    Live,
    /// The last poll failed, but the link is still open.
    Stale,
    /// The link is down and reconnection is being attempted.
    Disconnected,
}

/// A receiver's state as last read.
///
/// `Freshness` matters as much as the values.  A monitor that keeps
/// showing the last good numbers after the link drops is worse than one
/// that shows nothing, because the numbers look current.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    /// When this snapshot was last touched.
    pub at: Timestamp,
    /// The `*IDN?` of the receiver these values were read from, joined
    /// as it answered.  `None` until one has been polled.
    ///
    /// Carried with the values rather than looked up when they are
    /// written, because a snapshot can wait in a queue across a swap.
    pub receiver: Option<String>,
    /// Which attachment the values were read under; the default until
    /// one has been polled, and from a daemon that predates it.
    #[serde(default)]
    pub attachment: AttachmentId,
    /// Whether it still describes the receiver.
    pub freshness: Freshness,
    /// When each tier last succeeded.
    pub polled: Polled,

    /// Disciplining mode.
    pub mode: Option<SmartClockMode>,
    /// Time figure of merit.
    pub tfom: Option<Tfom>,
    /// Frequency figure of merit.
    pub ffom: Option<Ffom>,
    /// Interval between the receiver's 1 PPS and GPS.
    pub time_interval: Option<Seconds>,
    /// Oscillator control voltage as a share of range.
    pub efc: Option<EfcPercent>,
    /// Satellites being tracked.
    ///
    /// Read directly rather than scraped from the status screen, which
    /// prints the same number: two short queries cost about 0.16 s,
    /// where the screen costs 1.5 s.
    pub tracking: Option<u32>,
    /// Satellites the almanac predicts are visible.
    ///
    /// The screen's `Not Tracking` is this less [`Snapshot::tracking`],
    /// which is how the two agree on hardware.
    pub visible: Option<u32>,
    /// The hardware condition register.
    pub hardware: Option<HardwareCondition>,
    /// Why the receiver has not left holdover.
    pub holdover_waiting: Option<HoldoverWaitReason>,
    /// The time of day as the receiver reports it, on the scale
    /// [`Snapshot::time_scale`] names.
    ///
    /// On the fast tier because a clock read once a minute and shown as
    /// a clock is a lie for the other fifty-nine seconds.  It is still
    /// as of the poll, not of the moment it is drawn.
    pub time: Option<TimeOfDay>,
    /// The scale [`Snapshot::time`] and the date are on, as the status
    /// screen last read under this attachment printed it: `UTC`, `GPS`,
    /// `LOCAL`, or `LOCL` for its `LOCL GPS`.  `None` until a screen
    /// has been read.
    ///
    /// Kept from the screen rather than asked for: a nonzero
    /// `:PTIMe:TZONe` offsets every time the receiver reports
    /// (097-59551-02, "Applying Local Time Zone Offset"), and the
    /// screen already says so on every read.
    #[serde(default)]
    pub time_scale: Option<String>,

    /// The alarm condition register: which status groups have
    /// something latched, and so what the front panel is showing.
    ///
    /// Read rather than the event registers themselves, because this
    /// one is non-destructive.  Reading an event register clears it,
    /// which clears this, which puts the operator's lamp out; this
    /// watches the same state and leaves it for them.
    pub alarm: Option<AlarmCondition>,
    /// The operation condition register.
    pub operation: Option<OperationCondition>,
    /// The holdover condition register.
    pub holdover_state: Option<HoldoverCondition>,
    /// The powerup condition register.
    pub powerup: Option<PowerupCondition>,

    /// Internal temperature in degrees Celsius.  Undocumented command.
    pub temperature: Option<f64>,
    /// Oven current.  Undocumented command.
    pub oven_current: Option<f64>,
    /// The loop's oscillator-current constant, in EFC counts per unit of
    /// oscillator current, from `:DIAGnostic:ROSCillator:TCOefficient?`:
    /// not a temperature coefficient despite the name (`docs/efc.md`).
    pub oven_tempco: Option<f64>,
    /// EFC as the raw 20-bit DAC code.  Undocumented command.
    pub efc_dac: Option<u32>,

    /// Time in holdover, and whether it is running now.
    pub holdover_duration: Option<HoldoverDuration>,
    /// Predicted 24 hour holdover error.
    pub holdover_predicted: Option<Seconds>,
    /// Error accumulated so far in holdover.
    pub holdover_present: Option<Seconds>,
    /// A Z3817A's time reference inputs.  Absent on other models.
    pub reference: Option<ReferenceStatus>,
    /// The scraped status screen, the only source of per-satellite
    /// elevation, azimuth and signal strength.
    pub screen: Option<Screen>,

    /// Averaged antenna position.
    pub position: Option<Position>,
    /// The receiver's date, with any GPS week rollover recorded rather
    /// than folded in.
    pub date: Option<ReceiverDate>,
    /// Diagnostic log entry count.
    pub log_count: Option<i64>,
    /// How the receiver last started, by the newest restart its
    /// diagnostic log holds, as whoever read the log set it; `None`
    /// when no restart is on record.  Not polled: the daemon's journal
    /// copies the log, and the task stamps each snapshot with what the
    /// journal last found.
    #[serde(default)]
    pub last_start: Option<LastStart>,
    /// What the task polling the receiver warns of, as it stamps each
    /// snapshot; not polled.
    #[serde(default)]
    pub warnings: Vec<Warning>,
}

/// How one tier is faring.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TierState {
    /// When it last succeeded.  `None` before its first poll.
    pub at: Option<Timestamp>,
    /// What went wrong the last time it ran, if it did.
    pub error: Option<String>,
    /// The queries the receiver refused on their own in this tier's
    /// latest pass, so far as it has run.  Each field one fills is
    /// absent; the rest of the pass was read.  Empty from a daemon that
    /// predates it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failed: Vec<FieldFailure>,
}

/// One query the receiver refused while the rest of its step was read.
///
/// A refusal that is not about state -- -113 for a keyword the firmware
/// lists but does not implement -- concerns that query alone.  Failing
/// the step for it voided every field after it in the step, and the
/// tier never completed: a Z3817A refusing the oven current lost its EFC
/// DAC, its condition registers and its holdover detail with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldFailure {
    /// The SCPI that was sent.
    pub scpi: String,
    /// The receiver's error code, when its queue gave one.
    pub code: Option<i32>,
    /// The receiver's own description with a code, as its error queue
    /// quoted it; without one, what went wrong.
    pub message: String,
}

impl fmt::Display for FieldFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.code {
            Some(code) => write!(f, "{}: receiver error {code}: {}", self.scpi, self.message),
            None => write!(f, "{}: {}", self.scpi, self.message),
        }
    }
}

/// How each tier is faring, kept per tier rather than per snapshot.
///
/// A snapshot is built up one tier at a time, so a single timestamp and
/// a single freshness flag describe it badly.  The fast tier succeeding
/// every second re-stamped the whole snapshot `Live` while the status
/// screen underneath it went minutes stale, and after a link drop the
/// first successful fast poll relabeled an hour-old sky as current.
/// Anything that shows or records a field has to be able to ask how old
/// that particular field is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Polled {
    /// The short scalar queries.
    pub fast: TierState,
    /// The status screen and the holdover detail.
    pub medium: TierState,
    /// Position, date and counters.
    pub slow: TierState,
}

impl Polled {
    /// How `tier` is faring.
    pub fn get(&self, tier: Tier) -> &TierState {
        match tier {
            Tier::Fast => &self.fast,
            Tier::Medium => &self.medium,
            Tier::Slow => &self.slow,
        }
    }

    fn get_mut(&mut self, tier: Tier) -> &mut TierState {
        match tier {
            Tier::Fast => &mut self.fast,
            Tier::Medium => &mut self.medium,
            Tier::Slow => &mut self.slow,
        }
    }

    /// Record that `tier` has just succeeded, clearing only its own
    /// error: a tier that works says nothing about one that does not.
    pub fn succeeded(&mut self, tier: Tier, at: Timestamp) {
        let state = self.get_mut(tier);
        state.at = Some(at);
        state.error = None;
    }

    /// Record that `tier` has just failed, leaving the time of its last
    /// success alone, since the values it wrote are still that old.
    pub fn failed(&mut self, tier: Tier, why: &str) {
        self.get_mut(tier).error = Some(why.to_owned());
    }

    /// Start a new pass of `tier`, forgetting the refusals of the last.
    pub fn begin_pass(&mut self, tier: Tier) {
        self.get_mut(tier).failed.clear();
    }

    /// Record a query `tier` read past, refused on its own.
    pub fn field_failed(&mut self, tier: Tier, failure: FieldFailure) {
        self.get_mut(tier).failed.push(failure);
    }

    /// Whether what `tier` last read is too old to call current, by
    /// the rule history is filtered with ([`Cadence::current_window`]).
    ///
    /// A tier that has never read is not stale: it has no values to
    /// mislabel.
    pub fn is_stale(&self, tier: Tier, cadence: &Cadence, now: Timestamp) -> bool {
        self.age(tier, now)
            .is_some_and(|age| age > cadence.current_window(tier))
    }

    /// How long ago `tier` last succeeded, in seconds.
    pub fn age(&self, tier: Tier, now: Timestamp) -> Option<f64> {
        let at = self.get(tier).at?;
        Some((now - at).total(jiff::Unit::Second).unwrap_or(0.0))
    }

    /// The error of the first tier that has one, fastest first, and
    /// failing that the first refused query, with what it sent.
    ///
    /// Not the most recent: tiers are not comparable that way without
    /// stamping each error with its own time, and what a reader wants
    /// from a one-line summary is that something is wrong and roughly
    /// where, which the fastest failing tier answers.  A whole tier
    /// failing outranks one query refused.
    pub fn any_error(&self) -> Option<String> {
        let tiers = || Tier::ALL.into_iter().map(|tier| self.get(tier));
        tiers().find_map(|state| state.error.clone()).or_else(|| {
            tiers()
                .flat_map(|state| state.failed.first())
                .next()
                .map(ToString::to_string)
        })
    }
}

impl Snapshot {
    /// An empty snapshot, before anything has been polled.
    pub fn new(at: Timestamp) -> Self {
        Self {
            at,
            receiver: None,
            attachment: AttachmentId::default(),
            freshness: Freshness::Disconnected,
            polled: Polled::default(),
            mode: None,
            tfom: None,
            ffom: None,
            time_interval: None,
            efc: None,
            tracking: None,
            visible: None,
            hardware: None,
            holdover_waiting: None,
            time: None,
            time_scale: None,
            alarm: None,
            operation: None,
            holdover_state: None,
            powerup: None,
            temperature: None,
            oven_current: None,
            oven_tempco: None,
            efc_dac: None,
            holdover_duration: None,
            holdover_predicted: None,
            holdover_present: None,
            reference: None,
            screen: None,
            position: None,
            date: None,
            log_count: None,
            last_start: None,
            warnings: Vec::new(),
        }
    }

    /// Recompute the whole-snapshot flag from the per-tier state.
    ///
    /// The flag predates `Polled` and used to be whatever the last tier
    /// to run set it to, which contradicted the very thing `Polled` was
    /// added for: with the medium tier failing and the fast tier fine,
    /// it alternated Live and Stale every second, and the `freshness`
    /// column in the log alternated with it.  A snapshot is as current
    /// as its least current part.
    ///
    /// A tier that has never been polled counts against it too.  Only
    /// errors were considered at first, so a snapshot one fast poll old
    /// -- with no sky, no position and no date, because those tiers had
    /// not run yet -- called itself `Live`.  It has no error to report
    /// and it is not current either.
    ///
    /// `Disconnected` is not decided here.  It means the link itself is
    /// gone, which no tier's result can say on its own.
    pub fn settle_freshness(&mut self) {
        let every_tier_current = Tier::ALL.into_iter().all(|tier| {
            self.polled.get(tier).at.is_some() && self.polled.get(tier).error.is_none()
        });
        self.freshness = if every_tier_current {
            Freshness::Live
        } else {
            Freshness::Stale
        };
    }

    /// Whether the oscillator or the receiver is reporting a fault.
    pub fn has_fault(&self) -> bool {
        !self.hardware_faults().is_empty()
    }

    /// The faults the hardware condition register reports, as
    /// [`Snapshot::receiver`]'s model names its bits; read as an
    /// unknown model's until a receiver has been polled.
    pub fn hardware_faults(&self) -> Vec<HardwareFault> {
        self.hardware
            .map(|h| h.faults(&self.model()).collect())
            .unwrap_or_default()
    }

    /// [`Snapshot::receiver`]'s model; empty until a receiver has been
    /// polled.
    pub(crate) fn model(&self) -> String {
        self.receiver
            .as_deref()
            .and_then(|receiver| parse::identity(receiver).ok())
            .map(|identity| identity.model)
            .unwrap_or_default()
    }

    /// Whether the receiver's calendar is behind by whole GPS epochs.
    pub fn has_rollover(&self) -> bool {
        self.date.is_some_and(|d| d.rollover().is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::Freshness;
    use super::HardwareCondition;
    use super::HardwareFault;
    use super::Snapshot;
    use super::Tier;

    #[test]
    fn the_hardware_faults_are_read_as_the_receivers_model_names_them() {
        let mut snapshot = Snapshot::new(jiff::Timestamp::now());
        snapshot.hardware = Some(HardwareCondition::from_bits(1 << 13));
        assert_eq!(
            snapshot.hardware_faults(),
            [HardwareFault::Unnamed(13)],
            "no receiver yet: only the shared bits are named"
        );
        snapshot.receiver = Some("HEWLETT-PACKARD,Z3815A,3800A00000,4010-A".to_owned());
        assert_eq!(
            snapshot.hardware_faults(),
            [HardwareFault::Supply12APositive]
        );
        assert!(snapshot.has_fault());
    }

    #[test]
    fn a_tier_that_has_never_run_is_not_current_either() {
        // One fast poll in, there is no sky, no position and no date.
        // Reporting that as Live because no tier had errored yet told a
        // client the whole reading was current when two thirds of it
        // did not exist.
        let now = jiff::Timestamp::now();
        let mut snapshot = Snapshot::new(now);
        snapshot.polled.succeeded(Tier::Fast, now);
        snapshot.settle_freshness();
        assert_eq!(snapshot.freshness, Freshness::Stale);

        snapshot.polled.succeeded(Tier::Medium, now);
        snapshot.settle_freshness();
        assert_eq!(snapshot.freshness, Freshness::Stale);

        snapshot.polled.succeeded(Tier::Slow, now);
        snapshot.settle_freshness();
        assert_eq!(snapshot.freshness, Freshness::Live);
    }

    #[test]
    fn one_tier_failing_makes_the_whole_snapshot_stale() {
        // The flag used to be whatever the last tier to run set, so a
        // fast tier succeeding every second relabeled a snapshot whose
        // status screen had been failing for minutes as Live, once a
        // second, for as long as it went on.
        let now = jiff::Timestamp::now();
        let mut snapshot = Snapshot::new(now);
        for tier in Tier::ALL {
            snapshot.polled.succeeded(tier, now);
        }
        snapshot.settle_freshness();
        assert_eq!(snapshot.freshness, Freshness::Live);

        snapshot.polled.failed(Tier::Medium, "no status screen");
        snapshot.settle_freshness();
        assert_eq!(snapshot.freshness, Freshness::Stale);

        // The fast tier going round again must not paper over it.
        snapshot.polled.succeeded(Tier::Fast, now);
        snapshot.settle_freshness();
        assert_eq!(snapshot.freshness, Freshness::Stale);

        // Only the tier that was failing can clear it.
        snapshot.polled.succeeded(Tier::Medium, now);
        snapshot.settle_freshness();
        assert_eq!(snapshot.freshness, Freshness::Live);
    }
}
