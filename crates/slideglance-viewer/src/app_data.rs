//! The app data the viewer and the editor keep: the recent list, and the settings and window
//! places the apps keep beside it. It is the one place either app reads or writes them.
//!
//! On the desktop the app data is a folder ([`APP_DATA_FOLDER`] in the system's data folder)
//! the two apps share; in the browser it is the page's local storage, each document under the
//! key `SlideGlance/<name>`. Both hold the same documents ([`Document`]): JSON with the
//! document's schema version beside its fields, `{"schema": 1, …}`.
//!
//! A document is read whole ([`AppData::load`]) and kept within its bounds
//! ([`Document::bound`]). One that does not read, holds an older schema version or cannot be
//! read is answered with its defaults and the reason ([`Fallback`]), which the window shows on
//! an information bar for a [`Notified`] document ([`crate::Viewer::data_loaded`]); the stored copy is left as it was until
//! the document is saved again. A copy a newer app wrote ([`Fallback::Newer`]) is answered with
//! the defaults too and is never overwritten: [`AppData::save`] refuses it
//! ([`AppDataError::Newer`]), so the newer app finds its copy as it left it. A document is
//! written whole: on the desktop through a temporary file renamed over the file, so a reader in
//! the other app never sees half a file and a failed write leaves the file as it was.

#[cfg(not(target_arch = "wasm32"))]
use std::io;
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use slideglance_l10n::Message;

use crate::Viewer;
#[cfg(not(target_arch = "wasm32"))]
use crate::font_fetch::FontOrigin;

/// The name of the app data folder in the system's data folder, and the prefix of the
/// browser's storage keys.
pub const APP_DATA_FOLDER: &str = "SlideGlance";

/// A document the app data holds.
pub trait Document: Serialize + DeserializeOwned + Default + Clone {
    /// Its file name in the app data folder, and its key in the browser's storage.
    const NAME: &'static str;
    /// The schema version this build reads and writes.
    const SCHEMA: u32;

    /// Keeps the document within its bounds. Applied to what is read and to what is saved.
    fn bound(&mut self);
}

/// A document whose fallbacks and failed saves the window tells on a bar
/// ([`crate::Viewer::data_loaded`], [`crate::Viewer::data_saved`]). A document that implements
/// [`Document`] alone (the window places) is read and saved through [`AppData`] directly and
/// falls back without a word.
pub trait Notified: Document {
    /// The sentence of the information bar that tells the document was read as its defaults
    /// for `fallback`.
    fn fallback_message(fallback: &Fallback) -> Message;

    /// The sentence of the warning bar that tells the document could not be saved.
    fn unsaved_message() -> Message;
}

/// Why a document was answered with its defaults.
#[derive(Debug)]
pub enum Fallback {
    /// The stored copy is not the document's JSON.
    Damaged(serde_json::Error),
    /// The stored copy holds an older schema version than this build's; saving the document
    /// writes it again in this build's.
    Older { found: u32 },
    /// The stored copy holds a newer schema version than this build's, written by a newer app;
    /// it is kept as it is ([`AppDataError::Newer`]).
    Newer { found: u32 },
    /// The stored copy could not be read.
    Unreadable(AppDataError),
}

impl std::fmt::Display for Fallback {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fallback::Damaged(e) => write!(f, "the document does not read: {e}"),
            Fallback::Older { found } => write!(f, "the document has the older schema {found}"),
            Fallback::Newer { found } => write!(f, "the document has the newer schema {found}"),
            Fallback::Unreadable(e) => write!(f, "the document cannot be read: {e}"),
        }
    }
}

/// A document read from the app data: its value, and why it is its defaults when it is.
#[derive(Debug)]
pub struct Loaded<D> {
    pub value: D,
    pub fallback: Option<Fallback>,
}

/// Why the app data could not be read or written.
#[derive(Debug)]
pub enum AppDataError {
    /// The file system refused (desktop).
    #[cfg(not(target_arch = "wasm32"))]
    Io(io::Error),
    /// The browser's storage refused, with what it said (web).
    #[cfg(target_arch = "wasm32")]
    Storage(String),
    /// The stored copy is not UTF-8 text.
    NotText,
    /// The document did not serialize to JSON.
    Encode(serde_json::Error),
    /// The stored copy holds a newer schema version, which a save never overwrites.
    Newer { found: u32 },
}

