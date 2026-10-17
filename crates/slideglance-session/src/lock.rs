//! The write lock: one writer per deck.
//!
//! The session that opens a deck folder takes an exclusive advisory lock on
//! `.slideglance/lock` under it and writes its process id and program name into the file. A
//! second session asking for the same deck, in this process or another, is refused with that
//! holder named. The operating system releases the lock when the holder closes the file or
//! dies, so a lock left by a crashed process never blocks the deck.

use std::fmt;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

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
    /// This process.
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

    fn write(&self) -> String {
        format!("pid {}\nprogram {}\n", self.pid, self.program)
    }

    /// The holder a lock file names, or `None` when it names none (the holder has not
    /// written it yet).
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
#[derive(Debug)]
pub struct WriteLock {
    file: File,
}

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

impl Drop for WriteLock {
    fn drop(&mut self) {
        // The holder line goes with the lock. Closing the file releases the lock itself,
        // whether or not clearing the line succeeds, so its failure changes nothing.
        let _ = self.file.set_len(0);
    }
}

#[cfg(test)]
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
