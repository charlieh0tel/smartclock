//! The OCXO: a 10 MHz oscillator whose frequency follows its EFC.  It
//! knows nothing of what it clocks; its input is the EFC's DAC word, as
//! the DAC's output holds it, and its output a clock signal
//! (clock.rs), which the board takes to the FPGA's clock input.
//!
//! Its fractional frequency offset, `y`, is
//!
//!     y = offset + gain x 16 x (word - 0x8000)
//!           + aging x days + warm_up x heating + noise + steps
//!
//! - *The EFC.*  `efc_write_dithered` (dac.c) writes the loop's 20-bit
//!   EFC, dithered, as its top 16 bits (`EFC_DAC_SHIFT`, 4) to the
//!   AD569 on QSPI device 7, and `efc_write` then writes 0 to
//!   `efc_strobe`, `0x306000` (restart.md, "The chip selects", where the
//!   strobe is "not identified").  *Inferred:* the strobe loads the
//!   word into the DAC's output, since `qspi_efc_test` (selftest.c)
//!   writes its patterns without one; so a word reaches the oscillator
//!   only with its strobe.  The gain is the firmware's G, 6.25e-13 of
//!   frequency an EFC count (structures.md, "The EFC's gain";
//!   `efc_gain_set`), 1e-11 a step of the DAC, the frequency rising
//!   with the count (counter.md, "The sign, and the loop", inferred
//!   there; efc.md, "The pull, measured", has it rising on a 58503A).
//!   Real units differ from G: 3.94e-13 measured on a 58503A (efc.md),
//!   6.0e-13 on the bench Z3801A (ocxo.md), so the gain is an option.
//!   The middle, where the EFC adds nothing, is the 20-bit range's,
//!   524288 (storage.md, "The lifetime record": the EFC "as
//!   mid-scale"), the DAC's `0x8000`; before the first strobe the DAC
//!   holds that, a pick.
//! - *Aging,* fractional frequency a day, linear from the run's first
//!   power-up, a power cycle carrying it (`Crystal`); the 10811-60159's
//!   is under 2.5e-10 a day (ocxo.md, "Specification").
//! - *Warm-up,* the offset at power-up, falling as the oven settles, in
//!   the shape of the oven's heating (analog.rs, `heating`: full power four
//!   minutes, then a time constant of 150 s); the 10811 is within 5e-9
//!   of its final frequency ten minutes after turn-on (ocxo.md,
//!   "Power"), which a warm-up of 5.5e-8 or less meets.
//! - *Noise,* drawn once a second of the board's time from the board's
//!   seed: white frequency noise, each second's frequency off by a
//!   normal value of the spread given (so a random walk of phase), and
//!   a random walk of frequency, each second's step of the spread
//!   given.  A power cycle carries the generator's place and the walk's
//!   sum, so that a seeded run's draws go on rather than repeat.
//! - *Steps,* the frequency steps a script's `ocxo-step` faults give
//!   (docs/emulator.md, "The faults"), summed, each from its instant,
//!   the phase going on through it; a change of the crystal, which a
//!   power cycle carries.
//!
//! Every term defaults to 0 but the gain: an oscillator exactly on
//! frequency at the EFC's middle.
//!
//! The phase is integrated exactly: `y` is held constant between
//! changes (each strobe, and each slice of the board's time when aging,
//! warm-up or noise move it), quantized to 1e-18, and the phase is kept
//! as whole parts and a remainder, so that no rounding accumulates and
//! the edges over any span are the integral's, whatever the board's
//! cycles are, with no product that passes i128 however long a
//! frequency is held.  A time after the last change is projected at the
//! present frequency: the board asks again once it has moved on.  The
//! history is kept for `RETAIN_SECONDS`; a time older than that is
//! extrapolated from the oldest kept, not exact.

use std::collections::VecDeque;

use super::analog::Warmth;
use super::clock::Clock;
use super::clock::IDEAL_HZ;
use super::clock::Phase;
use super::clock::Tick;
use super::noise::Noise;
use super::time::CPU_HZ;
use super::time::Cycles;

/// The phase's parts: a board cycle is `PARTS_PER_CYCLE` of them at the
/// nominal frequency, an oscillator period `PARTS_PER_TICK`, both whole.
const PARTS_PER_CYCLE: i128 = IDEAL_HZ as i128;
const PARTS_PER_TICK: i128 = CPU_HZ as i128;
/// The unit of `y` in the phase's rate: 1e-18.
const RATE_SCALE: i128 = 1_000_000_000_000_000_000;
/// `RATE_SCALE`'s power of ten, the exponent of `y`'s unit.
#[cfg(feature = "mc683xx")]
pub(crate) const RATE_EXPONENT: i32 = -18;
/// Picoseconds a second.
#[cfg(feature = "mc683xx")]
const PICOSECONDS_PER_SECOND: i128 = 1_000_000_000_000;
/// A picosecond in the phase's parts, in `RATE_SCALE`ths: a second is
/// `CPU_HZ` cycles of `PARTS_PER_CYCLE`, a whole number of picoseconds'.
#[cfg(feature = "mc683xx")]
const PICOSECOND: i128 = RATE_SCALE * PARTS_PER_CYCLE * CPU_HZ as i128 / PICOSECONDS_PER_SECOND;
/// `RATE_SCALE` and `PICOSECOND` over their greatest common divisor, the
/// truth's rounding reduced so that its product stays within i128.
#[cfg(feature = "mc683xx")]
const SCALE_COMMON: i128 = greatest_common_divisor(RATE_SCALE, PICOSECOND);
#[cfg(feature = "mc683xx")]
const SCALE_REDUCED: i128 = RATE_SCALE / SCALE_COMMON;
#[cfg(feature = "mc683xx")]
const PICOSECOND_REDUCED: i128 = PICOSECOND / SCALE_COMMON;
// the truth rounds a half up as `PICOSECOND / 2` added
#[cfg(feature = "mc683xx")]
const _: () = assert!(PICOSECOND % 2 == 0);