impl std::fmt::Display for AppDataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            AppDataError::Io(e) => write!(f, "{e}"),
            #[cfg(target_arch = "wasm32")]
            AppDataError::Storage(e) => write!(f, "the browser's storage refused: {e}"),
            AppDataError::NotText => write!(f, "the stored copy is not text"),
            AppDataError::Encode(e) => write!(f, "the document does not serialize: {e}"),
            AppDataError::Newer { found } => {
                write!(
                    f,
                    "the stored copy has the newer schema {found}, kept as it is"
                )
            }
        }
    }
}

impl std::error::Error for AppDataError {}

/// The app data: a folder on the desktop, the page's local storage in the browser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppData {
    #[cfg(not(target_arch = "wasm32"))]
    dir: PathBuf,
}

#[derive(Serialize)]
struct Stored<'a, D> {
    schema: u32,
    #[serde(flatten)]
    document: &'a D,
}

#[derive(Deserialize)]
struct SchemaOnly {
    schema: u32,
}

impl AppData {
    /// The document `D` as stored, within its bounds; its defaults when nothing is stored yet,
    /// and its defaults with the reason when the stored copy does not read.
    #[must_use]
    pub fn load<D: Document>(&self) -> Loaded<D> {
        let (value, fallback) = match self.read(D::NAME) {
            Ok(None) => (D::default(), None),
            Ok(Some(text)) => match parse::<D>(&text) {
                Ok(value) => (value, None),
                Err(fallback) => (D::default(), Some(fallback)),
            },
            Err(e) => (D::default(), Some(Fallback::Unreadable(e))),
        };
        let mut value = value;
        value.bound();
        Loaded { value, fallback }
    }

    /// Stores `document`, within its bounds, in place of the stored copy, unless that copy
    /// holds a newer schema version.
    ///
    /// # Errors
    ///
    /// [`AppDataError::Newer`] when the stored copy is a newer app's, and what else kept the
    /// document from being stored; the stored copy is left as it was.
    pub fn save<D: Document>(&self, document: &D) -> Result<(), AppDataError> {
        // A copy that does not read is replaced; only a newer app's readable copy is kept.
        if let Ok(Some(text)) = self.read(D::NAME)
            && let Ok(stored) = serde_json::from_str::<SchemaOnly>(&text)
            && stored.schema > D::SCHEMA
        {
            return Err(AppDataError::Newer {
                found: stored.schema,
            });
        }
        let mut document = document.clone();
        document.bound();
        let stored = Stored {
            schema: D::SCHEMA,
            document: &document,
        };
        let text = serde_json::to_string_pretty(&stored).map_err(AppDataError::Encode)?;
        self.write(D::NAME, &text)
    }
}

/// The document `text` holds, or why it holds none of this build's.
fn parse<D: Document>(text: &str) -> Result<D, Fallback> {
    let found = serde_json::from_str::<SchemaOnly>(text)
        .map_err(Fallback::Damaged)?
        .schema;
    if found < D::SCHEMA {
        return Err(Fallback::Older { found });
    }
    if found > D::SCHEMA {
        return Err(Fallback::Newer { found });
    }
    serde_json::from_str(text).map_err(Fallback::Damaged)
}

#[cfg(not(target_arch = "wasm32"))]
impl AppData {
    /// The app data folder at `dir`.
    #[must_use]
    pub fn new(dir: PathBuf) -> Self {
        AppData { dir }
    }

    /// The app data of this system: [`APP_DATA_FOLDER`] in the system's data folder
    /// (`~/Library/Application Support` on macOS, `%APPDATA%` on Windows, `$XDG_DATA_HOME` or
    /// `~/.local/share` elsewhere, as `dirs::data_dir` reads them); `None` when the system
    /// names no data folder.
    #[must_use]
    pub fn system() -> Option<Self> {
        dirs::data_dir().map(|dir| AppData::new(dir.join(APP_DATA_FOLDER)))
    }

    /// The folder.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn read(&self, name: &str) -> Result<Option<String>, AppDataError> {
        match std::fs::read(self.dir.join(name)) {
            Ok(bytes) => String::from_utf8(bytes)
                .map(Some)
                .map_err(|_| AppDataError::NotText),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(AppDataError::Io(e)),
        }
    }

    fn write(&self, name: &str, text: &str) -> Result<(), AppDataError> {
        std::fs::create_dir_all(&self.dir).map_err(AppDataError::Io)?;
        let file = self.dir.join(name);
        let temporary = self.dir.join(format!(".{name}.{}.tmp", std::process::id()));
        std::fs::write(&temporary, text).map_err(|e| {
            // A write cut short leaves part of the copy; it is ours to remove.
            let _ = std::fs::remove_file(&temporary);
            AppDataError::Io(e)
        })?;
        std::fs::rename(&temporary, &file).map_err(|e| {
            // The file stays as it was; the temporary copy is ours to remove.
            let _ = std::fs::remove_file(&temporary);
            AppDataError::Io(e)
        })
    }
}

