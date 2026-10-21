//! The deck exported to PDF through `slideglance-pdf`: one page a slide at the slide's size,
//! the deck's sections as bookmarks, the slides the deck hides left out unless asked for.
//!
//! An export is not an edit: it draws every slide it exports once, outside the canvas's
//! cache (which keeps a few slides and draws them with their words' geometry), and holds
//! their drawings until the document is written. The bytes depend on the deck and the fonts
//! alone: the document carries `slideglance_pdf::PdfDate::FIXED`, never the clock.

use std::fmt;

use slideglance_l10n::{Args, Message};
use slideglance_model::deck::Deck;
use slideglance_pdf::{PdfError, PdfOptions, PdfOutput, PdfPage, export};
use slideglance_render::{RenderError, RenderOptions, Rendered, render_slide};

use crate::{Viewer, keys, reason, shown_in_show};

/// Why the deck could not be exported.
#[derive(Debug)]
pub enum PdfExportError {
    /// No deck is open, or the one open has not built.
    NotBuilt,
    /// The deck's faces could not be read.
    Fonts(String),
    /// The renderer refused this slide, from 0.
    Render { slide: usize, error: RenderError },
    /// The PDF backend refused the pages.
    Pdf(PdfError),
    /// The export was stopped before it ended.
    Cancelled,
}

impl fmt::Display for PdfExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PdfExportError::NotBuilt => write!(f, "no deck has built"),
            PdfExportError::Fonts(e) => write!(f, "the deck's faces: {e}"),
            PdfExportError::Render { slide, error } => write!(f, "slide {}: {error}", slide + 1),
            PdfExportError::Pdf(e) => write!(f, "{e}"),
            PdfExportError::Cancelled => write!(f, "the export was stopped"),
        }
    }
}

impl std::error::Error for PdfExportError {}

/// The slides of `deck` an export takes: every slide the deck does not hide, and the hidden
/// ones too when `hidden`, in deck order.
pub(crate) fn exported_slides(deck: &Deck, hidden: bool) -> Vec<usize> {
    (0..deck.slides.len())
        .filter(|i| hidden || shown_in_show(deck, *i))
        .collect()
}

/// The deck's `slides` drawn, one page each, and written as one PDF document. `step` is told
/// how many slides are drawn after each one and answers whether to go on.
///
/// # Errors
///
/// [`PdfExportError::Render`] for a slide the renderer refuses, [`PdfExportError::Pdf`] when
/// the pages cannot be written, [`PdfExportError::Cancelled`] when `step` stops the export.
pub(crate) fn build_pdf(
    deck: &Deck,
    options: &RenderOptions<'_>,
    slides: &[usize],
    step: &mut dyn FnMut(usize) -> bool,
) -> Result<PdfOutput, PdfExportError> {
    let mut drawn: Vec<(usize, Rendered)> = Vec::with_capacity(slides.len());
    for &i in slides {
        let rendered = render_slide(deck, i, options)
            .map_err(|error| PdfExportError::Render { slide: i, error })?;
        drawn.push((i, rendered));
        if !step(drawn.len()) {
            return Err(PdfExportError::Cancelled);
        }
    }
    let section = |i: usize| {
        let key = &deck.slides[i].key;
        deck.sections
            .iter()
            .find(|s| s.slides.contains(key))
            .map(|s| s.name.as_str())
    };
    let pages: Vec<PdfPage<'_>> = drawn
        .iter()
        .map(|(i, r)| PdfPage {
            section: section(*i),
            ..PdfPage::new(&r.list, r.faces.as_slice())
        })
        .collect();
    export(&pages, &PdfOptions::default()).map_err(PdfExportError::Pdf)
}

impl PdfExportError {
    /// The sentence that says why, in the UI language: never the error's own text.
    #[must_use]
    pub fn reason(&self) -> Message {
        match self {
            PdfExportError::NotBuilt | PdfExportError::Pdf(PdfError::NoPages) => {
                Message::from(keys::VIEWER_REASON_PDF_NO_SLIDES)
            }
            PdfExportError::Fonts(_) => Message::from(keys::VIEWER_REASON_DECK_FONT),
            PdfExportError::Cancelled => Message::from(keys::VIEWER_REASON_PDF_NO_SLIDES),
            PdfExportError::Render { slide, error } => Message::new(
                keys::VIEWER_REASON_PDF_SLIDE,
                Args::new()
                    .number("number", *slide as f64 + 1.0)
                    .message("reason", reason::render_error(error)),
            ),
            PdfExportError::Pdf(
                PdfError::Invalid { page, .. }
                | PdfError::NoFace { page, .. }
                | PdfError::Image { page, .. }
                | PdfError::Raster { page, .. }
                | PdfError::UnsafeLink { page, .. },
            ) => Message::new(
                keys::VIEWER_REASON_PDF_PAGE,
                Args::new().number("number", *page as f64),
            ),
        }
    }

    /// The message that reports the failure: what could not be done and why.
    #[must_use]
    pub fn message(&self) -> Message {
        Message::new(
            keys::VIEWER_PDF_FAILURE,
            Args::new().message("reason", self.reason()),
        )
    }
}

impl Viewer {
    /// The deck as a PDF document: every slide the deck does not hide, and the hidden ones
    /// too when `hidden`, in deck order.
    ///
    /// # Errors
    ///
    /// [`PdfExportError`] when no deck has built, its faces cannot be read, a slide cannot be
    /// drawn, or the pages cannot be written.
    pub fn export_pdf(&self, hidden: bool) -> Result<PdfOutput, PdfExportError> {
        let session = self.session.as_ref().ok_or(PdfExportError::NotBuilt)?;
        let deck = &session.built().ok_or(PdfExportError::NotBuilt)?.deck;
        let fonts = match &self.fonts {
            Some(Ok(fonts)) => fonts,
            Some(Err(e)) => return Err(PdfExportError::Fonts(e.to_string())),
            None => return Err(PdfExportError::NotBuilt),
        };
        let slides = exported_slides(deck, hidden);
        build_pdf(deck, &fonts.options(), &slides, &mut |_| true)
    }

    /// Exports the deck's shown slides for the app to save ([`Viewer::take_pdf`]).
    pub(crate) fn request_pdf(&mut self) {
        self.pdf = Some(self.export_pdf(self.settings.pdf_hidden));
    }

    /// The export the viewer's 「Export PDF」 made, once; the app saves it where it saves
    /// files and reports where with [`Viewer::notify`].
    pub fn take_pdf(&mut self) -> Option<Result<PdfOutput, PdfExportError>> {
        self.pdf.take()
    }
}
