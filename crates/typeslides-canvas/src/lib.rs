//! A presentation's canvas: the shared canvas (`typecore_canvas::canvas::Canvas`) over the
//! deck's slides ([`Canvas`], drawn by a [`SlideDrawer`] and kept in the [`SlideCache`]), the
//! show's played slides ([`PlayedScene`], [`PlayedCache`]), the notes pane's notes on the shared
//! canvas ([`NotesCanvas`] over the [`NotesCache`]), the slides as an outline lists them
//! ([`OutlineCanvas`] over the [`OutlineCache`]), the notes page view's pages on the shared
//! canvas ([`NotesPageCanvas`] over the [`NotesPageCache`]), the slide master view's pages on
//! the shared canvas ([`MasterPageCanvas`] over the [`MasterPageCache`]), the page of the notes
//! master view and of the handout master view ([`PageMasterCanvas`] over the
//! [`PageMasterCache`]), the pictures of the deck's slide layouts ([`LayoutPictures`]), the
//! slide's reading order and layout, and the state a presentation keeps beside the canvas's own
//! ([`CanvasState`]). A slide a build redrew is dropped from what the canvas keeps
//! ([`CanvasState::invalidate`], fed by the session's drawn changes) and drawn again; every other
//! slide is reused. Edit mode and its intents, the picture cache and its drawing threads are the
//! shared canvas's, imported from `typecore_canvas`.
//!
//! # Embedding API
//!
//! An app that draws its own interface and shows slides in areas of it (`typeslides-embed`,
//! `docs/design/embedding.md` in typeslides-builder) uses these, kept across releases and
//! changed only with an entry in this crate's `CHANGELOG.md`: [`Canvas`], [`CanvasState`],
//! [`SlideCache`], [`DrawnSlide`], [`DrawnNotes`], and [`Playing`], with the shared canvas's
//! `CanvasOutput`, `Mode`, `Highlight`, `HighlightArea`, `Overlay`, `OverlayStyle`,
//! `HandleShape`, `PageTransform` and `Zoom` from `typecore_canvas`. Edit mode ends at the
//! intents it hands back: turning one into source patches for the session is the host's.

// The drawing threads share a build's deck, and the deck model nests deep enough that the
// compiler checks it is `Send` and `Sync` past its default depth.
#![recursion_limit = "256"]

use typecore_canvas::canvas;

mod cover;
mod fonts;
mod layer_pixels;
mod layouts;
mod master_page;
mod notes;
mod notes_page;
mod outline;
mod page_master;
mod played;
mod slide_cache;
mod slide_drawn;
mod slide_error;
mod slide_layout;
mod slide_reading;
mod slide_state;
mod slide_surface;
mod template_parts;
mod wrap;
pub use template_parts::changed_template_parts;

pub use fonts::DeckFonts;
pub use layouts::{LAYOUT_SIZES_KEPT, LayoutPictures, LayoutWork};
pub use master_page::{
    MasterListWork, MasterPageCache, MasterPageCanvas, MasterPageDrawer, MasterPageState,
};
pub use notes::{DrawnNotes, NotesCache, NotesCanvas, NotesPaneDrawer, NotesState};
pub use notes_page::{NotesPageCache, NotesPageCanvas, NotesPageDrawer, NotesPageState};
pub use outline::{OutlineCache, OutlineCanvas, OutlineDrawer, OutlineState};
pub use page_master::{PageMasterCache, PageMasterCanvas, PageMasterDrawer, PageMasterState};
pub use played::{
    MAX_LAYERS, PLAYED_BUDGET, PLAYED_SLOTS, PlayWork, PlayedCache, PlayedScene, Playing,
};
pub use slide_cache::SlideCache;
pub use slide_drawn::{DrawSource, DrawnSlide, SlideDrawer};
pub use slide_error::SlideError;
pub use slide_layout::slide_layout;
pub use slide_reading::{ElementReading, elements_read, slide_reading};
pub use slide_state::CanvasState;
pub use slide_surface::SlideSurface;
pub use typecore_raster::ImageCache;
pub use typecore_registry::layout::PlanKey;
pub use typeslides_playback::Skipped;

/// The slide widget over a deck's slides drawn with a build's options ([`SlideDrawer`]), its
/// drawings kept in the [`SlideCache`].
pub type Canvas<'a> = canvas::Canvas<'a, SlideDrawer<'a>, SlideCache>;

/// The canvas's own state over the [`SlideCache`].
pub type PageState = canvas::PageState<SlideCache>;
