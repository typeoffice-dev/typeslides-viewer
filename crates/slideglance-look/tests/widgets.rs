//! One kittest snapshot per widget, drawn in the look with the UI fonts of the app font set and
//! the viewer's wording, in the states the viewer frames of the mockup draw. The snapshots are
//! written to `tests/snapshots/` for review; `UPDATE_SNAPSHOTS=1` writes them anew.
#![cfg(not(target_arch = "wasm32"))]

mod common;

use std::sync::Arc;

use egui::{Frame, Ui, vec2};
use egui_kittest::Harness;
use slideglance_font::AppFonts;
use slideglance_l10n::{Language, Localizer};
use slideglance_look::tokens::{PANEL, STATUS, WORKSPACE};
use slideglance_look::widgets::{
    Button, Checkbox, Dialog, DialogButton, MenuItem, MenuKind, MessageBar, MessageKind,
    RecentEntry, SettingRow, StartPage, StatusSegment, StatusState, TextField, ToolbarButton,
    menu_frame, menu_separator, status_bar_frame, toolbar_frame, toolbar_separator,
};
use slideglance_look::{Icon, Look};

use common::copy;

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
    ready: bool,
    text: String,
    filled: String,
    checks: [bool; 4],
    frames: u32,
}

fn harness(
    width: f32,
    height: f32,
    pixels_per_point: f32,
    mut draw: impl FnMut(&mut Ui, &mut State) + 'static,
) -> Harness<'static, State> {
    let state = State {
        look: Look::new(),
        l10n: common::localizer(Language::Korean),
        app: common::app_fonts(),
        ready: false,
        text: String::new(),
        filled: "분기 보고.pdf".to_string(),
        checks: [true, false, true, false],
        frames: 0,
    };
    let mut harness = Harness::builder()
        .with_size(vec2(width, height))
        .with_pixels_per_point(pixels_per_point)
        .build_ui_state(
            move |ui, s: &mut State| {
                if !s.ready {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                    s.look.apply(ui.ctx());
                    s.ready = true;
                }
                s.frames += 1;
                draw(ui, s);
            },
            state,
        );
    harness.run();
    harness
}

fn toolbar(ui: &mut Ui, s: &mut State, enabled: bool) {
    let (look, l10n) = (&s.look, &s.l10n);
    toolbar_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.add(ToolbarButton::new(
                look,
                Icon::FolderOpen,
                copy(l10n, "w-open"),
            ));
            toolbar_separator(ui);
            for (icon, id) in [
                (Icon::SlidePlay, "w-from-start"),
                (Icon::Play, "w-from-current"),
                (Icon::Presenter, "w-presenter"),
            ] {
                ui.add(ToolbarButton::new(look, icon, copy(l10n, id)).enabled(enabled));
            }
            toolbar_separator(ui);
            ui.add(
                ToolbarButton::new(look, Icon::SlideText, copy(l10n, "w-normal"))
                    .on(enabled)
                    .enabled(enabled),
            );
            ui.add(
                ToolbarButton::new(look, Icon::SlideGrid, copy(l10n, "w-sorter")).enabled(enabled),
            );
            ui.add(
                ToolbarButton::new(look, Icon::BookOpen, copy(l10n, "w-reading")).enabled(enabled),
            );
            toolbar_separator(ui);
            ui.add(
                ToolbarButton::new(look, Icon::ArrowExport, copy(l10n, "w-export"))
                    .enabled(enabled),
            );
            ui.add(
                TextField::new(look, &mut s.text, copy(l10n, "w-find"), 240.0)
                    .icon(Icon::Search)
                    .hint(copy(l10n, "w-find"))
                    .enabled(enabled),
            );
            ui.add(ToolbarButton::icon_only(
                look,
                Icon::Settings,
                copy(l10n, "w-settings"),
            ));
        });
    });
}

#[test]
fn toolbar_snapshot() {
    let mut h = harness(1120.0, 56.0, 1.0, |ui, s| toolbar(ui, s, true));
    h.snapshot("toolbar");
}

#[test]
fn toolbar_without_a_presentation_snapshot() {
    let mut h = harness(1120.0, 56.0, 1.0, |ui, s| toolbar(ui, s, false));
    h.snapshot("toolbar_disabled");
}

#[test]
fn toolbar_at_2x_snapshot() {
    let mut h = harness(1120.0, 56.0, 2.0, |ui, s| toolbar(ui, s, true));
    h.snapshot("toolbar_2x");
}

