#![recursion_limit = "256"]
//! The deck's single owner: its sources, the model they evaluate to, the identifiers that come
//! from provenance, the write lock and the file watch. Viewers and editors read and write the deck
//! through it and keep no copy of their own.
//!
//! A [`Session`] holds a deck's files and the last build made from them. Every change goes
//! through it as source patches ([`SourcePatch`]) that change only the range they touch, enters
//! one history that undo and redo walk ([`History`]), and builds the deck again through the
//! fast path, `typeslides_doc::Memo`, which is the full build run incrementally ([`Work`]
//! counts what it does). A deck opened from a folder holds the folder's write lock, so a second
//! writer is refused with the holder named, watches the folder, so a change made from outside
//! enters the same history (the watch holds at most [`WATCH_CAPACITY`] changed paths between
//! two drains, the bound a drain every [`DRAIN_INTERVAL`] is sized for, and a burst past it is
//! taken whole by reading every file again), and holds its files that are not modules in an asset store its
//! builds share ([`Sources`]), released past a budget after every build
//! ([`Session::set_asset_budget`]) and read again from the folder when they are loaded.
//! A deck opened to view it ([`Session::view`]) is read and watched the same way without the
//! write lock, and the session refuses every change of its own but hiding slides
//! ([`Session::set_slides_hidden`]) and changing a slide's ink ([`Session::set_slide_ink`]); it reads who holds the write
//! lock and follows it as it changes. A deck folder or a PPTX file viewed that is moved or
//! removed keeps its last build and is followed again when it is back, and a PPTX file viewed
//! ([`Session::view_pptx`]) is imported again when it changes. [`Session::state`] gives what
//! the screens draw of all of it.
//! In the browser a deck folder (File System Access, or the origin private file system) is
//! opened to write it with `Session::open_browser`, under the deck's Web Locks lock; the host
//! writes each change's files into the folder behind the frame that made it, and reads a local
//! folder's outside changes into the same history ([`Session::take_outside`]).
//! The [`AppliedCache`] keeps values computed from applied values per node of the slides in use.
//!
//! # Embedding API
//!
//! An app that shows a deck in its own interface (`typeslides-embed`,
//! `docs/design/embedding.md` in typeslides-builder) uses these, kept across releases and
//! changed only with an entry in this crate's `CHANGELOG.md`: [`Session`], [`SessionThread`]
//! with its [`Event`]s, [`Snapshot`], [`SourcePatch`], [`Change`], [`Saved`], [`InkSaved`] and [`Waker`].

mod cache;
mod identity;
#[cfg(not(target_arch = "wasm32"))]
mod linked;
mod linked_folder;
mod product;
mod slides;
mod slides_event;
mod slides_session;
mod slides_snapshot;
#[cfg(not(target_arch = "wasm32"))]
mod slides_thread;

use std::fmt;

pub use cache::{AppliedCache, NodePath};
pub use identity::{
    FOLDER, PPTX, PPTX_EXTENSION, PPTX_EXTENSIONS, PPTX_TYPES, SLIDEGLANCE, TYPESLIDES,
    is_pptx_extension, pdf_file_name, pptx_file_name,
};
#[cfg(not(target_arch = "wasm32"))]
pub use linked::{LinkedRead, LinkedReader};
pub use linked_folder::{FolderBuild, FolderRead, LinkedFolder};
pub use product::SlidesProduct;
#[cfg(not(target_arch = "wasm32"))]
pub use slides::{InkLost, UNWRITTEN_LIMIT};
pub use slides::{InkSaved, PackageNames, SaveClock};
pub use slides_event::SlidesEvent;
pub use slides_session::SlidesSession;
pub use slides_snapshot::{SlidesSnapshot, SlidesSnapshotOf};
#[cfg(not(target_arch = "wasm32"))]
pub use slides_thread::{Opening, SlidesThread};
use typecore_session::{DocumentFolder, SessionError};
use typeslides_doc::{DECK_FOLDER, HiddenError, InkEditError, KEPT_HIDDEN_FILES};
use typeslides_pptx::{InkError, ShownError};

/// What a session refuses of the presentation's own changes: a slide's hidden state or ink,
/// and the PPTX package that takes them.
#[derive(Debug)]
pub enum SlidesError {
    /// A slide's hidden state is not written on the slide's own element.
    Hidden(HiddenError),
    /// The PPTX file could not take the slides' hidden state.
    Package(ShownError),
    /// A slide's ink is not written where the edit reaches it.
    Ink(InkEditError),
    /// The PPTX file could not take the slide's ink.
    InkPackage(InkError),
    /// The package's slide list gives the slide at this place of the deck no identifier of its
    /// own, so its part is not known and the package takes no change of it.
    Unidentified(usize),
    /// The session holds no PPTX package read from memory to write its changes into
    /// ([`Session::export_package`]).
    NoPackage,
    /// The package is protected with a password and was opened though its integrity check
    /// failed: writing the changes would seal it under a keyed hash that verifies.
    Unverified,
}

impl fmt::Display for SlidesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SlidesError::Hidden(e) => write!(f, "{e}"),
            SlidesError::Package(e) => write!(f, "{e}"),
            SlidesError::Ink(e) => write!(f, "{e}"),
            SlidesError::InkPackage(e) => write!(f, "{e}"),
            SlidesError::Unidentified(at) => write!(
                f,
                "the package's slide list gives slide {} no identifier of its own",
                at + 1
            ),
            SlidesError::NoPackage => f.write_str("the session holds no PPTX package from memory"),
            SlidesError::Unverified => f.write_str(
                "the package was opened though its integrity check failed, so it is not sealed again",
            ),
        }
    }
}

impl std::error::Error for SlidesError {}

/// What the presentation keeps in its folder: the lock, the socket and the history under
/// [`TYPESLIDES`]'s document folder, the hidden files it reads, and its browser storage names,
/// which start with the app data folder's name in lower case (the earlier name's while the
/// browser holds documents only under it).
pub const PRESENTATION_FOLDER: DocumentFolder = DocumentFolder {
    document_dir: TYPESLIDES.document_dir,
    earlier_dirs: DECK_FOLDER.earlier,
    kept: &KEPT_HIDDEN_FILES,
    data_folder: TYPESLIDES.data_folder,
    earlier_data_folders: &[SLIDEGLANCE.data_folder],
};

impl From<SlidesError> for SessionError {
    fn from(e: SlidesError) -> Self {
        SessionError::Product(Box::new(e))
    }
}
