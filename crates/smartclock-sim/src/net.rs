//! The simulated receiver on a TCP connection.
//!
//! What the `smartclock-sim` binary serves, and what a test serves when
//! the thing under test opens its receiver by address rather than being
//! handed a transport.  `smartclock-emu` serves its emulated ports the
//! same way.  A connection is raw bytes ([`serve`]) or RFC 2217
//! ([`serve_rfc2217`]), which plays a real line: bytes pass only while
//! the client has asked for the line settings the receiver is at.

use std::io::Read;
use std::io::Write;
use std::net::TcpStream;
use std::time::Duration;

use rfc2217::PortSettings;
use rfc2217::Purge;
use rfc2217::Server;
use rfc2217::ServerEvent;
use smartclock::transport::Address;

/// How long a served connection waits for the client before turning to
/// the port.
const POLL: Duration = Duration::from_millis(20);

/// Shuttle bytes between the socket and `port` until the client closes
/// the connection.
///
/// `port` is the simulated receiver or anything else that reads and
/// writes like a serial port.  Its reads must not block: one returns
/// what the port has to send, or nothing, at once, as `SimTransport`'s
/// do, for the socket is read in turns with it.
pub fn serve(mut stream: TcpStream, mut port: impl Read + Write) -> std::io::Result<()> {
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(POLL))?;
    let mut from_client = [0u8; 512];
    let mut from_receiver = [0u8; 512];
    loop {
        match stream.read(&mut from_client) {
            Ok(0) => return Ok(()),
            Ok(n) => {
                port.write_all(&from_client[..n])?;
            }
            Err(e) if timed_out(&e) => {}
            Err(e) => return Err(e),
        }
        let n = port.read(&mut from_receiver)?;
        if n > 0 {
            stream.write_all(&from_receiver[..n])?;
            stream.flush()?;
        }
    }
}

/// Serve `port` to an RFC 2217 client until it closes the connection:
/// bytes pass between them only while the client's line settings agree
/// with those `receiver` says `port` is at ([`agree`]), and are lost
/// otherwise, as on a line whose ends disagree.  Nothing models the
/// garbage such a line would carry.  `None` from `receiver` is a line
/// no client's settings agree with.  A change of settings, the
/// client's or the port's, takes effect at the next byte; a purge of
/// the receive buffer discards what the port has not yet sent.
///
/// `port` reads as [`serve`]'s does.
pub fn serve_rfc2217<P: Read + Write>(
    mut stream: TcpStream,
    mut port: P,
    receiver: impl Fn(&P) -> Option<PortSettings>,
) -> std::io::Result<()> {
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(POLL))?;
    let mut server = Server::new(PortSettings::default());
    let mut from_client = [0u8; 512];
    let mut from_port = [0u8; 512];
    loop {
        stream.write_all(&server.take_output())?;
        match stream.read(&mut from_client) {
            Ok(0) => return Ok(()),
            Ok(n) => {
                // up to each event, so that a change of settings or a
                // purge applies where it came in the data
                let mut rest = &from_client[..n];
                while !rest.is_empty() {
                    let mut payload = Vec::new();
                    rest = &rest[server.receive_until_event(rest, &mut payload)..];
                    if agree(server.settings(), receiver(&port)) {
                        port.write_all(&payload)?;
                    }
                    while let Some(event) = server.poll_event() {
                        if let ServerEvent::Purge(Purge::Receive | Purge::Both) = event {
                            while port.read(&mut from_port)? > 0 {}
                        }
                    }
                }
            }
            Err(e) if timed_out(&e) => {}
            Err(e) => return Err(e),
        }
        let n = port.read(&mut from_port)?;
        if agree(server.settings(), receiver(&port)) {
            server.write_data(&from_port[..n]);
        }
    }
}

/// How far apart two ends' rates may be and still agree, as a fraction
/// of the client's.  A UART samples each bit at its middle, so a
/// ten-bit frame survives half a bit of slip, 5%, between the two
/// ends; this leaves room for the sampling's own error.  A receiver's
/// rate is its divider's, which need not be the nominal one: the
/// MC68331's SCI at 16.777216 MHz and SCBR 55 runs at 9532 for 9600.
const RATE_TOLERANCE: f64 = 0.03;

/// Whether a client at `client` hears a receiver at `receiver`, and is
/// heard: the rates within [`RATE_TOLERANCE`], and the data bits,
/// parity, stop bits and flow control the same.
fn agree(client: PortSettings, receiver: Option<PortSettings>) -> bool {
    receiver.is_some_and(|receiver| {
        let rate = f64::from(client.baud_rate);
        (f64::from(receiver.baud_rate) - rate).abs() <= rate * RATE_TOLERANCE
            && PortSettings {
                baud_rate: client.baud_rate,
                ..receiver
            } == client
    })
}

/// What a listener speaks to each connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    /// Bytes only ([`serve`]): the line settings are not the client's
    /// to choose, and every byte passes.
    Raw,
    /// RFC 2217 ([`serve_rfc2217`]).
    Rfc2217,
}

