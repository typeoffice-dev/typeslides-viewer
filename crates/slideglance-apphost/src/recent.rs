//! The recent presentations: the folders and PPTX files opened last, most recent first, as the
//! start page lists them. The viewer and the editor keep one list in the app data folder (a
//! [`Document`] of [`AppData`]), so a presentation opened in either is listed in both. Each
//! app changes the list through [`change`], which reads the stored list again first.
//!
//! The file is JSON with a schema version ([`RECENT_SCHEMA`]): `{"schema": 1, "entries":
//! [{"path": "/…/quarterly", "kind": "folder", "opened": 1760940000}]}`, `opened` in seconds
//! since the Unix epoch. A file that does not read, or holds an older schema, is read as an
//! empty list with the reason; the next presentation opened writes the list again in this
//! schema. A file of a newer schema, which a newer app wrote, is read as an empty list too but
//! is never written: the presentations this window opens are not added to it.
//!
//! Bound: [`RECENT_MAX`] entries kept, of which the start page shows the count the settings
//! give ([`RECENT_SHOWN`] at first). Recording a presentation already listed moves it to the
//! front, so opening the same ones again and again never grows the list.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::app_data::{AppData, AppDataError, Document, Fallback, Loaded};
use crate::names::shown;

#[cfg(not(target_arch = "wasm32"))]
mod rows;
#[cfg(not(target_arch = "wasm32"))]
pub use rows::{RecentRow, local_civil, local_date_time, location, rows};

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
    /// A PPTX file.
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
    name.map_or_else(|| shown(path.as_os_str()), shown)
}

/// The recent presentations, most recent first, at most [`RECENT_MAX`], each path once.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentList {
    entries: Vec<RecentEntry>,
}

impl RecentList {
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

impl Document for RecentList {
    const NAME: &'static str = RECENT_FILE;
    const SCHEMA: u32 = RECENT_SCHEMA;

