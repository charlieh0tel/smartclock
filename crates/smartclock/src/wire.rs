//! The reading as it crosses the socket.
//!
//! Deliberately not [`Snapshot`] itself.  Serializing the internal type
//! made the wire format track every rename inside the library, so a
//! refactor nobody thought of as a protocol change would quietly break
//! every client.  Converting into this type means such a rename is a
//! compile error in [`Reading::from`] instead, and the two can move
//! independently.
//!
//! Field names carry their units where the internal type left them
//! implicit, since a client reading JSON has no type to consult.

use jiff::Timestamp;
use jiff::civil::Date;
use serde::Deserialize;
use serde::Serialize;

use crate::rollover::ReceiverDate;
use crate::screen::Screen;
use crate::snapshot::Freshness;
use crate::snapshot::Polled;
use crate::snapshot::Snapshot;
use crate::task::AttachmentId;
use crate::types::AlarmCondition;
use crate::types::EfcPercent;
use crate::types::Ffom;
use crate::types::HardwareCondition;
use crate::types::HoldoverCondition;
use crate::types::HoldoverWaitReason;
use crate::types::LastStart;
use crate::types::OperationCondition;
use crate::types::Position;
use crate::types::PowerupCondition;
use crate::types::ReferenceStatus;
use crate::types::SmartClockMode;
use crate::types::Tfom;
use crate::types::TimeOfDay;
use crate::warning::Warning;

