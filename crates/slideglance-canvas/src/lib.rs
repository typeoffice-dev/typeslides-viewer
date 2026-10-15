//! The egui widget that draws a slide.
//!
//! View mode draws the slide. Edit mode also draws the selection, the caret and the resize
//! handles from the answers `slideglance-text` and `slideglance-layout` give, and turns pointer
//! and key input into edit intents it hands back to the caller. The widget has no panels, menus
//! or toolbars: the viewer wraps view mode in its UI and the editor wraps edit mode in its own.
