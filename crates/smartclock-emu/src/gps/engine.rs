//! The synthetic engine: smartclock-gps's engine held on the board's
//! clock.  It gives the engine what the firmware sends as it is read,
//! a second's record at each second's start (`Engine::second`), and
//! sends what the engine writes; a self-test's answer, which the engine
//! holds back, goes out when due (`Engine::poll`).  It makes the 1 PPS,
//! and so acts on the engine's pulse settings (`Engine::settings`): the
//! cable delay puts the pulse earlier, the pulse offset later, and the
//! pulse mode says whether it is put out at all.  A script's faults
//! displace or stop it after that (`pulse_faults`), give the error the
//! engine reports of it, and can silence the engine: it then sends
//! nothing and acts on nothing it is sent, running on.

use smartclock_gps::engine::Engine as OncoreEngine;
use smartclock_gps::engine::Options;
use smartclock_gps::engine::Output;
use smartclock_gps::engine::event::Events;
use smartclock_gps::engine::furuno::Engine as FurunoEngine;
use smartclock_gps::engine::saved::ConfigurationError;
use smartclock_gps::engine::settings::PulseMode;
use smartclock_gps::engine::settings::Settings;
use smartclock_gps::record::Antenna;
use smartclock_gps::record::RaimSolution;
use smartclock_gps::record::Record;
use smartclock_gps::record::Timing;
use smartclock_gps::units::Milliseconds;
use smartclock_gps::units::Nanoseconds;

use super::Config;
use super::Family;
use super::HeardHook;
use super::PICOSECONDS_PER_NANOSECOND;
use super::PICOSECONDS_PER_SECOND;
use super::Port;
use super::Pulse;
use super::PulseHook;
#[cfg(feature = "mc683xx")]
use super::position_noise::PositionNoise;
use super::pulse_faults::Faulted;
#[cfg(feature = "mc683xx")]
use super::pulse_faults::PulseFaults;
use super::scenario::ChangeError;
use super::scenario::GpsChange;
use super::sky::Sky;
use super::sky::StartError;
use crate::board::time::CPU_HZ;
use crate::board::time::Cycles;
use crate::line::FarEnd;
use crate::run::Alongside;
use crate::run::Flow;
use crate::script::Injected;
use crate::trace;

#[cfg(feature = "mc683xx")]
pub(crate) mod state;

/// Milliseconds a second, the engine's clock's unit.
const MILLISECONDS_PER_SECOND: u128 = 1000;
/// The CR LF each frame ends with, which the tap leaves out.
const LINE_END: usize = 2;

/// Why the synthetic engine cannot be made as configured.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    /// The saved configuration does not suit the engine's model.
    #[error("{0}")]
    Saved(#[from] ConfigurationError),
    /// The power-up time is past what GPS time counts.
    #[error(transparent)]
    Start(#[from] StartError),
    /// Options for an engine that has none: a GT-74 is neither deaf nor
    /// powered up configured.
    #[error(
        "a Furuno GT-74 takes no options: it answers, and powers up with no saved configuration"
    )]
    FurunoOptions,
}

/// What the engine writes in one call: its frames, in order.
#[derive(Debug, Default)]
struct Frames(Vec<Vec<u8>>);

impl Output for Frames {
    fn send(&mut self, frame: &[u8]) {
        self.0.push(frame.to_vec());
    }
}

/// The shared engine of the family the run names.
#[derive(Debug)]
enum Held {
    /// An Oncore, boxed for its size.
    Oncore(Box<OncoreEngine>),
    /// A Furuno GT-74, boxed for its size.
    Furuno(Box<FurunoEngine>),
}

impl Held {
    /// The engine `config` names, set up as it says.
    fn new(config: &Config) -> Result<Self, EngineError> {
        Ok(match config.engine.family {
            Family::Oncore(identity) => {
                Self::Oncore(Box::new(OncoreEngine::new(identity, config.options)?))
            }
            Family::Furuno(identity) if config.options == Options::DEFAULT => {
                Self::Furuno(Box::new(FurunoEngine::new(identity)))
            }
            Family::Furuno(_) => return Err(EngineError::FurunoOptions),
        })
    }

