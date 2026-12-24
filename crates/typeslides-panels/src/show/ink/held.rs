//! The presentation's ink on the slide shown, as the tools of a show and of the viewer's normal
//! view hold it between frames (viewer.md 「잉크 편집」): its strokes placed on the slide
//! ([`slide_inks`]), the strokes copied, and what an eraser's drag passed over. A change of
//! them is one [`InkStep`], the parts it changed before and after it, which the app writes as
//! one edit: the viewer through its own history of ink, the editor through its command table.
//!
//! A step is asked of the session and shown by a later build, and another may be made
//! meanwhile. The strokes stand as a step leaves them until the build that holds it is shown,
//! so the next step is worked out from its result and takes nothing of it back; and a build of
//! the app's own steps lets go of no stroke picked or touched, as one made from outside does.
//!
//! Live editing: a slide's strokes are read when a tool asks for them, once for each build shown,
//! one slide's InkML within its budget; a step rewrites the parts it changed and builds that
//! slide alone. A build reads nothing here.
//!
//! Bounds: the placed strokes of one slide, the strokes of one copy, and one eraser's drag, its
//! path within [`ERASE_PATH_LIMIT`] points and each stroke it touched once.

use std::collections::VecDeque;
use std::mem;
use std::sync::Arc;

use egui::{Pos2, Rect};
use typecore_model::ink::InkTrace;
use typeslides_doc::InkEdit;
use typeslides_model::deck::Deck;
use typeslides_render::{PlacedInk, slide_inks};

use super::aids::{swept, touches};
use super::geometry::{EMU_PER_PX, px_points};
use crate::show::cx::Picked;

/// The most the part eraser's path may step between two points, in slide pixels.
const ERASE_STEP_PX: f32 = 3.0;

/// The most points one part eraser's drag keeps.
const ERASE_PATH_LIMIT: usize = 4096;

/// A content part as one side of a step: its file (none until the session names the file of a
/// part it adds) and its strokes, placed on the slide in EMU.
#[derive(Clone, Debug, PartialEq)]
pub struct PartState {
    pub asset: Option<String>,
    pub traces: Vec<InkTrace>,
}

/// One part's change in a step: the part before and after it.
#[derive(Clone, Debug, PartialEq)]
pub struct PartChange {
    pub before: Option<PartState>,
    pub after: Option<PartState>,
}

/// One change of a slide's ink: the parts it changed on the slide `slide`, before and after.
#[derive(Clone, Debug, PartialEq)]
pub struct InkStep {
    pub slide: usize,
    pub parts: Vec<PartChange>,
}

impl InkStep {
    /// The step that adds parts holding `parts` (each its traces) to the slide `slide`; `None`
    /// when none of them holds a stroke.
    #[must_use]
    pub fn adding(slide: usize, parts: Vec<Vec<InkTrace>>) -> Option<InkStep> {
        let parts: Vec<PartChange> = added(parts).collect();
        (!parts.is_empty()).then_some(InkStep { slide, parts })
    }

    /// The edits that turn the parts from the side before the step into the side after it
    /// (`undo` reads them backward), in order; a part holding no stroke on either side gives
    /// none.
    #[must_use]
    pub fn edits(&self, undo: bool) -> Vec<InkEdit> {
        self.parts
            .iter()
            .filter_map(|c| match undo {
                false => edit(c.before.as_ref(), c.after.as_ref()),
                true => edit(c.after.as_ref(), c.before.as_ref()),
            })
            .collect()
    }

    /// The points the step holds: those of its parts before and after it.
    #[must_use]
    pub fn points(&self) -> usize {
        let part = |s: &Option<PartState>| {
            s.as_ref()
                .map_or(0, |s| s.traces.iter().map(|t| t.points.len()).sum())
        };
        self.parts
            .iter()
            .map(|c| part(&c.before) + part(&c.after))
            .sum()
    }
}

