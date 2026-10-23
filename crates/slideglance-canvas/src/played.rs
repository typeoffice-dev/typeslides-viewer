//! A slide show's slide at a playback position: the display list `slideglance-playback`
//! answers for the slide at a step and a time ([`play`]) or for the change between two slides
//! ([`transition_into`]), drawn in layers so a frame rasterises only what moved.
//!
//! Layers: the list's top-level items (the slide's elements, each a group keyed by its
//! provenance, and the groups the playback wraps around a moved one) are cut into runs. An
//! element an effect of the slide targets is a layer of its own; the elements between two of
//! them are one layer. Each layer is rasterised alone through the same backend
//! (`slideglance_raster::render_items` over the whole list's face and image tables), cut to
//! the pixels it covers and uploaded; the layers are drawn bottom first. A frame rasterises a
//! layer only when its items differ from the ones its picture was drawn from, so on a step
//! the still elements are drawn once and the moved ones once a frame in which they moved.
//! Layers compose with the source-over rule the backend draws with, so the picture is the
//! whole list's within one level of each channel's rounding.
//!
//! Bound: [`PLAYED_SLOTS`] places drawn (the show's slide and the presenter's preview), the
//! one used longest ago released first; at most [`MAX_LAYERS`] layers a place, past which the
//! elements that did not move this frame are drawn together; and [`PLAYED_BUDGET`] bytes of
//! pixels in all, past which a place is drawn as one layer. The slides' pictures at rest
//! ([`Frame`]) are held for at most [`PLAYED_SLOTS`] + 1 slides and released when a build
//! redraws their slide ([`PlayedCache::invalidate`]).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::Arc;

use egui::epaint::Vertex;
use egui::{
    Color32, ColorImage, Context, Id, Mesh, Painter, Rect, Shape, TextureHandle, TextureOptions,
    Vec2, pos2,
};
use slideglance_draw::{
    Affine, DisplayList, Item, Opacity, Path, PathEl, Point, Rect as SlideRect,
};
use slideglance_model::deck::Deck;
use slideglance_playback::{
    At, Frame, PlaybackError, SlidePicture, SlideTimeline, play, transition_into,
};

use crate::drawn::{CanvasError, DrawnSlide};

/// The most places the cache draws played slides in at once.
pub const PLAYED_SLOTS: usize = 2;

/// The most layers one place is drawn in: enough that every element a slide's effects target
/// keeps a layer of its own after it settles, so a step rasterises what it moves and never the
/// elements earlier steps left at rest. A layer holds only the pixels it covers, and
/// [`PLAYED_BUDGET`] bounds their bytes.
pub const MAX_LAYERS: usize = 256;

/// The most bytes of pixels the layers of every place hold: about two slides at 3840 by 2160
/// pixels.
pub const PLAYED_BUDGET: usize = 64 << 20;

/// What a show asks the canvas to draw instead of the slide at rest.
#[derive(Clone, Copy, Debug)]
pub enum Playing<'a> {
    /// The slide at `at` of its timeline.
    Step {
        timeline: &'a SlideTimeline,
        at: &'a At,
    },
    /// The change into the slide from the slide at `from`, `t` ms into the slide's
    /// transition: `from` at the end of its last step, the slide at its first step's start.
    Transition {
        from: usize,
        from_timeline: &'a SlideTimeline,
        timeline: &'a SlideTimeline,
        t: u32,
    },
}

impl Playing<'_> {
    /// Whether the slide at rest is drawn with each paragraph apart: an effect of a slide it
    /// draws targets a range of a shape's paragraphs.
    pub(crate) fn text_ranges(&self) -> bool {
        match self {
            Playing::Step { timeline, .. } => timeline.draws_text_ranges(),
            Playing::Transition {
                from_timeline,
                timeline,
                ..
            } => from_timeline.draws_text_ranges() || timeline.draws_text_ranges(),
        }
    }
}

/// What the played drawing has done, counted rather than timed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayWork {
    /// Positions drawn: a display list the playback answered.
    pub played: u64,
    /// Layers rasterised and uploaded.
    pub layers: u64,
    /// Top-level items those layers drew.
    pub items: u64,
    /// Layers drawn from a picture drawn before, moved, faded or cut by the screen.
    pub composed: u64,
}

/// A position the playback answered: the scene it belongs to, its picture, and for a step the
/// slide's picture at rest, whose order of elements cuts the layers.
pub(crate) struct Played {
    pub scene: Scene,
    pub frame: Frame,
    pub rest: Option<Arc<Frame>>,
}

