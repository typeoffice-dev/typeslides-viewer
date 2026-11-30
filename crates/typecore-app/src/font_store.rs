//! The one source of the app font set an app reads on the desktop and on the web
//! ([`FontStore`]): the essential groups the app ships, and every other group only once the
//! user confirmed it and it was fetched (viewer.md 「글꼴」, plan 04 D11).
//!
//! A file of a group that has not arrived answers `WouldBlock`, so the builder marks the text
//! that needs it as waiting and the page is not drawn with another face
//! ([`slideglance_font::AppLookup::Waiting`]). The store never fetches: [`crate::font_fetch`]
//! does, on the user's confirmation, and hands each file it checked to the store
//! ([`FontStore::take`]), which counts the arrival so the next build lays out again only the
//! text that waited ([`AppFontSource::generation`]).
//!
//! On the desktop the files are read from folders: the one the app ships (the essential
//! groups) and the app data's font folder, where fetched groups are kept. On the web they are
//! held in memory, as the page fetched them or read them back from the browser's storage; the
//! essential groups arrive there too, fetched without asking as the page opens.
//!
//! Bound: one entry per file of `fonts.lock`; the memory holds at most the files of the lock.

use std::collections::BTreeMap;
use std::io;
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use sha2::{Digest, Sha256};
use slideglance_font::{
    AppFontError, AppFontFile, AppFontGroup, AppFontSource, AppFonts, app_font_files,
    app_font_groups,
};
use typecore_l10n::Message;

use crate::keys::{VIEWER_FONTS_NO_FACE, VIEWER_FONTS_UNREAD};

use crate::font_fetch::FetchFailure;

/// The name of the folder in the app data that holds the fetched groups.
#[cfg(not(target_arch = "wasm32"))]
pub const FETCHED_FOLDER: &str = "fonts";

/// The app font set's files as the app reads them: shipped, fetched on confirmation, or
/// waiting. Clones share the files, so the fetch keeps one to hand files to while the set
/// reads through another.
#[derive(Clone, Debug)]
pub struct FontStore {
    shared: Arc<Shared>,
}

#[derive(Debug)]
struct Shared {
    /// Every file of the lock, by file name.
    files: BTreeMap<String, AppFontFile>,
    /// The groups of the lock, in its order.
    groups: Vec<AppFontGroup>,
    /// The folder the app ships its fonts in; `None` on the web.
    #[cfg(not(target_arch = "wasm32"))]
    shipped: Option<PathBuf>,
    /// The folder the fetched groups are kept in; `None` on the web.
    #[cfg(not(target_arch = "wasm32"))]
    fetched: Option<PathBuf>,
    /// The files that arrived in memory, by file name.
    memory: Mutex<BTreeMap<String, Arc<Vec<u8>>>>,
    /// Whether a missing file of an essential group is still on its way (the web, which
    /// fetches those files as the page opens) rather than missing from the app.
    essential_arrive: bool,
    /// How many files arrived since the store was made.
    arrivals: AtomicU64,
}