/// The greatest common divisor of `a` and `b`, both positive.
#[cfg(feature = "mc683xx")]
const fn greatest_common_divisor(a: i128, b: i128) -> i128 {
    if b == 0 {
        a
    } else {
        greatest_common_divisor(b, a % b)
    }
}
/// The fastest rate a snapshot holds: under it `Segment::reaching`'s
/// product, a part of a rate times `RATE_SCALE`, stays within i128.
#[cfg(feature = "mc683xx")]
const MOST_RATE: i128 = i128::MAX / RATE_SCALE;
/// `MOST_RATE` as times its own frequency, rounded up: 171.
#[cfg(feature = "mc683xx")]
pub(crate) const FASTEST: u64 = (MOST_RATE / RATE_SCALE + 1) as u64;
/// The board's last time, cycles: past mc683xx's last picosecond, the
/// latest a snapshot's times may be.
#[cfg(feature = "mc683xx")]
const LAST_CYCLE: u64 = (u64::MAX / PICOSECONDS_PER_SECOND as u64 + 1) * CPU_HZ;
/// The largest offset a snapshot's noise or steps may hold, each: a
/// whole frequency, past any oscillator's, so that the rate they give
/// stays under `MOST_RATE`.
#[cfg(feature = "mc683xx")]
const MOST_OFFSET: f64 = 1.0;
/// The most aging a snapshot's crystal may have behind it, seconds:
/// tens of thousands of years, past any run's power-ups.
#[cfg(feature = "mc683xx")]
const MOST_AGED_SECONDS: f64 = 1e12;
/// The most draws a snapshot's noise may have taken: far past any
/// run's, so that drawing on cannot overflow.
#[cfg(feature = "mc683xx")]
const MOST_DRAWS: u64 = u64::MAX / 2;

/// The firmware's G: fractional frequency an EFC count
/// (structures.md, "The EFC's gain").
pub const EFC_GAIN: f64 = 6.25e-13;
/// The EFC's counts a DAC step: the DAC takes the top 16 of 20 bits
/// (dac.c, `EFC_DAC_SHIFT`).
const COUNTS_PER_STEP: f64 = 16.0;
/// The DAC's word at the EFC's middle, 524288 counts.
const MIDDLE: u16 = 0x8000;
/// The EFC's middle, counts.
pub(crate) const MIDDLE_COUNTS: f64 = COUNTS_PER_STEP * MIDDLE as f64;
/// The offset at the EFC's middle that puts an oscillator of EFC gain
/// `efc_gain` on frequency at the EFC `efc`, counts: where `y`'s EFC
/// term cancels it.
#[cfg(feature = "mc683xx")]
pub(crate) const fn on_frequency_at(efc_gain: f64, efc: f64) -> f64 {
    -efc_gain * (efc - MIDDLE_COUNTS)
}
/// Seconds a day, for the aging.
const SECONDS_PER_DAY: f64 = 86_400.0;
/// The noise's interval: a draw each second of the board's time.
const NOISE_INTERVAL: Cycles = Cycles(CPU_HZ);
/// How long the history is kept, seconds of the board's time.  The
/// board's reads never ask before the newest change (measured on the
/// hand-modeled boards); a check of when a fault landed asks back across
/// a short run, `runner.rs`'s 2 s.  Kept longer, the history holds a
/// segment a slice while aging or warm-up move the frequency, which
/// nothing reads.
pub(crate) const RETAIN_SECONDS: u64 = 4;
/// What the noise's seed is mixed with, so that the oscillator's draws
/// are not the ADC's.
const NOISE_STREAM: u64 = 0x0c40_0c40_0c40_0c40;
/// The normals a draw takes: the white term's and the walk's step.
const NORMALS_PER_DRAW: u64 = 2;

/// The oscillator's parameters, fractional frequencies.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "mc683xx", derive(serde::Serialize, serde::Deserialize))]
pub struct Config {
    /// The offset at the EFC's middle, past the warm-up and before any
    /// aging.
    pub offset: f64,
    /// The aging, a day.
    pub aging: f64,
    /// The warm-up's offset at power-up, falling to nothing.
    pub warm_up: f64,
    /// The EFC's gain, an EFC count.
    pub efc_gain: f64,
    /// The white frequency noise's spread, each second.
    pub white_fm: f64,
    /// The random walk of frequency's spread, each second's step.
    pub random_walk_fm: f64,
}

/// An oscillator's parameter it cannot run with.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub(crate) enum OcxoError {
    /// A term that is not a finite number, NaN or infinite: the phase's
    /// rate would be none.
    #[error("the oscillator's {term} is {value}, not a finite number")]
    NotFinite {
        /// The term, as `Config` names it.
        term: &'static str,
        /// Its value.
        value: f64,
    },
}

impl OcxoError {
    /// The term, as `Config` names it.
    pub(crate) fn term(self) -> &'static str {
        match self {
            Self::NotFinite { term, .. } => term,
        }
    }
}

impl Config {
    /// Its terms, each with its name.
    fn terms(self) -> [(&'static str, f64); 6] {
        [
            ("offset", self.offset),
            ("aging", self.aging),
            ("warm_up", self.warm_up),
            ("efc_gain", self.efc_gain),
            ("white_fm", self.white_fm),
            ("random_walk_fm", self.random_walk_fm),
        ]
    }

    /// Whether it has noise to draw.
    fn noisy(self) -> bool {
        self.white_fm != 0.0 || self.random_walk_fm != 0.0
    }

    /// The parameters, if every term is a finite number.
    fn checked(self) -> Result<Self, OcxoError> {
        match self
            .terms()
            .into_iter()
            .find(|(_, value)| !value.is_finite())
        {
            Some((term, value)) => Err(OcxoError::NotFinite { term, value }),
            None => Ok(self),
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            offset: 0.0,
            aging: 0.0,
            warm_up: 0.0,
            efc_gain: EFC_GAIN,
            white_fm: 0.0,
            random_walk_fm: 0.0,
        }
    }
}

/// The oscillator's terms a run gives, fractional frequencies, each
/// `None` to keep the board file's or, on a board without one, the
/// default (`Config::default`): the command line's `--ocxo-*`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[cfg_attr(feature = "mc683xx", derive(serde::Serialize, serde::Deserialize))]
pub struct Terms {
    /// `Config::offset`.
    pub offset: Option<f64>,
    /// `Config::aging`.
    pub aging: Option<f64>,
    /// `Config::warm_up`.
    pub warm_up: Option<f64>,
    /// `Config::efc_gain`.
    pub efc_gain: Option<f64>,
    /// `Config::white_fm`.
    pub white_fm: Option<f64>,
    /// `Config::random_walk_fm`.
    pub random_walk_fm: Option<f64>,
}

impl Terms {
    /// `config` with each term given here in place of its own.
    pub(crate) fn over(self, config: Config) -> Config {
        Config {
            offset: self.offset.unwrap_or(config.offset),
            aging: self.aging.unwrap_or(config.aging),
            warm_up: self.warm_up.unwrap_or(config.warm_up),
            efc_gain: self.efc_gain.unwrap_or(config.efc_gain),
            white_fm: self.white_fm.unwrap_or(config.white_fm),
            random_walk_fm: self.random_walk_fm.unwrap_or(config.random_walk_fm),
        }
    }
}

/// What the crystal keeps through a power cycle, which belongs to it and
/// not to the power: its aging, its noise's place, so that neither
/// starts again, and the frequency steps it has been given
/// (docs/emulator.md, "The controls").  The warm-up is the
/// oven's (`Warmth`), carried beside it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "mc683xx", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct Crystal {
    /// Seconds of aging behind it at power-up.
    pub(crate) aged: f64,
    /// The noise's draws taken, which the generator skips.
    pub(crate) draws: u64,
    /// The random walk of frequency's sum.
    pub(crate) walk: f64,
    /// The frequency steps' sum.
    pub(crate) steps: f64,
}