/// What a place draws: a slide's steps, or one change between two slides.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Scene {
    Step(String),
    Transition(String, String),
}

/// How a top-level item is told from the others of its list from frame to frame: the key of
/// the first element group it draws (a group the playback wraps around an element carries
/// none of its own), and how many items before it gave the same.
type Ident = (Option<String>, usize);

/// One layer: the items it draws and their picture, cut to what they cover, with where the
/// cut stands in the slide, from 0 to 1 across and down.
struct Layer {
    items: Vec<Item>,
    picture: Option<(TextureHandle, Rect)>,
    bytes: usize,
    /// The move, fade and cut the screen applies to the picture, for a layer whose item only
    /// wraps a picture it has drawn already; `None` for a picture drawn as it stands.
    wrap: Option<Wrap>,
}

/// What a layer's wrapping groups do that the screen composes on the picture of what they
/// wrap: the map from the picture's slide px to the slide's, its opacity and the rectangle of
/// the slide it is cut to.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Wrap {
    at: Affine,
    opacity: f32,
    clip: Option<SlideRect>,
}

/// A place a played slide is drawn in.
struct Slot {
    id: Id,
    scene: Scene,
    size: [u32; 2],
    /// The items drawn as layers of their own.
    split: BTreeSet<Ident>,
    /// Of every other item of the slide at rest, how many items drawn alone stand before it
    /// there: items between the same two are drawn together, even while one of those two is
    /// hidden.
    segments: BTreeMap<Ident, usize>,
    /// The items each layer draws, by ident, with the items of the last frame.
    last: BTreeMap<Ident, Item>,
    layers: Vec<Layer>,
    /// How often each item was rasterised since the scene began.
    rastered: BTreeMap<Ident, u64>,
    used: u64,
}

impl Slot {
    fn bytes(&self) -> usize {
        self.layers.iter().map(|l| l.bytes).sum()
    }
}

/// A slide's picture at rest, as the playback reads it, with the drawing it was made from.
struct Rest {
    key: String,
    drawn: Arc<DrawnSlide>,
    frame: Arc<Frame>,
}

/// The played slides a canvas draws.
#[derive(Default)]
pub struct PlayedCache {
    slots: Vec<Slot>,
    rests: Vec<Rest>,
    clock: u64,
    work: PlayWork,
}

impl PlayedCache {
    /// What the played drawing has done so far.
    #[must_use]
    pub fn work(&self) -> PlayWork {
        self.work
    }

    /// The places drawn, the layers they hold and the bytes of pixels of those layers.
    #[must_use]
    pub fn held(&self) -> (usize, usize, usize) {
        (
            self.slots.len(),
            self.slots.iter().map(|s| s.layers.len()).sum(),
            self.slots.iter().map(Slot::bytes).sum(),
        )
    }

    /// The slides whose picture at rest is held.
    #[must_use]
    pub fn rests(&self) -> usize {
        self.rests.len()
    }

    /// How often the element `key` was rasterised in the places drawing a scene of the slide
    /// `slide` since the scene began.
    #[must_use]
    pub fn rastered(&self, slide: &str, key: &str) -> u64 {
        self.slots
            .iter()
            .filter(|s| match &s.scene {
                Scene::Step(k) => k == slide,
                Scene::Transition(a, b) => a == slide || b == slide,
            })
            .flat_map(|s| &s.rastered)
            .filter(|((k, _), _)| k.as_deref() == Some(key))
            .map(|(_, n)| n)
            .sum()
    }

    /// Drops what is held of the slides `slides` names, or of every slide.
    pub fn invalidate(&mut self, all: bool, slides: &BTreeSet<String>) {
        if all {
            self.slots.clear();
            self.rests.clear();
            return;
        }
        self.rests.retain(|r| !slides.contains(&r.key));
        self.slots.retain(|s| match &s.scene {
            Scene::Step(k) => !slides.contains(k),
            Scene::Transition(a, b) => !slides.contains(a) && !slides.contains(b),
        });
    }

