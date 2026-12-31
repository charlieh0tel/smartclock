//! The board side of the run: one power-up's board, what it reaches by
//! name, what it carries to the next, and what is the power-up's own
//! (the alarm's level, the external 1 PPS's phase, the position trace's
//! next record).  A power cycle drops it and builds the next.  The run
//! side, the runner (`runner.rs`), keeps what outlives a power cycle.

use std::fmt::Display;
use std::ops::ControlFlow;
use std::time::Duration;

use mc683xx_board::Board;
use mc683xx_board::BoardRun;
use mc683xx_board::BoardTracing;
use mc683xx_board::Chip;
use mc683xx_board::External;
use mc683xx_board::inspect::Value;
use mc683xx_board::pacing::Factor as BoardFactor;
use mc683xx_board::pacing::Pacing as BoardPacing;
use mc683xx_board::pacing::QUANTUM;
use mc683xx_board::signal::Serial;
use mc683xx_board::signal::Signal;
use mc683xx_board::time::Span;
use mc683xx_board::time::Time;
use mc683xx_board::time::TimeBase;
use mc683xx_board::trace::Line as TraceLine;
use mc683xx_board::trace::Record;
use mc683xx_board::trace::header;
use mc683xx_cpu32::Cycle;
use mc683xx_cpu32::Stop;
use mc683xx_cpu32::state::StateError;
use mc683xx_mc68331::Event;
use mc683xx_mc68331::Mc68331;
use mc683xx_modules::qsm::sci::Frame;
use mc683xx_modules::sim::ResetCause;
use mc683xx_peripherals::Mc68681;
use mc683xx_target::Address;
use mc683xx_target::FunctionCode;
use mc683xx_target::Size;
use rfc2217::PortSettings;
use smartclock_sim::net::agree;

use super::Error;
use super::KeptEeprom;
use super::carried::Carried;
use super::eeprom;
use super::endpoints::ALARM;
use super::endpoints::ALARM_BANK;
use super::endpoints::Bound;
use super::endpoints::GPS_PPS;
use super::endpoints::Port;
use super::endpoints::character_bits;
use super::endpoints::character_byte;
use super::endpoints::character_time;
use super::endpoints::frame_bits;
use super::endpoints::frame_byte;
use super::load::Loaded;
use super::overrides::Parts;
use super::pps::PpsTrain;
use super::snapshot::RunSide;
use super::snapshot::SnapshotError;
use super::time_code::TimeCodeOff;
use crate::board::analog::Warmth;
use crate::board::duart;
use crate::board::front_panel::Key;
use crate::board::participants::efc_monitor;
use crate::board::participants::front_panel;
use crate::board::participants::gps;
use crate::board::participants::ocxo;
use crate::board::participants::sources;
use crate::board::qsm;
use crate::board::registry;
use crate::board::system_clock::board_cycles;
use crate::board::system_clock::board_time;
use crate::board::system_clock::mc683xx_cycle;
use crate::board::time::Cycles;
use crate::config::RunConfig;
use crate::config::TraceConfig;
use crate::config::Traced;
use crate::control::Control;
use crate::control::Stimulus;
use crate::fault::Fault;
use crate::gps::external::PulseClock;
#[cfg(test)]
use crate::gps::pulse_faults::PulseFaults;
use crate::indicators::Change;
use crate::line::ToDevice;
use crate::panel::state::Controls;
use crate::panel::state::Drawing;
use crate::panel::state::Running;
use crate::panel::state::Snapshot;
use crate::ports::GPS;
use crate::ports::HOST;
use crate::ports::SCI;
use crate::run::Factor;
use crate::run::Pacing;
use crate::run::Speed;
use crate::trace;
use crate::trace::POSITION_EVERY;
use crate::trace::SerialByte;
use crate::trace::Truth;

/// The chip's name in a board file's nets, and its SCI's receiver.
const CHIP: &str = "chip";
const SCI_RECEIVE: &str = "RXD";
/// A DUART's receivers, channel A's and B's, and the groups its
/// inspection shows each channel's registers in.
const DUART_RECEIVE: [&str; 2] = ["RxDA", "RxDB"];
const DUART_CHANNELS: [&str; 2] = ["a", "b"];
/// A DUART channel's mode and clock-select registers, as its inspection
/// names them.
const MR1: &str = "mr1";
const MR2: &str = "mr2";
const CSR: &str = "csr";
/// How often a truth record is made: each second of board time, on the
/// second.
const TRUTH_EVERY: Span = Span::from_secs(1);

