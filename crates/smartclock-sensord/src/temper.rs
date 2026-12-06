//! `TEMPerGold` and `TEMPerHUM` USB sticks from `PCsensor`, spoken to directly
//! through `temper-hid`: on Linux over hidraw, on Windows over hidapi.
//!
//! A stick is held open between reads, which holds its lock -- another
//! process opening it is refused -- and spares the second it takes to
//! settle after each open.  After a failed read it is closed and looked
//! for again on the next, so one unplugged and plugged back in is
//! picked up.

use std::error::Error;
use std::fmt::Display;
use std::fmt::Formatter;
use std::iter::successors;
use std::mem::Discriminant;
use std::mem::discriminant;
use std::path::Path;
use std::path::PathBuf;

use temper_hid::hid;
use temper_hid::hid::Device;
use temper_hid::protocol;
use temper_hid::protocol::Stick;

use crate::sensor::ConfigError;
use crate::sensor::Measure;
use crate::sensor::Name;
use crate::sensor::Quantity;
use crate::sensor::ReadError;
use crate::sensor::Source;

/// What a stick configured without a path is described as.
const FIRST_FOUND: &str = "the first TEMPer stick found";

/// One configured stick.
#[derive(Debug)]
pub struct Temper {
    name: Name,
    /// The stick's node, or `None` for the first found that no other
    /// process holds.
    path: Option<PathBuf>,
    /// How it was configured, for the log.
    origin: String,
    /// The stick, while it is open.
    open: Option<Open>,
    /// Whether finding the first of several has been said already.
    told_several: bool,
    /// The node and firmware the journal last said were opened, until a
    /// read succeeds, so a stick reopened after every failed read is
    /// not said to be opened each time.
    told_opened: Option<(PathBuf, String)>,
}

/// A stick being read.
#[derive(Debug)]
struct Open {
    stick: Stick<Device>,
    /// Its firmware's name for itself, which says the model.
    firmware: String,
}

/// Parse a stick configured as `NAME` or `NAME=PATH`.
pub fn parse(spec: &str) -> Result<Temper, ConfigError> {
    let (name, path) = match spec.split_once('=') {
        Some((_, "")) => return Err(ConfigError::Form(spec.to_owned())),
        Some((name, path)) => (name, Some(PathBuf::from(path.trim()))),
        None => (spec, None),
    };
    let origin = path
        .as_ref()
        .map_or_else(|| FIRST_FOUND.to_owned(), |path| path.display().to_string());
    Ok(Temper {
        name: Name::new(name.trim())?,
        path,
        origin,
        open: None,
        told_several: false,
        told_opened: None,
    })
}

impl Temper {
    /// The stick, opened now if it is not open already.
    fn opened(&mut self) -> Result<&mut Open, ReadError> {
        let open = match self.open.take() {
            Some(open) => open,
            None => self.open_now()?,
        };
        Ok(self.open.insert(open))
    }

    /// Open the stick, as configured, and ask what it is.
    fn open_now(&mut self) -> Result<Open, ReadError> {
        let (path, mut stick) = match &self.path {
            Some(path) => (path.clone(), Stick::open(path)?),
            None => self.first_free()?,
        };
        let firmware = stick.firmware()?.to_string();
        if self.tell_opened(&path, &firmware) {
            eprintln!(
                "smartclock-sensord: {}: opened {} ({firmware})",
                self.name,
                path.display()
            );
        }
        Ok(Open { stick, firmware })
    }

    /// Note that `path` was opened as `firmware`, and whether that is
    /// news to the journal.
    fn tell_opened(&mut self, path: &Path, firmware: &str) -> bool {
        let opened = (path.to_path_buf(), firmware.to_owned());
        let news = self.told_opened.as_ref() != Some(&opened);
        self.told_opened = Some(opened);
        news
    }

    /// The first stick no other process holds, saying once if there
    /// were several to choose from.
    fn first_free(&mut self) -> Result<(PathBuf, Stick<Device>), ReadError> {
        let found = hid::discover()?;
        if found.len() > 1 && !self.told_several {
            self.told_several = true;
            let paths: Vec<String> = found.iter().map(|p| p.display().to_string()).collect();
            eprintln!(
                "smartclock-sensord: {}: several TEMPer sticks found, taking the first free: {}",
                self.name,
                paths.join(", ")
            );
        }
        let mut refused = None;
        for path in found {
            match Stick::open(&path) {
                Ok(stick) => return Ok((path, stick)),
                Err(e) => refused = Some(e),
            }
        }
        Err(refused.unwrap_or(hid::Error::NotFound).into())
    }
}

