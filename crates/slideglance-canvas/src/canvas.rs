//! The widget: a slide placed in the space it is given, its picture, the boxes a caller
//! highlights, and in edit mode the selection, its handles and what a drag would do, with
//! pointer and key input turned into [`Intent`]s. Both modes draw the same picture and hit
//! test the same boxes; edit mode only adds input and the overlay.

use std::collections::BTreeSet;

use egui::{
    Color32, Event, EventFilter, Key, KeyboardShortcut, Modifiers, PointerButton, Pos2, Rect,
    Response, Sense, Shape, Stroke, StrokeKind, TextureId, Ui, Vec2, pos2,
};
use slideglance_draw::{NodeKey, Rect as SlideRect};
use slideglance_model::deck::Deck;
use slideglance_render::RenderOptions;
use slideglance_render::boxes::ElementBox;

use crate::drawn::{CanvasError, SlideCache};
use crate::edit::{Dragged, EditState, Handle, Intent, box_of, top_level};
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

/// ⌘+ (and ⌘=, the same key without ⇧), ⌘− and ⌘0: the next zoom step larger, smaller, and
/// the slide fitted to the space.
const ZOOM_IN: [KeyboardShortcut; 2] = [
    KeyboardShortcut::new(Modifiers::COMMAND, Key::Plus),
    KeyboardShortcut::new(Modifiers::COMMAND, Key::Equals),
];
const ZOOM_OUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Minus);
const ZOOM_FIT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Num0);

/// What the canvas keeps between frames: the zoom and how far a zoomed slide is scrolled,
/// edit mode's state, the boxes the caller highlights and the slides drawn.
#[derive(Default)]
pub struct CanvasState {
    pub zoom: Zoom,
    /// How far a slide larger than its space is scrolled, in screen points from its top left.
    pub pan: Vec2,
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
    /// What edit mode drew over the slide.
    pub overlay: Overlay,
    /// Why the slide could not be drawn.
    pub error: Option<CanvasError>,
}

/// A piece of the slide's picture drawn where a drag would leave the element it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ghost {
    /// Where it is drawn, in screen points.
    pub rect: Rect,
    /// The part of the slide's picture it shows, from 0 to 1 across and down the slide.
    pub uv: Rect,
}

/// The shapes edit mode draws over the slide, in screen points.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overlay {
    /// The selected elements' boxes, or the boxes a drag would leave them with.
    pub outlines: Vec<Rect>,
    /// The box of the element whose words are being edited.
    pub editing: Option<Rect>,
    /// The handles of the one element selected.
    pub handles: Vec<(Handle, Rect)>,
    /// The moved or stretched pictures of the elements a drag would move or resize: each
    /// element's pixels of the slide's picture as last drawn, cut by its box.
    pub ghosts: Vec<Ghost>,
    /// The rectangle a drag is drawing.
    pub marquee: Option<Rect>,
    /// The boxes of the elements drawn wholly outside the slide, where its picture shows
    /// nothing of them.
    pub off_slide: Vec<Rect>,
}

