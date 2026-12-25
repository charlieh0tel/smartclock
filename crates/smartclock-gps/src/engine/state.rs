//! An engine's state, to save and to start another engine from: the
//! crate's `serde` feature, off by default.
//!
//! [`Engine::state`] takes an Oncore's [`EngineState`], and
//! [`Engine::restore`] makes an engine of it that goes on as the one it
//! was taken of would have, given the same records and bytes:
//! [`furuno::state`](super::furuno::state) is the same for a GT-74.
//! What the state holds is private; the caller encodes it with any
//! `serde` format and decodes it again.
//!
//! An engine's identities are `'static`, and are not in its state: the
//! caller restoring one passes the same identity and [`Options`] as it
//! made the engine with, and the state holds enough of each to tell
//! when they are not.  A state is refused, as a [`StateError`] and
//! never as a later panic, if it is of another version, of another
//! engine, or is one no engine can be in.

use crate::engine::ALARM_LIMIT_LEAST;
use crate::engine::ALMANAC_STATUS;
use crate::engine::DEFERRED;
use crate::engine::Deferred;
use crate::engine::EIGHT;
use crate::engine::EIGHT_CHANNELS;
use crate::engine::Engine;
use crate::engine::KeptStatus;
use crate::engine::Options;
use crate::engine::ReceiverControl;
use crate::engine::SIX;
use crate::engine::STATUS_MOST;
use crate::engine::State;
use crate::engine::VISIBILITY;
use crate::engine::XDOP_TABLE;
use crate::engine::framer::Framer;
use crate::engine::identity::Identity;
use crate::engine::identity::LINE_END;
use crate::engine::identity::Model;
use crate::engine::saved::SavedConfiguration;
use crate::engine::store::HEIGHTS;
use crate::engine::store::latitude_takes;
use crate::engine::store::longitude_takes;
use crate::time::GpsSeconds;
use core::fmt;
use core::fmt::Display;
use core::fmt::Formatter;
use gps_types::codec::Direction;
use motorola_oncore::message::CJ_RECEIVER_ID;
use motorola_oncore::message::data_length;
use serde::Deserialize;
use serde::Serialize;
use thiserror::Error;

/// The version of the engines' saved states, an Oncore's and a GT-74's,
/// which each state carries.
///
/// Bump it for any change to what a state holds: a field added, taken
/// out, moved or of another type, and as well a change of what a field
/// means, as a count from another origin, though its type stays.  A
/// state of any other version is refused ([`StateError::Version`]):
/// there is no migration, as a saved state is a cache, made again from
/// a run.  A test encodes a populated state of each engine and checks
/// it against the encoding kept for this version, so a change of shape
/// without a bump fails it; one of meaning it cannot see.
pub const STATE_VERSION: u32 = 1;

/// The bytes of an Oncore's receiver ID: what `@@Cj` answers with.
const RECEIVER_ID: usize = match data_length(CJ_RECEIVER_ID, Direction::FromReceiver) {
    Some(length) => length,
    None => panic!("@@Cj has a length"),
};

/// Why a saved state cannot be restored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum StateError {
    /// It is of another version of the state.
    #[error("a saved engine state of version {found}, not {STATE_VERSION}")]
    Version {
        /// Its version.
        found: u32,
    },
    /// It was taken of an engine made otherwise than the one asked for.
    #[error("a saved engine state of another engine: its {0} differs")]
    Engine(Mismatch),
    /// No engine can be in it.
    #[error("a saved engine state no engine can be in: its {0}")]
    Invalid(Part),
}

/// What differs between the engine a state was taken of and the one
/// asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Mismatch {
    /// The identity it was made with.
    Identity,
    /// The identity it is to become at its first `@@Ea`
    /// ([`Options::eight_on_ea`]).
    EightOnEa,
    /// The rest of its options.
    Options,
}

impl Display for Mismatch {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Identity => "identity",
            Self::EightOnEa => "eight-channel identity",
            Self::Options => "options",
        })
    }
}

/// The part of a state no engine can be in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Part {
    /// Which identity it is now.
    CurrentIdentity,
    /// Its channels.
    Channels,
    /// A command or sentence part received.
    Framer,
    /// The position status it keeps.
    KeptStatus,
    /// The answers waiting.
    Deferred,
    /// Its settings' values.
    Settings,
    /// Time RAIM's setup.
    TimeRaim,
    /// The position given.
    Position,
    /// The sentences' intervals.
    Intervals,
    /// The local zone time.
    Zone,
}

