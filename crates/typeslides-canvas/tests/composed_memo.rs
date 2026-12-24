//! Composing through the font chain's memo ([`DeckFonts::edit_options`]) draws what composing
//! without it draws: for a series of composition keys at the start, the middle and the end of
//! the first paragraph of every element holding words on the composing test deck's slides, the
//! composed drawing and its boxes are the ones drawn without the memo. The memo is cleared when
//! faces arrive while it stands, and what it holds stays flat over many keys. A key's box drawn
//! on the canvas is its rows a key changed drawn again over the box before, shown as the box
//! rastered whole shows it.

use crate::screen;

use std::sync::Arc;

use egui::vec2;
use screen::{deck_files, differing, enter, font_dir, preedit, screen, session};
use typecore_canvas::{
    Answers, Composition, DrawnFor, EditState, PageDrawer, PageDrawing, PageLayout, Words, Zoom,
};
use typecore_draw::NodeKey;
use typecore_font::{AppFonts, ArrivingSource};
use typecore_render::element_style::Composing;
use typecore_render::text::Composed;
use typecore_session::Session;
use typecore_text::editing::TextPos;
use typeslides_canvas::{
    CanvasState, DeckFonts, DrawnSlide, SlideCache, SlideDrawer, slide_layout,
};
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_model::deck::Deck;
use typeslides_render::RenderOptions;
use typeslides_session::SlidesSession;

/// The keys of composing one Hangul word with the two-set layout.
const KEYS: [&str; 6] = ["ㅎ", "하", "한", "한ㄱ", "한그", "한글"];

/// The words of `key` (its cell `cell`) composing `text` at `at`.
fn composing(key: &NodeKey, cell: Option<(usize, usize)>, at: TextPos, text: &str) -> Words {
    let mut words = Words::at(key.clone(), cell, at);
    words.composition = Some(Composition {
        text: text.to_owned(),
        active: None,
    });
    words
}

/// An element holding words, its table cell, and the characters drawn in its first paragraph.
type Body = (NodeKey, Option<(usize, usize)>, usize);

/// Every element of `drawn` holding words in its first paragraph.
fn bodies(drawn: &DrawnSlide) -> Vec<Body> {
    let mut out: Vec<Body> = Vec::new();
    for c in drawn.text().char_boxes() {
        if c.char.paragraph != 0 {
            continue;
        }
        let end = c.char.offset + 1;
        match out
            .iter_mut()
            .find(|(k, cell, _)| k.as_str() == c.key && *cell == c.cell)
        {
            Some(body) => body.2 = body.2.max(end),
            None => out.push((NodeKey::new(c.key.as_str()).unwrap(), c.cell, end)),
        }
    }
    out
}

