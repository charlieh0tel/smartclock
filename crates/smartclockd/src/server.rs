//! What the daemon answers on its socket, and what it permits.  The
//! serving itself -- clients, request lines, the socket's mode -- is
//! `smartclock::server`'s.
//!
//! Authorization is socket permissions and nothing else: systemd's
//! `RuntimeDirectory` and its mode decide who can open the socket, and
//! anyone who can may issue whatever the configuration allows.  On a
//! single-operator machine that is the whole of it -- no peer
//! credentials, no tokens.  The cost is that the daemon cannot tell two
//! clients apart, so the audit trail records what was done but not by
//! whom.

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::sync::mpsc::RecvTimeoutError;
use std::thread;
use std::time::Duration;

use jiff::Timestamp;
use serde::Serialize;
use smartclock::command::Class;
use smartclock::command::CommandId;
use smartclock::command::Dialect;
use smartclock::command::Spec;
use smartclock::parse;
use smartclock::protocol::CHECKS_RECEIVER_SERIAL;
use smartclock::protocol::CLEARS_ALARM;
use smartclock::protocol::Message;
use smartclock::protocol::Op;
use smartclock::scpi::check_argument;
use smartclock::scpi::lookup;
use smartclock::server::Held;
use smartclock::server::Service;
use smartclock::server::Writer;
use smartclock::server::write_line;
use smartclock::session::OUTLASTS_EXCHANGE;
use smartclock::session::outlasts_exchange;
use smartclock::task::AttachmentId;
use smartclock::task::Cadence;
use smartclock::task::Handle;
use smartclock::wire::Reading;

use crate::inbox;
use crate::inbox::Fact;
use crate::inbox::Filed;
use crate::inbox::LogInbox;
use crate::inbox::Note;

/// How often a client's push thread wakes, with no snapshot to send,
/// to see whether its client has gone.
///
/// The thread holds the client's slot, and it used to sleep until the
/// next snapshot.  With the receiver's link down there is no next
/// snapshot, so every client that came and went during an outage kept
/// its slot, and the web view's once-a-second connections filled all
/// sixteen within seconds -- refusing the command line at exactly the
/// moment it was wanted.
const HANGUP_CHECK: Duration = Duration::from_secs(1);

/// What a client is permitted to do.
///
/// Set once from the command line and never from the socket.  A daemon
/// started without a flag cannot be talked into the commands it gates,
/// which is the point: enabling one is a deliberate act outside the
/// client, and it survives any amount of fat-fingering at the socket.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Policy {
    /// Allow commands the table marks `control`.
    pub(crate) control: bool,
    /// Pass every command through to the receiver unchecked.  A mode,
    /// not a permission: it is looked at before any class is.
    pub(crate) raw: bool,
}

impl Policy {
    /// Whether a class of command is sent without raw.
    fn allows(self, class: Class) -> bool {
        match class {
            Class::Query => true,
            Class::Control => self.control,
            Class::Dangerous => false,
        }
    }

    /// Why the daemon refuses a class, as the end of a sentence about
    /// the daemon.
    fn refusal(class: Class) -> &'static str {
        match class {
            Class::Query => "allows it",
            Class::Control => "was started without --allow-control",
            Class::Dangerous => {
                "refuses it: reachable only through --allow-raw passthrough or direct mode"
            }
        }
    }
}

/// What the daemon tells a client about itself, shared so a reconnect
/// can replace it.
///
/// Frozen at the first connection, this went stale in the way that
/// matters: the task polls the newly opened device with its own
/// dialect while the socket kept classifying client commands against
/// the first one.  Repoint a ser2net endpoint, or swap a 58503A for a
/// Z3801A on the same by-id path, and the gate reads the wrong command
/// table.
pub(crate) type SharedInfo = Arc<Mutex<Info>>;

/// Take a lock, poisoned or not.
///
/// A poisoned `Info` means some thread panicked while holding it, not
/// that the contents are wrong -- it is a receiver's identity and a set
/// of flags, all written whole.  Refusing to serve because of it would
/// turn one panicked client thread into a daemon that answers nobody.
pub(crate) fn lock_or_poisoned<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// What the daemon tells a client about itself.
#[derive(Debug, Clone)]
pub(crate) struct Info {
    /// The receiver's identity string.
    pub identity: String,
    /// The port, or `tcp://` address, the receiver is on, as the daemon
    /// was given it, so a client listing ports knows which this daemon
    /// holds.
    pub device: String,
    /// Which command tree is in use.
    pub dialect: Dialect,
    /// Where the snapshot log lives, so a client can open it read-only.
    pub database: String,
    /// What clients may do.
    pub policy: Policy,
    /// How often each tier is polled.  A client showing the age of a
    /// field needs these to know what counts as late; the defaults are
    /// only defaults.
    pub cadence: Cadence,
    /// Where to record commands that were not scheduled polls.
    pub inbox: LogInbox,
}

/// The receiver daemon, as its socket's clients see it.
pub(crate) struct Daemon {
    /// The device task.
    pub(crate) handle: Handle,
    /// What to tell clients about the receiver and the policy.
    pub(crate) info: SharedInfo,
}

impl Service for Daemon {
    type Op = Op;

    /// A copy of the shared state, taken and released before the
    /// request runs.  A request can wait on the receiver for up to the
    /// request timeout, and holding the lock meanwhile queued every
    /// other client behind it -- and the reconnect path, which records
    /// the new receiver here before it starts the task that would
    /// answer the waiting request.  Taken per request rather than per
    /// connection, so a reconnect to a different receiver takes effect
    /// for the next command.  The attachment is read first: a reconnect
    /// records its receiver before it moves the attachment on, so a
    /// command checked against one receiver is never sent to the next.
    fn answer(&self, id: String, op: Op) -> Message {
        let attachment = self.handle.attachment();
        let current = lock_or_poisoned(&self.info).clone();
        handle_request(id, op, &self.handle, &current, attachment)
    }

