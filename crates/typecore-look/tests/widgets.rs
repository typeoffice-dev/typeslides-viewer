//! One kittest snapshot per widget, drawn in the look with the UI fonts of the app font set and
//! the viewer's wording, in the states the viewer frames of the mockup draw. The snapshots are
//! written to `tests/snapshots/` for review; `UPDATE_SNAPSHOTS=1` writes them anew.
#![cfg(not(target_arch = "wasm32"))]

mod common;
#[path = "common/pseudo.rs"]
mod pseudo;
#[path = "widgets/show_widgets.rs"]
mod show_widgets;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use typecore_look::palette::colors;

use std::iter;
use std::path::Path;

use egui::{Color32, FontFamily, Frame, FullOutput, Id, Pos2, Rect, Role, Shape, Theme, Ui, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use slideglance_font::AppFonts;
use typecore_apphost::appearance::Appearance;
use typecore_l10n::{Args, Key, Language, Localizer, ScreenText};
use typecore_look::form::{Form, InputKind};
use typecore_look::tokens::window::WINDOW_BUTTONS_WIDTH;
use typecore_look::widgets::page::{info_page, info_page_with_side};
use typecore_look::widgets::{AboutCard, AppearanceGroup, Crumb, LicenseRow, LicenseTable};
use typecore_look::widgets::{
    Bar, Button, CATALOGUE, Checkbox, ContextItem, ContextRow, Dialog, DialogButton, DialogHost,
    DialogKind, DialogSpec, Drawer, Edge, FindField, Label, ListSection, MenuItem, MenuKind,
    MessageBar, MessageHost, MessageKind, Notice, PageTitle, PopoverHost, RecentEntry, RecentKind,
    RecentList, Report, ReportRow, ReportSection, SectionName, SectionedList, SettingGroup,
    SettingRow, Sheet, SideMenu, SideMenuAnswer, SideMenuEntry, StartAction, StartPage,
    StatusSegment, StatusState, Surface, TextField, TitleBar, Tone, Toolbar, ToolbarButton,
    ToolbarCommand, ToolbarItem, VariantAxis, VariantBar, WarningLine, WindowLayout, ZoomNames,
    ZoomSlider, button_row, context_menu, context_menu_items, focus_ring, focus_shown,
    light_submenu, menu_frame, menu_separator, report_frame, rule, scrolled, status_group,
};
use typecore_look::widgets::{
    ColorPicker, Dropdown, FoldSection, KeyCap, KeyRow, Logo, PickerState, Swatches, key_card,
    key_columns, rasterize_logo, scrolled_across,
};
use typecore_look::{Icon, Look, keys, tokens};

use common::{copy, start_texts};

/// What a frame test does with the frame it drew.
#[derive(Clone, Copy)]
enum Mode {
    /// Compare it with its snapshot, drawn in Korean.
    Snapshot,
    /// Read it for a text that is cut, off screen or over another, drawn in the language.
    Fit(Language),
}

thread_local! {
    static MODE: Cell<Mode> = const { Cell::new(Mode::Snapshot) };
}

fn language() -> Language {
    match MODE.get() {
        Mode::Snapshot => Language::Korean,
        Mode::Fit(language) => language,
    }
}

/// Ends a frame test: the snapshot `name`, or the fit check of the frame in the language the
/// run draws in.
fn finish(h: &mut Harness<'static, State>, name: &str) {
    match MODE.get() {
        Mode::Snapshot => h.snapshot(name),
        Mode::Fit(language) => {
            let screen = h.ctx.content_rect();
            pseudo::assert_fits(h.output(), screen, &format!("{name}, {language:?}"));
        }
    }
}

/// [`finish`] for a frame whose texts may end in an ellipsis: the app's own texts `ellipsized`
/// (copy ids), as the narrow window's status sentence does, and a presentation's own words
/// `written` (a name, a location). Those may only be shortened with an ellipsis; any other cut
/// fails.
fn finish_allowing_ellipsis(
    h: &mut Harness<'static, State>,
    name: &str,
    ellipsized: &[&'static str],
    written: &[&str],
) {
    match MODE.get() {
        Mode::Snapshot => h.snapshot(name),
        Mode::Fit(language) => {
            let screen = h.ctx.content_rect();
            let l10n = common::localizer(language);
            let mut allowed: Vec<String> = ellipsized
                .iter()
                .map(|id| copy(&l10n, id).as_str().to_owned())
                .collect();
            allowed.extend(written.iter().map(|t| (*t).to_owned()));
            let found: Vec<_> = pseudo::findings(h.output(), screen)
                .into_iter()
                .filter(|f| !(allowed.contains(&f.text) && f.cut == pseudo::Cut::Elided))
                .collect();
            assert!(found.is_empty(), "{name}, {language:?}: {found:#?}");
        }
    }
}

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
    ready: bool,
    text: String,
    filled: String,
    checks: [bool; 4],
    frames: u32,
    picker: PickerState,
}

fn harness(
    width: f32,
    height: f32,
    pixels_per_point: f32,
    mut draw: impl FnMut(&mut Ui, &mut State) + 'static,
) -> Harness<'static, State> {
    let state = State {
        look: Look::new(),
        l10n: common::localizer(language()),
        app: common::app_fonts(),
        ready: false,
        text: String::new(),
        filled: "분기 보고.pdf".to_string(),
        checks: [true, false, true, false],
        frames: 0,
        picker: PickerState::new(Color32::from_rgb(0x4F, 0x81, 0xBD)),
    };
    let mut harness = Harness::builder()
        .with_theme(Theme::Light)
        .with_size(vec2(width, height))
        .with_pixels_per_point(pixels_per_point)
        .build_ui_state(
            move |ui, s: &mut State| {
                if !s.ready {
                    let app = Arc::clone(&s.app);
                    s.look.set_fonts(ui.ctx(), &app, language());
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

/// The viewer's toolbar as 「뷰어 · 기본」 draws it, laid out by the window's toolbar.
fn toolbar(ui: &mut Ui, s: &mut State, enabled: bool) {
    let (look, l10n) = (&s.look, &s.l10n);
    let gated = |icon, id| {
        ToolbarItem::Button(ToolbarCommand::new(icon, copy(l10n, id), id).enabled(enabled))
    };
    let items = vec![
        ToolbarItem::Button(
            ToolbarCommand::new(Icon::FolderOpen, copy(l10n, "w-open"), "w-open").pinned(),
        ),
        ToolbarItem::Separator,
        gated(Icon::SlidePlay, "w-from-start"),
        gated(Icon::Play, "w-from-current"),
        gated(Icon::Presenter, "w-presenter"),
        ToolbarItem::Separator,
        ToolbarItem::Button(
            ToolbarCommand::new(Icon::SlideText, copy(l10n, "w-normal"), "w-normal")
                .on(enabled)
                .enabled(enabled),
        ),
        gated(Icon::SlideGrid, "w-sorter"),
        gated(Icon::BookOpen, "w-reading"),
        ToolbarItem::Separator,
        gated(Icon::ArrowExport, "w-export"),
        ToolbarItem::Find(
            FindField::new(&mut s.text, copy(l10n, "w-find"))
                .shortcut(copy(l10n, "w-find-key"))
                .enabled(enabled),
        ),
        ToolbarItem::Button(
            ToolbarCommand::new(Icon::Settings, copy(l10n, "w-settings"), "w-settings")
                .pinned()
                .icon_only(),
        ),
    ];
    let mut layout = WindowLayout::new(ui, "toolbar");
    layout.toolbar(Toolbar::new(look, l10n, items));
    layout.body(Surface::Workspace, |_| {});
}

/// The viewer's status bar as 「뷰어 · 기본」 draws it, with `status` among its left segments.
fn status_bar(ui: &mut Ui, s: &mut State, status: &'static str) {
    let (look, l10n) = (&s.look, &s.l10n);
    let mut layout = WindowLayout::new(ui, "status");
    layout.status_bar(
        |ui| {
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
            ui.add(StatusSegment::new(look, copy(l10n, status)));
        },
        |ui| {
            ui.add(
                StatusSegment::indicator(look, Icon::Notebook, copy(l10n, "w-notes"))
                    .clickable(true)
                    .state(StatusState::On),
            );
            ui.add(
                StatusSegment::indicator(look, Icon::Comment, copy(l10n, "w-comments"))
                    .clickable(true),
            );
            status_group(ui, |ui| {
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
            let names = ZoomNames {
                zoom_out: copy(l10n, "w-zoom-out"),
                zoom_in: copy(l10n, "w-zoom-in"),
                slider: copy(l10n, "w-zoom"),
                fit: copy(l10n, "w-zoom-fit"),
            };
            ZoomSlider::new(
                look,
                &ZOOM_STEPS,
                0.66,
                Some(copy(l10n, "w-zoom-percent")),
                names,
            )
            .show(ui);
        },
    );
    layout.body(Surface::Workspace, |_| {});
}

/// The copy of the status bar's left segments, which a narrow bar may end in an ellipsis
/// (viewer.md 「창 구성」 좁은 창).
const STATUS_LEFT: [&str; 5] = [
    "w-slide-position",
    "w-language",
    "w-building",
    "w-editing",
    "w-status-ready",
];

/// The canvas's zoom steps (`typecore_canvas::ZOOM_STEPS`), as the viewer passes them.
const ZOOM_STEPS: [f32; 11] = [0.1, 0.25, 0.33, 0.5, 0.66, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0];

#[test]
fn toolbar_snapshot() {
    let mut h = harness(1120.0, 56.0, 1.0, |ui, s| toolbar(ui, s, true));
    finish(&mut h, "toolbar");
}

#[test]
fn toolbar_without_a_presentation_snapshot() {
    let mut h = harness(1120.0, 56.0, 1.0, |ui, s| toolbar(ui, s, false));
    finish(&mut h, "toolbar_disabled");
}

#[test]
fn toolbar_at_2x_snapshot() {
    let mut h = harness(1120.0, 56.0, 2.0, |ui, s| toolbar(ui, s, true));
    finish(&mut h, "toolbar_2x");
}

#[test]
fn status_bar_snapshot() {
    let mut h = harness(1280.0, 60.0, 1.0, |ui, s| {
        status_bar(ui, s, "w-status-ready")
    });
    finish_allowing_ellipsis(&mut h, "status_bar", &STATUS_LEFT, &[]);
}

/// A narrow window (viewer.md 「창 구성」 좁은 창), 1024 wide: names hidden from the right group
/// on, nothing cut.
#[test]
fn toolbar_in_a_narrow_window_snapshot() {
    let mut h = harness(1024.0, 56.0, 1.0, |ui, s| toolbar(ui, s, true));
    finish(&mut h, "toolbar_narrow");
}

/// A narrower window, 300 wide: the find field an icon and the buttons that do not fit in
/// 「더 보기」, 「열기」 and 「설정」 kept.
#[test]
fn toolbar_in_the_narrowest_window_snapshot() {
    let mut h = harness(300.0, 56.0, 1.0, |ui, s| toolbar(ui, s, true));
    finish(&mut h, "toolbar_narrowest");
}

/// The narrowest window with 「더 보기」 open: the buttons that do not fit as its items.
#[test]
fn toolbar_more_menu_snapshot() {
    let mut h = harness(300.0, 340.0, 1.0, |ui, s| toolbar(ui, s, true));
    let more = common::localizer(language()).text(keys::LOOK_TOOLBAR_MORE);
    h.get_by_label(more.as_str()).click();
    h.run();
    finish(&mut h, "toolbar_more");
}

/// The status bar 1280 wide with a long status sentence: the right group whole, the sentence
/// ended with an ellipsis and whole in its tooltip.
#[test]
fn status_bar_with_a_long_sentence_snapshot() {
    let mut h = harness(1280.0, 60.0, 1.0, |ui, s| {
        status_bar(ui, s, "w-long-status")
    });
    let mut left = STATUS_LEFT.to_vec();
    left.push("w-long-status");
    finish_allowing_ellipsis(&mut h, "status_bar_long", &left, &[]);
}

#[test]
fn message_bars_snapshot() {
    let mut h = harness(1100.0, 210.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        Frame::new().fill(colors(ui).workspace).show(ui, |ui| {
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
            // A lead in bold, an icon of the bar's own and buttons with icons.
            MessageBar::new(look, l10n, MessageKind::Warning, copy(l10n, "w-held"))
                .lead(copy(l10n, "w-bar-lead"))
                .icon(Icon::LockClosed)
                .action_with_icon(copy(l10n, "w-retry"), Icon::ArrowSync)
                .action_with_icon(copy(l10n, "w-edit-copy"), Icon::Copy)
                .show(ui);
        });
    });
    finish(&mut h, "message_bars");
}

#[test]
fn dialog_snapshot() {
    let mut h = harness(800.0, 420.0, 1.0, |ui, s| {
        Frame::new()
            .fill(colors(ui).workspace)
            .show(ui, |ui| ui.set_min_size(ui.available_size()));
        let (look, l10n) = (&s.look, &s.l10n);
        let [hidden, ..] = &mut s.checks;
        Dialog::new(look, egui::Id::unique("pdf"), copy(l10n, "w-export"))
            .kind(DialogKind::Export)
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
    finish(&mut h, "dialog");
}

/// The dialog stands in the accessibility tree as a dialog named by its title, holding its
/// heading, its body and its buttons.
#[test]
fn the_dialog_is_a_dialog_named_by_its_title_that_holds_its_controls() {
    let mut h = harness(800.0, 420.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        Dialog::new(
            look,
            egui::Id::unique("named dialog"),
            copy(l10n, "w-export"),
        )
        .button(DialogButton::secondary(copy(l10n, "w-cancel")))
        .button(DialogButton::primary(copy(l10n, "w-export-button")))
        .show(ui.ctx(), |ui| {
            ui.label(copy(l10n, "w-pdf-note"));
        });
    });
    h.run();
    let dialog = h.get_by_role_and_label(Role::Dialog, "PDF로 내보내기");
    for control in ["취소", "내보내기"] {
        let button = dialog.get_by_role_and_label(Role::Button, control);
        assert!(
            dialog.rect().contains_rect(button.rect()),
            "the dialog covers 「{control}」"
        );
    }
    dialog.get_by_label("PDF로 내보내기");
    assert_eq!(
        h.query_all_by_role(Role::Dialog).count(),
        1,
        "one dialog node"
    );
}

#[test]
fn menus_snapshot() {
    let mut h = harness(820.0, 420.0, 1.0, |ui, s| {
        let look = &s.look;
        let l10n = &s.l10n;
        Frame::new().fill(colors(ui).workspace).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = vec2(40.0, 0.0);
                menu_frame(MenuKind::Light, colors(ui)).show(ui, |ui| {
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
                menu_frame(MenuKind::Dark, colors(ui)).show(ui, |ui| {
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
    finish(&mut h, "menus");
}

/// A slide-sized area whose secondary click opens the context menu of two rows, the second
/// disabled; the row pressed is written to the state's text.
fn context_area(ui: &mut Ui, s: &mut State) {
    let (_, response) = ui.allocate_exact_size(vec2(400.0, 300.0), egui::Sense::click());
    let rows = [
        ContextRow {
            text: copy(&s.l10n, "w-about"),
            shortcut: Some(copy(&s.l10n, "w-key-settings")),
            enabled: true,
            reason: None,
        },
        ContextRow {
            text: copy(&s.l10n, "w-export"),
            shortcut: None,
            enabled: false,
            reason: None,
        },
    ];
    if let Some(i) = context_menu(&s.look, &response, &rows) {
        s.text = i.to_string();
    }
}

fn secondary_click(h: &mut Harness<'static, State>, at: egui::Pos2) {
    h.hover_at(at);
    h.run();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run();
    }
}

/// A row pressed by a screen reader (an AccessKit click, no pointer) answers and closes the
/// menu as a pointer press does.
#[test]
fn a_context_menu_row_pressed_by_a_screen_reader_closes_the_menu() {
    let mut h = harness(420.0, 320.0, 1.0, context_area);
    secondary_click(&mut h, egui::pos2(40.0, 40.0));
    let about = copy(&h.state().l10n, "w-about").as_str().to_owned();
    h.get_by_label(&about).click_accesskit();
    h.run();
    assert_eq!(h.state().text, "0");
    assert!(h.query_by_label(&about).is_none());
}

#[test]
fn context_menu_snapshot() {
    let mut h = harness(420.0, 320.0, 1.0, context_area);
    secondary_click(&mut h, egui::pos2(40.0, 40.0));
    finish(&mut h, "context_menu");
}

#[test]
fn a_context_menu_answers_the_row_pressed_and_closes_on_escape() {
    let mut h = harness(420.0, 320.0, 1.0, context_area);
    secondary_click(&mut h, egui::pos2(40.0, 40.0));
    let about = copy(&h.state().l10n, "w-about").as_str().to_owned();
    h.get_by_label(&about).click();
    h.run();
    assert_eq!(h.state().text, "0");
    assert!(
        h.query_by_label(&about).is_none(),
        "a pressed row closes the menu"
    );
    secondary_click(&mut h, egui::pos2(40.0, 40.0));
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.query_by_label(&about).is_none(), "Escape closes the menu");
}

/// A slide-sized area whose secondary click opens a menu of rows in two groups, the first row
/// with its icon, and a row that opens a submenu of one row; the row pressed (its id) is written
/// to the state's text. The doubled line and the one at the end are not drawn.
fn context_items_area(ui: &mut Ui, s: &mut State) {
    let (_, response) = ui.allocate_exact_size(vec2(400.0, 300.0), egui::Sense::click());
    let row = |l10n: &Localizer, id: &'static str, enabled: bool| ContextRow {
        text: copy(l10n, id),
        shortcut: None,
        enabled,
        reason: None,
    };
    let l10n = &s.l10n;
    let items = [
        ContextItem::Row {
            id: 1,
            row: ContextRow {
                shortcut: Some(copy(l10n, "w-key-settings")),
                ..row(l10n, "w-about", true)
            },
            icon: Some(Icon::Copy),
        },
        ContextItem::row(2, row(l10n, "w-export", false)),
        ContextItem::Separator,
        ContextItem::Separator,
        ContextItem::Submenu {
            row: row(l10n, "w-open", true),
            icon: None,
            items: vec![ContextItem::row(3, row(l10n, "w-open-other", true))],
        },
        ContextItem::Separator,
    ];
    if let Some(id) = context_menu_items(&s.look, &response, &items) {
        s.text = id.to_string();
    }
}

#[test]
fn context_menu_items_snapshot() {
    let mut h = harness(620.0, 320.0, 1.0, context_items_area);
    secondary_click(&mut h, egui::pos2(40.0, 40.0));
    let open = copy(&h.state().l10n, "w-open").as_str().to_owned();
    let at = h.get_by_label(&open).rect().center();
    h.hover_at(at);
    h.run();
    h.run();
    finish(&mut h, "context_menu_items");
}

/// A light menu drawn row by row, as an app's ribbon menu is, its submenu row opening
/// [`light_submenu`] beside it.
fn light_submenu_area(ui: &mut Ui, s: &mut State) {
    let (look, l10n) = (&s.look, &s.l10n);
    let mut pressed = None;
    Frame::new().fill(colors(ui).workspace).show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        menu_frame(MenuKind::Light, colors(ui)).show(ui, |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add(MenuItem::new(look, MenuKind::Light, copy(l10n, "w-about")));
                let opener =
                    ui.add(MenuItem::new(look, MenuKind::Light, copy(l10n, "w-open")).submenu());
                pressed = light_submenu(ui, &opener, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let other = ui.add(MenuItem::new(
                        look,
                        MenuKind::Light,
                        copy(l10n, "w-open-other"),
                    ));
                    ui.add(
                        MenuItem::new(look, MenuKind::Light, copy(l10n, "w-export")).enabled(false),
                    );
                    other.clicked()
                });
            });
        });
    });
    if pressed == Some(true) {
        s.text = "other".to_string();
    }
}

#[test]
fn light_submenu_snapshot() {
    let mut h = harness(620.0, 240.0, 1.0, light_submenu_area);
    let open = copy(&h.state().l10n, "w-open").as_str().to_owned();
    let at = h.get_by_label(&open).rect().center();
    h.hover_at(at);
    h.run();
    h.run();
    finish(&mut h, "light_submenu");
}

#[test]
fn a_light_submenu_opens_on_its_row_and_answers_its_rows() {
    let mut h = harness(620.0, 240.0, 1.0, light_submenu_area);
    let (open, other) = {
        let l10n = &h.state().l10n;
        (
            copy(l10n, "w-open").as_str().to_owned(),
            copy(l10n, "w-open-other").as_str().to_owned(),
        )
    };
    assert!(
        h.query_by_label(&other).is_none(),
        "the submenu waits for the pointer"
    );
    let at = h.get_by_label(&open).rect().center();
    h.hover_at(at);
    h.run();
    h.run();
    h.get_by_label(&other).click();
    h.run();
    assert_eq!(h.state().text, "other");
}

#[test]
fn a_context_menu_submenu_row_answers_its_id() {
    let mut h = harness(620.0, 320.0, 1.0, context_items_area);
    secondary_click(&mut h, egui::pos2(40.0, 40.0));
    let (open, other) = {
        let l10n = &h.state().l10n;
        (
            copy(l10n, "w-open").as_str().to_owned(),
            copy(l10n, "w-open-other").as_str().to_owned(),
        )
    };
    assert!(
        h.query_by_label(&other).is_none(),
        "the submenu waits for the pointer"
    );
    let at = h.get_by_label(&open).rect().center();
    h.hover_at(at);
    h.run();
    h.run();
    h.get_by_label(&other).click();
    h.run();
    assert_eq!(h.state().text, "3");
    assert!(
        h.query_by_label(&open).is_none(),
        "a pressed row closes the menu"
    );
}

#[test]
fn buttons_snapshot() {
    let mut h = harness(760.0, 96.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        Frame::new()
            .fill(colors(ui).panel)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                button_row(ui, |ui| {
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
    finish(&mut h, "buttons");
}

#[test]
fn focus_ring_snapshot() {
    let mut h = harness(420.0, 72.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        Frame::new()
            .fill(colors(ui).panel)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                button_row(ui, |ui| {
                    ui.add(Button::secondary(look, copy(l10n, "w-cancel")));
                    ui.add(Button::primary(look, copy(l10n, "w-export-button")));
                });
            });
        focus_ring(ui.ctx(), false);
    });
    // Tab gives the first button the focus, and the ring is drawn around it. egui's key is
    // written in full: `Key` here is the copy key of typecore-l10n.
    h.key_press(egui::Key::Tab);
    h.run();
    assert!(focus_shown(&h.ctx, false));
    finish(&mut h, "focus_ring");
}

#[test]
fn text_fields_snapshot() {
    let mut h = harness(1180.0, 72.0, 1.0, |ui, s| {
        let first = s.frames == 1;
        let (look, l10n) = (&s.look, &s.l10n);
        Frame::new()
            .fill(colors(ui).panel)
            .inner_margin(12)
            .show(ui, |ui| {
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
                            .id_salt("disabled")
                            .hint(copy(l10n, "w-find"))
                            .enabled(false),
                    );
                    // The password field of 「열기 암호」 with a password typed.
                    let mut secret = String::from("tika2026");
                    ui.add(
                        TextField::new(look, &mut secret, copy(l10n, "w-password"), 240.0).masked(),
                    );
                });
            });
    });
    finish(&mut h, "text_fields");
}

