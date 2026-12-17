//! The simulated receiver on a TCP connection.
//!
//! What the `smartclock-sim` binary serves, and what a test serves when
//! the thing under test opens its receiver by address rather than being
//! handed a transport.  `smartclock-emu` serves its emulated ports the
//! same way.  A connection is raw bytes ([`serve`]) or RFC 2217
//! ([`serve_rfc2217`]), which plays a real line: bytes pass only while
//! no setting the client has asked for disagrees with the receiver's.
//! A port that judges that for itself, where its UART takes each byte,
//! is served with [`serve_rfc2217_port`].

use std::io::Read;
use std::io::Write;
use std::net::TcpStream;
use std::time::Duration;

use rfc2217::DataBits;
use rfc2217::FlowControl;
use rfc2217::Parity;
use rfc2217::PartialSettings;
use rfc2217::PortSettings;
use rfc2217::Purge;
use rfc2217::Server;
use rfc2217::ServerEvent;
use rfc2217::StopBits;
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
/// bytes pass between them only while the line settings the client has
/// stated agree with those `receiver` says `port` is at (`agree`), and
/// are lost otherwise, as on a line whose ends disagree.  A setting
/// the client has not stated is taken to agree, so a client that never
/// sets the line, as many of ser2net's and sredird's do not, is heard.
/// Nothing models the garbage a disagreeing line would carry.  `None`
/// from `receiver` is a line no client agrees with.  A change of
/// settings, the client's or the port's, takes effect at the next
/// byte; a purge of the receive buffer discards what the port has not
/// yet sent; a break is ignored.
///
/// `port` reads as [`serve`]'s does.
pub fn serve_rfc2217<P: Read + Write>(
    stream: TcpStream,
    port: P,
    receiver: impl Fn(&P) -> Option<PortSettings>,
) -> std::io::Result<()> {
    serve_rfc2217_port(stream, Judged { port, receiver })
}

/// A port an RFC 2217 client is served ([`serve_rfc2217_port`]), which
/// judges for itself which bytes the line carries, by the settings the
/// client has stated when each was sent: as [`serve_rfc2217`] judges
/// them for a port that reads and writes, or where its own UART takes
/// each.
pub trait ServedPort {
    /// `bytes` from the client, sent at the settings it has `stated`.
    ///
    /// # Errors
    ///
    /// The port's.
    fn send(&mut self, bytes: &[u8], stated: PartialSettings) -> std::io::Result<()>;

    /// What the port has sent that a client at the settings it has
    /// `stated` hears, without waiting: zero bytes when it has sent
    /// nothing.  What such a client would not hear is dropped.
    ///
    /// # Errors
    ///
    /// The port's.
    fn heard(&mut self, buffer: &mut [u8], stated: PartialSettings) -> std::io::Result<usize>;

    /// The client holds the line in break, or lets it go.
    ///
    /// # Errors
    ///
    /// The port's.
    fn set_break(&mut self, on: bool) -> std::io::Result<()>;
}

impl<P: ServedPort + ?Sized> ServedPort for Box<P> {
    fn send(&mut self, bytes: &[u8], stated: PartialSettings) -> std::io::Result<()> {
        (**self).send(bytes, stated)
    }

    fn heard(&mut self, buffer: &mut [u8], stated: PartialSettings) -> std::io::Result<usize> {
        (**self).heard(buffer, stated)
    }

    fn set_break(&mut self, on: bool) -> std::io::Result<()> {
        (**self).set_break(on)
    }
}

/// A port that reads and writes, judged by the settings `receiver`
/// says it is at ([`serve_rfc2217`]).
struct Judged<P, R> {
    /// The port.
    port: P,
    /// The settings it is at.
    receiver: R,
}

impl<P: Read + Write, R: Fn(&P) -> Option<PortSettings>> ServedPort for Judged<P, R> {
    fn send(&mut self, bytes: &[u8], stated: PartialSettings) -> std::io::Result<()> {
        if agree(stated, (self.receiver)(&self.port)) {
            self.port.write_all(bytes)?;
        }
        Ok(())
    }

    fn heard(&mut self, buffer: &mut [u8], stated: PartialSettings) -> std::io::Result<usize> {
        if agree(stated, (self.receiver)(&self.port)) {
            return self.port.read(buffer);
        }
        while self.port.read(buffer)? > 0 {}
        Ok(0)
    }

    fn set_break(&mut self, _: bool) -> std::io::Result<()> {
        Ok(())
    }
}

