//! The window's layout: a toolbar along the top, a status bar along the bottom, panes at the
//! sides and the body between them (viewer.md 「창 구성」). A screen fills the parts it has; the
//! layout gives each its surface, its size and its spacing.
//!
//! The safe-area insets the app reports (egui's content rect inside its viewport rect: an iPad's
//! home indicator, an iPhone's notch; viewer.md 「너비 등급과 터치 배치」 웹 페이지) belong to the
//! part that stands at that edge of the window: it grows by the inset, paints its colour into it
//! and keeps its content out of it. What no bar or pane takes, the body takes the same way.

use std::fmt::{self, Debug, Formatter};

use std::ops::RangeInclusive;

use egui::emath::TSTransform;
use egui::layers::{PaintList, ShapeIdx};
use egui::{
    Align, AsIdSalt, CentralPanel, Color32, CornerRadius, CursorIcon, Frame, Id, Layout, Margin,
    Panel, Rect, Response, Role, ScrollArea, Sense, Stroke, Ui, UiBuilder, Vec2, WidgetInfo, pos2,
    vec2,
};

use super::command_bar::{Toolbar, ToolbarResponse};
use super::status::status_bar_frame;
use super::title_bar::{TitleBar, TitleBarResponse};
use super::toolbar::toolbar_frame_in;
use super::variant_bar::VariantBar;
use crate::form::{Form, Metrics};
use crate::palette::{Palette, colors};
use crate::tokens::dialog::BUTTON_GAP as BUTTON_ROW_GAP;
use crate::tokens::{LINE_WIDTH, RESIZE_REACH, dark, touch, variants};

/// What a part of the window is drawn on (viewer.md 「색」).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    /// The title bar, the toolbar and a window background that is not an information page.
    Chrome,
    /// The slide area and the slide sorter.
    Workspace,
    /// The slide list and the information pages.
    Panel,
    /// Panes and the variant bar.
    Pane,
    /// The backstage menu left of the settings page.
    Menu,
    /// The status bar.
    Status,
    /// A page shown on the whole screen, and what a window view leaves around its page.
    Dark,
    /// The dark panel beside a page shown on the whole screen.
    DarkPanel,
}

impl Surface {
    /// The surface's colour.
    #[must_use]
    pub fn fill(self, p: &Palette) -> Color32 {
        match self {
            Surface::Chrome => p.chrome,
            Surface::Workspace => p.workspace,
            Surface::Panel => p.panel,
            Surface::Pane => p.pane,
            Surface::Menu => p.menu_fill,
            Surface::Status => p.status,
            Surface::Dark => dark::BLACK,
            Surface::DarkPanel => dark::PANEL,
        }
    }

    /// Whether text and lines on it are drawn light.
    #[must_use]
    pub fn dark(self) -> bool {
        matches!(self, Surface::Dark | Surface::DarkPanel)
    }

    /// A frame filling its area with the surface's colour, with no margin.
    pub fn frame(self, p: &Palette) -> Frame {
        Frame::new().fill(self.fill(p)).inner_margin(Margin::ZERO)
    }
}

/// The edge of the window a bar or a pane stands at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Edge {
    /// Along the top, below the parts added before it.
    Top,
    /// Along the bottom, above the parts added before it.
    Bottom,
    /// At the left, right of the panes added before it.
    Left,
    /// At the right, left of the panes added before it.
    Right,
}

/// The parts of a window, added from the outside in: the bars and panes first, the body last
/// ([`WindowLayout::body`]), which takes what is left.
pub struct WindowLayout<'u> {
    ui: &'u mut Ui,
    id: Id,
    parts: Vec<(&'static str, Edge)>,
}

impl Debug for WindowLayout<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("WindowLayout")
            .field("id", &self.id)
            .field("parts", &self.parts)
            .finish_non_exhaustive()
    }
}

