//! The transport against the RFC 2217 servers a receiver is likely to
//! sit behind: ser2net, sredird and pyserial's `PortManager`.
//!
//! Each server runs as a child process on a loopback port, in front of
//! a pseudo-terminal held by `tests/rfc2217/pty_echo.py`, which echoes
//! what reaches it and reports the line settings the server gave the
//! terminal.  So each test checks what the client asked for against
//! what the server did with the terminal, not against what it answered.
//!
//! A pseudo-terminal cannot carry a break, nor keep a framing, so
//! what a break and 8E1 do there is checked by the server's answers.
//!
//! These servers are not this project's dependencies: a test whose
//! server, or Python, is not installed says so and passes.  CI installs
//! them (`.github/workflows/ci.yml`).

use std::io::BufRead;
use std::io::BufReader;
use std::io::Read;
use std::io::Write;
use std::net::TcpStream;
use std::path::Path;
use std::path::PathBuf;
use std::process::ChildStdin;
use std::process::ChildStdout;
use std::process::Command;
use std::process::Stdio;
use std::time::Duration;
use std::time::Instant;

use rfc2217::Setting;

use super::Rfc2217Error;
use super::Rfc2217Transport;
use crate::error::Error;
use crate::transport::LineControl;
use crate::transport::serial::Settings;
use crate::types::BaudRate;
use crate::types::Framing;

/// Where the servers install, often off an unprivileged `PATH`.
const SBIN: &str = "/usr/sbin";
/// How long a server has to start listening, and the terminal to show
/// a setting.
const START: Duration = Duration::from_secs(5);
/// How long an echo has to come back.
const ECHO: Duration = Duration::from_secs(2);
/// A break's length here, passthrough's.
const BREAK: Duration = Duration::from_millis(20);
/// Telnet's interpret-as-command and WILL (RFC 854), and
/// COM-PORT-OPTION (RFC 2217).
const IAC: u8 = 255;
const WILL: u8 = 251;
const COM_PORT: u8 = 44;
/// The transport's read timeout here.
const READ_TIMEOUT: Duration = Duration::from_millis(50);
/// The rate the client asks for first, at 8N1.
const FIRST: BaudRate = BaudRate::B19200;
/// The rate it changes to on the same connection.
const SECOND: BaudRate = BaudRate::B9600;
/// The framing a Linux pseudo-terminal reports, whatever a server set:
/// its driver keeps eight data bits and no parity.  So the terminal
/// shows the rate a server set and not the framing, which is checked
/// by the server's answer instead, held to the request by the
/// transport.
const PTY_FRAMING: &str = "8 N";

/// A child process, killed and reaped when dropped.
struct Child(std::process::Child);

