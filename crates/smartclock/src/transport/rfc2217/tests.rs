use std::collections::VecDeque;
use std::io::Read;
use std::io::Write;
use std::time::Duration;
use std::time::Instant;

use rfc2217::PortSettings;
use rfc2217::Server;
use rfc2217::ServerEvent;

use super::BINARY;
use super::DO;
use super::Direction;
use super::IAC;
use super::Rfc2217Error;
use super::Rfc2217Transport;
use super::SB;
use super::SE;
use super::WILL;
use super::WONT;
use crate::error::Error;
use crate::transport::LineControl;
use crate::transport::Transport;
use crate::types::BaudRate;
use crate::types::Framing;

/// COM-PORT-OPTION's code (RFC 2217).
const COM_PORT: u8 = 44;
/// NOTIFY-MODEMSTATE from a server (RFC 2217: 7, plus 100 server to
/// client).
const NOTIFY_MODEMSTATE: u8 = 107;

/// An in-memory connection to an RFC 2217 server, the crate's own,
/// handing the client at most `chunk` bytes a read so that every Telnet
/// sequence is split every way.
#[derive(Debug)]
struct Wire {
    /// The server's protocol state.
    server: Server,
    /// What the server has sent and the client not yet read.
    to_client: VecDeque<u8>,
    /// The most a read returns.
    chunk: usize,
    /// The serial bytes that reached the server's port.
    at_port: Vec<u8>,
    /// Everything the client wrote, as on the wire.
    sent: Vec<u8>,
    /// The breaks the server was asked for, set and cleared, and when.
    breaks: Vec<(bool, Instant)>,
    /// Sequences in the server's answers replaced by others, as a
    /// server that answers otherwise, or not at all, would send them.
    rewrite: Vec<(Vec<u8>, Vec<u8>)>,
}

impl Wire {
    fn new(chunk: usize) -> Self {
        let mut server = Server::new(PortSettings::default());
        let to_client = server.take_output().into();
        Self {
            server,
            to_client,
            chunk,
            at_port: Vec::new(),
            sent: Vec::new(),
            breaks: Vec::new(),
            rewrite: Vec::new(),
        }
    }

    /// The port sends `bytes` toward the client.
    fn port_sends(&mut self, bytes: &[u8]) {
        self.server.write_data(bytes);
        self.to_client.extend(self.server.take_output());
    }
}

impl Read for Wire {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.to_client.is_empty() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        let n = buf.len().min(self.chunk).min(self.to_client.len());
        buf.iter_mut()
            .zip(self.to_client.drain(..n))
            .for_each(|(to, from)| *to = from);
        Ok(n)
    }
}

impl Write for Wire {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.sent.extend(buf);
        self.at_port.extend(self.server.receive(buf));
        while let Some(event) = self.server.poll_event() {
            if let ServerEvent::Break(on) = event {
                self.breaks.push((on, Instant::now()));
            }
        }
        let mut output = self.server.take_output();
        for (from, to) in &self.rewrite {
            output = replace(&output, from, to);
        }
        self.to_client.extend(output);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// `bytes` with each `from` in it replaced by `to`.
fn replace(bytes: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut rest = bytes;
    while !rest.is_empty() {
        if rest.starts_with(from) {
            out.extend_from_slice(to);
            rest = &rest[from.len()..];
        } else {
            out.push(rest[0]);
            rest = &rest[1..];
        }
    }
    out
}

/// A server's answer to a COM-PORT-OPTION command, `code` plus 100
/// (RFC 2217), with `value`.
fn answer(code: u8, value: u8) -> Vec<u8> {
    vec![IAC, SB, COM_PORT, code + SERVER_CODE, value, IAC, SE]
}

/// What a server adds to a command's code in its answer (RFC 2217).
const SERVER_CODE: u8 = 100;
/// SET-DATASIZE, SET-PARITY and SET-CONTROL (RFC 2217).
const SET_DATASIZE: u8 = 2;
const SET_PARITY: u8 = 3;
const SET_CONTROL: u8 = 5;
/// SET-PARITY's NONE and ODD, and SET-CONTROL's BREAK-ON (RFC 2217).
const PARITY_NONE: u8 = 1;
const PARITY_ODD: u8 = 2;
const BREAK_ON: u8 = 5;

/// Read until `want` bytes have come, or the wire is empty.
fn read_all(transport: &mut Rfc2217Transport<Wire>, want: usize) -> Vec<u8> {
    let mut got: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 64];
    while got.len() < want && !transport.stream.to_client.is_empty()
        || !transport.pending.is_empty()
    {
        let n = transport.read(&mut chunk).expect("a read");
        got.extend(&chunk[..n]);
    }
    got
}

