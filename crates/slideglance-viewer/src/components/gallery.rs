//! The gallery of the viewer's own widgets: every widget of [`CATALOGUE`] drawn in its variants
//! and states with the look's UI fonts, a snapshot of each written to `tests/snapshots/`
//! (`UPDATE_SNAPSHOTS=1` writes them anew), and a widget this module defines but the catalogue
//! or the gallery lacks fails a test.

use std::path::Path;
use std::sync::Arc;

use egui::{
    Color32, ColorImage, Frame, Rect, Stroke, TextureHandle, TextureOptions, Theme, Ui, vec2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use slideglance_canvas::Highlight;
use slideglance_draw::Rect as DrawRect;
use slideglance_font::AppFonts;
use slideglance_l10n::{Args, Key, Language, Localizer};
use slideglance_look::palette::colors;
use slideglance_look::widgets::{Button, Logo, SettingRow, Surface, button_row};
use slideglance_look::{Look, tokens};
use slideglance_render::boxes::search::SearchExcerpt;

use super::{
    AboutCard, BlankScreen, BuildFailure, CATALOGUE, CommandButton, CommentsList, Crumb, EndScreen,
    ErrorRow, FailedSlide, FindResults, GridSlide, InkLayer, LicenseRow, LicenseTable, NextEnd,
    NotesView, NumberPlace, PageTitle, PendingSlide, Place, PresenterButton, PresenterLine,
    PresenterProgress, PresenterText, PresenterTool, ResultRow, SettingGroup, SheetGroup, SheetRow,
    ShortcutSheet, ShowGrid, ShowMenuRow, ShowToolButton, ShowTools, SlideScrollBars, SlideTile,
    StripTile, ThreadCard, TriggerSpot, show_menu, test_app_fonts,
};
use crate::about::{APP_NAME, LOGO_SVG};
use crate::commands::{Command, Notation, shortcut_text};
use crate::keys::{VIEWER_COMMAND_SHORTCUTS__TIPS, VIEWER_SETTINGS_LANGUAGE__DESCRIPTION};
use crate::{clock, resources};
use slideglance_look::Icon;

/// Which snapshot draws which widget of the catalogue.
const GALLERY: &[(&str, &[&str])] = &[
    ("viewer_slide_tiles", &["SlideTile", "PendingSlide"]),
    ("viewer_failed_slide", &["FailedSlide"]),
    ("viewer_build_failure", &["BuildFailure"]),
    ("viewer_end_screen", &["EndScreen"]),
    ("viewer_trigger_spot", &["TriggerSpot"]),
    ("viewer_show_tools", &["ShowTools"]),
    ("viewer_show_ink", &["InkLayer"]),
    ("viewer_blank_screen", &["BlankScreen"]),
    ("viewer_show_grid", &["ShowGrid"]),
    ("viewer_show_menu", &["show_menu", "tool_menu"]),
    (
        "viewer_show_bars",
        &["ShowBar", "BarGrip", "InkDotButton", "BarRule"],
    ),
    ("viewer_ink_pick", &["InkPick"]),
    (
        "viewer_presenter_parts",
        &[
            "PresenterTool",
            "PresenterButton",
            "PresenterText",
            "PresenterProgress",
            "PresenterLine",
            "NextEnd",
            "StripTile",
        ],
    ),
    ("viewer_command_buttons", &["CommandButton"]),
    ("viewer_shortcut_sheet", &["ShortcutSheet"]),
    (
        "viewer_settings_parts",
        &["PageTitle", "SettingGroup", "Crumb"],
    ),
    ("viewer_about_card", &["AboutCard"]),
    ("viewer_notes_view", &["NotesView"]),
    ("viewer_find_results", &["FindResults"]),
    ("viewer_comments_list", &["CommentsList"]),
    ("viewer_scroll_bars", &["SlideScrollBars"]),
    ("viewer_license_table", &["LicenseTable"]),
];

struct State {
    look: Look,
    l10n: Localizer,
    app: Arc<AppFonts>,
    picture: Option<TextureHandle>,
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
        picture: None,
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

/// A slide picture standing in for the canvas's: a plain 16:9 image.
fn picture(ui: &Ui, s: &mut State) -> TextureHandle {
    s.picture
        .get_or_insert_with(|| {
            let image = ColorImage::new(
                [160, 90],
                vec![Color32::from_rgb(0xDD, 0xE6, 0xF3); 160 * 90],
            );
            ui.ctx()
                .load_texture("gallery slide", image, TextureOptions::LINEAR)
        })
        .clone()
}

#[test]
fn slide_tiles_snapshot() {
    let mut h = harness(1360.0, 340.0, |ui, s| {
        let texture = picture(ui, s).id();
        let number = |n: f64| s.l10n.number(n, Some(0));
        Frame::new()
            .fill(Surface::Panel.fill(colors(ui)))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 24.0;
                    let size = vec2(160.0, 90.0);
                    ui.add(SlideTile::new(Some(texture), size, number(1.0)));
                    ui.add(SlideTile::new(Some(texture), size, number(2.0)).chosen(true));
                    ui.add(SlideTile::new(Some(texture), size, number(3.0)).hidden(true));
                    ui.add(
                        SlideTile::new(None, size, number(4.0)).number_place(NumberPlace::Below),
                    );
                    ui.add(SlideTile::new(None, size, number(5.0)).pending(true));
                    ui.add(SlideTile::new(None, size, number(6.0)).failed(Some(&s.look)));
                    ui.allocate_ui(size, |ui| ui.add(PendingSlide));
                });
                ui.add_space(24.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 24.0;
                    let size = vec2(160.0, 90.0);
                    let look = &s.look;
                    let hits = Some(s.l10n.number(3.0, Some(0)));
                    let changed = Some(s.l10n.text(Key::message("viewer-slides-state-changed")));
                    ui.add(
                        SlideTile::new(Some(texture), size, number(6.0))
                            .look(look)
                            .hits(hits.clone()),
                    );
                    ui.add(
                        SlideTile::new(Some(texture), size, number(7.0))
                            .look(look)
                            .changed(changed.clone()),
                    );
                    ui.add(
                        SlideTile::new(Some(texture), size, number(8.0))
                            .look(look)
                            .hits(hits)
                            .changed(changed),
                    );
                    ui.add(
                        SlideTile::new(Some(texture), size, number(9.0))
                            .look(look)
                            .hidden(true),
                    );
                    ui.add(SlideTile::new(None, size, number(10.0)).failed(Some(look)));
                });
            });
    });
    h.snapshot("viewer_slide_tiles");
}

