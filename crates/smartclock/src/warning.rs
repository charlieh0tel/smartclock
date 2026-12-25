//! Warnings worked out from what a receiver says about itself.
//!
//! A receiver restarted at a bad moment can be held in holdover for
//! good (`docs/firmware/58503a-3704-defects.md`, "A restart during
//! `:GPS:REF:ADEL` or `:DIAG:TOFF` holds the loop over" and the entries
//! beside it), and says nothing of it but in answers that contradict
//! each other.  The rule goes by those answers alone, so it asks the
//! receiver nothing new and does not depend on how it got there.

use std::time::Duration;
use std::time::Instant;

use jiff::Timestamp;
use serde::Deserialize;
use serde::Serialize;

use crate::command::CommandId;
use crate::command::Dialect;
use crate::device::dialect_for;
use crate::device::spec_for;
use crate::parse;
use crate::types::HardwareCondition;
use crate::types::HoldoverWaitReason;
use crate::types::Seconds;
use crate::types::SmartClockMode;

/// How long a receiver must be held, unchanged, before it is warned of.
///
/// A setting's own hold ends within two minutes
/// (`crates/smartclock-emu/tests/temporary_holdover.rs`).
pub const HELD_FOR: Duration = Duration::from_secs(10 * 60);

/// A way of being held that lasts for good, or for hours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningKind {
    /// Waiting to recover, and waiting for nothing.
    HeldNoReason,
    /// Waiting on a hardware fault the hardware register does not have.
    HeldHardware,
    /// Waiting with the 1 PPS further from GPS than the limit.
    HeldOffset,
}

impl WarningKind {
    /// Its name in a reading and in the exporter's `kind` label.
    pub fn name(self) -> &'static str {
        match self {
            Self::HeldNoReason => "held_no_reason",
            Self::HeldHardware => "held_hardware",
            Self::HeldOffset => "held_offset",
        }
    }
}

/// What one reading of the receiver says about its being held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// An answer it takes to tell is missing.
    Unknown,
    /// Not held, or held for a reason the receiver names.
    No,
    /// Held, in a way that is a warning once it has lasted.
    Yes(WarningKind),
}

impl Held {
    /// Whether a receiver is held in a way it does not account for, from
    /// its mode, its wait reason and its hardware condition register, read
    /// together.
    ///
    /// `WAIT` is "waiting for external conditions to allow recovery"
    /// (097-59551-02 5-22), and `NONE` "isn't waiting to recover" (5-27):
    /// one of them is not so.  `HARD` is "an internal hardware reason"
    /// (5-27), which the register would name.  `LIM` is an interval past
    /// the limit, which nothing corrects while it waits (5-28).  A manual
    /// holdover's mode is `HOLD`, and a lost antenna's reason `GPS`.
    pub fn read(
        mode: Option<SmartClockMode>,
        waiting: Option<HoldoverWaitReason>,
        hardware: Option<HardwareCondition>,
    ) -> Self {
        match mode {
            None => return Self::Unknown,
            Some(SmartClockMode::Waiting) => {}
            Some(_) => return Self::No,
        }
        match (waiting, hardware.map(HardwareCondition::bits)) {
            (None, _) | (Some(HoldoverWaitReason::Hardware), None) => Self::Unknown,
            (Some(HoldoverWaitReason::None), _) => Self::Yes(WarningKind::HeldNoReason),
            (Some(HoldoverWaitReason::Hardware), Some(0)) => Self::Yes(WarningKind::HeldHardware),
            (Some(HoldoverWaitReason::Limit), _) => Self::Yes(WarningKind::HeldOffset),
            (Some(HoldoverWaitReason::Hardware | HoldoverWaitReason::Gps), _) => Self::No,
        }
    }
}

/// One warning, as it crosses the socket.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Warning {
    /// Which it is, [`WarningKind::name`].  Text rather than the enum,
    /// so that a client reads a kind newer than it is.
    pub kind: String,
    /// What is wrong.
    pub words: String,
    /// What to do about it, naming the commands that clear it as this
    /// receiver spells them.  Nothing here sends one.
    pub advice: String,
    /// When the receiver was first seen so; `None` from a single look.
    #[serde(default)]
    pub since: Option<Timestamp>,
}

impl Warning {
    /// The warning `kind` on the receiver that answers `identity` to
    /// `*IDN?`, its 1 PPS `time_interval` from GPS.
    pub fn new(
        kind: WarningKind,
        identity: &str,
        time_interval: Option<Seconds>,
        since: Option<Timestamp>,
    ) -> Self {
        let (model, firmware) = parse::identity(identity)
            .map(|identity| (identity.model, identity.firmware))
            .unwrap_or_default();
        Self {
            kind: kind.name().to_owned(),
            words: words(kind, time_interval),
            advice: advice(kind, &model, &firmware),
            since,
        }
    }
}