/// A field of several lines, as the description of 「대체 텍스트」 draws it (mockup stAltPane's
/// .st-field): three lines, words wrapped, empty with its hint and with words in it.
#[test]
fn multiline_text_field_snapshot() {
    let mut h = harness(540.0, 104.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        Frame::new()
            .fill(colors(ui).panel)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.0;
                    let mut empty = String::new();
                    ui.add(
                        TextField::new(look, &mut empty, copy(l10n, "w-find"), 240.0)
                            .id_salt("empty")
                            .hint(copy(l10n, "w-find"))
                            .multiline(3),
                    );
                    let mut words =
                        String::from("3분기 매출이 신규 계약 34건에 힘입어 늘었다는 요약");
                    ui.add(
                        TextField::new(look, &mut words, copy(l10n, "w-pdf-file-name"), 240.0)
                            .multiline(3),
                    );
                });
            });
    });
    finish(&mut h, "text_fields_multiline");
}

/// A masked field draws, copies and publishes no character of what was typed: a screen reader
/// reads it as a password field holding bullets.
#[test]
fn a_masked_field_publishes_no_character_typed() {
    let mut h = harness(600.0, 72.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        ui.add(TextField::new(look, &mut s.text, copy(l10n, "w-password"), 240.0).masked());
    });
    let name = copy(&h.state().l10n, "w-password").to_string();
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::PasswordInput, &name)
        .focus();
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::PasswordInput, &name)
        .type_text("tika");
    h.run();
    assert_eq!(h.state().text, "tika");
    let field = h.get_by_role_and_label(egui::accesskit::Role::PasswordInput, &name);
    let published = field.value().unwrap_or_default();
    assert!(
        !published.contains("tika"),
        "the field publishes {published:?}"
    );
    assert_eq!(published.chars().count(), 4, "one bullet per character");
    let drawn = format!("{:?}", h.output().shapes);
    assert!(!drawn.contains("tika"), "the typed password was drawn");
}