impl Display for Part {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::CurrentIdentity => "current identity",
            Self::Channels => "channels",
            Self::Framer => "partial frame",
            Self::KeptStatus => "kept position status",
            Self::Deferred => "answers waiting",
            Self::Settings => "settings",
            Self::TimeRaim => "Time RAIM setup",
            Self::Position => "position",
            Self::Intervals => "sentence intervals",
            Self::Zone => "local zone time",
        })
    }
}

/// `Err` of `part` unless `consistent`.
pub(super) const fn check(consistent: bool, part: Part) -> Result<(), StateError> {
    if consistent {
        Ok(())
    } else {
        Err(StateError::Invalid(part))
    }
}

/// `Err` of `version` unless it is [`STATE_VERSION`].
pub(super) const fn check_version(version: u32) -> Result<(), StateError> {
    if version == STATE_VERSION {
        Ok(())
    } else {
        Err(StateError::Version { found: version })
    }
}

/// What a state holds of an Oncore's identity, to tell another by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Fingerprint {
    /// The kind.
    model: Model,
    /// Whether it answers `@@Gj`.
    leap_details: bool,
    /// Its receiver ID, as `@@Cj` sends it.
    #[serde(with = "crate::byte_array")]
    receiver_id: [u8; RECEIVER_ID],
}

impl Fingerprint {
    fn of(identity: &Identity) -> Self {
        let mut receiver_id = [0; RECEIVER_ID];
        let mut at = 0;
        for line in identity.lines() {
            for part in [LINE_END, line.as_bytes()] {
                receiver_id[at..at + part.len()].copy_from_slice(part);
                at += part.len();
            }
        }
        Self {
            model: identity.model(),
            leap_details: identity.leap_details(),
            receiver_id,
        }
    }
}

/// Which of its two identities an engine is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Current {
    /// The one it was made with.
    Made,
    /// The one [`Options::eight_on_ea`] made of it.
    EightOnEa,
}

/// An Oncore's state.  See the [module](self).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineState {
    /// [`STATE_VERSION`] when it was taken.
    version: u32,
    /// The identity it was made with.
    made: Fingerprint,
    /// [`Options::eight_on_ea`].
    eight_on_ea: Option<Fingerprint>,
    /// [`Options::deaf`].
    deaf: bool,
    /// [`Options::saved`].
    saved: Option<SavedConfiguration>,
    /// [`Options::receiver`].
    receiver: ReceiverControl,
    /// Which identity it is now.
    current: Current,
    /// The rest, as [`Engine`]'s fields of the same names.
    channels: usize,
    framer: Framer,
    state: State,
    count: u32,
    clock: GpsSeconds,
    counting: GpsSeconds,
    heard: Option<GpsSeconds>,
    offset: Option<u8>,
    #[serde(with = "crate::byte_array::option")]
    visibility: Option<[u8; VISIBILITY]>,
    #[serde(with = "crate::byte_array::option")]
    alert: Option<[u8; VISIBILITY]>,
    #[serde(with = "crate::byte_array::option")]
    xdops: Option<[u8; XDOP_TABLE]>,
    almanac: Option<[u8; 2 * ALMANAC_STATUS]>,
    last_status: Option<KeptStatus>,
    deferred: [Option<Deferred>; DEFERRED],
}

impl Engine {
    /// Its state, to make another engine of with [`Engine::restore`].
    #[must_use]
    pub fn state(&self) -> EngineState {
        let Self {
            identity: _,
            made,
            options:
                Options {
                    eight_on_ea,
                    deaf,
                    saved,
                    receiver,
                },
            channels,
            framer,
            state,
            count,
            clock,
            counting,
            heard,
            offset,
            visibility,
            alert,
            xdops,
            almanac,
            last_status,
            deferred,
        } = self;
        EngineState {
            version: STATE_VERSION,
            made: Fingerprint::of(made),
            eight_on_ea: eight_on_ea.map(Fingerprint::of),
            deaf: *deaf,
            saved: *saved,
            receiver: *receiver,
            current: if *channels == made.model().channels() {
                Current::Made
            } else {
                Current::EightOnEa
            },
            channels: *channels,
            framer: framer.clone(),
            state: *state,
            count: *count,
            clock: *clock,
            counting: *counting,
            heard: *heard,
            offset: *offset,
            visibility: *visibility,
            alert: *alert,
            xdops: *xdops,
            almanac: *almanac,
            last_status: *last_status,
            deferred: *deferred,
        }
    }

