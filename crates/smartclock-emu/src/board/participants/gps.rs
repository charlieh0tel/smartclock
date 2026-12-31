//! The synthetic GPS engine on the board's nets.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use mc683xx_board::Board;
use mc683xx_board::peripheral::Drive;
use mc683xx_board::peripheral::Peripheral;
use mc683xx_board::registry::Context;
use mc683xx_board::registry::ParameterError;
use mc683xx_board::registry::PortSpec;
use mc683xx_board::signal::Kind;
use mc683xx_board::signal::Serial;
use mc683xx_board::signal::Signal;
use mc683xx_board::time::Moment;
use mc683xx_board::time::Span;
use mc683xx_board::time::Time;
use mc683xx_cpu32::Frequency;
use mc683xx_cpu32::state::StateError;
use mc683xx_mc68331::Mc68331;
use mc683xx_modules::qsm::sci::Frame;

use smartclock_gps::engine::Options;
use smartclock_gps::engine::saved::CONFIGURATION_58503A;
use smartclock_gps::engine::saved::SavedConfiguration;
use smartclock_gps::units::Seconds;

use super::invalid;
use crate::board::parameters::oncore::ANTENNA;
use crate::board::parameters::oncore::ENGINE;
use crate::board::parameters::oncore::HEIGHT;
use crate::board::parameters::oncore::HORIZONTAL_NOISE;
use crate::board::parameters::oncore::LATITUDE;
use crate::board::parameters::oncore::LEAP_SECONDS;
use crate::board::parameters::oncore::LONGITUDE;
use crate::board::parameters::oncore::PPS_ABSENT;
use crate::board::parameters::oncore::PPS_JITTER;
use crate::board::parameters::oncore::PPS_JITTER_DRAWS;
use crate::board::parameters::oncore::PPS_SAWTOOTH;
use crate::board::parameters::oncore::PPS_STEP;
use crate::board::parameters::oncore::PROTOCOL;
use crate::board::parameters::oncore::RUN_SECOND;
use crate::board::parameters::oncore::SILENT;
use crate::board::parameters::oncore::START;
use crate::board::parameters::oncore::TAP;
use crate::board::parameters::oncore::VERTICAL_NOISE;
use crate::board::snapshot;
use crate::board::system_clock::board_cycles;
use crate::board::system_clock::board_time;
use crate::fault::Fault;
use crate::fault::MAX_PULSE_JITTER;
use crate::fault::MAX_PULSE_STEP;
use crate::gps::Config as GpsConfig;
use crate::gps::ENGINES;
use crate::gps::Engine;
use crate::gps::GPS_LESS_UTC;
use crate::gps::Port;
use crate::gps::Pulse;
use crate::gps::engine::EngineError;
use crate::gps::engine::Synthetic;
use crate::gps::engine::state::State as EngineState;
use crate::gps::position_noise::PositionNoise;
use crate::gps::pulse_faults::PulseFaults;
use crate::gps::range;
use crate::gps::range::RangeError;
use crate::gps::scenario::ChangeError;
use crate::gps::scenario::GpsChange;
use crate::gps::sky;
use crate::gps::sky::FIRMWARE_DEFAULT;
use crate::line::Line;
use crate::ports::GPS;
use crate::script::Injected;

/// The VP Oncore's 1 PPS: high for 200 ms from each second's start
/// (VP Oncore Engineering Notes, 6, "1 PPS Signal Definition").
pub(crate) const PPS_HIGH: Span = Span::from_millis(200);
/// The VP Oncore's line, 9600 baud in its binary format (VP Oncore
/// Engineering Notes: "At 9600 baud, the user can insert up to about
/// 1K of data per second"), ten bits a frame as the DUART's model
/// times a character (duart.rs, `FRAME_BITS`).  A GT-74's is the same,
/// 8N1 at 9600 baud, as the images set channel A up for it
/// (docs/firmware/z3805a-1.01.03.md, "The GPS engine").
const BAUD: u64 = 9600;
const FRAME_BITS: u32 = 10;
/// Its own parameters' keys, which the run does not give: the line's
/// rate and its frames' bits.
const BAUD_KEY: &str = "baud";
const FRAME_BITS_KEY: &str = "frame_bits";
/// Its keys for an engine other than the firmware's own: whether it
/// answers, and the configuration it powers up in.
const ANSWERS: &str = "answers";
const SAVED: &str = "saved";
/// The configurations it can power up in, by `saved`'s names: as a
/// 58503A leaves its engine.
const SAVED_CONFIGURATIONS: [(&str, SavedConfiguration); 1] = [("58503a", CONFIGURATION_58503A)];

