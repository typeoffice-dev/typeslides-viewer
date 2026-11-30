//! The PDF export a desktop window runs: a dialog for the file name, the location and the
//! hidden slides, a question when the file exists, the export itself off the UI thread with
//! its progress in the status line, and a bar that says where the file went or why there is
//! none.
//!
//! The export reads a snapshot ([`PdfSnapshot`]), an owned copy of the deck the viewer shows
//! when the export starts and of what draws it. A writer's edit that arrives while the export
//! runs is taken by the session as it always is: the canvas redraws the edited slide and
//! nothing else, and the export keeps the deck it started with, so the PDF is one deck's pages.
//! The copy is made once per export, never per edit.
//!
//! What only the system can do (showing a file in the Finder, opening it) is the app's: it
//! gives the viewer an [`ExportHost`]. The save dialog the dialog's 「위치」 asks for is a
//! request the app takes after the frame ([`App::take_location_request`]) and answers when
//! the user has chosen ([`App::answer_location`]), as it answers 「열기」: no system dialog
//! runs inside a frame. Without a host (the web app) the viewer keeps the earlier one-step
//! export ([`Viewer::take_pdf`]).

use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use egui::Context;
use typecore_apphost::names::PDF_EXTENSION;
use typecore_l10n::{Args, Localizer, Message, ScreenText};

use crate::App;
use crate::hooks::AppHooks;
use crate::hosts::{ExportDialog, ViewerDialog};
use crate::keys;
use crate::settings::PdfFolder;
use typecore_app::jobs::{self, JobEnd, JobId, JobRunner};

use crate::recent::shown_name;

/// What the system does for the export dialog. The app implements it; every method may be
/// called from the UI thread, and the viewer never calls one from the export thread.
pub trait ExportHost: Send + Sync {
    /// What a new export starts from when the presentation shown was handed to the viewer
    /// ([`Viewer::open`]) rather than opened from a path, whose name and the folder it is in
    /// the viewer reads itself ([`App::open_path`]). Without one the user names the file.
    fn defaults(&self) -> ExportDefaults {
        ExportDefaults {
            deck_name: String::new(),
            folder: None,
        }
    }

    /// Shows `file` in the file manager.
    ///
    /// # Errors
    ///
    /// The error of the system call that failed.
    fn reveal(&self, file: &Path) -> io::Result<()>;

    /// Opens `file` in the system's PDF app.
    ///
    /// # Errors
    ///
    /// The error of the system call that failed.
    fn open(&self, file: &Path) -> io::Result<()>;
}

/// The system's save dialog the export dialog's 「위치」 asks the app for: titled `title` (in
/// the UI language), opened on `folder` with `file_name` filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocationRequest {
    pub title: String,
    pub folder: Option<PathBuf>,
    pub file_name: String,
}

/// Where the save dialog the export dialog asked for stands. Bound: one request.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Location {
    /// None is asked for.
    #[default]
    Idle,
    /// Asked for; the app has not taken it yet.
    Asked(LocationRequest),
    /// The app shows it and has not answered.
    Shown,
}

/// What a new export starts from, read from the app when the dialog opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportDefaults {
    /// The presentation's name, which the file name starts as (`<name>.pdf`).
    pub deck_name: String,
    /// The folder the location starts as when none was used before; `None` leaves the
    /// location to the user.
    pub folder: Option<PathBuf>,
}

/// Why an export did not produce its file, as the failure bar states it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExportCause {
    /// There is no slide to export.
    NoSlides,
    /// No presentation has built.
    NotBuilt,
    /// The presentation's fonts could not be read.
    Fonts,
    /// A slide could not be drawn into the PDF.
    Slide {
        /// The slide, from 1.
        number: usize,
        /// What about it.
        fault: SlideFault,
    },
    /// The PDF document could not be put together.
    Document,
    /// The folder does not let the viewer write.
    WriteDenied,
    /// The folder is gone.
    FolderMissing,
    /// The disk is full.
    DiskFull,
    /// The file could not be written for another reason.
    WriteFailed,
    /// A file of that name appeared while the export ran, and the user had not agreed to
    /// replace it.
    Appeared,
    /// The export thread could not be started.
    Unstarted,
    /// The export thread ended without an answer.
    Interrupted,
}

