//! A slide show's slide at a playback position: the display list `typeslides-playback`
//! answers for the slide at a step and a time ([`play`]) or for the change between two slides
//! ([`transition_into`]), drawn in layers so a frame rasterises only what moved.
//!
//! Layers: the list's top-level items (the slide's elements, each a group keyed by its
//! provenance, and the groups the playback wraps around a moved one) are cut into runs. An
//! element an effect of the slide targets is a layer of its own; the elements between two of
//! them are one layer. Each layer is rasterised alone through the same backend
//! (`typecore_raster::render_items` over the whole list's face and image tables), cut to
//! the pixels it covers and uploaded; the layers are drawn bottom first. A frame rasterises a
//! layer only when its items differ from the ones its picture was drawn from, so on a step
//! the still elements are drawn once and the moved ones once a frame in which they moved.
//! Layers compose with the source-over rule the backend draws with, so the picture is the
//! whole list's within one level of each channel's rounding. What only moves, fades, cuts or masks
//! a picture drawn before is the screen's work ([`crate::wrap`]): a change between two slides
//! rasterises each of them once.
//!
//! From one change to the next a slide's picture is kept where the slide stands as it was drawn:
//! the one a change ended on is what shows the slide at rest where no drawing threads run
//! ([`PlayedCache::stands`]), and what the next change starts from.
//!
//! Bound: [`PLAYED_SLOTS`] places drawn (the show's slide on the audience's display and in the
//! presenter view, and the presenter's preview), the
//! one used longest ago released first; at most [`MAX_LAYERS`] layers a place, past which the
//! elements that did not move this frame are drawn together; and the budget's bytes of pixels
//! in all, past which a change is drawn from smaller layers and a slide's steps as one layer:
//! [`PLAYED_BUDGET`], or [`SHOW_LAYERS`] whole slides at the size a show draws them, at most an
//! eighth of the memory free but [`CHANGE_LAYERS`] of them however little is
//! ([`PlayedCache::fit_budget`]). The slides' pictures at rest ([`Frame`]) are held for at most [`PLAYED_SLOTS`] + 1 slides and released when a build
//! redraws their slide ([`PlayedCache::invalidate`]).
//!
//! Drawn ahead where drawing threads run, a scene's layers are rasterised on them
//! ([`LayerJob`], a task of the drawing threads) and only uploaded in a frame: a scene whose layers are all
//! drawn is ready ([`Prepared::Ready`]), and a show waits for that before it plays it, so no
//! frame of a change between slides rasterises one. Without threads (wasm32) they are
//! rasterised in the frame as before. At most [`typecore_canvas::ahead::TASKS_IN_FLIGHT`] layers wait
//! on the threads, drawn or landed, each counted against the budget at its raster target
//! (twice where its pixels are kept) until it is uploaded; the ones of a scene no place holds any more are let go.
//! A layer as large as a slide at a show's size is sent only while no other large drawing is on the
//! threads ([`Drawers::admits`]), so a scene the show has left holds up the one it shows by one at most.
//!
//! Live editing: an edit drops the places of the slides it changed and the layers waiting for
//! them; what lands for them after is thrown away. Nothing of another slide is redrawn.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::OnceLock;

use egui::{Color32, ColorImage, Context, Id, Painter, Rect, Shape, TextureHandle, Ui, Vec2, pos2};
#[cfg(not(target_arch = "wasm32"))]
use sysinfo::{MemoryRefreshKind, RefreshKind, System};
use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{DisplayList, Fill, FillRule, ImageFormat, Item, Paint, Path, PathItem};
use typecore_units::float::det_powi;
use typeslides_model::deck::Deck;
use typeslides_playback::{
    Animated, At, Frame, PlaybackError, Skipped, SlidePicture, SlideRedraw, SlideTimeline,
    last_position, play_redrawn, transition_into, transition_into_redrawn,
};
use typeslides_render::RenderOptions;

use crate::layer_pixels::{Pixels, draw, image_of, over, upload, upload_image};
use crate::slide_cache::SlideCache;
use crate::slide_drawn::{DrawnSlide, SlideDrawer};
use crate::slide_error::SlideError;
use crate::wrap::{Wrap, pictured, unwrap, wrapped_mesh};
use typecore_canvas::ahead::{Drawers, TASKS_IN_FLIGHT, Task};
use typecore_canvas::canvas::{AheadLimits, Canvas, PageState};
use typecore_canvas::error::CanvasError;
use typecore_canvas::page::DrawnFor;
use typecore_canvas::reach::{PixelBox, box_bytes, reach};
use typecore_canvas::scene::{Prepared, Scene as CanvasScene};
use typecore_canvas::surface::build_key;
use typecore_canvas::transform::PageTransform;
use typecore_registry::part::PartChanges;
use typeslides_playback::TransitionKind;
use typeslides_playback::transition::{FROM, Transition};
use typeslides_registry::kinds::SLIDE;

/// The most places the cache draws played slides in at once: the show's slide on the audience's
/// display, the same slide in the presenter view and the presenter's preview of the next one.
/// With fewer, the three places released each other's layers every frame, which a window that
/// had already put them in its frame then drew from layers no longer there.
pub const PLAYED_SLOTS: usize = 3;

/// The most scenes drawn ahead at once: the change into the next slide, its first step and
/// the previous slide at the step it ended on.
pub const PREPARED: usize = 3;

/// The most layers one place is drawn in: enough for the elements one step of a slide moves
/// together to stay apart (72 fade-ins start together on one measured slide), the bytes of all
/// of them bounded by [`PLAYED_BUDGET`]. Past it an element drawn alone that stands still is
/// folded onto the layer below it: drawn alone onto that layer's pixels, so a fold costs the
/// one element and never the elements folded before it.
pub const MAX_LAYERS: usize = 96;

/// The most bytes of pixels the layers of every place hold: about four slides at 3840 by 2160
/// pixels, the slide shown, the presenter's preview and the change and the slide drawn ahead.
pub const PLAYED_BUDGET: usize = 128 << 20;

/// The layers of a whole slide at the size a show draws it that the budget holds at least
/// ([`PlayedCache::fit_budget`]): the change that plays and the next one drawn ahead beside
/// it, two slides each, and the two the slide shown or the presenter's preview hold.
pub const SHOW_LAYERS: usize = 6;

/// The layers of a whole slide at the size a show draws it that the budget holds however little
/// memory is free ([`PlayedCache::fit_budget`]): the two of the change that plays in each of the
/// show's two windows, on displays of one size, and the raster target of the last of them. With
/// fewer the windows take each other's layers, and each draws its slides again in every frame.
pub const CHANGE_LAYERS: usize = 5;

/// How often the sides of the layers of a change are halved at most: [`MAX_LAYERS`] whole slides at a
/// sixteenth of their sides take less than one at its size.
const HALVED_AT_MOST: i32 = 4;

/// How many places drawn ago the last frame of a place on the screen is at most: each window draws
/// its places once a frame, and draws as many scenes ahead.
const DRAWN_LATELY: u64 = 2 * (PLAYED_SLOTS + PREPARED) as u64;

/// The scenes refused for want of room that the cache remembers, so a scene too big for the
/// budget is not drawn again every frame; the oldest is forgotten past it.
const REFUSED_KEPT: usize = 64;

/// The share of the memory free when the budget is first sized that it may take at most.
#[cfg(not(target_arch = "wasm32"))]
const MEMORY_SHARE: usize = 8;

/// The budget of a show whose whole slide takes `layer` bytes, where the memory free lets it
/// take `cap`: [`SHOW_LAYERS`] slides within the cap, and [`CHANGE_LAYERS`] whatever the cap.
fn budget_for(layer: usize, cap: usize) -> usize {
    let whole = layer.saturating_mul(SHOW_LAYERS);
    whole.min(cap).max(layer.saturating_mul(CHANGE_LAYERS))
}

/// The most bytes the budget may grow to past [`CHANGE_LAYERS`]: an eighth of the memory free
/// when first asked, read once. Without a reading (wasm32), [`PLAYED_BUDGET`].
fn budget_cap() -> usize {
    #[cfg(not(target_arch = "wasm32"))]
    {
        static CAP: OnceLock<usize> = OnceLock::new();
        *CAP.get_or_init(|| {
            let system = System::new_with_specifics(
                RefreshKind::nothing().with_memory(MemoryRefreshKind::nothing().with_ram()),
            );
            let free = usize::try_from(system.available_memory()).unwrap_or(usize::MAX);
            (free / MEMORY_SHARE).max(PLAYED_BUDGET)
        })
    }
    #[cfg(target_arch = "wasm32")]
    {
        PLAYED_BUDGET
    }
}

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
            } => {
                from_timeline.draws_text_ranges()
                    || timeline.draws_text_ranges()
                    || timeline.morphs_units()
            }
        }
    }

    /// Whether the slide at rest is drawn with each word and letter apart: an effect of a slide
    /// it draws plays a shape's text word by word or letter by letter, or the change into the
    /// slide is a morph.
    pub(crate) fn text_units(&self) -> bool {
        match self {
            Playing::Step { timeline, .. } => timeline.draws_text_units(),
            Playing::Transition {
                from_timeline,
                timeline,
                ..
            } => {
                from_timeline.draws_text_units()
                    || timeline.draws_text_units()
                    || timeline.morphs_units()
            }
        }
    }

    /// Whether the slide at rest is drawn with each chart part apart: an effect of a slide it
    /// draws builds a chart part by part.
    pub(crate) fn graphic_parts(&self) -> bool {
        match self {
            Playing::Step { timeline, .. } => timeline.draws_graphic_parts(),
            Playing::Transition {
                from_timeline,
                timeline,
                ..
            } => from_timeline.draws_graphic_parts() || timeline.draws_graphic_parts(),
        }
    }

    /// The keys of the groups a step's effects target in `rest`, the slide at rest; none for a
    /// transition, which moves whole slides.
    fn moving(&self, rest: &Frame) -> BTreeSet<String> {
        match self {
            Playing::Step { timeline, .. } => moving_keys(timeline, rest),
            Playing::Transition { .. } => BTreeSet::new(),
        }
    }
}

