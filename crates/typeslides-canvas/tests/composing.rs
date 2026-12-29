//! An input method's composition drawn by the widget before it is committed, and the commit
//! drawn until its build comes back: composing costs one element drawn again and one box
//! rastered whatever the deck's size, and asks the session for nothing; the letters of a
//! commit stay drawn, with the caret after them, until the owner settles the edit, and the
//! build that holds it then shows the same picture; the owner hands out one edit at a time and
//! a refused edit is taken back with the caret. The sequences of Korean two-set and three-set
//! typing, Japanese conversion with clauses and Chinese pinyin pass the same way in each of
//! the four CJK scripts.

use crate::harness;

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;

use std::time::Instant;

use egui::{Event, ImeEvent, Key, Modifiers, Pos2};
use egui_kittest::Harness;
use harness::{State, click, frame, harness_of};
use typecore_canvas::OverlayStyle;
use typecore_canvas::{Intent, Mode, Settled, Steps, UNSETTLED_LIMIT};
use typecore_draw::NodeKey;
use typecore_session::Session;
use typecore_session::SourcePatch;
use typecore_text::editing::{TextPos, TextSpan};
use typeslides_canvas::{CanvasState, DeckFonts, SlideCache};
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_render::RenderOptions;
use typeslides_session::SlidesSession;

use crate::common::app_fonts;
use typecore_canvas::Answers;
use typecore_registry::part::PartChanges;
use typeslides_registry::kinds::SLIDE;

const FILE: &str = "slides/bodies.tsx";

/// The free text box's key, and its two paragraphs as written.
fn free() -> NodeKey {
    NodeKey::new("bodies/0").unwrap()
}
const PLAIN: &str = "Plain words here.";

/// The four paragraphs of the scripts box, in Hang, Hans, Hant and Jpan.
fn scripts() -> NodeKey {
    NodeKey::new("bodies/10").unwrap()
}
const SCRIPTS: [&str; 4] = [
    "한국어 문장",
    "简体中文句子",
    "繁體中文句子",
    "日本語の文章",
];

fn deck_files() -> BTreeMap<String, Vec<u8>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/composing");
    typeslides_doc::read_folder(&root).unwrap()
}

/// The composing deck with `extra` more slides after its own, each with a text box: a deck of
/// the size a counting test asks.
fn state_with(extra: usize) -> State {
    let mut files = deck_files();
    if extra > 0 {
        let mut slides = String::new();
        let mut used = String::new();
        for n in 0..extra {
            slides.push_str(&format!(
                "function Extra{n}() {{ return (<Slide layout=\"blank\" key=\"extra{n}\"><TextBox frame={{{{ x: \"1cm\", y: \"1cm\", width: \"9cm\", height: \"3cm\" }}}}><P>Slide {n} words.</P></TextBox></Slide>); }}\n"
            ));
            used.push_str(&format!("    <Extra{n} />\n"));
        }
        let deck = String::from_utf8(files["deck.tsx"].clone()).unwrap();
        let deck = deck
            .replace(
                "import { Layout, Master, Presentation, Shape, Theme } from \"@typeslides/components\";",
                "import { Layout, Master, P, Presentation, Shape, Slide, TextBox, Theme } from \"@typeslides/components\";",
            )
            .replace("    <Long />\n", &format!("    <Long />\n{used}"))
            .replace("export default (", &format!("{slides}\nexport default ("));
        files.insert("deck.tsx".into(), deck.into_bytes());
    }
    let session = Session::from_files(files, ENTRY, Some(app_fonts()));
    let built = session.built().unwrap();
    let deck_model = DeckModel::of(built);
    assert_eq!(deck_model.deck.slides.len(), 2 + extra);
    let fonts = DeckFonts::new(&deck_model.deck, session.files(), session.fonts()).unwrap();
    State {
        session,
        fonts,
        canvas: CanvasState::default(),
        mode: Mode::Edit,
        index: 0,
        intents: Vec::new(),
        hovered: None,
        transform: None,
        overlay: Default::default(),
        marks: Vec::new(),
        label: None,
        keyboard_when_free: true,
        asked: false,
    }
}

/// The screen point at `fraction` across the drawn character `offset` of paragraph
/// `paragraph` of `key`'s words, on the slide now built.
fn on_char(s: &State, key: &NodeKey, paragraph: usize, offset: usize, fraction: f64) -> Pos2 {
    let deck = &DeckModel::of(s.session.built().unwrap()).deck;
    let options = RenderOptions {
        edit_geometry: true,
        ..s.fonts.options()
    };
    let drawn = SlideCache::default()
        .drawn(deck, s.index, &options)
        .unwrap();
    let boxes = drawn.text().char_boxes();
    let c = boxes
        .iter()
        .find(|c| c.key == key.as_str() && c.char.paragraph == paragraph && c.char.offset == offset)
        .unwrap_or_else(|| {
            let held: Vec<_> = boxes
                .iter()
                .filter(|c| c.key == key.as_str())
                .map(|c| (c.char.paragraph, c.char.offset))
                .collect();
            panic!("character {offset} of paragraph {paragraph} of {key:?} among {held:?}")
        });
    s.transform.unwrap().to_screen(
        c.rect.x + c.rect.width * fraction,
        c.rect.y + c.rect.height / 2.0,
    )
}

/// Enters `key`'s words with the caret after character `offset` of paragraph `paragraph`.
fn enter(h: &mut Harness<'static, State>, key: &NodeKey, paragraph: usize, offset: usize) {
    h.state_mut().session.take_drawn_changes();
    h.run();
    let at = on_char(h.state(), key, paragraph, offset - 1, 0.75);
    click(h, at, Modifiers::NONE);
    assert_eq!(caret(h), TextPos::new(paragraph, offset));
}