/// A kind of content a saved PDF does not carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeftOutKind {
    /// Text drawn as outlines only: it cannot be selected or searched in the PDF.
    Text,
    /// Part of an SVG picture the PDF cannot carry.
    SvgPicture,
}

/// One kind of content left out, and the pages of the document it is left out of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftOut {
    /// What was left out.
    pub kind: LeftOutKind,
    /// The pages, from 1, in document order.
    pub pages: Vec<usize>,
}

/// What stopped a slide from being drawn into the PDF.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlideFault {
    /// The slide's content could not be drawn.
    Content,
    /// A picture could not be read.
    Picture,
    /// An effect could not be drawn.
    Effect,
    /// A link cannot be written into a document.
    Link,
    /// A face the slide's text needs is missing.
    Face,
}

/// Where the export is, for the commands and the tests around the viewer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExportStage {
    /// Nothing is asked and nothing runs.
    Idle,
    /// The dialog is open.
    Dialog,
    /// The question about replacing the file is open.
    Overwrite,
    /// The export runs: `done` of `total` slides are drawn.
    Running {
        /// Slides drawn.
        done: usize,
        /// Slides to draw.
        total: usize,
    },
    /// The file is saved and the bar says so.
    Saved {
        /// The file's name.
        file: String,
        /// The folder's name.
        folder: String,
        /// What the document left out, by kind and the pages it left it out of; empty when every
        /// page is whole.
        left_out: Vec<LeftOut>,
    },
    /// The export failed and the bar says why.
    Failed(ExportCause),
}

/// The dialog's values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Form {
    /// The file name as typed.
    pub name: String,
    /// The folder the file goes in.
    pub folder: Option<PathBuf>,
    /// Whether the slides the presentation hides are exported too.
    pub hidden: bool,
    /// Whether the user agreed to replace a file of that name.
    pub replace: bool,
}

impl Form {
    /// The file name with its extension, or `None` when what was typed cannot name a file.
    pub(crate) fn file_name(&self) -> Option<String> {
        let typed = self.name.trim();
        let stem = match typed.len().checked_sub(PDF_EXTENSION.len()) {
            Some(at)
                if typed.is_char_boundary(at)
                    && typed[at..].eq_ignore_ascii_case(PDF_EXTENSION) =>
            {
                &typed[..at]
            }
            _ => typed,
        };
        let stem = stem.trim();
        let named =
            !stem.is_empty() && stem != "." && stem != ".." && !stem.contains(['/', '\\', '\0']);
        named.then(|| format!("{stem}{PDF_EXTENSION}"))
    }

    /// The path the PDF is written to.
    pub(crate) fn target(&self) -> Option<PathBuf> {
        Some(self.folder.as_ref()?.join(self.file_name()?))
    }
}

/// The state of the export the viewer holds. Bound: one stage, so one dialog, one question,
/// one running export (one entry of the job runner, which holds one job) or one bar.
pub(crate) struct Export {
    pub host: Option<Arc<dyn ExportHost>>,
    pub stage: Stage,
    /// The save dialog asked for by the dialog's 「위치」.
    pub location: Location,
    /// The folder of the last saved PDF, where the next dialog starts.
    pub last_folder: Option<PathBuf>,
    /// Runs the export thread; how many pages left something out, or why it failed.
    pub jobs: JobRunner<Vec<LeftOut>, ExportCause>,
}

impl Default for Export {
    fn default() -> Self {
        Export {
            host: None,
            stage: Stage::Idle,
            location: Location::Idle,
            last_folder: None,
            jobs: JobRunner::new(1),
        }
    }
}

#[derive(Default)]
pub(crate) enum Stage {
    #[default]
    Idle,
    Running(Run),
    Saved(Finished),
    Failed(Failed),
}

pub(crate) struct Run {
    pub form: Form,
    pub total: usize,
    pub job: JobId,
}

pub(crate) struct Finished {
    pub path: PathBuf,
    pub file: String,
    pub folder: String,
    pub left_out: Vec<LeftOut>,
}

pub(crate) struct Failed {
    pub form: Form,
    pub cause: ExportCause,
}