/// The changes that add parts holding `parts`, those with no stroke left out.
fn added(parts: Vec<Vec<InkTrace>>) -> impl Iterator<Item = PartChange> {
    parts
        .into_iter()
        .filter(|traces| !traces.is_empty())
        .map(|traces| PartChange {
            before: None,
            after: Some(PartState {
                asset: None,
                traces,
            }),
        })
}

/// The edit that turns a part from `from` into `to`; `None` when neither holds a stroke.
fn edit(from: Option<&PartState>, to: Option<&PartState>) -> Option<InkEdit> {
    let traces = to.map(|t| &t.traces).filter(|t| !t.is_empty()).cloned();
    match (from.and_then(|f| f.asset.clone()), traces) {
        (Some(asset), Some(traces)) => Some(InkEdit::Replace { asset, traces }),
        (Some(asset), None) => Some(InkEdit::Remove { asset }),
        (None, Some(traces)) => Some(InkEdit::Add { traces }),
        (None, None) => None,
    }
}

/// How far the tip of `trace` reaches from its line, in slide pixels.
fn half_width(trace: &InkTrace) -> f32 {
    (trace.brush.width.max(trace.brush.height) / EMU_PER_PX / 2.0) as f32
}

/// The placed parts of one slide of one build.
#[derive(Clone, Debug)]
struct Placed {
    deck: Arc<Deck>,
    slide: usize,
    parts: Vec<PlacedInk>,
    /// Whether they stand as a step leaves them that the build does not hold yet.
    ahead: bool,
}

/// The presentation's ink as an app's tools hold it between frames.
#[derive(Clone, Debug, Default)]
pub struct SavedStrokes {
    placed: Option<Placed>,
    /// The strokes copied, in EMU on their slide, the highlighter's and the pen's alike.
    pub clipboard: Vec<InkTrace>,
    /// The slide the strokes were copied from.
    pub clip_slide: Option<usize>,
    /// Where a part or segment eraser's drag passed over the presentation's ink, in slide
    /// pixels, at most [`ERASE_PATH_LIMIT`] points.
    erase_path: Vec<Pos2>,
    /// The presentation's strokes an eraser's drag touched, by their part's file and place, each
    /// once: taken out in one step when the drag ends.
    erase_picks: Vec<(String, usize)>,
    /// The slides of the steps asked of the session and not answered, the first asked first.
    asked: VecDeque<usize>,
    /// The slides of the steps kept whose build is still to come.
    coming: Vec<usize>,
}

impl SavedStrokes {
    /// The parts of the slide at `slide` of `deck`, placed; read again for another build or
    /// slide, except while they stand as a step leaves them that is on its way.
    pub fn parts(&mut self, deck: &Arc<Deck>, slide: usize) -> &[PlacedInk] {
        let stands = self.placed.as_ref().is_some_and(|p| {
            p.slide == slide
                && (Arc::ptr_eq(&p.deck, deck)
                    || (p.ahead && (self.asked.contains(&slide) || self.coming.contains(&slide))))
        });
        if !stands {
            self.placed = Some(Placed {
                deck: deck.clone(),
                slide,
                parts: slide_inks(deck, slide),
                ahead: false,
            });
        }
        self.placed.as_ref().map_or(&[], |p| p.parts.as_slice())
    }

    /// How many strokes the slide whose parts were read last holds.
    #[must_use]
    pub fn strokes(&self) -> usize {
        self.placed
            .as_ref()
            .map_or(0, |p| p.parts.iter().map(|part| part.traces.len()).sum())
    }

    /// Whether the slide whose parts were read last holds a stroke.
    #[must_use]
    pub fn holds_ink(&self) -> bool {
        self.strokes() > 0
    }

    /// Whether strokes were copied to paste.
    #[must_use]
    pub fn has_clip(&self) -> bool {
        !self.clipboard.is_empty()
    }

    /// The presentation's stroke of the slide at `slide` within `reach` slide pixels of `at`
    /// (slide pixels), the last drawn first.
    pub fn stroke_at(
        &mut self,
        deck: &Arc<Deck>,
        slide: usize,
        at: Pos2,
        reach: f32,
    ) -> Option<Picked> {
        self.parts(deck, slide).iter().rev().find_map(|part| {
            let trace = part
                .traces
                .iter()
                .rposition(|trace| touches(&px_points(trace), at, reach + half_width(trace)))?;
            Some(Picked::Deck {
                slide,
                asset: part.asset.clone(),
                trace,
            })
        })
    }

