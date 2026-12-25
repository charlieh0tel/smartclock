//! Run directories, fake daemons and the tool itself, for the tests
//! that run `smartclock-cli` against daemons.

use std::io::BufRead as _;
use std::io::BufReader;
use std::io::Write as _;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Output;
use std::sync::Arc;
use std::sync::Mutex;

use jiff::Timestamp;
use smartclock::link;
use smartclock::protocol::AlarmCleared;
use smartclock::protocol::AlarmEnd;
use smartclock::protocol::CHECKS_RECEIVER_SERIAL;
use smartclock::protocol::CLEARS_ALARM;
use smartclock::protocol::Cleared;
use smartclock::protocol::Drain;
use smartclock::protocol::EventRead;
use smartclock::protocol::Message;
use smartclock::protocol::Op;
use smartclock::protocol::QueueEntry;
use smartclock::protocol::Request;
use smartclock::screen::Screen;
use smartclock::snapshot::Freshness;
use smartclock::snapshot::Snapshot;
use smartclock::snapshot::Tier;
use smartclock::types::AlarmCondition;
use smartclock::types::ErrorEntry;
use smartclock::types::HardwareCondition;
use smartclock::types::HoldoverWaitReason;
use smartclock::types::LastStart;
use smartclock::types::OperationCondition;
use smartclock::types::PowerupCondition;
use smartclock::types::SmartClockMode;
use smartclock::warning::Warning;
use smartclock::wire::Reading;

/// A run directory of the test's own, removed on drop.
pub(crate) struct RunDir(pub(crate) PathBuf);

impl RunDir {
    pub(crate) fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("smartclock-cli-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a run directory");
        Self(dir)
    }

    /// An instance directory, made, and where its socket goes.
    pub(crate) fn instance(&self, name: &str) -> PathBuf {
        let dir = self.0.join(name);
        std::fs::create_dir_all(&dir).expect("an instance directory");
        dir.join("socket")
    }

    pub(crate) fn path(&self) -> &str {
        self.0.to_str().expect("a UTF-8 path")
    }
}

