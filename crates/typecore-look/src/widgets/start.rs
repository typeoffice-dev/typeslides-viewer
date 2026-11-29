//! The start page and the recent list the viewer's start page and the editor's 「파일」 tab
//! share (viewer.md 「정보 쪽」 시작 쪽).

use egui::{
    CursorIcon, FontFamily, Popup, Rect, Response, Role, Sense, Stroke, Ui, Widget, WidgetInfo,
    pos2, vec2,
};
use typecore_l10n::{Localizer, ScreenText};

use super::menu::{MenuItem, MenuKind, menu_frame};
use super::page::info_page;
use super::{Button, line, line_within, name, table_cells, wrapped};
use crate::Look;
use crate::fonts::bold;
use crate::icons::{Icon, IconSize};
use crate::keys;
use crate::palette::colors;
use crate::tokens::page::{LIST_GAP, OPEN_GAP, TITLE_GAP};
use crate::tokens::recent::*;
use crate::tokens::{LINE_WIDTH, text};

/// What a recent entry is, which its row's icon shows (mockup `recentList`: `slide_text` for a
/// presentation folder, `document_text` for a PPTX file).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RecentKind {
    /// A presentation folder.
    #[default]
    Folder,
    /// A PPTX file, opened read-only.
    Pptx,
}

impl RecentKind {
    /// Its row's icon.
    #[must_use]
    pub fn icon(self) -> Icon {
        match self {
            RecentKind::Folder => Icon::SlideText,
            RecentKind::Pptx => Icon::DocumentText,
        }
    }
}

/// One presentation the user opened.
#[derive(Clone, Debug, PartialEq)]
pub struct RecentEntry {
    /// A presentation folder or a PPTX file.
    pub kind: RecentKind,
    /// Its name, as its author wrote it.
    pub name: String,
    /// Where it is: its folder or file, as the platform writes the path.
    pub location: String,
    /// When it was last changed, as the app writes it in the UI language (「오늘 오후 2:20」,
    /// 「어제」), when that is known.
    pub modified: Option<ScreenText>,
}

/// What the start page's user asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartAction {
    /// 「찾아보기…」: choose a folder or a PPTX file.
    Browse,
    /// A row of the recent list: open the entry at this index.
    Open(usize),
    /// The one item of a row's shortcut menu ([`StartPage::row_menu`]) on the entry at this
    /// index.
    RowMenu(usize),
    /// The new presentation row's button ([`StartPage::new_row`]).
    New,
}

/// What the recent list's user asked for on a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecentAction {
    /// The row was pressed: open the entry at this index.
    Open(usize),
    /// The item of the row's shortcut menu was chosen on the entry at this index.
    Menu(usize),
}

/// The recent list: 「최근 프레젠테이션」, 「위치」 and 「수정한 날짜」 over one row per entry, at
/// most [`RECENT_LIMIT`]; a press on a row asks to open it. With no entries it says so under
/// the headings (「뷰어 · 최근 목록 없음」). The date column is [`MODIFIED_COLUMN`] wide or as
/// wide as its longest date; a name or a location longer than its column ends in an ellipsis,
/// with the whole of it as the row's tooltip.
#[derive(Debug)]
pub struct RecentList<'a> {
    look: &'a Look,
    l10n: &'a Localizer,
    entries: &'a [RecentEntry],
    texts: &'a RecentTexts,
    row_menu: Option<ScreenText>,
}

/// The words of a recent list that name what the app opens, which the app gives: the heading of
/// the names' column (「최근 프레젠테이션」) and the sentence for an empty list.
#[derive(Clone, Debug)]
pub struct RecentTexts {
    pub title: ScreenText,
    pub none: ScreenText,
}

/// The words of a start page that name what the app opens: the drop hint beside 「찾아보기…」 and
/// the recent list's.
#[derive(Clone, Debug)]
pub struct StartTexts {
    pub hint: ScreenText,
    pub recent: RecentTexts,
}

impl<'a> RecentList<'a> {
    /// The list of `entries`, most recent first, its headings in `l10n`'s language and the
    /// app's words `texts`.
    #[must_use]
    pub fn new(
        look: &'a Look,
        l10n: &'a Localizer,
        entries: &'a [RecentEntry],
        texts: &'a RecentTexts,
    ) -> Self {
        RecentList {
            look,
            l10n,
            entries,
            texts,
            row_menu: None,
        }
    }

