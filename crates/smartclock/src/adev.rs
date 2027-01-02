//! Overlapping Allan deviation from the receiver's 1 PPS time interval.
//!
//! `:SYNChronization:TINTerval?` is a phase reading, so a run of them
//! is a phase series `x(t)`, which is what the Allan deviation is
//! defined over.
//!
//! What it is the phase *of* is worth being exact about.  The interval
//! measured is between the 1 PPS from the GPS receiver and a 1 PPS
//! derived from the OCXO -- "the time difference between the 1-pps
//! signal from the GPS engine to a similar signal derived from the
//! reference source", in the words of the design paper
//! (`smartclock-dec96a9`, Enhanced Learning).
//!
//! The GPS receiver's 1 PPS comes from its own crystal and is
//! quantized to it.  While locked, the OCXO is steered to follow that
//! 1 PPS.  So the curve is of the pair and of the loop between them,
//! and not of the OCXO alone.
//!
//! The estimator is the overlapping one, which uses every available
//! triple rather than every third sample and so has far more degrees of
//! freedom at the same run length:
//!
//! ```text
//!                    1
//! sigma_y(tau)^2 = ------------  sum ( x[i+2m] - 2 x[i+m] + x[i] )^2
//!                  2 N tau^2
//! ```
//!
//! with `tau = m * tau0` and `N` the number of differences that existed.
//!
//! Beside it, the modified Allan deviation (NIST SP 1065 section 5.2.5,
//! equation 14) takes the same second difference of phase *averaged*
//! over `m` consecutive readings, `A[j] = mean(x[j..j+m])`:
//!
//! ```text
//!                        1
//! Mod sigma_y(tau)^2 = ------------  sum ( A[j+2m] - 2 A[j+m] + A[j] )^2
//!                      2 N tau^2
//! ```
//!
//! and the time deviation is `tau * Mod sigma_y(tau) / sqrt(3)` (equation
//! 15): the phase wander over `tau`, in seconds, whose log-log slope
//! is the modified deviation's plus one -- falling only while phase
//! noise dominates, rising once frequency noise does.  The modified
//! form is the one that fits this record exactly.
//! The receiver's reading is already the mean of ten one-second
//! readings over a contiguous window (`docs/firmware/interval.md`, "The
//! ten-second average"), so the mean of `m` consecutive readings is the
//! mean of `10 m` consecutive one-second readings: the averaging the
//! receiver did is the innermost block of the averaging the estimator
//! does, and Mod sigma_y from the record equals Mod sigma_y of the
//! underlying one-second phase at every tau of one reading and above.
//! The plain Allan deviation has no such identity: the receiver's
//! averaging divides the white phase noise's variance by ten, and for
//! white PM the Allan variance is `3 sigma_x^2 / tau^2` at every tau,
//! so the plain deviation of the record sits a factor `sqrt(10)` below
//! that of the 1 PPS wherever that noise dominates -- on a bench
//! 58503A, everywhere out to 500 s (`docs/records/stability-bench-logs.md`).
//!
//! The maximum time interval error (SP 1065 section 5.2.9) is the third
//! figure: over every window of `m + 1` consecutive readings, the
//! largest peak-to-peak excursion of the phase, in seconds.  It is the
//! worst case, not an average, so one relock or sawtooth step sets it
//! for every tau that spans the step; that is what a timing mask is
//! written against, and why it is reported beside the deviations
//! rather than inferred from them.
//!
//! The plain form handles gaps by counting only the differences that
//! exist.  That leaves the estimate unbiased so long as what is missing
//! is unrelated to what was being measured -- readings lost to a daemon
//! restart are; readings lost *because* the receiver was misbehaving
//! would not be, and no estimator can rescue that.  The modified form
//! would lose `3 m` triples to one hole where the plain form loses
//! three, so at long taus a few holes would leave it only the part of
//! the run that happened to have none.  So a window may lack up to one
//! reading in ten, each taken on the line between the readings either
//! side of it, which leaves a frequency offset exactly what it was.

pub mod confidence;
pub mod startup;

use std::collections::BTreeMap;
use std::collections::VecDeque;

use jiff::Timestamp;
use serde::Deserialize;
use serde::Serialize;

use crate::adev::confidence::Bounds;
use crate::adev::startup::Condition;

/// One phase reading.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    /// When it was read.
    pub at: Timestamp,
    /// The 1 PPS to GPS interval, in seconds.
    pub interval: f64,
}

/// A row of the log as [`Curve::from_logged`] reads it: a run of polls
/// that answered alike, from `at` to `last`.
#[derive(Debug, Clone)]
pub struct Logged<S> {
    /// The run's first poll.
    pub at: Timestamp,
    /// The interval, in seconds; `None` where the receiver refused it.
    pub interval: Option<f64>,
    /// The receiver's state, which a run must not be joined across a
    /// change of.
    pub state: S,
    /// How many polls the run holds, one or more.
    pub polls: usize,
    /// The run's last poll.
    pub last: Timestamp,
    /// The longest gap between two of the run's polls, in seconds; 0
    /// for a run of one.  A poll missed inside a long run shows here
    /// and not in its count and span, which average it away.
    pub widest: f64,
}