#[test]
fn failed_slide_snapshot() {
    let mut h = harness(640.0, 400.0, |ui, s| {
        let rect = Rect::from_min_size(ui.min_rect().min + vec2(40.0, 40.0), vec2(560.0, 315.0));
        let title = s.l10n.text_with(
            Key::message("viewer-slides-failed-title"),
            &Args::new().number("number", 3.0),
        );
        let reason = s.l10n.text(Key::message("viewer-reason-slide"));
        ui.add(FailedSlide::new(&s.look, title, reason, rect));
    });
    h.snapshot("viewer_failed_slide");
}

#[test]
fn build_failure_snapshot() {
    let mut h = harness(1000.0, 480.0, |ui, s| {
        let title = s
            .l10n
            .text(Key::message("viewer-slides-build-failed-title"));
        let hint = s
            .l10n
            .text(Key::attribute("viewer-slides-build-failed-title", "hint"));
        let rows = [
            ErrorRow {
                sentence: s.l10n.text_with(
                    Key::message("viewer-diagnostic"),
                    &Args::new().text("code", "part-invalid"),
                ),
                place: Some(
                    s.l10n.text_with(
                        Key::message("viewer-slides-location"),
                        &Args::new()
                            .number("number", 3.0)
                            .text("name", "분기 핵심 지표"),
                    ),
                ),
            },
            ErrorRow {
                sentence: s.l10n.text_with(
                    Key::message("viewer-diagnostic"),
                    &Args::new().text("code", "module-unresolved"),
                ),
                place: None,
            },
        ];
        ui.add(BuildFailure::new(&s.look, title, hint, &rows));
    });
    h.snapshot("viewer_build_failure");
}

