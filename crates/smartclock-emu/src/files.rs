//! Where a run reads its files from (`Files`), the host's to give:
//! natively the file system (`Disk`); a host with none, a browser, hands
//! over the bytes it has, by path (`InMemory`).  A run reads the board file, its
//! images, its FPGA's bitstream and a script through it, all at its
//! start, and writes the snapshots it saves through it (docs/emulator.md,
//! "Snapshots").

use std::collections::BTreeMap;
use std::io;
#[cfg(not(target_family = "wasm"))]
use std::io::Write as _;
use std::path::Component;
use std::path::Path;
use std::path::PathBuf;

/// The files a run reads.
pub trait Files: std::fmt::Debug {
    /// The bytes of the file at `path`.
    ///
    /// # Errors
    ///
    /// The file not read.
    fn read(&self, path: &Path) -> io::Result<Vec<u8>>;

    /// `path` from the working directory, as a board's parts are given
    /// their files: a host with none gives it as it is.
    ///
    /// # Errors
    ///
    /// The working directory unknown.
    fn absolute(&self, path: &Path) -> io::Result<PathBuf>;

    /// `bytes` as the file at `path`, whole or not at all: never a part
    /// of them under its name.
    ///
    /// # Errors
    ///
    /// The file not written, or a host with no files to write.
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()>;
}

/// The text of the file at `path` in `files`, UTF-8, as
/// `std::fs::read_to_string` reads it.
pub(crate) fn read_text(files: &dyn Files, path: &Path) -> io::Result<String> {
    String::from_utf8(files.read(path)?).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "stream did not contain valid UTF-8",
        )
    })
}

/// The file system.
#[cfg(not(target_family = "wasm"))]
#[derive(Debug, Clone, Copy, Default)]
pub struct Disk;

#[cfg(not(target_family = "wasm"))]
impl Files for Disk {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        std::fs::read(path)
    }

    fn absolute(&self, path: &Path) -> io::Result<PathBuf> {
        std::path::absolute(path)
    }

    /// Written to a sibling of a name of its own, synced, then renamed
    /// over `path`, so that the name holds the old file or the whole
    /// new one; the sibling removed if a step fails.
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let mut name = path.file_name().unwrap_or_default().to_owned();
        name.push(format!(".{}{PARTIAL_SUFFIX}", std::process::id()));
        let partial = path.with_file_name(name);
        let written = std::fs::File::create(&partial).and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        });
        let renamed = written.and_then(|()| std::fs::rename(&partial, path));
        if renamed.is_err() {
            let _ = std::fs::remove_file(&partial);
        }
        renamed
    }
}

/// What a file being written is named for, after its own name and the
/// process's, until it is whole (`Disk::write`).
#[cfg(not(target_family = "wasm"))]
const PARTIAL_SUFFIX: &str = ".partial";

/// Files in memory, by path, as a host with no file system, a browser,
/// hands them over: a path is looked up with its `.` and `..` taken out,
/// as a file system would resolve it, so that the path a board file
/// names its images by, `../third_party/...` from its directory, finds
/// the file given as `third_party/...`; a path it does not have is not
/// found, and a path is absolute as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InMemory(BTreeMap<PathBuf, Vec<u8>>);

impl InMemory {
    /// The files with `bytes` at `path` too, in place of any there.
    #[must_use]
    pub fn with(mut self, path: &Path, bytes: Vec<u8>) -> Self {
        self.0.insert(normal(path), bytes);
        self
    }
}

impl Files for InMemory {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.0
            .get(&normal(path))
            .cloned()
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }

    fn absolute(&self, path: &Path) -> io::Result<PathBuf> {
        Ok(path.to_owned())
    }

    /// Refused: what a host hands over is read alone.
    fn write(&self, _: &Path, _: &[u8]) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }
}

/// `path` with its `.` and `..` taken out, lexically.
fn normal(path: &Path) -> PathBuf {
    path.components()
        .fold(PathBuf::new(), |mut normal, component| {
            match component {
                Component::ParentDir => {
                    normal.pop();
                }
                Component::CurDir => {}
                other => normal.push(other),
            }
            normal
        })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::Disk;
    use super::Files;
    use super::InMemory;

    /// A file written whole replaces the one there, and leaves no
    /// partial sibling; one whose directory is missing is not written.
    #[test]
    fn a_file_on_disk_is_written_whole_or_not_at_all() {
        let directory =
            std::env::temp_dir().join(format!("smartclock-emu-files-write-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("the directory");
        let path = directory.join("snapshot");
        std::fs::write(&path, b"old").expect("the old file");
        Disk.write(&path, b"new").expect("written");
        assert_eq!(std::fs::read(&path).expect("read"), b"new");
        let entries = std::fs::read_dir(&directory).expect("listed").count();
        assert_eq!(entries, 1, "no partial left");
        assert!(
            Disk.write(&directory.join("missing/snapshot"), b"x")
                .is_err()
        );
        assert!(InMemory::default().write(&path, b"x").is_err());
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_file_in_memory_is_found_by_its_path_resolved_and_no_other() {
        let files = InMemory::default().with(Path::new("third_party/image.bin"), vec![1, 2]);
        let read = files
            .read(Path::new("boards/../third_party/./image.bin"))
            .expect("found");
        assert_eq!(read, [1, 2]);
        assert!(files.read(Path::new("image.bin")).is_err());
    }
}
