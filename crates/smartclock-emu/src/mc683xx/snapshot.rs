//! A run's snapshot (docs/emulator.md, "Snapshots"): the board's own,
//! `Board::save`'s, with the memories the image filled and the firmware
//! left as they were cut out of it, beside what the run keeps off the
//! board, under a header that ties it to the build, the image, the
//! board file and the options that shaped the board.  A snapshot of
//! another is refused, the field named with both values, never
//! migrated.
//!
//! The file is `MAGIC`, the container's `VERSION` (`u32`,
//! little-endian), then three sections, each its length (`u64`,
//! little-endian) and its bytes: the header and the run's side, each in
//! mc683xx-cpu32's snapshot encoding under `VERSION`, and the board's
//! snapshot with the image's memories cut out (`Header::elided`).

use std::collections::HashMap;
use std::path::PathBuf;

use mc683xx_board::time::Time;
use mc683xx_cpu32::state::StateError;
use mc683xx_cpu32::state::decode;
use mc683xx_cpu32::state::encode;
use serde::Deserialize;
use serde::Serialize;
use sha2::Digest;
use sha2::Sha256;

use super::carried::Carried;
use super::time_code::TimeCodeOff;
use crate::board::ocxo::Terms as OcxoTerms;
use crate::board::profile::Model;
use crate::board::snapshot::VERSION as MODELS_VERSION;
use crate::config::ConfigError;
use crate::config::RunConfig;
use crate::gps::scenario::GpsChange;

/// What a snapshot starts with.
pub(super) const MAGIC: [u8; 8] = *b"SCEMSNAP";
/// The container's format: a change to the layout, the header or the
/// run's side changes it.
const VERSION: u32 = 1;
/// The bytes of a section's length.
pub(super) const LENGTH_BYTES: usize = size_of::<u64>();

/// The fields a header check names, as the refusal says them.
const BUILD: &str = "build";
const CONTAINER: &str = "snapshot container format";
const MODELS: &str = "smartclock-emu models' format";
const GPS_ENGINE: &str = "smartclock-gps engine state format";
const BOARD_FORMAT: &str = "mc683xx board format";
const CHIP_FORMAT: &str = "mc683xx chip format";
const CPU_FORMAT: &str = "mc683xx CPU format";
const IMAGE: &str = "image's SHA-256";
const BOARD_FILE: &str = "board file's SHA-256";

/// The sections, as a refusal names them.
const HEADER: &str = "header";
const RUN_SIDE: &str = "run's side";
const BOARD: &str = "board";