#[test]
fn status_bar_snapshot() {
    let mut h = harness(1100.0, 44.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        status_bar_frame().fill(STATUS).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.add(StatusSegment::new(look, copy(l10n, "w-slide-position")));
                ui.add(StatusSegment::new(look, copy(l10n, "w-language")));
                ui.add(StatusSegment::indicator(
                    look,
                    Icon::ArrowSync,
                    copy(l10n, "w-building"),
                ));
                ui.add(
                    StatusSegment::indicator(look, Icon::Edit, copy(l10n, "w-editing"))
                        .state(StatusState::Accent),
                );
                ui.add(
                    StatusSegment::indicator(look, Icon::Notebook, copy(l10n, "w-notes"))
                        .clickable(true)
                        .state(StatusState::On),
                );
                ui.add(
                    StatusSegment::indicator(look, Icon::Comment, copy(l10n, "w-comments"))
                        .clickable(true),
                );
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.add(
                    StatusSegment::icon_button(look, Icon::SlideText, copy(l10n, "w-view-normal"))
                        .state(StatusState::On),
                );
                ui.add(StatusSegment::icon_button(
                    look,
                    Icon::SlideGrid,
                    copy(l10n, "w-sorter"),
                ));
                ui.add(StatusSegment::icon_button(
                    look,
                    Icon::BookOpen,
                    copy(l10n, "w-reading"),
                ));
                ui.add(StatusSegment::icon_button(
                    look,
                    Icon::SlidePlay,
                    copy(l10n, "w-view-show"),
                ));
            });
        });
    });
    h.snapshot("status_bar");
}

#[test]
fn message_bars_snapshot() {
    let mut h = harness(1100.0, 160.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        Frame::new().fill(WORKSPACE).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.spacing_mut().item_spacing.y = 12.0;
            MessageBar::new(look, l10n, MessageKind::Error, copy(l10n, "w-not-a-deck"))
                .action(copy(l10n, "w-open-other"))
                .closable()
                .show(ui);
            MessageBar::new(
                look,
                l10n,
                MessageKind::Warning,
                copy(l10n, "w-rebuild-broken"),
            )
            .show(ui);
            MessageBar::new(look, l10n, MessageKind::Info, copy(l10n, "w-fetch-fonts"))
                .primary_action(copy(l10n, "w-fetch"))
                .action(copy(l10n, "w-later"))
                .show(ui);
        });
    });
    h.snapshot("message_bars");
}

#[test]
fn dialog_snapshot() {
    let mut h = harness(800.0, 420.0, 1.0, |ui, s| {
        Frame::new()
            .fill(WORKSPACE)
            .show(ui, |ui| ui.set_min_size(ui.available_size()));
        let (look, l10n) = (&s.look, &s.l10n);
        let [hidden, ..] = &mut s.checks;
        Dialog::new(look, egui::Id::unique("pdf"), copy(l10n, "w-export"))
            .width(500.0)
            .button(DialogButton::secondary(copy(l10n, "w-cancel")))
            .button(DialogButton::primary(copy(l10n, "w-export-button")))
            .show(ui.ctx(), |ui| {
                ui.horizontal(|ui| {
                    ui.label(copy(l10n, "w-pdf-file-name"));
                    ui.add(TextField::new(
                        look,
                        &mut s.filled,
                        copy(l10n, "w-pdf-file-name"),
                        380.0,
                    ));
                });
                ui.add(Checkbox::new(look, hidden, copy(l10n, "w-pdf-hidden")));
                ui.label(copy(l10n, "w-pdf-note"));
            });
    });
    h.snapshot("dialog");
}

#[test]
fn menus_snapshot() {
    let mut h = harness(820.0, 420.0, 1.0, |ui, s| {
        let look = &s.look;
        let l10n = &s.l10n;
        Frame::new().fill(WORKSPACE).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = vec2(40.0, 0.0);
                menu_frame(MenuKind::Light).show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.add(
                            MenuItem::new(look, MenuKind::Light, copy(l10n, "w-about"))
                                .icon(Icon::Info),
                        );
                        menu_separator(ui, MenuKind::Light);
                        ui.add(
                            MenuItem::new(look, MenuKind::Light, copy(l10n, "w-settings-menu"))
                                .icon(Icon::Settings)
                                .shortcut(copy(l10n, "w-key-settings")),
                        );
                        ui.add(
                            MenuItem::new(look, MenuKind::Light, copy(l10n, "w-export"))
                                .enabled(false),
                        );
                    })
                });
                menu_frame(MenuKind::Dark).show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let row = |id, key: Option<&'static str>| {
                            let item = MenuItem::new(look, MenuKind::Dark, copy(l10n, id));
                            match key {
                                Some(k) => item.shortcut(copy(l10n, k)),
                                None => item,
                            }
                        };
                        ui.add(row("w-black", Some("w-key-b")));
                        ui.add(row("w-white", Some("w-key-w")));
                        menu_separator(ui, MenuKind::Dark);
                        ui.add(row("w-hide-presenter", None));
                        ui.add(row("w-swap", None));
                        menu_separator(ui, MenuKind::Dark);
                        ui.add(row("w-end-show", Some("w-key-esc")));
                    })
                });
            });
        });
    });
    h.snapshot("menus");
}

