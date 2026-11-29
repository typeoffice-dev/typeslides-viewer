//! Read mode through the widget: a press selects one element and hands back its key, a press
//! on drawn characters anchors words and a drag selects them, a double click selects a word,
//! ⌘A inside words selects all of them, Escape clears words then the element, and nothing a
//! press, a drag or a key does ever asks to move, resize or write.

mod common;
mod harness;

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use harness::{
    State, click, edit_drawing, frame, harness_covered, harness_of, harness_stepping, off_words,
    state,
};
use slideglance_canvas::{Editing, Intent, Mode};
use slideglance_draw::NodeKey;
use typecore_canvas::Answers;
use typecore_text::editing::TextPos;

fn note() -> NodeKey {
    NodeKey::new("words/1").unwrap()
}

/// The screen point at `fraction` across the drawn character `offset` of the note's
/// paragraph `paragraph`, half way down it.
fn on_char(s: &State, paragraph: usize, offset: usize, fraction: f64) -> Pos2 {
    let drawn = edit_drawing(s);
    let c = drawn
        .text()
        .char_boxes()
        .into_iter()
        .find(|c| {
            c.key == note().as_str() && c.char.paragraph == paragraph && c.char.offset == offset
        })
        .unwrap();
    s.transform.unwrap().to_screen(
        c.rect.x + c.rect.width * fraction,
        c.rect.y + c.rect.height / 2.0,
    )
}

fn read() -> Harness<'static, State> {
    let mut h = harness_of(state(Mode::Read, 0, false));
    h.run();
    h
}

fn key(h: &mut Harness<'static, State>, k: Key, modifiers: Modifiers) {
    h.event(Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    });
    h.run();
}

/// Whether any intent asked to change the deck.
fn changes(intents: &[Intent]) -> bool {
    intents
        .iter()
        .any(|i| !matches!(i, Intent::Select(_) | Intent::Text(_)))
}

fn selected_text(h: &Harness<'static, State>) -> Option<String> {
    let drawn = edit_drawing(h.state());
    h.state().canvas.edit.selected_text(&*drawn)
}

#[test]
fn a_press_selects_the_element_and_a_press_on_nothing_clears_it() {
    let mut h = read();
    let at = off_words(h.state(), &note());
    click(&mut h, at, Modifiers::NONE);
    assert_eq!(h.state().intents, [Intent::Select(vec![note()])]);
    assert_eq!(h.state().overlay.outlines.len(), 1, "the selection outline");
    assert!(h.state().overlay.handles.is_empty(), "no handles to read");
    assert_eq!(h.state().canvas.edit.drag, None, "nothing is moved");
    let nothing = h.state().transform.unwrap().to_screen(640.0, 690.0);
    click(&mut h, nothing, Modifiers::NONE);
    assert_eq!(h.state().intents.last(), Some(&Intent::Select(Vec::new())));
    assert!(!changes(&h.state().intents));
}

#[test]
fn a_drag_over_words_selects_them_and_no_caret_is_drawn() {
    let mut h = read();
    let from = on_char(h.state(), 1, 0, 0.1);
    let to = on_char(h.state(), 1, 4, 0.9);
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    h.hover_at(to);
    h.run();
    h.drop_at(to);
    h.run();
    let w = h.state().canvas.edit.editing.clone().unwrap();
    assert_eq!(
        (w.selection().start, w.selection().end),
        (TextPos::new(1, 0), TextPos::new(1, 5))
    );
    assert_eq!(h.state().overlay.selection.len(), 1);
    assert_eq!(h.state().overlay.caret, None);
    assert_eq!(selected_text(&h).as_deref(), Some("Costs"));
    assert_eq!(
        h.state().intents,
        [
            Intent::Select(vec![note()]),
            Intent::Text(Some(Editing {
                key: note(),
                cell: None
            }))
        ]
    );
    // Typing reads nothing and writes nothing.
    h.event(Event::Text("x".into()));
    h.run();
    assert!(!changes(&h.state().intents));
}

