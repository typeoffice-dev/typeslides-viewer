//! The host's window list (viewer.md 「상태의 소유와 한도」 열린 창): each window owns one viewer
//! and one session, and closing a window lets both go. The host is made over [`Seams`] of its
//! own, so no system menu bar is built and no app data of the person running the test is read.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use eframe::egui::{Context, ViewportId};
use slideglance_font::{AppFonts, DirectorySource};
use slideglance_viewer::AppCore;
use slideglance_viewer::VIEWER;
use slideglance_viewer::Viewer;
use slideglance_viewer::app_data::AppData;
use slideglance_viewer::commands::{Command, commands};
use slideglance_viewer::dispatch::DispatchCore;
use slideglance_viewer::opening::OpeningCore;
use slideglance_viewer::settings::Startup;
use typecore_app::font_store::FontStore;
use typecore_app::window_place::WindowPlaces;
use typecore_commands::CoreCommand;

use crate::dialogs::Answered;

use super::{Asked, Host, MenuSlot, Seams};

/// How many times a window is opened and closed.
const K: usize = 6;

/// The viewer of a window of a host under test: the app font set and nothing the system adds.
fn bare_viewer(fonts: Option<Arc<AppFonts>>, _store: Option<FontStore>) -> Viewer {
    let mut viewer = Viewer::default();
    viewer.set_app_fonts(fonts);
    viewer.answer_open();
    viewer
}

fn seams() -> Seams {
    Seams {
        menu: |_, _| MenuSlot::default(),
        viewer: bare_viewer,
    }
}

/// The app font set `$SLIDEGLANCE_FONTS` names.
fn app_fonts() -> Arc<AppFonts> {
    let dir = std::env::var_os("SLIDEGLANCE_FONTS")
        .map(PathBuf::from)
        .expect("SLIDEGLANCE_FONTS names the app font set");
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
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/slideglance-canvas/tests/deck"),
        &deck,
    );
    fs::canonicalize(&deck).unwrap()
}

/// A host over its first window and the app font set `fonts`.
fn host_over(ctx: &Context, fonts: &Arc<AppFonts>) -> Host {
    Host::with_seams(
        ctx,
        bare_viewer(Some(Arc::clone(fonts)), None),
        (Some(Arc::clone(fonts)), None),
        WindowPlaces::default(),
        seams(),
    )
}