/// A span over which the frequency and the DAC's word are constant: from
/// `start`, a time in the board's parts (`PARTS_PER_CYCLE` a cycle), the
/// phase is `phase + floor(((t - start) x rate + remainder) /
/// RATE_SCALE)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "mc683xx", derive(serde::Serialize, serde::Deserialize))]
struct Segment {
    /// Where it starts, in the board's parts.
    start: i128,
    /// The phase there, whole parts, and the remainder below a part, in
    /// `RATE_SCALE`ths, from 0 up to `RATE_SCALE`.
    phase: i128,
    remainder: i128,
    /// Phase parts a board part, in `RATE_SCALE`ths: `RATE_SCALE` x
    /// (1 + y).
    rate: i128,
    /// The DAC's word.
    word: u16,
}

impl Segment {
    /// The phase at `at`, the board's parts, at this segment's rate.
    fn phase_at(&self, at: i128) -> (i128, i128) {
        let (whole, remainder) = integrated(at - self.start, self.rate, self.remainder);
        (self.phase + whole, remainder)
    }

    /// The first time, the board's parts, at which the phase reaches
    /// `phase`, at this segment's rate.
    fn reaching(&self, phase: i128) -> i128 {
        // (phase - self.phase) x RATE_SCALE - remainder over the rate,
        // rounded up, whole rates of the phase's parts taken first so
        // that no product passes i128
        let parts = phase - self.phase;
        let (rates, rest) = (parts.div_euclid(self.rate), parts.rem_euclid(self.rate));
        self.start + rates * RATE_SCALE + ceiling(rest * RATE_SCALE - self.remainder, self.rate)
    }
}

/// `span` of the board's parts at `rate` from `remainder`: the whole
/// phase parts and the remainder, in `RATE_SCALE`ths, of `span x rate +
/// remainder` over `RATE_SCALE`, exactly, the rate and the span each
/// split at `RATE_SCALE` so that no product passes i128 however long
/// the span.
fn integrated(span: i128, rate: i128, remainder: i128) -> (i128, i128) {
    let (rate_whole, rate_fraction) = (rate.div_euclid(RATE_SCALE), rate.rem_euclid(RATE_SCALE));
    let (span_high, span_low) = (span.div_euclid(RATE_SCALE), span.rem_euclid(RATE_SCALE));
    // span x rate = (span x rate_whole + span_high x rate_fraction) x
    // RATE_SCALE + span_low x rate_fraction
    let below = span_low * rate_fraction + remainder;
    (
        span * rate_whole + span_high * rate_fraction + below.div_euclid(RATE_SCALE),
        below.rem_euclid(RATE_SCALE),
    )
}

/// `value` over `divisor`, positive, rounded up.
fn ceiling(value: i128, divisor: i128) -> i128 {
    -(-value).div_euclid(divisor)
}

/// The oscillator.
#[derive(Debug)]
pub(crate) struct Ocxo {
    config: Config,
    /// How far its warm-up has come, which its oven's does (analog.rs).
    warmth: Warmth,
    /// The DAC's word, as its last strobe loaded it.
    word: u16,
    /// Seconds of aging behind it at power-up.
    aged: f64,
    /// The noise's generator, the draws taken, the white term drawn last
    /// and the random walk's sum, and the next draw's time, while there
    /// is noise.
    noise: Noise,
    draws: u64,
    white: f64,
    walk: f64,
    next_draw: Option<Cycles>,
    /// The frequency steps given, summed.
    steps: f64,
    /// The frequency's history, oldest first, never empty.
    segments: VecDeque<Segment>,
}

impl Default for Ocxo {
    fn default() -> Self {
        Self::new(Config::default(), super::NOISE_SEED).expect("the defaults are finite")
    }
}

impl Ocxo {
    /// The oscillator at the run's first power-up, with `config` and its
    /// noise from `seed`; refused for a term not a finite number.
    pub(crate) fn new(config: Config, seed: u64) -> Result<Self, OcxoError> {
        Self::resumed(config, seed, Crystal::default())
    }

    /// The oscillator at a power-up, its crystal as `crystal` left it;
    /// refused for a term not a finite number.
    pub(crate) fn resumed(config: Config, seed: u64, crystal: Crystal) -> Result<Self, OcxoError> {
        let config = config.checked()?;
        let mut noise = Noise::new(seed ^ NOISE_STREAM);
        noise.skip(crystal.draws.wrapping_mul(NORMALS_PER_DRAW));
        let mut ocxo = Self {
            config,
            warmth: Warmth::default(),
            word: MIDDLE,
            aged: crystal.aged,
            noise,
            draws: crystal.draws,
            white: 0.0,
            walk: crystal.walk,
            next_draw: config.noisy().then_some(Cycles(0)),
            steps: crystal.steps,
            segments: VecDeque::new(),
        };
        ocxo.draw_due(Cycles(0));
        let rate = ocxo.rate(Cycles(0));
        ocxo.segments.push_back(Segment {
            start: 0,
            phase: 0,
            remainder: 0,
            rate,
            word: MIDDLE,
        });
        Ok(ocxo)
    }

