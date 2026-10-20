//! The opening frames of the mockup's 「뷰어」 groups, each drawn by the viewer in the state the
//! frame shows and kept as a snapshot under `tests/snapshots/` (`UPDATE_SNAPSHOTS=1` writes them
//! again):
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 프레젠테이션 없음」 | `opening_no_presentation` |
//! | 「뷰어 · 최근 목록 없음」 | `opening_no_recent` |
//! | 「뷰어 · 최근 목록을 읽을 수 없음」 | `opening_recent_unread` |
//! | 「뷰어 · 새 버전의 최근 목록」 | `opening_recent_newer` |
//! | 「뷰어 · 찾을 수 없는 최근 프레젠테이션」 | `opening_recent_gone` |
//! | 「뷰어 · 열 수 없는 파일」 | `opening_not_a_presentation` |
//! | 「뷰어 · 읽을 수 없는 폴더」 | `opening_folder_unreadable` |
//! | 「뷰어 · 최근 목록을 저장하지 못함」 | `opening_recent_unsaved` |
//! | 「뷰어 · 프레젠테이션이 아닌 폴더」 | `opening_not_a_presentation_folder` |
//! | 「뷰어 · PPTX를 읽을 수 없음」 | `opening_pptx_unreadable` |
//! | 「뷰어 · PPTX 파일」 | `opening_pptx` |
//!
//! The recent entries of the start page frames name folders and files that are not on disk, so
//! their rows carry no date and the same location on every machine; the date of a real entry
//! is the system's clock in its time zone (`opening.rs` checks it).

mod support;

use std::path::Path;

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_l10n::Language;
use slideglance_look::widgets::MessageKind;
use slideglance_viewer::{OpenRefusal, Viewer};
use support::{common, deck_in, pptx_in, scratch, viewer_in};

/// The window the frames are drawn in, as the mockup's frames are.
const WINDOW: (f32, f32) = (1280.0, 800.0);

/// The recent list of the start page frames: two folders and a PPTX file that are not on
/// disk, most recent first.
const RECENT: &str = r#"{"schema": 1, "entries": [
    {"path": "/Decks/분기 보고", "kind": "folder", "opened": 3},
    {"path": "/Decks/제품 소개", "kind": "folder", "opened": 2},
    {"path": "/Decks/2026 사업계획.pptx", "kind": "pptx", "opened": 1}
]}"#;

struct State {
    viewer: Viewer,
    ready: bool,
}

/// `viewer` drawn in Korean in the window, its look applied with the app font set.
fn harness(mut viewer: Viewer) -> Harness<'static, State> {
    viewer.set_language(Language::Korean);
    let mut harness = Harness::builder()
        .with_size(vec2(WINDOW.0, WINDOW.1))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, s: &mut State| {
                if !s.ready {
                    let language = s.viewer.language();
                    s.viewer
                        .look_mut()
                        .set_fonts(ui.ctx(), &common::app_fonts(), language);
                    s.viewer.look().apply(ui.ctx());
                    s.ready = true;
                }
                s.viewer.show(ui);
            },
            State {
                viewer,
                ready: false,
            },
        );
    harness.run();
    harness
}

/// A viewer whose app data in `dir` holds `recent` as its recent list.
fn with_recent(dir: &Path, recent: &[u8]) -> Viewer {
    let file = dir.join("app-data").join("recent.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, recent).unwrap();
    viewer_in(dir)
}

/// The kind of the bar `harness`'s viewer shows.
fn bar_kind(harness: &Harness<'_, State>) -> Option<MessageKind> {
    harness.state().viewer.bar().map(|bar| bar.kind)
}

#[test]
fn no_presentation() {
    let dir = scratch("frame-no-presentation");
    let mut h = harness(with_recent(&dir, RECENT.as_bytes()));
    assert!(h.state().viewer.session().is_none());
    assert_eq!(h.state_mut().viewer.recent_rows().len(), 3);
    h.snapshot("opening_no_presentation");
}

#[test]
fn no_recent() {
    let dir = scratch("frame-no-recent");
    let mut h = harness(viewer_in(&dir));
    assert!(h.state().viewer.recent().entries().is_empty());
    assert_eq!(bar_kind(&h), None);
    h.snapshot("opening_no_recent");
}

#[test]
fn recent_unread() {
    let dir = scratch("frame-recent-unread");
    let mut h = harness(with_recent(&dir, b"{ broken"));
    assert_eq!(bar_kind(&h), Some(MessageKind::Info));
    h.snapshot("opening_recent_unread");
}

#[test]
fn recent_newer() {
    let dir = scratch("frame-recent-newer");
    let mut h = harness(with_recent(&dir, br#"{"schema": 2, "entries": []}"#));
    assert_eq!(bar_kind(&h), Some(MessageKind::Info));
    assert!(h.state().viewer.recent().entries().is_empty());
    h.snapshot("opening_recent_newer");
}

#[test]
fn recent_gone() {
    let dir = scratch("frame-recent-gone");
    let mut viewer = with_recent(&dir, RECENT.as_bytes());
    viewer.open_recent(1);
    assert!(matches!(
        viewer.open_refusal(),
        Some(OpenRefusal::NotFound { listed: true, .. })
    ));
    let mut h = harness(viewer);
    assert_eq!(h.state().viewer.recent().entries().len(), 2);
    assert_eq!(bar_kind(&h), Some(MessageKind::Error));
    h.snapshot("opening_recent_gone");
}

#[test]
fn not_a_presentation() {
    let dir = scratch("frame-not-a-presentation");
    let deck = deck_in(&dir, "quarterly");
    let sheet = dir.join("매출.xlsx");
    std::fs::write(&sheet, b"not a presentation").unwrap();
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&deck);
    viewer.open_path(&sheet);
    let mut h = harness(viewer);
    assert!(h.state().viewer.session().is_some());
    assert_eq!(bar_kind(&h), Some(MessageKind::Error));
    h.snapshot("opening_not_a_presentation");
}

#[cfg(unix)]
#[test]
fn folder_unreadable() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("frame-folder-unreadable");
    let deck = deck_in(&dir, "quarterly");
    let other = deck_in(&dir, "locked");
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&deck);
    std::fs::set_permissions(&other, std::fs::Permissions::from_mode(0o000)).unwrap();
    viewer.open_path(&other);
    std::fs::set_permissions(&other, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(
        viewer.open_refusal(),
        Some(OpenRefusal::UnreadableFolder { .. })
    ));
    let mut h = harness(viewer);
    h.snapshot("opening_folder_unreadable");
}

