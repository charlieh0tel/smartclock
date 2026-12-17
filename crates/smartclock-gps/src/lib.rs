//! The wire formats a `SmartClock`'s GPS engine speaks, for tools that
//! talk to one or stand in for one.
//!
//! A `SmartClock` receiver holds a GPS engine on an internal serial link.
//! Most hold a Motorola Oncore, on its binary `@@` messages ([`oncore`]);
//! the Z3815A holds a Furuno, on NMEA sentences with Furuno's `$PFEC`
//! ones among them ([`nmea`]).  `docs/firmware/gps.md` describes both
//! links from the firmware's side.
//!
//! This crate covers only what the receivers' firmware sends and decodes.
//! It is not a general library for either engine.  So far it has:
//!
//! - the framing: IDs, lengths, checksums, an encoder and a streaming
//!   deframer for each format;
//! - what an engine knows in one second, whichever engine it is: a
//!   [`record`], in the integer [`units`] the messages carry, with GPS
//!   [`time`], UTC and the calendar;
//! - where each second's record comes from: a [`source`], whether a
//!   made-up sky, a recording or a receiver on the bench;
//! - what turns a record into an engine's messages: an [`engine`], a
//!   model that stands in for a VP or a UT Plus, and
//!   [`engine::furuno`], one that stands in for the Z3815A's GT-74, each
//!   taking the receiver's commands and a record each second, and
//!   saying what those commands set it to.
//!
//! A format no `SmartClock` speaks is not here but in a crate beside
//! this one, on these types: `smartclock-gps-ublox` makes records of a
//! u-blox receiver's UBX output.
//!
//! It is `no_std` and does not allocate: an encoder writes into the
//! caller's buffer, a deframer owns a buffer of fixed size and lends
//! each frame out of it, and a record is of fixed size, built in a
//! `static` and filled in place by a source that is itself built in
//! one.
//!
//! Its `serde` feature, off by default, saves an engine's state and
//! starts another engine from it: `engine::state` for an Oncore,
//! `engine::furuno::state` for a GT-74.  The feature brings in `serde`
//! without its default features, for its derive alone, so the crate
//! stays `no_std` and does not allocate; without the feature neither
//! the dependency nor any of that code is built.

#![no_std]

#[cfg(test)]
extern crate std;

use thiserror::Error;

#[cfg(feature = "serde")]
mod byte_array;
pub mod engine;
pub mod framing;
pub mod nmea;
pub mod oncore;
pub mod record;
pub mod source;
pub mod time;
pub mod units;

/// Which way a message travels on the engine's serial link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// From the receiver to its engine: a command.
    ToEngine,
    /// From the engine to the receiver: a response, solicited or not.
    FromEngine,
}

/// An encoder's output buffer is shorter than the frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("a frame of {needed} bytes does not fit in {room}")]
pub struct NoRoom {
    /// The frame's length.
    pub needed: usize,
    /// The buffer's.
    pub room: usize,
}
