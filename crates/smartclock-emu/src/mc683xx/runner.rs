//! The run side of the mc683xx run: the board, a power-up at a time
//! (`Powered`), run between the turns of what outlives a power cycle:
//! the lines bound to the board's endpoints, what runs alongside on the
//! run's clock (the host port's script or standard input), the keys and
//! controls given and not yet applied, the pacing and the panel page.
//!
//! The host steps it (`Step`): deterministically, a slice of `SLICE` at
//! most at a time, each ending at the next of what runs alongside, the
//! run's end and the external 1 PPS's edges (`Runner::step_until`); or
//! paced, a frame at a time, to the board time due by the host's clock,
//! in mc683xx's quanta (`Runner::step_frame`).  Either way a slice's end,
//! or a quantum's, takes its steps in one order (`Side::slice_end`).

use std::cell::Cell;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use mc683xx_board::pacing::QUANTUM;
use mc683xx_board::signal::Kind;
use mc683xx_board::time::Span;
use mc683xx_board::time::Time;
use mc683xx_cpu32::Halt;
use mc683xx_cpu32::Stop;
use smartclock::types::Framing;

use super::Error;
use super::KeptEeprom;
use super::Step;
use super::endpoints::ALARM;
use super::endpoints::Bound;
use super::endpoints::GPS_PPS;
use super::load::Loaded;
use super::lock;
use super::lock::Definition;
use super::page::Page;
use super::powered::Applied;
use super::powered::Live;
use super::powered::Powered;
use super::powered::trace_header;
use super::snapshot;
use super::snapshot::Header;
use super::snapshot::Opened;
use super::snapshot::RunSide;
use super::snapshot::SnapshotError;
use super::time_code::TimeCodeOff;
use crate::board::front_panel::Key;
use crate::config::ConfigError;
use crate::config::GpsSource;
use crate::config::RunConfig;
use crate::control::Stimulus;
use crate::fast_forward::LOCK_LIMIT;
use crate::fast_forward::Phase;
use crate::fast_forward::Report;
use crate::fast_forward::Target;
use crate::host::Ports;
use crate::host::host_side;
use crate::host::sci_line;
use crate::host::serve;
use crate::line::Line;
use crate::names::Named as _;
use crate::panel::RunRequest;
use crate::panel::state::Drawing;
use crate::panel::state::Running;
use crate::ports::GPS;
use crate::ports::HOST;
use crate::ports::SCI;
use crate::run::Alongsides;
use crate::run::BEHIND;
use crate::run::Factor;
use crate::run::Flow;
use crate::run::Halted;
use crate::run::OWED_MOST;
use crate::run::SLICE;
use crate::run::Speed;
use crate::run::no_front_panel;
use crate::script::Heard;
use crate::script::Injected;
use crate::script::ScriptWiring;
use crate::trace;

/// Why mc683xx's CPU halted, in words, as the Unicorn core gives its
/// reasons.
fn halt_reason(halt: Halt) -> String {
    match halt {
        Halt::DoubleBusFault => "a double bus fault".to_owned(),
        // a reason this runner does not know of, as mc683xx names it
        other => other.to_string(),
    }
}

/// Picoseconds a nanosecond.
const PICOSECONDS_PER_NANOSECOND: u64 = 1000;

/// `picoseconds` of board time as the host's clock counts it, rounded up
/// to its nanosecond, so that a frame given the reading this much after
/// another's runs at least that far.
fn wall_of(picoseconds: u64) -> Duration {
    Duration::from_nanos(picoseconds.div_ceil(PICOSECONDS_PER_NANOSECOND))
}

/// `picoseconds` of board time as the host's clock counts it at
/// `factor` board seconds a wall second, rounded up to its nanosecond
/// as `wall_of` rounds; exact, in integers, at real time.
fn wall_at(picoseconds: u64, factor: Factor) -> Duration {
    if factor == Factor::REAL_TIME {
        return wall_of(picoseconds);
    }
    // a frame's span, far inside f64's exact integers
    let nanoseconds =
        (picoseconds as f64 / PICOSECONDS_PER_NANOSECOND as f64 / f64::from(factor)).ceil();
    Duration::from_nanos(nanoseconds as u64)
}

/// `span` of board time as a `Duration`, to its nanosecond.
fn duration(span: Span) -> Duration {
    Duration::from_nanos(span.picos() / PICOSECONDS_PER_NANOSECOND)
}

/// `wall` on the host's clock as board time at `factor` board seconds a
/// wall second, as mc683xx's pacer counts it.
fn board_at(wall: Duration, factor: Factor) -> Span {
    Span::from_secs_f64(wall.as_secs_f64() * f64::from(factor))
}

/// The run.
#[derive(Debug)]
pub(super) struct Runner {
    /// The board, this power-up's.
    powered: Powered,
    /// What outlives it.
    side: Side,
}

/// What outlives a power cycle.
#[derive(Debug)]
struct Side {
    /// What the run is.
    config: RunConfig,
    /// The board file as the run read it at its start, which each
    /// power-up's board is built from.
    loaded: Loaded,
    /// The endpoints bound to lines.
    lines: Vec<Bound>,
    /// Whether the board has the alarm output's endpoint.
    alarm_bound: bool,
    /// What runs off the board on the run's clock: the host port's
    /// script or standard input.
    alongside: Alongsides,
    /// The keys a script pressed, for the front panel.
    keys: Rc<RefCell<Vec<Key>>>,
    /// The controls and faults a script gave, for the run.
    controls: Rc<RefCell<Vec<Stimulus>>>,
    /// The controls and faults given and not yet applied: those after a
    /// power cycle wait for the board it builds.
    pending: VecDeque<Stimulus>,
    /// What the GPS engine was sent, for a script's expect-gps steps:
    /// none without a script, which nothing would read.
    gps_heard: Option<Heard>,
    /// What a script's write-gps steps put on the GPS engine's line.
    gps_injected: Injected,
    /// The panel page, with `--panel`.
    page: Option<Page>,
    /// `--time-code-off`'s command, where it stands in this power-up.
    time_code_off: TimeCodeOff,
    /// When the run stops by itself, board time since its start, if it
    /// does: `--stop-after`'s.
    until: Option<Time>,
    /// The host's clock reading the last frame was given and the board
    /// time it ended at, a point on the board's pacing, which runs at
    /// the run's speed from it: none before this power-up's first
    /// frame, or after a deterministic step or a change of speed, each
    /// of which starts the pacing again.
    paced: Option<(Duration, Time)>,
    /// Whether the board has been reported behind the host's clock.
    behind: bool,
    /// Whether the run has ended.
    ended: bool,
    /// The board's lock, if the emulator knows how it shows
    /// (`lock::DEFINITIONS`).
    lock: Option<Definition>,
    /// When this power-up last reset, on its board time: the power-on,
    /// a watchdog's or the reset control's.
    last_reset: Time,
    /// The fast-forward going, if one is.
    forwarding: Option<Forwarding>,
    /// The run's last fast-forward, as a host is told of it.
    report: Option<Report>,
    /// What the page asked of the run, taken at a slice's end and given
    /// at the frame's.
    requests: Vec<RunRequest>,
    /// Whether a host's own sequence sets the run's speed, for the page.
    automatic: bool,
    /// The snapshots asked for and not yet taken: `--save-state`'s and
    /// the script's save steps' taken into it.
    saves: Vec<Due>,
    /// The script's save steps' files, taken into `saves` at their
    /// steps' time.
    asked_saves: Rc<RefCell<Vec<PathBuf>>>,
    /// The line of the script's first save step, if it has one.
    save_line: Option<usize>,
    /// The bytes the image fills each memory with that it fills, by
    /// name, as a power-up's board has them: a memory whose bytes
    /// differ when a snapshot is saved, the firmware rewrote.
    pristine: Vec<(String, Vec<u8>)>,
}

/// A snapshot asked for and not yet taken.
#[derive(Debug, Clone, PartialEq)]
struct Due {
    /// The file it is written to.
    path: PathBuf,
    /// Board time since the run's start it is due at.
    at: Time,
}

/// A fast-forward going.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Forwarding {
    /// What it runs to.
    target: Target,
    /// The speed set before it, which the run goes back to.
    resume: Speed,
    /// Board time since the run's start it started at.
    from: Time,
    /// Board time since the run's start it ends at: its target's, or
    /// the lock's limit.
    until: Time,
}

/// What the end of a slice, or of a frame's quantum, leaves the run.
#[derive(Debug, Clone, PartialEq, Eq)]
struct SliceEnd {
    /// Whether it goes on, as what runs alongside says.
    flow: Flow,
    /// Whether a control given is a power cycle, the controls after it
    /// left for the board it builds.
    power_cycle: bool,
    /// How the fast-forward going ended at it, if it did.
    forwarded: Option<Phase>,
    /// Whether the page asked something of the run, which the frame
    /// ends for.
    asked: bool,
}

