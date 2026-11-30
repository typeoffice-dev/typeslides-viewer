//! The app the crate's tests keep app data and recent lists for.

use crate::identity::AppIdentity;
use crate::recent::RecentKind;

/// A folder entry of the test app's recent list.
pub(crate) const FOLDER: RecentKind = RecentKind {
    name: "folder",
    folder: true,
};

/// A file entry of the test app's recent list.
pub(crate) const FILE: RecentKind = RecentKind {
    name: "file",
    folder: false,
};

/// The app the tests keep app data for.
pub(crate) const TEST_APP: AppIdentity = AppIdentity {
    name: "Test App",
    bundle_id: "dev.test.app",
    data_folder: "TestApp",
    document_dir: ".test-app",
    default_stem: "document",
    open_extensions: &["doc"],
    recent_kinds: &[FOLDER, FILE],
    earlier: &[],
    log_stem: "test-app",
    window_document: "test-app-window.json",
};