#[test]
fn buttons_snapshot() {
    let mut h = harness(760.0, 96.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        Frame::new().fill(PANEL).inner_margin(12).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.add(Button::secondary(look, copy(l10n, "w-cancel")));
                ui.add(Button::primary(look, copy(l10n, "w-export-button")));
                ui.add(Button::secondary(look, copy(l10n, "w-cancel")).enabled(false));
                ui.add(Button::primary(look, copy(l10n, "w-export-button")).enabled(false));
                ui.add(
                    Button::primary(look, copy(l10n, "w-open"))
                        .icon(Icon::FolderOpen)
                        .large(),
                );
                ui.add(Button::secondary(look, copy(l10n, "w-open-other")).icon(Icon::Folder));
            });
        });
    });
    h.snapshot("buttons");
}

#[test]
fn text_fields_snapshot() {
    let mut h = harness(900.0, 72.0, 1.0, |ui, s| {
        let first = s.frames == 1;
        let (look, l10n) = (&s.look, &s.l10n);
        Frame::new().fill(PANEL).inner_margin(12).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.add(
                    TextField::new(look, &mut s.text, copy(l10n, "w-find"), 240.0)
                        .icon(Icon::Search)
                        .hint(copy(l10n, "w-find")),
                );
                let focused = ui.add(
                    TextField::new(look, &mut s.filled, copy(l10n, "w-pdf-file-name"), 240.0)
                        .icon(Icon::Search),
                );
                if first {
                    focused.request_focus();
                }
                let mut faint = String::new();
                ui.add(
                    TextField::new(look, &mut faint, copy(l10n, "w-find"), 240.0)
                        .hint(copy(l10n, "w-find"))
                        .enabled(false),
                );
            });
        });
    });
    h.snapshot("text_fields");
}

#[test]
fn checkboxes_snapshot() {
    let mut h = harness(700.0, 120.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        let [a, b, c, d] = &mut s.checks;
        Frame::new().fill(PANEL).inner_margin(12).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.add(Checkbox::new(look, a, copy(l10n, "w-pdf-hidden")));
            ui.add(Checkbox::new(look, b, copy(l10n, "w-pdf-hidden")));
            ui.add(
                Checkbox::new(look, c, copy(l10n, "w-notes-pane"))
                    .description(copy(l10n, "w-language-description")),
            );
            ui.add(Checkbox::new(look, d, copy(l10n, "w-notes-pane")).enabled(false));
        });
    });
    h.snapshot("checkboxes");
}

#[test]
fn settings_rows_snapshot() {
    let mut h = harness(1000.0, 170.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        let [on, ..] = &mut s.checks;
        Frame::new().fill(PANEL).inner_margin(12).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.spacing_mut().item_spacing.y = 0.0;
            SettingRow::new(copy(l10n, "w-language-row"))
                .description(copy(l10n, "w-language-description"))
                .show(ui, |ui| {
                    ui.add(Button::secondary(look, copy(l10n, "w-system-language")))
                });
            SettingRow::new(copy(l10n, "w-open-at-start")).show(ui, |ui| {
                ui.add(Button::secondary(look, copy(l10n, "w-start-page")))
            });
            SettingRow::new(copy(l10n, "w-notes-pane")).show(ui, |ui| {
                ui.add(Checkbox::new(look, on, copy(l10n, "w-notes-pane")))
            });
        });
    });
    h.snapshot("settings_rows");
}

#[test]
fn start_page_snapshot() {
    let rows = [
        ("분기 보고", "~/Decks/quarterly", "w-today"),
        ("제품 소개", "~/Decks/product", "w-yesterday"),
        ("2026 사업계획", "~/Decks/plan-2026.pptx", "w-october-14"),
    ];
    let mut h = harness(1600.0, 900.0, 1.0, move |ui, s| {
        let recent: Vec<RecentEntry> = rows
            .iter()
            .map(|(name, location, modified)| RecentEntry {
                name: (*name).to_string(),
                location: (*location).to_string(),
                modified: Some(copy(&s.l10n, modified)),
            })
            .collect();
        StartPage::new(&s.look, &s.l10n, &recent).show(ui);
    });
    h.snapshot("start_page");
}

#[test]
fn start_page_in_english_snapshot() {
    let mut h = harness(1600.0, 500.0, 1.0, move |ui, s| {
        s.l10n.set_language(Language::English);
        let recent = [RecentEntry {
            name: "Quarterly report".to_string(),
            location: "~/Decks/quarterly".to_string(),
            modified: Some(copy(&s.l10n, "w-today")),
        }];
        StartPage::new(&s.look, &s.l10n, &recent).show(ui);
    });
    h.snapshot("start_page_en");
}
