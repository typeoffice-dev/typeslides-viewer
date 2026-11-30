//! The opening frames of the mockup's 「뷰어」 groups, each drawn by the viewer in the state the
//! frame shows and kept as a snapshot under `tests/snapshots/` (`UPDATE_SNAPSHOTS=1` writes them
//! again):
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 프레젠테이션 없음」 | `opening_no_presentation` |
//! | 「뷰어 · 어둡게 · 프레젠테이션 없음」 | `opening_no_presentation_dark` |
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

#[path = "../../typecore-look/tests/common/pseudo.rs"]
mod pseudo;
mod support;

use std::path::Path;

use egui::{Rect, Theme, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_viewer::SlidesRefusal;
use slideglance_viewer::Viewer;
use support::{KITTEST_MARGIN, common, deck_in, pptx_in, scratch, viewer_in};
use typecore_app::AppCore;
use typecore_app::hosts::HostsCore;
use typecore_app::opening::OpeningCore;
use typecore_app::refusal::OpenRefusal;
use typecore_l10n::Language;
use typecore_look::form::Metrics;
use typecore_look::tokens::window::WINDOW_BUTTONS_WIDTH;
use typecore_look::widgets::MessageKind;

/// The window the frames are drawn in, as the mockup's frames are.
const WINDOW: (f32, f32) = (1280.0, 800.0);

/// The windows the fit run draws each frame in: the largest, a laptop and the smallest the
/// viewer opens.
const WINDOWS: [(f32, f32); 3] = [(1280.0, 800.0), (1024.0, 640.0), (800.0, 600.0)];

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

/// `viewer` drawn in `language` in a window of `size` with the title bar, its look applied with
/// the app font set as the apps apply it.
fn harness_in(mut viewer: Viewer, language: Language, size: (f32, f32)) -> Harness<'static, State> {
    viewer.set_language(language);
    // As the macOS app draws it, under the system's window buttons.
    viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    let mut harness = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(size.0, size.1))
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

/// `viewer` drawn in Korean in the mockup's window.
fn harness(viewer: Viewer) -> Harness<'static, State> {
    harness_in(viewer, Language::Korean, WINDOW)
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

/// A viewer showing the presentation folder `quarterly` in `dir` that was then asked to open
/// `chosen`, which `make` puts in `dir`.
fn refused(dir: &Path, make: impl FnOnce(&Path) -> std::path::PathBuf) -> Viewer {
    let deck = deck_in(dir, "quarterly");
    let chosen = make(dir);
    let mut viewer = viewer_in(dir);
    viewer.open_path(&deck);
    support::opened(&mut viewer);
    viewer.open_path(&chosen);
    support::opened(&mut viewer);
    viewer
}

fn no_presentation_state(dir: &Path) -> Viewer {
    with_recent(dir, RECENT.as_bytes())
}

fn no_recent_state(dir: &Path) -> Viewer {
    viewer_in(dir)
}

fn recent_unread_state(dir: &Path) -> Viewer {
    with_recent(dir, b"{ broken")
}