/// The app's code of this module, written over what the product hands it ([`AppHooks`]).
pub(crate) trait ExportCore: AppHooks {
    /// The folder the export dialog's location starts as: what the settings ask for (the
    /// last folder a PDF was saved in, the documents folder, or the folder the presentation's
    /// own folder is in), the folder `beside` names when the setting's folder is not known.
    fn export_start_folder(&self, beside: Option<PathBuf>) -> Option<PathBuf> {
        let last = self.app().export.last_folder.clone();
        match self.app_settings().pdf_folder() {
            PdfFolder::Last => last.or(beside),
            PdfFolder::Documents => dirs::document_dir().or(last).or(beside),
            PdfFolder::Beside => beside.or(last),
        }
    }

    fn finished(&mut self, form: Form, left_out: Vec<LeftOut>) -> Stage {
        let (Some(path), Some(file)) = (form.target(), form.file_name()) else {
            return Stage::Failed(Failed {
                form,
                cause: ExportCause::WriteFailed,
            });
        };
        let folder = path
            .parent()
            .map(|p| {
                p.file_name().map_or_else(
                    || shown_name(&p.display().to_string()),
                    |n| shown_name(&n.to_string_lossy()),
                )
            })
            .unwrap_or_default();
        self.app_mut().export.last_folder = form.folder.clone();
        if self.app_settings().pdf_open() {
            self.app_mut().open_export(&path, &file);
        }
        Stage::Saved(Finished {
            path,
            file,
            folder,
            left_out,
        })
    }

    /// Takes the end of a running export, and asks for the next look while it runs.
    fn poll_export(&mut self, ctx: &Context) {
        let ends = jobs::poll(&mut self.app_mut().export.jobs, ctx);
        let Stage::Running(run) = &self.app_mut().export.stage else {
            return;
        };
        let Some((_, end)) = ends.into_iter().find(|(id, _)| *id == run.job) else {
            return;
        };
        let Stage::Running(run) = std::mem::take(&mut self.app_mut().export.stage) else {
            return;
        };
        self.app_mut().export.stage = match end {
            JobEnd::Done(left_out) => self.finished(run.form, left_out),
            JobEnd::Failed(cause) => Stage::Failed(Failed {
                form: run.form,
                cause,
            }),
            JobEnd::Interrupted => Stage::Failed(Failed {
                form: run.form,
                cause: ExportCause::Interrupted,
            }),
        };
    }
}

impl<H: AppHooks + ?Sized> ExportCore for H {}

impl App {
    /// Gives the viewer the system's part of the export; from now on the toolbar's 「PDF로
    /// 내보내기」 opens the dialog instead of exporting at once.
    pub fn set_export_host(&mut self, host: Arc<dyn ExportHost>) {
        self.export.host = Some(host);
    }

    /// The save dialog the export dialog's 「위치」 asked for since the last call, which the app
    /// shows after the frame and answers with [`App::answer_location`]. While it is shown,
    /// 「위치」 asks for nothing more.
    pub fn take_location_request(&mut self) -> Option<LocationRequest> {
        match std::mem::take(&mut self.export.location) {
            Location::Asked(request) => {
                self.export.location = Location::Shown;
                Some(request)
            }
            other => {
                self.export.location = other;
                None
            }
        }
    }

    /// The file the user chose in the save dialog, `None` when they cancelled: the export
    /// dialog, if it is still open, takes its name and folder.
    pub fn answer_location(&mut self, chosen: Option<PathBuf>) {
        self.export.location = Location::Idle;
        let (Some(chosen), Some(ViewerDialog::Export(ExportDialog::Form(form)))) =
            (chosen, self.hosts.dialogs.current())
        else {
            return;
        };
        let mut form = form.clone();
        take_location(&mut form, &chosen);
        self.hosts
            .dialogs
            .open(ViewerDialog::Export(ExportDialog::Form(form)));
    }

    /// Asks the app for the save dialog over `form`, titled `title`, unless one is asked for
    /// or shown already; the frame after this one takes it.
    pub(crate) fn ask_location(&mut self, ctx: &Context, title: &str, form: &Form) {
        if self.export.location == Location::Idle {
            self.export.location = Location::Asked(location_request(title, form));
            ctx.request_repaint();
        }
    }

