//! The estimator on made-up records: gaps, holds, segments, and the
//! identities the three statistics must satisfy.
use super::Curve;
use super::Logged;
use super::MAX_SAMPLES;
use super::Run;
use super::Sample;
use super::spacing;
use super::stride;
use super::updates;
use jiff::Timestamp;

/// A run of `n` readings one second apart, from `f`.
fn run(n: usize, f: impl Fn(usize) -> f64) -> Vec<Sample> {
    let start = Timestamp::from_second(1_700_000_000).expect("a timestamp");
    (0..n)
        .map(|i| Sample {
            at: start + jiff::SignedDuration::from_secs(i as i64),
            interval: f(i),
        })
        .collect()
}

fn gapless(samples: &[Sample]) -> Run {
    Run::from_samples(samples, 1.0, |_, _| false)
}

#[test]
fn a_long_run_does_not_drift_off_its_own_grid() {
    // Twenty-four hours of one-second readings with half a second
    // of jitter on each.  A tau0 taken from a single median gap is
    // wrong by parts per million, which accumulates past half a
    // grid step before the day is out and starts dropping readings
    // near the end.  Every reading must land.
    let jitter = |i: usize| {
        let x = ((i as f64) * 7.13).sin() * 1237.71;
        ((x - x.floor()) - 0.5) * 0.4
    };
    let start = Timestamp::from_second(1_700_000_000).expect("a timestamp");
    let count = 86_400;
    let samples: Vec<Sample> = (0..count)
        .map(|i| Sample {
            at: start
                + jiff::SignedDuration::from_nanos(((i as f64 + jitter(i)) * 1e9).round() as i64),
            interval: 1e-9 * i as f64,
        })
        .collect();
    let tau0 = spacing(&samples).expect("a spacing");
    assert!((tau0 - 1.0).abs() < 1e-7, "tau0 {tau0}");
    let run = Run::from_samples(&samples, tau0, |_, _| false);
    let (present, holes) = run.coverage();
    assert_eq!(present, count, "readings were dropped");
    assert_eq!(holes, 0);
}

#[test]
fn the_averaging_times_are_one_two_five_by_decade() {
    let day = Run::from_samples(&run(86_400, |i| 1e-9 * i as f64), 1.0, |_, _| false);
    let taus: Vec<f64> = day.curve().iter().map(|p| p.tau).collect();
    assert_eq!(
        taus,
        vec![
            1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0,
            20000.0,
        ]
    );
}

#[test]
fn a_holdover_the_interval_sat_still_through_still_breaks_the_run() {
    // Locked, then five seconds of holdover during which the
    // interval holds one value, then locked again with the phase
    // stepped by 5 us.  Every holdover row is a repeat and is
    // dropped, but the run must still break there, or the step is
    // read as instability.  Five seconds keeps the gap between the
    // kept readings under the ten intervals at which an absence
    // splits the run by itself, which would hide the case.
    #[derive(PartialEq)]
    enum State {
        Locked,
        Holdover,
    }
    let samples = run(400, |i| match i {
        0..200 => 1e-9 * (i % 7) as f64,
        200..205 => 1e-9 * (199 % 7) as f64,
        _ => 5e-6 + 1e-9 * (i % 7) as f64,
    });
    let states: Vec<State> = (0..400)
        .map(|i| {
            if (200..205).contains(&i) {
                State::Holdover
            } else {
                State::Locked
            }
        })
        .collect();
    let curve = Curve::from_readings(&samples, &states, &[]);
    assert!(curve.segments >= 2, "{} segments", curve.segments);
    for point in &curve.points {
        // The 5 us step would put tau = 1 near 3e-6.
        assert!(point.deviation < 1e-8, "{point:?}");
    }
}

#[test]
fn a_restart_that_moves_the_polling_phase_does_not_bend_the_spacing() {
    // Two runs of readings exactly a second apart, the second
    // starting a thousand and a half seconds after the first ended:
    // a daemon restarted polls on a new phase.  No whole number of
    // steps spans the gap, and fitting one line through both runs
    // bends it.
    let start = Timestamp::from_second(1_700_000_000).expect("a timestamp");
    let at = |millis: i64| start + jiff::SignedDuration::from_millis(millis);
    let samples: Vec<Sample> = (0..200)
        .map(|i| at(i * 1000))
        .chain((0..200).map(|i| at(199_000 + 1_000_500 + i * 1000)))
        .map(|at| Sample { at, interval: 0.0 })
        .collect();
    let tau0 = spacing(&samples).expect("a spacing");
    assert!((tau0 - 1.0).abs() < 1e-9, "tau0 {tau0}");
}

