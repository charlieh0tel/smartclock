//! Units as types, all integers.
//!
//! Each is the unit and resolution some message a `SmartClock` decodes
//! carries, so that a [`Record`](crate::record::Record) holds a value as
//! it will be sent and nothing needs floating point.  The pages cited
//! are those of the VP Oncore's command reference,
//! `third_party/motorola/VPCommands.pdf`, as printed.

use crate::time::SECONDS_PER_MINUTE;
use core::num::NonZeroU8;
use core::ops::Add;
use core::ops::Neg;
use core::ops::Sub;
#[cfg(feature = "serde")]
use serde::Deserialize;
#[cfg(feature = "serde")]
use serde::Serialize;

/// A count of seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Seconds<T>(pub T);

impl Seconds<i8> {
    /// The sum, as GPS less UTC and a leap second's step make the next
    /// offset; it stops at the ends of an `i8`.
    #[must_use]
    pub const fn saturating_add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }
}

/// [`Seconds::<i8>::saturating_add`].
impl Add for Seconds<i8> {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        self.saturating_add(other)
    }
}

impl From<Seconds<i8>> for Seconds<i64> {
    fn from(seconds: Seconds<i8>) -> Self {
        Self(i64::from(seconds.0))
    }
}

impl From<Seconds<i32>> for Seconds<i64> {
    fn from(seconds: Seconds<i32>) -> Self {
        Self(i64::from(seconds.0))
    }
}

/// Stops at the ends of an `i64`.
impl Add for Seconds<i64> {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }
}

/// Stops at the ends of an `i64`.
impl Sub for Seconds<i64> {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self(self.0.saturating_sub(other.0))
    }
}

/// Stops at the ends of an `i64`.
impl Neg for Seconds<i64> {
    type Output = Self;

    fn neg(self) -> Self {
        Self(self.0.saturating_neg())
    }
}

/// A count of minutes: how far a local clock is from UTC (`@@Ab`,
/// p. 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Minutes<T>(pub T);

impl Minutes<i16> {
    /// The same length in seconds.
    #[must_use]
    pub const fn seconds(self) -> Seconds<i64> {
        Seconds(self.0 as i64 * SECONDS_PER_MINUTE)
    }
}

/// A count of tenths of a second: a time of week (`@@Ce`, p. 115).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Deciseconds(pub u32);

/// A count of milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Milliseconds<T>(pub T);

/// A count of nanoseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Nanoseconds<T>(pub T);

/// A time in hundreds of nanoseconds: Time RAIM's alarm limit (`@@Bn`,
/// p. 104).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct HundredNanoseconds(pub u16);

/// An angle in whole degrees.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Degrees<T>(pub T);

/// An angle in tenths of a degree: a heading, 0 to 3599 (p. 72).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct TenthDegrees(pub u16);

/// An angle in tenths of a degree, east positive: a magnetic
/// variation, -1800 to 1800 (p. 97).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct TenthDegreesEast(pub i16);

/// An angle in milliarcseconds: a latitude, north positive, or a
/// longitude, east positive (p. 71).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct MilliArcSeconds(pub i32);

/// A length in centimeters: a height (p. 71).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Centimeters(pub i32);

/// A length in tenths of a meter: a receiver's clock bias (p. 98).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Decimeters(pub i16);

/// A speed in tenths of a meter a second: signed, a velocity along an
/// axis (p. 97); unsigned, an oscillator's offset (p. 98).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct DecimetersPerSecond<T>(pub T);

/// A speed in centimeters a second (p. 72).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct CentimetersPerSecond(pub u16);

/// A signed speed in millimeters a second: a pseudorange's rate of
/// correction (`@@Ce`, p. 115).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct MillimetersPerSecond(pub i16);

/// A frequency in hertz: a satellite's Doppler (p. 75).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Hertz(pub i16);

/// A carrier-to-noise density in dB-Hz: a satellite's signal (`@@Ea`,
/// `third_party/motorola/oncore-ut-users-guide/ch6.pdf` p. 6.20; `GSV`,
/// `third_party/furuno/Furuno_GT8031_Protocol_Specification_Rev1.pdf`
/// p. 23).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct DecibelHertz(pub u8);

/// A dimensionless figure in tenths: a dilution of precision (pp. 72,
/// 96).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Tenths(pub u16);

/// The highest GPS satellite ID (p. 75: 1 to 32).
pub const PRNS: u8 = 32;