    /// Where the export is.
    #[must_use]
    pub fn pdf_export_stage(&self) -> ExportStage {
        match self.hosts.dialogs.current() {
            Some(ViewerDialog::Export(ExportDialog::Form(_)) | ViewerDialog::Download(_)) => {
                return ExportStage::Dialog;
            }
            Some(ViewerDialog::Export(ExportDialog::Overwrite(_))) => {
                return ExportStage::Overwrite;
            }
            Some(
                ViewerDialog::Product
                | ViewerDialog::Failure(_)
                | ViewerDialog::Fonts(_)
                | ViewerDialog::Password(_)
                | ViewerDialog::Unverified(_)
                | ViewerDialog::Repair(_),
            )
            | None => {}
        }
        match &self.export.stage {
            Stage::Idle => ExportStage::Idle,
            Stage::Running(run) => ExportStage::Running {
                done: self.export.jobs.progress(run.job).map_or(0, |p| p.done),
                total: run.total,
            },
            Stage::Saved(done) => ExportStage::Saved {
                file: done.file.clone(),
                folder: done.folder.clone(),
                left_out: done.left_out.clone(),
            },
            Stage::Failed(failed) => ExportStage::Failed(failed.cause.clone()),
        }
    }

    /// Drops the export of the presentation that was shown: a running one stops at its next
    /// slide, and the dialog, the question and the bar go.
    pub(crate) fn reset_export(&mut self) {
        self.export.jobs.cancel_all();
        self.export.stage = Stage::Idle;
        self.hosts.dialogs.close();
    }

    /// Shows `folder` in the file manager (설정 › 글꼴 「Finder에서 보기」).
    pub(crate) fn reveal_folder(&mut self, folder: &Path) {
        let Some(host) = self.export.host.clone() else {
            return;
        };
        if host.reveal(folder).is_err() {
            self.notify(Message::from(keys::VIEWER_REASON_FOLDER_UNREADABLE));
        }
    }

    /// Shows the saved file in the file manager.
    pub(crate) fn reveal_export(&mut self, path: &Path, file: &str) {
        let Some(host) = self.export.host.clone() else {
            return;
        };
        if host.reveal(path).is_err() {
            self.notify(Message::new(
                keys::VIEWER_PDF_OPEN_FAILED,
                Args::new().text("file", file),
            ));
        }
    }

    /// Opens the saved file in the system's PDF app.
    pub(crate) fn open_export(&mut self, path: &Path, file: &str) {
        let Some(host) = self.export.host.clone() else {
            return;
        };
        if host.open(path).is_err() {
            self.notify(Message::new(
                keys::VIEWER_PDF_OPEN_FAILED,
                Args::new().text("file", file),
            ));
        }
    }

    /// The status line's progress text while an export runs.
    pub(crate) fn export_progress(&self) -> Option<ScreenText> {
        let Stage::Running(run) = &self.export.stage else {
            return None;
        };
        Some(
            self.l10n.text_with(
                keys::VIEWER_PDF_PROGRESS,
                &Args::new()
                    .number(
                        "done",
                        self.export.jobs.progress(run.job).map_or(0, |p| p.done) as f64,
                    )
                    .number("total", run.total as f64),
            ),
        )
    }
}

pub(crate) fn cause_of_io(error: &io::Error) -> ExportCause {
    match error.kind() {
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => {
            ExportCause::WriteDenied
        }
        io::ErrorKind::NotFound => ExportCause::FolderMissing,
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => ExportCause::DiskFull,
        _ => ExportCause::WriteFailed,
    }
}

/// The save dialog `form`'s 「위치」 asks for, titled `title`: on the form's folder with its
/// file name.
pub(crate) fn location_request(title: &str, form: &Form) -> LocationRequest {
    LocationRequest {
        title: title.to_owned(),
        folder: form.folder.clone(),
        file_name: form.file_name().unwrap_or_else(|| form.name.clone()),
    }
}

/// Takes the file `chosen` in the save dialog as `form`'s name and folder.
fn take_location(form: &mut Form, chosen: &Path) {
    if let Some(file) = chosen.file_name() {
        form.name = shown_name(&file.to_string_lossy());
    }
    if let Some(folder) = chosen.parent() {
        form.folder = Some(folder.to_path_buf());
    }
    form.replace = false;
}

