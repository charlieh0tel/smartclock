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
//! [`Port`] models in front of the simulator.

use std::io::Read;
use std::io::Write;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::time::Duration;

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

/// A port to a unit, recording what it is sent: the unit's, when
/// opened at its settings, else one hearing nothing.  While the unit's
/// time code runs it answers nothing, until sent `TIME_CODE_OFF`.
struct Port {
    /// The unit, at the settings it is at.
    unit: Option<SimTransport>,
    /// Whether its time code runs.
    time_code: Arc<AtomicBool>,
    record: Record,
    /// The line being sent, up to its terminator.
    partial: String,
}

impl Read for Port {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match &mut self.unit {
            Some(unit) if !self.time_code.load(Ordering::SeqCst) => unit.read(buf),
            _ => Ok(0),
        }
    }
}

impl Write for Port {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.partial.push_str(&String::from_utf8_lossy(buf));
        while let Some(at) = self.partial.find('\n') {
            let line: String = self.partial.drain(..=at).collect();
            let line = line.trim_end_matches(['\r', '\n']).to_owned();
            self.record.lines.lock().expect("lines").push(line.clone());
            let Some(unit) = &mut self.unit else {
                continue;
            };
            if !self.time_code.load(Ordering::SeqCst) {
                unit.write_all(format!("{line}\r\n").as_bytes())?;
            } else if line == TIME_CODE_OFF {
                self.time_code.store(false, Ordering::SeqCst);
                // The prompt the unit gives once it answers again.
                unit.write_all(b"\r\n")?;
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
    let record = record.clone();
    move |tried: &Settings| {
        let line = (tried.baud, tried.framing);
        record.opened.lock().expect("opened").push(line);
        Ok(Box::new(Port {
            unit: (line == at).then(|| unit.clone()),
            time_code: Arc::clone(&time_code),
            record: record.clone(),
            partial: String::new(),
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
