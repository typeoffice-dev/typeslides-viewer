//! A presentation opened with a slide first (`Viewer::open_bytes_from`, the embedding's
//! `open(bytes, { start })`) shows that slide as soon as it is built and builds the rest after,
//! between the frames: until the rest is built no command runs, and once it is the viewer holds
//! what a presentation opened at once holds and draws the same pixels.

use crate::support;
use typecore_look::fit as pseudo;

use std::time::{Duration, Instant};

use egui::{Rect, pos2, vec2};
use egui_kittest::Harness;
use image::RgbaImage;
use support::{Framed, common, framed, pptx_in, scratch, viewer_in};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::refusal::RefusalCore;
use typecore_l10n::Language;
use typeslides_doc::{ENTRY, export_pptx, read_folder};
use typeslides_viewer::Viewer;
use typeslides_viewer::commands::Command;
use typeslides_viewer::commands::ViewerCommand;
use typeslides_viewer::frameless::{CallArgs, DrawnAt, FrameEvent};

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
    assert!(
        !first
            .state()
            .viewer
            .enabled(Command::Product(ViewerCommand::PreviousSlide))
    );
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
    assert!(
        first
            .state()
            .viewer
            .enabled(Command::Product(ViewerCommand::PreviousSlide))
    );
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
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../typeslides-canvas/tests/deck"),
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

/// Every `slideDrawn` the viewer has told since `events` was last emptied.
fn drawn_events(h: &mut Harness<'_, Framed>, into: &mut Vec<DrawnAt>) {
    for event in events(h) {
        if let FrameEvent::SlideDrawn(at) = event {
            into.push(at);
        }
    }
}

/// Opens the test deck with the slide `start` first and runs until it shows.
fn showing(name: &str, start: usize) -> (Harness<'static, Framed>, usize, Vec<RgbaImage>) {
    showing_deck(name, package(&format!("{name}-deck")), start)
}

/// Opens the package `bytes` with the slide `start` first and runs until it shows; with it the
/// number of its slides and each of them as the package opened at once draws it.
fn showing_deck(
    name: &str,
    bytes: Vec<u8>,
    start: usize,
) -> (Harness<'static, Framed>, usize, Vec<RgbaImage>) {
    let mut at_once = bare(&format!("{name}-once"));
    assert!(at_once.state_mut().viewer.open_bytes_from(
        "deck.pptx",
        bytes.clone(),
        Some(common::app_fonts()),
        None
    ));
    at_once.run();
    let count = at_once.state().viewer.frame_state().slides;
    let whole = slides_drawn(&mut at_once, count);
    let mut h = bare(name);
    assert!(h.state_mut().viewer.open_bytes_from(
        "deck.pptx",
        bytes,
        Some(common::app_fonts()),
        Some(start)
    ));
    run_until(&mut h, "the first slide", |v| v.frame_state().slides > 0);
    (h, count, whole)
}

/// The slide shown first is drawn: the state's `drawing` goes off and `slideDrawn` names the slide
/// once, in the normal view and with no step.
#[test]
fn the_drawing_state_goes_off_when_the_slide_shown_first_is_drawn() {
    let (mut h, _, _) = showing("preview-drawn-flag", 1);
    let mut told = Vec::new();
    run_until(&mut h, "the slide drawn", |v| v.drawn_at().is_some());
    drawn_events(&mut h, &mut told);
    support::settle(&mut h, |s| &s.viewer);
    drawn_events(&mut h, &mut told);
    assert!(!h.state().viewer.frame_state().drawing);
    let first = DrawnAt {
        show: false,
        slide: 1,
        step: None,
    };
    assert_eq!(
        told.iter().filter(|at| **at == first).count(),
        1,
        "{told:?}"
    );
    assert!(h.state().viewer.is_building() || told.contains(&first));
}

