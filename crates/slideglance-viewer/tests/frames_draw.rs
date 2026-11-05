//! Drawing in the normal view (viewer.md 「기본 보기에서 그리기」), driven through the window as
//! a person drives it; the frames are kept as snapshots under `tests/snapshots/`
//! (`UPDATE_SNAPSHOTS=1` writes them again):
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 그리기 · 도구 막대」 | `draw_bars` |
//! | 「뷰어 · 그리기 · 색과 굵기」 | `draw_picker` |
//! | 「뷰어 · 그리기 · 막대 메뉴」 | `draw_bar_menu` |
//! | 「뷰어 · 그리기 · 접은 막대」 | `draw_folded` |
//! | 「뷰어 · 그리기 · 도구 끔」 | `draw_tool_off` |
//! | 「뷰어 · 그리기 · 막대를 위쪽에 둠」 | `draw_bar_top` |
//! | 「뷰어 · 그리기 · 세그먼트 지우개」 | `draw_segment_eraser` |
//! | 「뷰어 · 그리기 · 올가미」 | `draw_lasso` |
//! | 「뷰어 · 그리기 · 슬라이드 목록의 잉크」 | `draw_list_ink` |
//! | 「뷰어 · 그리기 · 슬라이드의 잉크 한도」 | `draw_ink_full` |
//! | 「뷰어 · 잉크 · 메모리에만 저장」 | `draw_memory` |
//! | 「뷰어 · 잉크 · 저장 실패」 | `draw_unsaved` |
//!
//! The presentation is the canvas's test deck exported as a PPTX file, which the viewer imports,
//! so the ink it draws is written into that file.

#[path = "../../slideglance-look/tests/common/pseudo.rs"]
mod pseudo;
mod support;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::{Event, Key, Pos2, Rect, TouchDeviceId, TouchId, TouchPhase, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_l10n::{Language, Localizer};
use slideglance_look::tokens::window::WINDOW_BUTTONS_WIDTH;
use slideglance_viewer::commands::Command;
use slideglance_viewer::keys::{VIEWER_SHOW_BAR_GRIP, VIEWER_SHOW_COLOR_WIDTH};
use slideglance_viewer::{SLIDE_STROKES, View, Viewer, resources};
use support::pointer::{button, drag, line};
use support::{Framed, framed, scratch, viewer_in};

/// The window of the frames (1600 × 1000 inside the margin kittest leaves).
const WINDOW: (f32, f32) = (1616.0, 1016.0);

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
            "the session never answered: traces {:?}, bar {:?}",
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
    // The slides a command asks for land over frames a run would count against its limit.
    support::settle(h, |s| &s.viewer);
}

/// The slide on the screen before any tool is on, as the screen reader finds it.
fn slide_rect(h: &Harness<'static, Framed>) -> Rect {
    h.get_by_label("슬라이드 1").rect()
}

