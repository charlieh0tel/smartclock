//! One-shot queries, transcript capture, and command table probing.
//!
//! Talks to the receiver directly.  `smartclockd` holds the serial port
//! open once it exists, so it must be stopped before using this.

use std::convert::Infallible;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::OnceLock;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::time::Duration;

use anyhow::Context as _;
use anyhow::Result;
use clap::CommandFactory as _;
use clap::FromArgMatches as _;
use clap::Parser;
use clap::Subcommand;
use jiff::Timestamp;
use jiff::Zoned;
use signal_hook::consts::SIGINT;
use smartclock::alarm;
use smartclock::alarm::AlarmLink;
use smartclock::attach::answering;
use smartclock::client::Daemon;
use smartclock::client::Filed;
use smartclock::client::no_run_dir;
use smartclock::command::Class;
use smartclock::command::Dialect;
use smartclock::command::Spec;
use smartclock::console;
use smartclock::console::Progress;
use smartclock::console::Reached;
use smartclock::console::Region;
use smartclock::defaults::DAEMON;
use smartclock::defaults::RUN_DIR;
use smartclock::defaults::SENSORD;
use smartclock::device::DIAGNOSTIC_LOG_LIMITS;
use smartclock::device::Device;
use smartclock::device::LogFullness;
use smartclock::device::dialect_for;
use smartclock::error::Error;
use smartclock::parse;
use smartclock::protocol::AlarmEnd;
use smartclock::protocol::Drain;
use smartclock::protocol::EventOutcome;
use smartclock::protocol::EventRead;
use smartclock::protocol::QueueEntry;
use smartclock::rollover::ReceiverDate;
use smartclock::screen::Screen;
use smartclock::session::Config;
use smartclock::session::OUTLASTS_EXCHANGE;
use smartclock::session::QueueEnd;
use smartclock::session::Reply;
use smartclock::session::Session;
use smartclock::session::outlasts_exchange;
use smartclock::transport;
use smartclock::transport::Address;
use smartclock::transport::Transport;
use smartclock::transport::serial::Settings;
use smartclock::transport::tee::TeeTransport;
use smartclock::types::AlarmCondition;
use smartclock::types::BaudRate;
use smartclock::types::ErrorEntry;
use smartclock::types::Framing;
use smartclock::types::HardwareCondition;
use smartclock::types::HoldoverWaitReason;
use smartclock::types::LastStart;
use smartclock::types::PowerupCondition;
use smartclock::types::Seconds;
use smartclock::types::SmartClockMode;
use smartclock::warning::Held;
use smartclock::warning::Warning;
use smartclock::wire::Reading;
use smartclock_log::reader::Fact;
use smartclock_log::reader::Log;

use crate::dump_scpi::DumpScpiArgs;
use crate::export::ExportArgs;
use crate::flash::FlashArgs;
use crate::flash::chips::JoinArgs;
use crate::flash::chips::SplitArgs;
use crate::passthrough::PassthroughArgs;
use crate::registers::ReadRegistersArgs;
use crate::select::Serial;
use crate::simulate_loop::SimulateLoopArgs;

#[derive(Parser)]
// The crate's description is the smartclock-utils package's summary,
// which names the simulator too; the CLI's own help says what it is.
#[command(
    about = "One-shot queries, diagnostics, and transcript capture for SmartClock receivers",
    version = smartclock::VERSION
)]
struct Cli {
    /// The serial number of the receiver the command is for, as its
    /// `*IDN?` gives it: the usual way to pick one.  Alone, it finds the
    /// local daemon attached to that receiver; with `--daemon` or
    /// `--device` it is checked there.  Either way a different receiver
    /// is refused before anything is sent to it.
    #[arg(long, env = "SMARTCLOCK_SERIAL", value_parser = Serial::parse, global = true)]
    serial: Option<Serial>,

    /// Serial device; `tcp://host:port` for a receiver on the network,
    /// at the line settings its serial server holds, or the simulator;
    /// or `rfc2217://host:port` for one behind an RFC 2217 serial
    /// server, which takes --baud and --framing from here.
    ///
    /// Required, and deliberately without a default: guessing at a
    /// path means talking to whatever is on it.
    #[arg(long, env = "SMARTCLOCK_DEVICE", global = true)]
    device: Option<String>,

    /// Bits per second.  The receiver stores this setting, so it is not
    /// necessarily the 9600 factory default.  Checked against the rates a
    /// port can be opened at: an unsupported rate does not fail on open, it
    /// produces garbage that looks like a dead receiver.
    #[arg(long, default_value_t = 19200, global = true)]
    baud: u32,

    /// Character framing, `8N1`, `7O1` or `8E1`.  The Z3801A's is fixed at 7O1.
    #[arg(long, default_value = "8N1", global = true)]
    framing: Framing,

    /// Seconds to wait for a prompt.
    #[arg(long, default_value = "5", value_parser = seconds, global = true)]
    timeout: Duration,

    /// Ask a running smartclockd instead of opening the port: for one
    /// `--serial` cannot find, such as `tcp://HOST:PORT`.
    ///
    /// The daemon holds the serial port for as long as it runs, so a
    /// direct-mode tool has to be given `--device` with the daemon
    /// stopped.  This talks to the daemon instead, at its socket or
    /// `tcp://HOST:PORT`, which leaves the logging running and is gated
    /// by whatever flags the daemon was started with.
    #[arg(long, conflicts_with_all = ["device", "capture"], global = true)]
    daemon: Option<PathBuf>,

    /// Record the whole exchange to this JSONL transcript, a new file:
    /// an existing one is refused, not overwritten.
    #[arg(long, global = true)]
    capture: Option<PathBuf>,

