//! The message table of motorola-oncore, which the engine frames by,
//! against the images' own tables and the table of the messages' fields.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use gps_types::codec::Direction;
use motorola_oncore::framing::HEADER;
use motorola_oncore::framing::TRAILER;
use motorola_oncore::message::MESSAGES;
use motorola_oncore::message::SZ_POWER_ON_FAILURE;

/// Both directions.
const DIRECTIONS: [Direction; 2] = [Direction::ToReceiver, Direction::FromReceiver];

/// The Oncore images' message tables, from the crate's directory.
const TABLES: &str = "../../docs/firmware/oncore";

/// The length the images' tables give `@@Sz`, where both manuals
/// give 8.
const SZ_TABLE_LENGTH: usize = 7;

/// The table of the messages' fields, from the crate's directory:
/// tab-separated, a header line, then a row for each field with its
/// message, direction, name, offset, length, count, stride and
/// bits, in that order, before columns the crate does not check
/// (`tools/firmware/gps_fields.py`).
const FIELDS: &str = "../../docs/firmware/gps-fields.tsv";
/// The manual column of the Z3815A's sentences' rows: Furuno's
/// GT-8031 specification.
const NMEA_MANUAL: &str = "GT";

/// A message and direction of the field table: the ID and the
/// direction's name.
type FieldKey = (String, String);

/// The masks of the rows at each span, (start, end), of a message.
type SpanMasks = BTreeMap<(usize, usize), Vec<u8>>;

/// The bits cell of a row that is all of its bytes.
const ALL_BITS: &str = "-";

/// The bits of its bytes a row is, as a mask, from its bits cell:
/// [`ALL_BITS`], one bit's number, or a run's highest and lowest.
fn bits_mask(cell: &str) -> u8 {
    if cell == ALL_BITS {
        return u8::MAX;
    }
    let bit = |cell: &str| -> u32 { cell.parse().expect("a bit") };
    let (high, low) = cell
        .split_once('-')
        .map_or((bit(cell), bit(cell)), |(high, low)| (bit(high), bit(low)));
    assert!(low <= high && high < u8::BITS, "bits {cell}");
    (low..=high).fold(0, |mask, bit| mask | 1 << bit)
}

/// A field row's direction column.
fn direction_name(direction: Direction) -> &'static str {
    match direction {
        Direction::ToReceiver => "command",
        Direction::FromReceiver => "response",
    }
}

/// The bytes of each message's fields in each direction, as
/// (start, end) by (ID, direction name), from [`FIELDS`].  Rows
/// may share bytes only as bits of them, and must then give each
/// bit once between them: they come back as the one span.
fn field_spans() -> BTreeMap<FieldKey, Vec<(usize, usize)>> {
    let text = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(FIELDS))
        .expect("the field table");
    let mut masks: BTreeMap<FieldKey, SpanMasks> = BTreeMap::new();
    for line in text.lines().skip(1) {
        let cells: Vec<&str> = line.split('\t').collect();
        let [
            id,
            direction,
            _,
            offset,
            length,
            count,
            stride,
            bits,
            manual,
            ..,
        ] = cells.as_slice()
        else {
            panic!("a short row: {line}");
        };
        // The Z3815A's sentences, by field, are the Furuno model's
        // (`engine::furuno`'s tests).
        if *manual == NMEA_MANUAL {
            continue;
        }
        let number = |cell: &str| -> usize { cell.parse().expect("a number") };
        let (offset, length, count) = (number(offset), number(length), number(count));
        let stride = if count == 1 { length } else { number(stride) };
        let fields = masks
            .entry(((*id).to_string(), (*direction).to_string()))
            .or_default();
        for index in 0..count {
            let start = offset + index * stride;
            fields
                .entry((start, start + length))
                .or_default()
                .push(bits_mask(bits));
        }
    }
    masks
        .into_iter()
        .map(|(key, fields)| {
            for (span, masks) in &fields {
                let given = masks.iter().fold(0, |given: u8, mask| {
                    assert_eq!(given & mask, 0, "{key:?} {span:?}: a bit twice");
                    given | mask
                });
                assert_eq!(given, u8::MAX, "{key:?} {span:?}: a bit missing");
            }
            (key, fields.into_keys().collect())
        })
        .collect()
}

/// Each ID's lengths in the images' tables, by image, from
/// `docs/firmware/oncore/<image>.txt`: lines of
/// `message <index> <ID> kind <kind> length <length> ...`.
fn table_lengths() -> BTreeMap<String, BTreeSet<usize>> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join(TABLES);
    let mut lengths: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    let tables = fs::read_dir(&directory)
        .expect("the tables' directory")
        .map(|entry| entry.expect("a directory entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "txt"));
    for table in tables {
        let text = fs::read_to_string(&table).expect("a table");
        for line in text.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            if let ["message", _, id, "kind", _, "length", length, ..] = words.as_slice() {
                lengths
                    .entry((*id).to_string())
                    .or_default()
                    .insert(length.parse().expect("a length"));
            }
        }
    }
    lengths
}

/// The table holds the IDs of the images' message tables and no
/// other, and each response is the length the tables frame it at: all
/// images agree on each, a message they give no length has no
/// response, and `@@Sz` is the one they frame short of the manuals'.
#[test]
fn the_table_matches_the_images_tables() {
    let tables = table_lengths();
    let ours: BTreeSet<String> = MESSAGES
        .iter()
        .map(|row| String::from_utf8_lossy(&row.id.bytes()).into())
        .collect();
    let theirs: BTreeSet<String> = tables.keys().cloned().collect();
    assert_eq!(ours, theirs);
    for row in MESSAGES {
        let name: String = String::from_utf8_lossy(&row.id.bytes()).into();
        let framed: Vec<usize> = tables[&name].iter().copied().collect();
        let expected = if row.id == SZ_POWER_ON_FAILURE {
            assert_eq!(row.response, Some(SZ_TABLE_LENGTH + 1));
            SZ_TABLE_LENGTH
        } else {
            row.response.unwrap_or(0)
        };
        assert_eq!(framed, [expected], "{}", row.id);
    }
}

/// The field table's rows tile each message's data in each
/// direction, every byte from the header to the trailer once, a
/// message with no data having no row, and it has rows for no
/// message or direction the table of lengths lacks.
#[test]
fn the_field_table_tiles_every_message() {
    let mut spans = field_spans();
    for row in MESSAGES {
        let name: String = String::from_utf8_lossy(&row.id.bytes()).into();
        for direction in DIRECTIONS {
            let key = (name.clone(), direction_name(direction).to_string());
            let mut fields = spans.remove(&key).unwrap_or_default();
            fields.sort_unstable();
            let Some(length) = row.length(direction) else {
                assert!(fields.is_empty(), "{} {}", row.id, key.1);
                continue;
            };
            let end = fields.iter().fold(HEADER, |at, &(start, end)| {
                assert_eq!(start, at, "{} {}", row.id, key.1);
                end
            });
            assert_eq!(end + TRAILER, length, "{} {}", row.id, key.1);
        }
    }
    assert!(spans.is_empty(), "{:?}", spans.keys());
}