#[test]
fn end_screen_snapshot() {
    let mut h = harness(760.0, 240.0, |ui, s| {
        let text = s.l10n.text(Key::message("viewer-show-ended"));
        ui.add(EndScreen::new(text));
    });
    h.snapshot("viewer_end_screen");
}

#[test]
fn trigger_spot_snapshot() {
    let mut h = harness(320.0, 200.0, |ui, _| {
        let rect = Rect::from_min_size(ui.min_rect().min + vec2(40.0, 40.0), vec2(160.0, 90.0));
        let response = ui.add(TriggerSpot::new(rect, "Button".to_owned()));
        response.request_focus();
    });
    h.get_by_label("Button");
    h.snapshot("viewer_trigger_spot");
}

#[test]
fn show_tools_snapshot() {
    let mut h = harness(420.0, 160.0, |ui, s| {
        let screen = ui.max_rect();
        let ctx = ui.ctx().clone();
        ShowTools::new(screen).show(&ctx, |ui| {
            let end = s.l10n.text(Key::message("viewer-command-end-show"));
            ui.add(
                CommandButton::new(&s.look, Place::Toolbar, Some(Icon::DismissCircle), end)
                    .dark(true),
            );
            for (icon, key) in [
                (Icon::ChevronLeft, "viewer-command-previous"),
                (Icon::ChevronRight, "viewer-command-next"),
            ] {
                let text = s.l10n.text(Key::message(key));
                ui.add(
                    CommandButton::new(&s.look, Place::ToolbarIcon, Some(icon), text).dark(true),
                );
            }
        });
    });
    h.snapshot("viewer_show_tools");
}

#[test]
fn show_bars_snapshot() {
    use super::{
        BarContent, BarGrip, BarMetrics, BarRule, InkDotButton, ShowBar, ShowToolButton, bar_rect,
        bar_size,
    };
    use crate::settings::{BarPlace, BarSize, Edge};
    use crate::show_ink::InkColor;
    let mut h = harness(640.0, 420.0, |ui, s| {
        let screen = ui.max_rect();
        let m = BarMetrics::of(BarSize::Large, false);
        let ctx = ui.ctx().clone();
        let content = BarContent {
            buttons: 4,
            rules: 1,
            extra: 0.0,
        };
        let place = |edge, along, folded| BarPlace {
            edge,
            along,
            pinned: false,
            folded,
            open: true,
        };
        let bars = [
            ("across", place(Edge::Bottom, 0.0, false)),
            ("upright", place(Edge::Left, 0.0, false)),
            ("folded", place(Edge::Right, 0.0, true)),
        ];
        for (id, p) in bars {
            let upright = p.edge.upright();
            let rect = bar_rect(screen, &p, bar_size(content, upright, m, p.folded), None);
            ShowBar::new(egui::Id::unique(id), rect, upright, m).show(&ctx, |ui| {
                let grip = s.l10n.text(Key::message("viewer-show-bar-grip"));
                ui.add(BarGrip::new(&s.look, upright, m, grip));
                if p.folded {
                    return;
                }
                for (icon, key) in [
                    (Icon::Pen, "viewer-command-pen"),
                    (Icon::Highlight, "viewer-command-highlighter"),
                ] {
                    let text = s.l10n.text(Key::message(key));
                    ui.add(ShowToolButton::new(&s.look, icon, text).on(icon == Icon::Pen));
                }
                ui.add(BarRule::new(upright, m.button));
                let dot = s.l10n.text(Key::message("viewer-show-color-width"));
                ui.add(InkDotButton::new(InkColor::Menu(0), 13.4, m, dot));
                let white = s.l10n.text(Key::message("viewer-show-color-width"));
                ui.add(InkDotButton::new(InkColor::Menu(5), 6.7, m, white).on(true));
            });
        }
    });
    h.snapshot("viewer_show_bars");
}

