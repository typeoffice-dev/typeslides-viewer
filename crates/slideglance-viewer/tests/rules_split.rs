//! A drag is the same however its events are divided into frames: a slow frame takes a press, its
//! moves and its release together, a quick one takes them one by one, and the cuts in between fall
//! anywhere. Every division of one drag's events into frames is tried with each drawing tool, and
//! the stroke, the erasure or the pick that results does not depend on it.

#[path = "../../typecore-look/tests/common/pseudo.rs"]
mod pseudo;
mod support;

use egui::{Event, Modifiers, Pos2, Rect, vec2};
use egui_kittest::Harness;
use slideglance_viewer::Viewer;
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::ViewerCommand;
use slideglance_viewer::dispatch::DispatchCore;
use support::Framed;
use support::draw::{drawing, run, until};
use support::pointer::{button, drag};

/// Points through a drag at the share `y` of the slide's height, from the share `x0` to `x1` of
/// its width.
fn path(slide: Rect, x0: f32, x1: f32, y: f32, n: usize) -> Vec<Pos2> {
    (0..n)
        .map(|i| {
            let x = x0 + (x1 - x0) * i as f32 / (n - 1) as f32;
            slide.min
                + vec2(
                    x * slide.width(),
                    (y + 0.004 * (i % 2) as f32) * slide.height(),
                )
        })
        .collect()
}

/// The events of a drag through `points`: its press, its moves and its release.
fn events(points: &[Pos2]) -> Vec<Event> {
    let mut all = vec![button(points[0], true)];
    all.extend(points[1..].iter().map(|p| Event::PointerMoved(*p)));
    all.push(button(points[points.len() - 1], false));
    all
}

/// Gives `drag`'s events to the window with a frame after the event `i` whenever bit `i` of `cuts`
/// is set; the pointer first rests on the start for a frame, as it does before a press.
fn divided(h: &mut Harness<'static, Framed>, points: &[Pos2], cuts: u32) {
    h.event(Event::PointerMoved(points[0]));
    h.run();
    let drag = events(points);
    for (i, event) in drag.iter().enumerate() {
        h.input_mut().events.push(event.clone());
        if i + 1 == drag.len() || cuts & (1 << i) != 0 {
            h.step();
        }
    }
    h.run();
}

/// The number of points of each trace of the first slide's ink, in order.
fn trace_points(v: &Viewer) -> Vec<usize> {
    v.presentation().map_or_else(Vec::new, |d| {
        slideglance_render::slide_inks(d, 0)
            .iter()
            .flat_map(|part| part.traces.iter().map(|t| t.points.len()))
            .collect()
    })
}