#[test]
fn a_gap_that_splits_the_run_splits_it_at_every_stride() {
    // Fifteen seconds missing from one-second readings, with the
    // phase stepped across them: more than ten readings' spacing,
    // less than ten of a stride-two grid's.
    let samples: Vec<Sample> = run(400, |i| if i < 200 { 0.0 } else { 5e-6 })
        .into_iter()
        .enumerate()
        .filter(|(i, _)| !(200..215).contains(i))
        .map(|(_, sample)| sample)
        .collect();
    for stride in [1, 2] {
        let curve = Curve::measure(&samples, stride, |_, _| false);
        assert_eq!(curve.segments, 2, "stride {stride}");
    }
}

#[test]
fn a_holdover_with_no_interval_still_breaks_the_run() {
    // Locked, then five seconds of holdover in which the receiver
    // refused the interval, then locked with the phase stepped by
    // 5 us.  The holdover rows carry no reading, but they carry the
    // state, and the run must break there.
    #[derive(PartialEq)]
    enum State {
        Locked,
        Holdover,
    }
    let start = Timestamp::from_second(1_700_000_000).expect("a timestamp");
    let rows = (0..400i64).map(|i| {
        let at = start + jiff::SignedDuration::from_secs(i);
        let jitter = 1e-9 * (i % 7) as f64;
        match i {
            0..200 => Logged::poll(at, Some(jitter), State::Locked),
            200..205 => Logged::poll(at, None, State::Holdover),
            _ => Logged::poll(at, Some(5e-6 + jitter), State::Locked),
        }
    });
    let curve = Curve::from_logged(rows);
    assert!(curve.segments >= 2, "{} segments", curve.segments);
    for point in &curve.points {
        assert!(point.deviation < 1e-8, "{point:?}");
    }
}

#[test]
fn readings_are_strided_only_past_the_limit() {
    assert_eq!(stride(0), 1);
    assert_eq!(stride(MAX_SAMPLES), 1);
    assert_eq!(stride(MAX_SAMPLES + 1), 2);
    assert_eq!(stride(2 * MAX_SAMPLES), 2);
    assert_eq!(stride(2 * MAX_SAMPLES + 1), 3);
}

#[test]
fn a_held_reading_counts_once() {
    // The receiver updates its interval every ten seconds and
    // answers with the held value in between.  Ten identical
    // readings are one measurement, and counting them as ten puts
    // second differences of zero into the short taus.
    let held = run(100, |i| 1e-9 * (i / 10) as f64);
    let keep = updates(&held, &[]);
    assert_eq!(keep, (0..10).map(|i| i * 10).collect::<Vec<_>>());
    let once: Vec<Sample> = keep.iter().map(|&i| held[i]).collect();
    // And the spacing found is the receiver's, not the poll rate.
    let tau0 = spacing(&once).expect("a spacing");
    assert!((tau0 - 10.0).abs() < 1e-6, "tau0 {tau0}");
}

#[test]
fn a_coarse_grid_keeps_the_reading_nearest_each_point() {
    // Gridding one-second readings at ten seconds must keep the
    // ones at 0, 10, 20 and not the ones at 5, 15, 25.  Keeping
    // whichever came first does the latter, which dates a phase
    // five seconds early and shows up as instability that is not
    // there.  A steady ramp proves it: any misplacement breaks it.
    let samples = run(600, |i| 4e-9 * i as f64);
    let coarse = Run::from_samples(&samples, 10.0, |_, _| false);
    for point in coarse.curve() {
        assert!(point.deviation < 1e-15, "{point:?}");
    }
    let (present, holes) = coarse.coverage();
    assert_eq!(present, 60, "one reading per grid point");
    assert_eq!(holes, 0);
}

#[test]
fn a_long_absence_does_not_desynchronize_the_caller() {
    // The absence rule can split without asking, so a caller that
    // counted its own calls would be one behind for the rest of the
    // run and declare its breaks in the wrong places.  Here the
    // caller is asked about every adjacent pair and about no other,
    // whatever the absence rule does.
    let start = Timestamp::from_second(1_700_000_000).expect("a timestamp");
    let mut samples = run(20, |_| 0.0);
    samples.extend((0..20).map(|i| Sample {
        at: start + jiff::SignedDuration::from_secs(3600 + i as i64),
        interval: 0.0,
    }));
    let mut asked = Vec::new();
    Run::from_samples(&samples, 1.0, |a, b| {
        asked.push((a, b));
        false
    });
    assert_eq!(asked.len(), samples.len() - 1);
    assert!(
        asked
            .iter()
            .enumerate()
            .all(|(i, pair)| *pair == (i, i + 1))
    );
}

