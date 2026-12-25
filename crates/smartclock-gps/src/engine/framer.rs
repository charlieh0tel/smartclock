//! Commands found in the bytes a receiver sends.
//!
//! An engine does not resynchronize as the receiver's firmware does,
//! which [`Deframer`](motorola_oncore::framing::Deframer) follows: what
//! does not turn out to be a command is dropped a byte at a time, and a command
//! is looked for from each byte after, so a whole command straight
//! after the start of a broken one is still taken, and so is each
//! whole command within the length the broken one's ID gives, with
//! the bytes after it kept.

use motorola_oncore::framing::HEADER;
use motorola_oncore::framing::MessageId;
use motorola_oncore::framing::OVERHEAD;
use motorola_oncore::framing::TRAILER;
use motorola_oncore::framing::checksum;
use motorola_oncore::message::MAX_COMMAND;
use motorola_oncore::message::command_length;
#[cfg(feature = "serde")]
use serde::Deserialize;
#[cfg(feature = "serde")]
use serde::Serialize;

/// What starts a frame.
const START: [u8; 2] = *b"@@";
/// What ends one.
const END: [u8; 2] = *b"\r\n";

/// One command: its ID and its data.
#[derive(Debug, Clone, Copy)]
pub(super) struct Command {
    /// The ID.
    pub(super) id: MessageId,
    /// The first `length` are the data.
    data: [u8; MAX_COMMAND - OVERHEAD],
    /// How many they are.
    length: usize,
}

impl Command {
    pub(super) fn data(&self) -> &[u8] {
        &self.data[..self.length]
    }
}

/// What a framer's pending bytes hold.
enum Examined {
    /// The start of a command.
    Incomplete,
    /// A command, and its length.
    Complete(Command, usize),
    /// Not a command from their first byte.
    Bad,
}

/// Finds commands in a stream of bytes.
#[derive(Debug)]
#[cfg_attr(
    feature = "serde",
    derive(Clone, PartialEq, Eq, Serialize, Deserialize)
)]
pub(super) struct Framer {
    /// The first `filled` are the bytes not yet taken: a command not
    /// yet whole, from its `@`, or, after a broken one, the bytes that
    /// may still hold commands.
    #[cfg_attr(feature = "serde", serde(with = "crate::byte_array"))]
    pending: [u8; MAX_COMMAND],
    /// How many they are.
    filled: usize,
}

impl Framer {
    pub(super) const fn new() -> Self {
        Self {
            pending: [0; MAX_COMMAND],
            filled: 0,
        }
    }

    /// Whether it holds no more bytes than it has room for, as a framer
    /// restored from a saved state must.
    #[cfg(feature = "serde")]
    pub(super) const fn consistent(&self) -> bool {
        self.filled <= self.pending.len()
    }

    /// One holding more bytes than it has room for.
    #[cfg(all(test, feature = "serde"))]
    pub(super) const fn overfull() -> Self {
        Self {
            pending: [0; MAX_COMMAND],
            filled: MAX_COMMAND + 1,
        }
    }

    /// Takes a byte.  The commands it ends are then the framer's, as an
    /// [`Iterator`], to be taken before the next byte.
    pub(super) fn push(&mut self, byte: u8) {
        if self.filled == self.pending.len() {
            self.drop_first();
        }
        self.pending[self.filled] = byte;
        self.filled += 1;
    }

    fn drop_first(&mut self) {
        self.pending.copy_within(1..self.filled, 0);
        self.filled -= 1;
    }

    fn examine(&self) -> Examined {
        let pending = &self.pending[..self.filled];
        if !pending
            .iter()
            .zip(START)
            .all(|(byte, start)| *byte == start)
        {
            return Examined::Bad;
        }
        let Some(&[first, second]) = pending.get(START.len()..HEADER) else {
            return Examined::Incomplete;
        };
        let id = MessageId::new([first, second]);
        let Some(length) = command_length(id).filter(|length| *length >= OVERHEAD) else {
            return Examined::Bad;
        };
        if pending.len() < length {
            return Examined::Incomplete;
        }
        let body = &pending[HEADER..length - TRAILER];
        if pending[length - TRAILER] != checksum(id, body)
            || pending[length - END.len()..length] != END
        {
            return Examined::Bad;
        }
        let mut data = [0; MAX_COMMAND - OVERHEAD];
        data[..body.len()].copy_from_slice(body);
        Examined::Complete(
            Command {
                id,
                data,
                length: body.len(),
            },
            length,
        )
    }
}

impl Iterator for Framer {
    type Item = Command;

    /// The next command in the bytes taken, if any.
    fn next(&mut self) -> Option<Command> {
        loop {
            match self.examine() {
                Examined::Incomplete => return None,
                Examined::Complete(command, length) => {
                    self.pending.copy_within(length..self.filled, 0);
                    self.filled -= length;
                    return Some(command);
                }
                Examined::Bad => self.drop_first(),
            }
        }
    }
}