/// Why a snapshot was not saved or not restored.
#[derive(Debug, thiserror::Error)]
pub enum SnapshotError {
    /// Bytes that are no snapshot.
    #[error("not an emulator snapshot: it does not start with {:?}", MAGIC_TEXT)]
    NotSnapshot,
    /// A snapshot cut short.
    #[error("the snapshot is cut short in its {0}")]
    Truncated(&'static str),
    /// A field of the snapshot not this run's: the build, a format, the
    /// image, the board file or a board-shaping option.
    #[error("the snapshot's {field} is {saved}, this run's {given}")]
    Differs {
        /// The field, an option as the command line names it.
        field: String,
        /// The snapshot's.
        saved: String,
        /// This run's.
        given: String,
    },
    /// A section that does not decode.
    #[error("the snapshot's {section} does not read")]
    Unreadable {
        /// The section.
        section: &'static str,
        /// Why.
        #[source]
        source: StateError,
    },
    /// A snapshot that decodes but no run saved.
    #[error("the snapshot is inconsistent: {0}")]
    Inconsistent(String),
    /// A run whose state is not saved or restored: its core, its engine
    /// or its EEPROM.
    #[error(transparent)]
    Unsavable(#[from] ConfigError),
    /// The board would not save, or would not take the snapshot's: a
    /// part named.
    #[error("the board's snapshot: {0}")]
    Board(#[source] StateError),
    /// A save asked while something is in flight between the host and
    /// the board.
    #[error("nothing saved while {0}")]
    Busy(&'static str),
    /// A script's save step the run cannot take, refused as it starts.
    #[error("the script's line {line}: {source}")]
    Step {
        /// The save step's line.
        line: usize,
        /// Why it cannot be taken.
        source: Box<SnapshotError>,
    },
    /// A save asked of a run that has failed.
    #[error("nothing saved: the run has failed")]
    Failed,
    /// A run that ended before its `--save-at`.
    #[error("the run ended at {ended} s of board time, before --save-at's {at} s: nothing saved")]
    NotReached {
        /// `--save-at`'s seconds.
        at: f64,
        /// The run's end, seconds.
        ended: f64,
    },
    /// The snapshot's file not written.
    #[error("writing the snapshot {}", path.display())]
    Write {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: std::io::Error,
    },
}

/// `MAGIC` as text, for the refusal.
const MAGIC_TEXT: &str = "SCEMSNAP";

/// The formats a snapshot holds its parts in: each must be this
/// build's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Formats {
    /// smartclock-emu's models' (`board::snapshot::VERSION`).
    models: u32,
    /// smartclock-gps's engine state's.
    gps: u32,
    /// mc683xx's board's, chip's and CPU's.
    board: u32,
    chip: u32,
    cpu: u32,
}

impl Formats {
    /// This build's.
    fn this() -> Self {
        Self {
            models: MODELS_VERSION,
            gps: smartclock_gps::engine::state::STATE_VERSION,
            board: mc683xx_board::state::VERSION,
            chip: mc683xx_mc68331::state::VERSION,
            cpu: mc683xx_cpu32::state::VERSION,
        }
    }

    /// Each, named, as a refusal says it.
    fn named(self) -> [(&'static str, u32); 5] {
        [
            (MODELS, self.models),
            (GPS_ENGINE, self.gps),
            (BOARD_FORMAT, self.board),
            (CHIP_FORMAT, self.chip),
            (CPU_FORMAT, self.cpu),
        ]
    }
}

/// A run of the image's bytes cut out of the board's snapshot, which
/// the restoring run's image gives back: where it was, in the snapshot
/// as it stood after the runs before it were cut, and where in the
/// image its bytes are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Elided {
    /// Where its bytes were.
    offset: u64,
    /// Where they start in the image, and how many.
    start: u64,
    length: u64,
}

/// What a snapshot is of, checked before anything is restored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Header {
    /// The build that saved it, `smartclock::VERSION`.
    build: String,
    /// Its parts' formats.
    formats: Formats,
    /// The SHA-256 of the image and of the board file as read.
    image: [u8; 32],
    board_file: [u8; 32],
    /// The options that shaped the board.
    pub(super) shape: Shape,
    /// Board time since the run's start at the save.
    pub(super) at: Time,
    /// The runs of the image's bytes cut out of the board's snapshot,
    /// in the order they were cut.
    pub(super) elided: Vec<Elided>,
    /// The memories the image fills that the firmware had rewritten,
    /// whose bytes it wrote the snapshot holds.
    pub(super) kept: Vec<String>,
}

impl Header {
    /// The header of a snapshot of `config`'s run at `at`, its board
    /// file's text `board_file`, with `elided` cut and `kept` whole.
    pub(super) fn new(
        config: &RunConfig,
        board_file: [u8; 32],
        at: Time,
        elided: Vec<Elided>,
        kept: Vec<String>,
    ) -> Self {
        Self {
            build: smartclock::VERSION.to_owned(),
            formats: Formats::this(),
            image: Sha256::digest(&config.image).into(),
            board_file,
            shape: Shape::of(config),
            at,
            elided,
            kept,
        }
    }

    /// Refused unless this build saved it.
    fn check_build(&self) -> Result<(), SnapshotError> {
        differs(BUILD, self.build.as_str(), smartclock::VERSION)?;
        let this = Formats::this().named();
        for ((field, saved), (_, given)) in self.formats.named().into_iter().zip(this) {
            differs(field, saved, given)?;
        }
        Ok(())
    }

    /// Refused unless `config`'s run, its board file's text
    /// `board_file`, is the one that saved it: its image, its board file
    /// and the options that shape the board.
    pub(super) fn check_run(
        &self,
        config: &RunConfig,
        board_file: [u8; 32],
    ) -> Result<(), SnapshotError> {
        let image: [u8; 32] = Sha256::digest(&config.image).into();
        differs(IMAGE, hex(&self.image), hex(&image))?;
        differs(BOARD_FILE, hex(&self.board_file), hex(&board_file))?;
        self.shape.check(&Shape::of(config), &|_| true)
    }
}

/// Refused, naming `field`, unless `saved` is `given`.
fn differs<T: PartialEq + ToString>(field: &str, saved: T, given: T) -> Result<(), SnapshotError> {
    if saved == given {
        Ok(())
    } else {
        Err(SnapshotError::Differs {
            field: field.to_owned(),
            saved: saved.to_string(),
            given: given.to_string(),
        })
    }
}

/// `bytes` in hexadecimal.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The options that shape the board, as the run's: a restore takes them
/// from the snapshot, and refuses one given otherwise.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Shape {
    /// `--model`'s name.
    model: String,
    seed: u64,
    ocxo: OcxoTerms,
    latitude: f64,
    longitude: f64,
    height: f64,
    /// `--gps-start`'s, RFC 3339: the engine's UTC at the run's start,
    /// put early by a fast-forward as the run put it.
    start: String,
    leap_seconds: i8,
    /// `--gps-change`'s, each as it reads.
    changes: Vec<String>,
    horizontal_noise: f64,
    vertical_noise: f64,
    gps_engine: Option<String>,
    fpga_design: Option<String>,
    skip_warm_up: bool,
    time_code_off: bool,
}

/// Each option the shape holds, as the command line and clap name it.
const OPTIONS: [(&str, &str); 20] = [
    ("--model", "model"),
    ("--seed", "seed"),
    ("--ocxo-offset", "ocxo_offset"),
    ("--ocxo-aging", "ocxo_aging"),
    ("--ocxo-warm-up", "ocxo_warm_up"),
    ("--ocxo-efc-gain", "ocxo_efc_gain"),
    ("--ocxo-white-fm", "ocxo_white_fm"),
    ("--ocxo-random-walk-fm", "ocxo_random_walk_fm"),
    ("--gps-latitude", "gps_latitude"),
    ("--gps-longitude", "gps_longitude"),
    ("--gps-height", "gps_height"),
    ("--gps-start", "gps_start"),
    ("--gps-leap-seconds", "gps_leap_seconds"),
    ("--gps-change", "gps_change"),
    ("--gps-horizontal-noise", "gps_horizontal_noise"),
    ("--gps-vertical-noise", "gps_vertical_noise"),
    ("--gps-engine", "gps_engine"),
    ("--fpga-design", "fpga_design"),
    ("--skip-warm-up", "skip_warm_up"),
    ("--time-code-off", "time_code_off"),
];

impl Shape {
    /// `config`'s.
    pub(super) fn of(config: &RunConfig) -> Self {
        let synthetic = &config.synthetic;
        Self {
            model: model_name(config.model),
            seed: config.seed,
            ocxo: config.ocxo,
            latitude: synthetic.latitude,
            longitude: synthetic.longitude,
            height: synthetic.height,
            start: synthetic.start.to_string(),
            leap_seconds: synthetic.leap_seconds,
            changes: synthetic.changes.iter().map(ToString::to_string).collect(),
            horizontal_noise: synthetic.horizontal_noise,
            vertical_noise: synthetic.vertical_noise,
            gps_engine: config.gps_engine.clone(),
            fpga_design: config.fpga_design.clone(),
            skip_warm_up: config.skip_warm_up,
            time_code_off: config.time_code_off,
        }
    }