impl Protocol {
    /// `address` as a client's `--device` names it, served this way.
    pub fn device(self, address: impl Into<String>) -> Address {
        match self {
            Self::Raw => Address::Tcp(address.into()),
            Self::Rfc2217 => Address::Rfc2217(address.into()),
        }
    }
}

/// A listen address as the command lines take it, `HOST:PORT`,
/// `tcp://HOST:PORT` or `rfc2217://HOST:PORT`, the schemes the
/// client's `--device` takes: what it speaks, and the address to bind.
pub fn listen_address(spec: &str) -> (Protocol, String) {
    match Address::parse(spec) {
        Address::Rfc2217(address) => (Protocol::Rfc2217, address),
        Address::Tcp(address) | Address::Serial(address) => (Protocol::Raw, address),
    }
}

/// Whether `error` is a read timing out, which is no bytes yet.
fn timed_out(error: &std::io::Error) -> bool {
    matches!(
        error.kind(),
        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
    )
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::io::Read;
    use std::io::Write;
    use std::net::Shutdown;
    use std::net::SocketAddr;
    use std::net::TcpListener;
    use std::net::TcpStream;
    use std::sync::Arc;
    use std::sync::Mutex;
    use std::thread;
    use std::time::Duration;
    use std::time::Instant;

    use rfc2217::Client;
    use rfc2217::Event;
    use rfc2217::PortSettings;
    use rfc2217::Purge;
    use smartclock::transport::rfc2217::port_settings;
    use smartclock::types::BaudRate;
    use smartclock::types::Framing;

    use super::Protocol;
    use super::agree;
    use super::listen_address;
    use super::serve;
    use super::serve_rfc2217;

    /// How long a client listens for what is not to come.
    const SILENCE: Duration = Duration::from_millis(300);

    /// How long a client waits for what is to come.
    const ANSWER: Duration = Duration::from_secs(5);

    /// A port that sends back what it is sent, and nothing while it has
    /// nothing, without waiting.
    #[derive(Default)]
    struct Echo {
        /// What it was sent and has not sent back.
        pending: VecDeque<u8>,
    }

    impl Read for Echo {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = buf.len().min(self.pending.len());
            for (slot, byte) in buf.iter_mut().zip(self.pending.drain(..n)) {
                *slot = byte;
            }
            Ok(n)
        }
    }

    impl Write for Echo {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.pending.extend(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// An [`Echo`] served over RFC 2217 on a loopback port, one
    /// connection, at the settings `at` holds when each byte passes.
    fn echo_rfc2217(at: Arc<Mutex<Option<PortSettings>>>) -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let address = listener.local_addr().expect("an address");
        thread::spawn(move || {
            let (stream, _) = listener.accept().expect("a connection");
            serve_rfc2217(stream, Echo::default(), |_| {
                *at.lock().expect("the settings")
            })
        });
        address
    }

    /// An RFC 2217 client on a blocking socket, keeping what it hears.
    struct Peer {
        /// The connection.
        stream: TcpStream,
        /// The protocol's state.
        client: Client,
        /// The serial bytes heard.
        heard: Vec<u8>,
        /// Whether the server has acknowledged a purge.
        purged: bool,
    }

    impl Peer {
        /// Connected to `address`, asking for `settings`, which the
        /// server has taken.
        fn connect(address: SocketAddr, settings: PortSettings) -> Self {
            let stream = TcpStream::connect(address).expect("connect");
            stream
                .set_read_timeout(Some(Duration::from_millis(10)))
                .expect("a timeout");
            let mut peer = Self {
                stream,
                client: Client::new(settings),
                heard: Vec::new(),
                purged: false,
            };
            peer.settle();
            peer
        }

        /// Ask for `settings`, and wait for the server to take them.
        fn set(&mut self, settings: PortSettings) {
            self.client.set_port_settings(settings);
            self.settle();
        }

        fn settle(&mut self) {
            self.until(|peer| peer.client.readiness().is_ok());
        }

        /// Send `bytes` as serial data.
        fn send(&mut self, bytes: &[u8]) {
            self.client.write_data(bytes);
            self.flush();
        }

        fn flush(&mut self) {
            let output = self.client.take_output();
            self.stream.write_all(&output).expect("sent");
        }

        /// Read until `done` or [`ANSWER`] has passed; whether `done`.
        fn until(&mut self, done: impl Fn(&Self) -> bool) -> bool {
            let deadline = Instant::now() + ANSWER;
            self.flush();
            while !done(self) {
                if Instant::now() >= deadline {
                    return false;
                }
                self.pump();
            }
            true
        }

        /// Everything heard for [`SILENCE`].
        fn listen(&mut self) {
            let deadline = Instant::now() + SILENCE;
            while Instant::now() < deadline {
                self.pump();
            }
        }

        fn pump(&mut self) {
            let mut chunk = [0u8; 512];
            let n = match self.stream.read(&mut chunk) {
                Ok(n) => n,
                Err(e) if super::timed_out(&e) => 0,
                Err(e) => panic!("{e}"),
            };
            let payload = self.client.receive(&chunk[..n]);
            self.heard.extend(payload);
            while let Some(event) = self.client.poll_event() {
                if let Event::Purged(_) = event {
                    self.purged = true;
                }
            }
            self.flush();
        }
    }

    /// A port other than the simulated receiver is served: what the
    /// client sends reaches it, what it sends reaches the client, and
    /// the serving ends when the client closes.
    #[test]
    fn any_port_is_served_until_the_client_closes() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let address = listener.local_addr().expect("an address");
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().expect("a connection");
            serve(stream, Echo::default())
        });
        let mut client = TcpStream::connect(address).expect("connect");
        client.write_all(b"*IDN?\r\n").expect("the command");
        let mut echoed = [0u8; 7];
        client.read_exact(&mut echoed).expect("the echo");
        assert_eq!(&echoed, b"*IDN?\r\n");
        client.shutdown(Shutdown::Write).expect("close");
        assert!(server.join().expect("the server").is_ok());
    }

    /// A client at the wrong settings hears nothing and is not heard;
    /// once it asks for the port's, on the same connection, both are.
    #[test]
    fn a_client_is_heard_once_its_settings_are_the_ports() {
        let port = port_settings(BaudRate::B19200, Framing::SevenOdd);
        let address = echo_rfc2217(Arc::new(Mutex::new(Some(port))));
        let mut peer = Peer::connect(address, port_settings(BaudRate::B9600, Framing::EightNone));
        peer.send(b"lost");
        peer.listen();
        assert!(peer.heard.is_empty(), "{:?}", peer.heard);
        peer.set(port);
        peer.send(b"heard");
        assert!(
            peer.until(|peer| peer.heard == b"heard"),
            "{:?}",
            peer.heard
        );
    }

    /// The port changing its settings, as firmware reprogramming its
    /// UART does, silences a client at the old ones at once.
    #[test]
    fn a_port_changing_its_settings_leaves_the_client_unheard() {
        let before = port_settings(BaudRate::B9600, Framing::EightNone);
        let at = Arc::new(Mutex::new(Some(before)));
        let address = echo_rfc2217(Arc::clone(&at));
        let mut peer = Peer::connect(address, before);
        peer.send(b"one");
        assert!(peer.until(|peer| peer.heard == b"one"), "{:?}", peer.heard);
        *at.lock().expect("the settings") =
            Some(port_settings(BaudRate::B19200, Framing::EightNone));
        peer.send(b"two");
        peer.listen();
        assert_eq!(peer.heard, b"one");
    }

    /// A purge of the receive buffer drops what the port has yet to
    /// send: the echo of bytes sent just before it.
    #[test]
    fn a_purge_drops_what_the_port_has_yet_to_send() {
        let at = port_settings(BaudRate::B9600, Framing::EightNone);
        let address = echo_rfc2217(Arc::new(Mutex::new(Some(at))));
        let mut peer = Peer::connect(address, at);
        // the bytes and the purge in one write, so that the server
        // reads them together
        peer.client.write_data(b"stale");
        peer.client.purge(Purge::Receive);
        peer.flush();
        assert!(peer.until(|peer| peer.purged));
        peer.send(b"fresh");
        assert!(peer.until(|peer| peer.heard.ends_with(b"fresh")));
        assert_eq!(peer.heard, b"fresh");
    }

    /// A port at settings RFC 2217 cannot express passes nothing.
    #[test]
    fn no_client_agrees_with_an_unknown_line() {
        let address = echo_rfc2217(Arc::new(Mutex::new(None)));
        let mut peer = Peer::connect(address, PortSettings::default());
        peer.send(b"lost");
        peer.listen();
        assert!(peer.heard.is_empty(), "{:?}", peer.heard);
    }

    #[test]
    fn rates_agree_within_the_tolerance_and_framing_exactly() {
        let client = port_settings(BaudRate::B9600, Framing::EightNone);
        let at = |baud_rate| {
            Some(PortSettings {
                baud_rate,
                ..client
            })
        };
        assert!(agree(client, at(9532)));
        assert!(agree(client, at(9600)));
        assert!(!agree(client, at(19_200)));
        assert!(!agree(client, at(9000)));
        assert!(!agree(
            client,
            Some(port_settings(BaudRate::B9600, Framing::SevenOdd))
        ));
    }

    #[test]
    fn a_listen_address_says_what_it_speaks() {
        assert_eq!(
            listen_address("127.0.0.1:5025"),
            (Protocol::Raw, "127.0.0.1:5025".to_owned())
        );
        assert_eq!(
            listen_address("tcp://127.0.0.1:5025"),
            (Protocol::Raw, "127.0.0.1:5025".to_owned())
        );
        assert_eq!(
            listen_address("rfc2217://127.0.0.1:5025"),
            (Protocol::Rfc2217, "127.0.0.1:5025".to_owned())
        );
    }
}
