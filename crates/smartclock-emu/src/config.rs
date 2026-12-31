//! The run a host asks for, checked once, before anything runs: the
//! image read and its model known, the ports' far ends, the synthetic
//! engine's settings, the oscillator's, the tracing and the run's end.
//! Both cores run from it.  A run starts with every choice the command
//! line's default (`RunConfig::new`), a host sets those it is given,
//! and `RunConfig::check` checks the whole.

use std::path::Path;
use std::path::PathBuf;

use clap::ValueEnum;
use smartclock_gps::engine::Options;
use smartclock_gps::units::Seconds;

use crate::board::FLASH_SIZE;
use crate::board::NOISE_SEED;
use crate::board::ocxo::Terms as OcxoTerms;
use crate::board::profile::Model;
use crate::board::time::CPU_HZ;
use crate::board::time::Cycles;
use crate::fast_forward::Target;
use crate::gps::Config as GpsConfig;
use crate::gps::GPS_LESS_UTC;
use crate::gps::range;
use crate::gps::range::OutsideError;
use crate::gps::range::RangeError;
use crate::gps::scenario::ChangeError;
use crate::gps::scenario::GpsChange;
use crate::gps::sky;
use crate::gps::sky::FIRMWARE_DEFAULT;
use crate::gps::sky::Sky;
use crate::gps::sky::StartError;
use crate::run::Pacing;
use crate::run::Speed;
use crate::trace::Tracing;

/// Where the SCI is served unless `--sci` says.
const SCI_ADDRESS: &str = "127.0.0.1:5026";

/// The repository's board files, where a run's are by default.
pub const REPOSITORY_BOARDS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../boards");

/// A run, checked.
#[derive(Debug)]
pub struct RunConfig {
    /// The flash image's file.
    pub image_path: PathBuf,
    /// Its bytes, a full flash's.
    pub image: Vec<u8>,
    /// The receiver whose board is modeled.
    pub model: Model,
    /// The CPU core.
    pub core: Core,
    /// The board file the mc683xx core runs: `--board`'s, or the
    /// model's in the repository's.
    pub board: PathBuf,
    /// Where the EEPROM's cells are kept.
    pub eeprom: Eeprom,
    /// The host port's far end.
    pub host: HostPort,
    /// Where `--sci` serves the SCI, if it is given.
    pub sci: Option<String>,
    /// Where every byte the SCI sends is written, if anywhere.
    pub sci_capture: Option<PathBuf>,
    /// The GPS engine's port's far end.
    pub gps: GpsSource,
    /// The synthetic engine's settings, used when it is on the board.
    pub synthetic: SyntheticGps,
    /// Copy what each port sends to standard error.
    pub tap: bool,
    /// Report the lamps and the LEDs.
    pub indicators: bool,
    /// How the board's time keeps to the wall clock's.
    pub pacing: Pacing,
    /// How fast a paced run's board time goes against the host's clock,
    /// `--speed`, which the host may change as the run goes
    /// (`mc683xx::Run::set_speed`); the mc683xx core only, with the
    /// synthetic engine.
    pub speed: Speed,
    /// What the run fast-forwards to from its start, `--fast-forward`,
    /// if anything: a paced mc683xx run's, with the synthetic engine.
    pub fast_forward: Option<Target>,
    /// The seed of the board's modeled noise.
    pub seed: u64,
    /// The oscillator's terms the run gives, over the board file's,
    /// which are over the model's (`Model::ocxo`).
    pub ocxo: OcxoTerms,
    /// Whether every power-up starts at the warm-up curve's settled
    /// end, as if the skip warm-up control were taken at its first
    /// instant: the run's start and each power cycle's, not a reset's.
    pub skip_warm_up: bool,
    /// When the run stops by itself, if it does.
    pub until: Option<StopAfter>,
    /// Where the panel page is served, if it is.
    pub panel: Option<String>,
    /// What is traced.
    pub trace: TraceConfig,
    /// The FPGA's design in place of the board file's, `--fpga-design`:
    /// `lca` runs the bitstream's netlist (docs/emulator.md, "The
    /// boards"); the mc683xx core only.
    pub fpga_design: Option<String>,
    /// A netlist the FPGA runs in place of the built-in ones,
    /// `--fpga-netlist`, the `.bit` it was written from beside it
    /// (docs/emulator.md, "The boards"); the mc683xx core only.
    pub fpga_netlist: Option<PathBuf>,
    /// The synthetic engine's model in place of the board file's,
    /// `--gps-engine`, by its name (`gps::ENGINES`): `b4121` puts a VP
    /// Oncore on the 58503B (docs/emulator.md, "The synthetic GPS
    /// engine"); the mc683xx core only.
    pub gps_engine: Option<String>,
    /// Whether the emulator sends `:PTIMe:TCODe:CONTinuous OFF` on the
    /// host port once each power-up's time code starts,
    /// `--time-code-off`: a client's first command, not the board's; a
    /// model whose image starts the time code at power-up only.
    pub time_code_off: bool,
    /// Where and when the run saves its state, `--save-state` and
    /// `--save-at`, if it does (docs/emulator.md, "Snapshots"); the
    /// mc683xx core only.
    pub save_state: Option<SaveAt>,
}

