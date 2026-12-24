//! An edit of ink done on the strokes it reaches (viewer.md 「잉크 편집」): the strokes picked,
//! the show's own and the presentation's alike, what an eraser's drag passed over, and the
//! strokes copied. The show's strokes change at once in the tools that hold them; the
//! presentation's change in one step ([`InkStep`]), which the app writes.
//!
//! Live editing: an edit reads and changes the strokes of the one slide it is on and leaves one
//! step, which the app writes as one source patch and one step of its history; the build after
//! it makes that slide again alone.

use std::sync::Arc;

use egui::Pos2;
use typecore_model::ink::InkTrace;
use typeslides_model::deck::Deck;
use typeslides_render::slide_size;

use super::geometry::slide_height_emu;
use super::held::{InkStep, SavedStrokes};
use super::kept::{kept_parts, rgb_of};
use super::saved;
use crate::show::answers::SavedInkEdit;
use crate::show::cx::{InkPicks, Picked};
use crate::show::platform::now_ms;
use crate::show::strokes::{InkColor, MAX_STROKES, ShowInk, Stroke, Width};

/// What the line a copy of ink puts on the platform's clipboard starts with: the platform
/// brings a paste only with text on its clipboard.
const CLIPBOARD_TEXT: &str = "TypeSlides ink";

/// What an edit of ink works on, borrowed from the app.
#[derive(Debug)]
pub struct InkHand<'a> {
    /// The deck of the build shown.
    pub deck: &'a Arc<Deck>,
    /// The slide shown, which a paste adds to.
    pub slide: usize,
    /// The strokes picked.
    pub picks: &'a mut InkPicks,
    /// The presentation's strokes.
    pub saved: &'a mut SavedStrokes,
    /// The tools of the show running, which hold the strokes drawn in it.
    pub show: Option<&'a mut ShowInk>,
    /// How many strokes drawn on the slide shown the presentation has yet to take, which a paste
    /// counts with those it holds.
    pub unwritten: usize,
}

/// What an edit of ink did, and what it leaves to the app.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InkDone {
    /// Whether it changed or copied a stroke.
    pub done: bool,
    /// The change of the presentation's ink, for the app to write as one edit.
    pub step: Option<InkStep>,
    /// The line naming the strokes copied, for the platform's clipboard.
    pub copied: Option<String>,
    /// Whether a paste added nothing because the slide would hold more strokes than it may
    /// ([`MAX_STROKES`]).
    pub full: bool,
}

impl From<Option<InkStep>> for InkDone {
    fn from(step: Option<InkStep>) -> InkDone {
        InkDone {
            done: step.is_some(),
            step,
            ..InkDone::default()
        }
    }
}