impl Runner {
    /// The run of `config` on `powered`, built from `loaded`, the board's
    /// endpoints bound to the lines `config` serves, their far ends
    /// `ports`', and its power-up's reset reported.
    pub(super) fn new(
        config: RunConfig,
        loaded: Loaded,
        powered: Powered,
        ports: &mut dyn Ports,
    ) -> Result<Self, Error> {
        let mut runner = Self::bind(config, loaded, powered, ports)?;
        runner.powered_on();
        Ok(runner)
    }

    /// The run of `config` on `powered`, built from `loaded`, the board's
    /// endpoints bound to the lines `config` serves, their far ends
    /// `ports`', the trace's header written: nothing reported of the
    /// board yet.
    fn bind(
        config: RunConfig,
        loaded: Loaded,
        powered: Powered,
        ports: &mut dyn Ports,
    ) -> Result<Self, Error> {
        let keys = Rc::new(RefCell::new(Vec::new()));
        let controls = Rc::new(RefCell::new(Vec::new()));
        let asked_saves = Rc::new(RefCell::new(Vec::new()));
        // seconds of board time, to the picosecond
        let until = config
            .until
            .map(|until| Time::from_secs_f64(until.seconds()));
        let lock = lock::definition(loaded.name());
        let mut runner = Self {
            powered,
            side: Side {
                lines: Vec::new(),
                alarm_bound: false,
                alongside: Alongsides::default(),
                keys: Rc::clone(&keys),
                controls: Rc::clone(&controls),
                asked_saves: Rc::clone(&asked_saves),
                save_line: None,
                pending: VecDeque::new(),
                gps_heard: config.scripted().then(Heard::default),
                gps_injected: Injected::default(),
                page: None,
                time_code_off: TimeCodeOff::new(config.time_code_off),
                until,
                paced: None,
                behind: false,
                ended: false,
                lock,
                last_reset: Time::ZERO,
                forwarding: None,
                report: None,
                requests: Vec::new(),
                automatic: false,
                saves: config
                    .save_state
                    .iter()
                    .map(|save| Due {
                        path: save.path.clone(),
                        at: Time::from_secs_f64(save.at),
                    })
                    .collect(),
                pristine: Vec::new(),
                config,
                loaded,
            },
        };
        let pristine = {
            let live = runner.powered.live();
            runner
                .side
                .loaded
                .imaged_memories()
                .into_iter()
                .filter_map(|name| {
                    live.memory(&name)
                        .map(|bytes| (name.clone(), bytes.to_vec()))
                })
                .collect()
        };
        runner.side.pristine = pristine;
        for external in runner.powered.live().externals() {
            let side = &mut runner.side;
            let serial = external.kind == Kind::Serial;
            match external.name.as_str() {
                HOST if serial => {
                    let host = Line::new(HOST, side.config.tap);
                    let keys = Rc::clone(&keys);
                    let controls = Rc::clone(&controls);
                    let asked_saves = Rc::clone(&asked_saves);
                    let wiring = ScriptWiring {
                        keys: Some(Box::new(move |key| keys.borrow_mut().push(key))),
                        controls: Some(Box::new(move |control| {
                            controls.borrow_mut().push(control);
                        })),
                        gps_heard: side.gps_heard.as_ref().map(Rc::clone),
                        gps_injected: Some(Rc::clone(&side.gps_injected)),
                        saves: Some(Box::new(move |path| asked_saves.borrow_mut().push(path))),
                    };
                    let host_side =
                        host_side(&side.config, ports, side.loaded.files(), &host, wiring)?;
                    if let Some(alongside) = host_side.alongside {
                        side.alongside.push(alongside);
                    }
                    side.save_line = host_side.save_line;
                    side.bind(HOST, host, side.config.model.host_framing());
                }
                SCI if serial => {
                    let sci = sci_line(&side.config, ports)?;
                    serve(ports, side.config.sci_address(), sci.clone())?;
                    side.bind(SCI, sci, Framing::EightNone);
                }
                GPS if serial => {
                    let gps = Line::new(GPS, side.config.tap);
                    if let GpsSource::External(address) = &side.config.gps {
                        serve(ports, address, gps.clone())?;
                    }
                    side.bind(GPS, gps, Framing::EightNone);
                }
                GPS_PPS if external.kind == Kind::Edge && external.direction.drives() => {
                    runner.powered = runner.powered.pulsed(side.config.pacing);
                }
                // a level the board drives: reported, not bound
                ALARM if external.kind == Kind::Logic && !external.direction.drives() => {
                    side.alarm_bound = true;
                }
                other => trace::note(format_args!(
                    "the board's endpoint {other}, {} {:?}, is not bound",
                    external.kind, external.direction
                )),
            }
        }
        let side = &runner.side;
        if let Some(option) = side.config.sci_asked()
            && !side.lines.iter().any(|bound| bound.name == SCI)
        {
            return Err(Error::NoSci {
                option,
                board: side.config.board.clone(),
            });
        }
        trace_header(&side.config.trace);
        Ok(runner)
    }

    /// The run of `config` on `powered`, built from `loaded`, its lines
    /// bound as `new` binds them, then its board restored from
    /// `opened`'s and what the run keeps off the board from `run`, its
    /// run's side, as the snapshot's run had them: a script goes on
    /// from now (docs/emulator.md, "Snapshots").
    pub(super) fn restore(
        config: RunConfig,
        loaded: Loaded,
        powered: Powered,
        ports: &mut dyn Ports,
        opened: &Opened<'_>,
        run: RunSide,
    ) -> Result<Self, Error> {
        let mut runner = Self::bind(config, loaded, powered, ports)?;
        let side = &mut runner.side;
        let board = snapshot::splice(opened.board, &opened.header.elided, &side.config.image)?;
        let mut live = runner.powered.live();
        live.restore_board(&board).map_err(SnapshotError::Board)?;
        side.time_code_off = run.time_code_off;
        side.last_reset = run.last_reset;
        live.take_run_side(run, opened.header.at)?;
        let clocks = live.clocks();
        side.alongside.started(clocks.run);
        trace::note(format_args!(
            "snapshot cycle={} at={} step=restore",
            clocks.cycle.0,
            live.run_time().secs_f64()
        ));
        Ok(runner)
    }

    /// The run's state as a snapshot (docs/emulator.md, "Snapshots"):
    /// refused for a run whose state is not saved, or while something
    /// is in flight between the host and the board.  What the firmware
    /// sent the synthetic engine is taken for the script first, as the
    /// next step's end would take it.
    pub(super) fn save(&mut self) -> Result<Vec<u8>, SnapshotError> {
        self.side.config.check_savable()?;
        if let Some(busy) = self.side.busy() {
            return Err(SnapshotError::Busy(busy));
        }
        let mut live = self.powered.live();
        self.side.hear_gps(&mut live);
        let blob = live.save_board().map_err(SnapshotError::Board)?;
        let (board, elided) = snapshot::elide(&blob, &self.side.config.image);
        let kept: Vec<String> = self
            .side
            .pristine
            .iter()
            .filter(|(name, image)| live.memory(name).is_some_and(|now| now != image.as_slice()))
            .map(|(name, _)| name.clone())
            .collect();
        for memory in &kept {
            trace::note(format_args!(
                "the firmware rewrote memory {memory}: the snapshot holds the bytes it wrote"
            ));
        }
        let at = live.run_time();
        let loaded = &self.side.loaded;
        let header = Header::new(&self.side.config, loaded.digest(), at, elided, kept);
        let run = live.run_side(
            loaded.start_efc(),
            self.side.time_code_off,
            self.side.last_reset,
        );
        Ok(snapshot::write(&header, &run, &board))
    }

    /// The snapshots due by now taken, once nothing is in flight
    /// between the host and the board, the lines' bytes given it first,
    /// and each written to its file: one waits on otherwise, for the
    /// next step's end.
    fn save_due(&mut self) -> Result<(), Error> {
        let now = self.powered.live().run_time();
        let asked: Vec<PathBuf> = self.side.asked_saves.borrow_mut().drain(..).collect();
        self.side
            .saves
            .extend(asked.into_iter().map(|path| Due { path, at: now }));
        if !self.side.saves.iter().any(|due| due.at <= now) {
            return Ok(());
        }
        self.side.feed(&mut self.powered.live())?;
        if self.side.busy().is_some() {
            return Ok(());
        }
        let bytes = self.save()?;
        let (due, later) = std::mem::take(&mut self.side.saves)
            .into_iter()
            .partition(|due| due.at <= now);
        self.side.saves = later;
        let cycle = self.powered.live().clocks().cycle;
        for Due { path, .. } in due {
            self.side
                .loaded
                .files()
                .write(&path, &bytes)
                .map_err(|source| SnapshotError::Write {
                    path: path.clone(),
                    source,
                })?;
            trace::note(format_args!(
                "snapshot cycle={} at={} step=save file={}",
                cycle.0,
                now.secs_f64(),
                path.display()
            ));
        }
        Ok(())
    }

