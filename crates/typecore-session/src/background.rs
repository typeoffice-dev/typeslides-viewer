//! A session that lives on a thread of its own, for a window that must never wait for a document:
//! the thread opens the document its product names (a folder or a package file), builds it, follows the changes made to it
//! from outside and builds again, and hands the window a [`Snapshot`] of each build. The window
//! keeps drawing the snapshot it holds while the thread works.
//!
//! A [`Session`] cannot leave the thread that made it (its build holds the script runtime and the
//! layout plan, neither of which may cross threads), so the thread makes it and keeps it; what
//! crosses is the snapshot, whose parts are shared, not copied, except the document's module sources.
//!
//! **Changes from outside.** The watch wakes the thread at each change. The thread drains the
//! watch and builds once the document has been quiet for [`QUIET`], so a burst of writes is one
//! build. One build runs at a time: a change written while it runs waits in the watch and is
//! taken by exactly one more build once the document is quiet again, on the files as they are then;
//! the build that ran is kept, since a build cannot stop half way through the fast path without
//! leaving it inconsistent. A build that fails keeps the last one that succeeded
//! ([`Snapshot::problem`]) and is not tried again until something changes.
//!
//! **A place that moves.** A watch may report nothing when the folder or the file it watches
//! is itself moved or removed, so the thread looks for it each [`QUIET`] while no change is
//! about to be built: gone, it is marked so at once (nothing is built); back, it is followed again
//! and read whole at once, held or not, as it was when opened.
//!
//! **Held changes.** While the window holds changes ([`SessionThread::hold`]), the thread takes
//! nothing and reports [`Event::Waiting`] once for each change it holds back; [`SessionThread::apply`]
//! takes what waits at once.
//!
//! Bound: one session and its build on the thread; one snapshot of each build in the channel to
//! the window until the window takes it, a clone of the module sources and the other files'
//! shared store; one command queue.

use std::any::Any;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use typecore_doc::DocError;
use typecore_package::Question;
use typecore_registry::BuildProgress;
use typecore_registry::variants::VariantSelection;

use crate::BuildState;
use crate::Waker;
use crate::event::{Event, OpenError, QUIET};
use crate::snapshot::Snapshot;
use crate::{Job, RequestId, Session};

/// What opens the session on its thread, with the progress the first build reports into.
pub type Opener = Box<dyn FnOnce(Arc<BuildProgress>) -> Result<Session, OpenError> + Send>;

/// A change of the product's own run on the session: what it reports to the window
/// ([`Event::Product`]), and whether a build followed that the window is sent.
pub type ProductJob = Box<dyn FnOnce(&mut Session) -> (Box<dyn Any + Send>, bool) + Send>;

/// What the window tells the thread.
enum Command {
    /// The watch took a change.
    Changed,
    /// Hold the changes from outside, or stop holding them.
    Hold(bool),
    /// Take what waits now, held or not.
    Apply,
    /// Build again with no file changed (installed faces changed).
    Rebuild,
    /// Build in another document variant.
    SetVariant(VariantSelection),
    /// Run a change of the product's own.
    RunProduct(ProductJob),
    /// The product's work apart from the thread (a write in the background) ended a step.
    ProductWoke,
    /// A computation of a corrected picture ended ([`Session::poll_bakes`]).
    Baked,
    /// Run a job on the session.
    Run { id: RequestId, job: Job },
    /// The window dropped its end: end the thread.
    Stop,
}

/// A session living on its own thread, and what it last reported.
pub struct SessionThread<P> {
    commands: Sender<Command>,
    events: Receiver<Event<P>>,
    progress: Arc<BuildProgress>,
    waker: Arc<Mutex<Option<Waker>>>,
    /// The product's writes answered and not yet where the document lives, as the thread last
    /// counted them ([`SessionProduct::pending_writes`](crate::SessionProduct::pending_writes)).
    unwritten: Arc<AtomicUsize>,
    /// The writes asked of the thread that it has not finished: the product's changes and
    /// jobs.
    asked: Arc<AtomicUsize>,
    thread: Option<JoinHandle<()>>,
}