/// How far past a feed a held break is given (`Live::hold`): two of a
/// paced run's quanta, between whose starts the lines are fed, so that
/// the break lasts unbroken to the next feed; a deterministic run feeds
/// them more often.  A break ends this much after its release at most.
const BREAK_AHEAD: Span = Span::from_picos(2 * QUANTUM.get().picos());
/// The ports whose bytes the serial records give: those a client
/// reaches.
const SERIAL_PORTS: [&str; 2] = [HOST, SCI];
/// Board time `at` on the two clocks the run's records count: the
/// chip's system clocks since the power-up, and the run's clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Clocks {
    /// Since the power-up, as the models count it.
    pub(super) cycle: Cycles,
    /// Since the run's start, as a script counts it (`Live::run_cycles`).
    pub(super) run: Cycles,
}

/// What a control did to the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Applied {
    /// It was applied.
    Yes,
    /// Nothing on the board takes it.
    Not,
    /// It is a power cycle, which only the run can give: the board is
    /// built again.
    PowerCycle,
}

/// One power-up's board.
#[derive(Debug)]
pub(super) struct Powered {
    /// The board.
    board: Board<Mc68331>,
    /// The rest of the power-up.
    up: PowerUp,
}

/// What a power-up has beside its board.
#[derive(Debug)]
struct PowerUp {
    /// The parts the board reaches by name.
    parts: Parts,
    /// What it carries to the next, as it stands.
    carried: Carried,
    /// What it was built with, which a restore builds its board with
    /// again.
    built: Carried,
    /// The alarm output's level as last reported, reported with
    /// `--indicators`.
    alarm: Option<bool>,
    /// The external engine's 1 PPS, when the board has the `gps_pps`
    /// endpoint.
    gps_pps: Option<PpsTrain>,
    /// Where the CPU is, traced every `POSITION_EVERY` from this.
    next_position: Option<Time>,
    /// The next truth record's time, while traced on a board with an
    /// oscillator.
    next_truth: Option<Time>,
    /// Whether the bytes on `SERIAL_PORTS` are traced.
    serial: bool,
    /// Whether the bytes on the GPS engine's line are traced.
    gps_serial: bool,
}

/// A power-up's board and the rest of it, borrowed apart: the board as
/// a frame's quanta are handed it (`Board::run_frame_with`), the rest
/// as the power-up has it.
#[derive(Debug)]
pub(super) struct Live<'a> {
    /// The board.
    board: &'a mut Board<Mc68331>,
    /// The rest.
    up: &'a mut PowerUp,
}

impl Powered {
    /// The board `config` asks for, built from `loaded`, powered up
    /// with what `carried` carries, its tracing as `config` asks, paced
    /// to the host's clock at `config`'s speed unless `--deterministic`;
    /// with `--skip-warm-up` its warm-up at the curve's settled end; with
    /// `--gps-change` its synthetic engine's sky changed.
    pub(super) fn up(config: &RunConfig, loaded: &Loaded, carried: Carried) -> Result<Self, Error> {
        let carried = if config.skip_warm_up {
            Carried {
                warmth: Warmth::Settled,
                ..carried
            }
        } else {
            carried
        };
        let (mut board, parts) = loaded.build(config, &carried)?;
        let changes = &config.synthetic.changes;
        if !changes.is_empty() {
            let changed = parts.gps.as_deref().map_or(Ok(false), |name| {
                gps::set_changes(&mut board, name, config.synthetic.start, changes)
            })?;
            if !changed {
                trace::note(format_args!(
                    "the board has no synthetic GPS engine: --gps-change is not applied"
                ));
            }
        }
        let mut powered = Self {
            board,
            up: PowerUp {
                parts,
                built: carried.clone(),
                carried,
                alarm: None,
                gps_pps: None,
                next_position: None,
                next_truth: None,
                serial: false,
                gps_serial: false,
            },
        };
        powered.pace(config.pacing, config.speed);
        powered.live().trace(&config.trace);
        Ok(powered)
    }

    /// The board's frames paced to the host's clock at `speed`, when
    /// `pacing` keeps it to the wall clock: the board's pacing starts
    /// again at the next frame, from where the board is, so a slower
    /// speed after a faster one does not catch up.
    pub(super) fn pace(&self, pacing: Pacing, speed: Speed) {
        if pacing == Pacing::Wall {
            self.board.control().set_pacing(board_pacing(speed));
        }
    }

    /// The board powered off and on: built again from `loaded`, its file
    /// as the run read it at its start, with what it carries (the
    /// antenna, the warm-up, the oscillator's crystal, the run's clock,
    /// the EEPROM's cells and protection when it is in memory).  The old board goes
    /// first, its EEPROM's write cycle in flight lost as a power cut
    /// loses it, and its lock on the working file with it.
    pub(super) fn power_cycled(self, config: &RunConfig, loaded: &Loaded) -> Result<Self, Error> {
        let carried = self
            .up
            .carried
            .clone()
            .through_power_cycle(&self.board, &self.up.parts)?;
        let pulsed = self.up.gps_pps.is_some();
        drop(self);
        let powered = Self::up(config, loaded, carried)?;
        Ok(if pulsed {
            powered.pulsed(config.pacing)
        } else {
            powered
        })
    }

