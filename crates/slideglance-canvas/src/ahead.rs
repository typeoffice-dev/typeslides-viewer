//! Slides drawn off the UI thread: the pictures a screen asks for and the ones it will scroll
//! to next, drawn by [`DRAWERS`] threads from a build's deck shared with them
//! ([`DrawSource`]), while the screen shows what it has in their place. A target without
//! threads (wasm32) draws one asked picture in a frame the host says is still.
//!
//! Bound: at most [`DRAWERS`] slides in flight, each answered once with its pictures, and the
//! requests a frame asks for, dropped when the frame ends. A thread drawing when its source is
//! replaced keeps that source (the build's deck and faces, shared) until the picture it draws
//! is done; a thread ends after the job it draws when the cache is dropped.
//!
//! The same threads draw the layers of a show's played scene drawn ahead ([`LayerJob`]): one
//! run of a scene's display list into its box of pixels, answered once. At most
//! [`LAYERS_IN_FLIGHT`] are in flight; their answers wait in the queue until the played cache
//! takes them.

#[cfg(not(target_arch = "wasm32"))]
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{self, Receiver, Sender};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Condvar, Mutex};
#[cfg(not(target_arch = "wasm32"))]
use std::thread::JoinHandle;

#[cfg(not(target_arch = "wasm32"))]
use egui::ViewportId;
use egui::{ColorImage, Context};
use slideglance_draw::Item;
use slideglance_model::deck::Deck;
use slideglance_playback::Frame;
use slideglance_raster::ImageCache;
use slideglance_render::RenderOptions;

use crate::drawn::{DrawnSlide, draw_slide};
use crate::fonts::DeckFonts;
use crate::layer_pixels::{PixelBox, Pixels};
#[cfg(not(target_arch = "wasm32"))]
use crate::layer_pixels::{draw, image_of};
use typecore_canvas::error::CanvasError;

/// How many threads draw ahead, and so how many pictures are in flight at most: one for a
/// large slide that takes long and three for the list's small ones beside it. The raster
/// backend draws a large slide and its filters on threads of its own, so the large one does
/// not hold the list back.
pub const DRAWERS: usize = 4;

/// The most bytes of decoded pictures the drawing threads keep between rasters: beside
/// [`DRAWERS`] slides in flight and the screen's picture budget, modest on a 16 GB machine.
pub const IMAGE_BUDGET: usize = 256 << 20;

/// The most layers of played scenes the threads draw at once: a scene drawn ahead asks for
/// the layers it lacks together, the change between two slides two of them.
pub const LAYERS_IN_FLIGHT: usize = 16;

/// A drawing whose target takes at least this many bytes is a large one: a slide at a show's
/// size, not a preview of the list. The raster backend's filters work on planes of four 32-bit
/// floats a pixel (16 bytes against the target's 4), so a large drawing with a shadow or a glow
/// holds several hundred MB while it runs.
#[cfg(not(target_arch = "wasm32"))]
const LARGE_DRAW_BYTES: usize = 16 << 20;

/// How many large drawings run at once in the whole app, however many threads draw: four of
/// them at a show's size held more than a gigabyte of filter planes together.
#[cfg(not(target_arch = "wasm32"))]
const LARGE_DRAWS_AT_ONCE: usize = 1;

/// The drawings of the large ones running now, and the threads waiting for a place among them.
#[cfg(not(target_arch = "wasm32"))]
struct Gate {
    running: Mutex<usize>,
    freed: Condvar,
}

#[cfg(not(target_arch = "wasm32"))]
static LARGE_DRAWS: Gate = Gate {
    running: Mutex::new(0),
    freed: Condvar::new(),
};