impl<'u> WindowLayout<'u> {
    /// The layout of `ui`'s whole area; `id_salt` tells it from another layout in the same
    /// window (a view and the show over it).
    pub fn new(ui: &'u mut Ui, id_salt: impl AsIdSalt) -> Self {
        let id = ui.make_persistent_id(("slideglance-look layout", id_salt));
        WindowLayout {
            ui,
            id,
            parts: Vec::new(),
        }
    }

    /// The safe-area insets a part added now at `edge` stands in: the part of the band between
    /// the viewport and the content rect that the space left reaches into, on the part's outer
    /// side and along its two ends; every side for the body (`None`).
    fn band(&self, edge: Option<Edge>) -> Margin {
        let area = self.ui.available_rect_before_wrap();
        let safe = self.ui.ctx().content_rect();
        let inset = |d: f32| d.clamp(0.0, f32::from(i8::MAX)).round() as i8;
        let all = Margin {
            left: inset(safe.left() - area.left()),
            right: inset(area.right() - safe.right()),
            top: inset(safe.top() - area.top()),
            bottom: inset(area.bottom() - safe.bottom()),
        };
        match edge {
            None => all,
            Some(Edge::Top) => Margin { bottom: 0, ..all },
            Some(Edge::Bottom) => Margin { top: 0, ..all },
            Some(Edge::Left) => Margin { right: 0, ..all },
            Some(Edge::Right) => Margin { left: 0, ..all },
        }
    }

    /// The id of the next part of `kind` at `edge`: the same in every frame whichever other
    /// parts a frame adds.
    fn part_id(&mut self, kind: &'static str, edge: Edge) -> Id {
        let nth = self.parts.iter().filter(|p| **p == (kind, edge)).count();
        self.parts.push((kind, edge));
        self.id.with((kind, edge, nth))
    }

    /// The title bar, as high and in the colour [`TitleBar`] gives (the window's chrome bar or
    /// the reading view's white one), drawn by the app where the window lets its content run
    /// under the system's title bar.
    pub fn title_bar<A: Clone>(&mut self, bar: TitleBar<'_, A>) -> TitleBarResponse<A> {
        let id = self.part_id("title", Edge::Top);
        let band = self.band(Some(Edge::Top));
        // The presenter view's dark bar meets the view under it without a line.
        Panel::top(id)
            .resizable(false)
            .exact_size(bar.height() + f32::from(band.top))
            .show_separator_line(bar.lined())
            .frame(
                Frame::new()
                    .fill(bar.fill(colors(self.ui)))
                    .inner_margin(band),
            )
            .show(self.ui, |ui| bar.show(ui))
            .inner
    }