fn recent_newer_state(dir: &Path) -> Viewer {
    with_recent(dir, br#"{"schema": 2, "entries": []}"#)
}

fn recent_gone_state(dir: &Path) -> Viewer {
    let mut viewer = with_recent(dir, RECENT.as_bytes());
    viewer.open_recent(1);
    support::opened(&mut viewer);
    viewer
}

fn not_a_presentation_state(dir: &Path) -> Viewer {
    refused(dir, |dir| {
        let sheet = dir.join("매출.xlsx");
        std::fs::write(&sheet, b"not a presentation").unwrap();
        sheet
    })
}

/// The folder `locked` refused as unreadable: its permissions are taken away for the open
/// and given back after it.
#[cfg(unix)]
fn folder_unreadable_state(dir: &Path) -> Viewer {
    use std::os::unix::fs::PermissionsExt;
    let deck = deck_in(dir, "quarterly");
    let other = deck_in(dir, "locked");
    let mut viewer = viewer_in(dir);
    viewer.open_path(&deck);
    support::opened(&mut viewer);
    std::fs::set_permissions(&other, std::fs::Permissions::from_mode(0o000)).unwrap();
    viewer.open_path(&other);
    support::opened(&mut viewer);
    std::fs::set_permissions(&other, std::fs::Permissions::from_mode(0o755)).unwrap();
    viewer
}

fn recent_unsaved_state(dir: &Path) -> Viewer {
    let deck = deck_in(dir, "quarterly");
    std::fs::create_dir_all(dir.join("app-data").join("recent.json").join("in-the-way")).unwrap();
    let mut viewer = viewer_in(dir);
    viewer.open_path(&deck);
    support::opened(&mut viewer);
    viewer
}

fn not_a_presentation_folder_state(dir: &Path) -> Viewer {
    refused(dir, |dir| {
        let other = dir.join("자료");
        std::fs::create_dir_all(&other).unwrap();
        other
    })
}

fn pptx_unreadable_state(dir: &Path) -> Viewer {
    refused(dir, |dir| {
        let broken = dir.join("broken.pptx");
        std::fs::write(&broken, b"not a package").unwrap();
        broken
    })
}

fn pptx_state(dir: &Path) -> Viewer {
    let file = pptx_in(dir, "Plan 2026.pptx");
    let mut viewer = viewer_in(dir);
    viewer.open_path(&file);
    support::opened(&mut viewer);
    viewer
}

/// Makes the state a frame draws in a folder of its own.
type MakeState = fn(&Path) -> Viewer;

/// Every opening frame: its snapshot name and the state it draws.
const FRAMES: &[(&str, MakeState)] = &[
    ("opening_no_presentation", no_presentation_state),
    ("opening_no_recent", no_recent_state),
    ("opening_recent_unread", recent_unread_state),
    ("opening_recent_newer", recent_newer_state),
    ("opening_recent_gone", recent_gone_state),
    ("opening_not_a_presentation", not_a_presentation_state),
    #[cfg(unix)]
    ("opening_folder_unreadable", folder_unreadable_state),
    ("opening_recent_unsaved", recent_unsaved_state),
    (
        "opening_not_a_presentation_folder",
        not_a_presentation_folder_state,
    ),
    ("opening_pptx_unreadable", pptx_unreadable_state),
    ("opening_pptx", pptx_state),
];

#[test]
fn no_presentation() {
    let mut h = harness(no_presentation_state(&scratch("frame-no-presentation")));
    assert!(h.state().viewer.presentation().is_none());
    assert_eq!(h.state_mut().viewer.recent_rows().len(), 3);
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("opening_no_presentation");
}

/// The start page in the dark theme the system draws.
#[test]
fn no_presentation_dark() {
    let v = no_presentation_state(&scratch("frame-no-presentation-dark"));
    let mut h = harness(v);
    h.input_mut().system_theme = Some(Theme::Dark);
    support::settle(&mut h, |s| &s.viewer);
    assert_eq!(h.ctx.theme(), Theme::Dark);
    h.snapshot("opening_no_presentation_dark");
}

#[test]
fn no_recent() {
    let mut h = harness(no_recent_state(&scratch("frame-no-recent")));
    assert!(h.state().viewer.recent().entries().is_empty());
    assert_eq!(bar_kind(&h), None);
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("opening_no_recent");
}

#[test]
fn recent_unread() {
    let mut h = harness(recent_unread_state(&scratch("frame-recent-unread")));
    assert_eq!(bar_kind(&h), Some(MessageKind::Info));
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("opening_recent_unread");
}

#[test]
fn recent_newer() {
    let mut h = harness(recent_newer_state(&scratch("frame-recent-newer")));
    assert_eq!(bar_kind(&h), Some(MessageKind::Info));
    assert!(h.state().viewer.recent().entries().is_empty());
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("opening_recent_newer");
}

#[test]
fn recent_gone() {
    let mut h = harness(recent_gone_state(&scratch("frame-recent-gone")));
    assert!(matches!(
        h.state().viewer.open_refusal(),
        Some(OpenRefusal::NotFound { listed: true, .. })
    ));
    assert_eq!(h.state().viewer.recent().entries().len(), 2);
    assert_eq!(bar_kind(&h), Some(MessageKind::Error));
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("opening_recent_gone");
}

#[test]
fn not_a_presentation() {
    let mut h = harness(not_a_presentation_state(&scratch(
        "frame-not-a-presentation",
    )));
    assert!(h.state().viewer.presentation().is_some());
    assert!(matches!(
        h.state()
            .viewer
            .open_refusal()
            .and_then(OpenRefusal::product::<SlidesRefusal>),
        Some(SlidesRefusal::NotAPresentation { .. })
    ));
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("opening_not_a_presentation");
}

#[cfg(unix)]
#[test]
fn folder_unreadable() {
    let mut h = harness(folder_unreadable_state(&scratch("frame-folder-unreadable")));
    assert!(matches!(
        h.state().viewer.open_refusal(),
        Some(OpenRefusal::UnreadableFolder { .. })
    ));
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("opening_folder_unreadable");
}

#[test]
fn recent_unsaved() {
    let mut h = harness(recent_unsaved_state(&scratch("frame-recent-unsaved")));
    assert_eq!(bar_kind(&h), Some(MessageKind::Warning));
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("opening_recent_unsaved");
}

#[test]
fn not_a_presentation_folder() {
    let mut h = harness(not_a_presentation_folder_state(&scratch(
        "frame-not-a-presentation-folder",
    )));
    assert!(matches!(
        h.state()
            .viewer
            .open_refusal()
            .and_then(OpenRefusal::product::<SlidesRefusal>),
        Some(SlidesRefusal::NotAPresentationFolder { .. })
    ));
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("opening_not_a_presentation_folder");
}

#[test]
fn pptx_unreadable() {
    let mut h = harness(pptx_unreadable_state(&scratch("frame-pptx-unreadable")));
    assert!(matches!(
        h.state()
            .viewer
            .open_refusal()
            .and_then(OpenRefusal::product::<SlidesRefusal>),
        Some(SlidesRefusal::UnreadablePptx { .. })
    ));
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("opening_pptx_unreadable");
}

#[test]
fn pptx() {
    let mut h = harness(pptx_state(&scratch("frame-pptx")));
    assert_eq!(bar_kind(&h), None);
    assert_eq!(
        h.state().viewer.window_title().as_str(),
        "Plan 2026 · 읽기 전용"
    );
    support::settle(&mut h, |s| &s.viewer);
    h.snapshot("opening_pptx");
}

/// Every opening frame fits in the pseudo language, Korean and English, in every window: no
/// text is cut, runs out of its clip, leaves the screen or lies over another, save a status
/// bar text on the left that ends in an ellipsis.
#[test]
fn every_opening_frame_fits_in_every_language() {
    pseudo::every_language(|language| {
        for size in WINDOWS {
            for (name, state) in FRAMES {
                let dir = scratch(&format!("fits-{name}"));
                let harness = harness_in(state(&dir), language, size);
                // The status bar's left texts shorten with an ellipsis when its right group
                // leaves them too little (viewer.md 「창 구성」 좁은 창); nothing else may.
                pseudo::assert_fits_with_status_bar(
                    harness.output(),
                    Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1)),
                    &format!("{name}, {language:?}, {size:?}"),
                );
            }
        }
    });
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
    support::opened(&mut h.state_mut().viewer);
    h.run();
    assert_eq!(bar_kind(&h), Some(MessageKind::Error));
    h.get_by_label("닫기").click();
    h.run();
    assert_eq!(bar_kind(&h), None);
    assert!(!h.state_mut().viewer.take_open_request());
}

