//! An RFC 2217 client on the host port, over TCP, as `serve.rs` serves
//! it, the board run deterministically beside it: its first byte heard
//! however soon it comes, its breaks and its framing reaching the UART
//! the firmware reads, on a DUART-host board (the Z3805A 3543B's
//! channel B) and an SCI-host board (the Z3816A 4001's SCI).

use std::io::Read;
use std::io::Write;
use std::net::TcpListener;
use std::net::TcpStream;
use std::path::Path;
use std::rc::Rc;
use std::thread;
use std::time::Duration;
use std::time::Instant;

use mc683xx_board::Board;
use mc683xx_board::inspect::Value;
use mc683xx_board::time::Span;
use mc683xx_board::time::Time;
use mc683xx_mc68331::Mc68331;
use mc683xx_peripherals::Mc68681;
use mc683xx_target::Address;
use mc683xx_target::FunctionCode;
use mc683xx_target::Size;
use rfc2217::Client;
use rfc2217::Event;
use rfc2217::PortSettings;
use smartclock::http::ServeError;
use smartclock::transport::rfc2217::port_settings;
use smartclock::types::BaudRate;
use smartclock::types::Framing;
use smartclock_sim::net::serve_rfc2217_port;

use super::Step;
use super::carried::Carried;
use super::load::Loaded;
use super::powered::Powered;
use super::runner::Runner;
use super::tests::config;
use super::tests::remove_eeprom;
use super::tests::working_file;
use crate::board::qsm;
use crate::config::HostPort;
use crate::config::RunConfig;
use crate::files::Disk;
use crate::host::Attach;
use crate::host::Ports;
use crate::host::Unserved;
use crate::line::FarEnd;
use crate::panel::routes::Shared;
use crate::ports::HOST;
use crate::run::Alongside;

/// The DUART, as the board files name it, and its base address.
const DUART: &str = "duart";
const DUART_BASE: u32 = 0x20_0000;
/// Channel B's mode registers and command register, on the DUART
/// (MC68681 Table 4-1).
const MRB: u32 = 0x11;
const CRB: u32 = 0x15;
/// The command that points channel B's mode register at MR1, and the
/// one that resets its change in break (MC68681 4.2.11).
const RESET_MODE_POINTER: u8 = 0x10;
const RESET_BREAK_CHANGE: u8 = 0x50;
/// MR1's parity mode and type and its bits per character: with parity,
/// even, eight bits (MC68681 4.2.1).
const MR1_FRAMING: u8 = 0x1f;
const MR1_EVEN_EIGHT: u8 = 0x03;
/// ISR's change in break for channel B (MC68681 4.2.15.2).
const ISR_BREAK_B: u8 = 1 << 6;
/// A status register's received break and parity error (MC68681
/// 4.2.9.1, 4.2.9.3), which the firmware keeps.
const SR_RECEIVED_BREAK: u8 = 1 << 7;
const SR_PARITY_ERROR: u8 = 1 << 5;

/// The QSM's SCCR0 and SCCR1, from the chip's module base.
const SCCR0: u32 = 0xc08;
const SCCR1: u32 = 0xc0a;
/// SCCR1's PT, PE and M, in its high byte; PE and M, eight data bits
/// and even parity (MC68331UM D.4.5).
const SCCR1_FRAMING: u16 = 0x0e00;
const SCCR1_EVEN_EIGHT: u16 = 0x0600;
/// SCSR, from the chip's module base, and its RAF and IDLE (MC68331UM
/// D.4.6).
const SCSR: u32 = 0xc0c;
const SCSR_RAF: u16 = 1 << 5;
const SCSR_IDLE: u16 = 1 << 4;
/// A zero as the Z3816A's console echoes it, in caret notation.
const ZERO_ECHOED: &str = "^@";
/// SCBR for 19200 nominally, as `smartclock-cli passthrough` sets it:
/// 19418 at 16.777216 MHz (MC68331UM 6.4.3.3).
const SCBR_19200: u16 = 27;
/// SCSR's framing and parity errors, which the firmware keeps (MC68331UM
/// D.4.6).
const SCSR_FRAMING_ERROR: u8 = 1 << 1;
const SCSR_PARITY_ERROR: u8 = 1;

