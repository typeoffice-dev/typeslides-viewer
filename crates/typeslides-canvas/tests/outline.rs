//! The slides as an outline lists them on the shared canvas: each slide's row drawn once as the
//! outline is set and again only for the slide an edit changed; in words mode a press on a row's
//! words enters the placeholder they stand in, by the key the slide has for it, a letter typed is
//! one replace of its words, and words not built yet move the lines under them as their build
//! does.

use std::mem;
use std::path::Path;
use std::sync::Arc;

use crate::common;

use common::app_fonts;
use egui::{Event, Id, Modal, Pos2, Rect as ScreenRect, UiBuilder, pos2, vec2};
use egui_kittest::Harness;
use typecore_canvas::hit::Answers;
use typecore_canvas::page::{PageDrawer, PageDrawing};
use typecore_canvas::surface::Surface;
use typecore_canvas::{DRAWN_LIMIT, Intent, Mode, PageTransform, Zoom};
use typecore_draw::{NodeKey, Rect};
use typecore_render::element_style::Composing;
use typecore_render::text::Composed;
use typecore_session::{Session, SourcePatch};
use typecore_text::editing::{TextPos, TextSpan};
use typeslides_canvas::{DeckFonts, OutlineCache, OutlineCanvas, OutlineDrawer, OutlineState};
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_model::deck::{Deck, Slide};
use typeslides_render::{OutlineOptions, RenderOptions};
use typeslides_session::SlidesSession;

const WORDS: &str = "slides/words.tsx";
const TITLE: &str = "Quarterly report";

/// The test deck, the first slide of which holds a body of two paragraphs too.
fn session() -> Session {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/deck");
    let files = typeslides_doc::read_folder(&root).unwrap();
    let mut s = Session::from_files(files, ENTRY, Some(app_fonts()));
    let source = String::from_utf8(s.files().read(WORDS).unwrap().to_vec()).unwrap();
    let after = |anchor: &str| source.find(anchor).unwrap() + anchor.len();
    let body = "\n      <Placeholder key=\"body\" type=\"body\" idx={1}>\n        \
                <P>North led.</P>\n        <P>South followed.</P>\n      </Placeholder>";
    // Each patch is made in the text the ones before it left, so the later place comes first.
    let patches = [
        (after("<Title>Quarterly report</Title>"), body),
        (after("import { Notes, P, "), "Placeholder, "),
    ]
    .map(|(at, text)| SourcePatch {
        file: WORDS.into(),
        range: at..at,
        text: text.into(),
    });
    s.edit(&patches).unwrap();
    assert!(s.problem().is_none(), "{:?}", s.problem());
    s.take_drawn_changes();
    s
}

fn deck(s: &Session) -> Arc<Deck> {
    Arc::clone(&DeckModel::of(s.built().unwrap()).deck)
}

fn outline(width: f64) -> OutlineOptions {
    OutlineOptions {
        width,
        size_pt: 14.0,
        title_line_pt: 26.0,
        body_line_pt: 25.0,
        level_step_pt: 11.5,
        bullet_room_pt: 12.0,
        font_family: None,
        font_family_ea: None,
        colour: None,
    }
}

/// `text` put after `after` in the first slide's module, the change the build reports given to
/// `cache`.
fn insert(s: &mut Session, cache: &mut OutlineCache, after: &str, text: &str) {
    let source = String::from_utf8(s.files().read(WORDS).unwrap().to_vec()).unwrap();
    let at = source.find(after).unwrap() + after.len();
    s.edit(&[SourcePatch {
        file: WORDS.into(),
        range: at..at,
        text: text.into(),
    }])
    .unwrap();
    cache.invalidate(&s.take_drawn_changes());
}

fn draw(cache: &mut OutlineCache, s: &Session, index: usize, width: f64) {
    cache
        .drawn(&deck(s), index, &outline(width), &RenderOptions::default())
        .unwrap();
}

fn key(place: usize) -> NodeKey {
    NodeKey::new(format!("words/{place}")).unwrap()
}

