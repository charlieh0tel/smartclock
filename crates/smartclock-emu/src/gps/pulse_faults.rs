//! What a script's faults do to the synthetic engine's 1 PPS
//! (docs/emulator.md, "The faults"): at the engine's pulse output, what
//! the firmware's 1 PPS input sees, after the engine has placed each
//! pulse as the firmware's own cable delay and pulse offset say.

use super::PICOSECONDS_PER_NANOSECOND;
use crate::fault::Fault;

/// The faults on the 1 PPS, as a power cycle carries them: none by
/// default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct PulseFaults {
    /// Every pulse's displacement, nanoseconds, later for a positive one.
    pub(crate) step: i64,
    /// Whether the pulses are stopped.
    pub(crate) absent: bool,
}

impl PulseFaults {
    /// `fault` applied: whether it is one of the 1 PPS's.
    pub(crate) fn apply(&mut self, fault: Fault) -> bool {
        match fault {
            Fault::PpsStep(step) => self.step = step,
            Fault::PpsOff => self.absent = true,
            Fault::PpsOn => self.absent = false,
            Fault::OcxoStep(_) => return false,
        }
        true
    }

    /// The next pulse's displacement, picoseconds, later for a positive
    /// one.
    pub(crate) fn displacement(&self) -> i128 {
        i128::from(self.step) * i128::from(PICOSECONDS_PER_NANOSECOND)
    }
}
