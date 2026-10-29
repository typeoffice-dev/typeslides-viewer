//! The focus ring: the outline the widget holding the keyboard focus is drawn with, one place
//! for every widget (viewer.md 「접근성」).
//!
//! The ring is drawn once a frame, after the screen, around the focused widget's rectangle: in
//! the accent colour, as wide as the text field's ring and outside the widget, so a screen
//! that composes widgets draws nothing for it. It is shown after the keyboard moved the focus
//! (Tab, the arrow keys) and hidden after a press, unless 「키보드 포커스 항상 표시」 is on;
//! then a press on a widget that takes the focus gives it the focus too, and the ring shows
//! there.

use egui::{Context, CornerRadius, Event, Id, Key, LayerId, Order, Stroke, StrokeKind};

use crate::palette::colors_of;
use crate::tokens::field::{RADIUS, RING};

/// Where the context keeps whether the keyboard moved the focus last.
fn by_keyboard_id() -> Id {
    Id::unique("slideglance-look-focus-by-keyboard")
}

/// Whether the focus ring is drawn now: the keyboard moved the focus last, or `always`.
#[must_use]
pub fn focus_shown(ctx: &Context, always: bool) -> bool {
    always || ctx.data(|d| d.get_temp::<bool>(by_keyboard_id()).unwrap_or(false))
}

/// Draws the focus ring around the widget holding the focus, after the frame's widgets; with
/// `always`, a press on a widget that takes the focus gives it the focus first.
pub fn focus_ring(ctx: &Context, always: bool) {
    let (keyed, pressed) = ctx.input(|i| {
        let keyed = i.events.iter().any(|e| {
            matches!(
                e,
                Event::Key {
                    key: Key::Tab
                        | Key::ArrowUp
                        | Key::ArrowDown
                        | Key::ArrowLeft
                        | Key::ArrowRight,
                    pressed: true,
                    ..
                }
            )
        });
        (keyed, i.pointer.any_pressed())
    });
    if keyed || pressed {
        ctx.data_mut(|d| d.insert_temp(by_keyboard_id(), keyed));
    }
    if always
        && let Some(clicked) = ctx.interaction_snapshot(|i| i.clicked)
        && ctx
            .read_response(clicked)
            .is_some_and(|r| r.sense.is_focusable())
    {
        ctx.memory_mut(|m| m.request_focus(clicked));
    }
    if !focus_shown(ctx, always) {
        return;
    }
    let Some(focused) = ctx.memory(|m| m.focused()) else {
        return;
    };
    let Some(response) = ctx.read_response(focused) else {
        return;
    };
    if !response.enabled() {
        return;
    }
    let painter = ctx.layer_painter(LayerId::new(Order::Foreground, by_keyboard_id()));
    let colors = colors_of(ctx);
    painter.rect_stroke(
        response.rect,
        CornerRadius::same(RADIUS),
        Stroke::new(RING, colors.accent),
        StrokeKind::Outside,
    );
}
