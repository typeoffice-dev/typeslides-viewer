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
    Color32, ColorImage, Context, Id, Mesh, Painter, Rect, Shape, TextureHandle, TextureId,
    TextureOptions, Vec2, pos2,
};
use slideglance_color::{ResolvedColor, Rgb};
use slideglance_draw::{
    Affine, DisplayList, Fill, FillRule, GradientStop, Item, Mask, MaskKind, Opacity, Paint, Path,
    PathEl, PathItem, Point, Rect as SlideRect, Spread,
};
use slideglance_model::deck::Deck;
use slideglance_playback::{
    At, Frame, PlaybackError, SlidePicture, SlideTimeline, play, transition_into,
};

use crate::drawn::{CanvasError, DrawnSlide};

/// The most places the cache draws played slides in at once.
pub const PLAYED_SLOTS: usize = 2;

/// The most scenes drawn ahead at once: the change into the next slide and its first step.
pub const PREPARED: usize = 2;

/// The most layers one place is drawn in: enough that every element a slide's effects target
/// keeps a layer of its own after it settles, so a step rasterises what it moves and never the
/// elements earlier steps left at rest. A layer holds only the pixels it covers, and
/// [`PLAYED_BUDGET`] bounds their bytes.
pub const MAX_LAYERS: usize = 256;

/// The most bytes of pixels the layers of every place hold: about four slides at 3840 by 2160
/// pixels, the slide shown, the presenter's preview and the change and the slide drawn ahead.
pub const PLAYED_BUDGET: usize = 128 << 20;

/// What a show asks the canvas to draw instead of the slide at rest.
#[derive(Clone, Copy, Debug)]
pub enum Playing<'a> {
    /// The slide at `at` of its timeline.
    Step {
        timeline: &'a SlideTimeline,
        at: &'a At,
    },
    /// The change into the slide from the slide at `from`, or from black (`None`), `t` ms into
    /// the slide's transition: `from` at the end of its last step, the slide at its first
    /// step's start.
    Transition {
        from: Option<usize>,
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
    /// Of the layers rasterised, the ones drawn ahead of the scene they show.
    pub prepared: u64,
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
/// wrap: the map from the picture's slide px to the slide's, its opacity, the rectangle of the
/// slide it is cut to and the soft edge a wipe or a split masks it with.
#[derive(Clone, Debug, PartialEq)]
struct Wrap {
    at: Affine,
    opacity: f32,
    clip: Option<SlideRect>,
    ramp: Option<Ramp>,
}

/// A mask whose alpha changes along one axis of the picture alone, as a wipe's and a split's
/// do: offset 0 at `from` and 1 at `to` along x (`across`) or y, in the picture's slide px,
/// and the alphas at the offsets `stops` names, in order, the ends carried on past them.
#[derive(Clone, Debug, PartialEq)]
struct Ramp {
    across: bool,
    from: f64,
    to: f64,
    stops: Vec<(f64, f32)>,
}

impl Ramp {
    /// The alpha at `x` along the axis: coming from below (`after` false) or from above, so a
    /// hard edge (two stops at one offset) has each side's alpha.
    fn alpha(&self, x: f64, after: bool) -> f32 {
        let span = self.to - self.from;
        let t = if span == 0.0 {
            0.0
        } else {
            (x - self.from) / span
        };
        let Some(first) = self.stops.first() else {
            return 0.0;
        };
        let last = self.stops[self.stops.len() - 1];
        if t < first.0 || (t == first.0 && !after) {
            return first.1;
        }
        if t > last.0 || (t == last.0 && after) {
            return last.1;
        }
        for w in self.stops.windows(2) {
            let (a, b) = (w[0], w[1]);
            let inside = if after {
                t >= a.0 && t < b.0
            } else {
                t > a.0 && t <= b.0
            };
            if inside {
                let k = ((t - a.0) / (b.0 - a.0)) as f32;
                return a.1 + (b.1 - a.1) * k;
            }
        }
        last.1
    }

    /// Where along the axis the alpha's slope changes, in the picture's slide px.
    fn breaks(&self) -> impl Iterator<Item = f64> + '_ {
        self.stops
            .iter()
            .map(|(o, _)| self.from + (self.to - self.from) * o)
    }
}

