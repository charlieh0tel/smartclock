//! `save-settings` and `restore-settings`: the settings a receiver keeps
//! in its NV register, read with their queries into a TOML file and
//! sent back with their set commands (docs/flasher.md, "Saving and
//! restoring settings").  A firmware of another revision refuses the
//! NV register and takes its defaults (`nv_slot_valid`, `nv_restore`;
//! docs/firmware/nv-settings.tsv), so these carry the settings across
//! a firmware change.

use std::collections::BTreeSet;
use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use anyhow::Context as _;
use anyhow::Result;
use jiff::Timestamp;
use smartclock::client::Daemon;
use smartclock::command::CommandId;
use smartclock::command::Dialect;
use smartclock::command::Spec;
use smartclock::device::dialect_for;
use smartclock::device::spec_for;
use smartclock::error::Error;
use smartclock::parse;
use smartclock::parse::Identity;
use smartclock::scpi::check_argument;
use smartclock::session::Config;
use smartclock::session::Session;
use smartclock::transport::Transport;
use smartclock::types::Datum;
use toml::Table;
use toml::Value;

/// How long a set is given.  One for the GPS engine is answered only
/// once the engine has taken it: in the emulator, 5.04 s of the board's
/// time for a position on the Z3805A 1.01.03, past the default timeout,
/// and 4 s for an antenna delay on the others.
const SET_TIMEOUT: Duration = Duration::from_secs(30);

/// `config` waiting at least [`SET_TIMEOUT`] for a prompt.
pub(crate) fn outlasting_a_set(config: Config) -> Config {
    Config {
        timeout: config.timeout.max(SET_TIMEOUT),
        ..config
    }
}

/// The exit status of a `restore-settings` that left a setting as it
/// was: one the receiver's model has no command for, or the serial
/// port's, which is never sent.  Apart from 1, which a failure exits
/// with, and 2, clap's for a mistaken command line.
const EXIT_LEFT: u8 = 3;

/// The file's tables.
const RECEIVER: &str = "receiver";
const SETTINGS_TABLE: &str = "settings";
const SERIAL_PORT_TABLE: &str = "serial_port";

/// The `[receiver]` keys, `*IDN?`'s fields and when it was saved.
const MODEL: &str = "model";
const SERIAL: &str = "serial";
const FIRMWARE: &str = "firmware";
const MANUFACTURER: &str = "manufacturer";
const SAVED: &str = "saved";

/// How a setting's saved answer is compared with the receiver's and
/// sent back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    /// Sent as the query answered it.
    AsAnswered,
    /// The query's 0 or 1, sent as the set command's OFF or ON
    /// (097-59551-02 5-12).
    OnOff,
    /// The PRNs ignored, `+0` for none (097-59551-02 5-14): set by
    /// including those ignored now but not saved and ignoring those
    /// saved but not ignored now, since the set commands add to the
    /// lists.
    Ignored,
    /// The position held, saved only while the receiver holds one
    /// (`:GPS:POSition:HOLD:STATe?` 1).  Sending it holds there.
    Held,
}

/// One setting the receiver keeps in its NV register: its key in the
/// file, the operations that read and set it, and what sending it does
/// besides, from the manual.
#[derive(Debug)]
struct Setting {
    /// Its key in the file's `[settings]`.
    key: &'static str,
    /// The query whose answer is saved.
    query: CommandId,
    /// The command that sets it.
    set: CommandId,
    form: Form,
    /// What sending it does beyond setting it, with the page saying so.
    effect: Option<&'static str>,
}

impl Setting {
    const fn plain(key: &'static str, query: CommandId, set: CommandId) -> Self {
        Self {
            key,
            query,
            set,
            form: Form::AsAnswered,
            effect: None,
        }
    }
}