    /// Gives each row a shortcut menu, opened by a secondary click, of one item named `item`.
    #[must_use]
    pub fn row_menu(mut self, item: ScreenText) -> Self {
        self.row_menu = Some(item);
        self
    }

    /// Draws the list as wide as `ui`; the index of the row pressed.
    pub fn show(self, ui: &mut Ui) -> Option<usize> {
        match self.show_rows(ui) {
            Some(RecentAction::Open(index)) => Some(index),
            Some(RecentAction::Menu(_)) | None => None,
        }
    }

    /// Draws the list as wide as `ui`; what was asked for on a row: pressing it, or the item
    /// of its shortcut menu ([`RecentList::row_menu`]).
    pub fn show_rows(self, ui: &mut Ui) -> Option<RecentAction> {
        let width = ui.available_width();
        let entries = &self.entries[..self.entries.len().min(RECENT_LIMIT)];
        let modified_heading = self.l10n.text(keys::LOOK_RECENT_MODIFIED);
        let modified_column = entries
            .iter()
            .filter_map(|e| e.modified.as_ref())
            .chain([&modified_heading])
            .map(|m| {
                line(ui, m, text::LARGE, FontFamily::Proportional, colors(ui).ink)
                    .size()
                    .x
            })
            .fold(MODIFIED_COLUMN, f32::max);
        // The date column keeps its width; the name and the location, which are the
        // presentation's own words and end in an ellipsis, share what is left, the location
        // at most LOCATION_COLUMN, neither narrower than its heading.
        let heading_width = |text: &ScreenText| {
            line(
                ui,
                text,
                text::SMALL,
                FontFamily::Proportional,
                colors(ui).ink_2,
            )
            .size()
            .x
        };
        let shared =
            (width - ROW_PADDING.0 * 2.0 - ICON_COLUMN - modified_column - COLUMN_GAP * 3.0)
                .max(0.0);
        let name_min = heading_width(&self.texts.title);
        let location_column = (shared - name_min)
            .min(LOCATION_COLUMN)
            .max(heading_width(&self.l10n.text(keys::LOOK_RECENT_LOCATION)));
        let name_column = (shared - location_column).max(0.0);
        let columns = [
            ROW_PADDING.0 + ICON_COLUMN + COLUMN_GAP,
            ROW_PADDING.0 + ICON_COLUMN + COLUMN_GAP + name_column + COLUMN_GAP,
            ROW_PADDING.0
                + ICON_COLUMN
                + COLUMN_GAP
                + name_column
                + COLUMN_GAP
                + location_column
                + COLUMN_GAP,
        ];
        ui.spacing_mut().item_spacing.y = 0.0;
        let headings = [
            self.texts.title.clone(),
            self.l10n.text(keys::LOOK_RECENT_LOCATION),
            modified_heading,
        ];
        let heading_galleys: Vec<_> = headings
            .iter()
            .map(|h| {
                line(
                    ui,
                    h,
                    text::SMALL,
                    FontFamily::Proportional,
                    colors(ui).ink_2,
                )
            })
            .collect();
        let heading_height = heading_galleys
            .iter()
            .map(|g| g.size().y)
            .fold(0.0, f32::max)
            + ROW_PADDING.1 * 2.0
            + LINE_WIDTH;
        let (rect, heading) = ui.allocate_exact_size(vec2(width, heading_height), Sense::hover());
        for (galley, x) in heading_galleys.into_iter().zip(columns) {
            let at = pos2(rect.left() + x, rect.center().y - galley.size().y / 2.0);
            ui.painter().galley(at, galley, colors(ui).ink_2);
        }
        bottom_line(ui, rect);
        // Each heading is a column header of its own, over its column.
        let spans = column_spans(rect, &columns);
        let heading_cells: Vec<(Rect, &str)> = spans
            .iter()
            .zip(&headings)
            .map(|(span, h)| (*span, h.as_str()))
            .collect();
        table_cells(ui, heading.id, Role::ColumnHeader, &heading_cells);
        let mut opened = None;
        let icon_side = f32::from(IconSize::S20.points());
        if entries.is_empty() {
            let none = self.texts.none.clone();
            let galley = line(
                ui,
                &none,
                text::LARGE,
                FontFamily::Proportional,
                colors(ui).ink_2,
            );
            let size = vec2(width, galley.size().y + EMPTY_PADDING.1 * 2.0 + LINE_WIDTH);
            let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
            let at = pos2(
                rect.left() + EMPTY_PADDING.0,
                rect.center().y - galley.size().y / 2.0,
            );
            ui.painter().galley(at, galley, colors(ui).ink_2);
            bottom_line(ui, rect);
            name(&response, Role::Label, true, &none);
            return None;
        }
        for (index, entry) in entries.iter().enumerate() {
            let modified = entry.modified.as_ref().map_or("", ScreenText::as_str);
            let cells = [
                line_within(ui, &entry.name, text::LARGE, colors(ui).ink, name_column),
                line_within(
                    ui,
                    &entry.location,
                    text::LARGE,
                    colors(ui).ink,
                    location_column,
                ),
                line_within(ui, modified, text::LARGE, colors(ui).ink, modified_column),
            ];
            let cut = cells[0].elided || cells[1].elided;
            let height = cells.iter().map(|g| g.size().y).fold(icon_side, f32::max)
                + ROW_PADDING.1 * 2.0
                + LINE_WIDTH;
            let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
            let mut response = response.on_hover_cursor(CursorIcon::PointingHand);
            if cut {
                response = response.on_hover_text(format!("{}\n{}", entry.name, entry.location));
            }
            if response.hovered() {
                ui.painter().rect_filled(rect, 0.0, colors(ui).row_hover);
            }
            self.look.paint_icon(
                ui,
                entry.kind.icon(),
                IconSize::S20,
                pos2(
                    rect.left() + ROW_PADDING.0,
                    rect.center().y - icon_side / 2.0,
                ),
                colors(ui).ink,
                true,
            );
            for (galley, x) in cells.into_iter().zip(columns) {
                let at = pos2(rect.left() + x, rect.center().y - galley.size().y / 2.0);
                ui.painter().galley(at, galley, colors(ui).ink);
            }
            bottom_line(ui, rect);
            let label = entry.name.clone();
            response.widget_info(move || WidgetInfo::labeled(Role::Button, true, label.clone()));
            // The row's cells after its name, which names the row itself, are read as cells of
            // their columns.
            let texts = [entry.location.as_str(), modified];
            let row_cells: Vec<(Rect, &str)> = column_spans(rect, &columns)
                .into_iter()
                .skip(1)
                .zip(texts)
                .collect();
            table_cells(ui, response.id, Role::Cell, &row_cells);
            if response.clicked() {
                opened = Some(RecentAction::Open(index));
            }
            if let Some(item) = &self.row_menu {
                let menu =
                    Popup::context_menu(&response).frame(menu_frame(MenuKind::Light, colors(ui)));
                menu.show(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    if ui
                        .add(MenuItem::new(self.look, MenuKind::Light, item.clone()))
                        .clicked()
                    {
                        opened = Some(RecentAction::Menu(index));
                    }
                });
            }
        }
        opened
    }
}

