//! What other threads ask the log thread to write: commands that were
//! not scheduled polls, and notes and facts from a person.
//!
//! Writing goes through a channel rather than a shared connection: the
//! log has one writer, the thread that owns it, and a client thread
//! blocking on a database write would hold up its own reply.

use std::sync::mpsc::RecvTimeoutError;
use std::sync::mpsc::Sender;
use std::sync::mpsc::channel;
use std::time::Duration;

use smartclock::command::Class;
use smartclock::protocol::AlarmCleared;
use smartclock::protocol::AlarmEnd;
use smartclock::protocol::Cleared;
use smartclock::protocol::Drain;
use smartclock::session::Reply;

/// One command as it happened.
#[derive(Debug)]
pub(crate) struct Entry {
    /// When it completed.  Taken here, not when the row is written: the
    /// log thread can be a journal pass behind, and a row stamped then
    /// could land after the snapshots showing the command's effect.
    pub(crate) at: jiff::Timestamp,
    /// The `*IDN?` of the receiver it was sent to, as the daemon had it
    /// when the command was classified.
    pub(crate) receiver: String,
    /// What was sent.
    pub(crate) scpi: String,
    /// How the table classified it.
    pub(crate) class: String,
    /// What came back.
    pub(crate) outcome: String,
}

/// The class an audit row gives a command the table does not know.
const UNKNOWN: &str = "unknown";

/// How long a client's note or fact waits for the log thread to say it
/// was written.  Short of the client's own deadline, so the client
/// hears an answer rather than timing out.
const WRITTEN_WITHIN: Duration = Duration::from_secs(15);

/// Free text for the log, as a client sent it.
#[derive(Debug)]
pub(crate) struct Note {
    /// When it happened.
    pub(crate) at: jiff::Timestamp,
    /// The `*IDN?` of the receiver attached when it was sent.
    pub(crate) receiver: String,
    /// What it says.
    pub(crate) text: String,
}

/// A fact about the unit, as a client sent it.
#[derive(Debug)]
pub(crate) struct Fact {
    /// When the value became true.
    pub(crate) since: jiff::Timestamp,
    /// The `*IDN?` of the receiver attached when it was sent.
    pub(crate) receiver: String,
    /// What it is about, such as `ocxo.serial`.
    pub(crate) key: String,
    /// Its value.
    pub(crate) value: String,
}

/// What the log thread made of a request, or why it could not.
type Answer<T> = Sender<Result<T, String>>;

/// Whether a write happened, and if not, why.
type Written = Answer<()>;

/// What became of a note or fact the log thread accepted.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Filed {
    /// It is in the log.
    Written,
    /// The log thread was busy past [`WRITTEN_WITHIN`], in a journal
    /// pass; it will be written, and a failure then is logged.  Said
    /// rather than reported as a failure, since a client retrying a
    /// write that was going to happen anyway would write it twice.
    Queued,
}

/// What another thread asks the log thread, the log's one writer, to do.
#[derive(Debug)]
pub(crate) enum LogRequest {
    /// Write something down.
    Write(Write),
    /// Read the error queue of the receiver with this `*IDN?` empty,
    /// recording what it held as the journal does, and say what was
    /// read.
    ClearErrors(String, Answer<Cleared>),
    /// Clear the alarm of the receiver with this `*IDN?`, recording what
    /// its error queue and event registers held, and say what was read.
    ClearAlarm(String, Answer<AlarmCleared>),
}

/// What the log thread writes for another thread.
#[derive(Debug)]
pub(crate) enum Write {
    /// Record a command.
    Audit(Entry),
    /// Write a note and say whether it was written.
    Note(Note, Written),
    /// Write a fact, and a note saying so, and say whether they were
    /// written.
    Fact(Fact, Written),
}

/// How an audit row names a command's class: the table's, or
/// "unknown" for a command it does not know.
pub(crate) fn class_name(class: Option<Class>) -> String {
    class.map_or_else(|| UNKNOWN.to_owned(), |c| format!("{c:?}").to_lowercase())
}

