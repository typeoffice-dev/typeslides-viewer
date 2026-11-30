//! The viewer's side of fetching a font group (viewer.md 「글꼴」, plan 04 D11): the fetching
//! itself is the shared app's ([`typecore_app::font_fetch`]), which carries the identifier of
//! the command that waits for the groups; and the viewer names its requests and the command that waits.

use typecore_app::font_fetch;

/// How the desktop's font requests name the viewer.
pub const FONT_USER_AGENT: &str = concat!("SlideGlance-Viewer/", env!("CARGO_PKG_VERSION"));

/// The viewer's font fetching, which carries what follows a fetch as the identifier of the
/// command to run ([`After::id`]).
pub type FontDownloads = font_fetch::FontDownloads<&'static str>;
