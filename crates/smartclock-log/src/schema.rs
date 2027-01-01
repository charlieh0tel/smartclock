//! The tables, as the daemon creates them and the readers expect them.

use rusqlite::Connection;
use smartclock::command::CommandId;
use smartclock::device::dialect_for;
use smartclock::device::spec_for;
use smartclock::snapshot::Tier;

/// Bumped when the tables change shape, or what a column holds.
///
/// The daemon refuses a log of a later version rather than write into
/// what it does not understand.  The readers accept any since
/// [`INTEGER_TIMES`], newer ones included: a viewer upgraded before
/// the daemon restarts, or pointed at an archived log, shows what is
/// there.
pub const VERSION: i64 = 14;

/// The first schema whose timestamps are integer nanoseconds.  The
/// daemon converts an older log on open; the readers read none older,
/// since a range compared against text finds nothing rather than
/// failing.
pub const INTEGER_TIMES: i64 = 12;

/// The table of facts about the log itself, the schema version first.
///
/// Created alone and before anything else, because the version it
/// holds decides whether the rest may be touched.
pub const META: &str = "CREATE TABLE IF NOT EXISTS meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);";

/// Every other table, as of [`VERSION`].
///
/// Each `IF NOT EXISTS`, so running this against an older log adds
/// what it lacks and leaves the rest; a column added since a table was
/// first created is the daemon's migration to add.
pub const TABLES: &str = r#"
    -- One row per poll that produced a publishable snapshot.
    CREATE TABLE IF NOT EXISTS snapshot (
        id                   INTEGER PRIMARY KEY,
        at                   INTEGER    NOT NULL,
        freshness            TEXT    NOT NULL,
        mode                 TEXT,
        tfom                 INTEGER,
        ffom                 INTEGER,
        time_interval_s      REAL,
        efc_percent          REAL,
        hardware_bits        INTEGER,
        holdover_waiting     TEXT,
        temperature_c        REAL,
        oven_current         REAL,
        oven_tempco          REAL,
        efc_dac              INTEGER,
        alarm_bits           INTEGER,
        operation_bits       INTEGER,
        holdover_bits        INTEGER,
        powerup_bits         INTEGER,
        holdover_active      INTEGER,
        holdover_elapsed_s   REAL,
        holdover_predicted_s REAL,
        holdover_present_s   REAL,
        tracking             INTEGER,
        not_tracking         INTEGER,
        date_raw             TEXT,
        time_utc             TEXT,
        rollover_epochs      INTEGER,
        log_count            INTEGER,
        last_error           TEXT,
        -- A Z3817A's time reference, from
        -- :DIAGnostic:REFerence:STATus?: the input selected (1 or
        -- 2, TIMEREF1 or TIMEREF2), the seconds between its pulses
        -- (1 for 1 PPS, 2 for PP2S), and whether the VALID record,
        -- the GPS record and the pulse are arriving (0 or 1).  NULL
        -- on other models and in rows before schema 13.
        reference_input      INTEGER,
        reference_period_s   INTEGER,
        reference_valid_record INTEGER,
        reference_gps_record INTEGER,
        reference_pulse_alive INTEGER,
        -- When each group of fields was last read.  Without
        -- these a fast row restates the ten- and sixty-second
        -- values under a fresh timestamp, and a later query
        -- cannot tell a measurement from a repeat.
        fast_at              INTEGER,
        medium_at            INTEGER,
        slow_at              INTEGER,
        -- Which unit this row describes.  NULL in rows written
        -- before the log recorded that at all.
        receiver_id          INTEGER REFERENCES receiver(id)
    ) STRICT;
    CREATE INDEX IF NOT EXISTS snapshot_at ON snapshot(at);

    -- The satellite table, which exists only on the status
    -- screen.  No tier reads the screen: it is read every --sky
    -- seconds (300 by default) and on request.  The counts above
    -- are queried directly and move with the medium tier.
    CREATE TABLE IF NOT EXISTS satellite (
        snapshot_id INTEGER NOT NULL REFERENCES snapshot(id),
        prn         INTEGER NOT NULL,
        tracked     INTEGER NOT NULL,
        acquiring   INTEGER NOT NULL,
        elevation   INTEGER,
        azimuth     INTEGER,
        signal      INTEGER
    ) STRICT;
    CREATE INDEX IF NOT EXISTS satellite_snapshot ON satellite(snapshot_id);

    -- Every receiver that has written to this log.
    --
    -- A log file outlives the daemon and the receiver alike,
    -- and a bench where units are swapped accumulates more than
    -- one unit's history in one file.  Without this the rows
    -- are anonymous: you can see that two receivers wrote and
    -- not which rows belong to which, which makes every
    -- long-run comparison worthless.
    CREATE TABLE IF NOT EXISTS receiver (
        id           INTEGER PRIMARY KEY,
        -- The serial alone identifies the unit.  Firmware and
        -- even the reported model can change under it; the
        -- serial is what stays.
        serial       TEXT NOT NULL UNIQUE,
        manufacturer TEXT,
        model        TEXT,
        -- As last seen, since an upgrade changes it.
        firmware     TEXT,
        first_seen   INTEGER NOT NULL,
        -- The newest measured row's time: set on attach, then with
        -- every snapshot logged that is not a disconnection.
        last_seen    INTEGER NOT NULL,
        -- The internal GPS engine's identity, exactly as
        -- :DIAGnostic:IDENtification:GPSystem? answered it, as
        -- last read.  NULL until a daemon of schema 9 or later
        -- has asked.
        gps_engine   TEXT
    ) STRICT;

    -- Every change in the receiver's alarm condition register.
    --
    -- The snapshot table carries the same register sampled
    -- every poll, which answers "what was it at 14:02" but
    -- makes "when did it change" a scan.  These rows are the
    -- changes alone, which is what anyone reading a history
    -- actually wants and what the browser shows.
    --
    -- The register itself is read with *STB?, which is real
    -- time and non-destructive.  The event registers behind it
    -- are never polled: reading one clears it, which clears the
    -- alarm, which puts out a lamp that belongs to whoever is
    -- standing at the instrument.  They are read only when a
    -- client asks for the alarm to be cleared, and what each had
    -- latched is a row here.
    CREATE TABLE IF NOT EXISTS receiver_event (
        id      INTEGER PRIMARY KEY,
        at      INTEGER    NOT NULL,
        -- Which register: "alarm", the status byte *STB? reads, or
        -- an event register: "standard event", "hardware",
        -- "holdover", "powerup", "operation" or "questionable".
        register TEXT   NOT NULL,
        bits    INTEGER NOT NULL,
        -- The bits named, so a row can be read without the
        -- manual and without this daemon's bit tables.
        decoded TEXT    NOT NULL,
        receiver_id INTEGER REFERENCES receiver(id)
    ) STRICT;
    CREATE INDEX IF NOT EXISTS receiver_event_at ON receiver_event(at);

    -- The transition filters in force when those events were
    -- captured.
    --
    -- Kept because the events cannot be read without them.  A
    -- filter selects which condition transitions latch, and
    -- this receiver ships with every negative filter at zero:
    -- faults latch appearing and never clearing.  Without this
    -- table, the absence of a clear-event looks like evidence a
    -- fault persisted, when it only means nobody enabled the
    -- transition that would have recorded its end.
    CREATE TABLE IF NOT EXISTS receiver_filter (
        receiver_id INTEGER NOT NULL REFERENCES receiver(id),
        register    TEXT    NOT NULL,
        -- Which transitions latch: positive, negative.
        positive    INTEGER,
        negative    INTEGER,
        at          INTEGER    NOT NULL,
        PRIMARY KEY (receiver_id, register)
    ) STRICT;

    -- Entries taken from the receiver's error queue.  Reading
    -- an entry removes it from the receiver, so once the queue
    -- has been drained this table is the only copy there is.
    CREATE TABLE IF NOT EXISTS receiver_error (
        id      INTEGER PRIMARY KEY,
        -- When it was read, which is not when it happened: the
        -- queue carries no timestamps of its own.
        at      INTEGER    NOT NULL,
        code    INTEGER NOT NULL,
        message TEXT    NOT NULL,
        receiver_id INTEGER REFERENCES receiver(id),
        -- The poll query a refusal answered: the session reads the
        -- queue to explain a refused query, so that entry never
        -- reaches the drain.  Recorded once per query and code for a
        -- receiver.  NULL for an entry drained from the queue, and
        -- in rows before schema 13.
        scpi    TEXT
    ) STRICT;
    CREATE INDEX IF NOT EXISTS receiver_error_at ON receiver_error(at);

    -- The receiver's own diagnostic log, copied out entry by
    -- entry.  Its ring holds 222 entries and then stops
    -- recording, so anything not copied out is eventually lost.
    CREATE TABLE IF NOT EXISTS receiver_log (
        id      INTEGER PRIMARY KEY,
        -- When we read it.
        at      INTEGER    NOT NULL,
        -- The receiver's own entry number, which restarts at 1
        -- when the log is cleared.
        entry   INTEGER NOT NULL,
        -- The entry's own timestamp, kept as written.  It comes
        -- from the receiver's calendar and carries whatever GPS
        -- week rollover that calendar has; folding it in here
        -- would destroy the evidence of the rollover.
        stamp   TEXT,
        message TEXT    NOT NULL,
        receiver_id INTEGER REFERENCES receiver(id),
        -- Which run of the log's numbering this entry belongs
        -- to.  Clearing the log restarts the numbering at one,
        -- so the entry number alone orders a generation and
        -- says nothing across one; without this there is no
        -- ordering over the stored columns that is right both
        -- within a generation and across a clear.  The stamp
        -- cannot stand in: before the first GPS lock it is
        -- elapsed time since boot on a stale date.
        generation INTEGER NOT NULL DEFAULT 0,
        -- Within one unit and one generation an entry number
        -- is the receiver's own key, and re-reading an entry
        -- must not duplicate it.
        UNIQUE (receiver_id, generation, entry)
    ) STRICT;

    -- The receiver's reset-cause log, :DIAGnostic:SLOG, copied out
    -- as receiver_log is, and with its columns meaning the same.  32
    -- entries, written only by a warm start, and then it stops
    -- recording.  Schema 14.
    CREATE TABLE IF NOT EXISTS receiver_reset_log (
        id      INTEGER PRIMARY KEY,
        at      INTEGER NOT NULL,
        entry   INTEGER NOT NULL,
        stamp   TEXT,
        message TEXT    NOT NULL,
        receiver_id INTEGER REFERENCES receiver(id),
        generation INTEGER NOT NULL DEFAULT 0,
        UNIQUE (receiver_id, generation, entry)
    ) STRICT;

    -- Every command a client asked for.  Not a complete record
    -- of what was sent: the poll schedule is not audited, and
    -- neither are the journal's own queries, which are polls in
    -- everything but the tier they run on.
    CREATE TABLE IF NOT EXISTS audit (
        id      INTEGER PRIMARY KEY,
        at      INTEGER NOT NULL,
        scpi    TEXT NOT NULL,
        class   TEXT,
        outcome TEXT,
        receiver_id INTEGER REFERENCES receiver(id)
    ) STRICT;
    CREATE INDEX IF NOT EXISTS audit_at ON audit(at);

    -- Free text about the receiver or the bench, written by a person
    -- through the daemon and never sent to the receiver.
    CREATE TABLE IF NOT EXISTS note (
        id      INTEGER PRIMARY KEY,
        -- When it happened, which may be before it was written.
        at      INTEGER NOT NULL,
        text    TEXT NOT NULL,
        receiver_id INTEGER REFERENCES receiver(id)
    ) STRICT;
    CREATE INDEX IF NOT EXISTS note_at ON note(at);

    -- What a person says the unit is made of, such as ocxo.serial.
    -- One row per value, so a replaced part keeps its old value: the
    -- current value of a key is its row with the latest since.
    CREATE TABLE IF NOT EXISTS fact (
        id      INTEGER PRIMARY KEY,
        -- When the value became true.
        since   INTEGER NOT NULL,
        key     TEXT NOT NULL,
        value   TEXT NOT NULL,
        receiver_id INTEGER REFERENCES receiver(id)
    ) STRICT;
