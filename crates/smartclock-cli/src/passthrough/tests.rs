use std::collections::HashMap;
use std::io::Read;
use std::io::Write;
use std::net::TcpListener;
use std::net::TcpStream;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::MutexGuard;
use std::thread;
use std::time::Duration;
use std::time::Instant;

use clap::Parser;
use rfc2217::PartialSettings;
use smartclock::session::Config;
use smartclock::transport::Address;
use smartclock::transport::LineControl;
use smartclock::transport::Transport;
use smartclock::transport::rfc2217::Rfc2217Transport;
use smartclock::transport::rfc2217::port_settings;
use smartclock::transport::serial::Settings;
use smartclock::types::BaudRate;
use smartclock::types::Framing;

use smartclock_sim::net::ServedPort;
use smartclock_sim::net::agree;
use smartclock_sim::net::serve_rfc2217_port;

use super::CODE;
use super::PassthroughArgs;
use super::Plan;
use super::READY;
use super::RelayFraming;
use super::Setting;
use super::compare;
use super::controls_line;
use super::definition;
use super::dry_run_text;
use super::prompt_alone;
use super::run;
use super::run_within;
use crate::select::EEPROM_MODEL;
use crate::select::EEPROM_SERIAL;
use crate::select::Serial;

/// The longest definition line the relay was proven with.
const LINE_LIMIT: usize = 110;

/// The command line `passthrough` takes, alone.
#[derive(Debug, Parser)]
struct Cli {
    #[arg(long)]
    serial: Option<String>,
    #[command(flatten)]
    args: PassthroughArgs,
}

fn parse(arguments: &[&str]) -> Result<PassthroughArgs, clap::Error> {
    Cli::try_parse_from([&["passthrough"][..], arguments].concat()).map(|cli| cli.args)
}

fn plan(arguments: &[&str]) -> Plan {
    Plan::new(&parse(arguments).expect("arguments")).expect("plan")
}

#[test]
fn a_setting_is_the_duarts_mode_and_clock_and_the_scis_framing_and_divisor() {
    // relay.s's header: 9600 8N1 = 0x13bb0037, 19200 8E1 = 0x03cc061b.
    // MR1 0x13 is eight bits and no parity, 0x03 eight bits and even
    // parity; CSR 0xbb and 0xcc are 9600 and 19200 in set 2; SCCR1's
    // 0x06 is PE and M; SCBR 55 and 27 are 16777216 / 32 / the rate.
    let cell = |baud, framing| Setting::new(baud, framing).expect("a rate").cell;
    assert_eq!(cell(9600, RelayFraming::EightNone), 0x13bb_0037);
    assert_eq!(cell(19200, RelayFraming::EightEven), 0x03cc_061b);
}

#[test]
fn a_rate_the_duart_or_the_sci_would_miss_is_refused() {
    for baud in [2400, 4800, 9600, 19200] {
        assert!(
            Setting::new(baud, RelayFraming::EightNone).is_ok(),
            "{baud}"
        );
    }
    // 38400 is not in set 2; 1200's divisor does not fit a byte.
    for baud in [38400, 57600, 300, 1200, 9601] {
        assert!(
            Setting::new(baud, RelayFraming::EightNone).is_err(),
            "{baud}"
        );
    }
}

#[test]
fn the_bootloader_shorthand_is_its_two_settings_and_excludes_the_explicit_four() {
    assert_eq!(
        plan(&["--oncore-emu-bootloader"]).arguments,
        "hex 13BB0037 3CC061B"
    );
    assert_eq!(
        plan(&["--relay-baud", "9600", "--then-baud", "19200"]).arguments,
        "hex 13BB0037 3CC061B"
    );
    assert_eq!(plan(&[]).arguments, "hex 13BB0037 0");
    for explicit in [
        &["--relay-baud", "4800"][..],
        &["--relay-framing", "8E1"],
        &["--then-baud", "19200"],
        &["--then-framing", "8N1", "--then-baud", "4800"],
    ] {
        assert!(
            parse(&[&["--oncore-emu-bootloader"][..], explicit].concat()).is_err(),
            "{explicit:?}"
        );
    }
    assert!(parse(&["--then-framing", "8N1"]).is_err());
    assert!(parse(&["--start"]).is_err(), "--start needs --serial");
}

