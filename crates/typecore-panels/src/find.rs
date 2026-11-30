//! The find across a document's pages (viewer.md 「찾기」, 「공용 패널」): the hits of the last
//! search, in order, the hit shown, the count of hits on each page, the marks a page draws for
//! them, and the results list over the page area. The product searches its pages and hands the
//! hits in ([`Find::push`]); where on a page a hit stands is the product's (`P`).
//!
//! What one edit does through the find: while a search stands ([`Find::stands`]), the build that
//! carries the edit keeps the hits of the parts it did not change, renumbered to where their pages
//! stand ([`Find::keep_unchanged`]); the product searches the parts it changed again, and
//! [`Find::settle`] puts the hits in order. The hit counts are counted again from the hits, never
//! from the pages.
//!
//! Bound: the hits of one search and their count on each page holding one, released when another
//! text is searched or the find is closed.

use std::collections::BTreeMap;

use egui::{Rect as ScreenRect, Theme, Ui, pos2};
use slideglance_draw::Rect;
use typecore_canvas::{CanvasError, Highlight};
use typecore_l10n::{Args, ScreenText};
use typecore_registry::part::{PartChanges, PartKind};
use typecore_render::boxes::search::SearchExcerpt;

use crate::PanelEnv;
use crate::keys::{VIEWER_FIND_RESULTS_NAME, VIEWER_FIND_RESULTS_TITLE};
use crate::widgets::{FindResults, ResultRow, hit_mark};

/// One place the words searched for were found.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit<P> {
    /// The page, from 0.
    pub page: usize,
    /// The key of the page's part, which a build keeps the hit by.
    pub key: String,
    /// Where on the page the product found it.
    pub place: P,
    /// Which of the page's hits at that place it is, from 0, in drawing order.
    pub nth: usize,
    /// The boxes the found words cover, in px of the page or of where the product sets the place.
    pub boxes: Vec<Rect>,
    /// The found words with a little of what stands around them.
    pub excerpt: SearchExcerpt,
}

impl<P: Copy + Ord> Hit<P> {
    /// The order of the hits: by page, then by place in the product's order, then in drawing
    /// order.
    fn order(&self) -> (usize, P, usize) {
        (self.page, self.place, self.nth)
    }
}

/// What names a hit across builds: its part's key, its place and its rank there.
pub type HitKey<P> = (String, P, usize);

/// A page the find could not draw to search, and why.
pub type SearchFailure = (usize, CanvasError);

/// What the results list answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindAnswer {
    /// The row of the hit `i` was pressed: the app shows it.
    ShowHit(usize),
}

/// What the find keeps between frames.
#[derive(Debug)]
pub struct Find<P> {
    /// The words searched for.
    pub query: String,
    /// The hits of the last search, in order.
    hits: Vec<Hit<P>>,
    /// The hit shown.
    pub hit: Option<usize>,
    /// Whether the last search found nothing, until the query changes.
    pub found_none: bool,
    /// Where the find field's popup stood this frame (the touch tablet's), which the results
    /// list stands under.
    pub popup: Option<ScreenRect>,
    /// How many hits stand on each page holding one, counted from the hits.
    counts: BTreeMap<usize, usize>,
}

impl<P> Default for Find<P> {
    fn default() -> Self {
        Find {
            query: String::new(),
            hits: Vec::new(),
            hit: None,
            found_none: false,
            popup: None,
            counts: BTreeMap::new(),
        }
    }
}

impl<P: Copy + Ord> Find<P> {
    /// The hits of the last search, in order.
    #[must_use]
    pub fn hits(&self) -> &[Hit<P>] {
        &self.hits
    }

    /// How many hits stand on the page at `page`, which the page list's badge shows.
    #[must_use]
    pub fn hits_on(&self, page: usize) -> usize {
        self.counts.get(&page).copied().unwrap_or(0)
    }

    /// Lets the hits and their counts go, keeping the words searched for.
    pub fn forget_hits(&mut self) {
        self.hits.clear();
        self.hit = None;
        self.counts.clear();
    }

    /// Counts the hits on each page again.
    fn count(&mut self) {
        self.counts.clear();
        for hit in &self.hits {
            *self.counts.entry(hit.page).or_default() += 1;
        }
    }

    /// Lets the text, the hits and their counts go: the find closes.
    pub fn clear(&mut self) {
        self.query.clear();
        self.hits.clear();
        self.hit = None;
        self.found_none = false;
        self.counts.clear();
    }

    /// Starts a search of `query`, letting the last search's hits go; whether there is anything
    /// to search for.
    pub fn begin(&mut self, query: &str) -> bool {
        self.query = query.to_string();
        self.hits.clear();
        self.hit = None;
        self.found_none = false;
        if query.is_empty() {
            self.count();
        }
        !query.is_empty()
    }

    /// Adds a hit the product found.
    pub fn push(&mut self, hit: Hit<P>) {
        self.hits.push(hit);
    }