impl Overlay {
    /// What edit mode draws for `edit` on a slide of `size` with `boxes`, placed by `t`;
    /// `dragged` is what a drag in progress would leave.
    #[must_use]
    pub fn of(
        edit: &EditState,
        boxes: &[ElementBox],
        t: &SlideTransform,
        size: (f64, f64),
        dragged: Option<&Dragged>,
    ) -> Self {
        let slide = SlideRect::new(0.0, 0.0, size.0, size.1);
        let mut overlay = Overlay {
            off_slide: top_level(boxes)
                .filter_map(|b| b.rect)
                .filter(|r| intersection(*r, slide).is_none())
                .map(|r| t.rect_to_screen(r))
                .collect(),
            ..Overlay::default()
        };
        let moved: &[(NodeKey, SlideRect, SlideRect)] = match dragged {
            Some(Dragged::Boxes(moved)) => moved,
            Some(Dragged::Marquee(r)) => {
                overlay.marquee = Some(t.rect_to_screen(*r));
                &[]
            }
            None => &[],
        };
        let shown = |key: &NodeKey| {
            moved
                .iter()
                .find(|(k, _, _)| k == key)
                .map(|(_, _, to)| *to)
                .or_else(|| box_of(boxes, key))
        };
        overlay.outlines = edit
            .selected
            .iter()
            .filter_map(|key| Some(t.rect_to_screen(shown(key)?)))
            .collect();
        overlay.editing = edit
            .editing
            .as_ref()
            .and_then(|key| Some(t.rect_to_screen(box_of(boxes, key)?)));
        if let ([key], None) = (edit.selected.as_slice(), &edit.editing)
            && let Some(r) = shown(key)
        {
            overlay.handles = Handle::ALL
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
        overlay.ghosts = moved
            .iter()
            .filter_map(|(_, from, to)| ghost(*from, *to, slide, t))
            .collect();
        overlay
    }

    /// The handle under the screen point `p`.
    #[must_use]
    pub fn handle_at(&self, p: Pos2) -> Option<Handle> {
        self.handles
            .iter()
            .find(|(_, r)| r.expand(HANDLE_REACH - r.width() / 2.0).contains(p))
            .map(|(h, _)| *h)
    }

    /// Draws the overlay; `picture` is the slide's picture the ghosts are cut from.
    fn paint(&self, painter: &egui::Painter, picture: Option<TextureId>) {
        let accent = Color32::from_rgb(0x1a, 0x73, 0xe8);
        let grey = Color32::from_gray(0x80);
        for r in &self.off_slide {
            painter.extend(dashed(*r, Stroke::new(1.0, grey)));
        }
        if let Some(texture) = picture {
            // The slide's picture as last drawn, a little see-through, so the element left
            // behind shows under it.
            let tint = Color32::from_white_alpha(0xb0);
            for g in &self.ghosts {
                painter.image(texture, g.rect, g.uv, tint);
            }
        }
        for r in &self.outlines {
            painter.rect_stroke(*r, 0.0, Stroke::new(1.0, accent), StrokeKind::Outside);
        }
        if let Some(r) = self.editing {
            painter.extend(dashed(r.expand(2.0), Stroke::new(1.5, accent)));
        }
        if let Some(r) = self.marquee {
            painter.rect_filled(r, 0.0, accent.gamma_multiply(0.12));
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, accent), StrokeKind::Inside);
        }
        for (_, r) in &self.handles {
            painter.rect_filled(*r, 0.0, Color32::WHITE);
            painter.rect_stroke(*r, 0.0, Stroke::new(1.0, accent), StrokeKind::Inside);
        }
    }
}

/// The ghost of an element whose box `from` a drag would turn into `to`: the part of `from`
/// on the slide, cut from the slide's picture and mapped as `from` maps onto `to`. `None`
/// for an element wholly off the slide, whose pixels the picture does not hold.
fn ghost(from: SlideRect, to: SlideRect, slide: SlideRect, t: &SlideTransform) -> Option<Ghost> {
    let cut = intersection(from, slide)?;
    let ratio = |a: f64, b: f64| if a > 0.0 { b / a } else { 1.0 };
    let (sx, sy) = (ratio(from.width, to.width), ratio(from.height, to.height));
    let dest = SlideRect::new(
        to.x + (cut.x - from.x) * sx,
        to.y + (cut.y - from.y) * sy,
        cut.width * sx,
        cut.height * sy,
    );
    let uv = Rect::from_min_max(
        pos2((cut.x / slide.width) as f32, (cut.y / slide.height) as f32),
        pos2(
            (cut.right() / slide.width) as f32,
            (cut.bottom() / slide.height) as f32,
        ),
    );
    Some(Ghost {
        rect: t.rect_to_screen(dest),
        uv,
    })
}

/// The part `a` and `b` share; `None` where they share no area.
fn intersection(a: SlideRect, b: SlideRect) -> Option<SlideRect> {
    let (x0, y0) = (a.x.max(b.x), a.y.max(b.y));
    let (x1, y1) = (a.right().min(b.right()), a.bottom().min(b.bottom()));
    (x1 > x0 && y1 > y0).then(|| SlideRect::new(x0, y0, x1 - x0, y1 - y0))
}

/// The outline of `r` dashed.
fn dashed(r: Rect, stroke: Stroke) -> Vec<Shape> {
    let corners = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    Shape::dashed_line(&corners, stroke, 4.0, 3.0)
}

