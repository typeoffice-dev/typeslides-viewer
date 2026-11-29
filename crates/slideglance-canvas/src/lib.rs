//! The egui widget that draws a slide.
//!
//! One [`Canvas`] serves both modes: view mode draws the slide and reports the element whose
//! box is under the pointer; edit mode draws the same picture from a drawing that also records
//! each element's edit geometry, and adds the selection (presses picked by each element's
//! outline under the hit rule, ⇧ and ⌘ presses, a drag rectangle, Tab, ⌘A), its turned boxes
//! with their resize, rotation and adjust handles and a connector's ends, the picture of what a
//! drag moves, stretches or turns, and the words being edited with their caret, selection and
//! composition, the container, insertion line or cell a drop in the slide's layout would take
//! ([`SlideLayout`], given with [`Canvas::layout`]), and turns pointer, key and input method
//! events into [`Intent`]s it hands back
//! to the caller, which changes the deck through its session. Both modes zoom by ⌘+, ⌘− and ⌘0
//! and scroll a zoomed slide. A slide a build redrew is dropped from what the canvas keeps
//! ([`CanvasState::invalidate`], fed by the session's drawn changes) and drawn again; every
//! other slide is reused. A view-mode canvas drawn ahead ([`Canvas::ahead`]) and the screens
//! around it ask for their pictures and the ones next to them, which threads draw off the UI
//! frame ([`SlideCache::pump`], [`DrawSource`]) while the screen shows a picture of the slide
//! at another size or nothing. Every answer is read off the drawing: boxes and edit geometry
//! through `typecore_render::boxes`, words through `typecore_text::editing`, drops in
//! a layout through `slideglance_layout::Laid`; the canvas
//! measures nothing a second way. The widget has no panels, menus or toolbars: the viewer
//! wraps view mode in its UI and the editor wraps edit mode in its own.
//!
//! # Embedding API
//!
//! An app that draws its own interface and shows slides in areas of it (`slideglance-embed`,
//! `docs/design/embedding.md` in slideglance-builder) uses these, kept across releases and
//! changed only with an entry in this crate's `CHANGELOG.md`: [`Canvas`], [`CanvasState`],
//! [`CanvasOutput`], [`Mode`], [`Highlight`] and [`HighlightArea`], [`Overlay`] and
//! [`OverlayStyle`] with [`HandleShape`], [`SlideTransform`], [`Zoom`], [`SlideCache`],
//! [`DrawnSlide`] with its [`DrawnSlide::element_box`], [`DrawnSlide::element`] and
//! [`DrawnSlide::element_at`], [`DrawnNotes`], and [`Playing`]. Edit mode ends at the
//! [`Intent`]s it hands back: turning one into source patches for the session is the host's.

// The drawing threads share a build's deck, and the deck model nests deep enough that the
// compiler checks it is `Send` and `Sync` past its default depth.
#![recursion_limit = "256"]

mod ahead;
mod canvas;
mod composed;
mod drag_tip;
mod drawn;
mod edit;
mod fonts;
mod handle;
mod highlight;
mod hit;
mod host_pixels;
mod layer_pixels;
mod layouts;
mod linked_marks;
mod notes;
mod place;
mod played;
mod pointed;
mod reading;
mod slide_layout;
mod slide_reading;
mod style;
mod surface;
mod transform;
mod view_lines;

pub use ahead::{DRAWERS, DrawSource, IMAGE_BUDGET, Need};
pub use canvas::{
    AheadLimits, Canvas, CanvasOutput, CanvasState, Ghost, HANDLE_REACH, Mode, Overlay,
};
pub use composed::ComposeWork;
pub use drag_tip::{DragTip, TipLabels};
pub use drawn::{
    Ahead, CacheWork, CanvasError, DRAWN_LIMIT, DrawnSlide, PICTURE_BUDGET, SlideCache,
};
pub use edit::{
    Asked, Attach, Composer, Composition, Drag, Dragged, EditState, Editing, End, Ended, Ending,
    Flip, GUIDE_REACH, Grid, Handle, Intent, LinkKind, LinkedText, Retouched, SCALE_STEP,
    SITE_REACH, SMART_OVERHANG, SMART_REACH, Settled, Side, SmartLine, Steps, Trigger,
    UNSETTLED_LIMIT, Unsettled, UnsettledEdits, Words, trigger_of,
};
pub use fonts::DeckFonts;
pub use handle::ROTATION_REACH;
pub use highlight::{Highlight, HighlightArea, MarkSlot};
pub use hit::{Answers, LINE_REACH, Target, hit_rule};
pub use host_pixels::{
    Answer as PixelsAnswer, MAX_PENDING_PIXEL_BYTES, MAX_PIXEL_REQUESTS, MAX_PIXELS_AREA,
    MAX_PIXELS_SIDE, Pixels,
};
pub use layouts::{LAYOUT_SIZES_KEPT, LayoutPictures, LayoutWork};
pub use linked_marks::LinkedMark;
pub use notes::{DrawnNotes, NOTES_LIMIT, NotesCache};
pub use place::{Drop, LEAVE_REACH, Mark, Place, SlideLayout};
pub use played::{
    MAX_LAYERS, PLAYED_BUDGET, PLAYED_SLOTS, PlayWork, PlayedCache, Playing, Prepared,
};
pub use reading::Reading;
pub use slide_layout::slide_layout;
pub use slide_reading::slide_reading;
pub use slideglance_playback::Skipped;
pub use slideglance_raster::ImageCache;
pub use style::{HandleShape, OverlayStyle};
pub use surface::{PageId, SlideSurface, Surface};
pub use transform::{Arrangement, PageBox, SlideTransform, ZOOM_STEPS, Zoom};
pub use typecore_registry::layout::PlanKey;
pub use view_lines::{Guide, MIN_GAP, ViewLines, gridline_step};
