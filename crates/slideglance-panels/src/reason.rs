//! Why a slide could not be drawn or a presentation could not be read, as a sentence in the UI
//! language: the one answer both apps give for a canvas error (the show's
//! [`crate::show::ShowHost::failed_reason`], a slide card, an export) and for a presentation that
//! did not build or open (a presentation a link plays in a show among them). The shared
//! sentences are [`typecore_panels::reason`]'s; this module gives them the presentation's words
//! ([`REASON_TEXTS`]) and tells the deck's own refusals ([`SlidesReasons`]).
//!
//! The matches name every variant of the canvas's, the deck's and the package's error types, so
//! a kind added there fails to compile here until it has a sentence.

use slideglance_canvas::CanvasError;
use slideglance_doc::DeckError;
use slideglance_pptx::{DisassembleError, MergeError, PptxError};
use typecore_doc::DocError;
use typecore_l10n::Message;
// The shared module holds functions of the same names, which these give the presentation's words.
use typecore_panels::keys::{
    VIEWER_REASON_ENCRYPTED, VIEWER_REASON_NEEDS_REPAIR, VIEWER_REASON_READ_FAILED,
    VIEWER_REASON_UNKNOWN,
};
use typecore_panels::reason as shared;
use typecore_panels::reason::{ProductReasons, ReasonTexts};
use typecore_render::RenderError;

use crate::keys;

/// The presentation's words in the shared sentences.
pub const REASON_TEXTS: ReasonTexts = ReasonTexts {
    page_unreadable: keys::VIEWER_REASON_SLIDE,
    page_unsupported: keys::VIEWER_REASON_SLIDE_UNSUPPORTED,
    script_failed: keys::VIEWER_REASON_SCRIPT,
    structure_too_large: keys::VIEWER_REASON_TOO_MUCH_STRUCTURE,
    part_too_large: keys::VIEWER_REASON_PART_TOO_LARGE,
};

/// What the presentation tells of its deck's refusals.
#[derive(Clone, Copy, Debug, Default)]
pub struct SlidesReasons;

impl ProductReasons for SlidesReasons {
    fn texts(&self) -> &ReasonTexts {
        &REASON_TEXTS
    }

    fn product_error(&self, error: &DocError) -> Message {
        match error.product::<DeckError>() {
            Some(DeckError::Assemble(_)) => Message::from(keys::VIEWER_REASON_STRUCTURE),
            Some(DeckError::Write(e) | DeckError::Read(e)) => pptx_error(e),
            Some(DeckError::Disassemble(e)) => disassemble_error(e),
            Some(DeckError::Layout(_)) => Message::from(keys::VIEWER_REASON_LAYOUT),
            // A clipboard package is not read by a show or an open.
            Some(DeckError::Clip(_)) => Message::from(VIEWER_REASON_UNKNOWN),
            Some(DeckError::Merge(e)) => merge_error(e),
            // Every error of a presentation's build is the deck's.
            None => Message::from(VIEWER_REASON_UNKNOWN),
        }
    }
}

/// Why a slide could not be drawn.
#[must_use]
pub fn canvas_error(error: &CanvasError) -> Message {
    match error {
        CanvasError::Render(e) => render_error(e),
        CanvasError::NoSlide(_)
        | CanvasError::MissingFace(_)
        | CanvasError::Raster(_)
        | CanvasError::Faces(_)
        | CanvasError::Playback(_)
        | CanvasError::Stopped
        // Only edit mode's words drawn before they are built fail so.
        | CanvasError::Merge(_)
        // Only edit mode's picture drawn from the pixels of its corrections' drag fails so.
        | CanvasError::Retouch(_)
        | CanvasError::ImageTable
        // Only a host's request for pixels fails so; no screen draws it.
        | CanvasError::BadWidth(_)
        | CanvasError::NoSize
        | CanvasError::Busy
        // Only a layout gallery asks for a layout's picture.
        | CanvasError::NoLayout(_, _) => Message::from(keys::VIEWER_REASON_SLIDE),
    }
}

