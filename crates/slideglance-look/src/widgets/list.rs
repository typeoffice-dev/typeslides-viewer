//! The list with section headers: the slide list, the slide sorter's grid and any list whose
//! rows fall into named groups (viewer.md 「창 구성」 슬라이드 목록, 「치수」 여러 슬라이드). Rows
//! have one height; only the headers and rows on screen are drawn, so a list of any length
//! costs a frame what one screen of it costs.

use std::ops::Range;

use egui::{
    AsIdSalt, CornerRadius, FontFamily, FontId, Id, Rect, Response, Role, ScrollArea, Sense,
    Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use slideglance_l10n::ScreenText;

use crate::Look;
use crate::form::Metrics;
use crate::icons::{Icon, IconSize};
use crate::palette::colors;
use crate::tokens::slides::{SECTION_HEIGHT, SECTION_INSET, SECTION_TEXT};
use crate::tokens::{LINE_WIDTH, touch};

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
    from_top: bool,
    across: bool,
    inset: Vec2,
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
            from_top: false,
            across: false,
            inset: Vec2::ZERO,
        }
    }

    /// Leaves `inset` around the rows inside the scrolled space: across, the strip's 12 at its
    /// ends and 10 above and below (viewer.md 「터치 치수」 슬라이드 띠).
    #[must_use]
    pub fn inset(mut self, inset: Vec2) -> Self {
        self.inset = inset;
        self
    }

    /// Lays the rows side by side, scrolled across, each `row_height` points wide and as high
    /// as the list, a section's header a box between its rows: the slide strip under the
    /// slide (viewer.md 「너비 등급과 터치 배치」 슬라이드 목록).
    #[must_use]
    pub fn across(mut self) -> Self {
        self.across = true;
        self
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

    /// Scrolls the list back to its start this frame, whatever offset it kept: another
    /// presentation's list is shown from its top.
    #[must_use]
    pub fn from_top(mut self, yes: bool) -> Self {
        self.from_top = yes;
        self
    }

    /// A section header's extent along the list: its height, at least the touch target at the
    /// touch sizes; across, the width of its chevron and name with their insets.
    fn header_extent(&self, ui: &Ui, name: &SectionName) -> f32 {
        match self.across {
            true => {
                let galley = ui.painter().layout_no_wrap(
                    name.as_str().to_owned(),
                    FontId::new(SECTION_TEXT, FontFamily::Proportional),
                    colors(ui).slide_label,
                );
                SECTION_INSET * 4.0 + f32::from(IconSize::S12.points()) + galley.size().x
            }
            false => SECTION_HEIGHT.max(Metrics::of(ui).min_target),
        }
    }

    /// Where each section's header and rows start, from the list's start, and its whole
    /// extent.
    fn offsets(&self, ui: &Ui) -> (Vec<f32>, f32) {
        let lead = match self.across {
            true => self.inset.x,
            false => self.inset.y,
        };
        let mut y = self.top + lead;
        let mut starts = Vec::with_capacity(self.sections.len());
        for section in self.sections {
            starts.push(y);
            if let Some(name) = &section.name {
                y += self.header_extent(ui, name) + self.header_gap;
            }
            if !section.collapsed {
                y += self.row_height * section.rows as f32;
            }
        }
        (starts, y + lead)
    }

    /// Draws the list in `ui`'s space, each visible row through `row` in a space as wide as
    /// the list and as high as a row (across: as high as the list and as wide as a row).
    pub fn show(self, ui: &mut Ui, mut row: impl FnMut(&mut Ui, ListRow)) -> ListResponse {
        let (starts, total) = self.offsets(ui);
        let mut response = ListResponse::default();
        let target = self
            .scroll_to
            .and_then(|index| self.row_span(ui, &starts, index));
        let across = self.across;
        // Along the list (y, or x across) and its cross size.
        let at = move |origin: egui::Pos2, along: f32, length: f32, cross: f32| match across {
            true => Rect::from_min_size(origin + vec2(along, 0.0), vec2(length, cross)),
            false => Rect::from_min_size(origin + vec2(0.0, along), vec2(cross, length)),
        };
        let area = match across {
            true => ScrollArea::horizontal(),
            false => ScrollArea::vertical(),
        };
        let area = match self.from_top {
            true => area.scroll_offset(Vec2::ZERO),
            false => area,
        };
        area.id_salt(self.id)
            .auto_shrink(false)
            .show_viewport(ui, |ui, viewport| {
                let cross_inset = match across {
                    true => self.inset.y,
                    false => self.inset.x,
                };
                let cross = match across {
                    true => ui.available_height(),
                    false => ui.available_width(),
                } - 2.0 * cross_inset;
                let origin = ui.min_rect().min
                    + match across {
                        true => vec2(0.0, cross_inset),
                        false => vec2(cross_inset, 0.0),
                    };
                let (view_from, view_to) = match across {
                    true => (viewport.min.x, viewport.max.x),
                    false => (viewport.min.y, viewport.max.y),
                };
                response.screenful =
                    ((view_to - view_from) / self.row_height).ceil().max(0.0) as usize;
                ui.set_min_size(match across {
                    true => vec2(total, cross + 2.0 * cross_inset),
                    false => vec2(cross + 2.0 * cross_inset, total),
                });
                if let Some((from, to)) = target {
                    ui.scroll_to_rect(at(origin, from, to - from, cross), None);
                }
                let mut first_index = 0;
                for (s, section) in self.sections.iter().enumerate() {
                    let mut y = starts[s];
                    if let Some(section_name) = &section.name {
                        let extent = self.header_extent(ui, section_name);
                        let rect = at(origin, y, extent, cross);
                        if viewport.translate(origin.to_vec2()).intersects(rect)
                            && self
                                .header(ui, rect, section_name, section.collapsed, s)
                                .clicked()
                        {
                            response.toggled = Some(s);
                        }
                        y += extent + self.header_gap;
                    }
                    if !section.collapsed && section.rows > 0 {
                        let top = view_from - y;
                        let bottom = view_to - y;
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
                            let rect = at(
                                origin,
                                y + self.row_height * r as f32,
                                self.row_height,
                                cross,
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

    /// The stretch along the list to bring into view for the row `index` (counted across
    /// sections), from the list's top, unless its section is folded: the row alone, and for the
    /// first row of a section the section's header with it (the list's start for the first
    /// section), so that scrolling back to the first row shows the list as it opens.
    fn row_span(&self, ui: &Ui, starts: &[f32], index: usize) -> Option<(f32, f32)> {
        let mut first = 0;
        for (s, section) in self.sections.iter().enumerate() {
            if index < first + section.rows {
                if section.collapsed {
                    return None;
                }
                let header = section
                    .name
                    .as_ref()
                    .map_or(0.0, |name| self.header_extent(ui, name) + self.header_gap);
                let row = starts[s] + header + self.row_height * (index - first) as f32;
                let from = match (index == first, s) {
                    (true, 0) => 0.0,
                    (true, _) => starts[s],
                    (false, _) => row,
                };
                return Some((from, row + self.row_height));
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
        // Across, the header is a box as high as the touch target in the strip's middle.
        let rect = match self.across {
            true => {
                let high = SECTION_HEIGHT.max(Metrics::of(ui).min_target);
                let r = Rect::from_center_size(rect.center(), vec2(rect.width(), high));
                ui.painter().rect_stroke(
                    r,
                    CornerRadius::same(touch::SECTION_RADIUS),
                    Stroke::new(LINE_WIDTH, colors(ui).line),
                    StrokeKind::Inside,
                );
                r
            }
            false => rect,
        };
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
