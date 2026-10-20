//! The window's layout: a toolbar along the top, a status bar along the bottom, panes at the
//! sides and the body between them (viewer.md 「창 구성」). A screen fills the parts it has; the
//! layout gives each its surface, its size and its spacing.

use std::fmt::{self, Debug, Formatter};

use egui::{
    Align, AsIdSalt, CentralPanel, Color32, Frame, Id, Layout, Margin, Panel, Response, ScrollArea,
    Sense, Stroke, Ui, vec2,
};

use super::status::status_bar_frame;
use super::toolbar::toolbar_frame;
use crate::tokens::status::{SEGMENT_GAP, STATUS_BAR_HEIGHT};
use crate::tokens::toolbar::{BUTTON_GAP, TOOLBAR_HEIGHT};
use crate::tokens::{CHROME, LINE, LINE_WIDTH, PANE, PANEL, STATUS, WORKSPACE, show};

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
    /// The status bar.
    Status,
    /// The slide show, and what the reading view leaves around its slide.
    Show,
    /// The presenter view.
    Presenter,
}

impl Surface {
    /// The surface's colour.
    #[must_use]
    pub fn fill(self) -> Color32 {
        match self {
            Surface::Chrome => CHROME,
            Surface::Workspace => WORKSPACE,
            Surface::Panel => PANEL,
            Surface::Pane => PANE,
            Surface::Status => STATUS,
            Surface::Show => show::BLACK,
            Surface::Presenter => show::PRESENTER,
        }
    }

    /// Whether text and lines on it are drawn light.
    #[must_use]
    pub fn dark(self) -> bool {
        matches!(self, Surface::Show | Surface::Presenter)
    }

    /// A frame filling its area with the surface's colour, with no margin.
    pub fn frame(self) -> Frame {
        Frame::new().fill(self.fill()).inner_margin(Margin::ZERO)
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

    /// The id of the next part of `kind` at `edge`: the same in every frame whichever other
    /// parts a frame adds.
    fn part_id(&mut self, kind: &'static str, edge: Edge) -> Id {
        let nth = self.parts.iter().filter(|p| **p == (kind, edge)).count();
        self.parts.push((kind, edge));
        self.id.with((kind, edge, nth))
    }

    /// The toolbar: [`TOOLBAR_HEIGHT`] in the chrome colour, its buttons in a row.
    pub fn toolbar<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R {
        let id = self.part_id("toolbar", Edge::Top);
        Panel::top(id)
            .resizable(false)
            .exact_size(TOOLBAR_HEIGHT)
            .frame(toolbar_frame())
            .show(self.ui, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = BUTTON_GAP;
                    add(ui)
                })
                .inner
            })
            .inner
    }

    /// The status bar: [`STATUS_BAR_HEIGHT`] in the status bar's colour, its segments in a
    /// row.
    pub fn status_bar<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R {
        let id = self.part_id("status", Edge::Bottom);
        Panel::bottom(id)
            .resizable(false)
            .exact_size(STATUS_BAR_HEIGHT)
            .frame(status_bar_frame())
            .show(self.ui, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = SEGMENT_GAP;
                    add(ui)
                })
                .inner
            })
            .inner
    }

    /// A bar along the top or the bottom on `surface`, as high as what `add` draws in a row.
    /// A pane edge (left or right) is drawn as [`WindowLayout::pane`] would.
    pub fn bar<R>(&mut self, edge: Edge, surface: Surface, add: impl FnOnce(&mut Ui) -> R) -> R {
        let id = self.part_id("bar", edge);
        let panel = match edge {
            Edge::Top => Panel::top(id),
            Edge::Bottom => Panel::bottom(id),
            Edge::Left => Panel::left(id),
            Edge::Right => Panel::right(id),
        };
        panel
            .resizable(false)
            .frame(toolbar_frame().fill(surface.fill()))
            .show(self.ui, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = BUTTON_GAP;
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
        let id = self.part_id("pane", edge);
        let panel = match edge {
            Edge::Top => Panel::top(id),
            Edge::Bottom => Panel::bottom(id),
            Edge::Left => Panel::left(id),
            Edge::Right => Panel::right(id),
        };
        panel
            .resizable(false)
            .exact_size(width)
            .frame(surface.frame())
            .show(self.ui, add)
            .inner
    }

    /// The body: what the bars and panes left, on `surface`.
    pub fn body<R>(self, surface: Surface, add: impl FnOnce(&mut Ui) -> R) -> R {
        CentralPanel::default()
            .frame(surface.frame())
            .show(self.ui, add)
            .inner
    }
}

/// A line across the width of `ui` between two parts of a pane: the line colour between areas,
/// or the presenter view's separator colour on a dark surface (viewer.md 「색」 선, 「치수」 발표자
/// 보기).
pub fn rule(ui: &mut Ui, surface: Surface) -> Response {
    let color = if surface.dark() { show::LINE } else { LINE };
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
