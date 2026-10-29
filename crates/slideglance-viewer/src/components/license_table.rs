//! The open-source license table: name, license and where used, one row for each entry, and
//! the full text of the license under the row pressed (mockup `.vw-lic`).
//!
//! The table can hold hundreds of rows, so it draws only the rows in view: every row has one
//! height, and the one open row adds the height of its text.

use std::sync::Arc;

use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Color32, FontFamily, FontId, Galley, Rect, Response, Role, ScrollArea, Sense, Ui, WidgetInfo,
    pos2, vec2,
};
use slideglance_l10n::ScreenText;
use slideglance_look::palette::colors;
use slideglance_look::tokens::table::*;
use slideglance_look::tokens::{LINE_WIDTH, text};
use slideglance_look::widgets::table_cells;

/// One row of the table. The name, license and use are shown as written or as the app wrote
/// them; a row cut short at the column's end shows all of it as its tooltip.
#[derive(Clone, Debug)]
pub(crate) struct LicenseRow {
    /// The material's name with its version.
    pub name: String,
    /// Its license expression.
    pub license: String,
    /// What it is used for; the row of the other libraries says none.
    pub used_by: Option<ScreenText>,
}

/// The table, drawn from the texts it is given.
pub(crate) struct LicenseTable<'a> {
    /// The headers of the three columns.
    pub headers: [ScreenText; 3],
    pub rows: &'a [LicenseRow],
    /// What the open row shows when its entry has no license text.
    pub no_text: ScreenText,
}

impl LicenseTable<'_> {
    /// Draws the table in a scrolled area filling `ui`. `open` is the row whose license text
    /// is shown; `text_of` gives the text of the row at an index, `None` when it has none.
    /// Pressing a row opens it and pressing the open row closes it.
    pub(crate) fn show<'t>(
        self,
        ui: &mut Ui,
        open: &mut Option<usize>,
        text_of: impl Fn(usize) -> Option<&'t str>,
    ) {
        let font = FontId::new(TEXT, FontFamily::Proportional);
        let line = ui.ctx().fonts_mut(|f| f.row_height(&font));
        let row_height = ROW_PADDING * 2.0 + line;
        let header_height = HEADER_PADDING * 2.0 + line;
        let width = ui.available_width();
        let columns = Columns::of(width);
        let bodies = open.map(|index| {
            let shown = match text_of(index) {
                Some(license) => license.to_owned(),
                None => self.no_text.as_str().to_owned(),
            };
            let galley = ui.painter().layout(
                shown,
                FontId::new(text::SMALL, FontFamily::Proportional),
                colors(ui).ink_2,
                width - CELL_PADDING * 4.0,
            );
            (index, galley)
        });
        let body_height = bodies
            .as_ref()
            .map_or(0.0, |(_, g)| g.size().y + CELL_PADDING * 2.0);
        // The header stays above the rows that scroll.
        let (header, _) = ui.allocate_exact_size(vec2(width, header_height), Sense::hover());
        columns.paint_header(ui, header, &self.headers, &font);
        ScrollArea::vertical()
            .id_salt("slideglance-viewer-licenses")
            .auto_shrink(false)
            .show_viewport(ui, |ui, view| {
                let total = self.rows.len() as f32 * row_height + body_height;
                ui.set_height(total);
                let top = ui.max_rect().top();
                // The rows below the open one stand its text's height lower, so the first row in
                // view is looked for that much higher; the open row itself is drawn whenever its
                // text is in view.
                let first = ((view.top() - body_height) / row_height).floor().max(0.0) as usize;
                let last = ((view.bottom() / row_height).ceil() as usize + 1).min(self.rows.len());
                let open_in_view = bodies.as_ref().and_then(|(index, _)| {
                    let (start, end) = (
                        *index as f32 * row_height,
                        (*index as f32 + 1.0) * row_height + body_height,
                    );
                    (end > view.top() && start < view.bottom() && !(first..last).contains(index))
                        .then_some(*index)
                });
                for index in (first.min(self.rows.len())..last).chain(open_in_view) {
                    let after_body = match &bodies {
                        Some((open_index, _)) if index > *open_index => body_height,
                        _ => 0.0,
                    };
                    let y = top + index as f32 * row_height + after_body;
                    let rect =
                        Rect::from_min_size(pos2(ui.max_rect().left(), y), vec2(width, row_height));
                    let response =
                        self.paint_row(ui, rect, index, &columns, &font, bodies.as_ref());
                    if response.clicked() {
                        *open = (*open != Some(index)).then_some(index);
                    }
                }
            });
    }

    fn paint_row(
        &self,
        ui: &mut Ui,
        rect: Rect,
        index: usize,
        columns: &Columns,
        font: &FontId,
        body: Option<&(usize, Arc<Galley>)>,
    ) -> Response {
        let row = &self.rows[index];
        let response = ui.interact(
            rect,
            ui.make_persistent_id(("license row", index)),
            Sense::click(),
        );
        let opened = body.is_some_and(|(open, _)| *open == index);
        if response.hovered() {
            ui.painter().rect_filled(rect, 0.0, colors(ui).row_hover);
        }
        let cells = [
            row.name.as_str(),
            row.license.as_str(),
            row.used_by.as_ref().map_or("", ScreenText::as_str),
        ];
        for (cell, (text, span)) in cells.iter().zip(columns.spans(rect)).enumerate() {
            let color = if cell == 0 {
                colors(ui).ink
            } else {
                colors(ui).ink_2
            };
            let galley = fitted(ui, text, font, color, span.width() - CELL_PADDING * 2.0);
            let at = pos2(
                span.left() + CELL_PADDING,
                span.center().y - galley.size().y / 2.0,
            );
            ui.painter().galley(at, galley, color);
        }
        ui.painter().hline(
            rect.x_range(),
            rect.bottom() - LINE_WIDTH / 2.0,
            egui::Stroke::new(LINE_WIDTH, colors(ui).line_soft),
        );
        if let Some((_, galley)) = body.filter(|_| opened) {
            let block = Rect::from_min_size(
                pos2(rect.left(), rect.bottom()),
                vec2(rect.width(), galley.size().y + CELL_PADDING * 2.0),
            );
            ui.painter().rect_filled(block, 0.0, colors(ui).pane);
            ui.painter().galley(
                pos2(
                    block.left() + CELL_PADDING * 2.0,
                    block.top() + CELL_PADDING,
                ),
                galley.clone(),
                colors(ui).ink_2,
            );
            // Screen readers read the license text as the text of the row's block.
            let read = ui.interact(
                block,
                ui.make_persistent_id(("license text", index)),
                Sense::hover(),
            );
            let text = galley.text().to_owned();
            read.widget_info(move || WidgetInfo::labeled(Role::Label, true, text.clone()));
        }
        // Each cell is read as a cell of its column.
        let row_cells: Vec<(Rect, &str)> = columns.spans(rect).into_iter().zip(cells).collect();
        table_cells(ui, response.id, Role::Cell, &row_cells);
        let label = match row.license.is_empty() {
            true => row.name.clone(),
            false => format!("{}, {}", row.name, row.license),
        };
        response.widget_info(move || WidgetInfo::selected(Role::Row, true, opened, label.clone()));
        let tip: Vec<&str> = cells.iter().copied().filter(|c| !c.is_empty()).collect();
        response.on_hover_text(tip.join(" · "))
    }
}