    /// The first snapshot asked for and not taken, board time since the
    /// run's start, if any is.
    pub(super) fn unsaved(&mut self) -> Option<Time> {
        let asked =
            (!self.side.asked_saves.borrow().is_empty()).then(|| self.powered.live().run_time());
        self.side.saves.iter().map(|due| due.at).chain(asked).min()
    }

    /// The power-up's reset reported as the board is built, before
    /// anything is fed to it or traced from it, so that its power-on
    /// record, whose `run_time` places the power-up on the run's clock,
    /// precedes every other record of the power-up.
    fn powered_on(&mut self) {
        let reset = self.powered.live().report_events();
        self.side.time_code_off.after(&[], reset);
    }

    /// The EEPROM as it stands, when it is in memory.
    pub(super) fn eeprom(&mut self) -> Result<Option<KeptEeprom>, Error> {
        self.powered.live().eeprom()
    }

    /// Whether the board shows its lock now (`lock::locked`), for a
    /// test.
    #[cfg(test)]
    pub(super) fn lock_shown(&mut self) -> bool {
        let reset = self.side.last_reset;
        self.side
            .lock
            .is_some_and(|lock| lock::locked(lock.indication, &self.powered.live(), reset))
    }

    /// The board, for a test to look at.
    #[cfg(test)]
    pub(super) fn live(&mut self) -> Live<'_> {
        self.powered.live()
    }

    /// The line of the script's first save step, if it has one.
    pub(super) fn save_line(&self) -> Option<usize> {
        self.side.save_line
    }

    /// What the run is.
    pub(super) fn config(&self) -> &RunConfig {
        &self.side.config
    }

    /// The run serving the panel page as `--panel` asks, by `ports`, the
    /// model's front panel drawn, its console named for the run's
    /// start, `started`.
    pub(super) fn with_panel(
        mut self,
        ports: &mut dyn Ports,
        started: jiff::Timestamp,
    ) -> Result<Self, Error> {
        if let Some(address) = &self.side.config.panel {
            let live = self.powered.live();
            let drawing = Drawing::of(self.side.config.model, live.has_front_panel());
            let first = live.snapshot(drawing, self.side.running());
            self.side.page = Some(Page::serve(
                address,
                ports,
                first,
                &self.side.config.host,
                self.side.host(),
                started,
            )?);
        }
        Ok(self)
    }

    /// The run deterministically, a slice at a time, to `target`, board
    /// time since the run's start, or until it ends, or forever.
    pub(super) fn step_until(mut self, target: Option<Time>) -> Result<(Self, Step), Error> {
        if self.side.ended {
            return Ok((self, Step::Ended));
        }
        self.side.paced = None;
        loop {
            self.save_due()?;
            let mut live = self.powered.live();
            let now = live.now();
            let until = self.side.until.map(|until| live.since_power_up(until));
            if until.is_some_and(|until| now >= until) {
                return Ok((self.end(None), Step::Ended));
            }
            let bound = target.map(|target| live.since_power_up(target));
            if bound.is_some_and(|bound| now >= bound) {
                return Ok((
                    self,
                    Step::Running {
                        behind: Duration::ZERO,
                        dropped: Duration::ZERO,
                    },
                ));
            }
            self.side.feed(&mut live)?;
            let slice = self
                .side
                .events(&live)
                .chain(bound)
                .fold(live.time(live.cycles(now) + SLICE), Time::min)
                .max(now + Span::from_picos(1));
            let outcome = live.run_until(slice)?;
            let end = self.side.slice_end(&mut live, &outcome.stop)?;
            let (runner, flow) = self.finish_slice(end)?;
            self = runner;
            self.give_requests();
            match outcome.stop {
                Stop::Budget | Stop::Stopped => {}
                // a hook, a stop asked, or one this runner does not
                // know of, ends the run
                _ => return Ok((self.end(Some(outcome)), Step::Ended)),
            }
            match flow {
                Flow::Continue => {}
                Flow::Stop => {
                    // a save step just before the stop
                    self.save_due()?;
                    return Ok((self.end(Some(outcome)), Step::Ended));
                }
                Flow::Fail(why) => return Err(Error::Failed(why)),
            }
        }
    }

    /// A frame of the paced run, to the board time due by the host's
    /// clock reading `wall` (`Board::run_frame_with`), no more than
    /// `most` of board time, and no further than the next of the
    /// run's own times: what runs alongside's next step, the run's end
    /// and the external 1 PPS's next edge, each of which a frame ends at
    /// so that it is taken at its time.  Before each quantum, the last
    /// one's end (`Side::slice_end`) and the lines' bytes onto the
    /// board; a power cycle given ends the frame there, for the board
    /// built again.  At `Speed::Max` the board goes flat out, `most`
    /// of it, to the next of those times at the latest.  Paced, what
    /// `most` leaves due is owed, and the next frames run it, each still
    /// no more than `most`, until the host's clock it is due by is more
    /// than `OWED_MOST` behind `wall`: a host away or one that cannot
    /// keep up.  The frame then runs `most` and drops the rest, and says
    /// how much board time it dropped.
    pub(super) fn step_frame(mut self, wall: Duration, most: Span) -> Result<(Self, Step), Error> {
        if self.side.ended {
            return Ok((self, Step::Ended));
        }
        self.save_due()?;
        let speed = self.side.config.speed;
        let paced = self.side.paced;
        let (given, most, flat_out_end, dropping) = {
            let mut live = self.powered.live();
            let now = live.now();
            let until = self.side.until.map(|until| live.since_power_up(until));
            if until.is_some_and(|until| now >= until) {
                return Ok((self.end(None), Step::Ended));
            }
            // the edges due now out first, so that the next is the next
            self.side.feed(&mut live)?;
            let event = self.side.events(&live).filter(|&at| at > now).min();
            match (speed, paced, event) {
                // as a deterministic slice ends: at the next time, or a
                // picosecond on for one due now and not yet taken
                (Speed::Max, _, _) => {
                    let next = self.side.events(&live).min();
                    let most = next
                        .map_or(most, |next| most.min(next.since(now)))
                        .max(Span::from_picos(1));
                    (wall, most, Some(now + most), false)
                }
                (Speed::Times(factor), Some((at, from)), event) => {
                    let event = event.map_or(wall, |event| {
                        at.saturating_add(wall_at(event.since(from).picos(), factor))
                    });
                    let budgeted = at.saturating_add(wall_at(most.picos(), factor));
                    if wall.saturating_sub(budgeted) > OWED_MOST {
                        (wall.min(event), most, None, true)
                    } else {
                        // the board's pacing, mc683xx's, rounds as this
                        // runner does not: a quantum's room for it, so
                        // that what is owed is never dropped
                        let room =
                            Span::from_picos(most.picos().saturating_add(QUANTUM.get().picos()));
                        (wall.min(budgeted).min(event), room, None, false)
                    }
                }
                _ => (wall, most, None, false),
            }
        };
        let Self { powered, side } = &mut self;
        let mut first = true;
        let mut cut: Option<Result<SliceEnd, Error>> = None;
        let outcome = powered.run_frame(given, most, |live| {
            if !first {
                // flat out, a time a quantum's end brought before the
                // frame's end, a script's next step, ends the frame
                // there, for the next to end at it
                let sooner = |side: &Side, live: &Live<'_>| {
                    flat_out_end.is_some_and(|end| side.events(live).any(|at| at < end))
                };
                match side.slice_end(live, &Stop::Budget) {
                    Ok(end)
                        if end.power_cycle
                            || end.forwarded.is_some()
                            || end.asked
                            || !side.asked_saves.borrow().is_empty()
                            || end.flow != Flow::Continue
                            || sooner(side, live) =>
                    {
                        cut = Some(Ok(end));
                        return ControlFlow::Break(());
                    }
                    Ok(_) => side.publish(live, false),
                    Err(error) => {
                        cut = Some(Err(error));
                        return ControlFlow::Break(());
                    }
                }
            }
            first = false;
            match side.feed(live) {
                Ok(()) => ControlFlow::Continue(()),
                Err(error) => {
                    cut = Some(Err(error));
                    ControlFlow::Break(())
                }
            }
        })?;
        let cut = cut.transpose()?;
        let cut_short = cut.is_some();
        let end = match cut {
            Some(end) => end,
            None => self
                .side
                .slice_end(&mut self.powered.live(), &outcome.stop)?,
        };
        let power_cycle = end.power_cycle;
        let forwarded = end.forwarded;
        let (mut runner, flow) = self.finish_slice(end)?;
        let reached = runner.powered.live().now();
        // a frame cut short reached the board time due at a reading
        // before the one given, and owes the rest
        runner.side.paced = (!power_cycle).then(|| match (speed, paced) {
            (Speed::Times(factor), Some((at, from))) if cut_short && !dropping => (
                at.saturating_add(wall_at(reached.since(from).picos(), factor))
                    .min(given),
                reached,
            ),
            _ => (given, reached),
        });
        if let Some(phase) = forwarded {
            runner.end_fast_forward(phase);
        }
        runner.give_requests();
        if !cut_short && !matches!(outcome.stop, Stop::Budget | Stop::Stopped) {
            return Ok((runner.end(Some(outcome)), Step::Ended));
        }
        match flow {
            Flow::Continue => {}
            Flow::Stop => {
                // a save step just before the stop
                runner.save_due()?;
                return Ok((runner.end(Some(outcome)), Step::Ended));
            }
            Flow::Fail(why) => return Err(Error::Failed(why)),
        }
        let behind = wall.saturating_sub(given);
        runner.side.note_behind(behind);
        let dropped = match (speed, paced) {
            (Speed::Times(factor), Some((at, from))) if dropping && !cut_short && !power_cycle => {
                let due = from + board_at(given.saturating_sub(at), factor);
                duration(due.since(from + most))
            }
            _ => Duration::ZERO,
        };
        Ok((runner, Step::Running { behind, dropped }))
    }

    /// How far the board is behind the host's clock reading `wall`,
    /// taken after a frame: how long before `wall` the board time it
    /// has come to was due at the run's speed; zero at `Speed::Max`,
    /// which keeps to no clock, and before the pacing starts.  Said
    /// once a run, past `BEHIND`.
    pub(super) fn behind(&mut self, wall: Duration) -> Duration {
        let behind = match (self.side.config.speed, self.side.paced) {
            (Speed::Times(_), Some((given, _))) => wall.saturating_sub(given),
            _ => Duration::ZERO,
        };
        self.side.note_behind(behind);
        behind
    }

    /// The run at `speed` from its next frame: the board's pacing
    /// starts again from where it is.
    pub(super) fn set_speed(&mut self, speed: Speed) -> Result<(), ConfigError> {
        self.side.config.check_speed(speed)?;
        if self.side.forwarding.is_some() {
            self.end_fast_forward(Phase::Canceled);
        }
        self.pace_at(speed);
        Ok(())
    }

    /// The run flat out from its next frame until `target` holds, then
    /// at the speed set before; one going takes the new target, the
    /// speed set before it kept.
    pub(super) fn fast_forward(&mut self, target: Target) -> Result<(), ConfigError> {
        self.side.config.check_fast_forward()?;
        if target == Target::Lock && self.side.lock.is_none() {
            return Err(ConfigError::NoLock(self.side.loaded.name().to_owned()));
        }
        let from = self.powered.live().run_time();
        let until = match target {
            Target::Lock => from + Span::from_secs_f64(LOCK_LIMIT.as_secs_f64()),
            Target::At(seconds) => Time::from_secs_f64(seconds),
        };
        let resume = self
            .side
            .forwarding
            .map_or(self.side.config.speed, |forwarding| forwarding.resume);
        let forwarding = Forwarding {
            target,
            resume,
            from,
            until,
        };
        self.side.forwarding = Some(forwarding);
        self.report(forwarding, Phase::Running, None);
        self.pace_at(Speed::Max);
        Ok(())
    }

    /// What the page asked of the run, given it in order; one it cannot
    /// take said, and dropped.
    fn give_requests(&mut self) {
        for request in std::mem::take(&mut self.side.requests) {
            let refused = match request {
                RunRequest::Speed(speed) => self.set_speed(speed),
                RunRequest::FastForward(target) => self.fast_forward(target),
                RunRequest::CancelFastForward => {
                    self.cancel_fast_forward();
                    Ok(())
                }
            };
            if let Err(why) = refused {
                trace::note(format_args!("the page's request not taken: {why}"));
            }
        }
    }

    /// The fast-forward going canceled, the run back at the speed set
    /// before it; nothing if none is going.
    pub(super) fn cancel_fast_forward(&mut self) {
        if self.side.forwarding.is_some() {
            self.end_fast_forward(Phase::Canceled);
        }
    }

    /// The run's last fast-forward, if it has had one.
    pub(super) fn fast_forward_report(&self) -> Option<Report> {
        self.side.report
    }

    /// Whether a host's own sequence sets the run's speed, as the page
    /// shows it.
    pub(super) fn set_automatic(&mut self, automatic: bool) {
        self.side.automatic = automatic;
    }

    /// The fast-forward going ended as `phase` says, now, the run back
    /// at the speed set before it.
    fn end_fast_forward(&mut self, phase: Phase) {
        let Some(forwarding) = self.side.forwarding.take() else {
            return;
        };
        let to = self.powered.live().run_time();
        self.report(forwarding, phase, Some(to));
        self.pace_at(forwarding.resume);
    }

    /// `forwarding`'s report kept as `phase`, ended `to` if it has, and
    /// its note.
    fn report(&mut self, forwarding: Forwarding, phase: Phase, to: Option<Time>) {
        let live = self.powered.live();
        let at = to.unwrap_or(forwarding.from);
        trace::note(format_args!(
            "fast-forward cycle={} at={} to={} state={}",
            live.clocks().cycle.0,
            at.secs_f64(),
            forwarding.target,
            phase.name()
        ));
        self.side.report = Some(Report {
            target: forwarding.target,
            phase,
            from: duration(forwarding.from.since_power_on()),
            to: to.map(|to| duration(to.since_power_on())),
        });
    }

    /// The board paced at `speed` from its next frame, from where it is,
    /// and the page published now, to show it with the board as it
    /// stands: a fast-forward's end with the lamp it ended on.
    fn pace_at(&mut self, speed: Speed) {
        self.side.config.speed = speed;
        self.side.paced = None;
        self.powered.pace(self.side.config.pacing, speed);
        self.side.publish(&self.powered.live(), true);
    }

    /// The run's speed.
    pub(super) fn speed(&self) -> Speed {
        self.side.config.speed
    }

    /// Board time since the run's start.
    pub(super) fn run_time(&mut self) -> Duration {
        duration(self.powered.live().run_time().since_power_on())
    }

    /// A slice's end, `end`, finished: each power cycle given, the board
    /// built again, before the controls after it, then the page
    /// published when due.  Whether the run goes on, as what runs
    /// alongside said.
    fn finish_slice(self, end: SliceEnd) -> Result<(Self, Flow), Error> {
        let mut runner = self;
        let mut power_cycle = end.power_cycle;
        while power_cycle {
            runner = runner.power_cycled()?;
            power_cycle = runner.side.apply_controls(&mut runner.powered.live());
        }
        runner.side.publish(&runner.powered.live(), false);
        Ok((runner, end.flow))
    }

    /// The run ended, `outcome` how, if the board stopped it: the page
    /// published a last time and the stopped record written.
    fn end(mut self, outcome: Option<mc683xx_board::BoardRun>) -> Self {
        let live = self.powered.live();
        self.side.publish(&live, true);
        live.report_stopped(outcome);
        self.side.ended = true;
        self
    }

    /// The board powered off and on, the lines, the script and the page
    /// kept, the pacing started again with the board.
    fn power_cycled(self) -> Result<Self, Error> {
        let Self { powered, mut side } = self;
        let powered = powered.power_cycled(&side.config, &side.loaded)?;
        side.last_reset = Time::ZERO;
        if let Some(page) = &mut side.page {
            page.due_now();
        }
        side.paced = None;
        let mut runner = Self { powered, side };
        runner.powered_on();
        Ok(runner)
    }
}

