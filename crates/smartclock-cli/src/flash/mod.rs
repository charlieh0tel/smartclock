//! `flash`: loading firmware through the installer over the direct
//! port.  Protocol: 097-59551-02, 4-15, 5-89 to 5-91 and appendix C;
//! model-specific bounds and checks: docs/firmware/restart.md, "The
//! flasher".

use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context as _;
use anyhow::Result;
use anyhow::ensure;
use smartclock::attach::answering;
use smartclock::console;
use smartclock::console::LANGUAGE_SETTLE;
use smartclock::console::Progress;
use smartclock::console::Region;
use smartclock::parse;
use smartclock::parse::Identity;
use smartclock::session::Config;
use smartclock::session::Session;
use smartclock::transport;
use smartclock::transport::Transport;
use smartclock::transport::serial::Settings;
use smartclock::transport::tee::TeeTransport;
use smartclock::types::BaudRate;
use smartclock::types::ErrorEntry;
use smartclock::types::Framing;
use thiserror::Error;

use crate::held;
use crate::select::Serial;

pub(crate) mod chips;
pub(crate) mod firmware;

use firmware::Candidate;
use firmware::Image;
use firmware::Layout;
use firmware::PROFILES;
use firmware::Profile;
use firmware::RECORD_SIZE;
use firmware::Target;

const SERIAL_READ_TIMEOUT: Duration = Duration::from_millis(250);
const COMMAND_TIMEOUT: Duration = Duration::from_secs(60);
const PROGRESS_INTERVAL_BYTES: usize = 0x2000;
const INSPECTED_ONLY: &str = "Image inspected only; nothing was sent to a receiver.  \
     To flash, give --device, --serial and --write.";
const CHECKED_ONLY: &str = "Compatible. Check only: no language change, erase or programming; \
     nothing was written.  --write writes the image.";
const NOT_BOOTED: &str = "primary did not boot after flashing";
const NO_ANSWER: &str = "the image was written and the primary started, but it did not \
     answer as a receiver; keep the daemon stopped";
const GIVEN_NOTICE: &str = "Receiver checks passed; the image's content is not checked.";
const GIVEN_CHECKED_ONLY: &str = "Check only: no language change, erase or programming; \
     nothing was written.  --write writes the image.";
const COMPATIBILITY_NOTICE: &str =
    "Compatibility uses a model/layout allowlist; installer/primary pairing is not verified.";

/// `flash`'s own arguments.  The port, its line settings, the expected
/// serial and the transcript are the CLI's global `--device`, `--baud`,
/// `--framing`, `--serial` and `--capture`.  Without a device only the image is inspected.
#[derive(Debug, clap::Args)]
pub(crate) struct FlashArgs {
    /// Full 512 KiB, address-zero binary dump (not an individual chip or S-record file).
    image: PathBuf,
    /// Erase and program after all compatibility checks pass.  Needs
    /// `--device` and `--serial`.  Given `--capture`, which must be a new
    /// file, the exchange is recorded there.
    #[arg(long, requires = "serial")]
    write: bool,
    /// Skip reading the written range back through the debug console
    /// after writing.
    #[arg(long)]
    no_readback: bool,
    /// Also write an image the catalog lacks, as given, in the flash
    /// layout of the receiver's firmware.
    #[arg(long)]
    experimental: bool,
}

/// The state machine uses the same exchanges in tests and on the wire.
trait Link {
    fn command(&mut self, command: &str) -> Result<String>;
    fn settle(&mut self) -> Result<()>;
    /// Errors the receiver held that no command here caused, read off
    /// its queue so they could not be taken for a command's own.
    fn take_strays(&mut self) -> Vec<ErrorEntry>;
}

/// The two audited interpreters and their corresponding firmware IDs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Primary,
    Installer,
}

/// What `flash` found and did.
#[derive(Debug)]
struct Outcome {
    /// The flash layout of the unit's firmware, which a write uses.
    layout: Layout,
    /// The unit's identity once the written image booted; none for a
    /// check only.
    booted: Option<Identity>,
}

/// Compatibility failures must never be bypassed by a write option.
#[derive(Debug, Error)]
enum CompatibilityError {
    #[error("image is for {expected}, receiver is {actual}")]
    Model {
        expected: &'static str,
        actual: String,
    },
    #[error("not a Hewlett-Packard or Symmetricom receiver: {0}")]
    Manufacturer(String),
    #[error("receiver serial mismatch or missing serial: {0}")]
    Serial(String),
    #[error("unsupported running firmware or installer: {0}")]
    Revision(String),
    #[error("incompatible flash layout")]
    Layout,
    #[error("identity and language disagree: {identity}, {language}")]
    Language { identity: String, language: String },
}

impl<T: Transport> Link for Session<T> {
    fn command(&mut self, command: &str) -> Result<String> {
        let reply = self.query(command)?;
        Ok(reply.lines.join("\n"))
    }

