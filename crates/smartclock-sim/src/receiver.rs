//! The simulated receiver's state and its answers.

use std::collections::VecDeque;

use crate::installer::Installer;
use crate::settings::SIMULATED_POSITION;
use crate::settings::Settings;
use smartclock::command::CommandId;
use smartclock::command::Dialect;
use smartclock::device::LOG_WRAP_CAPACITY;
use smartclock::device::RESET_LOG_CAPACITY;
use smartclock::scpi::lookup;
use smartclock::scpi::same_header;
use smartclock::types::BaudRate;
use smartclock::types::EfcPercent;
use smartclock::types::Framing;
use smartclock::types::HoldoverWaitReason;
use smartclock::types::SmartClockMode;

/// What the receiver sends back, before framing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// Response lines, if any.  A setter returns none.
    pub lines: Vec<String>,
    /// Whether the command was accepted.
    pub accepted: bool,
}

impl Answer {
    /// A command that produced no output.
    pub(crate) fn silent() -> Self {
        Self {
            lines: Vec::new(),
            accepted: true,
        }
    }

    /// A single line of output.
    pub(crate) fn line(text: impl Into<String>) -> Self {
        Self {
            lines: vec![text.into()],
            accepted: true,
        }
    }
}

/// Whether the Z3817A 3752's control port, its SCI, echoes by default:
/// `echo`, `+5` of `sci_settings_defaults` (`0x4153a`), is 1, the
/// default `parameter_record_read` (`0x41afa`) falls back to
/// (`sci_settings_record`,
/// third_party/firmware/rewritten/z3817a-3752/types/smartclock.h).
const Z3817A_ECHO: bool = true;

/// The prompt, spaced as the receiver spaces it.
///
/// Note the space before the angle bracket.  The manuals print
/// `scpi>`; the wire carries `scpi > `, and getting that wrong is what
/// stopped the first attempt at talking to a real one.
pub(crate) const PROMPT: &str = "scpi > ";

/// How many errors the queue holds: thirty, 097-59551-02 5-31.  Public
/// so a test can state the bound it expects rather than repeating the
/// number.
pub const MAX_ERRORS: usize = 30;

/// SCPI's "Queue overflow", which a full queue reports in place of its
/// last entry.
const QUEUE_OVERFLOW_CODE: i32 = -350;
const QUEUE_OVERFLOW_MESSAGE: &str = "Queue overflow";

/// SCPI's "Undefined header", for a keyword the receiver has no
/// handler for.
const UNDEFINED_HEADER_CODE: i32 = -113;
const UNDEFINED_HEADER: &str = "Undefined header";

/// Today, less one GPS epoch, as firmware predating the 2019 wrap
/// reports it.
///
/// Derived rather than hardcoded.  A fixed date is only exactly one
/// epoch behind on one day of the year, and the rollover check accepts
/// only whole multiples -- so a constant here quietly stopped
/// exercising the rollover path the day after it was written, which is
/// precisely the path the date display exists for.
fn rolled_back_date() -> jiff::civil::Date {
    const EPOCH_DAYS: i32 = 1024 * 7;
    utc_now()
        .date()
        .saturating_sub(jiff::Span::new().days(EPOCH_DAYS))
}

/// The host's time in UTC, as the receiver reports its own and as the
/// daemon's rollover check compares against.  The local date differs
/// from it for part of every day, and on those hours the offset is not
/// a whole epoch, so the check correctly declines to call it a
/// rollover.  The time of day follows it too, so a clock drawn from the
/// receiver's time moves as a real one's does.
fn utc_now() -> jiff::civil::DateTime {
    jiff::Timestamp::now()
        .to_zoned(jiff::tz::TimeZone::UTC)
        .datetime()
}

/// Where the instrument starts saying its log is nearly full.
const LOG_ALMOST_FULL_AT: i64 = 200;

/// What the instrument writes as entry one after a clear: `log_erase`
/// appends it when every page write took
/// (`third_party/firmware/rewritten/58503a-3704/log.c` 111-113).
const CLEARED_MESSAGE: &str = "Log cleared";

/// The day the simulated log's own clock starts from, in the
/// receiver's rolled-back calendar.
const LOG_CLOCK_DAY: &str = "20050728";

/// One diagnostic log entry: its stamp, in the receiver's calendar,
/// and its message.  The heading's number is its place in the log.
#[derive(Debug, Clone, PartialEq, Eq)]
struct LogEntry {
    stamp: String,
    message: String,
}

/// One entry of the log the simulated receiver is built with.
///
/// The messages repeat in a short cycle rather than being all the same,
/// so a reader that keys entries by their text rather than by their
/// number is caught here instead of in the field.
///
/// `era` counts refills since the log was built, and moves the date,
/// so a log cleared and refilled to the same count reads differently.
fn log_entry(entry: i64, era: i64) -> LogEntry {
    const MESSAGES: [&str; 4] = [
        "Holdover started, not tracking GPS",
        "Holdover ended",
        "Position survey complete",
        "Power on",
    ];
    let minute = entry % 60;
    let day = 27 + era;
    LogEntry {
        stamp: format!("200507{day:02}.06:{minute:02}:34"),
        message: MESSAGES[(entry as usize) % MESSAGES.len()].to_owned(),
    }
}

/// A full log of `capacity` entries.
fn built_log(era: i64, capacity: i64) -> Vec<LogEntry> {
    (1..=capacity).map(|entry| log_entry(entry, era)).collect()
}

/// A status screen with plausible contents, in the layout firmware
/// 3704-C uses: an `SS` column and underscore padding.
const SCREEN: &str = include_str!("screen.txt");

/// `mode` as `:SYNChronization:STATe?` answers it (097-59551-02 5-22).
fn mode_word(mode: SmartClockMode) -> &'static str {
    match mode {
        SmartClockMode::Locked => "LOCK",
        SmartClockMode::Recovery => "REC",
        SmartClockMode::Holdover => "HOLD",
        SmartClockMode::Waiting => "WAIT",
        SmartClockMode::PowerUp => "POW",
        SmartClockMode::Other => "OTH",
    }
}

/// `reason` as `:SYNChronization:HOLDover:WAITing?` answers it
/// (097-59551-02 5-27).
fn reason_word(reason: HoldoverWaitReason) -> &'static str {
    match reason {
        HoldoverWaitReason::Hardware => "HARD",
        HoldoverWaitReason::Gps => "GPS",
        HoldoverWaitReason::Limit => "LIM",
        HoldoverWaitReason::None => "NONE",
    }
}

