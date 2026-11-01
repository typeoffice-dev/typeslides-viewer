//! The dark menu's size against what PowerPoint draws for the right-click menu of a slide show:
//! a native menu whose names are 13 points in rows 24 points high, 196 points wide with 16
//! points left of a name (PowerPoint 16.114 on a 2048 by 1280 point display, measured from the
//! capture of `testing/powerpoint-probes/ink-keep`), however large the screen. At the touch
//! sizes a row is a 44 point target.
#![cfg(not(target_arch = "wasm32"))]

mod common;

use std::sync::Arc;

use egui::{Rect, Theme, Ui, vec2};
use egui_kittest::Harness;
use slideglance_font::AppFonts;
use slideglance_l10n::{Language, Localizer};
use slideglance_look::Look;
use slideglance_look::form::{Form, InputKind};
use slideglance_look::palette::colors;
use slideglance_look::tokens::menu;
use slideglance_look::widgets::{MenuItem, MenuKind, menu_frame, menu_separator};

use common::copy;

/// PowerPoint's menu: the names' size, the rows' height, the menu's narrowest width and the
/// space left of a name, in points.
const POWERPOINT_TEXT: f32 = 13.0;
const POWERPOINT_ROW: f32 = 24.0;
const POWERPOINT_WIDTH: f32 = 196.0;
const POWERPOINT_INSET: f32 = 16.0;

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
    touch: bool,
    text: f32,
    rows: Vec<Rect>,
    menu: Rect,
}

/// What a drawn menu measured: the size of its names, the rectangles of its rows (the
/// separator's block fourth) and of its frame.
struct Read {
    text: f32,
    rows: Vec<Rect>,
    menu: Rect,
}

/// A dark menu of three rows, a separator and a fourth row, drawn at a pointer or at the touch
/// sizes, with the rectangles of its rows and its frame read back.
fn drawn(touch: bool) -> Read {
    let state = State {
        look: Look::new(),
        l10n: common::localizer(Language::Korean),
        app: common::app_fonts(),
        touch,
        text: 0.0,
        rows: Vec::new(),
        menu: Rect::NOTHING,
    };
    let mut h = Harness::builder()
        .with_theme(Theme::Dark)
        .with_size(vec2(1280.0, 720.0))
        .build_ui_state(
            |ui: &mut Ui, s: &mut State| {
                if s.look.fonts().is_none() {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, Language::Korean);
                }
                s.look.apply_once(ui.ctx());
                let kind = match s.touch {
                    true => InputKind::Touch,
                    false => InputKind::Pointer,
                };
                Form::of(kind, 1280.0, vec2(1280.0, 720.0)).store(ui.ctx());
                s.rows.clear();
                s.text = MenuKind::Dark.text_size(ui);
                let (look, l10n) = (&s.look, &s.l10n);
                let rows = &mut s.rows;
                let shown = menu_frame(MenuKind::Dark, colors(ui)).show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for id in ["w-black", "w-white", "w-hide-presenter"] {
                            let row = ui.add(MenuItem::new(look, MenuKind::Dark, copy(l10n, id)));
                            rows.push(row.rect);
                        }
                        let line = menu_separator(ui, MenuKind::Dark);
                        rows.push(line.rect);
                        let row = ui.add(MenuItem::new(look, MenuKind::Dark, copy(l10n, "w-swap")));
                        rows.push(row.rect);
                    })
                });
                s.menu = shown.response.rect;
            },
            state,
        );
    h.run();
    let s = h.state();
    Read {
        text: s.text,
        rows: s.rows.clone(),
        menu: s.menu,
    }
}

#[test]
fn a_dark_menu_at_a_pointer_is_as_large_as_powerpoints() {
    let s = drawn(false);
    assert!(
        (s.text - POWERPOINT_TEXT).abs() <= 1.0,
        "names are {} points, PowerPoint's are {POWERPOINT_TEXT}",
        s.text
    );
    for row in [s.rows[0], s.rows[1], s.rows[2], s.rows[4]] {
        assert!(
            (row.height() - POWERPOINT_ROW).abs() <= 1.0,
            "a row is {} points high, PowerPoint's are {POWERPOINT_ROW}",
            row.height()
        );
    }
    assert!(
        (s.menu.width() - POWERPOINT_WIDTH).abs() <= 10.0,
        "the menu is {} points wide, PowerPoint's is {POWERPOINT_WIDTH} with names this short",
        s.menu.width()
    );
    // The separator's block is PowerPoint's 11 points between two rows.
    assert!((s.rows[3].height() - 11.0).abs() <= 1.0, "{:?}", s.rows[3]);
    assert!(
        (menu::DARK_PADDING.0 - POWERPOINT_INSET).abs() < 0.01,
        "a name stands {} points from the edge, PowerPoint's {POWERPOINT_INSET}",
        menu::DARK_PADDING.0
    );
}

#[test]
fn a_dark_menu_at_the_touch_sizes_keeps_44_point_rows() {
    let s = drawn(true);
    for row in [s.rows[0], s.rows[1], s.rows[2], s.rows[4]] {
        assert!(row.height() >= 44.0, "{}", row.height());
    }
    assert!((s.text - 14.0).abs() < 0.01, "{}", s.text);
}
