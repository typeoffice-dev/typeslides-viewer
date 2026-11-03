//! The hand-off of the presentation shown to the editor app (viewer.md 「상태와 문구」 빌드하지
//! 못함): the page of a presentation that did not build offers 「편집기에서 열기」 when the app
//! gave the viewer a host that finds the editor installed. The editor is a separate app, so the
//! viewer only asks: an app without a host (the web page, a build for another system) or one whose
//! host finds no editor draws no button, and the viewer carries no other trace of the editor.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use slideglance_l10n::{Args, Message};
use slideglance_look::widgets::MessageKind;

use crate::recent::RecentKind;
use crate::{Viewer, keys};

/// What the system does to hand a presentation folder to the editor app. The app implements it;
/// every method may be called from the UI thread.
pub trait EditorHost: Send + Sync {
    /// Whether the editor app is installed. Asked each frame the page that offers the hand-off
    /// is drawn, so it only looks the app up.
    fn installed(&self) -> bool;

    /// Opens the presentation folder `deck` in the editor.
    ///
    /// # Errors
    ///
    /// The error of the system call that failed.
    fn open(&self, deck: &Path) -> io::Result<()>;
}

impl Viewer {
    /// Gives the viewer the system's part of the hand-off to the editor.
    pub fn set_editor_host(&mut self, host: Arc<dyn EditorHost>) {
        self.editor = Some(host);
    }

    /// The presentation folder 「편집기에서 열기」 hands over: the folder shown, when the app has
    /// an editor host that finds the editor installed. A PPTX file is not handed over, since the
    /// editor works on presentation folders.
    pub(crate) fn editor_target(&self) -> Option<PathBuf> {
        let host = self.editor.as_ref()?;
        let (path, RecentKind::Folder) = self.opened()? else {
            return None;
        };
        host.installed().then(|| path.to_path_buf())
    }

    /// 「편집기에서 열기」: hands the folder shown to the editor; a failure is a bar.
    pub(crate) fn open_in_editor(&mut self) {
        let (Some(host), Some(deck)) = (self.editor.clone(), self.editor_target()) else {
            return;
        };
        if host.open(&deck).is_err() {
            self.open_notice = Some((
                MessageKind::Error,
                Message::new(
                    keys::VIEWER_EDITOR_OPEN_FAILED,
                    Args::new().text("name", self.presentation_name().unwrap_or_default()),
                ),
            ));
        }
    }
}
