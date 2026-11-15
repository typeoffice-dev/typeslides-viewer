//! The ink a presentation holds, picked and changed in the normal view and the show (viewer.md
//! 「잉크 편집」), and the show's ink kept when it ends (「잉크 저장」).
//!
//! Every change of the presentation's ink is one edit of one content part, asked of the session
//! ([`slideglance_session::Session::set_slide_ink`]), which writes it where the presentation
//! lives and builds the one slide again. This module keeps what the window needs around that:
//! the parts of the slide shown with their strokes placed on it ([`slideglance_render::slide_inks`],
//! read once per build of the slide), the stroke picked, and the window's own undo and redo of
//! the edits it asked for, each step the part as it was before and after. A step that added a
//! part learns its file when the session answers; a step whose part changed from outside is
//! dropped.
//!
//! A stroke drawn in the normal view (viewer.md 「기본 보기에서 그리기」) is an edit of its own
//! kept apart until the session can take it: one write waits for the session at a time, the
//! strokes finished meanwhile are merged into the next write, which adds them to the part this
//! window made last for the slide and the kind of ink (or to a new part), and each stroke
//! stays a step of its own in the history.
//!
//! Bounds: the placed strokes of one slide, within one slide's ink budget; at most
//! [`HISTORY_LIMIT`] steps each way; the edits waiting for the session, one per keep or change;
//! the strokes drawn and not yet written, which the viewer keeps on screen meanwhile.

use std::collections::VecDeque;
use std::sync::Arc;

use egui::{Pos2, Rect};
use slideglance_doc::InkEdit;
use slideglance_model::deck::Deck;
use slideglance_model::ink::{InkBrush, InkEffect, InkPoint, InkRasterOp, InkTip, InkTrace};
use slideglance_render::{PlacedInk, slide_inks};

use crate::components::effect_color;
use slideglance_panels::show::ink::aids::{erased, swept, touches};
pub(crate) use slideglance_panels::show::ink::geometry::{EMU_PER_PX, PICK_REACH_PX, px_points};
use slideglance_panels::show::ink::segments::{Sheet, WORK_LIMIT, bounds_of};
use slideglance_panels::show::strokes::MAX_STROKES;
use slideglance_panels::show::strokes::{InkColor, Nib, Stroke, Width};
use slideglance_panels::show::{InkPicks, Picked, SavedInk};

/// The most steps the window undoes, and the most it redoes.
pub(crate) const HISTORY_LIMIT: usize = 100;

/// The most strokes one slide holds in the normal view: those placed on it, those the session
/// has not answered yet and those just drawn. A stroke past it is refused and the bar says so
/// ([`InkEditor::has_room`]); the show's slides hold the same number ([`MAX_STROKES`]).
pub const SLIDE_STROKES: usize = MAX_STROKES;

/// The most points the steps of one list (undo or redo) hold together, the parts a step changes
/// counted before and after it; past it the oldest steps go, the newest always stays. A step
/// holds its parts whole, so the steps' count alone would let a slide of long strokes hold a
/// hundred copies of it.
pub(crate) const HISTORY_POINTS: usize = 1 << 20;

/// The pen's width PowerPoint keeps, in EMU: 0.05292 cm (PowerPoint 16.114's kept show ink,
/// `testing/powerpoint-probes/ink-keep`).
pub(crate) const PEN_EMU: f64 = 0.05292 * 360_000.0;

/// The pressure PowerPoint 16.114 keeps a pen stroke drawn with a mouse at: 24575 of 32767,
/// which the pen's tip is drawn 1.375 times as wide by, the show's pen.
pub(crate) const MOUSE_PRESSURE: f64 = 24_575.0 / 32_767.0;

/// The pencil's nib PowerPoint 16.114's Draw tab keeps, in EMU: 0.05 cm wide and 0.3 cm high.
pub(crate) const PENCIL_EMU: (f64, f64) = (0.05 * 360_000.0, 0.3 * 360_000.0);

/// The colour an effect pen's strokes are kept in: its swatch's.
pub(crate) fn effect_rgb(effect: InkEffect) -> [u8; 3] {
    let c = effect_color(effect);
    [c.r(), c.g(), c.b()]
}

/// The highlighter's flat nib PowerPoint keeps, in EMU: 0.08819 cm wide and 0.35278 cm high
/// (2.5 by 10 points).
pub(crate) const HIGHLIGHTER_EMU: (f64, f64) = (0.08819 * 360_000.0, 0.35278 * 360_000.0);

/// The most the part eraser's path may step between two points, in slide pixels.
const ERASE_STEP_PX: f32 = 3.0;

/// How far strokes pasted onto the slide they were copied from move down and right: half a
/// centimetre, in EMU.
pub(crate) const PASTE_OFFSET_EMU: f64 = 180_000.0;

/// A content part as one side of a step: its file (none until the session names the file of a
/// part it adds) and its strokes, placed on the slide in EMU.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PartState {
    pub(crate) asset: Option<String>,
    pub(crate) traces: Vec<InkTrace>,
}

/// One part's change in a step: the part before and after it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PartChange {
    pub(crate) before: Option<PartState>,
    pub(crate) after: Option<PartState>,
}

/// One change the window made: the parts it changed on the slide `slide`, before and after.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Step {
    pub(crate) slide: usize,
    pub(crate) parts: Vec<PartChange>,
}

impl Step {
    /// The points the step holds: those of its parts before and after it.
    fn points(&self) -> usize {
        let part = |s: &Option<PartState>| {
            s.as_ref()
                .map_or(0, |s| s.traces.iter().map(|t| t.points.len()).sum())
        };
        self.parts
            .iter()
            .map(|c| part(&c.before) + part(&c.after))
            .sum()
    }

    /// The edits that turn the parts from their sides `from` into `to` (`undo` reads them
    /// backward), in order; parts holding no stroke on either side give none.
    fn edits(&self, undo: bool) -> Vec<InkEdit> {
        self.parts
            .iter()
            .filter_map(|c| match undo {
                false => Self::edit(&c.before, &c.after),
                true => Self::edit(&c.after, &c.before),
            })
            .collect()
    }

    /// The edit that turns the part from `from` into `to`; `None` when neither holds a stroke.
    fn edit(from: &Option<PartState>, to: &Option<PartState>) -> Option<InkEdit> {
        let to_traces = to.as_ref().filter(|t| !t.traces.is_empty());
        match (from.as_ref().and_then(|f| f.asset.clone()), to_traces) {
            (Some(asset), Some(t)) => Some(InkEdit::Replace {
                asset,
                traces: t.traces.clone(),
            }),
            (Some(asset), None) => Some(InkEdit::Remove { asset }),
            (None, Some(t)) => Some(InkEdit::Add {
                traces: t.traces.clone(),
            }),
            (None, None) => None,
        }
    }
}

/// What an edit waiting for the session's answer is for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Purpose {
    /// Strokes drawn in the normal view of the slide `key`, one step each in the order drawn,
    /// recorded once the session keeps the edit; `strokes` of them leave the screen's pending
    /// ink with the answer, kept or refused.
    Drawn {
        steps: Vec<Step>,
        key: String,
        strokes: usize,
        pen: bool,
    },
    /// A new step, recorded once the session keeps it.
    Step(Step),
    /// The last undone step, moved to the redo list once kept; the files the parts it brings
    /// back had, which the files they now have replace in the history.
    Undo(Step, Vec<String>),
    /// The last redone step, moved back to the undo list once kept; the files of the parts it
    /// adds again, as for [`Purpose::Undo`].
    Redo(Step, Vec<String>),
}

