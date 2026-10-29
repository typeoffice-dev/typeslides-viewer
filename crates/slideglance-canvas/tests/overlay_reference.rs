//! Edit mode's overlay drawn in the default style over a selected element, compared with the
//! reference picture of it (`tests/snapshots/overlay_default.png`).

mod common;
mod harness;

use egui::Modifiers;
use harness::{click, elements, harness, off_words};
use slideglance_canvas::Mode;

#[test]
fn default_overlay_matches_its_reference() {
    let mut h = harness(Mode::Edit);
    h.run();
    let key = elements(h.state())[0].0.clone();
    let at = off_words(h.state(), &key);
    click(&mut h, at, Modifiers::NONE);
    h.run();
    assert!(
        !h.state().overlay.handles.is_empty(),
        "one element is selected"
    );
    h.snapshot("overlay_default");
}
