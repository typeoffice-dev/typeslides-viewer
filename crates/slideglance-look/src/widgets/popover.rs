//! A status indicator's popover (viewer.md 「위젯」 상태 표시의 팝오버; mockup `.vw-pop`): a
//! fixed-width box of sections, each a bold header, rows of a name with a faint line under it
//! and, where something stands in for it, an arrow and that name, and a hint on a pane fill.
//! The rows report what the app found; none of them is pressed.

use std::sync::Arc;

use egui::{
    Color32, CornerRadius, FontFamily, FontId, Frame, Galley, Response, Role, Sense, Stroke, Ui,
    Widget, pos2, vec2,
};
use slideglance_l10n::ScreenText;

use super::{describe, name, wrapped};
use crate::Look;
use crate::fonts::bold;
use crate::icons::{Icon, IconSize};
use crate::palette::{Palette, colors};
use crate::tokens::{LINE_WIDTH, popover, text};

/// The frame of a status indicator's popover: the light menu's fill, border, corner and
/// shadow, with its sections drawn edge to edge.
pub fn report_frame(p: &Palette) -> Frame {
    Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(LINE_WIDTH, p.popover_border))
        .corner_radius(CornerRadius::same(popover::RADIUS))
        .shadow(popover::SHADOW)
}

/// A row of a report: a name, the line under it and what stands in for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportRow {
    /// The name, as the presentation writes it.
    pub name: String,
    /// The faint line under the name: the slides it is used on, or why it was not read.
    pub detail: Option<ScreenText>,
    /// What was drawn in its place, after an arrow: a name as the font writes it.
    pub replacement: Option<String>,
    /// What a screen reader reads for the row.
    pub label: ScreenText,
}

/// A section of a report: its header, its rows and the hint under them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportSection {
    pub title: ScreenText,
    pub rows: Vec<ReportRow>,
    pub hint: Option<ScreenText>,
}

/// A status indicator's popover content: its sections, one under another.
#[derive(Debug)]
pub struct Report<'a> {
    look: &'a Look,
    sections: &'a [ReportSection],
}

impl<'a> Report<'a> {
    /// The report of `sections`.
    #[must_use]
    pub fn new(look: &'a Look, sections: &'a [ReportSection]) -> Self {
        Report { look, sections }
    }
}

impl Widget for Report<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let width = popover::REPORT_WIDTH;
        ui.set_width(width);
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        ui.vertical(|ui| {
            for (i, section) in self.sections.iter().enumerate() {
                header(ui, &section.title, i > 0);
                for row in &section.rows {
                    report_row(ui, self.look, row);
                }
                if let Some(hint) = &section.hint {
                    report_hint(ui, hint, i + 1 == self.sections.len());
                }
            }
        })
        .response
    }
}

/// A section's bold header, with a line above it when a section stands above; the line under
/// it is its first row's.
fn header(ui: &mut Ui, title: &ScreenText, after_section: bool) -> Response {
    let p = colors(ui);
    let (pad_x, pad_y) = popover::HEADER_PADDING;
    let width = popover::REPORT_WIDTH;
    let galley = ui.painter().layout(
        title.as_str().to_owned(),
        FontId::new(text::BODY, bold()),
        p.ink,
        width - pad_x * 2.0,
    );
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, galley.size().y + pad_y * 2.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let line = Stroke::new(LINE_WIDTH, p.line_soft);
        if after_section {
            ui.painter().hline(rect.x_range(), rect.top() + 0.5, line);
        }
        ui.painter()
            .galley(pos2(rect.left() + pad_x, rect.top() + pad_y), galley, p.ink);
    }
    name(&response, Role::Heading, true, title);
    response
}

/// A row: the name and its faint line in the first column, the arrow and what stands in for
/// it in the last, or the name across the row when nothing stands in for it.
fn report_row(ui: &mut Ui, look: &Look, row: &ReportRow) -> Response {
    let p = colors(ui);
    let (pad_x, pad_y) = popover::ROW_PADDING;
    let width = popover::REPORT_WIDTH;
    let inner = width - pad_x * 2.0;
    let column = match row.replacement {
        Some(_) => (inner - popover::ARROW_COLUMN - popover::ROW_GAP * 2.0) / 2.0,
        None => inner,
    };
    let name_galley = written(ui, &row.name, p.ink, column);
    let detail = row
        .detail
        .as_ref()
        .map(|d| wrapped(ui, d, text::POPOVER_DETAIL, p.ink_3, column));
    let replacement = row
        .replacement
        .as_ref()
        .map(|r| written(ui, r, p.ink, column));
    let left_height = name_galley.size().y + detail.as_ref().map_or(0.0, |d| d.size().y);
    let right_height = replacement.as_ref().map_or(0.0, |r| r.size().y);
    let content = left_height.max(right_height);
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, content + pad_y * 2.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().hline(
            rect.x_range(),
            rect.top() + 0.5,
            Stroke::new(LINE_WIDTH, p.line_soft),
        );
        let left = rect.left() + pad_x;
        let middle = rect.center().y;
        let top = middle - left_height / 2.0;
        let name_height = name_galley.size().y;
        ui.painter().galley(pos2(left, top), name_galley, p.ink);
        if let Some(d) = detail {
            ui.painter()
                .galley(pos2(left, top + name_height), d, p.ink_3);
        }
        if let Some(r) = replacement {
            let arrow_x = left + column + popover::ROW_GAP;
            let side = f32::from(IconSize::S12.points());
            look.paint_icon(
                ui,
                Icon::ArrowRight,
                IconSize::S12,
                pos2(
                    arrow_x + (popover::ARROW_COLUMN - side) / 2.0,
                    middle - side / 2.0,
                ),
                p.ink_3,
                true,
            );
            let at = pos2(
                arrow_x + popover::ARROW_COLUMN + popover::ROW_GAP,
                middle - r.size().y / 2.0,
            );
            ui.painter().galley(at, r, p.ink);
        }
    }
    name(&response, Role::Label, true, &row.label);
    if let Some(d) = &row.detail {
        describe(&response, d);
    }
    response
}

/// A name the presentation or a font writes, wrapped at `width` in body text.
fn written(ui: &Ui, words: &str, color: Color32, width: f32) -> Arc<Galley> {
    ui.painter().layout(
        words.to_owned(),
        FontId::new(text::BODY, FontFamily::Proportional),
        color,
        width,
    )
}

/// The hint at a section's foot, on the pane's fill under a line; the last one rounds its
/// lower corners with the box's.
fn report_hint(ui: &mut Ui, hint: &ScreenText, last: bool) -> Response {
    let p = colors(ui);
    let (pad_x, pad_y) = popover::HINT_PADDING;
    let width = popover::REPORT_WIDTH;
    let galley = wrapped(ui, hint, text::POPOVER_HINT, p.ink_2, width - pad_x * 2.0);
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, galley.size().y + pad_y * 2.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let corner = if last { popover::RADIUS } else { 0 };
        let corners = CornerRadius {
            nw: 0,
            ne: 0,
            sw: corner,
            se: corner,
        };
        ui.painter().rect_filled(rect, corners, p.pane);
        ui.painter().hline(
            rect.x_range(),
            rect.top() + 0.5,
            Stroke::new(LINE_WIDTH, p.line_soft),
        );
        ui.painter().galley(
            pos2(rect.left() + pad_x, rect.top() + pad_y),
            galley,
            p.ink_2,
        );
    }
    name(&response, Role::Label, true, hint);
    response
}
