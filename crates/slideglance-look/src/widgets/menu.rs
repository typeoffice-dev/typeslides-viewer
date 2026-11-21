//! Popovers and menus: the light one of the window (viewer.md 「위젯」 팝오버와 메뉴) and the
//! dark one of the presenter view and the show controls (viewer.md 「치수」 발표자 보기 · 메뉴).

use std::mem;

use egui::containers::menu::{MenuConfig, SubMenu};
use egui::style::StyleModifier;
use egui::{
    Color32, CornerRadius, FontFamily, Frame, Popup, Response, Role, Sense, Stroke, Ui, Widget,
    WidgetInfo, pos2, vec2,
};
use slideglance_l10n::ScreenText;

use super::{line, name};
use crate::Look;
use crate::fonts::bold;
use crate::form;
use crate::icons::{Icon, IconSize};
use crate::palette::{Palette, colors, colors_of};
use crate::tokens::{LINE_WIDTH, dark_menu, menu, popover, text};

/// Which menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuKind {
    /// White, with a `#D0D0D0` border and a corner radius of 8.
    #[default]
    Light,
    /// `#2B2B2B`, with a `#3D3D3D` border, a corner radius of 10 and 13 point names.
    Dark,
}

struct Metrics {
    text: f32,
    shortcut: f32,
    padding: (f32, f32),
    min_width: f32,
    ink: Color32,
    faint: Color32,
    hover: Color32,
    separator: Color32,
    separator_margin: f32,
}

impl MenuKind {
    /// The sizes of a menu of this kind in `ui`'s form: at the touch sizes its rows' names are
    /// larger or smaller than the pointer's to fit their 44 point rows (mockup `.vk-win
    /// .popmenu.vk-menu`, `.vk-full .vk-menu.popmenu`).
    fn metrics_in(self, ui: &Ui) -> Metrics {
        let mut m = self.metrics(colors(ui));
        if form::Metrics::of(ui).touch() {
            match self {
                MenuKind::Light => {
                    m.text = menu::TOUCH_LIGHT_TEXT;
                    m.padding.0 = menu::TOUCH_LIGHT_PADDING;
                }
                MenuKind::Dark => {
                    m.text = menu::TOUCH_DARK_TEXT;
                    m.shortcut = menu::TOUCH_DARK_SHORTCUT;
                    m.padding.0 = menu::TOUCH_DARK_PADDING;
                    m.min_width = menu::TOUCH_DARK_MIN_WIDTH;
                }
            }
        }
        m
    }

    /// The size of a row's name in a menu of this kind in `ui`'s form.
    #[must_use]
    pub fn text_size(self, ui: &Ui) -> f32 {
        self.metrics_in(ui).text
    }

    /// The colour of a row's name in a menu of this kind in `ui`'s form.
    #[must_use]
    pub fn text_color(self, ui: &Ui) -> Color32 {
        self.metrics_in(ui).ink
    }

    /// The space a row keeps around its content, across and down, in `ui`'s form.
    #[must_use]
    pub fn padding(self, ui: &Ui) -> (f32, f32) {
        self.metrics_in(ui).padding
    }

    fn metrics(self, p: &Palette) -> Metrics {
        match self {
            // Rows and separators: mockup `.vw-ddm div`, `.popmenu hr`, `.popmenu small`.
            MenuKind::Light => Metrics {
                text: text::BODY,
                shortcut: text::MENU_SHORTCUT,
                padding: menu::LIGHT_PADDING,
                min_width: menu::LIGHT_MIN_WIDTH,
                ink: p.ink,
                faint: p.ink_3,
                hover: p.menu_hover,
                separator: p.line_soft,
                separator_margin: menu::LIGHT_SEPARATOR_MARGIN,
            },
            // viewer.md 「치수」 발표자 보기 · 메뉴; the separator's margin is the mockup's
            // `.vw-menu hr`.
            MenuKind::Dark => Metrics {
                text: text::DARK_MENU,
                shortcut: text::DARK_MENU_SHORTCUT,
                padding: menu::DARK_PADDING,
                min_width: menu::DARK_MIN_WIDTH,
                ink: dark_menu::TEXT,
                faint: dark_menu::SHORTCUT,
                hover: dark_menu::BORDER,
                separator: dark_menu::BORDER,
                separator_margin: menu::DARK_SEPARATOR_MARGIN,
            },
        }
    }
}

