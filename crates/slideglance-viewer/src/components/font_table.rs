//! The font group table of 설정 › 글꼴: each group's name, size, state and its button
//! (「받기」 · 「지우기」 · 「취소」), the state of a group being fetched with its progress bar
//! (mockup `.vw-lic.vw-fonts`, viewer.md 「설정」 글꼴 묶음 표).
//!
//! Bound: one row per group of the lock.

use egui::{
    CornerRadius, FontFamily, FontId, Rect, Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2,
};
use slideglance_l10n::ScreenText;
use slideglance_look::palette::colors;
use slideglance_look::tokens::table::{
    CELL_PADDING, FONT_MARK_GAP, FONT_PROGRESS_WIDTH, FONT_SHARES, HEADER_PADDING, ROW_PADDING,
    TEXT,
};
use slideglance_look::tokens::{LINE_WIDTH, message};
use slideglance_look::widgets::{Button, table_cells};
use slideglance_look::{Icon, IconSize, Look};

/// What a group's state cell shows.
#[derive(Clone, Debug)]
pub(crate) enum FontGroupState {
    /// Its state in words (「앱에 포함」 · 「받지 않음」).
    Text(ScreenText),
    /// 「받음」 with the check mark.
    Fetched(ScreenText),
    /// Being fetched: the progress bar filled to the share, and the words after it.
    Fetching(f32, ScreenText),
}

/// One row of the table.
#[derive(Clone, Debug)]
pub(crate) struct FontGroupRow {
    pub name: ScreenText,
    pub size: ScreenText,
    pub state: FontGroupState,
    /// The row's button, none for a group the app ships.
    pub action: Option<ScreenText>,
}

/// The table, drawn from the texts it is given.
pub(crate) struct FontGroupTable<'a> {
    pub look: &'a Look,
    /// The headers of the name, size and state columns; the button's column has none.
    pub headers: [ScreenText; 3],
    pub rows: &'a [FontGroupRow],
}

