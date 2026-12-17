//! Byte transports to a receiver.
//!
//! Keeping this a trait lets the session layer run against a serial
//! port, a recorded transcript, or later a simulator, so most of the
//! stack is testable without hardware.

pub mod replay;
pub mod rfc2217;
pub mod serial;
pub mod tcp;
pub mod tee;
pub mod transcript;

use std::io::Read;
use std::io::Write;
use std::time::Duration;

use crate::types::BaudRate;
use crate::types::Framing;

/// A bidirectional byte stream to a receiver.
///
/// Reads are expected to block up to some implementation-defined
/// timeout and then return `Ok(0)`, rather than erroring, so the
/// session layer can distinguish "nothing yet" from a real failure.
pub trait Transport: Read + Write {
    /// A short description used in error messages and logs, such as the
    /// device path.
    fn describe(&self) -> String;
}

/// So a caller that picks a transport at run time can hold one.
///
/// The daemon does: a device path may name a serial port or a receiver
/// on the network, and which is known only once the path is read.
impl<T: Transport + ?Sized> Transport for Box<T> {
    fn describe(&self) -> String {
        (**self).describe()
    }
}

/// So a caller can lend a port to work that would take it, and keep it
/// for what follows.
impl<T: Transport + ?Sized> Transport for &mut T {
    fn describe(&self) -> String {
        (**self).describe()
    }
}

/// A transport whose far line this end changes while it is open: a
/// local serial port, or one behind an RFC 2217 server.  Raw TCP has no
/// line to change.
pub trait LineControl: Transport {
    /// Return once what was written has left the far end's UART,
    /// allowing `fifo` for a buffer past the last one this end can see
    /// empty, such as a USB adapter's FIFO.
    fn drain(&mut self, fifo: Duration) -> crate::error::Result<()>;
    /// Move the line to `baud` and `framing`, which may be one no
    /// receiver's port uses, and drop what it has received.
    fn set_line(&mut self, baud: BaudRate, framing: Framing) -> crate::error::Result<()>;
    /// Hold the line in a break for at least `length`.
    fn send_break(&mut self, length: Duration) -> crate::error::Result<()>;
}

impl<T: LineControl + ?Sized> LineControl for Box<T> {
    fn drain(&mut self, fifo: Duration) -> crate::error::Result<()> {
        (**self).drain(fifo)
    }

    fn set_line(&mut self, baud: BaudRate, framing: Framing) -> crate::error::Result<()> {
        (**self).set_line(baud, framing)
    }

    fn send_break(&mut self, length: Duration) -> crate::error::Result<()> {
        (**self).send_break(length)
    }
}

impl<T: LineControl + ?Sized> LineControl for &mut T {
    fn drain(&mut self, fifo: Duration) -> crate::error::Result<()> {
        (**self).drain(fifo)
    }

    fn set_line(&mut self, baud: BaudRate, framing: Framing) -> crate::error::Result<()> {
        (**self).set_line(baud, framing)
    }

    fn send_break(&mut self, length: Duration) -> crate::error::Result<()> {
        (**self).send_break(length)
    }
}

/// The scheme for a receiver behind a raw TCP serial server.
const TCP_SCHEME: &str = "tcp://";

/// The scheme for a receiver behind an RFC 2217 serial server.
const RFC2217_SCHEME: &str = "rfc2217://";

/// Where a receiver is, as a device string names it: parsed once, so
/// what kind of far end it is is decided in one place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Address {
    /// A local serial port, such as `/dev/ttyUSB0` or `COM3`.
    Serial(String),
    /// `tcp://host:port`: bytes only, with the line settings held by
    /// whatever serves the port, such as ser2net's configuration.
    Tcp(String),
    /// `rfc2217://host:port`: a serial server speaking RFC 2217, which
    /// takes its line settings from this end.
    Rfc2217(String),
}

impl Address {
    /// Parse a device string.  Anything without a known scheme is a
    /// serial port.
    pub fn parse(device: &str) -> Self {
        if let Some(address) = device.strip_prefix(TCP_SCHEME) {
            Self::Tcp(address.to_owned())
        } else if let Some(address) = device.strip_prefix(RFC2217_SCHEME) {
            Self::Rfc2217(address.to_owned())
        } else {
            Self::Serial(device.to_owned())
        }
    }

    /// Whether the line settings this end chooses reach the receiver's
    /// line, so that trying others can find a receiver at its own.
    pub fn sets_line(&self) -> bool {
        match self {
            Self::Serial(_) | Self::Rfc2217(_) => true,
            Self::Tcp(_) => false,
        }
    }
}

impl std::fmt::Display for Address {
    /// The device string it was parsed from.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Serial(path) => f.write_str(path),
            Self::Tcp(address) => write!(f, "{TCP_SCHEME}{address}"),
            Self::Rfc2217(address) => write!(f, "{RFC2217_SCHEME}{address}"),
        }
    }
}

/// Open whatever `settings.device` names.
///
/// A `tcp://host:port` address reaches a receiver over the network,
/// which covers both a serial adapter behind ser2net and the simulator;
/// the simulator listens on TCP rather than offering a pseudo-terminal,
/// since a PTY would confine it to Unix.  `rfc2217://host:port` reaches
/// one behind a serial server that takes its rate and framing from
/// here.  Anything else is a serial device.  The rate and framing apply
/// to a serial device and to RFC 2217, not to raw TCP.
///
/// Here rather than in each binary so that every tool accepts the same
/// addresses.  It lived in the daemon alone, which is why the CLI --
/// the tool most likely to be pointed at an unfamiliar receiver, and
/// the only one that can capture a transcript -- could not be pointed
/// at the simulator at all.
pub fn open(settings: &serial::Settings) -> crate::error::Result<Box<dyn Transport + Send>> {
    match &settings.device {
        Address::Tcp(address) => Ok(Box::new(tcp::TcpTransport::connect(
            address,
            settings.read_timeout,
        )?)),
        Address::Rfc2217(address) => Ok(Box::new(rfc2217::Rfc2217Transport::connect(
            address, settings,
        )?)),
        Address::Serial(path) => Ok(Box::new(serial::SerialTransport::open(path, settings)?)),
    }
}

#[cfg(test)]
mod tests {
    use super::Address;

    #[test]
    fn a_device_string_parses_by_its_scheme_and_prints_as_given() {
        for (given, address, sets_line) in [
            (
                "/dev/ttyUSB0",
                Address::Serial("/dev/ttyUSB0".to_owned()),
                true,
            ),
            ("COM3", Address::Serial("COM3".to_owned()), true),
            (
                "tcp://127.0.0.1:5025",
                Address::Tcp("127.0.0.1:5025".to_owned()),
                false,
            ),
            (
                "rfc2217://127.0.0.1:2217",
                Address::Rfc2217("127.0.0.1:2217".to_owned()),
                true,
            ),
        ] {
            let parsed = Address::parse(given);
            assert_eq!(parsed, address);
            assert_eq!(parsed.sets_line(), sets_line, "{given}");
            assert_eq!(parsed.to_string(), given);
        }
    }
}
