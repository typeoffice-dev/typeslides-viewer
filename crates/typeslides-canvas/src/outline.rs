//! The slides of a deck as an outline lists them, on the shared canvas: each slide's title and
//! body words drawn by `typeslides_render::render_outline_slide` in one column as wide as the
//! panel ([`OutlineDrawer`]) and kept in the canvas's picture cache ([`OutlineCache`]). A row's
//! placeholders are keyed as the slide keys them, so a letter typed in the outline is the edit
//! the same letter makes on the slide.
//!
//! One edit: a slide a build changed loses its row alone (the cache keeps rows by their slide's
//! key, `PageCache::invalidate`); an outline set otherwise (another width, face or colour) drops
//! every row ([`OutlineCache::follow`]), which costs one comparison whatever the deck's length.
//! Letters typed into a row and not built yet draw that one row, its lines moved down where they
//! take more (`PageDrawer::compose_page`).
//!
//! Bound: the picture cache's; a panel asks it to keep the rows it shows at once
//! (`PageCache::keep_drawings`).

use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use typecore_canvas::canvas::{Canvas, PageState};
use typecore_canvas::drawn::{PageCache, PageStore};
use typecore_canvas::error::CanvasError;
use typecore_canvas::page::{DrawnFor, PageDrawer};
use typecore_canvas::reading::Reading;
use typecore_canvas::surface::Surface;
use typecore_canvas::transform::{Arrangement, PageBox};
use typecore_registry::part::PartChanges;
use typecore_render::element_style::Composing;
use typeslides_model::deck::Deck;
use typeslides_render::{
    OutlineOptions, RenderOptions, Rendered, render_outline_slide, render_outline_slide_composing,
};

use crate::slide_drawn::{DrawnSlide, composed_as, drawn_for, drawn_page};
use crate::slide_reading::outline_reading;

/// A row of the outline over the slides an [`OutlineDrawer`] draws, kept in an [`OutlineCache`].
pub type OutlineCanvas<'a> = Canvas<'a, OutlineDrawer<'a>, OutlineCache>;

/// The outline's own canvas state: its edit state and its drawings.
pub type OutlineState = PageState<OutlineCache>;

/// The slides of a deck as `outline` lists them, drawn with `options` and what each drawing is
/// asked to record: a page for each slide, keyed by the slide's key.
#[derive(Clone, Copy)]
pub struct OutlineDrawer<'a> {
    deck: &'a Deck,
    options: &'a RenderOptions<'a>,
    outline: &'a OutlineOptions,
}

impl<'a> OutlineDrawer<'a> {
    #[must_use]
    pub fn new(
        deck: &'a Deck,
        options: &'a RenderOptions<'a>,
        outline: &'a OutlineOptions,
    ) -> Self {
        OutlineDrawer {
            deck,
            options,
            outline,
        }
    }

    /// The options a row is drawn with when it records what `asked` asks.
    fn options(&self, asked: DrawnFor) -> RenderOptions<'a> {
        RenderOptions {
            edit_geometry: asked.edit,
            text_ranges: asked.ranges,
            text_units: asked.units,
            graphic_parts: asked.parts,
            ..*self.options
        }
    }
}

impl Surface for OutlineDrawer<'_> {
    fn page_count(&self) -> usize {
        self.deck.slides.len()
    }

    /// No size before a row is drawn: it is as tall as the lines it lists.
    fn page_box(&self, _: usize) -> Option<PageBox> {
        None
    }

    fn page_key(&self, page: usize) -> Option<&str> {
        self.deck.slides.get(page).map(|s| s.key.as_str())
    }

    fn arrangement(&self) -> Arrangement {
        Arrangement::Single
    }

    /// The words the row lists, one entry a placeholder.
    fn reading(&self, page: usize) -> Vec<Reading> {
        outline_reading(self.deck, page)
    }
}

impl PageDrawer for OutlineDrawer<'_> {
    type Drawing = DrawnSlide;

    fn page_key(&self, page: usize) -> Option<&str> {
        self.deck.slides.get(page).map(|s| s.key.as_str())
    }

    fn draw(&self, page: usize, asked: DrawnFor) -> Result<DrawnSlide, CanvasError> {
        let outline = self.outline;
        drawn_page(
            self.deck,
            page,
            &self.options(asked),
            |deck, index, options| render_outline_slide(deck, index, outline, options),
        )
    }

    /// No element of a row is drawn apart from the row ([`PageDrawer::compose_page`]), and an
    /// element the outline does not list is on no row.
    fn compose(
        &self,
        _: usize,
        _: &Composing<'_>,
        _: DrawnFor,
    ) -> Result<Option<Rendered>, CanvasError> {
        Ok(None)
    }

    fn compose_page(
        &self,
        page: usize,
        composing: &[Composing<'_>],
        asked: DrawnFor,
    ) -> Result<Option<DrawnSlide>, CanvasError> {
        let slide = self
            .deck
            .slides
            .get(page)
            .ok_or(CanvasError::NoPage(page))?;
        composed_as(slide.key.clone(), page, &self.options(asked), |options| {
            render_outline_slide_composing(self.deck, page, self.outline, composing, options)
        })
    }
}

/// What the outline keeps between frames, in the canvas's picture cache, with the options its
/// rows were drawn under. It reads as the picture cache through `Deref`.
#[derive(Default)]
pub struct OutlineCache {
    pages: PageCache<DrawnSlide>,
    outline: Option<OutlineOptions>,
}

impl OutlineCache {
    /// Drops every row when the outline is set otherwise than `outline`; the panel calls it
    /// before it draws.
    pub fn follow(&mut self, outline: &OutlineOptions) {
        if self.outline.as_ref() != Some(outline) {
            self.pages.invalidate(&PartChanges::everything());
            self.outline = Some(outline.clone());
        }
    }

    /// How the outline last asked for its rows to be set; none before it asked for any.
    #[must_use]
    pub fn listed_as(&self) -> Option<&OutlineOptions> {
        self.outline.as_ref()
    }

    /// The row of the slide at `index` as `outline` lists it: the drawing kept, or a new one
    /// drawn with `options`.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the slide is not in the deck or cannot be drawn.
    pub fn drawn(
        &mut self,
        deck: &Deck,
        index: usize,
        outline: &OutlineOptions,
        options: &RenderOptions<'_>,
    ) -> Result<Arc<DrawnSlide>, CanvasError> {
        self.follow(outline);
        self.pages.drawn_by(
            &OutlineDrawer::new(deck, options, outline),
            index,
            drawn_for(options),
        )
    }

    /// The row of the slide at `index` as the outline last asked for its rows: what a caret in
    /// it is placed in after a build. `None` before the outline asked for any.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] as for [`OutlineCache::drawn`].
    pub fn drawn_again(
        &mut self,
        deck: &Deck,
        index: usize,
        options: &RenderOptions<'_>,
    ) -> Result<Option<Arc<DrawnSlide>>, CanvasError> {
        let Some(outline) = self.outline.clone() else {
            return Ok(None);
        };
        self.drawn(deck, index, &outline, options).map(Some)
    }

    /// How many rows the cache drew since it was created.
    #[must_use]
    pub fn work(&self) -> u64 {
        self.pages.work().drawn
    }
}

impl PageStore for OutlineCache {
    type Drawing = DrawnSlide;
}

impl Deref for OutlineCache {
    type Target = PageCache<DrawnSlide>;

    fn deref(&self) -> &PageCache<DrawnSlide> {
        &self.pages
    }
}

impl DerefMut for OutlineCache {
    fn deref_mut(&mut self) -> &mut PageCache<DrawnSlide> {
        &mut self.pages
    }
}