fn words(kind: WarningKind, time_interval: Option<Seconds>) -> String {
    match kind {
        WarningKind::HeldNoReason => {
            "held in holdover, but the receiver gives no reason".to_owned()
        }
        WarningKind::HeldHardware => {
            "held in holdover for a hardware reason the receiver does not name".to_owned()
        }
        WarningKind::HeldOffset => {
            let offset = time_interval.map_or_else(
                || "too far".to_owned(),
                |ti| Seconds::new(ti.as_secs().abs()).to_string(),
            );
            format!("the 1 PPS output is {offset} from GPS and is not being corrected")
        }
    }
}

/// The receivers with `:DIAGnostic:ROSCillator:EFControl:MODE`, by model
/// and, where its images differ, the start of the firmware `*IDN?`
/// gives (`docs/scpi/models.md`).
const EFC_MODE_IMAGES: [(&str, &str); 5] = [
    ("58503A", "3704"),
    ("58503B", ""),
    ("Z3805A", "1.01.03"),
    ("Z3815A", ""),
    ("Z3817A", ""),
];

/// The model whose loop steps a far-off 1 PPS onto GPS only when told to.
const STEPPED_BY_COMMAND_ALONE: &str = "Z3801A";

/// The commands are those that ended each hold on the images in the
/// emulator (`crates/smartclock-emu/tests/held_for_good.rs`).
fn advice(kind: WarningKind, model: &str, firmware: &str) -> String {
    let dialect = dialect_for(model);
    match kind {
        WarningKind::HeldNoReason => {
            let delay = setter(dialect, CommandId::AntennaDelay);
            let mut advice = format!(
                "Send the last antenna delay again ({delay} <seconds>), or power-cycle it."
            );
            let has_mode = EFC_MODE_IMAGES.iter().any(|(its_model, start)| {
                its_model.eq_ignore_ascii_case(model) && firmware.starts_with(start)
            });
            // The mode set to USER and then NORM ends it over a restart
            // too, but not said: a Z3817A writes the EFC of the mode's
            // own, full scale unless set, meanwhile.
            if has_mode {
                // In the table for the 58503A only; every tree that has
                // it has it at the same path.
                let mode = setter(Dialect::Hp58503, CommandId::EfcMode);
                advice.push_str(&format!(
                    "  An EFC mode somebody set holds it too, until {mode} NORM, or once \
                     restarted until a power cycle."
                ));
            }
            advice
        }
        WarningKind::HeldHardware => {
            // The Z3817A surveys nothing, and is not asked to.
            let again = spec_for(dialect, model, CommandId::SurveyOnce).map_or_else(
                || "Power-cycle it.".to_owned(),
                |survey| {
                    format!(
                        "Send the last survey or position setting again (a survey is {}), or \
                         power-cycle it.",
                        survey.scpi
                    )
                },
            );
            format!("{again}  If it comes back, check the GPS 1 PPS.")
        }
        WarningKind::HeldOffset => {
            let ignore = command(dialect, CommandId::HoldoverLimitIgnore);
            let step = command(dialect, CommandId::SyncImmediate);
            // Its recovery fails on the limit it was told to ignore, and
            // once the hours are up moves the 1 PPS 100 ns at a time
            // (docs/firmware/defects-by-model.md, "Z3801A 3543 and
            // Z3805A 3543B").
            if model.eq_ignore_ascii_case(STEPPED_BY_COMMAND_ALONE) {
                return format!(
                    "Send {ignore}, then {step} while it recovers: without the second it \
                     falls back, or takes weeks."
                );
            }
            format!(
                "Send {ignore} to let it recover; if it falls back, send it again, then \
                 {step} while it recovers.  Or wait 7 hours of holdover, unless set \
                 otherwise."
            )
        }
    }
}

/// How `dialect` spells `id`; every tree has those asked for here.
fn command(dialect: Dialect, id: CommandId) -> &'static str {
    dialect.spec(id).map_or("", |spec| spec.scpi)
}

/// How `dialect` spells the setting that `query` reads.
fn setter(dialect: Dialect, query: CommandId) -> &'static str {
    command(dialect, query).trim_end_matches('?')
}

/// How a hold changed with one reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    /// It has lasted long enough to warn of, since then.
    Started(WarningKind, Timestamp),
    /// It is over.
    Ended(WarningKind),
}