/// 「찾아보기…」 runs 「열기」 through the command table: without an app that answers it, the
/// press asks for nothing.
#[test]
fn browse_runs_open_through_the_command_table() {
    let mut h = harness(Viewer::default());
    h.get_by_label("찾아보기…").click();
    h.run();
    assert!(!h.state_mut().viewer.take_open_request());
    h.state_mut().viewer.answer_open();
    h.get_by_label("찾아보기…").click();
    h.run();
    assert!(h.state_mut().viewer.take_open_request());
}

/// The find field and 「설정」 stand at the toolbar's right end, as 「뷰어 · 기본」 draws them
/// and viewer.md 「창 구성」 puts them; the width the buttons leave lies between 「PDF로
/// 내보내기」 and the field.
#[test]
fn the_find_field_and_settings_stand_at_the_right_end() {
    let h = harness(Viewer::default());
    let settings = h.get_by_label("설정").rect();
    let find = h.get_by_label("슬라이드에서 찾기").rect();
    let export = h.get_by_label("PDF로 내보내기").rect();
    assert!(
        WINDOW.0 - KITTEST_MARGIN - settings.max.x <= 16.0,
        "{settings:?} in a {} wide window",
        WINDOW.0
    );
    assert!(find.max.x <= settings.min.x, "{find:?} {settings:?}");
    assert!(find.min.x - export.max.x > 100.0, "{export:?} {find:?}");
}

/// The toolbar draws as 「뷰어 · 기본」 does: the find field is hinted 「슬라이드에서 찾기」 with its
/// key, and 「설정」 is its icon alone, named for the screen reader and the tooltip.
#[test]
fn the_find_hint_carries_its_key_and_settings_is_an_icon() {
    let h = harness(Viewer::default());
    h.get_by_label("슬라이드에서 찾기");
    let settings = h.get_by_label("설정").rect();
    assert!(
        settings.width() <= Metrics::POINTER.toolbar_icon_width() + 0.5,
        "{settings:?}"
    );
    let named = h.get_by_label("처음부터").rect();
    assert!(
        named.width() > Metrics::POINTER.toolbar_icon_width() + 0.5,
        "{named:?}"
    );
}
