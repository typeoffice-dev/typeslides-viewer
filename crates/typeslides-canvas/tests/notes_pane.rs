//! The notes pane's notes on the shared canvas: each slide's notes drawn once at the pane's
//! width, kept through an edit of another slide, drawn again for the slide an edit changed
//! alone and all drawn again when the pane is set otherwise; in words mode a press on the
//! notes enters their body and a letter typed is one replace of the body's words, which the
//! canvas draws alone until the build lands.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use crate::common;

use common::app_fonts;
use egui::{Event, ImeEvent, Pos2, Shape, TextureId, vec2};
use egui_kittest::Harness;
use typecore_canvas::hit::Answers;
use typecore_canvas::page::{PageDrawer, PageDrawing};
use typecore_canvas::{Intent, Mode, PageTransform, Zoom};
use typecore_draw::{NodeKey, Rect};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_render::element_style::Composing;
use typecore_render::text::Composed;
use typecore_session::{Session, SourcePatch};
use typecore_text::editing::{TextPos, TextSpan};
use typeslides_canvas::{DeckFonts, NotesCache, NotesCanvas, NotesPaneDrawer, NotesState};
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_model::deck::Deck;
use typeslides_render::{NotesPaneOptions, RenderOptions};
use typeslides_session::SlidesSession;

fn session() -> Session {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/deck");
    let files = typeslides_doc::read_folder(&root).unwrap();
    let mut s = Session::from_files(files, ENTRY, Some(app_fonts()));
    assert!(s.problem().is_none(), "{:?}", s.problem());
    s.take_drawn_changes();
    s
}

fn deck(s: &Session) -> Arc<Deck> {
    Arc::clone(&DeckModel::of(s.built().unwrap()).deck)
}

fn pane(width: f64) -> NotesPaneOptions {
    NotesPaneOptions {
        width,
        inset: 8.0,
        font_size_pt: 12.0,
        font_family: None,
        font_family_ea: None,
        colour: None,
    }
}

/// `text` put after `after` in `file`, the change the build reports given to `cache`.
fn insert(s: &mut Session, cache: &mut NotesCache, file: &str, after: &str, text: &str) {
    let source = String::from_utf8(s.files().read(file).unwrap().to_vec()).unwrap();
    let at = source.find(after).unwrap() + after.len();
    s.edit(&[SourcePatch {
        file: file.into(),
        range: at..at,
        text: text.into(),
    }])
    .unwrap();
    cache.invalidate(&s.take_drawn_changes());
}

fn draw(cache: &mut NotesCache, s: &Session, index: usize, width: f64) {
    cache
        .drawn(&deck(s), index, &pane(width), &RenderOptions::default())
        .unwrap();
}

/// The key of the notes body of the slide at `index`.
fn body(deck: &Deck, index: usize) -> NodeKey {
    NodeKey::new(format!("notes:{}/1", deck.slides[index].key)).unwrap()
}

#[test]
fn notes_are_drawn_once_and_again_only_for_the_slide_an_edit_changed_or_a_new_pane() {
    let mut s = session();
    let mut cache = NotesCache::default();
    draw(&mut cache, &s, 0, 600.0);
    draw(&mut cache, &s, 1, 600.0);
    draw(&mut cache, &s, 0, 600.0);
    assert_eq!(cache.work(), 2, "notes drawn before are kept");

    insert(
        &mut s,
        &mut cache,
        "slides/columns.tsx",
        "Down the column",
        "x",
    );
    draw(&mut cache, &s, 0, 600.0);
    assert_eq!(
        cache.work(),
        2,
        "an edit of another slide keeps these notes"
    );

    insert(
        &mut s,
        &mut cache,
        "slides/words.tsx",
        "Open with the regions",
        "!",
    );
    draw(&mut cache, &s, 0, 600.0);
    draw(&mut cache, &s, 1, 600.0);
    assert_eq!(cache.work(), 4, "both slides edited draw their notes again");

    draw(&mut cache, &s, 0, 400.0);
    draw(&mut cache, &s, 1, 400.0);
    assert_eq!(
        cache.work(),
        6,
        "a pane set otherwise draws every slide's notes again"
    );
}