/// One reading of a receiver, as clients see it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    /// When the reading was taken.
    pub at: Timestamp,
    /// Which attachment it was read under.  A change means the daemon
    /// has a new connection to its receiver, perhaps to another unit.
    #[serde(default)]
    pub attachment: AttachmentId,
    /// Whether it still describes the receiver.
    pub freshness: Freshness,

    /// Disciplining mode.
    pub mode: Option<SmartClockMode>,
    /// Time figure of merit.
    pub tfom: Option<Tfom>,
    /// Frequency figure of merit.
    pub ffom: Option<Ffom>,
    /// 1 PPS against GPS, in nanoseconds.
    pub time_interval_ns: Option<f64>,
    /// Oscillator control voltage, percent of range.
    pub efc: Option<EfcPercent>,
    /// Oscillator control voltage, raw 20-bit value.
    pub efc_raw: Option<u32>,
    /// Satellites being tracked.
    pub tracking: Option<u32>,
    /// Satellites the almanac predicts are visible.
    pub visible: Option<u32>,
    /// Internal temperature, degrees Celsius.
    pub temperature_c: Option<f64>,
    /// Oven current, as the receiver reports it.
    pub oven_current: Option<f64>,
    /// The loop's oscillator-current constant, EFC counts per unit of
    /// oscillator current; not a temperature coefficient despite its
    /// command's name (`docs/efc.md`).
    pub oven_tempco: Option<f64>,
    /// Hardware condition register.
    pub hardware: Option<HardwareCondition>,
    /// The faults that register names, decoded.
    ///
    /// Decoded here rather than left to each client: the register is
    /// the field that says the oscillator has railed, and a client
    /// showing it as "hardware 192" has told the reader nothing.  The
    /// bit table belongs with the receiver, not copied into every
    /// program that displays it.
    pub hardware_faults: Vec<String>,
    /// Why the receiver has not left holdover.
    pub holdover_waiting: Option<HoldoverWaitReason>,

    /// The alarm condition register, raw.
    ///
    /// Carried whole, unlike the other registers, because this is the
    /// one a client is most likely to want to reason about itself: it
    /// is what the front-panel lamp is showing.
    pub alarm: Option<AlarmCondition>,
    /// Which status groups have something latched, named.
    pub alarm_summary: Vec<String>,
    /// Whether the receiver has anything latched at all.
    pub alarming: Option<bool>,
    /// The questionable summary: the receiver reset its clock to match
    /// the satellites, or the user-reported bit is set.
    ///
    /// The questionable group holds only Time Reset and a bit no one
    /// here sets, so while that bit is unused the summary is Time
    /// Reset (097-59551-02 5-40).  A step in the time
    /// output invalidates every interval measurement across it.
    pub time_reset: Option<bool>,

    /// Locked to GPS, from the operation condition register.
    ///
    /// The condition registers are decoded here and their raw words are
    /// not sent: a bit position is only meaningful against the manual,
    /// and a client showing "operation 90" has said nothing.  The words
    /// themselves are kept in the log, where a later reader can go back
    /// to them if a bit turns out to have been misread.
    pub locked: Option<bool>,
    /// Holding a surveyed position rather than surveying.
    ///
    /// This and the power-up flags are `None` when their bit is clear
    /// and the last start on record is warm, as well as when the
    /// register has not been read: the firmware does not raise them
    /// again after a warm start ([`LastStart::flag`]).  A Z3817A's clear
    /// position hold is always `None`
    /// ([`OperationCondition::position_held`]).
    pub position_hold: Option<bool>,
    /// The GPS 1 PPS is fit to discipline against.
    pub reference_valid: Option<bool>,
    /// The receiver's diagnostic log is near the point where it stops
    /// recording.
    pub log_almost_full: Option<bool>,
    /// Coming out of holdover.
    pub holdover_recovering: Option<bool>,
    /// Holdover has run past its configured threshold.
    pub holdover_exceeding_threshold: Option<bool>,
    /// A satellite has been tracked since powerup.
    pub first_satellite_tracked: Option<bool>,
    /// The oscillator oven has warmed up since powerup.
    pub oven_warm: Option<bool>,
    /// The date and time were set at the first lock after powerup.
    pub date_time_valid: Option<bool>,
    /// How the receiver last started, by its diagnostic log; absent
    /// when no restart is on record, and from a daemon that predates it.
    #[serde(default)]
    pub last_start: Option<LastStart>,
    /// Whether it is in holdover now.
    pub holdover_active: Option<bool>,
    /// Time spent in holdover, in seconds.
    pub holdover_seconds: Option<f64>,
    /// Predicted 24 hour holdover error, in seconds.
    pub holdover_predicted_s: Option<f64>,
    /// Error accumulated so far in holdover, in seconds.
    pub holdover_present_s: Option<f64>,
    /// A Z3817A's time reference inputs; absent from other models and
    /// from a daemon that predates it.
    #[serde(default)]
    pub reference: Option<ReferenceStatus>,

    /// Antenna position.
    pub position: Option<Position>,
    /// The receiver's date exactly as it reported it, with any
    /// rollover recorded beside it.
    pub date: Option<ReceiverDate>,
    /// That date with the rollover applied.
    ///
    /// Computed here rather than left to each client, for the reason
    /// the fault list is: it is arithmetic over a constant the receiver
    /// does not know, and every client repeating it is every client
    /// getting a chance to repeat it differently.  Equal to `date.raw`
    /// on a receiver whose calendar is right.
    pub date_corrected: Option<Date>,
    /// The receiver's time of day as it reports it, as of the last
    /// fast poll, on the scale `time_scale` names.
    pub time: Option<TimeOfDay>,
    /// The scale `time` and `date` are on, as the status screen last
    /// printed it: `UTC`, `GPS`, `LOCAL`, or `LOCL` for `LOCL GPS`.
    /// Absent until the daemon has read a screen, and from a daemon
    /// that predates it.
    #[serde(default)]
    pub time_scale: Option<String>,
    /// Diagnostic log entry count.
    pub log_count: Option<i64>,
    /// The scraped status screen, the only source of per-satellite
    /// elevation, azimuth and signal strength.
    pub screen: Option<Screen>,
    /// What the daemon warns of; absent when there is nothing, and from
    /// a daemon that predates it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<Warning>,

    /// How old each group of fields is, and what went wrong with it.
    ///
    /// Carried over the wire because a client cannot otherwise tell a
    /// reading taken a second ago from one taken before the last
    /// outage: they arrive in the same message under the same
    /// timestamp.
    pub polled: Polled,
}