/// A screen reader sets a text field's whole value without giving it the keyboard first
/// (AccessKit `SetValue`, the macOS AXValue), and the field takes it.
#[test]
fn a_text_field_takes_the_value_a_screen_reader_sets() {
    let mut h = harness(600.0, 72.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        ui.add(TextField::new(
            look,
            &mut s.text,
            copy(l10n, "w-pdf-file-name"),
            240.0,
        ));
    });
    let name = copy(&h.state().l10n, "w-pdf-file-name").to_string();
    h.run();
    assert!(h.ctx.memory(|m| m.focused()).is_none());
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, &name)
        .set_text_value_accesskit("report.pdf");
    h.run();
    assert_eq!(h.state().text, "report.pdf");
    assert_eq!(
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, &name)
            .value()
            .as_deref(),
        Some("report.pdf")
    );
}

#[test]
fn checkboxes_snapshot() {
    let mut h = harness(700.0, 160.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        let [a, b, c, d] = &mut s.checks;
        Frame::new()
            .fill(colors(ui).panel)
            .inner_margin(12)
            .show(ui, |ui| {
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
    finish(&mut h, "checkboxes");
}

/// Six colours the swatch and picker snapshots offer: red, blue, green, amber, black, white.
const SAMPLE_COLORS: [Color32; 6] = [
    Color32::from_rgb(0xD1, 0x34, 0x38),
    Color32::from_rgb(0x00, 0x63, 0xB1),
    Color32::from_rgb(0x10, 0x7C, 0x10),
    Color32::from_rgb(0xFF, 0xB9, 0x00),
    Color32::from_rgb(0x00, 0x00, 0x00),
    Color32::from_rgb(0xFF, 0xFF, 0xFF),
];

/// Six colours with the first chosen, and a row of labels in an area that scrolls across.
#[test]
fn swatches_snapshot() {
    let mut h = harness(700.0, 120.0, 1.0, |ui, s| {
        let l10n = &s.l10n;
        Frame::new()
            .fill(colors(ui).panel)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                let swatches: Vec<_> = SAMPLE_COLORS
                    .iter()
                    .map(|c| (*c, copy(l10n, "w-notes-pane")))
                    .collect();
                Swatches::new(&swatches, Some(0)).show(ui);
                // A row the scroll area holds whole in every language: the area itself is what
                // is drawn, not a row cut at its edge.
                ui.allocate_ui(egui::vec2(660.0, 40.0), |ui| {
                    scrolled_across(ui, "across", |ui| {
                        ui.horizontal(|ui| {
                            for _ in 0..2 {
                                ui.add(Label::new(copy(l10n, "w-notes-pane")));
                            }
                        });
                    });
                });
            });
    });
    finish(&mut h, "swatches");
}

/// The colour picker as 「다른 채우기 색...」 opens it, at a theme colour, with three recent
/// colours.
#[test]
fn color_picker_snapshot() {
    let mut h = harness(440.0, 470.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        let recent: Vec<_> = SAMPLE_COLORS
            .iter()
            .take(3)
            .map(|c| (*c, copy(l10n, "w-notes-pane")))
            .collect();
        ColorPicker::new(look, l10n, &mut s.picker, copy(l10n, "w-notes-pane"))
            .recent(&recent)
            .show(ui.ctx(), Pos2::new(12.0, 12.0));
    });
    finish(&mut h, "color_picker");
}

#[test]
fn settings_rows_snapshot() {
    let mut h = harness(1000.0, 170.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        let [on, ..] = &mut s.checks;
        Frame::new()
            .fill(colors(ui).panel)
            .inner_margin(12)
            .show(ui, |ui| {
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
    finish(&mut h, "settings_rows");
}

/// A group of settings under its title, bold, and a group with none: the title stands over the
/// first row's line, and a group keeps its space from the next.
#[test]
fn setting_groups_snapshot() {
    let mut h = harness(1000.0, 230.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        let [on, ..] = &mut s.checks;
        Frame::new()
            .fill(colors(ui).panel)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                ui.spacing_mut().item_spacing.y = 0.0;
                SettingGroup::titled(copy(l10n, "w-language-group")).show(ui, |ui| {
                    SettingRow::new(copy(l10n, "w-language-row"))
                        .description(copy(l10n, "w-language-description"))
                        .show(ui, |ui| {
                            ui.add(Button::secondary(look, copy(l10n, "w-system-language")))
                        });
                });
                SettingGroup::untitled().show(ui, |ui| {
                    SettingRow::new(copy(l10n, "w-notes-pane")).checkbox(ui, look, on);
                });
            });
    });
    finish(&mut h, "setting_groups");
}

/// The personal settings group: its one checkbox 「어둡게 모드 끄기」 unchecked while the screens
/// follow the system, checked once they are drawn light.
#[test]
fn appearance_group_snapshot() {
    let mut h = harness(1000.0, 230.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        Frame::new()
            .fill(colors(ui).panel)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                ui.spacing_mut().item_spacing.y = 0.0;
                AppearanceGroup::new(
                    look,
                    l10n,
                    Appearance::System,
                    Key::message("w-dark-mode-off-description"),
                )
                .show(ui);
                AppearanceGroup::new(
                    look,
                    l10n,
                    Appearance::Light,
                    Key::message("w-dark-mode-off-description"),
                )
                .show(ui);
            });
    });
    finish(&mut h, "appearance_group");
}

/// The keyboard sheet's cards side by side, a long list of keys wrapping in its cap, a row of
/// a command the viewer does not carry drawn faint, and a cap alone.
#[test]
fn key_cards_snapshot() {
    let mut h = harness(900.0, 200.0, 1.0, |ui, s| {
        let l10n = &s.l10n;
        Frame::new()
            .fill(colors(ui).panel)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                key_columns(ui, 3, |columns| {
                    key_card(
                        &mut columns[0],
                        &copy(l10n, "w-keys-group-presentation"),
                        |ui| {
                            ui.add(KeyRow::new(
                                copy(l10n, "w-keys-open"),
                                copy(l10n, "w-keys-open-keys"),
                            ));
                            ui.add(KeyRow::new(
                                copy(l10n, "w-keys-export"),
                                copy(l10n, "w-keys-export-keys"),
                            ));
                        },
                    );
                    key_card(&mut columns[1], &copy(l10n, "w-keys-group-show"), |ui| {
                        ui.add(KeyRow::new(
                            copy(l10n, "w-keys-next"),
                            copy(l10n, "w-keys-next-keys"),
                        ));
                        ui.add(
                            KeyRow::new(copy(l10n, "w-keys-pen"), copy(l10n, "w-keys-pen-keys"))
                                .enabled(false),
                        );
                    });
                    columns[2].add(KeyCap::new(copy(l10n, "w-keys-open-keys")));
                });
            });
    });
    finish(&mut h, "key_cards");
}

/// The SlideGlance logo, as the viewer embeds it.
const LOGO: &str = include_str!("../assets/slideglance-icon.svg");

#[test]
fn side_menu_snapshot() {
    let mut h = harness(720.0, 330.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        let mut layout = WindowLayout::new(ui, "side menu");
        let entries = vec![
            SideMenuEntry::Row(1, Icon::Settings, copy(l10n, "w-section-general")),
            SideMenuEntry::Row(2, Icon::ArrowExport, copy(l10n, "w-section-pdf")),
            SideMenuEntry::Separator,
            SideMenuEntry::Row(3, Icon::Info, copy(l10n, "w-section-about")),
        ];
        let menu = SideMenu::new(look, copy(l10n, "w-back"), entries).chosen(1);
        let _: Option<SideMenuAnswer<i32>> =
            layout.pane(Edge::Left, 200.0, Surface::Menu, |ui| menu.show(ui));
        layout.body(Surface::Panel, |_| {});
    });
    finish(&mut h, "side_menu");
}

/// The menu answers the row pressed and the back row.
#[test]
fn the_side_menu_answers_the_row_pressed_and_the_back_row() {
    let answers = Rc::new(Cell::new(None));
    let seen = Rc::clone(&answers);
    let mut h = harness(320.0, 330.0, 1.0, move |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        let entries = vec![
            SideMenuEntry::Row(1, Icon::Settings, copy(l10n, "w-section-general")),
            SideMenuEntry::Row(2, Icon::ArrowExport, copy(l10n, "w-section-pdf")),
        ];
        let menu = SideMenu::new(look, copy(l10n, "w-back"), entries).chosen(1);
        if let Some(answer) = menu.show(ui) {
            seen.set(Some(answer));
        }
    });
    h.get_by_label("PDF 내보내기").click();
    h.run();
    assert_eq!(answers.take(), Some(SideMenuAnswer::Chosen(2)));
    h.get_by_label("돌아가기").click();
    h.run();
    assert_eq!(answers.take(), Some(SideMenuAnswer::Back));
}

/// The menu's rows, the back row with them, stand in a named tab list that covers them.
#[test]
fn the_side_menu_holds_its_rows_in_a_named_tab_list_that_covers_them() {
    use egui_kittest::kittest::NodeT;
    let h = harness(320.0, 330.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        let entries = vec![
            SideMenuEntry::Row(1, Icon::Settings, copy(l10n, "w-section-general")),
            SideMenuEntry::Separator,
            SideMenuEntry::Row(3, Icon::Info, copy(l10n, "w-section-about")),
        ];
        let _: Option<SideMenuAnswer<i32>> = SideMenu::new(look, copy(l10n, "w-back"), entries)
            .name(copy(l10n, "w-sections"))
            .chosen(1)
            .show(ui);
    });
    let list = h.get_by_role_and_label(Role::TabList, "설정 절");
    let rows: Vec<_> = list.query_all_by_role(Role::Tab).collect();
    assert_eq!(rows.len(), 3, "the back row and the two rows");
    for row in rows {
        assert!(
            list.rect().contains_rect(row.rect()),
            "the list covers {:?}",
            row.accesskit_node().label()
        );
    }
    assert_eq!(
        h.query_all_by_role(Role::Tab).count(),
        3,
        "no row outside the list"
    );
}

#[test]
fn dropdown_snapshot() {
    let mut h = harness(420.0, 200.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        Frame::new()
            .fill(colors(ui).panel)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                let options = vec![
                    (None, copy(l10n, "w-system-language")),
                    (Some(Language::Korean), l10n.language_name(Language::Korean)),
                    (
                        Some(Language::English),
                        l10n.language_name(Language::English),
                    ),
                ];
                let _ =
                    Dropdown::new(look, copy(l10n, "w-language-row"), options, 0, 280.0).show(ui);
            });
    });
    h.get_by_role(egui::Role::ComboBox).click();
    h.run();
    finish(&mut h, "dropdown");
}

/// A dropdown whose options stand in named groups: each group's name over its first option.
#[test]
fn dropdown_headings_snapshot() {
    let mut h = harness(420.0, 260.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        Frame::new()
            .fill(colors(ui).panel)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                let options = vec![
                    (Some(Language::Korean), l10n.language_name(Language::Korean)),
                    (
                        Some(Language::English),
                        l10n.language_name(Language::English),
                    ),
                    (None, copy(l10n, "w-system-language")),
                ];
                let _ = Dropdown::new(look, copy(l10n, "w-language-row"), options, 0, 280.0)
                    .headings(vec![
                        (0, copy(l10n, "w-language-row")),
                        (2, copy(l10n, "w-system-language")),
                    ])
                    .show(ui);
            });
    });
    h.get_by_role(egui::Role::ComboBox).click();
    h.run();
    finish(&mut h, "dropdown_headings");
}