/// The frame of a popover or menu of `kind`: its fill, border, corner, shadow and the space
/// above and below its rows (mockup `.vw-ddm` and `.vw-menu`).
pub fn menu_frame(kind: MenuKind, p: &Palette) -> Frame {
    match kind {
        MenuKind::Light => Frame::new()
            .fill(p.panel)
            .stroke(Stroke::new(LINE_WIDTH, p.popover_border))
            .corner_radius(CornerRadius::same(popover::RADIUS))
            .shadow(popover::SHADOW)
            .inner_margin(popover::MARGIN),
        MenuKind::Dark => Frame::new()
            .fill(dark_menu::FILL)
            .stroke(Stroke::new(LINE_WIDTH, dark_menu::BORDER))
            .corner_radius(CornerRadius::same(menu::DARK_RADIUS))
            .shadow(menu::DARK_SHADOW)
            .inner_margin(menu::DARK_MARGIN),
    }
}

/// The horizontal line between groups of menu rows (viewer.md 「위젯」 구분선).
pub fn menu_separator(ui: &mut Ui, kind: MenuKind) -> Response {
    let m = kind.metrics_in(ui);
    // As wide as the rows above it, or the whole menu when it lays its rows out justified.
    let width = if ui.layout().horizontal_justify() {
        ui.available_width()
    } else {
        ui.min_rect().width().max(m.min_width)
    };
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, 1.0 + m.separator_margin * 2.0), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(LINE_WIDTH, m.separator),
    );
    response
}

/// The name of a group of menu rows, standing over the group's first row (a 재질 list's
/// 「기본」 · 「특수 효과」 · 「반투명」): drawn in the menu's faint ink and bold, not pressed, not
/// reached by the keyboard, and read by screen readers as a heading named `text`.
pub fn menu_heading(ui: &mut Ui, kind: MenuKind, text: &ScreenText) -> Response {
    let m = kind.metrics_in(ui);
    let galley = line(ui, text, m.text, bold(), m.faint);
    let mut width = (m.padding.0 * 2.0 + galley.size().x).max(m.min_width);
    if ui.layout().horizontal_justify() {
        width = width.max(ui.available_width());
    }
    let height = m.padding.1 * 2.0 + galley.size().y;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().galley(
            pos2(
                rect.left() + m.padding.0,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            m.faint,
        );
    }
    let label = text.as_str().to_string();
    response.widget_info(move || WidgetInfo::labeled(Role::Heading, true, label.clone()));
    response
}

/// The light menu a secondary click on `response` opens at the pointer (viewer.md 「위젯」
/// 바로 가기 메뉴; mockup `.vw-ddm`), a row for each of `rows` with its shortcut, a disabled
/// row drawn faint. Escape or a press outside closes it, as a pressed row does. Answers the
/// index of the row pressed this frame.
pub fn context_menu(look: &Look, response: &Response, rows: &[ContextRow]) -> Option<usize> {
    let items: Vec<ContextItem<usize>> = rows
        .iter()
        .enumerate()
        .map(|(i, row)| ContextItem::row(i, row.clone()))
        .collect();
    context_menu_items(look, response, &items)
}

/// An entry of a shortcut menu drawn by [`context_menu_items`]: a row the app names by `id`,
/// a line between groups of rows, or a row that opens a submenu of its own entries while the
/// pointer rests on it (mockup `mi(.., { k: "›" })`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContextItem<R> {
    /// A row; pressing it answers `id`.
    Row {
        id: R,
        row: ContextRow,
        icon: Option<Icon>,
    },
    /// The line between two groups of rows.
    Separator,
    /// A row that opens `items`; its own `shortcut` is not drawn (the chevron stands there).
    Submenu {
        row: ContextRow,
        icon: Option<Icon>,
        items: Vec<ContextItem<R>>,
    },
}

impl<R> ContextItem<R> {
    /// The row `row` answering `id`, without an icon.
    #[must_use]
    pub fn row(id: R, row: ContextRow) -> Self {
        ContextItem::Row {
            id,
            row,
            icon: None,
        }
    }
}

/// The light menu a secondary click on `response` opens at the pointer, holding `items`: rows,
/// lines between groups and submenus. Answers the `id` of the row pressed, in the menu or in one
/// of its submenus. A line at the start or the end of a menu, or next to another, is not drawn.
pub fn context_menu_items<R: Copy>(
    look: &Look,
    response: &Response,
    items: &[ContextItem<R>],
) -> Option<R> {
    let frame = menu_frame(MenuKind::Light, colors_of(&response.ctx));
    let mut pressed = None;
    Popup::context_menu(response).frame(frame).show(|ui| {
        pressed = menu_entries(look, ui, items);
    });
    pressed
}