#[test]
fn a_row_is_drawn_once_and_again_only_for_the_slide_an_edit_changed_or_another_setting() {
    let mut s = session();
    let mut cache = OutlineCache::default();
    for index in [0, 1, 2, 0] {
        draw(&mut cache, &s, index, 600.0);
    }
    assert_eq!(cache.work(), 3, "rows drawn before are kept");

    insert(&mut s, &mut cache, "North led", " again");
    for index in 0..3 {
        draw(&mut cache, &s, index, 600.0);
    }
    assert_eq!(
        cache.work(),
        4,
        "the slide edited alone draws its row again"
    );

    draw(&mut cache, &s, 0, 400.0);
    draw(&mut cache, &s, 1, 400.0);
    assert_eq!(cache.work(), 6, "another width draws every row again");
    let options = RenderOptions::default();
    let again = cache.drawn_again(&deck(&s), 0, &options).unwrap().unwrap();
    assert_eq!((again.size().0, cache.work()), (400.0, 6), "as set last");
}

#[test]
fn a_row_is_read_as_the_words_it_lists() {
    let s = session();
    let (deck, options, outline) = (deck(&s), RenderOptions::default(), outline(600.0));
    let rows = OutlineDrawer::new(&deck, &options, &outline);
    let words: Vec<_> = rows.reading(0).into_iter().filter_map(|r| r.text).collect();
    assert_eq!(words, [TITLE, "North led.\nSouth followed."]);
    assert!(rows.reading(1).is_empty(), "vertical shapes are no rows");
}

/// Words typed into two placeholders of a row and not built yet: the row drawn whole with them
/// is the row their build draws, the lines under them moved down.
#[test]
fn a_row_with_words_not_built_yet_is_drawn_as_their_build_draws_it() {
    let mut s = session();
    let before = deck(&s);
    let fonts = DeckFonts::new(&before, s.files(), s.fonts()).unwrap();
    let options = fonts.edit_options();
    let outline = outline(400.0);
    let mut cache = OutlineCache::default();
    let row = cache.drawn(&before, 0, &outline, &options).unwrap();
    assert!(row.holds_text(&key(0)) && row.holds_text(&key(1)));

    let (more, there) = (
        " for every region, the north and the south, and what each did",
        " by a length",
    );
    let end = |paragraph: usize, words: &str| {
        let at = TextPos::new(paragraph, words.chars().count());
        TextSpan { start: at, end: at }
    };
    let title = [Composed {
        range: end(0, TITLE),
        text: more,
    }];
    let body = [Composed {
        range: end(0, "North led"),
        text: there,
    }];
    let (title_key, body_key) = (key(0), key(1));
    let composing = [(&title_key, &title), (&body_key, &body)].map(|(key, edits)| Composing {
        key: key.as_str(),
        cell: None,
        edits,
        refit: false,
        crop: None,
    });
    let typed = OutlineDrawer::new(&before, &options, &outline)
        .compose_page(0, &composing, row.drawn_for())
        .unwrap()
        .expect("the row holds both");
    assert!(typed.size().1 > row.size().1, "the title takes more lines");

    insert(&mut s, &mut cache, TITLE, more);
    insert(&mut s, &mut cache, "North led", there);
    let after = deck(&s);
    let fonts = DeckFonts::new(&after, s.files(), s.fonts()).unwrap();
    let options = fonts.edit_options();
    let built = cache.drawn(&after, 0, &outline, &options).unwrap();
    assert_eq!(typed.list(), built.list());

    let unlisted = [Composing {
        key: "words/2",
        ..composing[0]
    }];
    let none = OutlineDrawer::new(&after, &options, &outline)
        .compose_page(0, &unlisted, built.drawn_for())
        .unwrap();
    assert!(none.is_none(), "a text box stands on no row");
}