    /// Where the local daemons' sockets are: one instance per
    /// subdirectory, `<run-dir>/<instance>/socket`.
    #[arg(long, default_value = RUN_DIR, global = true)]
    run_dir: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Send commands and print their replies.
    Query {
        /// SCPI commands to send, in order.
        #[arg(required = true)]
        commands: Vec<String>,
    },
    /// Send every read-only command in the table and report which ones
    /// the receiver actually answers.  This is how table entries earn
    /// their `evidence` of `hardware`.  A query the table marks `bulk` is
    /// skipped: its answer outlasts one exchange's deadline.
    Probe {
        /// Which command tree to probe, `hp58503` or `z3801`.  By default,
        /// the one the receiver's `*IDN?` model names.
        #[arg(long)]
        dialect: Option<String>,
    },
    /// Report oscillator and holdover health in one pass.
    Diagnose,
    /// Read the receiver's error queue until it answers `+0,"No
    /// error"`, printing each entry removed, oldest first, and say when
    /// the alarm is still set, which this does not clear.  Sends only
    /// `:SYSTem:ERRor?` and `*STB?`.  Through a daemon, found by
    /// `--serial` or named by `--daemon`, the daemon reads it and records
    /// each entry in its log; with `--device` nothing records them, and
    /// the port's daemon has to be stopped first.  Exits 0 if the queue
    /// was already empty, 3 if it removed entries, and 1 if it failed.
    ClearError,
    /// Clear the alarm, and print what had latched it: read the error
    /// queue empty as clear-error does, read each event register, then
    /// send `*CLS` and check with `*STB?` that the alarm is gone.
    /// Prints each entry of the queue and then each event, such as
    /// `hardware: EFC at full scale`.  `*CLS` is not sent if what it
    /// clears could not all be read.  Through a daemon, found by
    /// `--serial` or named by `--daemon`, its `--allow-control` is
    /// needed, and it records what it read in its log; with `--device`
    /// nothing records it, and the port's daemon has to be stopped
    /// first.  Exits 0 if the alarm is clear and nothing had latched, 3
    /// if it is clear and something had, and 1 if it failed, was only
    /// queued by a busy daemon, or the alarm was set again.
    ClearAlarm,
    /// Print the command table as Markdown.  Sends nothing.
    Commands,
    /// Read each setting the receiver keeps in its NV register that the
    /// command table can set, and the serial port's, into a new TOML
    /// file, for `restore-settings` after a firmware of another revision
    /// has reset them (docs/flasher.md, "Saving and restoring
    /// settings").  Sends only queries.  Directly, or through a daemon
    /// found by `--serial` or named by `--daemon`.
    SaveSettings {
        /// The file to write; an existing one is refused.
        #[arg(long)]
        out: PathBuf,
    },
    /// Send the settings a `save-settings` file holds to a receiver of
    /// the same model: each that differs from the file, with its set
    /// command, in a fixed order, reading it back after.  Where the
    /// receiver holds another position than the file's, a survey is
    /// started first, so that it takes the file's.  The serial
    /// port's are compared and printed, never sent.  Through a daemon,
    /// its `--allow-control` is needed.  Exits 0 when every setting in
    /// the file is as saved, 3 when one was left as it is, and 1 when
    /// one failed.
    RestoreSettings {
        /// The file `save-settings` wrote.
        #[arg(long)]
        from: PathBuf,
        /// Send only queries, and print what would be sent.
        #[arg(long)]
        dry_run: bool,
    },
    /// Try each command in a file and report which the receiver knows.
    ///
    /// For finding commands the manuals do not document.  Only sends
    /// what is given, so the file must contain queries; an unknown
    /// header comes back -113 and changes nothing.
    Sweep {
        /// One SCPI command per line.  Blank lines and # are skipped.
        #[arg(long)]
        from: PathBuf,
    },
    /// Read memory through the pForth debug console, entering it with
    /// `:SYSTem:LANGuage "PFORTH"` if the port is not already there
    /// (docs/firmware/console.md, "Reading memory through it").  Defines one word
    /// in the console's RAM and writes nothing else.  Afterwards the
    /// port is returned to SCPI with the console's `halt`, or failing
    /// that through the primary's exit into the installer and
    /// `:SYSTem:LANGuage "PRIMARY"` (docs/firmware/console.md, "Leaving it");
    /// nothing is erased or programmed.
    ReadMemory {
        /// First address, as 0x-prefixed hex or decimal.
        #[arg(long, value_parser = address)]
        from: u32,
        /// How many bytes.
        #[arg(long, value_parser = address)]
        length: u32,
        #[command(flatten)]
        to: ReadTo,
    },
    /// Check a firmware image and the receiver it is for; with
    /// `--write`, erase and program the receiver's flash through its
    /// installer, check that the new primary boots, and read the range
    /// it wrote back (docs/flasher.md).  Stop the port's daemon first.  The only command that erases or programs.
    Flash(FlashArgs),
    /// Put a flash image together from the four AM29F010 chip dumps
    /// of a Z3801A, Z3805A or 58503A, named as their labels are
    /// (docs/firmware/restart.md, "The installer"), and check that it
    /// starts and sums as one of them boots.  Needs no receiver.
    JoinChips(JoinArgs),
    /// Split a flash image into the four chip dumps `join-chips`
    /// takes, for programming the parts.  Needs no receiver.
    SplitChips(SplitArgs),
    /// Print every command path a flash image's SCPI parser knows, read
    /// out of its tables (docs/scpi/README.md).  Needs no receiver.
    DumpScpi(DumpScpiArgs),
    /// Print every word a flash image's pForth console knows, from its
    /// dictionary and its diagnostic table (docs/firmware/pforth/README.md).
    /// Needs no receiver.
    DumpPforth {
        /// Full 512 KiB images: one, or with `--models` any number.
        #[arg(required = true)]
        images: Vec<PathBuf>,
        /// Print the words side by side by image, as Markdown
        /// (docs/firmware/pforth/models.md).
        #[arg(long)]
        models: bool,
    },
    /// Print the Oncore messages a flash image knows and the scripts
    /// and polling lists that send them, read out of its tables
    /// (docs/firmware/oncore/README.md).  Needs no receiver.
    DumpOncore {
        /// Full 512 KiB images: one, or with `--models` any number.
        #[arg(required = true)]
        images: Vec<PathBuf>,
        /// Print the messages side by side by image, as Markdown
        /// (docs/firmware/oncore/models.md).
        #[arg(long)]
        models: bool,
    },
    /// Write a span of a receiver's snapshot log as JSON Lines, each
    /// reading once, among the host's sensors' readings if given
    /// (docs/running.md, "Exporting a span of the log").  Reads the
    /// SQLite files only.
    Export(ExportArgs),
    /// Simulate the disciplining loop against a disturbance and print
    /// its time interval and EFC as TSV, beside a snapshot log's if
    /// given (docs/firmware/loop.md, "Simulating it").  Needs no
    /// receiver.
    SimulateLoop(SimulateLoopArgs),
    /// Read the DUART's and the SIM's registers that a console read
    /// leaves unchanged, for hardware-investigations items 21 and 26
    /// (docs/hardware-investigations.md, "Register reads through the
    /// console").  A dry run unless given `--read` and `--serial`; then
    /// it enters the console as `read-memory` does, checks the unit's
    /// EEPROM and flash, reads with `c@` and `w@` only, and returns to
    /// SCPI with `halt` alone.
    ReadRegisters(ReadRegistersArgs),
    /// Make the host port a byte relay to the GPS engine's port, for a
    /// tool on the host to talk to the engine.  A dry run unless given
    /// `--start` and `--serial`; then it enters the console as
    /// `read-memory` does, checks the serial and the model in the
    /// unit's EEPROM, defines and reads back a machine-code word,
    /// `relay`, and calls it, prints `ready` once the relay answers,
    /// and exits.  The relay runs until the unit is reset or power
    /// cycled, or until a break from the host with no setting left
    /// resets it (docs/running.md, "Passthrough to the GPS engine").
    /// Needs a local serial port or an RFC 2217 server's
    /// (`rfc2217://`), not raw `tcp://`.
    Passthrough(PassthroughArgs),
    /// Read the whole flash, 512 KiB from address 0, as `read-memory`
    /// does.
    ReadFlash {
        #[command(flatten)]
        to: ReadTo,
    },
    /// Read the whole EEPROM, 8 KiB from `0x400000`, as `read-memory`
    /// does.
    ReadEeprom {
        #[command(flatten)]
        to: ReadTo,
    },
    /// Write a note to the log of the daemon's receiver, such as "added
    /// a 20 dB LNA".  Needs `--serial` or `--daemon`; nothing is sent to
    /// the receiver.
    Note {
        /// What it says; the words are joined with spaces.
        #[arg(required = true)]
        text: Vec<String>,
        /// When it happened, as RFC 3339 with an offset; now by default.
        #[arg(long)]
        at: Option<Timestamp>,
    },
    /// Record a fact about the daemon's receiver, such as `ocxo.serial
    /// 1234`, and a note saying so.  Needs `--serial` or `--daemon`;
    /// nothing is sent to the receiver.
    Fact {
        /// What it is about, one word, such as `ocxo.serial`.
        key: String,
        /// Its value; the words are joined with spaces.
        #[arg(required = true)]
        value: Vec<String>,
        /// When it became true, as RFC 3339 with an offset; now by
        /// default.
        #[arg(long)]
        since: Option<Timestamp>,
    },
    /// List the host's sensors and their latest readings, from
    /// smartclock-sensord.  Needs neither a receiver nor its daemon.
    Sensors {
        /// The sensor service: its socket or `tcp://HOST:PORT`.
        #[arg(long, default_value = SENSORD)]
        sensord: PathBuf,
    },
    /// List the receiver daemons on this host, one line each: the
    /// instance, the socket to give `--daemon`, and the receiver it is
    /// attached to, asked of the daemon, which answers from what it
    /// holds.  Needs neither a receiver nor `--daemon`; nothing is sent
    /// to a receiver.
    Daemons,
    /// List the serial ports on this host, one line each: the port, the
    /// receiver on it where that is known, and the adapter it is on.  A
    /// port a daemon holds is named by the daemon, from what it holds;
    /// any other is opened only with `--probe`.
    Devices {
        /// Ask each port no daemon holds `*IDN?`, at `--baud` and
        /// `--framing` and then at the settings receivers are found at,
        /// as a daemon attaching does, reading off the error queue what
        /// the wrong settings left there.
        #[arg(long)]
        probe: bool,
    },
}

/// Where a console read goes and what happens after it, shared by the
/// memory-reading commands.
#[derive(Debug, clap::Args)]
struct ReadTo {
    /// Where to write what was read.
    #[arg(long)]
    out: PathBuf,
    /// An image of the same length to check the read against, from its
    /// first byte.  Any difference makes the command fail.
    #[arg(long)]
    compare: Option<PathBuf>,
    /// Leave the port at the console instead of returning it to
    /// SCPI.  Leave it with `halt` by hand, or power cycle.
    #[arg(long)]
    stay_in_console: bool,
}

/// The flash, as every model maps it: the boot and primary images
/// together (docs/firmware/restart.md, "The installer").
const FLASH: (u32, u32) = (0, 0x80000);

/// The EEPROM behind chip select 9 (docs/firmware/console.md, "Reading memory
/// through it").
const EEPROM: (u32, u32) = (0x40_0000, 0x2000);

/// The range and destination of a command that reads memory through
/// the console, or `None` for any other command.
fn console_read(command: &Command) -> Option<(u32, u32, &ReadTo)> {
    match command {
        Command::ReadMemory { from, length, to } => Some((*from, *length, to)),
        Command::ReadFlash { to } => Some((FLASH.0, FLASH.1, to)),
        Command::ReadEeprom { to } => Some((EEPROM.0, EEPROM.1, to)),
        _ => None,
    }
}

/// Whether `command` checks `--serial` in the unit's EEPROM, through
/// the console, rather than by `*IDN?`, which a port at the console
/// cannot answer.
const fn checks_eeprom(command: &Command) -> bool {
    matches!(command, Command::ReadRegisters(_) | Command::Passthrough(_))
}

/// Print a console read's progress.
fn report(progress: Progress) {
    match progress {
        Progress::Entering => {
            eprintln!("not at the pForth prompt; sending :SYSTem:LANGuage \"PFORTH\"");
        }
        Progress::Read {
            done,
            elapsed,
            differing,
        } => eprintln!(
            "{done:#x} read, {} s, {differing} differing chunks",
            elapsed.as_secs()
        ),
    }
}

/// A `--timeout`: a positive, finite number of seconds.
///
/// Parsed here rather than converted later, where `Duration`'s own
/// conversion panics on a negative or non-finite value and a zero
/// timeout gives up before anything can answer.
fn seconds(text: &str) -> std::result::Result<Duration, String> {
    let value: f64 = text
        .parse()
        .map_err(|e| format!("{text} is not a number of seconds: {e}"))?;
    Duration::try_from_secs_f64(value)
        .ok()
        .filter(|d| !d.is_zero())
        .ok_or_else(|| format!("{text} is not a positive number of seconds"))
}

