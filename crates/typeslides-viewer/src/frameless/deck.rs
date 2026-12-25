//! What a host reads of the deck's content besides its slides' pixels: the notes with their
//! formatting, the outline, and the facts of each slide (title, section, layout, whether it is
//! hidden, has notes or media, its transition). Each call reads the slides it is asked about from
//! the model the last build left and keeps nothing: an edit changes what the next call reads,
//! and a build that changes slides says which ones ([`Viewer::take_deck_changes`]), so a host
//! refreshes only those.

use std::collections::BTreeSet;

use typecore_model::relationship::RelKind;
use typecore_model::schema::a;
use typeslides_canvas::slide_reading;
use typeslides_doc::slide_title;
use typeslides_model::deck::{Deck, Slide};
use typeslides_model::schema::p;
use typeslides_playback::transition::stated;
use typeslides_render::{notes_text, slide_size};

use crate::Viewer;

/// A stretch of a note with one formatting.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NoteRun {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// The size in points, where the run states one.
    pub size: Option<f64>,
    /// `RRGGBB` of a colour the run states as a plain RGB value; a theme colour is not resolved.
    pub color: Option<String>,
    /// Raised (positive) or lowered (negative) in percent of the size, where the run states it.
    pub baseline: Option<f64>,
    /// Whether the run is a hyperlink; the target is the host's to read from the deck's source.
    pub link: bool,
}

/// A paragraph of a note.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NoteParagraph {
    /// The indent level, from 0.
    pub level: i64,
    pub runs: Vec<NoteRun>,
}

/// The transition into a slide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransitionInfo {
    /// The kind's name (`fade`, `push`, `wipe`, ...).
    pub kind: String,
    /// The length in ms.
    pub duration: u32,
}

/// What one slide is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlideInfo {
    /// The slide's number, from 0.
    pub slide: usize,
    /// The key the slide stands under in the source, which an edit maps back to.
    pub key: String,
    /// The words of the title placeholder.
    pub title: Option<String>,
    /// The name of the section the slide is in.
    pub section: Option<String>,
    /// The name of the slide's layout.
    pub layout: Option<String>,
    /// Whether the show skips the slide.
    pub hidden: bool,
    pub has_notes: bool,
    pub has_media: bool,
    pub transition: Option<TransitionInfo>,
}

/// A slide as the outline lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutlineEntry {
    pub info: SlideInfo,
    /// The slide's words in reading order, a paragraph or a table cell a line.
    pub texts: Vec<String>,
    /// The slide's notes, a paragraph a line.
    pub notes: Vec<String>,
}

/// A section of the deck.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionInfo {
    pub name: String,
    /// The first slide of the section, from 0.
    pub first: usize,
    pub count: usize,
}

/// The deck as a whole.
#[derive(Clone, Debug, PartialEq)]
pub struct DeckInfo {
    pub slides: usize,
    /// The slide's size in px.
    pub size: (f64, f64),
    pub sections: Vec<SectionInfo>,
}

/// The slides a build changed since the last call.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeckChanges {
    /// Every slide may differ: the deck was opened or its structure changed.
    pub all: bool,
    /// The numbers of the slides whose content changed, from 0, in order.
    pub slides: Vec<usize>,
}

impl DeckChanges {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        !self.all && self.slides.is_empty()
    }
}

/// What the viewer keeps of the changes until a host takes them: at most one entry for each
/// slide of the deck.
#[derive(Default)]
pub(crate) struct Changed {
    all: bool,
    slides: BTreeSet<usize>,
}

impl Changed {
    pub(crate) fn note(&mut self, all: bool, slides: &[usize]) {
        self.all |= all;
        if !self.all {
            self.slides.extend(slides.iter().copied());
        } else {
            self.slides.clear();
        }
    }
}

impl Viewer {
    /// Takes the slides the builds changed since the last call.
    pub fn take_deck_changes(&mut self) -> DeckChanges {
        let changed = std::mem::take(&mut self.slides.frame.changed);
        DeckChanges {
            all: changed.all,
            slides: changed.slides.into_iter().collect(),
        }
    }

    /// The deck's slide count, size and sections; `None` while no deck is built.
    #[must_use]
    pub fn deck_info(&self) -> Option<DeckInfo> {
        let deck = self.deck()?;
        let (width, height) = slide_size(deck);
        let mut sections = Vec::new();
        for section in &deck.sections {
            let numbers: Vec<usize> = section
                .slides
                .iter()
                .filter_map(|key| deck.slides.iter().position(|s| &s.key == key))
                .collect();
            if let Some(first) = numbers.iter().min() {
                sections.push(SectionInfo {
                    name: section.name.clone(),
                    first: *first,
                    count: numbers.len(),
                });
            }
        }
        Some(DeckInfo {
            slides: deck.slides.len(),
            size: (width, height),
            sections,
        })
    }