/// The engine's port as its part's serial ports carry it: bytes
/// received from `rx`'s frames, bytes to send as `tx`'s.
#[derive(Debug, Default)]
struct Frames {
    /// Received, not yet read.
    received: VecDeque<u8>,
    /// Sent, not yet framed.
    sent: Vec<u8>,
}

impl Port for Frames {
    fn receive(&mut self, buffer: &mut [u8]) -> usize {
        let count = buffer.len().min(self.received.len());
        for (slot, byte) in buffer.iter_mut().zip(self.received.drain(..count)) {
            *slot = byte;
        }
        count
    }

    fn send(&mut self, bytes: &[u8]) {
        self.sent.extend_from_slice(bytes);
    }
}

/// A byte on the engine's line, for the trace: when its start bit
/// began, whether the firmware sent it (else the engine), and the byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LineByte {
    /// Its start bit's leading edge.
    pub(crate) at: Time,
    /// Sent by the firmware, DUART channel A's transmitter, else by the
    /// engine.
    pub(crate) sent: bool,
    /// The byte.
    pub(crate) byte: u8,
}

/// The line's bytes while it is traced, not yet taken: each direction
/// in the order of its start bits, the engine's put on the line ahead of
/// their time, back to back.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
struct LineTrace {
    /// From the firmware.
    sent: VecDeque<(Time, u8)>,
    /// From the engine.
    received: VecDeque<(Time, u8)>,
}

impl LineTrace {
    /// Whether each direction is in the order of its start bits, as a
    /// run puts it.
    fn ordered(&self) -> bool {
        [&self.sent, &self.received].into_iter().all(in_order)
    }

    /// The bytes whose start bits are at or before `now`, in their
    /// order, the firmware's first at one instant.
    fn take(&mut self, now: Time) -> Vec<LineByte> {
        let due = |queue: &mut VecDeque<(Time, u8)>, sent| {
            let count = queue.iter().take_while(|&&(at, _)| at <= now).count();
            queue
                .drain(..count)
                .map(move |(at, byte)| LineByte { at, sent, byte })
                .collect::<Vec<_>>()
        };
        let mut bytes = due(&mut self.sent, true);
        bytes.extend(due(&mut self.received, false));
        bytes.sort_by_key(|byte| byte.at);
        bytes
    }
}

/// Whether `queue`'s bytes are in the order of their times.
fn in_order(queue: &VecDeque<(Time, u8)>) -> bool {
    queue
        .iter()
        .zip(queue.iter().skip(1))
        .all(|((earlier, _), (later, _))| earlier <= later)
}

/// The part's snapshot: the engine's, and the line's.  The line's rate
/// and frame are its configuration, which a restore checks against the
/// part's own rather than takes.  What the engine's hooks pass on, the
/// pulses and what it heard, is passed on by a step's end, and a save
/// refuses until it is.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct PartState {
    /// The engine's.
    engine: EngineState,
    /// `GpsPart`'s fields of the same names, `injected` its bytes.
    baud: u64,
    frame_bits: u32,
    free: Time,
    arriving: VecDeque<(Time, u8)>,
    injected: Vec<u8>,
    injected_at: Option<Time>,
    faulted_at: Option<Time>,
    /// What a traced line has still to report, none if it was not
    /// traced: a restore takes it only into a part that is, whose run
    /// traces it.
    traced: Option<LineTrace>,
}

