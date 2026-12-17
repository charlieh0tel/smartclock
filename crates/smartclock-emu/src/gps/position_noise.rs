//! Seeded noise on the synthetic engine's position (docs/emulator.md,
//! "Position noise"): white, Gaussian, independent per fix and per
//! axis, a sigma for each horizontal axis, in meters on the ground, and
//! one for the height, whose one draw moves both heights, so that the
//! geoid's separation between them stays.  A fix is the record of one
//! of the engine's seconds, numbered from the run's start, so its draws
//! depend on nothing the firmware does and are the same for any image
//! run with the same seed; each fix's draws are the generator's at the
//! fix's place in its sequence, which turning the noise on takes from
//! no other stream.

use smartclock_gps::record::Position;
use smartclock_gps::units::Centimeters;
use smartclock_gps::units::MilliArcSeconds;

use super::range;
use super::sky::CENTIMETERS_PER_METER;
use super::sky::MAS_PER_DEGREE;
use super::sky::SEMI_MAJOR_AXIS;
use super::sky::eccentricity_squared;
use crate::board::noise::Noise;

/// What the noise's seed is mixed with, so that its draws are not the
/// oscillator's, the ADC's or the 1 PPS jitter's.
const POSITION_STREAM: u64 = 0x9051_7105_9051_7105;
/// The normals a fix draws: north, east and up, in that order.
const DRAWS_PER_FIX: u64 = 3;

/// The noise as a power-up's engine applies it.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "mc683xx", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct PositionNoise {
    /// The sigma of the north and of the east error, meters.
    horizontal: f64,
    /// The sigma of the height's, meters.
    vertical: f64,
    /// The generator's seed.
    seed: u64,
    /// The run's second at the power-up: the power-up's second *n* is
    /// the run's fix `first` + *n*.
    first: u64,
}

impl PositionNoise {
    /// Sigmas `horizontal` and `vertical`, meters, drawn from `seed`, on a
    /// power-up `first` whole seconds into the run; none if both are 0.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn new(horizontal: f64, vertical: f64, seed: u64, first: u64) -> Option<Self> {
        (horizontal != 0.0 || vertical != 0.0).then_some(Self {
            horizontal,
            vertical,
            seed: seed ^ POSITION_STREAM,
            first,
        })
    }

    /// `place` as the power-up's second `n` gives it: moved north, east
    /// and up by the run's fix's draws.  It stays within the Oncore's
    /// ranges, the latitude held to a pole, the longitude taken round,
    /// and the height's draw held so that both heights stay within
    /// theirs, which only a draw of hundreds of meters at a pole or a
    /// range's end needs.
    pub(crate) fn apply(&self, place: &mut Position, n: u64) {
        let mut noise = Noise::new(self.seed);
        noise.skip((self.first + n).wrapping_mul(DRAWS_PER_FIX));
        let north = noise.normal() * self.horizontal;
        let east = noise.normal() * self.horizontal;
        let up = noise.normal() * self.vertical;

        let degrees = |angle: MilliArcSeconds| f64::from(angle.0) / MAS_PER_DEGREE;
        let latitude = degrees(place.latitude).to_radians();
        let squared_eccentricity = eccentricity_squared();
        let squared_scale = 1.0 - squared_eccentricity * latitude.sin().powi(2);
        // the meridian's and the prime vertical's radii of curvature
        let meridian = SEMI_MAJOR_AXIS * (1.0 - squared_eccentricity) / squared_scale.powf(1.5);
        let prime_vertical = SEMI_MAJOR_AXIS / squared_scale.sqrt();
        let moved_latitude =
            range::LATITUDE.clamp(degrees(place.latitude) + (north / meridian).to_degrees());
        let moved_longitude = range::LONGITUDE.wrap(
            degrees(place.longitude) + (east / (prime_vertical * latitude.cos())).to_degrees(),
        );
        place.latitude = MilliArcSeconds(rounded(moved_latitude * MAS_PER_DEGREE));
        place.longitude = MilliArcSeconds(rounded(moved_longitude * MAS_PER_DEGREE));

        let meters = |height: Centimeters| f64::from(height.0) / CENTIMETERS_PER_METER;
        let (low, high) = {
            let (lower, upper) = (
                meters(place.ellipsoid).min(meters(place.mean_sea_level)),
                meters(place.ellipsoid).max(meters(place.mean_sea_level)),
            );
            (
                range::HEIGHT.least() - lower,
                range::HEIGHT.greatest() - upper,
            )
        };
        let up = rounded(up.clamp(low, high) * CENTIMETERS_PER_METER);
        place.ellipsoid = Centimeters(place.ellipsoid.0 + up);
        place.mean_sea_level = Centimeters(place.mean_sea_level.0 + up);
    }
}

