//! `flash`: loading firmware through the installer over the direct
//! port.  Protocol: 097-59551-02, 4-15, 5-89 to 5-91 and appendix C;
//! model-specific bounds and checks: docs/flasher.md.

use std::fmt::Display;
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context as _;
use anyhow::Result;
use anyhow::anyhow;
use anyhow::bail;
use anyhow::ensure;
use smartclock::attach::answering;
use smartclock::console;
use smartclock::console::LANGUAGE_SETTLE;
use smartclock::console::Progress;
use smartclock::console::Region;
use smartclock::error::Error as SessionError;
use smartclock::parse;
use smartclock::parse::Identity;
use smartclock::session::Config;
use smartclock::session::QueueEnd;
use smartclock::session::Session;
use smartclock::transport;
use smartclock::transport::Address;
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
/// "Configuration memory lost", which a primary may queue when it
/// finds no settings of its own and takes its defaults (097-59551-02
/// A-9; docs/firmware/storage.md, "The NV register").
const CONFIGURATION_LOST: i32 = -315;
const SETTINGS_DEFAULTED: &str = "Note: the new firmware's first start queued -315, configuration \
     memory lost: it did not take over the settings kept by another firmware and runs on its \
     defaults.  The image is not affected; smartclock-cli restore-settings brings back settings \
     saved before.";
const GIVEN_NOTICE: &str = "Receiver checks passed; the image's content is not checked.";
const GIVEN_OVERRIDDEN_NOTICE: &str = "Receiver checks passed but for those printed under \
     --experimental; the image's content is not checked.";
/// [`CHECKED_ONLY`] without its verdict: for an image the catalog lacks,
/// or a run that went on past a check under `--experimental`.
const PLAIN_CHECKED_ONLY: &str = "Check only: no language change, erase or programming; \
     nothing was written.  --write writes the image.";
const INSTALL_SENT_IN_INSTALLER: &str = "this run sent :SYSTem:LANGuage \"INSTALL\" and the \
     unit now reports language INSTALL; :SYSTem:LANGuage \"PRIMARY\" returns it to its primary";
/// How a line names a revision suffix that is not there.
const NO_SUFFIX: &str = "none";
/// The manufacturers whose receivers the catalog's images are for.
const MANUFACTURERS: [&str; 2] = ["HEWLETT-PACKARD", "SYMMETRICOM"];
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
    /// layout of the receiver's firmware or of the installer a unit
    /// running firmware the catalog lacks enters, and go on past the
    /// receiver-state checks and a catalog image's model, printing what
    /// they found.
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
    /// Read the error queue until it is empty, returning what it held.
    fn take_queued(&mut self) -> Result<Vec<ErrorEntry>>;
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
    /// The lines printed for what the run went on past under
    /// `--experimental`.
    #[cfg(test)]
    overridden: Vec<String>,
    /// Whether the written image's first start said it lost the settings.
    #[cfg(test)]
    defaulted: bool,
}

/// Compatibility failures.  No write option goes past them, and
/// `--experimental` only past those about the receiver's state and a
/// catalog image's model.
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
    #[error("installer not in the catalog, so no flash layout to write: {0}")]
    Installer(String),
    #[error("the unit reported model {before} before INSTALL and {after} after: {identity}")]
    InstallerModel {
        before: String,
        after: String,
        identity: String,
    },
}

/// Under `--experimental`, what the receiver-state checks found that the
/// run went on past, each line printed once, when first found.
#[derive(Debug)]
struct Overrides {
    /// Whether the run was given `--experimental`.
    experimental: bool,
    /// The lines printed so far.
    printed: Vec<String>,
}

impl Overrides {
    fn new(experimental: bool) -> Self {
        Self {
            experimental,
            printed: Vec::new(),
        }
    }

    /// Print `found`, unless it already was.
    fn note(&mut self, found: impl Display) {
        let line = format!("--experimental: {found}.");
        if !self.printed.contains(&line) {
            println!("{line}");
            self.printed.push(line);
        }
    }

    /// Refuse with `refusal`, or under `--experimental` print `found`
    /// and go on.
    fn refuse(&mut self, refusal: anyhow::Error, found: impl Display) -> Result<()> {
        if !self.experimental {
            return Err(refusal);
        }
        self.note(found);
        Ok(())
    }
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

    fn take_queued(&mut self) -> Result<Vec<ErrorEntry>> {
        let mut taken = Vec::new();
        let end = self.empty_errors(|entry| taken.push(entry))?;
        emptied(&end)?;
        Ok(taken)
    }
}

