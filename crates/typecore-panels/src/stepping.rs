//! A build run between the frames of a window that has no thread to spare (a browser page): the
//! build is a future the session makes in steps, and each frame gives it [`STEP_BUDGET`] of
//! them ([`IDLE_STEP_BUDGET`] while the window gets no input), the rest of the frame left to
//! drawing. The steps are the build run at once, so what it makes is the same. Both apps build a
//! presentation a link plays in a browser this way.
//!
//! Bound: nothing is kept; the caller holds the build.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

use egui::Context;
use typecore_registry::steps::step;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

/// The time a frame gives the build: half a 60 Hz frame, the rest left to drawing.
pub const STEP_BUDGET: Duration = Duration::from_millis(8);

/// The time a frame gives the build while the window gets no input.
pub const IDLE_STEP_BUDGET: Duration = Duration::from_millis(32);

/// Steps `build` for the time a frame gives a build ([`completion_budget`]); what it ended with,
/// or `None` while it goes on.
pub fn step_for_a_frame<T>(
    build: Pin<&mut (dyn Future<Output = T> + '_)>,
    ctx: &Context,
) -> Option<T> {
    let until = Instant::now() + completion_budget(ctx);
    let mut build = build;
    loop {
        if let Some(ended) = step(build.as_mut()) {
            return Some(ended);
        }
        if Instant::now() >= until {
            return None;
        }
    }
}

/// The time a frame gives a presentation's build: [`STEP_BUDGET`], more while the person gives
/// the window no input.
#[must_use]
pub fn completion_budget(ctx: &Context) -> Duration {
    let idle = ctx.input(|i| i.events.is_empty() && !i.pointer.is_moving());
    if idle { IDLE_STEP_BUDGET } else { STEP_BUDGET }
}