impl Drop for Child {
    fn drop(&mut self) {
        // Only this child's own PID; it may have gone already.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A file under the temporary directory, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        Self(std::env::temp_dir().join(format!("smartclock-rfc2217-{}-{name}", std::process::id())))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// `program` on `PATH` or in [`SBIN`].
fn find(program: &str) -> Option<PathBuf> {
    std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .chain([PathBuf::from(SBIN)])
        .map(|directory| directory.join(program))
        .find(|candidate| candidate.is_file())
}

/// A script of `tests/rfc2217`.
fn script(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/rfc2217")
        .join(name)
}

/// Whether Python runs with pseudo-terminals, and has pyserial when
/// `pyserial`.
fn python(pyserial: bool) -> bool {
    let import = if pyserial {
        "import pty, serial.rfc2217"
    } else {
        "import pty"
    };
    Command::new("python3")
        .args(["-I", "-c", import])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// A free loopback port, for a server to listen on.
fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .expect("a free port")
        .port()
}

/// The echoing pseudo-terminal a server serves.
struct Terminal {
    /// The script holding it.
    _child: Child,
    /// Its path.
    path: String,
    /// Asks for its settings.
    ask: ChildStdin,
    /// Its answers.
    answers: BufReader<ChildStdout>,
}

impl Terminal {
    fn new() -> Self {
        let mut child = Command::new("python3")
            .arg("-I")
            .arg(script("pty_echo.py"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("python3 runs");
        let ask = child.stdin.take().expect("stdin");
        let mut answers = BufReader::new(child.stdout.take().expect("stdout"));
        let mut path = String::new();
        answers.read_line(&mut path).expect("the terminal's path");
        Self {
            _child: Child(child),
            path: path.trim().to_owned(),
            ask,
            answers,
        }
    }

    /// The terminal's rate, data bits and parity, as `19200 8 N`.
    fn settings(&mut self) -> String {
        self.ask.write_all(b"\n").expect("ask");
        let mut line = String::new();
        self.answers.read_line(&mut line).expect("an answer");
        line.trim().to_owned()
    }

    /// Wait for the server to set the terminal to `want`.
    fn expect(&mut self, want: &str) {
        let deadline = Instant::now() + START;
        let mut got = self.settings();
        while got != want && Instant::now() < deadline {
            std::thread::sleep(READ_TIMEOUT);
            got = self.settings();
        }
        assert_eq!(got, want, "the terminal's settings");
    }
}

/// Connect to the server on `port` at `baud` and `framing`, waiting for
/// it to start listening.
fn connect(port: u16, baud: BaudRate, framing: Framing) -> Rfc2217Transport<TcpStream> {
    let settings = Settings {
        baud,
        framing,
        read_timeout: READ_TIMEOUT,
        ..Settings::default()
    };
    let address = format!("127.0.0.1:{port}");
    let deadline = Instant::now() + START;
    loop {
        match Rfc2217Transport::connect(&address, &settings) {
            Err(Error::Io(e))
                if e.kind() == std::io::ErrorKind::ConnectionRefused
                    && Instant::now() < deadline =>
            {
                std::thread::sleep(READ_TIMEOUT);
            }
            other => return other.expect("the server takes the settings"),
        }
    }
}

/// Send `bytes` and read them back from the echoing terminal.
fn echo(transport: &mut Rfc2217Transport<TcpStream>, bytes: &[u8]) {
    transport.write_all(bytes).expect("write");
    let deadline = Instant::now() + ECHO;
    let mut got: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 64];
    while got.len() < bytes.len() && Instant::now() < deadline {
        let n = transport.read(&mut chunk).expect("read");
        got.extend(&chunk[..n]);
    }
    assert_eq!(got, bytes, "the echo");
}

/// Everything a server is checked for: the rate asked for reaches the
/// terminal, at 8N1 and then at `framing` and another rate on the same
/// connection, and bytes pass both ways, `0xFF` among them while the
/// framing has the eighth bit.  The open connection is handed back.
fn exercise(port: u16, terminal: &mut Terminal, framing: Framing) -> Rfc2217Transport<TcpStream> {
    let mut transport = connect(port, FIRST, Framing::EightNone);
    terminal.expect(&format!("{FIRST} {PTY_FRAMING}"));
    echo(&mut transport, b"*IDN?\r\n\xff\x00\xfe");
    transport
        .set_line(SECOND, framing)
        .expect("the server takes the new settings");
    terminal.expect(&format!("{SECOND} {PTY_FRAMING}"));
    echo(&mut transport, b"*IDN?\r\n");
    transport
}

/// The line's changes passthrough makes, on the open `transport`: a
/// drain, and a break the server answers set and cleared.
fn drain_and_break(transport: &mut Rfc2217Transport<TcpStream>) {
    transport.write_all(b"*IDN?\r\n").expect("write");
    transport.drain(Duration::ZERO).expect("a drain");
    transport.send_break(BREAK).expect("a break");
    assert_eq!(transport.breaks, [true, false], "the server's answers");
}

/// Connect to the server on `port` and offer COM-PORT-OPTION, setting
/// nothing, and wait for its answer: a client that takes the line as
/// the server gives it.
fn connect_unset(port: u16) -> TcpStream {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream.set_read_timeout(Some(ECHO)).expect("a timeout");
    stream.write_all(&[IAC, WILL, COM_PORT]).expect("the offer");
    let mut answer = [0u8; 64];
    let n = stream.read(&mut answer).expect("an answer");
    assert!(n > 0, "the server closed the connection");
    stream
}

/// Wait for a server to remove its lock file at `path`.
fn gone(path: &Path) {
    let deadline = Instant::now() + START;
    while path.exists() && Instant::now() < deadline {
        std::thread::sleep(READ_TIMEOUT);
    }
    assert!(!path.exists(), "{} is still there", path.display());
}

/// Say why a test did nothing.
fn skip(missing: &str) {
    eprintln!("skipped: {missing} is not installed");
}

#[test]
fn ser2net_sets_the_line_and_passes_bytes() {
    let Some(ser2net) = find("ser2net") else {
        return skip("ser2net");
    };
    if !python(false) {
        return skip("python3");
    }
    let mut terminal = Terminal::new();
    let port = free_port();
    let pid = Scratch::new("ser2net.pid");
    // `-Y` takes the configuration inline, `#` for a newline, so no
    // configuration file of the machine's is read.
    let configuration = format!(
        "connection: &test#  accepter: telnet(rfc2217),tcp,127.0.0.1,{port}#  \
         connector: serialdev,{},9600n81,local",
        terminal.path
    );
    let _server = Child(
        Command::new(ser2net)
            .args(["-n", "-u", "-P"])
            .arg(&pid.0)
            .arg("-Y")
            .arg(configuration)
            .stdout(Stdio::null())
            .spawn()
            .expect("ser2net starts"),
    );
    exercise(port, &mut terminal, Framing::SevenOdd);
}

#[test]
fn ser2net_takes_8e1_and_a_break_and_starts_each_connection_at_its_configuration() {
    let Some(ser2net) = find("ser2net") else {
        return skip("ser2net");
    };
    if !python(false) {
        return skip("python3");
    }
    let mut terminal = Terminal::new();
    let port = free_port();
    let pid = Scratch::new("ser2net-8e1.pid");
    let configuration = format!(
        "connection: &test#  accepter: telnet(rfc2217),tcp,127.0.0.1,{port}#  \
         connector: serialdev,{},9600n81,local",
        terminal.path
    );
    let _server = Child(
        Command::new(ser2net)
            .args(["-n", "-u", "-P"])
            .arg(&pid.0)
            .arg("-Y")
            .arg(configuration)
            .stdout(Stdio::null())
            .spawn()
            .expect("ser2net starts"),
    );
    let mut transport = connect(port, FIRST, Framing::EightNone);
    transport
        .set_line(FIRST, Framing::EightEven)
        .expect("ser2net answers 8E1 as asked");
    terminal.expect(&format!("{FIRST} {PTY_FRAMING}"));
    echo(&mut transport, b"*IDN?\r\n");
    drain_and_break(&mut transport);
    drop(transport);
    // The next client is at the configuration's 9600, not the last
    // client's 19200.
    let _next = connect_unset(port);
    terminal.expect(&format!("{SECOND} {PTY_FRAMING}"));
}

#[test]
fn sredird_sets_the_line_and_passes_bytes() {
    let (Some(sredird), Some(socat)) = (find("sredird"), find("socat")) else {
        return skip("sredird or socat");
    };
    if !python(false) {
        return skip("python3");
    }
    let mut terminal = Terminal::new();
    let port = free_port();
    let lock = Scratch::new("sredird.lock");
    // sredird expects inetd to hand it the connection on stdin and
    // stdout; socat does that here.  Log level 0 keeps it out of the
    // system log.
    let _server = Child(
        Command::new(socat)
            .arg(format!("TCP-LISTEN:{port},bind=127.0.0.1,reuseaddr,fork"))
            .arg(format!(
                "EXEC:{} 0 {} {}",
                sredird.display(),
                terminal.path,
                lock.0.display()
            ))
            .spawn()
            .expect("socat starts"),
    );
    let mut transport = exercise(port, &mut terminal, Framing::EightNone);
    // sredird answers with what the terminal reports, and so 7O1 with
    // the pseudo-terminal's 8N: the transport refuses that, naming both.
    let error = transport
        .set_line(SECOND, Framing::SevenOdd)
        .expect_err("a pseudo-terminal cannot take 7O1");
    let Error::Rfc2217(Rfc2217Error::Mismatched { answers, .. }) = error else {
        panic!("{error:?}");
    };
    let refused: Vec<_> = answers.iter().map(|answer| answer.setting).collect();
    assert_eq!(refused, [Setting::DataBits, Setting::Parity], "{answers:?}");
}

#[test]
fn sredird_takes_a_break_and_starts_each_connection_at_the_devices_own() {
    let (Some(sredird), Some(socat)) = (find("sredird"), find("socat")) else {
        return skip("sredird or socat");
    };
    if !python(false) {
        return skip("python3");
    }
    let mut terminal = Terminal::new();
    let before = terminal.settings();
    let port = free_port();
    let lock = Scratch::new("sredird-break.lock");
    let _server = Child(
        Command::new(socat)
            .arg(format!("TCP-LISTEN:{port},bind=127.0.0.1,reuseaddr,fork"))
            .arg(format!(
                "EXEC:{} 0 {} {}",
                sredird.display(),
                terminal.path,
                lock.0.display()
            ))
            .spawn()
            .expect("socat starts"),
    );
    let mut transport = connect(port, SECOND, Framing::EightNone);
    terminal.expect(&format!("{SECOND} {PTY_FRAMING}"));
    drain_and_break(&mut transport);
    // sredird answers parity with what the terminal reports, so 8E1 on
    // a pseudo-terminal is refused as 7O1 is.
    let error = transport
        .set_line(SECOND, Framing::EightEven)
        .expect_err("a pseudo-terminal cannot take 8E1");
    assert!(
        matches!(error, Error::Rfc2217(Rfc2217Error::Mismatched { .. })),
        "{error:?}"
    );
    drop(transport);
    // Each connection is its own sredird, which puts the device back as
    // it found it, and one started while the last still holds the lock
    // file exits at once, closing its connection.
    gone(&lock.0);
    let _next = connect_unset(port);
    terminal.expect(&before);
}

#[test]
fn pyserial_sets_the_line_and_passes_bytes() {
    if !python(true) {
        return skip("python3 with pyserial");
    }
    let mut terminal = Terminal::new();
    let mut child = Command::new("python3")
        .arg("-I")
        .arg(script("pyserial_server.py"))
        .arg(&terminal.path)
        .stdout(Stdio::piped())
        .spawn()
        .expect("python3 runs");
    let mut listening = String::new();
    BufReader::new(child.stdout.take().expect("stdout"))
        .read_line(&mut listening)
        .expect("the server starts");
    let _server = Child(child);
    // The server picks its own port: one picked here and freed for it
    // could be taken by another process before it bound it.
    let port: u16 = listening
        .strip_prefix("listening ")
        .and_then(|port| port.trim().parse().ok())
        .unwrap_or_else(|| panic!("the server did not start: {listening:?}"));
    // 8N1 throughout: pyserial fails to set seven data bits on a
    // pseudo-terminal (tcsetattr refuses it) and drops the connection.
    let mut transport = exercise(port, &mut terminal, Framing::EightNone);
    drain_and_break(&mut transport);
}
