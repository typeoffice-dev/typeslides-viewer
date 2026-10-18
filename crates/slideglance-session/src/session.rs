//! The session: the one owner of an open deck's sources and the build made from them.

use std::collections::BTreeSet;
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;

#[cfg(not(target_arch = "wasm32"))]
use slideglance_doc::disk_path;
use slideglance_doc::{AssetError, Built, Changed, DocError, Files, Memo, Sources, Work};
use slideglance_font::AppFonts;
#[cfg(not(target_arch = "wasm32"))]
use slideglance_model::assets::ASSET_BUDGET;

use crate::SessionError;
use crate::cache::PartChanges;
use crate::history::{Change, Entry, History, Origin};
#[cfg(not(target_arch = "wasm32"))]
use crate::lock::WriteLock;
use crate::patch::SourcePatch;
#[cfg(not(target_arch = "wasm32"))]
use crate::watch::{FolderWatch, Report};

/// A deck folder a session reads, and writes to unless it only views it.
#[cfg(not(target_arch = "wasm32"))]
struct Folder {
    root: PathBuf,
    watch: FolderWatch,
    // Held for as long as the session; dropping it releases the deck. `None` for a session
    // that only views the deck.
    _lock: Option<WriteLock>,
}

/// An open deck: its files, the last build, the history of changes, and for a deck opened
/// from a folder, the write lock and the watch on it.
///
/// Every change goes through the session: an edit applies its source patches, writes the
/// files it changed when the deck has a folder, records how to undo it and builds the deck
/// again through the fast path.
///
/// Bound: the module sources whole, and of every other file its bytes up to the asset budget
/// in one store the session's files, the memo's build and the session's build share
/// ([`Sources`]); released after every build, for a deck opened from a folder.
pub struct Session {
    files: Sources,
    entry: String,
    fonts: Option<Arc<AppFonts>>,
    memo: Memo,
    /// The last build that succeeded.
    built: Option<Built>,
    /// Why the current files do not build, when they do not.
    problem: Option<DocError>,
    history: History,
    /// The files changed since the last build.
    changed: Changed,
    /// The slides whose applied values the builds since the last [`Session::take_changes`]
    /// changed.
    part_changes: PartChanges,
    /// The slides whose drawing the builds since the last [`Session::take_drawn_changes`]
    /// changed.
    drawn_changes: PartChanges,
    /// Whether the session only views the deck: it takes changes made from outside and
    /// refuses every change of its own.
    viewing: bool,
    #[cfg(not(target_arch = "wasm32"))]
    folder: Option<Folder>,
}

impl Session {
    /// A session over files held in memory, with no folder to write to; built at once.
    pub fn from_files(files: Files, entry: &str, fonts: Option<Arc<AppFonts>>) -> Self {
        Session::with_sources(Sources::from_files(files), entry, fonts)
    }

    fn with_sources(files: Sources, entry: &str, fonts: Option<Arc<AppFonts>>) -> Self {
        let mut session = Session {
            files,
            entry: entry.to_string(),
            fonts,
            memo: Memo::default(),
            built: None,
            problem: None,
            history: History::default(),
            changed: Changed::All,
            part_changes: PartChanges::default(),
            drawn_changes: PartChanges::default(),
            viewing: false,
            #[cfg(not(target_arch = "wasm32"))]
            folder: None,
        };
        session.build();
        session
    }

