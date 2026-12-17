//! A receiver behind an RFC 2217 serial server.
//!
//! RFC 2217 (Telnet Com Port Control Option) carries the serial bytes
//! over Telnet and lets this end set the far port's rate and framing,
//! which raw `tcp://` cannot: there they are whatever the server was
//! configured with.  So over this transport the line settings are this
//! end's, as on a local port, and the probe in [`crate::attach`] works
//! as it does there.
//!
//! The Telnet and RFC 2217 state machine is the `rfc2217` crate's
//! client; this module drives it over a blocking socket.  The crate is
//! eight-bit transparent whatever BINARY's state, but a server that
//! refuses BINARY may translate line ends in the data, so its answer is
//! watched here, the crate not reporting it.
//!
//! RFC 2217 has no drain: nothing says when the bytes written have
//! left the server's UART.  So [`LineControl::drain`] reckons it, from
//! the bytes' time on the line and a round trip to the server:
//! PURGE-DATA for the receive buffer, which ser2net, sredird and
//! pyserial's server all answer, and which a server reads in turn with
//! the data before it (the signature request would drop nothing, but
//! pyserial's server does not answer it).  A break is held from the
//! server's answer to SET-CONTROL's break, which all three send:
//! ser2net 4.6.5 answered a purge asked after a break before the break,
//! so a purge cannot stand in for that answer.  Neither ser2net nor
//! sredird sent NOTIFY-LINESTATE's transmitter-empty bit when asked, on
//! a pseudo-terminal, so it is not relied on.

use std::collections::VecDeque;
use std::fmt;
use std::io::Read;
use std::io::Write;
use std::net::TcpStream;
use std::time::Duration;
use std::time::Instant;

use rfc2217::Client;
use rfc2217::DataBits;
use rfc2217::Event;
use rfc2217::FlowControl;
use rfc2217::NotReady;
use rfc2217::Parity;
use rfc2217::PartialSettings;
use rfc2217::PortSettings;
use rfc2217::Purge;
use rfc2217::Setting;
use rfc2217::StopBits;

use crate::error::Result;
use crate::transport::LineControl;
use crate::transport::Transport;
use crate::transport::serial::Settings;
use crate::transport::tcp;
use crate::types::BaudRate;
use crate::types::Framing;

/// How long the server has to answer each step of opening: the option
/// negotiation with the settings round, then the purge.  pyserial waits
/// the same per step.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(3);

/// What [`LineControl::drain`] allows beyond the bytes' time on the
/// line, the round trip and the caller's FIFO: the server's own delay
/// between reading bytes off its socket and its driver's sending them,
/// which the round trip does not show, since the server answers a
/// purge as it reads it.  A server's poll loop and a loaded host's
/// scheduler are a few milliseconds each; this is ten times that.
const SERVER_ALLOWANCE: Duration = Duration::from_millis(50);

/// Bytes read from the socket at a time.
const READ_CHUNK: usize = 1024;

/// Telnet's interpret-as-command byte (RFC 854).
const IAC: u8 = 255;
/// Telnet's subnegotiation begin (RFC 854).
const SB: u8 = 250;
/// Telnet's subnegotiation end (RFC 854).
const SE: u8 = 240;
/// Telnet's WILL (RFC 854).
const WILL: u8 = 251;
/// Telnet's WONT (RFC 854).
const WONT: u8 = 252;
/// Telnet's DO (RFC 854).
const DO: u8 = 253;
/// Telnet's DONT (RFC 854).
const DONT: u8 = 254;
/// The BINARY option's code (RFC 856).
const BINARY: u8 = 0;

/// Which way BINARY was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// The server will not send binary (it answered `WONT BINARY`).
    FromServer,
    /// The server will not take binary (it answered `DONT BINARY`).
    ToServer,
}

impl fmt::Display for Direction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::FromServer => "from the server (WONT BINARY)",
            Self::ToServer => "to the server (DONT BINARY)",
        })
    }
}

/// A setting the server answered with another value than asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// Which setting.
    pub setting: Setting,
    /// The value asked for.
    pub asked: String,
    /// The value the server reported, or `None` for one the client
    /// could not decode.
    pub answered: Option<String>,
}

