//! The pseudo language `en-XA` (English stretched 1.4 times) over every screen the viewer
//! draws, on `egui_kittest` harnesses: a text that is cut, runs out of its clip, leaves the
//! screen or lies over another text is a finding, and none is left. The same screens are
//! drawn in Korean and English, which must fit as well.
//!
//! The normal view and the sorter hold their status bar's right group whole in every window and
//! language: every part of it stands in the bar and on the screen, and only the texts left of
//! it may shorten.
//!
//! Every test file that builds an `egui_kittest` harness draws it through
//! `support::pseudo::every_language` and reads each frame with `assert_fits`; the last test
//! refuses a file that does not.

use std::path::{Path, PathBuf};

use egui::{Rect, Theme, pos2, vec2};
use egui_kittest::Harness;
use slideglance_doc::ENTRY;
use slideglance_session::SlidesSession;
use slideglance_viewer::{View, Viewer, keys};
use typecore_app::AppCore;
use typecore_l10n::{Args, Language, Message};
use typecore_session::Session;

#[path = "../../typecore-look/tests/common/pseudo.rs"]
mod pseudo;
mod support;

use support::{common, status_bar, status_right};
use typecore_app::keys::VIEWER_PDF_DONE;

/// The windows a screen is drawn in: the largest, a laptop and the smallest the viewer opens.
const WINDOWS: [(f32, f32); 3] = [(1280.0, 800.0), (1024.0, 640.0), (800.0, 600.0)];

fn deck_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../slideglance-canvas/tests/deck")
}

fn viewer(language: Language) -> Viewer {
    let files = slideglance_doc::read_folder(&deck_folder()).unwrap();
    let mut viewer = Viewer::new(Session::view_files(files, ENTRY, Some(common::app_fonts())));
    viewer.set_language(language);
    viewer
}

/// `viewer` drawn in a window of `size`, run until it settles.
fn harness(viewer: Viewer, size: (f32, f32)) -> Harness<'static, Viewer> {
    let mut harness = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(size.0, size.1))
        .build_ui_state(
            |ui, viewer: &mut Viewer| {
                // As the apps do: the UI fonts are made from the app font set for the UI
                // language before the frame draws.
                let language = viewer.language();
                viewer
                    .look_mut()
                    .set_fonts(ui.ctx(), &common::app_fonts(), language);
                viewer.show(ui);
            },
            viewer,
        );
    harness.run();
    harness
}

fn screen(size: (f32, f32)) -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1))
}

/// Draws the viewer prepared by `prepare` in every window and every language.
fn fits(what: &str, prepare: impl Fn(&mut Viewer)) {
    pseudo::every_language(|language| {
        for size in WINDOWS {
            let mut v = viewer(language);
            prepare(&mut v);
            let zoom = v.view() == View::Normal;
            let harness = harness(v, size);
            // The status bar's right group stands whole; only its left texts may shorten.
            let right = match harness.state().view() {
                View::Normal | View::Sorter => status_right(&harness, language, zoom, screen(size)),
                _ => Vec::new(),
            };
            pseudo::assert_fits_with_status_bar_whole(
                harness.output(),
                screen(size),
                status_bar(screen(size)),
                &right,
                &format!("{what}, {language:?}, {size:?}"),
            );
        }
    });
}

#[test]
fn the_normal_view_fits() {
    fits("normal view", |_| {});
}

#[test]
fn the_normal_view_fits_with_a_find_in_progress() {
    fits("find", |v| v.search("Slide"));
    fits("find without a result", |v| v.search("zzzzzz"));
}

#[test]
fn the_sorter_fits() {
    fits("sorter", |v| v.set_view(View::Sorter));
}

#[test]
fn the_reading_view_the_show_and_the_presenter_view_fit() {
    for view in [View::Reading, View::Show, View::Presenter] {
        fits(&format!("{view:?}"), |v| v.set_view(view));
    }
}

#[test]
fn the_status_line_fits_with_each_kind_of_message() {
    fits("a notice that names a file and a folder", |v| {
        v.notify(Message::new(
            VIEWER_PDF_DONE,
            Args::new()
                .text("file", "Quarterly results.pdf")
                .text("folder", "Documents"),
        ));
    });
    fits("a failure with its reason", |v| {
        v.fail(Message::new(
            keys::VIEWER_OPEN_PPTX,
            Args::new().message("reason", Message::from(keys::VIEWER_REASON_ENCRYPTED)),
        ));
    });
}

#[test]
fn the_empty_states_fit() {
    pseudo::every_language(|language| {
        for size in WINDOWS {
            let mut viewer = Viewer::default();
            viewer.set_language(language);
            let harness = harness(viewer, size);
            pseudo::assert_fits(
                harness.output(),
                screen(size),
                &format!("no presentation, {language:?}, {size:?}"),
            );
        }
    });
}

/// A finding is found: a text the frame cuts is reported, so a screen that passes does pass.
#[test]
fn the_pseudo_run_reports_a_text_that_does_not_fit() {
    let mut harness = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(120.0, 60.0))
        .with_context_setup(|ctx| ctx.set_fonts(pseudo::ui_fonts()))
        .build_ui_state(
            |ui, text: &mut String| {
                ui.set_max_width(60.0);
                #[allow(
                    clippy::disallowed_types,
                    reason = "a text the frame cuts, drawn on purpose to prove the run reports it"
                )]
                let cut = egui::Label::new(text.as_str()).truncate();
                ui.add(cut);
            },
            "⟦Slide Show~~~~~~~~~~~~~~~~~~~~~~~~~~⟧".to_owned(),
        );
    harness.run();
    let found = pseudo::findings(harness.output(), screen((120.0, 60.0)));
    assert!(
        found
            .iter()
            .any(|f| matches!(f.cut, pseudo::Cut::Elided | pseudo::Cut::Clipped)),
        "{found:?}"
    );
}

/// Every test file of this crate that builds a kittest harness draws it in every language and
/// reads its frames with `assert_fits` (or `assert_fits_scrolled`, which allows the rows a
/// scrolled page leaves under its edge, or `assert_fits_with_status_bar`, which allows the status
/// bar's left ellipsis). The `rules_` files are the exception: they hold the sentence rules of
/// viewer.md, drive the window and read its state, and draw no frame for review.
#[test]
fn every_kittest_file_runs_in_the_pseudo_language() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut missing = Vec::new();
    for entry in std::fs::read_dir(&tests).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        if path
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with("rules_"))
        {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        if text.contains("egui_kittest::")
            && !(text.contains("every_language(")
                && (text.contains("assert_fits(")
                    || text.contains("assert_fits_scrolled(")
                    || text.contains("assert_fits_with_status_bar(")))
        {
            missing.push(path.display().to_string());
        }
    }
    assert!(missing.is_empty(), "no pseudo-language run in {missing:?}");
}
