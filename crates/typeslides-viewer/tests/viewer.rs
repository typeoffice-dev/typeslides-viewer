//! The viewer over the canvas's test deck (three slides, the third hidden from the show,
//! notes on the first): the find across slides, frames drawn with no window, the watch
//! drained at the canvas's cadence, the slide show, reading and presenter views, the slide
//! sorter and the PDF export, with the slides each view draws counted.

use std::fs::File;
use std::io::{BufWriter, Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::common;
use crate::copy_rules;
use crate::drawn;

use drawn::texts;
use egui::{
    Context, Event, FullOutput, ImageData, Key, Modifiers, RawInput, Rect, TextureId, UiBuilder,
    ViewportCommand, ViewportId, pos2, vec2,
};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::font_store::readable_fonts;
use typecore_app::keys::APP_FONTS_NO_FACE;
use typecore_app::refusal::RefusalCore;
use typecore_canvas::{CacheWork, DRAWN_LIMIT, PICTURE_BUDGET};
use typecore_font::{AppFonts, ArrivingSource, DirectorySource, app_font_files};
use typecore_l10n::{Language, Localizer, Message};
use typecore_package::deferred::PackageOrigin;
use typecore_session::DRAIN_INTERVAL;
use typecore_session::Session;
use typeslides_doc::{DeckModel, ENTRY};
use typeslides_panels::FindPage;
use typeslides_session::SlidesSession;
use typeslides_viewer::SLIDES_TEXTS;
use typeslides_viewer::commands::{Command, ViewerCommand};
use typeslides_viewer::presenter::{DisplayHost, DisplayInfo};
use typeslides_viewer::{
    BROWSER_READ_LIMITS, DESKTOP_READ_LIMITS, READ_LIMITS, View, Viewer, clock, keys, resources,
};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

fn deck_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../typeslides-canvas/tests/deck")
}

fn app() -> Arc<AppFonts> {
    common::app_fonts()
}

fn viewer() -> Viewer {
    let files = typeslides_doc::read_folder(&deck_folder()).unwrap();
    Viewer::new(Session::view_files(files, ENTRY, Some(app())))
}

fn frame(ctx: &Context, viewer: &mut Viewer) -> FullOutput {
    frame_with(ctx, viewer, Instant::now(), 0.0, Vec::new())
}

fn frame_at(ctx: &Context, viewer: &mut Viewer, now: Instant) -> FullOutput {
    frame_with(ctx, viewer, now, 0.0, Vec::new())
}

/// One frame at the clock `now`, with egui's input time `time` and `events`.
fn frame_with(
    ctx: &Context,
    viewer: &mut Viewer,
    now: Instant,
    time: f64,
    events: Vec<Event>,
) -> FullOutput {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        time: Some(time),
        events,
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        viewer.logic_at(ui.ctx(), now);
        viewer.show(ui);
    });
    // No screen takes the pictures uploaded.
    output.textures_delta.clear();
    output
}

fn key(k: Key) -> Vec<Event> {
    vec![Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]
}

fn commands(output: &FullOutput) -> Vec<ViewportCommand> {
    output
        .viewport_output
        .values()
        .flat_map(|v| v.commands.iter().cloned())
        .collect()
}

fn work(v: &Viewer) -> CacheWork {
    v.canvas().cache().work()
}

/// Frames until the canvas's drawing threads drew every picture the frames ask for, the
/// slides next to the one shown included, which the frame after it lands asks for.
fn drawn(ctx: &Context, v: &mut Viewer) {
    drawn_at(ctx, v, Instant::now(), 0.0);
}

/// [`drawn`] with the clock at `now` and egui's input time at `time`.
fn drawn_at(ctx: &Context, v: &mut Viewer, now: Instant, time: f64) {
    let end = Instant::now() + Duration::from_secs(120);
    let idle = |v: &Viewer| v.canvas().cache().ahead_count() == (0, 0);
    let frame = |v: &mut Viewer| frame_with(ctx, v, now, time, Vec::new());
    frame(v);
    while !idle(v) || {
        frame(v);
        !idle(v)
    } {
        assert!(Instant::now() < end, "the slides were never drawn");
        sleep(Duration::from_millis(5));
        frame(v);
    }
}

#[test]
fn the_find_marks_every_hit_on_the_slide_shown_and_walks_them_across_slides() {
    let mut v = viewer();
    assert_eq!(v.slide(), 0);
    v.search("column");
    let (hits, shown) = v.hits();
    assert_eq!(hits.len(), 2, "{hits:?}");
    assert!(
        hits.iter()
            .all(|h| h.page == FindPage::Slide(1) && !h.boxes.is_empty())
    );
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
        assert!(cache.drawn_count() <= DRAWN_LIMIT);
        assert!(cache.pictures().1 <= PICTURE_BUDGET);
    }
    drawn(&ctx, &mut v);
    // The slide shown and the list's slides.
    assert!(
        v.canvas().cache().pictures().0 >= 3,
        "{:?}",
        v.canvas().cache().pictures()
    );
    v.go_to(usize::MAX);
    assert_eq!(v.slide(), 2, "kept within the deck");
}

