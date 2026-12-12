//! The FPGA bitstreams in `third_party/firmware/images/fpga/` are byte-for-byte
//! copies of the ones the firmware images load, at the offsets
//! `docs/firmware/outputs.md` gives, with the hashes and the byte
//! differences it and `docs/firmware/fpga-comparison.md` quote.  The
//! one image in `third_party/firmware/images/experimental/` is a 58503A
//! image with the Z3805A's bitstream in place of its own and a revision
//! string of its own, as `docs/58503a-second-1pps.md` says.

use std::fs;
use std::ops::Range;
use std::path::PathBuf;

use sha2::Digest;
use sha2::Sha256;

/// Bytes in each XC3042 bitstream, header to stop bits.
const LENGTH: usize = 3860;

/// The XC3000 preamble and the start of the length count.
const HEADER: [u8; 4] = [0xff, 0x20, 0x07, 0x86];

/// Each image, where its bitstream starts, and the file that copies it.
const BITSTREAMS: [(&str, usize, &str); 9] = [
    ("58503a-3633.bin", 0x1ff84, "58503a-z3801a.bit"),
    ("58503a-3704.bin", 0x1fd16, "58503a-z3801a.bit"),
    ("z3801a-3543.bin", 0x1fddc, "58503a-z3801a.bit"),
    ("z3805a-3543b.bin", 0x20f18, "z3805a.bit"),
    ("z3805a-1.01.03.bin", 0x21044, "z3805a.bit"),
    ("58503b-1.01.04.bin", 0x2f5a8, "58503b.bit"),
    ("z3815a-4010.bin", 0x316a6, "z3815a.bit"),
    ("z3816a-4001.bin", 0x2ffb8, "z3816a.bit"),
    ("z3817a-3752.bin", 0x2ffe4, "z3817a.bit"),
];

/// The block after each image's bitstream, the readback mask, where it
/// starts in each image, as `BITSTREAMS` orders them.
const SECOND_BLOCKS: [usize; 9] = [
    0x20ea2, 0x20c34, 0x20cfa, 0x21e36, 0x21f62, 0x304c6, 0x325c4, 0x30ed6, 0x30f02,
];

/// Each bitstream file's SHA-256, its first four bytes in hex, as the
/// docs quote it.
const HASHES: [(&str, &str); 6] = [
    ("58503a-z3801a.bit", "b9fcb082"),
    ("z3805a.bit", "aa4750d3"),
    ("58503b.bit", "f095d6b5"),
    ("z3815a.bit", "3402456a"),
    ("z3816a.bit", "0bb50333"),
    ("z3817a.bit", "4dc3aa57"),
];

/// The second block's SHA-256 prefix, the same in every image.
const SECOND_BLOCK_HASH: &str = "d64b97e1";

/// Bytes in which two bitstream files differ.
const DIFFERENCES: [(&str, &str, usize); 7] = [
    ("58503a-z3801a.bit", "z3805a.bit", 1868),
    ("58503a-z3801a.bit", "58503b.bit", 2347),
    ("58503a-z3801a.bit", "z3816a.bit", 3315),
    ("58503a-z3801a.bit", "z3815a.bit", 3392),
    ("z3815a.bit", "z3816a.bit", 1686),
    ("58503a-z3801a.bit", "z3817a.bit", 3310),
    ("58503b.bit", "z3817a.bit", 3292),
];

/// The 58503A image with the Z3805A's design (`docs/58503a-second-1pps.md`).
const SECOND_PPS_IMAGE: &str = "experimental/58503a-6650.bin";

/// The catalog image it was made from, and the bitstream file put in
/// place of that image's first bitstream.
const SECOND_PPS_BASE: &str = "58503a-3704.bin";
const SECOND_PPS_DESIGN: &str = "z3805a.bit";

/// Its whole SHA-256, as the docs quote it.
const SECOND_PPS_HASH: &str = "a69009c4b8c71f981270b8dc3c3c258b706253ba5f4d0d1d0014b377a51d4fa9";

/// The revision it answers in place of its base's.
const SECOND_PPS_REVISION: &[u8] = b"6650";

/// Where the base's revision string is, NUL-terminated
/// (`docs/firmware/58503a-3704.md`, "What the 58503A's C does otherwise").
const BASE_REVISION_AT: usize = 0x1309c;
const BASE_REVISION: &[u8] = b"3704";

/// Flash pair 1's bytes under its boot checksum; the four bytes after
/// them hold it, lane 0's sum in the first and third, lane 1's in the
/// second and fourth, each high byte first (`docs/firmware/restart.md`,
/// "The flasher").
const PAIR_ONE: Range<usize> = 0x10000..0x3fffc;

