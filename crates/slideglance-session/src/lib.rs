#![recursion_limit = "256"]
//! The deck's single owner: its sources, the model they evaluate to, the identifiers that come
//! from provenance, the write lock and the file watch. Viewers and editors read and write the deck
//! through it and keep no copy of their own.
//!
//! A [`Session`] holds a deck's files and the last build made from them. Every change goes
//! through it as source patches ([`SourcePatch`]) that change only the range they touch, enters
//! one history that undo and redo walk ([`History`]), and builds the deck again through the
//! fast path, `slideglance_doc::Memo`, which is the full build run incrementally ([`Work`]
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
//! writes each change's files into the folder before it answers, and reads a local folder's
//! outside changes into the same history ([`Session::take_outside`]).
//! The [`AppliedCache`] keeps values computed from applied values per node of the slides in use.
//!
//! # Embedding API
//!
//! An app that shows a deck in its own interface (`slideglance-embed`,
//! `docs/design/embedding.md` in slideglance-builder) uses these, kept across releases and
//! changed only with an entry in this crate's `CHANGELOG.md`: [`Session`], [`SessionThread`]
//! with its [`Event`]s, [`Snapshot`], [`SourcePatch`], [`Change`], [`Saved`], [`InkSaved`] and [`Waker`].

#[cfg(not(target_arch = "wasm32"))]
mod background;
#[cfg(target_arch = "wasm32")]
mod browser;
mod cache;
mod event;
mod folder;
mod font_files;
#[cfg(not(target_arch = "wasm32"))]
mod linked;
mod linked_folder;
mod lock;
mod session;
mod snapshot;
mod state;
#[cfg(not(target_arch = "wasm32"))]
mod watch;

use std::fmt;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;

#[cfg(not(target_arch = "wasm32"))]
pub use background::{Opening, SessionThread};
#[cfg(target_arch = "wasm32")]
pub use browser::{BrowserFolder, BrowserPoll, BrowserWrites, WriteFailure};
pub use cache::{AppliedCache, NodePath};
pub use event::{Event, ForeignProduct, Job, OpenError, QUIET, RequestId, SlidesEvent};
pub use folder::DocumentFolder;
pub use font_files::FontFiles;
#[cfg(not(target_arch = "wasm32"))]
pub use linked::{LinkedRead, LinkedReader};
pub use linked_folder::{FolderBuild, FolderRead, LinkedFolder};
pub use lock::{HOLDER_BYTES, Holder};
pub use session::{BAKE_THREADS, Completed, Completion, InkSaved, PackageNames, Saved, Session};
#[cfg(not(target_arch = "wasm32"))]
pub use session::{InkLost, UNWRITTEN_LIMIT};
use slideglance_apphost::document_dir;
pub use slideglance_doc::{BuildPhase, BuildProgress, Changed, Work};
use slideglance_doc::{HiddenError, InkEditError, KEPT_HIDDEN_FILES};
use slideglance_lang::QueryError;
use slideglance_pptx::{InkError, ShownError};
pub use snapshot::{SlidesSnapshot, Snapshot};
pub use state::{BuildState, SourceState, State};
pub use typecore_doc::Sources;
use typecore_model::assets::AssetError;
use typecore_session::{PartError, PatchError};
#[cfg(not(target_arch = "wasm32"))]
pub use watch::{DRAIN_INTERVAL, WATCH_CAPACITY, Waker};