/// A simulated 58503A.
///
/// Values drift a little with each poll, because a simulator that
/// returns a constant hides exactly the bugs worth finding: a trend
/// that never moves, a chart that cannot scale itself, an average that
/// is indistinguishable from a single sample.
#[derive(Debug)]
pub struct Receiver {
    /// Optional flash/installer model, absent in ordinary monitoring tests.
    pub installer: Option<Installer>,
    /// What `*IDN?` returns.
    pub identity: String,
    /// Raw EFC, the 20-bit value.
    pub efc_raw: u32,
    /// Internal temperature, degrees Celsius.
    pub temperature: f64,
    /// 1 PPS against GPS, in seconds.
    pub time_interval: f64,
    /// Hardware condition register.
    pub hardware: u16,
    /// The mode `:SYNChronization:STATe?` answers.
    pub mode: SmartClockMode,
    /// Why it has not left holdover.
    pub waiting: HoldoverWaitReason,
    /// Which command tree to answer on.
    pub dialect: Dialect,
    /// Whether what it is sent comes back.  The 58503A, the Z3805A and
    /// the Z3817A echo; the bench Z3801A does not, so a command with no
    /// reply arrives as nothing but the next prompt.
    pub echo: bool,
    /// How many commands have been answered.
    ticks: u64,
    /// What the drifting values move around.  Captured when the
    /// receiver is built, so a receiver configured with a railed EFC
    /// stays railed instead of being reset on the first command.
    base: Base,
    /// Errors waiting to be read, oldest first.
    errors: VecDeque<(i32, String)>,
    /// The diagnostic log, oldest first: entry `n` is `log[n - 1]`.
    /// Cleared, it holds the receiver's own "Log cleared" marker.
    log: Vec<LogEntry>,
    /// How many times the log has been refilled; see [`log_entry`].
    log_era: i64,
    /// Seconds the log's clock has run, which stamps each entry written
    /// while the simulator runs.  A second per entry, so no two read
    /// alike, unless it is stopped.
    log_clock: i64,
    /// The reset-cause log, `:DIAGnostic:SLOG`, oldest first: entry `n`
    /// is `reset_log[n - 1]`.  Built holding the "Log cleared" marker a
    /// cleared one starts with.
    reset_log: Vec<LogEntry>,
    /// Whether the log's clock stands still, as the receiver's
    /// effectively does within one second, or counting from a stale
    /// date before first lock: every entry is then stamped alike, and
    /// two clears leave identical markers.
    pub log_clock_stopped: bool,
    /// `:DIAGnostic:LOG:WRAP`, on the images that have it: whether a
    /// full log overwrites its oldest entry rather than refusing a new
    /// one (`third_party/firmware/rewritten/58503b-1.01.04/log.c`
    /// 452-500).  Overwriting, the count stays at the log's size and
    /// every entry's number moves down by one.  `None` is a receiver
    /// without the setting, as the 58503A this simulates is, which
    /// answers the query -113.
    pub log_wrap: Option<bool>,
    /// How many diagnostic log entries it holds: the 58503A's
    /// [`LOG_WRAP_CAPACITY`], or, for an image of the 3543's generation,
    /// [`smartclock::device::LOG_3543_CAPACITY`].  A refill fills it.
    pub log_capacity: i64,
    /// Event registers, latched until read.
    ///
    /// Modeled rather than answered from the conditions, because the
    /// difference is the whole character of an event register: it holds
    /// a transition until somebody takes it, and taking it is what
    /// clears it.  A simulator that answered these from the current
    /// condition would return the same value forever and hide every
    /// bug in code that assumes reading empties them.
    events: Events,
    /// Events latched again as soon as `*CLS` has cleared them, as what
    /// caused them happening again latches them: each a register, as
    /// [`Receiver::raise_event`] takes it, and its bits.
    pub relatching: Vec<(String, u16)>,
    /// Refuse every command the receiver would otherwise answer.
    ///
    /// A receiver that says no to everything is not a broken link, and
    /// the daemon has to tell the two apart: see
    /// [`Receiver::refusing`].
    refuse_everything: bool,
    /// Commands answered with a line that parses as nothing.
    ///
    /// For making a poll fail partway, after the fields read before
    /// the garbled one: the case where half-read values could leak out
    /// as though the whole poll had succeeded.  Matched ignoring case.
    pub garbled: Vec<String>,
    /// Commands refused with -230, as the receiver refuses a value it
    /// does not have.  Matched ignoring case.
    pub refused: Vec<String>,
    /// Whether its GPS engine takes a new position while it holds one,
    /// as a Furuno does and an Oncore does not
    /// (docs/firmware/defects-by-model.md).
    pub replaces_position: bool,
    /// Commands answered -113, as firmware answers a keyword its tree
    /// lists but whose handler is a stub: the Z3817A's oven current.
    /// Matched ignoring case.
    pub undefined: Vec<String>,
    /// Commands answered as usual while the receiver raises an error of
    /// its own, queued as it answers: an error arriving partway through
    /// a session, after identifying the receiver read the queue empty.
    /// Each is the command, matched ignoring case, and the error's code
    /// and message.
    pub raising: Vec<(String, i32, String)>,
    /// The settings its set commands change and its queries report.
    pub settings: Settings,
    /// What `:DIAGnostic:REFerence:STATus?` answers, a Z3817A's time
    /// reference as `+r,+m,e,g,p`.  `None` answers -113, as a receiver
    /// without the keyword does.
    pub reference: Option<String>,
    /// Whether it has restarted warm since its last cold start: Position
    /// Hold, the Powerup summary and the power-up flags then read clear,
    /// as the firmware leaves them (`docs/firmware/restart.md`, "The
    /// status registers after a warm start").  The log's `Re-boot` is
    /// the caller's to write.
    pub warm_restarted: bool,
    /// Whether the receiver has ever had a fix.
    ///
    /// Until it has, everything derived from GPS -- the date, the time,
    /// the position, the time interval -- is refused with -230, and
    /// there is no way to hurry it.  A cold unit is not a broken one,
    /// and it is the state a receiver spends its first minutes in, so
    /// it is the state most likely to be met and least likely to be
    /// tested against.
    no_fix: bool,
}

/// The latched event registers, by the same short names the daemon
/// records them under.
#[derive(Debug, Clone, Copy, Default)]
struct Events {
    standard: u16,
    operation: u16,
    questionable: u16,
    hardware: u16,
    holdover: u16,
    powerup: u16,
}

/// The values drift moves around.
#[derive(Debug, Clone, Copy)]
struct Base {
    efc_raw: u32,
    temperature: f64,
    time_interval: f64,
}