    /// The picture at rest of `drawn`, the slide `key`, as the playback reads it.
    fn rest(&mut self, key: &str, drawn: &Arc<DrawnSlide>) -> Arc<Frame> {
        if let Some(at) = self.rests.iter().position(|r| r.key == key) {
            if Arc::ptr_eq(&self.rests[at].drawn, drawn) {
                let rest = self.rests.remove(at);
                let frame = Arc::clone(&rest.frame);
                self.rests.push(rest);
                return frame;
            }
            self.rests.remove(at);
        }
        let frame = Arc::new(Frame {
            list: drawn.rendered.list.clone(),
            faces: drawn.rendered.faces.as_slice().to_vec(),
            text_ranges: drawn.rendered.text_ranges.clone(),
        });
        self.rests.push(Rest {
            key: key.to_owned(),
            drawn: Arc::clone(drawn),
            frame: Arc::clone(&frame),
        });
        while self.rests.len() > PLAYED_SLOTS + 1 {
            self.rests.remove(0);
        }
        frame
    }

    /// The display list of `playing` and the scene it belongs to, or `None` when the slide
    /// `into` stands at rest: every shape its effects target draws as it rests, so its
    /// picture at rest serves.
    pub(crate) fn played(
        &mut self,
        deck: &Deck,
        index: usize,
        into: &Arc<DrawnSlide>,
        from: Option<&Arc<DrawnSlide>>,
        playing: &Playing<'_>,
    ) -> Result<Option<Played>, CanvasError> {
        let rest = self.rest(&into.key, into);
        let (scene, played, at_rest_frame) = match *playing {
            Playing::Step { timeline, at } => {
                if at_rest(timeline, at) {
                    return Ok(None);
                }
                let played = play(&rest, timeline, at).map_err(CanvasError::Playback)?;
                (Scene::Step(into.key.clone()), played, Some(rest))
            }
            Playing::Transition {
                from_timeline,
                timeline,
                t,
                ..
            } => {
                let from = from.ok_or(CanvasError::Playback(PlaybackError::NoSlide(index)))?;
                let outgoing = self.rest(&from.key, from);
                let played = transition_into(
                    deck,
                    index,
                    SlidePicture {
                        rest: &outgoing,
                        timeline: from_timeline,
                    },
                    SlidePicture {
                        rest: &rest,
                        timeline,
                    },
                    t,
                )
                .map_err(CanvasError::Playback)?;
                (
                    Scene::Transition(from.key.clone(), into.key.clone()),
                    played,
                    None,
                )
            }
        };
        self.work.played += 1;
        Ok(Some(Played {
            scene,
            frame: played.frame,
            rest: at_rest_frame,
        }))
    }

