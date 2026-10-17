//! The widget: a slide placed in the space it is given, its picture, the boxes a caller
//! highlights, and in edit mode the selection, the caret and the handles, with pointer and
//! key input turned into [`Intent`]s.

use std::collections::BTreeSet;

use egui::output::IMEOutput;
use egui::{
    Color32, EventFilter, IMEPurpose, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2,
};
use slideglance_draw::{NodeKey, Rect as SlideRect};
use slideglance_model::deck::Deck;
use slideglance_render::RenderOptions;
use slideglance_render::boxes::ElementBox;
use slideglance_render::boxes::text::SlideCharBox;

use crate::drawn::{CanvasError, SlideCache};
use crate::edit::{EditState, Handle, Intent, Selection};
use crate::text::BodyText;
use crate::transform::{SlideTransform, Zoom};

/// What the canvas does with input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Draws the slide and reports the element under the pointer; changes nothing.
    View,
    /// Also selects, places the caret, composes and drags, handing back [`Intent`]s.
    Edit,
}

/// How far from a handle, in screen points, a press still takes it.
pub const HANDLE_REACH: f32 = 6.0;

/// What the canvas keeps between frames: the zoom, edit mode's state, the boxes the caller
/// highlights and the slides drawn.
#[derive(Default)]
pub struct CanvasState {
    pub zoom: Option<Zoom>,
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
    /// The selected range of words, one box a line.
    pub selected: Vec<Rect>,
    /// The caret, as a line.
    pub caret: Option<[Pos2; 2]>,
    /// The lines under what an IME is composing.
    pub composing: Vec<[Pos2; 2]>,
}

impl Overlay {
    /// What edit mode draws for `edit` on a slide with `boxes` and `chars`, placed by `t`;
    /// `dragged` is the box a drag in progress would leave an element with.
    #[must_use]
    pub fn of(
        edit: &EditState,
        boxes: &[ElementBox],
        chars: &[SlideCharBox],
        t: &SlideTransform,
        dragged: Option<SlideRect>,
    ) -> Self {
        let mut out = Overlay::default();
        match &edit.selection {
            Selection::None => {}
            Selection::Element(key) => {
                let Some(r) =
                    dragged.or_else(|| boxes.iter().find(|b| &b.key == key).and_then(|b| b.rect))
                else {
                    return out;
                };
                out.outline = Some(t.rect_to_screen(r));
                out.handles = Handle::ALL
                    .iter()
                    .map(|h| {
                        let (x, y) = h.point(r);
                        (
                            *h,
                            Rect::from_center_size(t.to_screen(x, y), egui::vec2(7.0, 7.0)),
                        )
                    })
                    .collect();
            }
            Selection::Text(te) => {
                let Some(text) = BodyText::of(chars, &te.body) else {
                    return out;
                };
                out.outline = Some(t.rect_to_screen(text.bounds()));
                out.selected = text
                    .range_rects(te.range())
                    .into_iter()
                    .map(|r| t.rect_to_screen(r))
                    .collect();
                out.caret = text
                    .caret(te.caret)
                    .map(|c| [t.to_screen(c.x, c.y), t.to_screen(c.right(), c.bottom())]);
                if let Some(range) = te.composing {
                    out.composing = text
                        .range_rects(range)
                        .into_iter()
                        .map(|r| {
                            let r = t.rect_to_screen(r);
                            match text.is_vertical() {
                                false => [r.left_bottom(), r.right_bottom()],
                                true => [r.left_top(), r.left_bottom()],
                            }
                        })
                        .collect();
                }
            }
        }
        out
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
        for r in &self.selected {
            painter.rect_filled(*r, 0.0, accent.gamma_multiply(0.3));
        }
        if let Some(r) = self.outline {
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, accent), StrokeKind::Outside);
        }
        for (_, r) in &self.handles {
            painter.rect_filled(*r, 0.0, Color32::WHITE);
            painter.rect_stroke(*r, 0.0, Stroke::new(1.0, accent), StrokeKind::Inside);
        }
        for line in &self.composing {
            painter.line_segment(*line, Stroke::new(1.5, Color32::BLACK));
        }
        if let Some(line) = self.caret {
            painter.line_segment(line, Stroke::new(1.5, Color32::BLACK));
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
        let t = SlideTransform::place(size, rect, state.zoom.unwrap_or(Zoom::Fit));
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

        let (boxes, chars) = (&drawn.boxes, &drawn.chars);
        let before = Overlay::of(&state.edit, boxes, chars, &t, None);
        let press = ui.input(|i| i.pointer.primary_pressed());
        if press && let Some(p) = pointer {
            out.response.request_focus();
            let shift = ui.input(|i| i.modifiers.shift);
            let handle = before.handle_at(p);
            out.intents.extend(
                state
                    .edit
                    .press(boxes, chars, t.to_slide(p), 1, shift, handle),
            );
        }
        if out.response.double_clicked()
            && let Some(p) = out.response.interact_pointer_pos()
        {
            out.intents.extend(
                state
                    .edit
                    .press(boxes, chars, t.to_slide(p), 2, false, None),
            );
        }
        let at = out.response.interact_pointer_pos().or(pointer);
        if out.response.dragged()
            && let Some(p) = at
        {
            state.edit.drag_to(chars, t.to_slide(p));
        }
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
                out.intents.extend(state.edit.event(chars, &event));
            }
        }

        let dragged = at
            .and_then(|p| state.edit.dragged_box(boxes, t.to_slide(p)))
            .map(|(_, r)| r);
        let overlay = Overlay::of(&state.edit, boxes, chars, &t, dragged);
        overlay.paint(&painter);
        if out.response.has_focus()
            && let (Selection::Text(_), Some(caret), Some(bounds)) =
                (&state.edit.selection, overlay.caret, overlay.outline)
        {
            let cursor_rect = Rect::from_two_pos(caret[0], caret[1]);
            ui.ctx().output_mut(|o| {
                o.ime = Some(IMEOutput {
                    purpose: IMEPurpose::Normal,
                    rect: bounds,
                    cursor_rect,
                    should_interrupt_composition: false,
                });
            });
        }
        out
    }
}
