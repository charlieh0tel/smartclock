use std::collections::VecDeque;
use std::io::Read;
use std::io::Write;
use std::net::TcpListener;
use std::time::Duration;

use anyhow::Context as _;
use anyhow::Result;
use anyhow::ensure;
use smartclock::error::Error as SessionError;
use smartclock::parse::error_entry;
use smartclock::session::Config;
use smartclock::session::QueueEnd;
use smartclock::session::Session;
use smartclock::transport::Transport;
use smartclock::transport::rfc2217::port_settings;
use smartclock::transport::serial::Settings;
use smartclock::types::ErrorEntry;
use smartclock_sim::installer::FlashLayout;
use smartclock_sim::installer::Installer;
use smartclock_sim::net::Protocol;
use smartclock_sim::net::serve;
use smartclock_sim::net::serve_rfc2217;
use smartclock_sim::receiver::Receiver;
use smartclock_sim::transport::SimTransport;

use super::CHECKED_ONLY;
use super::Link;
use super::Mode;
use super::Revision;
use super::boot_differs;
use super::chips::examine;
use super::chips::join;
use super::chips::split;
use super::emptied;
use super::firmware::A58503_3704;
use super::firmware::Candidate;
use super::firmware::Firmware;
use super::firmware::Given;
use super::firmware::IMAGE_SIZE;
use super::firmware::Image;
use super::firmware::ImageError;
use super::firmware::Layout;
use super::firmware::PROFILES;
use super::firmware::RECORD_SIZE;
use super::firmware::Target;
use super::firmware::Z3805A_3543B;
use super::firmware::srecord;
use super::flash;
use super::no_exit_notice;
use super::open;
use super::readback;
use super::rerun;

const PRIMARY_START: usize = Layout::AmdLanes.primary_start();

/// The receiver parses records independently of the flasher and exposes
/// its flash so the final comparison includes the protected boot bytes.
fn simulated(firmware: &Firmware, bytes: Vec<u8>, layout: FlashLayout) -> SimTransport {
    let mut receiver = Receiver::default();
    receiver.identity = format!(
        "HEWLETT-PACKARD,{},3542A01548,{}-A",
        firmware.profile.model, firmware.profile.revision
    );
    receiver.installer =
        Some(Installer::new(bytes, layout, firmware.profile.installer.into()).unwrap());
    SimTransport::new(receiver)
}

fn session(transport: SimTransport) -> Session<SimTransport> {
    let mut session = Session::new(
        transport,
        Config {
            idle: Duration::from_millis(1),
            ..Config::default()
        },
    );
    session.sync().unwrap();
    session
}