impl Receiver {
    /// Capture the current values as what drift should move around.
    ///
    /// Called after construction, so a caller can set any field and
    /// have the drift respect it.
    fn settle(mut self) -> Self {
        self.base = Base {
            efc_raw: self.efc_raw,
            temperature: self.temperature,
            time_interval: self.time_interval,
        };
        self
    }
}

impl Default for Receiver {
    fn default() -> Self {
        Self {
            identity: "HEWLETT-PACKARD,58503A,0000A00000,3704-C".to_owned(),
            installer: None,
            efc_raw: 713_587,
            temperature: 37.40,
            time_interval: -4.8e-9,
            hardware: 0,
            mode: SmartClockMode::Locked,
            waiting: HoldoverWaitReason::None,
            dialect: Dialect::Hp58503,
            echo: true,
            ticks: 0,
            refuse_everything: false,
            garbled: Vec::new(),
            refused: Vec::new(),
            replaces_position: false,
            undefined: Vec::new(),
            raising: Vec::new(),
            reference: None,
            warm_restarted: false,
            settings: Settings::holding(),
            no_fix: false,
            base: Base {
                efc_raw: 713_587,
                temperature: 37.40,
                time_interval: -4.8e-9,
            },
            errors: VecDeque::new(),
            events: Events::default(),
            relatching: Vec::new(),
            log: built_log(0, LOG_WRAP_CAPACITY),
            log_era: 0,
            log_clock: 0,
            log_clock_stopped: false,
            log_wrap: None,
            log_capacity: LOG_WRAP_CAPACITY,
            reset_log: vec![LogEntry {
                stamp: format!("{LOG_CLOCK_DAY}.00:00:00"),
                message: CLEARED_MESSAGE.to_owned(),
            }],
        }
    }
}

impl Receiver {
    /// A receiver reporting a fault, for testing the paths that only
    /// run when something is wrong.
    pub fn faulty() -> Self {
        Self {
            // Bit 6 is EFC near full scale, bit 7 is at full scale.
            hardware: 1 << 6,
            efc_raw: 1_040_000,
            mode: SmartClockMode::Holdover,
            waiting: HoldoverWaitReason::Gps,
            ..Self::default()
        }
        .settle()
    }

    /// This receiver waiting to recover from holdover for `reason`; for
    /// the limit, with its 1 PPS past it.
    pub fn waiting_for(self, reason: HoldoverWaitReason) -> Self {
        /// As far off as a restart without the GPS 1 PPS left a 58503A
        /// 3704 in the emulator, seconds.
        const PAST_LIMIT: f64 = 62e-3;
        let time_interval = match reason {
            HoldoverWaitReason::Limit => PAST_LIMIT,
            _ => self.time_interval,
        };
        Self {
            mode: SmartClockMode::Waiting,
            waiting: reason,
            time_interval,
            ..self
        }
        .settle()
    }

    /// A 58503A whose NV register a firmware of another revision has
    /// just refused: every setting at the 3704's default, surveying.
    pub fn wiped() -> Self {
        Self {
            settings: Settings::default(),
            ..Self::default()
        }
        .settle()
    }

    /// A Z3801A: its identity, its command tree, and no echo.
    pub fn z3801a() -> Self {
        Self::default().as_z3801a()
    }

    /// This receiver, faulty or not, as a Z3801A.
    pub fn as_z3801a(self) -> Self {
        Self {
            identity: "HEWLETT-PACKARD,Z3801A,0000A00000,3543-A".to_owned(),
            dialect: Dialect::Z3801,
            echo: false,
            ..self
        }
        .settle()
    }

    /// A Z3817A: the Z3801A's tree under its own identity, with the
    /// oven-current stub its 3752 firmware answers -113, fed a VALID
    /// record, the GPS records and 1 PPS on TIMEREF2, echoing as its
    /// image's default has it (`Z3817A_ECHO`).
    pub fn z3817a() -> Self {
        Self::default().as_z3817a()
    }

    /// This receiver, faulty or not, as a Z3817A.
    pub fn as_z3817a(self) -> Self {
        let mut receiver = Self {
            identity: "HEWLETT-PACKARD,Z3817A,0000A00000,3752-A".to_owned(),
            reference: Some("+2,+1,1,1,1".to_owned()),
            echo: Z3817A_ECHO,
            ..self.as_z3801a()
        };
        receiver
            .undefined
            .push(":DIAGnostic:ROSCillator:CURRent?".to_owned());
        receiver
    }

    /// This receiver with its port at `baud` and `framing`, which its
    /// serial port queries answer: the line `smartclock-sim` serves.
    pub fn at_line(mut self, baud: BaudRate, framing: Framing) -> Self {
        self.settings.baud = baud.get();
        self.settings.framing = framing;
        self
    }

    /// A receiver that has never had a fix, as one is for its first
    /// minutes from cold and for as long as it cannot see the sky.
    ///
    /// Everything derived from GPS is refused with -230.  A poll must
    /// come back with the rest of the tier regardless: on a real
    /// Z3805A a bare `?` on the date meant the slow tier never
    /// completed once, so the log count, the oven-current coefficient
    /// and the powerup register -- which sit after it -- reported
    /// themselves missing when they had never been asked.
    pub fn cold() -> Self {
        Self {
            no_fix: true,
            ..Self::default()
        }
        .settle()
    }

    /// A receiver that refuses every command it would otherwise
    /// answer, with -113.
    ///
    /// For the difference between a receiver saying no and a link that
    /// has gone: only the second is worth reopening the port over, and
    /// treating the first as the second put the daemon in a five-second
    /// reconnect loop against healthy hardware.  Reading the error
    /// queue still works, or nothing could learn why.
    pub fn refusing() -> Self {
        Self {
            refuse_everything: true,
            ..Self::default()
        }
        .settle()
    }

