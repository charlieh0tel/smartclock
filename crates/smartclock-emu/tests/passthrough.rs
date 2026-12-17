//! `smartclock-cli passthrough` end to end, over RFC 2217
//! (docs/running.md, "Passthrough to the GPS engine"): the emulator
//! paced to the wall clock, as the command's timing needs, its host
//! port and its GPS engine's, DUART channel A, each served over RFC 2217
//! (docs/emulator.md, "The ports"), the test the engine.  The command
//! defines and starts the relay with the Oncore emulator board's
//! bootloader's settings and exits at `ready`; then traffic crosses both
//! ways at once at 9600 8N1, a break moves both ports to 19200 8E1,
//! traffic crosses again, and a second break stops the relay servicing
//! the watchdog, whose reset brings the unit back to SCPI, where `*IDN?`
//! answers at the port's own setting.
//!
//! The command is `smartclock-cli`'s binary beside the emulator's,
//! which `make emulator` and `make emulator-slow` build first in the
//! tests' profile.  The 58503A's run is in every `cargo test`; the
//! others are ignored but in `make emulator-slow`.  Only with `mc683xx`.

#![cfg(feature = "mc683xx")]

mod common;

use std::io::BufRead;
use std::io::BufReader;
use std::io::Read;
use std::io::Write;
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::Child;
use std::process::Command;
use std::process::Stdio;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;
use std::time::Instant;

use common::HP58503A;
use common::Receiver;
use common::Scratch;
use common::Z3801A;
use common::Z3805A;
use common::Z3805A_10103;
use common::Z3816A;
use common::await_line;
use smartclock::attach::attach;
use smartclock::session::Config;
use smartclock::session::Prompt;
use smartclock::session::Session;
use smartclock::transport::Address;
use smartclock::transport::LineControl;
use smartclock::transport::rfc2217::Rfc2217Transport;
use smartclock::transport::serial::Settings;
use smartclock::types::BaudRate;
use smartclock::types::Framing;

/// Where the emulator serves a port: RFC 2217 on a loopback port the
/// system picks.
const SERVED: &str = "rfc2217://127.0.0.1:0";

/// The relay's first setting and its second, the Oncore emulator
/// board's bootloader's (`--oncore-emu-bootloader`).
const FIRST: (BaudRate, Framing) = (BaudRate::B9600, Framing::EightNone);
const SECOND: (BaudRate, Framing) = (BaudRate::B19200, Framing::EightEven);

/// How many bytes cross each way at each setting: past the relay's
/// 32-byte rings, and short enough that the Z3816A's SCI, a little
/// faster than its DUART in the emulator, does not fill one.
const TRAFFIC: usize = 256;

/// A break's length, and the wait after it for the relay to move both
/// ports, or to stop servicing the watchdog.
const BREAK: Duration = Duration::from_millis(50);
const AFTER_BREAK: Duration = Duration::from_millis(500);

/// How long the unit may take to answer at SCPI, at power-up and after
/// the watchdog's reset, on the wall clock of a loaded host: the
/// Z3816A's first prompt comes far later with its engine's port served
/// and silent than with the synthetic engine (docs/emulator.md,
/// "Passthrough").
const ANSWERS_WITHIN: Duration = Duration::from_secs(300);

/// How long the command may run; its own waits bound it well inside.
const COMMAND_LIMIT: Duration = Duration::from_secs(300);

/// How long traffic may take to cross, each read's wait, and a probe's
/// wait for an answer.
const CROSSING: Duration = Duration::from_secs(30);
const READ: Duration = Duration::from_millis(20);
const PROBE: Duration = Duration::from_secs(2);

/// What starts the line saying where the emulator serves a port, its
/// name and address after it.
const PORT_RECORD: &str = "smartclock-emu: ";

/// The emulator, paced, killed when dropped.
struct Paced {
    /// Its process.
    child: Child,
    /// What it writes to standard error, a line at a time.
    lines: mpsc::Receiver<String>,
    /// Those lines read so far.
    read: Vec<String>,
    /// Where it serves the host port.
    host: String,
    /// Where it serves the GPS engine's.
    gps: String,
}