/// The normal view of the test deck with its slide drawn, the pen on.
fn drawing(name: &str) -> (Harness<'static, Framed>, PathBuf, Rect) {
    let (v, file) = opened(name);
    let mut h = framed(v, Language::Korean, WINDOW);
    support::settle(&mut h, |s| &s.viewer);
    let slide = slide_rect(&h);
    run(&mut h, Command::Draw);
    assert!(h.state().viewer.checked(Command::Draw));
    (h, file, slide)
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

#[test]
fn a_stroke_drawn_in_the_normal_view_is_written_into_the_file_at_its_end() {
    let (mut h, file, slide) = drawing("draw-write");
    let before = std::fs::read(&file).unwrap();
    assert!(traces(&h.state().viewer).is_empty());
    let base = red_in(&mut h, slide);
    drag(&mut h, &line(slide, 0.2, 0.6, 0.5));
    // The stroke is on the screen as soon as it ends, before the session has written it.
    assert!(
        red_in(&mut h, slide) > base + 100,
        "the pending stroke is drawn"
    );
    until(&mut h, |v| traces(v) == [1]);
    support::settle(&mut h, |s| &s.viewer);
    assert!(
        red_in(&mut h, slide) > base + 100,
        "the written stroke is drawn"
    );
    assert_ne!(std::fs::read(&file).unwrap(), before, "written");
    // The strokes written are the presentation's, not pending ink: none is left to draw.
    until(&mut h, |v| v.bar().is_none());
}

#[test]
fn strokes_drawn_one_after_another_are_added_to_one_part_and_undone_one_by_one() {
    let (mut h, _, slide) = drawing("draw-merge");
    drag(&mut h, &line(slide, 0.2, 0.6, 0.3));
    drag(&mut h, &line(slide, 0.2, 0.6, 0.5));
    drag(&mut h, &line(slide, 0.2, 0.6, 0.7));
    until(&mut h, |v| traces(v) == [3]);
    // Each stroke is a step of its own, whichever write it went with.
    run(&mut h, Command::UndoInk);
    until(&mut h, |v| traces(v) == [2]);
    run(&mut h, Command::UndoInk);
    until(&mut h, |v| traces(v) == [1]);
    run(&mut h, Command::UndoInk);
    until(&mut h, |v| traces(v).is_empty());
    assert!(!h.state().viewer.enabled(Command::UndoInk));
    run(&mut h, Command::RedoInk);
    until(&mut h, |v| traces(v) == [1]);
    run(&mut h, Command::RedoInk);
    until(&mut h, |v| traces(v) == [2]);
    run(&mut h, Command::RedoInk);
    until(&mut h, |v| traces(v) == [3]);
}

#[test]
fn the_highlighter_is_a_part_of_its_own_beside_the_pen_s() {
    let (mut h, _, slide) = drawing("draw-highlight");
    drag(&mut h, &line(slide, 0.2, 0.6, 0.3));
    run(&mut h, Command::Highlighter);
    drag(&mut h, &line(slide, 0.2, 0.6, 0.6));
    until(&mut h, |v| traces(v).len() == 2);
    let mut parts = traces(&h.state().viewer);
    parts.sort_unstable();
    assert_eq!(parts, [1, 1]);
    // A pen stroke after it goes back to the pen's part.
    run(&mut h, Command::Pen);
    drag(&mut h, &line(slide, 0.2, 0.6, 0.8));
    until(&mut h, |v| {
        let mut t = traces(v);
        t.sort_unstable();
        t == [1, 2]
    });
}

#[test]
fn escape_turns_the_tool_off_and_the_bar_stays() {
    let (mut h, _, slide) = drawing("draw-escape");
    assert!(h.state().viewer.checked(Command::InkBar));
    h.key_press(Key::Escape);
    h.run();
    assert!(!h.state().viewer.checked(Command::Draw));
    assert!(
        h.state().viewer.checked(Command::InkBar),
        "the bar stays open"
    );
    // With the tool off a drag over the slide draws nothing.
    drag(&mut h, &line(slide, 0.2, 0.6, 0.5));
    h.run();
    assert!(traces(&h.state().viewer).is_empty());
}

#[test]
fn closing_the_ink_bar_and_leaving_the_view_turn_the_tool_off() {
    let (mut h, _, _) = drawing("draw-close");
    run(&mut h, Command::InkBar);
    assert!(!h.state().viewer.checked(Command::InkBar));
    assert!(!h.state().viewer.checked(Command::Draw));
    // 「그리기」 opens the bar again and turns the pen on; the sorter leaves the tool off.
    run(&mut h, Command::Draw);
    assert!(h.state().viewer.checked(Command::Draw));
    h.state_mut().viewer.set_view(View::Sorter);
    support::settle(&mut h, |s| &s.viewer);
    h.state_mut().viewer.set_view(View::Normal);
    support::settle(&mut h, |s| &s.viewer);
    assert!(!h.state().viewer.checked(Command::Draw));
    assert!(
        h.state().viewer.checked(Command::InkBar),
        "the bar's opening is kept"
    );
}

#[test]
fn the_drawing_tools_are_for_the_open_ink_bar_and_no_phone() {
    let (v, _) = opened("draw-enabled");
    let mut h = framed(v, Language::Korean, WINDOW);
    let viewer = &h.state().viewer;
    assert!(viewer.enabled(Command::Draw));
    assert!(viewer.enabled(Command::InkBar));
    assert!(viewer.enabled(Command::ViewBar));
    assert!(!viewer.enabled(Command::Pen), "no tool before the bar");
    // The ink menu of a picked stroke offers the part eraser with no bar open.
    assert!(viewer.enabled(Command::PartEraser));
    assert!(!viewer.enabled(Command::Highlighter));
    run(&mut h, Command::InkBar);
    let viewer = &h.state().viewer;
    assert!(viewer.enabled(Command::Pen));
    assert!(viewer.enabled(Command::Highlighter));
    // Keys of the show that would clear or end a drawing by mistake are not the normal view's.
    assert!(
        !h.state().viewer.enabled(Command::ClearInk),
        "nothing to clear on a slide with no ink"
    );
}

#[test]
fn a_stroke_the_session_cannot_write_is_taken_back_and_the_tool_goes_off() {
    use std::os::unix::fs::PermissionsExt;
    let (mut h, file, slide) = drawing("draw-refused");
    let dir = file.parent().unwrap().to_path_buf();
    let open = std::fs::metadata(&dir).unwrap().permissions();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    drag(&mut h, &line(slide, 0.2, 0.6, 0.5));
    until(&mut h, |v| v.bar().is_some());
    std::fs::set_permissions(&dir, open).unwrap();
    assert!(traces(&h.state().viewer).is_empty(), "nothing was written");
    assert!(
        !h.state().viewer.checked(Command::Draw),
        "the tool is off after a refusal"
    );
    // The stroke is no longer on the screen: tool on again, a stroke now is written.
    run(&mut h, Command::Draw);
    drag(&mut h, &line(slide, 0.2, 0.6, 0.6));
    until(&mut h, |v| traces(v) == [1]);
}

/// A finger on the slide: the touch events a screen gives, with the pointer events of the
/// primary touch.
fn touch(h: &mut Harness<'static, Framed>, points: &[Pos2], force: Option<f32>) {
    let event = |phase, pos| Event::Touch {
        device_id: TouchDeviceId(0),
        id: TouchId(1),
        phase,
        pos,
        force,
    };
    h.event(Event::PointerMoved(points[0]));
    h.event(event(TouchPhase::Start, points[0]));
    h.event(button(points[0], true));
    h.step();
    for p in &points[1..] {
        h.event(Event::PointerMoved(*p));
        h.event(event(TouchPhase::Move, *p));
        h.step();
    }
    let last = points[points.len() - 1];
    h.event(event(TouchPhase::End, last));
    h.event(button(last, false));
    h.event(Event::PointerGone);
    h.run();
}

#[test]
fn a_finger_draws_when_touch_drawing_is_on_and_a_pen_always_does() {
    let (mut h, _, slide) = drawing("draw-touch");
    // The setting is on at first: a finger draws.
    touch(&mut h, &line(slide, 0.2, 0.6, 0.3), None);
    until(&mut h, |v| traces(v) == [1]);
    // Off, a finger draws nothing and the slide stays.
    h.state_mut()
        .viewer
        .change_settings(|s| s.touch_draw = false);
    h.run();
    touch(&mut h, &line(slide, 0.2, 0.6, 0.5), None);
    h.run();
    assert_eq!(traces(&h.state().viewer), [1], "a finger no longer draws");
    assert_eq!(h.state().viewer.view(), View::Normal);
    // A touch that gives its pressure is a pen's, which draws all the same.
    touch(&mut h, &line(slide, 0.2, 0.6, 0.7), Some(0.5));
    until(&mut h, |v| traces(v) == [2]);
}

/// The two bars with the pen on and a stroke written on the slide.
#[test]
fn the_bars_over_the_slide_snapshot() {
    let (mut h, _, slide) = drawing("draw-bars-frame");
    run(&mut h, Command::ViewBar);
    drag(&mut h, &line(slide, 0.2, 0.6, 0.5));
    until(&mut h, |v| traces(v) == [1]);
    support::settle(&mut h, |s| &s.viewer);
    support::board::hold(
        &mut h,
        "뷰어 · 그리기 · 도구 막대",
        &support::board::Options::new(),
    );
    h.snapshot("draw_bars");
}

#[test]
fn the_picker_snapshot() {
    let (mut h, _, _) = drawing("draw-picker-frame");
    h.get_by_label("색과 굵기").click();
    h.run();
    support::board::hold(
        &mut h,
        "뷰어 · 그리기 · 색과 굵기",
        &support::board::Options::new(),
    );
    h.snapshot("draw_picker");
}

#[test]
fn the_bar_menu_snapshot() {
    let (mut h, _, _) = drawing("draw-bar-menu-frame");
    h.query_all_by_label("막대 메뉴").next().unwrap().click();
    h.run();
    assert!(
        h.query_by_label("고정").is_none(),
        "the normal view's bars hide never"
    );
    support::board::hold(
        &mut h,
        "뷰어 · 그리기 · 막대 메뉴",
        &support::board::Options::new(),
    );
    h.snapshot("draw_bar_menu");
}

#[test]
fn the_folded_bar_and_the_tool_off_snapshots() {
    let (mut h, _, slide) = drawing("draw-folded-frame");
    run(&mut h, Command::ViewBar);
    drag(&mut h, &line(slide, 0.2, 0.6, 0.5));
    until(&mut h, |v| traces(v) == [1]);
    support::settle(&mut h, |s| &s.viewer);
    // 「접기」 leaves the grip; the pen stays on and draws.
    h.query_all_by_label("막대 메뉴").next().unwrap().click();
    h.run();
    h.get_by_label("접기").click();
    h.run();
    assert!(
        h.state().viewer.checked(Command::Draw),
        "folding leaves the tool on"
    );
    support::board::hold(
        &mut h,
        "뷰어 · 그리기 · 접은 막대",
        &support::board::Options::new(),
    );
    h.snapshot("draw_folded");
    // The pen off, the bar open: a press on the stroke picks it.
    h.key_press(Key::Escape);
    h.run();
    h.state_mut()
        .viewer
        .change_settings(|s| s.draw_bars.ink.folded = false);
    h.run();
    support::board::hold(
        &mut h,
        "뷰어 · 그리기 · 도구 끔",
        &support::board::Options::new(),
    );
    h.snapshot("draw_tool_off");
}

#[test]
fn the_bars_the_picker_and_the_bar_menu_fit_in_every_language() {
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(WINDOW.0, WINDOW.1));
    pseudo::every_language(|language| {
        let (v, _) = opened(&format!("draw-fits-{language:?}"));
        let mut h = framed(v, language, WINDOW);
        support::settle(&mut h, |s| &s.viewer);
        run(&mut h, Command::ViewBar);
        run(&mut h, Command::Draw);
        pseudo::assert_fits(h.output(), screen, &format!("two bars, {language:?}"));
        let text = |key| {
            Localizer::new(language, &resources())
                .text(key)
                .as_str()
                .to_owned()
        };
        h.query_all_by_label(&text(VIEWER_SHOW_BAR_GRIP))
            .next()
            .expect("the ink bar's grip")
            .click();
        h.run();
        pseudo::assert_fits(h.output(), screen, &format!("bar menu, {language:?}"));
        h.key_press(Key::Escape);
        h.run();
        h.get_by_label(&text(VIEWER_SHOW_COLOR_WIDTH)).click();
        h.run();
        pseudo::assert_fits(h.output(), screen, &format!("picker, {language:?}"));
    });
}

