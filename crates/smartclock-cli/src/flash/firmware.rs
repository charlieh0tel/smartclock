//! Audited image identities and the flash layouts they target.

use std::fmt::Display;
use std::fmt::Formatter;
use std::fmt::Write as _;
use std::ops::Range;

use sha2::Digest;
use sha2::Sha256;
use thiserror::Error;

/// File validation failures are distinct from receiver and transport errors.
#[derive(Debug, Error)]
pub(super) enum ImageError {
    #[error("expected a full 512 KiB image, got {0} bytes")]
    Size(usize),
    #[error(
        "unknown or modified firmware (SHA-256 {0}); an audited compatibility profile is required"
    )]
    Unknown(String),
    #[error("bad flash checksum at {address:#x}, lane {lane}")]
    Checksum { address: usize, lane: usize },
}

pub(super) const IMAGE_SIZE: usize = 0x80000;
pub(super) const RECORD_SIZE: usize = 64;
const AMD_BANK_SIZE: usize = IMAGE_SIZE / 2;

/// The bootloader's protected range and checksum algorithm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Layout {
    AmdLanes,
    IntelWords,
}

impl Layout {
    /// The boot code and installer, below the primary, which the
    /// flasher never writes.
    pub(super) const fn boot_region(self) -> Range<usize> {
        0..self.primary_start()
    }

    pub(super) const fn primary_start(self) -> usize {
        match self {
            Self::AmdLanes => 0x10000,
            Self::IntelWords => 0x20000,
        }
    }

    /// Every checksum the boot code checks: the sum the image's bytes
    /// give and where the image stores it.
    fn sums(self, bytes: &[u8]) -> Vec<Sum> {
        match self {
            Self::AmdLanes => [
                (self.primary_start(), AMD_BANK_SIZE),
                (AMD_BANK_SIZE, IMAGE_SIZE),
            ]
            .into_iter()
            .flat_map(|(start, end)| {
                (0..2).map(move |lane| Sum {
                    value: bytes[start + lane..end - 4]
                        .iter()
                        .step_by(2)
                        .fold(0u16, |sum, &b| sum.wrapping_add(u16::from(b))),
                    stored_at: [end - 4 + lane, end - 2 + lane],
                    address: start,
                    lane,
                })
            })
            .collect(),
            // Z3816A reset code 0x526..0x53a, not the AMD lane sums.
            Self::IntelWords => vec![Sum {
                value: bytes[self.primary_start()..IMAGE_SIZE - 2]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .fold(0u16, |sum, word| {
                        sum.wrapping_add(u16::from_be_bytes([word[0], word[1]]))
                    }),
                stored_at: [IMAGE_SIZE - 2, IMAGE_SIZE - 1],
                address: self.primary_start(),
                lane: 0,
            }],
        }
    }

    /// Store each boot checksum the image's bytes give, as an image
    /// builder does.
    #[cfg(test)]
    pub(super) fn seal(self, bytes: &mut [u8]) {
        for sum in self.sums(bytes) {
            let [high, low] = sum.stored_at;
            [bytes[high], bytes[low]] = sum.value.to_be_bytes();
        }
    }

    pub(super) fn verify(self, bytes: &[u8]) -> Result<(), ImageError> {
        self.sums(bytes).into_iter().try_for_each(|sum| {
            let [high, low] = sum.stored_at;
            if u16::from_be_bytes([bytes[high], bytes[low]]) == sum.value {
                Ok(())
            } else {
                Err(ImageError::Checksum {
                    address: sum.address,
                    lane: sum.lane,
                })
            }
        })
    }
}

/// One boot checksum: the sum of the bytes it covers, the image's
/// addresses of its high and low byte, and the range and lane it covers
/// for reporting.
#[derive(Debug)]
struct Sum {
    value: u16,
    stored_at: [usize; 2],
    address: usize,
    lane: usize,
}

/// Model provenance comes from the audited dump, never its filename or
/// an arbitrary model-looking string inside the binary
/// (`docs/flasher.md`, "The images it accepts").
#[derive(Debug)]
pub(crate) struct Profile {
    pub(crate) model: &'static str,
    pub(crate) revision: &'static str,
    pub(super) installer: &'static str,
    pub(super) sha256: &'static str,
    pub(super) layout: Layout,
    /// SHA-256 of everything below `layout.primary_start()`: the boot
    /// code and installer, which the flasher never writes.
    boot_sha256: &'static str,
    /// Where the primary keeps `revision`, NUL-terminated, between an
    /// `unlk a6; rts` and its copyright string.
    pub(crate) revision_at: usize,
}

/// Boot regions shared by more than one profile: a dump's installer
/// survives upgrades, so dumps of one model can share it, and the
/// Z3801A's and Z3805A's are the same.
const PERU_BOOT_SHA256: &str = "dbc6bfda10e705c0f590ce41f72ce4d54e1b25a6bd671fdaa2dc81f9f8a1fbf6";

