//! File watching: changes made to a document's files from outside the session.
//!
//! The watch reports the document-relative paths of the files that changed under the document
//! folder, leaving out what the product's folder reading leaves out (hidden entries but the ones
//! its [`DocumentFolder`] keeps, and `node_modules`). The session reads each reported file again
//! and takes what differs from the sources it holds, so its own writes, reported like any other,
//! change nothing. A change to the write lock's file is reported apart, as a mark, for a session
//! that views the document to read the holder again.
//!
//! A watch on a package file ([`FolderWatch::file`]) watches the folder holding it and reports the
//! file alone, by its name: a program that saves it writes another file and renames it over the
//! first, which a watch on the file itself would not follow.
//!
//! The watched folder renamed or removed is held as a mark too: no file under it changes, so
//! without it a window that drains only when woken would not learn that the document went. The
//! drain reads where the folder stands; the watch reports nothing once it is gone.
//!
//! Bound: between two drains the watch holds each changed path once, at most [`WATCH_CAPACITY`] of
//! them, the most a drain every [`DRAIN_INTERVAL`] is sized for. A burst past it (a checkout, a
//! copy of a whole folder) is held as one mark instead: the next drain reports every file of the
//! document, on disk and held, so nothing that changed is missed. A drain empties it.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use notify::event::ModifyKind;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use crate::error::SessionError;
use crate::folder::DocumentFolder;

/// How often a canvas showing a session drains its watch (the product session's `poll`): the
/// cadence [`WATCH_CAPACITY`] is sized for.
pub const DRAIN_INTERVAL: Duration = Duration::from_millis(100);

/// The most changed paths a watch holds between two drains. Past it the watch holds one mark
/// that the next drain answers with every file of the document.
pub const WATCH_CAPACITY: usize = 1024;

/// What a drain reports.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// The document paths that changed, when they fitted the watch's bound.
    pub paths: BTreeSet<String>,
    /// More changed than the bound holds: every file of the document is to be read again.
    pub everything: bool,
    /// The write lock's file, or the folder holding it, changed.
    pub lock: bool,
}

/// What a watch reports changes of.
enum Scope {
    /// The files of the document folder it watches, as the product keeps them.
    Deck(DocumentFolder),
    /// The file of this name in the folder it watches.
    File(String),
}

/// What the watch has seen since the last drain.
#[derive(Default)]
struct Pending {
    paths: BTreeSet<String>,
    overflowed: bool,
    lock: bool,
    /// The watched folder itself was renamed or removed.
    place: bool,
    /// The first error the watch reported; later ones add nothing a caller could act on.
    error: Option<notify::Error>,
}

impl Pending {
    fn is_empty(&self) -> bool {
        self.paths.is_empty()
            && !self.overflowed
            && !self.lock
            && !self.place
            && self.error.is_none()
    }

    fn take(&mut self, event: notify::Result<Event>, root: &Path, scope: &Scope) {
        match event {
            Ok(event) => {
                if let Scope::Deck(folder) = scope
                    && event.paths.iter().any(|p| is_lock(root, p, folder))
                {
                    self.lock = true;
                }
                if moves_away(&event.kind) && event.paths.iter().any(|p| p == root) {
                    self.place = true;
                }
                let paths = event.paths.iter().filter_map(|p| match scope {
                    Scope::Deck(folder) => deck_path(root, p, folder),
                    Scope::File(name) => {
                        let named = p.parent() == Some(root)
                            && p.file_name().is_some_and(|n| n.to_string_lossy() == **name);
                        named.then(|| name.clone())
                    }
                });
                for path in paths {
                    if self.overflowed {
                        return;
                    }
                    if self.paths.len() >= WATCH_CAPACITY && !self.paths.contains(&path) {
                        self.paths.clear();
                        self.overflowed = true;
                        return;
                    }
                    self.paths.insert(path);
                }
            }
            Err(e) => {
                self.error.get_or_insert(e);
            }
        }
    }
}

