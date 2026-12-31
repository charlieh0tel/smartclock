//! The bitstreams the LCA model knows, and the netlists it runs for
//! them (docs/emulator/fpga-codegen.md, "The board file names the LCA,
//! and the configuration picks the netlist"): each of the repository's
//! `.bit` files (outputs.md, "The FPGA bitstreams") by its name, the
//! SHA-256 of its configuration as the part takes it, the bits to DONE,
//! and its netlist as tools/fpga/lcanet.py writes it, where there is
//! one.  The part's configuration picks the netlist by that hash, not
//! by anything the board file says; a board file may assert the name.
//!
//! The hash is of the bits to DONE because the part keeps no more: a
//! `.bit` runs a few bytes past DONE, which the firmware sends after it
//! (fpga.rs).  The test below holds each hash to its `.bit`, and each
//! netlist's `bitstream` line, the whole `.bit`'s SHA-256, to the same
//! file.
//!
//! A run may give a netlist of its own instead, with the `.bit` it was
//! written from (`Given`, `--fpga-netlist`): then that configuration
//! alone picks it, and every other is refused.

use std::sync::LazyLock;

use sha2::Digest;
use sha2::Sha256;
use thiserror::Error;

use super::done_bits;
use super::executed::unwired;
use super::lca::Netlist;
use super::length_count;
use super::pack;
use super::pins::ACLK_ALONE;
use super::pins::ACLK_Z3815A;
use super::pins::TEN_MHZ_ALONE;
use super::pins::Wiring;

/// A SHA-256, as its bytes.
type Hash = [u8; 32];

/// A bitstream the LCA model knows.
#[derive(Debug)]
struct Bitstream {
    /// Its name, `third_party/firmware/images/fpga/NAME.bit`'s.
    name: &'static str,
    /// The SHA-256 of its configuration's bits to DONE, as the part
    /// packs them, the first bit highest, hex.
    configuration: &'static str,
    /// Its netlist, lcanet.py's text, if the model has one.
    netlist: Option<&'static str>,
    /// How the board wires its design's own pins, if it does yet.
    wiring: Option<&'static Wiring>,
}

/// Every bitstream of the repository's.
const BITSTREAMS: [Bitstream; 6] = [
    Bitstream {
        name: "z3805a",
        configuration: "fba734d0040d7e82a171551f6a6cc3a3f99210bdba9450236092e26ed039d2aa",
        netlist: Some(include_str!("z3805a.netlist")),
        wiring: Some(&TEN_MHZ_ALONE),
    },
    Bitstream {
        name: "58503a-z3801a",
        configuration: "557a91b91e7856e899d3996ecf84af7bcde82c3cd83b6788e47aff1ccbeaf754",
        netlist: Some(include_str!("58503a-z3801a.netlist")),
        wiring: Some(&TEN_MHZ_ALONE),
    },
    Bitstream {
        name: "58503b",
        configuration: "851e60168d49249fab918c1752ef97d2644e1883c9d1781765770d88f8b6d838",
        netlist: Some(include_str!("58503b.netlist")),
        wiring: Some(&TEN_MHZ_ALONE),
    },
    Bitstream {
        name: "z3815a",
        configuration: "42e5d782d1d1ae468d7669b0ccf6be430f45cbe33f794b673548d3bc4cc3f6f5",
        netlist: Some(include_str!("z3815a.netlist")),
        wiring: Some(&ACLK_Z3815A),
    },
    Bitstream {
        name: "z3816a",
        configuration: "f8c6e3e3e2190d69ec0172bcff8201a186384ccb068bf7c535234cc8e3cc8c20",
        netlist: Some(include_str!("z3816a.netlist")),
        wiring: Some(&ACLK_ALONE),
    },
    // the board's LCA model takes the internal 1 PPS on P83 and the
    // interval on P81 (pins.rs), where the Z3817A's design has P78 and
    // no interval, and drives no P84: its board runs the hand model
    Bitstream {
        name: "z3817a",
        configuration: "392000dc3b202015b5feb3f98782ee5b10ec1f60d8ec593ce66bba4c42fb7c10",
        netlist: Some(include_str!("z3817a.netlist")),
        wiring: None,
    },
];

