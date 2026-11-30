//! The find across the slides and their speaker notes (viewer.md 「찾기」, 「공용 패널」): the hits
//! of the last search, the marks the slide and the notes pane draw for them, the results list over
//! the slide area, and what a build does to them. The find field stands in each app's own bar;
//! what it asks reaches the view state through [`DeckView::search`], [`DeckView::next_hit`] and
//! [`DeckView::close_find`].
//!
//! What one edit does through the find: while a search stands, the build that carries the edit
//! has the slides it changed searched again ([`DeckView::search_again`]) and keeps the other
//! slides' hits, renumbered to where their slides stand; the hit counts the slide list's badges
//! read are counted again from the hits, never from the slides.
//!
//! Bound: the hits of one search and their count on each slide holding one, released when another
//! text is searched or the find is closed.

use std::collections::BTreeMap;
use std::mem;

use egui::{Rect as ScreenRect, Theme, Ui, pos2};
use slideglance_draw::Rect;
use slideglance_model::deck::Deck;
use slideglance_render::RenderOptions;
use slideglance_render::boxes::search::SearchExcerpt;
use typecore_canvas::CanvasError;
use typecore_canvas::Highlight;
use typecore_l10n::Args;

use crate::DeckView;
use crate::SlidesShownOf;
use crate::keys::{VIEWER_FIND_RESULT_NOTES, VIEWER_FIND_RESULT_SLIDE};
use slideglance_registry::kinds::SLIDE;
use typecore_canvas::Answers;
use typecore_panels::PanelEnv;
use typecore_panels::keys::{VIEWER_FIND_RESULTS_NAME, VIEWER_FIND_RESULTS_TITLE};
use typecore_panels::shown::Shown;
use typecore_panels::widgets::{FindResults, ResultRow, hit_mark};
use typecore_registry::part::PartChanges;

/// Both places a search looks.
const BOTH: &[HitPlace] = &[HitPlace::Slide, HitPlace::Notes];

/// Where a hit stands: on the slide or in its speaker notes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HitPlace {
    /// In the words the slide draws.
    Slide,
    /// In the slide's speaker notes.
    Notes,
}

/// One place the words searched for were found.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    /// The slide, from 0.
    pub slide: usize,
    /// The key of the slide, which a build keeps the hit by.
    pub key: String,
    /// On the slide or in its notes.
    pub place: HitPlace,
    /// Which of the slide's hits at that place it is, from 0, in drawing order.
    pub nth: usize,
    /// The boxes the found words cover, in px of the slide or of the notes as the notes pane
    /// sets them at its width.
    pub boxes: Vec<Rect>,
    /// The found words with a little of what stands around them.
    pub excerpt: SearchExcerpt,
}

impl Hit {
    /// The order of the hits: by slide, the slide's own words before its notes, then in
    /// drawing order.
    fn order(&self) -> (usize, HitPlace, usize) {
        (self.slide, self.place, self.nth)
    }
}

/// What the find keeps between frames.
#[derive(Debug, Default)]
pub struct Find {
    /// The words searched for.
    pub query: String,
    /// The hits of the last search, in order.
    hits: Vec<Hit>,
    /// The hit shown.
    pub hit: Option<usize>,
    /// Whether the last search found nothing, until the query changes.
    pub found_none: bool,
    /// Where the find field's popup stood this frame (the touch tablet's), which the results
    /// list stands under.
    pub popup: Option<ScreenRect>,
    /// How many hits stand on each slide holding one, counted from the hits.
    counts: BTreeMap<usize, usize>,
}

impl Find {
    /// The hits of the last search, in order.
    #[must_use]
    pub fn hits(&self) -> &[Hit] {
        &self.hits
    }

    /// How many hits stand on the slide at `slide`, which the slide list's badge shows.
    #[must_use]
    pub fn hits_on(&self, slide: usize) -> usize {
        self.counts.get(&slide).copied().unwrap_or(0)
    }

    /// Lets the hits and their counts go, keeping the words searched for.
    pub fn forget_hits(&mut self) {
        self.hits.clear();
        self.hit = None;
        self.counts.clear();
    }

    /// Counts the hits on each slide again.
    fn count(&mut self) {
        self.counts.clear();
        for hit in &self.hits {
            *self.counts.entry(hit.slide).or_default() += 1;
        }
    }

    /// Lets the text, the hits and their counts go.
    fn clear(&mut self) {
        self.query.clear();
        self.hits.clear();
        self.hit = None;
        self.found_none = false;
        self.counts.clear();
    }
}

/// What the results list answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindAnswer {
    /// The row of the hit `i` was pressed: the app shows it ([`DeckView::show_hit`]).
    ShowHit(usize),
}

/// A slide the find could not draw to search, and why.
pub type SearchFailure = (usize, CanvasError);

