//! The pace of what moves on a screen: a slide show's transitions and animations, the play of a
//! slide's effects, a replay of ink, the drawing of pictures ahead. Each asks for its next frame
//! through [`ask_next_frame`], one refresh interval of the display after the frame it drew
//! began, never at once.
//!
//! **Why not at once.** A frame asked for at once is painted in the very next pass of the
//! platform's event loop, and the paint waits there for the display to take a picture. The loop
//! then runs no other work between frames: on macOS it answers one accessibility request per
//! pass, so a screen reader reading the window while something moves waited until it stopped.
//! A frame asked for one interval later lets the loop sleep between frames and answer what
//! waits, while a moving picture still gets one frame for every picture the display takes.
//!
//! **The interval.** The app tells the look, at the start of each frame ([`frame_begins`]), the
//! refresh rate of the display its window stands on, as the platform reports it (winit's
//! `MonitorHandle::refresh_rate_millihertz`, which eframe's `Frame::winit_window` reaches). A
//! display that reports no rate, and a context no app told (a test), is paced at 60 frames a
//! second ([`FALLBACK_INTERVAL`]). In a browser the page's animation frames already come at the
//! display's pace, so [`ask_next_frame`] asks for the next one at once there.
//!
//! **One frame.** Telling the rate and asking for a frame write one small value into the
//! context's memory; nothing grows with the deck or with time.

use std::time::Duration;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

use egui::{Context, Id};

/// The interval a display that reports no refresh rate is paced at: 60 frames a second.
pub const FALLBACK_INTERVAL: Duration = Duration::from_nanos(16_666_667);

/// The shortest wait before a frame asked for: a frame that took longer than the interval to
/// make still leaves the event loop this long for its other work.
pub const LEAST_WAIT: Duration = Duration::from_millis(2);

/// What the app told of the frame under way.
#[derive(Clone, Copy, Debug)]
struct Pace {
    interval: Duration,
    #[cfg(not(target_arch = "wasm32"))]
    began: Instant,
}

fn pace_id() -> Id {
    Id::unique("slideglance-look pace")
}

/// The refresh interval of a display refreshing `millihertz` times a thousand seconds;
/// `None` for a rate of 0 (none reported).
#[must_use]
pub fn interval_of(millihertz: u32) -> Option<Duration> {
    (millihertz > 0).then(|| Duration::from_secs_f64(1000.0 / f64::from(millihertz)))
}

/// Tells the look that a frame begins now, on a display refreshing `millihertz` times a thousand
/// seconds (`None` when the platform reports no rate). The app calls it at the start of every
/// frame of its window.
pub fn frame_begins(ctx: &Context, millihertz: Option<u32>) {
    let pace = Pace {
        interval: millihertz
            .and_then(interval_of)
            .unwrap_or(FALLBACK_INTERVAL),
        #[cfg(not(target_arch = "wasm32"))]
        began: Instant::now(),
    };
    ctx.data_mut(|d| d.insert_temp(pace_id(), pace));
}

/// The refresh interval of the display the window stands on, [`FALLBACK_INTERVAL`] when the app
/// told none.
#[must_use]
pub fn display_interval(ctx: &Context) -> Duration {
    ctx.data(|d| d.get_temp::<Pace>(pace_id()))
        .map_or(FALLBACK_INTERVAL, |p| p.interval)
}

/// How long to wait before the next frame of something that moves: the rest of the display's
/// interval since the frame under way began, at least [`LEAST_WAIT`]; one whole interval when
/// the app told no frame's start.
#[must_use]
pub fn next_frame_in(ctx: &Context) -> Duration {
    let Some(pace) = ctx.data(|d| d.get_temp::<Pace>(pace_id())) else {
        return FALLBACK_INTERVAL;
    };
    #[cfg(not(target_arch = "wasm32"))]
    let left = pace.interval.saturating_sub(pace.began.elapsed());
    #[cfg(target_arch = "wasm32")]
    let left = pace.interval;
    left.max(LEAST_WAIT)
}

/// Asks for the next frame of something that moves (see the module): on the desktop after
/// [`next_frame_in`], in a browser at the page's next animation frame.
pub fn ask_next_frame(ctx: &Context) {
    #[cfg(not(target_arch = "wasm32"))]
    ctx.request_repaint_after(next_frame_in(ctx));
    #[cfg(target_arch = "wasm32")]
    ctx.request_repaint();
}
