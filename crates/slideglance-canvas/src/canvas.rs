//! The widget: a slide placed in the space it is given, its picture, the boxes a caller
//! highlights, and in edit mode the selection, its handles, the caret and what a drag would
//! do, with pointer and key input turned into [`Intent`]s. Both modes draw the same picture.
//! View mode reports the element whose box is under the pointer; edit mode draws the slide
//! with its edit geometry and takes presses by each element's outline under the hit rule
//! (`typecore_canvas::hit`).

use std::collections::VecDeque;
use std::sync::Arc;

use egui::epaint::Vertex;
use egui::output::IMEOutput;
use egui::{
    Color32, Context, Event, EventFilter, IMEPurpose, Key, KeyboardShortcut, Mesh, Modifiers,
    PointerButton, Pos2, Rect, Response, Role, Sense, Shadow, Shape, Stroke, StrokeKind, TextureId,
    Ui, UiBuilder, Vec2, WidgetInfo, pos2,
};
use slideglance_draw::{Affine, NodeKey, Point, Rect as SlideRect};
use slideglance_raster::ImageCache;

use crate::composed::{ComposeWork, ComposedSlide, composition_range, wanted};
use crate::drawn::PageStore;
use crate::drawn::{Ahead, picture_scale};
use crate::edit::{Asked, Drag, Dragged, EditState, Intent, Trigger, Words, box_of, top_level};
use crate::linked_marks::{self, LinkedMark};
use crate::scene::{Prepared, Scene};
use crate::view_lines::{self, ViewLines};
use typecore_canvas::drag_tip::{self, TipLabels};
use typecore_canvas::error::CanvasError;
use typecore_canvas::handle::Handle;
use typecore_canvas::handle::handles;
use typecore_canvas::highlight::{Highlight, MarkSlot};
use typecore_canvas::hit::{Answers, Laid};
use typecore_canvas::page::{DrawnFor, Need, PageDrawer, PageDrawing};
use typecore_canvas::place::{Mark, SlideLayout};
use typecore_canvas::pointed::{Pointed, lands};
use typecore_canvas::style::{HandleShape, OverlayStyle};
use typecore_canvas::surface::Surface;
use typecore_canvas::transform::{Arrangement, SlideTransform, Zoom};
use typecore_registry::part::PartChanges;

/// What the canvas does with input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Draws the slide and reports the element under the pointer; changes nothing.
    View,
    /// Also selects, moves, resizes, turns and adjusts elements and edits their words,
    /// handing back [`Intent`]s.
    Edit,
    /// Also selects one element at a time and the words it draws, to copy them, handing back
    /// [`Intent::Select`] and [`Intent::Text`] only: edit mode's selection without its
    /// changes (`crate::edit::read`). The slide shown is drawn with its edit geometry from the
    /// first press on it.
    Read,
}

/// How far apart, in screen points, the two presses of a double click may be.
const DOUBLE_REACH: f32 = 6.0;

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
/// edit mode's state, the boxes the caller highlights and the slides drawn. A product keeps it
/// inside its own state, beside what its own panes and shows keep (`crate::PageState`).
pub struct PageState<C: PageStore> {
    pub zoom: Zoom,
    /// How far a slide larger than its space is scrolled, in screen points from its top left.
    pub pan: Vec2,
    pub edit: EditState,
    /// Boxes on the slide to mark: what a search found, an element a comment points at.
    pub highlights: Vec<Highlight>,
    /// How edit mode's overlay is drawn, or that it is not drawn.
    pub overlay_style: OverlayStyle,
    /// The gridlines and drawing guides edit mode draws over the slide, which the owner names.
    pub view_lines: ViewLines,
    /// The words of the tip a move, a resize or a turn shows beside the pointer, which the
    /// owner names; no tip without them.
    pub tip_labels: Option<TipLabels>,
    pub(crate) cache: C,
    /// The slide shown drawn with the edits of words not built yet.
    composed: ComposedSlide<C::Drawing>,
    /// When and where read mode's last primary press was, to tell a double click where the
    /// host gives no click counts.
    last_press: Option<(f64, Pos2)>,
    /// The click count the system gave each primary press since the last frame, in order
    /// ([`PageState::press_counts`]).
    click_counts: VecDeque<u32>,
    /// Where the input method's candidates were last placed while words are edited.
    ime_rect: Option<Rect>,
}

impl<C: PageStore> Default for PageState<C> {
    fn default() -> Self {
        PageState {
            zoom: Zoom::default(),
            pan: Vec2::default(),
            edit: EditState::default(),
            highlights: Vec::new(),
            overlay_style: OverlayStyle::default(),
            view_lines: ViewLines::default(),
            tip_labels: None,
            cache: C::default(),
            composed: ComposedSlide::default(),
            last_press: None,
            click_counts: VecDeque::new(),
            ime_rect: None,
        }
    }
}

impl<C: PageStore> PageState<C> {
    /// Drops what the canvas keeps of the pages a build changed, or of every page.
    pub fn invalidate(&mut self, changes: &PartChanges) {
        self.cache.invalidate(changes);
    }

    /// Lets go of the pictures larger than a slide list's, which the normal view draws again
    /// at its own size. Pictures of the page `keep` stay, to stand in for its picture at the
    /// size now drawn.
    pub fn release_larger(&mut self, keep: &str) {
        self.cache.release_larger_than(LIST_PICTURE_BYTES, keep);
    }

    /// The click count the system gave each primary press of the coming frame, in the order
    /// pressed: 1 for a press, 2 for the second of a double click, 3 for a triple click. The
    /// system counts by the events' own times, so a double click is told however late its
    /// frame is drawn; a press it gives no count for is told by the frames' times. The counts
    /// replace those of an earlier frame the canvas did not read (a press on another screen),
    /// so a count is only ever paired with a press of its own frame.
    pub fn press_counts(&mut self, counts: impl IntoIterator<Item = u32>) {
        self.click_counts = counts.into_iter().collect();
    }

    /// What drawing the edits of words not built yet has cost since the canvas was made: the
    /// elements drawn again alone and the boxes of the picture rastered again.
    #[must_use]
    pub fn compose_work(&self) -> ComposeWork {
        self.composed.work()
    }

    /// The drawings and pictures kept.
    #[must_use]
    pub fn cache(&self) -> &C {
        &self.cache
    }

    /// Decodes every picture from now on into `images`, which the app's other windows share
    /// ([`crate::PageCache::share_images`]).
    pub fn share_images(&mut self, images: Arc<ImageCache>) {
        self.cache.share_images(images);
    }

    /// The drawings and pictures kept, for a caller that draws slides of its own (a slide
    /// list) through the same bound.
    pub fn cache_mut(&mut self) -> &mut C {
        &mut self.cache
    }
}

/// The bytes of the largest picture of a slide list (a preview about 400 pixels wide): pictures
/// larger than this are a view's own, drawn for its size.
const LIST_PICTURE_BYTES: usize = 1 << 20;

/// What one frame of the canvas did.
pub struct CanvasOutput {
    pub response: Response,
    /// What edit mode asks the owner of the deck to do, in the order it was asked.
    pub intents: Vec<Intent>,
    /// The element under the pointer: in view mode the one whose box is smallest around it,
    /// in edit mode the one the hit rule picks.
    pub hovered: Option<NodeKey>,
    /// Where the slide stood, when it was drawn.
    pub transform: Option<SlideTransform>,
    /// The rectangle the slide is drawn in on the screen, when it was drawn.
    pub slide: Option<Rect>,
    /// What edit mode drew over the slide.
    pub overlay: Overlay,
    /// Why the slide could not be drawn.
    pub error: Option<CanvasError>,
    /// Whether the slide's picture is still being drawn and nothing of it was shown
    /// ([`Canvas::ahead`]); the host may mark the place.
    pub waiting: bool,
    /// Whether the picture shown stands in for the one being drawn: a picture of the slide at
    /// another size, stretched until the one asked for lands.
    pub standing: bool,
    /// Whether the whole slide lies within its space, none of it scrolled out of sight.
    pub fits: bool,
    /// In edit mode, the place for the caller's marks over an element: above the slide and
    /// its highlights, under the selection and its handles.
    pub marks: Option<MarkSlot>,
}