    /// Draws `played`, whose slide's effects target the elements `moving`, in the place `id`
    /// at `scale` device pixels a slide px into `rect`; rasterises the layers whose items
    /// changed since the place's last frame.
    ///
    /// # Errors
    ///
    /// [`CanvasError::Raster`] when the backend refuses a layer.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn paint(
        &mut self,
        ctx: &Context,
        painter: &Painter,
        id: Id,
        played: Played,
        moving: &BTreeSet<String>,
        scale: f64,
        rect: Rect,
    ) -> Result<(), CanvasError> {
        let Played { scene, frame, rest } = played;
        let frame = &frame;
        self.clock += 1;
        let bounds = frame.list.bounds();
        let size = [side(bounds.width * scale), side(bounds.height * scale)];
        let at = self.slot(id, &scene, size);
        let items = &frame.list.items;
        let idents = idents_of(items);
        let runs = {
            let slot = &mut self.slots[at];
            let fresh = slot.last.is_empty();
            if fresh {
                // An element an effect of the slide targets is a layer of its own from the
                // scene's first frame, hidden or not; the elements between two of them are one.
                let rest = rest.as_deref().unwrap_or(frame);
                // A transition moves, fades or cuts each slide it shows as one item: each is a
                // layer of its own, drawn from its picture as the wrap changes.
                if matches!(scene, Scene::Transition(..)) {
                    slot.split.extend(idents.iter().cloned());
                }
                let mut segment = 0;
                for (item, ident) in rest.list.items.iter().zip(idents_of(&rest.list.items)) {
                    if draws_any(item, moving) {
                        slot.split.insert(ident);
                        segment += 1;
                    } else {
                        slot.segments.insert(ident, segment);
                    }
                }
            }
            // Whatever else changed since the last frame becomes a layer of its own too.
            let changed: BTreeSet<Ident> = items
                .iter()
                .zip(&idents)
                .filter(|(item, ident)| !fresh && slot.last.get(*ident) != Some(*item))
                .map(|(_, ident)| ident.clone())
                .collect();
            slot.split.extend(changed.iter().cloned());
            let mut runs = runs(&idents, &slot.split, &slot.segments);
            if runs.len() > MAX_LAYERS {
                runs = self::runs(&idents, &changed, &slot.segments);
            }
            if runs.len() > MAX_LAYERS {
                runs = one_layer(items.len());
            }
            runs
        };
        self.layers(ctx, at, frame, &idents, runs, scale, size)?;
        // Past the budget the other places go first, then this one is drawn as one layer.
        while self.bytes() > PLAYED_BUDGET && self.slots.len() > 1 {
            let Some(oldest) = self.oldest_but(id) else {
                break;
            };
            self.slots.remove(oldest);
        }
        let at = self.slots.iter().position(|s| s.id == id).unwrap_or(0);
        if self.bytes() > PLAYED_BUDGET && self.slots[at].layers.len() > 1 {
            self.layers(ctx, at, frame, &idents, one_layer(items.len()), scale, size)?;
        }
        while self.slots.len() > PLAYED_SLOTS {
            let Some(oldest) = self.oldest_but(id) else {
                break;
            };
            self.slots.remove(oldest);
        }
        let Some(slot) = self.slots.iter_mut().find(|s| s.id == id) else {
            return Ok(());
        };
        slot.last = idents.iter().cloned().zip(items.iter().cloned()).collect();
        let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let (w, h) = (bounds.width, bounds.height);
        for layer in &slot.layers {
            let Some((texture, cut)) = &layer.picture else {
                continue;
            };
            let Some(wrap) = layer.wrap else {
                let on = Rect::from_min_max(
                    rect.lerp_inside(cut.min.to_vec2()),
                    rect.lerp_inside(cut.max.to_vec2()),
                );
                painter.image(texture.id(), on, full, Color32::WHITE);
                continue;
            };
            // The picture's corners in slide px, moved by the wrap and placed on the screen.
            let corners = [
                (cut.min.x, cut.min.y),
                (cut.max.x, cut.min.y),
                (cut.max.x, cut.max.y),
                (cut.min.x, cut.max.y),
            ]
            .map(|(u, v)| {
                let p = wrap
                    .at
                    .apply(Point::new(f64::from(u) * w, f64::from(v) * h));
                rect.lerp_inside(Vec2::new((p.x / w) as f32, (p.y / h) as f32))
            });
            let uv = [
                full.left_top(),
                full.right_top(),
                full.right_bottom(),
                full.left_bottom(),
            ];
            let alpha = (wrap.opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
            let tint = Color32::from_rgba_premultiplied(alpha, alpha, alpha, alpha);
            let mut mesh = Mesh::with_texture(texture.id());
            for (pos, uv) in corners.into_iter().zip(uv) {
                mesh.vertices.push(Vertex {
                    pos,
                    uv,
                    color: tint,
                });
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            let clipped = match wrap.clip {
                Some(c) => {
                    let on = Rect::from_min_max(
                        rect.lerp_inside(Vec2::new((c.x / w) as f32, (c.y / h) as f32)),
                        rect.lerp_inside(Vec2::new(
                            (c.right() / w) as f32,
                            (c.bottom() / h) as f32,
                        )),
                    );
                    painter.with_clip_rect(painter.clip_rect().intersect(on))
                }
                None => painter.clone(),
            };
            clipped.add(Shape::mesh(mesh));
        }
        Ok(())
    }

    /// The index of the place `id`, made for `scene` at `size` or started again when it
    /// showed another scene or size.
    fn slot(&mut self, id: Id, scene: &Scene, size: [u32; 2]) -> usize {
        let at = match self.slots.iter().position(|s| s.id == id) {
            Some(at) => at,
            None => {
                self.slots.push(Slot {
                    id,
                    scene: scene.clone(),
                    size,
                    split: BTreeSet::new(),
                    segments: BTreeMap::new(),
                    last: BTreeMap::new(),
                    layers: Vec::new(),
                    rastered: BTreeMap::new(),
                    used: 0,
                });
                self.slots.len() - 1
            }
        };
        let slot = &mut self.slots[at];
        if slot.scene != *scene || slot.size != size {
            slot.scene = scene.clone();
            slot.size = size;
            slot.layers.clear();
            slot.last.clear();
            slot.rastered.clear();
            slot.split.clear();
            slot.segments.clear();
        }
        slot.used = self.clock;
        at
    }

    /// The bytes of pixels every place's layers hold.
    fn bytes(&self) -> usize {
        self.slots.iter().map(Slot::bytes).sum()
    }

    /// The place used longest ago other than `id`.
    fn oldest_but(&self, id: Id) -> Option<usize> {
        self.slots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.id != id)
            .min_by_key(|(_, s)| s.used)
            .map(|(i, _)| i)
    }

    /// The layers of the place at `at` for the items `runs` cuts the frame's items into,
    /// reusing every layer whose items are unchanged.
    #[allow(clippy::too_many_arguments)]
    fn layers(
        &mut self,
        ctx: &Context,
        at: usize,
        frame: &Frame,
        idents: &[Ident],
        runs: Vec<Range<usize>>,
        scale: f64,
        size: [u32; 2],
    ) -> Result<(), CanvasError> {
        let slot = &mut self.slots[at];
        let mut old = std::mem::take(&mut slot.layers);
        let items = &frame.list.items;
        let mut layers = Vec::with_capacity(runs.len());
        for run in runs {
            let wanted = &items[run.clone()];
            // A layer of one item that only moves, fades or cuts what it wraps is drawn from
            // the picture of what it wraps, which stays the same while the wrap moves.
            let unwrapped = match wanted {
                [item] => unwrap(item),
                _ => None,
            };
            let (wrap, content) = match &unwrapped {
                Some((wrap, inner)) => (Some(*wrap), std::slice::from_ref(inner)),
                None => (None, wanted),
            };
            if let Some(i) = old.iter().position(|l| l.items.as_slice() == content) {
                let mut layer = old.swap_remove(i);
                if wrap.is_some() {
                    self.work.composed += 1;
                }
                layer.wrap = wrap;
                layers.push(layer);
                continue;
            }
            let picture = raster(ctx, &frame.list, frame, content, scale, size, layers.len())?;
            self.work.layers += 1;
            self.work.items += content.len() as u64;
            if wrap.is_some() {
                self.work.composed += 1;
            }
            for ident in &idents[run] {
                *slot.rastered.entry(ident.clone()).or_default() += 1;
            }
            let bytes = picture
                .as_ref()
                .map_or(0, |(t, _)| t.size()[0] * t.size()[1] * 4);
            layers.push(Layer {
                items: content.to_vec(),
                picture,
                bytes,
                wrap,
            });
        }
        slot.layers = layers;
        Ok(())
    }
}

