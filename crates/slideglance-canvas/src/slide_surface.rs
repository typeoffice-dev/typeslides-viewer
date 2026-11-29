//! A presentation as the canvas shows it ([`SlideSurface`]): one slide at a time, each slide a
//! page keyed by its slide key.

use slideglance_model::deck::Deck;
use slideglance_render::slide_size;
use typecore_canvas::reading::Reading;
use typecore_canvas::surface::Surface;
use typecore_canvas::transform::{Arrangement, PageBox};

use crate::slide_reading::slide_reading;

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