impl FontStore {
    /// The desktop's store: the essential groups read from `shipped`, the app's font folder,
    /// and the fetched groups from `fetched`, the app data's font folder. A file in neither
    /// folder answers `NotFound` for an essential group and `WouldBlock` for any other.
    ///
    /// # Errors
    ///
    /// [`AppFontError::Lock`] when the lock does not read.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn desktop(
        shipped: Option<PathBuf>,
        fetched: Option<PathBuf>,
    ) -> Result<Self, AppFontError> {
        Self::make(shipped, fetched, false)
    }

    /// The browser's store: every file arrives in memory ([`FontStore::insert`]); until it has,
    /// it answers `WouldBlock`.
    ///
    /// # Errors
    ///
    /// [`AppFontError::Lock`] when the lock does not read.
    pub fn browser() -> Result<Self, AppFontError> {
        #[cfg(not(target_arch = "wasm32"))]
        return Self::make(None, None, true);
        #[cfg(target_arch = "wasm32")]
        Self::make(true)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn make(
        shipped: Option<PathBuf>,
        fetched: Option<PathBuf>,
        essential_arrive: bool,
    ) -> Result<Self, AppFontError> {
        Ok(Self::of(
            app_font_files()?,
            app_font_groups()?,
            shipped,
            fetched,
            essential_arrive,
        ))
    }

    #[cfg(target_arch = "wasm32")]
    fn make(essential_arrive: bool) -> Result<Self, AppFontError> {
        let files = app_font_files()?;
        let groups = app_font_groups()?;
        Ok(FontStore {
            shared: Arc::new(Shared {
                files: files.into_iter().map(|f| (f.file.clone(), f)).collect(),
                groups,
                memory: Mutex::new(BTreeMap::new()),
                essential_arrive,
                arrivals: AtomicU64::new(0),
            }),
        })
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn of(
        files: Vec<AppFontFile>,
        groups: Vec<AppFontGroup>,
        shipped: Option<PathBuf>,
        fetched: Option<PathBuf>,
        essential_arrive: bool,
    ) -> Self {
        FontStore {
            shared: Arc::new(Shared {
                files: files.into_iter().map(|f| (f.file.clone(), f)).collect(),
                groups,
                shipped,
                fetched,
                memory: Mutex::new(BTreeMap::new()),
                essential_arrive,
                arrivals: AtomicU64::new(0),
            }),
        }
    }

    /// The groups of the lock, in its order.
    #[must_use]
    pub fn groups(&self) -> &[AppFontGroup] {
        &self.shared.groups
    }

    /// The group `id`, if the lock names it.
    #[must_use]
    pub fn group(&self, id: &str) -> Option<&AppFontGroup> {
        self.shared.groups.iter().find(|g| g.id == id)
    }

    /// The lock's entry of `file`.
    #[must_use]
    pub fn file(&self, file: &str) -> Option<&AppFontFile> {
        self.shared.files.get(file)
    }

    /// The folder the fetched groups are kept in (desktop).
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub fn fetched_folder(&self) -> Option<&Path> {
        self.shared.fetched.as_deref()
    }

    /// Whether `file` can be read now: it arrived in memory or stands in a folder.
    #[must_use]
    pub fn holds(&self, file: &str) -> bool {
        if self.memory().contains_key(file) {
            return true;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.path_of(file).is_some() {
            return true;
        }
        false
    }

    /// Whether every file of `group` can be read now.
    #[must_use]
    pub fn holds_group(&self, group: &str) -> bool {
        self.group(group)
            .is_some_and(|g| g.files.iter().all(|f| self.holds(f)))
    }

    /// The files of `group` that cannot be read yet, in lock order.
    #[must_use]
    pub fn missing_of(&self, group: &str) -> Vec<&AppFontFile> {
        self.group(group)
            .map(|g| {
                g.files
                    .iter()
                    .filter(|f| !self.holds(f))
                    .filter_map(|f| self.shared.files.get(f))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Whether `group` was fetched: a group the app does not ship whose files all stand in the
    /// fetched folder or arrived in memory.
    #[must_use]
    pub fn fetched_group(&self, group: &str) -> bool {
        self.group(group)
            .is_some_and(|g| !g.essential && self.holds_group(group))
    }

    /// The bytes the fetched groups hold.
    #[must_use]
    pub fn fetched_bytes(&self) -> u64 {
        self.shared
            .groups
            .iter()
            .filter(|g| self.fetched_group(&g.id))
            .map(|g| g.bytes)
            .sum()
    }

    /// Takes `bytes` as `file` once they are the file the lock pins: on the desktop written to
    /// the fetched folder (through a temporary file renamed over it, so a reader never sees half
    /// a file), on the web held in memory; then counts the arrival.
    ///
    /// # Errors
    ///
    /// [`FetchFailure::Corrupt`] when the lock lists no such file or the bytes are not the
    /// ones it pins, [`FetchFailure::Write`] when the file cannot be written.
    pub fn take(&self, file: &str, bytes: Arc<Vec<u8>>) -> Result<(), FetchFailure> {
        let entry = self.shared.files.get(file).ok_or(FetchFailure::Corrupt)?;
        let digest: [u8; 32] = Sha256::digest(bytes.as_slice()).into();
        if digest != entry.sha256 {
            return Err(FetchFailure::Corrupt);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(dir) = &self.shared.fetched {
            write_whole(dir, file, &bytes).map_err(|e| {
                log::warn!("{file} could not be kept in {}: {e}", dir.display());
                FetchFailure::Write
            })?;
            self.count_arrival();
            return Ok(());
        }
        self.memory().insert(file.to_string(), bytes);
        self.count_arrival();
        Ok(())
    }

    /// Forgets the fetched files of `group`: drops them from memory and, on the desktop,
    /// removes them from the fetched folder. A face already read keeps drawing until the
    /// document is opened again.
    ///
    /// # Errors
    ///
    /// The file system's refusal to remove a file; the files before it are removed.
    pub fn forget_group(&self, group: &str) -> io::Result<()> {
        let Some(g) = self.group(group).filter(|g| !g.essential) else {
            return Ok(());
        };
        let mut memory = self.memory();
        for file in &g.files {
            memory.remove(file);
        }
        drop(memory);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(dir) = &self.shared.fetched {
            for file in &g.files {
                match std::fs::remove_file(dir.join(file)) {
                    Ok(()) => {}
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                    Err(e) => return Err(e),
                }
            }
        }
        Ok(())
    }

    fn count_arrival(&self) {
        self.shared.arrivals.fetch_add(1, Ordering::Release);
    }

    fn memory(&self) -> MutexGuard<'_, BTreeMap<String, Arc<Vec<u8>>>> {
        self.shared
            .memory
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Where `file` stands: the shipped folder first, then the fetched one.
    #[cfg(not(target_arch = "wasm32"))]
    fn path_of(&self, file: &str) -> Option<PathBuf> {
        [&self.shared.shipped, &self.shared.fetched]
            .into_iter()
            .flatten()
            .map(|dir| dir.join(file))
            .find(|path| path.is_file())
    }
}

impl AppFontSource for FontStore {
    fn read(&self, file: &str) -> io::Result<Arc<Vec<u8>>> {
        if let Some(bytes) = self.memory().get(file) {
            return Ok(Arc::clone(bytes));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = self.path_of(file) {
            return std::fs::read(&path).map(Arc::new).map_err(|error| {
                io::Error::new(error.kind(), format!("{}: {error}", path.display()))
            });
        }
        let essential = self.shared.files.get(file).is_some_and(|f| f.essential);
        if essential && !self.shared.essential_arrive {
            Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("{file} is not among the app's fonts"),
            ))
        } else {
            Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                format!("{file} has not arrived"),
            ))
        }
    }

    fn generation(&self) -> u64 {
        self.shared.arrivals.load(Ordering::Acquire)
    }

    fn has_arrived(&self, file: &str) -> bool {
        self.holds(file)
    }
}

/// Writes `bytes` as `file` in `dir` through a temporary file renamed over it.
#[cfg(not(target_arch = "wasm32"))]
pub fn write_whole(dir: &Path, file: &str, bytes: &[u8]) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let temporary = dir.join(format!(".{file}.{}.tmp", std::process::id()));
    if let Err(e) = std::fs::write(&temporary, bytes) {
        // A write cut short leaves part of the file; it is ours to remove.
        let _ = std::fs::remove_file(&temporary);
        return Err(e);
    }
    std::fs::rename(&temporary, dir.join(file)).inspect_err(|_| {
        // The temporary copy is ours to remove.
        let _ = std::fs::remove_file(&temporary);
    })
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

/// The app font set a document is laid out and drawn in, or why there is none. A layout refuses
/// a set that reads none of the faces every resolver chain ends in ([`AppFonts::reads_a_face`]),
/// so such a set is answered with its first unread file and the document is opened without one:
/// its pages are drawn with no words and the reason is shown.
///
/// # Errors
///
/// The message to show when the set's lock does not read or the set reads no face.
pub fn readable_fonts(set: Result<AppFonts, AppFontError>) -> Result<Arc<AppFonts>, Message> {
    let set = set.map_err(|_| Message::from(VIEWER_FONTS_UNREAD))?;
    if !set.reads_a_face() {
        return Err(Message::from(VIEWER_FONTS_NO_FACE));
    }
    Ok(Arc::new(set))
}
