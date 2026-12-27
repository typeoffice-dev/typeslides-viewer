//! The find across the slides and their speaker notes (viewer.md 「찾기」, 「공용 패널」): the
//! slides searched and their notes, the marks the slide and the notes pane draw for the hits, and
//! the results list's places. The hits, their order and the results list are the shared panels'
//! ([`typecore_panels::find`]). The find field stands in each app's own bar; what it asks reaches
//! the view state through [`DeckView::search`], [`DeckView::next_hit`] and
//! [`DeckView::close_find`].
//!
//! A slide is searched in its own elements' words alone (`DrawnSlide::own_text`): the words a
//! slide master or a slide layout draws on every slide using it are the template's, never a
//! slide's hit. An app with a master view ([`TemplateFind::searched`], the editor) finds them once,
//! on their own master's or layout's page, after every slide, each master followed by its layouts
//! as the master view lists them, and never in a placeholder, whose words are prompts for the
//! slides (PowerPoint 16.114, measured). The viewer has no master view and does not find them.
//!
//! What one edit does through the find: while a search stands, the build that carries the edit
//! has the slides, masters and layouts it changed searched again ([`DeckView::search_again`]), a
//! master's layouts with it, and keeps the other hits on the pages their parts stand on now; the
//! hit counts the slide list's badges read are counted again from the hits, never from the
//! slides.
//!
//! Bound: the hits of one search and their count on each page holding one, released when another
//! text is searched or the find is closed; the template pages the find drew, kept while it stands.

use std::collections::BTreeMap;
use std::sync::Arc;

use egui::{Rect as ScreenRect, Theme, Ui};
use typecore_canvas::Highlight;
use typecore_l10n::Args;
use typeslides_canvas::{DrawnSlide, MasterPageState, changed_template_parts};
use typeslides_model::deck::Deck;
use typeslides_render::boxes::text::SlideText;
use typeslides_render::{MasterPage, RenderOptions, master_page_count, master_page_placeholders};

use crate::DeckView;
use crate::SlidesShownOf;
use crate::keys::{
    VIEWER_FIND_RESULT_LAYOUT, VIEWER_FIND_RESULT_MASTER, VIEWER_FIND_RESULT_NOTES,
    VIEWER_FIND_RESULT_SLIDE,
};
use typecore_panels::PanelEnv;
use typecore_panels::find::{self, FindAnswer, HitKey};
use typecore_panels::shown::Shown;
use typecore_registry::part::{PartChanges, PartId};
use typeslides_registry::kinds::{MASTER, SLIDE, layout_id};

/// Both places a search looks.
const BOTH: &[HitPlace] = &[HitPlace::Slide, HitPlace::Notes];

/// Where a hit stands on its page: in the words the page draws or in a slide's speaker notes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HitPlace {
    /// In the words the page draws.
    Slide,
    /// In the slide's speaker notes.
    Notes,
}

/// The page a hit is on, in the find's order: every slide, then the master view's pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FindPage {
    /// The slide at this place, from 0.
    Slide(usize),
    /// The master view's page at this row of its list (`typeslides_render::MasterPage::at`):
    /// a master, or one of its layouts. The hit's part names it across builds; the row is where
    /// that part stands in the build shown.
    Template(usize),
}

/// One place on a page the words searched for were found.
pub type Hit = find::Hit<HitPlace, FindPage>;

/// What the find of a presentation keeps between frames.
pub type Find = find::Find<HitPlace, FindPage>;

/// A page the find could not draw to search, and why.
pub type SearchFailure = find::SearchFailure<FindPage>;

/// The master view's pages, shared by its canvas and the find, and what the find reads of the
/// master view: one page drawn once serves both.
#[derive(Default)]
pub struct TemplateFind {
    /// Whether the find searches the masters' and layouts' own words: an app with a master view
    /// sets it.
    pub searched: bool,
    /// The master view's canvas state: its zoom, its scroll, its edit state and the pages drawn,
    /// by the view and by the find. Its pages are let go when neither the view nor a search
    /// holds them.
    pub pages: MasterPageState,
    /// The row of the master view's list shown, while the master view shows.
    pub shown: Option<usize>,
    /// The build the hits of the masters and layouts were last searched in.
    under: Option<Arc<Deck>>,
}

