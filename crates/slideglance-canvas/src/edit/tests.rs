use egui::{Event, ImeEvent, Key, Modifiers};
use slideglance_draw::{NodeKey, Rect};
use slideglance_render::boxes::ElementBox;
use slideglance_render::boxes::text::SlideCharBox;
use slideglance_text::drawn::char_boxes::CharBox;

use super::*;

fn key(k: &str) -> NodeKey {
    NodeKey::new(k).unwrap()
}

/// The shape `t` at (0, 0, 100, 40) with "abc" drawn on one line, and the shape `p` at
/// (200, 0, 50, 50) with no words.
fn slide() -> (Vec<ElementBox>, Vec<SlideCharBox>) {
    let boxes = vec![
        ElementBox {
            key: key("t"),
            top: key("t"),
            rect: Some(Rect::new(0.0, 0.0, 100.0, 40.0)),
        },
        ElementBox {
            key: key("p"),
            top: key("p"),
            rect: Some(Rect::new(200.0, 0.0, 50.0, 50.0)),
        },
    ];
    let chars = (0..3)
        .map(|i| {
            let rect = Rect::new(10.0 + 10.0 * i as f64, 10.0, 10.0, 20.0);
            SlideCharBox {
                key: "t".into(),
                cell: None,
                char: CharBox {
                    paragraph: 0,
                    run: 0,
                    line: 0,
                    offset: i,
                    text: 'a',
                    rect,
                    size: 16.0,
                },
                rect,
            }
        })
        .collect();
    (boxes, chars)
}

fn body() -> Body {
    Body {
        key: "t".into(),
        cell: None,
    }
}

