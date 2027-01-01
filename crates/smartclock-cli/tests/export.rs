//! `export` writes a span of a log as JSON Lines: a header, then each
//! tier's and each sensor's readings once, in time order; and
//! `simulate-loop` replays one as it does a TSV of the same rows.

#![cfg(unix)]

#[expect(dead_code, reason = "shared by tests that use more of it")]
mod common;

use std::io::Read as _;
use std::process::Command;
use std::process::Output;
use std::process::Stdio;

use common::RunDir;
use common::cli;
use serde_json::Value;
use smartclock_log::schema;
use smartclock_log::sensors;
use smartclock_log::writer;

/// Seconds since the Unix epoch of [`FROM`].
const START: i64 = 1_780_272_000;
const FROM: &str = "2026-06-01T00:00:00Z";
const TO: &str = "2026-06-01T00:00:10Z";

/// The receivers the log names, the first the one [`snapshots`] fills.
const ONE: &str = "INSERT INTO receiver (id, serial, model, firmware, first_seen, last_seen)
                   VALUES (1, '3700A00001', '58503A', '3704-C', 0, 0);";
const ANOTHER: &str = "INSERT INTO receiver (id, serial, model, firmware, first_seen, last_seen)
                       VALUES (2, '3800A00002', 'Z3805A', '3543-B', 0, 0);";

/// Fast readings at 0, 1 and 3 s, a medium one at 2 s and a slow one at
/// 2.5 s, each slower tier's row restating the fast tier's, and the
/// second receiver's at 1 s.
fn snapshots() -> String {
    let at = |tenths: i64| START * 1_000_000_000 + tenths * 100_000_000;
    let (a, b, c, d, e) = (at(0), at(10), at(20), at(25), at(30));
    format!(
        "INSERT INTO snapshot (at, freshness, fast_at, medium_at, slow_at, receiver_id,
                               time_interval_s, efc_percent, mode, ffom, tfom, efc_dac,
                               temperature_c, oven_current, holdover_active, oven_tempco)
         VALUES ({a}, 'stale', {a}, NULL, NULL, 1, 1e-9, 33.5, 'Locked', 0, 3,
                 NULL, NULL, NULL, NULL, NULL),
                ({b}, 'stale', {b}, NULL, NULL, 1, 2e-9, 33.5, 'Locked', 0, 3,
                 NULL, NULL, NULL, NULL, NULL),
                ({b}, 'stale', {b}, NULL, NULL, 2, 9e-9, 1.5, 'Holdover', 1, 9,
                 NULL, NULL, NULL, NULL, NULL),
                ({c}, 'stale', {b}, {c}, NULL, 1, 2e-9, 33.5, 'Locked', 0, 3,
                 700000, NULL, 104.5, 0, NULL),
                ({d}, 'live', {b}, {c}, {d}, 1, 2e-9, 33.5, 'Locked', 0, 3,
                 700000, NULL, 104.5, 0, -35.5),
                ({e}, 'live', {e}, {c}, {d}, 1, NULL, 33.5, 'Locked', 0, 3,
                 700000, NULL, 104.5, 0, -35.5);"
    )
}

/// A sensor log beside it: `room`, temperature and humidity, and
/// `bench`.
fn readings() -> String {
    let at = |second: i64| (START + second) * 1_000_000_000;
    format!(
        "INSERT INTO sensor VALUES (1, 'room', 'temperature', 'C'),
                                   (2, 'room', 'humidity', '%RH'),
                                   (3, 'bench', 'temperature', 'C');
         INSERT INTO reading VALUES (1, {}, 20.0), (1, {}, 21.5), (1, {}, 22.0),
                                    (2, {}, 40.0), (3, {}, 23.0);",
        at(-1),
        at(1),
        at(10),
        at(2),
        at(0),
    )
}

