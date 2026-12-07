//! The presentation's part of `export`.

use crate::Viewer;
use crate::pdf::{Notices, PdfExportError, build_pdf, exported_slides, unshown_mark};
use egui::Context;
use std::path::Path;
use std::sync::Arc;
use typecore_app::export::ExportCause;
use typecore_app::export::ExportCore;
use typecore_app::export::ExportDefaults;
use typecore_app::export::Failed;
use typecore_app::export::Form;
use typecore_app::export::LeftOut;
use typecore_app::export::LeftOutKind;
use typecore_app::export::PageFault;
use typecore_app::export::Run;
use typecore_app::export::Stage;
use typecore_app::export::write_whole;
use typecore_app::hosts::ExportDialog;
use typecore_app::hosts::ViewerDialog;
use typecore_app::jobs::{self, JobControl};
use typecore_panels::shown::Shown;
use typecore_pdf::{PdfError, PdfOutput, Undrawn, UndrawnKind, UnshownMark};
use typeslides_canvas::DeckFonts;
use typeslides_model::deck::Deck;
use typeslides_panels::SlidesShownOf;
use typeslides_session::pdf_file_name;

impl Viewer {
    /// Opens the export dialog; the one-step export without a host
    /// ([`Viewer::take_pdf`]). Nothing happens while an export runs, while no slide exists,
    /// or in a show view.
    pub fn begin_pdf_export(&mut self) {
        if !self.pdf_export_available() || self.slides.view.is_show() {
            return;
        }
        let Some(host) = self.app.export().host.clone() else {
            self.begin_download();
            return;
        };
        if self.app.hosts().dialogs.current().is_some() {
            return;
        }
        let defaults = match (self.opened(), self.document_name()) {
            (Some((path, _)), Some(document_name)) => ExportDefaults {
                document_name,
                folder: path.parent().map(Path::to_path_buf),
            },
            _ => host.defaults(),
        };
        self.app.export_mut().stage = Stage::Idle;
        let folder = self.export_start_folder(defaults.folder);
        self.app
            .hosts_mut()
            .dialogs
            .open(ViewerDialog::Export(ExportDialog::Form(Form {
                name: pdf_file_name(&defaults.document_name),
                folder,
                hidden: self.slides.settings.pdf_hidden,
                replace: false,
            })));
    }
}

impl Viewer {
    /// Whether a PDF export can start: a slide exists and none runs.
    #[must_use]
    pub fn pdf_export_available(&self) -> bool {
        self.slide_count() > 0 && !matches!(self.app.export().stage, Stage::Running(_))
    }

    /// How many slides the dialog's check box would add, and how many pages the export has
    /// with and without them: `(hidden, shown)`.
    pub(crate) fn export_counts(&self) -> (usize, usize) {
        self.slide_counts()
    }
}

impl Viewer {
    /// A copy of the presentation as it stands to export from another thread: the slides it
    /// does not hide, and the hidden ones too when `hidden`.
    ///
    /// # Errors
    ///
    /// [`PdfExportError::NotBuilt`] when no presentation has built, and
    /// [`PdfExportError::Fonts`] when its faces could not be read.
    pub fn pdf_snapshot(&self, hidden: bool) -> Result<PdfSnapshot, PdfExportError> {
        let session = self.app.shown().ok_or(PdfExportError::NotBuilt)?;
        let built = session.built().ok_or(PdfExportError::NotBuilt)?;
        let fonts = match self.app.shown().and_then(Shown::deck_fonts) {
            Some(Ok(fonts)) => fonts.clone(),
            Some(Err(e)) => return Err(PdfExportError::Fonts(e.to_string())),
            None => return Err(PdfExportError::NotBuilt),
        };
        Ok(PdfSnapshot {
            notices: Notices::of(self.app.l10n(), built.deck.slides.len()),
            unshown: unshown_mark(session.fonts(), self.app.language(), self.app.l10n()),
            deck: Arc::clone(&built.deck),
            fonts,
            hidden,
        })
    }

    /// Starts the export of `form`, or asks first when its file exists and the user has not
    /// agreed to replace it.
    pub(crate) fn submit_export(&mut self, form: Form, ctx: &Context) {
        let Some(target) = form.target() else {
            self.app
                .hosts_mut()
                .dialogs
                .open(ViewerDialog::Export(ExportDialog::Form(form)));
            return;
        };
        if !form.replace && target.exists() {
            self.app
                .hosts_mut()
                .dialogs
                .open(ViewerDialog::Export(ExportDialog::Overwrite(form)));
            return;
        }
        let snapshot = match self.pdf_snapshot(form.hidden) {
            Ok(snapshot) => snapshot,
            Err(e) => {
                let cause = match e {
                    PdfExportError::Fonts(_) => ExportCause::Fonts,
                    _ => ExportCause::NotBuilt,
                };
                self.app.export_mut().stage = Stage::Failed(Failed { form, cause });
                return;
            }
        };
        let total = snapshot.page_count();
        let replace = form.replace;
        let started = self.app.export_mut().jobs.start(
            jobs::waker(ctx),
            "typeslides-pdf-export",
            total,
            move |control| run(&snapshot, &target, replace, control),
        );
        match started {
            Ok(job) => self.app.export_mut().stage = Stage::Running(Run { form, total, job }),
            Err(_) => {
                self.app.export_mut().stage = Stage::Failed(Failed {
                    form,
                    cause: ExportCause::Unstarted,
                });
            }
        }
    }
}

