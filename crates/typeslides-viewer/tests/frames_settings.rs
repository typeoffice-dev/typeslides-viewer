//! The settings frames of the mockup's 「뷰어」 groups, each drawn by the viewer in the state the
//! frame shows and kept as a snapshot under `tests/snapshots/` (`UPDATE_SNAPSHOTS=1` writes them
//! again), and what the pages do when their widgets are pressed:
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 설정 · 일반」 | `settings_general` |
//! | 「뷰어 · 어둡게 · 설정 · 일반」 | `settings_general_dark` |
//! | 「뷰어 · 설정 · 표시 언어 목록」 | `settings_language_list` |
//! | 「뷰어 · 설정 · 보기」 | `settings_view` |
//! | 「뷰어 · 설정 · PDF 내보내기」 | `settings_pdf` |
//! | 「뷰어 · 설정 · 접근성」 | `settings_accessibility` |
//! | 「뷰어 · 설정 · 정보」 | `settings_about` |
//! | 「뷰어 · 설정 · 정보 · 버전 정보를 복사함」 | `settings_about_copied` |
//! | 「뷰어 · 설정 · 오픈 소스 라이선스」 | `settings_licenses` |
//! | 「뷰어 · 설정 · 라이선스 전문」 | `settings_license_text` |
//! | 「뷰어 · 설정을 읽을 수 없음」 | `settings_unreadable` |
//! | 「뷰어 · 새 버전의 설정」 | `settings_newer` |
//! | 「뷰어 · 설정을 저장하지 못함」 | `settings_unsaved` |
//!
//! The lines of the 「일반」 frames, 「뷰어 · 설정 · 표시 언어를 바꿈」 among them, are held to the
//! frame's own distances too.
//!
//! The settings menu of a frame lists the sections whose values something reads (일반, 보기, PDF
//! 내보내기, 접근성, 정보); the mockup's frames draw the full menu the later sections complete.

use crate::support;
use typecore_look::fit as pseudo;

use std::path::Path;

