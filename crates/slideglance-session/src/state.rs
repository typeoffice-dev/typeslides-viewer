//! What the screens draw of a session: values the session owns and a screen reads every frame
//! ([`Session::state`](crate::Session::state)), never keeping a copy.

use crate::lock::Holder;

/// The states of a session's deck the screens draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State<'a> {
    pub build: BuildState,
    /// The program that holds the deck's write lock, read by a session that views a deck
    /// folder and followed as it changes; `None` when no program holds it, and for every other
    /// session.
    pub writer: Option<&'a Holder>,
    pub source: SourceState,
}

/// Where the deck's builds stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildState {
    /// The last build is the one of the files held, with this many slides.
    Built { slides: usize },
    /// The files do not build and no build of them ever did
    /// ([`Session::problem`](crate::Session::problem) says why).
    Failed,
    /// The files stopped building: the last build that succeeded stays shown
    /// ([`Session::problem`](crate::Session::problem) says why).
    Stale,
}

/// Where the deck is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceState {
    /// A deck folder or a PPTX file, watched: changes made to it are taken as they are made.
    Followed,
    /// Files handed over in memory: nothing follows them after they were opened.
    Fixed,
    /// The deck folder or the PPTX file is no longer where it was opened from: it was moved
    /// or removed. The last build stays shown, and the deck is followed again when it is back.
    Gone,
}
