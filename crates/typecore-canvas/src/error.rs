//! Why a canvas could not draw a page ([`CanvasError`]).

use std::error::Error;
use std::fmt;
use std::sync::Arc;

use slideglance_draw::DrawError;
use slideglance_raster::RasterError;
use typecore_render::RenderError;
use typecore_render::merge::MergeError;

use crate::host_pixels::MAX_PIXELS_SIDE;

/// Why the canvas could not draw a slide.
#[derive(Clone, Debug)]
pub enum CanvasError {
    /// The deck has no slide at this index.
    NoSlide(usize),
    /// The renderer refused the slide.
    Render(RenderError),
    /// A glyph run names this face of the drawing's face table, which the drawing does not
    /// hold.
    MissingFace(usize),
    /// The raster backend refused the drawing.
    Raster(RasterError),
    /// The drawing stopped part way: the thread drawing it panicked.
    Stopped,
    /// A host asked for pixels of a slide at a width of 0 or past [`MAX_PIXELS_SIDE`].
    BadWidth(usize),
    /// The slide has no size a raster can be made at (none, or one that is not finite).
    NoSize,
    /// The host's requests for pixels fill what a queue holds
    /// ([`crate::host_pixels::MAX_PIXEL_REQUESTS`],
    /// [`crate::host_pixels::MAX_PENDING_PIXEL_BYTES`]).
    Busy,
    /// An element drawn with edits not built yet could not be put into its slide's drawing.
    Merge(MergeError),
    /// A picture's pixels could not be drawn in place of an element's own.
    Retouch(DrawError),
    /// The drawing holds as many images as its table can name.
    ImageTable,
    /// What the product's own drawing refused, with its reason (a presentation: a position
    /// of the show, a slide layout it does not hold).
    Product(Arc<dyn Error + Send + Sync>),
}

impl fmt::Display for CanvasError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CanvasError::NoSlide(i) => write!(f, "the document has no page {}", i + 1),
            CanvasError::Render(e) => write!(f, "{e}"),
            CanvasError::MissingFace(i) => {
                write!(
                    f,
                    "a glyph run names face {i}, which the drawing does not hold"
                )
            }
            CanvasError::Raster(e) => write!(f, "{e}"),
            CanvasError::Stopped => write!(f, "the drawing stopped part way"),
            CanvasError::BadWidth(w) => {
                write!(f, "a width is 1 to {MAX_PIXELS_SIDE} pixels, not {w}")
            }
            CanvasError::NoSize => write!(f, "the page has no size to draw at"),
            CanvasError::Busy => write!(f, "too many pages wait to be drawn"),
            CanvasError::Merge(e) => write!(f, "{e}"),
            CanvasError::Retouch(e) => write!(f, "{e}"),
            CanvasError::ImageTable => write!(f, "the drawing holds as many images as it can name"),
            CanvasError::Product(e) => write!(f, "{e}"),
        }
    }
}

impl Error for CanvasError {}