#[test]
fn simulator_reflashes_each_model_through_real_echoes_and_prompts() {
    for (name, layout) in [
        ("z3801a-3543.bin", FlashLayout::AmdLanes),
        ("z3805a-3543b.bin", FlashLayout::AmdLanes),
        ("z3805a-1.01.03.bin", FlashLayout::AmdLanes),
        ("58503a-3633.bin", FlashLayout::AmdLanes),
        ("58503a-3704.bin", FlashLayout::AmdLanes),
        ("z3816a-4001.bin", FlashLayout::IntelWords),
    ] {
        let bytes = std::fs::read(format!(
            "{}/../../third_party/firmware/images/{name}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        let firmware = Firmware::validate(bytes.clone()).unwrap();
        let transport = simulated(&firmware, bytes.clone(), layout);
        flash(
            &mut session(transport.clone()),
            &firmware,
            true,
            Some("3542A01548"),
        )
        .unwrap();
        let receiver = transport.receiver().lock().unwrap();
        let installer = receiver.installer.as_ref().unwrap();
        assert_eq!(installer.flash, bytes, "{name}");
        assert!(!installer.active, "{name} did not boot");
    }
}

#[test]
fn simulator_recovery_after_partial_programming_preserves_boot_flash() {
    let firmware = Firmware::validate(DUMP.to_vec()).unwrap();
    let transport = simulated(&firmware, DUMP.to_vec(), FlashLayout::AmdLanes);
    transport
        .receiver()
        .lock()
        .unwrap()
        .installer
        .as_mut()
        .unwrap()
        .fail_at = Some(PRIMARY_START + RECORD_SIZE);
    let mut session = session(transport.clone());
    assert!(flash(&mut session, &firmware, true, Some("3542A01548")).is_err());
    {
        let mut receiver = transport.receiver().lock().unwrap();
        let installer = receiver.installer.as_mut().unwrap();
        assert!(installer.active);
        assert_eq!(&installer.flash[..PRIMARY_START], &DUMP[..PRIMARY_START]);
        assert_ne!(installer.flash, DUMP);
        installer.fail_at = None;
    }
    flash(&mut session, &firmware, true, Some("3542A01548")).unwrap();
    assert_eq!(
        transport
            .receiver()
            .lock()
            .unwrap()
            .installer
            .as_ref()
            .unwrap()
            .flash,
        DUMP
    );
}

#[test]
fn simulator_rejects_bad_records_and_protected_addresses() {
    let firmware = Firmware::validate(DUMP.to_vec()).unwrap();
    let transport = simulated(&firmware, DUMP.to_vec(), FlashLayout::AmdLanes);
    let mut session = session(transport.clone());
    session.query(":SYSTem:LANGuage \"INSTALL\"").unwrap();
    assert!(
        session
            .query(":DIAGnostic:DOWNload S2060100001234B2")
            .is_err()
    );
    for record in ["S2060000001234B3", "S206010000123400", "S206FFFFFF1234B6"] {
        assert!(
            session
                .query(&format!(":DIAGnostic:DOWNload \"{record}\""))
                .is_err()
        );
    }
    assert_eq!(
        transport
            .receiver()
            .lock()
            .unwrap()
            .installer
            .as_ref()
            .unwrap()
            .flash,
        DUMP
    );
}

const DUMP: &[u8] = include_bytes!("../../../../third_party/firmware/images/z3801a-3543.bin");

/// Strict exchange script for early-exit and identity-change tests.
#[derive(Debug, Default)]
struct Script {
    replies: VecDeque<(String, String)>,
    sent: Vec<String>,
}

impl Script {
    fn add(&mut self, command: &str, reply: &str) {
        self.replies.push_back((command.into(), reply.into()));
    }
    fn start(model: &str, revision: &str, mode: &str) -> Self {
        let mut s = Self::default();
        s.add(
            "*IDN?",
            &format!("HEWLETT-PACKARD,{model},3542A01548,{revision}"),
        );
        s.add(":SYSTem:LANGuage?", mode);
        s.add(":SYSTem:ERRor?", "+0,\"No error\"");
        s
    }
}

impl Link for Script {
    fn command(&mut self, command: &str) -> Result<String> {
        self.sent.push(command.into());
        let (expected, reply) = self.replies.pop_front().context("unexpected command")?;
        ensure!(expected == command, "expected {expected}, got {command}");
        ensure!(reply != "FAIL", "simulated lost connection");
        Ok(reply)
    }
    fn settle(&mut self) -> Result<()> {
        Ok(())
    }
    fn take_strays(&mut self) -> Vec<ErrorEntry> {
        Vec::new()
    }
    fn take_queued(&mut self) -> Result<Vec<ErrorEntry>> {
        let mut taken = Vec::new();
        loop {
            let entry = error_entry(&self.command(":SYSTem:ERRor?")?)?;
            if entry.is_empty() {
                return Ok(taken);
            }
            taken.push(entry);
        }
    }
}

#[test]
fn validates_audited_images_and_rejects_corruption_and_chip_files() {
    Firmware::validate(DUMP.to_vec()).unwrap();
    let mut changed = DUMP.to_vec();
    changed[PRIMARY_START] ^= 1;
    assert!(matches!(
        Firmware::validate(changed),
        Err(ImageError::Unknown(_))
    ));
    assert!(matches!(
        Firmware::validate(DUMP[..PRIMARY_START].to_vec()),
        Err(ImageError::Size(_))
    ));
    for name in [
        "z3805a-3543b.bin",
        "z3805a-1.01.03.bin",
        "58503a-3633.bin",
        "58503a-3704.bin",
        "z3816a-4001.bin",
    ] {
        let bytes = std::fs::read(format!(
            "{}/../../third_party/firmware/images/{name}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        Firmware::validate(bytes).unwrap();
    }
}

/// Each catalog image's file.
const AUDITED: &[&str] = &[
    "z3801a-3543.bin",
    "z3805a-3543b.bin",
    "z3805a-1.01.03.bin",
    "58503a-3633.bin",
    "58503a-3704.bin",
    "z3816a-4001.bin",
];

fn image(name: &str) -> Vec<u8> {
    std::fs::read(format!(
        "{}/../../third_party/firmware/images/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

/// Bytes that are no catalog image, nor any image at all.
fn arbitrary() -> Vec<u8> {
    (0..IMAGE_SIZE)
        .map(|n| u8::try_from(n * 7 % 251).unwrap())
        .collect()
}

/// `bytes` as an image the catalog lacks, taken under `--experimental`.
fn given(bytes: Vec<u8>) -> Given {
    match Image::load(bytes, true).unwrap() {
        Image::Given(given) => given,
        Image::Catalog(firmware) => panic!("{} is in the catalog", firmware.sha256),
    }
}

#[test]
fn experimental_flag_takes_any_full_size_image_and_only_with_it() {
    for bytes in [arbitrary(), vec![0; IMAGE_SIZE], image("z3815a-4010.bin")] {
        assert!(matches!(
            Image::load(bytes.clone(), false),
            Err(ImageError::Unknown(_))
        ));
        assert_eq!(given(bytes.clone()).bytes(), bytes);
    }
}

#[test]
fn experimental_flag_loads_catalog_images_as_without_it() {
    for name in AUDITED {
        let [Image::Catalog(with), Image::Catalog(without)] =
            [true, false].map(|experimental| Image::load(image(name), experimental).unwrap())
        else {
            panic!("{name} is not loaded as a catalog image");
        };
        assert!(std::ptr::eq(with.profile, without.profile), "{name}");
        assert_eq!(with.sha256, without.sha256, "{name}");
    }
}

#[test]
fn an_image_of_another_size_is_refused_with_or_without_the_flag() {
    for size in [0, IMAGE_SIZE / 2, IMAGE_SIZE + 1] {
        for experimental in [false, true] {
            let error = Image::load(vec![0; size], experimental).unwrap_err();
            assert!(matches!(error, ImageError::Size(got) if got == size));
            let message = error.to_string();
            assert!(
                message.contains("512 KiB") && message.contains(&size.to_string()),
                "{message}"
            );
        }
    }
}

#[test]
fn chip_dumps_join_in_their_labeled_order_and_split_back_and_swaps_are_told() {
    let chips = split(DUMP).unwrap();
    assert!(chips.iter().all(|chip| chip.len() == DUMP.len() / 4));
    let image = join(&chips).unwrap();
    assert_eq!(image, DUMP);
    assert!(examine(&image).sound);
    Firmware::validate(image).unwrap();
    let [chip_1l, chip_1m, chip_2l, chip_2m] = chips;
    // Lanes swapped within a pair keep the lane sums, so the reset
    // vector is the check that catches it.
    let lanes_swapped = join(&[
        chip_1m.clone(),
        chip_1l.clone(),
        chip_2l.clone(),
        chip_2m.clone(),
    ])
    .unwrap();
    Layout::AmdLanes.verify(&lanes_swapped).unwrap();
    let told = examine(&lanes_swapped);
    assert!(!told.sound);
    assert!(
        told.lines[0].contains("pair 1 look swapped"),
        "{:?}",
        told.lines
    );
    let pairs_swapped = join(&[
        chip_2l.clone(),
        chip_2m.clone(),
        chip_1l.clone(),
        chip_1m.clone(),
    ])
    .unwrap();
    assert!(matches!(
        Layout::AmdLanes.verify(&pairs_swapped),
        Err(ImageError::Checksum { .. })
    ));
    let told = examine(&pairs_swapped);
    assert!(!told.sound);
    assert!(
        told.lines[1].contains("pairs 1 and 2 look swapped"),
        "{:?}",
        told.lines
    );
    assert!(join(&[chip_1l[1..].to_vec(), chip_1m, chip_2l, chip_2m]).is_err());
    assert!(split(&DUMP[1..]).is_err());
}

#[test]
fn records_cover_only_primary_and_have_valid_counts_and_checksums() {
    let firmware = Firmware::validate(DUMP.to_vec()).unwrap();
    let mut reconstructed = Vec::new();
    for (address, record) in firmware.records() {
        let bytes: Vec<u8> = (2..record.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&record[i..i + 2], 16).unwrap())
            .collect();
        assert_eq!(usize::from(bytes[0]), bytes.len() - 1);
        assert_eq!(bytes.iter().fold(0u8, |s, b| s.wrapping_add(*b)), 255);
        assert_eq!(
            (usize::from(bytes[1]) << 16) | (usize::from(bytes[2]) << 8) | usize::from(bytes[3]),
            address
        );
        reconstructed.extend_from_slice(&bytes[4..bytes.len() - 1]);
    }
    assert_eq!(reconstructed, DUMP[PRIMARY_START..]);
    assert_eq!(
        srecord(Layout::AmdLanes, PRIMARY_START, &[0x12, 0x34]),
        "S2060100001234B2"
    );
}

#[test]
fn check_only_never_changes_language_or_flash() {
    let mut s = Script::start("Z3801A", "3543-A", "PRIMARY");
    flash(
        &mut s,
        &Firmware::validate(DUMP.to_vec()).unwrap(),
        false,
        None,
    )
    .unwrap();
    assert!(s.replies.is_empty());
    assert!(s.sent.iter().all(|c| c.ends_with('?')));
}

#[test]
fn mismatches_stop_before_installer_or_erase() {
    let firmware = Firmware::validate(DUMP.to_vec()).unwrap();
    for (model, rev, serial) in [
        ("Z3805A", "3543B-A", "3542A01548"),
        ("Z3801A", "unknown-A", "3542A01548"),
        ("Z3801A", "3543-A", "wrong"),
    ] {
        let mut s = Script::start(model, rev, "PRIMARY");
        assert!(flash(&mut s, &firmware, true, Some(serial)).is_err());
        assert_eq!(s.sent, ["*IDN?"]);
    }
}

fn installer_from(mode: Mode) -> Script {
    let mut s = match mode {
        Mode::Primary => Script::start("Z3801A", "3543-A", "PRIMARY"),
        Mode::Installer => Script::start("Z3801A", "Peru-A", "INSTALL"),
    };
    if mode == Mode::Primary {
        s.add(":SYSTem:LANGuage \"INSTALL\"", "");
    }
    s.add("*IDN?", "HEWLETT-PACKARD,Z3801A,3542A01548,Peru-A");
    s.add(":SYSTem:LANGuage?", "INSTALL");
    s.add(":SYSTem:ERRor?", "+0,\"No error\"");
    s.add(":DIAGnostic:ERASe", "");
    s
}

#[test]
fn erase_failure_never_downloads_or_reboots() {
    let mut s = installer_from(Mode::Installer);
    s.add(":DIAGnostic:ERASe?", "+0");
    assert!(
        flash(
            &mut s,
            &Firmware::validate(DUMP.to_vec()).unwrap(),
            true,
            Some("3542A01548")
        )
        .is_err()
    );
    assert!(s.replies.is_empty());
    assert_eq!(s.sent.last().unwrap(), ":DIAGnostic:ERASe?");
}

#[test]
fn download_failure_never_retries_or_reboots() {
    let firmware = Firmware::validate(DUMP.to_vec()).unwrap();
    let mut s = installer_from(Mode::Installer);
    s.add(":DIAGnostic:ERASe?", "+1");
    s.add(":SYSTem:ERRor?", "+0,\"No error\"");
    s.add(
        &format!(
            ":DIAGnostic:DOWNload \"{}\"",
            firmware.records().next().unwrap().1
        ),
        "FAIL",
    );
    assert!(flash(&mut s, &firmware, true, Some("3542A01548")).is_err());
    assert!(s.replies.is_empty());
    assert!(s.sent.last().unwrap().starts_with(":DIAGnostic:DOWNload "));
}

fn full_transfer(firmware: &Firmware, start: Mode, finish: Mode) -> Script {
    let mut s = installer_from(start);
    s.add(":DIAGnostic:ERASe?", "+1");
    s.add(":SYSTem:ERRor?", "+0,\"No error\"");
    for (_, record) in firmware.records() {
        s.add(&format!(":DIAGnostic:DOWNload \"{record}\""), "");
        s.add(":SYSTem:ERRor?", "+0,\"No error\"");
    }
    s.add(":SYSTem:ERRor?", "+0,\"No error\"");
    s.add(":SYSTem:LANGuage \"PRIMARY\"", "");
    let final_queries = match finish {
        Mode::Primary => Script::start("Z3801A", "3543-A", "PRIMARY"),
        Mode::Installer => Script::start("Z3801A", "Peru-A", "INSTALL"),
    };
    s.replies.extend(final_queries.replies.into_iter().take(2));
    s
}

#[test]
fn primary_and_recovery_program_every_record() {
    let firmware = Firmware::validate(DUMP.to_vec()).unwrap();
    for mode in [Mode::Primary, Mode::Installer] {
        let mut s = full_transfer(&firmware, mode, Mode::Primary);
        flash(&mut s, &firmware, true, Some("3542A01548")).unwrap();
        assert!(s.replies.is_empty());
    }
}

#[test]
fn failed_boot_is_not_reported_as_success() {
    let firmware = Firmware::validate(DUMP.to_vec()).unwrap();
    let mut s = full_transfer(&firmware, Mode::Primary, Mode::Installer);
    assert!(flash(&mut s, &firmware, true, Some("3542A01548")).is_err());
    assert!(s.replies.is_empty());
}

#[test]
fn simulator_upgrades_and_downgrades_preserving_the_original_installer() {
    let a3633 = include_bytes!("../../../../third_party/firmware/images/58503a-3633.bin");
    let a3704 = include_bytes!("../../../../third_party/firmware/images/58503a-3704.bin");
    // The Z3805A's Oncore and Furuno images, both ways: the way back
    // must be open whichever is running.
    let z3543b = include_bytes!("../../../../third_party/firmware/images/z3805a-3543b.bin");
    let z1_01_03 = include_bytes!("../../../../third_party/firmware/images/z3805a-1.01.03.bin");
    for (original, candidate) in [
        (a3633, a3704),
        (a3704, a3633),
        (z1_01_03, z3543b),
        (z3543b, z1_01_03),
    ] {
        let original_firmware = Firmware::validate(original.to_vec()).unwrap();
        let firmware = Firmware::validate(candidate.to_vec()).unwrap();
        let transport = simulated(&original_firmware, original.to_vec(), FlashLayout::AmdLanes);
        let mut session = session(transport.clone());
        flash(&mut session, &firmware, true, Some("3542A01548")).unwrap();
        assert_eq!(
            session
                .query("*IDN?")
                .unwrap()
                .one_line("identity")
                .unwrap(),
            format!(
                "HEWLETT-PACKARD,{},3542A01548,{}-A",
                firmware.profile.model, firmware.profile.revision
            )
        );
        let receiver = transport.receiver().lock().unwrap();
        let installer = receiver.installer.as_ref().unwrap();
        assert!(!installer.active);
        assert_eq!(installer.revision, original_firmware.profile.installer);
        let mut expected = original.to_vec();
        expected[PRIMARY_START..].copy_from_slice(&candidate[PRIMARY_START..]);
        assert_eq!(installer.flash, expected);
    }
}

#[test]
fn a_changed_suffix_does_not_hide_a_successful_upgrade_or_wrong_revision() {
    let firmware = Firmware::validate(
        include_bytes!("../../../../third_party/firmware/images/58503a-3704.bin").to_vec(),
    )
    .unwrap();
    for final_revision in ["3704-D", "3633-D"] {
        let mut script = full_transfer(&firmware, Mode::Primary, Mode::Primary);
        for ((_, reply), revision) in script
            .replies
            .iter_mut()
            .filter(|(command, _)| command == "*IDN?")
            .zip(["3633-C", "Oman-C", final_revision])
        {
            *reply = format!("HEWLETT-PACKARD,58503A,3542A01548,{revision}");
        }
        let result = flash(&mut script, &firmware, true, Some("3542A01548"));
        assert_eq!(result.is_ok(), final_revision == "3704-D", "{result:?}");
        assert!(script.replies.is_empty());
    }
}

#[test]
fn installer_transition_rejects_unknown_revisions_and_changed_suffixes() {
    let firmware = Firmware::validate(DUMP.to_vec()).unwrap();
    for revision in ["Unknown-A", "USA-A", "Peru-B"] {
        let mut script = Script::start("Z3801A", "3543-A", "PRIMARY");
        script.add(":SYSTem:LANGuage \"INSTALL\"", "");
        script.add(
            "*IDN?",
            &format!("HEWLETT-PACKARD,Z3801A,3542A01548,{revision}"),
        );
        if revision == "Peru-B" {
            script.add(":SYSTem:LANGuage?", "INSTALL");
        }
        assert!(flash(&mut script, &firmware, true, Some("3542A01548")).is_err());
        assert!(script.replies.is_empty());
        assert!(
            !script
                .sent
                .iter()
                .any(|command| command == ":DIAGnostic:ERASe")
        );
    }
}

#[test]
fn simulator_distinguishes_installer_headers_from_bad_data() {
    let firmware = Firmware::validate(DUMP.to_vec()).unwrap();
    let mut session = session(simulated(&firmware, DUMP.to_vec(), FlashLayout::AmdLanes));
    session.query(":SYSTem:LANGuage \"INSTALL\"").unwrap();
    for (command, expected_code) in [
        (":SYNChronization:TINTerval?", -113),
        (":DIAGnostic:DOWNload S2060100001234B2", -112),
        (":DIAGnostic:DOWNload invalid", -222),
        (":DIAGnostic:DOWNload \"S2060100001234B2", -222),
        (":DIAGnostic:DOWNload \"S206010000123400\"", -222),
    ] {
        let error = session.query(command).unwrap_err();
        assert!(
            matches!(error, SessionError::Device { code, .. } if code == expected_code),
            "{error}"
        );
    }
    assert!(
        session
            .query("*IDN?")
            .unwrap()
            .one_line("identity")
            .unwrap()
            .ends_with("Peru-A")
    );
}

#[test]
fn errors_from_before_stop_the_run_once_and_are_all_shown() {
    let firmware = Firmware::validate(DUMP.to_vec()).unwrap();
    for write in [false, true] {
        let transport = simulated(&firmware, DUMP.to_vec(), FlashLayout::AmdLanes);
        {
            let mut receiver = transport.receiver().lock().unwrap();
            receiver.queue_error(-113, "Undefined header");
            receiver.queue_error(-230, "Data corrupt or stale");
            receiver.queue_error(-222, "Data out of range");
        }
        let mut session = session(transport.clone());
        let error = flash(&mut session, &firmware, write, Some("3542A01548")).unwrap_err();
        let message = format!("{error:#}");
        for expected in [
            "-113 Undefined header",
            "-230 Data corrupt or stale",
            "-222 Data out of range",
            "run again",
        ] {
            assert!(message.contains(expected), "{message}");
        }
        // Nothing was erased, and the second run finds the queue empty.
        flash(&mut session, &firmware, false, Some("3542A01548")).unwrap();
        let receiver = transport.receiver().lock().unwrap();
        let installer = receiver.installer.as_ref().unwrap();
        assert!(!installer.active);
        assert_eq!(installer.flash, DUMP);
    }
}

#[test]
fn a_receiver_on_the_network_is_opened_checked_and_recorded() {
    flashed_on_the_network(Protocol::Raw);
}

#[test]
fn a_receiver_behind_rfc2217_is_opened_checked_and_recorded() {
    flashed_on_the_network(Protocol::Rfc2217);
}

/// A simulated receiver served as `protocol` speaks, at the line
/// settings the client opens it at, is flashed, and the session is
/// recorded.
fn flashed_on_the_network(protocol: Protocol) {
    let firmware = Firmware::validate(DUMP.to_vec()).unwrap();
    let transport = simulated(&firmware, DUMP.to_vec(), FlashLayout::AmdLanes);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let settings = Settings {
        device: protocol.device(address.to_string()),
        ..Settings::default()
    };
    let line = port_settings(settings.baud, settings.framing);
    let served = transport.clone();
    // One connection to find the settings, one for the session.
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let stream = stream.unwrap();
            match protocol {
                Protocol::Raw => serve(stream, served.clone()),
                Protocol::Rfc2217 => serve_rfc2217(stream, served.clone(), |_| Some(line)),
            }
            .unwrap();
        }
    });
    let config = Config {
        idle: Duration::from_millis(1),
        ..Config::default()
    };
    let transcript = std::env::temp_dir().join(format!(
        "smartclock-flash-test-{protocol:?}-{}.jsonl",
        std::process::id()
    ));
    let file = std::fs::File::create(&transcript).unwrap();
    let mut session = Session::new(open(&settings, &config, Some(file)).unwrap(), config);
    session.sync().unwrap();
    flash(&mut session, &firmware, false, Some("3542A01548")).unwrap();
    drop(session);
    let recorded = std::fs::read_to_string(&transcript).unwrap();
    std::fs::remove_file(&transcript).unwrap();
    assert!(recorded.contains("IDN"), "{recorded}");
    let receiver = transport.receiver().lock().unwrap();
    let installer = receiver.installer.as_ref().unwrap();
    assert!(!installer.active);
    assert_eq!(installer.flash, DUMP);
}

#[test]
fn a_stopped_write_names_a_new_transcript_for_the_rerun() {
    let args = |line: &str| {
        line.split(' ')
            .map(str::to_owned)
            .collect::<Vec<_>>()
            .into_iter()
    };
    assert_eq!(
        rerun(args("smartclock-cli --capture t.jsonl flash z.bin --write")),
        "smartclock-cli --capture t.jsonl.rerun flash z.bin --write"
    );
    assert_eq!(
        rerun(args("smartclock-cli --capture=t.jsonl flash z.bin")),
        "smartclock-cli --capture=t.jsonl.rerun flash z.bin"
    );
}

#[test]
fn an_image_checked_by_its_word_sum_is_split_and_joined_and_found_sound() {
    let image =
        include_bytes!("../../../../third_party/firmware/images/58503b-1.01.04.bin").to_vec();
    let told = examine(&image);
    assert!(told.sound, "{:?}", told.lines);
    assert!(told.lines[1].contains("word sum"), "{:?}", told.lines);
    assert_eq!(join(&split(&image).unwrap()).unwrap(), image);
}

#[test]
fn a_symmetricom_z3805a_on_1_01_03_checks_compatible_with_3543b() {
    let firmware = Firmware::validate(
        include_bytes!("../../../../third_party/firmware/images/z3805a-3543b.bin").to_vec(),
    )
    .unwrap();
    let mut script = Script::default();
    script.add("*IDN?", "SYMMETRICOM,Z3805A,3625A01418,1.01.03-A");
    script.add(":SYSTem:LANGuage?", "\"PRIMARY\"");
    script.add(":SYSTem:ERRor?", "+0,\"No error\"");
    flash(&mut script, &firmware, false, Some("3625A01418")).unwrap();
    assert!(script.replies.is_empty());
}

/// The debug console of a simulated receiver: it answers `rd` from the
/// receiver's flash and anything else with a bare prompt, and `halt`
/// hands the port back to the receiver's SCPI parser.
struct Console {
    receiver: SimTransport,
    /// Whether the console, not SCPI, has the port.
    at_console: bool,
    /// The line being sent, up to its carriage return.
    line: Vec<u8>,
    /// What the console has yet to send.
    reply: VecDeque<u8>,
}

impl Console {
    fn new(receiver: SimTransport) -> Self {
        Self {
            receiver,
            at_console: true,
            line: Vec::new(),
            reply: VecDeque::new(),
        }
    }

    /// The words `<address> <size> rd` prints, in hex.
    fn words(&self, request: &str) -> String {
        let (address, size) = request.split_once(' ').unwrap();
        let address = usize::from_str_radix(address, 16).unwrap();
        let size = usize::from_str_radix(size, 16).unwrap();
        let receiver = self.receiver.receiver().lock().unwrap();
        receiver.installer.as_ref().unwrap().flash[address..address + size]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|word| format!(" {:X}", u32::from_be_bytes(*word)))
            .collect()
    }
}

impl Write for Console {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if !self.at_console {
            return self.receiver.write(bytes);
        }
        for (at, &byte) in bytes.iter().enumerate() {
            if byte != b'\r' {
                self.line.push(byte);
                continue;
            }
            let line = String::from_utf8(std::mem::take(&mut self.line)).unwrap();
            if line == "halt" {
                self.at_console = false;
                self.receiver.write_all(&bytes[at + 1..])?;
                break;
            }
            if let Some(request) = line.strip_suffix(" rd") {
                let words = self.words(request);
                self.reply.extend(words.bytes());
            }
            self.reply.extend(b"p4th X > ");
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.receiver.flush()
    }
}

impl Read for Console {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if !self.at_console {
            return self.receiver.read(out);
        }
        self.reply.read(out)
    }
}

impl Transport for Console {
    fn describe(&self) -> String {
        "a simulated receiver's console".to_owned()
    }
}

#[test]
fn readback_compares_only_the_written_range() {
    // A 58503A upgraded from 3633 keeps the Oman installer, not the USA
    // one in the 3704 image.
    let original = image("58503a-3633.bin");
    let firmware = Firmware::validate(image("58503a-3704.bin")).unwrap();
    let written = firmware.written();
    assert_ne!(original[..written.start], firmware.bytes()[..written.start]);
    let transport = simulated(
        &Firmware::validate(original.clone()).unwrap(),
        original,
        FlashLayout::AmdLanes,
    );
    flash(
        &mut session(transport.clone()),
        &firmware,
        true,
        Some("3542A01548"),
    )
    .unwrap();
    let config = Config {
        idle: Duration::from_millis(1),
        ..Config::default()
    };
    readback(
        Console::new(transport.clone()),
        Target::from(&firmware),
        config.clone(),
    )
    .unwrap();
    transport
        .receiver()
        .lock()
        .unwrap()
        .installer
        .as_mut()
        .unwrap()
        .flash[written.start + RECORD_SIZE] ^= 1;
    let error = readback(Console::new(transport), Target::from(&firmware), config).unwrap_err();
    let message = format!("{error:#}");
    assert!(
        message.contains("differs") && message.contains(&format!("{:#x}", written.start)),
        "{message}"
    );
}

#[test]
fn an_image_the_catalog_lacks_passes_any_catalog_unit_but_not_another_serial() {
    let image = given(arbitrary());
    for (model, revision) in [("Z3801A", "3543-A"), ("58503A", "3704-A")] {
        let mut script = Script::start(model, revision, "PRIMARY");
        flash(&mut script, &image, false, Some("3542A01548")).unwrap();
        assert!(script.replies.is_empty());
        let mut script = Script::start(model, revision, "PRIMARY");
        assert!(flash(&mut script, &image, true, Some("wrong")).is_err());
        assert_eq!(script.sent, ["*IDN?"]);
    }
    // A unit of a catalog model running a revision the catalog lacks
    // checks, its layout left to the installer a write enters.
    let mut script = Script::start("58503A", "3705-A", "PRIMARY");
    let outcome = flash(&mut script, &image, false, Some("3542A01548")).unwrap();
    assert!(script.replies.is_empty());
    assert_eq!(outcome.overridden, [UNLISTED_3705]);
}

#[test]
fn simulator_writes_an_image_the_catalog_lacks_and_reads_it_back() {
    let original = image("58503a-3704.bin");
    let original_firmware = Firmware::validate(original.clone()).unwrap();
    let mut bytes = arbitrary();
    // The unit boots only a primary whose boot checksums pass.
    Layout::AmdLanes.seal(&mut bytes);
    let written = Target::new(&bytes, Layout::AmdLanes).written();
    let image = given(bytes.clone());
    let transport = simulated(&original_firmware, original.clone(), FlashLayout::AmdLanes);
    let mut session = session(transport.clone());
    let layout = flash(&mut session, &image, true, Some("3542A01548"))
        .unwrap()
        .layout;
    assert_eq!(layout, Layout::AmdLanes);
    // No revision string in the image, so none in the identity.
    assert_eq!(
        session
            .query("*IDN?")
            .unwrap()
            .one_line("identity")
            .unwrap(),
        "HEWLETT-PACKARD,58503A,3542A01548,-A"
    );
    {
        let receiver = transport.receiver().lock().unwrap();
        let installer = receiver.installer.as_ref().unwrap();
        assert!(!installer.active);
        assert_eq!(installer.flash[..written.start], original[..written.start]);
        assert_eq!(installer.flash[written.clone()], bytes[written.clone()]);
    }
    let note = boot_differs(&bytes, &A58503_3704).unwrap();
    assert!(
        note.contains("0x00000..0x0ffff") && note.contains("USA") && note.contains("not written"),
        "{note}"
    );
    assert_eq!(boot_differs(&original, &A58503_3704), None);
    let config = Config {
        idle: Duration::from_millis(1),
        ..Config::default()
    };
    readback(
        Console::new(transport.clone()),
        Target::new(image.bytes(), layout),
        config.clone(),
    )
    .unwrap();
    transport
        .receiver()
        .lock()
        .unwrap()
        .installer
        .as_mut()
        .unwrap()
        .flash[written.start + RECORD_SIZE] ^= 1;
    let error = readback(
        Console::new(transport),
        Target::new(image.bytes(), layout),
        config,
    )
    .unwrap_err();
    assert!(format!("{error:#}").contains("differs"), "{error:#}");
}

/// The 58503A 3704 written over the 3633 on a unit whose new primary
/// queues `start_errors` as it starts, and the unit after.
fn upgraded(start_errors: &[(i32, &str)]) -> (Result<super::Outcome>, SimTransport) {
    let old = Firmware::validate(image("58503a-3633.bin")).unwrap();
    let new = Firmware::validate(image("58503a-3704.bin")).unwrap();
    let transport = simulated(&old, image("58503a-3633.bin"), FlashLayout::AmdLanes);
    transport
        .receiver()
        .lock()
        .unwrap()
        .installer
        .as_mut()
        .unwrap()
        .start_errors = start_errors
        .iter()
        .map(|(code, message)| (*code, (*message).to_owned()))
        .collect();
    let outcome = flash(
        &mut session(transport.clone()),
        &new,
        true,
        Some("3542A01548"),
    );
    (outcome, transport)
}

/// The first start's -315, no settings of its own, does not fail the
/// write: it is noted, and the readback goes on.
#[test]
fn a_first_start_that_lost_the_settings_is_noted_and_the_run_goes_on() {
    let (outcome, transport) = upgraded(&[(-315, "Configuration memory lost")]);
    let outcome = outcome.unwrap();
    assert!(outcome.defaulted);
    assert_eq!(outcome.booted.unwrap().firmware, "3704-A");
    let bytes = image("58503a-3704.bin");
    readback(
        Console::new(transport),
        Target::new(&bytes, outcome.layout),
        Config {
            idle: Duration::from_millis(1),
            ..Config::default()
        },
    )
    .unwrap();
    let (quiet, _) = upgraded(&[]);
    assert!(!quiet.unwrap().defaulted);
}

/// Any other error of the first start, alone or beside -315, in either
/// order, fails the run.
#[test]
fn a_first_start_with_any_other_error_fails() {
    const LOST: (i32, &str) = (-315, "Configuration memory lost");
    const OTHER: (i32, &str) = (-330, "Self-test failed");
    for errors in [&[OTHER][..], &[LOST, OTHER], &[OTHER, LOST]] {
        let (outcome, _) = upgraded(errors);
        let error = format!("{:#}", outcome.unwrap_err());
        assert!(error.contains("-330"), "{error}");
    }
}

/// -315 before the write, or from a command of the write, fails as any
/// error does.
#[test]
fn a_lost_configuration_before_the_first_start_fails() {
    const LOST: &str = "-315,\"Configuration memory lost\"";
    let firmware = Firmware::validate(DUMP.to_vec()).unwrap();
    let transport = simulated(&firmware, DUMP.to_vec(), FlashLayout::AmdLanes);
    transport
        .receiver()
        .lock()
        .unwrap()
        .queue_error(-315, "Configuration memory lost");
    let error = flash(&mut session(transport), &firmware, true, Some("3542A01548")).unwrap_err();
    assert!(format!("{error:#}").contains("-315"), "{error:#}");

    let mut script = installer_from(Mode::Installer);
    script.add(":DIAGnostic:ERASe?", "+1");
    script.add(":SYSTem:ERRor?", LOST);
    let error = flash(&mut script, &firmware, true, Some("3542A01548")).unwrap_err();
    assert!(format!("{error:#}").contains("-315"), "{error:#}");
    assert!(!script.sent.iter().any(|sent| sent.contains("DOWNload")));
}

/// A new primary that says it lost the settings but does not boot as the
/// image is not noted but fails.
#[test]
fn a_lost_configuration_does_not_hide_an_image_that_did_not_boot() {
    let bytes = image("58503a-3704.bin");
    let given = given(arbitrary());
    let transport = simulated(
        &Firmware::validate(bytes.clone()).unwrap(),
        bytes,
        FlashLayout::AmdLanes,
    );
    transport
        .receiver()
        .lock()
        .unwrap()
        .installer
        .as_mut()
        .unwrap()
        .start_errors = vec![(-315, "Configuration memory lost".to_owned())];
    assert!(flash(&mut session(transport), &given, true, Some("3542A01548")).is_err());
}

#[test]
fn an_image_the_catalog_lacks_that_does_not_boot_is_written_and_the_run_fails() {
    let original = image("58503a-3704.bin");
    let bytes = arbitrary();
    let transport = simulated(
        &Firmware::validate(original.clone()).unwrap(),
        original,
        FlashLayout::AmdLanes,
    );
    let error = flash(
        &mut session(transport.clone()),
        &given(bytes.clone()),
        true,
        Some("3542A01548"),
    )
    .unwrap_err();
    assert!(format!("{error:#}").contains("did not boot"), "{error:#}");
    let receiver = transport.receiver().lock().unwrap();
    let installer = receiver.installer.as_ref().unwrap();
    assert!(installer.active);
    assert_eq!(installer.flash[PRIMARY_START..], bytes[PRIMARY_START..]);
}

#[test]
fn every_catalog_profile_of_a_model_has_one_flash_layout() {
    for profile in PROFILES {
        assert!(
            PROFILES
                .iter()
                .filter(|other| other.model == profile.model)
                .all(|other| other.layout == profile.layout),
            "{}",
            profile.model
        );
    }
}

#[test]
fn simulator_writes_an_image_the_catalog_lacks_above_the_z3816a_writable_start() {
    let original = image("z3816a-4001.bin");
    let mut bytes = arbitrary();
    Layout::IntelWords.seal(&mut bytes);
    let transport = simulated(
        &Firmware::validate(original.clone()).unwrap(),
        original.clone(),
        FlashLayout::IntelWords,
    );
    let outcome = flash(
        &mut session(transport.clone()),
        &given(bytes.clone()),
        true,
        Some("3542A01548"),
    )
    .unwrap();
    assert_eq!(outcome.layout, Layout::IntelWords);
    let start = Layout::IntelWords.primary_start();
    assert!(
        Target::new(&bytes, outcome.layout)
            .records()
            .all(|(address, _)| address >= start)
    );
    let receiver = transport.receiver().lock().unwrap();
    let installer = receiver.installer.as_ref().unwrap();
    assert!(!installer.active);
    assert_eq!(installer.flash[..start], original[..start]);
    assert_eq!(installer.flash[start..], bytes[start..]);
    let z3816a = PROFILES
        .iter()
        .find(|profile| profile.model == "Z3816A")
        .unwrap();
    let note = boot_differs(&bytes, z3816a).unwrap();
    assert!(note.contains("0x00000..0x1ffff"), "{note}");
}

#[test]
fn simulator_round_trips_a_changed_58503a_image_and_the_stock_one() {
    let stock = image("58503a-3704.bin");
    // A change in the primary, its revision string kept, its boot
    // checksums sealed again.
    let mut changed = stock.clone();
    changed[IMAGE_SIZE / 2 + 0x100] ^= 1;
    Layout::AmdLanes.seal(&mut changed);
    assert!(matches!(
        Image::load(changed.clone(), false),
        Err(ImageError::Unknown(_))
    ));
    let firmware = Firmware::validate(stock.clone()).unwrap();
    let transport = simulated(&firmware, stock.clone(), FlashLayout::AmdLanes);
    let config = Config {
        idle: Duration::from_millis(1),
        ..Config::default()
    };
    let changed_image = given(changed.clone());
    let outcome = flash(
        &mut session(transport.clone()),
        &changed_image,
        true,
        Some("3542A01548"),
    )
    .unwrap();
    assert_eq!(
        outcome.booted.unwrap().to_string(),
        "HEWLETT-PACKARD,58503A,3542A01548,3704-A"
    );
    assert_eq!(boot_differs(&changed, &A58503_3704), None);
    readback(
        Console::new(transport.clone()),
        Target::new(changed_image.bytes(), outcome.layout),
        config.clone(),
    )
    .unwrap();
    assert_eq!(
        transport
            .receiver()
            .lock()
            .unwrap()
            .installer
            .as_ref()
            .unwrap()
            .flash,
        changed
    );
    let Image::Catalog(stock_firmware) = Image::load(stock.clone(), false).unwrap() else {
        panic!("the stock 3704 image is not in the catalog");
    };
    flash(
        &mut session(transport.clone()),
        &stock_firmware,
        true,
        Some("3542A01548"),
    )
    .unwrap();
    readback(
        Console::new(transport.clone()),
        Target::from(&stock_firmware),
        config,
    )
    .unwrap();
    assert_eq!(
        transport
            .receiver()
            .lock()
            .unwrap()
            .installer
            .as_ref()
            .unwrap()
            .flash,
        stock
    );
}

/// The line for the Z3805A's image on a 58503A.
const Z3805A_ON_58503A: &str = "--experimental: image is for Z3805A, receiver is model 58503A.";

#[test]
fn simulator_writes_a_catalog_image_of_another_model_and_its_layout_only_with_the_flag() {
    let stock = image("58503a-3704.bin");
    let other = image("z3805a-3543b.bin");
    let transport = simulated(
        &Firmware::validate(stock.clone()).unwrap(),
        stock.clone(),
        FlashLayout::AmdLanes,
    );
    let z3805a = Firmware::validate(other.clone()).unwrap();
    let error = flash(&mut session(transport.clone()), &z3805a, true, Some(SERIAL)).unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        "image is for Z3805A, receiver is HEWLETT-PACKARD,58503A,3542A01548,3704-A"
    );
    assert_eq!(
        transport
            .receiver()
            .lock()
            .unwrap()
            .installer
            .as_ref()
            .unwrap()
            .flash,
        stock
    );
    let flagged_z3805a = flagged(other.clone());
    let outcome = flash(
        &mut session(transport.clone()),
        Candidate::new(&flagged_z3805a, true),
        true,
        Some(SERIAL),
    )
    .unwrap();
    assert_eq!(outcome.overridden, [Z3805A_ON_58503A]);
    assert_eq!(outcome.layout, Layout::AmdLanes);
    // The simulated unit keeps its model and reports the image's revision.
    let booted = outcome.booted.unwrap();
    assert_eq!(
        booted.to_string(),
        "HEWLETT-PACKARD,58503A,3542A01548,3543B-A"
    );
    // The image's primary has a known exit, whatever model the unit reports.
    assert_eq!(no_exit_notice(Some(&Z3805A_3543B), &booted), None);
    assert_eq!(
        no_exit_notice(None, &booted).unwrap(),
        "No installer exit is known for 58503A 3543B: the readback leaves the console with \
         halt only, and a power cycle if that fails."
    );
    {
        let receiver = transport.receiver().lock().unwrap();
        let installer = receiver.installer.as_ref().unwrap();
        assert!(!installer.active);
        assert_eq!(installer.flash[..PRIMARY_START], stock[..PRIMARY_START]);
        assert_eq!(installer.flash[PRIMARY_START..], other[PRIMARY_START..]);
    }
    readback(
        Console::new(transport),
        Target::new(&other, outcome.layout),
        Config {
            idle: Duration::from_millis(1),
            ..Config::default()
        },
    )
    .unwrap();
}

