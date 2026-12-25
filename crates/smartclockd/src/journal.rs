//! Copying the receiver's own record-keeping into the log.
//!
//! Two things the receiver writes down for itself: a queue of errors it
//! has raised, and a diagnostic log of events it thought worth keeping.
//! Both were previously left where they were, which for the error queue
//! meant nothing ever read an error the receiver raised unprompted, and
//! for the diagnostic log meant the daemon recorded how many entries
//! there were and not what any of them said.
//!
//! Neither survives being left alone.  The error queue is finite and
//! discards what it cannot hold; the diagnostic log holds 222 entries
//! and then stops recording -- the development unit's has been full,
//! and silently recording nothing, since March 2025.  Copying them out
//! is the only way the receiver's own account of its faults outlives
//! the receiver.
//!
//! The reset-cause log, `:DIAGnostic:SLOG`, is a third: 32 entries,
//! written only when the receiver restarts warm, saying why, and then it
//! stops recording.  It is copied as the diagnostic log is, looked at
//! once a minute rather than every pass.
//!
//! The event registers are deliberately not among them.  Reading one
//! clears it, which clears the alarm condition register, which puts the
//! front-panel lamp out -- and the lamp is the operator's, to be
//! cleared by them and not by a logger taking a copy behind their back.
//! What the daemon watches instead is `*STB?`, which reads the same
//! latched state in real time and changes nothing; it is polled with
//! the other condition registers rather than here.  The cost is that it
//! names the group and not the bit, which for the questionable group is
//! no cost at all: it holds Time Reset and the user-reported bit, and
//! nothing here sets the latter.  The one time they are read is when a
//! client asks for the alarm to be cleared ([`Journal::clear_alarm`]).
//!
//! This runs on the thread that owns the database rather than in the
//! poll schedule, so the write follows the read with nothing between
//! them: reading an error queue entry is what removes it, and a channel
//! between the read and the write is a gap a shutdown can lose it in.
//! That is not the same as a guarantee.  A reply that times out after
//! the command reached the wire takes an entry nobody receives, and
//! `Session::query` reads one entry of its own after any error prompt
//! to explain it -- including prompts caused by the queries here.  What
//! can be promised is narrower: an entry this module reads is written
//! down before it asks for another, and one it cannot parse is written
//! down raw rather than dropped.

use anyhow::Result;
use smartclock::alarm;
use smartclock::alarm::AlarmLink;
use smartclock::command::Class;
use smartclock::command::CommandId;
use smartclock::command::Dialect;
use smartclock::command::Spec;
use smartclock::device::DIAGNOSTIC_LOG_LIMITS;
use smartclock::device::LogFullness;
use smartclock::device::LogLimits;
use smartclock::device::RESET_LOG_CAPACITY;
use smartclock::device::spec_for;
use smartclock::parse;
use smartclock::protocol::AlarmEnd;
use smartclock::protocol::Drain;
use smartclock::protocol::EventOutcome;
use smartclock::protocol::EventRead;
use smartclock::protocol::QueueEntry;
use smartclock::session::Reply;
use smartclock::task::AttachmentId;
use smartclock::task::Handle;
use std::collections::BTreeSet;
use std::time::Duration;
use std::time::Instant;

use crate::db::Log;
use crate::db::LogMarker;
use crate::db::LogTable;
use crate::inbox;

/// The transition filters, read once per connection so the events
/// captured beside them can be read back.
const FILTER_REGISTERS: [(CommandId, CommandId, &str); 5] = [
    (
        CommandId::OperPositiveTransition,
        CommandId::OperNegativeTransition,
        "operation",
    ),
    (
        CommandId::QuestPositiveTransition,
        CommandId::QuestNegativeTransition,
        "questionable",
    ),
    (
        CommandId::HardwarePositiveTransition,
        CommandId::HardwareNegativeTransition,
        "hardware",
    ),
    (
        CommandId::HoldoverPositiveTransition,
        CommandId::HoldoverNegativeTransition,
        "holdover",
    ),
    (
        CommandId::PowerupPositiveTransition,
        CommandId::PowerupNegativeTransition,
        "powerup",
    ),
];

/// How long a journal query waits before being given up on.
///
/// Short next to the client timeout: nothing is waiting on these, and a
/// journal pass that blocks holds up the writing of snapshots behind
/// it.
const TIMEOUT: Duration = Duration::from_secs(5);

/// How long a whole pass may take.
///
/// The per-query timeout is not enough on its own.  A receiver refusing
/// everything answers slowly and refills its error queue as fast as it
/// is drained, so the caps below could between them spend eighty-one
/// timeouts -- nearly seven minutes -- in one pass, during which this
/// thread writes no snapshots and no audit rows, and every row behind
/// it is stamped with the time it was finally written rather than the
/// time it happened.  Nothing here is worth that.  Every step checks it
/// before each request, so a pass overruns it by one [`TIMEOUT`] at
/// most.  The engine's identity, one request, is asked first, while the
/// budget is whole.
const PASS_BUDGET: Duration = Duration::from_secs(20);

/// How many error queue entries one pass will take.
const ERRORS_PER_PASS: usize = 64;

/// Said when the receiver's queue reports that it overflowed.
///
/// The -350 entry is recorded as the receiver gave it; this says what
/// it means, since the receiver does not count what it threw away.
pub(crate) const LOST_TO_OVERFLOW: &str = "smartclockd: the receiver's error queue overflowed and \
     discarded its most recent errors; how many is not known";

/// How many diagnostic log entries one pass will read.
///
/// Each is a separate query, and a full log is up to 222 of them -- 12151
/// bytes and about 7 s of wire time as recorded from a 58503A, which is
/// not something to do between two snapshots.  Spread over passes a
/// full log is copied in a few minutes and nothing else notices.
const ENTRIES_PER_PASS: usize = 16;

/// How many times one entry may fail before it is stepped over.
///
/// Abandoning the pass on any failure meant a single entry the receiver
/// would not give up stopped the copy for good: every pass retried it,
/// failed, and never reached the entries past it.  Retrying a few
/// times covers a link that blipped; past that the entry is the
/// problem, and the rest of the log is worth more than it is.
const ATTEMPTS_PER_ENTRY: u32 = 3;

/// The receiver's refusal of a guarded clear, -222 "Data out of range":
/// the count sent with it was not the log's, so an entry arrived after
/// the count was read, and nothing was cleared (097-59551-02 5-33;
/// `third_party/firmware/rewritten/common/scpi_diagnostic.c` 172-191).
const GUARD_REFUSED: i32 = -222;

/// One of the receiver's own logs, and how the journal reaches it.
#[derive(Debug, Clone, Copy)]
struct LogSource {
    /// What the daemon's messages call it.
    name: &'static str,
    /// Asks how many entries it holds.
    count: CommandId,
    /// Reads one entry, by number.
    read: CommandId,
    /// Erases it.
    clear: CommandId,
    /// What stops its clear erasing an entry nobody copied.
    clear_guard: ClearGuard,
    /// Where its entries are kept.
    table: LogTable,
    /// The message of the entry the receiver writes as entry 1 when the
    /// log is cleared.
    marker: &'static str,
    /// When it is full, and how to tell whether it then overwrites its
    /// oldest entry: a full log that records nothing more and is not
    /// adopted is said once per attachment.
    limits: LogLimits,
    /// How long after one look at it the next is due; `None` for every
    /// pass.
    every: Option<Duration>,
    /// Whether entry 1 and the newest entry held are compared with the
    /// receiver's at every look, or only when the count differs from
    /// the last look's: for a log whose count only grows between clears
    /// and boots, so a clear goes unseen only if as many warm restarts
    /// refill it to the same count between two looks.
    compared_every_look: bool,
}

/// What stops a clear erasing an entry that arrived since the log was
/// copied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClearGuard {
    /// The entry count, sent with the clear: the receiver refuses if
    /// it is not the log's.
    Argument,
    /// Nothing the receiver checks, since the clear takes no argument:
    /// the count is asked again just before the clear instead.
    Recount,
}

/// What guards a clear against erasing an entry nobody copied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Guard {
    /// The entry count, sent with the clear: the receiver refuses if it
    /// is not the log's.
    Count,
    /// Nothing the receiver checks: the log is full and overwriting, so
    /// its count no longer moves, and its newest entry read just now as
    /// it was copied.
    Unguarded,
    /// The log is full and overwriting, and its newest entry has
    /// changed since it was copied: not cleared.
    Moved,
    /// Nothing the receiver checks, and the count asked again just
    /// before the clear is the one copied.
    Recounted,
    /// The count asked again just before the clear has moved since
    /// the copy: not cleared.
    Grown,
}

/// The diagnostic log: the receiver's account of events it thought
/// worth keeping.
const DIAGNOSTIC_LOG: LogSource = LogSource {
    name: "diagnostic log",
    count: CommandId::LogCount,
    read: CommandId::LogRead,
    clear: CommandId::LogClear,
    clear_guard: ClearGuard::Argument,
    table: LogTable::Diagnostic,
    // `log_erase` (`third_party/firmware/rewritten/58503a-3704/log.c`
    // 111-113), every image alike.
    marker: "Log cleared",
    limits: DIAGNOSTIC_LOG_LIMITS,
    every: None,
    compared_every_look: true,
};

/// The reset-cause log: why the receiver last restarted warm, as an
/// exception, a crash message or the watchdog's counts.  A cold start
/// writes nothing.  Only a warm start and a clear write it, so its count
/// moves only at a boot or a clear
/// (`third_party/firmware/rewritten/58503a-3704/log.c` 348-470).
const RESET_LOG: LogSource = LogSource {
    name: "reset-cause log",
    count: CommandId::ResetLogCount,
    read: CommandId::ResetLogRead,
    clear: CommandId::ResetLogClear,
    clear_guard: ClearGuard::Recount,
    table: LogTable::Reset,
    // `log_clear` (`third_party/firmware/rewritten/58503a-3704/log.c`
    // 366), every image alike.
    marker: "Log cleared",
    limits: LogLimits {
        capacity: Some(RESET_LOG_CAPACITY),
        wrap: None,
    },
    every: Some(RESET_LOG_EVERY),
    compared_every_look: false,
};

/// How often the reset-cause log is looked at.
///
/// Slower than the pass: it changes only when the receiver restarts
/// warm, and holds what it records until cleared, so a minute's delay
/// loses nothing, and five passes in six spend no query on it.
const RESET_LOG_EVERY: Duration = Duration::from_secs(60);

/// The code recorded for an error queue entry that would not parse.
///
/// Zero means "no error" and every real code fits a documented range,
/// so this cannot be mistaken for one the receiver gave.
const UNPARSED: i32 = i32::MIN;

/// Who asked for the error queue to be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reader {
    /// A journal pass, on its schedule.
    Pass,
    /// A client, through [`Journal::clear_errors`] or
    /// [`Journal::clear_alarm`]: its reads are audited, as every command
    /// that is not a scheduled poll is.
    Client,
}

/// Copies the error queue, the diagnostic log and the reset-cause log
/// into the database.
#[derive(Debug)]
pub(crate) struct Journal {
    /// Which connection this state describes.
    ///
    /// Reset per connection, not per receiver.  A connection is the
    /// boundary across which nothing is known: the unit may have been
    /// power cycled, swapped, or reconfigured by somebody else while
    /// the link was down, and carrying state over it is assuming
    /// continuity across a gap nobody observed.  That assumption is
    /// exactly what let a copied-log span survive a receiver swap, so
    /// a unit exchanged for one with a longer log had its first two
    /// hundred entries judged copied on the previous unit's progress.
    ///
    /// Re-deriving costs one query against the database and one read
    /// of five filter registers, which a reconnect can afford.
    connection: Option<AttachmentId>,
    /// The copy of the diagnostic log.
    diagnostic: LogCopy,
    /// The copy of the reset-cause log.
    reset: LogCopy,
    /// Whether this receiver's transition filters have been recorded.
    ///
    /// Once per connection rather than once per pass: they are
    /// configuration, they are non-volatile, and reading them every ten
    /// seconds would spend ten queries saying nothing changed.  Once
    /// per connection still catches someone else having changed them
    /// while the daemon was away, which is the only way they move.
    filters_read: bool,
    /// Whether the GPS engine's identity has been read on this
    /// connection.  Once per connection, for the same reason as the
    /// filters, and because an engine can be replaced while the link is
    /// down.
    engine_read: bool,
    /// The `*IDN?` of the receiver this pass is for, as the daemon had
    /// it when the pass began.
    attached: String,
}

impl Default for Journal {
    fn default() -> Self {
        Self {
            connection: None,
            diagnostic: LogCopy::new(DIAGNOSTIC_LOG),
            reset: LogCopy::new(RESET_LOG),
            filters_read: false,
            engine_read: false,
            attached: String::new(),
        }
    }
}

/// How far the copy of one of the receiver's logs has got on this
/// connection.
#[derive(Debug)]
struct LogCopy {
    /// Which log this is.
    source: LogSource,
    /// Which run of the log's numbering is being copied.
    ///
    /// Clearing the log restarts the entry numbers at one, so an entry
    /// number is only meaningful alongside the generation it was read
    /// in.  One per clear, whoever made it, and one each time a full
    /// overwriting log moved under the copy.
    generation: i64,
    /// The marker the daemon's own clear left as this generation's
    /// entry 1, which stands in for that entry; `None` when the
    /// generation began some other way.
    marker: Option<LogMarker>,
    /// An entry that will not come, and how many times it has not.
    stuck: Option<(i64, u32)>,
    /// Entries given up on in this generation on this connection.  Left
    /// as gaps, which keep the log from being cleared, and asked for
    /// again after a reconnect.
    given_up: BTreeSet<i64>,
    /// Whether the receiver's own log is cleared once what it holds is
    /// copied out.
    ///
    /// Off unless asked for.  Erasing is irreversible and non-volatile,
    /// and a log is evidence on a unit somebody is investigating; a
    /// daemon that wipes it as a side effect of starting would be a
    /// nasty surprise.
    adopt: bool,
    /// Whether the receiver refused the wrap query on this connection:
    /// a model without the setting never wraps, and is not asked again.
    no_wrap: bool,
    /// Whether "full and overwriting, not copied" has been said on this
    /// connection.
    wrap_reported: bool,
    /// Whether "full and no longer recording" has been said on this
    /// connection.
    full_reported: bool,
    /// When the next look is due; `None` for the next pass.
    due: Option<Instant>,
    /// The count the last look on this connection read.
    seen: Option<i64>,
}