/// The firmware's receive errors and read errors for its host port,
/// each a byte of its driver's state: the Z3805A 3543B's `duartb`
/// (0x1030ec, +0x0d and +0x0e) and the Z3816A 4001's `sci` (0x1037ea,
/// +0x0d and +0x0e) (smartclock.h, `duartb_driver`, `sci_driver`).
const Z3805A_ERRORS: u32 = 0x10_30f9;
const Z3816A_ERRORS: u32 = 0x10_37f7;

/// Board time a step of the run, between which the client is heard.
const STEP: Span = Span::from_millis(10);
/// Board time from power-up to past the Z3805A's self-test's checks of
/// the host port, and to past the Z3816A's turning its time code off
/// (`--time-code-off`), at about 14 s.
const Z3805A_BOOTED: Span = Span::from_secs(25);
const Z3816A_BOOTED: Span = Span::from_secs(16);
/// How long a break is held, in board time, and how long the board
/// runs after each of its edges.
const HELD: Span = Span::from_millis(200);
const SETTLE: Span = Span::from_millis(50);
/// Board time an answer may take.
const ANSWER: Span = Span::from_secs(5);
/// Wall time the server is given to take what the client sent.
const WALL: Duration = Duration::from_secs(10);

/// Ports that serve the host port to one RFC 2217 client on a loopback
/// port, each byte through the line to the board, as `serve.rs` does.
struct Rfc2217Host {
    /// Where.
    address: Option<String>,
}

impl Ports for Rfc2217Host {
    fn serve(&mut self, address: &str, name: &'static str, attach: Attach) -> std::io::Result<()> {
        if name != HOST {
            return Unserved.serve(address, name, attach);
        }
        let listener = TcpListener::bind("127.0.0.1:0")?;
        self.address = Some(listener.local_addr()?.to_string());
        thread::spawn(move || {
            let (stream, _) = listener.accept().expect("a client");
            serve_rfc2217_port(stream, attach())
        });
        Ok(())
    }

    fn console(&mut self, far: FarEnd) -> Box<dyn Alongside> {
        Unserved.console(far)
    }

    fn capture(&mut self, path: &Path) -> std::io::Result<Box<dyn Write + Send>> {
        Unserved.capture(path)
    }

    fn serve_page(&mut self, address: &str, shared: Shared) -> Result<(), ServeError> {
        Unserved.serve_page(address, shared)
    }
}

/// The board run beside an RFC 2217 client on its host port.
struct Bench {
    /// The run.
    runner: Option<Runner>,
    /// The client's connection.
    stream: TcpStream,
    /// The client.
    client: Client,
    /// What it has heard.
    heard: Vec<u8>,
    /// The breaks the server has acknowledged, in order.
    breaks: Vec<bool>,
    /// Board time since the run's start the run has been stepped to.
    at: Time,
    /// The EEPROM's working file, removed at the end.
    eeprom: std::path::PathBuf,
}

impl Bench {
    /// `image` run, as `configure` has it, to `booted` with nobody on
    /// its host port, then a client connected at `settings`, which
    /// sends `first` once the server has taken them, as the library's
    /// transport does, with the board not run since it connected.
    fn new(
        image: &str,
        name: &str,
        configure: impl FnOnce(&mut RunConfig),
        booted: Span,
        settings: PortSettings,
        first: &[u8],
    ) -> Self {
        let mut config = config(image, name);
        config.host = HostPort::Tcp("127.0.0.1:0".to_owned());
        configure(&mut config);
        let eeprom = working_file(&config).to_owned();
        let loaded = Loaded::new(&config, Rc::new(Disk)).expect("loaded");
        let powered = Powered::up(&config, &loaded, Carried::default()).expect("powered");
        let mut ports = Rfc2217Host { address: None };
        let runner = Runner::new(config, loaded, powered, &mut ports).expect("a runner");
        let at = Time::from_picos(booted.picos());
        let (runner, _) = runner.step_until(Some(at)).expect("booted");
        let stream =
            TcpStream::connect(ports.address.expect("the host port served")).expect("connected");
        stream
            .set_read_timeout(Some(Duration::from_millis(1)))
            .expect("a timeout");
        let mut bench = Self {
            runner: Some(runner),
            stream,
            client: Client::new(settings),
            heard: Vec::new(),
            breaks: Vec::new(),
            at,
            eeprom,
        };
        bench.settle();
        bench.send(first);
        bench
    }

