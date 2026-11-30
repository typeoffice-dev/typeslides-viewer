//! What the viewer opens from memory, on every platform, and why a presentation chosen is not
//! opened ([`OpenRefusal`]), which the window shows as an error bar with the button that opens
//! another one.
//!
//! A PPTX package is imported into a view session within the platform's read limits
//! ([`Viewer::open_pptx`]): the desktop passes the file ([`App::open_path`] on the desktop),
//! the browser the bytes it was given ([`Viewer::open_bytes`]). The files of a presentation
//! folder read into memory open as a view session over them ([`Viewer::open_files`]) when they
//! hold the deck module. Neither watches anything: what is shown is the presentation as it was
//! read.
//!
//! Bound: one refusal, the last, until its bar is closed or a presentation opens.

use slideglance_session::SlidesSession;
use slideglance_session::{PPTX_EXTENSIONS, pdf_file_name};
use std::any::Any;
use std::fmt::Debug;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;

use slideglance_doc::ENTRY;
use slideglance_font::AppFonts;
use typecore_doc::DocError;
use typecore_doc::Files;
use typecore_l10n::{Args, Key, Message};
use typecore_package::ReadLimits;
use typecore_package::Unlocking;
use typecore_package::deferred::PackageOrigin;
use typecore_panels::unlocking::wrong_password;
use typecore_registry::BuildPhase;
use typecore_registry::BuildProgress;
use typecore_session::BuildState;
use typecore_session::Session;

use crate::App;
use crate::AppCore;
use crate::hooks::AppHooks;
use crate::recent::{RecentKind, presentation_name, shown_name};
use crate::stepped::Opened;
use crate::unlocking::LockedFrom;
use crate::unlocking::UnlockingCore;
use crate::{READ_LIMITS, Viewer, keys};

/// The button of an error bar that answers a refusal: the open dialog again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenAgain {
    /// 「다른 폴더 열기…」
    Folder,
    /// 「다른 파일 열기…」
    File,
}

/// A refusal of what makes a document of the product's: its sentence and the open dialog its
/// error bar offers again.
pub trait ProductRefusal: Debug + Send + Sync + Any {
    /// The sentence of the error bar.
    fn message(&self) -> Message;

    /// The button the error bar offers.
    fn again(&self) -> OpenAgain;

    /// The code a page embedding the app reads the refusal by, and the name it gives.
    fn code(&self) -> (&'static str, Option<String>);

    /// A copy of the refusal.
    fn boxed(&self) -> Box<dyn ProductRefusal>;

    /// Whether `other` is the same refusal.
    fn same(&self, other: &dyn ProductRefusal) -> bool;

    /// The refusal, to read as the product's own type.
    fn as_any(&self) -> &dyn Any;
}

impl Clone for Box<dyn ProductRefusal> {
    fn clone(&self) -> Self {
        self.boxed()
    }
}

impl PartialEq for Box<dyn ProductRefusal> {
    fn eq(&self, other: &Self) -> bool {
        self.same(other.as_ref())
    }
}

/// Why a chosen document was not opened. The document shown stays shown.
#[derive(Clone, Debug, PartialEq)]
pub enum OpenRefusal {
    /// A refusal of what makes a document of the product's.
    Product(Box<dyn ProductRefusal>),
    /// A folder or file that is no longer where it was, as a recent entry or the command line
    /// named it; `listed` when it was a recent entry, which is dropped from the list.
    NotFound {
        name: String,
        kind: RecentKind,
        listed: bool,
    },
    /// A presentation folder that could not be read or watched.
    UnreadableFolder { name: String },
    /// A PPTX file encrypted with a password that the password given does not open:
    /// 「암호가 올바르지 않아 …」, whose button asks for the password again
    /// ([`crate::unlocking`]).
    WrongPassword { name: String },
}

/// Why a chosen presentation was not opened, for what makes a presentation.
#[derive(Clone, Debug, PartialEq)]
pub enum SlidesRefusal {
    /// A folder without the deck module: 「프레젠테이션이 아닌 폴더」.
    NotAPresentationFolder { name: String },
    /// A PPTX file the import refused: 「열 수 없는 PPTX」, with the sentence of its kind of
    /// failure ([`reason::doc_error`]).
    UnreadablePptx { reason: Message },
    /// A file that is neither a presentation folder nor a PPTX file.
    NotAPresentation { name: String },
}

/// The build of a document that runs a step at a time: its session, and the rest of its build
/// when a page was shown first.
pub type DocumentBuild = Pin<Box<dyn Future<Output = Result<Opened, DocError>>>>;

/// How the presentation makes its session from a package or files.
impl Viewer {
    /// The session of the PPTX package `origin`, named `name` when it has one.
    pub(crate) fn pptx_session(
        origin: PackageOrigin,
        limits: ReadLimits,
        unlocking: &Unlocking,
        fonts: Option<Arc<AppFonts>>,
        name: Option<&str>,
    ) -> Result<Session, DocError> {
        let mut session = Session::view_pptx_unlocked(origin, &limits, unlocking, fonts, None)?;
        if let Some(name) = name {
            session.name_package(name);
        }
        Ok(session)
    }