fn opened(chunk: usize) -> Rfc2217Transport<Wire> {
    Rfc2217Transport::over(
        Wire::new(chunk),
        "bridge:2217",
        BaudRate::B19200,
        Framing::SevenOdd,
    )
    .expect("the server takes the settings")
}

#[test]
fn the_server_takes_the_settings_however_its_answers_are_split() {
    for chunk in [1, 2, 3, 7, 1024] {
        let transport = opened(chunk);
        let at_server = transport.stream.server.settings();
        assert_eq!(at_server.baud_rate, 19200);
        assert_eq!(at_server.data_bits, rfc2217::DataBits::Seven);
        assert_eq!(at_server.parity, rfc2217::Parity::Odd);
        assert_eq!(at_server.stop_bits, rfc2217::StopBits::One);
        assert_eq!(at_server.flow_control, rfc2217::FlowControl::None);
        assert_eq!(transport.describe(), "rfc2217://bridge:2217 at 19200 7O1");
    }
}

#[test]
fn an_ff_data_byte_passes_each_way_escaped_on_the_wire() {
    for chunk in [1, 2, 1024] {
        let mut transport = opened(chunk);
        let before = transport.stream.sent.len();
        transport.write_all(b"x\xffy").unwrap();
        assert_eq!(transport.stream.at_port, b"x\xffy");
        assert_eq!(&transport.stream.sent[before..], b"x\xff\xffy");
        transport.stream.port_sends(b"A\xffB");
        assert_eq!(read_all(&mut transport, 3), b"A\xffB", "chunk {chunk}");
    }
}

#[test]
fn telnet_commands_split_across_reads_never_reach_the_reader() {
    for chunk in [1, 2, 3, 1024] {
        let mut transport = opened(chunk);
        transport.stream.to_client.extend(
            [
                b"a".as_slice(),
                &[IAC, SB, COM_PORT, NOTIFY_MODEMSTATE, 0x30, IAC, SE],
                b"b",
                &[IAC, WILL, BINARY],
                &[IAC, IAC],
                b"c",
            ]
            .concat(),
        );
        assert_eq!(read_all(&mut transport, 4), b"ab\xffc", "chunk {chunk}");
    }
}

#[test]
fn bytes_from_before_the_purge_are_not_read() {
    let mut wire = Wire::new(1024);
    wire.port_sends(b"sent at the old settings");
    let mut transport =
        Rfc2217Transport::over(wire, "bridge:2217", BaudRate::B9600, Framing::EightNone)
            .expect("the server takes the settings");
    assert!(read_all(&mut transport, 1).is_empty());
}

/// A server that answers the client's opening with `answer`, all at
/// once, and nothing after.
#[derive(Debug)]
struct Scripted(VecDeque<u8>);

impl Read for Scripted {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.0.is_empty() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        let n = buf.len().min(self.0.len());
        buf.iter_mut()
            .zip(self.0.drain(..n))
            .for_each(|(to, from)| *to = from);
        Ok(n)
    }
}

