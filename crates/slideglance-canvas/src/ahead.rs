//! Slides drawn off the UI thread: the pictures a screen asks for and the ones it will scroll
//! to next, drawn by [`DRAWERS`] threads from a build's deck shared with them
//! ([`DrawSource`]), while the screen shows what it has in their place. A target without
//! threads (wasm32) draws one asked picture in a frame the host says is still.
//!
//! Bound: at most [`DRAWERS`] slides in flight, each answered once with its pictures, and the
//! requests a frame asks for, dropped when the frame ends. A thread drawing when its source is
//! replaced keeps that source (the build's deck and faces, shared) until the picture it draws
//! is done; a thread ends after the job it draws when the cache is dropped.

use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Mutex;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{self, Receiver, Sender};

use egui::ColorImage;
#[cfg(not(target_arch = "wasm32"))]
use egui::{Context, ViewportId};
use slideglance_model::deck::Deck;
use slideglance_raster::ImageCache;
use slideglance_render::RenderOptions;

use crate::drawn::{CanvasError, DrawnSlide, draw_slide};
use crate::fonts::DeckFonts;

/// How many threads draw ahead, and so how many pictures are in flight at most: one for a
/// large slide that takes long and three for the list's small ones beside it. The raster
/// backend draws a large slide and its filters on threads of its own, so the large one does
/// not hold the list back.
pub const DRAWERS: usize = 4;

/// The most bytes of decoded pictures the drawing threads keep between rasters: beside
/// [`DRAWERS`] slides in flight and the screen's picture budget, modest on a 16 GB machine.
pub const IMAGE_BUDGET: usize = 256 << 20;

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
            #[cfg(not(target_arch = "wasm32"))]
            threads: None,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
struct Threads {
    send: Sender<(Arc<DrawSource>, Job)>,
    landed: Receiver<Landed>,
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
        if let Err(mpsc::SendError((_, job))) = threads.send.send((source, job)) {
            self.threads = None;
            return Err(job);
        }
        self.in_flight.push(flying);
        Ok(())
    }

    /// The jobs done since the last call.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn landed(&mut self) -> Vec<Landed> {
        let Some(threads) = &self.threads else {
            return Vec::new();
        };
        let landed: Vec<Landed> = threads.landed.try_iter().collect();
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
        let (send, jobs) = mpsc::channel::<(Arc<DrawSource>, Job)>();
        let (answer, landed) = mpsc::channel();
        let jobs = Arc::new(Mutex::new(jobs));
        let mut started = 0;
        for n in 0..DRAWERS {
            let (jobs, answer, ctx) = (Arc::clone(&jobs), answer.clone(), ctx.clone());
            let images = Arc::clone(images);
            let spawned = std::thread::Builder::new()
                .name(format!("slide drawer {n}"))
                .spawn(move || drawer(&jobs, &answer, &ctx, viewport, &images));
            if spawned.is_ok() {
                started += 1;
            }
        }
        (started > 0).then_some(Threads { send, landed })
    }
}

/// One drawing thread: takes jobs until the cache drops its queue, drawing each from its
/// source.
#[cfg(not(target_arch = "wasm32"))]
fn drawer(
    jobs: &Mutex<Receiver<(Arc<DrawSource>, Job)>>,
    answer: &Sender<Landed>,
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
        let Ok((source, job)) = next else {
            return;
        };
        let landed = draw_job(&source.deck, &source.fonts.options(), images, job);
        if answer.send(landed).is_err() {
            return;
        }
        ctx.request_repaint_of(viewport);
    }
}
