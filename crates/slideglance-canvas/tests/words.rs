//! Words edited through the widget over a writable session: a press on a drawn character puts
//! the caret there, a typed letter is one replace the session builds, one slide is drawn
//! again and the caret comes back after the letter; an input method's composition is
//! replaced as it changes and underlined until it is committed; a drag selects words; Backspace
//! takes a whole Hangul syllable. The caret, the selection and the underline drawn are the
//! answers of the body `slideglance-text` laid out, carried onto the screen.

mod common;
mod harness;

use egui::{Event, ImeEvent, Key, Modifiers, Pos2};
use egui_kittest::Harness;
use harness::{State, click, harness_of, state};
use slideglance_canvas::{DeckFonts, Editing, Intent, Mode, SlideCache};
use slideglance_draw::NodeKey;
use slideglance_render::RenderOptions;
use slideglance_session::SourcePatch;
use slideglance_text::editing::{TextPos, TextSpan};

const FILE: &str = "slides/words.tsx";

/// The second paragraph of the note, whose characters the tests address from 0.
const COSTS: &str = "Costs held.";

fn note() -> NodeKey {
    NodeKey::new("words/1").unwrap()
}

/// The screen point at `fraction` across the drawn character `offset` of the note's second
/// paragraph, and half way down it.
fn on_char(s: &State, offset: usize, fraction: f64) -> Pos2 {
    let deck = &s.session.built().unwrap().deck;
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
    s.canvas.invalidate(changes.all, &changes.slides);
    let built = s.session.built().unwrap();
    s.fonts = DeckFonts::new(&built.deck, s.session.files(), s.session.fonts()).unwrap();
}

fn editing(h: &Harness<'static, State>) -> TextPos {
    h.state().canvas.edit.editing.as_ref().unwrap().cursor.pos
}

/// The caret the body of the slide now drawn answers at `pos`, on the screen.
fn caret_at(s: &State, pos: TextPos) -> [Pos2; 2] {
    let deck = &s.session.built().unwrap().deck;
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
                text: letter.into()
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

#[test]
fn a_composition_is_replaced_as_it_changes_underlined_and_then_committed() {
    let mut h = harness_of(state(Mode::Edit, 0, true));
    h.state_mut().session.take_drawn_changes();
    h.run();
    let at = on_char(h.state(), COSTS.chars().count() - 1, 0.75);
    click(&mut h, at, Modifiers::NONE);
    for text in ["ㄱ", "가", "각"] {
        h.event(Event::Ime(ImeEvent::Preedit {
            text: text.into(),
            active_range_chars: Some(0..1),
        }));
        h.run();
        apply_last(&mut h);
        h.run();
        let marks = &h.state().overlay.composition;
        assert_eq!(marks.len(), 1, "{text}: one underline segment");
        assert!(marks[0].1, "{text}: the clause being converted");
        assert_eq!(editing(&h), TextPos::new(1, 12));
    }
    let asked = h.state().intents.len();
    h.event(Event::Ime(ImeEvent::Commit("각".into())));
    h.run();
    assert_eq!(
        h.state().intents.len(),
        asked,
        "the composed text already stands: nothing to replace"
    );
    assert!(h.state().overlay.composition.is_empty());
    // Backspace after the committed syllable takes it whole, as PowerPoint does (reading 1).
    h.key_press(Key::Backspace);
    h.run();
    match h.state().intents.last() {
        Some(Intent::Replace { range, text, .. }) => {
            assert_eq!((range.start.offset, range.end.offset), (11, 12));
            assert!(text.is_empty());
        }
        other => panic!("{other:?}"),
    }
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