impl<P: Send + 'static> SessionThread<P> {
    /// Starts a thread that opens its session with `open`, saying the document's problems
    /// with `describe`; it reports [`Event::Opened`] first.
    ///
    /// # Errors
    ///
    /// The thread could not be started.
    pub fn spawn(open: Opener, describe: fn(&DocError) -> P) -> Result<Self, std::io::Error> {
        let (commands, inbox) = mpsc::channel();
        let (outbox, events) = mpsc::channel();
        let progress = Arc::new(BuildProgress::default());
        let waker: Arc<Mutex<Option<Waker>>> = Arc::new(Mutex::new(None));
        let unwritten = Arc::new(AtomicUsize::new(0));
        let asked = Arc::new(AtomicUsize::new(0));
        let worker = Worker {
            inbox,
            outbox,
            changes: commands.clone(),
            waker: Arc::clone(&waker),
            unwritten: Arc::clone(&unwritten),
            asked: Arc::clone(&asked),
            describe,
        };
        let followed = Arc::clone(&progress);
        let thread = std::thread::Builder::new()
            .name("document-session".to_owned())
            .spawn(move || worker.run(open, followed))?;
        Ok(SessionThread {
            commands,
            events,
            progress,
            waker,
            unwritten,
            asked,
            thread: Some(thread),
        })
    }

    /// Calls `waker` from the thread each time it has an event for the window.
    pub fn set_waker(&self, waker: Waker) {
        *self.waker.lock().unwrap_or_else(PoisonError::into_inner) = Some(waker);
    }

    /// Where the first build stands while it runs ([`BuildState::of`]).
    pub fn opening_state(&self) -> Option<BuildState> {
        BuildState::of(&self.progress)
    }

    /// The events the thread reported since the last call, without waiting.
    pub fn events(&self) -> Vec<Event<P>> {
        self.events.try_iter().collect()
    }

    /// Waits up to `timeout` for the next event.
    pub fn wait_event(&self, timeout: Duration) -> Option<Event<P>> {
        self.events.recv_timeout(timeout).ok()
    }

    /// Holds the changes made from outside until [`SessionThread::apply`], or stops holding
    /// them, taking what waits.
    pub fn hold(&self, hold: bool) {
        // A thread that ended has nothing to hold.
        let _ = self.commands.send(Command::Hold(hold));
    }

    /// Takes the changes that wait now.
    pub fn apply(&self) {
        let _ = self.commands.send(Command::Apply);
    }

    /// Builds again with no file changed.
    pub fn rebuild(&self) {
        let _ = self.commands.send(Command::Rebuild);
    }

    /// Runs `job`, a change of the product's own, on the session in the order the commands
    /// were given: the thread reports what it returns as [`Event::Product`], then the snapshot
    /// of the build ([`Event::Built`]) when the change was kept.
    pub fn run_product(&self, job: ProductJob) {
        self.asked.fetch_add(1, Ordering::AcqRel);
        let _ = self.commands.send(Command::RunProduct(job));
    }

    /// Runs `job` on the session in the order the commands were given: the thread answers
    /// [`Event::Done`] with `id`, and the snapshot of the build ([`Event::Built`]) when the job
    /// succeeded. The window keeps drawing the snapshot before until then.
    pub fn run(&self, id: RequestId, job: Job) {
        self.asked.fetch_add(1, Ordering::AcqRel);
        // A thread that ended takes no job, and its window is told by the events ending.
        let _ = self.commands.send(Command::Run { id, job });
    }

    /// Builds the document in `selection` from now on ([`Session::set_variant`]); the thread answers
    /// [`Event::Variant`] and the snapshot of the build ([`Event::Built`]).
    pub fn set_variant(&self, selection: VariantSelection) {
        let _ = self.commands.send(Command::SetVariant(selection));
    }
}

