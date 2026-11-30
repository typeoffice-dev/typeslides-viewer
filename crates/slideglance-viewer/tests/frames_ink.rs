//! Ink kept, picked and changed, and the show's two toolbars (viewer.md 「잉크 저장」,
//! 「잉크 편집」, 「펜 보조 기능」, 「쇼 도구 막대와 잉크 도구 막대」), driven through the window as a
//! person drives it; the frames are kept as snapshots under `tests/snapshots/`
//! (`UPDATE_SNAPSHOTS=1` writes them again):
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 슬라이드 쇼 · 두 도구 막대」 | `ink_two_bars` |
//! | 「뷰어 · 슬라이드 쇼 · 막대 메뉴」 | `ink_bar_menu` |
//! | 「뷰어 · 슬라이드 쇼 · 색과 굵기」 | `ink_picker` |
//! | 「뷰어 · 슬라이드 쇼 · 잉크 유지」 | `ink_keep_prompt` |
//! | 「뷰어 · 슬라이드 쇼 · 자」 | `show_ruler` |
//! | 「뷰어 · 슬라이드 쇼 · 막대를 닫은 기타 옵션」 | `ink_closed_more` |
//! | 「뷰어 · 슬라이드 쇼 · 도구 막대 다시 열기」 | `ink_reopen` |
//! | 「뷰어 · 슬라이드 쇼 · 잉크 도구 막대 가로」 | `ink_bar_horizontal` |
//! | 「뷰어 · 슬라이드 쇼 · 접은 막대」 | `ink_folded` |
//! | 「뷰어 · 슬라이드 쇼 · 올가미 선택」 | `ink_lasso` |
//! | 「뷰어 · 슬라이드 쇼 · 잉크 선택」 | `ink_select` |
//! | 「뷰어 · 슬라이드 쇼 · 도형 인식」 | `ink_shape` |
//! | 「뷰어 · 슬라이드 쇼 · 직선」 | `ink_straight` |
//! | 「뷰어 · 슬라이드 쇼 · 글자 형광펜」 | `ink_text_highlight` |
//! | 「뷰어 · 슬라이드 쇼 · 펜 메뉴의 잉크 도구」 | `ink_pen_menu` |
//! | 「뷰어 · 슬라이드 쇼 · 잉크 재생」 | `ink_replay` |
//! | 「뷰어 · 여러 잉크 선택」 | `ink_multi_pick` |
//! | 「뷰어 · 잉크 메뉴」 | `ink_menu_normal` |
//! | 「뷰어 · 부분 지우개」 | `ink_part_eraser` |
//!
//! The presentation is the canvas's test deck exported as a PPTX file, which the viewer imports,
//! so the ink it keeps is written into that file.

#[path = "../../typecore-look/tests/common/pseudo.rs"]
mod pseudo;
mod support;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, Role, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use slideglance_panels::keys::VIEWER_SLIDES_SHOWN;
use slideglance_viewer::AppCore;
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::ViewerCommand;
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::hosts::HostsCore;
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::settings::Edge;
use slideglance_viewer::{View, Viewer, resources};
use support::{Framed, framed, scratch, viewer_in};
use typecore_l10n::{Args, Language, Localizer};
use typecore_look::tokens::window::WINDOW_BUTTONS_WIDTH;

/// The reference display the show frames draw, with the margin kittest leaves.
const WINDOW: (f32, f32) = (2576.0, 1456.0);

/// A viewer showing the test deck's PPTX file, written into `name`'s scratch folder.
fn opened(name: &str) -> (Viewer, PathBuf) {
    let dir = scratch(name);
    let file = support::frame_pptx_in(&dir, "분기 보고.pptx");
    let mut v = viewer_in(&dir);
    v.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    v.open_path(&file);
    support::opened(&mut v);
    (v, file)
}

/// How many ink parts the presentation's first slide holds.
fn parts(v: &Viewer) -> usize {
    v.presentation()
        .map_or(0, |d| slideglance_render::slide_inks(d, 0).len())
}

/// The traces of the presentation's first slide, part by part.
fn traces(v: &Viewer) -> Vec<usize> {
    v.presentation().map_or_else(Vec::new, |d| {
        slideglance_render::slide_inks(d, 0)
            .iter()
            .map(|p| p.traces.len())
            .collect()
    })
}

/// Steps the window until `done`, the session's thread answering.
fn until(h: &mut Harness<'static, Framed>, done: impl Fn(&Viewer) -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !done(&h.state().viewer) {
        let v = &h.state().viewer;
        assert!(
            Instant::now() < end,
            "the session never answered: view {:?}, parts {:?}, bar {:?}",
            v.view(),
            traces(v),
            v.bar().map(|b| format!("{b:?}"))
        );
        std::thread::sleep(Duration::from_millis(5));
        // The app runs the viewer's logic beside its frames: the session's answers come there.
        let ctx = h.ctx.clone();
        h.state_mut().viewer.logic(&ctx);
        h.step();
    }
    h.run();
}

fn run(h: &mut Harness<'static, Framed>, command: Command) {
    let ctx = h.ctx.clone();
    assert!(h.state_mut().viewer.run(&ctx, command), "{command:?}");
    h.run();
}

fn button(pos: Pos2, pressed: bool, modifiers: Modifiers) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers,
    }
}

/// A drag through `points`, a press, moves and a release in frames.
fn drag(h: &mut Harness<'static, Framed>, points: &[Pos2]) {
    h.event(Event::PointerMoved(points[0]));
    h.run();
    h.event(button(points[0], true, Modifiers::NONE));
    h.run();
    for p in &points[1..] {
        h.event(Event::PointerMoved(*p));
        h.step();
    }
    let last = points[points.len() - 1];
    h.event(button(last, false, Modifiers::NONE));
    h.run();
}

fn press(h: &mut Harness<'static, Framed>, at: Pos2, modifiers: Modifiers) {
    h.event(Event::PointerMoved(at));
    h.run();
    h.event(Event::ModifiersChanged(modifiers));
    h.event(button(at, true, modifiers));
    h.step();
    h.event(button(at, false, modifiers));
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run();
}

/// The show at its first slide, its slide drawn.
fn show(h: &mut Harness<'static, Framed>) {
    h.state_mut().viewer.go_to(0);
    h.state_mut().viewer.set_view(View::Show);
    support::settle(h, |s| &s.viewer);
}

