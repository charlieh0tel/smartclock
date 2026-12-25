//! The serial record (docs/emulator.md, "The serial record"): each byte
//! on the host port, either way, with its board time, and with
//! `gps-serial` each on the synthetic GPS engine's line, on the 58503A
//! 3704 run deterministically.  On the default core, so only with
//! `mc683xx`.

#![cfg(feature = "mc683xx")]

mod common;

use std::path::Path;

use common::HP58503A;
use common::Output;
use common::Receiver;
use common::Scratch;
use common::run_receiver;
use common::run_receiver_with_engine;
use common::script;
use motorola_oncore::framing::Deframer;
use motorola_oncore::message::MAX_COMMAND;
use motorola_oncore::message::MAX_RESPONSE;
use motorola_oncore::message::command_length;
use motorola_oncore::message::response_length;

/// The session: a command once the boot is done, then its answer.
const SESSION: &str = "# a command
at 10
send *IDN?
expect scpi >\\x20 within 5
";

/// The run's length, board seconds.
const LIMIT: &str = "12";

/// What the session sends, as the script's `send` puts it on the port.
const SENT: &[u8] = b"*IDN?\r\n";

/// Picoseconds a second.
const PICOSECONDS_PER_SECOND: u64 = 1_000_000_000_000;

/// The step's time, board seconds.
const SENT_AT: u64 = 10;

/// A frame's time on the GPS engine's line, picoseconds: ten bits at
/// 9600 baud, the VP's 8N1, to the picosecond below.
const GPS_FRAME: u64 = 10 * PICOSECONDS_PER_SECOND / 9600;

/// A serial record's fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Byte {
    port: &'static str,
    cycle: u64,
    time: u64,
    sent: bool,
    byte: u8,
}

/// The serial record `line` holds, if it is one, its fields checked in
/// their order: on the host port or the GPS engine's line.
fn byte(line: &str) -> Option<Byte> {
    let fields = line.strip_prefix("smartclock-emu: serial ")?;
    let values: Vec<&str> = fields
        .split(' ')
        .zip(["cycle", "time", "port", "dir", "byte"])
        .map(|(field, key)| {
            field
                .strip_prefix(key)
                .and_then(|rest| rest.strip_prefix('='))
                .unwrap_or_else(|| panic!("{key} in its place: {line}"))
        })
        .collect();
    assert_eq!(values.len(), 5, "{line}");
    let port = match values[2] {
        "host" => "host",
        "gps" => "gps",
        other => panic!("a port: {other}"),
    };
    let sent = match values[3] {
        "tx" => true,
        "rx" => false,
        other => panic!("a direction: {other}"),
    };
    let byte = values[4].strip_prefix("0x").expect("a hexadecimal byte");
    assert_eq!(byte.len(), 2, "{line}");
    Some(Byte {
        port,
        cycle: values[0].parse().expect("a cycle"),
        time: values[1].parse().expect("a time"),
        sent,
        byte: u8::from_str_radix(byte, 16).expect("a byte"),
    })
}

/// The synthetic engine's UTC at power-up, fixed, so that a run with it
/// repeats (docs/emulator.md, "Scripts").
const GPS_START: &str = "2026-10-22T12:00:00Z";

/// The session's run under `name`, with `options`, `--gps` serving the
/// engine's line to nobody, without the lines naming the ports the
/// system chose.
fn session(name: &str, options: &[&str]) -> Output {
    session_by(run_receiver, name, options)
}

/// The same with the synthetic engine.
fn engine_session(name: &str, options: &[&str]) -> Output {
    session_by(
        run_receiver_with_engine,
        name,
        &[&["--gps-start", GPS_START], options].concat(),
    )
}

/// The session's run under `name` by `run`, with `options`, without the
/// lines naming the ports the system chose.
fn session_by(run: fn(Receiver, &Path, &[&str]) -> Output, name: &str, options: &[&str]) -> Output {
    let eeprom = Scratch::new(name);
    let script = script(name, SESSION);
    let path = script.0.to_str().expect("a path");
    let (transcript, trace) = run(
        HP58503A,
        &eeprom.0,
        &[&["--script", path, "--stop-after", LIMIT], options].concat(),
    );
    let trace = trace
        .into_iter()
        .filter(|line| !line.contains(" port on "))
        .collect();
    (transcript, trace)
}