impl fmt::Display for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.answered {
            Some(answered) => write!(f, "{} {} answered {answered}", self.setting, self.asked),
            None => write!(f, "{} {} answered undecodably", self.setting, self.asked),
        }
    }
}

/// Why an RFC 2217 server could not be used.  None falls back to raw
/// TCP: a server that cannot set the line would leave the receiver at
/// settings nobody chose.
#[derive(Debug, thiserror::Error)]
pub enum Rfc2217Error {
    /// The server refused COM-PORT-OPTION: a Telnet server without RFC
    /// 2217.
    #[error("{address} refused RFC 2217 COM-PORT-OPTION")]
    ComPortRefused {
        /// The server.
        address: String,
    },
    /// The server refused Telnet BINARY.
    #[error("{address} refused Telnet BINARY {direction}")]
    BinaryRefused {
        /// The server.
        address: String,
        /// Which way.
        direction: Direction,
    },
    /// The server answered settings with other values than asked.
    #[error("{address} did not take the line settings: {}", list(answers))]
    Mismatched {
        /// The server.
        address: String,
        /// Each setting it answered otherwise.
        answers: Vec<Answer>,
    },
    /// The server did not answer in time.
    #[error("{address} did not answer {what} within {waited:?}")]
    NoAnswer {
        /// The server.
        address: String,
        /// What went unanswered.
        what: String,
        /// How long it was waited for.
        waited: Duration,
    },
}

