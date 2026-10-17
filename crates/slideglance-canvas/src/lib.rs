//! The egui widget that draws a slide.
//!
//! One [`Canvas`] serves both modes: view mode draws the slide and reports the element under
//! the pointer; edit mode draws the same picture and hit tests the same boxes, and adds the
//! selected element's box and resize handles and turns pointer and key input into
//! [`Intent`]s it hands back to the caller, which changes the deck through its session. A
//! slide a build redrew is dropped from what the canvas keeps ([`CanvasState::invalidate`],
//! fed by the session's drawn changes) and drawn again; every other slide is reused. Every
//! answer is read off the drawing through `slideglance_render::boxes`; the canvas measures
//! nothing a second way. The widget has no panels, menus or toolbars: the viewer wraps view
//! mode in its UI and the editor wraps edit mode in its own.

mod canvas;
mod drawn;
mod edit;
mod fonts;
mod handle;
mod transform;

pub use canvas::{Canvas, CanvasOutput, CanvasState, HANDLE_REACH, Mode, Overlay};
pub use drawn::{CacheWork, CanvasError, DRAWN_LIMIT, DrawnSlide, PICTURE_BUDGET, SlideCache};
pub use edit::{Drag, EditState, Handle, Intent};
pub use fonts::DeckFonts;
pub use transform::{SlideTransform, Zoom};
