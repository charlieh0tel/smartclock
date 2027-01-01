//! Values a receiver reports, as types rather than strings.

use std::borrow::Cow;
use std::fmt;

use crate::error::is_state_refusal;
use serde::Deserialize;
use serde::Serialize;

/// Time figure of merit: how accurate the 1 PPS is.  Lower is better;
/// the receiver reports 1 through 9.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Tfom(u8);

/// Frequency figure of merit: how stable the 10 MHz is.  Lower is
/// better.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Ffom(u8);

/// A GPS satellite, identified by pseudo-random noise code, 1 to 32.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Prn(u8);

macro_rules! bounded_u8 {
    ($t:ty, $lo:expr, $hi:expr, $what:literal) => {
        impl $t {
            /// What a reply must be, for an error that says why it was
            /// refused.  Built from the bounds themselves, so the two
            /// cannot disagree.
            pub const EXPECTED: &'static str =
                concat!("a ", $what, " in ", stringify!($lo), "..=", stringify!($hi));

            /// Construct, rejecting values outside the documented range.
            pub fn new(value: u8) -> Option<Self> {
                ($lo..=$hi).contains(&value).then_some(Self(value))
            }

            /// The underlying value.
            pub fn get(self) -> u8 {
                self.0
            }
        }

        impl fmt::Display for $t {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.0)
            }
        }
    };
}

// Each TFOM step is a decade of time error, 0 being under a nanosecond
// and 9 over a tenth of a second (097-59551-02 5-24).  The 58503A and
// 59551A use only 9 down to 3, which is a fact about those models and
// not about the field, so the bound is the field's.
bounded_u8!(Tfom, 0, 9, "time figure of merit");
// FFOM is defined over 0 to 3 alone: stabilized, stabilizing, unlocked,
// and one more (097-59551-02 5-23).
bounded_u8!(Ffom, 0, 3, "frequency figure of merit");
bounded_u8!(Prn, 1, 32, "PRN");

/// Oscillator electronic frequency control, as a percentage of its
/// range.  Drift toward either rail is how an aging OCXO fails: once
/// the control voltage saturates the receiver can no longer discipline
/// it, which the hardware register reports as bits 6 and 7.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct EfcPercent(f64);

impl EfcPercent {
    /// Construct, rejecting values outside the documented -100 to +100.
    pub fn new(percent: f64) -> Option<Self> {
        (-100.0..=100.0).contains(&percent).then_some(Self(percent))
    }

    /// The percentage.
    pub fn percent(self) -> f64 {
        self.0
    }

    /// How much of the control range is used, 0.0 at center and 1.0 at
    /// either rail.  This, not the signed percentage, is what says how
    /// close the oscillator is to being untunable.
    pub fn range_used(self) -> f64 {
        self.0.abs() / 100.0
    }

    /// The percentage the receiver would report for a raw EFC value.
    ///
    /// `:DIAGnostic:ROSCillator:EFControl:ABSolute?` returns that value
    /// and it is 20 bits wide: 713392 gives 36.0687, exactly what
    /// `:RELative?` returned at the same moment.  `:RELative?` is
    /// documented, range -100 to +100 percent (097-59551-02 5-22,
    /// 097-z3801-01 4-5); `:ABSolute?` is not, and the scale relating
    /// them was found by sweeping the receiver.
    ///
    /// The converter behind it is not 20 bits.  On the Z3801A it is a
    /// 16-bit AD569 whose low-order bits are dithered to interpolate
    /// the remaining four, which Tom Van Baak traced with a scope at
    /// <http://www.leapsecond.com/pages/z3801a-efc/>.  The arithmetic
    /// here is unaffected, but "20-bit DAC" would be wrong.
    pub fn from_raw(value: u32) -> Option<Self> {
        Self::new(f64::from(value) / f64::from(Self::FULL_SCALE) * 200.0 - 100.0)
    }
}

impl EfcPercent {
    /// The span of the raw EFC value.  Twenty bits.
    pub const FULL_SCALE: u32 = 1 << 20;
}

impl fmt::Display for EfcPercent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:+.1}%", self.0)
    }
}

/// Which mode the disciplining loop is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SmartClockMode {
    /// Locked, to GPS or to an external 1 PPS: `:SYNChronization:STATe?`
    /// does not say which.
    Locked,
    /// Recovering from holdover.
    Recovery,
    /// In holdover, manually or otherwise.
    Holdover,
    /// Waiting for conditions that allow recovery.
    Waiting,
    /// Powering up, before the first lock.
    PowerUp,
    /// Diagnostic or temporary start-up mode.
    Other,
}

impl SmartClockMode {
    /// Parse the word `:SYNChronization:STATe?` returns.
    pub fn parse(word: &str) -> Option<Self> {
        match word.trim().to_ascii_uppercase().as_str() {
            "LOCK" => Some(Self::Locked),
            "REC" => Some(Self::Recovery),
            "HOLD" => Some(Self::Holdover),
            "WAIT" => Some(Self::Waiting),
            "POW" => Some(Self::PowerUp),
            "OTH" => Some(Self::Other),
            _ => None,
        }
    }
}

/// Why the receiver has not left holdover.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HoldoverWaitReason {
    /// An internal hardware fault.
    Hardware,
    /// No satellites.
    Gps,
    /// The interval between GPS and internal 1 PPS exceeds the limit.
    Limit,
    /// Not waiting.
    None,
}

impl fmt::Display for SmartClockMode {
    /// Words for an operator, not variant names.  Printing these with
    /// `{:?}` put Rust identifiers in front of whoever is diagnosing a
    /// receiver, and would have changed silently under a rename.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Locked => "locked",
            Self::Recovery => "recovering from holdover",
            Self::Holdover => "in holdover",
            Self::Waiting => "waiting to recover",
            Self::PowerUp => "powering up",
            Self::Other => "other",
        };
        f.write_str(text)
    }
}

impl fmt::Display for HoldoverWaitReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Hardware => "a hardware fault",
            Self::Gps => "no satellites",
            Self::Limit => "the interval exceeds the recovery limit",
            Self::None => "nothing; not waiting",
        };
        f.write_str(text)
    }
}

impl HoldoverWaitReason {
    /// Parse the word `:SYNChronization:HOLDover:WAITing?` returns.
    pub fn parse(word: &str) -> Option<Self> {
        match word.trim().to_ascii_uppercase().as_str() {
            "HARD" | "HARDWARE" => Some(Self::Hardware),
            "GPS" => Some(Self::Gps),
            "LIM" | "LIMIT" => Some(Self::Limit),
            "NONE" => Some(Self::None),
            _ => None,
        }
    }
}

