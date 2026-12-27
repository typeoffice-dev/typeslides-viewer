//! The animation pane in edit mode: the controls that change a slide's effects. The viewer
//! changes nothing of the deck: a control states what it asks for as an [`EffectEdit`] the host
//! that edits the deck takes ([`Viewer::take_effect_edits`]) and applies as one step of its
//! history, and the host gives back the values the selected effect writes
//! ([`Viewer::set_effect_details`]) after each build.
//!
//! Cost: a frame reads the one slide's rows it already reads; an asked change is one small value
//! queued, and the build it causes is the session's one-slide fast path.

use typecore_l10n::ScreenText;
use typeslides_author::edit::{EffectEdit, EffectValue};
use typeslides_model::effects::EffectStart;
use typeslides_panels::widgets::{EffectDetail, EffectStarter, SIDES};
use typeslides_panels::{
    EffectTarget, SlideTriggers, effect_edit_names, effect_presets_named, effect_target,
    repeat_value, written_trigger,
};

use crate::components::EditPane;
use crate::components::PaneEdit;
use crate::{View, Viewer};

impl Viewer {
    /// Turns edit mode's controls of the animation pane on or off. They are off for a viewer
    /// that only views a deck.
    pub fn set_animation_editing(&mut self, on: bool) {
        self.slides.animations.editing = on;
    }

    /// Gives the pane the values the effects of the slide shown write, one for each row. A
    /// build drops them, so the host gives them again after it.
    pub fn set_effect_details(&mut self, details: Vec<EffectDetail>) {
        let Some(key) = self
            .deck()
            .and_then(|d| d.slides.get(self.slides.deck_view.slide))
            .map(|s| s.key.clone())
        else {
            return;
        };
        self.slides.animations.details = Some((key, details));
    }

    /// The changes the pane asked for since the last call, each with the slide it was asked
    /// on, in order.
    pub fn take_effect_edits(&mut self) -> Vec<(usize, EffectEdit)> {
        std::mem::take(&mut self.slides.animations.requests)
    }

    /// How an effect names the shape selected on the canvas ([`effect_target`]); none when
    /// no shape is selected or the shape cannot take one.
    fn selected_shape(&self) -> Option<EffectTarget> {
        let selected = self.slides.deck_view.canvas.edit.selected.first()?;
        effect_target(self.app.shown()?, self.slides.deck_view.slide, selected)
    }

    /// The edit controls of the pane for `selected`, the index of the selected row.
    pub(super) fn edit_pane(&self, selected: Option<usize>) -> Option<EditPane> {
        if !self.slides.animations.editing || self.slides.view != View::Normal {
            return None;
        }
        let presets: Vec<ScreenText> = effect_presets_named(self.app.l10n())
            .into_iter()
            .map(|(_, text)| text)
            .collect();
        let detail = selected.and_then(|i| {
            let (key, all) = self.slides.animations.details.as_ref()?;
            let slide = self.deck()?.slides.get(self.slides.deck_view.slide)?;
            let rows = self.slide_effects().len();
            (key == &slide.key && all.len() == rows)
                .then(|| all.get(i).cloned())
                .flatten()
        });
        let held = detail.as_ref().and_then(|d| d.repeat);
        let names = effect_edit_names(self.app.l10n(), held);
        let triggers = detail.as_ref().and_then(|d| {
            let offered = self.slide_triggers()?;
            let effects = self.slide_effects();
            let by = effects.get(d.index)?.row.trigger.clone();
            Some(offered.section(by.as_ref(), d.editable))
        });
        let directional = detail.as_ref().is_some_and(|d| d.side.is_some());
        Some(EditPane {
            names,
            presets,
            can_add: self.selected_shape().is_some(),
            detail,
            triggers,
            directional,
        })
    }

    /// What of the slide shown can start an effect.
    fn slide_triggers(&self) -> Option<SlideTriggers> {
        let shown = self.app.shown()?;
        let slide = self.slides.deck_view.slide;
        Some(SlideTriggers::of(shown, slide, self.app.l10n()))
    }

    /// The change that has `starter`, a place in what the pane offers, start effect `index`;
    /// none for a place that holds nothing.
    fn trigger_edit(&self, index: usize, starter: EffectStarter) -> Option<EffectEdit> {
        let offered = self.slide_triggers()?;
        let Some(by) = offered.trigger(starter)? else {
            return Some(EffectEdit::Set {
                index,
                name: "trigger".to_string(),
                value: None,
            });
        };
        let shown = self.app.shown()?;
        Some(EffectEdit::Trigger {
            indices: vec![index],
            by: written_trigger(shown, self.slides.deck_view.slide, by)?,
        })
    }

    /// Turns what the pane asked for into the change it states and queues it for the host.
    pub(super) fn request_pane_edit(&mut self, edit: PaneEdit) {
        let slide = self.slides.deck_view.slide;
        let set = |index: usize, name: &str, value: Option<EffectValue>| EffectEdit::Set {
            index,
            name: name.to_string(),
            value,
        };
        let request = match edit {
            PaneEdit::Delete(index) => EffectEdit::Remove { index },
            PaneEdit::Earlier(index) if index > 0 => EffectEdit::Move {
                index,
                to: index - 1,
            },
            PaneEdit::Later(index) => EffectEdit::Move {
                index,
                to: index + 1,
            },
            PaneEdit::Earlier(_) => return,
            PaneEdit::Start(index, start) => set(
                index,
                "start",
                match start {
                    EffectStart::Click => None,
                    EffectStart::With => Some(EffectValue::Text("withPrevious".into())),
                    EffectStart::After => Some(EffectValue::Text("afterPrevious".into())),
                },
            ),
            PaneEdit::From(index, side) => set(
                index,
                "from",
                SIDES
                    .get(side)
                    .filter(|s| **s != "bottom")
                    .map(|s| EffectValue::Text((*s).to_string())),
            ),
            PaneEdit::Delay(index, seconds) => set(
                index,
                "delay",
                (seconds != 0.0).then_some(EffectValue::Number(seconds)),
            ),
            PaneEdit::Duration(index, seconds) => {
                set(index, "duration", seconds.map(EffectValue::Number))
            }
            PaneEdit::Repeat(index, repeat) => set(index, "repeat", repeat_value(repeat)),
            PaneEdit::Rewind(index, on) => {
                set(index, "rewind", on.then_some(EffectValue::Flag(true)))
            }
            PaneEdit::Trigger(index, starter) => match self.trigger_edit(index, starter) {
                Some(edit) => edit,
                None => return,
            },
            PaneEdit::Add(preset) => {
                let Some(component) = effect_presets_named(self.app.l10n())
                    .get(preset)
                    .map(|(name, _)| *name)
                else {
                    return;
                };
                let Some(shape) = self.selected_shape() else {
                    return;
                };
                let after = self
                    .selected_effect()
                    .map(|(i, _)| i + 1)
                    .filter(|i| *i <= self.slide_effects().len());
                match shape {
                    EffectTarget::Key(target) => EffectEdit::Add {
                        index: after,
                        component: component.to_string(),
                        target,
                        from: None,
                    },
                    EffectTarget::Written(shape) => EffectEdit::AddForShape {
                        index: after,
                        component: component.to_string(),
                        shape,
                        from: None,
                    },
                }
            }
        };
        self.slides.animations.requests.push((slide, request));
    }
}
