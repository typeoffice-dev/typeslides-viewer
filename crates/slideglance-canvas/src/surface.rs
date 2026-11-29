//! What the canvas shows, as a product lends it: the pages, their keys, how they are arranged.
//! The canvas reads a document through [`Surface`] for what any product has (how many pages,
//! a page's size and key); what it draws a page with is the product's ([`SlideSurface::deck`]
//! for a presentation, which the slide cache draws).

use std::sync::Arc;

use slideglance_model::deck::Deck;
use slideglance_render::slide_size;

use crate::reading::Reading;
use crate::slide_reading::slide_reading;
use crate::transform::{Arrangement, PageBox};

/// A page's identity across builds, for the canvas's picture cache: a presentation gives the
/// slide's key.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PageId(pub Arc<str>);

/// What a product lays out for the canvas.
pub trait Surface {
    /// How many pages there are.
    fn page_count(&self) -> usize;
    /// The size of `page` at 100 %, in px; `None` past the last page.
    fn page_box(&self, page: usize) -> Option<PageBox>;
    /// The key of `page`'s [`PageId`], borrowed; `None` past the last page.
    fn page_key(&self, page: usize) -> Option<&str>;
    /// How the pages are arranged.
    fn arrangement(&self) -> Arrangement;
    /// What a screen reader reads of `page`, an entry for each element read in the order the
    /// product walks the page's elements; empty past the last page.
    fn reading(&self, page: usize) -> Vec<Reading>;

    /// The identity of `page`.
    fn page_id(&self, page: usize) -> Option<PageId> {
        self.page_key(page).map(|key| PageId(Arc::from(key)))
    }
}

/// A presentation as the canvas shows it: one slide at a time, each slide a page keyed by
/// its slide key.
#[derive(Clone, Copy)]
pub struct SlideSurface<'a> {
    deck: &'a Deck,
}

impl<'a> SlideSurface<'a> {
    pub fn new(deck: &'a Deck) -> Self {
        SlideSurface { deck }
    }

    /// The deck the slide cache draws the pages from.
    pub fn deck(&self) -> &'a Deck {
        self.deck
    }
}

impl Surface for SlideSurface<'_> {
    fn page_count(&self) -> usize {
        self.deck.slides.len()
    }

    fn page_box(&self, page: usize) -> Option<PageBox> {
        (page < self.deck.slides.len()).then(|| PageBox::from(slide_size(self.deck)))
    }

    fn page_key(&self, page: usize) -> Option<&str> {
        self.deck.slides.get(page).map(|s| s.key.as_str())
    }

    fn arrangement(&self) -> Arrangement {
        Arrangement::Single
    }

    fn reading(&self, page: usize) -> Vec<Reading> {
        self.deck
            .slides
            .get(page)
            .map(|s| slide_reading(s))
            .unwrap_or_default()
    }
}
