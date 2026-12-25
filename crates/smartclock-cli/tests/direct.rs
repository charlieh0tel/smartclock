//! Direct mode has no gate: it sends whatever it is given, including
//! the dangerous commands the daemon sends only under `--allow-raw`.
//! What identifying the receiver reads off its error queue is shown,
//! and so is what `diagnose` reads off it.

mod simulator;

use std::process::Command;
use std::process::Output;

use simulator::simulating;
use simulator::simulating_endless;
use simulator::simulator;
use simulator::text;
use smartclock::device::LOG_3543_CAPACITY;
use smartclock::device::LOG_WRAP_CAPACITY;
use smartclock::types::HoldoverWaitReason;
use smartclock_sim::receiver::Receiver;

/// A command the table marks raw.  The simulator does not know it and
/// refuses it, so it changes nothing.
const RAW: &str = ":SYSTem:COMMunicate:SERial1:BAUD 19200";

/// A query whose answer outlasts one exchange's deadline: a full
/// diagnostic log.
const BULK: &str = ":DIAGnostic:LOG:READ:ALL?";

/// The reset-cause log's whole read, marked bulk too.
const RESET_LOG_BULK: &str = ":DIAGnostic:SLOG:READ:ALL?";

/// Run `smartclock-cli` with `args`, none of its settings taken from
/// the environment.
fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_smartclock-cli"))
        .env_remove("SMARTCLOCK_SERIAL")
        .env_remove("SMARTCLOCK_DEVICE")
        .args(args)
        .output()
        .expect("run the tool")
}