/// `oncore` and `furuno-gt74`: the synthetic GPS engine, its serial
/// ports `rx` (from the DUART's channel A transmitter) and `tx` (to its
/// receiver), and its 1 PPS, `pps`, an edge output high 200 ms from each
/// second's start.  Its parameters: `start`, UTC at power-up (RFC 3339,
/// to the second), which the run gives; `engine`, the engine by its name
/// (`gps::ENGINES`): an Oncore, `b1121`, `b4121`, `b4121-no-time-raim`,
/// the B4121 with no Time RAIM, `I`, in its `@@Cj` options, or `r5122`,
/// the UT Plus, `b1121` unless given on an `oncore`; or a Furuno,
/// `gt-74`, `gt-74-without-time-raim` or `gt-74-pulse-early`, `gt-74`
/// unless given on a `furuno-gt74`; or `--gps-engine`'s; `protocol`, the
/// one the engine speaks, `motorola-binary` for an Oncore and `nmea`
/// for a Furuno, which the run gives with `--gps-engine`; `baud`
/// and `frame_bits`, the line's rate and a frame's bits, start and stop included, the VP's 9600 and 8N1 unless
/// given; `latitude`, `longitude` (degrees) and `height` (meters), the
/// firmware's default position unless given, within the Oncore's ranges
/// (`gps::range`); `leap_seconds` (18);
/// `tap` (false), as `--tap`; `antenna` (true), whether its antenna is
/// connected, which a power cycle carries; `pps_step` (0), every 1 PPS's
/// displacement, nanoseconds, `pps_absent` (false), whether the pulses
/// are stopped, `pps_jitter` (0), the jitter's sigma, nanoseconds,
/// `pps_jitter_draws` (0), its draws taken, and `pps_sawtooth` (0), the
/// next pulse's error it reports, nanoseconds, a script's faults'
/// (`gps::pulse_faults`), which a power cycle carries, the jitter drawn
/// from the part's own seed; `silent` (false), whether a script's fault
/// has it silent, which a power cycle carries; `horizontal_noise` and
/// `vertical_noise` (0), the sigmas of the noise on its position, meters,
/// 0 to `range::MAX_POSITION_NOISE`, drawn from the part's own seed for
/// its fixes numbered from the run's start, `run_second` (0) seconds
/// before its power-up (`gps::position_noise`); `answers` (true), whether it answers what the
/// firmware sends, which it hears either way; `saved` (none), the
/// configuration it powers up in, fixing and sending unasked, as a
/// receiver left it (`smartclock_gps::engine::saved`): `58503a`, as a
/// 58503A leaves its engine, which needs an eight-channel one.  What it sends goes out back to back at
/// the line's rate, each frame driven at its end.
pub(super) struct GpsPart {
    /// The engine.
    engine: Synthetic<Frames>,
    /// The pulses put out, as the engine's hook gives them.
    pulses: Rc<RefCell<Vec<Pulse>>>,
    /// What the firmware sent, as the engine's hook gives it, not yet
    /// taken (`take_heard`).
    heard: Rc<RefCell<Vec<u8>>>,
    /// The line's rate, baud.
    baud: u64,
    /// A frame's bits, start and stop included.
    frame_bits: u32,
    /// When the line is next free to start a frame.
    free: Time,
    /// Frames on `rx` not yet ended, the end and the byte: the engine
    /// reads each at its stop bit's end.
    arriving: VecDeque<(Time, u8)>,
    /// With `tap`, the firmware's end of the engine's line, its tap
    /// copying what `rx` carries, `gps < `, as Unicorn's line does.
    tapped: Option<Line>,
    /// What is to go to the firmware as though the engine had sent it,
    /// which the engine sends after what is due (`Synthetic::on_injected`).
    injected: Injected,
    /// When it was given, while it waits: the engine runs then.
    injected_at: Option<Time>,
    /// When a fault last moved the 1 PPS, until the engine next runs: a
    /// pulse the fault put before it goes out at it, as one a cable
    /// delay moves into the past goes out when the engine hears it.
    faulted_at: Option<Time>,
    /// The line's bytes, while it is traced.
    traced: Option<LineTrace>,
}

impl std::fmt::Debug for GpsPart {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GpsPart")
            .field("engine", &self.engine)
            .field("baud", &self.baud)
            .field("free", &self.free)
            .finish_non_exhaustive()
    }
}

impl GpsPart {
    /// Its ports.
    const RX: usize = 0;
    const TX: usize = 1;
    const PPS: usize = 2;

