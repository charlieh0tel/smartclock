//! What a script's faults do to the synthetic engine's 1 PPS
//! (docs/emulator.md, "The faults"): at the engine's pulse output, what
//! the firmware's 1 PPS input sees, after the engine has placed each
//! pulse as the firmware's own cable delay and pulse offset say.

use super::PICOSECONDS_PER_NANOSECOND;
use crate::board::noise::Noise;
use crate::fault::Fault;

/// What the jitter's seed is mixed with, so that its draws are not the
/// oscillator's or the ADC's.
const JITTER_STREAM: u64 = 0x1f05_1f05_1f05_1f05;

/// The faults on the 1 PPS, as a power cycle carries them: none by
/// default.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "mc683xx", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct PulseFaults {
    /// Every pulse's displacement, nanoseconds, later for a positive one.
    pub(crate) step: i64,
    /// Whether the pulses are stopped.
    pub(crate) absent: bool,
    /// The jitter's sigma, nanoseconds; 0 for none.
    pub(crate) jitter: f64,
    /// The jitter's draws taken, which the generator skips.
    pub(crate) draws: u64,
    /// The next pulse's error the engine reports, nanoseconds, positive
    /// for a late one; it displaces none.
    pub(crate) sawtooth: i8,
}

/// The faults on the 1 PPS as they act: the faults, the jitter's
/// generator, and the next pulse's jitter drawn.
#[derive(Debug)]
pub(crate) struct Faulted {
    /// The faults.
    faults: PulseFaults,
    /// The run's seed the jitter is drawn from.
    seed: u64,
    /// The jitter's generator, from the run's seed.
    noise: Noise,
    /// The next pulse's jitter, picoseconds, later for a positive one.
    drawn: i128,
}

impl Default for Faulted {
    fn default() -> Self {
        Self::new(PulseFaults::default(), 0)
    }
}

impl Faulted {
    /// `faults` at a power-up, the jitter drawn from `seed`, past the
    /// draws they have taken, and the next pulse's drawn.
    pub(crate) fn new(faults: PulseFaults, seed: u64) -> Self {
        let mut noise = Noise::new(seed ^ JITTER_STREAM);
        noise.skip(faults.draws);
        let mut faulted = Self {
            faults,
            seed,
            noise,
            drawn: 0,
        };
        faulted.draw();
        faulted
    }

    /// The faults, as a power cycle carries them.
    pub(crate) fn faults(&self) -> PulseFaults {
        self.faults
    }

    /// The run's seed the jitter is drawn from.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn seed(&self) -> u64 {
        self.seed
    }

    /// `faults` as they stood when saved, the jitter drawn from `seed`:
    /// the next pulse's jitter the last of their draws, as it was drawn
    /// under their sigma, which only a draw changes.  `None` for faults
    /// no run comes to: jitter with none of its draws taken.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn resumed(faults: PulseFaults, seed: u64) -> Option<Self> {
        let drawing = faults.jitter > 0.0;
        let draws = faults.draws.checked_sub(u64::from(drawing))?;
        Some(Self::new(PulseFaults { draws, ..faults }, seed))
    }

    /// Whether the pulses are stopped.
    pub(crate) fn absent(&self) -> bool {
        self.faults.absent
    }

    /// `fault` applied, from the next pulse on, or for the error reported
    /// the next second: whether it is one of the 1 PPS's.
    pub(crate) fn apply(&mut self, fault: Fault) -> bool {
        match fault {
            Fault::PpsStep(step) => self.faults.step = step,
            Fault::PpsOff => self.faults.absent = true,
            Fault::PpsOn => self.faults.absent = false,
            Fault::PpsJitter(sigma) => {
                self.faults.jitter = sigma;
                self.draw();
            }
            Fault::PpsSawtooth(error) => self.faults.sawtooth = error,
            Fault::OcxoStep(_) | Fault::GpsSilent | Fault::GpsBack => return false,
        }
        true
    }

    /// A pulse's time passed, put out or not: the next one's jitter
    /// drawn.
    pub(crate) fn passed(&mut self) {
        self.draw();
    }

    /// The next pulse's jitter drawn, a normal value of the sigma to the
    /// picosecond, or none without jitter.
    fn draw(&mut self) {
        self.drawn = if self.faults.jitter > 0.0 {
            self.faults.draws += 1;
            let picoseconds =
                self.faults.jitter * PICOSECONDS_PER_NANOSECOND as f64 * self.noise.normal();
            // within a millisecond's sigma times a normal's few, far
            // inside i128
            picoseconds.round() as i128
        } else {
            0
        };
    }

    /// The next pulse's displacement, picoseconds, later for a positive
    /// one.
    pub(crate) fn displacement(&self) -> i128 {
        i128::from(self.faults.step) * i128::from(PICOSECONDS_PER_NANOSECOND) + self.drawn
    }
}

#[cfg(test)]
mod tests {
    use super::Faulted;
    use super::PulseFaults;
    use crate::fault::Fault;

    /// The jitters `faulted` draws for `count` pulses, picoseconds.
    fn jitters(faulted: &mut Faulted, count: usize) -> Vec<i128> {
        (0..count)
            .map(|_| {
                let drawn = faulted.displacement();
                faulted.passed();
                drawn
            })
            .collect()
    }

    /// The jitter is the seed's, its spread the sigma's, none without it,
    /// and a power-up from the draws taken goes on rather than repeats.
    #[test]
    fn the_jitter_is_the_seeds_spread_by_its_sigma() {
        let mut faulted = Faulted::new(PulseFaults::default(), 7);
        assert_eq!(jitters(&mut faulted, 3), [0, 0, 0]);
        faulted.apply(Fault::PpsJitter(100.0));
        let drawn = jitters(&mut faulted, 1000);
        let mean = drawn.iter().sum::<i128>() as f64 / drawn.len() as f64;
        let spread = (drawn
            .iter()
            .map(|jitter| (*jitter as f64 - mean).powi(2))
            .sum::<f64>()
            / (drawn.len() - 1) as f64)
            .sqrt();
        assert!((spread - 100_000.0).abs() < 10_000.0, "{spread} ps");
        let mut again = Faulted::new(PulseFaults::default(), 7);
        again.apply(Fault::PpsJitter(100.0));
        assert_eq!(jitters(&mut again, 1000), drawn);
        let mut resumed = Faulted::new(faulted.faults(), 7);
        assert_eq!(jitters(&mut resumed, 3), jitters(&mut faulted, 4)[1..]);
        faulted.apply(Fault::PpsJitter(0.0));
        assert_eq!(jitters(&mut faulted, 2), [0, 0]);
    }

    /// Faults resumed from what a save keeps of them go on as the ones
    /// saved: the same next pulse's jitter, the same draws after; jitter
    /// with none of its draws taken is none a run comes to.
    #[test]
    fn resumed_faults_go_on_as_the_ones_saved() {
        let mut faulted = Faulted::new(PulseFaults::default(), 7);
        let mut resumed = Faulted::resumed(faulted.faults(), 7).expect("resumed");
        assert_eq!(jitters(&mut resumed, 3), jitters(&mut faulted, 3));
        faulted.apply(Fault::PpsJitter(100.0));
        jitters(&mut faulted, 5);
        let mut resumed = Faulted::resumed(faulted.faults(), 7).expect("resumed");
        assert_eq!(jitters(&mut resumed, 10), jitters(&mut faulted, 10));
        let undrawn = PulseFaults {
            jitter: 1.0,
            ..PulseFaults::default()
        };
        assert!(Faulted::resumed(undrawn, 7).is_none());
    }
}
