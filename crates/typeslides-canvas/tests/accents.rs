//! Accents typed with a dead key, and a composition the page empties, on the desktop and the
//! web paths: what arrives as egui events and what the words make of it.
//!
//! - macOS, ABC, ⌥E then E: the text input client gets `setMarkedText("´")`, then
//!   `insertText("é")` with the marked text standing (measured: wt/ime-rest.logs/probe,
//!   text-dead-e.log); winit 0.30.13 hands that on as `Preedit("´")`, then `Preedit("")` and
//!   `Commit("é")` in one frame (recorded: the editor's tests/ime/macos/abc-dead-key.jsonl).
//! - macOS, ⌥E then X (a letter the accent does not go on): `setMarkedText("´")`, then
//!   `insertText("´")` and `insertText("x")` inside one key (measured, text-dead-x.log). winit
//!   clears its marked text only after the key, so both inserts arrive as commits:
//!   `Preedit("")`, `Commit("´")`, `Preedit("")`, `Commit("x")` (winit's `insertText:` read).
//! - The web: a browser that reports a dead key as a composition has eframe 0.37's text agent
//!   send `Preedit("´")`, `Preedit("é")` and, at `compositionend`, `Commit("é")` (built from the
//!   text agent's source; not recorded); one that sends only an `input` event makes the letter
//!   typed text.
//! - Safari's page empties a composition with an empty `Commit` alone when its last jamo is
//!   taken back (egui 0.37's text edit notes): the composition is dropped and nothing written.
//!
//! - A letter key held down on macOS, then the accent picked by its digit (measured on macOS
//!   26): the letter is typed text, and the pick names the letter as the range it replaces. It
//!   arrives as `DeleteSurrounding { before_chars: 1 }` and the accent's text in one frame: a
//!   `Commit` on the desktop (the shell puts the deletion before it), `Text` from eframe's text
//!   agent in a browser, whose page replaces the letter in the agent's input.
//! - The accents walked with an arrow key: the first arrives as the deletion and
//!   `Preedit("ù")`, each next one as a `Preedit`, and Return as `Preedit("")` and the
//!   `Commit` of the accent shown; Escape commits the letter itself.
//!
//! Each accented letter is one edit; the words do not write the dead key's accent on its own,
//! an accent picked for a held letter replaces the letter as one edit, and Escape leaves the
//! letter with no edit.

mod common;
mod harness;

use egui::{Event, ImeEvent, Key, Modifiers};
use egui_kittest::Harness;
use harness::{State, click, frame, harness_of, state};
use typecore_canvas::Answers;
use typecore_canvas::{Intent, Mode, Steps};
use typecore_draw::NodeKey;
use typeslides_canvas::SlideCache;
use typeslides_doc::DeckModel;
use typeslides_render::RenderOptions;

/// The second paragraph of the words deck's note.
const COSTS: &str = "Costs held.";

fn note() -> NodeKey {
    NodeKey::new("words/1").unwrap()
}

/// Enters the note's words with the caret after its second paragraph's last character.
fn enter_words(h: &mut Harness<'static, State>) {
    h.state_mut().session.take_drawn_changes();
    h.run();
    let s = h.state();
    let deck = &DeckModel::of(s.session.built().unwrap()).deck;
    let options = RenderOptions {
        edit_geometry: true,
        ..s.fonts.options()
    };
    let drawn = SlideCache::default()
        .drawn(deck, s.index, &options)
        .unwrap();
    let last = COSTS.chars().count() - 1;
    let c = drawn
        .text()
        .char_boxes()
        .into_iter()
        .find(|c| c.key == note().as_str() && c.char.paragraph == 1 && c.char.offset == last)
        .unwrap();
    let at = s.transform.unwrap().to_screen(
        c.rect.x + c.rect.width * 0.75,
        c.rect.y + c.rect.height / 2.0,
    );
    click(h, at, Modifiers::NONE);
}