/// `item` as wrapping groups around what they draw: groups of the playback's own (no key) with
/// no mask, filter, link or snap, whose transforms, opacities and clips standing square to the
/// slide fold into one `Wrap`. What they draw is the item inside a chain of one-item groups, or
/// the innermost group itself without its transform, opacity and clip when it holds several
/// items (a whole slide a transition moves or fades). `None` when `item` is no such group or a
/// clip is not a rectangle standing square to the slide.
fn unwrap(item: &Item) -> Option<(Wrap, Item)> {
    let mut wrap = Wrap {
        at: Affine::IDENTITY,
        opacity: 1.0,
        clip: None,
    };
    let mut inner = item;
    let mut depth = 0;
    while let Item::Group(group) = inner {
        let plain = group.key.is_none()
            && group.mask.is_none()
            && group.filter.is_none()
            && group.link.is_none()
            && group.snap.is_none();
        let bare = group.transform == Affine::IDENTITY
            && group.opacity == Opacity::OPAQUE
            && group.clip.is_none();
        if !plain || (group.items.len() != 1 && bare) {
            break;
        }
        let at = wrap.at.then(group.transform);
        if let Some(clip) = &group.clip {
            let cut = rect_of(&clip.path).filter(|_| at.is_axis_aligned())?;
            let cut = at.covering(cut);
            wrap.clip = Some(match wrap.clip {
                Some(c) => intersection(c, cut)?,
                None => cut,
            });
        }
        wrap.at = at;
        wrap.opacity *= group.opacity.get() as f32;
        depth += 1;
        if group.items.len() != 1 {
            let mut core = group.clone();
            core.transform = Affine::IDENTITY;
            core.opacity = Opacity::OPAQUE;
            core.clip = None;
            return Some((wrap, Item::Group(core)));
        }
        inner = &group.items[0];
    }
    (depth > 0).then(|| (wrap, inner.clone()))
}