/// The pointer moved over the show, which shows the bars that hide.
fn stir(h: &mut Harness<'static, Framed>) {
    for at in [pos2(640.0, 380.0), pos2(642.0, 382.0)] {
        h.event(Event::PointerMoved(at));
        h.run();
    }
}

/// The slide on the screen in the normal view, as the screen reader finds it.
fn slide_rect(h: &Harness<'static, Framed>) -> Rect {
    let name = Localizer::new(Language::Korean, &resources())
        .text_with(VIEWER_SLIDES_SHOWN, &Args::new().number("number", 1.0))
        .as_str()
        .to_owned();
    h.get_by_label(&name).rect()
}

/// The show's slide on a 16:9 window of [`WINDOW`]: fitted and centred.
fn show_slide() -> Rect {
    let (w, h) = (
        WINDOW.0 - 2.0 * support::KITTEST_MARGIN,
        WINDOW.1 - 2.0 * support::KITTEST_MARGIN,
    );
    let height = (w * 9.0 / 16.0).min(h);
    let width = height * 16.0 / 9.0;
    Rect::from_center_size(pos2(WINDOW.0 / 2.0, WINDOW.1 / 2.0), vec2(width, height))
}

/// A point of the show's slide, by its share of the slide's width and height.
fn on_show(x: f32, y: f32) -> Pos2 {
    let s = show_slide();
    s.min + vec2(x * s.width(), y * s.height())
}

/// Draws a pen stroke across the show's slide from `(x0, y)` to `(x1, y)` (shares of the slide).
fn pen_line(h: &mut Harness<'static, Framed>, x0: f32, x1: f32, y: f32) {
    let points: Vec<Pos2> = (0..=6)
        .map(|i| on_show(x0 + (x1 - x0) * i as f32 / 6.0, y + 0.002 * (i % 2) as f32))
        .collect();
    drag(h, &points);
}

/// Keeps the show's ink: ends the show and answers 「예」.
fn keep(h: &mut Harness<'static, Framed>) {
    run(h, Command::Product(ViewerCommand::EndShow));
    h.get_by_label("예").click();
    h.run();
}

#[test]
fn the_show_s_ink_is_kept_in_the_file_and_its_prompt_drops_it_on_no() {
    let (v, file) = opened("ink-keep");
    let before = std::fs::read(&file).unwrap();
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    pen_line(&mut h, 0.2, 0.6, 0.5);
    run(&mut h, Command::Product(ViewerCommand::Highlighter));
    pen_line(&mut h, 0.2, 0.6, 0.7);
    run(&mut h, Command::Product(ViewerCommand::EndShow));
    assert!(
        h.query_by_role_and_label(Role::Dialog, "잉크 주석을 유지하시겠습니까?")
            .is_some()
    );
    h.get_by_label("예").click();
    h.run();
    until(&mut h, |v| parts(v) == 2);
    assert_eq!(h.state().viewer.view(), View::Normal);
    assert_ne!(
        std::fs::read(&file).unwrap(),
        before,
        "written into the file"
    );
    // A show ended on 「아니요」 keeps nothing.
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    pen_line(&mut h, 0.2, 0.6, 0.3);
    run(&mut h, Command::Product(ViewerCommand::EndShow));
    h.get_by_label("아니요").click();
    h.run();
    assert_eq!(h.state().viewer.view(), View::Normal);
    assert_eq!(parts(&h.state().viewer), 2);
}

/// The y of the first and the last point of the first trace of the presentation's first slide,
/// in EMU, and how far the points' y spread.
fn first_trace_spread(v: &Viewer) -> (f64, f64, f64) {
    let inks = slideglance_render::slide_inks(v.presentation().unwrap(), 0);
    let ys: Vec<f64> = inks[0].traces[0].points.iter().map(|p| p.y).collect();
    let (min, max) = ys
        .iter()
        .fold((f64::MAX, f64::MIN), |(lo, hi), y| (lo.min(*y), hi.max(*y)));
    (ys[0], ys[ys.len() - 1], max - min)
}

/// How many pixels of the frame the pen's red covers, within the show's slide.
fn red_pixels(h: &mut Harness<'static, Framed>) -> usize {
    red_in(h, show_slide())
}

/// How many pixels of the frame the pen's red covers within `s`.
fn red_in(h: &mut Harness<'static, Framed>, s: Rect) -> usize {
    let image = h.render().expect("the frame renders");
    let mut n = 0;
    for y in (s.top() as u32)..(s.bottom() as u32) {
        for x in (s.left() as u32)..(s.right() as u32) {
            let [r, g, b, _] = image.get_pixel(x, y).0;
            if r > 150 && g < 90 && b < 90 {
                n += 1;
            }
        }
    }
    n
}

/// 「잉크 재생」 takes the slide's saved ink off the screen and draws it again stroke by stroke,
/// the strokes in the order they were drawn at; a press while it runs ends it, with the ink all
/// there, and the press steps nothing.
#[test]
fn the_saved_ink_is_replayed_stroke_by_stroke_and_a_press_ends_it() {
    let (v, _) = opened("ink-replay");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    pen_line(&mut h, 0.2, 0.5, 0.3);
    pen_line(&mut h, 0.2, 0.5, 0.6);
    keep(&mut h);
    until(&mut h, |v| parts(v) == 1);
    // In the show again, the saved ink is on the slide; the replay takes it off and brings
    // the strokes back as they are drawn.
    show(&mut h);
    support::settle(&mut h, |s| &s.viewer);
    let whole = red_pixels(&mut h);
    assert!(whole > 500, "the saved ink is drawn: {whole}");
    // The replay asks a frame after frame, so the frames are stepped, not run to rest.
    let ctx = h.ctx.clone();
    assert!(
        h.state_mut()
            .viewer
            .run(&ctx, Command::Product(ViewerCommand::InkReplay))
    );
    h.step();
    let start = red_pixels(&mut h);
    assert!(
        start < whole / 10,
        "a replay begins on the bare slide: {start} of {whole}"
    );
    // Part of the way through, some of the ink is there.
    for _ in 0..2 {
        h.step();
    }
    let part = red_pixels(&mut h);
    assert!(start < part && part < whole * 2, "{start} < {part}");
    // A press ends the replay with the ink whole, and does not step the show.
    let at = h.state().viewer.showing();
    h.event(Event::PointerMoved(on_show(0.8, 0.9)));
    h.step();
    h.event(button(on_show(0.8, 0.9), true, Modifiers::NONE));
    h.step();
    h.event(button(on_show(0.8, 0.9), false, Modifiers::NONE));
    h.run();
    assert_eq!(
        h.state().viewer.showing(),
        at,
        "the press ended the replay, no step"
    );
    let position = format!("{:?}", h.state().viewer.show_position());
    assert!(
        position.contains("Step { slide: 0, step: 0"),
        "the press ended the replay, no step: {position}"
    );
    let ended = red_pixels(&mut h);
    assert!(
        ended >= whole / 2 && ended <= whole * 2,
        "{ended} of {whole}"
    );
    // Left alone, the replay runs its course and the slide's own ink takes its place.
    assert!(
        h.state_mut()
            .viewer
            .run(&ctx, Command::Product(ViewerCommand::InkReplay))
    );
    for _ in 0..16 {
        h.step();
    }
    h.run();
    assert_eq!(h.state().viewer.showing(), at);
    let over = red_pixels(&mut h);
    assert_eq!(over, whole, "the slide's own ink is back");
}