    /// Snapshots are pushed from a thread of their own, so a client
    /// slow to read cannot hold up its own requests.  It is the thread
    /// that holds resources -- a subscription, a socket, a thread -- so
    /// it holds the client's place.  Counting the request thread
    /// instead let a client half-close its sending side, end its
    /// requests, release its place, and leave the push thread running;
    /// repeating that accumulated subscriptions and threads without
    /// limit while the cap was never reached.
    fn connected(
        &self,
        writer: &Writer,
        serving: &Arc<AtomicBool>,
        held: Held,
    ) -> std::io::Result<Option<Held>> {
        // A client gets the current state immediately, so it can render
        // before the next poll rather than showing an empty screen.
        if let Some(snapshot) = self.handle.latest() {
            write_line(writer, &Message::event(&snapshot))?;
        }
        let updates = self.handle.subscribe();
        let pusher = Arc::clone(writer);
        let serving = Arc::clone(serving);
        thread::Builder::new()
            .name("smartclockd-push".to_owned())
            .spawn(move || {
                // Released when this thread ends, and the socket shut
                // with it, so the request thread's read returns rather
                // than waiting on a client nobody serves.
                let _held = held;
                loop {
                    // It notices the client has gone on its next
                    // snapshot or within `HANGUP_CHECK`.
                    let next = updates.recv_timeout(HANGUP_CHECK);
                    if !serving.load(Ordering::Relaxed) {
                        return;
                    }
                    match next {
                        Ok(snapshot) => {
                            if write_line(&pusher, &Message::event(&snapshot)).is_err() {
                                return;
                            }
                        }
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
            })?;
        Ok(None)
    }
}

fn handle_request(
    id: String,
    op: Op,
    handle: &Handle,
    info: &Info,
    attachment: AttachmentId,
) -> Message {
    if let Op::Query {
        receiver_serial: Some(serial),
        ..
    }
    | Op::Note {
        receiver_serial: Some(serial),
        ..
    }
    | Op::Fact {
        receiver_serial: Some(serial),
        ..
    }
    | Op::ClearErrors {
        receiver_serial: Some(serial),
    }
    | Op::ClearAlarm {
        receiver_serial: Some(serial),
    } = &op
        && let Some(why) = wrong_receiver(&info.identity, serial)
    {
        return Message::err(id, why);
    }
    match op {
        Op::Latest => match handle.latest() {
            Some(snapshot) => match serde_json::to_value(Reading::from(&snapshot)) {
                Ok(value) => Message::ok(id, value),
                Err(e) => Message::err(id, e),
            },
            None => Message::err(id, "nothing has been polled yet"),
        },
        Op::Info => Message::ok(
            id,
            serde_json::json!({
                "version": smartclock::VERSION,
                "identity": info.identity,
                "device": info.device,
                "dialect": info.dialect.name(),
                "database": info.database,
                "allow_control": info.policy.control,
                "allow_raw": info.policy.raw,
                "cadence_fast": info.cadence.fast.as_secs_f64(),
                "cadence_medium": info.cadence.medium.as_secs_f64(),
                "cadence_slow": info.cadence.slow.as_secs_f64(),
                CHECKS_RECEIVER_SERIAL: true,
                CLEARS_ALARM: true,
            }),
        ),
        // The screen itself, not the latest snapshot: the screen is
        // not kept there, and a snapshot read back afterwards could be
        // a later poll's with no screen in it.
        Op::Status => match handle.status() {
            Ok(screen) => Message::ok(id, serde_json::json!({ "screen": screen })),
            Err(e) => Message::err(id, e),
        },
        Op::Query { scpi, .. } => send(id, &scpi, handle, info, attachment),
        Op::Note { text, at, .. } => {
            let text = text.trim();
            if text.is_empty() {
                return Message::err(id, "a note needs some text");
            }
            written(id, info, |receiver| {
                info.inbox.note(Note {
                    at: at.unwrap_or_else(Timestamp::now),
                    receiver,
                    text: text.to_owned(),
                })
            })
        }
        Op::Fact {
            key, value, since, ..
        } => {
            let (key, value) = (key.trim(), value.trim());
            if key.is_empty() || key.contains(char::is_whitespace) {
                return Message::err(id, "a fact's key is one word, such as ocxo.serial");
            }
            if value.is_empty() {
                return Message::err(id, "a fact needs a value");
            }
            written(id, info, |receiver| {
                info.inbox.fact(Fact {
                    since: since.unwrap_or_else(Timestamp::now),
                    receiver,
                    key: key.to_owned(),
                    value: value.to_owned(),
                })
            })
        }
        // Not gated as the query is: the daemon reads the queue empty
        // on its own every journal pass, and this only does so now,
        // through the same reading and recording.
        Op::ClearErrors { .. } => {
            if info.identity.is_empty() {
                return Message::err(
                    id,
                    "no receiver has answered yet, so there is no error queue to read",
                );
            }
            encoded(id, info.inbox.clear_errors(info.identity.clone()))
        }
        Op::ClearAlarm { .. } => {
            if !(info.policy.raw || info.policy.allows(Class::Control)) {
                return Message::err(
                    id,
                    format!(
                        "clear-alarm is {:?}; this daemon {}; nothing was sent",
                        Class::Control,
                        Policy::refusal(Class::Control)
                    ),
                );
            }
            if info.identity.is_empty() {
                return Message::err(
                    id,
                    "no receiver has answered yet, so there is no alarm to clear",
                );
            }
            let done = info.inbox.clear_alarm(info.identity.clone());
            handle.refresh();
            encoded(id, done)
        }
    }
}

/// The reply carrying what the log thread made of a request.
fn encoded<T: Serialize>(id: String, done: Result<T, String>) -> Message {
    match done.and_then(|value| serde_json::to_value(value).map_err(|e| e.to_string())) {
        Ok(value) => Message::ok(id, value),
        Err(why) => Message::err(id, why),
    }
}

/// Why a request for the receiver with `serial` is refused by a daemon
/// attached to `identity`, or `None` if it is that receiver.
fn wrong_receiver(identity: &str, serial: &str) -> Option<String> {
    match parse::identity(identity) {
        Ok(found) if found.has_serial(serial) => None,
        Ok(found) => Some(format!(
            "this daemon's receiver is {} serial {:?}, not serial {:?}; nothing was sent or written",
            found.model, found.serial, serial
        )),
        Err(_) => Some(format!(
            "this daemon has no receiver identified as serial {serial:?}; nothing was sent or written"
        )),
    }
}

/// Write something for the attached receiver through the log thread,
/// answering with the unit it was filed under and whether it is written
/// yet or only queued.
fn written(
    id: String,
    info: &Info,
    write: impl FnOnce(String) -> std::result::Result<Filed, String>,
) -> Message {
    if info.identity.is_empty() {
        return Message::err(
            id,
            "no receiver has answered yet, so there is no log to write",
        );
    }
    match write(info.identity.clone()) {
        Ok(filed) => Message::ok(
            id,
            serde_json::json!({
                "receiver": info.identity,
                "written": filed == Filed::Written,
            }),
        ),
        Err(why) => Message::err(id, why),
    }
}

/// Run a client's command: passed through under raw, gated otherwise.
///
/// Under raw the daemon is a passthrough.  The client's string goes to
/// the receiver as given, unchecked and unrespelled; the table is
/// consulted only to label the audit row, decide the refresh and
/// refuse what [`fits_one_exchange`] refuses.  Without raw, [`gate`]
/// decides.  [`well_formed`] runs for everyone.
fn send(id: String, scpi: &str, handle: &Handle, info: &Info, attachment: AttachmentId) -> Message {
    let scpi = scpi.trim();
    let (to_send, class) = match admit(scpi, info) {
        Ok(admitted) => admitted,
        Err(why) => return Message::err(id, why),
    };

    let outcome = handle.request_under(to_send.as_str(), attachment);
    info.inbox
        .audit(&to_send, class, &inbox::outcome(&outcome), &info.identity);

    // A command that changed something should not wait up to a minute
    // to show in the snapshots.
    let changes = class.map_or_else(|| !bare_query(scpi), |class| class != Class::Query);
    if changes && outcome.is_ok() {
        handle.refresh();
    }

    match outcome {
        Ok(reply) => Message::ok(id, serde_json::json!({ "lines": reply.lines })),
        Err(e) => Message::err(id, e),
    }
}

/// What [`send`] sends for a client's trimmed command and the class
/// labeling its audit row, or why nothing is sent.
fn admit(scpi: &str, info: &Info) -> Result<(String, Option<Class>), String> {
    well_formed(scpi)?;
    if info.policy.raw {
        passthrough(scpi, info.dialect)
    } else {
        gate(scpi, info).map(|(to_send, class)| (to_send, Some(class)))
    }
}

/// What raw sends, the client's string as given, and the class that
/// labels its audit row.
///
/// One check survives raw: a command the table lists whose answer
/// [`fits_one_exchange`] refuses is refused here too, alone or as any
/// part of a chain, and spelled with a keyword's suffix of 1 as the
/// firmware also takes it ([`without_suffix_one`]).  Raw is for
/// commands the table lacks, and the outage is the same either way.
/// A spelling the table does not know passes, though the firmware may
/// read it as a listed command: a header may leave out a default
/// keyword, so `:DIAG:LOG:ALL?` is the full log read.
fn passthrough(scpi: &str, dialect: Dialect) -> Result<(String, Option<Class>), String> {
    for part in chained(scpi) {
        for reading in [Some(part.clone()), without_suffix_one(&part)]
            .into_iter()
            .flatten()
        {
            if let Some(spec) = lookup(dialect, &reading) {
                fits_one_exchange(spec, dialect)?;
            }
        }
    }
    Ok((scpi.to_owned(), label(scpi, dialect).map(|spec| spec.class)))
}

/// Each command a raw string may send, spelled from the root, so the
/// table can be asked about every part of a chain.
///
/// Parts split at each `;` outside a quoted string.  A part with no
/// leading `:` continues the path of the subsystem command before it,
/// that command's header less its last keyword (097-59551-02 B-9:
/// `:GPS:INIT:DATE 1994,7,4;TIME 12,34,56` sends `:GPS:INIT:TIME`).
/// The manual does not say whether a common command between them moves
/// that path, so a part after one is read both ways; either reading
/// being refused refuses the chain.
fn chained(scpi: &str) -> Vec<String> {
    let mut readings = Vec::new();
    // The path a relative part continues, once a subsystem command has
    // set one.
    let mut path: Option<String> = None;
    let mut after_common = false;
    for part in split_unquoted(scpi) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if part.starts_with('*') {
            after_common = true;
            readings.push(part.to_owned());
            continue;
        }
        let resolved = match &path {
            Some(path) if !part.starts_with(':') => {
                if after_common {
                    readings.push(part.to_owned());
                }
                format!("{path}:{part}")
            }
            _ => part.to_owned(),
        };
        let header = resolved
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .trim_end_matches('?');
        path = header.rsplit_once(':').map(|(path, _)| path.to_owned());
        after_common = false;
        readings.push(resolved);
    }
    readings
}

/// `command` with each header keyword's numeric suffix of 1 taken off,
/// or `None` when no keyword has one.
///
/// The firmware reads a keyword it cannot find, and whose trailing
/// decimal digits have the value 1 -- `1`, `01`, `001` -- as the
/// keyword without them, so `:DIAG1:LOG:READ:ALL?` is the full log
/// read; any other suffix fails the lookup unless the node is numbered
/// (`third_party/firmware/rewritten/common/scpi_tree.h`,
/// `scpi_tree_node_find_numbered`, which `scpi_tree_header_step` and
/// `scpi_tree_header_resolve` call for every keyword).  Only the
/// gate's bulk check reads this; the table's lookup still asks a
/// suffix to match, so no other caller takes these spellings.
fn without_suffix_one(command: &str) -> Option<String> {
    let (header, rest) = command
        .split_once(char::is_whitespace)
        .map_or((command, None), |(header, rest)| (header, Some(rest)));
    let query = if header.ends_with('?') { "?" } else { "" };
    let mut stripped = false;
    let keywords: Vec<&str> = header
        .trim_end_matches('?')
        .split(':')
        .map(|keyword| {
            let letters = keyword.trim_end_matches(|c: char| c.is_ascii_digit());
            let suffix = &keyword[letters.len()..];
            if !letters.is_empty() && suffix.trim_start_matches('0') == "1" {
                stripped = true;
                letters
            } else {
                keyword
            }
        })
        .collect();
    stripped.then(|| {
        let header = format!("{}{query}", keywords.join(":"));
        rest.map_or_else(|| header.clone(), |rest| format!("{header} {rest}"))
    })
}

/// `scpi` split at each `;` outside a string quoted with `"` or `'`.
/// A doubled quote inside a string, its escape, closes and reopens it.
fn split_unquoted(scpi: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut quote: Option<char> = None;
    let mut start = 0;
    for (at, c) in scpi.char_indices() {
        match (quote, c) {
            (Some(open), _) if c == open => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, ';') => {
                parts.push(&scpi[start..at]);
                start = at + 1;
            }
            (None, _) => {}
        }
    }
    parts.push(&scpi[start..]);
    parts
}

/// The table's entry for a command passed through under raw, for its
/// audit row and refresh alone, or `None` for one the table does not
/// know.  A chain is one of those: it is not its
/// first header with the rest as an argument.
fn label(scpi: &str, dialect: Dialect) -> Option<&'static Spec> {
    if scpi.contains(';') {
        return None;
    }
    classify(scpi, dialect).map(|(spec, _)| spec)
}

