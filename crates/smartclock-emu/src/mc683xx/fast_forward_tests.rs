//! A fast-forward's tests (docs/emulator.md, "Fast-forward"): on every
//! board, a fast-forward to the lock from a power-up with the warm-up
//! skipped ends where a deterministic run first shows the lock, within
//! a quantum, near the board's expected lock, back at the speed set
//! before; the lamp test does not end one; a speed set cancels one, as
//! a cancel does; one to a board time ends at it; and the runs that may
//! not fast-forward refuse.  The boards but the 58503A take minutes of
//! board time, the LCA model's longer, so they are ignored unless asked
//! for (`make emulator-slow`).

use std::io::Write;
use std::path::Path;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;
use std::time::Instant;

use mc683xx_board::pacing::QUANTUM;
use mc683xx_board::time::Span;
use mc683xx_board::time::Time;
use smartclock::http::Method;
use smartclock::http::Request;
use smartclock::http::ServeError;
use smartclock::http::Status;

use super::Run;
use super::Step;
use super::carried::Carried;
use super::early_for_fast_forward;
use super::load::Loaded;
use super::lock;
use super::powered::Powered;
use super::runner::Runner;
use super::tests::ROOT;
use super::tests::config;
use super::tests::config_as;
use super::tests::remove_eeprom;
use super::tests::working_file;
use crate::board::profile::Model;
use crate::board::time::CPU_HZ;
use crate::config::ConfigError;
use crate::config::GpsSource;
use crate::config::HostPort;
use crate::config::RunConfig;
use crate::fast_forward::LOCK_LIMIT;
use crate::fast_forward::Phase;
use crate::fast_forward::Target;
use crate::fast_forward::set_back;
use crate::files::Disk;
use crate::host::Attach;
use crate::host::Ports;
use crate::host::Unserved;
use crate::line::FarEnd;
use crate::panel::routes::Shared;
use crate::run::Alongside;
use crate::run::Factor;
use crate::run::Pacing;
use crate::run::SLICE;
use crate::run::Speed;