impl<S> Logged<S> {
    /// One poll on its own.
    pub fn poll(at: Timestamp, interval: Option<f64>, state: S) -> Self {
        Self {
            at,
            interval,
            state,
            polls: 1,
            last: at,
            widest: 0.0,
        }
    }
}

/// One point of the deviation curve.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    /// Averaging time, in seconds.
    pub tau: f64,
    /// Overlapping Allan deviation at that tau, dimensionless.
    pub deviation: f64,
    /// How many second differences went into it.
    ///
    /// Each is `x[i+2m] - 2 x[i+m] + x[i]`, so each needs three phase
    /// readings present at the right spacing, which is what a gap
    /// takes away.  Reported rather than hidden because it is the whole
    /// confidence story: a point from nine differences and one from
    /// nine thousand are drawn the same size and mean very different
    /// things.
    pub differences: usize,
    /// The modified Allan deviation at the same tau, when enough
    /// averaged triples exist for it.  Fewer do than for the plain
    /// form, since each needs a span of `3 m` readings, so a curve
    /// can carry the plain deviation a rung or two past the modified.
    pub modified: Option<Modified>,
    /// The maximum time interval error at the same tau, when at least
    /// one window of `m + 1` readings lacks no more than one in ten.
    pub mtie: Option<Excursion>,
    /// The power law exponent of the noise dominating at this tau, from
    /// +2 (white PM) to -2 (random walk FM), by the lag 1
    /// autocorrelation method; `None` when too few readings remain at
    /// this tau to tell and no earlier tau's answer could stand in.
    pub noise: Option<i32>,
    /// The one-sigma interval on the deviation, when the noise type is
    /// known.  Asymmetric, as a chi-squared interval is: the upper side
    /// is the wider.
    pub bounds: Option<Bounds>,
}

/// The maximum time interval error at one averaging time.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Excursion {
    /// The largest peak-to-peak phase excursion within any window of
    /// `tau`, in seconds.
    pub peak: f64,
    /// How many windows were examined, each of `m + 1` readings and none
    /// lacking more than one in ten.  A worst case over ten windows and one over
    /// ten thousand mean different things, as with the deviations.
    pub windows: usize,
}

/// The modified Allan deviation at one averaging time, with the time
/// deviation that follows from it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Modified {
    /// Modified Allan deviation, dimensionless.
    pub deviation: f64,
    /// Time deviation, `tau * deviation / sqrt(3)`, in seconds.
    pub time: f64,
    /// How many second differences of averaged phase went into it,
    /// each needing three consecutive windows of `m` readings, none
    /// lacking more than one in ten.
    pub averages: usize,
    /// The one-sigma interval on the modified deviation.
    pub bounds: Option<Bounds>,
    /// The same interval on the time deviation, scaled as it is.
    pub time_bounds: Option<Bounds>,
}

/// The fewest second differences a point may be computed from.
///
/// Below this the estimate is dominated by its own uncertainty -- the
/// relative error of an overlapping estimate goes roughly as
/// `1/sqrt(differences)` -- and plotting it invites reading a slope off
/// noise.  A short run therefore ends early rather than trailing off
/// into points nobody should believe.
const MIN_DIFFERENCES: usize = 10;

/// How many readings a window of the modified deviation or the maximum
/// time interval error spans for each one it may lack: one in ten, so a
/// window of fewer than ten must be complete.
const WINDOW_PER_MISSING: usize = 10;

/// How much of a gap in the timestamps ends a segment.
///
/// Expressed as a multiple of the spacing the readings arrived at, not
/// of the grid: a grid coarsened for a long range would otherwise let
/// the same absence through that splits a short one.  One missing sample
/// is a hole to be skipped over, not a discontinuity: the estimator
/// simply finds no triple there.  A long absence is different, because
/// the daemon was not watching and the receiver may have done anything
/// in between.
const GAP_SEGMENTS_AFTER: f64 = 10.0;

/// A run of phase readings with nothing discontinuous inside it.
///
/// Segments exist because a second difference taken across a break is
/// not a measurement of anything.  Between them the phase may have
/// jumped -- the receiver stepping its own clock, a relock after
/// holdover, a different receiver entirely -- and the estimator would
/// read that jump as enormous instability at every tau it spans.
#[derive(Debug, Clone, Default)]
struct Segment {
    /// The readings, in time order.
    samples: Vec<Sample>,
}

/// Phase readings divided into segments, on a common grid.
#[derive(Debug, Clone)]
struct Run {
    /// Nominal spacing between readings, in seconds.
    tau0: f64,
    /// Each segment as a regular grid, `None` where a reading is
    /// missing.  Gridding is what makes gaps cost nothing: an index is
    /// a time, so a triple is checked for existence rather than
    /// assumed from position in a list.
    grids: Vec<Vec<Option<f64>>>,
}

impl Run {
    /// Grid a set of segments at `tau0` seconds.
    ///
    /// Readings are placed at `round((t - t0) / tau0)`, so jitter in
    /// the poll schedule does not accumulate into a drift between a
    /// reading's index and its time.  Two readings landing on one index
    /// keep the first: at that point they are the same measurement seen
    /// twice, which is what a repeated row in the log is.
    fn new(segments: &[Segment], tau0: f64) -> Self {
        let grids = segments
            .iter()
            .filter(|s| !s.samples.is_empty())
            .map(|segment| Self::grid(&segment.samples, tau0))
            .collect();
        Self { tau0, grids }
    }

