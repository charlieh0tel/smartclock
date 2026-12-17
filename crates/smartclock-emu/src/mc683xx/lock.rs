//! What each board shows from outside when its loop locks to GPS, the
//! one definition a fast-forward to the lock ends on (docs/emulator.md,
//! "Fast-forward", "What locked is on each board").
//!
//! A board that wires its GPS Lock lamp shows the lamp; one that wires
//! none has its firmware's own flag read, the byte the lamp follows and
//! `:LED:GPSLock?` answers, from the image's `pll` (`names.tsv`) and the
//! field's offset in its types (`smartclock.h`): read, never written,
//! and nothing sent.  Either counts only `SETTLE` after a reset, the
//! power-on's among them, past the lamp test, which lights every lamp at
//! power-up, and past a flag left from before a warm restart.

use std::time::Duration;

use mc683xx_board::time::Span;
use mc683xx_board::time::Time;
use mc683xx_target::Address;
use mc683xx_target::FunctionCode;
use mc683xx_target::Size;

use super::powered::Live;
use crate::board::registry;
use crate::fast_forward::EXPECTED_SPEED;

/// How long after a reset an indication does not count: past the lamp
/// test, which ends within 4 s of one on every board with lamps
/// (`--indicators`; docs/emulator.md, "What locked is on each board"),
/// and short of any lock.
pub(super) const SETTLE: Span = Span::from_secs(10);

/// The lamp board's part name in the board files.
const LAMPS: &str = "lamps";
/// The GPS Lock lamp's name on it.
const GPS_LOCK: &str = "gps_lock";

/// What a board shows when its loop locks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Indication {
    /// A lamp lit: the indicator part's name, and the lamp's.
    Lamp {
        /// The part.
        part: &'static str,
        /// The lamp.
        name: &'static str,
    },
    /// The firmware's GPS Lock flag not 0, a byte of RAM at `address`.
    Flag {
        /// Where.
        address: u32,
    },
}

/// A board's lock, by its board file's `[board] name`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Definition {
    /// The board file's name.
    pub(super) board: &'static str,
    /// What shows it.
    pub(super) indication: Indication,
    /// The board time it is first seen at, from a power-up with the
    /// warm-up skipped and the synthetic engine's sky: what a run's
    /// clock is put early by (`fast_forward::set_back`), held to a run
    /// by each board's test (`fast_forward_tests.rs`).
    pub(super) expected: Duration,
    /// The board time it is first seen at from a cold oven, the board
    /// file's warm-up run, held alike; `None` where that run is too slow
    /// to measure, and `expected` stands in for it.
    pub(super) expected_cold: Option<Duration>,
    /// Board seconds a wall second a fast-forward is expected to reach
    /// on this board: `fast_forward::EXPECTED_SPEED` but where the board
    /// runs the LCA model, a rough figure from one host, a guess about
    /// any other (docs/emulator.md, "Fast-forward").
    pub(super) speed: f64,
}

/// The GPS Lock lamp on the lamp board.
const LAMP: Indication = Indication::Lamp {
    part: LAMPS,
    name: GPS_LOCK,
};

/// Every board's.
pub(super) const DEFINITIONS: [Definition; 8] = [
    Definition {
        board: "58503a",
        indication: LAMP,
        expected: Duration::from_secs(132),
        expected_cold: Some(Duration::from_secs(551)),
        speed: EXPECTED_SPEED,
    },
    Definition {
        board: "58503b",
        indication: LAMP,
        expected: Duration::from_secs(124),
        expected_cold: Some(Duration::from_secs(124)),
        speed: 1.5,
    },
    Definition {
        board: "z3801a",
        indication: LAMP,
        expected: Duration::from_secs(163),
        expected_cold: Some(Duration::from_secs(551)),
        speed: EXPECTED_SPEED,
    },
    Definition {
        board: "z3805a",
        indication: LAMP,
        expected: Duration::from_secs(163),
        expected_cold: Some(Duration::from_secs(551)),
        speed: EXPECTED_SPEED,
    },
    Definition {
        board: "z3805a-10103",
        indication: LAMP,
        expected: Duration::from_secs(115),
        expected_cold: Some(Duration::from_secs(116)),
        speed: EXPECTED_SPEED,
    },
    // `pll` 0x10286e, `led_gps_lock` +0x3ce
    Definition {
        board: "z3815a",
        indication: Indication::Flag {
            address: 0x0010_2c3c,
        },
        expected: Duration::from_secs(108),
        expected_cold: Some(Duration::from_secs(108)),
        speed: 0.4,
    },
    // `pll` 0x10282c, `led_gps_lock` +0x3c8
    Definition {
        board: "z3816a",
        indication: Indication::Flag {
            address: 0x0010_2bf4,
        },
        expected: Duration::from_secs(137),
        // The LCA model slows past its warm lock too far to run on to a
        // cold one.
        expected_cold: None,
        speed: 2.2,
    },
    // `pll` 0x10269a, `led_gps_lock` +0x3cd (z3817a-3752.md, "The lamps")
    Definition {
        board: "z3817a",
        indication: Indication::Flag {
            address: 0x0010_2a67,
        },
        expected: Duration::from_secs(385),
        expected_cold: Some(Duration::from_secs(853)),
        speed: EXPECTED_SPEED,
    },
];

/// The board named `board`'s, if it has one.
pub(super) fn definition(board: &str) -> Option<Definition> {
    DEFINITIONS
        .into_iter()
        .find(|definition| definition.board == board)
}

impl Indication {
    /// Whether `live` shows it now.
    pub(super) fn shown(self, live: &Live<'_>) -> bool {
        let board = live.board();
        match self {
            Self::Lamp { part, name } => registry::indicators(board, part, live.clocks().cycle)
                .is_some_and(|lamps| lamps.iter().any(|lamp| lamp.name == name && lamp.lit)),
            Self::Flag { address } => board
                .chip()
                .peek(Address(address), Size::Byte, FunctionCode::SupervisorData)
                .is_ok_and(|value| value != 0),
        }
    }
}

/// Whether the lock is shown on `live`, `reset` the board time of the
/// power-up's last reset.
pub(super) fn locked(indication: Indication, live: &Live<'_>, reset: Time) -> bool {
    live.now() >= reset + SETTLE && indication.shown(live)
}
