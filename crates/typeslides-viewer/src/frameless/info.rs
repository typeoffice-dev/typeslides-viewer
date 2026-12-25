//! What a host reads of the deck besides drawing it: the diagnostics of its build and the
//! document properties its package states. Each call reads what the last build left and keeps
//! nothing, so an edit changes what the next call reads and adds no work of its own.

pub use typeslides_doc::Properties;

use crate::Viewer;

/// A diagnostic of the build, where the files do not build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// The slide it stands on, from 0, where it stands on one.
    pub slide: Option<usize>,
    /// The identifier of the sentence that says it, which a host keeps its own text for.
    pub code: &'static str,
    /// The sentence in the viewer's language.
    pub text: String,
}

impl Viewer {
    /// The diagnostics of the last build, in the order the viewer lists them; empty while the
    /// deck builds clean.
    #[must_use]
    pub fn problems(&self) -> Vec<Problem> {
        let Some(shown) = self.app.shown() else {
            return Vec::new();
        };
        shown
            .errors()
            .iter()
            .map(|error| Problem {
                slide: error.page.map(|number| number.saturating_sub(1)),
                code: error.sentence.key.id(),
                text: self.app.l10n().message(&error.sentence).as_str().to_owned(),
            })
            .collect()
    }
}

impl Viewer {
    /// The document properties the package states; `None` for a deck that carries none (a
    /// folder deck) or is not built.
    #[must_use]
    pub fn properties(&self) -> Option<Properties> {
        Properties::of(self.deck()?)
    }
}