/// The settings saved and restored, in the order `restore-settings`
/// sends them (docs/flasher.md, "Saving and restoring settings"): the
/// position first, since holding it ends a survey (097-59551-02 5-10)
/// and an elevation mask above 15 degrees is not for a survey (5-13);
/// then each status group's transition filters, then their enables,
/// then `*ESE` and `*SRE`, so that the alarm is the last thing set.
const SETTINGS: &[Setting] = &[
    Setting {
        key: "position",
        query: CommandId::PositionHoldLast,
        set: CommandId::PositionSet,
        form: Form::Held,
        effect: Some("holds this position and stops any survey (097-59551-02 5-9, 5-10)"),
    },
    Setting {
        key: "survey_at_powerup",
        query: CommandId::SurveyPowerup,
        set: CommandId::SurveyPowerupSet,
        form: Form::OnOff,
        effect: None,
    },
    Setting::plain(
        "elevation_mask",
        CommandId::ElevationMask,
        CommandId::ElevationMaskSet,
    ),
    Setting {
        key: "ignored_satellites",
        query: CommandId::SatIgnore,
        set: CommandId::SatIgnoreSet,
        form: Form::Ignored,
        effect: None,
    },
    Setting {
        key: "antenna_delay",
        query: CommandId::AntennaDelay,
        set: CommandId::AntennaDelaySet,
        form: Form::AsAnswered,
        effect: Some("can put a locked receiver into holdover (097-59551-02 5-17)"),
    },
    Setting::plain(
        "holdover_threshold",
        CommandId::HoldoverThresh,
        CommandId::HoldoverThreshSet,
    ),
    Setting {
        key: "time_zone",
        query: CommandId::Tzone,
        set: CommandId::TzoneSet,
        form: Form::AsAnswered,
        effect: Some(
            "offsets every time and date the receiver reports, its time code's \
             among them, from UTC (097-59551-02 5-57, 5-60)",
        ),
    },
    Setting {
        key: "timecode_format",
        query: CommandId::TimecodeFormat,
        set: CommandId::TimecodeFormatSet,
        form: Form::AsAnswered,
        effect: Some("changes the time code's format, F1 to T1 and F2 to T2 (097-z3801-01 4-13)"),
    },
    Setting::plain(
        "operation_positive_transition",
        CommandId::OperPositiveTransition,
        CommandId::OperPositiveTransitionSet,
    ),
    Setting::plain(
        "questionable_positive_transition",
        CommandId::QuestPositiveTransition,
        CommandId::QuestPositiveTransitionSet,
    ),
    Setting::plain(
        "hardware_positive_transition",
        CommandId::HardwarePositiveTransition,
        CommandId::HardwarePositiveTransitionSet,
    ),
    Setting::plain(
        "holdover_positive_transition",
        CommandId::HoldoverPositiveTransition,
        CommandId::HoldoverPositiveTransitionSet,
    ),
    Setting::plain(
        "powerup_positive_transition",
        CommandId::PowerupPositiveTransition,
        CommandId::PowerupPositiveTransitionSet,
    ),
    Setting::plain(
        "operation_negative_transition",
        CommandId::OperNegativeTransition,
        CommandId::OperNegativeTransitionSet,
    ),
    Setting::plain(
        "questionable_negative_transition",
        CommandId::QuestNegativeTransition,
        CommandId::QuestNegativeTransitionSet,
    ),
    Setting::plain(
        "hardware_negative_transition",
        CommandId::HardwareNegativeTransition,
        CommandId::HardwareNegativeTransitionSet,
    ),
    Setting::plain(
        "holdover_negative_transition",
        CommandId::HoldoverNegativeTransition,
        CommandId::HoldoverNegativeTransitionSet,
    ),
    Setting::plain(
        "powerup_negative_transition",
        CommandId::PowerupNegativeTransition,
        CommandId::PowerupNegativeTransitionSet,
    ),
    Setting::plain(
        "operation_enable",
        CommandId::OperEnable,
        CommandId::OperEnableSet,
    ),
    Setting::plain(
        "questionable_enable",
        CommandId::QuestEnable,
        CommandId::QuestEnableSet,
    ),
    Setting::plain(
        "hardware_enable",
        CommandId::HardwareEnable,
        CommandId::HardwareEnableSet,
    ),
    Setting::plain(
        "holdover_enable",
        CommandId::HoldoverEnable,
        CommandId::HoldoverEnableSet,
    ),
    Setting::plain(
        "powerup_enable",
        CommandId::PowerupEnable,
        CommandId::PowerupEnableSet,
    ),
    Setting::plain("event_status_enable", CommandId::Ese, CommandId::EseSet),
    Setting::plain("service_request_enable", CommandId::Sre, CommandId::SreSet),
];

/// The serial port's settings, kept in the EEPROM too: saved, and
/// never sent, since `:SYSTem:COMMunicate` is on the list nothing here
/// sends (AGENTS.md, "Hardware").  Each is its key in the file's
/// `[serial_port]` and its query.
const SERIAL_PORT: &[(&str, CommandId)] = &[
    ("baud", CommandId::CommBaud),
    ("parity", CommandId::CommParity),
    ("data_bits", CommandId::CommDataBits),
    ("stop_bits", CommandId::CommStopBits),
    ("pace", CommandId::CommPace),
    ("full_duplex", CommandId::CommFduplex),
];

/// Where the commands go: the port, or a daemon attached to it.
pub(crate) trait Link {
    /// Send one command and return the lines it answered with.
    fn ask(&mut self, scpi: &str) -> smartclock::error::Result<Vec<String>>;
}

impl<T: Transport> Link for Session<T> {
    fn ask(&mut self, scpi: &str) -> smartclock::error::Result<Vec<String>> {
        self.query(scpi).map(|reply| reply.lines)
    }
}

impl Link for Daemon {
    fn ask(&mut self, scpi: &str) -> smartclock::error::Result<Vec<String>> {
        self.query(scpi)
    }
}

/// A receiver error as the receiver gives it, or why there was none.
fn error_text(error: &Error) -> String {
    match error {
        Error::Device { code, message } => format!("{code},\"{message}\""),
        other => other.to_string(),
    }
}