    /// The board with the external engine's 1 PPS, for its `gps_pps`
    /// endpoint: on the run's whole seconds, or in a run paced to the
    /// wall clock, the host's (`gps::external`).
    pub(super) fn pulsed(mut self, pacing: Pacing) -> Self {
        let (now, run) = {
            let live = self.live();
            (live.now(), live.run_time())
        };
        self.up.gps_pps = Some(PpsTrain::new(PulseClock::of(pacing), now, run));
        self
    }

    /// The board and the rest, borrowed apart.
    pub(super) fn live(&mut self) -> Live<'_> {
        Live {
            board: &mut self.board,
            up: &mut self.up,
        }
    }

    /// A frame of the board's run (`Board::run_frame_with`): to the board
    /// time due by the host's clock reading `wall`, no more than
    /// `most`, `before` given the power-up before each quantum.
    /// A part that stalls it ends the run, naming it.
    pub(super) fn run_frame(
        &mut self,
        wall: Duration,
        most: Span,
        mut before: impl FnMut(&mut Live<'_>) -> ControlFlow<()>,
    ) -> Result<BoardRun, Error> {
        let Self { board, up } = self;
        board
            .run_frame_with(wall, most, |board| before(&mut Live { board, up }))
            .map_err(Error::Stalled)
    }
}

/// Whether `receiver` is the chip's SCI's.
fn is_sci(receiver: &Port) -> bool {
    receiver.part == CHIP && receiver.port == SCI_RECEIVE
}

/// The board's pacing at `speed`: real time as mc683xx names it, so
/// that a run at the default paces as before there was a speed.
fn board_pacing(speed: Speed) -> BoardPacing {
    match speed {
        Speed::Times(factor) if factor == Factor::REAL_TIME => BoardPacing::RealTime,
        Speed::Times(factor) => BoardPacing::Scaled(
            BoardFactor::try_from(f64::from(factor))
                .expect("a speed's factor is finite and above 0"),
        ),
        Speed::Max => BoardPacing::Unpaced,
    }
}

#[cfg(test)]
impl<'a> Live<'a> {
    /// The board, for a test to write to as the firmware would.
    pub(super) fn into_board(self) -> &'a mut Board<Mc68331> {
        self.board
    }
}