/// The common half of a status register: wrapping and unwrapping the
/// raw value, the names of the bits set, and an accessor for each bit
/// that has one.
///
/// Every register is named bit by bit because one stored as a bare
/// integer is unreadable without the manual open beside it, and the bit
/// table belongs with the receiver rather than copied into whatever
/// happens to be displaying it.
macro_rules! status_register {
    (
        $t:ty {
            $(
                $bit:literal => $name:literal $({
                    $(#[$doc:meta])*
                    $accessor:ident
                })?,
            )*
        }
    ) => {
        impl $t {
            /// Every named bit with its position, in register order.
            const NAMES: &[(u16, &'static str)] = &[$(($bit, $name)),*];

            /// Wrap a raw register value.
            pub fn from_bits(bits: u16) -> Self {
                Self(bits)
            }

            /// The raw register value.
            pub fn bits(self) -> u16 {
                self.0
            }

            /// The names of the bits set, for recording or display.
            pub fn named_bits(self) -> Vec<&'static str> {
                Self::NAMES
                    .iter()
                    .filter(|(bit, _)| self.0 & (1 << bit) != 0)
                    .map(|(_, name)| *name)
                    .collect()
            }

            /// Every bit set, by name, or by number where it has none, so
            /// that nothing set is left out.
            pub fn set_bits(self) -> Vec<Cow<'static, str>> {
                (0..u16::BITS as u16)
                    .filter(|bit| self.0 & (1 << bit) != 0)
                    .map(|bit| {
                        Self::NAMES
                            .iter()
                            .find(|(named, _)| *named == bit)
                            .map_or_else(|| unnamed_bit(bit), |(_, name)| Cow::Borrowed(*name))
                    })
                    .collect()
            }

            $($(
                $(#[$doc])*
                pub fn $accessor(self) -> bool {
                    self.0 & (1 << $bit) != 0
                }
            )?)*
        }
    };
}

/// How a set bit without a name is shown.
fn unnamed_bit(bit: u16) -> Cow<'static, str> {
    Cow::Owned(format!("bit {bit} set"))
}

/// Bits of `:STATus:OPERation:HARDware:CONDition?`.
///
/// Bits 6 and 7 are the ones that matter for an aging oscillator: they
/// say the control voltage has reached, or nearly reached, the end of
/// its range.
///
/// Not declared with `status_register!`: which supply a bit reports
/// depends on the model, so its faults are read with the model, from
/// `HARDWARE_FAULTS` and the model's own bits (`model_hardware_faults`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HardwareCondition(u16);

/// One fault the hardware condition register reports.  A supply is
/// named as the firmware's health monitor names it; a set bit the
/// receiver's model does not name is [`HardwareFault::Unnamed`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HardwareFault {
    /// The power-up or requested self-test failed.
    SelfTest,
    /// The +15 V supply.
    Supply15VPositive,
    /// The -15 V supply.
    Supply15VNegative,
    /// The +5 V supply.
    Supply5V,
    /// The oven supply.
    OvenSupply,
    /// A Z3801A's or Z3805A's secondary oven voltage.
    SecondaryOven,
    /// The 12A supply of a Z3815A.
    Supply12APositive,
    /// The -12A supply of a Z3815A.
    Supply12ANegative,
    /// The 12B supply of a Z3816A or Z3817A.
    Supply12BPositive,
    /// The -12B supply of a Z3816A or Z3817A.
    Supply12BNegative,
    /// The 12C supply of a Z3815A or Z3816A.
    Supply12CPositive,
    /// The -12C supply of a Z3815A or Z3816A.
    Supply12CNegative,
    /// The -12E supply of a Z3815A.
    Supply12ENegative,
    /// The oscillator is close to untunable.
    EfcNearFullScale,
    /// The oscillator can no longer be disciplined.
    EfcFullScale,
    /// The GPS receiver's 1 PPS.
    Gps1PpsFailure,
    /// The GPS receiver.
    GpsFailure,
    /// A time interval measurement.
    TimeIntervalFailed,
    /// A write to the EEPROM.
    EepromWriteFailed,
    /// The internal reference.
    InternalReferenceFailure,
    /// A set bit, numbered from 0, that the receiver's model does not
    /// name, or that only some models name when the model is unknown.
    Unnamed(u16),
}

/// A bit of the hardware condition register and the fault it reports.
type HardwareBit = (u16, HardwareFault);

/// The hardware condition bits every model names alike, in register
/// order (097-59551-02, Figure 5-1; 097-z3801-01, page 4-17).  Each
/// image's `status_conditions` table, which maps a condition to its
/// register and bit, agrees.
const HARDWARE_FAULTS: &[HardwareBit] = &[
    (0, HardwareFault::SelfTest),
    (3, HardwareFault::Supply5V),
    (4, HardwareFault::OvenSupply),
    (6, HardwareFault::EfcNearFullScale),
    (7, HardwareFault::EfcFullScale),
    (8, HardwareFault::Gps1PpsFailure),
    (9, HardwareFault::GpsFailure),
    (10, HardwareFault::TimeIntervalFailed),
    (11, HardwareFault::EepromWriteFailed),
    (12, HardwareFault::InternalReferenceFailure),
];

/// The 58503A's own bits (097-59551-02, Figure 5-1), and the 58503B's:
/// the 1.01.04 image's `status_conditions` (`0x3f666`) is the 3704's
/// (`0x2f516`).
const HP58503_HARDWARE: &[HardwareBit] = &[
    (1, HardwareFault::Supply15VPositive),
    (2, HardwareFault::Supply15VNegative),
];

/// The Z3801A's own bits (097-z3801-01, page 4-17), and the Z3805A's:
/// the 3543B image's `status_conditions` (`0x2f838`) is the Z3801A's
/// (`0x2e73e`), and the 1.01.03 image's (`0x30fcc`) sets bit 5 from its
/// "Secondary oven" channel (`hmon_channels`, `0x23648`).
const Z3801_HARDWARE: &[HardwareBit] = &[
    (1, HardwareFault::Supply15VPositive),
    (2, HardwareFault::Supply15VNegative),
    (5, HardwareFault::SecondaryOven),
];

/// The Z3809A prototype's own bits: its `ITAL_R_06` image's
/// `status_conditions` (`0x2e274`) is the Z3801A 3543's (`0x2e73e`),
/// byte for byte, and its `hmon_check_supplies` (`0x22bb2`) reports the
/// +15 V and -15 V supplies as the 3543's (`0x22c44`) does.  Not bit 5,
/// which nothing in the image sets (`docs/firmware/z3809a.md`, "The
/// hardware status bits").
const Z3809_HARDWARE: &[HardwareBit] = &[
    (1, HardwareFault::Supply15VPositive),
    (2, HardwareFault::Supply15VNegative),
];