/// The slide widget.
pub struct Canvas<'a, 'o> {
    deck: &'a Deck,
    index: usize,
    options: &'a RenderOptions<'o>,
    mode: Mode,
    zoom: Option<Zoom>,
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
            zoom: None,
        }
    }

    #[must_use]
    pub fn mode(mut self, mode: Mode) -> Self {
        self.mode = mode;
        self
    }

    /// Shows the slide at `zoom` this frame, whatever the state's zoom, and takes no zoom
    /// key or scroll: a slide show's or a preview's slide.
    #[must_use]
    pub fn zoom(mut self, zoom: Zoom) -> Self {
        self.zoom = Some(zoom);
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
            overlay: Overlay::default(),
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
        if self.zoom.is_none() {
            self.zoom_input(ui, &out.response, state, size, rect);
        }
        let zoom = self.zoom.unwrap_or(state.zoom);
        let pan = match self.zoom {
            Some(_) => Vec2::ZERO,
            None => state.pan,
        };
        let t = SlideTransform::place(size, rect, zoom, pan);
        out.transform = Some(t);
        let painter = ui.painter_at(rect);
        let scale = f64::from(t.scale * ui.ctx().pixels_per_point());
        let picture =
            match state
                .cache
                .picture(ui.ctx(), self.deck, self.index, self.options, scale)
            {
                Ok((texture, _)) => {
                    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    painter.image(texture, t.slide_rect(size), uv, Color32::WHITE);
                    Some(texture)
                }
                Err(e) => {
                    out.error = Some(e);
                    None
                }
            };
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
        let before = Overlay::of(&state.edit, boxes, &t, size, None);
        // The modifiers held at the press, as the press reports them.
        let press = ui.input(|i| {
            i.events.iter().find_map(|e| match e {
                Event::PointerButton {
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers,
                    ..
                } => Some(*modifiers),
                _ => None,
            })
        });
        if let (Some(modifiers), Some(p)) = (press, pointer) {
            out.response.request_focus();
            let handle = before.handle_at(p);
            out.intents
                .extend(state.edit.press(boxes, t.to_slide(p), handle, modifiers));
        }
        let at = out.response.interact_pointer_pos().or(pointer);
        if ui.input(|i| i.pointer.primary_released())
            && state.edit.drag.is_some()
            && let Some(p) = at
        {
            out.intents.extend(state.edit.release(boxes, t.to_slide(p)));
        }
        if out.response.has_focus() {
            let filter = EventFilter {
                tab: true,
                horizontal_arrows: true,
                vertical_arrows: true,
                escape: true,
            };
            ui.memory_mut(|m| m.set_focus_lock_filter(out.response.id, filter));
            for event in ui.input(|i| i.filtered_events(&filter)) {
                out.intents
                    .extend(state.edit.event(&event, boxes, |k| drawn.holds_text(k)));
            }
        }
        let dragged = at.and_then(|p| state.edit.dragged(boxes, t.to_slide(p)));
        out.overlay = Overlay::of(&state.edit, boxes, &t, size, dragged.as_ref());
        out.overlay.paint(&painter, picture);
        out
    }

    /// ⌘+, ⌘− and ⌘0 while no other widget has the keyboard, and scrolling over a slide
    /// larger than its space. A zoom step starts from the scale the slide is shown at now.
    fn zoom_input(
        &self,
        ui: &Ui,
        response: &Response,
        state: &mut CanvasState,
        size: (f64, f64),
        rect: Rect,
    ) {
        let free = ui
            .ctx()
            .memory(|m| m.focused().is_none_or(|id| id == response.id));
        if free {
            let shown = SlideTransform::place(size, rect, state.zoom, state.pan).scale;
            let (larger, smaller, fit) = ui.input_mut(|i| {
                (
                    ZOOM_IN.iter().any(|k| i.consume_shortcut(k)),
                    i.consume_shortcut(&ZOOM_OUT),
                    i.consume_shortcut(&ZOOM_FIT),
                )
            });
            if fit {
                state.zoom = Zoom::Fit;
            } else if larger || smaller {
                state.zoom = Zoom::step(shown, larger);
            }
        }
        if response.hovered() {
            let scrolled = ui.input(|i| i.smooth_scroll_delta);
            state.pan -= scrolled;
        }
        state.pan = SlideTransform::clamp_pan(size, rect, state.zoom, state.pan);
    }
}