    /// What the client has to send, sent, and what the server sent it,
    /// taken in.
    fn pump(&mut self) {
        let output = self.client.output().to_vec();
        self.stream.write_all(&output).expect("sent");
        self.client.consume_output(output.len());
        let mut chunk = [0; 512];
        let n = match self.stream.read(&mut chunk) {
            Ok(n) => n,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => 0,
            Err(error) if error.kind() == std::io::ErrorKind::TimedOut => 0,
            Err(error) => panic!("{error}"),
        };
        let mut input = &chunk[..n];
        let mut payload = [0; 512];
        while !input.is_empty() {
            let progress = self.client.receive_into(input, &mut payload);
            self.heard
                .extend_from_slice(&payload[..progress.payload_len]);
            input = &input[progress.consumed..];
            // the client takes no more until its events are taken
            while let Some(event) = self.client.poll_event() {
                if let Event::Break(on) = event {
                    self.breaks.push(on);
                }
            }
        }
    }

    /// Waits, on the wall clock, for the server to have answered all
    /// the client has asked: what it sent before is then on the line.
    fn settle(&mut self) {
        let started = Instant::now();
        while self.client.readiness().is_err() {
            assert!(started.elapsed() < WALL, "{:?}", self.client.readiness());
            self.pump();
        }
    }

    /// The client asks for `settings`, and the server has them.
    fn set(&mut self, settings: PortSettings) {
        self.client.try_set_port_settings(settings).expect("asked");
        self.settle();
    }

    /// `bytes` on the line, the server having taken them.
    fn send(&mut self, bytes: &[u8]) {
        self.client.try_write_data(bytes).expect("queued");
        // a settings request answered after them puts them on the line
        let settings = self.client.requested_settings();
        self.set(settings);
    }

    /// The client holds the line in break, or lets it go, the server
    /// having acknowledged it.
    fn hold(&mut self, on: bool) {
        let acknowledged = self.breaks.len();
        self.client.try_set_break(on).expect("asked");
        let started = Instant::now();
        while self.breaks.len() == acknowledged {
            assert!(started.elapsed() < WALL, "no break acknowledged");
            self.pump();
        }
        assert_eq!(self.breaks.last(), Some(&on));
    }

    /// The board run on for `span`, the client heard between steps.
    fn run(&mut self, span: Span) {
        let until = self.at + span;
        while self.at < until {
            self.at = (self.at + STEP).min(until);
            let runner = self.runner.take().expect("a runner");
            let (runner, step) = runner.step_until(Some(self.at)).expect("ran");
            assert!(matches!(step, Step::Running { .. }), "{step:?}");
            self.runner = Some(runner);
            self.pump();
        }
    }

    /// Runs until the client has heard `text`, within `ANSWER`.
    fn expect(&mut self, text: &str) {
        let mut waited = Span::ZERO;
        while !self.heard.windows(text.len()).any(|w| w == text.as_bytes()) {
            assert!(
                waited < ANSWER,
                "{text:?} not heard: {}",
                self.heard.escape_ascii()
            );
            self.run(STEP);
            waited += STEP;
        }
        self.heard.clear();
    }

    /// The board.
    fn board(&mut self) -> &mut Board<Mc68331> {
        self.runner.as_mut().expect("a runner").live().into_board()
    }

    /// The byte at `address`, as the firmware holds it.
    fn peek(&mut self, address: u32) -> u8 {
        let value = self
            .board()
            .chip()
            .peek(Address(address), Size::Byte, FunctionCode::SupervisorData)
            .expect("peeked");
        u8::try_from(value).expect("a byte")
    }

