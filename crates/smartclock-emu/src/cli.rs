//! The command line, as clap parses it, and the run it asks for made of
//! it and checked as a whole (`config`).

use std::path::Path;
use std::path::PathBuf;

use anyhow::Context as _;
use anyhow::Result;
use clap::Parser;
use smartclock_emu::config::Core;
use smartclock_emu::config::Eeprom;
use smartclock_emu::config::GpsSource;
use smartclock_emu::config::HostPort;
use smartclock_emu::config::REPOSITORY_BOARDS;
use smartclock_emu::config::RunConfig;
use smartclock_emu::config::SaveAt;
#[cfg(feature = "mc683xx")]
use smartclock_emu::mc683xx::Run;
use smartclock_emu::options::RunOptions;
use smartclock_emu::run::Pacing;
use smartclock_emu::run::Speed;

/// Boot a SmartClock flash image in an emulator: the host port, DUART
/// channel B, where SCPI and the pForth console are spoken, on standard
/// input and output, or over TCP with `--host`; the SCI, which sends
/// the ES message, over TCP.  DUART channel A, the GPS engine's port,
/// has a synthetic Oncore on it, or with `--gps` is served too.  Each
/// address is `HOST:PORT` or `tcp://HOST:PORT` for raw bytes, or
/// `rfc2217://HOST:PORT` for RFC 2217, where a client that sets the
/// line is heard only at the settings the firmware programmed the
/// port's UART to.
#[derive(Debug, Parser)]
#[command(version = smartclock::VERSION)]
pub(crate) struct Cli {
    /// The full 512 KiB flash image, as `read-flash` writes it.
    image: PathBuf,
    /// The CPU core: mc683xx's MC68331, on the receiver's board file,
    /// the default; or Unicorn, on smartclock's own map of the board,
    /// for development, with the `unicorn` feature.
    #[arg(long, value_enum, default_value_t = Core::DEFAULT)]
    core: Core,
    /// The EEPROM's working file, which every write goes through to;
    /// made from `--eeprom-dump` if it does not exist, its directory
    /// too.  Without it, on mc683xx, the EEPROM is in memory, from the
    /// board file's dump, and no file keeps what the run writes; a
    /// snapshot needs it so (docs/emulator.md, "Snapshots").
    #[arg(long)]
    eeprom: Option<PathBuf>,
    /// A dump of a real EEPROM to start the working file from; without
    /// it, a missing working file starts erased, or with `--core
    /// mc683xx` from the board file's dump.
    #[arg(long, requires = "eeprom")]
    eeprom_dump: Option<PathBuf>,
    /// With `--save-at`, save the run's state to this file
    /// (docs/emulator.md, "Snapshots"); the mc683xx core, with the
    /// synthetic engine and the EEPROM in memory.
    #[arg(long, value_name = "FILE", requires = "save_at")]
    save_state: Option<PathBuf>,
    /// When `--save-state` saves: board time since the run's start,
    /// seconds, a restored run's counted from its snapshot's run's
    /// start; at the first step's end at or past it where nothing is in
    /// flight between the host and the board.
    #[arg(long, value_name = "SECONDS", requires = "save_state")]
    save_at: Option<f64>,
    /// Start from the run this snapshot holds, its board time going on
    /// from there, in place of a power-up: the options that shape the
    /// board are the snapshot's, and one given otherwise is refused
    /// (docs/emulator.md, "Snapshots").
    #[arg(long, value_name = "FILE")]
    restore_state: Option<PathBuf>,
    /// Serve the host port, DUART channel B (SCPI, and the console after
    /// `:SYSTem:LANGuage "PFORTH"`), over TCP here, in place of standard
    /// input and output, or with `--panel` of the page's console alone.
    #[arg(long, conflicts_with = "script")]
    host: Option<String>,
    /// Run the host port from this script, its input timed by the
    /// board's clock, in place of standard input; what the port sends
    /// goes to standard output (docs/emulator.md, "Scripts").
    #[arg(long, value_name = "FILE")]
    script: Option<PathBuf>,
    /// Where to serve the SCI, the second port: 127.0.0.1:5026 unless
    /// given; refused on a board file without an `sci` endpoint.
    #[arg(long, value_name = "ADDR")]
    sci: Option<String>,
    /// Write every byte the SCI sends to this file, raw, as it is sent,
    /// whoever is connected; refused as `--sci` is.
    #[arg(long, value_name = "FILE")]
    sci_capture: Option<PathBuf>,
    /// Serve DUART channel A, the GPS engine's port, here, for an
    /// external engine or a recording, in place of the synthetic Oncore.
    #[arg(long)]
    gps: Option<String>,
    /// The deterministic mode: run flat out, the board's time never held
    /// back to the wall clock's.
    #[arg(long)]
    deterministic: bool,
    /// How fast the board's time goes against the wall clock's: a
    /// number of board seconds a wall second, 1 by default, at most 59,
    /// or `max`, as fast as the host runs it; on mc683xx with the
    /// synthetic engine (docs/emulator.md, "Time").
    #[arg(long, value_name = "N|max", conflicts_with = "deterministic")]
    speed: Option<Speed>,
    /// Copy what each port sends to standard error, a line at a time.
    #[arg(long)]
    tap: bool,
    /// Serve a page here that draws the receiver's front panel as the
    /// run lights it and presses the keys clicked on it: an address, or
    /// a port alone on 127.0.0.1; the mc683xx core only
    /// (docs/emulator.md, "The panel page").  Without `--host` or
    /// `--script`, its console has the host port, in place of standard
    /// input and output.
    #[arg(long, value_name = "ADDR")]
    panel: Option<String>,
    /// On the Unicorn core, count the instructions run, for the position
    /// records and the stop; it slows the core, by as much as a
    /// `--stop-after` run with and without it shows.  Refused on
    /// mc683xx, which counts them always.
    #[arg(long)]
    count_instructions: bool,
    /// The options every host takes.
    #[command(flatten)]
    run: RunOptions,
}