/// The edits of one step asked of the session together.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Asked {
    pub(crate) slide: usize,
    pub(crate) edits: Vec<InkEdit>,
    pub(crate) purpose: Purpose,
}

/// The placed parts of one slide of one build.
#[derive(Clone, Debug)]
struct Placed {
    deck: Arc<Deck>,
    slide: usize,
    parts: Vec<PlacedInk>,
}

/// The window's ink editing.
#[derive(Clone, Debug, Default)]
pub(crate) struct InkEditor {
    placed: Option<Placed>,
    /// The strokes picked, on one slide, and a drag moving, sizing or lassoing them.
    pub(crate) picks: InkPicks,
    /// The strokes copied, in EMU on their slide, the highlighter's and the pen's alike.
    pub(crate) clipboard: Vec<InkTrace>,
    /// The slide the strokes were copied from.
    pub(crate) clip_slide: Option<usize>,
    /// Whether a drag over the slide in the normal view takes away the part of a stroke it
    /// touches.
    pub(crate) erasing: bool,
    /// Whether that drag takes away the segment between crossings (the segment eraser) rather
    /// than the part under the eraser's circle.
    pub(crate) segment: bool,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// The edits not yet asked, and the one asked and not yet answered.
    queue: VecDeque<Asked>,
    pub(crate) waiting: Option<Asked>,
    /// Where a part eraser's drag passed over the presentation's ink, in slide pixels, at most
    /// [`ERASE_PATH_LIMIT`] points.
    erase_path: Vec<Pos2>,
    /// The presentation's strokes an eraser's drag touched, by their part's file and place, each
    /// once: taken out in one edit when the drag ends.
    erase_picks: Vec<(String, usize)>,
    /// The slide the session's last answer kept an edit on, whose build is this window's own.
    own: Option<usize>,
    /// The strokes drawn in the normal view and not yet asked, in the order drawn.
    drawn: VecDeque<Drawn>,
    /// The parts of the slides this window added to by drawing, newest last.
    drew: Vec<DrewPart>,
    /// The build the session's last kept edit made is not shown yet: the deck shown then, by
    /// address, which another build replaces.
    awaiting: Option<usize>,
    /// The slides' strokes drawn whose edits the session answered or this window dropped: the
    /// slide's key and how many, for the screen's pending ink to let go.
    released: Vec<(String, usize)>,
    /// Whether the session refused an edit of drawn strokes since this was last read.
    refused: bool,
}

/// One drawing gesture's strokes waiting for the session: of the slide at `slide` (its key
/// `key`), all of one kind of ink, `traces` in EMU on the slide.
#[derive(Clone, Debug)]
struct Drawn {
    slide: usize,
    key: String,
    pen: bool,
    traces: Vec<InkTrace>,
    strokes: usize,
}

/// A part this window drew into: the slide, whether it holds the pen's strokes or the
/// highlighter's, and its file.
#[derive(Clone, Debug, PartialEq, Eq)]
struct DrewPart {
    slide: usize,
    pen: bool,
    asset: String,
}

/// The most points one part eraser's drag keeps.
const ERASE_PATH_LIMIT: usize = 4096;

impl InkEditor {
    /// How many strokes the slide `slide` of `deck` holds: those placed on it, those drawn and
    /// not yet asked of the session, and those asked and not yet answered.
    pub(crate) fn strokes_on(&mut self, deck: &Arc<Deck>, slide: usize) -> usize {
        let placed: usize = self.parts(deck, slide).iter().map(|p| p.traces.len()).sum();
        let drawn: usize = self
            .drawn
            .iter()
            .filter(|d| d.slide == slide)
            .map(|d| d.traces.len())
            .sum();
        let asked: usize = self
            .queue
            .iter()
            .chain(self.waiting.iter())
            .filter(|a| a.slide == slide && matches!(a.purpose, Purpose::Drawn { .. }))
            .flat_map(|a| a.edits.iter())
            .map(|e| match e {
                InkEdit::Add { traces } => traces.len(),
                _ => 0,
            })
            .sum();
        placed + drawn + asked
    }

    /// Whether `more` strokes fit on the slide `slide` of `deck` within [`SLIDE_STROKES`].
    pub(crate) fn has_room(&mut self, deck: &Arc<Deck>, slide: usize, more: usize) -> bool {
        self.strokes_on(deck, slide).saturating_add(more) <= SLIDE_STROKES
    }

    /// How many strokes the slide whose parts were read last holds.
    pub(crate) fn placed_strokes(&self) -> usize {
        self.placed
            .as_ref()
            .map_or(0, |p| p.parts.iter().map(|part| part.traces.len()).sum())
    }

    /// Whether the slide whose parts were read last holds a stroke.
    pub(crate) fn holds_ink(&self) -> bool {
        self.placed
            .as_ref()
            .is_some_and(|p| p.parts.iter().any(|part| !part.traces.is_empty()))
    }

    /// The parts of the slide at `slide` of `deck`, placed; read again for another build or
    /// slide.
    pub(crate) fn parts(&mut self, deck: &Arc<Deck>, slide: usize) -> &[PlacedInk] {
        let fresh = self
            .placed
            .as_ref()
            .is_some_and(|p| p.slide == slide && Arc::ptr_eq(&p.deck, deck));
        if !fresh {
            self.placed = Some(Placed {
                deck: deck.clone(),
                slide,
                parts: slide_inks(deck, slide),
            });
        }
        self.placed.as_ref().map_or(&[], |p| p.parts.as_slice())
    }

    /// The presentation's stroke of the slide at `slide` within `reach` slide pixels of `at`
    /// (slide pixels), the last drawn first.
    pub(crate) fn deck_stroke_at(
        &mut self,
        deck: &Arc<Deck>,
        slide: usize,
        at: Pos2,
        reach: f32,
    ) -> Option<Picked> {
        let parts = self.parts(deck, slide);
        for part in parts.iter().rev() {
            for (i, trace) in part.traces.iter().enumerate().rev() {
                let points = px_points(trace);
                let half = (trace.brush.width.max(trace.brush.height) / EMU_PER_PX / 2.0) as f32;
                if touches(&points, at, reach + half) {
                    return Some(Picked::Deck {
                        slide,
                        asset: part.asset.clone(),
                        trace: i,
                    });
                }
            }
        }
        None
    }

    /// The box around the picked strokes of the presentation, in slide pixels.
    pub(crate) fn picked_box(&mut self, deck: &Arc<Deck>) -> Option<Rect> {
        let picked = self.picks.picked.clone();
        self.picked_box_of(deck, &picked)
    }

