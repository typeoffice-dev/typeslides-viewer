//! The find across the slides and their speaker notes (viewer.md 「찾기」): the view state's find
//! (`typeslides_panels::Find`) driven from the viewer's find field, the marks the slide draws for
//! its hits and a comment's element, and the results list over the slide area.

use egui::{Rect as ScreenRect, Theme, Ui};
use typecore_panels::PanelEnv;
use typecore_panels::find::FindAnswer;
use typeslides_panels::{FindPage, SearchFailure, SlidesShownOf, find_results};
pub use typeslides_panels::{Hit, HitPlace};

use crate::show_host::slide_failed;
use crate::{View, Viewer};

impl Viewer {
    /// Finds `query` on every slide and in every slide's notes and shows the first hit at or
    /// after the slide shown.
    pub fn search(&mut self, query: &str) {
        let failures = self.slides.deck_view.search(self.app.shown(), query);
        self.searched(failures);
    }

    /// Tells the last slide a search could not draw, and marks the hits. The viewer searches
    /// no master view page, so every page a search names is a slide.
    pub(crate) fn searched(&mut self, failures: Vec<SearchFailure>) {
        let last = failures.iter().rev().find_map(|(page, e)| match page {
            FindPage::Slide(slide) => Some((*slide, e)),
            FindPage::Template(_) => None,
        });
        if let Some((slide, e)) = last {
            self.slides.slide_problem = Some((slide, slide_failed(slide, e)));
        }
        self.mark_hits();
    }

    /// Shows the next hit, or the previous one.
    pub fn next_hit(&mut self, forward: bool) {
        self.slides.deck_view.next_hit(forward);
        self.mark_hits();
    }

    /// Shows the hit `i`: its slide, and the notes pane when the hit is in the notes.
    pub(crate) fn show_hit(&mut self, i: usize) {
        self.slides.deck_view.show_hit(i);
        self.mark_hits();
    }

    /// Closes the find: the text, the hits and their marks go.
    pub fn close_find(&mut self) {
        self.slides.find_bar = false;
        self.slides.deck_view.close_find();
        self.mark_hits();
    }

    /// Marks on the canvas the hits on the slide shown, the current one outlined, and the
    /// element a comment points at; a show marks none.
    pub(crate) fn mark_hits(&mut self) {
        self.slides
            .deck_view
            .mark(self.slides.theme, self.slides.view.is_show());
    }

    /// Takes the theme `ui` draws in, marking the hits again in its colours when it changed.
    pub(crate) fn follow_theme(&mut self, ui: &Ui) {
        let theme: Theme = ui.ctx().theme();
        if theme != self.slides.theme {
            self.slides.theme = theme;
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
        if self.slides.view != View::Normal {
            return;
        }
        let env = PanelEnv {
            look: self.app.look(),
            l10n: self.app.l10n(),
            form: self.app.window_form().form(),
            waits: self.app.font_downloads(),
        };
        let deck = self
            .app
            .shown()
            .and_then(|s| s.built())
            .map(|b| b.deck.as_ref());
        if let Some(FindAnswer::ShowHit(i)) =
            find_results(ui, &mut self.slides.deck_view, &env, place, deck)
        {
            self.show_hit(i);
        }
    }
}
