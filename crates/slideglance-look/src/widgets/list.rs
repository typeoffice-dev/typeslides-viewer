//! The list with section headers: the slide list, the slide sorter's grid and any list whose
//! rows fall into named groups (viewer.md 「창 구성」 슬라이드 목록, 「치수」 여러 슬라이드). Rows
//! have one height; only the headers and rows on screen are drawn, so a list of any length
//! costs a frame what one screen of it costs.

use std::ops::Range;

use egui::{
    AsIdSalt, FontFamily, FontId, Id, Rect, Response, Role, ScrollArea, Sense, Ui, UiBuilder,
    WidgetInfo, pos2, vec2,
};
use slideglance_l10n::ScreenText;

use crate::Look;
use crate::icons::{Icon, IconSize};
use crate::palette::colors;
use crate::tokens::slides::{SECTION_HEIGHT, SECTION_INSET, SECTION_TEXT};

/// A section's name: screen text the app provides, or a name the presentation gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SectionName {
    /// The app's words.
    Screen(ScreenText),
    /// A name the presentation's author wrote (a slide section).
    Written(String),
}

impl SectionName {
    fn as_str(&self) -> &str {
        match self {
            SectionName::Screen(t) => t.as_str(),
            SectionName::Written(t) => t,
        }
    }
}

/// One section of a list: its header, when it has one, and how many rows it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListSection {
    /// Its header's name; a section without one draws no header.
    pub name: Option<SectionName>,
    /// How many rows it holds.
    pub rows: usize,
    /// Whether its rows are folded away under its header.
    pub collapsed: bool,
}

impl ListSection {
    /// A section of `rows` rows with no header.
    #[must_use]
    pub fn rows(rows: usize) -> Self {
        ListSection {
            name: None,
            rows,
            collapsed: false,
        }
    }

    /// A section named `name` holding `rows` rows.
    #[must_use]
    pub fn named(name: SectionName, rows: usize) -> Self {
        ListSection {
            name: Some(name),
            rows,
            collapsed: false,
        }
    }

    /// Folds its rows away, or shows them.
    #[must_use]
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }
}

/// Which row a list asks its caller to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListRow {
    /// The section, from 0.
    pub section: usize,
    /// The row within the section, from 0.
    pub row: usize,
    /// The row counted across every section, folded ones too, from 0.
    pub index: usize,
}

/// What a list's user did this frame, and what it showed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListResponse {
    /// The section whose header was pressed, to fold or unfold it.
    pub toggled: Option<usize>,
    /// The rows drawn, counted across every section as [`ListRow::index`]: the first and one
    /// past the last; empty when no row is on the screen.
    pub shown: Range<usize>,
    /// How many rows the screen holds at once: the list's height in rows.
    pub screenful: usize,
}

/// A scrolled list of sections, each a header and rows of one height. The caller keeps which
/// sections are folded and draws each row it is asked for.
#[derive(Debug)]
pub struct SectionedList<'a> {
    look: &'a Look,
    id: Id,
    sections: &'a [ListSection],
    row_height: f32,
    top: f32,
    header_gap: f32,
    scroll_to: Option<usize>,
}

impl<'a> SectionedList<'a> {
    /// The list `id_salt` of `sections`, its rows `row_height` points high.
    #[must_use]
    pub fn new(
        look: &'a Look,
        id_salt: impl AsIdSalt,
        sections: &'a [ListSection],
        row_height: f32,
    ) -> Self {
        SectionedList {
            look,
            id: Id::unique(("slideglance-look list", id_salt)),
            sections,
            row_height,
            top: 0.0,
            header_gap: 0.0,
            scroll_to: None,
        }
    }

    /// Leaves `top` points above the first section, as the sorter leaves 40 above its first
    /// row (viewer.md 「치수」 여러 슬라이드 · 미리 보기).
    #[must_use]
    pub fn top(mut self, top: f32) -> Self {
        self.top = top;
        self
    }

    /// Leaves `gap` points between a section's header and its first row, as the sorter keeps
    /// its first row 40 below the workspace's top under a header 6 below it (viewer.md 「치수」
    /// 여러 슬라이드).
    #[must_use]
    pub fn header_gap(mut self, gap: f32) -> Self {
        self.header_gap = gap;
        self
    }

    /// Scrolls the row `index` (counted across sections) into view this frame.
    #[must_use]
    pub fn scroll_to(mut self, index: Option<usize>) -> Self {
        self.scroll_to = index;
        self
    }

    /// Where each section's header and rows start, from the list's top, and its whole height.
    fn offsets(&self) -> (Vec<f32>, f32) {
        let mut y = self.top;
        let mut starts = Vec::with_capacity(self.sections.len());
        for section in self.sections {
            starts.push(y);
            if section.name.is_some() {
                y += SECTION_HEIGHT + self.header_gap;
            }
            if !section.collapsed {
                y += self.row_height * section.rows as f32;
            }
        }
        (starts, y)
    }