#[test]
fn ink_pick_snapshot() {
    use super::InkPick;
    let mut h = harness(320.0, 200.0, |ui, _| {
        let slide = ui.max_rect().shrink(10.0);
        let picked = egui::Rect::from_min_size(slide.min + vec2(60.0, 50.0), vec2(120.0, 60.0));
        ui.add(
            InkPick::new(slide)
                .picked(Some(picked))
                .eraser(Some((slide.min + vec2(240.0, 140.0), 12.0))),
        );
    });
    h.snapshot("viewer_ink_pick");
}

/// A picked stroke's box is outlined in the selection colour and its four corners carry a
/// resize handle, which the middle of an edge does not.
#[test]
fn ink_pick_outlines_the_box_and_marks_the_four_corners() {
    use super::InkPick;
    use slideglance_look::palette::colors_of;
    use slideglance_look::tokens::show::{INK_HANDLE, INK_PICK};
    let picked = egui::Rect::from_min_size(egui::pos2(100.0, 70.0), vec2(120.0, 60.0));
    let mut h = harness(320.0, 200.0, move |ui, _| {
        let slide = ui.max_rect().shrink(10.0);
        ui.add(InkPick::new(slide).picked(Some(picked)));
    });
    let select = colors_of(&h.ctx).select;
    let image = h.render().expect("the frame renders");
    let at = |x: f32, y: f32| image.get_pixel(x as u32, y as u32).0;
    let wanted = [select.r(), select.g(), select.b(), 255];
    // The outline runs along the middle of every edge, outside the box.
    for (x, y) in [
        (picked.center().x, picked.top() - INK_PICK / 2.0),
        (picked.center().x, picked.bottom() + INK_PICK / 2.0),
        (picked.left() - INK_PICK / 2.0, picked.center().y),
        (picked.right() + INK_PICK / 2.0, picked.center().y),
    ] {
        assert_eq!(at(x, y), wanted, "the outline at {x}, {y}");
    }
    assert_ne!(
        at(picked.center().x, picked.center().y),
        wanted,
        "the box is not filled"
    );
    // A handle's edge stands a half of its size outward from each corner of the outline, which
    // the middle of an edge has none of.
    let outer = picked.expand(INK_PICK);
    let reach = INK_HANDLE / 2.0 - 0.5;
    for corner in [
        outer.left_top(),
        outer.right_top(),
        outer.left_bottom(),
        outer.right_bottom(),
    ] {
        let sign = |c: f32, centre: f32| if c < centre { -1.0 } else { 1.0 };
        let x = corner.x + sign(corner.x, picked.center().x) * reach;
        assert_eq!(at(x, corner.y), wanted, "a handle at {corner:?}");
    }
    let middle = at(picked.center().x, outer.top() - reach);
    assert_ne!(middle, wanted, "no handle in the middle of an edge");
}

#[test]
fn show_ink_snapshot() {
    use crate::show_ink::{InkColor, Nib, Stroke as InkStroke, Width};
    use egui::pos2;
    let strokes = vec![
        InkStroke {
            nib: Nib::Pen,
            color: InkColor::Menu(0),
            width: Width::Medium,
            points: vec![pos2(0.1, 0.3), pos2(0.5, 0.32), pos2(0.9, 0.3)],
            force: Vec::new(),
            at: None,
        },
        InkStroke {
            nib: Nib::Highlighter,
            color: crate::show_ink::HIGHLIGHTER_YELLOW,
            width: Width::Medium,
            points: vec![pos2(0.2, 0.6), pos2(1.2, 0.6)],
            force: Vec::new(),
            at: None,
        },
        InkStroke {
            nib: Nib::Pen,
            color: InkColor::Rgb(0x00, 0xB0, 0x50),
            width: Width::Medium,
            points: vec![pos2(1.4, 0.2), pos2(1.5, 0.8)],
            force: Vec::new(),
            at: None,
        },
    ];
    let mut h = harness(480.0, 270.0, move |ui, _| {
        let slide = ui.max_rect();
        ui.add(InkLayer::new(slide, &strokes).laser(Some(pos2(1.2, 0.8)), 0));
    });
    h.snapshot("viewer_show_ink");
}