use egui::accesskit::Role;
use egui::{Context, Rect, Theme, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use support::{Framed, KITTEST_MARGIN, board, framed, scratch};
use typecore_app::AppCore;
use typecore_app::dispatch::DispatchCore;
use typecore_app::dispatch::Page;
use typecore_app::hosts::HostsCore;
use typecore_app::settings::Motion;
use typecore_app::settings::PdfFolder;
use typecore_app::settings::Section;
use typecore_app::settings::SettingsCore;
use typecore_app::settings::Startup;
use typecore_apphost::appearance::Appearance;
use typecore_commands::CoreCommand;
use typecore_l10n::Language;
use typecore_l10n::Localizer;
use typecore_look::about::AboutInfo;
use typecore_look::about::License;
use typecore_look::about::LicenseGroup;
use typecore_look::about::Use;
use typecore_look::about::UsedBy;
use typecore_look::keys::ABOUT_COPY_INFO;
use typecore_look::tokens::backstage::MENU_WIDTH;
use typecore_look::tokens::window::{TITLE_BAR_HEIGHT, WINDOW_BUTTONS_WIDTH};
use typecore_look::widgets::MessageKind;
use typecore_session::Session;
use typeslides_session::SlidesSession;
use typeslides_viewer::Viewer;
use typeslides_viewer::commands::Command;
use typeslides_viewer::resources;
use typeslides_viewer::settings::OpenView;
use typeslides_viewer::settings::OpenZoom;
use typeslides_viewer::settings::PDF_SECTION;
use typeslides_viewer::settings::VIEW_SECTION;

/// The window the frames are drawn in, as the mockup's frames are.
const WINDOW: (f32, f32) = (1600.0, 1000.0);

/// The windows the fit run draws each frame in: the largest, a laptop and the smallest the
/// viewer opens.
const WINDOWS: [(f32, f32); 3] = [(1600.0, 1000.0), (1024.0, 640.0), (800.0, 600.0)];

const TEXTS: &[&str] = &["MIT License\n\nPermission is hereby granted, free of charge."];
const LICENSES: &[License] = &[
    License {
        name: "egui",
        version: "0.37.0",
        license: "MIT OR Apache-2.0",
        used_by: UsedBy::Crates {
            names: &["typecore-look", "typeslides-viewer"],
            more: 0,
        },
        text: Some(0),
    },
    License {
        name: "taffy",
        version: "0.9.1",
        license: "MIT",
        used_by: UsedBy::Crates {
            names: &["typecore-layout", "typeslides-doc", "typeslides-render"],
            more: 4,
        },
        text: Some(0),
    },
    License {
        name: "Fluent UI System Icons",
        version: "1.1.344",
        license: "MIT",
        used_by: UsedBy::Purpose(Use::Icons),
        text: Some(0),
    },
    License {
        name: "no-license-file",
        version: "1.0.0",
        license: "MIT",
        used_by: UsedBy::Crates {
            names: &["typeslides-viewer"],
            more: 0,
        },
        text: None,
    },
];

/// The rows of the list, as the frame groups them.
const GROUPS: &[LicenseGroup] = &[
    LicenseGroup {
        name: "egui · eframe",
        license: "MIT OR Apache-2.0",
        uses: &["about-licenses-use-screen"],
        members: &[0],
    },
    LicenseGroup {
        name: "Fluent UI System Icons",
        license: "MIT",
        uses: &["about-licenses-use-icons"],
        members: &[2],
    },
    LicenseGroup {
        name: "taffy",
        license: "MIT",
        uses: &["about-licenses-use-layout"],
        members: &[1],
    },
];

/// The about data an app gives, here a fixture of the shape the build generates.
const ABOUT: AboutInfo = AboutInfo {
    version: "0.1.0-preview.23",
    commit: Some("702c12f"),
    licenses: LICENSES,
    groups: GROUPS,
    texts: TEXTS,
};

/// A viewer keeping its app data in `dir`, given the about data and the system's languages.
fn viewer_with_about(dir: &Path, system: &[&str]) -> Viewer {
    let mut v = Viewer::default();
    v.set_app_fonts(Some(support::common::app_fonts()));
    v.set_system_languages(system.iter().map(|s| (*s).to_owned()).collect());
    v.set_about(ABOUT);
    v.set_app_data(support::app_data(dir));
    v.answer_open();
    // As the macOS app draws it, under the system's window buttons.
    v.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    v
}

/// The settings page runs under the macOS window buttons with the title bar the normal view
/// draws, as the 「뷰어 · 설정 · …」 frames show: its side menu starts below the bar, clear of
/// the window buttons.
#[test]
fn the_settings_pages_draw_the_title_bar_under_the_window_buttons() {
    for page in [Page::Settings(Section::General), Page::Licenses] {
        let dir = scratch(&format!("settings-title-bar-{page:?}"));
        let h = page_at(&dir, page, Language::Korean, WINDOW);
        assert!(
            h.query_by_label("TypeSlides Viewer").is_some(),
            "{page:?} shows no window title"
        );
        let back = h.get_by_label("돌아가기").rect();
        assert!(
            back.min.y >= KITTEST_MARGIN + TITLE_BAR_HEIGHT,
            "{page:?}: 「돌아가기」 at {back:?} runs under the title bar"
        );
    }
}

fn write_stored(dir: &Path, name: &str, text: &str) {
    let file = dir.join("app-data").join(name);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

fn bar_kind(h: &Harness<'_, Framed>) -> Option<MessageKind> {
    h.state().viewer.bar().map(|bar| bar.kind)
}

/// Makes the frame a state draws in a folder of its own, in a language and a window.
type MakeFrame = fn(&Path, Language, (f32, f32)) -> Harness<'static, Framed>;

/// The settings page at `page` over a viewer with the app's about data.
fn page_at(
    dir: &Path,
    page: Page,
    language: Language,
    size: (f32, f32),
) -> Harness<'static, Framed> {
    let mut v = viewer_with_about(dir, &["ko-KR"]);
    v.open_page(page);
    framed(v, language, size)
}

fn general_page(dir: &Path, language: Language, size: (f32, f32)) -> Harness<'static, Framed> {
    page_at(dir, Page::Settings(Section::General), language, size)
}

fn language_list_state(
    dir: &Path,
    language: Language,
    size: (f32, f32),
) -> Harness<'static, Framed> {
    let mut h = general_page(dir, language, size);
    // The language dropdown is the first of the page's.
    h.get_all_by_role(egui::Role::ComboBox)
        .next()
        .expect("the page has a language dropdown")
        .click();
    h.run();
    h
}

