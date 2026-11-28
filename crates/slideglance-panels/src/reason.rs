//! Why a slide could not be drawn or a presentation could not be read, as a sentence in the UI
//! language: the one answer both apps give for a canvas error (the show's
//! [`crate::show::ShowHost::failed_reason`], a slide card, an export) and for a presentation that
//! did not build or open (a presentation a link plays in a show among them). Nothing of the
//! error's own text is shown.
//!
//! The matches name every variant of the canvas's, the renderer's, the document's and the
//! package's error types, so a kind added there fails to compile here until it has a sentence.

use slideglance_canvas::CanvasError;
use slideglance_doc::DeckError;
use slideglance_doc::{Diagnostic, Severity};
use slideglance_l10n::{Args, Message};
use slideglance_pptx::{DisassembleError, MergeError, PptxError};
use typecore_doc::DocError;
use typecore_package::{CryptoError, Limit, LimitExceeded};
use typecore_render::RenderError;

use crate::keys;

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
    match error {
        RenderError::NotImplemented(_) => Message::from(keys::VIEWER_REASON_SLIDE_UNSUPPORTED),
        // What the deck lacks: a slide, a layout, a relationship a text body names.
        RenderError::Product(_)
        | RenderError::Color(_)
        | RenderError::Draw(_)
        | RenderError::Text(_)
        // An element of another product reached the presentation's drawing: a fault of the
        // drawing, not of the slide's content.
        | RenderError::ForeignElement(_) => Message::from(keys::VIEWER_REASON_SLIDE),
        // Its text waits for faces that have not arrived: it is not drawn in another face
        // (viewer.md D11).
        RenderError::Waiting(_) => Message::from(keys::VIEWER_REASON_SLIDE_WAITING),
    }
}

const MIB: f64 = 1_048_576.0;

/// A size in bytes as the megabytes the screen states, to one decimal.
fn megabytes(bytes: u64) -> f64 {
    (bytes as f64 / MIB * 10.0).round() / 10.0
}

/// Why the presentation could not be built.
#[must_use]
pub fn doc_error(error: &DocError) -> Message {
    match error {
        DocError::Author(diagnostics) | DocError::Model(diagnostics) => {
            source_problems(diagnostics)
        }
        DocError::Script(_) => source_problems(&error.diagnostics()),
        DocError::Product(_) => match error.product::<DeckError>() {
            Some(DeckError::Assemble(_)) => Message::from(keys::VIEWER_REASON_STRUCTURE),
            Some(DeckError::Write(e) | DeckError::Read(e)) => pptx_error(e),
            Some(DeckError::Disassemble(e)) => disassemble_error(e),
            Some(DeckError::Layout(_)) => Message::from(keys::VIEWER_REASON_LAYOUT),
            // A clipboard package is not read by a show or an open.
            Some(DeckError::Clip(_)) => Message::from(keys::VIEWER_REASON_UNKNOWN),
            Some(DeckError::Merge(e)) => merge_error(e),
            // Every error of a presentation's build is the deck's.
            None => Message::from(keys::VIEWER_REASON_UNKNOWN),
        },
    }
}

/// The source's problems: the errors among `diagnostics`, or all of them when none is an
/// error; a script that failed without any is a failure of the script itself.
fn source_problems(diagnostics: &[Diagnostic]) -> Message {
    let errors = diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .count();
    let count = match (diagnostics.len(), errors) {
        (0, _) => return Message::from(keys::VIEWER_REASON_SCRIPT),
        (all, 0) => all,
        (_, errors) => errors,
    };
    Message::new(
        keys::VIEWER_REASON_SOURCE,
        Args::new().number("count", count as f64),
    )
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
        PptxError::Io(_) => Message::from(keys::VIEWER_REASON_READ_FAILED),
        PptxError::Encrypted => Message::from(keys::VIEWER_REASON_ENCRYPTED),
        PptxError::Encryption(e) => crypto_error(e),
        PptxError::OldFormat => Message::from(keys::VIEWER_REASON_OLD_FORMAT),
        PptxError::NeedsRepair(_) => Message::from(keys::VIEWER_REASON_NEEDS_REPAIR),
        PptxError::Limit(limit) => limit_exceeded(limit),
    }
}

/// Why a package encrypted with a password could not be opened.
fn crypto_error(error: &CryptoError) -> Message {
    match error {
        CryptoError::WrongPassword => Message::from(keys::VIEWER_REASON_WRONG_PASSWORD),
        CryptoError::Integrity => Message::from(keys::VIEWER_REASON_INTEGRITY),
        CryptoError::Unsupported(_) => Message::from(keys::VIEWER_REASON_ENCRYPTION_UNSUPPORTED),
        CryptoError::Damaged(_) => Message::from(keys::VIEWER_REASON_ENCRYPTION_DAMAGED),
    }
}

fn limit_exceeded(exceeded: &LimitExceeded) -> Message {
    let size = Args::new().number("size", megabytes(exceeded.bound));
    match exceeded.limit {
        Limit::InputBytes => Message::new(keys::VIEWER_REASON_TOO_LARGE, size),
        Limit::LoadedPartBytes => Message::new(keys::VIEWER_REASON_PART_TOO_LARGE, size),
        Limit::PartBytes | Limit::TotalBytes => {
            Message::new(keys::VIEWER_REASON_TOO_MUCH_CONTENT, size)
        }
        Limit::XmlPartBytes | Limit::TotalXmlBytes => {
            Message::new(keys::VIEWER_REASON_TOO_MUCH_STRUCTURE, size)
        }
        Limit::EndRecords | Limit::Entries | Limit::Relationships | Limit::DirectoryBytes => {
            Message::from(keys::VIEWER_REASON_TOO_MANY_PARTS)
        }
    }
}

#[cfg(test)]
mod tests {
    use slideglance_l10n::{Language, Localizer};

    use slideglance_model::resolve::ResolveError;
    use slideglance_render::resolve_failure;
    use typecore_text::applied::TextError;

    use super::*;
    use crate::RESOURCES;

    /// A slide whose text waits for faces that have not arrived is told as not drawn for its
    /// font (viewer.md D11), not as a picture that cannot be read.
    #[test]
    fn a_slide_waiting_for_its_fonts_is_told_so() {
        let waiting = render_error(&RenderError::Waiting(vec!["sans-jp".to_owned()]));
        assert_eq!(waiting, Message::from(keys::VIEWER_REASON_SLIDE_WAITING));
        let l10n = Localizer::new(Language::Korean, &[&RESOURCES]);
        assert_eq!(
            l10n.message(&waiting).as_str(),
            "글꼴이 없어 그리지 않았습니다."
        );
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