#[test]
fn blank_screen_snapshot() {
    let mut h = harness(320.0, 180.0, |ui, s| {
        let name = s.l10n.text(Key::message("viewer-command-white-screen"));
        ui.columns(2, |c| {
            c[0].add(BlankScreen::new(false, name.clone()));
            c[1].add(BlankScreen::new(true, name.clone()));
        });
    });
    h.snapshot("viewer_blank_screen");
}

#[test]
fn show_grid_snapshot() {
    let mut h = harness(1280.0, 720.0, |ui, s| {
        let texture = picture(ui, s).id();
        let heading = s.l10n.text(Key::message("viewer-show-all-title"));
        ShowGrid::new(heading, 0.5625)
            .slides(6, |i| {
                let n = i as u32 + 1;
                GridSlide {
                    picture: Some(texture),
                    label: match n == 4 {
                        true => s.l10n.text_with(
                            Key::message("viewer-show-all-hidden"),
                            &Args::new().number("number", f64::from(n)),
                        ),
                        false => s.l10n.number(f64::from(n), Some(0)),
                    },
                    hidden: n == 4,
                }
            })
            .current(Some(2))
            .show(ui);
    });
    h.get_by_label("3");
    h.snapshot("viewer_show_grid");
}

#[test]
fn show_menu_snapshot() {
    let mut h = harness(520.0, 520.0, |ui, s| {
        let pen = s.l10n.text(Key::message("viewer-command-pen"));
        let response = ui.add(ShowToolButton::new(&s.look, Icon::Pen, pen));
        let item = |command: Command, checked: Option<bool>| ShowMenuRow::Item {
            text: s.l10n.text(command.spec().label),
            shortcut: shortcut_text(&s.l10n, command, Notation::Mac),
            checked,
            enabled: true,
        };
        let rows = vec![
            item(Command::Pen, Some(true)),
            item(Command::Highlighter, Some(false)),
            item(Command::Eraser, Some(false)),
            ShowMenuRow::Separator,
            ShowMenuRow::Colors {
                text: s.l10n.text(Key::message("viewer-presenter-ink-color")),
                colors: [
                    "viewer-show-color-red",
                    "viewer-show-color-blue",
                    "viewer-show-color-green",
                    "viewer-show-color-yellow",
                    "viewer-show-color-black",
                    "viewer-show-color-white",
                ]
                .iter()
                .map(|k| s.l10n.text(Key::message(k)))
                .collect(),
                chosen: 0,
            },
            ShowMenuRow::Separator,
            item(Command::ClearInk, None),
            item(Command::PenOff, None),
        ];
        show_menu(&s.look, &response, &rows);
    });
    h.get_by_label("펜").click();
    h.run();
    h.snapshot("viewer_show_menu");
}