    /// The strokes of the presentation among `picked`, each with its part and place in it.
    #[must_use]
    pub fn picked(picked: &[Picked]) -> Vec<(usize, String, usize)> {
        picked
            .iter()
            .filter_map(|p| match p {
                Picked::Deck {
                    slide,
                    asset,
                    trace,
                } => Some((*slide, asset.clone(), *trace)),
                Picked::Show { .. } => None,
            })
            .collect()
    }

    /// The strokes of the presentation among `picked`, as they stand on the slide of the first
    /// of them.
    pub fn picked_traces(&mut self, deck: &Arc<Deck>, picked: &[Picked]) -> Vec<InkTrace> {
        let picks = Self::picked(picked);
        let Some(slide) = picks.first().map(|p| p.0) else {
            return Vec::new();
        };
        let parts = self.parts(deck, slide);
        picks
            .iter()
            .filter_map(|(_, asset, trace)| {
                let part = parts.iter().find(|p| &p.asset == asset)?;
                part.traces.get(*trace).cloned()
            })
            .collect()
    }

    /// The box around the strokes of the presentation among `picked`, in slide pixels.
    pub fn picked_box(&mut self, deck: &Arc<Deck>, picked: &[Picked]) -> Option<Rect> {
        self.picked_traces(deck, picked)
            .iter()
            .map(|trace| Rect::from_points(&px_points(trace)).expand(half_width(trace)))
            .reduce(|a, b| a.union(b))
    }

    /// Drops from `picked` the presentation's strokes that are not on the slide `shown` of `deck`.
    pub fn keep_picks(&mut self, picked: &mut Vec<Picked>, deck: &Arc<Deck>, shown: usize) {
        picked.retain(|p| match p {
            Picked::Deck {
                slide,
                asset,
                trace,
            } => {
                *slide == shown
                    && self
                        .parts(deck, *slide)
                        .iter()
                        .any(|part| &part.asset == asset && *trace < part.traces.len())
            }
            Picked::Show { .. } => true,
        });
    }

    /// One step changing several parts of the slide `slide` of `deck`: `change` gets every part
    /// (its file and its traces) to change and answers the parts to add, each its traces. A part
    /// left with no trace is taken out. `None` when nothing changed.
    ///
    /// The slide's strokes stand as the step leaves them from now on: the app asks its session
    /// for the step ([`SavedStrokes::asked`]), says how it was answered
    /// ([`SavedStrokes::answered`]) and tells of each build it shows
    /// ([`SavedStrokes::rebuilt`]).
    pub fn change(
        &mut self,
        deck: &Arc<Deck>,
        slide: usize,
        change: impl FnOnce(&mut [(String, Vec<InkTrace>)]) -> Vec<Vec<InkTrace>>,
    ) -> Option<InkStep> {
        let before: Vec<(String, Vec<InkTrace>)> = self
            .parts(deck, slide)
            .iter()
            .map(|p| (p.asset.clone(), p.traces.clone()))
            .collect();
        let mut after = before.clone();
        let new = change(&mut after);
        let parts: Vec<PartChange> = before
            .into_iter()
            .zip(after)
            .filter(|((_, was), (_, now))| was != now)
            .map(|((asset, was), (_, now))| PartChange {
                before: Some(PartState {
                    asset: Some(asset.clone()),
                    traces: was,
                }),
                after: (!now.is_empty()).then_some(PartState {
                    asset: Some(asset),
                    traces: now,
                }),
            })
            .chain(added(new))
            .collect();
        if parts.is_empty() {
            return None;
        }
        let step = InkStep { slide, parts };
        self.stand(deck, &step, false);
        Some(step)
    }