/// In the normal view the replay takes the slide's ink off and draws it again too, and the slide
/// menu offers it only where the slide has ink.
#[test]
fn the_normal_view_replays_the_saved_ink_too() {
    let (v, _) = opened("ink-replay-normal");
    let mut h = framed(v, Language::Korean, WINDOW);
    let ctx = h.ctx.clone();
    assert!(
        !h.state()
            .viewer
            .enabled(Command::Product(ViewerCommand::InkReplay)),
        "a slide with no ink has nothing to replay"
    );
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    pen_line(&mut h, 0.2, 0.5, 0.3);
    keep(&mut h);
    until(&mut h, |v| parts(v) == 1);
    support::settle(&mut h, |s| &s.viewer);
    assert!(
        h.state()
            .viewer
            .enabled(Command::Product(ViewerCommand::InkReplay))
    );
    let slide = slide_rect(&h);
    let whole = red_in(&mut h, slide);
    assert!(whole > 100, "{whole}");
    assert!(
        h.state_mut()
            .viewer
            .run(&ctx, Command::Product(ViewerCommand::InkReplay))
    );
    h.step();
    let start = red_in(&mut h, slide);
    assert!(start < whole / 10, "{start} of {whole}");
    for _ in 0..10 {
        h.step();
    }
    h.run();
    let over = red_in(&mut h, slide);
    assert_eq!(over, whole, "the slide's own ink is back");
}

/// 「자」 lays a ruler on the slide; a stroke started beside its edge runs along the edge, a
/// press on its body moves it, and ⌥← · ⌥→ turn it.
#[test]
fn a_stroke_started_beside_the_ruler_runs_along_its_edge() {
    let (v, _) = opened("ink-ruler");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    run(&mut h, Command::Product(ViewerCommand::Ruler));
    assert!(
        h.state()
            .viewer
            .checked(Command::Product(ViewerCommand::Ruler))
    );
    // The ruler stands level in the middle: its upper edge is at 0.455 of the slide's height.
    // A wavering stroke begun 0.012 above it comes out straight.
    let wavering: Vec<Pos2> = (0..=6)
        .map(|i| on_show(0.3 + 0.05 * i as f32, 0.443 - 0.01 * (i % 3) as f32))
        .collect();
    drag(&mut h, &wavering);
    keep(&mut h);
    until(&mut h, |v| parts(v) == 1);
    let (_, _, spread) = first_trace_spread(&h.state().viewer);
    assert!(
        spread < 400.0,
        "the stroke is level along the edge: spread {spread} EMU"
    );
}

/// Away from the ruler's edge a stroke is drawn as it is.
#[test]
fn a_stroke_away_from_the_ruler_is_drawn_as_it_is() {
    let (v, _) = opened("ink-ruler-away");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    run(&mut h, Command::Product(ViewerCommand::Ruler));
    let wavering: Vec<Pos2> = (0..=6)
        .map(|i| on_show(0.3 + 0.05 * i as f32, 0.2 + 0.02 * (i % 3) as f32))
        .collect();
    drag(&mut h, &wavering);
    keep(&mut h);
    until(&mut h, |v| parts(v) == 1);
    let (_, _, spread) = first_trace_spread(&h.state().viewer);
    assert!(spread > 20_000.0, "spread {spread} EMU");
}

/// Keys turn the ruler by a degree or, with ⇧, to the next multiple of 15°; a press on its body
/// drags it along.
#[test]
fn keys_turn_the_ruler_and_a_press_on_its_body_moves_it() {
    let (v, _) = opened("ink-ruler-keys");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    run(&mut h, Command::Product(ViewerCommand::Ruler));
    let alt = Modifiers {
        alt: true,
        ..Modifiers::NONE
    };
    let alt_shift = Modifiers {
        alt: true,
        shift: true,
        ..Modifiers::NONE
    };
    h.key_press_modifiers(alt, Key::ArrowRight);
    h.run();
    assert!(
        h.query_by_label("1°").is_none(),
        "an angle is drawn, not a node"
    );
    assert_eq!(ruler_degrees(&h), 1.0);
    h.key_press_modifiers(alt_shift, Key::ArrowRight);
    h.run();
    assert_eq!(ruler_degrees(&h), 15.0);
    h.key_press_modifiers(alt, Key::ArrowLeft);
    h.run();
    assert_eq!(ruler_degrees(&h), 14.0);
    // The turned ruler's body takes a press: a drag from its middle moves it, no stroke made.
    let before = ruler_center(&h);
    drag(
        &mut h,
        &[on_show(0.5, 0.5), on_show(0.5, 0.65), on_show(0.5, 0.7)],
    );
    let after = ruler_center(&h);
    assert!(after.y - before.y > 0.15, "{before:?} {after:?}");
    keep_nothing(&mut h);
}

#[test]
fn ruler_snapshot() {
    let (v, _) = opened("ink-ruler-frame");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    run(&mut h, Command::Product(ViewerCommand::Ruler));
    let alt_shift = Modifiers {
        alt: true,
        shift: true,
        ..Modifiers::NONE
    };
    h.key_press_modifiers(alt_shift, Key::ArrowRight);
    h.run();
    h.key_press_modifiers(alt_shift, Key::ArrowRight);
    h.run();
    // A stroke along the turned ruler's upper edge: from the middle toward its right end.
    let along = 30.0_f32.to_radians();
    let (sin, cos) = (libm::sinf(along), libm::cosf(along));
    let (a, n) = (vec2(cos, sin), vec2(-sin, cos));
    let s = show_slide();
    let mid = s.min + vec2(s.width() / 2.0, s.height() / 2.0);
    let beside = mid + n * (-0.056 * s.height());
    drag(
        &mut h,
        &[
            beside + a * (0.05 * s.height()),
            beside + a * (0.2 * s.height()) + n * (-0.004 * s.height()),
            beside + a * (0.35 * s.height()),
        ],
    );
    stir(&mut h);
    support::board::hold(
        &mut h,
        "뷰어 · 슬라이드 쇼 · 자",
        &support::board::Options::new(),
    );
    h.snapshot("show_ruler");
}