    fn settle(&mut self) -> Result<()> {
        // Language changes can acknowledge before the old interpreter exits.
        std::thread::sleep(LANGUAGE_SETTLE);
        self.sync()?;
        Ok(())
    }

    fn take_strays(&mut self) -> Vec<ErrorEntry> {
        self.take_stray_errors()
    }
}

/// Check the unit, and its model and layout against `catalog`, the
/// catalog image's profile when there is one; return the profile its
/// running primary or installer matched.
fn receiver(
    link: &mut impl Link,
    catalog: Option<&'static Profile>,
    serial: Option<&str>,
) -> Result<(Identity, Mode, &'static Profile)> {
    let id = parse::identity(&link.command("*IDN?")?)?;
    let known = matches!(id.manufacturer.as_str(), "HEWLETT-PACKARD" | "SYMMETRICOM");
    match catalog {
        Some(image) if !known || id.model != image.model => {
            return Err(CompatibilityError::Model {
                expected: image.model,
                actual: id.to_string(),
            }
            .into());
        }
        None if !known => return Err(CompatibilityError::Manufacturer(id.to_string()).into()),
        _ => {}
    }
    if id.serial.is_empty() || serial.is_some_and(|serial| serial != id.serial) {
        return Err(CompatibilityError::Serial(id.to_string()).into());
    }
    let (revision, suffix) = id
        .firmware
        .rsplit_once('-')
        .ok_or_else(|| CompatibilityError::Revision(id.to_string()))?;
    if suffix.len() != 1 || !suffix.bytes().all(|byte| byte.is_ascii_uppercase()) {
        return Err(CompatibilityError::Revision(id.to_string()).into());
    }
    let (primary, installer, running) = match PROFILES.iter().find(|profile| {
        profile.model == id.model && (profile.revision == revision || profile.installer == revision)
    }) {
        Some(profile) => (profile.revision, profile.installer, profile),
        None => return Err(CompatibilityError::Revision(id.to_string()).into()),
    };
    if catalog.is_some_and(|image| image.layout != running.layout) {
        return Err(CompatibilityError::Layout.into());
    }
    let language = link.command(":SYSTem:LANGuage?")?;
    let mode = match language.trim().trim_matches('"') {
        "PRIMARY" if revision == primary => Mode::Primary,
        "INSTALL" if revision == installer => Mode::Installer,
        _ => {
            return Err(CompatibilityError::Language {
                identity: id.to_string(),
                language,
            }
            .into());
        }
    };
    Ok((id, mode, running))
}

fn no_error(link: &mut impl Link) -> Result<()> {
    let text = link.command(":SYSTem:ERRor?")?;
    let error = parse::error_entry(&text)?;
    ensure!(error.code == 0, "receiver error: {text}");
    Ok(())
}

/// Check the unit, and with `write` flash `image`.
fn flash<'a>(
    link: &mut impl Link,
    image: impl Into<Candidate<'a>>,
    write: bool,
    serial: Option<&str>,
) -> Result<Outcome> {
    let image = image.into();
    let catalog = image.catalog();
    ensure!(
        !write || serial.is_some(),
        "writing requires an expected serial number"
    );
    let (before, mode, running) = receiver(link, catalog, serial)?;
    println!("Receiver: {before}; mode {mode:?}");
    no_error(link).context("preflight error check failed")?;
    // Errors from before this run are read off the queue as they turn
    // up, so the commands here are judged on their own.  Something
    // was wrong, or someone else was talking to the unit, so stop and
    // show them; they are gone from the queue, and a second run goes on.
    let earlier = link.take_strays();
    ensure!(
        earlier.is_empty(),
        "the receiver held errors from before this run: {}.  They have been read off \
         its queue; look into them, then run again",
        earlier
            .iter()
            .map(|e| format!("{} {}", e.code, e.message))
            .collect::<Vec<_>>()
            .join("; ")
    );
    if !write {
        let checked = Outcome {
            layout: running.layout,
            booted: None,
        };
        if catalog.is_none() {
            println!("{GIVEN_NOTICE}");
            println!("{GIVEN_CHECKED_ONLY}");
            return Ok(checked);
        }
        println!("{COMPATIBILITY_NOTICE}");
        println!("{CHECKED_ONLY}");
        return Ok(checked);
    }
    if mode == Mode::Primary {
        link.command(":SYSTem:LANGuage \"INSTALL\"")?;
        link.settle()?;
    }
    let suffix = before
        .firmware
        .rsplit_once('-')
        .expect("validated revision")
        .1;
    // Boot flash survives upgrades, so the installer need not be the one
    // bundled with the running primary. receiver checks its model/layout
    // allowlist membership; here we check the transition and suffix.
    let (installer, mode, installed) = receiver(link, catalog, Some(&before.serial))?;
    ensure!(
        mode == Mode::Installer
            && installer
                .firmware
                .rsplit_once('-')
                .map(|(_, suffix)| suffix)
                == Some(suffix),
        "unexpected installer: {installer}"
    );
    no_error(link)?;
    if catalog.is_some() {
        println!("{COMPATIBILITY_NOTICE}");
    } else {
        println!("{GIVEN_NOTICE}");
        if let Some(note) = boot_differs(image.bytes(), installed) {
            println!("{note}");
        }
    }
    program(link, Target::new(image.bytes(), installed.layout)).context(
        "flash did not complete; keep the daemon stopped. No automatic retry or reboot was attempted. \
         Rerun with the same image and serial from the installer to erase and start again")?;
    // TEST? 1 reads cached boot flags; it cannot verify a new download.
    // PRIMARY reruns the boot lane checks before jumping into the image.
    link.command(":SYSTem:LANGuage \"PRIMARY\"")?;
    link.settle()?;
    let after = match catalog {
        Some(profile) => {
            let (after, mode, _) = receiver(link, catalog, Some(&before.serial))?;
            let (revision, after_suffix) =
                after.firmware.rsplit_once('-').expect("validated revision");
            ensure!(
                mode == Mode::Primary && revision == profile.revision,
                "{NOT_BOOTED}: {after}; leave daemon stopped"
            );
            if after_suffix != suffix {
                println!(
                    "Booted {}; suffix changed from {suffix} to {after_suffix}.",
                    after.firmware
                );
            }
            after
        }
        None => booted(link, &before.serial)?,
    };
    println!("Verified primary boot: {after}");
    Ok(Outcome {
        layout: installed.layout,
        booted: Some(after),
    })
}