    /// The build of the PPTX package `origin` a step at a time, from the slide `start` first
    /// when one is given.
    pub(crate) fn pptx_build(
        origin: PackageOrigin,
        limits: ReadLimits,
        unlocking: Unlocking,
        fonts: Option<Arc<AppFonts>>,
        first: Option<Arc<BuildProgress>>,
        start: Option<usize>,
    ) -> DocumentBuild {
        match start {
            Some(start) => Box::pin(Session::view_pptx_preview_unlocked(
                origin, limits, unlocking, fonts, first, start,
            )),
            None => {
                let build =
                    Session::view_pptx_stepping_unlocked(origin, limits, unlocking, fonts, first);
                Box::pin(async move { build.await.map(|session| (session, None)) })
            }
        }
    }

    /// The build of the presentation folder `files` a step at a time, from the slide `start`
    /// first when one is given.
    pub(crate) fn folder_build(
        files: Files,
        fonts: Option<Arc<AppFonts>>,
        first: Option<Arc<BuildProgress>>,
        start: Option<usize>,
    ) -> DocumentBuild {
        match start {
            Some(start) => Box::pin(async move {
                Ok(Session::view_files_preview(files, ENTRY, fonts, first, start).await)
            }),
            None => Box::pin(async move {
                let session = Session::view_files_stepping(files, ENTRY, fonts, first).await;
                Ok((session, None))
            }),
        }
    }

    /// The refusal of `name`, which is not a presentation (a folder when `folder`).
    pub(crate) fn not_a_presentation(name: String, folder: bool) -> OpenRefusal {
        OpenRefusal::from(match folder {
            true => SlidesRefusal::NotAPresentationFolder { name },
            false => SlidesRefusal::NotAPresentation { name },
        })
    }
}

impl ProductRefusal for SlidesRefusal {
    fn message(&self) -> Message {
        match self {
            SlidesRefusal::NotAPresentationFolder { name } => Message::new(
                keys::VIEWER_OPEN_NOT_A_PRESENTATION_FOLDER,
                Args::new().text("name", name),
            ),
            SlidesRefusal::UnreadablePptx { reason } => Message::new(
                keys::VIEWER_OPEN_PPTX,
                Args::new().message("reason", reason.clone()),
            ),
            SlidesRefusal::NotAPresentation { name } => Message::new(
                keys::VIEWER_OPEN_NOT_A_PRESENTATION,
                Args::new().text("name", name),
            ),
        }
    }

    fn again(&self) -> OpenAgain {
        match self {
            SlidesRefusal::NotAPresentationFolder { .. } => OpenAgain::Folder,
            SlidesRefusal::UnreadablePptx { .. } | SlidesRefusal::NotAPresentation { .. } => {
                OpenAgain::File
            }
        }
    }

    fn code(&self) -> (&'static str, Option<String>) {
        match self {
            SlidesRefusal::NotAPresentationFolder { name } => {
                ("not-a-presentation-folder", Some(name.clone()))
            }
            SlidesRefusal::UnreadablePptx { .. } => ("unreadable-pptx", None),
            SlidesRefusal::NotAPresentation { name } => ("not-a-presentation", Some(name.clone())),
        }
    }

    fn boxed(&self) -> Box<dyn ProductRefusal> {
        Box::new(self.clone())
    }

