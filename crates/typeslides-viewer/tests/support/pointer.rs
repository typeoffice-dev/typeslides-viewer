//! A pointer on a harness: a press, moves and a release, a secondary click, and a line across a
//! slide, as the ink tests draw with.

use egui::{Event, Modifiers, PointerButton, Pos2, Rect};
use egui_kittest::Harness;

use super::Framed;

/// A press or a release of the primary button at `pos`.
pub fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// A secondary click at `at`: the button goes down and up in frames one after the other. A run
/// between them would add the frames a loaded machine asks for, and past the longest click the
/// release opens no menu.
pub fn secondary_press(h: &mut Harness<'static, Framed>, at: Pos2) {
    h.event(Event::PointerMoved(at));
    h.run();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    h.run();
}

/// A drag through `points`: a press, moves and a release in frames.
pub fn drag(h: &mut Harness<'static, Framed>, points: &[Pos2]) {
    h.event(Event::PointerMoved(points[0]));
    h.run();
    h.event(button(points[0], true));
    h.run();
    for p in &points[1..] {
        h.event(Event::PointerMoved(*p));
        h.step();
    }
    h.event(button(points[points.len() - 1], false));
    h.run();
}

/// A line across the slide `slide` at the share `y` of its height from the share `x0` to `x1` of
/// its width.
pub fn line(slide: Rect, x0: f32, x1: f32, y: f32) -> Vec<Pos2> {
    (0..=6)
        .map(|i| {
            let x = x0 + (x1 - x0) * i as f32 / 6.0;
            slide.min
                + egui::vec2(
                    x * slide.width(),
                    (y + 0.004 * (i % 2) as f32) * slide.height(),
                )
        })
        .collect()
}