/// A place a played slide is drawn in.
struct Slot {
    id: Id,
    scene: Scene,
    size: [u32; 2],
    /// Whether the place is drawn ahead of the scene it shows ([`PlayedCache::prepare`]),
    /// for no place on the screen yet.
    prepared: bool,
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
    fn new(id: Id, scene: Scene, size: [u32; 2], prepared: bool) -> Self {
        Slot {
            id,
            scene,
            size,
            prepared,
            split: BTreeSet::new(),
            segments: BTreeMap::new(),
            last: BTreeMap::new(),
            layers: Vec::new(),
            rastered: BTreeMap::new(),
            used: 0,
        }
    }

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
                // A show that comes from no slide changes into the slide from black.
                let (outgoing, from_key) = match from {
                    Some(from) => (self.rest(&from.key, from), from.key.clone()),
                    None => (Arc::new(black(&rest)?), String::new()),
                };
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
                (Scene::Transition(from_key, into.key.clone()), played, None)
            }
        };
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
        self.work.played += 1;
        self.clock += 1;
        let bounds = frame.list.bounds();
        let size = [side(bounds.width * scale), side(bounds.height * scale)];
        let at = self.slot(id, &scene, size);
        let items = &frame.list.items;
        let idents = self.update(ctx, at, frame, rest.as_deref(), moving, scale, None)?;
        // Past the budget the places prepared go first, then the other places, then this one
        // is drawn as one layer.
        while self.bytes() > PLAYED_BUDGET {
            let Some(prepared) = self.slots.iter().position(|s| s.prepared) else {
                break;
            };
            self.slots.remove(prepared);
        }
        while self.bytes() > PLAYED_BUDGET && self.slots.len() > 1 {
            let Some(oldest) = self.oldest_but(id) else {
                break;
            };
            self.slots.remove(oldest);
        }
        let at = self.slots.iter().position(|s| s.id == id).unwrap_or(0);
        if self.bytes() > PLAYED_BUDGET && self.slots[at].layers.len() > 1 {
            self.layers(
                ctx,
                at,
                frame,
                &idents,
                one_layer(items.len()),
                scale,
                size,
                None,
            )?;
        }
        while self.slots.iter().filter(|s| !s.prepared).count() > PLAYED_SLOTS {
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
            let Some(wrap) = &layer.wrap else {
                let on = Rect::from_min_max(
                    rect.lerp_inside(cut.min.to_vec2()),
                    rect.lerp_inside(cut.max.to_vec2()),
                );
                painter.image(texture.id(), on, full, Color32::WHITE);
                continue;
            };
            let mesh = wrapped_mesh(texture.id(), *cut, wrap, (w, h), rect);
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

    /// Brings the place at `at` up to `frame`, whose slide at rest is `rest` (`None` for a
    /// transition) and whose effects target the elements `moving`: cuts its items into layers
    /// and rasterises the layers whose items changed, at most `budget` of them when one is
    /// given (the others left for a later frame). Answers the frame's idents.
    #[allow(clippy::too_many_arguments)]
    fn update(
        &mut self,
        ctx: &Context,
        at: usize,
        frame: &Frame,
        rest: Option<&Frame>,
        moving: &BTreeSet<String>,
        scale: f64,
        budget: Option<usize>,
    ) -> Result<Vec<Ident>, CanvasError> {
        let bounds = frame.list.bounds();
        let size = [side(bounds.width * scale), side(bounds.height * scale)];
        let scene = self.slots[at].scene.clone();
        let items = &frame.list.items;
        let idents = idents_of(items);
        let runs = {
            let slot = &mut self.slots[at];
            let fresh = slot.last.is_empty();
            if fresh {
                // An element an effect of the slide targets is a layer of its own from the
                // scene's first frame, hidden or not; the elements between two of them are one.
                let rest = rest.unwrap_or(frame);
                // A transition moves, fades or cuts each slide it shows as one item: each is a
                // layer of its own, drawn from its picture as the wrap changes.
                if matches!(&scene, Scene::Transition(..)) {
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
        self.layers(ctx, at, frame, &idents, runs, scale, size, budget)?;
        Ok(idents)
    }

    /// Draws ahead what `played`, whose slide's effects target the elements `moving`, shows at
    /// `scale` device pixels a slide px: at most `budget` of its layers are rasterised in a
    /// place of its own, which the first frame that shows its scene at that size takes over.
    /// Answers whether every layer is drawn.
    ///
    /// # Errors
    ///
    /// [`CanvasError::Raster`] when the backend refuses a layer.
    pub(crate) fn prepare(
        &mut self,
        ctx: &Context,
        played: Played,
        moving: &BTreeSet<String>,
        scale: f64,
        budget: usize,
    ) -> Result<bool, CanvasError> {
        let Played { scene, frame, rest } = played;
        let bounds = frame.list.bounds();
        let size = [side(bounds.width * scale), side(bounds.height * scale)];
        if self
            .slots
            .iter()
            .any(|s| !s.prepared && s.scene == scene && s.size == size)
        {
            return Ok(true);
        }
        self.clock += 1;
        let at = match self
            .slots
            .iter()
            .position(|s| s.prepared && s.scene == scene && s.size == size)
        {
            Some(at) => at,
            None => {
                while self.slots.iter().filter(|s| s.prepared).count() >= PREPARED {
                    let Some(oldest) = self
                        .slots
                        .iter()
                        .enumerate()
                        .filter(|(_, s)| s.prepared)
                        .min_by_key(|(_, s)| s.used)
                        .map(|(i, _)| i)
                    else {
                        break;
                    };
                    self.slots.remove(oldest);
                }
                self.slots.push(Slot::new(Id::NULL, scene, size, true));
                self.slots.len() - 1
            }
        };
        self.slots[at].used = self.clock;
        let before = self.work.layers;
        let idents = self.update(
            ctx,
            at,
            &frame,
            rest.as_deref(),
            moving,
            scale,
            Some(budget),
        )?;
        let slot = &mut self.slots[at];
        slot.last = idents
            .into_iter()
            .zip(frame.list.items.iter().cloned())
            .collect();
        let drawn = self.work.layers - before;
        self.work.prepared += drawn;
        let done = drawn < budget as u64;
        // A place prepared past the budget is not kept.
        if self.bytes() > PLAYED_BUDGET {
            self.slots.remove(at);
            return Ok(true);
        }
        Ok(done)
    }

    /// The index of the place `id`, made for `scene` at `size` or started again when it
    /// showed another scene or size.
    fn slot(&mut self, id: Id, scene: &Scene, size: [u32; 2]) -> usize {
        let mine = self.slots.iter().position(|s| s.id == id && !s.prepared);
        let shows =
            mine.is_some_and(|at| self.slots[at].scene == *scene && self.slots[at].size == size);
        // A scene drawn ahead is taken over by the place that comes to show it.
        let ahead = self
            .slots
            .iter()
            .position(|s| s.prepared && s.scene == *scene && s.size == size);
        if let (false, Some(ahead)) = (shows, ahead) {
            let slot = &mut self.slots[ahead];
            slot.id = id;
            slot.prepared = false;
            slot.used = self.clock;
            if let Some(old) = mine {
                self.slots.remove(old);
            }
            return self
                .slots
                .iter()
                .position(|s| s.id == id && !s.prepared)
                .unwrap_or(0);
        }
        let at = match mine {
            Some(at) => at,
            None => {
                self.slots.push(Slot::new(id, scene.clone(), size, false));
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
            .filter(|(_, s)| s.prepared || s.id != id)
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
        budget: Option<usize>,
    ) -> Result<(), CanvasError> {
        let mut drawn = 0;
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
                Some((wrap, inner)) => (Some(wrap.clone()), std::slice::from_ref(inner)),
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
            if budget.is_some_and(|b| drawn >= b) {
                continue;
            }
            drawn += 1;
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

/// The picture `texture`, cut from the slide's unit rectangle `cut`, moved and faded by
/// `wrap` and placed on the screen rectangle `rect` of a slide `size` px: one quad, or a strip
/// of quads along a ramp, each corner's alpha the ramp's there.
fn wrapped_mesh(texture: TextureId, cut: Rect, wrap: &Wrap, size: (f64, f64), rect: Rect) -> Mesh {
    let (w, h) = size;
    let (x0, y0) = (f64::from(cut.min.x) * w, f64::from(cut.min.y) * h);
    let (x1, y1) = (f64::from(cut.max.x) * w, f64::from(cut.max.y) * h);
    let (lo, hi) = match &wrap.ramp {
        Some(r) if r.across => (x0, x1),
        Some(_) => (y0, y1),
        None => (x0, x1),
    };
    let mut cuts = vec![lo, hi];
    if let Some(ramp) = &wrap.ramp {
        cuts.extend(ramp.breaks().filter(|x| *x > lo && *x < hi));
        cuts.sort_by(f64::total_cmp);
    }
    let on_screen = |x: f64, y: f64| {
        let p = wrap.at.apply(Point::new(x, y));
        rect.lerp_inside(Vec2::new((p.x / w) as f32, (p.y / h) as f32))
    };
    let tint = |alpha: f32| {
        let a = (wrap.opacity.clamp(0.0, 1.0) * alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        Color32::from_rgba_premultiplied(a, a, a, a)
    };
    let mut mesh = Mesh::with_texture(texture);
    for pair in cuts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b <= a && cuts.len() > 2 {
            continue;
        }
        let (start, end) = match &wrap.ramp {
            Some(r) => (tint(r.alpha(a, true)), tint(r.alpha(b, false))),
            None => (tint(1.0), tint(1.0)),
        };
        let across = wrap.ramp.as_ref().is_none_or(|r| r.across);
        // The quad's corners from `a` to `b` along the axis, the whole picture the other way.
        let corners = if across {
            [(a, y0, start), (b, y0, end), (b, y1, end), (a, y1, start)]
        } else {
            [(x0, a, start), (x1, a, start), (x1, b, end), (x0, b, end)]
        };
        let base = mesh.vertices.len() as u32;
        for (x, y, color) in corners {
            let uv = pos2(
                ((x - x0) / (x1 - x0).max(f64::MIN_POSITIVE)) as f32,
                ((y - y0) / (y1 - y0).max(f64::MIN_POSITIVE)) as f32,
            );
            mesh.vertices.push(Vertex {
                pos: on_screen(x, y),
                uv,
                color,
            });
        }
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    mesh
}

/// `item` as wrapping groups around what they draw: groups of the playback's own (no key) with
/// no filter, link or snap, whose transforms, opacities, clips standing square to the slide
/// and one mask that is a [`Ramp`] fold into one `Wrap`. What they draw is the item inside a
/// chain of one-item groups, or the innermost group itself without its transform, opacity,
/// clip and mask when it holds several items (a whole slide a transition moves, fades or
/// wipes). `None` when `item` is no such group, a clip is not a rectangle standing square to
/// the slide, or a group below the ramp's moves what it masks.
fn unwrap(item: &Item) -> Option<(Wrap, Item)> {
    let mut wrap = Wrap {
        at: Affine::IDENTITY,
        opacity: 1.0,
        clip: None,
        ramp: None,
    };
    // The map of the masked group's space, which the picture's must stay.
    let mut ramp_at = None;
    let mut inner = item;
    let mut depth = 0;
    while let Item::Group(group) = inner {
        let plain = group.key.is_none()
            && group.filter.is_none()
            && group.link.is_none()
            && group.snap.is_none();
        let bare = group.transform == Affine::IDENTITY
            && group.opacity == Opacity::OPAQUE
            && group.clip.is_none()
            && group.mask.is_none();
        if !plain || (group.items.len() != 1 && bare) {
            break;
        }
        // A mask other than one ramp is drawn into the picture, with what it masks.
        let ramp = match &group.mask {
            Some(_) if wrap.ramp.is_some() => break,
            Some(mask) => match ramp_of(mask) {
                Some(ramp) => Some(ramp),
                None => break,
            },
            None => None,
        };
        let at = wrap.at.then(group.transform);
        if let Some(clip) = &group.clip {
            let cut = rect_of(&clip.path).filter(|_| at.is_axis_aligned())?;
            let cut = at.covering(cut);
            wrap.clip = Some(match wrap.clip {
                Some(c) => intersection(c, cut)?,
                None => cut,
            });
        }
        if let Some((ramp, cut)) = ramp {
            // Past the mask's rectangle the mask shows nothing.
            let cut = at.covering(cut);
            wrap.clip = Some(match wrap.clip {
                Some(c) => intersection(c, cut)?,
                None => cut,
            });
            wrap.ramp = Some(ramp);
            ramp_at = Some(at);
        }
        wrap.at = at;
        wrap.opacity *= group.opacity.get() as f32;
        depth += 1;
        if group.items.len() != 1 {
            let mut core = group.clone();
            core.transform = Affine::IDENTITY;
            core.opacity = Opacity::OPAQUE;
            core.clip = None;
            core.mask = None;
            if ramp_at.is_some_and(|a| a != wrap.at) {
                return None;
            }
            return Some((wrap, Item::Group(core)));
        }
        inner = &group.items[0];
    }
    if ramp_at.is_some_and(|a| a != wrap.at) {
        return None;
    }
    (depth > 0).then(|| (wrap, inner.clone()))
}

/// `mask` as a [`Ramp`] in its group's space and the rectangle past which it shows nothing:
/// one rectangle standing square to the axes (in groups that only move or scale it), filled
/// white with a linear gradient along x or y whose ends carry on. A mask that draws nothing
/// is a ramp of alpha 0. `None` for any other mask.
fn ramp_of(mask: &Mask) -> Option<(Ramp, SlideRect)> {
    let Some(mut item) = (match mask.items.as_slice() {
        [] => None,
        [item] => Some(item),
        _ => return None,
    }) else {
        let ramp = Ramp {
            across: true,
            from: 0.0,
            to: 1.0,
            stops: vec![(0.0, 0.0)],
        };
        return Some((ramp, SlideRect::new(0.0, 0.0, 0.0, 0.0)));
    };
    let mut at = Affine::IDENTITY;
    while let Item::Group(g) = item {
        let bare = g.items.len() == 1
            && g.clip.is_none()
            && g.mask.is_none()
            && g.filter.is_none()
            && g.opacity == Opacity::OPAQUE;
        if !bare {
            return None;
        }
        at = at.then(g.transform);
        item = &g.items[0];
    }
    let Item::Path(path) = item else {
        return None;
    };
    let Some(Fill {
        paint: Paint::Linear(gradient),
        ..
    }) = &path.fill
    else {
        return None;
    };
    if path.stroke.is_some() || gradient.spread != Spread::Pad || !at.is_axis_aligned() {
        return None;
    }
    let cut = at.covering(rect_of(&path.path)?);
    let to_space = at.then(gradient.transform);
    if !to_space.is_axis_aligned() {
        return None;
    }
    let (a, b) = (to_space.apply(gradient.start), to_space.apply(gradient.end));
    let across = (a.y - b.y).abs() < 1e-9;
    if !across && (a.x - b.x).abs() >= 1e-9 {
        return None;
    }
    let white = |c: &GradientStop| {
        let k = c.color.rgb;
        (k.r, k.g, k.b) == (255, 255, 255)
    };
    let stops = gradient.stops.as_slice();
    if mask.kind == MaskKind::Luminance && !stops.iter().all(white) {
        return None;
    }
    let ramp = Ramp {
        across,
        from: if across { a.x } else { a.y },
        to: if across { b.x } else { b.y },
        stops: stops
            .iter()
            .map(|s| (s.offset, s.color.alpha.clamp(0.0, 1.0) as f32))
            .collect(),
    };
    Some((ramp, cut))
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

/// A picture of `like`'s size filled black: what a show coming from no slide changes from.
fn black(like: &Frame) -> Result<Frame, CanvasError> {
    let bounds = like.list.bounds();
    let refused = |e| CanvasError::Playback(PlaybackError::Draw(e));
    let mut list = DisplayList::new(bounds.width, bounds.height).map_err(refused)?;
    let path = Path::rect(bounds).map_err(refused)?;
    list.items.push(Item::Path(PathItem::filled(
        path,
        Fill {
            paint: Paint::Solid(ResolvedColor::opaque(Rgb::new(0, 0, 0))),
            rule: FillRule::NonZero,
        },
    )));
    Ok(Frame {
        list,
        faces: Vec::new(),
        text_ranges: Vec::new(),
    })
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
    use slideglance_playback::transition::Transition;
    use slideglance_playback::{TransitionKind, transition};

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

    /// A frame of `w` by `h` px filled with one colour.
    fn filled(w: f64, h: f64, rgb: (u8, u8, u8)) -> Frame {
        let mut list = DisplayList::new(w, h).unwrap();
        list.items.push(Item::Path(PathItem::filled(
            Path::rect(SlideRect::new(0.0, 0.0, w, h)).unwrap(),
            Fill {
                paint: Paint::Solid(ResolvedColor::opaque(Rgb::new(rgb.0, rgb.1, rgb.2))),
                rule: FillRule::NonZero,
            },
        )));
        Frame {
            list,
            faces: Vec::new(),
            text_ranges: Vec::new(),
        }
    }

    #[test]
    fn a_split_composed_from_its_picture_shows_what_its_mask_shows() {
        let (w, h) = (96.0, 54.0);
        let (from, into) = (filled(w, h, (0, 0, 255)), filled(w, h, (255, 0, 0)));
        for (horizontal, out) in [(false, true), (true, false)] {
            let split = Transition {
                kind: TransitionKind::Split { horizontal, out },
                duration: 1000,
            };
            for t in [150, 500, 850] {
                let played = transition(&from, &into, &split, t).unwrap();
                let list = &played.frame.list;
                let incoming = &list.items[1];
                let (wrap, inner) = unwrap(incoming).expect("the incoming slide under its ramp");
                assert!(wrap.ramp.is_some(), "the split's mask is a ramp");
                // What the backend draws of the masked slide, and of its picture alone.
                let masked = slideglance_raster::render_items(
                    list,
                    &[],
                    std::slice::from_ref(incoming),
                    Affine::IDENTITY,
                    96,
                    54,
                )
                .unwrap();
                let picture = slideglance_raster::render_items(
                    list,
                    &[],
                    std::slice::from_ref(&inner),
                    Affine::IDENTITY,
                    96,
                    54,
                )
                .unwrap();
                let (m, p) = (masked.premultiplied(), picture.premultiplied());
                let ramp = wrap.ramp.as_ref().unwrap();
                let clip = wrap.clip.unwrap();
                for y in 0..54 {
                    for x in 0..96 {
                        let (cx, cy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
                        let along = if ramp.across { cx } else { cy };
                        let inside = cx >= clip.x
                            && cx <= clip.right()
                            && cy >= clip.y
                            && cy <= clip.bottom();
                        let alpha = if inside { ramp.alpha(along, true) } else { 0.0 };
                        let i = ((y * 96 + x) * 4 + 3) as usize;
                        let want = f32::from(p[i]) * alpha * wrap.opacity;
                        assert!(
                            (want - f32::from(m[i])).abs() <= 3.0,
                            "split {horizontal} {out} at {t} ms, pixel {x},{y}: {} drawn, {want} composed",
                            m[i]
                        );
                    }
                }
            }
        }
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