/// A place among the large drawings, held while one runs.
#[cfg(not(target_arch = "wasm32"))]
struct Place(Option<&'static Gate>);

#[cfg(not(target_arch = "wasm32"))]
impl Place {
    /// Waits for a place when a drawing of `bytes` is a large one; a small drawing takes none.
    fn take(bytes: usize) -> Self {
        if bytes < LARGE_DRAW_BYTES {
            return Self(None);
        }
        let gate = &LARGE_DRAWS;
        // A poisoned count is one a panicking thread left, whose place its drop gave back.
        let mut running = gate
            .running
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        while *running >= LARGE_DRAWS_AT_ONCE {
            running = gate
                .freed
                .wait(running)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        *running += 1;
        Self(Some(gate))
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for Place {
    fn drop(&mut self) {
        if let Some(gate) = self.0 {
            let mut running = gate
                .running
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *running -= 1;
            gate.freed.notify_one();
        }
    }
}

/// What the drawing threads draw from: one build's deck and the faces its words are drawn
/// in, both shared with the screen that shows the build, so making one copies nothing.
#[derive(Clone)]
pub struct DrawSource {
    deck: Arc<Deck>,
    #[cfg_attr(
        target_arch = "wasm32",
        expect(
            dead_code,
            reason = "only drawing threads read the faces, and wasm32 has none"
        )
    )]
    fonts: DeckFonts,
}

impl DrawSource {
    /// The deck `deck` of a build drawn in `fonts`.
    #[must_use]
    pub fn new(deck: Arc<Deck>, fonts: DeckFonts) -> Self {
        DrawSource { deck, fonts }
    }

    /// The deck the threads draw.
    #[must_use]
    pub fn deck(&self) -> &Deck {
        &self.deck
    }
}

/// How soon a screen needs a picture: the ones it shows now go before the ones it will
/// scroll to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Need {
    /// On the screen now.
    Shown,
    /// Next to what is on the screen, drawn while nothing on the screen waits.
    Ahead,
}

/// A picture asked for: the slide, the size it is drawn at and the drops of the slide it was
/// asked after.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Request {
    pub key: String,
    pub index: usize,
    pub size: [usize; 2],
    pub scale: f64,
    pub epoch: u64,
    /// Whether the drawing is kept beside the picture: the slide a canvas shows, whose boxes
    /// answer the pointer.
    pub keep: bool,
    pub need: Need,
}

/// What one drawing thread does at once: one slide, drawn once and pictured at every size
/// asked for it.
#[derive(Clone, Debug)]
pub(crate) struct Job {
    pub key: String,
    pub index: usize,
    pub epoch: u64,
    pub keep: bool,
    /// The sizes asked for, each with its scale.
    pub sizes: Vec<([usize; 2], f64)>,
    /// The slide's drawing when the cache keeps it: only its pictures are made.
    pub drawn: Option<Arc<DrawnSlide>>,
}

/// A slide's pictures, each with the size it was asked at.
pub(crate) type Pictures = Vec<([usize; 2], ColorImage)>;

/// A job done: the slide's drawing and its pictures.
pub(crate) struct Landed {
    pub job: Job,
    pub drawn: Result<(Arc<DrawnSlide>, Pictures), CanvasError>,
}

/// How many of the first of `sizes` (bytes each) fit `budget` together; the first always does,
/// however large, so a picture larger than the budget is not kept waiting for ever.
#[cfg(not(target_arch = "wasm32"))]
fn within_budget(sizes: impl Iterator<Item = usize>, budget: usize) -> usize {
    let mut bytes = 0usize;
    let mut count = 0usize;
    for size in sizes {
        if count > 0 && bytes.saturating_add(size) > budget {
            break;
        }
        bytes = bytes.saturating_add(size);
        count += 1;
    }
    count
}

#[cfg(not(target_arch = "wasm32"))]
impl Landed {
    /// The bytes of the pictures that uploading this takes.
    pub(crate) fn upload_bytes(&self) -> usize {
        match &self.drawn {
            Ok((_, pictures)) => pictures
                .iter()
                .map(|(_, image)| image.pixels.len() * 4)
                .sum(),
            Err(_) => 0,
        }
    }
}

/// One layer of a played scene: the items `items` of `frame`'s list rasterised at `scale`
/// into the box `target`, told from others by `id`.
#[cfg_attr(
    target_arch = "wasm32",
    expect(
        dead_code,
        reason = "only drawing threads draw a layer, and wasm32 has none"
    )
)]
pub(crate) struct LayerJob {
    pub id: u64,
    pub frame: Arc<Frame>,
    pub items: Vec<Item>,
    pub scale: f64,
    pub target: PixelBox,
    /// Whether the pixels are kept beside their picture, for an element folded onto them;
    /// else only where they stand is answered with the picture.
    pub keep: bool,
}

/// A layer drawn: its job's id and its pixels with their picture as a texture takes it,
/// `None` when they cover nothing. Pixels not kept hold no data.
pub(crate) struct LayerLanded {
    pub id: u64,
    pub pixels: Result<Option<(Pixels, ColorImage)>, CanvasError>,
}

