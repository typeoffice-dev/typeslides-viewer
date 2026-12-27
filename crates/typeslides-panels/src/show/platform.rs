//! What the show reads from the device it runs on (viewer.md 「화면 원칙」, the presentation
//! panels' one platform module): the time a stroke is kept with, the time of day a show starts
//! at and the seed of its `rand`, the kinds of file a media host plays, and whether it draws a video's captions itself.

use std::collections::BTreeMap;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::time::{SystemTime, UNIX_EPOCH};

use jiff::Timestamp;
#[cfg(not(target_arch = "wasm32"))]
use jiff::ZonedDateTime;
use jiff::tz::TimeZone;

use typeslides_playback::Cues;
use typeslides_pptx::SavedAt;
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

/// The time now in UTC, which a presentation the apps save or export says it was saved at
/// (model.md 「저장 시각」); `None` for a clock no package can state the time of.
#[must_use]
pub fn saved_now() -> Option<SavedAt> {
    let now = Timestamp::now().to_zoned_datetime(TimeZone::UTC).datetime();
    let small = |n: i8| u8::try_from(n).ok();
    SavedAt::new(
        (
            u16::try_from(now.year()).ok()?,
            small(now.month())?,
            small(now.day())?,
        ),
        (
            small(now.hour())?,
            small(now.minute())?,
            small(now.second())?,
        ),
    )
}

/// A seed for a show's `rand`, other in every show: the time now in microseconds since the
/// Unix epoch.
#[must_use]
pub fn show_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_micros()).unwrap_or(u64::MAX))
}

/// The seconds since midnight on the system's clock in the system's time zone.
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub fn system_time_of_day() -> Option<u32> {
    let now = ZonedDateTime::now();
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