#[test]
fn with_the_flag_a_unit_reporting_the_other_models_image_after_the_write_is_verified() {
    let z3805a = Firmware::validate(image("z3805a-3543b.bin")).unwrap();
    let flagged_z3805a = flagged(image("z3805a-3543b.bin"));
    for (after, booted) in [("3543B-A", true), ("3704-A", false)] {
        // The records sent are the Z3805A image's at the unit's layout.
        let mut script = full_transfer(&z3805a, Mode::Primary, Mode::Primary);
        answer_identities(
            &mut script,
            &[
                "HEWLETT-PACKARD,58503A,3542A01548,3704-A",
                "HEWLETT-PACKARD,58503A,3542A01548,USA-A",
                &format!("HEWLETT-PACKARD,Z3805A,3542A01548,{after}"),
            ],
        );
        let result = flash(
            &mut script,
            Candidate::new(&flagged_z3805a, true),
            true,
            Some(SERIAL),
        );
        assert!(script.replies.is_empty());
        if booted {
            let outcome = result.unwrap();
            assert_eq!(outcome.overridden, [Z3805A_ON_58503A]);
            assert_eq!(
                no_exit_notice(Some(&Z3805A_3543B), &outcome.booted.unwrap()),
                None
            );
        } else {
            assert_eq!(
                format!("{:#}", result.unwrap_err()),
                "primary did not boot after flashing: \
                 HEWLETT-PACKARD,Z3805A,3542A01548,3704-A; leave daemon stopped"
            );
        }
    }
}

