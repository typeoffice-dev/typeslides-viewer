//! The canvas over a built deck: the element under every point of a sweep, the bounds of what
//! it keeps, and what one edit redraws.
//!
//! The deck's words are set in the test face under `tests/deck/fonts/`, which the chain reads
//! before the app font set; the app font set ends the chain, as a layout requires.

use std::path::Path;
use std::time::Instant;

mod common;

use common::app_fonts;
use slideglance_canvas::{DeckFonts, SlideCache};
use slideglance_doc::{DeckModel, ENTRY};
use slideglance_model::deck::{Deck, Slide};
use slideglance_registry::kinds::SLIDE;
use slideglance_render::RenderOptions;
use slideglance_session::SlidesSession;
use typecore_canvas::Answers;
use typecore_canvas::{DRAWN_LIMIT, PICTURE_BUDGET};
use typecore_registry::part::PartChanges;
use typecore_session::Session;
use typecore_session::SourcePatch;

const K: usize = 30;

fn session() -> Session {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/deck");
    let files = slideglance_doc::read_folder(&root).unwrap();
    let app = app_fonts();
    let s = Session::view_files(files, ENTRY, Some(app));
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

#[test]
fn a_sweep_finds_the_smallest_element_around_every_point_and_none_outside() {
    let s = session();
    let deck = &DeckModel::of(s.built().unwrap()).deck;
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

/// `deck` with copies of its slides under keys of their own, `n` slides in all.
fn many_slides(deck: &Deck, n: usize) -> Deck {
    let mut out = deck.clone();
    while out.slides.len() < n {
        let mut copy = Slide::clone(&deck.slides[out.slides.len() % deck.slides.len()]);
        copy.key = format!("copy-{}", out.slides.len());
        out.slides.push(copy.shared());
    }
    out
}

#[test]
fn drawing_every_slide_k_times_at_many_scales_keeps_the_cache_within_its_bounds() {
    let s = session();
    let deck = many_slides(&DeckModel::of(s.built().unwrap()).deck, DRAWN_LIMIT + 3);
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
    let deck = many_slides(&DeckModel::of(s.built().unwrap()).deck, DRAWN_LIMIT + 1);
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

    // A build that changed the slide drops its drawing; its picture stays only to stand in
    // for the new one, and is not shown as drawn.
    cache.invalidate(&PartChanges::of(SLIDE, [first.as_str()]));
    assert_eq!(cache.pictures().0, 1);
    let (redrawn, _) = cache
        .picture(&ctx, &deck, 0, &fonts.options(), 0.5)
        .unwrap();
    assert_ne!(redrawn, shown);
    assert!(cache.holds_drawing(first));
    assert_eq!(
        cache.pictures().0,
        1,
        "the stand-in goes with the new picture"
    );
}

#[test]
fn an_edit_redraws_only_the_slide_it_changed_and_reuses_the_rest() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/deck");
    let files = slideglance_doc::read_folder(&root).unwrap();
    let app = app_fonts();
    let mut s = Session::from_files(files, ENTRY, Some(app));
    s.take_drawn_changes();
    let ctx = egui::Context::default();
    let mut cache = SlideCache::default();
    let keys: Vec<String> = DeckModel::of(s.built().unwrap())
        .deck
        .slides
        .iter()
        .map(|sl| sl.key.clone())
        .collect();
    {
        let fonts = fonts(&s);
        let deck = &DeckModel::of(s.built().unwrap()).deck;
        for index in 0..deck.slides.len() {
            cache
                .picture(&ctx, deck, index, &fonts.options(), 1.0)
                .unwrap();
        }
    }
    let source = String::from_utf8(s.files().read("slides/words.tsx").unwrap().to_vec()).unwrap();
    let mut text = "Costs held.".to_string();
    for (round, letter) in "abcdefghij".chars().enumerate() {
        // One typed letter: a patch of one character, built through the session.
        let at = source.find("Costs held.").unwrap() + text.len();
        let typed = Instant::now();
        s.edit(&[SourcePatch {
            file: "slides/words.tsx".into(),
            range: at..at,
            text: letter.to_string(),
        }])
        .unwrap();
        let built = typed.elapsed();
        text.push(letter);
        let changes = s.take_drawn_changes();
        assert!(!changes.all, "round {round}: {changes:?}");
        assert_eq!(
            changes.keys(SLIDE).collect::<Vec<_>>(),
            [&keys[0]],
            "round {round}"
        );
        cache.invalidate(&changes);
        assert!(!cache.holds_drawing(&keys[0]));
        assert!(cache.holds_drawing(&keys[1]), "the other slide is reused");
        let fonts = fonts(&s);
        let deck = &DeckModel::of(s.built().unwrap()).deck;
        let before = cache.work();
        let drawn_at = Instant::now();
        cache.picture(&ctx, deck, 0, &fonts.options(), 1.0).unwrap();
        cache.picture(&ctx, deck, 1, &fonts.options(), 1.0).unwrap();
        let drawn = drawn_at.elapsed();
        let work = cache.work();
        assert_eq!(
            (work.drawn - before.drawn, work.rastered - before.rastered),
            (1, 1),
            "round {round}: one slide drawn and rasterised, the other shown as kept"
        );
        assert_eq!(
            cache.pictures().0,
            keys.len(),
            "round {round}: one picture a slide"
        );
        eprintln!("letter {round}: build {built:?}, redraw of one slide {drawn:?}");
    }
}

/// What each slide's text was drawn in is kept one entry a slide however often the slides are
/// drawn and dropped: a dropped slide's entry goes with its drawing and comes back when it is
/// drawn again, and drawing a slide to the same answer is no change.
#[test]
fn the_fonts_of_the_slides_drawn_stay_one_a_slide() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/deck");
    let mut files = slideglance_doc::read_folder(&root).unwrap();
    let theme = String::from_utf8(files["theme.ts"].clone()).unwrap();
    assert!(theme.contains("Slideglance Test Mtx Sample"));
    files.insert(
        "theme.ts".to_string(),
        theme
            .replace("Slideglance Test Mtx Sample", "Pretendard")
            .into_bytes(),
    );
    let s = Session::view_files(files, ENTRY, Some(app_fonts()));
    assert!(s.problem().is_none(), "{:?}", s.problem());
    let deck = &DeckModel::of(s.built().unwrap()).deck;
    let fonts = fonts(&s);
    let mut cache = SlideCache::default();
    let first = PartChanges::of(SLIDE, [deck.slides[0].key.as_str()]);
    let mut changes = Vec::new();
    for _ in 0..K {
        for index in 0..deck.slides.len() {
            cache.drawn(deck, index, &fonts.options()).unwrap();
        }
        let kept: Vec<_> = cache.fonts(deck).collect();
        assert_eq!(kept.len(), deck.slides.len());
        assert!(
            kept.iter()
                .any(|(_, f)| f.substituted.iter().any(|r| r.requested == "Pretendard")),
            "{kept:?}"
        );
        changes.push(cache.fonts_changes());
        cache.invalidate(&first);
        assert_eq!(cache.fonts(deck).count(), deck.slides.len() - 1);
        assert!(cache.fonts(deck).all(|(index, _)| index != 0));
    }
    // Each round drops slide 1's entry and keeps it again: two changes a round, whatever K.
    let steps: Vec<u64> = changes.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(steps.iter().all(|s| *s == 2), "{changes:?}");
}

