//! The settings the simulated receiver keeps, as its set commands leave
//! them and its queries answer them.

use std::collections::BTreeSet;

use smartclock::command::CommandId;
use smartclock::types::Framing;

/// Where the simulated receiver holds and reports itself: 45 N, 100 W,
/// 50 m, in the 58503A's answer to `:GPS:POSition?`.
pub const SIMULATED_POSITION: &str = "N,+45,+0,+0.00000E+000,W,+100,+0,+0.00000E+000,+5.00000E+001";

/// The position the 58503A 3704 holds by default, its NV register's
/// zeros (`nv_restore`, `third_party/firmware/rewritten/58503a-3704/nv.c`).
const DEFAULT_POSITION: &str = "N,+0,+0,+0.00000E+000,E,+0,+0,+0.00000E+000,+0.00000E+000";

/// The highest PRN the ignore and include lists take, 097-59551-02 5-14.
const LAST_PRN: i64 = 32;

/// The longest the time zone's hours and minutes go either way,
/// 097-59551-02 5-60.
const ZONE_HOURS: i64 = 12;
const ZONE_MINUTES: i64 = 59;

/// The highest elevation mask, 097-59551-02 5-13.
const HIGHEST_MASK: i64 = 89;

/// The five status groups' 16-bit registers of one kind: enables, or
/// positive or negative transition filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Masks {
    /// `:STATus:OPERation`'s.
    pub operation: u16,
    /// `:STATus:QUEStionable`'s.
    pub questionable: u16,
    /// `:STATus:OPERation:HARDware`'s.
    pub hardware: u16,
    /// `:STATus:OPERation:HOLDover`'s.
    pub holdover: u16,
    /// `:STATus:OPERation:POWerup`'s.
    pub powerup: u16,
}

/// The settings a 58503A keeps in its NV register that the simulator
/// models.  [`Settings::default`] is the 58503A 3704's own defaults,
/// what a firmware of another revision leaves (`nv_restore`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// Degrees.
    pub elevation_mask: i64,
    /// The antenna delay as the receiver answers it, seconds.
    pub antenna_delay: String,
    /// Seconds.
    pub holdover_threshold: i64,
    /// Hours and minutes from UTC.
    pub time_zone: (i64, i64),
    /// Whether it surveys at power-up.
    pub survey_at_powerup: bool,
    /// `F1` or `F2`.
    pub timecode_format: String,
    /// PRNs not tracked.
    pub ignored: BTreeSet<i64>,
    /// Whether it is in position hold, rather than surveying.
    pub holding: bool,
    /// The last position held, as `:GPS:POSition:HOLD:LAST?` answers it:
    /// the last one set, taken or refused.
    pub last_held: String,
    /// The position the GPS engine holds, as `:GPS:POSition:ACTual?`
    /// answers it in position hold.
    pub engine_held: String,
    /// `*ESE`.
    pub event_enable: u16,
    /// `*SRE`.
    pub alarm_enable: u16,
    /// `:STATus ... ENABle`.
    pub enable: Masks,
    /// `:STATus ... PTRansition`.
    pub positive: Masks,
    /// `:STATus ... NTRansition`.
    pub negative: Masks,
    /// Port 1's bits per second, which the 58503A keeps in its parameter
    /// record, not its NV register (`save_parameter_record`); its pacing
    /// and duplex answer as the bench 58503A's do
    /// (docs/sessions/58503a-3704-probe-03.txt).
    pub baud: u32,
    /// Port 1's framing, kept with its rate: `:PARity?` answers `NONE`
    /// for 8N1 and `ODD` for 7O1 (097-59551-02 5-84), and `:BITS?` and
    /// `:SBITs?` its data and stop bits (5-81, 5-84).
    pub framing: Framing,
}

impl Default for Settings {
    /// `nv_restore`'s defaults: surveying, the alarm on the questionable
    /// and operation summaries.
    fn default() -> Self {
        Self {
            elevation_mask: 10,
            antenna_delay: "+0.00000E+000".to_owned(),
            holdover_threshold: 86_400,
            time_zone: (0, 0),
            survey_at_powerup: true,
            timecode_format: "F2".to_owned(),
            ignored: BTreeSet::new(),
            holding: false,
            last_held: DEFAULT_POSITION.to_owned(),
            engine_held: DEFAULT_POSITION.to_owned(),
            event_enable: 0,
            alarm_enable: 0x88,
            enable: Masks {
                operation: 0x24,
                questionable: 0x3,
                hardware: 0x1fdf,
                holdover: 0x8,
                powerup: 0x7,
            },
            positive: Masks {
                operation: 0x7f,
                questionable: 0x2,
                hardware: 0x13df,
                holdover: 0xf,
                powerup: 0x7,
            },
            negative: Masks {
                operation: 0,
                questionable: 0,
                hardware: 0,
                holdover: 0,
                powerup: 0,
            },
            baud: 19_200,
            framing: Framing::EightNone,
        }
    }
}