/// The deck of `s` with `count` relationships of its notes master, as a build of its own.
fn mastered(s: &Session, count: usize) -> Arc<Deck> {
    let mut deck = Arc::unwrap_or_clone(deck(s));
    let master = deck.notes_master.get_or_insert_default();
    master.rels = (0..count)
        .map(|i| Relationship {
            id: format!("rId{i}"),
            kind: RelKind::Image,
            target: RelTarget::Asset(format!("ppt/media/picture{i}.png")),
        })
        .collect();
    Arc::new(deck)
}

/// The notes are drawn again under another notes master alone, whichever build brings it: also
/// one that takes the place in memory of the build before it.
#[test]
fn notes_are_drawn_again_when_a_build_brings_another_notes_master() {
    let s = session();
    let mut cache = NotesCache::default();
    let mut draw = |deck: &Arc<Deck>| {
        cache
            .drawn(deck, 0, &pane(600.0), &RenderOptions::default())
            .unwrap();
        cache.work()
    };
    let one = mastered(&s, 1);
    assert_eq!(draw(&one), 1);
    assert_eq!(draw(&one), 1, "the same build");
    assert_eq!(draw(&mastered(&s, 1)), 1, "a build with the same master");
    assert_eq!(draw(&mastered(&s, 2)), 2, "another master");
    assert_eq!(draw(&one), 3, "the first again");
    for i in 0..20 {
        let build = mastered(&s, 3 + i % 2);
        assert_eq!(draw(&build), 4 + i as u64, "build {i}");
        drop(build);
    }
}

/// A picture the notes master names is part of what the notes are drawn under: other bytes under
/// its name draw them again, and the same bytes do not.
#[test]
fn notes_are_drawn_again_when_a_picture_of_the_notes_master_changes() {
    let s = session();
    let mut cache = NotesCache::default();
    let mut draw = |bytes: &[u8]| {
        let mut deck = Arc::unwrap_or_clone(mastered(&s, 1));
        let path = "ppt/media/picture0.png".to_owned();
        deck.assets.insert(path, bytes.to_vec());
        cache
            .drawn(&Arc::new(deck), 0, &pane(600.0), &RenderOptions::default())
            .unwrap();
        cache.work()
    };
    assert_eq!(draw(b"one"), 1);
    assert_eq!(draw(b"one"), 1, "the same picture");
    assert_eq!(draw(b"other"), 2, "another picture under the name");
}

/// The times of notes drawn already, asked for again in the same build, under a notes master of
/// 1, 4 and 16 times the size: the master is no part of a frame.
#[test]
fn notes_kept_cost_the_same_under_a_notes_master_of_any_size() {
    let s = session();
    let times = [2_000, 8_000, 32_000].map(|count| {
        let deck = mastered(&s, count);
        let mut cache = NotesCache::default();
        let mut asked = || {
            for _ in 0..20 {
                cache
                    .drawn(&deck, 0, &pane(600.0), &RenderOptions::default())
                    .unwrap();
            }
        };
        asked();
        let least = (0..9)
            .map(|_| {
                let from = Instant::now();
                asked();
                from.elapsed()
            })
            .min()
            .unwrap_or_default();
        assert_eq!(cache.work(), 1);
        least
    });
    let grown = times[2].as_secs_f64() / times[0].as_secs_f64();
    assert!(grown < 4.0, "{grown:.1} times, {times:?}");
}

#[test]
fn the_notes_body_takes_a_caret_and_its_words_not_built_yet_are_drawn_alone() {
    let s = session();
    let deck = deck(&s);
    let fonts = DeckFonts::new(&deck, s.files(), s.fonts()).unwrap();
    let options = fonts.edit_options();
    let pane = pane(600.0);
    let mut cache = NotesCache::default();
    let notes = cache.drawn(&deck, 0, &pane, &options).unwrap();
    let key = body(&deck, 0);
    assert!(
        notes.drawn.holds_text(&key),
        "the body's words take a caret"
    );

    let drawer = NotesPaneDrawer::new(&deck, &options, &pane);
    let edits = [Composed {
        range: TextSpan {
            start: TextPos::new(0, 0),
            end: TextPos::new(0, 0),
        },
        text: "가",
    }];
    let composing = Composing {
        key: key.as_str(),
        cell: None,
        edits: &edits,
        refit: false,
        crop: None,
    };
    let alone = drawer
        .compose(0, &composing, notes.drawn.drawn_for())
        .unwrap()
        .unwrap();
    let composed = notes
        .drawn
        .with_elements(&[(key.as_str().to_owned(), alone)])
        .unwrap();
    assert!(composed.holds_text(&key));
    assert_ne!(composed.list(), notes.drawn.list());
}