/// Refuse a query whose answer [`outlasts_exchange`].
///
/// Sent, it would time out mid-answer, the drain after it would time
/// out with the receiver still sending, and the daemon would drop and
/// reopen its port: an outage in the log with no cause.  Nothing is
/// sent, so nothing is audited and the session needs no resync.
fn fits_one_exchange(spec: &Spec, dialect: Dialect) -> Result<(), String> {
    if !outlasts_exchange(spec) {
        return Ok(());
    }
    let instead = one_entry_read(spec.id)
        .and_then(|read| dialect.spec(read))
        .map_or_else(String::new, |read| {
            format!(
                "; read the log an entry at a time with {} <entry>",
                read.scpi
            )
        });
    Err(format!(
        "{} refused: {OUTLASTS_EXCHANGE}, and waiting it out would cost the daemon its link{instead}",
        spec.scpi
    ))
}

/// The query that reads one entry of the log a bulk read reads whole.
fn one_entry_read(bulk: CommandId) -> Option<CommandId> {
    match bulk {
        CommandId::LogReadAll => Some(CommandId::LogRead),
        CommandId::ResetLogReadAll => Some(CommandId::ResetLogRead),
        _ => None,
    }
}

/// Classify, respell, check and permit a command, without raw; return
/// what to send and its class.
///
/// The gate is the command table, not a list kept here, so a command
/// reclassified there is reclassified for clients too.  A spelling the
/// table does not know is refused, since an unknown command could be
/// anything.
fn gate(scpi: &str, info: &Info) -> Result<(String, Class), String> {
    one_command(scpi)?;
    let Some((spec, to_send)) = classify(scpi, info.dialect) else {
        return Err(format!(
            "{scpi} is not a command this dialect knows, and --allow-raw is off"
        ));
    };
    fits_one_exchange(spec, info.dialect)?;
    check_argument(scpi, spec).map_err(|refused| refused.to_string())?;
    if !info.policy.allows(spec.class) {
        return Err(format!(
            "{scpi} is {:?}; this daemon {}",
            spec.class,
            Policy::refusal(spec.class)
        ));
    }
    Ok((to_send, spec.class))
}

/// Whether a command the table does not know reads as a query that
/// changes nothing: a header ending in `?`, with no argument and no
/// chain.
///
/// Decides only whether a command refreshes the snapshots: a read the
/// table lacks should not cost a re-poll of every tier.  It plays no
/// part in what is permitted or audited.
fn bare_query(scpi: &str) -> bool {
    scpi.ends_with('?') && !scpi.contains(|c: char| c.is_whitespace() || c == ';')
}

/// The most characters the receiver reads as one message.
///
/// The console asks for a line into a 256-byte buffer, room for 255
/// (`console_port_read`, `sizeof scpi_input_line - 1`), and the line
/// reader keeps one fewer (`duart_gets`, `length - 1`), so the 255th
/// character on is read as the next message, from the root: past the
/// gate as a command of its own.  The same buffer in every image
/// (`third_party/firmware/rewritten/58503a-3704/scpi_port.c`, `duart.h`).
const MESSAGE_MOST: usize = 254;

/// The longest command the daemon sends.
///
/// One short of [`MESSAGE_MOST`], so the terminator is read with the
/// command.  A command of exactly [`MESSAGE_MOST`] fills the read, and
/// its terminator then ends an empty message of its own, which earns a
/// second prompt the session would take as the next reply's end.
const COMMAND_MOST: usize = MESSAGE_MOST - 1;

/// Refuse anything that is not one line of ASCII, or longer than the
/// receiver reads as one message.
///
/// An embedded newline reaches the receiver as a second command even on
/// firmware that does not chain, and desynchronizes the session, since
/// the reply to the second command is left in the buffer for whatever
/// asks next.
fn well_formed(scpi: &str) -> Result<(), String> {
    if scpi.is_empty() {
        return Err("an empty command".to_owned());
    }
    if !scpi.is_ascii() {
        return Err(format!("{scpi} is not ASCII"));
    }
    if scpi.len() > COMMAND_MOST {
        return Err(format!(
            "a command of {} characters is longer than the {COMMAND_MOST} the \
             receiver reads as one message with its terminator; it would run \
             the rest as another",
            scpi.len()
        ));
    }
    if let Some(bad) = scpi.chars().find(|c| c.is_control()) {
        return Err(format!(
            "{scpi:?} contains a control character ({:#04x}); \
             a command is one line",
            bad as u32
        ));
    }
    Ok(())
}

/// Refuse anything that could carry a second command.
///
/// The class of a command with an argument comes from its header, and
/// the argument is concatenated in and written to the receiver
/// verbatim.  SCPI chains program message units with `;`, and the
/// transport appends only a terminator, so without this check a
/// permitted header smuggles anything after it:
/// `:SYSTem:STATus? ;:SYSTem:COMMunicate:SERial1:BAUD 1200` classified
/// as a query and ran on a daemon started with no flags at all,
/// stranding the link across power cycles.
///
/// So arguments are whitelisted rather than filtered.  Everything this
/// receiver takes is a number, a bare word, a comma-separated list or a
/// quoted string; a colon or a semicolon in an argument is not a
/// legitimate value, it is a second command.
///
/// Not run under raw, which sends what it is given.
fn one_command(scpi: &str) -> Result<(), String> {
    if scpi.contains(';') {
        return Err(format!(
            "{scpi} chains commands with ';', which would carry a second \
             command past the class check"
        ));
    }
    // The header may hold anything the table spells; only the argument
    // is restricted, and only to what a value can look like.
    if let Some((_, argument)) = scpi.split_once(char::is_whitespace) {
        const ALLOWED: [char; 7] = [' ', ',', '.', '+', '-', '"', '_'];
        if let Some(bad) = argument
            .chars()
            .find(|c| !c.is_ascii_alphanumeric() && !ALLOWED.contains(c))
        {
            return Err(format!(
                "{bad:?} is not allowed in an argument; values are numbers, \
                 words, lists and quoted strings"
            ));
        }
    }
    Ok(())
}

/// Find a command in the table and return its class and the string to
/// send.
///
/// Matching cannot be on the whole string.  Some entries carry their
/// argument, such as `:GPS:POSition:SURVey:STATe ONCE`, while others
/// take one the caller supplies, and an exact comparison made every
/// command with an argument unreachable: the table holds
/// `:GPS:SATellite:TRACking:EMANgle` while a client sends it followed
/// by a number.
///
/// So an entry carrying its argument is tried first, then the part
/// before the first space as a header with the rest as its argument
/// (`smartclock::scpi::lookup`).  Each keyword may be short, long or
/// between, as the receiver takes it, and the table's spelling is what
/// gets sent, so a client may use any casing and any form.
fn classify(scpi: &str, dialect: Dialect) -> Option<(&'static Spec, String)> {
    let spec = lookup(dialect, scpi)?;
    let argument = scpi
        .split_once(char::is_whitespace)
        .map_or("", |(_, argument)| argument.trim());
    if argument.is_empty() || spec.scpi.contains(char::is_whitespace) {
        Some((spec, spec.scpi.to_owned()))
    } else {
        Some((spec, format!("{} {argument}", spec.scpi)))
    }
}

#[cfg(test)]
mod tests {
    use super::COMMAND_MOST;
    use super::Info;
    use super::MESSAGE_MOST;
    use super::Policy;
    use super::admit;
    use super::classify;
    use super::gate;
    use super::one_command;
    use super::passthrough;
    use super::well_formed;
    use crate::inbox::LogInbox;
    use smartclock::command::Argument;
    use smartclock::command::Class;
    use smartclock::command::CommandId;
    use smartclock::command::Dialect;
    use smartclock::session::OUTLASTS_EXCHANGE;
    use smartclock::session::outlasts_exchange;
    use smartclock::task::Cadence;
    use std::sync::mpsc::channel;

    const HP: Dialect = Dialect::Hp58503;

    /// What [`gate`] reads of a daemon on `dialect` under `policy`.
    fn info(dialect: Dialect, policy: Policy) -> Info {
        Info {
            identity: String::new(),
            device: String::new(),
            dialect,
            database: String::new(),
            policy,
            inbox: LogInbox::new(channel().0),
            cadence: Cadence::default(),
        }
    }

    /// Whether `result` is the refusal of a query whose answer
    /// outlasts one exchange.
    fn too_long<T>(result: &Result<T, String>) -> bool {
        result
            .as_ref()
            .is_err_and(|why| why.contains(OUTLASTS_EXCHANGE))
    }

    #[test]
    fn a_bulk_query_is_refused_with_or_without_raw() {
        let control = Policy {
            control: true,
            ..Policy::default()
        };
        let read = HP.spec(CommandId::LogRead).expect("listed").scpi;
        for scpi in [":DIAGnostic:LOG:READ:ALL?", ":diag:log:read:all?"] {
            for policy in [Policy::default(), control] {
                let refused = gate(scpi, &info(HP, policy)).expect_err(scpi);
                assert!(
                    refused.contains(":DIAGnostic:LOG:READ:ALL?")
                        && refused.contains(OUTLASTS_EXCHANGE)
                        && refused.contains(&format!("{read} <entry>")),
                    "{refused}"
                );
            }
            let raw = passthrough(scpi, HP).expect_err(scpi);
            assert!(raw.contains(OUTLASTS_EXCHANGE), "{raw}");
        }
        // Raw still passes what the table does not list.
        assert!(passthrough(":SOME:UNKNOWN:THING?", HP).is_ok());
    }

