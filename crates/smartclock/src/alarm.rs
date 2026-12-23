//! Clearing a latched alarm without losing its cause.
//!
//! `*CLS` clears every event register and the error queue
//! (097-59551-02, 5-40 to 5-41; 097-z3801-01, 4-4), so both are read
//! first.  The order is here, once, for the command line tool on a port
//! and for the daemon on its own.

use std::borrow::Cow;

use crate::command::CommandId;
use crate::command::Dialect;
use crate::command::Spec;
use crate::device::spec_for;
use crate::error::Error;
use crate::error::Result;
use crate::error::UNDEFINED_HEADER;
use crate::parse;
use crate::protocol::AlarmEnd;
use crate::protocol::Drain;
use crate::protocol::EventOutcome;
use crate::protocol::EventRead;
use crate::protocol::EventRegister;
use crate::protocol::QueueEntry;
use crate::session::Reply;
use crate::types::AlarmCondition;
use crate::types::HardwareCondition;
use crate::types::HardwareFault;
use crate::types::HoldoverCondition;
use crate::types::OperationCondition;
use crate::types::PowerupCondition;
use crate::types::QuestionableStatus;
use crate::types::StandardEvent;

/// How [`clear`] reaches the receiver, and where it writes what it
/// reads.
pub trait AlarmLink {
    /// Read the error queue until it is empty: what was read, oldest
    /// first, and how the reading ended.
    fn empty_queue(&mut self) -> (Vec<QueueEntry>, Drain);

    /// Send a command that takes no argument, and return its reply.
    fn ask(&mut self, spec: &Spec) -> Result<Reply>;

    /// Write down what an event register held, before anything else is
    /// sent: the receiver no longer has it.
    fn record(&mut self, read: &EventRead) -> std::result::Result<(), String>;
}

/// The order the event registers are read in.
///
/// The standard event register first: a register the receiver refuses
/// sets its syntactic error bit, which would then pass for something
/// that had latched before.
///
/// Each subgroup before the operation register that summarizes it
/// (097-59551-02, Figure 5-1).  An event that latches after its own
/// register was read raises that summary again, so the operation
/// register, read last of them, still names the group; read first, it
/// would leave no trace of it once `*CLS` is sent.  And a subgroup's
/// clearing drops its summary, which a negative transition filter
/// latches in the operation register: read after, it is reported.
const READ_ORDER: [EventRegister; 6] = [
    EventRegister::Standard,
    EventRegister::Hardware,
    EventRegister::Holdover,
    EventRegister::Powerup,
    EventRegister::Operation,
    EventRegister::Questionable,
];

impl EventRegister {
    /// The name it is printed and logged under.
    pub fn name(self) -> &'static str {
        match self {
            Self::Standard => "standard event",
            Self::Hardware => "hardware",
            Self::Holdover => "holdover",
            Self::Powerup => "powerup",
            Self::Operation => "operation",
            Self::Questionable => "questionable",
        }
    }

    /// The query that reads it, and clears it (097-59551-02, 5-46 and
    /// 5-51; 097-z3801-01, 4-4 and 4-10 to 4-11).
    fn query(self) -> CommandId {
        match self {
            Self::Standard => CommandId::Esr,
            Self::Hardware => CommandId::HardwareEvent,
            Self::Holdover => CommandId::HoldoverEvent,
            Self::Powerup => CommandId::PowerupEvent,
            Self::Operation => CommandId::OperEvent,
            Self::Questionable => CommandId::QuestEvent,
        }
    }

    /// Every bit set in `bits`, as a receiver of `model` names it.
    fn names(self, bits: u16, model: &str) -> Vec<String> {
        let named: Vec<Cow<'static, str>> = match self {
            Self::Standard => StandardEvent::from_bits(bits).set_bits(),
            Self::Hardware => HardwareCondition::from_bits(bits)
                .faults(model)
                .map(HardwareFault::describe)
                .collect(),
            Self::Holdover => HoldoverCondition::from_bits(bits).set_bits(),
            Self::Powerup => PowerupCondition::from_bits(bits).set_bits(),
            Self::Operation => OperationCondition::from_bits(bits).set_bits(),
            Self::Questionable => QuestionableStatus::from_bits(bits).set_bits(),
        };
        named.into_iter().map(Cow::into_owned).collect()
    }
}