/// Words typed in the middle of the notes and not built yet: the pane drawn whole with them is
/// the pane their build draws, a line taller when they take one.
#[test]
fn the_notes_with_words_not_built_yet_are_drawn_as_their_build_draws_them() {
    let mut s = session();
    let before = deck(&s);
    let fonts = DeckFonts::new(&before, s.files(), s.fonts()).unwrap();
    let options = fonts.edit_options();
    let pane = pane(600.0);
    let mut cache = NotesCache::default();
    let notes = cache.drawn(&before, 0, &pane, &options).unwrap();
    let key = body(&before, 0);

    let words = "every one of them, the smallest first and then the next, so that nobody has to \
                 ask where theirs went, and ";
    let at = TextPos::new(0, "Open with ".chars().count());
    let edits = [Composed {
        range: TextSpan { start: at, end: at },
        text: words,
    }];
    let composing = [Composing {
        key: key.as_str(),
        cell: None,
        edits: &edits,
        refit: false,
        crop: None,
    }];
    let typed = NotesPaneDrawer::new(&before, &options, &pane)
        .compose_page(0, &composing, notes.drawn.drawn_for())
        .unwrap()
        .expect("the notes hold the body");
    assert!(
        typed.size().1 > notes.drawn.size().1,
        "the words take another line: {:?} over {:?}",
        typed.size(),
        notes.drawn.size()
    );

    insert(&mut s, &mut cache, "slides/words.tsx", "Open with ", words);
    let after = deck(&s);
    let fonts = DeckFonts::new(&after, s.files(), s.fonts()).unwrap();
    let built = cache
        .drawn(&after, 0, &pane, &fonts.edit_options())
        .unwrap();
    assert_eq!(typed.list(), built.drawn.list());

    let elsewhere = [Composing {
        key: "words/note",
        ..composing[0]
    }];
    let options = fonts.edit_options();
    let other = NotesPaneDrawer::new(&after, &options, &pane)
        .compose_page(0, &elsewhere, built.drawn.drawn_for())
        .unwrap();
    assert!(other.is_none(), "the slide's own words are not the notes'");
}

struct Pane {
    session: Session,
    fonts: DeckFonts,
    state: NotesState,
    intents: Vec<Intent>,
    transform: Option<PageTransform>,
    index: usize,
}

fn harness() -> Harness<'static, Pane> {
    harness_on(0)
}

/// The notes pane of the slide at `index` on the canvas in words mode.
fn harness_on(index: usize) -> Harness<'static, Pane> {
    let session = session();
    let fonts = DeckFonts::new(&deck(&session), session.files(), session.fonts()).unwrap();
    let pane_state = Pane {
        session,
        fonts,
        state: NotesState::default(),
        intents: Vec::new(),
        transform: None,
        index,
    };
    let mut h = Harness::builder()
        .with_step_dt(0.25)
        .with_size(vec2(800.0, 300.0))
        .build_ui_state(
            |ui, p: &mut Pane| {
                let deck = &DeckModel::of(p.session.built().unwrap()).deck;
                let options = p.fonts.edit_options();
                let pane = pane(800.0 / 0.75);
                let out = NotesCanvas::new(NotesPaneDrawer::new(deck, &options, &pane), p.index)
                    .mode(Mode::Words)
                    .zoom(Zoom::Scale(0.75))
                    .without_zoom_keys()
                    .show(ui, &mut p.state);
                assert!(out.error.is_none(), "{:?}", out.error);
                p.intents.extend(out.intents);
                p.transform = out.transform;
            },
            pane_state,
        );
    h.run();
    h
}