fn caret(h: &Harness<'static, State>) -> TextPos {
    h.state().canvas.edit.editing.as_ref().unwrap().cursor.pos
}

fn preedit(h: &mut Harness<'static, State>, text: &str, active: Option<Range<usize>>) {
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

fn replaces(h: &Harness<'static, State>) -> Vec<(TextSpan, String)> {
    h.state()
        .intents
        .iter()
        .filter_map(|i| match i {
            Intent::Replace { range, text, .. } => Some((*range, text.clone())),
            _ => None,
        })
        .collect()
}

/// The owner's side of the oldest edit handed out: the replace made as the patch of the
/// literal `literal` (character offsets into it) in the slide's file, built, the slide the
/// build drew dropped from the canvas, and the edit settled.
fn build_edit(h: &mut Harness<'static, State>, literal: &str, range: TextSpan, text: &str) {
    let s = h.state_mut();
    let source = String::from_utf8(s.session.files().read(FILE).unwrap().to_vec()).unwrap();
    let at = source.find(&format!(">{literal}<")).unwrap() + 1;
    let byte = |offset: usize| {
        at + literal
            .char_indices()
            .nth(offset)
            .map_or(literal.len(), |(i, _)| i)
    };
    s.session
        .edit(&[SourcePatch {
            file: FILE.into(),
            range: byte(range.start.offset)..byte(range.end.offset),
            text: text.into(),
        }])
        .unwrap();
    let changes = s.session.take_drawn_changes();
    s.canvas.invalidate(&changes);
    let built = s.session.built().unwrap();
    let deck_model = DeckModel::of(built);
    s.fonts = DeckFonts::new(&deck_model.deck, s.session.files(), s.session.fonts()).unwrap();
    let next = s.canvas.edit.settle(Settled::Built);
    s.intents.extend(next);
}

fn at(paragraph: usize, offset: usize) -> TextPos {
    TextPos::new(paragraph, offset)
}

fn span(a: TextPos, b: TextPos) -> TextSpan {
    TextSpan::between(a, b)
}

#[test]
fn a_composition_event_draws_one_element_and_one_box_whatever_the_decks_size() {
    let mut counts = Vec::new();
    for extra in [18, 198] {
        let mut h = harness_of(state_with(extra));
        enter(&mut h, &free(), 0, 5);
        let asked = h.state().intents.len();
        let cache = h.state().canvas.cache().work();
        let work = h.state().canvas.compose_work();
        let events = ["ㅎ", "하", "한", "한ㄱ", "한그", "한글"];
        for text in events {
            preedit(&mut h, text, None);
            assert!(
                h.state_mut().session.take_drawn_changes().is_empty(),
                "{text}: no build, so no slide's drawing is dropped"
            );
        }
        let s = h.state();
        assert_eq!(
            s.intents.len(),
            asked,
            "composing asks the owner for nothing"
        );
        assert_eq!(
            s.canvas.cache().work(),
            cache,
            "no slide drawn or rastered again"
        );
        let now = s.canvas.compose_work();
        counts.push((
            now.composed - work.composed,
            now.rastered - work.rastered,
            now.pixels - work.pixels,
        ));
        assert!(
            !s.overlay.composition.is_empty(),
            "the composition underlined"
        );
    }
    assert_eq!(counts[0].0, 6, "one element drawn again an event");
    assert_eq!(counts[0].1, 6, "one box rastered an event");
    assert_eq!(counts[0], counts[1], "20 and 200 slides cost the same");
}

#[test]
fn a_commit_stays_drawn_with_its_caret_until_its_build_lands_and_then_nothing_moves() {
    let mut h = harness_of(state_with(0));
    h.state_mut().canvas.overlay_style = OverlayStyle {
        painted: false,
        ..OverlayStyle::default()
    };
    enter(&mut h, &free(), 0, 5);
    preedit(&mut h, "한", None);
    commit(&mut h, "한");
    assert_eq!(replaces(&h), [(span(at(0, 5), at(0, 5)), "한".to_string())]);
    let pending = h.state().overlay.caret;
    let shown = h.render().unwrap();
    // Frames pass with the build not back: the letter and the caret stay.
    for _ in 0..5 {
        h.run();
        assert_eq!(h.state().overlay.caret, pending);
        assert_eq!(caret(&h), at(0, 6));
        assert!(!h.state().canvas.edit.settled());
    }
    assert_eq!(h.render().unwrap(), shown, "nothing flickers while waiting");
    build_edit(&mut h, PLAIN, span(at(0, 5), at(0, 5)), "한");
    h.run();
    assert!(h.state().canvas.edit.settled());
    assert_eq!(h.state().overlay.caret, pending, "the caret does not jump");
    let built = h.render().unwrap();
    // The overlay's box is rastered through a transform moved by whole pixels and the build's
    // picture whole; the engine's `f32` device coordinates round some edge pixels of the two a
    // level apart (`RASTER_LEVELS` in the canvas's composed tests). Laying the box over the
    // picture adds no difference: a box spanning the whole picture shows it exactly.
    let apart = built
        .pixels()
        .zip(shown.pixels())
        .filter(|(a, b)| (0..4).any(|c| a[c].abs_diff(b[c]) > 1))
        .count();
    assert_eq!(
        apart, 0,
        "the build shows what the overlay showed, within the one level a box rastered apart rounds to at its edges"
    );
}

#[test]
fn one_edit_is_handed_out_at_a_time_and_the_next_follows_its_settling() {
    let mut h = harness_of(state_with(0));
    enter(&mut h, &free(), 0, 5);
    commit(&mut h, "한");
    commit(&mut h, "글");
    h.event(Event::Text("!".into()));
    h.run();
    assert_eq!(
        replaces(&h),
        [(span(at(0, 5), at(0, 5)), "한".to_string())],
        "the later edits wait"
    );
    assert_eq!(caret(&h), at(0, 8), "the caret after every letter typed");
    assert_eq!(h.state().canvas.edit.unsettled().count(), 3);
    build_edit(&mut h, PLAIN, span(at(0, 5), at(0, 5)), "한");
    assert_eq!(
        replaces(&h)[1..],
        [(span(at(0, 6), at(0, 6)), "글".to_string())],
        "settling hands out the next, at a place of the build that holds the first"
    );
    build_edit(
        &mut h,
        "Plain한 words here.",
        span(at(0, 6), at(0, 6)),
        "글",
    );
    build_edit(
        &mut h,
        "Plain한글 words here.",
        span(at(0, 7), at(0, 7)),
        "!",
    );
    h.run();
    assert!(h.state().canvas.edit.settled());
    assert_eq!(caret(&h), at(0, 8));
}

#[test]
fn a_refused_edit_is_taken_back_with_the_edits_and_the_caret_after_it() {
    let mut h = harness_of(state_with(0));
    enter(&mut h, &free(), 0, 5);
    commit(&mut h, "한글");
    commit(&mut h, "x");
    assert_eq!(caret(&h), at(0, 8));
    let next = h.state_mut().canvas.edit.settle(Settled::Refused);
    assert_eq!(
        next,
        Some(Intent::Replace {
            key: free(),
            cell: None,
            range: span(at(0, 5), at(0, 5)),
            text: "x".into(),
            steps: Some(Steps::default()),
        }),
        "the edit after the refused one goes where it stands without it"
    );
    assert_eq!(caret(&h), at(0, 6));
    h.run();
    assert!(h.state().overlay.caret.is_some());
}

/// The free box's words with the three characters after the fifth selected by ⇧→, the caret at
/// their end.
fn three_selected() -> Harness<'static, State> {
    let mut h = harness_of(state_with(0));
    enter(&mut h, &free(), 0, 5);
    for _ in 0..3 {
        h.key_press_modifiers(Modifiers::SHIFT, Key::ArrowRight);
    }
    h.run();
    assert_eq!(selected(&h), (at(0, 5), at(0, 8)));
    h
}