    /// Each option's value, as text, in `OPTIONS`' order.
    fn values(&self) -> [String; 20] {
        let term = |term: Option<f64>| {
            term.map_or_else(|| "the board file's".to_owned(), |y| y.to_string())
        };
        let named = |name: &Option<String>| {
            name.clone()
                .unwrap_or_else(|| "the board file's".to_owned())
        };
        [
            self.model.clone(),
            self.seed.to_string(),
            term(self.ocxo.offset),
            term(self.ocxo.aging),
            term(self.ocxo.warm_up),
            term(self.ocxo.efc_gain),
            term(self.ocxo.white_fm),
            term(self.ocxo.random_walk_fm),
            self.latitude.to_string(),
            self.longitude.to_string(),
            self.height.to_string(),
            self.start.clone(),
            self.leap_seconds.to_string(),
            format!("{:?}", self.changes),
            self.horizontal_noise.to_string(),
            self.vertical_noise.to_string(),
            named(&self.gps_engine),
            named(&self.fpga_design),
            self.skip_warm_up.to_string(),
            self.time_code_off.to_string(),
        ]
    }

    /// Refused, naming the first option `given` says the command line
    /// gave whose value `run`'s is not this one's.
    fn check(&self, run: &Self, given: &dyn Fn(&str) -> bool) -> Result<(), SnapshotError> {
        for (((option, id), saved), value) in OPTIONS.iter().zip(self.values()).zip(run.values()) {
            if given(id) {
                differs(option, saved, value)?;
            }
        }
        Ok(())
    }