#[test]
fn with_the_flag_the_model_after_install_must_be_the_one_before_for_another_models_image() {
    let flagged_z3805a = flagged(image("z3805a-3543b.bin"));
    let mut script = Script::start("58503A", "3704-A", "PRIMARY");
    script.add(":SYSTem:LANGuage \"INSTALL\"", "");
    script.add("*IDN?", "HEWLETT-PACKARD,Z3805A,3542A01548,Peru-A");
    let error = flash(
        &mut script,
        Candidate::new(&flagged_z3805a, true),
        true,
        Some(SERIAL),
    )
    .unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        "the unit reported model 58503A before INSTALL and Z3805A after: \
         HEWLETT-PACKARD,Z3805A,3542A01548,Peru-A"
    );
    assert!(script.replies.is_empty());
}

#[test]
fn a_catalog_image_of_another_layout_is_refused_with_or_without_the_flag_before_install() {
    for (name, model, revision, refusal) in [
        (
            "z3816a-4001.bin",
            "58503A",
            "3704-A",
            "image is for Z3816A, receiver is HEWLETT-PACKARD,58503A,3542A01548,3704-A",
        ),
        // A primary the catalog lacks has its model's layout.
        (
            "z3816a-4001.bin",
            "58503A",
            "3705-A",
            "image is for Z3816A, receiver is HEWLETT-PACKARD,58503A,3542A01548,3705-A",
        ),
        (
            "58503a-3704.bin",
            "Z3816A",
            "4001-A",
            "image is for 58503A, receiver is HEWLETT-PACKARD,Z3816A,3542A01548,4001-A",
        ),
    ] {
        let firmware = Firmware::validate(image(name)).unwrap();
        let mut script = Script::start(model, revision, "PRIMARY");
        let error = flash(&mut script, &firmware, true, Some(SERIAL)).unwrap_err();
        assert_eq!(format!("{error:#}"), refusal);
        assert_eq!(script.sent, ["*IDN?"]);
        let flagged_image = flagged(image(name));
        let mut script = Script::start(model, revision, "PRIMARY");
        let error = flash(
            &mut script,
            Candidate::new(&flagged_image, true),
            true,
            Some(SERIAL),
        )
        .unwrap_err();
        assert_eq!(format!("{error:#}"), "incompatible flash layout");
        assert_eq!(script.sent, ["*IDN?"]);
    }
}

