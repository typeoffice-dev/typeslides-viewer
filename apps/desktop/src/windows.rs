//! The viewer's windows over the desktop's window host, with real presentations, through what
//! the app itself calls: `open_given`, the first window's frame and its close. What the windows
//! show is read from the window titles the host gives the viewports it opens (a seam records
//! them), from the viewports the first window's frame registers, and from the recent list the
//! viewer writes once a presentation opened. The host is made over seams of its own, so no
//! system menu bar is built and no app data of the person running the test is read.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use eframe::egui::{
    Context, FullOutput, RawInput, Rect, ViewportBuilder, ViewportEvent, ViewportId, ViewportInfo,
    pos2, vec2,
};
use typecore_app::font_store::FontStore;
use typecore_app::opening::OpeningCore;
use typecore_app::settings::Startup;
use typecore_app::window_place::{Display, Place, WindowPlaces};
use typecore_apphost::app_data::AppData;
use typecore_apphost::recent::RecentList;
use typecore_desktop::host::{Host, MenuSlot, Placement, Seams};
use typecore_font::{AppFonts, DirectorySource};
use typecore_look::front::in_front;
use typeslides_viewer::VIEWER;
use typeslides_viewer::Viewer;

use crate::desktop;
use crate::seams::{self, ViewerDesktop};

thread_local! {
    /// The titles of the viewports the host made on this test's thread, in order.
    static TITLES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// A window's viewport as the app makes it, its title recorded.
fn recorded_viewport(title: &str, places: &WindowPlaces) -> ViewportBuilder {
    TITLES.with(|titles| titles.borrow_mut().push(title.to_owned()));
    desktop::viewport(title, places)
}

/// The titles of the viewports made so far, in the order they were made.
fn titles() -> Vec<String> {
    TITLES.with(|titles| titles.borrow().clone())
}

/// The viewer of a window of a host under test: the app font set and nothing the system adds.
/// Its settings read no installed fonts, as the app font set the tests give does not, so the
/// window's frame keeps that set.
fn bare_viewer(fonts: Option<Arc<AppFonts>>, _store: Option<FontStore>) -> Viewer {
    let mut viewer = Viewer::default();
    viewer.set_app_fonts(fonts);
    viewer.answer_open();
    viewer.change_settings(|s| s.installed_fonts = false);
    viewer
}

/// A context that runs every window in a viewport of its own, as the app's does.
fn context() -> Context {
    let ctx = Context::default();
    ctx.set_embed_viewports(false);
    ctx
}

fn seams() -> Seams<ViewerDesktop> {
    Seams {
        menu: |_, _| MenuSlot::default(),
        app: bare_viewer,
        viewport: recorded_viewport,
        ..seams::system()
    }
}

/// The app font set `$TYPECORE_FONTS` names.
fn app_fonts() -> Arc<AppFonts> {
    let dir = typecore_font::env::FONTS
        .get()
        .map(PathBuf::from)
        .expect("TYPECORE_FONTS names the app font set");
    Arc::new(AppFonts::new(DirectorySource::new(dir)).expect("the lock reads"))
}

/// A copy of the folder `from` in a folder of its own under `into`.
fn copy_dir(from: &Path, into: &Path) {
    fs::create_dir_all(into).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = into.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// The viewer's test deck copied into `dir` as the folder `name`.
fn deck_in(dir: &Path, name: &str) -> PathBuf {
    let deck = dir.join(name);
    copy_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/typeslides-canvas/tests/deck"),
        &deck,
    );
    fs::canonicalize(&deck).unwrap()
}

/// A host over a first window whose app data is the folder `data` (the recent list and the
/// settings the windows share).
fn host_with_data(ctx: &Context, fonts: &Arc<AppFonts>, data: &Path) -> Host<ViewerDesktop> {
    let mut first = bare_viewer(Some(Arc::clone(fonts)), None);
    first.set_app_data(AppData::new(VIEWER, data.to_path_buf()));
    first.change_settings(|s| s.installed_fonts = false);
    Host::with_seams(
        ctx,
        first,
        (Some(Arc::clone(fonts)), None),
        WindowPlaces::default(),
        seams(),
    )
}

/// What the system gives the first window in a frame: its size, and the keyboard.
fn window_input() -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        focused: true,
        ..RawInput::default()
    }
}

/// One frame of the first window given `input`, which registers every other window.
fn drawn(host: &mut Host<ViewerDesktop>, ctx: &Context, input: RawInput) -> FullOutput {
    let mut output = ctx.run_ui(input, |ui| host.root_ui(ui));
    output.textures_delta.clear();
    output
}