#[test]
fn a_tool_button_pressed_while_its_tool_is_on_turns_it_off() {
    let (mut h, _, _) = drawing("draw-button-off");
    assert!(h.state().viewer.checked(Command::Draw));
    h.get_by_label("펜").click();
    h.run();
    assert!(
        !h.state().viewer.checked(Command::Draw),
        "the lit pen is off"
    );
    assert!(h.state().viewer.checked(Command::InkBar), "the bar stays");
    h.get_by_label("형광펜").click();
    h.run();
    assert!(h.state().viewer.checked(Command::Highlighter));
    h.get_by_label("부분 지우개").click();
    h.run();
    assert!(h.state().viewer.checked(Command::PartEraser));
    assert!(!h.state().viewer.checked(Command::Highlighter));
}

#[test]
fn a_bar_that_fits_no_edge_keeps_its_aids_behind_the_more_button() {
    let (v, _) = opened("draw-more");
    let mut h = framed(v, Language::Korean, (760.0, 380.0));
    run(&mut h, Command::Draw);
    assert!(
        h.query_by_label("더 보기").is_some(),
        "the 「더 보기」 button"
    );
    assert!(h.query_by_label("직선").is_none(), "the aids are behind it");
    assert!(
        h.query_by_label("잉크 실행 취소").is_some(),
        "the history's ends stay"
    );
    // The toolbar of a window this narrow has a 「더 보기」 of its own, above the bar's.
    h.query_all_by_label("더 보기")
        .max_by_key(|n| n.rect().min.y as i32)
        .expect("the bar's 「더 보기」")
        .click();
    h.run();
    h.get_by_label("직선").click();
    h.run();
    assert!(h.state().viewer.checked(Command::StraightLine));
}

