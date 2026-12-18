//! The page's default sequence (docs/emulator.md, "In a browser"),
//! `--fast-forward-after-boot`: the 58503A's power-up at the run's
//! speed, through the lamp test and the banner's scroll, then the
//! warm-up skipped and the run's own fast-forward to the lock
//! (`mc683xx::Run::fast_forward`).  Where the run put the synthetic
//! engine's start early (`early`), so that the receiver's clock is
//! behind the browser's at the lock on any host, the run then goes on
//! flat out until the receiver's clock is on the browser's, and only
//! then at real time; should the clock come first, the fast-forward
//! ends there and the lock comes at real time.  A visitor's speed,
//! fast-forward or control but the warm-up's skip takes over from it
//! (`routes::takes_over`).

use std::time::Duration;

use jiff::SignedDuration;
use smartclock_emu::fast_forward::Phase as Forward;
use smartclock_emu::fast_forward::Target;
use smartclock_emu::mc683xx::Run;
use smartclock_emu::panel::routes::Shared;
use smartclock_emu::panel::routes::skip_warm_up;
use smartclock_emu::run::Speed;

/// The 58503A's power-up as the display shows it (docs/emulator.md,
/// "What the boot shows"): the lamp test, then `HP` scrolling in to
/// this banner, which gives way to the next text, `OCXO WARM UP`: the
/// scroll is over when the display leaves the banner.
const BANNER: &[u8] = b"HP 58503A";

/// The most board time the boot is shown, should the banner never give
/// way: past where it does.
const SCROLL_LIMIT: Duration = Duration::from_secs(30);

/// The board time the banner's scroll is expected to end at, which the
/// synthetic engine's start is put early for (`early`); the browser's
/// Node test holds it to a run.
pub const EXPECTED_SCROLL: Duration = Duration::from_secs(12);

/// How much later than its expectation a lock may come, board time,
/// that the synthetic engine's start is put early for besides: past the
/// sky's spread about it, 10 s (`fast_forward_tests.rs`,
/// `EXPECTED_WITHIN`), so that the receiver's clock is behind the
/// browser's at the lock, and the lock comes first.
pub const LOCK_MARGIN: Duration = Duration::from_secs(15);

/// How close behind the browser's the receiver's clock is run flat out:
/// a flat-out frame's board time (`emulator::FLAT_OUT_FRAME_MS`).  The
/// frames that run up to it run no more than the clock is behind
/// (`Sequence::short_of`), so it never passes the browser's; the run
/// then goes at real time owing the rest (`Sequence::owes`), which the
/// next frames run, so that it lands on the browser's.
pub const HAND_OFF: Duration = Duration::from_millis(20);

/// The page's clock over which the catch-up's gain is measured.
pub const CATCH_UP_WINDOW: Duration = Duration::from_secs(10);

/// The least the receiver's clock must gain on the browser's over a
/// `CATCH_UP_WINDOW` for the catch-up to go on: a tenth of real time
/// faster, a host that can gain at all; one that gains less gives up,
/// the receiver's clock left where it is, behind.
pub const CATCH_UP_LEAST: Duration = Duration::from_secs(1);

/// A gap between two looks past which the page is taken to have been
/// away (a hidden tab), not counted in the catch-up's gain.
const AWAY: Duration = Duration::from_secs(1);

/// How far the synthetic engine's start is put early for a board
/// expected to lock at `lock`: the board time from the banner's scroll
/// to the lock, what a host of unbounded speed gains on the browser's
/// clock, and `LOCK_MARGIN` past it, so that no host's receiver clock
/// is ahead of the browser's at the lock.
#[must_use]
pub fn early(lock: Duration) -> Duration {
    lock.saturating_sub(EXPECTED_SCROLL) + LOCK_MARGIN
}