fn view_page(dir: &Path, language: Language, size: (f32, f32)) -> Harness<'static, Framed> {
    page_at(dir, Page::Settings(VIEW_SECTION), language, size)
}

fn pdf_page(dir: &Path, language: Language, size: (f32, f32)) -> Harness<'static, Framed> {
    page_at(dir, Page::Settings(PDF_SECTION), language, size)
}

fn accessibility_page(
    dir: &Path,
    language: Language,
    size: (f32, f32),
) -> Harness<'static, Framed> {
    page_at(dir, Page::Settings(Section::Accessibility), language, size)
}

fn about_page(dir: &Path, language: Language, size: (f32, f32)) -> Harness<'static, Framed> {
    page_at(dir, Page::Settings(Section::About), language, size)
}

fn about_copied_state(
    dir: &Path,
    language: Language,
    size: (f32, f32),
) -> Harness<'static, Framed> {
    let mut h = about_page(dir, language, size);
    let copy = Localizer::new(language, &resources())
        .text(ABOUT_COPY_INFO)
        .as_str()
        .to_owned();
    h.get_by_role_and_label(egui::Role::Button, &copy).click();
    h.run();
    h
}

fn licenses_page(dir: &Path, language: Language, size: (f32, f32)) -> Harness<'static, Framed> {
    page_at(dir, Page::Licenses, language, size)
}

fn license_text_state(
    dir: &Path,
    language: Language,
    size: (f32, f32),
) -> Harness<'static, Framed> {
    let mut h = licenses_page(dir, language, size);
    h.get_by_label("taffy, MIT").click();
    h.run();
    h
}

fn unreadable_state(dir: &Path, language: Language, size: (f32, f32)) -> Harness<'static, Framed> {
    write_stored(dir, "settings.json", "{ broken");
    framed(viewer_with_about(dir, &["ko-KR"]), language, size)
}

fn newer_state(dir: &Path, language: Language, size: (f32, f32)) -> Harness<'static, Framed> {
    write_stored(dir, "settings.json", r#"{"schema": 2, "pdf_open": true}"#);
    framed(viewer_with_about(dir, &["ko-KR"]), language, size)
}

fn unsaved_state(dir: &Path, language: Language, size: (f32, f32)) -> Harness<'static, Framed> {
    std::fs::create_dir_all(
        dir.join("app-data")
            .join("settings.json")
            .join("in-the-way"),
    )
    .unwrap();
    let mut v = viewer_with_about(dir, &["ko-KR"]);
    v.change_settings(|s| s.pdf_hidden = true);
    v.open_page(Page::Settings(Section::General));
    framed(v, language, size)
}

/// Every settings frame: its snapshot name and the state it draws.
const FRAMES: &[(&str, MakeFrame)] = &[
    ("settings_general", general_page),
    ("settings_language_list", language_list_state),
    ("settings_view", view_page),
    ("settings_pdf", pdf_page),
    ("settings_accessibility", accessibility_page),
    ("settings_about", about_page),
    ("settings_about_copied", about_copied_state),
    ("settings_licenses", licenses_page),
    ("settings_license_text", license_text_state),
    ("settings_unreadable", unreadable_state),
    ("settings_newer", newer_state),
    ("settings_unsaved", unsaved_state),
];

fn frame(name: &str) -> Harness<'static, Framed> {
    frame_in(name, &format!("frame-{name}"))
}

/// The frame `name` over the scratch folder `dir`, for a second test of the same frame.
fn frame_in(name: &str, dir: &str) -> Harness<'static, Framed> {
    let (_, make) = FRAMES.iter().find(|(n, _)| *n == name).unwrap();
    make(&scratch(dir), Language::Korean, WINDOW)
}

#[test]
fn general() {
    let mut h = frame("settings_general");
    assert_eq!(
        h.state().viewer.page(),
        Some(Page::Settings(Section::General))
    );
    assert_eq!(bar_kind(&h), None);
    h.snapshot("settings_general");
}

