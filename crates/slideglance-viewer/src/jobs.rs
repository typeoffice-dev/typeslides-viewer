//! The one runner for the viewer's long jobs: a PDF export, and later a build, a font fetch or
//! a `.pptx` import. A job runs on its own thread, so the UI thread never waits for it; it
//! reports how far it is, which the status line shows; it stops at its next check when the
//! viewer cancels it; and its end is read by the UI thread, which says it in the message bar.
//!
//! A job holds nothing of the viewer: the work is a closure over what it needs, an owned copy
//! of the deck for an export, so an edit that arrives meanwhile is taken by the session as
//! always and costs the job nothing.
//!
//! The runner is bounded: it holds at most `capacity` jobs, each as one entry (one thread, one
//! progress counter, one cancel flag, one answer channel) that is released when its end is
//! read or when the job is cancelled. A job dropped before its end is cancelled, so no
//! thread outlives the viewer that asked for it for longer than one step of its work.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use egui::Context;

use crate::wake_window;

/// How often running jobs are looked at while the window is otherwise idle.
const POLL_INTERVAL: Duration = Duration::from_millis(100);

/// Names one job of a [`JobRunner`] until its end is read or it is cancelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct JobId(u64);

/// How far a running job is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobProgress {
    /// Steps done.
    pub done: usize,
    /// Steps the job has in all.
    pub total: usize,
}

/// What a job's closure holds to report to the runner and to see a cancel.
pub struct JobControl {
    progress: Arc<AtomicUsize>,
    cancel: Arc<AtomicBool>,
    /// Asks the window that started the job for a frame.
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl JobControl {
    /// Tells the runner `done` steps are done and asks the window to draw the new progress.
    pub fn report(&self, done: usize) {
        self.progress.store(done, Ordering::Relaxed);
        (self.wake)();
    }

    /// Whether the viewer cancelled the job; the job ends at its next check.
    #[must_use]
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// [`JobControl::report`], then whether the job goes on.
    #[must_use]
    pub fn step(&self, done: usize) -> bool {
        self.report(done);
        !self.cancelled()
    }
}

/// How a job ended, as [`JobRunner::poll`] reads it.
#[derive(Debug, PartialEq, Eq)]
pub enum JobEnd<T, E> {
    /// The job's closure returned its result.
    Done(T),
    /// The job's closure returned its failure.
    Failed(E),
    /// The thread ended without an answer (the closure panicked).
    Interrupted,
}

/// Why a job did not start.
#[derive(Debug)]
pub enum JobStartError {
    /// The runner already holds `capacity` jobs.
    Full,
    /// The system gave no thread.
    Thread(io::Error),
}

struct Entry<T, E> {
    id: JobId,
    total: usize,
    progress: Arc<AtomicUsize>,
    cancel: Arc<AtomicBool>,
    answer: Receiver<Result<T, E>>,
}

impl<T, E> Drop for Entry<T, E> {
    /// An entry released before its answer stops its job at the next check.
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// Runs jobs of one kind off the UI thread: `T` is what a job makes and `E` why it failed.
pub struct JobRunner<T, E> {
    capacity: usize,
    next: u64,
    entries: Vec<Entry<T, E>>,
}

impl<T: Send + 'static, E: Send + 'static> JobRunner<T, E> {
    /// A runner that holds at most `capacity` jobs at once.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        JobRunner {
            capacity,
            next: 0,
            entries: Vec::with_capacity(capacity),
        }
    }

    /// Starts `work` on a thread named `name`, with `total` steps to report. The window is
    /// asked to draw again when the job reports and when it ends.
    ///
    /// # Errors
    ///
    /// [`JobStartError::Full`] at capacity, [`JobStartError::Thread`] when the thread cannot
    /// start; neither leaves an entry.
    pub fn start<F>(
        &mut self,
        ctx: &Context,
        name: &str,
        total: usize,
        work: F,
    ) -> Result<JobId, JobStartError>
    where
        F: FnOnce(&JobControl) -> Result<T, E> + Send + 'static,
    {
        if self.entries.len() >= self.capacity {
            return Err(JobStartError::Full);
        }
        let progress = Arc::new(AtomicUsize::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let (send, answer) = mpsc::channel();
        let control = JobControl {
            progress: Arc::clone(&progress),
            cancel: Arc::clone(&cancel),
            wake: Arc::new(wake_window(ctx)),
        };
        std::thread::Builder::new()
            .name(name.to_string())
            .spawn(move || {
                let end = work(&control);
                // The window may be gone: nobody reads the answer then.
                let _ = send.send(end);
                (control.wake)();
            })
            .map_err(JobStartError::Thread)?;
        let id = JobId(self.next);
        self.next += 1;
        self.entries.push(Entry {
            id,
            total,
            progress,
            cancel,
            answer,
        });
        Ok(id)
    }

    /// How far the job is, or `None` once its end was read or it was cancelled.
    #[must_use]
    pub fn progress(&self, id: JobId) -> Option<JobProgress> {
        let entry = self.entries.iter().find(|e| e.id == id)?;
        Some(JobProgress {
            done: entry.progress.load(Ordering::Relaxed).min(entry.total),
            total: entry.total,
        })
    }

    /// Cancels the job and releases its entry; its answer is never read.
    pub fn cancel(&mut self, id: JobId) {
        self.entries.retain(|e| e.id != id);
    }

    /// Cancels every job.
    pub fn cancel_all(&mut self) {
        self.entries.clear();
    }

    /// How many jobs run.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no job runs.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Reads the end of every job that ended and releases its entry; while jobs still run,
    /// asks the window for another look shortly.
    pub fn poll(&mut self, ctx: &Context) -> Vec<(JobId, JobEnd<T, E>)> {
        let mut ended = Vec::new();
        self.entries.retain(|entry| match entry.answer.try_recv() {
            Ok(Ok(made)) => {
                ended.push((entry.id, JobEnd::Done(made)));
                false
            }
            Ok(Err(why)) => {
                ended.push((entry.id, JobEnd::Failed(why)));
                false
            }
            Err(TryRecvError::Disconnected) => {
                ended.push((entry.id, JobEnd::Interrupted));
                false
            }
            Err(TryRecvError::Empty) => true,
        });
        if !self.entries.is_empty() {
            ctx.request_repaint_after(POLL_INTERVAL);
        }
        ended
    }
}

#[cfg(test)]
mod tests;