/// A board's run: its image, and the model and board file it runs as
/// where the image's own are not the emulator's.
struct Board {
    /// The image, under the repository's root.
    image: &'static str,
    /// `--model`'s and `--board`'s, if given.
    as_board: Option<(Model, &'static str)>,
}

const HP58503A: Board = Board {
    image: "third_party/firmware/images/58503a-3704.bin",
    as_board: None,
};
const HP58503B: Board = Board {
    image: "third_party/firmware/images/58503b-1.01.04.bin",
    as_board: None,
};
const Z3801A: Board = Board {
    image: "third_party/firmware/images/z3801a-3543.bin",
    as_board: None,
};
const Z3805A: Board = Board {
    image: "third_party/firmware/images/z3805a-3543b.bin",
    as_board: None,
};
const Z3805A_10103: Board = Board {
    image: "third_party/firmware/images/z3805a-1.01.03.bin",
    as_board: None,
};
/// As docs/emulator.md, "The boards", runs it.
const Z3815A: Board = Board {
    image: "third_party/firmware/images/z3815a-4010.bin",
    as_board: Some((Model::Z3816A, "boards/z3815a.toml")),
};
const Z3816A: Board = Board {
    image: "third_party/firmware/images/z3816a-4001.bin",
    as_board: None,
};
/// As `tests/boot_z3817a.rs` runs it.
const Z3817A: Board = Board {
    image: "third_party/firmware/images/z3817a-3752.bin",
    as_board: Some((Model::Z3805A, "boards/z3817a.toml")),
};

/// A script that waits past any lock, so that the host port's input
/// never ends the run.
const WAITING: &str = "at 4000\n";

/// How far a board's lock may fall from its expectation
/// (`lock::Definition::expected`), board time: the sky's and the
/// loop's spread over the expectation's rounding.
const EXPECTED_WITHIN: Duration = Duration::from_secs(10);

/// The run of `board`, paced as `pacing` says, its warm-up skipped,
/// under `name`: its runner, its EEPROM and its script.
fn started(board: &Board, name: &str, pacing: Pacing) -> (Runner, PathBuf, PathBuf) {
    scripted(board, name, pacing, WAITING, true)
}

/// The same, its host port run by the script `steps`, its warm-up
/// skipped if `skip_warm_up`.
fn scripted(
    board: &Board,
    name: &str,
    pacing: Pacing,
    steps: &str,
    skip_warm_up: bool,
) -> (Runner, PathBuf, PathBuf) {
    let script = std::env::temp_dir().join(format!(
        "smartclock-emu-fast-forward-{name}-{}.script",
        std::process::id()
    ));
    std::fs::write(&script, steps).expect("the script written");
    let mut config = config_as(board.image, name, board.as_board.map(|(model, _)| model));
    if let Some((_, file)) = board.as_board {
        config.board = PathBuf::from(format!("{ROOT}/{file}"));
    }
    config.host = HostPort::Script(script.clone());
    config.pacing = pacing;
    config.skip_warm_up = skip_warm_up;
    let eeprom = working_file(&config).to_owned();
    let loaded = Loaded::new(&config, Rc::new(Disk)).expect("loaded");
    let powered = Powered::up(&config, &loaded, Carried::default()).expect("built");
    let runner = Runner::new(config, loaded, powered, &mut Unserved).expect("bound");
    (runner, eeprom, script)
}

/// The run's files removed.
fn removed(eeprom: &Path, script: &Path) {
    remove_eeprom(eeprom);
    let _ = std::fs::remove_file(script);
}

/// A slice's board time, as a deterministic run's slices end.
fn slice() -> Span {
    Span::from_picos(SLICE.0 * 1_000_000_000_000 / CPU_HZ)
}

/// The deterministic run of `board` stepped a slice at a time until its
/// lock shows (`lock::locked`): the board time since its start it first
/// does, before `LOCK_LIMIT`.
fn deterministic_lock(board: &Board, name: &str, skip_warm_up: bool) -> Duration {
    let (mut runner, eeprom, script) = scripted(board, name, Pacing::Free, WAITING, skip_warm_up);
    let limit = Time::ZERO + Span::from_secs_f64(LOCK_LIMIT.as_secs_f64());
    let locked = loop {
        let now = runner.live().run_time();
        assert!(now < limit, "{name}: no lock by {LOCK_LIMIT:?}");
        let (next, step) = runner.step_until(Some(now + slice())).expect("a slice");
        runner = next;
        assert_ne!(step, Step::Ended, "{name}");
        if runner.lock_shown() {
            break runner.run_time();
        }
    };
    drop(runner);
    removed(&eeprom, &script);
    locked
}

/// The paced run of `board` at real time fast-forwarded to the lock, a
/// frame at a time, to its end: the board time it ended at, how it
/// ended, the run's speed after, and the wall time it took.
fn fast_forwarded(board: &Board, name: &str) -> (Duration, Phase, Speed, Duration) {
    let (mut runner, eeprom, script) = started(board, name, Pacing::Wall);
    runner.fast_forward(Target::Lock).expect("a fast-forward");
    let began = Instant::now();
    let mut wall = Duration::ZERO;
    let report = loop {
        let (next, step) = runner.step_frame(wall, Span::MAX).expect("a frame");
        runner = next;
        assert_ne!(step, Step::Ended, "{name}");
        let report = runner.fast_forward_report().expect("a report");
        if report.phase != Phase::Running {
            break report;
        }
        wall += Duration::from_millis(1);
    };
    let took = began.elapsed();
    let speed = runner.speed();
    drop(runner);
    removed(&eeprom, &script);
    (report.to.expect("ended"), report.phase, speed, took)
}

/// `board`'s fast-forward to the lock ends where its deterministic run
/// first shows it, within a quantum, near its expectation, at the speed
/// set before; the figures said for docs/emulator.md's table.
fn reaches_the_lock(board: &Board, name: &str) {
    let expected = lock::definition(board_name(board))
        .expect("a lock definition")
        .expected;
    let deterministic = deterministic_lock(board, &format!("{name}-free"), true);
    let (at, phase, speed, took) = fast_forwarded(board, &format!("{name}-paced"));
    println!(
        "{name}: locked at {:.3} s deterministic, {:.3} s fast-forwarded in {:.1} s of wall time",
        deterministic.as_secs_f64(),
        at.as_secs_f64(),
        took.as_secs_f64()
    );
    assert_eq!(phase, Phase::Reached, "{name}");
    assert_eq!(speed, Speed::REAL_TIME, "{name}: back at the speed before");
    let quantum = Duration::from_nanos(QUANTUM.get().picos() / 1000);
    assert!(
        at >= deterministic && at - deterministic <= quantum,
        "{name}: {at:?} against {deterministic:?}"
    );
    assert!(
        deterministic.abs_diff(expected) <= EXPECTED_WITHIN,
        "{name}: locked at {deterministic:?}, expected {expected:?}"
    );
}

/// The board file's name `board` runs on.
fn board_name(board: &Board) -> &'static str {
    match board.image {
        image if image == HP58503A.image => "58503a",
        image if image == HP58503B.image => "58503b",
        image if image == Z3801A.image => "z3801a",
        image if image == Z3805A.image => "z3805a",
        image if image == Z3805A_10103.image => "z3805a-10103",
        image if image == Z3815A.image => "z3815a",
        image if image == Z3816A.image => "z3816a",
        _ => "z3817a",
    }
}