impl Source for Temper {
    fn name(&self) -> &Name {
        &self.name
    }

    fn origin(&self) -> &str {
        &self.origin
    }

    /// Temperature; humidity too, found on the first read of a stick
    /// that measures it.
    fn quantities(&self) -> Vec<Quantity> {
        vec![Quantity::Temperature]
    }

    fn read(&mut self) -> Result<Vec<Measure>, ReadError> {
        let open = self.opened()?;
        let reading = match open.stick.reading() {
            Ok(reading) => reading,
            Err(e) => {
                self.open = None;
                return Err(e.into());
            }
        };
        self.told_opened = None;
        let temperature = Measure {
            quantity: Quantity::Temperature,
            value: reading.inner.temperature.get(),
        };
        let humidity = reading.inner.humidity.map(|humidity| Measure {
            quantity: Quantity::Humidity,
            value: humidity.get(),
        });
        Ok(std::iter::once(temperature).chain(humidity).collect())
    }

    fn device(&self) -> Option<String> {
        self.open.as_ref().map(|open| open.firmware.clone())
    }
}

/// Why a stick could not be found, opened or read, as `temper-hid` said.
/// It displays as one line, with every cause under it.
#[derive(Debug)]
pub enum StickError {
    /// Finding or opening it.
    Hid(hid::Error),
    /// Asking it what it is or what it reads.
    Protocol(protocol::Error),
}

/// Which variant of `temper-hid`'s error a [`StickError`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StickVariant {
    /// A variant of [`hid::Error`].
    Hid(Discriminant<hid::Error>),
    /// A variant of [`protocol::Error`].
    Protocol(Discriminant<protocol::Error>),
}

impl StickError {
    /// `temper-hid`'s error.
    pub(crate) fn inner(&self) -> &(dyn Error + 'static) {
        match self {
            Self::Hid(error) => error,
            Self::Protocol(error) => error,
        }
    }

    /// Which variant of `temper-hid`'s error it is.
    pub(crate) fn variant(&self) -> StickVariant {
        match self {
            Self::Hid(error) => StickVariant::Hid(discriminant(error)),
            Self::Protocol(error) => StickVariant::Protocol(discriminant(error)),
        }
    }
}

impl Display for StickError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let error = self.inner();
        write!(f, "{error}")?;
        for cause in successors(error.source(), |&cause| cause.source()) {
            write!(f, ": {cause}")?;
        }
        Ok(())
    }
}

impl From<hid::Error> for ReadError {
    fn from(error: hid::Error) -> Self {
        Self::Stick(StickError::Hid(error))
    }
}

impl From<protocol::Error> for ReadError {
    fn from(error: protocol::Error) -> Self {
        Self::Stick(StickError::Protocol(error))
    }
}

#[cfg(test)]
mod tests {
    use super::FIRST_FOUND;
    use super::parse;
    use crate::sensor::ConfigError;
    use crate::sensor::Quantity;
    use crate::sensor::ReadError;
    use crate::sensor::Source;
    #[cfg(target_os = "linux")]
    use std::env;
    #[cfg(target_os = "linux")]
    use std::fs;
    #[cfg(target_os = "linux")]
    use std::fs::File;
    #[cfg(target_os = "linux")]
    use std::fs::Permissions;
    use std::io;
    #[cfg(target_os = "linux")]
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::Path;
    #[cfg(target_os = "linux")]
    use std::process;
    use std::time::Duration;
    use temper_hid::protocol;
    use temper_hid::protocol::Report;
    use temper_hid::protocol::Stick;
    use temper_hid::protocol::Transport;

    /// A file mode granting no one anything.
    #[cfg(target_os = "linux")]
    const NO_PERMISSION: u32 = 0o000;

    /// A stick that answers a query with `reply` and nothing more.
    struct Answering {
        /// What it has still to send, last first.
        reply: Vec<Report>,
        /// Whether it has been asked anything, before which it is quiet,
        /// so the reply is not drained as stale.
        asked: bool,
    }

    impl Transport for Answering {
        fn send(&mut self, _: &Report) -> io::Result<()> {
            self.asked = true;
            Ok(())
        }