    /// Lets the strokes of the slide of `step` in `deck` stand as the step leaves them, read
    /// forward or backward (`undo`), while it is on its way: [`SavedStrokes::change`] does it for
    /// the step it makes. A part the step adds has no file before the session names it, so
    /// its strokes are not among them before its build is shown.
    pub fn stand(&mut self, deck: &Arc<Deck>, step: &InkStep, undo: bool) {
        self.parts(deck, step.slide);
        let Some(placed) = &mut self.placed else {
            return;
        };
        for change in &step.parts {
            let (from, to) = match undo {
                false => (&change.before, &change.after),
                true => (&change.after, &change.before),
            };
            let Some(asset) = from.as_ref().and_then(|from| from.asset.as_ref()) else {
                continue;
            };
            if let Some(part) = placed.parts.iter_mut().find(|part| &part.asset == asset) {
                part.traces = to.as_ref().map_or_else(Vec::new, |to| to.traces.clone());
            }
        }
        placed.parts.retain(|part| !part.traces.is_empty());
        placed.ahead = true;
    }

    /// The app asks its session for a step on the slide `slide`, after those asked before it.
    pub fn asked(&mut self, slide: usize) {
        self.asked.push_back(slide);
    }

    /// The session answered the first of the steps asked: it was kept, or refused, and with it
    /// every step asked after it, which was worked out from its result. The strokes are read
    /// from the presentation again with the step's build, or at once after a refusal.
    pub fn answered(&mut self, kept: bool) {
        if kept {
            self.asked.pop_front();
        } else {
            self.placed = None;
            self.asked.clear();
        }
    }

    /// The build of a step kept on the slide `slide` is not shown yet: a session that works on
    /// its own thread sends it after the answer.
    pub fn build_to_come(&mut self, slide: usize) {
        self.coming.push(slide);
    }

    /// Forgets the strokes placed and the steps on their way: they are read from the
    /// presentation when a tool asks for them again.
    pub fn forget_placed(&mut self) {
        self.placed = None;
        self.asked.clear();
        self.coming.clear();
    }

    /// No tool reads the strokes for now: the show ended. What an eraser's drag passed over is
    /// let go of, and the strokes placed with the build they were read from, except while a step
    /// on its way stands in them.
    pub fn rest(&mut self) {
        self.erase_path = Vec::new();
        self.erase_picks = Vec::new();
        if self.asked.is_empty() && self.coming.is_empty() {
            self.placed = None;
        }
    }

    /// A build is shown that drew the slides `changed` tells of differently. The strokes of
    /// `picked` and those an eraser's drag touched on a slide changed from outside are let go
    /// of: their places may hold others now. A slide a step of the app's own changed keeps
    /// them. Answers the slides of those steps.
    pub fn rebuilt(
        &mut self,
        picked: &mut Vec<Picked>,
        changed: impl Fn(usize) -> bool,
    ) -> Vec<usize> {
        let own: Vec<usize> = self.asked.iter().chain(&self.coming).copied().collect();
        self.coming.retain(|slide| !changed(*slide));
        let outside = |slide: usize| changed(slide) && !own.contains(&slide);
        if self.placed.as_ref().is_some_and(|p| outside(p.slide)) {
            self.erase_picks.clear();
        }
        picked.retain(|p| !matches!(p, Picked::Deck { slide, .. } if outside(*slide)));
        own
    }

    /// The part or segment eraser's drag passed over `at` (slide pixels).
    pub fn erase_along(&mut self, at: Pos2) {
        let from = self.erase_path.last().copied();
        if from == Some(at) {
            return;
        }
        // A move between two events is swept, as the eraser's circle passes over what lies
        // between them.
        for p in swept(from.unwrap_or(at), at, ERASE_STEP_PX) {
            if self.erase_path.len() < ERASE_PATH_LIMIT {
                self.erase_path.push(p);
            }
        }
    }

    /// The path the part or segment eraser's drag passed over, which it leaves empty.
    pub fn take_erase_path(&mut self) -> Vec<Pos2> {
        mem::take(&mut self.erase_path)
    }

