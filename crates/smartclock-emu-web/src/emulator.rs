//! The emulator's run as a browser hosts it (`Emulator`): started from
//! command-line-style arguments, parsed by the native command line's
//! rules for the options every host takes (`options::RunOptions`), and
//! from files given as bytes; stepped a frame at a time to the page's
//! clock, the page's default sequence (`sequence`) looking at it after
//! each frame; the panel page's requests answered; the EEPROM's cells
//! and protection given back to keep.

use std::path::Path;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use clap::Parser;
use smartclock::http::Request;
use smartclock::http::Response;
use smartclock_emu::config::Eeprom;
use smartclock_emu::config::HostPort;
use smartclock_emu::config::RunConfig;
use smartclock_emu::fast_forward::Report;
use smartclock_emu::fast_forward::Target;
use smartclock_emu::files::Files;
use smartclock_emu::files::InMemory;
use smartclock_emu::mc683xx::KeptEeprom;
use smartclock_emu::mc683xx::Run;
use smartclock_emu::mc683xx::Step;
use smartclock_emu::options::RunOptions;
use smartclock_emu::panel::routes::Shared;
use smartclock_emu::panel::routes::takes_over;
use smartclock_emu::run::Speed;

use crate::bindings::MILLISECONDS_PER_SECOND;
use crate::error::Error;
use crate::host::Browser;
use crate::sequence::Phase;
use crate::sequence::Sequence;
use crate::sequence::early;

/// The directory the model's board file is in, among the files given,
/// without `--board`: the static build's, as the repository's.
const BOARDS: &str = "boards";

/// The address the panel page is served at, which nothing listens on:
/// the page's requests are answered in the page.
const PAGE: &str = "page";

/// The least of the most a frame runs, milliseconds of the page's clock
/// at the run's speed: three of a 60 Hz display's frames, so that a
/// board fallen behind catches up, a frame's work still bounded; what it
/// leaves is owed, and dropped only past `OWED_MOST` (`Run::step_frame`),
/// a tab that was hidden, whose frames stopped, or one that cannot keep
/// up.
const FRAME_LIMIT_MS: f64 = 50.0;

/// How many of the intervals since the last frame a frame may run, at
/// the run's speed, past `FRAME_LIMIT_MS`: a page whose frames come
/// slower than its limit, a display or a throttled timer at 15 Hz,
/// runs each interval and owes none, and makes up what it owes at an
/// interval a frame.
const CATCH_UP: f64 = 2.0;

/// The longest interval since the last frame `CATCH_UP` counts,
/// milliseconds: a 10 Hz display's frame; a longer gap is a hitch or a
/// hidden tab, which a frame does not run at once.
const INTERVAL_MOST_MS: f64 = 100.0;

/// The board time a frame runs at `Speed::Max`, milliseconds: a slice
/// of a display's frame's work, the page calling again while its frame
/// has time left.
const FLAT_OUT_FRAME_MS: f64 = 20.0;

/// Picoseconds a millisecond, as the board counts its time.
const PICOSECONDS_PER_MILLISECOND: f64 = 1e9;

/// The command line a browser's run takes: the image by its path among
/// the files given, the EEPROM's protection kept, and the options every
/// host takes.  The EEPROM's cells are the board file's EEPROM image,
/// among the files: the dump, or the cells a run before kept.
#[derive(Debug, Parser)]
#[command(name = "smartclock-emu-web", no_binary_name = true)]
struct WebCli {
    /// The full 512 KiB flash image, its path among the files.
    image: PathBuf,
    /// Whether the EEPROM's software data protection is on at the start,
    /// as a run before kept it (`Emulator::eeprom`); without, the board
    /// file's.
    #[arg(long, value_name = "BOOL")]
    eeprom_protected: Option<bool>,
    /// The page's default sequence: the 58503A's power-up shown at the
    /// run's speed through its banner's scroll, then the warm-up skipped
    /// and the run fast-forwarded to the lock; without `--gps-start` the
    /// synthetic engine's start put early by what a host of unbounded
    /// speed would gain, and the run flat out after the lock until the
    /// receiver's clock is on the browser's (docs/emulator.md, "In a
    /// browser").
    #[arg(long, conflicts_with = "fast_forward")]
    fast_forward_after_boot: bool,
    /// The options every host takes.
    #[command(flatten)]
    run: RunOptions,
}

