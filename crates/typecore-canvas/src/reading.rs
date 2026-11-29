//! What a screen reader reads of a page: one [`Reading`] for each element read, in the order
//! the product walks the page's elements, which the canvas makes the order of the page's
//! accessibility nodes.

/// One element of a page as a screen reader reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    /// The element's alternative text.
    pub alt: Option<String>,
    /// The element's words, a paragraph or a table cell a line.
    pub text: Option<String>,
    /// The element's name, set only when it has neither alternative text nor words.
    pub name: Option<String>,
}

impl Reading {
    /// What is read: the alternative text, then the words, a line each; the name of an
    /// element that has neither.
    #[must_use]
    pub fn spoken(&self) -> String {
        [
            self.alt.as_deref(),
            self.text.as_deref(),
            self.name.as_deref(),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n")
    }
}