impl Paced {
    /// `receiver` with `options`, its EEPROM's working file `eeprom`.
    fn start(receiver: Receiver, eeprom: &Scratch, options: &[&str]) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_smartclock-emu"))
            .arg(receiver.image())
            .arg("--eeprom")
            .arg(&eeprom.0)
            .arg("--eeprom-dump")
            .arg(receiver.dump())
            .args(["--host", SERVED, "--gps", SERVED])
            .args(receiver.sci_options(options))
            .args(options)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the emulator starts");
        let stderr = child.stderr.take().expect("its standard error");
        let (sender, lines) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        let mut paced = Self {
            child,
            lines,
            read: Vec::new(),
            host: String::new(),
            gps: String::new(),
        };
        let (mut host, mut gps) = (None, None);
        while host.is_none() || gps.is_none() {
            let (name, address) = await_line(
                &paced.lines,
                &mut paced.read,
                "where its ports are",
                |line| {
                    line.strip_prefix(PORT_RECORD)
                        .and_then(|record| record.split_once(" port on "))
                        .map(|(name, address)| (name.to_owned(), address.to_owned()))
                },
            );
            match name.as_str() {
                "host" => host = Some(address),
                "gps" => gps = Some(address),
                _ => {}
            }
        }
        paced.host = host.expect("found");
        paced.gps = gps.expect("found");
        paced
    }

    /// Its reset records' causes so far.
    fn resets(&mut self) -> Vec<String> {
        self.read.extend(self.lines.try_iter());
        common::reset_causes(&self.read)
            .into_iter()
            .map(str::to_owned)
            .collect()
    }
}