#[test]
fn a_drawing_without_the_groups_a_show_asks_for_is_drawn_again_once() {
    // A chart build or a morph by word asks a slide drawn with its parts or its words apart;
    // a drawing kept without them is drawn again, and one kept with them serves after.
    let s = session();
    let deck = &DeckModel::of(s.built().unwrap()).deck;
    let fonts = fonts(&s);
    let plain = fonts.options();
    let mut cache = SlideCache::default();
    cache.drawn(deck, 0, &plain).unwrap();
    for (name, asked) in [
        (
            "parts",
            RenderOptions {
                graphic_parts: true,
                ..plain
            },
        ),
        (
            "words",
            RenderOptions {
                text_ranges: true,
                text_units: true,
                ..plain
            },
        ),
    ] {
        let before = cache.work().drawn;
        let drawn = cache.drawn(deck, 0, &asked).unwrap();
        assert_eq!(cache.work().drawn, before + 1, "{name}: drawn again");
        cache.drawn(deck, 0, &asked).unwrap();
        assert_eq!(cache.work().drawn, before + 1, "{name}: kept after");
        assert!(cache.holds(deck, 0, &asked), "{name}");
        drop(drawn);
    }
}

#[test]
fn slides_dropped_under_k_keys_that_come_and_go_leave_no_marks_behind() {
    let s = session();
    let deck = many_slides(&DeckModel::of(s.built().unwrap()).deck, DRAWN_LIMIT + 1);
    let fonts = fonts(&s);
    let ctx = egui::Context::default();
    let mut cache = SlideCache::default();
    let live = PartChanges::of(SLIDE, deck.slides.iter().map(|s| s.key.as_str()));
    let mut top = 0;
    for round in 0..(40 * K) {
        // A key of its own each round, as a slide renamed by every edit has.
        cache.invalidate(&PartChanges::of(SLIDE, [format!("gone-{round}").as_str()]));
        top = top.max(cache.drop_marks());
        if round % 100 == 0 {
            // The slides really drawn are dropped and drawn again as an edit does.
            cache.invalidate(&live);
            for index in 0..deck.slides.len() {
                cache
                    .picture(&ctx, &deck, index, &fonts.options(), 1.0)
                    .unwrap();
            }
        }
    }
    assert!(
        top <= 256 + 1 + deck.slides.len(),
        "{top} marks after {} keys",
        40 * K
    );
}

#[test]
fn pictures_of_a_show_are_let_go_but_the_slide_kept_k_times() {
    let s = session();
    let deck = many_slides(&DeckModel::of(s.built().unwrap()).deck, 4);
    let fonts = fonts(&s);
    let ctx = egui::Context::default();
    let mut cache = SlideCache::default();
    let kept = deck.slides[1].key.clone();
    let mut after = None;
    for round in 0..K {
        // The show draws every slide large and the list draws small pictures of them.
        for index in 0..deck.slides.len() {
            cache
                .picture(&ctx, &deck, index, &fonts.options(), 3.0)
                .unwrap();
            cache
                .picture(&ctx, &deck, index, &fonts.options(), 0.2)
                .unwrap();
        }
        let (count, bytes) = cache.pictures();
        assert!(count >= deck.slides.len() * 2, "round {round}: {count}");
        cache.release_larger_than(1 << 20, &kept);
        let (count, bytes_after) = cache.pictures();
        // The small pictures and the large one of the slide kept stay.
        assert_eq!(count, deck.slides.len() + 1, "round {round}");
        assert!(bytes_after < bytes);
        match after {
            None => after = Some((count, bytes_after)),
            Some(first) => assert_eq!((count, bytes_after), first, "round {round}"),
        }
    }
}