#[test]
fn simulator_refuses_the_z3816a_image_on_a_58503a_with_or_without_the_flag() {
    let stock = image("58503a-3704.bin");
    let transport = simulated(
        &Firmware::validate(stock.clone()).unwrap(),
        stock.clone(),
        FlashLayout::AmdLanes,
    );
    for experimental in [false, true] {
        let z3816a = Image::load(image("z3816a-4001.bin"), experimental).unwrap();
        assert!(
            flash(
                &mut session(transport.clone()),
                Candidate::new(&z3816a, experimental),
                true,
                Some(SERIAL),
            )
            .is_err()
        );
    }
    let receiver = transport.receiver().lock().unwrap();
    let installer = receiver.installer.as_ref().unwrap();
    assert!(!installer.active);
    assert_eq!(installer.flash, stock);
}

#[test]
fn check_only_says_nothing_was_written_and_what_writes() {
    assert!(CHECKED_ONLY.contains("nothing was written"));
    assert!(CHECKED_ONLY.contains("--write writes"));
}

const SERIAL: &str = "3542A01548";

/// The line for a 58503A running 3705, which no catalog image is.
const UNLISTED_3705: &str = "--experimental: running firmware 3705-A is not in the catalog; a \
     write takes the flash layout from the installer it enters.";

