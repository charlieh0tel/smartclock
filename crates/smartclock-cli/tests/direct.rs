//! Direct mode has no gate: it sends whatever it is given, including
//! the dangerous commands the daemon sends only under `--allow-raw`.

mod simulator;

use std::process::Command;

use simulator::simulator;
use simulator::text;

/// A command the table marks raw.  The simulator does not know it and
/// refuses it, so it changes nothing.
const RAW: &str = ":SYSTem:COMMunicate:SERial1:BAUD 19200";

#[test]
fn a_command_the_daemon_gates_behind_raw_is_sent_directly() {
    let (device, sent) = simulator();
    let output = Command::new(env!("CARGO_BIN_EXE_smartclock-cli"))
        .env_remove("SMARTCLOCK_SERIAL")
        .env_remove("SMARTCLOCK_DEVICE")
        .args(["--device", &device, "query", RAW])
        .output()
        .expect("run the tool");
    let sent = text(&sent);
    assert!(
        sent.contains(RAW),
        "{sent:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}