impl Live<'_> {
    /// The board's run-time endpoints.
    pub(super) fn externals(&self) -> Vec<External> {
        self.board.externals()
    }

    /// Board time now, since the power-up.
    pub(super) fn now(&self) -> Time {
        self.board.now()
    }

    /// Board time `at` as the models count it: the chip's system clocks
    /// since the board's power-up.
    pub(super) fn cycles(&self, at: Time) -> Cycles {
        Cycles(self.board.system_clock().cycle(at).clocks())
    }

    /// Board time `at` on the run's clock, as a script counts it: board
    /// time since the run's start in the board's own cycles, at the
    /// chip's 16.777216 MHz throughout, whatever the chip's clock does
    /// after a power-up or a reset: the last at or before it, so that a
    /// step is due only once its instant has come (`time_of_run`).
    pub(super) fn run_cycles(&self, at: Time) -> Cycles {
        let run = self.up.carried.epoch + at.since_power_on();
        let first = board_cycles(run);
        if board_time(first) > run {
            Cycles(first.0 - 1)
        } else {
            first
        }
    }

    /// Now on both clocks.
    pub(super) fn clocks(&self) -> Clocks {
        let now = self.now();
        Clocks {
            cycle: self.cycles(now),
            run: self.run_cycles(now),
        }
    }

    /// The models' `at` on board time.
    pub(super) fn time(&self, at: Cycles) -> Time {
        self.board.system_clock().time(mc683xx_cycle(at))
    }

    /// The run's time `at` (`run_cycles`) on this power-up's board time:
    /// its start if it is before it.
    pub(super) fn time_of_run(&self, at: Cycles) -> Time {
        self.since_power_up(board_time(at).max(self.up.carried.epoch))
    }

    /// Board time since the run's start, `at`, on this power-up's.
    pub(super) fn since_power_up(&self, at: Time) -> Time {
        Time::ZERO + (at - self.up.carried.epoch)
    }

    /// The oscillator's `y` at `at`, which the board has come to, and
    /// what faults do to the synthetic engine's 1 PPS now, for a test.
    #[cfg(test)]
    pub(super) fn faulted(&self, at: Time) -> (Option<i128>, Option<PulseFaults>) {
        let parts = &self.up.parts;
        let y = parts
            .ocxo
            .as_deref()
            .and_then(|name| ocxo::truth_at(self.board, name, at))
            .map(|truth| truth.y);
        let pulses = parts
            .gps
            .as_deref()
            .and_then(|name| gps::pulse_faults_now(self.board, name));
        (y, pulses)
    }

    /// Board time now since the run's start.
    pub(super) fn run_time(&self) -> Time {
        self.now() + self.up.carried.epoch.since_power_on()
    }

    /// The external 1 PPS's next edge, if it has one due.
    pub(super) fn next_pps(&self) -> Option<Time> {
        self.up.gps_pps.as_ref().and_then(PpsTrain::next)
    }

    /// The board run to `target`: a part that stalls it ends the run,
    /// naming it.
    pub(super) fn run_until(&mut self, target: Time) -> Result<BoardRun, Error> {
        self.board.run_until(target).map_err(Error::Stalled)
    }

    /// Where the CPU is.
    pub(super) fn pc(&self) -> u32 {
        self.board.chip().cpu().registers.pc.0
    }

    /// The stopped record of `outcome`, or of the board's time if it
    /// stopped between runs, on standard error.
    pub(super) fn report_stopped(&self, outcome: Option<BoardRun>) {
        let stopped = outcome.unwrap_or(BoardRun::new(self.board.now(), Stop::Budget));
        trace_line(&self.board.stopped_record(stopped));
    }

    /// What the lines' far ends sent, onto the board's endpoints, and
    /// the external engine's 1 PPS.
    pub(super) fn feed(&mut self, lines: &[Bound]) -> Result<(), Error> {
        let now = self.board.now();
        for bound in lines {
            self.feed_line(bound, now)?;
        }
        if let Some(train) = &mut self.up.gps_pps {
            for high in train.edges(now) {
                self.board
                    .send(GPS_PPS, Signal::Level(high))
                    .map_err(|source| Error::Send {
                        name: GPS_PPS,
                        source,
                    })?;
            }
        }
        Ok(())
    }

    /// What `bound`'s far end sent, in order, onto its endpoint at
    /// `now`.  A character from a far end that does not set the line is
    /// framed as `bound` frames one; one from a far end that does, at
    /// the settings its receiver's UART is at now, if they agree with
    /// those it had stated when it sent it, and is lost otherwise, as on
    /// a line whose ends disagree.  While the far end holds the line in
    /// break, it is given break frames (`hold`), and what it sends
    /// meanwhile is lost: a line held low carries nothing else.
    fn feed_line(&mut self, bound: &Bound, now: Time) -> Result<(), Error> {
        if !bound.line.waiting() && bound.held.get().is_none() {
            return Ok(());
        }
        let settings = bound
            .receiver
            .as_ref()
            .and_then(|receiver| self.line_settings(receiver));
        while let Some(sent) = bound.line.take() {
            let (byte, bits) = match sent {
                ToDevice::Character { byte, stated: None } => {
                    (byte, frame_bits(bound.framing, byte))
                }
                ToDevice::Character {
                    byte,
                    stated: Some(stated),
                } => match settings {
                    Some(settings)
                        if bound.held.get().is_none() && agree(stated, Some(settings)) =>
                    {
                        (byte, character_bits(settings, byte))
                    }
                    _ => continue,
                },
                ToDevice::Break(true) => {
                    if bound.held.get().is_none() {
                        bound.held.set(Some(now));
                    }
                    self.hold(bound, settings, now)?;
                    continue;
                }
                ToDevice::Break(false) => {
                    bound.held.set(None);
                    continue;
                }
            };
            self.trace_serial(bound.name, now, false, byte);
            self.send_frame(bound.name, Frame::Data(bits))?;
        }
        self.hold(bound, settings, now)
    }

    /// While `bound`'s far end holds its UART's line in break, break
    /// frames onto its endpoint, back to back, each a frame time of the
    /// UART's, until the break given reaches `BREAK_AHEAD` past `now`,
    /// so that it lasts until the next feed's.  Each UART takes frames
    /// that follow a break on without a gap as the one break: the
    /// DUART one all-zero character with received break, and a change
    /// in break at its start and its end (MC68681 3.2, 4.2.15.2); the
    /// SCI one zero with a framing error, and the line idle only once
    /// it is let go (MC68331UM 6.4.3.6, 6.4.3.7).  A DUART channel at
    /// settings RFC 2217 cannot express, and an SCI whose baud rate
    /// generator is stopped, are given nothing.
    fn hold(
        &mut self,
        bound: &Bound,
        settings: Option<PortSettings>,
        now: Time,
    ) -> Result<(), Error> {
        let Some(given) = bound.held.get() else {
            return Ok(());
        };
        let frame = if bound.receiver.as_ref().is_some_and(is_sci) {
            self.sci_frame_time()
        } else {
            settings.map(character_time)
        };
        let Some(frame) = frame else {
            return Ok(());
        };
        let mut given = given.max(now);
        while given < now + BREAK_AHEAD {
            self.send_frame(bound.name, Frame::Break)?;
            given += frame;
        }
        bound.held.set(Some(given));
        Ok(())
    }

    /// `frame` onto the endpoint `name`, at once.
    fn send_frame(&mut self, name: &'static str, frame: Frame) -> Result<(), Error> {
        self.board
            .send(name, Signal::Serial(Serial::untimed(frame)))
            .map_err(|source| Error::Send { name, source })
    }

    /// The line settings of the UART whose receiver is `receiver`: the
    /// chip's SCI, `chip.RXD`, or a DUART's channel, `RxDA` or `RxDB`;
    /// `None` for another part or settings RFC 2217 cannot express.
    fn line_settings(&self, receiver: &Port) -> Option<PortSettings> {
        if is_sci(receiver) {
            return self.sci_settings();
        }
        let channel = DUART_RECEIVE
            .iter()
            .position(|port| *port == receiver.port)?;
        let (x1, acr) = {
            let part = self.board.peripheral::<Mc68681>(&receiver.part).ok()?;
            (part.x1().hz(), part.auxiliary_control())
        };
        let shown = self.board.inspect(&receiver.part).ok()?;
        let Some(Value::Group(channel)) = shown.get(DUART_CHANNELS[channel]) else {
            return None;
        };
        let register = |name| match channel.get(name) {
            Some(Value::Integer(value)) => u8::try_from(*value).ok(),
            _ => None,
        };
        duart::line_settings(
            [register(MR1)?, register(MR2)?],
            register(CSR)? >> duart::CSR_RECEIVE_SHIFT,
            acr & duart::ACR_BRG_SET_2 != 0,
            x1,
        )
    }

    /// The SCI's frame time, from SCCR0 and SCCR1 as they stand and
    /// the system clock, as the SCI times a frame: `None` with its baud
    /// rate generator stopped, SCBR 0 (MC68331UM 6.4.3.3).
    fn sci_frame_time(&self) -> Option<Span> {
        let (divisor, sccr1_high) = self.sci_registers()?;
        if divisor == 0 {
            return None;
        }
        let clock = TimeBase::steady(self.board.chip().sim().system_clock().frequency());
        let clocks = qsm::frame_clocks(divisor, sccr1_high);
        Some(clock.time(Cycle::from_clocks(clocks)).since(Time::ZERO))
    }

    /// The SCI's line settings, from SCCR0 and SCCR1 as they stand.
    fn sci_settings(&self) -> Option<PortSettings> {
        let (divisor, sccr1_high) = self.sci_registers()?;
        qsm::line_settings(
            divisor,
            sccr1_high,
            self.board.chip().sim().system_clock().frequency().hz(),
        )
    }

    /// SCCR0's divisor, SCBR, and SCCR1's high byte, as they stand.
    fn sci_registers(&self) -> Option<(u64, u8)> {
        let chip = self.board.chip();
        let block = chip.sim().module_base().offset(qsm::MODULE_OFFSET);
        let word = |offset| {
            let value = chip
                .peek(
                    block.offset(offset),
                    Size::Word,
                    FunctionCode::SupervisorData,
                )
                .ok()?;
            u16::try_from(value).ok().map(u16::to_be_bytes)
        };
        let [sccr1_high, _] = word(qsm::SCCR1_HIGH)?;
        Some((qsm::divisor(word(qsm::SCCR0_HIGH)?), sccr1_high))
    }

    /// What reached the board's endpoint of `bound`, onto its line: the
    /// bytes sent, and while a far end is attached the settings its
    /// receiver's UART is at, which are read off the board only then;
    /// `None` otherwise, so that a far end attaching has none until
    /// they are read.
    pub(super) fn drain(&mut self, bound: &Bound) -> Result<Vec<u8>, Error> {
        let settings = bound
            .receiver
            .as_ref()
            .filter(|_| bound.line.connected())
            .and_then(|receiver| self.line_settings(receiver));
        bound.line.set_settings(settings);
        let mut sent = Vec::new();
        for (at, signal) in self.board.take_received(bound.name)? {
            if let Signal::Serial(Serial {
                frame: Frame::Data(data),
                ..
            }) = signal
            {
                let byte = frame_byte(bound.framing, data);
                self.trace_serial(bound.name, at, true, byte);
                bound.line.transmit_at(
                    byte,
                    settings.map(|settings| (settings, character_byte(settings, data))),
                );
                sent.push(byte);
            }
        }
        if bound.name == GPS
            && let Some(train) = &mut self.up.gps_pps
        {
            train.heard(&sent);
        }
        Ok(sent)
    }

    /// `byte` on the port `port` at `at`, sent by the board if `sent`,
    /// else given it: its serial record, when traced on that port.
    fn trace_serial(&self, port: &'static str, at: Time, sent: bool, byte: u8) {
        let traced = if port == GPS {
            self.up.gps_serial
        } else {
            self.up.serial && SERIAL_PORTS.contains(&port)
        };
        if traced {
            trace::emit(&SerialByte {
                at: self.cycles(at),
                time: at.picos(),
                port,
                sent,
                byte,
            });
        }
    }

    /// The alarm output's changes, reported when `indicators`.
    pub(super) fn report_alarm(&mut self, indicators: bool) -> Result<(), Error> {
        for (at, signal) in self.board.take_received(ALARM)? {
            if let Signal::Level(level) = signal
                && self.up.alarm != Some(level)
            {
                // low while the alarm is on (58503a-3704.md)
                let lit = !level;
                if indicators && (self.up.alarm.is_some() || lit) {
                    trace::emit(&Change {
                        at: self.cycles(at),
                        bank: ALARM_BANK,
                        name: ALARM,
                        lit,
                    });
                }
                self.up.alarm = Some(level);
            }
        }
        Ok(())
    }

    /// The chip's events worth a line: a reset, and a device's DSACK
    /// pins disagreeing with PEPAR or its select (the board file's
    /// `dsack`).  The power-on reset's line ends with `run_time`, the
    /// run's board time at the power-up, picoseconds, which joins the
    /// power-up's clocks to the run's.  Whether the chip reset.
    pub(super) fn report_events(&mut self) -> bool {
        let run_time = self.up.carried.epoch.picos();
        self.board
            .take_events()
            .into_iter()
            .fold(false, |reset, event| match event {
                Event::Reset { now, cause, .. } => {
                    if cause == ResetCause::PowerOn {
                        trace::note(format_args!(
                            "reset cycle={} cause={cause:?} run_time={run_time}",
                            now.clocks()
                        ));
                    } else {
                        trace::note(format_args!("reset cycle={} cause={cause:?}", now.clocks()));
                    }
                    true
                }
                Event::Dsack { now, fault, .. } => {
                    trace::note(format_args!("dsack cycle={} fault={fault:?}", now.clocks()));
                    reset
                }
                _ => reset,
            })
    }

    /// What the firmware sent the synthetic GPS engine since the last
    /// call, taken from the part either way, so that it does not pile up
    /// there.
    pub(super) fn take_gps_heard(&mut self) -> Vec<u8> {
        self.up
            .parts
            .gps
            .as_deref()
            .map(|name| gps::take_heard(self.board, name))
            .unwrap_or_default()
    }

    /// `bytes` onto the synthetic GPS engine's line, after what it has
    /// sent.
    pub(super) fn inject_gps(&mut self, bytes: &[u8]) {
        if let Some(name) = &self.up.parts.gps
            && !bytes.is_empty()
        {
            gps::inject(self.board, name, bytes);
        }
    }

    /// The EEPROM as it stands, when it is in memory.
    pub(super) fn eeprom(&self) -> Result<Option<KeptEeprom>, Error> {
        self.up
            .parts
            .eeprom
            .as_ref()
            .map(|memory| eeprom::kept(self.board, &memory.name))
            .transpose()
    }

    /// `key` pressed on the front panel: whether the board has one.
    pub(super) fn press(&mut self, key: Key) -> bool {
        self.up
            .parts
            .front_panel
            .as_deref()
            .is_some_and(|name| front_panel::press(self.board, name, key))
    }

    /// `stimulus` applied to the board, a control or a fault, but for a
    /// power cycle, which the run gives; what it carries kept as the
    /// control leaves it.
    pub(super) fn apply(&mut self, stimulus: Stimulus) -> Applied {
        let applied = match stimulus {
            Stimulus::Control(control) => self.control(control),
            Stimulus::Fault(fault) => Some(self.inject(fault)),
        };
        match applied {
            Some(true) => Applied::Yes,
            Some(false) => Applied::Not,
            None => Applied::PowerCycle,
        }
    }

    /// `fault` injected: whether the board has what it acts on.  What a
    /// fault leaves the oscillator, its crystal carries through a power
    /// cycle, and what it leaves the synthetic engine's 1 PPS, the power
    /// cycle reads off the engine (`Carried::through_power_cycle`); the
    /// engine's silence it carries as it does the antenna.
    fn inject(&mut self, fault: Fault) -> bool {
        match fault {
            Fault::OcxoStep(step) => self
                .up
                .parts
                .ocxo
                .as_deref()
                .is_some_and(|name| ocxo::step(self.board, name, step)),
            Fault::PpsStep(_)
            | Fault::PpsOff
            | Fault::PpsOn
            | Fault::PpsJitter(_)
            | Fault::PpsSawtooth(_) => self
                .up
                .parts
                .gps
                .as_deref()
                .is_some_and(|name| gps::fault_pulses(self.board, name, fault)),
            Fault::GpsSilent | Fault::GpsBack => {
                let silent = fault == Fault::GpsSilent;
                let applied = self
                    .up
                    .parts
                    .gps
                    .as_deref()
                    .is_some_and(|name| gps::set_silent(self.board, name, silent));
                if applied {
                    self.up.carried.gps_silent = silent;
                }
                applied
            }
        }
    }

    /// `control` applied: whether something on the board takes it,
    /// `None` for a power cycle, which the run gives.
    fn control(&mut self, control: Control) -> Option<bool> {
        let applied = match control {
            Control::AntennaOff | Control::AntennaOn => {
                let connected = control == Control::AntennaOn;
                let applied = self
                    .up
                    .parts
                    .gps
                    .as_deref()
                    .is_some_and(|name| gps::set_antenna(self.board, name, connected));
                if applied {
                    self.up.carried.antenna = connected;
                }
                applied
            }
            Control::SkipWarmUp => {
                let ocxo = self
                    .up
                    .parts
                    .ocxo
                    .as_deref()
                    .is_some_and(|name| ocxo::settle(self.board, name));
                let temperature = self
                    .up
                    .parts
                    .temperature
                    .as_deref()
                    .is_some_and(|name| sources::settle_temperature(self.board, name));
                let efc_monitor = self
                    .up
                    .parts
                    .efc_monitor
                    .as_deref()
                    .is_some_and(|name| efc_monitor::settle(self.board, name));
                let settled = ocxo || temperature || efc_monitor;
                if settled {
                    self.up.carried.warmth = Warmth::Settled;
                }
                settled
            }
            Control::Reset => self.reset(),
            Control::PowerCycle => return None,
        };
        Some(applied)
    }

    /// A warm restart, as the SIM's software watchdog's time-out gives
    /// one (restart.md, "The watchdog"): RSR SW, the modules it resets
    /// reset, RESET driven for its 512 clocks.  While the board holds
    /// RESET low the chip is in reset already and this does nothing.
    /// Every board has the chip, so it always applies.
    fn reset(&mut self) -> bool {
        self.board.reset_for(ResetCause::Watchdog);
        true
    }

    /// What the panel shows now, drawn as `drawing`, the run doing as
    /// `run` says.
    pub(super) fn snapshot(&self, drawing: Drawing, run: Running) -> Snapshot {
        let now = self.board.now();
        let cycle = self.cycles(now);
        let indicators = self
            .up
            .parts
            .indicators
            .iter()
            .filter_map(|name| registry::indicators(self.board, name, cycle))
            .flatten()
            .collect();
        Snapshot {
            drawing,
            cycle,
            seconds: self.run_time().secs_f64(),
            indicators,
            controls: Controls {
                antenna: self
                    .up
                    .parts
                    .gps
                    .is_some()
                    .then_some(self.up.carried.antenna),
                warming: self
                    .up
                    .parts
                    .ocxo
                    .is_some()
                    .then(|| self.up.carried.warmth.warming(board_cycles(now))),
            },
            display: self
                .up
                .parts
                .front_panel
                .as_deref()
                .and_then(|name| front_panel::display(self.board, name)),
            run,
        }
    }

    /// What a test compares of two runs' boards: the CPU's registers
    /// and the RAM.
    #[cfg(test)]
    pub(super) fn fingerprint(&self) -> String {
        format!(
            "{:?} {:?}",
            self.board.chip().cpu().registers,
            self.board.memory("ram")
        )
    }

    /// The board, to look at.
    pub(super) fn board(&self) -> &Board<Mc68331> {
        self.board
    }

    /// The memory `name`'s bytes, if the board has it.
    pub(super) fn memory(&self, name: &str) -> Option<&[u8]> {
        self.board.memory(name).ok()
    }

    /// The memory `name`'s bytes to change, if the board has it.
    #[cfg(test)]
    pub(super) fn memory_mut(&mut self, name: &str) -> Option<&mut [u8]> {
        self.board.memory_mut(name).ok()
    }

    /// The board's snapshot (`Board::save`).
    pub(super) fn save_board(&self) -> Result<Vec<u8>, StateError> {
        self.board.save()
    }

    /// The board restored from `snapshot` (`Board::restore`), unchanged
    /// if it refuses.
    pub(super) fn restore_board(&mut self, snapshot: &[u8]) -> Result<(), StateError> {
        self.board.restore(snapshot)
    }

    /// What the power-up keeps off the board, as a snapshot holds it,
    /// beside what the run gives: `start_efc`, `time_code_off` and
    /// `last_reset`.
    pub(super) fn run_side(
        &self,
        start_efc: f64,
        time_code_off: TimeCodeOff,
        last_reset: Time,
    ) -> RunSide {
        RunSide {
            carried: self.up.carried.clone(),
            built: self.up.built.clone(),
            start_efc,
            alarm: self.up.alarm,
            next_position: self.up.next_position,
            next_truth: self.up.next_truth,
            time_code_off,
            last_reset,
        }
    }

    /// What the power-up keeps off the board taken from `run`, a
    /// snapshot's, the board restored to its time: the records traced
    /// now go on from where its run's were, or start as a power-up's
    /// would from now where its run did not trace them.  Refused unless
    /// the board's time and `run`'s start of the power-up come to
    /// `at`, the snapshot's time, and the times it keeps are no later
    /// than the next record's.
    pub(super) fn take_run_side(&mut self, run: RunSide, at: Time) -> Result<(), SnapshotError> {
        let now = self.board.now();
        let inconsistent = |what: &str| SnapshotError::Inconsistent(what.to_owned());
        if self.up.built != run.built {
            return Err(inconsistent("the power-up's start, not the board's"));
        }
        if run.carried.epoch.picos().checked_add(now.picos()) != Some(at.picos()) {
            return Err(inconsistent("the board's time, not the save's"));
        }
        let next_position = self.time(self.cycles(now) + POSITION_EVERY);
        let next_truth = Time::from_picos(now.picos().saturating_add(TRUTH_EVERY.picos()));
        if run.next_position.is_some_and(|at| at > next_position)
            || run.next_truth.is_some_and(|at| at > next_truth)
            || run.last_reset > now
        {
            return Err(inconsistent(
                "a record's or a reset's time past the board's",
            ));
        }
        if self.up.next_position.is_some() {
            self.up.next_position = Some(run.next_position.unwrap_or(now));
        }
        if self.up.next_truth.is_some() {
            let second = TRUTH_EVERY.picos();
            self.up.next_truth = Some(
                run.next_truth
                    .unwrap_or_else(|| Time::from_picos(now.picos().div_ceil(second) * second)),
            );
        }
        self.up.carried = run.carried;
        self.up.alarm = run.alarm;
        Ok(())
    }

    /// Whether the board has a front panel.
    pub(super) fn has_front_panel(&self) -> bool {
        self.up.parts.front_panel.is_some()
    }

    /// Sets the board's tracing as `trace` asks.
    fn trace(&mut self, trace: &TraceConfig) {
        let mut tracing = BoardTracing::default();
        tracing.bus_cycles = trace.traces(Traced::Devices) || !trace.watch.is_empty();
        tracing.exceptions = trace.traces(Traced::Exceptions);
        tracing.qspi = trace.traces(Traced::Qspi);
        tracing.pins = trace.traces(Traced::Pins);
        self.board.set_tracing(tracing);
        for &pc in &trace.watch_code {
            self.board.watch_code(Address(pc));
        }
        if trace.traces(Traced::Position) {
            self.up.next_position = Some(self.board.now());
        }
        self.up.serial = trace.traces(Traced::Serial);
        self.up.gps_serial = trace.traces(Traced::GpsSerial);
        if self.up.gps_serial
            && let Some(name) = &self.up.parts.gps
        {
            gps::trace_line(self.board, name);
        }
        if trace.traces(Traced::Truth) && self.up.parts.ocxo.is_some() {
            self.up.next_truth = Some(Time::ZERO);
        }
    }

    /// What the board traced, on standard error, its device accesses
    /// only at `watch`'s addresses if it names any, and where the CPU
    /// is, when traced.
    pub(super) fn write_trace(&mut self, watch: &[u32]) {
        let trace = self.board.take_trace();
        for record in trace.records {
            let watched = match &record {
                Record::BusCycle(device) => {
                    watch.is_empty()
                        || watch.iter().any(|&at| {
                            (device.address.0..device.address.0 + device.size.bytes()).contains(&at)
                        })
                }
                _ => true,
            };
            if watched {
                trace_line(&record);
            }
        }
        if let Some(at) = self.up.next_position
            && self.board.now() >= at
        {
            trace_line(&self.board.position_record());
            let next = self.cycles(self.board.now()) + POSITION_EVERY;
            self.up.next_position = Some(self.time(next));
        }
        self.write_truth();
        self.write_gps_line();
    }

    /// The synthetic GPS engine's line's serial records due by now, while
    /// traced: its bytes whose start bits the board has come to.
    fn write_gps_line(&mut self) {
        let Some(name) = self.up.parts.gps.as_deref().filter(|_| self.up.gps_serial) else {
            return;
        };
        for byte in gps::take_line(self.board, name) {
            self.trace_serial(GPS, byte.at, byte.sent, byte.byte);
        }
    }

    /// The truth records due by now: each second of board time the board
    /// has come to, from the oscillator's history, so that they do not
    /// depend on where the slices end.
    fn write_truth(&mut self) {
        let Some(name) = &self.up.parts.ocxo else {
            return;
        };
        let now = self.board.now();
        while let Some(at) = self.up.next_truth.filter(|&at| at <= now) {
            if let Some(truth) = ocxo::truth_at(self.board, name, at) {
                trace::emit(&Truth {
                    at: self.cycles(at),
                    time: at.picos(),
                    truth,
                });
            }
            self.up.next_truth = Some(at + TRUTH_EVERY);
        }
    }
}

/// The trace's header line, before its first record, when anything is
/// traced.
pub(super) fn trace_header(trace: &TraceConfig) {
    if trace.any() {
        trace::line(format_args!("{}", header(Mc68331::TYPE)));
    }
}

/// `record`'s line on standard error, prefixed with the chip's type.
fn trace_line(record: &impl Display) {
    trace::line(format_args!("{}", TraceLine::new(Mc68331::TYPE, record)));
}
