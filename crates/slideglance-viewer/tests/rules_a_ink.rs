//! Rules of drawing and editing ink that the viewer's own commands decide (viewer.md 「보기」
//! 그리기 켜고 끄기, 잉크 편집, 잉크 저장).

mod support;

use egui::Context;
use slideglance_viewer::commands::Command;
use slideglance_viewer::{View, Viewer};
use support::draw::opened;

fn run(v: &mut Viewer, command: Command) -> bool {
    let ctx = Context::default();
    v.run(&ctx, command)
}

/// 「그리기」 opens the ink bar, turns on the last tool used (the pen the first time) and turns
/// the tool off when it is on; 「잉크 도구 막대」 closes the bar and with it the tool.
#[test]
fn draw_opens_the_bar_turns_on_the_last_tool_and_a_second_press_turns_it_off() {
    let (mut v, _) = opened("rules-a-draw-toggle");
    assert!(!v.checked(Command::Draw) && !v.checked(Command::InkBar));
    assert!(run(&mut v, Command::Draw));
    assert!(v.checked(Command::Draw), "the tool is on");
    assert!(v.checked(Command::InkBar), "the bar opened");
    assert!(v.checked(Command::Pen), "the first tool is the pen");
    assert!(run(&mut v, Command::Highlighter));
    assert!(v.checked(Command::Highlighter));
    assert!(run(&mut v, Command::Draw));
    assert!(!v.checked(Command::Draw), "pressed with a tool on: off");
    assert!(v.checked(Command::InkBar), "and the bar stays");
    assert!(run(&mut v, Command::Draw));
    assert!(v.checked(Command::Highlighter), "the last tool used");
    assert!(!v.checked(Command::Pen));
    // A bar already open is left as it is.
    assert!(run(&mut v, Command::Draw));
    assert!(run(&mut v, Command::Draw));
    assert!(v.checked(Command::InkBar));
    // Closing the bar turns the tool off; 「그리기」 opens it again.
    assert!(run(&mut v, Command::InkBar));
    assert!(!v.checked(Command::InkBar) && !v.checked(Command::Draw));
    assert!(run(&mut v, Command::Draw));
    assert!(v.checked(Command::InkBar) && v.checked(Command::Draw));
}

/// Going to a view other than the normal one, or opening another presentation, turns the tool
/// off and takes the ruler away and leaves the bar open; the bar shows again in the normal view.
#[test]
fn leaving_the_normal_view_or_opening_another_presentation_turns_the_tool_off_and_keeps_the_bar() {
    let (mut v, file) = opened("rules-a-draw-leave");
    assert!(run(&mut v, Command::Draw));
    assert!(run(&mut v, Command::Ruler));
    assert!(v.checked(Command::Ruler));
    v.set_view(View::Reading);
    v.set_view(View::Normal);
    assert!(!v.checked(Command::Draw), "the tool went off");
    assert!(!v.checked(Command::Ruler), "the ruler went with it");
    assert!(v.checked(Command::InkBar), "the bar stays open");
    // Another presentation.
    assert!(run(&mut v, Command::Draw));
    let other = file.with_file_name("other.pptx");
    std::fs::copy(&file, &other).unwrap();
    v.open_path(&other);
    support::opened(&mut v);
    assert!(!v.checked(Command::Draw), "the tool went off");
    assert!(v.checked(Command::InkBar), "the bar stays open");
}

// ---- the normal view's ink, driven through the window ----

use egui::{Event, Modifiers, PointerButton, Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use support::Framed;
use support::draw::{drawing, traces, until};
use support::pointer::{drag, line};

fn press(h: &mut Harness<'static, Framed>, at: Pos2, modifiers: Modifiers) {
    h.event(Event::PointerMoved(at));
    h.run();
    h.event(Event::ModifiersChanged(modifiers));
    h.event(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed: true,
        modifiers,
    });
    h.step();
    h.event(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed: false,
        modifiers,
    });
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run();
}

/// What the first slide's parts hold, part by part: each trace's time and its first point.
fn inks(h: &Harness<'static, Framed>) -> Vec<Vec<(Option<f64>, (f64, f64))>> {
    h.state().viewer.presentation().map_or_else(Vec::new, |d| {
        slideglance_render::slide_inks(d, 0)
            .iter()
            .map(|p| {
                p.traces
                    .iter()
                    .map(|t| (t.at, (t.points[0].x, t.points[0].y)))
                    .collect()
            })
            .collect()
    })
}