    /// Answer one command.
    pub fn respond(&mut self, command: &str) -> Answer {
        self.ticks += 1;
        self.drift();

        let command = command.trim();
        if command.is_empty() {
            return Answer::silent();
        }
        if self.garbled.iter().any(|g| same_header(command, g)) {
            return Answer::line("#not a reading#");
        }
        if self.refused.iter().any(|r| same_header(command, r)) {
            return self.reject(-230, "Data corrupt or stale");
        }
        if self.undefined.iter().any(|u| same_header(command, u)) {
            return self.reject(UNDEFINED_HEADER_CODE, UNDEFINED_HEADER);
        }
        if let Some((_, code, message)) = self
            .raising
            .iter()
            .find(|(raised_by, _, _)| same_header(command, raised_by))
        {
            let (code, message) = (*code, message.clone());
            self.queue_error(code, &message);
        }
        if let Some(answer) = self.common(command) {
            return answer;
        }
        // The error queue is answered before the table, since reading it
        // is how a caller clears it.
        if same_header(command, ":SYSTem:ERRor?") {
            let (code, message) = self
                .errors
                .pop_front()
                .unwrap_or_else(|| (0, "No error".to_owned()));
            return Answer::line(format!("{code:+},\"{message}\""));
        }

        if let Some(installer) = &mut self.installer {
            match installer.respond(command) {
                Ok(Some(answer)) => {
                    self.errors
                        .extend(installer.queued_by(command).iter().cloned());
                    return answer;
                }
                Err(error) => return self.reject(error.scpi_code(), &error.to_string()),
                Ok(None) => {}
            }
        }
        let (_, argument) = split(command);
        match lookup(self.dialect, command) {
            Some(_) if self.refuse_everything => {
                self.reject(UNDEFINED_HEADER_CODE, UNDEFINED_HEADER)
            }
            Some(spec) => self.answer(spec.id, argument),
            None => self.reject(UNDEFINED_HEADER_CODE, UNDEFINED_HEADER),
        }
    }

    /// The alarm condition register: which groups have something
    /// latched.
    ///
    /// Summarizes the event registers, so it goes out by itself when
    /// they are read -- which is the property that makes reading them
    /// take the operator's lamp away, and the reason the daemon polls
    /// this instead.
    fn alarm_bits(&self) -> u16 {
        const QUESTIONABLE: u16 = 1 << 3;
        const MASTER: u16 = 1 << 6;
        const OPERATION: u16 = 1 << 7;
        let mut bits = 0;
        if self.events.questionable != 0 {
            bits |= QUESTIONABLE;
        }
        if self.events.operation != 0
            || self.events.hardware != 0
            || self.events.holdover != 0
            || self.events.powerup != 0
        {
            bits |= OPERATION;
        }
        if bits & self.settings.alarm_enable != 0 {
            bits |= MASTER;
        }
        bits
    }

    /// Read one event register and clear it, as the instrument does.
    fn take_event(&mut self, which: fn(&mut Events) -> &mut u16) -> u16 {
        std::mem::take(which(&mut self.events))
    }

    /// Latch an event, as a transition would.
    ///
    /// Public so a test can make something happen and then check that
    /// reading it once returns it and reading it twice does not.
    pub fn raise_event(&mut self, register: &str, bits: u16) {
        let field = match register {
            "standard" => &mut self.events.standard,
            "operation" => &mut self.events.operation,
            "questionable" => &mut self.events.questionable,
            "hardware" => &mut self.events.hardware,
            "holdover" => &mut self.events.holdover,
            "powerup" => &mut self.events.powerup,
            _ => return,
        };
        *field |= bits;
    }

    /// Clear the log and fill it again to the same count with different
    /// entries, as happens while nothing is watching.
    ///
    /// The count alone cannot show that this happened, which is the
    /// case a reader has to catch before erasing what it thinks it
    /// holds.
    pub fn refill_log(&mut self) {
        self.log_era += 1;
        self.log = built_log(self.log_era, self.log_capacity);
    }

    /// As [`Receiver::refill_log`], with entry `same` reading exactly as
    /// it did before: the receiver repeats a power-on stamp and message,
    /// so one matching entry is not proof of the same log.
    pub fn refill_log_matching(&mut self, same: i64) {
        self.refill_log();
        if let Some(slot) = usize::try_from(same - 1)
            .ok()
            .and_then(|at| self.log.get_mut(at))
        {
            *slot = log_entry(same, 0);
        }
    }

    /// How many diagnostic log entries are held.
    pub fn log_entries(&self) -> i64 {
        self.log.len() as i64
    }

    /// The diagnostic log's messages, oldest first.
    pub fn log_messages(&self) -> Vec<String> {
        self.log.iter().map(|entry| entry.message.clone()).collect()
    }

    /// Write an entry to the diagnostic log, as the receiver does when
    /// something happens, stamped by the log's clock.
    ///
    /// A full log refuses it unless it wraps: `log_append` returns
    /// `RECORDS_LOG_FULL` (`third_party/firmware/rewritten/58503a-3704/log.c`
    /// 287-289), and with `:DIAGnostic:LOG:WRAP` set it overwrites the
    /// oldest instead.
    pub fn log_event(&mut self, message: &str) {
        let full = self.log_entries() >= self.log_capacity;
        if full && self.log_wrap != Some(true) {
            return;
        }
        if full {
            self.log.remove(0);
        }
        let stamp = self.log_stamp();
        self.log.push(LogEntry {
            stamp,
            message: message.to_owned(),
        });
    }

    /// Clear the diagnostic log, as `:DIAGnostic:LOG:CLEar` does, or
    /// the firmware itself when its settings fall back to defaults: it
    /// is left holding one "Log cleared" entry, stamped when it was
    /// cleared (`third_party/firmware/rewritten/58503a-3704/log.c`
    /// 90-115).
    pub fn clear_log(&mut self) {
        self.log.clear();
        let stamp = self.log_stamp();
        self.log.push(LogEntry {
            stamp,
            message: CLEARED_MESSAGE.to_owned(),
        });
    }

    /// Empty the log without its "Log cleared" marker, as a clear
    /// leaves it when a page write fails or the receiver resets partway
    /// through: `log_erase` appends the marker only when every write
    /// took (`third_party/firmware/rewritten/58503a-3704/log.c` 111-113).
    pub fn erase_log_without_marker(&mut self) {
        self.log.clear();
    }

    /// How many reset-cause log entries are held.
    pub fn reset_log_entries(&self) -> i64 {
        self.reset_log.len() as i64
    }

    /// The reset-cause log's messages, oldest first.
    pub fn reset_log_messages(&self) -> Vec<String> {
        self.reset_log
            .iter()
            .map(|entry| entry.message.clone())
            .collect()
    }

    /// Restart warm, recording `causes` in the reset-cause log, stamped
    /// alike by the log's clock, as `log_reset_cause` writes an
    /// exception and a crash message of one reset.  A full log records
    /// nothing: it never wraps (`third_party/firmware/rewritten/58503a-3704/log.c`
    /// 405-470).  A cold start records nothing at all, so has no
    /// counterpart here.
    pub fn warm_restart(&mut self, causes: &[&str]) {
        let stamp = self.log_stamp();
        for cause in causes {
            if self.reset_log_entries() >= RESET_LOG_CAPACITY {
                return;
            }
            self.reset_log.push(LogEntry {
                stamp: stamp.clone(),
                message: (*cause).to_owned(),
            });
        }
    }