    #[test]
    fn the_reset_cause_log_reads_pass_a_default_daemon_and_its_bulk_read_does_not() {
        for dialect in [HP, Dialect::Z3801] {
            let info = info(dialect, Policy::default());
            for scpi in [
                ":DIAGnostic:SLOG:COUNt?",
                ":DIAG:SLOG:READ? 32",
                ":DIAGnostic:SLOG?",
            ] {
                let (_, class) = gate(scpi, &info).expect(scpi);
                assert_eq!(class, Class::Query, "{scpi}");
            }
            assert!(gate(":DIAG:SLOG:READ? 33", &info).is_err());
            let refused = gate(":DIAG:SLOG:CLE", &info).expect_err("the clear");
            assert!(refused.contains("Control"), "{refused}");
            let read = dialect.spec(CommandId::ResetLogRead).expect("listed").scpi;
            let refused = gate(":DIAGnostic:SLOG:READ:ALL?", &info).expect_err("bulk");
            assert!(
                refused.contains(OUTLASTS_EXCHANGE) && refused.contains(&format!("{read} <entry>")),
                "{refused}"
            );
            assert!(too_long(&passthrough(":DIAG:SLOG:READ:ALL?", dialect)));
        }
    }

    #[test]
    fn a_raw_chain_with_a_bulk_part_is_refused_wherever_it_sits() {
        for chain in [
            ":DIAG:LOG:READ:ALL?;*IDN?",
            // The first part starts at the root, colon or not.
            "DIAG:LOG:READ:ALL?;*IDN?",
            "*IDN?;:DIAG:LOG:READ:ALL?",
            "*IDN?; :diag:log:read:all? ;:SYST:STAT?",
            // The path the part inherits from the command before it.
            ":DIAG:LOG:COUNT?;READ:ALL?",
            ":DIAGnostic:LOG:COUNt?;*CLS;READ:ALL?",
        ] {
            let refused = passthrough(chain, HP).expect_err(chain);
            assert!(
                refused.starts_with(":DIAGnostic:LOG:READ:ALL? refused: ")
                    && refused.contains(OUTLASTS_EXCHANGE),
                "{chain}: {refused}"
            );
            assert_eq!(
                Err(refused),
                passthrough(":DIAGnostic:LOG:READ:ALL?", HP),
                "{chain}: not the single command's text"
            );
        }
    }

    /// A daemon's state with or without raw.
    fn raw(raw: bool) -> Info {
        info(
            HP,
            Policy {
                raw,
                ..Policy::default()
            },
        )
    }

    /// The firmware's suffix-of-1 spellings of the full log read.
    const SUFFIXED: [&str; 3] = [
        ":DIAG1:LOG:READ:ALL?",
        ":DIAG:LOG:READ:ALL1?",
        "DIAG:LOG01:READ:ALL?",
    ];

    /// Commands the receiver reads as more than one message, the last
    /// starting the full log read.
    fn overlong() -> [String; 3] {
        let open = ":PTIM:TZON \"";
        [
            format!("*IDN?{}:DIAG:LOG:READ:ALL?", " ".repeat(249)),
            format!(":SYST:ERR?{};DIAG:LOG:READ:ALL?", " ".repeat(243)),
            format!(
                "{open}{}:DIAG:LOG:READ:ALL?;\"",
                "x".repeat(MESSAGE_MOST - open.len())
            ),
        ]
    }

    #[test]
    fn a_suffix_of_one_does_not_hide_a_bulk_query_from_raw() {
        for scpi in SUFFIXED {
            for sent in [
                scpi.to_owned(),
                format!("*IDN?;{scpi}"),
                format!("{scpi};*IDN?"),
            ] {
                let refused = passthrough(&sent, HP).expect_err(&sent);
                assert!(refused.contains(OUTLASTS_EXCHANGE), "{sent}: {refused}");
            }
        }
        // Inherited from a suffixed path, and suffixed in the part.
        for chain in [
            ":DIAG:LOG01:COUN?;READ:ALL?",
            ":DIAG:LOG:COUN?;READ:ALL001?",
        ] {
            assert!(too_long(&passthrough(chain, HP)), "{chain}");
        }
    }

    #[test]
    fn a_suffix_other_than_one_passes_raw_and_none_passes_the_gate() {
        // The firmware fails these lookups, so they are not the bulk
        // read, and raw passes them as it passes any unknown command.
        for scpi in [
            ":DIAG2:LOG:READ:ALL?",
            ":DIAG:LOG:READ:ALL0?",
            ":DIAG:LOG:READ:ALL10?",
            ":DIAG:LOG:READ:ALL11?",
        ] {
            assert_eq!(passthrough(scpi, HP), Ok((scpi.to_owned(), None)));
        }
        // The gate still takes only the table's spellings.
        for scpi in [":DIAG1:LOG:COUN?", ":DIAG:LOG:COUN1?"] {
            let refused = gate(scpi, &raw(false)).expect_err(scpi);
            assert!(refused.contains("not a command"), "{refused}");
        }
        assert!(gate(":DIAG:LOG:COUN?", &raw(false)).is_ok());
    }

    #[test]
    fn a_command_longer_than_one_message_is_refused_raw_or_not() {
        for raw_mode in [true, false] {
            for scpi in overlong() {
                let refused = admit(&scpi, &raw(raw_mode)).expect_err(&scpi);
                assert!(
                    refused.contains(&format!("{COMMAND_MOST}")),
                    "{raw_mode} {refused}"
                );
            }
        }
        let unknown = ":SOME:UNKNOWN:THING ";
        let at_most = format!("{unknown}{}", "x".repeat(COMMAND_MOST - unknown.len()));
        assert!(admit(&at_most, &raw(true)).is_ok());
        assert!(admit(&format!("{at_most}x"), &raw(true)).is_err());
        let position = ":GPS:POSition";
        let control = Policy {
            control: true,
            ..Policy::default()
        };
        let at_most = format!(
            "{position}{}N",
            " ".repeat(COMMAND_MOST - position.len() - 1)
        );
        assert!(admit(&at_most, &info(HP, control)).is_ok());
        assert!(admit(&format!("{at_most}x"), &info(HP, control)).is_err());
    }

    #[test]
    fn a_daemon_without_raw_refuses_every_spelling_raw_lets_through() {
        let defaulted = [
            ":DIAG:LOG:ALL?",
            ":DIAG:LOG:COUN?;ALL?",
            ":DIAG:LOG:COUN?;*CLS;ALL?",
        ];
        let suffixed = SUFFIXED.map(str::to_owned);
        let cases = [
            // The default keyword left out: unknown, or a chain.
            (
                defaulted.map(str::to_owned),
                ["not a command", "chains", "chains"],
            ),
            // A suffix of 1: unknown.
            (suffixed, ["not a command"; 3]),
            // Past one message: too long.
            (overlong(), ["longer than"; 3]),
        ];
        for (commands, rules) in cases {
            for (scpi, rule) in commands.iter().zip(rules) {
                let refused = admit(scpi, &raw(false)).expect_err(scpi);
                assert!(refused.contains(rule), "{scpi}: {refused}");
            }
        }
    }

    #[test]
    fn every_listed_command_fits_one_message_with_its_longest_argument() {
        // A free argument's longest known value: every GPS PRN, as
        // :GPS:SATellite:TRACking:IGNore takes them.
        let free = (1..=32)
            .map(|prn: u8| prn.to_string())
            .collect::<Vec<_>>()
            .join(",");
        for dialect in [Dialect::Hp58503, Dialect::Z3801] {
            for spec in dialect.specs() {
                let argument = match spec.argument {
                    _ if spec.scpi.contains(char::is_whitespace) => String::new(),
                    Argument::None => String::new(),
                    Argument::Free => free.clone(),
                    Argument::Integer { min, max } => [min.to_string(), max.to_string()]
                        .into_iter()
                        .max_by_key(String::len)
                        .unwrap_or_default(),
                    Argument::Word(words) => words
                        .iter()
                        .max_by_key(|w| w.len())
                        .map_or_else(String::new, |w| (*w).to_owned()),
                };
                let longest = if argument.is_empty() {
                    spec.scpi.to_owned()
                } else {
                    format!("{} {argument}", spec.scpi)
                };
                assert!(longest.len() <= COMMAND_MOST, "{dialect:?} {longest}");
            }
        }
    }

    #[test]
    fn a_raw_chain_without_a_bulk_part_passes_as_before() {
        for chain in [
            "*IDN?;:SYST:STAT?",
            ":DIAG:LOG:COUNT?;READ? 5",
            ":SOME:UNKNOWN:THING?;*IDN?",
            // A root command spelled as a relative part names another
            // path, which the receiver refuses; it is not the bulk read.
            ":DIAG:LOG:COUNT?;DIAG:LOG:READ:ALL?",
            // The separator and the command's text inside a string.
            ":PTIM:TZON \":DIAG:LOG:READ:ALL?;:DIAG:LOG:READ:ALL?\";*IDN?",
            ":PTIM:TZON 'x;:DIAG:LOG:READ:ALL?';*IDN?",
        ] {
            let (sent, class) = passthrough(chain, HP).expect(chain);
            assert_eq!(sent, chain);
            assert_eq!(class, None, "{chain}: a chain is labeled unknown");
        }
    }

    #[test]
    fn the_gate_refuses_exactly_what_probe_skips() {
        // probe skips a query when outlasts_exchange says so, and the
        // gate refuses one on the same word, raw or not.  Driven by the
        // table's mark rather than a list, so the two cannot drift.
        let mut marked = 0;
        for dialect in [Dialect::Hp58503, Dialect::Z3801] {
            for spec in dialect.specs().iter().filter(|s| s.class == Class::Query) {
                let skipped = outlasts_exchange(spec);
                marked += usize::from(skipped);
                let gated = gate(spec.scpi, &info(dialect, Policy::default()));
                assert_eq!(too_long(&gated), skipped, "{dialect:?} {}", spec.scpi);
                let raw = passthrough(spec.scpi, dialect);
                assert_eq!(too_long(&raw), skipped, "{dialect:?} {}", spec.scpi);
            }
        }
        assert!(marked > 0, "no query is marked bulk");
    }

