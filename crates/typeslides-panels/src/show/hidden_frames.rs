//! The frames of a show's window that a video hides (viewer.md 「미디어」). A system player that plays
//! a video over the show's only display hides the show's window as the window of another app does,
//! and the system asks a hidden window for no frame. The show runs its frames all the same, for its
//! keys, its time and what became of the video, but only as often as those need: each frame asks for
//! the next one, and the app's logic, which runs for a hidden window too, gives it when it is due.

use std::time::{Duration, Instant};

use egui::{Context, Id, ViewportCommand, ViewportId};

/// How far apart the frames of a hidden window stand. A key pressed over the video waits at most
/// this long.
const APART: Duration = Duration::from_millis(100);

/// The frames asked for and given, kept in the context the app's windows share.
#[derive(Clone, Copy, Default)]
struct HiddenFrames {
    /// The window whose last frame asked for the next one.
    asked: Option<ViewportId>,
    /// When the last one was given.
    given: Option<Instant>,
}

fn kept() -> Id {
    Id::unique("typeslides-show-hidden-frames")
}

/// Asks for one more frame of the window being drawn, whether it is hidden or not.
/// [`give_hidden_frames`] gives it.
pub(super) fn ask_hidden_frame(ctx: &Context) {
    let window = ctx.viewport_id();
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<HiddenFrames>(kept()).asked = Some(window);
    });
    ctx.request_repaint_after_for(APART, ViewportId::ROOT);
}

/// Gives the hidden window of a show the frame it asked for once it is due at `now`. An app whose
/// media host hides the show ([`super::MediaHost::hides_show`]) calls this in the logic of its first
/// window. Asking the system for a frame draws it at once, so a frame that asked by itself would
/// keep a processor busy for as long as the video plays.
pub fn give_hidden_frames(ctx: &Context, now: Instant) {
    let frames: HiddenFrames = ctx.data(|d| d.get_temp(kept())).unwrap_or_default();
    let Some(window) = frames.asked else {
        return;
    };
    let rest = frames.given.map_or(Duration::ZERO, |given| {
        APART.saturating_sub(now.saturating_duration_since(given))
    });
    if !rest.is_zero() {
        ctx.request_repaint_after_for(rest, ViewportId::ROOT);
        return;
    }
    ctx.data_mut(|d| {
        d.insert_temp(
            kept(),
            HiddenFrames {
                asked: None,
                given: Some(now),
            },
        );
    });
    ctx.send_viewport_cmd_to(window, ViewportCommand::RequestPaintWhileHidden);
}
