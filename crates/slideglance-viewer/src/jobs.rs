//! The viewer's long jobs (a PDF export, a font fetch) on the runner of `slideglance-apphost`,
//! which the editor uses too: here the runner is given the window it wakes.

use std::sync::Arc;

use egui::Context;

pub use slideglance_apphost::jobs::{
    JobControl, JobEnd, JobId, JobProgress, JobRunner, JobStartError, POLL_INTERVAL, Waker,
};

use crate::wake_window;

/// What a job started in the frame of `ctx` calls to ask that window for a frame
/// ([`JobRunner::start`]).
pub(crate) fn waker(ctx: &Context) -> Waker {
    Arc::new(wake_window(ctx))
}

/// Reads the end of every job of `jobs` that ended ([`JobRunner::poll`]); while jobs still
/// run, asks the window for another look within [`POLL_INTERVAL`].
pub(crate) fn poll<T: Send + 'static, E: Send + 'static>(
    jobs: &mut JobRunner<T, E>,
    ctx: &Context,
) -> Vec<(JobId, JobEnd<T, E>)> {
    let ended = jobs.poll();
    if !jobs.is_empty() {
        ctx.request_repaint_after(POLL_INTERVAL);
    }
    ended
}