impl Settings {
    /// A unit that has surveyed and holds [`SIMULATED_POSITION`].
    pub fn holding() -> Self {
        Self {
            holding: true,
            last_held: SIMULATED_POSITION.to_owned(),
            engine_held: SIMULATED_POSITION.to_owned(),
            ..Self::default()
        }
    }

    /// Refuse the position `argument` as an Oncore engine does while it
    /// holds one: the firmware keeps the value all the same, so that
    /// only the engine still has the old one
    /// (docs/firmware/58503a-3704-defects.md, "A refused GPS setting is
    /// stored and saved all the same").  Whether it was refused: not
    /// while surveying, nor for an argument that is no position.
    pub(crate) fn position_refused(&mut self, argument: &str) -> bool {
        match position(argument) {
            Some(refused) if self.holding => {
                self.last_held = refused;
                true
            }
            _ => false,
        }
    }

    /// The answer to the query `id`, if it is one of these settings'.
    pub(crate) fn answer(&self, id: CommandId) -> Option<String> {
        let mask = |value: u16| format!("{value:+}");
        Some(match id {
            CommandId::ElevationMask => format!("{:+}", self.elevation_mask),
            CommandId::AntennaDelay => self.antenna_delay.clone(),
            CommandId::HoldoverThresh => format!("{:+}", self.holdover_threshold),
            CommandId::Tzone => format!("{:+},{:+}", self.time_zone.0, self.time_zone.1),
            CommandId::SurveyPowerup => u8::from(self.survey_at_powerup).to_string(),
            CommandId::TimecodeFormat => self.timecode_format.clone(),
            CommandId::SatIgnore if self.ignored.is_empty() => "+0".to_owned(),
            CommandId::SatIgnore => prns(&self.ignored),
            CommandId::SatInclude => prns(
                &(1..=LAST_PRN)
                    .filter(|p| !self.ignored.contains(p))
                    .collect(),
            ),
            CommandId::PositionHoldState => u8::from(self.holding).to_string(),
            CommandId::SurveyState => (if self.holding { "0" } else { "ONCE" }).to_owned(),
            CommandId::PositionHoldLast => self.last_held.clone(),
            CommandId::Ese => mask(self.event_enable),
            CommandId::Sre => mask(self.alarm_enable),
            CommandId::OperEnable => mask(self.enable.operation),
            CommandId::QuestEnable => mask(self.enable.questionable),
            CommandId::HardwareEnable => mask(self.enable.hardware),
            CommandId::HoldoverEnable => mask(self.enable.holdover),
            CommandId::PowerupEnable => mask(self.enable.powerup),
            CommandId::OperPositiveTransition => mask(self.positive.operation),
            CommandId::QuestPositiveTransition => mask(self.positive.questionable),
            CommandId::HardwarePositiveTransition => mask(self.positive.hardware),
            CommandId::HoldoverPositiveTransition => mask(self.positive.holdover),
            CommandId::PowerupPositiveTransition => mask(self.positive.powerup),
            CommandId::OperNegativeTransition => mask(self.negative.operation),
            CommandId::QuestNegativeTransition => mask(self.negative.questionable),
            CommandId::HardwareNegativeTransition => mask(self.negative.hardware),
            CommandId::HoldoverNegativeTransition => mask(self.negative.holdover),
            CommandId::PowerupNegativeTransition => mask(self.negative.powerup),
            CommandId::CommBaud => format!("{:+}", self.baud),
            CommandId::CommParity => match self.framing.odd_parity() {
                None => "NONE",
                Some(true) => "ODD",
                Some(false) => "EVEN",
            }
            .to_owned(),
            CommandId::CommDataBits => format!("{:+}", self.framing.data_bits()),
            CommandId::CommStopBits => format!("{:+}", self.framing.stop_bits()),
            CommandId::CommPace => "NONE".to_owned(),
            CommandId::CommFduplex => "1".to_owned(),
            _ => return None,
        })
    }