/// Clear the alarm of a receiver of `model`: read its error queue
/// empty, read each event register, send `*CLS`, and read `*STB?` to
/// see that the alarm is gone.
///
/// Returns what the queue held, each register read, and how it ended.
/// `*CLS` is sent only once everything it clears has been read: not
/// with entries still in the queue, nor after a register that should
/// have answered did not, or could not be recorded.
pub fn clear(
    link: &mut impl AlarmLink,
    dialect: Dialect,
    model: &str,
) -> (Vec<QueueEntry>, Vec<EventRead>, AlarmEnd) {
    let mut events = Vec::new();
    let (removed, drained) = link.empty_queue();
    let unread = match drained {
        Drain::Empty => None,
        Drain::Failed(why) => Some(why),
        Drain::Unfinished | Drain::Queued => Some("it still holds more".to_owned()),
    };
    let end = match unread {
        Some(why) => AlarmEnd::Failed(format!(
            "stopped at the error queue: {why}; neither were the event registers read nor \
             *CLS sent"
        )),
        None => read_then_clear(link, dialect, model, &mut events).unwrap_or_else(AlarmEnd::Failed),
    };
    (removed, events, end)
}

/// [`clear`] once the error queue is empty, adding each register to
/// `events` as it is read.
fn read_then_clear(
    link: &mut impl AlarmLink,
    dialect: Dialect,
    model: &str,
    events: &mut Vec<EventRead>,
) -> std::result::Result<AlarmEnd, String> {
    // Looked up before any register is read, since reading clears it.
    let command = |id| {
        spec_for(dialect, model, id)
            .ok_or_else(|| format!("the command table has no {id:?} for a {model}"))
    };
    let (cls, stb) = (command(CommandId::Cls)?, command(CommandId::Stb)?);

    for register in READ_ORDER {
        let withheld = |why: String| {
            format!(
                "the {} register was not read ({why}), so *CLS was not sent",
                register.name()
            )
        };
        let outcome = match spec_for(dialect, model, register.query()) {
            None => {
                EventOutcome::NotRead(format!("the command table does not ask it of a {model}"))
            }
            Some(spec) => match link.ask(spec).and_then(|reply| word(&reply)) {
                Ok(bits) => EventOutcome::Read {
                    bits,
                    names: register.names(bits, model),
                },
                Err(Error::Device { code, message }) if code == UNDEFINED_HEADER => {
                    EventOutcome::NotRead(format!("the receiver refused it: {code},\"{message}\""))
                }
                Err(e) => return Err(withheld(e.to_string())),
            },
        };
        let read = EventRead { register, outcome };
        let recorded = link.record(&read);
        events.push(read);
        recorded.map_err(|why| {
            format!(
                "the {} register was read but not recorded ({why}), so *CLS was not sent",
                register.name()
            )
        })?;
    }

    link.ask(cls)
        .map_err(|e| format!("*CLS was not answered ({e}), so the alarm may still be set"))?;
    let alarm = link
        .ask(stb)
        .and_then(|reply| word(&reply))
        .map(AlarmCondition::from_bits)
        .map_err(|e| format!("*CLS was sent, but *STB? was not read after it ({e})"))?;
    Ok(if alarm.master() {
        AlarmEnd::StillSet(alarm)
    } else {
        AlarmEnd::Clear
    })
}

/// A register's value, from the reply to its query.
fn word(reply: &Reply) -> Result<u16> {
    parse::register(reply.one_line("a 16-bit register")?)
}

#[cfg(test)]
mod tests {
    use super::AlarmLink;
    use super::clear;
    use crate::command::Dialect;
    use crate::command::Spec;
    use crate::error::Error;
    use crate::error::Result;
    use crate::protocol::AlarmEnd;
    use crate::protocol::Drain;
    use crate::protocol::EventOutcome;
    use crate::protocol::EventRead;
    use crate::protocol::EventRegister;
    use crate::protocol::QueueEntry;
    use crate::session::Prompt;
    use crate::session::Reply;

    /// A link that answers every query `+0` but those named.
    struct Scripted {
        /// How the error queue's reading ends.
        queue: Drain,
        /// Queries answered another way, and their answers.
        answers: Vec<(&'static str, &'static str)>,
        /// Whether what is read can be recorded.
        records: bool,
        /// What was sent, in order.
        sent: Vec<&'static str>,
    }

    impl Default for Scripted {
        fn default() -> Self {
            Self {
                queue: Drain::Empty,
                answers: Vec::new(),
                records: true,
                sent: Vec::new(),
            }
        }
    }

    /// The answer that stands for a -113.
    const REFUSED: &str = "refused";

    impl AlarmLink for Scripted {
        fn empty_queue(&mut self) -> (Vec<QueueEntry>, Drain) {
            (Vec::new(), self.queue.clone())
        }