    fn same(&self, other: &dyn ProductRefusal) -> bool {
        other.as_any().downcast_ref::<SlidesRefusal>() == Some(self)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl From<SlidesRefusal> for OpenRefusal {
    fn from(refusal: SlidesRefusal) -> Self {
        OpenRefusal::Product(Box::new(refusal))
    }
}

impl OpenRefusal {
    /// The product's refusal, when it is a `T`.
    #[must_use]
    pub fn product<T: ProductRefusal>(&self) -> Option<&T> {
        match self {
            OpenRefusal::Product(refusal) => refusal.as_any().downcast_ref(),
            _ => None,
        }
    }

    /// The sentence of the error bar.
    #[must_use]
    pub fn message(&self) -> Message {
        match self {
            OpenRefusal::Product(refusal) => refusal.message(),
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
            OpenRefusal::WrongPassword { name } => wrong_password(name),
        }
    }

    /// The button the error bar offers.
    #[must_use]
    pub fn again(&self) -> OpenAgain {
        match self {
            OpenRefusal::Product(refusal) => refusal.again(),
            OpenRefusal::UnreadableFolder { .. } => OpenAgain::Folder,
            OpenRefusal::NotFound { kind, .. } if kind.folder => OpenAgain::Folder,
            OpenRefusal::WrongPassword { .. } | OpenRefusal::NotFound { .. } => OpenAgain::File,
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

/// What the slide area says of a presentation being read ([`App::reading_notice`]).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ReadingNotice {
    pub title: Message,
    pub hint: Message,
    pub bar: ReadingBar,
}

/// How far a presentation being read has come.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ReadingBar {
    /// This much of it (0 to 1).
    Done(f32),
    /// Running, how far not known.
    Busy,
}

/// Bytes as the status line writes them: megabytes to a tenth.
fn megabytes(bytes: u64) -> f64 {
    (bytes as f64 / 100_000.0).round() / 10.0
}

/// Whether `extension` is one of a presentation package ([`PPTX_EXTENSIONS`]).
#[must_use]
pub fn is_pptx_extension(extension: &str) -> bool {
    PPTX_EXTENSIONS
        .iter()
        .any(|e| extension.eq_ignore_ascii_case(e))
}

/// Whether a file named `name` is a PPTX package, by its extension.
pub(crate) fn is_pptx(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, extension)| is_pptx_extension(extension))
}

impl App {
    /// Why the last presentation chosen was not opened, until the bar is closed or a
    /// presentation opens.
    #[must_use]
    pub fn open_refusal(&self) -> Option<&OpenRefusal> {
        self.refusal.as_ref()
    }

    /// Closes the error bar of a refusal; a wrong password's bar lets its package go.
    pub fn dismiss_open_refusal(&mut self) {
        if matches!(self.refusal, Some(OpenRefusal::WrongPassword { .. })) {
            self.locked = None;
        }
        self.refusal = None;
    }

    /// Answers a choice with `refusal`, keeping the presentation shown. Any refusal but a
    /// wrong password lets the package waiting for its password go.
    pub(crate) fn refuse(&mut self, refusal: OpenRefusal) {
        if !matches!(refusal, OpenRefusal::WrongPassword { .. }) {
            self.forget_locked();
        }
        self.reading = None;
        self.refusal = Some(refusal);
    }

