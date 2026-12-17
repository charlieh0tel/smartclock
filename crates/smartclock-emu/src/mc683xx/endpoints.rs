//! The board file's run-time endpoints and the serial lines the run
//! binds them to: `host`, `sci` and `gps` (`ports`), a character on
//! each framed as the line's far end frames it; `gps_pps`, the external
//! engine's 1 PPS; `alarm`, a level the board drives, reported.

use std::cell::Cell;

use mc683xx_board::time::PICOSECONDS_PER_SECOND;
use mc683xx_board::time::Span;
use mc683xx_board::time::Time;
use rfc2217::DataBits;
use rfc2217::Parity;
use rfc2217::PortSettings;
use rfc2217::StopBits;
use smartclock::types::Framing;

use crate::line::Line;

/// The run-time endpoints the board files name beside the ports': the
/// external engine's 1 PPS, which `--gps` wires in, and the 58503A's
/// alarm output.
pub(super) const GPS_PPS: &str = "gps_pps";
pub(super) const ALARM: &str = "alarm";

/// The alarm output's report, as the Unicorn board's (board/mod.rs).
pub(super) const ALARM_BANK: &str = "output";

/// A run-time endpoint bound to a serial line the command line serves.
#[derive(Debug)]
pub(super) struct Bound {
    /// The endpoint.
    pub(super) name: &'static str,
    /// The line, the board's end of it.
    pub(super) line: Line,
    /// How the line's far end frames a character.
    pub(super) framing: Framing,
    /// The receiver the endpoint drives, whose UART's settings the
    /// line reports, if the board file wires it to one.
    pub(super) receiver: Option<Port>,
    /// While the far end holds the line in break, when the break the
    /// board has been given so far ends.
    pub(super) held: Cell<Option<Time>>,
}

/// A part's port, as a board file's net names it, `duart.RxDB`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Port {
    /// The part: a peripheral's name, or the chip's.
    pub(super) part: String,
    /// The port.
    pub(super) port: String,
}

impl Port {
    /// `part.port` as a net names it.
    pub(super) fn parse(endpoint: &str) -> Option<Self> {
        let (part, port) = endpoint.split_once('.')?;
        Some(Self {
            part: part.to_owned(),
            port: port.to_owned(),
        })
    }
}

/// `byte` as a frame's bits on a line framed `framing`: its data bits,
/// then its parity bit if it has one (MC68681 3.1), as the stock
/// DUART's `Frame::Data` carries them.
pub(super) fn frame_bits(framing: Framing, byte: u8) -> u16 {
    let bits = framing.data_bits();
    let data = u16::from(byte) & ((1 << bits) - 1);
    match framing.odd_parity() {
        None => data,
        Some(odd) => data | u16::from((data.count_ones() % 2 == 1) != odd) << bits,
    }
}

/// A frame's data bits on a line framed `framing`, its parity bit left
/// off: the character the far end reads.
pub(super) fn frame_byte(framing: Framing, bits: u16) -> u8 {
    (bits & ((1 << framing.data_bits()) - 1)) as u8
}

/// How many data bits `settings` frame a character with.
fn data_bits(settings: PortSettings) -> u32 {
    match settings.data_bits {
        DataBits::Five => 5,
        DataBits::Six => 6,
        DataBits::Seven => 7,
        DataBits::Eight => 8,
    }
}

/// `byte` as a frame's bits at `settings`, as the UART that is at them
/// takes it: its data bits, then its parity bit if it has one, odd or
/// even as computed, or forced high (mark) or low (space) (MC68681 3.1;
/// MC68331UM 6.4.3.2).
pub(super) fn character_bits(settings: PortSettings, byte: u8) -> u16 {
    let bits = data_bits(settings);
    let data = u16::from(byte) & ((1 << bits) - 1);
    let odd_weight = data.count_ones() % 2 == 1;
    let parity = match settings.parity {
        Parity::None => return data,
        Parity::Odd => !odd_weight,
        Parity::Even => odd_weight,
        Parity::Mark => true,
        Parity::Space => false,
    };
    data | u16::from(parity) << bits
}

/// A frame's data bits at `settings`, its parity bit left off: the
/// character a far end at them reads.
pub(super) fn character_byte(settings: PortSettings, bits: u16) -> u8 {
    (bits & ((1 << data_bits(settings)) - 1)) as u8
}

/// How long a character takes on a line at `settings`: its start bit,
/// data bits, parity bit and stop bits, a stop bit and a half rounded
/// up to two.
pub(super) fn character_time(settings: PortSettings) -> Span {
    let parity = u32::from(settings.parity != Parity::None);
    let stop = match settings.stop_bits {
        StopBits::One => 1,
        StopBits::OnePointFive | StopBits::Two => 2,
    };
    let bits = u64::from(1 + data_bits(settings) + parity + stop);
    Span::from_picos(bits * PICOSECONDS_PER_SECOND / u64::from(settings.baud_rate.max(1)))
}