    /// Place one segment's readings on a regular grid.
    ///
    /// When two readings fall on the same grid point the nearer one
    /// wins, and a grid point with no reading close enough to it stays
    /// empty.
    ///
    /// Both rules matter once the grid is coarser than the readings.
    /// Gridding a one-second run at ten seconds, keeping whichever
    /// reading arrived first would hold the one from t=5 at the grid
    /// point for t=10, and the estimator would treat a phase measured
    /// at t=5 as though it had been measured five seconds later.  And
    /// the last grid point of a run always has *some* nearest reading,
    /// up to half a grid step away; filling it from that one invents a
    /// measurement.  So the tolerance is half a reading interval, not
    /// half a grid step: a grid point is filled only when something was
    /// actually measured at about that time.
    fn grid(samples: &[Sample], tau0: f64) -> Vec<Option<f64>> {
        let start = samples[0].at;
        // In grid units, so it can be compared with the rounding error
        // directly.  Never more than half a grid step, which is all
        // that rounding can produce anyway.
        let tolerance = (0.5 * spacing(samples).unwrap_or(tau0) / tau0).min(0.5);
        let mut grid: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
        for sample in samples {
            let offset = (sample.at - start).total(jiff::Unit::Second).unwrap_or(0.0);
            let exact = offset / tau0;
            let index = exact.round();
            if index < 0.0 || (exact - index).abs() > tolerance {
                continue;
            }
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "checked non-negative, and bounded by the segment rule"
            )]
            let index = index as usize;
            let error = (exact - index as f64).abs();
            match grid.get(&index) {
                Some((best, _)) if *best <= error => {}
                _ => {
                    grid.insert(index, (error, sample.interval));
                }
            }
        }
        let last = grid.keys().next_back().copied().unwrap_or(0);
        (0..=last)
            .map(|i| grid.get(&i).map(|(_, value)| *value))
            .collect()
    }

    /// Divide readings into segments and grid them.
    ///
    /// `discontinuous` is given the indices of two adjacent readings
    /// and says whether the receiver did something between them that
    /// makes the phase either side incomparable.  Indices rather than
    /// the readings themselves so the answer depends on nothing but
    /// its arguments: a closure counting its own calls would be
    /// desynchronized by the long-absence rule below, which can split
    /// without consulting it.
    ///
    /// A long absence splits a segment on its own, since the daemon was
    /// not watching and cannot say what happened.  Long is judged
    /// against the readings' own spacing, whatever `tau0` is.
    fn from_samples(
        samples: &[Sample],
        tau0: f64,
        mut discontinuous: impl FnMut(usize, usize) -> bool,
    ) -> Self {
        let absence = spacing(samples).unwrap_or(tau0) * GAP_SEGMENTS_AFTER;
        let mut segments: Vec<Segment> = Vec::new();
        let mut current = Segment::default();
        for (i, sample) in samples.iter().enumerate() {
            if let Some(previous) = current.samples.last() {
                let apart = (sample.at - previous.at)
                    .total(jiff::Unit::Second)
                    .unwrap_or(0.0);
                // Both tested, and neither short-circuited: the caller
                // may be recording what it is asked about.
                let absent = apart > absence;
                let declared = discontinuous(i - 1, i);
                if absent || declared {
                    segments.push(std::mem::take(&mut current));
                }
            }
            current.samples.push(*sample);
        }
        segments.push(current);
        Self::new(&segments, tau0)
    }

    /// The deviation curve, one point per averaging time the data
    /// supports.
    ///
    /// Taus are spaced roughly logarithmically, because that is how the
    /// curve is read: a linear sweep spends every point at the noisy
    /// end and never reaches the interesting one.  The sweep stops at
    /// the first tau with too few differences behind it rather than running
    /// to some fraction of the run length, so the curve ends where the
    /// data does.
    fn curve(&self) -> Vec<Point> {
        let longest = self.grids.iter().map(Vec::len).max().unwrap_or(0);
        let mut points: Vec<Point> = Vec::new();
        for m in multipliers(longest, self.tau0) {
            // SP 1065 section 5.3.2: where a tau has too few readings
            // to identify its noise, the previous tau's answer is used.
            let carried = points.last().and_then(|p| p.noise);
            match self.at_with(m, carried) {
                Some(point) => points.push(point),
                None => break,
            }
        }
        points
    }

    /// [`Run::at_with`] with no noise type to fall back on.
    #[cfg(test)]
    fn at(&self, m: usize) -> Option<Point> {
        self.at_with(m, None)
    }

    /// The deviation at one averaging time, or `None` if too little of
    /// the run supports it, with a noise type to fall back on when this
    /// tau has too few readings to identify its own.
    ///
    /// Segments are pooled: each contributes the differences it has, and
    /// the sum and the count run across all of them.  Pooling is what
    /// makes a broken run usable at all -- averaging each segment's own
    /// deviation would weight a two-minute fragment like a two-day run.
    ///
    /// The degrees of freedom are pooled as the differences are: each
    /// segment's, from the readings it holds -- its holes not counted --
    /// summed.
    fn at_with(&self, m: usize, carried: Option<i32>) -> Option<Point> {
        if m == 0 {
            return None;
        }
        let (total, differences) = self.pooled(|grid| Self::plain(grid, m));
        let (averaged, averages) = self.pooled(|grid| Self::modified(grid, m));
        let (peak, windows) = self
            .grids
            .iter()
            .fold((0.0f64, 0), |(peak, windows), grid| {
                let (p, w) = Self::excursions(grid, m);
                (peak.max(p), windows + w)
            });
        if differences < MIN_DIFFERENCES {
            return None;
        }
        let tau = m as f64 * self.tau0;
        let deviation = |sum: f64, count: usize| (sum / (2.0 * count as f64 * tau * tau)).sqrt();
        let noise = self
            .grids
            .iter()
            .max_by_key(|grid| grid.len())
            .and_then(|grid| confidence::noise_type(grid, m))
            .or(carried);
        let edf = |modified: bool| {
            let alpha = noise?;
            let pooled: f64 = self
                .grids
                .iter()
                .map(|grid| grid.iter().flatten().count())
                .filter_map(|present| confidence::edf(alpha, m, present, modified))
                .sum();
            (pooled > 0.0).then_some(pooled)
        };
        let modified = (averages >= MIN_DIFFERENCES).then(|| {
            let deviation = deviation(averaged, averages);
            let time = tau * deviation / 3f64.sqrt();
            let bounds = edf(true).map(|edf| confidence::bounds(deviation, edf));
            Modified {
                deviation,
                time,
                averages,
                bounds,
                time_bounds: bounds.map(|b| Bounds {
                    lower: tau * b.lower / 3f64.sqrt(),
                    upper: tau * b.upper / 3f64.sqrt(),
                    edf: b.edf,
                }),
            }
        });
        let mtie = (windows > 0).then_some(Excursion { peak, windows });
        let plain = deviation(total, differences);
        Some(Point {
            tau,
            deviation: plain,
            differences,
            modified,
            mtie,
            noise,
            bounds: edf(false).map(|edf| confidence::bounds(plain, edf)),
        })
    }

    /// A sum of squares and a count, pooled over every segment.
    fn pooled(&self, f: impl Fn(&[Option<f64>]) -> (f64, usize)) -> (f64, usize) {
        self.grids.iter().fold((0.0, 0), |(sum, count), grid| {
            let (s, c) = f(grid);
            (sum + s, count + c)
        })
    }

    /// The plain form's second differences over one grid: the sum of
    /// their squares and how many existed.
    fn plain(grid: &[Option<f64>], m: usize) -> (f64, usize) {
        if grid.len() <= 2 * m {
            return (0.0, 0);
        }
        (0..grid.len() - 2 * m).fold((0.0, 0), |(sum, count), i| {
            match (grid[i], grid[i + m], grid[i + 2 * m]) {
                (Some(a), Some(b), Some(c)) => {
                    let difference = c - 2.0 * b + a;
                    (sum + difference * difference, count + 1)
                }
                _ => (sum, count),
            }
        })
    }

    /// The modified form's second differences of window means over one
    /// grid: the sum of their squares and how many existed.
    ///
    /// Window means come from running sums over the grid with its holes
    /// bridged, with a running count of the holes so a window lacking
    /// more than one reading in [`WINDOW_PER_MISSING`] is skipped.
    fn modified(grid: &[Option<f64>], m: usize) -> (f64, usize) {
        if grid.len() < 3 * m {
            return (0.0, 0);
        }
        let mut sums = Vec::with_capacity(grid.len() + 1);
        sums.push(0.0);
        for phase in Self::bridged(grid) {
            sums.push(sums.last().unwrap_or(&0.0) + phase);
        }
        let measured = Self::measured(grid, m);
        let mean = |j: usize| measured(j).then(|| (sums[j + m] - sums[j]) / m as f64);
        (0..=grid.len() - 3 * m).fold((0.0, 0), |(sum, count), j| {
            match (mean(j), mean(j + m), mean(j + 2 * m)) {
                (Some(a), Some(b), Some(c)) => {
                    let difference = c - 2.0 * b + a;
                    (sum + difference * difference, count + 1)
                }
                _ => (sum, count),
            }
        })
    }

    /// Whether the window of `length` places from a given one lacks no
    /// more than one reading in [`WINDOW_PER_MISSING`].
    fn measured(grid: &[Option<f64>], length: usize) -> impl Fn(usize) -> bool {
        let mut missing = Vec::with_capacity(grid.len() + 1);
        missing.push(0usize);
        for slot in grid {
            missing.push(missing.last().unwrap_or(&0) + usize::from(slot.is_none()));
        }
        move |start| missing[start + length] - missing[start] <= length / WINDOW_PER_MISSING
    }

    /// A grid's phases with each hole on the line between the readings
    /// either side of it.  A grid starts and ends on a reading.
    fn bridged(grid: &[Option<f64>]) -> Vec<f64> {
        let mut phases: Vec<f64> = Vec::with_capacity(grid.len());
        for (i, slot) in grid.iter().enumerate() {
            let Some(x) = *slot else { continue };
            let first = phases.len();
            if let Some(&before) = phases.last() {
                let slope = (x - before) / (i + 1 - first) as f64;
                phases.extend((1..=i - first).map(|k| before + slope * k as f64));
            }
            phases.push(x);
        }
        phases
    }

    /// The largest excursion over one grid's windows of `m + 1`
    /// readings, and how many windows there were.
    ///
    /// A sliding maximum and minimum over monotone deques, so the pass
    /// is linear in the grid whatever `m` is.  A window lacking more
    /// than one reading in [`WINDOW_PER_MISSING`] is skipped; in the
    /// others a hole offers no extreme, since a phase put there would
    /// lie between its neighbors.
    fn excursions(grid: &[Option<f64>], m: usize) -> (f64, usize) {
        let mut peak = 0.0f64;
        let mut windows = 0usize;
        // Indices into `grid`, values decreasing (for the maximum) or
        // increasing (for the minimum) from front to back.
        let mut highs: VecDeque<usize> = VecDeque::new();
        let mut lows: VecDeque<usize> = VecDeque::new();
        let measured = Self::measured(grid, m + 1);
        for (i, slot) in grid.iter().enumerate() {
            if let Some(x) = *slot {
                while highs
                    .back()
                    .is_some_and(|&j| grid[j].is_some_and(|y| y <= x))
                {
                    highs.pop_back();
                }
                highs.push_back(i);
                while lows
                    .back()
                    .is_some_and(|&j| grid[j].is_some_and(|y| y >= x))
                {
                    lows.pop_back();
                }
                lows.push_back(i);
            }
            let Some(start) = i.checked_sub(m) else {
                continue;
            };
            while highs.front().is_some_and(|&j| j < start) {
                highs.pop_front();
            }
            while lows.front().is_some_and(|&j| j < start) {
                lows.pop_front();
            }
            if measured(start)
                && let (Some(&hi), Some(&lo)) = (highs.front(), lows.front())
                && let (Some(high), Some(low)) = (grid[hi], grid[lo])
            {
                peak = peak.max(high - low);
                windows += 1;
            }
        }
        (peak, windows)
    }

    /// How many readings are on the grid, and how many places are
    /// holes.
    ///
    /// A curve says nothing about how complete the run behind it was,
    /// and a run that is mostly holes can still produce a confident
    /// looking line.
    fn coverage(&self) -> (usize, usize) {
        let present = self
            .grids
            .iter()
            .flatten()
            .filter(|slot| slot.is_some())
            .count();
        let places = self.grids.iter().map(Vec::len).sum::<usize>();
        (present, places.saturating_sub(present))
    }

    /// How many segments the run broke into.
    fn segments(&self) -> usize {
        self.grids.len()
    }
}