struct Panel {
    session: Session,
    fonts: DeckFonts,
    state: OutlineState,
    intents: Vec<Intent>,
    transform: Option<PageTransform>,
    /// Whether the row is only shown, until it is pressed.
    shown: bool,
    /// Whether the row of another slide, only shown, is drawn before it with the same state.
    listed: bool,
    /// Whether a modal window without a field stands over the rows.
    asked: bool,
}

/// The first slide's row on the canvas in words mode, or only shown and turned to words mode in
/// the frame that presses it.
fn harness() -> Harness<'static, Panel> {
    let session = session();
    let fonts = DeckFonts::new(&deck(&session), session.files(), session.fonts()).unwrap();
    let panel = Panel {
        session,
        fonts,
        state: OutlineState::default(),
        intents: Vec::new(),
        transform: None,
        shown: false,
        listed: false,
        asked: false,
    };
    let mut h = Harness::builder()
        .with_step_dt(0.25)
        .with_size(vec2(600.0, 200.0))
        .build_ui_state(
            |ui, p: &mut Panel| {
                let deck = deck(&p.session);
                let options = p.fonts.edit_options();
                let outline = outline(600.0 / 0.75);
                p.shown &= !ui.input(|i| i.pointer.primary_pressed());
                let mode = match p.shown {
                    true => Mode::View,
                    false => Mode::Words,
                };
                if p.listed {
                    // The words edited are the other row's.
                    let edited = mem::take(&mut p.state.edit);
                    let place = ScreenRect::from_min_size(pos2(0.0, 150.0), vec2(600.0, 50.0));
                    let row = UiBuilder::new().max_rect(place).id_salt("listed");
                    let out = OutlineCanvas::new(OutlineDrawer::new(&deck, &options, &outline), 2)
                        .zoom(Zoom::Scale(0.75))
                        .without_zoom_keys()
                        .show(&mut ui.new_child(row), &mut p.state);
                    assert!(out.error.is_none(), "{:?}", out.error);
                    p.state.edit = edited;
                }
                if p.asked {
                    Modal::new(Id::unique("question")).show(ui.ctx(), |ui| ui.label("?"));
                }
                let out = OutlineCanvas::new(OutlineDrawer::new(&deck, &options, &outline), 0)
                    .mode(mode)
                    .takes_presses(true)
                    .zoom(Zoom::Scale(0.75))
                    .without_zoom_keys()
                    .show(ui, &mut p.state);
                assert!(out.error.is_none(), "{:?}", out.error);
                p.intents.extend(out.intents);
                p.transform = out.transform;
            },
            panel,
        );
    h.run();
    h
}

/// The screen point `(across, down)` px into the box of the placeholder at `place` of the row.
fn within(h: &Harness<'static, Panel>, place: usize, across: f64, down: f64) -> Pos2 {
    let p = h.state();
    let row = p.state.cache().kept("words", 0).expect("the row is drawn");
    let frame = Rect::covering(row.element(&key(place)).unwrap().corners()).unwrap();
    p.transform
        .unwrap()
        .to_screen(frame.x + across, frame.y + down)
}

fn click(h: &mut Harness<'static, Panel>, at: Pos2) {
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
}

#[test]
fn a_letter_typed_into_a_row_is_one_replace_of_the_slides_own_placeholder() {
    let mut h = harness();
    // The body's second line, before its first letter; the title's only line.
    let second = 1.5 * 25.0 * 96.0 / 72.0;
    let edits = [
        (1, second, TextPos::new(1, 0)),
        (0, 10.0, TextPos::new(0, 0)),
    ];
    for (place, down, caret) in edits {
        let at = within(&h, place, 1.0, down);
        click(&mut h, at);
        h.state_mut().intents.clear();
        h.event(Event::Text("x".into()));
        h.run();
        let replaces: Vec<_> = h
            .state()
            .intents
            .iter()
            .filter_map(|i| match i {
                Intent::Replace {
                    key, range, text, ..
                } => Some((key.clone(), *range, text.clone())),
                _ => None,
            })
            .collect();
        let range = TextSpan {
            start: caret,
            end: caret,
        };
        assert_eq!(replaces, [(key(place), range, "x".to_owned())]);
        let refused = typecore_canvas::Settled::Refused;
        h.state_mut().state.edit.settle(refused);
        h.run();
    }
    assert!(
        h.state().state.edit.selected.is_empty(),
        "words mode selects no element"
    );
}