/// The largest x of the points of the presentation's first slide's ink, in EMU.
fn ink_right(v: &Viewer) -> f64 {
    slideglance_render::slide_inks(v.presentation().unwrap(), 0)
        .iter()
        .flat_map(|p| p.traces.iter().flat_map(|t| t.points.iter().map(|q| q.x)))
        .fold(f64::MIN, f64::max)
}

/// PowerPoint's segment eraser (measured on 16.114): a drag across a stroke takes the stretch
/// of it between the places it crosses other strokes; the other arm and the crossing stroke stay.
#[test]
fn the_segment_eraser_takes_the_stretch_between_crossings() {
    let (mut h, _, slide) = drawing("draw-segment");
    drag(&mut h, &line(slide, 0.2, 0.8, 0.5));
    // A stroke across the first at the middle.
    let upright: Vec<Pos2> = (0..=6)
        .map(|i| {
            slide.min
                + vec2(
                    0.5 * slide.width(),
                    (0.3 + 0.4 * i as f32 / 6.0) * slide.height(),
                )
        })
        .collect();
    drag(&mut h, &upright);
    until(&mut h, |v| traces(v) == [2]);
    let before = ink_right(&h.state().viewer);
    run(&mut h, Command::SegmentEraser);
    assert!(h.state().viewer.checked(Command::SegmentEraser));
    let across: Vec<Pos2> = (0..=6)
        .map(|i| {
            slide.min
                + vec2(
                    0.7 * slide.width(),
                    (0.46 + 0.08 * i as f32 / 6.0) * slide.height(),
                )
        })
        .collect();
    drag(&mut h, &across);
    // The first stroke's right arm is gone: the two traces left are its left arm and the upright.
    until(&mut h, |v| ink_right(v) < before * 0.8);
    assert_eq!(traces(&h.state().viewer), [2]);
}