/// Draws `job`.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn draw_layer(job: &LayerJob) -> LayerLanded {
    let drawn = draw(
        &job.frame.list,
        &job.frame.faces,
        &job.items,
        job.scale,
        job.target,
    );
    // The picture is made here too, a copy of every pixel the window's thread is spared.
    LayerLanded {
        id: job.id,
        pixels: drawn.map(|p| {
            p.map(|mut p| {
                let image = image_of(&p);
                if !job.keep {
                    p.data = Vec::new();
                }
                (p, image)
            })
        }),
    }
}

/// What a drawing thread is handed.
#[cfg(not(target_arch = "wasm32"))]
enum Work {
    Slide(Arc<DrawSource>, Job),
    Layer(LayerJob),
}

/// What a drawing thread answers.
#[cfg(not(target_arch = "wasm32"))]
enum Answer {
    Slide(Landed),
    Layer(LayerLanded),
}

/// Does `job` from `deck` with `options`: draws the slide unless the job holds its drawing,
/// and makes its pictures.
pub(crate) fn draw_job(
    deck: &Deck,
    options: &RenderOptions<'_>,
    images: &ImageCache,
    mut job: Job,
) -> Landed {
    let drawn = match job.drawn.take() {
        Some(drawn) => Ok(drawn),
        None => draw_slide(deck, job.index, options).map(Arc::new),
    };
    let drawn = drawn.and_then(|drawn| {
        let mut pictures = Vec::with_capacity(job.sizes.len());
        for (size, scale) in &job.sizes {
            let raster = slideglance_raster::render_cached(
                &drawn.rendered.list,
                drawn.rendered.faces.as_slice(),
                *scale,
                Some(images),
            )
            .map_err(CanvasError::Raster)?;
            let made = [raster.width() as usize, raster.height() as usize];
            let image = ColorImage::from_rgba_premultiplied(made, raster.premultiplied());
            pictures.push((*size, image));
        }
        Ok((drawn, pictures))
    });
    Landed { job, drawn }
}

/// The drawing threads and what is in flight.
pub(crate) struct Drawers {
    /// The source requests are drawn from, set by the deck's owner.
    pub source: Option<Arc<DrawSource>>,
    /// What this frame asked for, most needed first once sorted.
    pub wanted: Vec<Request>,
    /// What the threads draw now.
    pub in_flight: Vec<Job>,
    /// How many slides the last frame asked for that were neither drawn nor in flight.
    pub asked: usize,
    /// Decoded pictures shared by every raster the cache makes, so a photo is decoded once
    /// across edits and sizes; a changed picture has a new key.
    pub images: Arc<ImageCache>,
    /// The ids of the layers the threads draw now.
    pub layers_in_flight: Vec<u64>,
    /// The layers drawn and not yet taken ([`Drawers::take_layers`]).
    layers_landed: Vec<LayerLanded>,
    /// The slides drawn and not yet taken ([`Drawers::landed`]).
    #[cfg(not(target_arch = "wasm32"))]
    slides_landed: Vec<Landed>,
    #[cfg(not(target_arch = "wasm32"))]
    threads: Option<Threads>,
}