/// A snapshot a run saves at a time of its own, `--save-state FILE
/// --save-at SECONDS`.
#[derive(Debug, Clone, PartialEq)]
pub struct SaveAt {
    /// The file it is written to.
    pub path: PathBuf,
    /// Board time since the run's start, seconds: the snapshot is taken
    /// at the first step's end at or past it where nothing is in
    /// flight between the host and the board.
    pub at: f64,
}

/// Where the EEPROM's cells are kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Eeprom {
    /// A working file every write goes through to, `--eeprom`.
    File {
        /// The working file.
        path: PathBuf,
        /// The dump it starts from, if it does not exist,
        /// `--eeprom-dump`; without it, the board file's on the mc683xx
        /// core, erased on Unicorn's.
        dump: Option<PathBuf>,
    },
    /// In memory alone, for a host with no files, a browser: from the
    /// board file's `image`, read through the host's files, written to
    /// no file, and its cells and its protection carried across a power
    /// cycle; the mc683xx core only.  A host keeps them
    /// (`mc683xx::Run::eeprom`) and gives a later run the cells as the
    /// image's bytes and the protection here.
    Memory {
        /// Whether its software data protection is on at the run's
        /// start; without, the board file's `protected`.
        protected: Option<bool>,
    },
}

impl Eeprom {
    /// The working file, if the cells are kept in one.
    #[must_use]
    pub fn working_file(&self) -> Option<&Path> {
        match self {
            Self::File { path, .. } => Some(path),
            Self::Memory { .. } => None,
        }
    }
}

/// The host port's far end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostPort {
    /// Standard input and output, the default.
    Stdio,
    /// A TCP server at this address, `--host`.
    Tcp(String),
    /// The script in this file, `--script`.
    Script(PathBuf),
    /// The panel page's console alone, `--panel` without the others.
    Panel,
}

/// What is on the GPS engine's port, DUART channel A.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GpsSource {
    /// The synthetic Oncore.
    Synthetic,
    /// An external engine or a recording, served at this address,
    /// `--gps`.
    External(String),
}

/// The synthetic engine's settings, each within the Oncore's ranges
/// (`gps::range`).
#[derive(Debug, Clone, PartialEq)]
pub struct SyntheticGps {
    /// Its antenna's latitude, degrees, north positive.
    pub latitude: f64,
    /// Its longitude, degrees, east positive.
    pub longitude: f64,
    /// Its height above mean sea level, meters.
    pub height: f64,
    /// UTC at the run's start, a whole second: `--gps-start`, or the
    /// host's clock.
    pub start: jiff::Timestamp,
    /// Whether `start` is the host's clock's, not `--gps-start`'s: a
    /// run that fast-forwards from its start puts it early by what the
    /// fast-forward is expected to gain (`fast_forward::set_back`).
    pub start_from_clock: bool,
    /// GPS time less UTC, seconds.
    pub leap_seconds: i8,
    /// The changes to its sky, `--gps-change`'s, in their order.
    pub changes: Vec<GpsChange>,
    /// The sigma of the noise on its position's north and east, meters,
    /// each: `--gps-horizontal-noise`'s, 0 for none.
    pub horizontal_noise: f64,
    /// The sigma of the noise on its heights, meters:
    /// `--gps-vertical-noise`'s, 0 for none.
    pub vertical_noise: f64,
}

impl SyntheticGps {
    /// Its start put `early` earlier, to the second, as a run that
    /// fast-forwards puts it (`fast_forward::set_back`), no longer the
    /// host's clock's.
    ///
    /// # Errors
    ///
    /// A start before the engine's dates.
    pub fn put_early(&mut self, early: std::time::Duration) -> Result<(), ConfigError> {
        let early =
            jiff::SignedDuration::from_secs(i64::try_from(early.as_secs()).unwrap_or(i64::MAX));
        self.start = range::start(
            self.start
                .saturating_sub(early)
                .map_err(ConfigError::Early)?,
        )?;
        self.start_from_clock = false;
        Ok(())
    }

    /// The engine `model` has, set up as these say.
    pub(crate) fn config(&self, model: Model) -> Result<GpsConfig, OutsideError> {
        Ok(GpsConfig {
            position: sky::place(self.latitude, self.longitude, self.height)?,
            start: self.start,
            leap_seconds: Seconds(self.leap_seconds),
            engine: model.gps_engine(),
            options: Options::DEFAULT,
        })
    }

    /// Whether its position is given noise.
    fn noisy(&self) -> bool {
        self.horizontal_noise != 0.0 || self.vertical_noise != 0.0
    }

    /// Whether its sky can be changed by its changes, as the engine
    /// `model` has it (`Sky::set_changes`).
    fn check_changes(&self, model: Model) -> Result<(), ConfigError> {
        let config = self.config(model)?;
        Sky::new(config.position, config.start, config.leap_seconds)?
            .set_changes(self.start, &self.changes)?;
        Ok(())
    }
}