    /// What the slide `index` is; `None` for a slide the deck lacks.
    #[must_use]
    pub fn slide_info(&self, index: usize) -> Option<SlideInfo> {
        let deck = self.deck()?;
        let slide = deck.slides.get(index)?;
        Some(info_of(deck, index, slide))
    }

    /// Every slide as the outline lists it.
    #[must_use]
    pub fn outline(&self) -> Vec<OutlineEntry> {
        let Some(deck) = self.deck() else {
            return Vec::new();
        };
        deck.slides
            .iter()
            .enumerate()
            .map(|(i, slide)| OutlineEntry {
                info: info_of(deck, i, slide),
                texts: slide_reading(slide)
                    .iter()
                    .filter_map(|r| r.text.as_deref())
                    .flat_map(str::lines)
                    .map(str::to_owned)
                    .collect(),
                notes: plain_notes(slide),
            })
            .collect()
    }

    /// The notes of the slide `index` with their formatting, a paragraph each; empty for a
    /// slide without notes, `None` for a slide the deck lacks.
    #[must_use]
    pub fn slide_notes(&self, index: usize) -> Option<Vec<NoteParagraph>> {
        let slide = self.deck()?.slides.get(index)?;
        let Some(notes) = &slide.notes else {
            return Some(Vec::new());
        };
        let mut out = Vec::new();
        if let Some(tree) = notes
            .notes
            .c_sld
            .as_deref()
            .and_then(|c| c.sp_tree.as_deref())
        {
            collect(tree, &mut out);
        }
        Some(out)
    }
}

fn info_of(deck: &Deck, index: usize, slide: &Slide) -> SlideInfo {
    let transition = stated(deck, slide).and_then(|(t, _)| transition_of(t));
    SlideInfo {
        slide: index,
        key: slide.key.clone(),
        title: slide_title(&slide.slide),
        section: deck
            .sections
            .iter()
            .find(|s| s.slides.contains(&slide.key))
            .map(|s| s.name.clone()),
        layout: deck
            .masters
            .iter()
            .flat_map(|m| &m.layouts)
            .find(|l| l.key == slide.layout)
            .and_then(|l| l.layout.c_sld.as_deref())
            .and_then(|c| c.name.clone()),
        hidden: slide.slide.show == Some(false),
        has_notes: !plain_notes(slide).is_empty(),
        has_media: slide
            .rels
            .iter()
            .any(|r| matches!(r.kind, RelKind::Video | RelKind::Audio | RelKind::Media)),
        transition,
    }
}