#[test]
fn the_58503a_fast_forwards_to_its_lock() {
    reaches_the_lock(&HP58503A, "58503a");
}

#[test]
#[ignore = "the LCA model's run to the lock, minutes of board time"]
fn the_58503b_fast_forwards_to_its_lock() {
    reaches_the_lock(&HP58503B, "58503b");
}

#[test]
#[ignore = "minutes of board time"]
fn the_z3801a_fast_forwards_to_its_lock() {
    reaches_the_lock(&Z3801A, "z3801a");
}

#[test]
#[ignore = "minutes of board time"]
fn the_z3805a_fast_forwards_to_its_lock() {
    reaches_the_lock(&Z3805A, "z3805a");
}

#[test]
#[ignore = "minutes of board time"]
fn the_z3805a_10103_fast_forwards_to_its_lock() {
    reaches_the_lock(&Z3805A_10103, "z3805a-10103");
}

#[test]
#[ignore = "the LCA model's run to the lock, minutes of board time"]
fn the_z3815a_fast_forwards_to_its_lock() {
    reaches_the_lock(&Z3815A, "z3815a");
}

#[test]
#[ignore = "the LCA model's run to the lock, minutes of board time"]
fn the_z3816a_fast_forwards_to_its_lock() {
    reaches_the_lock(&Z3816A, "z3816a");
}

#[test]
#[ignore = "minutes of board time"]
fn the_z3817a_fast_forwards_to_its_lock() {
    reaches_the_lock(&Z3817A, "z3817a");
}

/// `board`'s deterministic run from a cold oven, the warm-up not
/// skipped, locks near the board's expectation of it
/// (`lock::Definition::expected_cold`); the figure said.
fn locks_cold(board: &Board, name: &str) {
    let expected = lock::definition(board_name(board))
        .expect("a lock definition")
        .expected_cold
        .expect("a cold expectation");
    let locked = deterministic_lock(board, &format!("{name}-cold"), false);
    println!("{name}: locked cold at {:.3} s", locked.as_secs_f64());
    assert!(
        locked.abs_diff(expected) <= EXPECTED_WITHIN,
        "{name}: locked cold at {locked:?}, expected {expected:?}"
    );
}

#[test]
#[ignore = "the oven's warm-up and the lock, minutes of board time"]
fn the_58503a_locks_cold_near_its_expectation() {
    locks_cold(&HP58503A, "58503a");
}

#[test]
#[ignore = "the LCA model's warm-up and lock, many minutes of board time"]
fn the_58503b_locks_cold_near_its_expectation() {
    locks_cold(&HP58503B, "58503b");
}

#[test]
#[ignore = "the oven's warm-up and the lock, minutes of board time"]
fn the_z3801a_locks_cold_near_its_expectation() {
    locks_cold(&Z3801A, "z3801a");
}

#[test]
#[ignore = "the oven's warm-up and the lock, minutes of board time"]
fn the_z3805a_locks_cold_near_its_expectation() {
    locks_cold(&Z3805A, "z3805a");
}

