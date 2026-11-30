//! The font report's frames of the mockup's 「뷰어」 group: 「글꼴 대체 n」 in the status bar and
//! its popover, drawn by the viewer in the state each frame shows and kept as a snapshot under
//! `tests/snapshots/` (`UPDATE_SNAPSHOTS=1` writes them again):
//!
//! | Frame | Snapshot |
//! | --- | --- |
//! | 「뷰어 · 글꼴 대체」 | `fonts_substituted` |
//! | 「뷰어 · 글꼴 대체 · 읽지 못한 글꼴」 | `fonts_unread` |
//!
//! The first opens the canvas's test deck with its face named after a family neither the deck
//! nor the app holds; the second a PPTX of it whose embedded face is listed and not used.

#[path = "../../typecore-look/tests/common/pseudo.rs"]
mod pseudo;
mod support;

use std::path::{Path, PathBuf};

#[allow(
    clippy::disallowed_types,
    reason = "reads the rectangles a frame draws to place its popover; it draws nothing"
)]
use egui::Shape;
use egui::{FullOutput, Key, Rect, Theme, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_viewer::Viewer;
use slideglance_viewer::keys::{VIEWER_FONTS_UNREAD_NOT_ENABLED, VIEWER_FONTS_UNREAD_TITLE};
use slideglance_viewer::resources;
use support::{common, pptx_with_unused_face, scratch, viewer_in};
use typecore_app::AppCore;
use typecore_app::font_report::UnreadFont;
use typecore_app::hosts::StatusPopover;
use typecore_app::keys::{VIEWER_FONTS_UNREAD_ROW, VIEWER_STATUS_FONTS_SUBSTITUTED};
use typecore_app::opening::OpeningCore;
use typecore_doc::UnreadReason;
use typecore_l10n::{Args, Language, Localizer};
use typecore_look::palette::LIGHT;
use typecore_look::tokens::window::WINDOW_BUTTONS_WIDTH;

/// The window the frames are drawn in, as the mockup's frames are.
const WINDOW: (f32, f32) = (1280.0, 800.0);

/// The windows the fit run draws each frame in.
const WINDOWS: [(f32, f32); 3] = [(1280.0, 800.0), (1024.0, 640.0), (800.0, 600.0)];

/// The face the canvas's test deck names, in its `fonts/`.
const DECK_FACE: &str = "Slideglance Test Mtx Sample";

/// A family installed nowhere and absent from the app font set.
const ABSENT: &str = "Pretendard";

struct State {
    viewer: Viewer,
    ready: bool,
}

/// The canvas's test deck in `dir`, its theme naming [`ABSENT`] in place of its own face.
fn absent_face_deck(dir: &Path) -> PathBuf {
    let deck = support::deck_in(dir, "분기 보고");
    let theme = deck.join("theme.ts");
    let text = std::fs::read_to_string(&theme).unwrap();
    assert!(text.contains(DECK_FACE));
    std::fs::write(&theme, text.replace(DECK_FACE, ABSENT)).unwrap();
    deck
}

/// The viewer of `dir`'s app data with `path` opened, drawing the title bar.
fn opened(dir: &Path, path: &Path) -> Viewer {
    let mut viewer = viewer_in(dir);
    viewer.open_path(path);
    support::opened(&mut viewer);
    viewer.draw_title_bar(WINDOW_BUTTONS_WIDTH);
    viewer
}

/// Each frame by its name in the fit run, and the viewer in its state.
type Frame = (&'static str, fn(&Path) -> Viewer);

const FRAMES: [Frame; 2] = [("substituted", substituted_state), ("unread", unread_state)];

fn substituted_state(dir: &Path) -> Viewer {
    let deck = absent_face_deck(dir);
    opened(dir, &deck)
}

fn unread_state(dir: &Path) -> Viewer {
    let pptx = pptx_with_unused_face(dir, "분기 보고.pptx");
    opened(dir, &pptx)
}

/// `viewer` drawn in `language` in a window of `size`, its slides drawn, then its 「글꼴 대체 n」
/// pressed.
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
    let count = h.state().viewer.font_report().count();
    assert!(count > 0, "nothing to report");
    press_indicator(&mut h, language, count);
    // The pseudo language's status texts, longer than any language's, leave the smallest
    // window no room for the indicator on the left (viewer.md 「창 구성」 좁은 창: the left
    // texts give way to the right group); every real language keeps it in view.
    let hidden = language == Language::Pseudo && size.0 < 1024.0;
    if !hidden {
        assert_eq!(
            h.state().viewer.status_popover(),
            Some(StatusPopover::Fonts),
            "{language:?}, {size:?}"
        );
    }
    h
}

/// Presses 「글꼴 대체 n」 on its icon, which stays in view when a narrow window shortens the
/// status bar's left texts.
fn press_indicator(h: &mut Harness<'static, State>, language: Language, count: usize) {
    let rect = h.get_by_label(&indicator(language, count)).rect();
    let at = pos2(rect.left() + rect.height() / 2.0, rect.center().y);
    h.drag_at(at);
    h.drop_at(at);
    h.run();
}

/// 「글꼴 대체 n」 in `language`.
fn indicator(language: Language, count: usize) -> String {
    Localizer::new(language, &resources())
        .text_with(
            VIEWER_STATUS_FONTS_SUBSTITUTED,
            &Args::new().number("count", count as f64),
        )
        .as_str()
        .to_owned()
}

#[test]
fn substituted() {
    let mut h = harness_in(
        substituted_state(&scratch("frame-fonts-substituted")),
        Language::Korean,
        WINDOW,
    );
    let report = h.state().viewer.font_report().clone();
    assert!(report.unread.is_empty());
    assert!(
        report.substituted.iter().any(|s| s.requested == ABSENT),
        "{report:?}"
    );
    assert_eq!(report.count(), 1, "{report:?}");
    h.get_by_label(&format!(
        "{ABSENT} → {}",
        report.substituted[0].used.as_deref().unwrap_or_default()
    ));
    h.snapshot("fonts_substituted");
    // A second press closes it.
    press_indicator(&mut h, Language::Korean, 1);
    assert_eq!(h.state().viewer.status_popover(), None);
}

/// The status indicator's popover stands with its left end on the indicator's and is 380 wide
/// (viewer.md 「위젯」), the indicator is on while it is open, and Esc closes it.
#[test]
fn the_popover_stands_on_its_indicator_is_380_wide_and_esc_closes_it() {
    let mut h = harness_in(
        substituted_state(&scratch("frame-fonts-popover")),
        Language::Korean,
        WINDOW,
    );
    let count = h.state().viewer.font_report().count();
    let name = indicator(Language::Korean, count);
    let indicator = h.get_by_label(&name).rect();
    let left = indicator.left();
    let filled = |output: &FullOutput| {
        output.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, Shape::Rect(r)
                if r.fill == LIGHT.on && r.rect.intersects(indicator))
        })
    };
    assert!(
        filled(h.output()),
        "the indicator is drawn on while its popover is open"
    );
    let frames: Vec<Rect> = h
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Rect(r) => Some(r.rect),
            _ => None,
        })
        .filter(|r| (r.width() - 380.0).abs() <= 0.25 && (r.left() - left).abs() <= 1.5)
        .collect();
    assert!(
        !frames.is_empty(),
        "no frame 380 wide stands on the indicator's left end {left}"
    );
    h.key_press(Key::Escape);
    h.run();
    assert_eq!(h.state().viewer.status_popover(), None, "Esc closed it");
}

