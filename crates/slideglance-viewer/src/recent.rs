//! The recent presentations: the folders and PPTX files opened last, most recent first, as the
//! start page lists them. The viewer and the editor keep one list in the app data folder
//! ([`RecentStore`]), so a presentation opened in either is listed in both.
//!
//! The file is JSON with a schema version ([`RECENT_SCHEMA`]): `{"schema": 1, "entries":
//! [{"path": "/…/quarterly", "kind": "folder", "opened": 1760940000}]}`, `opened` in seconds
//! since the Unix epoch. A file that does not read, or holds another schema, is read as an
//! empty list with the reason ([`RecentReadError`]); the next presentation opened writes the
//! list again in this schema.
//!
//! Bound: [`RECENT_MAX`] entries kept, of which the start page shows the count the settings
//! give ([`RECENT_SHOWN`] at first). Recording a presentation already listed moves it to the
//! front, so opening the same ones again and again never grows the list.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The most entries the list keeps: the largest count the settings offer (5, 10, 20).
pub const RECENT_MAX: usize = 20;

/// How many entries the start page shows until the settings say otherwise.
pub const RECENT_SHOWN: usize = 10;

/// The schema version of the recent list's file.
pub const RECENT_SCHEMA: u32 = 1;

/// The name of the recent list's file in the app data folder.
pub const RECENT_FILE: &str = "recent.json";

/// What a recent entry opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RecentKind {
    /// A presentation folder.
    Folder,
    /// A PPTX file, opened read-only.
    Pptx,
}

/// One presentation opened before.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentEntry {
    /// Where it is: the folder or the file, as it was opened.
    pub path: PathBuf,
    pub kind: RecentKind,
    /// When it was last opened, in seconds since the Unix epoch.
    pub opened: u64,
}

impl RecentEntry {
    /// The name the start page lists the entry by: the folder's name, or the file's name
    /// without its extension.
    #[must_use]
    pub fn name(&self) -> String {
        presentation_name(&self.path, self.kind)
    }
}

/// The name a presentation at `path` is shown by: a folder's name, or a PPTX file's name
/// without its extension.
#[must_use]
pub fn presentation_name(path: &Path, kind: RecentKind) -> String {
    let name = match kind {
        RecentKind::Folder => path.file_name(),
        RecentKind::Pptx => path.file_stem(),
    };
    name.map_or_else(
        || path.to_string_lossy().into_owned(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Why the recent list's file was read as an empty list.
#[derive(Debug)]
pub enum RecentReadError {
    /// The file is not JSON of the list's shape.
    Malformed(serde_json::Error),
    /// The file holds a list of another schema version.
    Schema(u32),
    /// The file could not be read.
    #[cfg(not(target_arch = "wasm32"))]
    Io(std::io::Error),
}

impl std::fmt::Display for RecentReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RecentReadError::Malformed(e) => write!(f, "the recent list does not read: {e}"),
            RecentReadError::Schema(v) => write!(f, "the recent list has schema {v}"),
            #[cfg(not(target_arch = "wasm32"))]
            RecentReadError::Io(e) => write!(f, "the recent list cannot be read: {e}"),
        }
    }
}

impl std::error::Error for RecentReadError {}

#[derive(Serialize, Deserialize)]
struct RecentFile {
    schema: u32,
    entries: Vec<RecentEntry>,
}

#[derive(Deserialize)]
struct SchemaOnly {
    schema: u32,
}

/// The recent presentations, most recent first, at most [`RECENT_MAX`], each path once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecentList {
    entries: Vec<RecentEntry>,
}

impl RecentList {
    /// The list a recent file holds.
    ///
    /// # Errors
    ///
    /// [`RecentReadError::Schema`] for a file of another schema version and
    /// [`RecentReadError::Malformed`] for one that is not the list's JSON.
    pub fn from_json(bytes: &[u8]) -> Result<RecentList, RecentReadError> {
        let schema = serde_json::from_slice::<SchemaOnly>(bytes)
            .map_err(RecentReadError::Malformed)?
            .schema;
        if schema != RECENT_SCHEMA {
            return Err(RecentReadError::Schema(schema));
        }
        let file: RecentFile = serde_json::from_slice(bytes).map_err(RecentReadError::Malformed)?;
        let mut list = RecentList::default();
        // The file lists the most recent first; recording from the oldest keeps that order
        // and drops repeated paths and entries past the bound.
        for entry in file.entries.into_iter().rev() {
            list.record(entry);
        }
        Ok(list)
    }

