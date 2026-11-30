//! Rules of editing the ink a slide holds (viewer.md 「보기」 잉크 편집).

mod support;

use egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_viewer::AppCore;
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::ViewerCommand;
use slideglance_viewer::dispatch::DispatchCore;
use support::Framed;
use support::draw::{drawing, run, traces, until};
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

/// The brushes of the first slide's strokes, colour and width, in order.
fn brushes(h: &Harness<'static, Framed>) -> Vec<([u8; 3], f64)> {
    h.state().viewer.presentation().map_or_else(Vec::new, |d| {
        slideglance_render::slide_inks(d, 0)
            .iter()
            .flat_map(|p| p.traces.iter().map(|t| (t.brush.color, t.brush.width)))
            .collect()
    })
}

/// Two strokes drawn in the normal view, both picked, the ink menu open on them.
fn two_picked(name: &str) -> Harness<'static, Framed> {
    let (mut h, _, slide) = drawing(name);
    drag(&mut h, &line(slide, 0.2, 0.6, 0.3));
    drag(&mut h, &line(slide, 0.2, 0.6, 0.6));
    until(&mut h, |v| traces(v) == [2]);
    support::settle(&mut h, |s| &s.viewer);
    run(&mut h, Command::Product(ViewerCommand::PenOff));
    let on = |y: f32| slide.min + vec2(0.4 * slide.width(), (y + 0.002) * slide.height());
    press(&mut h, on(0.3), Modifiers::NONE);
    press(&mut h, on(0.6), Modifiers::SHIFT);
    assert!(
        h.state()
            .viewer
            .enabled(Command::Product(ViewerCommand::DeleteInk)),
        "picked"
    );
    // Between the strokes, inside the box around both: the picking stays.
    secondary_press(&mut h, on(0.45));
    h
}

/// Steps the window until `done` holds of the first slide's brushes.
fn wait(h: &mut Harness<'static, Framed>, what: &str, done: impl Fn(&[([u8; 3], f64)]) -> bool) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !done(&brushes(h)) {
        assert!(std::time::Instant::now() < end, "{what}");
        std::thread::sleep(std::time::Duration::from_millis(5));
        let ctx = h.ctx.clone();
        h.state_mut().viewer.logic(&ctx);
        h.step();
    }
    h.run();
}

/// A colour given to picked strokes changes every picked stroke in one edit: one undo takes it
/// back on both.
#[test]
fn a_colour_given_to_picked_strokes_is_one_edit() {
    let mut h = two_picked("rules-ink-recolour");
    let start = brushes(&h);
    assert_eq!(start.len(), 2);
    h.get_by_label("파랑").click();
    h.run();
    wait(&mut h, "the colour never landed", |b| {
        b.len() == 2 && b.iter().all(|x| x.0 != start[0].0)
    });
    let now = brushes(&h);
    assert_eq!(now[0].0, now[1].0, "one colour on both strokes");
    assert_eq!(now[0].1, start[0].1, "the colour leaves the width");
    run(&mut h, Command::Product(ViewerCommand::UndoInk));
    wait(&mut h, "one undo did not take the colour back", |b| {
        b == start.as_slice()
    });
}

/// A width given to picked strokes changes every picked stroke in one edit: one undo takes it
/// back on both.
#[test]
fn a_width_given_to_picked_strokes_is_one_edit() {
    let mut h = two_picked("rules-ink-rewidth");
    let start = brushes(&h);
    assert_eq!(start.len(), 2);
    h.get_by_label("굵게").click();
    h.run();
    wait(&mut h, "the width never landed", |b| {
        b.len() == 2 && b.iter().all(|x| x.1 != start[0].1)
    });
    let now = brushes(&h);
    assert_eq!(now[0].1, now[1].1, "one width on both strokes");
    assert_eq!(now[0].0, start[0].0, "the width leaves the colour");
    run(&mut h, Command::Product(ViewerCommand::UndoInk));
    wait(&mut h, "one undo did not take the width back", |b| {
        b == start.as_slice()
    });
}

/// The x of the last point of the first slide's first stroke, in EMU, and its bounding box's
/// right-bottom corner as shares of the slide.
fn far_end(h: &Harness<'static, Framed>) -> Option<(f64, f64, f64)> {
    let d = h.state().viewer.presentation()?;
    let inks = slideglance_render::slide_inks(d, 0);
    let points = &inks.first()?.traces.first()?.points;
    let x = points.iter().map(|p| p.x).fold(f64::MIN, f64::max);
    let y = points.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    Some((points.last()?.x, x / 12_192_000.0, y / 6_858_000.0))
}

