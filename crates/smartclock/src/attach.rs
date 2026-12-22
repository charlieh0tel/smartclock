//! Opening a receiver whose line settings may not be the ones configured.
//!
//! A port's rate and framing are the unit's, not the port's, so a unit
//! that turns up on another port -- two USB adapters enumerated in the
//! other order after a power cut -- answers nothing at the settings its
//! port was given.  The configured settings are tried first, exactly as
//! a plain open would, and only when they get no identity are the
//! settings these receivers are found at tried in turn: the Z3801A's
//! port is fixed at 19200 7O1 (097-z3801-01, 1-8 and 2-10), and the
//! 58503A's is 8N1 at 19200 or the factory 9600 (097-59551-02, 5-80).
//!
//! A probe at the wrong settings reaches the receiver as garbled bytes,
//! which it keeps as errors.  They are read off its queue, at the
//! settings that work, before it is asked anything else -- see
//! [`Session::discard_errors`] for why not `*CLS`.
//!
//! A Z3816A's port carries its continuous time code from every
//! power-up and reset, and while it does the port echoes and answers
//! nothing (`docs/firmware/console.md`, "Which port").  So when no
//! settings get an answer, [`TIME_CODE_OFF`] is sent at each that got
//! none or a garbled one, in the same order, and the receiver asked
//! again.  A receiver that answers at any settings is never sent it.
//!
//! The probes at the wrong settings leave garbage in the receiver's
//! input line, and a Z3816A refuses the line they end.  So an empty
//! line goes first, ending theirs.  Nothing waits for the command's
//! own prompt, which a time code frame can split from the echo before
//! it: asking again begins by draining whatever the command raised.

use crate::device::Device;
use crate::error::Error;
use crate::error::Result;
use crate::parse::Identity;
use crate::session::Config;
use crate::session::Session;
use crate::transport;
use crate::transport::Transport;
use crate::transport::serial::Settings;
use crate::types::BaudRate;
use crate::types::ErrorEntry;
use crate::types::Framing;

/// The line settings tried after the configured ones, in order.
pub const FALLBACKS: [(BaudRate, Framing); 4] = [
    (BaudRate::B19200, Framing::EightNone),
    (BaudRate::B19200, Framing::SevenOdd),
    (BaudRate::B9600, Framing::EightNone),
    (BaudRate::B9600, Framing::SevenOdd),
];

/// What stops a Z3816A's time code, which holds every answer while it
/// runs (`docs/firmware/console.md`, "Which port").
pub const TIME_CODE_OFF: &str = ":PTIMe:TCODe:CONTinuous OFF";

/// A receiver opened and identified, and how it was reached.
#[derive(Debug)]
pub struct Attached<T: Transport> {
    /// The receiver.
    pub device: Device<T>,
    /// The rate it answered at.
    pub baud: BaudRate,
    /// The framing it answered at.
    pub framing: Framing,
    /// Whether those are other than the configured settings.
    pub probed: bool,
    /// Entries read off its error queue after probing.  The probes'
    /// garbage is among them, and so is anything the receiver held
    /// already, which cannot be told apart from it.
    pub discarded: usize,
    /// Whether it answered only once sent [`TIME_CODE_OFF`].
    pub time_code_off: bool,
}

impl<T: Transport> Attached<T> {
    /// What the probe did, for a log, when it was needed: `None` when
    /// the configured settings answered as they were first asked.
    pub fn probe_report(&self, configured: &Settings) -> Option<String> {
        let unanswered = format!(
            "{} did not answer at {} {}",
            configured.device, configured.baud, configured.framing
        );
        let sent = if self.time_code_off {
            format!(" once sent {TIME_CODE_OFF}")
        } else {
            String::new()
        };
        match (self.probed, self.time_code_off) {
            (false, false) => None,
            (false, true) => Some(format!("{unanswered} until sent {TIME_CODE_OFF}")),
            (true, _) => Some(format!(
                "{unanswered}; found it at {} {}{sent}, \
                 and read {} entries off its error queue left by the probe",
                self.baud, self.framing, self.discarded
            )),
        }
    }
}

/// Open and identify the receiver at `settings`, or at the first of
/// [`FALLBACKS`] it answers at.
pub fn attach(settings: &Settings, config: &Config) -> Result<Attached<Box<dyn Transport + Send>>> {
    attach_with(settings, config, transport::open)
}

/// A receiver found and identified, and let go.
#[derive(Debug)]
pub struct Answering {
    /// The settings it answered at.
    pub settings: Settings,
    /// What it said it is.
    pub identity: Identity,
    /// [`Attached::probe_report`], when probing was needed.
    pub report: Option<String>,
    /// Entries identifying it read off its error queue, gone from the
    /// receiver: a queue its prompt showed holding errors is read
    /// before anything is asked (`docs/protocol.md`, "The error
    /// prompt").  Not those [`Attached::discarded`] counts.
    pub strays: Vec<ErrorEntry>,
}

/// The line settings the receiver answers at: `settings`, or the first
/// of [`FALLBACKS`] it answers at, and what answering told.  The port
/// is let go, so a caller that records its exchanges opens it again at
/// these and the recording begins with its own sync.
pub fn answering(settings: &Settings, config: &Config) -> Result<Answering> {
    let mut attached = attach(settings, config)?;
    let report = attached.probe_report(settings);
    Ok(Answering {
        settings: Settings {
            baud: attached.baud,
            framing: attached.framing,
            ..settings.clone()
        },
        identity: attached.device.identity().clone(),
        report,
        strays: attached.device.session().take_stray_errors(),
    })
}

