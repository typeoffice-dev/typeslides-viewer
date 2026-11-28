//! The shared session: the source patches a change is written as ([`SourcePatch`]), the one
//! history undo and redo walk ([`History`]), and the read limits a package is opened within
//! on each platform ([`READ_LIMITS`]). A product's session owns its document and uses these.

mod history;
mod patch;
mod read_limits;

pub use history::{
    Change, ComposedStep, ComposedText, ComposedWords, ElementPatches, Entry, HISTORY_LIMIT,
    History, Mark, Origin, Part, PartError, TYPING_PAUSE, Taken, Typing,
};
pub use patch::{PatchError, SourcePatch};
pub use read_limits::{BROWSER_READ_LIMITS, DESKTOP_READ_LIMITS, READ_LIMITS};