/// A copy of the canvas's test deck in a folder of its own.
fn deck_copy(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if root.exists() {
        std::fs::remove_dir_all(&root).unwrap();
    }
    for (path, bytes) in typeslides_doc::read_folder(&deck_folder()).unwrap() {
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
        sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_change_the_writer_makes_is_drained_at_the_canvas_cadence_and_shown() {
    let root = deck_copy("viewer-watch");
    let ctx = Context::default();
    let mut v = Viewer::new(Session::view(&root, Some(app())).unwrap());
    // What the watch still reports of the copy being written is drained first, an interval
    // apart, so the change below is the first since the last drain.
    let begun = Instant::now();
    for k in 0..10 {
        std::thread::sleep(Duration::from_millis(25));
        frame_at(&ctx, &mut v, begun + DRAIN_INTERVAL * k);
    }
    let start = begun + DRAIN_INTERVAL * 11;
    frame_at(&ctx, &mut v, start);
    // What a writer's edit does through localization: nothing. No bundle is parsed, the
    // language does not change and no text is looked up that is not there.
    let l10n = (v.localizer().loaded(), v.localizer().revision());
    v.search("fell");
    assert!(v.hits().0.is_empty());

    // The first change since the last drain is drained in the frame the watch asks for.
    let file = root.join("slides/words.tsx");
    let source = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, source.replace("Costs held.", "Costs fell.")).unwrap();
    until_reported(&v);
    let half = DRAIN_INTERVAL / 2;
    let key = DeckModel::of(v.session().unwrap().built().unwrap())
        .deck
        .slides[0]
        .key
        .clone();
    assert!(
        v.canvas().cache().holds_drawing(&key),
        "the slide shown is kept"
    );
    frame_at(&ctx, &mut v, start + half);
    assert_eq!(v.session().unwrap().watch_pending(), Some(0));
    // The slide's drawing was kept before the change; the hit is on the one drawn after it.
    v.search("fell");
    assert_eq!(v.hits().0.len(), 1, "the writer's change is shown");

    // A change within DRAIN_INTERVAL of the last drain waits for the interval's end.
    std::fs::write(&file, source.replace("Costs held.", "Costs rose.")).unwrap();
    until_reported(&v);
    let out = frame_at(&ctx, &mut v, start + DRAIN_INTERVAL);
    assert_ne!(
        v.session().unwrap().watch_pending(),
        Some(0),
        "a frame within DRAIN_INTERVAL of the last drain leaves the watch alone"
    );
    let delay = out.viewport_output[&ViewportId::ROOT].repaint_delay;
    assert!(
        delay <= half,
        "the frame at the interval's end is asked for: {delay:?}"
    );
    v.search("rose");
    assert!(v.hits().0.is_empty(), "not taken yet");
    frame_at(&ctx, &mut v, start + half + DRAIN_INTERVAL);
    assert_eq!(v.session().unwrap().watch_pending(), Some(0));
    v.search("rose");
    assert_eq!(v.hits().0.len(), 1);
    assert_eq!(
        (v.localizer().loaded(), v.localizer().revision()),
        l10n,
        "two edits cost the localizer nothing"
    );
    assert!(v.localizer().misses().is_empty());
}

#[test]
fn the_slide_show_skips_the_hidden_slide_ends_on_black_and_gives_the_screen_back() {
    let ctx = Context::default();
    let mut v = viewer();
    v.search("column");
    assert_eq!(v.slide(), 1);
    assert!(!v.canvas().highlights.is_empty());
    v.set_view(View::Show);
    assert_eq!(v.showing(), Some(1));
    assert!(v.canvas().highlights.is_empty(), "a show marks no hit");
    v.end_show();
    v.go_to(0);
    v.set_view(View::Show);
    assert_eq!(v.showing(), Some(0));
    let out = frame(&ctx, &mut v);
    assert!(commands(&out).contains(&ViewportCommand::Fullscreen(true)));
    // The drawing threads draw the slide shown and the slides next to it; frames on one slide
    // then draw nothing more.
    drawn(&ctx, &mut v);
    let first = work(&v);
    for _ in 0..10 {
        let out = frame(&ctx, &mut v);
        assert!(commands(&out).is_empty(), "asked once");
    }
    assert_eq!(work(&v), first, "a slide shown is drawn once");

    frame_with(&ctx, &mut v, Instant::now(), 0.0, key(Key::Space));
    assert_eq!(v.showing(), Some(1));
    let stepped = work(&v);
    assert_eq!(
        (
            stepped.drawn - first.drawn,
            stepped.rastered - first.rastered
        ),
        (0, 0),
        "the next slide was drawn ahead at the size the show gives it: the press draws nothing"
    );
    frame_with(&ctx, &mut v, Instant::now(), 0.0, key(Key::ArrowRight));
    assert_eq!(
        v.showing(),
        None,
        "the hidden third slide is skipped: the end"
    );
    frame_with(&ctx, &mut v, Instant::now(), 0.0, key(Key::ArrowLeft));
    assert_eq!(
        v.showing(),
        Some(1),
        "back from the end, the last slide shown"
    );
    v.advance(true);
    v.advance(true);
    assert_eq!(
        v.view(),
        View::Normal,
        "forward from the end, the show ends"
    );
    assert_eq!(v.slide(), 1, "on the slide it showed last");
    let out = frame(&ctx, &mut v);
    assert!(commands(&out).contains(&ViewportCommand::Fullscreen(false)));
    assert_eq!(
        v.canvas().highlights.len(),
        v.hits().0.iter().map(|h| h.boxes.len()).sum::<usize>(),
        "the hits are marked again"
    );

    // Escape ends a show at once; a show started on the hidden slide starts after it.
    v.go_to(2);
    v.set_view(View::Show);
    assert_eq!(
        v.showing(),
        Some(0),
        "the first slide shown after the hidden one"
    );
    frame(&ctx, &mut v);
    frame_with(&ctx, &mut v, Instant::now(), 0.0, key(Key::Escape));
    assert_eq!(v.view(), View::Normal);
}

#[test]
fn the_reading_view_steps_by_keys_to_the_first_and_last_shown_slides() {
    let ctx = Context::default();
    let mut v = viewer();
    v.set_view(View::Sorter);
    v.set_view(View::Reading);
    frame(&ctx, &mut v);
    frame_with(&ctx, &mut v, Instant::now(), 0.0, key(Key::End));
    assert_eq!(v.showing(), Some(1), "the last slide the show shows");
    frame_with(&ctx, &mut v, Instant::now(), 0.0, key(Key::Home));
    assert_eq!(v.showing(), Some(0));
    frame_with(&ctx, &mut v, Instant::now(), 0.0, key(Key::Escape));
    assert_eq!(v.view(), View::Sorter, "back to the view it started from");
}

#[test]
fn the_presenter_view_shows_the_next_slide_the_notes_and_the_time() {
    let ctx = Context::default();
    let mut v = viewer();
    v.set_view(View::Presenter);
    let start = Instant::now();
    frame_with(&ctx, &mut v, start, 10.0, Vec::new());
    assert_eq!(v.elapsed(), Some(0.0));
    frame_with(&ctx, &mut v, start, 75.5, Vec::new());
    assert_eq!(v.elapsed(), Some(65.5));
    assert_eq!(clock(65.5), "01:05");
    assert_eq!(v.notes().as_deref(), Some("Open with the regions."));
    // The slide shown and the next one, each drawn once at its own size, the next one drawn
    // ahead at the size the show will give it, by the drawing threads, and the strip's preview
    // of each of the three slides.
    drawn_at(&ctx, &mut v, start, 75.5);
    let w = work(&v);
    assert_eq!((w.drawn, w.rastered), (3, 6), "{w:?}");
    for t in 0..10 {
        frame_with(&ctx, &mut v, start, 76.0 + f64::from(t), Vec::new());
    }
    assert_eq!(work(&v), w);
    v.advance(true);
    frame_with(&ctx, &mut v, start, 90.0, Vec::new());
    assert_eq!(v.notes(), None, "the second slide has no notes");
    let after = work(&v);
    assert_eq!(
        (after.drawn - w.drawn, after.rastered - w.rastered),
        (0, 0),
        "the second slide was drawn ahead at the size it shows at; the end screen draws nothing"
    );
}

#[test]
fn the_sorter_draws_every_slide_once_and_its_keys_step_and_open() {
    let ctx = Context::default();
    let mut v = viewer();
    v.set_view(View::Sorter);
    drawn(&ctx, &mut v);
    let w = work(&v);
    assert_eq!(w.rastered, 3, "one picture a slide: {w:?}");
    for _ in 0..10 {
        frame(&ctx, &mut v);
    }
    assert_eq!(work(&v), w, "frames draw nothing again");
    frame_with(&ctx, &mut v, Instant::now(), 0.0, key(Key::ArrowDown));
    assert_eq!(
        v.slide(),
        2,
        "down a row of five goes past the end and stops on the last slide"
    );
    frame_with(&ctx, &mut v, Instant::now(), 0.0, key(Key::ArrowUp));
    assert_eq!(v.slide(), 2, "no row above");
    frame_with(&ctx, &mut v, Instant::now(), 0.0, key(Key::ArrowLeft));
    assert_eq!(v.slide(), 1);
    frame_with(&ctx, &mut v, Instant::now(), 0.0, key(Key::Enter));
    assert_eq!(v.view(), View::Normal);
    assert_eq!(v.slide(), 1);
}

/// Draws `v` with `frame` at the drain's cadence from `now` on until nothing the watch reported
/// waits, and answers the time of the last frame. The system can report one write in parts, the
/// later ones after the first was drained; a drain of unchanged content redraws nothing.
fn drained(
    v: &mut Viewer,
    mut now: Instant,
    mut frame: impl FnMut(&mut Viewer, Instant),
) -> Instant {
    let end = Instant::now() + Duration::from_secs(10);
    frame(v, now);
    while v.session().unwrap().watch_pending() != Some(0) {
        assert!(Instant::now() < end, "the watch never came to rest");
        sleep(Duration::from_millis(10));
        now += DRAIN_INTERVAL;
        frame(v, now);
    }
    now
}

/// What one change the writer makes redraws in `view`: (slides drawn, pictures rasterised).
fn one_edit_in(view: View, name: &str) -> (u64, u64) {
    let root = deck_copy(name);
    let ctx = Context::default();
    let mut v = Viewer::new(Session::view(&root, Some(app())).unwrap());
    v.set_view(view);
    let start = Instant::now();
    drawn_at(&ctx, &mut v, start, 0.0);
    let before = work(&v);
    let file = root.join("slides/words.tsx");
    let source = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, source.replace("Costs held.", "Costs fell.")).unwrap();
    until_reported(&v);
    let now = drained(&mut v, start + DRAIN_INTERVAL, |v, now| {
        frame_at(&ctx, v, now);
    });
    drawn_at(&ctx, &mut v, now, 0.0);
    let after = work(&v);
    (after.drawn - before.drawn, after.rastered - before.rastered)
}

