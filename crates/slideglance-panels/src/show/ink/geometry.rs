//! Where a slide's saved strokes stand: their points in EMU as slide pixels, and how far a press
//! picks one.

use egui::{Pos2, pos2};
use slideglance_model::deck::Deck;
use slideglance_model::ink::InkTrace;
use slideglance_render::slide_size;

/// How far from a stroke a press picks it, in slide pixels (3 pt at 96 dpi).
pub const PICK_REACH_PX: f32 = 4.0;

/// EMU per slide pixel.
pub const EMU_PER_PX: f64 = 9525.0;

/// The points of `trace` in slide pixels.
#[must_use]
pub fn px_points(trace: &InkTrace) -> Vec<Pos2> {
    trace
        .points
        .iter()
        .map(|p| pos2((p.x / EMU_PER_PX) as f32, (p.y / EMU_PER_PX) as f32))
        .collect()
}

/// The height of the slides of `deck`, in EMU.
#[must_use]
pub fn slide_height_emu(deck: &Deck) -> f64 {
    slide_size(deck).1 * EMU_PER_PX
}
