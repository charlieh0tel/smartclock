//! What each tier measured, once per reading.

use jiff::Timestamp;
use rusqlite::Row;
use rusqlite::types::FromSql;
use rusqlite::types::FromSqlError;
use rusqlite::types::FromSqlResult;
use rusqlite::types::ValueRef;
use serde::Serialize;
use smartclock::snapshot::Tier;

use super::Log;
use super::MEASURED;
use crate::error::Result;
use crate::pages::PAGE;
use crate::pages::paged;
use crate::pages::range;
use crate::schema::EXPORTED;

/// One pass of one tier.
#[derive(Debug, Clone, PartialEq)]
pub struct Measurement {
    /// When the tier read it, in nanoseconds since the Unix epoch.
    pub at: i64,
    /// Which tier.
    pub tier: Tier,
    /// The tier's [`EXPORTED`] columns that hold a value, in that order.
    pub values: Vec<(&'static str, Value)>,
}

/// A column's value, as stored.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Value {
    /// An `INTEGER` column's.
    Integer(i64),
    /// A `REAL` column's.
    Real(f64),
    /// A `TEXT` column's.
    Text(String),
}

impl FromSql for Value {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        match value {
            ValueRef::Integer(value) => Ok(Self::Integer(value)),
            ValueRef::Real(value) => Ok(Self::Real(value)),
            ValueRef::Text(_) => value.as_str().map(|text| Self::Text(text.to_owned())),
            ValueRef::Null | ValueRef::Blob(_) => Err(FromSqlError::InvalidType),
        }
    }
}

/// The columns before each tier's flag and then [`EXPORTED`]: `at`, `id`.
const LEADING: usize = 2;

/// The query [`Log::measurements`] runs for each page.
///
/// A tier measured in the row whose `at` is its own time; every other
/// row restates it.  In a row from before the tier timestamps only the
/// fast tier's reading has a known time ([`MEASURED`]).
fn page_sql() -> String {
    let columns = EXPORTED.map(|(column, _, _)| column).join(", ");
    format!(
        "SELECT at, id, {MEASURED}, medium_at IS at, slow_at IS at, {columns}
         FROM snapshot
         WHERE receiver_id = ?1 AND (at, id) > (?2, ?3) AND at < ?4
           AND ({MEASURED} OR medium_at = at OR slow_at = at)
         ORDER BY at, id LIMIT ?5"
    )
}

/// What each tier measured in one row.
fn measured_in(row: &Row<'_>) -> rusqlite::Result<Vec<Measurement>> {
    let at = row.get(0)?;
    let mut found = Vec::new();
    for (index, tier) in Tier::ALL.into_iter().enumerate() {
        if !row
            .get::<_, Option<bool>>(LEADING + index)?
            .unwrap_or(false)
        {
            continue;
        }
        let mut values = Vec::new();
        for (index, (column, read_by, _)) in EXPORTED.into_iter().enumerate() {
            if read_by == tier
                && let Some(value) = row.get(LEADING + Tier::ALL.len() + index)?
            {
                values.push((column, value));
            }
        }
        found.push(Measurement { at, tier, values });
    }
    Ok(found)
}