/// The Z3815A's own bits, by the 4010 image's health monitor channels
/// (`hmon_channels`, `0x33c9c`) and the bits their conditions set
/// (`status_conditions`, `0x436a0`).
const Z3815_HARDWARE: &[HardwareBit] = &[
    (1, HardwareFault::Supply12CPositive),
    (2, HardwareFault::Supply12CNegative),
    (5, HardwareFault::Supply12ENegative),
    (13, HardwareFault::Supply12APositive),
    (14, HardwareFault::Supply12ANegative),
];

/// The Z3816A's own bits, as the Z3815A's (4001 image, `hmon_channels`
/// at `0x32596`, `status_conditions` at `0x3ef8e`).  Its -12D channel's
/// condition sets no bit.
const Z3816_HARDWARE: &[HardwareBit] = &[
    (1, HardwareFault::Supply12CPositive),
    (2, HardwareFault::Supply12CNegative),
    (13, HardwareFault::Supply12BPositive),
    (14, HardwareFault::Supply12BNegative),
];

/// The Z3817A's own bits (`docs/firmware/health-monitor.md`, "The
/// supplies").
const Z3817_HARDWARE: &[HardwareBit] = &[
    (1, HardwareFault::Supply15VPositive),
    (2, HardwareFault::Supply15VNegative),
    (13, HardwareFault::Supply12BPositive),
    (14, HardwareFault::Supply12BNegative),
];

/// The bits a model names its own way, by its `*IDN?` model, compared
/// without case.  A model not listed names only `HARDWARE_FAULTS`.
/// The 59551A shares the 58503A's manual (097-59551-02, Figure 5-1).
/// The 58540A, with no manual or image here, is not listed.
fn model_hardware_faults(model: &str) -> &'static [HardwareBit] {
    match model.to_ascii_uppercase().as_str() {
        "58503A" | "58503B" | "59551A" => HP58503_HARDWARE,
        "Z3801A" | "Z3805A" => Z3801_HARDWARE,
        "Z3809A" => Z3809_HARDWARE,
        "Z3815A" => Z3815_HARDWARE,
        "Z3816A" => Z3816_HARDWARE,
        "Z3817A" => Z3817_HARDWARE,
        _ => &[],
    }
}

impl HardwareCondition {
    /// Wrap a raw register value.
    pub fn from_bits(bits: u16) -> Self {
        Self(bits)
    }

    /// The raw register value.
    pub fn bits(self) -> u16 {
        self.0
    }

    /// Whether a receiver of `model` has no fault asserted.
    pub fn is_healthy(self, model: &str) -> bool {
        self.faults(model).next().is_none()
    }

    /// The faults asserted, in register order, as a receiver of `model`
    /// names its bits.  A set bit `model` does not name is
    /// [`HardwareFault::Unnamed`], so nothing set is left out.
    pub fn faults(self, model: &str) -> impl Iterator<Item = HardwareFault> {
        let own = model_hardware_faults(model);
        (0..u16::BITS as u16)
            .filter(move |bit| self.0 & (1 << bit) != 0)
            .map(move |bit| {
                HARDWARE_FAULTS
                    .iter()
                    .chain(own)
                    .find(|(named, _)| *named == bit)
                    .map_or(HardwareFault::Unnamed(bit), |(_, fault)| *fault)
            })
    }
}

impl HardwareFault {
    /// A short description for display.
    pub fn describe(self) -> Cow<'static, str> {
        Cow::Borrowed(match self {
            Self::Unnamed(bit) => return unnamed_bit(bit),
            Self::SelfTest => "selftest failure",
            Self::Supply15VPositive => "+15V supply out of tolerance",
            Self::Supply15VNegative => "-15V supply out of tolerance",
            Self::Supply5V => "+5V supply out of tolerance",
            Self::OvenSupply => "oven supply out of tolerance",
            Self::SecondaryOven => "secondary oven voltage out of tolerance",
            Self::Supply12APositive => "12A supply out of tolerance",
            Self::Supply12ANegative => "-12A supply out of tolerance",
            Self::Supply12BPositive => "12B supply out of tolerance",
            Self::Supply12BNegative => "-12B supply out of tolerance",
            Self::Supply12CPositive => "12C supply out of tolerance",
            Self::Supply12CNegative => "-12C supply out of tolerance",
            Self::Supply12ENegative => "-12E supply out of tolerance",
            Self::EfcNearFullScale => "EFC near full scale",
            Self::EfcFullScale => "EFC at full scale",
            Self::Gps1PpsFailure => "GPS 1 PPS failure",
            Self::GpsFailure => "GPS failure",
            Self::TimeIntervalFailed => "time interval measurement failed",
            Self::EepromWriteFailed => "EEPROM write failed",
            Self::InternalReferenceFailure => "internal reference failure",
        })
    }
}

/// Bits of `:STATus:OPERation:HOLDover:CONDition?`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldoverCondition(u16);

status_register!(HoldoverCondition {
    0 => "holding" {
        /// Bit 0: in holdover.
        holding
    },
    1 => "waiting to recover" {
        /// Bit 1: waiting to recover.
        waiting_to_recover
    },
    2 => "recovering" {
        /// Bit 2: recovering.
        recovering
    },
    3 => "exceeding the duration threshold" {
        /// Bit 3: holdover has run past its duration threshold.
        exceeding_threshold
    },
});

/// Bits of `:STATus:OPERation:CONDition?`.
///
/// Mostly summaries of the subgroup registers, which are read directly
/// and so say nothing new here.  The four that are not -- locked,
/// position hold, reference valid and log almost full -- exist nowhere
/// else.  097-59551-02 5-38.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationCondition(u16);

status_register!(OperationCondition {
    0 => "powerup summary",
    1 => "locked to GPS" {
        /// Bit 1: locked to GPS.
        locked
    },
    2 => "holdover summary",
    3 => "position hold" {
        /// Bit 3: holding a surveyed position rather than surveying.
        position_hold
    },
    4 => "1 PPS reference valid" {
        /// Bit 4: the GPS 1 PPS is fit to discipline against.
        reference_valid
    },
    5 => "hardware summary",
    6 => "diagnostic log almost full" {
        /// Bit 6: the diagnostic log is near the point where it stops
        /// recording.  Entries are lost quietly once it is full, so this is
        /// the only warning that the receiver's own history is about to
        /// stop being written.
        log_almost_full
    },
});

/// Bits of `:STATus:OPERation:POWerup:CONDition?`.
///
/// All three are cleared at powerup and set as the receiver comes up,
/// so the register doubles as a record of how far through its startup
/// it got -- and, for a unit that has been power cycled without anyone
/// watching, of whether it ever finished.  097-59551-02 5-39.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerupCondition(u16);

