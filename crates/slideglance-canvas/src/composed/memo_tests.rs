//! Composing through the font chain's memo ([`DeckFonts::edit_options`]) draws what composing
//! without it draws: for a series of composition keys at the start, the middle and the end of
//! the first paragraph of every element holding words on the composing test deck's slides, the
//! composed drawing and its boxes are the ones a canvas without the memo draws. The memo is
//! cleared when faces arrive while it stands, and what it holds stays flat over many keys.

use std::sync::Arc;

use slideglance_doc::{DeckModel, ENTRY};
use slideglance_draw::NodeKey;
use slideglance_font::{AppFonts, ArrivingSource};
use slideglance_model::deck::Deck;
use slideglance_render::RenderOptions;
use slideglance_session::SlidesSession;
use typecore_session::Session;
use typecore_text::editing::TextPos;

use super::tests::{deck_files, font_dir, session};
use slideglance_draw::Rect as SlideRect;
use slideglance_raster::ImageCache;

use super::band::{Change, changed};
use super::{ComposedSlide, device_box, device_rows, intersect, raster_box, raster_rows, wanted};
use crate::edit::{Composition, EditState, Words};
use crate::fonts::DeckFonts;
use crate::slide_drawn::{DrawnSlide, SlideDrawer, draw_slide, drawn_for};
use crate::slide_layout::slide_layout;
use typecore_canvas::Answers;
use typecore_canvas::place::SlideLayout;

/// The keys of composing one Hangul word with the two-set layout.
const KEYS: [&str; 6] = ["ㅎ", "하", "한", "한ㄱ", "한그", "한글"];

