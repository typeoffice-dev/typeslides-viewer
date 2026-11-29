//! Hiding slides from the slide show: the one change a session that views its deck makes.
//!
//! The slide's state is written where the deck lives. In a deck folder, the slide element's
//! `hidden` prop is written into its source under the folder's write lock, taken for the write
//! alone, so a session writing the deck refuses it with its holder named. In a PPTX file, the
//! slide part's `show` attribute is written into the package, every other entry copied as
//! stored ([`set_slides_hidden`]), and the imported sources take the same change; a package
//! encrypted with a password is refused ([`SlidesError::Package`]), since writing it would need
//! it encrypted again. A deck read
//! from memory takes it in memory only ([`Saved::Memory`]). In every case the sources change by
//! patches and the deck is built again through the fast path, which builds again the slides
//! whose sources changed.
//!
//! A session that views its deck keeps no history, so the change is not undone; hiding a slide
//! and showing it again writes its sources back as they were. A session that writes its deck
//! records the change as a step of its history like any other edit.
//!
//! The session's own write reaches its watch like a change from outside. The files of a deck
//! folder then read as held, which changes nothing; a PPTX file written is known by its length
//! and time ([`Stamp`]) and not imported again.

use crate::product::SlidesOf;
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
use slideglance_doc::AssetError;
use slideglance_doc::{DeckModel, slides_hidden_patches};
#[cfg(not(target_arch = "wasm32"))]
use slideglance_pptx::set_slides_hidden;
#[cfg(not(target_arch = "wasm32"))]
use typecore_doc::{read_deck_file, write_by_rename};
#[cfg(not(target_arch = "wasm32"))]
use typecore_package::ReadLimits;

#[cfg(not(target_arch = "wasm32"))]
use super::Place;
use super::Session;
#[cfg(not(target_arch = "wasm32"))]
use crate::PRESENTATION_FOLDER;
use crate::SlidesError;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::Report;
use typecore_session::SessionError;
use typecore_session::SourcePatch;
#[cfg(not(target_arch = "wasm32"))]
use typecore_session::WriteLock;
use typecore_session::{Change, Entry, Origin};

/// Where a change of the slides' hidden state was kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Saved {
    /// Written into the deck folder or the PPTX file the session reads.
    File,
    /// Written into the PPTX file the session reads, which carried a digital signature over a
    /// part the change rewrote: the signature was dropped, as PowerPoint drops it.
    FileSignatureDropped,
    /// Held in memory only: the session reads its deck from no file, and the change is gone
    /// when it closes.
    Memory,
}

/// A file as the session last wrote it: its length and modification time.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Stamp {
    len: u64,
    modified: Option<SystemTime>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Stamp {
    pub(super) fn of(file: &Path) -> io::Result<Self> {
        let meta = std::fs::metadata(file)?;
        Ok(Stamp {
            len: meta.len(),
            modified: meta.modified().ok(),
        })
    }
}

/// The PPTX file as the session last wrote it, shared with the thread that writes its ink. The
/// thread holds the lock from the rename on until the stamp of the file it renamed into place
/// is set, so a look at the file under the lock finds the stamp of the last write finished.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, Default)]
pub(super) struct Own(Arc<Mutex<Option<Stamp>>>);

#[cfg(not(target_arch = "wasm32"))]
impl Own {
    pub(super) fn lock(&self) -> MutexGuard<'_, Option<Stamp>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn set(&self, stamp: Stamp) {
        *self.lock() = Some(stamp);
    }
}

