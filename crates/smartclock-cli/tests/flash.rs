//! `flash` ends by saying what it did and did not do.

#[expect(dead_code, reason = "shared by tests that use more of it")]
mod simulator;

use std::process::Command;
use std::process::Output;

use simulator::simulating;
use simulator::text;
use smartclock_sim::installer::FlashLayout;
use smartclock_sim::installer::Installer;
use smartclock_sim::receiver::Receiver;

const IMAGE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../third_party/firmware/images/58503a-3704.bin"
);

const SERIAL: &str = "3542A01548";

/// The installer the 58503A's 3704 image is flashed through.
const INSTALLER: &str = "3633";

/// Run `smartclock-cli` with `args`, none of its settings taken from
/// the environment.
fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_smartclock-cli"))
        .env_remove("SMARTCLOCK_SERIAL")
        .env_remove("SMARTCLOCK_DEVICE")
        .args(args)
        .output()
        .expect("run the tool")
}

#[test]
fn without_a_device_it_says_the_image_was_only_inspected() {
    let output = cli(&["flash", IMAGE]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    let mut lines = stdout.lines();
    assert!(lines.next().unwrap().starts_with("Image: 58503A 3704; "));
    assert_eq!(
        lines.next(),
        Some(
            "Image inspected only; nothing was sent to a receiver.  \
             To flash, give --device, --serial and --write."
        )
    );
}

#[test]
fn with_a_device_and_no_write_it_says_nothing_was_written() {
    let mut receiver = Receiver::default();
    receiver.identity = format!("HEWLETT-PACKARD,58503A,{SERIAL},3704-A");
    receiver.installer = Some(
        Installer::new(
            std::fs::read(IMAGE).unwrap(),
            FlashLayout::AmdLanes,
            INSTALLER.into(),
        )
        .unwrap(),
    );
    let (device, sent) = simulating(receiver);
    let output = cli(&["--device", &device, "--serial", SERIAL, "flash", IMAGE]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.trim_end().ends_with(
            "Compatible. Check only: no language change, erase or programming; \
             nothing was written.  --write writes the image."
        ),
        "{stdout}"
    );
    let sent = text(&sent);
    assert!(
        !sent.contains("ERASe") && !sent.contains("INSTALL"),
        "{sent}"
    );
}