fn preedit(text: &str) -> Event {
    Event::Ime(ImeEvent::Preedit {
        text: text.into(),
        active_range_chars: Some(text.chars().count()..text.chars().count()),
    })
}

fn emptied() -> Event {
    Event::Ime(ImeEvent::Preedit {
        text: String::new(),
        active_range_chars: None,
    })
}

fn commit(text: &str) -> Event {
    Event::Ime(ImeEvent::Commit(text.into()))
}

/// The edits asked for since the words were entered, in order: the canvas hands the owner one
/// at a time and keeps the rest waiting until it settles the one handed; nothing is settled
/// here, so they are all waiting.
fn replaces(h: &Harness<'static, State>, from: usize) -> Vec<(String, Option<Steps>)> {
    let handed = h.state().intents[from..]
        .iter()
        .filter(|i| matches!(i, Intent::Replace { .. }))
        .count();
    let waiting: Vec<_> = h
        .state()
        .canvas
        .edit
        .unsettled()
        .map(|e| (e.text.clone(), e.steps.clone()))
        .collect();
    assert!(
        handed <= 1 && handed <= waiting.len(),
        "one handed at a time"
    );
    waiting
}

fn composing(h: &Harness<'static, State>) -> Option<String> {
    h.state()
        .canvas
        .edit
        .editing
        .as_ref()
        .and_then(|w| w.composition.as_ref())
        .map(|c| c.text.clone())
}

fn replays(frames: Vec<Vec<Event>>) -> (Harness<'static, State>, usize) {
    let mut h = harness_of(state(Mode::Edit, 0, true));
    enter_words(&mut h);
    let from = h.state().intents.len();
    for events in frames {
        frame(&mut h, events);
        h.run();
    }
    (h, from)
}

/// One step: the accented letter's composition is of another script than Hangul.
fn one_step() -> Option<Steps> {
    Some(Steps::default())
}

#[test]
fn a_dead_key_on_macos_writes_the_accented_letter_as_one_edit() {
    let (h, from) = replays(vec![
        vec![preedit("´")],
        vec![emptied(), commit("é")],
        vec![Event::Text(" ".into())],
    ]);
    assert_eq!(
        replaces(&h, from),
        [("é".to_string(), one_step()), (" ".to_string(), None)]
    );
    assert_eq!(composing(&h), None);
}

#[test]
fn a_dead_key_before_a_letter_it_does_not_take_writes_the_accent_and_the_letter() {
    let (h, from) = replays(vec![
        vec![preedit("´")],
        vec![emptied(), commit("´"), emptied(), commit("x")],
    ]);
    assert_eq!(
        replaces(&h, from),
        [("´".to_string(), one_step()), ("x".to_string(), one_step())]
    );
    assert_eq!(composing(&h), None);
}

#[test]
fn a_dead_key_in_the_browser_writes_the_accented_letter_as_one_edit() {
    let (h, from) = replays(vec![
        vec![preedit("´")],
        vec![preedit("é")],
        vec![commit("é")],
    ]);
    assert_eq!(replaces(&h, from), [("é".to_string(), one_step())]);
    assert_eq!(composing(&h), None);
}

fn deleted(before_chars: usize) -> Event {
    Event::Ime(ImeEvent::DeleteSurrounding {
        before_chars,
        after_chars: 0,
    })
}

/// The edits waiting, each as the offsets it replaces in the note's second paragraph and its
/// text.
fn ranges(h: &Harness<'static, State>) -> Vec<(usize, usize, String)> {
    let unsettled = h.state().canvas.edit.unsettled();
    unsettled
        .map(|e| {
            assert_eq!((e.range.start.paragraph, e.range.end.paragraph), (1, 1));
            (e.range.start.offset, e.range.end.offset, e.text.clone())
        })
        .collect()
}