/// The image's pair 1 checksum bytes, as the docs quote them.
const SECOND_PPS_CHECKSUM: [u8; 4] = [0x61, 0x47, 0xdc, 0x32];

/// The first four bytes of `data`'s SHA-256, in hex.
fn hash_prefix(data: &[u8]) -> String {
    hash(data).chars().take(8).collect()
}

/// `data`'s SHA-256, in hex.
fn hash(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The 16-bit wrapping sum of the bytes of `range` in `lane`, 0 the
/// even addresses and 1 the odd.
fn lane_sum(image: &[u8], range: &Range<usize>, lane: usize) -> u16 {
    image[range.start + lane..range.end]
        .iter()
        .step_by(2)
        .fold(0u16, |sum, &byte| sum.wrapping_add(u16::from(byte)))
}

fn firmware(name: &str) -> Vec<u8> {
    let path: PathBuf = [
        env!("CARGO_MANIFEST_DIR"),
        "../../third_party/firmware/images",
        name,
    ]
    .iter()
    .collect();
    fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn each_bitstream_file_is_the_one_its_images_load() {
    for (image, offset, file) in BITSTREAMS {
        let image_bytes = firmware(image);
        let loaded = &image_bytes[offset..offset + LENGTH];
        assert_eq!(loaded[..HEADER.len()], HEADER, "{image} at {offset:#x}");
        assert_eq!(
            loaded,
            firmware(&format!("fpga/{file}")),
            "{file} differs from {image} at {offset:#x}"
        );
    }
}

#[test]
fn the_bitstreams_hash_as_quoted() {
    for (file, prefix) in HASHES {
        assert_eq!(
            hash_prefix(&firmware(&format!("fpga/{file}"))),
            prefix,
            "{file}"
        );
    }
}

#[test]
fn every_image_carries_the_same_second_block() {
    for ((image, _, _), offset) in BITSTREAMS.iter().zip(SECOND_BLOCKS) {
        let image_bytes = firmware(image);
        let block = &image_bytes[offset..offset + LENGTH];
        assert_eq!(block[..HEADER.len()], HEADER, "{image} at {offset:#x}");
        assert_eq!(
            hash_prefix(block),
            SECOND_BLOCK_HASH,
            "{image} at {offset:#x}"
        );
    }
}

#[test]
fn the_bitstreams_differ_as_quoted() {
    for (first, second, bytes) in DIFFERENCES {
        let first_bytes = firmware(&format!("fpga/{first}"));
        let second_bytes = firmware(&format!("fpga/{second}"));
        let differing = first_bytes
            .iter()
            .zip(&second_bytes)
            .filter(|(a, b)| a != b)
            .count();
        assert_eq!(differing, bytes, "{first} against {second}");
    }
}

#[test]
fn the_second_pps_image_is_its_base_with_the_z3805a_design_and_its_own_revision() {
    let image = firmware(SECOND_PPS_IMAGE);
    assert_eq!(hash(&image), SECOND_PPS_HASH);
    let base = firmware(SECOND_PPS_BASE);
    assert_eq!(image.len(), base.len());
    let (_, offset, _) = BITSTREAMS
        .iter()
        .find(|(name, _, _)| *name == SECOND_PPS_BASE)
        .expect("the base image's bitstream");
    let bitstream = *offset..*offset + LENGTH;
    assert_eq!(
        image[bitstream.clone()],
        firmware(&format!("fpga/{SECOND_PPS_DESIGN}"))
    );
    let revision = BASE_REVISION_AT..BASE_REVISION_AT + BASE_REVISION.len();
    assert_eq!(&base[revision.clone()], BASE_REVISION);
    assert_eq!(&image[revision.clone()], SECOND_PPS_REVISION);
    assert_eq!(image[revision.end], 0, "the revision's NUL");
    assert!(PAIR_ONE.contains(&revision.start) && PAIR_ONE.contains(&(revision.end - 1)));
    let checksum = PAIR_ONE.end..PAIR_ONE.end + SECOND_PPS_CHECKSUM.len();
    assert_eq!(image[checksum.clone()], SECOND_PPS_CHECKSUM);
    let changed: Vec<usize> = (0..image.len())
        .filter(|&address| image[address] != base[address])
        .filter(|address| {
            !bitstream.contains(address)
                && !revision.contains(address)
                && !checksum.contains(address)
        })
        .collect();
    assert!(
        changed.is_empty(),
        "changed outside all three: {changed:x?}"
    );
    for lane in 0..2 {
        let stored = u16::from_be_bytes([
            image[checksum.start + lane],
            image[checksum.start + 2 + lane],
        ]);
        assert_eq!(lane_sum(&image, &PAIR_ONE, lane), stored, "lane {lane}");
    }
}
