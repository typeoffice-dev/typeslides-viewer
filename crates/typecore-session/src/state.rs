//! What the screens draw of a session: values the session owns and a screen reads every frame
//! (the product's session state), never keeping a copy.

use typecore_registry::{BuildPhase, BuildProgress};

use crate::lock::Holder;

/// The states of a session's document the screens draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State<'a> {
    pub build: BuildState,
    /// The program that holds the document's write lock, read by a session that views a document
    /// folder and followed as it changes; `None` when no program holds it, and for every other
    /// session.
    pub writer: Option<&'a Holder>,
    pub source: SourceState,
}

/// Where the document's builds stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildState {
    /// The first build is running, at `phase` (never [`BuildPhase::Idle`]), with `done` of the
    /// document's `total` parts built (both 0 until the parts are known). Its parts appear
    /// together when it finishes. Read from the build's progress by another thread
    /// ([`BuildState::of`]): a build runs inside the call that asks for it, so
    /// the product's session state never answers it.
    Building {
        phase: BuildPhase,
        done: usize,
        total: usize,
    },
    /// The last build is the one of the files held, with this many parts.
    Built { parts: usize },
    /// The files do not build and no build of them ever did
    /// (the product's session says why).
    Failed,
    /// The files stopped building: the last build that succeeded stays shown
    /// (the product's session says why).
    Stale,
}

/// Where the document is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceState {
    /// A document folder or a package file, watched: changes made to it are taken as they are made.
    Followed,
    /// Files handed over in memory: nothing follows them after they were opened.
    Fixed,
    /// The document folder or the package file is no longer where it was opened from: it was moved
    /// or removed. The last build stays shown, and the document is followed again when it is back.
    Gone,
}

impl BuildState {
    /// Where the build `progress` follows stands while it runs; `None` before it starts and
    /// once it finished.
    pub fn of(progress: &BuildProgress) -> Option<Self> {
        let phase = progress.phase();
        let (done, total) = progress.parts();
        (phase != BuildPhase::Idle).then_some(BuildState::Building { phase, done, total })
    }
}
