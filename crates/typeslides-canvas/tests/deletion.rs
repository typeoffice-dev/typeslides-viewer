//! The units a Backspace and a Delete take with modifiers (PowerPoint 16.114, measured: ⌥⌫, ⌘⌫
//! and ⌘⇧⌫ delete back to where ⌥← goes; ⌥⌦ forward to where ⌥→ goes, and from a word's start
//! the space after it; ⌘⌦ deletes nothing), and linked text: the caret steps over a run of it,
//! a click inside it lands at its nearer edge, a deletion that reaches into it takes it whole,
//! and the overlay marks it, with its label under the pointer and beside the caret. Text the
//! document computes takes no caret from a press, which is handed to the owner once it is let go
//! there, and a drag out of it selects it whole. With the marks left undrawn the rules stay. A
//! field's words are one piece to the caret the same way.

use crate::harness;

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use harness::{State, click, harness_of, state, state_edited};
use typecore_canvas::Answers;
use typecore_canvas::OverlayStyle;
use typecore_canvas::{ChangedText, Intent, LinkKind, LinkedText, Mode, Settled};
use typecore_draw::NodeKey;
use typecore_text::editing::{TextPos, TextSpan};
use typeslides_canvas::SlideCache;
use typeslides_doc::DeckModel;
use typeslides_render::RenderOptions;

/// The second paragraph of the note: 「Costs held.」.
fn note() -> NodeKey {
    NodeKey::new("words/1").unwrap()
}

/// The screen point at `fraction` across character `offset` of the note's second paragraph.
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
        .unwrap();
    let t = s.transform.unwrap();
    t.to_screen(
        c.rect.x + c.rect.width * fraction,
        c.rect.y + c.rect.height / 2.0,
    )
}

fn caret(h: &Harness<'static, State>) -> TextPos {
    h.state().canvas.edit.editing.as_ref().unwrap().cursor.pos
}

/// The words of the note with the caret at `offset` of its second paragraph.
fn at(offset: usize) -> Harness<'static, State> {
    let mut h = harness_of(state(Mode::Edit, 0, true));
    h.state_mut().session.take_drawn_changes();
    h.run();
    let point = match offset {
        0 => on_char(h.state(), 0, 0.1),
        n => on_char(h.state(), n - 1, 0.9),
    };
    click(&mut h, point, Modifiers::NONE);
    assert_eq!(caret(&h), TextPos::new(1, offset));
    h.state_mut().intents.clear();
    h
}

/// The range the last key asked to delete; none when it asked for nothing.
fn deleted(
    h: &mut Harness<'static, State>,
    key: Key,
    modifiers: Modifiers,
) -> Option<(usize, usize)> {
    h.state_mut().intents.clear();
    h.event(Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    });
    h.run();
    h.state().intents.iter().find_map(|i| match i {
        Intent::Replace { range, text, .. } if text.is_empty() => {
            assert_eq!((range.start.paragraph, range.end.paragraph), (1, 1));
            Some((range.start.offset, range.end.offset))
        }
        _ => None,
    })
}

#[test]
fn option_and_command_backspace_delete_the_word_before_the_caret() {
    for modifiers in [
        Modifiers::ALT,
        Modifiers::COMMAND,
        Modifiers::COMMAND | Modifiers::SHIFT,
    ] {
        let mut h = at(10);
        // 「Costs held|.」: back to the start of 「held」.
        assert_eq!(
            deleted(&mut h, Key::Backspace, modifiers),
            Some((6, 10)),
            "{modifiers:?}"
        );
    }
    // Without a modifier, one grapheme.
    let mut h = at(10);
    assert_eq!(
        deleted(&mut h, Key::Backspace, Modifiers::NONE),
        Some((9, 10))
    );
}