/// Serve `port` to an RFC 2217 client until it closes the connection:
/// what the client sends, with the settings it has stated then, and
/// its breaks, each where it came in the data; what the port sends
/// that the client hears at the settings it has stated; a purge of the
/// receive buffer discards what the port has not yet sent.
pub fn serve_rfc2217_port(mut stream: TcpStream, mut port: impl ServedPort) -> std::io::Result<()> {
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(POLL))?;
    let mut line = ClientLine::new();
    let mut from_client = [0u8; 512];
    let mut from_port = [0u8; 512];
    loop {
        stream.write_all(&line.server.take_output())?;
        match stream.read(&mut from_client) {
            Ok(0) => return Ok(()),
            Ok(n) => {
                // up to each event, so that a change of settings, a
                // purge or a break applies where it came in the data
                let mut rest = &from_client[..n];
                while !rest.is_empty() {
                    let mut payload = Vec::new();
                    rest = &rest[line.receive_until_event(rest, &mut payload)..];
                    port.send(&payload, line.stated())?;
                    while let Some(event) = line.server.poll_event() {
                        match event {
                            ServerEvent::Purge(Purge::Receive | Purge::Both) => {
                                while port.heard(&mut from_port, line.stated())? > 0 {}
                            }
                            ServerEvent::Break(on) => port.set_break(on)?,
                            _ => {}
                        }
                    }
                }
            }
            Err(e) if timed_out(&e) => {}
            Err(e) => return Err(e),
        }
        let n = port.heard(&mut from_port, line.stated())?;
        line.server.write_data(&from_port[..n]);
    }
}

/// An RFC 2217 client's side of the line: the server that answers it,
/// and which settings it has stated.
///
/// The crate's server keeps the settings in force, not which the client
/// has stated, and reports a request only when it changes one.  So a
/// shadow server, started at settings unlike the first's in every
/// field ([`unlike_default`]), reads the same bytes, and a setting the client
/// has stated is one on which the two have come to agree, whatever the
/// value.
struct ClientLine {
    /// The server that answers the client.
    server: Server,
    /// The shadow, whose payload, events and output are dropped.
    shadow: Server,
}

impl ClientLine {
    fn new() -> Self {
        Self {
            server: Server::new(PortSettings::default()),
            shadow: Server::new(unlike_default()),
        }
    }

    /// [`Server::receive_until_event`] on both servers.
    fn receive_until_event(&mut self, input: &[u8], payload: &mut Vec<u8>) -> usize {
        let consumed = self.server.receive_until_event(input, payload);
        drop(self.shadow.receive(&input[..consumed]));
        while self.shadow.poll_event().is_some() {}
        drop(self.shadow.take_output());
        consumed
    }

    /// The settings the client has stated, `None` for each it has not.
    fn stated(&self) -> PartialSettings {
        let (server, shadow) = (self.server.settings(), self.shadow.settings());
        PartialSettings {
            baud_rate: (server.baud_rate == shadow.baud_rate).then_some(server.baud_rate),
            data_bits: (server.data_bits == shadow.data_bits).then_some(server.data_bits),
            parity: (server.parity == shadow.parity).then_some(server.parity),
            stop_bits: (server.stop_bits == shadow.stop_bits).then_some(server.stop_bits),
            flow_control: (server.flow_control == shadow.flow_control)
                .then_some(server.flow_control),
        }
    }
}

/// Where the shadow starts: unlike `PortSettings::default()`, 9600 8N1
/// without flow control, where the server starts, in every field.
fn unlike_default() -> PortSettings {
    PortSettings {
        baud_rate: 19_200,
        data_bits: DataBits::Five,
        parity: Parity::Mark,
        stop_bits: StopBits::OnePointFive,
        flow_control: FlowControl::Dcd,
    }
}

/// How far apart two ends' rates may be and still agree, as a fraction
/// of the client's.  A UART samples each bit at its middle, so a
/// ten-bit frame survives half a bit of slip, 5%, between the two
/// ends; this leaves room for the sampling's own error.  A receiver's
/// rate is its divider's, which need not be the nominal one: the
/// MC68331's SCI at 16.777216 MHz and SCBR 55 runs at 9532 for 9600.
const RATE_TOLERANCE: f64 = 0.03;

