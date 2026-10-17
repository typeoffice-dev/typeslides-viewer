//! The deck exported to PDF through `slideglance-pdf`: one page a slide at the slide's size,
//! the deck's sections as bookmarks, the slides the deck hides left out unless asked for.
//!
//! An export is not an edit: it draws every slide it exports once, outside the canvas's
//! cache (which keeps a few slides and draws them with their words' geometry), and holds
//! their drawings until the document is written. The bytes depend on the deck and the fonts
//! alone: the document carries `slideglance_pdf::PdfDate::FIXED`, never the clock.

use std::fmt;

use slideglance_pdf::{PdfError, PdfOptions, PdfOutput, PdfPage, export};
use slideglance_render::{RenderError, Rendered, render_slide};

use crate::{Viewer, shown_in_show};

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
}

impl fmt::Display for PdfExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PdfExportError::NotBuilt => write!(f, "no deck has built"),
            PdfExportError::Fonts(e) => write!(f, "the deck's faces: {e}"),
            PdfExportError::Render { slide, error } => write!(f, "slide {}: {error}", slide + 1),
            PdfExportError::Pdf(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for PdfExportError {}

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
            Some(Err(e)) => return Err(PdfExportError::Fonts(e.clone())),
            None => return Err(PdfExportError::NotBuilt),
        };
        let options = fonts.options();
        let drawn: Vec<(usize, Rendered)> = (0..deck.slides.len())
            .filter(|i| hidden || shown_in_show(deck, *i))
            .map(|i| {
                render_slide(deck, i, &options)
                    .map(|r| (i, r))
                    .map_err(|error| PdfExportError::Render { slide: i, error })
            })
            .collect::<Result<_, _>>()?;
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

    /// Exports the deck's shown slides for the app to save ([`Viewer::take_pdf`]).
    pub(crate) fn request_pdf(&mut self) {
        self.pdf = Some(self.export_pdf(false));
    }

    /// The export the viewer's 「Export PDF」 made, once; the app saves it where it saves
    /// files and reports where with [`Viewer::notify`].
    pub fn take_pdf(&mut self) -> Option<Result<PdfOutput, PdfExportError>> {
        self.pdf.take()
    }
}