/// The hold a [`Watch`] is timing.
#[derive(Debug, Clone, Copy)]
struct Hold {
    kind: WarningKind,
    /// When it was first read.
    first: Instant,
    /// The host's time of `first`, once it has lasted long enough to
    /// warn of.
    warned: Option<Timestamp>,
}

/// Times one attachment's hold, by the host's monotonic clock: a
/// restart resets the receiver's own holdover time, and the host's
/// calendar can step.
#[derive(Debug)]
pub(crate) struct Watch {
    /// How long a hold must last.
    held_for: Duration,
    hold: Option<Hold>,
}

impl Watch {
    pub(crate) fn new(held_for: Duration) -> Self {
        Self {
            held_for,
            hold: None,
        }
    }

    /// Take one reading, `at` on the host's calendar and `now` on its
    /// monotonic clock.  One that does not say leaves things as they
    /// were, as a poll that fails does by never getting here.
    pub(crate) fn observe(&mut self, held: Held, now: Instant, at: Timestamp) -> Option<Change> {
        let kind = match held {
            Held::Unknown => return None,
            Held::No => None,
            Held::Yes(kind) => Some(kind),
        };
        let before = self.hold;
        if before.map(|hold| hold.kind) != kind {
            self.hold = kind.map(|kind| Hold {
                kind,
                first: now,
                warned: None,
            });
            return before
                .filter(|hold| hold.warned.is_some())
                .map(|hold| Change::Ended(hold.kind));
        }
        let hold = self.hold.as_mut()?;
        let lasted = now.saturating_duration_since(hold.first);
        if hold.warned.is_some() || lasted < self.held_for {
            return None;
        }
        let since = at - lasted;
        hold.warned = Some(since);
        Some(Change::Started(hold.kind, since))
    }