    /// What commands have set it to.
    fn settings(&self) -> Settings {
        match self {
            Self::Oncore(engine) => engine.settings(),
            Self::Furuno(engine) => engine.settings(),
        }
    }

    /// How long after a pulse its seconds begin, where that is not at
    /// the pulse: a GT-74's (`engine::furuno::SENTENCES_AFTER_PULSE`).
    fn sentences_after_pulse(&self) -> Option<Milliseconds<u16>> {
        match self {
            Self::Oncore(_) => None,
            Self::Furuno(engine) => Some(engine.sentences_after_pulse()),
        }
    }

    /// A second starts at `now`, `record` being what is known in it.  A
    /// GT-74 counts seconds, not milliseconds, and takes no `now`.
    fn second(&mut self, record: &Record, now: Milliseconds<u64>, out: &mut Frames) {
        match self {
            Self::Oncore(engine) => engine.second(record, now, out),
            Self::Furuno(engine) => engine.second(record, out),
        }
    }

    /// Sends what is due by `now`.  A GT-74 holds nothing back
    /// (`engine::furuno`, "Timing").
    fn poll(&mut self, now: Milliseconds<u64>, out: &mut Frames) {
        match self {
            Self::Oncore(engine) => engine.poll(now, out),
            Self::Furuno(_) => {}
        }
    }

    /// Answers the commands among `bytes`, and returns what they did.
    fn receive(
        &mut self,
        bytes: &[u8],
        record: &Record,
        now: Milliseconds<u64>,
        out: &mut Frames,
    ) -> Events {
        match self {
            Self::Oncore(engine) => engine.receive(bytes, record, now, out),
            Self::Furuno(engine) => engine.receive(bytes, record, out),
        }
    }

    /// When the next held-back answer is due, if one is.
    fn deadline(&self) -> Option<Milliseconds<u64>> {
        match self {
            Self::Oncore(engine) => engine.deadline(),
            Self::Furuno(_) => None,
        }
    }

    /// Whether the 1 PPS goes out under `record`, as the pulse mode says:
    /// an Oncore's (VP p. 104) never, always, while a satellite is
    /// tracked, or while Time RAIM also finds the time solution within
    /// its alarm limit; a GT-74's as its own `tps` reports it, which
    /// waits in modes 2 and 3 for the almanac, the offset to UTC and a
    /// first fix of four satellites under a PDOP of 6 (GT p. 47;
    /// `furuno::Engine::pulsing`).
    fn pulses(&self, record: &Record) -> bool {
        match self {
            Self::Furuno(engine) => engine.pulsing(record),
            Self::Oncore(engine) => match engine.settings().pulse_mode {
                PulseMode::Off => false,
                PulseMode::Always => true,
                PulseMode::Tracking => tracking(engine, record),
                PulseMode::Confirmed => {
                    tracking(engine, record)
                        && record
                            .derived
                            .raim
                            .is_some_and(|raim| raim.solution == RaimSolution::Ok)
                }
            },
        }
    }
}

/// Whether an Oncore tracks a satellite: fixing, its antenna heard, and
/// one heard at or above the mask and not ignored, as the engine's own
/// tracking has it.
fn tracking(engine: &OncoreEngine, record: &Record) -> bool {
    let settings = engine.settings();
    engine.fixing()
        && !matches!(record.antenna, Antenna::Open | Antenna::Shorted)
        && record.satellites.iter().any(|satellite| {
            satellite.signal.is_some()
                && i16::from(satellite.elevation.0) >= i16::from(settings.mask_angle.0)
                && !settings.ignore_list.contains(satellite.prn)
        })
}

/// What the current second's record was made under, which it keeps
/// until a second or a setting makes it again: an antenna taken off
/// mid-second leaves it as it was, as does a fault given then.
#[derive(Debug, Clone, Copy)]
struct Recorded {
    /// The engine's settings.
    settings: Settings,
    /// Whether the antenna was connected.
    antenna: bool,
    /// The next pulse's error a script's fault has it report, 0 for the
    /// sky's own.
    sawtooth: Nanoseconds<i8>,
}

impl Recorded {
    /// `sky`'s record of second `n` under it, `sky`'s antenna as it was.
    fn record(&self, sky: &Sky, n: u64) -> Record {
        let mut record = sky.record(n, &self.settings);
        if self.sawtooth != Timing::ZERO.sawtooth {
            record.timing.get_or_insert(Timing::ZERO).sawtooth = self.sawtooth;
        }
        record
    }
}

