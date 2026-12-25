//! Rules of drawing and editing ink that the viewer's own commands decide (viewer.md 「보기」
//! 그리기 켜고 끄기, 잉크 편집, 잉크 저장).

use crate::support;

use egui::Context;
use support::draw::opened;
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::opening::OpeningCore;
use typecore_commands::CoreCommand;
use typeslides_viewer::commands::Command;
use typeslides_viewer::commands::ViewerCommand;
use typeslides_viewer::{View, Viewer};

fn run(v: &mut Viewer, command: Command) -> bool {
    let ctx = Context::default();
    v.run(&ctx, command)
}

/// 「그리기」 opens the ink bar, turns on the last tool used (the pen the first time) and turns
/// the tool off when it is on; 「잉크 도구 막대」 closes the bar and with it the tool.
#[test]
fn draw_opens_the_bar_turns_on_the_last_tool_and_a_second_press_turns_it_off() {
    let (mut v, _) = opened("rules-a-draw-toggle");
    assert!(
        !v.checked(Command::Product(ViewerCommand::Draw))
            && !v.checked(Command::Product(ViewerCommand::InkBar))
    );
    assert!(run(&mut v, Command::Product(ViewerCommand::Draw)));
    assert!(
        v.checked(Command::Product(ViewerCommand::Draw)),
        "the tool is on"
    );
    assert!(
        v.checked(Command::Product(ViewerCommand::InkBar)),
        "the bar opened"
    );
    assert!(
        v.checked(Command::Product(ViewerCommand::Pen)),
        "the first tool is the pen"
    );
    assert!(run(&mut v, Command::Product(ViewerCommand::Highlighter)));
    assert!(v.checked(Command::Product(ViewerCommand::Highlighter)));
    assert!(run(&mut v, Command::Product(ViewerCommand::Draw)));
    assert!(
        !v.checked(Command::Product(ViewerCommand::Draw)),
        "pressed with a tool on: off"
    );
    assert!(
        v.checked(Command::Product(ViewerCommand::InkBar)),
        "and the bar stays"
    );
    assert!(run(&mut v, Command::Product(ViewerCommand::Draw)));
    assert!(
        v.checked(Command::Product(ViewerCommand::Highlighter)),
        "the last tool used"
    );
    assert!(!v.checked(Command::Product(ViewerCommand::Pen)));
    // A bar already open is left as it is.
    assert!(run(&mut v, Command::Product(ViewerCommand::Draw)));
    assert!(run(&mut v, Command::Product(ViewerCommand::Draw)));
    assert!(v.checked(Command::Product(ViewerCommand::InkBar)));
    // Closing the bar turns the tool off; 「그리기」 opens it again.
    assert!(run(&mut v, Command::Product(ViewerCommand::InkBar)));
    assert!(
        !v.checked(Command::Product(ViewerCommand::InkBar))
            && !v.checked(Command::Product(ViewerCommand::Draw))
    );
    assert!(run(&mut v, Command::Product(ViewerCommand::Draw)));
    assert!(
        v.checked(Command::Product(ViewerCommand::InkBar))
            && v.checked(Command::Product(ViewerCommand::Draw))
    );
}

