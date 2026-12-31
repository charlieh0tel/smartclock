//! The models' snapshots for the mc683xx board's (`mc683xx_cpu32::state::Save`):
//! each model's state in mc683xx-cpu32's snapshot encoding, under one format
//! version for smartclock's models.  What a snapshot leaves out is a
//! run's choice, not state: whether a model reports its indicators, and
//! the lines' far ends.

#[cfg(test)]
use mc683xx_board::peripheral::Peripheral;
use mc683xx_board::time::Span;
use mc683xx_board::time::Time;
use mc683xx_cpu32::state::StateError;
use mc683xx_cpu32::state::decode;
use mc683xx_cpu32::state::encode;
use serde::Serialize;
use serde::de::DeserializeOwned;
#[cfg(test)]
use sha2::Digest;
#[cfg(test)]
use sha2::Sha256;
use std::fmt::Debug;

/// The format of smartclock's models' snapshots.  A change to what a
/// model saves, its shape or its meaning, changes it, and appends the
/// model's entry to `SHAPES`.
pub(crate) const VERSION: u32 = 4;

/// `state` as a snapshot.
pub(crate) fn save<T: Serialize>(state: &T) -> Vec<u8> {
    encode(VERSION, state)
}

/// The state `snapshot` holds.
pub(crate) fn load<T: DeserializeOwned>(snapshot: &[u8]) -> Result<T, StateError> {
    decode(VERSION, snapshot)
}

/// Board time's whole seconds: no run passes them.
pub(crate) const RUN_SECONDS: u64 = Time::MAX.picos() / Span::from_secs(1).picos();

/// How many times its nominal rate a clock may run before a count of
/// its periods is no run's: a sanity margin, not a part's limit.
pub(crate) const RATE_MARGIN: u64 = 2;

/// The most periods of a clock of nominal `hz` a run holds: a count a
/// snapshot holds past them is no run's.  Every model's arithmetic on
/// such counts stays far inside its integers below it.
pub(crate) const fn most_periods(hz: u64) -> u64 {
    hz.saturating_mul(RATE_MARGIN)
        .saturating_mul(RUN_SECONDS + 1)
}

/// `value`, a snapshot's `what`, unless it is past `most`.
pub(crate) fn at_most<T: PartialOrd + Debug>(
    value: T,
    most: T,
    what: &str,
) -> Result<T, StateError> {
    if value <= most {
        Ok(value)
    } else {
        Err(StateError::invalid(format!(
            "{what} {value:?}, past {most:?}"
        )))
    }
}

/// Each model's snapshot's shape from a version on, oldest first: the
/// model, the version, and the SHA-256 of its fixed state's snapshot
/// after the version (`check_shape`).  Entries are only appended, their
/// versions never going down: a model's later entry has a version past
/// its own entries before it, so a change of shape cannot keep
/// `VERSION`, which is the last's, and one version may change several.
#[cfg(test)]
const SHAPES: &[(&str, u32, &str)] = &[
    (
        "clocked-efc-monitor",
        1,
        "9eef72e369bbc71620e63a8139d7734275a1047289dd4babc005fa639b634849",
    ),
    (
        "efc-monitor",
        1,
        "e2ae25ab129fbaf23f65e8fa45a6e89f73b093e3db27811640c9a704c0b75ad2",
    ),
    (
        "efc-shift-register",
        1,
        "1a2f04ad040aec37f2f29702d06246b60d1a20f2de745851a71ab44423b525f0",
    ),
    (
        "efc-strobe",
        1,
        "ba3327ea7e5267137cfa487efbf342bf75f042fb9214f3c73c960487d9f2517a",
    ),
    (
        "furuno-gt74",
        1,
        "6703f47b70af75183161b9c26a9cea30e5931e5ed2e37014976d3bac8dad496f",
    ),
    (
        "hp58503a-front-panel",
        1,
        "000718ea4b88c28ec4750159b90b8b33f6effca66fbbd2ccf87fee50459d4675",
    ),
    (
        "led-bank",
        1,
        "caf9f95b57c7ecb82b6f66036af528db264a89b746cd976725c0fbf3d05cd9f4",
    ),
    (
        "ocxo",
        1,
        "d7fcd827ba0908e02f4302ac69786cac842f734f51b3467102472de4f42d7c64",
    ),
    (
        "oncore",
        1,
        "3a6044176db98261fd466417d60d131ab8ed9d0e52030c83a32cd2427a338fb1",
    ),
    (
        "pps-buffers",
        1,
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
    ),
    (
        "smartclock-interpolator",
        1,
        "37730cfc40acbf950593cbdb5ef1f3b3c3f90a3cdbfbc8d86ee132f4e363e02d",
    ),
    (
        "supply-monitor",
        1,
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
    ),
    (
        "temperature-sensor",
        1,
        "c461c32b88d734be286476edea4dd967e7252131268cf13c9a029f5876e7edf4",
    ),
    (
        "timeref-selector",
        1,
        "a143e7ffd81147f136f921fef88760c46c7a05f15b81995f9c5cfed2a737a3f1",
    ),
    (
        "xc3042 z3805a",
        1,
        "d985d3eb48d9babf8c2cb9c05651dc1092841e77475fa20899149853ef338f34",
    ),
    (
        "xc3042 z3817a",
        1,
        "11d2aa46ae1128cd9e2bf0d6dd69de49dc0371dec2adbec49a59199de54f3dd2",
    ),
    (
        "hp58503a-front-panel",
        2,
        "3ac46efb820d3b799f25ce5f5355b617b928be0fa19599ffbc8c9774adaa662e",
    ),
    (
        "xc3042 z3805a",
        2,
        "1c5db3a8aa7991cf819e0ed41d30770f6000f2100883561b1780c03a613e5f3f",
    ),
    (
        "xc3042 z3817a",
        2,
        "4aedc1dbbb07f6f4f23198a5f7e32293fc6cdbdd0de15ff05d0850268cabdb0e",
    ),
    (
        "efc-strobe",
        2,
        "47dc540c94ceb704a23875c11273e16bb0b8a87aed84de911f2133568115f254",
    ),
    (
        "xc3042 z3817a",
        3,
        "9a476e675a14b69ee94f63f164759a278db02373d6b8cc8449616832d1e9656e",
    ),
    (
        "hp58503a-front-panel",
        3,
        "1cacaf0485715d914941d8211e1a315571a88bd43a9037e9740c05fe07297f63",
    ),
    (
        "oncore",
        4,
        "2bec6e74b461386a58cf1a37460d7e2b6a2ae50e5b1968af548d751fc95bfb5b",
    ),
    (
        "hp58503a-front-panel",
        4,
        "ce87b3e4c375ba8c3a9f1a453cefe820472859122fd0b33a21a9ebee74245433",
    ),
    (
        "furuno-gt74",
        4,
        "254fdbd5db22cddb8944a3c9abfc72ca4afb20c559572ee3c43f3aedfecc5032",
    ),
];