/// The synthetic engine.
pub(crate) struct Synthetic<P = FarEnd> {
    /// Its end of DUART channel A.
    far: P,
    /// How it was set up.
    config: Config,
    /// The engine.
    engine: Held,
    /// What it is told each second.
    sky: Sky,
    /// The current second's record.
    record: Record,
    /// What `record` was made under.
    recorded: Recorded,
    /// The next second to begin, counted from power-up.
    next_second: u64,
    /// The second whose 1 PPS is next, counted from power-up.
    next_pulse: u64,
    /// What each pulse is given to.
    hooks: Vec<PulseHook>,
    /// What each byte read from the firmware is given to.
    heard: Vec<HeardHook>,
    /// Copy what it sends to standard error.
    tap: bool,
    /// Bytes to put on the line as they come, past the engine's own
    /// messages: a script's write-gps steps.
    injected: Option<Injected>,
    /// What a script's faults do to its 1 PPS.
    faults: Faulted,
    /// Silent, by a script's fault: what it is sent goes to the hooks
    /// that hear it and no further, and what it sends nowhere.
    silent: bool,
}

impl<P> std::fmt::Debug for Synthetic<P> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Synthetic")
            .field("engine", &self.engine)
            .field("next_second", &self.next_second)
            .finish_non_exhaustive()
    }
}

impl<P: Port> Synthetic<P> {
    /// The engine on `far`, set up as `config` says, copying what it
    /// sends to standard error with `tap`.
    pub(crate) fn new(far: P, config: Config, tap: bool) -> Result<Self, EngineError> {
        let engine = Held::new(&config)?;
        let sky = Sky::new(config.position, config.start, config.leap_seconds)?;
        let recorded = Recorded {
            settings: engine.settings(),
            antenna: sky.antenna(),
            sawtooth: Timing::ZERO.sawtooth,
        };
        let record = recorded.record(&sky, 0);
        Ok(Self {
            far,
            config,
            engine,
            sky,
            record,
            recorded,
            next_second: 1,
            next_pulse: 1,
            hooks: Vec::new(),
            heard: Vec::new(),
            tap,
            injected: None,
            faults: Faulted::default(),
            silent: false,
        })
    }

    /// Its antenna connected, or not: disconnected, it hears nothing
    /// from its next second on (docs/emulator.md, "The controls").
    #[cfg(feature = "mc683xx")]
    pub(crate) fn set_antenna(&mut self, connected: bool) {
        self.sky.set_antenna(connected);
    }

    /// The noise on its position, from the current second on
    /// (`Sky::set_position_noise`).
    #[cfg(feature = "mc683xx")]
    pub(crate) fn set_position_noise(&mut self, noise: Option<PositionNoise>) {
        self.sky.set_position_noise(noise);
        self.make_record(self.next_second - 1);
    }