/// The phone's drawer along the window's left over its whole height and its sheet along the
/// bottom, each over its backdrop (viewer.md 「휴대폰 등급」).
#[test]
fn drawer_snapshot() {
    let mut h = harness(734.0, 322.0, 1.0, |ui, s| {
        let ctx = ui.ctx().clone();
        Form::of(InputKind::Touch, 734.0, vec2(734.0, 322.0)).store(&ctx);
        // The window's content stands right of the drawer, under the backdrop.
        ui.horizontal(|ui| {
            ui.add_space(280.0);
            ui.add(Label::new(copy(&s.l10n, "w-variants")));
        });
        Drawer::new(Id::unique("drawer")).show(&ctx, |ui| {
            ui.add(Label::new(copy(&s.l10n, "w-variants-note")).wrap());
        });
    });
    h.run();
    finish(&mut h, "drawer");
}

#[test]
fn sheet_snapshot() {
    let mut h = harness(734.0, 322.0, 1.0, |ui, s| {
        let ctx = ui.ctx().clone();
        Form::of(InputKind::Touch, 734.0, vec2(734.0, 322.0)).store(&ctx);
        ui.add(Label::new(copy(&s.l10n, "w-variants")));
        Sheet::new(Id::unique("sheet"), 180.0).show(&ctx, |ui| {
            ui.add(Label::new(copy(&s.l10n, "w-variants-note")).wrap());
        });
    });
    h.run();
    finish(&mut h, "sheet");
}

/// What the variant bar test reads back: the axis and the option picked.
type Picked = Rc<Cell<Option<(usize, Option<u8>)>>>;

/// The variant bar draws its name, one box per axis showing 「<axis>: <option>」 and its note,
/// and answers the axis and the option picked in a box's list (viewer.md 「문서 변형」).
fn variant_bar_harness(answers: Picked) -> Harness<'static, State> {
    harness(900.0, 160.0, 1.0, move |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        let axis = |name, shown, options: Vec<(Option<u8>, ScreenText)>| VariantAxis {
            name: copy(l10n, name),
            shown: copy(l10n, shown),
            options,
            chosen: 0,
        };
        let axes = vec![
            axis(
                "w-variants-size",
                "w-variants-size-shown",
                vec![(None, copy(l10n, "w-variants-default"))],
            ),
            axis(
                "w-variants-language",
                "w-variants-language-shown",
                vec![
                    (None, copy(l10n, "w-variants-default")),
                    (Some(1), copy(l10n, "w-english")),
                ],
            ),
        ];
        let mut layout = WindowLayout::new(ui, "variants");
        let bar = VariantBar::new(
            look,
            copy(l10n, "w-variants"),
            axes,
            copy(l10n, "w-variants-note"),
        );
        if let Some(picked) = layout.variant_bar(bar) {
            answers.set(Some(picked));
        }
        layout.body(Surface::Workspace, |_| {});
    })
}

#[test]
fn variant_bar_snapshot() {
    let mut h = variant_bar_harness(Rc::default());
    h.get_all_by_role(egui::Role::ComboBox)
        .nth(1)
        .unwrap()
        .click();
    h.run();
    finish_allowing_ellipsis(&mut h, "variant_bar", &["w-variants-note"], &[]);
}

#[test]
fn a_variant_bar_answers_the_axis_and_the_option_picked() {
    let answers = Rc::new(Cell::new(None));
    let mut h = variant_bar_harness(Rc::clone(&answers));
    h.get_all_by_role(egui::Role::ComboBox)
        .nth(1)
        .unwrap()
        .click();
    h.run();
    h.get_by_label("English").click();
    h.run();
    assert_eq!(answers.take(), Some((1, Some(1))));
}

/// A dropdown answers the value of the name pressed in its list and shows the one chosen.
#[test]
fn a_dropdown_answers_the_value_pressed() {
    let answers = Rc::new(Cell::new(None));
    let seen = Rc::clone(&answers);
    let mut h = harness(420.0, 200.0, 1.0, move |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        let options = vec![
            (None, copy(l10n, "w-system-language")),
            (
                Some(Language::English),
                l10n.language_name(Language::English),
            ),
        ];
        if let Some(picked) =
            Dropdown::new(look, copy(l10n, "w-language-row"), options, 0, 280.0).show(ui)
        {
            seen.set(Some(picked));
        }
    });
    h.get_by_role(egui::Role::ComboBox).click();
    h.run();
    h.get_by_label("English").click();
    h.run();
    assert_eq!(answers.take(), Some(Some(Language::English)));
}

/// A dropdown's group headings stand in its list as headings for a screen reader and choose
/// nothing; the options under them answer as before.
#[test]
fn a_dropdown_heading_names_its_group_and_chooses_nothing() {
    use egui_kittest::kittest::NodeT;
    let answers = Rc::new(Cell::new(None));
    let seen = Rc::clone(&answers);
    let mut h = harness(420.0, 260.0, 1.0, move |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        let options = vec![
            (0, l10n.language_name(Language::English)),
            (1, l10n.language_name(Language::Korean)),
        ];
        if let Some(picked) = Dropdown::new(look, copy(l10n, "w-language-row"), options, 0, 280.0)
            .headings(vec![(1, copy(l10n, "w-system-language"))])
            .show(ui)
        {
            seen.set(Some(picked));
        }
    });
    h.get_by_role(egui::Role::ComboBox).click();
    h.run();
    let heading = h.get_by_role(egui::Role::Heading);
    assert_eq!(
        heading.accesskit_node().label().as_deref(),
        Some("시스템 언어 사용(한국어)")
    );
    heading.click();
    h.run();
    assert_eq!(answers.take(), None, "a heading chooses nothing");
    h.get_by_label("한국어").click();
    h.run();
    assert_eq!(answers.take(), Some(1));
}

/// A dropdown that cannot be used says so to a screen reader, as it draws itself dimmed.
#[test]
fn a_disabled_dropdown_is_disabled_to_a_screen_reader() {
    use egui_kittest::kittest::NodeT;
    for enabled in [true, false] {
        let h = harness(420.0, 200.0, 1.0, move |ui, s| {
            let (look, l10n) = (&s.look, &s.l10n);
            let options = vec![(0, copy(l10n, "w-system-language"))];
            let _ = Dropdown::new(look, copy(l10n, "w-language-row"), options, 0, 280.0)
                .enabled(enabled)
                .show(ui);
        });
        let node = h.get_by_role(egui::Role::ComboBox);
        assert_eq!(node.accesskit_node().is_disabled(), !enabled);
    }
}

/// A dropdown with none of its options chosen shows its text, a screen reader hears that text
/// and not the first option, and its list marks no name.
#[test]
fn a_dropdown_with_none_chosen_names_what_it_shows() {
    use egui_kittest::kittest::NodeT;
    let mut h = harness(420.0, 240.0, 1.0, move |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        let options = vec![
            (0, copy(l10n, "w-system-language")),
            (1, l10n.language_name(Language::English)),
        ];
        let _ = Dropdown::new(look, copy(l10n, "w-language-row"), options, 0, 280.0)
            .unchosen(l10n.language_name(Language::Korean))
            .show(ui);
    });
    let korean = h
        .get_by_role(egui::Role::ComboBox)
        .accesskit_node()
        .label()
        .unwrap_or_default();
    assert!(korean.ends_with(": 한국어"), "{korean}");
    h.get_by_role(egui::Role::ComboBox).click();
    h.run();
    let checked = h
        .query_all_by(|n| n.toggled() == Some(egui::accesskit::Toggled::True))
        .count();
    assert_eq!(checked, 0, "no name is marked");
}

/// A text a frame draws: what it says, where it starts, its font family and its width.
#[derive(Debug)]
struct PlacedText {
    text: String,
    at: Pos2,
    family: FontFamily,
    width: f32,
}

/// The texts and the icons (meshes) a frame draws, in the order drawn.
fn texts_and_icons(output: &FullOutput) -> (Vec<PlacedText>, Vec<Rect>) {
    fn walk(shape: &Shape, texts: &mut Vec<PlacedText>, icons: &mut Vec<Rect>) {
        match shape {
            Shape::Text(t) => {
                let family = t
                    .galley
                    .job
                    .sections
                    .first()
                    .map(|s| s.format.font_id.family.clone())
                    .unwrap_or(FontFamily::Proportional);
                texts.push(PlacedText {
                    text: t.galley.text().to_string(),
                    at: t.pos,
                    family,
                    width: t.galley.size().x,
                });
            }
            Shape::Mesh(m) => icons.push(m.calc_bounds()),
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, texts, icons)),
            _ => {}
        }
    }
    let (mut texts, mut icons) = (Vec::new(), Vec::new());
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut texts, &mut icons);
    }
    (texts, icons)
}

/// A dropdown's open list writes the chosen name in bold with a check mark before it, leaves the
/// check mark's place blank before the others so the names line up, and its box is as wide as
/// its value needs when it is asked for less.
#[test]
fn the_chosen_row_of_a_dropdown_is_bold_with_a_check_and_the_rows_line_up() {
    use typecore_look::fonts::bold;
    use typecore_look::tokens::dropdown::{GAP, PADDING};
    let options = |l10n: &Localizer| -> Vec<(usize, ScreenText)> {
        vec![
            (0, copy(l10n, "w-system-language")),
            (1, l10n.language_name(Language::Korean)),
            (2, l10n.language_name(Language::English)),
        ]
    };
    let names: Vec<String> = options(&common::localizer(language()))
        .iter()
        .map(|(_, name)| name.as_str().to_owned())
        .collect();
    let mut h = harness(420.0, 240.0, 1.0, move |ui, s| {
        let _ = Dropdown::new(
            &s.look,
            copy(&s.l10n, "w-language-row"),
            options(&s.l10n),
            1,
            20.0,
        )
        .show(ui);
    });
    let boxed = h.get_by_role(Role::ComboBox).rect();
    h.get_by_role(Role::ComboBox).click();
    h.run();
    let (texts, icons) = texts_and_icons(h.output());
    let rows: Vec<_> = names
        .iter()
        .map(|name| {
            texts
                .iter()
                .rev()
                .find(|t| &t.text == name)
                .unwrap_or_else(|| panic!("the list names {name}: {texts:?}"))
        })
        .collect();
    let chosen = rows[1];
    assert_eq!(chosen.family, bold(), "the chosen name is bold");
    assert!(
        rows[0].family != bold() && rows[2].family != bold(),
        "the others are not"
    );
    assert!(
        rows.iter().all(|r| (r.at.x - chosen.at.x).abs() < 0.5),
        "the names line up: {rows:?}"
    );
    let before: Vec<_> = icons
        .iter()
        .filter(|r| r.max.x <= chosen.at.x + 0.5 && r.min.y > boxed.max.y)
        .collect();
    assert_eq!(
        before.len(),
        1,
        "one check mark stands before a name: {before:?}"
    );
    assert!(
        before[0].center().y > chosen.at.y - 2.0 && before[0].center().y < chosen.at.y + 20.0,
        "it stands before the chosen name: {before:?} {chosen:?}"
    );
    let value = texts
        .iter()
        .find(|t| t.text == names[1] && t.at.y < boxed.max.y)
        .expect("the box shows its value");
    assert!(
        boxed.width() + 0.5 >= value.width + 2.0 * PADDING + GAP + 12.0,
        "the box is as wide as its value needs, not the 20 it was asked: {boxed:?}"
    );
}