#[cfg(target_arch = "wasm32")]
impl AppData {
    /// The app data of this page: its local storage, or `None` when the browser gives the page
    /// none (storage turned off for the site).
    #[must_use]
    pub fn system() -> Option<Self> {
        storage().ok().map(|_| AppData {})
    }

    fn read(&self, name: &str) -> Result<Option<String>, AppDataError> {
        storage()?
            .get_item(&key(name))
            .map_err(|e| AppDataError::Storage(format!("{e:?}")))
    }

    fn write(&self, name: &str, text: &str) -> Result<(), AppDataError> {
        storage()?
            .set_item(&key(name), text)
            .map_err(|e| AppDataError::Storage(format!("{e:?}")))
    }
}

/// The page's local storage.
#[cfg(target_arch = "wasm32")]
fn storage() -> Result<web_sys::Storage, AppDataError> {
    let window = web_sys::window().ok_or_else(|| AppDataError::Storage("no window".into()))?;
    window
        .local_storage()
        .map_err(|e| AppDataError::Storage(format!("{e:?}")))?
        .ok_or_else(|| AppDataError::Storage("no local storage".into()))
}

/// The storage key of the document `name`.
#[cfg(target_arch = "wasm32")]
fn key(name: &str) -> String {
    format!("{APP_DATA_FOLDER}/{name}")
}

impl Viewer {
    /// Keeps the app data in `data` and reads the documents the viewer holds from it: the
    /// settings and the display language and, on the desktop, the recent list.
    pub fn set_app_data(&mut self, data: AppData) {
        // Where the groups confirmed are fetched from: the app data names a mirror or none,
        // and a copy that does not read is none (viewer.md 「상태의 소유와 한도」 글꼴 받는 곳).
        #[cfg(not(target_arch = "wasm32"))]
        self.font_downloads
            .set_origin(data.load::<FontOrigin>().value);
        self.app_data = Some(data);
        #[cfg(not(target_arch = "wasm32"))]
        self.recent_loaded();
        self.settings_loaded();
    }

    /// Reads again the documents another window of the app may have changed since this window
    /// read them: the settings, the display language and, on the desktop, the recent list. The
    /// desktop app calls it on every other window when one window changed them.
    pub fn reread_app_data(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        self.recent_loaded();
        self.settings_loaded();
    }

    /// The app data, when the app gave one.
    #[must_use]
    pub fn app_data(&self) -> Option<&AppData> {
        self.app_data.as_ref()
    }

    /// The document `D` from the app data ([`AppData::load`]), its defaults without app data.
    /// When the stored copy did not read, the window tells it on an information bar until it
    /// is closed or `D` is saved.
    pub fn data_loaded<D: Notified>(&mut self) -> D {
        let Some(data) = &self.app_data else {
            return D::default();
        };
        let loaded = data.load::<D>();
        self.data_notices.loaded::<D>(loaded.fallback.as_ref());
        loaded.value
    }

    /// Stores `document` in the app data ([`AppData::save`]); whether it was stored. When it
    /// could not be, the window tells it on a warning bar until it is closed or `D` is saved.
    pub fn data_saved<D: Notified>(&mut self, document: &D) -> bool {
        let Some(data) = &self.app_data else {
            return false;
        };
        let result = data.save(document);
        self.data_notices.saved::<D>(&result);
        result.is_ok()
    }
}