#[test]
#[ignore = "the oven's warm-up and the lock, minutes of board time"]
fn the_z3805a_10103_locks_cold_near_its_expectation() {
    locks_cold(&Z3805A_10103, "z3805a-10103");
}

#[test]
#[ignore = "the LCA model's warm-up and lock, many minutes of board time"]
fn the_z3815a_locks_cold_near_its_expectation() {
    locks_cold(&Z3815A, "z3815a");
}

#[test]
#[ignore = "the oven's warm-up and the lock, minutes of board time"]
fn the_z3817a_locks_cold_near_its_expectation() {
    locks_cold(&Z3817A, "z3817a");
}

/// The lamp test lights the GPS Lock lamp at power-up, from 1.56 s to
/// 1.86 s on the 58503A (`--indicators`): shown then, it is no lock.
#[test]
fn the_lamp_test_is_no_lock() {
    let (runner, eeprom, script) = started(&HP58503A, "lamp-test", Pacing::Free);
    let at = Time::ZERO + Span::from_millis(1700);
    let (mut runner, _) = runner.step_until(Some(at)).expect("run");
    let definition = lock::definition("58503a").expect("a lock definition");
    assert!(definition.indication.shown(&runner.live()), "the lamp lit");
    assert!(!runner.lock_shown(), "within the settle");
    drop(runner);
    removed(&eeprom, &script);
}

/// A fast-forward to a board time ends at it, to the picosecond, the
/// run back at the speed set before; a speed set cancels one, and a
/// cancel puts the speed before back.
#[test]
fn a_fast_forward_ends_at_its_time_and_a_speed_or_a_cancel_ends_it() {
    let (mut runner, eeprom, script) = started(&HP58503A, "to-a-time", Pacing::Wall);
    let four = Speed::Times(Factor::try_from(4.0).expect("a factor"));
    runner.set_speed(four).expect("a speed");
    runner
        .fast_forward(Target::At(1.5))
        .expect("a fast-forward");
    assert_eq!(runner.speed(), Speed::Max);
    let mut wall = Duration::ZERO;
    while runner.fast_forward_report().expect("a report").phase == Phase::Running {
        wall += Duration::from_millis(1);
        runner = runner.step_frame(wall, Span::MAX).expect("a frame").0;
    }
    let report = runner.fast_forward_report().expect("a report");
    assert_eq!(report.phase, Phase::Reached);
    assert_eq!(report.to, Some(Duration::from_millis(1500)));
    assert_eq!(runner.speed(), four);

    runner.fast_forward(Target::Lock).expect("a fast-forward");
    runner.set_speed(Speed::REAL_TIME).expect("a speed");
    let report = runner.fast_forward_report().expect("a report");
    assert_eq!(report.phase, Phase::Canceled);
    assert_eq!(runner.speed(), Speed::REAL_TIME);

    runner.fast_forward(Target::Lock).expect("a fast-forward");
    runner.cancel_fast_forward();
    assert_eq!(
        runner.fast_forward_report().map(|report| report.phase),
        Some(Phase::Canceled)
    );
    assert_eq!(runner.speed(), Speed::REAL_TIME);
    drop(runner);
    removed(&eeprom, &script);
}

/// A deterministic run, and one with `--gps`, refuse a fast-forward.
#[test]
fn a_run_that_cannot_go_fast_refuses_a_fast_forward() {
    let (mut runner, eeprom, script) = started(&HP58503A, "refused", Pacing::Free);
    assert!(matches!(
        runner.fast_forward(Target::Lock),
        Err(ConfigError::FastForwardDeterministic)
    ));
    drop(runner);
    removed(&eeprom, &script);
    let mut external = config(HP58503A.image, "refused-gps");
    external.gps = GpsSource::External("127.0.0.1:0".to_owned());
    external.fast_forward = Some(Target::Lock);
    assert!(matches!(
        external.check(),
        Err(ConfigError::FastForwardWithExternalGps)
    ));
}

/// Ports for a test that keeps the panel page's server's end, and serves
/// nothing else.
#[derive(Default)]
struct KeepsPage(Option<Shared>);

impl Ports for KeepsPage {
    fn serve(&mut self, address: &str, name: &'static str, attach: Attach) -> std::io::Result<()> {
        Unserved.serve(address, name, attach)
    }