/// The one line `scpi` answers.
fn answer(link: &mut impl Link, scpi: &str) -> std::result::Result<String, String> {
    let lines = link.ask(scpi).map_err(|e| error_text(&e))?;
    match lines.as_slice() {
        [line] => Ok(line.trim().to_owned()),
        _ => Err(format!("{scpi} answered {} lines", lines.len())),
    }
}

/// The receiver on the link, and its command tree.
fn identify(link: &mut impl Link) -> Result<(Identity, Dialect)> {
    let line = answer(link, "*IDN?")
        .map_err(anyhow::Error::msg)
        .context("asking the receiver *IDN?")?;
    let identity = parse::identity(&line)?;
    let dialect = dialect_for(&identity.model);
    Ok((identity, dialect))
}

/// One line of a report: what happened, to which setting, and the rest.
fn report(outcome: &str, key: &str, text: &str) {
    println!("{outcome:<9} {key:<33} {text}");
}

/// What the receiver holds: its position, or `None` while it surveys.
fn held(
    link: &mut impl Link,
    dialect: Dialect,
    model: &str,
) -> std::result::Result<Option<String>, String> {
    let state = spec_for(dialect, model, CommandId::PositionHoldState)
        .ok_or_else(|| format!("the {model} has no position hold state in the command table"))?;
    let last = spec_for(dialect, model, CommandId::PositionHoldLast)
        .ok_or_else(|| format!("the {model} has no last held position in the command table"))?;
    if parse::int(&answer(link, state.scpi)?).map_err(|e| e.to_string())? == 0 {
        return Ok(None);
    }
    answer(link, last.scpi).map(Some)
}

/// How far the position the GPS engine reports may be from the one the
/// receiver was given and be the same: past what a Furuno engine's
/// ten-thousandths of a minute round it by, 3 milliarcseconds, and
/// tenths of a meter.
const SAME_PLACE_DEGREES: f64 = 0.01 / 3600.0;
const SAME_PLACE_METERS: f64 = 0.1;

/// Whether two answers give the same place, as near as an engine
/// reports it.
fn same_place(first: &str, second: &str) -> bool {
    // The datum is the receiver's own, the same for both answers.
    let place = |text| parse::position(text, Datum::MeanSeaLevel);
    let (Ok(first), Ok(second)) = (place(first), place(second)) else {
        return false;
    };
    let near = |a: f64, b: f64, most: f64| (a - b).abs() <= most;
    near(first.latitude, second.latitude, SAME_PLACE_DEGREES)
        && near(first.longitude, second.longitude, SAME_PLACE_DEGREES)
        && near(first.height, second.height, SAME_PLACE_METERS)
}

/// The position held, as far as restoring `saved` is concerned.  The
/// last held is no proof: a receiver that refused a position answers
/// `:GPS:POSition:HOLD:LAST?` with the one it refused
/// (docs/firmware/58503a-3704-defects.md, "A refused GPS setting is
/// stored and saved all the same").  So where that is the saved one,
/// `:GPS:POSition:ACTual?`, the engine's, is asked too, and is what is
/// held if it is another place.  An engine with no fix does not answer.
fn held_against(
    link: &mut impl Link,
    dialect: Dialect,
    model: &str,
    saved: &str,
) -> std::result::Result<Option<String>, String> {
    let last = held(link, dialect, model)?;
    if !last.as_deref().is_some_and(|last| same(saved, last)) {
        return Ok(last);
    }
    let actual = spec_for(dialect, model, CommandId::PositionActual)
        .and_then(|spec| answer(link, spec.scpi).ok())
        .filter(|actual| parse::position(actual, Datum::MeanSeaLevel).is_ok());
    Ok(match actual {
        Some(actual) if !same_place(saved, &actual) => Some(actual),
        _ => last,
    })
}

/// What `setting` is on the receiver now: `None` for a position while
/// it surveys.
fn current(
    link: &mut impl Link,
    dialect: Dialect,
    model: &str,
    setting: &Setting,
    query: &Spec,
) -> std::result::Result<Option<String>, String> {
    match setting.form {
        Form::Held => held(link, dialect, model),
        Form::AsAnswered | Form::OnOff | Form::Ignored => answer(link, query.scpi).map(Some),
    }
}

/// A TOML string, quoted and escaped.
fn quoted(text: &str) -> String {
    Value::String(text.to_owned()).to_string()
}