/// Names the elements the effects of a slide target in the slide at rest it is given: asked once a
/// scene, when its items are first cut into layers.
type Moving<'a> = &'a dyn Fn(&Frame) -> BTreeSet<String>;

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
    /// Of the items those layers drew, the ones drawn ahead.
    pub prepared_items: u64,
    /// Elements folded onto a layer's pixels.
    pub folded: u64,
    /// The most bytes of pixels held at once, counted at each allocation with the raster
    /// target it takes.
    pub peak: usize,
}

/// A position the playback answered: the scene it belongs to, its picture, and for a step the
/// slide's picture at rest, whose order of elements cuts the layers.
pub(crate) struct Played {
    pub scene: Scene,
    pub frame: Frame,
    /// The elements the position could not draw ([`typeslides_playback::Skipped`]).
    pub skipped: Vec<Skipped>,
    pub rest: Option<Arc<Frame>>,
    /// The picture at rest of the slide a change comes from, when its last step leaves it as it
    /// rests: a change into it that ended on that picture holds what this one starts from.
    pub leaves: Option<Arc<Frame>>,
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
    /// The pixels of a layer the screen draws as they stand, kept so an element can be folded
    /// onto them.
    pixels: Option<Pixels>,
    /// The bytes the texture and the kept pixels take.
    bytes: usize,
    /// The move, fade and cut the screen applies to the picture, for a layer whose item only
    /// wraps a picture it has drawn already; `None` for a picture drawn as it stands.
    wrap: Option<Wrap>,
    /// Whether the last frame drew nothing of it: a layer of a change between slides, or of a
    /// scene drawn ahead, that another of its frames draws, kept for that one.
    idle: bool,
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
    /// The items that changed in some frame of the scene: the ones folded first.
    moved: BTreeSet<Ident>,
    /// Whether the scene's layers did not fit in the budget: it is drawn as one layer
    /// from then on.
    over: bool,
    /// How often the sides of the layers of a change were halved to fit them in the budget.
    halved: i32,
    layers: Vec<Layer>,
    /// Whether layers of the place are drawn by the drawing threads and not yet landed.
    waiting: bool,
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
            moved: BTreeSet::new(),
            over: false,
            halved: 0,
            layers: Vec::new(),
            waiting: false,
            rastered: BTreeMap::new(),
            used: 0,
        }
    }

    fn bytes(&self) -> usize {
        self.layers.iter().map(|l| l.bytes).sum()
    }

    /// Draws the change from layers whose sides are halved so often: the ones held are of another
    /// size then.
    fn halve(&mut self, halved: i32) {
        if self.halved != halved {
            self.halved = halved;
            self.layers.clear();
        }
    }

    /// Keeps `layer` for the scene's frames, unless a layer draws the same already.
    fn hold(&mut self, layer: Layer) {
        if self.layers.iter().all(|l| l.items != layer.items) {
            self.layers.push(layer);
        }
    }

    /// The picture of the whole slide `key`, whose items at rest are `rest`, that the change into it
    /// drew here at `size`; `None` for a place that shows no such change, or one that drew the slide
    /// otherwise than it rests or smaller.
    fn ends_on(&self, key: &str, size: [u32; 2], rest: &[Item]) -> Option<&(TextureHandle, Rect)> {
        let came = matches!(&self.scene, Scene::Transition(_, into) if into == key);
        if self.size != size || self.halved > 0 || !came {
            return None;
        }
        let whole = self.layers.iter().find(|l| shows_whole(l, rest));
        whole.and_then(|l| l.picture.as_ref())
    }
}

/// A layer of a scene drawn ahead that the drawing threads draw: the place's scene and size
/// and the items it draws, with its pixels once it has landed.
struct Pending {
    id: u64,
    scene: Scene,
    size: [u32; 2],
    items: Vec<Item>,
    /// The bytes it is counted at against the budget until it is uploaded or let go:
    /// its raster target, twice for a layer whose pixels are kept beside their picture.
    reserved: usize,
    landed: Option<Result<Option<(Pixels, ColorImage)>, CanvasError>>,
}

/// The drawing threads a scene drawn ahead rasterises on, and its frame shared with them.
pub(crate) struct Pool<'a> {
    pub drawers: &'a mut Drawers<DrawnSlide>,
    pub frame: Arc<Frame>,
}

/// One layer of a played scene: the items `items` of `frame`'s list rasterised at `scale`
/// into the box `target`, a task of the drawing threads.
struct LayerJob {
    frame: Arc<Frame>,
    items: Vec<Item>,
    scale: f64,
    target: PixelBox,
    /// Whether the pixels are kept beside their picture, for an element folded onto them;
    /// else only where they stand is answered with the picture.
    keep: bool,
}

/// A layer's pixels with their picture as a texture takes it, `None` when they cover nothing.
/// Pixels not kept hold no data.
type LayerPixels = Result<Option<(Pixels, ColorImage)>, CanvasError>;

/// A layer drawn: its task's id and its pixels.
struct LayerLanded {
    id: u64,
    pixels: LayerPixels,
}

impl LayerJob {
    /// The layer as the task `id` of the drawing threads, a large drawing by its target.
    fn task(self, id: u64) -> Task {
        let [left, top, right, bottom] = self.target;
        let bytes = right
            .saturating_sub(left)
            .saturating_mul(bottom.saturating_sub(top))
            .saturating_mul(4);
        Task {
            id,
            bytes,
            run: Box::new(move || -> Box<dyn Any + Send> { Box::new(self.draw()) }),
        }
    }

    /// Draws the layer.
    fn draw(&self) -> LayerPixels {
        let drawn = draw(
            &self.frame.list,
            &self.frame.faces,
            &self.items,
            self.scale,
            self.target,
        );
        // The picture is made here too, a copy of every pixel the window's thread is spared.
        drawn.map(|p| {
            p.map(|mut p| {
                let image = image_of(&p);
                if !self.keep {
                    p.data = Vec::new();
                }
                (p, image)
            })
        })
    }
}

/// The layers the drawing threads drew since the last call.
fn take_layers(drawers: &mut Drawers<DrawnSlide>) -> Vec<LayerLanded> {
    drawers
        .take_tasks()
        .into_iter()
        .map(|landed| LayerLanded {
            id: landed.id,
            pixels: landed.done.and_then(|done| {
                // Every task the played cache sends answers a layer's pixels.
                done.downcast::<LayerPixels>()
                    .map_or(Err(CanvasError::Stopped), |pixels| *pixels)
            }),
        })
        .collect()
}

/// A slide's picture at rest, as the playback reads it, with the drawing it was made from.
struct Rest {
    key: String,
    drawn: Arc<DrawnSlide>,
    frame: Arc<Frame>,
}

/// The played slides a canvas draws.
pub struct PlayedCache {
    slots: Vec<Slot>,
    /// The scenes, at their sizes, that did not fit beside what is held when drawn ahead: not
    /// tried again until an edit or a scene shown frees the budget.
    refused: Vec<(Scene, [u32; 2])>,
    rests: Vec<Rest>,
    /// The layers the drawing threads draw for scenes drawn ahead, and the id the next one
    /// takes.
    pending: Vec<Pending>,
    next_job: u64,
    /// The bytes of pixels every place may hold, [`PLAYED_BUDGET`] or more for a large show
    /// ([`PlayedCache::fit_budget`]).
    budget: usize,
    clock: u64,
    work: PlayWork,
    /// The animated GIFs of the slides played and the time on the show's clock since the slide
    /// shown started, which picks their frames; when a frame changes next, in ms from then.
    animated: Animated,
    since: u64,
    next_gif: Option<u64>,
}

impl Default for PlayedCache {
    fn default() -> Self {
        PlayedCache {
            slots: Vec::new(),
            refused: Vec::new(),
            rests: Vec::new(),
            pending: Vec::new(),
            next_job: 0,
            budget: PLAYED_BUDGET,
            clock: 0,
            work: PlayWork::default(),
            animated: Animated::new(),
            since: 0,
            next_gif: None,
        }
    }
}

impl PlayedCache {
    /// Sets how long the slide the show stands on has been shown, in ms of the show's clock:
    /// its animated GIFs draw the frame that time reaches (playback.md 「움직이는 GIF」).
    pub fn set_since(&mut self, since: u64) {
        self.since = since;
    }

    /// How long until an animated GIF of the slide played last draws its next frame, in ms
    /// from the time [`PlayedCache::set_since`] gave; `None` when none will.
    #[must_use]
    pub fn next_gif(&self) -> Option<u64> {
        self.next_gif
    }

    /// The bytes of pixels every place may hold now.
    #[must_use]
    pub fn budget(&self) -> usize {
        self.budget
    }

    /// Grows the budget for a show whose whole slide takes `layer` bytes at the size it is
    /// drawn: to [`SHOW_LAYERS`] of them, at most an eighth of the memory free when first
    /// asked, and to [`CHANGE_LAYERS`] at least. It does not shrink for a smaller place (the presenter's preview) until every
    /// slide is dropped ([`PlayedCache::invalidate`]); a scene refused before is tried again
    /// when it grows.
    pub fn fit_budget(&mut self, layer: usize) {
        let budget = budget_for(layer, budget_cap());
        if budget > self.budget {
            self.refused.clear();
            self.budget = budget;
        }
    }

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