/// A span of the board's time a run stops after, `--stop-after`:
/// finite and not negative, seconds.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct StopAfter(f64);

impl StopAfter {
    /// `seconds`, if it is a span of time.
    pub fn new(seconds: f64) -> Result<Self, ConfigError> {
        if seconds.is_finite() && seconds >= 0.0 {
            Ok(Self(seconds))
        } else {
            Err(ConfigError::StopAfter(seconds))
        }
    }

    /// The span in CPU cycles, as the Unicorn machine counts it.
    pub(crate) fn cycles(self) -> Cycles {
        // a board's run is far shorter than u64's cycles
        Cycles((self.0 * CPU_HZ as f64) as u64)
    }

    /// The span in seconds.
    pub(crate) fn seconds(self) -> f64 {
        self.0
    }
}

/// What is traced, and how.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TraceConfig {
    /// What `--trace` names.
    pub traced: Vec<Traced>,
    /// The device addresses whose accesses are traced alone.
    pub watch: Vec<u32>,
    /// The instructions traced each time they run.
    pub watch_code: Vec<u32>,
    /// Count the instructions run.
    pub count_instructions: bool,
}

impl TraceConfig {
    /// Whether `--trace` names `traced`.
    pub(crate) fn traces(&self, traced: Traced) -> bool {
        self.traced.contains(&traced)
    }

    /// The Unicorn machine's tracing.
    pub(crate) fn tracing(&self) -> Tracing {
        Traced::tracing(&self.traced)
    }

    /// What `--trace` names that the Unicorn core refuses, as the option
    /// names it, if anything.
    fn mc683xx_only(&self) -> Option<&'static str> {
        #[cfg(feature = "mc683xx")]
        if self.traces(Traced::Truth) {
            return Some("truth");
        }
        #[cfg(feature = "mc683xx")]
        if self.traces(Traced::Serial) {
            return Some("serial");
        }
        #[cfg(feature = "mc683xx")]
        if self.traces(Traced::GpsSerial) {
            return Some("gps-serial");
        }
        None
    }

    /// Whether anything is traced at all.
    pub(crate) fn any(&self) -> bool {
        !self.traced.is_empty() || !self.watch.is_empty() || !self.watch_code.is_empty()
    }
}

impl RunConfig {
    /// A run of the full flash image `image`, read from `image_path`, on
    /// `model`'s board, or the one the image names, its EEPROM's cells
    /// kept as `eeprom` says, the synthetic engine's UTC at power-up `start`, a
    /// whole second (the host's clock, natively): every other choice the
    /// command line's default.
    pub fn new(
        image_path: PathBuf,
        image: Vec<u8>,
        model: Option<Model>,
        eeprom: Eeprom,
        start: jiff::Timestamp,
    ) -> Result<Self, ConfigError> {
        if image.len() != FLASH_SIZE as usize {
            return Err(ConfigError::NotAFlash {
                path: image_path,
                bytes: image.len(),
            });
        }
        let model =
            model
                .or_else(|| Model::of_image(&image))
                .ok_or_else(|| ConfigError::NoModel {
                    path: image_path.clone(),
                })?;
        let (latitude, longitude, height) = sky::degrees(FIRMWARE_DEFAULT);
        Ok(Self {
            board: Path::new(REPOSITORY_BOARDS).join(model.board_file_for(&image)),
            image_path,
            image,
            model,
            core: Core::DEFAULT,
            eeprom,
            host: HostPort::Stdio,
            sci: None,
            sci_capture: None,
            gps: GpsSource::Synthetic,
            synthetic: SyntheticGps {
                latitude,
                longitude,
                height,
                start: range::start(start)?,
                start_from_clock: false,
                leap_seconds: GPS_LESS_UTC,
                changes: Vec::new(),
                horizontal_noise: 0.0,
                vertical_noise: 0.0,
            },
            tap: false,
            indicators: false,
            pacing: Pacing::Wall,
            speed: Speed::REAL_TIME,
            fast_forward: None,
            seed: NOISE_SEED,
            ocxo: OcxoTerms::default(),
            skip_warm_up: false,
            until: None,
            panel: None,
            trace: TraceConfig::default(),
            fpga_design: None,
            fpga_netlist: None,
            gps_engine: None,
            time_code_off: false,
            save_state: None,
        })
    }