/// The screen point a little inside the top left of the notes body's frame, on its first line.
fn on_body(h: &Harness<'static, Pane>) -> Pos2 {
    let p = h.state();
    let deck = deck(&p.session);
    let drawn = p
        .state
        .cache()
        .kept(deck.slides[p.index].key.as_str(), p.index)
        .expect("the notes are drawn");
    let frame = Rect::covering(drawn.element(&body(&deck, p.index)).unwrap().corners()).unwrap();
    p.transform
        .unwrap()
        .to_screen(frame.x + 12.0, frame.y + 12.0)
}

#[test]
fn a_press_on_the_notes_enters_their_body_and_a_letter_is_one_replace_of_its_words() {
    let mut h = harness();
    let at = on_body(&h);
    h.hover_at(at);
    h.run();
    h.event(Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.event(Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.run();
    let key = body(&deck(&h.state().session), 0);
    assert!(
        h.state()
            .state
            .edit
            .editing
            .as_ref()
            .is_some_and(|e| e.key == key),
        "the press enters the notes body"
    );
    h.event(Event::Text("x".into()));
    h.run();
    let replaces: Vec<_> = h
        .state()
        .intents
        .iter()
        .filter_map(|i| match i {
            Intent::Replace { key, text, .. } => Some((key.clone(), text.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(replaces, [(key, "x".to_owned())], "{:?}", h.state().intents);
    for intent in &h.state().intents {
        assert!(
            matches!(intent, Intent::Replace { .. } | Intent::Text(_)),
            "{intent:?}"
        );
    }
}

/// The places of the pictures the last frame laid.
fn pictures(h: &Harness<'static, Pane>) -> Vec<egui::Rect> {
    h.output()
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Mesh(mesh) if mesh.texture_id != TextureId::default() => {
                Some(mesh.calc_bounds())
            }
            _ => None,
        })
        .collect()
}

/// A composition in the notes shows one picture, the notes with it, in place of the notes as
/// built: under words moved on, the words before them do not show.
#[test]
fn a_composition_in_the_notes_shows_in_place_of_the_notes_as_built() {
    let mut h = harness();
    let at = on_body(&h);
    h.hover_at(at);
    h.run();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    h.run();
    let built = pictures(&h);
    assert_eq!(built.len(), 1, "the notes as built");
    assert!(h.state().state.composed().is_none());

    let long = "가나다라 ".repeat(40);
    for text in ["ㄱ", "가", long.as_str()] {
        h.event(Event::Ime(ImeEvent::Preedit {
            text: text.into(),
            active_range_chars: None,
        }));
        h.run();
        let shown = pictures(&h);
        assert_eq!(
            shown.len(),
            1,
            "one picture with {} letters",
            text.chars().count()
        );
        assert!(h.state().state.composed().is_some());
    }
    let shown = pictures(&h);
    assert!(
        shown[0].height() > built[0].height(),
        "the lines the composition takes: {shown:?} over {built:?}"
    );

    h.event(Event::Ime(ImeEvent::Preedit {
        text: String::new(),
        active_range_chars: None,
    }));
    h.run();
    assert_eq!(pictures(&h), built, "the notes as built stand again");
}

/// A slide without notes: the pane draws the empty body its first letter gives it, a press
/// anywhere inside that body enters it with the caret at its start, and a letter typed is one
/// replace of its words.
#[test]
fn a_press_on_the_empty_notes_of_a_slide_without_notes_enters_them() {
    let mut h = harness_on(1);
    let deck = deck(&h.state().session);
    assert!(deck.slides[1].notes.is_none(), "the slide has no notes");
    let at = on_body(&h);
    h.hover_at(at);
    h.run();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    h.run();
    let key = body(&deck, 1);
    let editing = h.state().state.edit.editing.clone();
    assert!(
        editing
            .as_ref()
            .is_some_and(|e| e.key == key && e.selection().is_empty()),
        "the press enters the empty body: {editing:?}"
    );
    h.event(Event::Text("x".into()));
    h.run();
    let replaces: Vec<_> = h
        .state()
        .intents
        .iter()
        .filter_map(|i| match i {
            Intent::Replace { key, text, .. } => Some((key.clone(), text.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(replaces, [(key, "x".to_owned())], "{:?}", h.state().intents);
}
