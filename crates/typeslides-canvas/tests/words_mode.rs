//! Words mode over the typing deck: a press on a body, an empty one included, enters its words
//! with no element selected and no handle or frame drawn; typing and an input method's
//! composition write through the same words as edit mode; outside the words no key and no drag
//! acts; and every intent handed back is a replace or the words edited.

use crate::harness;

use egui::{Event, ImeEvent, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use harness::{State, click, frame_of, harness_of, state_of};
use typecore_canvas::{Asked, Editing, Intent, Mode};
use typecore_draw::NodeKey;
use typecore_text::editing::{TextPos, TextSpan};

/// The shape stating no words.
fn bare() -> NodeKey {
    NodeKey::new("typing/0").unwrap()
}

/// The shape whose words are 「Hello」.
fn worded() -> NodeKey {
    NodeKey::new("typing/1").unwrap()
}

/// The shape whose words are one empty paragraph.
fn empty() -> NodeKey {
    NodeKey::new("typing/2").unwrap()
}

/// The typing deck in words mode, drawn once.
fn words_mode() -> Harness<'static, State> {
    let mut h = harness_of(state_of("tests/typing", Mode::Words, 0, true));
    h.run();
    h
}

/// The screen point at the middle of the element `key`'s frame.
fn middle(h: &Harness<'static, State>, key: &NodeKey) -> Pos2 {
    let r = frame_of(h.state(), key);
    h.state()
        .transform
        .unwrap()
        .to_screen(r.x + r.width / 2.0, r.y + r.height / 2.0)
}

fn key(h: &mut Harness<'static, State>, k: Key, modifiers: Modifiers) {
    h.event_modifiers(
        Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        },
        modifiers,
    );
    h.run();
}

