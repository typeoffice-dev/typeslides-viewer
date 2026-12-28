//! Words edited through the widget over a writable session: a press on a drawn character puts
//! the caret there, a typed letter is one replace the session builds, one slide is drawn
//! again and the caret comes back after the letter; an input method's composition is
//! replaced as it changes and underlined until it is committed; a drag selects words; Backspace
//! takes a whole Hangul syllable. The caret, the selection and the underline drawn are the
//! answers of the body `typeslides-text` laid out, carried onto the screen.

use crate::harness;

use egui::{Event, ImeEvent, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use harness::{State, click, frame, harness_of, harness_stepping, state};
use typecore_canvas::Answers;
use typecore_canvas::{Asked, Editing, Ending, Intent, Mode, Settled, Trigger};
use typecore_draw::NodeKey;
use typecore_session::SourcePatch;
use typecore_text::editing::{TextPos, TextSpan};
use typeslides_canvas::{DeckFonts, SlideCache};
use typeslides_doc::DeckModel;
use typeslides_render::RenderOptions;

const FILE: &str = "slides/words.tsx";

/// The second paragraph of the note, whose characters the tests address from 0.
const COSTS: &str = "Costs held.";

fn note() -> NodeKey {
    NodeKey::new("words/1").unwrap()
}

/// The screen point at `fraction` across the drawn character `offset` of the note's second
/// paragraph, and half way down it.
fn on_char(s: &State, offset: usize, fraction: f64) -> Pos2 {
    let deck = &DeckModel::of(s.session.built().unwrap()).deck;
    let options = RenderOptions {
        edit_geometry: true,
        ..s.fonts.options()
    };
    let drawn = SlideCache::default()
        .drawn(deck, s.index, &options)
        .unwrap();
    let c = drawn
        .text()
        .char_boxes()
        .into_iter()
        .find(|c| c.key == note().as_str() && c.char.paragraph == 1 && c.char.offset == offset)
        .unwrap_or_else(|| panic!("character {offset} of the note's second paragraph"));
    let t = s.transform.unwrap();
    t.to_screen(
        c.rect.x + c.rect.width * fraction,
        c.rect.y + c.rect.height / 2.0,
    )
}

/// Applies the last intent, a replace in the note's second paragraph, as the source patch it
/// stands for, and feeds the slides the build redrew to the canvas.
fn apply_last(h: &mut Harness<'static, State>) {
    let s = h.state_mut();
    let Some(Intent::Replace {
        key, range, text, ..
    }) = s.intents.last().cloned()
    else {
        panic!("{:?}", s.intents.last())
    };
    assert_eq!(key, note());
    assert_eq!((range.start.paragraph, range.end.paragraph), (1, 1));
    let source = String::from_utf8(s.session.files().read(FILE).unwrap().to_vec()).unwrap();
    let paragraph = source.find(COSTS).unwrap();
    let byte = |offset: usize| {
        paragraph
            + source[paragraph..]
                .char_indices()
                .nth(offset)
                .map_or(source.len() - paragraph, |(i, _)| i)
    };
    s.session
        .edit(&[SourcePatch {
            file: FILE.into(),
            range: byte(range.start.offset)..byte(range.end.offset),
            text,
        }])
        .unwrap();
    let changes = s.session.take_drawn_changes();
    s.canvas.invalidate(&changes);
    let next = s.canvas.edit.settle(Settled::Built);
    s.intents.extend(next);
    let built = s.session.built().unwrap();
    let deck_model = DeckModel::of(built);
    s.fonts = DeckFonts::new(&deck_model.deck, s.session.files(), s.session.fonts()).unwrap();
}

fn editing(h: &Harness<'static, State>) -> TextPos {
    h.state().canvas.edit.editing.as_ref().unwrap().cursor.pos
}

/// The caret the body of the slide now drawn answers at `pos`, on the screen.
fn caret_at(s: &State, pos: TextPos) -> [Pos2; 2] {
    let deck = &DeckModel::of(s.session.built().unwrap()).deck;
    let options = RenderOptions {
        edit_geometry: true,
        ..s.fonts.options()
    };
    let drawn = SlideCache::default()
        .drawn(deck, s.index, &options)
        .unwrap();
    let c = drawn.body(&note(), None).unwrap().caret(pos).unwrap();
    let t = s.transform.unwrap();
    [t.to_screen(c.from.x, c.from.y), t.to_screen(c.to.x, c.to.y)]
}

#[test]
fn a_typed_letter_is_one_replace_that_redraws_one_slide_with_the_caret_after_it() {
    let mut h = harness_of(state(Mode::Edit, 0, true));
    h.state_mut().session.take_drawn_changes();
    h.run();
    // The right half of the full stop: the caret after it, at the paragraph's end.
    let at = on_char(h.state(), COSTS.chars().count() - 1, 0.75);
    click(&mut h, at, Modifiers::NONE);
    assert_eq!(editing(&h), TextPos::new(1, 11));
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
    assert_eq!(
        h.state().overlay.caret,
        Some(caret_at(h.state(), TextPos::new(1, 11)))
    );
    // The input method is told where the caret stands, to place its candidates beside it.
    let caret = caret_at(h.state(), TextPos::new(1, 11));
    let ime = h
        .output()
        .platform_output
        .ime
        .expect("the input method asked for");
    assert_eq!(
        ime.cursor_rect,
        egui::Rect::from_two_pos(caret[0], caret[1])
    );
    for (round, letter) in ["a", "b", "c"].into_iter().enumerate() {
        let held = h.state().canvas.cache().work();
        h.event(Event::Text(letter.into()));
        h.run();
        let typed = TextPos::new(1, 11 + round);
        assert_eq!(
            h.state().intents.last(),
            Some(&Intent::Replace {
                key: note(),
                cell: None,
                range: TextSpan::between(typed, typed),
                text: letter.into(),
                steps: None,
            })
        );
        assert_eq!(
            h.state().canvas.cache().work(),
            held,
            "asking draws nothing"
        );
        apply_last(&mut h);
        h.run();
        let work = h.state().canvas.cache().work();
        assert_eq!(
            (work.drawn - held.drawn, work.rastered - held.rastered),
            (1, 1),
            "round {round}: the one slide drawn and rasterised once"
        );
        let after = TextPos::new(1, 12 + round);
        assert_eq!(editing(&h), after);
        assert_eq!(
            h.state().overlay.caret,
            Some(caret_at(h.state(), after)),
            "round {round}: the caret after the letter, on the slide built"
        );
    }
    // An arrow key moves the caret and asks for nothing; ⇧ selects.
    let asked = h.state().intents.len();
    h.key_press(Key::ArrowLeft);
    h.run();
    assert_eq!(editing(&h), TextPos::new(1, 13));
    h.key_press_modifiers(Modifiers::SHIFT, Key::ArrowLeft);
    h.run();
    assert_eq!(h.state().intents.len(), asked);
    assert!(
        h.state().overlay.caret.is_none(),
        "no caret over a selection"
    );
    assert_eq!(h.state().overlay.selection.len(), 1);
}

/// Enters the note's words with the caret after its second paragraph's last character.
fn enter_words(h: &mut Harness<'static, State>) {
    h.state_mut().session.take_drawn_changes();
    h.run();
    let at = on_char(h.state(), COSTS.chars().count() - 1, 0.75);
    click(h, at, Modifiers::NONE);
}

fn primary(at: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// The words selected, from their first place to their last.
fn selected(h: &Harness<'static, State>) -> (TextPos, TextPos) {
    let words = h.state().canvas.edit.editing.as_ref().expect("words");
    let of = words.selection();
    (of.start, of.end)
}

fn preedit(h: &mut Harness<'static, State>, text: &str, active: Option<std::ops::Range<usize>>) {
    h.event(Event::Ime(ImeEvent::Preedit {
        text: text.into(),
        active_range_chars: active,
    }));
    h.run();
}

/// What macOS sends to commit a composition: the empty preedit, then the commit.
fn commit(h: &mut Harness<'static, State>, text: &str) {
    preedit(h, "", None);
    h.event(Event::Ime(ImeEvent::Commit(text.into())));
    h.run();
}

fn replaces(h: &Harness<'static, State>) -> Vec<(usize, usize, String)> {
    h.state()
        .intents
        .iter()
        .filter_map(|i| match i {
            Intent::Replace { range, text, .. } => {
                Some((range.start.offset, range.end.offset, text.clone()))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn composing_asks_for_no_edit_and_the_commit_asks_for_one() {
    let mut h = harness_of(state(Mode::Edit, 0, true));
    enter_words(&mut h);
    let asked = h.state().intents.len();
    for text in ["ㅎ", "하", "한", "한ㄱ", "한그", "한글"] {
        preedit(&mut h, text, Some(0..text.chars().count()));
        assert_eq!(
            h.state().intents.len(),
            asked,
            "{text}: no edit while composing"
        );
        assert!(
            h.state_mut().session.take_drawn_changes().is_empty(),
            "{text}: no build while composing"
        );
        assert_eq!(editing(&h), TextPos::new(1, 11), "{text}: the caret stays");
    }
    assert!(
        h.state()
            .canvas
            .edit
            .editing
            .as_ref()
            .unwrap()
            .composition
            .is_some()
    );
    commit(&mut h, "한글");
    assert_eq!(replaces(&h), [(11, 11, "한글".to_string())]);
    assert!(
        h.state()
            .canvas
            .edit
            .editing
            .as_ref()
            .unwrap()
            .composition
            .is_none()
    );
    assert_eq!(editing(&h), TextPos::new(1, 13));
}

#[test]
fn a_two_set_hangul_sequence_commits_one_syllable_at_a_time() {
    let mut h = harness_of(state(Mode::Edit, 0, true));
    enter_words(&mut h);
    let asked = h.state().intents.len();
    for text in ["ㅎ", "하", "한"] {
        preedit(&mut h, text, Some(0..1));
    }
    // The next consonant commits the syllable and starts the next composition.
    commit(&mut h, "한");
    apply_last(&mut h);
    h.run();
    for text in ["ㄱ", "그", "글"] {
        preedit(&mut h, text, Some(0..1));
    }
    commit(&mut h, "글");
    apply_last(&mut h);
    h.run();
    assert_eq!(h.state().intents.len() - asked, 2);
    assert_eq!(
        replaces(&h),
        [(11, 11, "한".to_string()), (12, 12, "글".to_string())]
    );
    assert_eq!(editing(&h), TextPos::new(1, 13));
}

#[test]
fn backspace_inside_a_syllable_shrinks_the_composition_and_the_last_jamo_cancels_it() {
    let mut h = harness_of(state(Mode::Edit, 0, true));
    enter_words(&mut h);
    let asked = h.state().intents.len();
    for text in ["한", "하", "ㅎ"] {
        preedit(&mut h, text, Some(0..1));
    }
    let c = h
        .state()
        .canvas
        .edit
        .editing
        .as_ref()
        .unwrap()
        .composition
        .clone();
    assert_eq!(c.map(|c| c.text), Some("ㅎ".to_string()));
    preedit(&mut h, "", None);
    assert!(
        h.state()
            .canvas
            .edit
            .editing
            .as_ref()
            .unwrap()
            .composition
            .is_none()
    );
    assert_eq!(h.state().intents.len(), asked, "cancelling writes nothing");
}

#[test]
fn a_composition_the_canvas_ends_is_committed_once_and_the_input_methods_own_commit_is_dropped() {
    let mut h = harness_of(state(Mode::Edit, 0, true));
    enter_words(&mut h);
    preedit(&mut h, "각", Some(0..1));
    let asked = h.state().intents.len();
    assert!(matches!(
        h.state_mut().canvas.edit.interrupt(Trigger::Undo),
        Some(Intent::Replace { .. })
    ));
    h.event(Event::Ime(ImeEvent::Commit("각".into())));
    h.run();
    assert_eq!(
        h.state().intents.len(),
        asked,
        "the duplicate commit writes nothing"
    );
}

#[test]
fn ending_a_composition_asks_the_platform_to_interrupt_its_own_once() {
    let mut h = harness_of(state(Mode::Edit, 0, true));
    enter_words(&mut h);
    preedit(&mut h, "각", Some(0..1));
    assert!(
        !h.output()
            .platform_output
            .ime
            .unwrap()
            .should_interrupt_composition,
        "a standing composition is not interrupted"
    );
    assert!(h.state_mut().canvas.edit.interrupt(Trigger::Undo).is_some());
    h.run();
    assert!(
        h.output()
            .platform_output
            .ime
            .unwrap()
            .should_interrupt_composition,
        "the frame after the end interrupts the input method"
    );
    h.run();
    assert!(
        !h.output()
            .platform_output
            .ime
            .unwrap()
            .should_interrupt_composition
    );
}

#[test]
fn every_trigger_ends_a_composition_as_the_table_says() {
    for trigger in Trigger::ALL {
        let mut h = harness_of(state(Mode::Edit, 0, true));
        enter_words(&mut h);
        preedit(&mut h, "각", Some(0..1));
        let words = h.state_mut().canvas.edit.editing.as_mut().unwrap();
        let intent = words.end(trigger);
        assert!(words.composition.is_none());
        match trigger.ending() {
            Ending::Commit => assert!(
                matches!(&intent, Some(Intent::Replace { text, .. }) if text == "각"),
                "{trigger:?}"
            ),
            Ending::Cancel => assert!(intent.is_none(), "{trigger:?}"),
        }
    }
}

#[test]
fn a_press_elsewhere_in_the_words_commits_the_composition_before_moving_the_caret() {
    let mut h = harness_of(state(Mode::Edit, 0, true));
    enter_words(&mut h);
    preedit(&mut h, "각", Some(0..1));
    let asked = replaces(&h).len();
    let at = on_char(h.state(), 0, 0.1);
    click(&mut h, at, Modifiers::NONE);
    let after = replaces(&h)[asked..].to_vec();
    assert_eq!(after, [(11, 11, "각".to_string())]);
    assert_eq!(
        editing(&h),
        TextPos::new(1, 0),
        "the press placed the caret before the text"
    );
}

#[test]
fn candidates_are_placed_at_the_caret_even_over_a_selection() {
    let mut h = harness_of(state(Mode::Edit, 0, true));
    enter_words(&mut h);
    h.key_press_modifiers(Modifiers::SHIFT, Key::ArrowLeft);
    h.run();
    assert!(
        h.state().overlay.caret.is_none(),
        "a selection hides the caret"
    );
    assert!(h.state().overlay.ime_caret.is_some());
}

#[test]
fn a_drag_over_words_selects_them_and_typing_replaces_the_selection() {
    let mut h = harness_of(state(Mode::Edit, 0, true));
    h.state_mut().session.take_drawn_changes();
    h.run();
    let from = on_char(h.state(), 0, 0.1);
    let to = on_char(h.state(), 4, 0.9);
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    h.hover_at(to);
    h.run();
    let w = h.state().canvas.edit.editing.clone().unwrap();
    assert_eq!(
        (w.selection().start, w.selection().end),
        (TextPos::new(1, 0), TextPos::new(1, 5))
    );
    assert_eq!(h.state().overlay.selection.len(), 1, "one line, one box");
    h.drop_at(to);
    h.run();
    h.event(Event::Text("Spend".into()));
    h.run();
    match h.state().intents.last() {
        Some(Intent::Replace { range, text, .. }) => {
            assert_eq!((range.start.offset, range.end.offset), (0, 5));
            assert_eq!(text, "Spend");
        }
        other => panic!("{other:?}"),
    }
    apply_last(&mut h);
    h.run();
    assert_eq!(editing(&h), TextPos::new(1, 5));
}

/// A drag over words made while one frame was drawn selects what it passed.
#[test]
fn a_whole_drag_of_one_frame_selects_the_words_it_passed() {
    let mut h = harness_of(state(Mode::Edit, 0, true));
    h.run();
    let from = on_char(h.state(), 0, 0.1);
    let to = on_char(h.state(), 4, 0.9);
    let events = [
        Event::PointerMoved(from),
        primary(from, true),
        Event::PointerMoved(to),
        primary(to, false),
    ];
    frame(&mut h, events);
    h.run();
    assert_eq!(selected(&h), (TextPos::new(1, 0), TextPos::new(1, 5)));
}

/// A word pressed twice is selected, and stays so while the pointer moves before it is let go; a
/// third press selects the paragraph.
#[test]
fn a_double_press_selects_a_word_and_a_triple_one_the_paragraph() {
    // Two presses in a row stand two frames apart, within the delay of a double press.
    let mut h = harness_stepping(state(Mode::Edit, 0, true), 0.05);
    h.run();
    let at = on_char(h.state(), 7, 0.5);
    let click = |h: &mut Harness<'static, State>| {
        frame(h, [Event::PointerMoved(at), primary(at, true)]);
    };
    click(&mut h);
    let caret = selected(&h);
    assert_eq!(caret.0, caret.1, "one press puts the caret");
    frame(&mut h, [primary(at, false)]);
    click(&mut h);
    let held = (TextPos::new(1, 6), TextPos::new(1, 10));
    assert_eq!(selected(&h), held);
    let back = on_char(h.state(), 2, 0.5);
    frame(&mut h, [Event::PointerMoved(back)]);
    assert_eq!(selected(&h), held);
    frame(&mut h, [Event::PointerMoved(at), primary(at, false)]);
    click(&mut h);
    assert_eq!(
        selected(&h),
        (TextPos::new(1, 0), TextPos::new(1, COSTS.chars().count()))
    );
    frame(&mut h, [primary(at, false)]);
    assert!(replaces(&h).is_empty(), "nothing of the words changes");
}

/// 「텍스트 편집 끝내기」 and 「텍스트 편집」 from a menu ask the canvas, which answers at its next
/// draw as Escape and Enter do: the words are left with the note kept selected, then entered
/// again with the caret at their end.
#[test]
fn a_menu_asks_to_leave_the_words_and_to_enter_them_again() {
    let mut h = harness_of(state(Mode::Edit, 0, true));
    enter_words(&mut h);
    assert!(h.state().canvas.edit.editing.is_some());
    h.state_mut().canvas.edit.ask(Asked::LeaveWords);
    h.run();
    assert!(h.state().canvas.edit.editing.is_none());
    assert_eq!(h.state().canvas.edit.selected, vec![note()]);
    assert_eq!(h.state().canvas.edit.asked, None);
    h.state_mut().canvas.edit.ask(Asked::EnterWords);
    h.run();
    let words = h.state().canvas.edit.editing.as_ref().expect("entered");
    assert_eq!(words.key, note());
    assert!(
        h.state()
            .intents
            .iter()
            .any(|i| matches!(i, Intent::Text(Some(_))))
    );
}

/// A secondary press on the note while nothing is selected selects it and starts no drag; one
/// on the slide where no element is clears the selection.
#[test]
fn a_secondary_press_selects_the_element_under_it_in_edit_mode() {
    let mut h = harness_of(state(Mode::Edit, 0, true));
    h.run();
    let at = on_char(h.state(), 1, 0.5);
    h.hover_at(at);
    h.run();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.run();
    }
    assert_eq!(h.state().canvas.edit.selected, vec![note()]);
    assert!(h.state().canvas.edit.drag.is_none());
    assert!(h.state().canvas.edit.editing.is_none());
}
