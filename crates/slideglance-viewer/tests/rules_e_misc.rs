//! Rules of the normal view's ink and its layouts that the window's own state decides
//! (viewer.md 「보기」 기본 보기에서 그리기, 그리기 동작, 잉크 저장, 너비 등급과 터치 배치): the
//! strip's previews, what a stroke does outside the slide and under a zoom, how strokes drawn
//! while the session works are asked for, the bars of a small window and the notices of a
//! presentation kept in memory.

mod support;

use egui::{Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_doc::ENTRY;
use slideglance_viewer::AppCore;
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::{ViewerCommand, ViewerCommands};
use slideglance_viewer::hosts::HostsCore;
use slideglance_viewer::keys::{VIEWER_INK_FAILED, VIEWER_INK_MEMORY};
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::refusal::RefusalCore;
use slideglance_viewer::resources;
use slideglance_viewer::{View, Viewer};
use support::draw::{WINDOW, drawing, opened, red_in, run, traces, until};
use support::pointer::{drag, line};
use support::{Framed, deck_in, framed, scratch, viewer_in};
use typecore_commands::CoreCommand;
use typecore_l10n::Language;
use typecore_l10n::Localizer;
use typecore_look::widgets::MessageKind;

/// The lowest point of the first slide's ink, in EMU on the slide.
fn ink_bottom(v: &Viewer) -> f64 {
    slideglance_render::slide_inks(v.presentation().unwrap(), 0)
        .iter()
        .flat_map(|p| p.traces.iter().flat_map(|t| t.points.iter().map(|q| q.y)))
        .fold(f64::MIN, f64::max)
}

/// The slide's height in EMU: the test deck's slide is 33.867 by 19.05 cm.
const SLIDE_HEIGHT_EMU: f64 = 6_858_000.0;

/// A stroke that starts on the slide and runs out of it is kept with its points as they are,
/// and what lies outside the slide is not drawn; a press outside the slide starts none.
#[test]
fn a_stroke_running_out_of_the_slide_keeps_its_points_and_a_press_outside_starts_none() {
    let (mut h, _, slide) = drawing("rules-e-outside");
    let inside = slide.min + vec2(0.5 * slide.width(), 0.85 * slide.height());
    let beyond = pos2(inside.x, slide.max.y + 40.0);
    let points: Vec<Pos2> = (0..=12)
        .map(|i| inside + (beyond - inside) * (i as f32 / 12.0))
        .collect();
    assert!(
        beyond.y < WINDOW.1 - 2.0 * support::KITTEST_MARGIN - 40.0,
        "the window has room below the slide: {slide:?} in {WINDOW:?}"
    );
    drag(&mut h, &points);
    until(&mut h, |v| traces(v) == [1]);
    support::settle(&mut h, |s| &s.viewer);
    let lowest = ink_bottom(&h.state().viewer);
    assert!(
        lowest > SLIDE_HEIGHT_EMU,
        "the points past the slide's edge are kept: {lowest}"
    );
    let outside = Rect::from_min_max(
        pos2(slide.min.x, slide.max.y + 1.0),
        pos2(slide.max.x, beyond.y + 20.0),
    );
    assert_eq!(
        red_in(&mut h, outside),
        0,
        "nothing is drawn outside the slide"
    );
    // A press that starts outside the slide draws nothing.
    let start = pos2(slide.center().x, slide.max.y + 25.0);
    let back: Vec<Pos2> = (0..=12)
        .map(|i| start + (pos2(start.x, slide.center().y) - start) * (i as f32 / 12.0))
        .collect();
    drag(&mut h, &back);
    h.run();
    assert_eq!(
        traces(&h.state().viewer),
        [1],
        "a stroke does not start outside the slide"
    );
}

/// The pen's width is a length of the slide: the pixels a stroke covers grow in proportion to
/// the zoom, and the width kept does not depend on it.
#[test]
fn the_pen_width_is_a_slide_length_that_grows_with_the_zoom() {
    let (mut h, _, slide) = drawing("rules-e-zoomed-pen");
    let thickness = |h: &mut Harness<'static, Framed>, at: Pos2| {
        let image = h.render().expect("the frame renders");
        let x = at.x as u32;
        (0..image.height())
            .filter(|y| {
                let [r, g, b, _] = image.get_pixel(x, *y).0;
                r > 150 && g < 90 && b < 90 && (*y as f32 - at.y).abs() < 40.0
            })
            .count() as f32
    };
    // The zoom keeps the slide's centre in the middle of the area: strokes on both sides of it.
    let stroke_at = |h: &mut Harness<'static, Framed>, dy: f32| -> Pos2 {
        let at = slide.center() + vec2(0.0, dy);
        let points: Vec<Pos2> = (0..=10)
            .map(|i| at + vec2(-120.0 + 24.0 * i as f32, 0.0))
            .collect();
        drag(h, &points);
        at
    };
    run(&mut h, Command::Core(CoreCommand::ZoomIn));
    let first = h.state().viewer.settings().last_zoom.expect("zoomed");
    let at = stroke_at(&mut h, -80.0);
    until(&mut h, |v| traces(v) == [1]);
    support::settle(&mut h, |s| &s.viewer);
    let thin = thickness(&mut h, at);
    run(&mut h, Command::Core(CoreCommand::ZoomIn));
    run(&mut h, Command::Core(CoreCommand::ZoomIn));
    let second = h.state().viewer.settings().last_zoom.expect("zoomed more");
    assert!(
        second > first * 1.3,
        "the zoom steps: {first} then {second}"
    );
    let at = stroke_at(&mut h, 80.0);
    until(&mut h, |v| traces(v) == [2]);
    support::settle(&mut h, |s| &s.viewer);
    let thick = thickness(&mut h, at);
    assert!(thin > 0.0 && thick > 0.0, "{thin} and {thick}");
    let (ratio, zoom) = (thick / thin, second / first);
    assert!(
        (ratio - zoom).abs() < 0.25 * zoom,
        "the stroke grew {ratio} times for a zoom of {zoom}"
    );
    // Both strokes carry the same width in slide lengths, and their points are slide
    // coordinates: a line of 240 points across the screen spans 240 over the zoom slide pixels.
    let deck = h.state().viewer.presentation().unwrap();
    let part = &slideglance_render::slide_inks(deck, 0)[0];
    assert_eq!(part.traces[0].brush.width, part.traces[1].brush.width);
    let span = |t: &typecore_model::ink::InkTrace| {
        let xs = t.points.iter().map(|p| p.x);
        xs.clone().fold(f64::MIN, f64::max) - xs.fold(f64::MAX, f64::min)
    };
    for (trace, zoom) in [(0, first), (1, second)] {
        let wanted = 240.0 / f64::from(zoom) * 9525.0;
        let got = span(&part.traces[trace]);
        assert!(
            (got - wanted).abs() < 0.05 * wanted,
            "stroke {trace} spans {got} EMU of the slide, {wanted} wanted"
        );
    }
}