#[test]
fn a_pen_stroke_is_the_same_however_its_events_fall_into_frames() {
    let (mut h, _, slide) = drawing("split-pen");
    let n = 5;
    let gaps = n + 1;
    let mut failures = Vec::new();
    for cuts in 0..(1u32 << gaps) {
        let before = trace_points(&h.state().viewer).len();
        let y = 0.1 + 0.025 * (cuts % 32) as f32;
        divided(&mut h, &path(slide, 0.2, 0.8, y, n), cuts);
        let settled = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            until(&mut h, |v| trace_points(v).len() > before);
        }));
        if settled.is_err() {
            failures.push(format!("cuts {cuts:06b}: no stroke"));
            break;
        }
        let kept = *trace_points(&h.state().viewer).last().unwrap();
        if kept < n - 1 {
            failures.push(format!("cuts {cuts:06b}: {kept} of {n} points"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A stroke across the slide at the share `y`, drawn by the pen as a person draws it, then
/// `tool` picked up for the test to drive.
fn stroke_then(h: &mut Harness<'static, Framed>, slide: Rect, y: f32, tool: Command) {
    run(h, Command::Product(ViewerCommand::Pen));
    let before = trace_points(&h.state().viewer).len();
    drag(h, &path(slide, 0.2, 0.8, y, 7));
    until(h, |v| trace_points(v).len() > before);
    run(h, tool);
}

/// What a division of the eraser's drag across the stroke leaves, for each tool: the segment
/// eraser takes the crossed stroke whole, the part eraser cuts the stretch it passes over out of
/// it and leaves its two ends.
#[test]
fn an_eraser_takes_the_same_however_its_drag_falls_into_frames() {
    let mut failures = Vec::new();
    for (name, tool, net) in [
        (
            "split-segment",
            Command::Product(ViewerCommand::SegmentEraser),
            0usize,
        ),
        (
            "split-part",
            Command::Product(ViewerCommand::PartEraser),
            1usize,
        ),
    ] {
        let (mut h, _, slide) = drawing(name);
        for cuts in 0..8u32 {
            let y = 0.1 + 0.1 * cuts as f32;
            stroke_then(&mut h, slide, y, tool);
            let before = trace_points(&h.state().viewer).len();
            let across = [
                slide.min + vec2(0.5 * slide.width(), (y - 0.05) * slide.height()),
                slide.min + vec2(0.5 * slide.width(), y * slide.height()),
                slide.min + vec2(0.5 * slide.width(), (y + 0.05) * slide.height()),
            ];
            divided(&mut h, &across, cuts);
            let wanted = before - 1 + net;
            let settled = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                until(&mut h, |v| trace_points(v).len() == wanted);
            }));
            if settled.is_err() {
                failures.push(format!("{name} cuts {cuts:03b}: the stroke was not taken"));
                break;
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A lasso round a stroke picks it however its ring's events fall into frames.
#[test]
fn a_lasso_picks_what_it_surrounds_however_its_ring_falls_into_frames() {
    let (mut h, _, slide) = drawing("split-lasso");
    let mut failures = Vec::new();
    for cuts in 0..32u32 {
        let y = 0.1 + 0.025 * cuts as f32;
        stroke_then(&mut h, slide, y, Command::Product(ViewerCommand::InkSelect));
        let before = trace_points(&h.state().viewer).len();
        let at = |x: f32, dy: f32| slide.min + vec2(x * slide.width(), (y + dy) * slide.height());
        let ring = [
            at(0.15, -0.02),
            at(0.85, -0.02),
            at(0.85, 0.02),
            at(0.15, 0.02),
            at(0.151, -0.019),
        ];
        divided(&mut h, &ring, cuts);
        h.run();
        if !h
            .state()
            .viewer
            .enabled(Command::Product(ViewerCommand::DeleteInk))
        {
            failures.push(format!("cuts {cuts:05b}: nothing was picked"));
            break;
        }
        run(&mut h, Command::Product(ViewerCommand::DeleteInk));
        let gone = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            until(&mut h, |v| trace_points(v).len() < before);
        }));
        if gone.is_err() {
            failures.push(format!("cuts {cuts:05b}: the pick was not deleted"));
            break;
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A press carries the ⇧ it was made with: a platform that reports the modifier on the button
/// event and not as a change of the window's own state still adds the stroke to the picks.
#[test]
fn a_shift_press_adds_to_the_picks_by_the_modifier_it_carries() {
    let (mut h, _, slide) = drawing("split-shift");
    for y in [0.3, 0.6] {
        drag(&mut h, &path(slide, 0.2, 0.5, y, 7));
        let n = trace_points(&h.state().viewer).len();
        until(&mut h, |v| trace_points(v).len() >= n);
    }
    until(&mut h, |v| trace_points(v).len() == 2);
    run(&mut h, Command::Product(ViewerCommand::Draw));
    let at = |y: f32| slide.min + vec2(0.35 * slide.width(), (y + 0.002) * slide.height());
    for (y, modifiers) in [(0.3, Modifiers::NONE), (0.6, Modifiers::SHIFT)] {
        h.event(Event::PointerMoved(at(y)));
        h.run();
        h.event(Event::PointerButton {
            pos: at(y),
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers,
        });
        h.run();
        h.event(Event::PointerButton {
            pos: at(y),
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers,
        });
        h.run();
    }
    run(&mut h, Command::Product(ViewerCommand::DeleteInk));
    until(&mut h, |v| trace_points(v).is_empty());
}