    /// Its warm-up moved to `warmth` at `at`, as its oven's is.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn set_warmth(&mut self, warmth: Warmth, at: Cycles) {
        self.warmth = warmth;
        self.retune(at);
    }

    /// The EFC's DAC loaded with `word` at `at`, by its strobe.
    pub(crate) fn set_efc(&mut self, word: u16, at: Cycles) {
        self.word = word;
        self.retune(at);
    }

    /// Its frequency stepped by `step` at `at`, from there on, the phase
    /// going on through it.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn step(&mut self, step: f64, at: Cycles) {
        self.steps += step;
        self.retune(at);
    }

    /// Time moves on to `now`: the noise's draws due, and the frequency
    /// as aging and warm-up have moved it.
    pub(crate) fn advance(&mut self, now: Cycles) {
        self.draw_due(now);
        self.retune(now);
    }

    /// Whether its frequency moves by itself between the noise's draws:
    /// aging or warm-up.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn drifts(&self) -> bool {
        self.config.aging != 0.0 || self.config.warm_up != 0.0
    }

    /// Its crystal as it stands at `now`, for the next power-up.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn crystal(&self, now: Cycles) -> Crystal {
        Crystal {
            aged: self.aged + seconds(now),
            draws: self.draws,
            walk: self.walk,
            steps: self.steps,
        }
    }

    /// When the noise is next drawn, while there is noise.
    pub(crate) fn next_event(&self) -> Option<Cycles> {
        self.next_draw
    }

    /// The fractional frequency offset at `at`, as it would be retuned
    /// there.
    pub(crate) fn frequency(&self, at: Cycles) -> f64 {
        let Config {
            offset,
            aging,
            warm_up,
            efc_gain,
            ..
        } = self.config;
        let efc = efc_gain * COUNTS_PER_STEP * (f64::from(self.word) - f64::from(MIDDLE));
        offset
            + efc
            + aging * (self.aged + seconds(at)) / SECONDS_PER_DAY
            + warm_up * self.warmth.heating(at)
            + self.white
            + self.walk
            + self.steps
    }

    /// The noise's draws due by `now`.
    fn draw_due(&mut self, now: Cycles) {
        while let Some(at) = self.next_draw.filter(|at| *at <= now) {
            self.white = self.config.white_fm * self.noise.normal();
            self.walk += self.config.random_walk_fm * self.noise.normal();
            self.draws += 1;
            self.next_draw = Some(at + NOISE_INTERVAL);
        }
    }

    /// The phase's rate at `at`.
    fn rate(&self, at: Cycles) -> i128 {
        // y is far inside i128 at 1e-18, and well above -1
        let y = (self.frequency(at) * RATE_SCALE as f64).round() as i128;
        RATE_SCALE.saturating_add(y).max(1)
    }

    /// A new segment from `at` at the frequency and the word there, if
    /// either changed.
    fn retune(&mut self, at: Cycles) {
        let rate = self.rate(at);
        let word = self.word;
        let last = *self.segments.back().expect("never empty");
        if rate == last.rate && word == last.word {
            return;
        }
        let start = parts(at).max(last.start);
        if start == last.start {
            let last = self.segments.back_mut().expect("never empty");
            last.rate = rate;
            last.word = word;
        } else {
            let (phase, remainder) = last.phase_at(start);
            self.segments.push_back(Segment {
                start,
                phase,
                remainder,
                rate,
                word,
            });
        }
        let oldest = start - i128::from(RETAIN_SECONDS) * i128::from(CPU_HZ) * PARTS_PER_CYCLE;
        while self
            .segments
            .get(1)
            .is_some_and(|next| next.start <= oldest)
        {
            self.segments.pop_front();
        }
    }

    /// The segment in force at `at`, the board's parts: the oldest if
    /// `at` is before them all.
    fn segment_at(&self, at: i128) -> &Segment {
        let after = self.segments.partition_point(|segment| segment.start <= at);
        &self.segments[after.saturating_sub(1)]
    }

    /// Where it stands at `at`, exactly, as the history has it: within
    /// `RETAIN_SECONDS` of its last change, and past every change the
    /// board has made by then.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn truth(&self, at: Cycles) -> Truth {
        let parts = parts(at);
        let segment = self.segment_at(parts);
        let (phase, remainder) = segment.phase_at(parts);
        Truth {
            phase: picoseconds(phase - parts, remainder),
            y: segment.rate - RATE_SCALE,
            word: segment.word,
        }
    }
}

/// A phase of `ahead` whole parts and `remainder` `RATE_SCALE`ths in
/// picoseconds, the nearest, a half rounded up: `(ahead x RATE_SCALE +
/// remainder + PICOSECOND / 2)` over `PICOSECOND`, rounded down, both
/// scales reduced by their common factor so that the product stays
/// within i128.
#[cfg(feature = "mc683xx")]
fn picoseconds(ahead: i128, remainder: i128) -> i128 {
    let carried = (remainder + PICOSECOND / 2).div_euclid(SCALE_COMMON);
    (ahead * SCALE_REDUCED + carried).div_euclid(PICOSECOND_REDUCED)
}

/// The oscillator's snapshot: all its future depends on, and the
/// configuration it ran with, which a restore checks against its own
/// rather than takes (docs/emulator.md, "The mc683xx device layer").
#[cfg(feature = "mc683xx")]
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct State {
    /// The configuration it ran with.
    config: Config,
    /// `Ocxo`'s fields of the same names.
    warmth: Warmth,
    word: u16,
    aged: f64,
    noise: Noise,
    draws: u64,
    white: f64,
    walk: f64,
    next_draw: Option<Cycles>,
    steps: f64,
    segments: VecDeque<Segment>,
}

/// Why an oscillator refused a snapshot.
#[cfg(feature = "mc683xx")]
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub(crate) enum RestoreError {
    /// One saved with another configuration.
    #[error("the oscillator's {term} is {built}, the snapshot's {saved}")]
    Config {
        /// The term, as `Config` names it.
        term: &'static str,
        /// The snapshot's.
        saved: f64,
        /// The oscillator's.
        built: f64,
    },
    /// One that no run could have saved.
    #[error("the oscillator's {0}")]
    Inconsistent(&'static str),
}

#[cfg(feature = "mc683xx")]
impl From<RestoreError> for mc683xx_cpu32::state::StateError {
    fn from(error: RestoreError) -> Self {
        match error {
            RestoreError::Config { .. } => Self::mismatch(error.to_string()),
            RestoreError::Inconsistent(_) => Self::invalid(error.to_string()),
        }
    }
}

#[cfg(feature = "mc683xx")]
impl State {
    /// Whether a run could have saved it, with its configuration.
    fn check(&self) -> Result<(), RestoreError> {
        let inconsistent = |what| Err(RestoreError::Inconsistent(what));
        if !self.warmth.possible() {
            return inconsistent("warm-up");
        }
        // NaN is in neither range
        let offsets = [self.white, self.walk, self.steps];
        if !offsets.iter().all(|offset| offset.abs() <= MOST_OFFSET)
            || !(0.0..=MOST_AGED_SECONDS).contains(&self.aged)
        {
            return inconsistent("aging, noise or steps, past any oscillator's");
        }
        if self.next_draw.is_some() != self.config.noisy() {
            return inconsistent("next draw, against its noise");
        }
        if self.next_draw.is_some_and(|at| at.0 > LAST_CYCLE) || self.draws > MOST_DRAWS {
            return inconsistent("next draw or draws, past any run's");
        }
        let Some(last) = self.segments.back() else {
            return inconsistent("empty history");
        };
        if last.word != self.word {
            return inconsistent("DAC word, against its history's");
        }
        let last_part = parts(Cycles(LAST_CYCLE));
        let fastest = i128::from(FASTEST);
        let valid = |segment: &Segment| {
            (0..=last_part).contains(&segment.start)
                && (0..=fastest * last_part).contains(&segment.phase)
                && (1..MOST_RATE).contains(&segment.rate)
                && (0..RATE_SCALE).contains(&segment.remainder)
        };
        if !self.segments.iter().all(valid) {
            return inconsistent("history segment");
        }
        // each segment starts after the last, where its phase had come to
        let continuous =
            self.segments
                .iter()
                .zip(self.segments.iter().skip(1))
                .all(|(before, after)| {
                    after.start > before.start
                        && before.phase_at(after.start) == (after.phase, after.remainder)
                });
        if !continuous {
            return inconsistent("history, not continuous");
        }
        Ok(())
    }
}

#[cfg(feature = "mc683xx")]
impl Ocxo {
    /// Its snapshot: refused for one its restore would refuse, an
    /// oscillator at `MOST_RATE`, about 170 times its frequency, or
    /// faster.
    pub(crate) fn state(&self) -> Result<State, RestoreError> {
        let state = State {
            config: self.config,
            warmth: self.warmth,
            word: self.word,
            aged: self.aged,
            noise: self.noise.clone(),
            draws: self.draws,
            white: self.white,
            walk: self.walk,
            next_draw: self.next_draw,
            steps: self.steps,
            segments: self.segments.clone(),
        };
        state.check()?;
        Ok(state)
    }

    /// Where `state` stood: refused, the oscillator unchanged, for
    /// another configuration or a state no run could have saved.
    pub(crate) fn restore(&mut self, state: State) -> Result<(), RestoreError> {
        if let Some(((term, saved), (_, built))) = state
            .config
            .terms()
            .into_iter()
            .zip(self.config.terms())
            .find(|((_, saved), (_, built))| saved != built)
        {
            return Err(RestoreError::Config { term, saved, built });
        }
        state.check()?;
        let State {
            config: _,
            warmth,
            word,
            aged,
            noise,
            draws,
            white,
            walk,
            next_draw,
            steps,
            segments,
        } = state;
        *self = Self {
            config: self.config,
            warmth,
            word,
            aged,
            noise,
            draws,
            white,
            walk,
            next_draw,
            steps,
            segments,
        };
        Ok(())
    }
}

/// The oscillator at a board time: the truth record's (docs/emulator.md,
/// "Tracing").
#[cfg(feature = "mc683xx")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Truth {
    /// Its phase less the board's time, picoseconds, the nearest, a half
    /// rounded up: positive when it is ahead.
    pub(crate) phase: i128,
    /// Its fractional frequency offset from then, the one the phase
    /// integrates, in units of 10^`RATE_EXPONENT`: positive when it is
    /// fast.
    pub(crate) y: i128,
    /// The DAC's word it is following.
    pub(crate) word: u16,
}

