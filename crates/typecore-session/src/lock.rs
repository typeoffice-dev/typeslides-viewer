//! The write lock: one writer per document.
//!
//! The session that opens a document folder takes an exclusive advisory lock on the lock file its
//! product's [`DocumentFolder`] names under it and writes its process id and program name into the
//! file. A second session asking for the same document, in this process or another, is refused with
//! that holder named. The operating system releases the lock when the holder closes the file or
//! dies, so a lock left by a crashed process never blocks the document.
//!
//! A session that views the document reads the holder without taking the lock ([`Holder::of`]): it
//! asks for a shared lock on the file and lets it go at once. A writer's lock refuses it, and then
//! the name the file holds is the writer's; granted, no writer holds the document and a name left
//! in the file is a crashed writer's. A view asks when it opens and when the lock file is reported
//! changed, which a writer's own write of its name causes after it holds the lock; only a writer
//! asking at the instant a view opens is refused as by another writer.
//!
//! The document folder is not trusted: a view reads the lock file only when it is a regular file,
//! opened without following a link and without waiting on a pipe, and reads at most
//! [`HOLDER_BYTES`] of it.

use std::fmt;
#[cfg(not(target_arch = "wasm32"))]
use std::fs::{File, OpenOptions, TryLockError};
#[cfg(not(target_arch = "wasm32"))]
use std::io::{Read, Seek, SeekFrom, Write};
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

#[cfg(not(target_arch = "wasm32"))]
use crate::error::SessionError;
#[cfg(not(target_arch = "wasm32"))]
use crate::folder::DocumentFolder;

/// The most bytes of the lock file a view reads: the two lines a writer writes, its process id
/// and its program's file name, which a file system bounds at 255 bytes.
pub const HOLDER_BYTES: u64 = 4096;

/// The process that holds a document's write lock, or in the browser the tab that does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holder {
    /// The process id; 0 for a browser tab, which has none to give.
    pub pid: u32,
    /// The program's file name, or the holding tab's title.
    pub program: String,
    /// For a browser tab, when it took the lock, as the tab recorded it.
    pub tab_opened: Option<String>,
}

impl fmt::Display for Holder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.tab_opened {
            Some(opened) => write!(f, "{} (a browser tab, since {opened})", self.program),
            None => write!(f, "{} (process {})", self.program, self.pid),
        }
    }
}

impl Holder {
    /// The program that holds the write lock of the document folder `root` now, read without
    /// taking the lock; `None` when no session holds it, or the lock file cannot be read and
    /// so names no one.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn of(root: &Path, folder: &DocumentFolder) -> Option<Self> {
        let file = open_regular(&root.join(folder.lock_file()))?;
        match file.try_lock_shared() {
            // No writer holds the lock: a name the file still holds is a crashed writer's.
            Ok(()) => None,
            Err(TryLockError::WouldBlock) => {
                let mut text = String::new();
                file.take(HOLDER_BYTES).read_to_string(&mut text).ok()?;
                Holder::read(&text)
            }
            // A file system that cannot answer the lock names no holder.
            Err(TryLockError::Error(_)) => None,
        }
    }

    /// This process.
    #[cfg(not(target_arch = "wasm32"))]
    fn this() -> Self {
        let program = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "unknown program".to_string());
        Holder {
            pid: std::process::id(),
            program,
            tab_opened: None,
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn write(&self) -> String {
        format!("pid {}\nprogram {}\n", self.pid, self.program)
    }

    /// The holder a lock file names, or `None` when it names none (the holder has not
    /// written it yet).
    #[cfg(not(target_arch = "wasm32"))]
    fn read(text: &str) -> Option<Self> {
        let mut pid = None;
        let mut program = None;
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("pid ") {
                pid = v.trim().parse().ok();
            } else if let Some(v) = line.strip_prefix("program ") {
                program = Some(v.to_string());
            }
        }
        Some(Holder {
            pid: pid?,
            program: program?,
            tab_opened: None,
        })
    }
}

/// The file at `path` opened to read, when it is a regular file: a link is not followed and a
/// pipe is not waited on; `None` for anything else or a file that cannot be opened.
#[cfg(not(target_arch = "wasm32"))]
fn open_regular(path: &Path) -> Option<File> {
    if !std::fs::symlink_metadata(path).ok()?.file_type().is_file() {
        return None;
    }
    let mut options = OpenOptions::new();
    options.read(true);
    // Unix opens the path itself, not a link put there after the check, and does not wait for a
    // pipe's writer; elsewhere the check above is all there is.
    #[cfg(unix)]
    options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    let file = options.open(path).ok()?;
    file.metadata().ok()?.is_file().then_some(file)
}

