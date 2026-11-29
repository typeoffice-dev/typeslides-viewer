//! Pages drawn off the UI thread: the pictures a screen asks for and the ones it will scroll
//! to next, drawn by [`DRAWERS`] threads from a build's pages shared with them
//! ([`PageSource`]), while the screen shows what it has in their place. A target without
//! threads (wasm32) draws one asked picture in a frame the host says is still.
//!
//! Bound: at most [`DRAWERS`] pages in flight, each answered once with its pictures, and the
//! requests a frame asks for, dropped when the frame ends. A thread drawing when its source is
//! replaced keeps that source (the build's pages and faces, shared) until the picture it draws
//! is done; a thread ends after the job it draws when the cache is dropped.
//!
//! The same threads run a product's own work ([`Task`]), such as the layers of a show's played
//! scene drawn ahead: each answered once. At most [`TASKS_IN_FLIGHT`] are in flight; their
//! answers wait in the queue until the product takes them.

use std::any::Any;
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
use slideglance_raster::ImageCache;
use typecore_canvas::error::CanvasError;
use typecore_canvas::page::{Need, PageDrawing, PageSource};

/// How many threads draw ahead, and so how many pictures are in flight at most: one for a
/// large page that takes long and three for the list's small ones beside it. The raster
/// backend draws a large page and its filters on threads of its own, so the large one does
/// not hold the list back.
pub const DRAWERS: usize = 4;

/// The most bytes of decoded pictures the drawing threads keep between rasters: beside
/// [`DRAWERS`] pages in flight and the screen's picture budget, modest on a 16 GB machine.
pub const IMAGE_BUDGET: usize = 256 << 20;

/// The most of a product's own tasks the threads run at once: a show's scene drawn ahead asks
/// for the layers it lacks together, the change between two slides two of them.
pub const TASKS_IN_FLIGHT: usize = 16;

/// A drawing whose target takes at least this many bytes is a large one: a page at a show's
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

/// A picture asked for: the page, the size it is drawn at and the drops of the page it was
/// asked after.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Request {
    pub key: String,
    pub index: usize,
    pub size: [usize; 2],
    pub scale: f64,
    pub epoch: u64,
    /// Whether the drawing is kept beside the picture: the page a canvas shows, whose boxes
    /// answer the pointer.
    pub keep: bool,
    pub need: Need,
}

/// What one drawing thread does at once: one page, drawn once and pictured at every size
/// asked for it.
pub(crate) struct Job<D> {
    pub key: String,
    pub index: usize,
    pub epoch: u64,
    pub keep: bool,
    /// The sizes asked for, each with its scale.
    pub sizes: Vec<([usize; 2], f64)>,
    /// The page's drawing when the cache keeps it: only its pictures are made.
    pub drawn: Option<Arc<D>>,
}

impl<D> Clone for Job<D> {
    fn clone(&self) -> Self {
        Job {
            key: self.key.clone(),
            index: self.index,
            epoch: self.epoch,
            keep: self.keep,
            sizes: self.sizes.clone(),
            drawn: self.drawn.clone(),
        }
    }
}

/// A page's pictures, each with the size it was asked at.
pub(crate) type Pictures = Vec<([usize; 2], ColorImage)>;

/// A job done: the page's drawing and its pictures.
pub(crate) struct Landed<D> {
    pub job: Job<D>,
    pub drawn: Result<(Arc<D>, Pictures), CanvasError>,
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
impl<D> Landed<D> {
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

/// A product's own work the drawing threads run beside its pages (a show's played layers):
/// `run` once, told from others by `id`, a large drawing when its target takes `bytes`.
#[cfg_attr(
    target_arch = "wasm32",
    expect(
        dead_code,
        reason = "only drawing threads run a task, and wasm32 has none"
    )
)]
pub(crate) struct Task {
    pub id: u64,
    pub bytes: usize,
    pub run: Box<dyn FnOnce() -> Box<dyn Any + Send> + Send>,
}

/// A task done: its id and what it answered, [`CanvasError::Stopped`] when it panicked.
pub(crate) struct TaskLanded {
    pub id: u64,
    pub done: Result<Box<dyn Any + Send>, CanvasError>,
}

/// The pages a source draws, shared with the drawing threads.
pub(crate) type Source<D> = Arc<dyn PageSource<Drawing = D>>;

