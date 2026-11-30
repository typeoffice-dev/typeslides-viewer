//! A drag in the normal view starts where the button went down, however far the first move is
//! (viewer.md 「잉크 편집」).

mod support;

use egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use slideglance_viewer::AppCore;
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::ViewerCommand;
use slideglance_viewer::dispatch::DispatchCore;
use support::Framed;
use support::draw::{drawing, run, traces, until};
use support::pointer::{drag, line};

fn press(h: &mut Harness<'static, Framed>, at: Pos2) {
    h.event(Event::PointerMoved(at));
    h.run();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    h.run();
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

fn pump_until(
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
}

/// A size handle grabbed and dragged away in one big first move still sizes the stroke: the
/// drag starts at the press, not where the pointer stood when the first move arrived.
#[test]
fn a_size_handle_dragged_with_a_large_first_move_still_sizes_the_stroke() {
    let (mut h, _, slide) = drawing("rules-a-ink-press-handle");
    drag(&mut h, &line(slide, 0.2, 0.5, 0.3));
    until(&mut h, |v| traces(v) == [1]);
    support::settle(&mut h, |s| &s.viewer);
    run(&mut h, Command::Product(ViewerCommand::PenOff));
    press(
        &mut h,
        slide.min + vec2(0.35 * slide.width(), 0.302 * slide.height()),
    );
    assert!(
        h.state()
            .viewer
            .enabled(Command::Product(ViewerCommand::DeleteInk)),
        "picked"
    );
    let (start, fx, fy) = far_end(&h).expect("a stroke");
    let corner = slide.min + vec2(fx as f32 * slide.width(), fy as f32 * slide.height());
    drag(&mut h, &[corner, corner + vec2(80.0, 40.0)]);
    pump_until(&mut h, "the size never landed", |h| {
        far_end(h).is_some_and(|f| f.0 != start)
    });
    assert!(far_end(&h).unwrap().0 > start, "the stroke grew");
}

/// A picked stroke grabbed inside its box and dragged away in one big first move moves.
#[test]
fn a_picked_box_dragged_with_a_large_first_move_still_moves_the_strokes() {
    let (mut h, _, slide) = drawing("rules-a-ink-press-box");
    drag(&mut h, &line(slide, 0.2, 0.5, 0.3));
    until(&mut h, |v| traces(v) == [1]);
    support::settle(&mut h, |s| &s.viewer);
    run(&mut h, Command::Product(ViewerCommand::PenOff));
    let on = slide.min + vec2(0.35 * slide.width(), 0.302 * slide.height());
    press(&mut h, on);
    assert!(
        h.state()
            .viewer
            .enabled(Command::Product(ViewerCommand::DeleteInk)),
        "picked"
    );
    let (start, _, _) = far_end(&h).expect("a stroke");
    drag(&mut h, &[on, on + vec2(90.0, 50.0)]);
    pump_until(&mut h, "the move never landed", |h| {
        far_end(h).is_some_and(|f| f.0 != start)
    });
    assert!(far_end(&h).unwrap().0 > start, "the stroke moved right");
}