    /// Its sky changed by `changes`, on a run that started at UTC
    /// `run_start` (`Sky::set_changes`), from the current second on.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn set_changes(
        &mut self,
        run_start: jiff::Timestamp,
        changes: &[GpsChange],
    ) -> Result<(), ChangeError> {
        self.sky.set_changes(run_start, changes)?;
        self.make_record(self.next_second - 1);
        Ok(())
    }

    /// The faults on its 1 PPS at power-up, `faults`, the jitter drawn
    /// from `seed`, the error it reports from the current second on.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn set_pulse_faults(&mut self, faults: PulseFaults, seed: u64) {
        self.faults = Faulted::new(faults, seed);
        self.take_sawtooth();
        self.make_record(self.next_second - 1);
    }

    /// `fault` applied to its 1 PPS, from its next pulse on, or its next
    /// second's messages for the error they report: whether it is one of
    /// the 1 PPS's.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn fault_pulses(&mut self, fault: crate::fault::Fault) -> bool {
        self.faults.apply(fault)
    }

    /// Silent, or not: silent, from now on what the firmware sends it is
    /// heard and not acted on, and what it would send goes nowhere, its
    /// seconds, its pulses and its held-back answers going on.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn set_silent(&mut self, silent: bool) {
        self.silent = silent;
    }

    /// What faults do to its 1 PPS, as a power cycle carries them.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn pulse_faults(&self) -> PulseFaults {
        self.faults.faults()
    }

    /// Gives each pulse to `hook`, as it passes.
    pub(crate) fn on_pulse(&mut self, hook: PulseHook) {
        self.hooks.push(hook);
    }

    /// Gives what the firmware sends to `hook`, as it is read.
    pub(crate) fn on_heard(&mut self, hook: HeardHook) {
        self.heard.push(hook);
    }

    /// Sends what `injected` is given, as it comes, after what is due.
    pub(crate) fn on_injected(&mut self, injected: Injected) {
        self.injected = Some(injected);
    }

    /// Puts `bytes` on the line to the firmware as they are, after what
    /// it has sent.
    pub(crate) fn inject(&mut self, bytes: &[u8]) {
        if self.tap {
            trace::note(format_args!("gps > {} (injected)", bytes.escape_ascii()));
        }
        self.far.send(bytes);
    }

    /// When second `n` begins: at its start for an Oncore, whose
    /// messages follow the pulse they are of; for a GT-74
    /// `SENTENCES_AFTER_PULSE` after the pulse before it, its sentences
    /// being of the second the next pulse marks (`engine::furuno`,
    /// "Timing").
    fn second_at(&self, n: u64) -> Cycles {
        match self.engine.sentences_after_pulse() {
            None => Cycles(n * CPU_HZ),
            Some(after) => Cycles(
                n.saturating_sub(1) * CPU_HZ
                    + u64::try_from(
                        u128::from(after.0) * u128::from(CPU_HZ) / MILLISECONDS_PER_SECOND,
                    )
                    .unwrap_or(u64::MAX),
            ),
        }
    }

    /// `at` on the engine's clock, milliseconds from power-up.
    fn milliseconds(at: Cycles) -> Milliseconds<u64> {
        let milliseconds = u128::from(at.0) * MILLISECONDS_PER_SECOND / u128::from(CPU_HZ);
        Milliseconds(u64::try_from(milliseconds).unwrap_or(u64::MAX))
    }

    /// The first cycle at or after `at` on the engine's clock.
    fn cycles(at: Milliseconds<u64>) -> Cycles {
        let cycles = (u128::from(at.0) * u128::from(CPU_HZ)).div_ceil(MILLISECONDS_PER_SECOND);
        Cycles(u64::try_from(cycles).unwrap_or(u64::MAX))
    }

    /// Time moves on to `now`: what the firmware sent is given to the
    /// engine, the seconds passed begin, and what is due goes out.
    pub(crate) fn advance(&mut self, now: Cycles) {
        let at = Self::milliseconds(now);
        let mut frames = Frames::default();
        let mut received = [0; 64];
        while let count @ 1.. = self.far.receive(&mut received) {
            let bytes = &received[..count];
            for hook in &mut self.heard {
                hook(bytes);
            }
            if self.silent {
                continue;
            }
            let events = self.engine.receive(bytes, &self.record, at, &mut frames);
            if !events.is_empty() {
                // a setting the sky acts on, from this second on
                self.make_record(self.next_second - 1);
            }
        }
        // the seconds and the pulses passed, in their order, so that a
        // pulse is put out under its second's record
        loop {
            let second = self.second_at(self.next_second);
            let pulse = self.pulse_at(self.next_pulse);
            match pulse {
                Some(pulse) if pulse.cycles() <= now && pulse.cycles() < second => {
                    if self.engine.pulses(&self.record) && !self.faults.absent() {
                        for hook in &mut self.hooks {
                            hook(&pulse);
                        }
                    }
                    self.next_pulse += 1;
                    self.faults.passed();
                }
                // a pulse moved before power-up is none
                None if self.next_pulse < self.next_second => {
                    self.next_pulse += 1;
                    self.faults.passed();
                }
                _ if second <= now => {
                    self.take_sawtooth();
                    self.make_record(self.next_second);
                    self.engine
                        .second(&self.record, Self::milliseconds(second), &mut frames);
                    self.next_second += 1;
                }
                _ => break,
            }
        }
        self.engine.poll(at, &mut frames);
        let injected = self
            .injected
            .as_ref()
            .map(|injected| std::mem::take(&mut *injected.borrow_mut()))
            .unwrap_or_default();
        if self.silent {
            return;
        }
        for frame in frames.0 {
            self.send(&frame);
        }
        if !injected.is_empty() {
            self.inject(&injected);
        }
    }

    /// The next pulse's error to report taken as the faults have it now.
    fn take_sawtooth(&mut self) {
        self.recorded.sawtooth = Nanoseconds(self.faults.faults().sawtooth);
    }

    /// The record of second `n` from power-up made, under the engine's
    /// settings and the antenna now, and the pulse's error as last taken
    /// (`take_sawtooth`).
    fn make_record(&mut self, n: u64) {
        self.recorded = Recorded {
            settings: self.engine.settings(),
            antenna: self.sky.antenna(),
            ..self.recorded
        };
        self.record = self.recorded.record(&self.sky, n);
    }

    /// Sends a frame to the firmware.
    fn send(&mut self, frame: &[u8]) {
        if self.tap {
            trace::note(format_args!(
                "gps > {}",
                frame[..frame.len().saturating_sub(LINE_END)].escape_ascii()
            ));
        }
        self.far.send(frame);
    }

    /// Its port.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn port(&mut self) -> &mut P {
        &mut self.far
    }

    /// Its port, as it stands.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn far(&self) -> &P {
        &self.far
    }

    /// The current second's record.
    #[cfg(test)]
    pub(crate) fn record(&self) -> &Record {
        &self.record
    }

    /// Second `n`'s 1 PPS as the pulse settings place it: its start,
    /// less the cable delay (`@@Az`, VP p. 68), plus the pulse offset
    /// (`@@Ay`, VP p. 66), and displaced as the faults say.  `None` for
    /// one before power-up.
    fn pulse_at(&self, n: u64) -> Option<Pulse> {
        let settings = self.engine.settings();
        let picoseconds =
            |nanoseconds: u32| i128::from(nanoseconds) * i128::from(PICOSECONDS_PER_NANOSECOND);
        let at = i128::from(n) * i128::from(PICOSECONDS_PER_SECOND)
            + picoseconds(settings.pulse_offset.0)
            - picoseconds(settings.cable_delay.0)
            + self.faults.displacement();
        u64::try_from(at)
            .ok()
            .map(|picoseconds| Pulse { picoseconds })
    }

    /// The next pulse, wherever it falls, put out or not: an event of
    /// its own on mc683xx's board time.
    #[cfg(feature = "mc683xx")]
    pub(crate) fn next_pulse(&self) -> Option<Pulse> {
        self.pulse_at(self.next_pulse)
    }

    /// When it next acts by itself: the next second's start, or a pulse
    /// or a held-back answer falling due before it.
    pub(crate) fn next_due(&self) -> Cycles {
        let second = self.second_at(self.next_second);
        let pulse = self.pulse_at(self.next_pulse).map(Pulse::cycles);
        self.engine
            .deadline()
            .map(Self::cycles)
            .into_iter()
            .chain(pulse)
            .fold(second, Cycles::min)
    }
}

/// The engine runs alongside the board, its seconds and its pulses
/// ending slices, so that each 1 PPS reaches the board at its own
/// cycle, before the board's devices move past it.
impl<P: Port> Alongside for Synthetic<P> {
    fn advance(&mut self, now: Cycles) -> Flow {
        Self::advance(self, now);
        Flow::Continue
    }

    fn next_event(&self) -> Option<Cycles> {
        let second = self.second_at(self.next_second);
        Some(
            self.pulse_at(self.next_pulse)
                .map_or(second, |pulse| pulse.cycles().min(second)),
        )
    }
}

/// On mc683xx's time a held-back answer due before the next second is
/// an event of its own: the machine above advances what runs alongside
/// after every slice, mc683xx only at its events.
#[cfg(feature = "mc683xx")]
impl<P: Port> mc683xx_modules::peripheral::Timed for Synthetic<P> {
    fn next_event(&self) -> Option<mc683xx_cpu32::Cycle> {
        Some(mc683xx_cpu32::Cycle::from_clocks(self.next_due().0))
    }

    fn advance(&mut self, now: mc683xx_cpu32::Cycle) {
        Self::advance(self, Cycles(now.clocks()));
    }
}