/// Refuse a reading of the error queue that did not end empty.
fn emptied(end: &QueueEnd) -> Result<()> {
    match end {
        QueueEnd::Empty => Ok(()),
        QueueEnd::Unreadable(answer) => {
            bail!("the error queue answered {answer:?}, which is not an error entry")
        }
        QueueEnd::Unfinished => {
            bail!("the error queue still held errors after as many reads as it has room for")
        }
    }
}

/// The firmware field of an identity: its revision and its one-letter
/// suffix, `3704` and `C` of `3704-C`.  Without such a suffix the
/// revision is the whole field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Revision<'a> {
    /// The revision, without its suffix.
    base: &'a str,
    /// The one uppercase letter after the last `-`, if there is one.
    suffix: Option<&'a str>,
}

impl<'a> Revision<'a> {
    fn of(firmware: &'a str) -> Self {
        match firmware.rsplit_once('-') {
            Some((base, suffix))
                if suffix.len() == 1 && suffix.bytes().all(|byte| byte.is_ascii_uppercase()) =>
            {
                Self {
                    base,
                    suffix: Some(suffix),
                }
            }
            _ => Self {
                base: firmware,
                suffix: None,
            },
        }
    }
}

/// A catalog profile of `model`: every one of a model has the same flash
/// layout.
fn model_profile(model: &str) -> Option<&'static Profile> {
    PROFILES.iter().find(|profile| profile.model == model)
}

