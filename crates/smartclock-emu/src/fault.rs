//! The faults a script injects (docs/emulator.md, "The faults"): what
//! goes wrong outside the firmware, each given with its value by an
//! `event` step, as a control is given by its name: the oscillator's
//! frequency stepped; the GPS engine's 1 PPS displaced, stopped and
//! restored, or jittered; the error the GPS engine reports of it; the
//! GPS engine's line silent and back.

use crate::names::Named;

/// The largest oscillator frequency step a fault takes, either way:
/// three times the EFC's whole range, 6.25e-13 a count over 524288
/// counts either side of its middle (docs/emulator.md, "The
/// oscillator"); a step past it is no OCXO's.
pub(crate) const MAX_FREQUENCY_STEP: f64 = 1e-6;
/// The largest 1 PPS step, nanoseconds, either way: under a second, a
/// displacement of a second or more being another second, not a
/// displaced one.
pub(crate) const MAX_PULSE_STEP: i64 = 999_999_999;
/// The largest 1 PPS jitter's sigma, nanoseconds: a millisecond, far
/// past any GPS engine's pulse, whose jitter is tens of nanoseconds.
pub(crate) const MAX_PULSE_JITTER: f64 = 1e6;

/// A fault, as a script's `event` step gives it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Fault {
    /// The oscillator's frequency stepped by this fractional frequency,
    /// from now on, summed with the steps before.
    OcxoStep(f64),
    /// Every GPS 1 PPS from now on displaced by this, nanoseconds, later
    /// for a positive one, in place of the step before.
    PpsStep(i64),
    /// The GPS 1 PPS stopped, the engine's messages going on.
    PpsOff,
    /// The GPS 1 PPS back.
    PpsOn,
    /// Each GPS 1 PPS from the next on displaced by a normal value of
    /// this sigma, nanoseconds, drawn from the run's seed; 0 for none.
    PpsJitter(f64),
    /// The next pulse's error the GPS engine reports, from its next
    /// second's messages on, nanoseconds, positive for a late pulse, in
    /// place of the error before; it moves no pulse.
    PpsSawtooth(i8),
    /// The GPS engine silent: it sends nothing and acts on nothing it is
    /// sent, running on, its 1 PPS too.
    GpsSilent,
    /// The GPS engine's line back.
    GpsBack,
}

/// A fault's kind: its name, without its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// `Fault::OcxoStep`.
    OcxoStep,
    /// `Fault::PpsStep`.
    PpsStep,
    /// `Fault::PpsOff`.
    PpsOff,
    /// `Fault::PpsOn`.
    PpsOn,
    /// `Fault::PpsJitter`.
    PpsJitter,
    /// `Fault::PpsSawtooth`.
    PpsSawtooth,
    /// `Fault::GpsSilent`.
    GpsSilent,
    /// `Fault::GpsBack`.
    GpsBack,
}

impl Named for Kind {
    /// The kinds, each with the name a script gives it.
    const NAMES: &'static [(Self, &'static str)] = &[
        (Self::OcxoStep, "ocxo-step"),
        (Self::PpsStep, "pps-step"),
        (Self::PpsOff, "pps-off"),
        (Self::PpsOn, "pps-on"),
        (Self::PpsJitter, "pps-jitter"),
        (Self::PpsSawtooth, "pps-sawtooth"),
        (Self::GpsSilent, "gps-silent"),
        (Self::GpsBack, "gps-back"),
    ];
}

impl Fault {
    /// Its kind.
    pub(crate) fn kind(self) -> Kind {
        match self {
            Self::OcxoStep(_) => Kind::OcxoStep,
            Self::PpsStep(_) => Kind::PpsStep,
            Self::PpsOff => Kind::PpsOff,
            Self::PpsOn => Kind::PpsOn,
            Self::PpsJitter(_) => Kind::PpsJitter,
            Self::PpsSawtooth(_) => Kind::PpsSawtooth,
            Self::GpsSilent => Kind::GpsSilent,
            Self::GpsBack => Kind::GpsBack,
        }
    }