    /// Its ports.
    pub(super) fn ports() -> Vec<PortSpec> {
        vec![
            PortSpec::input("rx", Kind::Serial),
            PortSpec::output("tx", Kind::Serial),
            PortSpec::output("pps", Kind::Edge),
        ]
    }

    /// From its parameters (`GpsPart`), its engine `default` unless
    /// they name one.
    pub(super) fn from_parameters(
        context: &Context<'_>,
        default: &'static Engine,
    ) -> Result<Self, ParameterError> {
        let parameters = context.parameters;
        let start = parameters
            .string(START)?
            .ok_or_else(|| ParameterError::Missing(START.to_owned()))?
            .parse::<jiff::Timestamp>()
            .map_err(RangeError::from)
            .and_then(range::start)
            .map_err(|error| invalid(START, error.to_string()))?;
        let name = parameters.string(ENGINE)?.unwrap_or(default.name);
        let engine = Engine::named(name).ok_or_else(|| {
            let names: Vec<&str> = ENGINES.iter().map(|engine| engine.name).collect();
            invalid(ENGINE, format!("the engine is one of {}", names.join(", ")))
        })?;
        let speaks = engine.family.protocol();
        if let Some(protocol) = parameters.string(PROTOCOL)?
            && protocol != speaks
        {
            return Err(invalid(
                PROTOCOL,
                format!("the engine {name} speaks {speaks}"),
            ));
        }
        let baud: u64 = parameters.integer(BAUD_KEY)?.unwrap_or(BAUD);
        let frame_bits: u32 = parameters.integer(FRAME_BITS_KEY)?.unwrap_or(FRAME_BITS);
        if baud == 0 {
            return Err(invalid(BAUD_KEY, "it must be at least 1".to_owned()));
        }
        let (latitude, longitude, height) = sky::degrees(FIRMWARE_DEFAULT);
        let position = sky::place(
            parameters.float(LATITUDE)?.unwrap_or(latitude),
            parameters.float(LONGITUDE)?.unwrap_or(longitude),
            parameters.float(HEIGHT)?.unwrap_or(height),
        )
        .map_err(|error| invalid(error.quantity(), error.to_string()))?;
        let mut options = Options::DEFAULT;
        options.deaf = !parameters.boolean(ANSWERS)?.unwrap_or(true);
        options.saved = parameters
            .string(SAVED)?
            .map(|name| {
                SAVED_CONFIGURATIONS
                    .into_iter()
                    .find_map(|(known, saved)| (known == name).then_some(saved))
                    .ok_or_else(|| {
                        let names: Vec<&str> =
                            SAVED_CONFIGURATIONS.iter().map(|(name, _)| *name).collect();
                        invalid(
                            SAVED,
                            format!("the configuration is one of {}", names.join(", ")),
                        )
                    })
            })
            .transpose()?;
        let config = GpsConfig {
            position,
            start,
            leap_seconds: Seconds(parameters.integer(LEAP_SECONDS)?.unwrap_or(GPS_LESS_UTC)),
            engine,
            options,
        };
        let tap = parameters.boolean(TAP)?.unwrap_or(false);
        let mut engine = Synthetic::new(Frames::default(), config, tap).map_err(|error| {
            let key = if matches!(error, EngineError::Saved(_)) {
                SAVED
            } else {
                START
            };
            invalid(key, error.to_string())
        })?;
        engine.set_antenna(parameters.boolean(ANTENNA)?.unwrap_or(true));
        engine.set_silent(parameters.boolean(SILENT)?.unwrap_or(false));
        let sigma = |key| -> Result<f64, ParameterError> {
            range::sigma(parameters.float(key)?.unwrap_or(0.0))
                .map_err(|error| invalid(key, error.to_string()))
        };
        engine.set_position_noise(PositionNoise::new(
            sigma(HORIZONTAL_NOISE)?,
            sigma(VERTICAL_NOISE)?,
            context.environment.seed_for(context.name),
            parameters.integer(RUN_SECOND)?.unwrap_or(0),
        ));
        let step: i64 = parameters.integer(PPS_STEP)?.unwrap_or(0);
        if step.abs() > MAX_PULSE_STEP {
            return Err(invalid(
                PPS_STEP,
                format!("past {MAX_PULSE_STEP} ns either way"),
            ));
        }
        let jitter = parameters.float(PPS_JITTER)?.unwrap_or(0.0);
        if !(0.0..=MAX_PULSE_JITTER).contains(&jitter) {
            return Err(invalid(
                PPS_JITTER,
                format!("not a sigma of 0 to {MAX_PULSE_JITTER} ns"),
            ));
        }
        engine.set_pulse_faults(
            PulseFaults {
                step,
                absent: parameters.boolean(PPS_ABSENT)?.unwrap_or(false),
                jitter,
                draws: parameters.integer(PPS_JITTER_DRAWS)?.unwrap_or(0),
                sawtooth: parameters.integer(PPS_SAWTOOTH)?.unwrap_or(0),
            },
            context.environment.seed_for(context.name),
        );
        let pulses = Rc::new(RefCell::new(Vec::new()));
        let begun = Rc::clone(&pulses);
        engine.on_pulse(Box::new(move |pulse| begun.borrow_mut().push(*pulse)));
        let heard = Rc::new(RefCell::new(Vec::new()));
        let read = Rc::clone(&heard);
        engine.on_heard(Box::new(move |bytes| {
            read.borrow_mut().extend_from_slice(bytes);
        }));
        let injected = Injected::default();
        engine.on_injected(Rc::clone(&injected));
        Ok(Self {
            engine,
            pulses,
            heard,
            baud,
            frame_bits,
            free: Time::ZERO,
            arriving: VecDeque::new(),
            tapped: tap.then(|| Line::new(GPS, true)),
            injected,
            injected_at: None,
            faulted_at: None,
            traced: None,
        })
    }