    /// Drops what is held of the slides `changes` names, or of every slide.
    pub fn invalidate(&mut self, changes: &PartChanges) {
        self.refused.clear();
        if changes.all {
            self.slots.clear();
            self.rests.clear();
            self.pending.clear();
            self.budget = PLAYED_BUDGET;
            return;
        }
        // A slide shown otherwise than the build has it changes with the build's.
        let kept = |key: &str| !changes.contains(SLIDE, build_key(key));
        let plays = |scene: &Scene| match scene {
            Scene::Step(k) => kept(k),
            Scene::Transition(a, b) => kept(a) && kept(b),
        };
        self.pending.retain(|p| plays(&p.scene));
        self.rests.retain(|r| kept(&r.key));
        self.slots.retain(|s| plays(&s.scene));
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
            graphic_parts: drawn.rendered.graphic_parts.clone(),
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

    /// Lets go of what the place `id` drew played: it shows a slide at rest now, its
    /// picture at rest serving, and the change or the steps it drew are over.
    pub(crate) fn leave(&mut self, id: Id) {
        let before = self.slots.len();
        self.slots.retain(|s| s.prepared || s.id != id);
        // What was refused for want of room may fit now.
        if self.slots.len() != before {
            self.refused.clear();
        }
    }

    /// Whether `playing` shows the slide `key` at rest, its picture at rest serving: a step
    /// at which every shape its effects target rests, of a slide whose steps are not drawn in
    /// layers already ([`PlayedCache::played`] answers `None` for it). Draws nothing, so a slide
    /// whose effects target parts of shapes is not told to rest here: it is played to find out.
    pub(crate) fn shows_rest(
        &self,
        key: &str,
        drawn: Option<&DrawnSlide>,
        playing: &Playing<'_>,
    ) -> bool {
        let Playing::Step { timeline, at } = *playing else {
            return false;
        };
        // A slide holding a GIF is drawn played: its frames may move.
        if drawn.is_some_and(|d| holds_gif(&d.rendered.list)) {
            return false;
        }
        let layered = self
            .slots
            .iter()
            .any(|s| !s.prepared && matches!(&s.scene, Scene::Step(k) if k == key));
        !layered && at_rest(timeline, at)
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
        options: &RenderOptions<'_>,
    ) -> Result<Option<Played>, CanvasError> {
        let rest = self.rest(&into.key, into);
        let (scene, played, at_rest_frame, leaves) = match *playing {
            Playing::Step { timeline, at } => {
                // A slide at rest is its picture at rest, unless its steps are drawn in layers
                // already: those draw it at rest too, where the picture would be a raster of the
                // whole slide in the frame its last effect ends; or unless a GIF of it may move.
                let scene = Scene::Step(into.key.clone());
                let layered = self.slots.iter().any(|s| !s.prepared && s.scene == scene);
                let gifs = holds_gif(&rest.list);
                if !layered && !gifs && at_rest(timeline, at) {
                    self.next_gif = None;
                    return Ok(None);
                }
                // An element whose colours or text format the position changes is drawn again
                // with them, in the options the slide at rest was drawn in.
                let redraw = SlideRedraw {
                    deck,
                    index,
                    options: timeline.drawing(options),
                };
                let mut played = play_redrawn(&rest, timeline, at, &redraw)
                    .map_err(|e| CanvasError::from(SlideError::Playback(e)))?;
                // Where parts of shapes play, the slide rests when it is drawn as it rests.
                if !layered
                    && !gifs
                    && plays_parts(timeline)
                    && played.skipped.is_empty()
                    && played.frame.list == rest.list
                {
                    self.next_gif = None;
                    return Ok(None);
                }
                self.next_gif = match gifs {
                    true => self.animated.apply(&mut played.frame.list, self.since),
                    false => None,
                };
                (scene, played, Some(rest), None)
            }
            Playing::Transition {
                from: playing_from,
                from_timeline,
                timeline,
                t,
            } => {
                // A show that comes from no slide changes into the slide from black, which no
                // effect draws on.
                let (outgoing, from_key, from_index) = match (from, playing_from) {
                    (Some(from), Some(i)) => (self.rest(&from.key, from), from.key.clone(), i),
                    _ => (Arc::new(black(&rest)?), String::new(), index),
                };
                let outgoing_redraw = SlideRedraw {
                    deck,
                    index: from_index,
                    options: from_timeline.drawing(options),
                };
                let incoming_redraw = SlideRedraw {
                    deck,
                    index,
                    options: timeline.drawing(options),
                };
                let pictures = (
                    SlidePicture {
                        rest: &outgoing,
                        timeline: from_timeline,
                    },
                    SlidePicture {
                        rest: &rest,
                        timeline,
                    },
                );
                let played = if from_key.is_empty() {
                    transition_into(deck, index, pictures.0, pictures.1, t)
                } else {
                    transition_into_redrawn(
                        deck,
                        index,
                        pictures.0,
                        pictures.1,
                        t,
                        (&outgoing_redraw, &incoming_redraw),
                    )
                }
                .map_err(|e| CanvasError::from(SlideError::Playback(e)))?;
                // The change draws the slide it comes from as its last step leaves it.
                let leaves = (!from_key.is_empty()
                    && at_rest(from_timeline, &last_position(from_timeline)))
                .then(|| Arc::clone(&outgoing));
                let scene = Scene::Transition(from_key, into.key.clone());
                (scene, played, None, leaves)
            }
        };
        Ok(Some(Played {
            scene,
            frame: played.frame,
            skipped: played.skipped,
            rest: at_rest_frame,
            leaves,
        }))
    }

    /// Draws the slide `key` at rest from the picture the change into it ended on in the place
    /// `id`, and says whether it did: `false` when the place shows no such change at this size, or
    /// the change drew the slide otherwise than it rests (`drawn`).
    pub(crate) fn stands(
        &mut self,
        painter: &Painter,
        id: Id,
        drawn: &Arc<DrawnSlide>,
        scale: f64,
        rect: Rect,
    ) -> bool {
        let rest = self.rest(&drawn.key, drawn);
        let bounds = rest.list.bounds();
        let size = [side(bounds.width * scale), side(bounds.height * scale)];
        let clock = self.clock + 1;
        let Some(slot) = self.slots.iter_mut().find(|s| s.id == id && !s.prepared) else {
            return false;
        };
        let Some((texture, cut)) = slot.ends_on(&drawn.key, size, &rest.list.items) else {
            return false;
        };
        let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(texture.id(), placed(rect, *cut), full, Color32::WHITE);
        slot.used = clock;
        self.clock = clock;
        true
    }

    /// Whether a change into the slide `drawn`, played or drawn ahead, holds the picture the slide
    /// at rest will be drawn from once it is over ([`Self::stands`]).
    fn will_stand(&mut self, drawn: &Arc<DrawnSlide>, scale: f64) -> bool {
        let rest = self.rest(&drawn.key, drawn);
        let bounds = rest.list.bounds();
        let size = [side(bounds.width * scale), side(bounds.height * scale)];
        let ends = |s: &Slot| s.ends_on(&drawn.key, size, &rest.list.items).is_some();
        self.slots.iter().any(ends)
    }

    /// Where the picture of the slide `played` comes from is held since the change into that slide,
    /// drawn in the place `id`, or in any for a change drawn ahead, at `size`: the place, its layer
    /// and what `played` draws of the slide. `None` when no place drew that change, or the slide
    /// goes otherwise than it came.
    fn came(
        &self,
        id: Option<Id>,
        played: &Played,
        size: [u32; 2],
    ) -> Option<(usize, usize, Item)> {
        let leaves = played.leaves.as_ref()?;
        let Scene::Transition(from, _) = &played.scene else {
            return None;
        };
        let slot = self.slots.iter().position(|s| {
            let came = matches!(&s.scene, Scene::Transition(_, into) if into == from);
            let here = id.is_none_or(|id| s.id == id) && !s.prepared;
            here && s.size == size && s.halved == 0 && s.scene != played.scene && came
        })?;
        let rest = &leaves.list.items;
        let page = played.frame.list.bounds();
        let mut items = played.frame.list.items.iter();
        let goes =
            items.find_map(|item| pictured(item, page).filter(|inner| goes_whole(inner, rest)))?;
        let layers = &self.slots[slot].layers;
        let layer = layers.iter().position(|l| shows_whole(l, rest))?;
        Some((slot, layer, goes))
    }

    /// The layer of the slide `played` comes from, taken from the place `id`, which drew the
    /// change into it ([`Self::came`]).
    fn carried(&mut self, id: Id, played: &Played, size: [u32; 2]) -> Option<Layer> {
        let (slot, layer, goes) = self.came(Some(id), played, size)?;
        let mut layer = self.slots[slot].layers.swap_remove(layer);
        layer.items = vec![goes];
        layer.idle = true;
        Some(layer)
    }

    /// The layer of the slide `played`, a change drawn ahead, comes from, with the picture the
    /// place that shows the slide holds ([`Self::came`]). It is counted in both places, so the
    /// count stands when one of them lets it go.
    fn shared(&self, played: &Played, size: [u32; 2]) -> Option<Layer> {
        let (slot, layer, goes) = self.came(None, played, size)?;
        let layer = &self.slots[slot].layers[layer];
        Some(Layer {
            items: vec![goes],
            picture: layer.picture.clone(),
            pixels: None,
            bytes: layer.bytes,
            wrap: None,
            idle: true,
        })
    }

    /// Draws `played`, whose slide's effects target the elements `moving` names, in the place `id`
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
        moving: Moving<'_>,
        scale: f64,
        rect: Rect,
    ) -> Result<bool, CanvasError> {
        self.work.played += 1;
        self.clock += 1;
        let bounds = played.frame.list.bounds();
        let size = [side(bounds.width * scale), side(bounds.height * scale)];
        let carried = self.carried(id, &played, size);
        let Played {
            scene, frame, rest, ..
        } = played;
        let frame = &frame;
        if !self.slots.iter().any(|s| s.id == id && s.scene == scene) {
            self.refused.clear();
        }
        let mut at = self.slot(id, &scene, size);
        if let Some(layer) = carried {
            self.slots[at].hold(layer);
        }
        let items = &frame.list.items;
        let rest = rest.as_deref();
        // The screen stretches layers drawn smaller to where they stand.
        let drawn_at = |halved: i32| scale * det_powi(0.5, halved);
        let small = drawn_at(self.slots[at].halved);
        let (idents, fits) = self.update(ctx, at, frame, rest, moving, small, None, None, None)?;
        if !fits {
            // Past the budget the places prepared go, the ones no window draws any more, and of
            // the others the layers their last frame did not draw. A change that does not fit
            // beside what they draw then is drawn from smaller layers, so its frames still only
            // compose them: with the layers of the other window gone, that one would draw them
            // again in its next frame, and this one its own after it.
            let since = self.clock.saturating_sub(DRAWN_LATELY);
            (self.slots).retain(|s| s.id == id || (!s.prepared && s.used >= since));
            for other in self.slots.iter_mut().filter(|s| s.id != id) {
                other.layers.retain(|l| !l.idle);
            }
            // Past that too, and for the steps of a slide, the place has the budget alone.
            let (halves, tries): (i32, &[bool]) = match scene {
                Scene::Transition(..) => (HALVED_AT_MOST, &[false, true]),
                _ => (0, &[true]),
            };
            let mut fits = false;
            for alone in tries {
                if *alone {
                    self.slots.retain(|s| s.id == id);
                }
                let Some(mine) = self.slots.iter().position(|s| s.id == id) else {
                    return Ok(false);
                };
                at = mine;
                for halved in self.slots[at].halved..=halves {
                    self.slots[at].halve(halved);
                    let small = drawn_at(halved);
                    fits = self
                        .update(ctx, at, frame, rest, moving, small, None, None, None)?
                        .1;
                    if fits {
                        break;
                    }
                }
                if fits {
                    break;
                }
                self.slots[at].halve(0);
            }
            if !fits {
                // The steps of a slide are drawn as one layer then.
                self.slots[at].over = true;
                let all = one_layer(items.len());
                if !self.layers(ctx, at, frame, &idents, all, scale, size, None, None, None)? {
                    self.slots.clear();
                    return Ok(false);
                }
            }
        }
        while self.slots.iter().filter(|s| !s.prepared).count() > PLAYED_SLOTS {
            let Some(oldest) = self.oldest_but(id) else {
                break;
            };
            self.slots.remove(oldest);
        }
        let Some(slot) = self.slots.iter_mut().find(|s| s.id == id) else {
            return Ok(false);
        };
        slot.last = idents.iter().cloned().zip(items.iter().cloned()).collect();
        let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let (w, h) = (bounds.width, bounds.height);
        for layer in slot.layers.iter().filter(|l| !l.idle) {
            let Some((texture, cut)) = &layer.picture else {
                continue;
            };
            let Some(wrap) = &layer.wrap else {
                painter.image(texture.id(), placed(rect, *cut), full, Color32::WHITE);
                continue;
            };
            let mesh = wrapped_mesh(texture.id(), *cut, wrap, (w, h), scale, rect);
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
        Ok(true)
    }

    /// Brings the place at `at` up to `frame`, whose slide at rest is `rest` (`None` for a
    /// transition) and whose effects target the elements `moving` names: cuts its items into layers
    /// and rasterises the layers whose items changed, at most `budget` of them when one is
    /// given (the others left for a later frame). Answers the frame's idents and whether its
    /// layers fit in [`PLAYED_BUDGET`] (`layers`).
    #[allow(clippy::too_many_arguments)]
    fn update(
        &mut self,
        ctx: &Context,
        at: usize,
        frame: &Frame,
        rest: Option<&Frame>,
        moving: Moving<'_>,
        scale: f64,
        budget: Option<usize>,
        pixels: Option<usize>,
        pool: Option<Pool<'_>>,
    ) -> Result<(Vec<Ident>, bool), CanvasError> {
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
                let moving = moving(rest);
                // A transition moves, fades or cuts each slide it shows as one item: each is a
                // layer of its own, drawn from its picture as the wrap changes.
                if matches!(&scene, Scene::Transition(..)) {
                    slot.split.extend(idents.iter().cloned());
                }
                let mut segment = 0;
                for (item, ident) in rest.list.items.iter().zip(idents_of(&rest.list.items)) {
                    if draws_any(item, &moving) {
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
            slot.moved.extend(changed.iter().cloned());
            let mut runs = runs(&idents, &slot.split, &slot.segments);
            fold_still(&mut runs, &idents, &changed, slot);
            if runs.len() > MAX_LAYERS || slot.over {
                runs = one_layer(items.len());
            }
            runs
        };
        let fits = self.layers(
            ctx, at, frame, &idents, runs, scale, size, budget, pixels, pool,
        )?;
        Ok((idents, fits))
    }

    /// Draws ahead what `played`, whose slide's effects target the elements `moving` names, shows at
    /// `scale` device pixels a slide px: at most `budget` of its layers are rasterised in a
    /// place of its own, which the first frame that shows its scene at that size takes over.
    /// With `drawers` running threads the layers are rasterised there and `budget` of the ones
    /// landed uploaded. Answers how far the scene is drawn.
    ///
    /// # Errors
    ///
    /// [`CanvasError::Raster`] when the backend refuses a layer.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare(
        &mut self,
        ctx: &Context,
        played: Played,
        moving: Moving<'_>,
        scale: f64,
        budget: usize,
        pixels: Option<usize>,
        mut drawers: Option<&mut Drawers<DrawnSlide>>,
    ) -> Result<Prepared, CanvasError> {
        let bounds = played.frame.list.bounds();
        let size = [side(bounds.width * scale), side(bounds.height * scale)];
        let shared = self.shared(&played, size);
        let Played {
            scene, frame, rest, ..
        } = played;
        if let Some(d) = drawers.as_deref_mut() {
            for landed in take_layers(d) {
                if let Some(p) = self.pending.iter_mut().find(|p| p.id == landed.id) {
                    p.landed = Some(landed.pixels);
                }
            }
            // A layer whose threads ended before it landed is asked for again.
            self.pending.retain(|p| p.landed.is_some() || d.runs(p.id));
        }
        if self.refused.contains(&(scene.clone(), size)) {
            return Ok(Prepared::Refused);
        }
        if self
            .slots
            .iter()
            .any(|s| !s.prepared && s.scene == scene && s.size == size)
        {
            return Ok(Prepared::Ready);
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
        if let Some(layer) = shared {
            self.slots[at].hold(layer);
        }
        self.slots[at].used = self.clock;
        // The layers waited for of a scene no place holds are let go.
        let slots = &self.slots;
        self.pending
            .retain(|p| slots.iter().any(|s| s.scene == p.scene && s.size == p.size));
        let before = self.work.layers;
        let items_before = self.work.items;
        let frame = Arc::new(frame);
        let pool = drawers.map(|drawers| Pool {
            drawers,
            frame: Arc::clone(&frame),
        });
        let (idents, fits) = self.update(
            ctx,
            at,
            &frame,
            rest.as_deref(),
            moving,
            scale,
            Some(budget),
            pixels,
            pool,
        )?;
        if !fits {
            // A scene drawn ahead that does not fit beside what is held is not kept.
            let refused = self.slots.remove(at);
            if self.refused.len() >= REFUSED_KEPT {
                self.refused.remove(0);
            }
            self.refused.push((refused.scene, refused.size));
            return Ok(Prepared::Refused);
        }
        let slot = &mut self.slots[at];
        slot.last = idents
            .into_iter()
            .zip(frame.list.items.iter().cloned())
            .collect();
        let waiting = slot.waiting;
        let drawn = self.work.layers - before;
        self.work.prepared += drawn;
        self.work.prepared_items += self.work.items - items_before;
        Ok(if drawn >= budget as u64 {
            Prepared::More
        } else if waiting {
            Prepared::Waiting
        } else {
            Prepared::Ready
        })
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
            slot.moved.clear();
            slot.over = false;
            slot.halved = 0;
            slot.rastered.clear();
            slot.split.clear();
            slot.segments.clear();
        }
        slot.used = self.clock;
        at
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

    /// The layers of the place at `at` for the items `runs` cuts the frame's items into: a
    /// layer whose items are unchanged is reused, one holding the pixels of a run's first items
    /// has the others folded onto them, and any other is rasterised into the box its items
    /// reach, at most `count` of them when one is given. Each allocation is counted against
    /// [`PLAYED_BUDGET`] with every place's pixels and the raster target before it is made:
    /// answers `false`, the place left without layers, when the next one would pass it. With
    /// `pool` a layer is rasterised on the drawing threads and uploaded once it lands, the
    /// place waiting for it until then.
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
        count: Option<usize>,
        pixels: Option<usize>,
        mut pool: Option<Pool<'_>>,
    ) -> Result<bool, CanvasError> {
        let budget = self.budget;
        // Pixels are kept for a fold only where one can come: a place cut into more than half
        // the layers it may hold. A fold onto a layer without them rasterises its run once.
        let foldable = runs.len() > MAX_LAYERS / 2;
        let others: usize = self
            .slots
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != at)
            .map(|(_, s)| s.bytes())
            .sum();
        let items = &frame.list.items;
        let change =
            matches!(self.slots[at].scene, Scene::Transition(..)).then(|| frame.list.bounds());
        // What each run draws: its wrap and the items its picture holds.
        let wanted: Vec<(Range<usize>, Option<Wrap>, Vec<Item>)> = runs
            .into_iter()
            .map(|run| {
                let unwrapped = match &items[run.clone()] {
                    [item] => unwrap(item, change),
                    _ => None,
                };
                match unwrapped {
                    Some((wrap, inner)) => (run, Some(wrap), vec![inner]),
                    None => (run.clone(), None, items[run].to_vec()),
                }
            })
            .collect();
        let work = &mut self.work;
        let pending = &mut self.pending;
        let next_job = &mut self.next_job;
        let slot = &mut self.slots[at];
        slot.waiting = false;
        // The old layers no run takes are let go before anything is drawn, but for a change
        // between slides and a scene drawn ahead: what one frame does not draw another does (a
        // slide faded in from nothing at the change's start), so it is kept for the scene. A place
        // drawn as one layer keeps none: the layer of the frame before is of no other frame, and
        // beside it the next one may not fit.
        let keeps = !slot.over && (slot.prepared || matches!(slot.scene, Scene::Transition(..)));
        let mut old: Vec<Option<Layer>> = std::mem::take(&mut slot.layers)
            .into_iter()
            .filter(|l| keeps || wanted.iter().any(|(_, _, c)| l.items == *c || folds(l, c)))
            .map(Some)
            .collect();
        let mut live = others + old.iter().flatten().map(|l| l.bytes).sum::<usize>();
        // The ones this frame does not draw, in the order they were drawn last, the latest first.
        let spare: Vec<bool> = (old.iter().flatten())
            .map(|l| (wanted.iter()).all(|(_, _, c)| l.items != *c && !folds(l, c)))
            .collect();
        // Whether a change fits is known before any of its slides is drawn: with one drawn and
        // thrown away for the smaller ones its first frame would come later by as much.
        if change.is_some() && count.is_none() && pool.is_none() {
            let held = |c: &[Item]| old.iter().flatten().any(|l| l.items == c || folds(l, c));
            let mut all = others;
            for (layer, spare) in old.iter().flatten().zip(&spare) {
                all += if *spare { 0 } else { layer.bytes };
            }
            for (at, (_, wrap, content)) in wanted.iter().enumerate() {
                let same = |w: &(_, Option<Wrap>, Vec<Item>)| w.1.is_some() && w.2 == *content;
                if held(content) || (wrap.is_some() && wanted[..at].iter().any(same)) {
                    continue;
                }
                let Some(target) = reach(content, scale, size) else {
                    continue;
                };
                let kept = if foldable && wrap.is_none() { 2 } else { 1 };
                if all + box_bytes(target) * (kept + 1) > budget {
                    slot.layers = old.into_iter().flatten().collect();
                    return Ok(false);
                }
                all += box_bytes(target) * kept;
            }
        }
        let mut layers = Vec::with_capacity(wanted.len());
        let mut drawn = 0;
        for (run, wrap, content) in wanted {
            if let Some(mut layer) = old
                .iter_mut()
                .find_map(|l| l.take_if(|l| l.items == content))
            {
                if wrap.is_some() {
                    work.composed += 1;
                }
                layer.wrap = wrap;
                layer.idle = false;
                layers.push(layer);
                continue;
            }
            // The slides a change lays on many planes are drawn once for all of them.
            let same = |l: &&Layer| change.is_some() && l.wrap.is_some() && l.items == content;
            if let (Some(wrap), Some(drawn)) = (&wrap, layers.iter().find(same)) {
                work.composed += 1;
                let picture = drawn.picture.clone();
                layers.push(Layer {
                    items: content,
                    picture,
                    pixels: None,
                    bytes: 0,
                    wrap: Some(wrap.clone()),
                    idle: false,
                });
                continue;
            }
            if let Some(mut layer) = old
                .iter_mut()
                .find_map(|l| l.take_if(|l| folds(l, &content)))
            {
                let extra = &content[layer.items.len()..];
                if let (Some(target), Some(base)) = (reach(extra, scale, size), &layer.pixels) {
                    // The fold takes the element's raster target and the box holding both
                    // twice, its texture and its pixels, in place of the layer's.
                    let both = union_box(base, target);
                    let need = box_bytes(target) + 2 * box_bytes(both);
                    if live - layer.bytes + need > budget {
                        slot.layers.clear();
                        return Ok(false);
                    }
                    if let Some(top) = draw(&frame.list, &frame.faces, extra, scale, target)? {
                        let pixels = over(base, &top);
                        let bytes = 2 * pixels.bytes();
                        work.peak = work
                            .peak
                            .max(live - layer.bytes + box_bytes(target) + bytes);
                        let name = format!("played layer {} folded", layers.len());
                        layer.picture = Some(upload(ctx, &pixels, size, name));
                        live = live - layer.bytes + bytes;
                        layer.bytes = bytes;
                        layer.pixels = Some(pixels);
                    }
                }
                work.folded += extra.len() as u64;
                work.items += extra.len() as u64;
                for ident in &idents[run.start + layer.items.len()..run.end] {
                    *slot.rastered.entry(ident.clone()).or_default() += 1;
                }
                layer.items = content;
                layer.idle = false;
                layers.push(layer);
                continue;
            }
            // A raster past `pixels` is left for the frame that shows it.
            let big = |target: Option<PixelBox>| {
                pixels.is_some_and(|p| target.is_some_and(|t| box_bytes(t) / 4 > p))
            };
            // A layer drawn by the threads is uploaded once it lands, as many in a frame as
            // `count` lets; until then the place waits for it. What the threads draw and what
            // landed is counted against the budget with what the places hold.
            if let Some(pool) = pool.as_mut() {
                let keep = foldable && wrap.is_none();
                let target = reach(&content, scale, size);
                let found = pending
                    .iter()
                    .position(|p| p.scene == slot.scene && p.size == size && p.items == content);
                let landed = found.is_some_and(|at| pending[at].landed.is_some());
                match (target, found) {
                    // Nothing to draw: an empty layer, as a raster would give.
                    (None, _) => {}
                    (Some(target), Some(at)) if landed => {
                        if count.is_some_and(|c| drawn >= c) {
                            slot.waiting = true;
                            continue;
                        }
                        let Some(answer) = pending.remove(at).landed else {
                            continue;
                        };
                        let waiting: usize = pending.iter().map(|p| p.reserved).sum();
                        drawn += 1;
                        work.layers += 1;
                        work.items += content.len() as u64;
                        if wrap.is_some() {
                            work.composed += 1;
                        }
                        for ident in &idents[run] {
                            *slot.rastered.entry(ident.clone()).or_default() += 1;
                        }
                        let (picture, kept, bytes) = match answer? {
                            None => (None, None, 0),
                            Some((pixels, image)) => {
                                let bytes = image.pixels().len() * 4 * if keep { 2 } else { 1 };
                                // Past the budget the pixels landed are let go.
                                if live + waiting + bytes > budget {
                                    slot.layers.clear();
                                    return Ok(false);
                                }
                                let name = format!("played layer {}", layers.len());
                                let picture = upload_image(ctx, image, &pixels, size, name);
                                work.peak = work.peak.max(live + box_bytes(target) + bytes);
                                (Some(picture), keep.then_some(pixels), bytes)
                            }
                        };
                        live += bytes;
                        layers.push(Layer {
                            items: content,
                            picture,
                            pixels: kept,
                            bytes,
                            wrap,
                            idle: false,
                        });
                        continue;
                    }
                    (Some(_), Some(_)) => {
                        slot.waiting = true;
                        continue;
                    }
                    // A raster past `pixels` is not sent either.
                    (Some(target), None) if big(Some(target)) => continue,
                    // Past the layers waited for at once, drawn or landed, it is sent when one
                    // is uploaded; a large one when the large drawing on the threads has landed.
                    (Some(target), None)
                        if pending.len() >= TASKS_IN_FLIGHT
                            || !pool.drawers.admits(box_bytes(target)) =>
                    {
                        slot.waiting = true;
                        continue;
                    }
                    (Some(target), None) => {
                        let reserved = box_bytes(target) * if keep { 2 } else { 1 };
                        let waiting: usize = pending.iter().map(|p| p.reserved).sum();
                        if live + waiting + reserved > budget {
                            // It is sent once what is waited for is uploaded; with nothing
                            // waited for, the scene does not fit.
                            if pending.is_empty() {
                                slot.layers.clear();
                                return Ok(false);
                            }
                            slot.waiting = true;
                            continue;
                        }
                        *next_job += 1;
                        let job = LayerJob {
                            frame: Arc::clone(&pool.frame),
                            items: content.clone(),
                            scale,
                            target,
                            keep,
                        };
                        // A layer no thread takes is drawn below, in this frame.
                        if pool.drawers.send_task(ctx, job.task(*next_job)).is_ok() {
                            pending.push(Pending {
                                id: *next_job,
                                scene: slot.scene.clone(),
                                size,
                                items: content,
                                reserved,
                                landed: None,
                            });
                            slot.waiting = true;
                            continue;
                        }
                    }
                }
            }
            if count.is_some_and(|c| drawn >= c) || big(reach(&content, scale, size)) {
                continue;
            }
            drawn += 1;
            work.layers += 1;
            work.items += content.len() as u64;
            if wrap.is_some() {
                work.composed += 1;
            }
            for ident in &idents[run] {
                *slot.rastered.entry(ident.clone()).or_default() += 1;
            }
            // A layer the screen draws as it stands keeps its pixels for a fold.
            let keep = foldable && wrap.is_none();
            let (picture, pixels, bytes) = match reach(&content, scale, size) {
                None => (None, None, 0),
                Some(target) => {
                    let need = box_bytes(target) * if keep { 3 } else { 2 };
                    // What the scene drew longest ago goes first: the next frame draws what this
                    // one does, and seldom that.
                    while live + need > budget {
                        let oldest = (0..old.len())
                            .rev()
                            .find(|i| spare[*i] && old[*i].is_some());
                        let Some(gone) = oldest.and_then(|i| old[i].take()) else {
                            slot.layers.clear();
                            return Ok(false);
                        };
                        live -= gone.bytes;
                    }
                    match draw(&frame.list, &frame.faces, &content, scale, target)? {
                        None => (None, None, 0),
                        Some(pixels) => {
                            let name = format!("played layer {}", layers.len());
                            let picture = upload(ctx, &pixels, size, name);
                            let bytes = pixels.bytes() * if keep { 2 } else { 1 };
                            work.peak = work.peak.max(live + box_bytes(target) + bytes);
                            (Some(picture), keep.then_some(pixels), bytes)
                        }
                    }
                }
            };
            live += bytes;
            layers.push(Layer {
                items: content,
                picture,
                pixels,
                bytes,
                wrap,
                idle: false,
            });
        }
        if keeps {
            layers.extend(old.into_iter().flatten().map(|mut l| {
                l.idle = true;
                l
            }));
        }
        slot.layers = layers;
        Ok(true)
    }
}

