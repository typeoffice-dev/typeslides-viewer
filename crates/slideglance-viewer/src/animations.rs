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

use std::collections::BTreeSet;
use std::sync::Arc;

use egui::{Context, Key, Modifiers, Pos2, Ui};
use slideglance_author::edit::EffectEdit;
use slideglance_canvas::SlideTransform;
use slideglance_draw::NodeKey;
use slideglance_l10n::Args;
use slideglance_look::tokens::window::ANIMATIONS_WIDTH;
use slideglance_look::widgets::{Edge, Sheet, Surface, WindowLayout};
use slideglance_model::effects::{EffectClass, EffectRow, EffectStart, effect_rows};
use slideglance_playback::{At, NextChange, Skipped, SlideTimeline};

use crate::Viewer;
use crate::comments::element_found;
use crate::components::{
    AnimationList, AnimationNames, AnimationTag, AnimationsAnswer, EffectDetail, EffectItem,
    tag_places,
};
use crate::frameless::{EffectsEnd, EffectsError, FrameEvent};
use crate::keys::{
    VIEWER_ANIMATIONS_CLOSE, VIEWER_ANIMATIONS_EMPTY, VIEWER_ANIMATIONS_LEFT_OUT,
    VIEWER_ANIMATIONS_PANE_NAME, VIEWER_ANIMATIONS_PLAY_ALL, VIEWER_ANIMATIONS_PLAY_FROM,
    VIEWER_ANIMATIONS_ROW, VIEWER_ANIMATIONS_ROW_LEFT_OUT, VIEWER_ANIMATIONS_SHAPE,
    VIEWER_ANIMATIONS_STOP, VIEWER_ANIMATIONS_TAG, VIEWER_ANIMATIONS_TAG_AUTO,
};

/// What the animation display keeps between frames.
#[derive(Debug, Default)]
pub(crate) struct AnimationDisplay {
    /// Whether the tags and the pane show (the 「애니메이션 표시」 command on).
    pub open: bool,
    /// The slide's animations playing on the canvas (「모두 재생」), if they are.
    preview: Option<Preview>,
    /// The timeline of the slide shown, read once for the slide: the effects it cannot play.
    timeline: Option<(String, Arc<SlideTimeline>)>,
    /// The keys of the elements a play left out, by the slide's key.
    left_out: BTreeSet<(String, String)>,
    /// Whether edit mode's controls show in the pane.
    pub editing: bool,
    /// The values the effects of a slide write, by the slide's key, as the host that edits the
    /// deck read them; a build drops them and the host gives them again.
    details: Option<(String, Vec<EffectDetail>)>,
    /// The changes the pane asked for, by slide, for the host that edits the deck to apply.
    requests: Vec<(usize, EffectEdit)>,
}

/// The slide's animations played from its start, each click step after the one before it has
/// settled (PowerPoint's 「모두 재생」): the position is the step and the ms into it of the
/// slide's own timeline, which draws it; nothing of the deck changes.
#[derive(Debug)]
struct Preview {
    slide: usize,
    timeline: Arc<SlideTimeline>,
    step: usize,
    t: u32,
    last: Option<f64>,
    carry: f64,
}

impl AnimationDisplay {
    /// A new build: the play stops, and the timeline and what a play left out are read again.
    /// Answers whether a play was running.
    pub(crate) fn rebuilt(&mut self) -> bool {
        let playing = self.preview.take().is_some();
        self.timeline = None;
        self.left_out.clear();
        self.details = None;
        playing
    }
}

impl Preview {
    fn at(&self) -> At {
        At::step(self.step, self.t)
    }

    /// Moves to egui's input time `now`; false once the last step has settled.
    fn tick(&mut self, now: f64) -> bool {
        let Some(last) = self.last.replace(now) else {
            return true;
        };
        let passed = (now - last).max(0.0) * 1000.0 + self.carry;
        let ms = passed.round().min(f64::from(u32::MAX));
        self.carry = passed - ms;
        self.t = self.t.saturating_add(ms as u32);
        for _ in 0..=self.timeline.steps() {
            if self.timeline.next_change(&self.at()) != NextChange::Settled {
                return true;
            }
            if self.step + 1 >= self.timeline.steps() {
                return false;
            }
            self.step += 1;
            self.t = 0;
        }
        true
    }
}

