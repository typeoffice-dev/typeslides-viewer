//! What an app is called and where it keeps its data ([`AppIdentity`]): its name and bundle
//! identifier, the app data folder (and the browser's storage prefix), the folder a document
//! keeps the lock and its history in, the stem of an exported file when the document has no
//! name, the extensions it opens, the kinds of its recent entries and the identities it had
//! before. A product holds the values; the shared crates read them through one identity.

use crate::recent::RecentKind;

/// What an app is called and where it keeps its data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppIdentity {
    /// The app's name, as its window and its bundle show it.
    pub name: &'static str,
    /// The app's bundle identifier.
    pub bundle_id: &'static str,
    /// The app data folder's name in the system's data folder (desktop) and the prefix of the
    /// storage keys (web).
    pub data_folder: &'static str,
    /// The folder inside a document folder that holds the lock, the socket and the history.
    pub document_dir: &'static str,
    /// The stem of an exported file when the document has no name.
    pub default_stem: &'static str,
    /// The extensions of the files the app opens, without their dot.
    pub open_extensions: &'static [&'static str],
    /// The kinds of entry its recent list records.
    pub recent_kinds: &'static [RecentKind],
    /// Earlier identities whose data a first start reads once.
    pub earlier: &'static [EarlierIdentity],
    /// The stem of the app's log files in its app data folder.
    pub log_stem: &'static str,
    /// The document the app keeps its windows' places in, in the app data folder that apps of
    /// one product share.
    pub window_document: &'static str,
}

/// An identity an app had before: where its data was kept, read once on a first start under
/// the new identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EarlierIdentity {
    /// The app data folder's name the earlier identity kept its data in.
    pub data_folder: &'static str,
    /// The folder inside a document folder the earlier identity kept the lock and the history
    /// in.
    pub document_dir: &'static str,
}