/// A slide asked for while the rest of the deck is built is built at once: it is drawn as the deck
/// built whole draws it while the rest is still being built, and the rest goes on after it.
#[test]
fn a_slide_asked_for_while_the_rest_is_built_is_built_first() {
    let (mut h, count, whole) = showing("preview-jump", 0);
    assert!(h.state().viewer.is_building());
    let last = count - 1;
    assert!(!h.state().viewer.slide_is_built(last));
    assert!(h.state_mut().viewer.want_slide(last));
    h.state_mut().viewer.go_to(last);
    assert!(
        h.state().viewer.is_building(),
        "the rest of the deck goes on after the jump"
    );
    assert!(h.state().viewer.slide_is_built(last));
    support::settle(&mut h, |s| &s.viewer);
    assert_same(
        &image(&mut h),
        &whole[last],
        "the slide asked for, drawn while the rest builds",
    );
    run_until(&mut h, "the whole deck", |v| !v.is_building());
    let drawn = slides_drawn(&mut h, count);
    for (i, (a, b)) in drawn.iter().zip(&whole).enumerate() {
        assert_same(a, b, &format!("slide {i} once the rest is built"));
    }
}

/// The slides [`large_package`] adds to the test deck.
const LARGE_SLIDES: usize = 5;

/// The canvas's test deck with [`LARGE_SLIDES`] slides more, each of 24 labelled cells with a long
/// description, as the bytes of a PPTX package. The modules its slides are read into hold more
/// source than the least a preview makes stand-ins for (`typecore_doc::STUB_MIN_BYTES`).
fn large_package() -> Vec<u8> {
    let mut files = read_folder(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../typeslides-canvas/tests/deck"),
    )
    .unwrap();
    let mut imports = String::new();
    let mut slides = String::new();
    for n in 0..LARGE_SLIDES {
        files.insert(
            format!("slides/cells{n}.tsx"),
            format!(
                r#"import {{ Shape, Slide }} from "@typeslides/components";

const cells = Array.from({{ length: 24 }}, (_, i) => i);
const described = "The cell of a table drawn as shapes. ".repeat(80);

export default function Cells() {{
  return (
    <Slide layout="title-content" key="cells{n}">
      {{cells.map((i) => (
        <Shape key={{`cell${{i}}`}} nvSpPr={{{{ cNvPr: {{ descr: described }} }}}} geometry={{(i + {n}) % 3 ? "rect" : "roundRect"}}
               fill={{{{ scheme: `accent${{((i + {n}) % 6) + 1}}` }}}} line="none"
               frame={{{{ x: `${{1 + (i % 6) * 5}}cm`, y: `${{1 + Math.floor(i / 6) * 4}}cm`, width: "4.5cm", height: "3.5cm" }}}}
               txBody={{{{ p: [{{ r: [{{ rPr: {{ sz: "9pt" }}, t: `${{i + {n}00}}` }}] }}] }}}} />
      ))}}
    </Slide>
  );
}}
"#
            )
            .into_bytes(),
        );
        imports.push_str(&format!("import Cells{n} from \"./slides/cells{n}\";\n"));
        slides.push_str(&format!("    <Cells{n} />\n"));
    }
    let deck = String::from_utf8(files[ENTRY].clone()).unwrap();
    let deck = deck
        .replacen("\nexport default", &format!("{imports}\nexport default"), 1)
        .replacen(
            "  </Presentation>",
            &format!("{slides}  </Presentation>"),
            1,
        );
    files.insert(ENTRY.to_string(), deck.into_bytes());
    export_pptx(&files, ENTRY, Some(&common::app_fonts())).unwrap()
}

/// The slide modules the previews of the open presentation evaluated as stand-ins, read once the
/// whole deck is built.
fn stand_ins(h: &Harness<'_, Framed>) -> u64 {
    h.state().viewer.session().unwrap().work().modules_stubbed
}

/// A deck whose slide modules a preview evaluates as stand-ins, because their source is large,
/// draws every slide as the deck opened at once does: the slide shown first while the others are
/// stand-ins, and all of them once the deck is built.
#[test]
fn a_deck_previewed_with_stand_in_slides_draws_what_the_deck_opened_at_once_does() {
    let start = 4;
    let (mut h, count, whole) = showing_deck("preview-stand-ins", large_package(), start);
    assert_eq!(count, 3 + LARGE_SLIDES);
    assert!(h.state().viewer.is_building());
    support::settle(&mut h, |s| &s.viewer);
    assert_same(
        &image(&mut h),
        &whole[start],
        "the slide shown first, drawn while the others are stand-ins",
    );
    run_until(&mut h, "the whole deck", |v| !v.is_building());
    assert_eq!(
        stand_ins(&h),
        count as u64 - 1,
        "every slide but the one shown was a stand-in"
    );
    let drawn = slides_drawn(&mut h, count);
    for (i, (a, b)) in drawn.iter().zip(&whole).enumerate() {
        assert_same(a, b, &format!("slide {i}"));
    }
}

