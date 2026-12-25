//! A simulated receiver on a TCP port.
//!
//! For pointing the real daemon at something that is not hardware.
//! TCP rather than a pseudo-terminal because a PTY would confine this
//! to Unix, and the only Linux-specific part of the project is meant to
//! be the systemd unit.  Raw bytes, or RFC 2217, where the client sets
//! the line and is heard only at the receiver's settings.  A client
//! that sets nothing is heard whatever they are.
//!
//! Most tests do not need this: they use `SimTransport` in process.

use std::net::TcpListener;
use std::thread;

use clap::Parser;
use clap::ValueEnum;
use smartclock::transport::rfc2217::port_settings;
use smartclock::types::BaudRate;
use smartclock::types::Framing;
use smartclock::types::HoldoverWaitReason;
use smartclock_sim::net::Protocol;
use smartclock_sim::net::listen_address;
use smartclock_sim::net::serve;
use smartclock_sim::net::serve_rfc2217;
use smartclock_sim::receiver::Receiver;
use smartclock_sim::transport::SimTransport;

/// Serve a simulated SmartClock receiver over TCP.  Each client gets a
/// receiver of its own, so one cannot see another's holdover.
#[derive(Debug, Parser)]
#[command(version = smartclock::VERSION)]
struct Cli {
    /// Where to listen: `HOST:PORT` or `tcp://HOST:PORT` for raw bytes,
    /// `rfc2217://HOST:PORT` for RFC 2217, where a client that sets the
    /// line is heard only at the receiver's settings, `--baud` and
    /// `--framing`.
    #[arg(default_value = "127.0.0.1:5025")]
    address: String,
    /// Which receiver to be.
    #[arg(long, value_enum, default_value_t = Model::Hp58503a)]
    model: Model,
    /// The receiver's bits per second, for RFC 2217, and what its
    /// `:SYSTem:COMMunicate:SERial1:BAUD?` answers: by default
    /// the model's own, 9600, or 19200 on the Z3801A.  Raw TCP passes
    /// bytes whatever it is.
    #[arg(long, value_parser = baud)]
    baud: Option<BaudRate>,
    /// The receiver's framing, `8N1`, `7O1` or `8E1`, for RFC 2217, and
    /// what its `:SYSTem:COMMunicate:SERial1:PARity?`, `:BITS?` and
    /// `:SBITs?` answer: by default the model's, 8N1, or 7O1 on the
    /// Z3801A.
    #[arg(long)]
    framing: Option<Framing>,
    /// Report a fault: EFC near full scale, in holdover.
    #[arg(long)]
    faulty: bool,
    /// Wait to recover from holdover for this reason, for good: `none`,
    /// `hardware` without `--faulty` and `limit` are the states the
    /// daemon warns of after ten minutes.
    #[arg(long, value_enum)]
    waiting: Option<Waiting>,
    /// Echo what is received, or not.  By default as the model does:
    /// the 58503A and the Z3817A echo, the bench Z3801A does not.
    #[arg(long, value_enum)]
    echo: Option<Echo>,
    /// An error the receiver has raised by itself, as `-313,Calibration
    /// memory lost`.  May be given more than once.
    #[arg(long, value_parser = error_entry, allow_hyphen_values = true)]
    queue_error: Vec<(i32, String)>,
    /// An event already latched, as `questionable,1` -- the bit that says
    /// the receiver stepped its own clock.  May be given more than once.
    #[arg(long, value_parser = event)]
    raise_event: Vec<(String, u16)>,
}

/// Whether the simulated port echoes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Echo {
    /// Send back each character received.
    On,
    /// Send back nothing but the replies and prompts.
    Off,
}

/// The reasons `:SYNChronization:HOLDover:WAITing?` gives
/// (097-59551-02 5-27).
#[derive(Debug, Clone, Copy, ValueEnum)]
enum Waiting {
    /// An internal hardware reason.
    Hardware,
    /// No satellites.
    Gps,
    /// The 1 PPS further from GPS than the limit.
    Limit,
    /// No reason.
    None,
}

impl From<Waiting> for HoldoverWaitReason {
    fn from(waiting: Waiting) -> Self {
        match waiting {
            Waiting::Hardware => Self::Hardware,
            Waiting::Gps => Self::Gps,
            Waiting::Limit => Self::Limit,
            Waiting::None => Self::None,
        }
    }
}

/// The receivers the simulator can be.
#[derive(Debug, Clone, Copy, ValueEnum)]
enum Model {
    /// An HP 58503A.
    #[value(name = "58503a")]
    Hp58503a,
    /// An HP Z3801A.
    #[value(name = "z3801a")]
    Z3801a,
    /// An HP Z3817A.
    #[value(name = "z3817a")]
    Z3817a,
}