impl Side {
    /// Says the board is `behind` the host's clock, the first time it is
    /// past `BEHIND`.
    fn note_behind(&mut self, behind: Duration) {
        if !self.behind && behind > BEHIND {
            self.behind = true;
            trace::note(format_args!(
                "the board is {:.1} s behind the wall clock: the host cannot \
                 keep up, and the periodic ticks come late",
                behind.as_secs_f64()
            ));
        }
    }

    /// The endpoint `name` bound to `line`, its far end framing as
    /// `framing`.
    fn bind(&mut self, name: &'static str, line: Line, framing: Framing) {
        let receiver = self.loaded.driven_by(name);
        self.lines.push(Bound {
            name,
            line,
            framing,
            receiver,
            held: Cell::new(None),
        });
    }

    /// The host port's line, if the board has the endpoint.
    fn host(&self) -> Option<&Line> {
        self.lines
            .iter()
            .find(|bound| bound.name == HOST)
            .map(|bound| &bound.line)
    }

    /// The run's own times on `live`'s board time, which a slice or a
    /// frame ends at: what runs alongside's next step, the run's end,
    /// the fast-forward's end, the external 1 PPS's next edge.
    fn events(&self, live: &Live<'_>) -> impl Iterator<Item = Time> {
        let run = live.run_time();
        let saves = self
            .saves
            .iter()
            .filter(move |due| due.at > run)
            .map(|due| live.since_power_up(due.at));
        self.alongside
            .next_event()
            .map(|at| live.time_of_run(at))
            .into_iter()
            .chain(self.until.map(|until| live.since_power_up(until)))
            .chain(
                self.forwarding
                    .map(|forwarding| live.since_power_up(forwarding.until)),
            )
            .chain(live.next_pps())
            .chain(saves)
    }