    /// A write cycle to `address`, as the firmware makes one.
    fn write(&mut self, address: u32, size: Size, value: u32) {
        self.board()
            .chip_mut()
            .bus_write(Address(address), size, FunctionCode::SupervisorData, value)
            .expect("written");
    }

    /// The firmware's receive and read errors at `address`, together.
    fn errors(&mut self, address: u32) -> u8 {
        self.peek(address) | self.peek(address + 1)
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        remove_eeprom(&self.eeprom);
    }
}

/// Channel B's MR1 and MR2 as the DUART holds them.
fn channel_b_modes(board: &Board<Mc68331>) -> [u8; 2] {
    let shown = board.inspect(DUART).expect("the DUART");
    let Some(Value::Group(channel)) = shown.get("b") else {
        panic!("no channel B");
    };
    ["mr1", "mr2"].map(|name| match channel.get(name) {
        Some(Value::Integer(value)) => u8::try_from(*value).expect("a byte"),
        other => panic!("{name}: {other:?}"),
    })
}

/// The Z3805A's host port at the settings its EEPROM gives channel B.
fn z3805a_host() -> PortSettings {
    port_settings(BaudRate::B19200, Framing::EightNone)
}

/// The host port's lone CR, sent the moment the client connects, as
/// `smartclock-cli`'s probe sends it, before the line has been read off
/// the board for a client: the firmware answers it with its prompt.
#[test]
fn a_byte_sent_on_connecting_is_heard_by_the_firmware() {
    let mut bench = Bench::new(
        "third_party/firmware/images/z3805a-3543b.bin",
        "rfc2217-first-byte",
        |_| {},
        Z3805A_BOOTED,
        z3805a_host(),
        b"\r",
    );
    bench.expect("scpi > ");
}

/// A break on the Z3805A's host port, DUART channel B: received break
/// and a change in break where it starts, no other while it is held,
/// however long, and a change in break where it is let go; then
/// characters at 19200 8E1, once the firmware's channel is at it,
/// taken without a parity error and answered at it.
#[test]
fn a_break_and_eight_even_reach_the_duart() {
    let mut bench = Bench::new(
        "third_party/firmware/images/z3805a-3543b.bin",
        "rfc2217-duart",
        |_| {},
        Z3805A_BOOTED,
        z3805a_host(),
        b"\r",
    );
    bench.expect("scpi > ");
    bench.hold(true);
    bench.run(SETTLE);
    let duart = |bench: &mut Bench| {
        bench
            .board()
            .peripheral::<Mc68681>(DUART)
            .expect("the DUART")
            .interrupt_status()
    };
    assert_ne!(duart(&mut bench) & ISR_BREAK_B, 0, "the break's start");
    assert_ne!(
        bench.errors(Z3805A_ERRORS) & SR_RECEIVED_BREAK,
        0,
        "received break"
    );
    bench.write(DUART_BASE + CRB, Size::Byte, u32::from(RESET_BREAK_CHANGE));
    bench.run(HELD);
    assert_eq!(duart(&mut bench) & ISR_BREAK_B, 0, "held unbroken");
    bench.hold(false);
    bench.run(SETTLE);
    assert_ne!(duart(&mut bench) & ISR_BREAK_B, 0, "the break's end");

    // the line with the break's zero in it, which the firmware reports
    // as a framing error in the program message
    bench.send(b"\r");
    bench.expect("E-362> ");
    let [mr1, mr2] = channel_b_modes(bench.board());
    bench.write(DUART_BASE + CRB, Size::Byte, u32::from(RESET_MODE_POINTER));
    bench.write(
        DUART_BASE + MRB,
        Size::Byte,
        u32::from(mr1 & !MR1_FRAMING | MR1_EVEN_EIGHT),
    );
    bench.write(DUART_BASE + MRB, Size::Byte, u32::from(mr2));
    bench.set(PortSettings {
        parity: rfc2217::Parity::Even,
        ..z3805a_host()
    });
    bench.send(b"*IDN?\r\n");
    bench.expect("Z3805A");
    assert_eq!(bench.errors(Z3805A_ERRORS) & SR_PARITY_ERROR, 0);
}

