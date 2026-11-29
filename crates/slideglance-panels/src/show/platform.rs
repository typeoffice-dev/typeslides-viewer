//! What the show reads from the device it runs on (viewer.md 「화면 원칙」, the panels' one
//! platform module): the time a stroke is kept with, the time of day a show starts at, today's
//! date a repair writes, the kinds of file a media host plays, and whether it draws a video's
//! captions itself.

use std::collections::BTreeMap;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::time::{SystemTime, UNIX_EPOCH};

use slideglance_playback::Cues;
#[cfg(target_arch = "wasm32")]
use web_time::{SystemTime, UNIX_EPOCH};

use typecore_panels::web_address::WebAddress;

/// The time now, in milliseconds since the Unix epoch (UTC): what a stroke is kept with.
#[must_use]
pub fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| (d.as_secs_f64() * 1000.0).floor())
}

/// The seconds since midnight on the system's clock in the system's time zone.
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub fn system_time_of_day() -> Option<u32> {
    let now = jiff::Zoned::now();
    let t = now.time();
    Some(
        u32::from(t.hour().unsigned_abs()) * 3600
            + u32::from(t.minute().unsigned_abs()) * 60
            + u32::from(t.second().unsigned_abs()),
    )
}

/// The browser shows no presenter view.
#[cfg(target_arch = "wasm32")]
#[must_use]
pub fn system_time_of_day() -> Option<u32> {
    None
}

/// Today on the system's clock in the system's time zone: the year, the month (1 to 12) and the
/// day (1 to 31).
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub fn system_date() -> Option<(i32, u8, u8)> {
    let today = jiff::Zoned::now().date();
    Some((
        i32::from(today.year()),
        u8::try_from(today.month()).ok()?,
        u8::try_from(today.day()).ok()?,
    ))
}

/// A browser build reads no system clock for a date.
#[cfg(target_arch = "wasm32")]
#[must_use]
pub fn system_date() -> Option<(i32, u8, u8)> {
    None
}

/// A media file as the media host receives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MediaFile {
    /// A file of the deck: its name (the last part of its deck path) and its bytes.
    Bytes { name: String, bytes: Arc<[u8]> },
    /// A linked file on this computer, checked.
    #[cfg(not(target_arch = "wasm32"))]
    Path(PathBuf),
    /// An address on the web (`http`, `https`): an online video, checked and written out again.
    Web(WebAddress),
}

/// Whether the media host draws a video's captions itself: the browser's media elements do;
/// the system player on the desktop does not, so the show draws them.
pub(crate) const HOST_DRAWS_CAPTIONS: bool = cfg!(target_arch = "wasm32");

/// The caption tracks the show read, by deck path.
pub(crate) type CaptionTracks = BTreeMap<String, Cues>;
