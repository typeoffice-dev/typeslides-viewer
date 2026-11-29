//! A session that lives on a thread of its own, for a window that must never wait for a deck:
//! the thread opens the deck folder or the PPTX file, builds it, follows the changes made to it
//! from outside and builds again, and hands the window a [`Snapshot`] of each build. The window
//! keeps drawing the snapshot it holds while the thread works.
//!
//! A [`Session`] cannot leave the thread that made it (its build holds the script runtime and the
//! layout plan, neither of which may cross threads), so the thread makes it and keeps it; what
//! crosses is the snapshot, whose parts are shared, not copied, except the deck's module sources.
//!
//! **Changes from outside.** The watch wakes the thread at each change. The thread drains the
//! watch and builds once the deck has been quiet for [`QUIET`], so a burst of writes is one
//! build. One build runs at a time: a change written while it runs waits in the watch and is
//! taken by exactly one more build once the deck is quiet again, on the files as they are then;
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

use slideglance_doc::DeckError;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use slideglance_doc::{BuildProgress, InkEdit, VariantSelection};
use slideglance_font::AppFonts;
use slideglance_pptx::PptxError;
use typecore_doc::DocError;
use typecore_package::Unlocking;
use typecore_package::deferred::PackageOrigin;
use typecore_package::{CryptoError, ReadLimits};

use crate::event::{Event, OpenError, QUIET};
use crate::slides_event::SlidesEvent;
use crate::snapshot::Snapshot;
use crate::{Job, RequestId, Session};
use typecore_session::BuildState;
use typecore_session::Waker;

/// What the thread opens.
#[derive(Clone, Debug)]
pub enum Opening {
    /// A deck folder, viewed ([`Session::view`]).
    Folder(PathBuf),
    /// A deck folder, opened to write it under its write lock ([`Session::open`]); refused
    /// with the holder named when another session writes it
    /// (`SessionError::Locked`).
    Write(PathBuf),
    /// A PPTX file, imported within these limits ([`Session::view_pptx`]).
    Pptx(PathBuf, ReadLimits),
    /// A PPTX file that may be encrypted with a password, decrypted with what the
    /// [`Unlocking`] holds and imported within these limits ([`Session::view_pptx_unlocked`]).
    PptxUnlocked(PathBuf, ReadLimits, Unlocking),
}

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
    /// Hide the slides from the slide show, or show them there again.
    SetHidden {
        slides: BTreeSet<usize>,
        hidden: bool,
    },
    /// Build in another document variant.
    SetVariant(VariantSelection),
    /// Change a slide's ink.
    SetInk { slide: usize, edits: Vec<InkEdit> },
    /// The writer of the PPTX file's ink ended a write.
    InkWritten,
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
    /// The ink edits answered and not yet in the file, as the thread last counted them.
    unwritten: Arc<AtomicUsize>,
    /// The writes asked of the thread that it has not finished: ink edits, hidden marks and
    /// jobs.
    asked: Arc<AtomicUsize>,
    thread: Option<JoinHandle<()>>,
}

impl<P: Send + 'static> SessionThread<P> {
    /// Starts a thread that opens `opening` measured in `fonts`, saying the deck's problems
    /// with `describe`; it reports [`Event::Opened`] first.
    pub fn start(
        opening: Opening,
        fonts: Option<Arc<AppFonts>>,
        describe: fn(&DocError) -> P,
    ) -> Result<Self, std::io::Error> {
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
            .name("slideglance-session".to_owned())
            .spawn(move || worker.run(opening, fonts, followed))?;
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

    /// Hides the slides at `slides` from the slide show (`hidden`) or shows them there again
    /// ([`Session::set_slides_hidden`]); the thread answers [`SlidesEvent::Hidden`].
    pub fn set_slides_hidden(&self, slides: BTreeSet<usize>, hidden: bool) {
        self.asked.fetch_add(1, Ordering::AcqRel);
        let _ = self.commands.send(Command::SetHidden { slides, hidden });
    }

    /// Applies `edits` to the ink of the slide at `slide` ([`Session::set_slide_ink`]); the
    /// thread answers [`SlidesEvent::Ink`].
    pub fn set_slide_ink(&self, slide: usize, edits: Vec<InkEdit>) {
        self.asked.fetch_add(1, Ordering::AcqRel);
        let _ = self.commands.send(Command::SetInk { slide, edits });
    }

    /// Runs `job` on the session in the order the commands were given: the thread answers
    /// [`Event::Done`] with `id`, and the snapshot of the build ([`Event::Built`]) when the job
    /// succeeded. The window keeps drawing the snapshot before until then.
    pub fn run(&self, id: RequestId, job: Job) {
        self.asked.fetch_add(1, Ordering::AcqRel);
        // A thread that ended takes no job, and its window is told by the events ending.
        let _ = self.commands.send(Command::Run { id, job });
    }

    /// Builds the deck in `selection` from now on ([`Session::set_variant`]); the thread answers
    /// [`Event::Variant`] and the snapshot of the build ([`Event::Built`]).
    pub fn set_variant(&self, selection: VariantSelection) {
        let _ = self.commands.send(Command::SetVariant(selection));
    }
}