/// What the window tells of the app data, one bar per document at most: the documents read as
/// their defaults, with why, and the documents that could not be saved.
///
/// Bound: one entry per document type in each list; an entry leaves when its bar is closed or
/// the document is saved.
#[derive(Debug, Default)]
pub(crate) struct DataNotices {
    fallen: Vec<(&'static str, Message)>,
    unsaved: Vec<(&'static str, Message)>,
}

impl DataNotices {
    pub(crate) fn loaded<D: Notified>(&mut self, fallback: Option<&Fallback>) {
        self.fallen.retain(|(name, _)| *name != D::NAME);
        if let Some(fallback) = fallback {
            self.fallen.push((D::NAME, D::fallback_message(fallback)));
        }
    }

    pub(crate) fn saved<D: Notified>(&mut self, result: &Result<(), AppDataError>) {
        self.unsaved.retain(|(name, _)| *name != D::NAME);
        match result {
            // The stored copy is this build's now: what fell back is gone.
            Ok(()) => self.fallen.retain(|(name, _)| *name != D::NAME),
            // A newer app's copy is kept on purpose; the bar of its fallback says so.
            Err(AppDataError::Newer { .. }) => {}
            Err(_) => self.unsaved.push((D::NAME, D::unsaved_message())),
        }
    }

    /// The first document not saved, with its sentence.
    pub(crate) fn unsaved(&self) -> Option<&Message> {
        self.unsaved.first().map(|(_, m)| m)
    }

    /// The first document read as its defaults, with its sentence.
    pub(crate) fn fallen(&self) -> Option<&Message> {
        self.fallen.first().map(|(_, m)| m)
    }

    /// Closes the bar of the first document not saved.
    pub(crate) fn close_unsaved(&mut self) {
        if !self.unsaved.is_empty() {
            self.unsaved.remove(0);
        }
    }

    /// Closes the bar of the first document read as its defaults.
    pub(crate) fn close_fallen(&mut self) {
        if !self.fallen.is_empty() {
            self.fallen.remove(0);
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use slideglance_l10n::Key;

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    struct Probe {
        items: Vec<u32>,
    }

    const PROBE_FALLBACK: Key = crate::keys::VIEWER_RECENT_UNREAD;
    const PROBE_UNSAVED: Key = crate::keys::VIEWER_RECENT_UNSAVED;

    impl Document for Probe {
        const NAME: &'static str = "probe.json";
        const SCHEMA: u32 = 3;
        fn bound(&mut self) {
            self.items.truncate(4);
        }
    }

    impl Notified for Probe {
        fn fallback_message(_: &Fallback) -> Message {
            Message::from(PROBE_FALLBACK)
        }
        fn unsaved_message() -> Message {
            Message::from(PROBE_UNSAVED)
        }
    }

    fn scratch(name: &str) -> AppData {
        let dir = std::env::temp_dir().join(format!(
            "slideglance-app-data-{name}-{}",
            std::process::id()
        ));
        if dir.exists() {
            std::fs::remove_dir_all(&dir).unwrap();
        }
        AppData::new(dir)
    }

    fn files(data: &AppData) -> Vec<String> {
        let mut names: Vec<_> = std::fs::read_dir(data.dir())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_document_reads_back_what_was_saved_with_its_schema_and_nothing_beside_it() {
        let data = scratch("round-trip");
        let loaded = data.load::<Probe>();
        assert_eq!(loaded.value, Probe::default());
        assert!(loaded.fallback.is_none());
        data.save(&Probe { items: vec![1] }).unwrap();
        data.save(&Probe { items: vec![1, 2] }).unwrap();
        let loaded = data.load::<Probe>();
        assert_eq!(loaded.value.items, [1, 2]);
        assert!(loaded.fallback.is_none());
        let json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(data.dir().join("probe.json")).unwrap()).unwrap();
        assert_eq!(json["schema"], 3);
        assert_eq!(files(&data), ["probe.json"]);
        std::fs::remove_dir_all(data.dir()).unwrap();
    }

    #[test]
    fn a_document_is_kept_within_its_bound_when_read_and_when_saved() {
        let data = scratch("bound");
        data.save(&Probe {
            items: (0..9).collect(),
        })
        .unwrap();
        let text = std::fs::read_to_string(data.dir().join("probe.json")).unwrap();
        let stored: Probe = serde_json::from_str(&text).unwrap();
        assert_eq!(stored.items.len(), 4);
        std::fs::write(
            data.dir().join("probe.json"),
            r#"{"schema": 3, "items": [1,2,3,4,5,6,7]}"#,
        )
        .unwrap();
        assert_eq!(data.load::<Probe>().value.items, [1, 2, 3, 4]);
        std::fs::remove_dir_all(data.dir()).unwrap();
    }

    #[test]
    fn a_damaged_older_newer_or_unreadable_copy_reads_as_the_defaults_with_why() {
        let data = scratch("fallback");
        std::fs::create_dir_all(data.dir()).unwrap();
        let file = data.dir().join("probe.json");
        for (text, older) in [
            (r#"{"schema": 2, "items": [1]}"#, true),
            (r#"{"schema": 4, "items": [1]}"#, false),
        ] {
            std::fs::write(&file, text).unwrap();
            let loaded = data.load::<Probe>();
            assert_eq!(loaded.value, Probe::default());
            match loaded.fallback {
                Some(Fallback::Older { found }) => assert!(older && found == 2),
                Some(Fallback::Newer { found }) => assert!(!older && found == 4),
                other => panic!("{other:?}"),
            }
            // The stored copy is left as it was.
            assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        }
        for text in [
            "{ broken",
            r#"{"items": [1]}"#,
            r#"{"schema": 3, "items": "x"}"#,
        ] {
            std::fs::write(&file, text).unwrap();
            let loaded = data.load::<Probe>();
            assert_eq!(loaded.value, Probe::default());
            assert!(
                matches!(loaded.fallback, Some(Fallback::Damaged(_))),
                "{text}"
            );
        }
        std::fs::write(&file, [0xff, 0xfe, 0x00]).unwrap();
        assert!(matches!(
            data.load::<Probe>().fallback,
            Some(Fallback::Unreadable(AppDataError::NotText))
        ));
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir_all(file.join("in-the-way")).unwrap();
        assert!(matches!(
            data.load::<Probe>().fallback,
            Some(Fallback::Unreadable(AppDataError::Io(_)))
        ));
        std::fs::remove_dir_all(data.dir()).unwrap();
    }

    #[test]
    fn a_newer_apps_copy_is_never_overwritten_and_an_older_or_damaged_one_is() {
        let data = scratch("newer");
        std::fs::create_dir_all(data.dir()).unwrap();
        let file = data.dir().join("probe.json");
        let newer = br#"{"schema": 4, "items": [9], "more": true}"#;
        std::fs::write(&file, newer).unwrap();
        assert!(matches!(
            data.save(&Probe { items: vec![1] }),
            Err(AppDataError::Newer { found: 4 })
        ));
        assert_eq!(std::fs::read(&file).unwrap(), newer);
        for replaced in [
            &br#"{"schema": 2, "items": [9]}"#[..],
            b"{ broken",
            &[0xff, 0xfe],
        ] {
            std::fs::write(&file, replaced).unwrap();
            data.save(&Probe { items: vec![1] }).unwrap();
            assert_eq!(data.load::<Probe>().value.items, [1]);
        }
        let mut notices = DataNotices::default();
        notices.loaded::<Probe>(Some(&Fallback::Newer { found: 4 }));
        notices.saved::<Probe>(&Err(AppDataError::Newer { found: 4 }));
        assert!(notices.unsaved().is_none());
        assert!(notices.fallen().is_some());
        std::fs::remove_dir_all(data.dir()).unwrap();
    }

    #[test]
    fn a_save_that_fails_leaves_the_copy_and_no_temporary_file() {
        let data = scratch("unsaved");
        let file = data.dir().join("probe.json");
        std::fs::create_dir_all(file.join("in-the-way")).unwrap();
        assert!(matches!(
            data.save(&Probe { items: vec![1] }),
            Err(AppDataError::Io(_))
        ));
        assert_eq!(files(&data), ["probe.json"]);
        assert!(file.join("in-the-way").is_dir());
        std::fs::remove_dir_all(data.dir()).unwrap();
    }

    #[test]
    fn the_notices_keep_one_bar_per_document_and_leave_when_saved_or_closed() {
        let mut notices = DataNotices::default();
        let why = Fallback::Older { found: 1 };
        for _ in 0..50 {
            notices.loaded::<Probe>(Some(&why));
            notices.saved::<Probe>(&Err(AppDataError::NotText));
        }
        assert_eq!(notices.fallen.len(), 1);
        assert_eq!(notices.unsaved.len(), 1);
        notices.saved::<Probe>(&Ok(()));
        assert!(notices.fallen().is_none());
        assert!(notices.unsaved().is_none());
        notices.loaded::<Probe>(Some(&why));
        notices.close_fallen();
        assert!(notices.fallen().is_none());
        notices.loaded::<Probe>(None);
        assert!(notices.fallen().is_none());
    }

    #[test]
    fn the_system_folder_ends_in_the_app_folder() {
        if let Some(data) = AppData::system() {
            assert!(data.dir().ends_with(APP_DATA_FOLDER));
        }
    }
}