#[test]
fn option_delete_takes_the_word_after_and_from_its_start_the_space_too() {
    // 「|Costs held.」: the word and the space after it.
    let mut h = at(0);
    assert_eq!(deleted(&mut h, Key::Delete, Modifiers::ALT), Some((0, 6)));
    // 「Co|sts held.」: to the word's end.
    let mut h = at(2);
    assert_eq!(deleted(&mut h, Key::Delete, Modifiers::ALT), Some((2, 5)));
    // ⌘⌦ deletes nothing.
    let mut h = at(2);
    assert_eq!(deleted(&mut h, Key::Delete, Modifiers::COMMAND), None);
}

/// 「Costs」 marked as linked text. The overlay is computed and not painted: the harness holds no
/// UI font for the label.
fn linked(h: &mut Harness<'static, State>) {
    h.state_mut().canvas.overlay_style = OverlayStyle {
        painted: false,
        ..OverlayStyle::default()
    };
    h.state_mut().canvas.edit.linked = vec![LinkedText {
        key: note(),
        cell: None,
        range: TextSpan::between(TextPos::new(1, 0), TextPos::new(1, 5)),
        kind: LinkKind::Variable,
        label: "변수 · 비용".into(),
    }];
    h.run();
}

#[test]
fn the_caret_steps_over_linked_text_and_a_deletion_into_it_takes_it_whole() {
    let mut h = at(5);
    linked(&mut h);
    // ← from its end goes to its start, as over one piece.
    h.key_press(Key::ArrowLeft);
    h.run();
    assert_eq!(caret(&h), TextPos::new(1, 0));
    h.key_press(Key::ArrowRight);
    h.run();
    assert_eq!(caret(&h), TextPos::new(1, 5));
    // Backspace at its end asks for the whole run, which the owner refuses with its reason: the
    // caret stands at its end again, as before the key.
    assert_eq!(
        deleted(&mut h, Key::Backspace, Modifiers::NONE),
        Some((0, 5))
    );
    assert_eq!(caret(&h), TextPos::new(1, 0));
    assert_eq!(h.state_mut().canvas.edit.settle(Settled::Refused), None);
    h.run();
    assert_eq!(caret(&h), TextPos::new(1, 5));
    let words = h.state().canvas.edit.editing.as_ref().unwrap();
    assert!(words.selection().is_empty());
}

#[test]
fn a_click_inside_linked_text_puts_the_caret_at_its_nearer_edge_and_the_overlay_marks_it() {
    let mut h = at(8);
    linked(&mut h);
    let mark = &h.state().overlay.linked;
    assert_eq!(mark.len(), 1);
    assert_eq!(mark[0].kind, LinkKind::Variable);
    assert_eq!(mark[0].lines.len(), 1, "one line a run on one line");
    assert!(mark[0].label.is_none(), "no label while the caret is away");
    assert!(
        h.query_by_label("변수 · 비용").is_none(),
        "nothing reads a label not drawn"
    );
    let inside = on_char(h.state(), 1, 0.5);
    click(&mut h, inside, Modifiers::NONE);
    assert_eq!(caret(&h), TextPos::new(1, 0));
    let inside = on_char(h.state(), 3, 0.5);
    click(&mut h, inside, Modifiers::NONE);
    assert_eq!(caret(&h), TextPos::new(1, 5));
    assert_eq!(
        h.state().overlay.linked[0].label.as_deref(),
        Some("변수 · 비용"),
        "the label while the caret stands beside the run"
    );
    assert!(
        h.query_by_label("변수 · 비용").is_some(),
        "a screen reader reads the label drawn over the run"
    );
}

/// The label of [`computed`] text, on its two lines and as a screen reader reads it.
const NUMBER: &str = "Number of page 7\nChanges when the pages are reordered";
const NUMBER_READ: &str = "Number of page 7, Changes when the pages are reordered";

/// 「Costs」 marked as text the document computes.
fn computed(h: &mut Harness<'static, State>) {
    linked(h);
    let text = &mut h.state_mut().canvas.edit.linked[0];
    text.kind = LinkKind::Computed;
    text.label = NUMBER.into();
    h.run();
}

