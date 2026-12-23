//! What the show's tools hold (viewer.md 「보기」 슬라이드 쇼, 「펜」): the tool the pointer
//! works with, the ink drawn on each slide, the laser pointer's place, the slide zoom, the
//! black or white screen, the all-slides grid and the slide number typed before Return.
//!
//! Ink is kept per slide by the slide's key, so a writer's edit that adds, moves or hides
//! slides leaves each slide's ink on it, and it is held in slide heights (a point's x and y
//! divided by the slide's height), so the show, the presenter view and a zoomed slide draw the
//! same strokes at their own sizes. Each slide holds at most [`MAX_STROKES`] strokes and each
//! stroke [`MAX_POINTS`] points; when the show ends the app asks whether to keep them, keeps
//! or drops them, and lets them go (viewer.md 「잉크 저장」). A stroke is smoothed when it ends,
//! a held line is snapped to 45° steps and a stroke held still at its end is made straight when
//! it nearly is ([`super::ink::aids`]).
//!
//! Measured on PowerPoint 16.114 (synthesized input and screen captures):
//!
//! - digits then Return go to that slide, a hidden one too; 0 goes to the first, a number past
//!   the last to the last; any other key drops the digits and does what it does, Backspace
//!   drops nothing and does nothing; the digits never time out;
//! - B and W cover the slide; while covered, any key or press only uncovers it (B again, W, the
//!   arrows, Space, a press, Escape), and digits then Return go to that slide;
//! - ⌘P turns the pen on, ⌘A turns it off; with the pen, the highlighter, the eraser or the
//!   laser on, a press on the slide does not step on but the keys do, and Escape turns the
//!   tool off before it ends the show;
//! - the eraser takes away the whole stroke it touches; E clears the slide's ink;
//! - slide zoom magnifies 2 times, sharp (drawn again at that size), a drag moves the zoomed
//!   slide 1 to 1, the arrows move it a tenth of the screen's width, a press does not step on,
//!   and Escape, the zoom button again or a secondary press leaves it.

use std::collections::HashMap;

use crate::tokens::show::{SLIDE_ZOOM, ZOOM_ARROW_STEP};
use egui::{Pos2, Rect, Vec2, ViewportId, pos2, vec2};
use typecore_model::ink::InkEffect;

use super::ink::aids::{HOLD_TO_STRAIGHTEN, erased, smoothed, snapped, straightened, touches};
use super::ink::ruler::{Edge, Ruler};
use super::ink::segments::{Sheet, WORK_LIMIT};
use super::ink::shapes::recognised;
use super::platform::now_ms;
use super::rows::ShowSlot;
use crate::ListMotion;
use crate::widgets::GridKey;

/// The most strokes a slide keeps: a stroke past it takes the place of the slide's oldest.
pub const MAX_STROKES: usize = 1024;
/// The most points a stroke keeps: a drag past it draws no further.
pub const MAX_POINTS: usize = 4096;

/// The most steps the show's own undo keeps.
pub const UNDO_STEPS: usize = 100;

/// The most points the show's undo steps hold together; past it the oldest steps go.
pub const UNDO_POINTS: usize = 1 << 20;
/// The most digits typed before Return that are read.
const MAX_DIGITS: usize = 6;

/// What the pointer does on the show's slide.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    /// A press steps on.
    #[default]
    Arrow,
    /// A drag draws ink in the pen's colour.
    Pen,
    /// A drag draws the highlighter's translucent ink.
    Highlighter,
    /// A press or a drag takes away the strokes it touches.
    Eraser,
    /// A drag takes away the part of a stroke it touches.
    PartEraser,
    /// A drag takes away the stretch of a stroke between the places it crosses others.
    SegmentEraser,
    /// A press picks the stroke it lands on.
    Select,
    /// The pointer is a dot of the laser's colour.
    Laser,
    /// A press magnifies the slide where it lands.
    Zoom,
}

impl Tool {
    /// Whether a press on the slide is the tool's, not a step.
    pub fn takes_presses(self) -> bool {
        self != Tool::Arrow
    }
}

/// A pen colour: one of the pen menu's (`crate::tokens::show::INK_COLORS`), or
/// the one the deck's show settings state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InkColor {
    Menu(usize),
    Rgb(u8, u8, u8),
}

/// The highlighter's own colour, `#FFFF00`.
pub const HIGHLIGHTER_YELLOW: InkColor = InkColor::Rgb(0xFF, 0xFF, 0x00);

/// How a stroke's nib draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nib {
    /// A round nib, opaque.
    Pen,
    /// A flat nib standing upright, translucent.
    Highlighter,
    /// A round nib drawing an ink effect: the pencil's texture, or one of the effect pens.
    Effect(InkEffect),
}

/// The effect pens the picker offers, in the order of their swatches
/// (`crate::tokens::show::EFFECT_COLORS`); the pencil has a button of its own.
pub const EFFECT_PENS: [InkEffect; 8] = [
    InkEffect::Galaxy,
    InkEffect::Rainbow,
    InkEffect::Gold,
    InkEffect::Silver,
    InkEffect::Lava,
    InkEffect::Ocean,
    InkEffect::RoseGold,
    InkEffect::Bronze,
];

impl Nib {
    /// Whether the nib draws as a pen does: the plain pen and the effect pens.
    pub fn pen_like(self) -> bool {
        !matches!(self, Nib::Highlighter)
    }
}

/// How wide the pen draws (the setting's type, so the last width picked is kept).
pub use super::prefs::PenWidth as Width;

/// One stroke of ink: its nib, its colour (the highlighter has its own), its width and its
/// points in slide heights.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub nib: Nib,
    pub color: InkColor,
    pub width: Width,
    pub points: Vec<Pos2>,
    /// The pressure at each point (0 to 1) where the pen or the finger gave it, as many as the
    /// points; empty when the pointer gave none.
    pub force: Vec<f32>,
    /// When the stroke was started, in milliseconds since the Unix epoch (UTC): the time it is
    /// kept with and replayed by.
    pub at: Option<f64>,
    /// The milliseconds from the stroke's start each point was drawn at, as many as the points
    /// and none before the one before it: a recording draws the stroke along them. Points that
    /// took the place of the ones drawn (a line made straight, a shape, a piece an eraser left)
    /// stand at the stroke's end. Empty for a stroke this app did not draw.
    pub times: Vec<u32>,
}

impl Stroke {
    /// Whether `at` (in slide heights) lies within `reach` of the stroke's line.
    pub fn touches(&self, at: Pos2, reach: f32) -> bool {
        touches(&self.points, at, reach)
    }