/// A run in a browser.
#[derive(Debug)]
pub struct Emulator {
    /// The run.
    run: Run,
    /// The panel page's answers.
    page: Shared,
    /// The page's clock's latest reading, from its own origin: the
    /// frames are stepped to it and the page's requests answered at it.
    wall: Duration,
    /// The page's default sequence, with `--fast-forward-after-boot`.
    sequence: Option<Sequence>,
    /// The synthetic engine's UTC at the run's start.
    gps_start: jiff::Timestamp,
    /// UTC at the page's clock's origin, its reading zero: the
    /// browser's clock is it plus the page's clock's latest reading.
    clock_origin: jiff::Timestamp,
}

impl Emulator {
    /// The run `arguments` ask for, as the command line's, without the
    /// program's name, its files read from `files`, its host port the
    /// panel page's console and its EEPROM in memory, from the board
    /// file's image among `files`; the synthetic engine's start `--gps-start` or
    /// the host's clock's reading `now`, UTC.
    ///
    /// # Errors
    ///
    /// Arguments the command line refuses, a file not given, a run that
    /// cannot be, or its board not built.
    pub fn start(
        arguments: &[String],
        files: InMemory,
        now: jiff::Timestamp,
    ) -> Result<Self, Error> {
        let cli = WebCli::try_parse_from(arguments)?;
        let read = |path: &Path| {
            files.read(path).map_err(|source| Error::File {
                path: path.to_owned(),
                source,
            })
        };
        let image = read(&cli.image)?;
        let config = cli.run.config(
            cli.image,
            image,
            Eeprom::Memory {
                protected: cli.eeprom_protected,
            },
            Path::new(BOARDS),
            now,
        )?;
        let mut config = RunConfig {
            host: HostPort::Panel,
            panel: Some(PAGE.to_owned()),
            ..config
        };
        config.check()?;
        let files: Rc<dyn Files> = Rc::new(files);
        let mut chases = false;
        if cli.fast_forward_after_boot
            && config.synthetic.start_from_clock
            && let Some(lock) = Run::expected_lock(&config, Rc::clone(&files))?
        {
            config.synthetic.put_early(early(lock))?;
            chases = true;
        }
        let gps_start = config.synthetic.start;
        let mut ports = Browser::default();
        let mut run = Run::start(config, &mut ports, files, now)?;
        let page = ports.page.ok_or(Error::NoPage)?;
        let sequence = cli.fast_forward_after_boot.then(|| Sequence::new(chases));
        run.set_automatic(sequence.is_some());
        Ok(Self {
            run,
            page,
            wall: Duration::ZERO,
            sequence,
            gps_start,
            clock_origin: now,
        })
    }

    /// UTC at the page's clock's origin, its reading zero
    /// (`performance.timeOrigin`): the run's `now` until it is given.
    pub fn set_clock_origin(&mut self, origin: jiff::Timestamp) {
        self.clock_origin = origin;
    }

    /// How far the receiver's clock, the synthetic engine's start plus
    /// board time, is ahead of the browser's, its clock's origin plus
    /// the page's clock's latest reading; behind if negative; none once
    /// the run has failed.
    pub fn clock_ahead(&mut self) -> Option<jiff::SignedDuration> {
        let run_time = self.run.run_time()?;
        let receiver = self.gps_start.checked_add(run_time).ok()?;
        let browser = self.clock_origin.checked_add(self.wall).ok()?;
        Some(receiver.duration_since(browser))
    }