impl InkHand<'_> {
    /// Does an edit of saved ink a show answered ([`crate::show::ShowAnswer::SavedInk`]).
    pub fn edit(&mut self, edit: SavedInkEdit) -> InkDone {
        match edit {
            SavedInkEdit::EraseStrokes { slide, picks } => {
                self.change(slide, |parts| saved::erase_strokes(parts, &picks))
            }
            SavedInkEdit::ErasePart { slide, path, reach } => self.erase_part(slide, &path, reach),
            SavedInkEdit::EraseSegments { slide, path, reach } => {
                self.erase_segments(slide, &path, reach)
            }
            SavedInkEdit::Transform {
                slide_min,
                per,
                drag,
            } => self.transform(|px| {
                let at = drag.map(slide_min + px.to_vec2() * per);
                ((at - slide_min) / per).to_pos2()
            }),
            SavedInkEdit::Copy => self.copy(),
            SavedInkEdit::Paste => self.paste(),
            SavedInkEdit::Recolour(index) => self.recolour(index),
            SavedInkEdit::Rewidth(width) => self.rewidth(width),
        }
    }

    /// Takes away the part of the presentation's strokes of the slide `slide` that an eraser
    /// passed over along `path` (slide pixels) reaching `reach`, in one step whatever parts it
    /// touched.
    pub fn erase_part(&mut self, slide: usize, path: &[Pos2], reach: f32) -> InkDone {
        self.change(slide, |parts| saved::erase_part(parts, path, reach))
    }

    /// Takes away the segments of the presentation's strokes of the slide `slide` that a segment
    /// eraser passed over along `path` (slide pixels) reaching `reach`, in one step: the stretch
    /// of a stroke between the places it crosses other strokes of the slide (viewer.md 「잉크
    /// 편집」 세그먼트 지우개).
    pub fn erase_segments(&mut self, slide: usize, path: &[Pos2], reach: f32) -> InkDone {
        self.change(slide, |parts| {
            saved::erase_segments(parts, path, reach);
        })
    }

    /// Takes away every stroke the presentation holds on the slide shown, in one step.
    pub fn clear(&mut self) -> InkDone {
        self.change(self.slide, |parts| {
            for (_, traces) in parts {
                traces.clear();
            }
        })
    }

    /// Deletes the strokes picked, the presentation's in one step (a part goes with its last
    /// trace), and lets go of them.
    pub fn delete(&mut self) -> InkDone {
        let done = self.change_picked(
            |strokes, places| {
                for place in places.iter().rev() {
                    if *place < strokes.len() {
                        strokes.remove(*place);
                    }
                }
            },
            saved::delete,
        );
        self.picks.picked.clear();
        done
    }

    /// Gives the strokes picked the colour at `index` of the pen's colours, a highlighter's too.
    pub fn recolour(&mut self, index: usize) -> InkDone {
        self.change_picked(
            |strokes, places| {
                for place in places {
                    if let Some(stroke) = strokes.get_mut(*place) {
                        stroke.color = InkColor::Menu(index);
                    }
                }
            },
            |traces, places| saved::recolour(traces, places, index),
        )
    }

    /// Gives the strokes picked the width `width`.
    pub fn rewidth(&mut self, width: Width) -> InkDone {
        self.change_picked(
            |strokes, places| {
                for place in places {
                    if let Some(stroke) = strokes.get_mut(*place) {
                        stroke.width = width;
                    }
                }
            },
            |traces, places| saved::rewidth(traces, places, width),
        )
    }

    /// Moves and scales the strokes picked by `map`, a map of slide pixels (the show's strokes
    /// are in slide heights, which it takes through the slide's height in pixels); the pen's
    /// width stays.
    pub fn transform(&mut self, map: impl Fn(Pos2) -> Pos2) -> InkDone {
        let height = slide_size(self.deck).1 as f32;
        self.change_picked(
            |strokes, places| {
                for place in places {
                    if let Some(stroke) = strokes.get_mut(*place) {
                        for p in &mut stroke.points {
                            *p = (map(*p * height).to_vec2() / height).to_pos2();
                        }
                    }
                }
            },
            |traces, places| saved::transform(traces, places, &map),
        )
    }

    /// Copies the strokes picked, in EMU on their slide.
    pub fn copy(&mut self) -> InkDone {
        let mut copied = self.saved.picked_traces(self.deck, &self.picks.picked);
        let height = slide_height_emu(self.deck);
        if let Some(show) = &self.show {
            for picked in &self.picks.picked {
                if let Picked::Show { key, index } = picked
                    && let Some(stroke) = show.ink.strokes(key).get(*index)
                {
                    let parts = kept_parts(std::slice::from_ref(stroke), height, rgb_of);
                    copied.extend(parts.into_iter().flatten());
                }
            }
        }
        if copied.is_empty() {
            return InkDone::default();
        }
        let line = format!("{CLIPBOARD_TEXT}: {} strokes", copied.len());
        self.saved.clipboard = copied;
        self.saved.clip_slide = Some(self.slide);
        InkDone {
            done: true,
            copied: Some(line),
            ..InkDone::default()
        }
    }

    /// Pastes the strokes copied onto the slide shown as new parts, the highlighter's in one and
    /// the pen's in another, moved half a centimetre down and right on the slide they were
    /// copied from.
    pub fn paste(&mut self) -> InkDone {
        let on_slide: usize = self
            .saved
            .parts(self.deck, self.slide)
            .iter()
            .map(|part| part.traces.len())
            .sum();
        let after = on_slide + self.unwritten + self.saved.clipboard.len();
        if after > MAX_STROKES {
            return InkDone {
                full: true,
                ..InkDone::default()
            };
        }
        let same_slide = self.saved.clip_slide == Some(self.slide);
        let parts = saved::pasted(&self.saved.clipboard, same_slide, now_ms());
        InkStep::adding(self.slide, parts.into()).into()
    }

    /// Changes the presentation's strokes of the slide `slide` with `change`, which gets every
    /// part's file and traces.
    fn change(
        &mut self,
        slide: usize,
        change: impl FnOnce(&mut [(String, Vec<InkTrace>)]),
    ) -> InkDone {
        self.saved
            .change(self.deck, slide, |parts| {
                change(parts);
                Vec::new()
            })
            .into()
    }

    /// Changes the strokes picked: the show's of one slide with `show` (its strokes and the
    /// places picked, in order), the presentation's with `deck` once for each part (its traces
    /// and the places picked), all of the presentation's in one step.
    fn change_picked(
        &mut self,
        show: impl FnOnce(&mut Vec<Stroke>, &[usize]),
        deck: impl Fn(&mut Vec<InkTrace>, &[usize]),
    ) -> InkDone {
        let mut drawn: Vec<(&str, usize)> = self
            .picks
            .picked
            .iter()
            .filter_map(|p| match p {
                Picked::Show { key, index } => Some((key.as_str(), *index)),
                Picked::Deck { .. } => None,
            })
            .collect();
        drawn.sort_unstable();
        let mut changed = false;
        if let (Some((key, _)), Some(tools)) = (drawn.first(), self.show.as_deref_mut()) {
            let places: Vec<usize> = drawn
                .iter()
                .filter(|(k, _)| k == key)
                .map(|(_, place)| *place)
                .collect();
            tools.ink.change_all(key, |strokes| show(strokes, &places));
            changed = true;
        }
        let mut on_deck = SavedStrokes::picked(&self.picks.picked);
        on_deck.sort_unstable();
        let mut done = match on_deck.first().map(|(slide, _, _)| *slide) {
            Some(slide) => {
                let picks: Vec<(String, usize)> = on_deck
                    .into_iter()
                    .filter(|(s, _, _)| *s == slide)
                    .map(|(_, asset, place)| (asset, place))
                    .collect();
                self.change(slide, |parts| saved::change_picked(parts, &picks, deck))
            }
            None => InkDone::default(),
        };
        done.done |= changed;
        done
    }
}