impl Drop for RunDir {
    fn drop(&mut self) {
        // A shut instance directory has to be opened to be removed.
        if let Ok(entries) = std::fs::read_dir(&self.0) {
            for entry in entries.flatten() {
                let _ =
                    std::fs::set_permissions(entry.path(), std::fs::Permissions::from_mode(0o700));
            }
        }
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A daemon that answers as smartclockd does, from what it is set up
/// with, and runs every query, note and fact it is sent without
/// checking anything.
pub(crate) struct Fake {
    /// The `*IDN?` it is attached to; empty for none yet.
    pub(crate) identity: &'static str,
    /// Its latest reading's.
    pub(crate) freshness: Freshness,
    /// Whether its `info` says it checks a request's receiver serial,
    /// as a daemon older than that does not.
    pub(crate) checks: bool,
    /// The port its `info` says it holds; `None` for a daemon too old
    /// to say.
    pub(crate) device: Option<&'static str>,
    /// What its receiver's error queue holds for `clear-error` and
    /// `clear-alarm`.
    pub(crate) queue: Vec<ErrorEntry>,
    /// What `clear-alarm` reads from the event registers, and how it
    /// ends; `None` for a daemon too old to know the request.
    pub(crate) alarm: Option<(Vec<EventRead>, AlarmEnd)>,
    /// Its latest reading's alarm condition; `None` for one not read
    /// yet.
    pub(crate) alarm_condition: Option<AlarmCondition>,
    /// Its latest reading's hardware condition register; `None` for
    /// one not read yet.
    pub(crate) hardware: Option<HardwareCondition>,
    /// What it answers a status screen read with: the screen, or the
    /// reason it refuses.
    pub(crate) screen: Result<Screen, &'static str>,
    /// Its latest reading's operation and power-up condition registers;
    /// `None` for ones not read yet.
    pub(crate) conditions: Option<(OperationCondition, PowerupCondition)>,
    /// How its receiver last started, by its log.
    pub(crate) last_start: Option<LastStart>,
    /// Its latest reading's mode and wait reason; `None` for ones not
    /// read yet.
    pub(crate) loop_state: Option<(SmartClockMode, HoldoverWaitReason)>,
    /// What it warns of.
    pub(crate) warnings: Vec<Warning>,
}

/// Every request a fake daemon was sent, in order.
pub(crate) type Asked = Arc<Mutex<Vec<Op>>>;

impl Fake {
    /// A current daemon attached to `identity`, its receiver answering.
    pub(crate) fn attached(identity: &'static str) -> Self {
        Self {
            identity,
            freshness: Freshness::Live,
            checks: true,
            device: None,
            queue: vec![ErrorEntry {
                code: -113,
                message: "Undefined header".to_owned(),
            }],
            alarm: Some((Vec::new(), AlarmEnd::Clear)),
            alarm_condition: None,
            hardware: None,
            screen: Ok(Screen::default()),
            conditions: None,
            last_start: None,
            loop_state: None,
            warnings: Vec::new(),
        }
    }

    /// Listen at `socket`.
    pub(crate) fn serve(self, socket: &Path) -> Asked {
        let listener = link::listen(socket).expect("listen");
        let asked = Asked::default();
        let log = Arc::clone(&asked);
        std::thread::spawn(move || {
            while let Ok(stream) = listener.accept() {
                let Ok(mut writer) = stream.try_clone() else {
                    continue;
                };
                for line in BufReader::new(stream).lines() {
                    let Ok(line) = line else { break };
                    let Ok(request) = serde_json::from_str::<Request>(&line) else {
                        break;
                    };
                    log.lock().expect("log").push(request.op.clone());
                    let reply = match self.answer(&request.op) {
                        Ok(value) => Message::ok(request.id, value),
                        Err(why) => Message::err(request.id, why),
                    };
                    let text = serde_json::to_string(&reply).expect("reply");
                    if writeln!(writer, "{text}").is_err() {
                        break;
                    }
                }
            }
        });
        asked
    }

    fn answer(&self, op: &Op) -> Result<serde_json::Value, &'static str> {
        Ok(match op {
            Op::Info if self.checks => serde_json::json!({
                "identity": self.identity,
                "device": self.device,
                CHECKS_RECEIVER_SERIAL: true,
                CLEARS_ALARM: self.alarm.is_some(),
            }),
            Op::Info => serde_json::json!({ "identity": self.identity }),
            Op::Latest => {
                let mut snapshot = Snapshot::new(Timestamp::now());
                snapshot.freshness = self.freshness;
                snapshot.hardware = self.hardware;
                snapshot.alarm = self.alarm_condition;
                snapshot.operation = self.conditions.map(|(operation, _)| operation);
                snapshot.powerup = self.conditions.map(|(_, powerup)| powerup);
                snapshot.last_start = self.last_start;
                snapshot.mode = self.loop_state.map(|(mode, _)| mode);
                snapshot.holdover_waiting = self.loop_state.map(|(_, waiting)| waiting);
                snapshot.warnings.clone_from(&self.warnings);
                if self.freshness != Freshness::Live {
                    snapshot.polled.failed(Tier::Fast, "no prompt within 5s");
                }
                serde_json::to_value(Reading::from(&snapshot)).expect("reading")
            }
            Op::Query { .. } => serde_json::json!({ "lines": ["+0"] }),
            Op::Note { .. } | Op::Fact { .. } => {
                serde_json::json!({ "receiver": self.identity, "written": true })
            }
            Op::Status => serde_json::json!({ "screen": self.screen.clone()? }),
            Op::ClearErrors { .. } => serde_json::to_value(Cleared {
                receiver: self.identity.to_owned(),
                removed: self.queue.iter().cloned().map(QueueEntry::Entry).collect(),
                end: Drain::Empty,
            })
            .expect("cleared"),
            Op::ClearAlarm { .. } => {
                let (events, end) = self.alarm.clone().ok_or("unknown variant")?;
                serde_json::to_value(AlarmCleared {
                    receiver: self.identity.to_owned(),
                    removed: self.queue.iter().cloned().map(QueueEntry::Entry).collect(),
                    events,
                    end,
                })
                .expect("alarm cleared")
            }
        })
    }
}

/// Run `smartclock-cli` with `args`, none of its settings taken from
/// the environment.
pub(crate) fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_smartclock-cli"))
        .env_remove("SMARTCLOCK_SERIAL")
        .env_remove("SMARTCLOCK_DEVICE")
        .args(args)
        .output()
        .expect("run the tool")
}