    /// Marks every stroke the presentation holds on the slide at `slide` that the eraser at `at`
    /// (slide pixels) touches, within `reach`, to be taken out when the drag ends.
    pub fn erase_pick(&mut self, deck: &Arc<Deck>, slide: usize, at: Pos2, reach: f32) {
        let touched: Vec<(String, usize)> = self
            .parts(deck, slide)
            .iter()
            .flat_map(|part| {
                part.traces
                    .iter()
                    .enumerate()
                    .filter(|(_, trace)| touches(&px_points(trace), at, reach + half_width(trace)))
                    .map(|(place, _)| (part.asset.clone(), place))
            })
            .collect();
        for pick in touched {
            if !self.erase_picks.contains(&pick) {
                self.erase_picks.push(pick);
            }
        }
    }

    /// The strokes the eraser's drag touched, which it leaves empty.
    pub fn take_erase_picks(&mut self) -> Vec<(String, usize)> {
        mem::take(&mut self.erase_picks)
    }
}

#[cfg(test)]
mod tests {
    use egui::pos2;
    use typecore_model::ink::{InkBrush, InkPoint};

    use super::*;

    fn trace(y: f64) -> InkTrace {
        InkTrace {
            brush: InkBrush::default(),
            points: vec![
                InkPoint {
                    x: 0.0,
                    y,
                    pressure: None,
                },
                InkPoint {
                    x: 952_500.0,
                    y,
                    pressure: None,
                },
            ],
            at: None,
        }
    }

    fn picked_on(slide: usize, trace: usize) -> Picked {
        Picked::Deck {
            slide,
            asset: format!("ink/ink{slide}.xml"),
            trace,
        }
    }

    /// The strokes of the slide 0 of `deck`, placed: one part of the strokes at `heights`.
    fn placed(deck: &Arc<Deck>, heights: &[f64]) -> SavedStrokes {
        SavedStrokes {
            placed: Some(Placed {
                deck: deck.clone(),
                slide: 0,
                parts: vec![PlacedInk {
                    asset: "ink/ink0.xml".into(),
                    index: 0,
                    traces: heights.iter().map(|y| trace(*y)).collect(),
                }],
                ahead: false,
            }),
            ..SavedStrokes::default()
        }
    }

    /// The step that takes the first stroke of the slide 0 of `deck` out.
    fn take_first(saved: &mut SavedStrokes, deck: &Arc<Deck>) -> InkStep {
        saved
            .change(deck, 0, |parts| {
                parts[0].1.remove(0);
                Vec::new()
            })
            .expect("a stroke goes")
    }

    #[test]
    fn a_quick_move_of_the_part_eraser_leaves_no_gap_in_its_path() {
        let mut ink = SavedStrokes::default();
        ink.erase_along(pos2(0.0, 0.0));
        ink.erase_along(pos2(300.0, 0.0));
        let path = ink.take_erase_path();
        assert_eq!(path.first(), Some(&pos2(0.0, 0.0)));
        assert_eq!(path.last(), Some(&pos2(300.0, 0.0)));
        assert!(
            path.windows(2)
                .all(|w| (w[1] - w[0]).length() <= ERASE_STEP_PX + 1e-3),
            "{path:?}"
        );
    }

    #[test]
    fn a_part_erasers_path_keeps_within_its_bound_k_times() {
        let mut ink = SavedStrokes::default();
        for round in 0..8 {
            // A drag that goes on far past the bound, read each time by the frame after it.
            for i in 0..(2 * ERASE_PATH_LIMIT) {
                ink.erase_along(pos2(i as f32 * 0.5, round as f32));
                assert!(ink.erase_path.len() <= ERASE_PATH_LIMIT);
            }
            assert_eq!(ink.take_erase_path().len(), ERASE_PATH_LIMIT);
            assert!(ink.erase_path.is_empty());
        }
    }

