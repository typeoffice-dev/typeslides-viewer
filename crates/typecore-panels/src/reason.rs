//! Why a page could not be drawn or a document could not be read, as a sentence in the UI
//! language: the one answer the apps give for a drawing error and for a document that did not
//! build or open. Nothing of the error's own text is shown.
//!
//! The matches name every variant of the renderer's, the document's and the package's error
//! types, so a kind added there fails to compile here until it has a sentence. What a product
//! refuses of its own is told by the product ([`ProductReasons`]), and the sentences that name the
//! product's documents are keys of the product's own strings ([`ReasonTexts`]).

use typecore_canvas::CanvasError;
use typecore_doc::DocError;
use typecore_l10n::{Args, Key, Message};
use typecore_package::{CryptoError, Limit, LimitExceeded};
use typecore_registry::diagnostic::{Diagnostic, Severity};
use typecore_render::RenderError;

use crate::keys;

/// The sentences of the reasons that name what the product's documents are made of, each a key
/// of the product's own screen text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReasonTexts {
    /// A page whose picture cannot be read.
    pub page_unreadable: Key,
    /// A page holding something that cannot be drawn yet.
    pub page_unsupported: Key,
    /// A document whose script did not run.
    pub script_failed: Key,
    /// A package whose structure data is past the read limit, `$size` megabytes.
    pub structure_too_large: Key,
    /// A package whose picture or other part is past what one read loads, `$size` megabytes.
    pub part_too_large: Key,
}

/// What a product tells of its document's refusals.
pub trait ProductReasons {
    /// The product's words in the shared sentences.
    fn texts(&self) -> &ReasonTexts;

    /// Why the product refused `error` of its own (`DocError::Product`).
    fn product_error(&self, error: &DocError) -> Message;
}

/// Why a page could not be drawn.
#[must_use]
pub fn canvas_error(error: &CanvasError, texts: &ReasonTexts) -> Message {
    match error {
        CanvasError::Render(e) => render_error(e, texts),
        CanvasError::NoSlide(_)
        | CanvasError::MissingFace(_)
        | CanvasError::Raster(_)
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
        // The product's own refusals: a page it does not draw for the place asked.
        | CanvasError::Product(_) => Message::from(texts.page_unreadable),
    }
}

/// Why the renderer refused a page.
#[must_use]
pub fn render_error(error: &RenderError, texts: &ReasonTexts) -> Message {
    match error {
        RenderError::NotImplemented(_) => Message::from(texts.page_unsupported),
        // What the document lacks: a page, a layout, a relationship a text body names.
        RenderError::Product(_)
        | RenderError::Color(_)
        | RenderError::Draw(_)
        | RenderError::Text(_)
        // An element of another product reached the product's drawing: a fault of the
        // drawing, not of the page's content.
        | RenderError::ForeignElement(_) => Message::from(texts.page_unreadable),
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

/// Why the document could not be built.
#[must_use]
pub fn doc_error(error: &DocError, product: &dyn ProductReasons) -> Message {
    match error {
        DocError::Author(diagnostics) | DocError::Model(diagnostics) => {
            source_problems(diagnostics, product.texts())
        }
        DocError::Script(_) => source_problems(&error.diagnostics(), product.texts()),
        DocError::Product(_) => product.product_error(error),
    }
}

/// The source's problems: the errors among `diagnostics`, or all of them when none is an
/// error; a script that failed without any is a failure of the script itself.
fn source_problems(diagnostics: &[Diagnostic], texts: &ReasonTexts) -> Message {
    let errors = diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .count();
    let count = match (diagnostics.len(), errors) {
        (0, _) => return Message::from(texts.script_failed),
        (all, 0) => all,
        (_, errors) => errors,
    };
    Message::new(
        keys::VIEWER_REASON_SOURCE,
        Args::new().number("count", count as f64),
    )
}

/// Why a package encrypted with a password could not be opened.
#[must_use]
pub fn crypto_error(error: &CryptoError) -> Message {
    match error {
        CryptoError::WrongPassword => Message::from(keys::VIEWER_REASON_WRONG_PASSWORD),
        CryptoError::Integrity => Message::from(keys::VIEWER_REASON_INTEGRITY),
        CryptoError::Unsupported(_) => Message::from(keys::VIEWER_REASON_ENCRYPTION_UNSUPPORTED),
        CryptoError::Damaged(_) => Message::from(keys::VIEWER_REASON_ENCRYPTION_DAMAGED),
    }
}

/// Why a package past one of the read limits could not be opened.
#[must_use]
pub fn limit_exceeded(exceeded: &LimitExceeded, texts: &ReasonTexts) -> Message {
    let size = Args::new().number("size", megabytes(exceeded.bound));
    match exceeded.limit {
        Limit::InputBytes => Message::new(keys::VIEWER_REASON_TOO_LARGE, size),
        Limit::LoadedPartBytes => Message::new(texts.part_too_large, size),
        Limit::PartBytes | Limit::TotalBytes => {
            Message::new(keys::VIEWER_REASON_TOO_MUCH_CONTENT, size)
        }
        Limit::XmlPartBytes | Limit::TotalXmlBytes => Message::new(texts.structure_too_large, size),
        Limit::EndRecords | Limit::Entries | Limit::Relationships | Limit::DirectoryBytes => {
            Message::from(keys::VIEWER_REASON_TOO_MANY_PARTS)
        }
    }
}

#[cfg(test)]
mod tests {
    use typecore_l10n::{Language, Localizer};
    use typecore_registry::diagnostic::Code;

    use super::*;
    use crate::RESOURCES;

    const TEXTS: ReasonTexts = ReasonTexts {
        page_unreadable: keys::VIEWER_REASON_UNKNOWN,
        page_unsupported: keys::VIEWER_REASON_UNKNOWN,
        script_failed: keys::VIEWER_REASON_UNKNOWN,
        structure_too_large: keys::VIEWER_REASON_TOO_LARGE,
        part_too_large: keys::VIEWER_REASON_TOO_LARGE,
    };

    /// A page whose text waits for faces that have not arrived is told as not drawn for its
    /// font (viewer.md D11), not as a picture that cannot be read.
    #[test]
    fn a_page_waiting_for_its_fonts_is_told_so() {
        let waiting = render_error(&RenderError::Waiting(vec!["sans-jp".to_owned()]), &TEXTS);
        assert_eq!(waiting, Message::from(keys::VIEWER_REASON_SLIDE_WAITING));
        let l10n = Localizer::new(Language::Korean, &[&RESOURCES]);
        assert_eq!(
            l10n.message(&waiting).as_str(),
            "글꼴이 없어 그리지 않았습니다."
        );
    }

    /// A source with errors counts its errors; one with warnings only counts them all; a script
    /// that failed with none is told with the product's sentence.
    #[test]
    fn the_source_counts_its_errors() {
        let of = |severity| {
            let mut d = Diagnostic::new(Code::Syntax, "x");
            d.severity = severity;
            d
        };
        let count = |n: usize| {
            Message::new(
                keys::VIEWER_REASON_SOURCE,
                Args::new().number("count", n as f64),
            )
        };
        let mixed = [
            of(Severity::Error),
            of(Severity::Warning),
            of(Severity::Error),
        ];
        assert_eq!(source_problems(&mixed, &TEXTS), count(2));
        let warnings = [of(Severity::Warning), of(Severity::Info)];
        assert_eq!(source_problems(&warnings, &TEXTS), count(2));
        assert_eq!(
            source_problems(&[], &TEXTS),
            Message::from(TEXTS.script_failed)
        );
    }
}
