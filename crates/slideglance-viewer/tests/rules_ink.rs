//! Rules of the ink a window holds (viewer.md 「상태의 소유와 한도」): picked ink is let go when
//! the window goes to another slide.

mod support;

use egui::vec2;
use slideglance_viewer::commands::Command;
use support::draw::{drawing, run, traces, until};
use support::pointer::{drag, line};
use support::show::viewer;

/// Picked ink is the window's for as long as it stands on the slide: going to another slide
/// lets it go, and coming back does not pick it again.
#[test]
fn picked_ink_is_let_go_when_the_window_goes_to_another_slide() {
    let (mut h, _, slide) = drawing("rules-ink-picked");
    drag(&mut h, &line(slide, 0.2, 0.6, 0.5));
    until(&mut h, |v| traces(v) == [1]);
    support::settle(&mut h, |s| &s.viewer);
    run(&mut h, Command::PenOff);
    let on_stroke = slide.min + vec2(0.4 * slide.width(), 0.5 * slide.height());
    h.hover_at(on_stroke);
    h.run();
    h.drag_at(on_stroke);
    h.drop_at(on_stroke);
    h.run();
    assert!(
        viewer(&h).enabled(Command::DeleteInk),
        "a press on the stroke picked it"
    );
    h.state_mut().viewer.go_to(1);
    support::settle(&mut h, |s| &s.viewer);
    assert!(!viewer(&h).enabled(Command::DeleteInk), "left on slide 1");
    h.state_mut().viewer.go_to(0);
    support::settle(&mut h, |s| &s.viewer);
    assert!(
        !viewer(&h).enabled(Command::DeleteInk),
        "coming back picks nothing again"
    );
}
