//! The gallery of the viewer's own widgets: every widget of [`CATALOGUE`] drawn in its variants
//! and states with the look's UI fonts, a snapshot of each written to `tests/snapshots/`
//! (`UPDATE_SNAPSHOTS=1` writes them anew), and a widget this module defines but the catalogue
//! or the gallery lacks fails a test.

use std::path::Path;
use std::sync::Arc;

use egui::{Frame, Rect, Theme, Ui, vec2};
use egui_kittest::Harness;
use slideglance_font::AppFonts;
use slideglance_l10n::{Args, Key, Language, Localizer};
use slideglance_look::palette::colors;
use slideglance_look::widgets::{Button, Logo, SettingRow, Surface, button_row};
use slideglance_look::{Look, tokens};

use super::{
    AboutCard, CATALOGUE, Crumb, LicenseRow, LicenseTable, PageTitle, SettingGroup, SheetGroup,
    SheetRow, ShortcutSheet, SlideScrollBars, test_app_fonts,
};
use crate::about::{APP_NAME, LOGO_SVG};
use crate::keys::VIEWER_SETTINGS_LANGUAGE__DESCRIPTION;
use crate::resources;

/// Which snapshot draws which widget of the catalogue.
const GALLERY: &[(&str, &[&str])] = &[
    ("viewer_shortcut_sheet", &["ShortcutSheet"]),
    ("viewer_settings_parts", &["Crumb"]),
    ("viewer_about_card", &["AboutCard"]),
    ("viewer_scroll_bars", &["SlideScrollBars"]),
    ("viewer_license_table", &["LicenseTable"]),
];

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
}

fn harness(
    width: f32,
    height: f32,
    mut draw: impl FnMut(&mut Ui, &mut State) + 'static,
) -> Harness<'static, State> {
    let state = State {
        look: Look::new(),
        l10n: Localizer::new(Language::Korean, &resources()),
        app: test_app_fonts(),
    };
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(width, height))
        .build_ui_state(
            move |ui, s: &mut State| {
                if s.look.fonts().is_none() {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                }
                s.look.apply_once(ui.ctx());
                draw(ui, s);
            },
            state,
        );
    h.run();
    h
}

/// The keyboard shortcuts page with two groups, a long list of keys and a command the viewer
/// does not carry yet, dimmed.
#[test]
fn shortcut_sheet_snapshot() {
    let mut h = harness(1000.0, 360.0, |ui, s| {
        let text = |id| s.l10n.text(Key::message(id));
        let row = |name, keys, enabled| SheetRow {
            name: text(name),
            keys: text(keys),
            enabled,
        };
        let sheet = ShortcutSheet {
            back: text("viewer-shortcuts-back"),
            title: text("viewer-shortcuts-title"),
            groups: vec![
                SheetGroup {
                    name: text("viewer-group-view"),
                    rows: vec![
                        row("viewer-command-normal", "viewer-key-home", true),
                        row("viewer-command-sorter", "viewer-key-page-down", true),
                    ],
                },
                SheetGroup {
                    name: text("viewer-group-show"),
                    rows: vec![
                        row("viewer-command-next", "viewer-key-space", true),
                        row("viewer-command-black-screen", "viewer-key-escape", false),
                    ],
                },
            ],
        };
        let _ = sheet.show(&s.look, ui);
    });
    h.snapshot("viewer_shortcut_sheet");
}

/// The parts of the settings pages: the page's title, a titled group of settings and the path
/// above the license list.
#[test]
fn settings_parts_snapshot() {
    let mut h = harness(900.0, 260.0, |ui, s| {
        let text = |id| s.l10n.text(Key::message(id));
        Frame::new()
            .fill(Surface::Panel.fill(colors(ui)))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add(PageTitle(text("viewer-settings-section-general")));
                SettingGroup::titled(text("viewer-settings-group-language")).show(ui, |ui| {
                    SettingRow::new(text("viewer-settings-language"))
                        .description(s.l10n.text(VIEWER_SETTINGS_LANGUAGE__DESCRIPTION))
                        .show(ui, |ui| {
                            ui.add(Button::secondary(
                                &s.look,
                                s.l10n.language_name(Language::Korean),
                            ))
                        });
                });
                SettingGroup::untitled().show(ui, |ui| {
                    let mut hidden = true;
                    SettingRow::new(text("viewer-settings-pdf-hidden")).checkbox(
                        ui,
                        &s.look,
                        &mut hidden,
                    );
                });
                Crumb::new(
                    &s.look,
                    text("viewer-settings-section-about"),
                    text("viewer-licenses-heading"),
                )
                .show(ui);
            });
    });
    h.snapshot("viewer_settings_parts");
}

