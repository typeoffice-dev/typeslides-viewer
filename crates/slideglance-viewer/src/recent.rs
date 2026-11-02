//! The recent presentations: the folders and PPTX files opened last, most recent first, as the
//! start page lists them. The viewer and the editor keep one list in the app data folder (a
//! [`Document`] of [`crate::app_data::AppData`]), so a presentation opened in either is listed
//! in both.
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
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use slideglance_l10n::Message;
use unicode_normalization::UnicodeNormalization;

use crate::app_data::{Document, Fallback, Notified};
use crate::keys;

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

/// The extension a PDF file name ends in.
pub const PDF_EXTENSION: &str = ".pdf";

/// The extension a PPTX file name ends in.
pub const PPTX_EXTENSION: &str = ".pptx";

/// The most characters of a presentation's name a file name keeps.
const FILE_STEM_LIMIT: usize = 120;

/// `name` as the start of a file name: each character a file name cannot hold on a common file
/// system (a path separator, a reserved character, a control character) becomes `_`, the dots
/// and spaces around it are dropped, and it is cut to [`FILE_STEM_LIMIT`] characters; `deck` when
/// nothing is left. A name the person typed or a host gave can hold a path, and a download or a
/// save must not write elsewhere than the folder it was asked for.
#[must_use]
pub fn file_stem(name: &str) -> String {
    let replaced: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .take(FILE_STEM_LIMIT)
        .collect();
    let kept = replaced.trim_matches(|c: char| c == '.' || c.is_whitespace());
    match kept.is_empty() {
        true => "deck".to_string(),
        false => kept.to_string(),
    }
}

/// The name a PDF exported from the presentation named `presentation` takes: the
/// presentation's name ([`file_stem`]) and [`PDF_EXTENSION`], on the desktop and in the browser
/// alike.
#[must_use]
pub fn pdf_file_name(presentation: &str) -> String {
    format!("{}{PDF_EXTENSION}", file_stem(presentation))
}

/// The name the PPTX package of the presentation named `presentation` takes: the presentation's
/// name ([`file_stem`]) and [`PPTX_EXTENSION`].
#[must_use]
pub fn pptx_file_name(presentation: &str) -> String {
    format!("{}{PPTX_EXTENSION}", file_stem(presentation))
}

/// `name` as the screen shows it: composed (NFC). macOS hands file names over decomposed
/// (NFD), which would draw Hangul as separate jamo; the path itself is kept as given for
/// reading the files.
#[must_use]
pub fn shown_name(name: &str) -> String {
    name.nfc().collect()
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

/// A file or folder name as the screen shows it, through [`shown_name`], so a name reads,
/// compares and is found as typed.
#[must_use]
pub fn shown(name: &OsStr) -> String {
    shown_name(&name.to_string_lossy())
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

impl Notified for RecentList {
    fn fallback_message(fallback: &Fallback) -> Message {
        match fallback {
            // 「뷰어 · 새 버전의 최근 목록」: kept as it is.
            Fallback::Newer { .. } => Message::from(keys::VIEWER_RECENT_NEWER),
            // 「뷰어 · 최근 목록을 읽을 수 없음」: written again on the next open.
            Fallback::Damaged(_) | Fallback::Older { .. } | Fallback::Unreadable(_) => {
                Message::from(keys::VIEWER_RECENT_UNREAD)
            }
        }
    }

    fn unsaved_message() -> Message {
        Message::from(keys::VIEWER_RECENT_UNSAVED)
    }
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

#[cfg(test)]
mod file_name_tests {
    use super::*;

    #[test]
    fn a_file_name_keeps_a_name_and_drops_what_a_path_would_need() {
        assert_eq!(pdf_file_name("분기 보고"), "분기 보고.pdf");
        assert_eq!(pptx_file_name("Q3 report"), "Q3 report.pptx");
        for (name, stem) in [
            ("a/b", "a_b"),
            ("..\\..\\x", "_.._x"),
            ("../..", "_"),
            ("  .hidden. ", "hidden"),
            ("a:b*c?d\"e<f>g|h", "a_b_c_d_e_f_g_h"),
            ("tab\there", "tab_here"),
            ("", "deck"),
            ("...", "deck"),
        ] {
            assert_eq!(file_stem(name), stem, "{name:?}");
        }
        assert_eq!(
            file_stem(&"가".repeat(500)).chars().count(),
            FILE_STEM_LIMIT
        );
    }
}