status_register!(PowerupCondition {
    0 => "first satellite tracked" {
        /// Bit 0: a satellite has been tracked since powerup.
        first_satellite_tracked
    },
    1 => "oscillator oven warm" {
        /// Bit 1: the oscillator oven has warmed up.
        ///
        /// The nearest thing the receiver offers to oven telemetry beyond
        /// the current draw: a warm oven that goes cold again says the
        /// oven, not the crystal, is the fault.
        oven_warm
    },
    2 => "date and time valid" {
        /// Bit 2: the date and time were set at the first lock after
        /// powerup.
        date_time_valid
    },
});

/// How the receiver last started, by the newest restart entry in its
/// diagnostic log.
///
/// The loop task logs `Power on`, or `System preset` when it starts into
/// the defaults, on a cold start and `Re-boot` on a warm one, every
/// image alike (`pllp_task`,
/// `third_party/firmware/rewritten/58503a-3704/pllp.c` 552-570).  The
/// entries' stamps are not in order across a restart, so the newest is
/// the highest entry, not the latest stamp.
///
/// A warm start leaves Position Hold and the power-up flags clear until
/// a cold start (`docs/firmware/restart.md`, "The status registers
/// after a warm start"), so after one a clear bit says nothing:
/// [`LastStart::flag`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LastStart {
    /// A start that did not restore the preserved region, such as a
    /// power-up or an external reset: the status bits are raised again
    /// as the receiver comes up.
    Cold,
    /// A start that restored it, after a watchdog, halt-monitor or
    /// loss-of-clock reset.
    Warm,
}

impl LastStart {
    /// The diagnostic log messages a cold start writes.
    pub const COLD_MESSAGES: [&'static str; 2] = ["Power on", "System preset"];
    /// The diagnostic log message a warm start writes.
    pub const WARM_MESSAGE: &'static str = "Re-boot";
    /// Every restart message, cold then warm.
    pub const MESSAGES: [&'static str; 3] = [
        Self::COLD_MESSAGES[0],
        Self::COLD_MESSAGES[1],
        Self::WARM_MESSAGE,
    ];

    /// The start a diagnostic log message records, if it records one.
    pub fn of_message(message: &str) -> Option<Self> {
        if Self::COLD_MESSAGES.contains(&message) {
            Some(Self::Cold)
        } else if message == Self::WARM_MESSAGE {
            Some(Self::Warm)
        } else {
            None
        }
    }

    /// The newest start among log messages given newest first.
    pub fn newest<'a>(newest_first: impl IntoIterator<Item = &'a str>) -> Option<Self> {
        newest_first.into_iter().find_map(Self::of_message)
    }

    /// A flag the firmware raises only on a transition and does not
    /// raise again after a warm start: a set bit is believed, and a
    /// clear one is unknown, `None`, while the last start on record is
    /// warm.
    pub fn flag(last_start: Option<Self>, bit: bool) -> Option<bool> {
        (bit || last_start != Some(Self::Warm)).then_some(bit)
    }
}

/// The model whose clear Position Hold bit never says that it is not
/// holding: it starts in position hold and refuses every command out of
/// it, but raises the bit only for a stored position to hold, or at the
/// end of a survey, which it cannot run (`docs/firmware/z3817a-3752.md`,
/// "Position hold").
const ALWAYS_HOLDS: &str = "Z3817A";

impl OperationCondition {
    /// Whether a receiver of `model` is in position hold; `None` where a
    /// clear bit does not say, on a model that always holds or after a
    /// warm start ([`LastStart::flag`]).
    pub fn position_held(self, model: &str, last_start: Option<LastStart>) -> Option<bool> {
        if model.eq_ignore_ascii_case(ALWAYS_HOLDS) {
            return self.position_hold().then_some(true);
        }
        LastStart::flag(last_start, self.position_hold())
    }
}

/// Bits of `:STATus:QUEStionable:CONDition?` and its event register.
///
/// Two bits, and they are nothing alike.  Bit 1 is whatever the user
/// last set with `:STATus:QUEStionable:CONDition:USER`, which is the
/// only bit in the whole status tree a user can drive directly and
/// carries no information we did not put there.
///
/// Bit 0 is the reason this type exists.  Time Reset says the receiver
/// stepped its own clock because its time disagreed with the
/// satellites, which 097-59551-02 5-40 notes "could occur after an
/// extensive holdover period".  It is event-only -- there is no
/// corresponding condition, so it appears in the event register or
/// nowhere -- and it marks the one thing that invalidates every
/// interval measurement taken across it.  A frequency reference that
/// silently steps its own time and does not say so is the failure this
/// whole log exists to be able to rule out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionableStatus(u16);

status_register!(QuestionableStatus {
    0 => "time reset to match the satellites" {
        /// Bit 0: the receiver stepped its clock to match the satellites.
        ///
        /// Event-only, so this is never true of a condition register read.
        time_reset
    },
    1 => "user reported" {
        /// Bit 1: the bit a user set for themselves.
        user_reported
    },
});

/// Bits of the standard event register, which `*ESR?` reads and clears:
/// 097-59551-02's Command Error Event Register (5-40 and 5-51), and
/// 097-z3801-01's Standard Event Register (4-14), which has no bit 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandardEvent(u16);

status_register!(StandardEvent {
    2 => "query error",
    3 => "hardware/firmware error",
    4 => "semantic error",
    5 => "syntactic error",
    7 => "power cycled",
});

/// Bits of the alarm condition register, which `*STB?` reads.
///
/// The receiver's own summary of which status groups have something
/// latched, and the thing behind the front-panel lamp: the LED is lit
/// when this register `AND`ed with the alarm enable register (`*SRE`) is
/// non-zero.  097-59551-02 5-44, figure 5-2.
///
/// Worth having because it is **real time and non-destructive**.  Every
/// other route to "has something been latched" is an event register,
/// and reading one of those clears it -- which clears this, which puts
/// the lamp out.  This is the one read that leaves the alarm alone, so
/// it is how the daemon watches without taking the operator's
/// indicator away from them.
///
/// What it costs is granularity: it names the group, not the bit.  For
/// the questionable group that distinction does not exist, since it
/// holds only Time Reset and the user-reported bit -- so while nothing
/// sets the user bit, this register alone says whether the receiver has
/// stepped its own clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlarmCondition(u16);

status_register!(AlarmCondition {
    3 => "questionable" {
        /// Bit 3: something is latched in the questionable group.
        ///
        /// Which, while nothing sets the user-reported bit, means the
        /// receiver reset its time to match the satellites.
        questionable
    },
    5 => "command error" {
        /// Bit 5: a command error.  Ours, usually.
        command_error
    },
    6 => "alarm" {
        /// Bit 6: at least one reason to alarm.
        master
    },
    7 => "operation" {
        /// Bit 7: something is latched in the operation group.
        operation
    },
});

impl AlarmCondition {
    /// Whether anything is latched at all.
    pub fn is_clear(self) -> bool {
        self.0 == 0
    }
}