impl DeckView {
    /// Finds `query` on every slide of `shown` and in every slide's notes and shows the first
    /// hit at or after the slide shown; the slides that could not be drawn to search.
    pub fn search(&mut self, shown: Option<&Shown>, query: &str) -> Vec<SearchFailure> {
        self.find.query = query.to_string();
        self.find.hits.clear();
        self.find.hit = None;
        self.find.found_none = false;
        let mut failures = Vec::new();
        if query.is_empty() {
            self.find.count();
            return failures;
        }
        let Some((shown, built)) = shown.and_then(|s| Some((s, s.built()?))) else {
            return failures;
        };
        let deck = &built.deck;
        for slide in 0..deck.slides.len() {
            self.search_slide(shown, deck, slide, BOTH, &mut failures);
        }
        self.find.hit = self
            .find
            .hits
            .iter()
            .position(|h| h.slide >= self.slide)
            .or(if self.find.hits.is_empty() {
                None
            } else {
                Some(0)
            });
        if let Some(i) = self.find.hit {
            self.slide = self.find.hits[i].slide;
            self.open_notes_for_hit(i);
        }
        self.find.found_none = self.find.hits.is_empty();
        self.find.count();
        failures
    }

    /// Adds the hits of the query at `places` of the slide at `slide`: its own words, its notes.
    fn search_slide(
        &mut self,
        shown: &Shown,
        deck: &Deck,
        slide: usize,
        places: &[HitPlace],
        failures: &mut Vec<SearchFailure>,
    ) {
        let Some(Ok(fonts)) = shown.deck_fonts() else {
            return;
        };
        let options = fonts.options();
        let key = deck.slides[slide].key.clone();
        if places.contains(&HitPlace::Slide) {
            self.search_words(deck, slide, &key, &options, failures);
        }
        if places.contains(&HitPlace::Notes) {
            self.search_notes(deck, slide, &key, &options, failures);
        }
    }

    /// Adds the hits of the query in the words the slide at `slide` draws.
    fn search_words(
        &mut self,
        deck: &Deck,
        slide: usize,
        key: &str,
        options: &RenderOptions<'_>,
        failures: &mut Vec<SearchFailure>,
    ) {
        match self.canvas.cache_mut().drawn(deck, slide, options) {
            Ok(drawn) => {
                let found = drawn.text().search(&self.find.query);
                for (nth, found) in found.into_iter().enumerate() {
                    self.find.hits.push(Hit {
                        slide,
                        key: key.to_owned(),
                        place: HitPlace::Slide,
                        nth,
                        boxes: found.boxes,
                        excerpt: found.excerpt,
                    });
                }
            }
            Err(e) => failures.push((slide, e)),
        }
    }

    /// Adds the hits of the query in the notes of the slide at `slide`, set at the pane's width.
    fn search_notes(
        &mut self,
        deck: &Deck,
        slide: usize,
        key: &str,
        options: &RenderOptions<'_>,
        failures: &mut Vec<SearchFailure>,
    ) {
        let pane = self.notes.options();
        match self.canvas.notes.drawn(deck, slide, &pane, options) {
            Ok(notes) => {
                let found = notes.text().search(&self.find.query);
                for (nth, found) in found.into_iter().enumerate() {
                    self.find.hits.push(Hit {
                        slide,
                        key: key.to_owned(),
                        place: HitPlace::Notes,
                        nth,
                        boxes: found.boxes,
                        excerpt: found.excerpt,
                    });
                }
            }
            Err(e) => failures.push((slide, e)),
        }
    }

    /// After a build of `shown` that changed `changes`: the hits of the slides it changed are
    /// searched again and the others kept, renumbered to where their slides stand now; the
    /// current hit stays where it was when it still stands, and the slide shown does not move.
    /// The slides that could not be drawn to search.
    pub fn search_again(
        &mut self,
        shown: Option<&Shown>,
        changes: &PartChanges,
    ) -> Vec<SearchFailure> {
        let mut failures = Vec::new();
        if self.find.query.is_empty() || (self.find.hits.is_empty() && !self.find.found_none) {
            return failures;
        }
        let Some((shown, built)) = shown.and_then(|s| Some((s, s.built()?))) else {
            self.find.hits.clear();
            self.find.hit = None;
            self.find.count();
            return failures;
        };
        let deck = &built.deck;
        let current = self.current_hit_key();
        let keys = shown.slide_keys();
        let kept: Vec<Hit> = mem::take(&mut self.find.hits)
            .into_iter()
            .filter(|h| !changes.changed(SLIDE, &h.key))
            .filter_map(|mut h| {
                h.slide = keys.index(&h.key)?;
                Some(h)
            })
            .collect();
        self.find.hits = kept;
        match changes.all {
            true => {
                for slide in 0..deck.slides.len() {
                    self.search_slide(shown, deck, slide, BOTH, &mut failures);
                }
            }
            false => {
                for key in changes.keys(SLIDE) {
                    if let Some(slide) = keys.index(key) {
                        self.search_slide(shown, deck, slide, BOTH, &mut failures);
                    }
                }
            }
        }
        self.settle_hits(current);
        failures
    }