/// What a drawing thread is handed.
#[cfg(not(target_arch = "wasm32"))]
enum Work<D> {
    Page(Source<D>, Job<D>),
    Task(Task),
}

/// What a drawing thread answers.
#[cfg(not(target_arch = "wasm32"))]
enum Answer<D> {
    Page(Landed<D>),
    Task(TaskLanded),
}

/// Does `job`: draws the page with `draw` unless the job holds its drawing, and makes its
/// pictures.
pub(crate) fn draw_job<D: PageDrawing>(
    draw: impl FnOnce(usize) -> Result<D, CanvasError>,
    images: &ImageCache,
    mut job: Job<D>,
) -> Landed<D> {
    let drawn = match job.drawn.take() {
        Some(drawn) => Ok(drawn),
        None => draw(job.index).map(Arc::new),
    };
    let drawn = drawn.and_then(|drawn| {
        let mut pictures = Vec::with_capacity(job.sizes.len());
        for (size, scale) in &job.sizes {
            let raster = slideglance_raster::render_cached(
                drawn.list(),
                drawn.faces(),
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
pub(crate) struct Drawers<D> {
    /// The source requests are drawn from, set by the document's owner.
    pub source: Option<Source<D>>,
    /// What this frame asked for, most needed first once sorted.
    pub wanted: Vec<Request>,
    /// What the threads draw now.
    pub in_flight: Vec<Job<D>>,
    /// How many pages the last frame asked for that were neither drawn nor in flight.
    pub asked: usize,
    /// Decoded pictures shared by every raster the cache makes, so a photo is decoded once
    /// across edits and sizes; a changed picture has a new key.
    pub images: Arc<ImageCache>,
    /// The ids of the tasks the threads run now.
    pub tasks_in_flight: Vec<u64>,
    /// The tasks done and not yet taken ([`Drawers::take_tasks`]).
    tasks_landed: Vec<TaskLanded>,
    /// The pages drawn and not yet taken ([`Drawers::landed`]).
    #[cfg(not(target_arch = "wasm32"))]
    pages_landed: Vec<Landed<D>>,
    #[cfg(not(target_arch = "wasm32"))]
    threads: Option<Threads<D>>,
}

impl<D> Default for Drawers<D> {
    fn default() -> Self {
        Self {
            source: None,
            wanted: Vec::new(),
            in_flight: Vec::new(),
            asked: 0,
            images: Arc::new(ImageCache::new(IMAGE_BUDGET)),
            tasks_in_flight: Vec::new(),
            tasks_landed: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            pages_landed: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            threads: None,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
struct Threads<D> {
    send: Sender<Work<D>>,
    landed: Receiver<Answer<D>>,
    /// The threads, whose ending before the queue is dropped says one has died.
    handles: Vec<JoinHandle<()>>,
}

impl<D: PageDrawing + 'static> Drawers<D> {
    /// Asks for `request` this frame, unless it is in flight or asked already. A page in
    /// flight at another size is asked for again once it lands, whose landing wakes the
    /// window: the job then takes the drawing kept, and the page is laid out once.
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

    /// The jobs this frame asked for, most needed first, every size asked for a page in the
    /// job of its first request; the requests are cleared for the next frame. `kept` gives
    /// the drawing the cache keeps of a page.
    pub fn take_jobs(&mut self, kept: impl Fn(&str, usize) -> Option<Arc<D>>) -> Vec<Job<D>> {
        let mut wanted = std::mem::take(&mut self.wanted);
        // A stable sort keeps the order a screen asked in within each need.
        wanted.sort_by_key(|r| r.need);
        let mut jobs: Vec<Job<D>> = Vec::new();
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
        self.tasks_in_flight.clear();
    }

    /// Hands `job` to a drawing thread, starting the threads on first use; gives the job
    /// back when no thread runs, to be drawn in a frame.
    ///
    /// # Errors
    ///
    /// The job, when no drawing thread could be started or every one has ended.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn send(&mut self, ctx: &Context, source: Source<D>, job: Job<D>) -> Result<(), Job<D>> {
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
        if let Err(mpsc::SendError(work)) = threads.send.send(Work::Page(source, job)) {
            self.threads = None;
            let Work::Page(_, job) = work else {
                unreachable!("the work sent is a page's");
            };
            return Err(job);
        }
        self.in_flight.push(flying);
        Ok(())
    }

    /// Hands `task` to a drawing thread, starting the threads on first use; gives it back
    /// when no thread runs. The caller keeps to [`TASKS_IN_FLIGHT`].
    ///
    /// # Errors
    ///
    /// The task, when no drawing thread could be started or every one has ended.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn send_task(&mut self, ctx: &Context, task: Task) -> Result<(), Task> {
        if self.threads.is_none() {
            self.threads = Threads::start(ctx, &self.images);
        }
        let Some(threads) = &self.threads else {
            return Err(task);
        };
        let id = task.id;
        if let Err(mpsc::SendError(work)) = threads.send.send(Work::Task(task)) {
            self.threads = None;
            let Work::Task(task) = work else {
                unreachable!("the work sent is a task");
            };
            return Err(task);
        }
        self.tasks_in_flight.push(id);
        Ok(())
    }

    /// No task is handed to a thread where none runs.
    #[cfg(target_arch = "wasm32")]
    #[expect(
        clippy::unused_self,
        reason = "the same call as the targets with threads"
    )]
    pub fn send_task(&mut self, _ctx: &Context, task: Task) -> Result<(), Task> {
        Err(task)
    }

    /// The tasks done since the last call.
    pub fn take_tasks(&mut self) -> Vec<TaskLanded> {
        #[cfg(not(target_arch = "wasm32"))]
        self.receive();
        std::mem::take(&mut self.tasks_landed)
    }

    /// Takes what the threads answered, the pages kept for [`Drawers::landed`] and the
    /// tasks for [`Drawers::take_tasks`].
    #[cfg(not(target_arch = "wasm32"))]
    fn receive(&mut self) {
        let Some(threads) = &self.threads else {
            return;
        };
        for answer in threads.landed.try_iter() {
            match answer {
                Answer::Page(l) => self.pages_landed.push(l),
                Answer::Task(l) => {
                    self.tasks_in_flight.retain(|id| *id != l.id);
                    self.tasks_landed.push(l);
                }
            }
        }
        // A thread that ended took what it drew with it: the threads are started again by the
        // next job, and what was in flight is asked for again, never waited for.
        if threads.handles.iter().any(JoinHandle::is_finished) {
            self.threads = None;
            self.in_flight.clear();
            self.tasks_in_flight.clear();
        }
    }

    /// Whether drawn pages wait for a frame to upload them ([`Drawers::landed`]).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn waiting_to_land(&self) -> bool {
        !self.pages_landed.is_empty()
    }

    /// The jobs done and not yet taken, in the order they landed, as many as upload `budget`
    /// bytes of pictures at most; the first is always taken, however large. The others wait for
    /// the next call, so a burst of large pictures reaches the screen's memory one frame at a
    /// time, not all in one frame.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn landed(&mut self, budget: usize) -> Vec<Landed<D>> {
        self.receive();
        let count = within_budget(self.pages_landed.iter().map(Landed::upload_bytes), budget);
        let landed: Vec<Landed<D>> = self.pages_landed.drain(..count).collect();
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
impl<D: PageDrawing + 'static> Threads<D> {
    /// [`DRAWERS`] threads taking jobs from one queue; each asks `ctx` for a frame of the
    /// viewport this frame draws (the window of this cache, among the app's windows) when a
    /// job is done. `None` when the system gives no thread.
    fn start(ctx: &Context, images: &Arc<ImageCache>) -> Option<Threads<D>> {
        let viewport = ctx.viewport_id();
        let (send, jobs) = mpsc::channel::<Work<D>>();
        let (answer, landed) = mpsc::channel();
        let jobs = Arc::new(Mutex::new(jobs));
        let mut handles = Vec::with_capacity(DRAWERS);
        for n in 0..DRAWERS {
            let (jobs, answer, ctx) = (Arc::clone(&jobs), answer.clone(), ctx.clone());
            let images = Arc::clone(images);
            let spawned = std::thread::Builder::new()
                .name(format!("page drawer {n}"))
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
fn drawer<D: PageDrawing>(
    jobs: &Mutex<Receiver<Work<D>>>,
    answer: &Sender<Answer<D>>,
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
            Work::Page(source, job) => {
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
                    draw_job(|index| source.draw(index), images, job)
                }));
                Answer::Page(drawn.unwrap_or_else(|_| Landed {
                    job: asked,
                    drawn: Err(CanvasError::Stopped),
                }))
            }
            Work::Task(Task { id, bytes, run }) => {
                let _place = Place::take(bytes);
                let done = catch_unwind(AssertUnwindSafe(run)).map_err(|_| CanvasError::Stopped);
                Answer::Task(TaskLanded { id, done })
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

    use slideglance_draw::{DisplayList, ImageData, NodeKey};
    use slideglance_font::{DrawingFonts, FontFace};
    use typecore_canvas::hit::Answers;
    use typecore_canvas::page::DrawnFor;
    use typecore_registry::part::PartKind;
    use typecore_render::boxes::ElementBox;
    use typecore_render::boxes::edit::ElementGeometry;
    use typecore_render::boxes::text::SlideText;
    use typecore_render::renderer::Rendered;
    use typecore_text::editing::Placed;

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

    /// Threads that run tasks only, over a page drawing no task draws.
    type TaskDrawers = Drawers<NoPage>;

    /// A page drawing the task threads never make.
    enum NoPage {}

    impl Answers for NoPage {
        fn boxes(&self) -> &[ElementBox] {
            match *self {}
        }
        fn elements(&self) -> &[ElementGeometry] {
            match *self {}
        }
        fn body(&self, _: &NodeKey, _: Option<(usize, usize)>) -> Option<Placed<'_>> {
            match *self {}
        }
        fn on_glyph(&self, _: &NodeKey, _: Option<(usize, usize)>, _: f64, _: f64) -> bool {
            match *self {}
        }
        fn holds_text(&self, _: &NodeKey) -> bool {
            match *self {}
        }
        fn text(&self) -> SlideText<'_> {
            match *self {}
        }
    }

    impl PageDrawing for NoPage {
        const KIND: PartKind = PartKind("none");
        fn key(&self) -> &str {
            match *self {}
        }
        fn index(&self) -> usize {
            match *self {}
        }
        fn drawn_for(&self) -> DrawnFor {
            match *self {}
        }
        fn size(&self) -> (f64, f64) {
            match *self {}
        }
        fn list(&self) -> &DisplayList {
            match *self {}
        }
        fn faces(&self) -> &[Arc<FontFace>] {
            match *self {}
        }
        fn fonts(&self) -> &DrawingFonts {
            match *self {}
        }
        fn with_elements(&self, _: &[(String, Rendered)]) -> Result<Self, CanvasError> {
            match *self {}
        }
        fn with_image(&self, _: &str, _: &ImageData) -> Result<Self, CanvasError> {
            match *self {}
        }
    }

    /// The tasks landed within a minute, until `count` have.
    fn landed(drawers: &mut TaskDrawers, count: usize) -> Vec<TaskLanded> {
        let end = Instant::now() + Duration::from_secs(60);
        let mut all = Vec::new();
        while all.len() < count && Instant::now() < end {
            all.extend(drawers.take_tasks());
            std::thread::sleep(Duration::from_millis(2));
        }
        all
    }

    #[test]
    fn a_task_that_panics_lands_as_stopped_and_the_threads_run_on() {
        let ctx = Context::default();
        let mut drawers = TaskDrawers::default();
        let panics = |id| Task {
            id,
            bytes: 0,
            run: Box::new(|| panic!("the task fails")),
        };
        for id in 1..=DRAWERS as u64 {
            assert!(drawers.send_task(&ctx, panics(id)).is_ok());
        }
        let stopped = landed(&mut drawers, DRAWERS);
        assert_eq!(stopped.len(), DRAWERS, "every panicked task is answered");
        assert!(
            stopped
                .iter()
                .all(|l| matches!(l.done, Err(CanvasError::Stopped)))
        );
        assert!(drawers.tasks_in_flight.is_empty(), "none is waited for");
        let answers = Task {
            id: 99,
            bytes: 0,
            run: Box::new(|| Box::new(7u32)),
        };
        assert!(drawers.send_task(&ctx, answers).is_ok());
        let done = landed(&mut drawers, 1);
        assert!(
            matches!(
                done.as_slice(),
                [TaskLanded { id: 99, done: Ok(answer) }]
                    if answer.downcast_ref::<u32>() == Some(&7)
            ),
            "the threads run on"
        );
    }
}