/// The run a command line asks for, and the snapshot it starts from,
/// if it does.
#[derive(Debug)]
pub(crate) struct Asked {
    /// The run.
    pub(crate) config: RunConfig,
    /// `--restore-state`'s snapshot's bytes.
    pub(crate) snapshot: Option<Vec<u8>>,
}

/// The run `cli` asks for: the image read, a full flash's, its model
/// the one it names unless `--model` gives one, checked as a whole;
/// with `--restore-state` the options that shape the board are its
/// snapshot's but those `given` says, by their clap ids, the command
/// line gave.
pub(crate) fn config(cli: Cli, given: &dyn Fn(&str) -> bool) -> Result<Asked> {
    let image =
        std::fs::read(&cli.image).with_context(|| format!("reading {}", cli.image.display()))?;
    let eeprom = match cli.eeprom {
        Some(path) => Eeprom::File {
            path,
            dump: cli.eeprom_dump,
        },
        None => Eeprom::Memory { protected: None },
    };
    let board = cli.run.board().map(Path::to_owned);
    let mut config = cli.run.config(
        cli.image,
        image,
        eeprom,
        Path::new(REPOSITORY_BOARDS),
        jiff::Timestamp::now(),
    )?;
    config.core = cli.core;
    if let Some(board) = board {
        config.board = board;
    }
    config.host = match (cli.script, cli.host) {
        (Some(path), _) => HostPort::Script(path),
        (None, Some(address)) => HostPort::Tcp(address),
        (None, None) if cli.panel.is_some() => HostPort::Panel,
        (None, None) => HostPort::Stdio,
    };
    config.sci = cli.sci;
    config.sci_capture = cli.sci_capture;
    config.gps = cli.gps.map_or(GpsSource::Synthetic, GpsSource::External);
    config.tap = cli.tap;
    config.pacing = if cli.deterministic {
        Pacing::Free
    } else {
        Pacing::Wall
    };
    config.speed = cli.speed.unwrap_or_default();
    config.panel = cli.panel;
    config.trace.count_instructions = cli.count_instructions;
    config.save_state = cli
        .save_state
        .zip(cli.save_at)
        .map(|(path, at)| SaveAt { path, at });
    let snapshot = cli
        .restore_state
        .map(|path| restored(&mut config, &path, given))
        .transpose()?;
    config.check()?;
    Ok(Asked { config, snapshot })
}