    /// Clear the reset-cause log, as `:DIAGnostic:SLOG:CLEar` does, or
    /// the firmware itself when its settings fall back to defaults: it
    /// is left holding one "Log cleared" entry
    /// (`third_party/firmware/rewritten/58503a-3704/log.c` 348-368).
    pub fn clear_reset_log(&mut self) {
        let stamp = self.log_stamp();
        self.reset_log = vec![LogEntry {
            stamp,
            message: CLEARED_MESSAGE.to_owned(),
        }];
    }

    /// Answer a read of the reset-cause log: entry `argument`, or the
    /// newest with none; -300 when the log is empty, -222 for a number
    /// outside it (`third_party/firmware/rewritten/common/scpi_diagnostic.c`
    /// 199-234).
    fn read_reset_log(&mut self, argument: &str) -> Answer {
        if self.reset_log.is_empty() {
            return self.reject(-300, "Device-specific error");
        }
        let entry = argument.parse::<i64>().unwrap_or(self.reset_log_entries());
        match entry_line(&self.reset_log, entry) {
            Some(line) => Answer::line(line),
            None => self.reject(-222, "Data out of range"),
        }
    }

    /// The next stamp from the log's clock, `YYYYMMDD.HH:MM:SS`.
    fn log_stamp(&mut self) -> String {
        const SECONDS_PER_MINUTE: i64 = 60;
        const SECONDS_PER_HOUR: i64 = 60 * SECONDS_PER_MINUTE;
        if !self.log_clock_stopped {
            self.log_clock += 1;
        }
        let t = self.log_clock;
        format!(
            "{LOG_CLOCK_DAY}.{:02}:{:02}:{:02}",
            t / SECONDS_PER_HOUR,
            t % SECONDS_PER_HOUR / SECONDS_PER_MINUTE,
            t % SECONDS_PER_MINUTE
        )
    }

    /// Entry `entry` of the diagnostic log, as [`entry_line`] gives it.
    fn log_line(&self, entry: i64) -> Option<String> {
        entry_line(&self.log, entry)
    }

    /// Put an error in the queue that no command of ours caused.
    ///
    /// The receiver raises errors on its own -- a failed self test, a
    /// reference lost -- and those are the ones worth having, because
    /// an error raised by a command we sent is read back by the session
    /// to explain that command's failure and never reaches the queue
    /// again.  Seeding one is the only way to exercise the code that
    /// collects the rest.
    pub fn queue_error(&mut self, code: i32, message: &str) {
        self.errors.push_back((code, message.to_owned()));
    }

    /// The prompt that ends an exchange: `scpi > ` while the error
    /// queue is empty, and `E-nnn> ` while it holds anything, the
    /// prompt reflecting the queue (097-59551-02, 5-41) until
    /// `:SYSTem:ERRor?` or `*CLS` empties it.  Spaced as the 58503A's
    /// recorded probe has it: no space before the bracket, where
    /// `scpi > ` has one.
    ///
    /// The code shown is the newest queued, while `:SYSTem:ERRor?`
    /// returns the oldest first: a Z3805A with -113 then -108 queued
    /// prompted `E-108> `, and again after giving up the -113
    /// (`docs/protocol.md`, "The error prompt").
    pub(crate) fn prompt(&self) -> String {
        match self.errors.back() {
            None => PROMPT.to_owned(),
            Some((code, _)) => format!("E{code}> "),
        }
    }

    /// The prompt after a line too long for the input buffer, which is
    /// discarded with an error queued for it.
    pub(crate) fn overrun(&mut self) -> String {
        self.queue_error(-363, "Input buffer overrun");
        self.prompt()
    }

    /// The operation condition register this receiver would report.
    ///
    /// Assembled from the state the simulator already keeps rather than
    /// stored separately, so it cannot disagree with the mode the other
    /// commands answer from.
    fn operation_bits(&self) -> u16 {
        const POWERUP_SUMMARY: u16 = 1;
        const LOCKED: u16 = 1 << 1;
        const POSITION_HOLD: u16 = 1 << 3;
        const REFERENCE_VALID: u16 = 1 << 4;
        const LOG_ALMOST_FULL: u16 = 1 << 6;
        let mut bits = if self.warm_restarted {
            0
        } else {
            POWERUP_SUMMARY | POSITION_HOLD
        };
        if !self.held() {
            bits |= LOCKED | REFERENCE_VALID;
        }
        // Derived from how full the log actually is, so clearing it
        // changes the bit.  Answering from a constant would let the
        // daemon's clear-when-full logic loop forever against a
        // receiver that never stopped saying it was full.
        if self.log_entries() >= LOG_ALMOST_FULL_AT {
            bits |= LOG_ALMOST_FULL;
        }
        bits
    }

    /// Whether it is in holdover, waiting to recover or not.
    fn held(&self) -> bool {
        matches!(
            self.mode,
            SmartClockMode::Holdover | SmartClockMode::Waiting
        )
    }

    /// `:STATus:OPERation:POWerup:CONDition?`: every flag set, unless
    /// it restarted warm.
    fn powerup_bits(&self) -> u16 {
        /// First satellite tracked, oven warm, date and time valid.
        const POWERED_UP: u16 = 0b111;
        if self.warm_restarted { 0 } else { POWERED_UP }
    }

    /// Nudge the values a little, so nothing reads as a constant.
    ///
    /// Around the base rather than around a fixed number: a receiver
    /// built with a railed EFC has to stay railed, or the fault it was
    /// created to represent disappears on the first command.
    fn drift(&mut self) {
        // A slow ramp on EFC and a faster cycle on the interval, which
        // between them give a trend to plot and a spread to average.
        let phase = (self.ticks % 600) as f64 / 600.0;
        self.efc_raw = self.base.efc_raw.saturating_add((phase * 40.0) as u32);
        self.temperature = self.base.temperature + (self.ticks % 120) as f64 * 0.002;
        self.time_interval = self.base.time_interval + ((self.ticks % 7) as f64 - 3.0) * 1e-9;
    }

