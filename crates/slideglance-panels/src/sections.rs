//! The deck's sections as the slide list and the sorter group their slides (viewer.md 「창
//! 구성」 슬라이드 목록 · 섹션 머리글, 「치수」 여러 슬라이드 · 섹션 머리글): each run of slides
//! that one section holds, under its name, in the deck's order. A deck without sections is one
//! run with no header. The runs are made once per build ([`crate::Shown::runs`]).

use std::collections::HashMap;

use slideglance_model::deck::Deck;

/// A run of consecutive slides that one section holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlideRun {
    /// The section's name as its author wrote it; none for slides no section holds.
    pub name: Option<String>,
    /// The first slide's index.
    pub start: usize,
    /// How many slides it holds.
    pub len: usize,
}

/// The runs of `deck`'s slides by section, in slide order: a slide joins the run before it when
/// the same section (or no section) holds both.
#[must_use]
pub fn slide_runs(deck: &Deck) -> Vec<SlideRun> {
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
