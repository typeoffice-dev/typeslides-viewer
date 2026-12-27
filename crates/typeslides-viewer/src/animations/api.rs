//! The animation display as a host calls it (embedding.md 「애니메이션 표시」): the tags on or
//! off, the effect rows of a slide, the effect selected and the play of the slide's timeline.
//! Every call goes through what the viewer's own pane runs, so the two read and act alike.
//!
//! Cost: a call reads one slide's timing tree (and, for the rows' playable flags, its timeline);
//! nothing grows with the deck and nothing is kept between calls.

use typeslides_model::effects::Trigger;
use typeslides_panels::effect_codes;
use typeslides_panels::widgets::TagMark;
use typeslides_playback::SlideTimeline;

use crate::frameless::{EffectInfo, EffectsError};
use crate::{View, Viewer};

impl Viewer {
    /// Turns the order tags on the slide shown on or off (the `animations` command toggles).
    pub fn set_animation_tags(&mut self, on: bool) {
        self.slides.animations.open = on;
    }

    /// The effects of slide `index`, in order, as the animation pane lists them.
    ///
    /// # Errors
    ///
    /// [`EffectsError`] when no presentation is built or it lacks the slide.
    pub fn effect_infos(&self, index: usize) -> Result<Vec<EffectInfo>, EffectsError> {
        let deck = self.deck().ok_or(EffectsError::NoDeck)?;
        if index >= deck.slides.len() {
            return Err(EffectsError::NoSlide(index));
        }
        let effects = self.effects_of(index);
        if effects.is_empty() {
            return Ok(Vec::new());
        }
        // The timeline kept for the slide shown is the one the pane reads; another slide's is
        // read for this call.
        let lowered = match (
            index == self.slides.deck_view.slide,
            &self.slides.animations.timeline,
        ) {
            (true, Some((key, tl))) if deck.slides.get(index).is_some_and(|s| s.key == *key) => {
                self.lowered_with(index, Some(tl))
            }
            _ => {
                let tl = SlideTimeline::read(deck, index).ok();
                self.lowered_with(index, tl.as_ref())
            }
        };
        let shown = index == self.slides.deck_view.slide;
        Ok(effects
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let (start, class) = effect_codes(&e.row);
                EffectInfo {
                    index: i,
                    shape: e.row.spid.clone(),
                    key: e.key.as_ref().map(|k| k.as_str().to_owned()),
                    name: e.name.clone(),
                    step: e.row.step,
                    tag: match e.mark() {
                        TagMark::Step(step) => Some(step),
                        TagMark::Trigger => None,
                    },
                    trigger: e.row.trigger.as_ref().map(|by| by.spid().to_owned()),
                    bookmark: match &e.row.trigger {
                        Some(Trigger::Bookmark { name, .. }) => Some(name.clone()),
                        Some(Trigger::Click(_)) | None => None,
                    },
                    start,
                    class,
                    playable: !lowered.contains(&e.row.spid),
                    selected: shown && e.key.as_ref().is_some_and(|k| self.shape_selected(k)),
                }
            })
            .collect())
    }

    /// The index, among the slide shown's effects, of the first effect whose shape is selected
    /// on the canvas, and that shape's id.
    #[must_use]
    pub fn selected_effect(&self) -> Option<(usize, String)> {
        if self.slides.deck_view.canvas.edit.selected.is_empty() {
            return None;
        }
        self.slide_effects()
            .into_iter()
            .enumerate()
            .find(|(_, e)| e.key.as_ref().is_some_and(|k| self.shape_selected(k)))
            .map(|(i, e)| (i, e.row.spid))
    }

    /// Selects the shape with id `shape` on the canvas (what a press on its row or tag does), or
    /// clears the selection for `None`. The selection is the canvas's, so it is the slide
    /// shown's.
    ///
    /// # Errors
    ///
    /// [`EffectsError`] when the normal view is not shown or the slide shown has no effect for
    /// the shape.
    pub fn select_effect(&mut self, shape: Option<&str>) -> Result<(), EffectsError> {
        if self.slides.view != View::Normal {
            return Err(EffectsError::NotNormal);
        }
        match shape {
            None => self.slides.deck_view.canvas.edit.selected.clear(),
            Some(shape) => {
                let key = self
                    .slide_effects()
                    .into_iter()
                    .find(|e| e.row.spid == shape)
                    .and_then(|e| e.key)
                    .ok_or_else(|| EffectsError::NoEffect(shape.to_owned()))?;
                self.select_shape(key);
            }
        }
        Ok(())
    }

    /// Plays the slide shown from its start, or from the click that starts effect `from`, in
    /// place of a play that runs (「모두 재생」, 「선택한 항목 재생」).
    ///
    /// # Errors
    ///
    /// [`EffectsError`] when the normal view is not shown, the slide has no animation or no
    /// effect `from`, or its timeline cannot be read.
    pub fn play_effects(&mut self, from: Option<usize>) -> Result<(), EffectsError> {
        if self.slides.view != View::Normal {
            return Err(EffectsError::NotNormal);
        }
        let effects = self.slide_effects();
        if effects.is_empty() {
            return Err(EffectsError::NoEffects);
        }
        let from = match from {
            None => None,
            Some(i) => Some(&effects.get(i).ok_or(EffectsError::BadIndex(i))?.row),
        };
        self.start_preview(from)
    }

    /// Stops the play of the slide's effects, if one runs.
    pub fn stop_effects(&mut self) {
        self.end_preview(crate::frameless::EffectsEnd::Api);
    }
}