/// The failure bar's cause in the UI language.
pub(crate) fn cause_text(l10n: &Localizer, cause: &ExportCause) -> ScreenText {
    let slide =
        |key, number: usize| l10n.text_with(key, &Args::new().number("number", number as f64));
    match cause {
        ExportCause::NoSlides => l10n.text(keys::VIEWER_PDF_CAUSE_NO_SLIDES),
        ExportCause::NotBuilt => l10n.text(keys::VIEWER_PDF_CAUSE_NOT_BUILT),
        ExportCause::Fonts => l10n.text(keys::VIEWER_PDF_CAUSE_FONTS),
        ExportCause::Slide { number, fault } => slide(
            match fault {
                SlideFault::Content => keys::VIEWER_PDF_CAUSE_SLIDE,
                SlideFault::Picture => keys::VIEWER_PDF_CAUSE_PICTURE,
                SlideFault::Effect => keys::VIEWER_PDF_CAUSE_EFFECT,
                SlideFault::Link => keys::VIEWER_PDF_CAUSE_LINK,
                SlideFault::Face => keys::VIEWER_PDF_CAUSE_FACE,
            },
            *number,
        ),
        ExportCause::Document => l10n.text(keys::VIEWER_PDF_CAUSE_DOCUMENT),
        ExportCause::WriteDenied => l10n.text(keys::VIEWER_PDF_CAUSE_WRITE_DENIED),
        ExportCause::FolderMissing => l10n.text(keys::VIEWER_PDF_CAUSE_FOLDER_MISSING),
        ExportCause::DiskFull => l10n.text(keys::VIEWER_PDF_CAUSE_DISK_FULL),
        ExportCause::WriteFailed => l10n.text(keys::VIEWER_PDF_CAUSE_WRITE_FAILED),
        ExportCause::Appeared => l10n.text(keys::VIEWER_PDF_CAUSE_APPEARED),
        ExportCause::Unstarted => l10n.text(keys::VIEWER_PDF_CAUSE_UNSTARTED),
        ExportCause::Interrupted => l10n.text(keys::VIEWER_PDF_CAUSE_INTERRUPTED),
    }
}

/// Writes `bytes` to `target` whole or not at all: to a new file of its own beside it, then
/// placed at `target`, so a failure leaves no half-written PDF and no file of that name that
/// was not there; and nothing already at the part's path is written through.
pub(crate) fn write_whole(target: &Path, bytes: &[u8], replace: bool) -> Result<(), ExportCause> {
    let (mut file, part) = create_part(target)?;
    let placed = file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|e| cause_of_io(&e))
        .and_then(|()| {
            drop(file);
            place(&part, target, replace)
        });
    // The part file is ours alone; once placed by rename it is gone already, and a hard link
    // leaves it as a second name.
    if placed.is_err() || !replace {
        let _ = fs::remove_file(&part);
    }
    placed
}

/// Creates a part file beside `target` under a name of its own.
fn create_part(target: &Path) -> Result<(fs::File, PathBuf), ExportCause> {
    let Some(name) = target.file_name() else {
        return Err(ExportCause::WriteFailed);
    };
    for _ in 0..PART_ATTEMPTS {
        let mut part_name = std::ffi::OsString::from(".");
        part_name.push(name);
        part_name.push(format!(
            ".{}-{}.part",
            std::process::id(),
            PARTS.fetch_add(1, Ordering::Relaxed)
        ));
        let part = target.with_file_name(part_name);
        match create_new(&part) {
            Ok(file) => return Ok((file, part)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(cause_of_io(&e)),
        }
    }
    Err(ExportCause::WriteFailed)
}

/// Puts `part` at `target`: over what is there when `replace`, otherwise only when nothing is
/// there. The no-clobber placement is a hard link, which the system refuses when `target`
/// exists; a file system without hard links gets a check and a rename.
fn place(part: &Path, target: &Path, replace: bool) -> Result<(), ExportCause> {
    if replace {
        return fs::rename(part, target).map_err(|e| cause_of_io(&e));
    }
    match fs::hard_link(part, target) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Err(ExportCause::Appeared),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Err(cause_of_io(&e)),
        Err(_) if target.exists() => Err(ExportCause::Appeared),
        Err(_) => fs::rename(part, target).map_err(|e| cause_of_io(&e)),
    }
}

/// Gives the part files of this process their own names.
static PARTS: AtomicUsize = AtomicUsize::new(0);

/// How many names a part file is tried under before the write fails.
const PART_ATTEMPTS: usize = 8;

/// Creates the file `path` and no other: an existing file or a symlink (even a dangling one) at
/// `path` is refused, never written through.
fn create_new(path: &Path) -> io::Result<fs::File> {
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
}

#[cfg(test)]
mod tests;
