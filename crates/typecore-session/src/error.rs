//! Why a shared session refuses to open a document or take a change ([`SessionError`]): the
//! write lock, the folder, its watch, a patch, a path, an asset, a view, an agent edit's part
//! or an unbuilt document; a product's own refusals ride in [`SessionError::Product`].

use std::fmt;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use typecore_lang::QueryError;

use typecore_model::assets::AssetError;

use crate::history::PartError;
use crate::lock::Holder;
use crate::patch::PatchError;

/// Why a session could not open a document or take a change.
#[derive(Debug)]
pub enum SessionError {
    /// Another session holds the document's write lock: the holder its lock file names (in the
    /// browser, the tab the lock's record names), or `None` when it has not written its name
    /// yet.
    Locked { holder: Option<Holder> },
    /// The browser refused to read or write a file or folder of the document at `path`.
    #[cfg(target_arch = "wasm32")]
    Browser { path: String, message: String },
    /// A file of the document could not be read or written.
    #[cfg(not(target_arch = "wasm32"))]
    Io {
        path: PathBuf,
        error: std::io::Error,
    },
    /// The document folder could not be watched.
    #[cfg(not(target_arch = "wasm32"))]
    Watch(notify::Error),
    /// A change did not apply to the files.
    Patch(PatchError),
    /// A document path that leaves the document folder or names no file.
    BadPath(String),
    /// A file whose bytes were released could not be read again.
    Asset(AssetError),
    /// The session only views its document and changes nothing of it.
    Viewing,
    /// The part of an agent edit could not be reverted on its own.
    Part(PartError),
    /// The current sources do not build, so the elements of the parts are not known.
    Unbuilt,
    /// What the product refuses of its own changes, read back with
    /// [`SessionError::product`].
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

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SessionError::Locked { holder: Some(h) } => {
                write!(f, "the document is open for writing in {h}")
            }
            SessionError::Locked { holder: None } => {
                f.write_str("the document is open for writing in another session")
            }
            #[cfg(target_arch = "wasm32")]
            SessionError::Browser { path, message } => {
                write!(f, "the browser refused {path}: {message}")
            }
            #[cfg(not(target_arch = "wasm32"))]
            SessionError::Io { path, error } => write!(f, "{}: {error}", path.display()),
            #[cfg(not(target_arch = "wasm32"))]
            SessionError::Watch(e) => write!(f, "the document folder cannot be watched: {e}"),
            SessionError::Patch(e) => write!(f, "{e}"),
            SessionError::BadPath(p) => write!(f, "{p:?} is not a path of a file in the document"),
            SessionError::Asset(e) => write!(f, "{e}"),
            SessionError::Viewing => f.write_str("the document is open for viewing only"),
            SessionError::Part(e) => write!(f, "{e}"),
            SessionError::Unbuilt => f.write_str("the document's current sources do not build"),
            SessionError::Product(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for SessionError {}

impl From<PatchError> for SessionError {
    fn from(e: PatchError) -> Self {
        SessionError::Patch(e)
    }
}

/// Why a session's value source query (`Session::value_source`) gives no answer.
#[derive(Debug)]
pub enum ValueSourceError {
    /// No tree stands for the files held: the document was never built, or its files fail before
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
                f.write_str("no evaluated tree stands for the document's current sources")
            }
            ValueSourceError::Variant => {
                f.write_str("values are found in the default document variant only")
            }
            ValueSourceError::Query(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ValueSourceError {}