    /// IEEE 488.2 common commands, which are not in the dialect table
    /// under the names a caller sends.
    fn common(&mut self, command: &str) -> Option<Answer> {
        Some(match command.to_ascii_uppercase().as_str() {
            "*IDN?" => {
                if let Some(installer) = &self.installer {
                    let (prefix, firmware) = self.identity.rsplit_once(',')?;
                    let (_, suffix) = firmware.rsplit_once('-')?;
                    let revision = if installer.active {
                        installer.revision.clone()
                    } else {
                        installer.primary_revision()
                    };
                    Answer::line(format!("{prefix},{revision}-{suffix}"))
                } else {
                    Answer::line(self.identity.clone())
                }
            }
            "*CLS" => {
                self.errors.clear();
                self.events = Events::default();
                for (register, bits) in self.relatching.clone() {
                    self.raise_event(&register, bits);
                }
                Answer::silent()
            }
            "*TST?" => Answer::line("+0"),
            "*ESR?" => Answer::line(format!("{:+}", self.take_event(|e| &mut e.standard))),
            // The alarm enable register, at the value a 58503A reports
            // from the factory: questionable and operation summaries
            // enabled, command errors not -- which is why a receiver
            // does not alarm on the -230 it returns for a value that
            // does not exist in its current state.
            "*SRE?" => Answer::line(format!("{:+}", self.settings.alarm_enable)),
            // The alarm condition register.  Derived from the latched
            // events rather than answered as a constant: it is what
            // the front-panel lamp is showing, and a simulator that
            // always says zero cannot exercise an alarm at all.  Real
            // time and non-destructive, so reading it must not clear
            // the events it summarizes.
            "*STB?" => Answer::line(format!("{:+}", self.alarm_bits())),
            _ => return None,
        })
    }

    /// Queue an error and refuse.
    ///
    /// The queue is bounded, as the receiver's is: a client sending
    /// nothing but bad commands must not be able to grow it without
    /// limit.  A full one keeps the errors it already holds, turns its
    /// last entry into -350 and discards everything after, which is
    /// what IEEE 488.2 asks for and keeps the earliest error -- the one
    /// that usually explains the rest -- readable.
    fn reject(&mut self, code: i32, message: &str) -> Answer {
        if self.errors.len() >= MAX_ERRORS {
            if let Some(last) = self.errors.back_mut() {
                *last = (QUEUE_OVERFLOW_CODE, QUEUE_OVERFLOW_MESSAGE.to_owned());
            }
        } else {
            self.errors.push_back((code, message.to_owned()));
        }
        Answer {
            lines: Vec::new(),
            accepted: false,
        }
    }

    fn answer(&mut self, id: CommandId, argument: &str) -> Answer {
        // Through the library's own conversion rather than a second
        // copy of the arithmetic, or the simulator could disagree with
        // the code it exists to test.
        let percent = EfcPercent::from_raw(self.efc_raw).map_or(0.0, |e| e.percent());
        match id {
            CommandId::Idn => Answer::line(self.identity.clone()),
            CommandId::SyncState => Answer::line(mode_word(self.mode)),
            CommandId::Tfom => Answer::line("+3"),
            CommandId::Ffom => Answer::line("+1"),
            CommandId::Tinterval => Answer::line(real(self.time_interval)),
            CommandId::Efc => Answer::line(real(percent)),
            CommandId::EfcAbsolute => Answer::line(format!("{:+}", self.efc_raw)),
            CommandId::Temperature => Answer::line(real(self.temperature)),
            CommandId::OvenCurrent => Answer::line(real(104.9)),
            CommandId::OvenTempco => Answer::line(real(-33.65)),
            CommandId::HardwareCondition => Answer::line(format!("{:+}", self.hardware)),
            // Reading an event register is what clears it.
            CommandId::OperEvent => {
                Answer::line(format!("{:+}", self.take_event(|e| &mut e.operation)))
            }
            CommandId::QuestEvent => {
                Answer::line(format!("{:+}", self.take_event(|e| &mut e.questionable)))
            }
            CommandId::HardwareEvent => {
                Answer::line(format!("{:+}", self.take_event(|e| &mut e.hardware)))
            }
            CommandId::HoldoverEvent => {
                Answer::line(format!("{:+}", self.take_event(|e| &mut e.holdover)))
            }
            CommandId::PowerupEvent => {
                Answer::line(format!("{:+}", self.take_event(|e| &mut e.powerup)))
            }
            CommandId::HoldoverWaiting => Answer::line(reason_word(self.waiting)),
            CommandId::HoldoverDuration => Answer::line(format!(
                "{},{}",
                real(if self.held() { 300.0 } else { 0.0 }),
                u8::from(self.held())
            )),
            CommandId::HoldoverUncPred => Answer::line(format!("{},0", real(432e-6))),
            // Only meaningful in holdover; the real receiver declines
            // with -230 otherwise, and callers depend on that.
            CommandId::HoldoverUncNow => {
                if self.held() {
                    Answer::line(real(1.0e-6))
                } else {
                    self.reject(-230, "Data corrupt or stale")
                }
            }
            CommandId::StatusScreen => Answer {
                lines: SCREEN.lines().map(str::to_owned).collect(),
                accepted: true,
            },
            CommandId::StatusScreenLines => Answer::line(format!("{:+}", SCREEN.lines().count())),
            CommandId::PositionAvg | CommandId::PositionActual | CommandId::PositionHoldLast
                if self.no_fix =>
            {
                self.reject(-230, "Data corrupt or stale")
            }
            CommandId::PositionActual if self.settings.holding => {
                Answer::line(self.settings.engine_held.clone())
            }
            CommandId::PositionAvg if self.settings.holding => {
                Answer::line(self.settings.last_held.clone())
            }
            CommandId::PositionAvg | CommandId::PositionActual => Answer::line(SIMULATED_POSITION),
            CommandId::PositionSet
                if !self.replaces_position && self.settings.position_refused(argument) =>
            {
                self.reject(-200, "Execution error")
            }
            CommandId::Date if self.no_fix => self.reject(-230, "Data corrupt or stale"),
            CommandId::Date => {
                let d = rolled_back_date();
                Answer::line(format!("{:+},{:+},{:+}", d.year(), d.month(), d.day()))
            }
            CommandId::Time if self.no_fix => self.reject(-230, "Data corrupt or stale"),
            CommandId::Time => {
                let t = utc_now();
                Answer::line(format!("{:+},{:+},{:+}", t.hour(), t.minute(), t.second()))
            }
            CommandId::LogCount => Answer::line(format!("{:+}", self.log_entries())),
            // The count is a compare-and-swap: the instrument refuses
            // with -222 if it does not match, which is what stops an
            // entry written since the reader last looked from being
            // erased unread; without one it erases unchecked
            // (`third_party/firmware/rewritten/common/scpi_diagnostic.c`
            // 172-191, `common/log.c` 30-40).
            CommandId::LogClear => {
                let claimed = argument.parse::<i64>().ok();
                if claimed.is_some_and(|c| c != self.log_entries()) {
                    self.reject(-222, "Data out of range")
                } else {
                    self.clear_log();
                    Answer::silent()
                }
            }
            // Without an entry number this is the newest entry, with
            // one it is that entry.  An empty log has no newest and is
            // refused -300
            // (`third_party/firmware/rewritten/common/scpi_diagnostic.c`
            // 213-234).
            CommandId::LogRead if self.log.is_empty() => self.reject(-300, "Device-specific error"),
            CommandId::LogRead => {
                let entry = argument.parse::<i64>().unwrap_or(self.log_entries());
                match self.log_line(entry) {
                    Some(line) => Answer::line(line),
                    None => self.reject(-222, "Data out of range"),
                }
            }
            CommandId::ResetLogCount => Answer::line(format!("{:+}", self.reset_log_entries())),
            // The bare node is `READ` with no number, its default child.
            CommandId::ResetLogRead | CommandId::ResetLogNewest => self.read_reset_log(argument),
            // No argument and so no guard: one is refused -108 and
            // nothing is cleared
            // (`third_party/firmware/rewritten/common/scpi_diagnostic.c`
            // 298-305).
            CommandId::ResetLogClear if !argument.is_empty() => {
                self.reject(-108, "Parameter not allowed")
            }
            CommandId::ResetLogClear => {
                self.clear_reset_log();
                Answer::silent()
            }
            // Sign-extended from the setting's byte
            // (`third_party/firmware/rewritten/58503b-1.01.04/scpi_diagnostic.c`
            // 543-549).
            CommandId::LogWrap => match self.log_wrap {
                Some(wrap) => Answer::line(format!("{:+}", i32::from(wrap))),
                None => self.reject(-113, "Undefined header"),
            },
            CommandId::OperCondition => Answer::line(format!("{:+}", self.operation_bits())),
            CommandId::HoldoverCondition => Answer::line(format!("{:+}", u16::from(self.held()))),
            CommandId::PowerupCondition => Answer::line(format!("{:+}", self.powerup_bits())),
            CommandId::SatTracking => Answer::line("+3,+4,+16,+26,+28,+31"),
            CommandId::SatTrackingCount => Answer::line("+6"),
            CommandId::SatVisible => Answer::line("+1,+3,+4,+6,+9,+16,+26,+28,+31"),
            CommandId::SatVisibleCount => Answer::line("+9"),
            CommandId::TimeValid | CommandId::LedGpslock => Answer::line("1"),
            CommandId::LedHoldover => Answer::line(u8::from(self.held()).to_string()),
            // Lit when the alarm condition and the alarm enable
            // register overlap.  097-59551-02 figure 5-2.
            CommandId::LedAlarm => Answer::line(
                u8::from(self.alarm_bits() & self.settings.alarm_enable != 0).to_string(),
            ),
            CommandId::LifetimeCount => Answer::line("+36302"),
            CommandId::ReferenceStatus => match self.reference.clone() {
                Some(status) => Answer::line(status),
                None => self.reject(UNDEFINED_HEADER_CODE, UNDEFINED_HEADER),
            },

            // Control commands are accepted and change what they say
            // they change, so a test can see the effect.
            CommandId::HoldoverInitiate => {
                self.mode = SmartClockMode::Holdover;
                self.waiting = HoldoverWaitReason::Gps;
                Answer::silent()
            }
            CommandId::HoldoverRecover => {
                self.mode = SmartClockMode::Locked;
                self.waiting = HoldoverWaitReason::None;
                Answer::silent()
            }
            CommandId::SyncImmediate => Answer::silent(),
            _ => self.setting(id, argument),
        }
    }