/// A drag whose press, moves and release all come in one frame, as they do on a slow frame: the
/// button is up again when the frame ends.
fn drag_within_one_frame(h: &mut Harness<'static, Framed>, points: &[Pos2]) {
    h.event(Event::PointerMoved(points[0]));
    h.run();
    // The harness gives each queued event a frame of its own: these go into one frame's input.
    h.input_mut().events.push(button(points[0], true));
    for p in &points[1..] {
        h.input_mut().events.push(Event::PointerMoved(*p));
    }
    h.input_mut()
        .events
        .push(button(points[points.len() - 1], false));
    h.step();
    h.run();
}

/// The segment eraser takes the stretch a drag crosses though the drag's press, moves and release
/// came in one frame, and so does the part eraser: a drag is judged by the places it went over,
/// not by whether the button was down when the frame ended.
#[test]
fn an_eraser_drag_within_one_frame_takes_what_it_crossed() {
    // The segment eraser takes a stroke nothing crosses whole; the part eraser cuts out the
    // stretch under its circle and leaves the stroke in two traces.
    for (name, eraser, left) in [
        ("draw-flick-segment", Command::SegmentEraser, Vec::new()),
        ("draw-flick-part", Command::PartEraser, vec![2]),
    ] {
        let (mut h, _, slide) = drawing(name);
        drag(&mut h, &line(slide, 0.2, 0.8, 0.5));
        until(&mut h, |v| traces(v) == [1]);
        run(&mut h, eraser);
        assert!(h.state().viewer.checked(eraser));
        // Two points a side of the stroke: only the sweep between them crosses it.
        let across = [
            slide.min + vec2(0.7 * slide.width(), 0.4 * slide.height()),
            slide.min + vec2(0.7 * slide.width(), 0.6 * slide.height()),
        ];
        drag_within_one_frame(&mut h, &across);
        until(&mut h, |v| traces(v) == left);
    }
}

