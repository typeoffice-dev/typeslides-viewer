//! Where an input method's candidates stand: the rectangle the canvas hands the platform each
//! frame (`IMEOutput::cursor_rect`) is the box of the caret that `slideglance-text` answers for
//! the words being edited, put on the screen by the slide's transform, and the caret the
//! overlay draws stands in the same box. This holds at 50, 100 and 200 percent, with the slide
//! scrolled, in a turned body and in the three vertical writings, on a display of one and of
//! two physical pixels a point (the desktop shell scales the rectangle by that density) and
//! with a page zoom (the web shell moves its text agent to the rectangle's centre times the
//! zoom, kept within the canvas). While a composition stands without a clause being converted
//! the candidates follow the caret drawn after it.

mod common;
mod harness;

use egui::{Event, ImeEvent, Modifiers, Pos2, Rect, vec2};
use egui_kittest::Harness;
use harness::{State, click, edit_drawing, elements, harness_dense, state_of};
use slideglance_canvas::{Intent, Mode};
use slideglance_draw::{NodeKey, Rect as SlideRect};
use typecore_canvas::Answers;
use typecore_canvas::Zoom;

/// A slide px is 1/96 in; a centimetre is 96 / 2.54 px.
const PX_PER_CM: f64 = 96.0 / 2.54;

/// The bodies of the composing deck's first slide, by the centre of the frame they are written
/// with, in cm: a plain one, one turned 30 degrees, and the three vertical writings.
const BODIES: [(&str, f64, f64); 5] = [
    ("free", 5.5, 2.5),
    ("turned", 6.0, 7.25),
    ("eavert", 26.0, 5.0),
    ("vert", 29.0, 5.0),
    ("vert270", 32.0, 5.0),
];

const ZOOMS: [f32; 3] = [0.5, 1.0, 2.0];

/// The element whose box's centre is nearest the slide point `(x, y)` (cm).
fn body_at(s: &State, x: f64, y: f64) -> NodeKey {
    let (x, y) = (x * PX_PER_CM, y * PX_PER_CM);
    elements(s)
        .into_iter()
        .min_by(|a, b| {
            let d = |r: &SlideRect| {
                let (dx, dy) = (r.x + r.width / 2.0 - x, r.y + r.height / 2.0 - y);
                dx * dx + dy * dy
            };
            d(&a.1).total_cmp(&d(&b.1))
        })
        .map(|(key, _)| key)
        .unwrap()
}

/// The screen box of the caret `slideglance-text` answers for the words being edited, put on
/// the screen by the transform the canvas reported this frame.
fn answered_caret(h: &Harness<'static, State>) -> Rect {
    let s = h.state();
    let words = s.canvas.edit.editing.as_ref().expect("words edited");
    let drawn = edit_drawing(s);
    let body = drawn.body(&words.key, words.cell).expect("a body");
    let caret = body.caret(words.cursor.pos).expect("a caret");
    let t = s.transform.unwrap();
    Rect::from_two_pos(
        t.to_screen(caret.from.x, caret.from.y),
        t.to_screen(caret.to.x, caret.to.y),
    )
}

fn close(a: Rect, b: Rect) -> bool {
    (a.min - b.min).length() < 0.01 && (a.max - b.max).length() < 0.01
}

/// The rectangle handed to the platform this frame.
fn handed(h: &Harness<'static, State>) -> Rect {
    h.output()
        .platform_output
        .ime
        .expect("the input method asked for")
        .cursor_rect
}

/// The caret the overlay drew this frame, as a box.
fn drawn_caret(h: &Harness<'static, State>) -> Rect {
    let [a, b] = h.state().overlay.caret.expect("a caret drawn");
    Rect::from_two_pos(a, b)
}

/// Shows the slide at `zoom` scrolled so the slide point `(x, y)` (cm) stands in the middle of
/// the screen, as far as the slide reaches.
fn show_at(h: &mut Harness<'static, State>, zoom: f32, x: f64, y: f64) {
    let screen = h.ctx.content_rect();
    let s = h.state_mut();
    s.canvas.zoom = Zoom::Scale(zoom);
    s.canvas.pan = vec2(
        (x * PX_PER_CM) as f32 * zoom - screen.width() / 2.0,
        (y * PX_PER_CM) as f32 * zoom - screen.height() / 2.0,
    );
    h.run();
}

