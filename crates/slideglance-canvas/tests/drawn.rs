//! The canvas over a built deck: the element under every point of a sweep, the caret at every
//! place of every body, the way each body's lines run, and the bounds of what it keeps.
//!
//! The deck's words are set in the test face under `tests/deck/fonts/`, so the drawing has
//! character boxes without the app font set.

use std::path::Path;
use std::sync::Arc;

use slideglance_canvas::{
    Body, BodyText, DRAWN_LIMIT, DeckFonts, PICTURE_BUDGET, SlideCache, TextPos,
};
use slideglance_doc::ENTRY;
use slideglance_font::{AppFonts, MemorySource};
use slideglance_model::deck::Deck;
use slideglance_session::Session;

const K: usize = 30;

fn session() -> Session {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/deck");
    let files = slideglance_doc::read_folder(&root).unwrap();
    let app = Arc::new(AppFonts::new(MemorySource::new()).unwrap());
    let s = Session::view_files(files, ENTRY, Some(app));
    assert!(s.problem().is_none(), "{:?}", s.problem());
    s
}

fn fonts(s: &Session) -> DeckFonts {
    DeckFonts::new(&s.built().unwrap().deck, s.files(), s.fonts()).unwrap()
}

/// Every body of the slide's characters.
fn bodies(chars: &[slideglance_render::boxes::text::SlideCharBox]) -> Vec<Body> {
    let mut out: Vec<Body> = chars
        .iter()
        .map(|c| Body {
            key: c.key.clone(),
            cell: c.cell,
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

#[test]
fn a_sweep_finds_the_smallest_element_around_every_point_and_none_outside() {
    let s = session();
    let deck = &s.built().unwrap().deck;
    let fonts = fonts(&s);
    let mut cache = SlideCache::default();
    for index in 0..deck.slides.len() {
        let drawn = cache.drawn(deck, index, &fonts.options()).unwrap();
        let (w, h) = drawn.size();
        let boxes: Vec<_> = drawn
            .boxes
            .iter()
            .filter_map(|b| Some((&b.key, b.rect?)))
            .collect();
        assert!(
            boxes.len() >= 2,
            "slide {index} draws its elements: {boxes:?}"
        );
        let (mut inside, mut outside) = (0, 0);
        for i in 0..=96 {
            for j in 0..=54 {
                let (x, y) = (w * f64::from(i) / 96.0, h * f64::from(j) / 54.0);
                let holding: Vec<_> = boxes
                    .iter()
                    .filter(|(_, r)| x >= r.x && x <= r.right() && y >= r.y && y <= r.bottom())
                    .collect();
                let found = drawn.element_at(x, y);
                match holding
                    .iter()
                    .map(|(_, r)| r.width * r.height)
                    .reduce(f64::min)
                {
                    None => {
                        assert_eq!(found, None, "slide {index} at ({x}, {y})");
                        outside += 1;
                    }
                    Some(least) => {
                        let found = found.unwrap_or_else(|| panic!("nothing at ({x}, {y})"));
                        let (_, r) = holding.iter().find(|(k, _)| *k == found).unwrap();
                        assert_eq!(r.width * r.height, least, "slide {index} at ({x}, {y})");
                        inside += 1;
                    }
                }
            }
        }
        assert!(
            inside > 0 && outside > 0,
            "slide {index}: {inside} in, {outside} out"
        );
    }
}

#[test]
fn the_caret_at_every_place_picks_that_place_back() {
    let s = session();
    let deck = &s.built().unwrap().deck;
    let fonts = fonts(&s);
    let mut cache = SlideCache::default();
    let mut places = 0;
    for index in 0..deck.slides.len() {
        let drawn = cache.drawn(deck, index, &fonts.options()).unwrap();
        for body in bodies(&drawn.chars) {
            let text = BodyText::of(&drawn.chars, &body).unwrap();
            let mut at = text.start();
            loop {
                let caret = text
                    .caret(at)
                    .unwrap_or_else(|| panic!("{body:?} has no caret at {at:?}"));
                let (x, y) = (caret.x + caret.width / 2.0, caret.y + caret.height / 2.0);
                assert_eq!(
                    text.at(x, y),
                    at,
                    "{body:?}: the caret of {at:?} at ({x}, {y})"
                );
                places += 1;
                let next = text.step(at, true);
                if next == at {
                    break;
                }
                assert!(next > at, "{body:?} steps forward from {at:?} to {next:?}");
                at = next;
            }
            assert_eq!(at, text.end());
        }
    }
    assert!(places > 60, "{places} places");
}

#[test]
fn the_wrapped_note_steps_down_its_lines_and_the_columns_run_their_way() {
    let s = session();
    let deck = &s.built().unwrap().deck;
    let fonts = fonts(&s);
    let mut cache = SlideCache::default();
    let words = cache.drawn(deck, 0, &fonts.options()).unwrap();
    // Keys come from where the element is written, so the note is found by its words.
    let note = bodies(&words.chars)
        .into_iter()
        .find(|b| {
            let first = words
                .chars
                .iter()
                .find(|c| c.key == b.key && c.cell == b.cell);
            first.is_some_and(|c| c.char.text == 'S')
        })
        .unwrap();
    let text = BodyText::of(&words.chars, &note).unwrap();
    assert!(!text.is_vertical() && !text.is_backward());
    let lines: std::collections::BTreeSet<usize> = words
        .chars
        .iter()
        .filter(|c| c.key == note.key && c.char.paragraph == 0)
        .map(|c| c.char.line)
        .collect();
    assert!(lines.len() >= 2, "the first paragraph wraps: {lines:?}");
    let first = text.start();
    let below = text.line_step(first, true);
    assert!(below > first, "{below:?}");
    assert_eq!(text.line_step(below, false), first);
    assert_eq!(
        text.paragraph_end(1),
        Some(TextPos::new(1, "Costs held.".chars().count()))
    );

    // The column running down stands left of the one running up.
    let columns = cache.drawn(deck, 1, &fonts.options()).unwrap();
    let mut bodies: Vec<(f64, BodyText<'_>)> = bodies(&columns.chars)
        .iter()
        .map(|body| {
            let text = BodyText::of(&columns.chars, body).unwrap();
            (text.bounds().x, text)
        })
        .collect();
    bodies.sort_by(|a, b| a.0.total_cmp(&b.0));
    let ways: Vec<(bool, bool)> = bodies
        .iter()
        .map(|(_, t)| (t.is_vertical(), t.is_backward()))
        .collect();
    assert_eq!(ways, [(true, false), (true, true)]);
}

/// `deck` with copies of its slides under keys of their own, `n` slides in all.
fn many_slides(deck: &Deck, n: usize) -> Deck {
    let mut out = deck.clone();
    while out.slides.len() < n {
        let mut copy = deck.slides[out.slides.len() % deck.slides.len()].clone();
        copy.key = format!("copy-{}", out.slides.len());
        out.slides.push(copy);
    }
    out
}

#[test]
fn drawing_every_slide_k_times_at_many_scales_keeps_the_cache_within_its_bounds() {
    let s = session();
    let deck = many_slides(&s.built().unwrap().deck, DRAWN_LIMIT + 3);
    let fonts = fonts(&s);
    let ctx = egui::Context::default();
    let mut cache = SlideCache::default();
    let scales = [0.25, 1.0, 2.0, 3.0, 4.0];
    // Every slide meets every scale once in the first rounds; from then on each round asks
    // what an earlier one asked.
    let warm = scales.len();
    let mut after_warm = None;
    for round in 0..K {
        for index in 0..deck.slides.len() {
            let scale = scales[(index + round) % scales.len()];
            cache
                .picture(&ctx, &deck, index, &fonts.options(), scale)
                .unwrap();
            assert!(cache.drawn_count() <= DRAWN_LIMIT);
            assert!(
                cache.pictures().1 <= PICTURE_BUDGET,
                "{:?}",
                cache.pictures()
            );
        }
        let held = (cache.drawn_count(), cache.pictures());
        if round + 1 == warm {
            after_warm = Some(held);
        } else if let Some(first) = after_warm {
            assert_eq!(held.0, first.0, "round {round}");
            assert_eq!(held.1, first.1, "round {round}");
        }
    }
}

#[test]
fn a_kept_picture_is_shown_without_drawing_its_slide_again() {
    let s = session();
    let deck = many_slides(&s.built().unwrap().deck, DRAWN_LIMIT + 1);
    let fonts = fonts(&s);
    let ctx = egui::Context::default();
    let mut cache = SlideCache::default();
    let (shown, _) = cache
        .picture(&ctx, &deck, 0, &fonts.options(), 0.5)
        .unwrap();
    for index in 1..deck.slides.len() {
        cache.drawn(&deck, index, &fonts.options()).unwrap();
    }
    let first = &deck.slides[0].key;
    assert!(!cache.holds_drawing(first), "drawn past the limit");
    let (again, _) = cache
        .picture(&ctx, &deck, 0, &fonts.options(), 0.5)
        .unwrap();
    assert_eq!(again, shown);
    assert!(
        !cache.holds_drawing(first),
        "the picture kept is shown as it is"
    );

    // A build that changed the slide drops both.
    cache.invalidate(false, &[first.clone()].into());
    assert_eq!(cache.pictures().0, 0);
    let (redrawn, _) = cache
        .picture(&ctx, &deck, 0, &fonts.options(), 0.5)
        .unwrap();
    assert_ne!(redrawn, shown);
    assert!(cache.holds_drawing(first));
}