/// Steps the window until the first slide's ink satisfies `done`.
fn wait(
    h: &mut Harness<'static, Framed>,
    what: &str,
    done: impl Fn(&Harness<'static, Framed>) -> bool,
) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !done(h) {
        assert!(std::time::Instant::now() < end, "{what}");
        std::thread::sleep(std::time::Duration::from_millis(5));
        let ctx = h.ctx.clone();
        h.state_mut().viewer.logic(&ctx);
        h.step();
    }
    h.run();
}

fn on(slide: Rect, x: f32, y: f32) -> Pos2 {
    slide.min + vec2(x * slide.width(), y * slide.height())
}

fn run_h(h: &mut Harness<'static, Framed>, command: Command) {
    support::draw::run(h, command);
}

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

/// A pen stroke at the share `y` of the slide's height, then the tool off, saved.
fn stroke(h: &mut Harness<'static, Framed>, slide: Rect, y: f32, x0: f32, x1: f32, parts: usize) {
    drag(h, &line(slide, x0, x1, y));
    until(h, |v| traces(v).len() == parts);
    support::settle(h, |s| &s.viewer);
}

/// A stroke is picked by a press within reach of it, ⇧ adds a stroke to the picked ones or takes
/// one from them, and a press farther away than the reach picks nothing.
#[test]
fn shift_adds_and_takes_strokes_and_the_reach_is_three_points() {
    let (mut h, _, slide) = drawing("rules-a-ink-shift");
    stroke(&mut h, slide, 0.3, 0.2, 0.6, 1);
    run_h(&mut h, Command::Highlighter);
    stroke(&mut h, slide, 0.6, 0.2, 0.6, 2);
    run_h(&mut h, Command::PenOff);
    let first = on(slide, 0.4, 0.304);
    let second = on(slide, 0.4, 0.604);
    let picked = |h: &Harness<'static, Framed>| h.state().viewer.enabled(Command::DeleteInk);
    // The reach is 3 pt of the slide, 4 slide pixels, past the stroke's own width (about 3
    // pixels either side of the line).
    let pixel = slide.width() / 1280.0;
    let picks_at = |h: &mut Harness<'static, Framed>, pixels: f32| {
        // A tool turned on and off lets go of the picked strokes.
        run_h(h, Command::Draw);
        run_h(h, Command::PenOff);
        assert!(!h.state().viewer.enabled(Command::DeleteInk), "cleared");
        press(h, first + vec2(0.0, pixels * pixel), Modifiers::NONE);
        h.state().viewer.enabled(Command::DeleteInk)
    };
    assert!(picks_at(&mut h, 3.0), "3 slide pixels from the stroke");
    assert!(!picks_at(&mut h, 12.0), "12 slide pixels from the stroke");
    run_h(&mut h, Command::Draw);
    run_h(&mut h, Command::PenOff);
    press(&mut h, first, Modifiers::NONE);
    assert!(picked(&h), "on the stroke");
    press(&mut h, second, Modifiers::SHIFT);
    run_h(&mut h, Command::DeleteInk);
    wait(&mut h, "both strokes go", |h| inks(h).is_empty());
    run_h(&mut h, Command::UndoInk);
    wait(&mut h, "one undo brings both back", |h| inks(h).len() == 2);
    // ⇧ on a picked stroke takes it from the picking.
    press(&mut h, first, Modifiers::NONE);
    press(&mut h, second, Modifiers::SHIFT);
    press(&mut h, first, Modifiers::SHIFT);
    run_h(&mut h, Command::DeleteInk);
    wait(&mut h, "the second stroke goes", |h| inks(h).len() == 1);
    let left = inks(&h);
    assert!(
        left[0][0].1.1 < 0.45 * 6_858_000.0,
        "the first stroke is the one left: {left:?}"
    );
}