        fn ask(&mut self, spec: &Spec) -> Result<Reply> {
            self.sent.push(spec.scpi);
            let answer = self
                .answers
                .iter()
                .find(|(scpi, _)| *scpi == spec.scpi)
                .map_or("+0", |(_, answer)| answer);
            if answer == REFUSED {
                return Err(Error::Device {
                    code: -113,
                    message: "Undefined header".to_owned(),
                });
            }
            Ok(Reply {
                lines: vec![answer.to_owned()],
                prompt: Prompt::Ready,
            })
        }

        fn record(&mut self, _: &EventRead) -> std::result::Result<(), String> {
            if self.records {
                Ok(())
            } else {
                Err("disk full".to_owned())
            }
        }
    }

    const HARDWARE: &str = ":STATus:OPERation:HARDware:EVENt?";
    const OPERATION: &str = ":STATus:OPERation:EVENt?";

    #[test]
    fn everything_is_read_before_it_is_cleared_on_every_model() {
        for (dialect, model) in [
            (Dialect::Hp58503, "58503A"),
            (Dialect::Hp58503, "58503B"),
            (Dialect::Hp58503, "59551A"),
            (Dialect::Z3801, "Z3801A"),
            (Dialect::Z3801, "Z3805A"),
            (Dialect::Z3801, "Z3815A"),
            (Dialect::Z3801, "Z3816A"),
            (Dialect::Z3801, "Z3817A"),
        ] {
            let mut link = Scripted::default();
            let (_, events, end) = clear(&mut link, dialect, model);
            assert_eq!(end, AlarmEnd::Clear, "{model}");
            assert!(events.iter().all(|e| !e.latched()), "{model}");
            assert_eq!(
                link.sent,
                [
                    "*ESR?",
                    HARDWARE,
                    ":STATus:OPERation:HOLDover:EVENt?",
                    ":STATus:OPERation:POWerup:EVENt?",
                    OPERATION,
                    ":STATus:QUEStionable:EVENt?",
                    "*CLS",
                    "*STB?",
                ],
                "{model}"
            );
        }
    }

    #[test]
    fn what_had_latched_is_named_and_an_unnamed_bit_is_not_dropped() {
        let mut link = Scripted {
            answers: vec![(HARDWARE, "+128"), (OPERATION, "+4128")],
            ..Scripted::default()
        };
        let (_, events, _) = clear(&mut link, Dialect::Z3801, "Z3816A");
        let latched: Vec<_> = events.into_iter().filter(EventRead::latched).collect();
        let read = |register, bits, names: &[&str]| EventRead {
            register,
            outcome: EventOutcome::Read {
                bits,
                names: names.iter().map(|n| (*n).to_owned()).collect(),
            },
        };
        assert_eq!(
            latched,
            [
                read(EventRegister::Hardware, 128, &["EFC at full scale"]),
                read(
                    EventRegister::Operation,
                    4128,
                    &["hardware summary", "bit 12 set"]
                ),
            ]
        );
    }

    #[test]
    fn a_refused_register_is_not_read_and_stops_nothing() {
        let mut link = Scripted {
            answers: vec![(HARDWARE, REFUSED)],
            ..Scripted::default()
        };
        let (_, events, end) = clear(&mut link, Dialect::Hp58503, "58503A");
        assert_eq!(end, AlarmEnd::Clear);
        assert!(matches!(events[1].outcome, EventOutcome::NotRead(_)));
        assert!(link.sent.contains(&"*CLS"));
    }

    #[test]
    fn nothing_is_cleared_that_was_not_read_and_recorded() {
        let withheld = |mut link: Scripted, read: usize| {
            let (_, events, end) = clear(&mut link, Dialect::Hp58503, "58503A");
            assert!(matches!(end, AlarmEnd::Failed(_)), "{end:?}");
            assert_eq!(events.len(), read);
            assert!(!link.sent.contains(&"*CLS"), "{:?}", link.sent);
        };
        withheld(
            Scripted {
                answers: vec![(OPERATION, "garbled")],
                ..Scripted::default()
            },
            4,
        );
        withheld(
            Scripted {
                records: false,
                ..Scripted::default()
            },
            1,
        );
        withheld(
            Scripted {
                queue: Drain::Unfinished,
                ..Scripted::default()
            },
            0,
        );
    }

    #[test]
    fn an_alarm_set_again_is_not_clear() {
        let mut link = Scripted {
            answers: vec![("*STB?", "+192")],
            ..Scripted::default()
        };
        let (_, _, end) = clear(&mut link, Dialect::Z3801, "Z3816A");
        assert!(matches!(end, AlarmEnd::StillSet(alarm) if alarm.bits() == 192));
    }
}