impl Journal {
    /// Clear the receiver's log each time what it holds is copied.
    pub(crate) fn adopting(mut self) -> Self {
        self.diagnostic.adopt = true;
        self.reset.adopt = true;
        self
    }

    /// Take whatever the receiver has been keeping to itself.
    ///
    /// Errors are reported rather than propagated: the journal is a
    /// side errand of the thread that writes snapshots, and a receiver
    /// that will not answer these must not stop that thread.
    pub(crate) fn pass(
        &mut self,
        handle: &Handle,
        dialect: Dialect,
        receiver: i64,
        connection: AttachmentId,
        identity: &str,
        log: &mut Log,
    ) {
        identity.clone_into(&mut self.attached);
        match still_attached(handle, dialect, identity) {
            Ok(true) => {}
            Ok(false) => {
                eprintln!(
                    "smartclockd: another receiver answers than {identity}; \
                     skipping the journal until it is reattached"
                );
                return;
            }
            Err(e) => {
                eprintln!("smartclockd: could not confirm the receiver before the journal: {e:#}");
                return;
            }
        }
        if self.connection != Some(connection) {
            self.diagnostic.resume(log, receiver);
            self.reset.resume(log, receiver);
            self.connection = Some(connection);
            self.filters_read = false;
            self.engine_read = false;
        }
        let deadline = Instant::now() + PASS_BUDGET;
        if !self.engine_read {
            // Asked again on the next pass only while the receiver says
            // the answer does not exist yet: a Z3805A just after power-up
            // answers -230 until its engine has reported.  Anything else
            // ends the attempt for this connection, so a receiver that
            // cannot answer is not asked every ten seconds.
            match read_engine(handle, dialect, log, &self.attached) {
                Ok(()) => self.engine_read = true,
                Err(e) if not_yet(&e) => {}
                Err(e) => {
                    self.engine_read = true;
                    eprintln!("smartclockd: could not read the GPS engine's identity: {e:#}");
                }
            }
        }
        // Not on the z3801 tree, whose filters the table has for
        // save-settings alone.
        if !self.filters_read && dialect == Dialect::Hp58503 {
            match self.read_filters(handle, dialect, log, deadline) {
                Ok(complete) => self.filters_read = complete,
                Err(e) => eprintln!("smartclockd: could not read the transition filters: {e:#}"),
            }
        }
        if let (_, Drain::Failed(why)) = drain_errors(handle, dialect, log, deadline, Reader::Pass)
        {
            eprintln!("smartclockd: could not read the error queue: {why}");
        }
        for copy in [&mut self.diagnostic, &mut self.reset] {
            let now = Instant::now();
            if copy.due.is_some_and(|due| now < due) {
                continue;
            }
            copy.due = copy.source.every.map(|every| now + every);
            let name = copy.source.name;
            if let Err(e) = copy.copy(handle, dialect, log, receiver, deadline, &self.attached) {
                eprintln!("smartclockd: could not read the {name}: {e:#}");
            }
        }
    }

    /// Read and record which transitions latch an event.
    ///
    /// Without these the events are unreadable: a filter says whether a
    /// fault clearing was ever eligible to be recorded, and this
    /// receiver ships with every negative filter at zero.
    /// Returns whether every filter was read, so a receiver that
    /// refused them is asked again on the next pass rather than being
    /// recorded as having none.  A NULL here would read as "looked and
    /// found nothing", which is a different and wronger claim.
    fn read_filters(
        &mut self,
        handle: &Handle,
        dialect: Dialect,
        log: &mut Log,
        deadline: Instant,
    ) -> Result<bool> {
        let mut complete = true;
        for (positive, negative, register) in FILTER_REGISTERS {
            // Out of time: the rest are read on a later pass.
            if Instant::now() >= deadline {
                return Ok(false);
            }
            let read = |id| -> Option<i64> {
                ask(handle, dialect, id, None)
                    .ok()
                    .and_then(|line| parse::int(&line).ok())
            };
            let (positive, negative) = (read(positive), read(negative));
            if positive.is_none() || negative.is_none() {
                complete = false;
                continue;
            }
            log.record_filter(register, positive, negative)?;
            if negative == Some(0) {
                eprintln!(
                    "smartclockd: {register} events latch on assertion only \
                     (positive {}, negative 0), so a fault clearing is not recorded",
                    positive.unwrap_or_default()
                );
            }
        }
        Ok(complete)
    }

    /// Read the error queue empty now, for a client, as a pass does:
    /// each entry recorded before the next is read, within one pass's
    /// limits.  Returns what was read, oldest first, and how it ended.
    pub(crate) fn clear_errors(
        &self,
        handle: &Handle,
        dialect: Dialect,
        log: &mut Log,
    ) -> (Vec<QueueEntry>, Drain) {
        drain_errors(
            handle,
            dialect,
            log,
            Instant::now() + PASS_BUDGET,
            Reader::Client,
        )
    }

    /// Clear the alarm now, for a client ([`alarm::clear`]): each entry
    /// of the error queue and each event register that had latched
    /// something is recorded before the next is read, and every command
    /// audited.  Returns what was read, and how it ended.
    pub(crate) fn clear_alarm(
        &self,
        handle: &Handle,
        dialect: Dialect,
        identity: &str,
        log: &mut Log,
    ) -> Result<(Vec<QueueEntry>, Vec<EventRead>, AlarmEnd)> {
        let model = parse::identity(identity)?.model;
        let mut link = ClientLink {
            handle,
            dialect,
            identity,
            log,
        };
        Ok(alarm::clear(&mut link, dialect, &model))
    }
}

/// The receiver as [`alarm::clear`] reaches it for a client.
struct ClientLink<'a> {
    handle: &'a Handle,
    dialect: Dialect,
    /// The `*IDN?` of the receiver whose alarm it is.
    identity: &'a str,
    /// Where what is read is recorded, and each command audited.
    log: &'a mut Log,
}

impl AlarmLink for ClientLink<'_> {
    /// Then asks the receiver who it is, as before clearing its log, so
    /// the events of a unit swapped in are neither cleared nor filed
    /// under the old one.  Not before: the session empties the queue
    /// itself ahead of any other command.
    fn empty_queue(&mut self) -> (Vec<QueueEntry>, Drain) {
        let (removed, end) = drain_errors(
            self.handle,
            self.dialect,
            self.log,
            Instant::now() + PASS_BUDGET,
            Reader::Client,
        );
        if end != Drain::Empty {
            return (removed, end);
        }
        let end = match still_attached(self.handle, self.dialect, self.identity) {
            Ok(true) => Drain::Empty,
            Ok(false) => Drain::Failed(format!("another receiver answers than {}", self.identity)),
            Err(e) => Drain::Failed(format!("the receiver could not be confirmed: {e:#}")),
        };
        (removed, end)
    }

    fn ask(&mut self, spec: &Spec) -> smartclock::error::Result<Reply> {
        let reply = self.handle.request_within(spec.scpi, TIMEOUT);
        audit(self.log, spec.scpi, Some(spec.class), &reply);
        reply
    }

    fn record(&mut self, read: &EventRead) -> std::result::Result<(), String> {
        let EventOutcome::Read { bits, names } = &read.outcome else {
            return Ok(());
        };
        if !read.latched() {
            return Ok(());
        }
        let (register, decoded) = (read.register.name(), names.join(", "));
        eprintln!("smartclockd: the receiver had latched {register}: {decoded}");
        self.log
            .record_event(register, *bits, &decoded)
            .map_err(|e| format!("{e:#}"))
    }
}

impl LogCopy {
    fn new(source: LogSource) -> Self {
        Self {
            source,
            generation: 0,
            marker: None,
            stuck: None,
            given_up: BTreeSet::new(),
            adopt: false,
            no_wrap: false,
            wrap_reported: false,
            full_reported: false,
            due: None,
            seen: None,
        }
    }

    /// Resume where the database says this receiver got to, rather
    /// than from nothing, so a restarted daemon does not copy again what
    /// it holds.  A generation the daemon's own clear began may hold
    /// nothing yet but its marker.
    fn resume(&mut self, log: &Log, receiver: i64) {
        let table = self.source.table;
        let stored = log.log_generation(table, receiver).unwrap_or_else(|e| {
            eprintln!("smartclockd: could not read the log generation: {e:#}");
            0
        });
        let marker = log.log_marker(table, receiver).unwrap_or_else(|e| {
            eprintln!("smartclockd: could not read the log's last marker: {e:#}");
            None
        });
        let generation = marker
            .as_ref()
            .map_or(stored, |marker| stored.max(marker.generation));
        // A generation the daemon's own clear began never stores an
        // entry 1, so one that does was written by a daemon that did not
        // know the marker, and the marker is stale.
        let first_stored = log
            .log_entry(table, receiver, generation, 1)
            .map_or(true, |first| first.is_some());
        self.begin(
            generation,
            marker.filter(|marker| marker.generation == generation && !first_stored),
        );
        self.no_wrap = false;
        self.wrap_reported = false;
        self.full_reported = false;
        self.due = None;
        self.seen = None;
    }

    /// Start copying `generation`, which begins with `marker` when the
    /// daemon's own clear began it.
    fn begin(&mut self, generation: i64, marker: Option<LogMarker>) {
        self.generation = generation;
        self.marker = marker;
        self.stuck = None;
        self.given_up.clear();
    }

    /// Copy any entries not already held, and clear the log once all
    /// it holds is copied, if adopting it.
    ///
    /// Before copying, entry 1 and the newest entry held are compared
    /// with the receiver's.  A clear restarts the log at a new entry 1,
    /// so a difference is a clear this daemon did not make -- by hand,
    /// or the firmware's own when its settings fall back to defaults --
    /// and what follows is a new generation.  So is a count below the
    /// highest entry held.  Entry 1 alone is not enough: stamps have a
    /// one-second resolution and a clock not yet set counts from a stale
    /// date, so two clears can leave identical markers.
    ///
    /// Not adopting, a full log that overwrites its oldest entries is
    /// not copied at all: every new entry renumbers the rest, so the
    /// numbers say nothing.  What is held stays.
    fn copy(
        &mut self,
        handle: &Handle,
        dialect: Dialect,
        log: &mut Log,
        receiver: i64,
        deadline: Instant,
        attached: &str,
    ) -> Result<()> {
        let name = self.source.name;
        let model = parse::identity(attached)?.model;
        if spec_for(dialect, &model, self.source.count).is_none() {
            return Ok(());
        }
        if let Some(next) = log.log_clear_pending(self.source.table, receiver)? {
            self.settle(handle, dialect, log, receiver, next)?;
        }
        let count = self.count(handle, dialect)?;
        let changed = self.seen != Some(count);
        self.seen = Some(count);
        if !self.adopt {
            match self.fullness(handle, dialect, count, attached)? {
                LogFullness::Open => {}
                LogFullness::Stopped => {
                    if !self.full_reported {
                        self.full_reported = true;
                        eprintln!(
                            "smartclockd: the receiver's {name} is full ({count} entries) and \
                             records nothing more until it is cleared, by hand or with \
                             SMARTCLOCKD_ADOPT_LOG"
                        );
                    }
                }
                LogFullness::Overwriting => {
                    if !self.wrap_reported {
                        self.wrap_reported = true;
                        eprintln!(
                            "smartclockd: the receiver's {name} is full and overwriting its \
                             oldest entries, so its entry numbers cannot be trusted; not \
                             copying it until it is cleared, wrapping is turned off \
                             (:DIAGnostic:LOG:WRAP 0), or SMARTCLOCKD_ADOPT_LOG is set"
                        );
                    }
                    return Ok(());
                }
            }
        }
        if (self.source.compared_every_look || changed)
            && self.still_held(handle, dialect, log, receiver, count)? == Some(false)
        {
            self.begin(self.generation + 1, None);
            eprintln!(
                "smartclockd: the {name} no longer reads as copied: cleared other than by \
                 this daemon, or overwritten while full; recording what follows as \
                 generation {}",
                self.generation
            );
        }
        let held = self.held(log, receiver)?;
        let mut fresh = 0usize;
        for entry in missing(count, &held, &self.given_up, ENTRIES_PER_PASS) {
            if Instant::now() >= deadline {
                break;
            }
            match self.copy_entry(handle, dialect, log, entry) {
                Ok(new) => {
                    self.stuck = None;
                    fresh += usize::from(new);
                }
                Err(e) => {
                    let attempts = match self.stuck {
                        Some((at, attempts)) if at == entry => attempts + 1,
                        _ => 1,
                    };
                    eprintln!(
                        "smartclockd: {name} entry {entry} would not read \
                         (attempt {attempts} of {ATTEMPTS_PER_ENTRY}): {e:#}"
                    );
                    if attempts < ATTEMPTS_PER_ENTRY {
                        // The next pass asks for the same entry again.
                        self.stuck = Some((entry, attempts));
                        break;
                    }
                    eprintln!("smartclockd: giving up on {name} entry {entry}");
                    self.stuck = None;
                    self.given_up.insert(entry);
                }
            }
        }
        if fresh > 0 {
            eprintln!(
                "smartclockd: copied {fresh} {name} entries; {} of {count} now held",
                held.len() + fresh
            );
        }
        if self.adopt {
            self.clear(handle, dialect, log, receiver, count, attached);
        }
        Ok(())
    }