/// A pen stroke whose press, moves and release came in one frame is drawn whole, with the moves.
#[test]
fn a_pen_stroke_within_one_frame_is_drawn_with_its_moves() {
    let (mut h, _, slide) = drawing("draw-flick-pen");
    let points = line(slide, 0.2, 0.8, 0.5);
    drag_within_one_frame(&mut h, &points);
    until(&mut h, |v| traces(v) == [1]);
    assert!(
        ink_right(&h.state().viewer) > 0.0,
        "the stroke was written with its points"
    );
}

/// A lasso whose press, moves and release came in one frame picks what it surrounds.
#[test]
fn a_lasso_within_one_frame_picks_what_it_surrounds() {
    let (mut h, _, slide) = drawing("draw-flick-lasso");
    drag(&mut h, &line(slide, 0.3, 0.6, 0.5));
    until(&mut h, |v| traces(v) == [1]);
    run(&mut h, Command::InkSelect);
    let ring: Vec<Pos2> = [(0.2, 0.4), (0.7, 0.4), (0.7, 0.6), (0.2, 0.6), (0.2, 0.41)]
        .iter()
        .map(|(x, y)| slide.min + vec2(x * slide.width(), y * slide.height()))
        .collect();
    drag_within_one_frame(&mut h, &ring);
    h.run();
    assert!(
        h.state().viewer.enabled(Command::DeleteInk),
        "the lasso picked the stroke it surrounds"
    );
}

/// A part undone and redone is a new file: the part the window draws into follows it, and the
/// steps before it name it by its new file.
#[test]
fn a_stroke_after_an_undo_and_a_redo_goes_into_the_part_the_redo_brought_back() {
    let (mut h, _, slide) = drawing("draw-redo-part");
    drag(&mut h, &line(slide, 0.2, 0.6, 0.3));
    until(&mut h, |v| traces(v) == [1]);
    run(&mut h, Command::UndoInk);
    until(&mut h, |v| traces(v).is_empty());
    run(&mut h, Command::RedoInk);
    until(&mut h, |v| traces(v) == [1]);
    drag(&mut h, &line(slide, 0.2, 0.6, 0.6));
    until(&mut h, |v| traces(v) == [2]);
    run(&mut h, Command::UndoInk);
    until(&mut h, |v| traces(v) == [1]);
    run(&mut h, Command::UndoInk);
    until(&mut h, |v| traces(v).is_empty());
}