    /// Half the widest part of the stroke's nib, in slide heights.
    pub fn reach(&self) -> f32 {
        nib_reach(self.nib) * self.width.factor()
    }

    /// The mean of the stroke's pressures, for points that take the place of its own.
    fn mean_force(&self) -> Option<f32> {
        (!self.force.is_empty()).then(|| self.force.iter().sum::<f32>() / self.force.len() as f32)
    }

    /// The stroke through `points` with its nib, colour and width, at its mean pressure and all
    /// of it at its end.
    pub fn along(&self, points: Vec<Pos2>) -> Stroke {
        let force = self
            .mean_force()
            .map_or_else(Vec::new, |f| vec![f; points.len()]);
        let times = self
            .times
            .last()
            .map_or_else(Vec::new, |end| vec![*end; points.len()]);
        Stroke {
            nib: self.nib,
            color: self.color,
            width: self.width,
            points,
            force,
            at: self.at,
            times,
        }
    }
}

/// The stroke a drag draws, and since when its pointer has stood where it stands.
#[derive(Clone, Debug)]
struct Drawing {
    key: String,
    stroke: Stroke,
    /// The ruler's edge the stroke follows, when it started beside one.
    edge: Option<Edge>,
    /// The time the stroke was started at, in seconds.
    started: f64,
    /// The time of the last point that moved the stroke on, in seconds.
    moved: f64,
}

impl Drawing {
    /// The milliseconds from the stroke's start to the time `now`, none before the stroke's last
    /// point.
    fn at(&self, now: f64) -> u32 {
        // A drag's length in ms, far within u32; a clock that steps back stands.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let at = ((now - self.started) * 1000.0)
            .round()
            .clamp(0.0, f64::from(u32::MAX)) as u32;
        at.max(self.stroke.times.last().copied().unwrap_or(0))
    }
}

/// The ink of the show, per slide key.
#[derive(Clone, Debug, Default)]
pub struct Ink {
    slides: HashMap<String, Vec<Stroke>>,
    /// The stroke a drag draws now, and the slide it is on.
    drawing: Option<Drawing>,
    /// Whether a pen stroke near a shape becomes that shape when it ends (「도형 인식」).
    pub recognise: bool,
    /// Whether a stroke held still at its end is not made straight (a host's option; the
    /// default is that it is).
    pub hold_not_straightened: bool,
    /// The show's own undo: each step a slide's strokes before a change, the last last.
    undo: Vec<(String, Vec<Stroke>)>,
    /// The steps undone, the last undone last.
    redo: Vec<(String, Vec<Stroke>)>,
    /// How many of the oldest strokes of each slide a new stroke pushed out at [`MAX_STROKES`]
    /// since they were last asked for ([`Ink::take_dropped`]).
    dropped: HashMap<String, usize>,
}

impl Ink {
    /// How many strokes of the slide `key` went out of its list to make room for new ones since
    /// this was last asked, and forgets them.
    pub fn take_dropped(&mut self, key: &str) -> usize {
        self.dropped.remove(key).unwrap_or(0)
    }

    /// The strokes kept on the slide `key`.
    pub fn strokes(&self, key: &str) -> &[Stroke] {
        self.slides.get(key).map_or(&[], Vec::as_slice)
    }

    /// The stroke a drag draws on the slide `key`, if one does.
    pub fn drawing(&self, key: &str) -> Option<&Stroke> {
        self.drawing
            .as_ref()
            .filter(|d| d.key == key)
            .map(|d| &d.stroke)
    }

    /// Whether the slide `key` holds ink.
    pub fn has(&self, key: &str) -> bool {
        self.slides.get(key).is_some_and(|s| !s.is_empty())
    }

    /// Starts a stroke of `nib`, `color` and `width` at `at` on the slide `key` at the time
    /// `now`.
    #[cfg(test)]
    pub fn start(
        &mut self,
        key: &str,
        (nib, color, width): (Nib, InkColor, Width),
        at: Pos2,
        now: f64,
    ) {
        self.start_pressed(key, (nib, color, width), at, None, now);
    }

    /// Starts a stroke as [`Ink::start`] does, with the pressure `force` at its first point
    /// when the pointer gives one.
    pub fn start_pressed(
        &mut self,
        key: &str,
        (nib, color, width): (Nib, InkColor, Width),
        at: Pos2,
        force: Option<f32>,
        now: f64,
    ) {
        self.end(now);
        self.drawing = Some(Drawing {
            key: key.to_owned(),
            stroke: Stroke {
                nib,
                color,
                width,
                points: vec![at],
                force: force.into_iter().collect(),
                at: Some(now_ms()),
                times: vec![0],
            },
            edge: None,
            started: now,
            moved: now,
        });
    }

    /// Takes the stroke just started along `edge` of the ruler: its first point goes onto the
    /// edge and every point after it, until the stroke ends.
    pub fn follow_edge(&mut self, edge: Edge) {
        if let Some(drawing) = &mut self.drawing {
            if let Some(first) = drawing.stroke.points.first_mut() {
                *first = edge.follow(*first);
            }
            drawing.edge = Some(edge);
        }
    }

    /// Takes the stroke being drawn on to `at` at the time `now`; held `straight`, the stroke
    /// is the line from its start toward `at`, snapped to 45° steps.
    #[cfg(test)]
    pub fn extend(&mut self, at: Pos2, now: f64, straight: bool) {
        self.extend_pressed(at, None, now, straight);
    }

    /// Takes the stroke on as [`Ink::extend`] does, with the pressure `force` at `at` when the
    /// pointer gives one.
    pub fn extend_pressed(&mut self, at: Pos2, force: Option<f32>, now: f64, straight: bool) {
        let Some(drawing) = &mut self.drawing else {
            return;
        };
        let time = drawing.at(now);
        let stroke = &mut drawing.stroke;
        let pressed = !stroke.force.is_empty() && force.is_some();
        if straight || drawing.edge.is_some() {
            let end = match drawing.edge {
                Some(edge) => edge.follow(at),
                None => snapped(stroke.points[0], at),
            };
            stroke.points.truncate(1);
            stroke.force.truncate(1);
            stroke.times.truncate(1);
            if end != stroke.points[0] {
                stroke.points.push(end);
                stroke.times.push(time);
                if pressed {
                    stroke.force.extend(force);
                }
            }
            drawing.moved = now;
        } else if stroke.points.len() < MAX_POINTS && stroke.points.last() != Some(&at) {
            stroke.points.push(at);
            stroke.times.push(time);
            if pressed {
                stroke.force.extend(force);
            }
            drawing.moved = now;
        }
        // Pressure is kept only when every point has it.
        if stroke.force.len() != stroke.points.len() {
            stroke.force.clear();
        }
    }