#[test]
fn the_definition_compiles_the_code_and_allots_the_rings() {
    let lines = definition(CODE);
    assert_eq!(lines.first().map(String::as_str), Some("hex : relay ["));
    assert_eq!(lines.last().map(String::as_str), Some("40 allot ] ;"));
    assert!(lines.iter().all(|line| line.len() <= LINE_LIMIT));
    let compiled: Vec<u8> = lines[1..lines.len() - 1]
        .iter()
        .flat_map(|line| line.split(" ,"))
        .map(str::trim)
        .filter(|long| !long.is_empty())
        .flat_map(|long| {
            u32::from_str_radix(long, 16)
                .expect("a hex long")
                .to_be_bytes()
        })
        .collect();
    assert_eq!(compiled, CODE);
    assert_eq!(lines[1].split(" , ").next(), Some("2c1e2a1e"));
}

#[test]
fn a_definition_line_is_answered_by_the_prompt_alone() {
    assert!(prompt_alone("40 allot ] ;", "").is_ok());
    assert!(prompt_alone("40 allot ] ;", "40 allot ] ;\r\n").is_ok());
    assert!(prompt_alone("40 allot ] ;", "40 allot ] ; ?\r\n").is_err());
    assert!(prompt_alone("hex : relay [", "relay ?\r\n").is_err());
}

#[test]
fn a_local_port_or_rfc2217_is_taken_and_raw_tcp_refused() {
    for device in ["/dev/ttyUSB0", "rfc2217://127.0.0.1:2001"] {
        assert!(controls_line(&Address::parse(device)).is_ok(), "{device}");
    }
    let device = "tcp://127.0.0.1:2000";
    let why = controls_line(&Address::parse(device))
        .expect_err(device)
        .to_string();
    assert!(why.contains(device) && why.contains("rfc2217://"), "{why}");
}

#[test]
fn a_read_back_must_be_the_code_to_its_last_byte() {
    assert!(compare(0x10_baf4, CODE).is_ok());
    let mut flipped = CODE.to_vec();
    flipped[0xd8] ^= 0x10;
    let why = compare(0x10_baf4, &flipped)
        .expect_err("differs")
        .to_string();
    assert!(why.contains("0x10bbcc"), "{why}");
    assert!(compare(0x10_baf4, &CODE[..CODE.len() - 4]).is_err());
}

#[test]
fn the_dry_run_names_every_line_it_would_send() {
    let text = dry_run_text(&plan(&["--oncore-emu-bootloader"]));
    for line in definition(CODE) {
        assert!(text.contains(&line), "{line}");
    }
    for part in [
        "hex 13BB0037 3CC061B",
        "1 disable_gps_cmds",
        "9600 8N1",
        "19200 8E1",
        "0x400012",
        "0x400024",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
}

/// The dictionary's first RAM entry, and the pointer and latest entry
/// before the relay is defined, as a Z3801A's console had them.
const FIRST_ENTRY: u32 = 0x10_a72e;
const HERE: u32 = 0x10_b22a;
const LATEST: u32 = 0x10_b210;
/// Where the fake compiles the relay's code unless told otherwise.
const CODE_AT: u32 = 0x10_b23c;
/// What the fake's memory holds around the code.
const FILL: u8 = 0xa5;
/// The cell a fresh console's stack holds (console.md, "Which port").
const CONSOLE_STACK: u32 = 0x200;

/// A unit's console, as far as a run uses it, then its relay.
struct Fake {
    /// The EEPROM's identity record, by address.
    eeprom: HashMap<u32, u8>,
    /// The dictionary's links.
    links: HashMap<u32, u32>,
    /// Whether the port is at SCPI rather than the console.
    at_scpi: bool,
    /// The dictionary pointer before the relay is defined.
    here: u32,
    /// Where the code is compiled.
    code_at: u32,
    /// The code compiled so far.
    compiled: Vec<u8>,
    /// How many more definitions compile a wrong first long.
    corrupt: usize,
    /// Whether the EEPROM's reads answer with something other than a
    /// number.
    eeprom_fails: bool,
    /// Whether the console echoes what it is sent, as on the 58503A
    /// and the Z3805A; the Z3801A's does not.
    echoes: bool,
    /// The console's stack, as `.s` prints it.
    stack: Vec<u32>,
    /// Whether the call's arguments arrive with a digit lost.
    garble_arguments: bool,
    /// What the relay's word arrives as, if not itself.
    garble_word: Option<&'static str>,
    /// The breaks still to come before a running relay resets the
    /// unit; `None` while it is not running.
    relay: Option<usize>,
    /// Whether the relay answers its call with `!`.
    answers: bool,
    /// Whether moving the port to the relay's setting fails.
    line_fails: bool,
    /// Whether the write of the call's carriage return fails, though
    /// it reached the unit.
    call_return_fails: bool,
    /// How many of the first breaks fail.
    breaks_fail: usize,
    /// Whether a running relay takes no notice of breaks.
    ignores_breaks: bool,
    /// Whether the unit's SCPI port carries the time code after a
    /// reset, echoing and answering nothing.
    time_code: bool,
    pending: Vec<u8>,
    reply: Vec<u8>,
    sent: Vec<String>,
    lines: Vec<String>,
    /// The settings the port was moved to, as `9600 8N1`.
    settings: Vec<String>,
    breaks: usize,
    /// Over RFC 2217: the line the unit's port is at, the console's and
    /// then the relay's, and the relay's state.  `None` for a fake
    /// handed to the run directly.
    served: Option<Served>,
}

/// A served fake's line and relay.
struct Served {
    /// The console's rate and framing, which a reset brings back.
    console: (BaudRate, Framing),
    /// The port's rate and framing now.
    line: (BaudRate, Framing),
    /// Those the relay's call moves it to.
    relay_line: (BaudRate, Framing),
    /// Where the relay is.
    relay: Relay,
}

/// A served fake's relay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Relay {
    /// Not called.
    Idle,
    /// Called, sending `!` every [`RESEND`], when it last did.
    Running(Option<Instant>),
    /// Latched by a 0x00.
    Latched,
}