/// The rectangle `path` outlines, when it is one standing square to its axes.
fn rect_of(path: &Path) -> Option<SlideRect> {
    let bounds = path.control_bounds();
    let corners = bounds.corners();
    let on = |p: &Point| {
        corners
            .iter()
            .any(|c| (c.x - p.x).abs() < 1e-6 && (c.y - p.y).abs() < 1e-6)
    };
    let mut points = 0;
    for el in path.elements() {
        match el {
            PathEl::MoveTo(p) | PathEl::LineTo(p) => {
                if !on(p) {
                    return None;
                }
                points += 1;
            }
            PathEl::Close => {}
            PathEl::QuadTo(..) | PathEl::CubicTo(..) => return None,
        }
    }
    (4..=5).contains(&points).then_some(bounds)
}

/// The part two rectangles share; `None` when they share none.
fn intersection(a: SlideRect, b: SlideRect) -> Option<SlideRect> {
    let (x0, y0) = (a.x.max(b.x), a.y.max(b.y));
    let (x1, y1) = (a.right().min(b.right()), a.bottom().min(b.bottom()));
    (x1 > x0 && y1 > y0).then(|| SlideRect::new(x0, y0, x1 - x0, y1 - y0))
}

/// Whether every shape `timeline`'s effects target draws at `at` as it rests.
fn at_rest(timeline: &SlideTimeline, at: &At) -> bool {
    let targets = timeline.targets();
    timeline
        .state(at)
        .shapes
        .iter()
        .all(|(spid, state)| targets.get(spid).is_some_and(|t| state.is_rest(&t.rest)))
}

/// The keys of the groups that draw the shapes `timeline`'s effects target.
pub(crate) fn moving_keys(timeline: &SlideTimeline) -> BTreeSet<String> {
    let targets = timeline.targets();
    let mut keys = BTreeSet::new();
    for spid in timeline.state(&At::step(0, 0)).shapes.keys() {
        // A range of a shape's paragraphs is targeted under its shape's id and the range.
        let shape = spid.split('#').next().unwrap_or(spid);
        if let Some(target) = targets.get(shape) {
            keys.insert(target.key.clone());
            keys.extend(target.parts.iter().cloned());
        }
    }
    keys
}

/// Each item's ident.
fn idents_of(items: &[Item]) -> Vec<Ident> {
    let mut seen: BTreeMap<Option<String>, usize> = BTreeMap::new();
    items
        .iter()
        .map(|item| {
            let key = first_key(item);
            let n = seen.entry(key.clone()).or_default();
            let ident = (key, *n);
            *n += 1;
            ident
        })
        .collect()
}

/// The key of the first keyed group `item` draws.
fn first_key(item: &Item) -> Option<String> {
    let Item::Group(group) = item else {
        return None;
    };
    if let Some(key) = &group.key {
        return Some(key.as_str().to_owned());
    }
    group.items.iter().find_map(first_key)
}

/// Whether `item` draws a group keyed by one of `keys`, or one inside such a group (a key
/// `keys` holds and every key under it start the same).
fn draws_any(item: &Item, keys: &BTreeSet<String>) -> bool {
    let Item::Group(group) = item else {
        return false;
    };
    if group
        .key
        .as_ref()
        .is_some_and(|k| keys.contains(k.as_str()))
    {
        return true;
    }
    group.items.iter().any(|i| draws_any(i, keys))
}

/// The items cut into layers: each item `alone` names by itself, the items between them
/// together when `segments` puts them between the same two.
fn runs(
    idents: &[Ident],
    alone: &BTreeSet<Ident>,
    segments: &BTreeMap<Ident, usize>,
) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut open: Option<(usize, Option<usize>)> = None;
    for (i, ident) in idents.iter().enumerate() {
        if alone.contains(ident) {
            if let Some((s, _)) = open.take() {
                out.push(s..i);
            }
            out.push(i..i + 1);
            continue;
        }
        let segment = segments.get(ident).copied();
        match open {
            Some((_, at)) if at == segment => {}
            Some((s, _)) => {
                out.push(s..i);
                open = Some((i, segment));
            }
            None => open = Some((i, segment)),
        }
    }
    if let Some((s, _)) = open {
        out.push(s..idents.len());
    }
    out
}

/// Every one of `n` items in one layer.
fn one_layer(n: usize) -> Vec<Range<usize>> {
    std::iter::once(0..n).collect()
}