/// A screen reader drives a dropdown as a pointer does: its press opens the list and a press
/// on a name picks it and closes the list, on the frame after each; Expand and Collapse open
/// and close the list, and the box says whether it is open.
#[test]
fn a_dropdown_answers_a_screen_readers_press_expand_and_collapse() {
    use egui::accesskit::{Action, ActionRequest};
    use egui_kittest::kittest::NodeT;

    let answers = Rc::new(Cell::new(None));
    let seen = Rc::clone(&answers);
    let mut h = harness(420.0, 200.0, 1.0, move |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        let options = vec![
            (None, copy(l10n, "w-system-language")),
            (
                Some(Language::English),
                l10n.language_name(Language::English),
            ),
        ];
        if let Some(picked) =
            Dropdown::new(look, copy(l10n, "w-language-row"), options, 0, 280.0).show(ui)
        {
            seen.set(Some(picked));
        }
    });
    let expanded = |h: &Harness<'static, State>| {
        h.get_by_role(egui::Role::ComboBox)
            .accesskit_node()
            .data()
            .is_expanded()
    };
    let listed = |h: &Harness<'static, State>| h.query_by_label("English").is_some();
    h.run();
    assert_eq!(expanded(&h), Some(false));
    h.get_by_role(egui::Role::ComboBox).click_accesskit();
    h.step();
    assert_eq!(
        expanded(&h),
        Some(true),
        "the press opened the list on the next frame"
    );
    // A list is laid out unseen on its first frame, as egui does every area it opens.
    h.step();
    assert!(listed(&h));
    h.get_by_label("English").click_accesskit();
    h.step();
    assert_eq!(answers.take(), Some(Some(Language::English)));
    h.run();
    assert!(!listed(&h), "the pick closed the list");

    let request = |h: &Harness<'static, State>, action| {
        let (node, tree) = h
            .get_by_role(egui::Role::ComboBox)
            .accesskit_node()
            .locate();
        egui::Event::AccessKitActionRequest(ActionRequest {
            action,
            target_tree: tree,
            target_node: node,
            data: None,
        })
    };
    let expand = request(&h, Action::Expand);
    h.event(expand);
    h.run();
    assert!(listed(&h));
    assert_eq!(expanded(&h), Some(true));
    let collapse = request(&h, Action::Collapse);
    h.event(collapse);
    h.run();
    assert!(!listed(&h));
    assert_eq!(expanded(&h), Some(false));
}

/// A screen reader's press on a checkbox row toggles it on the frame after the press.
#[test]
fn a_checkbox_row_takes_a_screen_readers_press_on_the_next_frame() {
    let mut h = harness(600.0, 80.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        let [on, ..] = &mut s.checks;
        SettingRow::new(copy(l10n, "w-pdf-hidden-setting")).checkbox(ui, look, on);
    });
    h.run();
    let before = h.state().checks[0];
    h.get_by_role(egui::Role::CheckBox).click_accesskit();
    h.step();
    assert_eq!(h.state().checks[0], !before);
}

#[test]
fn settings_checkbox_rows_snapshot() {
    let mut h = harness(900.0, 140.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        let [on, off, ..] = &mut s.checks;
        Frame::new()
            .fill(colors(ui).panel)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                ui.spacing_mut().item_spacing.y = 0.0;
                SettingRow::new(copy(l10n, "w-pdf-hidden-setting"))
                    .description(copy(l10n, "w-pdf-hidden-description"))
                    .checkbox(ui, look, on);
                SettingRow::new(copy(l10n, "w-notes-pane")).checkbox(ui, look, off);
            });
    });
    finish(&mut h, "settings_checkbox_rows");
}

#[test]
fn logo_snapshot() {
    let mut h = harness(300.0, 150.0, 1.0, |ui, s| {
        let l10n = &s.l10n;
        Frame::new()
            .fill(colors(ui).panel)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                ui.add(Logo::new(LOGO, copy(l10n, "w-logo-name"), 112.0));
            });
    });
    finish(&mut h, "logo");
}

/// The logo draws its gradients: its pixels hold the warm colours of the three slabs and the
/// pale tile behind them, and the same SVG gives the same pixels every time.
#[test]
fn the_logo_draws_its_gradients_the_same_every_time() {
    let first = rasterize_logo(LOGO, 112).unwrap();
    assert_eq!(first, rasterize_logo(LOGO, 112).unwrap());
    let pixel = |x: usize, y: usize| {
        let at = (y * 112 + x) * 4;
        [first[at], first[at + 1], first[at + 2], first[at + 3]]
    };
    // The tile's corner is outside its rounded square; its middle is the pale gradient.
    assert_eq!(pixel(0, 0)[3], 0);
    let tile = pixel(6, 56);
    assert!(tile[3] == 255 && tile[0] > 230 && tile[1] > 230);
    // Some pixel of the slabs is orange or magenta: red high, blue well below it.
    let warm = (0..112 * 112).any(|i| {
        let [r, g, b, a] = pixel(i % 112, i / 112);
        a == 255 && r > 200 && u16::from(b) + 60 < u16::from(r) && u16::from(g) + 40 < u16::from(r)
    });
    assert!(warm, "no warm pixel in the logo");
}

/// A logo that holds more than filled paths is refused, not drawn without the rest.
#[test]
fn a_logo_with_a_stroke_is_refused() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M0 0 L10 10" stroke="#000"/></svg>"##;
    assert!(rasterize_logo(svg, 10).is_err());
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
                kind: if location.ends_with(".pptx") {
                    RecentKind::Pptx
                } else {
                    RecentKind::Folder
                },
                name: (*name).to_string(),
                location: (*location).to_string(),
                modified: Some(copy(&s.l10n, modified)),
            })
            .collect();
        StartPage::new(&s.look, &s.l10n, &recent, &start_texts(&s.l10n)).show(ui);
    });
    finish(&mut h, "start_page");
}

/// A fold's header is a button whose expanded state is its body's: closed at first unless told
/// otherwise, open after a press, with no toggled state of a check button.
#[test]
fn a_fold_header_says_whether_its_body_is_expanded() {
    let mut h = harness(800.0, 400.0, 1.0, move |ui, s| {
        FoldSection::new(
            &s.look,
            ui.scope_id().with("fold"),
            copy(&s.l10n, "w-fold-section"),
        )
        .show(ui, |ui| {
            ui.add(Label::new(copy(&s.l10n, "w-find-hit")));
        });
    });
    h.run();
    let l10n = common::localizer(language());
    let title = copy(&l10n, "w-fold-section");
    let header = |h: &Harness<'_, _>| {
        let node = h.get_by_role_and_label(Role::Button, title.as_str());
        let node = node.accesskit_node();
        (node.data().is_expanded(), node.toggled())
    };
    assert_eq!(header(&h), (Some(false), None), "closed at first");
    h.get_by_role_and_label(Role::Button, title.as_str())
        .click();
    h.run();
    assert_eq!(header(&h), (Some(true), None), "open after a press");
}

/// An app's 「홈」 page: its own title, the new presentation button before 「찾아보기…」 with
/// 「찾아보기…」 standing as a secondary button, and the button answering [`StartAction::New`].
#[test]
fn a_home_page_puts_its_new_presentation_button_before_browse() {
    use Rc;

    // Any two texts of the look stand for the app's: the title and the new button's name.
    let l10n = common::localizer(language());
    let title = l10n.text(keys::LOOK_TOOLBAR_MORE);
    let new = copy(&l10n, "w-open-in-new-window");
    let browse = l10n.text(keys::LOOK_START_BROWSE);
    let chosen: Rc<Cell<Option<StartAction>>> = Rc::new(Cell::new(None));
    let seen = Rc::clone(&chosen);
    let mut h = harness(1600.0, 900.0, 1.0, move |ui, s| {
        let texts = start_texts(&s.l10n);
        let page = StartPage::new(&s.look, &s.l10n, &[], &texts)
            .title(s.l10n.text(keys::LOOK_TOOLBAR_MORE))
            .new_row(copy(&s.l10n, "w-open-in-new-window"));
        if let Some(action) = page.show(ui) {
            seen.set(Some(action));
        }
    });
    h.run();
    assert!(
        h.query_by_label(title.as_str()).is_some(),
        "the page's own title"
    );
    let new_rect = h.get_by_label(new.as_str()).rect();
    let open = h.get_by_label(browse.as_str()).rect();
    assert!(
        new_rect.right() < open.left(),
        "the new button stands before 「찾아보기…」"
    );
    assert!(
        (new_rect.center().y - open.center().y).abs() < 0.5,
        "on one line"
    );
    h.get_by_label(new.as_str()).click();
    h.run();
    assert_eq!(chosen.take(), Some(StartAction::New));
}

/// A secondary click on a recent row opens its shortcut menu of one item; choosing the item
/// answers with the row's entry, and a plain press still opens the entry. Without a row menu a
/// secondary click opens nothing.
#[test]
fn a_recent_row_opens_its_shortcut_menu() {
    use Rc;

    let chosen: Rc<Cell<Option<StartAction>>> = Rc::new(Cell::new(None));
    let menu = Rc::new(Cell::new(true));
    let (seen, with_menu) = (Rc::clone(&chosen), Rc::clone(&menu));
    let mut h = harness(1600.0, 900.0, 1.0, move |ui, s| {
        let recent = [
            ("분기 보고", "~/Decks/quarterly"),
            ("제품 소개", "~/Decks/product"),
        ]
        .map(|(name, location)| RecentEntry {
            kind: RecentKind::Folder,
            name: name.to_string(),
            location: location.to_string(),
            modified: None,
        });
        let texts = start_texts(&s.l10n);
        let mut page = StartPage::new(&s.look, &s.l10n, &recent, &texts);
        if with_menu.get() {
            page = page.row_menu(copy(&s.l10n, "w-open-in-new-window"));
        }
        if let Some(action) = page.show(ui) {
            seen.set(Some(action));
        }
    });
    h.get_by_label("제품 소개").click_secondary();
    h.run();
    finish(&mut h, "start_page_row_menu");
    h.get_by_label(copy(&common::localizer(language()), "w-open-in-new-window").as_str())
        .click();
    h.run();
    assert_eq!(chosen.take(), Some(StartAction::RowMenu(1)));
    h.get_by_label("분기 보고").click();
    h.run();
    assert_eq!(chosen.take(), Some(StartAction::Open(0)));
    menu.set(false);
    h.run();
    h.get_by_label("분기 보고").click_secondary();
    h.run();
    assert!(
        h.query_by_label(copy(&common::localizer(language()), "w-open-in-new-window").as_str())
            .is_none()
    );
}

#[test]
fn start_page_in_english_snapshot() {
    let mut h = harness(1600.0, 500.0, 1.0, move |ui, s| {
        s.l10n.set_language(Language::English);
        let recent = [RecentEntry {
            kind: RecentKind::Folder,
            name: "Quarterly report".to_string(),
            location: "~/Decks/quarterly".to_string(),
            modified: Some(copy(&s.l10n, "w-today")),
        }];
        StartPage::new(&s.look, &s.l10n, &recent, &start_texts(&s.l10n)).show(ui);
    });
    finish(&mut h, "start_page_en");
}

/// The start page in an 800 x 600 window: the drop hint under 「찾아보기…」 when it does not fit
/// beside it, and the recent list's name and location giving way to the date.
#[test]
fn start_page_in_a_small_window_snapshot() {
    let mut h = harness(800.0, 600.0, 1.0, move |ui, s| {
        let recent = [
            RecentEntry {
                kind: RecentKind::Folder,
                name: "분기 보고".to_string(),
                location: "~/Decks/quarterly".to_string(),
                modified: Some(copy(&s.l10n, "w-today")),
            },
            RecentEntry {
                kind: RecentKind::Pptx,
                name: "2026 사업계획".to_string(),
                location: "~/Downloads/plans/2026/plan-2026-final-v3.pptx".to_string(),
                modified: Some(copy(&s.l10n, "w-october-14")),
            },
        ];
        StartPage::new(&s.look, &s.l10n, &recent, &start_texts(&s.l10n)).show(ui);
    });
    finish_allowing_ellipsis(
        &mut h,
        "start_page_small",
        &[],
        &["~/Downloads/plans/2026/plan-2026-final-v3.pptx"],
    );
}

/// A hint the app gives stands beside 「찾아보기…」 in place of the drop hint; without one the
/// page says the drop hint.
#[test]
fn the_start_page_says_the_hint_the_app_gives() {
    let given = Rc::new(Cell::new(true));
    let with_hint = Rc::clone(&given);
    let mut h = harness(1600.0, 500.0, 1.0, move |ui, s| {
        let texts = start_texts(&s.l10n);
        let mut page = StartPage::new(&s.look, &s.l10n, &[], &texts);
        if with_hint.get() {
            page = page.hint(copy(&s.l10n, "w-find"));
        }
        page.show(ui);
    });
    h.run();
    let (hint, drop) = {
        let s = h.state();
        (
            copy(&s.l10n, "w-find").as_str().to_owned(),
            copy(&s.l10n, "w-start-drop").as_str().to_owned(),
        )
    };
    assert!(h.query_by_label(&hint).is_some());
    assert!(h.query_by_label(&drop).is_none());
    given.set(false);
    h.run();
    assert!(h.query_by_label(&hint).is_none());
    assert!(h.query_by_label(&drop).is_some());
}

