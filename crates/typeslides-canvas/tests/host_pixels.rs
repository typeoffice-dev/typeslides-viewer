//! Slides rastered for a host that draws them itself: the pixels are the screen's picture of
//! the slide at that width, the requests are drawn in the order of their priority one a still
//! frame, and a build that changes a slide makes it be drawn again and nothing else.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use crate::common;

use common::app_fonts;
use egui::{ColorImage, Context};
use typecore_canvas::PICTURE_BUDGET;
use typecore_canvas::{MAX_PIXELS_AREA, MAX_PIXELS_SIDE};
use typecore_registry::part::PartChanges;
use typecore_session::Session;
use typeslides_canvas::{DeckFonts, SlideCache};
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_model::deck::Deck;
use typeslides_registry::kinds::SLIDE;
use typeslides_session::SlidesSession;

fn session() -> Session {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/deck");
    let files = typeslides_doc::read_folder(&root).unwrap();
    let s = Session::view_files(files, ENTRY, Some(app_fonts()));
    assert!(s.problem().is_none(), "{:?}", s.problem());
    s
}

fn fonts(s: &Session) -> DeckFonts {
    DeckFonts::new(
        &DeckModel::of(s.built().unwrap()).deck,
        s.files(),
        s.fonts(),
    )
    .unwrap()
}

/// Pumps `cache` in still frames until `n` answers are in, taking them in order.
fn answers(
    cache: &mut SlideCache,
    ctx: &Context,
    deck: &Deck,
    fonts: &DeckFonts,
    n: usize,
) -> Vec<(u64, typecore_canvas::PixelsAnswer)> {
    let mut out = Vec::new();
    for _ in 0..(n * 4 + 8) {
        cache.pump(ctx, deck, &fonts.options(), true);
        out.extend(cache.take_pixels());
        if out.len() >= n {
            break;
        }
    }
    out
}

#[test]
fn pixels_are_what_the_screen_would_show_of_the_slide_at_that_width() {
    let s = session();
    let deck = &DeckModel::of(s.built().unwrap()).deck;
    let fonts = fonts(&s);
    let ctx = Context::default();
    let mut cache = SlideCache::default();
    cache.want_pixels(deck, 0, 320, 0, 7).unwrap();
    let got = answers(&mut cache, &ctx, deck, &fonts, 1);
    let (token, answer) = &got[0];
    assert_eq!(*token, 7);
    let pixels = answer.as_ref().unwrap();
    assert_eq!(pixels.width, 320);

    // The screen's way: the drawing rastered at the scale that makes the slide 320 wide.
    let mut other = SlideCache::default();
    let drawn = other.drawn(deck, 0, &fonts.options()).unwrap();
    let (w, _) = drawn.size();
    let raster = typecore_raster::render_cached(
        &drawn.rendered.list,
        drawn.rendered.faces.as_slice(),
        320.0 / w,
        None,
    )
    .unwrap();
    let image = ColorImage::from_rgba_premultiplied(
        [raster.width() as usize, raster.height() as usize],
        raster.premultiplied(),
    );
    assert_eq!(
        (pixels.width, pixels.height),
        (image.width(), image.height())
    );
    let want: Vec<u8> = image
        .pixels()
        .iter()
        .flat_map(|p| p.to_srgba_unmultiplied())
        .collect();
    assert_eq!(pixels.rgba, want);
    assert!(
        pixels.rgba.chunks(4).any(|p| p[..3] != [255, 255, 255]),
        "something is drawn"
    );
}

#[test]
fn requests_are_drawn_lowest_priority_first_one_a_still_frame_and_a_cancelled_one_not_at_all() {
    let s = session();
    let deck = &DeckModel::of(s.built().unwrap()).deck;
    let fonts = fonts(&s);
    let ctx = Context::default();
    let mut cache = SlideCache::default();
    cache.want_pixels(deck, 0, 200, 5, 1).unwrap();
    cache.want_pixels(deck, 1, 200, 0, 2).unwrap();
    cache.want_pixels(deck, 2, 200, 0, 3).unwrap();
    assert!(cache.cancel_pixels(3));
    assert!(!cache.cancel_pixels(3));
    cache.pump(&ctx, deck, &fonts.options(), false);
    assert!(
        cache.take_pixels().is_empty(),
        "a frame that moves draws none"
    );
    cache.pump(&ctx, deck, &fonts.options(), true);
    let first: Vec<u64> = cache.take_pixels().into_iter().map(|(t, _)| t).collect();
    assert_eq!(first, vec![2], "one a frame, the lowest number first");
    cache.pump(&ctx, deck, &fonts.options(), true);
    let second: Vec<u64> = cache.take_pixels().into_iter().map(|(t, _)| t).collect();
    assert_eq!(second, vec![1]);
    assert_eq!(cache.pixels_waiting(), 0);
    assert!(cache.want_pixels(deck, 99, 200, 0, 4).is_err());
}