    /// The run, if its choices go together: the panel page, the EEPROM
    /// in memory, the skipped warm-up, the FPGA's design, the GPS
    /// engine's model and the instruction count each on its own core, the time code turned off on a model that starts it, the
    /// speed (`check_speed`), and
    /// the synthetic engine's position checked as a whole, its ellipsoid
    /// height too.
    pub fn check(&self) -> Result<(), ConfigError> {
        if self.core == Core::Unicorn {
            if !self.model.on_unicorn() || self.model.has_variant_for(&self.image) {
                return Err(ConfigError::ModelOnUnicorn);
            }
            if self.panel.is_some() {
                return Err(ConfigError::PanelOnUnicorn);
            }
            if self.eeprom.working_file().is_none() {
                return Err(ConfigError::MemoryOnUnicorn);
            }
            if self.skip_warm_up {
                return Err(ConfigError::SkipWarmUpOnUnicorn);
            }
            if self.fpga_design.is_some() {
                return Err(ConfigError::FpgaDesignOnUnicorn);
            }
            if self.fpga_netlist.is_some() {
                return Err(ConfigError::FpgaNetlistOnUnicorn);
            }
            if self.gps_engine.is_some() {
                return Err(ConfigError::GpsEngineOnUnicorn);
            }
            if !self.synthetic.changes.is_empty() {
                return Err(ConfigError::GpsChangeOnUnicorn);
            }
            if self.synthetic.noisy() {
                return Err(ConfigError::GpsNoiseOnUnicorn);
            }
            if let Some(traced) = self.trace.mc683xx_only() {
                return Err(ConfigError::TraceOnUnicorn(traced));
            }
        } else if self.trace.count_instructions {
            return Err(ConfigError::CountOnMc683xx);
        }
        if self.time_code_off && !self.model.starts_time_code() {
            return Err(ConfigError::TimeCodeNotStarted(self.model.name()));
        }
        self.check_speed(self.speed)?;
        if let Some(save) = &self.save_state {
            self.check_savable()?;
            if !save.at.is_finite() || save.at < 0.0 {
                return Err(ConfigError::SaveAt(save.at));
            }
        }
        if self.fast_forward.is_some() {
            self.check_fast_forward()?;
        }
        self.synthetic.config(self.model)?;
        if !self.synthetic.changes.is_empty() {
            if self.gps != GpsSource::Synthetic {
                return Err(ConfigError::GpsChangeWithoutEngine);
            }
            self.synthetic.check_changes(self.model)?;
        }
        if self.synthetic.noisy() && self.gps != GpsSource::Synthetic {
            return Err(ConfigError::GpsNoiseWithoutEngine);
        }
        for sigma in [
            self.synthetic.horizontal_noise,
            self.synthetic.vertical_noise,
        ] {
            range::sigma(sigma)?;
        }
        Ok(())
    }

    /// Whether the run may go at `speed`: real time always; another
    /// only paced, on mc683xx, with the synthetic engine, since the
    /// external engine's 1 PPS keeps to the host's UTC.
    pub(crate) fn check_speed(&self, speed: Speed) -> Result<(), ConfigError> {
        if speed == Speed::REAL_TIME {
            Ok(())
        } else if self.core == Core::Unicorn {
            Err(ConfigError::SpeedOnUnicorn)
        } else if self.pacing == Pacing::Free {
            Err(ConfigError::SpeedDeterministic)
        } else if matches!(self.gps, GpsSource::External(_)) {
            Err(ConfigError::SpeedWithExternalGps)
        } else {
            Ok(())
        }
    }

    /// Whether the run may fast-forward: paced, on mc683xx, with the
    /// synthetic engine, as a speed other than real time.
    pub(crate) fn check_fast_forward(&self) -> Result<(), ConfigError> {
        if self.core == Core::Unicorn {
            Err(ConfigError::FastForwardOnUnicorn)
        } else if self.pacing == Pacing::Free {
            Err(ConfigError::FastForwardDeterministic)
        } else if matches!(self.gps, GpsSource::External(_)) {
            Err(ConfigError::FastForwardWithExternalGps)
        } else {
            Ok(())
        }
    }

    /// The board file of the run's model for its image, in `boards`.
    #[must_use]
    pub fn models_board(&self, boards: &Path) -> PathBuf {
        boards.join(self.model.board_file_for(&self.image))
    }

    /// Whether the run's state may be saved or restored: on mc683xx,
    /// with the synthetic engine, whose state the board holds, and the
    /// EEPROM in memory, whose cells the snapshot holds.
    ///
    /// # Errors
    ///
    /// The Unicorn core, `--gps` or the EEPROM in a working file.
    pub fn check_savable(&self) -> Result<(), ConfigError> {
        if self.core == Core::Unicorn {
            Err(ConfigError::SnapshotOnUnicorn)
        } else if matches!(self.gps, GpsSource::External(_)) {
            Err(ConfigError::SnapshotWithExternalGps)
        } else if let Some(path) = self.eeprom.working_file() {
            Err(ConfigError::SnapshotWithWorkingFile(path.to_owned()))
        } else {
            Ok(())
        }
    }

    /// Where the SCI is served.
    pub(crate) fn sci_address(&self) -> &str {
        self.sci.as_deref().unwrap_or(SCI_ADDRESS)
    }

    /// The option that asks for the SCI, if one does.
    pub(crate) fn sci_asked(&self) -> Option<&'static str> {
        if self.sci.is_some() {
            Some("--sci")
        } else {
            self.sci_capture.as_ref().map(|_| "--sci-capture")
        }
    }

    /// Whether a script runs the host port.
    pub(crate) fn scripted(&self) -> bool {
        matches!(self.host, HostPort::Script(_))
    }
}