/// The start page with no recent presentation (「뷰어 · 최근 목록 없음」), under the one message
/// bar drawn in the page's flow, which pushes the page down (「뷰어 · 최근 목록을 읽을 수 없음」).
#[test]
fn start_page_empty_under_a_bar_snapshot() {
    let mut bars: MessageHost<u8> = MessageHost::default();
    bars.post(Bar::new(MessageKind::Info, Key::message("w-fetch-fonts")).closable());
    let mut h = harness(1600.0, 500.0, 1.0, move |ui, s| {
        ui.spacing_mut().item_spacing.y = 0.0;
        bars.show_in_flow(ui, &s.look, &s.l10n);
        StartPage::new(&s.look, &s.l10n, &[], &start_texts(&s.l10n)).show(ui);
    });
    finish(&mut h, "start_page_empty");
}

#[test]
fn labels_and_notice_snapshot() {
    let mut h = harness(760.0, 440.0, 1.0, |ui, s| {
        let l10n = &s.l10n;
        Frame::new()
            .fill(colors(ui).panel)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                ui.add(Label::new(copy(l10n, "w-find")));
                ui.add(Label::new(copy(l10n, "w-find-hit")).tone(Tone::Secondary));
                ui.add(
                    Label::written("...신규 계약 34건이 매출을 이끌었습니다...").tone(Tone::Faint),
                );
                ui.add(Label::new(copy(l10n, "w-slide-position")).tone(Tone::Status));
                ui.add(Label::new(copy(l10n, "w-find-none")).tone(Tone::Error));
                Surface::DarkPanel.frame(colors(ui)).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.add(Label::new(copy(l10n, "w-next-slide")).tone(Tone::Dark));
                });
                ui.add(WarningLine::new(&s.look, copy(l10n, "w-warning-line")));
                FoldSection::new(
                    &s.look,
                    ui.scope_id().with("fold"),
                    copy(l10n, "w-fold-section"),
                )
                .open_at_first(true)
                .show(ui, |ui| {
                    ui.add(Label::new(copy(l10n, "w-find-hit")).tone(Tone::Secondary));
                });
                // A fold whose body draws its own padding, flush under its header.
                FoldSection::new(
                    &s.look,
                    ui.scope_id().with("flush fold"),
                    copy(l10n, "w-fold-section"),
                )
                .open_at_first(true)
                .flush()
                .show(ui, |ui| {
                    ui.add(Label::new(copy(l10n, "w-find-hit")).tone(Tone::Secondary));
                });
                // A label set apart in size and line height, wrapped in a narrow column (the
                // editor's alt text pane, mockup `.st-alt p`).
                ui.scope(|ui| {
                    ui.set_max_width(260.0);
                    ui.add(
                        Label::new(copy(l10n, "w-warning-line"))
                            .size(12.0)
                            .line_height(17.4)
                            .wrap(),
                    );
                });
                ui.add(Notice::new(copy(l10n, "w-no-slides")).hint(copy(l10n, "w-no-slides-hint")));
            });
    });
    finish(&mut h, "labels");
}

/// The title bar the app draws under the macOS window buttons: 「열기」 after their room and the
/// presentation's name with 「· 읽기 전용」 in the middle; a name too long for the window ends in
/// an ellipsis; with nothing open, the app's name alone.
#[test]
fn title_bar_snapshot() {
    let mut h = harness(700.0, 120.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        let open = || ToolbarCommand::new(Icon::FolderOpen, copy(l10n, "w-open"), 1);
        let mut layout = WindowLayout::new(ui, "title bars");
        for (name, state) in [
            ("w-doc-name", true),
            ("w-doc-long", true),
            ("w-app-name", false),
        ] {
            let mut bar =
                TitleBar::new(look, WINDOW_BUTTONS_WIDTH, copy(l10n, name)).button(open());
            if state {
                bar = bar.state(copy(l10n, "w-read-only"));
            }
            layout.title_bar(bar);
        }
        layout.body(Surface::Workspace, |_| {});
    });
    finish_allowing_ellipsis(&mut h, "title_bar", &["w-doc-long"], &[]);
}

/// The title stays out of the room kept at the bar's right end for what the app draws over it:
/// a short name moves left of the room, a long one is cut there.
#[test]
fn a_title_stands_left_of_the_room_kept_at_the_right() {
    const KEPT: f32 = 330.0;
    for name in ["w-doc-name", "w-doc-long"] {
        let mut h = harness(700.0, 60.0, 1.0, move |ui, s| {
            let (look, l10n) = (&s.look, &s.l10n);
            let mut layout = WindowLayout::new(ui, "kept title bar");
            layout.title_bar(
                TitleBar::<u8>::new(look, WINDOW_BUTTONS_WIDTH, copy(l10n, name))
                    .state(copy(l10n, "w-read-only"))
                    .keep_right(KEPT),
            );
            layout.body(Surface::Workspace, |_| {});
        });
        h.run_steps(2);
        let text = copy(&h.state().l10n, name);
        let title = h.get_by_label(text.as_str()).rect();
        let edge = h.ctx.content_rect().right() - KEPT;
        assert!(
            title.right() <= edge + 0.5,
            "{name}: the title {title:?} runs into the room kept from {edge}"
        );
    }
}

/// A title whose room left of what the app keeps at the right holds less than its icon, an
/// ellipsis and its state is not drawn: it never stands over what the app draws there (the
/// editor's command search in a window 360 points wide).
#[test]
fn a_title_without_room_is_not_drawn() {
    const KEPT: f32 = 260.0;
    let mut h = harness(360.0, 60.0, 1.0, move |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        let mut layout = WindowLayout::new(ui, "narrow title bar");
        layout.title_bar(
            TitleBar::<u8>::new(look, WINDOW_BUTTONS_WIDTH, copy(l10n, "w-doc-name"))
                .state(copy(l10n, "w-read-only"))
                .keep_right(KEPT),
        );
        layout.body(Surface::Workspace, |_| {});
    });
    h.run_steps(2);
    let text = copy(&h.state().l10n, "w-doc-name");
    assert!(
        h.query_by_label(text.as_str()).is_none(),
        "the title is drawn with no room for it"
    );
}

/// The window the layout makes: the toolbar, the status bar, a slide list of sections at the
/// left (the second folded), a pane at the right with a rule and a scrolled part, the body,
/// and the one message bar over it.
#[test]
fn window_layout_snapshot() {
    let sections = [
        ListSection::named(SectionName::Written("실적".to_string()), 3),
        ListSection::named(SectionName::Written("다음 분기 계획".to_string()), 2).collapsed(true),
        ListSection::rows(2),
    ];
    let mut bars: MessageHost<u8> = MessageHost::default();
    bars.post(
        Bar::new(MessageKind::Info, Key::message("w-fetch-fonts"))
            .primary_action(Key::message("w-fetch"), 1)
            .action(Key::message("w-later"), 2),
    );
    let mut h = harness(1000.0, 460.0, 1.0, move |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        let mut layout = WindowLayout::new(ui, "gallery");
        layout.toolbar(Toolbar::new(
            look,
            l10n,
            vec![
                ToolbarItem::Button(ToolbarCommand::new(
                    Icon::FolderOpen,
                    copy(l10n, "w-open"),
                    1,
                )),
                ToolbarItem::Separator,
                ToolbarItem::Button(
                    ToolbarCommand::new(Icon::SlideText, copy(l10n, "w-normal"), 2).on(true),
                ),
            ],
        ));
        layout.status_bar(
            |ui| {
                ui.add(StatusSegment::new(look, copy(l10n, "w-slide-position")));
            },
            |ui| {
                ui.add(StatusSegment::new(look, copy(l10n, "w-status-ready")));
            },
        );
        layout.pane(Edge::Left, 220.0, Surface::Panel, |ui| {
            SectionedList::new(look, "gallery list", &sections, 28.0).show(ui, |ui, row| {
                ui.add(Label::written(format!("{}", row.index + 1)));
            });
        });
        layout.pane(Edge::Right, 260.0, Surface::Pane, |ui| {
            ui.add(Label::new(copy(l10n, "w-next-slide")));
            rule(ui, Surface::Pane);
            scrolled(ui, "gallery notes", |ui| {
                for _ in 0..12 {
                    ui.add(Label::written("발표자 노트의 한 줄").tone(Tone::Secondary));
                }
            });
        });
        layout.body(Surface::Workspace, |ui| {
            ui.add(Notice::new(copy(l10n, "w-no-slides")));
            bars.show(ui, look, l10n);
        });
    });
    finish(&mut h, "window_layout");
}

#[derive(Clone, Debug, PartialEq)]
struct PdfDialog {
    hidden: bool,
}

#[test]
fn dialog_host_snapshot() {
    let mut dialogs: DialogHost<PdfDialog> = DialogHost::default();
    dialogs.open(PdfDialog { hidden: true });
    let mut h = harness(800.0, 360.0, 1.0, move |ui, s| {
        Frame::new()
            .fill(colors(ui).workspace)
            .show(ui, |ui| ui.set_min_size(ui.available_size()));
        let (look, l10n) = (&s.look, &s.l10n);
        dialogs.show(
            ui.ctx(),
            look,
            |_| DialogSpec {
                title: copy(l10n, "w-export"),
                kind: DialogKind::Export,
                buttons: vec![
                    DialogButton::secondary(copy(l10n, "w-cancel")),
                    DialogButton::primary(copy(l10n, "w-export-button")),
                ],
            },
            |dialog, ui| {
                ui.add(Checkbox::new(
                    look,
                    &mut dialog.hidden,
                    copy(l10n, "w-pdf-hidden"),
                ));
                ui.add(Label::new(copy(l10n, "w-pdf-note")).wrap());
            },
        );
    });
    finish(&mut h, "dialog_host");
}

/// The fonts indicator's popover open over a status bar: a section of rows with what stands
/// in for each and one whose rows say why each was not read, each with its hint.
#[test]
fn report_popover_snapshot() {
    let mut popovers: PopoverHost<u8> = PopoverHost::default();
    popovers.toggle(0);
    let mut h = harness(800.0, 420.0, 1.0, move |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        let mut layout = WindowLayout::new(ui, "report");
        let (anchor, ()) = layout.status_bar(
            |ui| {
                ui.add(
                    StatusSegment::indicator(look, Icon::TextFont, copy(l10n, "w-fonts-indicator"))
                        .clickable(true)
                        .state(StatusState::On),
                )
            },
            |_| {},
        );
        let row =
            |name: &str, slides: &'static str, label: &'static str, replacement: &str| ReportRow {
                name: name.to_owned(),
                detail: Some(copy(l10n, slides)),
                replacement: Some(replacement.to_owned()),
                label: copy(l10n, label),
            };
        let sections = vec![
            ReportSection {
                title: copy(l10n, "w-fonts-title"),
                rows: vec![
                    row(
                        "Pretendard",
                        "w-fonts-slides-1",
                        "w-fonts-row-1",
                        "Noto Sans CJK KR",
                    ),
                    row(
                        "Montserrat",
                        "w-fonts-slides-2",
                        "w-fonts-row-2",
                        "Liberation Sans",
                    ),
                ],
                hint: Some(copy(l10n, "w-fonts-hint")),
            },
            ReportSection {
                title: copy(l10n, "w-fonts-unread-title"),
                rows: vec![ReportRow {
                    name: "Brand Face".to_owned(),
                    detail: Some(copy(l10n, "w-fonts-unread-reason")),
                    replacement: None,
                    label: copy(l10n, "w-fonts-unread-row"),
                }],
                hint: Some(copy(l10n, "w-fonts-unread-hint")),
            },
        ];
        popovers.show(&0, &anchor, report_frame(colors(ui)), |ui| {
            Report::new(look, &sections)
                .link(copy(l10n, "w-fonts-link"))
                .show(ui);
        });
    });
    let l10n = common::localizer(language());
    h.get_by_label(copy(&l10n, "w-fonts-link").as_str());
    h.get_by_label(copy(&l10n, "w-fonts-row-1").as_str());
    h.get_by_label(copy(&l10n, "w-fonts-unread-row").as_str());
    finish(&mut h, "report_popover");
}

