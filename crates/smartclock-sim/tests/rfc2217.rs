//! Attaching to a receiver behind an RFC 2217 serial server.
//!
//! The server here is the simulator's own (`net::serve_rfc2217`), and
//! it plays a real line: the receiver hears the client, and the
//! client hears the receiver, only while the client has asked for the
//! line settings the receiver is at.  At any others nothing passes, so
//! the attach probe, which states every setting, has to find them.

use std::io::Read;
use std::io::Write;
use std::net::SocketAddr;
use std::net::TcpListener;
use std::net::TcpStream;
use std::time::Duration;

use rfc2217::Setting;
use smartclock::attach::attach;
use smartclock::error::Error;
use smartclock::session::Config;
use smartclock::transport::Address;
use smartclock::transport::rfc2217::Rfc2217Error;
use smartclock::transport::rfc2217::port_settings;
use smartclock::transport::serial::Settings;
use smartclock::types::BaudRate;
use smartclock::types::Framing;
use smartclock_sim::net::serve_rfc2217;
use smartclock_sim::receiver::Receiver;
use smartclock_sim::transport::SimTransport;

/// Telnet's interpret-as-command, subnegotiation begin and end, DO and
/// DONT, and WILL (RFC 854).
const IAC: u8 = 255;
const SB: u8 = 250;
const SE: u8 = 240;
const WILL: u8 = 251;
const DO: u8 = 253;
const DONT: u8 = 254;
/// The BINARY option (RFC 856).
const BINARY: u8 = 0;
/// COM-PORT-OPTION, and its SET-BAUDRATE answer (RFC 2217).
const COM_PORT: u8 = 44;
const SET_BAUDRATE_ANSWER: u8 = 101;

/// Quick to give up, since every wrong setting costs one timeout.
fn quick() -> Config {
    Config {
        timeout: Duration::from_millis(300),
        idle: Duration::from_millis(20),
        ..Config::default()
    }
}

/// A server in front of `receiver`, which is at `baud` and `framing`.
fn serve(receiver: Receiver, baud: BaudRate, framing: Framing) -> SocketAddr {
    let port = SimTransport::new(receiver);
    let at = port_settings(baud, framing);
    listen(move |stream| {
        let _ = serve_rfc2217(stream, port.clone(), |_| Some(at));
    })
}

/// A server that answers every connection with `answer` and nothing
/// more, for one that does not do what it should.
fn scripted(answer: &'static [u8]) -> SocketAddr {
    listen(move |mut stream| {
        let _ = stream.write_all(answer);
        let mut sink = [0u8; 512];
        while stream.read(&mut sink).is_ok_and(|n| n > 0) {}
    })
}

/// Listen on a loopback port, handling each connection with `handle` on
/// a thread of its own.
fn listen(handle: impl Fn(TcpStream) + Clone + Send + 'static) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let address = listener.local_addr().expect("its address");
    std::thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            let handle = handle.clone();
            std::thread::spawn(move || handle(stream));
        }
    });
    address
}

fn configured(address: SocketAddr, baud: BaudRate, framing: Framing) -> Settings {
    Settings {
        device: Address::parse(&format!("rfc2217://{address}")),
        baud,
        framing,
        ..Settings::default()
    }
}

#[test]
fn a_receiver_behind_rfc2217_is_attached_identified_and_asked() {
    let address = serve(Receiver::default(), BaudRate::B19200, Framing::EightNone);
    let settings = configured(address, BaudRate::B19200, Framing::EightNone);
    let mut attached = attach(&settings, &quick()).expect("attached");
    assert!(!attached.probed);
    assert_eq!(attached.device.identity().model, "58503A");
    let reply = attached.device.session().query("*IDN?").expect("a query");
    let identity = reply.one_line("identity").expect("one line");
    assert!(identity.contains("58503A"), "{identity}");
}

#[test]
fn the_probe_finds_a_receiver_behind_rfc2217_at_other_settings() {
    let at = (BaudRate::B9600, Framing::SevenOdd);
    let address = serve(Receiver::default(), at.0, at.1);
    let settings = configured(address, BaudRate::B19200, Framing::EightNone);
    let mut attached = attach(&settings, &quick()).expect("found by the probe");
    assert!(attached.probed);
    assert_eq!((attached.baud, attached.framing), at);
    assert_eq!(
        attached.device.session().describe(),
        format!("rfc2217://{address} at 9600 7O1")
    );
}

#[test]
fn a_server_refusing_com_port_option_is_an_error_saying_so() {
    let address = scripted(&[IAC, WILL, BINARY, IAC, DO, BINARY, IAC, DONT, COM_PORT]);
    let settings = configured(address, BaudRate::B19200, Framing::EightNone);
    let error = attach(&settings, &quick()).err().expect("refused");
    assert!(
        matches!(error, Error::Rfc2217(Rfc2217Error::ComPortRefused { .. })),
        "{error:?}"
    );
}

#[test]
fn a_server_answering_another_rate_is_an_error_naming_both() {
    // The answer to SET-BAUDRATE is 9600, whatever was asked.
    let address = scripted(&[
        IAC,
        WILL,
        BINARY,
        IAC,
        DO,
        BINARY,
        IAC,
        DO,
        COM_PORT,
        IAC,
        SB,
        COM_PORT,
        SET_BAUDRATE_ANSWER,
        0x00,
        0x00,
        0x25,
        0x80,
        IAC,
        SE,
    ]);
    let settings = configured(address, BaudRate::B19200, Framing::EightNone);
    let error = attach(&settings, &quick()).err().expect("another rate");
    let Error::Rfc2217(Rfc2217Error::Mismatched { answers, .. }) = &error else {
        panic!("{error:?}");
    };
    assert_eq!(answers.len(), 1, "{answers:?}");
    assert_eq!(answers[0].setting, Setting::BaudRate);
    assert_eq!(answers[0].asked, "19200");
    assert_eq!(answers[0].answered.as_deref(), Some("9600"));
    assert!(
        error.to_string().contains("baud rate 19200 answered 9600"),
        "{error}"
    );
}

#[test]
fn a_server_never_answering_the_settings_is_an_error_naming_them() {
    let address = scripted(&[IAC, WILL, BINARY, IAC, DO, BINARY, IAC, DO, COM_PORT]);
    let settings = configured(address, BaudRate::B19200, Framing::EightNone);
    let error = attach(&settings, &quick()).err().expect("no answer");
    let Error::Rfc2217(Rfc2217Error::NoAnswer { what, .. }) = &error else {
        panic!("{error:?}");
    };
    assert_eq!(
        what,
        "baud rate, data bits, parity, stop bits, flow control"
    );
}