/// The 「일반」 page in the dark theme the system draws, 「어둡게 모드 끄기」 off.
fn general_in_the_dark(dir: &str, size: (f32, f32)) -> Harness<'static, Framed> {
    let mut v = viewer_with_about(&scratch(dir), &["ko-KR"]);
    v.open_page(Page::Settings(Section::General));
    let mut h = framed(v, Language::Korean, size);
    h.input_mut().system_theme = Some(Theme::Dark);
    h.run();
    assert_eq!(h.ctx.theme(), Theme::Dark);
    h
}

#[test]
fn general_dark() {
    let mut h = general_in_the_dark("frame-settings-general-dark", WINDOW);
    h.get_by_label("어둡게 모드 끄기");
    h.snapshot("settings_general_dark");
}

#[test]
fn language_list() {
    let mut h = frame("settings_language_list");
    h.get_by_label("한국어");
    h.get_by_label("English");
    h.snapshot("settings_language_list");
}

#[test]
fn view() {
    let mut h = frame("settings_view");
    h.snapshot("settings_view");
}

/// Each row of 「보기」 changes the value the viewer opens a presentation with.
#[test]
fn the_view_section_changes_the_values_a_presentation_opens_with() {
    let dir = scratch("settings-page-view");
    let mut v = viewer_with_about(&dir, &[]);
    v.open_page(Page::Settings(VIEW_SECTION));
    let mut h = framed(v, Language::Korean, WINDOW);
    h.get_by_label("보기: 기본").click();
    h.run();
    h.get_by_label("여러 슬라이드").click();
    h.run();
    h.get_by_label("확대: 창에 맞춤").click();
    h.run();
    h.get_by_label("마지막 배율").click();
    h.run();
    for name in [
        "발표자 노트 창 표시",
        "메모가 있으면 메모 창 열기",
        "바뀐 슬라이드 표시",
        "바뀐 슬라이드로 이동",
    ] {
        h.get_by_label(name).click();
        h.run();
    }
    let s = h.state().viewer.settings().clone();
    assert_eq!(s.open_view, OpenView::Sorter);
    assert_eq!(s.open_zoom, OpenZoom::Last);
    assert!(!s.show_notes && s.open_comments && !s.mark_changed && s.follow_changes);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Pressing a drop-down, one of its items and a check box with a finger does what a click does
/// (viewer.md 「터치 제스처」: such a press is a click and has no gesture of its own).
#[test]
fn a_tap_on_a_drop_down_its_item_and_a_check_box_does_what_a_click_does() {
    let outcome = |touch: bool| {
        let dir = scratch(if touch {
            "settings-tap"
        } else {
            "settings-click"
        });
        let mut v = viewer_with_about(&dir, &[]);
        v.set_touch_input(touch);
        v.open_page(Page::Settings(VIEW_SECTION));
        let mut h = framed(v, Language::Korean, WINDOW);
        for label in ["보기: 기본", "여러 슬라이드", "발표자 노트 창 표시"] {
            match touch {
                true => {
                    let at = h.get_by_label(label).rect().center();
                    support::touch::tap(&mut h, at);
                }
                false => h.get_by_label(label).click(),
            }
            h.run();
        }
        let settings = h.state().viewer.settings().clone();
        std::fs::remove_dir_all(&dir).unwrap();
        settings
    };
    let (clicked, tapped) = (outcome(false), outcome(true));
    assert_eq!(tapped.open_view, OpenView::Sorter, "the item was pressed");
    assert!(!tapped.show_notes, "the check box was pressed");
    assert_eq!(clicked, tapped);
}

#[test]
fn pdf() {
    let mut h = frame("settings_pdf");
    h.snapshot("settings_pdf");
}

#[test]
fn accessibility() {
    let mut h = frame("settings_accessibility");
    h.get_by_label("애니메이션과 화면 전환: 시스템 설정을 따름");
    h.snapshot("settings_accessibility");
}

#[test]
fn about() {
    let mut h = frame("settings_about");
    h.snapshot("settings_about");
}

#[test]
fn about_copied() {
    let mut h = frame("settings_about_copied");
    h.get_by_label("버전 정보를 복사했습니다.");
    h.snapshot("settings_about_copied");
}

#[test]
fn licenses() {
    let mut h = frame("settings_licenses");
    h.snapshot("settings_licenses");
}

#[test]
fn license_text() {
    let mut h = frame("settings_license_text");
    h.get_by_label_contains("Permission is hereby granted");
    h.snapshot("settings_license_text");
}

#[test]
fn unreadable() {
    let mut h = frame("settings_unreadable");
    assert_eq!(bar_kind(&h), Some(MessageKind::Info));
    h.snapshot("settings_unreadable");
}

#[test]
fn newer() {
    let mut h = frame("settings_newer");
    assert_eq!(bar_kind(&h), Some(MessageKind::Info));
    h.snapshot("settings_newer");
}

#[test]
fn unsaved() {
    let mut h = frame("settings_unsaved");
    assert_eq!(bar_kind(&h), Some(MessageKind::Warning));
    h.snapshot("settings_unsaved");
}

/// The page beside the settings menu, under the title bar: the frames' menu lists the sections
/// this viewer has nothing to set in, and their title names a presentation.
fn beside_the_menu() -> board::Options {
    board::Options::new().region(
        MENU_WIDTH,
        TITLE_BAR_HEIGHT,
        WINDOW.0 - MENU_WIDTH,
        WINDOW.1 - TITLE_BAR_HEIGHT,
    )
}

/// The lines of 「일반」 stand as far apart as in its frames, in each state the frames show: a row
/// whose check box is written smaller than a row's name is lower, and brings the next group
/// nearer.
#[test]
fn the_lines_of_the_general_page_stand_as_far_apart_as_in_its_frames() {
    let page = beside_the_menu();
    let window = board::window("뷰어 · 설정 · 일반");
    let state = |make: MakeFrame, dir: &str| {
        make(&scratch(&format!("lines-{dir}")), Language::Korean, window)
    };
    let mut h = state(general_page, "general");
    board::hold(&mut h, "뷰어 · 설정 · 일반", &page);
    board::hold_spacing(&h, "뷰어 · 설정 · 일반", &page);
    let mut h = state(language_list_state, "language-list");
    board::hold(&mut h, "뷰어 · 설정 · 표시 언어 목록", &page);
    board::hold_spacing(&h, "뷰어 · 설정 · 표시 언어 목록", &page);
    let mut h = state(unsaved_state, "unsaved");
    board::hold(&mut h, "뷰어 · 설정을 저장하지 못함", &page);
    board::hold_spacing(&h, "뷰어 · 설정을 저장하지 못함", &page);
    let mut h = general_in_the_dark("lines-general-dark", window);
    board::hold(&mut h, "뷰어 · 어둡게 · 설정 · 일반", &page);
    board::hold_spacing(&h, "뷰어 · 어둡게 · 설정 · 일반", &page);
}

/// On macOS a language picked while the app runs brings a bar about the system's dialogs, and the
/// lines of the page under it stand as far apart as in the frame.
#[cfg(target_os = "macos")]
#[test]
fn the_lines_after_a_change_of_language_stand_as_far_apart_as_in_its_frame() {
    let frame = "뷰어 · 설정 · 표시 언어를 바꿈";
    let dir = scratch("lines-language-changed");
    write_stored(&dir, "language.json", r#"{"schema": 1, "language": "en"}"#);
    let mut v = viewer_with_about(&dir, &["ko-KR"]);
    assert_eq!(v.chosen_language(), Some(Language::English));
    v.open_page(Page::Settings(Section::General));
    v.choose_language(None);
    let mut h = framed(v, Language::Korean, board::window(frame));
    assert_eq!(bar_kind(&h), Some(MessageKind::Info));
    board::hold(&mut h, frame, &beside_the_menu());
    board::hold_spacing(&h, frame, &beside_the_menu());
}

/// Every settings frame fits in the pseudo language, Korean and English, in every window: no
/// text is cut, runs out of its clip, leaves the screen or lies over another. The license
/// table shortens a cell that is too long with an ellipsis and shows the whole text as the
/// cell's tooltip, so an ellipsis in the table frames is no finding, and the open language list
/// lies over the rows under it by design; everything else in them is held to the same rule.
#[test]
fn every_settings_frame_fits_in_every_language() {
    pseudo::every_language(|language| {
        for size in WINDOWS {
            for (name, make) in FRAMES {
                let harness = make(&scratch(&format!("fits-{name}")), language, size);
                let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1));
                let label = format!("{name}, {language:?}, {size:?}");
                if *name == "settings_language_list" {
                    // The open list lies over the rows under it by design.
                    let found: Vec<_> = pseudo::findings(harness.output(), screen)
                        .into_iter()
                        .filter(|f| {
                            !matches!(f.cut, pseudo::Cut::Overlaps(_)) && !f.cut_at_scroll_edge()
                        })
                        .collect();
                    assert!(found.is_empty(), "{label}: {found:#?}");
                } else if name.starts_with("settings_licen") {
                    let found: Vec<_> = pseudo::findings(harness.output(), screen)
                        .into_iter()
                        .filter(|f| f.cut != pseudo::Cut::Elided)
                        .collect();
                    assert!(found.is_empty(), "{label}: {found:#?}");
                } else {
                    // A page taller than the window scrolls.
                    pseudo::assert_fits_scrolled(harness.output(), screen, &label);
                }
            }
        }
    });
}