/// Whether a client that has stated `client` hears a receiver at
/// `receiver`, and is heard: the rates within `RATE_TOLERANCE`, and
/// the data bits, parity, stop bits and flow control the same, each
/// setting the client has not stated taken to agree.
pub fn agree(client: PartialSettings, receiver: Option<PortSettings>) -> bool {
    receiver.is_some_and(|receiver| {
        client.baud_rate.is_none_or(|rate| {
            let rate = f64::from(rate);
            (f64::from(receiver.baud_rate) - rate).abs() <= rate * RATE_TOLERANCE
        }) && client
            .data_bits
            .is_none_or(|bits| bits == receiver.data_bits)
            && client.parity.is_none_or(|parity| parity == receiver.parity)
            && client
                .stop_bits
                .is_none_or(|bits| bits == receiver.stop_bits)
            && client
                .flow_control
                .is_none_or(|flow| flow == receiver.flow_control)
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
    use rfc2217::DataBits;
    use rfc2217::Event;
    use rfc2217::FlowControl;
    use rfc2217::Parity;
    use rfc2217::PartialSettings;
    use rfc2217::PortSettings;
    use rfc2217::Purge;
    use rfc2217::StopBits;
    use smartclock::transport::rfc2217::port_settings;
    use smartclock::types::BaudRate;
    use smartclock::types::Framing;

    use super::ClientLine;
    use super::Protocol;
    use super::ServedPort;
    use super::agree;
    use super::listen_address;
    use super::serve;
    use super::serve_rfc2217;
    use super::unlike_default;

    /// Telnet's interpret-as-command, subnegotiation begin and end, and
    /// WILL (RFC 854).
    const IAC: u8 = 255;
    const SB: u8 = 250;
    const SE: u8 = 240;
    const WILL: u8 = 251;
    /// COM-PORT-OPTION, and its SET-BAUDRATE and SET-PARITY (RFC 2217).
    const COM_PORT: u8 = 44;
    const SET_BAUDRATE: u8 = 1;
    const SET_PARITY: u8 = 3;
    /// SET-PARITY's value for odd parity (RFC 2217).
    const PARITY_ODD: u8 = 2;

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

    /// What a [`ServedPort`] is given, in order.
    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Given {
        /// Bytes, with the settings the client had stated.
        Bytes(Vec<u8>, PartialSettings),
        /// A break set or cleared.
        Break(bool),
    }

    /// A port that keeps what it is given, and sends nothing.
    struct Keeper(Arc<Mutex<Vec<Given>>>);

    impl ServedPort for Keeper {
        fn send(&mut self, bytes: &[u8], stated: PartialSettings) -> std::io::Result<()> {
            if !bytes.is_empty() {
                let mut given = self.0.lock().expect("kept");
                given.push(Given::Bytes(bytes.to_vec(), stated));
            }
            Ok(())
        }

        fn heard(&mut self, _: &mut [u8], _: PartialSettings) -> std::io::Result<usize> {
            Ok(0)
        }

        fn set_break(&mut self, on: bool) -> std::io::Result<()> {
            self.0.lock().expect("kept").push(Given::Break(on));
            Ok(())
        }
    }

    /// A port served with `serve_rfc2217_port` is given each byte with
    /// the settings the client had stated when it sent it, and each
    /// break, where it came in the data.
    #[test]
    fn a_served_port_is_given_bytes_with_their_settings_and_breaks_in_order() {
        let given = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&given);
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let address = listener.local_addr().expect("an address");
        thread::spawn(move || {
            let (stream, _) = listener.accept().expect("a connection");
            super::serve_rfc2217_port(stream, Keeper(kept))
        });
        let slow = port_settings(BaudRate::B9600, Framing::EightNone);
        let fast = port_settings(BaudRate::B19200, Framing::SevenOdd);
        let mut peer = Peer::connect(address, slow);
        peer.client.write_data(b"one");
        peer.client.set_break(true);
        peer.client.set_break(false);
        peer.client.set_port_settings(fast);
        peer.client.write_data(b"two");
        peer.flush();
        let done = Given::Bytes(b"two".to_vec(), stated(fast));
        let started = Instant::now();
        while given.lock().expect("kept").last() != Some(&done) {
            assert!(started.elapsed() < ANSWER, "{:?}", given.lock());
            peer.pump();
        }
        assert_eq!(
            *given.lock().expect("kept"),
            [
                Given::Bytes(b"one".to_vec(), stated(slow)),
                Given::Break(true),
                Given::Break(false),
                done,
            ]
        );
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

    /// Every one of `settings`, stated.
    fn stated(settings: PortSettings) -> PartialSettings {
        PartialSettings {
            baud_rate: Some(settings.baud_rate),
            data_bits: Some(settings.data_bits),
            parity: Some(settings.parity),
            stop_bits: Some(settings.stop_bits),
            flow_control: Some(settings.flow_control),
        }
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
        let client = stated(client);
        assert!(agree(client, at(9532)));
        assert!(agree(client, at(9600)));
        assert!(!agree(client, at(19_200)));
        assert!(!agree(client, at(9000)));
        assert!(!agree(
            client,
            Some(port_settings(BaudRate::B9600, Framing::SevenOdd))
        ));
    }

    /// Each setting the client has not stated agrees, and each it has
    /// must agree by itself.
    #[test]
    fn an_unstated_setting_agrees_and_a_stated_one_must() {
        let port = Some(port_settings(BaudRate::B19200, Framing::SevenOdd));
        assert!(agree(PartialSettings::default(), port));
        let only = [
            PartialSettings {
                baud_rate: Some(9600),
                ..PartialSettings::default()
            },
            PartialSettings {
                data_bits: Some(DataBits::Eight),
                ..PartialSettings::default()
            },
            PartialSettings {
                parity: Some(Parity::None),
                ..PartialSettings::default()
            },
            PartialSettings {
                stop_bits: Some(StopBits::Two),
                ..PartialSettings::default()
            },
            PartialSettings {
                flow_control: Some(FlowControl::XonXoff),
                ..PartialSettings::default()
            },
        ];
        for disagreeing in only {
            assert!(!agree(disagreeing, port), "{disagreeing:?}");
        }
        let agreeing = PartialSettings {
            baud_rate: Some(19_200),
            parity: Some(Parity::Odd),
            ..PartialSettings::default()
        };
        assert!(agree(agreeing, port));
        assert!(!agree(PartialSettings::default(), None));
    }

    /// The shadow starts unlike the server in every setting, so that
    /// any value the client states shows as stated.
    #[test]
    fn the_shadow_starts_unlike_the_server_in_every_setting() {
        let (server, shadow) = (PortSettings::default(), unlike_default());
        assert_ne!(server.baud_rate, shadow.baud_rate);
        assert_ne!(server.data_bits, shadow.data_bits);
        assert_ne!(server.parity, shadow.parity);
        assert_ne!(server.stop_bits, shadow.stop_bits);
        assert_ne!(server.flow_control, shadow.flow_control);
    }

    /// A setting is stated once the client asks for it, also at the
    /// value the server starts at, and the others stay unstated.
    #[test]
    fn a_setting_is_stated_once_asked_for_whatever_its_value() {
        let mut line = ClientLine::new();
        let requests = [
            [IAC, WILL, COM_PORT].as_slice(),
            &[
                IAC,
                SB,
                COM_PORT,
                SET_BAUDRATE,
                0x00,
                0x00,
                0x25,
                0x80,
                IAC,
                SE,
            ],
            &[IAC, SB, COM_PORT, SET_PARITY, PARITY_ODD, IAC, SE],
        ]
        .concat();
        let mut rest = requests.as_slice();
        while !rest.is_empty() {
            let mut payload = Vec::new();
            rest = &rest[line.receive_until_event(rest, &mut payload)..];
            assert!(payload.is_empty(), "{payload:?}");
        }
        assert_eq!(
            line.stated(),
            PartialSettings {
                baud_rate: Some(9600),
                parity: Some(Parity::Odd),
                ..PartialSettings::default()
            }
        );
    }

    /// A client that never sets the line, plain TCP to an RFC 2217
    /// port, is heard and hears, whatever the port is at.
    #[test]
    fn a_client_that_never_sets_the_line_is_heard() {
        let port = port_settings(BaudRate::B19200, Framing::SevenOdd);
        let address = echo_rfc2217(Arc::new(Mutex::new(Some(port))));
        let mut client = TcpStream::connect(address).expect("connect");
        client.set_read_timeout(Some(ANSWER)).expect("a timeout");
        client.write_all(b"heard").expect("sent");
        let mut heard = Vec::new();
        let mut chunk = [0u8; 512];
        while !heard.ends_with(b"heard") {
            let n = client.read(&mut chunk).expect("an answer");
            assert!(n > 0, "closed after {heard:?}");
            heard.extend_from_slice(&chunk[..n]);
        }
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