/// Each bitstream's netlist parsed, at its first use, by `BITSTREAMS`'
/// index.  The netlists are the repository's, which the tests parse:
/// one that does not parse is a build's fault, not a run's.
static NETLISTS: LazyLock<Vec<Option<Netlist>>> = LazyLock::new(|| {
    BITSTREAMS
        .iter()
        .map(|bitstream| {
            bitstream.netlist.map(|text| {
                Netlist::parse(text)
                    .unwrap_or_else(|error| panic!("{}'s netlist: {error}", bitstream.name))
            })
        })
        .collect()
});

/// A configuration the model has matched to a bitstream it knows.
#[derive(Debug, Clone, Copy)]
pub(super) struct Known {
    /// The bitstream's name.
    pub(super) name: &'static str,
    /// Its netlist, if the model has one.
    pub(super) netlist: Option<&'static Netlist>,
    /// How the board wires its design's own pins, if it does yet.
    pub(super) wiring: Option<&'static Wiring>,
}

/// The names of the bitstreams the model has a netlist for, which a
/// board file may assert.
pub(super) fn named() -> impl Iterator<Item = &'static str> {
    BITSTREAMS
        .iter()
        .filter(|bitstream| bitstream.netlist.is_some())
        .map(|bitstream| bitstream.name)
}

/// The bitstream whose configuration's bits to DONE are `bits`, the
/// first first, if the model knows it.
pub(super) fn configured(bits: &[bool]) -> Result<Known, String> {
    let hash: Hash = Sha256::digest(pack(bits)).into();
    let hex = hex(&hash);
    BITSTREAMS
        .iter()
        .zip(NETLISTS.iter())
        .find(|(bitstream, _)| bitstream.configuration == hex)
        .map(|(bitstream, netlist)| Known {
            name: bitstream.name,
            netlist: netlist.as_ref(),
            wiring: bitstream.wiring,
        })
        .ok_or(hex)
}

/// Why a netlist given by file cannot be run.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum GivenError {
    /// A netlist that does not parse, or has a block not modeled.
    #[error("{0}")]
    Netlist(String),
    /// A bitstream without a header, or shorter than its length count.
    #[error("the .bit beside it is no whole configuration")]
    NotABitstream,
    /// A netlist written from another bitstream.
    #[error(
        "the netlist is of the bitstream with SHA-256 {stated}, but the .bit beside it has {found}"
    )]
    OtherBitstream {
        /// The netlist's `bitstream` line.
        stated: String,
        /// The `.bit`'s.
        found: String,
    },
    /// A board whose own design the model has no wiring for.
    #[error("the board does not wire {0}.bit's design's clocks and held inputs yet")]
    NoWiring(&'static str),
    /// A pin the board wires that the netlist does not bond.
    #[error("the netlist bonds no I/O block to P{0}, which the board wires")]
    Unwired(u8),
    /// A clock's pin that is more than an input: fast-forward takes the
    /// clocks to come through their I/O blocks at once.
    #[error("the netlist's P{0}, a clock's, is not a plain input")]
    ClockPin(u8),
}

/// A netlist the run gives by file, `--fpga-netlist`, and the
/// configuration that picks it.
#[derive(Debug)]
pub(crate) struct Given {
    /// What the board calls it, as `Bitstream::name`.
    name: String,
    /// As `Bitstream::configuration`.
    configuration: String,
    netlist: Netlist,
    wiring: &'static Wiring,
}

