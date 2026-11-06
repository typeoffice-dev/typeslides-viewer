//! The animation display of the normal view (viewer.md 「보기」 애니메이션 표시): an order tag
//! on every shape of the slide shown that carries an animation, and the animation pane at the
//! right of the window listing the slide's effects in order.
//!
//! Both are read from the slide's own `p:timing` (`slideglance_model::effects::effect_rows`) every
//! frame they are drawn, so an edit of the timing shows in them with the slide's next build; the
//! viewer keeps no list of effects. A press on a row, or on a tag, selects the shape on the
//! canvas, and a shape selected on the canvas lights its rows and its tags: one selection
//! (`slideglance_canvas::EditState::selected`) serves the canvas, the tags and the rows.
//!
//! Cost: a frame reads the one slide's timing tree and draws its tags and rows; nothing grows
//! with the deck.

use egui::{Pos2, Ui};
use slideglance_canvas::SlideTransform;
use slideglance_draw::NodeKey;
use slideglance_l10n::Args;
use slideglance_look::tokens::window::ANIMATIONS_WIDTH;
use slideglance_look::widgets::{Edge, Surface, WindowLayout};
use slideglance_model::effects::{EffectClass, EffectRow, EffectStart, effect_rows};

use crate::Viewer;
use crate::comments::element_found;
use crate::components::{AnimationList, AnimationTag, AnimationsAnswer, EffectItem, tag_places};
use crate::keys::{
    VIEWER_ANIMATIONS_CLOSE, VIEWER_ANIMATIONS_EMPTY, VIEWER_ANIMATIONS_PANE_NAME,
    VIEWER_ANIMATIONS_PLAY_ALL, VIEWER_ANIMATIONS_ROW, VIEWER_ANIMATIONS_SHAPE,
    VIEWER_ANIMATIONS_TAG, VIEWER_ANIMATIONS_TAG_AUTO,
};

/// What the animation display keeps between frames.
#[derive(Debug, Default)]
pub(crate) struct AnimationDisplay {
    /// Whether the tags and the pane show (the 「애니메이션 표시」 command on).
    pub open: bool,
}

/// A shape's key, the screen place of its box's top left and the click steps and names of its
/// effects.
type Tagged = (NodeKey, Pos2, Vec<(u32, String)>);

/// An effect of the slide shown with the shape it targets.
struct Effect {
    row: EffectRow,
    /// The shape's key in the drawing, none for a target the slide does not hold.
    key: Option<NodeKey>,
    name: String,
}

impl Viewer {
    /// Whether the animation display is on.
    #[must_use]
    pub fn animations_open(&self) -> bool {
        self.animations.open
    }

    /// Whether the slide shown has an animation.
    pub(crate) fn slide_animated(&self) -> bool {
        self.deck()
            .and_then(|d| d.slides.get(self.slide))
            .and_then(|s| s.slide.timing.as_deref())
            .is_some_and(|t| !effect_rows(t).is_empty())
    }

    /// The effects of the slide shown, in order, each with its shape.
    fn slide_effects(&self) -> Vec<Effect> {
        let Some(slide) = self.deck().and_then(|d| d.slides.get(self.slide)) else {
            return Vec::new();
        };
        let Some(timing) = slide.slide.timing.as_deref() else {
            return Vec::new();
        };
        effect_rows(timing)
            .into_iter()
            .map(|row| {
                let found = row
                    .spid
                    .parse::<i64>()
                    .ok()
                    .and_then(|id| element_found(slide, id));
                let (key, name, text) = match found {
                    Some((key, name, text)) => (Some(key), name, text),
                    None => (None, None, None),
                };
                // A shape is called by its words (PowerPoint 16.114's pane), one with none by its
                // name, and one with neither by its number.
                let name = match text.or_else(|| name.filter(|n| !n.is_empty())) {
                    Some(name) => name,
                    None => self
                        .l10n
                        .text_with(
                            VIEWER_ANIMATIONS_SHAPE,
                            &Args::new().number("number", row.spid.parse().unwrap_or(0.0)),
                        )
                        .as_str()
                        .to_owned(),
                };
                Effect { row, key, name }
            })
            .collect()
    }

    /// Whether the shape `key` is selected on the canvas, or one of its members is.
    fn shape_selected(&self, key: &NodeKey) -> bool {
        self.canvas.edit.selected.iter().any(|s| {
            s == key
                || s.as_str()
                    .strip_prefix(key.as_str())
                    .is_some_and(|rest| rest.starts_with('.'))
        })
    }