/// A time on the board's clock in seconds.
fn seconds(at: Cycles) -> f64 {
    at.0 as f64 / CPU_HZ as f64
}

/// A time on the board's clock in its parts.
fn parts(at: Cycles) -> i128 {
    i128::from(at.0) * PARTS_PER_CYCLE
}

/// Its own time is the noise's draws (`next_event`) and the aging and
/// warm-up retuned as time moves (`advance`).  Its net-facing side is
/// `set_efc`, the EFC in, and `Clock`, the 10 MHz out.
#[cfg(feature = "mc683xx")]
impl mc683xx_modules::peripheral::Timed for Ocxo {
    fn next_event(&self) -> Option<mc683xx_cpu32::Cycle> {
        Self::next_event(self).map(|at| mc683xx_cpu32::Cycle::from_clocks(at.0))
    }

    fn advance(&mut self, now: mc683xx_cpu32::Cycle) {
        Self::advance(self, Cycles(now.clocks()));
    }
}

impl Ocxo {
    /// The edges in the span `from` to `to`: after `from`, at or before
    /// `to`; none if `to` is not after `from`.  Exact.
    #[cfg(test)]
    fn edges(&self, from: Cycles, to: Cycles) -> u64 {
        if to <= from {
            return 0;
        }
        self.phase(to)
            .tick
            .0
            .saturating_sub(self.phase(from).tick.0)
    }

    /// The `n`th edge after `from`, `n` at least 1, rounded up to the
    /// board's next cycle.  Exact.
    #[cfg(test)]
    fn edge_after(&self, from: Cycles, n: u64) -> Cycles {
        self.reaching(self.phase(from).edge(n))
    }

    /// The first board cycle at which the phase has reached `phase`,
    /// whole parts.
    fn reaching_parts(&self, phase: i128) -> Cycles {
        // the last segment starting below the phase, or the first
        let after = self
            .segments
            .partition_point(|segment| segment.phase < phase);
        let segment = &self.segments[after.saturating_sub(1)];
        let reached = segment.reaching(phase).max(segment.start);
        // board times are never negative, and far short of u64's cycles
        Cycles(ceiling(reached, PARTS_PER_CYCLE).max(0) as u64)
    }
}

impl Clock for Ocxo {
    fn phase(&self, at: Cycles) -> Phase {
        let parts = parts(at);
        let (phase, remainder) = self.segment_at(parts).phase_at(parts);
        let within = phase.rem_euclid(PARTS_PER_TICK) as f64 + remainder as f64 / RATE_SCALE as f64;
        Phase {
            // the phase from power-up is never negative, and a run's
            // ticks fit u64
            tick: Tick(phase.div_euclid(PARTS_PER_TICK).max(0) as u64),
            fraction: within / PARTS_PER_TICK as f64,
        }
    }

    fn reaching(&self, tick: Tick) -> Cycles {
        self.reaching_parts(i128::from(tick.0) * PARTS_PER_TICK)
    }
}

#[cfg(test)]
mod tests {
    #[cfg(feature = "mc683xx")]
    use super::super::analog::Warmth;
    use super::super::clock::Clock;
    use super::super::clock::Ideal;
    use super::super::clock::Tick;
    use super::super::time::CPU_HZ;
    use super::super::time::Cycles;
    use super::Config;
    use proptest::prop_assert_eq;
    use proptest::proptest;

    use super::Ocxo;
    use super::OcxoError;
    #[cfg(feature = "mc683xx")]
    use super::RestoreError;
    use super::Segment;
    #[cfg(feature = "mc683xx")]
    use super::State;

    fn seconds(seconds: u64) -> Cycles {
        Cycles(seconds * CPU_HZ)
    }

    fn with(config: Config) -> Ocxo {
        Ocxo::new(config, 1).expect("finite")
    }

    fn offset(offset: f64) -> Ocxo {
        with(Config {
            offset,
            ..Config::default()
        })
    }

