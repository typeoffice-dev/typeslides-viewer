//! The animation pane in edit mode: the controls that change a slide's effects. The viewer
//! changes nothing of the deck: a control states what it asks for as an [`EffectEdit`] the host
//! that edits the deck takes ([`Viewer::take_effect_edits`]) and applies as one step of its
//! history, and the host gives back the values the selected effect writes
//! ([`Viewer::set_effect_details`]) after each build.
//!
//! Cost: a frame reads the one slide's rows it already reads; an asked change is one small value
//! queued, and the build it causes is the session's one-slide fast path.

use slideglance_author::edit::{EffectEdit, EffectValue};
use slideglance_draw::NodeKey;
use slideglance_l10n::{Key, ScreenText};
use slideglance_model::effects::EffectStart;
use slideglance_registry::layout::PartRef;
use slideglance_registry::{Source, effect_presets};

use crate::components::{EditNames, EditPane, EffectDetail, PaneEdit, SIDES};
use crate::keys::{
    VIEWER_ANIMATIONS_ADD, VIEWER_ANIMATIONS_DELAY, VIEWER_ANIMATIONS_DELETE,
    VIEWER_ANIMATIONS_DURATION, VIEWER_ANIMATIONS_EARLIER, VIEWER_ANIMATIONS_EFFECT_APPEAR,
    VIEWER_ANIMATIONS_EFFECT_FADE, VIEWER_ANIMATIONS_EFFECT_FADEOUT,
    VIEWER_ANIMATIONS_EFFECT_FLOATIN, VIEWER_ANIMATIONS_EFFECT_FLYIN,
    VIEWER_ANIMATIONS_EFFECT_SPLIT, VIEWER_ANIMATIONS_EFFECT_WIPE, VIEWER_ANIMATIONS_EFFECT_ZOOM,
    VIEWER_ANIMATIONS_FROM, VIEWER_ANIMATIONS_LATER, VIEWER_ANIMATIONS_OPTIONS,
    VIEWER_ANIMATIONS_SIDE_BOTTOM, VIEWER_ANIMATIONS_SIDE_LEFT, VIEWER_ANIMATIONS_SIDE_RIGHT,
    VIEWER_ANIMATIONS_SIDE_TOP, VIEWER_ANIMATIONS_START, VIEWER_ANIMATIONS_START_AFTER,
    VIEWER_ANIMATIONS_START_CLICK, VIEWER_ANIMATIONS_START_WITH, VIEWER_ANIMATIONS_TIMING,
};
use crate::{View, Viewer};

/// The key of the text that names the effect component `name`.
fn effect_key(name: &str) -> Option<Key> {
    Some(match name {
        "Appear" => VIEWER_ANIMATIONS_EFFECT_APPEAR,
        "Fade" => VIEWER_ANIMATIONS_EFFECT_FADE,
        "FlyIn" => VIEWER_ANIMATIONS_EFFECT_FLYIN,
        "Wipe" => VIEWER_ANIMATIONS_EFFECT_WIPE,
        "Zoom" => VIEWER_ANIMATIONS_EFFECT_ZOOM,
        "Split" => VIEWER_ANIMATIONS_EFFECT_SPLIT,
        "FloatIn" => VIEWER_ANIMATIONS_EFFECT_FLOATIN,
        "FadeOut" => VIEWER_ANIMATIONS_EFFECT_FADEOUT,
        _ => return None,
    })
}

/// How an effect names a shape ([`Viewer::selected_shape`]).
enum SelectedShape {
    Key(String),
    Written(Source),
}

impl Viewer {
    /// Turns edit mode's controls of the animation pane on or off. They are off for a viewer
    /// that only views a deck.
    pub fn set_animation_editing(&mut self, on: bool) {
        self.animations.editing = on;
    }

    /// Gives the pane the values the effects of the slide shown write, one for each row. A
    /// build drops them, so the host gives them again after it.
    pub fn set_effect_details(&mut self, details: Vec<EffectDetail>) {
        let Some(key) = self
            .deck()
            .and_then(|d| d.slides.get(self.deck_view.slide))
            .map(|s| s.key.clone())
        else {
            return;
        };
        self.animations.details = Some((key, details));
    }

    /// The changes the pane asked for since the last call, each with the slide it was asked
    /// on, in order.
    pub fn take_effect_edits(&mut self) -> Vec<(usize, EffectEdit)> {
        std::mem::take(&mut self.animations.requests)
    }