/// Whether `layer` holds the pixels of `content`'s first items, so the others can be folded
/// onto them.
fn folds(layer: &Layer, content: &[Item]) -> bool {
    layer.pixels.is_some()
        && layer.wrap.is_none()
        && content.len() > layer.items.len()
        && content.starts_with(&layer.items)
}

/// Whether the picture of `layer` is a whole slide whose items at rest are `rest`: alone as one
/// group a change wraps, or its one item.
fn shows_whole(layer: &Layer, rest: &[Item]) -> bool {
    match layer.items.as_slice() {
        [Item::Group(g)] if g.key.is_none() => g.items == rest,
        items => items == rest,
    }
}

/// Whether `inner`, what a change draws a picture of, is the whole slide it comes from, whose items
/// at rest are `rest`: the same items by their keys, which a change marks with [`FROM`].
fn goes_whole(inner: &Item, rest: &[Item]) -> bool {
    let items = match inner {
        Item::Group(g) if g.key.is_none() => g.items.as_slice(),
        item => std::slice::from_ref(item),
    };
    let marked = |item: &Item| first_key(item).map(|key| format!("{FROM}{key}"));
    items.len() == rest.len()
        && items.iter().any(|i| first_key(i).is_some())
        && items
            .iter()
            .zip(rest)
            .all(|(goes, rests)| first_key(goes) == marked(rests))
}