/// Where the sequence stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// The power-up shown at the run's speed.
    Boot,
    /// The run's fast-forward to the lock going.
    Fast,
    /// The lock reached, the run flat out until the receiver's clock is
    /// on the browser's.
    CatchingUp,
    /// The receiver's clock on the browser's before the lock, the run at
    /// real time until the lock shows.
    Waiting,
    /// The lock reached, the run at real time, the receiver's clock on
    /// the browser's where the run put the start early.
    Locked,
    /// The fast-forward gave up.
    GaveUp,
    /// The catch-up gave up, the host gaining too little on real time,
    /// the receiver's clock left behind the browser's.
    Behind,
    /// A visitor took over.
    Canceled,
}

impl Phase {
    /// Its name, as the page reports it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Boot => "boot",
            Self::Fast => "fast",
            Self::CatchingUp => "catching up",
            Self::Waiting => "waiting",
            Self::Locked => "locked",
            Self::GaveUp => "gave up",
            Self::Behind => "behind",
            Self::Canceled => "canceled",
        }
    }

    /// Whether the sequence still drives the run.
    #[must_use]
    pub fn active(self) -> bool {
        matches!(
            self,
            Self::Boot | Self::Fast | Self::CatchingUp | Self::Waiting
        )
    }
}

/// The catch-up's gain on the browser's clock over its window so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Gain {
    /// The page's clock counted in the window.
    over: Duration,
    /// What the receiver's clock gained on the browser's over it.
    gained: SignedDuration,
}

/// The sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sequence {
    /// Where it stands.
    phase: Phase,
    /// Whether the display has shown the banner.
    banner: bool,
    /// Whether it puts the receiver's clock on the browser's: the run
    /// put the engine's start early for it.
    chases: bool,
    /// The page's clock and the receiver's clock ahead of the browser's
    /// at the last look in the catch-up.
    last: Option<(Duration, SignedDuration)>,
    /// The catch-up's gain over its window so far.
    gain: Gain,
}

impl Sequence {
    /// The sequence from the power-up, putting the receiver's clock on
    /// the browser's if `chases`.
    pub(crate) fn new(chases: bool) -> Self {
        Self {
            phase: Phase::Boot,
            banner: false,
            chases,
            last: None,
            gain: Gain::default(),
        }
    }

    /// Where it stands.
    pub(crate) fn phase(self) -> Phase {
        self.phase
    }

    /// Whether the receiver's clock, `ahead` of the browser's, is to be
    /// run up to it: how much board time a flat-out frame may run
    /// before it would pass it, if the sequence is running flat out to
    /// it.
    pub(crate) fn short_of(self, ahead: Option<SignedDuration>) -> Option<Duration> {
        let running = matches!(self.phase, Phase::Fast | Phase::CatchingUp);
        let behind = (-ahead?).try_into().unwrap_or(Duration::ZERO);
        (self.chases && running).then_some(behind)
    }

    /// What the run owes at real time once the sequence has handed the
    /// receiver's clock, `ahead` of the browser's, over to it: how far
    /// it is behind, if it has just been run up to the browser's.
    pub(crate) fn owes(self, ahead: Option<SignedDuration>) -> Duration {
        let handed = matches!(self.phase, Phase::Locked | Phase::Waiting);
        match ahead {
            Some(ahead) if self.chases && handed => (-ahead).try_into().unwrap_or(Duration::ZERO),
            _ => Duration::ZERO,
        }
    }