    /// The hold being warned of, and since when.
    pub(crate) fn warned(&self) -> Option<(WarningKind, Timestamp)> {
        let hold = self.hold?;
        Some((hold.kind, hold.warned?))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;
    use std::time::Instant;

    use jiff::Timestamp;

    use super::Change;
    use super::HELD_FOR;
    use super::Held;
    use super::Warning;
    use super::WarningKind;
    use super::Watch;
    use crate::types::HardwareCondition;
    use crate::types::HoldoverWaitReason;
    use crate::types::Seconds;
    use crate::types::SmartClockMode;

    /// A second, the fast tier's period.
    const POLL: Duration = Duration::from_secs(1);

    /// One state a receiver was run into, by its answers.
    struct Case {
        name: &'static str,
        mode: &'static str,
        waiting: &'static str,
        hardware: u16,
        /// What it is warned of, if anything.
        warned: Option<WarningKind>,
    }

    const fn case(
        name: &'static str,
        mode: &'static str,
        waiting: &'static str,
        hardware: u16,
        warned: Option<WarningKind>,
    ) -> Case {
        Case {
            name,
            mode,
            waiting,
            hardware,
            warned,
        }
    }

    /// GPS 1 PPS failure, hardware bit 8.
    const GPS_1PPS: u16 = 1 << 8;
    /// GPS receiver failure, hardware bit 9.
    const GPS_FAILURE: u16 = 1 << 9;

    /// Each state HP's images were run into in the emulator, but the
    /// ones no answer of these three gives away, which stay silent.
    const RUN: [Case; 17] = [
        case(
            "antenna delay cut short by a restart",
            "WAIT",
            "NONE",
            0,
            Some(WarningKind::HeldNoReason),
        ),
        case(
            "EFC mode USER",
            "WAIT",
            "NONE",
            0,
            Some(WarningKind::HeldNoReason),
        ),
        case(
            "survey cut short by a restart",
            "WAIT",
            "HARD",
            0,
            Some(WarningKind::HeldHardware),
        ),
        case(
            "GPS 1 PPS off over a restart, then back",
            "WAIT",
            "LIM",
            0,
            Some(WarningKind::HeldOffset),
        ),
        case(
            "GPS 1 PPS still off, not reported",
            "WAIT",
            "HARD",
            0,
            Some(WarningKind::HeldHardware),
        ),
        case(
            "GPS 1 PPS still off, reported",
            "WAIT",
            "HARD",
            GPS_1PPS,
            None,
        ),
        case("GPS engine silent, 3704", "WAIT", "GPS", 0, None),
        case("GPS engine silent, 3752", "LOCK", "NONE", 0, None),
        case(
            "GPS engine silent, raised again",
            "WAIT",
            "GPS",
            GPS_FAILURE,
            None,
        ),
        case("restart 13 s after power-on", "POW", "NONE", 0, None),
        case("self-test failed, restart", "LOCK", "NONE", 0, None),
        case("plain restart, locked again", "LOCK", "NONE", 0, None),
        case("plain restart, recovering", "REC", "NONE", 0, None),
        case("antenna off, restart", "WAIT", "GPS", 0, None),
        case("no antenna since power-on", "POW", "NONE", 0, None),
        case("manual hold, restart", "HOLD", "NONE", 0, None),
        case("a start-up mode", "OTH", "NONE", 0, None),
    ];

    fn read(case: &Case) -> Held {
        Held::read(
            SmartClockMode::parse(case.mode),
            HoldoverWaitReason::parse(case.waiting),
            Some(HardwareCondition::from_bits(case.hardware)),
        )
    }

    #[test]
    fn each_state_run_is_warned_of_at_ten_minutes_or_never() {
        for case in &RUN {
            let mut watch = Watch::new(HELD_FOR);
            let (start, at) = (Instant::now(), Timestamp::UNIX_EPOCH);
            let mut change = |after: Duration| {
                let change = watch.observe(read(case), start + after, at + after);
                (change, watch.warned())
            };
            assert_eq!(change(Duration::ZERO), (None, None), "{}", case.name);
            assert_eq!(change(HELD_FOR - POLL), (None, None), "{}", case.name);
            let warned = case.warned.map(|kind| (kind, at));
            assert_eq!(
                change(HELD_FOR),
                (
                    warned.map(|(kind, since)| Change::Started(kind, since)),
                    warned
                ),
                "{}",
                case.name
            );
            assert_eq!(change(HELD_FOR + POLL), (None, warned), "{}", case.name);
        }
    }

    const HOLD: Held = Held::Yes(WarningKind::HeldNoReason);

    #[test]
    fn a_reading_that_does_not_say_neither_starts_nor_ends_one() {
        let mut watch = Watch::new(HELD_FOR);
        let (start, at) = (Instant::now(), Timestamp::UNIX_EPOCH);
        assert_eq!(watch.observe(HOLD, start, at), None);
        assert_eq!(watch.observe(Held::Unknown, start + HELD_FOR, at), None);
        assert_eq!(watch.warned(), None);
        assert!(matches!(
            watch.observe(HOLD, start + HELD_FOR, at),
            Some(Change::Started(..))
        ));
        assert_eq!(watch.observe(Held::Unknown, start + HELD_FOR * 2, at), None);
        assert!(watch.warned().is_some());
        assert_eq!(
            watch.observe(Held::No, start + HELD_FOR * 2, at),
            Some(Change::Ended(WarningKind::HeldNoReason))
        );
        assert_eq!(watch.warned(), None);
    }

    #[test]
    fn a_change_of_reason_starts_the_time_again() {
        let mut watch = Watch::new(HELD_FOR);
        let (start, at) = (Instant::now(), Timestamp::UNIX_EPOCH);
        let offset = Held::Yes(WarningKind::HeldOffset);
        assert_eq!(watch.observe(HOLD, start, at), None);
        assert_eq!(watch.observe(offset, start + HELD_FOR, at), None);
        assert_eq!(watch.warned(), None);
        assert_eq!(watch.observe(offset, start + HELD_FOR * 2 - POLL, at), None);
        assert!(watch.observe(offset, start + HELD_FOR * 2, at).is_some());
    }

    #[test]
    fn an_answer_that_is_missing_is_unknown_only_where_it_matters() {
        let waiting = Some(SmartClockMode::Waiting);
        let healthy = Some(HardwareCondition::from_bits(0));
        assert_eq!(Held::read(None, None, None), Held::Unknown);
        assert_eq!(Held::read(waiting, None, healthy), Held::Unknown);
        let hardware = Some(HoldoverWaitReason::Hardware);
        assert_eq!(Held::read(waiting, hardware, None), Held::Unknown);
        assert_eq!(
            Held::read(waiting, Some(HoldoverWaitReason::None), None),
            HOLD
        );
        assert_eq!(
            Held::read(Some(SmartClockMode::Locked), None, None),
            Held::No
        );
    }

    #[test]
    fn the_offset_is_said_without_its_sign_or_not_at_all() {
        let words = |ti: Option<f64>| {
            Warning::new(WarningKind::HeldOffset, "", ti.map(Seconds::new), None).words
        };
        assert_eq!(
            words(Some(-6.2e-2)),
            "the 1 PPS output is 62.0 ms from GPS and is not being corrected"
        );
        assert_eq!(
            words(None),
            "the 1 PPS output is too far from GPS and is not being corrected"
        );
    }

    /// The production images: what each answers to `*IDN?`, less the
    /// serial number, and the listing of its command tree in
    /// `docs/scpi`.
    const IMAGES: [(&str, &str, &str); 8] = [
        ("58503A", "3704-C", "58503a-3704"),
        ("58503B", "1.01.04-D", "58503b-1.01.04"),
        ("Z3801A", "3543-A", "z3801a-3543"),
        ("Z3805A", "3543B-A", "z3805a-3543b"),
        ("Z3805A", "1.01.03-A", "z3805a-1.01.03"),
        ("Z3815A", "U-4010.0-A", "z3815a-4010"),
        ("Z3816A", "4001-A", "z3816a-4001"),
        ("Z3817A", "3752-A", "z3817a-3752"),
    ];

    /// The commands `advice` names, each up to its argument.
    fn commands(advice: &str) -> Vec<&str> {
        advice
            .split([' ', '(', ')', ','])
            .filter(|word| word.starts_with(':'))
            .collect()
    }

    /// `path` with each keyword in its short form, its capitals.
    fn short(path: &str) -> String {
        path.replace(|c: char| c.is_ascii_lowercase(), "")
    }

    /// The listing's paths with a setter in their short forms, each
    /// keyword that may be left out written in but `:SOURce`.
    fn settable(listing: &str) -> Vec<String> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/scpi")
            .join(format!("{listing}.txt"));
        std::fs::read_to_string(path)
            .expect("the listing")
            .lines()
            .filter_map(|line| line.strip_suffix(" (set)"))
            .map(|path| {
                short(path.trim_end_matches('?').trim_start_matches("[:SOURce]"))
                    .replace(['[', ']'], "")
            })
            .collect()
    }