impl<P> Drop for SessionThread<P> {
    fn drop(&mut self) {
        // The thread ends at the stop; a build it runs finishes first, and the window does not
        // wait for it (the handle is let go, not joined). A write is the exception: closing the
        // window or opening another document waits for the writes asked and not yet done and
        // for the ink answered and not yet in the file.
        let _ = self.commands.send(Command::Stop);
        let thread = self.thread.take();
        if (self.asked.load(Ordering::Acquire) > 0 || self.unwritten.load(Ordering::Acquire) > 0)
            && let Some(thread) = thread
        {
            // A thread that panicked has nothing left to write.
            let _ = thread.join();
        }
    }
}

/// The thread's side.
struct Worker<P> {
    inbox: Receiver<Command>,
    outbox: Sender<Event<P>>,
    changes: Sender<Command>,
    waker: Arc<Mutex<Option<Waker>>>,
    unwritten: Arc<AtomicUsize>,
    asked: Arc<AtomicUsize>,
    describe: fn(&DocError) -> P,
}

impl<P> Worker<P> {
    fn send(&self, event: Event<P>) -> bool {
        let sent = self.outbox.send(event).is_ok();
        let waker = self
            .waker
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(wake) = waker {
            wake();
        }
        sent
    }

    fn run(self, open: Opener, progress: Arc<BuildProgress>) {
        let opened = open(progress);
        let mut session = match opened {
            Ok(session) => session,
            Err(e) => {
                self.send(Event::Opened(Err(e)));
                return;
            }
        };
        let changes = self.changes.clone();
        session.set_waker(Arc::new(move || {
            let _ = changes.send(Command::Changed);
        }));
        let changes = self.changes.clone();
        let product = Arc::clone(session.product());
        product.thread_started(
            &mut session,
            Arc::new(move || {
                let _ = changes.send(Command::ProductWoke);
            }),
        );
        let changes = self.changes.clone();
        session.set_bake_waker(Arc::new(move || {
            let _ = changes.send(Command::Baked);
        }));
        if !self.send(Event::Opened(Ok(Snapshot::take(
            &mut session,
            self.describe,
        )))) {
            return;
        }
        self.follow(&mut session);
    }