#[test]
fn the_settings_page_changes_the_language_at_once_and_builds_nothing() {
    let dir = scratch("settings-page-language");
    let deck = support::deck_in(&dir, "quarterly");
    let mut v = viewer_with_about(&dir, &["ko-KR"]);
    v.open(Session::view(&deck, Some(support::common::app_fonts())).unwrap());
    let builds = v.session().unwrap().work();
    v.open_page(Page::Settings(Section::General));
    let mut h = framed(v, Language::Korean, WINDOW);
    h.get_by_label("표시 언어: 시스템 언어 사용(한국어)")
        .click();
    h.run();
    h.get_by_label("English").click();
    h.run();
    h.get_by_label("Display language: English");
    assert_eq!(h.state().viewer.language(), Language::English);
    assert_eq!(h.state().viewer.chosen_language(), Some(Language::English));
    assert_eq!(
        h.state().viewer.session().unwrap().work(),
        builds,
        "no build"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_settings_page_changes_the_values_the_viewer_reads() {
    let dir = scratch("settings-page-values");
    let mut v = viewer_with_about(&dir, &[]);
    v.open_page(Page::Settings(Section::General));
    let mut h = framed(v, Language::Korean, WINDOW);
    // 「일반」: start-up and the recent count.
    h.get_by_label("시작할 때: 시작 쪽 표시").click();
    h.run();
    h.get_by_label("마지막으로 연 프레젠테이션 열기").click();
    h.run();
    assert_eq!(h.state().viewer.settings().startup, Startup::LastDocument);

    h.get_by_label("최근 프레젠테이션 수: 10").click();
    h.run();
    h.get_by_label("20").click();
    h.run();
    assert_eq!(h.state().viewer.settings().recent_count, 20);

    // 「일반 › 개인 설정」: 「어둡게 모드 끄기」 holds the light theme over the system's dark one,
    // drawn from the next frame on.
    h.input_mut().system_theme = Some(Theme::Dark);
    h.run();
    assert_eq!(h.ctx.theme(), Theme::Dark);
    h.get_by_label("어둡게 모드 끄기").click();
    h.run();
    assert_eq!(h.state().viewer.settings().appearance, Appearance::Light);
    assert_eq!(h.ctx.theme(), Theme::Light);

    // 「PDF 내보내기」.
    h.get_by_label("PDF 내보내기").click();
    h.run();
    h.get_by_label("저장 위치: 마지막으로 쓴 폴더").click();
    h.run();
    h.get_by_label("문서 폴더").click();
    h.run();
    assert_eq!(h.state().viewer.settings().pdf_folder, PdfFolder::Documents);
    h.get_by_label("숨긴 슬라이드 포함").click();
    h.get_by_label("내보낸 뒤 파일 열기").click();
    h.run();
    assert!(h.state().viewer.settings().pdf_hidden);
    assert!(h.state().viewer.settings().pdf_open);

    // 「접근성」: how a show plays its motion.
    h.get_by_label("접근성").click();
    h.run();
    h.get_by_label("애니메이션과 화면 전환: 시스템 설정을 따름")
        .click();
    h.run();
    h.get_by_label("줄이기").click();
    h.run();
    assert_eq!(h.state().viewer.settings().motion, Motion::Reduce);
    assert!(h.state().viewer.reduced_motion());
    // 「접근성」: what a screen reader is told of the slides and when the focus ring shows.
    assert!(h.state().viewer.settings().announce);
    h.get_by_label("화면 읽기 프로그램에 슬라이드 내용 알리기")
        .click();
    h.run();
    assert!(!h.state().viewer.settings().announce);
    assert!(!h.state().viewer.settings().focus_always);
    h.get_by_label("키보드 포커스 항상 표시").click();
    h.run();
    assert!(h.state().viewer.settings().focus_always);

    // Everything the page changed is in the file the next start reads.
    let next = viewer_with_about(&dir, &[]);
    assert_eq!(next.settings(), h.state().viewer.settings());
    assert_eq!(next.settings().appearance, Appearance::Light);

    // 「돌아가기」 goes back to the screen the page covered.
    h.get_by_label("돌아가기").click();
    h.run();
    assert_eq!(h.state().viewer.page(), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_clear_button_empties_the_recent_list() {
    let dir = scratch("settings-page-clear");
    write_stored(
        &dir,
        "recent.json",
        r#"{"schema": 1, "entries": [{"path": "/Decks/a", "kind": "folder", "opened": 1}]}"#,
    );
    let mut v = viewer_with_about(&dir, &[]);
    assert_eq!(v.recent().entries().len(), 1);
    v.open_page(Page::Settings(Section::General));
    let mut h = framed(v, Language::Korean, WINDOW);
    h.get_by_label("목록 지우기").click();
    h.run();
    assert!(h.state().viewer.recent().entries().is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_menu_shows_only_the_sections_whose_values_something_reads() {
    let dir = scratch("settings-menu");
    let mut v = viewer_with_about(&dir, &[]);
    v.open_page(Page::Settings(Section::General));
    let h = framed(v, Language::Korean, WINDOW);
    // 「글꼴」 holds 「컴퓨터에 설치된 글꼴 사용」, which the desktop reads.
    for shown in [
        "일반",
        "보기",
        "슬라이드 쇼",
        "글꼴",
        "PDF 내보내기",
        "접근성",
        "정보",
    ] {
        assert!(h.query_all_by_label(shown).count() >= 1, "{shown}");
    }
    // Without about data the menu has no 「정보」.
    let mut v = Viewer::default();
    v.run(&Context::default(), Command::Core(CoreCommand::Options));
    let h = framed(v, Language::Korean, WINDOW);
    assert!(h.query_by_label("정보").is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A section's page opens at its top, however far the section left before it was scrolled.
#[test]
fn a_section_opens_at_its_top_after_another_one_was_scrolled() {
    // A window too short for either section's rows.
    let short = (WINDOW.0, 360.0);
    let first = "검은 화면으로 끝내기";
    let dir = scratch("settings-scroll");
    let mut v = viewer_with_about(&dir, &[]);
    v.open_page(Page::Settings(Section::General));
    let mut h = framed(v, Language::Korean, short);
    let show = |h: &mut Harness<'static, Framed>| {
        h.get_by_role_and_label(Role::Tab, "슬라이드 쇼").click();
        h.run();
    };
    show(&mut h);
    let top = h.get_by_label(first).rect().top();
    h.get_by_role_and_label(Role::Tab, "일반").click();
    h.run();
    h.get_by_label("목록 지우기").scroll_to_me();
    h.run();
    show(&mut h);
    assert_eq!(h.get_by_label(first).rect().top(), top);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_about_page_names_the_app_its_version_and_leads_to_the_licenses() {
    let dir = scratch("settings-about");
    let mut v = viewer_with_about(&dir, &[]);
    v.open_page(Page::Settings(Section::About));
    let mut h = framed(v, Language::Korean, WINDOW);
    // The title bar names the window and the card names the app.
    assert_eq!(h.query_all_by_label("TypeSlides Viewer").count(), 2);
    h.get_by_label("버전 0.1.0-preview.23 (702c12f)");
    h.get_by_label("SimpleCORE");
    h.get_by_label("© 2026 SimpleCORE Inc.");
    h.get_by_label("MIT 라이선스로 배포합니다.");
    h.get_by_label("TypeSlides Viewer 로고");

    h.get_by_label("오픈 소스 라이선스").click();
    h.run();
    assert_eq!(h.state().viewer.page(), Some(Page::Licenses));
    // The path's 「정보」 goes back to the about page.
    h.get_by_role_and_label(egui::Role::Link, "정보").click();
    h.run();
    assert_eq!(
        h.state().viewer.page(),
        Some(Page::Settings(Section::About))
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The list's rows are its groups, as the frame lists them, then one row of the other
/// libraries; a row opens its entries' texts under it, one row at a time.
#[test]
fn the_license_list_names_each_group_and_opens_one_license_text_at_a_time() {
    let dir = scratch("settings-licenses");
    let mut h = page_at(&dir, Page::Licenses, Language::Korean, WINDOW);
    for row in [
        "egui · eframe, MIT OR Apache-2.0",
        "Fluent UI System Icons, MIT",
        "taffy, MIT",
        "그 밖의 라이브러리 1개",
    ] {
        // A row's cells are named too; the row is the node of the row's role.
        h.get_by_role_and_label(Role::Row, row);
    }
    // The text of the first row opens under it; a second row closes the first.
    assert!(
        h.query_by_label_contains("Permission is hereby granted")
            .is_none()
    );
    h.get_by_label("egui · eframe, MIT OR Apache-2.0").click();
    h.run();
    h.get_by_label_contains("egui 0.37.0");
    h.get_by_label_contains("Permission is hereby granted");
    h.get_by_label("taffy, MIT").click();
    h.run();
    assert_eq!(
        h.query_all_by_label_contains("Permission is hereby granted")
            .count(),
        1
    );
    // An entry with no license file says so where its text would be.
    h.get_by_role_and_label(Role::Row, "그 밖의 라이브러리 1개")
        .click();
    h.run();
    h.get_by_label_contains("라이선스 파일이 없습니다");
    // The same row again closes it.
    h.get_by_role_and_label(Role::Row, "그 밖의 라이브러리 1개")
        .click();
    h.run();
    assert!(
        h.query_by_label_contains("라이선스 파일이 없습니다")
            .is_none()
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The list draws the rows in view only: two thousand rows put the same few rows on the screen
/// as four.
#[test]
fn the_license_list_draws_the_rows_in_view_only() {
    let many: &'static [License] = Box::leak(
        (0..2000)
            .map(|k| License {
                name: Box::leak(format!("library-{k:04}").into_boxed_str()),
                version: "1.0.0",
                license: "MIT",
                used_by: UsedBy::Crates {
                    names: &["typeslides-viewer"],
                    more: 0,
                },
                text: Some(0),
            })
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    );
    let dir = scratch("settings-licenses-many");
    let mut v = Viewer::default();
    v.set_app_fonts(Some(support::common::app_fonts()));
    let groups: &'static [LicenseGroup] = Box::leak(
        (0..2000u32)
            .map(|k| LicenseGroup {
                name: Box::leak(format!("library-{k:04}").into_boxed_str()),
                license: "MIT",
                uses: &["about-licenses-use-layout"],
                members: Box::leak(vec![k].into_boxed_slice()),
            })
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    );
    v.set_about(AboutInfo {
        licenses: many,
        groups,
        ..ABOUT
    });
    v.set_app_data(support::app_data(&dir));
    v.open_page(Page::Licenses);
    let h = framed(v, Language::Korean, WINDOW);
    let drawn = h
        .query_all_by_label_contains("library-")
        .filter(|n| n.accesskit_node().role() == Role::Row)
        .count();
    assert!(
        (10..=40).contains(&drawn),
        "{drawn} rows drawn of 2000: only the rows in view"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Escape closes the list a dropdown has open before it closes the page.
#[test]
fn escape_closes_the_open_list_before_the_page() {
    let mut h = frame_in("settings_language_list", "escape-language-list");
    h.get_by_label("English");
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.query_by_label("English").is_none(), "the list is closed");
    assert_eq!(
        h.state().viewer.page(),
        Some(Page::Settings(Section::General))
    );
    h.key_press(egui::Key::Escape);
    h.run();
    assert_eq!(h.state().viewer.page(), None);
}