/// A piece of the slide's picture drawn where a drag would leave the element it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ghost {
    /// Where its corners are drawn, in screen points, from the piece's top left clockwise.
    pub corners: [Pos2; 4],
    /// The part of the slide's picture it shows, from 0 to 1 across and down the slide.
    pub uv: Rect,
}

/// The shapes edit mode draws over the slide, in screen points. A box is drawn as its four
/// corners, from its top left clockwise as it stands unturned, so a turned element's box turns
/// with it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overlay {
    /// The selected elements' boxes, or the boxes a drag would leave them with.
    pub outlines: Vec<[Pos2; 4]>,
    /// The box of the element whose words are being edited.
    pub editing: Option<[Pos2; 4]>,
    /// The handles of the one element selected, each with the square it is drawn in.
    pub handles: Vec<(Handle, Rect)>,
    /// The moved, stretched or turned pictures of the elements a drag would change: each
    /// element's pixels of the slide's picture as last drawn, cut by the box it is drawn in.
    pub ghosts: Vec<Ghost>,
    /// The rectangle a drag is drawing.
    pub marquee: Option<Rect>,
    /// The box an armed draw is sizing: the outline of the element it draws.
    pub drawn: Option<Rect>,
    /// The boxes of the elements drawn wholly outside the slide, where its picture shows
    /// nothing of them.
    pub off_slide: Vec<Rect>,
    /// The caret, across its line's strip, while nothing is selected in the words.
    pub caret: Option<[Pos2; 2]>,
    /// The boxes the selected words cover, one a line and a run of one direction.
    pub selection: Vec<[Pos2; 4]>,
    /// The underline of an input method's composition, one segment a line and a run; true for
    /// the clause being converted.
    pub composition: Vec<([Pos2; 2], bool)>,
    /// The caret of the words being edited, drawn or not (a selection hides it): where an
    /// input method places its candidates.
    pub ime_caret: Option<[Pos2; 2]>,
    /// A dragged connector: from its end left alone to where the dragged end would stand.
    pub connector: Option<[Pos2; 2]>,
    /// The connection sites of the element under a dragged connector end.
    pub sites: Vec<Pos2>,
    /// The frame of the layout container a drop would go into.
    pub container: Option<Rect>,
    /// The insertion line where a drop among the container's children would go.
    pub insertion: Option<[Pos2; 2]>,
    /// The grid cells a drop would take, and whether another item is there.
    pub cells: Option<(Rect, bool)>,
    /// The outline an adjust drag would leave, path by path, and whether each path closes.
    pub adjusted: Vec<(Vec<Pos2>, bool)>,
    /// The marks of the slide's linked text.
    pub linked: Vec<LinkedMark>,
}

