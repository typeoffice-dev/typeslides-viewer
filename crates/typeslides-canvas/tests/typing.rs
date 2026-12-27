//! Text typed over a selected shape, with or without words: the first letter enters the
//! shape's words and is written after their last character as one replace, the only intent the
//! owner is handed; an input method is asked for while the shape is selected, its composition
//! asks for nothing until it is committed, and the commit is one replace with its steps. With
//! several elements selected, or a shape its owner names locked, typing writes nothing. Enter
//! enters the shape's words with all of them selected, so what is typed or composed next stands
//! in their place.

use crate::harness;

use egui::{Event, ImeEvent, Key, Modifiers};
use egui_kittest::Harness;
use harness::{State, click, harness_of, off_words, state_of};
use typecore_canvas::{Editing, Intent, Mode};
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

/// The typing deck in edit mode with `keys` selected by presses off their words, the intents
/// of the selection cleared.
fn with_selected(keys: &[NodeKey]) -> Harness<'static, State> {
    let mut h = harness_of(state_of("tests/typing", Mode::Edit, 0, true));
    h.run();
    for (i, key) in keys.iter().enumerate() {
        let at = off_words(h.state(), key);
        let modifiers = if i == 0 {
            Modifiers::NONE
        } else {
            Modifiers::SHIFT
        };
        click(&mut h, at, modifiers);
    }
    assert_eq!(h.state().canvas.edit.selected, keys);
    assert!(h.state().canvas.edit.editing.is_none());
    h.state_mut().intents.clear();
    h
}

/// All of 「Hello」.
fn hello() -> TextSpan {
    TextSpan::between(TextPos::new(0, 0), TextPos::new(0, 5))
}

fn type_text(h: &mut Harness<'static, State>, text: &str) {
    h.event(Event::Text(text.into()));
    h.run();
}

fn preedit(h: &mut Harness<'static, State>, text: &str) {
    h.event(Event::Ime(ImeEvent::Preedit {
        text: text.into(),
        active_range_chars: None,
    }));
    h.run();
}

fn ime_asked(h: &Harness<'static, State>) -> bool {
    h.output().platform_output.ime.is_some()
}

/// Whether a composition of `text` begun where there is nothing to write into is ended in the
/// frame it arrives: the input method stays asked for while the canvas holds the keyboard, and
/// a stray composition is interrupted at once.
fn stray_ended(h: &mut Harness<'static, State>, text: &str) -> bool {
    h.event(Event::Ime(ImeEvent::Preedit {
        text: text.into(),
        active_range_chars: None,
    }));
    h.step();
    h.output()
        .platform_output
        .ime
        .as_ref()
        .is_some_and(|ime| ime.should_interrupt_composition)
}

fn at(offset: usize) -> TextSpan {
    TextSpan {
        start: TextPos::new(0, offset),
        end: TextPos::new(0, offset),
    }
}

fn caret(h: &Harness<'static, State>) -> TextPos {
    h.state().canvas.edit.editing.as_ref().unwrap().cursor.pos
}

#[test]
fn a_letter_typed_over_a_shape_without_words_is_the_one_replace_that_enters_them() {
    let mut h = with_selected(&[bare()]);
    type_text(&mut h, "a");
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
    let words = h.state().canvas.edit.editing.as_ref().unwrap();
    assert_eq!((&words.key, words.cell), (&bare(), None));
    assert_eq!(
        caret(&h),
        TextPos::new(0, 1),
        "the caret follows the letter"
    );
}

#[test]
fn a_letter_typed_over_a_shape_with_words_follows_its_last_character() {
    let mut h = with_selected(&[worded()]);
    type_text(&mut h, "b");
    assert_eq!(
        h.state().intents,
        [Intent::Replace {
            key: worded(),
            cell: None,
            range: at(5),
            text: "b".into(),
            steps: None,
        }]
    );
    assert_eq!(caret(&h), TextPos::new(0, 6));
}