    /// Whether the receiver's log still reads as this generation holds
    /// it: its count reaches the highest entry held, and entry 1 and
    /// that entry read as held.  `None` with nothing held to compare.
    fn still_held(
        &self,
        handle: &Handle,
        dialect: Dialect,
        log: &Log,
        receiver: i64,
        count: i64,
    ) -> Result<Option<bool>> {
        let Some(&highest) = self.held(log, receiver)?.last() else {
            return Ok(None);
        };
        if count < highest {
            return Ok(Some(false));
        }
        let compared = BTreeSet::from([1, highest]);
        for entry in compared {
            // An earlier version's copy, stopped partway, may not hold
            // entry 1; there is nothing there to contradict.
            let Some(held) = self.held_entry(log, receiver, entry)? else {
                continue;
            };
            if self.read_entry(handle, dialect, entry)? != held {
                return Ok(Some(false));
            }
        }
        Ok(Some(true))
    }

    /// Clear the receiver's log, once all it holds is copied.
    ///
    /// Nothing is cleared while an entry is missing here, nor when the
    /// log holds only a "Log cleared" marker: clearing that writes a new
    /// one, and so would clear again on every pass, an EEPROM write each
    /// time.  The entry count goes with the command, and the receiver
    /// refuses (-222) if it is no longer the log's, which stops an entry
    /// that arrived since the count was read from being erased unread;
    /// that entry is copied on the next pass and the clear tried again.
    /// A full log that overwrites is the exception; see [`Self::guard`].
    ///
    /// That the clear is being sent is recorded first, durably, so a
    /// daemon or host that stops before seeing its outcome can tell on
    /// restart whether the marker it then finds is its own.
    fn clear(
        &mut self,
        handle: &Handle,
        dialect: Dialect,
        log: &mut Log,
        receiver: i64,
        count: i64,
        attached: &str,
    ) {
        let name = self.source.name;
        // Nothing here propagates.  Erasing the receiver's log is a
        // side errand of copying it, and a failure to decide whether to
        // erase must not be reported as a failure to copy.
        let held = match self.held(log, receiver) {
            Ok(held) => held,
            Err(e) => {
                eprintln!("smartclockd: could not check the copied {name}: {e:#}");
                return;
            }
        };
        if count < 1 || (1..=count).any(|entry| !held.contains(&entry)) {
            return;
        }
        if count == 1 {
            match self.held_entry(log, receiver, 1) {
                Ok(Some((_, message))) if message == self.source.marker => return,
                Ok(_) => {}
                Err(e) => {
                    eprintln!("smartclockd: could not check the copied {name}: {e:#}");
                    return;
                }
            }
        }
        // Asked again here because the erase cannot be undone: a unit
        // swapped in since the pass began would lose a log never copied.
        if !matches!(still_attached(handle, dialect, attached), Ok(true)) {
            eprintln!(
                "smartclockd: not clearing the receiver's {name}: it could not be confirmed as the one copied"
            );
            return;
        }
        let guard = match self.guard(handle, dialect, log, receiver, count, attached) {
            Ok(guard) => guard,
            Err(e) => {
                eprintln!("smartclockd: not clearing the receiver's {name}: {e:#}");
                return;
            }
        };
        let argument = match guard {
            Guard::Count => Some(count),
            Guard::Recounted => None,
            Guard::Grown => {
                eprintln!(
                    "smartclockd: an entry reached the receiver's {name} while it was \
                     copied; clearing once that is copied too"
                );
                return;
            }
            Guard::Unguarded => {
                eprintln!(
                    "smartclockd: the receiver's {name} is full and overwriting, so its \
                     count guards nothing; clearing it without the count"
                );
                None
            }
            Guard::Moved => {
                eprintln!(
                    "smartclockd: the receiver's {name} is full and overwriting, and moved \
                     while it was copied; copying it again before clearing"
                );
                return;
            }
        };
        let table = self.source.table;
        let next = self.generation + 1;
        if let Err(e) = log.begin_log_clear(table, receiver, next) {
            eprintln!("smartclockd: not clearing the receiver's {name}: {e:#}");
            return;
        }
        match send(handle, dialect, self.source.clear, argument) {
            Ok(()) => {
                if let Err(e) = self.settle(handle, dialect, log, receiver, next) {
                    eprintln!(
                        "smartclockd: cleared the receiver's {name}, but could not read \
                         what it left; settled on the next pass: {e:#}"
                    );
                }
            }
            Err(e) if guard_refused(&e) => {
                eprintln!(
                    "smartclockd: an entry reached the receiver's {name} while it was \
                     copied; clearing once that is copied too"
                );
                if let Err(e) = log.settle_log_clear(table, receiver, None) {
                    eprintln!("smartclockd: could not record the refused clear: {e:#}");
                }
            }
            Err(e) => eprintln!(
                "smartclockd: could not clear the receiver's {name}; whether it was \
                 cleared is settled on the next pass: {e:#}"
            ),
        }
    }

    /// What can guard a clear of a log holding `count` entries, all
    /// copied.
    ///
    /// The count, unless the log is full and overwriting
    /// (`:DIAGnostic:LOG:WRAP`): then a new entry replaces the oldest
    /// and the count stays where it was, so the receiver would clear
    /// whatever arrived.  Instead entry 1 and the newest entry are read
    /// again, and the log cleared without the count only if both read
    /// as copied: an entry arriving during the copy moves every entry
    /// down one, which entry 1 shows even when the newest matches.  An
    /// entry arriving between that read and the clear is still lost.
    ///
    /// A clear that takes no count is guarded by asking the count again
    /// just before it.  Only a warm restart adds to the reset-cause
    /// log, and one between that question and the clear drops the link
    /// the clear goes out on.
    fn guard(
        &mut self,
        handle: &Handle,
        dialect: Dialect,
        log: &Log,
        receiver: i64,
        count: i64,
        attached: &str,
    ) -> Result<Guard> {
        if self.source.clear_guard == ClearGuard::Recount {
            return Ok(if self.count(handle, dialect)? == count {
                Guard::Recounted
            } else {
                Guard::Grown
            });
        }
        if self.fullness(handle, dialect, count, attached)? != LogFullness::Overwriting {
            return Ok(Guard::Count);
        }
        Ok(
            if self.still_held(handle, dialect, log, receiver, count)? == Some(true) {
                Guard::Unguarded
            } else {
                Guard::Moved
            },
        )
    }

    /// Whether a log holding `count` entries is full, and if so whether
    /// it is overwriting its oldest ([`LogLimits::fullness`]).  A
    /// receiver refusing the wrap setting has none.
    fn fullness(
        &mut self,
        handle: &Handle,
        dialect: Dialect,
        count: i64,
        attached: &str,
    ) -> Result<LogFullness> {
        let model = parse::identity(attached)?.model;
        self.source.limits.fullness(count, &model, |query| {
            if self.no_wrap || spec_for(dialect, &model, query).is_none() {
                return Ok(None);
            }
            match ask(handle, dialect, query, None) {
                Ok(line) => Ok(Some(parse::int(&line)? != 0)),
                Err(e) if refused(&e) => {
                    self.no_wrap = true;
                    Ok(None)
                }
                Err(e) => Err(e),
            }
        })
    }

    /// Settle a clear sent to begin generation `next`: whether it took,
    /// and the marker it left, which is the daemon's own.
    ///
    /// It did not take if the log still reads as held.  It took if the
    /// count fell below the highest entry held, or entry 1 is a "Log
    /// cleared" it did not hold.  Otherwise a full overwriting log moved
    /// and the clear never arrived: the next check starts a generation
    /// and copies it again.  A clear may leave no marker: a failed page
    /// write or a reset partway through leaves the log empty, and the
    /// reset then logs its own entry first.  Anything but a marker in
    /// entry 1 is the receiver's and is copied.
    fn settle(
        &mut self,
        handle: &Handle,
        dialect: Dialect,
        log: &mut Log,
        receiver: i64,
        next: i64,
    ) -> Result<()> {
        let name = self.source.name;
        let table = self.source.table;
        let count = self.count(handle, dialect)?;
        if self.still_held(handle, dialect, log, receiver, count)? == Some(true) {
            log.settle_log_clear(table, receiver, None)?;
            return Ok(());
        }
        let first = if count >= 1 {
            Some(self.read_entry(handle, dialect, 1)?)
        } else {
            None
        };
        let shrank = self
            .held(log, receiver)?
            .last()
            .is_none_or(|&highest| count < highest);
        let marker = first
            .filter(|(_, message)| message == self.source.marker)
            .map(|(stamp, message)| LogMarker {
                generation: next,
                stamp,
                message,
            });
        if !shrank && marker.is_none() {
            log.settle_log_clear(table, receiver, None)?;
            eprintln!(
                "smartclockd: the clear of the receiver's {name} did not take, and the log \
                 has moved since it was copied"
            );
            return Ok(());
        }
        log.settle_log_clear(table, receiver, marker.as_ref())?;
        eprintln!("smartclockd: cleared the receiver's {name}; what follows is generation {next}");
        self.begin(next, marker);
        Ok(())
    }

    /// How many entries the receiver's log holds.
    fn count(&self, handle: &Handle, dialect: Dialect) -> Result<i64> {
        Ok(parse::int(&ask(handle, dialect, self.source.count, None)?)?)
    }

    /// The entry numbers this generation holds, its marker's among
    /// them.
    fn held(&self, log: &Log, receiver: i64) -> Result<BTreeSet<i64>> {
        let mut held = log.log_held(self.source.table, receiver, self.generation)?;
        if self.marker.is_some() {
            held.insert(1);
        }
        Ok(held)
    }

    /// One of this generation's entries as held: entry 1 may be its
    /// marker.
    fn held_entry(
        &self,
        log: &Log,
        receiver: i64,
        entry: i64,
    ) -> Result<Option<(Option<String>, String)>> {
        if let (1, Some(marker)) = (entry, &self.marker) {
            return Ok(Some((marker.stamp.clone(), marker.message.clone())));
        }
        log.log_entry(self.source.table, receiver, self.generation, entry)
    }

    /// Read one entry and record it, reporting whether the database
    /// did not already hold it.
    fn copy_entry(
        &self,
        handle: &Handle,
        dialect: Dialect,
        log: &mut Log,
        entry: i64,
    ) -> Result<bool> {
        let (stamp, message) = self.read_entry(handle, dialect, entry)?;
        log.record_log_entry(
            self.source.table,
            self.generation,
            entry,
            stamp.as_deref(),
            &message,
        )
    }

    /// One entry as the receiver gives it, split into its stamp and
    /// its message.
    fn read_entry(
        &self,
        handle: &Handle,
        dialect: Dialect,
        entry: i64,
    ) -> Result<(Option<String>, String)> {
        let line = ask(handle, dialect, self.source.read, Some(entry))?;
        let text = parse::string(&line).unwrap_or(line.as_str());
        let (stamp, message) = parse::log_entry(text);
        Ok((stamp.map(str::to_owned), message.to_owned()))
    }
}

/// Read the error queue empty, recording what it held, and return
/// what was read, oldest first, and how it ended.
///
/// Destructive, and deliberately so: reading is the only way to take an
/// entry, and an entry left in the queue is lost when the queue fills.
fn drain_errors(
    handle: &Handle,
    dialect: Dialect,
    log: &mut Log,
    deadline: Instant,
    reader: Reader,
) -> (Vec<QueueEntry>, Drain) {
    let mut removed = Vec::new();
    let end = match take_errors(handle, dialect, log, deadline, reader, &mut removed) {
        Ok(end) => end,
        Err(e) => Drain::Failed(format!("{e:#}")),
    };
    (removed, end)
}

/// [`drain_errors`], adding each entry to `removed` once it is
/// recorded.
fn take_errors(
    handle: &Handle,
    dialect: Dialect,
    log: &mut Log,
    deadline: Instant,
    reader: Reader,
    removed: &mut Vec<QueueEntry>,
) -> Result<Drain> {
    let scpi = scpi(dialect, CommandId::Error, None)?;
    for _ in 0..ERRORS_PER_PASS {
        if Instant::now() >= deadline {
            return Ok(Drain::Unfinished);
        }
        let reply = handle.request_within(scpi.as_str(), TIMEOUT);
        if reader == Reader::Client {
            let class = dialect.spec(CommandId::Error).map(|spec| spec.class);
            audit(log, &scpi, class, &reply);
        }
        let line = reply?.one_line("a single line")?.to_owned();
        // The read has already taken the entry, so a reply that will
        // not parse is recorded as it arrived rather than dropped.  It
        // is gone from the receiver either way, and a row saying
        // something we cannot read beats no row.
        let Ok(entry) = parse::error_entry(&line) else {
            eprintln!("smartclockd: unreadable error queue entry {line:?}");
            log.record_error(UNPARSED, line.trim())?;
            removed.push(QueueEntry::Unreadable(line.trim().to_owned()));
            continue;
        };
        if entry.is_empty() {
            return Ok(Drain::Empty);
        }
        log.record_error(entry.code, &entry.message)?;
        eprintln!(
            "smartclockd: the receiver reported {} {}",
            entry.code, entry.message
        );
        if entry.is_overflow() {
            eprintln!("{LOST_TO_OVERFLOW}");
        }
        removed.push(QueueEntry::Entry(entry));
    }
    eprintln!(
        "smartclockd: the error queue still had entries after {ERRORS_PER_PASS}; \
         leaving the rest for the next pass"
    );
    Ok(Drain::Unfinished)
}

/// Audit a command sent for a client.
///
/// Not a gate on the command, which has already had its effect: what it
/// answered is recorded whether or not this is.
fn audit(
    log: &mut Log,
    scpi: &str,
    class: Option<Class>,
    reply: &smartclock::error::Result<Reply>,
) {
    if let Err(e) = log.audit(
        jiff::Timestamp::now(),
        scpi,
        &inbox::class_name(class),
        &inbox::outcome(reply),
    ) {
        eprintln!("smartclockd: could not record a command: {e:#}");
    }
}