impl Given {
    /// The netlist `text`, lcanet.py's, of the bitstream `bit`, called
    /// `name`, wired as the board's own design, `own`, is: the 10 MHz
    /// alone if the model does not know that one.  It lives as long as
    /// the program, as the built-in ones do: a run makes one, at its
    /// start.
    pub(crate) fn new(
        name: String,
        text: &str,
        bit: &[u8],
        own: &str,
    ) -> Result<&'static Self, GivenError> {
        let netlist =
            Netlist::parse(text).map_err(|error| GivenError::Netlist(error.to_string()))?;
        let found = hex(&Sha256::digest(bit));
        if netlist.bitstream() != found {
            return Err(GivenError::OtherBitstream {
                stated: netlist.bitstream().to_owned(),
                found,
            });
        }
        let bits = unpacked(bit);
        let configuration = length_count(&bits)
            .and_then(|length| bits.get(..done_bits(length)))
            .ok_or(GivenError::NotABitstream)?;
        let wiring = match BITSTREAMS.iter().find(|bitstream| bitstream.name == own) {
            Some(known) => known.wiring.ok_or(GivenError::NoWiring(known.name))?,
            None => &TEN_MHZ_ALONE,
        };
        if let Some(pin) = unwired(&netlist, wiring) {
            return Err(GivenError::Unwired(pin.0));
        }
        if let Some(clock) = wiring
            .clocks
            .iter()
            .find(|clock| !netlist.plain_input(clock.pin))
        {
            return Err(GivenError::ClockPin(clock.pin.0));
        }
        Ok(Box::leak(Box::new(Self {
            name,
            configuration: hex(&Sha256::digest(pack(configuration))),
            netlist,
            wiring,
        })))
    }

    pub(super) fn name(&self) -> &str {
        &self.name
    }

    /// It, if the configuration's bits to DONE are `bits`, or else what
    /// they are: a bitstream's name the model knows, or their hash.
    pub(super) fn configured(&'static self, bits: &[bool]) -> Result<Known, String> {
        if hex(&Sha256::digest(pack(bits))) == self.configuration {
            return Ok(Known {
                name: &self.name,
                netlist: Some(&self.netlist),
                wiring: Some(self.wiring),
            });
        }
        Err(match configured(bits) {
            Ok(known) => format!("{}.bit's", known.name),
            Err(hash) => format!("one with SHA-256 {hash}"),
        })
    }
}

/// The bits of `bytes`, the first highest.
fn unpacked(bytes: &[u8]) -> Vec<bool> {
    bytes
        .iter()
        .flat_map(|byte| (0..u8::BITS).rev().map(move |bit| byte >> bit & 1 != 0))
        .collect()
}