"#;

/// Every column of [`TABLES`] holding one of our timestamps, by table.
pub const TIMES: [(&str, &[&str]); 11] = [
    ("snapshot", &["at", "fast_at", "medium_at", "slow_at"]),
    ("receiver", &["first_seen", "last_seen"]),
    ("receiver_event", &["at"]),
    ("receiver_filter", &["at"]),
    ("receiver_error", &["at"]),
    ("receiver_log", &["at"]),
    ("receiver_reset_log", &["at"]),
    ("audit", &["at"]),
    ("note", &["at"]),
    ("fact", &["since"]),
    ("satellite", &[]),
];

/// The `meta` key the daemon records a tier's cadence under, in
/// seconds.
pub fn cadence_key(tier: Tier) -> String {
    format!("cadence_{}", tier.name())
}

/// Whether `table` has `column`, for a log that may predate it.
///
/// `table` is interpolated and must be one of ours, never caller input.
pub fn has_column(conn: &Connection, table: &str, column: &str) -> rusqlite::Result<bool> {
    let mut statement = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let mut names = statement.query_map([], |row| row.get::<_, String>(1))?;
    Ok(names.any(|name| name.is_ok_and(|n| n == column)))
}

/// A column of the snapshot table that can be plotted.
///
/// Named here rather than taken from a request, so a request cannot
/// ask for arbitrary SQL.
///
/// The order is deliberate and doing two jobs: it is the order of the
/// web view's menu, and the order of its stack, so that ticking a
/// series does not reshuffle the plots already drawn.  The four the
/// oscillator's behavior is read from come first, in the order they
/// are usually read in -- what the clock is actually doing, what the
/// loop is doing about it, and the two things that move it.
///
/// `tracking` sits third because a receiver losing satellites
/// explains the two above it, and reading those without it invites
/// blaming the oscillator for the sky.
///
/// Each with the tier that reads it, which decides how long a value
/// stays current, and the command it is read with, which decides
/// whether a unit measures it at all.
pub const PLOTTABLE: [(&str, Tier, CommandId); 11] = [
    ("time_interval_s", Tier::Fast, CommandId::Tinterval),
    ("efc_percent", Tier::Fast, CommandId::Efc),
    ("tracking", Tier::Medium, CommandId::SatTrackingCount),
    ("temperature_c", Tier::Medium, CommandId::Temperature),
    ("oven_current", Tier::Medium, CommandId::OvenCurrent),
    ("efc_dac", Tier::Medium, CommandId::EfcAbsolute),
    ("oven_tempco", Tier::Slow, CommandId::OvenTempco),
    ("tfom", Tier::Fast, CommandId::Tfom),
    ("ffom", Tier::Fast, CommandId::Ffom),
    ("not_tracking", Tier::Medium, CommandId::SatVisibleCount),
    (
        "holdover_predicted_s",
        Tier::Medium,
        CommandId::HoldoverUncPred,
    ),
];