    /// The list as its file's JSON.
    #[must_use]
    pub fn to_json(&self) -> Vec<u8> {
        let file = RecentFile {
            schema: RECENT_SCHEMA,
            entries: self.entries.clone(),
        };
        // A list of paths, kinds and numbers always serializes.
        serde_json::to_vec_pretty(&file).unwrap_or_default()
    }

    /// The entries, most recent first.
    #[must_use]
    pub fn entries(&self) -> &[RecentEntry] {
        &self.entries
    }

    /// Puts `entry` first, in place of the entry with the same path, and drops the oldest
    /// past [`RECENT_MAX`].
    pub fn record(&mut self, entry: RecentEntry) {
        self.entries.retain(|e| e.path != entry.path);
        self.entries.insert(0, entry);
        self.entries.truncate(RECENT_MAX);
    }

    /// Drops the entry at `path`; whether there was one.
    pub fn remove(&mut self, path: &Path) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.path != path);
        self.entries.len() != before
    }

    /// Drops the entries `exists` says are gone; whether any was.
    pub fn retain_existing(&mut self, exists: impl Fn(&Path) -> bool) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| exists(&e.path));
        self.entries.len() != before
    }
}

/// The recent list's file in the app data folder, shared by the viewer and the editor.
///
/// A change is applied to the list read again from the file, and the file is written whole
/// through a temporary file renamed over it, so an entry the other app recorded meanwhile is
/// kept and a reader never sees half a file.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug)]
pub struct RecentStore {
    file: PathBuf,
}

#[cfg(not(target_arch = "wasm32"))]
impl RecentStore {
    /// The store whose file is `file`.
    #[must_use]
    pub fn new(file: PathBuf) -> Self {
        RecentStore { file }
    }

    /// The store in the app data folder ([`app_data_dir`]), or `None` when the system names
    /// no data folder.
    #[must_use]
    pub fn in_app_data() -> Option<Self> {
        app_data_dir().map(|dir| RecentStore::new(dir.join(RECENT_FILE)))
    }