/// `saved`, the snapshot of `model`'s fixed state, as `SHAPES` last
/// records its shape.
#[cfg(test)]
pub(crate) fn check_shape(model: &str, saved: &[u8]) {
    let (version, body) = saved
        .split_first_chunk::<{ size_of::<u32>() }>()
        .expect("a version");
    assert_eq!(u32::from_le_bytes(*version), VERSION, "{model}");
    let digest: String = Sha256::digest(body)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let recorded = SHAPES
        .iter()
        .rev()
        .find(|(name, _, _)| *name == model)
        .map(|(_, _, digest)| *digest);
    assert_eq!(
        recorded,
        Some(digest.as_str()),
        "{model}'s snapshot has a new shape: bump snapshot::VERSION and append \
         (\"{model}\", VERSION, \"{digest}\") to SHAPES"
    );
}

/// `part` refuses every truncation of `saved`, its snapshot, and the
/// snapshot with a byte after it, and takes each with a byte altered
/// without a panic: a refusal leaves it as it was, and one it takes
/// runs on through `run_on` without a panic.
#[cfg(test)]
pub(crate) fn check_refusals(
    part: &mut dyn Peripheral,
    saved: &[u8],
    run_on: &dyn Fn(&mut dyn Peripheral),
) {
    let before = part.save().expect("saved");
    let unchanged = |part: &dyn Peripheral, what: &str| {
        assert_eq!(part.save().expect("saved"), before, "{what}");
    };
    for length in 0..saved.len() {
        assert!(part.restore(&saved[..length]).is_err(), "{length} bytes");
        unchanged(part, "truncated");
    }
    let longer = [saved, &[0]].concat();
    assert!(part.restore(&longer).is_err(), "a byte past the end");
    unchanged(part, "a byte past the end");
    for index in 0..saved.len() {
        for change in [0x01, 0x80, 0xff] {
            let mut altered = saved.to_vec();
            altered[index] ^= change;
            if part.restore(&altered).is_err() {
                unchanged(part, &format!("byte {index} ^ {change:#x}"));
            } else {
                run_on(part);
                part.restore(&before).expect("restored");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SHAPES;
    use super::VERSION;

    /// A model's later entry comes after every version before it, and
    /// the last is the version now.
    #[test]
    fn each_new_shape_has_a_new_version() {
        for (index, (model, version, _)) in SHAPES.iter().enumerate() {
            let before = &SHAPES[..index];
            let newest = before.iter().map(|(_, version, _)| *version).max();
            assert!(newest.is_none_or(|newest| *version >= newest), "{model}");
            let own = before
                .iter()
                .filter(|(earlier, _, _)| earlier == model)
                .map(|(_, version, _)| *version)
                .max();
            assert!(own.is_none_or(|own| *version > own), "{model}");
        }
        assert_eq!(SHAPES.last().map(|(_, version, _)| *version), Some(VERSION));
    }
}