/// Presses on the middle of the second character of `key`'s first paragraph.
fn press_into(h: &mut Harness<'static, State>, key: &NodeKey) {
    let s = h.state();
    let drawn = edit_drawing(s);
    let boxes = drawn.text().char_boxes();
    let c = boxes
        .iter()
        .find(|c| c.key == key.as_str() && c.char.paragraph == 0 && c.char.offset == 1)
        .expect("a second character");
    let at: Pos2 = s.transform.unwrap().to_screen(
        c.rect.x + c.rect.width / 2.0,
        c.rect.y + c.rect.height / 2.0,
    );
    click(h, at, Modifiers::NONE);
    h.run();
}

/// Every body at every zoom, on a display of `pixels_per_point` and at the page zoom
/// `page_zoom`.
fn candidates_follow_the_caret(pixels_per_point: f32, page_zoom: f32) {
    let mut h = harness_dense(
        state_of("tests/composing", Mode::Edit, 0, true),
        pixels_per_point,
    );
    h.ctx.set_zoom_factor(page_zoom);
    h.run();
    for (name, x, y) in BODIES {
        let key = body_at(h.state(), x, y);
        for zoom in ZOOMS {
            let case =
                format!("{name} at {zoom}, {pixels_per_point} px a point, page zoom {page_zoom}");
            // Leave any words edited before, then enter these.
            h.state_mut().canvas.edit.editing = None;
            show_at(&mut h, zoom, x, y);
            press_into(&mut h, &key);
            assert_eq!(
                h.state()
                    .canvas
                    .edit
                    .editing
                    .as_ref()
                    .map(|w| w.key.clone()),
                Some(key.clone()),
                "{case}: the words entered"
            );
            // Scrolled again so the caret stands in the middle of the screen, as far as the
            // slide reaches: the candidates follow the scroll.
            let middle = h.ctx.content_rect().center();
            let off = answered_caret(&h).center() - middle;
            let pan = h.state().canvas.pan;
            h.state_mut().canvas.pan = pan + off;
            h.run();
            let answered = answered_caret(&h);
            assert!(
                answered.width() > 0.0 || answered.height() > 0.0,
                "{case}: a caret answered"
            );
            assert!(
                close(handed(&h), answered),
                "{case}: candidates at {:?}, caret answered at {answered:?}",
                handed(&h)
            );
            assert!(
                close(drawn_caret(&h), answered),
                "{case}: caret drawn at {:?}, answered at {answered:?}",
                drawn_caret(&h)
            );
            // The web shell keeps its text agent within the canvas: a caret on the screen is
            // where it goes, not clamped somewhere else.
            assert!(
                h.ctx.content_rect().contains(handed(&h).center()),
                "{case}: {:?} on the screen",
                handed(&h)
            );
            // A composition without a clause: the candidates go to the caret drawn after it.
            let before = handed(&h);
            h.event(Event::Ime(ImeEvent::Preedit {
                text: "가나".into(),
                active_range_chars: None,
            }));
            h.run();
            assert!(
                close(handed(&h), drawn_caret(&h)),
                "{case}: composing, candidates at {:?}, caret drawn at {:?}",
                handed(&h),
                drawn_caret(&h)
            );
            assert!(
                !close(handed(&h), before),
                "{case}: moved with the composition"
            );
            // Scrolled while composing: both move together.
            let composed = handed(&h);
            let pan = h.state().canvas.pan;
            h.state_mut().canvas.pan = pan + vec2(13.0, 7.0);
            h.run();
            if h.state().canvas.pan != pan {
                assert!(
                    close(handed(&h), drawn_caret(&h)),
                    "{case}: scrolled, candidates at {:?}, caret drawn at {:?}",
                    handed(&h),
                    drawn_caret(&h)
                );
            }
            let scrolled = handed(&h);
            assert!(
                zoom < 1.5 || !close(scrolled, composed),
                "{case}: a slide larger than its space scrolls"
            );
            // The input method's own cancel leaves the words as they were.
            h.event(Event::Ime(ImeEvent::Preedit {
                text: String::new(),
                active_range_chars: None,
            }));
            h.run();
            assert!(
                h.state()
                    .intents
                    .iter()
                    .all(|i| !matches!(i, Intent::Replace { .. })),
                "{case}: nothing written"
            );
        }
    }
}

#[test]
fn the_candidates_stand_at_the_caret_at_every_zoom_in_turned_and_vertical_words() {
    candidates_follow_the_caret(1.0, 1.0);
}

#[test]
fn the_candidates_stand_at_the_caret_on_a_dense_display() {
    candidates_follow_the_caret(2.0, 1.0);
}

#[test]
fn the_candidates_stand_at_the_caret_under_a_page_zoom() {
    candidates_follow_the_caret(1.0, 1.5);
}
