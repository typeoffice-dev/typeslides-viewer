//! The write lock: one writer per deck.
//!
//! The session that opens a deck folder takes an exclusive advisory lock on
//! `.slideglance/lock` under it and writes its process id and program name into the file. A
//! second session asking for the same deck, in this process or another, is refused with that
//! holder named. The operating system releases the lock when the holder closes the file or
//! dies, so a lock left by a crashed process never blocks the deck.
//!
//! A session that views the deck reads the holder without taking the lock ([`Holder::of`]):
//! it asks for a shared lock on the file and lets it go at once. A writer's lock refuses it,
//! and then the name the file holds is the writer's; granted, no writer holds the deck and a
//! name left in the file is a crashed writer's. A view asks when it opens and when the lock
//! file is reported changed, which a writer's own write of its name causes after it holds the
//! lock; only a writer asking at the instant a view opens is refused as by another writer.

use std::fmt;
#[cfg(not(target_arch = "wasm32"))]
use std::fs::{File, OpenOptions, TryLockError};
#[cfg(not(target_arch = "wasm32"))]
use std::io::{Read, Seek, SeekFrom, Write};
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

#[cfg(not(target_arch = "wasm32"))]
use crate::SessionError;

/// The lock file, under the deck folder.
pub const LOCK_FILE: &str = ".slideglance/lock";

/// The process that holds a deck's write lock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holder {
    pub pid: u32,
    pub program: String,
}

impl fmt::Display for Holder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (process {})", self.program, self.pid)
    }
}

impl Holder {
    /// The program that holds the write lock of the deck folder `root` now, read without
    /// taking the lock; `None` when no session holds it, or the lock file cannot be read and
    /// so names no one.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn of(root: &Path) -> Option<Self> {
        let mut file = File::open(root.join(LOCK_FILE)).ok()?;
        match file.try_lock_shared() {
            // No writer holds the lock: a name the file still holds is a crashed writer's.
            Ok(()) => None,
            // A file system without advisory locks answers by the name alone.
            Err(TryLockError::WouldBlock | TryLockError::Error(_)) => {
                let mut text = String::new();
                file.read_to_string(&mut text).ok()?;
                Holder::read(&text)
            }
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
        })
    }
}

/// A deck's write lock, held until dropped.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
pub struct WriteLock {
    file: File,
}

#[cfg(not(target_arch = "wasm32"))]
impl WriteLock {
    /// Takes the write lock of the deck folder `root`.
    pub fn acquire(root: &Path) -> Result<Self, SessionError> {
        let path = root.join(LOCK_FILE);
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
    use super::*;

    #[test]
    fn a_holder_reads_back_as_written() {
        let h = Holder {
            pid: 42,
            program: "slideglance editor".into(),
        };
        assert_eq!(Holder::read(&h.write()), Some(h));
        assert_eq!(Holder::read(""), None);
    }
}