/// `bytes`, a catalog image, as a run given `--experimental` loads it.
fn flagged(bytes: Vec<u8>) -> Image {
    let image = Image::load(bytes, true).unwrap();
    assert!(matches!(image, Image::Catalog(_)), "not a catalog image");
    image
}

/// The stock 58503A 3704 image with its revision string made 3705 and
/// its boot checksums sealed again: it boots reporting 3705.
fn a58503_3705() -> Vec<u8> {
    let mut bytes = image("58503a-3704.bin");
    let at = A58503_3704.revision_at;
    bytes[at..at + 4].copy_from_slice(b"3705");
    Layout::AmdLanes.seal(&mut bytes);
    bytes
}

/// Answer the script's `*IDN?`s, in order, with `identities`.
fn answer_identities(script: &mut Script, identities: &[&str]) {
    for ((_, reply), identity) in script
        .replies
        .iter_mut()
        .filter(|(command, _)| command == "*IDN?")
        .zip(identities)
    {
        *reply = (*identity).to_owned();
    }
}

#[test]
fn simulator_restores_stock_with_the_flag_after_an_image_the_catalog_lacks() {
    let stock = image("58503a-3704.bin");
    let changed = a58503_3705();
    let transport = simulated(
        &Firmware::validate(stock.clone()).unwrap(),
        stock.clone(),
        FlashLayout::AmdLanes,
    );
    let config = Config {
        idle: Duration::from_millis(1),
        ..Config::default()
    };
    let outcome = flash(
        &mut session(transport.clone()),
        &given(changed.clone()),
        true,
        Some(SERIAL),
    )
    .unwrap();
    assert_eq!(
        outcome.booted.unwrap().to_string(),
        "HEWLETT-PACKARD,58503A,3542A01548,3705-A"
    );
    // Without the flag the stock image is refused, the unit untouched.
    let Image::Catalog(stock_firmware) = Image::load(stock.clone(), false).unwrap() else {
        panic!("the stock 3704 image is not in the catalog");
    };
    let error = flash(
        &mut session(transport.clone()),
        &stock_firmware,
        true,
        Some(SERIAL),
    )
    .unwrap_err();
    assert!(
        format!("{error:#}").contains("unsupported running firmware or installer"),
        "{error:#}"
    );
    {
        let receiver = transport.receiver().lock().unwrap();
        let installer = receiver.installer.as_ref().unwrap();
        assert!(!installer.active);
        assert_eq!(installer.flash, changed);
    }
    let stock_image = flagged(stock.clone());
    let outcome = flash(
        &mut session(transport.clone()),
        Candidate::new(&stock_image, true),
        true,
        Some(SERIAL),
    )
    .unwrap();
    assert_eq!(outcome.overridden, [UNLISTED_3705]);
    assert_eq!(outcome.layout, Layout::AmdLanes);
    assert_eq!(
        outcome.booted.unwrap().to_string(),
        "HEWLETT-PACKARD,58503A,3542A01548,3704-A"
    );
    readback(
        Console::new(transport.clone()),
        Target::new(&stock, outcome.layout),
        config,
    )
    .unwrap();
    let receiver = transport.receiver().lock().unwrap();
    let installer = receiver.installer.as_ref().unwrap();
    assert!(!installer.active);
    assert_eq!(installer.flash, stock);
}

#[test]
fn without_the_flag_a_unit_running_firmware_the_catalog_lacks_is_refused_before_anything_is_sent() {
    let firmware = Firmware::validate(image("58503a-3704.bin")).unwrap();
    let mut script = Script::start("58503A", "3705-A", "PRIMARY");
    let error = flash(&mut script, &firmware, true, Some(SERIAL)).unwrap_err();
    assert!(
        format!("{error:#}").contains("unsupported running firmware or installer"),
        "{error:#}"
    );
    assert_eq!(script.sent, ["*IDN?"]);
}

