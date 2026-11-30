//! A viewed PPTX file saved so that it cannot be imported again keeps the slides imported last,
//! raises no bar, and says why in the app's log (viewer.md 「상태와 문구」 PPTX).
//!
//! The logger is installed once a process, so this file holds one test.
#![cfg(not(target_arch = "wasm32"))]

mod support;

use std::time::{Duration, Instant};

use egui::{Context, RawInput, Rect, pos2, vec2};
use slideglance_viewer::AppCore;
use slideglance_viewer::Viewer;
use slideglance_viewer::app_data::VIEWER;
use slideglance_viewer::hosts::HostsCore;
use slideglance_viewer::opening::OpeningCore;
use support::{pptx_in, scratch, viewer_in};
use typecore_app::app_log::{AppLog, log_file};

fn frame(ctx: &Context, v: &mut Viewer) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        v.logic(ui.ctx());
        v.show(ui);
    });
    output.textures_delta.clear();
}

#[test]
fn a_pptx_that_cannot_be_imported_again_keeps_its_slides_and_says_why_in_the_log_only() {
    let dir = scratch("rules-b-applog");
    let log = AppLog::install_bounded(&VIEWER, &dir.join("app-data"), 1 << 20).unwrap();
    let file = pptx_in(&dir, "deck.pptx");
    let ctx = Context::default();
    let mut v = viewer_in(&dir);
    v.open_path(&file);
    support::opened(&mut v);
    let slides = support::slides(&v);
    assert!(slides > 0);
    std::fs::write(&file, b"not a package").unwrap();
    let end = Instant::now() + Duration::from_secs(60);
    let read = |log: &AppLog| {
        log.flush();
        std::fs::read_to_string(log.dir().join(log_file(&VIEWER))).unwrap_or_default()
    };
    // A PPTX file saved again waits for 「새로 고침」 before it is read again.
    while !v.refresh_waiting() {
        assert!(Instant::now() < end, "the change was never noticed");
        frame(&ctx, &mut v);
        std::thread::sleep(Duration::from_millis(20));
    }
    v.apply_refresh();
    while !read(&log).contains("could not be imported again") {
        assert!(Instant::now() < end, "the log never said it");
        frame(&ctx, &mut v);
        std::thread::sleep(Duration::from_millis(20));
    }
    for _ in 0..10 {
        frame(&ctx, &mut v);
    }
    assert_eq!(support::slides(&v), slides, "the slides imported last stay");
    assert!(
        v.bar().is_none(),
        "no bar: {:?}",
        v.bar().map(|b| b.message.key)
    );
    assert_eq!(v.open_refusal(), None);
}