    /// Answer or carry out a command on [`Receiver::settings`].  A set
    /// out of range is refused with -222, leaving the settings as they
    /// were.  Anything else parses but has no answer here: -221 is
    /// what the real receiver gives for a value that does not exist in
    /// its current state, which callers already treat as "absent"
    /// rather than as a failure.
    fn setting(&mut self, id: CommandId, argument: &str) -> Answer {
        if let Some(line) = self.settings.answer(id) {
            return Answer::line(line);
        }
        match self.settings.set(id, argument) {
            Some(true) => Answer::silent(),
            Some(false) => self.reject(-222, "Data out of range"),
            None => self.reject(-221, "Settings conflict"),
        }
    }
}

/// Entry `entry` of a log as `:DIAGnostic:LOG:READ?` and
/// `:DIAGnostic:SLOG:READ?` give it: the heading, `Log NNN:` and the
/// stamp, then a colon, one space and the text, quoted
/// (`third_party/firmware/rewritten/common/scpi_diagnostic.c` 227-229;
/// 097-59551-02 5-34).  Zero padded to three, as the instrument writes
/// it.
fn entry_line(log: &[LogEntry], entry: i64) -> Option<String> {
    let found = log.get(usize::try_from(entry - 1).ok()?)?;
    Some(format!(
        "\"Log {entry:03}:{}: {}\"",
        found.stamp, found.message
    ))
}

/// Format as the receiver does: signed scientific notation.
pub(crate) fn real(value: f64) -> String {
    let text = format!("{value:+.5E}");
    // The receiver writes a three-digit exponent with a sign.
    match text.split_once('E') {
        Some((mantissa, exponent)) => {
            let sign = if exponent.starts_with('-') { '-' } else { '+' };
            let digits: String = exponent.chars().filter(char::is_ascii_digit).collect();
            format!("{mantissa}E{sign}{:0>3}", digits)
        }
        None => text,
    }
}

pub(crate) fn split(command: &str) -> (&str, &str) {
    command
        .split_once(char::is_whitespace)
        .map_or((command, ""), |(h, a)| (h, a.trim()))
}

#[cfg(test)]
mod tests {
    use super::Receiver;
    use smartclock::device::RESET_LOG_CAPACITY;

    /// The code of the error a refused command queued.
    fn refusal(receiver: &mut Receiver) -> String {
        receiver
            .respond(":SYSTem:ERRor?")
            .lines
            .concat()
            .split(',')
            .next()
            .unwrap_or_default()
            .to_owned()
    }