/// Write a log of `tables` holding `rows`, and give its path.
fn database(dir: &RunDir, file: &str, tables: &str, rows: &[&str]) -> String {
    let path = dir.0.join(file);
    let conn = writer::open(&path).expect("a log");
    conn.execute_batch(schema::META).expect("meta");
    conn.execute_batch(tables).expect("the tables");
    for rows in rows {
        conn.execute_batch(rows).expect("rows");
    }
    path.to_str().expect("a UTF-8 path").to_owned()
}

/// The two logs in a directory of the test's own.
struct Logs {
    _dir: RunDir,
    log: String,
    sensors: String,
}

impl Logs {
    fn new(name: &str, receivers: &[&str]) -> Self {
        let dir = RunDir::new(name);
        // A log of one receiver still holds the other's row here.
        let snapshots = snapshots();
        let rows: Vec<&str> = ["PRAGMA foreign_keys = OFF;"]
            .into_iter()
            .chain(receivers.iter().copied())
            .chain([snapshots.as_str()])
            .collect();
        Self {
            log: database(&dir, "log.sqlite", schema::TABLES, &rows),
            sensors: database(&dir, "sensors.sqlite", sensors::TABLES, &[&readings()]),
            _dir: dir,
        }
    }

    /// `export` of [`FROM`] to `to`, with `more` arguments.
    fn export(&self, to: &str, more: &[&str]) -> Output {
        let args = ["export", "--log", &self.log, "--from", FROM, "--to", to];
        cli(&[&args[..], more].concat())
    }
}

/// The lines of an export that succeeded.
fn lines(output: &Output) -> Vec<String> {
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8(output.stdout.clone()).expect("UTF-8");
    text.lines().map(str::to_owned).collect()
}