    /// `config` with these options.
    fn put(self, config: &mut RunConfig) -> Result<(), SnapshotError> {
        let inconsistent = |what: String| SnapshotError::Inconsistent(what);
        config.model = <Model as clap::ValueEnum>::from_str(&self.model, false)
            .map_err(|_| inconsistent(format!("no model {:?}", self.model)))?;
        config.seed = self.seed;
        config.ocxo = self.ocxo;
        let synthetic = &mut config.synthetic;
        synthetic.latitude = self.latitude;
        synthetic.longitude = self.longitude;
        synthetic.height = self.height;
        synthetic.start = self
            .start
            .parse()
            .map_err(|_| inconsistent(format!("no start {:?}", self.start)))?;
        synthetic.start_from_clock = false;
        synthetic.leap_seconds = self.leap_seconds;
        synthetic.changes = self
            .changes
            .iter()
            .map(|change| {
                change
                    .parse::<GpsChange>()
                    .map_err(|_| inconsistent(format!("no change {change:?}")))
            })
            .collect::<Result<_, _>>()?;
        synthetic.horizontal_noise = self.horizontal_noise;
        synthetic.vertical_noise = self.vertical_noise;
        config.gps_engine = self.gps_engine;
        config.fpga_design = self.fpga_design;
        config.skip_warm_up = self.skip_warm_up;
        config.time_code_off = self.time_code_off;
        Ok(())
    }
}

/// `model`'s name, as `--model` takes it.
fn model_name(model: Model) -> String {
    clap::ValueEnum::to_possible_value(&model)
        .map(|value| value.get_name().to_owned())
        .unwrap_or_default()
}

/// What the run keeps off the board, as a snapshot holds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct RunSide {
    /// What the power-up carries now, and what it was built with.
    pub(super) carried: Carried,
    pub(super) built: Carried,
    /// The EFC the oscillator was put on frequency at
    /// (`Loaded::start_efc`).
    pub(super) start_efc: f64,
    /// The alarm output's level as last reported.
    pub(super) alarm: Option<bool>,
    /// The next position record's and truth record's times, while
    /// traced.
    pub(super) next_position: Option<Time>,
    pub(super) next_truth: Option<Time>,
    /// `--time-code-off`'s command, where it stands.
    pub(super) time_code_off: TimeCodeOff,
    /// When the power-up last reset, on its board time.
    pub(super) last_reset: Time,
}

