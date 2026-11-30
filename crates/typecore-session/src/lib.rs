//! The shared session: the source patches a change is written as ([`SourcePatch`]), the one
//! history undo and redo walk ([`History`]), the write lock, the folder watch and the browser
//! folder over a document folder a product names ([`DocumentFolder`]), the states a screen
//! draws ([`State`]), the refusals ([`SessionError`]) and the read limits a package is opened
//! within on each platform ([`READ_LIMITS`]). A product's session owns its document and uses
//! these.

#[cfg(not(target_arch = "wasm32"))]
mod background;
#[cfg(target_arch = "wasm32")]
mod browser;
mod error;
mod event;
mod folder;
mod font_files;
mod history;
mod lock;
mod patch;
mod product;
mod read_limits;
mod session;
mod snapshot;
mod state;
#[cfg(not(target_arch = "wasm32"))]
mod watch;

#[cfg(not(target_arch = "wasm32"))]
pub use background::{Opener, SessionThread};
#[cfg(target_arch = "wasm32")]
pub use browser::{
    BrowserFolder, BrowserLock, BrowserPlace, BrowserPoll, BrowserWrites, WriteFailure,
};
pub use error::{SessionError, ValueSourceError};
pub use event::{Event, ForeignProduct, Job, OpenError, QUIET, RequestId};
pub use folder::DocumentFolder;
pub use font_files::FontFiles;

pub use history::{
    Change, ComposedStep, ComposedText, ComposedWords, ElementPatches, Entry, HISTORY_LIMIT,
    History, Mark, Origin, Part, PartError, TYPING_PAUSE, Taken, Typing,
};
#[cfg(not(target_arch = "wasm32"))]
pub use lock::WriteLock;
pub use lock::{HOLDER_BYTES, Holder};
pub use patch::{PatchError, SourcePatch};
pub use product::{PackageImport, SessionProduct};
pub use read_limits::{BROWSER_READ_LIMITS, DESKTOP_READ_LIMITS, READ_LIMITS};
pub use session::{BAKE_THREADS, Completed, Completion, Saved, Session, Use};
#[cfg(not(target_arch = "wasm32"))]
pub use session::{FollowedPlace, Own, Stamp};
pub use snapshot::Snapshot;
pub use state::{BuildState, SourceState, State};
#[cfg(not(target_arch = "wasm32"))]
pub use watch::{DRAIN_INTERVAL, FolderWatch, Report, WATCH_CAPACITY, Waker};