/// The transition a slide comes in by: its kind by the name of the element and its length as the
/// playback reads it (`p14:dur`, else the speed's: `fast` 500, `med` 750, `slow` 1000).
fn transition_of(t: &p::SlideTransition) -> Option<TransitionInfo> {
    let choice = format!("{:?}", t.choice.as_ref()?);
    let kind = choice
        .split(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let duration = t
        .dur
        .as_deref()
        .and_then(|d| d.trim().parse::<u32>().ok())
        .unwrap_or(match &t.spd {
            Some(p::TransitionSpeed::Slow) => 1000,
            Some(p::TransitionSpeed::Med) => 750,
            _ => 500,
        });
    Some(TransitionInfo { kind, duration })
}

fn plain_notes(slide: &Slide) -> Vec<String> {
    slide
        .notes
        .as_ref()
        .and_then(|n| notes_text(&n.notes))
        .map(|t| t.lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

/// The paragraphs of the notes page's shapes but the slide number's, groups entered.
fn collect(group: &p::GroupShape, out: &mut Vec<NoteParagraph>) {
    for child in &group.choice {
        match child {
            p::GroupShapeChoiceChoice::Sp(shape) => {
                let number = shape
                    .nv_sp_pr
                    .as_deref()
                    .and_then(|nv| nv.nv_pr.as_deref())
                    .and_then(|nv| nv.ph.as_deref())
                    .is_some_and(|ph| ph.type_ == Some(p::PlaceholderType::SldNum));
                if number {
                    continue;
                }
                for paragraph in shape.tx_body.iter().flat_map(|b| &b.p) {
                    let runs: Vec<NoteRun> = paragraph.choice.iter().filter_map(run_of).collect();
                    if runs.iter().any(|r| !r.text.is_empty()) {
                        let level = paragraph
                            .p_pr
                            .as_deref()
                            .and_then(|p| p.lvl)
                            .unwrap_or_default();
                        out.push(NoteParagraph { level, runs });
                    }
                }
            }
            p::GroupShapeChoiceChoice::GrpSp(inner) => collect(inner, out),
            _ => {}
        }
    }
}

fn run_of(item: &a::TextParagraphChoiceChoice) -> Option<NoteRun> {
    let (text, props) = match item {
        a::TextParagraphChoiceChoice::R(r) => (r.t.as_deref()?, r.r_pr.as_deref()),
        a::TextParagraphChoiceChoice::Fld(f) => (f.t.as_deref()?, f.r_pr.as_deref()),
        a::TextParagraphChoiceChoice::Br(_) => {
            return Some(NoteRun {
                text: "\n".to_owned(),
                ..NoteRun::default()
            });
        }
        a::TextParagraphChoiceChoice::M(_) => return None,
    };
    let mut run = NoteRun {
        text: text.to_owned(),
        ..NoteRun::default()
    };
    if let Some(props) = props {
        run.bold = props.b == Some(true);
        run.italic = props.i == Some(true);
        run.underline = props
            .u
            .as_ref()
            .is_some_and(|u| *u != a::TextUnderlineType::None);
        run.strike = props
            .strike
            .as_ref()
            .is_some_and(|s| *s != a::TextStrikeType::NoStrike);
        run.size = props.sz.map(|s| s.0 as f64 / 100.0);
        run.baseline = props.baseline.map(|b| b.0 as f64 / 1000.0);
        run.link = props.hlink_click.is_some();
        run.color = explicit_color(props);
    }
    Some(run)
}

/// The `RRGGBB` of a run's solid fill when it is a plain RGB value.
fn explicit_color(props: &a::TextCharacterProperties) -> Option<String> {
    let Some(a::TextCharacterPropertiesChoiceChoice::SolidFill(fill)) = &props.choice else {
        return None;
    };
    match fill.choice.as_ref()? {
        a::SolidColorFillPropertiesChoiceChoice::SrgbClr(c) => c.val.clone(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str, props: Option<a::TextCharacterProperties>) -> a::TextParagraphChoiceChoice {
        a::TextParagraphChoiceChoice::R(Box::new(a::RegularTextRun {
            r_pr: props.map(Box::new),
            t: Some(text.to_owned()),
            ..a::RegularTextRun::default()
        }))
    }

    fn tree(paragraphs: Vec<a::TextParagraph>) -> p::GroupShape {
        let shape = p::Shape {
            tx_body: Some(Box::new(a::TextBody {
                p: paragraphs,
                ..a::TextBody::default()
            })),
            ..p::Shape::default()
        };
        p::GroupShape {
            choice: vec![p::GroupShapeChoiceChoice::Sp(Box::new(shape))],
            ..p::GroupShape::default()
        }
    }

    #[test]
    fn a_note_keeps_its_paragraphs_and_what_each_run_states() {
        let bold = a::TextCharacterProperties {
            b: Some(true),
            ..a::TextCharacterProperties::default()
        };
        let styled = a::TextCharacterProperties {
            i: Some(true),
            u: Some(a::TextUnderlineType::Sng),
            strike: Some(a::TextStrikeType::SngStrike),
            hlink_click: Some(Box::default()),
            ..a::TextCharacterProperties::default()
        };
        let none = a::TextCharacterProperties {
            u: Some(a::TextUnderlineType::None),
            ..a::TextCharacterProperties::default()
        };
        let first = a::TextParagraph {
            choice: vec![
                run("Open ", None),
                run("with", Some(bold)),
                run(" care", Some(none)),
            ],
            ..a::TextParagraph::default()
        };
        let second = a::TextParagraph {
            p_pr: Some(Box::new(a::TextParagraphProperties {
                lvl: Some(1),
                ..a::TextParagraphProperties::default()
            })),
            choice: vec![run("Then link", Some(styled))],
            ..a::TextParagraph::default()
        };
        let empty = a::TextParagraph::default();
        let mut out = Vec::new();
        collect(&tree(vec![first, empty, second]), &mut out);
        assert_eq!(out.len(), 2, "an empty paragraph is left out");
        assert_eq!(out[0].level, 0);
        let texts: Vec<&str> = out[0].runs.iter().map(|r| r.text.as_str()).collect();
        assert_eq!(texts, ["Open ", "with", " care"]);
        assert!(!out[0].runs[0].bold && out[0].runs[1].bold);
        assert!(!out[0].runs[2].underline, "underline none is no underline");
        assert_eq!(out[1].level, 1);
        let styled = &out[1].runs[0];
        assert!(styled.italic && styled.underline && styled.strike && styled.link);
    }
}