impl FontGroupTable<'_> {
    /// Draws the table as wide as `ui`; answers the row whose button was pressed.
    pub(crate) fn show(self, ui: &mut Ui) -> Option<usize> {
        let font = FontId::new(TEXT, FontFamily::Proportional);
        let line = ui.ctx().fonts_mut(|f| f.row_height(&font));
        let width = ui.available_width();
        // A row is as tall as its tallest cell: a name or a state a narrow table wraps, or its
        // button; a row without one is as tall as a line (mockup `.vw-fonts td`).
        let wrapped = |text: &ScreenText, share: f32| {
            ui.painter()
                .layout(
                    text.as_str().to_owned(),
                    font.clone(),
                    colors(ui).ink,
                    width * share - CELL_PADDING * 2.0,
                )
                .size()
                .y
        };
        let heights: Vec<f32> =
            self.rows
                .iter()
                .map(|row| {
                    let state = match &row.state {
                        FontGroupState::Text(t)
                        | FontGroupState::Fetched(t)
                        | FontGroupState::Fetching(_, t) => t,
                    };
                    // The state's words stop before the row's button, which may reach into their
                    // column where a language writes it long.
                    let row_rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(width, line));
                    let [state_span, ..] = [spans(row_rect)[2]];
                    let state_width = (self.state_right(ui, row_rect, row)
                        - state_span.left()
                        - CELL_PADDING * 2.0
                        - FONT_PROGRESS_WIDTH
                        - FONT_MARK_GAP)
                        .max(0.0);
                    let state_height = ui
                        .painter()
                        .layout(
                            state.as_str().to_owned(),
                            font.clone(),
                            colors(ui).ink_2,
                            state_width,
                        )
                        .size()
                        .y;
                    let tallest =
                        wrapped(&row.name, FONT_SHARES[0])
                            .max(wrapped(&row.size, FONT_SHARES[1]))
                            .max(state_height)
                            .max(row.action.as_ref().map_or(line, |t| {
                                Button::secondary(self.look, t.clone()).size(ui).y
                            }));
                    ROW_PADDING * 2.0 + tallest
                })
                .collect();
        let header_height = self
            .headers
            .iter()
            .zip(FONT_SHARES)
            .map(|(text, share)| wrapped(text, share))
            .fold(line, f32::max);
        let (header, _) = ui.allocate_exact_size(
            vec2(width, HEADER_PADDING * 2.0 + header_height),
            Sense::hover(),
        );
        let ink_2 = colors(ui).ink_2;
        for (column, (text, span)) in self.headers.iter().zip(spans(header)).enumerate() {
            let name = text.as_str().to_owned();
            ui.interact(
                span,
                ui.scope_id().with(("font-header", column)),
                Sense::hover(),
            )
            .widget_info(move || WidgetInfo::labeled(Role::ColumnHeader, true, name.clone()));
            let galley = ui.painter().layout(
                text.as_str().to_owned(),
                font.clone(),
                ink_2,
                span.width() - CELL_PADDING * 2.0,
            );
            let at = pos2(
                span.left() + CELL_PADDING,
                span.center().y - galley.size().y / 2.0,
            );
            ui.painter().galley(at, galley, ink_2);
        }
        rule(ui, header);
        let mut pressed = None;
        // The rows stand one under another, the body taken once, so a row's button takes no
        // space of its own.
        let (body, _) = ui.allocate_exact_size(vec2(width, heights.iter().sum()), Sense::hover());
        let mut top = body.top();
        for (index, (row, height)) in self.rows.iter().zip(&heights).enumerate() {
            let rect = Rect::from_min_size(pos2(body.left(), top), vec2(width, *height));
            top += height;
            let response = ui.interact(
                rect,
                ui.scope_id().with(("font-row", index)),
                Sense::hover(),
            );
            if self.paint_row(ui, rect, row, &font) {
                pressed = Some(index);
            }
            let state = match &row.state {
                FontGroupState::Text(t)
                | FontGroupState::Fetched(t)
                | FontGroupState::Fetching(_, t) => t.as_str(),
            };
            let [name, size, state_span, _] = spans(rect);
            table_cells(
                ui,
                response.id,
                Role::Cell,
                &[
                    (name, row.name.as_str()),
                    (size, row.size.as_str()),
                    (state_span, state),
                ],
            );
            let label = format!("{}, {}, {state}", row.name.as_str(), row.size.as_str());
            response.widget_info(move || WidgetInfo::labeled(Role::Row, true, label.clone()));
        }
        pressed
    }

    /// Where the state's words of `row` in `rect` end: their column's right end, or before
    /// the row's button where it reaches into the column.
    fn state_right(&self, ui: &Ui, rect: Rect, row: &FontGroupRow) -> f32 {
        let [_, _, state, action] = spans(rect);
        match &row.action {
            Some(text) => {
                let button = Button::secondary(self.look, text.clone()).size(ui);
                state
                    .right()
                    .min(action.right() - CELL_PADDING * 2.0 - button.x)
            }
            None => state.right(),
        }
    }

    /// Paints one row; answers whether its button was pressed.
    fn paint_row(&self, ui: &mut Ui, rect: Rect, row: &FontGroupRow, font: &FontId) -> bool {
        let p = colors(ui);
        let [name, size, state, action] = spans(rect);
        for (span, text, ink) in [(name, &row.name, p.ink), (size, &row.size, p.ink_2)] {
            let galley = ui.painter().layout(
                text.as_str().to_owned(),
                font.clone(),
                ink,
                span.width() - CELL_PADDING * 2.0,
            );
            let at = pos2(
                span.left() + CELL_PADDING,
                span.center().y - galley.size().y / 2.0,
            );
            ui.painter().galley(at, galley, ink);
        }
        let mut x = state.left() + CELL_PADDING;
        let middle = state.center().y;
        let words = match &row.state {
            FontGroupState::Text(t) => t,
            FontGroupState::Fetched(t) => {
                let side = f32::from(IconSize::S16.points());
                self.look.paint_icon(
                    ui,
                    Icon::CheckmarkCircle,
                    IconSize::S16,
                    pos2(x, middle - side / 2.0),
                    p.ok,
                    true,
                );
                x += side + FONT_MARK_GAP;
                t
            }
            FontGroupState::Fetching(share, t) => {
                let track = Rect::from_min_size(
                    pos2(x, middle - message::PROGRESS_HEIGHT / 2.0),
                    vec2(FONT_PROGRESS_WIDTH, message::PROGRESS_HEIGHT),
                );
                let radius = CornerRadius::same(message::PROGRESS_RADIUS);
                ui.painter().rect_filled(track, radius, p.progress_track);
                let filled = Rect::from_min_size(
                    track.min,
                    vec2(track.width() * share.clamp(0.0, 1.0), track.height()),
                );
                ui.painter().rect_filled(filled, radius, p.select);
                x += FONT_PROGRESS_WIDTH + FONT_MARK_GAP;
                t
            }
        };
        let galley = ui.painter().layout(
            words.as_str().to_owned(),
            font.clone(),
            p.ink_2,
            (self.state_right(ui, rect, row) - x - CELL_PADDING).max(0.0),
        );
        ui.painter()
            .galley(pos2(x, middle - galley.size().y / 2.0), galley, p.ink_2);
        let mut pressed = false;
        if let Some(text) = &row.action {
            let button = Button::secondary(self.look, text.clone());
            let size = button.size(ui);
            let at = Rect::from_min_size(
                pos2(
                    action.right() - CELL_PADDING - size.x,
                    middle - size.y / 2.0,
                ),
                size,
            );
            pressed = ui.put(at, button).clicked();
        }
        rule(ui, rect);
        pressed
    }
}

/// The four cells of a row `rect`.
fn spans(rect: Rect) -> [Rect; 4] {
    let width = rect.width();
    let a = rect.left() + width * FONT_SHARES[0];
    let b = a + width * FONT_SHARES[1];
    let c = b + width * FONT_SHARES[2];
    [
        Rect::from_min_max(rect.min, pos2(a, rect.bottom())),
        Rect::from_min_max(pos2(a, rect.top()), pos2(b, rect.bottom())),
        Rect::from_min_max(pos2(b, rect.top()), pos2(c, rect.bottom())),
        Rect::from_min_max(pos2(c, rect.top()), rect.max),
    ]
}

/// The line under a row or the header.
fn rule(ui: &Ui, rect: Rect) {
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - LINE_WIDTH / 2.0,
        Stroke::new(LINE_WIDTH, colors(ui).line_soft),
    );
}