impl RunSide {
    /// Refused unless it is a run's at `at`: its numbers finite, its
    /// power-up's start no later than `at`.
    fn check(&self, at: Time) -> Result<(), SnapshotError> {
        let finite = [
            self.start_efc,
            self.carried.crystal.aged,
            self.carried.crystal.walk,
            self.carried.crystal.steps,
            self.built.crystal.aged,
            self.built.crystal.walk,
            self.built.crystal.steps,
            self.carried.pulse_faults.jitter,
            self.built.pulse_faults.jitter,
        ]
        .into_iter()
        .all(f64::is_finite);
        if !finite {
            return Err(SnapshotError::Inconsistent(
                "a number of the run's side is not finite".to_owned(),
            ));
        }
        if self.carried.epoch > at || self.built.epoch != self.carried.epoch {
            return Err(SnapshotError::Inconsistent(format!(
                "the power-up's start, {} ps, after the save's {} ps",
                self.carried.epoch.picos(),
                at.picos()
            )));
        }
        Ok(())
    }
}

/// A snapshot read: its header checked against this build, its run's
/// side and its board's snapshot still as saved.
#[derive(Debug)]
pub(super) struct Opened<'a> {
    pub(super) header: Header,
    run: &'a [u8],
    pub(super) board: &'a [u8],
}

impl<'a> Opened<'a> {
    /// `bytes` read, its magic, container format, build and formats
    /// checked.
    pub(super) fn read(bytes: &'a [u8]) -> Result<Self, SnapshotError> {
        let rest = bytes
            .strip_prefix(&MAGIC)
            .ok_or(SnapshotError::NotSnapshot)?;
        let (version, rest) = rest
            .split_first_chunk::<{ size_of::<u32>() }>()
            .ok_or(SnapshotError::Truncated(CONTAINER))?;
        differs(CONTAINER, u32::from_le_bytes(*version), VERSION)?;
        let (header, rest) = section(rest, HEADER)?;
        let (run, rest) = section(rest, RUN_SIDE)?;
        let (board, rest) = section(rest, BOARD)?;
        if !rest.is_empty() {
            return Err(SnapshotError::Inconsistent(format!(
                "{} bytes past its sections",
                rest.len()
            )));
        }
        let header: Header =
            decode(VERSION, header).map_err(|source| SnapshotError::Unreadable {
                section: HEADER,
                source,
            })?;
        header.check_build()?;
        Ok(Self { header, run, board })
    }

    /// Its run's side, checked.
    pub(super) fn run_side(&self) -> Result<RunSide, SnapshotError> {
        let run: RunSide =
            decode(VERSION, self.run).map_err(|source| SnapshotError::Unreadable {
                section: RUN_SIDE,
                source,
            })?;
        run.check(self.header.at)?;
        Ok(run)
    }
}

/// A section of `bytes`, and the bytes after it.
fn section<'a>(bytes: &'a [u8], name: &'static str) -> Result<(&'a [u8], &'a [u8]), SnapshotError> {
    let (length, rest) = bytes
        .split_first_chunk::<LENGTH_BYTES>()
        .ok_or(SnapshotError::Truncated(name))?;
    usize::try_from(u64::from_le_bytes(*length))
        .ok()
        .and_then(|length| rest.split_at_checked(length))
        .ok_or(SnapshotError::Truncated(name))
}

/// The snapshot of `header`, `run` and the board's snapshot with the
/// memories cut out, `board`.
pub(super) fn write(header: &Header, run: &RunSide, board: &[u8]) -> Vec<u8> {
    let mut bytes = MAGIC.to_vec();
    bytes.extend(VERSION.to_le_bytes());
    for section in [&encode(VERSION, header), &encode(VERSION, run), board] {
        bytes.extend((section.len() as u64).to_le_bytes());
        bytes.extend_from_slice(section);
    }
    bytes
}