impl Drop for Paced {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// `smartclock-cli`'s binary, beside the emulator's.
fn cli() -> PathBuf {
    let path = PathBuf::from(env!("CARGO_BIN_EXE_smartclock-emu"))
        .with_file_name(format!("smartclock-cli{}", std::env::consts::EXE_SUFFIX));
    assert!(
        path.exists(),
        "{} is not built: `cargo build -p smartclock-cli` in this test's profile, as \
         `make emulator` does",
        path.display()
    );
    path
}

/// `address` as the transport opens it, at `setting`.
fn settings(address: &str, setting: (BaudRate, Framing)) -> Settings {
    Settings {
        device: Address::parse(address),
        baud: setting.0,
        framing: setting.1,
        read_timeout: READ,
    }
}

/// An RFC 2217 connection to `address` at `setting`.
fn connect(address: &str, setting: (BaudRate, Framing)) -> Rfc2217Transport<TcpStream> {
    let at = settings(address, setting);
    let Address::Rfc2217(server) = &at.device else {
        panic!("{address} is not served over RFC 2217");
    };
    Rfc2217Transport::connect(server, &at).expect("connected")
}

/// The unit's host port's setting and its serial number, found by the
/// probe once its firmware answers.
fn probe(host: &str) -> ((BaudRate, Framing), String) {
    let config = Config {
        timeout: PROBE,
        ..Config::default()
    };
    let started = Instant::now();
    loop {
        if let Ok(attached) = attach(&settings(host, FIRST), &config) {
            let serial = attached.device.identity().serial.clone();
            return ((attached.baud, attached.framing), serial);
        }
        assert!(
            started.elapsed() < ANSWERS_WITHIN,
            "no answer within {ANSWERS_WITHIN:?}"
        );
    }
}

/// `TRAFFIC` bytes of every value, in an order `seed`, odd, picks.
fn traffic(seed: u8) -> Vec<u8> {
    (0..=u8::MAX)
        .cycle()
        .take(TRAFFIC)
        .map(|byte| byte.wrapping_mul(seed).wrapping_add(seed))
        .collect()
}

/// What `port` has sent, onto `heard`.
fn take(port: &mut impl Read, heard: &mut Vec<u8>) {
    let mut chunk = [0; 512];
    let count = port.read(&mut chunk).expect("read");
    heard.extend_from_slice(&chunk[..count]);
}

/// Traffic both ways at once: what each side writes, the other reads,
/// whole and in order, and nothing else.
fn cross(
    host: &mut Rfc2217Transport<TcpStream>,
    gps: &mut Rfc2217Transport<TcpStream>,
    seeds: (u8, u8),
    setting: &str,
) {
    let (up, down) = (traffic(seeds.0), traffic(seeds.1));
    host.write_all(&up).expect("host sent");
    gps.write_all(&down).expect("engine sent");
    let (mut at_gps, mut at_host) = (Vec::new(), Vec::new());
    let started = Instant::now();
    while (at_gps.len() < up.len() || at_host.len() < down.len()) && started.elapsed() < CROSSING {
        take(gps, &mut at_gps);
        take(host, &mut at_host);
    }
    assert_eq!(at_gps, up, "host to engine at {setting}");
    assert_eq!(at_host, down, "engine to host at {setting}");
}

/// The run on `receiver`, whose `*IDN?` names `model`, with `options`.
fn passthrough(receiver: Receiver, model: &str, name: &str, options: &[&str]) {
    let eeprom = Scratch::new(&format!("passthrough-{name}"));
    let mut emulator = Paced::start(receiver, &eeprom, options);
    let (own, serial) = probe(&emulator.host);
    let mut command = Command::new(cli())
        .env_remove("SMARTCLOCK_DEVICE")
        .env_remove("SMARTCLOCK_SERIAL")
        .args(["--device", &emulator.host])
        .args([
            "--baud",
            &own.0.to_string(),
            "--framing",
            &own.1.to_string(),
        ])
        .args(["passthrough", "--start", "--oncore-emu-bootloader"])
        .args(["--serial", &serial])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the command runs");
    let started = Instant::now();
    while command.try_wait().expect("the command's status").is_none() {
        if started.elapsed() > COMMAND_LIMIT {
            let _ = command.kill();
        }
        thread::sleep(READ);
    }
    let output = command.wait_with_output().expect("the command's output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.lines().any(|line| line == "ready"),
        "{}\n{stdout}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );

    let mut host = connect(&emulator.host, FIRST);
    let mut gps = connect(&emulator.gps, FIRST);
    cross(&mut host, &mut gps, (3, 5), "9600 8N1");

    host.send_break(BREAK).expect("the first break");
    thread::sleep(AFTER_BREAK);
    host.set_line(SECOND.0, SECOND.1)
        .expect("the host at 19200 8E1");
    gps.set_line(SECOND.0, SECOND.1)
        .expect("the engine at 19200 8E1");
    cross(&mut host, &mut gps, (7, 11), "19200 8E1");
    assert_eq!(emulator.resets(), ["PowerOn"], "reset while relaying");

    host.send_break(BREAK).expect("the second break");
    thread::sleep(AFTER_BREAK);
    host.set_line(own.0, own.1)
        .expect("the host at its own setting");
    let config = Config {
        timeout: PROBE,
        ..Config::default()
    };
    let mut session = Session::new(host, config);
    let started = Instant::now();
    while !matches!(session.sync(), Ok(Prompt::Ready)) {
        assert!(
            started.elapsed() < ANSWERS_WITHIN,
            "no SCPI prompt after the second break within {ANSWERS_WITHIN:?}: resets {:?}",
            emulator.resets()
        );
    }
    let reply = session.query("*IDN?").expect("answered");
    let identity = reply.one_line("identity").expect("one line");
    assert!(identity.contains(model), "{identity}");
    assert_eq!(emulator.resets(), ["PowerOn", "Watchdog"]);
    drop(gps);
}

#[test]
fn passthrough_runs_end_to_end_on_the_58503a_3704() {
    passthrough(HP58503A, "58503A", "58503a", &[]);
}

#[test]
#[ignore = "slow: make emulator-slow"]
fn passthrough_runs_end_to_end_on_the_z3801a_3543() {
    passthrough(Z3801A, "Z3801A", "z3801a", &[]);
}

#[test]
#[ignore = "slow: make emulator-slow"]
fn passthrough_runs_end_to_end_on_the_z3805a_3543b() {
    passthrough(Z3805A, "Z3805A", "z3805a", &[]);
}

#[test]
#[ignore = "slow: make emulator-slow"]
fn passthrough_runs_end_to_end_on_the_z3805a_1_01_03() {
    passthrough(Z3805A_10103, "Z3805A", "z3805a-10103", &[]);
}

#[test]
#[ignore = "slow: make emulator-slow"]
fn passthrough_runs_end_to_end_on_the_z3816a_4001() {
    passthrough(
        Z3816A,
        "Z3816A",
        "z3816a",
        &["--time-code-off", "--fpga-design", "unmodeled"],
    );
}
