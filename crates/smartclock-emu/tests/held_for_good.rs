//! The states the daemon warns of (`smartclock::warning`), run into on
//! HP's images as defects-by-model.md has them ("The loop and the
//! monitors"): a restart that cuts a setting short, an EFC mode over a
//! restart, and a restart without the GPS 1 PPS.  Each is read by the
//! polls the daemon makes, lasts, and is ended by the commands the
//! warning names; and the restarts that hold nothing are not warned of.
//! Slow unoptimized, so ignored but in `make emulator-slow`.  Only with
//! `mc683xx`.

#![cfg(feature = "mc683xx")]

mod common;

use common::HP58503A;
use common::Receiver;
use common::Scratch;
use common::Z3805A;
use common::Z3817A;
use common::after_prompt;
use common::assert_stopped;
use common::run_receiver_with_engine;
use common::script;
use smartclock::command::CommandId;
use smartclock::command::Dialect;
use smartclock::types::HardwareCondition;
use smartclock::types::HoldoverWaitReason;
use smartclock::types::Seconds;
use smartclock::types::SmartClockMode;
use smartclock::warning::HELD_FOR;
use smartclock::warning::Held;
use smartclock::warning::Warning;
use smartclock::warning::WarningKind;

/// The synthetic engine's UTC at power-up, fixed, so that the run
/// repeats (docs/emulator.md, "Scripts").
const GPS_START: &str = "2026-10-22T12:00:00Z";

/// When the loop has locked, board seconds, and the state is set up.
const LOCKED: u32 = 400;

/// How long a hold is watched on the images past the first, seconds:
/// past a setting's own hold, short of the warning's ten minutes.
const PAST_A_SETTING: u32 = 180;

/// How long a loop let go of may take to lock, seconds.
const LOCKING: u32 = 240;

/// What a poll asks, in its order.
const POLL: [CommandId; 4] = [
    CommandId::SyncState,
    CommandId::HoldoverWaiting,
    CommandId::HardwareCondition,
    CommandId::Tinterval,
];

/// An image and what it is run with.
struct Unit {
    receiver: Receiver,
    dialect: Dialect,
    /// What it answers to `*IDN?`, but for the serial number.
    identity: &'static str,
    /// The options its image does not imply.
    options: &'static [&'static str],
}

const HP3704: Unit = Unit {
    receiver: HP58503A,
    dialect: Dialect::Hp58503,
    identity: "HEWLETT-PACKARD,58503A,0,3704-C",
    options: &[],
};

const Z3543B: Unit = Unit {
    receiver: Z3805A,
    dialect: Dialect::Z3801,
    identity: "HEWLETT-PACKARD,Z3805A,0,3543B-A",
    options: &[],
};

const Z3752: Unit = Unit {
    receiver: Z3817A,
    dialect: Dialect::Z3801,
    identity: "HEWLETT-PACKARD,Z3817A,0,3752-A",
    options: &[
        "--board",
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../boards/z3817a.toml"),
        "--model",
        "z3805a",
    ],
};

/// What `line` holds after its last prompt: a restart gives a second on
/// the line the first is waiting on.
fn sent(line: &str) -> Option<&str> {
    let rest = after_prompt(line)?;
    Some(sent(rest).unwrap_or(rest))
}

/// One poll's answers.
#[derive(Debug)]
struct Poll {
    mode: Option<SmartClockMode>,
    held: Held,
    /// The 1 PPS from GPS, where the receiver gave one.
    time_interval: Option<Seconds>,
}