/// Why the renderer refused a slide.
#[must_use]
pub fn render_error(error: &RenderError) -> Message {
    shared::render_error(error, &REASON_TEXTS)
}

/// Why the presentation could not be built.
#[must_use]
pub fn doc_error(error: &DocError) -> Message {
    shared::doc_error(error, &SlidesReasons)
}

fn disassemble_error(error: &DisassembleError) -> Message {
    match error {
        DisassembleError::NoPresentation => Message::from(keys::VIEWER_REASON_NO_PRESENTATION),
        DisassembleError::MissingPart(_) | DisassembleError::Relationships { .. } => {
            Message::from(keys::VIEWER_REASON_NOT_PACKAGE)
        }
    }
}

/// Why an edit could not be written into the package the presentation was imported from.
#[must_use]
pub fn merge_error(error: &MergeError) -> Message {
    match error {
        MergeError::Package(e) => pptx_error(e),
        MergeError::Xml { .. } | MergeError::Relationships(_) => {
            Message::from(keys::VIEWER_REASON_MERGE_PARTS)
        }
        MergeError::Strict => Message::from(keys::VIEWER_REASON_MERGE_STRICT),
    }
}

/// Why a PPTX package could not be read.
#[must_use]
pub fn pptx_error(error: &PptxError) -> Message {
    match error {
        PptxError::Zip(_) => Message::from(keys::VIEWER_REASON_NOT_PACKAGE),
        PptxError::Io(_) => Message::from(VIEWER_REASON_READ_FAILED),
        PptxError::Encrypted => Message::from(VIEWER_REASON_ENCRYPTED),
        PptxError::Encryption(e) => shared::crypto_error(e),
        PptxError::OldFormat => Message::from(keys::VIEWER_REASON_OLD_FORMAT),
        PptxError::NeedsRepair(_) => Message::from(VIEWER_REASON_NEEDS_REPAIR),
        PptxError::Limit(limit) => shared::limit_exceeded(limit, &REASON_TEXTS),
    }
}

#[cfg(test)]
mod tests {
    use slideglance_model::resolve::ResolveError;
    use slideglance_render::resolve_failure;
    use typecore_l10n::{Language, Localizer};
    use typecore_text::applied::TextError;

    use super::*;
    use crate::RESOURCES;

    /// A slide whose text waits for faces that have not arrived is told as not drawn for its
    /// font (viewer.md D11), not as a picture that cannot be read, in the canvas's error too.
    #[test]
    fn a_slide_waiting_for_its_fonts_is_told_so() {
        let waiting = render_error(&RenderError::Waiting(vec!["sans-jp".to_owned()]));
        let failed = canvas_error(&CanvasError::Render(RenderError::Waiting(Vec::new())));
        assert_eq!(failed, waiting);
    }

    /// A slide the deck cannot resolve is told as a slide that cannot be drawn.
    #[test]
    fn a_slide_the_deck_lacks_is_told_as_not_drawn() {
        let lacking = resolve_failure(ResolveError::NoSlide(3));
        assert_eq!(
            render_error(&lacking),
            Message::from(keys::VIEWER_REASON_SLIDE)
        );
        let l10n = Localizer::new(Language::Korean, &[&RESOURCES, &typecore_panels::RESOURCES]);
        assert_eq!(
            l10n.message(&render_error(&lacking)).as_str(),
            "이 슬라이드의 그림을 읽을 수 없습니다. 그림을 고치면 다시 그립니다."
        );
    }

    /// A text body naming a file the presentation does not hold is told as a slide that
    /// cannot be drawn.
    #[test]
    fn a_text_body_the_deck_cannot_read_is_told_as_not_drawn() {
        let unread = RenderError::from(TextError::MissingAsset {
            path: "media/bullet.png".to_owned(),
        });
        assert_eq!(
            render_error(&unread),
            Message::from(keys::VIEWER_REASON_SLIDE)
        );
    }
}