/// A `--from` or `--length`: 0x-prefixed hex, or decimal.
fn address(text: &str) -> std::result::Result<u32, String> {
    let parsed = match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(hex) => u32::from_str_radix(hex, 16),
        None => text.parse(),
    };
    parsed.map_err(|e| format!("{text} is not an address: {e}"))
}

mod daemons;
mod devices;
mod dump_oncore;
mod dump_pforth;
mod dump_scpi;
mod export;
mod flash;
mod image;
mod passthrough;
mod registers;
mod select;
mod settings;
mod simulate_loop;

/// The command line.  Where there are no Unix sockets there is no run
/// directory either, and `daemons` lists the one at [`DAEMON`].
fn parse() -> Cli {
    let command = match DAEMON {
        None => Cli::command(),
        Some(_) => Cli::command().mut_arg("run_dir", |arg| {
            arg.hide(true).default_value(None).value_parser(no_run_dir)
        }),
    };
    Cli::from_arg_matches(&command.get_matches()).unwrap_or_else(|e| e.exit())
}

/// `--baud`, checked against the rates a port can be opened at.
fn baud(bits_per_second: u32) -> Result<BaudRate> {
    BaudRate::new(bits_per_second).with_context(|| {
        let supported = BaudRate::ALL.map(|b| b.to_string()).join(", ");
        format!("{bits_per_second} is not a rate the receiver supports ({supported})")
    })
}

/// A session's settings, waiting `timeout` for a prompt.
fn config(timeout: Duration) -> Config {
    Config {
        timeout,
        ..Config::default()
    }
}

fn main() -> Result<ExitCode> {
    let cli = parse();

    // Reading the table needs no receiver, so this runs before the port
    // is opened rather than failing for want of hardware.
    if matches!(cli.command, Command::Commands) {
        print!("{}", smartclock::matrix::markdown());
        return Ok(ExitCode::SUCCESS);
    }
    if let Command::Sensors { sensord } = &cli.command {
        return sensors(sensord).map(|()| ExitCode::SUCCESS);
    }
    if matches!(cli.command, Command::Daemons) {
        return daemons::run(cli.run_dir.as_deref()).map(|()| ExitCode::SUCCESS);
    }
    if let Command::Devices { probe } = &cli.command {
        let probe = if *probe {
            Some(devices::Probe {
                baud: baud(cli.baud)?,
                framing: cli.framing,
                config: config(cli.timeout),
            })
        } else {
            None
        };
        return devices::run(cli.run_dir.as_deref(), probe.as_ref()).map(|()| ExitCode::SUCCESS);
    }
    if let Command::JoinChips(args) = &cli.command {
        return flash::chips::run_join(args).map(|()| ExitCode::SUCCESS);
    }
    if let Command::SplitChips(args) = &cli.command {
        return flash::chips::run_split(args).map(|()| ExitCode::SUCCESS);
    }
    if let Command::DumpScpi(args) = &cli.command {
        return dump_scpi::run(args).map(|()| ExitCode::SUCCESS);
    }
    if let Command::DumpPforth { images, models } = &cli.command {
        return dump_pforth::run(images, *models).map(|()| ExitCode::SUCCESS);
    }
    if let Command::DumpOncore { images, models } = &cli.command {
        return dump_oncore::run(images, *models).map(|()| ExitCode::SUCCESS);
    }
    if let Command::Export(args) = &cli.command {
        return export::run(args, cli.serial.as_ref()).map(|()| ExitCode::SUCCESS);
    }
    if let Command::SimulateLoop(args) = &cli.command {
        return simulate_loop::run(args).map(|()| ExitCode::SUCCESS);
    }
    // A dry run opens nothing.
    if let Command::ReadRegisters(args) = &cli.command
        && !args.reads()
    {
        return registers::dry_run(args).map(|()| ExitCode::SUCCESS);
    }
    if let Command::Passthrough(args) = &cli.command
        && !args.starts()
    {
        return passthrough::dry_run(args).map(|()| ExitCode::SUCCESS);
    }

    // A command that needs the port is found its receiver's daemon only
    // to be told which to stop; flash without --device inspects only the
    // image.
    let daemon = match (&cli.daemon, &cli.device, &cli.serial) {
        (Some(daemon), _, _) => Some(daemon.clone()),
        (None, None, Some(serial)) if served(&cli.command) => {
            Some(daemons::serving(cli.run_dir.as_deref(), serial)?)
        }
        (None, None, Some(serial)) if !matches!(cli.command, Command::Flash(_)) => {
            daemons::serving(cli.run_dir.as_deref(), serial).ok()
        }
        _ => None,
    };
    if let Some(daemon) = daemon {
        return through_daemon(&daemon, &cli.command, cli.serial.as_ref());
    }
    if matches!(cli.command, Command::Note { .. } | Command::Fact { .. }) {
        anyhow::bail!(
            "notes and facts are written to the log by the daemon; give --serial, or \
             --daemon (`smartclock-cli daemons` lists the daemons here)"
        );
    }
    // A sweep file is read here once, before the port is opened.
    let commands = typed(&cli.command)?;

    let baud = baud(cli.baud)?;
    // clap will not let a global argument be required, so the check is
    // here.  It is still not optional: guessing at a path means talking
    // to whatever is on it.
    // It opens and probes the port itself, at its own timeout, and
    // needs no device to inspect an image.
    if let Command::Flash(args) = &cli.command {
        return flash::run(
            args,
            cli.serial.as_ref(),
            cli.device.as_deref(),
            baud,
            cli.framing,
            cli.capture.as_deref(),
        )
        .map(|()| ExitCode::SUCCESS);
    }
    let device = cli.device.clone().context(
        "--device is required and has no default; SMARTCLOCK_DEVICE works too, \
             and --serial alone finds the receiver's daemon",
    )?;
    let settings = Settings {
        device: Address::parse(&device),
        baud,
        framing: cli.framing,
        read_timeout: Duration::from_millis(250),
    };
    // Before the line-settings probe sends anything.
    if matches!(cli.command, Command::Passthrough(_)) {
        passthrough::controls_line(&settings.device)?;
    }
    let config = config(cli.timeout);
    // The console has its own prompt, where `*IDN?` means nothing, so a
    // console read finds its line settings by either prompt instead.
    let at_console = console_read(&cli.command).is_some() || checks_eeprom(&cli.command);
    let (settings, identified) = if at_console {
        let (found, reached) = console::line_settings(&settings, transport::open)
            .with_context(|| format!("no receiver answered on {}", settings.device))?;
        if (found.baud, found.framing) != (settings.baud, settings.framing) {
            eprintln!(
                "{} did not answer at {} {}; found it at {} {}",
                settings.device, settings.baud, settings.framing, found.baud, found.framing
            );
        }
        match (&cli.serial, reached) {
            (None, _) => {}
            (Some(serial), Reached::Scpi) => {
                let answered = answering(&found, &config)
                    .with_context(|| format!("no receiver answered on {}", found.device))?;
                held(&answered.strays);
                select::check_direct(serial, &answered.identity, &device)?;
            }
            (Some(_), Reached::Console) if checks_eeprom(&cli.command) => {}
            (Some(serial), Reached::Console) => anyhow::bail!(
                "{device} is at the pForth console, where *IDN? cannot be asked, so it \
                 cannot be checked for serial {serial}; nothing was sent.  Leave the \
                 console with halt first, or leave out --serial"
            ),
        }
        (found, Identified::default())
    } else {
        let answered = answering(&settings, &config)
            .with_context(|| format!("no receiver answered on {}", settings.device))?;
        if let Some(report) = answered.report {
            eprintln!("{report}");
        }
        // clear-error and clear-alarm print them as removed, with the
        // rest of the queue.
        let strays = if matches!(cli.command, Command::ClearError | Command::ClearAlarm) {
            answered.strays
        } else {
            held(&answered.strays);
            Vec::new()
        };
        if let Some(serial) = &cli.serial {
            select::check_direct(serial, &answered.identity, &device)?;
        }
        let identified = Identified {
            model: answered.identity.model,
            strays,
        };
        (answered.settings, identified)
    };
    // Long enough for the status screen at the rate found.
    let config = config.at_rate(settings.baud);
    let config = if matches!(cli.command, Command::RestoreSettings { .. }) {
        settings::outlasting_a_set(config)
    } else {
        config
    };
    // Created before the port is opened for the run, so an existing
    // file stops it before the run sends anything.  The line-settings
    // probe above has already spoken to the receiver, unrecorded.
    let capture = cli.capture.as_deref().map(transcript).transpose()?;
    if let Command::Passthrough(args) = &cli.command {
        let serial = cli
            .serial
            .as_ref()
            .context("--start needs --serial: the unit's serial number")?;
        let port = passthrough::open(&settings)
            .with_context(|| format!("opening {device} at {} baud", settings.baud))?;
        let console = (settings.baud, settings.framing);
        return match capture {
            Some(file) => {
                passthrough::run(TeeTransport::new(port, file), args, serial, config, console)
            }
            None => passthrough::run(port, args, serial, config, console),
        }
        .map(|()| ExitCode::SUCCESS);
    }
    let port = transport::open(&settings)
        .with_context(|| format!("opening {device} at {} baud", settings.baud))?;
    // Capture wraps the port, so a recording covers the sync exchange
    // and the console reads too, not just the commands a subcommand
    // issues.
    let mut port: Box<dyn Transport + Send> = match capture {
        Some(file) => Box::new(TeeTransport::new(port, file)),
        None => port,
    };

    // The console has its own prompt, so these skip the SCPI session.
    if let Command::ReadRegisters(args) = &cli.command {
        let serial = cli
            .serial
            .as_ref()
            .context("--read needs --serial: the unit's serial number")?;
        return registers::run(port, args, serial, config).map(|()| ExitCode::SUCCESS);
    }
    if let Some((from, length, to)) = console_read(&cli.command) {
        let region = Region::new(from, length)?;
        let ReadTo {
            out,
            compare,
            stay_in_console,
        } = to;
        let expected = compare
            .as_ref()
            .map(|path| std::fs::read(path).with_context(|| format!("reading {}", path.display())))
            .transpose()?;
        // Checked before anything is sent: a comparison image of another
        // length cannot say whether the read matches.
        if let (Some(path), Some(bytes)) = (compare, &expected) {
            anyhow::ensure!(
                bytes.len() == length as usize,
                "{} is {:#x} bytes, but {length:#x} are to be read; nothing was sent",
                path.display(),
                bytes.len()
            );
        }
        let mut file = File::create(out).with_context(|| format!("creating {}", out.display()))?;
        let summary = if *stay_in_console {
            console::read_memory(
                &mut port,
                region,
                &mut file,
                expected.as_deref(),
                report,
                &*stop_on_interrupt()?,
            )?
        } else {
            let (summary, identity) = console::read_and_return(
                port,
                region,
                &mut file,
                expected.as_deref(),
                report,
                &*stop_on_interrupt()?,
                config,
            )?;
            eprintln!("back at SCPI: {identity}");
            summary
        };
        eprintln!(
            "read {length:#x} bytes from {from:#x} into {} in {} s",
            out.display(),
            summary.took.as_secs()
        );
        if let Some(path) = compare {
            for chunk in &summary.differing {
                eprintln!("differs from {} in the 1 KB at {chunk:#x}", path.display());
            }
            anyhow::ensure!(
                summary.differing.is_empty(),
                "{} of the read's 1 KB blocks differ from {}",
                summary.differing.len(),
                path.display()
            );
            eprintln!("identical to {}", path.display());
        }
        return Ok(ExitCode::SUCCESS);
    }

    run(
        Session::new(port, config),
        &cli.command,
        &commands,
        identified,
    )
}