/// Draws `items` as the rows of the menu `ui` stands in; the `id` of the row pressed.
fn menu_entries<R: Copy>(look: &Look, ui: &mut Ui, items: &[ContextItem<R>]) -> Option<R> {
    ui.spacing_mut().item_spacing.y = 0.0;
    // A menu with an icon on any row keeps the icon's place on every row (mockup `mi("", ..)`).
    let icons = items.iter().any(|i| {
        matches!(
            i,
            ContextItem::Row { icon: Some(_), .. } | ContextItem::Submenu { icon: Some(_), .. }
        )
    });
    let mut pressed = None;
    let mut line = false;
    let mut drawn = false;
    for item in items {
        if matches!(item, ContextItem::Separator) {
            line = drawn;
            continue;
        }
        if mem::take(&mut line) {
            menu_separator(ui, MenuKind::Light);
        }
        drawn = true;
        match item {
            ContextItem::Separator => {}
            ContextItem::Row { id, row, icon } => {
                let mut entry = MenuItem::new(look, MenuKind::Light, row.text.clone())
                    .enabled(row.enabled)
                    .reason(row.reason.clone());
                if let Some(s) = &row.shortcut {
                    entry = entry.shortcut(s.clone());
                }
                entry = match icon {
                    Some(i) => entry.icon(*i),
                    None if icons => entry.icon_place(),
                    None => entry,
                };
                if ui.add(entry).clicked() {
                    pressed = Some(*id);
                    // A row pressed by a screen reader is no pointer click: close the menu here.
                    ui.close();
                }
            }
            ContextItem::Submenu { row, icon, items } => {
                let mut entry = MenuItem::new(look, MenuKind::Light, row.text.clone())
                    .enabled(row.enabled)
                    .reason(row.reason.clone())
                    .submenu();
                entry = match icon {
                    Some(i) => entry.icon(*i),
                    None if icons => entry.icon_place(),
                    None => entry,
                };
                let opener = ui.add(entry);
                if row.enabled {
                    light_submenu(ui, &opener, |ui| {
                        if let Some(id) = menu_entries(look, ui, items) {
                            pressed = Some(id);
                            ui.close();
                        }
                    });
                }
            }
        }
    }
    pressed
}

/// Opens the submenu of the light menu's row `opener` (a [`MenuItem`] made a submenu row)
/// while the pointer is on it or on the submenu, drawing `add` in it; what `add` answered in a
/// frame it was drawn. A menu an app draws row by row (a ribbon colour button's) opens its
/// submenus through it, so every submenu has the light menu's frame.
pub fn light_submenu<R>(
    ui: &mut Ui,
    opener: &Response,
    add: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let config = MenuConfig::default().style(light_menu_style(colors(ui)));
    SubMenu::new()
        .config(config)
        .show(ui, opener, add)
        .map(|shown| shown.inner)
}

/// The style a submenu of the light menu is drawn in: egui frames a submenu from its style,
/// so its fill, border, corner, shadow and margin are those of [`menu_frame`]'s light menu.
fn light_menu_style(p: &Palette) -> StyleModifier {
    let (fill, border) = (p.panel, p.popover_border);
    StyleModifier::new(move |style| {
        style.visuals.window_fill = fill;
        style.visuals.window_stroke = Stroke::new(LINE_WIDTH, border);
        style.visuals.menu_corner_radius = CornerRadius::same(popover::RADIUS);
        style.visuals.popup_shadow = popover::SHADOW;
        style.spacing.menu_margin = popover::MARGIN;
    })
}

/// A row of a [`context_menu`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextRow {
    pub text: ScreenText,
    pub shortcut: Option<ScreenText>,
    pub enabled: bool,
    /// Why the row is disabled, shown under the pointer; none for a row the app gives no
    /// reason for.
    pub reason: Option<ScreenText>,
}

/// A menu row: an optional icon, its name and its shortcut at the right end.
#[derive(Debug)]
pub struct MenuItem<'a> {
    look: &'a Look,
    kind: MenuKind,
    text: ScreenText,
    icon: Option<Icon>,
    shortcut: Option<ScreenText>,
    checked: Option<bool>,
    enabled: bool,
    reason: Option<ScreenText>,
    submenu: bool,
    icon_place: bool,
}

impl<'a> MenuItem<'a> {
    /// The row `text` of a `kind` menu.
    #[must_use]
    pub fn new(look: &'a Look, kind: MenuKind, text: ScreenText) -> Self {
        MenuItem {
            look,
            kind,
            text,
            icon: None,
            shortcut: None,
            checked: None,
            enabled: true,
            reason: None,
            submenu: false,
            icon_place: false,
        }
    }

    /// Keeps the place of an icon before the name of a row drawn without one, so its name lines
    /// up under the names of the rows of its menu that have icons.
    #[must_use]
    pub fn icon_place(mut self) -> Self {
        self.icon_place = true;
        self
    }

    /// Makes the row open a submenu: a chevron stands at its right end in place of a shortcut.
    #[must_use]
    pub fn submenu(mut self) -> Self {
        self.submenu = true;
        self.shortcut = None;
        self
    }