impl Unit {
    fn spelled(&self, id: CommandId) -> &'static str {
        self.dialect.spec(id).expect("the command").scpi
    }

    /// The script's steps that poll it at `at`, a second a query.
    fn poll(&self, at: u32) -> String {
        (at..)
            .zip(POLL)
            .map(|(at, id)| format!("at {at}\nsend {}\n", self.spelled(id)))
            .collect()
    }

    /// The polls in `transcript`, in their order.
    fn polls(&self, transcript: &str) -> Vec<Poll> {
        let lines: Vec<&str> = transcript.lines().map(str::trim_end).collect();
        let answers: Vec<(CommandId, &str)> = lines
            .iter()
            .enumerate()
            .filter_map(|(n, line)| {
                let command = sent(line)?;
                let id = POLL.into_iter().find(|id| self.spelled(*id) == command)?;
                let answer = lines.get(n + 1).filter(|l| sent(l).is_none());
                Some((id, answer.copied().unwrap_or_default()))
            })
            .collect();
        answers
            .chunks(POLL.len())
            .map(|poll| {
                let ids: Vec<CommandId> = poll.iter().map(|(id, _)| *id).collect();
                assert_eq!(ids, POLL, "{transcript}");
                let mode = SmartClockMode::parse(poll[0].1);
                let hardware = poll[2].1.trim_start_matches('+').parse().ok();
                Poll {
                    mode,
                    held: Held::read(
                        mode,
                        HoldoverWaitReason::parse(poll[1].1),
                        hardware.map(HardwareCondition::from_bits),
                    ),
                    time_interval: poll[3].1.parse().ok().map(Seconds::new),
                }
            })
            .collect()
    }

    /// Runs `steps` to `limit` board seconds and gives the polls among
    /// them.
    fn run(&self, name: &str, steps: &str, limit: u32) -> Vec<Poll> {
        let eeprom = Scratch::new(name);
        let script = script(name, &format!("{steps}at {limit}\nstop\n"));
        let path = script.0.to_str().expect("a path");
        let stop_after = (limit + 1).to_string();
        let (transcript, trace) = run_receiver_with_engine(
            self.receiver,
            &eeprom.0,
            &[
                self.options,
                &[
                    "--script",
                    path,
                    "--stop-after",
                    &stop_after,
                    "--skip-warm-up",
                    "--gps-start",
                    GPS_START,
                ],
            ]
            .concat(),
        );
        assert_stopped(&trace);
        self.polls(&String::from_utf8_lossy(&transcript))
    }

    /// `setup` leaves it held as `kind` says, `watched` seconds on as
    /// at first; then `clearing`, commands the warning names and their
    /// arguments, sent `apart` seconds apart: the poll after them.
    fn assert_held_until(
        &self,
        name: &str,
        kind: WarningKind,
        (setup, settled): (&str, u32),
        watched: u32,
        clearing: &[&str],
        apart: u32,
    ) -> Poll {
        let again = settled + watched;
        let send = again + 10;
        let sent: String = (0..)
            .zip(clearing)
            .map(|(n, command)| format!("at {}\nsend {command}\n", send + n * apart))
            .collect();
        let after = send + LOCKING;
        let steps = [
            setup,
            &self.poll(settled),
            &self.poll(again),
            &sent,
            &self.poll(after),
        ]
        .concat();
        let mut polls = self.run(name, &steps, after + 10);
        let last = polls.pop().expect("a poll after");
        assert_eq!(polls.len(), 2, "{polls:?}");
        for poll in &polls {
            assert_eq!(poll.held, Held::Yes(kind), "{poll:?}");
            let warning = Warning::new(kind, self.identity, poll.time_interval, None);
            for command in clearing {
                let mut words = command.split(' ');
                let header = words.next().expect("a command");
                let argument = words.next().unwrap_or_default();
                assert!(warning.advice.contains(header), "{command}: {warning:?}");
                // The delay is the operator's own.
                assert!(
                    argument.starts_with(|c: char| c.is_ascii_digit())
                        || warning.advice.contains(argument),
                    "{command}: {warning:?}"
                );
            }
            if kind == WarningKind::HeldOffset {
                assert!(warning.words.contains(" ms from GPS"), "{warning:?}");
            }
        }
        last
    }

    /// `setup` leaves it in a state that is not warned of.
    fn assert_not_held(&self, name: &str, setup: &str, mode: SmartClockMode) {
        let first = LOCKED + 100;
        let again = first + ten_minutes();
        let steps = [setup, &self.poll(first), &self.poll(again)].concat();
        let polls = self.run(name, &steps, again + 10);
        assert_eq!(polls.len(), 2, "{polls:?}");
        for poll in &polls {
            assert_eq!(poll.held, Held::No, "{poll:?}");
        }
        assert_eq!(polls[1].mode, Some(mode), "{polls:?}");
    }
}