#[cfg(test)]
mod tests {
    use egui::{pos2, vec2};
    use typecore_model::ink::{InkBrush, InkPoint};
    use typeslides_doc::InkEdit;

    use super::*;
    use crate::show::strokes::Nib;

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

    /// Does `f` with a hand on the slide 0 of an empty deck.
    fn with<T>(
        picks: &mut InkPicks,
        saved: &mut SavedStrokes,
        show: Option<&mut ShowInk>,
        unwritten: usize,
        f: impl FnOnce(&mut InkHand<'_>) -> T,
    ) -> T {
        f(&mut InkHand {
            deck: &Arc::new(Deck::default()),
            slide: 0,
            picks,
            saved,
            show,
            unwritten,
        })
    }

    #[test]
    fn a_paste_past_the_most_strokes_a_slide_holds_adds_none() {
        let mut picks = InkPicks::default();
        let mut saved = SavedStrokes::default();
        saved.clipboard = vec![trace(0.0), trace(95_250.0)];
        saved.clip_slide = Some(3);
        let mut paste =
            |unwritten: usize| with(&mut picks, &mut saved, None, unwritten, |hand| hand.paste());
        let full = paste(MAX_STROKES - 1);
        assert_eq!(
            full,
            InkDone {
                full: true,
                ..InkDone::default()
            }
        );
        let room = paste(MAX_STROKES - 2);
        let edits = room.step.expect("both strokes fit").edits(false);
        assert!(matches!(&edits[..], [InkEdit::Add { traces }] if traces.len() == 2));
        assert!(room.done && !room.full);
    }

    /// The show's strokes picked change in its tools at once and leave the presentation nothing to
    /// write; a copy of them is what a paste adds.
    #[test]
    fn picked_strokes_of_the_show_change_in_its_tools() {
        let mut show = ShowInk::default();
        for y in [0.25, 0.5] {
            let pen = (Nib::Pen, InkColor::Menu(0), Width::Medium);
            show.ink.start("one", pen, pos2(0.1, y), 0.0);
            show.ink.extend(pos2(0.4, y), 0.1, false);
            show.ink.end(0.2);
        }
        let before = show.ink.strokes("one").to_vec();
        let mut picks = InkPicks {
            picked: vec![Picked::Show {
                key: "one".into(),
                index: 1,
            }],
            ..InkPicks::default()
        };
        let mut saved = SavedStrokes::default();
        let done = with(&mut picks, &mut saved, Some(&mut show), 0, |hand| {
            hand.recolour(2)
        });
        assert_eq!(done.step, None);
        assert!(done.done);
        let after = show.ink.strokes("one").to_vec();
        assert_eq!(after[0], before[0]);
        assert_eq!(after[1].color, InkColor::Menu(2));
        let copied = with(&mut picks, &mut saved, Some(&mut show), 0, |hand| {
            hand.copy()
        });
        assert_eq!(copied.copied.as_deref(), Some("TypeSlides ink: 1 strokes"));
        assert_eq!(saved.clipboard.len(), 1);
        let gone = with(&mut picks, &mut saved, Some(&mut show), 0, |hand| {
            hand.delete()
        });
        assert!(gone.done && picks.picked.is_empty());
        assert_eq!(show.ink.strokes("one"), &before[..1]);
    }

    #[test]
    fn an_edit_of_nothing_leaves_nothing() {
        let mut picks = InkPicks::default();
        let mut saved = SavedStrokes::default();
        let edits: [fn(&mut InkHand<'_>) -> InkDone; 6] = [
            |hand| hand.delete(),
            |hand| hand.copy(),
            |hand| hand.paste(),
            |hand| hand.clear(),
            |hand| hand.transform(|p| p + vec2(1.0, 0.0)),
            |hand| {
                hand.edit(SavedInkEdit::EraseStrokes {
                    slide: 0,
                    picks: Vec::new(),
                })
            },
        ];
        for edit in edits {
            let done = with(&mut picks, &mut saved, None, 0, edit);
            assert_eq!(done, InkDone::default());
        }
    }
}