    /// Takes changes until the window drops its end.
    fn follow(&self, session: &mut Session) {
        let mut held = false;
        let mut told = false;
        // When the last change came, while one waits to be built.
        // A change that reads as held (files written as the document was read) is none.
        let waiting = session.needs_drain() && session.outside_change().unwrap_or(true);
        let mut last: Option<Instant> = waiting.then(Instant::now);
        loop {
            // A loss a change of the file left while it waited for the writes.
            if !self.unsaved(session) {
                return;
            }
            let command = match last {
                Some(at) if !held => {
                    let quiet = at.elapsed();
                    if quiet >= QUIET {
                        last = None;
                        if !self.take(session) {
                            return;
                        }
                        continue;
                    }
                    self.inbox.recv_timeout(QUIET - quiet)
                }
                // Nothing waits: the folder or the file is looked for each [`QUIET`], since a
                // watch may report nothing when the watched place itself moves.
                _ => self.inbox.recv_timeout(QUIET),
            };
            match command {
                Ok(Command::Changed) => {
                    // The session's own write (parts hidden) is no change to take.
                    match session.outside_change() {
                        Ok(true) => {}
                        Ok(false) => continue,
                        Err(e) => {
                            if !self.send(Event::Failed(e)) {
                                return;
                            }
                            continue;
                        }
                    }
                    last = Some(Instant::now());
                    if held && !told {
                        told = true;
                        if !self.send(Event::Waiting) {
                            return;
                        }
                    }
                }
                Ok(Command::Hold(hold)) => {
                    held = hold;
                    told = false;
                    if held && last.is_some() {
                        told = true;
                        if !self.send(Event::Waiting) {
                            return;
                        }
                    }
                }
                Ok(Command::Apply) => {
                    told = false;
                    last = None;
                    if !self.take(session) {
                        return;
                    }
                }
                Ok(Command::Rebuild) => {
                    session.faces_arrived();
                    if !self.send(Event::Built(Snapshot::take(session, self.describe))) {
                        return;
                    }
                }
                Ok(Command::RunProduct(job)) => {
                    let product = Arc::clone(session.product());
                    // What the product's work apart left is answered before the change that
                    // follows it.
                    product.settle(session);
                    if !self.unsaved(session) {
                        return;
                    }
                    let (report, kept) = job(session);
                    self.unwritten
                        .store(product.pending_writes(session), Ordering::Release);
                    self.asked.fetch_sub(1, Ordering::AcqRel);
                    if !self.send(Event::Product(report)) {
                        return;
                    }
                    if kept && !self.send(Event::Built(Snapshot::take(session, self.describe))) {
                        return;
                    }
                    if !self.unsaved(session) {
                        return;
                    }
                }
                Ok(Command::Run { id, job }) => {
                    let result = job(session);
                    self.asked.fetch_sub(1, Ordering::AcqRel);
                    let kept = result.is_ok();
                    if !self.send(Event::Done { id, result }) {
                        return;
                    }
                    if kept && !self.send(Event::Built(Snapshot::take(session, self.describe))) {
                        return;
                    }
                }
                Ok(Command::Baked) => {
                    if session.poll_bakes()
                        && !self.send(Event::Built(Snapshot::take(session, self.describe)))
                    {
                        return;
                    }
                }
                Ok(Command::ProductWoke) => {
                    let product = Arc::clone(session.product());
                    product.settle(session);
                    self.unwritten
                        .store(product.pending_writes(session), Ordering::Release);
                    if !self.unsaved(session) {
                        return;
                    }
                }
                Ok(Command::SetVariant(selection)) => {
                    session.set_variant(selection);
                    if !self.send(Event::Variant(session.variant().clone())) {
                        return;
                    }
                    if !self.send(Event::Built(Snapshot::take(session, self.describe))) {
                        return;
                    }
                }
                Ok(Command::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) if last.is_none() || held => {
                    match session.place_moved() {
                        // Gone: the drain marks it so and builds nothing, held or not; what was held
                        // went with it.
                        Some(true) => {
                            last = None;
                            if !self.take(session) {
                                return;
                            }
                        }
                        // Back: followed again and read whole at once, held or not, as it was
                        // opened (viewer.md 「폴더가 없어짐」, 「package 파일이 없어짐」).
                        Some(false) => {
                            last = None;
                            if !self.take(session) {
                                return;
                            }
                        }
                        None => {}
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }

    /// Tells the window what the product's work apart from the thread found (TypeSlides: ink
    /// edits the file could not take, with the build without them, and a signature the file
    /// lost); says whether the window still listens.
    fn unsaved(&self, session: &mut Session) -> bool {
        let product = Arc::clone(session.product());
        for (report, built) in product.reports(session) {
            if !self.send(Event::Product(report)) {
                return false;
            }
            if built && !self.send(Event::Built(Snapshot::take(session, self.describe))) {
                return false;
            }
        }
        true
    }

    /// Drains the watch and builds what it reported; says whether the window still listens.
    fn take(&self, session: &mut Session) -> bool {
        match session.poll() {
            // A drain that changed nothing the document builds from (the write lock, a gone
            // folder) still changes what the screens show of the session.
            Ok(_) => {
                let product = Arc::clone(session.product());
                let refused = session
                    .take_reimport_problem()
                    .is_some_and(|problem| problem.question() == Some(Question::Unverified));
                if refused
                    && let Some((file, unlocking)) = session.package_file()
                    && !self.send(Event::Product(product.unverified(file, unlocking)))
                {
                    return false;
                }
                self.send(Event::Built(Snapshot::take(session, self.describe)))
            }
            Err(e) => self.send(Event::Failed(e)),
        }
    }
}