#[test]
fn with_the_flag_an_installer_the_catalog_lacks_leaves_no_layout_and_is_refused() {
    let stock = flagged(image("58503a-3704.bin"));
    let mut script = Script::start("58503A", "3705-A", "PRIMARY");
    script.add(":SYSTem:LANGuage \"INSTALL\"", "");
    script.add("*IDN?", "HEWLETT-PACKARD,58503A,3542A01548,Unknown-A");
    script.add(":SYSTem:LANGuage?", "INSTALL");
    let error = flash(
        &mut script,
        Candidate::new(&stock, true),
        true,
        Some(SERIAL),
    )
    .unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        "this run sent :SYSTem:LANGuage \"INSTALL\" and the unit now reports language \
         INSTALL; :SYSTem:LANGuage \"PRIMARY\" returns it to its primary: installer not in \
         the catalog, so no flash layout to write: HEWLETT-PACKARD,58503A,3542A01548,Unknown-A"
    );
    assert!(script.replies.is_empty());
    assert!(
        !script
            .sent
            .iter()
            .any(|command| command == ":DIAGnostic:ERASe")
    );
}

#[test]
fn with_the_flag_a_model_the_catalog_lacks_is_refused_still() {
    let given_image = given(arbitrary());
    let mut script = Script::start("Z3815A", "4010-A", "PRIMARY");
    assert!(flash(&mut script, &given_image, true, Some(SERIAL)).is_err());
    assert_eq!(script.sent, ["*IDN?"]);
    let catalog_image = flagged(image("58503a-3704.bin"));
    let mut script = Script::start("Z3815A", "4010-A", "PRIMARY");
    let error = flash(
        &mut script,
        Candidate::new(&catalog_image, true),
        true,
        Some(SERIAL),
    )
    .unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        "unsupported running firmware or installer: HEWLETT-PACKARD,Z3815A,3542A01548,4010-A"
    );
    assert_eq!(script.sent, ["*IDN?"]);
}

/// Write the Z3801A catalog image through `script`, with and without the
/// flag; with it the run goes on past the one line `found`, and without
/// it is refused before erasing.
fn overridden_with_the_flag_only(script: impl Fn() -> Script, found: &str, refusal: &str) {
    let firmware = Firmware::validate(DUMP.to_vec()).unwrap();
    let image = flagged(DUMP.to_vec());
    let mut with = script();
    let outcome = flash(&mut with, Candidate::new(&image, true), true, Some(SERIAL)).unwrap();
    assert!(with.replies.is_empty());
    assert_eq!(outcome.overridden, [found]);
    let mut without = script();
    let error = flash(&mut without, &firmware, true, Some(SERIAL)).unwrap_err();
    assert_eq!(format!("{error:#}"), refusal);
    assert!(
        !without
            .sent
            .iter()
            .any(|command| command == ":DIAGnostic:ERASe")
    );
}

#[test]
fn with_the_flag_another_manufacturer_is_printed_and_the_write_goes_on() {
    let firmware = Firmware::validate(DUMP.to_vec()).unwrap();
    overridden_with_the_flag_only(
        || {
            let mut script = full_transfer(&firmware, Mode::Primary, Mode::Primary);
            answer_identities(
                &mut script,
                &[
                    "ACME,Z3801A,3542A01548,3543-A",
                    "ACME,Z3801A,3542A01548,Peru-A",
                    "ACME,Z3801A,3542A01548,3543-A",
                ],
            );
            script
        },
        "--experimental: manufacturer ACME is not HEWLETT-PACKARD or SYMMETRICOM.",
        "image is for Z3801A, receiver is ACME,Z3801A,3542A01548,3543-A",
    );
}

#[test]
fn with_the_flag_a_changed_installer_suffix_is_printed_and_the_write_goes_on() {
    let firmware = Firmware::validate(DUMP.to_vec()).unwrap();
    overridden_with_the_flag_only(
        || {
            let mut script = full_transfer(&firmware, Mode::Primary, Mode::Primary);
            answer_identities(
                &mut script,
                &[
                    "HEWLETT-PACKARD,Z3801A,3542A01548,3543-A",
                    "HEWLETT-PACKARD,Z3801A,3542A01548,Peru-B",
                    "HEWLETT-PACKARD,Z3801A,3542A01548,3543-B",
                ],
            );
            script
        },
        "--experimental: revision suffix changed from A to B on entering the installer: \
         HEWLETT-PACKARD,Z3801A,3542A01548,Peru-B.",
        "unexpected installer: HEWLETT-PACKARD,Z3801A,3542A01548,Peru-B",
    );
}

#[test]
fn with_the_flag_a_language_that_disagrees_is_printed_and_the_write_goes_on() {
    let firmware = Firmware::validate(DUMP.to_vec()).unwrap();
    // The primary's revision, answering as the installer: the language
    // answered decides that no INSTALL is sent.
    overridden_with_the_flag_only(
        || {
            let mut script = full_transfer(&firmware, Mode::Installer, Mode::Primary);
            answer_identities(&mut script, &["HEWLETT-PACKARD,Z3801A,3542A01548,3543-A"]);
            script
        },
        "--experimental: identity and language disagree: \
         HEWLETT-PACKARD,Z3801A,3542A01548,3543-A, INSTALL.",
        "identity and language disagree: HEWLETT-PACKARD,Z3801A,3542A01548,3543-A, INSTALL",
    );
}

#[test]
fn with_the_flag_an_error_queued_before_the_run_is_printed_and_the_check_goes_on() {
    let script = || {
        let mut script = Script::default();
        script.add("*IDN?", "HEWLETT-PACKARD,Z3801A,3542A01548,3543-A");
        script.add(":SYSTem:LANGuage?", "PRIMARY");
        script.add(":SYSTem:ERRor?", "-113,\"Undefined header\"");
        script.add(":SYSTem:ERRor?", "+0,\"No error\"");
        script
    };
    let image = flagged(DUMP.to_vec());
    let mut with = script();
    let outcome = flash(&mut with, Candidate::new(&image, true), false, Some(SERIAL)).unwrap();
    assert!(with.replies.is_empty());
    assert_eq!(
        outcome.overridden,
        ["--experimental: the receiver held errors from before this run: -113 Undefined header."]
    );
    let error = flash(
        &mut script(),
        &Firmware::validate(DUMP.to_vec()).unwrap(),
        false,
        Some(SERIAL),
    )
    .unwrap_err();
    assert!(
        format!("{error:#}").contains("preflight error check failed"),
        "{error:#}"
    );
}

#[test]
fn simulator_with_the_flag_writes_past_errors_from_before_the_run() {
    let transport = simulated(
        &Firmware::validate(DUMP.to_vec()).unwrap(),
        DUMP.to_vec(),
        FlashLayout::AmdLanes,
    );
    {
        let mut receiver = transport.receiver().lock().unwrap();
        receiver.queue_error(-113, "Undefined header");
        receiver.queue_error(-230, "Data corrupt or stale");
        receiver.queue_error(-222, "Data out of range");
    }
    let image = flagged(DUMP.to_vec());
    let outcome = flash(
        &mut session(transport.clone()),
        Candidate::new(&image, true),
        true,
        Some(SERIAL),
    )
    .unwrap();
    assert_eq!(
        outcome.overridden,
        [
            "--experimental: the receiver held errors from before this run: -113 Undefined \
             header; -230 Data corrupt or stale; -222 Data out of range."
        ]
    );
    let receiver = transport.receiver().lock().unwrap();
    let installer = receiver.installer.as_ref().unwrap();
    assert!(!installer.active);
    assert_eq!(installer.flash, DUMP);
}

#[test]
fn with_the_flag_serial_post_write_and_write_time_failures_still_refuse() {
    let firmware = Firmware::validate(DUMP.to_vec()).unwrap();
    let image = flagged(DUMP.to_vec());
    let run = |script: &mut Script| flash(script, Candidate::new(&image, true), true, Some(SERIAL));
    let message = |script: &mut Script| format!("{:#}", run(script).unwrap_err());

    let mut script = Script::start("Z3801A", "3543-A", "PRIMARY");
    let error = flash(
        &mut script,
        Candidate::new(&image, true),
        true,
        Some("wrong"),
    )
    .unwrap_err();
    assert!(
        format!("{error:#}").contains("serial mismatch"),
        "{error:#}"
    );
    assert_eq!(script.sent, ["*IDN?"]);

    let mut script = full_transfer(&firmware, Mode::Primary, Mode::Installer);
    assert!(message(&mut script).contains("did not boot"));
    assert!(script.replies.is_empty());

    let mut script = full_transfer(&firmware, Mode::Primary, Mode::Primary);
    answer_identities(
        &mut script,
        &[
            "HEWLETT-PACKARD,Z3801A,3542A01548,3543-A",
            "HEWLETT-PACKARD,Z3801A,3542A01548,Peru-A",
            "HEWLETT-PACKARD,Z3801A,9999A99999,3543-A",
        ],
    );
    assert!(message(&mut script).contains("serial mismatch"));

    let mut script = installer_from(Mode::Installer);
    script.add(":DIAGnostic:ERASe?", "+0");
    assert!(message(&mut script).contains("erase verification failed"));
    assert!(script.replies.is_empty());

    let mut script = installer_from(Mode::Installer);
    script.add(":DIAGnostic:ERASe?", "+1");
    script.add(":SYSTem:ERRor?", "+0,\"No error\"");
    script.add(
        &format!(
            ":DIAGnostic:DOWNload \"{}\"",
            firmware.records().next().unwrap().1
        ),
        "",
    );
    script.add(":SYSTem:ERRor?", "-222,\"Data out of range\"");
    assert!(message(&mut script).contains("checking record at 0x10000"));
    assert!(script.replies.is_empty());
}

