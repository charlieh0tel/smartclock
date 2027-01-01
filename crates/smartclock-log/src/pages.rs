//! Reading a long range a page at a time.
//!
//! An open read holds the WAL's checkpoints back, so a range written to
//! a slow consumer is read in short queries rather than one.

use jiff::Timestamp;

use crate::error::Error;
use crate::error::Result;
use crate::timestamp::Stored;

/// The most rows one page reads.
pub(crate) const PAGE: i64 = 4096;

/// The bounds of a range as the logs store times.
pub(crate) fn range(from: Timestamp, to: Timestamp) -> Result<(i64, i64)> {
    if from > to {
        return Err(Error::Request("the range ends before it starts".to_owned()));
    }
    let stored = |at: Timestamp| {
        Stored(at)
            .nanoseconds()
            .map_err(|_| Error::Request(format!("{at} is outside the times a log can hold")))
    };
    Ok((stored(from)?, stored(to)?))
}

/// The items of each page `next` reads, until an empty one or an error.
pub(crate) fn paged<T>(
    mut next: impl FnMut() -> Result<Vec<T>>,
) -> impl Iterator<Item = Result<T>> {
    let mut page = Vec::new().into_iter();
    let mut done = false;
    std::iter::from_fn(move || {
        if page.len() == 0 && !done {
            match next() {
                Ok(items) => {
                    done = items.is_empty();
                    page = items.into_iter();
                }
                Err(e) => {
                    done = true;
                    return Some(Err(e));
                }
            }
        }
        page.next().map(Ok)
    })
}