    /// Keeps the most recent entry of each path, then the newest [`RECENT_MAX`].
    fn bound(&mut self) {
        let mut seen = BTreeSet::new();
        self.entries.retain(|e| seen.insert(e.path.clone()));
        self.entries.truncate(RECENT_MAX);
    }
}

/// How a change to the recent list ended ([`change`]).
#[derive(Debug)]
pub enum RecentChange {
    /// The change was applied. `list` is the list the window holds from now on, and `saved`
    /// the app data's answer to storing it: `None` without app data, and a refusal when the
    /// list could not be stored, which the window keeps for itself and tells.
    Applied {
        list: RecentList,
        saved: Option<Result<(), AppDataError>>,
    },
    /// A newer app wrote the stored list: it is left as it is, nothing was applied, and the
    /// window holds an empty list and tells why.
    Newer(Fallback),
}

/// Applies `change` to the recent list `data` holds now, which the other app may have written
/// since this window read it, and stores the result; to `held`, the list the window holds,
/// when there is no app data or its copy does not read. A list a newer app wrote is never
/// overwritten ([`RecentChange::Newer`]).
pub fn change(
    data: Option<&AppData>,
    held: &RecentList,
    change: impl FnOnce(&mut RecentList),
) -> RecentChange {
    let stored = data.map(AppData::load::<RecentList>);
    let stored = match stored {
        Some(Loaded {
            fallback: Some(fallback @ Fallback::Newer { .. }),
            ..
        }) => return RecentChange::Newer(fallback),
        stored => stored.filter(|loaded| loaded.fallback.is_none()),
    };
    let mut list = match stored {
        Some(loaded) => loaded.value,
        None => held.clone(),
    };
    change(&mut list);
    let saved = data.map(|data| data.save(&list));
    RecentChange::Applied { list, saved }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::*;

    fn entry(path: &str, opened: u64) -> RecentEntry {
        RecentEntry {
            path: PathBuf::from(path),
            kind: RecentKind::Folder,
            opened,
        }
    }

    #[test]
    fn a_decomposed_name_is_shown_composed() {
        // 「매출」 as macOS file systems hand it out: its jamo, one after another.
        let decomposed = "\u{1106}\u{1162}\u{110e}\u{116e}\u{11af}";
        let path = PathBuf::from(format!("/tmp/{decomposed}.pptx"));
        assert_eq!(presentation_name(&path, RecentKind::Pptx), "매출");
        assert_eq!(
            shown(OsStr::new(&format!("{decomposed}.xlsx"))),
            "매출.xlsx"
        );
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
    fn a_list_past_the_bound_or_with_repeats_is_bound_to_it() {
        let entries: Vec<String> = (0..30)
            .map(|k| format!(r#"{{"path":"/d{}","kind":"folder","opened":{k}}}"#, k % 25))
            .collect();
        let json = format!(r#"{{"entries":[{}]}}"#, entries.join(","));
        let mut list: RecentList = serde_json::from_str(&json).unwrap();
        list.bound();
        assert_eq!(list.entries().len(), RECENT_MAX);
        // The first of a repeated path is the most recent one and stands where it stood.
        assert_eq!(list.entries()[0].path, PathBuf::from("/d0"));
        assert_eq!(list.entries()[0].opened, 0);
        assert_eq!(list.entries()[1].path, PathBuf::from("/d1"));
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

    #[cfg(not(target_arch = "wasm32"))]
    fn scratch(name: &str) -> AppData {
        let dir =
            std::env::temp_dir().join(format!("slideglance-recent-{name}-{}", std::process::id()));
        if dir.exists() {
            std::fs::remove_dir_all(&dir).unwrap();
        }
        AppData::new(dir)
    }

    /// A change is applied to the list stored now, not to the one the window read earlier: an
    /// entry the other app recorded meanwhile is kept.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_change_is_applied_to_the_list_the_other_app_stored_meanwhile() {
        let data = scratch("meanwhile");
        let held = RecentList::default();
        let mut other = RecentList::default();
        other.record(entry("/theirs", 1));
        data.save(&other).unwrap();
        let RecentChange::Applied { list, saved } =
            change(Some(&data), &held, |list| list.record(entry("/ours", 2)))
        else {
            panic!("the change was not applied");
        };
        assert!(matches!(saved, Some(Ok(()))));
        let paths: Vec<_> = list.entries().iter().map(|e| e.path.clone()).collect();
        assert_eq!(paths, [PathBuf::from("/ours"), PathBuf::from("/theirs")]);
        assert_eq!(data.load::<RecentList>().value, list);
        std::fs::remove_dir_all(data.dir()).unwrap();
    }

    /// A list a newer app wrote stays byte for byte, and the change is not applied; a list
    /// that does not read, or an older one, is written again from the list the window holds.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_change_never_overwrites_a_newer_apps_list_and_replaces_one_that_does_not_read() {
        let data = scratch("newer");
        std::fs::create_dir_all(data.dir()).unwrap();
        let file = data.dir().join(RECENT_FILE);
        let mut held = RecentList::default();
        held.record(entry("/held", 1));
        let newer = br#"{"schema": 2, "entries": [], "pinned": ["/x"]}"#;
        std::fs::write(&file, newer).unwrap();
        let mut applied = false;
        let ended = change(Some(&data), &held, |_| applied = true);
        assert!(matches!(
            ended,
            RecentChange::Newer(Fallback::Newer { found: 2 })
        ));
        assert!(!applied);
        assert_eq!(std::fs::read(&file).unwrap(), newer);
        for replaced in [&br#"{"schema": 0, "entries": []}"#[..], b"{ broken"] {
            std::fs::write(&file, replaced).unwrap();
            let RecentChange::Applied { list, saved } =
                change(Some(&data), &held, |list| list.record(entry("/new", 2)))
            else {
                panic!("the change was not applied");
            };
            assert!(matches!(saved, Some(Ok(()))));
            assert_eq!(list.entries().len(), 2);
            assert_eq!(data.load::<RecentList>().value, list);
        }
        std::fs::remove_dir_all(data.dir()).unwrap();
    }

    /// Without app data the change is applied to the list held and nothing is stored; a list
    /// that cannot be stored is still the window's.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_change_without_app_data_or_one_that_cannot_be_stored_keeps_the_list_for_the_window() {
        let mut held = RecentList::default();
        held.record(entry("/held", 1));
        let RecentChange::Applied { list, saved } =
            change(None, &held, |list| list.record(entry("/new", 2)))
        else {
            panic!("the change was not applied");
        };
        assert!(saved.is_none());
        assert_eq!(list.entries().len(), 2);
        let data = scratch("unstored");
        std::fs::create_dir_all(data.dir().join(RECENT_FILE).join("in-the-way")).unwrap();
        let RecentChange::Applied { list, saved } =
            change(Some(&data), &held, |list| list.record(entry("/new", 2)))
        else {
            panic!("the change was not applied");
        };
        assert!(matches!(saved, Some(Err(AppDataError::Io(_)))));
        assert_eq!(list.entries().len(), 2);
        std::fs::remove_dir_all(data.dir()).unwrap();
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