fn frame_of(h: &mut Harness<'static, Framed>, frame: &str, name: &str) {
    support::board::hold(h, frame, &support::board::Options::new());
    h.snapshot(name);
}

#[test]
fn the_bar_on_the_top_with_the_highlighter_snapshot() {
    let (mut h, _, _) = drawing("draw-frame-top");
    run(&mut h, Command::Highlighter);
    h.query_all_by_label("막대 메뉴").next().unwrap().click();
    h.run();
    h.get_by_label("위쪽에 두기").click();
    h.run();
    frame_of(&mut h, "뷰어 · 그리기 · 막대를 위쪽에 둠", "draw_bar_top");
}

#[test]
fn the_segment_eraser_snapshot() {
    let (mut h, _, slide) = drawing("draw-frame-segment");
    drag(&mut h, &line(slide, 0.2, 0.8, 0.5));
    drag(
        &mut h,
        &[
            slide.min + vec2(0.5 * slide.width(), 0.3 * slide.height()),
            slide.min + vec2(0.5 * slide.width(), 0.7 * slide.height()),
        ],
    );
    until(&mut h, |v| traces(v).iter().sum::<usize>() == 2);
    run(&mut h, Command::SegmentEraser);
    let at = |x: f32, y: f32| slide.min + vec2(x * slide.width(), y * slide.height());
    h.event(Event::PointerMoved(at(0.6, 0.5)));
    h.run();
    h.event(button(at(0.6, 0.5), true));
    h.step();
    h.event(Event::PointerMoved(at(0.7, 0.5)));
    h.step();
    frame_of(
        &mut h,
        "뷰어 · 그리기 · 세그먼트 지우개",
        "draw_segment_eraser",
    );
}

#[test]
fn the_lasso_snapshot() {
    let (mut h, _, slide) = drawing("draw-frame-lasso");
    drag(&mut h, &line(slide, 0.3, 0.5, 0.4));
    drag(&mut h, &line(slide, 0.3, 0.5, 0.6));
    until(&mut h, |v| traces(v).iter().sum::<usize>() == 2);
    run(&mut h, Command::InkSelect);
    let at = |x: f32, y: f32| slide.min + vec2(x * slide.width(), y * slide.height());
    h.event(Event::PointerMoved(at(0.2, 0.25)));
    h.run();
    h.event(button(at(0.2, 0.25), true));
    h.step();
    for p in [at(0.6, 0.25), at(0.6, 0.7), at(0.3, 0.75)] {
        h.event(Event::PointerMoved(p));
        h.step();
    }
    frame_of(&mut h, "뷰어 · 그리기 · 올가미", "draw_lasso");
}

#[test]
fn the_list_with_ink_snapshot() {
    let (mut h, _, slide) = drawing("draw-frame-list");
    h.state_mut().viewer.go_to(2);
    support::settle(&mut h, |s| &s.viewer);
    drag(&mut h, &line(slide, 0.2, 0.6, 0.5));
    // The stroke is the third slide's: the session answers when its ink is written.
    until(&mut h, |v| {
        v.presentation()
            .is_some_and(|d| !slideglance_render::slide_inks(d, 2).is_empty())
    });
    support::settle(&mut h, |s| &s.viewer);
    frame_of(
        &mut h,
        "뷰어 · 그리기 · 슬라이드 목록의 잉크",
        "draw_list_ink",
    );
}