/// The 58503A's port 1 as it leaves the factory, 9600 8N1
/// (097-59551-02, Table 2-3).
const HP58503A_LINE: (BaudRate, Framing) = (BaudRate::B9600, Framing::EightNone);

/// The Z3801A's port, fixed at 19200 7O1 (097-z3801-01, "Powering Up
/// the Receiver").
const Z3801A_LINE: (BaudRate, Framing) = (BaudRate::B19200, Framing::SevenOdd);

/// The Z3817A 3752's control port, its SCI, as `sci_settings_defaults`
/// (`0x4153a`) holds it, the settings `parameter_record_read`
/// (`0x41afa`) falls back to: `baud` 2, 9600, and `parity` 0, none,
/// which is eight data bits (`sci_settings_record`,
/// third_party/firmware/rewritten/z3817a-3752/types/smartclock.h).
const Z3817A_LINE: (BaudRate, Framing) = (BaudRate::B9600, Framing::EightNone);

impl Model {
    /// The line settings it starts at.
    fn line(self) -> (BaudRate, Framing) {
        match self {
            Self::Hp58503a => HP58503A_LINE,
            Self::Z3801a => Z3801A_LINE,
            Self::Z3817a => Z3817A_LINE,
        }
    }
}

fn main() -> std::io::Result<()> {
    let cli = Cli::parse();
    let (protocol, address) = listen_address(&cli.address);
    let listener = TcpListener::bind(&address)?;
    let (factory_baud, factory_framing) = cli.model.line();
    let baud = cli.baud.unwrap_or(factory_baud);
    let framing = cli.framing.unwrap_or(factory_framing);
    let line = port_settings(baud, framing);
    eprintln!(
        "smartclock-sim: a{} {:?} receiver{} on {}",
        if cli.faulty { " faulty" } else { "" },
        cli.model,
        match cli.echo {
            Some(Echo::On) => " with echo",
            Some(Echo::Off) => " without echo",
            None => "",
        },
        cli.address
    );
    if protocol == Protocol::Rfc2217 {
        eprintln!("smartclock-sim: the line at {baud} {framing}");
    }
    eprintln!(
        "smartclock-sim: smartclockd --device {}",
        protocol.device(address.clone())
    );

    for incoming in listener.incoming() {
        let stream = match incoming {
            Ok(stream) => stream,
            Err(e) => {
                eprintln!("smartclock-sim: rejected a connection: {e}");
                continue;
            }
        };
        let receiver = if cli.faulty {
            Receiver::faulty()
        } else {
            Receiver::default()
        };
        let receiver = match cli.waiting {
            Some(reason) => receiver.waiting_for(reason.into()),
            None => receiver,
        };
        let mut receiver = match cli.model {
            Model::Hp58503a => receiver,
            Model::Z3801a => receiver.as_z3801a(),
            Model::Z3817a => receiver.as_z3817a(),
        }
        .at_line(baud, framing);
        for (code, message) in &cli.queue_error {
            receiver.queue_error(*code, message);
        }
        for (register, bits) in &cli.raise_event {
            receiver.raise_event(register, *bits);
        }
        let transport = SimTransport::new(receiver);
        let transport = match cli.echo {
            Some(echo) => transport.with_echo(echo == Echo::On),
            None => transport,
        };
        thread::spawn(move || {
            let served = match protocol {
                Protocol::Raw => serve(stream, transport),
                Protocol::Rfc2217 => serve_rfc2217(stream, transport, |_| Some(line)),
            };
            if let Err(e) = served {
                eprintln!("smartclock-sim: client ended: {e}");
            }
        });
    }
    Ok(())
}

/// `--baud`, one of the rates the client can ask for.
fn baud(argument: &str) -> Result<BaudRate, String> {
    let rate = argument
        .parse()
        .map_err(|e| format!("{argument:?} is not a rate: {e}"))?;
    BaudRate::new(rate).ok_or_else(|| format!("{rate} is not a rate a client can ask for"))
}

/// `-313,Calibration memory lost` as a code and a message.
fn error_entry(argument: &str) -> Result<(i32, String), String> {
    let (code, message) = argument.split_once(',').ok_or("expected CODE,MESSAGE")?;
    let code = code
        .trim()
        .parse()
        .map_err(|e| format!("{code:?} is not an error code: {e}"))?;
    Ok((code, message.trim().to_owned()))
}

/// `questionable,1` as a register and its bits.
fn event(argument: &str) -> Result<(String, u16), String> {
    let (register, bits) = argument.split_once(',').ok_or("expected REGISTER,BITS")?;
    let bits = bits
        .trim()
        .parse()
        .map_err(|e| format!("{bits:?} is not a bit mask: {e}"))?;
    Ok((register.trim().to_owned(), bits))
}
