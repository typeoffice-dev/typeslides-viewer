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
//!
//! The presentation is the canvas's test deck exported as a PPTX file, which the viewer imports,
//! so the ink it keeps is written into that file.

#[path = "../../slideglance-look/tests/common/pseudo.rs"]
mod pseudo;
mod support;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_l10n::{Args, Language, Localizer};
use slideglance_viewer::commands::Command;
use slideglance_viewer::keys::VIEWER_SLIDES_SHOWN;
use slideglance_viewer::settings::Edge;
use slideglance_viewer::{View, Viewer, resources};
use support::{Framed, framed, pptx_in, scratch, viewer_in};

const WINDOW: (f32, f32) = (1280.0, 800.0);

/// A viewer showing the test deck's PPTX file, written into `name`'s scratch folder.
fn opened(name: &str) -> (Viewer, PathBuf) {
    let dir = scratch(name);
    let file = pptx_in(&dir, "ink.pptx");
    let mut v = viewer_in(&dir);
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
    run(h, Command::EndShow);
    h.get_by_label("예").click();
    h.run();
}

#[test]
fn the_show_s_ink_is_kept_in_the_file_and_its_prompt_drops_it_on_no() {
    let (v, file) = opened("ink-keep");
    let before = std::fs::read(&file).unwrap();
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Pen);
    pen_line(&mut h, 0.2, 0.6, 0.5);
    run(&mut h, Command::Highlighter);
    pen_line(&mut h, 0.2, 0.6, 0.7);
    run(&mut h, Command::EndShow);
    assert!(h.query_by_label("잉크 주석을 유지하시겠습니까?").is_some());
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
    run(&mut h, Command::Pen);
    pen_line(&mut h, 0.2, 0.6, 0.3);
    run(&mut h, Command::EndShow);
    h.get_by_label("아니요").click();
    h.run();
    assert_eq!(h.state().viewer.view(), View::Normal);
    assert_eq!(parts(&h.state().viewer), 2);
}

/// Copying picked ink puts a line on the platform's clipboard, so that its paste event comes.
#[test]
fn copying_picked_ink_puts_a_line_on_the_platform_s_clipboard() {
    let (v, _) = opened("ink-copy-line");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Pen);
    pen_line(&mut h, 0.3, 0.4, 0.3);
    run(&mut h, Command::InkSelect);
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
    run(&mut h, Command::Pen);
    pen_line(&mut h, 0.2, 0.6, 0.5);
    run(&mut h, Command::EndShow);
    assert!(h.query_by_label("잉크 주석을 유지하시겠습니까?").is_some());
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
    run(&mut h, Command::Pen);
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
        h.state().viewer.enabled(Command::DeleteInk),
        "the stroke is picked"
    );
    h.key_press(Key::Backspace);
    h.run();
    until(&mut h, |v| parts(v) == 0);
    run(&mut h, Command::UndoInk);
    until(&mut h, |v| parts(v) == 1);
}

#[test]
fn strokes_picked_together_move_in_one_edit() {
    let (v, _) = opened("ink-move");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Pen);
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
    run(&mut h, Command::UndoInk);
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
    run(&mut h, Command::Pen);
    pen_line(&mut h, 0.3, 0.4, 0.3);
    pen_line(&mut h, 0.6, 0.7, 0.7);
    run(&mut h, Command::InkSelect);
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
    run(&mut h, Command::Pen);
    run(&mut h, Command::ShapeRecognition);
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
    run(&mut h, Command::UndoInk);
    run(&mut h, Command::RedoInk);
    run(&mut h, Command::UndoInk);
    keep(&mut h);
    until(&mut h, |v| parts(v) == 1);
    let inks = slideglance_render::slide_inks(h.state().viewer.presentation().unwrap(), 0);
    assert_eq!(inks[0].traces.len(), 1, "the undone stroke is not kept");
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
    assert!(!h.state().viewer.checked(Command::InkBar));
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
        h.state().viewer.checked(Command::InkBar),
        "⇧⌘I opens it again"
    );
}

/// 「기타 슬라이드 쇼 옵션」 lists the two bars, checked while they are open, and a row closes or
/// opens its bar.
#[test]
fn the_more_options_menu_closes_and_opens_the_bars() {
    let (v, _) = opened("ink-more-bars");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    stir(&mut h);
    assert!(h.state().viewer.checked(Command::InkBar));
    assert!(h.state().viewer.checked(Command::ToolsBar));
    h.get_by_label("기타 슬라이드 쇼 옵션").click();
    h.run();
    h.get_by_label("잉크 도구 막대").click();
    h.run();
    assert!(
        !h.state().viewer.checked(Command::InkBar),
        "closed by its row"
    );
    stir(&mut h);
    h.get_by_label("기타 슬라이드 쇼 옵션").click();
    h.run();
    h.get_by_label("잉크 도구 막대").click();
    h.run();
    assert!(
        h.state().viewer.checked(Command::InkBar),
        "opened again by its row"
    );
    stir(&mut h);
    h.get_by_label("기타 슬라이드 쇼 옵션").click();
    h.run();
    h.get_by_label("쇼 도구 막대").click();
    h.run();
    assert!(
        !h.state().viewer.checked(Command::ToolsBar),
        "closed by its row"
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
        h.state().viewer.checked(Command::Pen),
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
        h.query_all_by_label(&text(slideglance_viewer::keys::VIEWER_SHOW_BAR_GRIP))
            .next()
            .expect("the ink bar's grip")
            .click();
        h.run();
        pseudo::assert_fits(h.output(), screen, &format!("bar menu, {language:?}"));
        h.key_press(Key::Escape);
        h.run();
        stir(&mut h);
        h.get_by_label(&text(slideglance_viewer::keys::VIEWER_SHOW_COLOR_WIDTH))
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
    run(&mut h, Command::Pen);
    pen_line(&mut h, 0.2, 0.6, 0.5);
    stir(&mut h);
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
    h.snapshot("ink_picker");
}

#[test]
fn keep_prompt_snapshot() {
    let (v, _) = opened("ink-keep-frame");
    let mut h = framed(v, Language::Korean, WINDOW);
    show(&mut h);
    run(&mut h, Command::Pen);
    pen_line(&mut h, 0.2, 0.6, 0.5);
    run(&mut h, Command::EndShow);
    h.snapshot("ink_keep_prompt");
}
