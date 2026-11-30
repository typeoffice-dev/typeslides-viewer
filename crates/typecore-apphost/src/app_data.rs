//! The app data the apps of a product keep: the recent list, and the settings and window places
//! the apps keep beside it. It is the one place any of them reads or writes them.
//!
//! On the desktop the app data is a folder (the identity's [`AppIdentity::data_folder`] in the
//! system's data folder) the apps of one product share; in the browser it is the page's local
//! storage, each document under the key `<data_folder>/<name>`. Both hold the same documents ([`Document`]): JSON with the
//! document's schema version beside its fields, `{"schema": 1, …}`.
//!
//! A document is read whole ([`AppData::load`]) and kept within its bounds
//! ([`Document::bound`]). One that does not read, holds an older schema version or cannot be
//! read is answered with its defaults and the reason ([`Fallback`]), which the window shows on
//! an information bar in its own words ([`DataNotices`]); the stored copy is left as it was
//! until the document is saved again. A copy a newer app wrote ([`Fallback::Newer`]) is answered with
//! the defaults too and is never overwritten: [`AppData::save`] refuses it
//! ([`AppDataError::Newer`]), so the newer app finds its copy as it left it. A document is
//! written whole: on the desktop through a temporary file renamed over the file, so a reader in
//! the other app never sees half a file and a failed write leaves the file as it was.

use std::any::TypeId;
#[cfg(not(target_arch = "wasm32"))]
use std::io;
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::identity::AppIdentity;

/// A document the app data holds.
pub trait Document: Serialize + Readable + Default + Clone + 'static {
    /// Its file name in the app data folder, and its key in the browser's storage, for the app
    /// of `identity`.
    fn name(identity: &AppIdentity) -> &'static str;
    /// The schema version this build reads and writes.
    const SCHEMA: u32;

    /// Keeps the document within its bounds. Applied to what is read and to what is saved.
    fn bound(&mut self);
}

/// How a document is read from its stored text. A document that is its JSON as it stands is
/// read so by every `Deserialize` type; one whose stored values are names the app's identity
/// lists (the kinds of a recent entry) reads them with the identity.
pub trait Readable: Sized {
    /// The document `text` holds, its names read as `identity` lists them.
    ///
    /// # Errors
    ///
    /// The JSON error when `text` is not the document's JSON or names a value `identity` does
    /// not list.
    fn read(text: &str, identity: &AppIdentity) -> Result<Self, serde_json::Error>;
}

impl<D: DeserializeOwned> Readable for D {
    fn read(text: &str, _identity: &AppIdentity) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }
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
    /// The app the data is kept for: where it is and what its stored values name.
    identity: AppIdentity,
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
        let (value, fallback) = match self.read(D::name(&self.identity)) {
            Ok(None) => (D::default(), None),
            Ok(Some(text)) => match parse::<D>(&text, &self.identity) {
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
        if let Ok(Some(text)) = self.read(D::name(&self.identity))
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
        self.write(D::name(&self.identity), &text)
    }
}

/// The document `text` holds, or why it holds none of this build's.
fn parse<D: Document>(text: &str, identity: &AppIdentity) -> Result<D, Fallback> {
    let found = serde_json::from_str::<SchemaOnly>(text)
        .map_err(Fallback::Damaged)?
        .schema;
    if found < D::SCHEMA {
        return Err(Fallback::Older { found });
    }
    if found > D::SCHEMA {
        return Err(Fallback::Newer { found });
    }
    D::read(text, identity).map_err(Fallback::Damaged)
}

#[cfg(not(target_arch = "wasm32"))]
impl AppData {
    /// The app data folder at `dir`, kept for the app `identity` names.
    #[must_use]
    pub fn new(identity: AppIdentity, dir: PathBuf) -> Self {
        AppData { identity, dir }
    }