impl<P> Drop for SessionThread<P> {
    fn drop(&mut self) {
        // The thread ends at the stop; a build it runs finishes first, and the window does not
        // wait for it (the handle is let go, not joined). A write is the exception: closing the
        // window or opening another presentation waits for the writes asked and not yet done and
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

    fn run(self, opening: Opening, fonts: Option<Arc<AppFonts>>, progress: Arc<BuildProgress>) {
        let opened =
            match opening {
                Opening::Folder(root) => Session::view_following(&root, fonts, Some(progress))
                    .map_err(OpenError::Session),
                Opening::Write(root) => Session::open_following(&root, fonts, Some(progress))
                    .map_err(OpenError::Session),
                Opening::Pptx(file, limits) => Session::view_pptx_following(
                    PackageOrigin::File(file),
                    &limits,
                    fonts,
                    Some(progress),
                )
                .map_err(OpenError::Doc),
                Opening::PptxUnlocked(file, limits, unlocking) => Session::view_pptx_unlocked(
                    PackageOrigin::File(file),
                    &limits,
                    &unlocking,
                    fonts,
                    Some(progress),
                )
                .map_err(OpenError::Doc),
            };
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
        session.write_ink_in_background(Arc::new(move || {
            let _ = changes.send(Command::InkWritten);
        }));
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
        // A change that reads as held (files written as the deck was read) is none.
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
                    // The session's own write (slides hidden) is no change to take.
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
                Ok(Command::SetHidden { slides, hidden }) => {
                    let result = session.set_slides_hidden(&slides, hidden);
                    self.asked.fetch_sub(1, Ordering::AcqRel);
                    let kept = result.is_ok();
                    if !self.send(
                        SlidesEvent::Hidden {
                            slides,
                            hidden,
                            result,
                        }
                        .into(),
                    ) {
                        return;
                    }
                    if kept && !self.send(Event::Built(Snapshot::take(session, self.describe))) {
                        return;
                    }
                }
                Ok(Command::SetInk { slide, edits }) => {
                    // A loss the writes left is answered before the edit that follows it.
                    session.settle_ink_writes();
                    if !self.unsaved(session) {
                        return;
                    }
                    let result = session.set_slide_ink(slide, &edits);
                    self.unwritten
                        .store(session.unwritten_ink(), Ordering::Release);
                    self.asked.fetch_sub(1, Ordering::AcqRel);
                    let kept = result.is_ok();
                    if !self.send(
                        SlidesEvent::Ink {
                            slide,
                            edits,
                            result,
                        }
                        .into(),
                    ) {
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
                Ok(Command::InkWritten) => {
                    session.settle_ink_writes();
                    self.unwritten
                        .store(session.unwritten_ink(), Ordering::Release);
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
                        // opened (viewer.md 「폴더가 없어짐」, 「PPTX 파일이 없어짐」).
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

    /// Tells the window what the background writes of the ink found: the edits the file could
    /// not take, with the build without them, and a signature the file lost; says whether the
    /// window still listens.
    fn unsaved(&self, session: &mut Session) -> bool {
        if let Some(lost) = session.take_ink_lost()
            && !(self.send(
                SlidesEvent::InkUnsaved {
                    from: lost.from,
                    reason: lost.reason,
                }
                .into(),
            ) && self.send(Event::Built(Snapshot::take(session, self.describe))))
        {
            return false;
        }
        !session.take_ink_signature_dropped() || self.send(SlidesEvent::InkSignatureDropped.into())
    }

    /// Drains the watch and builds what it reported; says whether the window still listens.
    fn take(&self, session: &mut Session) -> bool {
        match session.poll() {
            // A drain that changed nothing the deck builds from (the write lock, a gone
            // folder) still changes what the screens show of the session.
            Ok(_) => {
                let refused = matches!(
                    session
                        .take_reimport_problem()
                        .and_then(DocError::product::<DeckError>),
                    Some(DeckError::Read(PptxError::Encryption(
                        CryptoError::Integrity
                    )))
                );
                if refused
                    && let Some((file, unlocking)) = session.package_file()
                    && !self.send(SlidesEvent::Unverified { file, unlocking }.into())
                {
                    return false;
                }
                self.send(Event::Built(Snapshot::take(session, self.describe)))
            }
            Err(e) => self.send(Event::Failed(e)),
        }
    }
}