impl Overlay {
    /// What edit mode draws for `edit` on a slide of `size` read through `slide`, placed by
    /// `t`; `dragged` is what a drag in progress would leave.
    #[must_use]
    pub fn of(
        edit: &EditState,
        slide: &dyn Answers,
        t: &SlideTransform,
        size: (f64, f64),
        dragged: Option<&Dragged>,
    ) -> Self {
        let boxes = slide.boxes();
        let bounds = SlideRect::new(0.0, 0.0, size.0, size.1);
        let screen = |p: Point| t.to_screen(p.x, p.y);
        let mut overlay = Overlay {
            off_slide: top_level(boxes)
                .filter_map(|b| b.rect)
                .filter(|r| intersection(*r, bounds).is_none())
                .map(|r| t.rect_to_screen(r))
                .collect(),
            ..Overlay::default()
        };
        let maps: &[(NodeKey, Affine)] = match dragged {
            Some(Dragged::Maps(maps)) => maps,
            Some(Dragged::Marquee(r)) => {
                overlay.marquee = Some(t.rect_to_screen(*r));
                &[]
            }
            Some(Dragged::Draw(r)) => {
                overlay.drawn = Some(t.rect_to_screen(*r));
                &[]
            }
            Some(Dragged::End {
                fixed, to, sites, ..
            }) => {
                overlay.connector = Some([screen(*fixed), screen(*to)]);
                overlay.sites = sites.iter().map(|p| screen(*p)).collect();
                &[]
            }
            Some(Dragged::Place { maps, drop }) => {
                overlay.container = Some(t.rect_to_screen(drop.container));
                match drop.mark {
                    Mark::Line([a, b]) => overlay.insertion = Some([screen(a), screen(b)]),
                    Mark::Cells { area, taken } => {
                        overlay.cells = Some((t.rect_to_screen(area), taken));
                    }
                }
                maps
            }
            Some(Dragged::Adjust { outline, .. }) => {
                overlay.adjusted = outline
                    .iter()
                    .map(|part| {
                        (
                            part.points.iter().map(|p| screen(*p)).collect(),
                            part.closed,
                        )
                    })
                    .collect();
                &[]
            }
            None => &[],
        };
        let map_of = |key: &NodeKey| {
            maps.iter()
                .find(|(k, _)| k == key)
                .map_or(Affine::IDENTITY, |(_, m)| *m)
        };
        overlay.outlines = edit
            .selected
            .iter()
            .filter_map(|key| {
                let m = map_of(key);
                Some(quad(slide, key)?.map(|p| screen(m.apply(p))))
            })
            .collect();
        let words = edit.editing.as_ref();
        // A cell's words are framed by the cell, a shape's by the shape.
        overlay.editing = words.and_then(|w| match w.cell {
            Some((row, column)) => {
                let e = slide.element(&w.key)?;
                let cell = e
                    .cells
                    .iter()
                    .find(|c| (c.row, c.column) == (row, column))?;
                Some(e.cell_corners(cell).map(screen))
            }
            None => Some(quad(slide, &w.key)?.map(screen)),
        });
        if let ([key], None) = (edit.selected.as_slice(), words)
            && let Some(e) = slide.element(key)
        {
            let m = map_of(key);
            let scale = f64::from(t.scale);
            overlay.handles = handles(e, scale)
                .into_iter()
                .map(|(h, p)| {
                    let p = match (h, dragged) {
                        (Handle::Adjust(i), Some(Dragged::Adjust { index, at, .. }))
                            if i == *index =>
                        {
                            *at
                        }
                        (Handle::End(end), Some(Dragged::End { to, .. }))
                            if matches!(&edit.drag, Some(Drag::End { end: e, .. }) if *e == end) =>
                        {
                            *to
                        }
                        _ => m.apply(p),
                    };
                    (h, Rect::from_center_size(screen(p), egui::vec2(7.0, 7.0)))
                })
                .collect();
        }
        overlay.ghosts = maps
            .iter()
            .filter_map(|(key, m)| ghost(box_of(boxes, key)?, *m, bounds, t))
            .collect();
        overlay.linked = linked_marks::marks(edit, slide, &screen);
        if let Some(w) = words
            && let Some(body) = slide.body(&w.key, w.cell)
        {
            let selected = w.selection();
            match &w.composition {
                // The words are drawn with the composition in place of the selection: it is
                // underlined, its clause being converted more thickly, the caret stands after
                // it, and the input method's candidates go to the clause or, without one, to
                // the caret.
                Some(c) => {
                    let (range, active) =
                        composition_range(selected.start, &c.text, c.active.as_ref());
                    overlay.composition = body
                        .composition_marks(range, active)
                        .iter()
                        .map(|m| ([screen(m.from), screen(m.to)], m.active))
                        .collect();
                    overlay.caret = body
                        .caret(range.end)
                        .map(|c| [screen(c.from), screen(c.to)]);
                    overlay.ime_caret = body
                        .caret(active.map_or(range.end, |a| a.start))
                        .map(|c| [screen(c.from), screen(c.to)]);
                }
                None => {
                    overlay.selection = body
                        .selection_rects(selected)
                        .iter()
                        .map(|r| r.quad.corners.map(screen))
                        .collect();
                    if selected.is_empty() {
                        overlay.caret = body
                            .caret(w.cursor.pos)
                            .map(|c| [screen(c.from), screen(c.to)]);
                    }
                    overlay.ime_caret = body
                        .caret(w.cursor.pos)
                        .map(|c| [screen(c.from), screen(c.to)]);
                }
            }
        }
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

    /// The overlay with every handle `size` screen points across, about the same centre.
    #[must_use]
    pub fn with_handle_size(mut self, size: f32) -> Self {
        for (_, r) in &mut self.handles {
            *r = Rect::from_center_size(r.center(), egui::vec2(size, size));
        }
        self
    }

    /// Draws the overlay in `style`; `picture` is the slide's picture the ghosts are cut from.
    /// A style not painted draws nothing.
    fn paint(&self, painter: &egui::Painter, picture: Option<TextureId>, style: &OverlayStyle) {
        if !style.painted {
            return;
        }
        let accent = style.accent;
        let grey = style.muted;
        let ink = style.ink;
        let line = Stroke::new(style.stroke, accent);
        let dashed = |q: &[Pos2; 4], stroke: Stroke| {
            let corners = [q[0], q[1], q[2], q[3], q[0]];
            Shape::dashed_line(&corners, stroke, style.dash.0, style.dash.1)
        };
        for r in &self.off_slide {
            painter.extend(dashed(&r_corners(*r), Stroke::new(style.stroke, grey)));
        }
        if let Some(texture) = picture {
            // The slide's picture as last drawn, a little see-through, so the element left
            // behind shows under it.
            let tint = Color32::from_white_alpha(style.ghost_alpha);
            for g in &self.ghosts {
                let mut mesh = Mesh::with_texture(texture);
                let uv = [
                    g.uv.left_top(),
                    g.uv.right_top(),
                    g.uv.right_bottom(),
                    g.uv.left_bottom(),
                ];
                for (pos, uv) in g.corners.iter().zip(uv) {
                    mesh.vertices.push(Vertex {
                        pos: *pos,
                        uv,
                        color: tint,
                    });
                }
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(0, 2, 3);
                painter.add(Shape::mesh(mesh));
            }
        }
        linked_marks::paint(&self.linked, painter, style);
        for q in &self.selection {
            painter.add(Shape::convex_polygon(
                q.to_vec(),
                accent.gamma_multiply(style.selection_fill),
                Stroke::NONE,
            ));
        }
        for q in &self.outlines {
            painter.add(Shape::closed_line(q.to_vec(), line));
        }
        if let Some(q) = self.editing {
            painter.extend(dashed(&q, Stroke::new(style.frame_stroke, accent)));
        }
        if let Some(r) = self.marquee {
            painter.rect_filled(r, 0.0, accent.gamma_multiply(style.marquee_fill));
            painter.rect_stroke(r, 0.0, line, StrokeKind::Inside);
        }
        if let Some(r) = self.drawn {
            painter.extend(dashed(
                &r_corners(r),
                Stroke::new(style.frame_stroke, accent),
            ));
        }
        if let Some((r, taken)) = self.cells {
            let fill = match taken {
                true => style.taken,
                false => accent,
            };
            painter.rect_filled(r, 0.0, fill.gamma_multiply(style.cells_fill));
            painter.rect_stroke(
                r,
                0.0,
                Stroke::new(style.frame_stroke, fill),
                StrokeKind::Inside,
            );
        }
        if let Some(r) = self.container {
            painter.rect_stroke(r, 0.0, line, StrokeKind::Inside);
        }
        if let Some([a, b]) = self.insertion {
            painter.line_segment([a, b], Stroke::new(style.strong_stroke, accent));
        }
        for (points, closed) in &self.adjusted {
            painter.add(match closed {
                true => Shape::closed_line(points.clone(), line),
                false => Shape::line(points.clone(), line),
            });
        }
        if let Some([a, b]) = self.connector {
            painter.line_segment([a, b], line);
        }
        for p in &self.sites {
            painter.circle(
                *p,
                style.site_radius,
                style.handle_fill,
                Stroke::new(style.stroke, grey),
            );
        }
        for (h, r) in &self.handles {
            let (fill, outline) = match h {
                Handle::Adjust(_) => (style.adjust_fill, grey),
                _ => (style.handle_fill, accent),
            };
            let stroke = Stroke::new(style.stroke, outline);
            let square = match style.handle_shape {
                HandleShape::Square => true,
                HandleShape::Round => false,
                HandleShape::Mixed => matches!(h, Handle::Resize(_)),
            };
            if square {
                painter.rect_filled(*r, 0.0, fill);
                painter.rect_stroke(*r, 0.0, stroke, StrokeKind::Inside);
            } else {
                painter.circle(r.center(), r.width() / 2.0, fill, stroke);
            }
        }
        for ([a, b], active) in &self.composition {
            let width = if *active {
                style.strong_stroke
            } else {
                style.stroke
            };
            painter.line_segment([*a, *b], Stroke::new(width, ink));
        }
        if let Some([a, b]) = self.caret {
            painter.line_segment([a, b], Stroke::new(style.stroke, ink));
        }
    }
}

/// The corners of the element `key` on the slide: its box as it is turned, or the box it is
/// drawn in where it has no edit geometry.
fn quad(slide: &dyn Answers, key: &NodeKey) -> Option<[Point; 4]> {
    match slide.element(key) {
        Some(e) => Some(e.corners()),
        None => box_of(slide.boxes(), key).map(SlideRect::corners),
    }
}

/// The ghost of an element drawn in the box `from` that a drag would move by the map `m`:
/// the part of `from` on the slide, cut from the slide's picture and mapped. `None` for an
/// element wholly off the slide, whose pixels the picture does not hold.
fn ghost(from: SlideRect, m: Affine, slide: SlideRect, t: &SlideTransform) -> Option<Ghost> {
    let cut = intersection(from, slide)?;
    let uv = Rect::from_min_max(
        pos2((cut.x / slide.width) as f32, (cut.y / slide.height) as f32),
        pos2(
            (cut.right() / slide.width) as f32,
            (cut.bottom() / slide.height) as f32,
        ),
    );
    Some(Ghost {
        corners: cut.corners().map(|p| {
            let p = m.apply(p);
            t.to_screen(p.x, p.y)
        }),
        uv,
    })
}

/// The part `a` and `b` share; `None` where they share no area.
fn intersection(a: SlideRect, b: SlideRect) -> Option<SlideRect> {
    let (x0, y0) = (a.x.max(b.x), a.y.max(b.y));
    let (x1, y1) = (a.right().min(b.right()), a.bottom().min(b.bottom()));
    (x1 > x0 && y1 > y0).then(|| SlideRect::new(x0, y0, x1 - x0, y1 - y0))
}

/// The corners of `r`, from its top left clockwise.
fn r_corners(r: Rect) -> [Pos2; 4] {
    [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
    ]
}

/// How much a frame draws ahead ([`Canvas::prepare`]): at most `layers` layers of a played
/// scene, slides laid out first or only ones already laid out (`lay_out`), and when `pixels`
/// says so, no raster of more pixels than that. A host whose frames share one thread with the
/// drawing (the web page) keeps each still frame's share small.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AheadLimits {
    pub layers: usize,
    pub lay_out: bool,
    pub pixels: Option<usize>,
}