/// The widgets a pointer changes, each drawn under the pointer and while pressed.
fn pointer_states(ui: &mut Ui, s: &mut State) {
    let (look, l10n) = (&s.look, &s.l10n);
    let sections = [ListSection::named(
        SectionName::Written("실적".to_string()),
        1,
    )];
    let recent = [RecentEntry {
        kind: RecentKind::Folder,
        name: "분기 보고".to_string(),
        location: "~/Decks/quarterly".to_string(),
        modified: Some(copy(l10n, "w-today")),
    }];
    Frame::new()
        .fill(colors(ui).panel)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.add(ToolbarButton::new(
                    look,
                    Icon::SlideGrid,
                    copy(l10n, "w-sorter"),
                ));
                ui.add(Button::secondary(look, copy(l10n, "w-cancel")));
                ui.add(Button::primary(look, copy(l10n, "w-export-button")));
                ui.add(
                    StatusSegment::indicator(look, Icon::Notebook, copy(l10n, "w-notes"))
                        .clickable(true),
                );
                ui.add(Checkbox::new(
                    look,
                    &mut s.checks[1],
                    copy(l10n, "w-pdf-hidden"),
                ));
            });
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                menu_frame(MenuKind::Light, colors(ui)).show(ui, |ui| {
                    ui.add(MenuItem::new(look, MenuKind::Light, copy(l10n, "w-about")));
                });
                menu_frame(MenuKind::Dark, colors(ui)).show(ui, |ui| {
                    ui.add(MenuItem::new(look, MenuKind::Dark, copy(l10n, "w-black")));
                });
                ui.allocate_ui(vec2(200.0, 60.0), |ui| {
                    SectionedList::new(look, "states list", &sections, 24.0).show(ui, |ui, _| {
                        ui.add(Label::written("1"));
                    });
                });
            });
            RecentList::new(look, &s.l10n, &recent, &start_texts(&s.l10n).recent).show(ui);
        });
}

/// The settings page's widgets a pointer changes: a menu row and a dropdown.
fn settings_pointer_states(ui: &mut Ui, s: &mut State) {
    let (look, l10n) = (&s.look, &s.l10n);
    Frame::new()
        .fill(colors(ui).panel)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 24.0;
                ui.allocate_ui(vec2(200.0, 120.0), |ui| {
                    let entries = vec![
                        SideMenuEntry::Row(1, Icon::Settings, copy(l10n, "w-section-general")),
                        SideMenuEntry::Row(2, Icon::ArrowExport, copy(l10n, "w-section-pdf")),
                    ];
                    let _ = SideMenu::new(look, copy(l10n, "w-back"), entries)
                        .chosen(1)
                        .show(ui);
                });
                let options = vec![(0, copy(l10n, "w-system-language"))];
                let _ =
                    Dropdown::new(look, copy(l10n, "w-language-row"), options, 0, 280.0).show(ui);
            });
        });
}

/// The settings page's pointer targets: their snapshot names and how the widget is found.
const SETTINGS_POINTER_TARGETS: [&str; 2] = ["side_menu_row", "dropdown"];

