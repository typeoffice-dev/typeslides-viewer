//! The list with section headers: the slide list, the slide sorter's grid and any list whose
//! rows fall into named groups (viewer.md 「창 구성」 슬라이드 목록, 「치수」 여러 슬라이드). Rows
//! have one height; only the headers and rows on screen are drawn, so a list of any length
//! costs a frame what one screen of it costs.

use std::ops::Range;

use egui::{
    AsIdSalt, CornerRadius, FontFamily, FontId, Id, Key, Pos2, Rect, Response, Role, ScrollArea,
    Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use slideglance_l10n::ScreenText;

use super::field::TextField;
use super::menu::{ContextRow, context_menu};
use crate::Look;
use crate::form::Metrics;
use crate::icons::{Icon, IconSize};
use crate::palette::colors;
use crate::tokens::slides::{
    DRAG_SCROLL_EDGE, DRAG_SCROLL_STEP, DROP_LINE, SECTION_HEIGHT, SECTION_INSET, SECTION_TEXT,
};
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

/// Where something dragged over a list would drop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListPlace {
    /// Among the rows of the section `section`, before its row `row`; its row count stands
    /// after its last row. A folded section takes what is dropped on its header after its last
    /// row.
    Row { section: usize, row: usize },
    /// Before the section `section`; the section count stands after the last section.
    Section(usize),
}

/// What is being dragged over a list, which decides the places it answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListDrag {
    /// Rows the caller's own rows started to drag.
    Rows,
    /// The section `.0`, by its header.
    Section(usize),
}

/// What a section header's menu answered: the section it was opened on, and the row pressed
/// once one is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeaderMenu {
    pub section: usize,
    pub row: Option<usize>,
}

/// How a section's name field ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Renamed {
    /// Return, or a press outside the field: the name typed is the section's.
    Done,
    /// Escape: the name stays as it was.
    Cancelled,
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
    /// While something is dragged over the list ([`SectionedList::dragging`]): the place under
    /// the pointer, where the list drew its drop line.
    pub drop: Option<ListPlace>,
    /// Whether the pointer was let go this frame, which ends a drag wherever it stands.
    pub released: bool,
    /// The section whose header started to be dragged this frame.
    pub header_drag: Option<usize>,
    /// A section header's menu, opened this frame or a row pressed in it.
    pub header_menu: Option<HeaderMenu>,
    /// How the name field ended this frame ([`SectionedList::renaming`]).
    pub renamed: Option<Renamed>,
}

/// The rows of a section header's menu for the section it is opened on.
pub type HeaderRows<'a> = &'a dyn Fn(usize) -> Vec<ContextRow>;

/// The name field a section header shows in place of its name while it is renamed.
struct Renaming<'a> {
    section: usize,
    name: &'a mut String,
    label: ScreenText,
}

/// A scrolled list of sections, each a header and rows of one height. The caller keeps which
/// sections are folded and draws each row it is asked for.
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
    dragging: Option<ListDrag>,
    drop_offset: f32,
    header_rows: Option<HeaderRows<'a>>,
    headers_drag: bool,
    renaming: Option<Renaming<'a>>,
}

