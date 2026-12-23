//! Rules of what a drawn stroke records (viewer.md 「보기」 펜 보조 기능): the pressure of each
//! point.

use crate::support;

use egui::{Event, Modifiers, PointerButton, Pos2, TouchDeviceId, TouchId, TouchPhase};
use egui_kittest::Harness;
use support::Framed;
use support::draw::{drawing, traces, until};
use support::pointer::{drag, line};

/// The pressures of the first slide's strokes, stroke by stroke.
fn pressures(h: &Harness<'static, Framed>) -> Vec<Vec<Option<f64>>> {
    h.state().viewer.presentation().map_or_else(Vec::new, |d| {
        typeslides_render::slide_inks(d, 0)
            .iter()
            .flat_map(|p| {
                p.traces
                    .iter()
                    .map(|t| t.points.iter().map(|q| q.pressure).collect())
            })
            .collect()
    })
}

/// A pen on the slide: each point of the path carries its own force. The events of a frame go
/// in together, as a window gives them.
fn pen(h: &mut Harness<'static, Framed>, points: &[Pos2], forces: &[f32]) {
    let frame = |h: &mut Harness<'static, Framed>, at: Pos2, phase: TouchPhase, force: f32| {
        let events = &mut h.input_mut().events;
        events.push(Event::Touch {
            device_id: TouchDeviceId(0),
            id: TouchId(1),
            phase,
            pos: at,
            force: Some(force),
        });
        events.push(Event::PointerMoved(at));
        if phase != TouchPhase::Move {
            events.push(Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed: phase == TouchPhase::Start,
                modifiers: Modifiers::NONE,
            });
        }
        h.step();
    };
    frame(h, points[0], TouchPhase::Start, forces[0]);
    let last = points.len() - 1;
    for i in 1..last {
        frame(h, points[i], TouchPhase::Move, forces[i]);
    }
    frame(h, points[last], TouchPhase::End, forces[last]);
    h.event(Event::PointerGone);
    h.run();
}

/// A pen that gives a pressure has each point's recorded, a pointer that gives none is recorded
/// at the mouse's value for every point.
#[test]
fn a_stroke_records_the_pressure_of_each_point_or_the_mouse_s() {
    let (mut h, _, slide) = drawing("rules-b-pressure");
    // A bowed path, which no hold at its end makes straight.
    let path: Vec<Pos2> = (0..=8)
        .map(|i| {
            let t = i as f32 / 8.0;
            slide.min
                + egui::vec2(
                    (0.2 + 0.4 * t) * slide.width(),
                    (0.3 + 0.2 * (t - 0.5) * (t - 0.5) * 4.0) * slide.height(),
                )
        })
        .collect();
    let forces: Vec<f32> = (0..path.len()).map(|i| 0.2 + 0.1 * i as f32).collect();
    pen(&mut h, &path, &forces);
    until(&mut h, |v| traces(v) == [1]);
    let mouse = 24_575.0 / 32_767.0;
    drag(&mut h, &line(slide, 0.2, 0.6, 0.7));
    until(&mut h, |v| traces(v).iter().sum::<usize>() == 2);
    let all = pressures(&h);
    assert_eq!(all.len(), 2, "{all:?}");
    let pen = &all[0];
    assert!(pen.len() >= 3, "{all:?}");
    let seen: Vec<f64> = pen
        .iter()
        .map(|p| p.expect("a pen's point has one"))
        .collect();
    assert!(
        seen.windows(2).all(|w| w[1] >= w[0]) && seen.last() > seen.first(),
        "the pressures follow the pen's: {seen:?}"
    );
    assert!(
        seen.iter()
            .all(|p| (0.0..=1.0).contains(p) && (p - mouse).abs() > 1e-3),
        "and are not the mouse's: {seen:?}"
    );
    let mouse_stroke = &all[1];
    assert!(
        mouse_stroke
            .iter()
            .all(|p| p.is_some_and(|p| (p - mouse).abs() < 1e-3)),
        "a mouse's points are recorded at its value: {mouse_stroke:?}"
    );
}