    /// Keeps the stroke being drawn on its slide, past the slide's oldest when it holds
    /// [`MAX_STROKES`]: smoothed, and made straight when its pointer stood still at its end
    /// for [`HOLD_TO_STRAIGHTEN`] up to `now` and it nearly is a line. Answers the slide and
    /// the stroke's place among its strokes.
    pub fn end(&mut self, now: f64) -> Option<(String, usize)> {
        let Drawing {
            key,
            mut stroke,
            edge,
            moved,
            ..
        } = self.drawing.take()?;
        // A millisecond's slack, so a hold timed to the step is held.
        let held = !self.hold_not_straightened && now - moved >= HOLD_TO_STRAIGHTEN - 1e-3;
        // A stroke along the ruler's edge is a line already: smoothing leaves its two ends.
        let smooth = smoothed(&stroke.points);
        let made: Vec<Stroke> = match straightened(&stroke.points)
            .filter(|_| held && edge.is_none())
        {
            Some(line) => vec![stroke.along(line.to_vec())],
            None => match recognised(&smooth).filter(|_| self.recognise && stroke.nib.pen_like()) {
                Some(shape) => shape
                    .strokes()
                    .into_iter()
                    .map(|p| stroke.along(p))
                    .collect(),
                None => {
                    stroke.points = smooth;
                    vec![stroke]
                }
            },
        };
        self.record(&key);
        let strokes = self.slides.entry(key.clone()).or_default();
        for s in made {
            if strokes.len() >= MAX_STROKES {
                strokes.remove(0);
                *self.dropped.entry(key.clone()).or_default() += 1;
            }
            strokes.push(s);
        }
        Some((key, strokes.len() - 1))
    }

    /// Keeps the slide `key`'s strokes as they are now as an undo step, before a change, and
    /// forgets what was undone. The oldest steps go past [`UNDO_STEPS`] or [`UNDO_POINTS`].
    fn record(&mut self, key: &str) {
        self.undo.push((key.to_owned(), self.strokes(key).to_vec()));
        self.redo.clear();
        let points = |steps: &[(String, Vec<Stroke>)]| -> usize {
            steps
                .iter()
                .flat_map(|(_, s)| s.iter().map(|s| s.points.len()))
                .sum()
        };
        while self.undo.len() > UNDO_STEPS
            || (self.undo.len() > 1 && points(&self.undo) > UNDO_POINTS)
        {
            self.undo.remove(0);
        }
    }

    /// Drops the step [`Ink::record`] kept last, for a change that changed nothing.
    fn unrecord(&mut self) {
        self.undo.pop();
    }

    /// Whether the show's own undo holds a step.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Whether a step undone can be done again.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Puts the last step's slide back as it was before its change; answers its slide.
    pub fn undo(&mut self) -> Option<String> {
        self.drawing = None;
        let (key, before) = self.undo.pop()?;
        let now = self.slides.insert(key.clone(), before).unwrap_or_default();
        self.redo.push((key.clone(), now));
        Some(key)
    }

    /// Does the last step undone again; answers its slide.
    pub fn redo(&mut self) -> Option<String> {
        self.drawing = None;
        let (key, after) = self.redo.pop()?;
        let now = self.slides.insert(key.clone(), after).unwrap_or_default();
        self.undo.push((key.clone(), now));
        Some(key)
    }

    /// Keeps the stroke being drawn as [`Ink::end`] does when something other than the drag
    /// ends it: smoothed, never made straight.
    pub fn finish(&mut self) {
        self.end(f64::NEG_INFINITY);
    }

    /// Puts `strokes` in place of the stroke at `index` of the slide `key`.
    pub fn replace(&mut self, key: &str, index: usize, strokes: Vec<Stroke>) {
        if index < self.strokes(key).len() {
            self.record(key);
        }
        if let Some(kept) = self.slides.get_mut(key)
            && index < kept.len()
        {
            kept.splice(index..=index, strokes);
            kept.truncate(MAX_STROKES);
        }
    }

    /// Takes away the part of every stroke of the slide `key` that `at` lies within `reach`
    /// of, leaving the rest of each as strokes of their own, and says whether any was touched.
    pub fn erase_part(&mut self, key: &str, at: Pos2, reach: f32) -> bool {
        self.record(key);
        let touched = self.erase_part_unrecorded(key, at, reach);
        if !touched {
            self.unrecord();
        }
        touched
    }

    fn erase_part_unrecorded(&mut self, key: &str, at: Pos2, reach: f32) -> bool {
        let Some(strokes) = self.slides.get_mut(key) else {
            return false;
        };
        let mut touched = false;
        let mut out = Vec::with_capacity(strokes.len());
        for s in strokes.drain(..) {
            match erased(&s.points, at, reach + s.reach()) {
                Some(pieces) => {
                    touched = true;
                    out.extend(pieces.into_iter().map(|points| s.along(points)));
                }
                None => out.push(s),
            }
        }
        out.truncate(MAX_STROKES);
        *strokes = out;
        touched
    }

    /// Takes away the segment of every stroke of the slide `key` that `at` lies within `reach`
    /// of: the stretch between the places it crosses the slide's other strokes; says whether
    /// any was touched.
    pub fn erase_segment(&mut self, key: &str, at: Pos2, reach: f32) -> bool {
        self.record(key);
        let touched = self.erase_segment_unrecorded(key, at, reach);
        if !touched {
            self.unrecord();
        }
        touched
    }

    fn erase_segment_unrecorded(&mut self, key: &str, at: Pos2, reach: f32) -> bool {
        let Some(strokes) = self.slides.get_mut(key) else {
            return false;
        };
        let mut sheet = Sheet::new(
            strokes
                .iter()
                .map(|s| (s.points.clone(), s.reach()))
                .collect(),
            WORK_LIMIT,
        );
        if !sheet.erase(at, reach) {
            return false;
        }
        let mut out = Vec::with_capacity(strokes.len());
        for (i, s) in strokes.drain(..).enumerate() {
            match sheet.left(i) {
                Some(runs) => out.extend(runs.into_iter().map(|points| s.along(points.to_vec()))),
                None => out.push(s),
            }
        }
        out.truncate(MAX_STROKES);
        *strokes = out;
        true
    }