/// Frames the windows' viewers until every presentation they were asked to open has opened.
fn until_open(host: &mut Host, ctx: &Context) {
    let end = Instant::now() + Duration::from_secs(120);
    while host.windows.iter().any(|w| w.viewer.opening_pending()) {
        assert!(Instant::now() < end, "a presentation never opened");
        sleep(Duration::from_millis(5));
        for window in &mut host.windows {
            window.viewer.logic(ctx);
        }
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

/// Each window opened over a presentation is one more viewer with a session of its own, and
/// closing it lets that viewer and session go: the app font set and the pictures the windows
/// share are held as many times as before the window opened.
#[test]
fn closing_a_window_lets_go_of_its_viewer_and_its_session() {
    let dir = tempfile::tempdir().unwrap();
    let deck = deck_in(dir.path(), "deck");
    let ctx = Context::default();
    let fonts = app_fonts();
    let mut host = host_over(&ctx, &fonts);
    let (fonts_held, images_held) = (Arc::strong_count(&fonts), Arc::strong_count(&host.images));
    assert_eq!(host.windows.len(), 1);

    // A presentation already open is brought forward, so each window has a copy of its own.
    let other = deck_in(dir.path(), "other");
    host.open(&ctx, ViewportId::ROOT, &deck, true);
    until_open(&mut host, &ctx);
    let one = Arc::strong_count(&fonts);
    host.open(&ctx, ViewportId::ROOT, &other, true);
    until_open(&mut host, &ctx);
    let two = Arc::strong_count(&fonts);
    assert_eq!(host.windows.len(), 3, "the list holds a window for each");
    let shown: Vec<_> = host
        .windows
        .iter()
        .skip(1)
        .map(|w| w.viewer.presentation_path())
        .collect();
    assert!(
        shown.iter().all(Option::is_some),
        "each shows its presentation"
    );
    assert_ne!(shown[0], shown[1], "each its own");
    assert!(one > fonts_held, "a window reads the app font set");
    assert_eq!(
        two - one,
        one - fonts_held,
        "each window holds the app font set as many times as the one before"
    );
    assert!(Arc::strong_count(&host.images) > images_held);

    host.close(&ctx, 2);
    assert_eq!(host.windows.len(), 2);
    host.close(&ctx, 1);
    assert_eq!(host.windows.len(), 1);
    until_held("the app font set", fonts_held, || Arc::strong_count(&fonts));
    until_held("the pictures", images_held, || {
        Arc::strong_count(&host.images)
    });
}

/// Opening a window over a presentation and closing it K times leaves the list, and what the
/// windows hold of the app, as it was before the first.
#[test]
fn opening_and_closing_a_window_k_times_leaves_the_window_list_flat() {
    let dir = tempfile::tempdir().unwrap();
    let deck = deck_in(dir.path(), "deck");
    let ctx = Context::default();
    let fonts = app_fonts();
    let mut host = host_over(&ctx, &fonts);
    let (fonts_held, images_held) = (Arc::strong_count(&fonts), Arc::strong_count(&host.images));
    let mut open = Vec::new();
    for _ in 0..K {
        host.open(&ctx, ViewportId::ROOT, &deck, true);
        until_open(&mut host, &ctx);
        assert_eq!(host.windows.len(), 2);
        open.push((Arc::strong_count(&fonts), Arc::strong_count(&host.images)));
        host.close(&ctx, 1);
        assert_eq!(host.windows.len(), 1);
        until_held("the app font set", fonts_held, || Arc::strong_count(&fonts));
        until_held("the pictures", images_held, || {
            Arc::strong_count(&host.images)
        });
    }
    assert!(
        open.windows(2).all(|pair| pair[0] == pair[1]),
        "an open window holds as much each time: {open:?}"
    );
}

/// The windows open after a deck window is closed and its deck opened again are the windows
/// that were open before the close and a new window for the deck: the closed window's place in
/// the list is gone, not kept for the reopened one.
#[test]
fn the_open_windows_after_a_close_and_a_reopen_are_the_ones_left_and_the_new_one() {
    let dir = tempfile::tempdir().unwrap();
    let deck = deck_in(dir.path(), "deck");
    let ctx = Context::default();
    let fonts = app_fonts();
    let mut host = host_over(&ctx, &fonts);
    host.open(&ctx, ViewportId::ROOT, &deck, true);
    until_open(&mut host, &ctx);
    let ids = |host: &Host| host.shown().map(|w| w.id).collect::<Vec<_>>();
    let before = ids(&host);
    assert_eq!(before.len(), 2);

    host.close(&ctx, 1);
    assert_eq!(
        ids(&host),
        vec![ViewportId::ROOT],
        "only the first window is left"
    );
    host.open(&ctx, ViewportId::ROOT, &deck, true);
    until_open(&mut host, &ctx);
    let after = ids(&host);
    assert_eq!(after.len(), 2);
    assert_eq!(after[0], ViewportId::ROOT);
    assert_ne!(
        after[1], before[1],
        "the reopened deck has a window of its own"
    );
    assert_eq!(host.front, after[1], "and it is the one in front");
}

/// A host over a first window whose app data is the folder `data` (the recent list and the
/// settings the windows share).
fn host_with_data(ctx: &Context, fonts: &Arc<AppFonts>, data: &Path) -> Host {
    let mut first = bare_viewer(Some(Arc::clone(fonts)), None);
    first.set_app_data(AppData::new(VIEWER, data.to_path_buf()));
    Host::with_seams(
        ctx,
        first,
        (Some(Arc::clone(fonts)), None),
        WindowPlaces::default(),
        seams(),
    )
}

/// Closes the last window of a host whose first window shows `deck`.
fn host_without_a_window(ctx: &Context, fonts: &Arc<AppFonts>, data: &Path, deck: &Path) -> Host {
    let mut host = host_with_data(ctx, fonts, data);
    host.open_given(ctx, deck);
    until_open(&mut host, ctx);
    assert!(host.windows[0].viewer.shows_presentation());
    host.close(ctx, 0);
    host
}

/// Closing the last window keeps the app running with no window shown; the commands then are the
/// start page's, 「열기」 brings the start page's window back and asks its dialog for that
/// window, and a recent entry opens in a window it brings back.
#[test]
fn closing_the_last_window_keeps_the_app_running_with_the_start_pages_commands() {
    let dir = tempfile::tempdir().unwrap();
    let deck = deck_in(dir.path(), "deck");
    let data = dir.path().join("app-data");
    let ctx = Context::default();
    let fonts = app_fonts();
    let mut host = host_without_a_window(&ctx, &fonts, &data, &deck);
    assert!(!host.root_shown, "no window is shown");
    assert!(host.shown().next().is_none());
    assert_eq!(host.windows.len(), 1, "the host and its list stay");
    assert!(!host.windows[0].viewer.shows_presentation());
    let start = host.viewer();
    for spec in commands() {
        assert_eq!(
            host.windows[0].viewer.enabled(spec.command),
            start.enabled(spec.command),
            "{:?} is enabled as the start page enables it",
            spec.command
        );
    }

    host.windows[0]
        .asked
        .push(Asked::Command(Command::Core(CoreCommand::Open)));
    host.hidden_root(&ctx);
    assert!(host.root_shown, "the start page's window is shown");
    assert_eq!(host.front, ViewportId::ROOT);
    assert_eq!(
        host.dialogs.waiting_windows(),
        vec![ViewportId::ROOT],
        "its sheet is asked for that window"
    );

    host.close(&ctx, 0);
    host.windows[0]
        .viewer
        .set_app_data(AppData::new(VIEWER, data));
    host.windows[0].asked.push(Asked::Recent(0));
    host.hidden_root(&ctx);
    until_open(&mut host, &ctx);
    assert!(
        host.root_shown,
        "a recent entry opens in a window it brings back"
    );
    assert_eq!(host.windows.len(), 1);
    assert_eq!(host.windows[0].viewer.presentation_path(), Some(deck));
}

/// A press on the Dock icon with no window shown opens the start page's window, and with a
/// window shown opens none.
#[cfg(target_os = "macos")]
#[test]
fn the_dock_icon_opens_the_start_page_only_when_no_window_is_shown() {
    let dir = tempfile::tempdir().unwrap();
    let deck = deck_in(dir.path(), "deck");
    let ctx = Context::default();
    let fonts = app_fonts();
    let mut host = host_without_a_window(&ctx, &fonts, &dir.path().join("app-data"), &deck);
    host.reopen(&ctx);
    assert!(host.root_shown);
    assert!(
        !host.windows[0].viewer.shows_presentation(),
        "the start page"
    );
    host.reopen(&ctx);
    assert_eq!(
        host.shown().count(),
        1,
        "nothing more opens while a window is shown"
    );
}

/// The paths given on the command line open in the order given: the first in the first window,
/// each next in a window of its own after it; a path that opens nothing is refused in the window
/// that opened it and opens no window.
#[test]
fn the_paths_on_the_command_line_open_in_the_order_given() {
    let dir = tempfile::tempdir().unwrap();
    let decks: Vec<PathBuf> = ["a", "b", "c"]
        .iter()
        .map(|name| deck_in(dir.path(), name))
        .collect();
    let ctx = Context::default();
    let fonts = app_fonts();
    let mut host = host_over(&ctx, &fonts);
    for deck in &decks {
        host.open_given(&ctx, deck);
        until_open(&mut host, &ctx);
    }
    let shown: Vec<_> = host.shown().map(|w| w.viewer.presentation_path()).collect();
    assert_eq!(
        shown,
        decks.iter().cloned().map(Some).collect::<Vec<_>>(),
        "in the order given"
    );
    let nothing = dir.path().join("not-a-presentation.txt");
    fs::write(&nothing, "x").unwrap();
    host.open_given(&ctx, &nothing);
    assert_eq!(host.windows.len(), 3, "no window opens for it");
    assert!(
        host.windows[0].viewer.open_refusal().is_some(),
        "the window that opened it tells it"
    );
}

/// A dialog's answer reaches the window that asked; one whose window closed meanwhile is dropped.
#[test]
fn a_dialog_answered_after_its_window_closed_opens_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let deck = deck_in(dir.path(), "deck");
    let other = deck_in(dir.path(), "other");
    let ctx = Context::default();
    let fonts = app_fonts();
    let mut host = host_over(&ctx, &fonts);
    host.open(&ctx, ViewportId::ROOT, &deck, true);
    until_open(&mut host, &ctx);
    let (asker, count) = (host.windows[1].id, host.windows.len());
    host.close(&ctx, 1);
    host.answer(&ctx, asker, Answered::Open(Some(other.clone())));
    assert_eq!(host.windows.len(), count - 1, "the answer opened no window");
    assert!(host.windows.iter().all(|w| !w.viewer.opening_pending()));

    host.answer(&ctx, ViewportId::ROOT, Answered::Open(Some(other.clone())));
    until_open(&mut host, &ctx);
    assert!(
        host.shown()
            .any(|w| w.viewer.presentation_path() == Some(other.clone())),
        "an answer for a window still open is taken"
    );
}

/// The app that quit and starts again opens one window, as 「시작할 때」 says, whatever number of
/// windows it had.
#[test]
fn the_app_started_again_opens_one_window_as_the_start_up_setting_says() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("app-data");
    let decks: Vec<PathBuf> = ["a", "b", "c"]
        .iter()
        .map(|name| deck_in(dir.path(), name))
        .collect();
    let ctx = Context::default();
    let fonts = app_fonts();
    let mut host = host_with_data(&ctx, &fonts, &data);
    for deck in &decks {
        host.open_given(&ctx, deck);
        until_open(&mut host, &ctx);
    }
    assert_eq!(host.windows.len(), 3);
    let last = host.windows[0].viewer.recent().entries()[0].path.clone();
    host.exit();
    drop(host);

    for (startup, shows) in [
        (Startup::StartPage, None),
        (Startup::LastPresentation, Some(last.clone())),
    ] {
        let mut first = bare_viewer(Some(Arc::clone(&fonts)), None);
        first.set_app_data(AppData::new(VIEWER, data.clone()));
        first.change_settings(|s| s.startup = startup);
        first.open_startup();
        let mut again = Host::with_seams(
            &ctx,
            first,
            (Some(Arc::clone(&fonts)), None),
            WindowPlaces::default(),
            seams(),
        );
        until_open(&mut again, &ctx);
        assert_eq!(
            again.windows.len(),
            1,
            "one window, not the three of before"
        );
        assert_eq!(again.windows[0].viewer.presentation_path(), shows);
    }
}