/// The snapshot at `path`, read, and `config` with the options that
/// shape the board taken from it but those `given`, its board file the
/// model's unless `--board` is given.
#[cfg(feature = "mc683xx")]
fn restored(config: &mut RunConfig, path: &Path, given: &dyn Fn(&str) -> bool) -> Result<Vec<u8>> {
    config.check_savable()?;
    let snapshot = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    Run::shape_from(config, &snapshot, given)
        .with_context(|| format!("restoring {}", path.display()))?;
    if !given(BOARD) {
        config.board = config.models_board(Path::new(REPOSITORY_BOARDS));
    }
    Ok(snapshot)
}

/// Refused: a snapshot is the mc683xx core's.
#[cfg(not(feature = "mc683xx"))]
fn restored(_: &mut RunConfig, _: &Path, _: &dyn Fn(&str) -> bool) -> Result<Vec<u8>> {
    Err(smartclock_emu::config::ConfigError::SnapshotOnUnicorn.into())
}

/// `--board`'s clap id.
#[cfg(feature = "mc683xx")]
const BOARD: &str = "board";

#[cfg(test)]
mod tests {
    use clap::Parser;
    use smartclock_emu::config::Eeprom;
    use smartclock_emu::config::GpsSource;
    use smartclock_emu::config::HostPort;
    use smartclock_emu::config::RunConfig;
    use smartclock_emu::fast_forward::Target;
    use smartclock_emu::run::Speed;

    use super::Cli;