/// How many phase readings one curve is computed from at full rate.
///
/// A day at one reading a second is 86400, so this covers better than
/// two days before a caller has to grid more coarsely.  It bounds both
/// the memory a grid takes and the work a sweep does, neither of which
/// a caller asking for the whole log should be able to set.
pub const MAX_SAMPLES: usize = 250_000;

/// A deviation curve and what it was computed from.
///
/// The counts travel with the curve because a curve alone cannot be
/// judged: one drawn from a run that is mostly holes, or that broke
/// into forty segments, looks exactly like one drawn from a clean day.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Curve {
    /// Nominal spacing between readings, in seconds.
    pub tau0: f64,
    /// How many unbroken runs the range divided into.
    pub segments: usize,
    /// Readings used.
    pub present: usize,
    /// Places on the grid where a reading was expected and missing.
    pub holes: usize,
    /// How many starts of locked operation the range held the start-up
    /// of; see [`startup`].  Absent from a curve measured before it was
    /// counted.
    #[serde(default)]
    pub startups: usize,
    /// How much of the range was left out as the loop's start-up, in
    /// seconds.
    #[serde(default)]
    pub startup: f64,
    /// The curve itself.
    pub points: Vec<Point>,
}

impl Curve {
    /// Measure readings as logged: one per poll, each with the state the
    /// receiver was in beside it.
    ///
    /// Held repeats are dropped (see [`updates`]), and a run is broken
    /// between two kept readings if the state changed anywhere between
    /// them -- among the dropped rows as well as the kept ones.  Checking
    /// only the kept pair missed a holdover the interval sat still
    /// through: every row of it was a repeat, all were dropped, the
    /// readings either side were both locked, and the phase step at the
    /// relock was measured as instability.
    ///
    /// A range too long to grid at full rate is gridded more coarsely;
    /// see [`MAX_SAMPLES`].
    fn from_readings<S: PartialEq>(samples: &[Sample], states: &[S], fresh: &[bool]) -> Self {
        let keep = updates(samples, fresh);
        let kept: Vec<Sample> = keep.iter().map(|&i| samples[i]).collect();
        // broken[k]: the state changed somewhere after kept reading k-1
        // and up to kept reading k.
        let broken: Vec<bool> = keep
            .iter()
            .enumerate()
            .map(|(k, &i)| {
                k > 0 && (keep[k - 1] + 1..=i).any(|j| states.get(j) != states.get(j - 1))
            })
            .collect();
        Self::measure(&kept, stride(kept.len()), |_, b| broken[b])
    }