/// `text` on one line, ending in an ellipsis where it passes `width`.
fn fitted(ui: &Ui, text: &str, font: &FontId, color: Color32, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font.clone(), color);
    job.wrap = TextWrapping::truncate_at_width(width.max(0.0));
    ui.painter().layout_job(job)
}

/// The three columns' x ranges for a table `width` wide.
struct Columns {
    name: f32,
    license: f32,
}

impl Columns {
    fn of(width: f32) -> Self {
        let license = width * LICENSE_SHARE;
        let used_by = width * USED_BY_SHARE;
        Columns {
            name: width - license - used_by,
            license,
        }
    }

    /// The three cells of a row `rect`.
    fn spans(&self, rect: Rect) -> [Rect; 3] {
        let a = rect.left() + self.name;
        let b = a + self.license;
        [
            Rect::from_min_max(rect.min, pos2(a, rect.bottom())),
            Rect::from_min_max(pos2(a, rect.top()), pos2(b, rect.bottom())),
            Rect::from_min_max(pos2(b, rect.top()), rect.max),
        ]
    }

    fn paint_header(&self, ui: &Ui, rect: Rect, headers: &[ScreenText; 3], font: &FontId) {
        for (column, (header, span)) in headers.iter().zip(self.spans(rect)).enumerate() {
            // Each header is a node of its own, so a screen reader reads the column's name.
            let name = header.as_str().to_owned();
            ui.interact(
                span,
                ui.scope_id().with(("license-header", column)),
                Sense::hover(),
            )
            .widget_info(move || WidgetInfo::labeled(Role::ColumnHeader, true, name.clone()));
            let galley = fitted(
                ui,
                header.as_str(),
                font,
                colors(ui).ink_2,
                span.width() - CELL_PADDING * 2.0,
            );
            let at = pos2(
                span.left() + CELL_PADDING,
                span.center().y - galley.size().y / 2.0,
            );
            ui.painter().galley(at, galley, colors(ui).ink_2);
        }
        ui.painter().hline(
            rect.x_range(),
            rect.bottom() - LINE_WIDTH / 2.0,
            egui::Stroke::new(LINE_WIDTH, colors(ui).line_soft),
        );
    }
}
