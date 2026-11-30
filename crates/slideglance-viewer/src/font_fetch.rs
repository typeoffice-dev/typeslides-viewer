//! The viewer's side of fetching a font group (viewer.md 「글꼴」, plan 04 D11): the fetching
//! itself is the shared app's ([`typecore_app::font_fetch`]); the viewer names what it does once
//! the groups it fetched for have arrived ([`After`]) and gives a failure its sentence.

use typecore_app::font_fetch::{self, FetchFailure};
use typecore_l10n::Message;

use crate::commands::Command;
use crate::keys;

/// What the viewer does once the groups it fetches for have arrived (「받고 시작」 ·
/// 「받고 내보내기」).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    /// Starts the show the way the command does.
    Show(Command),
    /// Opens the PDF export.
    Pdf,
}

/// How the desktop's font requests name the viewer.
pub const FONT_USER_AGENT: &str = concat!("SlideGlance-Viewer/", env!("CARGO_PKG_VERSION"));

/// The viewer's font fetching.
pub type FontDownloads = font_fetch::FontDownloads<After>;

/// The reason the failure bar gives (viewer.md 「글꼴」 글꼴을 받지 못함).
#[must_use]
pub fn fetch_reason(failure: FetchFailure) -> Message {
    Message::from(match failure {
        FetchFailure::Missing => keys::VIEWER_REASON_DOWNLOAD_MISSING,
        FetchFailure::Network => keys::VIEWER_REASON_DOWNLOAD,
        FetchFailure::Corrupt => keys::VIEWER_REASON_DOWNLOAD_CORRUPT,
        FetchFailure::Write => keys::VIEWER_REASON_WRITE,
    })
}