/// Check the unit, and its model and layout against `catalog`, the
/// catalog image's profile when there is one; return the profile its
/// running primary or installer matched.  Under `--experimental` that
/// is none for a primary the catalog lacks on a unit of a catalog model,
/// the receiver-state checks and a catalog image's model print what
/// they found and go on, and the layout is still compared.  Given
/// `model`, the model the unit reported before INSTALL, it must report
/// the same.
fn receiver(
    link: &mut impl Link,
    catalog: Option<&'static Profile>,
    model: Option<&str>,
    serial: Option<&str>,
    overrides: &mut Overrides,
) -> Result<(Identity, Mode, Option<&'static Profile>)> {
    let id = parse::identity(&link.command("*IDN?")?)?;
    let manufacturer = MANUFACTURERS.contains(&id.manufacturer.as_str());
    if !manufacturer && overrides.experimental {
        overrides.note(format_args!(
            "manufacturer {} is not {}",
            id.manufacturer,
            MANUFACTURERS.join(" or ")
        ));
    }
    let known = manufacturer || overrides.experimental;
    match catalog {
        Some(image) if !known || (id.model != image.model && !overrides.experimental) => {
            return Err(CompatibilityError::Model {
                expected: image.model,
                actual: id.to_string(),
            }
            .into());
        }
        None if !known => return Err(CompatibilityError::Manufacturer(id.to_string()).into()),
        _ => {}
    }
    if let Some(before) = model
        && before != id.model
    {
        return Err(CompatibilityError::InstallerModel {
            before: before.to_owned(),
            after: id.model.clone(),
            identity: id.to_string(),
        }
        .into());
    }
    if let Some(image) = catalog
        && image.model != id.model
    {
        overrides.note(format_args!(
            "image is for {}, receiver is model {}",
            image.model, id.model
        ));
    }
    if id.serial.is_empty() || serial.is_some_and(|serial| serial != id.serial) {
        return Err(CompatibilityError::Serial(id.to_string()).into());
    }
    let Revision {
        base: revision,
        suffix,
    } = Revision::of(&id.firmware);
    if suffix.is_none() {
        overrides.refuse(
            CompatibilityError::Revision(id.to_string()).into(),
            format_args!("revision has no one-letter suffix: {id}"),
        )?;
    }
    let running = match PROFILES.iter().find(|profile| {
        profile.model == id.model && (profile.revision == revision || profile.installer == revision)
    }) {
        Some(profile) => Some(profile),
        None if overrides.experimental && model_profile(&id.model).is_some() => None,
        None => return Err(CompatibilityError::Revision(id.to_string()).into()),
    };
    // A primary the catalog lacks has its model's layout, which every
    // catalog profile of the model shares.
    if let (Some(image), Some(unit)) = (catalog, running.or_else(|| model_profile(&id.model)))
        && image.layout != unit.layout
    {
        return Err(CompatibilityError::Layout.into());
    }
    let language = link.command(":SYSTem:LANGuage?")?;
    let answered = match language.trim().trim_matches('"') {
        "PRIMARY" => Some(Mode::Primary),
        "INSTALL" => Some(Mode::Installer),
        _ => None,
    };
    let mode = match (answered, running) {
        (Some(Mode::Primary), Some(profile)) if revision == profile.revision => Mode::Primary,
        (Some(Mode::Installer), Some(profile)) if revision == profile.installer => Mode::Installer,
        (Some(Mode::Primary), None) => Mode::Primary,
        (Some(Mode::Installer), None) => {
            return Err(CompatibilityError::Installer(id.to_string()).into());
        }
        _ => {
            let refusal = CompatibilityError::Language {
                identity: id.to_string(),
                language,
            };
            // The interpreter that answered decides what is sent next.
            let Some(mode) = answered.filter(|_| overrides.experimental) else {
                return Err(refusal.into());
            };
            overrides.note(refusal);
            mode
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
    let mut overrides = Overrides::new(image.experimental());
    let (before, mode, running) = receiver(link, catalog, None, serial, &mut overrides)?;
    println!("Receiver: {before}; mode {mode:?}");
    if running.is_none() {
        overrides.note(format_args!(
            "running firmware {} is not in the catalog; a write takes the flash layout from \
             the installer it enters",
            before.firmware
        ));
    }
    if overrides.experimental {
        let earlier: Vec<_> = link
            .take_strays()
            .into_iter()
            .chain(link.take_queued()?)
            .collect();
        if !earlier.is_empty() {
            overrides.note(format_args!(
                "the receiver held errors from before this run: {}",
                listed(&earlier)
            ));
        }
    } else {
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
            listed(&earlier)
        );
    }
    if !write {
        if catalog.is_none() {
            println!("{}", given_notice(&overrides));
            println!("{PLAIN_CHECKED_ONLY}");
        } else {
            println!("{COMPATIBILITY_NOTICE}");
            println!(
                "{}",
                if overrides.printed.is_empty() {
                    CHECKED_ONLY
                } else {
                    PLAIN_CHECKED_ONLY
                }
            );
        }
        return Ok(Outcome {
            layout: running
                .or_else(|| model_profile(&before.model))
                .expect("a catalog model")
                .layout,
            booted: None,
            #[cfg(test)]
            overridden: overrides.printed,
            #[cfg(test)]
            defaulted: false,
        });
    }
    let sent_install = mode == Mode::Primary;
    if sent_install {
        link.command(":SYSTem:LANGuage \"INSTALL\"")?;
        link.settle()?;
    }
    let suffix = Revision::of(&before.firmware).suffix;
    // Boot flash survives upgrades, so the installer need not be the one
    // bundled with the running primary. receiver checks its model/layout
    // allowlist membership; here we check the transition and suffix.
    let found = receiver(
        link,
        catalog,
        Some(&before.model),
        Some(&before.serial),
        &mut overrides,
    );
    let (installer, mode, installed) = match found {
        Err(error)
            if sent_install
                && matches!(
                    error.downcast_ref::<CompatibilityError>(),
                    Some(CompatibilityError::Installer(_))
                ) =>
        {
            return Err(error.context(INSTALL_SENT_IN_INSTALLER));
        }
        found => found?,
    };
    let unexpected = || anyhow!("unexpected installer: {installer}");
    let Some(installed) = installed.filter(|_| mode == Mode::Installer) else {
        if sent_install {
            bail!(
                "this run sent :SYSTem:LANGuage \"INSTALL\" and the unit still reports \
                 language PRIMARY: {installer}; nothing was erased"
            );
        }
        return Err(unexpected());
    };
    let installer_suffix = Revision::of(&installer.firmware).suffix;
    if installer_suffix != suffix {
        overrides.refuse(
            unexpected(),
            format_args!(
                "revision suffix changed from {} to {} on entering the installer: {installer}",
                shown(suffix),
                shown(installer_suffix)
            ),
        )?;
    }
    no_error(link)?;
    if catalog.is_some() {
        println!("{COMPATIBILITY_NOTICE}");
    } else {
        println!("{}", given_notice(&overrides));
        if let Some(note) = boot_differs(image.bytes(), installed) {
            println!("{note}");
        }
    }
    program(link, Target::new(image.bytes(), installed.layout)).context(
        "flash did not complete; keep the daemon stopped. No automatic retry or reboot was attempted. \
         Rerun with the same image and serial from the installer to erase and start again")?;
    // TEST? 1 reads cached boot flags; it cannot verify a new download.
    // PRIMARY reruns the boot lane checks before jumping into the image.
    let defaulted = start_primary(link)?;
    link.settle()?;
    let after = match catalog {
        Some(profile) => {
            let (after, mode, _) =
                receiver(link, catalog, None, Some(&before.serial), &mut overrides)?;
            let Revision {
                base: revision,
                suffix: after_suffix,
            } = Revision::of(&after.firmware);
            ensure!(
                mode == Mode::Primary && revision == profile.revision,
                "{NOT_BOOTED}: {after}; leave daemon stopped"
            );
            if after_suffix != suffix {
                println!(
                    "Booted {}; suffix changed from {} to {}.",
                    after.firmware,
                    shown(suffix),
                    shown(after_suffix)
                );
            }
            after
        }
        None => booted(link, &before.serial)?,
    };
    println!("Verified primary boot: {after}");
    let defaulted = defaulted || link.take_strays().iter().any(configuration_lost);
    if defaulted {
        println!("{SETTINGS_DEFAULTED}");
    }
    Ok(Outcome {
        layout: installed.layout,
        booted: Some(after),
        #[cfg(test)]
        overridden: overrides.printed,
        #[cfg(test)]
        defaulted,
    })
}

/// Whether an error is [`CONFIGURATION_LOST`].
fn configuration_lost(error: &ErrorEntry) -> bool {
    error.code == CONFIGURATION_LOST
}

/// Start the primary just written.  The installer gives no prompt after
/// this command, so the one that ends it is the new primary's first,
/// and an error it shows is from that primary's start.  Returns whether
/// that was [`CONFIGURATION_LOST`]; with any other error, alone or
/// beside it, this fails.
fn start_primary(link: &mut impl Link) -> Result<bool> {
    // Whatever was set aside before is not the start's.
    link.take_strays();
    let Err(error) = link.command(":SYSTem:LANGuage \"PRIMARY\"") else {
        return Ok(false);
    };
    if !matches!(
        error.downcast_ref::<SessionError>(),
        Some(SessionError::Device {
            code: CONFIGURATION_LOST,
            ..
        })
    ) {
        return Err(error);
    }
    let others = link.take_strays();
    ensure!(
        others.iter().all(configuration_lost),
        "{error}; and before it: {}",
        listed(&others)
    );
    Ok(true)
}

/// A revision suffix as a line names it.
fn shown(suffix: Option<&str>) -> &str {
    suffix.unwrap_or(NO_SUFFIX)
}

/// Errors as a refusal or a printed line lists them.
fn listed(errors: &[ErrorEntry]) -> String {
    errors
        .iter()
        .map(|e| format!("{} {}", e.code, e.message))
        .collect::<Vec<_>>()
        .join("; ")
}

/// The line saying the receiver's checks passed for an image the catalog
/// lacks, and, when the run went on past any, that it did.
fn given_notice(overrides: &Overrides) -> &'static str {
    if overrides.printed.is_empty() {
        GIVEN_NOTICE
    } else {
        GIVEN_OVERRIDDEN_NOTICE
    }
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
        device: Address::parse(path),
        baud,
        framing,
        read_timeout: SERIAL_READ_TIMEOUT,
    };
    let port = open(&settings, &config, capture)?;
    let mut session = Session::new(port, config.clone());
    session.sync()?;
    let image = Candidate::new(&image, args.experimental);
    let outcome = flash(&mut session, image, args.write, serial.map(Serial::as_str))?;
    if !args.write || args.no_readback {
        return Ok(());
    }
    if let Some(notice) = outcome
        .booted
        .as_ref()
        .and_then(|after| no_exit_notice(image.catalog(), after))
    {
        println!("{notice}");
    }
    readback(
        session.into_transport(),
        Target::new(image.bytes(), outcome.layout),
        config,
    )
}

/// The line saying that no installer exit is known for the primary
/// written, a catalog image's by its profile, `catalog`, any other by
/// what the unit reports after the write, `after`; none when one is.  A
/// catalog image's primary is the revision the unit reports, which the
/// write checked, while its model may be the unit's: the console finds
/// an exit by the code in flash.
fn no_exit_notice(catalog: Option<&Profile>, after: &Identity) -> Option<String> {
    let (model, primary) = match catalog {
        Some(profile) => (profile.model, profile.revision),
        None => (
            after.model.as_str(),
            match after.firmware.rsplit_once('-') {
                Some((revision, _)) if !revision.is_empty() => revision,
                _ => &after.firmware,
            },
        ),
    };
    console::exit_for(model, primary).is_none().then(|| {
        format!(
            "No installer exit is known for {model} {primary}: the readback leaves the console \
             with halt only, and a power cycle if that fails."
        )
    })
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
        .with_context(|| format!("no receiver answered on {}", settings.device))?;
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
