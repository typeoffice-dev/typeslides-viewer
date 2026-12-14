//! The find across the slides and their speaker notes (viewer.md 「찾기」, 「공용 패널」): the
//! slides searched and their notes, the marks the slide and the notes pane draw for the hits, and
//! the results list's slide places. A slide is searched in its own elements' words alone
//! (`DrawnSlide::own_text`): the words a slide master or a slide layout draws on every slide
//! using it are the template's, never a slide's hit. The viewer has no master view to show them
//! in, so it does not find them; the editor finds them once, on their own master or layout. The hits, their order and the results list are the shared
//! panels' ([`typecore_panels::find`]). The find field stands in each app's own bar; what it asks
//! reaches the view state through [`DeckView::search`], [`DeckView::next_hit`] and
//! [`DeckView::close_find`].
//!
//! What one edit does through the find: while a search stands, the build that carries the edit
//! has the slides it changed searched again ([`DeckView::search_again`]) and keeps the other
//! slides' hits, renumbered to where their slides stand; the hit counts the slide list's badges
//! read are counted again from the hits, never from the slides.
//!
//! Bound: the hits of one search and their count on each slide holding one, released when another
//! text is searched or the find is closed.

use egui::{Rect as ScreenRect, Theme, Ui};
use typecore_canvas::Highlight;
use typecore_l10n::Args;
use typeslides_model::deck::Deck;
use typeslides_render::RenderOptions;

use crate::DeckView;
use crate::SlidesShownOf;
use crate::keys::{VIEWER_FIND_RESULT_NOTES, VIEWER_FIND_RESULT_SLIDE};
use typecore_panels::PanelEnv;
use typecore_panels::find::{self, FindAnswer, HitKey, SearchFailure};
use typecore_panels::shown::Shown;
use typecore_registry::part::PartChanges;
use typeslides_registry::kinds::SLIDE;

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

/// One place on a slide the words searched for were found.
pub type Hit = find::Hit<HitPlace>;

/// What the find of a presentation keeps between frames.
pub type Find = find::Find<HitPlace>;

impl DeckView {
    /// Finds `query` on every slide of `shown` and in every slide's notes and shows the first
    /// hit at or after the slide shown; the slides that could not be drawn to search.
    pub fn search(&mut self, shown: Option<&Shown>, query: &str) -> Vec<SearchFailure> {
        let mut failures = Vec::new();
        if !self.find.begin(query) {
            return failures;
        }
        let Some((shown, built)) = shown.and_then(|s| Some((s, s.built()?))) else {
            return failures;
        };
        let deck = &built.deck;
        for slide in 0..deck.slides.len() {
            self.search_slide(shown, deck, slide, BOTH, &mut failures);
        }
        if let Some(slide) = self.find.first_from(self.slide) {
            self.slide = slide;
            self.open_notes_for_hit();
        }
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
                let found = drawn.own_text().search(&self.find.query);
                for (nth, found) in found.into_iter().enumerate() {
                    self.find.push(Hit {
                        page: slide,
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
        let options = self.notes.drawn_with(*options);
        match self
            .canvas
            .notes
            .cache_mut()
            .drawn(deck, slide, &pane, &options)
        {
            Ok(notes) => {
                let found = notes.text().search(&self.find.query);
                for (nth, found) in found.into_iter().enumerate() {
                    self.find.push(Hit {
                        page: slide,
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
        if !self.find.stands() {
            return failures;
        }
        let Some((shown, built)) = shown.and_then(|s| Some((s, s.built()?))) else {
            self.find.drop_hits();
            return failures;
        };
        let deck = &built.deck;
        let current = self.find.current_key();
        let keys = shown.slide_keys();
        self.find
            .keep_unchanged(SLIDE, changes, |key| keys.index(key));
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
        if self.find.query.is_empty() || self.find.hits().is_empty() {
            return failures;
        }
        let Some((shown, built)) = shown.and_then(|s| Some((s, s.built()?))) else {
            return failures;
        };
        let deck = &built.deck;
        let current = self.find.current_key();
        self.find.retain(|h| h.place == HitPlace::Slide);
        for slide in 0..deck.slides.len() {
            self.search_slide(shown, deck, slide, &[HitPlace::Notes], &mut failures);
        }
        self.settle_hits(current);
        failures
    }

    /// Puts the hits in order and the current hit back on `current` when it still stands, else
    /// on the first hit at or after the slide shown, without moving the slide shown.
    fn settle_hits(&mut self, current: Option<HitKey<HitPlace>>) {
        self.find.settle(current, self.slide);
    }

    /// Shows the next hit, or the previous one.
    pub fn next_hit(&mut self, forward: bool) {
        if let Some(i) = self.find.step(forward) {
            self.show_hit(i);
        }
    }

    /// Shows the hit `i`: its slide, and the notes pane when the hit is in the notes.
    pub fn show_hit(&mut self, i: usize) {
        let Some(hit) = self.find.select(i) else {
            return;
        };
        self.slide = hit.page;
        self.open_notes_for_hit();
    }

    /// Opens a folded notes pane when the hit shown is in the notes (viewer.md 「찾기」).
    fn open_notes_for_hit(&mut self) {
        let in_notes = self
            .find
            .hit
            .and_then(|i| self.find.hits().get(i))
            .is_some_and(|h| h.place == HitPlace::Notes);
        if in_notes {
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
        self.find.marks(theme, self.slide, HitPlace::Slide)
    }

    /// The marks the notes pane draws on the notes of the slide shown, the current hit outlined.
    #[must_use]
    pub fn notes_marks(&self, theme: Theme) -> Vec<Highlight> {
        self.find.marks(theme, self.slide, HitPlace::Notes)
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
    let l10n = env.l10n;
    find::find_results(ui, &mut view.find, env, place, |h| {
        let key = match h.place {
            HitPlace::Slide => VIEWER_FIND_RESULT_SLIDE,
            HitPlace::Notes => VIEWER_FIND_RESULT_NOTES,
        };
        l10n.text_with(key, &Args::new().number("number", h.page as f64 + 1.0))
    })
}