/// The selection's other end and the caret.
fn selected(h: &Harness<'static, State>) -> (TextPos, TextPos) {
    let words = h.state().canvas.edit.editing.as_ref().unwrap();
    (words.anchor, words.cursor.pos)
}

/// The owner refuses the oldest edit handed out; the next one, handed out in its turn.
fn refuse(h: &mut Harness<'static, State>) -> Option<(TextSpan, String)> {
    let next = h.state_mut().canvas.edit.settle(Settled::Refused);
    h.run();
    match next {
        Some(Intent::Replace { range, text, .. }) => Some((range, text)),
        None => None,
        other => panic!("{other:?}"),
    }
}

/// What a refused letter was typed over is selected again and drawn so, and the letters typed
/// before the answer came are typed over it too, each refused in its turn.
#[test]
fn what_a_refused_letter_was_typed_over_is_selected_again() {
    let mut h = three_selected();
    let marked = h.state().overlay.selection.clone();
    assert!(!marked.is_empty());
    let over = span(at(0, 5), at(0, 8));
    for letter in ["a", "b"] {
        h.event(Event::Text(letter.into()));
        h.run();
    }
    assert_eq!(replaces(&h), [(over, "a".to_string())]);
    assert!(h.state().overlay.selection.is_empty());
    assert_eq!(refuse(&mut h), Some((over, "b".to_string())));
    assert_eq!(selected(&h), (at(0, 6), at(0, 6)));
    assert_eq!(refuse(&mut h), None);
    assert_eq!(selected(&h), (at(0, 5), at(0, 8)));
    assert_eq!(h.state().overlay.selection, marked);
}

/// A syllable committed over selected words and refused while the next one is composed: the
/// words are selected again and the next syllable stands over them.
#[test]
fn a_refused_syllable_leaves_the_next_one_composed_over_what_it_was_typed_over() {
    let mut h = three_selected();
    let over = span(at(0, 5), at(0, 8));
    for text in ["ㅎ", "하", "한"] {
        preedit(&mut h, text, None);
    }
    commit(&mut h, "한");
    preedit(&mut h, "ㄱ", None);
    assert_eq!(replaces(&h), [(over, "한".to_string())]);
    assert_eq!(refuse(&mut h), None);
    assert_eq!(selected(&h), (at(0, 5), at(0, 8)));
    let words = h.state().canvas.edit.editing.clone().unwrap();
    assert_eq!(words.composition.map(|c| c.text), Some("ㄱ".to_string()));
    preedit(&mut h, "글", None);
    commit(&mut h, "글");
    assert_eq!(replaces(&h)[1..], [(over, "글".to_string())]);
    assert_eq!(refuse(&mut h), None);
    assert_eq!(selected(&h), (at(0, 5), at(0, 8)));
}