impl Session {
    /// Hides the slides at `slides` from the slide show (`hidden`) or shows them there again,
    /// writing the change where the deck lives, and builds again. A slide already so is left
    /// as it is. Refused when the current sources do not build ([`SessionError::Unbuilt`]),
    /// when a slide's state is not written on the slide's own element
    /// ([`SlidesError::Hidden`]), and for a deck folder another session writes
    /// ([`SessionError::Locked`]).
    pub fn set_slides_hidden(
        &mut self,
        slides: &BTreeSet<usize>,
        hidden: bool,
    ) -> Result<Saved, SessionError> {
        // The package is written whole from the file on disk: the ink written later goes first.
        #[cfg(not(target_arch = "wasm32"))]
        self.wait_for_ink_writes();
        let built = match (&self.built, &self.problem) {
            (Some(built), None) => built,
            _ => return Err(SessionError::Unbuilt),
        };
        let changes: Vec<Change> = slides_hidden_patches(built, &self.files, slides, hidden)
            .map_err(SlidesError::Hidden)?
            .into_iter()
            .map(|p| {
                Change::Patch(SourcePatch {
                    file: p.file,
                    range: p.range,
                    text: p.text,
                })
            })
            .collect();
        // What each slide's state is now, for the package's record of what differs from the one
        // opened.
        let deck_model = DeckModel::of(built);
        let before: Vec<(usize, bool)> = slides
            .iter()
            .map(|slide| {
                let hidden_now = deck_model
                    .deck
                    .slides
                    .get(*slide)
                    .is_some_and(|s| s.slide.show == Some(false));
                (*slide, hidden_now)
            })
            .collect();
        let saved = self.saved_to();
        if changes.is_empty() {
            return Ok(saved);
        }
        if !self.viewing {
            self.change(changes, Origin::Edit, Vec::new())?;
            return Ok(saved);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let (_lock, signature_dropped) = self.write_hidden(slides, hidden)?;
        let entry = Entry {
            origin: Origin::Edit,
            changes,
            parts: Vec::new(),
            mark: None,
        };
        let back = entry.apply(&mut self.files)?;
        let touched = entry.files();
        if let Err(e) = self.write(&touched) {
            back.apply(&mut self.files)?;
            return Err(e);
        }
        if let Some(held) = &mut self.slides_mut().held {
            held.record_hidden(&before, hidden);
        }
        self.mark(touched);
        self.build();
        #[cfg(not(target_arch = "wasm32"))]
        if signature_dropped {
            return Ok(Saved::FileSignatureDropped);
        }
        Ok(saved)
    }

    /// Where a change of this session is kept.
    pub(super) fn saved_to(&self) -> Saved {
        #[cfg(not(target_arch = "wasm32"))]
        if self.followed.is_some() {
            return Saved::File;
        }
        Saved::Memory
    }

    /// For a session that views a deck folder, takes its write lock for the write that
    /// follows; for one that views a PPTX file, writes the slides' state into the package, and
    /// says whether that dropped a digital signature.
    #[cfg(not(target_arch = "wasm32"))]
    fn write_hidden(
        &mut self,
        slides: &BTreeSet<usize>,
        hidden: bool,
    ) -> Result<(Option<WriteLock>, bool), SessionError> {
        match self.followed.as_mut().map(|f| &mut f.place) {
            Some(Place::Folder(folder)) => Ok((
                Some(WriteLock::acquire(&folder.root, &PRESENTATION_FOLDER)?),
                false,
            )),
            Some(Place::Package(package)) => {
                let (stamp, signature_dropped) =
                    write_package(&package.file, &package.limits, slides, hidden)?;
                package.own.set(stamp);
                Ok((None, signature_dropped))
            }
            None => Ok((None, false)),
        }
    }

    /// Whether what the watch holds is a change made from outside, for a window that waits
    /// for one before it takes the changes: drains the watch and keeps what it reports for the
    /// next drain, unless all it reports is the session's own write (files that read as held,
    /// the PPTX file as the session wrote it, the write lock taken and let go), which is let
    /// go. A deck gone, or nothing followed, answers `true`: the next drain finds out.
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

    /// `report` without the session's own write: the paths of a deck folder whose files read
    /// as held, and for a PPTX file, a file whose length and time are those it wrote.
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

/// Writes the slides' hidden state into the PPTX file `file`, read within `limits`, by a file
/// renamed into its place; returns the file as written and whether writing dropped a digital
/// signature.
#[cfg(not(target_arch = "wasm32"))]
fn write_package(
    file: &Path,
    limits: &ReadLimits,
    slides: &BTreeSet<usize>,
    hidden: bool,
) -> Result<(Stamp, bool), SessionError> {
    let io = |error| SessionError::Io {
        path: file.to_path_buf(),
        error,
    };
    let bytes = std::fs::read(file).map_err(io)?;
    let written =
        set_slides_hidden(&bytes, slides, hidden, limits).map_err(SlidesError::Package)?;
    if written.bytes != bytes {
        write_by_rename(file, &written.bytes).map_err(io)?;
    }
    Ok((Stamp::of(file).map_err(io)?, !written.warnings.is_empty()))
}
