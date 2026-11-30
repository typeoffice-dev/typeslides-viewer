//! The host's window list: each window owns one app, and closing a window lets that app go;
//! windows open, close, come back and take the dialogs' answers as the host keeps them. The host
//! runs over the app's test product (`typecore_app::test_app`), whose documents only ever open,
//! with seams of its own, so no system menu bar is built and no app data of the person running
//! the test is read.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui::{Context, Rect, ViewportBuilder, ViewportId, ViewportInfo, pos2, vec2};
use typecore_app::dispatch::DispatchCore;
use typecore_app::hooks::AppHooks;
use typecore_app::keys::VIEWER_SETTINGS_BACK;
use typecore_app::opening::OpeningCore;
use typecore_app::window_place::{Display, Place, WindowPlaces};
use typecore_apphost::recent::RecentEntry;
use typecore_commands::{Command, CoreCommand};

use typecore_app::test_app::{DOC_KIND, TestProduct};

use super::{Asked, DesktopProduct, Host, MenuSlot, Placement, Seams};
use crate::dialogs::{Answered, Rfd};

/// The pictures the windows of the tests' product share: nothing but the sharing.
struct Images;

/// The app's test product as the host takes it.
struct TestDesktop;

impl DesktopProduct for TestDesktop {
    type App = TestProduct;
    type Settings = ();

    fn settings(_: &TestProduct) -> &() {
        &()
    }

    fn installed_fonts_wanted(_: &TestProduct) -> bool {
        false
    }

    type Images = Images;

    fn images() -> Images {
        Images
    }

    fn share_images(app: &mut TestProduct, images: Arc<Images>) {
        app.keep(images);
    }

    fn press_counts(_: &mut TestProduct, _: Vec<u32>) {}

    fn follows_pointer_path(_: &TestProduct) -> bool {
        false
    }

    fn reread_app_data(app: &mut TestProduct) {
        app.app_mut().recent_loaded();
    }

    fn installed_fonts_changed(_: &mut TestProduct) {}
}

/// How many times a window is opened and closed.
const K: usize = 6;

/// A window's viewport titled `title`, at the last place `places` keeps.
fn viewport(title: &str, places: &WindowPlaces) -> ViewportBuilder {
    let builder = ViewportBuilder::default().with_title(title);
    match places.places.last() {
        Some(place) => builder
            .with_position(pos2(place.x, place.y))
            .with_inner_size(vec2(place.width, place.height)),
        None => builder,
    }
}

fn seams() -> Seams<TestDesktop> {
    Seams {
        menu: |_, _| MenuSlot::default(),
        app: |_, _| TestProduct::default(),
        viewport,
        dialogs: Rfd::new(&["doc"], "doc"),
        installed_only: VIEWER_SETTINGS_BACK,
        menu_failed: VIEWER_SETTINGS_BACK,
    }
}

/// A host over the first window's app `first`.
fn host_over(ctx: &Context, first: TestProduct) -> Host<TestDesktop> {
    Host::with_seams(ctx, first, (None, None), WindowPlaces::default(), seams())
}

/// A document of the tests' product: the file `name.doc` in `dir`.
fn document(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(format!("{name}.doc"));
    fs::write(&path, name).unwrap();
    fs::canonicalize(&path).unwrap()
}

/// Each window opened over a document is one more app, and closing it lets that app go: the
/// pictures the windows share are held as many times as before the window opened.
#[test]
fn closing_a_window_lets_go_of_its_app() {
    let dir = tempfile::tempdir().unwrap();
    let (one, two) = (document(dir.path(), "one"), document(dir.path(), "two"));
    let ctx = Context::default();
    let mut host = host_over(&ctx, TestProduct::default());
    let held = Arc::strong_count(&host.images);
    assert_eq!(host.windows.len(), 1);

    host.open(&ctx, ViewportId::ROOT, &one, true);
    host.open(&ctx, ViewportId::ROOT, &two, true);
    assert_eq!(host.windows.len(), 3, "the list holds a window for each");
    let shown: Vec<_> = host
        .windows
        .iter()
        .skip(1)
        .map(|w| w.app.app().document_path())
        .collect();
    assert_eq!(shown, [Some(one), Some(two)], "each its own document");
    assert_eq!(
        Arc::strong_count(&host.images),
        held + 2,
        "each window's app holds the shared pictures once"
    );

    host.close(&ctx, 2);
    assert_eq!(host.windows.len(), 2);
    host.close(&ctx, 1);
    assert_eq!(host.windows.len(), 1);
    assert_eq!(
        Arc::strong_count(&host.images),
        held,
        "a closed window's app is let go"
    );
}

