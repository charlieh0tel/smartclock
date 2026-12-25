//! Noise on the synthetic engine's position (docs/emulator.md,
//! "Position noise"), seen on the engine's line, `--trace gps-serial`:
//! the 58503A 3704 and the Z3801A 3543 given the same noisy position at
//! the same fix; and, ignored but in `make emulator-slow`, the 3704's
//! survey's average moved by it, and none in the position hold after.
//! Only with `mc683xx`.

#![cfg(feature = "mc683xx")]

mod common;

use std::collections::BTreeMap;

use common::HP58503A;
use common::LineByte;
use common::Receiver;
use common::Scratch;
use common::Z3801A;
use common::assert_stopped;
use common::gps_line;
use common::run_receiver_with_engine;
use common::script;
use motorola_oncore::framing::Deframer;
use motorola_oncore::framing::HEADER;
use motorola_oncore::framing::TRAILER;
use motorola_oncore::message::MAX_COMMAND;
use motorola_oncore::message::MAX_RESPONSE;
use motorola_oncore::message::command_length;
use motorola_oncore::message::response_length;
use smartclock_gps::source::fake_receiver::PLACE;

/// The synthetic engine's UTC at power-up, fixed, so that the run
/// repeats (docs/emulator.md, "Scripts").
const GPS_START: &str = "2026-10-22T12:00:00Z";
/// The requester's sigmas, meters.
const NOISE: [&str; 4] = ["--gps-horizontal-noise", "5", "--gps-vertical-noise", "10"];
/// A second of board time, picoseconds.
const SECOND: u64 = 1_000_000_000_000;

/// A message on the engine's line: its ID, its data, and its first
/// byte's start bit on the run's board time.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Message {
    id: [u8; 2],
    data: Vec<u8>,
    at: u64,
}

/// The messages `line`'s bytes sent one way make: the firmware's
/// commands if `sent`, else the engine's.
fn messages(line: &[LineByte], sent: bool) -> Vec<Message> {
    let bytes: Vec<&LineByte> = line.iter().filter(|byte| byte.sent == sent).collect();
    let mut found = Vec::new();
    let mut take = |frame: motorola_oncore::framing::Frame<'_>, end: usize| {
        let length = HEADER + frame.data().len() + TRAILER;
        found.push(Message {
            id: frame.id().bytes(),
            data: frame.data().to_vec(),
            at: bytes[end + 1 - length].at,
        });
    };
    if sent {
        let mut deframer = Deframer::<MAX_COMMAND>::new(command_length);
        for (index, byte) in bytes.iter().enumerate() {
            if let Some(Ok(frame)) = deframer.push(byte.byte) {
                take(frame, index);
            }
        }
    } else {
        let mut deframer = Deframer::<MAX_RESPONSE>::new(response_length);
        for (index, byte) in bytes.iter().enumerate() {
            if let Some(Ok(frame)) = deframer.push(byte.byte) {
                take(frame, index);
            }
        }
    }
    found
}

/// A position: latitude and longitude, milliarcseconds, and the
/// ellipsoid's and mean sea level's heights, centimeters.
type Place = [i32; 4];

/// The position `@@Ba` or `@@Ea` reports (VP pp. 70 and 124): after
/// the date, the time and the fractional second.
fn reported(message: &Message) -> Place {
    const AT: usize = 11;
    std::array::from_fn(|field| {
        let start = AT + 4 * field;
        i32::from_be_bytes(message.data[start..start + 4].try_into().expect("a long"))
    })
}

/// The position statuses the engine sent at the start of a second, by
/// that second.
fn each_second(line: &[LineByte]) -> BTreeMap<u64, Place> {
    messages(line, false)
        .iter()
        .filter(|message| matches!(&message.id, b"Ba" | b"Ea") && message.at % SECOND == 0)
        .map(|message| (message.at / SECOND, reported(message)))
        .collect()
}

/// When the firmware first sent `@@At` 1, position hold on (VP p. 56).
fn hold_commanded(line: &[LineByte]) -> u64 {
    messages(line, true)
        .iter()
        .find(|message| &message.id == b"At" && message.data == [1])
        .expect("position hold commanded")
        .at
}

/// `receiver` run on `steps` to `limit` board seconds with `options`, its
/// warm-up skipped, its engine's line traced: the transcript and the
/// line.
fn run(
    receiver: Receiver,
    name: &str,
    steps: &str,
    limit: &str,
    options: &[&str],
) -> (String, Vec<LineByte>) {
    let eeprom = Scratch::new(name);
    let script = script(name, steps);
    let path = script.0.to_str().expect("a path");
    let (transcript, trace) = run_receiver_with_engine(
        receiver,
        &eeprom.0,
        &[
            &[
                "--script",
                path,
                "--stop-after",
                limit,
                "--skip-warm-up",
                "--gps-start",
                GPS_START,
                "--trace",
                "gps-serial",
            ],
            options,
        ]
        .concat(),
    );
    assert_stopped(&trace);
    (
        String::from_utf8_lossy(&transcript).into_owned(),
        gps_line(&trace),
    )
}

/// The boot alone, to a little past the 3704's and the 3543's position
/// hold.
const BOOT: &str = "# the boot
at 30
stop
";