/// Draws a stroke on the third slide of `v`, which stands in the normal view with the pen on, and
/// waits for the bar that tells what became of the ink.
fn stroke_and_bar(v: Viewer, frame: &str) -> Harness<'static, Framed> {
    let mut h = framed(v, Language::Korean, support::board::window(frame));
    support::settle(&mut h, |s| &s.viewer);
    let slide = h.get_by_label("슬라이드 3").rect();
    run(&mut h, Command::Draw);
    drag(&mut h, &line(slide, 0.2, 0.6, 0.5));
    until(&mut h, |v| v.bar().is_some());
    support::settle(&mut h, |s| &s.viewer);
    h
}

#[test]
fn ink_kept_only_in_memory_is_told_once() {
    let frame = "뷰어 · 잉크 · 메모리에만 저장";
    let dir = scratch("draw-memory");
    let package = std::fs::read(support::frame_pptx_in(&dir, "분기 보고.pptx")).unwrap();
    let mut v = viewer_in(&dir);
    v.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    assert!(v.open_bytes(
        "분기 보고.pptx",
        package,
        Some(support::common::app_fonts())
    ));
    v.go_to(2);
    let mut h = stroke_and_bar(v, frame);
    h.get_by_label("이 프레젠테이션은 파일에 저장되지 않으므로 잉크는 이 창을 닫으면 사라집니다.");
    // A page names its presentation in the browser's tab: the window has no name of its own.
    let options = support::board::Options::new().ignore(&["분기 보고", "· 읽기 전용"]);
    support::board::hold(&mut h, frame, &options);
    h.snapshot("draw_memory");
}

#[test]
fn ink_on_a_slide_written_by_hand_is_refused_with_its_reason() {
    let frame = "뷰어 · 잉크 · 저장 실패";
    let dir = scratch("draw-unsaved");
    let mut v = viewer_in(&dir);
    v.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    v.open_path(&support::frame_deck(&dir, "분기 보고"));
    support::opened(&mut v);
    v.go_to(2);
    let mut h = stroke_and_bar(v, frame);
    frame_of(&mut h, frame, "draw_unsaved");
}

/// A slide that holds the most strokes it may takes no more: the stroke leaves the screen, the
/// pen stays on and the info bar says so.
#[test]
fn a_slide_that_holds_the_most_strokes_refuses_one_more_snapshot() {
    let (mut h, _, slide) = drawing("draw-full-frame");
    for i in 0..SLIDE_STROKES {
        let (x, y) = (
            0.1 + 0.6 * ((i % 32) as f32 / 32.0),
            0.1 + 0.8 * ((i / 32) as f32 / 33.0),
        );
        drag(&mut h, &line(slide, x, x + 0.012, y));
        // The session answers as the strokes come: the edits are asked once it is free.
        if i % 64 == 63 {
            let ctx = h.ctx.clone();
            h.state_mut().viewer.logic(&ctx);
        }
    }
    until(&mut h, |v| traces(v) == [SLIDE_STROKES]);
    support::settle(&mut h, |s| &s.viewer);
    assert!(
        h.query_by_label("이 슬라이드에는 잉크를 더 그릴 수 없습니다.")
            .is_none()
    );
    let base = red_in(&mut h, slide);
    drag(&mut h, &line(slide, 0.7, 0.9, 0.5));
    support::settle(&mut h, |s| &s.viewer);
    h.get_by_label("이 슬라이드에는 잉크를 더 그릴 수 없습니다.");
    assert_eq!(
        traces(&h.state().viewer),
        [SLIDE_STROKES],
        "the slide took no more"
    );
    assert!(
        red_in(&mut h, slide) <= base + 2,
        "the refused stroke is off the screen"
    );
    assert!(h.state().viewer.checked(Command::Draw), "the pen stays on");
    support::board::hold(
        &mut h,
        "뷰어 · 그리기 · 슬라이드의 잉크 한도",
        &support::board::Options::new(),
    );
    // A thousand strokes are smoothed by the time between their pointer events, which the run
    // does not fix: a few of them differ by a pixel or two from run to run.
    h.snapshot_options(
        "draw_ink_full",
        &egui_kittest::SnapshotOptions::new().max_failed_pixels(400usize),
    );
}
