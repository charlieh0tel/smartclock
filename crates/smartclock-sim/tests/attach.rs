//! Opening a receiver at line settings other than the configured ones.
//!
//! The simulator has no line settings, so each test gives it only the
//! settings the "unit" is really at; every other attempt gets a port
//! that hears nothing, which is what a receiver at the wrong framing
//! looks like from here.  What the wrong framing leaves behind -- the
//! garbled bytes the receiver queued as errors -- is seeded into the
//! simulator's queue.
//!
//! A Z3816A whose port carries its time code hears what it is sent and
//! answers nothing until sent `:PTIMe:TCODe:CONTinuous OFF`, which a
//! [`Port`] models in front of the simulator: the frames it streams
//! meanwhile, and the garbled bytes a port at the wrong settings leaves
//! in its input line, which spoil the next line it completes.

use std::collections::VecDeque;
use std::io::Read;
use std::io::Write;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::time::Duration;
use std::time::Instant;

use smartclock::attach::FALLBACKS;
use smartclock::attach::TIME_CODE_OFF;
use smartclock::attach::attach_with;
use smartclock::error::Error;
use smartclock::session::Config;
use smartclock::transport::Address;
use smartclock::transport::Transport;
use smartclock::transport::serial::Settings;
use smartclock::types::BaudRate;
use smartclock::types::Framing;
use smartclock_sim::receiver::Receiver;
use smartclock_sim::transport::SimTransport;

/// A port with nothing on the other end that understands it.
struct Deaf;

impl Read for Deaf {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        Ok(0)
    }
}

impl Write for Deaf {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Transport for Deaf {
    fn describe(&self) -> String {
        "a port hearing nothing".to_owned()
    }
}

/// Quick to give up, since every wrong setting costs one timeout.
fn quick() -> Config {
    Config {
        timeout: Duration::from_millis(300),
        idle: Duration::from_millis(20),
        ..Config::default()
    }
}

fn configured(baud: BaudRate, framing: Framing) -> Settings {
    Settings {
        device: Address::parse("/dev/ttyUSB-test"),
        baud,
        framing,
        ..Settings::default()
    }
}

/// An opener for a unit really at `at`, holding `receiver`.
fn unit_at(
    at: (BaudRate, Framing),
    receiver: Receiver,
) -> impl FnMut(&Settings) -> smartclock::error::Result<Box<dyn Transport + Send>> {
    let mut receiver = Some(receiver);
    move |tried: &Settings| {
        Ok(if (tried.baud, tried.framing) == at {
            Box::new(SimTransport::new(
                receiver.take().expect("opened once at the right settings"),
            )) as Box<dyn Transport + Send>
        } else {
            Box::new(Deaf)
        })
    }
}

/// Every line sent to a unit, on every port opened to it, and the
/// settings each port was opened at.
#[derive(Debug, Default, Clone)]
struct Record {
    lines: Arc<Mutex<Vec<String>>>,
    opened: Arc<Mutex<Vec<(BaudRate, Framing)>>>,
}

impl Record {
    fn lines(&self) -> Vec<String> {
        self.lines.lock().expect("lines").clone()
    }

    fn opened(&self) -> Vec<(BaudRate, Framing)> {
        self.opened.lock().expect("opened").clone()
    }

