//! File watching: changes made to a deck's files from outside the session.
//!
//! The watch reports the deck-relative paths of the files that changed under the deck folder,
//! leaving out what `slideglance_doc::read_folder` leaves out (hidden entries but the deck
//! config and the plan file, and `node_modules`). The session reads each reported file again
//! and takes what differs from the sources it holds, so its own writes, reported like any
//! other, change nothing.
//!
//! Bound: the events queue between two drains; a drain empties it.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;

use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};

use crate::SessionError;

/// A watch on a deck folder.
pub struct FolderWatch {
    root: PathBuf,
    events: Receiver<notify::Result<Event>>,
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
        let (tx, events) = channel();
        let mut watcher = notify::recommended_watcher(move |event| {
            // The receiver is gone only once the watch is dropped.
            let _ = tx.send(event);
        })
        .map_err(SessionError::Watch)?;
        watcher
            .watch(&root, RecursiveMode::Recursive)
            .map_err(SessionError::Watch)?;
        Ok(FolderWatch {
            root,
            events,
            _watcher: watcher,
        })
    }

    /// The deck paths reported since the last drain, without waiting.
    pub fn drain(&self) -> Result<BTreeSet<String>, SessionError> {
        let mut paths = BTreeSet::new();
        while let Ok(event) = self.events.try_recv() {
            self.take(event, &mut paths)?;
        }
        Ok(paths)
    }

    /// The deck paths reported, waiting up to `timeout` for the first report.
    pub fn wait(&self, timeout: Duration) -> Result<BTreeSet<String>, SessionError> {
        let mut paths = BTreeSet::new();
        match self.events.recv_timeout(timeout) {
            Ok(event) => self.take(event, &mut paths)?,
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return Ok(paths),
        }
        paths.extend(self.drain()?);
        Ok(paths)
    }

    fn take(
        &self,
        event: notify::Result<Event>,
        paths: &mut BTreeSet<String>,
    ) -> Result<(), SessionError> {
        let event = event.map_err(SessionError::Watch)?;
        paths.extend(event.paths.iter().filter_map(|p| deck_path(&self.root, p)));
        Ok(())
    }
}

/// The deck config: a hidden file of a deck, kept by `slideglance_doc::read_folder` and read
/// by the build.
const DECK_CONFIG: &str = slideglance_doc::CONFIG;

/// The plan file: the other hidden file of a deck, kept by `slideglance_doc::read_folder` and
/// read by the queries (`slideglance_doc::PLAN`).
const DECK_PLAN: &str = ".slideglance/plan.json";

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
    if joined == DECK_CONFIG || joined == DECK_PLAN {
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
            deck_path(root, Path::new("/d/.slideglance/deck.d.ts")),
            None
        );
        assert_eq!(deck_path(root, Path::new("/d/slides/.config.json")), None);
        assert_eq!(deck_path(root, Path::new("/d/node_modules/x.js")), None);
        assert_eq!(deck_path(root, Path::new("/e/a.tsx")), None);
        assert_eq!(deck_path(root, Path::new("/d")), None);
    }
}