#[test]
fn one_change_redraws_only_its_slide_in_the_sorter_and_every_show_view() {
    assert_eq!(one_edit_in(View::Sorter, "viewer-sorter-edit"), (1, 1));
    assert_eq!(
        one_edit_in(View::Presenter, "viewer-presenter-edit"),
        (1, 2),
        "the slide shown again and its strip preview; the next slide and the other previews kept"
    );
    assert_eq!(one_edit_in(View::Show, "viewer-show-edit"), (1, 1));
    assert_eq!(one_edit_in(View::Reading, "viewer-reading-edit"), (1, 1));
}

/// A computer with two displays, the first the main one.
struct TwoDisplays;

impl DisplayHost for TwoDisplays {
    fn displays(&self) -> Vec<DisplayInfo> {
        ["Built-in", "Projector"]
            .iter()
            .enumerate()
            .map(|(i, name)| DisplayInfo {
                name: (*name).to_owned(),
                main: i == 0,
            })
            .collect()
    }
}

/// One frame of the presenter view and of the slide show beside it, as the app draws them in one
/// pass (the slide show is an immediate viewport of the presenter view's window).
fn both_screens(ctx: &Context, v: &mut Viewer, now: Instant) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        time: Some(0.0),
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        v.logic_at(ui.ctx(), now);
        let screen = ui.max_rect();
        v.show(ui);
        // The slide show's viewport is a screen of its own the size of this one.
        ui.scope_builder(UiBuilder::new().max_rect(screen), |ui| v.audience(ui));
    });
    output.textures_delta.clear();
}

/// [`both_screens`] until the drawing threads drew every picture the frames ask for.
fn both_drawn(ctx: &Context, v: &mut Viewer, now: Instant) {
    let end = Instant::now() + Duration::from_secs(120);
    let idle = |v: &Viewer| v.canvas().cache().ahead_count() == (0, 0);
    both_screens(ctx, v, now);
    while !idle(v) || {
        both_screens(ctx, v, now);
        !idle(v)
    } {
        assert!(Instant::now() < end, "the slides were never drawn");
        sleep(Duration::from_millis(5));
        both_screens(ctx, v, now);
    }
}

/// What one change the writer makes to `file` redraws while the presenter view and the slide
/// show stand on two displays: (slides drawn, pictures rasterised).
fn one_edit_on_two_screens(name: &str, file: &str, from: &str, to: &str) -> (u64, u64) {
    let root = deck_copy(name);
    let ctx = Context::default();
    let mut v = Viewer::new(Session::view(&root, Some(app())).unwrap());
    v.set_display_host(Arc::new(TwoDisplays));
    v.set_view(View::Presenter);
    assert!(v.show_screens().is_some(), "two displays");
    let start = Instant::now();
    both_drawn(&ctx, &mut v, start);
    let before = work(&v);
    let path = root.join(file);
    let source = std::fs::read_to_string(&path).unwrap();
    assert!(source.contains(from), "{file} holds {from}");
    std::fs::write(&path, source.replace(from, to)).unwrap();
    until_reported(&v);
    let now = drained(&mut v, start + DRAIN_INTERVAL, |v, now| {
        both_screens(&ctx, v, now);
    });
    both_drawn(&ctx, &mut v, now);
    let after = work(&v);
    (after.drawn - before.drawn, after.rastered - before.rastered)
}