/// The part `cut` of the unit rectangle on the screen rectangle `rect` of a slide.
fn placed(rect: Rect, cut: Rect) -> Rect {
    Rect::from_min_max(
        rect.lerp_inside(cut.min.to_vec2()),
        rect.lerp_inside(cut.max.to_vec2()),
    )
}

/// The box holding `pixels` and `target`.
fn union_box(pixels: &Pixels, target: PixelBox) -> PixelBox {
    [
        pixels.at[0].min(target[0]),
        pixels.at[1].min(target[1]),
        (pixels.at[0] + pixels.size[0]).max(target[2]),
        (pixels.at[1] + pixels.size[1]).max(target[3]),
    ]
}

/// Past [`MAX_LAYERS`], folds into the layer below it each element drawn alone that did not
/// change this frame (`changed`), the ones that moved in the scene first, while the layer below
/// is a run of elements drawn together: the element joins that run, now and in the frames after,
/// until it changes again.
fn fold_still(
    runs: &mut Vec<Range<usize>>,
    idents: &[Ident],
    changed: &BTreeSet<Ident>,
    slot: &mut Slot,
) {
    for moved_first in [true, false] {
        let mut r = 1;
        while runs.len() > MAX_LAYERS && r < runs.len() {
            let ident = &idents[runs[r].start];
            let below = runs[r - 1].clone();
            let still = runs[r].len() == 1
                && slot.split.contains(ident)
                && !changed.contains(ident)
                && (!moved_first || slot.moved.contains(ident));
            let together = idents[below.clone()]
                .iter()
                .all(|i| !changed.contains(i) && !slot.split.contains(i));
            let segment = slot.segments.get(&idents[below.start]).copied();
            if let (true, true, Some(segment)) = (still, together, segment) {
                slot.split.remove(ident);
                slot.segments.insert(ident.clone(), segment);
                runs[r - 1].end = runs[r].end;
                runs.remove(r);
                continue;
            }
            r += 1;
        }
    }
}