    /// How many times the time code was told to stop.
    fn time_code_offs(&self) -> usize {
        self.lines()
            .iter()
            .filter(|line| *line == TIME_CODE_OFF)
            .count()
    }
}

/// A time code frame, 17 bytes and a CR, as a Z3816A sent one on the
/// bench.
const FRAME: &[u8] = b"\x02\x06\x03\x05\x06\x02\x01\x04\x05\x01\x08\x01\x08\x00\x00@\x00\r";

/// How often the time code sends a frame: once a second on the unit,
/// here shorter than `quick`'s timeout, so a frame arrives while each
/// answer is awaited, and longer than its idle, so the line goes quiet
/// between frames as it does on the unit.
const FRAME_PERIOD: Duration = Duration::from_millis(100);

/// What a Z3816A on the bench queued for a line completed after
/// garbled bytes.
const GARBLED_LINE: (i32, &str) = (-101, "Invalid character");

/// A port to a unit, recording what it is sent: the unit's, when
/// opened at its settings, else one hearing nothing.  While the unit's
/// time code runs it sends a frame each `FRAME_PERIOD` and echoes but
/// answers nothing, until sent `TIME_CODE_OFF`, whose echo it follows
/// with one more frame and then its prompt, as on the bench.  Bytes
/// sent at other settings reach the unit as garbage in its input line,
/// and the next line it completes is refused.
struct Port {
    /// The unit, at the settings it is at.
    unit: Option<SimTransport>,
    /// Whether its time code runs.
    time_code: Arc<AtomicBool>,
    /// Whether its input line holds garbled bytes.
    garbled: Arc<AtomicBool>,
    record: Record,
    /// The line being sent, up to its terminator.
    partial: String,
    /// What the unit sent while its time code ran, not yet read.
    held: VecDeque<u8>,
    /// When the time code last sent a frame.
    framed: Instant,
}

impl Port {
    /// Handle one complete line from the host at the unit's settings.
    fn complete(
        unit: &mut SimTransport,
        line: &str,
        time_code: &AtomicBool,
        garbled: &AtomicBool,
        held: &mut VecDeque<u8>,
    ) -> std::io::Result<()> {
        let running = time_code.load(Ordering::SeqCst);
        if running {
            held.extend(format!("{line}\r\n").as_bytes());
        }
        if garbled.swap(false, Ordering::SeqCst) {
            let (code, message) = GARBLED_LINE;
            unit.receiver()
                .lock()
                .expect("receiver")
                .queue_error(code, message);
            if !running {
                unit.write_all(b"\r\n")?;
            }
        } else if !running {
            unit.write_all(format!("{line}\r\n").as_bytes())?;
        } else if line == TIME_CODE_OFF {
            time_code.store(false, Ordering::SeqCst);
            held.extend(FRAME);
            // The prompt alone, its line already echoed.
            unit.clone().with_echo(false).write_all(b"\r\n")?;
        }
        Ok(())
    }
}

impl Read for Port {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let Some(unit) = &mut self.unit else {
            return Ok(0);
        };
        let running = self.time_code.load(Ordering::SeqCst);
        if running && self.framed.elapsed() >= FRAME_PERIOD {
            self.held.extend(FRAME);
            self.framed = Instant::now();
        }
        if !self.held.is_empty() {
            let n = buf.len().min(self.held.len());
            for (slot, byte) in buf.iter_mut().zip(self.held.drain(..n)) {
                *slot = byte;
            }
            return Ok(n);
        }
        if running { Ok(0) } else { unit.read(buf) }
    }
}