/// The edit state composing `text` at `at` of the words of `key` (its cell `cell`).
fn composing(key: &NodeKey, cell: Option<(usize, usize)>, at: TextPos, text: &str) -> EditState {
    let mut edit = EditState::default();
    let mut words = Words::at(key.clone(), cell, at);
    words.composition = Some(Composition {
        text: text.to_owned(),
        active: None,
    });
    edit.editing = Some(words);
    edit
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

/// Composes [`KEYS`] at `at` of `key`'s words on slide `index`, through `with` and through
/// `without`, each with its own composed slide as a canvas keeps one, asserting each key's
/// drawings equal.
fn compose_both(
    deck: &Deck,
    index: usize,
    layout: Option<&SlideLayout>,
    (with, without): (&RenderOptions<'_>, &RenderOptions<'_>),
    (base_with, base_without): (&Arc<DrawnSlide>, &Arc<DrawnSlide>),
    (key, cell, at): (&NodeKey, Option<(usize, usize)>, TextPos),
) {
    let mut a = ComposedSlide::default();
    let mut b = ComposedSlide::default();
    for text in KEYS {
        let edit = composing(key, cell, at, text);
        let remembered = a
            .drawn(
                &SlideDrawer::new(deck, with),
                index,
                base_with,
                drawn_for(with),
                (wanted(&edit), layout, None),
            )
            .unwrap();
        let fresh = b
            .drawn(
                &SlideDrawer::new(deck, without),
                index,
                base_without,
                drawn_for(without),
                (wanted(&edit), layout, None),
            )
            .unwrap();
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
    let deck_model = DeckModel::of(built);
    let deck = Arc::clone(&deck_model.deck);
    let fonts = DeckFonts::new(&deck, session.files(), session.fonts()).unwrap();
    let plain = DeckFonts::new(&deck, session.files(), session.fonts()).unwrap();
    let mut elements = 0;
    for index in 0..deck.slides.len() {
        let layout = slide_layout(built, index);
        let with = edit(fonts.edit_options());
        let without = edit(plain.options());
        assert!(with.text_memo.is_some() && without.text_memo.is_none());
        let base_with = Arc::new(draw_slide(&deck, index, &with).unwrap());
        let base_without = Arc::new(draw_slide(&deck, index, &without).unwrap());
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

/// The canvas's composing deck over an app set whose files arrive as a page fetches them.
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
    let deck_model = DeckModel::of(built);
    let deck = Arc::clone(&deck_model.deck);
    let fonts = DeckFonts::new(&deck, session.files(), session.fonts()).unwrap();
    let layout = slide_layout(built, 0);
    let key = NodeKey::new("bodies/0").unwrap();
    let at = TextPos::new(0, 5);
    let mut composed = ComposedSlide::default();
    let first = edit(fonts.edit_options());
    let base = Arc::new(draw_slide(&deck, 0, &first).unwrap());
    let edit_state = composing(&key, None, at, KEYS[0]);
    composed
        .drawn(
            &SlideDrawer::new(&deck, &first),
            0,
            &base,
            drawn_for(&first),
            (wanted(&edit_state), layout.as_ref(), None),
        )
        .unwrap();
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
    let edit_state = composing(&key, None, at, KEYS[1]);
    let remembered = composed
        .drawn(
            &SlideDrawer::new(&deck, &next),
            0,
            &base,
            drawn_for(&next),
            (wanted(&edit_state), layout.as_ref(), None),
        )
        .unwrap();
    let fresh_fonts = DeckFonts::new(&deck, session.files(), session.fonts()).unwrap();
    let plain = edit(fresh_fonts.options());
    let fresh_base = Arc::new(draw_slide(&deck, 0, &plain).unwrap());
    let fresh = ComposedSlide::default()
        .drawn(
            &SlideDrawer::new(&deck, &plain),
            0,
            &fresh_base,
            drawn_for(&plain),
            (wanted(&edit_state), layout.as_ref(), None),
        )
        .unwrap();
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
    let deck_model = DeckModel::of(built);
    let deck = Arc::clone(&deck_model.deck);
    let fonts = DeckFonts::new(&deck, session.files(), session.fonts()).unwrap();
    let index = 1;
    let layout = slide_layout(built, index);
    let options = edit(fonts.edit_options());
    let base = Arc::new(draw_slide(&deck, index, &options).unwrap());
    let key = NodeKey::new("long/0").unwrap();
    let mut composed = ComposedSlide::default();
    let mut held = Vec::new();
    for round in 0..40 {
        // The same word composed again and again at the same place, as a person types and
        // takes it back.
        let text = KEYS[round % KEYS.len()];
        let edit_state = composing(&key, None, TextPos::new(0, 500), text);
        composed
            .drawn(
                &SlideDrawer::new(&deck, &options),
                index,
                &base,
                drawn_for(&options),
                (wanted(&edit_state), layout.as_ref(), None),
            )
            .unwrap();
        if round % KEYS.len() == KEYS.len() - 1 {
            held.push(fonts.memo().bytes());
        }
    }
    assert!(
        held.windows(2).skip(1).all(|w| w[0] == w[1]),
        "the memo holds the same after each word: {held:?}"
    );
}

/// The box's pixels with the rows a key changed drawn again over those of the drawing before
/// are, byte for byte, the box rastered whole from the key's drawing: for the key series at the
/// start, the middle and the end of every element holding words, at one and two device pixels
/// a slide px.
#[test]
fn rows_drawn_again_are_the_boxs_rows_byte_for_byte() {
    let session = session();
    let built = session.built().unwrap();
    let deck_model = DeckModel::of(built);
    let deck = Arc::clone(&deck_model.deck);
    let fonts = DeckFonts::new(&deck, session.files(), session.fonts()).unwrap();
    let images = ImageCache::new(1 << 24);
    let (mut redrawn, mut whole) = (0, 0);
    for index in 0..deck.slides.len() {
        let layout = slide_layout(built, index);
        let options = edit(fonts.edit_options());
        let base = Arc::new(draw_slide(&deck, index, &options).unwrap());
        let (w, h) = base.size();
        for (key, cell, length) in bodies(&base) {
            for offset in [0, length / 2, length] {
                let at = TextPos::new(0, offset);
                let mut composed = ComposedSlide::default();
                let mut before = Arc::clone(&base);
                for text in KEYS {
                    let e = composing(&key, cell, at, text);
                    let now = composed
                        .drawn(
                            &SlideDrawer::new(&deck, &options),
                            index,
                            &base,
                            drawn_for(&options),
                            (wanted(&e), layout.as_ref(), None),
                        )
                        .unwrap();
                    let reach = composed.made.as_ref().and_then(|m| m.reach).unwrap();
                    for scale in [1.0, 2.0] {
                        let size = [(w * scale).ceil() as usize, (h * scale).ceil() as usize];
                        let shown = SlideRect::new(0.0, 0.0, w, h);
                        let Some(target) =
                            intersect(reach, shown).and_then(|r| device_box(r, scale, size))
                        else {
                            continue;
                        };
                        let place = format!(
                            "slide {index} {key:?} {cell:?} at {offset}, {text:?} at {scale}"
                        );
                        let expected =
                            raster_box(now.list(), &*now, scale, target, &images).unwrap();
                        let mut laid =
                            raster_box(before.list(), &*before, scale, target, &images).unwrap();
                        match changed(before.list(), now.list()) {
                            Change::Same => {}
                            Change::Anywhere => {
                                whole += 1;
                                continue;
                            }
                            Change::Within(r) => {
                                let Some(rows) = device_rows(r, scale, target) else {
                                    continue;
                                };
                                redrawn += 1;
                                let band = raster_rows(
                                    now.list(),
                                    &*now,
                                    scale,
                                    target,
                                    rows.clone(),
                                    &images,
                                )
                                .unwrap();
                                let width = target[2] - target[0];
                                laid.pixels[rows.start * width..rows.end * width]
                                    .copy_from_slice(&band.pixels);
                            }
                        }
                        let differ = laid
                            .pixels
                            .iter()
                            .zip(&expected.pixels)
                            .filter(|(a, b)| a != b)
                            .count();
                        assert_eq!(differ, 0, "{place}: the box with its rows drawn again");
                    }
                    before = now;
                }
            }
        }
    }
    assert!(
        redrawn > 100 && whole == 0,
        "rows drawn again {redrawn} times, whole boxes {whole}"
    );
}