/// The presenter view's parts at the size the display they were read on gives them: the top
/// tools, the timer's text and buttons with 「일시 중지됨」, the time of day, the position with its
/// progress, 「이전」 off and 「다음」, a bottom tool on and off, the heading, notes and the line
/// for no notes, a separating line, the end of the show in the next slide's place, and strip
/// previews (the slide shown, a hidden one, one still drawn).
#[test]
fn presenter_parts_snapshot() {
    let mut h = harness(900.0, 420.0, |ui, s| {
        let texture = picture(ui, s).id();
        let t = |key: &'static str| s.l10n.text(Key::message(key));
        let look = &s.look;
        Surface::Presenter.frame(colors(ui)).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                ui.add(PresenterTool::new(look, Icon::DismissCircle, t("viewer-command-end-show"), 1.0));
                ui.add(PresenterTool::new(look, Icon::Info, s.l10n.text(VIEWER_COMMAND_SHORTCUTS__TIPS), 1.0));
                ui.add(
                    PresenterTool::new(look, Icon::ArrowSwap, t("viewer-command-swap-displays"), 1.0)
                        .enabled(false),
                );
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 18.0;
                ui.add(PresenterText::elapsed(clock(482.0), 1.0));
                let icon = vec2(20.0, 20.0);
                ui.add(PresenterButton::new(look, Icon::Play, t("viewer-command-resume-timer"), icon, 20.0).timer());
                ui.add(
                    PresenterButton::new(look, Icon::ArrowCounterclockwise, t("viewer-command-restart-timer"), icon, 20.0)
                        .timer(),
                );
                ui.add(PresenterText::paused(t("viewer-presenter-paused"), 1.0));
                ui.add(PresenterText::time_of_day(s.l10n.time_of_day(14, 40), 1.0));
            });
            ui.horizontal(|ui| {
                let tool = vec2(30.0, 35.0);
                ui.add(PresenterButton::new(look, Icon::Pen, t("viewer-command-pen"), tool, 28.0).tool().on(true));
                ui.add(PresenterButton::new(look, Icon::Cursor, t("viewer-command-laser"), tool, 28.0).tool());
                let step = vec2(19.0, 34.0);
                ui.add(
                    PresenterButton::new(look, Icon::ChevronLeft, t("viewer-command-previous"), step, 34.0)
                        .step()
                        .enabled(false),
                );
                ui.vertical(|ui| {
                    ui.add(PresenterText::position(
                        s.l10n.text_with(
                            Key::message("viewer-slide-position"),
                            &Args::new().number("number", 3.0).number("count", 5.0),
                        ),
                        1.0,
                    ));
                    ui.allocate_ui(vec2(110.0, 7.5), |ui| ui.add(PresenterProgress::new(0.6)));
                });
                ui.add(PresenterButton::new(look, Icon::ChevronRight, t("viewer-command-next"), step, 34.0).step());
                ui.add(
                    PresenterButton::new(look, Icon::FontIncrease, t("viewer-command-notes-larger"), vec2(20.0, 20.0), 20.0)
                        .notes_size(),
                );
            });
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(300.0);
                    ui.add(PresenterText::heading(t("viewer-presenter-next-heading"), 1.0));
                    ui.add(PresenterText::notes(
                        "매출은 신규 계약 34건이 이끌었다고 설명한다. 4분기 막대는 예상치이므로 회색으로 \
                         표시했다는 점을 말한다.",
                        22.0,
                    ));
                    ui.allocate_ui(vec2(300.0, 1.0), |ui| ui.add(PresenterLine));
                    ui.add(PresenterText::no_notes(t("viewer-notes-empty-message"), 22.0));
                });
                ui.allocate_ui(vec2(220.0, 124.0), |ui| {
                    ui.add(NextEnd::new(t("viewer-presenter-end-label"), 22.0))
                });
                let size = vec2(104.0, 58.5);
                let name = |n: &str| n.to_owned();
                ui.add(StripTile::new(Some(texture), size, s.l10n.number(1.0, Some(0)), name("1"), 1.0).current(true));
                ui.add(StripTile::new(Some(texture), size, s.l10n.number(2.0, Some(0)), name("2"), 1.0).hidden(true));
                ui.add(StripTile::new(None, size, s.l10n.number(3.0, Some(0)), name("3"), 1.0));
            });
        });
    });
    h.snapshot("viewer_presenter_parts");
}