impl Default for Drawers {
    fn default() -> Self {
        Self {
            source: None,
            wanted: Vec::new(),
            in_flight: Vec::new(),
            asked: 0,
            images: Arc::new(ImageCache::new(IMAGE_BUDGET)),
            layers_in_flight: Vec::new(),
            layers_landed: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            slides_landed: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            threads: None,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
struct Threads {
    send: Sender<Work>,
    landed: Receiver<Answer>,
    /// The threads, whose ending before the queue is dropped says one has died.
    handles: Vec<JoinHandle<()>>,
}

impl Drawers {
    /// Asks for `request` this frame, unless it is in flight or asked already. A slide in
    /// flight at another size is asked for again once it lands, whose landing wakes the
    /// window: the job then takes the drawing kept, and the slide is laid out once.
    pub fn want(&mut self, request: Request) {
        if self
            .in_flight
            .iter()
            .any(|j| j.key == request.key && j.index == request.index && j.epoch == request.epoch)
        {
            return;
        }
        let same = |r: &Request| {
            r.key == request.key && r.index == request.index && r.size == request.size
        };
        match self.wanted.iter_mut().find(|r| same(r)) {
            Some(asked) => {
                asked.need = asked.need.min(request.need);
                asked.keep |= request.keep;
            }
            None => self.wanted.push(request),
        }
    }

    /// The jobs this frame asked for, most needed first, every size asked for a slide in the
    /// job of its first request; the requests are cleared for the next frame. `kept` gives
    /// the drawing the cache keeps of a slide.
    pub fn take_jobs(&mut self, kept: impl Fn(&str, usize) -> Option<Arc<DrawnSlide>>) -> Vec<Job> {
        let mut wanted = std::mem::take(&mut self.wanted);
        // A stable sort keeps the order a screen asked in within each need.
        wanted.sort_by_key(|r| r.need);
        let mut jobs: Vec<Job> = Vec::new();
        for r in wanted {
            match jobs
                .iter_mut()
                .find(|j| j.key == r.key && j.index == r.index)
            {
                Some(job) => {
                    job.sizes.push((r.size, r.scale));
                    job.keep |= r.keep;
                }
                None => jobs.push(Job {
                    drawn: kept(&r.key, r.index),
                    key: r.key,
                    index: r.index,
                    epoch: r.epoch,
                    keep: r.keep,
                    sizes: vec![(r.size, r.scale)],
                }),
            }
        }
        jobs
    }

    /// Draws from now on through `images`, decoded pictures shared with other caches (the
    /// app's other windows). Threads started over the cache's own pictures end, and what they
    /// had in flight is asked for again by the next frame.
    pub fn share_images(&mut self, images: Arc<ImageCache>) {
        self.images = images;
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.threads = None;
        }
        self.in_flight.clear();
        self.layers_in_flight.clear();
    }

    /// Hands `job` to a drawing thread, starting the threads on first use; gives the job
    /// back when no thread runs, to be drawn in a frame.
    ///
    /// # Errors
    ///
    /// The job, when no drawing thread could be started or every one has ended.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn send(&mut self, ctx: &Context, source: Arc<DrawSource>, job: Job) -> Result<(), Job> {
        if self.threads.is_none() {
            self.threads = Threads::start(ctx, &self.images);
        }
        let Some(threads) = &self.threads else {
            return Err(job);
        };
        // The thread is handed the drawing; in flight the job keeps its sizes only.
        let flying = Job {
            drawn: None,
            ..job.clone()
        };
        if let Err(mpsc::SendError(work)) = threads.send.send(Work::Slide(source, job)) {
            self.threads = None;
            let Work::Slide(_, job) = work else {
                unreachable!("the work sent is a slide's");
            };
            return Err(job);
        }
        self.in_flight.push(flying);
        Ok(())
    }

    /// Hands the layer `job` to a drawing thread, starting the threads on first use; gives it
    /// back when no thread runs. The caller keeps to [`LAYERS_IN_FLIGHT`].
    ///
    /// # Errors
    ///
    /// The job, when no drawing thread could be started or every one has ended.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn send_layer(&mut self, ctx: &Context, job: LayerJob) -> Result<(), LayerJob> {
        if self.threads.is_none() {
            self.threads = Threads::start(ctx, &self.images);
        }
        let Some(threads) = &self.threads else {
            return Err(job);
        };
        let id = job.id;
        if let Err(mpsc::SendError(work)) = threads.send.send(Work::Layer(job)) {
            self.threads = None;
            let Work::Layer(job) = work else {
                unreachable!("the work sent is a layer's");
            };
            return Err(job);
        }
        self.layers_in_flight.push(id);
        Ok(())
    }