    #[test]
    fn on_frequency_it_is_the_ideal_clock() {
        let ocxo = Ocxo::default();
        for at in [0, 1, CPU_HZ, 12_345, 9_876_543, 3600 * CPU_HZ + 7] {
            let phase = ocxo.phase(Cycles(at));
            let ideal = Ideal.phase(Cycles(at));
            assert_eq!(phase.tick, ideal.tick, "{at}");
            assert!((phase.fraction - ideal.fraction).abs() < 1e-9, "{at}");
            assert_eq!(
                ocxo.reaching(phase.tick),
                Ideal.reaching(ideal.tick),
                "{at}"
            );
        }
        for tick in [0, 1, 10_000_000, 4_000_003, 36_000_000_005] {
            assert_eq!(
                ocxo.reaching(Tick(tick)),
                Ideal.reaching(Tick(tick)),
                "{tick}"
            );
        }
        assert_eq!(ocxo.edges(Cycles(0), seconds(1)), 10_000_000);
        assert_eq!(ocxo.edge_after(Cycles(0), 10_000_000), seconds(1));
    }

    /// 1e-8 fast, the phase runs ahead by 1e-8 a second.
    #[test]
    fn the_phase_runs_at_the_frequency() {
        let ocxo = offset(1e-8);
        let phase = ocxo.phase(seconds(1000));
        assert!((phase.seconds() - 1000.00001).abs() < 1e-12, "{phase:?}");
        assert_eq!(ocxo.reaching(Tick(10_000_000_100)), seconds(1000));
    }

    /// 1e-8 fast, a thousand seconds hold 1e10 + 100 periods, to the
    /// period, however finely the history is cut.
    #[test]
    fn the_edges_are_the_integral_with_no_drift() {
        let mut ocxo = offset(1e-8);
        assert_eq!(ocxo.edges(Cycles(0), seconds(1000)), 10_000_000_100);
        // retuned a slice at a time to the same frequency, and to the
        // middle and back each slice: the same count
        for slice in 0..(10 * CPU_HZ / 4096) {
            let at = Cycles(slice * 4096 + 1);
            ocxo.set_efc(super::MIDDLE + 1, at);
            ocxo.set_efc(super::MIDDLE, at);
        }
        assert_eq!(ocxo.edges(Cycles(0), seconds(1000)), 10_000_000_100);
    }

    #[test]
    fn the_nth_edge_after_is_where_the_count_reaches_n() {
        let mut ocxo = offset(3.3e-7);
        ocxo.set_efc(0x1234, seconds(2));
        for (from, n) in [(0, 1), (CPU_HZ, 10_000_000), (CPU_HZ + 17, 4_000_003)] {
            let edge = ocxo.edge_after(Cycles(from), n);
            assert!(ocxo.edges(Cycles(from), edge) >= n);
            assert!(ocxo.edges(Cycles(from), Cycles(edge.0 - 1)) < n);
        }
    }

    /// 1e-8 fast at the middle; the EFC 1000 steps down, 16000 counts
    /// of 6.25e-13, takes it back to 10 MHz.
    #[test]
    fn the_efc_moves_the_frequency_by_the_firmwares_gain() {
        let mut ocxo = offset(1e-8);
        assert_eq!(ocxo.edges(seconds(0), seconds(30)), 300_000_003);
        ocxo.set_efc(super::MIDDLE - 1000, seconds(30));
        assert_eq!(ocxo.edges(seconds(30), seconds(60)), 300_000_000);
        assert!(ocxo.frequency(seconds(30)).abs() < 1e-20);
        ocxo.set_efc(super::MIDDLE + 1000, seconds(60));
        assert_eq!(ocxo.edges(seconds(60), seconds(90)), 300_000_006);
        // the history kept before the change stays as it was
        assert_eq!(ocxo.edges(seconds(59), seconds(60)), 10_000_000);
    }

    /// 1e-8 fast, the phase is 10 ns a second ahead of the board's time,
    /// and a step of the DAC moves y by 1e-11 from the strobe on, the
    /// history before it kept.
    #[cfg(feature = "mc683xx")]
    #[test]
    fn the_truth_is_the_integral_to_the_picosecond() {
        let mut ocxo = offset(1e-8);
        let before = ocxo.truth(seconds(1000));
        assert_eq!(before.phase, 10_000_000);
        assert_eq!(before.y, 10_000_000_000);
        assert_eq!(before.word, super::MIDDLE);
        ocxo.set_efc(super::MIDDLE + 1, seconds(1000));
        assert_eq!(ocxo.truth(seconds(999)).word, super::MIDDLE);
        let after = ocxo.truth(seconds(1000));
        assert_eq!(after.phase, before.phase);
        assert_eq!(after.y, 10_010_000_000);
        assert_eq!(after.word, super::MIDDLE + 1);
        assert_eq!(ocxo.truth(seconds(1001)).phase, 10_010_010);
        // half a picosecond is rounded up, either side of zero
        assert_eq!(offset(5e-13).truth(seconds(1)).phase, 1);
        assert_eq!(offset(-5e-13).truth(seconds(1)).phase, 0);
        assert_eq!(offset(-6e-13).truth(seconds(1)).phase, -1);
    }

    /// The word is kept though it leaves the frequency as it was, with
    /// no gain.
    #[cfg(feature = "mc683xx")]
    #[test]
    fn the_word_is_kept_without_a_gain() {
        let mut ocxo = with(Config {
            efc_gain: 0.0,
            ..Config::default()
        });
        ocxo.set_efc(0x1234, seconds(2));
        assert_eq!(ocxo.truth(seconds(1)).word, super::MIDDLE);
        assert_eq!(ocxo.truth(seconds(3)).word, 0x1234);
        assert_eq!(ocxo.truth(seconds(3)).y, 0);
    }

    #[test]
    fn aging_and_warm_up_move_the_frequency() {
        let mut aging = with(Config {
            aging: 1e-10,
            ..Config::default()
        });
        aging.advance(seconds(86_400));
        assert!((aging.frequency(seconds(86_400)) - 1e-10).abs() < 1e-15);
        let warm = with(Config {
            warm_up: 5e-8,
            ..Config::default()
        });
        assert!((warm.frequency(seconds(0)) - 5e-8).abs() < 1e-15);
        assert!(
            warm.frequency(seconds(600)) < 5e-9,
            "the 10811's ten minutes"
        );
    }

    /// A power cycle at 5.5 s: the aging goes on from where it had come
    /// to, and the noise's draws go on rather than repeat, the resumed
    /// oscillator's first draw, at its power-up, the one the first
    /// would have drawn at 6 s.
    #[cfg(feature = "mc683xx")]
    #[test]
    fn a_resumed_crystal_goes_on_aging_and_drawing() {
        let config = Config {
            aging: 1e-6,
            white_fm: 1e-11,
            random_walk_fm: 1e-12,
            ..Config::default()
        };
        let mut first = with(config);
        let cut = Cycles(11 * CPU_HZ / 2);
        first.advance(cut);
        let mut resumed = Ocxo::resumed(config, 1, first.crystal(cut)).expect("finite");
        let aging = |seconds: f64| 1e-6 * seconds / super::SECONDS_PER_DAY;
        for second in 0..5 {
            first.advance(seconds(6 + second));
            resumed.advance(seconds(second));
            let first_noise = first.frequency(seconds(6 + second)) - aging((6 + second) as f64);
            let resumed_noise = resumed.frequency(seconds(second)) - aging(5.5 + second as f64);
            assert!((first_noise - resumed_noise).abs() < 1e-24, "{second}");
        }
    }

