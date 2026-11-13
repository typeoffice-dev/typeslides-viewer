//! The status bar's right group ends at the bar's right end in every pass, also in a frame whose
//! passes draw it at different widths (viewer.md 「창 구성」 좁은 창: the right group always shows
//! whole). The viewer's first frame after a presentation opens is such a frame: its first pass
//! draws the zoom control's dash and its second the scale the canvas fitted in between.
#![cfg(not(target_arch = "wasm32"))]

use std::cell::Cell;

use egui::epaint::ClippedShape;
use egui::{Color32, Context, FullOutput, RawInput, Rect, Sense, Shape, pos2, vec2};
use slideglance_look::widgets::{Surface, WindowLayout};

/// A colour nothing of the look paints, to find the group's mark among the shapes.
const MARK: Color32 = Color32::from_rgb(1, 2, 3);
const SCREEN: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(800.0, 300.0));

/// One frame of a window with a status bar whose right group is a mark as wide as `width` says
/// for each pass (counted from 0 over the context's life); where the frame painted the mark.
fn frame(ctx: &Context, passes: &Cell<u32>, width: impl Fn(u32) -> f32) -> (Rect, FullOutput) {
    let input = RawInput {
        screen_rect: Some(SCREEN),
        ..RawInput::default()
    };
    let output = ctx.run_ui(input, |ui| {
        let pass = passes.get();
        passes.set(pass + 1);
        let mut layout = WindowLayout::new(ui, "ends");
        layout.status_bar(
            |_| {},
            |ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(width(pass), 10.0), Sense::hover());
                ui.painter().rect_filled(rect, 0, MARK);
            },
        );
        layout.body(Surface::Workspace, |_| {});
    });
    // The part of the mark that is painted: its rectangle inside its clip rectangle.
    let marks: Vec<Rect> = output
        .shapes
        .iter()
        .filter_map(
            |ClippedShape {
                 shape, clip_rect, ..
             }| match shape {
                Shape::Rect(r) if r.fill == MARK => Some(r.rect.intersect(*clip_rect)),
                _ => None,
            },
        )
        .collect();
    assert_eq!(marks.len(), 1, "the frame paints the mark once: {marks:?}");
    (marks[0], output)
}

#[test]
fn the_right_group_ends_at_the_bars_right_end_when_its_width_changes_between_two_passes() {
    // The place of a 29 point group in a bar that has always drawn it that wide.
    let (steady_ctx, steady_passes) = (Context::default(), Cell::new(0));
    frame(&steady_ctx, &steady_passes, |_| 29.0)
        .1
        .textures_delta
        .clear();
    let (steady, mut out) = frame(&steady_ctx, &steady_passes, |_| 29.0);
    out.textures_delta.clear();
    assert_eq!(steady.width(), 29.0);

    // The first frame of a bar whose first pass draws 12 points and every later one 29: its
    // second pass is the frame's last (two passes a frame), drawn from the first one's width.
    let (ctx, passes) = (Context::default(), Cell::new(0));
    let width = |pass| if pass == 0 { 12.0 } else { 29.0 };
    let (first, mut out) = frame(&ctx, &passes, width);
    out.textures_delta.clear();
    assert_eq!(passes.get(), 2, "the first frame takes two passes");
    assert!(
        (first.right() - steady.right()).abs() < 0.01 && first.width() == 29.0,
        "the first frame paints the group at {first:?}, its place is {steady:?}"
    );
    // The frame after it is asked for, and lays the group out at its width in one pass.
    let asked = out
        .viewport_output
        .values()
        .any(|v| v.repaint_delay.is_zero());
    assert!(
        asked,
        "the frame whose last pass was refused asks for the next one"
    );
    let (second, mut out) = frame(&ctx, &passes, width);
    out.textures_delta.clear();
    assert_eq!(passes.get(), 3);
    assert_eq!(second, steady);
}