/// Read each setting and the serial port's and write them to `out`, a
/// new file.  Sends only queries.  Fails, after writing what it read,
/// if any query did.
pub(crate) fn save(link: &mut impl Link, out: &Path) -> Result<ExitCode> {
    // Refused rather than overwritten, before anything is asked: the file
    // saved before a flash is the one worth keeping, and a second save
    // after it would hold the defaults.
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out)
        .with_context(|| format!("creating {}", out.display()))?;
    let (identity, dialect) = identify(link)?;
    let model = identity.model.as_str();
    println!(
        "{} {}  serial {}  firmware {}",
        identity.manufacturer, model, identity.serial, identity.firmware
    );
    let mut text = format!(
        "# Settings of a SmartClock receiver, from smartclock-cli save-settings.\n\
         # Each value is the receiver's answer to its query; restore-settings\n\
         # sends it back with the setting's set command.  Delete a line to\n\
         # leave that setting alone (docs/flasher.md, \"Saving and restoring\n\
         # settings\").\n\n\
         [{RECEIVER}]\n\
         {MANUFACTURER} = {}\n{MODEL} = {}\n{SERIAL} = {}\n{FIRMWARE} = {}\n{SAVED} = {}\n\n\
         [{SETTINGS_TABLE}]\n",
        quoted(&identity.manufacturer),
        quoted(model),
        quoted(&identity.serial),
        quoted(&identity.firmware),
        quoted(&Timestamp::now().strftime("%Y-%m-%dT%H:%M:%SZ").to_string()),
    );
    let mut failed = 0usize;
    let mut saved = 0usize;
    for setting in SETTINGS {
        let Some(query) = spec_for(dialect, model, setting.query) else {
            report(
                "skipped",
                setting.key,
                &format!("the {model} has no query for it in the command table"),
            );
            continue;
        };
        match current(link, dialect, model, setting, query) {
            Ok(Some(value)) => {
                report("saved", setting.key, &value);
                text.push_str(&format!("{} = {}\n", setting.key, quoted(&value)));
                saved += 1;
            }
            Ok(None) => {
                report(
                    "not saved",
                    setting.key,
                    "the receiver is surveying and holds no position",
                );
                text.push_str(&format!("# {}: surveying when saved\n", setting.key));
            }
            Err(why) => {
                report("failed", setting.key, &why);
                failed += 1;
            }
        }
    }
    text.push_str(&format!(
        "\n# Saved, never sent: :SYSTem:COMMunicate sets them.\n[{SERIAL_PORT_TABLE}]\n"
    ));
    for (key, id) in SERIAL_PORT {
        let Some(query) = spec_for(dialect, model, *id) else {
            continue;
        };
        match answer(link, query.scpi) {
            Ok(value) => {
                report("saved", key, &value);
                text.push_str(&format!("{key} = {}\n", quoted(&value)));
            }
            Err(why) => {
                report("failed", key, &why);
                failed += 1;
            }
        }
    }

    file.write_all(text.as_bytes())
        .with_context(|| format!("writing {}", out.display()))?;
    eprintln!("saved {saved} settings to {}", out.display());
    anyhow::ensure!(
        failed == 0,
        "{failed} queries failed; the file lacks their settings"
    );
    Ok(ExitCode::SUCCESS)
}

/// The saved file: who it is from and what it holds.
#[derive(Debug)]
struct Saved {
    /// The model `*IDN?` gave.
    model: String,
    /// The serial number `*IDN?` gave.
    serial: String,
    /// The firmware revision `*IDN?` gave.
    firmware: String,
    /// When it was saved, UTC.
    when: String,
    /// `[settings]`, by key.
    settings: Table,
    /// `[serial_port]`, by key.
    serial_port: Table,
}

/// A string from a table, or why not.
fn string(table: &Table, key: &str, within: &str) -> Result<String> {
    table
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .with_context(|| format!("[{within}] has no string {key}"))
}

/// A table of strings whose keys are all `known`.
fn strings(table: &Table, name: &str, known: &[&str]) -> Result<Table> {
    let Some(inner) = table.get(name) else {
        return Ok(Table::new());
    };
    let inner = inner
        .as_table()
        .with_context(|| format!("{name} is not a table"))?;
    for (key, value) in inner {
        anyhow::ensure!(
            known.contains(&key.as_str()),
            "[{name}] {key} is not a setting this tool knows ({})",
            known.join(", ")
        );
        anyhow::ensure!(value.is_str(), "[{name}] {key} is not a string");
    }
    Ok(inner.clone())
}

/// Read and check a saved file.  Anything it does not know is refused
/// before anything is sent.
fn read(from: &Path) -> Result<Saved> {
    let text =
        std::fs::read_to_string(from).with_context(|| format!("reading {}", from.display()))?;
    let table: Table = text
        .parse()
        .with_context(|| format!("{} is not TOML", from.display()))?;
    for key in table.keys() {
        anyhow::ensure!(
            [RECEIVER, SETTINGS_TABLE, SERIAL_PORT_TABLE].contains(&key.as_str()),
            "{} has a table {key} this tool does not know",
            from.display()
        );
    }
    let receiver = table
        .get(RECEIVER)
        .and_then(Value::as_table)
        .with_context(|| format!("{} has no [{RECEIVER}]", from.display()))?;
    let keys: Vec<&str> = SETTINGS.iter().map(|s| s.key).collect();
    let ports: Vec<&str> = SERIAL_PORT.iter().map(|(key, _)| *key).collect();
    Ok(Saved {
        model: string(receiver, MODEL, RECEIVER)?,
        serial: string(receiver, SERIAL, RECEIVER)?,
        firmware: string(receiver, FIRMWARE, RECEIVER)?,
        when: string(receiver, SAVED, RECEIVER)?,
        settings: strings(&table, SETTINGS_TABLE, &keys)?,
        serial_port: strings(&table, SERIAL_PORT_TABLE, &ports)?,
    })
}