/// Opening a window over a document and closing it K times leaves the list, and what the
/// windows hold of the app, as it was before the first.
#[test]
fn opening_and_closing_a_window_k_times_leaves_the_window_list_flat() {
    let dir = tempfile::tempdir().unwrap();
    let doc = document(dir.path(), "doc");
    let ctx = Context::default();
    let mut host = host_over(&ctx, TestProduct::default());
    let held = Arc::strong_count(&host.images);
    for _ in 0..K {
        host.open(&ctx, ViewportId::ROOT, &doc, true);
        assert_eq!(host.windows.len(), 2);
        assert_eq!(Arc::strong_count(&host.images), held + 1);
        host.close(&ctx, 1);
        assert_eq!(host.windows.len(), 1);
        assert_eq!(Arc::strong_count(&host.images), held);
    }
}

/// The windows open after a document's window is closed and the document opened again are the
/// windows that were open before the close and a new window for the document: the closed
/// window's place in the list is gone, not kept for the reopened one.
#[test]
fn the_open_windows_after_a_close_and_a_reopen_are_the_ones_left_and_the_new_one() {
    let dir = tempfile::tempdir().unwrap();
    let doc = document(dir.path(), "doc");
    let ctx = Context::default();
    let mut host = host_over(&ctx, TestProduct::default());
    host.open(&ctx, ViewportId::ROOT, &doc, true);
    let ids = |host: &Host<TestDesktop>| host.shown().map(|w| w.id).collect::<Vec<_>>();
    let before = ids(&host);
    assert_eq!(before.len(), 2);

    host.close(&ctx, 1);
    assert_eq!(
        ids(&host),
        vec![ViewportId::ROOT],
        "only the first window is left"
    );
    host.open(&ctx, ViewportId::ROOT, &doc, true);
    let after = ids(&host);
    assert_eq!(after.len(), 2);
    assert_eq!(after[0], ViewportId::ROOT);
    assert_ne!(
        after[1], before[1],
        "the reopened document has a window of its own"
    );
    assert_eq!(host.front, after[1], "and it is the one in front");
}

/// A host whose first window, reading its app data from `data`, opened `doc` and listed it
/// among the recent documents, and then closed: no window is shown.
fn host_without_a_window(ctx: &Context, data: &Path, doc: &Path) -> Host<TestDesktop> {
    let mut first = TestProduct::default();
    first.read_data(data);
    let mut host = host_over(ctx, first);
    host.open_given(ctx, doc);
    assert!(host.windows[0].app.app().shows_document());
    host.windows[0].app.app_mut().remember(RecentEntry {
        path: doc.to_path_buf(),
        kind: DOC_KIND,
        opened: 1,
    });
    host.close(ctx, 0);
    host
}

/// Closing the last window keeps the app running with no window shown and the first window's
/// app a new one, whose commands are a new app's; 「열기」 brings the first window back and asks
/// its dialog for it, and a recent entry opens in a window it brings back.
#[test]
fn closing_the_last_window_keeps_the_app_running_with_a_new_app() {
    let dir = tempfile::tempdir().unwrap();
    let doc = document(dir.path(), "doc");
    let data = dir.path().join("app-data");
    let ctx = Context::default();
    let mut host = host_without_a_window(&ctx, &data, &doc);
    assert!(!host.root_shown, "no window is shown");
    assert!(host.shown().next().is_none());
    assert_eq!(host.windows.len(), 1, "the host and its list stay");
    assert!(!host.windows[0].app.app().shows_document());
    let start = host.new_app();
    for spec in start.command_rows() {
        assert_eq!(
            host.windows[0].app.enabled(spec.command),
            start.enabled(spec.command),
            "{:?} is enabled as a new app enables it",
            spec.command
        );
    }

    host.windows[0]
        .asked
        .push(Asked::Command(Command::Core(CoreCommand::Open)));
    host.hidden_root(&ctx);
    assert!(host.root_shown, "the first window is shown for the dialog");
    assert_eq!(host.front, ViewportId::ROOT);

    host.close(&ctx, 0);
    host.windows[0].app.read_data(&data);
    host.windows[0].asked.push(Asked::Recent(0));
    host.hidden_root(&ctx);
    assert!(
        host.root_shown,
        "a recent entry opens in a window it brings back"
    );
    assert_eq!(host.windows.len(), 1);
    assert_eq!(host.windows[0].app.app().document_path(), Some(doc));
}

