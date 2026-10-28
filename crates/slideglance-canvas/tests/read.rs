//! Read mode through the widget: a press selects one element and hands back its key, a press
//! on drawn characters anchors words and a drag selects them, a double click selects a word,
//! ⌘A inside words selects all of them, Escape clears words then the element, and nothing a
//! press, a drag or a key does ever asks to move, resize or write.

mod common;
mod harness;

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use harness::{State, click, edit_drawing, harness_of, harness_stepping, off_words, state};
use slideglance_canvas::{Editing, Intent, Mode};
use slideglance_draw::NodeKey;
use slideglance_text::editing::TextPos;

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
    h.state().canvas.edit.selected_text(&drawn)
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