#[test]
fn a_perfect_clock_has_no_deviation() {
    // A constant offset and a constant rate are both removed by the
    // second difference, which is the point of using one: a clock
    // that is wrong but steady is not an unstable clock.
    let curve = gapless(&run(600, |i| 1e-6 + 2e-9 * i as f64)).curve();
    assert!(!curve.is_empty());
    for point in &curve {
        // Not zero: a second difference of doubles near 1e-6
        // leaves rounding residue around 1e-22.  The bound is far
        // below anything a real oscillator could show.
        assert!(point.deviation < 1e-15, "{point:?}");
    }
}

#[test]
fn white_phase_noise_falls_as_one_over_tau() {
    // Independent phase errors of the same size at every sample:
    // the textbook case, where sigma_y is proportional to 1/tau.
    // Deterministic pseudo-noise rather than a generator, so the
    // test cannot fail on a bad seed.
    let noise = |i: usize| {
        let x = ((i as f64) * 12.9898).sin() * 43758.5453;
        (x - x.floor()) - 0.5
    };
    let curve = gapless(&run(4000, |i| 1e-8 * noise(i))).curve();
    let first = curve.first().expect("a point at tau = 1");
    let decade = curve
        .iter()
        .find(|p| (p.tau - 10.0).abs() < 1e-9)
        .expect("a point at tau = 10");
    // A decade of tau should cost a decade of deviation.  The
    // tolerance is wide because this is an estimate, not an
    // identity.
    let ratio = first.deviation / decade.deviation;
    assert!((3.0..30.0).contains(&ratio), "ratio {ratio}");
}

#[test]
fn at_one_reading_the_modified_deviation_is_the_plain_one() {
    // With m = 1 each window mean is one reading, so the two sums
    // are the same sum over the same triples.
    let noise = |i: usize| {
        let x = ((i as f64) * 12.9898).sin() * 43758.5453;
        (x - x.floor()) - 0.5
    };
    let point = gapless(&run(500, |i| 1e-8 * noise(i)))
        .at(1)
        .expect("a point at tau = 1");
    let modified = point.modified.expect("a modified deviation");
    assert_eq!(modified.averages, point.differences);
    let error = (modified.deviation - point.deviation).abs() / point.deviation;
    assert!(error < 1e-12, "{point:?}");
    let time = point.tau * modified.deviation / 3f64.sqrt();
    assert!((modified.time - time).abs() < 1e-30, "{modified:?}");
}

#[test]
fn white_phase_noise_falls_faster_on_the_modified_deviation() {
    // The modified form averages white phase noise down inside
    // each window, so it falls as tau^-3/2 where the plain form
    // falls as 1/tau: a decade of tau costs about a decade and a
    // half.
    let noise = |i: usize| {
        let x = ((i as f64) * 12.9898).sin() * 43758.5453;
        (x - x.floor()) - 0.5
    };
    let curve = gapless(&run(4000, |i| 1e-8 * noise(i))).curve();
    let at = |tau: f64| {
        curve
            .iter()
            .find(|p| (p.tau - tau).abs() < 1e-9)
            .and_then(|p| p.modified)
            .unwrap_or_else(|| panic!("no modified point at tau {tau}"))
    };
    let ratio = at(1.0).deviation / at(10.0).deviation;
    assert!((10.0..100.0).contains(&ratio), "ratio {ratio}");
}

#[test]
fn the_modified_deviation_of_window_means_is_that_of_the_readings() {
    // The receiver's reading is the mean of ten one-second
    // readings.  Averaging a one-second record into contiguous
    // ten-second means and measuring at the same tau must give the
    // same modified deviation, since the estimator's own windows
    // are made of whole means; the estimates differ only in how
    // many overlapping windows each record offers.
    let noise = |i: usize| {
        let x = ((i as f64) * 12.9898).sin() * 43758.5453;
        (x - x.floor()) - 0.5
    };
    let fine = run(6000, |i| 1e-8 * noise(i));
    let start = Timestamp::from_second(1_700_000_000).expect("a timestamp");
    let means: Vec<Sample> = fine
        .chunks(10)
        .enumerate()
        .map(|(k, block)| Sample {
            at: start + jiff::SignedDuration::from_secs(10 * k as i64),
            interval: block.iter().map(|s| s.interval).sum::<f64>() / 10.0,
        })
        .collect();
    let of_fine = gapless(&fine)
        .at(100)
        .and_then(|p| p.modified)
        .expect("fine");
    let of_means = Run::from_samples(&means, 10.0, |_, _| false)
        .at(10)
        .and_then(|p| p.modified)
        .expect("means");
    let ratio = of_means.deviation / of_fine.deviation;
    assert!((0.9..1.1).contains(&ratio), "ratio {ratio}");
    assert_eq!(of_fine.averages, 6000 - 300 + 1);
    assert_eq!(of_means.averages, 600 - 30 + 1);
}

