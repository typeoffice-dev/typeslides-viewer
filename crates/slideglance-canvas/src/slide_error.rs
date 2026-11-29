//! What a presentation's own drawing refuses ([`SlideError`]), carried to the canvas's callers
//! as [`CanvasError::Product`].

use std::error::Error;
use std::fmt;
use std::sync::Arc;

use slideglance_playback::PlaybackError;
use typecore_canvas::error::CanvasError;

/// Why a presentation's own drawing could not draw a slide.
#[derive(Clone, Debug)]
pub enum SlideError {
    /// The playback refused a position of the slide.
    Playback(PlaybackError),
    /// The deck has no slide layout at this index of the master at this index.
    NoLayout(usize, usize),
}

impl fmt::Display for SlideError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SlideError::Playback(e) => write!(f, "{e}"),
            SlideError::NoLayout(m, l) => {
                write!(
                    f,
                    "the deck has no slide layout {} of master {}",
                    l + 1,
                    m + 1
                )
            }
        }
    }
}

impl Error for SlideError {}

impl From<SlideError> for CanvasError {
    fn from(e: SlideError) -> Self {
        CanvasError::Product(Arc::new(e))
    }
}

impl From<PlaybackError> for SlideError {
    fn from(e: PlaybackError) -> Self {
        SlideError::Playback(e)
    }
}