/// The primary button pressed or let go at `at`.
fn button(h: &mut Harness<'static, State>, at: Pos2, pressed: bool) {
    h.event(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    h.run();
}

#[test]
fn a_press_on_computed_text_puts_no_caret_and_enters_no_words() {
    let mut h = at(8);
    computed(&mut h);
    for offset in [1, 3] {
        let inside = on_char(h.state(), offset, 0.5);
        click(&mut h, inside, Modifiers::NONE);
        assert_eq!(caret(&h), TextPos::new(1, 8), "at {offset}");
    }
    // The keys take the caret over it as over any linked text.
    h.key_press(Key::Home);
    h.run();
    assert_eq!(caret(&h), TextPos::new(1, 0));
    h.key_press(Key::ArrowRight);
    h.run();
    assert_eq!(caret(&h), TextPos::new(1, 5));
    // With no words edited, a press on it selects the element.
    for _ in 0..2 {
        h.key_press(Key::Escape);
        h.run();
    }
    assert!(h.state().canvas.edit.selected.is_empty());
    let inside = on_char(h.state(), 1, 0.5);
    click(&mut h, inside, Modifiers::NONE);
    assert_eq!(h.state().canvas.edit.selected, [note()]);
    assert!(h.state().canvas.edit.editing.is_none());
    // A press on the letters beside it enters the words there.
    let beside = on_char(h.state(), 7, 0.1);
    click(&mut h, beside, Modifiers::NONE);
    assert_eq!(caret(&h), TextPos::new(1, 7));
}

/// The runs of computed text the owner was handed, and forgets.
fn handed(h: &mut Harness<'static, State>) -> Vec<(NodeKey, TextSpan)> {
    std::mem::take(&mut h.state_mut().intents)
        .into_iter()
        .filter_map(|i| match i {
            Intent::PressComputed { key, cell, range } => {
                assert_eq!(cell, None);
                Some((key, range))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_press_let_go_on_computed_text_hands_its_run_to_the_owner() {
    let run = TextSpan::between(TextPos::new(1, 0), TextPos::new(1, 5));
    let mut h = at(8);
    computed(&mut h);
    handed(&mut h);
    // While its words are edited, and after a wander inside the run.
    let inside = on_char(h.state(), 1, 0.5);
    click(&mut h, inside, Modifiers::NONE);
    assert_eq!(handed(&mut h), [(note(), run)]);
    h.hover_at(inside);
    h.run();
    button(&mut h, inside, true);
    assert_eq!(handed(&mut h), [], "nothing before the release");
    let along = on_char(h.state(), 3, 0.5);
    h.hover_at(along);
    h.run();
    button(&mut h, along, false);
    assert_eq!(handed(&mut h), [(note(), run)]);
    // A press with ⇧ extends the selection, and one with ⌘ asks for nothing.
    click(&mut h, inside, Modifiers::SHIFT);
    click(&mut h, inside, Modifiers::COMMAND);
    assert_eq!(handed(&mut h), []);
    // Outside the words: the press selects the element and hands the run over.
    for _ in 0..2 {
        h.key_press(Key::Escape);
        h.run();
    }
    click(&mut h, inside, Modifiers::NONE);
    assert_eq!(h.state().canvas.edit.selected, [note()]);
    assert_eq!(handed(&mut h), [(note(), run)]);
    // A drag from it moves the element and hands no run over, nor does a press beside it.
    h.hover_at(inside);
    h.run();
    button(&mut h, inside, true);
    let away = inside + egui::vec2(30.0, 20.0);
    h.hover_at(away);
    h.run();
    button(&mut h, away, false);
    assert!(
        h.state()
            .intents
            .iter()
            .any(|i| matches!(i, Intent::Move { .. })),
        "{:?}",
        h.state().intents
    );
    assert_eq!(handed(&mut h), []);
    let beside = on_char(h.state(), 7, 0.1);
    click(&mut h, beside, Modifiers::NONE);
    assert_eq!(handed(&mut h), []);
}

#[test]
fn with_the_marks_undrawn_the_caret_and_a_press_treat_computed_text_the_same() {
    let mut h = at(8);
    computed(&mut h);
    h.state_mut().canvas.edit.changed = vec![ChangedText {
        key: note(),
        cell: None,
        range: TextSpan::between(TextPos::new(1, 0), TextPos::new(1, 5)),
        label: "Changed".into(),
    }];
    h.state_mut().canvas.edit.unmarked = true;
    let over = on_char(h.state(), 2, 0.5);
    h.hover_at(over);
    h.run();
    assert!(h.state().overlay.linked.is_empty());
    assert!(h.state().overlay.changed.is_empty());
    assert!(h.query_by_label(NUMBER_READ).is_none());
    handed(&mut h);
    click(&mut h, over, Modifiers::NONE);
    assert_eq!(caret(&h), TextPos::new(1, 8));
    assert_eq!(handed(&mut h).len(), 1);
    h.key_press(Key::Home);
    h.run();
    h.key_press(Key::ArrowRight);
    h.run();
    assert_eq!(caret(&h), TextPos::new(1, 5));
}

#[test]
fn words_stated_elsewhere_are_locked_as_computed_text_is_and_carry_no_mark() {
    let run = TextSpan::between(TextPos::new(1, 0), TextPos::new(1, 5));
    let mut h = at(8);
    computed(&mut h);
    h.state_mut().canvas.edit.linked[0].kind = LinkKind::Elsewhere;
    let inside = on_char(h.state(), 2, 0.5);
    h.hover_at(inside);
    h.run();
    assert!(h.state().overlay.linked.is_empty());
    assert!(h.query_by_label(NUMBER_READ).is_none());
    handed(&mut h);
    click(&mut h, inside, Modifiers::NONE);
    assert_eq!(caret(&h), TextPos::new(1, 8));
    assert_eq!(handed(&mut h), [(note(), run)]);
}

#[test]
fn a_drag_out_of_computed_text_selects_it_whole_with_what_it_passes() {
    let mut h = at(8);
    computed(&mut h);
    let from = on_char(h.state(), 1, 0.5);
    h.hover_at(from);
    h.run();
    button(&mut h, from, true);
    // Inside it nothing is selected.
    let inside = on_char(h.state(), 3, 0.5);
    h.hover_at(inside);
    h.run();
    let ends = |h: &Harness<'static, State>| {
        let words = h.state().canvas.edit.editing.as_ref().unwrap();
        (words.anchor.offset, words.cursor.pos.offset)
    };
    assert_eq!(ends(&h), (8, 8));
    let out = on_char(h.state(), 7, 0.1);
    h.hover_at(out);
    h.run();
    button(&mut h, out, false);
    assert_eq!(ends(&h), (0, 7));
}

#[test]
fn the_label_stands_while_the_pointer_is_over_the_run_and_is_read_on_one_line() {
    let mut h = at(11);
    computed(&mut h);
    let label = |h: &Harness<'static, State>| h.state().overlay.linked[0].label.clone();
    assert_eq!(label(&h), None);
    let over = on_char(h.state(), 2, 0.5);
    h.hover_at(over);
    h.run();
    assert_eq!(label(&h).as_deref(), Some(NUMBER));
    assert!(h.query_by_label(NUMBER_READ).is_some());
    // The letters of the line before, which the label may not cover, end above the run.
    let mark = &h.state().overlay.linked[0];
    let before = mark.before.expect("a line stands before the run's");
    assert!(before.bottom() <= mark.lines[0][0].y + 0.5, "{mark:?}");
    let beside = on_char(h.state(), 7, 0.5);
    h.hover_at(beside);
    h.run();
    assert_eq!(label(&h), None);
    assert!(h.query_by_label(NUMBER_READ).is_none());
}

#[test]
fn a_run_a_build_changed_is_outlined_and_read_while_its_owner_names_it() {
    let mut h = at(8);
    computed(&mut h);
    assert!(h.state().overlay.changed.is_empty());
    h.state_mut().canvas.edit.changed = vec![ChangedText {
        key: note(),
        cell: None,
        range: TextSpan::between(TextPos::new(1, 0), TextPos::new(1, 5)),
        label: "Changed".into(),
    }];
    h.run();
    let overlay = &h.state().overlay;
    assert_eq!(overlay.changed.len(), 1);
    assert_eq!(overlay.changed[0].lines, overlay.linked[0].lines);
    assert!(h.query_by_label("Changed").is_some());
    h.state_mut().canvas.edit.changed.clear();
    h.run();
    assert!(h.state().overlay.changed.is_empty());
}

/// The note's second paragraph reading 「Costs 」 and a date field (characters 6 on, one piece
/// to the caret), with the caret at `offset` of it.
fn with_field(offset: usize) -> Harness<'static, State> {
    let s = state_edited("tests/deck", Mode::Edit, 0, true, |files| {
        let words = String::from_utf8(files["slides/words.tsx"].clone())
            .unwrap()
            .replace("import { Notes, P,", "import { Field, Notes, P,")
            .replace(
                "<P>Costs held.</P>",
                "<P>Costs <Field id=\"{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}\" type=\"datetime1\">2026-12-11</Field></P>",
            );
        files.insert("slides/words.tsx".into(), words.into_bytes());
    });
    let mut h = harness_of(s);
    h.state_mut().session.take_drawn_changes();
    h.run();
    let point = on_char(h.state(), offset - 1, 0.9);
    click(&mut h, point, Modifiers::NONE);
    assert_eq!(caret(&h), TextPos::new(1, offset));
    h.state_mut().intents.clear();
    h
}

/// The field's span in the note's second paragraph, as its words are drawn.
fn field_span(h: &Harness<'static, State>) -> (usize, usize) {
    let s = h.state();
    let deck = &DeckModel::of(s.session.built().unwrap()).deck;
    let options = RenderOptions {
        edit_geometry: true,
        ..s.fonts.options()
    };
    let drawn = SlideCache::default()
        .drawn(deck, s.index, &options)
        .unwrap();
    let field: Vec<usize> = drawn
        .text()
        .char_boxes()
        .into_iter()
        .filter(|c| c.key == note().as_str() && c.char.paragraph == 1 && c.char.field)
        .map(|c| c.char.offset)
        .collect();
    assert!(field.len() > 1, "the field draws its words: {field:?}");
    (field[0], field[field.len() - 1] + 1)
}

#[test]
fn the_caret_steps_over_a_field_and_a_click_inside_it_stands_at_its_nearer_edge() {
    let mut h = with_field(6);
    let (start, end) = field_span(&h);
    assert_eq!(start, 6);
    // → from the field's start goes past it whole, ← back again.
    h.key_press(Key::ArrowRight);
    h.run();
    assert_eq!(caret(&h), TextPos::new(1, end));
    h.key_press(Key::ArrowLeft);
    h.run();
    assert_eq!(caret(&h), TextPos::new(1, start));
    // ⇧→ selects the field whole.
    h.event(Event::Key {
        key: Key::ArrowRight,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::SHIFT,
    });
    h.run();
    let words = h.state().canvas.edit.editing.as_ref().unwrap();
    assert_eq!(
        (words.anchor, words.cursor.pos),
        (TextPos::new(1, start), TextPos::new(1, end))
    );
    // A click on the field's first character stands at its start, one on its last at its end.
    let first = on_char(h.state(), start, 0.9);
    click(&mut h, first, Modifiers::NONE);
    assert_eq!(caret(&h), TextPos::new(1, start));
    let last = on_char(h.state(), end - 1, 0.1);
    click(&mut h, last, Modifiers::NONE);
    assert_eq!(caret(&h), TextPos::new(1, end));
    // A deletion that reaches into it takes it whole.
    assert_eq!(
        deleted(&mut h, Key::Backspace, Modifiers::NONE),
        Some((start, end))
    );
}