/// The exit status after a second Ctrl-C: 128 plus SIGINT's number.
const EXIT_INTERRUPTED: i32 = 130;

/// The exit status of a `clear-error` that removed entries, or a
/// `clear-alarm` that did or found an event latched, so a script can
/// tell from it that the receiver held something.  Apart from 1, which
/// any failure exits with, and 2, clap's for a mistaken command line.
const EXIT_HELD: u8 = 3;

/// Set by Ctrl-C during a flash or a console read.
static STOP: OnceLock<Arc<AtomicBool>> = OnceLock::new();

/// Whether Ctrl-C has asked the work to stop.
fn stopping() -> bool {
    STOP.get().is_some_and(|stop| stop.load(Ordering::Relaxed))
}

/// Make Ctrl-C ask the work to stop at its next record or chunk, so the
/// port is left somewhere it can be recovered from, and a second
/// Ctrl-C exit at once.  For the commands that check the flag; the rest
/// keep Ctrl-C's default.
fn stop_on_interrupt() -> Result<Arc<AtomicBool>> {
    if let Some(stop) = STOP.get() {
        return Ok(Arc::clone(stop));
    }
    let stop = Arc::new(AtomicBool::new(false));
    // Registered first, so it sees the flag as the previous Ctrl-C left
    // it: set means this is the second.
    signal_hook::flag::register_conditional_shutdown(SIGINT, EXIT_INTERRUPTED, Arc::clone(&stop))?;
    signal_hook::flag::register(SIGINT, Arc::clone(&stop))?;
    Ok(Arc::clone(STOP.get_or_init(|| stop)))
}

/// A new transcript file at `path`.  An existing file is refused rather
/// than overwritten: a transcript is evidence, and the one written last
/// is not always the one that mattered.
fn transcript(path: &Path) -> Result<File> {
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .with_context(|| format!("creating transcript {}", path.display()))?;
    eprintln!("Recording the exchange to {}.", path.display());
    Ok(file)
}

/// What identifying the receiver told, before the command's own session.
/// Empty at the console, where it is not asked.
#[derive(Default)]
struct Identified {
    /// Its `*IDN?` model.
    model: String,
    /// What was read off its error queue, which `clear-error` and
    /// `clear-alarm` report as removed.
    strays: Vec<ErrorEntry>,
}

/// Carry out `command`, sending `commands` where it is one that sends
/// commands as given.
fn run<T: Transport>(
    mut session: Session<T>,
    command: &Command,
    commands: &[String],
    identified: Identified,
) -> Result<ExitCode> {
    session
        .sync()
        .with_context(|| format!("no prompt from {}", session.describe()))?;

    // diagnose builds a Device, which takes the session, so it is
    // handled before the borrowing arms below.
    if matches!(command, Command::Diagnose) {
        let mut device = Device::open(session).context("identifying the receiver")?;
        diagnose(&mut device);
        held(&device.session().take_stray_errors());
        return Ok(ExitCode::SUCCESS);
    }
    let session = &mut session;

    let result = match command {
        // A closure, so a failed query still reaches the strays below.
        Command::Query { .. } => (|| {
            for one in commands {
                let reply = session
                    .query(one)
                    .with_context(|| format!("sending {one}"))?;
                for line in &reply.lines {
                    println!("{line}");
                }
            }
            Ok(ExitCode::SUCCESS)
        })(),
        Command::Probe { dialect } => {
            probe(session, dialect.as_deref()).map(|()| ExitCode::SUCCESS)
        }
        Command::Sweep { .. } => sweep(session, commands).map(|()| ExitCode::SUCCESS),
        Command::ClearError => clear_error(session, identified.strays),
        Command::ClearAlarm => clear_alarm(session, identified),
        Command::SaveSettings { out } => settings::save(session, out),
        Command::RestoreSettings { from, dry_run } => settings::restore(session, from, *dry_run),
        Command::Diagnose => unreachable!("handled above, since it takes the session"),
        Command::ReadMemory { .. }
        | Command::ReadFlash { .. }
        | Command::ReadEeprom { .. }
        | Command::ReadRegisters(_)
        | Command::Passthrough(_)
        | Command::Flash(_)
        | Command::JoinChips(_)
        | Command::SplitChips(_)
        | Command::DumpScpi(_)
        | Command::DumpPforth { .. }
        | Command::DumpOncore { .. }
        | Command::Export(_)
        | Command::SimulateLoop(_) => unreachable!("handled before the session is opened"),
        Command::Note { .. } | Command::Fact { .. } => {
            unreachable!("refused without --daemon, before the port is opened")
        }
        // Handled before the port is opened.
        Command::Commands
        | Command::Sensors { .. }
        | Command::Daemons
        | Command::Devices { .. } => Ok(ExitCode::SUCCESS),
    };
    held(&session.take_stray_errors());
    result
}

/// Print on stderr errors read off the queue so that no command was
/// judged by them (docs/protocol.md, "The error prompt"): the receiver
/// raised them, so they are shown rather than dropped.
fn held(strays: &[ErrorEntry]) {
    for stray in strays {
        eprintln!("the receiver also held: {}", entry_text(stray));
    }
}

/// An error queue entry as the receiver gives it: `-113,"Undefined
/// header"`.
fn entry_text(entry: &ErrorEntry) -> String {
    format!("{},\"{}\"", entry.code, entry.message)
}

/// Read the error queue empty: what it held, beginning with what
/// identifying the receiver already read off it, and how it ended.
fn empty_queue<T: Transport>(
    session: &mut Session<T>,
    identified: Vec<ErrorEntry>,
) -> (Vec<QueueEntry>, Drain) {
    let mut removed: Vec<QueueEntry> = identified.into_iter().map(QueueEntry::Entry).collect();
    let end = match session.empty_errors(|entry| removed.push(QueueEntry::Entry(entry))) {
        Ok(QueueEnd::Empty) => Drain::Empty,
        Ok(QueueEnd::Unfinished) => Drain::Unfinished,
        Ok(QueueEnd::Unreadable(line)) => {
            removed.push(QueueEntry::Unreadable(line));
            Drain::Failed("its last answer did not parse".to_owned())
        }
        Err(e) => Drain::Failed(e.to_string()),
    };
    (removed, end)
}

/// Read the error queue empty and say what it held.
fn clear_error<T: Transport>(
    session: &mut Session<T>,
    identified: Vec<ErrorEntry>,
) -> Result<ExitCode> {
    let (removed, end) = empty_queue(session, identified);
    let status = cleared(&removed, end, None)?;
    still_alarmed(
        session
            .query("*STB?")
            .and_then(|reply| parse::register(reply.one_line("a status byte")?))
            .map(|bits| Some(AlarmCondition::from_bits(bits))),
    );
    Ok(status)
}