    /// Ends a search: the first hit at or after the page `shown` is the one shown, else the
    /// first; the page of the hit shown.
    pub fn first_from(&mut self, shown: usize) -> Option<usize> {
        self.hit = self
            .hits
            .iter()
            .position(|h| h.page >= shown)
            .or(if self.hits.is_empty() { None } else { Some(0) });
        self.found_none = self.hits.is_empty();
        self.count();
        self.hit.map(|i| self.hits[i].page)
    }

    /// Whether a search stands that a build has searched again.
    #[must_use]
    pub fn stands(&self) -> bool {
        !self.query.is_empty() && (!self.hits.is_empty() || self.found_none)
    }

    /// The key of the hit shown.
    #[must_use]
    pub fn current_key(&self) -> Option<HitKey<P>> {
        self.hit
            .and_then(|i| self.hits.get(i))
            .map(|h| (h.key.clone(), h.place, h.nth))
    }

    /// Lets every hit go, keeping the words searched for: the document has nothing built.
    pub fn drop_hits(&mut self) {
        self.hits.clear();
        self.hit = None;
        self.count();
    }

    /// After a build that changed `changes`: keeps the hits of the parts of `kind` it did not
    /// change, renumbered to the page `index` gives their key, and lets the others go.
    pub fn keep_unchanged(
        &mut self,
        kind: PartKind,
        changes: &PartChanges,
        index: impl Fn(&str) -> Option<usize>,
    ) {
        self.hits.retain_mut(|h| {
            if changes.changed(kind, &h.key) {
                return false;
            }
            match index(&h.key) {
                Some(page) => {
                    h.page = page;
                    true
                }
                None => false,
            }
        });
    }

    /// Keeps the hits `keep` answers true for.
    pub fn retain(&mut self, keep: impl FnMut(&Hit<P>) -> bool) {
        self.hits.retain(keep);
    }

    /// Puts the hits in order and the hit shown back on `current` when it still stands, else on
    /// the first hit at or after the page `shown`.
    pub fn settle(&mut self, current: Option<HitKey<P>>, shown: usize) {
        self.hits.sort_by_key(Hit::order);
        let hits = &self.hits;
        self.hit = current
            .and_then(|(key, place, nth)| {
                hits.iter()
                    .position(|h| h.key == key && h.place == place && h.nth == nth)
            })
            .or_else(|| hits.iter().position(|h| h.page >= shown))
            .or(if hits.is_empty() { None } else { Some(0) });
        self.found_none = self.hits.is_empty();
        self.count();
    }

    /// The hit after the one shown, or the one before it; `None` when there is none.
    #[must_use]
    pub fn step(&self, forward: bool) -> Option<usize> {
        let n = self.hits.len();
        if n == 0 {
            return None;
        }
        Some(match (self.hit, forward) {
            (None, _) => 0,
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
        })
    }

    /// Shows the hit `i`; the hit, when there is one.
    pub fn select(&mut self, i: usize) -> Option<&Hit<P>> {
        let hit = self.hits.get(i)?;
        self.hit = Some(i);
        Some(hit)
    }

    /// The marks of the hits at `place` of the page `page` in the selection colour of `theme`,
    /// the one shown outlined.
    #[must_use]
    pub fn marks(&self, theme: Theme, page: usize, place: P) -> Vec<Highlight> {
        self.hits
            .iter()
            .enumerate()
            .filter(|(_, h)| h.page == page && h.place == place)
            .flat_map(|(i, h)| {
                let current = self.hit == Some(i);
                h.boxes.iter().map(move |r| hit_mark(theme, *r, current))
            })
            .collect()
    }
}

/// The results list while a search found something, in `place` or at the page area's top right
/// (mockup `.vw-fres`); under the touch tablet's find popup while it is open (viewer.md 「너비
/// 등급과 터치 배치」 도구 막대). `place_of` names where a hit stands, in the product's words.
/// What was pressed.
pub fn find_results<P: Copy + Ord>(
    ui: &mut Ui,
    find: &mut Find<P>,
    env: &PanelEnv<'_>,
    place: Option<ScreenRect>,
    place_of: impl Fn(&Hit<P>) -> ScreenText,
) -> Option<FindAnswer> {
    if find.hits.is_empty() {
        return None;
    }
    let place = place.or_else(|| {
        let popup = find.popup.take()?;
        let bottom = ui.max_rect().bottom();
        Some(ScreenRect::from_min_max(
            popup.left_bottom(),
            pos2(popup.right(), bottom),
        ))
    });
    let l10n = env.l10n;
    let title = l10n.text_with(
        VIEWER_FIND_RESULTS_TITLE,
        &Args::new()
            .text("name", find.query.as_str())
            .number("count", find.hits.len() as f64),
    );
    let rows: Vec<ResultRow> = find
        .hits
        .iter()
        .map(|h| ResultRow {
            place: place_of(h),
            excerpt: h.excerpt.clone(),
        })
        .collect();
    let mut results = FindResults::new(
        env.look,
        l10n.text(VIEWER_FIND_RESULTS_NAME),
        title,
        &rows,
        find.hit,
    );
    if let Some(place) = place {
        results = results.placed(place);
    }
    results.show(ui).map(FindAnswer::ShowHit)
}