#[test]
fn recent_unsaved() {
    let dir = scratch("frame-recent-unsaved");
    let deck = deck_in(&dir, "quarterly");
    std::fs::create_dir_all(dir.join("app-data").join("recent.json").join("in-the-way")).unwrap();
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&deck);
    let mut h = harness(viewer);
    assert_eq!(bar_kind(&h), Some(MessageKind::Warning));
    h.snapshot("opening_recent_unsaved");
}

#[test]
fn not_a_presentation_folder() {
    let dir = scratch("frame-not-a-presentation-folder");
    let deck = deck_in(&dir, "quarterly");
    let other = dir.join("자료");
    std::fs::create_dir_all(&other).unwrap();
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&deck);
    viewer.open_path(&other);
    let mut h = harness(viewer);
    assert_eq!(bar_kind(&h), Some(MessageKind::Error));
    h.snapshot("opening_not_a_presentation_folder");
}

#[test]
fn pptx_unreadable() {
    let dir = scratch("frame-pptx-unreadable");
    let deck = deck_in(&dir, "quarterly");
    let broken = dir.join("broken.pptx");
    std::fs::write(&broken, b"not a package").unwrap();
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&deck);
    viewer.open_path(&broken);
    let mut h = harness(viewer);
    assert_eq!(bar_kind(&h), Some(MessageKind::Error));
    h.snapshot("opening_pptx_unreadable");
}

#[test]
fn pptx() {
    let dir = scratch("frame-pptx");
    let file = pptx_in(&dir, "Plan 2026.pptx");
    let mut viewer = viewer_in(&dir);
    viewer.open_path(&file);
    let mut h = harness(viewer);
    assert_eq!(bar_kind(&h), None);
    assert_eq!(
        h.state().viewer.window_title().as_str(),
        "Plan 2026 · 읽기 전용"
    );
    h.snapshot("opening_pptx");
}

/// The start page's buttons act: 「찾아보기…」 asks for the open dialog, a row opens its entry
/// (here one that is gone, which leaves the list with its bar), and the bar's buttons close it
/// or ask for the dialog again.
#[test]
fn the_start_page_and_its_bar_act() {
    let dir = scratch("frame-start-acts");
    let mut h = harness(with_recent(&dir, RECENT.as_bytes()));
    h.get_by_label("찾아보기…").click();
    h.run();
    assert!(h.state_mut().viewer.take_open_request());

    h.get_by_label("제품 소개").click();
    h.run();
    assert!(matches!(
        h.state().viewer.open_refusal(),
        Some(OpenRefusal::NotFound { listed: true, .. })
    ));
    assert_eq!(h.state().viewer.recent().entries().len(), 2);

    h.get_by_label("다른 폴더 열기…").click();
    h.run();
    assert!(h.state_mut().viewer.take_open_request());
    assert_eq!(bar_kind(&h), None);

    h.state_mut().viewer.open_recent(0);
    h.run();
    assert_eq!(bar_kind(&h), Some(MessageKind::Error));
    h.get_by_label("닫기").click();
    h.run();
    assert_eq!(bar_kind(&h), None);
    assert!(!h.state_mut().viewer.take_open_request());
}