#[test]
fn a_slide_asked_for_again_is_not_drawn_again_until_a_build_changes_it() {
    let s = session();
    let deck = &DeckModel::of(s.built().unwrap()).deck;
    let fonts = fonts(&s);
    let ctx = Context::default();
    let mut cache = SlideCache::default();
    for (token, index) in (0..deck.slides.len()).enumerate() {
        cache
            .want_pixels(deck, index, 160, 0, token as u64)
            .unwrap();
    }
    let all = answers(&mut cache, &ctx, deck, &fonts, deck.slides.len());
    assert_eq!(all.len(), deck.slides.len());
    let drawn = cache.work().rastered;

    for (token, index) in (0..deck.slides.len()).enumerate() {
        cache
            .want_pixels(deck, index, 160, 0, 100 + token as u64)
            .unwrap();
    }
    assert_eq!(
        cache.take_pixels().len(),
        deck.slides.len(),
        "kept pixels answer at once"
    );
    assert_eq!(cache.work().rastered, drawn, "nothing was drawn again");

    let changed = BTreeSet::from([deck.slides[1].key.clone()]);
    cache.invalidate(&PartChanges::of(SLIDE, changed.iter().map(String::as_str)));
    for (token, index) in (0..deck.slides.len()).enumerate() {
        cache
            .want_pixels(deck, index, 160, 0, 200 + token as u64)
            .unwrap();
    }
    let at_once = cache.take_pixels();
    assert_eq!(
        at_once.len(),
        deck.slides.len() - 1,
        "the other slides answer at once"
    );
    let redrawn = answers(&mut cache, &ctx, deck, &fonts, 1);
    assert_eq!(redrawn.len(), 1);
    assert_eq!(
        cache.work().rastered,
        drawn + 1,
        "only the changed slide was drawn again"
    );
}

#[test]
fn pixels_kept_for_a_host_stay_within_the_picture_budget() {
    let s = session();
    let deck = &DeckModel::of(s.built().unwrap()).deck;
    let fonts = fonts(&s);
    let ctx = Context::default();
    let mut cache = SlideCache::default();
    let widths = [4090, 4091, 4092, 4093, 4094, 4095, 4096];
    for (token, width) in widths.iter().enumerate() {
        cache.want_pixels(deck, 0, *width, 0, token as u64).unwrap();
    }
    let got = answers(&mut cache, &ctx, deck, &fonts, widths.len());
    assert_eq!(got.len(), widths.len());
    let (kept, bytes) = cache.pixels_kept();
    assert!(bytes <= PICTURE_BUDGET, "{kept} sets, {bytes} bytes");
    assert!(kept < widths.len(), "the ones used longest ago went");
    assert!(Arc::strong_count(got[0].1.as_ref().unwrap()) >= 1);
}

#[test]
fn a_host_cannot_ask_for_a_raster_of_any_size_or_a_slide_that_has_none() {
    let s = session();
    let deck = &DeckModel::of(s.built().unwrap()).deck;
    let mut cache = SlideCache::default();
    for width in [0, MAX_PIXELS_SIDE + 1, u32::MAX as usize, usize::MAX] {
        assert!(
            matches!(
                cache.want_pixels(deck, 0, width, 0, 1),
                Err(typecore_canvas::CanvasError::BadWidth(w)) if w == width
            ),
            "width {width}"
        );
    }
    assert_eq!(cache.pixels_waiting(), 0, "nothing was queued");
    cache.want_pixels(deck, 0, 1, 0, 2).unwrap();
    cache.want_pixels(deck, 0, MAX_PIXELS_SIDE, 0, 3).unwrap();
    let ctx = Context::default();
    let fonts = fonts(&s);
    let got = answers(&mut cache, &ctx, deck, &fonts, 2);
    for (_, answer) in got {
        let p = answer.unwrap();
        assert!(p.width >= 1 && p.width <= MAX_PIXELS_SIDE);
        assert!(p.height >= 1 && p.width * p.height <= MAX_PIXELS_AREA);
    }
}
