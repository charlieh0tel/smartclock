//! The oscillator-current coefficient c as a log shows it after the
//! fact, the way `docs/efc.md` ("The regression") found it by hand.
//!
//! The loop adds c·s to the EFC at every update, s the health
//! monitor's average of the oscillator current ([`average_current`](crate::discipline::average_current)),
//! and the DAC word a daemon logs is the whole update
//! (`docs/firmware/loop.md`, "s, the oscillator current").  So s is
//! rebuilt from the logged fresh readings, once a monitor pass, and the
//! EFC's change regressed on its change over pairs of passes a lag
//! apart, locked readings only.  A least-squares line with an
//! intercept is fitted at each lag: every pair at one lag spans the
//! same time, so a linear aging trend adds the same to each and the
//! intercept takes it out, which is a linear trend fitted alongside.
//! The pairs at a lag do not overlap, so their errors are about
//! independent and the slope's standard error means what it says.
//!
//! The average restarts after a gap or a reading not locked, from the
//! first reading after it, and the passes while it settles from there
//! are left out.

use serde::Serialize;

use crate::discipline::average_current;

/// The health monitor's pass, seconds: s takes one fresh reading a
/// pass (`docs/efc.md`, "The regression": the cadence the two RAM
/// reads imply).
const MONITOR_SECONDS: u32 = 10;

/// The lags the slope is measured at, seconds, each a whole number of
/// monitor passes: from one pass, where the term is lost in the EFC's
/// noise, to hours, past where the slope settles.
pub const LAGS: [u32; 11] = [10, 30, 60, 120, 300, 600, 900, 1800, 3600, 7200, 14_400];

/// Readings further apart than this many monitor passes break a run.
const GAP_PASSES: f64 = 3.0;

/// Passes at the start of a run left out while s settles from its
/// first reading: three time constants of the average, whose weight
/// is a tenth.
const SETTLE_PASSES: usize = 30;

/// Fewest pairs a slope is given for: two for the line and one for
/// its spread.
const MIN_PAIRS: usize = 3;

/// One reading of the oscillator current and the EFC, as logged.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    /// When it was read, unix seconds.
    pub at: f64,
    /// Whether the receiver was locked to GPS.
    pub locked: bool,
    /// The fresh oscillator current, `oven_current`.
    pub current: Option<f64>,
    /// The EFC, counts.
    pub efc: Option<f64>,
}

impl Reading {
    /// Its oscillator current and EFC, if it can stand in a run.
    fn usable(&self) -> Option<Point> {
        if !self.locked {
            return None;
        }
        Some(Point {
            at: self.at,
            current: self.current?,
            efc: self.efc?,
        })
    }
}

/// A reading that can stand in a run.
#[derive(Debug, Clone, Copy)]
struct Point {
    /// When it was read, unix seconds.
    at: f64,
    /// The fresh oscillator current.
    current: f64,
    /// The EFC, counts.
    efc: f64,
}

/// The slope of the EFC's change on the change of s at one lag.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Slope {
    /// The lag, seconds.
    pub lag_s: u32,
    /// How many pairs it is fitted to.
    pub pairs: usize,
    /// dEFC/ds, EFC counts per unit of oscillator current; `None` with
    /// fewer than `MIN_PAIRS` pairs or with s never moving.
    pub slope: Option<f64>,
    /// Its standard error, in the same unit.
    pub error: Option<f64>,
}

/// What a range of the log says about c.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Estimate {
    /// Readings in the range.
    pub readings: usize,
    /// Of those, the ones taken while locked.
    pub locked: usize,
    /// Of those, the ones with an oscillator current.
    pub with_current: usize,
    /// c as the receiver holds it, its latest in the range.
    pub stored: Option<f64>,
    /// The slope at each of [`LAGS`].
    pub slopes: Vec<Slope>,
}

impl Estimate {
    /// From `readings`, oldest first, and the receiver's own c.
    pub fn new(readings: &[Reading], stored: Option<f64>) -> Self {
        Self {
            readings: readings.len(),
            locked: readings.iter().filter(|r| r.locked).count(),
            with_current: readings
                .iter()
                .filter(|r| r.locked && r.current.is_some())
                .count(),
            stored,
            slopes: slopes(readings),
        }
    }
}

/// s and the EFC at each monitor pass of a run, from its first.
struct Passes {
    /// s after each pass's reading.
    average: Vec<f64>,
    /// The EFC of each pass's reading, counts.
    efc: Vec<f64>,
}