/// A PPTX whose embedded face the presentation lists but does not use (no
/// `embedTrueTypeFonts`) shows the face with why it was not used, and counts it once with the
/// family its text was drawn in another face for.
#[test]
fn unread() {
    let mut h = harness_in(
        unread_state(&scratch("frame-fonts-unread")),
        Language::Korean,
        WINDOW,
    );
    let report = h.state().viewer.font_report().clone();
    assert!(
        report.unread.contains(&UnreadFont {
            name: DECK_FACE.to_owned(),
            reason: UnreadReason::NotEnabled,
        }),
        "{report:?}"
    );
    assert!(
        report.substituted.iter().any(|s| s.requested == DECK_FACE),
        "{report:?}"
    );
    assert_eq!(report.count(), 1, "the face counts once: {report:?}");
    let l10n = Localizer::new(Language::Korean, &resources());
    h.get_by_label(l10n.text(VIEWER_FONTS_UNREAD_TITLE).as_str());
    let reason = l10n.text(VIEWER_FONTS_UNREAD_NOT_ENABLED);
    let row = l10n.text_with(
        VIEWER_FONTS_UNREAD_ROW,
        &Args::new()
            .text("name", DECK_FACE)
            .text("reason", reason.as_str()),
    );
    h.get_by_label(row.as_str());
    h.snapshot("fonts_unread");
    // A click elsewhere closes it.
    let elsewhere = pos2(WINDOW.0 / 2.0, WINDOW.1 / 2.0);
    h.drag_at(elsewhere);
    h.drop_at(elsewhere);
    h.run();
    assert_eq!(h.state().viewer.status_popover(), None);
}

/// Every font frame fits in the pseudo language, Korean and English, in every window: no text
/// is cut, runs out of its clip, leaves the screen or lies over another, save a status bar
/// text on the left that ends in an ellipsis.
#[test]
fn every_fonts_frame_fits_in_every_language() {
    pseudo::every_language(|language| {
        for size in WINDOWS {
            for (name, state) in FRAMES {
                let dir = scratch(&format!("fonts-fits-{name}-{language:?}-{}", size.0));
                let h = harness_in(state(&dir), language, size);
                pseudo::assert_fits_with_status_bar(
                    h.output(),
                    Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1)),
                    &format!("{name}, {language:?}, {size:?}"),
                );
            }
        }
    });
}
