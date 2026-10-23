//! The deck's sections as the slide list and the sorter group their slides (viewer.md 「창
//! 구성」 슬라이드 목록 · 섹션 머리글, 「치수」 여러 슬라이드 · 섹션 머리글): each run of slides
//! that one section holds, under its name, in the deck's order. A deck without sections is one
//! run with no header. Folding a section hides its slides in both views until another
//! presentation opens.

use std::collections::HashMap;

use slideglance_look::widgets::{ListResponse, ListSection, SectionName};
use slideglance_model::deck::Deck;

use crate::Viewer;

/// A run of consecutive slides that one section holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SlideRun {
    /// The section's name as its author wrote it; none for slides no section holds.
    pub name: Option<String>,
    /// The first slide's index.
    pub start: usize,
    /// How many slides it holds.
    pub len: usize,
}

/// The runs of `deck`'s slides by section, in slide order: a slide joins the run before it when
/// the same section (or no section) holds both.
pub(crate) fn slide_runs(deck: &Deck) -> Vec<SlideRun> {
    let owner: HashMap<&str, usize> = deck
        .sections
        .iter()
        .enumerate()
        .flat_map(|(index, section)| section.slides.iter().map(move |key| (key.as_str(), index)))
        .collect();
    let mut runs: Vec<(Option<usize>, SlideRun)> = Vec::new();
    for (index, slide) in deck.slides.iter().enumerate() {
        let section = owner.get(slide.key.as_str()).copied();
        match runs.last_mut() {
            Some((last, run)) if *last == section => run.len += 1,
            _ => runs.push((
                section,
                SlideRun {
                    name: section.map(|s| deck.sections[s].name.clone()),
                    start: index,
                    len: 1,
                },
            )),
        }
    }
    runs.into_iter().map(|(_, run)| run).collect()
}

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
