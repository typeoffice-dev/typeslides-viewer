//! A pane keeps the size it is given whatever its content asks, and the body takes exactly what
//! the panes leave (viewer.md 「창 구성」 좁은 창): content wider than a right pane or taller than
//! a bottom one is clipped at the pane's edge and never moves the pane's inner edge into the body.
#![cfg(not(target_arch = "wasm32"))]

use std::cell::Cell;

use egui::{Context, RawInput, Rect, Sense, Vec2, pos2, vec2};
use slideglance_look::widgets::{Edge, Surface, WindowLayout};

const SCREEN: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(800.0, 600.0));
const PANE: f32 = 300.0;

/// The body's rect in a window with a pane of `PANE` points at `edge` whose content is
/// `content` large, after the frames it takes to settle.
fn body_beside(edge: Edge, content: Vec2) -> Rect {
    let ctx = Context::default();
    let body = Cell::new(Rect::NOTHING);
    for _ in 0..4 {
        let input = RawInput {
            screen_rect: Some(SCREEN),
            ..RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let mut layout = WindowLayout::new(ui, "pane sizes");
            layout.pane(edge, PANE, Surface::Pane, |ui| {
                ui.allocate_exact_size(content, Sense::hover());
            });
            layout.body(Surface::Workspace, |ui| body.set(ui.max_rect()));
        });
        // No painter takes the frame's textures here.
        output.textures_delta.clear();
    }
    body.get()
}

#[test]
fn a_right_pane_too_wide_for_its_content_leaves_the_body_its_width() {
    let fits = body_beside(Edge::Right, vec2(100.0, 20.0));
    let wide = body_beside(Edge::Right, vec2(PANE + 120.0, 20.0));
    assert_eq!(
        wide.right(),
        fits.right(),
        "the body ends where the pane begins"
    );
    assert!(fits.right() <= SCREEN.right() - PANE, "{fits:?}");
}

#[test]
fn a_bottom_pane_too_tall_for_its_content_leaves_the_body_its_height() {
    let fits = body_beside(Edge::Bottom, vec2(20.0, 100.0));
    let tall = body_beside(Edge::Bottom, vec2(20.0, PANE + 120.0));
    assert_eq!(
        tall.bottom(),
        fits.bottom(),
        "the body ends where the pane begins"
    );
    assert!(fits.bottom() <= SCREEN.bottom() - PANE, "{fits:?}");
}