/// The fixes before either image holds its position are the same at
/// each second on both, the noise being the fix's and not the image's;
/// and noisy, each second's another and none the place.  The 3704's
/// line is the same run to run.
#[test]
fn two_images_see_the_same_noise_at_the_same_fix() {
    let ((_, hp), (_, z), (_, again)) = std::thread::scope(|scope| {
        let z = scope.spawn(|| run(Z3801A, "noise-z3801a", BOOT, "31", &NOISE));
        let again = scope.spawn(|| run(HP58503A, "noise-58503a-2", BOOT, "31", &NOISE));
        let hp = run(HP58503A, "noise-58503a", BOOT, "31", &NOISE);
        (
            hp,
            z.join().expect("the Z3801A's run"),
            again.join().expect("the 58503A's again"),
        )
    });
    assert!(hp == again, "the 58503A's line differs run to run");
    let unheld = hold_commanded(&hp).min(hold_commanded(&z)) / SECOND;
    let (hp_seconds, z_seconds) = (each_second(&hp), each_second(&z));
    let common: Vec<(u64, Place)> = hp_seconds
        .iter()
        .filter(|&(second, _)| *second < unheld)
        .filter_map(|(second, place)| {
            let other = z_seconds.get(second)?;
            assert_eq!(place, other, "second {second}");
            Some((*second, *place))
        })
        .collect();
    // the boots' common seconds before either holds, as the images
    // stand: a check that the comparison compares something
    const LEAST_COMMON: usize = 5;
    assert!(common.len() >= LEAST_COMMON, "{common:?}");
    let place: Place = [
        PLACE.latitude.0,
        PLACE.longitude.0,
        PLACE.ellipsoid.0,
        PLACE.mean_sea_level.0,
    ];
    for pair in common.windows(2) {
        assert_ne!(pair[0].1, pair[1].1, "{pair:?}");
    }
    for (second, noisy) in &common {
        assert_ne!(*noisy, place, "second {second}");
        assert_eq!(
            noisy[2] - noisy[3],
            place[2] - place[3],
            "both heights move alike: second {second}"
        );
    }
}

/// The 3704's survey shortened to its least, 600 s
/// (`:DOUGlas:DURation`, docs/firmware/structures.md), and started at
/// 30 s, over its position hold from the bench EEPROM's position; the
/// position it holds after, at 690 s.
const SURVEY: &str = "# a survey
expect scpi >\\x20 within 10
at 20
send :DOUGlas:DURation 600
at 30
send :GPS:POSition:SURVey:STATe ONCE
at 690
send :GPS:POSition?
at 700
stop
";

/// The `@@As` the firmware last sent, the position it holds: latitude,
/// longitude, milliarcseconds, and the height, centimeters, whose type
/// is mean sea level's (VP p. 54); and the position statuses the engine
/// sent from the second after the `@@At` 1 that followed it.
fn held(line: &[LineByte]) -> ([i32; 3], Vec<Place>) {
    let commands = messages(line, true);
    let held = commands
        .iter()
        .rfind(|message| &message.id == b"As")
        .expect("a position held");
    const MEAN_SEA_LEVEL: u8 = 1;
    assert_eq!(held.data[12], MEAN_SEA_LEVEL, "{held:?}");
    let place = std::array::from_fn(|field| {
        i32::from_be_bytes(
            held.data[4 * field..4 * field + 4]
                .try_into()
                .expect("a long"),
        )
    });
    let holding = commands
        .iter()
        .find(|message| message.at > held.at && &message.id == b"At" && message.data == [1])
        .expect("position hold commanded after it");
    let after = messages(line, false)
        .iter()
        .filter(|message| message.at > holding.at + SECOND && &message.id == b"Ea")
        .map(reported)
        .collect();
    (place, after)
}

/// Without noise the survey averages the place exactly; with it the
/// average moves, by about a sigma over the root of the fixes, and the
/// position hold after shows no noise, each `@@Ea` the position held.
#[test]
#[ignore = "700 s of board time, twice: minutes unoptimized; make emulator-slow runs it optimized"]
fn noise_moves_a_surveys_average_and_none_shows_in_position_hold() {
    let ((_, quiet), (transcript, noisy)) = std::thread::scope(|scope| {
        let quiet = scope.spawn(|| run(HP58503A, "noise-survey-0", SURVEY, "710", &[]));
        let noisy = run(HP58503A, "noise-survey-1", SURVEY, "710", &NOISE);
        (quiet.join().expect("the quiet run"), noisy)
    });
    let (quiet_held, _) = held(&quiet);
    assert_eq!(
        quiet_held,
        [PLACE.latitude.0, PLACE.longitude.0, PLACE.mean_sea_level.0]
    );
    let (noisy_held, after) = held(&noisy);
    assert_ne!(noisy_held, quiet_held, "{transcript}");
    // a milliarcsecond of latitude is about 3 cm on the ground
    const MOVED_AT_MOST: [i32; 3] = [100, 100, 300];
    for field in 0..3 {
        assert!(
            (noisy_held[field] - quiet_held[field]).abs() < MOVED_AT_MOST[field],
            "{noisy_held:?} against {quiet_held:?}"
        );
    }
    assert!(!after.is_empty());
    for place in &after {
        assert_eq!(
            [place[0], place[1], place[3]],
            noisy_held,
            "held: {place:?}"
        );
    }
}