/// `answers`, separated for a message.
fn list(answers: &[Answer]) -> String {
    answers
        .iter()
        .map(Answer::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

/// What the server has said about BINARY in each direction, read off
/// the raw bytes beside the client, which does not report it.
#[derive(Debug, Default)]
struct BinaryWatch {
    /// Where the scan is in the Telnet stream.
    scan: Scan,
    /// The server's answer to our `DO BINARY`: `true` for `WILL`.
    from_server: Option<bool>,
    /// The server's answer to our `WILL BINARY`: `true` for `DO`.
    to_server: Option<bool>,
}

/// Telnet stream positions that matter for finding option verbs.
#[derive(Debug, Default, Clone, Copy)]
enum Scan {
    /// Data, or nothing pending.
    #[default]
    Data,
    /// After `IAC`.
    Command,
    /// After `IAC` and a verb, awaiting the option.
    Verb(u8),
    /// Inside a subnegotiation.
    Sub,
    /// After `IAC` inside a subnegotiation.
    SubCommand,
}

impl BinaryWatch {
    /// Take one byte from the server.
    fn push(&mut self, byte: u8) {
        self.scan = match (self.scan, byte) {
            (Scan::Data, IAC) => Scan::Command,
            (Scan::Command, WILL | WONT | DO | DONT) => Scan::Verb(byte),
            (Scan::Command, SB) => Scan::Sub,
            (Scan::Verb(verb), BINARY) => {
                match verb {
                    WILL => self.from_server = Some(true),
                    WONT => self.from_server = Some(false),
                    DO => self.to_server = Some(true),
                    _ => self.to_server = Some(false),
                }
                Scan::Data
            }
            (Scan::Sub, IAC) => Scan::SubCommand,
            (Scan::Sub, _) | (Scan::SubCommand, IAC) => Scan::Sub,
            (Scan::SubCommand, SE) => Scan::Data,
            (Scan::SubCommand, _) => Scan::Sub,
            (Scan::Data | Scan::Command | Scan::Verb(_), _) => Scan::Data,
        };
    }

    /// A refusal, if the server has made one.
    fn refused(&self) -> Option<Direction> {
        if self.from_server == Some(false) {
            Some(Direction::FromServer)
        } else if self.to_server == Some(false) {
            Some(Direction::ToServer)
        } else {
            None
        }
    }

    /// Whether the server has accepted BINARY both ways.
    fn accepted(&self) -> bool {
        self.from_server == Some(true) && self.to_server == Some(true)
    }
}

/// The RFC 2217 encoding of a rate and framing, with one stop bit and
/// no flow control, as [`super::serial::SerialTransport`] opens a local
/// port.
pub fn port_settings(baud: BaudRate, framing: Framing) -> PortSettings {
    PortSettings {
        baud_rate: baud.get(),
        data_bits: match framing.data_bits() {
            7 => DataBits::Seven,
            _ => DataBits::Eight,
        },
        parity: match framing.odd_parity() {
            None => Parity::None,
            Some(true) => Parity::Odd,
            Some(false) => Parity::Even,
        },
        stop_bits: StopBits::One,
        flow_control: FlowControl::None,
    }
}

/// The settings asked for, in the form the server's answers take.
fn asked(settings: &PortSettings) -> PartialSettings {
    PartialSettings {
        baud_rate: Some(settings.baud_rate),
        data_bits: Some(settings.data_bits),
        parity: Some(settings.parity),
        stop_bits: Some(settings.stop_bits),
        flow_control: Some(settings.flow_control),
    }
}

/// `setting`'s value in `settings`, for a message, if there is one.
fn value(settings: &PartialSettings, setting: Setting) -> Option<String> {
    match setting {
        Setting::BaudRate => settings.baud_rate.map(|v| v.to_string()),
        Setting::DataBits => settings.data_bits.map(|v| format!("{v:?}")),
        Setting::Parity => settings.parity.map(|v| format!("{v:?}")),
        Setting::StopBits => settings.stop_bits.map(|v| format!("{v:?}")),
        Setting::FlowControl => settings.flow_control.map(|v| format!("{v:?}")),
    }
}

/// A receiver behind an RFC 2217 server.
#[derive(Debug)]
pub struct Rfc2217Transport<S> {
    /// The connection to the server.
    stream: S,
    /// The protocol state for this connection.
    client: Client,
    /// The server's BINARY answers.
    binary: BinaryWatch,
    /// Whether the server has acknowledged a purge since the last one
    /// was asked for.
    purged: bool,
    /// Serial bytes decoded and not yet read.
    pending: VecDeque<u8>,
    /// `host:port`, for messages.
    address: String,
    /// The line settings in force.
    baud: BaudRate,
    /// The framing in force.
    framing: Framing,
    /// When the far UART will have sent all that was written, had each
    /// write reached it as it was made.
    sent_by: Instant,
    /// The server's answers to SET-CONTROL's break, in turn: the
    /// state each reported, which ser2net 4.3.11 gets wrong for the
    /// break's end (the `rfc2217` crate's notes), so only their number
    /// is relied on.
    breaks: Vec<bool>,
}

impl Rfc2217Transport<TcpStream> {
    /// Connect to `address`, and set the far port to `settings`' rate
    /// and framing.
    pub fn connect(address: &str, settings: &Settings) -> Result<Self> {
        let stream = tcp::connect(address, settings.read_timeout)?;
        Self::over(stream, address, settings.baud, settings.framing)
    }
}

impl<S: Read + Write> Rfc2217Transport<S> {
    /// Negotiate over `stream`, already connected to `address`, and
    /// set the far port to `baud` and `framing`.
    fn over(stream: S, address: &str, baud: BaudRate, framing: Framing) -> Result<Self> {
        let mut transport = Self {
            stream,
            client: Client::new(port_settings(baud, framing)),
            binary: BinaryWatch::default(),
            purged: false,
            pending: VecDeque::new(),
            address: address.to_owned(),
            baud,
            framing,
            sent_by: Instant::now(),
            breaks: Vec::new(),
        };
        transport.flush_client()?;
        transport.settle(Purge::Both)?;
        Ok(transport)
    }

    /// Wait for the server to take the settings asked for, then
    /// `purge` its buffers, so that bytes queued at the old settings
    /// are not read as the receiver's.  Serial bytes read before the
    /// purge is acknowledged are dropped for the same reason
    /// ([`Self::pump`]).
    fn settle(&mut self, purge: Purge) -> Result<()> {
        let deadline = Instant::now() + ANSWER_TIMEOUT;
        loop {
            if let Some(direction) = self.binary.refused() {
                return Err(Rfc2217Error::BinaryRefused {
                    address: self.address.clone(),
                    direction,
                }
                .into());
            }
            match self.client.readiness() {
                Ok(()) if self.binary.accepted() => break,
                Err(NotReady::Refused) => {
                    return Err(Rfc2217Error::ComPortRefused {
                        address: self.address.clone(),
                    }
                    .into());
                }
                // Reported once nothing is still to be answered, so the
                // error names every setting the server did not take.
                Err(NotReady::Mismatched(_))
                    if !self.client.pending_settings().is_empty() && Instant::now() < deadline => {}
                Err(NotReady::Mismatched(settings)) => {
                    let asked = asked(&self.client.requested_settings());
                    let reported = self.client.reported_settings();
                    let answers = settings
                        .iter()
                        .map(|setting| Answer {
                            setting,
                            asked: value(&asked, setting).expect("every setting is asked for"),
                            answered: value(&reported, setting),
                        })
                        .collect();
                    return Err(Rfc2217Error::Mismatched {
                        address: self.address.clone(),
                        answers,
                    }
                    .into());
                }
                readiness => {
                    if Instant::now() >= deadline {
                        return Err(self.no_answer(readiness.err()));
                    }
                }
            }
            self.pump()?;
        }
        self.purge(purge)?;
        Ok(())
    }

    /// Ask the server to purge `purge` and wait for its answer, which
    /// it gives once it has read everything written before the request:
    /// how long that took.  Serial bytes read before the answer are
    /// dropped ([`Self::pump`]).
    fn purge(&mut self, purge: Purge) -> Result<Duration> {
        let asked = Instant::now();
        self.purged = false;
        self.client.purge(purge);
        self.flush_client()?;
        let deadline = asked + ANSWER_TIMEOUT;
        while !self.purged {
            if Instant::now() >= deadline {
                return Err(Rfc2217Error::NoAnswer {
                    address: self.address.clone(),
                    what: "PURGE-DATA".to_owned(),
                    waited: ANSWER_TIMEOUT,
                }
                .into());
            }
            self.pump()?;
        }
        if purge != Purge::Receive {
            self.sent_by = Instant::now();
        }
        Ok(asked.elapsed())
    }

    /// Set or clear a break, as `on`, and wait for the server to
    /// answer.
    fn set_break(&mut self, on: bool) -> Result<()> {
        let answers = self.breaks.len();
        self.client.set_break(on);
        self.flush_client()?;
        let deadline = Instant::now() + ANSWER_TIMEOUT;
        while self.breaks.len() == answers {
            if Instant::now() >= deadline {
                return Err(Rfc2217Error::NoAnswer {
                    address: self.address.clone(),
                    what: format!("SET-CONTROL BREAK-{}", if on { "ON" } else { "OFF" }),
                    waited: ANSWER_TIMEOUT,
                }
                .into());
            }
            self.pump()?;
        }
        Ok(())
    }

    /// How long `bytes` characters take on the line in force.
    fn line_time(&self, bytes: usize) -> Duration {
        let bits = bytes as f64 * f64::from(self.framing.character_bits());
        Duration::from_secs_f64(bits / f64::from(self.baud.get()))
    }

    /// The timeout error for a server not yet ready for `reason`.
    fn no_answer(&self, reason: Option<NotReady>) -> crate::error::Error {
        let what = match reason {
            Some(NotReady::Pending(settings)) => settings
                .iter()
                .map(|setting| setting.to_string())
                .collect::<Vec<_>>()
                .join(", "),
            Some(NotReady::Negotiating) => "COM-PORT-OPTION".to_owned(),
            _ => "BINARY".to_owned(),
        };
        Rfc2217Error::NoAnswer {
            address: self.address.clone(),
            what,
            waited: ANSWER_TIMEOUT,
        }
        .into()
    }

    /// Write out whatever the client has queued for the server.
    fn flush_client(&mut self) -> std::io::Result<()> {
        if self.client.has_output() {
            self.stream.write_all(&self.client.take_output())?;
        }
        self.stream.flush()
    }

    /// Read once from the server, waiting up to the read timeout, and
    /// queue the serial bytes it carried.  Telnet commands and
    /// subnegotiations, whole or split across reads, are the client's
    /// and never reach [`Self::pending`].
    fn pump(&mut self) -> std::io::Result<()> {
        let mut chunk = [0u8; READ_CHUNK];
        let n = match self.stream.read(&mut chunk) {
            Ok(0) => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    format!("{} closed the connection", self.address),
                ));
            }
            Ok(n) => n,
            // As in the TCP transport: a timeout is no bytes yet.
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
                ) =>
            {
                return Ok(());
            }
            Err(e) => return Err(e),
        };
        let mut rest = &chunk[..n];
        rest.iter().for_each(|&byte| self.binary.push(byte));
        while !rest.is_empty() {
            let mut payload = Vec::new();
            let consumed = self.client.receive_until_event(rest, &mut payload);
            rest = &rest[consumed..];
            self.pending.extend(payload);
            while let Some(event) = self.client.poll_event() {
                // Whatever arrived before the purge took effect was sent
                // at the settings it replaced.
                match event {
                    Event::Purged(_) => {
                        self.purged = true;
                        self.pending.clear();
                    }
                    Event::Break(on) => self.breaks.push(on),
                    _ => {}
                }
            }
        }
        self.flush_client()
    }
}

