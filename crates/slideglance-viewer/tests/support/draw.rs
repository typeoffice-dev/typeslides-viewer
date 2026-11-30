//! The normal view's drawing as the drawing tests drive it: the test deck as a PPTX file, a
//! window with the pen on, the traces the presentation holds and what a stroke costs the frame.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::Rect;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_viewer::AppCore;
use slideglance_viewer::Viewer;
use slideglance_viewer::commands::Command;
use slideglance_viewer::commands::ViewerCommand;
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::hosts::HostsCore;
use slideglance_viewer::opening::OpeningCore;
use typecore_l10n::Language;
use typecore_look::tokens::window::WINDOW_BUTTONS_WIDTH;

use super::{Framed, framed, scratch, viewer_in};

/// The window of the frames (1600 × 1000 inside the margin kittest leaves).
pub const WINDOW: (f32, f32) = (1616.0, 1016.0);

/// A viewer showing the test deck's PPTX file, written into `name`'s scratch folder.
pub fn opened(name: &str) -> (Viewer, PathBuf) {
    let dir = scratch(name);
    let file = super::frame_pptx_in(&dir, "분기 보고.pptx");
    let mut v = viewer_in(&dir);
    v.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    v.open_path(&file);
    super::opened(&mut v);
    (v, file)
}

/// The traces of the presentation's first slide, part by part.
pub fn traces(v: &Viewer) -> Vec<usize> {
    v.presentation().map_or_else(Vec::new, |d| {
        slideglance_render::slide_inks(d, 0)
            .iter()
            .map(|p| p.traces.len())
            .collect()
    })
}

/// Steps the window until `done`, the session's thread answering.
pub fn until(h: &mut Harness<'static, Framed>, done: impl Fn(&Viewer) -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !done(&h.state().viewer) {
        let v = &h.state().viewer;
        assert!(
            Instant::now() < end,
            "the session never answered: traces {:?}, bar {:?}",
            traces(v),
            v.bar().map(|b| format!("{b:?}"))
        );
        std::thread::sleep(Duration::from_millis(5));
        // The app runs the viewer's logic beside its frames: the session's answers come there.
        let ctx = h.ctx.clone();
        h.state_mut().viewer.logic(&ctx);
        h.step();
    }
    h.run();
}

pub fn run(h: &mut Harness<'static, Framed>, command: Command) {
    let ctx = h.ctx.clone();
    assert!(h.state_mut().viewer.run(&ctx, command), "{command:?}");
    // The slides a command asks for land over frames a run would count against its limit.
    super::settle(h, |s| &s.viewer);
}

/// The slide on the screen before any tool is on, as the screen reader finds it.
pub fn slide_rect(h: &Harness<'static, Framed>) -> Rect {
    h.get_by_label("슬라이드 1").rect()
}

/// The normal view of the test deck with its slide drawn, the pen on.
pub fn drawing(name: &str) -> (Harness<'static, Framed>, PathBuf, Rect) {
    let (v, file) = opened(name);
    let mut h = framed(v, Language::Korean, WINDOW);
    super::settle(&mut h, |s| &s.viewer);
    let slide = slide_rect(&h);
    run(&mut h, Command::Product(ViewerCommand::Draw));
    assert!(
        h.state()
            .viewer
            .checked(Command::Product(ViewerCommand::Draw))
    );
    (h, file, slide)
}

/// How many pixels of the frame the pen's red covers within `s`.
pub fn red_in(h: &mut Harness<'static, Framed>, s: Rect) -> usize {
    let image = h.render().expect("the frame renders");
    let mut n = 0;
    for y in (s.top() as u32)..(s.bottom() as u32) {
        for x in (s.left() as u32)..(s.right() as u32) {
            let [r, g, b, _] = image.get_pixel(x, y).0;
            if r > 150 && g < 90 && b < 90 {
                n += 1;
            }
        }
    }
    n
}