/// A GPS satellite's ID, 1 to [`PRNS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Prn(NonZeroU8);

impl Prn {
    /// `None` unless `id` is 1 to [`PRNS`].
    #[must_use]
    pub const fn new(id: u8) -> Option<Self> {
        if id > PRNS {
            return None;
        }
        match NonZeroU8::new(id) {
            Some(id) => Some(Self(id)),
            None => None,
        }
    }

    /// The ID.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0.get()
    }

    /// Its bit in a [`PrnSet`].
    const fn bit(self) -> u32 {
        1 << (self.get() - 1)
    }
}

/// A set of satellites, a bit each: bit 0 is satellite 1 and bit 31
/// satellite 32, as `@@Bd` sends an almanac's (p. 79).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct PrnSet(u32);

impl PrnSet {
    /// No satellite.
    pub const EMPTY: Self = Self(0);

    /// The set a bit field holds.
    #[must_use]
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// The set as a bit field.
    #[must_use]
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// The set with `prn` in it.
    #[must_use]
    pub const fn with(self, prn: Prn) -> Self {
        Self(self.0 | prn.bit())
    }

    /// The set with `prn` out of it.
    #[must_use]
    pub const fn without(self, prn: Prn) -> Self {
        Self(self.0 & !prn.bit())
    }

    /// Whether `prn` is in it.
    #[must_use]
    pub const fn contains(self, prn: Prn) -> bool {
        self.0 & prn.bit() != 0
    }

    /// How many satellites it holds.
    #[must_use]
    pub const fn len(self) -> u32 {
        self.0.count_ones()
    }

    /// Whether it holds none.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

#[cfg(test)]
mod tests {
    use super::Minutes;
    use super::PRNS;
    use super::Prn;
    use super::PrnSet;
    use super::Seconds;

    /// Lengths of time add, widen and turn about, and stop at their
    /// type's ends.
    #[test]
    fn lengths_of_time_add() {
        assert_eq!(Seconds(17_i8) + Seconds(1), Seconds(18));
        assert_eq!(Seconds(17_i8) + Seconds(-1), Seconds(16));
        assert_eq!(Seconds(i8::MAX) + Seconds(1), Seconds(i8::MAX));
        assert_eq!(Seconds::<i64>::from(Seconds(-18_i8)), Seconds(-18));
        assert_eq!(Seconds::<i64>::from(Seconds(-70_000_i32)), Seconds(-70_000));
        assert_eq!(Seconds(5_i64) + Seconds(-7), Seconds(-2));
        assert_eq!(Seconds(5_i64) - Seconds(7), Seconds(-2));
        assert_eq!(-Seconds(5_i64), Seconds(-5));
        assert_eq!(Seconds(i64::MAX) + Seconds(1), Seconds(i64::MAX));
        assert_eq!(Seconds(i64::MIN) - Seconds(1), Seconds(i64::MIN));
        assert_eq!(-Seconds(i64::MIN), Seconds(i64::MAX));
    }

    /// `@@Ab`'s range, p. 9: 23 hours and 59 minutes either way.
    #[test]
    fn minutes_are_sixty_seconds() {
        assert_eq!(Minutes(1_i16).seconds(), Seconds(60));
        assert_eq!(Minutes(-(23 * 60 + 59_i16)).seconds(), Seconds(-86_340));
        assert_eq!(Minutes(i16::MIN).seconds(), Seconds(-1_966_080));
    }

    #[test]
    fn a_prn_is_one_to_thirty_two() {
        assert_eq!(Prn::new(0), None);
        assert_eq!(Prn::new(1).map(Prn::get), Some(1));
        assert_eq!(Prn::new(PRNS).map(Prn::get), Some(PRNS));
        assert_eq!(Prn::new(PRNS + 1), None);
    }

    /// VP p. 79: the field's lsb is satellite 1, its msb satellite 32.
    #[test]
    fn a_set_is_the_almanac_bit_field() {
        let first = Prn::new(1).unwrap();
        let last = Prn::new(PRNS).unwrap();
        let set = PrnSet::EMPTY.with(first).with(last);
        assert_eq!(set.bits(), 0x8000_0001);
        assert_eq!(PrnSet::from_bits(0x8000_0001), set);
        assert_eq!(set.len(), 2);
        assert!(set.contains(first) && set.contains(last));
        assert!(!set.contains(Prn::new(2).unwrap()));
        assert_eq!(set.without(last).bits(), 1);
        assert!(set.without(first).without(last).is_empty());
    }
}