/// The ruler's node, a slider named 「자」 (the ink tools bar's button has the name too).
fn ruler_node<'a>(h: &'a Harness<'static, Framed>) -> egui_kittest::Node<'a> {
    h.query_all_by_role_and_label(Role::Slider, "자")
        .next()
        .expect("the ruler's node")
}

/// The ruler's node: its value is the angle the screen reader reads.
fn ruler_degrees(h: &Harness<'static, Framed>) -> f64 {
    ruler_node(h)
        .accesskit_node()
        .numeric_value()
        .unwrap_or(f64::NAN)
}

/// Where the ruler stands, in slide heights, as the node's place on the slide gives it.
fn ruler_center(h: &Harness<'static, Framed>) -> Pos2 {
    let s = show_slide();
    let c = ruler_node(h).rect().center();
    pos2((c.x - s.min.x) / s.height(), (c.y - s.min.y) / s.height())
}

/// Ends the show with no ink to keep: no prompt comes.
fn keep_nothing(h: &mut Harness<'static, Framed>) {
    run(h, Command::Product(ViewerCommand::EndShow));
    assert!(h.query_by_label("잉크 주석을 유지하시겠습니까?").is_none());
    assert_eq!(h.state().viewer.view(), View::Normal);
}

/// Copying picked ink puts a line on the platform's clipboard, so that its paste event comes.
#[test]
fn copying_picked_ink_puts_a_line_on_the_platform_s_clipboard() {
    let (v, _) = opened("ink-copy-line");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    pen_line(&mut h, 0.3, 0.4, 0.3);
    run(&mut h, Command::Product(ViewerCommand::InkSelect));
    let ring = [
        on_show(0.25, 0.25),
        on_show(0.45, 0.25),
        on_show(0.45, 0.35),
        on_show(0.25, 0.35),
        on_show(0.25, 0.26),
    ];
    drag(&mut h, &ring);
    h.event(Event::Copy);
    h.step();
    let copied = h
        .output()
        .platform_output
        .commands
        .iter()
        .find_map(|c| match c {
            egui::OutputCommand::CopyText(t) => Some(t.clone()),
            _ => None,
        });
    assert_eq!(copied.as_deref(), Some("SlideGlance ink: 1 strokes"));
}

/// A bar docked on another edge is as big as its buttons: the frame behind them never keeps
/// the size it had on the edge before.
#[test]
fn the_ink_bar_docked_on_the_top_and_back_on_the_left_is_as_big_as_its_buttons() {
    let (v, _) = opened("ink-bar-edges");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    stir(&mut h);
    let dock = |h: &mut Harness<'static, Framed>, row: &str| {
        h.query_all_by_label("막대 메뉴").next().unwrap().click();
        h.run();
        h.get_by_label(row).click();
        h.run();
        stir(h);
        h.run();
    };
    dock(&mut h, "위쪽에 두기");
    h.snapshot("ink_bar_top");
    dock(&mut h, "왼쪽에 두기");
    h.snapshot("ink_bar_left_again");
}

/// Return answers the keep prompt as its default 「예」 does.
#[test]
fn return_keeps_the_show_s_ink_as_the_prompt_s_default() {
    let (v, _) = opened("ink-keep-return");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    pen_line(&mut h, 0.2, 0.6, 0.5);
    run(&mut h, Command::Product(ViewerCommand::EndShow));
    assert!(
        h.query_by_role_and_label(Role::Dialog, "잉크 주석을 유지하시겠습니까?")
            .is_some()
    );
    h.key_press(Key::Enter);
    h.run();
    until(&mut h, |v| parts(v) == 1);
    assert_eq!(h.state().viewer.view(), View::Normal);
    assert!(
        h.query_by_label("잉크 주석을 유지하시겠습니까?").is_none(),
        "the prompt closed"
    );
}

#[test]
fn a_picked_stroke_is_deleted_with_backspace_in_the_normal_view_and_comes_back_on_undo() {
    let (v, _) = opened("ink-delete");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    pen_line(&mut h, 0.2, 0.6, 0.5);
    keep(&mut h);
    until(&mut h, |v| parts(v) == 1);
    support::settle(&mut h, |s| &s.viewer);
    let r = slide_rect(&h);
    press(
        &mut h,
        r.min + vec2(0.4 * r.width(), 0.5 * r.height()),
        Modifiers::NONE,
    );
    assert!(
        h.state()
            .viewer
            .enabled(Command::Product(ViewerCommand::DeleteInk)),
        "the stroke is picked"
    );
    h.key_press(Key::Backspace);
    h.run();
    until(&mut h, |v| parts(v) == 0);
    run(&mut h, Command::Product(ViewerCommand::UndoInk));
    until(&mut h, |v| parts(v) == 1);
}

#[test]
fn strokes_picked_together_move_in_one_edit() {
    let (v, _) = opened("ink-move");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    pen_line(&mut h, 0.2, 0.4, 0.4);
    pen_line(&mut h, 0.2, 0.4, 0.6);
    keep(&mut h);
    until(&mut h, |v| parts(v) == 1);
    support::settle(&mut h, |s| &s.viewer);
    let r = slide_rect(&h);
    let at = |x: f32, y: f32| r.min + vec2(x * r.width(), y * r.height());
    press(&mut h, at(0.3, 0.4), Modifiers::NONE);
    press(&mut h, at(0.3, 0.6), Modifiers::SHIFT);
    let before = h
        .state()
        .viewer
        .presentation()
        .map(|d| slideglance_render::slide_inks(d, 0));
    drag(&mut h, &[at(0.3, 0.4), at(0.35, 0.45), at(0.4, 0.5)]);
    until(&mut h, |v| {
        v.presentation()
            .map(|d| slideglance_render::slide_inks(d, 0))
            != before
    });
    let after = slideglance_render::slide_inks(h.state().viewer.presentation().unwrap(), 0);
    let first = |p: &slideglance_render::PlacedInk, t: usize| p.traces[t].points[0].x;
    let was = before.unwrap();
    assert!(
        first(&after[0], 0) > first(&was[0], 0),
        "the first stroke moved right"
    );
    assert!(
        first(&after[0], 1) > first(&was[0], 1),
        "and the second with it"
    );
    // One edit: one undo puts both back.
    run(&mut h, Command::Product(ViewerCommand::UndoInk));
    until(&mut h, |v| {
        v.presentation().is_some_and(|d| {
            slideglance_render::slide_inks(d, 0)[0].traces[0].points[0].x == first(&was[0], 0)
        })
    });
}