/// Which vertical datum a height is referenced to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Datum {
    /// Height above the GPS ellipsoid.
    Ellipsoid,
    /// Height above mean sea level.
    MeanSeaLevel,
}

impl fmt::Display for Datum {
    /// Prints as the receiver's own status screen labels it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ellipsoid => write!(f, "GPS"),
            Self::MeanSeaLevel => write!(f, "MSL"),
        }
    }
}

/// An antenna position.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Position {
    /// Degrees north, negative for south.
    pub latitude: f64,
    /// Degrees east, negative for west.
    pub longitude: f64,
    /// Height in meters.
    pub height: f64,
    /// What the height is referenced to.  The 58503A reports mean sea
    /// level, the 58503B the ellipsoid.
    pub datum: Datum,
}

/// One satellite in the status screen's table.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SatelliteInfo {
    /// Which satellite.
    pub prn: Prn,
    /// Above the horizon, absent while acquiring.
    pub elevation: Option<Degrees>,
    /// Clockwise from north, absent while acquiring.
    pub azimuth: Option<Degrees>,
    /// Signal strength as the screen reports it.
    pub signal: Option<SignalStrength>,
    /// Whether the receiver is using this satellite.  Taken from which
    /// column group the row sits in, not from the asterisk: a satellite
    /// can be untracked without the receiver attempting it.
    pub tracked: bool,
    /// Whether the receiver is attempting to acquire it, shown as a
    /// leading asterisk.  Only meaningful when not tracked.
    pub acquiring: bool,
}

/// Whether a leap second is coming, and which way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LeapPending {
    /// No adjustment pending.
    None,
    /// A second will be inserted.
    Positive,
    /// A second will be removed.
    Negative,
}

/// A time quantity in seconds, as every receiver reply expresses them.
///
/// Wrapped because the same field is read in three scales depending on
/// what it is: the 1 PPS interval is natural in nanoseconds, holdover
/// uncertainty in microseconds, holdover duration in seconds.  Callers
/// that hand-multiply by `1e9` and `1e6` get it wrong eventually.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct Seconds(f64);

impl Seconds {
    /// Wrap a count of seconds.
    pub fn new(seconds: f64) -> Self {
        Self(seconds)
    }

    /// As seconds.
    pub fn as_secs(self) -> f64 {
        self.0
    }

    /// As milliseconds.
    pub fn as_millis(self) -> f64 {
        self.0 * 1e3
    }

    /// As microseconds.
    pub fn as_micros(self) -> f64 {
        self.0 * 1e6
    }

    /// As nanoseconds.
    pub fn as_nanos(self) -> f64 {
        self.0 * 1e9
    }
}

impl fmt::Display for Seconds {
    /// Print in whichever scale keeps the number readable, which is how
    /// the receiver's own status screen renders these.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let magnitude = self.0.abs();
        if magnitude == 0.0 {
            write!(f, "0 s")
        } else if magnitude < 1e-6 {
            write!(f, "{:.1} ns", self.as_nanos())
        } else if magnitude < 1e-3 {
            write!(f, "{:.1} us", self.as_micros())
        } else if magnitude < 1.0 {
            write!(f, "{:.1} ms", self.as_millis())
        } else {
            write!(f, "{:.1} s", self.0)
        }
    }
}

/// How long holdover has run, and whether it is running now.
///
/// The receiver returns both from one query, and the pair means
/// different things depending on the flag: elapsed so far while the
/// flag is set, the length of the last holdover while it is clear.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HoldoverDuration {
    /// Time in holdover.
    pub elapsed: Seconds,
    /// Whether the receiver is in holdover now.
    pub active: bool,
}

impl HoldoverDuration {
    /// Build from the value and flag the receiver returns.
    pub fn new(elapsed: Seconds, active: bool) -> Self {
        Self { elapsed, active }
    }
}

/// Which of a Z3817A's two time reference inputs it has selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimeReference {
    /// TIMEREF1.
    One,
    /// TIMEREF2.
    Two,
}

impl TimeReference {
    /// The input's number, as its connector is labeled and the
    /// receiver reports it.
    pub fn number(self) -> u8 {
        match self {
            Self::One => 1,
            Self::Two => 2,
        }
    }
}

/// The pulse a Z3817A expects on its reference input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReferencePulse {
    /// One pulse per second.
    PerSecond,
    /// One pulse per two seconds, PP2S.
    PerTwoSeconds,
}

impl ReferencePulse {
    /// Seconds between pulses.
    pub fn period_seconds(self) -> u8 {
        match self {
            Self::PerSecond => 1,
            Self::PerTwoSeconds => 2,
        }
    }
}

/// A Z3817A's time reference, from `:DIAGnostic:REFerence:STATus?`.
///
/// The Z3817A can take its time from a pulse and records fed to one of
/// two inputs; this says which, and what is arriving.  The reply,
/// `+r,+m,e,g,p`, is in no manual: its fields were read from the 3752
/// firmware's handler and confirmed on a bench unit, which answered
/// `+2,+1,1,0,1` fed a VALID record and 1 PPS alone, and `+2,+1,1,1,1`
/// fed the GPS records too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceStatus {
    /// The input selected.
    pub input: TimeReference,
    /// The pulse expected on it.
    pub pulse: ReferencePulse,
    /// Whether the external VALID record is valid.
    pub valid_record: bool,
    /// Whether the GPS record is valid.
    pub gps_record: bool,
    /// Whether the reference pulse is arriving.
    pub pulse_alive: bool,
}

/// A time of day as the receiver reports it.
///
/// `second` may be 60: the receiver represents a positive leap second
/// that way, so this cannot be a `jiff::civil::Time`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TimeOfDay {
    /// Hour, 0 to 23.
    pub hour: u8,
    /// Minute, 0 to 59.
    pub minute: u8,
    /// Second, 0 to 60.
    pub second: u8,
}

impl TimeOfDay {
    /// Construct, rejecting anything outside the receiver's range.
    pub fn new(hour: u8, minute: u8, second: u8) -> Option<Self> {
        (hour < 24 && minute < 60 && second <= 60).then_some(Self {
            hour,
            minute,
            second,
        })
    }

    /// Whether this is the leap second itself.
    pub fn is_leap_second(self) -> bool {
        self.second == 60
    }
}

impl fmt::Display for TimeOfDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }
}

/// An offset from UTC, as `:PTIMe:TZONe` expresses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct UtcOffset {
    /// Whole hours, signed.
    pub hours: i8,
    /// Minutes, signed the same way as the hours.
    pub minutes: i8,
}

impl UtcOffset {
    /// Wrap an hours and minutes pair.
    pub fn new(hours: i8, minutes: i8) -> Self {
        Self { hours, minutes }
    }

    /// Whether this is UTC itself.
    pub fn is_utc(self) -> bool {
        self.hours == 0 && self.minutes == 0
    }
}

