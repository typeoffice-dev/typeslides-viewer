//! The viewer over the canvas's test deck: the find across slides, frames drawn with no
//! window, and the watch drained at the canvas's cadence.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{Context, RawInput, Rect, pos2, vec2};
use slideglance_doc::ENTRY;
use slideglance_font::{AppFonts, MemorySource};
use slideglance_session::{DRAIN_INTERVAL, Session};
use slideglance_viewer::Viewer;

fn deck_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck")
}

fn app() -> Arc<AppFonts> {
    Arc::new(AppFonts::new(MemorySource::new()).unwrap())
}

fn viewer() -> Viewer {
    let files = slideglance_doc::read_folder(&deck_folder()).unwrap();
    Viewer::new(Session::view_files(files, ENTRY, Some(app())))
}

fn frame(ctx: &Context, viewer: &mut Viewer) {
    frame_at(ctx, viewer, Instant::now());
}

fn frame_at(ctx: &Context, viewer: &mut Viewer, now: Instant) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        viewer.logic_at(ui.ctx(), now);
        viewer.show(ui);
    });
    // No screen takes the pictures uploaded.
    output.textures_delta.clear();
}

#[test]
fn the_find_marks_every_hit_on_the_slide_shown_and_walks_them_across_slides() {
    let mut v = viewer();
    assert_eq!(v.slide(), 0);
    v.search("column");
    let (hits, shown) = v.hits();
    assert_eq!(hits.len(), 2, "{hits:?}");
    assert!(hits.iter().all(|h| h.slide == 1 && !h.boxes.is_empty()));
    assert_eq!(shown, Some(0));
    assert_eq!(v.slide(), 1, "the first hit's slide is shown");
    let marked: usize = hits.iter().map(|h| h.boxes.len()).sum();
    assert_eq!(v.canvas().highlights.len(), marked);

    v.next_hit(true);
    assert_eq!(v.hits().1, Some(1));
    v.next_hit(true);
    assert_eq!(v.hits().1, Some(0), "past the last hit, the first");
    v.go_to(0);
    assert!(
        v.canvas().highlights.is_empty(),
        "no hit on the first slide"
    );

    v.search("Sales");
    assert_eq!(v.hits().0.len(), 1);
    assert_eq!(v.slide(), 0);
    v.search("nowhere in the deck");
    assert!(v.hits().0.is_empty());
    assert!(v.canvas().highlights.is_empty());
}

#[test]
fn frames_draw_the_slide_and_its_list_within_the_canvas_bounds() {
    let ctx = Context::default();
    let mut v = viewer();
    for round in 0..30 {
        v.go_to(round % 2);
        frame(&ctx, &mut v);
        assert_eq!(v.message(), None);
        let cache = v.canvas().cache();
        assert!(cache.drawn_count() <= slideglance_canvas::DRAWN_LIMIT);
        assert!(cache.pictures().1 <= slideglance_canvas::PICTURE_BUDGET);
    }
    // The slide shown and the list's two slides.
    assert!(
        v.canvas().cache().pictures().0 >= 3,
        "{:?}",
        v.canvas().cache().pictures()
    );
    v.go_to(usize::MAX);
    assert_eq!(v.slide(), 1, "kept within the deck");
}

/// A copy of the canvas's test deck in a folder of its own.
fn deck_copy(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if root.exists() {
        std::fs::remove_dir_all(&root).unwrap();
    }
    for (path, bytes) in slideglance_doc::read_folder(&deck_folder()).unwrap() {
        let file = root.join(&path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, bytes).unwrap();
    }
    root
}

/// Waits until the session's watch holds a change, at most five seconds.
fn until_reported(v: &Viewer) {
    let start = Instant::now();
    while v.session().unwrap().watch_pending() == Some(0) {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "the watch reported nothing"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_change_the_writer_makes_is_drained_at_the_canvas_cadence_and_shown() {
    let root = deck_copy("viewer-watch");
    let ctx = Context::default();
    let mut v = Viewer::new(Session::view(&root, Some(app())).unwrap());
    let start = Instant::now();
    frame_at(&ctx, &mut v, start);
    v.search("fell");
    assert!(v.hits().0.is_empty());

    let file = root.join("slides/words.tsx");
    let source = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, source.replace("Costs held.", "Costs fell.")).unwrap();
    until_reported(&v);
    let half = DRAIN_INTERVAL / 2;
    let key = v.session().unwrap().built().unwrap().deck.slides[0]
        .key
        .clone();
    frame_at(&ctx, &mut v, start + half);
    assert!(
        v.canvas().cache().holds_drawing(&key),
        "the slide shown is kept"
    );
    assert_ne!(
        v.session().unwrap().watch_pending(),
        Some(0),
        "a frame within DRAIN_INTERVAL of the last drain leaves the watch alone"
    );
    v.search("fell");
    assert!(v.hits().0.is_empty(), "not taken yet");
    frame_at(&ctx, &mut v, start + DRAIN_INTERVAL);
    assert_eq!(v.session().unwrap().watch_pending(), Some(0));
    // The slide's drawing was kept before the change; the hit is on the one drawn after it.
    v.search("fell");
    assert_eq!(v.hits().0.len(), 1, "the writer's change is shown");

    std::fs::write(&file, source.replace("Costs held.", "Costs rose.")).unwrap();
    until_reported(&v);
    frame_at(&ctx, &mut v, start + DRAIN_INTERVAL + half);
    assert_ne!(v.session().unwrap().watch_pending(), Some(0));
    frame_at(&ctx, &mut v, start + DRAIN_INTERVAL * 2);
    assert_eq!(v.session().unwrap().watch_pending(), Some(0));
    v.search("rose");
    assert_eq!(v.hits().0.len(), 1);
}