/// The rectangles of the three columns starting at `columns` (from the row's left) in a row
/// `rect`, each reaching the next column's start or the row's end.
fn column_spans(rect: Rect, columns: &[f32; 3]) -> [Rect; 3] {
    let x = |i: usize| columns.get(i).map_or(rect.right(), |c| rect.left() + c);
    [0, 1, 2].map(|i| Rect::from_x_y_ranges(x(i)..=x(i + 1), rect.y_range()))
}

fn bottom_line(ui: &Ui, rect: Rect) {
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(LINE_WIDTH, colors(ui).line_soft),
    );
}

/// The start page: the window body when no presentation is open (「뷰어 · 프레젠테이션 없음」).
/// A white information page with the title 「열기」, 「찾아보기…」 and the drop hint, and the
/// recent list. A page of another app built on it gives its own title and, where that app makes
/// presentations, a new presentation button before 「찾아보기…」.
#[derive(Debug)]
pub struct StartPage<'a> {
    look: &'a Look,
    l10n: &'a Localizer,
    recent: &'a [RecentEntry],
    texts: &'a StartTexts,
    row_menu: Option<ScreenText>,
    hint: Option<ScreenText>,
    title: Option<ScreenText>,
    new_row: Option<ScreenText>,
}

impl<'a> StartPage<'a> {
    /// The page listing `recent`, in `l10n`'s language with the app's words `texts`.
    #[must_use]
    pub fn new(
        look: &'a Look,
        l10n: &'a Localizer,
        recent: &'a [RecentEntry],
        texts: &'a StartTexts,
    ) -> Self {
        StartPage {
            look,
            l10n,
            recent,
            texts,
            row_menu: None,
            hint: None,
            title: None,
            new_row: None,
        }
    }