/// One frame of `v` in a window that says whether it is in full screen, and where the frame asked
/// the window to stand.
fn asked(ctx: &Context, v: &mut Viewer, full: bool) -> Vec<ViewportCommand> {
    let mut input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        ..RawInput::default()
    };
    input
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .fullscreen = Some(full);
    let mut output = ctx.run_ui(input, |ui| {
        v.logic(ui.ctx());
        v.show(ui);
    });
    output.textures_delta.clear();
    let mut sent = commands(&output);
    sent.retain(|c| {
        matches!(
            c,
            ViewportCommand::Fullscreen(_) | ViewportCommand::SetMonitor(_)
        )
    });
    sent
}

#[test]
fn a_window_in_full_screen_is_in_it_again_after_a_show() {
    use ViewportCommand::{Fullscreen, SetMonitor};
    let ctx = Context::default();
    let mut v = viewer();
    asked(&ctx, &mut v, false);
    v.set_view(View::Show);
    assert_eq!(asked(&ctx, &mut v, false), [Fullscreen(true)]);
    v.end_show();
    assert_eq!(asked(&ctx, &mut v, true), [Fullscreen(false)]);
    v.set_view(View::Show);
    assert_eq!(asked(&ctx, &mut v, true), [Fullscreen(true)]);
    v.end_show();
    assert_eq!(
        asked(&ctx, &mut v, true),
        [],
        "the show ran in the full screen the window was in"
    );

    // On two displays the window leaves its full screen for the presenter view.
    v.set_display_host(Arc::new(TwoDisplays));
    v.set_view(View::Presenter);
    assert_eq!(asked(&ctx, &mut v, true), [SetMonitor(0)]);
    v.end_show();
    assert_eq!(
        asked(&ctx, &mut v, true),
        [Fullscreen(false), Fullscreen(true)]
    );
    asked(&ctx, &mut v, false);
    v.set_view(View::Presenter);
    assert_eq!(asked(&ctx, &mut v, false), [SetMonitor(0)]);
    v.end_show();
    assert_eq!(asked(&ctx, &mut v, true), [Fullscreen(false)]);

    // Going on after the last slide ends the show too, and the displays may have been swapped.
    asked(&ctx, &mut v, true);
    v.set_view(View::Presenter);
    assert_eq!(asked(&ctx, &mut v, true), [SetMonitor(0)]);
    assert!(v.run(&ctx, Command::Product(ViewerCommand::SwapDisplays)));
    assert_eq!(asked(&ctx, &mut v, false), [SetMonitor(1)]);
    let mut sent = Vec::new();
    for _ in 0..6 {
        v.run(&ctx, Command::Product(ViewerCommand::Next));
        sent.extend(asked(&ctx, &mut v, false));
        sent.extend(asked(&ctx, &mut v, false));
    }
    assert_eq!(v.view(), View::Normal);
    assert_eq!(sent, [Fullscreen(false), Fullscreen(true)]);
}

#[test]
fn one_change_redraws_the_slide_shown_on_both_screens_and_another_only_in_the_strip() {
    assert_eq!(
        one_edit_on_two_screens(
            "viewer-two-shown",
            "slides/words.tsx",
            "Costs held.",
            "Costs fell."
        ),
        (1, 3),
        "the slide shown drawn once and rasterised at its three sizes: the presenter view's, the \
         slide show's and the strip's"
    );
    assert_eq!(
        one_edit_on_two_screens(
            "viewer-two-other",
            "slides/aside.tsx",
            "width: \"6cm\"",
            "width: \"7cm\""
        ),
        (1, 1),
        "the hidden slide, neither shown nor next: its strip preview alone"
    );
    assert_eq!(
        one_edit_on_two_screens(
            "viewer-two-next",
            "slides/columns.tsx",
            "Down the column",
            "Down the row"
        ),
        (1, 4),
        "the next slide drawn once and rasterised at its four sizes: drawn ahead for the slide \
         show and for the presenter view's current slide, its next preview and its strip preview"
    );
}

/// How many pages a PDF document holds: its page objects, `/Type /Page` and not `/Pages`.
fn pages(pdf: &[u8]) -> usize {
    let needle = b"/Type /Page";
    pdf.windows(needle.len() + 1)
        .filter(|w| &w[..needle.len()] == needle && w[needle.len()] != b's')
        .count()
}

#[test]
fn the_pdf_holds_one_page_a_shown_slide_the_same_bytes_every_time() {
    let v = viewer();
    let shown = v.export_pdf(false).unwrap();
    assert_eq!(pages(&shown.pdf), 2, "the hidden slide left out");
    assert!(shown.undrawn.is_empty(), "{:?}", shown.undrawn);
    let again = v.export_pdf(false).unwrap();
    assert_eq!(shown.pdf, again.pdf, "deterministic");
    let all = v.export_pdf(true).unwrap();
    assert_eq!(pages(&all.pdf), 3);
    assert!(Viewer::default().export_pdf(false).is_err(), "no deck");
}

/// The text of `message` in `language`, read against the copy rules with `names` taken as
/// what a user wrote.
fn copy_checked(language: Language, message: &Message, names: &[&str]) -> String {
    let text = Localizer::new(language, &resources())
        .message(message)
        .to_string();
    let broken = copy_rules::violations(language, &text, names);
    assert!(broken.is_empty(), "{broken:#?}");
    text
}