    /// Selects the shape `key` on the canvas.
    fn select_shape(&mut self, key: NodeKey) {
        self.canvas.edit.selected = vec![key];
    }

    /// The names the row's selector reads for how an effect starts and what it does.
    fn row_codes(row: &EffectRow) -> (&'static str, &'static str) {
        let start = match row.start {
            EffectStart::Click => "click",
            EffectStart::With => "with",
            EffectStart::After => "after",
        };
        let class = match row.class {
            EffectClass::Entrance => "entrance",
            EffectClass::Emphasis => "emphasis",
            EffectClass::Exit => "exit",
            EffectClass::MotionPath => "path",
            EffectClass::Media => "media",
            EffectClass::Other => "other",
        };
        (start, class)
    }

    /// The animation pane at the right of the window, when the display is on.
    pub(crate) fn animations_pane(&mut self, layout: &mut WindowLayout<'_>) {
        if !self.animations.open {
            return;
        }
        let effects = self.slide_effects();
        let mut items = Vec::with_capacity(effects.len());
        for (i, e) in effects.iter().enumerate() {
            let (code, area) = Self::row_codes(&e.row);
            let name = self.l10n.text_with(
                VIEWER_ANIMATIONS_ROW,
                &Args::new()
                    .number("number", i as f64 + 1.0)
                    .text("code", code)
                    .text("area", area)
                    .text("name", &e.name),
            );
            items.push(EffectItem {
                step: e.row.step,
                start: e.row.start,
                class: e.row.class,
                text: e.name.clone(),
                name,
                selected: e.key.as_ref().is_some_and(|k| self.shape_selected(k)),
            });
        }
        let l10n = &self.l10n;
        let answer = layout.pane(Edge::Right, ANIMATIONS_WIDTH, Surface::Pane, |ui| {
            AnimationList::new(
                &self.look,
                l10n.text(VIEWER_ANIMATIONS_PANE_NAME),
                l10n.text(VIEWER_ANIMATIONS_CLOSE),
                l10n.text(VIEWER_ANIMATIONS_PLAY_ALL),
                l10n.text(VIEWER_ANIMATIONS_EMPTY),
                &items,
            )
            .show(ui)
        });
        match answer {
            Some(AnimationsAnswer::Close) => self.animations.open = false,
            Some(AnimationsAnswer::Row(i)) => {
                if let Some(key) = effects.get(i).and_then(|e| e.key.clone()) {
                    self.select_shape(key);
                }
            }
            Some(AnimationsAnswer::PlayAll) | None => {}
        }
    }

    /// The order tags of the slide shown over its canvas, placed by the transform `t`.
    pub(crate) fn animation_tags(&mut self, ui: &mut Ui, t: &SlideTransform) {
        if !self.animations.open {
            return;
        }
        let effects = self.slide_effects();
        let Some(slide) = self.deck().and_then(|d| d.slides.get(self.slide)) else {
            return;
        };
        let Some(drawn) = self.canvas.cache().kept(&slide.key, self.slide) else {
            return;
        };
        // Each shape's tags, in the order of its effects.
        let mut shapes: Vec<Tagged> = Vec::new();
        for e in &effects {
            let Some(key) = &e.key else { continue };
            let Some(rect) = drawn.element_box(key).and_then(|b| b.rect) else {
                continue;
            };
            match shapes.iter_mut().find(|(k, _, _)| k == key) {
                Some((_, _, steps)) => steps.push((e.row.step, e.name.clone())),
                None => shapes.push((
                    key.clone(),
                    t.to_screen(rect.x, rect.y),
                    vec![(e.row.step, e.name.clone())],
                )),
            }
        }
        let mut pressed = None;
        for (key, corner, steps) in &shapes {
            let numbers: Vec<u32> = steps.iter().map(|(n, _)| *n).collect();
            let lit = self.shape_selected(key);
            for ((rect, (step, name)), _) in tag_places(*corner, &numbers)
                .into_iter()
                .zip(steps)
                .zip(0..)
            {
                let text = match step {
                    0 => self
                        .l10n
                        .text_with(VIEWER_ANIMATIONS_TAG_AUTO, &Args::new().text("name", name)),
                    n => self.l10n.text_with(
                        VIEWER_ANIMATIONS_TAG,
                        &Args::new()
                            .number("number", f64::from(*n))
                            .text("name", name),
                    ),
                };
                let response = ui.put(rect, AnimationTag::new(*step, text).lit(lit));
                if response.clicked() {
                    pressed = Some(key.clone());
                }
            }
        }
        if let Some(key) = pressed {
            self.select_shape(key);
        }
    }
}
