//! The egui widget that draws a slide.
//!
//! View mode draws the slide ([`Canvas`] in [`Mode::View`]) and reports the element under the
//! pointer. Edit mode also draws the selection, the caret, what an IME is composing and the
//! resize handles, and turns pointer and key input into [`Intent`]s it hands back to the
//! caller, which changes the deck through its session. Every answer is read off the drawing:
//! element boxes and the element under a point from `slideglance_render::boxes`, the places
//! between characters from the character boxes `slideglance-text` reads ([`BodyText`]). The
//! widget has no panels, menus or toolbars: the viewer wraps view mode in its UI and the
//! editor wraps edit mode in its own.

mod canvas;
mod drawn;
mod edit;
mod fonts;
mod handle;
mod text;
mod transform;

pub use canvas::{Canvas, CanvasOutput, CanvasState, HANDLE_REACH, Mode, Overlay};
pub use drawn::{CanvasError, DRAWN_LIMIT, DrawnSlide, PICTURE_BUDGET, SlideCache};
pub use edit::{Drag, EditState, Handle, Intent, Selection, TextEditing, body_at};
pub use fonts::DeckFonts;
pub use text::{Body, BodyText, TextPos, TextRange};
pub use transform::{SlideTransform, Zoom};