/// The part of `deck` the master view's row `row` shows: a master by its key, a layout by its
/// master's key and its own.
#[must_use]
pub fn template_part(deck: &Deck, row: usize) -> Option<PartId> {
    match MasterPage::at(deck, row)? {
        MasterPage::Master(m) => Some(PartId::new(MASTER, &deck.masters.get(m)?.key)),
        MasterPage::Layout(m, l) => {
            let master = deck.masters.get(m)?;
            Some(layout_id(&master.key, &master.layouts.get(l)?.key))
        }
    }
}

/// The words the find searches on the master view's page `page` of `deck`, drawn as `drawn`: the
/// master's or the layout's own elements' words, its placeholders' left out, whose words are
/// prompts for the slides using it.
#[must_use]
pub fn template_text<'d>(deck: &Deck, page: MasterPage, drawn: &'d DrawnSlide) -> SlideText<'d> {
    let placeholders: Vec<String> = master_page_placeholders(deck, page)
        .into_iter()
        .map(|p| p.key)
        .collect();
    drawn
        .own_text()
        .retain(|key| !placeholders.iter().any(|p| p == key))
}

/// The rows of `deck`'s master view by the part each shows.
fn template_rows(deck: &Deck) -> BTreeMap<PartId, usize> {
    (0..master_page_count(deck))
        .filter_map(|row| Some((template_part(deck, row)?, row)))
        .collect()
}

impl DeckView {
    /// The page shown: the master view's row while it shows, else the slide shown.
    #[must_use]
    pub fn page_shown(&self) -> FindPage {
        match self.templates.shown {
            Some(row) => FindPage::Template(row),
            None => FindPage::Slide(self.slide),
        }
    }

    /// Finds `query` on every slide of `shown`, in every slide's notes and, in an app with a
    /// master view, in the masters' and layouts' own words, and shows the first hit at or after
    /// the page shown; the pages that could not be drawn to search. The page of the hit shown
    /// is the app's to show ([`DeckView::show_hit`]).
    pub fn search(&mut self, shown: Option<&Shown>, query: &str) -> Vec<SearchFailure> {
        let mut failures = Vec::new();
        if !self.find.begin(query) {
            return failures;
        }
        let Some((shown, built)) = shown.and_then(|s| Some((s, s.built()?))) else {
            return failures;
        };
        let deck = Arc::clone(&built.deck);
        for slide in 0..deck.slides.len() {
            self.search_slide(shown, &deck, slide, BOTH, &mut failures);
        }
        for row in 0..self.template_count(&deck) {
            self.search_template(shown, &deck, row, &mut failures);
        }
        if self.templates.searched {
            self.templates.under = Some(Arc::clone(&deck));
        }
        if let Some(FindPage::Slide(slide)) = self.find.first_from(&self.page_shown()) {
            self.slide = slide;
            self.open_notes_for_hit();
        }
        failures
    }

    /// How many master view pages the find searches: none without a master view.
    fn template_count(&self, deck: &Deck) -> usize {
        match self.templates.searched {
            true => master_page_count(deck),
            false => 0,
        }
    }

    /// Adds the hits of the query at `places` of the slide at `slide`: its own words, its notes.
    fn search_slide(
        &mut self,
        shown: &Shown,
        deck: &Arc<Deck>,
        slide: usize,
        places: &[HitPlace],
        failures: &mut Vec<SearchFailure>,
    ) {
        let Some(Ok(fonts)) = shown.deck_fonts() else {
            return;
        };
        let options = fonts.options();
        let key = PartId::new(SLIDE, &deck.slides[slide].key);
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
        key: &PartId,
        options: &RenderOptions<'_>,
        failures: &mut Vec<SearchFailure>,
    ) {
        match self.canvas.cache_mut().drawn(deck, slide, options) {
            Ok(drawn) => {
                let found = drawn.own_text().search(&self.find.query);
                for (nth, found) in found.into_iter().enumerate() {
                    self.find.push(Hit {
                        page: FindPage::Slide(slide),
                        key: key.clone(),
                        place: HitPlace::Slide,
                        nth,
                        boxes: found.boxes,
                        excerpt: found.excerpt,
                    });
                }
            }
            Err(e) => failures.push((FindPage::Slide(slide), e)),
        }
    }

