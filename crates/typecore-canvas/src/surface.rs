//! What the canvas shows, as a product lends it: the pages, their keys, how they are arranged.
//! The canvas reads a document through [`Surface`] for what any product has (how many pages,
//! a page's size and key); what it draws a page with is the product's (a presentation's deck,
//! which the slide cache draws).

use std::borrow::Borrow;
use std::sync::Arc;

use crate::reading::Reading;
use crate::transform::{Arrangement, PageBox};

/// A page's identity across builds, for the canvas's picture cache: a presentation gives the
/// slide's key.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PageId(pub Arc<str>);

impl Borrow<str> for PageId {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl From<&str> for PageId {
    fn from(key: &str) -> Self {
        PageId(Arc::from(key))
    }
}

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
