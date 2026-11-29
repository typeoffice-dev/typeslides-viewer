//! What a product draws a page with for the canvas's picture cache ([`PageDrawer`]) and for the
//! drawing threads ([`PageSource`]), what one drawing of a page holds ([`PageDrawing`]) and what
//! it was drawn for ([`DrawnFor`]).
//!
//! The cache keeps a page's drawing by its [`PageId`](crate::PageId) and its index, and draws it
//! again only when the page changed, moved, or is asked for more than its drawing holds: a
//! drawing made for edit mode serves a view, never the other way round.

use std::sync::Arc;

use slideglance_draw::{DisplayList, ImageData};
use slideglance_font::{DrawingFonts, FontFace};

use typecore_registry::part::PartKind;
use typecore_render::element_style::Composing;
use typecore_render::renderer::Rendered;

use crate::error::CanvasError;
use crate::hit::Answers;

/// How soon a screen needs a picture: the ones it shows now go before the ones it will
/// scroll to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Need {
    /// On the screen now.
    Shown,
    /// Next to what is on the screen, drawn while nothing on the screen waits.
    Ahead,
}

/// What a drawing records beyond its pixels, each a question a caller may ask of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrawnFor {
    /// Edit mode's geometry: each element's turned frame, outline, handles and sites, and where
    /// each body's words are placed.
    pub edit: bool,
    /// Each paragraph of a body in a group of its own.
    pub ranges: bool,
    /// Each word and letter in a group of its own, inside the paragraphs' groups.
    pub units: bool,
    /// Each part of a chart in a group of its own.
    pub parts: bool,
}

impl DrawnFor {
    /// Whether a drawing made for `self` answers everything `asked` asks.
    #[must_use]
    pub fn covers(self, asked: DrawnFor) -> bool {
        (self.edit || !asked.edit)
            && (self.ranges || !asked.ranges)
            && (self.units || !asked.units)
            && (self.parts || !asked.parts)
    }
}

/// One drawing of a page: the display list and the faces its glyph runs name, what its words
/// were drawn in, what it answers, and the index and the requests it was drawn at.
pub trait PageDrawing: Answers + Send + Sync {
    /// The kind of the part a page is, whose changes drop the page's drawing.
    const KIND: PartKind;
    /// The key of the page's `PageId`.
    fn key(&self) -> &str;
    /// The page's index in the surface it was drawn from.
    fn index(&self) -> usize;
    /// What the drawing records.
    fn drawn_for(&self) -> DrawnFor;
    /// The page's size in page px.
    fn size(&self) -> (f64, f64);
    /// The display list.
    fn list(&self) -> &DisplayList;
    /// The faces the list's glyph runs are drawn in, index for index with its face table.
    fn faces(&self) -> &[Arc<FontFace>];
    /// What the page's text was drawn in: the families a face of another family drew.
    fn fonts(&self) -> &DrawingFonts;

    /// This drawing with each element of `redrawn` as its own drawing draws it
    /// ([`PageDrawer::compose`]), keyed as the element: its items put where its group stands,
    /// and what is answered of it read off its own drawing. What edit mode shows of words not
    /// built yet.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when an element's drawing cannot be put in.
    fn with_elements(&self, redrawn: &[(String, Rendered)]) -> Result<Self, CanvasError>
    where
        Self: Sized;

    /// This drawing with every picture the element `key` draws drawn from `image` instead,
    /// everything else and every answer kept. What edit mode shows of a picture being retouched.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the picture cannot be drawn from `image`.
    fn with_image(&self, key: &str, image: &ImageData) -> Result<Self, CanvasError>
    where
        Self: Sized;
}

/// What draws a product's pages for the canvas's picture cache.
pub trait PageDrawer {
    /// The drawing a product makes of its pages.
    type Drawing: PageDrawing + 'static;
    /// The key of `page`'s `PageId`, borrowed; `None` past the last page.
    fn page_key(&self, page: usize) -> Option<&str>;
    /// Draws `page` now, recording what `asked` asks.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the page cannot be drawn.
    fn draw(&self, page: usize, asked: DrawnFor) -> Result<Self::Drawing, CanvasError>;

    /// The element `composing` names on `page` drawn alone with the edits of its words not
    /// built yet, recording what `asked` asks and where every character of them stands; `None`
    /// when the page draws no such element. What edit mode puts into the page's drawing while
    /// a build is on its way.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the element cannot be drawn.
    fn compose(
        &self,
        page: usize,
        composing: &Composing<'_>,
        asked: DrawnFor,
    ) -> Result<Option<Rendered>, CanvasError>;
}

/// What the drawing threads draw a product's pages from: one build's pages, shared with the
/// screen that shows the build, so handing it to a thread copies nothing. Each job draws with
/// what the source holds, recording what the source's own drawings record.
pub trait PageSource: Send + Sync {
    /// The drawing a product makes of its pages.
    type Drawing: PageDrawing;
    /// Draws `page` now.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the page cannot be drawn.
    fn draw(&self, page: usize) -> Result<Self::Drawing, CanvasError>;
}