mod api;
mod edit;

/// A shape's key, the screen place of its box's top left and the click steps and names of its
/// effects.
type Tagged = (NodeKey, Pos2, Vec<(u32, String)>);

/// An effect of a slide with the shape it targets.
struct Effect {
    row: EffectRow,
    /// The shape's key in the drawing, none for a target the slide does not hold.
    key: Option<NodeKey>,
    name: String,
}

impl Viewer {
    /// Whether the slide's animations are playing on the canvas.
    #[must_use]
    pub fn animations_playing(&self) -> bool {
        self.animations.preview.is_some()
    }

    /// Starts 「모두 재생」, or stops it when it plays.
    fn toggle_preview(&mut self, from: usize) {
        if self.animations.preview.is_some() {
            self.end_preview(EffectsEnd::Api);
            return;
        }
        // A slide whose timeline cannot be read plays nothing, as before.
        let _ = self.start_preview(from);
    }

    /// Plays the slide shown from click step `from` of its own timeline, in place of a play
    /// that runs.
    ///
    /// # Errors
    ///
    /// [`EffectsError`] when no slide is shown or its timeline cannot be read.
    pub(crate) fn start_preview(&mut self, from: usize) -> Result<(), EffectsError> {
        let deck = self.deck().ok_or(EffectsError::NoDeck)?;
        let timeline = SlideTimeline::read(deck, self.deck_view.slide)
            .map_err(|e| EffectsError::CannotPlay(e.to_string()))?;
        self.animations.preview = Some(Preview {
            slide: self.deck_view.slide,
            timeline: Arc::new(timeline),
            step: from,
            t: 0,
            last: None,
            carry: 0.0,
        });
        Ok(())
    }

    /// Ends the play, and tells a host why when the viewer is frameless.
    pub(crate) fn end_preview(&mut self, reason: EffectsEnd) {
        if self.animations.preview.take().is_some() && self.frame.on {
            self.frame.push(FrameEvent::EffectsEnded(reason));
        }
    }

    /// Moves the play to this frame's time, ends it where it settled, on Escape or when another
    /// slide is shown, and asks for the next frame while it plays.
    pub(crate) fn preview_follow(&mut self, ctx: &Context) {
        let Some(preview) = &mut self.animations.preview else {
            return;
        };
        let stopped = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let now = ctx.input(|i| i.time);
        let ended = match (stopped, preview.slide != self.deck_view.slide) {
            (true, _) => Some(EffectsEnd::Escape),
            (false, true) => Some(EffectsEnd::Slide),
            (false, false) => (!preview.tick(now)).then_some(EffectsEnd::Settled),
        };
        if let Some(reason) = ended {
            self.end_preview(reason);
        }
        ctx.request_repaint();
    }

    /// Notes the elements a frame of the play left out: the rows of their effects are lowered
    /// and the window's information bar says so once (`Viewer::drew_without`).
    pub(crate) fn preview_left_out(&mut self, slide: usize, skipped: &[Skipped]) {
        let Some(key) = self
            .deck()
            .and_then(|d| d.slides.get(slide))
            .map(|s| s.key.clone())
        else {
            return;
        };
        for one in skipped {
            self.animations
                .left_out
                .insert((key.clone(), one.key.clone()));
        }
        self.drew_without(slide, skipped);
    }

    /// The slide's timeline and where the play stands, for the canvas to draw.
    pub(crate) fn preview_drawn(&self) -> Option<(Arc<SlideTimeline>, At)> {
        let p = self.animations.preview.as_ref()?;
        Some((Arc::clone(&p.timeline), p.at()))
    }