    fn console(&mut self, far: FarEnd) -> Box<dyn Alongside> {
        Unserved.console(far)
    }

    fn capture(&mut self, path: &Path) -> std::io::Result<Box<dyn Write + Send>> {
        Unserved.capture(path)
    }

    fn serve_page(&mut self, _: &str, shared: Shared) -> Result<(), ServeError> {
        self.0 = Some(shared);
        Ok(())
    }
}

/// The page's POST to `target`, which must be queued.
fn post(page: &Shared, target: &str) {
    let response = page.respond(
        &Request {
            method: Method::Post,
            target: target.to_owned(),
            body: Vec::new(),
        },
        Duration::ZERO,
    );
    assert_eq!(response.status, Status::Ok, "{target}: {}", response.body);
}

/// The page's state.
fn state(page: &Shared) -> serde_json::Value {
    let response = page.respond(
        &Request {
            method: Method::Get,
            target: "/state".to_owned(),
            body: Vec::new(),
        },
        Duration::ZERO,
    );
    serde_json::from_str(&response.body).expect("JSON")
}

/// The page's state's `run`.
fn shown(page: &Shared) -> serde_json::Value {
    state(page)["run"].clone()
}

/// The panel page's speed, fast-forward and cancel reach the run at the
/// frame's end, and its state shows them; a speed it cannot read is
/// refused.
#[test]
fn the_page_sets_the_speed_and_fast_forwards() {
    let mut config = config(HP58503A.image, "page-requests");
    config.panel = Some("127.0.0.1:0".to_owned());
    config.host = HostPort::Panel;
    let eeprom = working_file(&config).to_owned();
    let mut ports = KeepsPage::default();
    let mut run = Run::start(
        config,
        &mut ports,
        Rc::new(Disk),
        jiff::Timestamp::UNIX_EPOCH,
    )
    .expect("started");
    let page = ports.0.expect("the page served");
    let mut wall = Duration::ZERO;
    let mut frame = |run: &mut Run| {
        wall += Duration::from_millis(20);
        run.step_frame(wall, u64::MAX).expect("a frame");
    };
    frame(&mut run);
    let run_shown = shown(&page);
    assert_eq!(run_shown["speed"], "1");
    assert_eq!(run_shown["fast"], true);
    assert_eq!(run_shown["lock"], true);
    assert_eq!(run_shown["fast_forward"], serde_json::Value::Null);
    post(&page, "/speed?value=2");
    frame(&mut run);
    assert_eq!(run.speed().to_string(), "2");
    post(&page, "/fast-forward?to=lock");
    frame(&mut run);
    assert_eq!(run.speed(), Speed::Max);
    assert_eq!(
        run.fast_forward_report().map(|report| report.phase),
        Some(Phase::Running)
    );
    // the page's state published as the frame's end gives the request
    post(&page, "/fast-forward/cancel");
    frame(&mut run);
    assert_eq!(run.speed().to_string(), "2", "the speed before");
    let run_shown = shown(&page);
    assert_eq!(run_shown["fast_forward"]["state"], "canceled");
    assert_eq!(run_shown["fast_forward"]["to"], "lock");
    let refused = page.respond(
        &Request {
            method: Method::Post,
            target: "/speed?value=fast".to_owned(),
            body: Vec::new(),
        },
        Duration::ZERO,
    );
    assert_eq!(refused.status, Status::BadRequest);
    drop(run);
    remove_eeprom(&eeprom);
}