/// A picture of `like`'s size filled black: what a show coming from no slide changes from.
fn black(like: &Frame) -> Result<Frame, CanvasError> {
    let bounds = like.list.bounds();
    let refused = |e| CanvasError::from(SlideError::Playback(PlaybackError::Draw(e)));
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
        graphic_parts: Vec::new(),
    })
}

/// Whether an effect of the slide targets a part of a shape: paragraphs, words or letters of its
/// text, or a part of a chart. Where such a part stands only the slide's drawing tells, so
/// `SlideTimeline::state` leaves it out.
fn plays_parts(timeline: &SlideTimeline) -> bool {
    timeline.draws_text_ranges() || timeline.draws_graphic_parts()
}

/// Whether every shape `timeline`'s effects target draws at `at` as it rests, and every recorded
/// stroke is drawn whole. `false` for a slide that plays parts of shapes, which its frame played
/// tells ([`PlayedCache::played`]).
fn at_rest(timeline: &SlideTimeline, at: &At) -> bool {
    let targets = timeline.targets();
    !plays_parts(timeline)
        && timeline.strokes_whole(at)
        && timeline
            .state(at)
            .shapes
            .iter()
            .all(|(spid, state)| targets.get(spid).is_some_and(|t| state.is_rest(&t.rest)))
}

/// Whether `list` draws a GIF picture, which may be animated.
fn holds_gif(list: &DisplayList) -> bool {
    list.images().iter().any(|i| i.format == ImageFormat::Gif)
}

/// The keys of the groups that draw the shapes `timeline`'s effects target, whole or a part of
/// them in `rest`, the slide at rest, and the recorded strokes it draws along their times.
fn moving_keys(timeline: &SlideTimeline, rest: &Frame) -> BTreeSet<String> {
    let targets = timeline.targets();
    let mut keys: BTreeSet<String> = timeline.recorded_keys().map(str::to_owned).collect();
    for id in timeline.state_in(rest, &At::step(0, 0)).shapes.keys() {
        // A part of a shape is targeted under its shape's id and what names the part.
        let shape = id.split('#').next().unwrap_or(id);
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

/// A length in device pixels as the raster backend rounds it: to the nearest, at least one.
fn side(v: f64) -> u32 {
    let px = v.round().max(1.0);
    if px >= f64::from(u32::MAX) {
        u32::MAX
    } else {
        px as u32
    }
}

/// The points of a change between slides, as fractions of its time, whose frames draw it
/// ahead ([`Canvas::prepare`]): its start, its middle and its end, between which a transition
/// shows each slide it draws.
const TRANSITION_SAMPLES: [(u32, u32); 3] = [(0, 1), (1, 2), (1, 1)];

/// The bytes of a whole slide of `size` slide px drawn at `scale` device pixels a slide px.
fn slide_bytes(size: (f64, f64), scale: f64) -> usize {
    // Rounded up, as the raster's target is.
    let side = |v: f64| (v * scale).ceil().max(0.0) as usize;
    side(size.0).saturating_mul(side(size.1)).saturating_mul(4)
}

/// A show's slide at a playback position, or the change into it, as the canvas draws it
/// ([`Canvas::scene`]): drawn in layers, each rasterised again only when what it draws
/// changed. The elements a position could not draw are kept for the caller
/// ([`PlayedScene::skipped`]).
pub struct PlayedScene<'a> {
    playing: Cell<Playing<'a>>,
    /// The show's played slides, drawn and kept through this scene.
    played: RefCell<&'a mut PlayedCache>,
    skipped: RefCell<Vec<Skipped>>,
}

impl<'a> PlayedScene<'a> {
    /// `playing` drawn through the show's played slides `played`
    /// (`CanvasState::played_mut`).
    #[must_use]
    pub fn new(playing: Playing<'a>, played: &'a mut PlayedCache) -> Self {
        PlayedScene {
            playing: Cell::new(playing),
            played: RefCell::new(played),
            skipped: RefCell::new(Vec::new()),
        }
    }

    /// The elements the position drawn last could not draw and left out, the rest of the
    /// slide drawn ([`typeslides_playback::Skipped`]); empty for a slide at rest.
    #[must_use]
    pub fn skipped(&self) -> Vec<Skipped> {
        self.skipped.take()
    }

    /// The drawing of the slide `from` that a change to `canvas`'s slide fades out, or `None`
    /// when it comes from black (no slide) or that slide cannot be drawn. The failure of the
    /// slide it comes from is shown in that slide's own place and is not this slide's: the
    /// change starts from black, as a show that comes from no slide does, and this slide shows
    /// no error.
    fn outgoing(
        canvas: &Canvas<'_, SlideDrawer<'_>, SlideCache>,
        state: &mut PageState<SlideCache>,
        from: Option<usize>,
        options: &RenderOptions<'_>,
    ) -> Option<Arc<DrawnSlide>> {
        from.and_then(|from| {
            state
                .cache_mut()
                .drawn(canvas.pages().deck(), from, options)
                .ok()
        })
    }
}

impl<'d> CanvasScene<SlideDrawer<'d>, SlideCache> for PlayedScene<'_> {
    fn drawn_for(&self) -> DrawnFor {
        DrawnFor {
            edit: false,
            ranges: self.playing.get().text_ranges(),
            units: self.playing.get().text_units(),
            parts: self.playing.get().graphic_parts(),
        }
    }

    fn is_change(&self) -> bool {
        matches!(self.playing.get(), Playing::Transition { .. })
    }

    fn rests(&self, key: &str, kept: Option<&DrawnSlide>) -> bool {
        self.played
            .borrow()
            .shows_rest(key, kept, &self.playing.get())
    }

    fn leave(&self, id: Id) {
        self.played.borrow_mut().leave(id);
    }

    fn paint(
        &self,
        canvas: &Canvas<'_, SlideDrawer<'_>, SlideCache>,
        ui: &Ui,
        painter: &Painter,
        id: Id,
        state: &mut PageState<SlideCache>,
        drawn: &Arc<DrawnSlide>,
        asked: DrawnFor,
        t: &PageTransform,
        scale: f64,
    ) -> Result<bool, CanvasError> {
        let options = &canvas.pages().options(asked);
        // The screen takes no texture with a side past its limit.
        let (w, h) = drawn.size();
        let side = ui.ctx().input(|i| i.max_texture_side) as f64;
        let scale = scale.min(side / w.max(h).max(1.0));
        let mut cache = self.played.borrow_mut();
        cache.fit_budget(slide_bytes((w, h), scale));
        let from = match self.playing.get() {
            Playing::Transition { from, .. } => Self::outgoing(canvas, state, from, options),
            Playing::Step { .. } => None,
        };
        let Some(mut played) = cache.played(
            canvas.pages().deck(),
            canvas.index(),
            drawn,
            from.as_ref(),
            &self.playing.get(),
            options,
        )?
        else {
            self.skipped.replace(Vec::new());
            // Without drawing threads the picture at rest would be a raster of the whole slide in
            // the frame after the change into it, whose picture shows the same.
            let page = t.page_rect(drawn.size().into());
            let threads = state.cache().source().is_some();
            return Ok(!threads && cache.stands(painter, id, drawn, scale, page));
        };
        self.skipped.replace(std::mem::take(&mut played.skipped));
        let playing = self.playing.get();
        cache.paint(
            ui.ctx(),
            painter,
            id,
            played,
            &|rest| playing.moving(rest),
            scale,
            t.page_rect(drawn.size().into()),
        )
    }

    fn prepare(
        &self,
        canvas: &Canvas<'_, SlideDrawer<'_>, SlideCache>,
        ctx: &Context,
        rect: Rect,
        state: &mut PageState<SlideCache>,
        ahead: AheadLimits,
    ) -> Result<Prepared, CanvasError> {
        let Playing::Transition {
            from,
            from_timeline,
            timeline,
            t,
        } = self.playing.get()
        else {
            return canvas.prepare_frame(ctx, rect, state, ahead);
        };
        let deck = canvas.pages().deck();
        let change = deck
            .slides
            .get(canvas.index())
            .and_then(|s| Transition::into_slide(deck, s));
        let times: Vec<u32> = match change {
            Some(c) if !matches!(c.kind, TransitionKind::Morph(_)) => {
                let last = c.duration.saturating_sub(1);
                TRANSITION_SAMPLES
                    .iter()
                    .map(|(n, d)| last * n / d)
                    .collect()
            }
            _ => vec![t],
        };
        let shown = self.playing.get();
        let mut answer = Ok(Prepared::Ready);
        for at in times {
            self.playing.set(Playing::Transition {
                from,
                from_timeline,
                timeline,
                t: at,
            });
            match canvas.sampled(self).prepare_frame(ctx, rect, state, ahead) {
                Ok(Prepared::More) => answer = Ok(Prepared::More),
                Ok(Prepared::Refused) => answer = Ok(Prepared::Refused),
                Ok(Prepared::Waiting) => {
                    answer = Ok(Prepared::Waiting);
                    continue;
                }
                Ok(Prepared::Ready) => continue,
                Err(e) => answer = Err(e),
            }
            break;
        }
        self.playing.set(shown);
        answer
    }

    fn prepare_played(
        &self,
        canvas: &Canvas<'_, SlideDrawer<'_>, SlideCache>,
        ctx: &Context,
        state: &mut PageState<SlideCache>,
        drawn: &Arc<DrawnSlide>,
        asked: DrawnFor,
        scale: f64,
        ahead: AheadLimits,
    ) -> Result<Option<Prepared>, CanvasError> {
        let options = &canvas.pages().options(asked);
        let size = drawn.size();
        let (w, h) = size;
        let side = ctx.input(|i| i.max_texture_side) as f64;
        let played_scale = scale.min(side / w.max(h).max(1.0));
        let mut cache = self.played.borrow_mut();
        cache.fit_budget(slide_bytes(size, played_scale));
        let from = match self.playing.get() {
            Playing::Transition {
                from: Some(from), ..
            } if !(ahead.lay_out || state.cache().holds(canvas.pages().deck(), from, options)) => {
                return Ok(Some(Prepared::Ready));
            }
            Playing::Transition { from, .. } => Self::outgoing(canvas, state, from, options),
            Playing::Step { .. } => None,
        };
        let Some(played) = cache.played(
            canvas.pages().deck(),
            canvas.index(),
            drawn,
            from.as_ref(),
            &self.playing.get(),
            options,
        )?
        else {
            // Without drawing threads the change into the slide, drawn ahead before it, draws the
            // slide at rest too: no picture of its own is drawn beside the change's.
            let threads = state.cache().source().is_some();
            let held = !threads && cache.will_stand(drawn, played_scale);
            return Ok(held.then_some(Prepared::Ready));
        };
        let playing = self.playing.get();
        // Where drawing threads run, the layers are rasterised there.
        let threads = state.cache().source().is_some();
        let drawers = threads.then(|| state.cache_mut().drawers());
        cache
            .prepare(
                ctx,
                played,
                &|rest| playing.moving(rest),
                played_scale,
                ahead.layers,
                ahead.pixels,
                drawers,
            )
            .map(Some)
    }
}

