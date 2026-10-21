//! What the viewer opens from memory, on every platform, and why a presentation chosen is not
//! opened ([`OpenRefusal`]), which the window shows as an error bar with the button that opens
//! another one.
//!
//! A PPTX package is imported into a view session within the platform's read limits
//! ([`Viewer::open_pptx`]): the desktop passes the file ([`Viewer::open_path`] on the desktop),
//! the browser the bytes it was given ([`Viewer::open_bytes`]). The files of a presentation
//! folder read into memory open as a view session over them ([`Viewer::open_files`]) when they
//! hold the deck module. Neither watches anything: what is shown is the presentation as it was
//! read.
//!
//! Bound: one refusal, the last, until its bar is closed or a presentation opens.

use std::sync::Arc;

use slideglance_doc::{ENTRY, Files};
use slideglance_font::AppFonts;
use slideglance_l10n::{Args, Key, Message};
use slideglance_pptx::{PackageOrigin, ReadLimits};
use slideglance_session::Session;

use crate::recent::RecentKind;
use crate::{READ_LIMITS, Viewer, keys, reason};

/// The button of an error bar that answers a refusal: the open dialog again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenAgain {
    /// 「다른 폴더 열기…」
    Folder,
    /// 「다른 파일 열기…」
    File,
}

/// Why a chosen presentation was not opened. The presentation shown stays shown.
#[derive(Clone, Debug, PartialEq)]
pub enum OpenRefusal {
    /// A folder without the deck module: 「프레젠테이션이 아닌 폴더」.
    NotAPresentationFolder { name: String },
    /// A PPTX file the import refused: 「열 수 없는 PPTX」, with the sentence of its kind of
    /// failure ([`reason::doc_error`]).
    UnreadablePptx { reason: Message },
    /// A file that is neither a presentation folder nor a PPTX file.
    NotAPresentation { name: String },
    /// A folder or file that is no longer where it was, as a recent entry or the command line
    /// named it; `listed` when it was a recent entry, which is dropped from the list.
    NotFound {
        name: String,
        kind: RecentKind,
        listed: bool,
    },
    /// A presentation folder that could not be read or watched.
    UnreadableFolder { name: String },
}

impl OpenRefusal {
    /// The sentence of the error bar.
    #[must_use]
    pub fn message(&self) -> Message {
        match self {
            OpenRefusal::NotAPresentationFolder { name } => Message::new(
                keys::VIEWER_OPEN_NOT_A_PRESENTATION_FOLDER,
                Args::new().text("name", name),
            ),
            OpenRefusal::UnreadablePptx { reason } => Message::new(
                keys::VIEWER_OPEN_PPTX,
                Args::new().message("reason", reason.clone()),
            ),
            OpenRefusal::NotAPresentation { name } => Message::new(
                keys::VIEWER_OPEN_NOT_A_PRESENTATION,
                Args::new().text("name", name),
            ),
            OpenRefusal::NotFound { name, listed, .. } => Message::new(
                match listed {
                    true => keys::VIEWER_OPEN_NOT_FOUND_LISTED,
                    false => keys::VIEWER_OPEN_NOT_FOUND,
                },
                Args::new().text("name", name),
            ),
            OpenRefusal::UnreadableFolder { name } => Message::new(
                keys::VIEWER_OPEN_FOLDER_UNREADABLE,
                Args::new().text("name", name),
            ),
        }
    }

    /// The button the error bar offers.
    #[must_use]
    pub fn again(&self) -> OpenAgain {
        match self {
            OpenRefusal::NotAPresentationFolder { .. } | OpenRefusal::UnreadableFolder { .. } => {
                OpenAgain::Folder
            }
            OpenRefusal::NotFound {
                kind: RecentKind::Folder,
                ..
            } => OpenAgain::Folder,
            OpenRefusal::UnreadablePptx { .. }
            | OpenRefusal::NotAPresentation { .. }
            | OpenRefusal::NotFound {
                kind: RecentKind::Pptx,
                ..
            } => OpenAgain::File,
        }
    }
}

impl OpenAgain {
    /// The button's text.
    #[must_use]
    pub fn label(self) -> Key {
        match self {
            OpenAgain::Folder => keys::VIEWER_OPEN_OTHER_FOLDER,
            OpenAgain::File => keys::VIEWER_OPEN_OTHER_FILE,
        }
    }
}

/// Whether a file named `name` is a PPTX package, by its extension.
fn is_pptx(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("pptx"))
}

impl Viewer {
    /// Why the last presentation chosen was not opened, until the bar is closed or a
    /// presentation opens.
    #[must_use]
    pub fn open_refusal(&self) -> Option<&OpenRefusal> {
        self.refusal.as_ref()
    }

    /// Closes the error bar of a refusal.
    pub fn dismiss_open_refusal(&mut self) {
        self.refusal = None;
    }

    /// Answers a choice with `refusal`, keeping the presentation shown.
    pub(crate) fn refuse(&mut self, refusal: OpenRefusal) {
        self.refusal = Some(refusal);
    }

    /// Opens the PPTX package at `origin` read-only within `limits` in place of what was
    /// shown ([`Session::view_pptx`]), and says whether it opened; a package the import
    /// refuses keeps what was shown and is answered with [`OpenRefusal::UnreadablePptx`].
    /// The desktop passes the file ([`PackageOrigin::File`]), whose binary parts are read
    /// from it again when they are loaded; the browser passes the bytes it was given.
    pub fn open_pptx(
        &mut self,
        origin: PackageOrigin,
        limits: &ReadLimits,
        fonts: Option<Arc<AppFonts>>,
    ) -> bool {
        match Session::view_pptx(origin, limits, fonts) {
            Ok(session) => {
                self.open(session);
                true
            }
            Err(e) => {
                self.refuse(OpenRefusal::UnreadablePptx {
                    reason: reason::doc_error(&e),
                });
                false
            }
        }
    }

    /// Opens the file named `name` whose `bytes` the app was given (picked or dropped in the
    /// browser) in place of what was shown: a PPTX package as [`Viewer::open_pptx`] does
    /// within [`READ_LIMITS`]; any other file is answered with
    /// [`OpenRefusal::NotAPresentation`]. Says whether it opened.
    pub fn open_bytes(&mut self, name: &str, bytes: Vec<u8>, fonts: Option<Arc<AppFonts>>) -> bool {
        if !is_pptx(name) {
            self.refuse(OpenRefusal::NotAPresentation {
                name: name.to_string(),
            });
            return false;
        }
        self.open_pptx(PackageOrigin::Memory(bytes.into()), &READ_LIMITS, fonts)
    }

    /// Opens the files of the folder named `name`, read into memory by their paths below it,
    /// as a view session in place of what was shown ([`Session::view_files`]); a folder
    /// without the deck module ([`ENTRY`]) is answered with
    /// [`OpenRefusal::NotAPresentationFolder`]. Says whether it opened.
    pub fn open_files(&mut self, name: &str, files: Files, fonts: Option<Arc<AppFonts>>) -> bool {
        if !files.contains_key(ENTRY) {
            self.refuse(OpenRefusal::NotAPresentationFolder {
                name: name.to_string(),
            });
            return false;
        }
        self.open(Session::view_files(files, ENTRY, fonts));
        true
    }
}