/// Going to a view other than the normal one, or opening another presentation, turns the tool
/// off and takes the ruler away and leaves the bar open; the bar shows again in the normal view.
#[test]
fn leaving_the_normal_view_or_opening_another_presentation_turns_the_tool_off_and_keeps_the_bar() {
    let (mut v, file) = opened("rules-a-draw-leave");
    assert!(run(&mut v, Command::Product(ViewerCommand::Draw)));
    assert!(run(&mut v, Command::Product(ViewerCommand::Ruler)));
    assert!(v.checked(Command::Product(ViewerCommand::Ruler)));
    v.set_view(View::Reading);
    v.set_view(View::Normal);
    assert!(
        !v.checked(Command::Product(ViewerCommand::Draw)),
        "the tool went off"
    );
    assert!(
        !v.checked(Command::Product(ViewerCommand::Ruler)),
        "the ruler went with it"
    );
    assert!(
        v.checked(Command::Product(ViewerCommand::InkBar)),
        "the bar stays open"
    );
    // Another presentation.
    assert!(run(&mut v, Command::Product(ViewerCommand::Draw)));
    let other = file.with_file_name("other.pptx");
    std::fs::copy(&file, &other).unwrap();
    v.open_path(&other);
    support::opened(&mut v);
    assert!(
        !v.checked(Command::Product(ViewerCommand::Draw)),
        "the tool went off"
    );
    assert!(
        v.checked(Command::Product(ViewerCommand::InkBar)),
        "the bar stays open"
    );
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
/// A trace's time and its first point.
type Mark = (Option<f64>, (f64, f64));

fn inks(h: &Harness<'static, Framed>) -> Vec<Vec<Mark>> {
    h.state().viewer.presentation().map_or_else(Vec::new, |d| {
        typeslides_render::slide_inks(d, 0)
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

/// Whether every edit of the ink was answered: the ink's undo is offered only then.
fn answered(h: &Harness<'static, Framed>) -> bool {
    h.state()
        .viewer
        .enabled(Command::Product(ViewerCommand::UndoInk))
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
    run_h(&mut h, Command::Product(ViewerCommand::Highlighter));
    stroke(&mut h, slide, 0.6, 0.2, 0.6, 2);
    run_h(&mut h, Command::Product(ViewerCommand::PenOff));
    let first = on(slide, 0.4, 0.304);
    let second = on(slide, 0.4, 0.604);
    let picked = |h: &Harness<'static, Framed>| {
        h.state()
            .viewer
            .enabled(Command::Product(ViewerCommand::DeleteInk))
    };
    // The reach is 3 pt of the slide, 4 slide pixels, past the stroke's own width (about 3
    // pixels either side of the line).
    let pixel = slide.width() / 1280.0;
    let picks_at = |h: &mut Harness<'static, Framed>, pixels: f32| {
        // A tool turned on and off lets go of the picked strokes.
        run_h(h, Command::Product(ViewerCommand::Draw));
        run_h(h, Command::Product(ViewerCommand::PenOff));
        assert!(
            !h.state()
                .viewer
                .enabled(Command::Product(ViewerCommand::DeleteInk)),
            "cleared"
        );
        press(h, first + vec2(0.0, pixels * pixel), Modifiers::NONE);
        h.state()
            .viewer
            .enabled(Command::Product(ViewerCommand::DeleteInk))
    };
    assert!(picks_at(&mut h, 3.0), "3 slide pixels from the stroke");
    assert!(!picks_at(&mut h, 12.0), "12 slide pixels from the stroke");
    run_h(&mut h, Command::Product(ViewerCommand::Draw));
    run_h(&mut h, Command::Product(ViewerCommand::PenOff));
    press(&mut h, first, Modifiers::NONE);
    assert!(picked(&h), "on the stroke");
    press(&mut h, second, Modifiers::SHIFT);
    run_h(&mut h, Command::Product(ViewerCommand::DeleteInk));
    wait(&mut h, "both strokes go", |h| inks(h).is_empty());
    run_h(&mut h, Command::Product(ViewerCommand::UndoInk));
    wait(&mut h, "one undo brings both back", |h| inks(h).len() == 2);
    // ⇧ on a picked stroke takes it from the picking.
    press(&mut h, first, Modifiers::NONE);
    press(&mut h, second, Modifiers::SHIFT);
    press(&mut h, first, Modifiers::SHIFT);
    run_h(&mut h, Command::Product(ViewerCommand::DeleteInk));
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
    run_h(&mut h, Command::Product(ViewerCommand::Highlighter));
    stroke(&mut h, slide, 0.6, 0.2, 0.6, 2);
    run_h(&mut h, Command::Product(ViewerCommand::PenOff));
    let before = inks(&h);
    press(&mut h, on(slide, 0.4, 0.302), Modifiers::NONE);
    press(&mut h, on(slide, 0.4, 0.602), Modifiers::SHIFT);
    std::thread::sleep(std::time::Duration::from_millis(30));
    run_h(&mut h, Command::Core(CoreCommand::Copy));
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
    run_h(&mut h, Command::Product(ViewerCommand::PenOff));
    let drawn = times(&h);
    assert!(drawn[0].is_some(), "a drawn stroke has its time");
    let on_stroke = on(slide, 0.4, 0.302);
    let first_x = |h: &Harness<'static, Framed>| inks(h)[0][0].1.0;
    let colour = |h: &Harness<'static, Framed>| {
        typeslides_render::slide_inks(h.state().viewer.presentation().unwrap(), 0)[0].traces[0]
            .brush
            .color
    };
    let width = |h: &Harness<'static, Framed>| {
        typeslides_render::slide_inks(h.state().viewer.presentation().unwrap(), 0)[0].traces[0]
            .brush
            .width
    };
    press(&mut h, on_stroke, Modifiers::NONE);
    let (c0, w0, x0) = (colour(&h), width(&h), first_x(&h));
    secondary_press(&mut h, on_stroke);
    h.get_by_label("파랑").click();
    h.run();
    // The colour shows at once; the next menu waits until the session answered the edit.
    wait(&mut h, "the colour lands", |h| {
        colour(h) != c0 && answered(h)
    });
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
    run_h(&mut h, Command::Product(ViewerCommand::PartEraser));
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

use egui::accesskit::Role;
use typeslides_viewer::settings::EraserSize;

/// The slide area of the window with the pen on, by the name it carries (the tool and how many
/// strokes the slide holds).
fn slide_area(h: &Harness<'static, Framed>) -> Rect {
    let name = typecore_l10n::Localizer::new(
        typecore_l10n::Language::Korean,
        &typeslides_viewer::resources(),
    )
    .text_with(
        typeslides_viewer::keys::VIEWER_DRAW_AREA_PEN,
        &typecore_l10n::Args::new()
            .number("number", 1.0)
            .number("count", 0.0),
    )
    .as_str()
    .to_owned();
    h.get_by_label(&name).rect()
}

/// The bars stand 8 points off the edges of the slide area, the pane between the slide list and
/// the notes pane and the status bar, and cover none of those.
#[test]
fn the_bars_stand_eight_points_inside_the_slide_area_and_cover_nothing_beside_it() {
    let (mut h, _, _) = drawing("rules-a-bars-area");
    run_h(&mut h, Command::Product(ViewerCommand::ViewBar));
    // The pane starts where the slide list ends and at the slide's top.
    let list_right = support::KITTEST_MARGIN + typeslides_panels::tokens::window::SLIDE_LIST_WIDTH;
    let top = slide_area(&h).top();
    let ink = h
        .query_all_by_role(Role::Toolbar)
        .map(|n| n.rect())
        .find(|r| r.height() < 900.0 && r.left() > list_right - 1.0)
        .expect("the ink bar");
    assert!(
        (ink.left() - (list_right + 8.0)).abs() < 0.5,
        "the ink bar stands 8 off the list: {ink:?}, the list ends at {list_right}"
    );
    assert!(
        ink.top() >= top + 8.0 - 0.5,
        "and 8 under the pane's top: {ink:?}, {top}"
    );
    // The view bar's buttons stand in the pane too, over the notes pane and the status bar.
    let status_top = h
        .query_all_by_label("노트")
        .map(|n| n.rect().top())
        .fold(f32::MAX, f32::min);
    for name in [
        "이전 슬라이드",
        "다음 슬라이드",
        "창에 맞춤",
        "현재 슬라이드부터",
    ] {
        let lowest = h
            .query_all_by_label(name)
            .map(|n| n.rect())
            .filter(|r| r.top() > top)
            .min_by(|a, b| a.top().total_cmp(&b.top()))
            .expect("a view bar button");
        assert!(lowest.left() >= list_right + 8.0, "{name} beside the list");
        assert!(
            lowest.bottom() + 8.0 <= status_top,
            "{name} over the status bar"
        );
    }
}

/// The view bar's buttons run the commands of the same names: the previous and next slide, the
/// zoom in, zoom out and fit, and the show from the current slide.
#[test]
fn the_view_bar_buttons_run_the_commands_of_the_command_table() {
    let (mut h, _, _) = drawing("rules-a-view-bar");
    run_h(&mut h, Command::Product(ViewerCommand::PenOff));
    run_h(&mut h, Command::Product(ViewerCommand::ViewBar));
    let slide = |h: &Harness<'static, Framed>| h.state().viewer.slide();
    assert_eq!(slide(&h), 0);
    // Below the window's tool bar, whose buttons carry some of the same names; the status bar
    // has a zoom button of its own, lower than the bar's.
    let bars_top = 140.0;
    let in_area = |h: &mut Harness<'static, Framed>, name: &str| {
        let node = h
            .query_all_by_label(name)
            .filter(|n| n.rect().top() > bars_top)
            .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
            .expect("the button");
        node.click();
        h.run();
    };
    in_area(&mut h, "다음 슬라이드");
    assert_eq!(slide(&h), 1, "the next slide");
    in_area(&mut h, "이전 슬라이드");
    assert_eq!(slide(&h), 0, "the previous slide");
    let zoom = |h: &Harness<'static, Framed>| h.state().viewer.settings().last_zoom;
    assert_eq!(zoom(&h), None, "fitted at first");
    in_area(&mut h, "확대");
    let in_step = zoom(&h).expect("zoomed in");
    in_area(&mut h, "확대");
    assert!(zoom(&h).is_none_or(|z| z > in_step), "zoomed in again");
    in_area(&mut h, "축소");
    assert_eq!(zoom(&h), Some(in_step), "zoomed out one step");
    in_area(&mut h, "창에 맞춤");
    assert_eq!(zoom(&h), None, "fitted");
    in_area(&mut h, "현재 슬라이드부터");
    assert_eq!(h.state().viewer.view(), View::Show);
}

