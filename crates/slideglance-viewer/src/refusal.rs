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

use std::path::Path;
use std::sync::Arc;

use slideglance_doc::{ENTRY, Files};
use slideglance_font::AppFonts;
use slideglance_l10n::{Args, Key, Message};
use slideglance_pptx::{PackageOrigin, ReadLimits};
use slideglance_session::{BuildState, Session};

use crate::recent::{RecentKind, pdf_file_name, presentation_name};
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

/// A presentation chosen and being read before it opens (viewer.md 「여는 중」): what it is
/// called, whether it is a folder or a PPTX file, and how many of its bytes were read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub name: String,
    pub kind: RecentKind,
    /// The bytes read so far and in all.
    pub read: u64,
    pub total: u64,
    /// Whether every byte was read and the presentation is being made from them.
    pub making: bool,
    /// Where its first build stands while it is made, when the session building it says so.
    pub progress: Option<BuildState>,
}

/// Bytes as the status line writes them: megabytes to a tenth.
fn megabytes(bytes: u64) -> f64 {
    (bytes as f64 / 100_000.0).round() / 10.0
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
        self.reading = None;
        self.refusal = Some(refusal);
    }

    /// Says that the presentation `name` (a folder or a PPTX file, `kind`) was chosen and is
    /// being read, `read` of its `total` bytes so far: the slide area says so while nothing is
    /// shown, and the status line says how far it has come. What was shown stays shown.
    pub fn read_progress(&mut self, name: &str, kind: RecentKind, read: u64, total: u64) {
        self.reading = Some(Reading {
            name: name.to_string(),
            kind,
            read,
            total,
            making: false,
            progress: None,
        });
    }

    /// Says that every byte of the presentation being read was read and it is being made from
    /// them: the status line says 「PPTX를 가져오는 중」 for a PPTX file and 「프레젠테이션을
    /// 읽는 중」 for a folder, until it opens or is refused.
    pub fn read_all(&mut self) {
        if let Some(reading) = &mut self.reading {
            reading.read = reading.total;
            reading.making = true;
        }
    }

    /// The presentation being read, until it opens or is refused.
    #[must_use]
    pub fn being_read(&self) -> Option<&Reading> {
        self.reading.as_ref()
    }

    /// What the status line says of the presentation being read.
    pub(crate) fn reading_status(&self) -> Option<Message> {
        let reading = self.reading.as_ref()?;
        if let Some(BuildState::Building { done, total, .. }) = reading.progress
            && reading.making
            && total > 0
        {
            return Some(Message::new(
                keys::VIEWER_STATUS_BUILDING,
                Args::new()
                    .number("number", done as f64)
                    .number("count", total as f64),
            ));
        }
        Some(match (reading.making, reading.kind) {
            (false, _) => Message::new(
                keys::VIEWER_STATUS_READING,
                Args::new()
                    .number("received", megabytes(reading.read))
                    .number("total", megabytes(reading.total)),
            ),
            (true, RecentKind::Pptx) => Message::from(keys::VIEWER_STATUS_IMPORTING),
            (true, RecentKind::Folder) => Message::from(keys::VIEWER_STATUS_RUNNING),
        })
    }

    /// What the slide area says while the presentation being read has nothing to show: its
    /// title, its sentence and how far the reading has come (0 to 1).
    pub(crate) fn reading_notice(&self) -> Option<(Message, Message, f32)> {
        let reading = self.reading.as_ref()?;
        let sentence = match reading.kind {
            RecentKind::Pptx => keys::VIEWER_OPENING_FILE,
            RecentKind::Folder => keys::VIEWER_OPENING_FOLDER,
        };
        let done = match reading.total {
            0 => 1.0,
            total => reading.read as f32 / total as f32,
        };
        Some((
            Message::from(keys::VIEWER_OPENING_TITLE),
            Message::new(sentence, Args::new().text("name", &reading.name)),
            done,
        ))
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
        let opened = self.open_pptx(PackageOrigin::Memory(bytes.into()), &READ_LIMITS, fonts);
        if opened {
            self.named = Some(presentation_name(Path::new(name), RecentKind::Pptx));
        }
        opened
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
        self.named = Some(presentation_name(Path::new(name), RecentKind::Folder));
        true
    }

    /// The name a PDF exported from the presentation shown takes, as the desktop names it:
    /// the name of the folder or PPTX file it was opened from ([`presentation_name`]) and
    /// `.pdf`; `None` for a presentation handed over from no file or folder.
    #[must_use]
    pub fn pdf_name(&self) -> Option<String> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(name) = self.presentation_name() {
            return Some(pdf_file_name(&name));
        }
        self.named.as_deref().map(pdf_file_name)
    }
}