    /// As `Curve::from_readings`, for rows as the log holds them,
    /// with the interval possibly missing, each standing for a run of
    /// polls that answered alike.
    ///
    /// A row without an interval is still evidence of the receiver's
    /// state: a holdover during which the interval was refused lies
    /// entirely in such rows, and leaving them out joined the locked
    /// readings either side across it.  Each stands in as a repeat of
    /// the reading before, which `updates` drops as a reading while
    /// its state still counts.  One before any reading has nothing to
    /// repeat and is left out.
    ///
    /// A value held for two or three of the receiver's updates is that
    /// many readings: two updates that land on the same value answer
    /// alike, and a 58503A's interval is coarse enough that a week
    /// held 227 such pairs and 3 triples.  Read as one reading, each
    /// left a hole, and the modified deviation, which needs `3 m`
    /// readings in a row, ended where the holes came closer together
    /// than that.  See `repeated_updates`.
    pub fn from_logged<S: PartialEq>(rows: impl IntoIterator<Item = Logged<S>>) -> Self {
        let mut samples: Vec<Sample> = Vec::new();
        let mut kept: Vec<Logged<S>> = Vec::new();
        for row in rows {
            let Some(interval) = row.interval.or_else(|| samples.last().map(|s| s.interval)) else {
                continue;
            };
            samples.push(Sample {
                at: row.at,
                interval,
            });
            kept.push(row);
        }
        let mut readings: Vec<(Sample, &S, bool)> = samples
            .iter()
            .zip(&kept)
            .map(|(sample, row)| (*sample, &row.state, false))
            .collect();
        readings.extend(repeated_updates(&samples, &kept));
        readings.sort_by_key(|(sample, _, _)| sample.at);
        let samples: Vec<Sample> = readings.iter().map(|(sample, _, _)| *sample).collect();
        let states: Vec<&S> = readings.iter().map(|(_, state, _)| *state).collect();
        let fresh: Vec<bool> = readings.iter().map(|(_, _, fresh)| *fresh).collect();
        Self::from_readings(&samples, &states, &fresh)
    }