    /// Adds the hits of the query in the notes of the slide at `slide`, set at the pane's width.
    fn search_notes(
        &mut self,
        deck: &Arc<Deck>,
        slide: usize,
        key: &PartId,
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
                        page: FindPage::Slide(slide),
                        key: key.clone(),
                        place: HitPlace::Notes,
                        nth,
                        boxes: found.boxes,
                        excerpt: found.excerpt,
                    });
                }
            }
            Err(e) => failures.push((FindPage::Slide(slide), e)),
        }
    }

    /// Adds the hits of the query in the own words of the master view's page at `row`: the
    /// master's or the layout's own shapes, not its placeholders and not the master's shapes a
    /// layout's page draws under its own. Nothing without a master view.
    fn search_template(
        &mut self,
        shown: &Shown,
        deck: &Arc<Deck>,
        row: usize,
        failures: &mut Vec<SearchFailure>,
    ) {
        let (true, Some(page), Some(key)) = (
            self.templates.searched,
            MasterPage::at(deck, row),
            template_part(deck, row),
        ) else {
            return;
        };
        let templates = &mut self.templates;
        let Some(Ok(fonts)) = shown.deck_fonts() else {
            return;
        };
        // Drawn as the master view's edit mode asks a page, so the view and the find draw it once.
        let options = RenderOptions {
            edit_geometry: true,
            ..fonts.options()
        };
        match templates.pages.cache_mut().drawn(deck, row, &options) {
            Ok(drawn) => {
                let found = template_text(deck, page, &drawn).search(&self.find.query);
                for (nth, found) in found.into_iter().enumerate() {
                    self.find.push(Hit {
                        page: FindPage::Template(row),
                        key: key.clone(),
                        place: HitPlace::Slide,
                        nth,
                        boxes: found.boxes,
                        excerpt: found.excerpt,
                    });
                }
            }
            Err(e) => failures.push((FindPage::Template(row), e)),
        }
    }

    /// After a build of `shown` that changed `changes`: the hits of the slides, masters and
    /// layouts it changed are searched again (a master's layouts with it) and the others kept,
    /// on the pages their parts stand on now; the current hit stays where it was when it still
    /// stands, and the page shown does not move. The pages that could not be drawn to search.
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
        let deck = Arc::clone(&built.deck);
        let current = self.find.current_key();
        let keys = shown.slide_keys();
        let rows = match self.templates.searched {
            true => template_rows(&deck),
            false => BTreeMap::new(),
        };
        // The masters and layouts whose pages this build draws otherwise than the build last
        // searched, read by comparing the two builds' parts: a master's change is its layouts'
        // too, since a layout's own words are set in its master's styles.
        let templates = &mut self.templates;
        let again: Vec<PartId> = match templates.searched {
            true => {
                let before = templates.under.replace(Arc::clone(&deck));
                match before {
                    Some(before) if Arc::ptr_eq(&before, &deck) => Vec::new(),
                    Some(before) if !changes.all => changed_template_parts(&before, &deck),
                    _ => rows.keys().cloned().collect(),
                }
            }
            false => Vec::new(),
        };
        // A part the build's changes name is let go by the find too, so it is searched again.
        let again: Vec<PartId> = rows
            .keys()
            .filter(|p| again.contains(p) || changes.changed(p.kind, &p.key))
            .cloned()
            .collect();
        let redrawn: Vec<usize> = again.iter().filter_map(|p| rows.get(p).copied()).collect();
        self.find.keep_unchanged(changes, |part| match part.kind {
            SLIDE => keys.index(&part.key).map(FindPage::Slide),
            _ if again.contains(part) => None,
            _ => rows.get(part).copied().map(FindPage::Template),
        });
        match changes.all {
            true => {
                for slide in 0..deck.slides.len() {
                    self.search_slide(shown, &deck, slide, BOTH, &mut failures);
                }
            }
            false => {
                for key in changes.keys(SLIDE) {
                    if let Some(slide) = keys.index(key) {
                        self.search_slide(shown, &deck, slide, BOTH, &mut failures);
                    }
                }
            }
        }
        for row in redrawn {
            self.search_template(shown, &deck, row, &mut failures);
        }
        self.settle_hits(current);
        failures
    }

    /// After the notes pane's width changed: the notes hits are found again where the notes
    /// stand at the new width; the pages' own hits stay. The slides that could not be drawn to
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
    /// on the first hit at or after the page shown, without moving the page shown.
    fn settle_hits(&mut self, current: Option<HitKey<HitPlace>>) {
        let shown = self.page_shown();
        self.find.settle(current, &shown);
    }

    /// Shows the next hit, or the previous one; its page, which the app shows when it is a
    /// master view's.
    pub fn next_hit(&mut self, forward: bool) -> Option<FindPage> {
        let i = self.find.step(forward)?;
        self.show_hit(i)
    }

    /// Shows the hit `i`: a slide's hit puts its slide on, and the notes pane when the hit is in
    /// the notes. Its page, which the app shows when it is a master view's.
    pub fn show_hit(&mut self, i: usize) -> Option<FindPage> {
        let page = self.find.select(i)?.page;
        if let FindPage::Slide(slide) = page {
            self.slide = slide;
            self.open_notes_for_hit();
        }
        Some(page)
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

    /// Closes the find: the text, the hits, their marks and the template pages drawn to search
    /// go.
    pub fn close_find(&mut self) {
        self.find.clear();
        let templates = &mut self.templates;
        templates.under = None;
        // The pages stay while the master view shows them.
        if templates.shown.is_none() {
            templates.pages.cache_mut().release();
        }
    }

    /// The marks of the hits on the slide shown in the selection colour of `theme`, the current
    /// one outlined.
    #[must_use]
    pub fn slide_marks(&self, theme: Theme) -> Vec<Highlight> {
        self.find
            .marks(theme, &FindPage::Slide(self.slide), HitPlace::Slide)
    }

    /// The marks of the hits on the master view's page at `row`, the current one outlined.
    #[must_use]
    pub fn template_marks(&self, theme: Theme, row: usize) -> Vec<Highlight> {
        self.find
            .marks(theme, &FindPage::Template(row), HitPlace::Slide)
    }

    /// The marks the notes pane draws on the notes of the slide shown, the current hit outlined.
    #[must_use]
    pub fn notes_marks(&self, theme: Theme) -> Vec<Highlight> {
        self.find
            .marks(theme, &FindPage::Slide(self.slide), HitPlace::Notes)
    }
}

