//! Waiting for the slides a window asks for.

use std::thread::sleep;
use std::time::{Duration, Instant};

use egui_kittest::Harness;
use slideglance_viewer::Viewer;

/// Steps `h` until the canvas's drawing threads drew every picture its frames ask for, then
/// runs it to rest: the screen as a person sees it once its slides are drawn.
pub fn settle<S>(h: &mut Harness<'_, S>, viewer: fn(&S) -> &Viewer) {
    let end = Instant::now() + Duration::from_secs(120);
    // One frame asks for the slides: a run would count the frames their landing wakes against
    // its limit, which a loaded machine passes.
    h.step();
    // The frame after the slide shown lands asks for the slides next to it.
    while viewer(h.state()).canvas().cache().ahead_count() != (0, 0) || {
        h.step();
        viewer(h.state()).canvas().cache().ahead_count() != (0, 0)
    } {
        assert!(Instant::now() < end, "the slides were never drawn");
        sleep(Duration::from_millis(5));
        h.step();
    }
    h.run();
}