/// How often a served relay sends its `!`.
const RESEND: Duration = Duration::from_millis(50);

impl Fake {
    fn new(model: &str, serial: &str) -> Self {
        let mut eeprom = HashMap::new();
        for ((at, _), text) in [(EEPROM_MODEL, model), (EEPROM_SERIAL, serial)] {
            for (n, byte) in text.bytes().enumerate() {
                eeprom.insert(at + n as u32, byte);
            }
        }
        Self {
            eeprom,
            links: [(LATEST, LATEST - 0x20), (LATEST - 0x20, FIRST_ENTRY)]
                .into_iter()
                .chain([(FIRST_ENTRY, 0x1_ae72)])
                .collect(),
            at_scpi: false,
            here: HERE,
            code_at: CODE_AT,
            compiled: Vec::new(),
            corrupt: 0,
            eeprom_fails: false,
            echoes: false,
            stack: vec![CONSOLE_STACK],
            garble_arguments: false,
            garble_word: None,
            relay: None,
            answers: true,
            line_fails: false,
            call_return_fails: false,
            breaks_fail: 0,
            ignores_breaks: false,
            time_code: false,
            pending: Vec::new(),
            reply: Vec::new(),
            sent: Vec::new(),
            lines: Vec::new(),
            settings: Vec::new(),
            breaks: 0,
            served: None,
        }
    }

    /// A break has ended: a running relay's last resets the unit, back
    /// at SCPI on the console's line.
    fn broke(&mut self) {
        if let Some(left) = self.relay.as_mut().filter(|_| !self.ignores_breaks) {
            *left -= 1;
            if *left == 0 {
                self.relay = None;
                self.at_scpi = true;
                self.compiled.clear();
                self.stack = vec![CONSOLE_STACK];
                self.pending.clear();
                self.reply.clear();
                if let Some(served) = &mut self.served {
                    served.line = served.console;
                    served.relay = Relay::Idle;
                }
            }
        }
    }

    /// The byte the fake's memory holds at `at`.
    fn byte(&self, at: u32) -> u8 {
        at.checked_sub(self.code_at)
            .and_then(|offset| self.compiled.get(offset as usize))
            .copied()
            .unwrap_or(FILL)
    }

    /// The unit served over RFC 2217, its console at `console` and its
    /// relay moving the port to `relay`.
    fn served(mut self, console: (BaudRate, Framing), relay: (BaudRate, Framing)) -> Self {
        self.served = Some(Served {
            console,
            line: console,
            relay_line: relay,
            relay: Relay::Idle,
        });
        self
    }

    fn scpi(&mut self, line: &str) {
        if self.time_code {
            self.reply
                .extend_from_slice(format!("{line}\r\n\x09\x04\x01\r").as_bytes());
            return;
        }
        let answer = match line {
            "*IDN?" => "HEWLETT-PACKARD,Z3801A,3542A01548,3543\r\n",
            ":SYSTem:LANGuage?" => "\"PRIMARY\"\r\n",
            ":SYSTem:LANGuage \"PFORTH\"" => {
                self.at_scpi = false;
                self.compiled.clear();
                self.reply.extend_from_slice(b"\r\np4th D > ");
                return;
            }
            _ => "",
        };
        self.reply
            .extend_from_slice(format!("{line}\r\n{answer}scpi > ").as_bytes());
    }

