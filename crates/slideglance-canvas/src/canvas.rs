//! The widget: a slide placed in the space it is given, its picture, the boxes a caller
//! highlights, and in edit mode the selected element's box and handles, with pointer and key
//! input turned into [`Intent`]s. Both modes draw the same picture and hit test the same
//! boxes; edit mode only adds input and the overlay.

use std::collections::BTreeSet;

use egui::{Color32, EventFilter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2};
use slideglance_draw::{NodeKey, Rect as SlideRect};
use slideglance_model::deck::Deck;
use slideglance_render::RenderOptions;
use slideglance_render::boxes::ElementBox;

use crate::drawn::{CanvasError, SlideCache};
use crate::edit::{EditState, Handle, Intent};
use crate::transform::{SlideTransform, Zoom};

/// What the canvas does with input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Draws the slide and reports the element under the pointer; changes nothing.
    View,
    /// Also selects, moves and resizes elements, handing back [`Intent`]s.
    Edit,
}

/// How far from a handle, in screen points, a press still takes it.
pub const HANDLE_REACH: f32 = 6.0;

/// What the canvas keeps between frames: the zoom, edit mode's state, the boxes the caller
/// highlights and the slides drawn.
#[derive(Default)]
pub struct CanvasState {
    pub zoom: Zoom,
    pub edit: EditState,
    /// Boxes on the slide to mark, in slide px: what a search found.
    pub highlights: Vec<SlideRect>,
    cache: SlideCache,
}

impl CanvasState {
    /// Drops what the canvas keeps of the slides a build changed, or of every slide.
    pub fn invalidate(&mut self, all: bool, slides: &BTreeSet<String>) {
        self.cache.invalidate(all, slides);
    }

    /// The drawings and pictures kept.
    #[must_use]
    pub fn cache(&self) -> &SlideCache {
        &self.cache
    }

    /// The drawings and pictures kept, for a caller that draws slides of its own (a slide
    /// list) through the same bound.
    pub fn cache_mut(&mut self) -> &mut SlideCache {
        &mut self.cache
    }
}

/// What one frame of the canvas did.
pub struct CanvasOutput {
    pub response: Response,
    /// What edit mode asks the owner of the deck to do, in the order it was asked.
    pub intents: Vec<Intent>,
    /// The element under the pointer.
    pub hovered: Option<NodeKey>,
    /// Where the slide stood, when it was drawn.
    pub transform: Option<SlideTransform>,
    /// Why the slide could not be drawn.
    pub error: Option<CanvasError>,
}

/// The shapes edit mode draws over the slide, in screen points.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overlay {
    /// The selected element's box, or the box a drag would leave it with.
    pub outline: Option<Rect>,
    /// The selected element's handles.
    pub handles: Vec<(Handle, Rect)>,
}

impl Overlay {
    /// What edit mode draws for `edit` on a slide with `boxes`, placed by `t`; `dragged` is
    /// the box a drag in progress would leave the selected element with.
    #[must_use]
    pub fn of(
        edit: &EditState,
        boxes: &[ElementBox],
        t: &SlideTransform,
        dragged: Option<SlideRect>,
    ) -> Self {
        let Some(key) = &edit.selected else {
            return Overlay::default();
        };
        let Some(r) = dragged.or_else(|| boxes.iter().find(|b| &b.key == key).and_then(|b| b.rect))
        else {
            return Overlay::default();
        };
        Overlay {
            outline: Some(t.rect_to_screen(r)),
            handles: Handle::ALL
                .iter()
                .map(|h| {
                    let (x, y) = h.point(r);
                    (
                        *h,
                        Rect::from_center_size(t.to_screen(x, y), egui::vec2(7.0, 7.0)),
                    )
                })
                .collect(),
        }
    }

    /// The handle under the screen point `p`.
    #[must_use]
    pub fn handle_at(&self, p: Pos2) -> Option<Handle> {
        self.handles
            .iter()
            .find(|(_, r)| r.expand(HANDLE_REACH - r.width() / 2.0).contains(p))
            .map(|(h, _)| *h)
    }