/// The images `read-registers` also knows.
pub(crate) const Z3805A_3543B: Profile = Profile {
    model: "Z3805A",
    revision: "3543B",
    installer: "Peru",
    layout: Layout::AmdLanes,
    sha256: "216daf929b293be02bfd92ed61cca8c7e70d577696f2567a12f01905f6998792",
    boot_sha256: PERU_BOOT_SHA256,
    revision_at: 0x12eee,
};

pub(crate) const A58503_3704: Profile = Profile {
    model: "58503A",
    revision: "3704",
    installer: "USA",
    layout: Layout::AmdLanes,
    sha256: "d13b9ff1e4a0a59517aac4d066c60e22b290cf4ff6810c5c2bf01f1bc9491ca3",
    boot_sha256: "a7932df6fd2c737cdf615f9bb9a1834441877737677ae83e1a849704d719696b",
    revision_at: 0x1309c,
};

const Z3801A_3543: Profile = Profile {
    model: "Z3801A",
    revision: "3543",
    installer: "Peru",
    layout: Layout::AmdLanes,
    sha256: "29e33b6d85b7371cef16cbf68b071f8a4ca047a8ab391d3c1e8087e553199bed",
    boot_sha256: PERU_BOOT_SHA256,
    revision_at: 0x12eee,
};

const Z3805A_1_01_03: Profile = Profile {
    model: "Z3805A",
    revision: "1.01.03",
    installer: "Peru",
    layout: Layout::AmdLanes,
    sha256: "148d9b55a0ed9d043dbab813b90c2b007c6afdd97a7b7e12eb424c4d3da354d7",
    boot_sha256: PERU_BOOT_SHA256,
    revision_at: 0x13048,
};

const A58503_3633: Profile = Profile {
    model: "58503A",
    revision: "3633",
    installer: "Oman",
    layout: Layout::AmdLanes,
    sha256: "a8676aae6ce89ee20ad572965cf5b1721f7f0ddb66f19f590cfd4e909e807709",
    boot_sha256: "e91c0f6314c8bfd8a6ecfc1e5135bbaaec5fcc696ef959b6436df4ac9d555f04",
    revision_at: 0x12fea,
};

const Z3816A_4001: Profile = Profile {
    model: "Z3816A",
    revision: "4001",
    installer: "USA",
    layout: Layout::IntelWords,
    sha256: "5a2e34cdbb2c709340d9578ddf162023653d0c280f42e18caa9a4cb9fd1e0963",
    boot_sha256: "fcd27e1fdae9f71c684fb6066826b9437ef2745f642d8fa01c8893e50ce38a2b",
    revision_at: 0x22ff8,
};

pub(super) const PROFILES: &[Profile] = &[
    Z3801A_3543,
    Z3805A_3543B,
    Z3805A_1_01_03,
    A58503_3633,
    A58503_3704,
    Z3816A_4001,
];

impl Profile {
    /// Whether `bytes`, an address-zero image, has this dump's boot
    /// region.
    pub(super) fn has_boot_region(&self, bytes: &[u8]) -> bool {
        sha256_hex(&bytes[self.layout.boot_region()]) == self.boot_sha256
    }
}

/// The image `flash` was given.
#[derive(Debug)]
pub(super) enum Image {
    /// A catalog image.
    Catalog(Firmware),
    /// Under `--experimental`, any other image of the size written.
    Given(Given),
}

impl Image {
    /// A catalog image, or with `experimental` any image of the size
    /// the command writes.
    pub(super) fn load(bytes: Vec<u8>, experimental: bool) -> Result<Self, ImageError> {
        let sha256 = image_sha256(&bytes)?;
        match audited(&sha256) {
            None if experimental => Ok(Self::Given(Given { bytes, sha256 })),
            _ => Firmware::validate(bytes).map(Self::Catalog),
        }
    }
}

/// An [`Image`], borrowed, as a run writes it, and whether the run was
/// given `--experimental`: `flash` takes a catalog [`Firmware`], without
/// the flag, or a [`Given`] image alone as well.
#[derive(Debug, Clone, Copy)]
pub(super) struct Candidate<'a> {
    /// The whole address-zero image.
    bytes: &'a [u8],
    /// The catalog image's profile; none for an image the catalog lacks.
    catalog: Option<&'static Profile>,
    /// Whether the run was given `--experimental`, as it always is for
    /// an image the catalog lacks.
    experimental: bool,
}

impl<'a> Candidate<'a> {
    pub(super) fn new(image: &'a Image, experimental: bool) -> Self {
        match image {
            Image::Catalog(firmware) => Self::catalog_image(firmware, experimental),
            Image::Given(given) => Self::given_image(given),
        }
    }

    fn catalog_image(firmware: &'a Firmware, experimental: bool) -> Self {
        Self {
            bytes: firmware.bytes(),
            catalog: Some(firmware.profile),
            experimental,
        }
    }

    fn given_image(given: &'a Given) -> Self {
        Self {
            bytes: given.bytes(),
            catalog: None,
            experimental: true,
        }
    }

    /// The catalog image's profile; none for an image the catalog lacks.
    pub(super) fn catalog(self) -> Option<&'static Profile> {
        self.catalog
    }

    /// The whole address-zero image.
    pub(super) fn bytes(self) -> &'a [u8] {
        self.bytes
    }

    pub(super) fn experimental(self) -> bool {
        self.experimental
    }
}

