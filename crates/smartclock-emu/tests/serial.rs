//! The serial record (docs/emulator.md, "The serial record"): each byte
//! on the host port, either way, with its board time, on the 58503A
//! 3704 run deterministically.  On the default core, so only with
//! `mc683xx`.

#![cfg(feature = "mc683xx")]

mod common;

use common::HP58503A;
use common::Output;
use common::Scratch;
use common::run_receiver;
use common::script;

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

/// A serial record's fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Byte {
    cycle: u64,
    time: u64,
    sent: bool,
    byte: u8,
}

/// The serial record `line` holds, if it is one, its fields checked in
/// their order: on the host port.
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
    assert_eq!(values[2], "host", "{line}");
    let sent = match values[3] {
        "tx" => true,
        "rx" => false,
        other => panic!("a direction: {other}"),
    };
    let byte = values[4].strip_prefix("0x").expect("a hexadecimal byte");
    assert_eq!(byte.len(), 2, "{line}");
    Some(Byte {
        cycle: values[0].parse().expect("a cycle"),
        time: values[1].parse().expect("a time"),
        sent,
        byte: u8::from_str_radix(byte, 16).expect("a byte"),
    })
}

/// The session's run under `name`, with `options`, without the lines
/// naming the ports the system chose.
fn session(name: &str, options: &[&str]) -> Output {
    let eeprom = Scratch::new(name);
    let script = script(name, SESSION);
    let path = script.0.to_str().expect("a path");
    let (transcript, trace) = run_receiver(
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
