//! What the show reads from the device it runs on (viewer.md 「화면 원칙」, the panels' one
//! platform module): the time a stroke is kept with.

#[cfg(not(target_arch = "wasm32"))]
use std::time::{SystemTime, UNIX_EPOCH};
#[cfg(target_arch = "wasm32")]
use web_time::{SystemTime, UNIX_EPOCH};

/// The time now, in milliseconds since the Unix epoch (UTC): what a stroke is kept with.
#[must_use]
pub fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| (d.as_secs_f64() * 1000.0).floor())
}