/// How an audit row says what came back.
pub(crate) fn outcome(reply: &smartclock::error::Result<Reply>) -> String {
    match reply {
        Ok(reply) if reply.lines.is_empty() => "ok".to_owned(),
        Ok(reply) => format!("ok: {}", reply.lines.join(" | ")),
        Err(e) => format!("failed: {e}"),
    }
}

/// A handle on the log thread's inbox.
#[derive(Debug, Clone)]
pub(crate) struct LogInbox {
    requests: Sender<LogRequest>,
}

impl LogInbox {
    /// Record into `sink`.
    pub(crate) fn new(sink: Sender<LogRequest>) -> Self {
        Self { requests: sink }
    }

    /// Note a command.  Failing to record must not fail the command:
    /// the audit trail is a record of what happened, not a gate on it.
    /// `class` is the table's, or `None` for a command it does not know.
    pub(crate) fn audit(&self, scpi: &str, class: Option<Class>, outcome: &str, receiver: &str) {
        let _ = self.requests.send(LogRequest::Write(Write::Audit(Entry {
            at: jiff::Timestamp::now(),
            receiver: receiver.to_owned(),
            scpi: scpi.to_owned(),
            class: class_name(class),
            outcome: outcome.to_owned(),
        })));
    }

    /// Write a note, waiting up to [`WRITTEN_WITHIN`] to hear it was.
    pub(crate) fn note(&self, note: Note) -> Result<Filed, String> {
        self.write(|written| Write::Note(note, written))
    }

    /// Write a fact, waiting up to [`WRITTEN_WITHIN`] to hear it was.
    pub(crate) fn fact(&self, fact: Fact) -> Result<Filed, String> {
        self.write(|written| Write::Fact(fact, written))
    }

    /// Have the receiver `receiver`'s error queue read empty and
    /// recorded, waiting up to [`WRITTEN_WITHIN`] to hear what it held.
    pub(crate) fn clear_errors(&self, receiver: String) -> Result<Cleared, String> {
        let queued = Cleared {
            receiver: receiver.clone(),
            removed: Vec::new(),
            end: Drain::Queued,
        };
        Ok(self
            .ask(|answer| LogRequest::ClearErrors(receiver, answer))?
            .unwrap_or(queued))
    }

    /// Have the receiver `receiver`'s alarm cleared and what had latched
    /// recorded, waiting up to [`WRITTEN_WITHIN`] to hear what it was.
    pub(crate) fn clear_alarm(&self, receiver: String) -> Result<AlarmCleared, String> {
        let queued = AlarmCleared {
            receiver: receiver.clone(),
            removed: Vec::new(),
            events: Vec::new(),
            end: AlarmEnd::Queued,
        };
        Ok(self
            .ask(|answer| LogRequest::ClearAlarm(receiver, answer))?
            .unwrap_or(queued))
    }

    fn write(&self, request: impl FnOnce(Written) -> Write) -> Result<Filed, String> {
        Ok(
            match self.ask(|written| LogRequest::Write(request(written)))? {
                Some(()) => Filed::Written,
                None => Filed::Queued,
            },
        )
    }

    /// Ask the log thread to do something, waiting up to
    /// [`WRITTEN_WITHIN`] for its answer: `None` when it was busy past
    /// that, and will do it when it gets to it.
    fn ask<T>(&self, request: impl FnOnce(Answer<T>) -> LogRequest) -> Result<Option<T>, String> {
        let (answer, outcome) = channel();
        self.requests
            .send(request(answer))
            .map_err(|_| "the log thread has stopped".to_owned())?;
        match outcome.recv_timeout(WRITTEN_WITHIN) {
            Ok(Ok(done)) => Ok(Some(done)),
            Ok(Err(why)) => Err(why),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => {
                Err("the log thread stopped before doing it".to_owned())
            }
        }
    }
}
