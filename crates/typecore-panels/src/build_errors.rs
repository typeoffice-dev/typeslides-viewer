//! The errors of a document that did not build, as its page area lists them (viewer.md
//! 「빌드와 오류」 빌드하지 못함): each a sentence chosen by its diagnostic code and where it
//! stands, never the builder's own text, a file name or a source position. The sentences and the
//! places are the product's ([`DiagnosticPlaces`]).
//!
//! The errors are made once per build, so a frame reads them and an edit that builds makes them
//! again only when its build failed.
//!
//! Bound: one row per diagnostic of the build that failed.

use typecore_doc::{DiagnosticPlace, PlacedDiagnostic};
use typecore_l10n::Message;
use typecore_registry::diagnostic::{Code, Severity};

/// One error of a document that did not build, as its page area lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct BuildError {
    /// The sentence its code picks.
    pub sentence: Message,
    /// Where it stands: the page and what stands on it; `None` for one on no page.
    pub place: Option<Message>,
    /// The number of the page it stands on, from 1.
    pub slide: Option<usize>,
}

/// What a product tells of its diagnostics in the list of a build's errors.
pub trait DiagnosticPlaces {
    /// The sentence of a diagnostic with `code`.
    fn sentence(&self, code: Code) -> Message;

    /// Where a diagnostic at `place` stands, by the page and the element; `None` for one on no
    /// page.
    fn place(&self, place: &DiagnosticPlace) -> Option<Message>;
}

/// The errors among `placed`, or every diagnostic when none is an error, in the order given.
#[must_use]
pub fn build_errors(placed: &[PlacedDiagnostic], places: &dyn DiagnosticPlaces) -> Vec<BuildError> {
    let any_error = placed
        .iter()
        .any(|p| p.diagnostic.severity == Severity::Error);
    placed
        .iter()
        .filter(|p| !any_error || p.diagnostic.severity == Severity::Error)
        .map(|p| BuildError {
            sentence: places.sentence(p.diagnostic.code),
            place: places.place(&p.place),
            slide: p.place.slide,
        })
        .collect()
}
