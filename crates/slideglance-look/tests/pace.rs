//! The pace of what moves (`slideglance_look::pace`): the next frame is asked for one display
//! interval after the frame began, never at once, at the rate the app told, and at 60 frames a
//! second when it told none.

use std::time::Duration;

use egui::{Context, RawInput, ViewportId};
use slideglance_look::pace::{
    FALLBACK_INTERVAL, LEAST_WAIT, ask_next_frame, display_interval, frame_begins, interval_of,
};

/// The delay the pass `pass` asks the context's next frame after, read from the pass's output
/// once a context's first passes (which ask for more at once while their fonts settle) are over.
fn asked(mut pass: impl FnMut(&Context)) -> Duration {
    let ctx = Context::default();
    let mut delay = Duration::MAX;
    for settled in [false, false, false, true] {
        let mut output = ctx.run_pass(RawInput::default(), |ctx| {
            if settled {
                pass(ctx);
            }
        });
        // The font atlas the passes make is no texture of a painter here.
        output.textures_delta.clear();
        delay = output.viewport_output[&ViewportId::ROOT].repaint_delay;
    }
    delay
}

#[test]
fn a_display_rate_gives_its_interval() {
    assert_eq!(interval_of(0), None);
    let sixty = interval_of(60_000).unwrap();
    assert!((sixty.as_secs_f64() - 1.0 / 60.0).abs() < 1e-9, "{sixty:?}");
    let fast = interval_of(120_000).unwrap();
    assert!((fast.as_secs_f64() - 1.0 / 120.0).abs() < 1e-9, "{fast:?}");
}

#[test]
fn the_next_frame_waits_for_the_display_and_never_comes_at_once() {
    // A 120 Hz display: the next frame within one interval of the frame's start, not at once.
    let delay = asked(|ctx| {
        frame_begins(ctx, Some(120_000));
        assert_eq!(display_interval(ctx), interval_of(120_000).unwrap());
        ask_next_frame(ctx);
    });
    assert!(delay >= LEAST_WAIT, "{delay:?}");
    assert!(delay <= interval_of(120_000).unwrap(), "{delay:?}");
    // A display that reports no rate is paced at 60 frames a second.
    let delay = asked(|ctx| {
        frame_begins(ctx, None);
        assert_eq!(display_interval(ctx), FALLBACK_INTERVAL);
        ask_next_frame(ctx);
    });
    assert!(
        delay >= LEAST_WAIT && delay <= FALLBACK_INTERVAL,
        "{delay:?}"
    );
    // A context no app told a frame's start of waits one whole fallback interval.
    assert_eq!(asked(ask_next_frame), FALLBACK_INTERVAL);
}

#[test]
fn a_frame_slower_than_the_interval_still_leaves_the_loop_a_wait() {
    let delay = asked(|ctx| {
        frame_begins(ctx, Some(240_000));
        std::thread::sleep(Duration::from_millis(10));
        ask_next_frame(ctx);
    });
    assert_eq!(delay, LEAST_WAIT);
}