    /// The toolbar: the form's toolbar height ([`Metrics`]) in the chrome colour, `toolbar`'s items fitted to the
    /// window's width ([`Toolbar`]).
    pub fn toolbar<A: Clone>(&mut self, toolbar: Toolbar<'_, A>) -> ToolbarResponse<A> {
        let id = self.part_id("toolbar", Edge::Top);
        let band = self.band(Some(Edge::Top));
        let mut frame = toolbar_frame_in(self.ui);
        frame.inner_margin = frame.inner_margin + band;
        Panel::top(id)
            .resizable(false)
            .exact_size(Metrics::of(self.ui).toolbar_height + f32::from(band.top))
            .frame(frame)
            .show(self.ui, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = Metrics::of(ui).toolbar_gap;
                    toolbar.show(ui)
                })
                .inner
            })
            .inner
    }

    /// The document variant bar under the toolbar: [`variants::HEIGHT`] on the pane colour with
    /// a line under it, `bar`'s name, axes and note in a row (viewer.md 「문서 변형」).
    pub fn variant_bar<T: Clone>(&mut self, bar: VariantBar<'_, T>) -> Option<(usize, T)> {
        let id = self.part_id("variants", Edge::Top);
        let band = self.band(Some(Edge::Top));
        Panel::top(id)
            .resizable(false)
            .exact_size(variants::HEIGHT + f32::from(band.top))
            .frame(
                Surface::Pane
                    .frame(colors(self.ui))
                    .inner_margin(Margin::symmetric(variants::MARGIN_X as i8, 0) + band),
            )
            .show(self.ui, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| bar.show(ui))
                    .inner
            })
            .inner
    }

    /// The status bar: the form's status bar height ([`Metrics`]) in the status bar's colour, the segments `left`
    /// draws at its left end and those `right` draws at its right end, both left to right. The
    /// right group is always whole; the left one gets what is left, and a segment that does not
    /// fit there ends in an ellipsis with its whole text as the tooltip (viewer.md 「창 구성」 좁은
    /// 창).
    pub fn status_bar<L, R>(
        &mut self,
        left: impl FnOnce(&mut Ui) -> L,
        right: impl FnOnce(&mut Ui) -> R,
    ) -> (L, R) {
        let id = self.part_id("status", Edge::Bottom);
        let band = self.band(Some(Edge::Bottom));
        let m = Metrics::of(self.ui);
        let panel = Panel::bottom(id)
            .exact_size(m.status_height + f32::from(band.bottom))
            .frame(status_bar_frame(colors(self.ui)).inner_margin(m.status_margin + band));
        self.ends_bar(id, panel, m.status_gap, left, right)
    }

    /// The bar in the band under a page shown in a window view: [`dark::BAR_HEIGHT`] on the
    /// dark surface's black, `left` drawn at its left end and `right` at its right end as the
    /// status bar draws its groups, [`dark::BAR_GAP`] apart, every part on the bar's centre
    /// line, with no line above it: the band it stands in is the black the page leaves (viewer.md
    /// 「치수」 읽기용 보기 · 읽기 막대).
    pub fn page_bar<L, R>(
        &mut self,
        left: impl FnOnce(&mut Ui) -> L,
        right: impl FnOnce(&mut Ui) -> R,
    ) -> (L, R) {
        let id = self.part_id("reading", Edge::Bottom);
        let band = self.band(Some(Edge::Bottom));
        let frame = Surface::Dark
            .frame(colors(self.ui))
            .inner_margin(Margin::symmetric(dark::BAR_MARGIN, 0) + band);
        let panel = Panel::bottom(id)
            .exact_size(dark::BAR_HEIGHT + f32::from(band.bottom))
            .frame(frame)
            .show_separator_line(false);
        self.ends_bar(id, panel, dark::BAR_GAP, left, right)
    }

    /// The bottom `panel` (its id `id`) with a group at each end `gap` apart: the right one
    /// always whole, the left one clipped to what is left.
    fn ends_bar<L, R>(
        &mut self,
        id: Id,
        panel: Panel,
        gap: f32,
        left: impl FnOnce(&mut Ui) -> L,
        right: impl FnOnce(&mut Ui) -> R,
    ) -> (L, R) {
        let measured = id.with("right width");
        panel
            .resizable(false)
            .show(self.ui, |ui| {
                let area = ui.available_rect_before_wrap();
                // The right group's width as the last frame measured it.
                let right_width = ui.data(|d| d.get_temp::<f32>(measured)).unwrap_or(0.0);
                // The group is given the bar's whole width to the right of where it starts, so
                // nothing in it is shortened; what it uses is its width for the next frame.
                let right_rect = Rect::from_min_size(
                    pos2(area.right() - right_width, area.top()),
                    vec2(area.width(), area.height()),
                );
                let mut right_ui = ui.new_child(
                    UiBuilder::new()
                        .max_rect(right_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                right_ui.spacing_mut().item_spacing.x = gap;
                // Nothing of the group is left unpainted for standing past the bar's end while
                // its width is not known: it paints as far as it is laid out, and what it
                // painted is cut to the bar below, where it ends.
                let bar_clip = ui.clip_rect();
                let mut whole = bar_clip;
                whole.max.x = whole.max.x.max(right_rect.max.x);
                right_ui.set_clip_rect(whole);
                let layer = ui.layer_id();
                let first_shape = ui
                    .ctx()
                    .graphics(|g| g.get(layer).map_or(ShapeIdx(0), PaintList::next_idx));
                let r = right(&mut right_ui);
                let used = right_ui.min_rect().width();
                let stale = (used - right_width).abs() > 0.5;
                // A group laid out from a width it no longer has (none measured yet, or its
                // content changed since the last pass, as a scale that becomes known between
                // two passes of one frame does) is moved so that what it painted ends at the
                // bar's right end in this pass too: the pass asked for below can be refused.
                let shift =
                    stale.then(|| TSTransform::from_translation(vec2(right_width - used, 0.0)));
                ui.ctx().graphics_mut(|g| {
                    let shapes = g.entry(layer);
                    for index in first_shape.0..shapes.next_idx().0 {
                        shapes.mutate_shape(ShapeIdx(index), |painted| {
                            if let Some(shift) = shift {
                                painted.transform(shift);
                            }
                            painted.clip_rect = painted.clip_rect.intersect(bar_clip);
                        });
                    }
                });
                if stale {
                    ui.data_mut(|d| d.insert_temp(measured, used));
                    ui.ctx()
                        .request_discard("the status bar's right group took its width");
                    // The parts' own rectangles (pointer, screen reader) stand where they were
                    // laid out until the next frame lays them out at the group's width.
                    ui.ctx().request_repaint();
                }
                let left_rect = Rect::from_min_max(
                    area.min,
                    pos2((area.right() - used - gap).max(area.left()), area.bottom()),
                );
                let mut left_ui = ui.new_child(
                    UiBuilder::new()
                        .max_rect(left_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                left_ui.spacing_mut().item_spacing.x = gap;
                left_ui.set_clip_rect(left_rect.intersect(ui.clip_rect()));
                let l = left(&mut left_ui);
                ui.advance_cursor_after_rect(area);
                (l, r)
            })
            .inner
    }

    /// A bar along the top or the bottom on `surface`, as high as what `add` draws in a row.
    /// A pane edge (left or right) is drawn as [`WindowLayout::pane`] would.
    pub fn bar<R>(&mut self, edge: Edge, surface: Surface, add: impl FnOnce(&mut Ui) -> R) -> R {
        let id = self.part_id("bar", edge);
        let band = self.band(Some(edge));
        let panel = match edge {
            Edge::Top => Panel::top(id),
            Edge::Bottom => Panel::bottom(id),
            Edge::Left => Panel::left(id),
            Edge::Right => Panel::right(id),
        };
        let mut frame = toolbar_frame_in(self.ui).fill(surface.fill(colors(self.ui)));
        frame.inner_margin = frame.inner_margin + band;
        panel
            .resizable(false)
            .frame(frame)
            .show(self.ui, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = Metrics::of(ui).toolbar_gap;
                    add(ui)
                })
                .inner
            })
            .inner
    }

    /// A pane `width` points wide at the left or the right on `surface`. A top or bottom edge
    /// makes a pane `width` points high.
    pub fn pane<R>(
        &mut self,
        edge: Edge,
        width: f32,
        surface: Surface,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        self.sized("pane", edge, width, surface, true, add)
    }

    /// A band `size` points across at `edge` on `surface`, with no line between it and the part
    /// inside it: the editor's tab row and ribbon, which continue the title bar's chrome
    /// (mockup `.tabrow`, `.ribbon`).
    pub fn chrome_band<R>(
        &mut self,
        edge: Edge,
        size: f32,
        surface: Surface,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        self.sized("chrome band", edge, size, surface, false, add)
    }

    /// A part of `kind` `size` points across at `edge` on `surface`, with the line between it
    /// and the part inside it when `line`.
    fn sized<R>(
        &mut self,
        kind: &'static str,
        edge: Edge,
        size: f32,
        surface: Surface,
        line: bool,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        let id = self.part_id(kind, edge);
        let band = self.band(Some(edge));
        let panel = match edge {
            Edge::Top => Panel::top(id),
            Edge::Bottom => Panel::bottom(id),
            Edge::Left => Panel::left(id),
            Edge::Right => Panel::right(id),
        };
        panel
            .resizable(false)
            .exact_size(size + along(band, edge))
            .show_separator_line(line)
            .frame(surface.frame(colors(self.ui)).inner_margin(band))
            .show(self.ui, |ui| kept(ui, add))
            .inner
    }

    /// A pane at `edge` on `surface` whose size the person drags at its inner edge: `size`
    /// points across, kept within `range`, and changed by the drag. The edge is a splitter
    /// named `name` for the screen reader, its pointer the resize cursor.
    pub fn resizable_pane<R>(
        &mut self,
        edge: Edge,
        size: &mut f32,
        range: RangeInclusive<f32>,
        name: &str,
        surface: Surface,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        let id = self.part_id("resizable pane", edge);
        let band = self.band(Some(edge));
        *size = size.clamp(*range.start(), *range.end());
        let panel = match edge {
            Edge::Top => Panel::top(id),
            Edge::Bottom => Panel::bottom(id),
            Edge::Left => Panel::left(id),
            Edge::Right => Panel::right(id),
        };
        let shown = panel
            .resizable(false)
            .exact_size(*size + along(band, edge))
            .frame(surface.frame(colors(self.ui)).inner_margin(band))
            .show(self.ui, |ui| kept(ui, add));
        let rect = shown.response.rect;
        let reach = RESIZE_REACH / 2.0;
        let (handle, cursor) = match edge {
            Edge::Top => (
                Rect::from_x_y_ranges(
                    rect.x_range(),
                    rect.bottom() - reach..=rect.bottom() + reach,
                ),
                CursorIcon::ResizeVertical,
            ),
            Edge::Bottom => (
                Rect::from_x_y_ranges(rect.x_range(), rect.top() - reach..=rect.top() + reach),
                CursorIcon::ResizeVertical,
            ),
            Edge::Left => (
                Rect::from_x_y_ranges(rect.right() - reach..=rect.right() + reach, rect.y_range()),
                CursorIcon::ResizeHorizontal,
            ),
            Edge::Right => (
                Rect::from_x_y_ranges(rect.left() - reach..=rect.left() + reach, rect.y_range()),
                CursorIcon::ResizeHorizontal,
            ),
        };
        // At the touch sizes a top or bottom pane is resized by a handle in the middle of its
        // inner edge, a bar in a touch target (viewer.md 「너비 등급과 터치 배치」 발표자 노트 창).
        let m = Metrics::of(self.ui);
        let handle = match (m.touch(), edge) {
            (true, Edge::Bottom | Edge::Top) => {
                let y = match edge {
                    Edge::Bottom => rect.top() + touch::HANDLE_TOP,
                    _ => rect.bottom() - touch::HANDLE_TOP,
                };
                let bar = Rect::from_center_size(pos2(rect.center().x, y), touch::HANDLE);
                self.ui.painter().rect_filled(
                    bar,
                    CornerRadius::same((touch::HANDLE.y / 2.0) as u8),
                    colors(self.ui).ink_3,
                );
                Rect::from_center_size(bar.center(), vec2(m.min_target, m.min_target))
            }
            _ => handle,
        };
        let response = self
            .ui
            .interact(handle, id.with("resize"), Sense::drag())
            .on_hover_cursor(cursor);
        let named = name.to_owned();
        response.widget_info(move || WidgetInfo::labeled(Role::Splitter, true, named.clone()));
        if response.dragged() {
            let delta = response.drag_delta();
            let grown = match edge {
                Edge::Top => delta.y,
                Edge::Bottom => -delta.y,
                Edge::Left => delta.x,
                Edge::Right => -delta.x,
            };
            *size = (*size + grown).clamp(*range.start(), *range.end());
        }
        shown.inner
    }

    /// The size of what the bars and panes added so far leave for the body.
    #[must_use]
    pub fn available_size(&self) -> Vec2 {
        self.ui.available_size()
    }

    /// The body: what the bars and panes left, on `surface`, its content kept out of the
    /// safe-area insets no bar or pane took.
    pub fn body<R>(self, surface: Surface, add: impl FnOnce(&mut Ui) -> R) -> R {
        let band = self.band(None);
        CentralPanel::default()
            .frame(surface.frame(colors(self.ui)).inner_margin(band))
            .show(self.ui, add)
            .inner
    }
}