    /// A frame of the run, to the board time due by the page's clock
    /// reading `wall`, from its own origin, at the run's speed, but no
    /// more than `FRAME_LIMIT_MS` of the clock's worth of board time, or
    /// `CATCH_UP` intervals since the last frame where that is more,
    /// the rest owed; at `Speed::Max`, `FLAT_OUT_FRAME_MS` of board time
    /// flat out, and while the default sequence runs the receiver's
    /// clock up to the browser's, no more than it is behind.  A reading
    /// before the last is taken as the last.  The first frame, and the
    /// first after a change of speed from outside the frame, runs
    /// nothing: it starts the pacing.  A frame that changes the speed
    /// itself, a fast-forward's end or the sequence's, starts the new
    /// pacing at its own reading, so that no frame's time is lost to it,
    /// owing what the sequence hands it (`Sequence::owes`).
    ///
    /// # Errors
    ///
    /// The board stalled or halted.
    pub fn frame(&mut self, wall: Duration) -> Result<Step, Error> {
        let interval = wall.saturating_sub(self.wall).as_secs_f64() * MILLISECONDS_PER_SECOND;
        self.wall = self.wall.max(wall);
        let speed = self.run.speed();
        let most = match speed {
            Speed::Times(factor) => {
                FRAME_LIMIT_MS.max(CATCH_UP * interval.min(INTERVAL_MOST_MS)) * f64::from(factor)
            }
            Speed::Max => {
                let short = self
                    .sequence
                    .and_then(|sequence| sequence.short_of(self.clock_ahead()));
                short.map_or(FLAT_OUT_FRAME_MS, |short| {
                    FLAT_OUT_FRAME_MS.min(short.as_secs_f64() * MILLISECONDS_PER_SECOND)
                })
            }
        };
        // a frame's board time, whole picoseconds; past u64's, all of them
        let picoseconds = (most * PICOSECONDS_PER_MILLISECOND) as u64;
        let step = self.run.step_frame(self.wall, picoseconds)?;
        if let Some(mut sequence) = self.sequence {
            let ahead = self.clock_ahead();
            sequence.look(&mut self.run, &self.page, self.wall, ahead);
            self.run.set_automatic(sequence.phase().active());
            self.sequence = Some(sequence);
        }
        if self.run.speed() != speed && matches!(self.run.speed(), Speed::Times(_)) {
            // the pacing started here, running nothing, but what the
            // sequence hands it owed
            let owed = self
                .sequence
                .map_or(Duration::ZERO, |sequence| sequence.owes(self.clock_ahead()));
            self.run.step_frame(self.wall.saturating_sub(owed), 0)?;
        }
        Ok(step)
    }

    /// The run at `speed` from its next frame (`Run::set_speed`).
    ///
    /// # Errors
    ///
    /// A speed the run cannot go at.
    pub fn set_speed(&mut self, speed: Speed) -> Result<(), Error> {
        Ok(self.run.set_speed(speed)?)
    }

    /// The run's speed.
    #[must_use]
    pub fn speed(&self) -> Speed {
        self.run.speed()
    }

    /// The run fast-forwarded to `target` (`Run::fast_forward`).
    ///
    /// # Errors
    ///
    /// A fast-forward the run cannot make.
    pub fn fast_forward(&mut self, target: Target) -> Result<(), Error> {
        Ok(self.run.fast_forward(target)?)
    }

    /// The fast-forward going canceled (`Run::cancel_fast_forward`).
    pub fn cancel_fast_forward(&mut self) {
        self.run.cancel_fast_forward();
    }

    /// The run's last fast-forward, if it has had one.
    #[must_use]
    pub fn fast_forward_report(&self) -> Option<Report> {
        self.run.fast_forward_report()
    }

    /// Where the default sequence stands, with
    /// `--fast-forward-after-boot`.
    #[must_use]
    pub fn sequence(&self) -> Option<Phase> {
        self.sequence.map(Sequence::phase)
    }

    /// The synthetic engine's UTC at the run's start: `--gps-start`, or
    /// the host's clock, put early with `--fast-forward-after-boot`.
    #[must_use]
    pub fn gps_start(&self) -> jiff::Timestamp {
        self.gps_start
    }

    /// Board time since the run's start; none once the run has failed.
    pub fn run_time(&mut self) -> Option<Duration> {
        self.run.run_time()
    }

    /// The answer to the page's `request`, at the page's clock's latest
    /// reading.  One that takes over from the default sequence
    /// (`routes::takes_over`) ends it, and its fast-forward, the run back
    /// at the speed before, before the request itself is queued.
    pub fn respond(&mut self, request: &Request) -> Response {
        if let Some(sequence) = &mut self.sequence
            && sequence.phase().active()
            && takes_over(request)
        {
            sequence.take_over(&mut self.run);
            self.run.set_automatic(false);
        }
        self.page.respond(request, self.wall)
    }

    /// The EEPROM's cells and protection as they stand, to keep and
    /// start a later run from: the cells as the board file's EEPROM
    /// image, the protection as `--eeprom-protected`; none once the run
    /// has failed.
    ///
    /// # Errors
    ///
    /// The EEPROM not on the board.
    pub fn eeprom(&mut self) -> Result<Option<KeptEeprom>, Error> {
        Ok(self.run.eeprom()?)
    }
}