#[test]
fn a_steady_ramp_has_an_excursion_of_exactly_its_slope_times_tau() {
    // A clock 3 ns/s fast wanders by 3 ns per second of window,
    // whichever window: the peak-to-peak over m + 1 readings is
    // m times the step, and every window of the run is counted.
    let ramp = gapless(&run(600, |i| 3e-9 * i as f64));
    for m in [1, 10, 100] {
        let mtie = ramp.at(m).and_then(|p| p.mtie).expect("an excursion");
        assert!((mtie.peak - 3e-9 * m as f64).abs() < 1e-18, "{mtie:?}");
        assert_eq!(mtie.windows, 600 - m);
    }
}

#[test]
fn an_excursion_across_a_hole_is_seen_in_a_window_of_ten() {
    // A 1 us step with the reading beside it missing.  A window of
    // nine readings (m = 8) must be complete, so none sees the step; a
    // window of ten (m = 9) may lack that one, and does.
    let mut samples = run(600, |i| if i <= 200 { 0.0 } else { 1e-6 });
    samples.remove(200);
    let mtie = |m: usize| {
        let point = gapless(&samples).at(m).expect("a point");
        point.mtie.expect("an excursion")
    };
    let (short, long) = (mtie(8), mtie(9));
    assert_eq!(short.windows, 600 - 8 - 9);
    assert!(short.peak.abs() < 1e-18, "{short:?}");
    assert_eq!(long.windows, 600 - 9);
    assert!((long.peak - 1e-6).abs() < 1e-18, "{long:?}");
}

#[test]
fn a_single_spike_sets_the_excursion_at_every_tau_that_sees_it() {
    // The deviations average a lone 1 us spike away; the maximum
    // time interval error is the spike, at every tau.
    let spiked = gapless(&run(600, |i| if i == 300 { 1e-6 } else { 0.0 }));
    for point in spiked.curve() {
        let mtie = point.mtie.expect("an excursion");
        assert!((mtie.peak - 1e-6).abs() < 1e-18, "{point:?}");
    }
}

#[test]
fn a_window_may_lack_one_reading_in_ten() {
    // A ramp, whose deviation is nothing however its holes fall.
    let averages = |holes: usize, m: usize| {
        let mut samples = run(600, |i| 3e-9 * i as f64);
        samples.drain(200..200 + holes);
        let point = gapless(&samples).at(m).expect("a point");
        assert_eq!(point.differences, 600 - 2 * m - 3 * holes);
        let modified = point.modified.expect("a modified deviation");
        assert!(modified.deviation < 1e-15, "{modified:?}");
        modified.averages
    };
    // One missing costs a window of nine every triple over it, and a
    // window of ten nothing.
    assert_eq!(averages(1, 9), 600 - 3 * 9 + 1 - 3 * 9);
    assert_eq!(averages(1, 10), 600 - 3 * 10 + 1);
    // Two missing are too many for a window of ten that holds both:
    // nine places for each of a triple's three windows.
    assert_eq!(averages(2, 10), 600 - 3 * 10 + 1 - 3 * 9);
}

#[test]
fn a_few_holes_do_not_hide_a_noisy_stretch_from_the_modified_deviation() {
    // A phase wander in the first third of a run, and single readings
    // missing from that third only.  Were a window to need every
    // reading, the long taus would be measured on the quiet rest.
    const TAU: usize = 1_000;
    let wander = |i: usize| {
        let noise = ((i * 7919) % 1009) as f64 * 1e-13;
        let swing = if i < 3_000 {
            1e-8 * (i as f64 * std::f64::consts::PI / 1_500.0).sin()
        } else {
            0.0
        };
        noise + swing
    };
    let samples = run(8_640, wander);
    let holed: Vec<Sample> = samples
        .iter()
        .enumerate()
        .filter(|(i, _)| !(*i < 3_000 && i % 400 == 200))
        .map(|(_, sample)| *sample)
        .collect();
    let modified = |samples: &[Sample]| {
        let point = gapless(samples).at(TAU).expect("a point");
        point.modified.expect("a modified deviation")
    };
    let (whole, holed) = (modified(&samples), modified(&holed));
    assert_eq!(holed.averages, whole.averages);
    let ratio = holed.deviation / whole.deviation;
    assert!((ratio - 1.0).abs() < 0.01, "{ratio}");
}