#[test]
fn a_lasso_picks_the_strokes_it_holds_and_delete_takes_them_out() {
    let (v, _) = opened("ink-lasso");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    pen_line(&mut h, 0.3, 0.4, 0.3);
    pen_line(&mut h, 0.6, 0.7, 0.7);
    run(&mut h, Command::Product(ViewerCommand::InkSelect));
    let ring = [
        on_show(0.25, 0.25),
        on_show(0.45, 0.25),
        on_show(0.45, 0.35),
        on_show(0.25, 0.35),
        on_show(0.25, 0.26),
    ];
    drag(&mut h, &ring);
    h.key_press(Key::Delete);
    h.run();
    keep(&mut h);
    until(&mut h, |v| parts(v) == 1);
    assert_eq!(
        traces(&h.state().viewer),
        vec![1],
        "only the stroke outside the lasso is kept"
    );
}

#[test]
fn shape_recognition_makes_a_rough_box_a_rectangle_and_undo_takes_strokes_back() {
    let (v, _) = opened("ink-shape");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    run(&mut h, Command::Product(ViewerCommand::ShapeRecognition));
    let corners = [
        (0.3, 0.3),
        (0.6, 0.31),
        (0.59, 0.6),
        (0.31, 0.59),
        (0.305, 0.31),
    ];
    let mut points = Vec::new();
    for w in corners.windows(2) {
        for i in 0..8 {
            let t = i as f32 / 8.0;
            points.push(on_show(
                w[0].0 + (w[1].0 - w[0].0) * t,
                w[0].1 + (w[1].1 - w[0].1) * t,
            ));
        }
    }
    drag(&mut h, &points);
    // A second stroke, undone in the show and redone.
    pen_line(&mut h, 0.2, 0.4, 0.8);
    run(&mut h, Command::Product(ViewerCommand::UndoInk));
    run(&mut h, Command::Product(ViewerCommand::RedoInk));
    run(&mut h, Command::Product(ViewerCommand::UndoInk));
    keep(&mut h);
    until(&mut h, |v| parts(v) == 1);
    let inks = slideglance_render::slide_inks(h.state().viewer.presentation().unwrap(), 0);
    assert_eq!(inks[0].traces.len(), 1, "the undone stroke is not kept");
    let points = &inks[0].traces[0].points;
    assert_eq!(points.len(), 5, "a rectangle's corners, closed");
    assert_eq!(points[0].y, points[1].y);
    assert_eq!(points[1].x, points[2].x);
}

/// A drag whose moves after the press all come in one frame, as they do on a slow frame.
fn drag_in_one_frame(h: &mut Harness<'static, Framed>, points: &[Pos2]) {
    h.event(Event::PointerMoved(points[0]));
    h.run();
    h.event(button(points[0], true, Modifiers::NONE));
    h.run();
    // The harness gives each queued event a frame of its own: these go into one frame's input.
    for p in &points[1..] {
        h.input_mut().events.push(Event::PointerMoved(*p));
    }
    h.step();
    h.event(button(points[points.len() - 1], false, Modifiers::NONE));
    h.run();
}

#[test]
fn every_pointer_move_of_a_frame_reaches_the_stroke() {
    let (v, _) = opened("ink-moves-in-a-frame");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    let points: Vec<Pos2> = [
        (0.2, 0.3),
        (0.25, 0.35),
        (0.3, 0.3),
        (0.35, 0.35),
        (0.4, 0.3),
        (0.45, 0.35),
        (0.5, 0.3),
    ]
    .iter()
    .map(|(x, y)| on_show(*x, *y))
    .collect();
    drag_in_one_frame(&mut h, &points);
    keep(&mut h);
    until(&mut h, |v| parts(v) == 1);
    let inks = slideglance_render::slide_inks(h.state().viewer.presentation().unwrap(), 0);
    let kept = inks[0].traces[0].points.len();
    assert!(
        kept >= points.len() - 1,
        "the six moves of one frame and the press are in the stroke: {kept} points"
    );
}

#[test]
fn the_corners_of_a_rough_box_drawn_within_one_frame_make_it_a_rectangle() {
    let (v, _) = opened("ink-corners-in-a-frame");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    run(&mut h, Command::Product(ViewerCommand::ShapeRecognition));
    // The rough box of the shape test, its thirty-three samples all in one frame.
    let corners = [
        (0.3, 0.3),
        (0.6, 0.31),
        (0.59, 0.6),
        (0.31, 0.59),
        (0.305, 0.31),
    ];
    let mut samples = Vec::new();
    for w in corners.windows(2) {
        for i in 0..8 {
            let t = i as f32 / 8.0;
            samples.push(on_show(
                w[0].0 + (w[1].0 - w[0].0) * t,
                w[0].1 + (w[1].1 - w[0].1) * t,
            ));
        }
    }
    samples.push(on_show(corners[4].0, corners[4].1));
    let corners = samples;
    drag_in_one_frame(&mut h, &corners);
    keep(&mut h);
    until(&mut h, |v| parts(v) == 1);
    let inks = slideglance_render::slide_inks(h.state().viewer.presentation().unwrap(), 0);
    let points = &inks[0].traces[0].points;
    assert_eq!(points.len(), 5, "a rectangle's corners, closed");
    assert_eq!(points[0].y, points[1].y);
    assert_eq!(points[1].x, points[2].x);
}