/// The bytes the port sent are the transcript, each after the last;
/// those the script gave are its `send`'s, together, at the end of the
/// slice its step is taken in, well within a millisecond of its time.  The run is the same twice, and the records move
/// nothing else in it.
#[test]
fn the_serial_records_are_the_ports_bytes() {
    let (transcript, trace) = session("serial-1", &["--trace", "serial"]);
    let bytes: Vec<Byte> = trace.iter().filter_map(|line| byte(line)).collect();
    assert!(bytes.iter().all(|byte| byte.port == "host"));
    let sent: Vec<&Byte> = bytes.iter().filter(|byte| byte.sent).collect();
    let given: Vec<&Byte> = bytes.iter().filter(|byte| !byte.sent).collect();

    assert_eq!(
        sent.iter().map(|byte| byte.byte).collect::<Vec<u8>>(),
        transcript
    );
    for pair in sent.windows(2) {
        assert!(pair[0].time < pair[1].time, "{pair:?}");
        assert!(pair[0].cycle < pair[1].cycle, "{pair:?}");
    }

    assert_eq!(
        given.iter().map(|byte| byte.byte).collect::<Vec<u8>>(),
        SENT
    );
    let step = SENT_AT * PICOSECONDS_PER_SECOND;
    assert!(given.iter().all(|byte| byte.time == given[0].time));
    assert!(
        (step..step + PICOSECONDS_PER_SECOND / 1000).contains(&given[0].time),
        "{:?}",
        given[0]
    );
    // the echo follows what it echoes
    let echo = sent
        .iter()
        .find(|byte| byte.time > given[0].time)
        .expect("an echo");
    assert_eq!(echo.byte, SENT[0]);

    let (transcript_again, trace_again) = session("serial-2", &["--trace", "serial"]);
    assert!(transcript == transcript_again, "the transcripts differ");
    assert!(trace == trace_again, "the traces differ");

    let (untraced_transcript, untraced) = session("serial-3", &[]);
    assert!(transcript == untraced_transcript);
    let without: Vec<&String> = trace
        .iter()
        .filter(|line| byte(line).is_none() && !line.starts_with("# mc683xx trace"))
        .collect();
    assert!(
        without == untraced.iter().collect::<Vec<_>>(),
        "the serial records moved the run"
    );
}

/// The frames `bytes` make, deframed with `deframer`: each frame's ID,
/// and whether every byte was in a frame that checked.
fn frames<const N: usize>(mut deframer: Deframer<N>, bytes: &[u8]) -> (Vec<[u8; 2]>, bool) {
    let mut ids = Vec::new();
    let mut whole = true;
    for &byte in bytes {
        match deframer.push(byte) {
            Some(Ok(frame)) => ids.push(frame.id().bytes()),
            Some(Err(_)) => whole = false,
            None => {}
        }
    }
    (ids, whole)
}

/// With `gps-serial`, the GPS engine's line's bytes are records of their
/// own port: the firmware's whole Oncore commands and the engine's whole
/// answers, each direction a frame apart or more, an answer starting
/// once the command it answers has ended.  The run is the same twice,
/// and its host port's records and the rest are a run's with `serial`
/// alone.
#[test]
fn the_gps_serial_records_are_the_engines_lines_bytes() {
    let both = ["--trace", "serial,gps-serial"];
    let (transcript, trace) = engine_session("gps-serial-1", &both);
    let records: Vec<Byte> = trace.iter().filter_map(|line| byte(line)).collect();
    let line: Vec<&Byte> = records.iter().filter(|byte| byte.port == "gps").collect();
    let commands: Vec<&Byte> = line.iter().copied().filter(|byte| byte.sent).collect();
    let answers: Vec<&Byte> = line.iter().copied().filter(|byte| !byte.sent).collect();
    for direction in [&commands, &answers] {
        for pair in direction.windows(2) {
            assert!(pair[1].time - pair[0].time >= GPS_FRAME, "{pair:?}");
        }
    }
    for pair in line.windows(2) {
        assert!(pair[0].time <= pair[1].time, "{pair:?}");
    }
    let (sent, whole) = frames(
        Deframer::<MAX_COMMAND>::new(command_length),
        &commands.iter().map(|byte| byte.byte).collect::<Vec<u8>>(),
    );
    assert!(whole && !sent.is_empty(), "{sent:?}");
    let (answered, whole) = frames(
        Deframer::<MAX_RESPONSE>::new(response_length),
        &answers.iter().map(|byte| byte.byte).collect::<Vec<u8>>(),
    );
    assert!(whole && !answered.is_empty(), "{answered:?}");
    // the first command's last byte read, a frame after its start bit,
    // before the first answer's start bit
    let first_command_end = commands
        .iter()
        .find(|byte| byte.byte == b'\n')
        .expect("a command's end")
        .time
        + GPS_FRAME;
    assert!(answers[0].time >= first_command_end, "{:?}", answers[0]);

    let (transcript_again, trace_again) = engine_session("gps-serial-2", &both);
    assert!(transcript == transcript_again, "the transcripts differ");
    assert!(trace == trace_again, "the traces differ");

    let (serial_transcript, serial) = engine_session("gps-serial-3", &["--trace", "serial"]);
    assert!(transcript == serial_transcript);
    let without: Vec<&String> = trace
        .iter()
        .filter(|line| byte(line).is_none_or(|byte| byte.port != "gps"))
        .collect();
    assert!(
        without == serial.iter().collect::<Vec<_>>(),
        "the GPS line's records moved the run or the host port's records"
    );
}