/// The runs of `readings`: each the longest stretch of usable
/// readings without a gap.
fn runs(readings: &[Reading]) -> Vec<Vec<Point>> {
    let gap = GAP_PASSES * f64::from(MONITOR_SECONDS);
    readings
        .chunk_by(|a, b| a.usable().is_some() && b.usable().is_some() && b.at - a.at <= gap)
        .map(|run| run.iter().filter_map(Reading::usable).collect::<Vec<_>>())
        .filter(|run| !run.is_empty())
        .collect()
}

/// A run on the monitor's passes, from its first reading: at each,
/// the latest reading at or before it, or within half a pass after,
/// since a daemon's ten seconds are not exactly the monitor's.
fn passes(run: &[Point]) -> Passes {
    let pass = f64::from(MONITOR_SECONDS);
    let (Some(first), Some(last)) = (run.first(), run.last()) else {
        return Passes {
            average: Vec::new(),
            efc: Vec::new(),
        };
    };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a run is a non-negative span of whole passes"
    )]
    let count = ((last.at - first.at) / pass + 0.5).floor() as usize + 1;
    let mut next = 0;
    let mut average: Option<f64> = None;
    let mut out = Passes {
        average: Vec::with_capacity(count),
        efc: Vec::with_capacity(count),
    };
    for index in 0..count {
        #[expect(clippy::cast_precision_loss, reason = "passes are few")]
        let due = first.at + (index as f64 + 0.5) * pass;
        while next + 1 < run.len() && run[next + 1].at <= due {
            next += 1;
        }
        let point = run[next];
        let s = average.map_or(point.current, |s| average_current(s, point.current));
        average = Some(s);
        out.average.push(s);
        out.efc.push(point.efc);
    }
    out
}

/// The slope at each of [`LAGS`] over `readings`, oldest first.
fn slopes(readings: &[Reading]) -> Vec<Slope> {
    let runs: Vec<Passes> = runs(readings).iter().map(|run| passes(run)).collect();
    LAGS.iter()
        .map(|&lag_s| {
            let lag = (lag_s / MONITOR_SECONDS) as usize;
            let pairs: Vec<(f64, f64)> = runs
                .iter()
                .flat_map(|run| {
                    (SETTLE_PASSES..run.average.len().saturating_sub(lag))
                        .step_by(lag)
                        .map(move |i| {
                            (
                                run.average[i + lag] - run.average[i],
                                run.efc[i + lag] - run.efc[i],
                            )
                        })
                })
                .collect();
            let fitted = fit(&pairs);
            Slope {
                lag_s,
                pairs: pairs.len(),
                slope: fitted.map(|(slope, _)| slope),
                error: fitted.map(|(_, error)| error),
            }
        })
        .collect()
}

/// The least-squares slope of y on x, with an intercept, and its
/// standard error; `None` with too few pairs or no spread in x.
fn fit(pairs: &[(f64, f64)]) -> Option<(f64, f64)> {
    if pairs.len() < MIN_PAIRS {
        return None;
    }
    #[expect(clippy::cast_precision_loss, reason = "pairs are few")]
    let n = pairs.len() as f64;
    let (mean_x, mean_y) = pairs
        .iter()
        .fold((0.0, 0.0), |(x, y), (a, b)| (x + a / n, y + b / n));
    let (xx, xy, yy) = pairs.iter().fold((0.0, 0.0, 0.0), |(xx, xy, yy), (x, y)| {
        let (dx, dy) = (x - mean_x, y - mean_y);
        (xx + dx * dx, xy + dx * dy, yy + dy * dy)
    });
    if xx <= 0.0 {
        return None;
    }
    let slope = xy / xx;
    let residual = (yy - slope * xy).max(0.0);
    Some((slope, (residual / (n - 2.0) / xx).sqrt()))
}

#[cfg(test)]
mod tests {
    use super::Estimate;
    use super::LAGS;
    use super::MONITOR_SECONDS;
    use super::Reading;
    use super::SETTLE_PASSES;
    use crate::discipline::average_current;

    /// The bench 58503A's c, counts a unit of oscillator current.
    const C: f64 = -33.65;

    /// An aging slope, counts a second: about -11.7 a day.
    const AGING: f64 = -11.7 / 86_400.0;

    /// The oscillator current's ADC step.
    const LEVEL: f64 = 0.98;

    /// A day, seconds, the period of the room's swing.
    const DAY: f64 = 86_400.0;