    /// `bytes` to the firmware as though the engine had sent them, given
    /// at `now`: the engine runs then, and sends them after what is due.
    pub(super) fn inject(&mut self, bytes: &[u8], now: Time) {
        self.injected.borrow_mut().extend_from_slice(bytes);
        self.injected_at = Some(self.injected_at.map_or(now, |at| at.min(now)));
    }

    /// A frame of `byte` on the line at its rate.
    fn serial(&self, byte: u8) -> Serial {
        Serial::new(
            Frame::Data(u16::from(byte)),
            Frequency::from_hz(self.baud),
            self.frame_bits,
        )
    }

    /// The engine brought to `now`: the frames ended by then read, its
    /// 1 PPS each time it puts one out, and what it sent framed onto `tx`,
    /// each frame at its start bit, back to back.
    fn run(&mut self, now: Time, drive: &mut Drive<'_>) {
        self.injected_at = None;
        self.faulted_at = None;
        while let Some(&(end, byte)) = self.arriving.front()
            && end <= now
        {
            self.arriving.pop_front();
            self.engine.port().received.push_back(byte);
        }
        self.engine.advance(board_cycles(now));
        for pulse in self.pulses.borrow_mut().drain(..) {
            let at = Time::from_picos(pulse.picoseconds).max(now);
            drive.drive_at(at, Self::PPS, Signal::Level(true));
            drive.drive_at(at + PPS_HIGH, Self::PPS, Signal::Level(false));
        }
        for byte in std::mem::take(&mut self.engine.port().sent) {
            let serial = self.serial(byte);
            let start = self.free.max(now);
            drive.drive_at(start, Self::TX, Signal::Serial(serial));
            if let Some(traced) = &mut self.traced {
                traced.received.push_back((start, byte));
            }
            self.free = serial.end(start);
        }
    }
}

/// What the firmware sent `board`'s synthetic GPS engine, the part
/// `name`, since the last call: nothing if it has none.
pub(crate) fn take_heard(board: &mut Board<Mc68331>, name: &str) -> Vec<u8> {
    board
        .peripheral_mut::<GpsPart>(name)
        .ok()
        .map(|part| std::mem::take(&mut *part.heard.borrow_mut()))
        .unwrap_or_default()
}

/// `board`'s synthetic GPS engine's line, the part `name`'s, traced from
/// now on, or on as it was: whether the board has the engine.
pub(crate) fn trace_line(board: &mut Board<Mc68331>, name: &str) -> bool {
    board
        .peripheral_mut::<GpsPart>(name)
        .ok()
        .map(|mut part| {
            part.traced.get_or_insert_default();
        })
        .is_some()
}