fn drag(h: &mut Harness<'static, State>, from: Pos2, to: Pos2) {
    h.hover_at(from);
    h.run();
    h.event(Event::PointerButton {
        pos: from,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    h.run();
    h.hover_at(to);
    h.run();
    h.event(Event::PointerButton {
        pos: to,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.run();
}

fn at(offset: usize) -> TextSpan {
    TextSpan {
        start: TextPos::new(0, offset),
        end: TextPos::new(0, offset),
    }
}

fn editing(key: NodeKey) -> Intent {
    Intent::Text(Some(Editing { key, cell: None }))
}

/// Whether no handle, no outline and no frame of an element is drawn.
fn nothing_framed(h: &Harness<'static, State>) -> bool {
    let o = &h.state().overlay;
    o.handles.is_empty() && o.outlines.is_empty() && o.editing.is_none()
}

#[test]
fn a_press_on_an_empty_body_enters_its_words_with_nothing_selected_or_framed() {
    let mut h = words_mode();
    let at_empty = middle(&h, &empty());
    click(&mut h, at_empty, Modifiers::NONE);
    assert_eq!(h.state().intents, [editing(empty())]);
    assert!(h.state().canvas.edit.selected.is_empty());
    assert!(nothing_framed(&h), "{:?}", h.state().overlay);
    assert!(h.state().overlay.caret.is_some(), "the caret is drawn");
    h.state_mut().intents.clear();
    h.event(Event::Text("a".into()));
    h.run();
    assert_eq!(
        h.state().intents,
        [Intent::Replace {
            key: empty(),
            cell: None,
            range: at(0),
            text: "a".into(),
            steps: None,
        }]
    );
}

#[test]
fn a_press_on_a_shape_stating_no_words_enters_the_body_its_first_letter_starts() {
    let mut h = words_mode();
    let at_bare = middle(&h, &bare());
    click(&mut h, at_bare, Modifiers::NONE);
    assert_eq!(h.state().intents, [editing(bare())]);
    h.state_mut().intents.clear();
    h.event(Event::Text("b".into()));
    h.run();
    assert_eq!(
        h.state().intents,
        [Intent::Replace {
            key: bare(),
            cell: None,
            range: at(0),
            text: "b".into(),
            steps: None,
        }]
    );
}

#[test]
fn outside_words_no_key_and_no_drag_acts_on_an_element() {
    let mut h = words_mode();
    let from = middle(&h, &worded());
    let to = from + egui::vec2(80.0, 60.0);
    // A press enters the words; Escape leaves them and selects nothing.
    click(&mut h, from, Modifiers::NONE);
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!(h.state().intents, [editing(worded()), Intent::Text(None)]);
    assert!(h.state().canvas.edit.selected.is_empty());
    assert!(nothing_framed(&h));
    h.state_mut().intents.clear();
    for (k, m) in [
        (Key::Delete, Modifiers::NONE),
        (Key::Backspace, Modifiers::NONE),
        (Key::ArrowRight, Modifiers::NONE),
        (Key::ArrowUp, Modifiers::SHIFT),
        (Key::ArrowLeft, Modifiers::ALT),
        (Key::Tab, Modifiers::NONE),
        (Key::A, Modifiers::COMMAND),
        (Key::Enter, Modifiers::NONE),
        (Key::Escape, Modifiers::NONE),
    ] {
        key(&mut h, k, m);
        assert_eq!(h.state().intents, [], "{k:?} {m:?}");
    }
    // A drag from the words selects words; it moves nothing.
    drag(&mut h, from, to);
    assert!(
        h.state()
            .intents
            .iter()
            .all(|i| matches!(i, Intent::Text(_))),
        "{:?}",
        h.state().intents
    );
    assert!(h.state().canvas.edit.selected.is_empty());
    assert!(nothing_framed(&h));
}

#[test]
fn every_intent_is_a_replace_or_the_words_edited() {
    let mut h = words_mode();
    let on_worded = middle(&h, &worded());
    let on_empty = middle(&h, &empty());
    click(&mut h, on_worded, Modifiers::NONE);
    h.event(Event::Text("x".into()));
    h.run();
    key(&mut h, Key::Backspace, Modifiers::NONE);
    key(&mut h, Key::ArrowLeft, Modifiers::NONE);
    key(&mut h, Key::Tab, Modifiers::NONE);
    drag(&mut h, on_worded, on_empty);
    click(&mut h, on_empty, Modifiers::NONE);
    key(&mut h, Key::Escape, Modifiers::NONE);
    key(&mut h, Key::Delete, Modifiers::NONE);
    let intents = &h.state().intents;
    assert!(!intents.is_empty());
    assert!(
        intents
            .iter()
            .all(|i| matches!(i, Intent::Replace { .. } | Intent::Text(_))),
        "{intents:?}"
    );
}

#[test]
fn the_words_have_the_keyboard_again_once_a_modal_window_closes() {
    let mut h = words_mode();
    let on_worded = middle(&h, &worded());
    click(&mut h, on_worded, Modifiers::NONE);
    let selection = |h: &Harness<'static, State>| {
        let edit = &h.state().canvas.edit;
        edit.editing.as_ref().map(|words| words.selection())
    };
    let caret = selection(&h);
    assert!(caret.is_some());
    h.state_mut().asked = true;
    h.run();
    h.state_mut().intents.clear();
    h.event(Event::Text("x".into()));
    h.event(Event::Ime(ImeEvent::Commit("가".into())));
    h.run();
    for k in [Key::Backspace, Key::Enter, Key::Escape] {
        key(&mut h, k, Modifiers::NONE);
    }
    assert_eq!(h.state().intents, []);
    assert_eq!(selection(&h), caret);
    assert!(h.output().platform_output.ime.is_none());
    // The window closed, what is typed goes to the words.
    h.state_mut().asked = false;
    h.run();
    key(&mut h, Key::Backspace, Modifiers::NONE);
    let intents = &h.state().intents;
    assert!(
        matches!(intents.first(), Some(Intent::Replace { text, .. }) if text.is_empty()),
        "{intents:?}"
    );
}

#[test]
fn a_composition_asks_for_nothing_until_its_commit_hands_one_replace() {
    let mut h = words_mode();
    let at_empty = middle(&h, &empty());
    click(&mut h, at_empty, Modifiers::NONE);
    h.state_mut().intents.clear();
    assert!(
        h.output().platform_output.ime.is_some(),
        "the input method is asked for while words are edited"
    );
    for text in ["ㄱ", "가"] {
        h.event(Event::Ime(ImeEvent::Preedit {
            text: text.into(),
            active_range_chars: None,
        }));
        h.run();
    }
    assert!(h.state().intents.is_empty(), "{:?}", h.state().intents);
    assert!(!h.state().overlay.composition.is_empty(), "underlined");
    h.event(Event::Ime(ImeEvent::Commit("가".into())));
    h.run();
    let [
        Intent::Replace {
            key,
            range,
            text,
            steps,
            ..
        },
    ] = h.state().intents.as_slice()
    else {
        panic!("{:?}", h.state().intents)
    };
    assert_eq!((key, *range, text.as_str()), (&empty(), at(0), "가"));
    assert!(steps.is_some(), "a composition's replace carries its steps");
}

/// The typing deck in words mode, named 「Notes」 to assistive technology, drawn once.
fn named_words_mode() -> Harness<'static, State> {
    let mut s = state_of("tests/typing", Mode::Words, 0, true);
    s.label = Some("Notes");
    let mut h = harness_of(s);
    h.run();
    h
}

#[test]
fn an_accessibility_press_enters_the_first_body_at_its_end_and_takes_the_keyboard() {
    let mut h = named_words_mode();
    h.get_by_label("Notes").click_accesskit();
    h.run();
    assert_eq!(h.state().intents, [editing(bare())]);
    assert!(h.state().canvas.edit.selected.is_empty());
    assert!(nothing_framed(&h), "{:?}", h.state().overlay);
    h.state_mut().intents.clear();
    // The keys reach the words with no pointer press before them.
    h.event(Event::Text("a".into()));
    h.run();
    assert_eq!(
        h.state().intents,
        [Intent::Replace {
            key: bare(),
            cell: None,
            range: at(0),
            text: "a".into(),
            steps: None,
        }]
    );
}

#[test]
fn the_owner_enters_the_first_body_at_its_end_as_an_accessibility_press_does() {
    let mut h = words_mode();
    h.state_mut().canvas.edit.ask(Asked::EnterWords);
    h.run();
    assert_eq!(h.state().intents, [editing(bare())]);
    h.state_mut().intents.clear();
    h.event(Event::Text("a".into()));
    h.run();
    assert_eq!(h.state().intents.len(), 1, "the canvas has the keyboard");
}

#[test]
fn an_accessibility_press_on_words_being_edited_keeps_their_caret() {
    let mut h = named_words_mode();
    let on_worded = middle(&h, &worded());
    click(&mut h, on_worded, Modifiers::NONE);
    let caret = h
        .state()
        .canvas
        .edit
        .editing
        .as_ref()
        .map(|w| w.selection());
    h.state_mut().intents.clear();
    h.get_by_label("Notes").click_accesskit();
    h.run();
    assert_eq!(h.state().intents, []);
    assert_eq!(
        h.state()
            .canvas
            .edit
            .editing
            .as_ref()
            .map(|w| w.selection()),
        caret
    );
}

#[test]
fn a_canvas_that_does_not_own_the_keyboard_asks_for_no_input_method_while_none_is_focused() {
    let mut owner = words_mode();
    owner.run();
    assert!(owner.output().platform_output.ime.is_some());
    let mut s = state_of("tests/typing", Mode::Words, 0, true);
    s.keyboard_when_free = false;
    let mut other = harness_of(s);
    other.run();
    other.run();
    assert!(other.output().platform_output.ime.is_none());
    // Once it holds the words it asks, owner or not.
    let on_worded = middle(&other, &worded());
    click(&mut other, on_worded, Modifiers::NONE);
    other.run();
    assert!(other.output().platform_output.ime.is_some());
}