    /// The app data of this system: `identity`'s data folder in the system's data folder
    /// (`~/Library/Application Support` on macOS, `%APPDATA%` on Windows, `$XDG_DATA_HOME` or
    /// `~/.local/share` elsewhere, as `dirs::data_dir` reads them); `None` when the system
    /// names no data folder.
    #[must_use]
    pub fn system(identity: AppIdentity) -> Option<Self> {
        dirs::data_dir().map(|dir| AppData::new(identity, dir.join(identity.data_folder)))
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
    pub fn system(identity: AppIdentity) -> Option<Self> {
        storage().ok().map(|_| AppData { identity })
    }

    fn read(&self, name: &str) -> Result<Option<String>, AppDataError> {
        storage()?
            .get_item(&key(&self.identity, name))
            .map_err(|e| AppDataError::Storage(format!("{e:?}")))
    }

    fn write(&self, name: &str, text: &str) -> Result<(), AppDataError> {
        storage()?
            .set_item(&key(&self.identity, name), text)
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

/// The storage key of the document `name` in the app data of `identity`'s app.
#[cfg(any(target_arch = "wasm32", test))]
fn key(identity: &AppIdentity, name: &str) -> String {
    format!("{}/{name}", identity.data_folder)
}

/// What a window tells of the app data, one bar per document at most: the documents read as
/// their defaults, with why, and the documents that could not be saved. `M` is the sentence of
/// a bar in the app's words: the app words a fallback or a failed save when it records it, so
/// the same document is told by each app in its own text.
///
/// Bound: one entry per document type in each list; an entry leaves when its bar is closed or
/// the document is saved.
#[derive(Debug)]
pub struct DataNotices<M> {
    fallen: Vec<(TypeId, M)>,
    unsaved: Vec<(TypeId, M)>,
}

impl<M> Default for DataNotices<M> {
    fn default() -> Self {
        DataNotices {
            fallen: Vec::new(),
            unsaved: Vec::new(),
        }
    }
}

impl<M> DataNotices<M> {
    /// Records how the document `D` was read ([`Loaded::fallback`]): a fallback is kept as the
    /// sentence `word` gives for it, in place of the one kept for `D` before; a copy that read
    /// leaves none.
    pub fn loaded<D: Document>(
        &mut self,
        fallback: Option<&Fallback>,
        word: impl FnOnce(&Fallback) -> M,
    ) {
        self.fallen.retain(|(name, _)| *name != TypeId::of::<D>());
        if let Some(fallback) = fallback {
            self.fallen.push((TypeId::of::<D>(), word(fallback)));
        }
    }

    /// Records how the document `D` was saved ([`AppData::save`]): a save that failed is kept
    /// as the sentence `word` gives, a save that stored the document lets what was kept for
    /// `D` go, and a newer app's copy, kept on purpose, leaves the bar of its fallback.
    pub fn saved<D: Document>(
        &mut self,
        result: &Result<(), AppDataError>,
        word: impl FnOnce() -> M,
    ) {
        self.unsaved.retain(|(name, _)| *name != TypeId::of::<D>());
        match result {
            // The stored copy is this build's now: what fell back is gone.
            Ok(()) => self.fallen.retain(|(name, _)| *name != TypeId::of::<D>()),
            // A newer app's copy is kept on purpose; the bar of its fallback says so.
            Err(AppDataError::Newer { .. }) => {}
            Err(_) => self.unsaved.push((TypeId::of::<D>(), word())),
        }
    }

    /// The first document not saved, with its sentence.
    #[must_use]
    pub fn unsaved(&self) -> Option<&M> {
        self.unsaved.first().map(|(_, m)| m)
    }

    /// The first document read as its defaults, with its sentence.
    #[must_use]
    pub fn fallen(&self) -> Option<&M> {
        self.fallen.first().map(|(_, m)| m)
    }

    /// Closes the bar of the first document not saved.
    pub fn close_unsaved(&mut self) {
        if !self.unsaved.is_empty() {
            self.unsaved.remove(0);
        }
    }

    /// Closes the bar of the first document read as its defaults.
    pub fn close_fallen(&mut self) {
        if !self.fallen.is_empty() {
            self.fallen.remove(0);
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::test_app::TEST_APP;

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    struct Probe {
        items: Vec<u32>,
    }

    impl Document for Probe {
        fn name(_identity: &AppIdentity) -> &'static str {
            "probe.json"
        }
        const SCHEMA: u32 = 3;
        fn bound(&mut self) {
            self.items.truncate(4);
        }
    }

    /// The sentence a test's bar holds: which of the two it is.
    #[derive(Debug, PartialEq)]
    enum Told {
        Fallback,
        Unsaved,
    }

    fn scratch(name: &str) -> AppData {
        let dir = std::env::temp_dir().join(format!(
            "slideglance-app-data-{name}-{}",
            std::process::id()
        ));
        if dir.exists() {
            std::fs::remove_dir_all(&dir).unwrap();
        }
        AppData::new(TEST_APP, dir)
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
        notices.loaded::<Probe>(Some(&Fallback::Newer { found: 4 }), |_| Told::Fallback);
        notices.saved::<Probe>(&Err(AppDataError::Newer { found: 4 }), || Told::Unsaved);
        assert!(notices.unsaved().is_none());
        assert_eq!(notices.fallen(), Some(&Told::Fallback));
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
            notices.loaded::<Probe>(Some(&why), |_| Told::Fallback);
            notices.saved::<Probe>(&Err(AppDataError::NotText), || Told::Unsaved);
        }
        assert_eq!(notices.fallen.len(), 1);
        assert_eq!(notices.unsaved.len(), 1);
        assert_eq!(notices.unsaved(), Some(&Told::Unsaved));
        notices.saved::<Probe>(&Ok(()), || Told::Unsaved);
        assert!(notices.fallen().is_none());
        assert!(notices.unsaved().is_none());
        notices.loaded::<Probe>(Some(&why), |_| Told::Fallback);
        notices.close_fallen();
        assert!(notices.fallen().is_none());
        notices.loaded::<Probe>(None, |_| Told::Fallback);
        assert!(notices.fallen().is_none());
    }

    #[test]
    fn a_browser_keeps_each_document_under_the_app_data_folders_name() {
        assert_eq!(key(&TEST_APP, "recent.json"), "TestApp/recent.json");
    }

    #[test]
    fn the_system_folder_ends_in_the_app_folder() {
        if let Some(data) = AppData::system(TEST_APP) {
            assert!(data.dir().ends_with(TEST_APP.data_folder));
        }
    }
}