    fn console(&mut self, line: &str) {
        let number = |text: &str| u32::from_str_radix(text, 16).expect("hex");
        let value = match line.split(' ').collect::<Vec<_>>().as_slice() {
            ["halt"] => {
                self.at_scpi = true;
                self.reply.extend_from_slice(b"\r\nscpi > ");
                return;
            }
            ["hex", "here", "@", "u."] => Some(self.here),
            ["here", "4", "-", "@", "u."] | ["hex", "here", "4", "-", "@", "u."] => {
                Some(if self.compiled.is_empty() {
                    LATEST
                } else {
                    HERE
                })
            }
            [entry, "4", "+", "@", "u."] if number(entry) == HERE => Some(self.code_at),
            [_, "c@", "u."] if self.eeprom_fails => {
                self.reply.extend_from_slice(b"c@ ?");
                None
            }
            [address, "c@", "u."] => Some(u32::from(
                self.eeprom.get(&number(address)).copied().unwrap_or(0),
            )),
            [address, "@", "u."] => Some(self.links.get(&number(address)).copied().unwrap_or(0)),
            [address, length, "rd"] => {
                let from = number(address);
                assert!(from.is_multiple_of(4), "rd at {from:#x}");
                for at in (from..from + number(length)).step_by(4) {
                    let word =
                        u32::from_be_bytes(std::array::from_fn(|n| self.byte(at + n as u32)));
                    self.reply
                        .extend_from_slice(format!(" {word:X}").as_bytes());
                }
                None
            }
            ["hex", first, second] => {
                let first = number(first);
                let first = if self.garble_arguments {
                    first >> 4
                } else {
                    first
                };
                self.stack.extend([first, number(second)]);
                None
            }
            [".s"] => {
                for cell in &self.stack {
                    self.reply
                        .extend_from_slice(format!(" {cell:X}").as_bytes());
                }
                self.reply.extend_from_slice(b"\r\n");
                None
            }
            ["relay"] => {
                let second = self.stack.pop().expect("a second setting");
                self.stack.pop().expect("a first setting");
                self.relay = Some(1 + usize::from(second != 0));
                match &mut self.served {
                    Some(served) => {
                        served.line = served.relay_line;
                        served.relay = Relay::Running(None);
                    }
                    None => self.reply.extend_from_slice(b"garbled at the old setting"),
                }
                return;
            }
            [word] if word.starts_with("rel") => {
                self.stack.truncate(1);
                self.reply
                    .extend_from_slice(format!("{word}: not found\r\n\r\np4th D > ").as_bytes());
                return;
            }
            _ if line.ends_with(" ,") => {
                for long in line.split(" ,").map(str::trim).filter(|l| !l.is_empty()) {
                    let word = number(long);
                    let word = if self.compiled.is_empty() && self.corrupt > 0 {
                        self.corrupt -= 1;
                        word ^ 0x1000_0000
                    } else {
                        word
                    };
                    self.compiled.extend_from_slice(&word.to_be_bytes());
                }
                None
            }
            _ => None,
        };
        if let Some(value) = value {
            self.reply
                .extend_from_slice(format!(" {value:X}").as_bytes());
        }
        self.reply.extend_from_slice(b"p4th X > ");
    }
}

impl Write for Fake {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if let Some(served) = &mut self.served
            && served.relay != Relay::Idle
            && bytes.contains(&0)
        {
            served.relay = Relay::Latched;
        }
        if self.relay.is_some() {
            self.pending.extend_from_slice(bytes);
            return Ok(bytes.len());
        }
        let arrived = match self.garble_word {
            Some(garbled) if bytes == super::RELAY.as_bytes() => garbled.as_bytes(),
            _ => bytes,
        };
        for &byte in arrived {
            if byte == super::BACKSPACE {
                self.pending.pop();
            } else {
                self.pending.push(byte);
            }
            if self.echoes && !self.at_scpi {
                self.reply.push(byte);
            }
        }
        let fails = self.call_return_fails && bytes == b"\r" && self.pending == b"relay\r";
        while let Some(end) = self.pending.iter().position(|&b| b == b'\r') {
            let line = String::from_utf8_lossy(&self.pending[..end])
                .trim_start_matches('\n')
                .to_owned();
            self.pending.drain(..=end);
            self.sent.push(line.clone());
            if self.echoes && !self.at_scpi {
                self.reply.push(b'\n');
            }
            if self.at_scpi {
                self.scpi(&line);
            } else {
                self.lines.push(line.clone());
                self.console(&line);
            }
        }
        if fails {
            return Err(std::io::Error::other("the link dropped"));
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Read for Fake {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if let Some(served) = &mut self.served
            && let Relay::Running(last) = served.relay
            && self.answers
            && last.is_none_or(|last| last.elapsed() >= RESEND)
            && !out.is_empty()
        {
            served.relay = Relay::Running(Some(Instant::now()));
            out[0] = READY;
            return Ok(1);
        }
        let n = out.len().min(self.reply.len());
        out[..n].copy_from_slice(&self.reply[..n]);
        self.reply.drain(..n);
        Ok(n)
    }
}

impl Transport for Fake {
    fn describe(&self) -> String {
        "fake unit".to_owned()
    }
}

impl LineControl for Fake {
    fn drain(&mut self, _: Duration) -> smartclock::error::Result<()> {
        Ok(())
    }