    /// As [`Curve::from_logged`], leaving out the loop's start-up and
    /// every row before `from`.
    ///
    /// The rows before `from` are there to be looked back over: a start
    /// up to [`startup::STARTUP`] before the range leaves out the
    /// range's beginning, and is found only from the rows around it.
    /// Each start-up's rows are dropped and the run cut either side, so
    /// no second difference spans one.
    pub fn after_startups<S: PartialEq>(
        rows: impl IntoIterator<Item = (Logged<S>, Condition)>,
        from: Timestamp,
        holdover_limit: jiff::SignedDuration,
    ) -> Self {
        let rows: Vec<(Logged<S>, Condition)> = rows.into_iter().collect();
        let starts = startup::starts(
            rows.iter()
                .map(|(row, condition)| (row.at, row.last, *condition)),
            holdover_limit,
        );
        let spans = startup::spans(&starts);
        let end = rows.iter().map(|(row, _)| row.last).max();
        // How much of the spans falls in the range, folded from zero
        // because an empty sum of floats is negative zero.
        let excluded = spans.iter().fold(0.0, |total, &(start, until)| {
            let (start, until) = (start.max(from), end.map_or(until, |end| until.min(end)));
            total + until.duration_since(start).as_secs_f64().max(0.0)
        });
        let kept = rows.into_iter().filter_map(|(row, _)| {
            if row.at < from
                || spans
                    .iter()
                    .any(|&(start, until)| (start..until).contains(&row.at))
            {
                return None;
            }
            // How many spans ended before this row, so that rows either
            // side of one differ in state and the run is cut there.
            let after = spans.iter().filter(|&&(_, until)| until <= row.at).count();
            Some(Logged {
                at: row.at,
                interval: row.interval,
                state: (row.state, after),
                polls: row.polls,
                last: row.last,
                widest: row.widest,
            })
        });
        Self {
            startups: starts
                .iter()
                .filter(|&&start| {
                    start + startup::STARTUP > from && end.is_some_and(|end| start < end)
                })
                .count(),
            startup: excluded,
            ..Self::from_logged(kept)
        }
    }

    /// Measure a set of readings, splitting them where `discontinuous`
    /// says the phase either side is incomparable.
    ///
    /// `stride` grids more coarsely than the readings arrive, which is
    /// a subsample rather than an average: averaging readings before
    /// the estimator sees them is the operation it exists to perform.
    /// It costs the short taus, which is the right trade for a long
    /// range and the wrong one for a short range, so the caller picks.
    pub fn measure(
        samples: &[Sample],
        stride: usize,
        discontinuous: impl FnMut(usize, usize) -> bool,
    ) -> Self {
        let tau0 = spacing(samples).unwrap_or(1.0) * stride.max(1) as f64;
        let run = Run::from_samples(samples, tau0, discontinuous);
        let (present, holes) = run.coverage();
        Self {
            tau0,
            segments: run.segments(),
            present,
            holes,
            startups: 0,
            startup: 0.0,
            points: run.curve(),
        }
    }
}

/// How coarsely to grid `readings`: the least stride that leaves no
/// more than [`MAX_SAMPLES`] of them.
fn stride(readings: usize) -> usize {
    readings.div_ceil(MAX_SAMPLES).max(1)
}