/// The presentation as it stands and what draws it, to export from any thread: the build's
/// deck and the faces its words are drawn in, both shared with the window, so taking it
/// copies nothing and an edit made meanwhile leaves it as it was.
pub struct PdfSnapshot {
    deck: Arc<Deck>,
    fonts: DeckFonts,
    hidden: bool,
    /// What a page says in place of a slide waiting for a font group not fetched.
    notices: Notices,
    /// How a picture that cannot be shown is marked in its box.
    unshown: Option<UnshownMark>,
}

impl PdfSnapshot {
    /// How many pages the export has.
    #[must_use]
    pub fn page_count(&self) -> usize {
        exported_slides(&self.deck, self.hidden).len()
    }

    /// The slides drawn into a PDF document, in deck order; the export of
    /// [`Viewer::export_pdf`] over the copy.
    ///
    /// # Errors
    ///
    /// [`PdfExportError`] when the deck's faces cannot be read, a slide cannot be drawn, or
    /// the pages cannot be written.
    pub fn export(&self) -> Result<PdfOutput, PdfExportError> {
        self.export_with(&mut |_| true)
    }

    /// [`PdfSnapshot::export`], told after each slide drawn how many are drawn; `step`
    /// answers whether to go on, and an export it stops is [`PdfExportError::Cancelled`].
    ///
    /// # Errors
    ///
    /// As [`PdfSnapshot::export`], and [`PdfExportError::Cancelled`].
    pub fn export_with(
        &self,
        step: &mut dyn FnMut(usize) -> bool,
    ) -> Result<PdfOutput, PdfExportError> {
        let slides = exported_slides(&self.deck, self.hidden);
        build_pdf(
            &self.deck,
            &self.fonts.options(),
            &slides,
            &self.notices,
            self.unshown.as_ref(),
            step,
        )
    }

    /// The slide a page of the document is, from 0.
    fn slide_of_page(&self, page: usize) -> Option<usize> {
        exported_slides(&self.deck, self.hidden)
            .get(page.checked_sub(1)?)
            .copied()
    }

    /// The failure bar's cause for an export error.
    fn cause_of(&self, error: &PdfExportError) -> ExportCause {
        let at = |page: usize, fault: PageFault| match self.slide_of_page(page) {
            Some(slide) => ExportCause::Page {
                number: slide + 1,
                fault,
            },
            None => ExportCause::Document,
        };
        match error {
            PdfExportError::NotBuilt => ExportCause::NotBuilt,
            PdfExportError::Fonts(_) => ExportCause::Fonts,
            PdfExportError::Render { slide, .. } => ExportCause::Page {
                number: slide + 1,
                fault: PageFault::Content,
            },
            PdfExportError::Pdf(PdfError::NoPages) => ExportCause::NoPages,
            PdfExportError::Pdf(PdfError::Invalid { page, .. }) => at(*page, PageFault::Content),
            PdfExportError::Pdf(PdfError::NoFace { page, .. }) => at(*page, PageFault::Face),
            PdfExportError::Pdf(PdfError::Image { page, .. }) => at(*page, PageFault::Picture),
            PdfExportError::Pdf(PdfError::Raster { page, .. }) => at(*page, PageFault::Effect),
            PdfExportError::Pdf(PdfError::UnsafeLink { page, .. }) => at(*page, PageFault::Link),
            PdfExportError::Cancelled => ExportCause::Document,
        }
    }
}

/// The export thread's work: draws the snapshot and writes the file; the answer is what the
/// document left out.
pub(crate) fn run(
    snapshot: &PdfSnapshot,
    target: &Path,
    replace: bool,
    control: &JobControl,
) -> Result<Vec<LeftOut>, ExportCause> {
    let output = snapshot
        .export_with(&mut |drawn| control.step(drawn))
        .map_err(|e| snapshot.cause_of(&e))?;
    if control.cancelled() {
        return Err(ExportCause::Interrupted);
    }
    write_whole(target, &output.pdf, replace)?;
    Ok(left_out(&output.undrawn))
}

/// What the document left out, by kind in the order of [`LeftOutKind`], each with its pages.
fn left_out(undrawn: &[Undrawn]) -> Vec<LeftOut> {
    [
        (UndrawnKind::Text, LeftOutKind::Text),
        (UndrawnKind::SvgPicture, LeftOutKind::SvgPicture),
        (UndrawnKind::Picture, LeftOutKind::Picture),
    ]
    .into_iter()
    .filter_map(|(drawn_kind, kind)| {
        let mut pages: Vec<usize> = undrawn
            .iter()
            .filter(|u| u.kind == drawn_kind)
            .map(|u| u.page)
            .collect();
        pages.sort_unstable();
        pages.dedup();
        (!pages.is_empty()).then_some(LeftOut { kind, pages })
    })
    .collect()
}

#[cfg(test)]
mod tests;