#[test]
fn a_unit_that_stays_in_its_primary_after_install_is_refused_as_such_with_or_without_the_flag() {
    let given_image = given(arbitrary());
    let firmware = Firmware::validate(DUMP.to_vec()).unwrap();
    for (model, revision, candidate) in [
        ("Z3801A", "3543-A", Candidate::from(&given_image)),
        ("58503A", "3705-A", Candidate::from(&given_image)),
        ("Z3801A", "3543-A", Candidate::from(&firmware)),
    ] {
        let identity = format!("HEWLETT-PACKARD,{model},3542A01548,{revision}");
        let mut script = Script::start(model, revision, "PRIMARY");
        script.add(":SYSTem:LANGuage \"INSTALL\"", "");
        script.add("*IDN?", &identity);
        script.add(":SYSTem:LANGuage?", "PRIMARY");
        let error = flash(&mut script, candidate, true, Some(SERIAL)).unwrap_err();
        assert_eq!(
            format!("{error:#}"),
            format!(
                "this run sent :SYSTem:LANGuage \"INSTALL\" and the unit still reports language \
                 PRIMARY: {identity}; nothing was erased"
            )
        );
        assert!(script.replies.is_empty());
        assert_eq!(
            script
                .sent
                .iter()
                .filter(|command| !command.ends_with('?'))
                .collect::<Vec<_>>(),
            [":SYSTem:LANGuage \"INSTALL\""]
        );
    }
}

#[test]
fn a_unit_that_reports_another_model_after_install_is_refused() {
    let image = given(arbitrary());
    let mut script = Script::start("Z3801A", "3543-A", "PRIMARY");
    script.add(":SYSTem:LANGuage \"INSTALL\"", "");
    script.add("*IDN?", "HEWLETT-PACKARD,Z3805A,3542A01548,Peru-A");
    let error = flash(&mut script, &image, true, Some(SERIAL)).unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        "the unit reported model Z3801A before INSTALL and Z3805A after: \
         HEWLETT-PACKARD,Z3805A,3542A01548,Peru-A"
    );
    assert!(script.replies.is_empty());
}

#[test]
fn with_the_flag_a_primary_answering_as_the_installer_is_written_through_erase() {
    let firmware = Firmware::validate(DUMP.to_vec()).unwrap();
    let image = flagged(DUMP.to_vec());
    // The primary's revision with language INSTALL, before and after.
    let mut script = full_transfer(&firmware, Mode::Installer, Mode::Primary);
    answer_identities(
        &mut script,
        &[
            "HEWLETT-PACKARD,Z3801A,3542A01548,3543-A",
            "HEWLETT-PACKARD,Z3801A,3542A01548,3543-A",
        ],
    );
    let outcome = flash(
        &mut script,
        Candidate::new(&image, true),
        true,
        Some(SERIAL),
    )
    .unwrap();
    assert!(script.replies.is_empty());
    assert_eq!(
        outcome.overridden,
        ["--experimental: identity and language disagree: \
          HEWLETT-PACKARD,Z3801A,3542A01548,3543-A, INSTALL."]
    );
    assert!(
        !script
            .sent
            .iter()
            .any(|command| command == ":SYSTem:LANGuage \"INSTALL\"")
    );
    assert!(
        script
            .sent
            .iter()
            .any(|command| command == ":DIAGnostic:ERASe")
    );
}

#[test]
fn simulator_writes_an_image_the_catalog_lacks_over_a_primary_the_catalog_lacks() {
    let stock = image("58503a-3704.bin");
    let transport = simulated(
        &Firmware::validate(stock.clone()).unwrap(),
        stock.clone(),
        FlashLayout::AmdLanes,
    );
    flash(
        &mut session(transport.clone()),
        &given(a58503_3705()),
        true,
        Some(SERIAL),
    )
    .unwrap();
    let mut bytes = arbitrary();
    Layout::AmdLanes.seal(&mut bytes);
    let outcome = flash(
        &mut session(transport.clone()),
        &given(bytes.clone()),
        true,
        Some(SERIAL),
    )
    .unwrap();
    assert_eq!(outcome.overridden, [UNLISTED_3705]);
    assert_eq!(outcome.layout, Layout::AmdLanes);
    let receiver = transport.receiver().lock().unwrap();
    let installer = receiver.installer.as_ref().unwrap();
    assert!(!installer.active);
    assert_eq!(installer.flash[..PRIMARY_START], stock[..PRIMARY_START]);
    assert_eq!(installer.flash[PRIMARY_START..], bytes[PRIMARY_START..]);
}

#[test]
fn an_error_queue_that_does_not_read_empty_refuses() {
    emptied(&QueueEnd::Empty).unwrap();
    assert_eq!(
        emptied(&QueueEnd::Unreadable("garbled".to_owned()))
            .unwrap_err()
            .to_string(),
        "the error queue answered \"garbled\", which is not an error entry"
    );
    assert_eq!(
        emptied(&QueueEnd::Unfinished).unwrap_err().to_string(),
        "the error queue still held errors after as many reads as it has room for"
    );
}

#[test]
fn with_the_flag_an_error_found_once_in_the_installer_still_refuses() {
    let image = flagged(DUMP.to_vec());
    let mut script = Script::start("Z3801A", "3543-A", "PRIMARY");
    script.add(":SYSTem:LANGuage \"INSTALL\"", "");
    script.add("*IDN?", "HEWLETT-PACKARD,Z3801A,3542A01548,Peru-A");
    script.add(":SYSTem:LANGuage?", "INSTALL");
    script.add(":SYSTem:ERRor?", "-113,\"Undefined header\"");
    let error = flash(
        &mut script,
        Candidate::new(&image, true),
        true,
        Some(SERIAL),
    )
    .unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        "receiver error: -113,\"Undefined header\""
    );
    assert!(script.replies.is_empty());
}

#[test]
fn a_revision_suffix_is_one_uppercase_letter_after_the_last_dash() {
    for (firmware, base, suffix) in [
        ("3704-C", "3704", Some("C")),
        ("1.01.03-A", "1.01.03", Some("A")),
        ("-A", "", Some("A")),
        ("3704", "3704", None),
        ("3704-", "3704-", None),
        ("3704-AB", "3704-AB", None),
        ("3704-c", "3704-c", None),
    ] {
        assert_eq!(
            Revision::of(firmware),
            Revision { base, suffix },
            "{firmware}"
        );
    }
}

#[test]
fn without_the_flag_a_revision_without_a_suffix_is_refused_before_anything_is_sent() {
    let firmware = Firmware::validate(DUMP.to_vec()).unwrap();
    let mut script = Script::start("Z3801A", "3543", "PRIMARY");
    let error = flash(&mut script, &firmware, true, Some(SERIAL)).unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        "unsupported running firmware or installer: HEWLETT-PACKARD,Z3801A,3542A01548,3543"
    );
    assert_eq!(script.sent, ["*IDN?"]);
}

#[test]
fn with_the_flag_a_revision_without_a_suffix_is_printed_and_the_write_goes_on() {
    let firmware = Firmware::validate(DUMP.to_vec()).unwrap();
    let image = flagged(DUMP.to_vec());
    let no_suffix =
        |identity: &str| format!("--experimental: revision has no one-letter suffix: {identity}.");
    let changed = |from: &str, to: &str, identity: &str| {
        format!(
            "--experimental: revision suffix changed from {from} to {to} on entering the \
             installer: {identity}."
        )
    };
    let primary = "HEWLETT-PACKARD,Z3801A,3542A01548,3543";
    let installer = "HEWLETT-PACKARD,Z3801A,3542A01548,Peru";
    let suffixed_primary = "HEWLETT-PACKARD,Z3801A,3542A01548,3543-A";
    let suffixed_installer = "HEWLETT-PACKARD,Z3801A,3542A01548,Peru-A";
    for (identities, expected) in [
        // Neither has a suffix: the same, so no change is printed.
        (
            [primary, installer, primary],
            vec![no_suffix(primary), no_suffix(installer)],
        ),
        // A missing suffix differs from a present one.
        (
            [primary, suffixed_installer, suffixed_primary],
            vec![no_suffix(primary), changed("none", "A", suffixed_installer)],
        ),
        (
            [suffixed_primary, installer, primary],
            vec![
                no_suffix(installer),
                changed("A", "none", installer),
                no_suffix(primary),
            ],
        ),
    ] {
        let mut script = full_transfer(&firmware, Mode::Primary, Mode::Primary);
        answer_identities(&mut script, &identities);
        let outcome = flash(
            &mut script,
            Candidate::new(&image, true),
            true,
            Some(SERIAL),
        )
        .unwrap();
        assert!(script.replies.is_empty());
        assert_eq!(outcome.overridden, expected);
        assert_eq!(outcome.booted.unwrap().to_string(), identities[2]);
    }
}
