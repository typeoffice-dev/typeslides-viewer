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
//! through `slideglance_render::boxes`, words through `slideglance_text::editing`, drops in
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
//! [`DrawnSlide::element_at`], [`DrawnNotes`], [`Playing`], and the grid of previews: [`Grid`] with its [`GridState`],
//! [`GridOutput`], [`GridSize`], [`GridStyle`] and [`GridLayout`], and [`RowMotion`]. Edit mode ends at the
//! [`Intent`]s it hands back: turning one into source patches for the session is the host's.

// The drawing threads share a build's deck, and the deck model nests deep enough that the
// compiler checks it is `Send` and `Sync` past its default depth.
#![recursion_limit = "256"]

mod ahead;
mod canvas;
mod drawn;
mod edit;
mod fonts;
mod grid;
mod handle;
mod highlight;
mod hit;
mod layer_pixels;
mod motion;
mod notes;
mod place;
mod played;
mod reading;
mod style;
mod transform;

pub use ahead::{DRAWERS, DrawSource, IMAGE_BUDGET, Need};
pub use canvas::{
    AheadLimits, Canvas, CanvasOutput, CanvasState, Ghost, HANDLE_REACH, Mode, Overlay,
};
pub use drawn::{
    Ahead, CacheWork, CanvasError, DRAWN_LIMIT, DrawnSlide, PICTURE_BUDGET, SlideCache,
};
pub use edit::{
    Attach, Composition, Drag, Dragged, EditState, Editing, End, Flip, Handle, Intent, SITE_REACH,
    Side, Words,
};
pub use fonts::DeckFonts;
pub use grid::{
    GRID_CHOSEN_WIDTH, GRID_GAP, GRID_HOVER_WIDTH, GRID_NUMBER_BAND, GRID_NUMBER_GAP,
    GRID_NUMBER_TEXT, GRID_STILL_AFTER, GRID_TOP, Grid, GridCell, GridLayout, GridMove, GridOutput,
    GridSize, GridState, GridStyle,
};
pub use handle::ROTATION_REACH;
pub use highlight::{Highlight, HighlightArea};
pub use hit::{Answers, LINE_REACH, Target, hit_rule};
pub use motion::RowMotion;
pub use notes::{DrawnNotes, NOTES_LIMIT, NotesCache};
pub use place::{Drop, LEAVE_REACH, Mark, Place, SlideLayout};
pub use played::{
    MAX_LAYERS, PLAYED_BUDGET, PLAYED_SLOTS, PlayWork, PlayedCache, Playing, Prepared,
};
pub use reading::{Reading, slide_reading};
pub use slideglance_raster::ImageCache;
pub use slideglance_registry::layout::PlanKey;
pub use style::{HandleShape, OverlayStyle};
pub use transform::{SlideTransform, ZOOM_STEPS, Zoom};
