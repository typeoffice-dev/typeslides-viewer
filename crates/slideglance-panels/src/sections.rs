//! The deck's sections as the slide list and the sorter group their slides (viewer.md 「창
//! 구성」 슬라이드 목록 · 섹션 머리글, 「치수」 여러 슬라이드 · 섹션 머리글): each run of slides
//! that one section holds, under its name, in the deck's order. A deck without sections is one
//! run with no header. A section that holds no slide is a run of none under its name, where
//! the deck's order of sections puts it. The runs are made once per build
//! ([`crate::Shown::runs`]).

use std::collections::HashMap;

use slideglance_model::deck::Deck;

/// A run of consecutive slides that one section holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlideRun {
    /// The section's name as its author wrote it; none for slides no section holds.
    pub name: Option<String>,
    /// The section, by its place among the deck's sections; none for slides no section
    /// holds.
    pub section: Option<usize>,
    /// The first slide's index.
    pub start: usize,
    /// How many slides it holds.
    pub len: usize,
}

/// The runs of `deck`'s slides by section, in slide order: a slide joins the run before it when
/// the same section (or no section) holds both. A section holding no slide is a run of none
/// before the run of the next section in the deck's order, or at the end.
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
                    section,
                    start: index,
                    len: 1,
                },
            )),
        }
    }
    let mut runs: Vec<SlideRun> = runs.into_iter().map(|(_, run)| run).collect();
    for (index, section) in deck.sections.iter().enumerate() {
        if !section.slides.is_empty() {
            continue;
        }
        let at = runs
            .iter()
            .position(|run| run.section.is_some_and(|s| s > index))
            .unwrap_or(runs.len());
        let start = runs.get(at).map_or(deck.slides.len(), |run| run.start);
        runs.insert(
            at,
            SlideRun {
                name: Some(section.name.clone()),
                section: Some(index),
                start,
                len: 0,
            },
        );
    }
    runs
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use slideglance_model::deck::{Deck, Section, Slide};

    use super::*;

    fn deck(sections: &[(&str, &[&str])]) -> Deck {
        let mut deck = Deck::default();
        for (name, keys) in sections {
            for key in *keys {
                deck.slides.push(Arc::from(Slide {
                    key: (*key).to_string(),
                    ..Slide::default()
                }));
            }
            deck.sections.push(Section {
                name: (*name).to_string(),
                slides: keys.iter().map(|k| (*k).to_string()).collect(),
            });
        }
        deck
    }

    fn run(name: &str, section: usize, start: usize, len: usize) -> SlideRun {
        SlideRun {
            name: Some(name.to_string()),
            section: Some(section),
            start,
            len,
        }
    }

    #[test]
    fn a_section_holding_no_slide_is_a_run_of_none_in_the_order_of_sections() {
        let runs = slide_runs(&deck(&[
            ("빈 앞", &[]),
            ("가", &["a", "b"]),
            ("빈", &[]),
            ("나", &["c"]),
            ("빈 끝", &[]),
        ]));
        assert_eq!(
            runs,
            [
                run("빈 앞", 0, 0, 0),
                run("가", 1, 0, 2),
                run("빈", 2, 2, 0),
                run("나", 3, 2, 1),
                run("빈 끝", 4, 3, 0),
            ]
        );
        // A deck without sections is one run with no header.
        let mut plain = deck(&[("가", &["a", "b"])]);
        plain.sections.clear();
        assert_eq!(
            slide_runs(&plain),
            [SlideRun {
                name: None,
                section: None,
                start: 0,
                len: 2
            }]
        );
    }
}