impl fmt::Display for UtcOffset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.hours < 0 || self.minutes < 0 {
            '-'
        } else {
            '+'
        };
        write!(
            f,
            "{sign}{:02}:{:02}",
            self.hours.unsigned_abs(),
            self.minutes.unsigned_abs()
        )
    }
}

/// SCPI's "Queue overflow".
const QUEUE_OVERFLOW: i32 = -350;

/// An entry from the receiver's error queue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorEntry {
    /// SCPI error code.  Negative codes are standard, positive ones are
    /// device specific, and zero means the queue is empty.
    pub code: i32,
    /// The quoted description.
    pub message: String,
}

impl ErrorEntry {
    /// Whether this entry means "no error".
    pub fn is_empty(&self) -> bool {
        self.code == 0
    }

    /// Whether this is the marker a full queue leaves in its last slot,
    /// having discarded the most recent errors (097-59551-02 5-31).
    /// How many were discarded is not recorded anywhere.
    pub fn is_overflow(&self) -> bool {
        self.code == QUEUE_OVERFLOW
    }

    /// Whether the receiver declined because of its current state
    /// rather than because the command was wrong.
    pub fn is_state_refusal(&self) -> bool {
        is_state_refusal(self.code)
    }
}

/// An angle in whole degrees, as the satellite table reports them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Degrees(i16);

impl Degrees {
    /// Wrap an angle.
    pub fn new(degrees: i16) -> Self {
        Self(degrees)
    }

    /// The angle.
    pub fn get(self) -> i16 {
        self.0
    }
}

impl fmt::Display for Degrees {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} deg", self.0)
    }
}

/// Signal strength as the status screen reports it.
///
/// Deliberately opaque.  Firmware 3704-C heads this column `SS` over
/// roughly 28 to 114 while the manuals head it `C/N` over roughly 36 to
/// 49, and neither documents a unit.  Treating it as a bare number
/// invites comparing values that are not on the same scale, so it is
/// only ever compared with others from the same receiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SignalStrength(i16);

impl SignalStrength {
    /// Wrap a reading.
    pub fn new(value: i16) -> Self {
        Self(value)
    }

    /// The raw number, in whatever units this firmware uses.
    pub fn raw(self) -> i16 {
        self.0
    }
}

impl fmt::Display for SignalStrength {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A serial line rate these tools can open a port at.
///
/// An enum rather than a number because opening at an unsupported rate
/// does not fail loudly -- it just produces garbage, which looks like a
/// dead receiver.
///
/// `097-59551-02` 5-80 says the 58503A accepts 1200, 2400, 9600 and
/// 19200, and 19200 is measured to be its ceiling.  The rest are here
/// so a receiver moved to one can still be reached to move it back: a
/// rate we cannot open is a receiver we cannot reach with anything,
/// including `:SYSTem:COMMunicate:SERial1:PRESet`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum BaudRate {
    /// 1200 baud.
    B1200,
    /// 2400 baud.
    B2400,
    /// 4800 baud.  Not a rate the 58503A's manual lists.
    B4800,
    /// 9600 baud, the factory default.
    #[default]
    B9600,
    /// 19200 baud, the fastest the 58503A's manual lists.
    B19200,
    /// 38400 baud.  The 58503A answers `:SYSTem:COMMunicate:SERial1:BAUD
    /// 38400` with no error and keeps its old rate, so a receiver is only
    /// here if something else put it here.
    B38400,
    /// 57600 baud.  As above.
    B57600,
    /// 115200 baud.  As above.
    B115200,
}

impl BaudRate {
    /// Every rate a port can be opened at, slowest first, which is the
    /// order to sweep when a receiver's rate is unknown.
    pub const ALL: [BaudRate; 8] = [
        Self::B1200,
        Self::B2400,
        Self::B4800,
        Self::B9600,
        Self::B19200,
        Self::B38400,
        Self::B57600,
        Self::B115200,
    ];

    /// Recognize a rate, rejecting any these tools cannot open.
    pub fn new(rate: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|b| b.get() == rate)
    }

    /// The rate in bits per second.
    pub fn get(self) -> u32 {
        match self {
            Self::B1200 => 1200,
            Self::B2400 => 2400,
            Self::B4800 => 4800,
            Self::B9600 => 9600,
            Self::B19200 => 19200,
            Self::B38400 => 38400,
            Self::B57600 => 57600,
            Self::B115200 => 115_200,
        }
    }

    /// Roughly how long `bytes` take on the wire at this rate, at the
    /// receiver's 8N1 framing of ten bits per byte.
    ///
    /// This is what makes the poll tiers a budget rather than a
    /// preference: the status screen is about 1.8 KB, close to a second
    /// at 19200.
    pub fn wire_time(self, bytes: u32) -> std::time::Duration {
        std::time::Duration::from_secs_f64(f64::from(bytes) * 10.0 / f64::from(self.get()))
    }
}

impl fmt::Display for BaudRate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.get())
    }
}

/// How each character is framed on the serial line.
///
/// The 58503A's framing is settable and this project never sets it;
/// the Z3801A's is fixed at seven data bits, odd parity, one stop bit
/// (`097-z3801-01` 1-8: "Parity: Odd, Data Bits: 7/char"; 2-10: the
/// port "has a fixed configuration").  Opened at the wrong framing a
/// port does not fail, it exchanges garbage, so the setting is named
/// rather than guessed.  Eight data bits with even parity is no
/// receiver's own: `smartclock-cli passthrough`'s relay and an Oncore
/// emulator board's bootloader speak it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Framing {
    /// Eight data bits, no parity, one stop bit.
    #[default]
    EightNone,
    /// Seven data bits, odd parity, one stop bit: the Z3801A's.
    SevenOdd,
    /// Eight data bits, even parity, one stop bit.
    EightEven,
}

impl Framing {
    /// Every framing a port can be opened with.
    pub const ALL: [Framing; 3] = [Self::EightNone, Self::SevenOdd, Self::EightEven];

    /// Recognize a framing by its usual name, `8N1`, `7O1` or `8E1`, in
    /// either case.
    pub fn new(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|f| f.to_string().eq_ignore_ascii_case(name))
    }

    /// Data bits per character.
    pub fn data_bits(self) -> u8 {
        match self {
            Self::EightNone | Self::EightEven => 8,
            Self::SevenOdd => 7,
        }
    }

    /// Stop bits per character.
    pub fn stop_bits(self) -> u8 {
        match self {
            Self::EightNone | Self::SevenOdd | Self::EightEven => 1,
        }
    }

    /// Bits a character takes on the line: a start bit, its data bits,
    /// its parity bit if any, and its stop bits.
    pub fn character_bits(self) -> u8 {
        1 + self.data_bits() + u8::from(self.odd_parity().is_some()) + self.stop_bits()
    }

    /// Whether a parity bit is sent, and which.
    pub fn odd_parity(self) -> Option<bool> {
        match self {
            Self::EightNone => None,
            Self::SevenOdd => Some(true),
            Self::EightEven => Some(false),
        }
    }
}