impl Write for Scripted {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_server_refusing_binary_is_named_with_the_direction() {
    let answer = [IAC, WONT, BINARY, IAC, DO, BINARY, IAC, DO, COM_PORT];
    let error = Rfc2217Transport::over(
        Scripted(answer.into_iter().collect()),
        "bridge:2217",
        BaudRate::B19200,
        Framing::EightNone,
    )
    .expect_err("BINARY refused");
    assert!(
        matches!(
            error,
            Error::Rfc2217(Rfc2217Error::BinaryRefused {
                direction: Direction::FromServer,
                ..
            })
        ),
        "{error:?}"
    );
}

#[test]
fn a_line_change_reaches_the_server_and_drops_what_came_before() {
    let mut transport = opened(1024);
    transport.stream.port_sends(b"sent at 7O1");
    transport
        .set_line(BaudRate::B9600, Framing::EightEven)
        .expect("the server takes 8E1");
    let at_server = transport.stream.server.settings();
    assert_eq!(at_server.baud_rate, 9600);
    assert_eq!(at_server.data_bits, rfc2217::DataBits::Eight);
    assert_eq!(at_server.parity, rfc2217::Parity::Even);
    assert!(read_all(&mut transport, 1).is_empty());
    assert_eq!(transport.describe(), "rfc2217://bridge:2217 at 9600 8E1");
}

#[test]
fn a_drain_waits_for_the_bytes_time_on_the_line_and_the_fifo() {
    let mut transport = opened(1024);
    // 192 characters of ten bits at 19200: a tenth of a second.
    let line = Duration::from_millis(100);
    let fifo = Duration::from_millis(30);
    let written = Instant::now();
    transport.write_all(&[b'x'; 192]).expect("written");
    transport.drain(fifo).expect("drained");
    assert!(written.elapsed() >= line + super::SERVER_ALLOWANCE + fifo);
    // Nothing more written: nothing more to wait for but the FIFO.
    let again = Instant::now();
    transport.drain(Duration::ZERO).expect("drained");
    assert!(again.elapsed() < line, "{:?}", again.elapsed());
}

#[test]
fn a_break_is_set_held_and_cleared_at_the_server() {
    let mut transport = opened(1024);
    let length = Duration::from_millis(20);
    transport.send_break(length).expect("a break");
    let breaks = &transport.stream.breaks;
    assert_eq!(
        breaks.iter().map(|&(on, _)| on).collect::<Vec<_>>(),
        [true, false]
    );
    assert!(breaks[1].1 - breaks[0].1 >= length);
    assert_eq!(transport.breaks, [true, false], "the server's answers");
}

#[test]
fn a_mismatch_names_every_setting_the_server_answered_otherwise() {
    // Answered a byte at a time, the data size's answer is whole while
    // the parity's is still on its way.
    let mut wire = Wire::new(1);
    wire.rewrite = vec![
        (answer(SET_DATASIZE, 7), answer(SET_DATASIZE, 8)),
        (
            answer(SET_PARITY, PARITY_ODD),
            answer(SET_PARITY, PARITY_NONE),
        ),
    ];
    let error = Rfc2217Transport::over(wire, "bridge:2217", BaudRate::B19200, Framing::SevenOdd)
        .expect_err("8N for 7O");
    let Error::Rfc2217(Rfc2217Error::Mismatched { answers, .. }) = error else {
        panic!("{error:?}");
    };
    let refused: Vec<_> = answers.iter().map(|answer| answer.setting).collect();
    assert_eq!(
        refused,
        [rfc2217::Setting::DataBits, rfc2217::Setting::Parity]
    );
}

#[test]
fn a_break_whose_setting_goes_unanswered_is_cleared_all_the_same() {
    let mut transport = opened(1024);
    transport.stream.rewrite = vec![(answer(SET_CONTROL, BREAK_ON), Vec::new())];
    let error = transport
        .send_break(Duration::from_millis(20))
        .expect_err("no answer to BREAK-ON");
    assert!(error.to_string().contains("BREAK-ON"), "{error}");
    assert_eq!(
        transport
            .stream
            .breaks
            .iter()
            .map(|&(on, _)| on)
            .collect::<Vec<_>>(),
        [true, false],
        "set and cleared at the server"
    );
}