/// Runs `add` in a part's frame without letting what it draws make the part larger: a pane or
/// a band keeps the size it is given, what does not fit is clipped at its edge, and the body
/// beside it takes exactly what is left. Egui keeps a panel's outer edge and moves its inner
/// edge by whatever its content runs past it, which would put the body under a right or bottom
/// pane whose content is too wide or too tall.
fn kept<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut inner = ui.new_child(
        UiBuilder::new()
            .max_rect(ui.max_rect())
            .layout(*ui.layout()),
    );
    add(&mut inner)
}

/// The inset of `band` on the outer side of a part at `edge`, which the part grows by.
fn along(band: Margin, edge: Edge) -> f32 {
    f32::from(match edge {
        Edge::Top => band.top,
        Edge::Bottom => band.bottom,
        Edge::Left => band.left,
        Edge::Right => band.right,
    })
}

/// A line across the width of `ui` between two parts of a pane: the line colour between areas,
/// or the presenter view's separator colour on a dark surface (viewer.md 「색」 선, 「치수」 발표자
/// 보기).
pub fn rule(ui: &mut Ui, surface: Surface) -> Response {
    let color = if surface.dark() {
        dark::LINE
    } else {
        colors(ui).line
    };
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), LINE_WIDTH), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(LINE_WIDTH, color),
    );
    response
}