    /// The box around the strokes of the presentation among `picked`, in slide pixels.
    fn picked_box_of(&mut self, deck: &Arc<Deck>, picked: &[Picked]) -> Option<Rect> {
        let picks: Vec<(usize, String, usize)> = picked
            .iter()
            .filter_map(|p| match p {
                Picked::Deck {
                    slide,
                    asset,
                    trace,
                } => Some((*slide, asset.clone(), *trace)),
                Picked::Show { .. } => None,
            })
            .collect();
        let slide = picks.first()?.0;
        let parts = self.parts(deck, slide);
        picks
            .iter()
            .filter_map(|(_, asset, trace)| {
                let trace = parts
                    .iter()
                    .find(|p| &p.asset == asset)?
                    .traces
                    .get(*trace)?;
                let half = (trace.brush.width.max(trace.brush.height) / EMU_PER_PX / 2.0) as f32;
                Some(Rect::from_points(&px_points(trace)).expand(half))
            })
            .reduce(|a, b| a.union(b))
    }

    /// The picked strokes of the presentation, each with its part and place in it.
    pub(crate) fn picked_deck(&self) -> Vec<(usize, String, usize)> {
        Self::picked_deck_of(&self.picks.picked)
    }

    /// The strokes of the presentation among `picked`, each with its part and place in it.
    pub(crate) fn picked_deck_of(picked: &[Picked]) -> Vec<(usize, String, usize)> {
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

    /// Drops the picks whose slide or stroke is gone from `deck`.
    pub(crate) fn keep_pick(&mut self, deck: &Arc<Deck>, shown: usize) {
        let picked = std::mem::take(&mut self.picks.picked);
        let kept = picked
            .into_iter()
            .filter(|p| match p {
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
            })
            .collect();
        self.picks.picked = kept;
    }

    /// One step changing several parts of the slide `slide` of `deck`: `change` gets every part
    /// (its file and its traces) to change and answers the parts to add, each its traces. A part
    /// left with no trace is taken out. `false` when nothing changed.
    pub(crate) fn change_parts(
        &mut self,
        deck: &Arc<Deck>,
        slide: usize,
        change: impl FnOnce(&mut Vec<(String, Vec<InkTrace>)>) -> Vec<Vec<InkTrace>>,
    ) -> bool {
        let before: Vec<(String, Vec<InkTrace>)> = self
            .parts(deck, slide)
            .iter()
            .map(|p| (p.asset.clone(), p.traces.clone()))
            .collect();
        let mut after = before.clone();
        let added = change(&mut after);
        let mut parts: Vec<PartChange> = before
            .into_iter()
            .zip(after)
            .filter(|(b, a)| b.1 != a.1)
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
            .collect();
        parts.extend(
            added
                .into_iter()
                .filter(|t| !t.is_empty())
                .map(|traces| PartChange {
                    before: None,
                    after: Some(PartState {
                        asset: None,
                        traces,
                    }),
                }),
        );
        if parts.is_empty() {
            return false;
        }
        let step = Step { slide, parts };
        self.ask(step.clone(), Purpose::Step(step))
    }

    /// The step that adds parts holding `parts` (each its traces) to the slide `slide`, asked of
    /// the session.
    pub(crate) fn add_parts(&mut self, slide: usize, parts: Vec<Vec<InkTrace>>) -> bool {
        let parts: Vec<PartChange> = parts
            .into_iter()
            .filter(|t| !t.is_empty())
            .map(|traces| PartChange {
                before: None,
                after: Some(PartState {
                    asset: None,
                    traces,
                }),
            })
            .collect();
        if parts.is_empty() {
            return false;
        }
        let step = Step { slide, parts };
        self.ask(step.clone(), Purpose::Step(step))
    }

    /// The step that adds a part holding `traces` to the slide `slide`, asked of the session.
    #[cfg(test)]
    pub(crate) fn add(&mut self, slide: usize, traces: Vec<InkTrace>) -> bool {
        self.add_parts(slide, vec![traces])
    }

    fn ask(&mut self, step: Step, purpose: Purpose) -> bool {
        let edits = step.edits(matches!(purpose, Purpose::Undo(..)));
        if edits.is_empty() {
            return false;
        }
        self.queue.push_back(Asked {
            slide: step.slide,
            edits,
            purpose,
        });
        true
    }

    /// Strokes the window just drew on the slide at `slide` (its key `key`): `traces` of one
    /// kind of ink (`pen` for the pen's, else the highlighter's), from `strokes` strokes of the
    /// screen, which stay on screen until the edit is answered. The edit is asked once the
    /// session is free and the build of the last one is shown ([`InkEditor::resolve_drawn`]).
    pub(crate) fn draw(
        &mut self,
        slide: usize,
        key: &str,
        pen: bool,
        traces: Vec<InkTrace>,
        strokes: usize,
    ) {
        if traces.is_empty() {
            self.released.push((key.to_owned(), strokes));
            return;
        }
        self.drawn.push_back(Drawn {
            slide,
            key: key.to_owned(),
            pen,
            traces,
            strokes,
        });
    }

    /// Turns the strokes drawn into the next edit when the session is free and the deck shown
    /// holds the build of the last edit: the strokes of the first gesture and those after it
    /// on the same slide and kind of ink are added to the part the window drew into last (or
    /// to a new part) in one edit, each gesture a step of the history. A slide the deck no
    /// longer has takes its strokes with it.
    pub(crate) fn resolve_drawn(&mut self, deck: &Arc<Deck>) {
        let shown = Arc::as_ptr(deck) as usize;
        if self.awaiting == Some(shown) {
            return;
        }
        self.awaiting = None;
        if self.waiting.is_some() || !self.queue.is_empty() {
            return;
        }
        let Some(first) = self.drawn.pop_front() else {
            return;
        };
        // The slide is found by its key: a slide moved from outside since the strokes were
        // drawn is the same slide at another place.
        let Some(slide) = deck.slides.iter().position(|s| s.key == first.key) else {
            self.released.push((first.key, first.strokes));
            return;
        };
        let (key, pen) = (first.key.clone(), first.pen);
        let mut group = vec![first];
        while self
            .drawn
            .front()
            .is_some_and(|d| d.key == key && d.pen == pen)
        {
            group.extend(self.drawn.pop_front());
        }
        let parts: Vec<(String, Vec<InkTrace>)> = self
            .parts(deck, slide)
            .iter()
            .map(|p| (p.asset.clone(), p.traces.clone()))
            .collect();
        let own = self
            .drew
            .iter()
            .rev()
            .find(|d| d.slide == slide && d.pen == pen && parts.iter().any(|(a, _)| *a == d.asset))
            .map(|d| d.asset.clone());
        let mut traces: Vec<InkTrace> = own
            .as_ref()
            .and_then(|asset| parts.iter().find(|(a, _)| a == asset))
            .map(|(_, t)| t.clone())
            .unwrap_or_default();
        let mut steps = Vec::with_capacity(group.len());
        let mut strokes = 0;
        for gesture in &group {
            let was = traces.clone();
            traces.extend(gesture.traces.iter().cloned());
            strokes += gesture.strokes;
            steps.push(Step {
                slide,
                parts: vec![PartChange {
                    before: (own.is_some() || !was.is_empty()).then(|| PartState {
                        asset: own.clone(),
                        traces: was,
                    }),
                    after: Some(PartState {
                        asset: own.clone(),
                        traces: traces.clone(),
                    }),
                }],
            });
        }
        let edit = match own {
            Some(asset) => InkEdit::Replace { asset, traces },
            None => InkEdit::Add { traces },
        };
        self.queue.push_back(Asked {
            slide,
            edits: vec![edit],
            purpose: Purpose::Drawn {
                steps,
                key,
                strokes,
                pen,
            },
        });
    }

    /// Says that the deck shown, at the address `shown`, is the one the session's last kept
    /// edit made its build before: drawn strokes wait for another one.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn awaiting_build(&mut self, shown: Option<usize>) {
        self.awaiting = shown;
    }