    /// `run`, its page `page`, looked at after a frame, the receiver's
    /// clock `ahead` of the browser's: the fast-forward started once
    /// the banner's scroll is over, the warm-up skipped if it is short
    /// of its end; then the fast-forward's end followed, and the
    /// receiver's clock run up to the browser's; the page's clock
    /// reading `wall`.
    pub(crate) fn look(
        &mut self,
        run: &mut Run,
        page: &Shared,
        wall: Duration,
        ahead: Option<SignedDuration>,
    ) {
        let on_time = |ahead: Option<SignedDuration>| {
            ahead.is_some_and(|ahead| {
                -ahead <= SignedDuration::try_from(HAND_OFF).unwrap_or_default()
            })
        };
        match self.phase {
            Phase::Boot => {
                let banner = page.display_text().is_some_and(|text| text == BANNER);
                self.banner |= banner;
                let seconds = run.run_time().unwrap_or_default();
                if (self.banner && !banner) || seconds >= SCROLL_LIMIT {
                    if page.warming() == Some(true) {
                        page.respond(&skip_warm_up(), wall);
                    }
                    self.phase = match run.fast_forward(Target::Lock) {
                        Ok(()) => Phase::Fast,
                        Err(_) => Phase::Canceled,
                    };
                }
            }
            Phase::Fast => {
                self.phase = match run.fast_forward_report().map(|report| report.phase) {
                    Some(Forward::Running) if self.chases && on_time(ahead) => {
                        run.cancel_fast_forward();
                        Phase::Waiting
                    }
                    Some(Forward::Running) => Phase::Fast,
                    Some(Forward::Reached) if self.chases && !on_time(ahead) => {
                        self.catch_up(run, wall, ahead)
                    }
                    Some(Forward::Reached) => Phase::Locked,
                    Some(Forward::GaveUp) => Phase::GaveUp,
                    Some(Forward::Canceled) | None => Phase::Canceled,
                };
            }
            Phase::CatchingUp => {
                if on_time(ahead) {
                    self.at_real_time(run, Phase::Locked);
                } else if !self.gaining(wall, ahead) {
                    self.at_real_time(run, Phase::Behind);
                }
            }
            Phase::Waiting => {
                if run.lock_shown() {
                    self.phase = Phase::Locked;
                }
            }
            Phase::Locked | Phase::GaveUp | Phase::Behind | Phase::Canceled => {}
        }
    }

    /// The catch-up started at the page's clock `wall`, the receiver's
    /// clock `ahead` of the browser's: the run flat out.
    fn catch_up(&mut self, run: &mut Run, wall: Duration, ahead: Option<SignedDuration>) -> Phase {
        if run.set_speed(Speed::Max).is_err() {
            return Phase::Locked;
        }
        self.last = ahead.map(|ahead| (wall, ahead));
        self.gain = Gain::default();
        Phase::CatchingUp
    }

    /// The run back at real time, the sequence at `phase`.
    fn at_real_time(&mut self, run: &mut Run, phase: Phase) {
        // real time is a speed every run that fast-forwards takes
        let _ = run.set_speed(Speed::REAL_TIME);
        self.phase = phase;
    }

    /// Whether the catch-up still gains on the browser's clock, the
    /// page's clock reading `wall` and the receiver's clock `ahead` of
    /// the browser's: false once a whole window has gained less than
    /// `CATCH_UP_LEAST`, gaps of the page away not counted.
    fn gaining(&mut self, wall: Duration, ahead: Option<SignedDuration>) -> bool {
        let Some(ahead) = ahead else {
            return true;
        };
        if let Some((then, was)) = self.last.replace((wall, ahead)) {
            let interval = wall.saturating_sub(then);
            if interval <= AWAY {
                self.gain.over += interval;
                self.gain.gained += ahead - was;
            }
        }
        if self.gain.over < CATCH_UP_WINDOW {
            return true;
        }
        let gaining =
            self.gain.gained >= SignedDuration::try_from(CATCH_UP_LEAST).unwrap_or_default();
        self.gain = Gain::default();
        gaining
    }

    /// A visitor took over: the sequence drives the run no more, its
    /// fast-forward canceled and a catch-up ended, the run back at real
    /// time, the speed before the sequence's.
    pub(crate) fn take_over(&mut self, run: &mut Run) {
        if self.phase == Phase::CatchingUp {
            self.at_real_time(run, Phase::Canceled);
        }
        if self.phase.active() {
            run.cancel_fast_forward();
            self.phase = Phase::Canceled;
        }
    }
}
