//! File watching: changes made to a deck's files from outside the session.
//!
//! The watch reports the deck-relative paths of the files that changed under the deck folder,
//! leaving out what `slideglance_doc::read_folder` leaves out (hidden entries but the deck
//! config and the plan file, and `node_modules`). The session reads each reported file again
//! and takes what differs from the sources it holds, so its own writes, reported like any
//! other, change nothing.
//!
//! Bound: between two drains the watch holds each changed path once, at most
//! [`WATCH_CAPACITY`] of them, the most a drain every [`DRAIN_INTERVAL`] is sized for. A burst
//! past it (a checkout, a copy of a whole folder) is held as one mark instead: the next drain
//! reports every file of the deck, on disk and held, so nothing that changed is missed. A drain
//! empties it.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};

use crate::SessionError;

/// How often a canvas showing a session drains its watch ([`crate::Session::poll`]): the
/// cadence [`WATCH_CAPACITY`] is sized for.
pub const DRAIN_INTERVAL: Duration = Duration::from_millis(100);

/// The most changed paths a watch holds between two drains. Past it the watch holds one mark
/// that the next drain answers with every file of the deck.
pub const WATCH_CAPACITY: usize = 1024;

/// What a drain reports.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Report {
    /// The deck paths that changed, when they fitted the watch's bound.
    pub paths: BTreeSet<String>,
    /// More changed than the bound holds: every file of the deck is to be read again.
    pub everything: bool,
}

/// What the watch has seen since the last drain.
#[derive(Default)]
struct Pending {
    paths: BTreeSet<String>,
    overflowed: bool,
    /// The first error the watch reported; later ones add nothing a caller could act on.
    error: Option<notify::Error>,
}

impl Pending {
    fn is_empty(&self) -> bool {
        self.paths.is_empty() && !self.overflowed && self.error.is_none()
    }

    fn take(&mut self, event: notify::Result<Event>, root: &Path) {
        match event {
            Ok(event) => {
                for path in event.paths.iter().filter_map(|p| deck_path(root, p)) {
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

/// The pending changes and the signal a waiting drain sleeps on, shared with the watcher's
/// thread.
#[derive(Default)]
struct Shared {
    pending: Mutex<Pending>,
    changed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Pending> {
        // The lock is held only to add or take paths; a panic there leaves a usable set.
        self.pending.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A watch on a deck folder.
pub struct FolderWatch {
    root: PathBuf,
    shared: Arc<Shared>,
    // Dropping the watcher ends the watch.
    _watcher: RecommendedWatcher,
}

impl FolderWatch {
    /// Watches the deck folder `root` and everything under it.
    pub fn new(root: &Path) -> Result<Self, SessionError> {
        // Events name the real path (`/private/var` for `/var` on macOS).
        let root = root.canonicalize().map_err(|error| SessionError::Io {
            path: root.to_path_buf(),
            error,
        })?;
        let shared = Arc::new(Shared::default());
        let (seen, at) = (Arc::clone(&shared), root.clone());
        let mut watcher = notify::recommended_watcher(move |event| {
            seen.lock().take(event, &at);
            seen.changed.notify_all();
        })
        .map_err(SessionError::Watch)?;
        watcher
            .watch(&root, RecursiveMode::Recursive)
            .map_err(SessionError::Watch)?;
        Ok(FolderWatch {
            root,
            shared,
            _watcher: watcher,
        })
    }

    /// What was reported since the last drain, without waiting.
    pub(crate) fn drain(&self) -> Result<Report, SessionError> {
        let pending = std::mem::take(&mut *self.shared.lock());
        self.report(pending)
    }

    /// What was reported, waiting up to `timeout` for the first report.
    pub(crate) fn wait(&self, timeout: Duration) -> Result<Report, SessionError> {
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
        })
    }

    /// Every file of the deck on disk, by deck path, as `slideglance_doc::read_folder` would
    /// read them, without reading them.
    pub(crate) fn files_on_disk(&self) -> Result<BTreeSet<String>, SessionError> {
        let mut out = BTreeSet::new();
        for kept in HIDDEN_FILES {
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
                let Some(deck) = deck_path(&self.root, &path) else {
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

/// The deck config: a hidden file of a deck, kept by `slideglance_doc::read_folder` and read
/// by the build.
const DECK_CONFIG: &str = slideglance_doc::CONFIG;

/// The plan file: a hidden file of a deck kept by `slideglance_doc::read_folder` and read by
/// the queries.
const DECK_PLAN: &str = slideglance_doc::PLAN;

/// The glossary file: the other hidden file the queries read, kept by
/// `slideglance_doc::read_folder`.
const DECK_GLOSSARY: &str = slideglance_doc::GLOSSARY;

/// The hidden files of a deck that `slideglance_doc::read_folder` keeps.
const HIDDEN_FILES: [&str; 3] = [DECK_CONFIG, DECK_PLAN, DECK_GLOSSARY];

/// The deck path of `path` under `root`, with `/` separators; `None` outside the deck's files.
fn deck_path(root: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    let mut parts = Vec::new();
    for c in relative.components() {
        let Component::Normal(name) = c else {
            return None;
        };
        parts.push(name.to_string_lossy().into_owned());
    }
    let joined = parts.join("/");
    if HIDDEN_FILES.contains(&joined.as_str()) {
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

    #[test]
    fn paths_outside_the_deck_files_are_left_out() {
        let root = Path::new("/d");
        assert_eq!(
            deck_path(root, Path::new("/d/slides/a.tsx")).as_deref(),
            Some("slides/a.tsx")
        );
        assert_eq!(deck_path(root, Path::new("/d/.slideglance/lock")), None);
        assert_eq!(
            deck_path(root, Path::new("/d/.slideglance/config.json")).as_deref(),
            Some(DECK_CONFIG)
        );
        assert_eq!(
            deck_path(root, Path::new("/d/.slideglance/plan.json")).as_deref(),
            Some(DECK_PLAN)
        );
        assert_eq!(
            deck_path(root, Path::new("/d/.slideglance/glossary.json")).as_deref(),
            Some(DECK_GLOSSARY)
        );
        assert_eq!(
            deck_path(root, Path::new("/d/.slideglance/deck.d.ts")),
            None
        );
        assert_eq!(deck_path(root, Path::new("/d/slides/.config.json")), None);
        assert_eq!(deck_path(root, Path::new("/d/node_modules/x.js")), None);
        assert_eq!(deck_path(root, Path::new("/e/a.tsx")), None);
        assert_eq!(deck_path(root, Path::new("/d")), None);
    }
}