    /// No layer is handed to a thread where none runs.
    #[cfg(target_arch = "wasm32")]
    #[expect(
        clippy::unused_self,
        reason = "the same call as the targets with threads"
    )]
    pub fn send_layer(&mut self, _ctx: &Context, job: LayerJob) -> Result<(), LayerJob> {
        Err(job)
    }

    /// The layers drawn since the last call.
    pub fn take_layers(&mut self) -> Vec<LayerLanded> {
        #[cfg(not(target_arch = "wasm32"))]
        self.receive();
        std::mem::take(&mut self.layers_landed)
    }

    /// Takes what the threads answered, the slides kept for [`Drawers::landed`] and the
    /// layers for [`Drawers::take_layers`].
    #[cfg(not(target_arch = "wasm32"))]
    fn receive(&mut self) {
        let Some(threads) = &self.threads else {
            return;
        };
        for answer in threads.landed.try_iter() {
            match answer {
                Answer::Slide(l) => self.slides_landed.push(l),
                Answer::Layer(l) => {
                    self.layers_in_flight.retain(|id| *id != l.id);
                    self.layers_landed.push(l);
                }
            }
        }
        // A thread that ended took what it drew with it: the threads are started again by the
        // next job, and what was in flight is asked for again, never waited for.
        if threads.handles.iter().any(JoinHandle::is_finished) {
            self.threads = None;
            self.in_flight.clear();
            self.layers_in_flight.clear();
        }
    }

    /// Whether drawn slides wait for a frame to upload them ([`Drawers::landed`]).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn waiting_to_land(&self) -> bool {
        !self.slides_landed.is_empty()
    }

    /// The jobs done and not yet taken, in the order they landed, as many as upload `budget`
    /// bytes of pictures at most; the first is always taken, however large. The others wait for
    /// the next call, so a burst of large pictures reaches the screen's memory one frame at a
    /// time, not all in one frame.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn landed(&mut self, budget: usize) -> Vec<Landed> {
        self.receive();
        let count = within_budget(self.slides_landed.iter().map(Landed::upload_bytes), budget);
        let landed: Vec<Landed> = self.slides_landed.drain(..count).collect();
        for l in &landed {
            if let Some(at) = self.in_flight.iter().position(|j| {
                j.key == l.job.key
                    && j.index == l.job.index
                    && j.epoch == l.job.epoch
                    && j.sizes == l.job.sizes
            }) {
                self.in_flight.remove(at);
            }
        }
        landed
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Threads {
    /// [`DRAWERS`] threads taking jobs from one queue; each asks `ctx` for a frame of the
    /// viewport this frame draws (the window of this cache, among the app's windows) when a
    /// job is done. `None` when the system gives no thread.
    fn start(ctx: &Context, images: &Arc<ImageCache>) -> Option<Threads> {
        let viewport = ctx.viewport_id();
        let (send, jobs) = mpsc::channel::<Work>();
        let (answer, landed) = mpsc::channel();
        let jobs = Arc::new(Mutex::new(jobs));
        let mut handles = Vec::with_capacity(DRAWERS);
        for n in 0..DRAWERS {
            let (jobs, answer, ctx) = (Arc::clone(&jobs), answer.clone(), ctx.clone());
            let images = Arc::clone(images);
            let spawned = std::thread::Builder::new()
                .name(format!("slide drawer {n}"))
                .spawn(move || drawer(&jobs, &answer, &ctx, viewport, &images));
            if let Ok(handle) = spawned {
                handles.push(handle);
            }
        }
        (!handles.is_empty()).then_some(Threads {
            send,
            landed,
            handles,
        })
    }
}

