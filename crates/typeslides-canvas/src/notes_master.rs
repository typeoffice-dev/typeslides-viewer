//! The notes master view on the shared canvas: the notes master drawn as one page of the notes
//! size by `typeslides_render::render_notes_master_page` ([`NotesMasterDrawer`]) and kept in the
//! canvas's picture cache ([`NotesMasterCache`]). Edit mode's selection, caret and input method
//! over the page's elements are the canvas's own, as over a slide's; the words not built yet are
//! drawn by `typeslides_render::render_notes_master_composing`.
//!
//! One edit: a build that leaves the notes master as it was keeps the page; one that changes it
//! (or, for a deck that writes none, the slide or notes size or the first slide master's theme
//! the default one takes) drops the page ([`NotesMasterCache::follow`]): one comparison of the
//! notes master per build, in place, whatever the number of slides. A letter typed into one of its
//! placeholders draws that placeholder alone with the letter until its build lands.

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
use typeslides_model::resolve::NOTES_MASTER_KEY;
use typeslides_render::{
    RenderOptions, Rendered, notes_size, render_notes_master_composing, render_notes_master_page,
};

use crate::slide_drawn::{DrawnSlide, drawn_as, drawn_for};

/// The notes master view over the page a [`NotesMasterDrawer`] draws, kept in a
/// [`NotesMasterCache`].
pub type NotesMasterCanvas<'a> = Canvas<'a, NotesMasterDrawer<'a>, NotesMasterCache>;

/// The notes master view's own state: its zoom, its scroll, its edit state and its page.
pub type NotesMasterState = PageState<NotesMasterCache>;

/// The notes master's page of a deck as the canvas's cache draws it, with `options` and what the
/// drawing is asked to record: one page, keyed `notesMaster`.
#[derive(Clone, Copy)]
pub struct NotesMasterDrawer<'a> {
    deck: &'a Deck,
    options: &'a RenderOptions<'a>,
}

impl<'a> NotesMasterDrawer<'a> {
    #[must_use]
    pub fn new(deck: &'a Deck, options: &'a RenderOptions<'a>) -> Self {
        NotesMasterDrawer { deck, options }
    }

    /// The options the page is drawn with when it records what `asked` asks.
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

/// The page's key, for the one page there is.
fn key(page: usize) -> Option<&'static str> {
    (page == 0).then_some(NOTES_MASTER_KEY)
}

impl Surface for NotesMasterDrawer<'_> {
    fn page_count(&self) -> usize {
        1
    }

    fn page_box(&self, page: usize) -> Option<PageBox> {
        key(page).map(|_| PageBox::from(notes_size(self.deck)))
    }

    fn page_key(&self, page: usize) -> Option<&str> {
        key(page)
    }

    fn arrangement(&self) -> Arrangement {
        Arrangement::Single
    }

    /// Nothing: the notes master's texts are templates, read on the notes pages that use them.
    fn reading(&self, _page: usize) -> Vec<Reading> {
        Vec::new()
    }
}

impl PageDrawer for NotesMasterDrawer<'_> {
    type Drawing = DrawnSlide;

    fn page_key(&self, page: usize) -> Option<&str> {
        key(page)
    }

    fn draw(&self, page: usize, asked: DrawnFor) -> Result<DrawnSlide, CanvasError> {
        let key = key(page).ok_or(CanvasError::NoPage(page))?;
        drawn_as(key.to_owned(), page, &self.options(asked), |options| {
            render_notes_master_page(self.deck, options)
        })
    }

    /// The placeholder whose words are being typed, drawn alone with them.
    fn compose(
        &self,
        page: usize,
        composing: &Composing<'_>,
        asked: DrawnFor,
    ) -> Result<Option<Rendered>, CanvasError> {
        key(page).ok_or(CanvasError::NoPage(page))?;
        let options = RenderOptions {
            text_geometry: true,
            ..self.options(asked)
        };
        render_notes_master_composing(self.deck, composing, &options).map_err(CanvasError::Render)
    }
}

/// Whether the notes master's page of `new` is drawn as that of `old`: the same notes master,
/// and for a deck that writes none the same slide and notes sizes and the same first slide
/// master's theme, which the default one takes. Compared in place, nothing copied.
fn same_page(old: &Deck, new: &Deck) -> bool {
    old.notes_master == new.notes_master
        && old.presentation.sld_sz == new.presentation.sld_sz
        && old.presentation.notes_sz == new.presentation.notes_sz
        && (new.notes_master.is_some()
            || old.masters.first().map(|m| &m.theme) == new.masters.first().map(|m| &m.theme))
}

/// The page the notes master view keeps between frames, in the canvas's picture cache, and the
/// build it was drawn under. It reads as the picture cache through `Deref`.
#[derive(Default)]
pub struct NotesMasterCache {
    pages: PageCache<DrawnSlide>,
    /// The build the kept page was last held to.
    under: Option<Arc<Deck>>,
}

impl NotesMasterCache {
    /// Holds the kept page to the build `deck`, once per build: the page is dropped when the
    /// build draws it otherwise ([`same_page`]). The view calls it before it draws.
    pub fn follow(&mut self, deck: &Arc<Deck>) {
        let Some(under) = &self.under else {
            self.under = Some(Arc::clone(deck));
            return;
        };
        if Arc::ptr_eq(under, deck) {
            return;
        }
        if !same_page(under, deck) {
            self.pages.invalidate(&PartChanges::everything());
        }
        self.under = Some(Arc::clone(deck));
    }

    /// The notes master's page of `deck`: the drawing kept, or drawn now with `options` and the
    /// character boxes of its words.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the page cannot be drawn.
    pub fn drawn(
        &mut self,
        deck: &Arc<Deck>,
        options: &RenderOptions<'_>,
    ) -> Result<Arc<DrawnSlide>, CanvasError> {
        self.follow(deck);
        self.pages.drawn_by(
            &NotesMasterDrawer::new(deck, options),
            0,
            drawn_for(options),
        )
    }

    /// Drops the page and the build it was held to: the view closed.
    pub fn release(&mut self) {
        self.pages.invalidate(&PartChanges::everything());
        self.under = None;
    }
}

impl PageStore for NotesMasterCache {
    type Drawing = DrawnSlide;
}

impl Deref for NotesMasterCache {
    type Target = PageCache<DrawnSlide>;

    fn deref(&self) -> &PageCache<DrawnSlide> {
        &self.pages
    }
}

impl DerefMut for NotesMasterCache {
    fn deref_mut(&mut self) -> &mut PageCache<DrawnSlide> {
        &mut self.pages
    }
}