impl From<&Snapshot> for Reading {
    fn from(s: &Snapshot) -> Self {
        Self {
            at: s.at,
            attachment: s.attachment,
            freshness: s.freshness,
            mode: s.mode,
            tfom: s.tfom,
            ffom: s.ffom,
            time_interval_ns: s.time_interval.map(|v| v.as_nanos()),
            efc: s.efc,
            efc_raw: s.efc_dac,
            temperature_c: s.temperature,
            oven_current: s.oven_current,
            oven_tempco: s.oven_tempco,
            hardware: s.hardware,
            hardware_faults: s
                .hardware_faults()
                .into_iter()
                .map(|f| f.describe().into_owned())
                .collect(),
            holdover_waiting: s.holdover_waiting,
            alarm: s.alarm,
            alarm_summary: s
                .alarm
                .map(|a| a.named_bits().into_iter().map(str::to_owned).collect())
                .unwrap_or_default(),
            alarming: s.alarm.map(|a| !a.is_clear()),
            time_reset: s.alarm.map(AlarmCondition::questionable),
            locked: s.operation.map(OperationCondition::locked),
            position_hold: s
                .operation
                .and_then(|op| op.position_held(&s.model(), s.last_start)),
            reference_valid: s.operation.map(OperationCondition::reference_valid),
            log_almost_full: s.operation.map(OperationCondition::log_almost_full),
            holdover_recovering: s.holdover_state.map(HoldoverCondition::recovering),
            holdover_exceeding_threshold: s
                .holdover_state
                .map(HoldoverCondition::exceeding_threshold),
            first_satellite_tracked: powerup_flag(s, PowerupCondition::first_satellite_tracked),
            oven_warm: powerup_flag(s, PowerupCondition::oven_warm),
            date_time_valid: powerup_flag(s, PowerupCondition::date_time_valid),
            last_start: s.last_start,
            holdover_active: s.holdover_duration.map(|h| h.active),
            holdover_seconds: s.holdover_duration.map(|h| h.elapsed.as_secs()),
            holdover_predicted_s: s.holdover_predicted.map(|v| v.as_secs()),
            holdover_present_s: s.holdover_present.map(|v| v.as_secs()),
            reference: s.reference,
            position: s.position,
            date: s.date,
            date_corrected: s.date.map(|d| d.corrected()),
            time: s.time,
            time_scale: s.time_scale.clone(),
            log_count: s.log_count,
            tracking: s.tracking,
            visible: s.visible,
            screen: s.screen.clone(),
            warnings: s.warnings.clone(),
            polled: s.polled.clone(),
        }
    }
}

