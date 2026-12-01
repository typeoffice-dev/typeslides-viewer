//! The gallery of the viewer's own widgets: every widget of [`CATALOGUE`] drawn in its variants
//! and states with the look's UI fonts, a snapshot of each written to `tests/snapshots/`
//! (`UPDATE_SNAPSHOTS=1` writes them anew), and a widget this module defines but the catalogue
//! or the gallery lacks fails a test.

#[path = "../../tests/typecore/mod.rs"]
mod typecore;

use std::path::Path;
use std::sync::Arc;

use egui::{Frame, Rect, Theme, Ui, vec2};
use egui_kittest::Harness;
use typecore_font::AppFonts;
use typecore_l10n::{Key, Language, Localizer};
use typecore_look::Look;
use typecore_look::palette::colors;
use typecore_look::widgets::Surface;

use super::{CATALOGUE, SheetGroup, SheetRow, ShortcutSheet, test_app_fonts};
use crate::resources;
use typecore_app::components::scroll_bars::PageScrollBars;

/// Which snapshot draws which widget of the catalogue.
const GALLERY: &[(&str, &[&str])] = &[
    ("viewer_shortcut_sheet", &["ShortcutSheet"]),
    ("viewer_scroll_bars", &["PageScrollBars"]),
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

#[test]
fn scroll_bars_snapshot() {
    let mut h = harness(320.0, 200.0, |ui, _| {
        Frame::new()
            .fill(Surface::Workspace.fill(colors(ui)))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                let area = ui.max_rect();
                let slide = Rect::from_min_size(area.min - vec2(80.0, 40.0), area.size() * 2.0);
                PageScrollBars::new(area, slide).show(ui);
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
    let source = [
        include_str!("mod.rs").to_string(),
        typecore::read("typecore-app", "src/components/scroll_bars.rs"),
    ]
    .concat();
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