/// One frame of the first window; `close` when it is asked to close.
fn frame(host: &mut Host<ViewerDesktop>, ctx: &Context, close: bool) -> FullOutput {
    let mut input = window_input();
    if close {
        input.viewports.insert(
            ViewportId::ROOT,
            ViewportInfo {
                events: vec![ViewportEvent::Close],
                ..ViewportInfo::default()
            },
        );
    }
    drawn(host, ctx, input)
}

/// How many windows beside the first a frame's output registers.
fn others(output: &FullOutput) -> usize {
    output
        .viewport_output
        .keys()
        .filter(|id| **id != ViewportId::ROOT)
        .count()
}

/// The recent list the app data in `data` holds.
fn recent(data: &Path) -> Vec<PathBuf> {
    AppData::new(VIEWER, data.to_path_buf())
        .load::<RecentList>()
        .value
        .entries()
        .iter()
        .map(|entry| entry.path.clone())
        .collect()
}

/// Frames the first window until its viewer opened `deck`, which it then lists first among the
/// recent presentations.
fn until_listed(host: &mut Host<ViewerDesktop>, ctx: &Context, data: &Path, deck: &Path) {
    let end = Instant::now() + Duration::from_secs(120);
    while recent(data).first().map(PathBuf::as_path) != Some(deck) {
        assert!(Instant::now() < end, "the presentation never opened");
        sleep(Duration::from_millis(5));
        frame(host, ctx, false);
    }
}

/// Waits until `held` is `want`: what a closed window's threads hold is let go as they end.
fn until_held(what: &str, want: usize, held: impl Fn() -> usize) {
    let end = Instant::now() + Duration::from_secs(30);
    while held() != want {
        assert!(
            Instant::now() < end,
            "{what}: {} held, {want} wanted",
            held()
        );
        sleep(Duration::from_millis(10));
    }
}

/// A window that opened a presentation holds a viewer with a session of its own, and closing it
/// lets that viewer and session go: the app font set is held as many times as before the
/// presentation opened.
#[test]
fn closing_a_window_lets_go_of_its_viewer_and_its_session() {
    let dir = tempfile::tempdir().unwrap();
    let deck = deck_in(dir.path(), "deck");
    let data = dir.path().join("app-data");
    let ctx = context();
    let fonts = app_fonts();
    let mut host = host_with_data(&ctx, &fonts, &data);
    let held = Arc::strong_count(&fonts);

    host.open_given(&ctx, &deck);
    until_listed(&mut host, &ctx, &data, &deck);
    assert!(
        Arc::strong_count(&fonts) > held,
        "the window's session reads the app font set"
    );
    frame(&mut host, &ctx, true);
    until_held("the app font set", held, || Arc::strong_count(&fonts));
}

/// A window that loses the keyboard to another window or another app is told that it stands behind,
/// which its chrome is drawn by, and that it is in front again from the frame it has the keyboard back.
#[test]
fn a_window_without_the_keyboard_is_told_that_it_stands_behind() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context();
    let mut host = host_with_data(&ctx, &app_fonts(), dir.path());
    for focused in [true, false, true] {
        let input = RawInput {
            focused,
            ..window_input()
        };
        drawn(&mut host, &ctx, input);
        assert_eq!(
            in_front(&ctx),
            focused,
            "the window has the keyboard: {focused}"
        );
    }
}

/// The paths given on the command line open in the order given: the first in the first window,
/// each next in a window of its own after it; a path that is no presentation opens no window.
#[test]
fn the_paths_on_the_command_line_open_in_the_order_given() {
    let dir = tempfile::tempdir().unwrap();
    let decks: Vec<PathBuf> = ["alpha-deck", "bravo-deck", "charlie-deck"]
        .iter()
        .map(|name| deck_in(dir.path(), name))
        .collect();
    let data = dir.path().join("app-data");
    let ctx = context();
    let fonts = app_fonts();
    let mut host = host_with_data(&ctx, &fonts, &data);
    assert_eq!(titles().len(), 1, "the first window");

    host.open_given(&ctx, &decks[0]);
    until_listed(&mut host, &ctx, &data, &decks[0]);
    assert_eq!(
        titles().len(),
        1,
        "the first deck opens in the first window"
    );
    host.open_given(&ctx, &decks[1]);
    host.open_given(&ctx, &decks[2]);
    let opened = titles();
    assert_eq!(opened.len(), 3, "each next deck in a window of its own");
    assert!(opened[1].contains("bravo-deck"), "{opened:?}");
    assert!(opened[2].contains("charlie-deck"), "{opened:?}");
    assert_eq!(others(&frame(&mut host, &ctx, false)), 2);

    let nothing = dir.path().join("not-a-presentation.txt");
    fs::write(&nothing, "x").unwrap();
    host.open_given(&ctx, &nothing);
    assert_eq!(titles().len(), 3, "no window opens for it");
    assert_eq!(others(&frame(&mut host, &ctx, false)), 2);
}