/// A command's button in each place a bar puts one, on, plain and disabled: the toolbar with its
/// name and as its icon, the presenter view's dark tools, the status bar's segment and icon
/// button, and the reading view's button.
#[test]
fn command_buttons_snapshot() {
    let mut h = harness(760.0, 260.0, |ui, s| {
        let text = |id| s.l10n.text(Key::message(id));
        let keys = || Some(text("viewer-command-find"));
        let row = |ui: &mut Ui, place, icon, dark| {
            for (on, enabled) in [(true, true), (false, true), (false, false)] {
                ui.add(
                    CommandButton::new(&s.look, place, icon, text("viewer-command-normal"))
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
        Surface::Presenter.frame(colors(ui)).show(ui, |ui| {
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
    h.snapshot("viewer_command_buttons");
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
fn notes_view_snapshot() {
    let mut h = harness(640.0, 200.0, |ui, s| {
        let texture = picture(ui, s).id();
        let name = s.l10n.text(Key::message("viewer-notes-pane-name"));
        let empty = s.l10n.text(Key::message("viewer-notes-empty-message"));
        let select = colors(ui).select;
        let marks = vec![
            Highlight::boxed(
                DrawRect::new(20.0, 20.0, 60.0, 20.0),
                select.gamma_multiply(tokens::find::CURRENT_OPACITY),
            )
            .stroke(Stroke::new(tokens::find::CURRENT_OUTLINE, select)),
        ];
        ui.horizontal_top(|ui| {
            ui.allocate_ui(vec2(300.0, 160.0), |ui| {
                ui.add(NotesView::picture(
                    name.clone(),
                    texture,
                    vec2(160.0, 90.0),
                    0.75,
                    marks,
                ));
            });
            ui.allocate_ui(vec2(300.0, 160.0), |ui| {
                ui.add(NotesView::empty(name, empty))
            });
        });
    });
    h.snapshot("viewer_notes_view");
}

fn excerpt(before: &str, matched: &str, after: &str) -> SearchExcerpt {
    SearchExcerpt {
        before: before.to_owned(),
        matched: matched.to_owned(),
        after: after.to_owned(),
        cut_before: false,
        cut_after: true,
    }
}

#[test]
fn find_results_snapshot() {
    let mut h = harness(420.0, 260.0, |ui, s| {
        let l10n = &s.l10n;
        let place = |key: &'static str, n: f64| {
            l10n.text_with(Key::message(key), &Args::new().number("number", n))
        };
        let rows = vec![
            ResultRow {
                place: place("viewer-find-result-slide", 2.0),
                excerpt: excerpt("", "매출", " 412억 원, 전년 같은 분기보다"),
            },
            ResultRow {
                place: place("viewer-find-result-slide", 3.0),
                excerpt: excerpt("3분기 ", "매출", "은 신규 계약"),
            },
            ResultRow {
                place: place("viewer-find-result-notes", 3.0),
                excerpt: excerpt("", "매출", "은 신규 계약 34건이"),
            },
        ];
        let title = l10n.text_with(
            Key::message("viewer-find-results-title"),
            &Args::new().text("name", "매출").number("count", 3.0),
        );
        let name = l10n.text(Key::message("viewer-find-results-name"));
        Frame::new()
            .fill(Surface::Workspace.fill(colors(ui)))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                FindResults::new(&s.look, name, title, &rows, Some(1)).show(ui);
            });
    });
    h.snapshot("viewer_find_results");
}

#[test]
fn comments_list_snapshot() {
    let mut h = harness(320.0, 420.0, |ui, s| {
        let l10n = &s.l10n;
        let text = |key: &'static str| l10n.text(Key::message(key));
        let place = l10n.text_with(
            Key::message("viewer-slides-location"),
            &Args::new().number("number", 3.0).text("name", "매출"),
        );
        let cards = vec![
            ThreadCard {
                author: "박서연".to_owned(),
                initials: None,
                when: Some(l10n.number(2026.0, Some(0))),
                place: place.clone(),
                text: "412억은 결산 확정치인가요?".to_owned(),
                replies: vec![("김민준".to_owned(), None, "확정치입니다.".to_owned())],
                resolved: false,
            },
            ThreadCard {
                author: "최도윤".to_owned(),
                initials: Some("CD".to_owned()),
                when: None,
                place,
                text: "요약을 고쳐 주세요.".to_owned(),
                replies: Vec::new(),
                resolved: true,
            },
        ];
        Frame::new()
            .fill(Surface::Pane.fill(colors(ui)))
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                CommentsList::new(
                    &s.look,
                    text("viewer-comments-pane-name"),
                    text("viewer-comments-close"),
                    [
                        text("viewer-comments-previous"),
                        text("viewer-comments-next"),
                    ],
                    &cards,
                    Some(0),
                )
                .show(ui);
            });
    });
    h.snapshot("viewer_comments_list");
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
    let source = [
        include_str!("mod.rs"),
        include_str!("slide_tile.rs"),
        include_str!("panes.rs"),
        include_str!("show_layers.rs"),
        include_str!("show_bar.rs"),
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
