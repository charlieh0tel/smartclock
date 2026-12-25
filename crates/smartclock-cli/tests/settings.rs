//! `save-settings` reads a receiver's settings with queries alone, and
//! `restore-settings` sends back each that differs, in order, never a
//! serial port setting, and goes on past a setting the receiver
//! refuses.

#![cfg(unix)]

#[expect(dead_code, reason = "shared by tests that use more of it")]
mod common;
#[expect(dead_code, reason = "shared by tests that use more of it")]
mod simulator;

use std::collections::BTreeSet;
use std::path::Path;
use std::path::PathBuf;
use std::process::Output;
use std::sync::Arc;
use std::sync::Mutex;

use common::RunDir;
use common::cli;
use simulator::simulating_shared;
use simulator::text;
use smartclock::command::Class;
use smartclock::command::Dialect;
use smartclock::scpi::lookup;
use smartclock::types::BaudRate;
use smartclock::types::Framing;
use smartclock_sim::receiver::Receiver;
use smartclock_sim::settings::Masks;
use smartclock_sim::settings::Settings;

/// The position [`configured`] holds.
const HELD: &str = "S,+33,+51,+3.21000E+001,E,+151,+12,+4.00000E+000,+5.80000E+001";
/// The command that starts a survey.
const SURVEY: &str = ":GPS:POSition:SURVey:STATe ONCE";

/// The exit status of a restore that left a setting as it was.
const LEFT: i32 = 3;

/// A unit set up away from every default it can be.
fn configured() -> Settings {
    Settings {
        elevation_mask: 25,
        antenna_delay: "+1.54000E-007".to_owned(),
        holdover_threshold: 172_800,
        time_zone: (-5, -30),
        survey_at_powerup: false,
        timecode_format: "F1".to_owned(),
        ignored: BTreeSet::from([3, 17, 32]),
        holding: true,
        last_held: HELD.to_owned(),
        engine_held: HELD.to_owned(),
        event_enable: 60,
        alarm_enable: 200,
        enable: Masks {
            operation: 1,
            questionable: 2,
            hardware: 3,
            holdover: 4,
            powerup: 5,
        },
        positive: Masks {
            operation: 6,
            questionable: 7,
            hardware: 8,
            holdover: 9,
            powerup: 10,
        },
        negative: Masks {
            operation: 11,
            questionable: 12,
            hardware: 13,
            holdover: 14,
            powerup: 15,
        },
        ..Settings::default()
    }
}

