//! The app's own widgets: the font groups table of the fonts settings and the scroll bars of
//! the page area, built from the look's tokens and widgets.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the app's component module draws its widgets with egui itself, as typecore-look does"
)]

pub mod font_table;
pub mod scroll_bars;