#[test]
fn a_double_click_selects_the_word() {
    let mut h = harness_stepping(state(Mode::Read, 0, false), 1.0 / 60.0);
    h.run();
    let at = on_char(h.state(), 0, 7, 0.5);
    h.hover_at(at);
    h.run();
    // Two presses a frame apart, a sixtieth of a second each, within the double-click delay.
    for pressed in [true, false, true, false] {
        h.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    h.run();
    assert_eq!(selected_text(&h).as_deref(), Some("grew "));
}

#[test]
fn command_a_selects_all_words_and_escape_clears_words_then_the_element() {
    let mut h = read();
    let at = on_char(h.state(), 1, 2, 0.5);
    click(&mut h, at, Modifiers::NONE);
    key(&mut h, Key::A, Modifiers::COMMAND);
    assert_eq!(
        selected_text(&h).as_deref(),
        Some("Sales grew in every region this quarter, led by the north.\nCosts held.")
    );
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert!(h.state().canvas.edit.editing.is_none());
    assert_eq!(h.state().canvas.edit.selected, [note()]);
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert!(h.state().canvas.edit.selected.is_empty());
    assert!(!changes(&h.state().intents));
}

#[test]
fn a_secondary_press_selects_the_element_and_keeps_its_selected_words() {
    let mut h = read();
    let from = on_char(h.state(), 1, 0, 0.1);
    let to = on_char(h.state(), 1, 4, 0.9);
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    h.hover_at(to);
    h.run();
    h.drop_at(to);
    h.run();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: from,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.run();
    }
    assert_eq!(selected_text(&h).as_deref(), Some("Costs"));
    assert_eq!(h.state().canvas.edit.selected, [note()]);
}

#[test]
fn arrow_keys_and_drags_never_move_an_element() {
    let mut h = read();
    let at = off_words(h.state(), &note());
    click(&mut h, at, Modifiers::NONE);
    key(&mut h, Key::ArrowRight, Modifiers::NONE);
    key(&mut h, Key::Tab, Modifiers::NONE);
    h.drag_at(at);
    h.run();
    h.hover_at(at + egui::vec2(40.0, 30.0));
    h.run();
    h.drop_at(at + egui::vec2(40.0, 30.0));
    h.run();
    assert!(!changes(&h.state().intents), "{:?}", h.state().intents);
    assert!(h.state().overlay.ghosts.is_empty());
}

/// Presses a frame apart at `at`, each frame `step` seconds, the system's click count given
/// for each primary press where `counts` holds one.
fn presses(
    step: f32,
    at_char: (usize, usize),
    counts: &[u32],
    presses: usize,
) -> Harness<'static, State> {
    let mut h = harness_stepping(state(Mode::Read, 0, false), step);
    h.run();
    let at = on_char(h.state(), at_char.0, at_char.1, 0.5);
    h.hover_at(at);
    h.run();
    for n in 0..presses {
        if let Some(c) = counts.get(n) {
            h.state_mut().canvas.press_counts([*c]);
        }
        for pressed in [true, false] {
            h.event(Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
            h.step();
        }
    }
    h.run();
    h
}

#[test]
fn a_double_click_the_system_counts_selects_the_word_however_slow_the_frames_are() {
    // Frames two seconds apart, far past the double-click delay: the system's count tells it.
    let h = presses(2.0, (0, 7), &[1, 2], 2);
    assert_eq!(selected_text(&h).as_deref(), Some("grew "));
    // Without the count the same slow presses are two single presses.
    let h = presses(2.0, (0, 7), &[], 2);
    assert_eq!(selected_text(&h), None);
}

#[test]
fn a_triple_click_selects_the_paragraph() {
    let h = presses(1.0 / 60.0, (1, 1), &[1, 2, 3], 3);
    let w = h.state().canvas.edit.editing.clone().unwrap();
    assert_eq!(w.selection().start, TextPos::new(1, 0));
    assert!(
        selected_text(&h).unwrap().starts_with("Costs"),
        "{:?}",
        selected_text(&h)
    );
}