fn edit(options: RenderOptions<'_>) -> RenderOptions<'_> {
    RenderOptions {
        edit_geometry: true,
        ..options
    }
}

/// What `options` ask a drawing to record.
fn asked(options: &RenderOptions<'_>) -> DrawnFor {
    DrawnFor {
        edit: options.edit_geometry,
        ranges: options.text_ranges,
        units: options.text_units,
        parts: options.graphic_parts,
    }
}

/// The slide `base` (slide `index` of `deck` drawn with `options`) with the composition of
/// `words` drawn as the canvas composes it: the element drawn alone ([`PageDrawer::compose`])
/// and put in ([`PageDrawing::with_elements`]).
fn composed(
    deck: &Deck,
    index: usize,
    layout: Option<&PageLayout>,
    options: &RenderOptions<'_>,
    base: &DrawnSlide,
    words: &Words,
) -> DrawnSlide {
    let text = &words.composition.as_ref().unwrap().text;
    let edits = [Composed {
        range: words.selection(),
        text,
    }];
    let composing = Composing {
        key: words.key.as_str(),
        cell: words.cell,
        edits: &edits,
        refit: layout.is_some_and(|l| l.refits(&words.key)),
        crop: None,
    };
    match SlideDrawer::new(deck, options)
        .compose(index, &composing, asked(options))
        .unwrap()
    {
        Some(alone) => base
            .with_elements(&[(words.key.as_str().to_owned(), alone)])
            .unwrap(),
        None => base.with_elements(&[]).unwrap(),
    }
}

/// Composes [`KEYS`] at `at` of `key`'s words on slide `index`, through `with` and through
/// `without`, asserting each key's drawings equal.
fn compose_both(
    deck: &Deck,
    index: usize,
    layout: Option<&PageLayout>,
    (with, without): (&RenderOptions<'_>, &RenderOptions<'_>),
    (base_with, base_without): (&DrawnSlide, &DrawnSlide),
    (key, cell, at): (&NodeKey, Option<(usize, usize)>, TextPos),
) {
    for text in KEYS {
        let words = composing(key, cell, at, text);
        let remembered = composed(deck, index, layout, with, base_with, &words);
        let fresh = composed(deck, index, layout, without, base_without, &words);
        let place = format!("slide {index}, {key:?} {cell:?} at {at:?}, key {text:?}");
        assert!(
            remembered.rendered == fresh.rendered,
            "{place}: the drawing through the memo"
        );
        assert_eq!(remembered.boxes, fresh.boxes, "{place}: the boxes");
    }
}

#[test]
fn composing_through_the_memo_draws_what_composing_without_it_draws() {
    let session = session();
    let built = session.built().unwrap();
    let deck = Arc::clone(&DeckModel::of(built).deck);
    let fonts = DeckFonts::new(&deck, session.files(), session.fonts()).unwrap();
    let plain = DeckFonts::new(&deck, session.files(), session.fonts()).unwrap();
    let mut elements = 0;
    for index in 0..deck.slides.len() {
        let layout = slide_layout(built, index);
        let with = edit(fonts.edit_options());
        let without = edit(plain.options());
        assert!(with.text_memo.is_some() && without.text_memo.is_none());
        let base_with = SlideCache::default().drawn(&deck, index, &with).unwrap();
        let base_without = SlideCache::default().drawn(&deck, index, &without).unwrap();
        assert!(
            base_with.rendered == base_without.rendered,
            "slide {index}: the slide drawn through the memo"
        );
        for (key, cell, length) in bodies(&base_without) {
            elements += 1;
            for offset in [0, length / 2, length] {
                compose_both(
                    &deck,
                    index,
                    layout.as_ref(),
                    (&with, &without),
                    (&base_with, &base_without),
                    (&key, cell, TextPos::new(0, offset)),
                );
            }
        }
    }
    assert!(elements >= 15, "every kind of body: {elements} elements");
    let work = fonts.memo().work();
    assert!(
        work.wrap.lines_reused > 0 && work.measured < work.asked,
        "the compositions drew through the memo: {work:?}"
    );
}

/// The composing deck over an app set whose files arrive as a page fetches them.
fn arriving() -> (Session, ArrivingSource) {
    let source = ArrivingSource::new();
    for entry in std::fs::read_dir(font_dir()).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        source.insert(name, Arc::new(std::fs::read(&path).unwrap()));
    }
    let app = Arc::new(AppFonts::new(source.clone()).unwrap());
    let session = Session::from_files(deck_files(), ENTRY, Some(app));
    (session, source)
}

#[test]
fn a_face_arriving_mid_composition_clears_the_memo_and_draws_as_fresh() {
    let (session, source) = arriving();
    let built = session.built().unwrap();
    let deck = Arc::clone(&DeckModel::of(built).deck);
    let fonts = DeckFonts::new(&deck, session.files(), session.fonts()).unwrap();
    let layout = slide_layout(built, 0);
    let key = NodeKey::new("bodies/0").unwrap();
    let at = TextPos::new(0, 5);
    let first = edit(fonts.edit_options());
    let base = SlideCache::default().drawn(&deck, 0, &first).unwrap();
    composed(
        &deck,
        0,
        layout.as_ref(),
        &first,
        &base,
        &composing(&key, None, at, KEYS[0]),
    );
    assert!(fonts.memo().bytes() > 0, "the first key filled the memo");
    // A face arrives while the composition stands: the chain is the same, its answers may not be.
    let file = "LiberationMono-Regular.ttf";
    source.insert(
        file,
        Arc::new(std::fs::read(font_dir().join(file)).unwrap()),
    );
    let next = edit(fonts.edit_options());
    assert_eq!(
        fonts.memo().bytes(),
        0,
        "the options after the arrival clear the memo"
    );
    let words = composing(&key, None, at, KEYS[1]);
    let remembered = composed(&deck, 0, layout.as_ref(), &next, &base, &words);
    let fresh_fonts = DeckFonts::new(&deck, session.files(), session.fonts()).unwrap();
    let plain = edit(fresh_fonts.options());
    let fresh_base = SlideCache::default().drawn(&deck, 0, &plain).unwrap();
    let fresh = composed(&deck, 0, layout.as_ref(), &plain, &fresh_base, &words);
    assert!(
        remembered.rendered == fresh.rendered,
        "after the arrival the composition draws as a fresh chain does"
    );
}