/// The unit after writing an image the catalog lacks: the same serial,
/// in PRIMARY, whatever revision, if any, its primary reports.
fn booted(link: &mut impl Link, serial: &str) -> Result<Identity> {
    let reply = link.command("*IDN?").context(NO_ANSWER)?;
    let after = parse::identity(&reply).context(NO_ANSWER)?;
    if after.serial != serial {
        return Err(CompatibilityError::Serial(after.to_string()).into());
    }
    let language = link.command(":SYSTem:LANGuage?").context(NO_ANSWER)?;
    ensure!(
        language.trim().trim_matches('"') == "PRIMARY",
        "{NOT_BOOTED}: {after}, language {language}; leave daemon stopped"
    );
    Ok(after)
}

/// A line saying that the image's boot region, which a write never
/// touches, differs from the catalog's for the installer the unit
/// runs; none when it does not.
fn boot_differs(image: &[u8], installed: &Profile) -> Option<String> {
    let boot = installed.layout.boot_region();
    (!installed.has_boot_region(image)).then(|| {
        format!(
            "The image's boot region, {:#07x}..{:#07x}, differs from the catalog's for the \
             unit's {} installer; it is not written.",
            boot.start,
            boot.end - 1,
            installed.installer
        )
    })
}

/// This command line again, for a message that says how to finish what
/// was stopped.  A `--capture` file must be new, so it is named again
/// with a suffix.
fn rerun(args: impl Iterator<Item = String>) -> String {
    let mut capture_next = false;
    args.map(|arg| {
        let arg = if capture_next {
            format!("{arg}.rerun")
        } else if let Some(path) = arg.strip_prefix("--capture=") {
            format!("--capture={path}.rerun")
        } else {
            arg
        };
        capture_next = arg == "--capture";
        if arg.contains(char::is_whitespace) {
            format!("{arg:?}")
        } else {
            arg
        }
    })
    .collect::<Vec<_>>()
    .join(" ")
}

fn program(link: &mut impl Link, target: Target) -> Result<()> {
    let written = target.written();
    let start = written.start;
    ensure!(
        !crate::stopping(),
        "stopped on request before erasing; nothing was written"
    );
    eprintln!(
        "Erasing {start:#07x}..{:#07x}; preserving boot flash and EEPROM.",
        written.end - 1
    );
    link.command(":DIAGnostic:ERASe")?;
    ensure!(
        link.command(":DIAGnostic:ERASe?")?.trim().parse::<i32>()? == 1,
        "erase verification failed; no records sent"
    );
    no_error(link)?;
    for (address, record) in target.records() {
        ensure!(
            !crate::stopping(),
            "stopped on request at {address:#07x}: the unit is in the installer with part of \
             the image, and stays there through a power cycle.  To finish, keep the daemon \
             stopped and run again: {}",
            rerun(std::env::args())
        );
        link.command(&format!(":DIAGnostic:DOWNload \"{record}\""))
            .with_context(|| format!("programming record at {address:#07x}"))?;
        // A prompt acknowledges each record. Error queue checks also catch
        // faults when the receiver's prompt is not configured to show them.
        no_error(link).with_context(|| format!("checking record at {address:#07x}"))?;
        if (address - start).is_multiple_of(PROGRESS_INTERVAL_BYTES) {
            eprintln!(
                "Programmed through {:#07x} ({:.0}%)",
                address + RECORD_SIZE - 1,
                100.0 * (address + RECORD_SIZE - start) as f64 / written.len() as f64
            );
        }
    }
    no_error(link)?;
    Ok(())
}