#[test]
fn settings_pointer_state_snapshots() {
    let mut failures = Vec::new();
    for name in SETTINGS_POINTER_TARGETS {
        for pressed in [false, true] {
            let mut h = harness(620.0, 140.0, 1.0, settings_pointer_states);
            let at = match name {
                "side_menu_row" => h.get_by_label("PDF 내보내기"),
                _ => h.get_by_role(egui::Role::ComboBox),
            }
            .rect()
            .center();
            h.hover_at(at);
            if pressed {
                h.drag_at(at);
            }
            h.run();
            let state = if pressed { "pressed" } else { "hover" };
            if let Err(e) = h.try_snapshot(format!("state_{state}_{name}")) {
                failures.push(e.to_string());
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The snapshot names of [`pointer_states`]: each widget by its label, under the pointer and
/// pressed.
const POINTER_TARGETS: [(&str, &str); 8] = [
    ("toolbar_button", "여러 슬라이드"),
    ("secondary_button", "취소"),
    ("primary_button", "내보내기"),
    ("status_segment", "노트"),
    ("light_menu_item", "SlideGlance Viewer 정보"),
    ("dark_menu_item", "검은 화면"),
    ("section_header", "실적"),
    ("recent_row", "분기 보고"),
];

#[test]
fn pointer_state_snapshots() {
    let mut failures = Vec::new();
    for (name, label) in POINTER_TARGETS {
        for pressed in [false, true] {
            let mut h = harness(900.0, 230.0, 1.0, pointer_states);
            let at = h.get_by_label(label).rect().center();
            h.hover_at(at);
            if pressed {
                h.drag_at(at);
            }
            h.run();
            let state = if pressed { "pressed" } else { "hover" };
            if let Err(e) = h.try_snapshot(format!("state_{state}_{name}")) {
                failures.push(e.to_string());
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Which snapshot draws which widget of the catalogue.
const GALLERY: &[(&str, &[&str])] = &[
    ("crumb", &["Crumb"]),
    ("about_card", &["AboutCard"]),
    ("license_table", &["LicenseTable"]),
    ("title_bar", &["TitleBar", "ToolbarButton"]),
    ("focus_ring", &["focus_ring", "Button"]),
    (
        "toolbar",
        &[
            "Toolbar",
            "toolbar_frame",
            "ToolbarButton",
            "toolbar_separator",
            "TextField",
        ],
    ),
    ("toolbar_disabled", &["ToolbarButton", "TextField"]),
    ("toolbar_2x", &["ToolbarButton"]),
    ("toolbar_narrow", &["Toolbar", "ToolbarButton"]),
    ("toolbar_narrowest", &["Toolbar", "ToolbarButton"]),
    ("toolbar_more", &["Toolbar", "MenuItem", "menu_frame"]),
    (
        "status_bar_long",
        &["StatusSegment", "ZoomSlider", "status_group"],
    ),
    (
        "status_bar",
        &[
            "status_bar_frame",
            "StatusSegment",
            "ZoomSlider",
            "status_group",
        ],
    ),
    ("message_bars", &["MessageBar", "Button"]),
    ("dialog", &["Dialog", "TextField", "Checkbox"]),
    ("menus", &["menu_frame", "MenuItem", "menu_separator"]),
    ("context_menu", &["context_menu", "MenuItem", "menu_frame"]),
    (
        "context_menu_items",
        &["context_menu_items", "MenuItem", "menu_separator"],
    ),
    (
        "light_submenu",
        &["light_submenu", "MenuItem", "menu_frame"],
    ),
    ("buttons", &["Button", "button_row"]),
    ("text_fields", &["TextField"]),
    ("checkboxes", &["Checkbox"]),
    ("swatches", &["Swatches", "scrolled_across", "Label"]),
    ("color_picker", &["ColorPicker"]),
    ("settings_rows", &["SettingRow"]),
    ("setting_groups", &["SettingGroup", "SettingRow"]),
    ("appearance_group", &["AppearanceGroup"]),
    ("settings_checkbox_rows", &["SettingRow", "Checkbox"]),
    ("side_menu", &["SideMenu", "WindowLayout"]),
    ("dropdown", &["Dropdown", "MenuItem", "menu_frame"]),
    (
        "dropdown_headings",
        &["Dropdown", "MenuItem", "menu_frame", "menu_heading"],
    ),
    ("variant_bar", &["VariantBar", "WindowLayout", "Dropdown"]),
    ("drawer", &["Drawer", "Label"]),
    ("sheet", &["Sheet", "Label"]),
    ("logo", &["Logo"]),
    ("start_page", &["StartPage", "RecentList", "info_page"]),
    ("start_page_en", &["StartPage", "RecentList", "info_page"]),
    (
        "start_page_small",
        &["StartPage", "RecentList", "info_page"],
    ),
    (
        "start_page_empty",
        &["StartPage", "RecentList", "MessageHost"],
    ),
    ("labels", &["Label", "Notice", "WarningLine", "FoldSection"]),
    (
        "key_cards",
        &["key_columns", "key_card", "KeyRow", "KeyCap"],
    ),
    (
        "info_page_side",
        &["info_page_with_side", "SettingRow", "Label"],
    ),
    ("page_title", &["info_page", "PageTitle", "Label"]),
    (
        "window_layout",
        &[
            "WindowLayout",
            "SectionedList",
            "rule",
            "scrolled",
            "MessageHost",
            "Notice",
        ],
    ),
    ("dialog_host", &["DialogHost", "Checkbox", "Label"]),
    ("viewer_failed_slide", &["FailedPage"]),
    ("viewer_build_failure", &["BuildFailure"]),
    ("pending_preview", &["hatch"]),
    ("viewer_command_buttons", &["CommandButton"]),
    (
        "report_popover",
        &["PopoverHost", "Report", "report_frame", "StatusSegment"],
    ),
];

/// Every widget of the catalogue is drawn by a snapshot of the gallery, and every snapshot the
/// gallery names was written; the pointer states are drawn for every widget a pointer changes.
#[test]
fn every_catalogued_widget_is_in_the_gallery() {
    let snapshots = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    let mut drawn: Vec<&str> = GALLERY
        .iter()
        .flat_map(|(_, w)| w.iter().copied())
        .collect();
    drawn.sort_unstable();
    drawn.dedup();
    let missing: Vec<&str> = CATALOGUE
        .iter()
        .map(|e| e.widget)
        .filter(|w| !drawn.contains(w))
        .collect();
    assert!(
        missing.is_empty(),
        "widgets missing from the gallery: {missing:?}"
    );
    let unknown: Vec<&str> = drawn
        .iter()
        .copied()
        .filter(|w| !CATALOGUE.iter().any(|e| e.widget == *w))
        .collect();
    assert!(
        unknown.is_empty(),
        "gallery widgets the catalogue lacks: {unknown:?}"
    );
    let states = POINTER_TARGETS
        .iter()
        .map(|(name, _)| *name)
        .chain(SETTINGS_POINTER_TARGETS)
        .flat_map(|name| ["hover", "pressed"].map(|state| format!("state_{state}_{name}")));
    for name in GALLERY.iter().map(|(n, _)| (*n).to_string()).chain(states) {
        assert!(
            snapshots.join(format!("{name}.png")).is_file(),
            "the gallery names {name}, which no snapshot wrote"
        );
    }
}

/// Every name `widgets` exports is a widget of the catalogue or a value one of them takes,
/// and every value the catalogue names is exported.
#[test]
fn the_catalogue_lists_every_widget_the_look_exports() {
    let source = include_str!("../src/widgets/mod.rs");
    let mut exported = Vec::new();
    for statement in source.split(';') {
        let statement = statement.trim();
        let Some(rest) = statement.strip_prefix("pub use ") else {
            continue;
        };
        let names = match (rest.find('{'), rest.rfind('}')) {
            (Some(open), Some(close)) => rest[open + 1..close].to_string(),
            _ => rest.rsplit("::").next().unwrap_or_default().to_string(),
        };
        exported.extend(
            names
                .split(',')
                .map(|n| n.trim().to_string())
                .filter(|n| !n.is_empty()),
        );
    }
    // The page module's widgets, which the catalogue lists under their own names.
    exported.push("info_page".to_string());
    exported.push("info_page_with_side".to_string());
    // What the module exports besides the widgets: the catalogue itself and the sizes a
    // caller lays out around a widget with.
    let besides = [
        "CATALOGUE",
        "CatalogueEntry",
        "DIALOG_WIDTH",
        "RECENT_LIMIT",
        "SETTING_VALUE_WIDTH",
        "STATUS_BAR_HEIGHT",
        "TOOLBAR_HEIGHT",
    ];
    let listed = |name: &str| {
        CATALOGUE
            .iter()
            .any(|e| e.widget == name || e.parts.contains(&name))
    };
    let unlisted: Vec<&String> = exported
        .iter()
        .filter(|n| !besides.contains(&n.as_str()) && !listed(n))
        .collect();
    assert!(
        unlisted.is_empty(),
        "exported but not in the catalogue: {unlisted:?}"
    );
    let stale: Vec<&str> = CATALOGUE
        .iter()
        .flat_map(|e| iter::once(e.widget).chain(e.parts.iter().copied()))
        .filter(|n| *n != "Columns" && !exported.iter().any(|e| e == n))
        .collect();
    assert!(
        stale.is_empty(),
        "in the catalogue but not exported: {stale:?}"
    );
}

#[test]
fn info_page_with_a_side_column_snapshot() {
    let mut h = harness(1600.0, 300.0, 1.0, |ui, s| {
        let (look, l10n) = (&s.look, &s.l10n);
        let [on, ..] = &mut s.checks;
        info_page_with_side(
            ui,
            |ui| {
                SettingRow::new(copy(l10n, "w-notes-pane")).show(ui, |ui| {
                    ui.add(Checkbox::new(look, on, copy(l10n, "w-notes-pane")))
                });
            },
            |ui| {
                Frame::new().fill(colors(ui).workspace).show(ui, |ui| {
                    ui.set_min_size(vec2(ui.available_width(), 160.0));
                    ui.add(Label::new(copy(l10n, "w-language-description")).wrap());
                });
            },
        );
    });
    finish(&mut h, "info_page_side");
}

/// An information page's title above its first paragraph.
#[test]
fn page_title_snapshot() {
    let mut h = harness(900.0, 160.0, 1.0, |ui, s| {
        let l10n = &s.l10n;
        info_page(ui, |ui| {
            ui.add(PageTitle(copy(l10n, "w-page-title")));
            ui.add(Label::new(copy(l10n, "w-language-description")).wrap());
        });
    });
    finish(&mut h, "page_title");
}

/// The path above a page one level down: the about page's name as a link, an arrow and the
/// license list's name.
#[test]
fn crumb_snapshot() {
    let mut h = harness(600.0, 80.0, 1.0, |ui, s| {
        let l10n = &s.l10n;
        info_page(ui, |ui| {
            Crumb::new(
                &s.look,
                copy(l10n, "w-section-about"),
                l10n.text(keys::ABOUT_LICENSES_HEADING),
            )
            .show(ui);
        });
    });
    finish(&mut h, "crumb");
}

/// The about card: the logo, the name, the version, three facts and the buttons.
#[test]
fn about_card_snapshot() {
    let mut h = harness(900.0, 260.0, 1.0, |ui, s| {
        let l10n = &s.l10n;
        info_page(ui, |ui| {
            let version = l10n.text_with(
                keys::ABOUT_VERSION,
                &Args::new()
                    .text("version", "1.0.0-alpha.0")
                    .text("commit", "702c12f"),
            );
            let facts = vec![
                (
                    l10n.text(keys::ABOUT_LABEL_MADE_BY),
                    l10n.text(keys::ABOUT_MADE_BY),
                ),
                (
                    l10n.text(keys::ABOUT_LABEL_COPYRIGHT),
                    l10n.text(keys::ABOUT_COPYRIGHT),
                ),
                (
                    copy(l10n, "w-about-label-license"),
                    copy(l10n, "w-about-license"),
                ),
            ];
            let logo = Logo::new(
                MARK_SVG,
                l10n.text(keys::ABOUT_LOGO_NAME),
                tokens::about::LOGO,
            );
            AboutCard::new(logo, "SlideGlance Viewer", version, facts).show(ui, |ui| {
                button_row(ui, |ui| {
                    for text in [
                        l10n.text(keys::ABOUT_OPEN_SOURCE),
                        copy(l10n, "w-about-repository"),
                        l10n.text(keys::ABOUT_COPY_INFO),
                    ] {
                        ui.add(Button::secondary(&s.look, text));
                    }
                });
            });
        });
    });
    finish(&mut h, "about_card");
}

/// The license table: its header, rows cut with an ellipsis, the open row with its license
/// text and the row of the other libraries.
#[test]
fn license_table_snapshot() {
    let mut h = harness(900.0, 330.0, 1.0, |ui, s| {
        let l10n = &s.l10n;
        let row = |name: &str, license: &str, used_by| LicenseRow {
            name: name.to_owned(),
            license: license.to_owned(),
            used_by,
        };
        let rows = vec![
            row(
                "egui · eframe",
                "MIT OR Apache-2.0",
                Some(l10n.text(keys::ABOUT_LICENSES_USE_SCREEN)),
            ),
            row(
                "taffy",
                "MIT",
                Some(l10n.text(keys::ABOUT_LICENSES_USE_LAYOUT)),
            ),
            row(
                LONG_LIBRARY,
                "MIT OR Apache-2.0 OR Unicode-3.0",
                Some(copy(l10n, "w-licenses-use-app-fonts")),
            ),
            row("QuickJS", "MIT", Some(copy(l10n, "w-licenses-use-script"))),
            row("그 밖의 라이브러리 212개", "", None),
        ];
        let table = LicenseTable {
            headers: [
                l10n.text(keys::ABOUT_LICENSES_COLUMN_NAME),
                l10n.text(keys::ABOUT_LICENSES_COLUMN_LICENSE),
                l10n.text(keys::ABOUT_LICENSES_COLUMN_USED_BY),
            ],
            rows: &rows,
            no_text: l10n.text(keys::ABOUT_LICENSES_NO_TEXT),
        };
        let mut open = Some(1);
        Frame::new().fill(Surface::Panel.fill(colors(ui))).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            table.show(ui, &mut open, |_| {
                Some("MIT License\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software.")
            });
        });
    });
    finish_allowing_ellipsis(
        &mut h,
        "license_table",
        &["w-licenses-use-app-fonts"],
        &[LONG_LIBRARY, "MIT OR Apache-2.0 OR Unicode-3.0"],
    );
}

/// A library name longer than the license table's first column.
const LONG_LIBRARY: &str = "a-library-with-a-name-that-is-far-too-long-for-its-column";

/// The SlideGlance mark the about card's snapshot draws.
const MARK_SVG: &str = include_str!("../assets/slideglance-mark.svg");

/// Every frame of the gallery drawn in the pseudo language (English stretched 1.4 times), in
/// Korean and in English: no text is cut, runs off the screen or lies over another.
#[test]
fn every_gallery_frame_fits_in_every_language() {
    let frames: &[(&str, fn())] = &[
        ("toolbar_snapshot", toolbar_snapshot),
        ("key_cards_snapshot", key_cards_snapshot),
        (
            "toolbar_without_a_presentation_snapshot",
            toolbar_without_a_presentation_snapshot,
        ),
        ("toolbar_at_2x_snapshot", toolbar_at_2x_snapshot),
        ("status_bar_snapshot", status_bar_snapshot),
        (
            "toolbar_in_a_narrow_window_snapshot",
            toolbar_in_a_narrow_window_snapshot,
        ),
        (
            "toolbar_in_the_narrowest_window_snapshot",
            toolbar_in_the_narrowest_window_snapshot,
        ),
        ("toolbar_more_menu_snapshot", toolbar_more_menu_snapshot),
        (
            "status_bar_with_a_long_sentence_snapshot",
            status_bar_with_a_long_sentence_snapshot,
        ),
        ("message_bars_snapshot", message_bars_snapshot),
        ("dialog_snapshot", dialog_snapshot),
        ("menus_snapshot", menus_snapshot),
        ("context_menu_snapshot", context_menu_snapshot),
        ("context_menu_items_snapshot", context_menu_items_snapshot),
        ("light_submenu_snapshot", light_submenu_snapshot),
        ("buttons_snapshot", buttons_snapshot),
        ("text_fields_snapshot", text_fields_snapshot),
        (
            "multiline_text_field_snapshot",
            multiline_text_field_snapshot,
        ),
        ("checkboxes_snapshot", checkboxes_snapshot),
        ("swatches_snapshot", swatches_snapshot),
        ("color_picker_snapshot", color_picker_snapshot),
        ("settings_rows_snapshot", settings_rows_snapshot),
        ("setting_groups_snapshot", setting_groups_snapshot),
        ("appearance_group_snapshot", appearance_group_snapshot),
        (
            "settings_checkbox_rows_snapshot",
            settings_checkbox_rows_snapshot,
        ),
        ("side_menu_snapshot", side_menu_snapshot),
        ("dropdown_snapshot", dropdown_snapshot),
        ("dropdown_headings_snapshot", dropdown_headings_snapshot),
        ("variant_bar_snapshot", variant_bar_snapshot),
        ("drawer_snapshot", drawer_snapshot),
        ("sheet_snapshot", sheet_snapshot),
        ("logo_snapshot", logo_snapshot),
        ("start_page_snapshot", start_page_snapshot),
        (
            "start_page_in_english_snapshot",
            start_page_in_english_snapshot,
        ),
        ("labels_and_notice_snapshot", labels_and_notice_snapshot),
        ("title_bar_snapshot", title_bar_snapshot),
        ("focus_ring_snapshot", focus_ring_snapshot),
        ("window_layout_snapshot", window_layout_snapshot),
        ("dialog_host_snapshot", dialog_host_snapshot),
        ("report_popover_snapshot", report_popover_snapshot),
        (
            "info_page_with_a_side_column_snapshot",
            info_page_with_a_side_column_snapshot,
        ),
        ("page_title_snapshot", page_title_snapshot),
        ("crumb_snapshot", crumb_snapshot),
        ("about_card_snapshot", about_card_snapshot),
        ("license_table_snapshot", license_table_snapshot),
        (
            "start_page_in_a_small_window_snapshot",
            start_page_in_a_small_window_snapshot,
        ),
        (
            "start_page_empty_under_a_bar_snapshot",
            start_page_empty_under_a_bar_snapshot,
        ),
        (
            "show_widgets::failed_slide_snapshot",
            show_widgets::failed_slide_snapshot,
        ),
        (
            "show_widgets::build_failure_snapshot",
            show_widgets::build_failure_snapshot,
        ),
        (
            "show_widgets::pending_preview_snapshot",
            show_widgets::pending_preview_snapshot,
        ),
        (
            "show_widgets::command_buttons_snapshot",
            show_widgets::command_buttons_snapshot,
        ),
    ];
    let mut failures = Vec::new();
    pseudo::every_language(|language| {
        MODE.set(Mode::Fit(language));
        for (name, frame) in frames {
            if std::panic::catch_unwind(frame).is_err() {
                failures.push(format!("{name} in {language:?}"));
            }
        }
    });
    MODE.set(Mode::Snapshot);
    assert!(
        failures.is_empty(),
        "frames with a text that does not fit: {failures:#?}"
    );
}

/// Every snapshot test of this file is one the language run draws.
#[test]
fn the_language_run_draws_every_snapshot_test() {
    let source = include_str!("widgets.rs");
    let parts = include_str!("widgets/show_widgets.rs");
    let tests: Vec<String> = source
        .lines()
        .filter_map(|l| l.strip_prefix("fn ")?.strip_suffix("_snapshot() {"))
        .map(str::to_owned)
        .chain(parts.lines().filter_map(|l| {
            let name = l
                .strip_prefix("pub(super) fn ")?
                .strip_suffix("_snapshot() {")?;
            Some(format!("show_widgets::{name}"))
        }))
        .collect();
    let run = source
        .split("fn every_gallery_frame_fits_in_every_language")
        .nth(1)
        .and_then(|rest| rest.split("fn the_language_run").next())
        .unwrap_or_default();
    let missing: Vec<&String> = tests
        .iter()
        .filter(|t| !run.contains(&format!("\"{t}_snapshot\"")))
        .collect();
    assert!(
        missing.is_empty(),
        "not drawn by the language run: {missing:?}"
    );
}

/// A warning line wraps in the width it is given, takes the height of its text and reads as its
/// sentence.
#[test]
fn a_warning_line_wraps_and_reads_as_its_sentence() {
    use egui_kittest::kittest::{NodeT, Queryable};
    let mut h = harness(240.0, 200.0, 1.0, |ui, s| {
        ui.add(WarningLine::new(&s.look, copy(&s.l10n, "w-warning-line")));
    });
    h.run();
    let node = h.get_by_label_contains("Pretendard");
    let rect = node.rect();
    assert!(rect.width() <= 240.0, "{rect:?}");
    assert!(
        rect.height() > 30.0,
        "the sentence wraps over lines: {rect:?}"
    );
    let read = node
        .accesskit_node()
        .label()
        .or_else(|| node.accesskit_node().value());
    assert!(read.is_some_and(|l| l.contains("Pretendard")));
}