/// What a watch calls on the watcher's thread when it holds a change: a window asks for a
/// frame, so a viewer standing still drains only when there is something to drain.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// The pending changes, the signal a waiting drain sleeps on and the waker, shared with the
/// watcher's thread.
#[derive(Default)]
struct Shared {
    pending: Mutex<Pending>,
    changed: Condvar,
    waker: Mutex<Option<Waker>>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Pending> {
        // The lock is held only to add or take paths; a panic there leaves a usable set.
        self.pending.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn waker(&self) -> Option<Waker> {
        // The lock is held only to set or copy the waker; a panic there leaves it usable.
        self.waker
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// A watch on a document folder.
pub struct FolderWatch {
    root: PathBuf,
    /// What the product keeps in the folder, for a watch on a document folder.
    folder: Option<DocumentFolder>,
    shared: Arc<Shared>,
    // Dropping the watcher ends the watch.
    _watcher: RecommendedWatcher,
}

impl FolderWatch {
    /// Watches the document folder `root` and everything under it, as the product's `folder` keeps
    /// it.
    pub fn new(root: &Path, folder: &DocumentFolder) -> Result<Self, SessionError> {
        FolderWatch::watch(root, Scope::Deck(*folder), RecursiveMode::Recursive)
    }

    /// Watches the file `file` through the folder holding it, reporting the file alone.
    pub fn file(file: &Path) -> Result<Self, SessionError> {
        let unwatchable = || SessionError::Io {
            path: file.to_path_buf(),
            error: std::io::Error::from(std::io::ErrorKind::InvalidInput),
        };
        let name = file.file_name().ok_or_else(unwatchable)?;
        let folder = match file.parent() {
            Some(p) if p.as_os_str().is_empty() => Path::new("."),
            Some(p) => p,
            None => return Err(unwatchable()),
        };
        let scope = Scope::File(name.to_string_lossy().into_owned());
        FolderWatch::watch(folder, scope, RecursiveMode::NonRecursive)
    }

    fn watch(root: &Path, scope: Scope, mode: RecursiveMode) -> Result<Self, SessionError> {
        // Events name the real path (`/private/var` for `/var` on macOS).
        let root = root.canonicalize().map_err(|error| SessionError::Io {
            path: root.to_path_buf(),
            error,
        })?;
        let shared = Arc::new(Shared::default());
        let folder = match &scope {
            Scope::Deck(folder) => Some(*folder),
            Scope::File(_) => None,
        };
        let (seen, at) = (Arc::clone(&shared), root.clone());
        let mut watcher = notify::recommended_watcher(move |event| {
            let holds = {
                let mut pending = seen.lock();
                pending.take(event, &at, &scope);
                !pending.is_empty()
            };
            seen.changed.notify_all();
            if holds && let Some(wake) = seen.waker() {
                wake();
            }
        })
        .map_err(SessionError::Watch)?;
        watcher.watch(&root, mode).map_err(SessionError::Watch)?;
        Ok(FolderWatch {
            root,
            folder,
            shared,
            _watcher: watcher,
        })
    }

    /// What was reported since the last drain, without waiting.
    pub fn drain(&self) -> Result<Report, SessionError> {
        let pending = std::mem::take(&mut *self.shared.lock());
        self.report(pending)
    }

    /// What was reported, waiting up to `timeout` for the first report.
    pub fn wait(&self, timeout: Duration) -> Result<Report, SessionError> {
        let deadline = Instant::now() + timeout;
        let mut pending = self.shared.lock();
        while pending.is_empty() {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            pending = self
                .shared
                .changed
                .wait_timeout(pending, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        let taken = std::mem::take(&mut *pending);
        drop(pending);
        self.report(taken)
    }

    /// Calls `waker` on the watcher's thread whenever the watch takes a change.
    pub fn set_waker(&self, waker: Option<Waker>) {
        *self
            .shared
            .waker
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = waker;
    }

    /// Whether the watch holds anything for the next drain: a changed path, the mark that
    /// stands for every file, a change to the write lock, the watched folder renamed or
    /// removed, or an error.
    pub fn holds(&self) -> bool {
        !self.shared.lock().is_empty()
    }

    /// The changed paths the watch holds now, at most [`WATCH_CAPACITY`]; 0 once it holds the
    /// mark that stands for every file.
    pub fn pending(&self) -> usize {
        self.shared.lock().paths.len()
    }

    fn report(&self, pending: Pending) -> Result<Report, SessionError> {
        if let Some(e) = pending.error {
            return Err(SessionError::Watch(e));
        }
        Ok(Report {
            paths: pending.paths,
            everything: pending.overflowed,
            lock: pending.lock,
        })
    }

    /// Every file of the document on disk, by document path, as the product's folder reading would
    /// read them, without reading them; none for a watch on one file.
    pub fn files_on_disk(&self) -> Result<BTreeSet<String>, SessionError> {
        let mut out = BTreeSet::new();
        let Some(folder) = self.folder else {
            return Ok(out);
        };
        for kept in folder.kept {
            if self.root.join(kept).is_file() {
                out.insert(kept.to_string());
            }
        }
        let mut dirs = vec![self.root.clone()];
        while let Some(dir) = dirs.pop() {
            let io = |error| SessionError::Io {
                path: dir.clone(),
                error,
            };
            for entry in std::fs::read_dir(&dir).map_err(io)? {
                let entry = entry.map_err(io)?;
                let path = entry.path();
                let Some(deck) = deck_path(&self.root, &path, &folder) else {
                    continue;
                };
                if entry.file_type().map_err(io)?.is_dir() {
                    dirs.push(path);
                } else {
                    out.insert(deck);
                }
            }
        }
        Ok(out)
    }
}

/// Whether an event of `kind` naming the watched folder can mean it is no longer there: a
/// rename of it, or its removal.
fn moves_away(kind: &EventKind) -> bool {
    matches!(
        kind,
        EventKind::Modify(ModifyKind::Name(_)) | EventKind::Remove(_)
    )
}

/// Whether `path` is the write lock's file under `root`, or the folder holding it.
fn is_lock(root: &Path, path: &Path, folder: &DocumentFolder) -> bool {
    let lock_file = folder.lock_file();
    let lock = Path::new(&lock_file);
    path.strip_prefix(root)
        .is_ok_and(|p| p == lock || Some(p) == lock.parent())
}

/// The document path of `path` under `root`, with `/` separators; `None` outside the document's
/// files.
fn deck_path(root: &Path, path: &Path, folder: &DocumentFolder) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    let mut parts = Vec::new();
    for c in relative.components() {
        let Component::Normal(name) = c else {
            return None;
        };
        parts.push(name.to_string_lossy().into_owned());
    }
    let joined = parts.join("/");
    if folder.kept.contains(&joined.as_str()) {
        return Some(joined);
    }
    let outside = parts
        .iter()
        .any(|name| name.starts_with('.') || name == "node_modules");
    (!parts.is_empty() && !outside).then_some(joined)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The folder the tests read: its document folder and the hidden files it keeps.
    const FOLDER: DocumentFolder = DocumentFolder {
        document_dir: ".document",
        kept: &[".document/config.json", ".document/plan.json"],
        storage_prefix: "document",
    };

    #[test]
    fn paths_outside_the_deck_files_are_left_out() {
        let root = Path::new("/d");
        assert_eq!(
            deck_path(root, Path::new("/d/slides/a.tsx"), &FOLDER).as_deref(),
            Some("slides/a.tsx")
        );
        assert_eq!(
            deck_path(root, Path::new("/d/.document/lock"), &FOLDER),
            None
        );
        assert_eq!(
            deck_path(root, Path::new("/d/.document/config.json"), &FOLDER).as_deref(),
            Some(".document/config.json")
        );
        assert_eq!(
            deck_path(root, Path::new("/d/.document/plan.json"), &FOLDER).as_deref(),
            Some(".document/plan.json")
        );
        assert_eq!(
            deck_path(root, Path::new("/d/.document/glossary.json"), &FOLDER),
            None
        );
        assert_eq!(
            deck_path(root, Path::new("/d/.document/deck.d.ts"), &FOLDER),
            None
        );
        assert_eq!(
            deck_path(root, Path::new("/d/slides/.config.json"), &FOLDER),
            None
        );
        assert_eq!(
            deck_path(root, Path::new("/d/node_modules/x.js"), &FOLDER),
            None
        );
        assert_eq!(deck_path(root, Path::new("/e/a.tsx"), &FOLDER), None);
        assert_eq!(deck_path(root, Path::new("/d"), &FOLDER), None);
    }

    #[test]
    fn the_lock_file_and_its_folder_are_marked_apart() {
        let root = Path::new("/d");
        assert!(is_lock(root, Path::new("/d/.document/lock"), &FOLDER));
        assert!(is_lock(root, Path::new("/d/.document"), &FOLDER));
        assert!(!is_lock(
            root,
            Path::new("/d/.document/config.json"),
            &FOLDER
        ));
        assert!(!is_lock(root, Path::new("/e/.document/lock"), &FOLDER));
        let mut pending = Pending::default();
        let event = Event::new(notify::EventKind::Any).add_path("/d/.document/lock".into());
        pending.take(Ok(event), root, &Scope::Deck(FOLDER));
        assert!(pending.lock && pending.paths.is_empty());
    }

    #[test]
    fn the_watched_folder_renamed_or_removed_is_marked() {
        use notify::event::{CreateKind, MetadataKind, RemoveKind, RenameMode};
        let root = Path::new("/d");
        for kind in [
            EventKind::Create(CreateKind::Folder),
            EventKind::Modify(ModifyKind::Metadata(MetadataKind::Extended)),
        ] {
            let mut pending = Pending::default();
            pending.take(
                Ok(Event::new(kind).add_path("/d".into())),
                root,
                &Scope::Deck(FOLDER),
            );
            assert!(pending.is_empty(), "{kind:?} leaves the folder where it is");
        }
        for kind in [
            EventKind::Modify(ModifyKind::Name(RenameMode::Any)),
            EventKind::Remove(RemoveKind::Folder),
        ] {
            let mut pending = Pending::default();
            pending.take(
                Ok(Event::new(kind).add_path("/d".into())),
                root,
                &Scope::Deck(FOLDER),
            );
            assert!(pending.place && pending.paths.is_empty(), "{kind:?}");
            let mut pending = Pending::default();
            let other = Event::new(kind).add_path("/d/slides".into());
            pending.take(Ok(other), root, &Scope::Deck(FOLDER));
            assert!(!pending.place, "{kind:?} of a folder under it");
        }
    }

    #[test]
    fn a_file_watch_reports_its_file_alone() {
        let root = Path::new("/d");
        let scope = Scope::File("talk.pptx".into());
        let mut pending = Pending::default();
        for other in ["/d/other.pptx", "/d/sub/talk.pptx", "/d/.document/lock"] {
            let event = Event::new(notify::EventKind::Any).add_path(other.into());
            pending.take(Ok(event), root, &scope);
        }
        assert!(pending.is_empty());
        let event = Event::new(notify::EventKind::Any).add_path("/d/talk.pptx".into());
        pending.take(Ok(event), root, &scope);
        assert_eq!(pending.paths, BTreeSet::from(["talk.pptx".to_string()]));
    }
}
