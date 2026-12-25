//! Keys read without a frame (`Canvas::keys`): what they ask of a page, and what they leave
//! chosen and typed in it, is what the widget asks and leaves for the same keys given to one
//! frame while it has the keyboard. A composition its owner kept for later is ended at the input
//! method by the next frame.

use egui::{Event, ImeEvent, Key, Modifiers};
use egui_kittest::Harness;
use typecore_canvas::{Intent, Mode};
use typecore_draw::NodeKey;
use typecore_text::editing::TextPos;
use typeslides_canvas::{Canvas, SlideDrawer};
use typeslides_doc::DeckModel;

use crate::harness::{State, click, frame, harness_of, off_words, state_of};

/// The shape stating no words, and the one whose words are 「Hello」.
const BARE: &str = "typing/0";
const WORDED: &str = "typing/1";

/// What keys asked, and the elements and the words with their caret they left chosen.
#[derive(Debug, PartialEq)]
struct Left {
    intents: Vec<Intent>,
    selected: Vec<NodeKey>,
    caret: Option<(NodeKey, TextPos)>,
}

impl Left {
    fn of(s: &State, intents: Vec<Intent>) -> Left {
        let edit = &s.canvas.edit;
        let words = edit.editing.as_ref();
        Left {
            intents,
            selected: edit.selected.clone(),
            caret: words.map(|w| (w.key.clone(), w.cursor.pos)),
        }
    }
}

/// The typing deck in edit mode with the element `selected` chosen by a press off its words.
fn chosen(selected: &str) -> Harness<'static, State> {
    let mut h = harness_of(state_of("tests/typing", Mode::Edit, 0, true));
    h.run();
    let at = off_words(h.state(), &NodeKey::new(selected).unwrap());
    click(&mut h, at, Modifiers::NONE);
    h.state_mut().intents.clear();
    h
}

/// `events` read by the canvas of the page, drawn into no window.
fn read_apart(s: &mut State, events: Vec<Event>) -> Vec<Intent> {
    let deck = &DeckModel::of(s.session.built().unwrap()).deck;
    let options = s.fonts.edit_options();
    Canvas::new(SlideDrawer::new(deck, &options), s.index)
        .mode(s.mode)
        .keys(&mut s.canvas, events, 0.0)
        .unwrap()
        .intents
}

fn pressed(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

#[test]
fn keys_read_without_a_frame_ask_and_leave_what_the_widget_does_for_them() {
    let plain = |key| pressed(key, Modifiers::NONE);
    let composed = |event| Event::Ime(event);
    for (selected, events) in [
        (BARE, vec![Event::Text("a".into())]),
        (
            WORDED,
            vec![
                Event::Text("a".into()),
                Event::Text("b".into()),
                plain(Key::ArrowLeft),
                plain(Key::Backspace),
            ],
        ),
        (
            BARE,
            vec![
                composed(ImeEvent::Preedit {
                    text: "하".into(),
                    active_range_chars: None,
                }),
                composed(ImeEvent::Commit("한".into())),
            ],
        ),
        (BARE, vec![plain(Key::ArrowRight), plain(Key::ArrowDown)]),
        (BARE, vec![pressed(Key::ArrowRight, Modifiers::SHIFT)]),
        (BARE, vec![pressed(Key::ArrowRight, Modifiers::ALT)]),
        (BARE, vec![plain(Key::Delete)]),
        (BARE, vec![plain(Key::Escape)]),
        (BARE, vec![plain(Key::Tab), Event::Text("a".into())]),
    ] {
        let mut h = chosen(selected);
        frame(&mut h, events.clone());
        let asked = h.state().intents.clone();
        let in_a_frame = Left::of(h.state(), asked);
        let mut h = chosen(selected);
        let asked = read_apart(h.state_mut(), events.clone());
        assert_eq!(Left::of(h.state(), asked), in_a_frame, "{events:?}");
    }
}

#[test]
fn keys_ask_nothing_of_a_page_shown_to_be_read() {
    let mut s = state_of("tests/typing", Mode::View, 0, false);
    s.canvas.edit.selected = vec![NodeKey::new(BARE).unwrap()];
    let events = vec![pressed(Key::Delete, Modifiers::NONE)];
    assert_eq!(read_apart(&mut s, events), []);
}

#[test]
fn a_composition_kept_for_later_is_ended_at_the_input_method_once() {
    let mut h = chosen(BARE);
    let ended = |h: &Harness<'static, State>| {
        let ime = h.output().platform_output.ime.as_ref();
        ime.is_some_and(|ime| ime.should_interrupt_composition)
    };
    h.step();
    assert!(!ended(&h));
    h.state_mut().canvas.edit.end_composition = true;
    h.step();
    assert!(ended(&h));
    h.step();
    assert!(!ended(&h));
}