    #[test]
    fn the_reset_cause_log_reads_by_number_and_its_bare_node_reads_the_newest() {
        let mut receiver = Receiver::default();
        receiver.warm_restart(&["Exception: p4th, vector 2030", "Force crash"]);
        assert_eq!(
            receiver.respond(":DIAGnostic:SLOG:COUNt?").lines,
            vec!["+3".to_owned()]
        );
        let first = receiver.respond(":DIAGnostic:SLOG:READ? 1").lines.concat();
        assert!(first.starts_with("\"Log 001:") && first.ends_with(": Log cleared\""));
        let newest = receiver.respond(":DIAGnostic:SLOG?").lines.concat();
        assert!(newest.starts_with("\"Log 003:"), "{newest}");
        assert!(newest.ends_with(": Force crash\""), "{newest}");
        assert_eq!(
            receiver.respond(":DIAGnostic:SLOG:READ?").lines.concat(),
            newest
        );
        for outside in ["0", "4"] {
            let read = receiver.respond(&format!(":DIAGnostic:SLOG:READ? {outside}"));
            assert!(!read.accepted);
            assert_eq!(refusal(&mut receiver), "-222");
        }
    }

    #[test]
    fn a_full_reset_cause_log_records_nothing_more() {
        let mut receiver = Receiver::default();
        for n in 0..RESET_LOG_CAPACITY {
            receiver.warm_restart(&[&format!("Watchdog timeout {n}")]);
        }
        assert_eq!(receiver.reset_log_entries(), RESET_LOG_CAPACITY);
        let last = receiver.reset_log_messages();
        receiver.warm_restart(&["Exception: too late"]);
        assert_eq!(receiver.reset_log_messages(), last);
    }

    #[test]
    fn a_reset_cause_log_clear_takes_no_argument_and_leaves_its_marker() {
        let mut receiver = Receiver::default();
        receiver.warm_restart(&["Force crash"]);
        assert!(!receiver.respond(":DIAGnostic:SLOG:CLEar 2").accepted);
        assert_eq!(refusal(&mut receiver), "-108");
        assert_eq!(receiver.reset_log_entries(), 2);
        assert!(receiver.respond(":DIAGnostic:SLOG:CLEar").accepted);
        assert_eq!(
            receiver.reset_log_messages(),
            vec!["Log cleared".to_owned()]
        );
    }

    #[test]
    fn an_empty_reset_cause_log_has_no_newest() {
        let mut receiver = Receiver::default();
        receiver.reset_log.clear();
        assert!(!receiver.respond(":DIAGnostic:SLOG?").accepted);
        assert_eq!(refusal(&mut receiver), "-300");
    }

    /// Reading an event register is what clears it.
    ///
    /// The distinguishing property of an event register, and the one a
    /// simulator answering from the current condition would hide: the
    /// daemon would look correct while re-recording the same transition
    /// on every pass forever.
    #[test]
    fn a_keyword_is_taken_short_long_or_between_as_the_receiver_takes_it() {
        let mut z3801 = Receiver::z3801a();
        let long = z3801.respond(":PTIMe:TINTerval?");
        let short = z3801.respond(":PTIME:TINT?");
        assert!(long.accepted && short.accepted, "{short:?}");
        assert_eq!(short.lines.len(), 1);
        let mut hp = Receiver::default();
        assert!(hp.respond(":sync:tint?").accepted);
        assert_eq!(
            hp.respond(":SYST:ERR?").lines,
            vec!["+0,\"No error\"".to_owned()]
        );
        assert!(!hp.respond(":SYNC:TIN?").accepted);
    }

    #[test]
    fn an_event_is_returned_once_and_then_gone() {
        let mut receiver = Receiver::default();
        // Bit 0 of the questionable register: the receiver stepped its
        // own clock to match the satellites.
        receiver.raise_event("questionable", 1);

        let first = receiver.respond(":STATus:QUEStionable:EVENt?");
        assert_eq!(first.lines, vec!["+1".to_owned()]);

        let second = receiver.respond(":STATus:QUEStionable:EVENt?");
        assert_eq!(
            second.lines,
            vec!["+0".to_owned()],
            "the read should have cleared it"
        );
    }

    /// Events latch, so two transitions before a read arrive together.
    #[test]
    fn events_accumulate_until_they_are_read() {
        let mut receiver = Receiver::default();
        receiver.raise_event("hardware", 1 << 6);
        receiver.raise_event("hardware", 1 << 7);
        let reply = receiver.respond(":STATus:OPERation:HARDware:EVENt?");
        assert_eq!(reply.lines, vec![format!("+{}", (1 << 6) | (1 << 7))]);
    }

    /// Reading the alarm condition does not clear it, and reading the
    /// events does.
    ///
    /// The distinction the whole design turns on: `*STB?` is how the
    /// daemon watches the alarm without taking it, and an event read is
    /// what would take it.
    #[test]
    fn the_alarm_survives_being_read_and_dies_when_the_events_are_taken() {
        let mut receiver = Receiver::default();
        receiver.raise_event("questionable", 1);

        let alarm = || "+72".to_owned(); // questionable summary + master
        assert_eq!(receiver.respond("*STB?").lines, vec![alarm()]);
        assert_eq!(
            receiver.respond("*STB?").lines,
            vec![alarm()],
            "reading the alarm condition must not clear it"
        );
        assert_eq!(receiver.respond(":LED:ALARm?").lines, vec!["1".to_owned()]);

        // Now take the event, which is what the daemon deliberately
        // does not do.
        receiver.respond(":STATus:QUEStionable:EVENt?");
        assert_eq!(
            receiver.respond("*STB?").lines,
            vec!["+0".to_owned()],
            "clearing the events clears the alarm"
        );
        assert_eq!(receiver.respond(":LED:ALARm?").lines, vec!["0".to_owned()]);
    }

    /// `*CLS` clears the event registers, and the alarm with them
    /// (097-59551-02, 5-41).
    #[test]
    fn cls_clears_every_event_and_the_alarm() {
        let mut receiver = Receiver::default();
        receiver.raise_event("hardware", 1 << 7);
        receiver.raise_event("standard", 1 << 7);
        receiver.respond("*CLS");
        for query in [":STATus:OPERation:HARDware:EVENt?", "*ESR?", "*STB?"] {
            assert_eq!(receiver.respond(query).lines, ["+0"], "{query}");
        }
    }

    /// The condition register is not cleared by reading it.
    #[test]
    fn a_condition_survives_being_read() {
        let mut receiver = Receiver::default();
        let first = receiver.respond(":STATus:OPERation:CONDition?");
        let second = receiver.respond(":STATus:OPERation:CONDition?");
        assert_eq!(first.lines, second.lines);
        assert_ne!(first.lines, vec!["+0".to_owned()]);
    }
}