/// A document's write lock, held until dropped.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
pub struct WriteLock {
    file: File,
}

#[cfg(not(target_arch = "wasm32"))]
impl WriteLock {
    /// Takes the write lock of the document folder `root`, in the product's `folder`.
    pub fn acquire(root: &Path, folder: &DocumentFolder) -> Result<Self, SessionError> {
        let path = root.join(folder.lock_file());
        let io = |error| SessionError::Io {
            path: path.clone(),
            error,
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(io)?;
        }
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(io)?;
        match file.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                let mut text = String::new();
                file.read_to_string(&mut text).map_err(io)?;
                return Err(SessionError::Locked {
                    holder: Holder::read(&text),
                });
            }
            Err(TryLockError::Error(error)) => return Err(io(error)),
        }
        file.set_len(0).map_err(io)?;
        file.seek(SeekFrom::Start(0)).map_err(io)?;
        file.write_all(Holder::this().write().as_bytes())
            .and_then(|()| file.flush())
            .map_err(io)?;
        Ok(WriteLock { file })
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for WriteLock {
    fn drop(&mut self) {
        // The holder line goes with the lock. Closing the file releases the lock itself,
        // whether or not clearing the line succeeds, so its failure changes nothing.
        let _ = self.file.set_len(0);
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use super::*;

    /// The folder the tests keep the lock in.
    const FOLDER: DocumentFolder = DocumentFolder {
        document_dir: ".document",
        kept: &[],
        storage_prefix: "document",
    };

    #[test]
    fn a_holder_reads_back_as_written() {
        let h = Holder {
            pid: 42,
            program: "an editor".into(),
            tab_opened: None,
        };
        assert_eq!(Holder::read(&h.write()), Some(h));
        assert_eq!(Holder::read(""), None);
    }

    /// A document folder of its own under the test's temporary directory, with its
    /// [`FOLDER`] folder.
    fn deck(name: &str) -> PathBuf {
        let root = std::env::temp_dir()
            .join(format!("session-lock-{}", std::process::id()))
            .join(name);
        if root.exists() {
            std::fs::remove_dir_all(&root).unwrap();
        }
        std::fs::create_dir_all(root.join(FOLDER.document_dir)).unwrap();
        root
    }

    /// `text` written to `path`, the file held under an exclusive lock as a writer holds it.
    fn held(path: &Path, text: &str) -> File {
        std::fs::write(path, text).unwrap();
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .unwrap();
        file.try_lock().unwrap();
        file
    }

    #[test]
    fn a_writer_holding_the_lock_is_named() {
        let root = deck("named");
        let _lock = held(&root.join(FOLDER.lock_file()), "pid 7\nprogram editor\n");
        assert_eq!(
            Holder::of(&root, &FOLDER),
            Some(Holder {
                pid: 7,
                program: "editor".into(),
                tab_opened: None,
            })
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_lock_file_that_is_a_link_names_no_one() {
        let root = deck("link");
        let elsewhere = root.join("elsewhere");
        let _lock = held(&elsewhere, "pid 7\nprogram editor\n");
        std::os::unix::fs::symlink(&elsewhere, root.join(FOLDER.lock_file())).unwrap();
        assert_eq!(Holder::of(&root, &FOLDER), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_lock_file_that_is_a_pipe_names_no_one_without_waiting() {
        let root = deck("pipe");
        let made = std::process::Command::new("mkfifo")
            .arg(root.join(FOLDER.lock_file()))
            .status()
            .unwrap();
        assert!(made.success());
        let (sent, got) = std::sync::mpsc::channel();
        std::thread::spawn(move || sent.send(Holder::of(&root, &FOLDER)));
        let read = got.recv_timeout(Duration::from_secs(5));
        assert_eq!(read, Ok(None), "read without waiting on the pipe");
    }

    #[test]
    fn an_oversized_lock_file_is_read_to_the_bound() {
        let root = deck("oversized");
        let long = "a".repeat(5 * HOLDER_BYTES as usize);
        let _lock = held(
            &root.join(FOLDER.lock_file()),
            &format!("pid 7\nprogram {long}\n"),
        );
        let holder = Holder::of(&root, &FOLDER).unwrap();
        assert!(
            holder.program.len() < HOLDER_BYTES as usize,
            "read to the bound"
        );
    }
}