/// Pasted strokes are new parts, the highlighter's and the pen's apart, half a centimetre down
/// and right of the ones copied on the slide they come from, with the time they were pasted;
/// moving, recolouring and erasing a part keep the time a stroke was drawn at.
#[test]
fn a_pasted_stroke_is_offset_and_new_with_the_time_of_the_paste() {
    let (mut h, _, slide) = drawing("rules-a-ink-paste");
    stroke(&mut h, slide, 0.3, 0.2, 0.6, 1);
    let drawn_at = inks(&h)[0][0].0.expect("a drawn stroke has its time");
    run_h(&mut h, Command::Highlighter);
    stroke(&mut h, slide, 0.6, 0.2, 0.6, 2);
    run_h(&mut h, Command::PenOff);
    let before = inks(&h);
    press(&mut h, on(slide, 0.4, 0.302), Modifiers::NONE);
    press(&mut h, on(slide, 0.4, 0.602), Modifiers::SHIFT);
    std::thread::sleep(std::time::Duration::from_millis(30));
    run_h(&mut h, Command::Copy);
    secondary_press(&mut h, on(slide, 0.4, 0.45));
    h.get_by_label("잉크 붙여넣기").click();
    h.run();
    wait(&mut h, "the paste lands as two parts", |h| {
        inks(h).len() == 4
    });
    let now = inks(&h);
    assert_eq!(&now[..2], &before[..], "the parts copied stay as they were");
    let pasted: Vec<_> = now[2..].iter().flatten().collect();
    assert_eq!(pasted.len(), 2);
    let originals: Vec<_> = before.iter().flatten().collect();
    for p in &pasted {
        assert!(
            originals.iter().any(|o| {
                (p.1.0 - o.1.0 - 180_000.0).abs() < 1.0 && (p.1.1 - o.1.1 - 180_000.0).abs() < 1.0
            }),
            "half a centimetre down and right: {p:?} against {originals:?}"
        );
        assert!(
            p.0.unwrap() > drawn_at + 20.0,
            "the time of the paste, not of the drawing"
        );
    }
}

fn times(h: &Harness<'static, Framed>) -> Vec<Option<f64>> {
    inks(h).into_iter().flatten().map(|t| t.0).collect()
}

/// Giving a stroke a colour or a width, moving it and erasing a part of it keep the time it was
/// drawn at.
#[test]
fn edits_keep_the_time_a_stroke_was_drawn_at() {
    let (mut h, _, slide) = drawing("rules-a-ink-time");
    stroke(&mut h, slide, 0.3, 0.2, 0.6, 1);
    run_h(&mut h, Command::PenOff);
    let drawn = times(&h);
    assert!(drawn[0].is_some(), "a drawn stroke has its time");
    let on_stroke = on(slide, 0.4, 0.302);
    let first_x = |h: &Harness<'static, Framed>| inks(h)[0][0].1.0;
    let colour = |h: &Harness<'static, Framed>| {
        slideglance_render::slide_inks(h.state().viewer.presentation().unwrap(), 0)[0].traces[0]
            .brush
            .color
    };
    let width = |h: &Harness<'static, Framed>| {
        slideglance_render::slide_inks(h.state().viewer.presentation().unwrap(), 0)[0].traces[0]
            .brush
            .width
    };
    press(&mut h, on_stroke, Modifiers::NONE);
    let (c0, w0, x0) = (colour(&h), width(&h), first_x(&h));
    secondary_press(&mut h, on_stroke);
    h.get_by_label("파랑").click();
    h.run();
    wait(&mut h, "the colour lands", |h| colour(h) != c0);
    assert_eq!(times(&h), drawn, "a colour keeps the time");
    secondary_press(&mut h, on_stroke);
    h.get_by_label("굵게").click();
    h.run();
    wait(&mut h, "the width lands", |h| width(h) != w0);
    assert_eq!(times(&h), drawn, "a width keeps the time");
    drag(&mut h, &[on_stroke, on_stroke + vec2(90.0, 30.0)]);
    wait(&mut h, "the move lands", |h| first_x(h) != x0);
    assert_eq!(times(&h), drawn, "a move keeps the time");
    // The part eraser across the stroke leaves two strokes, each with the time of the one.
    run_h(&mut h, Command::PartEraser);
    let across = line(slide, 0.5, 0.5, 0.3);
    let mid = on(
        slide,
        0.5 + 90.0 / slide.width(),
        0.3 + 30.0 / slide.height(),
    );
    let _ = across;
    drag(
        &mut h,
        &[
            mid + vec2(0.0, -40.0),
            mid + vec2(0.0, -10.0),
            mid + vec2(0.0, 10.0),
            mid + vec2(0.0, 40.0),
        ],
    );
    wait(&mut h, "the stroke is cut in two", |h| times(h).len() == 2);
    assert!(
        times(&h).iter().all(|t| *t == drawn[0]),
        "each piece keeps the time: {:?} against {drawn:?}",
        times(&h)
    );
}