    /// Says that the presentation `name` (a folder or a PPTX file, `kind`) was chosen and is
    /// being read, `read` of its `total` bytes so far: the slide area says so while nothing is
    /// shown, and the status line says how far it has come. What was shown stays shown.
    pub fn read_progress(&mut self, name: &str, kind: RecentKind, read: u64, total: u64) {
        self.reading = Some(Reading {
            name: shown_name(name),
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

    /// What the status line says of the presentation being read: the bytes read, then the
    /// step its first build is at (viewer.md 「빌드하는 중」).
    pub(crate) fn reading_status(&self) -> Option<Message> {
        let reading = self.reading.as_ref()?;
        if !reading.making {
            return Some(Message::new(
                keys::VIEWER_STATUS_READING,
                Args::new()
                    .number("received", megabytes(reading.read))
                    .number("total", megabytes(reading.total)),
            ));
        }
        Some(match reading.progress {
            Some(BuildState::Building {
                phase: BuildPhase::BuildingParts,
                done,
                total,
            }) if total > 0 => Message::new(
                keys::VIEWER_STATUS_BUILDING,
                Args::new()
                    .number("number", done as f64)
                    .number("count", total as f64),
            ),
            Some(BuildState::Building {
                phase: BuildPhase::LayingOut,
                ..
            }) => Message::from(keys::VIEWER_STATUS_LAYING_OUT),
            _ => match reading.kind.folder {
                false => Message::from(keys::VIEWER_STATUS_IMPORTING),
                true => Message::from(keys::VIEWER_STATUS_RUNNING),
            },
        })
    }

    /// What the slide area says while the presentation being read has nothing to show: its
    /// bytes being read (「여는 중」), then its first build's step (「빌드하는 중」), each with
    /// how far it has come when that is known.
    /// How many slides the first build of the presentation being opened makes, once it knows:
    /// the slide list holds that many hatched previews until they are drawn.
    pub(crate) fn pending_slides(&self) -> Option<usize> {
        match self.reading.as_ref()?.progress {
            Some(BuildState::Building { total, .. }) if total > 0 => Some(total),
            _ => None,
        }
    }

    pub(crate) fn reading_notice(&self) -> Option<ReadingNotice> {
        let reading = self.reading.as_ref()?;
        let opening = |bar| {
            let sentence = match reading.kind.folder {
                false => keys::VIEWER_OPENING_FILE,
                true => keys::VIEWER_OPENING_FOLDER,
            };
            ReadingNotice {
                title: Message::from(keys::VIEWER_OPENING_TITLE),
                hint: Message::new(sentence, Args::new().text("name", &reading.name)),
                bar,
            }
        };
        let making = |hint, bar| ReadingNotice {
            title: Message::from(keys::VIEWER_MAKING_TITLE),
            hint,
            bar,
        };
        Some(match (reading.making, reading.progress) {
            // The bytes are counted only where they are read into memory (the browser); the
            // desktop reads the files on the session's thread, which counts no bytes.
            (false, _) if reading.total > 0 => {
                opening(ReadingBar::Done(reading.read as f32 / reading.total as f32))
            }
            (false, _) | (true, None) => opening(ReadingBar::Busy),
            (
                true,
                Some(BuildState::Building {
                    phase: BuildPhase::BuildingParts,
                    done,
                    total,
                }),
            ) if total > 0 => making(
                Message::new(
                    keys::VIEWER_MAKING_SLIDES,
                    Args::new()
                        .number("number", done as f64)
                        .number("count", total as f64),
                ),
                ReadingBar::Done(done as f32 / total as f32),
            ),
            (
                true,
                Some(BuildState::Building {
                    phase: BuildPhase::LayingOut,
                    ..
                }),
            ) => making(
                Message::from(keys::VIEWER_MAKING_LAYING_OUT),
                ReadingBar::Busy,
            ),
            (true, Some(_)) => making(Message::from(keys::VIEWER_MAKING_RUNNING), ReadingBar::Busy),
        })
    }
}

impl Viewer {
    /// The name a PDF exported from the presentation shown takes, as the desktop names it:
    /// the name of the folder or PPTX file it was opened from ([`presentation_name`]) and
    /// `.pdf`; `None` for a presentation handed over from no file or folder.
    #[must_use]
    pub fn pdf_name(&self) -> Option<String> {
        if let Some(name) = &self.app.download_name {
            return Some(name.clone());
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(name) = self.presentation_name() {
            return Some(pdf_file_name(&name));
        }
        self.app.named.as_deref().map(pdf_file_name)
    }
}

/// The app's code of this module, written over what the product hands it ([`AppHooks`]).
pub trait RefusalCore: AppHooks {
    /// Opens the PPTX package at `origin` read-only within `limits` in place of what was
    /// shown ([`Session::view_pptx`]), and says whether it opened; a package the import
    /// refuses keeps what was shown and is answered with [`OpenRefusal::from(SlidesRefusal::UnreadablePptx)`].
    /// The desktop passes the file ([`PackageOrigin::File`]), whose binary parts are read
    /// from it again when they are loaded; the browser passes the bytes it was given.
    fn open_pptx(
        &mut self,
        origin: PackageOrigin,
        limits: &ReadLimits,
        fonts: Option<Arc<AppFonts>>,
    ) -> bool {
        self.open_pptx_named(origin, limits, fonts, None, None)
    }

    /// [`Viewer::open_pptx`], the package named `name` (a file name) where it is read from
    /// memory, so a locator names it as the person has it.
    fn open_pptx_named(
        &mut self,
        origin: PackageOrigin,
        limits: &ReadLimits,
        fonts: Option<Arc<AppFonts>>,
        name: Option<&str>,
        start: Option<usize>,
    ) -> bool {
        self.open_pptx_unlocked(origin, limits, fonts, name, start, Unlocking::default())
    }

    /// [`Viewer::open_pptx_named`] of a package that may be encrypted with a password,
    /// decrypted with `unlocking`. A package that asks for a password, or whose password was
    /// wrong, waits for it ([`crate::unlocking`]) and the open answers `false`.
    fn open_pptx_unlocked(
        &mut self,
        origin: PackageOrigin,
        limits: &ReadLimits,
        fonts: Option<Arc<AppFonts>>,
        name: Option<&str>,
        start: Option<usize>,
        unlocking: Unlocking,
    ) -> bool {
        self.app_mut().forget_locked();
        let from = LockedFrom::Memory {
            origin: origin.clone(),
            limits: *limits,
            fonts: fonts.clone(),
            package: name.map(str::to_string),
            start,
        };
        // The browser runs the first build between its frames, and a presentation opened with
        // a slide first is built so anywhere.
        if cfg!(target_arch = "wasm32") || start.is_some() {
            let progress = Arc::new(BuildProgress::default());
            let first = Some(Arc::clone(&progress));
            let build = self.package_build(origin, *limits, unlocking.clone(), fonts, first, start);
            let chosen = (name.unwrap_or_default().to_string(), self.file_kind());
            self.app_mut().start_stepped(
                build,
                start.unwrap_or(0),
                progress,
                chosen,
                name.map(str::to_string),
                Some((from, unlocking)),
            );
            return true;
        }
        match self.package_session(origin, *limits, &unlocking, fonts, name) {
            Ok(session) => {
                self.open(session);
                self.app_mut()
                    .tell_if_repaired(&unlocking, name.unwrap_or_default().to_string());
                true
            }
            Err(e) => {
                self.refuse_package(&e, from, unlocking);
                false
            }
        }
    }

    /// Opens the file named `name` whose `bytes` the app was given (picked or dropped in the
    /// browser) in place of what was shown: a PPTX package as [`Viewer::open_pptx`] does
    /// within [`READ_LIMITS`]; any other file is answered with
    /// [`OpenRefusal::from(SlidesRefusal::NotAPresentation)`]. Says whether it opened.
    fn open_bytes(&mut self, name: &str, bytes: Vec<u8>, fonts: Option<Arc<AppFonts>>) -> bool {
        self.open_bytes_from(name, bytes, fonts, None)
    }

    /// [`Viewer::open_bytes`] that shows the slide at `start` as soon as it is built and builds
    /// the rest of the presentation after, between the frames ([`App::is_building`]); a
    /// `start` past the last slide shows the last. The presentation is the one a build at once
    /// makes once it is built.
    fn open_bytes_from(
        &mut self,
        name: &str,
        bytes: Vec<u8>,
        fonts: Option<Arc<AppFonts>>,
        start: Option<usize>,
    ) -> bool {
        if !self.opens_file(name) {
            let refusal = self.not_a_document(shown_name(name), false);
            self.app_mut().refuse(refusal);
            return false;
        }
        let file = Path::new(name)
            .file_name()
            .map_or_else(|| name.to_string(), |n| n.to_string_lossy().into_owned());
        let opened = self.open_pptx_named(
            PackageOrigin::Memory(bytes.into()),
            &READ_LIMITS,
            fonts,
            Some(&file),
            start,
        );
        if opened {
            let kind = self.file_kind();
            self.app_mut().named = Some(presentation_name(Path::new(name), kind));
        }
        opened
    }

    /// Opens the files of the folder named `name`, read into memory by their paths below it,
    /// as a view session in place of what was shown ([`Session::view_files`]); a folder
    /// without the deck module ([`ENTRY`]) is answered with
    /// [`OpenRefusal::from(SlidesRefusal::NotAPresentationFolder)`]. Says whether it opened.
    fn open_files(&mut self, name: &str, files: Files, fonts: Option<Arc<AppFonts>>) -> bool {
        self.open_files_from(name, files, fonts, None)
    }

    /// [`Viewer::open_files`] that shows the slide at `start` first ([`Viewer::open_bytes_from`]).
    fn open_files_from(
        &mut self,
        name: &str,
        files: Files,
        fonts: Option<Arc<AppFonts>>,
        start: Option<usize>,
    ) -> bool {
        self.app_mut().forget_locked();
        if !self.is_document_files(&files) {
            let refusal = self.not_a_document(shown_name(name), true);
            self.app_mut().refuse(refusal);
            return false;
        }
        // The browser runs the first build between its frames, and a presentation opened with
        // a slide first is built so anywhere.
        if cfg!(target_arch = "wasm32") || start.is_some() {
            let progress = Arc::new(BuildProgress::default());
            let first = Some(Arc::clone(&progress));
            let build = self.files_build(files, fonts, first, start);
            let chosen = (name.to_string(), self.folder_kind());
            self.app_mut()
                .start_stepped(build, start.unwrap_or(0), progress, chosen, None, None);
            return true;
        }
        let session = self.files_session(files, fonts);
        self.open(session);
        let kind = self.folder_kind();
        self.app_mut().named = Some(presentation_name(Path::new(name), kind));
        true
    }
}

impl<H: AppHooks + ?Sized> RefusalCore for H {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Viewer;
    use slideglance_session::{FOLDER, PPTX};

    fn building(phase: BuildPhase, done: usize, total: usize) -> Option<BuildState> {
        Some(BuildState::Building { phase, done, total })
    }

    /// The notice of a folder opened on the desktop moves through the build's steps as its
    /// thread reports them, and its bar fills with the slides built.
    #[test]
    fn the_opening_notice_follows_the_build_steps() {
        let mut v = Viewer::default();
        // A folder opened on the desktop: no bytes counted, made on its thread.
        v.read_progress("deck", FOLDER, 0, 0);
        v.read_all();
        let notice = |v: &Viewer| v.reading_notice().expect("being read");
        let first = notice(&v);
        assert_eq!(first.title, Message::from(keys::VIEWER_OPENING_TITLE));
        assert_eq!(first.bar, ReadingBar::Busy);

        let steps = [
            (
                building(BuildPhase::Evaluating, 0, 0),
                keys::VIEWER_MAKING_RUNNING,
            ),
            (
                building(BuildPhase::BuildingParts, 3, 12),
                keys::VIEWER_MAKING_SLIDES,
            ),
            (
                building(BuildPhase::LayingOut, 12, 12),
                keys::VIEWER_MAKING_LAYING_OUT,
            ),
        ];
        for (progress, key) in steps {
            v.app.reading.as_mut().expect("being read").progress = progress;
            let shown = notice(&v);
            assert_eq!(shown.title, Message::from(keys::VIEWER_MAKING_TITLE));
            assert_eq!(shown.hint.key, key);
        }

        v.app.reading.as_mut().expect("being read").progress =
            building(BuildPhase::BuildingParts, 3, 12);
        assert_eq!(notice(&v).bar, ReadingBar::Done(0.25));
        v.app.reading.as_mut().expect("being read").progress =
            building(BuildPhase::BuildingParts, 9, 12);
        assert_eq!(notice(&v).bar, ReadingBar::Done(0.75));
        assert_eq!(
            v.reading_status(),
            Some(Message::new(
                keys::VIEWER_STATUS_BUILDING,
                Args::new().number("number", 9.0).number("count", 12.0),
            ))
        );
    }

    /// A file handed over by name (the browser's) is a presentation package by any of its
    /// kinds' extensions, in any case.
    #[test]
    fn every_presentation_package_kind_is_handed_over_as_pptx() {
        for name in [
            "a.pptx", "a.PPTM", "a.ppsx", "a.ppsm", "a.potx", "a.Potm", "a.ppt", "a.PPS", "a.Pot",
        ] {
            assert!(is_pptx(name), "{name}");
        }
        for name in ["a.docx", "a.ppt.txt", "pptx", "a.pptx.txt"] {
            assert!(!is_pptx(name), "{name}");
        }
    }

    /// Bytes read into memory fill the bar as they come.
    #[test]
    fn bytes_read_fill_the_bar() {
        let mut v = Viewer::default();
        v.read_progress("a.pptx", PPTX, 25, 100);
        assert_eq!(
            v.reading_notice().map(|n| n.bar),
            Some(ReadingBar::Done(0.25))
        );
        v.read_all();
        assert_eq!(v.reading_notice().map(|n| n.bar), Some(ReadingBar::Busy));
    }
}