#[test]
fn a_build_of_the_same_slide_that_does_not_hold_the_edit_keeps_it_drawn() {
    let mut h = harness_of(state_with(0));
    enter(&mut h, &free(), 0, 5);
    commit(&mut h, "한");
    let pending = h.state().overlay.caret;
    // Another element of the slide changes from outside; the edit is not settled.
    let s = h.state_mut();
    let source = String::from_utf8(s.session.files().read(FILE).unwrap().to_vec()).unwrap();
    let byte = source.find(">Turned words<").unwrap() + 1;
    s.session
        .edit(&[SourcePatch {
            file: FILE.into(),
            range: byte..byte,
            text: "More ".into(),
        }])
        .unwrap();
    let changes = s.session.take_drawn_changes();
    s.canvas.invalidate(&changes);
    h.run();
    assert_eq!(
        h.state().overlay.caret,
        pending,
        "the letter still drawn, the caret after it"
    );
    assert!(!h.state().canvas.edit.settled());
}

#[test]
fn the_edits_waiting_are_bounded() {
    let mut h = harness_of(state_with(0));
    enter(&mut h, &free(), 0, 5);
    for _ in 0..UNSETTLED_LIMIT + 10 {
        h.event(Event::Text("a".into()));
    }
    h.run();
    assert_eq!(h.state().canvas.edit.unsettled().count(), UNSETTLED_LIMIT);
    assert_eq!(caret(&h), at(0, 5 + UNSETTLED_LIMIT));
}

#[test]
fn a_two_set_final_consonant_moves_to_the_next_syllable() {
    let mut h = harness_of(state_with(0));
    enter(&mut h, &free(), 0, 5);
    for text in ["ㅎ", "하", "한"] {
        preedit(&mut h, text, None);
    }
    // ㅏ after 한: the ㄴ starts the next syllable, 하 is committed.
    preedit(&mut h, "", None);
    h.event(Event::Ime(ImeEvent::Commit("하".into())));
    preedit(&mut h, "나", None);
    assert_eq!(replaces(&h), [(span(at(0, 5), at(0, 5)), "하".to_string())]);
    let words = h.state().canvas.edit.editing.clone().unwrap();
    assert_eq!(words.composition.map(|c| c.text), Some("나".to_string()));
    assert_eq!(
        caret(&h),
        at(0, 6),
        "the composition stands after the commit"
    );
    assert_eq!(h.state().overlay.composition.len(), 1);
}