/// The bytes on `board`'s synthetic GPS engine's line, the part `name`'s,
/// whose start bits the board has come to and that were not taken
/// before, while it is traced: in time order.
pub(crate) fn take_line(board: &mut Board<Mc68331>, name: &str) -> Vec<LineByte> {
    let now = board.now();
    board
        .peripheral_mut::<GpsPart>(name)
        .ok()
        .and_then(|mut part| part.traced.as_mut().map(|traced| traced.take(now)))
        .unwrap_or_default()
}

/// `board`'s synthetic GPS engine's antenna, the part `name`,
/// connected or not: whether the board has the engine.
pub(crate) fn set_antenna(board: &mut Board<Mc68331>, name: &str, connected: bool) -> bool {
    board
        .peripheral_mut::<GpsPart>(name)
        .ok()
        .map(|mut part| part.engine.set_antenna(connected))
        .is_some()
}

/// `board`'s synthetic GPS engine, the part `name`, silent or not
/// (`Synthetic::set_silent`): whether the board has the engine.
pub(crate) fn set_silent(board: &mut Board<Mc68331>, name: &str, silent: bool) -> bool {
    board
        .peripheral_mut::<GpsPart>(name)
        .ok()
        .map(|mut part| part.engine.set_silent(silent))
        .is_some()
}

/// `board`'s synthetic GPS engine's sky, the part `name`'s, changed by
/// `changes` on a run that started at UTC `run_start`
/// (`Synthetic::set_changes`): whether the board has the engine.
pub(crate) fn set_changes(
    board: &mut Board<Mc68331>,
    name: &str,
    run_start: jiff::Timestamp,
    changes: &[GpsChange],
) -> Result<bool, ChangeError> {
    board
        .peripheral_mut::<GpsPart>(name)
        .ok()
        .map(|mut part| part.engine.set_changes(run_start, changes))
        .transpose()
        .map(|set| set.is_some())
}

/// `fault` applied to `board`'s synthetic GPS engine's 1 PPS, the part
/// `name`, from its next pulse on, at the board's time: a next pulse it
/// moves before then goes out then.  Whether the board has the engine
/// and the fault is the 1 PPS's.
pub(crate) fn fault_pulses(board: &mut Board<Mc68331>, name: &str, fault: Fault) -> bool {
    let now = board.now();
    board
        .peripheral_mut::<GpsPart>(name)
        .ok()
        .is_some_and(|mut part| {
            let applied = part.engine.fault_pulses(fault);
            if applied {
                part.faulted_at = Some(now);
            }
            applied
        })
}

/// What faults do to `board`'s synthetic GPS engine's 1 PPS now, the
/// part `name`, if the board has it.
pub(crate) fn pulse_faults_now(board: &Board<Mc68331>, name: &str) -> Option<PulseFaults> {
    board
        .peripheral::<GpsPart>(name)
        .ok()
        .map(|part| part.engine.pulse_faults())
}

/// Puts `bytes` on `board`'s synthetic GPS engine's line to the
/// firmware, the part `name`, now: the engine runs at the board's time,
/// and sends them after what is due, once what it has sent is out.
pub(crate) fn inject(board: &mut Board<Mc68331>, name: &str, bytes: &[u8]) {
    let now = board.now();
    if let Ok(mut part) = board.peripheral_mut::<GpsPart>(name) {
        part.inject(bytes, now);
    }
}

/// The part's snapshot `saved` with its engine's state of the next
/// `STATE_VERSION`.
#[cfg(test)]
fn another_engine_version(saved: &[u8]) -> Vec<u8> {
    let state: PartState = snapshot::load(saved).expect("a GPS engine's snapshot");
    let engine = state
        .engine
        .of_version(smartclock_gps::engine::state::STATE_VERSION + 1);
    snapshot::save(&PartState { engine, ..state })
}