/// `bytes` as lowercase hex.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use sha2::Digest;
    use sha2::Sha256;

    use super::super::executed::unwired;
    use super::BITSTREAMS;
    use super::Given;
    use super::GivenError;
    use super::NETLISTS;
    use super::configured;
    use super::hex;
    use super::unpacked;

    /// The repository's bitstreams.
    const BITSTREAM_DIRECTORY: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../third_party/firmware/images/fpga"
    );
    /// An XC3042's bits to DONE (fpga.rs): the 30828 of the length
    /// count and the start-up's, to the byte.
    const DONE_BITS: usize = 30832;

    /// Each hash is its `.bit`'s to DONE, picks that bitstream, and the
    /// netlist, where there is one, was decoded from that `.bit`.
    #[test]
    fn each_bitstream_is_picked_by_its_configuration() {
        for (bitstream, netlist) in BITSTREAMS.iter().zip(NETLISTS.iter()) {
            let file = std::fs::read(format!("{BITSTREAM_DIRECTORY}/{}.bit", bitstream.name))
                .expect("the bitstream");
            let known = configured(&unpacked(&file)[..DONE_BITS]).expect("known");
            assert_eq!(known.name, bitstream.name);
            assert_eq!(known.netlist.is_some(), bitstream.netlist.is_some());
            if let Some(netlist) = netlist {
                assert_eq!(
                    netlist.bitstream(),
                    hex(&Sha256::digest(&file)),
                    "{}",
                    bitstream.name
                );
            }
        }
    }

    /// Every netlist the board wires bonds every pin its wiring and the
    /// shared pins name.
    #[test]
    fn each_wired_netlist_bonds_its_pins() {
        for (bitstream, netlist) in BITSTREAMS.iter().zip(NETLISTS.iter()) {
            if let (Some(netlist), Some(wiring)) = (netlist, bitstream.wiring) {
                assert_eq!(unwired(netlist, wiring), None, "{}", bitstream.name);
            }
        }
    }

    #[test]
    fn noise_picks_none() {
        assert!(configured(&[true; DONE_BITS]).is_err());
    }

    /// The repository's bitstream `name` and its netlist.
    fn file(name: &str) -> (Vec<u8>, &'static str) {
        let bit =
            std::fs::read(format!("{BITSTREAM_DIRECTORY}/{name}.bit")).expect("the bitstream");
        let known = BITSTREAMS
            .iter()
            .find(|bitstream| bitstream.name == name)
            .expect("known");
        (bit, known.netlist.expect("a netlist"))
    }

    /// The netlist `text` of `bit`, given on a board whose design is
    /// `own`.
    fn given(text: &str, bit: &[u8], own: &str) -> Result<&'static Given, GivenError> {
        Given::new("given".to_owned(), text, bit, own)
    }

    /// A netlist given by file is picked by its own configuration, and
    /// by no other: one of the repository's is refused by its name.
    #[test]
    fn a_given_netlist_is_picked_by_its_configuration_alone() {
        let (bit, text) = file("z3805a");
        let given = given(text, &bit, "z3805a").expect("taken");
        let known = given
            .configured(&unpacked(&bit)[..DONE_BITS])
            .expect("its own");
        assert_eq!(known.name, "given");
        assert_eq!(
            known.netlist,
            configured(&unpacked(&bit)[..DONE_BITS])
                .expect("known")
                .netlist
        );
        let (other, _) = file("58503a-z3801a");
        let refused = given
            .configured(&unpacked(&other)[..DONE_BITS])
            .expect_err("another");
        assert_eq!(refused, "58503a-z3801a.bit's");
        let mut changed = unpacked(&bit);
        changed[DONE_BITS / 2] ^= true;
        assert!(given.configured(&changed[..DONE_BITS]).is_err());
    }

    /// A netlist of another bitstream, one that does not parse, a file
    /// that is no configuration, and a board or a netlist that cannot be
    /// wired are refused as the run starts.
    #[test]
    fn a_given_netlist_that_does_not_fit_is_refused() {
        let (bit, text) = file("z3805a");
        let (other, _) = file("58503a-z3801a");
        assert!(matches!(
            given(text, &other, "z3805a"),
            Err(GivenError::OtherBitstream { .. })
        ));
        assert!(matches!(
            given("clb", &bit, "z3805a"),
            Err(GivenError::Netlist(_))
        ));
        let stub = |bytes: &[u8]| format!("bitstream {}\n", hex(&Sha256::digest(bytes)));
        for short in [&bit[..100], &[0xff; 4000], &[]] {
            assert_eq!(
                given(&stub(short), short, "z3805a").err(),
                Some(GivenError::NotABitstream)
            );
        }
        assert_eq!(
            given(text, &bit, "z3817a").err(),
            Some(GivenError::NoWiring("z3817a"))
        );
        assert!(matches!(
            given(&stub(&bit), &bit, "z3805a"),
            Err(GivenError::Unwired(_))
        ));
        let clock = text
            .lines()
            .find(|line| line.starts_with("iob") && line.contains(" pin=P7 "))
            .expect("the clock's block");
        let driven = text.replace(clock, &clock.replace(" out=0 ", " out=1 "));
        assert_eq!(
            given(&driven, &bit, "z3805a").err(),
            Some(GivenError::ClockPin(7))
        );
    }
}