    /// The stroke of the slide `key` that `at` lies within `reach` of, the last drawn first.
    pub fn stroke_at(&self, key: &str, at: Pos2, reach: f32) -> Option<usize> {
        self.strokes(key)
            .iter()
            .rposition(|s| s.touches(at, reach + s.reach()))
    }

    /// Changes several strokes of the slide `key` as one undo step: `change` gets the slide's
    /// strokes.
    pub fn change_all(&mut self, key: &str, change: impl FnOnce(&mut Vec<Stroke>)) {
        self.record(key);
        let strokes = self.slides.entry(key.to_owned()).or_default();
        let before = strokes.clone();
        change(strokes);
        strokes.truncate(MAX_STROKES);
        if *strokes == before {
            self.unrecord();
        }
    }

    /// Puts `strokes` as the strokes of the slide `key`, forgetting what was undone and redone:
    /// the strokes a host gives back to be shown.
    pub fn load(&mut self, key: &str, mut strokes: Vec<Stroke>) {
        self.undo.clear();
        self.redo.clear();
        strokes.truncate(MAX_STROKES);
        match strokes.is_empty() {
            true => {
                self.slides.remove(key);
            }
            false => {
                self.slides.insert(key.to_owned(), strokes);
            }
        }
    }

    /// Puts `strokes` after the strokes of the slide `key`, as one step of the show's own undo;
    /// the oldest go past [`MAX_STROKES`], as when a new stroke pushes them out.
    fn append(&mut self, key: &str, strokes: Vec<Stroke>) {
        if strokes.is_empty() {
            return;
        }
        self.record(key);
        let kept = self.slides.entry(key.to_owned()).or_default();
        kept.extend(strokes);
        let past = kept.len().saturating_sub(MAX_STROKES);
        if past > 0 {
            kept.drain(..past);
            *self.dropped.entry(key.to_owned()).or_default() += past;
        }
    }

    /// Takes every slide's strokes, by slide key, leaving no ink.
    pub fn take_all(&mut self) -> Vec<(String, Vec<Stroke>)> {
        self.drawing = None;
        self.undo.clear();
        self.redo.clear();
        let mut all: Vec<(String, Vec<Stroke>)> =
            self.slides.drain().filter(|(_, s)| !s.is_empty()).collect();
        all.sort_by(|a, b| a.0.cmp(&b.0));
        all
    }

    /// Whether any slide holds ink.
    pub fn any(&self) -> bool {
        self.slides.values().any(|s| !s.is_empty())
    }

    /// Takes away every stroke of the slide `key` that `at` lies within `reach` of, and says
    /// whether one went.
    pub fn erase(&mut self, key: &str, at: Pos2, reach: f32) -> bool {
        if !self
            .strokes(key)
            .iter()
            .any(|s| s.touches(at, reach + s.reach()))
        {
            return false;
        }
        self.record(key);
        let Some(strokes) = self.slides.get_mut(key) else {
            return false;
        };
        strokes.retain(|s| !s.touches(at, reach + s.reach()));
        true
    }

    /// Drops the stroke being drawn without keeping it: two fingers took the slide over.
    pub fn cancel(&mut self) {
        self.drawing = None;
    }

    /// Lets go of the first `n` strokes of the slide `key`, which the presentation holds now
    /// (the normal view's pending ink).
    pub fn release(&mut self, key: &str, n: usize) {
        if let Some(strokes) = self.slides.get_mut(key) {
            strokes.drain(..n.min(strokes.len()));
            if strokes.is_empty() {
                self.slides.remove(key);
            }
        }
    }

    /// Forgets the undo and redo steps: the normal view's edits are the window's ink editor's.
    pub fn forget_history(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    /// Takes away all of the slide `key`'s ink.
    pub fn clear(&mut self, key: &str) {
        if !self.strokes(key).is_empty() {
            self.record(key);
        }
        self.slides.remove(key);
        if self.drawing.as_ref().is_some_and(|d| d.key == key) {
            self.drawing = None;
        }
    }

    /// How many strokes the show keeps in all.
    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.slides.values().map(Vec::len).sum()
    }
}

/// Half the widest part of a nib, in slide heights.
fn nib_reach(nib: Nib) -> f32 {
    use crate::tokens::show::{HIGHLIGHTER_NIB, PEN_WIDTH};
    match nib {
        Nib::Pen | Nib::Effect(_) => PEN_WIDTH / 2.0,
        Nib::Highlighter => HIGHLIGHTER_NIB.y / 2.0,
    }
}

/// A slide magnified [`SLIDE_ZOOM`] times about a point of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlideZoom {
    /// The point that stays where it was, in slide heights.
    focus: Pos2,
    /// How far the magnified slide was moved since, in slide heights of the slide as fitted.
    moved: Vec2,
}

impl SlideZoom {
    /// The zoom about the point `at` of the slide fitted to `fitted`.
    pub fn at(fitted: Rect, at: Pos2) -> Self {
        let h = fitted.height().max(1.0);
        SlideZoom {
            focus: pos2((at.x - fitted.left()) / h, (at.y - fitted.top()) / h),
            moved: Vec2::ZERO,
        }
    }

    /// Where the magnified slide stands for the slide fitted to `fitted`: its focus stays in
    /// place, moved by the drags, and it covers the whole of `fitted`.
    pub fn rect(&self, fitted: Rect) -> Rect {
        let h = fitted.height();
        let focus = fitted.min + self.focus.to_vec2() * h;
        let min = focus + (fitted.min - focus) * SLIDE_ZOOM + self.moved * h;
        let zoomed = Rect::from_min_size(min, fitted.size() * SLIDE_ZOOM);
        // The magnified slide is moved back to cover the fitted one.
        let dx =
            (fitted.left() - zoomed.left()).min(0.0) + (fitted.right() - zoomed.right()).max(0.0);
        let dy =
            (fitted.top() - zoomed.top()).min(0.0) + (fitted.bottom() - zoomed.bottom()).max(0.0);
        zoomed.translate(vec2(dx, dy))
    }

    /// Moves the magnified slide by `by` screen points, for the slide fitted to `fitted`.
    pub fn drag(&mut self, fitted: Rect, by: Vec2) {
        let shown = self.rect(fitted);
        let h = fitted.height().max(1.0);
        self.moved += by / h;
        // The move kept is the one the cover allows, so a drag past the edge is not stored.
        let kept = self.rect(fitted).min - shown.min;
        self.moved += (kept - by) / h;
    }

