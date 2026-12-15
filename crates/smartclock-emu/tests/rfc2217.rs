//! The host port served over RFC 2217 (docs/emulator.md, "The ports"):
//! a client is heard only at the line settings the firmware programmed
//! the DUART's channel B to, so the attach probe has to find them, as
//! on a real port.  On the default core, so only with `mc683xx`.

#![cfg(feature = "mc683xx")]

mod common;

use std::time::Duration;

use common::Emulator;
use common::Scratch;
use smartclock::attach::attach;
use smartclock::session::Config;
use smartclock::transport::Address;
use smartclock::transport::serial::Settings;
use smartclock::types::BaudRate;
use smartclock::types::Framing;

/// Settings the Z3805A's host port is not at, which the probe tries
/// first.
const WRONG: (BaudRate, Framing) = (BaudRate::B9600, Framing::SevenOdd);

/// Where the firmware puts channel B on the bench unit's EEPROM.
const PROGRAMMED: (BaudRate, Framing) = (BaudRate::B19200, Framing::EightNone);

/// How long a wrong setting is given before the next is tried.
const TRY: Duration = Duration::from_secs(2);

#[test]
fn the_probe_finds_the_host_port_behind_rfc2217() {
    let eeprom = Scratch::new("rfc2217");
    let emulator = Emulator::start_past_self_test_on("rfc2217://127.0.0.1:0", &eeprom.0, &[]);
    let settings = Settings {
        device: Address::parse(&emulator.host),
        baud: WRONG.0,
        framing: WRONG.1,
        ..Settings::default()
    };
    let config = Config {
        timeout: TRY,
        ..Config::default()
    };
    let mut attached = attach(&settings, &config).expect("found by the probe");
    assert!(attached.probed);
    assert_eq!((attached.baud, attached.framing), PROGRAMMED);
    assert_eq!(attached.device.identity().model, "Z3805A");
    let reply = attached
        .device
        .session()
        .query("*IDN?")
        .expect("answered at the settings found");
    let identity = reply.one_line("identity").expect("one line");
    assert!(identity.contains("Z3805A"), "{identity}");
    emulator.kill();
}