    /// A step at 10 s moves the frequency from there, the phase going on
    /// through it, and a second sums with it; the crystal carries the
    /// sum to the next power-up.
    #[cfg(feature = "mc683xx")]
    #[test]
    fn a_step_moves_the_frequency_from_its_instant_and_sums() {
        let mut ocxo = Ocxo::default();
        ocxo.step(1e-8, seconds(10));
        assert_eq!(ocxo.edges(seconds(0), seconds(10)), 100_000_000);
        assert_eq!(ocxo.edges(seconds(10), seconds(20)), 100_000_001);
        assert!((ocxo.phase(seconds(110)).seconds() - 110.000_001).abs() < 1e-12);
        ocxo.step(-3e-8, seconds(110));
        assert!((ocxo.frequency(seconds(110)) + 2e-8).abs() < 1e-20);
        assert_eq!(ocxo.edges(seconds(110), seconds(160)), 499_999_990);
        let resumed =
            Ocxo::resumed(Config::default(), 1, ocxo.crystal(seconds(160))).expect("finite");
        assert!((resumed.frequency(Cycles(0)) + 2e-8).abs() < 1e-20);
    }

    /// The truth carries a step from its instant, `y` by exactly the
    /// step, the phase going on through it and the word kept.
    #[cfg(feature = "mc683xx")]
    #[test]
    fn the_truth_carries_a_step_from_its_instant() {
        let mut ocxo = offset(1e-8);
        ocxo.step(1e-9, seconds(100));
        let before = ocxo.truth(seconds(99));
        let at = ocxo.truth(seconds(100));
        assert_eq!(at.y - before.y, 1_000_000_000);
        assert_eq!(at.phase - before.phase, 10_000);
        assert_eq!(ocxo.truth(seconds(101)).phase - at.phase, 11_000);
        assert_eq!(at.word, before.word);
    }

    /// A 256-bit two's complement integer, four limbs, the lowest
    /// first: the long segments' tests' wide reckoning, independent of
    /// the model's split arithmetic.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Wide([u64; 4]);

    impl Wide {
        fn from(value: i128) -> Self {
            let fill = if value < 0 { u64::MAX } else { 0 };
            Self([value as u64, (value >> 64) as u64, fill, fill])
        }

        fn negative(self) -> bool {
            (self.0[3] as i64) < 0
        }

        fn plus(self, other: Self) -> Self {
            let mut sum = [0; 4];
            let mut carry = 0;
            for ((limb, mine), theirs) in sum.iter_mut().zip(self.0).zip(other.0) {
                let wide = u128::from(mine) + u128::from(theirs) + carry;
                *limb = wide as u64;
                carry = wide >> 64;
            }
            Self(sum)
        }

        fn negated(self) -> Self {
            Self(self.0.map(|limb| !limb)).plus(Self::from(1))
        }

        fn times(self, other: Self) -> Self {
            let mut product = [0u64; 4];
            for i in 0..4 {
                let mut carry = 0u128;
                for j in 0..4 - i {
                    let wide = u128::from(self.0[i]) * u128::from(other.0[j])
                        + u128::from(product[i + j])
                        + carry;
                    product[i + j] = wide as u64;
                    carry = wide >> 64;
                }
            }
            Self(product)
        }

        /// Over `divisor`, positive, rounded down, the quotient within
        /// i128.
        fn floor_over(self, divisor: i128) -> i128 {
            let divisor = divisor as u128;
            let magnitude = if self.negative() {
                self.negated()
            } else {
                self
            };
            let (mut quotient, mut rest) = (0u128, 0u128);
            for bit in (0..256).rev() {
                rest = rest << 1 | u128::from(magnitude.0[bit / 64] >> (bit % 64) & 1);
                quotient <<= 1;
                if rest >= divisor {
                    rest -= divisor;
                    quotient |= 1;
                }
            }
            let quotient = quotient as i128;
            match (self.negative(), rest) {
                (false, _) => quotient,
                (true, 0) => -quotient,
                (true, _) => -quotient - 1,
            }
        }
    }

    /// `Segment::phase_at`'s whole parts, reckoned wide.
    fn wide_phase_at(segment: &Segment, at: i128) -> i128 {
        let total = Wide::from(at - segment.start)
            .times(Wide::from(segment.rate))
            .plus(Wide::from(segment.remainder));
        segment.phase + total.floor_over(super::RATE_SCALE)
    }

    /// `Segment::reaching`, reckoned wide.
    fn wide_reaching(segment: &Segment, phase: i128) -> i128 {
        let wanted = Wide::from(phase - segment.phase)
            .times(Wide::from(super::RATE_SCALE))
            .plus(Wide::from(-segment.remainder));
        segment.start - wanted.negated().floor_over(segment.rate)
    }

    /// `picoseconds`, reckoned wide, as the truth rounded before.
    #[cfg(feature = "mc683xx")]
    fn wide_picoseconds(ahead: i128, remainder: i128) -> i128 {
        let twice = Wide::from(ahead)
            .times(Wide::from(2 * super::RATE_SCALE))
            .plus(Wide::from(2 * remainder + super::PICOSECOND));
        twice.floor_over(2 * super::PICOSECOND)
    }

    /// The board's last cycle, mc683xx's last picosecond's.
    const LONGEST: Cycles = Cycles((u64::MAX as u128 * CPU_HZ as u128 / 1_000_000_000_000) as u64);

    /// One segment held 12 days, 100 days and as long as the board's
    /// time runs, fast, slow and on frequency, from a change at an odd
    /// cycle: its phase, the cycle it reaches a tick at and its truth
    /// are the wide reckoning's.
    #[test]
    fn a_long_segment_is_exact() {
        const DAY: u64 = 86_400;
        for y in [1e-8, -3.3e-7, 0.0] {
            let mut ocxo = offset(y);
            ocxo.set_efc(super::MIDDLE + 77, Cycles(12_345));
            assert_eq!(ocxo.segments.len(), 2, "{y}");
            let segment = *ocxo.segments.back().expect("never empty");
            // a remainder carried in, but on frequency before the change
            assert!(y == 0.0 || segment.remainder != 0, "{y}");
            for at in [seconds(12 * DAY), seconds(100 * DAY), LONGEST] {
                let parts = super::parts(at);
                let (phase, remainder) = segment.phase_at(parts);
                assert_eq!(phase, wide_phase_at(&segment, parts), "{y} {at:?}");
                assert!((0..super::RATE_SCALE).contains(&remainder));
                for ahead in [0, 1, 10_000_000, 123_456_789_012] {
                    let target = phase + ahead;
                    assert_eq!(
                        segment.reaching(target),
                        wide_reaching(&segment, target),
                        "{y} {at:?} {ahead}"
                    );
                }
                #[cfg(feature = "mc683xx")]
                assert_eq!(
                    ocxo.truth(at).phase,
                    wide_picoseconds(phase - parts, remainder),
                    "{y} {at:?}"
                );
                let tick = ocxo.phase(at).tick;
                assert!(ocxo.reaching(tick) <= at, "{y} {at:?}");
            }
        }
    }

