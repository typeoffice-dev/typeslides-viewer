//! Where a session keeps a change, and how it knows its own writes from changes made outside.
//!
//! The session's own write reaches its watch like a change from outside. The files of a document
//! folder then read as held, which changes nothing; a package file written is known by its length
//! and time ([`Stamp`]) and not imported again.

#[cfg(not(target_arch = "wasm32"))]
use std::collections::BTreeSet;
#[cfg(not(target_arch = "wasm32"))]
use std::io;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
#[cfg(not(target_arch = "wasm32"))]
use std::time::SystemTime;

#[cfg(not(target_arch = "wasm32"))]
use crate::Report;
#[cfg(not(target_arch = "wasm32"))]
use crate::SessionError;
#[cfg(not(target_arch = "wasm32"))]
use typecore_doc::read_deck_file;
#[cfg(not(target_arch = "wasm32"))]
use typecore_model::assets::AssetError;

#[cfg(not(target_arch = "wasm32"))]
use super::Place;
use super::Session;

/// Where a change of the parts' hidden state was kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Saved {
    /// Written into the document folder or the package file the session reads.
    File,
    /// Written into the package file the session reads, which carried a digital signature over a
    /// part the change rewrote: the signature was dropped, as the product's application drops it.
    FileSignatureDropped,
    /// Held in memory only: the session reads its document from no file, and the change is gone
    /// when it closes.
    Memory,
}

/// A file as the session last wrote it: its length and modification time.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    len: u64,
    modified: Option<SystemTime>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Stamp {
    pub fn of(file: &Path) -> io::Result<Self> {
        let meta = std::fs::metadata(file)?;
        Ok(Stamp {
            len: meta.len(),
            modified: meta.modified().ok(),
        })
    }
}

/// The package file as the session last wrote it, shared with the thread that writes its ink. The
/// thread holds the lock from the rename on until the stamp of the file it renamed into place
/// is set, so a look at the file under the lock finds the stamp of the last write finished.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, Default)]
pub struct Own(Arc<Mutex<Option<Stamp>>>);

#[cfg(not(target_arch = "wasm32"))]
impl Own {
    pub fn lock(&self) -> MutexGuard<'_, Option<Stamp>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn set(&self, stamp: Stamp) {
        *self.lock() = Some(stamp);
    }
}

impl Session {
    /// Where a change of this session is kept.
    pub fn saved_to(&self) -> Saved {
        #[cfg(not(target_arch = "wasm32"))]
        if self.followed.is_some() {
            return Saved::File;
        }
        Saved::Memory
    }

    /// Whether what the watch holds is a change made from outside, for a window that waits
    /// for one before it takes the changes: drains the watch and keeps what it reports for the
    /// next drain, unless all it reports is the session's own write (files that read as held,
    /// the package file as the session wrote it, the write lock taken and let go), which is let
    /// go. A document gone, or nothing followed, answers `true`: the next drain finds out.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn outside_change(&mut self) -> Result<bool, SessionError> {
        let Some(followed) = &self.followed else {
            return Ok(true);
        };
        let Some(watch) = followed.watch.as_ref().filter(|_| followed.here()) else {
            return Ok(true);
        };
        let report = watch.drain()?;
        let writer = self.writer().cloned();
        if report.lock {
            self.read_writer();
        }
        let lock = self.writer() != writer.as_ref();
        let mut report = self.without_own(report)?;
        report.lock = false;
        if lock || report.everything || !report.paths.is_empty() {
            match &mut self.stashed {
                Some(stashed) => {
                    stashed.everything |= report.everything;
                    stashed.paths.extend(report.paths);
                }
                None => self.stashed = Some(report),
            }
        }
        Ok(self.stashed.is_some())
    }

    /// `report` without the session's own write: the paths of a document folder whose files read
    /// as held, and for a package file, a file whose length and time are those it wrote.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn without_own(&self, mut report: Report) -> Result<Report, SessionError> {
        match self.followed.as_ref().map(|f| &f.place) {
            Some(Place::Package(package)) => {
                let own = package.own.lock();
                if own.is_some() && Stamp::of(&package.file).ok() == *own {
                    report.paths.clear();
                    report.everything = false;
                }
            }
            Some(Place::Folder(folder)) if !report.everything => {
                let mut outside = BTreeSet::new();
                for path in std::mem::take(&mut report.paths) {
                    let on_disk = read_deck_file(&folder.root, &path).ok();
                    let held = match self.files.read(&path) {
                        Ok(bytes) => Some(bytes.to_vec()),
                        Err(AssetError::Unknown(_)) => None,
                        Err(_) => {
                            outside.insert(path);
                            continue;
                        }
                    };
                    if on_disk != held {
                        outside.insert(path);
                    }
                }
                report.paths = outside;
            }
            _ => {}
        }
        Ok(report)
    }
}
