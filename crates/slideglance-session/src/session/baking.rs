//! The corrected pictures a writing session's builds put off (`typecore_registry::Bakes`):
//! a build that would compute a picture's corrections puts a provisional picture in its place,
//! and the session computes the picture off the thread it lives on, then builds once more to take
//! it (`docs/design/viewer.md` 「세션 크레이트」 · 보정 그림의 계산).
//!
//! **What runs.** After every build the session takes what the build put off
//! (`Bakes::take_pending`). A deferred build puts off again every picture it still lacks, so a
//! build that succeeded replaces the queue of computations not yet started by its own list: a
//! correction that is no longer written is never computed. A failed build adds to the queue.
//! The queue runs on the apps' runner of long jobs (`typecore_apphost::jobs::JobRunner`), one
//! computation at a time ([`BAKE_THREADS`]); a computation is one `PendingBake::run`, which
//! reads the original through the deck's asset store and touches nothing of the session.
//!
//! **What lands.** A computation that ends calls the waker the owner gave
//! ([`Session::set_bake_waker`]); the owner then calls [`Session::poll_bakes`], which builds once
//! with no file changed when any ended. That build takes a computed picture without computing it
//! and names the slide that shows it among the drawn changes; a computation that failed, its
//! original unreadable or its picture not corrected, is that build's diagnostic, and the builds
//! after it report it without putting the picture off again until a file changes (the builder
//! remembers the failure), so nothing is run again in a loop.
//!
//! **One edit.** None of this runs in an edit's build beyond taking the list: the edit's build
//! makes one provisional picture for a correction it changed, and the computation runs apart.
//!
//! **Closing.** Dropping the session drops the runner: a computation queued never starts, one
//! running ends after its one `PendingBake::run`, and its thread with it.
//!
//! **The browser.** No thread runs there, and one computation takes seconds, so the web build
//! runs none while the deck is edited: the provisional picture (the original corrected at most
//! `typecore_registry::PREVIEW_SIZE`) is drawn, and a writer completes its copy of the deck
//! (`typecore_registry::complete_bakes`) before it writes.
//!
//! Bound: the queue holds at most one computation for each corrected picture the last build put
//! off, each a handle on the deck's asset store and no bytes of its own; one computation runs.

#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Arc, Mutex, PoisonError};

use slideglance_image::corrections::Corrections;
#[cfg(not(target_arch = "wasm32"))]
use typecore_apphost::jobs::{JobId, JobRunner, Waker};
use typecore_registry::Bakes;
#[cfg(not(target_arch = "wasm32"))]
use typecore_registry::{BakeError, PendingBake};

use super::Session;

/// How many corrected pictures are computed at once: a picture at the pixel budget holds about
/// 150 MB while it is computed and takes every core it is given.
pub const BAKE_THREADS: usize = 1;

/// A computation by what it makes: its original's deck path and the corrections.
#[cfg(not(target_arch = "wasm32"))]
type Key = (String, Corrections);

#[cfg(not(target_arch = "wasm32"))]
fn key_of(job: &PendingBake) -> Key {
    (job.original().to_string(), *job.corrections())
}

/// The computations the session runs and holds back (the desktop's; none in the browser).
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
pub(super) struct Baking {
    host: Host,
}

