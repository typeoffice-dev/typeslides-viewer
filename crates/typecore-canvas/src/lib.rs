//! What every document canvas shares, whatever the product: the surface a product lends the
//! canvas (its pages, their keys and how they are arranged), the map from a page to the screen,
//! the look of edit mode's overlay and the handles it draws, where a dragged element goes in a
//! laid-out page, what a screen reader reads of a page, and the font chain a document's words
//! are drawn with.

pub mod drag_tip;
pub mod error;
pub mod fonts;
pub mod handle;
pub mod highlight;
pub mod hit;
pub mod host_pixels;
pub mod page;
pub mod place;
pub mod pointed;
pub mod reading;
pub mod style;
pub mod surface;
pub mod transform;

pub use drag_tip::{DragTip, TipLabels};
pub use error::CanvasError;
pub use fonts::FontChain;
pub use handle::{End, Handle, ROTATION_REACH, Side};
pub use highlight::{Highlight, HighlightArea, MarkSlot};
pub use hit::{Answers, LINE_REACH, Laid, Target, hit_rule};
pub use host_pixels::{
    Answer as PixelsAnswer, MAX_PENDING_PIXEL_BYTES, MAX_PIXEL_REQUESTS, MAX_PIXELS_AREA,
    MAX_PIXELS_SIDE, Pixels,
};
pub use page::{DrawnFor, Need, PageDrawer, PageDrawing, PageSource};
pub use place::{Drop, LEAVE_REACH, Mark, Place, SlideLayout};
pub use reading::Reading;
pub use style::{HandleShape, OverlayStyle};
pub use surface::{PageId, Surface};
pub use transform::{Arrangement, PageBox, SlideTransform, ZOOM_STEPS, Zoom};