    /// Opens the deck folder `root`: takes its write lock, watches it, reads its files and
    /// builds them. Refused with the holder named when another session holds the deck. The
    /// files that are not modules, and the builds made from them, are released past
    /// [`ASSET_BUDGET`] as they are read and after every build, and read again from the folder
    /// when they are loaded.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open(root: &Path, fonts: Option<Arc<AppFonts>>) -> Result<Self, SessionError> {
        let lock = WriteLock::acquire(root)?;
        Session::from_folder(root, fonts, Some(lock))
    }

    /// Opens the deck folder `root` to view it: watches it, reads its files and builds them
    /// as [`Session::open`] does, but takes no write lock, so the session that writes the deck
    /// may hold it. Changes made from outside are taken as they are written; every change of
    /// its own is refused with [`SessionError::Viewing`].
    #[cfg(not(target_arch = "wasm32"))]
    pub fn view(root: &Path, fonts: Option<Arc<AppFonts>>) -> Result<Self, SessionError> {
        let mut session = Session::from_folder(root, fonts, None)?;
        session.viewing = true;
        Ok(session)
    }

    /// A session over files held in memory that only views them: every change is refused
    /// with [`SessionError::Viewing`].
    pub fn view_files(files: Files, entry: &str, fonts: Option<Arc<AppFonts>>) -> Self {
        let mut session = Session::from_files(files, entry, fonts);
        session.viewing = true;
        session
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn from_folder(
        root: &Path,
        fonts: Option<Arc<AppFonts>>,
        lock: Option<WriteLock>,
    ) -> Result<Self, SessionError> {
        let watch = FolderWatch::new(root)?;
        let files = Sources::read_folder(root, ASSET_BUDGET).map_err(|error| SessionError::Io {
            path: root.to_path_buf(),
            error,
        })?;
        let mut session = Session::with_sources(files, slideglance_doc::ENTRY, fonts);
        session.folder = Some(Folder {
            root: root.to_path_buf(),
            watch,
            _lock: lock,
        });
        Ok(session)
    }

    /// Whether the session only views its deck ([`Session::view`]).
    pub fn is_viewing(&self) -> bool {
        self.viewing
    }

    /// The deck's files, by deck path.
    pub fn files(&self) -> &Sources {
        &self.files
    }

    /// The app font set the deck is measured in, which its drawing takes too.
    pub fn fonts(&self) -> Option<&Arc<AppFonts>> {
        self.fonts.as_ref()
    }

    /// The last build that succeeded.
    pub fn built(&self) -> Option<&Built> {
        self.built.as_ref()
    }

    /// Why the current files do not build; `None` when the last build is theirs.
    pub fn problem(&self) -> Option<&DocError> {
        self.problem.as_ref()
    }

    /// The work the builds have done, counted per step.
    pub fn work(&self) -> Work {
        self.memo.work()
    }

    /// The transformed modules the fast path holds.
    pub fn held_modules(&self) -> usize {
        self.memo.held()
    }

    /// Sets the bytes of the files that are not modules a deck opened from a folder holds,
    /// with its builds, after building ([`ASSET_BUDGET`] by default), releasing past it now.
    /// A session over files in memory has nothing to read them again from and releases
    /// nothing.
    pub fn set_asset_budget(&mut self, budget: usize) {
        self.files.set_budget(budget);
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    /// Sets the bytes of change text the history may hold ([`HISTORY_LIMIT`] by default).
    ///
    /// [`HISTORY_LIMIT`]: crate::HISTORY_LIMIT
    pub fn set_history_limit(&mut self, limit: usize) {
        self.history.set_limit(limit);
    }

    /// The slides whose applied values changed since the last call, for an
    /// [`AppliedCache`](crate::AppliedCache) to drop.
    pub fn take_changes(&mut self) -> PartChanges {
        std::mem::take(&mut self.part_changes)
    }

    /// The slides whose drawing changed since the last call, for a canvas to draw again:
    /// what [`Session::take_changes`] reports, and the slides whose pictures, charts or
    /// diagrams changed ([`PartChanges::drawn_between`]).
    pub fn take_drawn_changes(&mut self) -> PartChanges {
        std::mem::take(&mut self.drawn_changes)
    }

    /// Builds again with no file changed, after faces the app font set was waiting for
    /// arrived ([`AppFonts::generation`]): the build measures with them, laying out again what
    /// the faces that stood in for them laid out. Every slide is drawn again, since a face
    /// that arrived may draw words its stand-in measured the same.
    pub fn faces_arrived(&mut self) {
        self.build();
        self.drawn_changes.merge(PartChanges::everything());
    }

    /// Applies source patches as one step of the history and builds again.
    pub fn edit(&mut self, patches: &[SourcePatch]) -> Result<(), SessionError> {
        self.writable()?;
        let changes = patches.iter().cloned().map(Change::Patch).collect();
        self.change(changes, Origin::Edit)
    }

    /// Sets a file's bytes, or removes it (`None`), as one step of the history; a text file is
    /// recorded as the smallest patch between its old and new text.
    pub fn set_file(&mut self, path: &str, bytes: Option<Vec<u8>>) -> Result<(), SessionError> {
        self.writable()?;
        let inside = path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
            && !path.contains('\\');
        if !inside {
            return Err(SessionError::BadPath(path.to_string()));
        }
        let old = match self.files.read(path) {
            Ok(old) => Some(old.to_vec()),
            Err(AssetError::Unknown(_)) => None,
            Err(e) => return Err(SessionError::Asset(e)),
        };
        match Change::between(path, old.as_deref(), bytes.as_deref()) {
            Some(change) => self.change(vec![change], Origin::Edit),
            None => Ok(()),
        }
    }

    /// Undoes the latest step. `Ok(false)` when there is none.
    pub fn undo(&mut self) -> Result<bool, SessionError> {
        self.writable()?;
        let Some(touched) = self.history.undo(&mut self.files)? else {
            return Ok(false);
        };
        self.after_change(touched)?;
        Ok(true)
    }

    /// Redoes the latest undone step. `Ok(false)` when there is none.
    pub fn redo(&mut self) -> Result<bool, SessionError> {
        self.writable()?;
        let Some(touched) = self.history.redo(&mut self.files)? else {
            return Ok(false);
        };
        self.after_change(touched)?;
        Ok(true)
    }

    /// Takes changes made to the deck folder from outside: reads each of `paths` again and
    /// records what differs from the files held as one step of the history. Returns whether
    /// anything differed.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn sync(&mut self, paths: &BTreeSet<String>) -> Result<bool, SessionError> {
        let Some(folder) = &self.folder else {
            return Ok(false);
        };
        let mut changes = Vec::new();
        // Files whose released bytes changed on disk: what they held cannot be read again.
        let mut lost = Vec::new();
        for path in paths {
            let file = disk_path(&folder.root, path);
            let now = match std::fs::read(&file) {
                Ok(bytes) => Some(bytes),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                // A folder: its files are reported by their own paths.
                Err(_) if file.is_dir() => continue,
                Err(error) => return Err(SessionError::Io { path: file, error }),
            };
            let held = match self.files.read(path) {
                Ok(held) => Some(held.to_vec()),
                Err(AssetError::Unknown(_)) => None,
                Err(_) => {
                    lost.push((path.clone(), now));
                    continue;
                }
            };
            changes.extend(Change::between(path, held.as_deref(), now.as_deref()));
        }
        if changes.is_empty() && lost.is_empty() {
            return Ok(false);
        }
        let mut touched: BTreeSet<String> = changes.iter().map(|c| c.file().to_string()).collect();
        if !lost.is_empty() {
            // The step cannot be undone, so no step before it can be either.
            self.history.clear();
            for (path, now) in lost {
                match now {
                    Some(bytes) => self.files.replace(&path, bytes),
                    None => self.files.remove_unread(&path),
                }
                touched.insert(path);
            }
        }
        let back = Entry {
            origin: Origin::External,
            changes,
        }
        .apply(&mut self.files)?;
        // A session that only views its deck never undoes, so it keeps no history.
        if !self.viewing {
            self.history.record(back);
        }
        self.mark(touched);
        self.build();
        Ok(true)
    }

    /// Takes the changes the watch reported since the last call, without waiting. A canvas
    /// showing the session calls it every [`DRAIN_INTERVAL`](crate::DRAIN_INTERVAL).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn poll(&mut self) -> Result<bool, SessionError> {
        let report = match &self.folder {
            Some(folder) => folder.watch.drain()?,
            None => return Ok(false),
        };
        self.take_report(report)
    }

    /// Takes the changes the watch reports, waiting up to `timeout` for the first.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn wait_for_changes(&mut self, timeout: Duration) -> Result<bool, SessionError> {
        let report = match &self.folder {
            Some(folder) => folder.watch.wait(timeout)?,
            None => return Ok(false),
        };
        self.take_report(report)
    }

    /// The changed paths the watch holds until the next drain, at most
    /// [`WATCH_CAPACITY`](crate::WATCH_CAPACITY);
    /// `None` for a deck with no folder.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn watch_pending(&self) -> Option<usize> {
        self.folder.as_ref().map(|f| f.watch.pending())
    }

    /// Syncs what a drain reported: its paths, or every file of the deck on disk and held
    /// when more changed than the watch holds.
    #[cfg(not(target_arch = "wasm32"))]
    fn take_report(&mut self, report: Report) -> Result<bool, SessionError> {
        if !report.everything {
            return self.sync(&report.paths);
        }
        let mut paths = match &self.folder {
            Some(folder) => folder.watch.files_on_disk()?,
            None => return Ok(false),
        };
        paths.extend(self.files.paths().into_iter().map(str::to_string));
        self.sync(&paths)
    }

    /// Refuses a change of the session's own when it only views its deck.
    fn writable(&self) -> Result<(), SessionError> {
        match self.viewing {
            true => Err(SessionError::Viewing),
            false => Ok(()),
        }
    }

    /// Applies `changes` as one step of the history, writes them and builds again. When a
    /// change does not apply, the files are left as they were.
    fn change(&mut self, changes: Vec<Change>, origin: Origin) -> Result<(), SessionError> {
        let entry = Entry { origin, changes };
        let back = entry.apply(&mut self.files)?;
        let touched = entry.files();
        if let Err(e) = self.write(&touched) {
            // Put the files held back; a file already written differs from them on disk
            // now, which the watch reports and the session takes as an outside change.
            back.apply(&mut self.files)?;
            return Err(e);
        }
        self.history.record(back);
        self.mark(touched);
        self.build();
        Ok(())
    }

    /// Writes the files an undo or redo changed and builds again.
    fn after_change(&mut self, touched: BTreeSet<String>) -> Result<(), SessionError> {
        let written = self.write(&touched);
        self.mark(touched);
        self.build();
        written
    }

    /// Writes `paths` from the files held into the deck folder, if the deck has one.
    #[cfg(not(target_arch = "wasm32"))]
    fn write(&self, paths: &BTreeSet<String>) -> Result<(), SessionError> {
        let Some(folder) = &self.folder else {
            return Ok(());
        };
        for path in paths {
            let file = disk_path(&folder.root, path);
            let io = |error| SessionError::Io {
                path: file.clone(),
                error,
            };
            match self.files.read(path) {
                Ok(bytes) => {
                    if let Some(dir) = file.parent() {
                        std::fs::create_dir_all(dir).map_err(io)?;
                    }
                    std::fs::write(&file, &*bytes).map_err(io)?;
                }
                Err(AssetError::Unknown(_)) => match std::fs::remove_file(&file) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(io(e)),
                    _ => {}
                },
                Err(e) => return Err(SessionError::Asset(e)),
            }
        }
        Ok(())
    }

    #[cfg(target_arch = "wasm32")]
    fn write(&self, _paths: &BTreeSet<String>) -> Result<(), SessionError> {
        Ok(())
    }

    fn mark(&mut self, touched: BTreeSet<String>) {
        if let Changed::Files(paths) = &mut self.changed {
            paths.extend(touched);
        }
    }

    /// Builds the files through the fast path.
    fn build(&mut self) {
        let changed = std::mem::replace(&mut self.changed, Changed::Files(BTreeSet::new()));
        match self
            .memo
            .build(&self.files, &self.entry, self.fonts.as_ref(), &changed)
        {
            Ok(built) => {
                let (changes, drawn) = match &self.built {
                    Some(old) => {
                        let applied = PartChanges::between(&old.deck, &built.deck);
                        let drawn = PartChanges::drawn_between(&old.deck, &built.deck, &applied);
                        (applied, drawn)
                    }
                    None => (PartChanges::everything(), PartChanges::everything()),
                };
                self.part_changes.merge(changes);
                self.drawn_changes.merge(drawn);
                self.built = Some(built);
                self.problem = None;
            }
            Err(e) => self.problem = Some(e),
        }
        // The build shares the files' store: one release covers the files, the build the memo
        // keeps and the one the session shows.
        self.files.release();
    }
}
