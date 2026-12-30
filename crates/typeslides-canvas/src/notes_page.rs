//! A slide's notes page as the notes page view shows it, on the shared canvas: each slide's
//! page drawn by `typeslides_render::render_notes_view` ([`NotesPageDrawer`]), one page with the
//! whole note, and kept in the canvas's picture cache ([`NotesPageCache`]). Edit mode's caret,
//! selection and input method over the page's body placeholder are the canvas's own, as over a
//! slide's words; the words not built yet are drawn by
//! `typeslides_render::render_notes_composing`.
//!
//! One edit: a slide a build changed loses its page alone (the cache keeps pages by their
//! slide's key, `PageCache::invalidate`); a notes master other than the one the pages were
//! drawn under, a file it names given other contents, or another size of the notes pages drops
//! every page ([`NotesPageCache::follow`]), which costs one comparison of the master and its
//! files, whatever the deck's length. A letter typed into the page's body draws the body alone
//! with the letter until its build lands.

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
    RenderOptions, Rendered, notes_size, notes_text, render_notes_composing, render_notes_view,
};

use crate::page_master::NotesMasterDrawn;
use crate::slide_drawn::{DrawnSlide, drawn_for, drawn_page};

/// The notes page view over the notes pages a [`NotesPageDrawer`] draws, kept in a
/// [`NotesPageCache`].
pub type NotesPageCanvas<'a> = Canvas<'a, NotesPageDrawer<'a>, NotesPageCache>;

/// The notes page view's own state: its zoom, its scroll, its edit state and its pages.
pub type NotesPageState = PageState<NotesPageCache>;

/// The notes pages of a deck as the canvas's cache draws them, with `options` and what each
/// drawing is asked to record: a page for each slide, keyed by the slide's key.
#[derive(Clone, Copy)]
pub struct NotesPageDrawer<'a> {
    deck: &'a Deck,
    options: &'a RenderOptions<'a>,
}

impl<'a> NotesPageDrawer<'a> {
    #[must_use]
    pub fn new(deck: &'a Deck, options: &'a RenderOptions<'a>) -> Self {
        NotesPageDrawer { deck, options }
    }

    /// The options a page is drawn with when it records what `asked` asks.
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

impl Surface for NotesPageDrawer<'_> {
    fn page_count(&self) -> usize {
        self.deck.slides.len()
    }

    fn page_box(&self, page: usize) -> Option<PageBox> {
        (page < self.deck.slides.len()).then(|| PageBox::from(notes_size(self.deck)))
    }

    fn page_key(&self, page: usize) -> Option<&str> {
        self.deck.slides.get(page).map(|s| s.key.as_str())
    }

    fn arrangement(&self) -> Arrangement {
        Arrangement::Single
    }

    /// The note's words, read as one entry; nothing for a slide with no note.
    fn reading(&self, page: usize) -> Vec<Reading> {
        self.deck
            .slides
            .get(page)
            .and_then(|s| s.notes.as_ref())
            .and_then(|n| notes_text(&n.notes))
            .map(|text| Reading {
                alt: None,
                text: Some(text),
                name: None,
            })
            .into_iter()
            .collect()
    }
}

impl PageDrawer for NotesPageDrawer<'_> {
    type Drawing = DrawnSlide;

    fn page_key(&self, page: usize) -> Option<&str> {
        self.deck.slides.get(page).map(|s| s.key.as_str())
    }

    fn draw(&self, page: usize, asked: DrawnFor) -> Result<DrawnSlide, CanvasError> {
        drawn_page(self.deck, page, &self.options(asked), render_notes_view)
    }

    fn compose(
        &self,
        page: usize,
        composing: &Composing<'_>,
        asked: DrawnFor,
    ) -> Result<Option<Rendered>, CanvasError> {
        let options = RenderOptions {
            text_geometry: true,
            ..self.options(asked)
        };
        render_notes_composing(self.deck, page, composing, &options).map_err(CanvasError::Render)
    }
}

/// The notes pages the notes page view keeps between frames, in the canvas's picture cache, with
/// the notes master and the page size they were drawn under. It reads as the picture cache
/// through `Deref`.
#[derive(Default)]
pub struct NotesPageCache {
    pages: PageCache<DrawnSlide>,
    master: NotesMasterDrawn,
    /// The width and height the presentation gives its notes pages, px; none before the first
    /// page is drawn.
    size: Option<(f64, f64)>,
}

impl NotesPageCache {
    /// Drops every page when `deck`'s notes master, the contents of a file it names or the size
    /// it gives its notes pages is not the one the pages were drawn under; the view calls it
    /// before it draws.
    pub fn follow(&mut self, deck: &Deck) {
        let size = Some(notes_size(deck));
        let other_master = self.master.follow(deck);
        if self.size != size || other_master {
            self.pages.invalidate(&PartChanges::everything());
            self.size = size;
        }
    }

    /// The notes page of the slide at `index` of `deck`: the drawing kept, or drawn now with
    /// `options` and the character boxes of its words.
    ///
    /// # Errors
    ///
    /// [`CanvasError`] when the slide is not in the deck or its page cannot be drawn.
    pub fn drawn(
        &mut self,
        deck: &Deck,
        index: usize,
        options: &RenderOptions<'_>,
    ) -> Result<Arc<DrawnSlide>, CanvasError> {
        self.follow(deck);
        self.pages.drawn_by(
            &NotesPageDrawer::new(deck, options),
            index,
            drawn_for(options),
        )
    }
}

impl PageStore for NotesPageCache {
    type Drawing = DrawnSlide;
}

impl Deref for NotesPageCache {
    type Target = PageCache<DrawnSlide>;

    fn deref(&self) -> &PageCache<DrawnSlide> {
        &self.pages
    }
}

impl DerefMut for NotesPageCache {
    fn deref_mut(&mut self) -> &mut PageCache<DrawnSlide> {
        &mut self.pages
    }
}