    #[test]
    fn every_command_named_can_be_sent_to_the_image_it_is_named_to() {
        for (model, firmware, listing) in IMAGES {
            let identity = format!("HEWLETT-PACKARD,{model},0000A00000,{firmware}");
            let settable = settable(listing);
            let advice = |kind| Warning::new(kind, &identity, None, None).advice;
            for (kind, least) in [
                (WarningKind::HeldNoReason, 1),
                (WarningKind::HeldHardware, usize::from(model != "Z3817A")),
                (WarningKind::HeldOffset, 2),
            ] {
                let advice = advice(kind);
                let named = commands(&advice);
                assert!(named.len() >= least, "{listing}: {advice}");
                for command in named {
                    assert!(
                        settable.contains(&short(command)),
                        "{listing} has no setter {command}"
                    );
                }
            }
            let has_mode = settable.contains(&":DIAG:ROSC:EFC:MODE".to_owned());
            assert_eq!(
                advice(WarningKind::HeldNoReason).contains("EFControl:MODE NORM"),
                has_mode,
                "{listing}"
            );
        }
    }

    #[test]
    fn a_z3801a_far_from_gps_is_not_told_to_wait() {
        let advice = |identity| Warning::new(WarningKind::HeldOffset, identity, None, None).advice;
        let z3801 = advice("HEWLETT-PACKARD,Z3801A,0000A00000,3543-A");
        assert!(z3801.contains(":SYNChronization:IMMediate"), "{z3801}");
        assert!(!z3801.contains("wait"), "{z3801}");
        let z3805 = advice("HEWLETT-PACKARD,Z3805A,0000A00000,3543B-A");
        assert!(z3805.contains("wait 7 hours"), "{z3805}");
    }

    #[test]
    fn the_commands_are_spelled_as_the_receivers_own_manual_has_them() {
        let advice = |identity, kind| Warning::new(kind, identity, None, None).advice;
        let hp = "HEWLETT-PACKARD,58503A,0000A00000,3704-C";
        let z3801 = "HEWLETT-PACKARD,Z3801A,0000A00000,3543-A";
        for (identity, kind, command) in [
            (
                hp,
                WarningKind::HeldNoReason,
                ":GPS:REFerence:ADELay <seconds>",
            ),
            (
                hp,
                WarningKind::HeldHardware,
                ":GPS:POSition:SURVey:STATe ONCE",
            ),
            (
                hp,
                WarningKind::HeldOffset,
                ":SYNChronization:HOLDover:RECovery:LIMit:IGNore",
            ),
            (
                z3801,
                WarningKind::HeldNoReason,
                ":PTIMe:GPSystem:ADELay <seconds>",
            ),
            (
                z3801,
                WarningKind::HeldHardware,
                ":PTIMe:GPSystem:POSition:SURVey:STATe ONCE",
            ),
            (
                z3801,
                WarningKind::HeldOffset,
                ":ROSCillator:HOLDover:RECovery:LIMit:IGNore",
            ),
        ] {
            let advice = advice(identity, kind);
            assert!(advice.contains(command), "{advice}");
        }
    }
}