/// A set over a folder that is not there reads no face, which a layout refuses, so it is
/// answered with a sentence and the deck opens without it: built, its slides drawn with no
/// words, and the reason shown without the folder's path.
#[test]
fn an_app_font_set_that_reads_no_face_is_shown_and_the_deck_opens_without_it() {
    let dir = std::env::temp_dir().join("typeslides-viewer-no-such-font-folder");
    assert!(!dir.exists(), "{} exists", dir.display());
    let why = readable_fonts(AppFonts::new(DirectorySource::new(dir.clone())))
        .expect_err("a set that reads no face is refused");
    assert_eq!(
        copy_checked(Language::English, &why, &[]),
        "The app fonts hold no usable font."
    );
    assert_eq!(
        copy_checked(Language::Korean, &why, &[]),
        "앱 글꼴에 쓸 수 있는 글꼴이 없습니다."
    );
    assert!(
        !copy_checked(Language::English, &why, &[]).contains(&*dir.to_string_lossy()),
        "no path"
    );

    let files = typeslides_doc::read_folder(&deck_folder()).unwrap();
    let session = Session::view_files(files, ENTRY, None);
    assert!(session.problem().is_none(), "{:?}", session.problem());

    let fetched = typecore_font::env::FONTS
        .get()
        .expect("TYPECORE_FONTS is set");
    assert!(readable_fonts(AppFonts::new(DirectorySource::new(fetched))).is_ok());
}

/// A folder that exists but holds no font file, and one whose files are not fonts, read no
/// face either; each is answered with the same sentence, naming no font file and no folder.
#[test]
fn an_empty_or_unreadable_app_font_folder_is_answered_without_a_file_or_a_path() {
    let root = std::env::temp_dir().join(format!("typeslides-viewer-fonts-{}", std::process::id()));
    let empty = root.join("empty");
    let junk = root.join("junk");
    std::fs::create_dir_all(&empty).unwrap();
    std::fs::create_dir_all(&junk).unwrap();
    for file in app_font_files().unwrap() {
        std::fs::write(junk.join(&file.file), b"not a font").unwrap();
    }
    let names: Vec<String> = app_font_files()
        .unwrap()
        .into_iter()
        .map(|f| f.file)
        .collect();

    for dir in [&empty, &junk] {
        let why = readable_fonts(AppFonts::new(DirectorySource::new(dir.clone())))
            .expect_err("a set that reads no face is refused");
        assert_eq!(why, Message::from(APP_FONTS_NO_FACE));
        let text = copy_checked(Language::English, &why, &[]);
        assert!(!text.contains(&*dir.to_string_lossy()), "{text}");
        assert!(
            !names.iter().any(|name| text.contains(name.as_str())),
            "{text} names a font file"
        );
    }
    std::fs::remove_dir_all(&root).unwrap();
}

/// A language switch draws the next frame's text in the other language and builds nothing.
/// The slides are drawn again only when the language the renderer writes its own text in
/// changes: English to the pseudo language keeps them, English to Korean drops them.
#[test]
fn a_language_switch_redraws_the_text_and_the_slides_only_for_the_renderer_language() {
    let ctx = Context::default();
    let mut v = viewer();
    let start = Instant::now();
    // The sorter draws every slide first, so a canvas made anew would count fewer.
    v.set_view(View::Sorter);
    drawn(&ctx, &mut v);
    v.set_view(View::Normal);
    drawn(&ctx, &mut v);
    let english = texts(&frame_at(&ctx, &mut v, start));
    assert!(english.iter().any(|t| t == "Slide Sorter"), "{english:?}");
    let (cache, builds) = (work(&v), v.session().unwrap().work());

    v.set_language(Language::Pseudo);
    let pseudo = texts(&frame_at(&ctx, &mut v, start));
    assert!(
        pseudo.iter().any(|t| t.starts_with('\u{27e6}')),
        "{pseudo:?}"
    );
    let after = work(&v);
    assert_eq!(
        (after.drawn, after.rastered),
        (cache.drawn, cache.rastered),
        "the renderer still draws English: no slide drawn again"
    );

    v.set_language(Language::Korean);
    let korean = texts(&frame_at(&ctx, &mut v, start));
    drawn(&ctx, &mut v);
    assert!(korean.iter().any(|t| t == "여러 슬라이드"), "{korean:?}");
    assert!(!korean.iter().any(|t| t == "Slide Sorter"), "{korean:?}");
    let after = work(&v);
    assert!(
        after.drawn > cache.drawn,
        "the slides shown drawn again in Korean"
    );
    assert_eq!(v.session().unwrap().work(), builds, "no build");
    assert_eq!(v.language(), Language::Korean);
}

/// The test deck with a slide holding a column chart whose value axis shows thousands with an
/// empty display-unit label, which the renderer names in the UI language.
fn chart_deck(name: &str) -> PathBuf {
    let root = deck_copy(name);
    let chart = r#"import { BarChart, Slide } from "@typeslides/components";

export default function Units() {
  return (
    <Slide layout="title-content" key="units">
      <BarChart name="Units" frame={{ x: "2cm", y: "2cm", width: "20cm", height: "12cm" }}
                categories={["A", "B"]} series={[{ name: "S1", values: [30000, 42000] }]}
                shape={{ chart: { plotArea: { valAx: { dispUnits: { builtInUnit: { val: "thousands" }, dispUnitsLbl: true } } } } }} />
    </Slide>
  );
}
"#;
    std::fs::write(root.join("slides/units.tsx"), chart).unwrap();
    let deck = std::fs::read_to_string(root.join("deck.tsx")).unwrap();
    let deck = deck
        .replace(
            "import Aside from \"./slides/aside\";",
            "import Aside from \"./slides/aside\";\nimport Units from \"./slides/units\";",
        )
        .replace("<Aside />", "<Aside />\n    <Units />");
    std::fs::write(root.join("deck.tsx"), deck).unwrap();
    root
}