/// Which entries to read, in order, and no more than `budget` of them:
/// those from 1 to `count` not held and not given up, lowest first, so
/// entry 1, which a later clear is told by, is read first.
fn missing(count: i64, held: &BTreeSet<i64>, given_up: &BTreeSet<i64>, budget: usize) -> Vec<i64> {
    (1..=count)
        .filter(|entry| !held.contains(entry) && !given_up.contains(entry))
        .take(budget)
        .collect()
}

/// Whether an error is the receiver refusing a command, as one without
/// it does.
fn refused(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<smartclock::error::Error>(),
        Some(smartclock::error::Error::Device { .. })
    )
}

/// Whether an error is the receiver refusing a guarded clear because
/// the count sent with it was not the log's.
fn guard_refused(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<smartclock::error::Error>(),
        Some(smartclock::error::Error::Device {
            code: GUARD_REFUSED,
            ..
        })
    )
}

/// Send one logical command that answers with nothing.
///
/// Separate from [`ask`] because a control command is silent when it
/// succeeds, and demanding a reply line from one turns every success
/// into a parse failure: the clear below was sent, accepted, and
/// reported as an error.
fn send(handle: &Handle, dialect: Dialect, id: CommandId, argument: Option<i64>) -> Result<()> {
    let reply = handle.request_within(scpi(dialect, id, argument)?, TIMEOUT)?;
    anyhow::ensure!(
        reply.lines.iter().all(|line| line.trim().is_empty()),
        "{id:?} answered {:?}, which it should not",
        reply.lines
    );
    Ok(())
}

/// The SCPI for one logical operation, with its argument if it takes
/// one.
///
/// Through the dialect table rather than with the string written out
/// here, so these are spelled the way every other command is and a
/// receiver whose tree differs is handled where that is known about.
fn scpi(dialect: Dialect, id: CommandId, argument: Option<i64>) -> Result<String> {
    let spec = dialect
        .spec(id)
        .ok_or_else(|| anyhow::anyhow!("{} does not have {id:?}", dialect.name()))?;
    Ok(match argument {
        Some(value) => format!("{} {value}", spec.scpi),
        None => spec.scpi.to_owned(),
    })
}

/// Whether an error is the receiver declining on state, which a later
/// pass may not meet.
fn not_yet(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<smartclock::error::Error>()
        .is_some_and(smartclock::error::Error::is_state_refusal)
}

/// Read the GPS engine's identity and record it against the current
/// receiver, saying so when it is new or has changed.
///
/// Stored exactly as answered; the journal line picks out the fields a
/// person wants.  A receiver the command table does not ask it of
/// records nothing.
fn read_engine(handle: &Handle, dialect: Dialect, log: &mut Log, attached: &str) -> Result<()> {
    let model = parse::identity(attached)?.model;
    if spec_for(dialect, &model, CommandId::GpsEngineIdentity).is_none() {
        return Ok(());
    }
    let line = ask(handle, dialect, CommandId::GpsEngineIdentity, None)?;
    match log.note_gps_engine(&line)? {
        Some(None) => eprintln!("smartclockd: GPS engine: {}", engine_summary(&line)),
        Some(Some(_)) => eprintln!(
            "smartclockd: GPS engine changed; now {}",
            engine_summary(&line)
        ),
        None => {}
    }
    Ok(())
}

/// The fields of a GPS engine identity worth a journal line.
///
/// The answer is a list of quoted, space-padded `LABEL value` strings
/// (`"MODEL #    B4121P1115     "`); the model, the software part number,
/// version, revision and date, and the serial are picked out by label.
/// An answer in another shape is shown whole.
fn engine_summary(line: &str) -> String {
    const LABELS: [(&str, &str); 6] = [
        ("MODEL #", "model"),
        ("SFTW P/N #", "software"),
        ("SOFTWARE VER #", "version"),
        ("SOFTWARE REV #", "revision"),
        ("SOFTWARE DATE", "dated"),
        ("SERIAL #", "serial"),
    ];
    let fields: Vec<&str> = line
        .split("\",\"")
        .map(|f| f.trim_matches(|c: char| c == '"' || c.is_whitespace()))
        .collect();
    let picked: Vec<String> = LABELS
        .iter()
        .filter_map(|(label, name)| {
            fields
                .iter()
                .find_map(|f| f.strip_prefix(label))
                .map(|value| format!("{name} {}", value.trim()))
        })
        .collect();
    if picked.is_empty() {
        line.trim().to_owned()
    } else {
        picked.join(", ")
    }
}

/// Send one logical query and return its single reply line.
/// Whether the receiver answering is still the unit `identity` names.
///
/// The device task notices a swap only on its slow tier, up to a minute
/// later, and until then the journal's state -- what is copied, what
/// may be erased -- is the old unit's.  Asked at the start of each pass
/// and again before an erase, so a unit swapped in meanwhile has
/// neither its log filed under the old one nor erased on the old one's
/// progress.
fn still_attached(handle: &Handle, dialect: Dialect, identity: &str) -> Result<bool> {
    let expected = parse::identity(identity)?;
    let answering = parse::identity(&ask(handle, dialect, CommandId::Idn, None)?)?;
    Ok(expected.same_unit(&answering))
}

fn ask(handle: &Handle, dialect: Dialect, id: CommandId, argument: Option<i64>) -> Result<String> {
    let reply = handle.request_within(scpi(dialect, id, argument)?, TIMEOUT)?;
    Ok(reply.one_line("a single line")?.to_owned())
}

#[cfg(test)]
mod tests {
    use super::Journal;
    use super::missing;
    use crate::db::Log;
    use crate::db::LogTable;
    use crate::scratch::Scratch;
    use smartclock::command::CommandId;
    use smartclock::command::Dialect;
    use smartclock::device::Device;
    use smartclock::device::LOG_3543_CAPACITY;
    use smartclock::device::LOG_WRAP_CAPACITY;
    use smartclock::device::RESET_LOG_CAPACITY;
    use smartclock::protocol::AlarmEnd;
    use smartclock::protocol::Drain;
    use smartclock::protocol::QueueEntry;
    use smartclock::session::Config;
    use smartclock::session::Session;
    use smartclock::task;
    use smartclock::task::AttachmentId;
    use smartclock::task::Cadence;
    use smartclock::task::Handle;
    use smartclock::types::ErrorEntry;
    use smartclock_sim::receiver::Receiver;
    use smartclock_sim::transport::SimTransport;
    use std::collections::BTreeSet;
    use std::sync::Arc;
    use std::sync::Mutex;
    use std::time::Duration;

    fn set(entries: &[i64]) -> BTreeSet<i64> {
        entries.iter().copied().collect()
    }

    #[test]
    fn a_first_pass_starts_at_entry_one_and_works_up() {
        assert_eq!(missing(222, &set(&[]), &set(&[]), 4), vec![1, 2, 3, 4]);
    }

    #[test]
    fn the_copy_resumes_at_the_lowest_entry_not_held() {
        // A log an earlier version copied from its newest entry down,
        // stopped partway: what it lacks is read from the bottom.
        assert_eq!(
            missing(222, &(219..=222).collect(), &set(&[]), 4),
            vec![1, 2, 3, 4]
        );
        assert_eq!(
            missing(224, &(1..=222).collect(), &set(&[]), 4),
            vec![223, 224]
        );
    }

    #[test]
    fn a_finished_copy_asks_for_nothing() {
        assert!(missing(222, &(1..=222).collect(), &set(&[]), 16).is_empty());
        assert!(missing(0, &set(&[]), &set(&[]), 16).is_empty());
    }

    #[test]
    fn an_entry_given_up_on_is_stepped_over() {
        assert_eq!(missing(5, &set(&[1]), &set(&[2]), 2), vec![3, 4]);
    }

    #[test]
    fn a_refusal_on_state_is_retried_and_anything_else_is_not() {
        let refused: anyhow::Error = smartclock::error::Error::Device {
            code: -230,
            message: "Data corrupt or stale".to_owned(),
        }
        .into();
        assert!(super::not_yet(&refused));
        let unknown: anyhow::Error = smartclock::error::Error::Device {
            code: -113,
            message: "Undefined header".to_owned(),
        }
        .into();
        assert!(!super::not_yet(&unknown));
        assert!(!super::not_yet(&anyhow::anyhow!("no reply")));
    }

    #[test]
    fn a_gps_engine_identity_is_summarized_by_its_labels() {
        let line = r#""COPYRIGHT 1991-1996 MOTOROLA INC.","SFTW P/N # 98-P36830P     ","SOFTWARE VER # 8          ","SOFTWARE REV # 8          ","SOFTWARE DATE  06 Aug 1996","MODEL #    B4121P1115     ","HDWR P/N # _              ","SERIAL #   SSG0220999     ","MANUFACTUR DATE 7D01      ","OPTIONS LIST    IB        ""#;
        assert_eq!(
            super::engine_summary(line),
            "model B4121P1115, software 98-P36830P, version 8, revision 8, \
             dated 06 Aug 1996, serial SSG0220999"
        );
        assert_eq!(super::engine_summary("  something else "), "something else");
    }

    /// A simulated receiver behind a running task, with the given
    /// serial.
    fn simulated(serial: &str) -> (Handle, String, Dialect) {
        let mut simulated = Receiver::default();
        simulated.identity = format!("HEWLETT-PACKARD,58503A,{serial},3704-C");
        let identity = simulated.identity.clone();
        let dialect = simulated.dialect;
        let device = Device::open(Session::new(
            SimTransport::new(simulated),
            Config::default(),
        ))
        .expect("open the simulated receiver");
        let (handle, _joiner) = task::spawn(device, Cadence::default());
        (handle, identity, dialect)
    }

    /// How many entries of one generation of a receiver's log are held.
    fn held(log: &Log, receiver: i64, generation: i64) -> usize {
        log.log_held(LogTable::Diagnostic, receiver, generation)
            .expect("the held entries")
            .len()
    }

    #[test]
    fn a_unit_swapped_in_is_copied_from_its_own_first_entry() {
        let first_attachment = AttachmentId::default().next();
        // What is copied belongs to a connection.  Carried across one,
        // a unit swapped in for another whose whole log had been copied
        // would have its entries judged copied on the first unit's
        // progress and never read.
        let scratch = Scratch::new("swapped");
        let path = scratch.path();
        let mut log = Log::open(path).expect("open the database");
        let mut journal = Journal::default();

        let (first, identity, dialect) = simulated("A");
        log.note_receiver(&identity).expect("note the first unit");
        let a = log.current_receiver().expect("a receiver");
        while held(&log, a, 0) < 222 {
            journal.pass(&first, dialect, a, first_attachment, &identity, &mut log);
        }

        let (second, identity, dialect) = simulated("B");
        log.note_receiver(&identity).expect("note the second unit");
        let b = log.current_receiver().expect("a receiver");
        journal.pass(
            &second,
            dialect,
            b,
            first_attachment.next(),
            &identity,
            &mut log,
        );
        let copied = log
            .log_held(LogTable::Diagnostic, b, 0)
            .expect("the held entries");
        assert_eq!(copied.first(), Some(&1), "{copied:?}");
    }

    #[test]
    fn a_unit_answering_for_another_has_nothing_filed_or_erased() {
        // The device task notices a swap only on its slow tier; until it
        // does, the journal must not take the new unit's log for the old
        // one's, still less erase it on the old one's progress.
        let scratch = Scratch::new("impostor");
        let mut log = Log::open(scratch.path()).expect("open the database");
        let (_, expected, _) = simulated("A");
        log.note_receiver(&expected).expect("note the unit");
        let a = log.current_receiver().expect("a receiver");
        let (answering, _, dialect) = simulated("B");
        let mut journal = Journal::default().adopting();
        journal.pass(
            &answering,
            dialect,
            a,
            AttachmentId::default().next(),
            &expected,
            &mut log,
        );
        assert_eq!(held(&log, a, 0), 0);
    }

    /// What the line between the journal and a simulated receiver does
    /// with one command on its way.
    enum Line {
        /// Deliver it and return its answer.
        Deliver,
        /// Deliver it and lose the answer, as a daemon stopped just after
        /// sending it would.
        LoseReply,
        /// Lose it, as a daemon stopped just before sending it would.
        Lose,
    }

    /// A simulated receiver whose requests go straight to its session,
    /// each through a [`Line`] first, with no task polling it in
    /// between.
    struct Bench {
        handle: Handle,
        identity: String,
        dialect: Dialect,
        /// The receiver, for a test to act on as the world would.
        receiver: Arc<Mutex<Receiver>>,
    }