/// A list of rows types into one of them: a row only shown enters its words at the place it is
/// pressed at when the press turns it to words mode.
#[test]
fn the_press_that_turns_a_row_only_shown_to_words_enters_them_there() {
    let mut h = harness();
    h.state_mut().shown = true;
    h.run();
    assert!(h.state().state.edit.editing.is_none());
    let at = within(&h, 1, 1.0, 1.5 * 25.0 * 96.0 / 72.0);
    click(&mut h, at);
    let words = h.state().state.edit.editing.as_ref().unwrap();
    assert_eq!(words.key, key(1));
    assert_eq!(words.cursor.pos, TextPos::new(1, 0));
}

/// The rows of a list share one state: once a modal window closes, the row typed into has the
/// keyboard again, not the one drawn before it.
#[test]
fn the_row_typed_into_has_the_keyboard_again_once_a_modal_window_closes() {
    let mut h = harness();
    h.state_mut().listed = true;
    h.run();
    let at = within(&h, 1, 1.0, 10.0);
    click(&mut h, at);
    for asked in [true, false] {
        h.state_mut().asked = asked;
        h.run();
        h.state_mut().intents.clear();
        h.event(Event::Text("x".into()));
        h.run();
        let typed = h.state().intents.iter().any(
            |i| matches!(i, Intent::Replace { key: into, text, .. } if *into == key(1) && text == "x"),
        );
        assert_eq!(typed, !asked, "{:?}", h.state().intents);
    }
}

/// `n` slides: those of `deck` over and over, each with a key of its own.
fn many_slides(deck: &Deck, n: usize) -> Deck {
    let mut out = deck.clone();
    while out.slides.len() < n {
        let mut copy = Slide::clone(&deck.slides[out.slides.len() % deck.slides.len()]);
        copy.key = format!("copy-{}", out.slides.len());
        out.slides.push(copy.shared());
    }
    out
}

/// More rows in sight than the cache keeps pages by itself: asked to keep them, it draws each
/// once however many frames show them.
#[test]
fn every_row_in_sight_is_drawn_once_however_many_frames_show_it() {
    const ROWS: usize = DRAWN_LIMIT + 6;
    struct Rows {
        deck: Deck,
        fonts: DeckFonts,
        state: OutlineState,
    }
    let session = session();
    let fonts = DeckFonts::new(&deck(&session), session.files(), session.fonts()).unwrap();
    let rows = Rows {
        deck: many_slides(&deck(&session), ROWS),
        fonts,
        state: OutlineState::default(),
    };
    let mut h = Harness::builder()
        .with_size(vec2(400.0, 20.0 * ROWS as f32))
        .build_ui_state(
            |ui, r: &mut Rows| {
                let options = r.fonts.edit_options();
                let outline = outline(400.0 / 0.75);
                r.state.cache_mut().keep_drawings(ROWS);
                for index in 0..ROWS {
                    let top = 20.0 * index as f32;
                    let place =
                        ScreenRect::from_min_size(pos2(0.0, top), vec2(ui.available_width(), 20.0));
                    let row = UiBuilder::new().max_rect(place).id_salt(("row", index));
                    let drawer = OutlineDrawer::new(&r.deck, &options, &outline);
                    let out = OutlineCanvas::new(drawer, index)
                        .zoom(Zoom::Scale(0.75))
                        .without_zoom_keys()
                        .show(&mut ui.new_child(row), &mut r.state);
                    assert!(out.error.is_none(), "{:?}", out.error);
                }
            },
            rows,
        );
    h.run_steps(3);
    assert_eq!(h.state().state.cache().work(), ROWS as u64);
    assert_eq!(h.state().state.cache().drawn_count(), ROWS);
}
