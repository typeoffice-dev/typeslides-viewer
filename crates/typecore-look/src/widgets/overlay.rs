//! The phone's drawer and sheet (viewer.md 「휴대폰 등급」): the slide list in a drawer from the
//! window's left and the notes in a sheet from its bottom, each over a backdrop. A press on the
//! backdrop closes either; the drawer also closes when swiped left, the sheet when its handle
//! is swiped down. Both paint to the screen's edges and keep their content out of the
//! safe-area insets (egui's content rect inside its viewport rect).

use egui::{
    Align2, Area, Context, CornerRadius, Id, Order, Rect, Response, Sense, Ui, UiBuilder, Vec2,
    pos2, vec2,
};

use crate::palette::colors_of;
use crate::tokens::dialog::BACKDROP;
use crate::tokens::touch;

/// What a drawer's or a sheet's user did this frame.
#[derive(Debug)]
pub struct OverlayResponse<R> {
    /// What its content returned.
    pub inner: R,
    /// Whether it was asked to close: a press outside it, or its swipe.
    pub closed: bool,
}

/// A drawer [`touch::DRAWER`] wide along the window's left, over its whole height (mockup
/// 「뷰어 휴대폰 · 슬라이드 목록 서랍」).
#[derive(Debug)]
pub struct Drawer {
    id: Id,
}

impl Drawer {
    #[must_use]
    pub fn new(id: Id) -> Self {
        Drawer { id }
    }

    /// Draws the drawer over everything, its content by `add`.
    pub fn show<R>(self, ctx: &Context, add: impl FnOnce(&mut Ui) -> R) -> OverlayResponse<R> {
        let below = ctx.viewport_rect();
        let safe = ctx.content_rect();
        let closed_outside = backdrop(ctx, self.id, below);
        let inset = (safe.left() - below.left()).max(0.0);
        let panel = Rect::from_min_size(below.min, vec2(touch::DRAWER + inset, below.height()));
        let inside = Rect::from_min_max(
            pos2(safe.left(), safe.top()),
            pos2(panel.right(), safe.bottom()),
        );
        let shown = Area::new(self.id.with("drawer"))
            .order(Order::Foreground)
            .fixed_pos(panel.min)
            .show(ctx, |ui| {
                let fill = colors_of(ctx).panel;
                ui.painter().rect_filled(panel, 0.0, fill);
                let response = ui.interact(panel, self.id.with("drag"), Sense::drag());
                let mut child = ui.new_child(UiBuilder::new().max_rect(inside));
                let inner = add(&mut child);
                let swiped = total_drag(ctx, self.id, &response).x <= -touch::SWIPE
                    && response.drag_stopped();
                (inner, swiped)
            })
            .inner;
        OverlayResponse {
            inner: shown.0,
            closed: closed_outside || shown.1,
        }
    }
}

/// A sheet along the window's bottom, as wide as the window, with its handle at the top and its
/// top corners round.
#[derive(Debug)]
pub struct Sheet {
    id: Id,
    height: f32,
}

impl Sheet {
    /// The sheet `id`, `height` points high with its handle.
    #[must_use]
    pub fn new(id: Id, height: f32) -> Self {
        Sheet { id, height }
    }

    /// Draws the sheet over everything, its content by `add`.
    pub fn show<R>(self, ctx: &Context, add: impl FnOnce(&mut Ui) -> R) -> OverlayResponse<R> {
        let screen = ctx.viewport_rect();
        let safe = ctx.content_rect();
        let closed_outside = backdrop(ctx, self.id, screen);
        let below = (screen.bottom() - safe.bottom()).max(0.0);
        let height = (self.height + below).min(screen.height());
        let shown = Area::new(self.id.with("sheet"))
            .order(Order::Foreground)
            .anchor(Align2::LEFT_BOTTOM, Vec2::ZERO)
            .show(ctx, |ui| {
                let rect = Rect::from_min_size(
                    pos2(screen.left(), screen.bottom() - height),
                    vec2(screen.width(), height),
                );
                let radius = CornerRadius {
                    nw: touch::SHEET_RADIUS,
                    ne: touch::SHEET_RADIUS,
                    sw: 0,
                    se: 0,
                };
                let p = colors_of(ctx);
                ui.painter().rect_filled(rect, radius, p.panel);
                ui.allocate_rect(rect, Sense::hover());
                let handle_band = Rect::from_min_size(rect.min, vec2(rect.width(), touch::TARGET));
                let bar = Rect::from_center_size(
                    pos2(rect.center().x, rect.top() + touch::HANDLE_TOP),
                    touch::SHEET_HANDLE,
                );
                ui.painter().rect_filled(
                    bar,
                    CornerRadius::same((touch::SHEET_HANDLE.y / 2.0) as u8),
                    p.ink_3,
                );
                let handle = ui.interact(handle_band, self.id.with("handle"), Sense::drag());
                let body = Rect::from_min_max(
                    pos2(safe.left().max(rect.left()), handle_band.bottom()),
                    pos2(safe.right().min(rect.right()), safe.bottom()),
                );
                let mut child = ui.new_child(UiBuilder::new().max_rect(body));
                let inner = add(&mut child);
                let swiped =
                    total_drag(ctx, self.id, &handle).y >= touch::SWIPE && handle.drag_stopped();
                (inner, swiped)
            })
            .inner;
        OverlayResponse {
            inner: shown.0,
            closed: closed_outside || shown.1,
        }
    }
}

/// The backdrop over `rect`; whether it was pressed.
fn backdrop(ctx: &Context, id: Id, rect: Rect) -> bool {
    Area::new(id.with("backdrop"))
        .order(Order::Middle)
        .fixed_pos(rect.min)
        .show(ctx, |ui| {
            ui.painter().rect_filled(rect, 0.0, BACKDROP);
            ui.interact(rect, id.with("backdrop press"), Sense::click())
                .clicked()
        })
        .inner
}

/// How far the drag of `response` has moved since it started, kept between frames.
fn total_drag(ctx: &Context, id: Id, response: &Response) -> Vec2 {
    let key = id.with("drag total");
    let mut total: Vec2 = ctx.data(|d| d.get_temp(key)).unwrap_or_default();
    if response.drag_started() {
        total = Vec2::ZERO;
    }
    if response.dragged() || response.drag_stopped() {
        total += response.drag_delta();
    }
    match response.drag_stopped() {
        true => ctx.data_mut(|d| d.remove::<Vec2>(key)),
        false => {
            ctx.data_mut(|d| d.insert_temp(key, total));
        }
    }
    total
}