    /// Titles the page `title` in place of 「열기」.
    #[must_use]
    pub fn title(mut self, title: ScreenText) -> Self {
        self.title = Some(title);
        self
    }

    /// Puts a primary button named `text`, with the add icon, before 「찾아보기…」, which then
    /// stands as a secondary button ([`StartAction::New`]).
    #[must_use]
    pub fn new_row(mut self, text: ScreenText) -> Self {
        self.new_row = Some(text);
        self
    }

    /// Says `hint` beside 「찾아보기…」 in place of the drop hint, for an app whose 「찾아보기…」
    /// opens something else or that takes no drop (the web editor).
    #[must_use]
    pub fn hint(mut self, hint: ScreenText) -> Self {
        self.hint = Some(hint);
        self
    }

    /// Gives each row of the recent list a shortcut menu of one item named `item`
    /// ([`StartAction::RowMenu`]).
    #[must_use]
    pub fn row_menu(mut self, item: ScreenText) -> Self {
        self.row_menu = Some(item);
        self
    }

    /// Draws the page over the whole of `ui`; what its user asked for.
    pub fn show(self, ui: &mut Ui) -> Option<StartAction> {
        info_page(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let title = self
                .title
                .clone()
                .unwrap_or_else(|| self.l10n.text(keys::LOOK_START_TITLE));
            title_label(ui, &title);
            ui.add_space(TITLE_GAP);
            let mut action = None;
            // The drop hint stands beside 「찾아보기…」 while it fits there on one line, and
            // under it, wrapped at the column, when it does not.
            let hint = self.hint.clone().unwrap_or_else(|| self.texts.hint.clone());
            let column = ui.available_width();
            let one_line = line(
                ui,
                &hint,
                text::BODY,
                FontFamily::Proportional,
                colors(ui).ink_2,
            );
            let browse_text = self.l10n.text(keys::LOOK_START_BROWSE);
            let browse = match self.new_row {
                Some(_) => Button::secondary(self.look, browse_text),
                None => Button::primary(self.look, browse_text),
            }
            .icon(Icon::FolderOpen)
            .large();
            let new = self
                .new_row
                .clone()
                .map(|text| Button::primary(self.look, text).icon(Icon::Add).large());
            let buttons =
                browse.size(ui).x + new.as_ref().map_or(0.0, |new| new.size(ui).x + OPEN_GAP);
            let beside = buttons + OPEN_GAP + one_line.size().x <= column;
            let draw_hint = |ui: &mut Ui| {
                let galley = if beside {
                    one_line.clone()
                } else {
                    wrapped(ui, &hint, text::BODY, colors(ui).ink_2, column)
                };
                let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
                ui.painter().galley(rect.min, galley, colors(ui).ink_2);
                name(&response, Role::Label, true, &hint);
            };
            let several = new.is_some();
            let buttons = |ui: &mut Ui| {
                if let Some(new) = new
                    && new.ui(ui).clicked()
                {
                    action = Some(StartAction::New);
                }
                if browse.ui(ui).clicked() {
                    action = Some(StartAction::Browse);
                }
            };
            if beside {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = OPEN_GAP;
                    buttons(ui);
                    draw_hint(ui);
                });
            } else {
                if several {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = OPEN_GAP;
                        buttons(ui);
                    });
                } else {
                    buttons(ui);
                }
                ui.add_space(OPEN_GAP);
                draw_hint(ui);
            }
            ui.add_space(LIST_GAP);
            let mut list = RecentList::new(self.look, self.l10n, self.recent, &self.texts.recent);
            if let Some(item) = self.row_menu {
                list = list.row_menu(item);
            }
            match list.show_rows(ui) {
                Some(RecentAction::Open(index)) => action = Some(StartAction::Open(index)),
                Some(RecentAction::Menu(index)) => action = Some(StartAction::RowMenu(index)),
                None => {}
            }
            action
        })
    }
}

fn title_label(ui: &mut Ui, title: &ScreenText) -> Response {
    let galley = line(ui, title, text::PAGE_TITLE, bold(), colors(ui).ink);
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
    ui.painter().galley(rect.min, galley, colors(ui).ink);
    name(&response, Role::Label, true, title);
    response
}
