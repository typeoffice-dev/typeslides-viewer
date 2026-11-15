//! What a screen reader reads of the widgets that draw a description under their name: the
//! checkbox, the setting row and the notice give it as the node's description.
#![cfg(not(target_arch = "wasm32"))]

mod common;

use std::sync::Arc;

use egui::Theme;
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use slideglance_font::AppFonts;
use slideglance_l10n::{Language, Localizer};
use slideglance_look::Look;
use slideglance_look::widgets::{Checkbox, Notice, SettingRow};

use common::copy;

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
    on: bool,
}

#[test]
fn descriptions_reach_the_screen_reader() {
    let state = State {
        look: Look::new(),
        l10n: common::localizer(Language::Korean),
        app: common::app_fonts(),
        on: true,
    };
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(1000.0, 400.0))
        .build_ui_state(
            |ui, s: &mut State| {
                if s.look.fonts().is_none() {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                }
                s.look.apply_once(ui.ctx());
                let (look, l10n) = (&s.look, &s.l10n);
                ui.add(
                    Checkbox::new(look, &mut s.on, copy(l10n, "w-pdf-hidden"))
                        .description(copy(l10n, "w-pdf-note")),
                );
                SettingRow::new(copy(l10n, "w-language-row"))
                    .description(copy(l10n, "w-language-description"))
                    .show(ui, |_| {});
                ui.add(Notice::new(copy(l10n, "w-no-slides")).hint(copy(l10n, "w-find-none")));
            },
            state,
        );
    h.run();
    let l10n = &h.state().l10n;
    let cases = [
        ("w-pdf-hidden", "w-pdf-note"),
        ("w-language-row", "w-language-description"),
        ("w-no-slides", "w-find-none"),
    ]
    .map(|(name, description)| {
        (
            copy(l10n, name).as_str().to_owned(),
            copy(l10n, description).as_str().to_owned(),
        )
    });
    for (name, description) in cases {
        let node = h.get_by_label(&name);
        assert_eq!(
            node.accesskit_node().description(),
            Some(description),
            "{name}"
        );
    }
}

struct Mixed {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
    on: bool,
    mixed: bool,
}

/// A checkbox over values that differ reads as mixed, and a press checks it.
#[test]
fn a_mixed_checkbox_reads_as_mixed_and_a_press_checks_it() {
    let state = Mixed {
        look: Look::new(),
        l10n: common::localizer(Language::Korean),
        app: common::app_fonts(),
        on: false,
        mixed: true,
    };
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(600.0, 200.0))
        .build_ui_state(
            |ui, s: &mut Mixed| {
                if s.look.fonts().is_none() {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                }
                s.look.apply_once(ui.ctx());
                let response = ui.add(
                    Checkbox::new(&s.look, &mut s.on, copy(&s.l10n, "w-pdf-hidden")).mixed(s.mixed),
                );
                if response.changed() {
                    s.mixed = false;
                }
            },
            state,
        );
    h.run();
    let name = copy(&h.state().l10n, "w-pdf-hidden").as_str().to_owned();
    assert_eq!(
        h.get_by_label(&name).accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::Mixed)
    );
    h.get_by_label(&name).click();
    h.run();
    assert!(h.state().on, "a press on a mixed box checks it");
    assert!(!h.state().mixed);
    assert_eq!(
        h.get_by_label(&name).accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True)
    );
}
