//! A presentation opened with a slide first (`Viewer::open_bytes_from`, the embedding's
//! `open(bytes, { start })`) shows that slide as soon as it is built and builds the rest after,
//! between the frames: until the rest is built no command runs, and once it is the viewer holds
//! what a presentation opened at once holds and draws the same pixels.

#[path = "../../slideglance-look/tests/common/pseudo.rs"]
mod pseudo;
mod support;

use std::time::{Duration, Instant};

use egui::{Rect, pos2, vec2};
use egui_kittest::Harness;
use image::RgbaImage;
use slideglance_doc::read_folder;
use slideglance_l10n::Language;
use slideglance_viewer::commands::Command;
use slideglance_viewer::frameless::{CallArgs, FrameEvent};
use slideglance_viewer::{READ_LIMITS, Viewer};
use support::{Framed, common, framed, pptx_in, scratch, viewer_in};

const WINDOW: (f32, f32) = (1280.0, 800.0);

/// A frameless viewer in a window, with nothing open.
fn bare(name: &str) -> Harness<'static, Framed> {
    let dir = scratch(name);
    let mut v = viewer_in(&dir);
    v.set_frameless(true);
    framed(v, Language::English, WINDOW)
}

/// The canvas's test deck as the bytes of a PPTX package.
fn package(name: &str) -> Vec<u8> {
    let dir = scratch(name);
    std::fs::read(pptx_in(&dir, "deck.pptx")).unwrap()
}

/// Runs the viewer's logic and the harness until `done` says so.
fn run_until(h: &mut Harness<'_, Framed>, what: &str, done: impl Fn(&Viewer) -> bool) {
    let end = Instant::now() + Duration::from_secs(120);
    let ctx = h.ctx.clone();
    while !done(&h.state().viewer) {
        assert!(Instant::now() < end, "{what}: never happened");
        h.state_mut().viewer.logic(&ctx);
        h.step();
    }
}

fn events(h: &mut Harness<'_, Framed>) -> Vec<FrameEvent> {
    h.state_mut().viewer.take_events()
}

fn image(h: &mut Harness<'static, Framed>) -> RgbaImage {
    h.render().expect("the harness renders")
}

/// The slides of `h`'s presentation, each as drawn, after `go_to`.
fn slides_drawn(h: &mut Harness<'static, Framed>, count: usize) -> Vec<RgbaImage> {
    (0..count)
        .map(|i| {
            h.state_mut().viewer.go_to(i);
            support::settle(h, |s| &s.viewer);
            image(h)
        })
        .collect()
}

fn assert_same(a: &RgbaImage, b: &RgbaImage, what: &str) {
    assert_eq!(a.dimensions(), b.dimensions(), "{what}: the sizes");
    let differ = a.pixels().zip(b.pixels()).filter(|(p, q)| p != q).count();
    assert_eq!(differ, 0, "{what}: {differ} pixels differ");
}

#[test]
fn a_slide_opened_first_is_shown_before_the_rest_is_built_and_the_deck_ends_as_built_at_once() {
    let bytes = package("preview-pixels");
    let mut at_once = bare("preview-pixels-once");
    assert!(at_once.state_mut().viewer.open_bytes_from(
        "deck.pptx",
        bytes.clone(),
        Some(common::app_fonts()),
        None
    ));
    at_once.run();
    let count = at_once.state().viewer.frame_state().slides;
    assert!(count > 2, "{count} slides");
    let whole = slides_drawn(&mut at_once, count);

    let start = count - 1;
    let mut first = bare("preview-pixels-first");
    assert!(first.state_mut().viewer.open_bytes_from(
        "deck.pptx",
        bytes,
        Some(common::app_fonts()),
        Some(start)
    ));
    run_until(&mut first, "the first slide", |v| {
        v.frame_state().slides > 0
    });
    let seen = events(&mut first);
    assert!(
        seen.iter()
            .any(|e| matches!(e, FrameEvent::Opened { slides } if *slides == count)),
        "the open is told when the slide it asked for is shown"
    );
    let state = first.state().viewer.frame_state();
    assert!(state.building, "the rest of the deck is not built yet");
    assert_eq!((state.slide, state.slides), (start, count));
    assert!(!first.state().viewer.enabled(Command::PreviousSlide));
    let preview = {
        support::settle(&mut first, |s| &s.viewer);
        image(&mut first)
    };

    run_until(&mut first, "the whole deck", |v| !v.is_building());
    first.run();
    let seen = events(&mut first);
    assert!(
        seen.iter()
            .any(|e| matches!(e, FrameEvent::DeckReady { slides } if *slides == count)),
        "the deck is told when it is built"
    );
    assert!(!first.state().viewer.frame_state().building);
    assert!(first.state().viewer.enabled(Command::PreviousSlide));
    // The slide shown first is not drawn again, and no slide differs from the deck built at
    // once.
    first.state_mut().viewer.go_to(start);
    first.run();
    assert_same(&preview, &image(&mut first), "the slide shown first");
    let drawn = slides_drawn(&mut first, count);
    for (i, (a, b)) in drawn.iter().zip(&whole).enumerate() {
        assert_same(a, b, &format!("slide {i}"));
    }
}