impl Log {
    /// What each tier of a receiver measured from `from` up to `to`, not
    /// included, oldest first and each reading once, read a page at a
    /// time.
    pub fn measurements(
        &self,
        receiver: i64,
        from: Timestamp,
        to: Timestamp,
    ) -> Result<impl Iterator<Item = Result<Measurement>> + use<'_>> {
        let (from, to) = range(from, to)?;
        let mut statement = self.conn.prepare(&page_sql())?;
        // Before any row at `from`: a row's id is never negative.
        let mut after = (from, -1_i64);
        Ok(paged(move || {
            let page = statement
                .query_map((receiver, after.0, after.1, to, PAGE), |row| {
                    Ok(((row.get(0)?, row.get(1)?), measured_in(row)?))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            if let Some((last, _)) = page.last() {
                after = *last;
            }
            Ok(page.into_iter().flat_map(|(_, found)| found).collect())
        }))
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;
    use smartclock::snapshot::Tier;

    use super::Measurement;
    use super::PAGE;
    use super::Value;
    use super::page_sql;
    use crate::reader::Log;
    use crate::schema::META;
    use crate::schema::TABLES;
    use crate::scratch::Scratch;

    /// The index the daemon adds after [`TABLES`].
    const INDEX: &str = "CREATE INDEX snapshot_receiver_at ON snapshot(receiver_id, at);";

    /// A log of two receivers, 1 and 2, and `rows`, SQL.
    fn log(name: &str, rows: &str) -> (Scratch, Log) {
        let scratch = Scratch::new(name);
        let conn = scratch.connect();
        for sql in [
            META,
            TABLES,
            INDEX,
            "INSERT INTO receiver (id, serial, first_seen, last_seen)
             VALUES (1, 'AAA', 0, 0), (2, 'BBB', 0, 0);",
            rows,
        ] {
            conn.execute_batch(sql).expect("the log");
        }
        drop(conn);
        let log = Log::open(scratch.path()).expect("open");
        (scratch, log)
    }

    fn read(log: &Log, receiver: i64, from: i64, to: i64) -> Vec<Measurement> {
        let at = |ns: i64| jiff::Timestamp::from_nanosecond(ns.into()).expect("a time");
        log.measurements(receiver, at(from), at(to))
            .expect("measurements")
            .collect::<crate::error::Result<_>>()
            .expect("rows")
    }

    fn times(found: &[Measurement]) -> Vec<(i64, Tier)> {
        found.iter().map(|m| (m.at, m.tier)).collect()
    }

    /// Fast readings at 10, 20 and 40, a medium pass of two rows ending
    /// at 25, a slow one at 30, and another unit's at 21; the last fast
    /// row without a time interval.
    const MIXED: &str = "
        INSERT INTO snapshot (at, freshness, fast_at, medium_at, slow_at, receiver_id,
                              time_interval_s, mode, efc_dac, holdover_active, oven_tempco)
        VALUES (10, 'stale', 10, NULL, NULL, 1, 1e-9, 'Locked', NULL, NULL, NULL),
               (20, 'stale', 20, NULL, NULL, 1, 2e-9, 'Locked', NULL, NULL, NULL),
               (21, 'live', 21, 21, 21, 2, 9e-9, 'Holdover', 9, 1, 9.0),
               (22, 'stale', 20, NULL, NULL, 1, 2e-9, 'Locked', 700, NULL, NULL),
               (25, 'stale', 20, 25, NULL, 1, 2e-9, 'Locked', 700, 0, NULL),
               (30, 'live', 20, 25, 30, 1, 2e-9, 'Locked', 700, 0, -35.5),
               (40, 'live', 40, 25, 30, 1, NULL, 'Locked', 700, 0, -35.5),
               (50, 'disconnected', 40, 25, 30, 1, NULL, 'Locked', 700, 0, -35.5);";

    #[test]
    fn each_tier_s_reading_is_found_once_at_its_own_time() {
        let (_scratch, log) = log("measured-mixed", MIXED);
        let found = read(&log, 1, 0, 100);
        assert_eq!(
            times(&found),
            [
                (10, Tier::Fast),
                (20, Tier::Fast),
                (25, Tier::Medium),
                (30, Tier::Slow),
                (40, Tier::Fast),
            ]
        );
        let locked = ("mode", Value::Text("Locked".to_owned()));
        assert_eq!(
            found[1].values,
            [("time_interval_s", Value::Real(2e-9)), locked.clone()]
        );
        assert_eq!(
            found[2].values,
            [
                ("efc_dac", Value::Integer(700)),
                ("holdover_active", Value::Integer(0)),
            ]
        );
        assert_eq!(found[3].values, [("oven_tempco", Value::Real(-35.5))]);
        assert_eq!(found[4].values, [locked], "a null is left out");
    }

    #[test]
    fn a_row_is_its_receiver_s_alone() {
        let (_scratch, log) = log("measured-two", MIXED);
        assert_eq!(
            times(&read(&log, 2, 0, 100)),
            [(21, Tier::Fast), (21, Tier::Medium), (21, Tier::Slow)]
        );
    }

    #[test]
    fn a_range_holds_its_start_and_not_its_end() {
        let (_scratch, log) = log("measured-range", MIXED);
        assert_eq!(
            times(&read(&log, 1, 10, 25)),
            [(10, Tier::Fast), (20, Tier::Fast)]
        );
        assert!(read(&log, 1, 20, 20).is_empty());
        let at = jiff::Timestamp::from_second;
        assert!(
            log.measurements(1, at(2).expect("a time"), at(1).expect("a time"))
                .is_err()
        );
    }

    #[test]
    fn a_row_from_before_the_tier_times_is_a_fast_reading_alone() {
        let (_scratch, log) = log(
            "measured-old",
            "INSERT INTO snapshot (at, freshness, receiver_id, tfom, efc_dac, oven_tempco)
             VALUES (10, 'live', 1, 3, 700, -35.5), (11, 'stale', 1, 3, 700, -35.5);",
        );
        let found = read(&log, 1, 0, 100);
        assert_eq!(times(&found), [(10, Tier::Fast)]);
        assert_eq!(found[0].values, [("tfom", Value::Integer(3))]);
    }

    #[test]
    fn a_range_of_several_pages_is_read_whole() {
        // Two rows an instant, so a page ends between the two.
        let (_scratch, log) = log(
            "measured-pages",
            &format!(
                "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < {})
                 INSERT INTO snapshot (at, freshness, fast_at, receiver_id)
                 SELECT i / 2, 'live', i / 2, 1 FROM n;",
                2 * PAGE + 2
            ),
        );
        let found = read(&log, 1, 0, i64::MAX);
        let expected: Vec<i64> = (1..=2 * PAGE + 2).map(|i| i / 2).collect();
        assert_eq!(found.iter().map(|m| m.at).collect::<Vec<_>>(), expected);
    }

    #[test]
    fn a_page_is_read_in_order_from_the_index() {
        let conn = Connection::open_in_memory().expect("open");
        conn.execute_batch(TABLES).expect("the tables");
        let plan = || -> String {
            conn.prepare(&format!("EXPLAIN QUERY PLAN {}", page_sql()))
                .expect("prepare")
                .query_map([1, 0, -1, 1, PAGE], |row| row.get::<_, String>(3))
                .expect("plan")
                .collect::<rusqlite::Result<Vec<_>>>()
                .expect("rows")
                .join("; ")
        };
        // A log no current daemon has opened lacks the second index.
        let without = plan();
        conn.execute_batch(INDEX).expect("the index");
        let with = plan();
        assert!(without.contains("USING INDEX snapshot_at "), "{without}");
        assert!(with.contains("USING INDEX snapshot_receiver_at "), "{with}");
        for plan in [without, with] {
            assert!(!plan.contains("TEMP B-TREE"), "{plan}");
        }
    }
}