/// A part of a pane that scrolls up and down when what `add` draws is taller than it; `id_salt`
/// keeps its scroll position apart from the other scrolled parts of the window.
pub fn scrolled<R>(ui: &mut Ui, id_salt: impl AsIdSalt, add: impl FnOnce(&mut Ui) -> R) -> R {
    ScrollArea::vertical()
        .id_salt(id_salt)
        .auto_shrink(false)
        .show(ui, add)
        .inner
}

/// A row that scrolls left and right when what `add` draws is wider than it (the presenter
/// view's slide strip); `id_salt` keeps its scroll position apart.
pub fn scrolled_across<R>(
    ui: &mut Ui,
    id_salt: impl AsIdSalt,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    ScrollArea::horizontal()
        .id_salt(id_salt)
        .auto_shrink(false)
        .show(ui, add)
        .inner
}

/// A row of buttons (a page's actions, a dialog's): the buttons
/// [`dialog::BUTTON_GAP`](crate::tokens::dialog::BUTTON_GAP)
/// apart, the row continued on a new line when they do not fit (viewer.md 「위젯」: 단추 줄이
/// 들어가지 않으면 줄을 바꾼다). On a phone the buttons stand one under another across the page
/// (viewer.md 「휴대폰 등급」 설정).
pub fn button_row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    if Form::get(ui.ctx()).phone {
        return ui
            .with_layout(Layout::top_down_justified(Align::Center), |ui| {
                ui.spacing_mut().item_spacing = vec2(BUTTON_ROW_GAP, BUTTON_ROW_GAP);
                add(ui)
            })
            .inner;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(BUTTON_ROW_GAP, BUTTON_ROW_GAP);
        add(ui)
    })
    .inner
}