/// The setting of the 58503A's EFC mode.
const EFC_MODE: &str = ":DIAGnostic:ROSCillator:EFControl:MODE";

/// The warning's own time, seconds.
fn ten_minutes() -> u32 {
    u32::try_from(HELD_FOR.as_secs()).expect("it fits")
}

const LOCKED_AGAIN: Option<SmartClockMode> = Some(SmartClockMode::Locked);

/// An antenna delay set, and a restart before it is stored.
fn delay_cut_short(unit: &Unit, name: &str, delay: &str, watched: u32) {
    let set = format!("{delay} 5E-7");
    let setup = format!(
        "at {LOCKED}\nsend {set}\nat {}.4\nevent reset\n",
        LOCKED + 1
    );
    let after = unit.assert_held_until(
        name,
        WarningKind::HeldNoReason,
        (&setup, LOCKED + 50),
        watched,
        &[&set],
        1,
    );
    assert_eq!(after.mode, LOCKED_AGAIN, "{after:?}");
}

#[test]
#[ignore = "over ten minutes of board time; make emulator-slow runs it optimized"]
fn a_delay_cut_short_holds_a_58503a_until_it_is_sent_again() {
    delay_cut_short(
        &HP3704,
        "held-delay-3704",
        ":GPS:REFerence:ADELay",
        ten_minutes(),
    );
}

#[test]
#[ignore = "over ten minutes of board time; make emulator-slow runs it optimized"]
fn a_delay_cut_short_holds_a_z3805a_until_it_is_sent_again() {
    delay_cut_short(
        &Z3543B,
        "held-delay-3543b",
        ":PTIMe:GPSystem:ADELay",
        PAST_A_SETTING,
    );
}

#[test]
#[ignore = "over ten minutes of board time; make emulator-slow runs it optimized"]
fn a_delay_cut_short_holds_a_z3817a_until_it_is_sent_again() {
    delay_cut_short(
        &Z3752,
        "held-delay-3752",
        ":PTIMe:GPSystem:ADELay",
        PAST_A_SETTING,
    );
}

#[test]
#[ignore = "over ten minutes of board time; make emulator-slow runs it optimized"]
fn an_efc_mode_holds_a_58503a_until_it_is_normal() {
    let setup = format!("at {LOCKED}\nsend {EFC_MODE} USER\n");
    let after = HP3704.assert_held_until(
        "held-efc-3704",
        WarningKind::HeldNoReason,
        (&setup, LOCKED + 50),
        PAST_A_SETTING,
        &[&format!("{EFC_MODE} NORM")],
        1,
    );
    assert_eq!(after.mode, LOCKED_AGAIN, "{after:?}");
}

#[test]
#[ignore = "over ten minutes of board time; make emulator-slow runs it optimized"]
fn an_efc_mode_over_a_restart_holds_a_58503a_though_it_is_normal() {
    let first = LOCKED + 100;
    let after = first + LOCKING;
    let steps = format!(
        "at {LOCKED}\nsend {EFC_MODE} USER\nat {}\nevent reset\n{}at {}\nsend {EFC_MODE} NORM\n{}",
        LOCKED + 20,
        HP3704.poll(first),
        first + 10,
        HP3704.poll(after)
    );
    let polls = HP3704.run("held-efc-restart-3704", &steps, after + 10);
    assert_eq!(polls.len(), 2, "{polls:?}");
    for poll in &polls {
        assert_eq!(poll.held, Held::Yes(WarningKind::HeldNoReason), "{poll:?}");
    }
}

