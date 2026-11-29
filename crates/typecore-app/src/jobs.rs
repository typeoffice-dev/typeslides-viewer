//! An app's long jobs (an export, a font fetch) on the runner of `typecore-apphost`: here the
//! runner is given the window it wakes.

use std::sync::Arc;

use egui::Context;

pub use typecore_apphost::jobs::{
    JobControl, JobEnd, JobId, JobProgress, JobRunner, JobStartError, POLL_INTERVAL, Waker,
};

/// What a thread calls to ask for a frame of the window `ctx` draws this frame. A thread
/// outside the frame cannot name the window itself (egui answers the app's first window then),
/// so the window's viewport is taken while the frame runs; with several windows open, only the
/// window whose session or job woke is drawn again.
pub fn wake_window(ctx: &Context) -> impl Fn() + Send + Sync + 'static {
    let viewport = ctx.viewport_id();
    let ctx = ctx.clone();
    move || ctx.request_repaint_of(viewport)
}

/// What a job started in the frame of `ctx` calls to ask that window for a frame
/// ([`JobRunner::start`]).
pub fn waker(ctx: &Context) -> Waker {
    Arc::new(wake_window(ctx))
}

/// Reads the end of every job of `jobs` that ended ([`JobRunner::poll`]); while jobs still
/// run, asks the window for another look within [`POLL_INTERVAL`].
pub fn poll<T: Send + 'static, E: Send + 'static>(
    jobs: &mut JobRunner<T, E>,
    ctx: &Context,
) -> Vec<(JobId, JobEnd<T, E>)> {
    let ended = jobs.poll();
    if !jobs.is_empty() {
        ctx.request_repaint_after(POLL_INTERVAL);
    }
    ended
}