/// Why a session could not open a deck or take a change.
#[derive(Debug)]
pub enum SessionError {
    /// Another session holds the deck's write lock: the holder its lock file names (in the
    /// browser, the tab the lock's record names), or `None` when it has not written its name
    /// yet.
    Locked { holder: Option<Holder> },
    /// The browser refused to read or write a file or folder of the deck at `path`.
    #[cfg(target_arch = "wasm32")]
    Browser { path: String, message: String },
    /// A file of the deck could not be read or written.
    #[cfg(not(target_arch = "wasm32"))]
    Io {
        path: PathBuf,
        error: std::io::Error,
    },
    /// The deck folder could not be watched.
    #[cfg(not(target_arch = "wasm32"))]
    Watch(notify::Error),
    /// A change did not apply to the files.
    Patch(PatchError),
    /// A deck path that leaves the deck folder or names no file.
    BadPath(String),
    /// A file whose bytes were released could not be read again.
    Asset(AssetError),
    /// The session only views its deck ([`Session::view`]) and changes nothing of it.
    Viewing,
    /// The part of an agent edit could not be reverted on its own.
    Part(PartError),
    /// The current sources do not build, so the elements of the slides are not known.
    Unbuilt,
    /// What the product refuses of its own changes ([`SlidesError`] for the presentation),
    /// read back with [`SessionError::product`].
    Product(Box<dyn std::error::Error + Send + Sync>),
}

impl SessionError {
    /// The product's error this one carries, when it is an `E`.
    #[must_use]
    pub fn product<E: std::error::Error + 'static>(&self) -> Option<&E> {
        match self {
            SessionError::Product(e) => e.downcast_ref::<E>(),
            _ => None,
        }
    }
}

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
            SlidesError::NoPackage => f.write_str("the session holds no PPTX package from memory"),
            SlidesError::Unverified => f.write_str(
                "the package was opened though its integrity check failed, so it is not sealed again",
            ),
        }
    }
}

impl std::error::Error for SlidesError {}

/// What the presentation keeps in its folder: the lock, the socket and the history under
/// `.slideglance`, the hidden files it reads, and its browser storage names.
pub const PRESENTATION_FOLDER: DocumentFolder = DocumentFolder {
    document_dir: document_dir!(),
    kept: &KEPT_HIDDEN_FILES,
    storage_prefix: "slideglance",
};

impl From<SlidesError> for SessionError {
    fn from(e: SlidesError) -> Self {
        SessionError::Product(Box::new(e))
    }
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SessionError::Locked { holder: Some(h) } => {
                write!(f, "the deck is open for writing in {h}")
            }
            SessionError::Locked { holder: None } => {
                f.write_str("the deck is open for writing in another session")
            }
            #[cfg(target_arch = "wasm32")]
            SessionError::Browser { path, message } => {
                write!(f, "the browser refused {path}: {message}")
            }
            #[cfg(not(target_arch = "wasm32"))]
            SessionError::Io { path, error } => write!(f, "{}: {error}", path.display()),
            #[cfg(not(target_arch = "wasm32"))]
            SessionError::Watch(e) => write!(f, "the deck folder cannot be watched: {e}"),
            SessionError::Patch(e) => write!(f, "{e}"),
            SessionError::BadPath(p) => write!(f, "{p:?} is not a path of a file in the deck"),
            SessionError::Asset(e) => write!(f, "{e}"),
            SessionError::Viewing => f.write_str("the deck is open for viewing only"),
            SessionError::Part(e) => write!(f, "{e}"),
            SessionError::Unbuilt => f.write_str("the deck's current sources do not build"),
            SessionError::Product(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for SessionError {}

/// Why [`Session::value_source`] gives no answer.
#[derive(Debug)]
pub enum ValueSourceError {
    /// No tree stands for the files held: the deck was never built, or its files fail before
    /// evaluation, or the rest of a first build after its preview is still being made.
    Unevaluated,
    /// The session builds in a document variant other than the default, whose tree carries
    /// values the variant's files write; the query answers in the default variant only.
    Variant,
    /// The query refused: no element at the path.
    Query(QueryError),
}

impl fmt::Display for ValueSourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ValueSourceError::Unevaluated => {
                f.write_str("no evaluated tree stands for the deck's current sources")
            }
            ValueSourceError::Variant => {
                f.write_str("values are found in the default document variant only")
            }
            ValueSourceError::Query(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ValueSourceError {}

impl From<PatchError> for SessionError {
    fn from(e: PatchError) -> Self {
        SessionError::Patch(e)
    }
}