#[test]
fn an_accent_picked_for_a_held_letter_replaces_the_letter_as_one_edit() {
    let end = COSTS.chars().count();
    for picked in [commit("é"), Event::Text("é".into())] {
        let (h, from) = replays(vec![
            vec![Event::Text("e".into())],
            vec![deleted(1), picked],
        ]);
        assert_eq!(
            replaces(&h, from),
            [("e".to_string(), None), ("é".to_string(), one_step())]
        );
        assert_eq!(
            ranges(&h),
            [(end, end, "e".to_string()), (end, end + 1, "é".to_string())]
        );
        let words = h.state().canvas.edit.editing.as_ref().unwrap();
        assert_eq!(
            words.cursor.pos.offset,
            end + 1,
            "the caret after the accent"
        );
        assert!(words.selection().is_empty());
    }
}

#[test]
fn an_accent_walked_to_stands_over_the_letter_and_replaces_it_as_one_edit() {
    let end = COSTS.chars().count();
    let (mut h, from) = replays(vec![
        vec![Event::Text("u".into())],
        vec![deleted(1), preedit("ù")],
        vec![preedit("ú")],
    ]);
    assert_eq!(replaces(&h, from), [("u".to_string(), None)]);
    assert_eq!(composing(&h).as_deref(), Some("ú"));
    let words = h.state().canvas.edit.editing.as_ref().unwrap();
    let selected = words.selection();
    assert_eq!(
        (selected.start.offset, selected.end.offset),
        (end, end + 1),
        "the composition stands over the letter"
    );
    frame(&mut h, [emptied(), commit("ú")]);
    h.run();
    assert_eq!(
        replaces(&h, from),
        [("u".to_string(), None), ("ú".to_string(), one_step())]
    );
    assert_eq!(
        ranges(&h),
        [(end, end, "u".to_string()), (end, end + 1, "ú".to_string())]
    );
    let words = h.state().canvas.edit.editing.as_ref().unwrap();
    assert_eq!(words.cursor.pos.offset, end + 1);
    assert!(words.selection().is_empty());
}

#[test]
fn escape_while_the_accents_are_walked_leaves_the_letter_with_no_edit() {
    let end = COSTS.chars().count();
    let (h, from) = replays(vec![
        vec![Event::Text("i".into())],
        vec![deleted(1), preedit("ì")],
        vec![emptied(), commit("i")],
        vec![Event::Text("x".into())],
    ]);
    assert_eq!(
        replaces(&h, from),
        [("i".to_string(), None), ("x".to_string(), None)]
    );
    assert_eq!(
        ranges(&h),
        [
            (end, end, "i".to_string()),
            (end + 1, end + 1, "x".to_string())
        ],
        "the caret stood after the letter"
    );
    assert_eq!(composing(&h), None);
}

#[test]
fn a_deletion_around_the_caret_with_no_text_after_it_is_an_edit_of_its_own() {
    let end = COSTS.chars().count();
    // Alone in its frame, and before a key that is no text.
    let arrow = Event::Key {
        key: Key::ArrowLeft,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    for after in [vec![], vec![arrow]] {
        let mut events = vec![deleted(2)];
        events.extend(after);
        let (h, _) = replays(vec![events]);
        assert_eq!(ranges(&h), [(end - 2, end, String::new())]);
    }
    // Text in a later frame is typed text after the deletion, not a replacement.
    let (h, from) = replays(vec![vec![deleted(1)], vec![Event::Text("x".into())]]);
    assert_eq!(
        replaces(&h, from),
        [(String::new(), None), ("x".to_string(), None)]
    );
}

#[test]
fn an_empty_commit_alone_drops_the_composition_and_writes_nothing() {
    let (mut h, from) = replays(vec![vec![preedit("ㅎ")]]);
    assert_eq!(composing(&h).as_deref(), Some("ㅎ"));
    frame(&mut h, [commit("")]);
    h.run();
    assert_eq!(composing(&h), None, "the composition is gone");
    assert!(replaces(&h, from).is_empty(), "nothing written");
    // The next composition starts afresh.
    frame(&mut h, [preedit("ㄱ")]);
    frame(&mut h, [emptied(), commit("ㄱ")]);
    h.run();
    assert_eq!(replaces(&h, from), [("ㄱ".to_string(), one_step())]);
}
