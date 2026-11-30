//! What every document canvas shares, whatever the product: the egui widget that draws a page
//! in view, read and edit mode ([`Canvas`], with its state [`PageState`]), edit mode's state and
//! the intents it hands back ([`edit`]), the words of an input method drawn before they are
//! built ([`composed`]), the picture cache of the pages drawn and its drawing threads
//! ([`PageCache`], [`ahead`]), the surface a product lends the canvas (its pages, their keys and
//! how they are arranged), the map from a page to the screen, the look of edit mode's overlay
//! and the handles it draws, where a dragged element goes in a laid-out page, what a screen
//! reader reads of a page, and the font chain a document's words are drawn with. A product
//! gives the canvas its pages ([`PageDrawer`] and [`Surface`]) and the store of their drawings
//! ([`PageStore`]); a page it plays is a [`Scene`].

pub mod ahead;
pub mod canvas;
pub mod composed;
pub mod drag_tip;
pub mod drawn;
pub mod edit;
pub mod error;
pub mod fonts;
pub mod handle;
pub mod highlight;
pub mod hit;
pub mod host_pixels;
pub mod linked_marks;
pub mod page;
pub mod place;
pub mod pointed;
pub mod reach;
pub mod reading;
pub mod scene;
pub mod style;
pub mod surface;
pub mod transform;
pub mod view_lines;

pub use ahead::{DRAWERS, IMAGE_BUDGET};
pub use canvas::{
    AheadLimits, Canvas, CanvasOutput, Ghost, HANDLE_REACH, Mode, Overlay, PageState,
};
pub use composed::ComposeWork;
pub use drag_tip::{DragTip, TipLabels};
pub use drawn::{Ahead, CacheWork, DRAWN_LIMIT, PICTURE_BUDGET, PageCache, PageStore};
pub use edit::{
    Asked, Attach, Composer, Composition, Drag, Dragged, EditState, Editing, Ended, Ending, Flip,
    GUIDE_REACH, Grid, Intent, LinkKind, LinkedText, Retouched, SCALE_STEP, SITE_REACH,
    SMART_OVERHANG, SMART_REACH, Settled, SmartLine, Steps, Trigger, UNSETTLED_LIMIT, Unsettled,
    UnsettledEdits, Words, trigger_of,
};
pub use error::CanvasError;
pub use fonts::FontChain;
pub use handle::{End, Handle, ROTATION_REACH, Side};
pub use highlight::{Highlight, HighlightArea, MarkSlot};
pub use hit::{Answers, LINE_REACH, Laid, Target, hit_rule};
pub use host_pixels::{
    Answer as PixelsAnswer, MAX_PENDING_PIXEL_BYTES, MAX_PIXEL_REQUESTS, MAX_PIXELS_AREA,
    MAX_PIXELS_SIDE, Pixels,
};
pub use linked_marks::LinkedMark;
pub use page::{DrawnFor, Need, PageDrawer, PageDrawing, PageSource};
pub use place::{Drop, LEAVE_REACH, Mark, Place, SlideLayout};
pub use reading::Reading;
pub use scene::{Prepared, Scene};
pub use style::{HandleShape, OverlayStyle};
pub use surface::{PageId, Surface};
pub use transform::{Arrangement, PageBox, SlideTransform, ZOOM_STEPS, Zoom};
pub use view_lines::{Guide, MIN_GAP, ViewLines, gridline_step};