/// [`attach`], opening each port with `open`.
///
/// A port that will not open fails at once rather than being tried at
/// other settings: a missing device or a refused permission is not a
/// framing problem.  If no settings get an identity, the error is the
/// one the configured settings met, which is the one worth reading.
///
/// [`TIME_CODE_OFF`] is sent only once every setting has been tried
/// without it, so a receiver answering at any of them is never sent it.
pub fn attach_with<T, F>(settings: &Settings, config: &Config, mut open: F) -> Result<Attached<T>>
where
    T: Transport,
    F: FnMut(&Settings) -> Result<T>,
{
    let tried = candidates(settings);
    let mut first_error = None;
    let mut unanswered = Vec::new();
    for (n, &line) in tried.iter().enumerate() {
        let probed = n > 0;
        let session = open_at(settings, line, config, &mut open)?;
        match identify(session, probed) {
            Ok((device, discarded)) => {
                return Ok(Attached {
                    device,
                    baud: line.0,
                    framing: line.1,
                    probed,
                    discarded,
                    time_code_off: false,
                });
            }
            Err(e) => {
                if unanswered_by(&e) {
                    unanswered.push(line);
                }
                first_error.get_or_insert(e);
            }
        }
    }
    // Every setting has now been tried, so the queue may hold any of
    // their garbled bytes.
    let others_tried = tried.len() > 1;
    for line in unanswered {
        let mut session = open_at(settings, line, config, &mut open)?;
        let answered = session
            .send_unanswered(&["", TIME_CODE_OFF])
            .and_then(|()| identify(session, others_tried));
        if let Ok((device, discarded)) = answered {
            return Ok(Attached {
                device,
                baud: line.0,
                framing: line.1,
                probed: line != tried[0],
                discarded,
                time_code_off: true,
            });
        }
    }
    Err(first_error.expect("the configured settings are always tried"))
}

/// Whether `error` is what identifying a receiver meets while its time
/// code runs: no prompt at all, or an answer that is not an identity.
fn unanswered_by(error: &Error) -> bool {
    matches!(error, Error::Timeout { .. } | Error::Parse { .. })
}

/// A session on the port `settings` names, opened with `open` at
/// `line`.
fn open_at<T, F>(
    settings: &Settings,
    line: (BaudRate, Framing),
    config: &Config,
    open: &mut F,
) -> Result<Session<T>>
where
    T: Transport,
    F: FnMut(&Settings) -> Result<T>,
{
    let (baud, framing) = line;
    let tried = Settings {
        baud,
        framing,
        ..settings.clone()
    };
    Ok(Session::new(open(&tried)?, config.at_rate(baud)))
}

/// Identify the receiver on `session`, emptying its error queue first
/// when earlier settings have been tried.
fn identify<T: Transport>(mut session: Session<T>, probed: bool) -> Result<(Device<T>, usize)> {
    let discarded = if probed {
        session.sync()?;
        session.discard_errors()?
    } else {
        0
    };
    Ok((Device::open(session)?, discarded))
}

/// The settings to try: the configured ones, then the fallbacks not
/// already tried.  Only the configured ones where this end's line
/// settings do not reach the receiver, as over raw `tcp://`, where they
/// are the bridge's business.
pub(crate) fn candidates(settings: &Settings) -> Vec<(BaudRate, Framing)> {
    let configured = (settings.baud, settings.framing);
    if !settings.device.sets_line() {
        return vec![configured];
    }
    std::iter::once(configured)
        .chain(FALLBACKS.into_iter().filter(|c| *c != configured))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::FALLBACKS;
    use super::candidates;
    use super::unanswered_by;
    use crate::error::Error;
    use crate::transport::Address;
    use crate::transport::serial::Settings;
    use crate::types::BaudRate;
    use crate::types::Framing;

    #[test]
    fn the_configured_settings_come_first_and_are_not_tried_twice() {
        let settings = Settings {
            baud: BaudRate::B19200,
            framing: Framing::SevenOdd,
            ..Settings::default()
        };
        let tried = candidates(&settings);
        assert_eq!(tried[0], (BaudRate::B19200, Framing::SevenOdd));
        assert_eq!(tried.len(), FALLBACKS.len());
        assert_eq!(
            tried.iter().filter(|c| **c == tried[0]).count(),
            1,
            "{tried:?}"
        );
    }

    #[test]
    fn unusual_configured_settings_are_kept_ahead_of_every_fallback() {
        let settings = Settings {
            baud: BaudRate::B2400,
            ..Settings::default()
        };
        let tried = candidates(&settings);
        assert_eq!(tried[0].0, BaudRate::B2400);
        assert_eq!(tried.len(), FALLBACKS.len() + 1);
    }

    #[test]
    fn a_receiver_on_the_network_is_not_probed() {
        let settings = Settings {
            device: Address::parse("tcp://127.0.0.1:5025"),
            ..Settings::default()
        };
        assert_eq!(candidates(&settings).len(), 1);
    }

    #[test]
    fn only_silence_or_a_garbled_answer_is_unanswered() {
        let unanswered = [
            Error::Timeout {
                waited: Duration::ZERO,
                seen: String::new(),
            },
            Error::Parse {
                reply: String::new(),
                expected: "an identity",
            },
        ];
        assert!(unanswered.iter().all(unanswered_by));
        let answered = [
            Error::Device {
                code: -113,
                message: "Undefined header".to_owned(),
            },
            Error::UnexplainedError {
                prompt: "E-113>".to_owned(),
            },
            Error::Io(std::io::Error::other("gone")),
        ];
        assert!(!answered.iter().any(unanswered_by));
    }
}