    /// To the relay's line, the relay's `!` answers; back to the
    /// console's, nothing until asked.
    fn set_line(&mut self, baud: BaudRate, framing: Framing) -> smartclock::error::Result<()> {
        let to_relay = (baud, framing) != CONSOLE;
        if self.line_fails && to_relay {
            return Err(std::io::Error::other("the adapter went away").into());
        }
        self.settings.push(format!("{baud} {framing}"));
        self.reply.clear();
        if self.answers && to_relay {
            self.reply.extend_from_slice(b"!");
        }
        Ok(())
    }

    fn send_break(&mut self, _: Duration) -> smartclock::error::Result<()> {
        self.breaks += 1;
        if self.breaks_fail > 0 {
            self.breaks_fail -= 1;
            return Err(std::io::Error::other("no break").into());
        }
        self.broke();
        Ok(())
    }
}

fn quick() -> Config {
    Config {
        timeout: Duration::from_millis(200),
        idle: Duration::from_millis(1),
        ..Config::default()
    }
}

/// The console's line in the fake's runs: the Z3801A's.
const CONSOLE: (BaudRate, Framing) = (BaudRate::B19200, Framing::SevenOdd);

fn serial(text: &str) -> Serial {
    Serial::parse(text).expect("serial")
}

#[test]
fn a_run_defines_reads_back_calls_and_latches() {
    let mut unit = Fake::new("Z3801A", "3542A01548");
    let args = parse(&["--oncore-emu-bootloader"]).expect("arguments");
    run(&mut unit, &args, &serial("3542A01548"), quick(), CONSOLE).expect("started");
    assert_eq!(unit.compiled, CODE);
    assert_eq!(
        unit.sent[unit.sent.len() - 3..],
        ["hex 13BB0037 3CC061B", ".s", "relay"]
    );
    assert_eq!(
        unit.pending,
        [0],
        "the latch, after the call's carriage return"
    );
    assert_eq!(unit.settings, ["9600 8N1"]);
    assert!(unit.sent.iter().any(|line| line == "1 disable_gps_cmds"));
    assert!(!unit.sent.iter().any(|line| line == "halt"));
    assert_eq!(unit.breaks, 0);
}

#[test]
fn another_serial_or_an_unproven_model_is_returned_to_scpi_with_nothing_defined() {
    for (model, found, asked) in [
        ("Z3801A", "3542A01548", "3542A01549"),
        ("58503B", "L00000", "L00000"),
        ("Z3815A", "0000A00000", "0000A00000"),
        ("Z3817A", "3832A03064", "3832A03064"),
        ("", "0000A00000", "0000A00000"),
    ] {
        let mut unit = Fake::new(model, found);
        let args = parse(&[]).expect("arguments");
        assert!(run(&mut unit, &args, &serial(asked), quick(), CONSOLE).is_err());
        assert!(unit.compiled.is_empty(), "{model}");
        assert!(unit.sent.iter().any(|line| line == "halt"), "{model}");
        assert!(!unit.sent.iter().any(|line| line == "relay"));
    }
}

#[test]
fn a_failed_eeprom_read_is_left_with_halt() {
    let mut unit = Fake::new("Z3801A", "3542A01548");
    unit.eeprom_fails = true;
    let args = parse(&[]).expect("arguments");
    let why = run(&mut unit, &args, &serial("3542A01548"), quick(), CONSOLE)
        .expect_err("no EEPROM")
        .to_string();
    assert!(why.contains("nothing was defined"), "{why}");
    assert!(unit.at_scpi, "halt");
    assert!(unit.compiled.is_empty());
}

#[test]
fn each_proven_model_is_started() {
    for model in super::PROVEN {
        let mut unit = Fake::new(model, "3542A01548");
        let args = parse(&[]).expect("arguments");
        run(&mut unit, &args, &serial("3542A01548"), quick(), CONSOLE).expect(model);
        assert_eq!(unit.compiled, CODE, "{model}");
    }
}

#[test]
fn the_relay_is_read_back_wherever_the_dictionary_puts_it() {
    // The Z3816A 4001's and Z3805A 1.01.03's in the emulator, two past a
    // long word, and odd ones, which `,` would fault on but `rd` reads.
    for code_at in [CODE_AT, 0x10_ba72, 0x10_ba7e, 0x10_ba73, 0x10_ba7f] {
        let mut unit = Fake::new("Z3816A", "0000A00000");
        unit.code_at = code_at;
        let args = parse(&[]).expect("arguments");
        run(&mut unit, &args, &serial("0000A00000"), quick(), CONSOLE).expect("started");
        assert_eq!(unit.compiled, CODE, "{code_at:#x}");
        assert!(!unit.sent.iter().any(|line| line == "halt"), "{code_at:#x}");
    }
}

#[test]
fn a_difference_is_found_wherever_the_relay_is() {
    for code_at in [0x10_ba72, 0x10_ba73] {
        let mut unit = Fake::new("Z3816A", "0000A00000");
        unit.code_at = code_at;
        unit.corrupt = 2;
        let args = parse(&[]).expect("arguments");
        let why = run(&mut unit, &args, &serial("0000A00000"), quick(), CONSOLE)
            .expect_err("differs")
            .to_string();
        assert!(why.contains(&format!("{code_at:#08x}")), "{why}");
        assert!(unit.at_scpi);
    }
}

#[test]
fn a_dictionary_without_room_for_the_relay_and_rd_is_left_untouched() {
    // The code, its rings, its entry and rd: 784 + 64 + 20 + 92.
    for (free, room) in [(959, false), (960, true)] {
        let mut unit = Fake::new("Z3801A", "3542A01548");
        unit.here = FIRST_ENTRY + 0x1000 - free;
        let args = parse(&[]).expect("arguments");
        let started = run(&mut unit, &args, &serial("3542A01548"), quick(), CONSOLE);
        assert_eq!(started.is_ok(), room, "{free}: {started:?}");
        assert_eq!(unit.compiled.is_empty(), !room, "{free}");
    }
}

/// A run on `unit` that must stop before the relay runs, back at SCPI
/// with the engine's commands given back: why it stopped.
fn stopped_before_the_call(unit: &mut Fake) -> String {
    let args = parse(&["--oncore-emu-bootloader"]).expect("arguments");
    let why = run(&mut *unit, &args, &serial("3542A01548"), quick(), CONSOLE)
        .expect_err("stopped")
        .to_string();
    assert!(why.contains("nothing was started"), "{why}");
    assert_eq!(unit.relay, None, "{why}");
    assert!(unit.at_scpi, "halt: {why}");
    assert!(unit.lines.contains(&"0 disable_gps_cmds".to_owned()));
    assert!(unit.settings.is_empty() && unit.breaks == 0, "{why}");
    why
}

#[test]
fn arguments_that_reach_the_stack_otherwise_stop_the_run_before_the_call() {
    for echoes in [false, true] {
        let mut unit = Fake::new("Z3801A", "3542A01548");
        unit.echoes = echoes;
        unit.garble_arguments = true;
        let why = stopped_before_the_call(&mut unit);
        assert!(why.contains("not the call's 13BB0037 3CC061B"), "{why}");
    }
}

#[test]
fn a_call_echoed_otherwise_is_erased_before_its_carriage_return() {
    let mut unit = Fake::new("58503A", "3542A01548");
    unit.echoes = true;
    unit.garble_word = Some("relsy");
    let why = stopped_before_the_call(&mut unit);
    assert!(why.contains("echoed \"relay\" as \"relsy\""), "{why}");
    assert!(
        !unit.sent.iter().any(|line| line.contains("rels")),
        "erased"
    );
}

#[test]
fn a_call_the_console_answers_did_not_run_and_is_left_with_halt() {
    let mut unit = Fake::new("Z3801A", "3542A01548");
    unit.garble_word = Some("rela");
    let why = stopped_before_the_call(&mut unit);
    assert!(why.contains("rela: not found"), "{why}");
}

#[test]
fn a_console_that_echoes_is_started_too() {
    let mut unit = Fake::new("58503A", "3542A01548");
    unit.echoes = true;
    let args = parse(&["--oncore-emu-bootloader"]).expect("arguments");
    run(&mut unit, &args, &serial("3542A01548"), quick(), CONSOLE).expect("started");
    assert_eq!(unit.relay, Some(2));
    assert_eq!(unit.pending, [0], "latched");
}

#[test]
fn a_read_back_that_differs_is_defined_once_more_after_halt() {
    let mut unit = Fake::new("Z3801A", "3542A01548");
    unit.corrupt = 1;
    let args = parse(&[]).expect("arguments");
    run(&mut unit, &args, &serial("3542A01548"), quick(), CONSOLE).expect("started");
    assert_eq!(unit.compiled, CODE);
    let halt = unit
        .sent
        .iter()
        .position(|line| line == "halt")
        .expect("halt");
    assert!(unit.sent[..halt].contains(&"0 disable_gps_cmds".to_owned()));
    assert_eq!(
        unit.sent[unit.sent.len() - 3..],
        ["hex 13BB0037 0", ".s", "relay"]
    );
}

#[test]
fn a_second_difference_stops_the_run_back_at_scpi() {
    let mut unit = Fake::new("Z3801A", "3542A01548");
    unit.corrupt = 2;
    let args = parse(&[]).expect("arguments");
    assert!(run(&mut unit, &args, &serial("3542A01548"), quick(), CONSOLE).is_err());
    assert!(unit.at_scpi);
    assert!(!unit.sent.iter().any(|line| line == "relay"));
}

/// A run on `unit` that fails after the call, giving the unit `wait`
/// to answer at SCPI again: why it failed, which must say the relay may
/// be running.
fn failed_after_the_call(unit: &mut Fake, args: &[&str], wait: Duration) -> String {
    let args = parse(args).expect("arguments");
    let why = run_within(
        &mut *unit,
        &args,
        &serial("3542A01548"),
        quick(),
        CONSOLE,
        wait,
    )
    .expect_err("failed")
    .to_string();
    assert!(why.contains("the relay may be running, so "), "{why}");
    assert!(!unit.pending.contains(&0), "no latch: {why}");
    why
}

/// Long enough for the fake, which answers at once.
const BACK: Duration = Duration::from_secs(2);

#[test]
fn a_relay_that_does_not_answer_is_ended_by_a_break_for_each_setting() {
    let mut unit = Fake::new("Z3801A", "3542A01548");
    unit.answers = false;
    let why = failed_after_the_call(&mut unit, &["--oncore-emu-bootloader"], BACK);
    assert_eq!(unit.breaks, 2);
    assert!(why.contains("2 break(s) were sent to end it;"), "{why}");
    assert!(
        why.ends_with("the unit answers at SCPI again: HEWLETT-PACKARD,Z3801A,3542A01548,3543"),
        "{why}"
    );
    assert_eq!(
        unit.settings,
        ["9600 8N1", "19200 7O1"],
        "back at the console's line"
    );
}

#[test]
fn a_failure_after_the_call_still_ends_the_relay_with_its_breaks() {
    let mut unit = Fake::new("Z3801A", "3542A01548");
    unit.line_fails = true;
    let why = failed_after_the_call(&mut unit, &[], BACK);
    assert!(why.contains("the adapter went away"), "{why}");
    assert_eq!(unit.breaks, 1);
    assert!(why.contains("answers at SCPI again"), "{why}");
}

#[test]
fn a_call_whose_carriage_return_failed_to_write_is_ended_as_one_that_ran() {
    let mut unit = Fake::new("Z3801A", "3542A01548");
    unit.call_return_fails = true;
    let why = failed_after_the_call(&mut unit, &["--oncore-emu-bootloader"], BACK);
    assert!(why.starts_with("the link dropped"), "{why}");
    assert_eq!(unit.breaks, 2);
    assert!(why.contains("answers at SCPI again"), "{why}");
}

#[test]
fn every_break_is_sent_though_one_fails() {
    let mut unit = Fake::new("Z3801A", "3542A01548");
    unit.answers = false;
    unit.breaks_fail = 1;
    let why = failed_after_the_call(
        &mut unit,
        &["--oncore-emu-bootloader"],
        Duration::from_millis(500),
    );
    assert_eq!(unit.breaks, 2, "{why}");
    assert!(
        why.contains("2 break(s) were sent to end it, 1 failing: "),
        "{why}"
    );
}

#[test]
fn a_unit_that_does_not_answer_after_the_breaks_is_not_called_reset() {
    let mut unit = Fake::new("Z3801A", "3542A01548");
    unit.answers = false;
    unit.ignores_breaks = true;
    let why = failed_after_the_call(&mut unit, &[], Duration::from_millis(500));
    assert!(
        why.contains("the unit did not answer at SCPI (within 500ms: ")
            && why.ends_with("power cycle it"),
        "{why}"
    );
    assert!(!why.contains("reset"), "{why}");
}

#[test]
fn a_z3816a_whose_time_code_holds_its_answers_is_seen_by_its_echo() {
    let mut unit = Fake::new("Z3816A", "3542A01548");
    unit.answers = false;
    unit.time_code = true;
    let why = failed_after_the_call(&mut unit, &[], BACK);
    assert!(
        why.ends_with("send :PTIMe:TCODe:CONTinuous OFF before using it"),
        "{why}"
    );
}

/// A served fake, shared with the test that looks at it after: bytes
/// pass only while the client's line agrees with the unit's, and each
/// break the client sets is counted.
struct Shared(Arc<Mutex<Fake>>);

impl Shared {
    /// The fake, and whether the client's `stated` line agrees with its
    /// own.
    fn agreeing(&self, stated: PartialSettings) -> (MutexGuard<'_, Fake>, bool) {
        let fake = self.0.lock().expect("the fake");
        let (baud, framing) = fake.served.as_ref().expect("served").line;
        let agrees = agree(stated, Some(port_settings(baud, framing)));
        (fake, agrees)
    }
}

impl ServedPort for Shared {
    fn send(&mut self, bytes: &[u8], stated: PartialSettings) -> std::io::Result<()> {
        let (mut fake, agrees) = self.agreeing(stated);
        if agrees {
            fake.write_all(bytes)?;
        }
        Ok(())
    }