/// A slide asked for that the preview evaluated as a stand-in is drawn as the deck opened at once
/// draws it, not as the stand-in, which holds none of its content.
#[test]
fn a_slide_asked_for_while_it_is_a_stand_in_is_drawn_with_its_content() {
    let (mut h, count, whole) = showing_deck("preview-stand-ins-jump", large_package(), 0);
    let asked = count - 1;
    assert!(h.state().viewer.is_building());
    assert!(!h.state().viewer.slide_is_built(asked));
    assert!(h.state_mut().viewer.want_slide(asked));
    h.state_mut().viewer.go_to(asked);
    support::settle(&mut h, |s| &s.viewer);
    assert_same(&image(&mut h), &whole[asked], "the slide asked for");
    run_until(&mut h, "the whole deck", |v| !v.is_building());
    assert!(stand_ins(&h) >= count as u64 - 1, "{}", stand_ins(&h));
    let drawn = slides_drawn(&mut h, count);
    for (i, (a, b)) in drawn.iter().zip(&whole).enumerate() {
        assert_same(a, b, &format!("slide {i} once the deck is built"));
    }
}

/// A slide prepared is drawn at the size the canvas shows, so going to it draws it in the frame
/// that goes there.
#[test]
fn a_slide_prepared_is_drawn_when_the_canvas_goes_to_it() {
    let (mut h, count, _) = showing("preview-prepare", 0);
    run_until(&mut h, "the whole deck", |v| !v.is_building());
    support::settle(&mut h, |s| &s.viewer);
    let slide = count - 1;
    let ctx = h.ctx.clone();
    let end = Instant::now() + Duration::from_secs(60);
    while !h.state_mut().viewer.prepare_slide(&ctx, slide).unwrap() {
        assert!(Instant::now() < end, "the slide was never drawn ahead");
        std::thread::sleep(Duration::from_millis(5));
        h.step();
    }
    h.state_mut().viewer.go_to(slide);
    h.step();
    assert_eq!(
        h.state().viewer.drawn_at(),
        Some(DrawnAt {
            show: false,
            slide,
            step: None
        }),
        "the frame that goes to a prepared slide draws it"
    );
}

/// A show sets the state's `drawing` and tells `slideDrawn` with the step the slide stands at.
#[test]
fn a_show_tells_each_slide_and_step_it_drew() {
    let (mut h, _, _) = showing("preview-show", 0);
    run_until(&mut h, "the whole deck", |v| !v.is_building());
    let ctx = h.ctx.clone();
    let mut told = Vec::new();
    h.state_mut()
        .viewer
        .run_by_id(&ctx, "from-start", &CallArgs::none())
        .unwrap();
    // The slide's transition plays first, a step is drawn after it.
    for _ in 0..200 {
        std::thread::sleep(Duration::from_millis(10));
        h.step();
        drawn_events(&mut h, &mut told);
        if told.iter().any(|at| at.show) {
            break;
        }
    }
    assert!(
        told.iter()
            .any(|at| at.show && at.slide == 0 && at.step == Some(0)),
        "{told:?}"
    );
    assert!(!h.state().viewer.frame_state().drawing);
    h.state_mut()
        .viewer
        .run_by_id(&ctx, "next", &CallArgs::none())
        .unwrap();
    for _ in 0..200 {
        std::thread::sleep(Duration::from_millis(10));
        h.step();
        drawn_events(&mut h, &mut told);
        if told.iter().filter(|at| at.show).count() >= 2 {
            break;
        }
    }
    let shown: std::collections::BTreeSet<_> = told
        .iter()
        .filter(|at| at.show)
        .map(|at| (at.slide, at.step))
        .collect();
    assert!(
        shown.len() >= 2,
        "a second step or slide was drawn: {told:?}"
    );
}
