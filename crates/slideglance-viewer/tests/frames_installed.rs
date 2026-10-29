//! The frame of slides drawn in a font installed on the machine (viewer.md 「상태와 문구」 이 컴퓨터의
//! 글꼴), drawn by the viewer in the state the frame shows and kept as a snapshot under
//! `tests/snapshots/` (`UPDATE_SNAPSHOTS=1` writes it again):
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 이 컴퓨터의 글꼴」 | `fonts_installed` |
//!
//! The canvas's test deck opens without its `fonts/` folder, its face standing in a folder of
//! installed fonts the app font set reads (step 3 of the chain).

#[path = "../../slideglance-look/tests/common/pseudo.rs"]
mod pseudo;
mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use egui::{Rect, Theme, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_font::{AppFonts, DirectorySource, InstalledFonts};
use slideglance_l10n::{Args, Language, Localizer};
use slideglance_look::tokens::window::WINDOW_BUTTONS_WIDTH;
use slideglance_viewer::keys::{VIEWER_FONTS_INSTALLED_TURN_OFF, VIEWER_STATUS_FONTS_INSTALLED};
use slideglance_viewer::settings::Section;
use slideglance_viewer::{Page, StatusPopover, Viewer, resources};
use support::{common, scratch, viewer_in};

const WINDOW: (f32, f32) = (1280.0, 800.0);
const WINDOWS: [(f32, f32); 3] = [(1280.0, 800.0), (1024.0, 640.0), (800.0, 600.0)];

/// The face the canvas's test deck names.
const DECK_FACE: &str = "Slideglance Test Mtx Sample";

struct State {
    viewer: Viewer,
    ready: bool,
}

/// The installed fonts of `dir`: the deck's face, moved out of the deck's `fonts/`.
fn installed_in(dir: &Path) -> (PathBuf, Arc<InstalledFonts>) {
    let deck = support::deck_in(dir, "분기 보고");
    let fonts = dir.join("installed");
    std::fs::create_dir_all(&fonts).unwrap();
    std::fs::rename(
        deck.join("fonts/SlideglanceTest-MtxSample.ttf"),
        fonts.join("SlideglanceTest-MtxSample.ttf"),
    )
    .unwrap();
    (deck, Arc::new(InstalledFonts::in_directories(vec![fonts])))
}

/// The app font set reading `installed` between the deck's faces and its own.
fn fonts_with(installed: Arc<InstalledFonts>) -> Arc<AppFonts> {
    let dir = std::env::var_os("SLIDEGLANCE_FONTS")
        .map(PathBuf::from)
        .unwrap();
    Arc::new(
        AppFonts::new(DirectorySource::new(dir))
            .unwrap()
            .with_installed(installed),
    )
}

fn installed_state(dir: &Path) -> Viewer {
    let (deck, installed) = installed_in(dir);
    let mut viewer = viewer_in(dir);
    viewer.set_app_fonts(Some(fonts_with(installed)));
    viewer.open_path(&deck);
    support::opened(&mut viewer);
    viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    viewer
}

fn harness_in(mut viewer: Viewer, language: Language, size: (f32, f32)) -> Harness<'static, State> {
    viewer.set_language(language);
    let mut h = Harness::builder()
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
    support::settle(&mut h, |s| &s.viewer);
    h
}

/// 「이 컴퓨터의 글꼴 n」 in `language`.
fn indicator(language: Language, count: usize) -> String {
    Localizer::new(language, &resources())
        .text_with(
            VIEWER_STATUS_FONTS_INSTALLED,
            &Args::new().number("count", count as f64),
        )
        .as_str()
        .to_owned()
}

/// Presses `label` on its left end, which stays in view when a narrow window shortens it.
fn press(h: &mut Harness<'static, State>, label: &str) {
    let rect = h.get_by_label(label).rect();
    let at = pos2(rect.left() + rect.height() / 2.0, rect.center().y);
    h.drag_at(at);
    h.drop_at(at);
    h.run();
}

#[test]
fn installed() {
    let mut h = harness_in(
        installed_state(&scratch("frame-fonts-installed")),
        Language::Korean,
        WINDOW,
    );
    let report = h.state().viewer.font_report().clone();
    assert_eq!(report.installed.len(), 1, "{report:?}");
    assert_eq!(report.installed[0].requested, DECK_FACE);
    assert!(report.installed[0].slides.contains(&0), "{report:?}");
    // The face installed is the deck's own family: nothing was drawn in another face.
    assert_eq!(report.count(), 0, "{report:?}");
    press(&mut h, &indicator(Language::Korean, 1));
    assert_eq!(
        h.state().viewer.status_popover(),
        Some(StatusPopover::Installed)
    );
    h.snapshot("fonts_installed");
}

/// 「설정에서 끄기」 closes the popover and opens 설정 › 글꼴, where 「컴퓨터에 설치된 글꼴 사용」
/// turns the installed fonts off.
#[test]
fn turn_off_opens_the_font_settings() {
    let mut h = harness_in(
        installed_state(&scratch("frame-fonts-installed-off")),
        Language::Korean,
        WINDOW,
    );
    press(&mut h, &indicator(Language::Korean, 1));
    let l10n = Localizer::new(Language::Korean, &resources());
    h.get_by_label(l10n.text(VIEWER_FONTS_INSTALLED_TURN_OFF).as_str())
        .click();
    h.run();
    assert_eq!(h.state().viewer.status_popover(), None);
    assert_eq!(
        h.state().viewer.page(),
        Some(Page::Settings(Section::Fonts))
    );
    assert!(h.state().viewer.settings().installed_fonts);
    h.get_by_label("컴퓨터에 설치된 글꼴 사용").click();
    h.run();
    assert!(!h.state().viewer.settings().installed_fonts);
}

/// A font removed from the machine draws again the slides drawn in it: the indicator goes and
/// the family is drawn in another face (「글꼴 대체」).
#[test]
fn a_removed_font_draws_its_slides_again() {
    let dir = scratch("frame-fonts-installed-removed");
    let (deck, installed) = installed_in(&dir);
    let mut viewer = viewer_in(&dir);
    viewer.set_app_fonts(Some(fonts_with(Arc::clone(&installed))));
    viewer.open_path(&deck);
    support::opened(&mut viewer);
    let mut h = harness_in(viewer, Language::Korean, WINDOW);
    assert_eq!(h.state().viewer.font_report().installed.len(), 1);
    std::fs::remove_file(dir.join("installed/SlideglanceTest-MtxSample.ttf")).unwrap();
    assert!(installed.refresh(), "the listing changed");
    h.state_mut().viewer.installed_fonts_changed();
    support::opened(&mut h.state_mut().viewer);
    let ctx = egui::Context::default();
    let end = Instant::now() + Duration::from_secs(60);
    while !h.state().viewer.font_report().installed.is_empty()
        || h.state().viewer.font_report().count() == 0
    {
        assert!(Instant::now() < end, "the slides were never drawn again");
        sleep(Duration::from_millis(10));
        h.state_mut().viewer.logic(&ctx);
        support::settle(&mut h, |s| &s.viewer);
    }
}

/// The frame fits in the pseudo language, Korean and English, in every window.
#[test]
fn the_installed_frame_fits_in_every_language() {
    pseudo::every_language(|language| {
        for size in WINDOWS {
            let dir = scratch("fits-fonts-installed");
            let harness = harness_in(installed_state(&dir), language, size);
            pseudo::assert_fits_with_status_bar(
                harness.output(),
                Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1)),
                &format!("installed, {language:?}, {size:?}"),
            );
        }
    });
}