impl Write for Port {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.unit.is_none() && !buf.is_empty() {
            self.garbled.store(true, Ordering::SeqCst);
        }
        self.partial.push_str(&String::from_utf8_lossy(buf));
        while let Some(at) = self.partial.find('\n') {
            let line: String = self.partial.drain(..=at).collect();
            let line = line.trim_end_matches(['\r', '\n']).to_owned();
            self.record.lines.lock().expect("lines").push(line.clone());
            if let Some(unit) = &mut self.unit {
                Self::complete(unit, &line, &self.time_code, &self.garbled, &mut self.held)?;
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Transport for Port {
    fn describe(&self) -> String {
        "a recorded port".to_owned()
    }
}

/// An opener for `unit` really at `at`, its time code running or not,
/// recording into `record`.
fn recorded_at(
    at: (BaudRate, Framing),
    unit: Receiver,
    time_code: bool,
    record: &Record,
) -> impl FnMut(&Settings) -> smartclock::error::Result<Box<dyn Transport + Send>> {
    let unit = SimTransport::new(unit);
    let time_code = Arc::new(AtomicBool::new(time_code));
    let garbled = Arc::new(AtomicBool::new(false));
    let record = record.clone();
    move |tried: &Settings| {
        let line = (tried.baud, tried.framing);
        record.opened.lock().expect("opened").push(line);
        Ok(Box::new(Port {
            unit: (line == at).then(|| unit.clone()),
            time_code: Arc::clone(&time_code),
            garbled: Arc::clone(&garbled),
            record: record.clone(),
            partial: String::new(),
            held: VecDeque::new(),
            framed: Instant::now(),
        }) as Box<dyn Transport + Send>)
    }
}

/// A Z3816A: the Z3801A's tree under its own identity, echoing.
fn z3816a() -> Receiver {
    let mut unit = Receiver::z3801a();
    unit.identity = "HEWLETT-PACKARD,Z3816A,0000A00000,4001-A".to_owned();
    unit.echo = true;
    unit
}

#[test]
fn a_z3816a_sending_its_time_code_is_identified_once_it_is_turned_off() {
    let at = (BaudRate::B19200, Framing::EightNone);
    let settings = configured(at.0, at.1);
    let record = Record::default();
    let attached = attach_with(
        &settings,
        &quick(),
        recorded_at(at, z3816a(), true, &record),
    )
    .expect("identified");
    assert_eq!(attached.device.identity().model, "Z3816A");
    assert!(attached.time_code_off);
    assert!(!attached.probed);
    assert_eq!(record.time_code_offs(), 1);
    // Every setting is tried without it first.
    let opened = record.opened();
    assert_eq!(opened.len(), FALLBACKS.len() + 1, "{opened:?}");
    assert_eq!(opened.first(), Some(&at));
    assert_eq!(opened.last(), Some(&at));
    let report = attached.probe_report(&settings).expect("a report");
    assert!(
        report.ends_with(&format!("until sent {TIME_CODE_OFF}")),
        "{report}"
    );
}

#[test]
fn a_z3816a_at_other_settings_is_sent_it_at_each_setting_in_turn() {
    let at = (BaudRate::B19200, Framing::SevenOdd);
    // The first fallback, so each fallback's place is its place in turn.
    let settings = configured(FALLBACKS[0].0, FALLBACKS[0].1);
    let record = Record::default();
    let attached = attach_with(
        &settings,
        &quick(),
        recorded_at(at, z3816a(), true, &record),
    )
    .expect("identified");
    assert_eq!((attached.baud, attached.framing), at);
    assert!(attached.probed && attached.time_code_off);
    let place = FALLBACKS
        .iter()
        .position(|line| *line == at)
        .expect("a fallback");
    assert_eq!(record.time_code_offs(), place + 1);
    let report = attached.probe_report(&settings).expect("a report");
    assert!(
        report.contains(&format!("found it at 19200 7O1 once sent {TIME_CODE_OFF}")),
        "{report}"
    );
}

#[test]
fn a_z3816a_at_9600_left_garbled_by_the_probe_is_identified() {
    // As on the bench: configured for 19200 8N1, the unit at 9600 8N1,
    // and every setting before it sends its garbage into the unit's
    // input line.
    let configured_at = (BaudRate::B19200, Framing::EightNone);
    let at = (BaudRate::B9600, Framing::EightNone);
    let settings = configured(configured_at.0, configured_at.1);
    let record = Record::default();
    let attached = attach_with(
        &settings,
        &quick(),
        recorded_at(at, z3816a(), true, &record),
    )
    .expect("identified");
    assert_eq!((attached.baud, attached.framing), at);
    assert!(attached.probed && attached.time_code_off);
    assert_eq!(attached.device.identity().model, "Z3816A");
    let report = attached.probe_report(&settings).expect("a report");
    assert!(
        report.contains(&format!("found it at 9600 8N1 once sent {TIME_CODE_OFF}")),
        "{report}"
    );
}

#[test]
fn settings_answered_with_a_garbled_identity_are_sent_it_too() {
    let at = (BaudRate::B19200, Framing::EightNone);
    let mut unit = z3816a();
    unit.garbled.push("*IDN?".to_owned());
    let record = Record::default();
    let result = attach_with(
        &configured(at.0, at.1),
        &quick(),
        recorded_at(at, unit, false, &record),
    );
    let error = result.err().expect("never an identity");
    assert!(matches!(error, Error::Parse { .. }), "{error:?}");
    let opened = record.opened();
    let (_, time_code_off) = opened.split_at(FALLBACKS.len());
    assert_eq!(time_code_off.first(), Some(&at), "{opened:?}");
}

#[test]
fn receivers_that_answer_are_never_sent_the_time_code_off() {
    let configured_at = (BaudRate::B19200, Framing::EightNone);
    let other = (BaudRate::B19200, Framing::SevenOdd);
    let units = [
        (Receiver::default(), configured_at),
        (Receiver::z3801a(), other),
        (Receiver::z3817a(), other),
    ];
    for (unit, at) in units {
        let model = unit.identity.clone();
        let record = Record::default();
        let attached = attach_with(
            &configured(configured_at.0, configured_at.1),
            &quick(),
            recorded_at(at, unit, false, &record),
        )
        .unwrap_or_else(|e| panic!("{model}: {e}"));
        assert!(!attached.time_code_off, "{model}");
        assert_eq!(record.time_code_offs(), 0, "{model}: {:?}", record.lines());
    }
}

#[test]
fn a_unit_at_other_settings_is_found_and_its_probe_errors_drained() {
    let mut receiver = Receiver::default();
    // What garbled bytes at the wrong framing leave behind.
    receiver.queue_error(-102, "Syntax error");
    receiver.queue_error(-113, "Undefined header");
    let at = (BaudRate::B19200, Framing::SevenOdd);
    let attached = attach_with(
        &configured(BaudRate::B19200, Framing::EightNone),
        &quick(),
        unit_at(at, receiver),
    )
    .expect("found at 7O1");
    assert_eq!((attached.baud, attached.framing), at);
    assert!(attached.probed);
    assert_eq!(attached.discarded, 2);
    let settings = configured(BaudRate::B19200, Framing::EightNone);
    let report = attached.probe_report(&settings).expect("a probe to report");
    assert!(report.contains("found it at 19200 7O1"), "{report}");
    assert_eq!(attached.device.identity().model, "58503A");
}

#[test]
fn a_unit_at_its_configured_settings_is_opened_as_before() {
    let mut receiver = Receiver::default();
    // Already there, and the daemon's to journal: not drained.
    receiver.queue_error(-313, "Calibration memory lost");
    let at = (BaudRate::B9600, Framing::EightNone);
    let attached = attach_with(&configured(at.0, at.1), &quick(), unit_at(at, receiver))
        .expect("opened at the configured settings");
    assert!(!attached.probed);
    assert_eq!(attached.discarded, 0);
    assert!(attached.probe_report(&configured(at.0, at.1)).is_none());
}

#[test]
fn a_unit_answering_at_no_settings_reports_the_configured_attempt() {
    let settings = configured(BaudRate::B19200, Framing::EightNone);
    let mut opened = Vec::new();
    let result = attach_with(&settings, &quick(), |tried: &Settings| {
        opened.push((tried.baud, tried.framing));
        Ok(Box::new(Deaf) as Box<dyn Transport + Send>)
    });
    let error = result.err().expect("no settings answered");
    assert!(matches!(error, Error::Timeout { .. }), "{error:?}");
    assert_eq!(opened[0], (settings.baud, settings.framing));
    // Each setting once as it is, then once more with the time code
    // told to stop.
    let (plain, time_code_off) = opened.split_at(FALLBACKS.len());
    assert_eq!(plain, time_code_off, "{opened:?}");
}

#[test]
fn a_port_that_will_not_open_is_not_probed() {
    let mut opened = 0;
    let result = attach_with(
        &configured(BaudRate::B19200, Framing::EightNone),
        &quick(),
        |_: &Settings| -> smartclock::error::Result<Box<dyn Transport + Send>> {
            opened += 1;
            Err(Error::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "no such device",
            )))
        },
    );
    assert!(result.is_err());
    assert_eq!(opened, 1);
}
