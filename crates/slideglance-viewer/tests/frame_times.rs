//! How long the UI thread's frames take while the slide list of the builder's feature deck
//! (203 slides) scrolls cold, from its first slide to its last: every frame's work in the
//! viewer, measured in this process (egui without a window, so without winit and the GPU).
//! The pictures are drawn by the canvas's threads; a frame only shows what has landed.
//!
//! Run in a release build, where the numbers mean something:
//!
//! ```sh
//! SLIDEGLANCE_FONTS=<app font set> cargo nextest run --release -p slideglance-viewer \
//!   --test frame_times --run-ignored only --no-capture
//! ```
#![cfg(not(target_arch = "wasm32"))]

use std::path::PathBuf;
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

#[path = "../../slideglance-canvas/tests/common/mod.rs"]
mod common;

use egui::{
    Context, Event, Modifiers, MouseWheelSource, MouseWheelUnit, RawInput, Rect, TouchPhase, Vec2,
    pos2, vec2,
};
use serde_json::Value;
use slideglance_doc::{DeckModel, ENTRY};
use slideglance_session::SlidesSession;
use slideglance_viewer::AppCore;
use slideglance_viewer::Viewer;
use typecore_session::Session;

/// The slowest frame allowed while the list scrolls, at the 95th percentile and at most: a
/// frame at 60 Hz is 16.7 ms.
const P95_BOUND: Duration = Duration::from_millis(17);
const MAX_BOUND: Duration = Duration::from_millis(50);

/// The window the frames are laid out in: viewer.md's 1600 by 1000.
const WINDOW: Vec2 = vec2(1600.0, 1000.0);

/// The builder checkout this workspace builds against (`cargo metadata`).
fn builder() -> PathBuf {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| env!("CARGO").to_string());
    let out = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--offline"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo metadata runs");
    let metadata: Value = serde_json::from_slice(&out.stdout).expect("cargo metadata is JSON");
    let manifest = metadata["packages"]
        .as_array()
        .and_then(|p| p.iter().find(|p| p["name"] == "slideglance-model"))
        .and_then(|p| p["manifest_path"].as_str())
        .expect("the workspace depends on slideglance-model");
    PathBuf::from(manifest)
        .ancestors()
        .nth(3)
        .expect("slideglance-model sits at crates/slideglance-model of the builder")
        .to_path_buf()
}

/// One frame with `events`, its time on the UI thread.
fn frame(ctx: &Context, viewer: &mut Viewer, time: f64, events: Vec<Event>) -> Duration {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), WINDOW)),
        time: Some(time),
        events,
        ..RawInput::default()
    };
    let start = Instant::now();
    let mut output = ctx.run_ui(input, |ui| viewer.show(ui));
    let took = start.elapsed();
    output.textures_delta.clear();
    took
}

/// The `p`th percentile of `times`.
fn percentile(times: &mut [Duration], p: f64) -> Duration {
    times.sort();
    times[((times.len() - 1) as f64 * p).round() as usize]
}

#[test]
#[ignore = "a measurement: run in a release build"]
fn scrolling_the_cold_slide_list_keeps_every_frame_short() {
    let deck = builder().join("testing/feature-deck/deck");
    let files = slideglance_doc::read_folder(&deck).unwrap();
    let session = Session::view_files(files, ENTRY, Some(common::app_fonts()));
    let count = DeckModel::of(session.built().expect("the feature deck builds"))
        .deck
        .slides
        .len();
    let mut viewer = Viewer::new(session);
    let ctx = Context::default();
    let mut time = 0.0;
    // The first screen lands before the list moves, as it does while a person looks at it.
    let end = Instant::now() + Duration::from_secs(120);
    frame(&ctx, &mut viewer, time, Vec::new());
    while viewer.canvas().cache().ahead_count() != (0, 0) {
        assert!(Instant::now() < end, "the first screen was never drawn");
        sleep(Duration::from_millis(5));
        time += 1.0 / 60.0;
        frame(&ctx, &mut viewer, time, Vec::new());
    }
    // The pointer over the list, a wheel step a frame at 60 frames a second, more steps than
    // the list is long: 203 previews of about 150 points.
    let over = pos2(120.0, 500.0);
    let mut times = Vec::new();
    let started = Instant::now();
    frame(&ctx, &mut viewer, time, vec![Event::PointerMoved(over)]);
    for _ in 0..(count * 150 / 40 + 60) {
        let wheel = Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, -40.0),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        };
        time += 1.0 / 60.0;
        let took = frame(&ctx, &mut viewer, time, vec![wheel]);
        times.push(took);
        // A frame that took less than its 16.7 ms waits out the rest, as a display does.
        if let Some(rest) = Duration::from_micros(16_667).checked_sub(took) {
            sleep(rest);
        }
    }
    let frames = times.len();
    let p50 = percentile(&mut times, 0.5);
    let p95 = percentile(&mut times, 0.95);
    let max = *times.last().unwrap();
    eprintln!(
        "{frames} frames over {count} slides in {:.1} s: median {p50:?}, 95th {p95:?}, max {max:?}",
        started.elapsed().as_secs_f64()
    );
    // Every preview came on the screen and was drawn once the list stood still.
    let end = Instant::now() + Duration::from_secs(120);
    while viewer.canvas().cache().ahead_count() != (0, 0) {
        assert!(Instant::now() < end, "the last screen was never drawn");
        sleep(Duration::from_millis(5));
        time += 1.0 / 60.0;
        frame(&ctx, &mut viewer, time, Vec::new());
    }
    let (pictures, _) = viewer.canvas().cache().pictures();
    assert!(pictures >= count, "{pictures} previews of {count} slides");
    assert!(p95 <= P95_BOUND, "95th percentile {p95:?}");
    assert!(max <= MAX_BOUND, "slowest frame {max:?}");
}