/// Strokes finished while the session answers an edit are asked for together, and each stroke
/// is one step of the history whatever the bundle.
#[test]
fn strokes_finished_while_the_session_works_are_one_request_and_each_an_undo_step() {
    let (mut h, _, slide) = drawing("rules-e-bundle");
    // Three strokes with no frame of the session's answers between them.
    for y in [0.3, 0.4, 0.6] {
        drag(&mut h, &line(slide, 0.2, 0.6, y));
    }
    until(&mut h, |v| traces(v) == [3]);
    support::settle(&mut h, |s| &s.viewer);
    run(&mut h, Command::Product(ViewerCommand::PenOff));
    for left in [2, 1] {
        run(&mut h, Command::Product(ViewerCommand::UndoInk));
        until(&mut h, |v| traces(v) == [left]);
    }
    run(&mut h, Command::Product(ViewerCommand::UndoInk));
    until(&mut h, |v| traces(v).is_empty());
    run(&mut h, Command::Product(ViewerCommand::RedoInk));
    until(&mut h, |v| traces(v) == [1]);
}

/// Steps the window until the slides and previews it asked for have landed.
fn quiet(h: &mut Harness<'static, Framed>) {
    let mut still = 0;
    for _ in 0..120 {
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(25));
        let ctx = h.ctx.clone();
        h.state_mut().viewer.logic(&ctx);
        match h.state().viewer.canvas().cache().ahead_count() == (0, 0) {
            true => still += 1,
            false => still = 0,
        }
        if still >= 4 {
            return;
        }
    }
}

/// The test deck exported as a PPTX package, as the web page reads one.
fn package() -> Vec<u8> {
    let folder =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck");
    let files = slideglance_doc::read_folder(&folder).unwrap();
    slideglance_doc::export_pptx(&files, ENTRY, Some(&support::common::app_fonts())).unwrap()
}