#[test]
#[ignore = "over ten minutes of board time; make emulator-slow runs it optimized"]
fn a_survey_cut_short_holds_a_58503a_until_it_is_sent_again() {
    let survey = HP3704.spelled(CommandId::SurveyOnce);
    let setup = format!(
        "at {LOCKED}\nsend {survey}\nat {}\nevent reset\n",
        LOCKED + 1
    );
    let after = HP3704.assert_held_until(
        "held-survey-3704",
        WarningKind::HeldHardware,
        (&setup, LOCKED + 100),
        ten_minutes(),
        &[survey],
        1,
    );
    // The restart loaded the FPGA without the GPS 1 PPS, so the 1 PPS
    // is off, and that is the next warning.
    assert_eq!(after.held, Held::Yes(WarningKind::HeldOffset), "{after:?}");
}

/// The GPS 1 PPS off over a restart, then back.
fn pulse_off_over_a_restart() -> String {
    format!(
        "at {LOCKED}\nevent pps-off\nat {}\nevent reset\nat {}\nevent pps-on\n",
        LOCKED + 20,
        LOCKED + 120
    )
}

#[test]
#[ignore = "over ten minutes of board time; make emulator-slow runs it optimized"]
fn a_moved_1_pps_holds_a_58503a_until_the_limit_is_ignored() {
    let after = HP3704.assert_held_until(
        "held-offset-3704",
        WarningKind::HeldOffset,
        (&pulse_off_over_a_restart(), LOCKED + 220),
        ten_minutes(),
        &[HP3704.spelled(CommandId::HoldoverLimitIgnore)],
        1,
    );
    assert_eq!(after.mode, LOCKED_AGAIN, "{after:?}");
}

#[test]
#[ignore = "over ten minutes of board time; make emulator-slow runs it optimized"]
fn a_moved_1_pps_holds_a_z3805a_until_the_limit_is_ignored() {
    let ignore = Z3543B.spelled(CommandId::HoldoverLimitIgnore);
    let step = Z3543B.spelled(CommandId::SyncImmediate);
    // Alone, and with the 1 PPS stepped as the loop recovers.
    for (name, clearing) in [
        ("held-ignored-3543b", &[ignore][..]),
        ("held-stepped-3543b", &[ignore, step]),
    ] {
        let after = Z3543B.assert_held_until(
            name,
            WarningKind::HeldOffset,
            (&pulse_off_over_a_restart(), LOCKED + 220),
            PAST_A_SETTING,
            clearing,
            16,
        );
        assert_eq!(after.mode, LOCKED_AGAIN, "{name}: {after:?}");
    }
}

#[test]
#[ignore = "over ten minutes of board time; make emulator-slow runs it optimized"]
fn a_plain_restart_is_not_warned_of() {
    let setup = format!("at {LOCKED}\nevent reset\n");
    HP3704.assert_not_held("silent-restart", &setup, SmartClockMode::Locked);
}

#[test]
#[ignore = "over ten minutes of board time; make emulator-slow runs it optimized"]
fn a_lost_antenna_over_a_restart_is_not_warned_of() {
    let setup = format!(
        "at {LOCKED}\nevent antenna-off\nat {}\nevent reset\n",
        LOCKED + 20
    );
    HP3704.assert_not_held("silent-antenna", &setup, SmartClockMode::Waiting);
}

#[test]
#[ignore = "over ten minutes of board time; make emulator-slow runs it optimized"]
fn a_receiver_that_never_had_an_antenna_is_not_warned_of() {
    let setup = "at 5\nevent antenna-off\n";
    HP3704.assert_not_held("silent-no-antenna", setup, SmartClockMode::PowerUp);
}

#[test]
#[ignore = "over ten minutes of board time; make emulator-slow runs it optimized"]
fn a_manual_holdover_over_a_restart_is_not_warned_of() {
    let hold = HP3704.spelled(CommandId::HoldoverInitiate);
    let setup = format!(
        "at {LOCKED}\nsend {hold}\nat {}\nevent reset\n",
        LOCKED + 20
    );
    HP3704.assert_not_held("silent-manual", &setup, SmartClockMode::Holdover);
}