    /// After the notes pane's width changed: the notes hits are found again where the notes
    /// stand at the new width; the slides' own hits stay. The slides that could not be drawn to
    /// search.
    pub fn search_notes_again(&mut self, shown: Option<&Shown>) -> Vec<SearchFailure> {
        let mut failures = Vec::new();
        if self.find.query.is_empty() || self.find.hits.is_empty() {
            return failures;
        }
        let Some((shown, built)) = shown.and_then(|s| Some((s, s.built()?))) else {
            return failures;
        };
        let deck = &built.deck;
        let current = self.current_hit_key();
        self.find.hits.retain(|h| h.place == HitPlace::Slide);
        for slide in 0..deck.slides.len() {
            self.search_slide(shown, deck, slide, &[HitPlace::Notes], &mut failures);
        }
        self.settle_hits(current);
        failures
    }

    /// The key of the current hit: its slide's key, its place and its rank there.
    fn current_hit_key(&self) -> Option<(String, HitPlace, usize)> {
        self.find
            .hit
            .and_then(|i| self.find.hits.get(i))
            .map(|h| (h.key.clone(), h.place, h.nth))
    }

    /// Puts the hits in order and the current hit back on `current` when it still stands, else
    /// on the first hit at or after the slide shown, without moving the slide shown.
    fn settle_hits(&mut self, current: Option<(String, HitPlace, usize)>) {
        self.find.hits.sort_by_key(Hit::order);
        let slide = self.slide;
        let hits = &self.find.hits;
        self.find.hit = current
            .and_then(|(key, place, nth)| {
                hits.iter()
                    .position(|h| h.key == key && h.place == place && h.nth == nth)
            })
            .or_else(|| hits.iter().position(|h| h.slide >= slide))
            .or(if hits.is_empty() { None } else { Some(0) });
        self.find.found_none = self.find.hits.is_empty();
        self.find.count();
    }

    /// Shows the next hit, or the previous one.
    pub fn next_hit(&mut self, forward: bool) {
        let n = self.find.hits.len();
        if n == 0 {
            return;
        }
        let i = match (self.find.hit, forward) {
            (None, _) => 0,
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
        };
        self.show_hit(i);
    }

    /// Shows the hit `i`: its slide, and the notes pane when the hit is in the notes.
    pub fn show_hit(&mut self, i: usize) {
        let Some(hit) = self.find.hits.get(i) else {
            return;
        };
        self.find.hit = Some(i);
        self.slide = hit.slide;
        self.open_notes_for_hit(i);
    }

    /// Opens a folded notes pane when the hit `i` is in the notes (viewer.md 「찾기」).
    fn open_notes_for_hit(&mut self, i: usize) {
        if self
            .find
            .hits
            .get(i)
            .is_some_and(|h| h.place == HitPlace::Notes)
        {
            self.notes.open = true;
        }
    }

    /// Closes the find: the text, the hits and their marks go.
    pub fn close_find(&mut self) {
        self.find.clear();
    }

    /// The marks of the hits on the slide shown in the selection colour of `theme`, the current
    /// one outlined.
    #[must_use]
    pub fn slide_marks(&self, theme: Theme) -> Vec<Highlight> {
        self.marks(theme, HitPlace::Slide)
    }

    /// The marks the notes pane draws on the notes of the slide shown, the current hit outlined.
    #[must_use]
    pub fn notes_marks(&self, theme: Theme) -> Vec<Highlight> {
        self.marks(theme, HitPlace::Notes)
    }

    /// The marks of the hits at `place` of the slide shown.
    fn marks(&self, theme: Theme, place: HitPlace) -> Vec<Highlight> {
        self.find
            .hits
            .iter()
            .enumerate()
            .filter(|(_, h)| h.slide == self.slide && h.place == place)
            .flat_map(|(i, h)| {
                let current = self.find.hit == Some(i);
                h.boxes.iter().map(move |r| hit_mark(theme, *r, current))
            })
            .collect()
    }
}

/// The results list while a search found something, in `place` or at the slide area's top right
/// (mockup `.vw-fres`); under the touch tablet's find popup while it is open (viewer.md 「너비
/// 등급과 터치 배치」 도구 막대). What was pressed.
pub fn find_results(
    ui: &mut Ui,
    view: &mut DeckView,
    env: &PanelEnv<'_>,
    place: Option<ScreenRect>,
) -> Option<FindAnswer> {
    if view.find.hits.is_empty() {
        return None;
    }
    let place = place.or_else(|| {
        let popup = view.find.popup.take()?;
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
            .text("name", view.find.query.as_str())
            .number("count", view.find.hits.len() as f64),
    );
    let rows: Vec<ResultRow> = view
        .find
        .hits
        .iter()
        .map(|h| {
            let key = match h.place {
                HitPlace::Slide => VIEWER_FIND_RESULT_SLIDE,
                HitPlace::Notes => VIEWER_FIND_RESULT_NOTES,
            };
            ResultRow {
                place: l10n.text_with(key, &Args::new().number("number", h.slide as f64 + 1.0)),
                excerpt: h.excerpt.clone(),
            }
        })
        .collect();
    let mut results = FindResults::new(
        env.look,
        l10n.text(VIEWER_FIND_RESULTS_NAME),
        title,
        &rows,
        view.find.hit,
    );
    if let Some(place) = place {
        results = results.placed(place);
    }
    results.show(ui).map(FindAnswer::ShowHit)
}