        fn receive(&mut self, _: Duration) -> io::Result<Option<Report>> {
            Ok(if self.asked { self.reply.pop() } else { None })
        }
    }

    /// The error from asking the firmware of a stick that sends only
    /// `reports` of the two its reply needs.
    fn short_reply(reports: usize) -> ReadError {
        let reply = vec![Report::default(); reports];
        let mut stick = Stick::new(Answering {
            reply,
            asked: false,
        });
        let error: protocol::Error = stick.firmware().expect_err("a short reply");
        error.into()
    }

    /// The error from opening `path` as a stick.
    #[cfg(target_os = "linux")]
    fn open_failure(path: &Path) -> ReadError {
        let Err(error) = Stick::open(path) else {
            panic!("{} opened", path.display());
        };
        error.into()
    }

    /// The error from opening as a stick a file no one may open, made
    /// for the test `test`, or `None` if this process may open it
    /// anyway, as root may.
    #[cfg(target_os = "linux")]
    fn denied_open(test: &str) -> Option<ReadError> {
        let file = format!("smartclock-sensord-{test}-{}", process::id());
        let path = env::temp_dir().join(file);
        fs::write(&path, b"").expect("a file to deny");
        fs::set_permissions(&path, Permissions::from_mode(NO_PERMISSION)).expect("denied");
        let denied = File::options().read(true).write(true).open(&path).is_err();
        let error = denied.then(|| open_failure(&path));
        fs::remove_file(&path).expect("the file removed");
        error
    }

    #[test]
    fn a_stick_is_named_and_may_be_given_a_path() {
        let first = parse("room").expect("a name alone");
        assert_eq!(first.name().as_str(), "room");
        assert_eq!(first.path, None);
        assert_eq!(first.origin(), FIRST_FOUND);
        let given = parse("bench=/run/temper/bench").expect("a name and a path");
        assert_eq!(given.path.as_deref(), Some(Path::new("/run/temper/bench")));
        assert_eq!(given.origin(), "/run/temper/bench");
        assert_eq!(given.quantities(), vec![Quantity::Temperature]);
        assert!(matches!(parse("Room"), Err(ConfigError::Name(_))));
        assert!(matches!(parse("room="), Err(ConfigError::Form(_))));
    }

    #[test]
    fn a_stick_reopened_while_failing_is_said_to_be_opened_once() {
        let mut stick = parse("room").expect("a name alone");
        let path = Path::new("/dev/hidraw7");
        let other = Path::new("/dev/hidraw8");
        assert!(stick.tell_opened(path, "TEMPer2_V4.1"));
        assert!(!stick.tell_opened(path, "TEMPer2_V4.1"));
        assert!(stick.tell_opened(other, "TEMPer2_V4.1"));
        assert!(stick.tell_opened(other, "TEMPerGold_V3.5"));
        assert!(!stick.tell_opened(other, "TEMPerGold_V3.5"));
        stick.told_opened = None;
        assert!(stick.tell_opened(other, "TEMPerGold_V3.5"));
    }

    #[test]
    fn a_stick_error_reads_as_one_line_with_its_causes() {
        assert_eq!(
            short_reply(1).to_string(),
            "reply to the firmware query: expected 2 reports, got 1"
        );
        #[cfg(target_os = "linux")]
        assert_eq!(
            open_failure(Path::new("/nonexistent/hidraw7")).to_string(),
            "opening /nonexistent/hidraw7: No such file or directory (os error 2)"
        );
        #[cfg(target_os = "linux")]
        if let Some(denied) = denied_open("one_line") {
            assert!(
                denied
                    .to_string()
                    .ends_with(": Permission denied (os error 13)")
            );
        }
    }

    #[test]
    fn a_stick_error_differs_by_variant_and_os_error_not_by_detail() {
        assert_eq!(short_reply(0).reason(), short_reply(1).reason());
        #[cfg(target_os = "linux")]
        {
            let missing = open_failure(Path::new("/nonexistent/hidraw7")).reason();
            let elsewhere = open_failure(Path::new("/nonexistent/hidraw8")).reason();
            assert_eq!(missing, elsewhere);
            assert_ne!(missing, short_reply(1).reason());
            if let Some(denied) = denied_open("variant") {
                assert_ne!(denied.reason(), short_reply(1).reason());
                assert_ne!(denied.reason(), missing);
            }
        }
    }
}