    /// The strokes drawn that the session answered or the window dropped, by the key of their
    /// slide and how many each, and whether the session refused one: read once.
    pub(crate) fn take_released(&mut self) -> (Vec<(String, usize)>, bool) {
        (
            std::mem::take(&mut self.released),
            std::mem::take(&mut self.refused),
        )
    }

    /// Whether no edit waits to be asked or answered.
    pub(crate) fn idle(&self) -> bool {
        self.waiting.is_none() && self.queue.is_empty() && self.drawn.is_empty()
    }

    /// The part eraser's drag passed over `at` (slide pixels).
    pub(crate) fn erase_along(&mut self, at: Pos2) {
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

    /// Marks the presentation's stroke of the slide at `slide` that the eraser at `at` (slide
    /// pixels) touches, within `reach`, to be taken out when the drag ends. Says whether one was
    /// touched.
    pub(crate) fn erase_pick(
        &mut self,
        deck: &Arc<Deck>,
        slide: usize,
        at: Pos2,
        reach: f32,
    ) -> bool {
        let Some(Picked::Deck { asset, trace, .. }) = self.deck_stroke_at(deck, slide, at, reach)
        else {
            return false;
        };
        if !self
            .erase_picks
            .iter()
            .any(|(a, t)| *a == asset && *t == trace)
        {
            self.erase_picks.push((asset, trace));
        }
        true
    }

    /// The strokes the eraser's drag touched, which it leaves empty.
    pub(crate) fn take_erase_picks(&mut self) -> Vec<(String, usize)> {
        std::mem::take(&mut self.erase_picks)
    }

    /// The path the part eraser's drag passed over, which it leaves empty.
    pub(crate) fn take_erase_path(&mut self) -> Vec<Pos2> {
        std::mem::take(&mut self.erase_path)
    }

    /// The next edit to ask of the session, when none waits for its answer.
    pub(crate) fn next(&mut self) -> Option<Asked> {
        if self.waiting.is_some() {
            return None;
        }
        let asked = self.queue.pop_front()?;
        self.waiting = Some(asked.clone());
        Some(asked)
    }

    /// The session answered the edit that waited: kept, with the files it added, or refused.
    /// A kept step goes on the undo list (or, undone, on the redo list) and learns the file
    /// of a part it added; a refused one is dropped with the edits queued after it on the same
    /// slide.
    pub(crate) fn answered(&mut self, kept: Option<&[String]>) {
        let Some(asked) = self.waiting.take() else {
            return;
        };
        self.placed = None;
        self.own = kept.map(|_| asked.slide);
        let Some(added) = kept else {
            // Drawn strokes the session refused, and those waiting on the same slide, leave the
            // screen with the edit.
            if let Purpose::Drawn { key, strokes, .. } = &asked.purpose {
                self.released.push((key.clone(), *strokes));
                self.refused = true;
            }
            let slide = asked.slide;
            self.queue.retain(|q| q.slide != slide);
            let (gone, kept): (VecDeque<Drawn>, VecDeque<Drawn>) = std::mem::take(&mut self.drawn)
                .into_iter()
                .partition(|d| d.slide == slide);
            self.drawn = kept;
            self.released
                .extend(gone.into_iter().map(|d| (d.key, d.strokes)));
            return;
        };
        if let Purpose::Drawn { key, strokes, .. } = &asked.purpose {
            self.released.push((key.clone(), *strokes));
        }
        // The files the session added, in the order of the edits that added them, name the
        // parts the step adds on the side it reached.
        let name = |parts: &mut Vec<PartChange>, undo: bool| {
            let mut files = added.iter();
            for change in parts.iter_mut() {
                let (from, to) = match undo {
                    false => (&change.before, &mut change.after),
                    true => (&change.after, &mut change.before),
                };
                let adds = from.as_ref().and_then(|f| f.asset.as_ref()).is_none()
                    && to.as_ref().is_some_and(|t| !t.traces.is_empty());
                if adds && let (Some(t), Some(file)) = (to.as_mut(), files.next()) {
                    t.asset = Some(file.clone());
                }
            }
        };
        match asked.purpose {
            Purpose::Step(mut step) => {
                name(&mut step.parts, false);
                push_bounded(&mut self.undo, step);
                self.redo.clear();
            }
            Purpose::Drawn { mut steps, pen, .. } => {
                // The part the first stroke added is every later stroke's too.
                let file = added.first().cloned();
                if let Some(file) = &file
                    && let Some(first) = steps.first()
                    && first.parts.iter().any(|c| c.before.is_none())
                {
                    self.drew.push(DrewPart {
                        slide: asked.slide,
                        pen,
                        asset: file.clone(),
                    });
                }
                for step in &mut steps {
                    for change in &mut step.parts {
                        for side in [&mut change.before, &mut change.after]
                            .into_iter()
                            .flatten()
                        {
                            if side.asset.is_none() {
                                side.asset.clone_from(&file);
                            }
                        }
                    }
                }
                for step in steps {
                    push_bounded(&mut self.undo, step);
                }
                self.redo.clear();
            }
            Purpose::Undo(mut step, olds) => {
                name(&mut step.parts, true);
                self.renamed(&olds, added);
                push_bounded(&mut self.redo, step);
            }
            Purpose::Redo(mut step, olds) => {
                name(&mut step.parts, false);
                self.renamed(&olds, added);
                push_bounded(&mut self.undo, step);
            }
        }
    }

    /// The files `olds` of the parts a step brought back are now `added`, in order: the steps
    /// of the history that name the old files name the new ones, and so do the parts this
    /// window drew into.
    fn renamed(&mut self, olds: &[String], added: &[String]) {
        // All at once: a part may take the file another part had.
        let map: Vec<(&String, &String)> = olds
            .iter()
            .zip(added)
            .filter(|(old, new)| old != new)
            .collect();
        if map.is_empty() {
            return;
        }
        let renamed = |asset: &String| {
            map.iter()
                .find(|(old, _)| *old == asset)
                .map(|(_, new)| (*new).clone())
        };
        for step in self.undo.iter_mut().chain(self.redo.iter_mut()) {
            for change in &mut step.parts {
                for side in [&mut change.before, &mut change.after]
                    .into_iter()
                    .flatten()
                {
                    if let Some(new) = side.asset.as_ref().and_then(renamed) {
                        side.asset = Some(new);
                    }
                }
            }
        }
        for part in &mut self.drew {
            if let Some(new) = renamed(&part.asset) {
                part.asset = new;
            }
        }
    }

    /// Whether a step can be undone or redone now.
    pub(crate) fn can_undo(&self) -> bool {
        !self.undo.is_empty() && self.idle()
    }

    pub(crate) fn can_redo(&self) -> bool {
        !self.redo.is_empty() && self.idle()
    }

    /// Asks the session to undo the last step.
    pub(crate) fn undo(&mut self) -> bool {
        if !self.can_undo() {
            return false;
        }
        let Some(step) = self.undo.pop() else {
            return false;
        };
        self.picks.picked.clear();
        let mut step = step;
        let mut olds = Vec::new();
        for change in &mut step.parts {
            // A part taken out comes back as a part of its own.
            if change.after.is_none()
                && let Some(b) = change.before.as_mut()
            {
                olds.extend(b.asset.take());
            }
        }
        self.ask(step.clone(), Purpose::Undo(step, olds))
    }

    /// Asks the session to redo the last undone step.
    pub(crate) fn redo(&mut self) -> bool {
        if !self.can_redo() {
            return false;
        }
        let Some(step) = self.redo.pop() else {
            return false;
        };
        self.picks.picked.clear();
        let mut step = step;
        let mut olds = Vec::new();
        for change in &mut step.parts {
            if change.before.is_none()
                && let Some(a) = change.after.as_mut()
            {
                olds.extend(a.asset.take());
            }
        }
        self.ask(step.clone(), Purpose::Redo(step, olds))
    }

    /// The session took back the ink it had kept because the file could not be written: the
    /// steps name parts that are gone, so they are forgotten, and so are the edits queued on
    /// top of them and the strokes picked.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn lost(&mut self) {
        self.undo.clear();
        self.redo.clear();
        // The strokes drawn that were queued or not yet asked leave the screen with the rest, and
        // the parts the window drew into are gone.
        for asked in self.queue.drain(..) {
            if let Purpose::Drawn { key, strokes, .. } = asked.purpose {
                self.released.push((key, strokes));
            }
        }
        self.released
            .extend(self.drawn.drain(..).map(|d| (d.key, d.strokes)));
        self.refused = true;
        self.drew.clear();
        self.awaiting = None;
        self.picks.picked.clear();
        self.placed = None;
    }