    /// The fault of `kind` with the value `value`, the rest of the
    /// step's line, or why there is none.
    pub(crate) fn parse(kind: Kind, value: &str) -> Result<Self, String> {
        let value = value.trim();
        let name = kind.name();
        let number = || {
            value
                .parse::<f64>()
                .ok()
                .filter(|number| number.is_finite())
                .ok_or_else(|| format!("{name} takes a number, not {value:?}"))
        };
        match kind {
            Kind::OcxoStep => {
                let step = number()?;
                if step.abs() > MAX_FREQUENCY_STEP {
                    return Err(format!(
                        "{name} {step} is past {MAX_FREQUENCY_STEP} of frequency"
                    ));
                }
                Ok(Self::OcxoStep(step))
            }
            Kind::PpsStep => {
                let step = value
                    .parse::<i64>()
                    .map_err(|_| format!("{name} takes whole nanoseconds, not {value:?}"))?;
                if step.abs() > MAX_PULSE_STEP {
                    return Err(format!("{name} {step} is past {MAX_PULSE_STEP} ns"));
                }
                Ok(Self::PpsStep(step))
            }
            Kind::PpsJitter => {
                let sigma = number()?;
                if !(0.0..=MAX_PULSE_JITTER).contains(&sigma) {
                    return Err(format!(
                        "{name} {sigma} is not a sigma of 0 to {MAX_PULSE_JITTER} ns"
                    ));
                }
                Ok(Self::PpsJitter(sigma))
            }
            Kind::PpsSawtooth => value.parse().map(Self::PpsSawtooth).map_err(|_| {
                format!(
                    "{name} takes whole nanoseconds, {} to {}, not {value:?}",
                    i8::MIN,
                    i8::MAX
                )
            }),
            Kind::PpsOff | Kind::PpsOn | Kind::GpsSilent | Kind::GpsBack if !value.is_empty() => {
                Err(format!("{name} takes nothing"))
            }
            Kind::PpsOff => Ok(Self::PpsOff),
            Kind::PpsOn => Ok(Self::PpsOn),
            Kind::GpsSilent => Ok(Self::GpsSilent),
            Kind::GpsBack => Ok(Self::GpsBack),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Fault;
    use super::Kind;
    use crate::names::Named;

    fn read(name: &str, value: &str) -> Result<Fault, String> {
        Fault::parse(Kind::from_name(name).expect(name), value)
    }

    #[test]
    fn each_fault_reads_with_its_value() {
        assert_eq!(read("ocxo-step", "1e-9"), Ok(Fault::OcxoStep(1e-9)));
        assert_eq!(
            read("ocxo-step", " -2.5e-10 "),
            Ok(Fault::OcxoStep(-2.5e-10))
        );
        assert_eq!(read("pps-step", "-250"), Ok(Fault::PpsStep(-250)));
        assert_eq!(read("pps-off", ""), Ok(Fault::PpsOff));
        assert_eq!(read("pps-on", " "), Ok(Fault::PpsOn));
        assert_eq!(read("pps-jitter", "20"), Ok(Fault::PpsJitter(20.0)));
        assert_eq!(read("pps-jitter", "0"), Ok(Fault::PpsJitter(0.0)));
        assert_eq!(read("pps-sawtooth", "-12"), Ok(Fault::PpsSawtooth(-12)));
        assert_eq!(read("pps-sawtooth", " 127 "), Ok(Fault::PpsSawtooth(127)));
        assert_eq!(read("pps-sawtooth", "-128"), Ok(Fault::PpsSawtooth(-128)));
        assert_eq!(read("gps-silent", ""), Ok(Fault::GpsSilent));
        assert_eq!(read("gps-back", ""), Ok(Fault::GpsBack));
    }

    /// Each fault's kind is the one its name reads as.
    #[test]
    fn each_fault_is_its_names_kind() {
        let faults = [
            Fault::OcxoStep(0.0),
            Fault::PpsStep(0),
            Fault::PpsOff,
            Fault::PpsOn,
            Fault::PpsJitter(0.0),
            Fault::PpsSawtooth(0),
            Fault::GpsSilent,
            Fault::GpsBack,
        ];
        assert_eq!(
            faults.map(|fault| Kind::from_name(fault.kind().name())),
            faults.map(|fault| Some(fault.kind()))
        );
    }

    #[test]
    fn a_value_missing_absurd_or_extra_is_refused() {
        for (name, value) in [
            ("ocxo-step", ""),
            ("ocxo-step", "fast"),
            ("ocxo-step", "NaN"),
            ("ocxo-step", "inf"),
            ("ocxo-step", "2e-6"),
            ("ocxo-step", "-1.5e-6"),
            ("ocxo-step", "1e-9 2e-9"),
            ("pps-step", ""),
            ("pps-step", "1.5"),
            ("pps-step", "1000000000"),
            ("pps-step", "-1000000000"),
            ("pps-off", "1"),
            ("pps-on", "now"),
            ("pps-jitter", ""),
            ("pps-jitter", "-1"),
            ("pps-jitter", "2e6"),
            ("pps-sawtooth", ""),
            ("pps-sawtooth", "1.5"),
            ("pps-sawtooth", "128"),
            ("pps-sawtooth", "-129"),
            ("pps-sawtooth", "12 13"),
            ("gps-silent", "1"),
            ("gps-back", "now"),
        ] {
            assert!(read(name, value).is_err(), "{name} {value:?}");
        }
    }
}
