//! The find across the slides and their speaker notes (viewer.md 「찾기」): the hits of the last
//! search, the marks the slide and the notes pane draw for them, the results list over the
//! slide area, and what a build does to them.
//!
//! Bound: the hits of one search, released when another text is searched or the find is
//! closed. A build searches again only the slides it changed; the other slides' hits stay.

use std::collections::BTreeSet;

use egui::{Rect as ScreenRect, Theme, Ui, pos2};
use slideglance_canvas::Highlight;
use slideglance_draw::Rect;
use slideglance_l10n::Args;
use slideglance_model::deck::Deck;
use slideglance_panels::Shown;
use slideglance_render::RenderOptions;
use slideglance_render::boxes::search::SearchExcerpt;

use crate::components::{FindResults, ResultRow, element_mark, hit_mark};
use crate::keys::{
    VIEWER_FIND_RESULT_NOTES, VIEWER_FIND_RESULT_SLIDE, VIEWER_FIND_RESULTS_NAME,
    VIEWER_FIND_RESULTS_TITLE,
};
use crate::show::slide_failed;
use crate::{View, Viewer};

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

impl Viewer {
    /// Finds `query` on every slide and in every slide's notes and shows the first hit at or
    /// after the slide shown.
    pub fn search(&mut self, query: &str) {
        self.query = query.to_string();
        self.hits.clear();
        self.hit = None;
        self.found_none = false;
        if query.is_empty() {
            self.mark_hits();
            return;
        }
        let Some(deck) = self.deck_arc() else {
            return;
        };
        for slide in 0..deck.slides.len() {
            self.search_slide(&deck, slide, BOTH);
        }
        self.hit = self
            .hits
            .iter()
            .position(|h| h.slide >= self.deck_view.slide)
            .or(if self.hits.is_empty() { None } else { Some(0) });
        if let Some(i) = self.hit {
            self.deck_view.slide = self.hits[i].slide;
            self.open_notes_for_hit(i);
        }
        self.found_none = self.hits.is_empty();
        self.mark_hits();
    }

    /// Adds the hits of the query at `places` of the slide at `slide`: its own words, its notes.
    fn search_slide(&mut self, deck: &Deck, slide: usize, places: &[HitPlace]) {
        let Some(Ok(fonts)) = self.shown.as_ref().and_then(Shown::deck_fonts) else {
            return;
        };
        // The faces are shared: the copy lets the search borrow the viewer while it draws.
        let fonts = fonts.clone();
        let options = fonts.options();
        let key = deck.slides[slide].key.clone();
        if places.contains(&HitPlace::Slide) {
            self.search_words(deck, slide, &key, &options);
        }
        if places.contains(&HitPlace::Notes) {
            self.search_notes(deck, slide, &key, &options);
        }
    }

    /// Adds the hits of the query in the words the slide at `slide` draws.
    fn search_words(&mut self, deck: &Deck, slide: usize, key: &str, options: &RenderOptions<'_>) {
        match self
            .deck_view
            .canvas
            .cache_mut()
            .drawn(deck, slide, options)
        {
            Ok(drawn) => {
                for (nth, found) in drawn.text().search(&self.query).into_iter().enumerate() {
                    self.hits.push(Hit {
                        slide,
                        key: key.to_owned(),
                        place: HitPlace::Slide,
                        nth,
                        boxes: found.boxes,
                        excerpt: found.excerpt,
                    });
                }
            }
            Err(e) => self.slide_problem = Some((slide, slide_failed(slide, &e))),
        }
    }

