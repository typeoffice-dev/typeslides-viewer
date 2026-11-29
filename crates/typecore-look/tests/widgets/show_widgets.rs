//! The gallery of the widgets a page that could not be made and a command draw: the failed
//! page's card, the build failure's page and a command's buttons.

use egui::{Frame, Rect, Ui, vec2};
use typecore_l10n::{Args, Key};
use typecore_look::Icon;
use typecore_look::palette::colors;
use typecore_look::widgets::{
    BuildFailure, CommandButton, ErrorRow, FailedPage, Place, Surface, hatch,
};

use super::{finish, harness};
use crate::common::copy;

/// The card in the place of slide 3, which could not be drawn.
#[test]
pub(super) fn failed_slide_snapshot() {
    let mut h = harness(640.0, 400.0, 1.0, |ui, s| {
        let rect = Rect::from_min_size(ui.min_rect().min + vec2(40.0, 40.0), vec2(560.0, 315.0));
        let title = s.l10n.text_with(
            Key::message("w-failed-title"),
            &Args::new().number("number", 3.0),
        );
        let reason = copy(&s.l10n, "w-failed-reason");
        ui.add(FailedPage::new(&s.look, title, reason, rect));
    });
    finish(&mut h, "viewer_failed_slide");
}

/// The page of a presentation that did not build, with an error placed on a slide and one not.
#[test]
pub(super) fn build_failure_snapshot() {
    let mut h = harness(1000.0, 480.0, 1.0, |ui, s| {
        let title = copy(&s.l10n, "w-build-failed");
        let hint = s.l10n.text(Key::attribute("w-build-failed", "hint"));
        let rows = [
            ErrorRow {
                sentence: s.l10n.text_with(
                    Key::message("w-diagnostic"),
                    &Args::new().text("code", "part-invalid"),
                ),
                place: Some(
                    s.l10n.text_with(
                        Key::message("w-location"),
                        &Args::new()
                            .number("number", 3.0)
                            .text("name", "분기 핵심 지표"),
                    ),
                ),
            },
            ErrorRow {
                sentence: s.l10n.text_with(
                    Key::message("w-diagnostic"),
                    &Args::new().text("code", "module-unresolved"),
                ),
                place: None,
            },
        ];
        ui.add(BuildFailure::new(&s.look, title, hint, &rows));
    });
    finish(&mut h, "viewer_build_failure");
}

/// The stripes of a preview whose picture is still being drawn, on the page's place.
#[test]
pub(super) fn pending_preview_snapshot() {
    let mut h = harness(240.0, 150.0, 1.0, |ui, _| {
        let rect = Rect::from_min_size(ui.min_rect().min + vec2(20.0, 20.0), vec2(200.0, 112.5));
        hatch(ui.painter(), rect);
    });
    finish(&mut h, "pending_preview");
}

/// A command's button in each place a bar puts one, on, plain and disabled: the toolbar with its
/// name and as its icon, the presenter view's dark tools, the status bar's segment and icon
/// button, and the reading view's button.
#[test]
pub(super) fn command_buttons_snapshot() {
    let mut h = harness(760.0, 260.0, 1.0, |ui, s| {
        let text = |id| copy(&s.l10n, id);
        let keys = || Some(text("w-find-in-slides"));
        let row = |ui: &mut Ui, place, icon, dark| {
            for (on, enabled) in [(true, true), (false, true), (false, false)] {
                ui.add(
                    CommandButton::new(&s.look, place, icon, text("w-normal"))
                        .on(on)
                        .enabled(enabled)
                        .dark(dark)
                        .keys(keys()),
                );
            }
        };
        Frame::new()
            .fill(Surface::Chrome.fill(colors(ui)))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| row(ui, Place::Toolbar, Some(Icon::SlideText), false));
                ui.horizontal(|ui| row(ui, Place::ToolbarIcon, Some(Icon::SlideText), false));
            });
        Surface::DarkPanel.frame(colors(ui)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| row(ui, Place::Toolbar, Some(Icon::DismissCircle), true));
        });
        Frame::new()
            .fill(Surface::Panel.fill(colors(ui)))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| row(ui, Place::Status, Some(Icon::Notebook), false));
                ui.horizontal(|ui| row(ui, Place::StatusIcon, Some(Icon::SlideGrid), false));
                ui.horizontal(|ui| row(ui, Place::Toolbar, None, false));
            });
    });
    finish(&mut h, "viewer_command_buttons");
}
