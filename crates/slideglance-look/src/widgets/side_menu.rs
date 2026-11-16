//! The backstage menu: the column left of the settings page (and of the editor's 파일 tab)
//! with a back row on top, a row for each section and separators between the groups of rows.

use egui::{
    FontFamily, Rect, Response, Role, Sense, Stroke, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};
use slideglance_l10n::ScreenText;

use super::line;
use crate::Look;
use crate::fonts::bold;
use crate::form::Metrics;
use crate::icons::{Icon, IconSize};
use crate::palette::colors;
use crate::tokens::LINE_WIDTH;
use crate::tokens::backstage::*;

/// One row or separator of a [`SideMenu`] below its back row.
#[derive(Clone, Debug)]
pub enum SideMenuEntry<T> {
    /// A row that chooses `T`, with its icon and name.
    Row(T, Icon, ScreenText),
    /// A line between two groups of rows.
    Separator,
}

/// What was pressed on a [`SideMenu`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SideMenuAnswer<T> {
    /// The back row.
    Back,
    /// The row that chooses `T`.
    Chosen(T),
}

/// The menu: the back row (a left chevron and its name), a separator, the entries in order.
/// The chosen row is white with a border of the accent colour at its left edge and its name in
/// bold; the others take the pointer-over colour under the pointer. Screen readers read the
/// rows as tabs, the chosen one selected, held by a tab list that covers them, named by
/// [`SideMenu::name`].
#[derive(Debug)]
pub struct SideMenu<'a, T> {
    look: &'a Look,
    back: ScreenText,
    entries: Vec<SideMenuEntry<T>>,
    chosen: Option<T>,
    name: Option<ScreenText>,
}

impl<'a, T: Copy + PartialEq> SideMenu<'a, T> {
    /// The menu whose back row is named `back`, with `entries` below it.
    #[must_use]
    pub fn new(look: &'a Look, back: ScreenText, entries: Vec<SideMenuEntry<T>>) -> Self {
        SideMenu {
            look,
            back,
            entries,
            chosen: None,
            name: None,
        }
    }

    /// Names the tab list that holds the rows, as a screen reader reads it.
    #[must_use]
    pub fn name(mut self, name: ScreenText) -> Self {
        self.name = Some(name);
        self
    }

    /// Marks the row that chooses `chosen`.
    #[must_use]
    pub fn chosen(mut self, chosen: T) -> Self {
        self.chosen = Some(chosen);
        self
    }

    /// Draws the menu as wide as `ui`, and answers the row pressed.
    pub fn show(self, ui: &mut Ui) -> Option<SideMenuAnswer<T>> {
        ui.spacing_mut().item_spacing.y = ROW_GAP;
        ui.add_space(MENU_PADDING - ROW_GAP);
        let shown = ui.scope_builder(UiBuilder::new(), |ui| self.rows(ui));
        // The rows' scope is the tab list: it holds them and covers them.
        let label = self
            .name
            .as_ref()
            .map_or_else(String::new, |n| n.as_str().to_owned());
        shown
            .response
            .widget_info(move || WidgetInfo::labeled(Role::TabList, true, label.clone()));
        shown.inner
    }

    /// The back row, a separator and the entries, one under another.
    fn rows(&self, ui: &mut Ui) -> Option<SideMenuAnswer<T>> {
        let mut answer = None;
        if self.row(ui, Icon::ChevronLeft, &self.back, false) {
            answer = Some(SideMenuAnswer::Back);
        }
        separator(ui);
        for entry in &self.entries {
            match entry {
                SideMenuEntry::Row(value, icon, name) => {
                    if self.row(ui, *icon, name, self.chosen == Some(*value)) {
                        answer = Some(SideMenuAnswer::Chosen(*value));
                    }
                }
                SideMenuEntry::Separator => {
                    separator(ui);
                }
            }
        }
        answer
    }

    fn row(&self, ui: &mut Ui, icon: Icon, name: &ScreenText, chosen: bool) -> bool {
        let family = if chosen {
            bold()
        } else {
            FontFamily::Proportional
        };
        let galley = line(ui, name, TEXT, family, colors(ui).ink);
        let side = f32::from(IconSize::S18.points());
        let height = (ROW_PADDING.1 * 2.0 + galley.size().y.max(side))
            .ceil()
            .max(Metrics::of(ui).min_target);
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
        if ui.is_rect_visible(rect) {
            if chosen {
                ui.painter().rect_filled(rect, 0.0, colors(ui).panel);
                let border = Rect::from_min_size(rect.min, vec2(CHOSEN_BORDER, rect.height()));
                ui.painter().rect_filled(border, 0.0, colors(ui).accent);
            } else if response.hovered() {
                ui.painter().rect_filled(rect, 0.0, colors(ui).hover);
            }
            // The chosen row's border takes space from its left padding, so the name stays
            // where it is.
            let left = rect.left() + ROW_PADDING.0;
            self.look.paint_icon(
                ui,
                icon,
                IconSize::S18,
                pos2(left, rect.center().y - side / 2.0),
                colors(ui).ink,
                true,
            );
            ui.painter().galley(
                pos2(
                    left + side + ICON_GAP,
                    rect.center().y - galley.size().y / 2.0,
                ),
                galley,
                colors(ui).ink,
            );
        }
        let label = name.as_str().to_owned();
        response.widget_info(move || WidgetInfo::selected(Role::Tab, true, chosen, label.clone()));
        response.clicked()
    }
}

/// The line between two groups of rows.
fn separator(ui: &mut Ui) -> Response {
    let (rect, response) = ui.allocate_exact_size(
        vec2(
            ui.available_width(),
            LINE_WIDTH + SEPARATOR_MARGIN.1 * 2.0 - 2.0 * ROW_GAP,
        ),
        Sense::hover(),
    );
    ui.painter().hline(
        rect.left() + SEPARATOR_MARGIN.0..=rect.right() - SEPARATOR_MARGIN.0,
        rect.center().y,
        Stroke::new(LINE_WIDTH, colors(ui).menu_separator),
    );
    response
}