    /// Carry out the set command `id` with `argument`: `None` if `id` is
    /// not one of these settings', `Some(false)` if the argument is out
    /// of range, which leaves every setting as it was.
    pub(crate) fn set(&mut self, id: CommandId, argument: &str) -> Option<bool> {
        let done = match id {
            CommandId::ElevationMaskSet => {
                whole(argument, 0, HIGHEST_MASK).map(|v| self.elevation_mask = v)
            }
            CommandId::AntennaDelaySet => argument
                .parse::<f64>()
                .ok()
                .map(|v| self.antenna_delay = crate::receiver::real(v)),
            CommandId::HoldoverThreshSet => {
                whole(argument, 0, i64::MAX).map(|v| self.holdover_threshold = v)
            }
            CommandId::TzoneSet => zone(argument).map(|z| self.time_zone = z),
            CommandId::SurveyPowerupSet => on_off(argument).map(|v| self.survey_at_powerup = v),
            CommandId::TimecodeFormatSet => ["F1", "F2"]
                .into_iter()
                .find(|f| f.eq_ignore_ascii_case(argument))
                .map(|f| self.timecode_format = f.to_owned()),
            CommandId::SatIgnoreSet => prn_list(argument).map(|l| self.ignored.extend(l)),
            CommandId::SatIncludeSet => prn_list(argument).map(|l| {
                for prn in l {
                    self.ignored.remove(&prn);
                }
            }),
            CommandId::PositionSet => position(argument).map(|p| {
                self.holding = true;
                self.last_held.clone_from(&p);
                self.engine_held = p;
            }),
            CommandId::SurveyOnce => {
                self.holding = false;
                Some(())
            }
            CommandId::EseSet => byte(argument).map(|v| self.event_enable = v),
            CommandId::SreSet => byte(argument).map(|v| self.alarm_enable = v),
            CommandId::OperEnableSet => word(argument).map(|v| self.enable.operation = v),
            CommandId::QuestEnableSet => word(argument).map(|v| self.enable.questionable = v),
            CommandId::HardwareEnableSet => word(argument).map(|v| self.enable.hardware = v),
            CommandId::HoldoverEnableSet => word(argument).map(|v| self.enable.holdover = v),
            CommandId::PowerupEnableSet => word(argument).map(|v| self.enable.powerup = v),
            CommandId::OperPositiveTransitionSet => {
                word(argument).map(|v| self.positive.operation = v)
            }
            CommandId::QuestPositiveTransitionSet => {
                word(argument).map(|v| self.positive.questionable = v)
            }
            CommandId::HardwarePositiveTransitionSet => {
                word(argument).map(|v| self.positive.hardware = v)
            }
            CommandId::HoldoverPositiveTransitionSet => {
                word(argument).map(|v| self.positive.holdover = v)
            }
            CommandId::PowerupPositiveTransitionSet => {
                word(argument).map(|v| self.positive.powerup = v)
            }
            CommandId::OperNegativeTransitionSet => {
                word(argument).map(|v| self.negative.operation = v)
            }
            CommandId::QuestNegativeTransitionSet => {
                word(argument).map(|v| self.negative.questionable = v)
            }
            CommandId::HardwareNegativeTransitionSet => {
                word(argument).map(|v| self.negative.hardware = v)
            }
            CommandId::HoldoverNegativeTransitionSet => {
                word(argument).map(|v| self.negative.holdover = v)
            }
            CommandId::PowerupNegativeTransitionSet => {
                word(argument).map(|v| self.negative.powerup = v)
            }
            _ => return None,
        };
        Some(done.is_some())
    }
}

