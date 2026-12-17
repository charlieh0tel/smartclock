//! The faults a script injects (docs/emulator.md, "The faults"): what
//! goes wrong outside the firmware, each given with its value by an
//! `event` step, as a control is given by its name: the oscillator's
//! frequency stepped.

use crate::names::Named;

/// The largest oscillator frequency step a fault takes, either way:
/// three times the EFC's whole range, 6.25e-13 a count over 524288
/// counts either side of its middle (docs/emulator.md, "The
/// oscillator"); a step past it is no OCXO's.
pub(crate) const MAX_FREQUENCY_STEP: f64 = 1e-6;

/// A fault, as a script's `event` step gives it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Fault {
    /// The oscillator's frequency stepped by this fractional frequency,
    /// from now on, summed with the steps before.
    OcxoStep(f64),
}

/// A fault's kind: its name, without its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// `Fault::OcxoStep`.
    OcxoStep,
}

impl Named for Kind {
    /// The kinds, each with the name a script gives it.
    const NAMES: &'static [(Self, &'static str)] = &[(Self::OcxoStep, "ocxo-step")];
}

impl Fault {
    /// Its kind.
    pub(crate) fn kind(self) -> Kind {
        match self {
            Self::OcxoStep(_) => Kind::OcxoStep,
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
    }

    /// Each fault's kind is the one its name reads as.
    #[test]
    fn each_fault_is_its_names_kind() {
        let faults = [Fault::OcxoStep(0.0)];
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
        ] {
            assert!(read(name, value).is_err(), "{name} {value:?}");
        }
    }
}