    /// The repository's Z3805A image.
    const IMAGE: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../third_party/firmware/images/z3805a-3543b.bin"
    );

    /// The run of `arguments` after the image and an EEPROM.
    fn config(arguments: &[&str]) -> anyhow::Result<RunConfig> {
        let fixed = ["smartclock-emu", IMAGE, "--eeprom", "unused.bin"];
        super::config(Cli::parse_from(fixed.iter().chain(arguments)), &|_| false)
            .map(|asked| asked.config)
    }

    #[test]
    fn the_host_port_is_the_scripts_the_servers_the_pages_or_standard_inputs() {
        for (arguments, host) in [
            (&["--script", "s"][..], HostPort::Script("s".into())),
            (
                &["--host", "a", "--panel", "p"],
                HostPort::Tcp("a".to_owned()),
            ),
            (&["--panel", "p"], HostPort::Panel),
            (&[], HostPort::Stdio),
        ] {
            assert_eq!(
                config(arguments).expect("a run").host,
                host,
                "{arguments:?}"
            );
        }
    }

    #[test]
    fn a_run_stops_after_a_span_of_time_and_no_other() {
        assert!(
            config(&["--stop-after", "1.5"])
                .expect("a run")
                .until
                .is_some()
        );
        for seconds in ["inf", "NaN"] {
            let error = config(&["--stop-after", seconds]).expect_err(seconds);
            assert!(error.to_string().contains("--stop-after"), "{error}");
        }
    }

    #[test]
    fn count_instructions_is_refused_on_mc683xx_which_counts_them_always() {
        let error = config(&["--count-instructions"]).expect_err("refused");
        assert!(error.to_string().contains("mc683xx"), "{error}");
        assert!(
            config(&["--core", "unicorn", "--count-instructions"])
                .expect("taken")
                .trace
                .count_instructions
        );
    }

    #[test]
    fn a_speed_is_a_paced_runs_with_the_synthetic_engine() {
        assert_eq!(config(&[]).expect("a run").speed, Speed::REAL_TIME);
        assert_eq!(
            config(&["--speed", "max"]).expect("a run").speed,
            Speed::Max
        );
        let error = config(&["--speed", "4", "--gps", "127.0.0.1:0"]).expect_err("refused");
        assert!(error.to_string().contains("synthetic engine"), "{error}");
        let refused = Cli::try_parse_from([
            "smartclock-emu",
            IMAGE,
            "--eeprom",
            "unused.bin",
            "--speed",
            "2",
            "--deterministic",
        ]);
        assert!(refused.is_err(), "--speed with --deterministic");
    }

    /// `--fast-forward` is a paced mc683xx run's with the synthetic
    /// engine, each refusal saying so by name; without `--gps-start` the
    /// start is the host's clock's, for the run to put early.
    #[test]
    fn a_fast_forward_is_a_paced_mc683xx_runs_with_the_synthetic_engine() {
        let given = config(&["--fast-forward", "lock"]).expect("a run");
        assert_eq!(given.fast_forward, Some(Target::Lock));
        assert!(given.synthetic.start_from_clock);
        assert_eq!(
            config(&["--fast-forward", "600"])
                .expect("a run")
                .fast_forward,
            Some(Target::At(600.0))
        );
        for (arguments, refusal) in [
            (
                &["--fast-forward", "lock", "--deterministic"][..],
                "--deterministic runs flat out already",
            ),
            (
                &["--fast-forward", "lock", "--gps", "127.0.0.1:0"],
                "--fast-forward needs the synthetic engine",
            ),
            (
                &["--fast-forward", "lock", "--core", "unicorn"],
                "--fast-forward needs the mc683xx core",
            ),
        ] {
            let error = config(arguments).expect_err("refused");
            assert!(error.to_string().contains(refusal), "{error}");
        }
        let parsed = Cli::try_parse_from(["smartclock-emu", IMAGE, "--fast-forward", "soon"]);
        let error = parsed.map(|_| ()).expect_err("refused").to_string();
        assert!(error.contains("give lock or a board time"), "{error}");
    }

    #[test]
    fn gps_names_an_external_engine() {
        assert_eq!(config(&[]).expect("a run").gps, GpsSource::Synthetic);
        assert_eq!(
            config(&["--gps", "127.0.0.1:0"]).expect("a run").gps,
            GpsSource::External("127.0.0.1:0".to_owned())
        );
    }

    #[test]
    fn the_command_line_refuses_a_place_or_a_start_the_oncore_cannot_give() {
        for (option, value) in [
            ("--gps-start", "9999-01-01T00:00:00Z"),
            ("--gps-latitude", "91"),
            ("--gps-longitude", "-180.5"),
            ("--gps-height", "-1000"),
        ] {
            let parsed = Cli::try_parse_from(["smartclock-emu", "image.bin", option, value]);
            let error = parsed.map(|_| ()).expect_err(option).to_string();
            assert!(error.contains("VPCommands.pdf"), "{error}");
        }
    }

    /// `--gps-change` is given once a change, in order; one it cannot
    /// read is refused by name.
    #[test]
    fn gps_change_gives_the_changes_in_order() {
        let given =
            config(&["--gps-change", "set=3 at=60", "--gps-change", "fix=none"]).expect("a run");
        assert_eq!(
            given.synthetic.changes,
            ["set=3 at=60", "fix=none"].map(|text| text.parse().expect("a change"))
        );
        let parsed = Cli::try_parse_from(["smartclock-emu", "image.bin", "--gps-change", "set=33"]);
        let error = parsed.map(|_| ()).expect_err("refused").to_string();
        assert!(error.contains("--gps-change"), "{error}");
    }

    /// The command line's defaults are a run's own.
    #[test]
    fn the_command_lines_defaults_are_a_runs() {
        let given = config(&["--gps-start", "2026-10-22T12:00:00Z"]).expect("a run");
        let image = std::fs::read(IMAGE).expect("the image");
        let start = "2026-10-22T12:00:00Z".parse().expect("a time");
        let eeprom = Eeprom::File {
            path: "unused.bin".into(),
            dump: None,
        };
        let default = RunConfig::new(IMAGE.into(), image, None, eeprom, start).expect("a run");
        assert_eq!(format!("{given:?}"), format!("{default:?}"));
    }

    /// Without `--eeprom` the EEPROM is in memory, and `--eeprom-dump`
    /// needs it; `--save-state` and `--save-at` each need the other.
    #[test]
    fn a_snapshots_options_come_together() {
        let parsed = |arguments: &[&str]| {
            Cli::try_parse_from(["smartclock-emu", IMAGE].iter().chain(arguments)).map(|_| ())
        };
        let config = super::config(Cli::parse_from(["smartclock-emu", IMAGE]), &|_| false)
            .expect("a run")
            .config;
        assert_eq!(config.eeprom, Eeprom::Memory { protected: None });
        assert!(parsed(&["--eeprom-dump", "dump.bin"]).is_err());
        assert!(parsed(&["--save-state", "run.snapshot"]).is_err());
        assert!(parsed(&["--save-at", "1"]).is_err());
        assert!(parsed(&["--save-state", "run.snapshot", "--save-at", "1"]).is_ok());
    }
}