/// The alarm as `diagnose` prints it: when set, with what clears it.
fn alarm_text(alarm: AlarmCondition) -> String {
    if alarm.is_clear() {
        return "clear".to_owned();
    }
    format!(
        "{} (clear-alarm says what latched it, and clears it)",
        alarm.named_bits().join(", ")
    )
}

/// After `clear-error`, say on stderr when the alarm is still set, and
/// what clears it.
fn still_alarmed(alarm: smartclock::error::Result<Option<AlarmCondition>>) {
    match alarm {
        Ok(Some(alarm)) if alarm.master() => eprintln!(
            "the alarm is still set ({}); clear-alarm says what latched it, and clears it",
            alarm.named_bits().join(", ")
        ),
        Ok(_) => {}
        Err(e) => eprintln!("whether the alarm is still set could not be read: {e}"),
    }
}

/// The receiver on a port, as [`alarm::clear`] reaches it.  Nothing
/// records what is read but the output.
struct PortLink<'a, T: Transport> {
    session: &'a mut Session<T>,
    /// What identifying the receiver already read off its error queue.
    strays: Vec<ErrorEntry>,
}

impl<T: Transport> AlarmLink for PortLink<'_, T> {
    fn empty_queue(&mut self) -> (Vec<QueueEntry>, Drain) {
        empty_queue(self.session, std::mem::take(&mut self.strays))
    }

    fn ask(&mut self, spec: &Spec) -> smartclock::error::Result<Reply> {
        self.session.query(spec.scpi)
    }

    fn record(&mut self, _: &EventRead) -> Result<(), String> {
        Ok(())
    }
}

/// Clear the alarm, and say what had latched it.
fn clear_alarm<T: Transport>(session: &mut Session<T>, identified: Identified) -> Result<ExitCode> {
    let model = identified.model;
    let mut link = PortLink {
        session,
        strays: identified.strays,
    };
    let (removed, events, end) = alarm::clear(&mut link, dialect_for(&model), &model);
    alarm_cleared(&removed, &events, end, None)
}

/// Print what was read off the error queue, as [`print_removed`] does,
/// and each event that had latched, one a line; and on stderr each
/// register the receiver lacks, and how clearing the alarm ended.
/// Fails unless the alarm is clear, and exits `EXIT_HELD` if anything
/// was read.
fn alarm_cleared(
    removed: &[QueueEntry],
    events: &[EventRead],
    end: AlarmEnd,
    recorded: Option<&str>,
) -> Result<ExitCode> {
    let read = print_removed(removed, recorded);
    let mut latched = 0usize;
    for EventRead { register, outcome } in events {
        let register = register.name();
        match outcome {
            EventOutcome::Read { names, .. } => {
                for name in names {
                    println!("{register}: {name}");
                }
                latched += names.len();
            }
            EventOutcome::NotRead(why) => eprintln!("the {register} register was not read: {why}"),
        }
    }
    let read = format!("{read}, and {latched} latched events");
    match end {
        AlarmEnd::Clear => {
            eprintln!("{read}; the alarm is clear");
            Ok(if removed.is_empty() && latched == 0 {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(EXIT_HELD)
            })
        }
        AlarmEnd::StillSet(alarm) => anyhow::bail!(
            "{read}; *CLS was sent, but the alarm is set again ({})",
            alarm.named_bits().join(", ")
        ),
        AlarmEnd::Failed(why) => anyhow::bail!("{read}; {why}"),
        AlarmEnd::Queued => anyhow::bail!(
            "queued for {}, not yet done: the daemon is busy, and shortly clears the alarm \
             and records what had latched",
            recorded.unwrap_or("the daemon's receiver")
        ),
    }
}

/// Print each entry read off the error queue, one a line as the
/// receiver gave it, and return how many there were and where they were
/// recorded: in the log of the daemon whose receiver `recorded` names,
/// or nowhere.
fn print_removed(removed: &[QueueEntry], recorded: Option<&str>) -> String {
    for entry in removed {
        match entry {
            QueueEntry::Entry(entry) => println!("{}", entry_text(entry)),
            QueueEntry::Unreadable(line) => println!("{line}"),
        }
    }
    format!(
        "read {} entries off the error queue{}",
        removed.len(),
        recorded.map_or_else(String::new, |receiver| format!(
            " of {receiver}, recorded in the daemon's log"
        ))
    )
}