/// A presentation opened from memory keeps its ink in memory and says so on an information bar
/// once.
#[test]
fn a_presentation_opened_from_memory_keeps_ink_in_memory_and_says_so_once() {
    let mut v = viewer_in(&scratch("rules-e-memory"));
    v.draw_title_bar(typecore_look::tokens::window::WINDOW_BUTTONS_WIDTH);
    assert!(v.open_bytes("memory.pptx", package(), Some(support::common::app_fonts())));
    let mut h = framed(v, Language::Korean, WINDOW);
    support::settle(&mut h, |s| &s.viewer);
    let slide = support::draw::slide_rect(&h);
    run(&mut h, Command::Product(ViewerCommand::Draw));
    drag(&mut h, &line(slide, 0.2, 0.6, 0.3));
    until(&mut h, |v| traces(v) == [1]);
    let bar = h.state().viewer.bar().expect("the information bar");
    assert_eq!(
        (bar.kind, bar.message.key),
        (MessageKind::Info, VIEWER_INK_MEMORY)
    );
    let text = Localizer::new(Language::Korean, &resources())
        .message(&bar.message)
        .as_str()
        .to_owned();
    assert_eq!(
        text,
        "이 프레젠테이션은 파일에 저장되지 않으므로 잉크는 이 창을 닫으면 사라집니다."
    );
    drag(&mut h, &line(slide, 0.2, 0.6, 0.5));
    until(&mut h, |v| traces(v) == [2]);
    assert!(h.state().viewer.bar().is_none(), "said once");
}

/// A stroke the file cannot take says why on a warning bar, and the ink a presentation holds is
/// drawn in the PDF exported from it.
#[test]
fn a_refused_stroke_says_why_and_saved_ink_is_in_the_pdf() {
    use std::os::unix::fs::PermissionsExt;
    let (mut h, file, slide) = drawing("rules-e-ink-refused");
    let plain = h.state().viewer.export_pdf(false).expect("a PDF").pdf;
    drag(&mut h, &line(slide, 0.2, 0.6, 0.3));
    until(&mut h, |v| traces(v) == [1]);
    support::settle(&mut h, |s| &s.viewer);
    let inked = h.state().viewer.export_pdf(false).expect("a PDF").pdf;
    assert!(
        inked != plain && inked.len() > plain.len(),
        "the PDF draws the ink: {} against {} bytes",
        inked.len(),
        plain.len()
    );
    let dir = file.parent().unwrap().to_path_buf();
    let open = std::fs::metadata(&dir).unwrap().permissions();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    drag(&mut h, &line(slide, 0.2, 0.6, 0.6));
    until(&mut h, |v| v.bar().is_some());
    std::fs::set_permissions(&dir, open).unwrap();
    let bar = h.state().viewer.bar().expect("the warning bar");
    assert_eq!(
        (bar.kind, bar.message.key),
        (MessageKind::Warning, VIEWER_INK_FAILED)
    );
    let text = Localizer::new(Language::Korean, &resources())
        .message(&bar.message)
        .as_str()
        .to_owned();
    assert!(
        text.starts_with("잉크를 저장하지 못했습니다.") && text.contains("쓸 수 없습니다"),
        "the reason is told: {text}"
    );
}

/// A window no edge of the slide area holds the ink bar in one line of keeps its aids behind
/// 「더 보기」, and keeps the tools and the history's ends on the bar; the show's ink bar does
/// the same.
#[test]
fn the_aids_stand_behind_the_more_button_and_the_tools_and_history_stay() {
    fn name_of(command: Command) -> String {
        Localizer::new(Language::Korean, &resources())
            .text(command.spec().label)
            .as_str()
            .to_owned()
    }
    let aids = [
        Command::Product(ViewerCommand::StraightLine),
        Command::Product(ViewerCommand::Ruler),
        Command::Product(ViewerCommand::ShapeRecognition),
        Command::Product(ViewerCommand::InkReplay),
        Command::Product(ViewerCommand::ClearInk),
    ];
    let stays = [
        Command::Product(ViewerCommand::Pen),
        Command::Product(ViewerCommand::Highlighter),
        Command::Product(ViewerCommand::Eraser),
        Command::Product(ViewerCommand::PartEraser),
        Command::Product(ViewerCommand::UndoInk),
        Command::Product(ViewerCommand::RedoInk),
    ];
    let (v, _) = opened("rules-e-more-normal");
    let mut h = framed(v, Language::Korean, (760.0, 380.0));
    run(&mut h, Command::Product(ViewerCommand::Draw));
    for c in aids {
        assert!(
            h.query_by_label(&name_of(c)).is_none(),
            "{c:?} is behind 「더 보기」"
        );
    }
    for c in stays {
        assert!(
            h.query_by_label(&name_of(c)).is_some(),
            "{c:?} stays on the bar"
        );
    }
    h.query_all_by_label("더 보기")
        .max_by_key(|n| n.rect().min.y as i32)
        .expect("the bar's 「더 보기」")
        .click();
    h.run();
    for c in aids {
        assert!(
            h.query_by_label(&name_of(c)).is_some(),
            "{c:?} is a row of the menu"
        );
    }

    // The show's bar on a screen that small.
    let mut h = support::show::show_in("rules-e-more-show", (420.0, 300.0), 0.25, 2);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    support::show::point(&mut h, pos2(300.0, 200.0));
    assert!(
        h.query_by_label("더 보기").is_some(),
        "the show's bar has 「더 보기」"
    );
    for c in aids {
        assert!(
            h.query_by_label(&name_of(c)).is_none(),
            "{c:?} is behind it in the show"
        );
    }
    for c in stays {
        assert!(
            h.query_all_by_label(&name_of(c)).next().is_some(),
            "{c:?} stays on the show's bar"
        );
    }
}