#[test]
fn a_hole_is_skipped_rather_than_closed_up() {
    // Dropping a sample must not slide the ones after it one place
    // earlier: that would turn a gap into a phase step and read as
    // instability.  The proof is that a steady ramp with a hole in
    // it still has no deviation.
    let mut samples = run(600, |i| 3e-9 * i as f64);
    samples.remove(200);
    samples.remove(201);
    let curve = gapless(&samples).curve();
    assert!(!curve.is_empty());
    for point in &curve {
        assert!(point.deviation < 1e-15, "{point:?}");
    }
    let (present, holes) = gapless(&samples).coverage();
    assert_eq!(present, 598);
    assert_eq!(holes, 2);
}

#[test]
fn a_long_absence_splits_the_run() {
    let start = Timestamp::from_second(1_700_000_000).expect("a timestamp");
    let mut samples = run(300, |i| 1e-9 * i as f64);
    // An hour later, and 50 us away: the receiver was off and came
    // back somewhere else.
    samples.extend((0..300).map(|i| Sample {
        at: start + jiff::SignedDuration::from_secs(3600 + i as i64),
        interval: 5e-5 + 1e-9 * i as f64,
    }));
    let both = gapless(&samples);
    assert_eq!(both.segments(), 2);
    // The step between them is 50 us.  Were it counted, tau = 1
    // would show a deviation near 1e-5; it must not appear at all.
    for point in both.curve() {
        assert!(point.deviation < 1e-15, "{point:?}");
    }
}

#[test]
fn a_declared_discontinuity_splits_the_run() {
    let samples = run(600, |i| if i < 300 { 0.0 } else { 1e-4 });
    let split = Run::from_samples(&samples, 1.0, |previous, sample| {
        (samples[sample].interval - samples[previous].interval).abs() > 1e-6
    });
    assert_eq!(split.segments(), 2);
    for point in split.curve() {
        assert!(point.deviation < 1e-15, "{point:?}");
    }
    // Without the split the same step is read as instability.
    let whole = gapless(&samples).curve();
    assert!(whole[0].deviation > 1e-6, "{:?}", whole[0]);
}

#[test]
fn the_curve_stops_where_the_data_does() {
    // Sixty samples reach tau = 20, a third of the run, and stop
    // there whatever the caller asks for.
    let short = gapless(&run(60, |i| 1e-9 * i as f64));
    let taus: Vec<f64> = short.curve().iter().map(|p| p.tau).collect();
    assert_eq!(taus, vec![1.0, 2.0, 5.0, 10.0, 20.0]);
    assert!(short.at(100).is_none());
}

#[test]
fn the_nearest_of_two_readings_in_a_slot_is_kept() {
    // A reading 300 ms from its slot, a nanosecond off the ramp,
    // lands in the same slot as the reading made on time.  Keeping
    // it rather than the nearer one puts a nanosecond step into a
    // ramp that is otherwise perfectly steady.
    let start = Timestamp::from_second(1_700_000_000).expect("a timestamp");
    let mut samples = run(600, |i| 1e-9 * i as f64);
    samples.push(Sample {
        at: start + jiff::SignedDuration::from_millis(300),
        interval: 1e-9,
    });
    samples.sort_by_key(|s| s.at);
    let run = gapless(&samples);
    let (present, holes) = run.coverage();
    assert_eq!((present, holes), (600, 0));
    let points = run.curve();
    assert!(!points.is_empty());
    for point in &points {
        assert!(
            point.deviation < 1e-15,
            "the farther reading was kept: {point:?}"
        );
    }
}

/// One-second polls of a receiver that updates every ten seconds, the
/// update `u` reading `value(u)`, the polls in `missed` not made, and
/// the interval refused in the polls in `refused`.
fn polled(
    updates: usize,
    value: impl Fn(usize) -> f64,
    missed: &[usize],
    refused: &[usize],
) -> Vec<Logged<()>> {
    let start = Timestamp::from_second(1_700_000_000).expect("a timestamp");
    (0..updates * 10)
        .filter(|i| !missed.contains(i))
        .map(|i| {
            let at = start + jiff::SignedDuration::from_secs(i as i64);
            let interval = (!refused.contains(&i)).then(|| value(i / 10));
            Logged::poll(at, interval, ())
        })
        .collect()
}