    fn heard(&mut self, buffer: &mut [u8], stated: PartialSettings) -> std::io::Result<usize> {
        let (mut fake, agrees) = self.agreeing(stated);
        if agrees {
            return fake.read(buffer);
        }
        while fake.read(buffer)? > 0 {}
        Ok(0)
    }

    fn set_break(&mut self, on: bool) -> std::io::Result<()> {
        let mut fake = self.0.lock().expect("the fake");
        if on {
            fake.breaks += 1;
        } else {
            fake.broke();
        }
        Ok(())
    }
}

/// The 9600 8N1 and 19200 7O1 of the tests over RFC 2217.
const AT_9600_8N1: (BaudRate, Framing) = (BaudRate::B9600, Framing::EightNone);
const AT_19200_7O1: (BaudRate, Framing) = (BaudRate::B19200, Framing::SevenOdd);

/// `unit` served over RFC 2217 on a loopback port, as the simulator
/// serves a receiver: bytes pass only while the client's line agrees
/// with the unit's, and each break the client sets is counted.  The
/// run's transport, connected at the console's line.
fn serve(unit: &Arc<Mutex<Fake>>) -> Rfc2217Transport<TcpStream> {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = listener.local_addr().expect("an address").to_string();
    let served = Arc::clone(unit);
    thread::spawn(move || {
        let (stream, _) = listener.accept().expect("a connection");
        serve_rfc2217_port(stream, Shared(served))
    });
    let console = unit
        .lock()
        .expect("the fake")
        .served
        .as_ref()
        .expect("served")
        .line;
    let settings = Settings {
        device: Address::Rfc2217(address.clone()),
        baud: console.0,
        framing: console.1,
        read_timeout: SERVED_READ,
    };
    Rfc2217Transport::connect(&address, &settings).expect("connected")
}

/// The transport's read timeout over RFC 2217 here.
const SERVED_READ: Duration = Duration::from_millis(20);

/// A run's timings over the loopback, where the server polls.
fn served_config() -> Config {
    Config {
        timeout: Duration::from_secs(2),
        idle: Duration::from_millis(50),
        ..Config::default()
    }
}

#[test]
fn over_rfc2217_a_run_moves_the_servers_line_to_the_relays_and_latches() {
    let unit = Arc::new(Mutex::new(
        Fake::new("Z3801A", "3542A01548").served(AT_19200_7O1, AT_9600_8N1),
    ));
    let port = serve(&unit);
    let args = parse(&["--oncore-emu-bootloader"]).expect("arguments");
    run(
        port,
        &args,
        &serial("3542A01548"),
        served_config(),
        AT_19200_7O1,
    )
    .expect("started");
    let unit = unit.lock().expect("the fake");
    assert_eq!(unit.compiled, CODE);
    let served = unit.served.as_ref().expect("served");
    assert_eq!(served.relay, Relay::Latched, "the latch got through");
    assert_eq!(served.line, AT_9600_8N1);
    assert_eq!(unit.breaks, 0);
}

#[test]
fn over_rfc2217_a_relay_that_does_not_answer_is_ended_by_breaks() {
    let unit = Arc::new(Mutex::new(
        Fake::new("Z3801A", "3542A01548").served(AT_19200_7O1, AT_9600_8N1),
    ));
    unit.lock().expect("the fake").answers = false;
    let port = serve(&unit);
    let args = parse(&["--oncore-emu-bootloader"]).expect("arguments");
    let why = run(
        port,
        &args,
        &serial("3542A01548"),
        served_config(),
        AT_19200_7O1,
    )
    .expect_err("no answer")
    .to_string();
    let unit = unit.lock().expect("the fake");
    assert_eq!(unit.breaks, 2);
    assert!(why.contains("the unit answers at SCPI again"), "{why}");
    assert_ne!(unit.served.as_ref().expect("served").relay, Relay::Latched);
}