    /// What `send` does: classify, then check the argument against the
    /// spec classify matched, rather than looking one up a second time.
    fn check_argument(scpi: &str, dialect: Dialect) -> Result<(), String> {
        match classify(scpi, dialect) {
            Some((spec, _)) => {
                smartclock::scpi::check_argument(scpi, spec).map_err(|refused| refused.to_string())
            }
            None => Ok(()),
        }
    }

    #[test]
    fn a_command_with_no_argument_matches_whole() {
        let (spec, sent) = classify(":SYNChronization:TINTerval?", HP).expect("known");
        let class = spec.class;
        assert_eq!(class, Class::Query);
        assert_eq!(sent, ":SYNChronization:TINTerval?");
    }

    #[test]
    fn a_caller_supplied_argument_is_matched_by_header() {
        // The regression this exists for.  The table holds the header
        // alone, so comparing whole strings made every command taking an
        // argument unreachable, and refused it as though it were a typo.
        let (spec, sent) =
            classify(":GPS:SATellite:TRACking:EMANgle 10", HP).expect("known with argument");
        let class = spec.class;
        assert_eq!(class, Class::Control);
        assert_eq!(sent, ":GPS:SATellite:TRACking:EMANgle 10");
    }

    #[test]
    fn an_entry_carrying_its_own_argument_still_matches() {
        // :GPS:POSition:SURVey:STATe ONCE is one table entry, argument
        // and all, so the whole-string attempt has to come first.
        let (spec, sent) = classify(":GPS:POSition:SURVey:STATe ONCE", HP).expect("known");
        let class = spec.class;
        assert_eq!(class, Class::Control);
        assert_eq!(sent, ":GPS:POSition:SURVey:STATe ONCE");
    }

    #[test]
    fn a_short_form_is_the_table_entry_and_is_sent_in_its_spelling() {
        // A receiver takes each keyword short, long or between; a
        // client's :SYNC:TINT? is the table's query, not an unknown
        // command for raw passthrough.
        let (spec, sent) = classify(":sync:tint?", HP).expect("known");
        assert_eq!(spec.class, Class::Query);
        assert_eq!(sent, ":SYNChronization:TINTerval?");
        let (_, sent) = classify(":GPS:SAT:TRAC:EMAN 10", HP).expect("known with argument");
        assert_eq!(sent, ":GPS:SATellite:TRACking:EMANgle 10");
        assert!(classify(":SYNC:TIN?", HP).is_none());
    }

    #[test]
    fn an_argument_outside_its_range_is_refused_here_not_by_the_receiver() {
        // The receiver would answer -222, but refusing it here names the
        // command and the bound, and keeps a command that was never
        // going to work out of the audit trail.
        assert!(check_argument(":GPS:SATellite:TRACking:EMANgle 91", HP).is_err());
        assert!(check_argument(":GPS:SATellite:TRACking:EMANgle -1", HP).is_err());
        assert!(check_argument(":GPS:SATellite:TRACking:EMANgle abc", HP).is_err());
        assert!(check_argument(":GPS:SATellite:TRACking:EMANgle 90", HP).is_ok());
        assert!(check_argument(":GPS:SATellite:TRACking:EMANgle 0", HP).is_ok());
    }

    #[test]
    fn a_word_argument_must_be_one_of_the_documented_ones() {
        assert!(check_argument(":SYSTem:COMMunicate:SERial1:BAUD 38400", HP).is_err());
        assert!(check_argument(":SYSTem:COMMunicate:SERial1:BAUD 9600", HP).is_ok());
        // Case is the receiver's business, not the caller's.
        assert!(check_argument(":PTIMe:TCODe:FORMat f2", HP).is_ok());
        assert!(check_argument(":PTIMe:TCODe:FORMat F3", HP).is_err());
    }

    #[test]
    fn a_command_taking_no_argument_is_refused_one() {
        assert!(check_argument(":SYNChronization:HOLDover:INITiate now", HP).is_err());
        assert!(check_argument(":SYNChronization:HOLDover:INITiate", HP).is_ok());
        // An entry that carries its own argument is already complete.
        assert!(check_argument(":GPS:POSition:SURVey:STATe ONCE", HP).is_ok());
    }

    #[test]
    fn a_command_that_needs_a_value_is_refused_without_one() {
        // Matching a table entry exactly used to end the check, so a
        // command whose argument is required passed by never reaching
        // the rule that requires it.
        assert!(check_argument(":GPS:SATellite:TRACking:EMANgle", HP).is_err());
        assert!(check_argument(":SYSTem:COMMunicate:SERial1:BAUD", HP).is_err());
        assert!(check_argument(":PTIMe:TCODe:FORMat", HP).is_err());
        // An entry that is the whole command is still fine with none.
        assert!(check_argument(":GPS:POSition:SURVey:STATe ONCE", HP).is_ok());
        assert!(check_argument(":SYNChronization:HOLDover:INITiate", HP).is_ok());
        assert!(check_argument(":SYNChronization:TINTerval?", HP).is_ok());
    }

    #[test]
    fn a_query_header_cannot_carry_a_payload() {
        // The gate reads the class from the header and passes the
        // argument through, so an argument nobody constrained was an
        // argument the receiver got to interpret.  Every entry used to
        // default to Argument::Free, which meant a query header --
        // permitted by the default policy -- could carry the payload of
        // the set form beside it.  Both of these reached the receiver.
        assert!(check_argument(":SYSTem:LANGuage? \"INSTALL\"", HP).is_err());
        assert!(check_argument(":SYSTem:COMMunicate:SERial1:BAUD? 1200", HP).is_err());
        // The bare queries are still fine.
        assert!(check_argument(":SYSTem:LANGuage?", HP).is_ok());
        assert!(check_argument(":SYSTem:COMMunicate:SERial1:BAUD?", HP).is_ok());
    }

    #[test]
    fn only_named_commands_take_an_unconstrained_argument() {
        // Argument::Free is now something an entry asks for.  If this
        // list grows, the entry that grew it should be one that really
        // does take an argument too various to describe.
        let free: Vec<&str> = HP
            .specs()
            .iter()
            .filter(|s| s.argument == Argument::Free)
            .map(|s| s.scpi)
            .collect();
        assert_eq!(
            free,
            vec![
                ":GPS:POSition",
                ":GPS:SATellite:TRACking:IGNore",
                ":GPS:SATellite:TRACking:INCLude",
                ":GPS:REFerence:ADELay",
                ":GPS:INITial:DATE",
                ":GPS:INITial:TIME",
                ":GPS:INITial:POSition",
                ":SYNChronization:HOLDover:RECovery:LIMit:IGNore",
                ":DIAGnostic:LOG:READ?",
                ":DIAGnostic:TEST?",
                ":PTIMe:TZONe",
                ":SYSTem:COMMunicate:SERial1:FDUPlex",
                ":SYSTem:LANGuage",
            ]
        );
    }

    #[test]
    fn an_unconstrained_command_still_accepts_its_value() {
        assert!(check_argument(":GPS:REFerence:ADELay +1.20000E-007", HP).is_ok());
        assert!(check_argument(":PTIMe:TZONe -8,0", HP).is_ok());
    }

    #[test]
    fn a_permitted_header_cannot_carry_a_second_command() {
        // The hole this check exists for.  The class comes from the
        // header and the argument is passed through verbatim, so
        // without one_command a query header smuggled a baud change
        // onto a daemon started with no flags at all.
        for smuggled in [
            "*IDN? ;:SYSTem:PRESet",
            ":SYSTem:STATus? ;:SYSTem:COMMunicate:SERial1:BAUD 1200",
            ":GPS:SATellite:TRACking:EMANgle 10;:DIAGnostic:ERASe",
            "*IDN?\t;:SYSTem:PRESet",
        ] {
            assert!(
                one_command(smuggled).is_err(),
                "{smuggled:?} was not rejected"
            );
        }
    }

    #[test]
    fn a_command_is_one_line() {
        // An embedded newline reaches the receiver as a second command
        // even on firmware that does not chain with ';', and leaves the
        // reply to it in the buffer for whatever asks next.
        for split in [
            "*IDN? x\n:SYSTem:PRESet",
            "*IDN? x\r:SYSTem:PRESet",
            ":PTIMe:TZONe 0,0\n",
        ] {
            assert!(well_formed(split).is_err(), "{split:?} was not rejected");
        }
    }

    #[test]
    fn real_arguments_are_still_accepted() {
        // The check must not refuse the values the receiver actually
        // takes: numbers, words, lists, quoted strings, exponents.
        for good in [
            ":GPS:SATellite:TRACking:EMANgle 10",
            ":GPS:POSition:SURVey:STATe ONCE",
            ":GPS:REFerence:ADELay +1.20000E-007",
            ":PTIMe:TZONe -8,0",
            ":SYSTem:LANGuage \"PRIMARY\"",
            ":GPS:POSition N,+45,+0,+0.0,W,+100,+0,+0.0,+50.0",
            "*IDN?",
            ":SYSTem:STATus?",
        ] {
            assert!(
                well_formed(good).and_then(|()| one_command(good)).is_ok(),
                "{good:?} was wrongly rejected"
            );
        }
    }

    #[test]
    fn non_ascii_is_refused() {
        assert!(well_formed(":SYST\u{435}m:PRES\u{435}t").is_err());
    }

    #[test]
    fn matching_by_header_does_not_let_a_dangerous_command_through() {
        // The header form must not become a way to smuggle one past the
        // gate by appending a parameter.
        let (spec, _) =
            classify(":SYSTem:COMMunicate:SERial1:BAUD 9600", HP).expect("known with argument");
        let class = spec.class;
        assert_eq!(class, Class::Dangerous);
        assert!(!Policy::default().allows(class));
    }

    #[test]
    fn the_table_spelling_is_what_gets_sent() {
        // A client may use any casing; the receiver gets the canonical
        // form either way.
        let (_, sent) = classify(":gps:satellite:tracking:emangle 15", HP).expect("known");
        assert_eq!(sent, ":GPS:SATellite:TRACking:EMANgle 15");
    }

