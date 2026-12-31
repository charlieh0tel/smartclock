//! The mc683xx backend (docs/emulator.md, "The mc683xx backend"): the
//! receiver's board file, `boards/*.toml`, loaded through
//! mc683xx-board with smartclock's device types and run on mc683xx's
//! MC68331 by the board's own run loop, `Board::run_until`.  smartclock's
//! map of the board (`board`, `machine`) and its SIM, QSM and GPT are
//! not on this path.
//!
//! The board side (`powered`) is one power-up's board, built from the
//! file (`load`) with the run's choices for its parts (`overrides`) and
//! what a power cycle carries (`carried`); the run side (`runner`) is
//! what outlives a power cycle: the lines bound to the board's
//! endpoints (`endpoints`, `pps`), what runs alongside, the controls
//! given and not yet applied, the pacing and the page (`page`).
//!
//! The command line's run-time choices are not the board file's: they
//! are parameters of the parts they belong to (`overrides`: the
//! EEPROM's working file and the dump it starts from, the GPS engine's
//! start and position, the oscillator's, the indicators' reports, the
//! lamp board's, the LED bank's and the front panel's), merged over the
//! file's,
//! and `--gps` swaps the synthetic engine for a run-time
//! endpoint.  The file's run-time endpoints are bound to the ports the
//! command line serves: `host` to standard input and output, a script,
//! `--host` or the panel page's console; `sci` to `--sci`; `gps` to `--gps`; `alarm` to the
//! indicators' reports.  `--panel` serves the panel page (`panel`), which
//! the run loop publishes to and takes clicked keys from.
//!
//! The host steps the run (`Run`): deterministically a slice of `SLICE`
//! at most at a time, each ending at the next step of what runs
//! alongside it, or paced a frame at a time to its clock's reading, in
//! mc683xx's quanta.  Between the board's runs bytes go in and out of
//! the endpoints and the trace is written.

mod carried;
mod eeprom;
mod endpoints;
#[cfg(test)]
mod fast_forward_tests;
mod load;
mod lock;
mod overrides;
mod page;
mod powered;
mod pps;
#[cfg(test)]
mod rfc2217_tests;
mod runner;
pub mod snapshot;
#[cfg(test)]
mod snapshot_tests;
#[cfg(test)]
mod tests;
mod time_code;

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use mc683xx_board::EditError;
use mc683xx_board::LoadError;
use mc683xx_board::NoReceiver;
use mc683xx_board::RunError;
use mc683xx_board::SendError;
use mc683xx_board::registry::RegistryError;
use mc683xx_board::time::Span;
use mc683xx_board::time::Time;
use serde::Deserialize;
use serde::Serialize;
use smartclock::http::ServeError;

use crate::board::fpga::netlists::GivenError;
use crate::config::ConfigError;
use crate::config::RunConfig;
use crate::fast_forward::EXPECTED_SPEED;
use crate::fast_forward::Report;
use crate::fast_forward::Target;
use crate::fast_forward::set_back;
use crate::files::Files;
use crate::gps::range::OutsideError;
use crate::gps::scenario::ChangeError;
use crate::host::HostError;
use crate::host::Ports;
use crate::run::Halted;
use crate::run::Pacing;
use crate::run::Speed;
use crate::trace;
use carried::Carried;
use load::Loaded;
use powered::Powered;
use runner::Runner;
use snapshot::Opened;
use snapshot::SnapshotError;