impl std::fmt::Debug for SectionedList<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SectionedList")
            .field("id", &self.id)
            .field("sections", &self.sections)
            .field("row_height", &self.row_height)
            .field("dragging", &self.dragging)
            .field("renaming", &self.renaming.as_ref().map(|r| r.section))
            .finish_non_exhaustive()
    }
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
            dragging: None,
            drop_offset: 0.0,
            header_rows: None,
            headers_drag: false,
            renaming: None,
        }
    }

    /// Something is dragged over the list: it answers the place under the pointer
    /// ([`ListResponse::drop`]), draws the drop line there and scrolls while the pointer is
    /// near its top or bottom edge. Rows drop between rows; a section drops between sections.
    #[must_use]
    pub fn dragging(mut self, drag: Option<ListDrag>) -> Self {
        self.dragging = drag;
        self
    }

    /// Draws the drop line between two rows `offset` points before the second one starts: half
    /// the space a row leaves after its content, so the line stands in that space.
    #[must_use]
    pub fn drop_offset(mut self, offset: f32) -> Self {
        self.drop_offset = offset;
        self
    }

    /// Gives every section header a menu of `rows`, opened by a secondary press on it
    /// ([`ListResponse::header_menu`]).
    #[must_use]
    pub fn header_menu(mut self, rows: HeaderRows<'a>) -> Self {
        self.header_rows = Some(rows);
        self
    }

    /// Lets a section header be dragged ([`ListResponse::header_drag`]).
    #[must_use]
    pub fn headers_drag(mut self, yes: bool) -> Self {
        self.headers_drag = yes;
        self
    }

    /// Shows a field editing `name` in place of the name of the section `section`, named
    /// `label` for screen readers: it takes the keyboard when it appears, and Return, a press
    /// outside it and Escape end it ([`ListResponse::renamed`]).
    #[must_use]
    pub fn renaming(mut self, section: usize, name: &'a mut String, label: ScreenText) -> Self {
        self.renaming = Some(Renaming {
            section,
            name,
            label,
        });
        self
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
    pub fn show(mut self, ui: &mut Ui, mut row: impl FnMut(&mut Ui, ListRow)) -> ListResponse {
        let (starts, total) = self.offsets(ui);
        let mut response = ListResponse {
            released: ui.input(|i| i.pointer.any_released()),
            ..ListResponse::default()
        };
        let mut renaming = self.renaming.take();
        if renaming.is_none() {
            // A field the caller let go of without its answer starts afresh the next time.
            ui.data_mut(|d| d.remove::<usize>(self.id.with("renaming")));
        }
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
                if let Some(drag) = self.dragging {
                    // Only a pointer over the list drops there: let go elsewhere, nothing moves.
                    let pointer = ui
                        .input(|i| i.pointer.latest_pos())
                        .filter(|p| ui.clip_rect().contains(*p));
                    if let Some(pointer) = pointer {
                        self.scroll_near_edge(ui, pointer, viewport.translate(origin.to_vec2()));
                        let along = match across {
                            true => pointer.x - origin.x,
                            false => pointer.y - origin.y,
                        };
                        response.drop = self.place_at(ui, &starts, total, drag, along);
                        if let Some(place) = response.drop {
                            let line = self.line_at(ui, &starts, total, place);
                            let rect = at(origin, line - DROP_LINE / 2.0, DROP_LINE, cross);
                            ui.painter().rect_filled(rect, 0.0, colors(ui).accent);
                        }
                    }
                }
                let mut first_index = 0;
                for (s, section) in self.sections.iter().enumerate() {
                    let mut y = starts[s];
                    if let Some(section_name) = &section.name {
                        let extent = self.header_extent(ui, section_name);
                        let rect = at(origin, y, extent, cross);
                        let field = renaming.as_mut().filter(|r| r.section == s);
                        if let Some(field) = field {
                            response.renamed = self.name_field(ui, rect, field);
                        } else if viewport.translate(origin.to_vec2()).intersects(rect) {
                            let header = self.header(ui, rect, section_name, section.collapsed, s);
                            if header.clicked() {
                                response.toggled = Some(s);
                            }
                            if self.headers_drag && header.drag_started() {
                                response.header_drag = Some(s);
                            }
                            if let Some(rows) = self.header_rows {
                                let rows = rows(s);
                                let chosen = context_menu(self.look, &header, &rows);
                                if header.secondary_clicked() || chosen.is_some() {
                                    response.header_menu = Some(HeaderMenu {
                                        section: s,
                                        row: chosen,
                                    });
                                }
                            }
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

    /// Scrolls the list while `pointer` is within [`DRAG_SCROLL_EDGE`] of the start or the end
    /// of `view` (the visible part, in screen space), toward that edge.
    fn scroll_near_edge(&self, ui: &mut Ui, pointer: Pos2, view: Rect) {
        let (at, from, to) = match self.across {
            true => (pointer.x, view.left(), view.right()),
            false => (pointer.y, view.top(), view.bottom()),
        };
        let step = if at < from + DRAG_SCROLL_EDGE && at >= from - DRAG_SCROLL_EDGE {
            DRAG_SCROLL_STEP
        } else if at > to - DRAG_SCROLL_EDGE && at <= to + DRAG_SCROLL_EDGE {
            -DRAG_SCROLL_STEP
        } else {
            return;
        };
        let delta = match self.across {
            true => vec2(step, 0.0),
            false => vec2(0.0, step),
        };
        ui.scroll_with_delta(delta);
        ui.ctx().request_repaint();
    }

    /// Where the header of each section ends along the list and its rows start.
    fn rows_start(&self, ui: &Ui, starts: &[f32], section: usize) -> f32 {
        let header = self.sections[section]
            .name
            .as_ref()
            .map_or(0.0, |name| self.header_extent(ui, name) + self.header_gap);
        starts[section] + header
    }

    /// Where the section `section` ends along the list: where the next one starts, or the
    /// list's end less its trailing inset.
    fn section_end(&self, starts: &[f32], total: f32, section: usize) -> f32 {
        let lead = match self.across {
            true => self.inset.x,
            false => self.inset.y,
        };
        starts.get(section + 1).copied().unwrap_or(total - lead)
    }

    /// The place `along` (points from the list's start) stands at for `drag`.
    fn place_at(
        &self,
        ui: &Ui,
        starts: &[f32],
        total: f32,
        drag: ListDrag,
        along: f32,
    ) -> Option<ListPlace> {
        let count = self.sections.len();
        if count == 0 {
            return None;
        }
        // The section the pointer stands in: the last one starting at or before it.
        let section = starts.partition_point(|s| *s <= along).saturating_sub(1);
        match drag {
            ListDrag::Section(_) => {
                // Before this section in its first half, before the next one in its second.
                let start = starts[section];
                let end = self.section_end(starts, total, section);
                Some(ListPlace::Section(match along < (start + end) / 2.0 {
                    true => section,
                    false => section + 1,
                }))
            }
            ListDrag::Rows => {
                let s = &self.sections[section];
                let rows_start = self.rows_start(ui, starts, section);
                if along < rows_start {
                    // Over a header: a folded section takes the rows after its last row; an
                    // open one before its first row, unless the pointer stands in the header's
                    // first half, which is after the last row of the section before.
                    if s.collapsed {
                        return Some(ListPlace::Row {
                            section,
                            row: s.rows,
                        });
                    }
                    let middle = (starts[section] + rows_start) / 2.0;
                    if along < middle && section > 0 {
                        let before = &self.sections[section - 1];
                        return Some(ListPlace::Row {
                            section: section - 1,
                            row: before.rows,
                        });
                    }
                    return Some(ListPlace::Row { section, row: 0 });
                }
                if s.collapsed {
                    return Some(ListPlace::Row {
                        section,
                        row: s.rows,
                    });
                }
                let row = ((along - rows_start) / self.row_height).round().max(0.0) as usize;
                Some(ListPlace::Row {
                    section,
                    row: row.min(s.rows),
                })
            }
        }
    }

    /// Where along the list the drop line of `place` stands.
    fn line_at(&self, ui: &Ui, starts: &[f32], total: f32, place: ListPlace) -> f32 {
        match place {
            ListPlace::Section(section) => match starts.get(section) {
                Some(start) => *start,
                None => self.section_end(starts, total, self.sections.len() - 1),
            },
            ListPlace::Row { section, row } => {
                let s = &self.sections[section];
                let rows_start = self.rows_start(ui, starts, section);
                if s.collapsed {
                    return rows_start;
                }
                rows_start + self.row_height * row as f32 - self.drop_offset
            }
        }
    }

    /// The name field over the header `rect` of the section `field` renames: it takes the
    /// keyboard the frame it appears, and answers how it ended once it lets the keyboard go.
    fn name_field(&self, ui: &mut Ui, rect: Rect, field: &mut Renaming<'_>) -> Option<Renamed> {
        let inner = rect.shrink2(vec2(SECTION_INSET, 0.0));
        let mut child = ui.new_child(UiBuilder::new().max_rect(inner));
        let edit = child.add(TextField::new(
            self.look,
            field.name,
            field.label.clone(),
            inner.width(),
        ));
        let started = self.id.with("renaming");
        let first = ui.data(|d| d.get_temp::<usize>(started)) != Some(field.section);
        if first {
            ui.data_mut(|d| d.insert_temp(started, field.section));
            edit.request_focus();
            return None;
        }
        if !edit.lost_focus() {
            return None;
        }
        ui.data_mut(|d| d.remove::<usize>(started));
        Some(match ui.input(|i| i.key_pressed(Key::Escape)) {
            true => Renamed::Cancelled,
            false => Renamed::Done,
        })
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
        let sense = match self.headers_drag {
            true => Sense::click_and_drag(),
            false => Sense::click(),
        };
        let response = ui.interact(rect, self.id.with(("header", index)), sense);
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