    fn bench(
        simulated: Receiver,
        mut line: impl FnMut(&str, &Mutex<Receiver>) -> Line + Send + 'static,
    ) -> Bench {
        let identity = simulated.identity.clone();
        let dialect = simulated.dialect;
        let transport = SimTransport::new(simulated);
        let receiver = Arc::clone(transport.receiver());
        let shared = Arc::clone(&receiver);
        let mut session = Session::new(transport, Config::default());
        let (requests, queue) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            session.sync().expect("a prompt");
            let lost = || smartclock::error::Error::Timeout {
                waited: Duration::ZERO,
                seen: String::new(),
            };
            for request in queue {
                if let task::Request::Command { scpi, answer, .. } = request {
                    let reply = match line(&scpi, &shared) {
                        Line::Deliver => session.query(&scpi),
                        Line::LoseReply => {
                            let _ = session.query(&scpi);
                            Err(lost())
                        }
                        Line::Lose => Err(lost()),
                    };
                    let _ = answer.send(reply);
                }
            }
        });
        Bench {
            handle: Handle::new(requests, task::Shared::new()),
            identity,
            dialect,
            receiver,
        }
    }

    /// A handle whose requests go straight to a simulated receiver's
    /// session, with no task polling it in between, and the receiver.
    fn served(simulated: Receiver) -> (Handle, String, Dialect) {
        let bench = bench(simulated, |_, _| Line::Deliver);
        (bench.handle, bench.identity, bench.dialect)
    }

    /// Whether a command is the diagnostic log's clear.
    fn is_clear(scpi: &str) -> bool {
        let clear = Dialect::Hp58503
            .spec(CommandId::LogClear)
            .expect("the clear")
            .scpi;
        scpi.starts_with(clear)
    }

    /// A receiver whose log was last cleared by hand and has recorded
    /// `events` since: a log of their number and one.
    fn cleared_by_hand(events: &[&str]) -> Receiver {
        let mut simulated = Receiver::default();
        simulated.clear_log();
        for event in events {
            simulated.log_event(event);
        }
        simulated
    }

    /// The events a small log holds after a clear by hand.
    const EVENTS: [&str; 2] = ["Power on", "Holdover ended"];

    /// A daemon's journal on a bench: its database and the receiver's
    /// row in it.
    struct Daemon {
        /// Held for its drop, which removes the database.
        _scratch: Scratch,
        log: Log,
        receiver: i64,
    }

    impl Daemon {
        fn on(bench: &Bench, name: &str) -> Self {
            let scratch = Scratch::new(name);
            let mut log = Log::open(scratch.path()).expect("open the database");
            log.note_receiver(&bench.identity)
                .expect("note the receiver");
            let receiver = log.current_receiver().expect("a receiver");
            Self {
                _scratch: scratch,
                log,
                receiver,
            }
        }

        /// One pass of `journal`, as the attachment `attachment`.
        fn pass(&mut self, journal: &mut Journal, bench: &Bench, attachment: AttachmentId) {
            journal.pass(
                &bench.handle,
                bench.dialect,
                self.receiver,
                attachment,
                &bench.identity,
                &mut self.log,
            );
        }

        /// Every diagnostic log row held, as generation, entry and
        /// message.
        fn rows(&self) -> Vec<(i64, i64, String)> {
            self.log.log_rows(LogTable::Diagnostic).expect("the rows")
        }
    }

    /// The rows of `messages`, numbered from `first`, in `generation`.
    fn rows_of(generation: i64, first: i64, messages: &[&str]) -> Vec<(i64, i64, String)> {
        (first..)
            .zip(messages)
            .map(|(entry, message)| (generation, entry, (*message).to_owned()))
            .collect()
    }

    /// The rows the small log of [`cleared_by_hand`] is copied as: the
    /// clear by hand is someone else's, so its marker is kept.
    fn small_rows() -> Vec<(i64, i64, String)> {
        rows_of(0, 1, &["Log cleared", EVENTS[0], EVENTS[1]])
    }

    /// Counts the clears sent to the receiver.
    fn counting(
        clears: &Arc<Mutex<usize>>,
    ) -> impl FnMut(&str, &Mutex<Receiver>) -> Line + Send + 'static + use<> {
        let clears = Arc::clone(clears);
        move |scpi, _| {
            if is_clear(scpi) {
                *clears.lock().expect("clears") += 1;
            }
            Line::Deliver
        }
    }

    #[test]
    fn without_adoption_nothing_is_cleared_and_a_clear_by_hand_is_seen_by_entry_one() {
        let clears = Arc::new(Mutex::new(0));
        let bench = bench(cleared_by_hand(&EVENTS), counting(&clears));
        let mut daemon = Daemon::on(&bench, "adopt-off");
        let mut journal = Journal::default();
        let attachment = AttachmentId::default().next();
        daemon.pass(&mut journal, &bench, attachment);
        daemon.pass(&mut journal, &bench, attachment);
        assert_eq!(daemon.rows(), small_rows());

        // Cleared by hand, refilled past the count held: the count
        // cannot show it, entry 1's new stamp does.
        {
            let mut receiver = bench.receiver.lock().expect("receiver");
            receiver.clear_log();
            for event in ["Power on", "Re-boot", "Holdover ended"] {
                receiver.log_event(event);
            }
        }
        daemon.pass(&mut journal, &bench, attachment);
        let mut expected = small_rows();
        expected.extend(rows_of(
            1,
            1,
            &["Log cleared", "Power on", "Re-boot", "Holdover ended"],
        ));
        assert_eq!(daemon.rows(), expected);
        assert_eq!(*clears.lock().expect("clears"), 0);
        assert_eq!(bench.receiver.lock().expect("receiver").log_entries(), 4);
    }

    #[test]
    fn adopting_commits_every_entry_before_clearing_and_keeps_no_marker_of_its_own() {
        let scratch = Scratch::new("adopt-order");
        let path = scratch.path().to_owned();
        // What the database held each time a clear went out.
        let held_at_clear = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&held_at_clear);
        let bench = bench(cleared_by_hand(&EVENTS), move |scpi, _| {
            if is_clear(scpi) {
                let held: i64 = rusqlite::Connection::open(&path)
                    .and_then(|conn| {
                        conn.query_row("SELECT COUNT(*) FROM receiver_log", [], |row| row.get(0))
                    })
                    .expect("count the rows");
                seen.lock().expect("held").push(held);
            }
            Line::Deliver
        });
        let mut log = Log::open(scratch.path()).expect("open the database");
        log.note_receiver(&bench.identity)
            .expect("note the receiver");
        let mut daemon = Daemon {
            receiver: log.current_receiver().expect("a receiver"),
            log,
            _scratch: scratch,
        };
        let mut journal = Journal::default().adopting();
        let attachment = AttachmentId::default().next();
        daemon.pass(&mut journal, &bench, attachment);
        assert_eq!(*held_at_clear.lock().expect("held"), vec![3]);
        assert_eq!(
            bench.receiver.lock().expect("receiver").log_messages(),
            vec!["Log cleared"]
        );

        // The receiver holds only the marker of the daemon's own clear:
        // nothing stored, nothing to clear.
        daemon.pass(&mut journal, &bench, attachment);
        daemon.pass(&mut journal, &bench, attachment);
        assert_eq!(daemon.rows(), small_rows());
        assert_eq!(held_at_clear.lock().expect("held").len(), 1);

        // An event after it is copied, as entry 2 of the next
        // generation, and then cleared.
        bench
            .receiver
            .lock()
            .expect("receiver")
            .log_event("Holdover started");
        daemon.pass(&mut journal, &bench, attachment);
        let mut expected = small_rows();
        expected.extend(rows_of(1, 2, &["Holdover started"]));
        assert_eq!(daemon.rows(), expected);
        assert_eq!(*held_at_clear.lock().expect("held"), vec![3, 4]);
        assert_eq!(
            bench.receiver.lock().expect("receiver").log_messages(),
            vec!["Log cleared"]
        );
    }

    /// A daemon adopting a small log, after its first clear: what it
    /// holds and the bench.
    fn adopted(name: &str, clears: &Arc<Mutex<usize>>) -> (Bench, Daemon, Journal) {
        let bench = bench(cleared_by_hand(&EVENTS), counting(clears));
        let mut daemon = Daemon::on(&bench, name);
        let mut journal = Journal::default().adopting();
        daemon.pass(&mut journal, &bench, AttachmentId::default().next());
        assert_eq!(*clears.lock().expect("clears"), 1);
        (bench, daemon, journal)
    }

    #[test]
    fn a_clear_by_hand_or_by_the_firmware_is_kept_and_starts_a_generation() {
        let clears = Arc::new(Mutex::new(0));
        let (bench, mut daemon, mut journal) = adopted("adopt-by-hand", &clears);
        let attachment = AttachmentId::default().next();
        // The firmware's own clear, when its settings fall back to
        // defaults, is the same clear as one by hand.
        bench.receiver.lock().expect("receiver").clear_log();
        daemon.pass(&mut journal, &bench, attachment);
        let mut expected = small_rows();
        expected.extend(rows_of(2, 1, &["Log cleared"]));
        assert_eq!(daemon.rows(), expected);
        // A log holding only a marker has nothing to clear, whoever
        // wrote it.
        assert_eq!(*clears.lock().expect("clears"), 1);
        daemon.pass(&mut journal, &bench, attachment);
        assert_eq!(daemon.rows(), expected);
    }

    #[test]
    fn a_clear_that_left_no_marker_keeps_the_boot_entry_after_it_and_clears_it() {
        let clears = Arc::new(Mutex::new(0));
        let (bench, mut daemon, mut journal) = adopted("adopt-reset", &clears);
        let attachment = AttachmentId::default().next();
        {
            // Reset partway through a clear: empty, no marker, then the
            // boot's own entry.
            let mut receiver = bench.receiver.lock().expect("receiver");
            receiver.erase_log_without_marker();
        }
        daemon.pass(&mut journal, &bench, attachment);
        assert_eq!(daemon.rows(), small_rows());
        bench
            .receiver
            .lock()
            .expect("receiver")
            .log_event("Re-boot");
        daemon.pass(&mut journal, &bench, attachment);
        let mut expected = small_rows();
        expected.extend(rows_of(2, 1, &["Re-boot"]));
        assert_eq!(daemon.rows(), expected);
        assert_eq!(*clears.lock().expect("clears"), 2);
        assert_eq!(
            bench.receiver.lock().expect("receiver").log_messages(),
            vec!["Log cleared"]
        );
    }

    #[test]
    fn a_copy_stopped_partway_resumes_without_duplicates_and_then_clears() {
        let events: Vec<String> = (0..40).map(|n| format!("Event {n}")).collect();
        let events: Vec<&str> = events.iter().map(String::as_str).collect();
        let clears = Arc::new(Mutex::new(0));
        let bench = bench(cleared_by_hand(&events), counting(&clears));
        let mut daemon = Daemon::on(&bench, "adopt-partway");
        // One pass, then a restart.
        daemon.pass(
            &mut Journal::default().adopting(),
            &bench,
            AttachmentId::default().next(),
        );
        assert_eq!(held(&daemon.log, daemon.receiver, 0), 16);
        assert_eq!(*clears.lock().expect("clears"), 0);
        let mut journal = Journal::default().adopting();
        let attachment = AttachmentId::default().next().next();
        for _ in 0..3 {
            daemon.pass(&mut journal, &bench, attachment);
        }
        let mut expected = vec![(0, 1, "Log cleared".to_owned())];
        expected.extend(rows_of(0, 2, &events));
        assert_eq!(daemon.rows(), expected);
        assert_eq!(*clears.lock().expect("clears"), 1);
    }

    #[test]
    fn a_daemon_stopped_after_committing_and_before_clearing_clears_on_restart() {
        let clears = Arc::new(Mutex::new(0));
        let bench = bench(cleared_by_hand(&EVENTS), counting(&clears));
        let mut daemon = Daemon::on(&bench, "adopt-crash-commit");
        // Everything committed by a pass that did not clear.
        daemon.pass(
            &mut Journal::default(),
            &bench,
            AttachmentId::default().next(),
        );
        daemon.pass(
            &mut Journal::default().adopting(),
            &bench,
            AttachmentId::default().next().next(),
        );
        assert_eq!(daemon.rows(), small_rows());
        assert_eq!(*clears.lock().expect("clears"), 1);
        assert_eq!(
            bench.receiver.lock().expect("receiver").log_messages(),
            vec!["Log cleared"]
        );
    }

    /// A bench whose first clear meets `fate` on the line.
    fn first_clear(fate: fn() -> Line) -> Bench {
        let mut sent = false;
        bench(cleared_by_hand(&EVENTS), move |scpi, _| {
            if is_clear(scpi) && !sent {
                sent = true;
                return fate();
            }
            Line::Deliver
        })
    }

    #[test]
    fn a_daemon_stopped_before_its_clear_went_out_clears_on_restart() {
        let bench = first_clear(|| Line::Lose);
        let mut daemon = Daemon::on(&bench, "adopt-crash-before");
        daemon.pass(
            &mut Journal::default().adopting(),
            &bench,
            AttachmentId::default().next(),
        );
        assert_eq!(bench.receiver.lock().expect("receiver").log_entries(), 3);
        let mut journal = Journal::default().adopting();
        let attachment = AttachmentId::default().next().next();
        daemon.pass(&mut journal, &bench, attachment);
        daemon.pass(&mut journal, &bench, attachment);
        assert_eq!(daemon.rows(), small_rows());
        assert_eq!(
            bench.receiver.lock().expect("receiver").log_messages(),
            vec!["Log cleared"]
        );
    }

    #[test]
    fn a_daemon_stopped_after_clearing_and_before_recording_it_knows_its_own_marker() {
        let bench = first_clear(|| Line::LoseReply);
        let mut daemon = Daemon::on(&bench, "adopt-crash-after");
        daemon.pass(
            &mut Journal::default().adopting(),
            &bench,
            AttachmentId::default().next(),
        );
        // Cleared, and a new event since, while the daemon was down.
        bench
            .receiver
            .lock()
            .expect("receiver")
            .log_event("Power on");
        let mut journal = Journal::default().adopting();
        let attachment = AttachmentId::default().next().next();
        daemon.pass(&mut journal, &bench, attachment);
        let mut expected = small_rows();
        expected.extend(rows_of(1, 2, &["Power on"]));
        assert_eq!(daemon.rows(), expected);
        let marker = daemon
            .log
            .log_marker(LogTable::Diagnostic, daemon.receiver)
            .expect("the marker")
            .expect("one");
        assert_eq!(marker.generation, 2);
    }

    #[test]
    fn a_daemon_restarted_after_recording_its_clear_sends_nothing_and_copies_nothing() {
        let clears = Arc::new(Mutex::new(0));
        let (bench, mut daemon, _) = adopted("adopt-crash-recorded", &clears);
        let mut journal = Journal::default().adopting();
        daemon.pass(&mut journal, &bench, AttachmentId::default().next().next());
        assert_eq!(daemon.rows(), small_rows());
        assert_eq!(*clears.lock().expect("clears"), 1);
    }

    #[test]
    fn an_entry_arriving_during_the_copy_is_copied_before_the_clear() {
        let mut sent = 0usize;
        let bench = bench(cleared_by_hand(&EVENTS), move |scpi, receiver| {
            if is_clear(scpi) {
                sent += 1;
                if sent == 1 {
                    receiver
                        .lock()
                        .expect("receiver")
                        .log_event("Holdover started");
                }
            }
            Line::Deliver
        });
        let mut daemon = Daemon::on(&bench, "adopt-guard");
        let mut journal = Journal::default().adopting();
        let attachment = AttachmentId::default().next();
        daemon.pass(&mut journal, &bench, attachment);
        // Refused: the newcomer is still there.
        assert_eq!(bench.receiver.lock().expect("receiver").log_entries(), 4);
        daemon.pass(&mut journal, &bench, attachment);
        let mut expected = small_rows();
        expected.extend(rows_of(0, 4, &["Holdover started"]));
        assert_eq!(daemon.rows(), expected);
        assert_eq!(
            bench.receiver.lock().expect("receiver").log_messages(),
            vec!["Log cleared"]
        );
        // The refusal was the clear's answer, not a fault the receiver
        // raised: nothing went to the error table.
        assert_eq!(daemon.log.journal_counts().expect("count").0, 0);
    }

    /// A bench for a full log whose `:DIAGnostic:LOG:WRAP` reads
    /// `wrap`, recording each clear sent and how often the setting was
    /// asked; `arriving` is logged once, as the setting is first asked:
    /// after the copy, before the newest entry is read again.
    fn wrapping(
        simulated: Receiver,
        arriving: Option<&'static str>,
        clears: &Arc<Mutex<Vec<String>>>,
        asked: &Arc<Mutex<usize>>,
    ) -> Bench {
        let (clears, asked) = (Arc::clone(clears), Arc::clone(asked));
        let wrap = Dialect::Hp58503
            .spec(CommandId::LogWrap)
            .expect("the query")
            .scpi;
        bench(simulated, move |scpi, receiver| {
            if is_clear(scpi) {
                clears.lock().expect("clears").push(scpi.to_owned());
            }
            if scpi == wrap {
                let mut asked = asked.lock().expect("asked");
                if *asked == 0
                    && let Some(event) = arriving
                {
                    receiver.lock().expect("receiver").log_event(event);
                }
                *asked += 1;
            }
            Line::Deliver
        })
    }

    /// The clear with its count, as the guarded clear sends it.
    fn guarded(count: i64) -> String {
        let clear = Dialect::Hp58503
            .spec(CommandId::LogClear)
            .expect("the clear")
            .scpi;
        format!("{clear} {count}")
    }

    /// A full log, 222 entries, whose wrap setting reads `wrap`, on a
    /// model that has the setting.
    fn full(wrap: Option<bool>) -> Receiver {
        let mut simulated = Receiver::default();
        simulated.identity = WRAPPING_MODEL.to_owned();
        simulated.log_wrap = wrap;
        simulated
    }

    /// Passes until the receiver's log holds only a marker, at most
    /// `passes` of them.
    fn until_cleared(daemon: &mut Daemon, journal: &mut Journal, bench: &Bench, passes: usize) {
        let attachment = AttachmentId::default().next();
        for _ in 0..passes {
            daemon.pass(journal, bench, attachment);
            if bench.receiver.lock().expect("receiver").log_entries() == 1 {
                return;
            }
        }
        panic!("not cleared in {passes} passes");
    }

    /// The 58503B 1.01.04 has `:DIAGnostic:LOG:WRAP?`; the 58503A of
    /// the default simulator does not.
    const WRAPPING_MODEL: &str = "HEWLETT-PACKARD,58503B,3800A00000,1.01.04";

    /// Enough passes to copy a full log at sixteen entries a pass.
    const FULL_COPY_PASSES: usize = 15;

    #[test]
    fn a_full_overwriting_log_is_copied_and_cleared_without_the_count() {
        let (clears, asked) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(0)));
        let bench = wrapping(full(Some(true)), None, &clears, &asked);
        let mut daemon = Daemon::on(&bench, "wrap-steady");
        let mut journal = Journal::default().adopting();
        until_cleared(&mut daemon, &mut journal, &bench, FULL_COPY_PASSES);
        let clear = Dialect::Hp58503
            .spec(CommandId::LogClear)
            .expect("the clear")
            .scpi;
        assert_eq!(*clears.lock().expect("clears"), vec![clear.to_owned()]);
        let rows = daemon.rows();
        assert_eq!(rows.len(), 222);
        assert!(rows.iter().all(|(generation, _, _)| *generation == 0));
        // Its own marker is not stored.
        daemon.pass(&mut journal, &bench, AttachmentId::default().next());
        assert_eq!(daemon.rows().len(), 222);
    }

    #[test]
    fn a_full_overwriting_log_that_moves_before_the_reread_is_copied_again_first() {
        let (clears, asked) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(0)));
        let bench = wrapping(full(Some(true)), Some("Holdover started"), &clears, &asked);
        let mut daemon = Daemon::on(&bench, "wrap-moved");
        let mut journal = Journal::default().adopting();
        let attachment = AttachmentId::default().next();
        while *asked.lock().expect("asked") == 0 {
            daemon.pass(&mut journal, &bench, attachment);
        }
        assert!(clears.lock().expect("clears").is_empty());
        assert_eq!(bench.receiver.lock().expect("receiver").log_entries(), 222);
        until_cleared(&mut daemon, &mut journal, &bench, FULL_COPY_PASSES);
        assert_eq!(clears.lock().expect("clears").len(), 1);
        let rows = daemon.rows();
        assert_eq!(rows.len(), 2 * 222);
        assert!(rows.contains(&(1, 222, "Holdover started".to_owned())));
    }

    #[test]
    fn a_full_log_that_does_not_overwrite_is_cleared_with_the_count() {
        for wrap in [Some(false), None] {
            let (clears, asked) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(0)));
            let bench = wrapping(full(wrap), None, &clears, &asked);
            let mut daemon = Daemon::on(&bench, "wrap-off");
            let mut journal = Journal::default().adopting();
            until_cleared(&mut daemon, &mut journal, &bench, FULL_COPY_PASSES);
            assert_eq!(
                *clears.lock().expect("clears"),
                vec![guarded(222)],
                "{wrap:?}"
            );
            assert_eq!(*asked.lock().expect("asked"), 1, "{wrap:?}");
        }
    }

    #[test]
    fn a_log_short_of_full_is_cleared_with_the_count_without_asking_whether_it_wraps() {
        let (clears, asked) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(0)));
        let mut simulated = cleared_by_hand(&EVENTS);
        simulated.identity = WRAPPING_MODEL.to_owned();
        simulated.log_wrap = Some(true);
        let bench = wrapping(simulated, None, &clears, &asked);
        let mut daemon = Daemon::on(&bench, "wrap-short");
        let mut journal = Journal::default().adopting();
        until_cleared(&mut daemon, &mut journal, &bench, 1);
        assert_eq!(*clears.lock().expect("clears"), vec![guarded(3)]);
        assert_eq!(*asked.lock().expect("asked"), 0);
    }

    #[test]
    fn a_model_without_the_setting_is_not_asked_whether_it_wraps() {
        let (clears, asked) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(0)));
        let mut simulated = Receiver::default();
        simulated.log_wrap = Some(true);
        let bench = wrapping(simulated, None, &clears, &asked);
        let mut daemon = Daemon::on(&bench, "wrap-unlisted");
        let mut journal = Journal::default().adopting();
        until_cleared(&mut daemon, &mut journal, &bench, FULL_COPY_PASSES);
        assert_eq!(*clears.lock().expect("clears"), vec![guarded(222)]);
        assert_eq!(*asked.lock().expect("asked"), 0);
    }

    /// A daemon not adopting, holding all of a full log that does not
    /// overwrite, which then starts to and takes a new entry.
    fn overwriting_unadopted(name: &str) -> (Bench, Daemon, Journal) {
        let bench = bench(full(Some(false)), |_, _| Line::Deliver);
        let mut daemon = Daemon::on(&bench, name);
        let mut journal = Journal::default();
        let attachment = AttachmentId::default().next();
        while held(&daemon.log, daemon.receiver, 0) < 222 {
            daemon.pass(&mut journal, &bench, attachment);
        }
        {
            let mut receiver = bench.receiver.lock().expect("receiver");
            receiver.log_wrap = Some(true);
            receiver.log_event("Holdover started");
        }
        for _ in 0..3 {
            daemon.pass(&mut journal, &bench, attachment);
        }
        assert!(journal.diagnostic.wrap_reported);
        let rows = daemon.rows();
        assert_eq!(rows.len(), 222);
        assert!(rows.iter().all(|(generation, _, _)| *generation == 0));
        (bench, daemon, journal)
    }

    #[test]
    fn without_adoption_a_full_overwriting_log_is_not_copied_until_cleared() {
        let (bench, mut daemon, mut journal) = overwriting_unadopted("wrap-unadopted-clear");
        {
            let mut receiver = bench.receiver.lock().expect("receiver");
            receiver.clear_log();
            receiver.log_event("Power on");
        }
        daemon.pass(&mut journal, &bench, AttachmentId::default().next());
        let mut expected = daemon.rows()[..222].to_vec();
        expected.extend(rows_of(1, 1, &["Log cleared", "Power on"]));
        assert_eq!(daemon.rows(), expected);
        assert_eq!(bench.receiver.lock().expect("receiver").log_entries(), 2);
    }

    #[test]
    fn without_adoption_a_full_log_is_copied_again_once_it_stops_overwriting() {
        let (bench, mut daemon, mut journal) = overwriting_unadopted("wrap-unadopted-off");
        bench.receiver.lock().expect("receiver").log_wrap = Some(false);
        let attachment = AttachmentId::default().next();
        while held(&daemon.log, daemon.receiver, 1) < 222 {
            daemon.pass(&mut journal, &bench, attachment);
        }
        let rows = daemon.rows();
        assert_eq!(rows.len(), 2 * 222);
        assert_eq!(rows.last(), Some(&(1, 222, "Holdover started".to_owned())));
    }

    #[test]
    fn an_overwriting_log_that_moves_during_the_last_pass_is_not_cleared() {
        // The entry arriving while the last sixteen are read moves every
        // entry down one: the newest, read after it, matches, but an
        // entry already read now sits one place lower, unread.
        let read_last = format!(
            "{} 222",
            Dialect::Hp58503
                .spec(CommandId::LogRead)
                .expect("the read")
                .scpi
        );
        let clears = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&clears);
        let mut moved = false;
        let bench = bench(full(Some(true)), move |scpi, receiver| {
            if scpi == read_last && !moved {
                moved = true;
                receiver
                    .lock()
                    .expect("receiver")
                    .log_event("Holdover started");
            }
            if is_clear(scpi) {
                seen.lock().expect("clears").push(scpi.to_owned());
            }
            Line::Deliver
        });
        let mut daemon = Daemon::on(&bench, "wrap-last-pass");
        let mut journal = Journal::default().adopting();
        let attachment = AttachmentId::default().next();
        while held(&daemon.log, daemon.receiver, 0) < 222 {
            daemon.pass(&mut journal, &bench, attachment);
        }
        assert!(clears.lock().expect("clears").is_empty());
        until_cleared(&mut daemon, &mut journal, &bench, FULL_COPY_PASSES);
        assert_eq!(clears.lock().expect("clears").len(), 1);
        // The log as it stood after the move, copied whole.
        assert_eq!(held(&daemon.log, daemon.receiver, 1), 222);
        assert!(
            daemon
                .rows()
                .contains(&(1, 222, "Holdover started".to_owned()))
        );
    }

    #[test]
    fn a_lost_unguarded_clear_on_a_log_that_then_moved_is_not_taken_for_done() {
        let bench = bench(full(Some(true)), {
            let mut sent = false;
            move |scpi, _| {
                if is_clear(scpi) && !sent {
                    sent = true;
                    return Line::Lose;
                }
                Line::Deliver
            }
        });
        let mut daemon = Daemon::on(&bench, "wrap-lost");
        let mut journal = Journal::default().adopting();
        let attachment = AttachmentId::default().next();
        while daemon
            .log
            .log_clear_pending(LogTable::Diagnostic, daemon.receiver)
            .expect("pending")
            .is_none()
        {
            daemon.pass(&mut journal, &bench, attachment);
        }
        bench
            .receiver
            .lock()
            .expect("receiver")
            .log_event("Holdover started");
        daemon.pass(&mut journal, &bench, attachment);
        assert_eq!(
            daemon
                .log
                .log_marker(LogTable::Diagnostic, daemon.receiver)
                .expect("the marker"),
            None
        );
        assert_eq!(
            daemon
                .log
                .log_clear_pending(LogTable::Diagnostic, daemon.receiver)
                .expect("pending"),
            None
        );
        assert_eq!(bench.receiver.lock().expect("receiver").log_entries(), 222);
        until_cleared(&mut daemon, &mut journal, &bench, FULL_COPY_PASSES);
        assert!(
            daemon
                .rows()
                .contains(&(1, 222, "Holdover started".to_owned()))
        );
    }

    /// A receiver whose clock stands still, cleared by hand and holding
    /// `events` since, so every stamp, a later marker's too, is alike.
    fn stopped_clock(events: &[&str]) -> Receiver {
        let mut simulated = Receiver::default();
        simulated.log_clock_stopped = true;
        simulated.clear_log();
        for event in events {
            simulated.log_event(event);
        }
        simulated
    }

    #[test]
    fn without_adoption_a_clear_leaving_an_identical_marker_is_seen_by_the_newest_entry() {
        let bench = bench(stopped_clock(&EVENTS), |_, _| Line::Deliver);
        let mut daemon = Daemon::on(&bench, "same-stamp-off");
        let mut journal = Journal::default();
        let attachment = AttachmentId::default().next();
        daemon.pass(&mut journal, &bench, attachment);
        {
            let mut receiver = bench.receiver.lock().expect("receiver");
            receiver.clear_log();
            receiver.log_event("Re-boot");
            receiver.log_event("Holdover started");
        }
        daemon.pass(&mut journal, &bench, attachment);
        let mut expected = small_rows();
        expected.extend(rows_of(
            1,
            1,
            &["Log cleared", "Re-boot", "Holdover started"],
        ));
        assert_eq!(daemon.rows(), expected);
    }

    #[test]
    fn a_lost_reply_and_an_identical_marker_still_settle_as_cleared() {
        let bench = {
            let mut sent = false;
            bench(stopped_clock(&EVENTS), move |scpi, _| {
                if is_clear(scpi) && !sent {
                    sent = true;
                    return Line::LoseReply;
                }
                Line::Deliver
            })
        };
        let mut daemon = Daemon::on(&bench, "same-stamp-on");
        daemon.pass(
            &mut Journal::default().adopting(),
            &bench,
            AttachmentId::default().next(),
        );
        // Cleared, marker alike to the one held as entry 1, and refilled
        // to the count held while the daemon was down.
        {
            let mut receiver = bench.receiver.lock().expect("receiver");
            receiver.log_event("Re-boot");
            receiver.log_event("Holdover started");
        }
        daemon.pass(
            &mut Journal::default().adopting(),
            &bench,
            AttachmentId::default().next().next(),
        );
        let mut expected = small_rows();
        expected.extend(rows_of(1, 2, &["Re-boot", "Holdover started"]));
        assert_eq!(daemon.rows(), expected);
    }

    #[test]
    fn an_older_database_with_no_markers_and_a_partial_copy_is_finished_and_cleared() {
        let clears = Arc::new(Mutex::new(0));
        let bench = bench(cleared_by_hand(&EVENTS), counting(&clears));
        let mut daemon = Daemon::on(&bench, "older");
        // As an earlier version left it: newest first, stopped before
        // entry 1, and nothing in meta.  The stamps are the simulated
        // log clock's, a second an entry.
        for (entry, stamp, message) in [
            (3, "20050728.00:00:03", EVENTS[1]),
            (2, "20050728.00:00:02", EVENTS[0]),
        ] {
            daemon
                .log
                .record_log_entry(LogTable::Diagnostic, 0, entry, Some(stamp), message)
                .expect("record");
        }
        daemon.pass(
            &mut Journal::default().adopting(),
            &bench,
            AttachmentId::default().next(),
        );
        assert_eq!(daemon.rows(), small_rows());
        assert_eq!(*clears.lock().expect("clears"), 1);
    }

    #[test]
    fn a_stale_marker_from_before_a_downgrade_is_ignored() {
        let bench = bench(cleared_by_hand(&EVENTS), |_, _| Line::Deliver);
        let mut daemon = Daemon::on(&bench, "stale-marker");
        daemon.pass(
            &mut Journal::default(),
            &bench,
            AttachmentId::default().next(),
        );
        // Left by a newer daemon for generation 0, which an older one
        // then filled from entry 1.
        let table = LogTable::Diagnostic;
        daemon
            .log
            .begin_log_clear(table, daemon.receiver, 0)
            .expect("begin");
        daemon
            .log
            .settle_log_clear(
                table,
                daemon.receiver,
                Some(&crate::db::LogMarker {
                    generation: 0,
                    stamp: Some("19940101.00:00:00".to_owned()),
                    message: "Log cleared".to_owned(),
                }),
            )
            .expect("settle");
        daemon.pass(
            &mut Journal::default(),
            &bench,
            AttachmentId::default().next().next(),
        );
        assert_eq!(daemon.rows(), small_rows());
    }

    #[test]
    fn a_log_refilled_to_the_same_count_is_a_new_generation() {
        let bench = bench(Receiver::default(), |_, _| Line::Deliver);
        let mut daemon = Daemon::on(&bench, "refilled");
        let mut journal = Journal::default();
        let attachment = AttachmentId::default().next();
        while held(&daemon.log, daemon.receiver, 0) < 222 {
            daemon.pass(&mut journal, &bench, attachment);
        }
        // Cleared and refilled while the daemon was away, every entry
        // but the newest reading differently.
        bench
            .receiver
            .lock()
            .expect("receiver")
            .refill_log_matching(222);
        daemon.pass(
            &mut Journal::default(),
            &bench,
            AttachmentId::default().next().next(),
        );
        assert_eq!(
            daemon
                .log
                .log_generation(LogTable::Diagnostic, daemon.receiver)
                .expect("generation"),
            1
        );
    }

    #[test]
    fn a_client_clearing_the_queue_gets_each_entry_recorded_and_audited() {
        let mut simulated = Receiver::default();
        simulated.queue_error(-113, "Undefined header");
        simulated.queue_error(-350, "Queue overflow");
        let (handle, identity, dialect) = served(simulated);
        let scratch = Scratch::new("clear-errors");
        let mut log = Log::open(scratch.path()).expect("open the database");
        log.note_receiver(&identity).expect("note the receiver");

        let (removed, end) = Journal::default().clear_errors(&handle, dialect, &mut log);
        let entry = |code, message: &str| {
            QueueEntry::Entry(ErrorEntry {
                code,
                message: message.to_owned(),
            })
        };
        assert_eq!(
            removed,
            vec![
                entry(-113, "Undefined header"),
                entry(-350, "Queue overflow")
            ]
        );
        assert_eq!(end, Drain::Empty);
        assert_eq!(log.journal_counts().expect("count").0, 2);
        // Three reads: two entries and the "No error" that ends it.
        assert_eq!(log.audit_count().expect("count"), 3);
    }

    /// A receiver whose alarm the EFC at full scale has latched, with an
    /// error in its queue.
    fn alarmed() -> Receiver {
        let mut simulated = Receiver::default();
        simulated.queue_error(-113, "Undefined header");
        simulated.raise_event("hardware", 1 << 7);
        simulated.raise_event("operation", 1 << 5);
        simulated
    }

    #[test]
    fn a_client_clearing_the_alarm_gets_what_latched_recorded_and_audited() {
        let bench = bench(alarmed(), |_, _| Line::Deliver);
        let mut daemon = Daemon::on(&bench, "clear-alarm");
        let (removed, events, end) = Journal::default()
            .clear_alarm(
                &bench.handle,
                bench.dialect,
                &bench.identity,
                &mut daemon.log,
            )
            .expect("the same receiver");
        assert_eq!(removed.len(), 1);
        assert_eq!(events.iter().filter(|e| e.latched()).count(), 2);
        assert_eq!(end, AlarmEnd::Clear);
        let row =
            |register: &str, bits, decoded: &str| (register.to_owned(), bits, decoded.to_owned());
        assert_eq!(
            daemon.log.event_rows().expect("the rows"),
            [
                row("hardware", 128, "EFC at full scale"),
                row("operation", 32, "hardware summary"),
            ]
        );
        assert_eq!(daemon.log.journal_counts().expect("count").0, 1);
        // Two reads of the queue, six registers, *CLS and *STB?.
        assert_eq!(daemon.log.audit_count().expect("count"), 10);
        assert_eq!(
            bench
                .receiver
                .lock()
                .expect("receiver")
                .respond("*STB?")
                .lines,
            ["+0"]
        );
    }

    #[test]
    fn a_register_whose_reply_is_lost_keeps_the_alarm_and_what_was_read() {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&sent);
        let bench = bench(alarmed(), move |scpi, _| {
            log.lock().expect("sent").push(scpi.to_owned());
            if scpi == ":STATus:OPERation:EVENt?" {
                Line::Lose
            } else {
                Line::Deliver
            }
        });
        let mut daemon = Daemon::on(&bench, "clear-alarm-lost");
        let (_, events, end) = Journal::default()
            .clear_alarm(
                &bench.handle,
                bench.dialect,
                &bench.identity,
                &mut daemon.log,
            )
            .expect("the same receiver");
        assert!(matches!(end, AlarmEnd::Failed(_)), "{end:?}");
        assert_eq!(events.len(), 4);
        assert_eq!(daemon.log.event_rows().expect("the rows").len(), 1);
        assert!(!sent.lock().expect("sent").iter().any(|s| s == "*CLS"));
    }

    #[test]
    fn a_unit_answering_for_another_keeps_its_alarm() {
        let bench = bench(alarmed(), |_, _| Line::Deliver);
        let mut daemon = Daemon::on(&bench, "clear-alarm-impostor");
        let (_, events, end) = Journal::default()
            .clear_alarm(
                &bench.handle,
                bench.dialect,
                "HEWLETT-PACKARD,58503A,3700A00001,3704-C",
                &mut daemon.log,
            )
            .expect("a parsed identity");
        assert!(matches!(end, AlarmEnd::Failed(_)), "{end:?}");
        assert!(events.is_empty());
        assert_eq!(
            bench
                .receiver
                .lock()
                .expect("receiver")
                .respond("*STB?")
                .lines,
            ["+192"]
        );
    }

    #[test]
    fn a_pass_reads_the_queue_without_auditing_it() {
        let mut simulated = Receiver::default();
        simulated.queue_error(-113, "Undefined header");
        let (handle, _, dialect) = served(simulated);
        let scratch = Scratch::new("pass-errors");
        let mut log = Log::open(scratch.path()).expect("open the database");
        log.note_receiver("HEWLETT-PACKARD,58503A,0000A00000,3704-C")
            .expect("note the receiver");
        let (removed, end) = super::drain_errors(
            &handle,
            dialect,
            &mut log,
            std::time::Instant::now() + super::PASS_BUDGET,
            super::Reader::Pass,
        );
        assert_eq!(removed.len(), 1);
        assert_eq!(end, Drain::Empty);
        assert_eq!(log.journal_counts().expect("count").0, 1);
        assert_eq!(log.audit_count().expect("count"), 0);
    }

    /// The filters' queries sent by a pass over `receiver`.
    fn filters_asked(receiver: Receiver, name: &str) -> usize {
        let asked = Arc::new(Mutex::new(0));
        let count = Arc::clone(&asked);
        let bench = bench(receiver, move |scpi, _| {
            if scpi.contains("TRansition?") {
                *count.lock().expect("count") += 1;
            }
            Line::Deliver
        });
        let attachment = AttachmentId::default().next();
        Daemon::on(&bench, name).pass(&mut Journal::default(), &bench, attachment);
        *asked.lock().expect("count")
    }

    #[test]
    fn a_pass_reads_the_filters_of_the_58503s_tree_alone() {
        let every = 2 * super::FILTER_REGISTERS.len();
        assert_eq!(filters_asked(Receiver::default(), "filters-58503"), every);
        assert_eq!(filters_asked(Receiver::z3801a(), "filters-z3801a"), 0);
        assert_eq!(filters_asked(Receiver::z3817a(), "filters-z3817a"), 0);
    }

    #[test]
    fn a_pass_out_of_time_reads_no_filters() {
        let scratch = Scratch::new("budget");
        let path = scratch.path();
        let mut log = Log::open(path).expect("open the database");
        // Nothing serves this queue: a request would wait its timeout.
        let (requests, _queue) = std::sync::mpsc::channel();
        let handle = Handle::new(requests, task::Shared::new());
        let started = std::time::Instant::now();
        let complete = Journal::default()
            .read_filters(&handle, Dialect::Hp58503, &mut log, started)
            .expect("no error, only an incomplete read");
        assert!(!complete);
        assert!(
            started.elapsed() < super::TIMEOUT,
            "asked the receiver with no time left"
        );
    }

    /// Whether a command is the reset-cause log's `name` command.
    fn is_reset(id: CommandId, scpi: &str) -> bool {
        let spelled = Dialect::Hp58503.spec(id).expect("listed").scpi;
        scpi.split_whitespace().next() == Some(spelled)
    }

    /// The reset-cause log's rows held, as generation, entry and message.
    fn reset_rows(daemon: &Daemon) -> Vec<(i64, i64, String)> {
        daemon.log.log_rows(LogTable::Reset).expect("the rows")
    }

    /// Make the reset-cause log due on the next pass, as a minute
    /// passing would.
    fn due_now(journal: &mut Journal) {
        journal.reset.due = None;
    }

    /// Counts each reset-cause log command sent, by its `CommandId`.
    fn counting_resets(
        sent: &Arc<Mutex<Vec<CommandId>>>,
    ) -> impl FnMut(&str, &Mutex<Receiver>) -> Line + Send + 'static + use<> {
        let sent = Arc::clone(sent);
        move |scpi, _| {
            for id in [
                CommandId::ResetLogCount,
                CommandId::ResetLogRead,
                CommandId::ResetLogClear,
            ] {
                if is_reset(id, scpi) {
                    sent.lock().expect("sent").push(id);
                }
            }
            Line::Deliver
        }
    }

    /// How many of `sent` are `id`.
    fn times(sent: &Arc<Mutex<Vec<CommandId>>>, id: CommandId) -> usize {
        sent.lock()
            .expect("sent")
            .iter()
            .filter(|&&s| s == id)
            .count()
    }

    /// What two warm restarts leave in a log holding only its marker.
    const CAUSES: [&str; 2] = [
        "Exception: p4th, vector C008, PC = 0001BDB6, SR = 0010, addr = 00700000",
        "Force crash from pforth, p4th",
    ];

    /// A receiver whose reset-cause log holds its marker and [`CAUSES`].
    fn restarted() -> Receiver {
        let mut simulated = Receiver::default();
        simulated.warm_restart(&CAUSES);
        simulated
    }

    /// The rows [`restarted`]'s reset-cause log is copied as: its
    /// marker is not the daemon's, so it is kept.
    fn reset_rows_of_restarted() -> Vec<(i64, i64, String)> {
        rows_of(0, 1, &["Log cleared", CAUSES[0], CAUSES[1]])
    }

    #[test]
    fn the_reset_cause_log_is_copied_once_a_minute_and_read_only_when_it_grew() {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let bench = bench(restarted(), counting_resets(&sent));
        let mut daemon = Daemon::on(&bench, "reset-copy");
        let mut journal = Journal::default();
        let attachment = AttachmentId::default().next();
        for _ in 0..3 {
            daemon.pass(&mut journal, &bench, attachment);
        }
        assert_eq!(reset_rows(&daemon), reset_rows_of_restarted());
        assert_eq!(times(&sent, CommandId::ResetLogCount), 1);
        let reads = times(&sent, CommandId::ResetLogRead);
        assert_eq!(reads, 3);

        // Due again, unchanged: the count and nothing else.
        due_now(&mut journal);
        daemon.pass(&mut journal, &bench, attachment);
        assert_eq!(times(&sent, CommandId::ResetLogCount), 2);
        assert_eq!(times(&sent, CommandId::ResetLogRead), reads);

        // A warm restart is copied once, at the next look.
        bench
            .receiver
            .lock()
            .expect("receiver")
            .warm_restart(&["Watchdog timeout: clk 1 gps    3 mon   52 pll 1 spl 1"]);
        daemon.pass(&mut journal, &bench, attachment);
        assert_eq!(reset_rows(&daemon), reset_rows_of_restarted());
        for _ in 0..2 {
            due_now(&mut journal);
            daemon.pass(&mut journal, &bench, attachment);
        }
        let mut expected = reset_rows_of_restarted();
        expected.extend(rows_of(
            0,
            4,
            &["Watchdog timeout: clk 1 gps    3 mon   52 pll 1 spl 1"],
        ));
        assert_eq!(reset_rows(&daemon), expected);
        assert_eq!(times(&sent, CommandId::ResetLogClear), 0);
        assert_eq!(
            bench.receiver.lock().expect("receiver").reset_log_entries(),
            4
        );
    }

    #[test]
    fn adopting_clears_the_reset_cause_log_after_each_committed_copy() {
        let scratch = Scratch::new("reset-adopt");
        let path = scratch.path().to_owned();
        // What the database held each time a clear went out.
        let held_at_clear = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&held_at_clear);
        let bench = bench(restarted(), move |scpi, _| {
            if is_reset(CommandId::ResetLogClear, scpi) {
                let held: i64 = rusqlite::Connection::open(&path)
                    .and_then(|conn| {
                        conn.query_row("SELECT COUNT(*) FROM receiver_reset_log", [], |row| {
                            row.get(0)
                        })
                    })
                    .expect("count the rows");
                seen.lock().expect("held").push(held);
            }
            Line::Deliver
        });
        let mut log = Log::open(scratch.path()).expect("open the database");
        log.note_receiver(&bench.identity)
            .expect("note the receiver");
        let mut daemon = Daemon {
            receiver: log.current_receiver().expect("a receiver"),
            log,
            _scratch: scratch,
        };
        let mut journal = Journal::default().adopting();
        let attachment = AttachmentId::default().next();
        daemon.pass(&mut journal, &bench, attachment);
        assert_eq!(*held_at_clear.lock().expect("held"), vec![3]);
        assert_eq!(
            bench
                .receiver
                .lock()
                .expect("receiver")
                .reset_log_messages(),
            vec!["Log cleared"]
        );
        // Only its own marker left: nothing stored, nothing cleared.
        due_now(&mut journal);
        daemon.pass(&mut journal, &bench, attachment);
        assert_eq!(held_at_clear.lock().expect("held").len(), 1);

        bench
            .receiver
            .lock()
            .expect("receiver")
            .warm_restart(&[CAUSES[1]]);
        due_now(&mut journal);
        daemon.pass(&mut journal, &bench, attachment);
        let mut expected = reset_rows_of_restarted();
        expected.extend(rows_of(1, 2, &[CAUSES[1]]));
        assert_eq!(reset_rows(&daemon), expected);
        assert_eq!(*held_at_clear.lock().expect("held"), vec![3, 4]);
        assert_eq!(
            bench
                .receiver
                .lock()
                .expect("receiver")
                .reset_log_messages(),
            vec!["Log cleared"]
        );
    }

    #[test]
    fn a_restart_between_the_copy_and_the_clear_is_copied_before_clearing() {
        let mut counted = 0usize;
        let bench = bench(restarted(), move |scpi, receiver| {
            if is_reset(CommandId::ResetLogCount, scpi) {
                counted += 1;
                // The second count of the first look is the one asked
                // just before the clear.
                if counted == 2 {
                    receiver
                        .lock()
                        .expect("receiver")
                        .warm_restart(&["Force crash"]);
                }
            }
            Line::Deliver
        });
        let mut daemon = Daemon::on(&bench, "reset-recount");
        let mut journal = Journal::default().adopting();
        let attachment = AttachmentId::default().next();
        daemon.pass(&mut journal, &bench, attachment);
        assert_eq!(
            bench.receiver.lock().expect("receiver").reset_log_entries(),
            4
        );
        due_now(&mut journal);
        daemon.pass(&mut journal, &bench, attachment);
        let mut expected = reset_rows_of_restarted();
        expected.extend(rows_of(0, 4, &["Force crash"]));
        assert_eq!(reset_rows(&daemon), expected);
        assert_eq!(
            bench
                .receiver
                .lock()
                .expect("receiver")
                .reset_log_messages(),
            vec!["Log cleared"]
        );
    }

    #[test]
    fn a_full_reset_cause_log_is_copied_and_said_to_be_full_without_adoption() {
        let mut simulated = Receiver::default();
        for n in 1..RESET_LOG_CAPACITY {
            simulated.warm_restart(&[&format!("Watchdog timeout {n}")]);
        }
        let sent = Arc::new(Mutex::new(Vec::new()));
        let bench = bench(simulated, counting_resets(&sent));
        let mut daemon = Daemon::on(&bench, "reset-full");
        let mut journal = Journal::default();
        let attachment = AttachmentId::default().next();
        while reset_rows(&daemon).len() < 32 {
            due_now(&mut journal);
            daemon.pass(&mut journal, &bench, attachment);
        }
        assert!(journal.reset.full_reported);
        assert_eq!(times(&sent, CommandId::ResetLogClear), 0);
        // Reported again on the next attachment, not on every look.
        due_now(&mut journal);
        daemon.pass(&mut journal, &bench, attachment);
        assert!(journal.reset.full_reported);
        daemon.pass(&mut journal, &bench, attachment.next());
        assert!(journal.reset.full_reported);
        assert_eq!(reset_rows(&daemon).len(), 32);
    }

    #[test]
    fn a_full_diagnostic_log_that_cannot_wrap_is_said_to_be_full_without_adoption() {
        let mut simulated = Receiver::z3801a();
        simulated.log_capacity = LOG_3543_CAPACITY;
        simulated.refill_log();
        let bench = bench(simulated, |_, _| Line::Deliver);
        let mut daemon = Daemon::on(&bench, "diagnostic-full");
        let mut journal = Journal::default();
        let attachment = AttachmentId::default().next();
        while daemon.rows().len() < 225 {
            daemon.pass(&mut journal, &bench, attachment);
        }
        assert!(journal.diagnostic.full_reported);
        assert!(!journal.diagnostic.wrap_reported);
        // Reported again on the next attachment.
        daemon.pass(&mut journal, &bench, attachment.next());
        assert!(journal.diagnostic.full_reported);
        assert_eq!(daemon.rows().len(), 225);
    }

    /// Whether a daemon not adopting, copying the whole of `simulated`'s
    /// log, says it is full, and whether it says it is overwriting.
    fn reported_full(simulated: Receiver, name: &str) -> (bool, bool) {
        let entries = usize::try_from(simulated.log_entries()).expect("entries");
        let bench = bench(simulated, |_, _| Line::Deliver);
        let mut daemon = Daemon::on(&bench, name);
        let mut journal = Journal::default();
        let attachment = AttachmentId::default().next();
        while daemon.rows().len() < entries {
            daemon.pass(&mut journal, &bench, attachment);
        }
        (
            journal.diagnostic.full_reported,
            journal.diagnostic.wrap_reported,
        )
    }

    #[test]
    fn a_full_diagnostic_log_on_a_model_without_the_setting_is_said_to_be_full() {
        assert_eq!(
            reported_full(Receiver::default(), "diagnostic-full-58503a"),
            (true, false)
        );
        let mut z3816a = Receiver::z3801a();
        z3816a.identity = "HEWLETT-PACKARD,Z3816A,0000A00000,4001-A".to_owned();
        assert_eq!(
            reported_full(z3816a, "diagnostic-full-z3816a"),
            (true, false)
        );
    }

    #[test]
    fn a_full_diagnostic_log_with_wrapping_off_is_said_to_be_full() {
        assert_eq!(
            reported_full(full(Some(false)), "diagnostic-full-wrap-off"),
            (true, false)
        );
    }

    #[test]
    fn a_3543_log_short_of_its_capacity_is_not_said_to_be_full() {
        let simulated = Receiver::z3801a();
        assert_eq!(simulated.log_entries(), LOG_WRAP_CAPACITY);
        assert_eq!(
            reported_full(simulated, "diagnostic-short-z3801a"),
            (false, false)
        );
    }

    #[test]
    fn a_reset_cause_log_cleared_behind_the_daemon_is_a_new_generation() {
        let bench = bench(Receiver::default(), |_, _| Line::Deliver);
        let mut daemon = Daemon::on(&bench, "reset-by-hand");
        let mut journal = Journal::default();
        let attachment = AttachmentId::default().next();
        daemon.pass(&mut journal, &bench, attachment);
        assert_eq!(reset_rows(&daemon), rows_of(0, 1, &["Log cleared"]));
        // Cleared and restarted since: entry 1 is a new marker, which the
        // count, grown, does not show on its own.
        {
            let mut receiver = bench.receiver.lock().expect("receiver");
            receiver.clear_reset_log();
            receiver.warm_restart(&[CAUSES[1]]);
        }
        due_now(&mut journal);
        daemon.pass(&mut journal, &bench, attachment);
        let mut expected = rows_of(0, 1, &["Log cleared"]);
        expected.extend(rows_of(1, 1, &["Log cleared", CAUSES[1]]));
        assert_eq!(reset_rows(&daemon), expected);
    }

    /// A bench whose first reset-cause log clear meets `fate`.
    fn first_reset_clear(fate: fn() -> Line) -> Bench {
        let mut sent = false;
        bench(restarted(), move |scpi, _| {
            if is_reset(CommandId::ResetLogClear, scpi) && !sent {
                sent = true;
                return fate();
            }
            Line::Deliver
        })
    }

    #[test]
    fn a_daemon_stopped_around_a_reset_cause_log_clear_loses_and_repeats_nothing() {
        for (fate, name) in [
            ((|| Line::Lose) as fn() -> Line, "reset-crash-before"),
            (|| Line::LoseReply, "reset-crash-after"),
        ] {
            let bench = first_reset_clear(fate);
            let mut daemon = Daemon::on(&bench, name);
            daemon.pass(
                &mut Journal::default().adopting(),
                &bench,
                AttachmentId::default().next(),
            );
            // A restart while the daemon was down.
            bench
                .receiver
                .lock()
                .expect("receiver")
                .warm_restart(&["Force crash"]);
            let mut journal = Journal::default().adopting();
            let attachment = AttachmentId::default().next().next();
            daemon.pass(&mut journal, &bench, attachment);
            due_now(&mut journal);
            daemon.pass(&mut journal, &bench, attachment);
            let rows = reset_rows(&daemon);
            assert_eq!(rows[..3], reset_rows_of_restarted()[..], "{name}");
            let crashes = rows.iter().filter(|(_, _, m)| m == "Force crash").count();
            assert_eq!(crashes, 1, "{name}: {rows:?}");
            assert!(
                rows.iter().filter(|(_, _, m)| m == "Log cleared").count() == 1,
                "{name}: the daemon's own marker was stored: {rows:?}"
            );
            assert_eq!(
                bench
                    .receiver
                    .lock()
                    .expect("receiver")
                    .reset_log_messages(),
                vec!["Log cleared"],
                "{name}"
            );
        }
    }

    #[test]
    fn a_log_the_table_does_not_ask_of_a_model_is_never_asked() {
        // No image lacks the reset-cause log, so a query the table does
        // not ask of a 58503A stands in for its count: the wrap setting.
        let asked = Arc::new(Mutex::new(0usize));
        let seen = Arc::clone(&asked);
        let bench = bench(Receiver::default(), move |_, _| {
            *seen.lock().expect("asked") += 1;
            Line::Deliver
        });
        let mut daemon = Daemon::on(&bench, "reset-unasked");
        let mut copy = super::LogCopy::new(super::LogSource {
            count: CommandId::LogWrap,
            ..super::RESET_LOG
        });
        copy.adopt = true;
        copy.copy(
            &bench.handle,
            bench.dialect,
            &mut daemon.log,
            daemon.receiver,
            std::time::Instant::now() + super::PASS_BUDGET,
            &bench.identity,
        )
        .expect("nothing to fail");
        assert_eq!(*asked.lock().expect("asked"), 0);
        assert!(reset_rows(&daemon).is_empty());
    }

    #[test]
    fn the_gps_engine_is_asked_only_of_a_model_the_table_asks_it_of() {
        let engine = Dialect::Z3801
            .spec(CommandId::GpsEngineIdentity)
            .expect("the engine query")
            .scpi;
        let mut z3809a = Receiver::z3801a();
        z3809a.identity = "HEWLETT-PACKARD,Z3809A,PROTO#3,ITAL_R_06-A".to_owned();
        // The Z3809A prototype's tree lacks it, and the Z3817A's list,
        // which binds, leaves it out.
        for (simulated, expected) in [
            (Receiver::z3801a(), 1),
            (z3809a, 0),
            (Receiver::z3817a(), 0),
        ] {
            let asked = Arc::new(Mutex::new(0usize));
            let seen = Arc::clone(&asked);
            let bench = bench(simulated, move |scpi, _| {
                if scpi == engine {
                    *seen.lock().expect("asked") += 1;
                }
                Line::Deliver
            });
            let mut daemon = Daemon::on(&bench, "engine-unasked");
            let _ = super::read_engine(
                &bench.handle,
                bench.dialect,
                &mut daemon.log,
                &bench.identity,
            );
            assert_eq!(
                *asked.lock().expect("asked"),
                expected,
                "{}",
                bench.identity
            );
        }
    }
}