/// What an export that failed said.
fn refusal(output: &Output) -> String {
    assert!(!output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn each_reading_is_written_once_in_time_order() {
    let logs = Logs::new("export-order", &[ONE]);
    let written = lines(&logs.export(TO, &["--sensors", &logs.sensors]));
    let header: Value = serde_json::from_str(&written[0]).expect("the header");
    assert!(
        written[0].starts_with(
            "{\"type\":\"receiver\",\"version\":1,\"serial\":\"3700A00001\",\
             \"model\":\"58503A\",\"firmware\":\"3704-C\",\
             \"from\":1780272000000000000,\"to\":1780272010000000000,\"units\":{"
        ),
        "{}",
        written[0]
    );
    for (column, _, unit) in schema::EXPORTED {
        assert_eq!(header["units"][column], Value::from(unit), "{column}");
    }
    assert_eq!(
        written[1..],
        [
            "{\"type\":\"fast\",\"at\":1780272000000000000,\"time_interval_s\":1e-9,\
             \"efc_percent\":33.5,\"mode\":\"Locked\",\"ffom\":0,\"tfom\":3}",
            "{\"type\":\"sensor\",\"at\":1780272000000000000,\"name\":\"bench\",\
             \"quantity\":\"temperature\",\"unit\":\"C\",\"value\":23.0}",
            "{\"type\":\"fast\",\"at\":1780272001000000000,\"time_interval_s\":2e-9,\
             \"efc_percent\":33.5,\"mode\":\"Locked\",\"ffom\":0,\"tfom\":3}",
            "{\"type\":\"sensor\",\"at\":1780272001000000000,\"name\":\"room\",\
             \"quantity\":\"temperature\",\"unit\":\"C\",\"value\":21.5}",
            "{\"type\":\"medium\",\"at\":1780272002000000000,\"efc_dac\":700000,\
             \"oven_current\":104.5,\"holdover_active\":0}",
            "{\"type\":\"sensor\",\"at\":1780272002000000000,\"name\":\"room\",\
             \"quantity\":\"humidity\",\"unit\":\"%RH\",\"value\":40.0}",
            "{\"type\":\"slow\",\"at\":1780272002500000000,\"oven_tempco\":-35.5}",
            "{\"type\":\"fast\",\"at\":1780272003000000000,\"efc_percent\":33.5,\
             \"mode\":\"Locked\",\"ffom\":0,\"tfom\":3}",
        ]
    );
}

#[test]
fn a_named_sensor_is_written_alone_and_an_unknown_one_refused() {
    let logs = Logs::new("export-sensor", &[ONE]);
    let written = lines(&logs.export(TO, &["--sensors", &logs.sensors, "--sensor", "room"]));
    let sensors: Vec<&String> = written
        .iter()
        .filter(|l| l.contains("\"sensor\""))
        .collect();
    assert_eq!(sensors.len(), 2, "{sensors:?}");
    assert!(sensors.iter().all(|line| line.contains("\"room\"")));
    let refused = refusal(&logs.export(TO, &["--sensors", &logs.sensors, "--sensor", "attic"]));
    assert!(refused.contains("attic"), "{refused}");
    assert!(refused.contains("bench, room"), "{refused}");
    // The receiver's log in the sensor log's place.
    let refused = refusal(&logs.export(TO, &["--sensors", &logs.log]));
    assert!(refused.contains("holds no readings"), "{refused}");
}

#[test]
fn a_log_of_two_receivers_needs_the_serial() {
    let logs = Logs::new("export-two", &[ONE, ANOTHER]);
    for more in [&[][..], &["--serial", "0000A00000"]] {
        let refused = refusal(&logs.export(TO, more));
        assert!(refused.contains("58503A 3700A00001"), "{refused}");
        assert!(refused.contains("Z3805A 3800A00002"), "{refused}");
    }
    let written = lines(&logs.export(TO, &["--serial", "3800A00002"]));
    assert_eq!(written.len(), 2, "{written:?}");
    assert!(written[0].contains("\"serial\":\"3800A00002\""));
    assert!(written[1].contains("\"Holdover\""));
}

#[test]
fn an_empty_range_is_the_header_alone() {
    let logs = Logs::new("export-empty", &[ONE]);
    let written = lines(&logs.export(FROM, &["--sensors", &logs.sensors]));
    assert_eq!(written.len(), 1, "{written:?}");
    let refused = refusal(&logs.export("2026-05-01T00:00:00Z", &[]));
    assert!(refused.contains("ends before it starts"), "{refused}");
}

#[test]
fn a_closed_pipe_ends_it_quietly() {
    let logs = Logs::new("export-pipe", &[ONE]);
    let mut child = Command::new(env!("CARGO_BIN_EXE_smartclock-cli"))
        .env_remove("SMARTCLOCK_SERIAL")
        .args(["export", "--log", &logs.log, "--from", FROM, "--to", TO])
        .stdin(Stdio::null())
        .stdout({
            let (reader, writer) = std::io::pipe().expect("a pipe");
            drop(reader);
            writer
        })
        .stderr(Stdio::piped())
        .spawn()
        .expect("run the tool");
    let mut said = String::new();
    let mut stderr = child.stderr.take().expect("its stderr");
    stderr.read_to_string(&mut said).expect("read it");
    assert!(child.wait().expect("its status").success(), "{said}");
    assert_eq!(said, "");
}

/// An hour of a locked receiver's snapshots as SQL values and as TSV:
/// the time interval and EFC wandering, a medium reading half a second
/// before every update of a replay from a whole ten seconds, and a slow
/// one a minute, c changing halfway.
fn locked_hour() -> (String, String) {
    let mut sql = Vec::new();
    let mut tsv = "at\ttime_interval_s\tefc_percent\toven_current\toven_tempco\tffom\n".to_owned();
    let (mut medium, mut slow) = (None, None);
    for second in 0..3600_i32 {
        let fast_at = (START + i64::from(second)) * 1_000_000_000 + 100_000_000;
        let phase = f64::from(second / 10) / 30.0;
        let interval = 2e-8 * phase.sin();
        let efc = 33.0 + 0.01 * phase.cos();
        let mut row = |at: i64, medium: Option<(i64, f64)>, slow: Option<(i64, f64)>| {
            let or = |value: Option<String>, none: &str| value.unwrap_or_else(|| none.to_owned());
            let (medium_at, current) = medium.unzip();
            let (slow_at, c) = slow.unzip();
            let current = current.map(|value| format!("{value:?}"));
            let c = c.map(|value| format!("{value:?}"));
            sql.push(format!(
                "({at}, 'live', {fast_at}, {}, {}, 1, {interval:?}, {efc:?}, 0, {}, {})",
                or(medium_at.map(|at| at.to_string()), "NULL"),
                or(slow_at.map(|at| at.to_string()), "NULL"),
                or(current.clone(), "NULL"),
                or(c.clone(), "NULL"),
            ));
            tsv.push_str(&format!(
                "{at}\t{interval:?}\t{efc:?}\t{}\t{}\t0\n",
                or(current, ""),
                or(c, "")
            ));
        };
        row(fast_at, medium, slow);
        if second % 10 == 9 {
            let at = fast_at + 400_000_000;
            medium = Some((at, 100.0 + (phase * 3.0).sin()));
            row(at, medium, slow);
        }
        if second % 60 == 5 {
            let at = fast_at + 600_000_000;
            slow = Some((at, if second < 2400 { -35.5 } else { -20.0 }));
            row(at, medium, slow);
        }
    }
    let sql = format!(
        "INSERT INTO snapshot (at, freshness, fast_at, medium_at, slow_at, receiver_id,
                               time_interval_s, efc_percent, ffom, oven_current, oven_tempco)
         VALUES {};",
        sql.join(",")
    );
    (sql, tsv)
}

#[test]
fn a_replay_of_an_export_is_the_tsv_s() {
    let dir = RunDir::new("export-replay");
    let (sql, tsv) = locked_hour();
    let log = database(&dir, "log.sqlite", schema::TABLES, &[ONE, &sql]);
    let export = cli(&[
        "export",
        "--log",
        &log,
        "--from",
        FROM,
        "--to",
        "2026-06-01T01:00:00Z",
    ]);
    assert!(export.status.success(), "{export:?}");
    let written = |name: &str, contents: &[u8]| {
        let path = dir.0.join(name);
        std::fs::write(&path, contents).expect("write it");
        path.to_str().expect("a UTF-8 path").to_owned()
    };
    let (jsonl, tsv) = (
        written("log.jsonl", &export.stdout),
        written("log.tsv", tsv.as_bytes()),
    );
    let cells = |log: &str, more: &[&str]| -> Vec<Vec<f64>> {
        let args = [
            "simulate-loop",
            "--image",
            "58503a-3704",
            "--log",
            log,
            "--from",
            "2026-06-01T00:30:00Z",
            "--seconds",
            "1200",
        ];
        let output = lines(&cli(&[&args[..], more].concat()));
        output[1..]
            .iter()
            .map(|line| {
                line.split('\t')
                    .map(|cell| cell.parse().expect("a number"))
                    .collect()
            })
            .collect()
    };
    for more in [
        &[][..],
        &["--replay"],
        &["--replay", "--tc-coefficient", "-50"],
        &["--replay", "--estimate-aging", "--aging-window", "600"],
    ] {
        let (ours, theirs) = (cells(&jsonl, more), cells(&tsv, more));
        assert_eq!(ours.len(), 120, "{more:?}");
        assert_eq!(theirs.len(), 120, "{more:?}");
        for (a, b) in ours.iter().zip(&theirs) {
            assert_eq!(a.len(), b.len(), "{more:?}");
            // One in the last place printed.
            let agree = a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.1e-3);
            assert!(agree, "{more:?}: {a:?} {b:?}");
        }
    }
    let other = written("other.jsonl", b"{\"type\":\"receiver\",\"version\":2}\n");
    let refused = refusal(&cli(&[
        "simulate-loop",
        "--image",
        "58503a-3704",
        "--seconds",
        "10",
        "--log",
        &other,
        "--from",
        FROM,
    ]));
    assert!(refused.contains("format version 1"), "{refused}");
}