/// The options of `snapshot`'s run put on `config`, but those
/// `given` says the command line gave, each of which must be the
/// snapshot's.
pub(super) fn shape_from(
    config: &mut RunConfig,
    snapshot: &[u8],
    given: &dyn Fn(&str) -> bool,
) -> Result<(), SnapshotError> {
    let opened = Opened::read(snapshot)?;
    let shape = opened.header.shape;
    shape.check(&Shape::of(config), given)?;
    shape.put(config)
}

/// How long a run of the image's bytes is cut out of a board's snapshot
/// at the least: the firmware's own data copied into RAM, its FPGA's
/// configuration, as well as the memories the image fills.
pub(super) const SHORTEST_RUN: usize = 64;
/// The image is indexed by its windows of this many bytes, at multiples
/// of it, so that every run of `SHORTEST_RUN` holds one whole.
pub(super) const WINDOW: usize = SHORTEST_RUN / 2;

/// How many images' worth of bytes a board's snapshot's runs hold at
/// most: once in the memories it fills, and less than once again in
/// what the firmware copies of it elsewhere.  A snapshot whose runs hold
/// more is no run's, and is refused before anything is allocated for
/// it.
const IMAGES_CUT: u64 = 2;

/// `blob`, a board's snapshot, with each run of `image`'s bytes in it of
/// `SHORTEST_RUN` or more cut out (a window of one byte repeated is no
/// run's start, so that the RAM's zeros are not cut a piece at a time):
/// the snapshot cut, and what was cut, the last first.
pub(super) fn elide(blob: &[u8], image: &[u8]) -> (Vec<u8>, Vec<Elided>) {
    let mut windows: HashMap<&[u8], Vec<usize>> = HashMap::new();
    for (index, window) in image.as_chunks::<WINDOW>().0.iter().enumerate() {
        if window.iter().any(|&byte| byte != window[0]) {
            windows
                .entry(window.as_slice())
                .or_default()
                .push(index * WINDOW);
        }
    }
    let mut runs = Vec::new();
    let mut from = 0;
    let mut at = 0;
    while at + WINDOW <= blob.len() {
        let longest = windows
            .get(&blob[at..at + WINDOW])
            .into_iter()
            .flatten()
            .map(|&found| {
                let back = blob[from..at]
                    .iter()
                    .rev()
                    .zip(image[..found].iter().rev())
                    .take_while(|(blob, image)| blob == image)
                    .count();
                let ahead = blob[at..]
                    .iter()
                    .zip(&image[found..])
                    .take_while(|(blob, image)| blob == image)
                    .count();
                (at - back, found - back, back + ahead)
            })
            .max_by_key(|&(_, _, length)| length);
        match longest {
            Some((offset, start, length)) if length >= SHORTEST_RUN => {
                runs.push(Elided {
                    offset: offset as u64,
                    start: start as u64,
                    length: length as u64,
                });
                from = offset + length;
                at = from;
            }
            _ => at += 1,
        }
    }
    let mut cut = Vec::with_capacity(blob.len());
    let mut kept_from = 0;
    for run in &runs {
        let offset = run.offset as usize;
        cut.extend_from_slice(&blob[kept_from..offset]);
        kept_from = offset + run.length as usize;
    }
    cut.extend_from_slice(&blob[kept_from..]);
    // each offset as the snapshot stands with the runs after it cut
    runs.reverse();
    (cut, runs)
}