/// The slide pictures the frames upload until the drawing threads drew all they were asked
/// for, each as its pixels: of the slide shown only, the slides next to it drawn ahead left
/// out. Empty when the slide shown was kept.
fn uploaded(ctx: &Context, viewer: &mut Viewer) -> Vec<Vec<u8>> {
    let input = || RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        ..RawInput::default()
    };
    let end = Instant::now() + Duration::from_secs(120);
    let mut pictures: Vec<(TextureId, Vec<u8>)> = Vec::new();
    let mut idle_frames = 0;
    let mut painted = Vec::new();
    while idle_frames < 2 {
        assert!(Instant::now() < end, "the slides were never drawn");
        let mut output = ctx.run_ui(input(), |ui| viewer.show(ui));
        // The font atlas is egui's own texture and the icons are the look's; the slides are
        // the others.
        for (id, deltas) in &output.textures_delta.set {
            if *id == TextureId::default() || viewer.look().holds_texture(*id) {
                continue;
            }
            for delta in deltas {
                let ImageData::Color(image) = &delta.image;
                pictures.push((
                    *id,
                    image.pixels().iter().flat_map(|p| p.to_array()).collect(),
                ));
            }
        }
        painted = output
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Mesh(m) => Some(m.texture_id),
                _ => None,
            })
            .collect();
        // No screen takes the pictures uploaded.
        output.textures_delta.clear();
        idle_frames = match viewer.canvas().cache().ahead_count() == (0, 0) {
            true => idle_frames + 1,
            false => 0,
        };
        sleep(Duration::from_millis(5));
    }
    pictures
        .into_iter()
        .filter(|(id, _)| painted.contains(id))
        .map(|(_, pixels)| pixels)
        .collect()
}

/// A chart's display-unit name follows a language switch: the canvas keeps no picture drawn
/// in the language before, and the pictures drawn after the switch differ from the English
/// ones by the unit's name.
#[test]
fn a_chart_unit_name_is_drawn_again_in_the_language_switched_to() {
    let root = chart_deck("viewer-chart-units");
    let mut v = Viewer::new(Session::view(&root, Some(app())).unwrap());
    assert!(
        v.session().unwrap().problem().is_none(),
        "{:?}",
        v.session().unwrap().problem()
    );
    let ctx = Context::default();
    v.go_to(3);
    v.set_view(View::Show);
    let english = uploaded(&ctx, &mut v);
    assert!(!english.is_empty(), "the chart slide drawn");
    assert!(
        uploaded(&ctx, &mut v).is_empty(),
        "kept while nothing changes"
    );
    v.set_language(Language::Korean);
    let korean = uploaded(&ctx, &mut v);
    assert!(!korean.is_empty(), "the chart slide drawn again");
    assert!(
        korean.iter().all(|k| !english.contains(k)),
        "the unit's name drawn in Korean"
    );
    v.set_language(Language::English);
    assert_eq!(
        uploaded(&ctx, &mut v),
        english,
        "English again draws the English pictures"
    );
}

/// A status message kept before a switch is shown in the language switched to.
#[test]
fn a_status_message_follows_the_language() {
    let ctx = Context::default();
    let mut v = viewer();
    v.notify(keys::VIEWER_PDF_DOWNLOAD_FAILED);
    let english = texts(&frame(&ctx, &mut v));
    assert!(
        english
            .iter()
            .any(|t| t == "The PDF could not be downloaded."),
        "{english:?}"
    );
    v.set_language(Language::Korean);
    let korean = texts(&frame(&ctx, &mut v));
    assert!(
        korean.iter().any(|t| t == "PDF를 내려받지 못했습니다."),
        "{korean:?}"
    );
}

/// Every view in every language finds each text it looks up.
#[test]
fn every_view_finds_its_text_in_every_language() {
    let ctx = Context::default();
    for language in [Language::Korean, Language::English, Language::Pseudo] {
        let mut v = viewer();
        v.set_language(language);
        for view in [
            View::Normal,
            View::Sorter,
            View::Reading,
            View::Presenter,
            View::Show,
        ] {
            v.set_view(view);
            frame(&ctx, &mut v);
            frame(&ctx, &mut v);
        }
        assert!(
            v.localizer().misses().is_empty(),
            "{language:?}: {:?}",
            v.localizer().misses()
        );
    }
}

/// The UI language is not an input of the build: the same deck exports the same PDF in
/// every language, as long as no text of the renderer's own (a chart's unit name) is on it.
#[test]
fn the_pdf_is_the_same_in_every_ui_language() {
    let mut v = viewer();
    let english = v.export_pdf(true).unwrap().pdf;
    for language in [Language::Korean, Language::Pseudo] {
        v.set_language(language);
        assert_eq!(v.export_pdf(true).unwrap().pdf, english, "{language:?}");
    }
}

/// The viewer hands the PDF the language the screen is drawn in, so a chart's display-unit name in
/// the exported PDF is in the UI language: each language exports the same PDF every time, Korean
/// differs from English by that name, and the pseudo-language draws the English one.
#[test]
fn a_pdf_names_a_charts_unit_in_the_ui_language() {
    let root = chart_deck("viewer-chart-units-pdf");
    let mut v = Viewer::new(Session::view(&root, Some(app())).unwrap());
    assert!(v.session().unwrap().problem().is_none());
    let english = v.export_pdf(true).unwrap().pdf;
    assert_eq!(v.export_pdf(true).unwrap().pdf, english, "English twice");
    v.set_language(Language::Korean);
    let korean = v.export_pdf(true).unwrap().pdf;
    assert_ne!(english, korean, "the unit's name is Korean in the PDF");
    assert_eq!(v.export_pdf(true).unwrap().pdf, korean, "Korean twice");
    v.set_language(Language::Pseudo);
    assert_eq!(
        v.export_pdf(true).unwrap().pdf,
        english,
        "the pseudo-language draws the English name"
    );
    v.set_language(Language::English);
    assert_eq!(v.export_pdf(true).unwrap().pdf, english, "English again");
}

/// Switching back and forth parses each language once.
#[test]
fn switching_languages_k_times_keeps_one_bundle_a_language() {
    let ctx = Context::default();
    let mut v = viewer();
    for i in 0..200 {
        v.set_language(if i % 2 == 0 {
            Language::Korean
        } else {
            Language::English
        });
        frame(&ctx, &mut v);
    }
    assert_eq!(v.localizer().loaded(), 2);
}

/// The test deck exported as a PPTX package.
fn exported() -> Vec<u8> {
    let files = typeslides_doc::read_folder(&deck_folder()).unwrap();
    typeslides_doc::export_pptx(&files, ENTRY, Some(&app())).unwrap()
}

/// `package` with the stated size of its entry `name` (local header and central directory)
/// set to `size`.
fn stated(mut package: Vec<u8>, name: &str, size: u32) -> Vec<u8> {
    let name = name.as_bytes();
    for at in 0..package.len().saturating_sub(4) {
        let (field, name_at) = match &package[at..at + 4] {
            b"PK\x03\x04" => (at + 22, at + 30),
            b"PK\x01\x02" => (at + 24, at + 46),
            _ => continue,
        };
        if package.get(name_at..name_at + name.len()) == Some(name) {
            package[field..field + 4].copy_from_slice(&size.to_le_bytes());
        }
    }
    package
}