/// The default receiver, holding, with `settings`.
fn holding(settings: Settings) -> Receiver {
    let mut receiver = Receiver::default();
    receiver.settings = settings;
    receiver
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// The commands sent, one a line.
fn commands(sent: &Arc<Mutex<Vec<u8>>>) -> Vec<String> {
    text(sent)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The commands sent that are not queries.
fn sets(sent: &Arc<Mutex<Vec<u8>>>) -> Vec<String> {
    commands(sent)
        .into_iter()
        .filter(|c| {
            !c.split_whitespace()
                .next()
                .unwrap_or_default()
                .ends_with('?')
        })
        .collect()
}

/// Save `receiver`'s settings to a file in `dir`.
fn saved(dir: &RunDir, receiver: Receiver) -> PathBuf {
    let (device, sent, _) = simulating_shared(receiver, None);
    let file = dir.0.join("settings.toml");
    let path = file.to_str().expect("a UTF-8 path");
    let output = cli(&["--device", &device, "save-settings", "--out", path]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(sets(&sent), Vec::<String>::new(), "save sent a set");
    file
}

/// Restore `file` to `receiver`, with `extra` arguments: the output,
/// what was sent, and the receiver after.
fn restored(
    file: &Path,
    receiver: Receiver,
    extra: &[&str],
) -> (Output, Arc<Mutex<Vec<u8>>>, Receiver) {
    let (device, sent, shared) = simulating_shared(receiver, None);
    let path = file.to_str().expect("a UTF-8 path");
    let mut args = vec!["--device", &device, "restore-settings", "--from", path];
    args.extend_from_slice(extra);
    let output = cli(&args);
    let after = std::mem::take(&mut *shared.lock().expect("receiver"));
    (output, sent, after)
}

#[test]
fn a_restore_onto_a_wiped_unit_brings_back_every_setting() {
    let dir = RunDir::new("settings-round-trip");
    let file = saved(&dir, holding(configured()));
    let (output, _, after) = restored(&file, Receiver::wiped(), &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(after.settings, configured());
    assert!(
        stderr(&output).contains("0 left, 0 failed"),
        "{}",
        stderr(&output)
    );

    // A second restore finds nothing to send.
    let (output, sent, _) = restored(&file, after, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(sets(&sent), Vec::<String>::new());
}

/// What a restore onto a unit holding another position sends to set it.
fn position_sets(sent: &Arc<Mutex<Vec<u8>>>) -> Vec<String> {
    sets(sent)
        .into_iter()
        .filter(|c| c.starts_with(":GPS:POSition ") || c == SURVEY)
        .collect()
}

#[test]
fn a_unit_holding_another_position_surveys_before_it_is_sent() {
    let dir = RunDir::new("settings-held-elsewhere");
    let file = saved(&dir, holding(configured()));
    let (output, sent, after) = restored(&file, Receiver::default(), &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        position_sets(&sent),
        [SURVEY.to_owned(), format!(":GPS:POSition {HELD}")]
    );
    assert_eq!(after.settings, configured());
    assert!(
        stdout(&output).contains("a survey is started first"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn a_dry_run_shows_the_survey() {
    let dir = RunDir::new("settings-dry-run-survey");
    let file = saved(&dir, holding(configured()));
    let (output, sent, after) = restored(&file, Receiver::default(), &["--dry-run"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(sets(&sent), Vec::<String>::new());
    assert_eq!(after.settings, Settings::holding());
    let report = stdout(&output);
    let survey = report.find(SURVEY).expect("the survey");
    let position = report
        .find(&format!(":GPS:POSition {HELD}"))
        .expect("the position");
    assert!(survey < position, "{report}");
}

/// A receiver that refused the saved position answers with it and holds
/// another; it is not taken for restored.
#[test]
fn a_position_once_refused_is_sent_again() {
    let dir = RunDir::new("settings-refused-position");
    let file = saved(&dir, holding(configured()));
    let mut receiver = Receiver::default();
    receiver.respond(&format!(":GPS:POSition {HELD}"));
    assert_eq!(receiver.settings.last_held, HELD);
    assert_ne!(receiver.settings.engine_held, HELD);
    let (output, sent, after) = restored(&file, receiver, &[]);
    assert!(output.status.code() == Some(0), "{}", stderr(&output));
    assert_eq!(position_sets(&sent).len(), 2, "{:?}", sets(&sent));
    assert_eq!(after.settings.engine_held, HELD);
}

#[test]
fn a_position_refused_after_the_survey_says_the_unit_is_surveying() {
    let dir = RunDir::new("settings-left-surveying");
    let file = saved(&dir, holding(configured()));
    let mut receiver = Receiver::default();
    receiver.refused.push(":GPS:POSition".to_owned());
    let (output, _, after) = restored(&file, receiver, &[]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(!after.settings.holding);
    let report = stdout(&output);
    assert!(report.contains("failed    position"), "{report}");
    assert!(
        report.contains("the receiver is now surveying")
            && report.contains("run restore-settings again"),
        "{report}"
    );
}

/// The Z3805A 1.01.03 refuses the survey while it holds a position, and
/// takes another position all the same.
#[test]
fn a_refused_survey_does_not_stop_the_position() {
    let dir = RunDir::new("settings-survey-refused");
    let file = saved(&dir, holding(configured()));
    let mut receiver = Receiver::default();
    receiver
        .refused
        .push(":GPS:POSition:SURVey:STATe".to_owned());
    receiver.replaces_position = true;
    let (output, _, after) = restored(&file, receiver, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(after.settings, configured());
    assert!(
        stdout(&output).contains("sending the position anyway"),
        "{}",
        stdout(&output)
    );

    // Refused both, it still holds what it held, whatever it answers.
    let mut receiver = Receiver::default();
    receiver
        .refused
        .push(":GPS:POSition:SURVey:STATe".to_owned());
    let (output, _, after) = restored(&file, receiver, &[]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(after.settings.holding);
    assert!(
        stdout(&output).contains("in position hold, not surveying"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn a_dry_run_sends_only_queries() {
    let dir = RunDir::new("settings-dry-run");
    let file = saved(&dir, holding(configured()));
    let (output, sent, after) = restored(&file, Receiver::wiped(), &["--dry-run"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(sets(&sent), Vec::<String>::new());
    assert_eq!(after.settings, Settings::default());
    assert!(
        stdout(&output).contains("would     elevation_mask"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn the_serial_port_is_printed_and_never_sent() {
    let dir = RunDir::new("settings-serial-port");
    let file = saved(
        &dir,
        holding(Settings {
            baud: 9600,
            framing: Framing::SevenOdd,
            ..configured()
        }),
    );
    let text = std::fs::read_to_string(&file).expect("the file");
    for line in ["data_bits = \"+7\"", "stop_bits = \"+1\""] {
        assert!(text.contains(line), "{text}");
    }
    let (output, sent, after) = restored(&file, Receiver::wiped(), &[]);
    assert_eq!(output.status.code(), Some(LEFT), "{}", stderr(&output));
    assert_eq!(after.settings.baud, Settings::default().baud);
    assert_eq!(after.settings.framing, Settings::default().framing);
    for line in [
        "left      baud",
        "left      data_bits",
        "unchanged stop_bits",
    ] {
        assert!(stdout(&output).contains(line), "{}", stdout(&output));
    }
    for command in sets(&sent) {
        let class = lookup(Dialect::Hp58503, &command).map(|spec| spec.class);
        assert_eq!(class, Some(Class::Control), "sent {command}");
        assert!(!command.contains("COMM"), "sent {command}");
    }
}

/// A file saved before the data and stop bits were recorded restores
/// as it did, leaving them alone.
#[test]
fn a_file_without_the_data_and_stop_bits_still_restores() {
    let dir = RunDir::new("settings-older-file");
    let file = saved(&dir, holding(configured()));
    let older: String = std::fs::read_to_string(&file)
        .expect("the file")
        .lines()
        .filter(|line| !line.starts_with("data_bits") && !line.starts_with("stop_bits"))
        .map(|line| format!("{line}\n"))
        .collect();
    std::fs::write(&file, older).expect("edited");
    let (output, _, after) = restored(&file, Receiver::wiped(), &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(after.settings, configured());
    assert!(!stdout(&output).contains("_bits"), "{}", stdout(&output));
}

/// A Z3801A's serial port is saved, all four of its queries, and on
/// restore compared and never sent.
#[test]
fn a_z3801as_serial_port_is_saved_and_never_sent() {
    let dir = RunDir::new("settings-z3801a-serial-port");
    let file = saved(
        &dir,
        Receiver::z3801a().at_line(BaudRate::B19200, Framing::SevenOdd),
    );
    let text = std::fs::read_to_string(&file).expect("the file");
    for line in [
        "baud = \"+19200\"",
        "parity = \"ODD\"",
        "data_bits = \"+7\"",
        "stop_bits = \"+1\"",
    ] {
        assert!(text.contains(line), "{text}");
    }
    let (output, sent, _) = restored(
        &file,
        Receiver::z3801a().at_line(BaudRate::B9600, Framing::EightNone),
        &[],
    );
    for line in ["left      baud", "left      parity", "left      data_bits"] {
        assert!(stdout(&output).contains(line), "{}", stdout(&output));
    }
    for command in sets(&sent) {
        assert!(!command.contains("COMM"), "sent {command}");
    }
}

/// The Z3801A's tree has a set command for every setting too, some
/// spelled its own way.
#[test]
fn a_z3801a_has_every_setting_restored_in_its_own_tree() {
    let dir = RunDir::new("settings-z3801a");
    let unit = |settings| {
        let mut receiver = Receiver::z3801a();
        receiver.settings = settings;
        receiver
    };
    let file = saved(&dir, unit(configured()));
    let (output, sent, after) = restored(&file, unit(Settings::default()), &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(after.settings, configured());
    let sets = sets(&sent);
    for command in &sets {
        let class = lookup(Dialect::Z3801, command).map(|spec| spec.class);
        assert_eq!(class, Some(Class::Control), "sent {command}");
    }
    for command in [
        ":PTIMe:GPSystem:EMANgle +25",
        ":PTIMe:GPSystem:ADELay +1.54000E-007",
        ":ROSCillator:HOLDover:DURation:THReshold +172800",
    ] {
        assert!(sets.iter().any(|sent| sent == command), "{sets:?}");
    }
}

/// The Z3817A takes a setting for its GPS engine and never sends it, so
/// the table gives it none of them: all are left, and nothing is sent.
#[test]
fn a_z3817as_settings_are_left() {
    let dir = RunDir::new("settings-z3817a");
    let file = saved(&dir, Receiver::z3817a());
    let text = std::fs::read_to_string(&file).expect("the file");
    std::fs::write(
        &file,
        text.replace("[settings]\n", "[settings]\nelevation_mask = \"+25\"\n"),
    )
    .expect("edited");
    let (output, sent, _) = restored(&file, Receiver::z3817a(), &[]);
    assert_eq!(output.status.code(), Some(LEFT), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("left      elevation_mask"),
        "{}",
        stdout(&output)
    );
    assert_eq!(sets(&sent), Vec::<String>::new());
}

#[test]
fn another_models_file_is_refused_before_anything_is_set() {
    let dir = RunDir::new("settings-model");
    let file = saved(&dir, Receiver::z3801a());
    let (output, sent, after) = restored(&file, Receiver::wiped(), &[]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("Z3801A's settings and this is a 58503A"),
        "{}",
        stderr(&output)
    );
    assert_eq!(sets(&sent), Vec::<String>::new());
    assert_eq!(after.settings, Settings::default());
}

#[test]
fn a_setting_the_receiver_refuses_does_not_stop_the_rest() {
    let dir = RunDir::new("settings-refused");
    let file = saved(&dir, holding(configured()));
    let mut receiver = Receiver::wiped();
    receiver.refused.push(":PTIMe:TZONe".to_owned());
    let (output, _, after) = restored(&file, receiver, &[]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("failed    time_zone"),
        "{}",
        stdout(&output)
    );
    assert_eq!(
        after.settings,
        Settings {
            time_zone: Settings::default().time_zone,
            ..configured()
        }
    );
}

#[test]
fn a_value_out_of_the_tables_range_is_not_sent() {
    let dir = RunDir::new("settings-range");
    let file = saved(&dir, holding(configured()));
    let edited = std::fs::read_to_string(&file)
        .expect("the file")
        .replace("elevation_mask = \"+25\"", "elevation_mask = \"95\"");
    std::fs::write(&file, edited).expect("edited");
    let (output, sent, after) = restored(&file, Receiver::wiped(), &[]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(
        !sets(&sent).iter().any(|c| c.contains("EMANgle")),
        "{:?}",
        sets(&sent)
    );
    assert_eq!(
        after.settings,
        Settings {
            elevation_mask: Settings::default().elevation_mask,
            ..configured()
        }
    );
}

#[test]
fn a_file_with_a_setting_it_does_not_know_is_refused_whole() {
    let dir = RunDir::new("settings-unknown");
    let file = saved(&dir, Receiver::default());
    let edited = std::fs::read_to_string(&file)
        .expect("the file")
        .replace("[serial_port]", "[serial_port]\nlanguage = \"INSTALL\"");
    std::fs::write(&file, edited).expect("edited");
    let (output, sent, _) = restored(&file, Receiver::wiped(), &[]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert_eq!(sets(&sent), Vec::<String>::new());
}

#[test]
fn settings_are_sent_position_first_and_the_alarm_last() {
    let dir = RunDir::new("settings-order");
    let file = saved(&dir, holding(configured()));
    let (output, sent, _) = restored(&file, Receiver::wiped(), &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let sets = sets(&sent);
    let at = |header: &str| {
        sets.iter()
            .position(|c| c.starts_with(header))
            .unwrap_or_else(|| panic!("{header} not sent: {sets:?}"))
    };
    let order = [
        ":GPS:POSition ",
        ":GPS:POSition:SURVey:STATe:POWerup",
        ":GPS:SATellite:TRACking:EMANgle",
        ":GPS:SATellite:TRACking:IGNore",
        ":GPS:REFerence:ADELay",
        ":SYNChronization:HOLDover:DURation:THReshold",
        ":PTIMe:TZONe",
        ":PTIMe:TCODe:FORMat",
        ":STATus:OPERation:PTRansition",
        ":STATus:OPERation:NTRansition",
        ":STATus:OPERation:ENABle",
        "*ESE",
        "*SRE",
    ];
    let positions: Vec<usize> = order.iter().map(|header| at(header)).collect();
    let mut sorted = positions.clone();
    sorted.sort_unstable();
    assert_eq!(positions, sorted, "{sets:?}");
}

#[test]
fn an_existing_file_is_not_overwritten() {
    let dir = RunDir::new("settings-existing");
    let file = saved(&dir, Receiver::default());
    let (device, _, _) = simulating_shared(Receiver::default(), None);
    let path = file.to_str().expect("a UTF-8 path");
    let output = cli(&["--device", &device, "save-settings", "--out", path]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
}

#[test]
fn a_unit_surveying_when_saved_keeps_no_position() {
    let dir = RunDir::new("settings-surveying");
    let file = saved(&dir, Receiver::wiped());
    let contents = std::fs::read_to_string(&file).expect("the file");
    assert!(!contents.contains("\nposition ="), "{contents}");
    let (output, sent, after) = restored(&file, Receiver::default(), &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        !sets(&sent).iter().any(|c| c.starts_with(":GPS:POSition ")),
        "{:?}",
        sets(&sent)
    );
    assert!(after.settings.holding);
}