    /// How an effect names the shape selected on the canvas: by the `key` the source of the
    /// slide shown gives it, or, for a shape written without one, by the place of its element in
    /// the slide's own source, where the edit writes a key first. None when no shape is selected
    /// or the shape is written inside a function component, which other calls share.
    fn selected_shape(&self) -> Option<SelectedShape> {
        let selected: &NodeKey = self.deck_view.canvas.edit.selected.first()?;
        let slide = self.deck()?.slides.get(self.deck_view.slide)?;
        let path = selected
            .as_str()
            .strip_prefix(slide.key.as_str())?
            .strip_prefix('/')?;
        let location: Vec<usize> = path
            .split('.')
            .map(str::parse)
            .collect::<Result<_, _>>()
            .ok()?;
        let sites = self.shown.as_ref()?.sites()?;
        let site = &sites
            .shapes
            .iter()
            .find(|s| s.part == PartRef::Slide(self.deck_view.slide) && s.location == location)?
            .site;
        if let Some(key) = site.element.as_ref().and_then(|e| e.key.clone()) {
            return Some(SelectedShape::Key(key));
        }
        match (&site.source, site.call_stack.is_empty()) {
            (Some(source), true) => Some(SelectedShape::Written(source.clone())),
            _ => None,
        }
    }

    /// The edit controls of the pane for `selected`, the index of the selected row.
    pub(super) fn edit_pane(&self, selected: Option<usize>) -> Option<EditPane> {
        if !self.animations.editing || self.view != View::Normal {
            return None;
        }
        let l = &self.l10n;
        let names = EditNames {
            delete: l.text(VIEWER_ANIMATIONS_DELETE),
            earlier: l.text(VIEWER_ANIMATIONS_EARLIER),
            later: l.text(VIEWER_ANIMATIONS_LATER),
            add: l.text(VIEWER_ANIMATIONS_ADD),
            options: l.text(VIEWER_ANIMATIONS_OPTIONS),
            timing: l.text(VIEWER_ANIMATIONS_TIMING),
            start: l.text(VIEWER_ANIMATIONS_START),
            starts: [
                l.text(VIEWER_ANIMATIONS_START_CLICK),
                l.text(VIEWER_ANIMATIONS_START_WITH),
                l.text(VIEWER_ANIMATIONS_START_AFTER),
            ],
            delay: l.text(VIEWER_ANIMATIONS_DELAY),
            duration: l.text(VIEWER_ANIMATIONS_DURATION),
            from: l.text(VIEWER_ANIMATIONS_FROM),
            sides: [
                l.text(VIEWER_ANIMATIONS_SIDE_TOP),
                l.text(VIEWER_ANIMATIONS_SIDE_RIGHT),
                l.text(VIEWER_ANIMATIONS_SIDE_BOTTOM),
                l.text(VIEWER_ANIMATIONS_SIDE_LEFT),
            ],
        };
        let presets: Vec<ScreenText> = effect_presets()
            .filter_map(|p| effect_key(p.name).map(|k| l.text(k)))
            .collect();
        let detail = selected.and_then(|i| {
            let (key, all) = self.animations.details.as_ref()?;
            let slide = self.deck()?.slides.get(self.deck_view.slide)?;
            let rows = self.slide_effects().len();
            (key == &slide.key && all.len() == rows)
                .then(|| all.get(i).cloned())
                .flatten()
        });
        let directional = detail.as_ref().is_some_and(|d| d.side.is_some());
        Some(EditPane {
            names,
            presets,
            can_add: self.selected_shape().is_some(),
            detail,
            directional,
        })
    }

    /// Turns what the pane asked for into the change it states and queues it for the host.
    pub(super) fn request_pane_edit(&mut self, edit: PaneEdit) {
        let slide = self.deck_view.slide;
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
            PaneEdit::Add(preset) => {
                let Some(component) = effect_presets().nth(preset).map(|p| p.name) else {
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
                    SelectedShape::Key(target) => EffectEdit::Add {
                        index: after,
                        component: component.to_string(),
                        target,
                        from: None,
                    },
                    SelectedShape::Written(shape) => EffectEdit::AddForShape {
                        index: after,
                        component: component.to_string(),
                        shape,
                        from: None,
                    },
                }
            }
        };
        self.animations.requests.push((slide, request));
    }
}