/// The columns an export writes, each with the tier that reads it and
/// its unit; none for a word, a code or a flag, or where the receiver
/// documents none.
pub const EXPORTED: [(&str, Tier, Option<&str>); 10] = [
    ("time_interval_s", Tier::Fast, Some("s")),
    ("efc_percent", Tier::Fast, Some("%")),
    ("mode", Tier::Fast, None),
    ("ffom", Tier::Fast, None),
    ("tfom", Tier::Fast, None),
    ("efc_dac", Tier::Medium, Some("count")),
    ("temperature_c", Tier::Medium, Some("C")),
    ("oven_current", Tier::Medium, None),
    ("holdover_active", Tier::Medium, None),
    (
        "oven_tempco",
        Tier::Slow,
        Some("count per unit of oven_current"),
    ),
];

/// The columns a unit of `model` measures: those it is asked the
/// command for ([`spec_for`]).  A column it cannot read is only ever
/// empty, so a view leaves it out rather than draw a chart of nothing.
pub fn measured(model: &str) -> Vec<&'static str> {
    let dialect = dialect_for(model);
    PLOTTABLE
        .iter()
        .filter(|(_, _, command)| spec_for(dialect, model, *command).is_some())
        .map(|(column, _, _)| *column)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::EXPORTED;
    use super::META;
    use super::PLOTTABLE;
    use super::TABLES;
    use super::has_column;
    use super::measured;
    use rusqlite::Connection;

    #[test]
    fn a_unit_is_offered_only_the_columns_it_measures() {
        let z3805 = measured("Z3805A");
        assert!(!z3805.contains(&"temperature_c"), "{z3805:?}");
        assert!(z3805.contains(&"time_interval_s"), "{z3805:?}");
        assert!(measured("58503A").contains(&"temperature_c"));
        // Its firmware stubs the temperature, and the table says so.
        let b58503 = measured("58503B");
        assert!(!b58503.contains(&"temperature_c"), "{b58503:?}");
        assert!(b58503.contains(&"oven_current"), "{b58503:?}");
        // Its tree has an oven-current keyword, but the handler is a
        // stub, and its binding lists leave it out.
        let z3817 = measured("Z3817A");
        assert!(!z3817.contains(&"oven_current"), "{z3817:?}");
        assert!(z3817.contains(&"efc_dac"), "{z3817:?}");
        assert!(z3817.contains(&"not_tracking"), "{z3817:?}");
        assert!(measured("Z3805A").contains(&"oven_current"));
    }

    #[test]
    fn every_plottable_column_is_in_the_snapshot_table() {
        let conn = Connection::open_in_memory().expect("a database");
        conn.execute_batch(META).expect("meta");
        conn.execute_batch(TABLES).expect("the tables");
        for (column, _, _) in PLOTTABLE {
            assert!(
                has_column(&conn, "snapshot", column).expect("table info"),
                "{column} is plottable but not a column"
            );
        }
    }

    #[test]
    fn an_exported_column_has_the_tier_it_is_plotted_by() {
        for (column, tier, _) in EXPORTED {
            if let Some((_, plotted, _)) = PLOTTABLE.iter().find(|(name, _, _)| *name == column) {
                assert_eq!(tier, *plotted, "{column}");
            }
        }
    }
}