/// One sample per reading the receiver actually made.
///
/// `:SYNChronization:TINTerval?` is answered from a value the receiver
/// updates on its own schedule, not when it is asked: measured on a
/// 58503A, 397 of 400 distinct values were held for exactly ten
/// one-second polls.  Polling faster than that returns the same number
/// again, and a repeat is not a measurement.
///
/// Left in, the repeats destroy the short end of the curve rather than
/// merely padding it: the second difference of a held value is zero,
/// so every triple inside one update reads as perfect stability and
/// `sigma_y` at the shortest taus is dragged toward nothing.
///
/// Two consecutive updates that land on the same value look like one
/// held value; [`repeated_updates`] finds them and marks them `fresh`,
/// which keeps them whatever their value.
/// Returns the indices to keep, so a caller holding anything alongside
/// the readings -- the mode and holdover flag that decide where a run
/// is cut -- can drop the same ones and stay in step.
fn updates(samples: &[Sample], fresh: &[bool]) -> Vec<usize> {
    let mut keep: Vec<usize> = Vec::with_capacity(samples.len());
    let mut held: Option<f64> = None;
    for (i, sample) in samples.iter().enumerate() {
        if held != Some(sample.interval) || fresh.get(i).copied().unwrap_or(false) {
            held = Some(sample.interval);
            keep.push(i);
        }
    }
    keep
}

/// The most updates in a row one held value is taken to stand for.
///
/// A value held longer than this is not taken for updates that landed
/// alike: the receiver had stopped updating, and counting it as many
/// readings would put second differences of zero into the curve.  At a
/// 58503A's resolution, three alike in a row came three times in a
/// week and four would come about once a year.
const MAX_REPEATED_UPDATES: usize = 3;

/// How far a held value's length may be from a whole number of update
/// periods, in periods, and be taken for that many updates.
const UPDATE_TOLERANCE: f64 = 0.25;

/// How far apart two polls may be, in poll periods, and still be
/// consecutive: further, and one was missed, and the receiver may have
/// updated unseen.
const POLL_TOLERANCE: f64 = 1.5;

/// The fewest polls an update period must span for a held value to be
/// taken for several updates.  A receiver polled about as often as it
/// updates shows its updates as changes of value already, and a held
/// value there is more likely a slow or missed poll than updates alike.
const MIN_POLLS_PER_UPDATE: f64 = 3.0;

/// The readings a held value stands for beyond its first: for each
/// value held for `n` of the receiver's update periods, `n` from two to
/// [`MAX_REPEATED_UPDATES`], `n - 1` more, one update period apart,
/// with the value's state.
///
/// Only a value that was measured throughout, in one state, and polled
/// without a miss, as often as its length says it should have been: a
/// stand-in for a refused interval holds the last value without the
/// receiver having measured it again, a change of state is a boundary
/// the run breaks at anyway, and across a missed poll the receiver may
/// have updated to another value unseen.  The newest value, which has
/// no next one to end it, is taken to end a poll after its last.
///
/// What the log cannot show is a receiver that went on answering a
/// value it had stopped updating: two or three updates of that look
/// exactly like updates that landed alike.  [`MAX_REPEATED_UPDATES`]
/// bounds what such a stall can add.
///
/// The update period is the median length of a held value and the poll
/// period the median spacing of the polls, both from the rows
/// themselves.
fn repeated_updates<'a, S: PartialEq>(
    samples: &[Sample],
    rows: &'a [Logged<S>],
) -> Vec<(Sample, &'a S, bool)> {
    let seconds =
        |from: Timestamp, to: Timestamp| (to - from).total(jiff::Unit::Second).unwrap_or(f64::NAN);
    let median = |mut values: Vec<f64>| {
        values.retain(|v| v.is_finite() && *v > 0.0);
        values.sort_by(f64::total_cmp);
        values.get(values.len() / 2).copied()
    };
    // Within a row where it holds several polls, or else between rows.
    let within: Vec<f64> = rows
        .iter()
        .filter(|row| row.polls > 1)
        .map(|row| seconds(row.at, row.last) / (row.polls - 1) as f64)
        .collect();
    let between = rows
        .windows(2)
        .map(|w| seconds(w[0].last, w[1].at))
        .collect();
    let Some(poll) = median(within).or_else(|| median(between)) else {
        return Vec::new();
    };
    let keep = updates(samples, &[]);
    let Some(update) = median(
        keep.windows(2)
            .map(|w| seconds(samples[w[0]].at, samples[w[1]].at))
            .collect(),
    ) else {
        return Vec::new();
    };
    if update < MIN_POLLS_PER_UPDATE * poll {
        return Vec::new();
    }
    let consecutive = |gap: f64| gap <= POLL_TOLERANCE * poll;
    let mut more = Vec::new();
    for (k, &first) in keep.iter().enumerate() {
        let next = keep.get(k + 1).copied();
        let held = &rows[first..next.unwrap_or(rows.len())];
        let Some(end) = (match next {
            Some(next) => {
                consecutive(seconds(rows[next - 1].last, rows[next].at)).then(|| samples[next].at)
            }
            None => held
                .last()
                .map(|row| row.last + jiff::SignedDuration::from_secs_f64(poll)),
        }) else {
            continue;
        };
        let length = seconds(samples[first].at, end);
        let polls: usize = held.iter().map(|row| row.polls).sum();
        let polled = held.iter().all(|row| consecutive(row.widest))
            && held
                .windows(2)
                .all(|pair| consecutive(seconds(pair[0].last, pair[1].at)))
            && (polls as f64 - length / poll).abs() <= POLL_TOLERANCE;
        let alike = held
            .iter()
            .all(|row| row.interval.is_some() && row.state == rows[first].state);
        let periods = length / update;
        let count = periods.round();
        if !(polled && alike && (periods - count).abs() <= UPDATE_TOLERANCE) {
            continue;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "rounded, and checked against a small bound before use"
        )]
        let count = count.max(0.0) as usize;
        if !(2..=MAX_REPEATED_UPDATES).contains(&count) {
            continue;
        }
        for step in 1..count {
            let at = samples[first].at + jiff::SignedDuration::from_secs_f64(update * step as f64);
            let reading = Sample {
                at,
                interval: samples[first].interval,
            };
            more.push((reading, &rows[first].state, true));
        }
    }
    more
}