/// The pixels of the frame in `area` that differ between `a` and `b`, as the box they lie in.
fn differing(a: &image::RgbaImage, b: &image::RgbaImage, area: Rect) -> Option<Rect> {
    let mut found: Option<Rect> = None;
    for y in area.top() as u32..area.bottom() as u32 {
        for x in area.left() as u32..area.right() as u32 {
            if a.get_pixel(x, y) != b.get_pixel(x, y) {
                let p = Pos2::new(x as f32, y as f32);
                let one = Rect::from_min_max(p, p);
                found = Some(found.map_or(one, |r| r.union(one)));
            }
        }
    }
    found
}

/// The window's frame with the part eraser of size `size` on and the pointer at the slide's
/// centre, the slide holding no ink, and that slide and centre.
fn eraser_frame(
    name: &str,
    size: typeslides_viewer::settings::EraserSize,
) -> (image::RgbaImage, Pos2, Rect) {
    let (mut h, _, slide) = drawing(name);
    h.state_mut()
        .viewer
        .change_settings(|s| s.eraser_size = size);
    run_h(&mut h, Command::Product(ViewerCommand::PartEraser));
    h.event(Event::PointerMoved(slide.center()));
    h.run();
    (
        h.render().expect("the frame renders"),
        slide.center(),
        slide,
    )
}

/// While an eraser is on, the pointer over the slide draws a circle as wide as the eraser
/// reaches, wider for a larger eraser, whether the slide holds ink or not.
#[test]
fn the_part_eraser_shows_a_circle_of_its_reach_around_the_pointer() {
    let (small, at, slide) = eraser_frame("rules-a-eraser-small", EraserSize::Small);
    let (large, _, _) = eraser_frame("rules-a-eraser-large", EraserSize::Large);
    // The two frames differ by the two rings only: the larger ring's box is the whole difference.
    let both = differing(&small, &large, slide).expect("the rings differ");
    assert!(
        both.center().distance(at) < 2.0,
        "centred on the pointer: {both:?} at {at:?}"
    );
    // The large ring's diameter is twice its reach (18) and a line; the small one is inside it.
    assert!(
        (both.width() - 2.0 * 18.0).abs() < 4.0 && (both.width() - both.height()).abs() < 2.0,
        "a round ring as wide as the large reach: {both:?}"
    );
}
