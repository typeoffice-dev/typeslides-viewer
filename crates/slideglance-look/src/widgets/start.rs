//! The start page and the recent list the viewer's start page and the editor's 「파일」 tab
//! share (viewer.md 「정보 쪽」 시작 쪽).

use egui::{CursorIcon, FontFamily, Rect, Response, Role, Sense, Stroke, Ui, Widget, pos2, vec2};
use slideglance_l10n::{Localizer, ScreenText};

use super::page::info_page;
use super::{Button, line, line_within, name};
use crate::Look;
use crate::fonts::bold;
use crate::icons::{Icon, IconSize};
use crate::keys;
use crate::tokens::page::{LIST_GAP, OPEN_GAP, TITLE_GAP};
use crate::tokens::recent::*;
use crate::tokens::{INK, INK_2, LINE_SOFT, LINE_WIDTH, ROW_HOVER, text};

/// One presentation the user opened.
#[derive(Clone, Debug, PartialEq)]
pub struct RecentEntry {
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
}

/// The recent list: 「최근 프레젠테이션」, 「위치」 and 「수정한 날짜」 over one row per entry, at
/// most [`RECENT_LIMIT`]; a press on a row asks to open it.
#[derive(Debug)]
pub struct RecentList<'a> {
    look: &'a Look,
    l10n: &'a Localizer,
    entries: &'a [RecentEntry],
}

impl<'a> RecentList<'a> {
    /// The list of `entries`, most recent first, its headings in `l10n`'s language.
    #[must_use]
    pub fn new(look: &'a Look, l10n: &'a Localizer, entries: &'a [RecentEntry]) -> Self {
        RecentList {
            look,
            l10n,
            entries,
        }
    }

    /// Draws the list as wide as `ui`; the index of the row pressed.
    pub fn show(self, ui: &mut Ui) -> Option<usize> {
        let width = ui.available_width();
        let name_column = (width
            - ROW_PADDING.0 * 2.0
            - ICON_COLUMN
            - LOCATION_COLUMN
            - MODIFIED_COLUMN
            - COLUMN_GAP * 3.0)
            .max(0.0);
        let columns = [
            ROW_PADDING.0 + ICON_COLUMN + COLUMN_GAP,
            ROW_PADDING.0 + ICON_COLUMN + COLUMN_GAP + name_column + COLUMN_GAP,
            ROW_PADDING.0
                + ICON_COLUMN
                + COLUMN_GAP
                + name_column
                + COLUMN_GAP
                + LOCATION_COLUMN
                + COLUMN_GAP,
        ];
        ui.spacing_mut().item_spacing.y = 0.0;
        let headings = [
            self.l10n.text(keys::LOOK_RECENT_TITLE),
            self.l10n.text(keys::LOOK_RECENT_LOCATION),
            self.l10n.text(keys::LOOK_RECENT_MODIFIED),
        ];
        let heading_galleys: Vec<_> = headings
            .iter()
            .map(|h| line(ui, h, text::SMALL, FontFamily::Proportional, INK_2))
            .collect();
        let heading_height = heading_galleys
            .iter()
            .map(|g| g.size().y)
            .fold(0.0, f32::max)
            + ROW_PADDING.1 * 2.0;
        let (rect, heading) = ui.allocate_exact_size(vec2(width, heading_height), Sense::hover());
        for (galley, x) in heading_galleys.into_iter().zip(columns) {
            let at = pos2(rect.left() + x, rect.center().y - galley.size().y / 2.0);
            ui.painter().galley(at, galley, INK_2);
        }
        bottom_line(ui, rect);
        name(&heading, Role::Label, true, &headings[0]);
        let mut opened = None;
        let icon_side = f32::from(IconSize::S20.points());
        for (index, entry) in self.entries.iter().take(RECENT_LIMIT).enumerate() {
            let modified = entry.modified.as_ref().map_or("", ScreenText::as_str);
            let cells = [
                line_within(ui, &entry.name, text::LARGE, INK, name_column),
                line_within(ui, &entry.location, text::LARGE, INK, LOCATION_COLUMN),
                line_within(ui, modified, text::LARGE, INK, MODIFIED_COLUMN),
            ];
            let height =
                cells.iter().map(|g| g.size().y).fold(icon_side, f32::max) + ROW_PADDING.1 * 2.0;
            let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
            let response = response.on_hover_cursor(CursorIcon::PointingHand);
            if response.hovered() {
                ui.painter().rect_filled(rect, 0.0, ROW_HOVER);
            }
            self.look.paint_icon(
                ui,
                Icon::SlideText,
                IconSize::S20,
                pos2(
                    rect.left() + ROW_PADDING.0,
                    rect.center().y - icon_side / 2.0,
                ),
                INK,
                true,
            );
            for (galley, x) in cells.into_iter().zip(columns) {
                let at = pos2(rect.left() + x, rect.center().y - galley.size().y / 2.0);
                ui.painter().galley(at, galley, INK);
            }
            bottom_line(ui, rect);
            let label = entry.name.clone();
            response
                .widget_info(move || egui::WidgetInfo::labeled(Role::Button, true, label.clone()));
            if response.clicked() {
                opened = Some(index);
            }
        }
        opened
    }
}

fn bottom_line(ui: &Ui, rect: Rect) {
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(LINE_WIDTH, LINE_SOFT),
    );
}

/// The start page: the window body when no presentation is open (「뷰어 · 프레젠테이션 없음」).
/// A white information page with the title 「열기」, 「찾아보기…」 and the drop hint, and the
/// recent list.
#[derive(Debug)]
pub struct StartPage<'a> {
    look: &'a Look,
    l10n: &'a Localizer,
    recent: &'a [RecentEntry],
}

impl<'a> StartPage<'a> {
    /// The page listing `recent`, in `l10n`'s language.
    #[must_use]
    pub fn new(look: &'a Look, l10n: &'a Localizer, recent: &'a [RecentEntry]) -> Self {
        StartPage { look, l10n, recent }
    }

    /// Draws the page over the whole of `ui`; what its user asked for.
    pub fn show(self, ui: &mut Ui) -> Option<StartAction> {
        info_page(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let title = self.l10n.text(keys::LOOK_START_TITLE);
            title_label(ui, &title);
            ui.add_space(TITLE_GAP);
            let mut action = None;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = OPEN_GAP;
                let browse = Button::primary(self.look, self.l10n.text(keys::LOOK_START_BROWSE))
                    .icon(Icon::FolderOpen)
                    .large()
                    .ui(ui);
                if browse.clicked() {
                    action = Some(StartAction::Browse);
                }
                let hint = self.l10n.text(keys::LOOK_START_DROP);
                let galley = line(ui, &hint, text::BODY, FontFamily::Proportional, INK_2);
                let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
                ui.painter().galley(rect.min, galley, INK_2);
                name(&response, Role::Label, true, &hint);
            });
            ui.add_space(LIST_GAP);
            if let Some(index) = RecentList::new(self.look, self.l10n, self.recent).show(ui) {
                action = Some(StartAction::Open(index));
            }
            action
        })
    }
}

fn title_label(ui: &mut Ui, title: &ScreenText) -> Response {
    let galley = line(ui, title, text::PAGE_TITLE, bold(), INK);
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
    ui.painter().galley(rect.min, galley, INK);
    name(&response, Role::Label, true, title);
    response
}