/// The about card: the logo, the name, the version, three facts and the buttons.
#[test]
fn about_card_snapshot() {
    let mut h = harness(900.0, 260.0, |ui, s| {
        let text = |id| s.l10n.text(Key::message(id));
        Frame::new()
            .fill(Surface::Panel.fill(colors(ui)))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                let version = s.l10n.text_with(
                    Key::message("viewer-about-version"),
                    &Args::new()
                        .text("version", "1.0.0-alpha.0")
                        .text("commit", "702c12f"),
                );
                let facts = vec![
                    (
                        text("viewer-about-label-made-by"),
                        text("viewer-about-made-by"),
                    ),
                    (
                        text("viewer-about-label-copyright"),
                        text("viewer-about-copyright"),
                    ),
                    (
                        text("viewer-about-label-license"),
                        text("viewer-about-license"),
                    ),
                ];
                let logo = Logo::new(
                    LOGO_SVG,
                    text("viewer-about-logo-name"),
                    tokens::about::LOGO,
                );
                AboutCard::new(logo, APP_NAME, version, facts).show(ui, |ui| {
                    button_row(ui, |ui| {
                        for id in [
                            "viewer-about-open-source",
                            "viewer-about-repository",
                            "viewer-about-copy-info",
                        ] {
                            ui.add(Button::secondary(&s.look, text(id)));
                        }
                    });
                });
            });
    });
    h.snapshot("viewer_about_card");
}

/// The license table: its header, rows that are cut with an ellipsis, a row under the pointer,
/// the open row with its license text and the row of the other libraries.
#[test]
fn license_table_snapshot() {
    let mut h = harness(900.0, 330.0, |ui, s| {
        let text = |id| s.l10n.text(Key::message(id));
        let row = |name: &str, license: &str, used_by| LicenseRow {
            name: name.to_owned(),
            license: license.to_owned(),
            used_by,
        };
        let rows = vec![
            row(
                "egui · eframe",
                "MIT OR Apache-2.0",
                Some(text("viewer-licenses-use-screen")),
            ),
            row("taffy", "MIT", Some(text("viewer-licenses-use-layout"))),
            row(
                "a-library-with-a-name-that-is-far-too-long-for-its-column",
                "MIT OR Apache-2.0 OR Unicode-3.0",
                Some(text("viewer-licenses-use-app-fonts")),
            ),
            row("QuickJS", "MIT", Some(text("viewer-licenses-use-script"))),
            row("그 밖의 라이브러리 212개", "", None),
        ];
        let table = LicenseTable {
            headers: [
                text("viewer-licenses-column-name"),
                text("viewer-licenses-column-license"),
                text("viewer-licenses-column-used-by"),
            ],
            rows: &rows,
            no_text: text("viewer-licenses-no-text"),
        };
        let mut open = Some(1);
        Frame::new().fill(Surface::Panel.fill(colors(ui))).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            table.show(ui, &mut open, |_| {
                Some("MIT License\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software.")
            });
        });
    });
    h.snapshot("viewer_license_table");
}

#[test]
fn scroll_bars_snapshot() {
    let mut h = harness(320.0, 200.0, |ui, _| {
        Frame::new()
            .fill(Surface::Workspace.fill(colors(ui)))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                let area = ui.max_rect();
                let slide = Rect::from_min_size(area.min - vec2(80.0, 40.0), area.size() * 2.0);
                SlideScrollBars::new(area, slide).show(ui);
            });
    });
    h.snapshot("viewer_scroll_bars");
}

/// Every widget of the catalogue is drawn by a snapshot of the gallery that was written, and
/// every widget the module defines is in the catalogue.
#[test]
fn every_viewer_widget_is_catalogued_and_in_the_gallery() {
    let snapshots = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    let drawn: Vec<&str> = GALLERY
        .iter()
        .flat_map(|(_, w)| w.iter().copied())
        .collect();
    for entry in CATALOGUE {
        assert!(
            drawn.contains(&entry.widget),
            "{} is in no gallery snapshot",
            entry.widget
        );
    }
    for (name, _) in GALLERY {
        assert!(
            snapshots.join(format!("{name}.png")).is_file(),
            "the gallery names {name}, which no snapshot wrote"
        );
    }
    let source = [include_str!("mod.rs"), include_str!("scroll_bars.rs")].concat();
    let defined: Vec<&str> = source
        .lines()
        .filter_map(|l| {
            let rest = l
                .strip_prefix("pub struct ")
                .or_else(|| l.strip_prefix("pub enum "))?;
            rest.split(|c: char| !c.is_alphanumeric() && c != '_')
                .next()
        })
        .filter(|name| *name != "ViewerWidget")
        .collect();
    for name in defined {
        assert!(
            CATALOGUE
                .iter()
                .any(|e| e.widget == name || e.parts.contains(&name)),
            "{name} is defined in the components module but not in its CATALOGUE"
        );
    }
}