/// A press on the Dock icon with no window shown opens a new app's window, and with a window
/// shown opens none.
#[cfg(target_os = "macos")]
#[test]
fn the_dock_icon_opens_a_window_only_when_none_is_shown() {
    let dir = tempfile::tempdir().unwrap();
    let doc = document(dir.path(), "doc");
    let ctx = Context::default();
    let mut host = host_without_a_window(&ctx, &dir.path().join("app-data"), &doc);
    host.reopen(&ctx);
    assert!(host.root_shown);
    assert!(
        !host.windows[0].app.app().shows_document(),
        "a new app's window"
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
    let docs: Vec<PathBuf> = ["a", "b", "c"]
        .iter()
        .map(|name| document(dir.path(), name))
        .collect();
    let ctx = Context::default();
    let mut host = host_over(&ctx, TestProduct::default());
    for doc in &docs {
        host.open_given(&ctx, doc);
    }
    let shown: Vec<_> = host.shown().map(|w| w.app.app().document_path()).collect();
    assert_eq!(
        shown,
        docs.iter().cloned().map(Some).collect::<Vec<_>>(),
        "in the order given"
    );
    let nothing = dir.path().join("not-a-document.txt");
    fs::write(&nothing, "x").unwrap();
    host.open_given(&ctx, &nothing);
    assert_eq!(host.windows.len(), 3, "no window opens for it");
    assert!(
        host.windows[0].app.app().open_refusal().is_some(),
        "the window that opened it tells it"
    );
}

/// A dialog's answer reaches the window that asked; one whose window closed meanwhile is dropped.
#[test]
fn a_dialog_answered_after_its_window_closed_opens_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (doc, other) = (document(dir.path(), "doc"), document(dir.path(), "other"));
    let ctx = Context::default();
    let mut host = host_over(&ctx, TestProduct::default());
    host.open(&ctx, ViewportId::ROOT, &doc, true);
    let (asker, count) = (host.windows[1].id, host.windows.len());
    host.close(&ctx, 1);
    host.answer(&ctx, asker, Answered::Open(Some(other.clone())));
    assert_eq!(host.windows.len(), count - 1, "the answer opened no window");
    assert!(
        host.windows
            .iter()
            .all(|w| w.app.app().document_path().is_none())
    );

    host.answer(&ctx, ViewportId::ROOT, Answered::Open(Some(other.clone())));
    assert!(
        host.shown()
            .any(|w| w.app.app().document_path() == Some(other.clone())),
        "an answer for a window still open is taken"
    );
}

/// A host made over a first app that opened a document has that one window, showing it: the
/// windows of an earlier run of the app are not opened again.
#[test]
fn a_host_starts_with_its_first_window_alone() {
    let dir = tempfile::tempdir().unwrap();
    let doc = document(dir.path(), "doc");
    let ctx = Context::default();
    let mut first = TestProduct::default();
    first.open_path(&doc);
    let host = host_over(&ctx, first);
    assert_eq!(host.windows.len(), 1);
    assert!(host.root_shown);
    assert_eq!(host.windows[0].app.app().document_path(), Some(doc));
}

const MONITOR: Display = Display {
    width: 2048,
    height: 1250,
    scale: 200,
};

/// 「새 창」 opens at the outer corner and inner size of the window it copies; a window opened
/// for a document takes the place the app data keeps, whatever other windows stand there (no
/// cascade).
#[test]
fn a_new_window_opens_where_the_window_it_copies_stands_or_at_the_kept_place() {
    let info = ViewportInfo {
        monitor_size: Some(vec2(2048.0, 1250.0)),
        native_pixels_per_point: Some(2.0),
        outer_rect: Some(Rect::from_min_size(pos2(300.0, 120.0), vec2(1200.0, 828.0))),
        inner_rect: Some(Rect::from_min_size(pos2(300.0, 148.0), vec2(1200.0, 800.0))),
        ..ViewportInfo::default()
    };
    let copy = Placement::of(&info);
    assert_eq!(
        copy,
        Placement::At {
            at: pos2(300.0, 120.0),
            size: vec2(1200.0, 800.0),
            display: Some(MONITOR),
        }
    );
    let (builder, _) = copy.open("copy", WindowPlaces::default(), viewport);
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
        let (builder, _) = Placement::Kept.open("kept", kept.clone(), viewport);
        assert_eq!(builder.position, Some(pos2(100.0, 180.0)));
        assert_eq!(builder.inner_size, Some(vec2(1600.0, 900.0)));
    }
    assert_eq!(Placement::of(&ViewportInfo::default()), Placement::Kept);
}
