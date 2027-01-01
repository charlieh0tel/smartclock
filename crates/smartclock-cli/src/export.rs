//! `export`: a span of a receiver's snapshot log, and of the host's
//! sensor log, as JSON Lines (docs/running.md, "Exporting a span of the
//! log").

use std::io;
use std::io::BufWriter;
use std::io::ErrorKind;
use std::io::Write;
use std::iter::Peekable;
use std::path::PathBuf;

use anyhow::Context as _;
use anyhow::Result;
use anyhow::bail;
use clap::Args;
use jiff::Timestamp;
use serde_json::Value;
use smartclock_log::reader::Log;
use smartclock_log::reader::Receiver;
use smartclock_log::reader::measurements::Measurement;
use smartclock_log::schema::EXPORTED;
use smartclock_log::sensors::Reading;
use smartclock_log::sensors::Sensor;
use smartclock_log::sensors::SensorLog;
use smartclock_log::timestamp::Stored;

use crate::select::Serial;

/// The format's version, in the first record.
pub(crate) const FORMAT_VERSION: u64 = 1;

/// The `type` of the first record.
pub(crate) const RECEIVER: &str = "receiver";

#[derive(Args)]
pub(crate) struct ExportArgs {
    /// The daemon's log, a SQLite file, opened read-only.  `--serial`
    /// picks the receiver in a log of several.
    #[arg(long)]
    log: PathBuf,
    /// The first time to write, RFC 3339.
    #[arg(long)]
    from: Timestamp,
    /// The time to stop before, RFC 3339.
    #[arg(long)]
    to: Timestamp,
    /// The sensor service's log, whose readings to write among the
    /// receiver's.
    #[arg(long)]
    sensors: Option<PathBuf>,
    /// A sensor to write, by name, every quantity it reads.  May be
    /// repeated; by default every sensor.
    #[arg(long = "sensor", requires = "sensors")]
    names: Vec<String>,
}

/// A reading of either log.
enum Line<'a> {
    Receiver(Measurement),
    Sensor(&'a Sensor, Reading),
}

impl Line<'_> {
    fn at(&self) -> i64 {
        match self {
            Line::Receiver(measurement) => measurement.at,
            Line::Sensor(_, reading) => reading.at,
        }
    }

    fn write(self, out: &mut impl Write) -> io::Result<()> {
        match self {
            Line::Receiver(Measurement { at, tier, values }) => {
                let values = values
                    .into_iter()
                    .map(|(column, value)| (column, serde_json::json!(value)));
                write_record(
                    out,
                    tier.name(),
                    [("at", at.into())].into_iter().chain(values),
                )
            }
            Line::Sensor(sensor, Reading { at, value }) => write_record(
                out,
                "sensor",
                [
                    ("at", at.into()),
                    ("name", sensor.name.as_str().into()),
                    ("quantity", sensor.quantity.as_str().into()),
                    ("unit", sensor.unit.as_str().into()),
                    ("value", value.into()),
                ],
            ),
        }
    }
}

/// Readings of one source, oldest first.
type Source<'a> = Peekable<Box<dyn Iterator<Item = smartclock_log::error::Result<Line<'a>>> + 'a>>;

/// The earliest reading of `sources`, the first's of two at one time.
fn next_line<'a>(sources: &mut [Source<'a>]) -> Option<smartclock_log::error::Result<Line<'a>>> {
    let (_, earliest) = sources
        .iter_mut()
        .enumerate()
        .filter_map(|(index, source)| {
            let line = source.peek()?;
            Some((line.as_ref().map_or(i64::MIN, Line::at), index))
        })
        .min()?;
    sources[earliest].next()
}

/// Write one record, its `type` first and its fields in order.
fn write_record<'a>(
    out: &mut impl Write,
    kind: &str,
    fields: impl IntoIterator<Item = (&'a str, Value)>,
) -> io::Result<()> {
    write!(out, "{{\"type\":\"{kind}\"")?;
    for (name, value) in fields {
        write!(out, ",\"{name}\":{value}")?;
    }
    writeln!(out, "}}")
}