/// The interval between readings, in seconds, taken from the readings
/// themselves rather than from the configured cadence.
///
/// Two passes.  The median of the gaps is robust -- neither a long
/// absence nor a run of late polls moves it -- but it is only ever one
/// observed gap, so it carries that gap's jitter: a nominal one second
/// measured over a few hundred real polls came out as 0.999992636.
///
/// That error cannot be left in.  The grid places a reading at
/// `round((t - t0) / tau0)`, so a relative error in `tau0` accumulates
/// against the run: seven parts per million reaches half a grid step
/// after about seventy thousand readings, and from there readings miss
/// their slots and are dropped -- worse, periodically, as the drift
/// wraps.  A day at one reading a second is within sight of that.
///
/// So the median only assigns each reading a whole-number position,
/// and the spacing is then the least-squares slope of time against
/// position, fitted within each run between absences.  Dividing the total span by the total number of steps
/// would also average out the jitter in between, but its error is set
/// by the jitter on the two end readings alone and stays around
/// `jitter / n`; a slope over every reading falls off as
/// `n^-3/2`, which is the difference between four tenths of a grid
/// step of drift across a day and four thousandths.
fn spacing(samples: &[Sample]) -> Option<f64> {
    let offsets: Vec<f64> = samples
        .iter()
        .filter_map(|s| (s.at - samples.first()?.at).total(jiff::Unit::Second).ok())
        .collect();
    let mut gaps: Vec<f64> = offsets.windows(2).map(|w| w[1] - w[0]).collect();
    gaps.retain(|gap| *gap > 0.0);
    if gaps.is_empty() {
        return None;
    }
    gaps.sort_by(f64::total_cmp);
    let median = gaps[gaps.len() / 2];

    // Whole-number positions within each run, stepped by the rounded
    // gap, and a slope fitted to every run about its own means.  One
    // line through the whole record would need a whole number of steps
    // to span every absence, and a daemon restarted polls on a new
    // phase, so that number does not exist: the fraction left over
    // bends the line.  The same absence that splits the estimator's
    // runs splits these.
    let mut runs: Vec<Vec<(f64, f64)>> = vec![vec![(0.0, offsets[0])]];
    let mut position = 0.0;
    for w in offsets.windows(2) {
        let gap = w[1] - w[0];
        if gap > median * GAP_SEGMENTS_AFTER {
            position = 0.0;
            runs.push(Vec::new());
        } else {
            position += (gap / median).round().max(0.0);
        }
        if let Some(run) = runs.last_mut() {
            run.push((position, w[1]));
        }
    }
    let (covariance, variance) = runs.iter().fold((0.0, 0.0), |totals, run| {
        let count = run.len() as f64;
        let mean_position = run.iter().map(|&(p, _)| p).sum::<f64>() / count;
        let mean_offset = run.iter().map(|&(_, t)| t).sum::<f64>() / count;
        run.iter().fold(totals, |(covariance, variance), &(p, t)| {
            let dp = p - mean_position;
            (covariance + dp * (t - mean_offset), variance + dp * dp)
        })
    });
    if variance <= 0.0 {
        return Some(median);
    }
    Some(covariance / variance)
}

/// Averaging times to offer, in seconds: 1, 2 and 5 in every decade,
/// the sequence a log axis is labeled with, so the points sit on the
/// graduations.
fn ladder() -> impl Iterator<Item = f64> {
    (0..8).flat_map(|decade| {
        [1.0, 2.0, 5.0]
            .into_iter()
            .map(move |step| step * 10f64.powi(decade))
    })
}

/// The ladder as multiples of the sample spacing, for a run of
/// `longest` grid places.
///
/// A rung the spacing cannot express -- anything under half a sample
/// -- is dropped, and two rungs that round to the same multiple are
/// kept once.  The reported tau is still the multiple times the
/// spacing, never the rung: the rung chooses the measurement, it does
/// not describe it.
fn multipliers(longest: usize, tau0: f64) -> Vec<usize> {
    // Past a third of the run an overlapping estimate has too few
    // independent differences to mean much whatever the count says, so
    // the sweep never proposes one.
    let ceiling = longest / 3;
    let mut out: Vec<usize> = Vec::new();
    for tau in ladder() {
        if tau0 <= 0.0 {
            break;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the ladder is small and positive, and m is checked below"
        )]
        let m = (tau / tau0).round() as usize;
        if m == 0 {
            continue;
        }
        if m > ceiling {
            break;
        }
        if out.last() != Some(&m) {
            out.push(m);
        }
    }
    out
}

#[cfg(test)]
mod tests;