    /// Adds the hits of the query in the notes of the slide at `slide`, set at the pane's width.
    fn search_notes(&mut self, deck: &Deck, slide: usize, key: &str, options: &RenderOptions<'_>) {
        let pane = self.notes_pane.options();
        match self
            .deck_view
            .canvas
            .notes
            .drawn(deck, slide, &pane, options)
        {
            Ok(notes) => {
                for (nth, found) in notes.text().search(&self.query).into_iter().enumerate() {
                    self.hits.push(Hit {
                        slide,
                        key: key.to_owned(),
                        place: HitPlace::Notes,
                        nth,
                        boxes: found.boxes,
                        excerpt: found.excerpt,
                    });
                }
            }
            Err(e) => self.slide_problem = Some((slide, slide_failed(slide, &e))),
        }
    }

    /// After a build that changed `changed` (every slide when `all`): the hits of the slides
    /// it changed are searched again and the others kept, renumbered to where their slides
    /// stand now; the current hit stays where it was when it still stands, and the slide
    /// shown does not move.
    pub(crate) fn search_again(&mut self, all: bool, changed: &BTreeSet<String>) {
        if self.query.is_empty() || (self.hits.is_empty() && !self.found_none) {
            return;
        }
        let Some(deck) = self.deck_arc() else {
            self.hits.clear();
            self.hit = None;
            return;
        };
        let current = self.current_hit_key();
        let index_of = |key: &str| deck.slides.iter().position(|s| s.key == key);
        let kept: Vec<Hit> = std::mem::take(&mut self.hits)
            .into_iter()
            .filter(|h| !all && !changed.contains(&h.key))
            .filter_map(|mut h| {
                h.slide = index_of(&h.key)?;
                Some(h)
            })
            .collect();
        self.hits = kept;
        for slide in 0..deck.slides.len() {
            if all || changed.contains(&deck.slides[slide].key) {
                self.search_slide(&deck, slide, BOTH);
            }
        }
        self.settle_hits(current);
    }

    /// After the notes pane's width changed: the notes hits are found again where the notes
    /// stand at the new width; the slides' own hits stay.
    pub(crate) fn search_notes_again(&mut self) {
        if self.query.is_empty() || self.hits.is_empty() {
            return;
        }
        let Some(deck) = self.deck_arc() else {
            return;
        };
        let current = self.current_hit_key();
        self.hits.retain(|h| h.place == HitPlace::Slide);
        for slide in 0..deck.slides.len() {
            self.search_slide(&deck, slide, &[HitPlace::Notes]);
        }
        self.settle_hits(current);
    }

    /// The key of the current hit: its slide's key, its place and its rank there.
    fn current_hit_key(&self) -> Option<(String, HitPlace, usize)> {
        self.hit
            .and_then(|i| self.hits.get(i))
            .map(|h| (h.key.clone(), h.place, h.nth))
    }

    /// Puts the hits in order and the current hit back on `current` when it still stands, else
    /// on the first hit at or after the slide shown, without moving the slide shown.
    fn settle_hits(&mut self, current: Option<(String, HitPlace, usize)>) {
        self.hits.sort_by_key(Hit::order);
        self.hit = current
            .and_then(|(key, place, nth)| {
                self.hits
                    .iter()
                    .position(|h| h.key == key && h.place == place && h.nth == nth)
            })
            .or_else(|| {
                self.hits
                    .iter()
                    .position(|h| h.slide >= self.deck_view.slide)
            })
            .or(if self.hits.is_empty() { None } else { Some(0) });
        self.found_none = self.hits.is_empty();
        self.mark_hits();
    }

    /// Shows the next hit, or the previous one.
    pub fn next_hit(&mut self, forward: bool) {
        let n = self.hits.len();
        if n == 0 {
            return;
        }
        let i = match (self.hit, forward) {
            (None, _) => 0,
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
        };
        self.show_hit(i);
    }

    /// Shows the hit `i`: its slide, and the notes pane when the hit is in the notes.
    pub(crate) fn show_hit(&mut self, i: usize) {
        let Some(hit) = self.hits.get(i) else {
            return;
        };
        self.hit = Some(i);
        self.deck_view.slide = hit.slide;
        self.open_notes_for_hit(i);
        self.mark_hits();
    }

