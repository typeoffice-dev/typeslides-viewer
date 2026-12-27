//! The writes of a slide's ink into the PPTX file a session views, made on a thread of their
//! own.
//!
//! Writing the ink of a package reads the whole file and writes it again beside itself, so its
//! time grows with the file, not with the stroke. The session applies an ink edit to its
//! sources and builds the slide at once, and queues the edit's change of the package here. The
//! thread writes what waits as one write: the edits of the queue, in the order they were made,
//! applied slide by slide to the file as it is on disk, and the file renamed into its place
//! once. One write is in flight at a time; the edits that come while it runs wait for the next.
//!
//! A write that fails drops every edit queued behind it and refuses what comes until the
//! session has rolled its sources back ([`PackageWriter::reset`]): an edit made on top of one
//! that was not written cannot be written either. The session says which edits those were by
//! their tickets ([`Outcome::Failed`]).
//!
//! Bound: the edits not yet written, and the outcomes the session has not read; the session
//! reads them after every edit it makes and when the thread says a write ended.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use typecore_doc::write_by_rename;
use typecore_package::ReadLimits;
use typeslides_pptx::{InkPartEdit, SlideId, set_slide_ink};

use super::SaveClock;
use crate::SlidesError;
use typecore_session::SessionError;
use typecore_session::Waker;
use typecore_session::{Own, Stamp};

/// The change of the package one ink edit makes.
#[derive(Debug)]
pub(super) struct Pending {
    /// The edit's ticket: the order the session made it in.
    pub(super) ticket: u64,
    pub(super) slide: SlideId,
    pub(super) edits: Vec<InkPartEdit>,
}

/// How a write ended.
#[derive(Debug)]
pub(super) enum Outcome {
    /// The edits up to this ticket are in the file; `signature_dropped` when writing them
    /// dropped the digital signature the file carried.
    Written {
        ticket: u64,
        signature_dropped: bool,
    },
    /// The write that began with this ticket failed: it and every edit made after it are not
    /// in the file.
    Failed { first: u64, error: SessionError },
}

struct State {
    queue: Vec<Pending>,
    /// Whether the thread holds a write.
    writing: bool,
    outcomes: Vec<Outcome>,
    /// After a failed write: what comes is dropped until [`PackageWriter::reset`].
    refusing: bool,
    stop: bool,
}

struct Shared {
    state: Mutex<State>,
    /// The thread waits on it for an edit or the stop.
    work: Condvar,
    /// A caller waits on it for the queue to be written.
    idle: Condvar,
    file: PathBuf,
    limits: ReadLimits,
    own: Own,
    /// The app's clock, read as each write is made.
    clock: Option<SaveClock>,
    /// Called, with no lock held, after each write.
    done: Waker,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The thread that writes a PPTX file's ink, and its queue.
pub(super) struct PackageWriter {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl PackageWriter {
    /// Starts the thread for `file`, read within `limits`. `own` takes the stamp of the file
    /// after each write; `clock` gives the time a write says the file was saved at; `done` is
    /// called after each write ended.
    pub(super) fn start(
        file: PathBuf,
        limits: ReadLimits,
        own: Own,
        clock: Option<SaveClock>,
        done: Waker,
    ) -> std::io::Result<Self> {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                queue: Vec::new(),
                writing: false,
                outcomes: Vec::new(),
                refusing: false,
                stop: false,
            }),
            work: Condvar::new(),
            idle: Condvar::new(),
            file,
            limits,
            own,
            clock,
            done,
        });
        let thread = std::thread::Builder::new()
            .name("typeslides-ink-writer".to_owned())
            .spawn({
                let shared = Arc::clone(&shared);
                move || run(&shared)
            })?;
        Ok(PackageWriter {
            shared,
            thread: Some(thread),
        })
    }

    /// Queues `pending` for the next write. After a write failed, the edit is dropped: the
    /// outcome that tells the session says every edit from its first ticket on is lost.
    pub(super) fn submit(&self, pending: Pending) {
        let mut state = self.shared.lock();
        if state.refusing || state.stop {
            return;
        }
        state.queue.push(pending);
        self.shared.work.notify_one();
    }

    /// Takes the outcomes of the writes that ended since the last call.
    pub(super) fn outcomes(&self) -> Vec<Outcome> {
        std::mem::take(&mut self.shared.lock().outcomes)
    }

    /// Waits until everything queued is written or dropped.
    pub(super) fn flush(&self) {
        let mut state = self.shared.lock();
        while state.writing || !state.queue.is_empty() {
            state = self
                .shared
                .idle
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Takes edits again after the session rolled back what a failed write left unwritten.
    pub(super) fn reset(&self) {
        self.shared.lock().refusing = false;
    }
}

impl Drop for PackageWriter {
    fn drop(&mut self) {
        // The thread writes what waits before it ends, so a session that closes leaves the
        // file with the edits it answered.
        self.shared.lock().stop = true;
        self.shared.work.notify_all();
        if let Some(thread) = self.thread.take() {
            // A thread that panicked has nothing left to write.
            let _ = thread.join();
        }
    }
}

fn run(shared: &Shared) {
    let mut state = shared.lock();
    loop {
        while state.queue.is_empty() && !state.stop {
            state = shared
                .work
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
        if state.queue.is_empty() {
            return;
        }
        let batch = std::mem::take(&mut state.queue);
        state.writing = true;
        drop(state);
        let first = batch.first().map_or(0, |p| p.ticket);
        let last = batch.last().map_or(0, |p| p.ticket);
        let written = write(shared, &batch);
        state = shared.lock();
        state.writing = false;
        match written {
            Ok(signature_dropped) => state.outcomes.push(Outcome::Written {
                ticket: last,
                signature_dropped,
            }),
            Err(error) => {
                state.refusing = true;
                state.queue.clear();
                state.outcomes.push(Outcome::Failed { first, error });
            }
        }
        shared.idle.notify_all();
        drop(state);
        (shared.done)();
        state = shared.lock();
    }
}

/// Writes `batch` into the file: each slide's edits, in order, applied to the file as it is
/// on disk, then the file renamed into its place and its stamp kept. Says whether that dropped
/// a digital signature.
fn write(shared: &Shared, batch: &[Pending]) -> Result<bool, SessionError> {
    let io = |error| SessionError::Io {
        path: shared.file.clone(),
        error,
    };
    let bytes = std::fs::read(&shared.file).map_err(io)?;
    let mut by_slide: BTreeMap<SlideId, Vec<InkPartEdit>> = BTreeMap::new();
    for pending in batch {
        by_slide
            .entry(pending.slide)
            .or_default()
            .extend(pending.edits.iter().cloned());
    }
    let at = shared.clock.and_then(|now| now());
    let mut written = bytes.clone();
    let mut signature_dropped = false;
    for (slide, edits) in &by_slide {
        let next = set_slide_ink(&written, *slide, edits, &shared.limits, at)
            .map_err(SlidesError::InkPackage)?;
        signature_dropped |= !next.warnings.is_empty();
        written = next.bytes;
    }
    if written == bytes {
        return Ok(false);
    }
    // The lock is held from the rename to the stamp, so the session never compares the file
    // with the stamp of the write before.
    let mut own = shared.own.lock();
    write_by_rename(&shared.file, &written).map_err(io)?;
    // A file the stamp cannot be read of reads as changed from outside, which is imported
    // again, not lost.
    *own = Stamp::of(&shared.file).ok();
    Ok(signature_dropped)
}