impl<S: Read + Write> Read for Rfc2217Transport<S> {
    /// As the TCP transport's: `Ok(0)` is "nothing yet", and EOF an
    /// error.  A read that carried only Telnet commands is nothing yet.
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.pending.is_empty() && !buf.is_empty() {
            self.pump()?;
        }
        let n = buf.len().min(self.pending.len());
        buf.iter_mut()
            .zip(self.pending.drain(..n))
            .for_each(|(to, from)| *to = from);
        Ok(n)
    }
}

impl<S: Read + Write> Write for Rfc2217Transport<S> {
    /// `0xFF` in `buf` is doubled on the wire, as Telnet requires.
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.client.write_data(buf);
        self.flush_client()?;
        self.sent_by = self.sent_by.max(Instant::now()) + self.line_time(buf.len());
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.flush_client()
    }
}

/// Each step waits for the server's answer.  A drain's and a line
/// change's drop the serial bytes read before them, as a local port's
/// change of line drops what it has received.
impl<S: Read + Write> LineControl for Rfc2217Transport<S> {
    /// Waits until the bytes' time on the line, from their writing, has
    /// passed by the round trip to the server, an allowance for the
    /// server's own delay and `fifo` more.  A byte reaches the server's driver at most a round
    /// trip after it was written, so later than reckoned by no more
    /// than that, while the server keeps up.  While it does not, the
    /// UART is never idle, and the reckoning, chained from write to
    /// write, still ends no sooner than the line.
    fn drain(&mut self, fifo: Duration) -> Result<()> {
        let round_trip = self.purge(Purge::Receive)?;
        let drained = self.sent_by + round_trip + SERVER_ALLOWANCE + fifo;
        std::thread::sleep(drained.saturating_duration_since(Instant::now()));
        Ok(())
    }

    fn set_line(&mut self, baud: BaudRate, framing: Framing) -> Result<()> {
        self.client.set_port_settings(port_settings(baud, framing));
        self.baud = baud;
        self.framing = framing;
        self.flush_client()?;
        self.settle(Purge::Receive)
    }

    /// The break is held for `length` from the server's answer that it
    /// set it, and the call returns at its answer that it cleared it.
    /// The break is cleared even when its setting went unanswered, since
    /// the server may have set it all the same, and the first failure is
    /// returned.  Serial bytes are not dropped.
    fn send_break(&mut self, length: Duration) -> Result<()> {
        let set = self.set_break(true);
        if set.is_ok() {
            std::thread::sleep(length);
        }
        let cleared = self.set_break(false);
        set.and(cleared)
    }
}

impl<S: Read + Write> Transport for Rfc2217Transport<S> {
    fn describe(&self) -> String {
        format!(
            "{}{} at {} {}",
            super::RFC2217_SCHEME,
            self.address,
            self.baud,
            self.framing
        )
    }
}

#[cfg(test)]
mod interop;
#[cfg(test)]
mod tests;