    /// The engine `from` was taken of, made again with the identity and
    /// the options it was made with by [`Engine::new`].
    ///
    /// # Errors
    ///
    /// A [`StateError`] if `from` is of another [`STATE_VERSION`], if it
    /// was taken of an engine made with another identity, another
    /// [`Options::eight_on_ea`] or other options, or if no engine can
    /// be in it.
    pub fn restore(
        identity: &'static Identity,
        options: Options,
        from: &EngineState,
    ) -> Result<Self, StateError> {
        let EngineState {
            version,
            made,
            eight_on_ea,
            deaf,
            saved,
            receiver,
            current,
            channels,
            framer,
            state,
            count,
            clock,
            counting,
            heard,
            offset,
            visibility,
            alert,
            xdops,
            almanac,
            last_status,
            deferred,
        } = from;
        check_version(*version)?;
        if *made != Fingerprint::of(identity) {
            return Err(StateError::Engine(Mismatch::Identity));
        }
        if *eight_on_ea != options.eight_on_ea.map(Fingerprint::of) {
            return Err(StateError::Engine(Mismatch::EightOnEa));
        }
        let taken = Options {
            eight_on_ea: options.eight_on_ea,
            deaf: *deaf,
            saved: *saved,
            receiver: *receiver,
        };
        if taken != options {
            return Err(StateError::Engine(Mismatch::Options));
        }
        let made_channels = identity.model().channels();
        let (now, now_channels) = match (current, options.eight_on_ea) {
            (Current::Made, _) => (identity, made_channels),
            (Current::EightOnEa, Some(turned)) if made_channels < EIGHT_CHANNELS => {
                (turned, EIGHT_CHANNELS)
            }
            (Current::EightOnEa, _) => return Err(StateError::Invalid(Part::CurrentIdentity)),
        };
        check(*channels == now_channels, Part::Channels)?;
        check(framer.consistent(), Part::Framer)?;
        check(
            last_status.is_none_or(|kept| kept.length == STATUS_MOST),
            Part::KeptStatus,
        )?;
        check(deferred_consistent(deferred, *channels), Part::Deferred)?;
        check(state.store.consistent(), Part::Settings)?;
        check(state.traim.alarm_limit >= ALARM_LIMIT_LEAST, Part::TimeRaim)?;
        check(
            latitude_takes(state.initial.latitude.0)
                && longitude_takes(state.initial.longitude.0)
                && HEIGHTS.contains(&state.initial.height.height.0),
            Part::Position,
        )?;
        Ok(Self {
            identity: now,
            made: identity,
            options,
            channels: *channels,
            framer: framer.clone(),
            state: *state,
            count: *count,
            clock: *clock,
            counting: *counting,
            heard: *heard,
            offset: *offset,
            visibility: *visibility,
            alert: *alert,
            xdops: *xdops,
            almanac: *almanac,
            last_status: *last_status,
            deferred: *deferred,
        })
    }
}

/// A `MessageId` for `serde`, as its two bytes.  A field takes it by
/// `#[serde(with = "...")]`.
pub(super) mod message_id {
    use motorola_oncore::framing::MessageId;
    use serde::Deserialize;
    use serde::Deserializer;
    use serde::Serialize;
    use serde::Serializer;

    pub(in crate::engine) fn serialize<S: Serializer>(
        id: &MessageId,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        id.bytes().serialize(serializer)
    }

    pub(in crate::engine) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<MessageId, D::Error> {
        Deserialize::deserialize(deserializer).map(MessageId::new)
    }
}

/// Whether the answers waiting are as an engine of `channels` keeps
/// them: oldest first with no gap, each a self-test's of a family it has.
fn deferred_consistent(deferred: &[Option<Deferred>; DEFERRED], channels: usize) -> bool {
    let waiting = deferred.iter().take_while(|slot| slot.is_some()).count();
    deferred[waiting..].iter().all(Option::is_none)
        && deferred.iter().flatten().all(|answer| {
            [&SIX, &EIGHT]
                .into_iter()
                .any(|family| answer.id == family.self_test && family.channels <= channels)
        })
}

#[cfg(test)]
pub(super) mod tests;