/// Whether two answers say the same: field by field, numbers by value
/// and words without case, so that `+10` is `10` and `+0.00000E+000`
/// is `0`.
fn same(first: &str, second: &str) -> bool {
    let fields =
        |text: &str| -> Vec<String> { text.split(',').map(|f| f.trim().to_owned()).collect() };
    let (first, second) = (fields(first), fields(second));
    first.len() == second.len()
        && first
            .iter()
            .zip(&second)
            .all(|(a, b)| match (a.parse::<f64>(), b.parse::<f64>()) {
                (Ok(a), Ok(b)) => a == b,
                _ => a.eq_ignore_ascii_case(b),
            })
}

/// The PRNs an ignore list names, `+0` naming none.
fn prns(text: &str) -> std::result::Result<BTreeSet<i64>, String> {
    let list = text
        .split(',')
        .map(|p| parse::int(p.trim()).map_err(|_| format!("{text} is not a list of PRNs")))
        .collect::<std::result::Result<BTreeSet<i64>, String>>()?;
    Ok(list.into_iter().filter(|p| *p != 0).collect())
}

/// PRNs as the set commands take them: `3,7`.
fn prn_argument(list: &BTreeSet<&i64>) -> String {
    list.iter()
        .map(|p| p.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// Whether the receiver's `now` is the `saved` value.
fn matches(form: Form, saved: &str, now: Option<&str>) -> bool {
    match (form, now) {
        (_, None) => false,
        (Form::Ignored, Some(now)) => prns(saved).ok() == prns(now).ok(),
        (Form::AsAnswered | Form::OnOff | Form::Held, Some(now)) => same(saved, now),
    }
}

/// A command to send.
#[derive(Debug)]
struct Send {
    /// Its entry in the command table.
    spec: &'static Spec,
    /// Its argument, empty where the entry spells the whole command.
    argument: String,
}

impl Send {
    /// The command as it is sent.
    fn text(&self) -> String {
        format!("{} {}", self.spec.scpi, self.argument)
            .trim_end()
            .to_owned()
    }
}

/// The commands that set one setting on the receiver's model.
#[derive(Debug, Clone, Copy)]
struct Setters {
    /// Its own set command.
    set: &'static Spec,
    /// The command that includes satellites, for [`Form::Ignored`].
    include: Option<&'static Spec>,
    /// The command that starts a survey, for [`Form::Held`].
    survey: Option<&'static Spec>,
}

/// The commands that make the receiver's `now` the `saved` value.
fn commands(
    form: Form,
    setters: Setters,
    saved: &str,
    now: Option<&str>,
) -> std::result::Result<Vec<Send>, String> {
    let Setters {
        set,
        include,
        survey,
    } = setters;
    Ok(match form {
        Form::AsAnswered => vec![Send {
            spec: set,
            argument: saved.to_owned(),
        }],
        // An Oncore engine holding one position refuses another, -200,
        // but takes one during a survey (docs/flasher.md, "A receiver
        // that holds another position").
        Form::Held => {
            let start = now
                .map(|_| survey.ok_or("no command starts a survey"))
                .transpose()?
                .map(|spec| Send {
                    spec,
                    argument: String::new(),
                });
            let hold = Send {
                spec: set,
                argument: saved.to_owned(),
            };
            start.into_iter().chain([hold]).collect()
        }
        Form::OnOff => {
            let word = match parse::int(saved) {
                Ok(0) => "OFF",
                Ok(1) => "ON",
                _ => return Err(format!("{saved} is not 0 or 1")),
            };
            vec![Send {
                spec: set,
                argument: word.to_owned(),
            }]
        }
        Form::Ignored => {
            let wanted = prns(saved)?;
            let ignored = prns(now.unwrap_or_default())?;
            let include = include.ok_or("no command includes a satellite")?;
            let to_include: BTreeSet<&i64> = ignored.difference(&wanted).collect();
            let to_ignore: BTreeSet<&i64> = wanted.difference(&ignored).collect();
            [(include, to_include), (set, to_ignore)]
                .into_iter()
                .filter(|(_, list)| !list.is_empty())
                .map(|(spec, list)| Send {
                    spec,
                    argument: prn_argument(&list),
                })
                .collect()
        }
    })
}

/// What a receiver whose position could not be set after a survey was
/// started is doing, and what to do about it.
fn after_survey(link: &mut impl Link, dialect: Dialect, model: &str) -> String {
    match held(link, dialect, model) {
        Ok(None) => "the receiver is now surveying, and will hold the position it \
             surveys; run restore-settings again to hold the saved one"
            .to_owned(),
        Ok(Some(_)) => "the receiver is in position hold, not surveying".to_owned(),
        Err(why) => format!(
            "a survey was started and may be running (asking: {why}); run \
             restore-settings again to hold the saved position"
        ),
    }
}

/// The tally a restore reports and exits by.
#[derive(Debug, Default)]
struct Tally {
    /// Sent, and read back as saved.
    restored: usize,
    /// Already as saved.
    unchanged: usize,
    /// Left as they are: no command for them on this model, or never sent.
    left: usize,
    /// Refused, unreadable, or read back otherwise.
    failed: usize,
    /// What a dry run would have sent.
    would: usize,
}

/// Restore one setting, reporting what happened.
fn restore_one(
    link: &mut impl Link,
    dialect: Dialect,
    model: &str,
    setting: &Setting,
    saved: &str,
    dry_run: bool,
    tally: &mut Tally,
) {
    let key = setting.key;
    let specs = (
        spec_for(dialect, model, setting.query),
        spec_for(dialect, model, setting.set),
    );
    let (Some(query), Some(set)) = specs else {
        report(
            "left",
            key,
            &format!("the {model} has no command for it in the command table"),
        );
        tally.left += 1;
        return;
    };
    let before = match setting.form {
        Form::Held => held_against(link, dialect, model, saved),
        Form::AsAnswered | Form::OnOff | Form::Ignored => {
            current(link, dialect, model, setting, query)
        }
    };
    let now = match before {
        Ok(now) => now,
        Err(why) => {
            report("failed", key, &format!("reading it: {why}"));
            tally.failed += 1;
            return;
        }
    };
    if matches(setting.form, saved, now.as_deref()) {
        report("unchanged", key, saved);
        tally.unchanged += 1;
        return;
    }
    let setters = Setters {
        set,
        include: spec_for(dialect, model, CommandId::SatIncludeSet),
        survey: spec_for(dialect, model, CommandId::SurveyOnce),
    };
    let sends = match commands(setting.form, setters, saved, now.as_deref()) {
        Ok(sends) => sends,
        Err(why) => {
            report("failed", key, &format!("{why}; nothing sent"));
            tally.failed += 1;
            return;
        }
    };
    for send in &sends {
        if let Err(refused) = check_argument(&send.text(), send.spec) {
            report("failed", key, &format!("{refused}; nothing sent"));
            tally.failed += 1;
            return;
        }
    }
    let was = now.as_deref().unwrap_or("surveying");
    if let Some(effect) = setting.effect {
        report("note", key, &format!("sending it {effect}"));
    }
    let surveys = |send: &Send| send.spec.id == CommandId::SurveyOnce;
    let survey_first = sends.iter().any(surveys);
    if survey_first {
        report(
            "note",
            key,
            "the receiver holds another position, which most models refuse to \
             replace, so a survey is started first (097-59551-02 5-11)",
        );
    }
    if dry_run {
        for send in &sends {
            report("would", key, &format!("{}  (now {was})", send.text()));
        }
        tally.would += 1;
        return;
    }
    let next = |link: &mut _| {
        if survey_first {
            format!("; {}", after_survey(link, dialect, model))
        } else {
            String::new()
        }
    };
    for send in &sends {
        let command = send.text();
        if let Err(e) = link.ask(&command) {
            let why = format!("{command}: {}", error_text(&e));
            // The Z3805A 1.01.03 refuses the survey, -300, and takes a
            // position while it holds another
            // (docs/firmware/defects-by-model.md, "Z3805A 1.01.03").  A
            // daemon gives every refusal alike, so whatever refused the
            // survey, the position's own answer decides.
            if surveys(send) {
                report("note", key, &format!("{why}; sending the position anyway"));
                continue;
            }
            report("failed", key, &format!("{why}{}", next(link)));
            tally.failed += 1;
            return;
        }
    }
    match current(link, dialect, model, setting, query) {
        Ok(now) if matches(setting.form, saved, now.as_deref()) => {
            report("restored", key, &format!("{saved}  (was {was})"));
            tally.restored += 1;
        }
        Ok(now) => {
            report(
                "failed",
                key,
                &format!(
                    "sent {saved}, reads back {}{}",
                    now.as_deref().unwrap_or("surveying"),
                    next(link)
                ),
            );
            tally.failed += 1;
        }
        Err(why) => {
            report(
                "failed",
                key,
                &format!("reading it back: {why}{}", next(link)),
            );
            tally.failed += 1;
        }
    }
}

/// Send the settings `from` holds to the receiver, each that differs,
/// in [`SETTINGS`]' order, reading each back after.  The serial port's
/// are compared and printed, never sent.  With `dry_run`, only queries
/// are sent.  Exits 0 when every setting in the file is as saved,
/// [`EXIT_LEFT`] when one was left as it is, and fails when one failed.
pub(crate) fn restore(link: &mut impl Link, from: &Path, dry_run: bool) -> Result<ExitCode> {
    let saved = read(from)?;
    let (identity, dialect) = identify(link)?;
    let model = identity.model.as_str();
    println!(
        "{} {}  serial {}  firmware {}",
        identity.manufacturer, model, identity.serial, identity.firmware
    );
    anyhow::ensure!(
        saved.model.eq_ignore_ascii_case(model),
        "{} is a {}'s settings and this is a {model}; nothing was sent",
        from.display(),
        saved.model
    );
    if saved.serial != identity.serial {
        eprintln!(
            "{} was saved from serial {}, and this is {}",
            from.display(),
            saved.serial,
            identity.serial
        );
    }
    if saved.firmware != identity.firmware {
        eprintln!(
            "{} was saved under firmware {}, and this runs {}",
            from.display(),
            saved.firmware,
            identity.firmware
        );
    }
    eprintln!("{} saved {}", from.display(), saved.when);

    let mut tally = Tally::default();
    for setting in SETTINGS {
        if let Some(value) = saved.settings.get(setting.key).and_then(Value::as_str) {
            restore_one(link, dialect, model, setting, value, dry_run, &mut tally);
        }
    }
    for (key, id) in SERIAL_PORT {
        let Some(value) = saved.serial_port.get(*key).and_then(Value::as_str) else {
            continue;
        };
        let now = spec_for(dialect, model, *id).map(|spec| answer(&mut *link, spec.scpi));
        match now {
            Some(Ok(now)) if same(value, &now) => {
                report("unchanged", key, value);
                tally.unchanged += 1;
            }
            Some(Ok(now)) => {
                report(
                    "left",
                    key,
                    &format!("{value}  (now {now}); :SYSTem:COMMunicate is never sent"),
                );
                tally.left += 1;
            }
            Some(Err(why)) => {
                report("failed", key, &format!("reading it: {why}"));
                tally.failed += 1;
            }
            None => {
                report("left", key, &format!("the {model} has no query for it"));
                tally.left += 1;
            }
        }
    }

    let Tally {
        restored,
        unchanged,
        left,
        failed,
        would,
    } = tally;
    if dry_run {
        eprintln!("would send {would}; {unchanged} unchanged, {left} left, {failed} failed");
    } else {
        eprintln!("{restored} restored, {unchanged} unchanged, {left} left, {failed} failed");
    }
    anyhow::ensure!(failed == 0, "{failed} settings failed");
    Ok(if left == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(EXIT_LEFT)
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use smartclock::command::Class;
    use smartclock::command::CommandId;
    use smartclock::command::Dialect;

    use super::Form;
    use super::SERIAL_PORT;
    use super::SETTINGS;
    use super::Send;
    use super::Setters;
    use super::commands;
    use super::matches;
    use super::same;
    use super::same_place;

    /// What each field of the 58503A 3704's NV register is to these
    /// commands, by hand from the rewritten C and the manual.
    const FIELDS: &str = include_str!("../../../docs/firmware/nv-settings.tsv");

    /// The 3704's `nv_settings_fields`, which `nv_save` keeps.
    const HEADER: &str =
        include_str!("../../../third_party/firmware/rewritten/58503a-3704/types/smartclock.h");

    /// What the table's `status` column may say.
    const STATUSES: &[&str] = &[
        "restored",
        "undocumented",
        "no-query",
        "59551a",
        "state",
        "unused",
    ];

    /// The fields of `nv_settings_fields`, in order: each declaration's
    /// last word, its comments taken out.
    fn nv_fields() -> Vec<String> {
        let start = HEADER
            .find("typedef struct nv_settings_fields {")
            .expect("nv_settings_fields");
        let end = start
            + HEADER[start..]
                .find("} nv_settings_fields;")
                .expect("its end");
        let mut code = String::new();
        let mut rest = &HEADER[start..end];
        while let Some((before, after)) = rest.split_once("/*") {
            code.push_str(before);
            rest = after.split_once("*/").map_or("", |(_, after)| after);
        }
        code.push_str(rest);
        let (_, body) = code.split_once('{').expect("its body");
        body.split(';')
            .filter_map(|declaration| declaration.split_whitespace().last())
            .map(|name| name.split('[').next().unwrap_or(name).to_owned())
            .collect()
    }

    /// Every field has one row, in the structure's order; each row's
    /// status is one the table knows; and the settings the restored
    /// rows name are those this tool saves and restores, each once.
    #[test]
    fn the_nv_register_table_covers_every_field_and_names_every_setting() {
        let rows: Vec<Vec<&str>> = FIELDS
            .lines()
            .skip(1)
            .map(|line| line.split('\t').collect())
            .collect();
        let fields: Vec<&str> = rows.iter().map(|row| row[0]).collect();
        assert_eq!(fields, nv_fields());
        for row in &rows {
            assert_eq!(row.len(), 5, "{row:?}");
            assert!(STATUSES.contains(&row[1]), "{row:?}");
            assert_eq!(row[1] == "restored", row[2] != "-", "{row:?}");
        }
        let named: Vec<&str> = rows
            .iter()
            .filter(|row| row[1] == "restored")
            .flat_map(|row| row[2].split(','))
            .collect();
        let unique: BTreeSet<&str> = named.iter().copied().collect();
        assert_eq!(unique.len(), named.len(), "a setting named twice");
        let keys: BTreeSet<&str> = SETTINGS.iter().map(|s| s.key).collect();
        assert_eq!(unique, keys);
    }

    /// Nothing restore sends is a dangerous command: none of its set
    /// commands, in either tree, and none for the serial port, which it
    /// only queries.
    #[test]
    fn no_setting_is_sent_with_a_dangerous_command() {
        for dialect in [Dialect::Hp58503, Dialect::Z3801] {
            let sent = SETTINGS
                .iter()
                .map(|s| s.set)
                .chain([CommandId::SatIncludeSet, CommandId::SurveyOnce]);
            for id in sent {
                if let Some(spec) = dialect.spec(id) {
                    assert_eq!(spec.class, Class::Control, "{}", spec.scpi);
                    assert!(!spec.scpi.contains("COMMunicate"), "{}", spec.scpi);
                }
            }
            for (_, id) in SERIAL_PORT {
                if let Some(spec) = dialect.spec(*id) {
                    assert_eq!(spec.class, Class::Query, "{}", spec.scpi);
                }
            }
        }
    }

    #[test]
    fn answers_are_the_same_by_value_and_without_case() {
        assert!(same("+10", "10"));
        assert!(same("+0.00000E+000", "0"));
        assert!(same("+0,+0", "0,0"));
        assert!(same("f2", "F2"));
        assert!(!same("+10", "+11"));
        assert!(!same("+0,+0", "+0"));
        assert!(same(
            "N,+45,+0,+0.00000E+000,W,+100,+0,+0.00000E+000,+5.00000E+001",
            "n,45,0,0,w,100,0,0,50"
        ));
    }

    /// The survey at power-up is answered 0 or 1 and set OFF or ON
    /// (097-59551-02 5-12).
    #[test]
    fn a_zero_or_one_answer_is_sent_as_off_or_on() {
        let set = Dialect::Hp58503
            .spec(CommandId::SurveyPowerupSet)
            .expect("set");
        let setters = Setters {
            set,
            include: None,
            survey: None,
        };
        let sent = |saved| {
            commands(Form::OnOff, setters, saved, Some("1"))
                .map(|c| c.into_iter().map(|s| s.argument).collect::<Vec<_>>())
        };
        assert_eq!(sent("0"), Ok(vec!["OFF".to_owned()]));
        assert_eq!(sent("1"), Ok(vec!["ON".to_owned()]));
        assert!(sent("2").is_err());
    }

    /// The ignore list is set by including what is ignored but not
    /// saved and ignoring what is saved but not ignored, since both
    /// commands add to their lists (097-59551-02 5-13, 5-14).
    #[test]
    fn the_ignore_list_is_set_by_its_difference() {
        let set = Dialect::Hp58503
            .spec(CommandId::SatIgnoreSet)
            .expect("ignore");
        let setters = Setters {
            set,
            include: Dialect::Hp58503.spec(CommandId::SatIncludeSet),
            survey: None,
        };
        let sent = commands(Form::Ignored, setters, "+3,+7", Some("+7,+9"))
            .expect("commands")
            .iter()
            .map(Send::text)
            .collect::<Vec<_>>();
        assert_eq!(
            sent,
            [
                ":GPS:SATellite:TRACking:INCLude 9",
                ":GPS:SATellite:TRACking:IGNore 3"
            ]
        );
        assert!(matches(Form::Ignored, "+0", Some("+0")));
        assert!(matches(Form::Ignored, "+7,+3", Some("+3,+7")));
        assert!(!matches(Form::Ignored, "+3", Some("+0")));
        assert!(
            commands(Form::Ignored, setters, "+0", Some("+0"))
                .expect("none")
                .is_empty()
        );
    }

    /// The engine's own position is the same place as the one it was
    /// given, as near as the Z3805A 1.01.03's Furuno gives it back; a
    /// hundredth of a second further is another.
    #[test]
    fn an_engine_s_rounding_is_the_same_place() {
        const GIVEN: &str = "N,+44,+59,+5.91230E+001,W,+99,+59,+5.84560E+001,+5.12300E+001";
        const ANSWERED: &str = "N,+44,+59,+5.91240E+001,W,+99,+59,+5.84580E+001,+5.12000E+001";
        const ELSEWHERE: &str = "N,+44,+59,+5.91340E+001,W,+99,+59,+5.84560E+001,+5.12300E+001";
        assert!(same_place(GIVEN, ANSWERED));
        assert!(!same_place(GIVEN, ELSEWHERE));
    }

    /// A position is never the same as a receiver surveying.
    #[test]
    fn a_saved_position_differs_from_a_survey() {
        assert!(!matches(Form::Held, "N,+0,+0,+0,E,+0,+0,+0,+0", None));
    }
}