/// `value`, the nearest whole one.
#[expect(
    clippy::cast_possible_truncation,
    reason = "within the Oncore's ranges, which the noise is held to"
)]
fn rounded(value: f64) -> i32 {
    value.round() as i32
}

#[cfg(test)]
mod tests {
    use smartclock_gps::record::Position;

    use super::PositionNoise;
    use crate::gps::sky::CENTIMETERS_PER_METER;
    use crate::gps::sky::FIRMWARE_DEFAULT;
    use crate::gps::sky::MAS_PER_DEGREE;

    const SEED: u64 = 7;
    /// The requester's sigmas, meters.
    const HORIZONTAL: f64 = 5.0;
    const VERTICAL: f64 = 10.0;
    /// The fixes a statistical test draws.
    const FIXES: u64 = 4000;
    /// A latitude's degree on the ground near the default place,
    /// meters, to the precision a spread is checked to.
    const METERS_PER_DEGREE: f64 = 111_000.0;
    /// How far a measured sigma may be from the one given, a fraction
    /// of it: about five standard errors over `FIXES` draws.
    const SPREAD_TOLERANCE: f64 = 0.06;

    fn noise(first: u64) -> PositionNoise {
        PositionNoise::new(HORIZONTAL, VERTICAL, SEED, first).expect("noise")
    }

    fn moved(noise: &PositionNoise, n: u64) -> Position {
        let mut place = FIRMWARE_DEFAULT;
        noise.apply(&mut place, n);
        place
    }

    #[test]
    fn none_without_a_sigma() {
        assert!(PositionNoise::new(0.0, 0.0, SEED, 0).is_none());
    }

    /// A fix's draws are its number's: the power-up's second and its
    /// place in the run make the same fix; one moves both heights alike.
    #[test]
    fn a_fix_is_its_number_in_the_run() {
        assert_eq!(moved(&noise(0), 40), moved(&noise(30), 10));
        assert_ne!(moved(&noise(0), 40), moved(&noise(0), 41));
        let place = moved(&noise(0), 40);
        assert_eq!(
            place.ellipsoid.0 - place.mean_sea_level.0,
            FIRMWARE_DEFAULT.ellipsoid.0 - FIRMWARE_DEFAULT.mean_sea_level.0
        );
        assert_ne!(place, FIRMWARE_DEFAULT);
    }

    /// Each axis spreads by its sigma, about the place.
    #[test]
    fn each_axis_spreads_by_its_sigma() {
        let noise = noise(0);
        let errors: Vec<[f64; 3]> = (0..FIXES)
            .map(|n| {
                let place = moved(&noise, n);
                let degrees = |mas: i32, from: i32| f64::from(mas - from) / MAS_PER_DEGREE;
                [
                    degrees(place.latitude.0, FIRMWARE_DEFAULT.latitude.0) * METERS_PER_DEGREE,
                    degrees(place.longitude.0, FIRMWARE_DEFAULT.longitude.0)
                        * METERS_PER_DEGREE
                        * (f64::from(FIRMWARE_DEFAULT.latitude.0) / MAS_PER_DEGREE)
                            .to_radians()
                            .cos(),
                    f64::from(place.mean_sea_level.0 - FIRMWARE_DEFAULT.mean_sea_level.0)
                        / CENTIMETERS_PER_METER,
                ]
            })
            .collect();
        for (axis, sigma) in [HORIZONTAL, HORIZONTAL, VERTICAL].into_iter().enumerate() {
            let count = errors.len() as f64;
            let mean = errors.iter().map(|error| error[axis]).sum::<f64>() / count;
            let spread = (errors
                .iter()
                .map(|error| (error[axis] - mean).powi(2))
                .sum::<f64>()
                / (count - 1.0))
                .sqrt();
            assert!(
                (spread - sigma).abs() < SPREAD_TOLERANCE * sigma,
                "axis {axis}: {spread} m"
            );
        }
    }
}