    /// The file the store reads and writes.
    #[must_use]
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// The list the file holds: empty when there is no file yet, and empty with the reason
    /// when it does not read.
    #[must_use]
    pub fn load(&self) -> (RecentList, Option<RecentReadError>) {
        match std::fs::read(&self.file) {
            Ok(bytes) => match RecentList::from_json(&bytes) {
                Ok(list) => (list, None),
                Err(e) => (RecentList::default(), Some(e)),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (RecentList::default(), None),
            Err(e) => (RecentList::default(), Some(RecentReadError::Io(e))),
        }
    }

    /// Writes `list` as the file's whole content.
    ///
    /// # Errors
    ///
    /// The I/O error that kept the list from being written; the file is left as it was.
    pub fn save(&self, list: &RecentList) -> std::io::Result<()> {
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut temporary = self.file.clone().into_os_string();
        temporary.push(format!(".{}.tmp", std::process::id()));
        let temporary = PathBuf::from(temporary);
        std::fs::write(&temporary, list.to_json())?;
        std::fs::rename(&temporary, &self.file).inspect_err(|_| {
            // The list stays as it was; the temporary copy is ours to remove.
            let _ = std::fs::remove_file(&temporary);
        })
    }
}

/// The app data folder the viewer and the editor share: `SlideGlance` in the system's data
/// folder (`~/Library/Application Support` on macOS, `%APPDATA%` on Windows,
/// `$XDG_DATA_HOME` or `~/.local/share` elsewhere, as `dirs::data_dir` reads them).
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub fn app_data_dir() -> Option<PathBuf> {
    dirs::data_dir().map(|dir| dir.join("SlideGlance"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, opened: u64) -> RecentEntry {
        RecentEntry {
            path: PathBuf::from(path),
            kind: RecentKind::Folder,
            opened,
        }
    }

    #[test]
    fn recording_moves_a_path_to_the_front_and_keeps_it_once() {
        let mut list = RecentList::default();
        list.record(entry("/a", 1));
        list.record(entry("/b", 2));
        list.record(entry("/a", 3));
        let paths: Vec<_> = list.entries().iter().map(|e| e.path.clone()).collect();
        assert_eq!(paths, [PathBuf::from("/a"), PathBuf::from("/b")]);
        assert_eq!(list.entries()[0].opened, 3);
    }

    #[test]
    fn the_same_path_recorded_k_times_stays_one_entry() {
        let mut list = RecentList::default();
        for k in 0..500 {
            list.record(entry("/deck", k));
        }
        assert_eq!(list.entries().len(), 1);
    }

    #[test]
    fn k_distinct_paths_keep_the_newest_within_the_bound() {
        let mut list = RecentList::default();
        for k in 0..500u64 {
            list.record(entry(&format!("/deck-{k}"), k));
            assert!(list.entries().len() <= RECENT_MAX);
        }
        assert_eq!(list.entries().len(), RECENT_MAX);
        assert_eq!(list.entries()[0].path, PathBuf::from("/deck-499"));
        assert_eq!(
            list.entries()[RECENT_MAX - 1].path,
            PathBuf::from(format!("/deck-{}", 500 - RECENT_MAX))
        );
    }

    #[test]
    fn the_list_reads_back_what_it_wrote() {
        let mut list = RecentList::default();
        list.record(entry("/a", 1));
        list.record(RecentEntry {
            path: PathBuf::from("/b.pptx"),
            kind: RecentKind::Pptx,
            opened: 2,
        });
        assert_eq!(RecentList::from_json(&list.to_json()).unwrap(), list);
    }

    #[test]
    fn a_file_past_the_bound_or_with_repeats_reads_within_it() {
        let entries: Vec<String> = (0..30)
            .map(|k| format!(r#"{{"path":"/d{}","kind":"folder","opened":{k}}}"#, k % 25))
            .collect();
        let json = format!(r#"{{"schema":1,"entries":[{}]}}"#, entries.join(","));
        let list = RecentList::from_json(json.as_bytes()).unwrap();
        assert_eq!(list.entries().len(), RECENT_MAX);
        // The first of a repeated path is the most recent one and stands where it stood.
        assert_eq!(list.entries()[0].path, PathBuf::from("/d0"));
        assert_eq!(list.entries()[0].opened, 0);
    }

    #[test]
    fn another_schema_or_broken_json_reads_as_a_reason() {
        let other = br#"{"schema":2,"entries":[]}"#;
        assert!(matches!(
            RecentList::from_json(other),
            Err(RecentReadError::Schema(2))
        ));
        assert!(matches!(
            RecentList::from_json(b"{\"schema\":1,\"entries\":[{\"path\":3}]}"),
            Err(RecentReadError::Malformed(_))
        ));
        assert!(matches!(
            RecentList::from_json(b"not json"),
            Err(RecentReadError::Malformed(_))
        ));
    }

    #[test]
    fn the_name_is_the_folder_or_the_file_without_its_extension() {
        assert_eq!(entry("/x/quarterly", 0).name(), "quarterly");
        let pptx = RecentEntry {
            path: PathBuf::from("/x/Plan 2026.pptx"),
            kind: RecentKind::Pptx,
            opened: 0,
        };
        assert_eq!(pptx.name(), "Plan 2026");
    }

    #[test]
    fn gone_entries_are_dropped() {
        let mut list = RecentList::default();
        list.record(entry("/kept", 1));
        list.record(entry("/gone", 2));
        assert!(list.retain_existing(|p| p == Path::new("/kept")));
        assert_eq!(list.entries().len(), 1);
        assert!(!list.retain_existing(|_| true));
        assert!(list.remove(Path::new("/kept")));
        assert!(!list.remove(Path::new("/kept")));
    }
}