    proptest! {
        /// The split arithmetic gives the wide reckoning's integers, and
        /// the products it replaced theirs wherever those stay within
        /// i128.
        #[test]
        fn the_split_arithmetic_is_the_wide_reckoning(
            start in 0i128..1_000_000_000_000_000_000_000,
            phase in 0i128..2_000_000_000_000_000_000_000,
            remainder in 0..super::RATE_SCALE,
            rate in super::RATE_SCALE / 2..2 * super::RATE_SCALE,
            span in -1_000_000_000_000_000_000_000i128..4_000_000_000_000_000_000_000,
            ahead in -1_000_000_000_000_000_000_000i128..4_000_000_000_000_000_000_000,
        ) {
            let segment = Segment { start, phase, remainder, rate, word: super::MIDDLE };
            let at = start + span;
            let (whole, below) = segment.phase_at(at);
            prop_assert_eq!(whole, wide_phase_at(&segment, at));
            let product = span.checked_mul(rate).and_then(|total| total.checked_add(remainder));
            if let Some(total) = product {
                prop_assert_eq!(
                    (whole, below),
                    (phase + total.div_euclid(super::RATE_SCALE), total.rem_euclid(super::RATE_SCALE))
                );
            }
            let target = phase + ahead;
            let reached = segment.reaching(target);
            prop_assert_eq!(reached, wide_reaching(&segment, target));
            let wanted = ahead
                .checked_mul(super::RATE_SCALE)
                .and_then(|wanted| wanted.checked_sub(remainder));
            if let Some(wanted) = wanted {
                prop_assert_eq!(reached, start + super::ceiling(wanted, rate));
            }
            #[cfg(feature = "mc683xx")]
            {
                let picoseconds = super::picoseconds(ahead, remainder);
                prop_assert_eq!(picoseconds, wide_picoseconds(ahead, remainder));
                let before = ahead
                    .checked_mul(2 * super::RATE_SCALE)
                    .and_then(|twice| twice.checked_add(2 * remainder + super::PICOSECOND));
                if let Some(twice) = before {
                    prop_assert_eq!(picoseconds, twice.div_euclid(2 * super::PICOSECOND));
                }
            }
        }
    }

    /// A configuration that differs is refused, naming its term, and a
    /// state no run could have saved, naming what is wrong; either way
    /// the oscillator is left as it was.
    #[cfg(feature = "mc683xx")]
    #[test]
    fn a_restore_refuses_another_configuration_or_an_impossible_state() {
        let config = Config {
            white_fm: 1e-11,
            ..Config::default()
        };
        let mut ocxo = with(config);
        ocxo.set_efc(0x8100, seconds(2));
        ocxo.advance(seconds(3));
        ocxo.set_efc(0x8200, seconds(4));
        let state = ocxo.state().expect("saved");
        let mut other = with(Config {
            efc_gain: 4e-13,
            ..config
        });
        assert_eq!(
            other.restore(state.clone()),
            Err(RestoreError::Config {
                term: "efc_gain",
                saved: super::EFC_GAIN,
                built: 4e-13,
            })
        );
        /// What is wrong with a state, and the change that makes it so.
        type Impossible = (&'static str, fn(&mut State));
        let impossible: [Impossible; 12] = [
            ("warm-up", |state| {
                state.warmth = Warmth::Warming {
                    head_start: f64::NAN,
                }
            }),
            ("aging, noise or steps, past any oscillator's", |state| {
                state.walk = f64::INFINITY
            }),
            ("next draw, against its noise", |state| {
                state.next_draw = None
            }),
            ("empty history", |state| state.segments.clear()),
            ("DAC word, against its history's", |state| {
                state.word = 0x8000
            }),
            ("history segment", |state| state.segments[0].remainder = -1),
            ("history, not continuous", |state| {
                state.segments[1].phase += 1
            }),
            ("history, not continuous", |state| {
                state.segments[1].start += 1;
            }),
            ("history segment", |state| {
                state.segments[1].start = i128::MAX
            }),
            ("history segment", |state| {
                state.segments[1].rate = super::MOST_RATE
            }),
            ("next draw or draws, past any run's", |state| {
                state.next_draw = Some(Cycles(u64::MAX))
            }),
            ("next draw or draws, past any run's", |state| {
                state.draws = u64::MAX
            }),
        ];
        for (what, change) in impossible {
            let mut changed = state.clone();
            change(&mut changed);
            let mut target = with(config);
            target.advance(seconds(1));
            let before = target.state().expect("saved");
            assert_eq!(
                target.restore(changed),
                Err(RestoreError::Inconsistent(what)),
                "{what}"
            );
            assert_eq!(target.state(), Ok(before), "{what}: unchanged");
        }
        let mut target = with(config);
        target.restore(state.clone()).expect("its own");
        assert_eq!(target.state(), Ok(state));
    }

    #[test]
    fn the_noise_is_the_seeds_and_off_by_default() {
        assert_eq!(Ocxo::default().next_event(), None);
        let noisy = |seed| {
            let mut ocxo = Ocxo::new(
                Config {
                    white_fm: 1e-11,
                    random_walk_fm: 1e-12,
                    ..Config::default()
                },
                seed,
            )
            .expect("finite");
            (1..=10)
                .map(|second| {
                    ocxo.advance(seconds(second));
                    ocxo.frequency(seconds(second))
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(noisy(1), noisy(1));
        assert_ne!(noisy(1), noisy(2));
        assert!(noisy(1).iter().all(|y| y.abs() < 1e-10));
    }

    /// A NaN or an infinity in any term is refused, naming the term:
    /// the phase's rate would otherwise be the cast's 0 or saturate.
    #[test]
    fn a_term_not_a_finite_number_is_refused() {
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let refused = Ocxo::new(
                Config {
                    warm_up: value,
                    ..Config::default()
                },
                1,
            );
            assert_eq!(refused.map(|_| ()).map_err(OcxoError::term), Err("warm_up"));
        }
        let refused = Ocxo::new(
            Config {
                efc_gain: f64::NAN,
                ..Config::default()
            },
            1,
        );
        assert!(matches!(
            refused,
            Err(OcxoError::NotFinite { term: "efc_gain", value }) if value.is_nan()
        ));
    }
}