    /// Moves the magnified slide one arrow step `toward` (x and y each -1, 0 or 1) on a screen
    /// `width` wide: the slide moves the other way, so the view goes toward it.
    pub fn step(&mut self, fitted: Rect, toward: Vec2, width: f32) {
        self.drag(fitted, -toward * width * ZOOM_ARROW_STEP);
    }
}

/// The colour that covers the slide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blank {
    Black,
    White,
}

/// The slide number typed before Return.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Digits(String);

impl Digits {
    /// Takes the digit `d` (0-9).
    pub fn push(&mut self, d: u8) {
        if self.0.len() < MAX_DIGITS {
            self.0.push(char::from(b'0' + d.min(9)));
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The digits typed so far.
    pub fn text(&self) -> &str {
        &self.0
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// The deck index the digits go to in a deck of `count` slides: 0 goes to the first, a
    /// number past the last to the last; `None` with no digits or no slides. The digits are
    /// dropped.
    pub fn take(&mut self, count: usize) -> Option<usize> {
        let number: usize = std::mem::take(&mut self.0).parse().ok()?;
        (count > 0).then(|| number.clamp(1, count) - 1)
    }
}

/// The show's tools: the one the pointer works with, the ink, the laser's place, the zoom, the
/// blank screen, the grid and the digits typed.
#[derive(Clone, Debug)]
pub struct ShowInk {
    pub tool: Tool,
    /// The pen's colour.
    pub pen: InkColor,
    /// The highlighter's colour: its own yellow, or one of the pen menu's picked for it.
    pub highlighter: InkColor,
    /// The ink effect the pen draws with (the pencil, an effect pen), or none for the plain pen.
    pub effect: Option<InkEffect>,
    /// The laser pointer's colour, by its place in the laser's colours.
    pub laser: usize,
    pub ink: Ink,
    /// The show's strokes while they are left aside ([`ShowInk::stand_aside`]).
    aside: Option<Ink>,
    /// Where the laser pointer stands, in slide heights of the slide shown.
    pub pointer: Option<Pos2>,
    /// The surface (window) whose pointer stands at [`ShowInk::pointer`]: the others draw the
    /// dot there and do not clear it.
    pub pointer_on: Option<ViewportId>,
    pub zoom: Option<SlideZoom>,
    pub blank: Option<Blank>,
    /// Whether the all-slides grid covers the show.
    pub grid: bool,
    /// The slide the grid's keys chose, none until a key moves the choice; and the keys
    /// pressed over the grid this frame.
    pub grid_chosen: Option<usize>,
    pub grid_keys: Vec<GridKey>,
    /// Which way the grid's rows last scrolled, for the rows drawn ahead.
    pub grid_motion: ListMotion,
    pub digits: Digits,
    /// Whether the 「기타 슬라이드 쇼 옵션」 command asked for its menu to open.
    pub more_asked: bool,
    /// Whether the show tools bar drew the 「기타 슬라이드 쇼 옵션」 button this frame.
    pub more_drawn: bool,
    /// Where the menu of that command stands while the bar's button is not on screen: the
    /// pointer's place when it opened.
    pub more_at: Option<Pos2>,
    /// Whether that menu has been opened, so that its closing ends it.
    pub more_open: bool,
    /// The slide the tools last stood on.
    at: Option<usize>,
    /// How far two fingers on the screen were drawn together or spread since they touched.
    pub pinch: Option<f32>,
    /// Whether a finger held down is the laser pointer, and whether the press it ends takes no
    /// step.
    pub held_laser: bool,
    pub swallow_press: bool,
    /// The pen's width.
    pub width: Width,
    /// Whether the touch tool bar's 「직선」 holds lines straight, as ⇧ does.
    pub straight: bool,
    /// Whether a highlighter stroke is not laid on the words it passed over (a host's option;
    /// the default is that it is).
    pub not_laid_on_words: bool,
    /// The ruler lying on the slide (viewer.md 「펜 보조 기능」), none while 「자」 is off, and
    /// what the press that took it stands off its middle by, in slide heights.
    pub ruler: Option<Ruler>,
    pub ruler_grab: Option<Vec2>,
}

impl Default for ShowInk {
    fn default() -> Self {
        ShowInk::new(InkColor::Menu(0), 0)
    }
}

impl ShowInk {
    /// Whether the tool, the aid or the screen the show slot `slot` turns on is on.
    #[must_use]
    pub fn slot_on(&self, slot: ShowSlot) -> bool {
        match slot {
            ShowSlot::Pen => self.tool == Tool::Pen && self.effect != Some(InkEffect::Pencil),
            ShowSlot::Pencil => self.tool == Tool::Pen && self.effect == Some(InkEffect::Pencil),
            ShowSlot::Highlighter => self.tool == Tool::Highlighter,
            ShowSlot::Eraser => self.tool == Tool::Eraser,
            ShowSlot::PartEraser => self.tool == Tool::PartEraser,
            ShowSlot::SegmentEraser => self.tool == Tool::SegmentEraser,
            ShowSlot::InkSelect => self.tool == Tool::Select,
            ShowSlot::StraightLine => self.straight,
            ShowSlot::Ruler => self.ruler.is_some(),
            ShowSlot::ShapeRecognition => self.ink.recognise,
            ShowSlot::Laser => self.tool == Tool::Laser,
            ShowSlot::SlideZoom => self.tool == Tool::Zoom || self.zoom.is_some(),
            ShowSlot::AllSlides => self.grid,
            ShowSlot::BlackScreen => self.blank == Some(Blank::Black),
            ShowSlot::WhiteScreen => self.blank == Some(Blank::White),
            _ => false,
        }
    }

    /// The tools of a show starting with the pen `pen` and the laser `laser`.
    pub fn new(pen: InkColor, laser: usize) -> Self {
        ShowInk {
            tool: Tool::Arrow,
            pen,
            highlighter: HIGHLIGHTER_YELLOW,
            effect: None,
            laser,
            ink: Ink::default(),
            aside: None,
            pointer: None,
            pointer_on: None,
            zoom: None,
            blank: None,
            grid: false,
            grid_chosen: None,
            grid_keys: Vec::new(),
            grid_motion: ListMotion::default(),
            digits: Digits::default(),
            more_asked: false,
            more_drawn: false,
            more_at: None,
            more_open: false,
            at: None,
            pinch: None,
            held_laser: false,
            swallow_press: false,
            width: Width::Medium,
            straight: false,
            not_laid_on_words: false,
            ruler: None,
            ruler_grab: None,
        }
    }

    /// Leaves the strokes drawn in the show aside when `on` is set, for a playback that draws
    /// the recorded ones itself; brings them back otherwise, the strokes drawn meanwhile after
    /// them.
    pub(crate) fn stand_aside(&mut self, on: bool) {
        if on == self.aside.is_some() {
            return;
        }
        self.ink.finish();
        let options = Ink {
            recognise: self.ink.recognise,
            hold_not_straightened: self.ink.hold_not_straightened,
            ..Ink::default()
        };
        match self.aside.take() {
            Some(kept) => {
                let mut drawn = std::mem::replace(&mut self.ink, kept);
                self.ink.recognise = options.recognise;
                self.ink.hold_not_straightened = options.hold_not_straightened;
                for (key, strokes) in drawn.take_all() {
                    self.ink.append(&key, strokes);
                }
            }
            None => self.aside = Some(std::mem::replace(&mut self.ink, options)),
        }
    }

    /// Turns `tool` on, or back to the arrow when it is on already and `toggles`.
    pub fn choose(&mut self, tool: Tool, toggles: bool) {
        self.ink.finish();
        self.tool = match toggles && self.tool == tool {
            true => Tool::Arrow,
            false => tool,
        };
        if self.tool != Tool::Laser {
            self.pointer = None;
            self.pointer_on = None;
        }
        if self.tool != Tool::Zoom {
            self.zoom = None;
        }
    }

    /// Covers the slide with `blank`, or uncovers it when it is covered already: B again
    /// uncovers, and so does W over black.
    pub fn cover(&mut self, blank: Blank) {
        self.blank = match self.blank {
            Some(_) => None,
            None => Some(blank),
        };
    }

    /// What Escape does before it ends the show: closes the grid, uncovers the slide, leaves
    /// the zoom, turns the tool off; `false` when there is none of these.
    pub fn escape(&mut self) -> bool {
        if self.grid {
            self.grid = false;
        } else if self.blank.is_some() {
            self.blank = None;
        } else if self.zoom.is_some() {
            self.zoom = None;
        } else if self.tool != Tool::Arrow {
            self.choose(Tool::Arrow, false);
        } else {
            return false;
        }
        true
    }

    /// The show stands on slide `at` (`None` at its end): when it is another slide than
    /// before, what the tools held for the slide ends ([`ShowInk::left_slide`]).
    pub fn follow(&mut self, at: Option<usize>) {
        if self.at != at {
            self.at = at;
            self.left_slide();
        }
    }

    /// The show went to another slide: the zoom and a stroke being drawn end there.
    pub fn left_slide(&mut self) {
        self.ink.finish();
        self.zoom = None;
        self.pointer = None;
        self.pointer_on = None;
    }

    /// Takes the pointer `pointer` (slide heights) that the surface `surface` reads over its
    /// slide, `None` where it is not over it. A show on two displays draws the slide on each:
    /// the dot follows the pointer of the surface it is over, and a surface the pointer is not
    /// over leaves it where the other put it. Answers whether the dot moved.
    pub fn follow_laser(&mut self, surface: ViewportId, pointer: Option<Pos2>) -> bool {
        match pointer {
            Some(at) => {
                if self.pointer == Some(at) && self.pointer_on == Some(surface) {
                    return false;
                }
                self.pointer = Some(at);
                self.pointer_on = Some(surface);
                true
            }
            None if self.pointer_on == Some(surface) && self.pointer.is_some() => {
                self.pointer = None;
                self.pointer_on = None;
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke_at(ink: &mut Ink, key: &str, from: Pos2, to: Pos2) {
        ink.start(key, (Nib::Pen, InkColor::Menu(0), Width::Medium), from, 0.0);
        ink.extend(to, 0.0, false);
        ink.end(0.0);
    }

    #[test]
    fn ink_stays_on_its_slide() {
        let mut ink = Ink::default();
        stroke_at(&mut ink, "a", pos2(0.1, 0.1), pos2(0.5, 0.1));
        stroke_at(&mut ink, "b", pos2(0.1, 0.2), pos2(0.5, 0.2));
        assert_eq!(ink.strokes("a").len(), 1);
        assert_eq!(ink.strokes("b").len(), 1);
        assert!(ink.strokes("c").is_empty());
        ink.clear("a");
        assert!(!ink.has("a"));
        assert!(ink.has("b"));
    }

    #[test]
    fn strokes_left_aside_come_back_with_the_ones_drawn_meanwhile_after_them() {
        let mut tools = ShowInk::default();
        stroke_at(&mut tools.ink, "a", pos2(0.1, 0.1), pos2(0.5, 0.1));
        tools.stand_aside(true);
        tools.stand_aside(true);
        assert!(!tools.ink.any(), "none is drawn while they are aside");
        tools.ink.recognise = true;
        stroke_at(&mut tools.ink, "a", pos2(0.1, 0.2), pos2(0.5, 0.2));
        stroke_at(&mut tools.ink, "b", pos2(0.1, 0.3), pos2(0.5, 0.3));
        tools.stand_aside(false);
        tools.stand_aside(false);
        let first = |i: usize| tools.ink.strokes("a")[i].points[0];
        assert_eq!((first(0), first(1)), (pos2(0.1, 0.1), pos2(0.1, 0.2)));
        assert_eq!(tools.ink.count(), 3);
        assert!(tools.ink.recognise, "an option changed meanwhile stays");
        // The strokes that came after them go back first.
        assert!(tools.ink.undo().is_some() && tools.ink.undo().is_some());
        assert_eq!(tools.ink.strokes("a").len(), 1);
        assert!(!tools.ink.has("b"));
    }

    #[test]
    fn strokes_brought_back_past_a_slides_bound_push_the_oldest_out() {
        let mut tools = ShowInk::default();
        for i in 0..MAX_STROKES {
            stroke_at(
                &mut tools.ink,
                "a",
                pos2(i as f32, 0.0),
                pos2(i as f32, 1.0),
            );
        }
        tools.stand_aside(true);
        stroke_at(&mut tools.ink, "a", pos2(0.5, 0.0), pos2(0.5, 1.0));
        tools.stand_aside(false);
        assert_eq!(tools.ink.count(), MAX_STROKES);
        assert_eq!(tools.ink.strokes("a")[0].points[0], pos2(1.0, 0.0));
        assert_eq!(tools.ink.take_dropped("a"), 1);
    }

    #[test]
    fn a_slide_keeps_at_most_its_bound_of_strokes_and_points() {
        let mut ink = Ink::default();
        for i in 0..MAX_STROKES + 5 {
            stroke_at(&mut ink, "a", pos2(i as f32, 0.0), pos2(i as f32, 1.0));
        }
        assert_eq!(ink.count(), MAX_STROKES);
        // The oldest went first.
        assert_eq!(ink.strokes("a")[0].points[0], pos2(5.0, 0.0));
        ink.start(
            "a",
            (Nib::Pen, InkColor::Menu(0), Width::Medium),
            pos2(0.0, 0.0),
            0.0,
        );
        for i in 0..MAX_POINTS + 10 {
            ink.extend(pos2(i as f32 + 1.0, 0.0), 0.0, false);
        }
        assert_eq!(ink.drawing("a").map(|s| s.points.len()), Some(MAX_POINTS));
    }

    #[test]
    fn the_shows_undo_keeps_within_its_steps_and_points_k_times() {
        let long = |y: f32| Stroke {
            nib: Nib::Pen,
            color: InkColor::Menu(0),
            width: Width::Medium,
            points: (0..MAX_POINTS).map(|i| pos2(i as f32, y)).collect(),
            force: Vec::new(),
            at: None,
            times: Vec::new(),
        };
        let mut ink = Ink::default();
        for round in 0..(3 * UNDO_STEPS) {
            // Each step holds its slide whole, and the slides grow by a stroke of the most points.
            let key = format!("s{}", round % 7);
            ink.change_all(&key, |strokes| strokes.push(long(round as f32)));
            let points: usize = ink
                .undo
                .iter()
                .flat_map(|(_, s)| s.iter().map(|s| s.points.len()))
                .sum();
            assert!(ink.undo.len() <= UNDO_STEPS, "round {round}");
            assert!(
                ink.undo.len() <= 1 || points <= UNDO_POINTS,
                "round {round}: {points}"
            );
        }
        assert!(ink.can_undo(), "the newest step stays");
        // Strokes of one point each stay far under the points bound: the steps bound holds alone.
        let mut small = Ink::default();
        for round in 0..(3 * UNDO_STEPS) {
            small.change_all("s", |strokes| {
                strokes.push(Stroke {
                    nib: Nib::Pen,
                    color: InkColor::Menu(0),
                    width: Width::Medium,
                    points: vec![pos2(round as f32, 0.0)],
                    force: Vec::new(),
                    at: None,
                    times: Vec::new(),
                });
            });
            assert!(small.undo.len() <= UNDO_STEPS, "round {round}");
        }
        assert_eq!(small.undo.len(), UNDO_STEPS);
    }

    #[test]
    fn the_eraser_takes_away_the_whole_stroke_it_touches() {
        let mut ink = Ink::default();
        stroke_at(&mut ink, "a", pos2(0.1, 0.1), pos2(0.9, 0.1));
        stroke_at(&mut ink, "a", pos2(0.1, 0.5), pos2(0.9, 0.5));
        assert!(!ink.erase("a", pos2(0.5, 0.3), 0.01));
        assert!(ink.erase("a", pos2(0.5, 0.101), 0.0));
        assert_eq!(ink.strokes("a").len(), 1);
        assert_eq!(ink.strokes("a")[0].points[0], pos2(0.1, 0.5));
    }

    #[test]
    fn a_strokes_points_carry_the_times_they_were_drawn_at() {
        let pen = (Nib::Pen, InkColor::Menu(0), Width::Medium);
        let mut ink = Ink::default();
        ink.start("a", pen, pos2(0.0, 0.0), 10.0);
        ink.extend(pos2(0.1, 0.0), 10.02, false);
        ink.extend(pos2(0.2, 0.1), 10.1, false);
        // A point where the pointer stands already is not drawn again, and a clock stepping back
        // stands.
        ink.extend(pos2(0.2, 0.1), 10.2, false);
        ink.extend(pos2(0.3, 0.3), 10.05, false);
        ink.end(10.3);
        let drawn = &ink.strokes("a")[0];
        assert_eq!(drawn.times, [0, 20, 100, 100]);
        assert_eq!(drawn.times.len(), drawn.points.len());
        // A piece an eraser leaves stands at the stroke's end.
        let piece = drawn.along(vec![pos2(0.0, 0.0), pos2(0.05, 0.0)]);
        assert_eq!(piece.times, [100, 100]);
        // A line held straight ends where and when the pointer stands.
        ink.start("a", pen, pos2(0.0, 0.5), 20.0);
        ink.extend(pos2(0.2, 0.5), 20.1, true);
        ink.extend(pos2(0.4, 0.5), 20.4, true);
        ink.end(20.4);
        assert_eq!(ink.strokes("a")[1].times, [0, 400]);
    }

    #[test]
    fn a_held_line_is_straight_and_a_stroke_held_still_at_its_end_is_made_straight() {
        let mut ink = Ink::default();
        let pen = (Nib::Pen, InkColor::Menu(0), Width::Medium);
        ink.start("a", pen, pos2(0.0, 0.0), 0.0);
        ink.extend(pos2(0.3, 0.02), 0.1, true);
        ink.extend(pos2(0.5, 0.01), 0.2, true);
        assert_eq!(
            ink.drawing("a").unwrap().points,
            vec![pos2(0.0, 0.0), pos2(0.5, 0.0)]
        );
        ink.end(0.3);
        // A nearly straight stroke held still for the hold time becomes its chord.
        ink.start("a", pen, pos2(0.0, 0.5), 1.0);
        ink.extend(pos2(0.2, 0.51), 1.1, false);
        ink.extend(pos2(0.4, 0.5), 1.2, false);
        ink.end(1.2 + HOLD_TO_STRAIGHTEN);
        assert_eq!(
            ink.strokes("a")[1].points,
            vec![pos2(0.0, 0.5), pos2(0.4, 0.5)]
        );
        // Let go at once, it is smoothed and keeps its points.
        ink.start("a", pen, pos2(0.0, 0.8), 3.0);
        ink.extend(pos2(0.2, 0.81), 3.1, false);
        ink.extend(pos2(0.4, 0.8), 3.2, false);
        ink.end(3.2);
        assert_eq!(ink.strokes("a")[2].points.len(), 3);
    }

    #[test]
    fn a_part_eraser_leaves_the_rest_of_a_stroke_as_strokes_of_their_own() {
        let mut ink = Ink::default();
        stroke_at(&mut ink, "a", pos2(0.1, 0.1), pos2(0.9, 0.1));
        assert!(ink.erase_part("a", pos2(0.5, 0.1), 0.01));
        assert_eq!(ink.strokes("a").len(), 2);
        assert!(!ink.erase_part("a", pos2(0.5, 0.5), 0.01));
        assert_eq!(ink.stroke_at("a", pos2(0.12, 0.1), 0.0), Some(0));
        assert_eq!(ink.stroke_at("a", pos2(0.5, 0.5), 0.0), None);
        let taken = ink.take_all();
        assert_eq!(taken.len(), 1);
        assert!(!ink.any());
    }

    #[test]
    fn digits_go_to_their_slide_and_keep_within_the_deck() {
        let mut d = Digits::default();
        d.push(3);
        assert_eq!(d.take(5), Some(2));
        assert!(d.is_empty());
        d.push(0);
        assert_eq!(d.take(5), Some(0));
        d.push(9);
        assert_eq!(d.take(5), Some(4));
        d.push(0);
        d.push(3);
        assert_eq!(d.take(5), Some(2));
        assert_eq!(d.take(5), None);
        d.push(1);
        assert_eq!(d.take(0), None);
    }

    #[test]
    fn b_again_or_w_over_black_uncovers_the_slide() {
        let mut tools = ShowInk::default();
        tools.cover(Blank::Black);
        assert_eq!(tools.blank, Some(Blank::Black));
        tools.cover(Blank::Black);
        assert_eq!(tools.blank, None);
        tools.cover(Blank::Black);
        tools.cover(Blank::White);
        assert_eq!(tools.blank, None);
    }

    #[test]
    fn escape_leaves_the_grid_the_blank_the_zoom_and_the_tool_before_the_show() {
        let fitted = Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0));
        let mut tools = ShowInk::default();
        tools.choose(Tool::Zoom, true);
        tools.zoom = Some(SlideZoom::at(fitted, pos2(800.0, 450.0)));
        tools.blank = Some(Blank::White);
        tools.grid = true;
        assert!(tools.escape());
        assert!(!tools.grid);
        assert!(tools.escape());
        assert_eq!(tools.blank, None);
        assert!(tools.escape());
        assert_eq!(tools.zoom, None);
        assert!(tools.escape());
        assert_eq!(tools.tool, Tool::Arrow);
        assert!(!tools.escape());
    }

    #[test]
    fn a_drag_moves_the_zoomed_slide_with_the_pointer_and_an_arrow_a_tenth_of_the_screen() {
        let fitted = Rect::from_min_size(pos2(100.0, 50.0), vec2(1600.0, 900.0));
        let mut zoom = SlideZoom::at(fitted, fitted.center());
        let before = zoom.rect(fitted);
        assert_eq!(before.size(), fitted.size() * SLIDE_ZOOM);
        zoom.drag(fitted, vec2(-120.0, 30.0));
        let dragged = zoom.rect(fitted);
        assert!(
            (dragged.min - before.min - vec2(-120.0, 30.0)).length() < 1e-3,
            "the slide follows the pointer: {before:?} to {dragged:?}"
        );
        // An arrow toward the right moves the slide left by a tenth of the screen's width.
        let mut zoom = SlideZoom::at(fitted, fitted.center());
        let before = zoom.rect(fitted);
        zoom.step(fitted, vec2(1.0, 0.0), 1600.0);
        let stepped = zoom.rect(fitted);
        assert!(
            (before.min.x - stepped.min.x - 160.0).abs() < 1e-3,
            "{before:?} to {stepped:?}"
        );
        assert!((before.min.y - stepped.min.y).abs() < 1e-3);
        // The magnified slide always covers the fitted one: a drag past its edge goes no farther.
        let mut zoom = SlideZoom::at(fitted, fitted.center());
        zoom.drag(fitted, vec2(5000.0, 0.0));
        assert!((zoom.rect(fitted).left() - fitted.left()).abs() < 1e-3);
    }

    #[test]
    fn the_laser_dot_follows_the_surface_the_pointer_is_over_and_the_other_leaves_it() {
        let presenter = ViewportId::from_hash_of("presenter");
        let audience = ViewportId::from_hash_of("audience");
        let mut tools = ShowInk::default();
        let at = pos2(0.4, 0.3);
        assert!(tools.follow_laser(presenter, Some(at)));
        assert!(!tools.follow_laser(presenter, Some(at)), "unmoved");
        // The audience's slide has no pointer over it: the dot stays where the presenter's is.
        assert!(!tools.follow_laser(audience, None));
        assert_eq!(tools.pointer, Some(at));
        // The pointer leaves the presenter's slide: the dot goes.
        assert!(tools.follow_laser(presenter, None));
        assert_eq!(tools.pointer, None);
        // The pointer over the audience's slide takes the dot, which the presenter's leaves.
        assert!(tools.follow_laser(audience, Some(at)));
        assert!(!tools.follow_laser(presenter, None));
        assert_eq!(tools.pointer, Some(at));
    }

    #[test]
    fn a_tool_chosen_again_toggles_off_where_it_toggles() {
        let mut tools = ShowInk::default();
        tools.choose(Tool::Laser, true);
        assert_eq!(tools.tool, Tool::Laser);
        tools.choose(Tool::Laser, true);
        assert_eq!(tools.tool, Tool::Arrow);
        tools.choose(Tool::Pen, false);
        tools.choose(Tool::Pen, false);
        assert_eq!(tools.tool, Tool::Pen);
    }

    #[test]
    fn the_zoom_keeps_its_focus_in_place_and_covers_the_slide() {
        let fitted = Rect::from_min_size(pos2(0.0, 90.0), vec2(1600.0, 900.0));
        let zoom = SlideZoom::at(fitted, pos2(800.0, 540.0));
        let rect = zoom.rect(fitted);
        assert_eq!(rect.size(), fitted.size() * SLIDE_ZOOM);
        assert_eq!(rect.center(), pos2(800.0, 540.0));
        // A focus at a corner keeps the corner where it is.
        let corner = SlideZoom::at(fitted, fitted.min);
        assert_eq!(corner.rect(fitted).min, fitted.min);
        // A drag past the edge stops at it.
        let mut moved = corner;
        moved.drag(fitted, vec2(500.0, 0.0));
        assert_eq!(moved.rect(fitted).min, fitted.min);
        moved.drag(fitted, vec2(-300.0, 0.0));
        assert_eq!(moved.rect(fitted).min, pos2(-300.0, 90.0));
        moved.drag(fitted, vec2(300.0, 0.0));
        assert_eq!(moved.rect(fitted).min, fitted.min);
    }
}
