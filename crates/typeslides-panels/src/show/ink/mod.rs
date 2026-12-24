//! The pen's aids and the ink's geometry, shared by the show and an app's own drawing tools
//! (viewer.md 「펜 보조 기능」, 「잉크 편집」): straightening, smoothing and snapping
//! ([`aids`]), the ruler ([`ruler`]), the segment eraser's crossings ([`segments`]), shape
//! recognition ([`shapes`]), the ink select tool's handles and lasso ([`select`]) and the path of
//! a press a tool owns ([`path`]), where a slide's saved strokes stand ([`geometry`]), the
//! brushes and parts the strokes are kept with ([`kept`]), the saved strokes an app's tools hold
//! between frames ([`held`]), what an edit of the saved ink does to a slide's strokes ([`saved`])
//! and that edit done on what the tools hold ([`hand`]).

pub mod aids;
pub mod geometry;
pub mod hand;
pub mod held;
pub mod kept;
pub mod path;
pub mod ruler;
pub mod saved;
pub mod segments;
pub mod select;
pub mod shapes;