    #[test]
    fn a_step_turns_its_parts_into_edits_both_ways() {
        let state = |asset: Option<&str>, y: f64| PartState {
            asset: asset.map(str::to_owned),
            traces: vec![trace(y)],
        };
        let step = InkStep {
            slide: 0,
            parts: vec![
                PartChange {
                    before: Some(state(Some("ink/ink1.xml"), 0.0)),
                    after: Some(state(Some("ink/ink1.xml"), 1.0)),
                },
                PartChange {
                    before: Some(state(Some("ink/ink2.xml"), 2.0)),
                    after: None,
                },
                PartChange {
                    before: None,
                    after: Some(state(None, 3.0)),
                },
            ],
        };
        assert_eq!(
            step.edits(false),
            [
                InkEdit::Replace {
                    asset: "ink/ink1.xml".into(),
                    traces: vec![trace(1.0)],
                },
                InkEdit::Remove {
                    asset: "ink/ink2.xml".into(),
                },
                InkEdit::Add {
                    traces: vec![trace(3.0)],
                },
            ]
        );
        assert_eq!(
            step.edits(true)[0],
            InkEdit::Replace {
                asset: "ink/ink1.xml".into(),
                traces: vec![trace(0.0)],
            }
        );
        assert_eq!(step.points(), 8);
        assert_eq!(InkStep::adding(0, vec![Vec::new()]), None);
    }

    /// A step made before the build of the one before it is shown is worked out from that one's
    /// result: the strokes the first took out stay out.
    #[test]
    fn a_step_made_before_the_last_one_is_shown_keeps_what_that_one_did() {
        let deck = Arc::new(Deck::default());
        let mut saved = placed(&deck, &[0.0, 95_250.0, 190_500.0]);
        assert_eq!(
            take_first(&mut saved, &deck).edits(false),
            [InkEdit::Replace {
                asset: "ink/ink0.xml".into(),
                traces: vec![trace(95_250.0), trace(190_500.0)],
            }]
        );
        saved.asked(0);
        assert_eq!(
            take_first(&mut saved, &deck).edits(false),
            [InkEdit::Replace {
                asset: "ink/ink0.xml".into(),
                traces: vec![trace(190_500.0)],
            }]
        );
        saved.asked(0);
        // The build of the first step is shown with its answer: the slide still stands as the
        // second leaves it.
        let first = Arc::new(Deck::default());
        saved.rebuilt(&mut Vec::new(), |slide| slide == 0);
        saved.answered(true);
        assert_eq!(saved.parts(&first, 0)[0].traces, [trace(190_500.0)]);
        // With the second one's the strokes are the presentation's again: this deck has none.
        let second = Arc::new(Deck::default());
        saved.rebuilt(&mut Vec::new(), |slide| slide == 0);
        saved.answered(true);
        assert!(saved.parts(&second, 0).is_empty());
    }

    /// A session on its own thread answers before it sends the build: the strokes stand as the
    /// step left them in between.
    #[test]
    fn strokes_stand_as_a_step_left_them_between_its_answer_and_its_build() {
        let deck = Arc::new(Deck::default());
        let mut saved = placed(&deck, &[0.0, 95_250.0]);
        take_first(&mut saved, &deck);
        saved.asked(0);
        saved.answered(true);
        saved.build_to_come(0);
        // A build of another slide is not the step's.
        let other = Arc::new(Deck::default());
        saved.rebuilt(&mut Vec::new(), |slide| slide == 3);
        assert_eq!(saved.parts(&other, 0)[0].traces, [trace(95_250.0)]);
        let built = Arc::new(Deck::default());
        assert_eq!(saved.rebuilt(&mut Vec::new(), |slide| slide == 0), [0]);
        assert!(saved.parts(&built, 0).is_empty());
    }

    /// A step taken back stands undone while it is on its way: the strokes it had changed are
    /// as they were, and a part it had added is gone.
    #[test]
    fn a_step_undone_stands_as_it_was_before_it() {
        let deck = Arc::new(Deck::default());
        let mut saved = placed(&deck, &[0.0, 95_250.0]);
        let step = take_first(&mut saved, &deck);
        assert_eq!(saved.strokes(), 1);
        saved.asked(0);
        saved.stand(&deck, &step, true);
        assert_eq!(
            saved.parts(&deck, 0)[0].traces,
            [trace(0.0), trace(95_250.0)]
        );
        let added = InkStep {
            slide: 0,
            parts: vec![PartChange {
                before: None,
                after: Some(PartState {
                    asset: Some("ink/ink0.xml".into()),
                    traces: vec![trace(0.0), trace(95_250.0)],
                }),
            }],
        };
        saved.stand(&deck, &added, true);
        assert!(!saved.holds_ink());
    }

