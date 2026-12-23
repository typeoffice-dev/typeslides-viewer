//! The gestures a touch brings to a window whose main input is the pointer (viewer.md 「너비
//! 등급과 터치 배치」 입력 종류): a window takes them whatever its input kind is.

use crate::support;

use egui::{Event, TouchDeviceId, TouchId, TouchPhase, pos2, vec2};
use egui_kittest::Harness;
use support::touch::finger;
use support::{Framed, deck_in, framed_stepping, scratch, settle, viewer_in};
use typecore_app::opening::OpeningCore;
use typecore_l10n::Language;
use typecore_look::form::InputKind;

/// A pointer window over the test deck, frames 50 ms apart so a double press's two presses stand
/// within 0.3 seconds.
fn pointer_window(name: &str) -> Harness<'static, Framed> {
    let dir = scratch(name);
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&deck_in(&dir, "분기 보고"));
    support::opened(&mut viewer);
    let mut h = framed_stepping(viewer, Language::Korean, (1280.0, 800.0), 0.05);
    settle(&mut h, |s| &s.viewer);
    assert_eq!(h.state().viewer.form().input, InputKind::Pointer);
    h
}

/// Two fingers spread zoom the slide, a double press fits it again and a swipe left turns to
/// the next slide, in a window that takes its main input from the pointer.
#[test]
fn a_pointer_window_takes_the_touch_gestures() {
    let mut h = pointer_window("rules-touch-gestures");
    let centre = pos2(252.0 + (1280.0 - 252.0) / 2.0, 300.0);
    let fitted = h.state().viewer.canvas().zoom;
    let fingers = |h: &mut Harness<'static, Framed>, a: f32, phase: TouchPhase| {
        for (id, dx) in [(1, -a), (2, a)] {
            h.input_mut().events.push(Event::Touch {
                device_id: TouchDeviceId(1),
                id: TouchId(id),
                phase,
                pos: centre + vec2(dx, 0.0),
                force: None,
            });
        }
        h.input_mut().events.push(Event::PointerMoved(centre));
        h.step();
    };
    fingers(&mut h, 40.0, TouchPhase::Start);
    for a in [60.0, 80.0, 100.0, 120.0] {
        fingers(&mut h, a, TouchPhase::Move);
    }
    fingers(&mut h, 120.0, TouchPhase::End);
    h.run();
    assert_ne!(
        h.state().viewer.canvas().zoom,
        fitted,
        "two fingers spread zoom the slide"
    );
    for _ in 0..2 {
        finger(&mut h, centre, TouchPhase::Start);
        h.step();
        finger(&mut h, centre, TouchPhase::End);
        h.step();
    }
    h.run();
    assert_eq!(
        h.state().viewer.canvas().zoom,
        fitted,
        "a double press fits the slide"
    );
    finger(&mut h, centre, TouchPhase::Start);
    h.step();
    finger(&mut h, centre + vec2(-120.0, 0.0), TouchPhase::Move);
    h.step();
    finger(&mut h, centre + vec2(-120.0, 0.0), TouchPhase::End);
    h.run();
    assert_eq!(
        h.state().viewer.slide(),
        1,
        "a swipe left turns to the next slide"
    );
    assert_eq!(
        h.state().viewer.form().input,
        InputKind::Pointer,
        "the window stayed a pointer window"
    );
}

/// A window that crosses width classes and turns from landscape to portrait lays itself out
/// again from the same build: the presentation is the one the session built, and no slide is
/// drawn again (the canvas cache keeps its drawings).
#[test]
fn a_change_of_class_or_orientation_reuses_the_build_and_the_drawings() {
    let mut h = pointer_window("rules-touch-class");
    let deck = std::ptr::from_ref(h.state().viewer.presentation().expect("a deck"));
    let drawn = h.state().viewer.canvas().cache().work().drawn;
    assert!(drawn > 0, "the first window drew its slides");
    let mut classes = vec![h.state().viewer.form().width];
    for size in [
        (900.0, 800.0),
        (560.0, 800.0),
        (560.0, 900.0),
        (900.0, 560.0),
        (1280.0, 800.0),
    ] {
        h.set_size(vec2(size.0, size.1));
        settle(&mut h, |s| &s.viewer);
        let v = &h.state().viewer;
        classes.push(v.form().width);
        assert!(
            std::ptr::eq(v.presentation().expect("a deck"), deck),
            "{size:?}: the session's build was taken again"
        );
        assert_eq!(
            v.canvas().cache().work().drawn,
            drawn,
            "{size:?}: a slide was drawn again"
        );
    }
    classes.dedup();
    assert!(
        classes.len() >= 3,
        "the sizes crossed the classes: {classes:?}"
    );
}