fn primary(at: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn a_press_anchors_the_words_where_it_landed_when_the_pointer_moved_on_in_the_same_frame() {
    // A loaded machine hands over the press and the moves after it as one frame's events.
    let mut h = read();
    let from = on_char(h.state(), 1, 0, 0.1);
    let to = on_char(h.state(), 1, 4, 0.9);
    h.hover_at(from);
    h.run();
    frame(&mut h, [primary(from, true), Event::PointerMoved(to)]);
    let w = h.state().canvas.edit.editing.clone().unwrap();
    assert_eq!(
        (w.selection().start, w.selection().end),
        (TextPos::new(1, 0), TextPos::new(1, 5))
    );
    frame(&mut h, [primary(to, false)]);
    assert_eq!(selected_text(&h).as_deref(), Some("Costs"));
}

#[test]
fn a_move_before_the_press_in_the_same_frame_leaves_the_anchor_at_the_press() {
    let mut h = read();
    let from = on_char(h.state(), 1, 0, 0.1);
    let to = on_char(h.state(), 1, 4, 0.9);
    let away = h.state().transform.unwrap().to_screen(640.0, 690.0);
    h.hover_at(away);
    h.run();
    frame(
        &mut h,
        [
            Event::PointerMoved(from),
            primary(from, true),
            Event::PointerMoved(to),
        ],
    );
    frame(&mut h, [primary(to, false)]);
    assert_eq!(selected_text(&h).as_deref(), Some("Costs"));
}

#[test]
fn a_press_the_pointer_left_the_canvas_after_still_selects_where_it_landed() {
    let mut h = read();
    let from = on_char(h.state(), 1, 0, 0.1);
    h.hover_at(from);
    h.run();
    frame(&mut h, [primary(from, true), Event::PointerGone]);
    frame(&mut h, [primary(from, false)]);
    assert_eq!(h.state().canvas.edit.selected, [note()]);
    assert!(h.state().canvas.edit.editing.is_some());
}

#[test]
fn a_whole_drag_delivered_in_one_frame_selects_the_words_it_crossed() {
    let mut h = read();
    let from = on_char(h.state(), 1, 0, 0.1);
    let to = on_char(h.state(), 1, 4, 0.9);
    h.hover_at(from);
    h.run();
    frame(
        &mut h,
        [
            primary(from, true),
            Event::PointerMoved(to),
            primary(to, false),
        ],
    );
    assert_eq!(selected_text(&h).as_deref(), Some("Costs"));
    assert_eq!(h.state().canvas.edit.drag, None);
}

#[test]
fn a_double_click_is_told_by_where_the_presses_landed_not_where_the_pointer_is_by_the_frame() {
    // Both presses and a move far away arrive in one frame, with no count from the system.
    let mut h = harness_stepping(state(Mode::Read, 0, false), 1.0 / 60.0);
    h.run();
    let at = on_char(h.state(), 0, 7, 0.5);
    let far = on_char(h.state(), 1, 2, 0.5);
    h.hover_at(at);
    h.run();
    frame(
        &mut h,
        [
            primary(at, true),
            primary(at, false),
            primary(at, true),
            primary(at, false),
            Event::PointerMoved(far),
        ],
    );
    assert_eq!(selected_text(&h).as_deref(), Some("grew "));
}

#[test]
fn a_second_press_is_a_double_click_though_the_pointer_moved_on_before_its_frame() {
    let mut h = harness_stepping(state(Mode::Read, 0, false), 1.0 / 60.0);
    h.run();
    let at = on_char(h.state(), 0, 7, 0.5);
    let far = on_char(h.state(), 1, 2, 0.5);
    h.hover_at(at);
    h.run();
    frame(&mut h, [primary(at, true)]);
    frame(&mut h, [primary(at, false)]);
    frame(&mut h, [primary(at, true), Event::PointerMoved(far)]);
    frame(&mut h, [primary(far, false)]);
    assert_eq!(selected_text(&h).as_deref(), Some("grew "));
}

#[test]
fn a_press_under_a_pop_up_is_not_the_canvas_s_though_the_pointer_moved_off_it_in_the_frame() {
    let probe = harness_of(state(Mode::Read, 0, false));
    let mut probe = probe;
    probe.run();
    let on = on_char(probe.state(), 1, 0, 0.1);
    let off = probe.state().transform.unwrap().to_screen(640.0, 690.0);
    let cover = egui::Rect::from_center_size(on, egui::vec2(60.0, 60.0));
    let mut h = harness_covered(state(Mode::Read, 0, false), 0.25, Some(cover));
    h.run();
    h.hover_at(on);
    h.run();
    frame(&mut h, [primary(on, true), Event::PointerMoved(off)]);
    frame(&mut h, [primary(off, false)]);
    assert!(h.state().canvas.edit.selected.is_empty());
    assert!(h.state().canvas.edit.editing.is_none());
    // The same press with nothing above it selects the element.
    let mut h = harness_of(state(Mode::Read, 0, false));
    h.run();
    h.hover_at(on);
    h.run();
    frame(&mut h, [primary(on, true), Event::PointerMoved(off)]);
    assert_eq!(h.state().canvas.edit.selected, [note()]);
}