/// `blob` with each run `elided` cut out put back from `image`, the last
/// cut first.
pub(super) fn splice(
    blob: &[u8],
    elided: &[Elided],
    image: &[u8],
) -> Result<Vec<u8>, SnapshotError> {
    let total = elided
        .iter()
        .try_fold(0_u64, |total, run| total.checked_add(run.length))
        .filter(|&total| total <= IMAGES_CUT * image.len() as u64)
        .ok_or_else(|| {
            SnapshotError::Inconsistent("runs of the image past the image's bytes".to_owned())
        })?;
    let mut spliced = Vec::with_capacity(blob.len() + total as usize);
    spliced.extend_from_slice(blob);
    for run in elided.iter().rev() {
        let bytes = usize::try_from(run.start)
            .ok()
            .zip(usize::try_from(run.length).ok())
            .and_then(|(start, length)| image.get(start..start.checked_add(length)?));
        let offset = usize::try_from(run.offset)
            .ok()
            .filter(|&offset| offset <= spliced.len());
        let (Some(bytes), Some(offset)) = (bytes, offset) else {
            return Err(SnapshotError::Inconsistent(format!(
                "a run of the image's bytes {}+{} at {}, past the image or the board's {} bytes",
                run.start,
                run.length,
                run.offset,
                spliced.len()
            )));
        };
        spliced.splice(offset..offset, bytes.iter().copied());
    }
    Ok(spliced)
}

#[cfg(test)]
mod tests {
    use sha2::Digest;
    use sha2::Sha256;

    use mc683xx_board::time::Time;

    use super::CHIP_FORMAT;
    use super::Carried;
    use super::Header;
    use super::Opened;
    use super::RunSide;
    use super::SHORTEST_RUN;
    use super::TimeCodeOff;
    use super::elide;
    use super::splice;
    use super::write;

    /// The image's runs cut out of a snapshot go back where they were,
    /// one at the very start and one at the very end among them; a run
    /// shorter than `SHORTEST_RUN` and the zeros stay.
    #[test]
    fn the_images_runs_cut_out_go_back_where_they_were() {
        // bytes with no run of their own repeated
        let image: Vec<u8> = (0..128_u32)
            .flat_map(|index| Sha256::digest(index.to_le_bytes()))
            .collect();
        let blob = [
            &image[100..400],
            &[1, 2, 3][..],
            &image[1000..1000 + SHORTEST_RUN - 1],
            &[0; 500],
            &image[2000..3000],
            &[9],
            &image[3500..],
        ]
        .concat();
        let (cut, elided) = elide(&blob, &image);
        assert_eq!(elided.len(), 3, "{elided:?}");
        assert_eq!(
            cut,
            [
                &[1, 2, 3][..],
                &image[1000..1000 + SHORTEST_RUN - 1],
                &[0; 500],
                &[9]
            ]
            .concat()
        );
        assert_eq!(splice(&cut, &elided, &image).expect("spliced"), blob);
        assert!(
            splice(&cut, &elided, &image[..3000]).is_err(),
            "another image"
        );
        assert!(splice(&cut[..2], &elided, &image).is_err(), "cut short");
    }

    /// A snapshot of another build, or one holding a part in another
    /// format, is refused naming which and both values, before anything
    /// past its header is read.
    #[test]
    fn another_builds_snapshot_is_refused_by_name() {
        let config = super::super::tests::config(
            "third_party/firmware/images/58503a-3704.bin",
            "snapshot-header",
        );
        let header = Header::new(&config, [0; 32], Time::ZERO, Vec::new(), Vec::new());
        let refusal = |header: &Header| {
            let run = RunSide {
                carried: Carried::default(),
                built: Carried::default(),
                start_efc: 0.0,
                alarm: None,
                next_position: None,
                next_truth: None,
                time_code_off: TimeCodeOff::Unasked,
                last_reset: Time::ZERO,
            };
            let bytes = write(header, &run, &[]);
            Opened::read(&bytes)
                .map(|_| ())
                .expect_err("refused")
                .to_string()
        };
        let other = Header {
            build: "0.0.0".to_owned(),
            ..header.clone()
        };
        assert_eq!(
            refusal(&other),
            format!(
                "the snapshot's build is 0.0.0, this run's {}",
                smartclock::VERSION
            )
        );
        let mut formats = header.formats;
        formats.chip += 1;
        let other = Header { formats, ..header };
        assert_eq!(
            refusal(&other),
            format!(
                "the snapshot's {CHIP_FORMAT} is {}, this run's {}",
                formats.chip,
                formats.chip - 1
            )
        );
    }
}