/// The name of the master or the layout `part` of `deck`, as the master view's list names it.
fn template_name(deck: &Deck, part: &PartId) -> String {
    for master in &deck.masters {
        if part.kind == MASTER && *master.key == *part.key {
            return master
                .theme
                .name
                .clone()
                .or_else(|| master.master.c_sld.as_deref().and_then(|c| c.name.clone()))
                .unwrap_or_else(|| master.key.clone());
        }
        for layout in &master.layouts {
            if layout_id(&master.key, &layout.key) == *part {
                return layout
                    .layout
                    .c_sld
                    .as_deref()
                    .and_then(|c| c.name.clone())
                    .unwrap_or_else(|| layout.key.clone());
            }
        }
    }
    part.key.to_string()
}

/// The results list while a search found something, in `place` or at the slide area's top right
/// (mockup `.vw-fres`); under the touch tablet's find popup while it is open (viewer.md 「너비
/// 등급과 터치 배치」 도구 막대). A master's or a layout's hit is named as the master view's list
/// names its page, read from `deck`. What was pressed.
pub fn find_results(
    ui: &mut Ui,
    view: &mut DeckView,
    env: &PanelEnv<'_>,
    place: Option<ScreenRect>,
    deck: Option<&Deck>,
) -> Option<FindAnswer> {
    let l10n = env.l10n;
    find::find_results(ui, &mut view.find, env, place, |h| {
        match (h.page, h.place) {
            (FindPage::Slide(slide), place) => {
                let key = match place {
                    HitPlace::Slide => VIEWER_FIND_RESULT_SLIDE,
                    HitPlace::Notes => VIEWER_FIND_RESULT_NOTES,
                };
                l10n.text_with(key, &Args::new().number("number", slide as f64 + 1.0))
            }
            (FindPage::Template(_), _) => {
                let key = match h.key.kind {
                    MASTER => VIEWER_FIND_RESULT_MASTER,
                    _ => VIEWER_FIND_RESULT_LAYOUT,
                };
                let name = deck.map_or_else(|| h.key.key.to_string(), |d| template_name(d, &h.key));
                l10n.text_with(key, &Args::new().text("name", name.as_str()))
            }
        }
    })
}
