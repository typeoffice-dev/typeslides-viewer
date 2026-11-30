//! A slide that waits for faces of the app font set still on their way, as the web viewer
//! fetches them: the status line says it was not drawn while it waits, and once the faces have
//! arrived and the slide is drawn with them, it says so no more.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use egui::{Context, RawInput, Rect, pos2, vec2};
use slideglance_doc::ENTRY;
use slideglance_doc::read_folder;
use slideglance_font::{AppFonts, ArrivingSource};
use slideglance_session::SlidesSession;
use slideglance_viewer::AppCore;
use slideglance_viewer::{Viewer, keys};
use typecore_doc::Files;
use typecore_l10n::Key;
use typecore_session::Session;

fn font_dir() -> PathBuf {
    std::env::var_os("SLIDEGLANCE_FONTS").map(PathBuf::from).expect(
        "SLIDEGLANCE_FONTS names the app font set; run slideglance-builder's scripts/fetch-fonts.py",
    )
}

/// The canvas's test deck set in Calibri (Carlito in the app set), which a set holding only
/// the first last-resort face draws only once Carlito has arrived.
fn deck() -> Files {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck");
    let mut files = read_folder(&root).unwrap();
    files.retain(|path, _| !path.starts_with("fonts/"));
    let theme = String::from_utf8(files["theme.ts"].clone()).unwrap();
    assert!(theme.contains("Slideglance Test Mtx Sample"));
    let theme = theme.replace("Slideglance Test Mtx Sample", "Calibri");
    files.insert("theme.ts".to_string(), theme.into_bytes());
    files
}

fn frame(ctx: &Context, viewer: &mut Viewer) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| viewer.show(ui));
    output.textures_delta.clear();
}

/// Frames until the canvas's drawing threads drew, or failed to draw, every picture the frames
/// ask for, and one more, which shows what they answered.
fn drawn(ctx: &Context, viewer: &mut Viewer) {
    let end = Instant::now() + Duration::from_secs(120);
    frame(ctx, viewer);
    while viewer.canvas().cache().ahead_count() != (0, 0) {
        assert!(Instant::now() < end, "the slides were never drawn");
        sleep(Duration::from_millis(5));
        frame(ctx, viewer);
    }
    frame(ctx, viewer);
}

/// The key of the reason the status line gives for the slide it names.
fn reason(v: &Viewer) -> Option<Key> {
    v.slide_problem().map(|m| m.key)
}

#[test]
fn the_status_line_stops_saying_a_slide_waits_once_it_is_drawn() {
    let dir = font_dir();
    let source = ArrivingSource::new();
    let first = "LiberationSans-Regular.ttf";
    source.insert(first, Arc::new(std::fs::read(dir.join(first)).unwrap()));
    let fonts = Arc::new(AppFonts::new(source.clone()).unwrap());
    let mut v = Viewer::new(Session::view_files(deck(), ENTRY, Some(Arc::clone(&fonts))));
    let ctx = Context::default();
    drawn(&ctx, &mut v);
    assert_eq!(
        reason(&v),
        Some(keys::VIEWER_SLIDE_FAILED),
        "slide 1 waits for Carlito"
    );
    assert_eq!(v.message(), None);

    let mut rounds = 0;
    while !fonts.pending().is_empty() {
        rounds += 1;
        assert!(
            rounds < 10,
            "faces keep being asked for: {:?}",
            fonts.pending()
        );
        for file in fonts.pending() {
            source.insert(
                file.clone(),
                Arc::new(std::fs::read(dir.join(&file)).unwrap()),
            );
        }
        v.faces_arrived();
        drawn(&ctx, &mut v);
    }
    assert_eq!(
        reason(&v),
        None,
        "slide 1 is drawn with the faces that arrived"
    );
    assert_eq!(v.message(), None);
}