/// The shape with words selected and Enter pressed: its words are entered, all of them selected,
/// and the owner is told that alone.
fn entered() -> Harness<'static, State> {
    let mut h = with_selected(&[worded()]);
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(
        h.state().intents,
        [Intent::Text(Some(Editing {
            key: worded(),
            cell: None
        }))]
    );
    let words = h.state().canvas.edit.editing.as_ref().unwrap();
    assert_eq!(words.selection(), hello());
    h.state_mut().intents.clear();
    h
}

#[test]
fn a_letter_typed_after_enter_stands_in_place_of_the_words() {
    let mut h = entered();
    type_text(&mut h, "b");
    assert_eq!(
        h.state().intents,
        [Intent::Replace {
            key: worded(),
            cell: None,
            range: hello(),
            text: "b".into(),
            steps: None,
        }]
    );
    assert_eq!(caret(&h), TextPos::new(0, 1));
}

#[test]
fn a_syllable_composed_after_enter_stands_in_place_of_the_words_and_escape_keeps_it() {
    let mut h = entered();
    preedit(&mut h, "ㅎ");
    preedit(&mut h, "한");
    assert!(h.state().intents.is_empty(), "{:?}", h.state().intents);
    // The input method commits the syllable and hands Escape on, as macOS does.
    h.event(Event::Ime(ImeEvent::Commit("한".into())));
    h.key_press(Key::Escape);
    h.run();
    let [
        Intent::Replace {
            key, range, text, ..
        },
        Intent::Text(None),
    ] = h.state().intents.as_slice()
    else {
        panic!("{:?}", h.state().intents);
    };
    assert_eq!((key, *range, text.as_str()), (&worded(), hello(), "한"));
    assert_eq!(h.state().canvas.edit.selected, [worded()]);
}

#[test]
fn an_arrow_after_enter_goes_to_the_end_of_the_words_it_points_to() {
    for (key, offset) in [(Key::ArrowRight, 5), (Key::ArrowLeft, 0)] {
        let mut h = entered();
        h.key_press(key);
        h.run();
        let words = h.state().canvas.edit.editing.as_ref().unwrap();
        assert_eq!(words.selection(), at(offset), "{key:?}");
    }
}

#[test]
fn a_composition_over_a_selected_shape_asks_for_nothing_until_its_commit() {
    let mut h = with_selected(&[bare()]);
    assert!(
        ime_asked(&h),
        "the input method is asked for while the shape is selected"
    );
    preedit(&mut h, "ㄱ");
    preedit(&mut h, "가");
    assert!(h.state().intents.is_empty(), "{:?}", h.state().intents);
    let words = h.state().canvas.edit.editing.as_ref().unwrap();
    assert_eq!(words.key, bare());
    assert!(words.composition.is_some());
    assert_eq!(h.state().overlay.composition.len(), 1, "drawn as composed");
    preedit(&mut h, "");
    h.event(Event::Ime(ImeEvent::Commit("가".into())));
    h.run();
    let replaces: Vec<_> = h
        .state()
        .intents
        .iter()
        .filter_map(|i| match i {
            Intent::Replace {
                key,
                range,
                text,
                steps,
                ..
            } => Some((key.clone(), *range, text.clone(), steps.is_some())),
            _ => None,
        })
        .collect();
    assert_eq!(replaces, [(bare(), at(0), "가".to_string(), true)]);
    assert_eq!(h.state().intents.len(), 1, "{:?}", h.state().intents);
}

#[test]
fn typing_over_several_selected_elements_writes_nothing() {
    let mut h = with_selected(&[bare(), worded()]);
    type_text(&mut h, "a");
    assert!(stray_ended(&mut h, "ㄱ"));
    assert!(h.state().intents.is_empty(), "{:?}", h.state().intents);
    assert!(h.state().canvas.edit.editing.is_none());
}

#[test]
fn typing_over_a_shape_its_owner_names_locked_writes_nothing() {
    let mut h = with_selected(&[bare()]);
    h.state_mut().canvas.edit.locked = vec![bare()];
    h.run();
    type_text(&mut h, "a");
    assert!(
        stray_ended(&mut h, "ㄱ"),
        "no composition over a locked shape"
    );
    assert!(h.state().intents.is_empty(), "{:?}", h.state().intents);
    assert!(h.state().canvas.edit.editing.is_none());
}