/// The package `bytes` in memory, as the browser opens one.
fn memory(bytes: Vec<u8>) -> PackageOrigin {
    PackageOrigin::Memory(bytes.into())
}

/// The error bar `v` shows in English and in Korean, each read against the copy rules with
/// the file's `name` taken as what a user wrote. Neither names a part of the package or a
/// number of bytes.
fn shown(v: &Viewer, name: &str) -> (String, String) {
    let why = &v
        .open_refusal()
        .expect("the package is refused")
        .message(&SLIDES_TEXTS);
    let (english, korean) = (
        copy_checked(Language::English, why, &[name]),
        copy_checked(Language::Korean, why, &[name]),
    );
    for text in [&english, &korean] {
        assert!(!text.contains("ppt/") && !text.contains("bytes"), "{text}");
    }
    (english, korean)
}

/// A PPTX within the browser's read limits opens read-only; one with an XML part past them is
/// refused, and the error bar names the limit and the part.
#[test]
fn a_pptx_past_the_browser_read_limits_is_refused_with_the_limit_shown() {
    let mut v = Viewer::default();
    v.open_imported(memory(exported()), &BROWSER_READ_LIMITS, Some(app()));
    assert_eq!(v.message(), None);
    assert!(v.session().is_some_and(|s| s.built().is_some()));

    // An XML part stated at 12 MiB: past the browser's 8 MiB, within the default 16 MiB.
    let big = stated(exported(), "ppt/presentation.xml", 12 << 20);
    let mut v = Viewer::default();
    v.open_imported(memory(big), &BROWSER_READ_LIMITS, Some(app()));
    let (english, korean) = shown(&v, "big.pptx");
    assert_eq!(
        english,
        "This PPTX file cannot be opened. The slide data of the file is larger than can be \
         read (8 MB)."
    );
    assert_eq!(
        korean,
        "이 PPTX 파일을 열 수 없습니다. 파일의 슬라이드 구성 데이터가 읽을 수 있는 한도(8 MB)보다 많습니다."
    );
}

/// `package` with `count` XML parts of `size` bytes each added, mostly white space.
fn with_xml_parts(package: Vec<u8>, count: usize, size: usize) -> Vec<u8> {
    let mut zip = ZipWriter::new_append(Cursor::new(package)).unwrap();
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut xml = br#"<?xml version="1.0" encoding="UTF-8"?><p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">"#.to_vec();
    xml.resize(size, b' ');
    xml.extend_from_slice(b"</p:sld>");
    for i in 0..count {
        zip.start_file(format!("ppt/padding/part{i}.xml"), options)
            .unwrap();
        zip.write_all(&xml).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// A PPTX whose XML parts, each within the browser's XML part limit, pass its XML limit
/// together is refused, and the error bar names the limit and the part it stopped at.
#[test]
fn a_pptx_whose_xml_parts_pass_the_browsers_xml_limit_together_is_refused() {
    // Three parts of 5 MiB: each within the browser's 8 MiB, past its 12 MiB together and
    // within the default 32 MiB.
    let big = with_xml_parts(exported(), 3, 5 << 20);
    let mut v = Viewer::default();
    v.open_imported(memory(big), &BROWSER_READ_LIMITS, Some(app()));
    let (english, _) = shown(&v, "xml.pptx");
    assert_eq!(
        english,
        "This PPTX file cannot be opened. The slide data of the file is larger than can be \
         read (12 MB)."
    );
}

/// `package` with the media part `ppt/media/padding.bin` of `size` zero bytes added, stored.
fn with_media(package: Vec<u8>, size: usize) -> Vec<u8> {
    let mut zip = ZipWriter::new_append(Cursor::new(package)).unwrap();
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    zip.start_file("ppt/media/padding.bin", stored).unwrap();
    zip.write_all(&vec![0u8; size]).unwrap();
    zip.finish().unwrap().into_inner()
}

/// A PPTX larger than the browser's input limit is refused before it is read, and the error
/// bar names the limit.
#[test]
fn a_pptx_larger_than_the_browsers_input_limit_is_refused() {
    // A media part of 129 MiB: within the browser's part and package limits, past its input
    // limit of 128 MiB and within the default 4 GiB.
    let big = with_media(exported(), 129 << 20);
    let mut v = Viewer::default();
    v.open_imported(memory(big), &BROWSER_READ_LIMITS, Some(app()));
    let (english, korean) = shown(&v, "large.pptx");
    assert_eq!(
        english,
        "This PPTX file cannot be opened. The file is larger than the 128 MB that can be \
         opened."
    );
    assert_eq!(
        korean,
        "이 PPTX 파일을 열 수 없습니다. 파일이 열 수 있는 크기(128 MB)를 넘습니다."
    );
}

/// On the desktop the viewer reads within the desktop limits, which refuse XML the builder's
/// default would read: XML parts within the desktop's part limit that pass its XML limit
/// together, and the error bar names the limit.
#[test]
fn a_pptx_whose_xml_parts_pass_the_desktop_xml_limit_together_is_refused() {
    assert_eq!(READ_LIMITS, DESKTOP_READ_LIMITS);
    // Three parts of 2 MiB: each within the desktop's 5 MiB, past its 5 MiB together and
    // within the builder's default 32 MiB.
    let big = with_xml_parts(exported(), 3, 2 << 20);
    let mut v = Viewer::default();
    v.open_imported(memory(big), &READ_LIMITS, Some(app()));
    let (english, _) = shown(&v, "xml.pptx");
    assert_eq!(
        english,
        "This PPTX file cannot be opened. The slide data of the file is larger than can be \
         read (5 MB)."
    );
}

/// On the desktop the viewer opens a PPTX from its file with a video larger than the package
/// limits the browser and the desktop held before the package's binary parts were left in it:
/// 96 MiB stored, read whole only to hash it.
#[test]
fn a_pptx_with_a_large_video_opens_on_the_desktop_from_its_file() {
    assert_eq!(READ_LIMITS, DESKTOP_READ_LIMITS);
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("viewer-video.pptx");
    std::fs::write(&path, with_media(exported(), 96 << 20)).unwrap();
    let mut v = Viewer::default();
    v.open_imported(PackageOrigin::File(path.clone()), &READ_LIMITS, Some(app()));
    assert_eq!(v.message(), None);
    assert!(v.session().is_some_and(|s| s.built().is_some()));
    std::fs::remove_file(&path).unwrap();
}

/// `package` with the bytes of its first PNG part replaced by `size` bytes, stored.
fn with_picture(package: Vec<u8>, size: usize) -> (Vec<u8>, String) {
    let mut zip = ZipArchive::new(Cursor::new(package)).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut picture = None;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().unwrap().into_owned();
        out.start_file(name.as_str(), stored).unwrap();
        if picture.is_none() && name.ends_with(".png") {
            out.write_all(&vec![7u8; size]).unwrap();
            picture = Some(name);
        } else {
            std::io::copy(&mut f, &mut out).unwrap();
        }
    }
    let name = picture.expect("the deck holds a picture");
    (out.finish().unwrap().into_inner(), name)
}

/// On the desktop a picture past the limit on a part loaded whole opens with its deck and is
/// refused when it is loaded, while a video four times larger opens.
#[test]
fn a_picture_past_the_desktop_loaded_part_limit_is_refused_when_loaded() {
    assert_eq!(READ_LIMITS, DESKTOP_READ_LIMITS);
    // The session's test deck, which shows a picture.
    let deck = Path::new(env!("CARGO_MANIFEST_DIR")).join("../typeslides-session/tests/deck");
    let files = typeslides_doc::read_folder(&deck).unwrap();
    let exported = typeslides_doc::export_pptx(&files, ENTRY, Some(&app())).unwrap();
    let (pptx, name) = with_picture(exported, 80 << 20);
    let mut v = Viewer::default();
    v.open_imported(memory(pptx), &READ_LIMITS, Some(app()));
    assert_eq!(v.message(), None);
    let session = v.session().unwrap();
    let path = name.strip_prefix("ppt/").unwrap();
    let why = session
        .files()
        .read(path)
        .expect_err("the picture is refused");
    assert!(why.to_string().contains("loaded whole"), "{why}");
}

/// The PPTX `package` with a stored part of `size` zero bytes added, written to `path` in
/// pieces, so the test never holds the part.
fn write_with_media(package: Vec<u8>, size: u64, path: &Path) {
    let mut zip = ZipArchive::new(Cursor::new(package)).unwrap();
    let file = File::create(path).unwrap();
    let mut out = ZipWriter::new(BufWriter::new(file));
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().unwrap().into_owned();
        out.start_file(name.as_str(), stored).unwrap();
        std::io::copy(&mut f, &mut out).unwrap();
    }
    out.start_file("ppt/media/video.bin", stored).unwrap();
    let piece = vec![0u8; 1 << 20];
    let mut left = size;
    while left > 0 {
        let n = left.min(piece.len() as u64);
        out.write_all(&piece[..n as usize]).unwrap();
        left -= n;
    }
    out.finish().unwrap();
}

