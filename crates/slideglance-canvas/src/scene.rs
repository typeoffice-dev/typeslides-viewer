//! What the canvas asks of a page a product plays (a presentation's show): what its drawing
//! records, whether it stands at rest, and the drawing of a position in the frame or ahead
//! ([`Scene`]). The canvas places the page and paints its picture at rest; how a position is
//! drawn (its layers, their pixels and their budget) is the product's.

use std::sync::Arc;

use egui::{Context, Id, Painter, Rect, Ui};
use typecore_canvas::error::CanvasError;
use typecore_canvas::page::{DrawnFor, PageDrawer};
use typecore_canvas::surface::Surface;
use typecore_canvas::transform::SlideTransform;

use crate::canvas::{AheadLimits, Canvas, PageState};
use crate::drawn::PageStore;

/// How far a scene drawn ahead is ([`Scene::prepare`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prepared {
    /// Every layer is drawn: a frame that shows the scene only composes them.
    Ready,
    /// Layers are left for later frames to draw.
    More,
    /// Layers are drawn by the drawing threads, whose landing wakes the window.
    Waiting,
    /// The scene does not fit in the budget beside what the places hold: the frame
    /// that shows it draws it, and it is drawn ahead again once a place lets go of what it
    /// holds.
    Refused,
}

/// A page at a position a product plays ([`Canvas::scene`]), on a canvas over the pages `P`
/// whose drawings the store `C` keeps.
pub trait Scene<P, C>
where
    P: PageDrawer + Surface + Copy,
    C: PageStore<Drawing = P::Drawing>,
{
    /// What the page's drawing records for the position: its paragraphs, words and chart
    /// parts in groups of their own where the position moves them.
    fn drawn_for(&self) -> DrawnFor;

    /// Whether the position is a change between two pages, which is drawn ahead whole before
    /// it plays ([`Canvas::ready`]).
    fn is_change(&self) -> bool;

    /// Whether the page `key` stands at rest at the position, so its picture at rest shows
    /// it; `kept` is its drawing the cache keeps.
    fn rests(&self, key: &str, kept: Option<&P::Drawing>) -> bool;

    /// The canvas `id` shows the page at rest: what it drew played is over.
    fn leave(&self, id: Id);

    /// Draws the position where `t` places the page at `scale` device pixels a page px and
    /// says whether it did: `false` when the page stands at rest, which its picture draws.
    /// `drawn` is the page's drawing recording what `asked` asks.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the position or a page it draws cannot be drawn.
    #[allow(clippy::too_many_arguments)]
    fn paint(
        &self,
        canvas: &Canvas<'_, P, C>,
        ui: &Ui,
        painter: &Painter,
        id: Id,
        state: &mut PageState<C>,
        drawn: &Arc<P::Drawing>,
        asked: DrawnFor,
        t: &SlideTransform,
        scale: f64,
    ) -> Result<bool, CanvasError>;

    /// Draws ahead, for a canvas of `rect`, every frame of the position `canvas` shows
    /// ([`Canvas::prepare_frame`] for each).
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the position or a page it draws cannot be drawn.
    fn prepare(
        &self,
        canvas: &Canvas<'_, P, C>,
        ctx: &Context,
        rect: Rect,
        state: &mut PageState<C>,
        ahead: AheadLimits,
    ) -> Result<Prepared, CanvasError>;

    /// Draws ahead the layers of the position on `drawn` (recording what `asked` asks) at
    /// `scale`; `None` when the page stands at rest, which its picture draws.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the position or a page it draws cannot be drawn.
    #[allow(clippy::too_many_arguments)]
    fn prepare_played(
        &self,
        canvas: &Canvas<'_, P, C>,
        ctx: &Context,
        state: &mut PageState<C>,
        drawn: &Arc<P::Drawing>,
        asked: DrawnFor,
        scale: f64,
        ahead: AheadLimits,
    ) -> Result<Option<Prepared>, CanvasError>;
}