/// PRNs as the receiver lists them: `+3,+7`.
fn prns(list: &BTreeSet<i64>) -> String {
    list.iter()
        .map(|p| format!("{p:+}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// A whole number from `low` to `high`.
fn whole(text: &str, low: i64, high: i64) -> Option<i64> {
    text.trim()
        .parse::<i64>()
        .ok()
        .filter(|v| (low..=high).contains(v))
}

/// A mask of 0 to 255.
fn byte(text: &str) -> Option<u16> {
    whole(text, 0, u8::MAX.into()).and_then(|v| u16::try_from(v).ok())
}

/// A mask of 0 to 65535.
fn word(text: &str) -> Option<u16> {
    whole(text, 0, u16::MAX.into()).and_then(|v| u16::try_from(v).ok())
}

/// `ON`, `OFF`, 1 or 0.
fn on_off(text: &str) -> Option<bool> {
    match text.trim().to_ascii_uppercase().as_str() {
        "ON" | "1" => Some(true),
        "OFF" | "0" => Some(false),
        _ => None,
    }
}

/// Hours and, optionally, minutes from UTC.
fn zone(text: &str) -> Option<(i64, i64)> {
    let mut parts = text.split(',');
    let hours = whole(parts.next()?, -ZONE_HOURS, ZONE_HOURS)?;
    let minutes = match parts.next() {
        Some(minutes) => whole(minutes, -ZONE_MINUTES, ZONE_MINUTES)?,
        None => 0,
    };
    parts.next().is_none().then_some((hours, minutes))
}

/// A list of PRNs, every one valid, or none taken (097-59551-02 5-14).
fn prn_list(text: &str) -> Option<Vec<i64>> {
    text.split(',').map(|p| whole(p, 1, LAST_PRN)).collect()
}

/// A position as `:GPS:POSition` takes it, rewritten as
/// `:GPS:POSition:HOLD:LAST?` answers it.
fn position(text: &str) -> Option<String> {
    let fields: Vec<&str> = text.split(',').map(str::trim).collect();
    let [
        north,
        lat_deg,
        lat_min,
        lat_sec,
        east,
        lon_deg,
        lon_min,
        lon_sec,
        height,
    ] = fields.as_slice()
    else {
        return None;
    };
    let hemisphere = |given: &str, choices: [&str; 2]| {
        choices
            .into_iter()
            .find(|c| c.eq_ignore_ascii_case(given))
            .map(str::to_owned)
    };
    let number = |given: &str| given.parse::<f64>().ok();
    // Whole degrees and minutes, as the receiver writes them.
    let integer = |given: &str| number(given).map(|v| format!("{:+}", v as i64));
    Some(format!(
        "{},{},{},{},{},{},{},{},{}",
        hemisphere(north, ["N", "S"])?,
        integer(lat_deg)?,
        integer(lat_min)?,
        crate::receiver::real(number(lat_sec)?),
        hemisphere(east, ["E", "W"])?,
        integer(lon_deg)?,
        integer(lon_min)?,
        crate::receiver::real(number(lon_sec)?),
        crate::receiver::real(number(height)?),
    ))
}

#[cfg(test)]
mod tests {
    use smartclock::types::BaudRate;
    use smartclock::types::Framing;

    use super::SIMULATED_POSITION;
    use crate::receiver::Receiver;

    /// The port's queries answer the line the receiver is put at, not
    /// what it would otherwise keep.
    #[test]
    fn the_port_queries_answer_the_line_it_is_at() {
        let mut receiver = Receiver::default().at_line(BaudRate::B9600, Framing::SevenOdd);
        let mut answer = |command: &str| receiver.respond(command).lines;
        assert_eq!(answer(":SYSTem:COMMunicate:SERial1:BAUD?"), ["+9600"]);
        assert_eq!(answer(":SYSTem:COMMunicate:SERial1:PARity?"), ["ODD"]);
        assert_eq!(answer(":SYSTem:COMMunicate:SERial1:BITS?"), ["+7"]);
        assert_eq!(answer(":SYSTem:COMMunicate:SERial1:SBITs?"), ["+1"]);
    }

    /// At 8N1, the 58503A's default: eight data bits, one stop bit.
    #[test]
    fn the_port_queries_answer_8n1() {
        let mut receiver = Receiver::default().at_line(BaudRate::B9600, Framing::EightNone);
        let mut answer = |command: &str| receiver.respond(command).lines;
        assert_eq!(answer(":SYSTem:COMMunicate:SERial1:PARity?"), ["NONE"]);
        assert_eq!(answer(":SYSTem:COMMunicate:SERial1:BITS?"), ["+8"]);
        assert_eq!(answer(":SYSTem:COMMunicate:SERial1:SBITs?"), ["+1"]);
    }

    /// The Z3801A and Z3817A answer the line they are at too.
    #[test]
    fn the_z3801_trees_answer_the_line_they_are_at() {
        for receiver in [Receiver::z3801a(), Receiver::z3817a()] {
            let mut receiver = receiver.at_line(BaudRate::B19200, Framing::SevenOdd);
            let mut answer = |command: &str| receiver.respond(command).lines;
            assert_eq!(answer(":SYSTem:COMMunicate:SERial1:BAUD?"), ["+19200"]);
            assert_eq!(answer(":SYSTem:COMMunicate:SERial1:PARity?"), ["ODD"]);
            assert_eq!(answer(":SYSTem:COMMunicate:SERial1:BITS?"), ["+7"]);
            assert_eq!(answer(":SYSTem:COMMunicate:SERial1:SBITs?"), ["+1"]);
        }
    }

    /// At 8E1: eight data bits and even parity.
    #[test]
    fn the_port_queries_answer_8e1() {
        let mut receiver = Receiver::default().at_line(BaudRate::B19200, Framing::EightEven);
        let mut answer = |command: &str| receiver.respond(command).lines;
        assert_eq!(answer(":SYSTem:COMMunicate:SERial1:PARity?"), ["EVEN"]);
        assert_eq!(answer(":SYSTem:COMMunicate:SERial1:BITS?"), ["+8"]);
    }

    /// A position is refused while another is held, and
    /// `:GPS:POSition:HOLD:LAST?` answers with it all the same; a survey
    /// started first lets it be set.
    #[test]
    fn a_new_position_is_taken_only_from_a_survey() {
        const SET: &str = ":GPS:POSition N,44,59,59.123,W,99,59,58.456,51.23";
        const NEW: &str = "N,+44,+59,+5.91230E+001,W,+99,+59,+5.84560E+001,+5.12300E+001";
        let mut receiver = Receiver::default();
        let answer = |receiver: &mut Receiver, command: &str| receiver.respond(command).lines;
        assert!(!receiver.respond(SET).accepted);
        assert_eq!(
            answer(&mut receiver, ":SYSTem:ERRor?"),
            ["-200,\"Execution error\""]
        );
        assert_eq!(answer(&mut receiver, ":GPS:POSition:HOLD:LAST?"), [NEW]);
        assert_eq!(
            answer(&mut receiver, ":GPS:POSition:ACTual?"),
            [SIMULATED_POSITION]
        );
        assert!(receiver.respond(":GPS:POSition:SURVey:STATe ONCE").accepted);
        assert!(receiver.respond(SET).accepted);
        assert_eq!(answer(&mut receiver, ":GPS:POSition:ACTual?"), [NEW]);
        assert_eq!(answer(&mut receiver, ":GPS:POSition:HOLD:STATe?"), ["1"]);
    }

    /// Each set lands where its query reads it, a position rewritten as
    /// the receiver answers it, and a set out of range changes nothing.
    #[test]
    fn a_set_is_read_back_and_one_out_of_range_changes_nothing() {
        let mut receiver = Receiver::wiped();
        let answer = |receiver: &mut Receiver, command: &str| receiver.respond(command).lines;
        assert_eq!(answer(&mut receiver, ":GPS:POS:HOLD:STAT?"), ["0"]);
        receiver.respond(":GPS:POSition N,45,0,0,W,100,0,0,50");
        assert_eq!(answer(&mut receiver, ":GPS:POS:HOLD:STAT?"), ["1"]);
        assert_eq!(
            answer(&mut receiver, ":GPS:POSition:HOLD:LAST?"),
            [SIMULATED_POSITION]
        );
        receiver.respond(":GPS:SAT:TRAC:IGN 3,7");
        receiver.respond(":GPS:SAT:TRAC:INCL 3");
        assert_eq!(answer(&mut receiver, ":GPS:SAT:TRAC:IGN?"), ["+7"]);
        let refused = receiver.respond(":GPS:SAT:TRAC:IGN 4,33");
        assert!(!refused.accepted);
        assert_eq!(answer(&mut receiver, ":GPS:SAT:TRAC:IGN?"), ["+7"]);
        receiver.respond(":PTIMe:TZONe -5,-30");
        assert_eq!(answer(&mut receiver, ":PTIMe:TZONe?"), ["-5,-30"]);
        receiver.respond(":GPS:POS:SURV:STAT:POW OFF");
        assert_eq!(answer(&mut receiver, ":GPS:POS:SURV:STAT:POW?"), ["0"]);
        receiver.respond(":STATus:OPERation:HARDware:NTRansition 12");
        assert_eq!(answer(&mut receiver, ":STAT:OPER:HARD:NTR?"), ["+12"]);
    }
}