    /// Draws `icon` before the name.
    #[must_use]
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Shows `shortcut` at the right end: the command's key as the command list writes it
    /// (「⌘P」, 「Esc」).
    #[must_use]
    pub fn shortcut(mut self, shortcut: ScreenText) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    /// Makes the row one of a choice: the chosen row (`true`) shows a check mark before its name
    /// in bold, the others keep the space blank so the names line up (mockup `.vw-ddm div.on`).
    #[must_use]
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    /// Whether the row can be pressed; a disabled row draws faint.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Why a disabled row cannot be pressed, shown under the pointer while it rests on the
    /// row (mockup 「흐린 명령의 이유」).
    #[must_use]
    pub fn reason(mut self, reason: Option<ScreenText>) -> Self {
        self.reason = reason;
        self
    }
}

impl Widget for MenuItem<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let m = self.kind.metrics_in(ui);
        let ink = if self.enabled { m.ink } else { m.faint };
        let family = match self.checked {
            Some(true) => bold(),
            _ => FontFamily::Proportional,
        };
        let galley = line(ui, &self.text, m.text, family, ink);
        let shortcut = self
            .shortcut
            .as_ref()
            .map(|s| line(ui, s, m.shortcut, FontFamily::Proportional, m.faint));
        // At the touch sizes the checked row is filled in place of its checkmark, and no row
        // keeps the checkmark's place (mockup `.vk-full .vk-menu.popmenu`).
        let touch = form::Metrics::of(ui).touch();
        let icon = match (self.kind, touch) {
            (MenuKind::Dark, true) => IconSize::S20,
            _ => IconSize::S16,
        };
        let mark = match touch {
            true => None,
            false => self.checked.map(|_| Icon::Checkmark),
        };
        let icon_width = match self.icon.or(mark).is_some() || self.icon_place {
            true => f32::from(icon.points()) + menu::ICON_GAP,
            false => 0.0,
        };
        let chevron = f32::from(IconSize::S16.points());
        let shortcut_width = match (&shortcut, self.submenu) {
            (Some(g), _) => menu::SHORTCUT_GAP + g.size().x,
            (None, true) => menu::SHORTCUT_GAP + chevron,
            (None, false) => 0.0,
        };
        let content = m.padding.0 * 2.0 + icon_width + galley.size().x + shortcut_width;
        // A row is as wide as the widest row of its menu when the menu lays its rows out
        // justified, as egui's menus do.
        let mut width = content.max(m.min_width);
        if ui.layout().horizontal_justify() {
            width = width.max(ui.available_width());
        }
        let height = (m.padding.1 * 2.0 + galley.size().y).max(form::Metrics::of(ui).min_target);
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
        if ui.is_rect_visible(rect) {
            let filled = touch && self.checked == Some(true);
            if (self.enabled && response.hovered()) || filled {
                ui.painter().rect_filled(rect, 0.0, m.hover);
            }
            let mut x = rect.left() + m.padding.0;
            if let Some(i) = self.icon.or(mark.filter(|_| self.checked == Some(true))) {
                let side = f32::from(icon.points());
                self.look.paint_icon(
                    ui,
                    i,
                    icon,
                    pos2(x, rect.center().y - side / 2.0),
                    m.ink,
                    self.enabled,
                );
            }
            // A row with an icon place keeps it whether the icon is drawn or not, so an
            // unchecked row's name stands under the checked one's (mockup `.vw-ddm div > i`).
            x += icon_width;
            ui.painter().galley(
                pos2(x, rect.center().y - galley.size().y / 2.0),
                galley,
                ink,
            );
            if let Some(g) = shortcut {
                let at = pos2(
                    rect.right() - m.padding.0 - g.size().x,
                    rect.center().y - g.size().y / 2.0,
                );
                ui.painter().galley(at, g, m.faint);
            }
            if self.submenu {
                let at = pos2(
                    rect.right() - m.padding.0 - chevron,
                    rect.center().y - chevron / 2.0,
                );
                self.look.paint_icon(
                    ui,
                    Icon::ChevronRight,
                    IconSize::S16,
                    at,
                    m.faint,
                    self.enabled,
                );
            }
        }
        match self.checked {
            Some(checked) => {
                let label = self.text.as_str().to_owned();
                response.widget_info(move || {
                    WidgetInfo::selected(Role::MenuItemRadio, self.enabled, checked, label.clone())
                });
            }
            None => name(&response, Role::Button, self.enabled, &self.text),
        }
        match (self.enabled, self.reason) {
            (false, Some(reason)) => why_disabled(response, reason),
            _ => response,
        }
    }
}

/// `response` of a disabled control, telling `reason` under the pointer and to a screen reader
/// (the node's description): a disabled control senses hover only, so the tip shows while the
/// pointer rests on it. Every dimmed control of either app that knows why it is dimmed tells it
/// through this.
pub fn why_disabled(response: Response, reason: ScreenText) -> Response {
    response.on_hover_text(reason.as_str())
}