    /// Forgets the steps and the picked strokes of the slides a build changed (`all` of them,
    /// or those at `changed`), except the one this window's own edit changed: their ink may
    /// have changed from outside, so a step's part as it was may no longer be there and a
    /// picked stroke's place may hold another.
    pub(crate) fn forget_changed(&mut self, all: bool, changed: &[usize]) {
        let own = self.own.take();
        let rebuilt = |slide: usize| Some(slide) != own && (all || changed.contains(&slide));
        // The places of the strokes an eraser touched mean another stroke once a slide is
        // rebuilt from outside.
        if all || changed.iter().any(|s| rebuilt(*s)) {
            self.erase_picks.clear();
        }
        let gone = |s: &Step| rebuilt(s.slide);
        self.picks
            .picked
            .retain(|p| !matches!(p, Picked::Deck { slide, .. } if rebuilt(*slide)));
        self.undo.retain(|s| !gone(s));
        self.redo.retain(|s| !gone(s));
        self.drew
            .retain(|d| Some(d.slide) == own || !(all || changed.contains(&d.slide)));
    }

    /// Forgets everything: another presentation is shown.
    pub(crate) fn reset(&mut self) {
        *self = InkEditor::default();
    }
}

fn push_bounded(list: &mut Vec<Step>, step: Step) {
    if list.len() >= HISTORY_LIMIT {
        list.remove(0);
    }
    list.push(step);
    let mut points: usize = list.iter().map(Step::points).sum();
    while points > HISTORY_POINTS && list.len() > 1 {
        points -= list.remove(0).points();
    }
}

/// A trace the part eraser works on: the trace, its points in slide pixels once an eraser came
/// near, and the box they lie in.
struct Worked {
    trace: InkTrace,
    px: Option<Vec<Pos2>>,
    bounds: Rect,
    half: f32,
}

impl Worked {
    fn new(trace: InkTrace, bounds: Rect) -> Worked {
        let half = (trace.brush.width.max(trace.brush.height) / EMU_PER_PX / 2.0) as f32;
        Worked {
            trace,
            px: None,
            bounds,
            half,
        }
    }
}

/// The trace through `points` (slide pixels) with the brush and time of `trace`.
fn trace_along(trace: &InkTrace, points: &[Pos2]) -> InkTrace {
    InkTrace {
        brush: trace.brush.clone(),
        at: trace.at,
        points: points
            .iter()
            .map(|p| InkPoint {
                x: f64::from(p.x) * EMU_PER_PX,
                y: f64::from(p.y) * EMU_PER_PX,
                pressure: None,
            })
            .collect(),
    }
}

/// `traces` with the part of each that an eraser passing the places `path` (slide pixels)
/// reaching `reach` takes, what is left of each a trace of its own; `None` when it touches none.
/// A trace is read only for the places its box lies within reach of, and the box is worked out
/// once, so a long path over many long strokes costs what the strokes near the path hold.
pub(crate) fn erase_traces(
    traces: &[InkTrace],
    path: &[Pos2],
    reach: f32,
) -> Option<Vec<InkTrace>> {
    let mut items: Vec<Worked> = traces
        .iter()
        .map(|t| Worked::new(t.clone(), bounds_of(&px_points(t))))
        .collect();
    let mut touched = false;
    for at in path {
        let mut next: Vec<Worked> = Vec::with_capacity(items.len());
        for mut item in items {
            if !item.bounds.expand(reach + item.half).contains(*at) {
                next.push(item);
                continue;
            }
            let px = item.px.take().unwrap_or_else(|| px_points(&item.trace));
            match erased(&px, *at, reach + item.half) {
                Some(pieces) => {
                    touched = true;
                    next.extend(pieces.into_iter().map(|piece| {
                        let bounds = bounds_of(&piece);
                        Worked::new(trace_along(&item.trace, &piece), bounds)
                    }));
                }
                None => {
                    item.px = Some(px);
                    next.push(item);
                }
            }
        }
        items = next;
    }
    touched.then(|| items.into_iter().map(|i| i.trace).collect())
}

/// Takes from every trace of `parts` (each a file and its traces, placed in EMU) the segment an
/// eraser passing the places `path` (slide pixels) reaching `reach` touches: the stretch between
/// the places the trace crosses the other traces of every part. The trace is replaced by what
/// lies either side, each a trace of its own with the trace's brush. Says whether any went.
pub(crate) fn erase_segments(
    parts: &mut [(String, Vec<InkTrace>)],
    path: &[Pos2],
    reach: f32,
) -> bool {
    let traces: Vec<&InkTrace> = parts.iter().flat_map(|(_, t)| t.iter()).collect();
    let mut sheet = Sheet::new(
        traces
            .iter()
            .map(|t| {
                let half = (t.brush.width.max(t.brush.height) / EMU_PER_PX / 2.0) as f32;
                (px_points(t), half)
            })
            .collect(),
        WORK_LIMIT,
    );
    let mut touched = false;
    for at in path {
        touched |= sheet.erase(*at, reach);
    }
    if !touched {
        return false;
    }
    let mut index = 0;
    for (_, traces) in parts.iter_mut() {
        let mut out = Vec::with_capacity(traces.len());
        for trace in traces.iter() {
            match sheet.left(index) {
                Some(runs) => out.extend(runs.into_iter().map(|run| trace_along(trace, run))),
                None => out.push(trace.clone()),
            }
            index += 1;
        }
        *traces = out;
    }
    true
}