#[test]
fn the_ink_bar_folds_moves_closes_and_opens_again() {
    let (v, _) = opened("ink-bars");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    stir(&mut h);
    assert!(
        h.query_by_label("형광펜").is_some(),
        "the ink bar shows its tools"
    );
    let grips = h.query_all_by_label("막대 메뉴").count();
    assert_eq!(grips, 2, "each bar has its grip");
    h.query_all_by_label("막대 메뉴").next().unwrap().click();
    h.run();
    h.get_by_label("오른쪽에 두기").click();
    h.run();
    assert_eq!(h.state().viewer.settings().show_bars.ink.edge, Edge::Right);
    h.query_all_by_label("막대 메뉴").next().unwrap().click();
    h.run();
    h.get_by_label("접기").click();
    h.run();
    assert!(h.query_by_label("형광펜").is_none(), "folded to its grip");
    assert!(h.state().viewer.settings().show_bars.ink.folded);
    h.query_all_by_label("막대 메뉴").next().unwrap().click();
    h.run();
    assert!(h.query_by_label("형광펜").is_some(), "unfolded");
    h.query_all_by_label("막대 메뉴").next().unwrap().click();
    h.run();
    h.get_by_label("닫기").click();
    h.run();
    assert!(
        !h.state()
            .viewer
            .checked(Command::Product(ViewerCommand::InkBar))
    );
    assert!(h.query_by_label("형광펜").is_none());
    // ⇧⌘I, as the platform the context reads gives ⌘.
    let mac = h.ctx.os() == egui::os::OperatingSystem::Mac;
    let chord = Modifiers {
        alt: false,
        shift: true,
        ctrl: !mac,
        mac_cmd: mac,
        command: true,
    };
    h.key_press_modifiers(chord, Key::I);
    h.run();
    assert!(
        h.state()
            .viewer
            .checked(Command::Product(ViewerCommand::InkBar)),
        "⇧⌘I opens it again"
    );
}

/// The row of a menu named `name`: the bar of that name is a toolbar with the same name.
fn row<'h>(h: &'h Harness<'static, Framed>, name: &'h str) -> egui_kittest::Node<'h> {
    h.query_all_by_label(name)
        .find(|n| n.accesskit_node().role() != Role::Toolbar)
        .unwrap_or_else(|| panic!("no menu row named {name}"))
}

/// 「기타 슬라이드 쇼 옵션」 lists the two bars, checked while they are open, and a row closes or
/// opens its bar.
#[test]
fn the_more_options_menu_closes_and_opens_the_bars() {
    let (v, _) = opened("ink-more-bars");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    stir(&mut h);
    assert!(
        h.state()
            .viewer
            .checked(Command::Product(ViewerCommand::InkBar))
    );
    assert!(
        h.state()
            .viewer
            .checked(Command::Product(ViewerCommand::ToolsBar))
    );
    h.get_by_label("기타 슬라이드 쇼 옵션").click();
    h.run();
    row(&h, "잉크 도구 막대").click();
    h.run();
    assert!(
        !h.state()
            .viewer
            .checked(Command::Product(ViewerCommand::InkBar)),
        "closed by its row"
    );
    stir(&mut h);
    h.get_by_label("기타 슬라이드 쇼 옵션").click();
    h.run();
    row(&h, "잉크 도구 막대").click();
    h.run();
    assert!(
        h.state()
            .viewer
            .checked(Command::Product(ViewerCommand::InkBar)),
        "opened again by its row"
    );
    stir(&mut h);
    h.get_by_label("기타 슬라이드 쇼 옵션").click();
    h.run();
    row(&h, "쇼 도구 막대").click();
    h.run();
    assert!(
        !h.state()
            .viewer
            .checked(Command::Product(ViewerCommand::ToolsBar)),
        "closed by its row"
    );
}

/// A secondary press on the show at `at`.
fn secondary_press(h: &mut Harness<'static, Framed>, at: Pos2) {
    h.event(Event::PointerMoved(at));
    h.run();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.run();
    }
}

/// With the show tools bar closed, a secondary click on the show opens 「기타 슬라이드 쇼
/// 옵션」 at the pointer, and a row of it runs; with the bar open the click opens nothing.
#[test]
fn a_secondary_click_opens_the_more_options_menu_while_the_show_tools_bar_is_closed() {
    let (v, _) = opened("ink-more-secondary");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    stir(&mut h);
    secondary_press(&mut h, on_show(0.5, 0.5));
    assert!(
        h.query_by_label("검은 화면").is_none(),
        "the bar is open: its button holds the menu"
    );
    run(&mut h, Command::Product(ViewerCommand::ToolsBar));
    assert!(
        !h.state()
            .viewer
            .checked(Command::Product(ViewerCommand::ToolsBar))
    );
    secondary_press(&mut h, on_show(0.5, 0.5));
    h.get_by_label("검은 화면");
    h.get_by_label("쇼 도구 막대");
    let black = h.get_by_label("검은 화면").rect();
    assert!(
        black.contains(on_show(0.5, 0.5) + vec2(20.0, 20.0)),
        "the menu stands at the pointer: {black:?}"
    );
    h.get_by_label("쇼 도구 막대").click();
    h.run();
    assert!(
        h.state()
            .viewer
            .checked(Command::Product(ViewerCommand::ToolsBar)),
        "a row of the menu opens the bar again"
    );
    assert!(
        h.query_by_label("검은 화면").is_none(),
        "the menu closed with its row"
    );
}

#[test]
fn the_picker_gives_the_pen_its_colour_and_keeps_it_in_the_settings() {
    let (v, _) = opened("ink-picker");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    stir(&mut h);
    h.get_by_label("색과 굵기").click();
    h.run();
    h.get_by_label("파랑").click();
    h.run();
    assert!(
        h.state()
            .viewer
            .checked(Command::Product(ViewerCommand::Pen)),
        "a colour picked draws with the pen"
    );
    assert_eq!(
        h.state().viewer.settings().pen_colour,
        slideglance_viewer::settings::InkColour::Blue
    );
}

#[test]
fn the_bars_the_picker_and_the_bar_menu_fit_in_every_language() {
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(WINDOW.0, WINDOW.1));
    pseudo::every_language(|language| {
        let (v, _) = opened(&format!("ink-fits-{language:?}"));
        let mut h = framed(v, language, WINDOW);
        show(&mut h);
        stir(&mut h);
        pseudo::assert_fits(h.output(), screen, &format!("two bars, {language:?}"));
        let text = |key| {
            Localizer::new(language, &resources())
                .text(key)
                .as_str()
                .to_owned()
        };
        h.query_all_by_label(&text(slideglance_panels::keys::VIEWER_SHOW_BAR_GRIP))
            .next()
            .expect("the ink bar's grip")
            .click();
        h.run();
        pseudo::assert_fits(h.output(), screen, &format!("bar menu, {language:?}"));
        h.key_press(Key::Escape);
        h.run();
        stir(&mut h);
        h.get_by_label(&text(slideglance_panels::keys::VIEWER_SHOW_COLOR_WIDTH))
            .click();
        h.run();
        pseudo::assert_fits(h.output(), screen, &format!("picker, {language:?}"));
    });
}