    #[test]
    fn an_unknown_command_is_not_classified() {
        assert!(classify(":SOME:UNKNOWN:THING?", HP).is_none());
        assert!(classify(":SOME:UNKNOWN:THING 5", HP).is_none());
    }

    #[test]
    fn the_default_policy_permits_only_queries() {
        let policy = Policy::default();
        assert!(policy.allows(Class::Query));
        assert!(!policy.allows(Class::Control));
        assert!(!policy.allows(Class::Dangerous));
    }

    #[test]
    fn a_read_that_clears_a_register_is_not_a_query() {
        // Reading an event register clears it and can put out the
        // front-panel Alarm LED, and reading the error queue takes the
        // entry, so the default policy must refuse them however they
        // are spelled: in full or abbreviated.
        for scpi in [
            "*ESR?",
            ":STATus:OPERation:EVENt?",
            ":STAT:OPER:EVEN?",
            ":STATus:QUEStionable:EVENt?",
            ":STATus:OPERation:HARDware:EVENt?",
            ":STATus:OPERation:HOLDover:EVENt?",
            ":STATus:OPERation:POWerup:EVENt?",
            ":SYSTem:ERRor?",
            ":SYST:ERR?",
        ] {
            let (spec, _) = classify(scpi, HP).expect(scpi);
            let class = spec.class;
            assert_eq!(class, Class::Control, "{scpi}");
            assert!(!Policy::default().allows(class), "{scpi}");
        }
        // The condition registers are the non-destructive reads, and
        // stay open.
        let (spec, _) = classify(":STATus:OPERation:CONDition?", HP).expect("known");
        assert_eq!(spec.class, Class::Query);
    }

    #[test]
    fn each_refusal_says_what_would_reach_the_command() {
        assert!(Policy::refusal(Class::Control).contains("--allow-control"));
        assert!(
            Policy::refusal(Class::Dangerous).contains("--allow-raw passthrough or direct mode")
        );
    }

    #[test]
    fn control_opens_only_the_control_list() {
        let control = Policy {
            control: true,
            ..Policy::default()
        };
        assert!(control.allows(Class::Control));
        assert!(!control.allows(Class::Dangerous));
    }
}

#[cfg(test)]
mod socket_tests {
    use super::Daemon as Served;
    use super::HANGUP_CHECK;
    use super::Info;
    use super::Policy;
    use super::SharedInfo;
    use crate::inbox::LogInbox;
    use smartclock::link::Scratch;
    use smartclock::link::listen_scratch;
    use smartclock::server::MAX_CLIENTS;
    use smartclock::server::serve;

    use smartclock::link::Stream;
    use std::io::BufRead;
    use std::io::BufReader;
    use std::io::Write;
    use std::sync::Arc;
    use std::sync::Mutex;
    use std::sync::mpsc::channel;
    use std::thread;
    use std::time::Duration;

    use smartclock::command::Dialect;
    use smartclock::task::Handle;
    use smartclock::task::Shared;

    /// A daemon listening on a socket of its own, with no receiver
    /// behind it.
    ///
    /// Nothing here needs one: every path under test is refused, capped
    /// or answered before a command would reach the device.  The
    /// request channel's receiver is deliberately kept alive, so a test
    /// that did reach the device would block rather than quietly get a
    /// "task stopped" and look like it passed.
    struct Daemon {
        scratch: Scratch,
        _requests: std::sync::mpsc::Receiver<smartclock::task::Request>,
        info: SharedInfo,
    }

    impl Daemon {
        fn start() -> Self {
            let (tx, rx) = channel();
            let (audit_tx, _audit_rx) = channel();
            let handle = Handle::new(tx, Shared::new());
            let info = Arc::new(Mutex::new(Info {
                identity: "HEWLETT-PACKARD,58503A,0000A00000,3704-C".to_owned(),
                device: "/dev/ttyUSB0".to_owned(),
                dialect: Dialect::Hp58503,
                database: "/nowhere".to_owned(),
                policy: Policy::default(),
                inbox: LogInbox::new(audit_tx),
                cadence: smartclock::task::Cadence::default(),
            }));

            let shared_info = Arc::clone(&info);
            let (listener, scratch) = listen_scratch("smartclockd").expect("listen");
            thread::Builder::new()
                .name("test-serve".to_owned())
                .spawn(move || serve(vec![listener], "test", Arc::new(Served { handle, info })))
                .expect("serve thread");

            Self {
                scratch,
                _requests: rx,
                info: shared_info,
            }
        }

        fn connect(&self) -> Stream {
            let stream = smartclock::link::connect(self.scratch.endpoint()).expect("connect");
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .expect("timeout");
            stream
        }
    }

    #[test]
    fn a_request_waiting_on_the_receiver_does_not_hold_the_shared_state() {
        // Nothing serves the request queue here, so a query waits out
        // the request timeout.  Meanwhile the reconnect path, the
        // journal and every other client need the shared state, and a
        // reconnect that waited behind the query could not start the
        // task that would answer it.
        let daemon = Daemon::start();
        let mut client = daemon.connect();
        writeln!(
            client,
            r#"{{"v":1,"id":"1","op":{{"kind":"query","scpi":"*IDN?"}}}}"#
        )
        .expect("send");
        thread::sleep(Duration::from_millis(500));
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        let free = loop {
            if daemon.info.try_lock().is_ok() {
                break true;
            }
            if std::time::Instant::now() >= deadline {
                break false;
            }
            thread::sleep(Duration::from_millis(20));
        };
        assert!(
            free,
            "the shared state was held while waiting on the receiver"
        );
    }

    /// The first line the daemon sends that answers `id`.
    fn reply_to(stream: &Stream, id: &str) -> String {
        let mut reader = BufReader::new(stream.try_clone().expect("clone"));
        for _ in 0..50 {
            let mut line = String::new();
            if reader.read_line(&mut line).expect("read") == 0 {
                return String::new();
            }
            if line.contains(&format!("\"id\":\"{id}\"")) {
                return line;
            }
        }
        panic!("no reply to {id}");
    }

    #[test]
    fn half_closing_does_not_hand_the_slot_back() {
        // The bug: the slot belonged to the request thread, so a client
        // could end that thread with a half-close, release its slot,
        // and leave the push thread holding a subscription and a
        // socket.  Repeating it accumulated both without limit while
        // the cap was never reached.
        let daemon = Daemon::start();
        let held: Vec<_> = (0..MAX_CLIENTS)
            .map(|_| {
                let stream = daemon.connect();
                stream
                    .shutdown(std::net::Shutdown::Write)
                    .expect("shutdown");
                stream
            })
            .collect();
        assert_eq!(held.len(), MAX_CLIENTS);

        // Long enough that the request threads have all seen EOF, and
        // short of `HANGUP_CHECK`, so the push threads -- which hold the
        // slots, the subscriptions and the sockets together, and let
        // them go together -- have not yet woken to notice.
        thread::sleep(Duration::from_millis(200));

        let extra = daemon.connect();
        let mut reader = BufReader::new(extra.try_clone().expect("clone"));
        let mut line = String::new();
        reader.read_line(&mut line).expect("read");
        assert!(
            line.contains("already connected"),
            "half-closed clients gave their slots back: {line:?}"
        );
    }

