//! The slide show as the show tests drive it: the frames' presentation shown on its third
//! slide, a command run, the pointer moved and pressed, and a key typed.

use egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2};
use egui_kittest::Harness;
use slideglance_viewer::commands::Command;
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::{View, Viewer};
use typecore_l10n::Language;

use super::{Framed, deck_in, framed, framed_stepping, scratch, settle, viewer_in};

/// The reference display the frames draw (viewer.md 「치수」), with the margin kittest leaves.
pub const FRAME_SCREEN: (f32, f32) = (2576.0, 1456.0);

/// The frames' presentation's show on its third slide, settled.
pub fn show(name: &str) -> Harness<'static, Framed> {
    show_in(name, FRAME_SCREEN, 0.25, 2)
}

/// The frames' presentation's show on its slide `at` (0-based) in a window of `size`, every
/// step of its clock `step` seconds, settled.
pub fn show_in(name: &str, size: (f32, f32), step: f32, at: usize) -> Harness<'static, Framed> {
    let dir = scratch(name);
    let deck = super::frame_deck(&dir, "deck");
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&deck);
    super::opened(&mut viewer);
    let mut h = framed_stepping(viewer, Language::Korean, size, step);
    settle(&mut h, |s| &s.viewer);
    h.state_mut().viewer.go_to(at);
    h.state_mut().viewer.set_view(View::Show);
    settle(&mut h, |s| &s.viewer);
    assert_eq!(h.state().viewer.showing(), Some(at));
    h
}

/// Runs `command` and settles: the pictures the command asks for land over frames a run would
/// count against its limit.
pub fn run(h: &mut Harness<'static, Framed>, command: Command) {
    let ctx = h.ctx.clone();
    assert!(h.state_mut().viewer.run(&ctx, command), "{command:?} ran");
    settle(h, |s| &s.viewer);
}

/// Moves the pointer to `at`, so the show tools bar shows.
pub fn point(h: &mut Harness<'static, Framed>, at: Pos2) {
    h.event(Event::PointerMoved(pos2(at.x - 3.0, at.y)));
    h.step();
    h.event(Event::PointerMoved(at));
    h.run();
}

pub fn press(h: &mut Harness<'static, Framed>, at: Pos2, pressed: bool) {
    h.event(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    h.step();
}

pub fn viewer<'h>(h: &'h Harness<'static, Framed>) -> &'h Viewer {
    &h.state().viewer
}

pub fn key(h: &mut Harness<'static, Framed>, key: Key) {
    h.key_press(key);
    h.run();
}

/// The window of [`long_show`].
const LONG_SCREEN: (f32, f32) = (1280.0, 720.0);

/// The canvas's test deck with its three slides copied eight times under their own keys, 24
/// slides: six rows of the grid, more than a 720 point screen holds. Each copy stands where the
/// slide it copies stands, so every third slide is hidden.
pub fn long_show(name: &str, at: usize) -> Harness<'static, Framed> {
    let dir = scratch(name);
    let deck = deck_in(&dir, "deck");
    let mut imports = String::new();
    let mut slides = String::new();
    for copy in 0..8 {
        for (file, component, slide) in [
            ("words", "Words", "words"),
            ("columns", "Columns", "columns"),
            ("aside", "Aside", "hidden"),
        ] {
            let source = std::fs::read_to_string(deck.join(format!("slides/{file}.tsx"))).unwrap();
            let key = format!("key=\"{slide}\"");
            assert!(source.contains(&key), "{file} keys its slide");
            let renamed = source
                .replace(&key, &format!("key=\"{slide}-{copy}\""))
                .replace(
                    &format!("function {component}("),
                    &format!("function {component}{copy}("),
                );
            std::fs::write(deck.join(format!("slides/{file}{copy}.tsx")), renamed).unwrap();
            imports.push_str(&format!(
                "import {component}{copy} from \"./slides/{file}{copy}\";\n"
            ));
            slides.push_str(&format!("    <{component}{copy} />\n"));
        }
    }
    let entry = deck.join("deck.tsx");
    let source = std::fs::read_to_string(&entry).unwrap();
    let three = "    <Words />\n    <Columns />\n    <Aside />\n";
    assert!(source.contains(three));
    let source = source.replace(three, &slides).replacen(
        "import Words",
        &format!("{imports}import Words"),
        1,
    );
    std::fs::write(&entry, source).unwrap();
    // The harness settles on the start page first: the 24 slides' pictures landing would count
    // against its first run's frames.
    let mut h = framed(viewer_in(&dir), Language::Korean, LONG_SCREEN);
    h.state_mut().viewer.open_path(&deck);
    super::opened(&mut h.state_mut().viewer);
    settle(&mut h, |s| &s.viewer);
    assert_eq!(super::slides(&h.state().viewer), 24);
    h.state_mut().viewer.go_to(at);
    h.state_mut().viewer.set_view(View::Show);
    settle(&mut h, |s| &s.viewer);
    assert_eq!(h.state().viewer.showing(), Some(at));
    h
}