/// The panel page's state after the frame a fast-forward to the lock
/// reaches it in shows it reached and the lock's lamp lit, as the run
/// does: no frame after is needed to publish it.
#[test]
fn the_page_shows_the_lock_the_fast_forward_reached() {
    let mut config = config(HP58503A.image, "page-lock");
    config.panel = Some("127.0.0.1:0".to_owned());
    config.host = HostPort::Panel;
    config.skip_warm_up = true;
    let eeprom = working_file(&config).to_owned();
    let mut ports = KeepsPage::default();
    let mut run = Run::start(
        config,
        &mut ports,
        Rc::new(Disk),
        jiff::Timestamp::UNIX_EPOCH,
    )
    .expect("started");
    let page = ports.0.expect("the page served");
    run.fast_forward(Target::Lock).expect("a fast-forward");
    let mut wall = Duration::ZERO;
    while run.fast_forward_report().map(|report| report.phase) == Some(Phase::Running) {
        wall += Duration::from_millis(1);
        run.step_frame(wall, u64::MAX).expect("a frame");
    }
    assert_eq!(
        run.fast_forward_report().map(|report| report.phase),
        Some(Phase::Reached)
    );
    let state = state(&page);
    assert_eq!(state["run"]["fast_forward"]["state"], "reached");
    assert_eq!(state["run"]["speed"], "1");
    let lock_lit = state["indicators"].as_array().is_some_and(|indicators| {
        indicators
            .iter()
            .any(|indicator| indicator["name"] == "gps_lock" && indicator["lit"] == true)
    });
    assert!(lock_lit, "{}", state["indicators"]);
    drop(run);
    remove_eeprom(&eeprom);
}

/// A run that fast-forwards from its start on the host's clock has the
/// synthetic engine start early by what the fast-forward is expected to
/// gain, `fast_forward::set_back` of the board's expected lock, with
/// the warm-up skipped or from a cold oven as the run starts; one given
/// `--gps-start` keeps it.
#[test]
fn a_fast_forward_from_the_start_puts_the_engines_start_early() {
    let definition = lock::definition("58503a").expect("a definition");
    let mut early = None;
    for (skip_warm_up, expected) in [
        (true, definition.expected),
        (false, definition.expected_cold.expect("a cold expectation")),
    ] {
        let mut config = config(HP58503A.image, "early");
        config.fast_forward = Some(Target::Lock);
        config.synthetic.start_from_clock = true;
        config.skip_warm_up = skip_warm_up;
        let start = config.synthetic.start;
        let loaded = Loaded::new(&config, Rc::new(Disk)).expect("loaded");
        let put = early_for_fast_forward(config, &loaded).expect("early");
        let gained = set_back(expected, Duration::ZERO, definition.speed);
        assert_eq!(
            start.duration_since(put.synthetic.start),
            jiff::SignedDuration::from_secs(i64::try_from(gained.as_secs()).expect("seconds")),
            "{skip_warm_up}"
        );
        assert!(!put.synthetic.start_from_clock);
        early = Some((put, start, loaded));
    }
    let (early, start, loaded) = early.expect("a run");
    let mut given = config_again(&early);
    given.synthetic.start = start;
    let kept = early_for_fast_forward(given, &loaded).expect("kept");
    assert_eq!(kept.synthetic.start, start);
    remove_eeprom(working_file(&kept));
}

/// `config` once more, its start `--gps-start`'s.
fn config_again(config: &RunConfig) -> RunConfig {
    let mut again = super::tests::config(HP58503A.image, "early-given");
    again.fast_forward = config.fast_forward;
    again
}

/// A power cycle, a reset and the antenna pulled and put back leave a
/// fast-forward going: one to a board time still ends at it.  A reset
/// starts the lock's settle again (`lock::SETTLE`), so the lock does not
/// show within it.
#[test]
fn controls_leave_a_fast_forward_going() {
    const STEPS: &str = concat!(
        "at 0.3\nevent power-cycle\n",
        "at 0.6\nevent reset\n",
        "at 0.8\nevent antenna-off\n",
        "at 0.9\nevent antenna-on\n",
        "at 4000\n",
    );
    let (mut runner, eeprom, script) = scripted(&HP58503A, "controls", Pacing::Wall, STEPS, true);
    runner
        .fast_forward(Target::At(1.5))
        .expect("a fast-forward");
    let mut wall = Duration::ZERO;
    while runner.fast_forward_report().expect("a report").phase == Phase::Running {
        wall += Duration::from_millis(1);
        runner = runner.step_frame(wall, Span::MAX).expect("a frame").0;
    }
    let report = runner.fast_forward_report().expect("a report");
    assert_eq!(report.phase, Phase::Reached);
    assert_eq!(report.to, Some(Duration::from_millis(1500)));
    assert!(!runner.lock_shown(), "within the settle after the reset");
    drop(runner);
    removed(&eeprom, &script);
}