/// `board`'s synthetic GPS engine's snapshot, the part `name`'s, and
/// the same with its engine's state of the next `STATE_VERSION`.
#[cfg(test)]
pub(crate) fn snapshot_of_another_version(
    board: &Board<Mc68331>,
    name: &str,
) -> (Vec<u8>, Vec<u8>) {
    let saved = board
        .peripheral::<GpsPart>(name)
        .expect("the engine")
        .save()
        .expect("saved");
    let other = another_engine_version(&saved);
    (saved, other)
}

impl Peripheral for GpsPart {
    /// Refused while a hook holds what it has not passed on: what the
    /// firmware sent, until the run takes it (`take_heard`).
    fn save(&self) -> Result<Vec<u8>, StateError> {
        if !self.heard.borrow().is_empty() {
            return Err(StateError::unsupported(
                "the GPS engine, with what the firmware sent it not yet taken,",
            ));
        }
        let port = self.engine.far();
        if !self.pulses.borrow().is_empty() || !port.received.is_empty() || !port.sent.is_empty() {
            return Err(StateError::unsupported(
                "the GPS engine, partway through a step,",
            ));
        }
        Ok(snapshot::save(&PartState {
            engine: self.engine.state()?,
            baud: self.baud,
            frame_bits: self.frame_bits,
            free: self.free,
            arriving: self.arriving.clone(),
            injected: self.injected.borrow().clone(),
            injected_at: self.injected_at,
            faulted_at: self.faulted_at,
            traced: self.traced.clone(),
        }))
    }

    fn restore(&mut self, snapshot: &[u8]) -> Result<(), StateError> {
        let state: PartState = snapshot::load(snapshot)?;
        for (name, built, saved) in [
            (BAUD_KEY, self.baud, state.baud),
            (
                FRAME_BITS_KEY,
                u64::from(self.frame_bits),
                u64::from(state.frame_bits),
            ),
        ] {
            if built != saved {
                return Err(StateError::mismatch(format!(
                    "the GPS engine's {name} is {built}, the snapshot's {saved}"
                )));
            }
        }
        if !in_order(&state.arriving)
            || state
                .traced
                .as_ref()
                .is_some_and(|traced| !traced.ordered())
        {
            return Err(StateError::invalid(
                "the GPS engine's line, its bytes out of order",
            ));
        }
        // the engine last: it checks before it changes
        self.engine.restore(state.engine)?;
        self.free = state.free;
        self.arriving = state.arriving;
        *self.injected.borrow_mut() = state.injected;
        self.injected_at = state.injected_at;
        self.faulted_at = state.faulted_at;
        if let Some(traced) = &mut self.traced {
            *traced = state.traced.unwrap_or_default();
        }
        self.pulses.borrow_mut().clear();
        self.heard.borrow_mut().clear();
        let port = self.engine.port();
        port.received.clear();
        port.sent.clear();
        Ok(())
    }

    fn input(&mut self, port: usize, signal: Signal, drive: &mut Drive<'_>) {
        let now = drive.now();
        if let (Self::RX, Signal::Serial(serial)) = (port, signal)
            && let Frame::Data(data) = serial.frame
        {
            // eight data bits; a ninth or a parity bit is not the VP's
            let byte = data as u8;
            if let Some(line) = &self.tapped {
                line.transmit(byte);
            }
            if let Some(traced) = &mut self.traced {
                traced.sent.push_back((now, byte));
            }
            self.arriving.push_back((serial.end(now), byte));
            self.run(now, drive);
        }
    }

    fn next_event(&self, _: Moment) -> Option<Time> {
        let due = board_time(self.engine.next_due());
        let arriving = self.arriving.front().map(|&(end, _)| end);
        // a pulse at its own picosecond, not its cycle's
        let pulse = self
            .engine
            .next_pulse()
            .map(|pulse| Time::from_picos(pulse.picoseconds));
        let next = [due]
            .into_iter()
            .chain(pulse)
            .chain(arriving)
            .chain(self.injected_at)
            .min();
        // none before the fault that moved the pulse
        next.map(|at| self.faulted_at.map_or(at, |faulted| at.max(faulted)))
    }

    fn advance(&mut self, drive: &mut Drive<'_>) {
        let now = drive.now();
        self.run(now, drive);
    }
}

#[cfg(test)]
mod tests;