/// `items` of `list` rasterised alone at `scale` into a target of `size`, cut to the pixels
/// they cover and uploaded; `None` when they cover none.
fn raster(
    ctx: &Context,
    list: &DisplayList,
    frame: &Frame,
    items: &[Item],
    scale: f64,
    size: [u32; 2],
    n: usize,
) -> Result<Option<(TextureHandle, Rect)>, CanvasError> {
    let raster = slideglance_raster::render_items(
        list,
        &frame.faces,
        items,
        Affine::scale(scale, scale),
        size[0],
        size[1],
    )
    .map_err(CanvasError::Raster)?;
    let (w, h) = (raster.width() as usize, raster.height() as usize);
    let pixels = raster.premultiplied();
    let Some((x0, y0, x1, y1)) = covered(pixels, w, h) else {
        return Ok(None);
    };
    let (cw, ch) = (x1 - x0, y1 - y0);
    let mut cut = Vec::with_capacity(cw * ch * 4);
    for y in y0..y1 {
        let row = (y * w + x0) * 4;
        cut.extend_from_slice(&pixels[row..row + cw * 4]);
    }
    let image = ColorImage::from_rgba_premultiplied([cw, ch], &cut);
    let texture = ctx.load_texture(
        format!("played layer {n} {cw}x{ch}"),
        image,
        TextureOptions::LINEAR,
    );
    let (fw, fh) = (w as f32, h as f32);
    let place = Rect::from_min_max(
        pos2(x0 as f32 / fw, y0 as f32 / fh),
        pos2(x1 as f32 / fw, y1 as f32 / fh),
    );
    Ok(Some((texture, place)))
}

/// The box of the pixels of a `w` by `h` premultiplied picture that are not wholly
/// transparent, as left, top, right and bottom (the last two past the box).
fn covered(pixels: &[u8], w: usize, h: usize) -> Option<(usize, usize, usize, usize)> {
    let alpha = |x: usize, y: usize| pixels[(y * w + x) * 4 + 3];
    let top = (0..h).find(|&y| (0..w).any(|x| alpha(x, y) != 0))?;
    let bottom = (top..h).rev().find(|&y| (0..w).any(|x| alpha(x, y) != 0))? + 1;
    let left = (0..w).find(|&x| (top..bottom).any(|y| alpha(x, y) != 0))?;
    let right = (left..w)
        .rev()
        .find(|&x| (top..bottom).any(|y| alpha(x, y) != 0))?
        + 1;
    Some((left, top, right, bottom))
}

/// A length in device pixels as the raster backend rounds it: to the nearest, at least one.
fn side(v: f64) -> u32 {
    let px = v.round().max(1.0);
    if px >= f64::from(u32::MAX) {
        u32::MAX
    } else {
        px as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ident(key: &str) -> Ident {
        (Some(key.to_owned()), 0)
    }

    #[test]
    fn the_items_split_alone_are_layers_of_their_own_and_the_rest_runs_between() {
        let idents = vec![ident("a"), ident("b"), ident("c"), ident("d"), ident("e")];
        let none = BTreeMap::new();
        let split = BTreeSet::from([ident("b"), ident("d")]);
        assert_eq!(
            runs(&idents, &split, &none),
            vec![0..1, 1..2, 2..3, 3..4, 4..5]
        );
        let split = BTreeSet::from([ident("c")]);
        assert_eq!(runs(&idents, &split, &none), vec![0..2, 2..3, 3..5]);
        assert_eq!(runs(&idents, &BTreeSet::new(), &none), vec![0..5]);
    }

    #[test]
    fn the_items_either_side_of_a_hidden_moving_item_stay_apart() {
        // `x` is drawn alone and hidden: its neighbours keep the layers they had around it.
        let idents = vec![ident("a"), ident("b"), ident("c")];
        let segments = BTreeMap::from([(ident("a"), 0), (ident("b"), 1), (ident("c"), 1)]);
        let split = BTreeSet::from([ident("x")]);
        assert_eq!(runs(&idents, &split, &segments), vec![0..1, 1..3]);
    }

    #[test]
    fn the_covered_box_holds_every_pixel_drawn() {
        let (w, h) = (6, 4);
        let mut pixels = vec![0u8; w * h * 4];
        pixels[(w + 2) * 4 + 3] = 9;
        pixels[(2 * w + 4) * 4 + 3] = 1;
        assert_eq!(covered(&pixels, w, h), Some((2, 1, 5, 3)));
        assert_eq!(covered(&vec![0u8; w * h * 4], w, h), None);
    }
}