#[cfg(test)]
impl<'a> From<&'a Firmware> for Candidate<'a> {
    fn from(firmware: &'a Firmware) -> Self {
        Self::catalog_image(firmware, false)
    }
}

#[cfg(test)]
impl<'a> From<&'a Given> for Candidate<'a> {
    fn from(given: &'a Given) -> Self {
        Self::given_image(given)
    }
}

impl Display for Image {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Catalog(firmware) => write!(
                f,
                "{} {}; SHA-256 {}; boot checksums valid",
                firmware.profile.model, firmware.profile.revision, firmware.sha256
            ),
            Self::Given(given) => write!(
                f,
                "not a catalog image; {} bytes; SHA-256 {}",
                given.bytes.len(),
                given.sha256
            ),
        }
    }
}

/// An image the catalog lacks, taken under `--experimental` and written
/// as given.
#[derive(Debug)]
pub(super) struct Given {
    /// The whole address-zero image.
    bytes: Vec<u8>,
    /// Its SHA-256, lowercase hex.
    sha256: String,
}

impl Given {
    pub(super) fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// A recognized, checksummed image held in memory before opening a port.
#[derive(Debug)]
pub(super) struct Firmware {
    bytes: Vec<u8>,
    /// The audited image it is.
    pub(super) profile: &'static Profile,
    /// Its SHA-256, lowercase hex.
    pub(super) sha256: String,
}

impl Firmware {
    /// Accept an audited image only.
    pub(super) fn validate(bytes: Vec<u8>) -> Result<Self, ImageError> {
        let sha256 = image_sha256(&bytes)?;
        let profile = audited(&sha256).ok_or_else(|| ImageError::Unknown(sha256.clone()))?;
        profile.layout.verify(&bytes)?;
        Ok(Self {
            bytes,
            profile,
            sha256,
        })
    }

    /// The whole image, protected boot region included.
    pub(super) fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    #[cfg(test)]
    pub(super) fn written(&self) -> Range<usize> {
        Target::from(self).written()
    }

    #[cfg(test)]
    pub(super) fn records(&self) -> impl Iterator<Item = (usize, String)> + '_ {
        Target::from(self).records()
    }
}

/// An image as a write sends it: its bytes and the layout of the flash
/// they go to.
#[derive(Debug, Clone, Copy)]
pub(super) struct Target<'a> {
    /// The whole address-zero image, boot region included.
    bytes: &'a [u8],
    pub(super) layout: Layout,
}

#[cfg(test)]
impl<'a> From<&'a Firmware> for Target<'a> {
    fn from(firmware: &'a Firmware) -> Self {
        Self::new(firmware.bytes(), firmware.profile.layout)
    }
}

impl<'a> Target<'a> {
    pub(super) fn new(bytes: &'a [u8], layout: Layout) -> Self {
        Self { bytes, layout }
    }

    /// The flash a write erases and programs, and a readback compares:
    /// the primary, never the boot region below it.
    pub(super) fn written(self) -> Range<usize> {
        self.layout.primary_start()..IMAGE_SIZE
    }

    /// The bytes of [`Target::written`], as the image has them.
    pub(super) fn written_bytes(self) -> &'a [u8] {
        &self.bytes[self.written()]
    }

    pub(super) fn records(self) -> impl Iterator<Item = (usize, String)> + 'a {
        let start = self.written().start;
        self.written_bytes()
            .chunks(RECORD_SIZE)
            .enumerate()
            .map(move |(n, bytes)| {
                let address = start + n * RECORD_SIZE;
                (address, srecord(self.layout, address, bytes))
            })
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// A whole image's SHA-256, once its size is right.
fn image_sha256(bytes: &[u8]) -> Result<String, ImageError> {
    if bytes.len() == IMAGE_SIZE {
        Ok(sha256_hex(bytes))
    } else {
        Err(ImageError::Size(bytes.len()))
    }
}

fn audited(sha256: &str) -> Option<&'static Profile> {
    PROFILES.iter().find(|profile| profile.sha256 == sha256)
}

/// S2 has a 24-bit address. The installers program whole 16-bit words.
pub(super) fn srecord(layout: Layout, address: usize, bytes: &[u8]) -> String {
    assert!(address >= layout.primary_start() && address + bytes.len() <= IMAGE_SIZE);
    assert!(address.is_multiple_of(2) && bytes.len().is_multiple_of(2));
    assert!(!bytes.is_empty() && bytes.len() <= RECORD_SIZE);
    let count = (bytes.len() + 4) as u8;
    let mut sum = count;
    let mut record = format!("S2{count:02X}");
    for byte in [(address >> 16) as u8, (address >> 8) as u8, address as u8]
        .into_iter()
        .chain(bytes.iter().copied())
    {
        sum = sum.wrapping_add(byte);
        write!(record, "{byte:02X}").expect("writing to String");
    }
    write!(record, "{:02X}", !sum).expect("writing to String");
    record
}
