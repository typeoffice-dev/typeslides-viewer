//! The deck's sections as the slide list and the sorter group their slides (viewer.md 「창
//! 구성」 슬라이드 목록 · 섹션 머리글, 「치수」 여러 슬라이드 · 섹션 머리글): each run of slides
//! that one section holds, under its name, in the deck's order. A deck without sections is one
//! run with no header (`slideglance_panels::slide_runs`). Folding a section hides its slides in
//! both views until another presentation opens.

use slideglance_look::widgets::{ListResponse, ListSection, SectionName};
pub(crate) use slideglance_panels::SlideRun;

use crate::Viewer;

impl Viewer {
    /// The list sections of `runs`, each of `rows(run)` rows, folded as the user left them.
    pub(crate) fn list_sections(
        &self,
        runs: &[SlideRun],
        rows: impl Fn(&SlideRun) -> usize,
    ) -> Vec<ListSection> {
        runs.iter()
            .map(|run| match &run.name {
                Some(name) => ListSection::named(SectionName::Written(name.clone()), rows(run))
                    .collapsed(self.folded.contains(name)),
                None => ListSection::rows(rows(run)),
            })
            .collect()
    }

    /// Folds or unfolds the section whose header `response` says was pressed.
    pub(crate) fn fold_pressed(&mut self, runs: &[SlideRun], response: ListResponse) {
        let Some(name) = response
            .toggled
            .and_then(|index| runs.get(index))
            .and_then(|run| run.name.clone())
        else {
            return;
        };
        match self.folded.iter().position(|n| *n == name) {
            Some(at) => {
                self.folded.remove(at);
            }
            None => self.folded.push(name),
        }
    }
}