#[test]
fn a_command_the_daemon_gates_behind_raw_is_sent_directly() {
    let (device, sent) = simulator();
    let output = cli(&["--device", &device, "query", RAW]);
    let sent = text(&sent);
    assert!(
        sent.contains(RAW),
        "{sent:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn errors_identifying_the_receiver_read_off_its_queue_are_printed() {
    let mut receiver = Receiver::default();
    receiver.queue_error(-113, "Undefined header");
    receiver.queue_error(-108, "Parameter not allowed");
    let (device, _) = simulating(receiver);
    let output = cli(&["--device", &device, "query", "*IDN?"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    for entry in [
        "-113,\"Undefined header\"",
        "-108,\"Parameter not allowed\"",
    ] {
        assert!(
            stderr.contains(&format!("the receiver also held: {entry}\n")),
            "{stderr}"
        );
    }
}

#[test]
fn errors_diagnose_reads_off_the_queue_are_printed() {
    let mut receiver = Receiver::default();
    receiver.raising.push((
        ":DIAGnostic:LOG:COUNt?".to_owned(),
        -330,
        "Self-test failed".to_owned(),
    ));
    let (device, _) = simulating(receiver);
    let output = cli(&["--device", &device, "diagnose"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(
        stderr.contains("the receiver also held: -330,\"Self-test failed\"\n"),
        "{stderr}"
    );
}

#[test]
fn probe_skips_a_query_too_long_for_one_exchange() {
    let (device, sent) = simulating_endless(Receiver::default(), Some(BULK));
    let output = cli(&["--device", &device, "probe"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!text(&sent).contains(BULK), "{stdout}");
    for bulk in [BULK, RESET_LOG_BULK] {
        assert!(
            stdout
                .lines()
                .any(|line| line.starts_with("skipped") && line.contains(bulk)),
            "{stdout}"
        );
    }
    assert!(stdout.contains(", 2 skipped"), "{stdout}");
}

/// A query that asks a log whether it overwrites.
const WRAP: &str = ":DIAGnostic:LOG:WRAP?";

/// What the `entries` line adds to the count of a full log that
/// records nothing more.
const STOPPED: &str = ", full and recording nothing more until it is cleared";

/// A receiver whose table lists the wrap query, answering `wrap`.
fn wrap_receiver(wrap: bool) -> Receiver {
    let mut receiver = Receiver::default();
    receiver.identity = "HEWLETT-PACKARD,58503B,3800A00000,1.01.04".to_owned();
    receiver.log_wrap = Some(wrap);
    receiver
}

/// The `entries` line `diagnose` printed against `receiver`, and
/// whether it asked the wrap query.
fn entries_line(receiver: Receiver) -> (String, bool) {
    let (device, sent) = simulating(receiver);
    let output = cli(&["--device", &device, "diagnose"]);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let entries = stdout
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("entries"))
        .expect("entries line")
        .trim()
        .to_owned();
    (entries, text(&sent).contains(WRAP))
}

#[test]
fn diagnose_says_a_full_log_that_overwrites_is_not_copied() {
    let (entries, asked) = entries_line(wrap_receiver(true));
    assert!(asked);
    assert_eq!(entries, "222, full and overwriting");
}

#[test]
fn diagnose_says_a_full_log_that_does_not_overwrite_has_stopped() {
    assert_eq!(
        entries_line(wrap_receiver(false)),
        (format!("222{STOPPED}"), true)
    );
}

#[test]
fn diagnose_says_a_full_log_that_never_wraps_has_stopped_without_asking() {
    for identity in [
        "HEWLETT-PACKARD,58503A,0000A00000,3704-C",
        "HEWLETT-PACKARD,Z3816A,0000A00000,4001-A",
    ] {
        let mut receiver = Receiver::default();
        receiver.identity = identity.to_owned();
        receiver.log_wrap = Some(true);
        assert_eq!(receiver.log_entries(), LOG_WRAP_CAPACITY);
        assert_eq!(entries_line(receiver), (format!("222{STOPPED}"), false));
    }
}

#[test]
fn diagnose_says_a_log_at_the_3543_capacity_has_stopped() {
    let mut receiver = Receiver::z3801a();
    receiver.log_capacity = LOG_3543_CAPACITY;
    receiver.refill_log();
    assert_eq!(entries_line(receiver), (format!("225{STOPPED}"), false));
}

#[test]
fn diagnose_does_not_ask_a_log_below_capacity_whether_it_overwrites() {
    let mut receiver = wrap_receiver(true);
    receiver.clear_log();
    assert!(receiver.log_entries() < LOG_WRAP_CAPACITY);
    let (entries, asked) = entries_line(receiver);
    assert!(!asked);
    assert!(!entries.contains("overwriting"), "{entries}");
}

#[test]
fn diagnose_prints_the_plain_count_when_the_receiver_refuses_the_query() {
    let mut receiver = wrap_receiver(true);
    receiver.log_wrap = None;
    assert_eq!(receiver.log_entries(), LOG_WRAP_CAPACITY);
    assert_eq!(entries_line(receiver), ("222".to_owned(), true));
}

#[test]
fn diagnose_does_not_ask_a_model_whose_firmware_lacks_the_query() {
    let mut receiver = Receiver::z3801a();
    receiver.log_wrap = Some(true);
    assert_eq!(receiver.log_entries(), LOG_WRAP_CAPACITY);
    assert_eq!(entries_line(receiver), ("222".to_owned(), false));
}

/// The text after `label` on the line `diagnose` printed it on.
fn labeled(stdout: &str, label: &str) -> Option<String> {
    stdout
        .lines()
        .find_map(|line| line.trim_start().strip_prefix(label))
        .map(|text| text.trim().to_owned())
}

/// What `diagnose` printed against a receiver whose log holds
/// `restarts`, oldest first, after a clear, and whose status bits are
/// as a warm start leaves them.
fn diagnose_warm(restarts: &[&str]) -> String {
    let mut receiver = Receiver::default();
    receiver.clear_log();
    for message in restarts {
        receiver.log_event(message);
        receiver.log_event("GPS lock started");
    }
    receiver.warm_restarted = true;
    let (device, _) = simulating(receiver);
    let output = cli(&["--device", &device, "diagnose"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn diagnose_reads_a_warm_start_off_the_log_and_says_the_flags_are_unknown() {
    let stdout = diagnose_warm(&["Power on", "Re-boot"]);
    assert_eq!(
        labeled(&stdout, "operation").as_deref(),
        Some("register 18: locked, reference valid; unknown: position hold"),
        "{stdout}"
    );
    assert_eq!(
        labeled(&stdout, "powerup").as_deref(),
        Some("register 0: none; unknown: first satellite tracked, oven warm, date and time valid"),
        "{stdout}"
    );
    let why = labeled(&stdout, "last start").expect("the last start line");
    assert!(why.contains("docs/firmware/restart.md"), "{stdout}");
}

#[test]
fn diagnose_takes_clear_flags_as_clear_after_a_later_cold_start() {
    let stdout = diagnose_warm(&["Re-boot", "Power on"]);
    assert_eq!(
        labeled(&stdout, "operation").as_deref(),
        Some("register 18: locked, reference valid"),
        "{stdout}"
    );
    assert_eq!(
        labeled(&stdout, "powerup").as_deref(),
        Some("register 0: none"),
        "{stdout}"
    );
    assert_eq!(labeled(&stdout, "last start"), None, "{stdout}");
}

/// What `diagnose` printed of `receiver`'s lock, down to its oscillator.
fn lock_section(receiver: Receiver) -> String {
    let (device, _) = simulating(receiver);
    let output = cli(&["--device", &device, "diagnose"]);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let start = stdout.find("\nLock\n").expect("the lock");
    let end = stdout.find("\nOscillator\n").expect("the oscillator");
    stdout[start..end].to_owned()
}

#[test]
fn diagnose_warns_of_a_hold_at_once_and_says_it_looked_once() {
    for (reason, words, advice) in [
        (
            HoldoverWaitReason::None,
            "the receiver gives no reason",
            ":GPS:REFerence:ADELay <seconds>",
        ),
        (
            HoldoverWaitReason::Hardware,
            "a hardware reason the receiver does not name",
            ":GPS:POSition:SURVey:STATe ONCE",
        ),
        (
            HoldoverWaitReason::Limit,
            "62.0 ms from GPS",
            ":SYNChronization:HOLDover:RECovery:LIMit:IGNore",
        ),
    ] {
        let lock = lock_section(Receiver::default().waiting_for(reason));
        for text in ["warning ", words, "seen at this one moment only", advice] {
            assert!(lock.contains(text), "no {text:?} in {lock}");
        }
        assert!(!lock.contains("not waiting"), "{lock}");
    }
}

#[test]
fn diagnose_does_not_warn_of_a_hold_the_receiver_accounts_for() {
    let mut faulty = Receiver::default().waiting_for(HoldoverWaitReason::Hardware);
    faulty.hardware = 1 << 8;
    for receiver in [
        Receiver::default(),
        Receiver::faulty(),
        Receiver::default().waiting_for(HoldoverWaitReason::Gps),
        faulty,
    ] {
        let lock = lock_section(receiver);
        assert!(!lock.contains("warning"), "{lock}");
    }
}