/// One of the power-up register's flags, unknown when clear after a warm
/// start ([`LastStart::flag`]).
fn powerup_flag(s: &Snapshot, bit: fn(PowerupCondition) -> bool) -> Option<bool> {
    s.powerup
        .and_then(|up| LastStart::flag(s.last_start, bit(up)))
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;

    use super::Reading;
    use crate::snapshot::Snapshot;
    use crate::types::LastStart;
    use crate::types::OperationCondition;
    use crate::types::PowerupCondition;

    /// Locked and reference valid, bits 1 and 4.
    const LOCKED_VALID: u16 = 0b1_0010;
    /// Locked, position hold and reference valid, bits 1, 3 and 4.
    const LOCKED_HELD_VALID: u16 = 0b1_1010;
    /// All three power-up flags.
    const POWERED_UP: u16 = 0b111;

    fn reading(operation: u16, powerup: u16, last_start: Option<LastStart>) -> Reading {
        let mut snapshot = Snapshot::new(Timestamp::UNIX_EPOCH);
        snapshot.operation = Some(OperationCondition::from_bits(operation));
        snapshot.powerup = Some(PowerupCondition::from_bits(powerup));
        snapshot.last_start = last_start;
        Reading::from(&snapshot)
    }

    #[test]
    fn after_a_warm_start_the_clear_flags_are_unknown_and_the_rest_decoded() {
        let r = reading(LOCKED_VALID, 0, Some(LastStart::Warm));
        assert_eq!(r.locked, Some(true));
        assert_eq!(r.reference_valid, Some(true));
        assert_eq!(r.log_almost_full, Some(false));
        assert_eq!(r.position_hold, None);
        assert_eq!(r.first_satellite_tracked, None);
        assert_eq!(r.oven_warm, None);
        assert_eq!(r.date_time_valid, None);
        assert_eq!(r.last_start, Some(LastStart::Warm));
    }

    #[test]
    fn set_flags_are_believed_after_a_warm_start() {
        let r = reading(LOCKED_HELD_VALID, POWERED_UP, Some(LastStart::Warm));
        assert_eq!(r.position_hold, Some(true));
        assert_eq!(r.first_satellite_tracked, Some(true));
        assert_eq!(r.oven_warm, Some(true));
        assert_eq!(r.date_time_valid, Some(true));
    }

    #[test]
    fn a_z3817as_clear_position_hold_is_unknown_and_its_set_one_believed() {
        let held = |operation, model| {
            let mut snapshot = Snapshot::new(Timestamp::UNIX_EPOCH);
            snapshot.receiver = Some(format!("HEWLETT-PACKARD,{model},3800A00000,0000-A"));
            snapshot.operation = Some(OperationCondition::from_bits(operation));
            snapshot.last_start = Some(LastStart::Cold);
            Reading::from(&snapshot).position_hold
        };
        assert_eq!(held(LOCKED_VALID, "Z3817A"), None);
        assert_eq!(held(LOCKED_HELD_VALID, "Z3817A"), Some(true));
        assert_eq!(held(LOCKED_VALID, "Z3816A"), Some(false));
    }

    #[test]
    fn clear_flags_are_clear_without_a_warm_start() {
        for last_start in [None, Some(LastStart::Cold)] {
            let r = reading(LOCKED_VALID, 0, last_start);
            assert_eq!(r.position_hold, Some(false));
            assert_eq!(r.oven_warm, Some(false));
        }
    }

    #[test]
    fn an_unread_register_stays_absent() {
        let mut snapshot = Snapshot::new(Timestamp::UNIX_EPOCH);
        snapshot.last_start = Some(LastStart::Cold);
        let r = Reading::from(&snapshot);
        assert_eq!(r.position_hold, None);
        assert_eq!(r.oven_warm, None);
    }

    #[test]
    fn a_warning_newer_than_the_client_is_read_and_none_is_left_out() {
        let healthy = serde_json::to_value(reading(LOCKED_VALID, 0, None)).expect("serialized");
        assert_eq!(healthy.get("warnings"), None);
        let r: Reading = serde_json::from_value(healthy.clone()).expect("parsed");
        assert_eq!(r.warnings, []);

        let mut value = healthy;
        value.as_object_mut().expect("an object").insert(
            "warnings".to_owned(),
            serde_json::json!([{ "kind": "not_known_here", "words": "w", "advice": "a" }]),
        );
        let r: Reading = serde_json::from_value(value).expect("parsed");
        assert_eq!(r.warnings[0].kind, "not_known_here");
        assert_eq!(r.warnings[0].since, None);
    }

    #[test]
    fn a_reading_from_a_daemon_without_the_start_still_parses() {
        let mut value = serde_json::to_value(reading(LOCKED_VALID, 0, None)).expect("serialized");
        value
            .as_object_mut()
            .expect("an object")
            .remove("last_start");
        let r: Reading = serde_json::from_value(value).expect("parsed");
        assert_eq!(r.last_start, None);
    }
}