/// Dragging a size handle of the picked box sizes the stroke, and the release is one edit: one
/// undo gives the stroke its size back.
#[test]
fn sizing_picked_strokes_is_one_edit_at_the_release() {
    let (mut h, _, slide) = drawing("rules-ink-resize");
    drag(&mut h, &line(slide, 0.2, 0.5, 0.3));
    until(&mut h, |v| traces(v) == [1]);
    support::settle(&mut h, |s| &s.viewer);
    run(&mut h, Command::Product(ViewerCommand::PenOff));
    let on_stroke = slide.min + vec2(0.35 * slide.width(), 0.302 * slide.height());
    press(&mut h, on_stroke, Modifiers::NONE);
    assert!(
        h.state()
            .viewer
            .enabled(Command::Product(ViewerCommand::DeleteInk)),
        "picked"
    );
    let (start, fx, fy) = far_end(&h).expect("a stroke");
    let corner = slide.min + vec2(fx as f32 * slide.width(), fy as f32 * slide.height());
    let to = corner + vec2(80.0, 40.0);
    // Short first steps: the drag threshold is crossed gradually here.
    drag(
        &mut h,
        &[
            corner,
            corner + vec2(3.0, 1.0),
            corner + vec2(6.5, 2.0),
            corner + vec2(40.0, 20.0),
            to,
        ],
    );
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while far_end(&h).is_some_and(|f| f.0 == start) {
        assert!(std::time::Instant::now() < end, "the size never landed");
        std::thread::sleep(std::time::Duration::from_millis(5));
        let ctx = h.ctx.clone();
        h.state_mut().viewer.logic(&ctx);
        h.step();
    }
    assert!(far_end(&h).unwrap().0 > start, "the stroke grew");
    run(&mut h, Command::Product(ViewerCommand::UndoInk));
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while far_end(&h).is_some_and(|f| f.0 != start) {
        assert!(
            std::time::Instant::now() < end,
            "one undo did not take the size back"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
        let ctx = h.ctx.clone();
        h.state_mut().viewer.logic(&ctx);
        h.step();
    }
}

/// While the pen is on the pointer over the slide is a crosshair; with the tool off it is not.
#[test]
fn the_pointer_over_the_slide_is_a_crosshair_while_the_pen_is_on() {
    let (mut h, _, slide) = drawing("rules-ink-crosshair");
    let over = slide.center();
    h.event(Event::PointerMoved(over));
    h.step();
    assert_eq!(
        h.output().platform_output.cursor_icon,
        egui::CursorIcon::Crosshair,
        "the pen is on"
    );
    run(&mut h, Command::Product(ViewerCommand::PenOff));
    h.event(Event::PointerMoved(over + vec2(3.0, 0.0)));
    h.step();
    assert_ne!(
        h.output().platform_output.cursor_icon,
        egui::CursorIcon::Crosshair,
        "the tool is off"
    );
}

/// A drag whose first move is far from the press still grabs what the press was on: the size
/// handle sizes, however long the frame that batched the first move.
#[test]
fn a_handle_is_grabbed_where_the_button_went_down_whatever_the_first_move() {
    let (mut h, _, slide) = drawing("rules-ink-far-first-move");
    drag(&mut h, &line(slide, 0.2, 0.5, 0.3));
    until(&mut h, |v| traces(v) == [1]);
    support::settle(&mut h, |s| &s.viewer);
    run(&mut h, Command::Product(ViewerCommand::PenOff));
    let on_stroke = slide.min + vec2(0.35 * slide.width(), 0.302 * slide.height());
    press(&mut h, on_stroke, Modifiers::NONE);
    let (start, fx, fy) = far_end(&h).expect("a stroke");
    let corner = slide.min + vec2(fx as f32 * slide.width(), fy as f32 * slide.height());
    drag(&mut h, &[corner, corner + vec2(80.0, 40.0)]);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while far_end(&h).is_some_and(|f| f.0 == start) {
        assert!(std::time::Instant::now() < end, "the size never landed");
        std::thread::sleep(std::time::Duration::from_millis(5));
        let ctx = h.ctx.clone();
        h.state_mut().viewer.logic(&ctx);
        h.step();
    }
    assert!(far_end(&h).unwrap().0 > start, "the stroke grew");
}