#[test]
fn two_bars_snapshot() {
    let (v, _) = opened("ink-two-bars");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    pen_line(&mut h, 0.2, 0.6, 0.5);
    stir(&mut h);
    support::board::hold(
        &mut h,
        "뷰어 · 슬라이드 쇼 · 두 도구 막대",
        &support::board::Options::new(),
    );
    h.snapshot("ink_two_bars");
}

#[test]
fn bar_menu_snapshot() {
    let (v, _) = opened("ink-bar-menu");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    stir(&mut h);
    h.query_all_by_label("막대 메뉴").next().unwrap().click();
    h.run();
    support::board::hold(
        &mut h,
        "뷰어 · 슬라이드 쇼 · 막대 메뉴",
        &support::board::Options::new(),
    );
    h.snapshot("ink_bar_menu");
}

#[test]
fn picker_snapshot() {
    let (v, _) = opened("ink-picker-frame");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    stir(&mut h);
    h.get_by_label("색과 굵기").click();
    h.run();
    support::board::hold(
        &mut h,
        "뷰어 · 슬라이드 쇼 · 색과 굵기",
        &support::board::Options::new(),
    );
    h.snapshot("ink_picker");
}

#[test]
fn keep_prompt_snapshot() {
    let (v, _) = opened("ink-keep-frame");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    pen_line(&mut h, 0.2, 0.6, 0.5);
    run(&mut h, Command::Product(ViewerCommand::EndShow));
    support::assert_dialog_body(
        &h,
        "잉크 주석을 유지하시겠습니까?",
        "「예」는 쇼에서 그린 잉크를 프레젠테이션에 저장하고, 「아니요」는 버립니다.",
        &["아니요", "예"],
    );
    support::board::hold(
        &mut h,
        "뷰어 · 슬라이드 쇼 · 잉크 유지",
        &support::board::Options::new(),
    );
    h.snapshot("ink_keep_prompt");
}

/// A frame of the show with the ink bar: holds the screen to `frame` and keeps the picture as
/// the snapshot `name`.
fn frame_of(h: &mut Harness<'static, Framed>, frame: &str, name: &str) {
    support::board::hold(h, frame, &support::board::Options::new());
    h.snapshot(name);
}

#[test]
fn closed_bar_more_options_snapshot() {
    let (v, _) = opened("ink-frame-closed-more");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    stir(&mut h);
    run(&mut h, Command::Product(ViewerCommand::ToolsBar));
    // The frame's pointer: its menu opens at the pointer, in the frame's own place.
    secondary_press(&mut h, pos2(1100.0 + 8.0, 560.0 + 8.0));
    h.get_by_label("쇼 도구 막대");
    frame_of(
        &mut h,
        "뷰어 · 슬라이드 쇼 · 막대를 닫은 기타 옵션",
        "ink_closed_more",
    );
}

#[test]
fn reopen_the_bars_snapshot() {
    let (v, _) = opened("ink-frame-reopen");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    stir(&mut h);
    run(&mut h, Command::Product(ViewerCommand::InkBar));
    stir(&mut h);
    h.get_by_label("기타 슬라이드 쇼 옵션").click();
    h.run();
    h.get_by_label("잉크 도구 막대");
    frame_of(
        &mut h,
        "뷰어 · 슬라이드 쇼 · 도구 막대 다시 열기",
        "ink_reopen",
    );
}

#[test]
fn ink_bar_on_the_top_with_the_highlighter_snapshot() {
    let (v, _) = opened("ink-frame-horizontal");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Highlighter));
    stir(&mut h);
    h.query_all_by_label("막대 메뉴").next().unwrap().click();
    h.run();
    h.get_by_label("위쪽에 두기").click();
    h.run();
    stir(&mut h);
    frame_of(
        &mut h,
        "뷰어 · 슬라이드 쇼 · 잉크 도구 막대 가로",
        "ink_bar_horizontal",
    );
}

#[test]
fn both_bars_folded_snapshot() {
    let (v, _) = opened("ink-frame-folded");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    pen_line(&mut h, 0.2, 0.6, 0.5);
    stir(&mut h);
    // The ink bar's grip, then the show tools bar's (the bar folded leaves its grip first).
    for last in [false, true] {
        let grips: Vec<Pos2> = h
            .query_all_by_label("막대 메뉴")
            .map(|n| n.rect().center())
            .collect();
        let at = if last {
            grips[grips.len() - 1]
        } else {
            grips[0]
        };
        press(&mut h, at, Modifiers::NONE);
        h.get_by_label("접기").click();
        h.run();
        stir(&mut h);
    }
    assert!(h.state().viewer.settings().show_bars.ink.folded);
    frame_of(&mut h, "뷰어 · 슬라이드 쇼 · 접은 막대", "ink_folded");
}

/// A point of the window as shares of the show's slide.
fn show_share(at: Pos2) -> (f32, f32) {
    let s = show_slide();
    ((at.x - s.min.x) / s.width(), (at.y - s.min.y) / s.height())
}

#[test]
fn lasso_selection_snapshot() {
    let (v, _) = opened("ink-frame-lasso");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    // The frame's menu stands where the pointer was, under the picked strokes.
    let at = pos2(1440.0 + 8.0, 900.0 + 8.0);
    let (x, y) = show_share(at);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    pen_line(&mut h, x - 0.06, x + 0.06, y);
    run(&mut h, Command::Product(ViewerCommand::InkSelect));
    drag(
        &mut h,
        &[
            on_show(x - 0.1, y - 0.1),
            on_show(x + 0.1, y - 0.1),
            on_show(x + 0.1, y + 0.1),
            on_show(x - 0.1, y + 0.1),
            on_show(x - 0.1, y - 0.09),
        ],
    );
    secondary_press(&mut h, at);
    frame_of(&mut h, "뷰어 · 슬라이드 쇼 · 올가미 선택", "ink_lasso");
}

#[test]
fn ink_selection_snapshot() {
    let (v, _) = opened("ink-frame-select");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    let at = pos2(1240.0 + 8.0, 900.0 + 8.0);
    let (x, y) = show_share(at);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    pen_line(&mut h, x - 0.06, x + 0.06, y);
    run(&mut h, Command::Product(ViewerCommand::InkSelect));
    press(&mut h, at, Modifiers::NONE);
    secondary_press(&mut h, at);
    frame_of(&mut h, "뷰어 · 슬라이드 쇼 · 잉크 선택", "ink_select");
}