/// On the desktop a PPTX with a part past 1 GiB, a full-length video, opens from its file:
/// the part is hashed once and held by nothing.
#[test]
fn a_pptx_with_a_video_past_one_gib_opens_on_the_desktop() {
    assert_eq!(READ_LIMITS, DESKTOP_READ_LIMITS);
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("viewer-long-video.pptx");
    write_with_media(exported(), (1 << 30) + (100 << 20), &path);
    let mut v = Viewer::default();
    v.open_imported(PackageOrigin::File(path.clone()), &READ_LIMITS, Some(app()));
    std::fs::remove_file(&path).unwrap();
    assert_eq!(v.message(), None);
    assert!(v.session().is_some_and(|s| s.built().is_some()));
}

/// A slide whose text waits for a face that has not arrived is not drawn, and is drawn once
/// the face arrives, though the build after the arrival leaves the slide as it was.
#[test]
fn a_slide_waiting_for_its_faces_is_drawn_once_they_arrive() {
    let dir = typecore_font::env::FONTS
        .get()
        .map(PathBuf::from)
        .expect("TYPECORE_FONTS names the app font set");
    let mut files = typeslides_doc::read_folder(&deck_folder()).unwrap();
    files.retain(|path, _| !path.starts_with("fonts/"));
    let theme = String::from_utf8(files["theme.ts"].clone()).unwrap();
    files.insert(
        "theme.ts".into(),
        theme
            .replace("Typecore Test Mtx Sample", "Calibri")
            .into_bytes(),
    );
    let source = ArrivingSource::new();
    let first = "LiberationSans-Regular.ttf";
    source.insert(first, Arc::new(std::fs::read(dir.join(first)).unwrap()));
    let lazy = Arc::new(AppFonts::new(source.clone()).unwrap());
    let mut v = Viewer::new(Session::view_files(files, ENTRY, Some(Arc::clone(&lazy))));
    let ctx = Context::default();
    drawn(&ctx, &mut v);
    let key = DeckModel::of(v.session().unwrap().built().unwrap())
        .deck
        .slides[0]
        .key
        .clone();
    assert!(
        v.canvas().cache().kept(&key, 0).is_none(),
        "the first slide waits for Carlito"
    );
    let mut rounds = 0;
    while !lazy.pending().is_empty() {
        rounds += 1;
        assert!(rounds < 10, "faces keep being asked for");
        for file in lazy.pending() {
            source.insert(
                file.clone(),
                Arc::new(std::fs::read(dir.join(&file)).unwrap()),
            );
        }
        v.faces_arrived();
        drawn(&ctx, &mut v);
    }
    assert!(
        v.canvas().cache().kept(&key, 0).is_some(),
        "the first slide is drawn once its faces arrived"
    );
}

/// Every show draws `rand` for a seed of its own, read as it starts, as PowerPoint 16.114 draws
/// other values in every show; the normal view has no show and no seed.
#[test]
fn every_show_draws_rand_for_a_seed_of_its_own() {
    let mut v = viewer();
    assert_eq!(v.show_seed(), None);
    v.set_view(View::Show);
    let first = v.show_seed().expect("a show");
    assert_ne!(first, 0, "not the seed a render draws for");
    v.set_view(View::Normal);
    sleep(Duration::from_millis(2));
    v.set_view(View::Show);
    let second = v.show_seed().expect("a show");
    assert_ne!(second, first, "another show, another seed");
}