/// The steps each commit hands with its text, for macOS's Korean 2-set as recorded
/// (`hang-2set-space`, `hang-2set-final-moves`): the texts the composition showed, and whether
/// the key that committed the syllable before started it (`joins`) or split it (`splits`).
#[test]
fn a_commit_hands_the_texts_its_composition_showed_as_steps() {
    let mut h = harness_of(state_with(0));
    enter(&mut h, &free(), 0, 5);
    // The edits wait to settle: the first is handed out, all are held in order.
    let steps = |h: &Harness<'static, State>| -> Vec<(String, Option<Steps>)> {
        h.state()
            .canvas
            .edit
            .unsettled()
            .map(|e| (e.text.clone(), e.steps.clone()))
            .collect()
    };
    let of = |texts: &[&str], joins: bool, splits: bool| {
        Some(Steps {
            texts: texts.iter().map(|t| (*t).to_owned()).collect(),
            joins,
            splits,
            typed: false,
        })
    };
    // 한글 and a space: ㄱ commits 한 and starts the next composition; the space is committed
    // with 글.
    for text in ["ㅎ", "하", "한", "한"] {
        preedit(&mut h, text, None);
    }
    commit(&mut h, "한");
    for text in ["ㄱ", "그", "글", "글 "] {
        preedit(&mut h, text, None);
    }
    commit(&mut h, "글 ");
    // 간 and ㅏ: the key commits 가 and starts 나.
    h.event(Event::Key {
        key: Key::Space,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    for text in ["ㄱ", "가", "간", "가"] {
        preedit(&mut h, text, None);
    }
    commit(&mut h, "가");
    preedit(&mut h, "나", None);
    commit(&mut h, "나");
    assert_eq!(
        steps(&h),
        [
            ("한".to_string(), of(&["ㅎ", "하"], false, false)),
            ("글 ".to_string(), of(&["ㄱ", "그", "글"], true, false)),
            ("가".to_string(), of(&["ㄱ", "가", "간"], false, true)),
            ("나".to_string(), of(&[], true, false)),
        ]
    );
}

/// A commit with no `Preedit` of its text before it (winit's order for an input method whose
/// last key changed the syllable, Korean 3-set): a split is read from the syllables, so 가
/// after ㄱ is no split and 가 after 간 is one.
#[test]
fn a_split_is_read_from_the_syllables_not_from_the_order_of_the_events() {
    let mut h = harness_of(state_with(0));
    enter(&mut h, &free(), 0, 5);
    for text in ["ㄱ", "가"] {
        preedit(&mut h, text, None);
    }
    commit(&mut h, "가");
    // 낙 and a vowel: the input method shows 나 and commits it.
    for text in ["ㄴ", "나", "낙", "나"] {
        preedit(&mut h, text, None);
    }
    commit(&mut h, "나");
    let held: Vec<_> = h
        .state()
        .canvas
        .edit
        .unsettled()
        .map(|e| e.steps.clone().map(|s| (s.texts, s.joins, s.splits)))
        .collect();
    assert_eq!(
        held,
        [
            Some((vec!["ㄱ".to_string()], false, false)),
            Some((
                vec!["ㄴ".to_string(), "나".to_string(), "낙".to_string()],
                true,
                true
            )),
        ]
    );
}

/// A key typed between two compositions ends what the commit before it left open, and the
/// texts of a composition in another script are no steps of their own.
#[test]
fn a_typed_key_or_another_script_hands_no_joined_steps() {
    let mut h = harness_of(state_with(0));
    enter(&mut h, &free(), 0, 5);
    for text in ["ㅎ", "하", "한", "한"] {
        preedit(&mut h, text, None);
    }
    commit(&mut h, "한");
    h.event(Event::Text("1".into()));
    h.run();
    for text in ["に", "にほ", "にほん", "日本"] {
        preedit(&mut h, text, None);
    }
    commit(&mut h, "日本");
    let held: Vec<_> = h
        .state()
        .canvas
        .edit
        .unsettled()
        .map(|e| (e.text.clone(), e.steps.clone()))
        .collect();
    assert_eq!(
        held,
        [
            (
                "한".to_string(),
                Some(Steps {
                    texts: vec!["ㅎ".into(), "하".into()],
                    ..Steps::default()
                })
            ),
            ("1".to_string(), None),
            ("日本".to_string(), Some(Steps::default())),
        ]
    );
}

#[test]
fn a_three_set_syllable_commits_when_the_next_initial_comes() {
    let mut h = harness_of(state_with(0));
    enter(&mut h, &free(), 0, 5);
    // 세벌식: initial, medial, final keys are distinct; the final stays.
    for text in ["ㅎ", "하", "한"] {
        preedit(&mut h, text, None);
    }
    commit(&mut h, "한");
    for text in ["ㄱ", "그", "글"] {
        preedit(&mut h, text, None);
    }
    commit(&mut h, "글");
    assert_eq!(
        replaces(&h)[0],
        (span(at(0, 5), at(0, 5)), "한".to_string())
    );
    assert_eq!(caret(&h), at(0, 7));
    assert_eq!(h.state().canvas.edit.unsettled().count(), 2);
}

#[test]
fn backspace_by_jamo_inside_a_composition_redraws_it_smaller() {
    let mut h = harness_of(state_with(0));
    enter(&mut h, &free(), 0, 5);
    let mut widths = Vec::new();
    let mut pictures = Vec::new();
    for text in ["한글", "한그", "한ㄱ", "한"] {
        preedit(&mut h, text, None);
        let marks = &h.state().overlay.composition;
        let ([a, _], _) = marks[0];
        let ([_, b], _) = marks[marks.len() - 1];
        widths.push(b.x - a.x);
        pictures.push(h.render().unwrap());
    }
    // Each step redraws the syllable the input method reduced; the underline spans two
    // full-width syllables until the second is gone.
    assert!(
        pictures.windows(2).all(|p| p[0] != p[1]),
        "every step is drawn"
    );
    assert_eq!(widths[0], widths[1], "{widths:?}");
    assert_eq!(widths[1], widths[2], "{widths:?}");
    assert!(widths[3] < widths[2], "{widths:?}");
    preedit(&mut h, "", None);
    assert!(h.state().overlay.composition.is_empty());
    assert!(replaces(&h).is_empty(), "cancelling writes nothing");
}

/// One preedit of a sequence: its text and its clause being converted.
type Step = (&'static str, Option<Range<usize>>);

/// A composition with clauses in each of the four CJK scripts' paragraphs: the clause being
/// converted is underlined more thickly, the candidates go to it, and the commit is one edit.
#[test]
fn clauses_are_marked_and_committed_alike_in_hang_hans_hant_and_jpan() {
    let sequences: [(&[Step], &str); 4] = [
        (&[("ㅎ", None), ("한", None), ("한자", Some(0..2))], "漢字"),
        (
            &[
                ("n", None),
                ("ni", None),
                ("nihao", None),
                ("你好", Some(0..2)),
            ],
            "你好",
        ),
        (
            &[("ㄋ", None), ("ㄋㄧ", None), ("你好", Some(0..1))],
            "你好",
        ),
        (
            &[
                ("に", None),
                ("にほんご", None),
                ("日本語を", Some(0..3)),
                ("日本語を", Some(3..4)),
            ],
            "日本語を",
        ),
    ];
    for (paragraph, (steps, committed)) in sequences.into_iter().enumerate() {
        let mut h = harness_of(state_with(0));
        let offset = SCRIPTS[paragraph].chars().count();
        enter(&mut h, &scripts(), paragraph, offset);
        let mut placed: Vec<f32> = Vec::new();
        for (text, active) in steps {
            preedit(&mut h, text, active.clone());
            let marks = &h.state().overlay.composition;
            assert!(!marks.is_empty(), "{text}: underlined");
            let thick: Vec<_> = marks.iter().filter(|(_, a)| *a).collect();
            assert_eq!(
                !thick.is_empty(),
                active.is_some(),
                "{text}: the clause marked"
            );
            assert_eq!(caret(&h), at(paragraph, offset), "{text}: the caret stays");
            if active.is_some() {
                // The candidates are placed at the start of the clause being converted.
                let ime = h.output().platform_output.ime.unwrap();
                let ([start, _], _) = thick[0];
                assert!(
                    (ime.cursor_rect.min.x - start.x).abs() < 0.5,
                    "{text}: candidates at the clause, {:?} and {start:?}",
                    ime.cursor_rect
                );
                placed.push(ime.cursor_rect.min.x);
            }
        }
        // Moving to the next clause moves the candidates along the composition.
        assert!(placed.windows(2).all(|w| w[0] < w[1]), "{placed:?}");
        commit(&mut h, committed);
        assert_eq!(
            replaces(&h),
            [(
                span(at(paragraph, offset), at(paragraph, offset)),
                committed.to_string()
            )],
            "paragraph {paragraph}"
        );
        assert_eq!(caret(&h), at(paragraph, offset + committed.chars().count()));
    }
}

fn ime_asked(h: &Harness<'static, State>) -> bool {
    h.output().platform_output.ime.is_some()
}

fn unsettled(h: &Harness<'static, State>) -> Vec<(TextSpan, String)> {
    h.state()
        .canvas
        .edit
        .unsettled()
        .map(|e| (e.range, e.text.clone()))
        .collect()
}

/// The last paragraph of the free box and its length.
const LAST: &str = "한글 문단입니다.";

#[test]
fn the_input_method_stays_asked_for_between_a_commit_and_its_build_and_over_a_selection() {
    let mut h = harness_of(state_with(0));
    let end = LAST.chars().count();
    enter(&mut h, &free(), 1, end);
    preedit(&mut h, "한", None);
    commit(&mut h, "한");
    // The caret stands past the words the slide's drawing holds until the build comes back.
    for _ in 0..3 {
        h.run();
        assert!(ime_asked(&h), "every frame before the build");
        assert_eq!(caret(&h), at(1, end + 1));
    }
    // A new paragraph the drawing does not hold yet: the caret stands on it, and composing
    // there is drawn.
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(caret(&h), at(2, 0));
    for _ in 0..3 {
        h.run();
        assert!(ime_asked(&h), "on a paragraph not built yet");
    }
    preedit(&mut h, "가", None);
    assert!(ime_asked(&h));
    assert!(
        !h.state().overlay.composition.is_empty(),
        "the composition drawn"
    );
    commit(&mut h, "가");
    h.key_press_modifiers(Modifiers::SHIFT, Key::ArrowLeft);
    h.run();
    assert!(
        !h.state()
            .canvas
            .edit
            .editing
            .as_ref()
            .unwrap()
            .selection()
            .is_empty(),
        "words selected"
    );
    assert!(ime_asked(&h), "and over a selection");
}

/// What macOS hands in one frame when a key commits a composition: the empty preedit, the
/// commit, and the key.
fn commit_with_key(h: &mut Harness<'static, State>, text: &str, key: Key) {
    frame(
        h,
        [
            Event::Ime(ImeEvent::Preedit {
                text: String::new(),
                active_range_chars: None,
            }),
            Event::Ime(ImeEvent::Commit(text.into())),
            Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    h.run();
}

#[test]
fn a_key_in_the_frame_of_a_commit_moves_the_caret_in_the_words_with_the_commit() {
    // Right at the end of a paragraph, the commit making it one character longer, goes to the
    // next paragraph's start.
    let mut h = harness_of(state_with(0));
    let end = PLAIN.chars().count();
    enter(&mut h, &free(), 0, end);
    preedit(&mut h, "한", None);
    commit_with_key(&mut h, "한", Key::ArrowRight);
    assert_eq!(caret(&h), at(1, 0));
    commit(&mut h, "가");
    assert_eq!(
        unsettled(&h),
        [
            (span(at(0, end), at(0, end)), "한".to_string()),
            (span(at(1, 0), at(1, 0)), "가".to_string()),
        ]
    );
    // End goes to the end of the words with the commit, not with the composition it replaced
    // (four kana committed as three kanji).
    let mut h = harness_of(state_with(0));
    enter(&mut h, &free(), 0, 5);
    preedit(&mut h, "にほんご", None);
    commit_with_key(&mut h, "日本語", Key::End);
    assert_eq!(caret(&h), at(0, end + 3));
}

#[test]
fn a_press_ends_the_composition_and_asks_the_platform_to_end_its_own() {
    let mut h = harness_of(state_with(0));
    enter(&mut h, &free(), 0, 5);
    preedit(&mut h, "한", None);
    let at_char = on_char(h.state(), &free(), 0, 1, 0.5);
    h.hover_at(at_char);
    h.run();
    frame(
        &mut h,
        [Event::PointerButton {
            pos: at_char,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }],
    );
    let ime = h.output().platform_output.ime.unwrap();
    assert!(
        ime.should_interrupt_composition,
        "the press frame interrupts the input method"
    );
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
    assert_eq!(replaces(&h), [(span(at(0, 5), at(0, 5)), "한".to_string())]);
}

#[test]
fn the_input_method_stays_asked_for_while_the_window_is_not_focused() {
    let mut h = harness_of(state_with(0));
    enter(&mut h, &free(), 0, 5);
    preedit(&mut h, "한", None);
    // The focus loss commits the composition and asks the platform to end its own, in an
    // output that keeps the input method on.
    h.input_mut().focused = false;
    frame(&mut h, [Event::WindowFocused(false)]);
    let ime = h
        .output()
        .platform_output
        .ime
        .expect("asked for at the focus loss");
    assert!(
        ime.should_interrupt_composition,
        "the focus loss interrupts the input method"
    );
    assert_eq!(replaces(&h), [(span(at(0, 5), at(0, 5)), "한".to_string())]);
    for _ in 0..3 {
        h.run();
        assert!(ime_asked(&h), "every frame the window is not focused");
    }
    // Back in focus, the first key composes in the words where the commit left the caret.
    h.input_mut().focused = true;
    frame(&mut h, [Event::WindowFocused(true)]);
    assert!(ime_asked(&h));
    preedit(&mut h, "ㄱ", None);
    commit(&mut h, "ㄱ");
    assert_eq!(
        unsettled(&h),
        [
            (span(at(0, 5), at(0, 5)), "한".to_string()),
            (span(at(0, 6), at(0, 6)), "ㄱ".to_string()),
        ]
    );
}

/// A composition that starts just after the input method asked to delete characters around the
/// caret (a keyboard that composes a syllable again from the one it wrote) stands in their
/// place, over the words drawn with the commit before it: nothing is deleted on its own, and
/// its commit replaces them as one edit.
#[test]
fn a_composition_after_a_deletion_around_the_caret_stands_over_the_characters() {
    let mut h = harness_of(state_with(0));
    enter(&mut h, &free(), 0, 5);
    commit(&mut h, "한");
    // The deletion and the composition arrive in one frame.
    frame(
        &mut h,
        [
            Event::Ime(ImeEvent::DeleteSurrounding {
                before_chars: 1,
                after_chars: 0,
            }),
            Event::Ime(ImeEvent::Preedit {
                text: "하".into(),
                active_range_chars: None,
            }),
        ],
    );
    h.run();
    assert_eq!(
        unsettled(&h),
        [(span(at(0, 5), at(0, 5)), "한".to_string())]
    );
    let words = h.state().canvas.edit.editing.as_ref().unwrap();
    assert_eq!(words.selection(), span(at(0, 5), at(0, 6)));
    assert!(!h.state().overlay.composition.is_empty());
    commit(&mut h, "하");
    assert_eq!(
        unsettled(&h),
        [
            (span(at(0, 5), at(0, 5)), "한".to_string()),
            (span(at(0, 5), at(0, 6)), "하".to_string()),
        ]
    );
    assert_eq!(caret(&h), at(0, 6));
}

/// One composition key inside a paragraph of 2,000 characters: what it draws is the
/// same as in a short body (one element, one box), and its time is printed for the report.
#[test]
fn a_composition_key_in_a_long_paragraph_draws_one_element_and_one_box() {
    let mut s = state_with(0);
    s.index = 1;
    let mut h = harness_of(s);
    let long = NodeKey::new("long/0").unwrap();
    h.run();
    let length = {
        let s = h.state();
        let deck = &DeckModel::of(s.session.built().unwrap()).deck;
        let options = RenderOptions {
            edit_geometry: true,
            ..s.fonts.options()
        };
        let drawn = SlideCache::default().drawn(deck, 1, &options).unwrap();
        drawn
            .text()
            .char_boxes()
            .into_iter()
            .filter(|c| c.key == long.as_str())
            .map(|c| c.char.offset + 1)
            .max()
            .unwrap()
    };
    assert!(length >= 2000, "{length}");
    // The paragraph runs past its frame; the caret goes inside it, where a press lands.
    enter(&mut h, &long, 0, length / 4);
    let work = h.state().canvas.compose_work();
    let laid = h.state().fonts.memo().work();
    let events = ["ㅎ", "하", "한", "한ㄱ", "한그", "한글"];
    let mut times = Vec::new();
    let mut pixels = Vec::new();
    for text in events {
        let before = h.state().canvas.compose_work().pixels;
        let started = Instant::now();
        preedit(&mut h, text, None);
        times.push(started.elapsed().as_secs_f64() * 1000.0);
        pixels.push(h.state().canvas.compose_work().pixels - before);
    }
    // The first key rasters the box the element reaches; each key after it only the rows from
    // the box's top to the last row it changed, which is the whole box when the key moves a
    // line break and every later break with it.
    eprintln!("pixels rastered a key: {pixels:?}");
    assert!(
        pixels[1..].iter().all(|&p| p <= pixels[0])
            && pixels[1..].iter().filter(|&&p| p < pixels[0]).count() >= 3,
        "the keys after the first raster less than the box: {pixels:?}"
    );
    let now = h.state().canvas.compose_work();
    assert_eq!(
        now.composed - work.composed,
        6,
        "one element drawn again an event"
    );
    assert_eq!(now.rastered - work.rastered, 6, "one box rastered an event");
    // Through the chain's memo a key lays out and measures the lines it changed, not the
    // paragraph: a Hangul insertion can push every later break, so the lines laid are bounded
    // by the paragraph's lines after the edit, the runs measured by the pieces of those lines.
    let after = h.state().fonts.memo().work();
    let (lines, reused, measured) = (
        after.wrap.lines_laid - laid.wrap.lines_laid,
        after.wrap.lines_reused - laid.wrap.lines_reused,
        after.measured - laid.measured,
    );
    eprintln!(
        "six keys through the memo: {lines} lines laid, {reused} reused, {measured} runs measured"
    );
    assert!(
        reused > lines,
        "the keys reuse most lines: {lines} laid, {reused} reused"
    );
    assert!(measured <= 6 * 16, "{measured} runs measured in six keys");
    times.sort_by(f64::total_cmp);
    let idle = idle_frames(&mut h);
    eprintln!("idle frame with the composition kept: median {idle:.1} ms");
    eprintln!(
        "one composition key in a 2,000-character paragraph: median {:.1} ms, range {:.1} to {:.1} ms (frame included)",
        times[times.len() / 2],
        times[0],
        times[times.len() - 1]
    );
}

/// One composition key in a box of a slide holding 300 text boxes: what it draws is one element
/// and one box, and its time (the slide's drawing taken over with the element put in it) is
/// printed for the report.
/// The screen after a series of keys, each drawing again only the rows it changed over the box's
/// texture, is the screen of the last key rastered whole: the same pixels, byte for byte.
#[test]
fn keys_drawing_their_rows_again_show_the_box_the_last_key_rasters_whole() {
    let long = NodeKey::new("long/0").unwrap();
    let screen = |keys: &[&str]| {
        let mut s = state_with(0);
        s.index = 1;
        s.canvas.overlay_style = OverlayStyle {
            painted: false,
            ..OverlayStyle::default()
        };
        let mut h = harness_of(s);
        h.run();
        enter(&mut h, &long, 0, 500);
        let mut pixels = Vec::new();
        for text in keys {
            let before = h.state().canvas.compose_work().pixels;
            preedit(&mut h, text, None);
            pixels.push(h.state().canvas.compose_work().pixels - before);
        }
        (h.render().unwrap(), pixels)
    };
    let (series, pixels) = screen(&["ㅎ", "하", "한", "한ㄱ", "한그"]);
    let (whole, first) = screen(&["한그"]);
    assert!(
        pixels[1..].iter().any(|&p| p < first[0]),
        "some keys draw only their rows again: {pixels:?} against {first:?}"
    );
    let apart = series
        .pixels()
        .zip(whole.pixels())
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(
        apart, 0,
        "the rows drawn again stand where the box has them"
    );
}

/// A slide drawn again while a composition stands (a build landed, the installed faces changed)
/// may be drawn in faces read from other files under the same names, which its items name
/// alike: the next key rasters the box whole, not only the rows where the items differ.
#[test]
fn a_key_after_the_slide_is_drawn_again_rasters_the_box_whole() {
    let mut h = harness_of(state_with(0));
    enter(&mut h, &free(), 0, 5);
    let mut pixels = Vec::new();
    let key = |h: &mut Harness<'static, State>, text: &str| {
        let before = h.state().canvas.compose_work().pixels;
        preedit(h, text, None);
        h.state().canvas.compose_work().pixels - before
    };
    pixels.push(key(&mut h, "ㅎ"));
    pixels.push(key(&mut h, "하"));
    // The installed faces change under the slide's families: the canvas drops its drawing
    // (`SlideCache::invalidate_installed` drops it so) and the build's chain is made again.
    let s = h.state_mut();
    let slide = DeckModel::of(s.session.built().unwrap()).deck.slides[0]
        .key
        .clone();
    s.canvas
        .invalidate(&PartChanges::of(SLIDE, [slide.as_str()]));
    let built = s.session.built().unwrap();
    let deck_model = DeckModel::of(built);
    s.fonts = DeckFonts::new(&deck_model.deck, s.session.files(), s.session.fonts()).unwrap();
    pixels.push(key(&mut h, "한"));
    assert!(
        pixels[1] < pixels[0],
        "the second key draws its rows: {pixels:?}"
    );
    assert_eq!(
        pixels[2], pixels[0],
        "the key after the build rasters the box whole: {pixels:?}"
    );
}

#[test]
fn a_composition_key_on_a_crowded_slide_draws_one_element_and_one_box() {
    let mut files = deck_files();
    let mut boxes = String::new();
    for n in 0..300 {
        let (x, y) = (0.4 + f64::from(n % 15) * 2.2, 0.4 + f64::from(n / 15) * 0.9);
        boxes.push_str(&format!(
            "      <TextBox frame={{{{ x: \"{x}cm\", y: \"{y}cm\", width: \"2.1cm\", height: \"0.85cm\" }}}}><P>w{n}</P></TextBox>\n"
        ));
    }
    let crowded = format!(
        "import {{ P, Slide, TextBox }} from \"@typeslides/components\";\n\nexport default function Long() {{\n  return (\n    <Slide layout=\"blank\" key=\"long\">\n{boxes}    </Slide>\n  );\n}}\n"
    );
    files.insert("slides/long.tsx".into(), crowded.into_bytes());
    let session = Session::from_files(files, ENTRY, Some(app_fonts()));
    let fonts = DeckFonts::new(
        &DeckModel::of(session.built().unwrap()).deck,
        session.files(),
        session.fonts(),
    )
    .unwrap();
    let mut h = harness_of(State {
        session,
        fonts,
        canvas: CanvasState::default(),
        mode: Mode::Edit,
        index: 1,
        intents: Vec::new(),
        hovered: None,
        transform: None,
        overlay: Default::default(),
        marks: Vec::new(),
        label: None,
        keyboard_when_free: true,
        asked: false,
    });
    let first = NodeKey::new("long/0").unwrap();
    h.run();
    enter(&mut h, &first, 0, 2);
    let work = h.state().canvas.compose_work();
    let mut times = Vec::new();
    for text in ["ㅎ", "하", "한", "한ㄱ", "한그", "한글"] {
        let started = Instant::now();
        preedit(&mut h, text, None);
        times.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    let now = h.state().canvas.compose_work();
    assert_eq!(
        now.composed - work.composed,
        6,
        "one element drawn again an event"
    );
    assert_eq!(now.rastered - work.rastered, 6, "one box rastered an event");
    times.sort_by(f64::total_cmp);
    let idle = idle_frames(&mut h);
    eprintln!("idle frame with the composition kept: median {idle:.1} ms");
    eprintln!(
        "one composition key on a slide of 300 text boxes: median {:.1} ms, range {:.1} to {:.1} ms (frame included)",
        times[times.len() / 2],
        times[0],
        times[times.len() - 1]
    );
}

/// The median time of a frame that changes nothing, in ms: what a composition key adds is the
/// key's time less this.
fn idle_frames(h: &mut Harness<'static, State>) -> f64 {
    let mut times: Vec<f64> = (0..6)
        .map(|_| {
            let started = Instant::now();
            h.run();
            started.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

/// Words whose body the drawing does not answer (a cell the element does not hold) keep the
/// input method asked for, at the place it had: without an answer the platform turns it off
/// and drops what it composes.
#[test]
fn the_input_method_stays_asked_for_where_the_drawing_answers_no_caret() {
    let mut h = harness_of(state_with(0));
    enter(&mut h, &free(), 0, 5);
    let placed = h.output().platform_output.ime.unwrap().cursor_rect;
    h.state_mut().canvas.edit.editing.as_mut().unwrap().cell = Some((5, 5));
    for _ in 0..3 {
        h.run();
        let ime = h.output().platform_output.ime.expect("still asked for");
        assert_eq!(ime.cursor_rect, placed, "at the place it had");
    }
}