#[test]
fn nothing_runs_while_the_rest_of_the_deck_is_built() {
    let mut h = bare("preview-disabled");
    assert!(h.state_mut().viewer.open_bytes_from(
        "deck.pptx",
        package("preview-disabled-deck"),
        Some(common::app_fonts()),
        Some(0)
    ));
    run_until(&mut h, "the first slide", |v| v.frame_state().slides > 0);
    assert!(h.state().viewer.is_building());
    let ctx = h.ctx.clone();
    let refused = h
        .state_mut()
        .viewer
        .run_by_id(&ctx, "next-slide", &CallArgs::none());
    assert!(refused.is_err(), "a command waits for the whole deck");
    assert_eq!(h.state().viewer.frame_state().slide, 0);
    assert!(
        h.state()
            .viewer
            .command_infos()
            .iter()
            .all(|info| !info.enabled)
    );
    run_until(&mut h, "the whole deck", |v| !v.is_building());
    let ran = h
        .state_mut()
        .viewer
        .run_by_id(&ctx, "next-slide", &CallArgs::none());
    assert!(ran.is_ok());
    assert_eq!(h.state().viewer.frame_state().slide, 1);
}

#[test]
fn a_start_past_the_last_slide_shows_the_last() {
    let mut h = bare("preview-clamped");
    assert!(h.state_mut().viewer.open_bytes_from(
        "deck.pptx",
        package("preview-clamped-deck"),
        Some(common::app_fonts()),
        Some(99)
    ));
    run_until(&mut h, "the first slide", |v| v.frame_state().slides > 0);
    let state = h.state().viewer.frame_state();
    assert_eq!(state.slide + 1, state.slides);
    support::settle(&mut h, |s| &s.viewer);
    let preview = image(&mut h);
    run_until(&mut h, "the whole deck", |v| !v.is_building());
    assert_eq!(
        h.state().viewer.frame_state().slide + 1,
        h.state().viewer.frame_state().slides
    );
    support::settle(&mut h, |s| &s.viewer);
    assert_same(&preview, &image(&mut h), "the last slide, shown first");
}

#[test]
fn a_folder_opened_with_a_slide_first_is_built_whole_after_it() {
    let files = read_folder(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck"),
    )
    .unwrap();
    let mut h = bare("preview-folder");
    assert!(h.state_mut().viewer.open_files_from(
        "deck",
        files,
        Some(common::app_fonts()),
        Some(1)
    ));
    run_until(&mut h, "the first slide", |v| v.frame_state().slides > 0);
    assert!(h.state().viewer.is_building());
    assert_eq!(h.state().viewer.frame_state().slide, 1);
    run_until(&mut h, "the whole deck", |v| !v.is_building());
    assert_eq!(h.state().viewer.frame_state().slide, 1);
}

#[test]
fn another_presentation_opened_meanwhile_ends_the_build_of_the_rest() {
    let mut h = bare("preview-superseded");
    let bytes = package("preview-superseded-deck");
    assert!(h.state_mut().viewer.open_bytes_from(
        "deck.pptx",
        bytes.clone(),
        Some(common::app_fonts()),
        Some(1)
    ));
    run_until(&mut h, "the first slide", |v| v.frame_state().slides > 0);
    assert!(h.state().viewer.is_building());
    assert!(h.state_mut().viewer.open_bytes_from(
        "other.pptx",
        bytes,
        Some(common::app_fonts()),
        None
    ));
    run_until(&mut h, "the other deck", |v| !v.is_building());
    h.run();
    assert!(h.state().viewer.frame_state().slides > 2);
}

/// What the slide area draws while the rest of the deck is built, and once it is, holds every
/// text whole in every language.
#[test]
fn the_slide_area_fits_in_every_language_while_the_rest_is_built() {
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(WINDOW.0, WINDOW.1));
    let bytes = package("preview-fits");
    pseudo::every_language(|language| {
        let dir = scratch(&format!("preview-fits-{language:?}"));
        let mut v = viewer_in(&dir);
        v.set_frameless(true);
        let mut h = framed(v, language, WINDOW);
        assert!(h.state_mut().viewer.open_bytes_from(
            "deck.pptx",
            bytes.clone(),
            Some(common::app_fonts()),
            Some(1)
        ));
        run_until(&mut h, "the first slide", |v| v.frame_state().slides > 0);
        pseudo::assert_fits(h.output(), screen, &format!("first slide, {language:?}"));
        run_until(&mut h, "the whole deck", |v| !v.is_building());
        h.run();
        pseudo::assert_fits(h.output(), screen, &format!("whole deck, {language:?}"));
    });
}
