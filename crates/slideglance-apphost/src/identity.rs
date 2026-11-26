//! What an app is called on disk: the app data folder (and the browser's storage prefix),
//! the folder a document keeps the lock and its history in, and the stem of an exported file
//! when the document has no name. The apps read these through one identity.

/// The folder inside a document folder that holds the write lock, the watch socket and the
/// history, as a literal, for the paths written under it (`concat!(document_dir!(), "/lock")`).
#[macro_export]
macro_rules! document_dir {
    () => {
        ".slideglance"
    };
}

/// What an app is called and where it keeps its data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppIdentity {
    /// The app data folder's name in the system's data folder (desktop) and the prefix of the
    /// storage keys (web).
    pub data_folder: &'static str,
    /// The folder inside a document folder that holds the lock, the socket and the history.
    pub document_dir: &'static str,
    /// The stem of an exported file when the document has no name.
    pub default_stem: &'static str,
}

/// The identity the viewer and the editor share.
pub const SLIDEGLANCE: AppIdentity = AppIdentity {
    data_folder: "SlideGlance",
    document_dir: document_dir!(),
    default_stem: "deck",
};