/// Why an mc683xx run could not start, or stopped short.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The board file not read.
    #[error("reading {}", path.display())]
    Read {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: std::io::Error,
    },
    /// The board file not TOML.
    #[error("parsing {}", path.display())]
    Parse {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: toml::de::Error,
    },
    /// The board file, `--gps`'s endpoint swapped in, not written back.
    #[error(transparent)]
    Write(#[from] toml::ser::Error),
    /// `--fpga-netlist`'s netlist not one the board can run.
    #[error("the FPGA's netlist {}", path.display())]
    Netlist {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: GivenError,
    },
    /// A path not made absolute.
    #[error("resolving {}", path.display())]
    Resolve {
        /// The path.
        path: PathBuf,
        /// Why.
        #[source]
        source: std::io::Error,
    },
    /// The board file, or the run's parameters for its parts, not the
    /// board's.
    #[error("loading {}", path.display())]
    Load {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: LoadError,
    },
    /// The run's parameters for the board file's parts not set.
    #[error("setting {}'s parameters", path.display())]
    Edit {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: EditError,
    },
    /// The EEPROM working file's directory not made.
    #[error("making the directory {}", path.display())]
    Directory {
        /// The directory.
        path: PathBuf,
        /// Why.
        #[source]
        source: std::io::Error,
    },
    /// The EEPROM in memory not on the board.
    #[error("the board has no AT28C64B {0} for the EEPROM in memory")]
    NoEeprom(String),
    /// The board not built.
    #[error("building {}", path.display())]
    Build {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: LoadError,
    },
    /// smartclock's types not registered.
    #[error("{0}")]
    Register(#[from] RegistryError),
    /// A part stalled the board.
    #[error("the mc683xx board stalled")]
    Stalled(#[source] RunError),
    /// A line's bytes not taken by the board's endpoint.
    #[error("sending to the board's endpoint {name}")]
    Send {
        /// The endpoint.
        name: &'static str,
        /// Why.
        #[source]
        source: SendError,
    },
    /// What the board sent an endpoint not taken.
    #[error(transparent)]
    Receive(#[from] NoReceiver),
    /// A line's far end not put on.
    #[error(transparent)]
    Host(#[from] HostError),
    /// An option for the SCI on a board without one.
    #[error("{option} needs an SCI, and {} has no `sci` endpoint", board.display())]
    NoSci {
        /// The option.
        option: &'static str,
        /// The board file.
        board: PathBuf,
    },
    /// The panel page not served.
    #[error("serving the panel page on {address}")]
    Panel {
        /// Where.
        address: String,
        /// Why.
        #[source]
        source: ServeError,
    },
    /// The synthetic engine's position or start not one it takes.
    #[error(transparent)]
    Position(#[from] OutsideError),
    /// The synthetic engine's start, a power cycle on, past its dates.
    #[error(transparent)]
    Start(#[from] jiff::Error),
    /// The synthetic engine's sky's changes not ones it takes.
    #[error(transparent)]
    GpsChange(#[from] ChangeError),
    /// A count past what a parameter holds.
    #[error(transparent)]
    Count(#[from] std::num::TryFromIntError),
    /// The CPU halted.
    #[error(transparent)]
    Halted(#[from] Halted),
    /// What runs alongside failed the run: a script's expect not met in
    /// time.
    #[error("{0}")]
    Failed(String),
    /// A fast-forward the run cannot make.
    #[error(transparent)]
    Config(#[from] ConfigError),
    /// A snapshot not saved or not restored.
    #[error(transparent)]
    Snapshot(#[from] SnapshotError),
}

/// The EEPROM in memory as a run leaves it, for its host to keep and
/// give a later run (`config::Eeprom::Memory`): what a power cycle
/// carries of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptEeprom {
    /// Its cells, the part's 8 KiB, which the later run is given as the
    /// board file's EEPROM image's bytes.
    pub cells: Vec<u8>,
    /// Whether its software data protection is on, the later run's
    /// `Eeprom::Memory`'s `protected`.
    pub protected: bool,
}

/// What a step of the run left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The run goes on, the board `behind` the host's clock: zero once
    /// it has caught up, and always for a deterministic step.
    Running {
        /// How far behind.
        behind: Duration,
        /// The board time the frame's bound dropped, due by the host's
        /// clock but not run: zero but for a paced frame that ran its
        /// most and had more due.
        dropped: Duration,
    },
    /// The run has ended: its time is up, what runs alongside stopped
    /// it, or the board did.
    Ended,
}

/// A run of an image on its board file, which its host steps: a
/// deterministic run a slice at a time to a board time
/// (`Run::step_until`), a paced one a frame at a time to the board time
/// due by the host's clock (`Run::step_frame`).
#[derive(Debug)]
pub struct Run {
    /// The run, while it can go on: none once a step has failed.
    runner: Option<Runner>,
    /// How its board's time keeps to the host's clock.
    pacing: Pacing,
}

impl Run {
    /// The run of `config`'s image on its board file, powered up, its
    /// lines' far ends and the page's server `ports`', its files read
    /// from `files`, the page's console named for `started`, UTC as the
    /// run starts.
    ///
    /// # Errors
    ///
    /// The board not built, or a far end not put on.
    pub fn start(
        config: RunConfig,
        ports: &mut dyn Ports,
        files: Rc<dyn Files>,
        started: jiff::Timestamp,
    ) -> Result<Self, Error> {
        let loaded = Loaded::new(&config, files)?;
        let config = early_for_fast_forward(config, &loaded)?;
        let powered = Powered::up(&config, &loaded, Carried::default())?;
        let mut runner = Runner::new(config, loaded, powered, ports)?;
        // a board that cannot save refuses now, not at --save-at or the
        // script's save step
        if runner.config().save_state.is_some() {
            runner.save()?;
        } else if let Some(line) = runner.save_line() {
            runner.save().map_err(|source| SnapshotError::Step {
                line,
                source: Box::new(source),
            })?;
        }
        Self::begin(runner, ports, started)
    }

    /// The run `snapshot` holds, restored, on with `config`'s host-side
    /// choices, its lines' far ends and the page's server `ports`', its
    /// files read from `files`, the page's console named for `started`
    /// (docs/emulator.md, "Snapshots").  `config` must be the snapshot's
    /// run's in what shapes the board (`Run::shape_from` makes it so),
    /// its image and board file the same; its script starts at its
    /// first step, on the run's clock.
    ///
    /// # Errors
    ///
    /// A snapshot of another build, image, board file or options, or
    /// one the board refuses, each named; a run whose state is not
    /// saved; and `start`'s.
    pub fn restore(
        config: RunConfig,
        ports: &mut dyn Ports,
        files: Rc<dyn Files>,
        started: jiff::Timestamp,
        snapshot: &[u8],
    ) -> Result<Self, Error> {
        config.check_savable().map_err(SnapshotError::from)?;
        let opened = Opened::read(snapshot)?;
        let mut loaded = Loaded::new(&config, files)?;
        opened.header.check_run(&config, loaded.digest())?;
        let run = opened.run_side()?;
        loaded.set_start_efc(run.start_efc);
        let powered = Powered::up(&config, &loaded, run.built.clone())?;
        let runner = Runner::restore(config, loaded, powered, ports, &opened, run)?;
        Self::begin(runner, ports, started)
    }

    /// `config` with the options that shape the board taken from
    /// `snapshot`'s run, but those `given` says its host was given: each
    /// of those must be the snapshot's.  `given` takes an option's clap
    /// id, its long name with `_` for `-`: `gps_latitude`.
    ///
    /// # Errors
    ///
    /// A snapshot of another build, or one given option not the
    /// snapshot's, named with both values.
    pub fn shape_from(
        config: &mut RunConfig,
        snapshot: &[u8],
        given: &dyn Fn(&str) -> bool,
    ) -> Result<(), SnapshotError> {
        snapshot::shape_from(config, snapshot, given)
    }

    /// The run's state now, as a snapshot `Run::restore` takes
    /// (docs/emulator.md, "Snapshots").
    ///
    /// # Errors
    ///
    /// The run failed, its state is not saved (the Unicorn core, `--gps`,
    /// the EEPROM in a working file, the LCA model), or something is in
    /// flight between the host and the board.
    pub fn save(&mut self) -> Result<Vec<u8>, SnapshotError> {
        self.runner
            .as_mut()
            .ok_or(SnapshotError::Failed)
            .and_then(Runner::save)
    }

    /// The run `runner` goes on to be: serving the panel page as its
    /// `--panel` asks, by `ports`, its console named for `started`, and
    /// fast-forwarding as its `--fast-forward` does.
    fn begin(
        runner: Runner,
        ports: &mut dyn Ports,
        started: jiff::Timestamp,
    ) -> Result<Self, Error> {
        let config = runner.config();
        let (pacing, fast_forward) = (config.pacing, config.fast_forward);
        let mut runner = runner.with_panel(ports, started)?;
        if let Some(target) = fast_forward {
            runner.fast_forward(target)?;
        }
        Ok(Self {
            runner: Some(runner),
            pacing,
        })
    }

    /// The board time `config`'s board is expected to lock at, from a
    /// power-up with the warm-up skipped, its board file read from
    /// `files`: none if the emulator knows no lock of it
    /// (docs/emulator.md, "Fast-forward").
    ///
    /// # Errors
    ///
    /// The board file not read.
    pub fn expected_lock(
        config: &RunConfig,
        files: Rc<dyn Files>,
    ) -> Result<Option<Duration>, Error> {
        let loaded = Loaded::new(config, files)?;
        Ok(lock::definition(loaded.name()).map(|lock| lock.expected))
    }

    /// How the run's board time keeps to the host's clock: a host steps
    /// a paced run by frames, a free one by slices.
    #[must_use]
    pub fn pacing(&self) -> Pacing {
        self.pacing
    }

    /// The EEPROM as it stands, for the host to keep and start a later
    /// run from (`Eeprom::Memory`), when it is in memory; none when it is
    /// in a working file, or the run has failed.
    ///
    /// # Errors
    ///
    /// The EEPROM not on the board.
    pub fn eeprom(&mut self) -> Result<Option<KeptEeprom>, Error> {
        self.runner.as_mut().map_or(Ok(None), Runner::eeprom)
    }

    /// The run, deterministically, to `target`, board time since its
    /// start, or until it ends, or with none until it ends.
    ///
    /// # Errors
    ///
    /// The board stalled or halted, or what runs alongside failed it.
    pub fn step_until(&mut self, target: Option<Time>) -> Result<Step, Error> {
        self.step(|runner| runner.step_until(target))
    }

    /// A frame of the run, to the board time due by the host's clock
    /// reading `wall`, from any origin the host keeps for the run's
    /// life, never going back, at the run's speed, but no more than
    /// `picoseconds` of board time (`Board::run_frame_with`): a frame so
    /// bounded owes the time it missed, which the next frames run, and
    /// past `run::OWED_MOST` drops it, and says how much.  At
    /// `Speed::Max` it runs `picoseconds` flat out.  The first frame,
    /// and the first after a power cycle, a change of speed or a
    /// deterministic step, runs nothing: it starts the pacing.
    ///
    /// # Errors
    ///
    /// As `step_until`.
    pub fn step_frame(&mut self, wall: Duration, picoseconds: u64) -> Result<Step, Error> {
        self.step(|runner| runner.step_frame(wall, Span::from_picos(picoseconds)))
    }

    /// The run at `speed` from its next frame, kept across power cycles
    /// and resets: the pacing starts again from where the board is, so
    /// that a slower speed after a faster one does not catch up, and
    /// the time a faster one would have run is not run.  Nothing once a
    /// step has failed.
    ///
    /// # Errors
    ///
    /// A speed the run cannot go at (`RunConfig::check_speed`): other
    /// than real time on a deterministic run or with `--gps`.
    pub fn set_speed(&mut self, speed: Speed) -> Result<(), ConfigError> {
        self.runner
            .as_mut()
            .map_or(Ok(()), |runner| runner.set_speed(speed))
    }

    /// How far the board is behind the host's clock reading `wall`, from
    /// the origin `step_frame`'s readings count from, taken after a
    /// frame: how long before `wall` the board time the run has come to
    /// was due at its speed; zero at `Speed::Max`, before the pacing
    /// starts, and once a step has failed.  Past a second it says so on
    /// standard error, once a run.
    pub fn behind(&mut self, wall: Duration) -> Duration {
        self.runner
            .as_mut()
            .map_or(Duration::ZERO, |runner| runner.behind(wall))
    }

    /// The run flat out from its next frame until `target` holds, then
    /// at the speed set before it (docs/emulator.md, "Fast-forward");
    /// one going takes the new target.  Setting a speed cancels it.
    /// Nothing once a step has failed.
    ///
    /// # Errors
    ///
    /// A run that cannot fast-forward (`RunConfig::check_fast_forward`):
    /// deterministic, or with `--gps`; or the lock asked of a board
    /// whose lock the emulator does not know.
    pub fn fast_forward(&mut self, target: Target) -> Result<(), ConfigError> {
        self.runner
            .as_mut()
            .map_or(Ok(()), |runner| runner.fast_forward(target))
    }

    /// The fast-forward going canceled, the run back at the speed set
    /// before it; nothing if none is going.
    pub fn cancel_fast_forward(&mut self) {
        if let Some(runner) = self.runner.as_mut() {
            runner.cancel_fast_forward();
        }
    }

    /// The run's last fast-forward, going or ended, if it has had one.
    #[must_use]
    pub fn fast_forward_report(&self) -> Option<Report> {
        self.runner.as_ref().and_then(Runner::fast_forward_report)
    }

    /// Whether a host's own sequence sets the run's speed, as the browser
    /// page's default sequence does: the page shows the speed as
    /// automatic, so that choosing any speed, the one going too, takes
    /// over (docs/emulator.md, "The panel page").
    pub fn set_automatic(&mut self, automatic: bool) {
        if let Some(runner) = self.runner.as_mut() {
            runner.set_automatic(automatic);
        }
    }

    /// The run's speed: real time once a step has failed.
    #[must_use]
    pub fn speed(&self) -> Speed {
        self.runner
            .as_ref()
            .map_or_else(Speed::default, Runner::speed)
    }

    /// Board time since the run's start, as the panel page's `seconds`
    /// counts it; none once a step has failed.
    pub fn run_time(&mut self) -> Option<Duration> {
        self.runner.as_mut().map(Runner::run_time)
    }

    /// Whether the board shows its lock now, as a fast-forward to the
    /// lock ends on it (docs/emulator.md, "What locked is on each
    /// board"): never on a board whose lock the emulator does not know,
    /// nor once a step has failed.
    pub fn lock_shown(&mut self) -> bool {
        self.runner.as_mut().is_some_and(Runner::lock_shown)
    }

    /// A step `step` of the run, which ends with its failure.
    fn step(
        &mut self,
        step: impl FnOnce(Runner) -> Result<(Runner, Step), Error>,
    ) -> Result<Step, Error> {
        let Some(runner) = self.runner.take() else {
            return Ok(Step::Ended);
        };
        let (mut runner, stepped) = step(runner)?;
        let unsaved = (stepped == Step::Ended).then(|| runner.unsaved()).flatten();
        if let Some(at) = unsaved {
            return Err(SnapshotError::NotReached {
                at: at.secs_f64(),
                ended: runner.run_time().as_secs_f64(),
            }
            .into());
        }
        self.runner = Some(runner);
        Ok(stepped)
    }
}

/// `config` with the synthetic engine's start put early by the board
/// time its fast-forward from the run's start is expected to gain
/// (`fast_forward::set_back`), when it has one and the start is the
/// host's clock's, not `--gps-start`'s: to the lock, by the board's
/// expected lock (`lock::Definition`), with the warm-up skipped or from
/// a cold oven as the run starts, to a board time by that time; at the
/// speed the board is expected to reach.
fn early_for_fast_forward(config: RunConfig, loaded: &Loaded) -> Result<RunConfig, Error> {
    let Some(target) = config
        .fast_forward
        .filter(|_| config.synthetic.start_from_clock)
    else {
        return Ok(config);
    };
    let lock = lock::definition(loaded.name());
    let expected = match (target, lock) {
        (Target::Lock, Some(lock)) if config.skip_warm_up => lock.expected,
        (Target::Lock, Some(lock)) => lock.expected_cold.unwrap_or(lock.expected),
        (Target::Lock, None) => {
            return Err(ConfigError::NoLock(loaded.name().to_owned()).into());
        }
        (Target::At(seconds), _) => Duration::from_secs_f64(seconds),
    };
    let speed = lock.map_or(EXPECTED_SPEED, |lock| lock.speed);
    let early = set_back(expected, Duration::ZERO, speed);
    let mut config = config;
    config.synthetic.put_early(early)?;
    trace::note(format_args!(
        "fast-forward to {target}: the synthetic engine starts at {}, {} s before the host's clock",
        config.synthetic.start,
        early.as_secs()
    ));
    Ok(config)
}