/// The app that quit and starts again opens one window, as 「시작할 때」 says, whatever number of
/// windows it had: the start page, or the presentation opened last.
#[test]
fn the_app_started_again_opens_one_window_as_the_start_up_setting_says() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("app-data");
    let decks: Vec<PathBuf> = ["alpha-deck", "bravo-deck", "charlie-deck"]
        .iter()
        .map(|name| deck_in(dir.path(), name))
        .collect();
    let ctx = context();
    let fonts = app_fonts();
    // A first run opens alpha; the next opens bravo, then charlie and alpha in windows of
    // their own, and quits with three windows.
    let mut host = host_with_data(&ctx, &fonts, &data);
    host.open_given(&ctx, &decks[0]);
    until_listed(&mut host, &ctx, &data, &decks[0]);
    host.exit();
    drop(host);
    let mut host = host_with_data(&ctx, &fonts, &data);
    host.open_given(&ctx, &decks[1]);
    until_listed(&mut host, &ctx, &data, &decks[1]);
    host.open_given(&ctx, &decks[2]);
    host.open_given(&ctx, &decks[0]);
    assert_eq!(others(&frame(&mut host, &ctx, false)), 2);
    host.exit();
    drop(host);
    assert_eq!(recent(&data)[..2], [decks[1].clone(), decks[0].clone()]);

    for (startup, shows) in [
        (Startup::StartPage, None),
        (Startup::LastDocument, Some("bravo-deck")),
    ] {
        TITLES.with(|titles| titles.borrow_mut().clear());
        let mut first = bare_viewer(Some(Arc::clone(&fonts)), None);
        first.set_app_data(AppData::new(VIEWER, data.clone()));
        first.change_settings(|s| {
            s.startup = startup;
            s.installed_fonts = false;
        });
        first.open_startup();
        let mut again = Host::with_seams(
            &ctx,
            first,
            (Some(Arc::clone(&fonts)), None),
            WindowPlaces::default(),
            seams(),
        );
        assert_eq!(
            others(&frame(&mut again, &ctx, false)),
            0,
            "one window, not the three of before"
        );
        let opened = titles();
        assert_eq!(opened.len(), 1);
        for name in ["alpha-deck", "bravo-deck", "charlie-deck"] {
            assert_eq!(
                opened[0].contains(name),
                shows == Some(name),
                "{startup:?}: {opened:?}"
            );
        }
    }
}

const MONITOR: Display = Display {
    width: 2048,
    height: 1250,
    scale: 200,
};

/// 「새 창」 opens at the outer corner and inner size of the window it copies, as
/// PowerPoint's 「새 창」 does; a presentation opened in a new window takes the place the app
/// data keeps, whatever other windows stand there (no cascade).
#[test]
fn a_new_window_opens_where_powerpoint_opens_it() {
    let info = ViewportInfo {
        monitor_size: Some(vec2(2048.0, 1250.0)),
        native_pixels_per_point: Some(2.0),
        outer_rect: Some(Rect::from_min_size(pos2(300.0, 120.0), vec2(1200.0, 828.0))),
        inner_rect: Some(Rect::from_min_size(pos2(300.0, 148.0), vec2(1200.0, 800.0))),
        ..ViewportInfo::default()
    };
    let (builder, _) =
        Placement::of(&info).open("분기 보고", WindowPlaces::default(), desktop::viewport);
    assert_eq!(builder.position, Some(pos2(300.0, 120.0)));
    assert_eq!(builder.inner_size, Some(vec2(1200.0, 800.0)));

    let kept = WindowPlaces {
        places: vec![Place {
            display: MONITOR,
            x: 100.0,
            y: 180.0,
            width: 1600.0,
            height: 900.0,
            maximized: false,
        }],
    };
    for _ in 0..3 {
        let (builder, _) = Placement::Kept.open("제품 소개", kept.clone(), desktop::viewport);
        assert_eq!(builder.position, Some(pos2(100.0, 180.0)));
        assert_eq!(builder.inner_size, Some(vec2(1600.0, 900.0)));
    }
}