/// The slide widget, over the pages `P` a product draws and lays out and the store `C` it
/// keeps their drawings in.
pub struct Canvas<'a, P, C>
where
    P: PageDrawer + Surface + Copy,
    C: PageStore<Drawing = P::Drawing>,
{
    pages: P,
    index: usize,
    mode: Mode,
    zoom: Option<Zoom>,
    zoom_keys: bool,
    touch_pan: bool,
    ahead: bool,
    fit_margin: f32,
    shadow: Option<Shadow>,
    layout: Option<&'a SlideLayout>,
    scene: Option<&'a dyn Scene<P, C>>,
    label: Option<String>,
    reading: bool,
}

impl<'a, P, C> Canvas<'a, P, C>
where
    P: PageDrawer + Surface + Copy,
    C: PageStore<Drawing = P::Drawing>,
{
    /// The page at `index` of `pages`, drawn as `pages` draws it, in view mode.
    #[must_use]
    pub fn new(pages: P, index: usize) -> Self {
        Canvas {
            pages,
            index,
            mode: Mode::View,
            zoom: None,
            zoom_keys: true,
            touch_pan: false,
            ahead: false,
            fit_margin: 0.0,
            shadow: None,
            layout: None,
            scene: None,
            label: None,
            reading: false,
        }
    }

    /// Publishes the slide to assistive technology as an image named `label` (the host's
    /// words for it, such as 「슬라이드 3」), with the rectangle it is shown in.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// With [`Canvas::label`] and `on`, publishes under the slide's node the words and
    /// alternative text of its elements in reading order ([`Surface::reading`]), a node each.
    #[must_use]
    pub fn reading(mut self, on: bool) -> Self {
        self.reading = on;
        self
    }

    /// Draws the slide at a position `scene` plays instead of at rest: a slide show's slide
    /// ([`crate::PlayedScene`]), drawn as the scene draws it.
    #[must_use]
    pub fn scene(mut self, scene: &'a dyn Scene<P, C>) -> Self {
        self.scene = Some(scene);
        self
    }

    /// This canvas showing `scene` in place of its own, the label left off: a frame of the
    /// scene's span drawn ahead.
    #[must_use]
    pub fn sampled(&self, scene: &'a dyn Scene<P, C>) -> Self {
        Canvas {
            scene: Some(scene),
            label: None,
            ..*self
        }
    }

    /// The pages the page shown is drawn from.
    #[must_use]
    pub fn pages(&self) -> &P {
        &self.pages
    }

    /// The index of the slide shown.
    #[must_use]
    pub fn index(&self) -> usize {
        self.index
    }

    /// The slide's laid-out tree from the build `deck` came from ([`crate::slide_layout`]), which
    /// edit mode reads drops in a layout from and the elements whose composed words it fits
    /// again as the build will ([`SlideLayout::refits`]); without it every drag is a free move
    /// and composed words are drawn at their stated fit. A layout of another slide is not read.
    #[must_use]
    pub fn layout(mut self, layout: &'a SlideLayout) -> Self {
        self.layout = Some(layout);
        self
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

    /// Leaves ⌘+, ⌘=, ⌘− and ⌘0 to the host, which zooms through [`PageState::zoom`] from
    /// commands of its own; scrolling still moves a zoomed slide.
    #[must_use]
    pub fn without_zoom_keys(mut self) -> Self {
        self.zoom_keys = false;
        self
    }

    /// In view mode, takes the slide's picture from what the cache's threads drew
    /// ([`SlideCache::picture_ahead`]) instead of drawing it in this frame: until it lands
    /// the slide shows a picture of it at another size, or nothing
    /// ([`CanvasOutput::waiting`]). The host pumps the cache once a frame
    /// ([`SlideCache::pump`]).
    #[must_use]
    pub fn ahead(mut self) -> Self {
        self.ahead = true;
        self
    }

    /// Whether this canvas takes its slide's picture from the cache's threads: a slide at
    /// rest, or a show's position at which the slide rests ([`Canvas::scene`]), while
    /// drawing threads run ([`SlideCache::set_source`]). A position that moves is drawn in the
    /// frame from its layers; without threads (wasm32) a show draws in the frame as well, so
    /// it never shows a slide missing while a still frame draws it.
    fn rest_drawn_ahead(&self, state: &PageState<C>) -> bool {
        let Some(scene) = self.scene else {
            return true;
        };
        let Some(key) = Surface::page_key(&self.pages, self.index) else {
            return false;
        };
        let drawn = state.cache.kept(key, self.index);
        state.cache.source().is_some() && scene.rests(key, drawn)
    }

    /// Leaves `margin` points of the space around a fitted slide ([`Zoom::Fit`]); a slide at
    /// a scale takes the whole space.
    #[must_use]
    pub fn fit_margin(mut self, margin: f32) -> Self {
        self.fit_margin = margin;
        self
    }

    /// Draws `shadow` under the slide, as a slide stands on its workspace.
    #[must_use]
    pub fn shadow(mut self, shadow: Shadow) -> Self {
        self.shadow = Some(shadow);
        self
    }

    /// In view mode, lets a finger scroll a zoomed slide larger than its space; a swipe that
    /// turns the slide is the host's to read (`typecore_look::gesture`), from the slide's
    /// rectangle ([`CanvasOutput::response`]) and whether it fits ([`CanvasOutput::fits`]).
    #[must_use]
    pub fn touch_pan(mut self) -> Self {
        self.touch_pan = true;
        self
    }

    /// Draws the slide in all the space `ui` has left and takes this frame's input.
    pub fn show(self, ui: &mut Ui, state: &mut PageState<C>) -> CanvasOutput {
        let label = self.label.clone();
        let reading = self.reading.then(|| self.pages.reading(self.index));
        let out = self.show_slide(ui, state);
        // The slide's node stands where the slide is drawn, not over the space around it.
        if let (Some(_), Some(r)) = (label, out.slide) {
            ui.ctx().accesskit_node_builder(out.response.id, |node| {
                node.set_bounds(egui::accesskit::Rect {
                    x0: f64::from(r.min.x),
                    y0: f64::from(r.min.y),
                    x1: f64::from(r.max.x),
                    y1: f64::from(r.max.y),
                });
            });
            // Each element read is a node under the slide's, made in reading order so the
            // tree's order is the reading order; the nodes sense no press, so the slide
            // keeps the pointer.
            if let Some(reading) = reading {
                let parent = out.response.id;
                let inside =
                    ui.new_child(UiBuilder::new().max_rect(r).accessibility_parent(parent));
                for (i, element) in reading.iter().enumerate() {
                    let spoken = element.spoken();
                    inside
                        .interact(r, parent.with(("reading", i)), Sense::hover())
                        .widget_info(move || WidgetInfo::labeled(Role::Label, true, &spoken));
                }
            }
        }
        out
    }

    fn show_slide(self, ui: &mut Ui, state: &mut PageState<C>) -> CanvasOutput {
        let sense = match (self.mode, self.touch_pan) {
            (Mode::View, false) => Sense::hover(),
            (Mode::View, true) => Sense::drag(),
            (Mode::Edit | Mode::Read, _) => Sense::click_and_drag(),
        };
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), sense);
        if let Some(label) = &self.label {
            response.widget_info(|| WidgetInfo::labeled(Role::Image, true, label));
        }
        let mut out = CanvasOutput {
            response,
            intents: Vec::new(),
            hovered: None,
            transform: None,
            slide: None,
            overlay: Overlay::default(),
            error: None,
            waiting: false,
            standing: false,
            fits: false,
            marks: None,
        };
        if self.ahead && self.mode != Mode::Edit && self.rest_drawn_ahead(state) {
            // A show's slide at rest is its picture: what the place drew played is over.
            if let Some(scene) = self.scene {
                scene.leave(out.response.id);
            }
            self.show_ahead(ui, state, rect, &mut out);
            if self.mode == Mode::Read {
                self.read_input(ui, state, &mut out, rect);
            }
            return out;
        }
        // Edit mode draws the slide with each element's edit geometry; the picture is the
        // same either way.
        let asked = DrawnFor {
            edit: self.mode != Mode::View,
            ranges: self.scene.is_some_and(|s| s.drawn_for().ranges),
            units: self.scene.is_some_and(|s| s.drawn_for().units),
            parts: self.scene.is_some_and(|s| s.drawn_for().parts),
        };
        let drawer = self.pages;
        let drawn = match state.cache.drawn_by(&drawer, self.index, asked) {
            Ok(d) => d,
            Err(e) => {
                // A show's slide that cannot be drawn, or waits for faces, is placed as it
                // would be, so its host stands the failure card or the fonts card there.
                if self.scene.is_some() {
                    self.place_undrawn(state, rect, &mut out);
                }
                out.error = Some(e);
                return out;
            }
        };
        let size = drawn.size();
        if self.zoom.is_none() {
            self.zoom_input(ui, &out.response, state, size, rect);
        }
        if self.touch_pan && self.mode == Mode::View {
            self.touch_input(ui, &out.response, state, size, rect);
        }
        let zoom = self.zoom.unwrap_or(state.zoom);
        let pan = match self.zoom {
            Some(_) => Vec2::ZERO,
            None => state.pan,
        };
        let space = SlideTransform::space(rect, zoom, self.fit_margin);
        let t = SlideTransform::place(&[size.into()], Arrangement::Single, space, zoom, pan);
        out.transform = Some(t);
        out.slide = Some(t.slide_rect(size.into()));
        out.fits = rect.expand(0.5).contains_rect(t.slide_rect(size.into()));
        let painter = ui.painter_at(rect);
        if let Some(shadow) = self.shadow {
            painter.add(shadow.as_shape(t.slide_rect(size.into()), 0));
        }
        let scale = f64::from(t.scale * ui.ctx().pixels_per_point());
        let mut played = false;
        if let Some(scene) = self.scene {
            let id = out.response.id;
            match scene.paint(&self, ui, &painter, id, state, &drawn, asked, &t, scale) {
                Ok(drawn) => {
                    played = drawn;
                }
                Err(e) => {
                    out.error = Some(e);
                    return out;
                }
            }
        }
        // A played position is drawn already; the element under the pointer is read off the
        // slide at rest either way.
        let mut picture_size = None;
        let picture = match played {
            true => None,
            false => match state
                .cache
                .picture_by(ui.ctx(), &drawer, self.index, asked, scale)
            {
                Ok((texture, pixels)) => {
                    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    painter.image(texture, t.slide_rect(size.into()), uv, Color32::WHITE);
                    picture_size = Some(pixels);
                    Some(texture)
                }
                Err(e) => {
                    out.error = Some(e);
                    None
                }
            },
        };
        // The pixels the edits of words not built yet change lie over the picture and under
        // everything drawn after it; they are known once this frame's input is taken.
        let composed_slot = (self.mode == Mode::Edit).then(|| painter.add(Shape::Noop));
        for h in &state.highlights {
            h.paint(&painter, |x, y| t.to_screen(x, y), t.scale);
        }
        if self.mode == Mode::Edit {
            out.marks = Some(MarkSlot::new(painter.clone(), painter.add(Shape::Noop)));
        }
        let pointer = out.response.hover_pos();
        let zoomed = f64::from(t.scale);
        if self.mode != Mode::Edit {
            out.hovered = pointer.and_then(|p| {
                let (x, y) = t.to_slide(p);
                drawn.element_at(x, y).cloned()
            });
            if self.mode == Mode::Read {
                self.read_input(ui, state, &mut out, rect);
            }
            return out;
        }
        let base = drawn;
        let composed = |state: &mut PageState<C>| {
            let wanted = wanted(&state.edit);
            state.composed.drawn(
                &drawer,
                self.index,
                &base,
                asked,
                (wanted, self.layout, state.edit.retouched.as_ref()),
            )
        };
        let mut drawn = match composed(state) {
            Ok(d) => d,
            Err(e) => {
                out.error = Some(e);
                return out;
            }
        };
        out.hovered = pointer.and_then(|p| {
            let (x, y) = t.to_slide(p);
            drawn.target(x, y, zoomed).map(|hit| hit.key)
        });

        let handle_size = state.overlay_style.handle_size;
        let before = Overlay::of(
            &state.edit,
            &Laid {
                drawn: &*drawn,
                key: drawn.key(),
                layout: self.layout,
            },
            &t,
            size,
            None,
        )
        .with_handle_size(handle_size);
        // The modifiers held at the press and the place it landed, as the press event reports
        // them: the pointer can have moved on by the time this frame is drawn.
        let press = Pointed::of_frame(ui).into_iter().find_map(|e| match e {
            Pointed::Press {
                button: PointerButton::Primary,
                modifiers,
                at,
            } if lands(ui, &out.response, rect, at) => Some((modifiers, at)),
            _ => None,
        });
        // A secondary press selects what the shortcut menu the host opens then acts on.
        let context = Pointed::of_frame(ui).into_iter().find_map(|e| match e {
            Pointed::Press {
                button: PointerButton::Secondary,
                at,
                ..
            } if lands(ui, &out.response, rect, at) => Some(at),
            _ => None,
        });
        if let Some(p) = context {
            let (x, y) = t.to_slide(p);
            let target = drawn.target(x, y, zoomed);
            let slide = Laid {
                drawn: &*drawn,
                key: drawn.key(),
                layout: self.layout,
            };
            out.intents
                .extend(state.edit.context_press(&slide, target, (x, y)));
        }
        if let Some((modifiers, p)) = press {
            out.response.request_focus();
            let handle = before.handle_at(p);
            let (x, y) = t.to_slide(p);
            let target = drawn.target(x, y, zoomed);
            let slide = Laid {
                drawn: &*drawn,
                key: drawn.key(),
                layout: self.layout,
            };
            out.intents
                .extend(state.edit.press(&slide, target, (x, y), handle, modifiers));
        }
        // Each event reads the words as the events before it left them.
        let recompose = |state: &mut PageState<C>, out: &mut CanvasOutput| match composed(state) {
            Ok(d) => Some(d),
            Err(e) => {
                out.error = Some(e);
                None
            }
        };
        let Some(now) = recompose(state, &mut out) else {
            return out;
        };
        drawn = now;
        let laid = Laid {
            drawn: &*drawn,
            key: drawn.key(),
            layout: self.layout,
        };
        let slide: &dyn Answers = &laid;
        let at = out.response.interact_pointer_pos().or(pointer);
        let modifiers = ui.input(|i| i.modifiers);
        if ui.input(|i| i.pointer.primary_down())
            && let Some(p) = at
        {
            state.edit.drag_words(slide, t.to_slide(p));
        }
        if ui.input(|i| i.pointer.primary_released())
            && state.edit.drag.is_some()
            && let Some(p) = at
        {
            out.intents.extend(
                state
                    .edit
                    .release_with(slide, t.to_slide(p), zoomed, modifiers),
            );
        }
        // A menu row asked for the words: answered as the key that does the same.
        if let Some(asked) = state.edit.asked.take() {
            let key = match asked {
                Asked::EnterWords => Key::Enter,
                Asked::LeaveWords => Key::Escape,
            };
            let event = Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            };
            out.intents
                .extend(state.edit.event(&event, slide, |k| drawn.holds_text(k)));
            out.response.request_focus();
        }
        if out.response.has_focus() {
            let filter = EventFilter {
                tab: true,
                horizontal_arrows: true,
                vertical_arrows: true,
                escape: true,
            };
            ui.memory_mut(|m| m.set_focus_lock_filter(out.response.id, filter));
            state.edit.nudge.at(zoomed, ui.input(|i| i.time));
            state.edit.scale = zoomed;
            state.edit.size = size;
            for event in ui.input(|i| i.filtered_events(&filter)) {
                let Some(now) = recompose(state, &mut out) else {
                    return out;
                };
                let slide = Laid {
                    drawn: &*now,
                    key: now.key(),
                    layout: self.layout,
                };
                out.intents
                    .extend(state.edit.event(&event, &slide, |k| now.holds_text(k)));
            }
        } else if state.edit.editing.is_some() {
            // Keyboard focus left the words while an input method was composing.
            out.intents.extend(state.edit.interrupt(Trigger::FocusLost));
        }
        // An edit settled between frames hands out the one waiting after it.
        out.intents.extend(state.edit.next_edit());
        let Some(drawn) = recompose(state, &mut out) else {
            return out;
        };
        let slide = Laid {
            drawn: &*drawn,
            key: drawn.key(),
            layout: self.layout,
        };
        if let (Some(slot), Some(pixels)) = (composed_slot, picture_size) {
            let side = ui.ctx().input(|i| i.max_texture_side) as f64;
            let drawn_at = (picture_scale(size, scale, side), pixels);
            let (x0, y0) = t.to_slide(rect.min);
            let (x1, y1) = t.to_slide(rect.max);
            let shown = SlideRect::new(x0, y0, x1 - x0, y1 - y0);
            match state
                .composed
                .picture(ui.ctx(), drawn_at, shown, state.cache.images())
            {
                Ok(Some((texture, place))) => {
                    let r = t.slide_rect(size.into());
                    let at =
                        |u: f32, v: f32| pos2(r.min.x + u * r.width(), r.min.y + v * r.height());
                    let screen = Rect::from_min_max(
                        at(place.min.x, place.min.y),
                        at(place.max.x, place.max.y),
                    );
                    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    let mut mesh = Mesh::with_texture(texture.id());
                    mesh.add_rect_with_uv(screen, uv, Color32::WHITE);
                    painter.set(slot, Shape::mesh(mesh));
                }
                Ok(None) => {}
                Err(e) => out.error = Some(e),
            }
        }
        let dragged = at.and_then(|p| {
            state
                .edit
                .dragged_with(&slide, t.to_slide(p), zoomed, modifiers)
        });
        out.overlay = Overlay::of(&state.edit, &slide, &t, size, dragged.as_ref())
            .with_handle_size(handle_size);
        if state.overlay_style.painted {
            view_lines::paint(
                &painter,
                &t,
                size,
                rect,
                &state.view_lines,
                &state.overlay_style,
            );
            if let Some(p) = at {
                let lines = state.edit.smart_lines(&slide, t.to_slide(p), modifiers);
                view_lines::paint_smart(&painter, &t, &lines, &state.overlay_style);
                let tip = state.tip_labels.as_ref().and_then(|labels| {
                    let tip = state.edit.drag_tip(&slide, t.to_slide(p), modifiers)?;
                    Some((tip, labels))
                });
                if let Some((tip, labels)) = tip {
                    drag_tip::paint(&painter, p, &tip, labels, &state.overlay_style);
                }
            }
        }
        out.overlay.paint(&painter, picture, &state.overlay_style);
        // An input method places its candidates beside the caret while words are edited, and
        // stays asked for as long as they are: without an answer the platform turns it off
        // and drops what it composes. Where the body answers no caret the candidates keep the
        // place they had, else go to the words' frame. It stays asked for while the window is
        // not focused too (egui's own text fields do the same): the platform answers a frame
        // without it by turning the input method off, and a key that reaches the window before
        // the next frame turns it on again would then pass uncomposed. The composition itself
        // is ended at the focus loss above, and the interrupt it asks for is handed on here.
        let interrupt = state
            .edit
            .editing
            .as_mut()
            .is_some_and(Words::take_interrupt);
        let owns_ime = ui.memory(|m| m.owns_ime_events(out.response.id));
        // With one element selected whose words typing writes into, the input method is asked
        // for too, its candidates at the end of those words: a composition typed over the
        // element is composed from its first key.
        let typed_into = match state.edit.editing {
            Some(_) => None,
            None => state.edit.typed_into(&slide, |k| drawn.holds_text(k)),
        };
        if (state.edit.editing.is_some() || typed_into.is_some()) && owns_ime {
            let typed_caret = typed_into.as_ref().and_then(|w| {
                let c = slide.body(&w.key, w.cell)?.caret(w.cursor.pos)?;
                Some([t.to_screen(c.from.x, c.from.y), t.to_screen(c.to.x, c.to.y)])
            });
            let answered = out
                .overlay
                .ime_caret
                .or_else(|| out.overlay.composition.last().map(|(segment, _)| *segment))
                .or(typed_caret)
                .map(|[a, b]| Rect::from_two_pos(a, b));
            let cursor_rect = answered
                .or(state.ime_rect)
                .or_else(|| out.overlay.editing.map(|q| Rect::from_points(&q)))
                .unwrap_or(rect);
            state.ime_rect = Some(cursor_rect);
            ui.ctx().output_mut(|o| {
                o.ime = Some(IMEOutput {
                    purpose: IMEPurpose::Normal,
                    rect,
                    cursor_rect,
                    should_interrupt_composition: interrupt,
                });
            });
        } else {
            state.ime_rect = None;
        }
        out
    }

    /// Draws ahead, for a canvas of `rect` that will show it, what this canvas would show,
    /// within `ahead`: for a played position the layers of its scene, and for a slide at rest
    /// its picture. Answers whether all it may draw is drawn. A frame that then shows it draws
    /// only what changed since.
    ///
    /// # Errors
    ///
    /// The slide's drawing, its playback or the backend failing.
    pub fn prepare(
        &self,
        ctx: &Context,
        rect: Rect,
        state: &mut PageState<C>,
        ahead: AheadLimits,
    ) -> Result<bool, CanvasError> {
        Ok(self.prepare_scene(ctx, rect, state, ahead)? != Prepared::More)
    }

    /// [`Canvas::prepare`], answering how far what it draws ahead is drawn: all of it, some left
    /// for later frames, or some drawn by the drawing threads, whose landing wakes the window.
    ///
    /// # Errors
    ///
    /// The slide's drawing, its playback or the backend failing.
    pub fn prepared(
        &self,
        ctx: &Context,
        rect: Rect,
        state: &mut PageState<C>,
        ahead: AheadLimits,
    ) -> Result<Prepared, CanvasError> {
        self.prepare_scene(ctx, rect, state, ahead)
    }

    /// Whether a show's change between two slides ([`Scene::is_change`]) can play in a
    /// canvas of `rect` without a frame rasterising: every layer of it drawn. Where drawing
    /// threads run ([`SlideCache::set_source`]) the layers it lacks are drawn there, and the
    /// window is woken as they land; without them, and for any other position, it is ready,
    /// drawn in the frame that shows it.
    ///
    /// # Errors
    ///
    /// The slides' drawing, the playback or the backend failing.
    pub fn ready(
        &self,
        ctx: &Context,
        rect: Rect,
        state: &mut PageState<C>,
    ) -> Result<bool, CanvasError> {
        if state.cache.source().is_none() || !self.scene.is_some_and(|s| s.is_change()) {
            return Ok(true);
        }
        let all = AheadLimits {
            layers: usize::MAX,
            lay_out: true,
            pixels: None,
        };
        // A change refused for want of room is drawn in its frames, never waited for.
        Ok(matches!(
            self.prepare_scene(ctx, rect, state, all)?,
            Prepared::Ready | Prepared::Refused
        ))
    }

    /// [`Canvas::prepare`], answering how far the scene is drawn. A change between slides is
    /// drawn ahead from its frames at [`TRANSITION_SAMPLES`] points of its time, so a slide
    /// one of its frames does not draw (faded in from nothing at its start) is drawn too; a
    /// morph, whose shapes change in every frame, from the frame asked for alone.
    fn prepare_scene(
        &self,
        ctx: &Context,
        rect: Rect,
        state: &mut PageState<C>,
        ahead: AheadLimits,
    ) -> Result<Prepared, CanvasError> {
        match self.scene {
            Some(scene) => scene.prepare(self, ctx, rect, state, ahead),
            None => self.prepare_frame(ctx, rect, state, ahead),
        }
    }

    /// Draws ahead the frame this canvas shows ([`Canvas::prepare_scene`]).
    ///
    /// # Errors
    ///
    /// The slide's drawing, its playback or the backend failing.
    pub fn prepare_frame(
        &self,
        ctx: &Context,
        rect: Rect,
        state: &mut PageState<C>,
        ahead: AheadLimits,
    ) -> Result<Prepared, CanvasError> {
        let asked = DrawnFor {
            edit: self.mode == Mode::Edit,
            ranges: self.scene.is_some_and(|s| s.drawn_for().ranges),
            units: self.scene.is_some_and(|s| s.drawn_for().units),
            parts: self.scene.is_some_and(|s| s.drawn_for().parts),
        };
        let drawer = self.pages;
        // A show's slide at rest is drawn ahead by the cache's threads at the scale it will
        // be shown at, off this frame; its picture lands for the frame that shows it.
        if self.ahead && self.scene.is_some() && self.rest_drawn_ahead(state) {
            let size = self.size_ahead(state);
            let space =
                SlideTransform::space(rect, self.zoom.unwrap_or(state.zoom), self.fit_margin);
            let t = SlideTransform::place(
                &[size.into()],
                Arrangement::Single,
                space,
                self.zoom.unwrap_or(state.zoom),
                Vec2::ZERO,
            );
            let scale = f64::from(t.scale * ctx.pixels_per_point());
            // Asked for, it is done here: the thread that draws it wakes the window.
            return match state.cache.picture_ahead_by(
                ctx,
                &self.pages,
                self.index,
                scale,
                Need::Ahead,
                true,
            ) {
                Ahead::Failed(e) => Err(e),
                Ahead::Drawn(_) => Ok(Prepared::Ready),
                // Asked for, it is done here: the thread that draws it wakes the window.
                Ahead::Standing(_) | Ahead::Waiting => Ok(Prepared::Waiting),
            };
        }
        let laid_out = |state: &PageState<C>, index: usize| {
            ahead.lay_out || state.cache.holds_by(&self.pages, index, asked)
        };
        if !laid_out(state, self.index) {
            return Ok(Prepared::Ready);
        }
        let drawn = state.cache.drawn_by(&drawer, self.index, asked)?;
        let size = drawn.size();
        let zoom = self.zoom.unwrap_or(state.zoom);
        let pan = match self.zoom {
            Some(_) => Vec2::ZERO,
            None => state.pan,
        };
        let space = SlideTransform::space(rect, zoom, self.fit_margin);
        let t = SlideTransform::place(&[size.into()], Arrangement::Single, space, zoom, pan);
        let scale = f64::from(t.scale * ctx.pixels_per_point());
        // A picture at rest is the whole slide's raster: drawn ahead only when it fits.
        let whole = (size.0 * scale) * (size.1 * scale);
        let picture_fits = ahead.pixels.is_none_or(|p| whole <= p as f64);
        let Some(scene) = self.scene else {
            if picture_fits {
                state
                    .cache
                    .picture_by(ctx, &drawer, self.index, asked, scale)?;
            }
            return Ok(Prepared::Ready);
        };
        match scene.prepare_played(self, ctx, state, &drawn, asked, scale, ahead)? {
            Some(prepared) => Ok(prepared),
            None => {
                if picture_fits {
                    state
                        .cache
                        .picture_by(ctx, &drawer, self.index, asked, scale)?;
                }
                Ok(Prepared::Ready)
            }
        }
    }

    /// View mode drawn ahead: the slide placed by the size kept or the deck's, its picture
    /// as far as it is drawn, the hits marked, and the element under the pointer read from
    /// its drawing once that is kept.
    fn show_ahead(&self, ui: &Ui, state: &mut PageState<C>, rect: Rect, out: &mut CanvasOutput) {
        let size = self.size_ahead(state);
        if self.zoom.is_none() {
            self.zoom_input(ui, &out.response, state, size, rect);
        }
        if self.touch_pan {
            self.touch_input(ui, &out.response, state, size, rect);
        }
        let zoom = self.zoom.unwrap_or(state.zoom);
        let pan = match self.zoom {
            Some(_) => Vec2::ZERO,
            None => state.pan,
        };
        let space = SlideTransform::space(rect, zoom, self.fit_margin);
        let t = SlideTransform::place(&[size.into()], Arrangement::Single, space, zoom, pan);
        out.transform = Some(t);
        out.slide = Some(t.slide_rect(size.into()));
        out.fits = rect.expand(0.5).contains_rect(t.slide_rect(size.into()));
        let painter = ui.painter_at(rect);
        if let Some(shadow) = self.shadow {
            painter.add(shadow.as_shape(t.slide_rect(size.into()), 0));
        }
        let scale = f64::from(t.scale * ui.ctx().pixels_per_point());
        let shown = state.cache.picture_ahead_by(
            ui.ctx(),
            &self.pages,
            self.index,
            scale,
            Need::Shown,
            true,
        );
        // Once the slide shown is drawn, the slides a move on and a move back go to are drawn
        // ahead at its scale, so moving to one shows it drawn rather than its smaller
        // picture stretched while it is drawn. A show knows what its next press shows, which
        // its host draws ahead ([`Canvas::prepare`]).
        if matches!(shown, Ahead::Drawn(_)) && self.scene.is_none() {
            let neighbours = [self.index.checked_add(1), self.index.checked_sub(1)];
            for index in neighbours.into_iter().flatten() {
                if index < self.pages.page_count() {
                    let _ = state.cache.picture_ahead_by(
                        ui.ctx(),
                        &self.pages,
                        index,
                        scale,
                        Need::Ahead,
                        true,
                    );
                }
            }
        }
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        match shown {
            Ahead::Drawn(texture) => {
                painter.image(texture, t.slide_rect(size.into()), uv, Color32::WHITE);
            }
            Ahead::Standing(texture) => {
                painter.image(texture, t.slide_rect(size.into()), uv, Color32::WHITE);
                out.standing = true;
            }
            Ahead::Waiting => out.waiting = true,
            Ahead::Failed(e) => out.error = Some(e),
        }
        for h in &state.highlights {
            h.paint(&painter, |x, y| t.to_screen(x, y), t.scale);
        }
        let key = Surface::page_key(&self.pages, self.index);
        out.hovered = out.response.hover_pos().and_then(|p| {
            let drawn = state.cache.kept(key?, self.index)?;
            let (x, y) = t.to_slide(p);
            drawn.element_at(x, y).cloned()
        });
    }

    /// Read mode's input (`crate::edit::read`) on the slide `out` placed, and the selection
    /// drawn over it. The slide's drawing with its edit geometry is taken from the cache
    /// only once a press lands or while something is selected, so a slide only looked at
    /// draws nothing more than view mode.
    fn read_input(&self, ui: &Ui, state: &mut PageState<C>, out: &mut CanvasOutput, rect: Rect) {
        let Some(t) = out.transform else {
            return;
        };
        let mut counts = std::mem::take(&mut state.click_counts);
        // The frame's pointer events in order: a double click, or a whole drag, can land
        // within one frame, and each press is where its own event put it.
        let events: Vec<Pointed> = Pointed::of_frame(ui)
            .into_iter()
            .filter(|e| match e {
                Pointed::Press { at, .. } => lands(ui, &out.response, rect, *at),
                Pointed::Move(_) | Pointed::Release(_) => true,
            })
            .collect();
        let pressed = events.iter().any(|e| matches!(e, Pointed::Press { .. }));
        if !pressed && state.edit.selected.is_empty() {
            return;
        }
        let asked = DrawnFor {
            edit: true,
            ranges: false,
            units: false,
            parts: false,
        };
        let drawer = self.pages;
        let drawn = match state.cache.drawn_by(&drawer, self.index, asked) {
            Ok(d) => d,
            Err(e) => {
                out.error = Some(e);
                return;
            }
        };
        let slide: &dyn Answers = &*drawn;
        let zoomed = f64::from(t.scale);
        let delay = ui.ctx().options(|o| o.input_options.max_double_click_delay);
        // egui's events carry no time of their own: a press is timed by its frame, which the
        // host's click count (`PageState::press_counts`) replaces where the system gives one.
        let now = ui.input(|i| i.time);
        let mut presses = 0;
        for event in events {
            let (button, modifiers, p) = match event {
                Pointed::Move(at) => {
                    state.edit.drag_words(slide, t.to_slide(at));
                    continue;
                }
                Pointed::Release(at) => {
                    state.edit.drag_words(slide, t.to_slide(at));
                    state.edit.drag = None;
                    continue;
                }
                Pointed::Press {
                    button,
                    modifiers,
                    at,
                } => (button, modifiers, at),
            };
            if !matches!(button, PointerButton::Primary | PointerButton::Secondary) {
                continue;
            }
            let index = presses;
            presses += 1;
            let (x, y) = t.to_slide(p);
            let target = drawn.target(x, y, zoomed);
            let secondary = button == PointerButton::Secondary;
            // A second primary press near the first within the double-click delay selects
            // the word under it, in place of placing the anchor; two presses in one frame are
            // such a pair.
            let count = if secondary {
                1
            } else {
                counts.pop_front().unwrap_or_else(|| {
                    let double = state.last_press.is_some_and(|(at, q)| {
                        (index > 0 || now - at <= delay) && q.distance(p) <= DOUBLE_REACH
                    });
                    if double { 2 } else { 1 }
                })
            };
            if !secondary {
                state.last_press = (count == 1).then_some((now, p));
            }
            if count > 1 && state.edit.editing.is_some() {
                state.edit.read_word(slide, (x, y), count);
                continue;
            }
            out.intents.extend(
                state
                    .edit
                    .read_press(slide, target, (x, y), modifiers, secondary),
            );
            if count > 1 {
                state.edit.read_word(slide, (x, y), count);
            }
        }
        let at = out
            .response
            .interact_pointer_pos()
            .or(out.response.hover_pos());
        if ui.input(|i| i.pointer.primary_down())
            && let Some(p) = at
        {
            state.edit.drag_words(slide, t.to_slide(p));
        }
        // Read mode takes no keyboard focus, so the host's keys (arrows that turn the slide)
        // stay the host's; Escape and ⌘A are read while no other widget has the keyboard.
        if !state.edit.selected.is_empty() && ui.memory(|m| m.focused().is_none()) {
            let events = ui.input(|i| i.events.clone());
            for event in events {
                out.intents.extend(state.edit.read_event(&event, slide));
            }
        }
        let size = drawn.size();
        let mut overlay = Overlay::of(&state.edit, slide, &t, size, None);
        // Reading draws the selection alone: no caret, handles or editing frame.
        overlay.caret = None;
        overlay.handles.clear();
        overlay.editing = None;
        overlay.off_slide.clear();
        if state.edit.editing.is_some() {
            overlay.outlines.clear();
        }
        overlay.paint(&ui.painter_at(rect), None, &state.overlay_style);
        out.overlay = overlay;
    }

    /// A finger dragged over a zoomed slide larger than its space scrolls it.
    fn touch_input(
        &self,
        ui: &Ui,
        response: &Response,
        state: &mut PageState<C>,
        size: (f64, f64),
        rect: Rect,
    ) {
        let overhangs = SlideTransform::clamp_pan(
            &[size.into()],
            Arrangement::Single,
            rect,
            state.zoom,
            Vec2::splat(f32::MAX),
        ) != Vec2::ZERO;
        if response.dragged() && overhangs && ui.input(|i| i.any_touches()) {
            state.pan = SlideTransform::clamp_pan(
                &[size.into()],
                Arrangement::Single,
                rect,
                state.zoom,
                state.pan - response.drag_delta(),
            );
        }
    }

    /// The size in page px of the page shown as the cache keeps it, else as the pages state it;
    /// none past the last page.
    fn size_ahead(&self, state: &PageState<C>) -> (f64, f64) {
        state
            .cache
            .size_ahead_by(&self.pages, self.index)
            .unwrap_or_default()
    }

    /// Places the slide of this canvas, which has no drawing, in `rect` by the size the cache
    /// knows or the deck's, as [`Canvas::show`] places a slide it drew.
    fn place_undrawn(&self, state: &PageState<C>, rect: Rect, out: &mut CanvasOutput) {
        let size = self.size_ahead(state);
        let zoom = self.zoom.unwrap_or(state.zoom);
        let space = SlideTransform::space(rect, zoom, self.fit_margin);
        let t = SlideTransform::place(&[size.into()], Arrangement::Single, space, zoom, Vec2::ZERO);
        out.transform = Some(t);
        out.slide = Some(t.slide_rect(size.into()));
        out.fits = rect.expand(0.5).contains_rect(t.slide_rect(size.into()));
    }

    /// ⌘+, ⌘− and ⌘0 while no other widget has the keyboard and the host has not kept them
    /// ([`Canvas::without_zoom_keys`]), and scrolling over a slide larger than its space. A
    /// zoom step starts from the scale the slide is shown at now.
    fn zoom_input(
        &self,
        ui: &Ui,
        response: &Response,
        state: &mut PageState<C>,
        size: (f64, f64),
        rect: Rect,
    ) {
        let free = self.zoom_keys
            && ui
                .ctx()
                .memory(|m| m.focused().is_none_or(|id| id == response.id));
        if free {
            let space = SlideTransform::space(rect, state.zoom, self.fit_margin);
            let shown = SlideTransform::place(
                &[size.into()],
                Arrangement::Single,
                space,
                state.zoom,
                state.pan,
            )
            .scale;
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
        state.pan = SlideTransform::clamp_pan(
            &[size.into()],
            Arrangement::Single,
            rect,
            state.zoom,
            state.pan,
        );
    }
}
