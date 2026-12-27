//! The calls of the animation display: the order tags on the canvas, the effect rows of a slide
//! for the host's own pane, the effect selected, and the play of the slide's timeline. Each call
//! reads the slide's own timing as the viewer's pane does and keeps nothing.

use js_sys::{Array, Object, Promise};
use typeslides_viewer::frameless::{EffectInfo, EffectsEnd, EffectsError};
use wasm_bindgen::prelude::{JsValue, wasm_bindgen};

use super::View;
use typecore_embed::convert::{error, set_property as set};

fn failed(error_of: &EffectsError) -> JsValue {
    error(error_of.code(), &error_of.message())
}

fn row(info: &EffectInfo) -> JsValue {
    let o = Object::new();
    set(&o, "index", info.index as f64);
    set(&o, "shape", info.shape.as_str());
    set(
        &o,
        "key",
        info.key.as_deref().map_or(JsValue::NULL, JsValue::from_str),
    );
    set(&o, "name", info.name.as_str());
    set(&o, "step", f64::from(info.step));
    set(
        &o,
        "tag",
        info.tag
            .map_or(JsValue::NULL, |n| JsValue::from(f64::from(n))),
    );
    set(
        &o,
        "trigger",
        info.trigger
            .as_deref()
            .map_or(JsValue::NULL, JsValue::from_str),
    );
    set(
        &o,
        "bookmark",
        info.bookmark
            .as_deref()
            .map_or(JsValue::NULL, JsValue::from_str),
    );
    set(&o, "start", info.start);
    set(&o, "class", info.class);
    set(&o, "playable", info.playable);
    set(&o, "selected", info.selected);
    o.into()
}

/// The `effectSelected` event: `{ type, slide, index, shape }`, `index` and `shape` null when the
/// selection left every shape with an effect.
pub(super) fn selected_event(slide: usize, index: Option<usize>, shape: Option<&str>) -> Object {
    let o = Object::new();
    set(&o, "type", "effectSelected");
    set(&o, "slide", slide as f64);
    set(
        &o,
        "index",
        index.map_or(JsValue::NULL, |i| JsValue::from_f64(i as f64)),
    );
    set(&o, "shape", shape.map_or(JsValue::NULL, JsValue::from_str));
    o
}

/// The `effectsEnded` event: `{ type, reason }`.
pub(super) fn ended_event(reason: EffectsEnd) -> Object {
    let o = Object::new();
    set(&o, "type", "effectsEnded");
    set(&o, "reason", reason.name());
    o
}

#[wasm_bindgen]
impl View {
    /// Draws the order tags of the animations on the slide shown, or stops drawing them: the
    /// small boxed number each shape with an animation carries at its top left, the viewer's own.
    /// `view.run("animations")` toggles the same. The choice stays across presentations and is
    /// the state's `animationTags`; the tags show in the normal view.
    #[wasm_bindgen(js_name = setAnimationTags)]
    pub fn set_animation_tags(&self, on: bool) -> Promise {
        self.apply(move |viewer| {
            viewer.set_animation_tags(on);
            Ok(JsValue::UNDEFINED)
        })
    }

    /// The effects of the slide `slide` (the one shown by default), in order, as the viewer's
    /// animation pane lists them: `[{ index, shape, key, name, step, tag, start, class, playable,
    /// selected }]`. `shape` is the shape's id as the file has it, `key` its key in the drawing
    /// (the state's `selection`; `null` for a target the slide does not hold), `name` the shape's
    /// words, else its name, else a phrase naming its number in the view's language, `step` the
    /// click step (0 for an effect that starts with the slide) and `tag` the number its order
    /// tag shows, `start` `"click"`, `"with"` or `"after"`, `class` `"entrance"`, `"emphasis"`,
    /// `"exit"`, `"path"`, `"media"` or `"other"`, `playable` false for an effect the viewer
    /// reads and cannot draw, `selected` whether the shape is selected on the canvas. Rejects with
    /// `no-deck` or `no-slide`.
    pub fn effects(&self, slide: JsValue) -> Promise {
        let slide = match (slide.as_f64(), slide.is_undefined() || slide.is_null()) {
            (Some(n), _) if n >= 0.0 && n.fract() == 0.0 => Some(n as usize),
            (_, true) => None,
            _ => return Promise::reject(&error("bad-arguments", "a slide number from 0")),
        };
        self.apply(move |viewer| {
            let index = slide.unwrap_or_else(|| viewer.frame_state().slide);
            let rows = viewer.effect_infos(index).map_err(|e| failed(&e))?;
            Ok(rows.iter().map(row).collect::<Array>().into())
        })
    }

    /// Selects the shape with id `shape` on the canvas, as a press on its row or tag does (the
    /// `effectSelected` event and the state's `selection` follow), or clears the selection for
    /// `null`. Rejects with `not-normal` (another mode is shown) or `no-effect` (the slide shown
    /// has no effect for the shape).
    #[wasm_bindgen(js_name = selectEffect)]
    pub fn select_effect(&self, shape: JsValue) -> Promise {
        let shape = match (shape.as_string(), shape.is_null() || shape.is_undefined()) {
            (Some(shape), _) => Some(shape),
            (None, true) => None,
            _ => return Promise::reject(&error("bad-arguments", "a shape id or null")),
        };
        self.apply(move |viewer| {
            viewer
                .select_effect(shape.as_deref())
                .map_err(|e| failed(&e))?;
            Ok(JsValue::UNDEFINED)
        })
    }

    /// Plays the slide shown's animations on the canvas from the start, or from the click step of
    /// effect `options.from` (an `index` of `effects()`), in place of a play that runs. The state's
    /// `effectsPlaying` is on while it plays, and an `effectsEnded` event `{ reason }` (`settled`,
    /// `escape`, `slide`, `rebuilt` or `api`) ends it. Rejects with `not-normal`, `no-effects`,
    /// `bad-arguments` (no such effect) or `cannot-play`.
    #[wasm_bindgen(js_name = playEffects)]
    pub fn play_effects(&self, options: JsValue) -> Promise {
        let from = match js_sys::Reflect::get(&options, &JsValue::from_str("from"))
            .ok()
            .filter(|v| !v.is_undefined() && !v.is_null())
        {
            None => None,
            Some(v) => match v.as_f64() {
                Some(n) if n >= 0.0 && n.fract() == 0.0 => Some(n as usize),
                _ => return Promise::reject(&error("bad-arguments", "from is an effect index")),
            },
        };
        self.apply(move |viewer| {
            viewer.play_effects(from).map_err(|e| failed(&e))?;
            Ok(JsValue::UNDEFINED)
        })
    }

    /// Stops the play of the slide's animations; does nothing when none runs.
    #[wasm_bindgen(js_name = stopEffects)]
    pub fn stop_effects(&self) -> Promise {
        self.apply(|viewer| {
            viewer.stop_effects();
            Ok(JsValue::UNDEFINED)
        })
    }
}