/// One drawing thread: takes jobs until the cache drops its queue, drawing each from its
/// source.
#[cfg(not(target_arch = "wasm32"))]
fn drawer(
    jobs: &Mutex<Receiver<Work>>,
    answer: &Sender<Answer>,
    ctx: &Context,
    viewport: ViewportId,
    images: &ImageCache,
) {
    loop {
        // A poisoned queue is one whose other thread panicked; this one ends too.
        let next = match jobs.lock() {
            Ok(queue) => queue.recv(),
            Err(_) => return,
        };
        let Ok(work) = next else {
            return;
        };
        // A drawing that panics is answered as stopped, so the screen never waits for it and
        // the thread draws on.
        let landed = match work {
            Work::Slide(source, job) => {
                let asked = Job {
                    drawn: None,
                    ..job.clone()
                };
                let bytes = job
                    .sizes
                    .iter()
                    .map(|([w, h], _)| w.saturating_mul(*h).saturating_mul(4))
                    .max()
                    .unwrap_or(0);
                let _place = Place::take(bytes);
                let drawn = catch_unwind(AssertUnwindSafe(|| {
                    draw_job(&source.deck, &source.fonts.options(), images, job)
                }));
                Answer::Slide(drawn.unwrap_or_else(|_| Landed {
                    job: asked,
                    drawn: Err(CanvasError::Stopped),
                }))
            }
            Work::Layer(job) => {
                let [left, top, right, bottom] = job.target;
                let bytes = right
                    .saturating_sub(left)
                    .saturating_mul(bottom.saturating_sub(top))
                    .saturating_mul(4);
                let _place = Place::take(bytes);
                let drawn = catch_unwind(AssertUnwindSafe(|| draw_layer(&job)));
                Answer::Layer(drawn.unwrap_or(LayerLanded {
                    id: job.id,
                    pixels: Err(CanvasError::Stopped),
                }))
            }
        };
        if answer.send(landed).is_err() {
            return;
        }
        ctx.request_repaint_of(viewport);
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use std::time::{Duration, Instant};

    use slideglance_color::{ResolvedColor, Rgb};
    use slideglance_draw::{DisplayList, Fill, FillRule, Paint, Path, PathItem, Rect};

    use super::*;

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn large_drawings_run_at_most_a_few_at_once_and_small_ones_never_wait() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let now = AtomicUsize::new(0);
        let most = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    let _place = Place::take(LARGE_DRAW_BYTES);
                    let n = now.fetch_add(1, Ordering::SeqCst) + 1;
                    most.fetch_max(n, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(20));
                    now.fetch_sub(1, Ordering::SeqCst);
                });
            }
        });
        assert_eq!(most.load(Ordering::SeqCst), LARGE_DRAWS_AT_ONCE);
        // Every place is given back, and a small drawing takes none.
        let held: Vec<Place> = (0..LARGE_DRAWS_AT_ONCE)
            .map(|_| Place::take(LARGE_DRAW_BYTES))
            .collect();
        let small = Place::take(LARGE_DRAW_BYTES - 1);
        assert!(small.0.is_none());
        drop(held);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn pictures_landing_together_go_up_a_frame_at_a_time_within_the_budget_k_times() {
        let big = 38 << 20;
        let budget = 40 << 20;
        // A burst of K big pictures: each frame takes one, and the burst is gone in K frames.
        for k in 1..=64usize {
            let mut waiting = vec![big; k];
            let mut frames = 0;
            while !waiting.is_empty() {
                let taken = within_budget(waiting.iter().copied(), budget);
                assert_eq!(taken, 1, "{k} waiting: a frame uploads one big picture");
                waiting.drain(..taken);
                frames += 1;
            }
            assert_eq!(frames, k);
        }
        // Small pictures share a frame, and a picture past the budget is still taken alone.
        assert_eq!(within_budget([10 << 20; 8].into_iter(), budget), 4);
        assert_eq!(within_budget([100 << 20, 1].into_iter(), budget), 1);
        assert_eq!(within_budget(std::iter::empty(), budget), 0);
    }

    /// A frame of one 64 px square.
    fn square() -> Arc<Frame> {
        let mut list = DisplayList::new(64.0, 64.0).unwrap();
        list.items.push(Item::Path(PathItem::filled(
            Path::rect(Rect::new(0.0, 0.0, 64.0, 64.0)).unwrap(),
            Fill {
                paint: Paint::Solid(ResolvedColor::opaque(Rgb::new(0, 0, 255))),
                rule: FillRule::NonZero,
            },
        )));
        Arc::new(Frame {
            list,
            faces: Vec::new(),
            text_ranges: Vec::new(),
            graphic_parts: Vec::new(),
        })
    }

    /// The layers landed within a minute, until `count` have.
    fn landed(drawers: &mut Drawers, count: usize) -> Vec<LayerLanded> {
        let end = Instant::now() + Duration::from_secs(60);
        let mut all = Vec::new();
        while all.len() < count && Instant::now() < end {
            all.extend(drawers.take_layers());
            std::thread::sleep(Duration::from_millis(2));
        }
        all
    }

    // A box whose right edge stands left of its left one makes the raster's arithmetic
    // overflow, which panics where overflow is checked.
    #[cfg(debug_assertions)]
    #[test]
    fn a_layer_whose_drawing_panics_lands_as_stopped_and_the_threads_draw_on() {
        let ctx = Context::default();
        let mut drawers = Drawers::default();
        let frame = square();
        let job = |id, target| LayerJob {
            id,
            frame: Arc::clone(&frame),
            items: frame.list.items.clone(),
            scale: 1.0,
            target,
            keep: false,
        };
        for id in 1..=DRAWERS as u64 {
            assert!(drawers.send_layer(&ctx, job(id, [10, 0, 5, 5])).is_ok());
        }
        let stopped = landed(&mut drawers, DRAWERS);
        assert_eq!(stopped.len(), DRAWERS, "every panicked layer is answered");
        assert!(
            stopped
                .iter()
                .all(|l| matches!(l.pixels, Err(CanvasError::Stopped)))
        );
        assert!(drawers.layers_in_flight.is_empty(), "none is waited for");
        assert!(drawers.send_layer(&ctx, job(99, [0, 0, 64, 64])).is_ok());
        let drawn = landed(&mut drawers, 1);
        assert!(
            matches!(
                drawn.as_slice(),
                [LayerLanded {
                    id: 99,
                    pixels: Ok(Some(_))
                }]
            ),
            "the threads draw on"
        );
    }
}