/// The brush a show's stroke is kept with, as PowerPoint 16.114 keeps it (measured,
/// `testing/powerpoint-probes/ink-keep`): the pen's round tip in the stroke's colour; the
/// highlighter's upright flat nib in its colour (its own `#FFFF00` unless another was picked),
/// masking what is under it. Each is scaled by the width chosen.
pub(crate) fn brush_of(stroke: &Stroke, rgb: [u8; 3]) -> InkBrush {
    let factor = f64::from(stroke.width.factor());
    match stroke.nib {
        Nib::Pen => InkBrush {
            color: rgb,
            width: PEN_EMU * factor,
            height: PEN_EMU * factor,
            ..InkBrush::default()
        },
        // PowerPoint 16.114's Draw tab pencil: 0.05 by 0.3 cm (`testing/powerpoint-probes/ink-brushes`).
        Nib::Effect(InkEffect::Pencil) => InkBrush {
            color: rgb,
            width: PENCIL_EMU.0 * factor,
            height: PENCIL_EMU.1 * factor,
            effect: Some(InkEffect::Pencil),
            ..InkBrush::default()
        },
        // The effect pens draw in their own colour, as PowerPoint for Mac draws them.
        Nib::Effect(effect) => InkBrush {
            color: effect_rgb(effect),
            width: PEN_EMU * factor,
            height: PEN_EMU * factor,
            effect: Some(effect),
            ..InkBrush::default()
        },
        Nib::Highlighter => InkBrush {
            color: rgb,
            width: HIGHLIGHTER_EMU.0 * factor,
            height: HIGHLIGHTER_EMU.1 * factor,
            tip: InkTip::Rectangle,
            transparency: 0,
            raster_op: InkRasterOp::MaskPen,
            ignore_pressure: false,
            fit_to_curve: false,
            effect: None,
        },
    }
}

/// The show's `strokes` of one slide as the content parts to keep, each part's traces: the
/// highlighter's strokes in one part and the pen's in another after it, as PowerPoint 16.114
/// keeps them, points from slide heights to EMU of a slide `slide_height` EMU high, a pen's
/// at the mouse's pressure; `rgb` gives a stroke colour's value.
pub(crate) fn kept_parts(
    strokes: &[Stroke],
    slide_height: f64,
    rgb: impl Fn(InkColor) -> [u8; 3],
) -> Vec<Vec<InkTrace>> {
    let trace = |s: &Stroke| InkTrace {
        brush: brush_of(s, rgb(s.color)),
        at: s.at,
        points: s
            .points
            .iter()
            .enumerate()
            .map(|(i, p)| InkPoint {
                x: f64::from(p.x) * slide_height,
                y: f64::from(p.y) * slide_height,
                // A pen stroke keeps the pressure it was drawn with, or a mouse's.
                pressure: s
                    .nib
                    .pen_like()
                    .then(|| s.force.get(i).map_or(MOUSE_PRESSURE, |f| f64::from(*f))),
            })
            .collect(),
    };
    [false, true]
        .into_iter()
        .map(|pen| {
            strokes
                .iter()
                .filter(|s| s.nib.pen_like() == pen && !s.points.is_empty())
                .map(trace)
                .collect::<Vec<_>>()
        })
        .filter(|part| !part.is_empty())
        .collect()
}

/// A brush with the colour `rgb`, the pen's and the highlighter's alike.
pub(crate) fn recoloured(brush: &InkBrush, rgb: [u8; 3]) -> InkBrush {
    InkBrush {
        color: rgb,
        ..brush.clone()
    }
}

/// A brush of the width `width`: the pen or the highlighter PowerPoint keeps, scaled.
pub(crate) fn rewidthed(brush: &InkBrush, width: Width) -> InkBrush {
    let factor = f64::from(width.factor());
    match brush.raster_op {
        InkRasterOp::CopyPen => InkBrush {
            width: PEN_EMU * factor,
            height: PEN_EMU * factor,
            ..brush.clone()
        },
        InkRasterOp::MaskPen => InkBrush {
            width: HIGHLIGHTER_EMU.0 * factor,
            height: HIGHLIGHTER_EMU.1 * factor,
            ..brush.clone()
        },
    }
}

impl SavedInk for InkEditor {
    fn has_clip(&self) -> bool {
        !self.clipboard.is_empty()
    }

    fn holds_ink(&self) -> bool {
        InkEditor::holds_ink(self)
    }

    fn parts(&mut self, deck: &Arc<Deck>, slide: usize) -> &[PlacedInk] {
        InkEditor::parts(self, deck, slide)
    }

    fn stroke_at(
        &mut self,
        deck: &Arc<Deck>,
        slide: usize,
        at: Pos2,
        reach: f32,
    ) -> Option<Picked> {
        self.deck_stroke_at(deck, slide, at, reach)
    }

    fn picked_box(&mut self, deck: &Arc<Deck>, picked: &[Picked]) -> Option<Rect> {
        self.picked_box_of(deck, picked)
    }

    fn erase_pick(&mut self, deck: &Arc<Deck>, slide: usize, at: Pos2, reach: f32) {
        InkEditor::erase_pick(self, deck, slide, at, reach);
    }

    fn take_erase_picks(&mut self) -> Vec<(String, usize)> {
        InkEditor::take_erase_picks(self)
    }

    fn erase_along(&mut self, at: Pos2) {
        InkEditor::erase_along(self, at);
    }