    fn paint(&self, painter: &egui::Painter) {
        let accent = Color32::from_rgb(0x1a, 0x73, 0xe8);
        if let Some(r) = self.outline {
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, accent), StrokeKind::Outside);
        }
        for (_, r) in &self.handles {
            painter.rect_filled(*r, 0.0, Color32::WHITE);
            painter.rect_stroke(*r, 0.0, Stroke::new(1.0, accent), StrokeKind::Inside);
        }
    }
}

/// The slide widget.
pub struct Canvas<'a, 'o> {
    deck: &'a Deck,
    index: usize,
    options: &'a RenderOptions<'o>,
    mode: Mode,
}

impl<'a, 'o> Canvas<'a, 'o> {
    /// The slide at `index` of `deck`, drawn with `options`, in view mode.
    #[must_use]
    pub fn new(deck: &'a Deck, index: usize, options: &'a RenderOptions<'o>) -> Self {
        Canvas {
            deck,
            index,
            options,
            mode: Mode::View,
        }
    }

    #[must_use]
    pub fn mode(mut self, mode: Mode) -> Self {
        self.mode = mode;
        self
    }

    /// Draws the slide in all the space `ui` has left and takes this frame's input.
    pub fn show(self, ui: &mut Ui, state: &mut CanvasState) -> CanvasOutput {
        let sense = match self.mode {
            Mode::View => Sense::hover(),
            Mode::Edit => Sense::click_and_drag(),
        };
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), sense);
        let mut out = CanvasOutput {
            response,
            intents: Vec::new(),
            hovered: None,
            transform: None,
            error: None,
        };
        let drawn = match state.cache.drawn(self.deck, self.index, self.options) {
            Ok(d) => d,
            Err(e) => {
                out.error = Some(e);
                return out;
            }
        };
        let size = drawn.size();
        let t = SlideTransform::place(size, rect, state.zoom);
        out.transform = Some(t);
        let painter = ui.painter_at(rect);
        let scale = f64::from(t.scale * ui.ctx().pixels_per_point());
        match state
            .cache
            .picture(ui.ctx(), self.deck, self.index, self.options, scale)
        {
            Ok((texture, _)) => {
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                painter.image(texture, t.slide_rect(size), uv, Color32::WHITE);
            }
            Err(e) => out.error = Some(e),
        }
        let mark = Color32::from_rgba_unmultiplied(0xff, 0xc1, 0x07, 0x60);
        for r in &state.highlights {
            painter.rect_filled(t.rect_to_screen(*r), 0.0, mark);
        }
        let pointer = out.response.hover_pos();
        out.hovered = pointer.and_then(|p| {
            let (x, y) = t.to_slide(p);
            drawn.element_at(x, y).cloned()
        });
        if self.mode == Mode::View {
            return out;
        }

        let boxes = &drawn.boxes;
        let before = Overlay::of(&state.edit, boxes, &t, None);
        let press = ui.input(|i| i.pointer.primary_pressed());
        if press && let Some(p) = pointer {
            out.response.request_focus();
            let handle = before.handle_at(p);
            out.intents
                .extend(state.edit.press(boxes, t.to_slide(p), handle));
        }
        let at = out.response.interact_pointer_pos().or(pointer);
        if ui.input(|i| i.pointer.primary_released())
            && state.edit.drag.is_some()
            && let Some(p) = at
        {
            out.intents.extend(state.edit.release(t.to_slide(p)));
        }
        if out.response.has_focus() {
            let filter = EventFilter {
                tab: false,
                horizontal_arrows: true,
                vertical_arrows: true,
                escape: true,
            };
            ui.memory_mut(|m| m.set_focus_lock_filter(out.response.id, filter));
            for event in ui.input(|i| i.filtered_events(&filter)) {
                out.intents.extend(state.edit.event(&event));
            }
        }
        let dragged = at
            .and_then(|p| state.edit.dragged_box(boxes, t.to_slide(p)))
            .map(|(_, r)| r);
        Overlay::of(&state.edit, boxes, &t, dragged).paint(&painter);
        out
    }
}