    #[test]
    fn a_refused_step_reads_the_strokes_of_the_presentation_again() {
        let deck = Arc::new(Deck::default());
        let mut saved = placed(&deck, &[0.0, 95_250.0]);
        take_first(&mut saved, &deck);
        saved.asked(0);
        saved.answered(false);
        assert!(saved.placed.is_none());
        assert!(saved.parts(&deck, 0).is_empty(), "this deck holds no ink");
    }

    /// A slide rebuilt from outside lets go of the strokes picked on it and of those an eraser's
    /// drag touched; the slide the app's own step rebuilt, the other slides and a stroke of the
    /// show keep theirs.
    #[test]
    fn strokes_of_a_slide_rebuilt_from_outside_are_let_go() {
        let deck = Arc::new(Deck::default());
        let mut saved = placed(&deck, &[0.0, 95_250.0]);
        saved.erase_pick(&deck, 0, pos2(50.0, 5.0), 6.0);
        assert_eq!(
            saved.erase_picks.len(),
            2,
            "both strokes lie under the eraser"
        );
        saved.take_erase_picks();
        saved.erase_pick(&deck, 0, pos2(50.0, 10.0), 2.0);
        assert_eq!(saved.erase_picks, [("ink/ink0.xml".to_string(), 1)]);
        let mut picked = vec![
            picked_on(0, 0),
            picked_on(1, 0),
            Picked::Show {
                key: "s".into(),
                index: 0,
            },
        ];
        saved.asked(0);
        saved.rebuilt(&mut picked, |slide| slide <= 1);
        assert_eq!(
            SavedStrokes::picked(&picked),
            [(0, "ink/ink0.xml".to_string(), 0)]
        );
        assert_eq!(picked.len(), 2, "the show's stroke stays");
        assert_eq!(saved.erase_picks.len(), 1);
        saved.answered(true);
        saved.rebuilt(&mut picked, |_| true);
        assert_eq!(picked.len(), 1, "every slide rebuilt from outside");
        assert!(saved.take_erase_picks().is_empty());
    }

    /// Asking, answering and rebuilding K times leaves nothing on its way, whichever of the
    /// answer and the build comes first.
    #[test]
    fn steps_answered_and_shown_k_times_leave_nothing_on_their_way() {
        let mut saved = SavedStrokes::default();
        for round in 0..300 {
            let slide = round % 3;
            saved.asked(slide);
            if round % 2 == 0 {
                saved.rebuilt(&mut Vec::new(), |changed| changed == slide);
                saved.answered(true);
            } else {
                saved.answered(true);
                saved.build_to_come(slide);
                saved.rebuilt(&mut Vec::new(), |changed| changed == slide);
            }
            assert!(saved.asked.is_empty() && saved.coming.is_empty());
        }
    }
    #[test]
    fn a_show_that_ended_keeps_no_stroke_but_those_a_step_on_its_way_stands_in() {
        let deck = Arc::new(Deck::default());
        let mut saved = placed(&deck, &[0.0, 1.0]);
        saved.erase_along(pos2(0.0, 0.0));
        saved.erase_picks.push(("ink/ink0.xml".into(), 0));
        saved.rest();
        assert!(saved.placed.is_none() && saved.erase_path.is_empty());
        assert!(saved.erase_picks.is_empty());

        let mut saved = placed(&deck, &[0.0, 1.0]);
        take_first(&mut saved, &deck);
        saved.asked(0);
        saved.rest();
        assert_eq!(saved.strokes(), 1, "the step's build is not shown yet");
        saved.answered(true);
        saved.rest();
        assert!(saved.placed.is_none());
    }
}