/// What the memo holds after K keys in the long paragraph stays flat as K grows: each
/// paragraph's lines replace their own entry, and each key's runs are the same few.
#[test]
fn the_memo_holds_the_same_over_many_keys() {
    let session = session();
    let built = session.built().unwrap();
    let deck = Arc::clone(&DeckModel::of(built).deck);
    let fonts = DeckFonts::new(&deck, session.files(), session.fonts()).unwrap();
    let index = 1;
    let layout = slide_layout(built, index);
    let options = edit(fonts.edit_options());
    let base = SlideCache::default().drawn(&deck, index, &options).unwrap();
    let key = NodeKey::new("long/0").unwrap();
    let mut held = Vec::new();
    for round in 0..40 {
        // The same word composed again and again at the same place, as a person types and
        // takes it back.
        let text = KEYS[round % KEYS.len()];
        let words = composing(&key, None, TextPos::new(0, 500), text);
        composed(&deck, index, layout.as_ref(), &options, &base, &words);
        if round % KEYS.len() == KEYS.len() - 1 {
            held.push(fonts.memo().bytes());
        }
    }
    assert!(
        held.windows(2).skip(1).all(|w| w[0] == w[1]),
        "the memo holds the same after each word: {held:?}"
    );
}

/// The canvas draws again only the rows a key changes over the box's texture, and the screen
/// after a series of keys is, byte for byte, the screen of its last key rastered whole: for the
/// key series an input method sends at the start, the middle and the end of every element
/// holding words, at one and two device pixels a slide px; more than a hundred keys raster
/// fewer pixels than the series' first box. That those rows are the box's rows byte for byte is the
/// canvas's own unit test of the same name.
#[test]
fn rows_drawn_again_are_the_boxs_rows_byte_for_byte() {
    let (mut redrawn, mut whole) = (0, 0);
    let deck_session = session();
    let built = deck_session.built().unwrap();
    let slides = DeckModel::of(built).deck.slides.len();
    for index in 0..slides {
        let fonts = DeckFonts::new(
            &DeckModel::of(built).deck,
            deck_session.files(),
            deck_session.fonts(),
        )
        .unwrap();
        let base = SlideCache::default()
            .drawn(
                &DeckModel::of(built).deck,
                index,
                &edit(fonts.edit_options()),
            )
            .unwrap();
        for scale in [1.0, 2.0] {
            let zoom = Zoom::Scale(scale);
            let mut series = screen(session(), index, zoom, vec2(0.0, 0.0));
            let mut fresh = screen(session(), index, zoom, vec2(0.0, 0.0));
            for (key, cell, length) in bodies(&base) {
                for offset in [0, length / 2, length] {
                    let at = TextPos::new(0, offset);
                    series.state_mut().canvas.edit = EditState::default();
                    enter(&mut series, Words::at(key.clone(), cell, at));
                    let mut first = None;
                    for text in KEYS {
                        let before = series.state().canvas.compose_work();
                        preedit(&mut series, text);
                        let after = series.state().canvas.compose_work();
                        let pixels = after.pixels - before.pixels;
                        match (after.rastered - before.rastered, first) {
                            (0, _) => {}
                            (_, None) => first = Some(pixels),
                            (_, Some(box_pixels)) if pixels < box_pixels => redrawn += 1,
                            (_, Some(_)) => whole += 1,
                        }
                    }
                    // The last key composed at once by a canvas that kept nothing of the box.
                    let kept = std::mem::take(&mut fresh.state_mut().canvas);
                    let mut canvas = CanvasState::default();
                    canvas.zoom = kept.zoom;
                    canvas.overlay_style = kept.overlay_style;
                    fresh.state_mut().canvas = canvas;
                    enter(&mut fresh, Words::at(key.clone(), cell, at));
                    preedit(&mut fresh, KEYS[KEYS.len() - 1]);
                    assert_eq!(
                        differing(&series.render().unwrap(), &fresh.render().unwrap(), 0),
                        0,
                        "slide {index} {key:?} {cell:?} at {offset} at {scale}: the box with its rows drawn again"
                    );
                }
            }
        }
    }
    // A key that widens the box's reach moves its target, and the canvas rasters the new box
    // whole: 137 keys here, against 253 drawing only their rows (measured).
    assert!(
        redrawn > 100,
        "rows drawn again {redrawn} times, whole boxes {whole}"
    );
}