/// The queue, the runner and the one computation it runs.
#[cfg(not(target_arch = "wasm32"))]
struct Host {
    /// Put off and not started, in the order the last build named them.
    queued: Vec<PendingBake>,
    runner: JobRunner<(), BakeError>,
    running: Option<(JobId, Key)>,
    /// What a computation calls when it ends, read when it ends: a computation the first build
    /// started before its owner gave one calls the one given since.
    waker: Arc<Mutex<Option<Waker>>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for Host {
    fn default() -> Self {
        Host {
            queued: Vec::new(),
            runner: JobRunner::new(BAKE_THREADS),
            running: None,
            waker: Arc::default(),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Host {
    /// Takes what a build put off: `succeeded` when the build succeeded.
    fn take(&mut self, jobs: Vec<PendingBake>, succeeded: bool) {
        let running = self.running.as_ref().map(|(_, key)| key.clone());
        let wanted: Vec<PendingBake> = jobs
            .into_iter()
            .filter(|job| running.as_ref() != Some(&key_of(job)))
            .collect();
        if succeeded {
            self.queued = wanted;
        } else {
            for job in wanted {
                if !self.queued.iter().any(|q| key_of(q) == key_of(&job)) {
                    self.queued.push(job);
                }
            }
        }
    }

    /// Starts the next computation queued when none runs.
    fn start_next(&mut self) {
        while self.running.is_none() && !self.queued.is_empty() {
            let job = self.queued.remove(0);
            let key = key_of(&job);
            let given = Arc::clone(&self.waker);
            let wake: Waker = Arc::new(move || {
                let waker = given.lock().unwrap_or_else(PoisonError::into_inner).clone();
                if let Some(wake) = waker {
                    wake();
                }
            });
            let started = self
                .runner
                .start(wake, "slideglance-bake", 1, move |control| {
                    if control.cancelled() {
                        return Ok(());
                    }
                    job.run()
                });
            match started {
                Ok(id) => self.running = Some((id, key)),
                // The system gave no thread: the picture stays provisional until a writer
                // completes the deck.
                Err(e) => log::warn!("a corrected picture is not computed now: {e:?}"),
            }
        }
    }

    /// Reads the computations that ended since the last look: whether one did.
    fn ended(&mut self) -> bool {
        let mut any = false;
        for (id, _) in self.runner.poll() {
            if self
                .running
                .as_ref()
                .is_none_or(|(running, _)| *running != id)
            {
                continue;
            }
            any = true;
            self.running = None;
        }
        any
    }

    fn holds(&self, key: &Key) -> bool {
        self.running.as_ref().is_some_and(|(_, k)| k == key)
            || self.queued.iter().any(|q| &key_of(q) == key)
    }

    fn idle(&self) -> bool {
        self.running.is_none() && self.queued.is_empty()
    }
}

impl Session {
    /// Takes what the build just made put off: queued and started on the desktop, dropped in
    /// the browser, where no thread computes it (the module's 「The browser」).
    pub(super) fn take_bakes(&mut self, succeeded: bool) {
        let jobs = self
            .memo
            .bakes()
            .map(|bakes| bakes.take_pending())
            .unwrap_or_default();
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.baking.host.take(jobs, succeeded);
            self.baking.host.start_next();
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = succeeded;
            drop(jobs);
        }
    }

    /// Gives the computations of corrected pictures the call that asks the session's owner to
    /// look at them ([`Session::poll_bakes`]); each calls it, from its own thread, when it ends.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_bake_waker(&mut self, waker: Waker) {
        *self
            .baking
            .host
            .waker
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(waker);
    }

    /// Reads the computations of corrected pictures that ended: when one did, builds once with
    /// no file changed, which takes each computed picture (or reports why it failed) and names
    /// the slides that show it among the drawn changes, and starts the next. `true` when it
    /// built. Nothing ends in the browser, where none runs.
    pub fn poll_bakes(&mut self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if self.baking.host.ended() {
            self.build();
            self.baking.host.start_next();
            return true;
        }
        false
    }

    /// Whether the corrected picture of the deck file `original` with `corrections` waits to be
    /// computed or is being computed: the build shows its provisional picture meanwhile. Never in
    /// the browser, where the provisional picture stays.
    #[must_use]
    pub fn baking(&self, original: &str, corrections: &Corrections) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return self
            .baking
            .host
            .holds(&(original.to_string(), *corrections));
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (original, corrections);
            false
        }
    }

    /// Whether no corrected picture waits to be computed or is being computed.
    #[must_use]
    pub fn bakes_idle(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return self.baking.host.idle();
        #[cfg(target_arch = "wasm32")]
        true
    }

    /// The corrected pictures the session's builds computed and put off, for a writer that
    /// completes its copy of the deck (`typecore_registry::complete_bakes`) on its own thread;
    /// `None` where the product corrects no picture.
    #[must_use]
    pub fn bakes(&self) -> Option<&Bakes> {
        self.memo.bakes()
    }
}
