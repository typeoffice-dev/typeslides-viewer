//! The find across the slides and their speaker notes (viewer.md 「찾기」): the view state's find
//! (`slideglance_panels::Find`) driven from the viewer's find field, the marks the slide draws for
//! its hits and a comment's element, and the results list over the slide area.

use std::collections::BTreeSet;

use egui::{Rect as ScreenRect, Theme, Ui};
use slideglance_canvas::Highlight;
use slideglance_panels::widgets::element_mark;
pub use slideglance_panels::{Hit, HitPlace};
use slideglance_panels::{PanelEnv, SearchFailure, find_results};

use crate::show::slide_failed;
use crate::{View, Viewer};

impl Viewer {
    /// Finds `query` on every slide and in every slide's notes and shows the first hit at or
    /// after the slide shown.
    pub fn search(&mut self, query: &str) {
        let failures = self.deck_view.search(self.shown.as_ref(), query);
        self.searched(failures);
    }

    /// Tells the last slide a search could not draw, and marks the hits.
    fn searched(&mut self, failures: Vec<SearchFailure>) {
        if let Some((slide, e)) = failures.last() {
            self.slide_problem = Some((*slide, slide_failed(*slide, e)));
        }
        self.mark_hits();
    }

    /// After a build that changed `changed` (every slide when `all`): the hits of the slides it
    /// changed are searched again and the others kept.
    pub(crate) fn search_again(&mut self, all: bool, changed: &BTreeSet<String>) {
        let failures = self
            .deck_view
            .search_again(self.shown.as_ref(), all, changed);
        self.searched(failures);
    }

    /// After the notes pane's width changed: the notes hits are found again where the notes
    /// stand at the new width.
    pub(crate) fn search_notes_again(&mut self) {
        let failures = self.deck_view.search_notes_again(self.shown.as_ref());
        self.searched(failures);
    }

    /// Shows the next hit, or the previous one.
    pub fn next_hit(&mut self, forward: bool) {
        self.deck_view.next_hit(forward);
        self.mark_hits();
    }

    /// Shows the hit `i`: its slide, and the notes pane when the hit is in the notes.
    pub(crate) fn show_hit(&mut self, i: usize) {
        self.deck_view.show_hit(i);
        self.mark_hits();
    }

    /// Closes the find: the text, the hits and their marks go.
    pub fn close_find(&mut self) {
        self.find_bar = false;
        self.deck_view.close_find();
        self.mark_hits();
    }

    /// Marks on the canvas the hits on the slide shown, the current one outlined, and the
    /// element a comment points at; a show marks none.
    pub(crate) fn mark_hits(&mut self) {
        let theme = self.theme;
        let mut marks: Vec<Highlight> = Vec::new();
        if !self.view.is_show() {
            marks = self.deck_view.slide_marks(theme);
            if let Some(flash) = self.comments.flash_on(self.deck_view.slide) {
                marks.push(element_mark(theme, flash));
            }
        }
        self.deck_view.canvas.highlights = marks;
    }

    /// The marks the notes pane draws on the notes of the slide shown, the current hit outlined.
    pub(crate) fn notes_marks(&self) -> Vec<Highlight> {
        self.deck_view.notes_marks(self.theme)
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
        if self.view != View::Normal {
            return;
        }
        let env = PanelEnv {
            look: &self.look,
            l10n: &self.l10n,
            form: self.form,
            waits: &self.font_downloads,
        };
        if let Some(i) = find_results(ui, &mut self.deck_view, &env, place) {
            self.show_hit(i);
        }
    }
}