/// Say what was read off the error queue, as [`print_removed`] does,
/// and how the reading ended.  Fails unless the queue answered "No
/// error", and exits `EXIT_HELD` if it removed anything.
fn cleared(removed: &[QueueEntry], end: Drain, recorded: Option<&str>) -> Result<ExitCode> {
    let read = print_removed(removed, recorded);
    match end {
        Drain::Empty => {
            eprintln!("{read}; it is empty");
            Ok(if removed.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(EXIT_HELD)
            })
        }
        Drain::Unfinished => anyhow::bail!("{read}; it still holds more"),
        Drain::Failed(why) => anyhow::bail!("{read}; then {why}"),
        Drain::Queued => {
            eprintln!(
                "queued for {}; the daemon is busy, and reads the error queue and \
                 records what it holds shortly",
                recorded.unwrap_or("the daemon's receiver")
            );
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// The commands a subcommand sends as given by the operator, rather
/// than from the command table.
fn typed(command: &Command) -> Result<Vec<String>> {
    Ok(match command {
        Command::Query { commands } => commands.clone(),
        Command::Sweep { from } => candidates(from)?,
        Command::Probe { .. }
        | Command::Diagnose
        | Command::ClearError
        | Command::ClearAlarm
        | Command::SaveSettings { .. }
        | Command::RestoreSettings { .. }
        | Command::Commands
        | Command::ReadMemory { .. }
        | Command::ReadFlash { .. }
        | Command::ReadEeprom { .. }
        | Command::ReadRegisters(_)
        | Command::Passthrough(_)
        | Command::Flash(_)
        | Command::JoinChips(_)
        | Command::SplitChips(_)
        | Command::DumpScpi(_)
        | Command::DumpPforth { .. }
        | Command::DumpOncore { .. }
        | Command::Export(_)
        | Command::SimulateLoop(_)
        | Command::Note { .. }
        | Command::Fact { .. }
        | Command::Sensors { .. }
        | Command::Daemons
        | Command::Devices { .. } => Vec::new(),
    })
}

/// The commands in a sweep file: one per line, blank lines and `#`
/// skipped.
fn candidates(from: &PathBuf) -> Result<Vec<String>> {
    let text =
        std::fs::read_to_string(from).with_context(|| format!("reading {}", from.display()))?;
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
        .collect())
}

/// Send each candidate and report what the receiver makes of it.
fn sweep<T: Transport>(session: &mut Session<T>, candidates: &[String]) -> Result<()> {
    let mut known = Vec::new();
    let (mut unknown, mut refused, mut failed) = (0usize, 0usize, 0usize);
    for scpi in candidates {
        match session.query(scpi) {
            Ok(reply) => {
                let value = reply.lines.join(" | ");
                println!("FOUND    {scpi:<52} {value}");
                known.push((scpi.as_str(), value));
            }
            // -113 is the whole point of the sweep: the header does not
            // exist, so the command is not there.
            Err(Error::Device { code: -113, .. }) => unknown += 1,
            Err(Error::Device { code, message }) => {
                refused += 1;
                println!("EXISTS   {scpi:<52} {code}: {message}");
            }
            Err(e) => {
                failed += 1;
                println!("FAILED   {scpi:<52} {e}");
                session.sync().context("resynchronizing after a failure")?;
            }
        }
        std::io::stdout().flush().ok();
    }

    println!(
        "\n{} candidates: {} answered, {refused} exist but declined, {unknown} undefined, {failed} failed",
        candidates.len(),
        known.len()
    );
    Ok(())
}

/// Print what the receiver says about its oscillator and its lock.
///
/// Built on `Device` rather than on literal SCPI.  It used to send
/// eighteen 58503A spellings directly, so the tool most likely to be
/// pointed at an unfamiliar receiver was the one that ignored the
/// command table and asked a Z3801A in the wrong dialect.
fn diagnose<T: Transport>(device: &mut Device<T>) {
    let id = device.identity().clone();
    println!(
        "{} {}  serial {}  firmware {}",
        id.manufacturer, id.model, id.serial, id.firmware
    );
    line("dialect", device.dialect().name());

    println!("\nLock");
    let mode = device.mode();
    let waiting = device.holdover_waiting();
    let hardware = device.hardware_condition();
    let time_interval = device.time_interval();
    let known_mode = mode.as_ref().ok().copied();
    let held = Held::read(
        known_mode,
        waiting.as_ref().ok().copied(),
        hardware.as_ref().ok().copied(),
    );
    let offset = time_interval.as_ref().ok().copied().flatten();
    show("mode", mode.map(|m| m.to_string()));
    show(
        "waiting to recover",
        waiting.map(|reason| waiting_text(known_mode, reason)),
    );
    show("TFOM", device.tfom().map(|v| v.to_string()));
    show("FFOM", device.ffom().map(|v| v.to_string()));
    show(
        "1 PPS TI",
        time_interval.map(|v| absent_or(v, |v| v.to_string())),
    );
    if let Held::Yes(kind) = held {
        show_warning(&Warning::new(kind, &id.to_string(), offset, None));
    }

    println!("\nOscillator");
    match device.efc() {
        Ok(efc) => line(
            "EFC",
            &format!(
                "{efc}  ({:.0}% of tuning range used)",
                efc.range_used() * 100.0
            ),
        ),
        Err(e) => line("EFC", &format!("unavailable: {e}")),
    }
    show(
        "internal temp",
        device
            .temperature()
            .map(|v| absent_or(v, |v| format!("{v:.2} C"))),
    );
    show(
        "oven current",
        device
            .oven_current()
            .map(|v| absent_or(v, |v| format!("{v:.1}"))),
    );
    show(
        "current coeff",
        device
            .oven_tempco()
            .map(|v| absent_or(v, |v| format!("{v:.2} EFC counts per unit of oven current"))),
    );
    show(
        "EFC raw",
        device.efc_dac().map(|v| absent_or(v, |v| v.to_string())),
    );
    match hardware {
        Ok(condition) => show_hardware(condition, &id.model),
        Err(e) => line("hardware", &format!("unavailable: {e}")),
    }

    println!("\nStatus");
    show("alarm", device.alarm_condition().map(alarm_text));
    let operation = device.operation_condition();
    let powerup = device.powerup_condition();
    // The log is read back to its last restart only when a bit a warm
    // start leaves clear is clear.
    let sticky_clear = operation.as_ref().is_ok_and(|op| !op.position_hold())
        || powerup.as_ref().is_ok_and(|up| !powerup_complete(*up));
    let last_start = if sticky_clear {
        device
            .log_count()
            .and_then(|count| device.last_start(count))
    } else {
        Ok(None)
    };
    let known = *last_start.as_ref().unwrap_or(&None);
    show(
        "operation",
        operation.map(|op| {
            format!(
                "register {}: {}",
                op.bits(),
                flags(&[
                    ("locked", Some(op.locked())),
                    ("position hold", op.position_held(&id.model, known)),
                    ("reference valid", Some(op.reference_valid())),
                    ("log almost full", Some(op.log_almost_full())),
                ])
            )
        }),
    );
    show(
        "powerup",
        powerup.map(|up| {
            format!(
                "register {}: {}",
                up.bits(),
                flags(&[
                    (
                        "first satellite tracked",
                        LastStart::flag(known, up.first_satellite_tracked()),
                    ),
                    ("oven warm", LastStart::flag(known, up.oven_warm())),
                    (
                        "date and time valid",
                        LastStart::flag(known, up.date_time_valid()),
                    ),
                ])
            )
        }),
    );
    match last_start {
        Ok(last_start) => show_warm_start(last_start, sticky_clear),
        Err(e) => line(RESTART_LABEL, &format!("unavailable: {e}")),
    }

    println!("\nHoldover");
    match device.holdover_duration() {
        Ok(holdover) => {
            let state = if holdover.active {
                "in holdover"
            } else {
                "not in holdover"
            };
            line("state", &format!("{state}, last {}", holdover.elapsed));
        }
        Err(e) => line("state", &format!("unavailable: {e}")),
    }
    show(
        "predicted 24 h",
        device
            .holdover_predicted()
            .map(|v| absent_or(v, |v| v.to_string())),
    );
    show(
        "present error",
        device
            .holdover_present()
            .map(|v| absent_or(v, |v| v.to_string())),
    );

    println!("\nGPS");
    match (device.tracking_count(), device.visible_count()) {
        (Ok(tracked), Ok(visible)) => {
            line(
                "satellites",
                &format!("{tracked} tracked of {visible} predicted"),
            );
        }
        (Ok(tracked), Err(_)) => line("satellites", &format!("{tracked} tracked")),
        (Err(e), _) => line("satellites", &format!("unavailable: {e}")),
    }

    // Only the status screen names the clock's scale.
    let scale = device.screen().ok().and_then(|s| s.time_scale);
    show(
        &time_label(scale.as_deref()),
        device.time().map(|t| t.to_string()),
    );

    // Checked against the host clock because firmware predating the
    // 2019 GPS week rollover reports a date exactly 1024 weeks in the
    // past.  Its time of day and outputs are sound.
    let today = Zoned::now().date();
    match device.date(today) {
        Ok(date) => line("date", &date_text(date)),
        Err(e) => line("date", &format!("unavailable: {e}")),
    }

    println!("\nLog");
    show(
        "entries",
        device.log_count().map(|n| {
            let Ok(fullness) = DIAGNOSTIC_LOG_LIMITS.fullness(n, &id.model, |_| {
                Ok::<_, Infallible>(device.log_wrap().ok())
            });
            entries_text(n, fullness)
        }),
    );
}

/// The receiver's clock's label, by the scale its status screen
/// printed, in the browser views' words (`TIME_SCALES` in
/// `crates/smartclock-web/src/common.js`).  UTC while none is known, as
/// there: the receiver's scale unless it has been given a time zone.
fn time_label(scale: Option<&str>) -> String {
    /// Each scale word the screen prints with what it is called.
    const TIME_SCALES: [(&str, &str); 4] = [
        ("UTC", "UTC"),
        ("GPS", "GPS time"),
        ("LOCAL", "local time"),
        ("LOCL", "local GPS time"),
    ];
    let scale = scale.unwrap_or("UTC");
    TIME_SCALES
        .iter()
        .find(|(word, _)| *word == scale)
        .map_or(scale, |(_, name)| name)
        .to_owned()
}

/// The `entries` line: a full log says whether it records nothing more
/// or overwrites its oldest entries, as the daemon says.
fn entries_text(count: i64, fullness: LogFullness) -> String {
    match fullness {
        LogFullness::Open => count.to_string(),
        LogFullness::Stopped => {
            format!("{count}, full and recording nothing more until it is cleared")
        }
        LogFullness::Overwriting => format!("{count}, full and overwriting"),
    }
}

/// A receiver's date, corrected first: almost every receiver of this
/// vintage is behind by whole epochs, so this is the ordinary case
/// rather than a fault, and its time of day and outputs are unaffected
/// either way.  The raw date stays beside it because the correction is
/// computed against the host clock and is only as good as that clock
/// is.
fn date_text(date: ReceiverDate) -> String {
    match date.rollover() {
        Some(slip) => format!(
            "{}  ({slip} applied, {} days; reported {})",
            date.corrected(),
            slip.days(),
            date.raw()
        ),
        None => date.raw().to_string(),
    }
}

/// The conditions that are true, named, or "none".
///
/// A register printed as a number says nothing without the manual, and
/// the bits that are clear are not worth a line each.
fn flags(set: &[(&str, Option<bool>)]) -> String {
    let named = |state: Option<bool>| -> Vec<&str> {
        set.iter()
            .filter(|(_, on)| *on == state)
            .map(|(name, _)| *name)
            .collect()
    };
    let (on, unknown) = (named(Some(true)), named(None));
    let on = if on.is_empty() {
        "none".to_owned()
    } else {
        on.join(", ")
    };
    if unknown.is_empty() {
        on
    } else {
        format!("{on}; unknown: {}", unknown.join(", "))
    }
}

/// Whether all three power-up flags are set.
fn powerup_complete(up: PowerupCondition) -> bool {
    up.first_satellite_tracked() && up.oven_warm() && up.date_time_valid()
}

/// The label of the line that explains a warm start's unknown flags.
const RESTART_LABEL: &str = "last start";

/// Say why position hold and the power-up flags are unknown, when the
/// receiver last started warm and one of them is clear.
fn show_warm_start(last_start: Option<LastStart>, sticky_clear: bool) {
    if sticky_clear && last_start == Some(LastStart::Warm) {
        line(
            RESTART_LABEL,
            "warm (Re-boot in the log); clear position hold and power-up flags are \
             unknown: the firmware does not raise them again after a warm restart \
             (docs/firmware/restart.md)",
        );
    }
}

/// The column the values line up in.
const LABEL_WIDTH: usize = 18;

/// Print one label and its text, with the label padded to the column.
///
/// Every line in `diagnose` goes through here, so the width is written
/// once.  An empty label continues the previous one.
fn line(label: &str, text: &str) {
    println!("  {label:<LABEL_WIDTH$} {text}");
}

/// Print one field, or why it could not be read.
///
/// A value that could not be read is said to be unavailable, never
/// shown as a default: this is the tool someone points at a receiver
/// they suspect.
///
/// Infallible, though it takes a `Result`: the failure it reports is
/// the receiver's, not its own.  It used to return `Result<()>` that
/// could never be `Err`, which put a `?` on ten call sites for nothing.
fn show(label: &str, value: smartclock::error::Result<String>) {
    match value {
        Ok(text) => line(label, &text),
        Err(e) => line(label, &format!("unavailable: {e}")),
    }
}

/// Why the receiver has not left holdover.  Waiting to recover for no
/// reason, it is not "not waiting", as its answer means in any other
/// mode.
fn waiting_text(mode: Option<SmartClockMode>, reason: HoldoverWaitReason) -> String {
    match (mode, reason) {
        (Some(SmartClockMode::Waiting), HoldoverWaitReason::None) => {
            "the receiver gives no reason".to_owned()
        }
        _ => reason.to_string(),
    }
}

/// Print a warning and what to do about it: a daemon's, which has timed
/// it, or this one look's, which cannot tell a hold that lasts from one
/// a setting makes for a minute or two.
fn show_warning(warning: &Warning) {
    line("warning", &warning.words);
    match warning.since {
        Some(since) => line("", &format!("since {since}")),
        None => line(
            "",
            "seen at this one moment only; a setting just sent holds it so for a minute or \
             two, so look again in ten minutes",
        ),
    }
    line("", &warning.advice);
}

/// Render an optional reading, saying so when the receiver declined it.
///
/// Takes the value rather than returning a closure, which spared every
/// call site a type annotation it only needed to satisfy inference.
fn absent_or<T>(value: Option<T>, render: impl FnOnce(T) -> String) -> String {
    match value {
        Some(value) => render(value),
        None => "not applicable in this state".to_owned(),
    }
}

fn probe<T: Transport>(session: &mut Session<T>, dialect: Option<&str>) -> Result<()> {
    let dialect = match dialect {
        Some("hp58503") => Dialect::Hp58503,
        Some("z3801") => Dialect::Z3801,
        Some(other) => anyhow::bail!("unknown dialect {other:?}"),
        None => {
            let reply = session
                .query("*IDN?")
                .context("asking the receiver its model")?;
            let identity = parse::identity(reply.one_line("identity")?)?;
            let dialect = dialect_for(&identity.model);
            println!("{identity}: probing the {dialect:?} command tree\n");
            dialect
        }
    };

    let mut answered = 0usize;
    let mut refused = 0usize;
    let mut skipped = 0usize;
    let mut failed = 0usize;

    for spec in dialect.specs() {
        if spec.class != Class::Query {
            continue;
        }
        if outlasts_exchange(spec) {
            skipped += 1;
            println!("skipped  {:<52} {OUTLASTS_EXCHANGE}", spec.scpi);
            continue;
        }
        match session.query(spec.scpi) {
            Ok(reply) => {
                answered += 1;
                println!("ok       {:<52} {}", spec.scpi, reply.lines.join(" | "));
            }
            Err(Error::Device { code, message }) => {
                refused += 1;
                println!("refused  {:<52} {code}: {message}", spec.scpi);
            }
            Err(e) => {
                failed += 1;
                println!("FAILED   {:<52} {e}", spec.scpi);
                // A timeout leaves the receiver still sending.  sync()
                // drains before provoking a prompt, so the next command
                // is not read one reply behind.
                session.sync().context("resynchronizing after a failure")?;
            }
        }
        std::io::stdout().flush().ok();
    }

    println!("\n{answered} answered, {refused} refused, {failed} failed, {skipped} skipped");
    Ok(())
}

/// Whether a daemon serves `command` for its receiver.
const fn served(command: &Command) -> bool {
    matches!(
        command,
        Command::Query { .. }
            | Command::Diagnose
            | Command::ClearError
            | Command::ClearAlarm
            | Command::SaveSettings { .. }
            | Command::RestoreSettings { .. }
            | Command::Note { .. }
            | Command::Fact { .. }
    )
}

/// Serve a subcommand from a running daemon rather than from the port.
///
/// Only the subcommands that make sense through another process: a
/// query is one exchange, and diagnose is a rendering of state the
/// daemon already holds plus one status screen.  `probe` and `sweep`
/// send hundreds of commands and belong on a port of their own, with
/// the daemon stopped.
fn through_daemon(socket: &Path, command: &Command, serial: Option<&Serial>) -> Result<ExitCode> {
    let mut daemon = Daemon::connect(socket).with_context(|| {
        format!(
            "connecting to {}; is smartclockd running, and are you in its group?",
            socket.display()
        )
    })?;
    let info = match serial {
        Some(serial) if served(command) => {
            let info = daemon.info()?;
            select::check_daemon(serial, &mut daemon, &info, socket)?;
            Some(info)
        }
        _ => None,
    };
    let done = match command {
        Command::Query { commands } => {
            for one in commands {
                let reply = daemon.query(one)?;
                for line in reply {
                    println!("{line}");
                }
            }
            Ok(())
        }
        Command::Diagnose => diagnose_daemon(&mut daemon, info),
        Command::SaveSettings { out } => return settings::save(&mut daemon, out),
        Command::RestoreSettings { from, dry_run } => {
            return settings::restore(&mut daemon, from, *dry_run);
        }
        Command::ClearError => {
            let removed = daemon.clear_errors()?;
            let status = cleared(&removed.removed, removed.end, Some(&removed.receiver))?;
            still_alarmed(daemon.latest().map(|reading| reading.alarm));
            return Ok(status);
        }
        Command::ClearAlarm => {
            let done = daemon.clear_alarm()?;
            return alarm_cleared(&done.removed, &done.events, done.end, Some(&done.receiver));
        }
        Command::Note { text, at } => {
            filed("noted", &daemon.note(&text.join(" "), *at)?);
            Ok(())
        }
        Command::Fact { key, value, since } => {
            filed("recorded", &daemon.fact(key, &value.join(" "), *since)?);
            Ok(())
        }
        Command::Commands => {
            print!("{}", smartclock::matrix::markdown());
            Ok(())
        }
        Command::Sensors { sensord } => sensors(sensord),
        Command::Daemons | Command::Devices { .. } => {
            unreachable!("handled before a daemon is asked")
        }
        Command::JoinChips(args) => flash::chips::run_join(args),
        Command::SplitChips(args) => flash::chips::run_split(args),
        Command::DumpScpi(args) => dump_scpi::run(args),
        Command::DumpPforth { images, models } => dump_pforth::run(images, *models),
        Command::DumpOncore { images, models } => dump_oncore::run(images, *models),
        Command::Export(args) => export::run(args, serial),
        Command::SimulateLoop(args) => simulate_loop::run(args),
        Command::Probe { .. } | Command::Sweep { .. } => anyhow::bail!(
            "probe and sweep send hundreds of commands and need the port to themselves; \
             stop the smartclockd at {} and use --device",
            socket.display()
        ),
        Command::Flash(_) => anyhow::bail!(
            "flash talks to the installer on the port, not to the daemon; \
             stop the smartclockd at {} and use --device",
            socket.display()
        ),
        Command::ReadMemory { .. }
        | Command::ReadFlash { .. }
        | Command::ReadEeprom { .. }
        | Command::ReadRegisters(_) => {
            anyhow::bail!(
                "reading memory talks to the pForth console, not to the daemon; \
                 stop the smartclockd at {} and use --device",
                socket.display()
            )
        }
        Command::Passthrough(_) => anyhow::bail!(
            "passthrough talks to the pForth console on the port, not to the daemon; \
             stop the smartclockd at {} and use --device",
            socket.display()
        ),
    };
    done.map(|()| ExitCode::SUCCESS)
}

/// Print every sensor and its latest reading, one line each: the value
/// while it is current, and otherwise what is known of why not.
fn sensors(socket: &Path) -> Result<()> {
    let latest = Daemon::connect(socket)
        .and_then(|mut service| service.sensor_readings())
        .with_context(|| {
            format!(
                "asking {}; is smartclock-sensord running, and are you in its group?",
                socket.display()
            )
        })?;
    let now = Timestamp::now();
    for reading in &latest.readings {
        let name = format!("{} {}", reading.name, reading.quantity);
        let age = |at: Timestamp| now.duration_since(at).as_secs_f64().round();
        match (reading.current(latest.every_s, now), reading.at) {
            (Some(value), Some(at)) => {
                println!("{name}: {value} {}, {} s ago", reading.unit, age(at));
            }
            (_, at) => {
                let last = match (reading.value, at) {
                    (Some(value), Some(at)) => {
                        format!("last {value} {}, {} s ago", reading.unit, age(at))
                    }
                    _ => "never read".to_owned(),
                };
                let why = reading
                    .error
                    .as_deref()
                    .map_or(String::new(), |e| format!("; {e}"));
                println!("{name}: no current reading ({last}{why})");
            }
        }
    }
    Ok(())
}

/// Say where a note or fact went.
fn filed(done: &str, went: &Filed) {
    if went.written {
        println!("{done} for {}", went.receiver);
    } else {
        println!(
            "queued for {}; the daemon is busy and writes it shortly",
            went.receiver
        );
    }
}

/// Print a daemon's reading in the shape `diagnose` prints.
///
/// The ages come from the reading's own per-tier state, so a field the
/// daemon has not refreshed lately says so rather than looking current.
fn render(
    info: &serde_json::Value,
    r: &Reading,
    screen: &Result<Screen>,
    facts: &Result<Vec<Fact>>,
) {
    let text = |key: &str| {
        info.get(key)
            .and_then(serde_json::Value::as_str)
            .unwrap_or("unknown")
    };
    println!("{}", text("identity"));
    line("dialect", text("dialect"));
    line("source", &format!("daemon, reading taken {}", r.at));

    println!("\nFacts");
    match facts {
        Ok(facts) if facts.is_empty() => line("", "none recorded"),
        Ok(facts) => {
            for fact in facts {
                line(
                    &fact.key,
                    &format!("{}  (since {})", fact.value, fact.since),
                );
            }
        }
        Err(e) => line("", &format!("unavailable: {e:#}")),
    }

    println!("\nLock");
    show_opt("mode", r.mode.as_ref().map(ToString::to_string));
    show_opt(
        "waiting to recover",
        r.holdover_waiting
            .map(|reason| waiting_text(r.mode, reason)),
    );
    show_opt("TFOM", r.tfom.map(|v| v.to_string()));
    show_opt("FFOM", r.ffom.map(|v| v.to_string()));
    show_opt(
        "1 PPS TI",
        r.time_interval_ns.map(|v| format!("{v:+.1} ns")),
    );
    for warning in &r.warnings {
        show_warning(warning);
    }

    println!("\nOscillator");
    show_opt("EFC", r.efc.map(|v| v.to_string()));
    show_opt(
        "internal temp",
        r.temperature_c.map(|v| format!("{v:.2} C")),
    );
    show_opt("oven current", r.oven_current.map(|v| format!("{v:.1}")));
    show_opt(
        "current coeff",
        r.oven_tempco
            .map(|v| format!("{v:.2} EFC counts per unit of oven current")),
    );
    show_opt("EFC raw", r.efc_raw.map(|v| v.to_string()));
    match r.hardware {
        Some(condition) => show_hardware(condition, &daemon_model(info)),
        None => show_opt("hardware", None),
    }

    println!("\nStatus");
    show_opt("alarm", r.alarm.map(alarm_text));
    // The locked bit is read with position hold, and a power-up flag is
    // absent only while unread or unknown after a warm start.
    let warm = r.last_start == Some(LastStart::Warm);
    let powerup = [r.first_satellite_tracked, r.oven_warm, r.date_time_valid];
    show_opt(
        "operation",
        r.locked.map(|_| {
            flags(&[
                ("locked", r.locked),
                ("position hold", r.position_hold),
                ("reference valid", r.reference_valid),
                ("log almost full", r.log_almost_full),
            ])
        }),
    );
    show_opt(
        "powerup",
        (warm || powerup.iter().any(Option::is_some)).then(|| {
            flags(&[
                ("first satellite tracked", r.first_satellite_tracked),
                ("oven warm", r.oven_warm),
                ("date and time valid", r.date_time_valid),
            ])
        }),
    );
    let sticky_clear = r.locked.is_some()
        && (r.position_hold != Some(true) || powerup.iter().any(|f| *f != Some(true)));
    show_warm_start(r.last_start, sticky_clear);

    println!("\nHoldover");
    show_opt(
        "state",
        r.holdover_active.map(|active| {
            let state = if active {
                "in holdover"
            } else {
                "not in holdover"
            };
            format!("{state}, last {:.0} s", r.holdover_seconds.unwrap_or(0.0))
        }),
    );
    // Through Seconds so the socket path scales the same way the
    // direct path does: "432.0 us", not "0.0003212 s".
    show_opt(
        "predicted 24 h",
        r.holdover_predicted_s.map(|v| Seconds::new(v).to_string()),
    );
    show_opt(
        "present error",
        r.holdover_present_s.map(|v| Seconds::new(v).to_string()),
    );

    println!("\nGPS");
    show_opt(
        &time_label(r.time_scale.as_deref()),
        r.time.map(|t| t.to_string()),
    );
    match screen {
        Ok(screen) => {
            show_opt(
                "satellites",
                screen
                    .tracking
                    .map(|n| format!("{n} tracked of {} in view", screen.satellites.len())),
            );
            if screen.satellites_suspect {
                line("", "the table disagrees with these counts");
            }
        }
        Err(e) => line("satellites", &format!("unavailable: {e:#}")),
    }
    match r.date {
        Some(date) => line("date", &date_text(date)),
        None => line("date", "unavailable"),
    }

    println!("\nLog");
    show_opt("entries", r.log_count.map(|n| n.to_string()));

    println!("\nFreshness");
    for (tier, state) in [
        ("fast", &r.polled.fast),
        ("medium", &r.polled.medium),
        ("slow", &r.polled.slow),
    ] {
        let text = match (&state.at, &state.error) {
            (Some(at), None) => format!("last read {at}"),
            (Some(at), Some(e)) => format!("last read {at}, then: {e}"),
            (None, Some(e)) => format!("never read: {e}"),
            (None, None) => "never read".to_owned(),
        };
        line(tier, &text);
    }
}

/// The `hardware` line: the raw register, and whether a receiver of
/// `model` reads it as healthy.
///
/// Decoded here rather than taken from a daemon's fault list, so a
/// newer CLI reads a model an older daemon misnames.
fn hardware_text(condition: HardwareCondition, model: &str) -> String {
    if condition.is_healthy(model) {
        format!("no faults (register {})", condition.bits())
    } else {
        format!("register {}", condition.bits())
    }
}

/// Print the `hardware` line and, under it, each fault a receiver of
/// `model` reads in the register.
fn show_hardware(condition: HardwareCondition, model: &str) {
    line("hardware", &hardware_text(condition, model));
    for fault in condition.faults(model) {
        println!("    - {}", fault.describe());
    }
}

/// The model of the receiver a daemon says it is attached to; empty,
/// which reads as an unknown model, if it does not say.
fn daemon_model(info: &serde_json::Value) -> String {
    info.get("identity")
        .and_then(serde_json::Value::as_str)
        .and_then(|identity| parse::identity(identity).ok())
        .map(|identity| identity.model)
        .unwrap_or_default()
}

/// Print a field the daemon may not have, saying so when it has not.
fn show_opt(label: &str, value: Option<String>) {
    match value {
        Some(text) => line(label, &text),
        None => line(label, "unavailable"),
    }
}

/// Report the receiver's health from the daemon's own last reading and
/// one status screen.
///
/// The daemon polls everything but the screen anyway, so asking it
/// again would cost link time and tell no one anything new; the age of
/// each tier is printed instead, so a value that has not been refreshed
/// says so.  No tier polls the screen, so the daemon reads one for the
/// satellites, as the web view's status screen does.
fn diagnose_daemon(daemon: &mut Daemon, info: Option<serde_json::Value>) -> Result<()> {
    let info = match info {
        Some(info) => info,
        None => daemon.info()?,
    };
    let reading = daemon.latest()?;
    let screen = daemon.status().map_err(anyhow::Error::from);
    render(&info, &reading, &screen, &facts(&info));
    Ok(())
}

/// The current facts about the daemon's receiver, read from its log.
///
/// The daemon names its log; reading it needs the same group a monitor
/// needs.
fn facts(info: &serde_json::Value) -> Result<Vec<Fact>> {
    let path = info
        .get("database")
        .and_then(serde_json::Value::as_str)
        .filter(|p| !p.is_empty())
        .context("the daemon did not say where its log is")?;
    let identity = info
        .get("identity")
        .and_then(serde_json::Value::as_str)
        .context("the daemon did not say what it is attached to")?;
    let serial = parse::identity(identity)?.serial;
    let log = Log::open(Path::new(path)).with_context(|| format!("reading {path}"))?;
    let Some(receiver) = log.receivers()?.into_iter().find(|r| r.serial == serial) else {
        return Ok(Vec::new());
    };
    Ok(log.facts(receiver.id)?)
}

#[cfg(test)]
mod tests {
    use super::daemon_model;
    use super::hardware_text;
    use super::seconds;
    use super::time_label;
    use super::transcript;
    use smartclock::types::HardwareCondition;
    use std::time::Duration;

    #[test]
    fn a_daemons_register_is_decoded_with_its_receivers_model() {
        // The daemon's own fault list is not consulted: an older daemon
        // read every model's bits as a 58503A's.
        let info = serde_json::json!({ "identity": "HEWLETT-PACKARD,Z3815A,3800A00000,4010-A" });
        let model = daemon_model(&info);
        assert_eq!(model, "Z3815A");
        let supply_12a = HardwareCondition::from_bits(1 << 13);
        assert_eq!(hardware_text(supply_12a, &model), "register 8192");
        assert_eq!(
            hardware_text(HardwareCondition::from_bits(0), &model),
            "no faults (register 0)"
        );
    }

    #[test]
    fn the_clock_is_labeled_by_its_scale_and_utc_while_unknown() {
        assert_eq!(time_label(None), "UTC");
        assert_eq!(time_label(Some("UTC")), "UTC");
        assert_eq!(time_label(Some("GPS")), "GPS time");
        assert_eq!(time_label(Some("LOCAL")), "local time");
        assert_eq!(time_label(Some("LOCL")), "local GPS time");
        assert_eq!(time_label(Some("TAI")), "TAI");
    }

    #[test]
    fn a_daemon_that_names_no_receiver_is_read_as_an_unknown_model() {
        let model = daemon_model(&serde_json::json!({}));
        assert_eq!(model, "");
        // Bit 1, a supply only some models name, is still a fault.
        assert_eq!(
            hardware_text(HardwareCondition::from_bits(1 << 1), &model),
            "register 2"
        );
    }

    #[test]
    fn a_transcript_is_a_new_file() {
        let path = std::env::temp_dir().join(format!(
            "smartclock-cli-transcript-{}.jsonl",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        transcript(&path).expect("a new file is created");
        assert!(transcript(&path).is_err(), "an existing file was reopened");
        std::fs::remove_file(&path).expect("removing the test file");
    }

    #[test]
    fn a_timeout_is_a_positive_finite_number_of_seconds() {
        assert_eq!(seconds("2.5"), Ok(Duration::from_millis(2500)));
        for bad in ["-1", "0", "nan", "inf", "soon"] {
            assert!(seconds(bad).is_err(), "{bad} was accepted");
        }
    }
}