/// A ramp of a nanosecond an update, so that no two updates are alike,
/// except the updates in `alike`, which repeat the one before.
fn ramp(alike: &'static [usize]) -> impl Fn(usize) -> f64 {
    move |u| {
        let repeats = alike.iter().filter(|&&a| a <= u).count();
        1e-9 * (u - repeats) as f64
    }
}

#[test]
fn updates_that_land_alike_are_each_a_reading() {
    // Updates 50 and 51 repeat the one before: one value held for
    // thirty seconds.  It is three readings, not one and two holes.
    let curve = Curve::from_logged(polled(200, ramp(&[50, 51]), &[], &[]));
    assert_eq!((curve.present, curve.holes), (200, 0));
}

/// Polls as the log reader hands them over: one row per run of polls
/// that answered alike.
fn grouped(polls: Vec<Logged<()>>) -> Vec<Logged<()>> {
    let mut runs: Vec<Logged<()>> = Vec::new();
    for poll in polls {
        match runs.last_mut() {
            Some(run) if run.interval == poll.interval => {
                let gap = (poll.at - run.last)
                    .total(jiff::Unit::Second)
                    .expect("a gap");
                run.widest = run.widest.max(gap);
                run.polls += 1;
                run.last = poll.at;
            }
            _ => runs.push(poll),
        }
    }
    runs
}

#[test]
fn runs_of_polls_read_as_their_polls_do() {
    // The curve must be the one the polls themselves give.
    let polls = polled(200, ramp(&[50]), &[], &[]);
    let (whole, runs) = (
        Curve::from_logged(polls.clone()),
        Curve::from_logged(grouped(polls)),
    );
    assert_eq!((runs.present, runs.holes), (200, 0));
    assert_eq!((whole.present, whole.holes), (200, 0));
}

#[test]
fn a_poll_missed_inside_a_run_is_seen() {
    // Seventeen polls over twenty seconds average out to about one a
    // second; the three missed in the middle still show.
    let polls = polled(200, ramp(&[51]), &[505, 506, 507], &[]);
    assert_eq!(Curve::from_logged(grouped(polls)).present, 199);
}

#[test]
fn the_newest_value_is_read_as_the_others_are() {
    // The last two updates alike, with no next value to end them.
    let polls = polled(200, ramp(&[199]), &[], &[]);
    assert_eq!(Curve::from_logged(polls.clone()).present, 200);
    assert_eq!(Curve::from_logged(grouped(polls)).present, 200);
}

#[test]
fn a_receiver_polled_about_as_often_as_it_updates_is_read_as_polled() {
    // Updates every second, polls every two: a value seen twice is a
    // slow poll as likely as two updates, and is one reading.
    let start = Timestamp::from_second(1_700_000_000).expect("a timestamp");
    let polls: Vec<Logged<()>> = (0..300i64)
        .map(|i| {
            let value = if i == 100 { 99 } else { i };
            let at = start + jiff::SignedDuration::from_secs(2 * i);
            Logged::poll(at, Some(1e-9 * value as f64), ())
        })
        .collect();
    assert_eq!(Curve::from_logged(polls).present, 299);
}

#[test]
fn a_value_held_past_a_few_updates_is_one_reading() {
    // Ten updates alike: the receiver stopped updating, and counting
    // the hold as ten readings would be ten perfect ones.
    let alike: &'static [usize] = &[50, 51, 52, 53, 54, 55, 56, 57, 58];
    let curve = Curve::from_logged(polled(200, ramp(alike), &[], &[]));
    assert_eq!(curve.present, 191);
}

#[test]
fn a_hold_across_a_missed_poll_is_one_reading() {
    // Polls 505 to 507 not made: the receiver may have updated to
    // another value and back unseen, so the hold says nothing.
    let curve = Curve::from_logged(polled(200, ramp(&[51]), &[505, 506, 507], &[]));
    assert_eq!(curve.present, 199);
}

#[test]
fn a_refused_interval_is_not_a_reading() {
    // The interval refused through update 51: the stand-in repeats the
    // last value, which the receiver did not measure again.
    let refused: Vec<usize> = (510..520).collect();
    let curve = Curve::from_logged(polled(200, ramp(&[51]), &[], &refused));
    assert_eq!(curve.present, 199);
}
