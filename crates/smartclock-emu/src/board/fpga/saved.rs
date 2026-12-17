//! The FPGA's snapshot (`board/snapshot.rs`): a hand model's state,
//! the design it runs checked against the board file's, not restored.
//! The LCA model's does not save yet.

use mc683xx_cpu32::state::StateError;
use serde::Deserialize;
use serde::Serialize;

use super::super::clock::Tick;
use super::super::time::Cycles;
use super::Design;
use super::Fpga;
use super::HP58503A;
use super::Lines;
use super::UNMODELED;
use super::Z3805A;
use super::Z3817A;
use super::done_bits;
use super::fpga;
use super::interpolator::Interpolator;
use super::interpolator::Trims;
use super::length_count;
use super::logic::Logic;
use super::logic::Model;
use super::pack;
use super::z3805a::Z3805a;
use super::z3817a::Z3817a;

/// The model whose state does not save yet.
pub(crate) const LCA_MODEL: &str = "the LCA model";

/// A hand model's logic, as saved.
#[derive(Debug, Serialize, Deserialize)]
enum Hand {
    Z3805a(Z3805a),
    Z3817a(Z3817a),
}

/// The FPGA's state, as saved: `Fpga`'s, but what only the LCA model
/// sets.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Saved {
    /// The design's name, which the restoring part's must be.
    design: String,
    lines: Lines,
    /// The configuration's bits, packed, the first highest (`pack`),
    /// and how many.
    bits: Vec<u8>,
    bit_count: usize,
    length_count: Option<usize>,
    configured: bool,
    done_fell: Option<Cycles>,
    readback: Option<usize>,
    logic: Option<Hand>,
    unreported: Option<Tick>,
    interpolator: Interpolator,
    trims: Trims,
}

impl Design {
    /// Its name, as board files give it.
    fn name(self) -> &'static str {
        match self {
            Self::Z3805a => Z3805A,
            Self::Hp58503a => HP58503A,
            Self::Z3817a => Z3817A,
            Self::Unmodeled => UNMODELED,
            Self::Lca { .. } => fpga::LCA,
        }
    }
}

impl Fpga {
    /// Its state, unless it runs the LCA model.
    pub(crate) fn save(&self) -> Result<Saved, StateError> {
        if self.runs_netlist() {
            return Err(StateError::unsupported(LCA_MODEL));
        }
        let logic = match &self.logic {
            None => None,
            Some(Logic::Z3805a(design)) => Some(Hand::Z3805a(*design)),
            Some(Logic::Z3817a(design)) => Some(Hand::Z3817a(*design)),
            Some(Logic::Lca(_)) => return Err(StateError::unsupported(LCA_MODEL)),
        };
        Ok(Saved {
            design: self.design.name().to_owned(),
            lines: self.lines,
            bits: pack(&self.bits),
            bit_count: self.bits.len(),
            length_count: self.length_count,
            configured: self.configured,
            done_fell: self.done_fell,
            readback: self.readback,
            logic,
            unreported: self.unreported,
            interpolator: self.interpolator,
            trims: self.trims,
        })
    }

    /// The part `saved` holds, running this one's design: refused if it
    /// runs another, or the LCA model, or if no run could have saved it.
    pub(crate) fn restored(&self, saved: Saved) -> Result<Self, StateError> {
        if self.runs_netlist() {
            return Err(StateError::unsupported(LCA_MODEL));
        }
        let design = self.design.name();
        if saved.design != design {
            return Err(StateError::mismatch(format!(
                "an FPGA running {}, not {design}",
                saved.design
            )));
        }
        let bits = unpack(&saved.bits, saved.bit_count)
            .ok_or_else(|| StateError::invalid("the FPGA's configuration bits"))?;
        if saved.length_count != length_count(&bits) {
            return Err(StateError::invalid("the FPGA's length count"));
        }
        let logic = match (saved.logic, self.model()) {
            (None, _) => None,
            (Some(Hand::Z3805a(design)), Some(Model::Z3805a)) => Some(Logic::Z3805a(design)),
            (Some(Hand::Z3817a(design)), Some(Model::Z3817a)) => Some(Logic::Z3817a(design)),
            (Some(_), _) => {
                return Err(StateError::invalid(format!(
                    "logic that is not {design}'s model"
                )));
            }
        };
        let configured = saved
            .length_count
            .is_some_and(|length| bits.len() >= done_bits(length));
        if saved.configured && !configured {
            return Err(StateError::invalid("an FPGA configured before DONE"));
        }
        if !saved.configured && (logic.is_some() || saved.readback.is_some()) {
            return Err(StateError::invalid(
                "an unconfigured FPGA's logic or readback",
            ));
        }
        Ok(Self {
            design: self.design,
            netlist: None,
            configured_as: None,
            refused: false,
            lines: saved.lines,
            bits,
            length_count: saved.length_count,
            configured: saved.configured,
            done_fell: saved.done_fell,
            readback: saved.readback,
            logic,
            unreported: saved.unreported,
            interpolator: saved.interpolator,
            trims: saved.trims,
        })
    }
}

/// The first `count` bits `packed` holds (`pack`), if it holds that
/// many and no more.
fn unpack(packed: &[u8], count: usize) -> Option<Vec<bool>> {
    let bits: Vec<bool> = packed
        .iter()
        .flat_map(|byte| (0..u8::BITS).rev().map(move |bit| byte >> bit & 1 != 0))
        .collect();
    let (kept, past) = bits.split_at_checked(count)?;
    (packed.len() == count.div_ceil(u8::BITS as usize) && !past.contains(&true))
        .then(|| kept.to_vec())
}