/// The receiver to export: the one `serial` names, or the log's only
/// one.
fn choose(receivers: Vec<Receiver>, serial: Option<&Serial>) -> Result<Receiver> {
    let labels = receivers
        .iter()
        .map(Receiver::label)
        .collect::<Vec<_>>()
        .join(", ");
    let several = receivers.len() > 1;
    let mut receivers = receivers.into_iter();
    match serial {
        _ if labels.is_empty() => bail!("the log names no receiver"),
        None if several => bail!("the log holds several receivers; give --serial, one of {labels}"),
        None => receivers.next(),
        Some(serial) => receivers.find(|receiver| receiver.serial == serial.as_str()),
    }
    .with_context(|| {
        let serial = serial.map(Serial::as_str).unwrap_or_default();
        format!("the log has no receiver {serial}; it holds {labels}")
    })
}

/// The sensors `names` names, or every one without any.
fn chosen(sensors: Vec<Sensor>, names: &[String]) -> Result<Vec<Sensor>> {
    if sensors.is_empty() {
        bail!("the sensor log holds no readings");
    }
    for name in names {
        if !sensors.iter().any(|sensor| sensor.name == *name) {
            let mut held: Vec<&str> = sensors.iter().map(|s| s.name.as_str()).collect();
            held.sort_unstable();
            held.dedup();
            bail!(
                "the sensor log has no readings of {name}; it holds {}",
                held.join(", ")
            );
        }
    }
    Ok(sensors
        .into_iter()
        .filter(|sensor| names.is_empty() || names.contains(&sensor.name))
        .collect())
}

/// Write the export to `out`.
fn export(args: &ExportArgs, serial: Option<&Serial>, out: &mut impl Write) -> Result<()> {
    let log = Log::open(&args.log)?;
    let receiver =
        choose(log.receivers()?, serial).with_context(|| args.log.display().to_string())?;
    let sensor_log = args.sensors.as_deref().map(SensorLog::open).transpose()?;
    let sensors = match (&sensor_log, &args.sensors) {
        (Some(log), Some(path)) => {
            chosen(log.sensors()?, &args.names).with_context(|| path.display().to_string())?
        }
        _ => Vec::new(),
    };

    let mut sources: Vec<Source<'_>> = Vec::new();
    let measurements = log.measurements(receiver.id, args.from, args.to)?;
    let measurements: Box<dyn Iterator<Item = _>> =
        Box::new(measurements.map(|found| found.map(Line::Receiver)));
    sources.push(measurements.peekable());
    for (log, sensor) in sensor_log
        .iter()
        .flat_map(|log| sensors.iter().map(move |s| (log, s)))
    {
        let readings = log.readings(sensor.id, args.from, args.to)?;
        let readings: Box<dyn Iterator<Item = _>> =
            Box::new(readings.map(move |found| found.map(|reading| Line::Sensor(sensor, reading))));
        sources.push(readings.peekable());
    }

    let units = EXPORTED
        .iter()
        .map(|&(column, _, unit)| (column.to_owned(), unit.into()))
        .chain([("at".to_owned(), "ns since the Unix epoch".into())])
        .collect();
    write_record(
        out,
        RECEIVER,
        [
            ("version", FORMAT_VERSION.into()),
            ("serial", receiver.serial.into()),
            ("model", receiver.model.into()),
            ("firmware", receiver.firmware.into()),
            ("from", Stored(args.from).nanoseconds()?.into()),
            ("to", Stored(args.to).nanoseconds()?.into()),
            ("units", Value::Object(units)),
        ],
    )?;
    while let Some(line) = next_line(&mut sources) {
        line?.write(out)?;
    }
    Ok(out.flush()?)
}

pub(crate) fn run(args: &ExportArgs, serial: Option<&Serial>) -> Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    match export(args, serial, &mut out) {
        // The reader has what it wanted, as `head` does.
        Err(e)
            if e.downcast_ref::<io::Error>()
                .is_some_and(|e| e.kind() == ErrorKind::BrokenPipe) =>
        {
            Ok(())
        }
        done => done,
    }
}
