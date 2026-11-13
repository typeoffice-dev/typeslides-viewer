//! The scroll bars over a zoomed slide in the normal view (mockup 「뷰어 · 확대」 `.vw-sb`).

use egui::{CornerRadius, Id, Rect, Role, Sense, Ui, Vec2, WidgetInfo, pos2, vec2};
use slideglance_look::palette::colors;

/// The scroll bars over a zoomed slide larger than its area (mockup 「뷰어 · 확대」 `.vw-sb`): a
/// thumb along the bottom and one along the right for each direction the slide overhangs, as
/// long as the share of the slide the area shows; dragging a thumb scrolls the slide.
#[derive(Debug)]
pub struct SlideScrollBars {
    area: Rect,
    slide: Rect,
}

/// The thumbs' thickness, their space from the area's edges, the least length a thumb keeps,
/// and their corner radius (mockup `.vw-sb`: 8 wide, 3 from the edge, 4).
const BAR_WIDTH: f32 = 8.0;
const BAR_INSET: f32 = 3.0;
const BAR_LEAST: f32 = 24.0;
const BAR_RADIUS: u8 = 4;

impl SlideScrollBars {
    /// The bars of `slide` drawn into `area`, both in screen points.
    #[must_use]
    pub fn new(area: Rect, slide: Rect) -> Self {
        SlideScrollBars { area, slide }
    }

    /// Draws the bars; how far their drag scrolls the slide, in screen points of the slide.
    pub fn show(self, ui: &mut Ui) -> Vec2 {
        let (area, slide) = (self.area, self.slide);
        let mut scrolled = Vec2::ZERO;
        let along = |area_from: f32, area_len: f32, slide_from: f32, slide_len: f32| {
            let share = (area_len / slide_len).clamp(0.0, 1.0);
            let length = (area_len * share).max(BAR_LEAST).min(area_len);
            let offset = ((area_from - slide_from) / slide_len).clamp(0.0, 1.0 - share);
            (area_from + offset * area_len, length, slide_len / area_len)
        };
        if slide.width() > area.width() + 0.5 {
            let (from, length, k) = along(area.left(), area.width(), slide.left(), slide.width());
            let thumb = Rect::from_min_size(
                pos2(from, area.bottom() - BAR_INSET - BAR_WIDTH),
                vec2(length, BAR_WIDTH),
            );
            scrolled.x = bar(ui, thumb, "slideglance-viewer scroll x").x * k;
        }
        if slide.height() > area.height() + 0.5 {
            let (from, length, k) = along(area.top(), area.height(), slide.top(), slide.height());
            let thumb = Rect::from_min_size(
                pos2(area.right() - BAR_INSET - BAR_WIDTH, from),
                vec2(BAR_WIDTH, length),
            );
            scrolled.y = bar(ui, thumb, "slideglance-viewer scroll y").y * k;
        }
        scrolled
    }
}

/// One thumb at `thumb`; how far it was dragged.
fn bar(ui: &mut Ui, thumb: Rect, id: &str) -> Vec2 {
    let response = ui.interact(thumb, Id::unique(id), Sense::drag());
    ui.painter().rect_filled(
        thumb,
        CornerRadius::same(BAR_RADIUS),
        colors(ui).scroll_thumb,
    );
    response.widget_info(|| WidgetInfo::new(Role::ScrollBar));
    match response.dragged() {
        true => response.drag_delta(),
        false => Vec2::ZERO,
    }
}
