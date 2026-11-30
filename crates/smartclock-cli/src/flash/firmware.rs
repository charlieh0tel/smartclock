//! Audited image identities and the flash layouts they target.

use std::fmt::Write as _;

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
/// an arbitrary model-looking string inside the binary.
#[derive(Debug)]
pub(super) struct Profile {
    pub(super) model: &'static str,
    pub(super) revision: &'static str,
    pub(super) installer: &'static str,
    pub(super) sha256: &'static str,
    pub(super) layout: Layout,
}

pub(super) const PROFILES: &[Profile] = &[
    Profile {
        model: "Z3801A",
        revision: "3543",
        installer: "Peru",
        layout: Layout::AmdLanes,
        sha256: "29e33b6d85b7371cef16cbf68b071f8a4ca047a8ab391d3c1e8087e553199bed",
    },
    Profile {
        model: "Z3805A",
        revision: "3543B",
        installer: "Peru",
        layout: Layout::AmdLanes,
        sha256: "216daf929b293be02bfd92ed61cca8c7e70d577696f2567a12f01905f6998792",
    },
    Profile {
        model: "Z3805A",
        revision: "1.01.03",
        installer: "Peru",
        layout: Layout::AmdLanes,
        sha256: "148d9b55a0ed9d043dbab813b90c2b007c6afdd97a7b7e12eb424c4d3da354d7",
    },
    Profile {
        model: "58503A",
        revision: "3633",
        installer: "Oman",
        layout: Layout::AmdLanes,
        sha256: "a8676aae6ce89ee20ad572965cf5b1721f7f0ddb66f19f590cfd4e909e807709",
    },
    Profile {
        model: "58503A",
        revision: "3704",
        installer: "USA",
        layout: Layout::AmdLanes,
        sha256: "d13b9ff1e4a0a59517aac4d066c60e22b290cf4ff6810c5c2bf01f1bc9491ca3",
    },
    Profile {
        model: "Z3816A",
        revision: "4001",
        installer: "USA",
        layout: Layout::IntelWords,
        sha256: "5a2e34cdbb2c709340d9578ddf162023653d0c280f42e18caa9a4cb9fd1e0963",
    },
];

/// Owner-built, non-HP images, recognized only under `flash
/// --experimental`.  Same shape as `PROFILES`, kept deliberately
/// separate so the normal allowlist is never widened: a match here still
/// has to pass the size and boot-checksum checks, and the
/// receiver-compatibility checks key on the running firmware, not on
/// these revisions, so they are unaffected.
///
/// The public tree ships none.  An owner who hand-builds an image adds a
/// `Profile` entry here, by SHA-256, alongside the privately built binary
/// it names; the entry and the image stay out of this public repository.
pub(super) const EXPERIMENTAL: &[Profile] = &[];

/// A recognized, checksummed image held in memory before opening a port.
#[derive(Debug)]
pub(super) struct Firmware {
    bytes: Vec<u8>,
    pub(super) profile: &'static Profile,
    /// The primary revision the image carries.
    pub(super) revision: String,
    /// Its SHA-256, lowercase hex.
    pub(super) sha256: String,
}

impl Firmware {
    pub(super) fn validate(bytes: Vec<u8>) -> Result<Self, ImageError> {
        if bytes.len() != IMAGE_SIZE {
            return Err(ImageError::Size(bytes.len()));
        }
        let hash: String = Sha256::digest(&bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let profile = PROFILES
            .iter()
            .find(|p| p.sha256 == hash)
            .ok_or_else(|| ImageError::Unknown(hash.clone()))?;
        profile.layout.verify(&bytes)?;
        Ok(Self {
            bytes,
            profile,
            revision: profile.revision.to_owned(),
            sha256: hash,
        })
    }

    /// As [`Firmware::validate`], but also recognizes the owner-built
    /// images in [`EXPERIMENTAL`].  The returned flag is true when the
    /// match came from that table, so the caller can warn before touching
    /// hardware.  The size and boot-checksum checks are identical; only
    /// the hash allowlist is widened, and only behind the caller's opt-in.
    pub(super) fn validate_experimental(bytes: Vec<u8>) -> Result<(Self, bool), ImageError> {
        match Self::validate(bytes.clone()) {
            Ok(firmware) => Ok((firmware, false)),
            Err(ImageError::Unknown(hash)) => {
                let profile = EXPERIMENTAL
                    .iter()
                    .find(|profile| profile.sha256 == hash)
                    .ok_or_else(|| ImageError::Unknown(hash.clone()))?;
                // validate() already confirmed the 512 KiB size; the
                // checksum still must pass for an experimental image too.
                profile.layout.verify(&bytes)?;
                Ok((
                    Self {
                        bytes,
                        profile,
                        revision: profile.revision.to_owned(),
                        sha256: hash,
                    },
                    true,
                ))
            }
            Err(other) => Err(other),
        }
    }

    /// The whole image, protected boot region included.
    pub(super) fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub(super) fn records(&self) -> impl Iterator<Item = (usize, String)> + '_ {
        let start = self.profile.layout.primary_start();
        self.bytes[start..]
            .chunks(RECORD_SIZE)
            .enumerate()
            .map(move |(n, bytes)| {
                let address = start + n * RECORD_SIZE;
                (address, srecord(self.profile.layout, address, bytes))
            })
    }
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