/// A CPU core the emulator runs the image on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Core {
    /// Unicorn's m68k, on the board as `board` maps it.
    Unicorn,
    /// mc683xx's MC68331, on the board file through mc683xx-board.
    #[cfg(feature = "mc683xx")]
    Mc683xx,
}

impl Core {
    /// The core a run takes by default: mc683xx's when this build has
    /// it.
    #[cfg(feature = "mc683xx")]
    pub const DEFAULT: Self = Self::Mc683xx;
    /// The core a run takes by default: mc683xx's when this build has
    /// it.
    #[cfg(not(feature = "mc683xx"))]
    pub const DEFAULT: Self = Self::Unicorn;
}

/// What `--trace` traces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Traced {
    /// Where the CPU is, ten times a second of the board's time.
    Position,
    /// Every device access.
    Devices,
    /// Every exception, interrupts among them.
    Exceptions,
    /// Every QSPI transfer; the mc683xx core only.
    #[cfg(feature = "mc683xx")]
    Qspi,
    /// Every level change of a chip pin on a net; the mc683xx core
    /// only.
    #[cfg(feature = "mc683xx")]
    Pins,
    /// The oscillator's phase, frequency and EFC word each second of
    /// the board's time; the mc683xx core only.
    #[cfg(feature = "mc683xx")]
    Truth,
    /// Every byte on the host port and the SCI, either way, with its
    /// board time; the mc683xx core only.
    #[cfg(feature = "mc683xx")]
    Serial,
    /// Every byte on the GPS engine's line, DUART channel A, either
    /// way, with its board time; the mc683xx core only.
    #[cfg(feature = "mc683xx")]
    GpsSerial,
}

impl Traced {
    /// The tracing `traced` asks for.
    pub(crate) fn tracing(traced: &[Self]) -> Tracing {
        Tracing {
            position: traced.contains(&Self::Position),
            devices: traced.contains(&Self::Devices),
            exceptions: traced.contains(&Self::Exceptions),
        }
    }
}