    /// Numbers from -0.5 to 0.5, the same every run.
    struct Noise(u64);

    impl Noise {
        fn next(&mut self) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            #[expect(clippy::cast_precision_loss, reason = "a fraction is enough")]
            let fraction = (self.0 >> 11) as f64 / (1u64 << 53) as f64;
            fraction - 0.5
        }
    }

    /// `count` readings a pass apart from `start`, each one jittered a
    /// little: a current swinging over a day and quantized to the ADC's
    /// step, and an EFC that is c times the monitor's average of it,
    /// plus aging and noise.  `locked` says which are locked.
    fn logged(start: f64, count: usize, locked: impl Fn(usize) -> bool) -> Vec<Reading> {
        let mut noise = Noise(1);
        let mut s: Option<f64> = None;
        (0..count)
            .map(|i| {
                #[expect(clippy::cast_precision_loss, reason = "readings are few")]
                let t = start + (i as f64) * f64::from(MONITOR_SECONDS) + noise.next();
                let fresh =
                    ((105.0 + 6.0 * (std::f64::consts::TAU * t / DAY).sin() + 2.0 * noise.next())
                        / LEVEL)
                        .round()
                        * LEVEL;
                let average = s.map_or(fresh, |s| average_current(s, fresh));
                s = Some(average);
                Reading {
                    at: t,
                    locked: locked(i),
                    current: Some(fresh),
                    efc: Some(700_000.0 + C * average + AGING * t + 4.0 * noise.next()),
                }
            })
            .collect()
    }

    /// Two days of readings.
    const TWO_DAYS: usize = 2 * 8640;

    #[test]
    fn every_lag_is_whole_passes() {
        assert!(LAGS.iter().all(|lag| lag % MONITOR_SECONDS == 0));
        assert!(LAGS.is_sorted());
    }

    #[test]
    fn a_known_c_is_recovered_at_every_lag_with_aging_removed() {
        let estimate = Estimate::new(&logged(1.79e9, TWO_DAYS, |_| true), Some(C));
        assert_eq!(estimate.readings, TWO_DAYS);
        for slope in &estimate.slopes {
            let (Some(found), Some(error)) = (slope.slope, slope.error) else {
                panic!("no slope at {} s", slope.lag_s);
            };
            assert!(
                (found - C).abs() < 4.0 * error + 0.5,
                "{found} +/- {error} at {} s",
                slope.lag_s
            );
            assert!(error < 5.0, "{error} at {} s", slope.lag_s);
        }
    }

    #[test]
    fn readings_not_locked_are_left_out_and_break_the_run() {
        let mut readings = logged(1.79e9, TWO_DAYS, |i| i % 2000 >= 100);
        // An EFC slewed while not locked, which would wreck any slope
        // that took it in.
        for r in readings.iter_mut().filter(|r| !r.locked) {
            r.efc = r.efc.map(|e| e + 50_000.0);
        }
        let estimate = Estimate::new(&readings, Some(C));
        assert_eq!(estimate.locked, TWO_DAYS - TWO_DAYS.div_ceil(2000) * 100);
        let short = &estimate.slopes[0];
        let found = short.slope.expect("a slope at one pass");
        assert!((found - C).abs() < 1.0, "{found}");
        // The longest lag finds one pair in each whole run of 1900
        // passes, and none in the 1180 of the last.
        assert_eq!(estimate.slopes.last().map(|s| s.pairs), Some(8));
    }

    #[test]
    fn a_gap_restarts_the_average_and_its_settling_is_left_out() {
        let before = logged(1.79e9, 200, |_| true);
        let after = logged(1.79e9 + 10_000.0, 200, |_| true);
        let readings: Vec<Reading> = before.into_iter().chain(after).collect();
        let estimate = Estimate::new(&readings, None);
        let one_pass = &estimate.slopes[0];
        assert_eq!(one_pass.pairs, 2 * (200 - SETTLE_PASSES - 1));
    }

    #[test]
    fn without_an_oscillator_current_there_is_no_slope() {
        let readings: Vec<Reading> = logged(1.79e9, 1000, |_| true)
            .into_iter()
            .map(|r| Reading { current: None, ..r })
            .collect();
        let estimate = Estimate::new(&readings, Some(0.0));
        assert_eq!(estimate.with_current, 0);
        assert!(
            estimate
                .slopes
                .iter()
                .all(|s| s.slope.is_none() && s.pairs == 0)
        );
    }
}