    /// The `p:cNvPr` ids of the shapes the slide shown has an effect for that the playback reads
    /// and does not play (`SlideTimeline::unplayed`), with those a play left out.
    fn lowered(&mut self) -> BTreeSet<String> {
        let Some(key) = self
            .deck()
            .and_then(|d| d.slides.get(self.deck_view.slide))
            .map(|s| s.key.clone())
        else {
            return BTreeSet::new();
        };
        if self
            .animations
            .timeline
            .as_ref()
            .is_none_or(|(k, _)| *k != key)
            && let Some(deck) = self.deck()
            && let Ok(tl) = SlideTimeline::read(deck, self.deck_view.slide)
        {
            self.animations.timeline = Some((key, Arc::new(tl)));
        }
        let timeline = self
            .animations
            .timeline
            .as_ref()
            .map(|(_, t)| Arc::clone(t));
        self.lowered_with(self.deck_view.slide, timeline.as_deref())
    }

    /// The `p:cNvPr` ids of the shapes slide `index` has an effect for that `timeline` (the
    /// slide's own) does not play, with those a play left out.
    fn lowered_with(&self, index: usize, timeline: Option<&SlideTimeline>) -> BTreeSet<String> {
        let Some(slide) = self.deck().and_then(|d| d.slides.get(index)) else {
            return BTreeSet::new();
        };
        let key = slide.key.clone();
        let mut out: BTreeSet<String> = timeline
            .map(|tl| {
                tl.unplayed()
                    .iter()
                    .filter_map(|u| u.target.clone())
                    .collect()
            })
            .unwrap_or_default();
        // A play's left-out elements are named by their drawing key; their effect's shape is
        // the one that key stands for.
        let left: Vec<&str> = self
            .animations
            .left_out
            .iter()
            .filter(|(k, _)| *k == key)
            .map(|(_, e)| e.as_str())
            .collect();
        if !left.is_empty() {
            for effect in self.effects_of(index) {
                if effect
                    .key
                    .as_ref()
                    .is_some_and(|k| left.contains(&k.as_str()))
                {
                    out.insert(effect.row.spid.clone());
                }
            }
        }
        out
    }

    /// Whether the animation display is on.
    #[must_use]
    pub fn animations_open(&self) -> bool {
        self.animations.open
    }

    /// Whether the slide shown has an animation.
    pub(crate) fn slide_animated(&self) -> bool {
        self.deck()
            .and_then(|d| d.slides.get(self.deck_view.slide))
            .and_then(|s| s.slide.timing.as_deref())
            .is_some_and(|t| !effect_rows(t).is_empty())
    }

    /// The effects of the slide shown, in order, each with its shape.
    fn slide_effects(&self) -> Vec<Effect> {
        self.effects_of(self.deck_view.slide)
    }