/// A run that cannot be: each as the command line's option names it.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// An image not a full flash's.
    #[error(
        "{} holds {bytes} bytes, not a full {} KiB flash image",
        path.display(),
        FLASH_SIZE / 1024
    )]
    NotAFlash {
        /// The image's file.
        path: PathBuf,
        /// Its size.
        bytes: usize,
    },
    /// An image that names no model, and none given.
    #[error("{} names no model the emulator knows; give --model", path.display())]
    NoModel {
        /// The image's file.
        path: PathBuf,
    },
    /// The panel page on the Unicorn core.
    #[error("--panel needs the mc683xx core")]
    PanelOnUnicorn,
    /// The EEPROM in memory on the Unicorn core.
    #[error("an EEPROM in memory needs the mc683xx core")]
    MemoryOnUnicorn,
    /// The warm-up skipped on the Unicorn core, which takes no controls.
    #[error("--skip-warm-up needs the mc683xx core")]
    SkipWarmUpOnUnicorn,
    /// The FPGA's design chosen on the Unicorn core, whose board runs
    /// the hand model alone.
    #[error("--fpga-design needs the mc683xx core")]
    FpgaDesignOnUnicorn,
    /// A netlist given on the Unicorn core, whose board runs the hand
    /// model alone.
    #[error("--fpga-netlist needs the mc683xx core")]
    FpgaNetlistOnUnicorn,
    /// The GPS engine's model chosen on the Unicorn core, whose board
    /// takes the model's engine alone.
    #[error("--gps-engine needs the mc683xx core")]
    GpsEngineOnUnicorn,
    /// The synthetic engine's sky changed on the Unicorn core, which
    /// takes no controls.
    #[error("--gps-change needs the mc683xx core")]
    GpsChangeOnUnicorn,
    /// The synthetic engine's sky changed with no synthetic engine.
    #[error("--gps-change changes the synthetic engine's sky, and --gps puts an engine elsewhere")]
    GpsChangeWithoutEngine,
    /// Noise on the synthetic engine's position on the Unicorn core,
    /// whose engine takes none.
    #[error("--gps-horizontal-noise and --gps-vertical-noise need the mc683xx core")]
    GpsNoiseOnUnicorn,
    /// Noise on the synthetic engine's position with no synthetic
    /// engine.
    #[error(
        "--gps-horizontal-noise and --gps-vertical-noise move the synthetic engine's position, and --gps puts an engine elsewhere"
    )]
    GpsNoiseWithoutEngine,
    /// A trace the Unicorn core does not make, as `--trace` names it.
    #[error("--trace {0} needs the mc683xx core")]
    TraceOnUnicorn(&'static str),
    /// A speed other than real time on the Unicorn core, which keeps to
    /// the wall clock itself.
    #[error("a speed other than 1 needs the mc683xx core")]
    SpeedOnUnicorn,
    /// A speed other than real time in the deterministic mode, which
    /// runs flat out.
    #[error("a speed other than 1 is a paced run's: --deterministic runs flat out")]
    SpeedDeterministic,
    /// A speed other than real time with the external engine, whose 1
    /// PPS keeps to the host's UTC.
    #[error(
        "a speed other than 1 needs the synthetic engine: --gps's 1 PPS keeps to the host's clock"
    )]
    SpeedWithExternalGps,
    /// A fast-forward on the Unicorn core, which keeps to the wall clock
    /// itself.
    #[error("--fast-forward needs the mc683xx core")]
    FastForwardOnUnicorn,
    /// A fast-forward in the deterministic mode, which runs flat out.
    #[error("--fast-forward is a paced run's: --deterministic runs flat out already")]
    FastForwardDeterministic,
    /// A fast-forward with the external engine, whose 1 PPS keeps to the
    /// host's UTC.
    #[error("--fast-forward needs the synthetic engine: --gps's 1 PPS keeps to the host's clock")]
    FastForwardWithExternalGps,
    /// A fast-forward to the lock on a board whose lock the emulator
    /// does not know, by its board file's name.
    #[error("no fast-forward to lock on board {0:?}: the emulator knows no lock indication of it")]
    NoLock(String),
    /// A model whose board the Unicorn core does not have, or an image
    /// of a revision with a board of its own.
    #[error(
        "this image's board needs the mc683xx core: the Unicorn board is the DUART boards' with an Oncore"
    )]
    ModelOnUnicorn,
    /// The time code turned off on a model whose image does not start
    /// it at power-up.
    #[error(
        "--time-code-off needs a receiver whose image starts the time code at power-up; the {0}'s does not"
    )]
    TimeCodeNotStarted(&'static str),
    /// The instruction count asked of mc683xx.
    #[error("--count-instructions is the Unicorn core's: mc683xx counts the instructions always")]
    CountOnMc683xx,
    /// A stop that is not a span of time.
    #[error("--stop-after takes a number of seconds, not {0}")]
    StopAfter(f64),
    /// A save at no time a run comes to.
    #[error("--save-at takes a number of seconds, not {0}")]
    SaveAt(f64),
    /// A snapshot on the Unicorn core, whose machine does not save.
    #[error("a snapshot needs the mc683xx core")]
    SnapshotOnUnicorn,
    /// A snapshot with the external engine, which is not the run's to
    /// save.
    #[error("a snapshot needs the synthetic engine: --gps's engine is not the run's to save")]
    SnapshotWithExternalGps,
    /// A snapshot with the EEPROM in a working file, which would
    /// disagree with the cells the snapshot holds.
    #[error(
        "a snapshot holds the EEPROM's cells, and --eeprom keeps them in {}: leave --eeprom out to keep them in memory",
        .0.display()
    )]
    SnapshotWithWorkingFile(PathBuf),
    /// A power-up time the engine does not take.
    #[error(transparent)]
    Start(#[from] RangeError),
    /// A power-up time put early past what a time holds.
    #[error("putting the synthetic engine's start early: {0}")]
    Early(jiff::Error),
    /// A position the engine does not take.
    #[error(transparent)]
    Position(#[from] OutsideError),
    /// A power-up time the fake receiver cannot start at.
    #[error(transparent)]
    GpsStart(#[from] StartError),
    /// Changes to the synthetic engine's sky that cannot be made.
    #[error(transparent)]
    GpsChange(#[from] ChangeError),
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::ConfigError;
    use super::Core;
    use super::Eeprom;
    use super::GpsSource;
    use super::RunConfig;
    use super::StopAfter;
    use crate::board::FLASH_SIZE;
    use crate::board::profile::Model;
    use crate::board::time::CPU_HZ;
    use crate::board::time::Cycles;
    use crate::run::Pacing;
    use crate::run::Speed;

    /// The FPGA's design is the mc683xx board file's to choose: Unicorn's
    /// board runs the hand model alone.
    #[test]
    fn the_fpga_design_is_mc683xxs_alone() {
        let mut config = RunConfig::new(
            PathBuf::from("image.bin"),
            vec![0; FLASH_SIZE as usize],
            Some(Model::Z3805A),
            Eeprom::File {
                path: PathBuf::from("eeprom.bin"),
                dump: None,
            },
            jiff::Timestamp::UNIX_EPOCH + jiff::SignedDuration::from_hours(500_000),
        )
        .expect("a run");
        config.fpga_design = Some("lca".to_owned());
        config.core = Core::Mc683xx;
        assert!(config.check().is_ok());
        config.core = Core::Unicorn;
        assert!(matches!(
            config.check(),
            Err(ConfigError::FpgaDesignOnUnicorn)
        ));
        config.fpga_design = None;
        config.fpga_netlist = Some(PathBuf::from("given.netlist"));
        assert!(matches!(
            config.check(),
            Err(ConfigError::FpgaNetlistOnUnicorn)
        ));
    }

    /// The truth and serial records are mc683xx's alone: the Unicorn
    /// core is not extended.
    #[cfg(feature = "mc683xx")]
    #[test]
    fn the_truth_is_mc683xxs_alone() {
        let mut config = RunConfig::new(
            PathBuf::from("image.bin"),
            vec![0; FLASH_SIZE as usize],
            Some(Model::Z3805A),
            Eeprom::File {
                path: PathBuf::from("eeprom.bin"),
                dump: None,
            },
            jiff::Timestamp::UNIX_EPOCH + jiff::SignedDuration::from_hours(500_000),
        )
        .expect("a run");
        config.trace.traced = vec![super::Traced::Truth];
        config.core = Core::Mc683xx;
        assert!(config.check().is_ok());
        config.core = Core::Unicorn;
        let refused = config.check().expect_err("refused");
        assert!(
            matches!(refused, ConfigError::TraceOnUnicorn("truth")),
            "{refused}"
        );
        assert_eq!(refused.to_string(), "--trace truth needs the mc683xx core");
        config.trace.traced = vec![super::Traced::Serial];
        assert!(matches!(
            config.check(),
            Err(ConfigError::TraceOnUnicorn("serial"))
        ));
        config.trace.traced = vec![super::Traced::GpsSerial];
        assert!(matches!(
            config.check(),
            Err(ConfigError::TraceOnUnicorn("gps-serial"))
        ));
    }

    /// A speed other than real time is a paced mc683xx run's with the
    /// synthetic engine: refused on Unicorn, deterministic, and with
    /// `--gps`, whose 1 PPS keeps to the host's UTC.
    #[test]
    fn a_speed_is_a_paced_mc683xx_runs_with_the_synthetic_engine() {
        let mut config = RunConfig::new(
            PathBuf::from("image.bin"),
            vec![0; FLASH_SIZE as usize],
            Some(Model::Z3805A),
            Eeprom::File {
                path: PathBuf::from("eeprom.bin"),
                dump: None,
            },
            jiff::Timestamp::UNIX_EPOCH + jiff::SignedDuration::from_hours(500_000),
        )
        .expect("a run");
        config.speed = Speed::Max;
        config.core = Core::Mc683xx;
        assert!(config.check().is_ok());
        config.gps = GpsSource::External("127.0.0.1:0".to_owned());
        assert!(matches!(
            config.check(),
            Err(ConfigError::SpeedWithExternalGps)
        ));
        assert!(config.check_speed(Speed::REAL_TIME).is_ok());
        config.gps = GpsSource::Synthetic;
        config.pacing = Pacing::Free;
        assert!(matches!(
            config.check(),
            Err(ConfigError::SpeedDeterministic)
        ));
        config.pacing = Pacing::Wall;
        config.core = Core::Unicorn;
        assert!(matches!(config.check(), Err(ConfigError::SpeedOnUnicorn)));
        config.speed = Speed::REAL_TIME;
        assert!(config.check().is_ok());
    }

    /// Noise on the synthetic engine's position is the mc683xx synthetic
    /// engine's, each sigma 0 to the most.
    #[test]
    fn position_noise_is_the_mc683xx_synthetic_engines() {
        let mut config = RunConfig::new(
            PathBuf::from("image.bin"),
            vec![0; FLASH_SIZE as usize],
            Some(Model::Z3805A),
            Eeprom::File {
                path: PathBuf::from("eeprom.bin"),
                dump: None,
            },
            jiff::Timestamp::UNIX_EPOCH + jiff::SignedDuration::from_hours(500_000),
        )
        .expect("a run");
        config.core = Core::Mc683xx;
        config.synthetic.vertical_noise = 10.0;
        assert!(config.check().is_ok());
        config.gps = GpsSource::External("127.0.0.1:0".to_owned());
        assert!(matches!(
            config.check(),
            Err(ConfigError::GpsNoiseWithoutEngine)
        ));
        config.gps = GpsSource::Synthetic;
        config.synthetic.horizontal_noise = -1.0;
        assert!(config.check().is_err());
        config.synthetic.horizontal_noise = 5.0;
        config.core = Core::Unicorn;
        assert!(matches!(
            config.check(),
            Err(ConfigError::GpsNoiseOnUnicorn)
        ));
    }

    /// The GPS engine's model is the mc683xx board file's to choose:
    /// Unicorn's board takes the model's engine.
    #[test]
    fn the_gps_engine_is_mc683xxs_alone() {
        let mut config = RunConfig::new(
            PathBuf::from("image.bin"),
            vec![0; FLASH_SIZE as usize],
            Some(Model::Z3805A),
            Eeprom::File {
                path: PathBuf::from("eeprom.bin"),
                dump: None,
            },
            jiff::Timestamp::UNIX_EPOCH + jiff::SignedDuration::from_hours(500_000),
        )
        .expect("a run");
        config.gps_engine = Some("b4121".to_owned());
        config.core = Core::Mc683xx;
        assert!(config.check().is_ok());
        config.core = Core::Unicorn;
        assert!(matches!(
            config.check(),
            Err(ConfigError::GpsEngineOnUnicorn)
        ));
    }

    /// The synthetic engine's sky is changed on mc683xx alone, with the
    /// synthetic engine, and only as it can be.
    #[test]
    fn the_skys_changes_are_mc683xxs_with_the_synthetic_engine_alone() {
        let mut config = RunConfig::new(
            PathBuf::from("image.bin"),
            vec![0; FLASH_SIZE as usize],
            Some(Model::Z3805A),
            Eeprom::File {
                path: PathBuf::from("eeprom.bin"),
                dump: None,
            },
            jiff::Timestamp::UNIX_EPOCH + jiff::SignedDuration::from_hours(500_000),
        )
        .expect("a run");
        config.synthetic.changes = vec!["set=3 at=60".parse().expect("a change")];
        config.core = Core::Mc683xx;
        assert!(config.check().is_ok());
        config.core = Core::Unicorn;
        assert!(matches!(
            config.check(),
            Err(ConfigError::GpsChangeOnUnicorn)
        ));
        config.core = Core::Mc683xx;
        config.gps = GpsSource::External("127.0.0.1:0".to_owned());
        assert!(matches!(
            config.check(),
            Err(ConfigError::GpsChangeWithoutEngine)
        ));
        config.gps = GpsSource::Synthetic;
        config.synthetic.changes = vec!["set=12".parse().expect("a change")];
        let refused = config.check().expect_err("refused");
        assert!(
            refused
                .to_string()
                .starts_with("--gps-change 1: PRN 12 is not in the sky"),
            "{refused}"
        );
    }

    /// The 58503B's board is its board file's: Unicorn's board in code
    /// has no ACIA.
    #[test]
    fn the_58503b_is_mc683xxs_alone() {
        let mut config = RunConfig::new(
            PathBuf::from("image.bin"),
            vec![0; FLASH_SIZE as usize],
            Some(Model::Hp58503B),
            Eeprom::File {
                path: PathBuf::from("eeprom.bin"),
                dump: None,
            },
            jiff::Timestamp::UNIX_EPOCH + jiff::SignedDuration::from_hours(500_000),
        )
        .expect("a run");
        config.core = Core::Mc683xx;
        assert!(config.check().is_ok());
        config.core = Core::Unicorn;
        assert!(matches!(config.check(), Err(ConfigError::ModelOnUnicorn)));
    }

    /// An image of a revision with a board of its own runs on that board
    /// file by default, the Z3805A 1.01.03's with its Furuno, and on
    /// mc683xx alone: Unicorn's board in code has the model's Oncore.
    #[test]
    fn a_revisions_own_board_is_its_images_and_mc683xxs_alone() {
        let mut image = vec![0; FLASH_SIZE as usize];
        image[0x100..0x107].copy_from_slice(b"Z3805A\0");
        let config = |image: Vec<u8>| {
            RunConfig::new(
                PathBuf::from("image.bin"),
                image,
                None,
                Eeprom::File {
                    path: PathBuf::from("eeprom.bin"),
                    dump: None,
                },
                jiff::Timestamp::UNIX_EPOCH + jiff::SignedDuration::from_hours(500_000),
            )
            .expect("a run")
        };
        assert!(config(image.clone()).board.ends_with("boards/z3805a.toml"));
        image[0x200..0x208].copy_from_slice(b"1.01.03\0");
        let mut config = config(image);
        assert_eq!(config.model, Model::Z3805A);
        assert!(config.board.ends_with("boards/z3805a-10103.toml"));
        config.core = Core::Mc683xx;
        assert!(config.check().is_ok());
        config.core = Core::Unicorn;
        assert!(matches!(config.check(), Err(ConfigError::ModelOnUnicorn)));
    }

    /// The time code is turned off only where the image starts it at
    /// power-up: the Z3816A's, not the Z3805A's.
    #[test]
    fn the_time_code_is_turned_off_only_where_it_starts() {
        let run = |model| {
            let mut config = RunConfig::new(
                PathBuf::from("image.bin"),
                vec![0; FLASH_SIZE as usize],
                Some(model),
                Eeprom::File {
                    path: PathBuf::from("eeprom.bin"),
                    dump: None,
                },
                jiff::Timestamp::UNIX_EPOCH + jiff::SignedDuration::from_hours(500_000),
            )
            .expect("a run");
            config.core = Core::Mc683xx;
            config.time_code_off = true;
            config.check()
        };
        assert!(run(Model::Z3816A).is_ok());
        let refused = run(Model::Z3805A).expect_err("refused");
        assert!(
            matches!(refused, ConfigError::TimeCodeNotStarted("z3805a")),
            "{refused}"
        );
    }

    #[test]
    fn a_stop_is_a_span_of_time_in_cycles() {
        assert_eq!(
            StopAfter::new(1.5).expect("a span").cycles(),
            Cycles(CPU_HZ * 3 / 2)
        );
        for seconds in [f64::INFINITY, f64::NAN, -1.0] {
            assert!(StopAfter::new(seconds).is_err(), "{seconds}");
        }
    }
}