#[test]
fn shape_recognition_snapshot() {
    let (v, _) = opened("ink-frame-shape");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    run(&mut h, Command::Product(ViewerCommand::ShapeRecognition));
    let rough: Vec<Pos2> = (0..=30)
        .map(|i| {
            let a = i as f32 / 30.0 * std::f32::consts::TAU;
            let r = 1.0 + 0.04 * libm::sinf(a * 3.0);
            on_show(0.5 + 0.1 * r * libm::cosf(a), 0.5 + 0.2 * r * libm::sinf(a))
        })
        .collect();
    drag(&mut h, &rough);
    frame_of(&mut h, "뷰어 · 슬라이드 쇼 · 도형 인식", "ink_shape");
}

#[test]
fn straight_line_snapshot() {
    let (v, _) = opened("ink-frame-straight");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    h.event(Event::PointerMoved(on_show(0.3, 0.5)));
    h.run();
    h.event(Event::ModifiersChanged(Modifiers::SHIFT));
    h.event(button(on_show(0.3, 0.5), true, Modifiers::SHIFT));
    h.step();
    for i in 1..=6 {
        h.event(Event::PointerMoved(on_show(
            0.3 + 0.05 * i as f32,
            0.5 + 0.002 * i as f32,
        )));
        h.step();
    }
    h.run();
    frame_of(&mut h, "뷰어 · 슬라이드 쇼 · 직선", "ink_straight");
}

#[test]
fn text_highlighter_snapshot() {
    let (v, _) = opened("ink-frame-text-highlight");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Highlighter));
    drag(
        &mut h,
        &[on_show(0.05, 0.07), on_show(0.15, 0.09), on_show(0.3, 0.11)],
    );
    frame_of(
        &mut h,
        "뷰어 · 슬라이드 쇼 · 글자 형광펜",
        "ink_text_highlight",
    );
}

#[test]
fn pen_menu_tools_snapshot() {
    let (v, _) = opened("ink-frame-pen-menu");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    stir(&mut h);
    h.query_all_by_role_and_label(Role::Button, "펜")
        .last()
        .expect("the show tools bar's pen")
        .click();
    h.run();
    assert!(
        h.query_all_by_label("잉크 선택").count() >= 2,
        "the pen menu is open"
    );
    frame_of(
        &mut h,
        "뷰어 · 슬라이드 쇼 · 펜 메뉴의 잉크 도구",
        "ink_pen_menu",
    );
}

#[test]
fn replay_snapshot() {
    let (v, _) = opened("ink-frame-replay");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    pen_line(&mut h, 0.2, 0.5, 0.3);
    pen_line(&mut h, 0.2, 0.5, 0.6);
    keep(&mut h);
    until(&mut h, |v| parts(v) == 1);
    show(&mut h);
    support::settle(&mut h, |s| &s.viewer);
    let ctx = h.ctx.clone();
    assert!(
        h.state_mut()
            .viewer
            .run(&ctx, Command::Product(ViewerCommand::InkReplay))
    );
    for _ in 0..4 {
        h.step();
    }
    frame_of(&mut h, "뷰어 · 슬라이드 쇼 · 잉크 재생", "ink_replay");
}

/// The normal view with the show's ink kept in the file: `strokes` lines at the shares of the
/// slide in `ys`, picked from `slide_rect`.
/// The normal view's slide on a window of the frames' size: where a stroke written by shares of
/// the slide stands there.
fn normal_slide(name: &str) -> Rect {
    let (v, _) = opened(&format!("{name}-probe"));
    let mut h = framed(v, Language::Korean, (1616.0, 1016.0));
    support::settle(&mut h, |s| &s.viewer);
    slide_rect(&h)
}

/// [`kept_ink`] with one stroke that runs through `at` of the normal view's window.
fn kept_ink_through(name: &str, at: Pos2) -> Harness<'static, Framed> {
    let r = normal_slide(name);
    let (x, y) = ((at.x - r.min.x) / r.width(), (at.y - r.min.y) / r.height());
    kept_ink_at(name, x - 0.1, x + 0.1, &[y])
}

fn kept_ink(name: &str, ys: &[f32]) -> Harness<'static, Framed> {
    kept_ink_at(name, 0.2, 0.5, ys)
}

fn kept_ink_at(name: &str, x0: f32, x1: f32, ys: &[f32]) -> Harness<'static, Framed> {
    let (v, _) = opened(name);
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Product(ViewerCommand::Pen));
    for y in ys {
        pen_line(&mut h, x0, x1, *y);
    }
    keep(&mut h);
    until(&mut h, |v| parts(v) == 1);
    // The normal view's frames are the 1600 × 1000 window.
    h.set_size(vec2(1616.0, 1016.0));
    support::settle(&mut h, |s| &s.viewer);
    h
}

#[test]
fn two_strokes_picked_snapshot() {
    let mut h = kept_ink("ink-frame-multi", &[0.4, 0.6]);
    let r = slide_rect(&h);
    let at = |x: f32, y: f32| r.min + vec2(x * r.width(), y * r.height());
    press(&mut h, at(0.35, 0.4), Modifiers::NONE);
    press(&mut h, at(0.35, 0.6), Modifiers::SHIFT);
    frame_of(&mut h, "뷰어 · 여러 잉크 선택", "ink_multi_pick");
}

#[test]
fn the_ink_menu_in_the_normal_view_snapshot() {
    // The frame's menu stands at the pointer, on the picked stroke.
    let at = pos2(765.0 + 8.0, 518.0 + 8.0);
    let mut h = kept_ink_through("ink-frame-menu", at);
    press(&mut h, at, Modifiers::NONE);
    secondary_press(&mut h, at);
    h.get_by_label("부분 지우개");
    frame_of(&mut h, "뷰어 · 잉크 메뉴", "ink_menu_normal");
}

#[test]
fn the_part_eraser_snapshot() {
    let mut h = kept_ink("ink-frame-part-eraser", &[0.5]);
    let r = slide_rect(&h);
    let at = |x: f32| r.min + vec2(x * r.width(), 0.5 * r.height());
    press(&mut h, at(0.35), Modifiers::NONE);
    secondary_press(&mut h, at(0.35));
    h.get_by_label("부분 지우개").click();
    h.run();
    h.event(Event::PointerMoved(at(0.33)));
    h.run();
    h.event(button(at(0.33), true, Modifiers::NONE));
    h.step();
    h.event(Event::PointerMoved(at(0.36)));
    h.step();
    frame_of(&mut h, "뷰어 · 부분 지우개", "ink_part_eraser");
}