/// Check the image, and with a device the receiver; with `--write`,
/// flash it.  A transcript, when asked for, is a new file: an existing
/// one is never overwritten.
pub(crate) fn run(
    args: &FlashArgs,
    serial: Option<&Serial>,
    device: Option<&str>,
    baud: BaudRate,
    framing: Framing,
    capture: Option<&Path>,
) -> Result<()> {
    let bytes =
        std::fs::read(&args.image).with_context(|| format!("reading {}", args.image.display()))?;
    let image = Image::load(bytes, args.experimental)?;
    println!("Image: {image}");
    let Some(path) = device else {
        ensure!(!args.write, "--write needs --device");
        println!("{INSPECTED_ONLY}");
        return Ok(());
    };
    // Create the transcript before opening the hardware; an existing file
    // or unwritable destination must never fail after erase.
    let capture = capture.map(crate::transcript).transpose()?;
    // A write stops at a record boundary on Ctrl-C, not in the middle
    // of one, and says how to finish.
    if args.write {
        crate::stop_on_interrupt()?;
    }
    eprintln!("Opening only {path}; its daemon must be stopped.");
    let config = Config {
        timeout: COMMAND_TIMEOUT,
        ..Config::default()
    };
    let settings = Settings {
        path: path.to_owned(),
        baud,
        framing,
        read_timeout: SERIAL_READ_TIMEOUT,
    };
    let port = open(&settings, &config, capture)?;
    let mut session = Session::new(port, config.clone());
    session.sync()?;
    let image = Candidate::from(&image);
    let outcome = flash(&mut session, image, args.write, serial.map(Serial::as_str))?;
    if !args.write || args.no_readback {
        return Ok(());
    }
    if let Some(after) = &outcome.booted {
        let primary = match after.firmware.rsplit_once('-') {
            Some((revision, _)) if !revision.is_empty() => revision,
            _ => &after.firmware,
        };
        if console::exit_for(&after.model, primary).is_none() {
            println!(
                "No installer exit is known for {} {primary}: the readback leaves the console \
                 with halt only, and a power cycle if that fails.",
                after.model
            );
        }
    }
    readback(
        session.into_transport(),
        Target::new(image.bytes(), outcome.layout),
        config,
    )
}

/// Open the receiver at the line settings it answers at -- `settings`,
/// or the ones the probe finds -- recording the exchange to `capture`
/// when given.  The probe runs before anything that could change the
/// unit, and reads the errors its garbled bytes leave off the queue.
fn open(
    settings: &Settings,
    config: &Config,
    capture: Option<std::fs::File>,
) -> Result<Box<dyn Transport>> {
    let found = answering(settings, config)
        .with_context(|| format!("no receiver answered on {}", settings.path))?;
    if let Some(report) = found.report {
        eprintln!("{report}");
    }
    held(&found.strays);
    let port = transport::open(&found.settings)?;
    Ok(match capture {
        Some(file) => Box::new(TeeTransport::new(port, file)),
        None => port,
    })
}

/// Read the written range back through the debug console and compare
/// it with the image, then return the port to SCPI as `read-flash`
/// does.  The boot region, which a write never touches, is not read.
fn readback(port: impl Transport, target: Target, config: Config) -> Result<()> {
    let written = target.written();
    eprintln!("Reading the written flash back through the debug console.");
    let (summary, identity) = console::read_and_return(
        port,
        Region::new(u32::try_from(written.start)?, u32::try_from(written.len())?)?,
        &mut std::io::sink(),
        Some(target.written_bytes()),
        |progress| {
            if let Progress::Read { done, elapsed, .. } = progress {
                eprintln!("Read back {done:#07x} in {} s", elapsed.as_secs());
            }
        },
        &*crate::stop_on_interrupt()?,
        config,
    )
    .context("readback did not complete; the flash was already verified to boot")?;
    ensure!(
        summary.differing.is_empty(),
        "flash differs from the image in the 1 KiB blocks at {:#x?}; {identity}",
        summary.differing
    );
    println!(
        "Read back the {:#x} bytes written, {:#07x}..{:#07x}, in {} s: identical to the \
         image. {identity}",
        written.len(),
        written.start,
        written.end - 1,
        summary.took.as_secs()
    );
    Ok(())
}

#[cfg(test)]
mod tests;