#[cfg(test)]
mod tests {
    use egui::{FullOutput, RawInput, TextureId};
    use typecore_draw::{Group, Opacity, Rect as PageRect};
    use typeslides_model::schema::{p, p15};
    use typeslides_playback::transition;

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
            Path::rect(PageRect::new(0.0, 0.0, w, h)).unwrap(),
            Fill {
                paint: Paint::Solid(ResolvedColor::opaque(Rgb::new(rgb.0, rgb.1, rgb.2))),
                rule: FillRule::NonZero,
            },
        )));
        Frame {
            list,
            faces: Vec::new(),
            text_ranges: Vec::new(),
            graphic_parts: Vec::new(),
        }
    }

    /// A change between two slides of `side` by `side * 9 / 16` px, each a layer of its own.
    fn change(w: f64, h: f64, from: &str, into: &str) -> Played {
        let mut frame = filled(w, h, (0, 0, 255));
        frame
            .list
            .items
            .append(&mut filled(w, h, (255, 0, 0)).list.items);
        Played {
            scene: Scene::Transition(from.to_owned(), into.to_owned()),
            frame,
            skipped: Vec::new(),
            rest: None,
            leaves: None,
        }
    }

    #[test]
    fn a_change_drawn_ahead_fits_beside_the_one_held_at_a_retina_screens_size() {
        // A 4K Retina show: each slide a layer of 4096 by 2304 pixels, 36 MB.
        let (w, h) = (4096.0, 2304.0);
        let layer = 4096 * 2304 * 4;
        let ctx = Context::default();
        // A screen whose textures take a whole slide, as a GPU's do.
        let input = RawInput {
            max_texture_side: Some(16384),
            ..RawInput::default()
        };
        let mut out = ctx.run_ui(input, |_| {});
        out.textures_delta.clear();
        let ahead = |cache: &mut PlayedCache, from, into| {
            cache
                .prepare(
                    &ctx,
                    change(w, h, from, into),
                    &|_| BTreeSet::new(),
                    1.0,
                    usize::MAX,
                    None,
                    None,
                )
                .unwrap()
        };
        let mut fixed = PlayedCache::default();
        assert_eq!(ahead(&mut fixed, "a", "b"), Prepared::Ready);
        assert_eq!(
            ahead(&mut fixed, "b", "c"),
            Prepared::Refused,
            "past the fixed budget beside the change held"
        );
        let mut sized = PlayedCache::default();
        sized.fit_budget(layer);
        assert!(sized.budget() >= 4 * layer, "{}", sized.budget());
        assert_eq!(ahead(&mut sized, "a", "b"), Prepared::Ready);
        assert_eq!(
            ahead(&mut sized, "b", "c"),
            Prepared::Ready,
            "the next change fits beside the one held"
        );
        assert!(sized.held().2 <= sized.budget());
    }

    /// The change from the slide `from` into the slide `into`, each of one colour, `k` of the way
    /// through its fade.
    fn fade(w: f64, h: f64, from: u8, into: u8, k: f64) -> Played {
        let mut frame = filled(w, h, (from, 0, 0));
        let mut faded = Group::new(filled(w, h, (into, 0, 0)).list.items);
        faded.opacity = Opacity::new(k).unwrap();
        frame.list.items.push(Item::Group(faded));
        Played {
            scene: Scene::Transition(from.to_string(), into.to_string()),
            frame,
            skipped: Vec::new(),
            rest: None,
            leaves: None,
        }
    }

    /// The pictures a frame painted.
    #[allow(
        clippy::disallowed_types,
        reason = "counts the pictures a frame painted; it draws nothing"
    )]
    fn painted(out: &FullOutput) -> usize {
        let holds = |s: &Shape| match s {
            Shape::Rect(r) => r.brush.is_some(),
            Shape::Mesh(m) => m.texture_id != TextureId::default(),
            _ => false,
        };
        out.shapes.iter().filter(|s| holds(&s.shape)).count()
    }

    /// Two changes, one after the other, on a slide of `w` by `h` px in the audience's window and
    /// at `own` of its size in the app's, under `budget` bytes. Answers what each frame painted in
    /// each window and how many layers were rasterised.
    fn two_changes(budget: usize, own: Option<f64>) -> (Vec<usize>, u64) {
        const FRAMES: u8 = 12;
        let (w, h) = (640.0, 360.0);
        let ctx = Context::default();
        let mut cache = PlayedCache {
            budget,
            ..PlayedCache::default()
        };
        let mut frames = Vec::new();
        for slide in 0..2 {
            for frame in 1..=FRAMES {
                let k = f64::from(frame) / f64::from(FRAMES + 1);
                for (window, scale) in [("audience", Some(1.0)), ("own", own)] {
                    let Some(scale) = scale else { continue };
                    let mut out = ctx.run_ui(RawInput::default(), |ui| {
                        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(640.0, 360.0));
                        let change = fade(w, h, slide, slide + 1, k);
                        let none = |_: &Frame| BTreeSet::new();
                        let (ctx, painter) = (ui.ctx().clone(), ui.painter().clone());
                        let id = Id::unique(window);
                        let drew = cache
                            .paint(&ctx, &painter, id, change, &none, scale, rect)
                            .unwrap();
                        assert!(drew, "{window}, slide {slide}, {k} of the way");
                    });
                    frames.push(painted(&out));
                    out.textures_delta.clear();
                    assert!(cache.held().2 <= budget);
                }
            }
        }
        (frames, cache.work().layers)
    }

    #[test]
    fn a_change_draws_each_of_its_slides_once_however_little_memory_is_free() {
        let layer = 640 * 360 * 4;
        assert_eq!(budget_for(layer, usize::MAX), SHOW_LAYERS * layer);
        let cap = 11 * layer / 2;
        assert_eq!(budget_for(layer, cap), cap);
        let least = budget_for(layer, 0);
        // Both slides of both changes, in one window and in two.
        for (own, windows) in [(None, 1), (Some(0.675), 2), (Some(1.0), 2)] {
            let (frames, layers) = two_changes(least, own);
            assert!(frames.iter().all(|n| *n == 2), "{own:?}: {frames:?}");
            assert_eq!(layers, 2 * 2 * windows, "{own:?}");
        }
    }

    /// Every kind of change a slide may state, but `p:random`, which is one of the others, and the
    /// morph, whose layers are the elements of its slides.
    fn kinds() -> Vec<TransitionKind> {
        use p::SlideTransitionChoiceChoice as C;
        // A kind the schema gains does not compile until it stands here.
        let listed = |c: &C| match c {
            C::Random(_) | C::Morph(_) => false,
            C::Blinds(_) | C::Checker(_) | C::Circle(_) | C::Dissolve(_) | C::Comb(_) => true,
            C::Cover(_) | C::Cut(_) | C::Diamond(_) | C::Fade(_) | C::Newsflash(_) => true,
            C::Plus(_) | C::Pull(_) | C::Push(_) | C::RandomBar(_) | C::Split(_) => true,
            C::Strips(_) | C::Wedge(_) | C::Wheel(_) | C::Wipe(_) | C::Zoom(_) => true,
            C::Flash(_) | C::Vortex(_) | C::Switch(_) | C::Flip(_) | C::Ripple(_) => true,
            C::Glitter(_) | C::Honeycomb(_) | C::Prism(_) | C::Doors(_) | C::Window(_) => true,
            C::Shred(_) | C::Ferris(_) | C::Flythrough(_) | C::Warp(_) | C::Gallery(_) => true,
            C::Conveyor(_) | C::Pan(_) | C::Reveal(_) | C::WheelReverse(_) => true,
            C::PrstTrans(_) => true,
        };
        let mut all = vec![
            C::Blinds(Box::default()),
            C::Checker(Box::default()),
            C::Circle(Box::default()),
            C::Dissolve(Box::default()),
            C::Comb(Box::default()),
            C::Cover(Box::default()),
            C::Cut(Box::default()),
            C::Diamond(Box::default()),
            C::Fade(Box::default()),
            C::Newsflash(Box::default()),
            C::Plus(Box::default()),
            C::Pull(Box::default()),
            C::Push(Box::default()),
            C::RandomBar(Box::default()),
            C::Split(Box::default()),
            C::Strips(Box::default()),
            C::Wedge(Box::default()),
            C::Wheel(Box::default()),
            C::Wipe(Box::default()),
            C::Zoom(Box::default()),
            C::Flash(Box::default()),
            C::Vortex(Box::default()),
            C::Switch(Box::default()),
            C::Flip(Box::default()),
            C::Ripple(Box::default()),
            C::Glitter(Box::default()),
            C::Honeycomb(Box::default()),
            C::Prism(Box::default()),
            C::Doors(Box::default()),
            C::Window(Box::default()),
            C::Shred(Box::default()),
            C::Ferris(Box::default()),
            C::Flythrough(Box::default()),
            C::Warp(Box::default()),
            C::Gallery(Box::default()),
            C::Conveyor(Box::default()),
            C::Pan(Box::default()),
            C::Reveal(Box::default()),
            C::WheelReverse(Box::default()),
        ];
        for name in [
            "fallOver",
            "drape",
            "peelOff",
            "pageCurlDouble",
            "pageCurlSingle",
            "airplane",
            "curtains",
            "prestige",
            "wind",
            "crush",
            "fracture",
            "origami",
        ] {
            all.push(C::PrstTrans(Box::new(p15::PresetTransition {
                prst: Some(name.to_owned()),
                ..p15::PresetTransition::default()
            })));
        }
        assert!(all.iter().all(listed));
        all.into_iter()
            .map(|choice| {
                let stated = p::SlideTransition {
                    choice: Some(choice),
                    ..p::SlideTransition::default()
                };
                Transition::of(Some(&stated), "a").unwrap().kind
            })
            .collect()
    }

    /// The change `kind` in the audience's window and, at `own` of its size, in the app's, under
    /// `budget` bytes: how many pictures each frame painted and how many layers it rasterised.
    fn played_whole(kind: TransitionKind, budget: usize, own: Option<f64>) -> Vec<(usize, u64)> {
        let (w, h) = (320.0, 180.0);
        let (from, into) = (filled(w, h, (0, 0, 255)), filled(w, h, (255, 0, 0)));
        let change = Transition {
            kind,
            duration: 1000,
            random: false,
        };
        let ctx = Context::default();
        let mut cache = PlayedCache {
            budget,
            ..PlayedCache::default()
        };
        let mut frames = Vec::new();
        let windows = [("audience", Some(1.0)), ("own", own)];
        let windows = windows.iter().filter_map(|(id, s)| s.map(|s| (*id, s)));
        for (t, (window, scale)) in (0..1000)
            .step_by(60)
            .flat_map(|t| windows.clone().map(move |w| (t, w)))
        {
            let before = cache.work().layers;
            let mut out = ctx.run_ui(RawInput::default(), |ui| {
                let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(320.0, 180.0));
                let played = Played {
                    scene: Scene::Transition("a".to_owned(), "b".to_owned()),
                    frame: transition(&from, &into, &change, t).unwrap().frame,
                    skipped: Vec::new(),
                    rest: None,
                    leaves: None,
                };
                let none = |_: &Frame| BTreeSet::new();
                let (ctx, painter) = (ui.ctx().clone(), ui.painter().clone());
                let id = Id::unique(window);
                let drew = cache.paint(&ctx, &painter, id, played, &none, scale, rect);
                assert!(drew.unwrap(), "{kind:?} at {t} ms");
            });
            frames.push((painted(&out), cache.work().layers - before));
            out.textures_delta.clear();
            assert!(cache.held().2 <= budget, "{kind:?} at {t} ms");
        }
        frames
    }

    /// However little memory is free, every kind of change paints in each frame what it paints
    /// with room for all it draws, and draws no layer more than twice for it, where one drawn anew
    /// in every frame would be drawn as often as there are frames: in one window, beside the
    /// presenter view's slide, and in two windows of one size.
    #[test]
    fn no_kind_of_change_has_an_empty_frame_however_little_memory_is_free() {
        let least = budget_for(320 * 180 * 4, 0);
        let mut wrong = Vec::new();
        for (kind, own) in kinds()
            .into_iter()
            .flat_map(|kind| [None, Some(0.4), Some(1.0)].map(|own| (kind, own)))
        {
            let all = played_whole(kind, usize::MAX / 2, own);
            let few = played_whole(kind, least, own);
            let pictures = few.iter().map(|f| f.0).eq(all.iter().map(|f| f.0));
            let drawn = [&few, &all].map(|frames| frames.iter().map(|f| f.1).sum::<u64>());
            if !pictures || drawn[0] > 2 * drawn[1] {
                wrong.push(format!("{kind:?}, {own:?}: {few:?} for {all:?}"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// A change of more whole layers than the budget holds, as a morph of large pictures, is
    /// composed from smaller ones: each drawn once at the size that fits, and none in the frames
    /// after it.
    #[test]
    fn a_change_too_large_for_the_budget_is_composed_from_smaller_pictures() {
        const PICTURES: usize = 12;
        let (w, h) = (320.0, 180.0);
        let whole = 320 * 180 * 4;
        let mut cache = PlayedCache {
            budget: budget_for(whole, 0),
            ..PlayedCache::default()
        };
        let ctx = Context::default();
        let mut first = None;
        for frame in 1..=10 {
            let mut out = ctx.run_ui(RawInput::default(), |ui| {
                let mut change = filled(w, h, (0, 0, 0));
                change.list.items.clear();
                for n in 0..PICTURES {
                    let mut faded = Group::new(filled(w, h, (n as u8, 0, 0)).list.items);
                    faded.opacity = Opacity::new(f64::from(frame) / 11.0).unwrap();
                    change.list.items.push(Item::Group(faded));
                }
                let played = Played {
                    scene: Scene::Transition("a".to_owned(), "b".to_owned()),
                    frame: change,
                    skipped: Vec::new(),
                    rest: None,
                    leaves: None,
                };
                let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(320.0, 180.0));
                let none = |_: &Frame| BTreeSet::new();
                let (ctx, painter) = (ui.ctx().clone(), ui.painter().clone());
                let id = Id::unique("show");
                assert!(
                    cache
                        .paint(&ctx, &painter, id, played, &none, 1.0, rect)
                        .unwrap()
                );
            });
            assert_eq!(painted(&out), PICTURES, "frame {frame}");
            out.textures_delta.clear();
            let layers = *first.get_or_insert(cache.work().layers);
            assert_eq!(cache.work().layers, layers, "drawn again in frame {frame}");
            assert!(cache.held().2 <= cache.budget());
        }
        // The slide after it is drawn at its own size, not from a smaller picture.
        assert_eq!(cache.slots[0].halved, 1);
        let rest = filled(w, h, (11, 0, 0)).list.items;
        assert!(cache.slots[0].ends_on("b", [320, 180], &rest).is_none());
    }

    #[test]
    fn scenes_refused_one_after_another_are_remembered_within_the_bound() {
        let (w, h) = (4096.0, 2304.0);
        let ctx = Context::default();
        let input = RawInput {
            max_texture_side: Some(16384),
            ..RawInput::default()
        };
        let mut out = ctx.run_ui(input, |_| {});
        out.textures_delta.clear();
        let mut cache = PlayedCache::default();
        let ask = |cache: &mut PlayedCache, from: &str, into: &str| {
            cache
                .prepare(
                    &ctx,
                    change(w, h, from, into),
                    &|_| BTreeSet::new(),
                    1.0,
                    usize::MAX,
                    None,
                    None,
                )
                .unwrap()
        };
        assert_eq!(ask(&mut cache, "a", "b"), Prepared::Ready);
        // A show that goes on for K scenes, each too big beside the one held.
        for n in 0..(4 * REFUSED_KEPT) {
            let answer = ask(&mut cache, "b", &format!("c{n}"));
            assert_eq!(answer, Prepared::Refused);
            assert!(
                cache.refused.len() <= REFUSED_KEPT,
                "{}",
                cache.refused.len()
            );
        }
        assert_eq!(cache.refused.len(), REFUSED_KEPT);
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn layers_waited_for_on_the_threads_stay_within_the_budget() {
        // Forty layers of 2000 by 2000 pixels, 16 MB each: far past the budget together.
        let side = 2000.0;
        let mut frame = filled(side, side, (0, 0, 0));
        for n in 0..40u8 {
            let mut one = filled(side, side, (n, 0, 0));
            frame.list.items.append(&mut one.list.items);
        }
        let ctx = Context::default();
        let mut drawers = Drawers::default();
        let mut cache = PlayedCache::default();
        let scene = Scene::Transition("a".to_owned(), "b".to_owned());
        let mut answer = Prepared::Waiting;
        for _ in 0..2000 {
            let played = Played {
                scene: scene.clone(),
                skipped: Vec::new(),
                frame: Frame {
                    list: frame.list.clone(),
                    faces: Vec::new(),
                    text_ranges: Vec::new(),
                    graphic_parts: Vec::new(),
                },
                rest: None,
                leaves: None,
            };
            answer = cache
                .prepare(
                    &ctx,
                    played,
                    &|_| BTreeSet::new(),
                    1.0,
                    usize::MAX,
                    None,
                    Some(&mut drawers),
                )
                .unwrap();
            let waiting: usize = cache.pending.iter().map(|p| p.reserved).sum();
            let held = cache.held().2;
            assert!(
                held + waiting <= PLAYED_BUDGET,
                "{held} bytes held and {waiting} waited for"
            );
            assert!(cache.pending.len() <= TASKS_IN_FLIGHT);
            if answer != Prepared::Waiting {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(
            answer,
            Prepared::Refused,
            "the scene refused, drawn in its frames"
        );
        assert!(cache.pending.is_empty(), "nothing waited for once refused");
    }
}