/// A framing name that is not one a port can be opened with.
#[derive(Debug, thiserror::Error)]
#[error("{0} is not a framing these tools can open (8N1, 7O1, 8E1)")]
pub struct UnknownFraming(String);

impl std::str::FromStr for Framing {
    type Err = UnknownFraming;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Self::new(name).ok_or_else(|| UnknownFraming(name.to_owned()))
    }
}

impl fmt::Display for Framing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::EightNone => "8N1",
            Self::SevenOdd => "7O1",
            Self::EightEven => "8E1",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::BaudRate;
    use super::Ffom;
    use super::Framing;
    use super::HARDWARE_FAULTS;
    use super::HardwareCondition;
    use super::HardwareFault;
    use super::HoldoverWaitReason;
    use super::Seconds;
    use super::SmartClockMode;
    use super::Tfom;
    use super::TimeOfDay;
    use super::UtcOffset;
    use super::model_hardware_faults;

    /// Every model whose hardware bits differ, and the 58503A's.
    const MODELS: [&str; 8] = [
        "58503A", "58503B", "Z3801A", "Z3805A", "Z3809A", "Z3815A", "Z3816A", "Z3817A",
    ];

    #[test]
    fn a_framing_is_known_by_its_usual_name_in_either_case() {
        assert_eq!(Framing::new("7o1"), Some(Framing::SevenOdd));
        assert_eq!(Framing::new("8N1"), Some(Framing::EightNone));
        assert_eq!(Framing::new("8e1"), Some(Framing::EightEven));
        assert_eq!(Framing::new("7E1"), None);
        assert!(
            "7E1"
                .parse::<Framing>()
                .is_err_and(|e| e.to_string().contains("8N1, 7O1, 8E1")),
            "the refusal names what is accepted"
        );
        for framing in Framing::ALL {
            assert_eq!(Framing::new(&framing.to_string()), Some(framing));
        }
        let bits = Framing::ALL.map(Framing::character_bits);
        assert_eq!(bits, [10, 10, 11], "8N1, 7O1, 8E1");
    }

    #[test]
    fn a_figure_of_merit_says_the_range_it_accepts() {
        assert_eq!(Tfom::EXPECTED, "a time figure of merit in 0..=9");
        assert_eq!(Ffom::EXPECTED, "a frequency figure of merit in 0..=3");
        assert!(Ffom::new(3).is_some() && Ffom::new(4).is_none());
        assert!(Tfom::new(0).is_some() && Tfom::new(10).is_none());
    }

    #[test]
    fn a_time_quantity_picks_a_readable_scale() {
        assert_eq!(Seconds::new(-4.1e-9).to_string(), "-4.1 ns");
        assert_eq!(Seconds::new(432e-6).to_string(), "432.0 us");
        assert_eq!(Seconds::new(1.5e-3).to_string(), "1.5 ms");
        assert_eq!(Seconds::new(86400.0).to_string(), "86400.0 s");
        assert_eq!(Seconds::new(0.0).to_string(), "0 s");
    }

    #[test]
    fn scale_conversions_agree() {
        let value = Seconds::new(1e-6);
        assert!((value.as_nanos() - 1000.0).abs() < 1e-9);
        assert!((value.as_micros() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn a_rate_is_recognized_only_if_a_port_can_be_opened_at_it() {
        assert_eq!(BaudRate::new(19200), Some(BaudRate::B19200));
        assert_eq!(BaudRate::new(9600), Some(BaudRate::B9600));
        // Above what the 58503A's manual lists, and openable anyway: a
        // receiver moved to one of these has to remain reachable, or
        // it cannot even be told to move back.
        assert_eq!(BaudRate::new(4800), Some(BaudRate::B4800));
        assert_eq!(BaudRate::new(38400), Some(BaudRate::B38400));
        assert_eq!(BaudRate::new(57600), Some(BaudRate::B57600));
        assert_eq!(BaudRate::new(115200), Some(BaudRate::B115200));
        assert_eq!(BaudRate::new(0), None);
        assert_eq!(BaudRate::default(), BaudRate::B9600);
        // Slowest first, so a sweep of an unknown receiver starts where
        // a misconfigured one most often is.
        assert!(BaudRate::ALL.windows(2).all(|w| w[0].get() < w[1].get()));
    }

    #[test]
    fn wire_time_makes_the_poll_budget_concrete() {
        // The status screen is about 1.8 KB, which is most of a second
        // at 19200 and why it cannot share the one-second tier.
        let screen = BaudRate::B19200.wire_time(1800);
        assert!(screen.as_secs_f64() > 0.9, "{screen:?}");
        assert!(screen.as_secs_f64() < 1.0, "{screen:?}");
        // The same screen at the factory default is twice as bad again.
        assert!(BaudRate::B9600.wire_time(1800).as_secs_f64() > 1.8);
    }

    #[test]
    fn a_leap_second_is_representable_but_a_bad_time_is_not() {
        assert!(TimeOfDay::new(23, 59, 60).expect("leap").is_leap_second());
        assert!(TimeOfDay::new(24, 0, 0).is_none());
        assert!(TimeOfDay::new(0, 60, 0).is_none());
        assert!(TimeOfDay::new(0, 0, 61).is_none());
    }

    #[test]
    fn an_offset_prints_with_one_sign_for_the_pair() {
        assert_eq!(UtcOffset::new(0, 0).to_string(), "+00:00");
        assert_eq!(UtcOffset::new(-8, 0).to_string(), "-08:00");
        assert_eq!(UtcOffset::new(5, 30).to_string(), "+05:30");
        assert!(UtcOffset::default().is_utc());
    }
    #[test]
    fn an_operator_reads_words_not_variant_names() {
        // These go in front of whoever is diagnosing a receiver, so
        // they are sentences rather than Rust identifiers -- and a
        // rename must not change them silently.
        assert_eq!(SmartClockMode::Locked.to_string(), "locked");
        assert_eq!(SmartClockMode::Holdover.to_string(), "in holdover");
        assert_eq!(SmartClockMode::PowerUp.to_string(), "powering up");
        assert_eq!(HoldoverWaitReason::Gps.to_string(), "no satellites");
        assert_eq!(
            HoldoverWaitReason::Limit.to_string(),
            "the interval exceeds the recovery limit"
        );
        assert_eq!(HoldoverWaitReason::None.to_string(), "nothing; not waiting");
    }

    #[test]
    fn each_model_names_each_hardware_bit_once() {
        for model in MODELS {
            let own = model_hardware_faults(model);
            for (bit, fault) in HARDWARE_FAULTS.iter().chain(own) {
                let alone = HardwareCondition::from_bits(1 << bit);
                assert_eq!(
                    alone.faults(model).collect::<Vec<_>>(),
                    vec![*fault],
                    "{model} bit {bit}"
                );
                assert!(!alone.is_healthy(model), "{model} bit {bit}");
            }
        }
    }

    #[test]
    fn a_supply_bit_is_read_as_the_models_own_supply() {
        let faults = |model, bits| {
            HardwareCondition::from_bits(bits)
                .faults(model)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            faults("58503A", 0b110),
            [
                HardwareFault::Supply15VPositive,
                HardwareFault::Supply15VNegative
            ]
        );
        assert_eq!(
            faults("Z3815A", 0b110),
            [
                HardwareFault::Supply12CPositive,
                HardwareFault::Supply12CNegative
            ]
        );
        assert_eq!(
            faults("z3816a", 1 << 13 | 1 << 14),
            [
                HardwareFault::Supply12BPositive,
                HardwareFault::Supply12BNegative
            ]
        );
        assert_eq!(
            faults("Z3815A", 1 << 5 | 1 << 13),
            [
                HardwareFault::Supply12ENegative,
                HardwareFault::Supply12APositive
            ]
        );
        assert_eq!(faults("Z3805A", 1 << 5), [HardwareFault::SecondaryOven]);
        assert_eq!(
            faults("Z3809A", 0b110),
            [
                HardwareFault::Supply15VPositive,
                HardwareFault::Supply15VNegative
            ]
        );
    }

    #[test]
    fn a_bit_the_model_does_not_name_is_a_fault_by_its_number() {
        for model in ["58503A", "58503B", "Z3809A", "Z3816A", "Z3817A"] {
            let condition = HardwareCondition::from_bits(1 << 5);
            assert!(!condition.is_healthy(model), "{model} bit 5");
            assert_eq!(
                condition.faults(model).collect::<Vec<_>>(),
                [HardwareFault::Unnamed(5)],
                "{model} bit 5"
            );
        }
        assert!(!HardwareCondition::from_bits(1 << 13).is_healthy("58503A"));
        let condition = HardwareCondition::from_bits(1 << 15 | 1 << 13);
        assert_eq!(
            condition
                .faults("Z3815A")
                .map(HardwareFault::describe)
                .collect::<Vec<_>>(),
            ["12A supply out of tolerance", "bit 15 set"]
        );
    }

    #[test]
    fn a_model_it_does_not_know_names_only_the_shared_bits() {
        for model in ["", "Z3899A", "58540A"] {
            let shared = HardwareCondition::from_bits(1 << 6);
            assert_eq!(
                shared.faults(model).collect::<Vec<_>>(),
                [HardwareFault::EfcNearFullScale],
                "{model:?}"
            );
            let own = HardwareCondition::from_bits(1 << 1);
            assert!(!own.is_healthy(model), "{model:?}");
            assert_eq!(
                own.faults(model)
                    .map(HardwareFault::describe)
                    .collect::<Vec<_>>(),
                ["bit 1 set"],
                "{model:?}"
            );
        }
    }

    #[test]
    fn the_58503as_kin_read_as_a_58503a() {
        for model in ["58503B", "59551A"] {
            for bits in 0..=u16::MAX {
                let condition = HardwareCondition::from_bits(bits);
                assert!(
                    condition.faults(model).eq(condition.faults("58503A")),
                    "{model} {bits:#06x}"
                );
            }
        }
    }

    #[test]
    fn every_set_bit_is_a_fault() {
        for model in MODELS.into_iter().chain([""]) {
            for bit in 0..u16::BITS {
                let condition = HardwareCondition::from_bits(1 << bit);
                assert_eq!(condition.faults(model).count(), 1, "{model:?} bit {bit}");
            }
        }
    }
}

#[cfg(test)]
mod efc_tests {
    use super::EfcPercent;

    #[test]
    fn the_raw_value_converts_to_the_percentage_the_receiver_reports() {
        // Read from a 58503A moments apart: ABSolute? gave 713392 and
        // RELative? gave +3.60687E+001.
        let converted = EfcPercent::from_raw(713392).expect("in range");
        assert!(
            (converted.percent() - 36.0687).abs() < 1e-4,
            "got {converted}"
        );
    }

    #[test]
    fn the_ends_and_the_middle_land_where_they_should() {
        assert_eq!(EfcPercent::from_raw(0).expect("low").percent(), -100.0);
        assert_eq!(EfcPercent::from_raw(1 << 19).expect("mid").percent(), 0.0);
        // One below full scale, since 2^20 itself would exceed +100.
        let high = EfcPercent::from_raw((1 << 20) - 1).expect("high");
        assert!(high.percent() < 100.0 && high.percent() > 99.999);
    }
}

#[cfg(test)]
mod last_start_tests {
    use super::LastStart;

    #[test]
    fn a_set_bit_is_believed_whatever_the_log_says() {
        for last_start in [None, Some(LastStart::Cold), Some(LastStart::Warm)] {
            assert_eq!(LastStart::flag(last_start, true), Some(true));
        }
    }

    #[test]
    fn a_clear_bit_is_clear_unless_the_last_start_was_warm() {
        assert_eq!(LastStart::flag(None, false), Some(false));
        assert_eq!(LastStart::flag(Some(LastStart::Cold), false), Some(false));
        assert_eq!(LastStart::flag(Some(LastStart::Warm), false), None);
    }

    #[test]
    fn the_newest_restart_in_the_log_decides() {
        // The Z3801A 3543's log on the emulator after a reset and then a
        // power cycle, newest first.  The power-on's stamp is older than
        // the re-boot's, which is why order and not stamp decides.
        let after_warm = [
            "GPS lock started",
            "Re-boot",
            "GPS lock started",
            "Power on",
        ];
        assert_eq!(LastStart::newest(after_warm), Some(LastStart::Warm));
        let after_cold = [
            "GPS lock started",
            "Power on",
            "GPS lock started",
            "Re-boot",
        ];
        assert_eq!(LastStart::newest(after_cold), Some(LastStart::Cold));
        assert_eq!(
            LastStart::newest(["System preset", "Re-boot"]),
            Some(LastStart::Cold)
        );
        assert_eq!(LastStart::newest(["Log cleared", "GPS lock started"]), None);
    }

    #[test]
    fn a_cold_start_after_a_warm_one_makes_a_clear_bit_clear_again() {
        let warm = LastStart::newest(["Re-boot", "Power on"]);
        assert_eq!(LastStart::flag(warm, false), None);
        let cold = LastStart::newest(["Power on", "Re-boot", "Power on"]);
        assert_eq!(LastStart::flag(cold, false), Some(false));
    }
}