fn pressed(k: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// Edit mode editing the words of `t` with the caret before character `at`.
fn editing(at: usize) -> EditState {
    let pos = TextPos::new(0, at);
    EditState {
        selection: Selection::Text(TextEditing {
            body: body(),
            anchor: pos,
            caret: pos,
            composing: None,
        }),
        drag: None,
    }
}

fn caret(s: &EditState) -> (TextPos, TextPos) {
    match &s.selection {
        Selection::Text(t) => (t.anchor, t.caret),
        other => panic!("not editing words: {other:?}"),
    }
}

#[test]
fn a_press_selects_the_element_under_it_and_a_press_on_nothing_clears_it() {
    let (boxes, chars) = slide();
    let mut s = EditState::default();
    assert_eq!(
        s.press(&boxes, &chars, (220.0, 20.0), 1, false, None),
        Some(Intent::Select(Some(key("p"))))
    );
    assert_eq!(s.selection, Selection::Element(key("p")));
    assert_eq!(
        s.release((220.0, 20.0)),
        None,
        "a press that went nowhere moves nothing"
    );
    assert_eq!(s.press(&boxes, &chars, (220.0, 20.0), 1, false, None), None);
    assert_eq!(
        s.press(&boxes, &chars, (500.0, 500.0), 1, false, None),
        Some(Intent::Select(None))
    );
    assert_eq!(s.selection, Selection::None);
}

#[test]
fn a_drag_moves_the_element_by_how_far_the_pointer_went() {
    let (boxes, chars) = slide();
    let mut s = EditState::default();
    s.press(&boxes, &chars, (210.0, 10.0), 1, false, None);
    assert_eq!(
        s.dragged_box(&boxes, (215.0, 30.0)),
        Some((key("p"), Rect::new(205.0, 20.0, 50.0, 50.0)))
    );
    assert_eq!(
        s.release((215.0, 30.0)),
        Some(Intent::Move {
            key: key("p"),
            dx: 5.0,
            dy: 20.0
        })
    );
}

#[test]
fn a_handle_resizes_and_stops_at_the_opposite_side() {
    let (boxes, chars) = slide();
    let mut s = EditState {
        selection: Selection::Element(key("p")),
        drag: None,
    };
    s.press(
        &boxes,
        &chars,
        (250.0, 50.0),
        1,
        false,
        Some(Handle::BottomRight),
    );
    assert_eq!(
        s.release((260.0, 40.0)),
        Some(Intent::Resize {
            key: key("p"),
            rect: Rect::new(200.0, 0.0, 60.0, 40.0)
        })
    );
    let r = Rect::new(0.0, 0.0, 10.0, 10.0);
    assert_eq!(
        Handle::Left.drag(r, 30.0, 0.0),
        Rect::new(10.0, 0.0, 0.0, 10.0)
    );
    for h in Handle::ALL {
        assert_eq!(h.drag(r, 0.0, 0.0), r, "{h:?}");
    }
}

#[test]
fn a_double_click_on_words_puts_the_caret_at_the_point() {
    let (boxes, chars) = slide();
    let mut s = EditState::default();
    assert_eq!(
        s.press(&boxes, &chars, (21.0, 15.0), 2, false, None),
        Some(Intent::Select(Some(key("t"))))
    );
    assert_eq!(caret(&s), (TextPos::new(0, 1), TextPos::new(0, 1)));
    // A drag extends the selection; a shifted press extends it too.
    s.drag_to(&chars, (39.0, 15.0));
    assert_eq!(caret(&s), (TextPos::new(0, 1), TextPos::new(0, 3)));
    s.release((39.0, 15.0));
    s.press(&boxes, &chars, (9.0, 15.0), 1, true, None);
    assert_eq!(caret(&s), (TextPos::new(0, 1), TextPos::new(0, 0)));
    // A double click on an element with no words selects it.
    let mut s = EditState::default();
    s.press(&boxes, &chars, (220.0, 20.0), 2, false, None);
    assert_eq!(s.selection, Selection::Element(key("p")));
}

#[test]
fn keys_move_the_caret_and_typing_replaces_the_selection() {
    let (_, chars) = slide();
    let mut s = editing(1);
    let none = Modifiers::NONE;
    assert_eq!(s.event(&chars, &pressed(Key::ArrowRight, none)), None);
    assert_eq!(caret(&s), (TextPos::new(0, 2), TextPos::new(0, 2)));
    s.event(&chars, &pressed(Key::ArrowLeft, Modifiers::SHIFT));
    s.event(&chars, &pressed(Key::ArrowLeft, Modifiers::SHIFT));
    assert_eq!(caret(&s), (TextPos::new(0, 2), TextPos::new(0, 0)));
    assert_eq!(
        s.event(&chars, &Event::Text("xy".into())),
        Some(Intent::Replace {
            body: body(),
            range: TextRange::between(TextPos::new(0, 0), TextPos::new(0, 2)),
            text: "xy".into()
        })
    );
    assert_eq!(caret(&s), (TextPos::new(0, 2), TextPos::new(0, 2)));
    assert_eq!(
        s.event(&chars, &pressed(Key::Backspace, none)),
        Some(Intent::Replace {
            body: body(),
            range: TextRange::between(TextPos::new(0, 1), TextPos::new(0, 2)),
            text: String::new()
        })
    );
    assert_eq!(caret(&s), (TextPos::new(0, 1), TextPos::new(0, 1)));
    s.event(&chars, &pressed(Key::End, none));
    assert_eq!(
        s.event(&chars, &pressed(Key::Delete, none)),
        None,
        "nothing after the end"
    );
    assert_eq!(
        s.event(&chars, &pressed(Key::Enter, none)),
        Some(Intent::Replace {
            body: body(),
            range: TextRange::at(TextPos::new(0, 3)),
            text: "\n".into()
        })
    );
    assert_eq!(caret(&s), (TextPos::new(1, 0), TextPos::new(1, 0)));
}

#[test]
fn an_ime_composes_in_one_range_and_commits_it() {
    let (_, chars) = slide();
    let mut s = editing(1);
    let preedit = |text: &str| {
        Event::Ime(ImeEvent::Preedit {
            text: text.into(),
            active_range_chars: None,
        })
    };
    assert_eq!(
        s.event(&chars, &preedit("ㅎ")),
        Some(Intent::Compose {
            body: body(),
            range: TextRange::at(TextPos::new(0, 1)),
            text: "ㅎ".into()
        })
    );
    // The next preedit replaces what the first composed.
    assert_eq!(
        s.event(&chars, &preedit("한")),
        Some(Intent::Compose {
            body: body(),
            range: TextRange::between(TextPos::new(0, 1), TextPos::new(0, 2)),
            text: "한".into()
        })
    );
    // Keys go to the IME while it composes.
    assert_eq!(
        s.event(&chars, &pressed(Key::Backspace, Modifiers::NONE)),
        None
    );
    assert_eq!(
        s.event(&chars, &Event::Ime(ImeEvent::Commit("한".into()))),
        Some(Intent::Replace {
            body: body(),
            range: TextRange::between(TextPos::new(0, 1), TextPos::new(0, 2)),
            text: "한".into()
        })
    );
    assert_eq!(caret(&s), (TextPos::new(0, 2), TextPos::new(0, 2)));
    // A preedit emptied drops the composition.
    s.event(&chars, &preedit("ㄱ"));
    assert_eq!(
        s.event(&chars, &preedit("")),
        Some(Intent::Compose {
            body: body(),
            range: TextRange::between(TextPos::new(0, 2), TextPos::new(0, 3)),
            text: String::new()
        })
    );
    assert_eq!(caret(&s), (TextPos::new(0, 2), TextPos::new(0, 2)));
    match &s.selection {
        Selection::Text(t) => assert_eq!(t.composing, None),
        other => panic!("{other:?}"),
    }
}

#[test]
fn escape_leaves_the_words_for_the_element_and_then_clears_it() {
    let (_, chars) = slide();
    let mut s = editing(1);
    assert_eq!(
        s.event(&chars, &pressed(Key::Escape, Modifiers::NONE)),
        None
    );
    assert_eq!(s.selection, Selection::Element(key("t")));
    assert_eq!(
        s.event(&chars, &pressed(Key::ArrowDown, Modifiers::NONE)),
        Some(Intent::Move {
            key: key("t"),
            dx: 0.0,
            dy: 1.0
        })
    );
    assert_eq!(
        s.event(&chars, &pressed(Key::Escape, Modifiers::NONE)),
        Some(Intent::Select(None))
    );
}