    /// Opens a folded notes pane when the hit `i` is in the notes (viewer.md 「찾기」).
    fn open_notes_for_hit(&mut self, i: usize) {
        if self.hits.get(i).is_some_and(|h| h.place == HitPlace::Notes) {
            self.notes_pane.open = true;
        }
    }

    /// Closes the find: the text, the hits and their marks go.
    pub fn close_find(&mut self) {
        self.find_bar = false;
        self.query.clear();
        self.hits.clear();
        self.hit = None;
        self.found_none = false;
        self.mark_hits();
    }

    /// Marks on the canvas the hits on the slide shown, the current one outlined, and the
    /// element a comment points at; a show marks none.
    pub(crate) fn mark_hits(&mut self) {
        let theme = self.theme;
        let mut marks: Vec<Highlight> = Vec::new();
        if !self.view.is_show() {
            for (i, h) in self.hits.iter().enumerate() {
                if h.slide == self.deck_view.slide && h.place == HitPlace::Slide {
                    let current = self.hit == Some(i);
                    marks.extend(h.boxes.iter().map(|r| hit_mark(theme, *r, current)));
                }
            }
            if let Some(flash) = self.comments.flash_on(self.deck_view.slide) {
                marks.push(element_mark(theme, flash));
            }
        }
        self.deck_view.canvas.highlights = marks;
    }

    /// The marks the notes pane draws on the notes of the slide shown, the current hit outlined.
    pub(crate) fn notes_marks(&self) -> Vec<Highlight> {
        let theme = self.theme;
        self.hits
            .iter()
            .enumerate()
            .filter(|(_, h)| h.slide == self.deck_view.slide && h.place == HitPlace::Notes)
            .flat_map(|(i, h)| {
                let current = self.hit == Some(i);
                h.boxes.iter().map(move |r| hit_mark(theme, *r, current))
            })
            .collect()
    }

    /// The number of hits on each slide, which the slide list's badges show.
    pub(crate) fn hits_on(&self, slide: usize) -> usize {
        self.hits.iter().filter(|h| h.slide == slide).count()
    }

    /// Takes the theme `ui` draws in, marking the hits again in its colours when it changed.
    pub(crate) fn follow_theme(&mut self, ui: &Ui) {
        let theme: Theme = ui.ctx().theme();
        if theme != self.theme {
            self.theme = theme;
            self.mark_hits();
        }
    }

    /// The results list at the slide area's top right while a search found something (mockup
    /// `.vw-fres`); a row pressed shows its hit.
    pub(crate) fn find_results(&mut self, ui: &mut Ui) {
        self.find_results_in(ui, None);
    }

    /// The results list in `place`, or at the slide area's top right; under the touch tablet's
    /// find popup while it is open (viewer.md 「너비 등급과 터치 배치」 도구 막대).
    pub(crate) fn find_results_in(&mut self, ui: &mut Ui, place: Option<ScreenRect>) {
        if self.hits.is_empty() || self.view != View::Normal {
            return;
        }
        let place = place.or_else(|| {
            let popup = self.find_popup.take()?;
            let bottom = ui.max_rect().bottom();
            Some(ScreenRect::from_min_max(
                popup.left_bottom(),
                pos2(popup.right(), bottom),
            ))
        });
        let l10n = &self.l10n;
        let title = l10n.text_with(
            VIEWER_FIND_RESULTS_TITLE,
            &Args::new()
                .text("name", self.query.as_str())
                .number("count", self.hits.len() as f64),
        );
        let rows: Vec<ResultRow> = self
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
            &self.look,
            l10n.text(VIEWER_FIND_RESULTS_NAME),
            title,
            &rows,
            self.hit,
        );
        if let Some(place) = place {
            results = results.placed(place);
        }
        let pressed = results.show(ui);
        if let Some(i) = pressed {
            self.show_hit(i);
        }
    }
}
