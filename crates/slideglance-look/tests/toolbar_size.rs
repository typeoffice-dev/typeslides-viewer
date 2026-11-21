//! The size a toolbar button takes: the toolbar's own, or the square a list row gives it, so a
//! row of a given height holds its buttons and nothing of them stands past the row.
#![cfg(not(target_arch = "wasm32"))]

mod common;

use std::sync::Arc;

use egui::{Rect, Theme, vec2};
use egui_kittest::Harness;
use slideglance_font::AppFonts;
use slideglance_l10n::{Language, Localizer};
use slideglance_look::Look;
use slideglance_look::icons::Icon;
use slideglance_look::widgets::ToolbarButton;

use common::copy;

/// The side of the square: the height of a row of 「선택 창」.
const SIDE: f32 = 26.0;

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
    toolbar: Rect,
    square: Rect,
}

#[test]
fn a_square_button_takes_its_square_and_a_toolbar_button_the_toolbars_size() {
    let state = State {
        look: Look::new(),
        l10n: common::localizer(Language::Korean),
        app: common::app_fonts(),
        toolbar: Rect::NOTHING,
        square: Rect::NOTHING,
    };
    let mut h = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(400.0, 200.0))
        .build_ui_state(
            |ui, s: &mut State| {
                if s.look.fonts().is_none() {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                }
                s.look.apply_once(ui.ctx());
                let name = copy(&s.l10n, "w-section-up");
                s.toolbar = ui
                    .add(ToolbarButton::icon_only(&s.look, Icon::Eye, name.clone()))
                    .rect;
                s.square = ui
                    .add(ToolbarButton::icon_only(&s.look, Icon::Eye, name).square(SIDE))
                    .rect;
            },
            state,
        );
    h.run();
    let s = h.state();
    assert_eq!(s.square.size(), vec2(SIDE, SIDE));
    assert!(
        s.toolbar.width() > SIDE && s.toolbar.height() > SIDE,
        "the toolbar's button is larger than the row's square: {:?}",
        s.toolbar
    );
}