    /// Draws the list in `ui`'s space, each visible row through `row` in a space as wide as
    /// the list and as high as a row.
    pub fn show(self, ui: &mut Ui, mut row: impl FnMut(&mut Ui, ListRow)) -> ListResponse {
        let (starts, total) = self.offsets();
        let mut response = ListResponse::default();
        let target = self
            .scroll_to
            .and_then(|index| self.row_offset(&starts, index));
        ScrollArea::vertical()
            .id_salt(self.id)
            .auto_shrink(false)
            .show_viewport(ui, |ui, viewport| {
                let width = ui.available_width();
                let origin = ui.min_rect().min;
                response.screenful = (viewport.height() / self.row_height).ceil().max(0.0) as usize;
                ui.set_min_size(vec2(width, total));
                if let Some(y) = target {
                    let rect =
                        Rect::from_min_size(origin + vec2(0.0, y), vec2(width, self.row_height));
                    ui.scroll_to_rect(rect, None);
                }
                let mut first_index = 0;
                for (s, section) in self.sections.iter().enumerate() {
                    let mut y = starts[s];
                    if let Some(section_name) = &section.name {
                        let rect =
                            Rect::from_min_size(origin + vec2(0.0, y), vec2(width, SECTION_HEIGHT));
                        if viewport.translate(origin.to_vec2()).intersects(rect)
                            && self
                                .header(ui, rect, section_name, section.collapsed, s)
                                .clicked()
                        {
                            response.toggled = Some(s);
                        }
                        y += SECTION_HEIGHT + self.header_gap;
                    }
                    if !section.collapsed && section.rows > 0 {
                        let top = viewport.min.y - y;
                        let bottom = viewport.max.y - y;
                        let first = (top / self.row_height).floor().max(0.0) as usize;
                        let last =
                            ((bottom / self.row_height).ceil().max(0.0) as usize).min(section.rows);
                        if first < last {
                            let (from, to) = (first_index + first, first_index + last);
                            response.shown = match response.shown.is_empty() {
                                true => from..to,
                                false => response.shown.start.min(from)..response.shown.end.max(to),
                            };
                        }
                        for r in first..last {
                            let rect = Rect::from_min_size(
                                origin + vec2(0.0, y + self.row_height * r as f32),
                                vec2(width, self.row_height),
                            );
                            let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
                            row(
                                &mut child,
                                ListRow {
                                    section: s,
                                    row: r,
                                    index: first_index + r,
                                },
                            );
                        }
                    }
                    first_index += section.rows;
                }
            });
        response
    }

    /// Where the row `index` (counted across sections) starts from the list's top, unless its
    /// section is folded.
    fn row_offset(&self, starts: &[f32], index: usize) -> Option<f32> {
        let mut first = 0;
        for (s, section) in self.sections.iter().enumerate() {
            if index < first + section.rows {
                if section.collapsed {
                    return None;
                }
                let header = if section.name.is_some() {
                    SECTION_HEIGHT + self.header_gap
                } else {
                    0.0
                };
                return Some(starts[s] + header + self.row_height * (index - first) as f32);
            }
            first += section.rows;
        }
        None
    }

    /// A section header: a chevron and the section's name in 12 points; a press folds or
    /// unfolds it.
    fn header(
        &self,
        ui: &mut Ui,
        rect: Rect,
        section_name: &SectionName,
        collapsed: bool,
        index: usize,
    ) -> Response {
        let response = ui.interact(rect, self.id.with(("header", index)), Sense::click());
        if response.hovered() {
            ui.painter().rect_filled(rect, 0.0, colors(ui).hover);
        }
        let chevron = if collapsed {
            Icon::ChevronRight
        } else {
            Icon::ChevronDown
        };
        let side = f32::from(IconSize::S12.points());
        let middle = rect.center().y;
        self.look.paint_icon(
            ui,
            chevron,
            IconSize::S12,
            pos2(rect.left() + SECTION_INSET, middle - side / 2.0),
            colors(ui).slide_label,
            true,
        );
        let galley = ui.painter().layout_no_wrap(
            section_name.as_str().to_owned(),
            FontId::new(SECTION_TEXT, FontFamily::Proportional),
            colors(ui).slide_label,
        );
        let x = rect.left() + SECTION_INSET + side + SECTION_INSET;
        ui.painter().galley(
            pos2(x, middle - galley.size().y / 2.0),
            galley,
            colors(ui).slide_label,
        );
        let label = section_name.as_str().to_owned();
        let expanded = !collapsed;
        response.widget_info(move || {
            let mut info = WidgetInfo::labeled(Role::Button, true, label.clone());
            info.selected = Some(expanded);
            info
        });
        response
    }
}
