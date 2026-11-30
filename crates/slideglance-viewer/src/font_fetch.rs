//! The viewer's side of fetching a font group (viewer.md 「글꼴」, plan 04 D11): the fetching
//! itself is the shared app's ([`typecore_app::font_fetch`]); the viewer names what it does once
//! the groups it fetched for have arrived ([`After`]) and gives a failure its sentence.

use typecore_app::font_fetch::{self, FetchFailure};
use typecore_l10n::Message;

use crate::commands::{Command, ViewerCommands};
use crate::keys;
use typecore_commands::CoreCommand;

/// What the viewer does once the groups it fetches for have arrived (「받고 시작」 ·
/// 「받고 내보내기」).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    /// Starts the show the way the command does.
    Show(Command),
    /// Opens the PDF export.
    Pdf,
}

impl After {
    /// The command it runs, by its identifier, which the shared fetching carries.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            After::Show(command) => command.id(),
            After::Pdf => Command::Core(CoreCommand::ExportPdf).id(),
        }
    }

    /// What the command identified by `id` does once the groups arrived; `None` for an
    /// identifier no command of the table has.
    #[must_use]
    pub fn from_id(id: &str) -> Option<After> {
        Some(match Command::from_id(id)? {
            Command::Core(CoreCommand::ExportPdf) => After::Pdf,
            command => After::Show(command),
        })
    }
}

/// How the desktop's font requests name the viewer.
pub const FONT_USER_AGENT: &str = concat!("SlideGlance-Viewer/", env!("CARGO_PKG_VERSION"));

/// The viewer's font fetching, which carries what follows a fetch as the identifier of the
/// command to run ([`After::id`]).
pub type FontDownloads = font_fetch::FontDownloads<&'static str>;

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