/// The Z3816A's SCI, its line at the settings `bench` has set to the
/// SCI's.
fn sci_host(bench: &mut Bench) -> PortSettings {
    let sccr0 = sci_word(bench, SCCR0).to_be_bytes();
    let [sccr1_high, _] = sci_word(bench, SCCR1).to_be_bytes();
    let clock = bench.board().chip().sim().system_clock().frequency().hz();
    qsm::line_settings(qsm::divisor(sccr0), sccr1_high, clock).expect("expressible")
}

/// The QSM's word at `offset` from the chip's module base, as the
/// firmware reads it.
fn sci_word(bench: &mut Bench, offset: u32) -> u16 {
    let base = bench.board().chip().sim().module_base().0;
    let value = bench
        .board()
        .chip()
        .peek(
            Address(base + offset),
            Size::Word,
            FunctionCode::SupervisorData,
        )
        .expect("peeked");
    u16::try_from(value).expect("a word")
}

/// The Z3816A booted with a client on its SCI at the SCI's settings,
/// at its prompt.
fn z3816a_bench(name: &str) -> Bench {
    let mut bench = Bench::new(
        "third_party/firmware/images/z3816a-4001.bin",
        name,
        |config| config.time_code_off = true,
        Z3816A_BOOTED,
        port_settings(BaudRate::B9600, Framing::EightNone),
        b"",
    );
    let at = sci_host(&mut bench);
    bench.set(at);
    bench.send(b"\r");
    bench.expect("scpi > ");
    bench
}

/// A break held on the Z3816A's SCI for many frame times is one break:
/// the SCI's receiver active and its line not idle for as long as it is
/// held, idle once it is let go, and one zero, which the firmware
/// echoes once, in the line it reports as a framing error.
#[test]
fn a_held_break_is_one_zero_on_the_sci() {
    let mut bench = z3816a_bench("rfc2217-sci-held");
    bench.hold(true);
    for span in [SETTLE, HELD] {
        bench.run(span);
        let status = sci_word(&mut bench, SCSR);
        assert_ne!(status & SCSR_RAF, 0, "receiving the break: {status:#06x}");
        assert_eq!(status & SCSR_IDLE, 0, "idle while held: {status:#06x}");
    }
    bench.hold(false);
    bench.run(SETTLE);
    let status = sci_word(&mut bench, SCSR);
    assert_ne!(status & SCSR_IDLE, 0, "idle once let go: {status:#06x}");
    assert_eq!(status & SCSR_RAF, 0, "{status:#06x}");
    assert_eq!(bench.heard.escape_ascii().to_string(), ZERO_ECHOED);
    bench.send(b"\r");
    bench.expect("E-362> ");
}

/// The same on the Z3816A's host port, its SCI: a framing error with a
/// zero where the break starts, and characters at 19200 8E1 taken
/// without a parity error and answered at it.
#[test]
fn a_break_and_eight_even_reach_the_sci() {
    let mut bench = z3816a_bench("rfc2217-sci");

    bench.hold(true);
    bench.run(SETTLE);
    assert_ne!(
        bench.errors(Z3816A_ERRORS) & SCSR_FRAMING_ERROR,
        0,
        "framing error"
    );
    bench.run(HELD);
    bench.hold(false);
    bench.run(SETTLE);
    bench.send(b"\r");
    bench.expect("E-362> ");

    let base = bench.board().chip().sim().module_base().0;
    let sccr1 = sci_word(&mut bench, SCCR1);
    bench.write(base + SCCR0, Size::Word, u32::from(SCBR_19200));
    bench.write(
        base + SCCR1,
        Size::Word,
        u32::from(sccr1 & !SCCR1_FRAMING | SCCR1_EVEN_EIGHT),
    );
    let even = sci_host(&mut bench);
    assert_eq!(even.parity, rfc2217::Parity::Even);
    bench.set(even);
    bench.send(b"*IDN?\r\n");
    bench.expect("Z3816A");
    assert_eq!(bench.errors(Z3816A_ERRORS) & SCSR_PARITY_ERROR, 0);
}