    #[test]
    fn clients_that_left_while_nothing_was_published_give_their_slots_back() {
        // Nothing publishes here, as nothing does while the receiver's
        // link is down.  The push threads used to wait for a snapshot
        // before noticing their clients had gone, so a full house of
        // departed clients held every slot until the link came back.
        let daemon = Daemon::start();
        for _ in 0..MAX_CLIENTS {
            drop(daemon.connect());
        }
        thread::sleep(HANGUP_CHECK + Duration::from_millis(500));

        let mut client = daemon.connect();
        writeln!(client, r#"{{"v":1,"id":"1","op":{{"kind":"info"}}}}"#).expect("send");
        let mut reader = BufReader::new(client.try_clone().expect("clone"));
        let mut line = String::new();
        reader.read_line(&mut line).expect("read");
        assert!(
            !line.contains("already connected") && line.contains(r#""id":"1""#),
            "a client was refused after every earlier one had left: {line:?}"
        );
    }

    #[test]
    fn a_dangerous_command_never_reaches_the_receiver_without_raw() {
        // The proof that it did not is that this returns at all: the
        // request channel has no task behind it, so anything that got
        // as far as the device would block until the test timed out.
        let daemon = Daemon::start();
        let mut stream = daemon.connect();
        writeln!(
            stream,
            r#"{{"v":1,"id":"d","op":{{"kind":"query","scpi":":SYSTem:COMMunicate:SERial1:BAUD 1200"}}}}"#
        )
        .expect("write");
        let reply = reply_to(&stream, "d");
        assert!(
            reply.contains("allow-raw"),
            "expected a policy refusal, got {reply}"
        );
    }

    #[test]
    fn a_query_header_carrying_a_payload_never_reaches_the_receiver() {
        let daemon = Daemon::start();
        let mut stream = daemon.connect();
        writeln!(
            stream,
            r#"{{"v":1,"id":"p","op":{{"kind":"query","scpi":":SYSTem:LANGuage? \"INSTALL\""}}}}"#
        )
        .expect("write");
        let reply = reply_to(&stream, "p");
        assert!(
            reply.contains("takes no argument"),
            "expected an argument refusal, got {reply}"
        );
    }
}

#[cfg(test)]
mod note_tests {
    use super::Info;
    use super::Policy;
    use super::handle_request;
    use crate::inbox::LogInbox;
    use crate::inbox::LogRequest;
    use crate::inbox::Write;

    use std::sync::mpsc::channel;
    use std::thread;

    use smartclock::command::Dialect;
    use smartclock::protocol::AlarmCleared;
    use smartclock::protocol::AlarmEnd;
    use smartclock::protocol::CHECKS_RECEIVER_SERIAL;
    use smartclock::protocol::CLEARS_ALARM;
    use smartclock::protocol::Cleared;
    use smartclock::protocol::Drain;
    use smartclock::protocol::Message;
    use smartclock::protocol::Op;
    use smartclock::protocol::QueueEntry;
    use smartclock::task::AttachmentId;
    use smartclock::task::Handle;
    use smartclock::task::Shared;
    use smartclock::types::ErrorEntry;

    /// Ask `op` of a daemon attached to `identity`, with a log thread
    /// that writes everything it is sent, and reads a -113 off the
    /// error queue when asked to, and count the commands that
    /// reached the device task.
    fn asked(identity: &str, op: Op) -> (Message, usize) {
        asked_under(Policy::default(), identity, op)
    }

    /// [`asked`], of a daemon with `policy`, whose log thread also
    /// clears the alarm when asked to.
    fn asked_under(policy: Policy, identity: &str, op: Op) -> (Message, usize) {
        let (inbox_tx, inbox) = channel();
        thread::spawn(move || {
            for request in inbox {
                match request {
                    LogRequest::Write(Write::Note(_, written) | Write::Fact(_, written)) => {
                        let _ = written.send(Ok(()));
                    }
                    LogRequest::Write(Write::Audit(_)) => {}
                    LogRequest::ClearErrors(receiver, answer) => {
                        let _ = answer.send(Ok(Cleared {
                            receiver,
                            removed: vec![QueueEntry::Entry(ErrorEntry {
                                code: -113,
                                message: "Undefined header".to_owned(),
                            })],
                            end: Drain::Empty,
                        }));
                    }
                    LogRequest::ClearAlarm(receiver, answer) => {
                        let _ = answer.send(Ok(AlarmCleared {
                            receiver,
                            removed: Vec::new(),
                            events: Vec::new(),
                            end: AlarmEnd::Clear,
                        }));
                    }
                }
            }
        });
        let (requests, queued) = channel();
        let info = Info {
            identity: identity.to_owned(),
            device: DEVICE.to_owned(),
            dialect: Dialect::Hp58503,
            database: "/nowhere".to_owned(),
            policy,
            inbox: LogInbox::new(inbox_tx),
            cadence: smartclock::task::Cadence::default(),
        };
        let reply = handle_request(
            "1".to_owned(),
            op,
            &Handle::new(requests, Shared::new()),
            &info,
            AttachmentId::default(),
        );
        (reply, queued.try_iter().count())
    }

    fn ask(identity: &str, op: Op) -> Message {
        asked(identity, op).0
    }

    fn error(message: Message) -> Option<String> {
        match message {
            Message::Reply { err, .. } => err,
            Message::Event { .. } => panic!("an event, not a reply"),
        }
    }

    const UNIT: &str = "HEWLETT-PACKARD,58503A,3710A01056,3704-C";

    /// The port [`UNIT`] is on.
    const DEVICE: &str = "/dev/ttyUSB0";

    #[test]
    fn a_note_is_filed_under_the_attached_unit() {
        let reply = ask(
            UNIT,
            Op::Note {
                text: "added a 20 dB LNA".to_owned(),
                at: None,
                receiver_serial: None,
            },
        );
        match reply {
            Message::Reply { ok: Some(ok), .. } => {
                assert_eq!(ok["receiver"], UNIT);
                assert_eq!(ok["written"], true);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_note_without_a_receiver_or_text_and_a_fact_with_a_spaced_key_are_refused() {
        let note = |text: &str| Op::Note {
            text: text.to_owned(),
            at: None,
            receiver_serial: None,
        };
        assert!(error(ask("", note("before any receiver"))).is_some());
        assert!(error(ask(UNIT, note("   "))).is_some());
        let fact = Op::Fact {
            key: "ocxo serial".to_owned(),
            value: "1234".to_owned(),
            since: None,
            receiver_serial: None,
        };
        assert!(error(ask(UNIT, fact)).is_some());
    }

    #[test]
    fn a_request_for_another_receiver_is_refused_and_reaches_nothing() {
        let note = |serial: &str| Op::Note {
            text: "added a 20 dB LNA".to_owned(),
            at: None,
            receiver_serial: Some(serial.to_owned()),
        };
        assert_eq!(error(ask(UNIT, note(" 3710A01056 "))), None);
        let refused = error(ask(UNIT, note("3800A00002"))).expect("refused");
        assert!(
            refused.contains("\"3710A01056\"") && refused.contains("\"3800A00002\""),
            "{refused}"
        );
        assert!(error(ask(UNIT, note("3710a01056"))).is_some());
        assert!(error(ask(UNIT, note(""))).is_some());
        assert!(error(ask("", note("3710A01056"))).is_some());
        let fact = Op::Fact {
            key: "ocxo.serial".to_owned(),
            value: "1234".to_owned(),
            since: None,
            receiver_serial: Some("3800A00002".to_owned()),
        };
        assert!(error(ask(UNIT, fact)).is_some());
        let (reply, queued) = asked(
            UNIT,
            Op::Query {
                scpi: "*IDN?".to_owned(),
                receiver_serial: Some("3800A00002".to_owned()),
            },
        );
        assert!(error(reply).is_some());
        assert_eq!(queued, 0, "a refused command reached the device task");
        let clear = Op::ClearErrors {
            receiver_serial: Some("3800A00002".to_owned()),
        };
        assert!(error(ask(UNIT, clear)).is_some());
    }

    #[test]
    fn clearing_the_error_queue_answers_what_the_log_thread_read() {
        let clear = |serial: Option<&str>| Op::ClearErrors {
            receiver_serial: serial.map(str::to_owned),
        };
        let reply = ask(UNIT, clear(Some("3710A01056")));
        let Message::Reply { ok: Some(ok), .. } = reply else {
            panic!("{reply:?}");
        };
        let cleared: Cleared = serde_json::from_value(ok).expect("a Cleared");
        assert_eq!(cleared.receiver, UNIT);
        assert_eq!(cleared.removed.len(), 1);
        assert_eq!(cleared.end, Drain::Empty);
        assert!(error(ask("", clear(None))).is_some());
    }

    #[test]
    fn clearing_the_alarm_needs_control_and_the_receiver_named() {
        let clear = |serial: Option<&str>| Op::ClearAlarm {
            receiver_serial: serial.map(str::to_owned),
        };
        let control = Policy {
            control: true,
            raw: false,
        };
        let raw = Policy {
            control: false,
            raw: true,
        };
        let refused = error(ask(UNIT, clear(None))).expect("refused");
        assert!(
            refused.contains("clear-alarm") && refused.contains("--allow-control"),
            "{refused}"
        );
        for policy in [control, raw] {
            let (reply, _) = asked_under(policy, UNIT, clear(Some("3710A01056")));
            let Message::Reply { ok: Some(ok), .. } = reply else {
                panic!("{reply:?}");
            };
            let done: AlarmCleared = serde_json::from_value(ok).expect("an AlarmCleared");
            assert_eq!((done.receiver.as_str(), done.end), (UNIT, AlarmEnd::Clear));
        }
        let other = asked_under(control, UNIT, clear(Some("3800A00002")));
        assert!(error(other.0).is_some());
        assert!(error(asked_under(control, "", clear(None)).0).is_some());
    }

    #[test]
    fn info_says_the_daemon_clears_the_alarm() {
        match ask(UNIT, Op::Info) {
            Message::Reply { ok: Some(ok), .. } => assert_eq!(ok[CLEARS_ALARM], true),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn info_says_which_port_the_daemon_holds() {
        match ask(UNIT, Op::Info) {
            Message::Reply { ok: Some(ok), .. } => assert_eq!(ok["device"], DEVICE),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn info_says_the_daemon_checks_the_receiver_serial() {
        match ask(UNIT, Op::Info) {
            Message::Reply { ok: Some(ok), .. } => assert_eq!(ok[CHECKS_RECEIVER_SERIAL], true),
            other => panic!("{other:?}"),
        }
    }
}

#[cfg(test)]
mod raw_tests {
    use super::Info;
    use super::Policy;
    use super::handle_request;
    use crate::inbox::Entry;
    use crate::inbox::LogInbox;
    use crate::inbox::LogRequest;
    use crate::inbox::Write;

    use std::sync::mpsc::channel;
    use std::thread;

    use smartclock::command::Dialect;
    use smartclock::protocol::Message;
    use smartclock::protocol::Op;
    use smartclock::session::Prompt;
    use smartclock::session::Reply;
    use smartclock::task::AttachmentId;
    use smartclock::task::Handle;
    use smartclock::task::Request;
    use smartclock::task::Shared;

    /// What a command came to: the daemon's error, if it refused it,
    /// and otherwise what reached the receiver and what was audited.
    #[derive(Debug)]
    enum Outcome {
        /// Refused before anything was sent.
        Refused(String),
        /// Sent; the string the receiver got, the audit entry, and
        /// whether the snapshots were refreshed after it.
        Sent(String, Entry, bool),
    }

    /// Send `scpi` to a daemon with `policy`, attached to a stand-in
    /// receiver that answers every command with an empty `scpi> `.
    fn sent(scpi: &str, policy: Policy) -> Outcome {
        let (inbox_tx, inbox) = channel();
        let (requests, queued) = channel();
        let receiver = thread::spawn(move || {
            let mut got = Vec::new();
            let mut refreshed = false;
            for request in queued {
                match request {
                    Request::Command { scpi, answer, .. } => {
                        let _ = answer.send(Ok(Reply {
                            lines: Vec::new(),
                            prompt: Prompt::Ready,
                        }));
                        got.push(scpi);
                    }
                    Request::Refresh => refreshed = true,
                    Request::Screen { .. } | Request::Stop => {}
                }
            }
            (got, refreshed)
        });
        let info = Info {
            identity: "HEWLETT-PACKARD,58503A,0000A00000,3704-C".to_owned(),
            device: "/dev/ttyUSB0".to_owned(),
            dialect: Dialect::Hp58503,
            database: "/nowhere".to_owned(),
            policy,
            inbox: LogInbox::new(inbox_tx),
            cadence: smartclock::task::Cadence::default(),
        };
        let reply = handle_request(
            "1".to_owned(),
            Op::Query {
                scpi: scpi.to_owned(),
                receiver_serial: None,
            },
            &Handle::new(requests, Shared::new()),
            &info,
            AttachmentId::default(),
        );
        drop(info);
        let (got, refreshed) = receiver.join().expect("receiver");
        let audited: Vec<Entry> = inbox
            .try_iter()
            .filter_map(|request| match request {
                LogRequest::Write(Write::Audit(entry)) => Some(entry),
                LogRequest::Write(Write::Note(..) | Write::Fact(..))
                | LogRequest::ClearErrors(..)
                | LogRequest::ClearAlarm(..) => None,
            })
            .collect();
        match reply {
            Message::Reply { err: Some(err), .. } => {
                assert!(got.is_empty(), "{scpi:?} was refused but reached {got:?}");
                Outcome::Refused(err)
            }
            Message::Reply { .. } => {
                let [scpi] = got.as_slice() else {
                    panic!("{scpi:?} reached the receiver as {got:?}");
                };
                let [entry] = <[Entry; 1]>::try_from(audited).expect("one audit entry");
                Outcome::Sent(scpi.clone(), entry, refreshed)
            }
            Message::Event { .. } => panic!("an event, not a reply"),
        }
    }

    const RAW: Policy = Policy {
        control: false,
        raw: true,
    };

    /// Each of these is refused without raw: a chain, an argument
    /// character, and the table's range.
    const LIFTED: [&str; 3] = [
        "*IDN? ;:SYSTem:STATus?",
        ":PTIMe:TZONe -8:0",
        ":GPS:SATellite:TRACking:EMANgle 91",
    ];

    #[test]
    fn raw_sends_what_the_checks_would_refuse() {
        for scpi in LIFTED {
            match sent(scpi, RAW) {
                Outcome::Sent(got, ..) => assert_eq!(got, scpi),
                Outcome::Refused(why) => panic!("{scpi:?} was refused: {why}"),
            }
        }
    }

    #[test]
    fn a_chain_under_raw_is_sent_whole_and_audited_as_unknown() {
        // Its first header is a query, but the class of a chain is not
        // its first command's.
        for scpi in ["*IDN? ;:SYSTem:STATus?", "*IDN?;:SYSTem:STATus?"] {
            match sent(scpi, RAW) {
                Outcome::Sent(got, entry, _) => {
                    assert_eq!(got, scpi);
                    assert_eq!(entry.scpi, scpi);
                    assert_eq!(entry.class, "unknown");
                }
                other => panic!("{scpi:?}: {other:?}"),
            }
        }
    }

    #[test]
    fn raw_sends_the_clients_own_spelling_and_labels_it_from_the_table() {
        let typed = ":gps:sat:trac:eman 91";
        match sent(typed, RAW) {
            Outcome::Sent(got, entry, _) => {
                assert_eq!(got, typed);
                assert_eq!(entry.scpi, typed);
                assert_eq!(entry.class, "control");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_dangerous_command_under_raw_is_audited_as_dangerous() {
        match sent(":SYSTem:COMMunicate:SERial1:BAUD 1200", RAW) {
            Outcome::Sent(_, entry, refreshed) => {
                assert_eq!(entry.class, "dangerous");
                assert!(refreshed);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn an_unknown_command_under_raw_is_audited_as_unknown() {
        match sent(":SOME:UNKNOWN:THING?", RAW) {
            Outcome::Sent(_, entry, _) => assert_eq!(entry.class, "unknown"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn raw_still_refuses_what_is_not_one_line_of_ascii() {
        for scpi in [
            "",
            "*IDN? x\n:SYSTem:PRESet",
            "*IDN? x\r:SYSTem:PRESet",
            ":SYST\u{435}m:PRES\u{435}t",
        ] {
            assert!(
                matches!(sent(scpi, RAW), Outcome::Refused(_)),
                "{scpi:?} was sent"
            );
        }
    }

    #[test]
    fn without_raw_the_lifted_checks_still_refuse() {
        let control = Policy {
            control: true,
            raw: false,
        };
        for policy in [Policy::default(), control] {
            for scpi in LIFTED {
                assert!(
                    matches!(sent(scpi, policy), Outcome::Refused(_)),
                    "{scpi:?} was sent under {policy:?}"
                );
            }
        }
    }

    /// Whether the snapshots were refreshed after `scpi` was sent.
    fn refreshed(scpi: &str) -> bool {
        match sent(scpi, RAW) {
            Outcome::Sent(_, _, refreshed) => refreshed,
            Outcome::Refused(why) => panic!("{scpi:?} was refused: {why}"),
        }
    }

    #[test]
    fn an_unknown_bare_query_does_not_refresh() {
        assert!(!refreshed(":SOME:UNKNOWN:THING?"));
    }

    #[test]
    fn an_unknown_command_otherwise_refreshes() {
        for scpi in [
            ":SOME:UNKNOWN:THING 5",
            ":SOME:UNKNOWN:THING? 5",
            "*IDN?;:SYSTem:STATus?",
            ":SOME:UNKNOWN:THING",
        ] {
            assert!(refreshed(scpi), "{scpi:?}");
        }
    }

    #[test]
    fn a_table_command_refreshes_by_its_class() {
        assert!(!refreshed("*IDN?"));
        assert!(refreshed(":GPS:SATellite:TRACking:EMANgle 10"));
    }
}

#[cfg(test)]
mod link_tests {
    use super::Info;
    use super::Policy;
    use super::handle_request;
    use crate::inbox::LogInbox;

    use std::io::Read;
    use std::io::Write;
    use std::sync::Arc;
    use std::sync::Mutex;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use jiff::Timestamp;
    use smartclock::command::CommandId;
    use smartclock::command::Dialect;
    use smartclock::device::Device;
    use smartclock::protocol::Message;
    use smartclock::protocol::Op;
    use smartclock::session::Config;
    use smartclock::session::OUTLASTS_EXCHANGE;
    use smartclock::session::Session;
    use smartclock::snapshot::Freshness;
    use smartclock::snapshot::Tier;
    use smartclock::task;
    use smartclock::task::Cadence;
    use smartclock::transport::Transport;
    use smartclock_sim::transport::SimTransport;

    /// How long a test waits for a poll after the refusal.
    const NEXT_POLL: Duration = Duration::from_secs(10);

    /// The simulated receiver, keeping everything it was sent, so a
    /// test can show a command never reached it.
    struct Watched {
        inner: SimTransport,
        sent: Arc<Mutex<String>>,
    }

    impl Read for Watched {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.inner.read(buf)
        }
    }

    impl Write for Watched {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.sent
                .lock()
                .expect("sent mutex")
                .push_str(&String::from_utf8_lossy(buf));
            self.inner.write(buf)
        }

        fn flush(&mut self) -> std::io::Result<()> {
            self.inner.flush()
        }
    }

    impl Transport for Watched {
        fn describe(&self) -> String {
            "watched simulated receiver".to_owned()
        }
    }

    #[test]
    fn a_bulk_query_is_refused_before_the_receiver_and_the_link_stays_up() {
        // The full log read used to be sent, outlast the session's
        // deadline, fail the drain after it, and cost the daemon its
        // port.
        let sent = Arc::new(Mutex::new(String::new()));
        let transport = Watched {
            inner: SimTransport::default(),
            sent: Arc::clone(&sent),
        };
        let device =
            Device::open(Session::new(transport, Config::default())).expect("open the simulator");
        let (handle, joiner) = task::spawn(device, Cadence::default());
        let updates = handle.subscribe();
        let (audit, _audit) = channel();
        let dialect = Dialect::Hp58503;
        let info = Info {
            identity: "HEWLETT-PACKARD,58503A,0000A00000,3704-C".to_owned(),
            device: "/dev/ttyUSB0".to_owned(),
            dialect,
            database: "/nowhere".to_owned(),
            policy: Policy::default(),
            inbox: LogInbox::new(audit),
            cadence: Cadence::default(),
        };
        let read_all = dialect.spec(CommandId::LogReadAll).expect("listed").scpi;

        let reply = handle_request(
            "b".to_owned(),
            Op::Query {
                scpi: read_all.to_owned(),
                receiver_serial: None,
            },
            &handle,
            &info,
            handle.attachment(),
        );
        let Message::Reply { err: Some(err), .. } = reply else {
            panic!("not refused: {reply:?}");
        };
        let read = dialect.spec(CommandId::LogRead).expect("listed").scpi;
        assert!(
            err.contains(read_all) && err.contains(OUTLASTS_EXCHANGE) && err.contains(read),
            "{err}"
        );
        assert!(
            !sent.lock().expect("sent mutex").contains(read_all),
            "the bulk query reached the receiver"
        );

        // The next poll after the refusal still reads the receiver,
        // on the same link.
        let refused_at = Timestamp::now();
        let polled = loop {
            let snapshot = updates
                .recv_timeout(NEXT_POLL)
                .expect("a poll after the refusal");
            let fast = snapshot.polled.get(Tier::Fast);
            if fast.at.is_some_and(|at| at > refused_at) {
                break snapshot;
            }
        };
        assert_eq!(polled.polled.get(Tier::Fast).error, None);
        assert_ne!(polled.freshness, Freshness::Disconnected);
        assert!(!joiner.is_finished(), "the device task stopped");
    }
}
