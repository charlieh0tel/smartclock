//! The page's default sequence (docs/emulator.md, "In a browser"),
//! `--fast-forward-after-boot`: the 58503A's power-up at the run's
//! speed, through the lamp test and the banner's scroll, then the
//! warm-up skipped and the run's own fast-forward to the lock
//! (`mc683xx::Run::fast_forward`), which goes back to the speed after
//! it.  A visitor's speed, fast-forward or control but the warm-up's
//! skip takes over from it (`routes::takes_over`).

use std::time::Duration;

use smartclock_emu::fast_forward::EXPECTED_SPEED;
use smartclock_emu::fast_forward::Phase as Forward;
use smartclock_emu::fast_forward::Target;
use smartclock_emu::fast_forward::set_back;
use smartclock_emu::mc683xx::Run;
use smartclock_emu::panel::routes::Shared;
use smartclock_emu::panel::routes::skip_warm_up;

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

/// How far the synthetic engine's start is put early for a board
/// expected to lock at `lock`: the board time the sequence gains on the
/// wall's, the scroll shown at real time.
#[must_use]
pub fn early(lock: Duration) -> Duration {
    set_back(lock, EXPECTED_SCROLL, EXPECTED_SPEED)
}

/// Where the sequence stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// The power-up shown at the run's speed.
    Boot,
    /// The run's fast-forward to the lock going.
    Fast,
    /// The fast-forward reached the lock.
    Locked,
    /// The fast-forward gave up.
    GaveUp,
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
            Self::Locked => "locked",
            Self::GaveUp => "gave up",
            Self::Canceled => "canceled",
        }
    }

    /// Whether the sequence still drives the run.
    #[must_use]
    pub fn active(self) -> bool {
        matches!(self, Self::Boot | Self::Fast)
    }
}

/// The sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sequence {
    /// Where it stands.
    phase: Phase,
    /// Whether the display has shown the banner.
    banner: bool,
}

impl Sequence {
    /// The sequence from the power-up.
    pub(crate) fn new() -> Self {
        Self {
            phase: Phase::Boot,
            banner: false,
        }
    }

    /// Where it stands.
    pub(crate) fn phase(self) -> Phase {
        self.phase
    }

    /// `run`, its page `page`, looked at after a frame: the fast-forward
    /// started once the banner's scroll is over, the warm-up skipped if
    /// it is short of its end; then the fast-forward's end followed;
    /// the page's clock reading `wall`.
    pub(crate) fn look(&mut self, run: &mut Run, page: &Shared, wall: Duration) {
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
                    Some(Forward::Running) => Phase::Fast,
                    Some(Forward::Reached) => Phase::Locked,
                    Some(Forward::GaveUp) => Phase::GaveUp,
                    Some(Forward::Canceled) | None => Phase::Canceled,
                };
            }
            Phase::Locked | Phase::GaveUp | Phase::Canceled => {}
        }
    }

    /// A visitor took over: the sequence drives the run no more.
    pub(crate) fn take_over(&mut self) {
        if self.phase.active() {
            self.phase = Phase::Canceled;
        }
    }
}