    /// The effects of slide `index`, in order, each with its shape.
    fn effects_of(&self, index: usize) -> Vec<Effect> {
        let Some(slide) = self.deck().and_then(|d| d.slides.get(index)) else {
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
                            // A shape's number is an identifier, shown as the file has it.
                            &Args::new().text("number", &row.spid),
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
        self.deck_view.canvas.edit.selected.iter().any(|s| {
            s == key
                || s.as_str()
                    .strip_prefix(key.as_str())
                    .is_some_and(|rest| rest.starts_with('.'))
        })
    }

    /// Selects the shape `key` on the canvas.
    fn select_shape(&mut self, key: NodeKey) {
        self.deck_view.canvas.edit.selected = vec![key];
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

    /// The rows of the slide shown and the effects they stand for.
    fn animation_items(&mut self) -> (Vec<Effect>, Vec<EffectItem>) {
        let effects = self.slide_effects();
        let lowered = self.lowered();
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
            // A row of an effect the viewer cannot draw says so to a screen reader too.
            let name = match lowered.contains(&e.row.spid) {
                true => self.l10n.text_with(
                    VIEWER_ANIMATIONS_ROW_LEFT_OUT,
                    &Args::new()
                        .text("name", name.as_str())
                        .text("code", "left-out"),
                ),
                false => name,
            };
            items.push(EffectItem {
                step: e.row.step,
                start: e.row.start,
                class: e.row.class,
                text: e.name.clone(),
                name,
                selected: e.key.as_ref().is_some_and(|k| self.shape_selected(k)),
                lowered: lowered.contains(&e.row.spid),
            });
        }
        (effects, items)
    }

    /// The pane's content: its header, 「모두 재생」 or 「재생 중지」 and the rows.
    fn animations_list(&self, ui: &mut Ui, items: &[EffectItem]) -> Option<AnimationsAnswer> {
        let l10n = &self.l10n;
        let playing = self.animations.preview.is_some();
        let names = AnimationNames {
            title: l10n.text(VIEWER_ANIMATIONS_PANE_NAME),
            close: l10n.text(VIEWER_ANIMATIONS_CLOSE),
            play: l10n.text(match (playing, items.iter().any(|i| i.selected)) {
                (true, _) => VIEWER_ANIMATIONS_STOP,
                (false, true) => VIEWER_ANIMATIONS_PLAY_FROM,
                (false, false) => VIEWER_ANIMATIONS_PLAY_ALL,
            }),
            playing,
            play_from: l10n.text(VIEWER_ANIMATIONS_PLAY_FROM),
            left_out: l10n.text(VIEWER_ANIMATIONS_LEFT_OUT),
            empty: l10n.text(VIEWER_ANIMATIONS_EMPTY),
        };
        let list = AnimationList::new(&self.look, names, items);
        match self.edit_pane(items.iter().position(|i| i.selected)) {
            Some(edit) => list.editing(edit).show(ui),
            None => list.show(ui),
        }
    }

    /// What was pressed in the pane.
    fn answer_animations(&mut self, answer: Option<AnimationsAnswer>, effects: &[Effect]) {
        match answer {
            Some(AnimationsAnswer::Close) => self.animations.open = false,
            Some(AnimationsAnswer::Row(i)) => {
                if let Some(key) = effects.get(i).and_then(|e| e.key.clone()) {
                    self.select_shape(key);
                }
            }
            Some(AnimationsAnswer::PlayAll) => {
                // With an effect selected the button plays from it, as PowerPoint's does.
                let step = effects
                    .iter()
                    .find(|e| e.key.as_ref().is_some_and(|k| self.shape_selected(k)))
                    .map(|e| e.row.step);
                self.toggle_preview(step.map_or(0, |s| s as usize));
            }
            Some(AnimationsAnswer::Edit(edit)) => self.request_pane_edit(edit),
            Some(AnimationsAnswer::PlayFrom(i)) => {
                let step = effects.get(i).map_or(0, |e| e.row.step as usize);
                self.toggle_preview(step);
            }
            None => {}
        }
    }

    /// The animation pane at the right of the window, when the display is on; a phone has the
    /// notes' sheet instead ([`Viewer::animations_sheet`]).
    pub(crate) fn animations_pane(&mut self, layout: &mut WindowLayout<'_>) {
        if !self.animations.open || self.form().phone {
            return;
        }
        let (effects, items) = self.animation_items();
        let answer = layout.pane(Edge::Right, ANIMATIONS_WIDTH, Surface::Pane, |ui| {
            self.animations_list(ui, &items)
        });
        self.answer_animations(answer, &effects);
    }

    /// The animation sheet along a phone's bottom, as the notes sheet stands, when the display
    /// is on.
    pub(crate) fn animations_sheet(&mut self, ctx: &Context) {
        if !self.animations.open || !self.form().phone {
            return;
        }
        let (effects, items) = self.animation_items();
        let height = ctx.content_rect().height() * 0.55;
        let id = egui::Id::unique("slideglance-viewer animations sheet");
        let shown = Sheet::new(id, height).show(ctx, |ui| self.animations_list(ui, &items));
        let answer = match (shown.inner, shown.closed) {
            (_, true) => Some(AnimationsAnswer::Close),
            (answer, false) => answer,
        };
        self.answer_animations(answer, &effects);
    }

    /// The order tags of the slide shown over its canvas, placed by the transform `t`.
    pub(crate) fn animation_tags(&mut self, ui: &mut Ui, t: &SlideTransform) {
        if !self.animations.open {
            return;
        }
        let effects = self.slide_effects();
        let Some(slide) = self.deck().and_then(|d| d.slides.get(self.deck_view.slide)) else {
            return;
        };
        let Some(drawn) = self
            .deck_view
            .canvas
            .cache()
            .kept(&slide.key, self.deck_view.slide)
        else {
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