    fn take_erase_path(&mut self) -> Vec<Pos2> {
        InkEditor::take_erase_path(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;
    use slideglance_panels::show::strokes::HIGHLIGHTER_YELLOW;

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

    #[test]
    fn a_quick_move_of_the_part_eraser_leaves_no_gap_in_its_path() {
        let mut ink = InkEditor::default();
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
    fn parts_that_swap_files_are_renamed_all_at_once() {
        let state = |asset: &str| PartState {
            asset: Some(asset.to_string()),
            traces: vec![trace(0.0)],
        };
        let mut e = InkEditor::default();
        e.undo.push(Step {
            slide: 0,
            parts: vec![
                PartChange {
                    before: Some(state("ink/ink1.xml")),
                    after: None,
                },
                PartChange {
                    before: Some(state("ink/ink2.xml")),
                    after: None,
                },
            ],
        });
        e.renamed(
            &["ink/ink1.xml".to_string(), "ink/ink2.xml".to_string()],
            &["ink/ink2.xml".to_string(), "ink/ink1.xml".to_string()],
        );
        let named: Vec<_> = e.undo[0]
            .parts
            .iter()
            .filter_map(|c| c.before.as_ref()?.asset.clone())
            .collect();
        assert_eq!(named, ["ink/ink2.xml", "ink/ink1.xml"]);
    }

    #[test]
    fn a_kept_step_learns_its_file_and_undoes_to_its_inverse() {
        let mut e = InkEditor::default();
        assert!(e.add(0, vec![trace(0.0)]));
        let asked = e.next().unwrap();
        assert!(matches!(asked.edits[..], [InkEdit::Add { .. }]));
        assert!(e.next().is_none(), "one edit waits at a time");
        e.answered(Some(&["ink/ink3.xml".to_string()]));
        assert!(e.can_undo() && !e.can_redo());
        assert!(e.undo());
        let undo = e.next().unwrap();
        assert_eq!(
            undo.edits,
            [InkEdit::Remove {
                asset: "ink/ink3.xml".into()
            }]
        );
        e.answered(Some(&[]));
        assert!(e.can_redo());
        assert!(e.redo());
        let redo = e.next().unwrap();
        assert!(
            matches!(redo.edits[..], [InkEdit::Add { .. }]),
            "a part taken out comes back as its own"
        );
        e.answered(Some(&["ink/ink4.xml".to_string()]));
        assert!(e.undo());
        assert_eq!(
            e.next().unwrap().edits,
            [InkEdit::Remove {
                asset: "ink/ink4.xml".into()
            }]
        );
    }

    #[test]
    fn a_part_erasers_path_keeps_within_its_bound_k_times() {
        let mut e = InkEditor::default();
        for round in 0..8 {
            // A drag that goes on far past the bound, read each time by the frame after it.
            for i in 0..(2 * ERASE_PATH_LIMIT) {
                e.erase_along(pos2(i as f32 * 0.5, round as f32));
                assert!(e.erase_path.len() <= ERASE_PATH_LIMIT);
            }
            assert_eq!(e.take_erase_path().len(), ERASE_PATH_LIMIT);
            assert!(e.erase_path.is_empty());
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn ink_the_session_took_back_leaves_no_step_and_no_queued_edit() {
        let mut e = InkEditor::default();
        for (y, file) in [(0.0, "ink/ink3.xml"), (1.0, "ink/ink4.xml")] {
            e.add(0, vec![trace(y)]);
            e.next().unwrap();
            e.answered(Some(&[file.to_string()]));
        }
        assert!(e.undo());
        e.next().unwrap();
        e.answered(Some(&[]));
        assert!(e.can_undo() && e.can_redo());
        // An edit asked on top of the ones the file could not take.
        e.add(0, vec![trace(2.0)]);
        e.lost();
        assert!(!e.can_undo() && !e.can_redo());
        assert!(e.next().is_none());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn ink_the_session_took_back_lets_the_strokes_waiting_to_be_asked_go() {
        let mut e = InkEditor::default();
        e.draw(0, "a", true, vec![trace(0.0)], 2);
        e.draw(0, "a", false, vec![trace(1.0)], 1);
        e.lost();
        let (released, refused) = e.take_released();
        assert!(refused, "the tool goes off");
        assert_eq!(released.iter().map(|(_, n)| n).sum::<usize>(), 3);
        assert!(e.idle(), "nothing is left to ask");
    }

    /// A part undone and brought back by a redo is a part with a new file when the session
    /// names it another: the part the window draws into and the steps that name the old file
    /// follow it.
    #[test]
    fn a_part_a_redo_brings_back_under_another_file_is_followed_by_the_window() {
        let mut e = InkEditor::default();
        e.drew.push(DrewPart {
            slide: 0,
            pen: true,
            asset: "ink/ink3.xml".into(),
        });
        e.undo.push(Step {
            slide: 0,
            parts: vec![PartChange {
                before: None,
                after: Some(PartState {
                    asset: Some("ink/ink3.xml".into()),
                    traces: vec![trace(0.0)],
                }),
            }],
        });
        assert!(e.undo());
        e.next().unwrap();
        e.answered(Some(&[]));
        assert!(e.redo());
        e.next().unwrap();
        e.answered(Some(&["ink/ink7.xml".to_string()]));
        assert_eq!(e.drew[0].asset, "ink/ink7.xml");
        assert!(e.undo());
        assert_eq!(
            e.next().unwrap().edits,
            [InkEdit::Remove {
                asset: "ink/ink7.xml".into()
            }]
        );
    }

    #[test]
    fn a_refused_edit_is_dropped_with_the_ones_queued_on_its_slide() {
        let mut e = InkEditor::default();
        e.add(0, vec![trace(0.0)]);
        e.add(0, vec![trace(1.0)]);
        e.add(1, vec![trace(2.0)]);
        e.next().unwrap();
        e.answered(None);
        assert!(!e.can_undo());
        assert_eq!(e.next().map(|a| a.slide), Some(1));
    }

    #[test]
    fn steps_of_long_strokes_are_held_within_the_points_bound_k_times() {
        // One part that grows by a stroke of 4096 points a step: every step holds the part
        // whole, before and after.
        let long = |y: f64| InkTrace {
            brush: InkBrush::default(),
            points: (0..4096)
                .map(|i| InkPoint {
                    x: f64::from(i),
                    y,
                    pressure: None,
                })
                .collect(),
            at: None,
        };
        let mut e = InkEditor::default();
        let mut part: Vec<InkTrace> = Vec::new();
        for n in 0..(3 * HISTORY_LIMIT) {
            let before = (!part.is_empty()).then(|| PartState {
                asset: Some("ink/ink1.xml".into()),
                traces: part.clone(),
            });
            part.push(long(n as f64));
            let step = Step {
                slide: 0,
                parts: vec![PartChange {
                    before,
                    after: Some(PartState {
                        asset: Some("ink/ink1.xml".into()),
                        traces: part.clone(),
                    }),
                }],
            };
            push_bounded(&mut e.undo, step);
            let points: usize = e.undo.iter().map(Step::points).sum();
            assert!(
                points <= HISTORY_POINTS || e.undo.len() == 1,
                "{points} points in {} steps",
                e.undo.len()
            );
            assert!(e.undo.len() <= HISTORY_LIMIT);
        }
        assert!(e.can_undo(), "the newest step stays");
        assert!(
            e.undo.len() < HISTORY_LIMIT,
            "the points dropped steps before their count did"
        );
    }

    #[test]
    fn the_history_keeps_its_bound() {
        let mut e = InkEditor::default();
        for i in 0..HISTORY_LIMIT + 5 {
            e.add(0, vec![trace(i as f64)]);
            e.next().unwrap();
            e.answered(Some(&[format!("ink/ink{i}.xml")]));
        }
        assert_eq!(e.undo.len(), HISTORY_LIMIT);
        // The window's own edit is no change from outside; the next build that changes the
        // slide is.
        e.forget_changed(false, &[0]);
        assert!(e.can_undo());
        e.forget_changed(false, &[1]);
        assert!(e.can_undo());
        e.forget_changed(false, &[0]);
        assert!(!e.can_undo());
    }

    fn picked_on(slide: usize, trace: usize) -> Picked {
        Picked::Deck {
            slide,
            asset: format!("ink/ink{slide}.xml"),
            trace,
        }
    }

    /// A slide rebuilt from outside lets go of the strokes picked on it; the slide this window's
    /// own edit rebuilt, the other slides and a stroke of the show keep their picks.
    #[test]
    fn picked_ink_of_a_slide_rebuilt_from_outside_is_let_go() {
        let mut e = InkEditor {
            picks: InkPicks {
                picked: vec![
                    picked_on(0, 0),
                    picked_on(1, 0),
                    Picked::Show {
                        key: "s".into(),
                        index: 0,
                    },
                ],
                ..InkPicks::default()
            },
            ..InkEditor::default()
        };
        e.forget_changed(false, &[1]);
        assert_eq!(e.picked_deck(), [(0, "ink/ink0.xml".to_string(), 0)]);
        assert_eq!(e.picks.picked.len(), 2, "the show's stroke stays");
        e.own = Some(0);
        e.forget_changed(false, &[0]);
        assert_eq!(
            e.picked_deck().len(),
            1,
            "the window's own edit keeps its pick"
        );
        e.forget_changed(true, &[]);
        assert!(e.picked_deck().is_empty(), "every slide rebuilt");
        assert_eq!(e.picks.picked.len(), 1, "the show's stroke stays");
    }

    /// Another presentation shown lets go of every step, every pick and every request.
    #[test]
    fn another_presentation_lets_go_of_the_history_and_the_picks() {
        let mut e = InkEditor::default();
        e.add(0, vec![trace(0.0)]);
        e.next().unwrap();
        e.answered(Some(&["ink/ink1.xml".to_string()]));
        e.picks.picked = vec![picked_on(0, 0)];
        assert!(e.can_undo());
        e.reset();
        assert!(!e.can_undo() && !e.can_redo());
        assert!(e.picks.picked.is_empty());
        assert!(e.idle(), "nothing is asked of the session");
    }

    /// Picking and letting go, and editing and forgetting, K times leave nothing behind.
    #[test]
    fn picking_and_forgetting_k_times_keeps_what_the_editor_holds_flat() {
        let mut e = InkEditor::default();
        for i in 0..3 * HISTORY_LIMIT {
            e.add(0, vec![trace(i as f64)]);
            e.next().unwrap();
            e.answered(Some(&[format!("ink/ink{i}.xml")]));
            e.picks.picked.push(picked_on(0, 0));
            assert!(e.undo.len() <= HISTORY_LIMIT);
            // The edit was this window's own; the next build of the slide is from outside.
            e.forget_changed(false, &[0]);
            e.forget_changed(false, &[0]);
            assert!(e.picks.picked.is_empty(), "the picks went with the rebuild");
            assert!(e.undo.is_empty(), "so did the steps of the slide");
        }
        assert!(e.drew.is_empty());
    }

    #[test]
    fn one_step_adds_several_parts_and_names_each_from_the_session_s_answer() {
        let mut e = InkEditor::default();
        assert!(e.add_parts(2, vec![vec![trace(0.0)], vec![], vec![trace(1.0)]]));
        let asked = e.next().unwrap();
        assert_eq!(asked.edits.len(), 2, "an empty part adds nothing");
        e.answered(Some(&[
            "ink/ink1.xml".to_string(),
            "ink/ink2.xml".to_string(),
        ]));
        assert!(e.undo());
        assert_eq!(
            e.next().unwrap().edits,
            [
                InkEdit::Remove {
                    asset: "ink/ink1.xml".into()
                },
                InkEdit::Remove {
                    asset: "ink/ink2.xml".into()
                }
            ]
        );
    }

    #[test]
    fn a_trace_from_a_crafted_file_erases_in_bounded_work() {
        // Points a hostile file may place: past f32's range once in pixels, and a reach far
        // smaller than the stroke.
        let mut far = trace(0.0);
        far.points[1].x = 1.0e300;
        far.points.push(InkPoint {
            x: -1.0e300,
            y: 1.0e300,
            pressure: None,
        });
        let out = erase_traces(&[far], &[pos2(0.0, 0.0)], 1.0e-9);
        let points: usize = out.iter().flatten().map(|t| t.points.len()).sum();
        assert!(points <= 8, "{points}");
        assert!(
            out.iter()
                .flatten()
                .flat_map(|t| &t.points)
                .all(|p| p.x.is_finite() && p.y.is_finite())
        );
    }

    #[test]
    fn an_eraser_leaves_what_it_does_not_cover_as_traces_of_their_own() {
        let traces = vec![trace(0.0)];
        let out = erase_traces(&traces, &[pos2(50.0, 0.0)], 2.0).unwrap();
        assert_eq!(out.len(), 2);
        assert!(erase_traces(&traces, &[pos2(50.0, 40.0)], 2.0).is_none());
    }

    #[test]
    fn a_show_s_strokes_are_kept_as_powerpoint_keeps_them() {
        let pen = Stroke {
            nib: Nib::Pen,
            color: InkColor::Menu(0),
            width: Width::Thick,
            points: vec![pos2(0.5, 0.25)],
            force: Vec::new(),
            at: Some(1_793_409_431_413.0),
        };
        let highlighter = Stroke {
            nib: Nib::Highlighter,
            color: HIGHLIGHTER_YELLOW,
            width: Width::Medium,
            points: vec![pos2(0.1, 0.1), pos2(0.4, 0.1)],
            at: Some(1_793_409_433_247.0),
            ..pen.clone()
        };
        let rgb = |c: InkColor| match c {
            InkColor::Rgb(r, g, b) => [r, g, b],
            InkColor::Menu(_) => [1, 2, 3],
        };
        let parts = kept_parts(&[pen, highlighter], 6_858_000.0, rgb);
        // The highlighter's part first, then the pen's.
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0][0].brush.raster_op, InkRasterOp::MaskPen);
        assert_eq!(parts[0][0].brush.color, [0xFF, 0xFF, 0x00]);
        assert_eq!(parts[0][0].points[0].pressure, None);
        // Each stroke is kept with the time it was started at.
        assert_eq!(parts[0][0].at, Some(1_793_409_433_247.0));
        let pen = &parts[1][0];
        assert_eq!(pen.at, Some(1_793_409_431_413.0));
        assert_eq!(pen.points[0].x, 3_429_000.0);
        assert_eq!(pen.points[0].y, 1_714_500.0);
        assert_eq!(pen.points[0].pressure, Some(MOUSE_PRESSURE));
        assert_eq!(pen.brush.color, [1, 2, 3]);
        assert!((pen.brush.width - 2.0 * PEN_EMU).abs() < 1e-6);
    }

    /// The highlighter is kept as PowerPoint keeps it: a rectangle tip of 0.08819 by 0.35278 cm
    /// in `#FFFF00` that masks what is under it, fitted to no curve, and the thin and thick
    /// widths are half and twice that size.
    #[test]
    fn the_highlighter_is_kept_at_its_measured_size_and_thin_and_thick_scale_it() {
        let stroke = |width: Width| Stroke {
            nib: Nib::Highlighter,
            color: HIGHLIGHTER_YELLOW,
            width,
            points: vec![pos2(0.1, 0.1), pos2(0.4, 0.1)],
            force: Vec::new(),
            at: None,
        };
        let rgb = [0xFF, 0xFF, 0x00];
        let medium = brush_of(&stroke(Width::Medium), rgb);
        assert!((medium.width - 0.08819 * 360_000.0).abs() < 1e-6);
        assert!((medium.height - 0.35278 * 360_000.0).abs() < 1e-6);
        assert_eq!(medium.color, rgb);
        assert_eq!(medium.tip, InkTip::Rectangle);
        assert_eq!(medium.raster_op, InkRasterOp::MaskPen);
        assert!(!medium.fit_to_curve && !medium.ignore_pressure);
        let thin = brush_of(&stroke(Width::Thin), rgb);
        let thick = brush_of(&stroke(Width::Thick), rgb);
        assert!((thin.width - 0.5 * medium.width).abs() < 1e-6);
        assert!((thin.height - 0.5 * medium.height).abs() < 1e-6);
        assert!((thick.width - 2.0 * medium.width).abs() < 1e-6);
        assert!((thick.height - 2.0 * medium.height).abs() < 1e-6);
        // A kept stroke given another width is scaled the same way.
        assert_eq!(rewidthed(&medium, Width::Thin).width, thin.width);
        assert_eq!(rewidthed(&medium, Width::Thick).height, thick.height);
    }
}