/// The strip under the slide shows its previews as pictures of the cache the list uses, and the
/// window that turns wide keeps them there.
#[test]
fn the_strip_draws_its_previews_through_the_cache_the_list_uses() {
    let dir = scratch("rules-e-strip");
    let mut v = viewer_in(&dir);
    v.set_touch_input(true);
    v.open_path(&deck_in(&dir, "분기 보고"));
    support::opened(&mut v);
    let mut h = framed(v, Language::Korean, (834.0, 1100.0));
    quiet(&mut h);
    let slides = support::slides(&h.state().viewer);
    let kept = |h: &Harness<'static, Framed>| h.state().viewer.canvas().cache().pictures().0;
    let pictures = kept(&h);
    assert!(
        pictures >= slides,
        "the strip's previews are the cache's pictures: {pictures} for {slides} slides"
    );
    h.set_size(vec2(1616.0, 1016.0));
    quiet(&mut h);
    assert!(
        kept(&h) >= pictures,
        "the list's previews join them in the same cache"
    );
}

/// The sorter's tiles draw the ink the build holds: a stroke across the first slide changes the
/// first tile's picture and no other part of the window.
#[test]
fn the_sorter_draws_the_ink_the_build_holds() {
    let (mut h, _, slide) = drawing("rules-e-sorter-ink");
    let sorter = |h: &mut Harness<'static, Framed>| {
        h.state_mut().viewer.set_view(View::Sorter);
        quiet(h);
        h.render().expect("the frame renders")
    };
    let bare = sorter(&mut h);
    h.state_mut().viewer.set_view(View::Normal);
    support::settle(&mut h, |s| &s.viewer);
    run(&mut h, Command::Product(ViewerCommand::Draw));
    drag(&mut h, &line(slide, 0.1, 0.9, 0.5));
    until(&mut h, |v| traces(v) == [1]);
    support::settle(&mut h, |s| &s.viewer);
    let inked = sorter(&mut h);
    // The first tile stands in the top left of the workspace; the stroke is a thin line, much
    // lighter than a pixel high at this size, so every pixel that changed is counted.
    let (tile, rest) = (
        Rect::from_min_size(pos2(8.0, 110.0), vec2(250.0, 140.0)),
        Rect::from_min_size(pos2(262.0, 110.0), vec2(900.0, 140.0)),
    );
    let changed = |area: Rect| {
        let mut n = 0;
        for y in area.top() as u32..area.bottom() as u32 {
            for x in area.left() as u32..area.right() as u32 {
                if bare.get_pixel(x, y) != inked.get_pixel(x, y) {
                    n += 1;
                }
            }
        }
        n
    };
    assert!(
        changed(tile) > 20,
        "the first tile draws the stroke: {} pixels changed",
        changed(tile)
    );
    assert_eq!(changed(rest), 0, "no other tile changed");
}

/// The reading view draws the ink the build holds.
#[test]
fn the_reading_view_draws_the_ink_the_build_holds() {
    let (mut h, _, slide) = drawing("rules-e-reading-ink");
    let whole = Rect::from_min_size(pos2(0.0, 0.0), vec2(WINDOW.0, WINDOW.1));
    let reading = |h: &mut Harness<'static, Framed>| {
        h.state_mut().viewer.set_view(View::Reading);
        support::settle(h, |s| &s.viewer);
        red_in(h, whole)
    };
    let bare = reading(&mut h);
    h.state_mut().viewer.set_view(View::Normal);
    support::settle(&mut h, |s| &s.viewer);
    run(&mut h, Command::Product(ViewerCommand::Draw));
    drag(&mut h, &line(slide, 0.1, 0.9, 0.5));
    until(&mut h, |v| traces(v) == [1]);
    support::settle(&mut h, |s| &s.viewer);
    let inked = reading(&mut h);
    assert!(
        inked > bare + 200,
        "the reading view draws the stroke: {bare} then {inked}"
    );
}