    /// What is in flight between the host and the board, which a
    /// snapshot would lose, if anything: bytes from a line's far end
    /// not yet given the board, a break held, keys, controls, a
    /// write-gps's bytes or the page's requests not yet taken.
    fn busy(&self) -> Option<&'static str> {
        if self.lines.iter().any(|bound| bound.line.waiting()) {
            Some("bytes from a line's far end wait for the board")
        } else if self.lines.iter().any(|bound| bound.held.get().is_some()) {
            Some("a line is held in break")
        } else if !self.pending.is_empty()
            || !self.keys.borrow().is_empty()
            || !self.controls.borrow().is_empty()
        {
            Some("a key or a control waits for the board")
        } else if !self.gps_injected.borrow().is_empty() {
            Some("a write-gps's bytes wait for the engine")
        } else if !self.requests.is_empty() {
            Some("the page's requests wait for the run")
        } else {
            None
        }
    }

    /// What the lines' far ends sent, onto the board.
    fn feed(&self, live: &mut Live<'_>) -> Result<(), Error> {
        live.feed(&self.lines)
    }

    /// A slice's end, or a quantum's, in this order, each step seeing
    /// what those before it did:
    ///
    /// 1. What the slice sent, onto the lines (the host port's onto the
    ///    page's console too), and the alarm output's changes.
    /// 2. What the firmware sent the synthetic engine, for expect-gps.
    /// 3. The trace, and the chip's events.
    ///
    /// A CPU halted in the slice, as `stop` says, ends the run here, at
    /// where this board's CPU stopped: what the slice sent and traced is
    /// out, and a power cycle given in the slice, after the halt, is
    /// not applied, as one given in a later slice would not be.
    ///
    /// 4. `--time-code-off`'s command, onto the host port as its far
    ///    end's, if what 1 brought ends the power-up's first time code
    ///    frame; waiting again after a reset 3 saw.
    /// 5. What runs alongside, advanced to the run's clock: a script's
    ///    steps due by now are taken, seeing what 1 and 2 brought,
    ///    and queue their bytes for the engine's line, their keys and
    ///    their controls.
    /// 6. The bytes those steps gave, onto the engine's line now, as the
    ///    Unicorn machine's engine sends them, not a slice later.
    /// 7. The keys those steps pressed, at their time, as the Unicorn
    ///    machine presses them, not a slice later, and those clicked on
    ///    the page since the last slice.
    /// 8. The lines typed on the page's console, onto the host port as
    ///    its far end's, which the next slice takes as it takes a
    ///    client's.
    /// 9. The controls the same way as the keys, in order, up to a
    ///    power cycle, which the run gives (`Runner::finish_slice`),
    ///    building the board again before those after it.
    /// 10. The fast-forward going, ended if its target holds
    ///     (`Side::forwarded`), which the run ends after the slice or
    ///     the frame.
    /// 11. What the page asked of the run, its speed or a fast-forward,
    ///     kept for the run to give after the slice or the frame
    ///     (`Runner::give_requests`).
    /// 12. The page, published when due, the board built again or not
    ///     (`Side::publish`).
    ///
    /// Whether the run goes on, as 5 says, whether a power cycle is
    /// due, as 9 does, how the fast-forward ended, as 10 does, and
    /// whether the page asked anything, as 11 does.
    fn slice_end(&mut self, live: &mut Live<'_>, stop: &Stop) -> Result<SliceEnd, Error> {
        let host_sent = self.drain(live)?;
        self.hear_gps(live);
        live.write_trace(&self.config.trace.watch);
        let reset = live.report_events();
        if reset {
            self.last_reset = live.now();
        }
        if let Stop::Halted(halt) = stop {
            return Err(Halted {
                pc: live.pc(),
                reason: halt_reason(*halt),
            }
            .into());
        }
        self.turn_time_code_off(live, &host_sent, reset);
        let flow = self.alongside.advance(live.clocks().run);
        self.inject_gps(live);
        self.press(live);
        self.type_lines(live);
        let power_cycle = self.apply_controls(live);
        let forwarded = self.forwarded(live);
        if let Some(page) = &self.page {
            self.requests.extend(page.panel.take_requests());
        }
        Ok(SliceEnd {
            flow,
            power_cycle,
            forwarded,
            asked: !self.requests.is_empty(),
        })
    }

    /// What the run itself is doing, for the page.
    fn running(&self) -> Running {
        Running {
            speed: self.config.speed,
            fast: self.config.check_fast_forward().is_ok(),
            lock: self.lock.is_some(),
            automatic: self.automatic,
            fast_forward: self.report,
        }
    }

    /// How the fast-forward going ends now, on `live`, if it does: its
    /// target held, or the lock's limit come.
    fn forwarded(&self, live: &Live<'_>) -> Option<Phase> {
        let forwarding = self.forwarding?;
        let past = live.run_time() >= forwarding.until;
        match forwarding.target {
            Target::At(_) => past.then_some(Phase::Reached),
            Target::Lock => {
                let locked = self
                    .lock
                    .is_some_and(|lock| lock::locked(lock.indication, live, self.last_reset));
                if locked {
                    Some(Phase::Reached)
                } else {
                    past.then_some(Phase::GaveUp)
                }
            }
        }
    }

    /// The page, `live`'s snapshot published when it is due or when
    /// `forced`.
    fn publish(&mut self, live: &Live<'_>, forced: bool) {
        let running = self.running();
        if let Some(page) = &mut self.page {
            page.publish(live, running, forced);
        }
    }

    /// What reached the board's endpoints, onto the lines and the page's
    /// console, and the alarm output's changes reported: what the host
    /// port sent.
    fn drain(&self, live: &mut Live<'_>) -> Result<Vec<u8>, Error> {
        let host_sent = self.lines.iter().try_fold(Vec::new(), |host_sent, bound| {
            let sent = live.drain(bound)?;
            if bound.name != HOST {
                return Ok::<_, Error>(host_sent);
            }
            if let Some(page) = &self.page {
                page.panel.sent(&sent);
            }
            Ok(sent)
        })?;
        if self.alarm_bound {
            live.report_alarm(self.config.indicators)?;
        }
        Ok(host_sent)
    }

    /// `--time-code-off`'s command onto the host port, if `host_sent`,
    /// what the port sent in the slice, makes it due, `reset` whether
    /// the board reset in it.
    fn turn_time_code_off(&mut self, live: &Live<'_>, host_sent: &[u8], reset: bool) {
        if let Some(command) = self.time_code_off.after(host_sent, reset)
            && let Some(host) = self.host()
        {
            host.inject(command);
            trace::note(format_args!(
                "time-code-off cycle={} step=send",
                live.clocks().cycle.0
            ));
        }
    }

    /// What the GPS engine was sent, for the script, taken from the
    /// part either way, so that it does not pile up there.
    fn hear_gps(&self, live: &mut Live<'_>) {
        let bytes = live.take_gps_heard();
        if let Some(heard) = &self.gps_heard {
            heard.borrow_mut().extend_from_slice(&bytes);
        }
    }

    /// What the script's write-gps steps gave, onto the GPS engine's
    /// line.
    fn inject_gps(&self, live: &mut Live<'_>) {
        let bytes = std::mem::take(&mut *self.gps_injected.borrow_mut());
        live.inject_gps(&bytes);
    }

    /// The keys a script pressed and those clicked on the panel page, on
    /// the front panel.
    fn press(&self, live: &mut Live<'_>) {
        let mut keys = std::mem::take(&mut *self.keys.borrow_mut());
        if let Some(page) = &self.page {
            let clocks = live.clocks();
            keys.extend(page.panel.take_keys(clocks.cycle, clocks.run));
        }
        for key in keys {
            if !live.press(key) {
                no_front_panel(key);
            }
        }
    }

    /// The lines typed on the panel page's console, onto the host port
    /// as its far end's, the next slice taking them as it takes a
    /// client's.
    fn type_lines(&self, live: &Live<'_>) {
        if let (Some(page), Some(host)) = (&self.page, self.host()) {
            let clocks = live.clocks();
            page.panel.type_lines(host, clocks.cycle, clocks.run);
        }
    }

    /// The controls a script gave and those clicked on the panel page,
    /// applied in order up to a power cycle: whether one is due, the
    /// controls after it left for the board it builds.
    fn apply_controls(&mut self, live: &mut Live<'_>) -> bool {
        self.pending.extend(self.controls.borrow_mut().drain(..));
        if let Some(page) = &self.page {
            let clocks = live.clocks();
            self.pending.extend(
                page.panel
                    .take_controls(clocks.cycle, clocks.run)
                    .into_iter()
                    .map(Stimulus::Control),
            );
        }
        while let Some(stimulus) = self.pending.pop_front() {
            match live.apply(stimulus) {
                Applied::Yes => {}
                Applied::Not => trace::note(format_args!(
                    "nothing on this board takes event {}; not applied",
                    stimulus.name()
                )),
                Applied::PowerCycle => return true,
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use crate::files::Disk;
    use std::path::PathBuf;
    use std::time::Duration;

    use mc683xx_board::time::Span;
    use mc683xx_board::time::Time;
    use mc683xx_cpu32::Stop;

    use super::super::carried::Carried;
    use super::super::load::Loaded;
    use super::super::powered::Powered;
    use super::super::tests::config;
    use super::super::tests::remove_eeprom;
    use super::super::tests::working_file;
    use super::PICOSECONDS_PER_NANOSECOND;
    use super::Runner;
    use super::Step;
    use super::wall_of;
    use crate::board::system_clock::board_time;
    use crate::board::time::Cycles;
    use crate::config::ConfigError;
    use crate::config::HostPort;
    use crate::config::StopAfter;
    use crate::gps::pulse_faults::PulseFaults;
    use crate::host::Unserved;
    use crate::run::BEHIND;
    use crate::run::Factor;
    use crate::run::Flow;
    use crate::run::OWED_MOST;
    use crate::run::Pacing;
    use crate::run::Speed;

    /// A write-gps step's bytes leave the run for the engine at the end
    /// of the slice the step is taken in, not the next one's.
    #[test]
    fn a_write_gps_step_reaches_the_engine_at_the_slice_it_is_taken() {
        let script = std::env::temp_dir().join(format!(
            "smartclock-emu-runner-write-gps-{}.script",
            std::process::id()
        ));
        std::fs::write(&script, "write-gps @@x\n").expect("the script written");
        let mut config = config("third_party/firmware/images/z3805a-3543b.bin", "write-gps");
        config.host = HostPort::Script(script.clone());
        config.sci = Some("127.0.0.1:0".to_owned());
        config.pacing = Pacing::Free;
        let eeprom = working_file(&config).to_owned();
        let loaded = Loaded::new(&config, Rc::new(Disk)).expect("loaded");
        let powered = Powered::up(&config, &loaded, Carried::default()).expect("built");
        let mut runner = Runner::new(config, loaded, powered, &mut Unserved).expect("bound");
        let end = runner
            .side
            .slice_end(&mut runner.powered.live(), &Stop::Budget)
            .expect("a slice's end");
        assert_eq!(end.flow, Flow::Continue);
        assert!(
            runner.side.gps_injected.borrow().is_empty(),
            "left for a slice"
        );
        drop(runner);
        remove_eeprom(&eeprom);
        let _ = std::fs::remove_file(&script);
    }

    /// A script that steps through what a run's host gives it: a power
    /// cycle, then a reset, a key and the antenna pulled, each at a time
    /// of its own between the slices' and the quanta's ends, so that
    /// each step's time shows in the state after it.
    const STEPS: &str = concat!(
        "at 0.3\nevent power-cycle\n",
        "at 0.71\nevent reset\n",
        "at 1.05\nkey sat\n",
        "after 0.4\nevent antenna-off\n",
    );

    /// Seconds of board time the runs of `STEPS` take.
    const STEPS_SECONDS: f64 = 2.0;

    /// How far the host's clock goes between a paced run's frames: no
    /// multiple of a quantum or of a slice.
    const FRAME: Duration = Duration::from_micros(7_321);

    /// The 58503A run of `STEPS`, paced as `pacing` says at `speed`,
    /// under `name`: its runner and its EEPROM, its script.
    fn stepped(name: &str, pacing: Pacing, speed: Speed) -> (Runner, PathBuf, PathBuf) {
        scripted(name, STEPS, pacing, speed)
    }

    /// The 58503A run of the script `text` for `STEPS_SECONDS`, paced as
    /// `pacing` says at `speed`, under `name`: its runner and its
    /// EEPROM, its script.
    fn scripted(
        name: &str,
        text: &str,
        pacing: Pacing,
        speed: Speed,
    ) -> (Runner, PathBuf, PathBuf) {
        let script = std::env::temp_dir().join(format!(
            "smartclock-emu-runner-{name}-{}.script",
            std::process::id()
        ));
        std::fs::write(&script, text).expect("the script written");
        let mut config = config("third_party/firmware/images/58503a-3704.bin", name);
        config.host = HostPort::Script(script.clone());
        config.pacing = pacing;
        config.speed = speed;
        config.until = Some(StopAfter::new(STEPS_SECONDS).expect("a span"));
        let eeprom = working_file(&config).to_owned();
        let loaded = Loaded::new(&config, Rc::new(Disk)).expect("loaded");
        let powered = Powered::up(&config, &loaded, Carried::default()).expect("built");
        let runner = Runner::new(config, loaded, powered, &mut Unserved).expect("bound");
        (runner, eeprom, script)
    }

    /// Four board seconds a wall second.
    fn four_times() -> Speed {
        Speed::Times(Factor::try_from(4.0).expect("a factor"))
    }

    /// A paced run, at any speed, takes a script's steps at their times,
    /// as a deterministic run does, though its frames end where the
    /// host's clock had come to and its quanta are mc683xx's 5 ms, not
    /// the slices': the runs of one script, a power cycle among its
    /// steps, end in the same state, at the same time on the run's
    /// clock, so a speed changes no record a run writes at a board
    /// time.  A frame ends at a step's time on the host's clock, a
    /// nanosecond's resolution, so the power cycle comes within a
    /// nanosecond of the host's clock after the deterministic run's,
    /// as many of the board's as the speed's factor; at `Speed::Max`, at
    /// it.
    #[test]
    fn a_paced_run_takes_a_scripts_steps_at_their_times() {
        let (free, free_eeprom, free_script) =
            stepped("steps-free", Pacing::Free, Speed::REAL_TIME);
        let (mut free, step) = free.step_until(None).expect("run");
        assert_eq!(step, Step::Ended);
        let mut files = vec![(free_eeprom, free_script)];
        let speeds = [
            ("steps-paced", Speed::REAL_TIME, 1),
            ("steps-four", four_times(), 4),
            ("steps-max", Speed::Max, 1),
        ];
        for (name, speed, factor) in speeds {
            let (mut paced, paced_eeprom, paced_script) = stepped(name, Pacing::Wall, speed);
            let mut wall = Duration::ZERO;
            loop {
                let (runner, step) = paced.step_frame(wall, Span::MAX).expect("a frame");
                paced = runner;
                if step == Step::Ended {
                    break;
                }
                wall += FRAME;
            }
            let (paced_live, free_live) = (paced.powered.live(), free.powered.live());
            assert_eq!(paced_live.fingerprint(), free_live.fingerprint(), "{speed}");
            assert_eq!(paced_live.run_time(), free_live.run_time(), "{speed}");
            let late = (free_live.now() - paced_live.now()).picos();
            assert!(
                late < factor * PICOSECONDS_PER_NANOSECOND,
                "{speed}: {late} ps"
            );
            files.push((paced_eeprom, paced_script));
        }
        drop(free);
        for (eeprom, script) in files {
            remove_eeprom(&eeprom);
            let _ = std::fs::remove_file(&script);
        }
    }

    /// A script's faults after a power cycle, the oscillator's
    /// frequency stepped, the GPS 1 PPS stepped and jittered.
    const FAULTS: &str = concat!(
        "at 0.3\nevent power-cycle\n",
        "at 0.5\nevent ocxo-step 1e-7\n",
        "at 0.9\nevent pps-step 100\n",
        "at 1.2\nevent pps-jitter 50\n",
    );

    /// The run's time `FAULTS` steps the oscillator at, picoseconds,
    /// and the step in the model's units, 1e-18.
    const OCXO_STEP_AT: u64 = 500_000_000_000;
    const OCXO_STEP: i128 = 100_000_000_000;

    /// A board cycle, picoseconds, rounded up: how far apart two
    /// instants within a cycle of each other may fall on the model.
    const CYCLE_PICOSECONDS: u64 = 59_605;

    /// The first picosecond of the run, within a millisecond of
    /// `OCXO_STEP_AT`, at which `runner`'s oscillator has `FAULTS`'s
    /// step, and what faults do to its 1 PPS at the end.
    fn faulted(runner: &mut Runner) -> (u64, Option<PulseFaults>) {
        const WITHIN: u64 = 1_000_000_000;
        let live = runner.powered.live();
        let at = |run: u64| live.since_power_up(Time::ZERO + Span::from_picos(run));
        let y = |run: u64| live.faulted(at(run)).0.expect("an oscillator");
        let before = y(OCXO_STEP_AT - WITHIN);
        assert_eq!(y(OCXO_STEP_AT + WITHIN) - before, OCXO_STEP);
        let (mut low, mut high) = (OCXO_STEP_AT - WITHIN, OCXO_STEP_AT + WITHIN);
        while high - low > 1 {
            let middle = low + (high - low) / 2;
            if y(middle) == before {
                low = middle;
            } else {
                high = middle;
            }
        }
        (high, live.faulted(live.now()).1)
    }

    /// A script's faults are taken at their times at any speed, as a
    /// deterministic run takes them: the oscillator stepped at the
    /// deterministic run's instant at `Speed::Max`, within a cycle of
    /// it paced, the GPS 1 PPS faulted alike, and the runs in the same
    /// state at their end.
    #[test]
    fn a_scripts_faults_are_taken_at_their_times_at_any_speed() {
        let (free, free_eeprom, free_script) =
            scripted("faults-free", FAULTS, Pacing::Free, Speed::REAL_TIME);
        let (mut free, step) = free.step_until(None).expect("run");
        assert_eq!(step, Step::Ended);
        let (free_at, free_pulses) = faulted(&mut free);
        assert!(
            free_pulses.is_some_and(|pulses| pulses.step == 100 && pulses.draws > 0),
            "{free_pulses:?}"
        );
        let mut files = vec![(free_eeprom, free_script)];
        let speeds = [
            ("faults-paced", Speed::REAL_TIME),
            ("faults-four", four_times()),
            ("faults-max", Speed::Max),
        ];
        for (name, speed) in speeds {
            let (mut paced, paced_eeprom, paced_script) =
                scripted(name, FAULTS, Pacing::Wall, speed);
            let mut wall = Duration::ZERO;
            loop {
                let (runner, step) = paced.step_frame(wall, Span::MAX).expect("a frame");
                paced = runner;
                if step == Step::Ended {
                    break;
                }
                wall += FRAME;
            }
            let (paced_at, paced_pulses) = faulted(&mut paced);
            assert_eq!(paced_pulses, free_pulses, "{speed}");
            if matches!(speed, Speed::Max) {
                assert_eq!(paced_at, free_at, "{speed}");
            } else {
                assert!(
                    paced_at.abs_diff(free_at) <= CYCLE_PICOSECONDS,
                    "{speed}: {paced_at} and {free_at}"
                );
            }
            let (paced_live, free_live) = (paced.powered.live(), free.powered.live());
            assert_eq!(paced_live.fingerprint(), free_live.fingerprint(), "{speed}");
            files.push((paced_eeprom, paced_script));
        }
        drop(free);
        for (eeprom, script) in files {
            remove_eeprom(&eeprom);
            let _ = std::fs::remove_file(&script);
        }
    }

    /// A script's step is timed on board time since the run's start,
    /// not on the chip's clocks, which run slow from each power-up and
    /// reset until the firmware sets SYNCR, by as long as the firmware
    /// takes to set it: an oscillator step at 10.2 s lands within a
    /// cycle of 10.2 s of board time on the 58503A and the 58503B, which
    /// set SYNCR at different times, with two resets before it or none.
    #[test]
    fn a_scripts_step_is_timed_on_board_time_whatever_the_chips_clock_does() {
        const STEP_SECONDS: f64 = 10.2;
        const STEP_AT: u64 = 10_200_000_000_000;
        const WITHIN: u64 = 1_000_000_000;
        let images = [
            ("58503a", "third_party/firmware/images/58503a-3704.bin"),
            ("58503b", "third_party/firmware/images/58503b-1.01.04.bin"),
        ];
        let scripts = [
            ("plain", "at 10.2\nevent ocxo-step 1e-6\n"),
            (
                "resets",
                "at 3\nevent reset\nat 6\nevent reset\nat 10.2\nevent ocxo-step 1e-6\n",
            ),
        ];
        let mut instants = Vec::new();
        for (model, image) in images {
            for (kind, text) in scripts {
                let name = format!("board-time-{model}-{kind}");
                let script = std::env::temp_dir().join(format!(
                    "smartclock-emu-runner-{name}-{}.script",
                    std::process::id()
                ));
                std::fs::write(&script, text).expect("the script written");
                let mut config = config(image, &name);
                config.host = HostPort::Script(script.clone());
                config.pacing = Pacing::Free;
                config.until = Some(StopAfter::new(10.5).expect("a span"));
                let eeprom = working_file(&config).to_owned();
                let loaded = Loaded::new(&config, Rc::new(Disk)).expect("loaded");
                let powered = Powered::up(&config, &loaded, Carried::default()).expect("built");
                let runner = Runner::new(config, loaded, powered, &mut Unserved).expect("bound");
                let (mut runner, step) = runner.step_until(None).expect("run");
                assert_eq!(step, Step::Ended);
                let live = runner.powered.live();
                let y = |run: u64| {
                    live.faulted(live.since_power_up(Time::ZERO + Span::from_picos(run)))
                        .0
                        .expect("an oscillator")
                };
                let before = y(STEP_AT - WITHIN);
                let (mut low, mut high) = (STEP_AT - WITHIN, STEP_AT + WITHIN);
                while high - low > 1 {
                    let middle = low + (high - low) / 2;
                    if y(middle) == before {
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
                instants.push((model, kind, high));
                drop(runner);
                remove_eeprom(&eeprom);
                let _ = std::fs::remove_file(&script);
            }
        }
        // the step's cycle, the script's 10.2 s, on which the model takes
        // it: the instant found is past the cycle before, at most its own
        let cycle = Cycles::from_seconds(STEP_SECONDS).expect("a time");
        let (after, at) = (
            board_time(Cycles(cycle.0 - 1)).picos(),
            board_time(cycle).picos(),
        );
        assert!(
            instants
                .iter()
                .all(|&(_, _, instant)| instant > after && instant <= at),
            "{instants:?}, {after} to {at} ps"
        );
    }

    /// The board time `runner`'s frame to the host's clock reading
    /// `wall` ran, no more than `most`, and how much it dropped.
    fn frame(runner: Runner, wall: Duration, most: Span) -> (Runner, Duration, Duration) {
        let mut runner = runner;
        let before = runner.run_time();
        let (mut runner, step) = runner.step_frame(wall, most).expect("a frame");
        let Step::Running { dropped, .. } = step else {
            panic!("the run ended");
        };
        let ran = runner.run_time() - before;
        (runner, ran, dropped)
    }

    /// A frame runs the board time the host's clock has come to at the
    /// run's speed; a change of speed starts the pacing again from where
    /// the board is, its next frame running nothing, so that real time
    /// after a faster speed does not catch up; and a frame's most leaves
    /// what was due past it owed, dropping none.  The speed is the run's,
    /// kept across the power cycle and the reset `STEPS` gives.
    #[test]
    fn a_frame_runs_at_the_runs_speed_and_a_change_starts_the_pacing_again() {
        let (runner, eeprom, script) = stepped("speed", Pacing::Wall, four_times());
        let step = Duration::from_millis(50);
        let (runner, ran, _) = frame(runner, Duration::ZERO, Span::MAX);
        assert_eq!(ran, Duration::ZERO, "the first frame starts the pacing");
        let (runner, ran, dropped) = frame(runner, step, Span::MAX);
        assert_eq!((ran, dropped), (4 * step, Duration::ZERO));
        // past the steps, the power cycle at 0.3 s, the reset at 0.71 s,
        // the key and the antenna: frames end at a step's time, so each
        // goes on from where the last ended
        let mut runner = runner;
        let mut wall = step;
        while runner.run_time() < Duration::from_millis(1500) {
            wall += FRAME;
            (runner, _, _) = frame(runner, wall, Span::MAX);
        }
        assert_eq!(runner.speed(), four_times());
        let (runner, ran, _) = frame(runner, wall + step, Span::MAX);
        assert_eq!(
            ran,
            4 * step,
            "the speed kept across a power cycle and a reset"
        );
        let mut runner = runner;
        runner.set_speed(Speed::REAL_TIME).expect("real time");
        let (runner, ran, _) = frame(runner, wall + 3 * step, Span::MAX);
        assert_eq!(
            ran,
            Duration::ZERO,
            "a change of speed starts the pacing again"
        );
        let (runner, ran, _) = frame(runner, wall + 4 * step, Span::MAX);
        assert_eq!(ran, step, "no catching up");
        let most = Span::from_millis(20);
        let (runner, ran, dropped) = frame(runner, wall + 6 * step, most);
        assert_eq!((ran, dropped), (Duration::from_millis(20), Duration::ZERO));
        drop(runner);
        remove_eeprom(&eeprom);
        let _ = std::fs::remove_file(&script);
    }

    /// A display frame's bound, as the browser's host gives it at real
    /// time.
    const FRAME_MOST: Duration = Duration::from_millis(50);
    /// A display frame's interval, a 60 Hz display's, near enough.
    const DISPLAY_FRAME: Duration = Duration::from_micros(16_667);

    /// The run of no steps at `speed`, its pacing started at the host's
    /// clock reading zero, under `name`: its runner, its EEPROM and its
    /// script.
    fn paced_from_zero(name: &str, speed: Speed) -> (Runner, PathBuf, PathBuf) {
        let (mut runner, eeprom, script) = scripted(name, "", Pacing::Wall, speed);
        runner.side.until = None;
        let (runner, ran, _) = frame(runner, Duration::ZERO, Span::MAX);
        assert_eq!(ran, Duration::ZERO, "the first frame starts the pacing");
        (runner, eeprom, script)
    }

    /// The board time due by the host's clock reading `wall` at `factor`.
    fn due_by(wall: Duration, factor: f64) -> Duration {
        wall.mul_f64(factor)
    }

    /// `runner`'s frames a display frame apart from `wall`, each bound to
    /// `most`, until the host's clock reads `to`: the clock's reading
    /// after, and the board time they dropped.
    fn display_frames(
        runner: Runner,
        wall: Duration,
        to: Duration,
        most: Span,
    ) -> (Runner, Duration, Duration) {
        let (mut runner, mut wall, mut dropped) = (runner, wall, Duration::ZERO);
        while wall < to {
            wall += DISPLAY_FRAME;
            let (next, _, more) = frame(runner, wall, most);
            runner = next;
            dropped += more;
        }
        (runner, wall, dropped)
    }

    /// A frame late by less than `OWED_MOST`, a hitch, runs its most and
    /// owes the rest, which the next frames run, each within its most:
    /// none of it is dropped, and the board is on the host's clock
    /// again; at real time and at four times.
    #[test]
    fn a_late_frame_owes_the_board_time_and_the_next_frames_run_it() {
        for (name, speed, factor) in [
            ("owed", Speed::REAL_TIME, 1.0),
            ("owed-4x", four_times(), 4.0),
        ] {
            let (runner, eeprom, script) = paced_from_zero(name, speed);
            let most = Span::from_secs_f64(due_by(FRAME_MOST, factor).as_secs_f64());
            let late = Duration::from_millis(200);
            let (mut runner, ran, dropped) = frame(runner, late, most);
            assert_eq!(
                (ran, dropped),
                (due_by(FRAME_MOST, factor), Duration::ZERO),
                "{name}"
            );
            assert_eq!(runner.behind(late), late - FRAME_MOST, "{name}: owed");
            let (mut runner, wall, dropped) =
                display_frames(runner, late, late + 10 * DISPLAY_FRAME, most);
            assert_eq!(dropped, Duration::ZERO, "{name}");
            assert_eq!(runner.behind(wall), Duration::ZERO, "{name}: caught up");
            let off = runner.run_time().abs_diff(due_by(wall, factor));
            assert!(off < Duration::from_micros(1), "{name}: {off:?} off");
            drop(runner);
            remove_eeprom(&eeprom);
            let _ = std::fs::remove_file(&script);
        }
    }

    /// A gap past `OWED_MOST`, a host away, drops what its frame's most
    /// leaves, once, and says how much; the frames after run on time.
    #[test]
    fn a_gap_past_the_owed_most_drops_once() {
        for (name, speed, factor) in [
            ("gap", Speed::REAL_TIME, 1.0),
            ("gap-4x", four_times(), 4.0),
        ] {
            let (runner, eeprom, script) = paced_from_zero(name, speed);
            let most = Span::from_secs_f64(due_by(FRAME_MOST, factor).as_secs_f64());
            let gap = Duration::from_secs(5);
            let (runner, ran, dropped) = frame(runner, gap, most);
            assert_eq!(ran, due_by(FRAME_MOST, factor), "{name}");
            let off = dropped.abs_diff(due_by(gap - FRAME_MOST, factor));
            assert!(
                off < Duration::from_micros(1),
                "{name}: dropped {dropped:?}"
            );
            let (mut runner, wall, dropped) =
                display_frames(runner, gap, gap + 10 * DISPLAY_FRAME, most);
            assert_eq!(dropped, Duration::ZERO, "{name}: once");
            assert_eq!(runner.behind(wall), Duration::ZERO, "{name}");
            drop(runner);
            remove_eeprom(&eeprom);
            let _ = std::fs::remove_file(&script);
        }
    }

    /// A host whose frames each come later than their most covers, one
    /// that cannot keep up, owes no more than `OWED_MOST` and its own
    /// frame, and drops past it, saying so.
    #[test]
    fn a_host_that_cannot_keep_up_drops_past_the_owed_most() {
        let (runner, eeprom, script) = paced_from_zero("cannot", Speed::REAL_TIME);
        let most = Span::from_secs_f64(FRAME_MOST.as_secs_f64());
        let interval = 2 * FRAME_MOST;
        let (mut runner, mut wall, mut dropped) = (runner, Duration::ZERO, Duration::ZERO);
        for _ in 0..40 {
            wall += interval;
            let (next, _, more) = frame(runner, wall, most);
            runner = next;
            dropped += more;
            assert!(runner.behind(wall) <= OWED_MOST + interval, "{wall:?}");
        }
        assert!(dropped > Duration::ZERO, "said");
        drop(runner);
        remove_eeprom(&eeprom);
        let _ = std::fs::remove_file(&script);
    }

    /// After a frame the board is behind the host's clock by how long
    /// ago the board time it came to was due, timed end or none, and
    /// says so once past `BEHIND`; at `Speed::Max` never.
    #[test]
    fn a_frame_measures_the_board_behind_the_hosts_clock_after_it() {
        let (runner, eeprom, script) = scripted("behind", "", Pacing::Wall, four_times());
        let mut runner = runner;
        runner.side.until = None;
        let step = Duration::from_millis(50);
        assert_eq!(runner.behind(step), Duration::ZERO, "before the pacing");
        let (runner, _, _) = frame(runner, Duration::ZERO, Span::MAX);
        let (mut runner, _, _) = frame(runner, step, Span::MAX);
        assert_eq!(runner.behind(step + FRAME), FRAME);
        assert!(!runner.side.behind);
        let late = step + BEHIND + FRAME;
        assert_eq!(runner.behind(late), BEHIND + FRAME);
        assert!(runner.side.behind, "said");
        runner.set_speed(Speed::Max).expect("max");
        let (runner, _, _) = frame(runner, late, Span::from_millis(1));
        let (mut runner, _, _) = frame(runner, late, Span::from_millis(1));
        assert_eq!(runner.behind(late + BEHIND + FRAME), Duration::ZERO);
        drop(runner);
        remove_eeprom(&eeprom);
        let _ = std::fs::remove_file(&script);
    }

    /// A deterministic run goes flat out whatever its speed: one other
    /// than real time is refused.
    #[test]
    fn a_deterministic_run_refuses_a_speed() {
        let (mut runner, eeprom, script) = stepped("speed-free", Pacing::Free, Speed::REAL_TIME);
        assert!(matches!(
            runner.set_speed(Speed::Max),
            Err(ConfigError::SpeedDeterministic)
        ));
        assert!(runner.set_speed(Speed::REAL_TIME).is_ok());
        drop(runner);
        remove_eeprom(&eeprom);
        let _ = std::fs::remove_file(&script);
    }

    /// The deterministic Z3805A run of the script `steps`, under `name`,
    /// with `--skip-warm-up` if `skip_warm_up`, to `STEPS_SECONDS`
    /// ended: its runner, its EEPROM and its script.
    fn warmed(name: &str, steps: &str, skip_warm_up: bool) -> (Runner, PathBuf, PathBuf) {
        let script = std::env::temp_dir().join(format!(
            "smartclock-emu-runner-{name}-{}.script",
            std::process::id()
        ));
        std::fs::write(&script, steps).expect("the script written");
        let mut config = config("third_party/firmware/images/z3805a-3543b.bin", name);
        config.host = HostPort::Script(script.clone());
        config.pacing = Pacing::Free;
        config.until = Some(StopAfter::new(STEPS_SECONDS).expect("a span"));
        config.skip_warm_up = skip_warm_up;
        let eeprom = working_file(&config).to_owned();
        let loaded = Loaded::new(&config, Rc::new(Disk)).expect("loaded");
        let powered = Powered::up(&config, &loaded, Carried::default()).expect("built");
        let runner = Runner::new(config, loaded, powered, &mut Unserved).expect("bound");
        let (runner, step) = runner.step_until(None).expect("run");
        assert_eq!(step, Step::Ended);
        (runner, eeprom, script)
    }

    /// A deterministic run with `--skip-warm-up` ends in the state of
    /// one whose script takes the skip-warm-up control at 0.
    #[test]
    fn skip_warm_up_runs_as_the_control_taken_at_the_start() {
        let (mut option, option_eeprom, option_script) = warmed("skip-option", "", true);
        let (mut control, control_eeprom, control_script) =
            warmed("skip-control", "at 0\nevent skip-warm-up\n", false);
        assert_eq!(
            option.powered.live().fingerprint(),
            control.powered.live().fingerprint()
        );
        drop((option, control));
        for (eeprom, script) in [
            (option_eeprom, option_script),
            (control_eeprom, control_script),
        ] {
            remove_eeprom(&eeprom);
            let _ = std::fs::remove_file(&script);
        }
    }

    #[test]
    fn board_time_on_the_hosts_clock_is_rounded_up_to_its_nanosecond() {
        assert_eq!(wall_of(0).as_nanos(), 0);
        assert_eq!(wall_of(1).as_nanos(), 1);
        assert_eq!(wall_of(1000).as_nanos(), 1);
        assert_eq!(wall_of(1001).as_nanos(), 2);
    }
}
